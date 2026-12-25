//! 떠 있는 문맥 툴바(원본 `LumiMD.ContextBars`): 고른 글 위 서식 단추 띠, 표·수식·그림·링크 위 개체 단추.
//! 판정은 `md_studio_nav::context`, 여기는 자리 잡기와 단추.
//!
//! 원본 규칙:
//! - 선택이 바뀔 때마다 띄우지 않는다 — 마우스로 끄는 동안 툴바가 커서를 따라 깜빡인다. 선택이 0.3초 멈춘 뒤 한 번 띄운다.
//! - 기준(고른 글·표 머리 줄·개체) **위**에 띄우고, 위에 자리가 없으면 아래에. 본문 밖으로 나가지 않게 당긴다.
//! - 단추는 메뉴와 같은 길로 간다(같은 명령을 부른다). 설정에서 끌 수 있다(`[nav] context_bar`, 보기 메뉴).
//! - 지금 그룹의 앞 탭에만 띄운다.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{EditorState, RopeExt as _};
use gpui_kit::component::{ActiveTheme as _, h_flex};
use lumi_theme::layout::IconSize;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_document::format::Format;
use md_studio_nav::context::{self, Bar};
use serde::{Deserialize, Serialize};

use crate::area::DocArea;
use crate::prefs::Prefs;
use crate::tab::MdTab;

/// 멈춘 뒤 띄우기까지.
const SETTLE: Duration = Duration::from_millis(300);

gpui_kit::actions!(md_context_bar, [ToggleContextBar]);

/// `[nav]` 설정.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct NavPrefs {
    /// 떠 있는 문맥 툴바(원본 `MiniToolbar`, 기본 켬).
    pub context_bar: bool,
}

impl Default for NavPrefs {
    fn default() -> Self {
        Self { context_bar: true }
    }
}

type CacheEntry = ((EntityId, Range<usize>, usize), Option<(Bar, Range<usize>)>);

/// 툴바 상태(탭 영역의 그룹 상태가 쥔다).
#[derive(Default)]
pub(crate) struct BarState {
    /// 마지막으로 본 (편집기, 선택).
    last: Option<(EntityId, Range<usize>)>,
    /// 선택이 멈췄다.
    stable: bool,
    _timer: Option<Task<()>>,
    watched: HashSet<EntityId>,
    _subs: Vec<Subscription>,
    /// 마지막 판정((편집기, 선택, 글 길이) → 툴바·기준 범위).
    cache: RefCell<Option<CacheEntry>>,
    /// 그룹 본문 자리(지난 그리기).
    pub(crate) bodies: Rc<RefCell<HashMap<u32, Bounds<Pixels>>>>,
    /// 마지막으로 본 편집기의 메뉴 판정 서명(북마크·실행 취소 기록·글 길이 — `crate::menu_ctx`).
    menu_sig: Option<(EntityId, crate::menu_ctx::EditorSig)>,
}

pub(crate) fn enabled(cx: &App) -> bool {
    lumi_shell::app_prefs::<Prefs>(cx).is_none_or(|p| p.nav.context_bar)
}

/// 편집기 선택을 지켜본다(처음 한 번). 바뀌면 탭 영역을 다시 그리게 한다(그리기에서 [`note`] 가 잰다).
pub(crate) fn watch(state: &mut BarState, editor: &Entity<EditorState>, cx: &mut Context<DocArea>) {
    if !state.watched.insert(editor.entity_id()) {
        return;
    }
    let sub = cx.observe(editor, |area: &mut DocArea, editor, cx| {
        // 지금 탭의 일하는 칸만 잰다(다른 그룹 편집기의 깜빡임이 멈춤 재기를 흔들지 않게)
        if area.active_tab().is_none_or(|t| t.read(cx).editor().entity_id() != editor.entity_id()) {
            return;
        }
        let key = (editor.entity_id(), editor.read(cx).selected_range());
        // 메뉴 흐림 사본(선택·북마크·실행 취소 기록)이 바뀌면 다시 그려 사본을 새로 뜨게 한다(area/menu_state.rs) —
        // 선택이 같아도 북마크를 달거나 지우면 메뉴가 바뀐다
        let sig = (editor.entity_id(), crate::menu_ctx::sig_of(editor.read(cx)));
        let sig_changed = area.bar_state().menu_sig != Some(sig);
        area.bar_state().menu_sig = Some(sig);
        if note(area.bar_state(), key, cx) || sig_changed {
            cx.notify();
        }
    });
    state._subs.push(sub);
}

/// 지금 (편집기, 선택)을 적는다. 바뀌었으면 멈춤을 다시 재고(0.3초 뒤 다시 그림), 떠 있던 툴바를 감춰야 하면 `true`.
pub(crate) fn note(state: &mut BarState, key: (EntityId, Range<usize>), cx: &mut Context<DocArea>) -> bool {
    if state.last.as_ref() == Some(&key) {
        return false;
    }
    let was = state.stable;
    state.last = Some(key.clone());
    state.stable = false;
    state._timer = Some(cx.spawn(async move |this, cx| {
        cx.background_executor().timer(SETTLE).await;
        let _ = this.update(cx, |area, cx| {
            let st = area.bar_state();
            if st.last.as_ref() == Some(&key) {
                st.stable = true;
                cx.notify();
            }
        });
    }));
    was
}

/// 공용 아이콘 칩(패널 도구 모음 단추와 같은 20 정사각·아이콘 14).
fn icon_button(id: &'static str, icon: Lucide, tip: String, cx: &App, f: impl Fn(&mut Window, &mut App) + 'static) -> Button {
    lumi_shell::chrome::icon_chip(id, icon, IconSize::Medium, cx).tooltip(tip).on_click(move |_, window, cx| {
        cx.stop_propagation();
        f(window, cx);
    })
}

fn tip(id: &str) -> String {
    t!(&format!("action.{id}"))
}

fn format_button(id: &'static str, icon: Lucide, format: Format, tab: &Entity<MdTab>, cx: &App) -> Button {
    let tab = tab.downgrade();
    icon_button(id, icon, tip(id), cx, move |window, cx| {
        if let Some(t) = tab.upgrade() {
            t.update(cx, |t, cx| t.apply_format(format, window, cx));
        }
    })
}

fn action_button(id: &'static str, icon: Lucide, action: Box<dyn Action>, cx: &App) -> Button {
    icon_button(id, icon, tip(id), cx, move |window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

/// 이보다 큰 글은 문맥 판정을 캐럿 둘레 구간에서만 한다.
const WINDOW_MIN_BYTES: usize = 256 * 1024;
/// 그 구간: 선택 앞뒤 줄 수.
const WINDOW_LINES: usize = 400;

/// 지금 탭에 띄울 툴바(본문 기준 자리에 둔 요소).
pub(crate) fn overlay(state: &BarState, gid: u32, tab: &Entity<MdTab>, cx: &App) -> Option<AnyElement> {
    if !state.stable || !enabled(cx) {
        return None;
    }
    // 서식·표·수식 도구는 마크다운 문법이다 — 코드·텍스트 탭(.txt·.js …)에는 띄우지 않는다(2026-11-25 사용자)
    if !tab.read(cx).is_markdown() {
        return None;
    }
    // 미리보기만 보기는 편집기가 안 보인다 — 숨은 편집기의 선택(표·블록)에 문맥 도구가 미리보기 위에 떠 있지 않게
    if crate::cmd_gaps::preview_only(tab.entity_id(), cx) {
        return None;
    }
    let editor = tab.read(cx).editor().clone();
    let (sel, len) = {
        let e = editor.read(cx);
        (e.selected_range(), e.text().len())
    };
    let key = (editor.entity_id(), sel.clone());
    if state.last.as_ref() != Some(&key) {
        return None;
    }
    let body = state.bodies.borrow().get(&gid).copied()?;
    // 판정은 (편집기, 선택, 글 길이)가 바뀐 때만 — 그리기는 캐럿 깜빡임마다 돈다
    let hit = state.cache.borrow().as_ref().filter(|c| c.0 == (key.0, key.1.clone(), len)).map(|c| c.1.clone());
    let hit = match hit {
        Some(h) => h,
        None => {
            // 큰 글은 캐럿 둘레 구간만 본다: 판정이 선택·글 길이가 바뀔 때마다(= 글자마다) 도는데, 글 전체를 펴서 훑으면 41 MB 에서
            // 글자마다 화면 스레드가 10 ms 넘게 멈췄다(2026-11-12 측정). 구간 = 선택 앞뒤 [`WINDOW_LINES`] 줄 — 그보다 긴 표는 구간 안
            // 부분만 표로 본다(머리 줄이 구간 밖이면 표 도구가 뜨지 않을 수 있다).
            let (text, base) = {
                let e = editor.read(cx);
                let rope = e.text();
                if rope.len() <= WINDOW_MIN_BYTES {
                    (rope.to_string(), 0)
                } else {
                    let first = rope.offset_to_position(sel.start.min(rope.len())).line as usize;
                    let last = rope.offset_to_position(sel.end.min(rope.len())).line as usize;
                    let a = rope.line_start_offset(first.saturating_sub(WINDOW_LINES));
                    let b = rope.line_end_offset((last + WINDOW_LINES).min(rope.lines_len().saturating_sub(1)));
                    (rope.slice(a..b.max(a)).to_string(), a)
                }
            };
            let sel = sel.start.saturating_sub(base)..sel.end.saturating_sub(base);
            let h = context::bar_at(&text, sel).map(|bar| {
                let anchor = match &bar {
                    // 표는 머리 줄 위
                    Bar::Table(r) => r.start..text[r.clone()].find('\n').map_or(r.end, |i| r.start + i),
                    // 여러 줄 선택은 첫 줄 기준(화면 밖 끝 줄이 자리를 못 재게 하지 않는다)
                    Bar::Selection(r) => r.start..text[r.clone()].find('\n').map_or(r.end, |i| r.start + i),
                    other => other.range(),
                };
                (bar.shifted(base), anchor.start + base..anchor.end + base)
            });
            *state.cache.borrow_mut() = Some(((key.0, key.1.clone(), len), h.clone()));
            h
        }
    };
    let (bar, anchor) = hit?;
    // 표는 줄 하나하나의 자리(보이는 줄만)로 자리를 고른다 — 표 글을 덮지 않게([`table_spot`])
    let table_rows = match &bar {
        Bar::Table(r) => Some(table_rows(&editor, r, cx)),
        _ => None,
    };
    let rect = match &table_rows {
        Some(rows) => rows.lines.first().copied()?,
        None => editor.read(cx).range_to_bounds(&anchor)?,
    };
    let buttons: Vec<Button> = match bar {
        Bar::Selection(_) => vec![
            format_button("format.bold", Lucide::Bold, Format::Bold, tab, cx),
            format_button("format.italic", Lucide::Italic, Format::Italic, tab, cx),
            format_button("format.strike", Lucide::Strikethrough, Format::Strike, tab, cx),
            format_button("format.code", Lucide::Code, Format::Code, tab, cx),
            format_button("format.link", Lucide::Link, Format::Link, tab, cx),
        ],
        Bar::Table(_) => vec![
            action_button("table.edit", Lucide::Pen, Box::new(crate::insert::EditTable), cx),
            // 원본 문맥 도구의 행·열 넣기(캐럿 칸 기준 — CaretContext `MdPipeCellIndex`, 6차 B)
            action_button("table.row_below", Lucide::Rows3, Box::new(crate::insert::TableRowBelow), cx),
            action_button("table.col_right", Lucide::Columns3, Box::new(crate::insert::TableColRight), cx),
            action_button("table.fit", Lucide::UnfoldHorizontal, Box::new(crate::insert::FitTable), cx),
            action_button("table.compact", Lucide::FoldHorizontal, Box::new(crate::insert::CompactTable), cx),
            action_button("table.copy_tsv", Lucide::Copy, Box::new(crate::insert::CopyTableTsv), cx),
        ],
        // 수식 편집 창은 없앴다(2026-11-12) — 수식 위에는 버튼을 띄우지 않는다
        Bar::Math(_) => Vec::new(),
        Bar::Image(_) | Bar::Link(_) => vec![
            action_button("insert.link", Lucide::Pen, Box::new(crate::insert::EditLink), cx),
            action_button("go.follow_link", Lucide::ExternalLink, Box::new(crate::nav_links::FollowLink), cx),
        ],
    };
    let theme = cx.theme();
    let h = lumi_theme::layout::row_h(cx) + px(6.);
    let w = h * buttons.len() as f32 + px(8.);
    // 기준과 툴바 사이·본문 가장자리 여백
    let gap = lumi_theme::layout::gap_xs(cx);
    let (left, top) = match &table_rows {
        // 표: 표 글을 덮지 않는 자리(오른쪽 → 아래 → 위), 자리가 없으면 띄우지 않는다
        Some(rows) => {
            let view = editor.read(cx).input_bounds().intersect(&body);
            table_spot(rows, view, size(w, h), gap)?
        }
        // 그 밖: 기준 위, 위에 자리가 없으면 아래에, 좌우는 본문 안으로 당긴다
        None => {
            let above = rect.top() - h - gap;
            let top = if above >= body.top() { above } else { rect.bottom() + gap };
            (rect.left().max(body.left() + gap).min((body.right() - w - gap).max(body.left())), top)
        }
    };
    Some(
        h_flex()
            .id("md-context-bar")
            .debug_selector(|| "md-context-bar".into())
            .occlude()
            .absolute()
            .left(left - body.left())
            .top(top - body.top())
            .h(h)
            .px_1()
            .gap_0p5()
            .items_center()
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .rounded(theme.radius)
            .shadow_md()
            .children(buttons)
            .into_any_element(),
    )
}

/// 표의 보이는 줄 자리들.
pub(crate) struct TableRows {
    /// 보이는 표 줄의 사각형(위에서 아래 차례). 줄 끝이 꺾여 여러 줄이면 오른쪽 끝 = 편집기 끝으로 친다.
    pub lines: Vec<Bounds<Pixels>>,
    /// 머리 줄(표 첫 줄)이 보이는가.
    pub head: bool,
    /// 끝 줄이 보이는가.
    pub tail: bool,
}

/// 표 범위 `r` 의 줄들 가운데 화면에 보이는 것의 자리. 편집기 `range_to_bounds` 는 화면 위로 지나간 줄을 첫 보이는 줄 자리로 돌려주므로
/// (아래로 지나간 줄은 `None`) 다음 줄과 같은 높이에 놓인 줄은 화면 밖으로 친다.
fn table_rows(editor: &Entity<EditorState>, r: &Range<usize>, cx: &App) -> TableRows {
    let e = editor.read(cx);
    let rope = e.text();
    let (first, last) = (rope.offset_to_position(r.start.min(rope.len())).line as usize, rope.offset_to_position(r.end.min(rope.len())).line as usize);
    let right_edge = e.input_bounds().right();
    let mut found: Vec<(usize, Bounds<Pixels>)> = Vec::new();
    for line in first..=last {
        let (a, b) = (rope.line_start_offset(line), rope.line_end_offset(line));
        let Some(mut rect) = e.range_to_bounds(&(a..b)) else {
            if !found.is_empty() {
                break; // 아래로 화면을 지났다
            }
            continue;
        };
        let lh = e.range_to_bounds(&(a..a)).map_or(rect.size.height, |p| p.size.height);
        if rect.size.height > lh * 1.5 || rect.size.width < px(0.) {
            // 줄이 꺾였다: 세로는 한 줄 높이부터 끝까지, 가로는 편집기 끝까지 찬 것으로 본다
            let top = rect.origin.y.min(rect.origin.y + rect.size.height);
            rect = Bounds::from_corners(point(rect.origin.x.min(rect.origin.x + rect.size.width), top), point(right_edge, top + rect.size.height.abs().max(lh)));
        }
        // 화면 위로 지나간 줄은 첫 보이는 줄과 같은 자리를 받는다 — 앞의 것을 버린다
        if found.last().is_some_and(|(_, p)| p.origin.y == rect.origin.y) {
            found.pop();
        }
        found.push((line, rect));
    }
    TableRows {
        head: found.first().is_some_and(|(l, _)| *l == first),
        tail: found.last().is_some_and(|(l, _)| *l == last),
        lines: found.into_iter().map(|(_, b)| b).collect(),
    }
}

/// 표 문맥 툴바 자리(왼쪽 위). 표 글(보이는 줄)을 **덮지 않는** 첫 자리를 고른다(2026-11-14 — 표 머리 줄 위 줄을 덮던 결함):
/// ① 표 오른쪽(가장 긴 줄 끝 뒤, 머리 줄 높이 — 머리가 화면 위로 지나갔으면 보이는 첫 줄 높이) ② 표 아래(끝 줄이 보일 때) ③ 표 위(머리
/// 줄이 보일 때). 어느 자리도 `view`(편집기 보이는 영역) 안에 들지 않으면 `None`(띄우지 않는다 — 같은 명령은 메뉴·문맥 메뉴에 있다).
pub(crate) fn table_spot(rows: &TableRows, view: Bounds<Pixels>, bar: Size<Pixels>, gap: Pixels) -> Option<(Pixels, Pixels)> {
    let first = rows.lines.first()?;
    let right = rows.lines.iter().map(|b| b.right()).fold(first.right(), Pixels::max);
    let left = rows.lines.iter().map(|b| b.left()).fold(first.left(), Pixels::min);
    let top = first.top();
    let bottom = rows.lines.iter().map(|b| b.bottom()).fold(first.bottom(), Pixels::max);
    let fits_x = |x: Pixels| x >= view.left() + gap && x + bar.width <= view.right() - gap;
    let fits_y = |y: Pixels| y >= view.top() && y + bar.height <= view.bottom();
    // ① 오른쪽
    let x = right + gap * 2.0;
    let y = top.max(view.top() + gap).min(view.bottom() - bar.height - gap);
    if fits_x(x) && fits_y(y) {
        return Some((x, y));
    }
    let x = left.max(view.left() + gap).min(view.right() - bar.width - gap);
    // ② 아래
    if rows.tail && fits_y(bottom + gap) && fits_x(x) {
        return Some((x, bottom + gap));
    }
    // ③ 위
    if rows.head && fits_y(top - bar.height - gap) && fits_x(x) {
        return Some((x, top - bar.height - gap));
    }
    None
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.register(
        ActionSpec::new("view.context_bar", ToggleContextBar)
            .menu(lumi_shell::actions::menus::VIEW, 160)
            .checked(enabled),
    )?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &ToggleContextBar, cx| {
        lumi_shell::update_app_prefs::<Prefs>(cx, |p| p.nav.context_bar = !p.nav.context_bar);
        lumi_shell::refresh_menus(cx);
        if let Some(a) = crate::area::AreaHandle::get(cx) {
            a.update(cx, |_, cx| cx.notify());
        }
    });
}

