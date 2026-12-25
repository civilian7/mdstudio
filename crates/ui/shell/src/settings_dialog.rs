//! 공용 설정 대화상자 틀(docs/74-settings-dialog.md): **왼쪽 범주 목록 + 오른쪽 설정 패널**, 대화상자 크기 고정.
//!
//! 모든 앱(SQLStudio·MDStudio·eGovStudio …)의 설정 대화상자가 같은 모양을 쓴다.
//!
//! - **크기 고정**: 폭 [`WIDTH`](= [`DialogWidth::L`], 680 — 2026-11-08 컴팩트하게: 예전 900), 범주·패널 높이 [`frame_height`](520). 둘 다 UI 글꼴 비례
//!   ([`layout::scale`])이고, 범주를 바꾸거나 오류 줄이 생겨도 변하지 않는다. 창이 작을 때만 창에 맞춰 줄인다(상한).
//! - **왼쪽 범주 목록**: 폭 [`nav_width`](150) — 가장 긴 범주 이름이 잘리면 그만큼 넓힌다(상한 240, [`fitted_nav_width`],
//!   2026-11-14 내보내기 창 「TextPack 파일(.textpack)」이 잘리던 결함). 넘치면 세로 스크롤바. 초점이 있으면 ↑/↓/Home/End 로 범주를 옮긴다.
//!   접근성: 목록 `List`(이름 `shell.settings.categories`) · 항목 `ListItem`(선택 상태).
//! - **오른쪽 패널**: **세로로만** 스크롤(공용 스크롤바). 가로는 숨김 — 내용은 폭에 맞춰 줄바꿈·말줄임해야 한다
//!   (`min_w_0`, `truncate`). 범주를 바꾸면 맨 위로 돌아간다.
//! - **오류 줄**: 패널 아래(틀 안)에 둔다 — 틀 높이가 고정이라 오류가 생겨도 대화상자 크기가 같다.
//! - **마지막 범주 기억**: 앱 키별로 세션 동안([`remembered`]). 목록에서 고를 때마다 기억한다.
//! - 선: 틀 위·아래 [`chrome::panel_divider`], 목록|패널 사이 [`chrome::vline`](안쪽 둥근 모서리·틈 없음).
//!
//! ```ignore
//! // 엔터티 상태
//! frame: SettingsFrame::new("sql-studio", cx),
//! // 열기: 처음 초점 = 범주 목록
//! let form = settings_dialog::form_dialog("HelpSettings", || t!("settings.title").into())
//!     .initial_focus(view.read(cx).frame.nav_focus());
//! // Render
//! let cats = Page::ALL.iter().map(|p| Category::new(p.id(), t!(p.title_key()))).collect::<Vec<_>>();
//! let weak = cx.weak_entity();
//! let frame = self.frame.render(&cats, selected, move |i, _, cx| { let _ = weak.update(cx, |d, cx| { d.page = Page::ALL[i]; cx.notify(); }); },
//!     body, errors, window, cx);
//! v_flex().child(frame).child(dialog_kit::button_row(cx).cancel(...))
//! ```

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::base::ElementExt as _;
use gpui_kit::component::{ActiveTheme as _, h_flex, scroll::ScrollableElement as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout;

use crate::chrome::{self, Line};
use crate::dialog_kit::{self, DialogWidth, FormDialog};

/// 설정 대화상자 폭(모든 앱 같다).
pub const WIDTH: DialogWidth = DialogWidth::L;
/// 범주 목록 폭(UI 13px 기준).
const NAV_W: f32 = 150.;
/// 범주 목록 + 패널 높이(UI 13px 기준).
const FRAME_H: f32 = 520.;
/// 창이 작을 때 틀 밖에 남겨 둘 높이(제목·단추 줄·대화상자 여백).
const WINDOW_ROOM: f32 = 200.;
/// 창이 아주 작아도 이만큼은 둔다.
const FRAME_MIN_H: f32 = 160.;
/// 범주 목록 키 문맥.
pub const NAV_CONTEXT: &str = "LumiSettingsNav";

fn ui(cx: &App) -> f32 {
    lumi_theme::ui_font_size(cx).as_f32()
}

/// 범주 목록 폭(글꼴 비례).
pub fn nav_width(cx: &App) -> Pixels {
    px(layout::scale(ui(cx), NAV_W))
}

/// 범주 목록이 넓어질 수 있는 끝(UI 13px 기준) — 오른쪽 패널이 너무 좁아지지 않게.
const NAV_MAX_W: f32 = 240.;

/// 범주 이름 하나를 자르지 않고 보이는 데 드는 목록 폭(글 폭 + 행 좌우 여백 + 여유).
pub fn nav_title_width(title: &str, window: &mut Window, cx: &App) -> Pixels {
    let size = lumi_theme::ui_font_size(cx);
    let text = crate::msgbox::text_w(title, size, FontWeight::NORMAL, window, cx);
    px((text + f32::from(layout::row_pad_x(cx)) * 2.0 + layout::scale(ui(cx), 4.0)).ceil())
}

/// 범주 목록 폭: 기본 [`nav_width`], 가장 긴 이름이 그보다 넓으면 맞춰 넓힌다(상한 [`NAV_MAX_W`]).
pub fn fitted_nav_width<'a>(titles: impl IntoIterator<Item = &'a str>, window: &mut Window, cx: &App) -> Pixels {
    let widest = titles.into_iter().map(|t| nav_title_width(t, window, cx)).fold(nav_width(cx), Pixels::max);
    widest.min(px(layout::scale(ui(cx), NAV_MAX_W)))
}

/// 범주 목록 + 패널 높이: 평소 [`FRAME_H`](글꼴 비례), 창이 작으면 창에 맞춰 줄인다.
pub fn frame_height(window: &Window, cx: &App) -> Pixels {
    let want = layout::scale(ui(cx), FRAME_H);
    let room = window.viewport_size().height.as_f32() - layout::scale(ui(cx), WINDOW_ROOM);
    px(want.min(room).max(layout::scale(ui(cx), FRAME_MIN_H)))
}

/// 설정 대화상자([`dialog_kit::form_dialog`] + 고정 폭). 바깥 누르기로 닫지 않고, F1 문맥이 필수인 것은 같다.
pub fn form_dialog(help: &'static str, title: impl Fn() -> SharedString + 'static) -> FormDialog {
    dialog_kit::form_dialog(help, title).width(WIDTH)
}

/// **저장·취소 방식(트랜잭션) 설정 대화상자 — 옵트인.** 이 틀의 기본은 값이 바뀌는 즉시 저장·반영(확인 단추 없음)이고, 앱이
/// 이 함수로 감싸면 [저장]·[취소] 방식이 된다(MDStudio).
///
/// - 열 때([`prefs::begin_prefs_txn`]): 설정 전체(셸 + 앱)를 사본으로 잡고 **디스크 저장을 미룬다**. 값은 메모리에서 바로 바뀌어
///   화면에 미리 보인다(글꼴·편집기 모양 …).
/// - **[저장]·Enter**: `can_save`가 `true`(틀린 칸이 없음)일 때만 미뤄 둔 저장을 한 번에 건다. `false`면 열린 채.
/// - **[취소]·Esc·×**: 사본으로 되돌리고(파일은 건드리지 않는다) 바뀐 값이 있었으면 `restored`를 부른다 — 앱이 화면 반영 훅
///   (글꼴·편집기 모양·서버 …)을 다시 거는 자리. 값이 바뀐 적이 없으면 부르지 않는다.
/// - 되돌릴 수 **없는** 명시 동작(키 저장소 쓰기·파일 연결 등록처럼 단추로 바로 하는 것)은 이 틀 밖이다. 문구로 그렇게 알린다.
///
/// 단추 줄은 [`save_cancel_row`]. 이미 [`FormDialog::on_submit`]·[`FormDialog::on_cancel`]을 걸었으면 이 함수가 덮어쓴다.
pub fn transactional(
    form: FormDialog,
    can_save: impl Fn(&App) -> bool + 'static,
    restored: impl Fn(&mut App) + 'static,
    cx: &mut App,
) -> FormDialog {
    crate::prefs::begin_prefs_txn(cx);
    form.on_submit(move |_, cx| {
        if !can_save(cx) {
            return false;
        }
        crate::prefs::commit_prefs_txn(cx);
        true
    })
    .on_cancel(move |_, cx| {
        if crate::prefs::rollback_prefs_txn(cx) {
            restored(cx);
            // 되돌린 단추 줄 구성(도구 모음·활동 바·상태 표시줄 …)을 바로 다시 그린다
            cx.refresh_windows();
        }
    })
}

/// [확인] [취소] 단추 줄(한국식 순서, 오른쪽 정렬). 2026-11-13 사용자: 대화상자 버튼은 표준 이름 — 전에는 [저장][취소]였다(선택자는 그대로). `left`는 왼쪽 끝 보조 단추(예: 설정 파일 열기). 저장은 `submit`
/// ([`FormDialog::submitter`])의 주 동작 = [`transactional`]의 `can_save` 검사 뒤 저장.
pub fn save_cancel_row(submit: &dialog_kit::FormSubmit, left: impl IntoElement, cx: &App) -> dialog_kit::ButtonRow {
    dialog_kit::button_row_with_left(left, cx)
        .ok(submit.button("lumi-settings-save", lumi_i18n::t!("common.ok")))
        .cancel(dialog_kit::cancel_button("lumi-settings-cancel"))
}

/// 범주 하나.
#[derive(Clone, Debug)]
pub struct Category {
    /// 고정 ID(기억·시험 선택자 `lumi-settings-cat-<id>`).
    pub id: SharedString,
    /// 화면 이름(번역된 글).
    pub title: SharedString,
}

impl Category {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self { id: id.into(), title: title.into() }
    }
}

/// 앱별 마지막 범주(세션 동안).
#[derive(Default)]
struct Remembered(HashMap<&'static str, SharedString>);

impl Global for Remembered {}

/// 앱 `key`의 설정 대화상자에서 마지막으로 고른 범주 ID.
pub fn remembered(key: &str, cx: &App) -> Option<SharedString> {
    cx.try_global::<Remembered>().and_then(|r| r.0.get(key).cloned())
}

/// 범주를 기억한다(목록에서 고르면 틀이 부른다. `open_page`처럼 코드로 쪽을 정할 때 앱이 불러도 된다).
pub fn remember(key: &'static str, id: SharedString, cx: &mut App) {
    cx.default_global::<Remembered>().0.insert(key, id);
}

/// 틀 상태: 앱 설정 대화상자 엔터티가 쥔다.
pub struct SettingsFrame {
    key: &'static str,
    nav_focus: FocusHandle,
    nav_scroll: ScrollHandle,
    body_scroll: ScrollHandle,
    body_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    last: Rc<Cell<Option<usize>>>,
    /// 그룹형 패널(`dialog_kit::group`): 항목을 그룹 이름보다 안쪽으로 들여 쓴다. 기본 거짓.
    grouped: bool,
}

type Pick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

impl SettingsFrame {
    /// `key`: 앱 이름(범주 기억 키, 예 `"sql-studio"`).
    pub fn new(key: &'static str, cx: &mut App) -> Self {
        Self {
            key,
            nav_focus: cx.focus_handle(),
            nav_scroll: ScrollHandle::new(),
            body_scroll: ScrollHandle::new(),
            body_bounds: Rc::default(),
            last: Rc::default(),
            grouped: false,
        }
    }

    /// 패널을 그룹형으로 그린다: 그룹 머리(`dialog_kit::group`)는 왼쪽 끝, 항목은 `dialog_kit::group_indent` 만큼 안쪽.
    pub fn grouped(mut self) -> Self {
        self.grouped = true;
        self
    }

    /// 범주 목록 초점(대화상자 처음 초점으로 쓴다).
    pub fn nav_focus(&self) -> FocusHandle {
        self.nav_focus.clone()
    }

    /// 오른쪽 패널 스크롤(시험·코드로 칸을 보이게 할 때).
    pub fn body_scroll(&self) -> &ScrollHandle {
        &self.body_scroll
    }

    /// 마지막으로 그린 오른쪽 패널(스크롤 영역) 자리. 시험이 가로 넘침을 볼 때 쓴다.
    pub fn body_bounds(&self) -> Option<Bounds<Pixels>> {
        self.body_bounds.get()
    }

    /// 오른쪽 패널을 꽉 채우는 쪽 높이(패널 높이 − 위아래 여백): 목록이 스스로 스크롤하는 쪽(단축키·도구 모음·단추)이 쓴다.
    /// 패널 스크롤과 겹치지 않게 이 높이로 감싼다. 아직 그리지 않았으면 틀 높이로 어림한다.
    pub fn fill_height(&self, window: &Window, cx: &App) -> Pixels {
        let pad = dialog_kit::group_gap(cx);
        let panel = self.body_bounds().map(|b| b.size.height).unwrap_or_else(|| frame_height(window, cx) - layout::LINE);
        (panel - pad * 2. - layout::LINE).max(Pixels::ZERO)
    }

    /// 범주 목록 + 오른쪽 패널 + (있으면) 오류 줄을 그린다. 높이는 [`frame_height`]로 고정.
    ///
    /// `on_select(i)`: 목록 누르기·↑/↓ 로 범주 `i`를 고를 때(앱이 쪽을 바꾸고 `notify`). 기억은 틀이 한다.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &self,
        cats: &[Category],
        selected: usize,
        on_select: impl Fn(usize, &mut Window, &mut App) + 'static,
        body: impl IntoElement,
        below: Vec<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let n = cats.len();
        let selected = selected.min(n.saturating_sub(1));
        let nav_w = fitted_nav_width(cats.iter().map(|c| c.title.as_ref()), window, cx);
        // 쪽이 바뀌면 패널을 맨 위로, 목록은 고른 항목이 보이게
        if self.last.get() != Some(selected) {
            if self.last.get().is_some() {
                self.body_scroll.set_offset(Point::default());
            }
            self.last.set(Some(selected));
            self.nav_scroll.scroll_to_item(selected);
        }
        let ids: Rc<[SharedString]> = cats.iter().map(|c| c.id.clone()).collect();
        let key = self.key;
        let on_select = Rc::new(on_select);
        let pick: Pick = Rc::new(move |i, window, cx| {
            if let Some(id) = ids.get(i) {
                remember(key, id.clone(), cx);
                on_select(i, window, cx);
            }
        });
        let focused = self.nav_focus.is_focused(window);
        let hover = cx.theme().list_hover;
        let rows = cats.iter().enumerate().map(|(i, c)| {
            let (pick, focus) = (pick.clone(), self.nav_focus.clone());
            let id = c.id.clone();
            let on = i == selected;
            h_flex()
                .id(("lumi-settings-cat", i))
                .debug_selector(move || format!("lumi-settings-cat-{id}"))
                .role(Role::ListItem)
                .aria_label(c.title.clone())
                .aria_selected(on)
                .w_full()
                .min_w_0()
                .h(layout::control_row_h(cx))
                .px(layout::row_pad_x(cx))
                .items_center()
                .text_ui()
                .when_some(chrome::row_bg(on, focused, cx), |r, bg| r.bg(bg))
                .when(!on, |r| r.hover(move |s| s.bg(hover)))
                .child(div().min_w_0().truncate().child(c.title.clone()))
                .on_click(move |_, window, cx| {
                    focus.focus(window, cx);
                    pick(i, window, cx);
                })
        });
        let key_pick = pick.clone();
        let nav = div()
            .id("lumi-settings-nav")
            .debug_selector(|| "lumi-settings-nav".into())
            .key_context(NAV_CONTEXT)
            .track_focus(&self.nav_focus)
            .role(Role::List)
            .aria_label(SharedString::from(lumi_i18n::t!("shell.settings.categories")))
            .relative()
            .flex_none()
            .w(nav_w)
            .h_full()
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                if n == 0 || ev.keystroke.modifiers.modified() {
                    return;
                }
                let to = match ev.keystroke.key.as_str() {
                    "up" => selected.saturating_sub(1),
                    "down" => (selected + 1).min(n - 1),
                    "home" => 0,
                    "end" => n - 1,
                    _ => return,
                };
                cx.stop_propagation();
                if to != selected {
                    key_pick(to, window, cx);
                }
            })
            .child(
                div()
                    .id("lumi-settings-nav-list")
                    .size_full()
                    .overflow_y_scroll()
                    .overflow_x_hidden()
                    .track_scroll(&self.nav_scroll)
                    .py(layout::gap_sm(cx))
                    .children(rows),
            )
            .vertical_scrollbar(&self.nav_scroll);
        let pad = dialog_kit::group_gap(cx);
        let bounds = self.body_bounds.clone();
        let panel = div()
            .id("lumi-settings-body-wrap")
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                div()
                    .id("lumi-settings-body")
                    .debug_selector(|| "lumi-settings-body".into())
                    .size_full()
                    .overflow_y_scroll()
                    .overflow_x_hidden()
                    .track_scroll(&self.body_scroll)
                    .on_prepaint(move |b, _, _| bounds.set(Some(b)))
                    .child(v_flex().w_full().min_w_0().px(pad).py(pad).when(self.grouped, |d| d.pl(pad + dialog_kit::group_indent(cx))).child(body)),
            )
            .vertical_scrollbar(&self.body_scroll);
        let has_below = !below.is_empty();
        let right = v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(panel)
            .when(has_below, |d| {
                d.child(chrome::panel_divider(Line::Inner, cx))
                    .child(v_flex().flex_none().w_full().min_w_0().px(pad).py(layout::gap_sm(cx)).gap(layout::gap_sm(cx)).children(below))
            });
        v_flex()
            .id("lumi-settings-frame")
            .debug_selector(|| "lumi-settings-frame".into())
            .w_full()
            .min_w_0()
            .flex_none()
            .h(frame_height(window, cx))
            // 위쪽 선은 그리지 않는다(제목줄 바로 아래라 불필요했다, 2026-11-07 사용자 지적). 아래 선은 점선 푸터 위에 둔다.
            .child(h_flex().flex_1().min_h_0().w_full().min_w_0().child(nav).child(chrome::vline(Line::Inner, cx)).child(right))
            .child(chrome::panel_divider(Line::Inner, cx))
    }
}

/// 시험용 가로 넘침 판정: 그린 사각형(`(자리, 자르기 영역)`, 기기 px) 중 자르기 영역이 오른쪽 패널 안에 든 것이
/// 패널 오른쪽 끝을 넘으면 그 자리를 돌려준다(가로 스크롤 없이 잘리는 내용). `scale` = 창 배율.
pub fn horizontal_overflow(
    body: Bounds<Pixels>,
    scale: f32,
    quads: impl IntoIterator<Item = (Bounds<ScaledPixels>, Bounds<ScaledPixels>)>,
) -> Vec<Bounds<ScaledPixels>> {
    let b = body.scale(scale);
    let eps = ScaledPixels(1.0);
    let inside = |m: &Bounds<ScaledPixels>| {
        m.origin.x + eps >= b.origin.x
            && m.origin.y + eps >= b.origin.y
            && m.origin.x + m.size.width <= b.origin.x + b.size.width + eps
            && m.origin.y + m.size.height <= b.origin.y + b.size.height + eps
            && m.size.width > ScaledPixels(0.0)
            && m.size.height > ScaledPixels(0.0)
            // 패널이 자른 것만: 자르기 영역 오른쪽 끝 = 패널 오른쪽 끝(안쪽 다른 스크롤 영역이 자른 것·뒤 화면은 뺀다)
            && (m.origin.x + m.size.width - (b.origin.x + b.size.width)).0.abs() <= eps.0
    };
    // 보이는 사각형만(자르기 영역과 겹치는 것): 다른 스크롤 영역에서 굴려 숨은 것·빈 자르기 영역은 뺀다
    let visible = |q: &Bounds<ScaledPixels>, m: &Bounds<ScaledPixels>| {
        let i = q.intersect(m);
        i.size.width > ScaledPixels(0.0) && i.size.height > ScaledPixels(0.0)
    };
    quads
        .into_iter()
        .filter(|(q, m)| inside(m) && visible(q, m) && q.origin.x + q.size.width > b.origin.x + b.size.width + eps)
        .map(|(q, _)| q)
        .collect()
}

#[cfg(test)]
#[path = "tests/settings_dialog.rs"]
mod tests;
