//! 명령 팔레트 화면: 포크 `Command`(찾기 입력 + 가상 목록 + 키 이동)를 제목 표시줄 찾기 칸 아래 대화상자로 띄운다.
//!
//! - 위 줄: 정렬 칩 [추천] [기능별] [이름순](Tab / Shift+Tab 으로 차례로 바꾼다, 설정 `[palette] sort`에 기억).
//! - 줄: 왼쪽 이름(일치 글자 굵게), 오른쪽 범주 배지(최상위 메뉴 이름) + 단축키 키캡. 지금 쓸 수 없는 명령은 흐리다(고를 수 없다).
//! - 목록 짜기는 [`super::model::arrange`](화면 없음). 후보(제목·범주·단축키·켜짐)는 팔레트를 열 때 한 번 모은다.
//! - 질의·정렬이 같으면 지은 줄을 그대로 다시 쓴다(줄 배치 열쇠 → 포크가 줄을 다시 재지 않는다).
//! - 실행하면 그 명령을 최근 목록 맨 앞에(`[palette] recent`). 메뉴·단축키로 실행한 것은 넣지 않는다(복사·저장 같은 키가
//!   목록을 덮는다 — VS Code 의 "최근에 사용한 명령"도 팔레트 실행만 센다).

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _,
    button::Button,
    command::{Command, CommandGroup, CommandItem, CommandState},
    h_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout;

use super::model::{self, Candidate, Headings, Section};
use super::prefs::PaletteSort;
use crate::chrome::{self, Tone};
use crate::prefs::{shell_prefs, update_shell_prefs};
use crate::registry::ActionRegistry;

/// 팔레트 안 키 문맥(정렬 바꾸기 Tab / Shift+Tab).
pub const KEY_CONTEXT: &str = "LumiPalette";

gpui_kit::actions!(
    lumi_palette,
    [
        /// 다음 정렬 방식.
        NextSort,
        /// 이전 정렬 방식.
        PrevSort,
    ]
);

/// 키를 건다. [`crate::init`]이 한 번 부른다. 입력란(한 줄)은 Tab 을 넘기므로 이 문맥이 받는다.
pub(crate) fn install(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", NextSort, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-tab", PrevSort, Some(KEY_CONTEXT)),
    ]);
}

/// 후보 하나의 화면 쪽 덧붙임(실행 액션·키캡).
struct Extra {
    action: Box<dyn Action>,
    /// GPUI 키 표기(`ctrl-k ctrl-s`). 없으면 키캡 없음.
    keystrokes: Option<String>,
}

/// 지은 목록(질의·정렬이 같으면 다시 쓴다).
struct Built {
    query: String,
    sort: PaletteSort,
    groups: Vec<CommandGroup>,
    /// 묶음 → 줄 → 후보 번호(실행 기록용).
    map: Vec<Vec<usize>>,
    count: usize,
}

/// 팔레트 한 번 연 동안의 상태.
pub(crate) struct Session {
    cands: Vec<Candidate>,
    extras: Vec<Extra>,
    query: String,
    built: Option<Built>,
}

impl Session {
    /// 지금 질의·정렬의 목록을 (필요하면 지어서) 돌려준다.
    fn ensure(&mut self, sort: PaletteSort, recent: &[String], cx: &App) -> &Built {
        let fresh = self.built.as_ref().is_some_and(|b| b.query == self.query && b.sort == sort);
        if !fresh {
            let sections = model::arrange(&self.cands, recent, &self.query, sort, &Headings { recent: &t!("shell.palette.recent") });
            self.built = Some(self.build(&sections, sort, cx));
        }
        self.built.as_ref().expect("방금 지음")
    }

    fn build(&self, sections: &[Section], sort: PaletteSort, cx: &App) -> Built {
        let recent_label = t!("shell.palette.recent").to_string();
        let mut groups = Vec::with_capacity(sections.len());
        let mut map = Vec::with_capacity(sections.len());
        let mut seen = std::collections::BTreeSet::new();
        for (si, s) in sections.iter().enumerate() {
            // 범주 머리가 달린 묶음(기능별) 안에서는 범주 배지를 되풀이하지 않는다. 최근 사용·평평한 목록은 배지를 보인다.
            let group_is_category = s.heading.as_ref().is_some_and(|h| *h != recent_label);
            let mut g = CommandGroup::new();
            if let Some(h) = &s.heading {
                g = g.label(h.clone());
            }
            let mut rows = Vec::with_capacity(s.rows.len());
            for r in &s.rows {
                seen.insert(r.cand);
                rows.push(r.cand);
                g = g.item(self.item(r, (si, group_is_category), &self.query, cx));
            }
            groups.push(g);
            map.push(rows);
        }
        Built { query: self.query.clone(), sort, groups, map, count: seen.len() }
    }

    fn item(&self, r: &model::Row, (section, in_category): (usize, bool), query: &str, _cx: &App) -> CommandItem {
        let c = &self.cands[r.cand];
        let x = &self.extras[r.cand];
        let title: SharedString = c.title.clone().into();
        let category: Option<SharedString> = (!in_category).then(|| c.category.clone().into());
        let keystrokes = x.keystrokes.clone();
        let ranges = highlight_ranges(&c.title, &r.highlights);
        let id = c.id.clone();
        CommandItem::new()
            .label(title.clone())
            .action(x.action.boxed_clone())
            .disabled(!c.enabled)
            // 같은 질의·묶음·명령이면 같은 줄(높이가 같다)
            .layout_key(format!("{query}\u{1}{section}\u{1}{id}"))
            .child(move |_, cx| row_content(&id, &title, &ranges, category.clone(), keystrokes.as_deref(), cx))
    }
}

/// 강조 글자 번호(char) → 바이트 구간(이어진 글자는 한 구간).
fn highlight_ranges(title: &str, chars: &[usize]) -> Vec<std::ops::Range<usize>> {
    if chars.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    for (ci, (bi, ch)) in title.char_indices().enumerate() {
        if chars.contains(&ci) {
            let end = bi + ch.len_utf8();
            match out.last_mut() {
                Some(last) if last.end == bi => last.end = end,
                _ => out.push(bi..end),
            }
        }
    }
    out
}

/// 줄 내용: 이름(일치 글자 굵게) …… 범주 배지 · 키캡.
fn row_content(
    id: &str,
    title: &SharedString,
    ranges: &[std::ops::Range<usize>],
    category: Option<SharedString>,
    keystrokes: Option<&str>,
    cx: &App,
) -> AnyElement {
    let strong = HighlightStyle { font_weight: Some(FontWeight::SEMIBOLD), ..Default::default() };
    let text = StyledText::new(title.clone()).with_highlights(ranges.iter().map(|r| (r.clone(), strong)));
    let sel = format!("lumi-palette-row-{id}");
    h_flex()
        .w_full()
        .min_w_0()
        .gap(layout::gap_md(cx))
        .items_center()
        .debug_selector(move || sel.clone())
        .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(text))
        .when_some(category, |d, cat| d.child(chrome::badge(cat, Tone::Neutral, cx)))
        .when_some(keystrokes, |d, k| d.child(crate::keymap::keycaps_element(k, cx)))
        .into_any_element()
}

/// 레지스트리에서 후보를 모은다(팔레트를 열 때 한 번). `focus` = 팔레트를 열기 전 초점(그 자리에서 이기는 단축키를 보인다).
fn gather(focus: Option<&FocusHandle>, window: &Window, cx: &App) -> (Vec<Candidate>, Vec<Extra>) {
    let reg = ActionRegistry::global(cx);
    let tr = lumi_i18n::global();
    let tops = reg.top_menus();
    let other = t!("shell.palette.other").to_string();
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    let mut cands = Vec::new();
    let mut extras = Vec::new();
    for spec in reg.specs().iter().filter(|s| s.in_palette()) {
        // 동적 제목: 팔레트 제목이 먼저, 없으면 메뉴 동적 이름. `None` = 빈 칸이라 뺀다.
        let title = match spec.dynamic_palette_title(cx).or_else(|| spec.dynamic_title(cx)) {
            Some(Some(t)) => t,
            Some(None) => continue,
            None => reg.title(spec.id(), tr),
        };
        let place = spec.menu_placements().next();
        let (category, group_rank, menu_key) = match place {
            Some(p) => {
                let top = p.path.split('/').next().unwrap_or(&p.path);
                let rank = tops.iter().position(|t| t == top).unwrap_or(usize::MAX - 1);
                let mut key = Vec::new();
                let mut prefix = top.to_string();
                for seg in p.path.split('/').skip(1) {
                    prefix.push('/');
                    prefix.push_str(seg);
                    key.push(reg.menu_path_order(&prefix).unwrap_or(0));
                }
                key.push(p.order);
                (reg.menu_title(top, tr), rank, key)
            }
            None => (other.clone(), usize::MAX, Vec::new()),
        };
        // 단축키: 열기 전 초점 자리에서 이기는 키 → 문맥 없는 키 → 문맥과 상관없이 마지막에 등록된 키(메뉴 키캡과 같은 규칙)
        let action = spec.action();
        let binding = focus
            .and_then(|f| window.highest_precedence_binding_for_action_in(action, f))
            .or_else(|| window.highest_precedence_binding_for_action_in_context(action, KeyContext::default()))
            .or_else(|| keymap.bindings_for_action(action).next_back().cloned());
        let strokes: Vec<Keystroke> = binding.map(|b| b.keystrokes().iter().map(|k| k.inner().clone()).collect()).unwrap_or_default();
        let mut keys = Vec::new();
        let keystrokes = (!strokes.is_empty()).then(|| {
            let gpui = strokes.iter().map(|k| k.unparse()).collect::<Vec<_>>().join(" ");
            let shown = strokes
                .iter()
                .map(|k| gpui_kit::component::lumi_keycap::keycap_parts(k).join("+"))
                .collect::<Vec<_>>()
                .join(" ");
            keys.push(gpui.clone());
            keys.push(shown);
            gpui
        });
        cands.push(Candidate {
            id: spec.id().to_string(),
            title,
            category,
            group_rank,
            menu_key,
            keys,
            enabled: spec.is_enabled(cx),
        });
        extras.push(Extra { action: action.boxed_clone(), keystrokes });
    }
    (cands, extras)
}

/// 실행한 명령을 최근 목록 맨 앞에.
pub fn record_recent(cx: &mut App, id: &str) {
    let id = id.to_string();
    update_shell_prefs(cx, move |p| p.palette.record(&id));
}

/// 정렬을 바꾼다(설정에 기억).
fn set_sort(cx: &mut App, sort: PaletteSort) {
    update_shell_prefs(cx, |p| p.palette.sort = sort);
}

/// 팔레트를 연다. `state` = 워크벤치가 쥔 팔레트 상태, `anchor` = 제목 표시줄 찾기 칸, `on_closed` = 닫힐 때.
pub(crate) fn open(
    state: Entity<CommandState>,
    anchor: Bounds<Pixels>,
    on_closed: Rc<dyn Fn(&mut App)>,
    window: &mut Window,
    cx: &mut App,
) {
    let focus = window.focused(cx);
    let (cands, extras) = gather(focus.as_ref(), window, cx);
    let session = Rc::new(RefCell::new(Session { cands, extras, query: String::new(), built: None }));
    let focus_on_mount = Rc::new(std::cell::Cell::new(true));
    let width = crate::dialog_kit::DialogWidth::M.px(cx);
    window.open_dialog(cx, move |dialog, _, cx| {
        let state = state.clone();
        let session = session.clone();
        let focus_on_mount = focus_on_mount.clone();
        let closed = on_closed.clone();
        let closed_btn = on_closed.clone();
        let closed_ok = on_closed.clone();
        dialog
            .w(width)
            .margin_top(anchor.bottom() + layout::gap_sm(cx))
            .left(anchor.right() - width)
            .close_button(false)
            .p_0()
            .on_close(move |_, _, cx| closed(cx))
            .content(move |content, window, cx| {
                if focus_on_mount.replace(false) {
                    let state = state.clone();
                    window.defer(cx, move |window, cx| state.read(cx).focus_handle(cx).focus(window, cx));
                }
                let (sort, recent) = {
                    let p = &shell_prefs(cx).palette;
                    (p.sort, p.recent.clone())
                };
                let (groups, count) = {
                    let mut s = session.borrow_mut();
                    let b = s.ensure(sort, &recent, cx);
                    (b.groups.clone(), b.count)
                };
                let query_session = session.clone();
                let confirm_session = session.clone();
                let closed_ok = closed_ok.clone();
                let closed_btn = closed_btn.clone();
                let header_state = state.clone();
                let mut command = Command::new(&state)
                    .bordered(false)
                    .rounded(cx.theme().radius_lg)
                    .header(move |_, _, cx| sort_chips(sort, header_state.clone(), cx))
                    .footer(move |_, _, cx| footer(count, closed_btn.clone(), cx))
                    .filterable(false)
                    .placeholder(t!("shell.palette.placeholder"))
                    .max_h(layout::control_row_h(cx) * 15.)
                    .empty(|_, _, cx| div().p(layout::pad_x(cx)).text_ui().child(t!("shell.palette.empty")))
                    .on_query(move |q, window, _| {
                        query_session.borrow_mut().query = q.to_string();
                        window.refresh();
                    })
                    .on_confirm(move |ix, window, cx| {
                        let id = {
                            let s = confirm_session.borrow();
                            s.built.as_ref().and_then(|b| b.map.get(ix.section)?.get(ix.row).map(|&c| s.cands[c].id.clone()))
                        };
                        if let Some(id) = id {
                            record_recent(cx, &id);
                        }
                        closed_ok(cx);
                        window.close_dialog(cx);
                    });
                for g in groups {
                    command = command.group(g);
                }
                content.child(
                    div()
                        .key_context(KEY_CONTEXT)
                        .on_action(|_: &NextSort, window, cx| {
                            set_sort(cx, shell_prefs(cx).palette.sort.cycle(1));
                            window.refresh();
                        })
                        .on_action(|_: &PrevSort, window, cx| {
                            set_sort(cx, shell_prefs(cx).palette.sort.cycle(-1));
                            window.refresh();
                        })
                        .child(command),
                )
            })
    });
}

/// 위 줄: 정렬 칩 셋.
fn sort_chips(current: PaletteSort, state: Entity<CommandState>, cx: &App) -> AnyElement {
    let tip = t!("shell.palette.sort.tip").to_string();
    h_flex()
        .w_full()
        .flex_none()
        .px(layout::pad_x(cx))
        .py(layout::gap_sm(cx))
        .gap(layout::gap_sm(cx))
        .items_center()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(div().text_small().text_color(cx.theme().muted_foreground).child(t!("shell.palette.sort")))
        .children(PaletteSort::ALL.into_iter().map(|s| {
            let state = state.clone();
            let name = format!("lumi-palette-sort-{}", s.key());
            chrome::chip(SharedString::from(name.clone()))
                .label(t!(&format!("shell.palette.sort.{}", s.key())))
                .selected(s == current)
                .debug_selector(name)
                .build(cx)
                .tooltip_with_action(tip.clone(), &NextSort, Some(KEY_CONTEXT))
                .on_click(move |_, window, cx| {
                    set_sort(cx, s);
                    // 단추가 초점을 가져가지 않게 입력란으로 돌린다
                    state.read(cx).focus_handle(cx).focus(window, cx);
                    window.refresh();
                })
        }))
        .into_any_element()
}

/// 아래 줄: 개수·조작 안내 · [닫기].
fn footer(count: usize, closed: Rc<dyn Fn(&mut App)>, cx: &App) -> AnyElement {
    h_flex()
        .w_full()
        .px(layout::row_pad_x(cx))
        .py(layout::gap_sm(cx))
        .gap(layout::gap_md(cx))
        .items_center()
        .justify_between()
        .border_t_1()
        .border_color(cx.theme().border)
        .child(div().text_small().text_color(cx.theme().muted_foreground).child(t!("shell.palette.count", count = count)))
        .child(
            Button::new("lumi-shell-palette-close").small().label(t!("shell.palette.close")).on_click(move |_, window, cx| {
                closed(cx);
                window.close_dialog(cx);
            }),
        )
        .into_any_element()
}
