//! 편집기 도구 모음 사용자 지정 창: 보기 > 편집기 도구 모음 사용자 지정...(`editor_toolbar.customize`)과 편집기 도구 모음
//! 우클릭 `사용자 지정...` 이 여는 **별도 창**.
//!
//! - **목록 하나**(2026-11-13 사용자: 「편집기 도구 모음 버튼만 남김 — 현재 보여주는 항목엔 체크표시」): 편집기 도구 모음에 올릴 수
//!   있는 명령 전부를 한 목록으로 보이고, 지금 줄에 나오는 것에 체크한다. 차례 = 기본 버튼(밴드 차례, 밴드 사이 구분선) → 그 밖에
//!   올릴 수 있는 명령(메뉴 차례). 후보는 문서를 고치는 명령뿐이다(`bands::register_handlers` 의 후보 규칙).
//! - **[기본값으로] … [확인] [취소]**: 체크를 바꿔도 **[확인]을 눌러야** 주 창의 도구 모음이 바뀐다(설정 `[editor_toolbar]` 에 쓴다).
//!   [취소]·Esc·× 는 버린다. [기본값으로]는 목록의 체크만 기본으로 돌린다(이것도 [확인]을 눌러야 반영).
//! - **순서 바꾸기**(2026-11-13 사용자): 줄을 끌어 놓거나, 줄을 고른 뒤 Ctrl+↑/Ctrl+↓. 같은 묶음 안에서만 움직인다(기본 버튼은
//!   자기 밴드 안, 그 밖의 명령은 그 밖의 명령끼리 — 공용 `ToolbarEditor` 와 같은 규칙). 목록 차례 = 도구 모음 차례이고, 이것도
//!   사본만 고친다([확인]을 눌러야 반영). 줄을 누르면 고르기, 체크 상자(또는 Space)가 보임을 바꾼다. ↑/↓ 는 고른 줄을 옮긴다.
//! - 공용 「도구 모음·버튼」 화면(`lumi_shell::buttons_page`)은 그대로 두고 여기서 따로 만든다. 캡션바는 도움말 창과 같은 공용
//!   캡션바(`lumi_shell::workbench::window_caption`). 창은 하나만 — 다시 부르면 앞으로 가져온다.

use std::collections::BTreeSet;

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, TitleBar, button::Button, checkbox::Checkbox, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::reorder::{self, ReorderDrag};
use lumi_shell::toolbar_custom::{Candidate, Piece, Slot, Target, ToolbarPrefs, arrange, orders_for_sequence};
use lumi_shell::{ActionRegistry, chrome, dialog_kit};
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout::{self, IconSize};

/// 목록 오른쪽에 스크롤바 몫으로 비워 두는 폭.
const SCROLLBAR_LANE: f32 = 14.;

/// 끌기 범위 이름(다른 목록의 끌기와 섞이지 않게).
const DRAG_SCOPE: &str = "md-etbwin";

/// 열려 있는 창(하나만).
#[derive(Default)]
struct Open(Option<(AnyWindowHandle, WeakEntity<View>)>);
impl Global for Open {}

struct View {
    /// 올릴 수 있는 명령, 목록 차례 = 도구 모음 차례(기본 버튼 — 밴드 차례·밴드 안은 고친 순서, 그다음 올린 명령 — 올린 순서,
    /// 끝에 아직 올리지 않은 명령 — 메뉴 차례).
    cands: Vec<Candidate>,
    /// 고치는 중인 사본. [확인]을 눌러야 설정에 쓴다.
    prefs: ToolbarPrefs,
    /// 고른 줄(명령 ID). Ctrl+↑/↓ 가 이 줄을 옮긴다.
    sel: Option<SharedString>,
    /// 다음에 그릴 때 고른 줄이 보이게 스크롤한다(키로 옮겼을 때).
    reveal: bool,
    focus: FocusHandle,
    scroll: ScrollHandle,
}

/// 목록 차례로 정리한 후보: 기본 버튼(밴드 차례, 밴드 안은 `prefs.order`) → 올린 명령(`prefs.added` 순서) → 그 밖(받은 차례).
fn sorted(all: Vec<Candidate>, prefs: &ToolbarPrefs) -> Vec<Candidate> {
    let (mut defaults, extras): (Vec<Candidate>, Vec<Candidate>) = all.into_iter().partition(|c| c.default.is_some());
    // 도구 모음과 같은 배치 함수로 차례를 얻는다(숨긴 것도 목록에는 나오므로 순서 재정의만 넘긴다)
    let all_shown = ToolbarPrefs { order: prefs.order.clone(), ..Default::default() };
    let pieces = defaults.iter().filter_map(|c| c.default.as_ref().map(|(g, o)| (g.clone(), *o, Piece::<()>::Action(c.id.clone())))).collect();
    let ids: Vec<SharedString> = arrange(pieces, &all_shown)
        .into_iter()
        .filter_map(|s| match s {
            Slot::Action(id) => Some(id),
            _ => None,
        })
        .collect();
    defaults.sort_by_key(|c| ids.iter().position(|i| *i == c.id));
    let (mut on, off): (Vec<Candidate>, Vec<Candidate>) = extras.into_iter().partition(|c| prefs.added.iter().any(|a| a == c.id.as_ref()));
    on.sort_by_key(|c| prefs.added.iter().position(|a| a == c.id.as_ref()));
    defaults.into_iter().chain(on).chain(off).collect()
}

/// 놓을 수 있는가: `from` 줄을 `to` 줄 앞(`to` = 길이면 맨 끝)으로. 같은 묶음 안에서만(묶음 = 기본 버튼의 밴드, 그 밖의 명령은
/// 한 묶음).
fn drop_allowed(groups: &[Option<SharedString>], from: usize, to: usize) -> bool {
    if from >= groups.len() || to > groups.len() || to == from || to == from + 1 {
        return false;
    }
    let g = &groups[from];
    (to < groups.len() && &groups[to] == g) || (to > 0 && &groups[to - 1] == g)
}

impl View {
    fn new(cx: &mut Context<Self>) -> Self {
        let prefs = Target::EditorToolbar.prefs(cx);
        let cands = sorted(lumi_shell::toolbar_custom::editor_candidates(cx), &prefs);
        Self { cands, prefs, sel: None, reveal: false, focus: cx.focus_handle(), scroll: ScrollHandle::new() }
    }

    fn shows(&self, c: &Candidate) -> bool {
        self.prefs.shows(&c.id, c.default.is_some())
    }

    fn groups(&self) -> Vec<Option<SharedString>> {
        self.cands.iter().map(|c| c.default.as_ref().map(|(g, _)| g.clone())).collect()
    }

    fn sel_index(&self) -> Option<usize> {
        let sel = self.sel.as_ref()?;
        self.cands.iter().position(|c| c.id == *sel)
    }

    fn toggle(&mut self, id: &str, cx: &mut Context<Self>) {
        let default = self.cands.iter().any(|c| c.id.as_ref() == id && c.default.is_some());
        self.prefs.toggle(id, default);
        self.commit_order();
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        let known: BTreeSet<String> = self.cands.iter().map(|c| c.id.to_string()).collect();
        self.prefs.reset(&known);
        self.cands = sorted(std::mem::take(&mut self.cands), &self.prefs);
        cx.notify();
    }

    /// 목록 차례를 사본에 옮긴다: 기본 버튼은 밴드 안 순서 재정의(`order`), 올린 명령은 `added` 순서. 모르는 ID 는 그대로 둔다.
    fn commit_order(&mut self) {
        let defaults: Vec<(SharedString, u32, SharedString)> =
            self.cands.iter().filter_map(|c| c.default.as_ref().map(|(g, o)| (g.clone(), *o, c.id.clone()))).collect();
        let known: BTreeSet<String> = defaults.iter().map(|(_, _, id)| id.to_string()).collect();
        let seq: Vec<SharedString> = defaults.iter().map(|(_, _, id)| id.clone()).collect();
        self.prefs.order.retain(|k, _| !known.contains(k));
        self.prefs.order.extend(orders_for_sequence(&defaults, &seq));
        let order: Vec<String> = self
            .cands
            .iter()
            .filter(|c| c.default.is_none() && self.prefs.added.iter().any(|a| a == c.id.as_ref()))
            .map(|c| c.id.to_string())
            .collect();
        let rest: Vec<String> = self.prefs.added.iter().filter(|x| !order.contains(x)).cloned().collect();
        self.prefs.added = order.into_iter().chain(rest).collect();
    }

    /// 고른 줄을 한 칸 위(-1)·아래(+1)로. 묶음 경계는 넘지 않는다. 옮겼으면 `true`.
    fn move_selected(&mut self, dir: isize, cx: &mut Context<Self>) -> bool {
        let Some(ix) = self.sel_index() else { return false };
        let to = ix as isize + dir;
        if to < 0 || to as usize >= self.cands.len() {
            return false;
        }
        let to = to as usize;
        let groups = self.groups();
        if groups[ix] != groups[to] {
            return false;
        }
        self.cands.swap(ix, to);
        self.commit_order();
        self.reveal = true;
        cx.notify();
        true
    }

    /// 끌어 놓기: `from` 줄을 `to` 줄 앞으로. 옮겼으면 `true`.
    fn drag_move(&mut self, from: usize, to: usize, cx: &mut Context<Self>) -> bool {
        if !drop_allowed(&self.groups(), from, to) {
            return false;
        }
        self.sel = Some(self.cands[from].id.clone());
        reorder::move_before(&mut self.cands, from, to);
        self.commit_order();
        cx.notify();
        true
    }

    fn step(&mut self, dir: isize, cx: &mut Context<Self>) {
        let last = self.cands.len().saturating_sub(1);
        let ix = match self.sel_index() {
            Some(ix) => (ix as isize + dir).clamp(0, last as isize) as usize,
            None => 0,
        };
        self.sel = self.cands.get(ix).map(|c| c.id.clone());
        self.reveal = true;
        cx.notify();
    }

    fn on_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        match (k.key.as_str(), k.modifiers.secondary()) {
            // Esc = 취소(버리고 닫기)
            ("escape", _) => window.remove_window(),
            ("up", true) => {
                self.move_selected(-1, cx);
            }
            ("down", true) => {
                self.move_selected(1, cx);
            }
            ("up", false) => self.step(-1, cx),
            ("down", false) => self.step(1, cx),
            ("space", false) => {
                if let Some(id) = self.sel.clone() {
                    self.toggle(&id, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl Render for View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 끝난 끌기의 표시를 지운다(주 창은 작업 창이 한다)
        reorder::clear_if_idle(cx);
        let theme = cx.theme().clone();
        let border = chrome::line_color(chrome::Line::Inner, cx);
        let muted = theme.muted_foreground;
        let reg = ActionRegistry::global(cx);
        let tr = lumi_i18n::global();
        let ov = lumi_shell::keymap::current_overrides(cx);
        let row_h = layout::row_h(cx);
        let weak = cx.weak_entity();
        let allowed: std::rc::Rc<dyn Fn(usize, usize, &App) -> bool> = std::rc::Rc::new({
            let weak = weak.clone();
            move |from, to, cx| weak.upgrade().is_some_and(|v| drop_allowed(&v.read(cx).groups(), from, to))
        });
        let on_drop: std::rc::Rc<dyn Fn(usize, usize, &mut Window, &mut App)> = std::rc::Rc::new({
            let weak = weak.clone();
            move |from, to, _, cx| {
                if let Some(v) = weak.upgrade() {
                    v.update(cx, |v, cx| {
                        v.drag_move(from, to, cx);
                    });
                }
            }
        });
        let accent = theme.primary;
        let mut reveal_child: Option<usize> = None;
        let mut rows: Vec<AnyElement> = Vec::with_capacity(self.cands.len() + 8);
        let mut last_group: Option<Option<SharedString>> = None;
        for (i, c) in self.cands.iter().enumerate() {
            // 밴드가 바뀌는 자리와 「그 밖의 명령」 앞에 구분선
            let group = c.default.as_ref().map(|(g, _)| g.clone());
            if last_group.as_ref().is_some_and(|g| *g != group) {
                rows.push(div().flex_none().h(px(1.)).w_full().bg(border).into_any_element());
            }
            last_group = Some(group);
            let Some(spec) = reg.get(&c.id) else { continue };
            let title = reg.title(&c.id, tr);
            let selected = self.sel.as_ref() == Some(&c.id);
            if selected {
                reveal_child = Some(rows.len());
            }
            let keys = lumi_shell::keymap::effective_keystrokes(spec, &ov).first().map(|k| lumi_shell::keymap::display(k));
            let id = c.id.clone();
            let sel = format!("md-etbwin-row-{}", c.id);
            let row = h_flex()
                .id(("md-etbwin-row", i))
                .debug_selector(move || sel.clone())
                .flex_none()
                .w_full()
                .h(row_h)
                .px(layout::row_pad_x(cx))
                .gap(layout::gap_icon(cx))
                .items_center()
                .when(selected, |d| d.bg(theme.list_active))
                .when(!selected, |d| d.hover(|s| s.bg(theme.list_hover)));
            let row = reorder::attach_source(row, true, DRAG_SCOPE, i, c.id.clone(), spec.icon_name().cloned(), title.clone());
            let row = reorder::attach_target(row, DRAG_SCOPE, i, true, accent, allowed.clone(), on_drop.clone());
            rows.push(
                row
                    .child(
                        Checkbox::new(("md-etbwin-check", i)).small().checked(self.shows(c)).on_click(cx.listener({
                            let id = id.clone();
                            move |v, _: &bool, _, cx| v.toggle(&id, cx)
                        })),
                    )
                    .children(spec.icon_name().cloned().map(|icon| chrome::icon(gpui_kit::component::Icon::new(icon), IconSize::Medium, cx)))
                    .child(div().flex_1().min_w_0().truncate().child(title))
                    .children(keys.map(|k| div().flex_none().text_small().text_color(muted).child(k)))
                    // 줄을 누르면 고른다(체크는 체크 상자·Space). 고른 줄을 Ctrl+↑/↓ 로 옮긴다
                    .on_click(cx.listener(move |v, _, window, cx| {
                        v.sel = Some(id.clone());
                        v.focus.focus(window, cx);
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        // 맨 끝 놓을 자리(마지막 묶음의 끝으로 옮길 때)
        let end = self.cands.len();
        rows.push(
            reorder::attach_target(div().id("md-etbwin-end").flex_none().w_full().h(row_h), DRAG_SCOPE, end, true, accent, allowed, on_drop)
                .into_any_element(),
        );
        if std::mem::take(&mut self.reveal)
            && let Some(ix) = reveal_child
        {
            self.scroll.scroll_to_item(ix);
        }
        let view = weak;
        let footer = dialog_kit::button_row_with_left(
            Button::new("md-etbwin-reset")
                .debug_selector(|| "md-etbwin-reset".to_string())
                .outline()
                .label(t!("shell.toolbar.dialog.reset"))
                .on_click(cx.listener(|v, _, _, cx| v.reset(cx))),
            cx,
        )
        .ok(Button::new("md-etbwin-ok").debug_selector(|| "md-etbwin-ok".to_string()).outline().label(t!("common.ok")).on_click(move |_, window, cx| {
            // [확인]: 고친 사본을 설정에 쓰고(주 창의 도구 모음이 바로 따라온다) 닫는다
            if let Some(prefs) = view.upgrade().map(|v| v.read(cx).prefs.clone()) {
                lumi_shell::toolbar_custom::editor::apply_edit(Target::EditorToolbar, prefs, cx);
            }
            window.remove_window();
        }))
        .cancel(
            Button::new("md-etbwin-cancel")
                .debug_selector(|| "md-etbwin-cancel".to_string())
                .outline()
                .label(t!("common.cancel"))
                .on_click(|_, window, _| window.remove_window()),
        );
        v_flex()
            .id("md-editor-toolbar-window")
            .debug_selector(|| "md-editor-toolbar-window".to_string())
            .key_context("HelpSettings")
            .track_focus(&self.focus)
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            // Esc = 취소, ↑/↓ = 줄 고르기, Ctrl+↑/↓ = 줄 옮기기, Space = 체크
            .on_key_down(cx.listener(Self::on_key))
            .child(lumi_shell::workbench::window_caption(t!("shell.buttons.tab.editor_toolbar").into(), gpui_kit::assets::IconName::SlidersHorizontal, window, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .min_w_0()
                    .p(layout::row_pad_x(cx))
                    .gap(layout::gap_md(cx))
                    .child(
                        div().relative().flex_1().min_h_0().w_full().border_1().border_color(border).child(
                            reorder::auto_scroll::<ReorderDrag, _>(v_flex().id("md-etbwin-list"), &self.scroll, true, row_h)
                                .debug_selector(|| "md-etbwin-list".to_string())
                                .size_full()
                                // 스크롤바 자리를 늘 비워 둔다(2026-11-13 사용자: 겹쳐 뜨는 스크롤바가 줄 끝의 단축키를 가렸다)
                                .pr(px(SCROLLBAR_LANE))
                                .overflow_y_scroll()
                                .track_scroll(&self.scroll)
                                .children(rows),
                        )
                        .vertical_scrollbar(&self.scroll),
                    )
                    .child(footer),
            )
    }
}

/// 창을 연다. 이미 열려 있으면 앞으로 가져온다(고치던 체크는 그대로).
pub(crate) fn open(cx: &mut App) {
    if let Some((handle, view)) = cx.default_global::<Open>().0.clone()
        && view.upgrade().is_some()
    {
        let _ = handle.update(cx, |_, window, _| window.activate_window());
        return;
    }
    let title: SharedString = t!("shell.buttons.tab.editor_toolbar").into();
    let bounds = Bounds::centered(None, size(px(460.), px(640.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions { title: Some(title), ..TitleBar::title_bar_options() }),
        window_min_size: Some(size(px(360.), px(360.))),
        focus: true,
        show: true,
        ..TitleBar::window_options()
    };
    let opened = gpui_kit::open_window(options, cx, |window, cx| {
        let view = cx.new(|cx| View::new(cx));
        // 키(↑/↓·Ctrl+↑/↓·Space·Esc)가 바로 먹게 창에 초점을 준다
        let focus = view.read(cx).focus.clone();
        focus.focus(window, cx);
        view
    });
    match opened {
        Ok((handle, view)) => cx.set_global(Open(Some((handle, view.downgrade())))),
        Err(e) => log::warn!("편집기 도구 모음 창을 열지 못했다: {e}"),
    }
}

/// 창이 열려 있는가(UI 시험).
#[cfg(test)]
pub(crate) fn is_open(cx: &App) -> bool {
    cx.try_global::<Open>().and_then(|o| o.0.as_ref()).is_some_and(|(_, v)| v.upgrade().is_some())
}

/// 창을 닫는다(UI 시험).
#[cfg(test)]
pub(crate) fn close(cx: &mut App) {
    if let Some((handle, _)) = cx.default_global::<Open>().0.take() {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
}

/// 체크를 바꾸고 [확인]/[취소]를 누른 것처럼(UI 시험): 사본에서 `id` 를 뒤집고, `confirm` 이면 설정에 쓴다. 쓴 뒤의 보임을 돌려준다.
#[cfg(test)]
pub(crate) fn toggle_for_test(id: &str, confirm: bool, cx: &mut App) -> bool {
    let Some(view) = cx.try_global::<Open>().and_then(|o| o.0.as_ref()).and_then(|(_, v)| v.upgrade()) else { return false };
    let id = id.to_string();
    view.update(cx, |v, cx| v.toggle(&id, cx));
    if confirm {
        let prefs = view.read(cx).prefs.clone();
        lumi_shell::toolbar_custom::editor::apply_edit(Target::EditorToolbar, prefs, cx);
    }
    let v = view.read(cx);
    v.cands.iter().find(|c| c.id.as_ref() == id).is_some_and(|c| v.shows(c))
}

/// 순서를 바꾸고 [확인]/[취소]를 누른 것처럼(UI 시험): `id` 줄을 골라 `dir`(-1 위, +1 아래) 로 한 칸 옮기고, `confirm` 이면 설정에
/// 쓴다. 옮겼는가와 옮긴 뒤 목록 차례(명령 ID)를 돌려준다.
#[cfg(test)]
pub(crate) fn move_for_test(id: &str, dir: isize, confirm: bool, cx: &mut App) -> (bool, Vec<String>) {
    let Some(view) = cx.try_global::<Open>().and_then(|o| o.0.as_ref()).and_then(|(_, v)| v.upgrade()) else { return (false, Vec::new()) };
    let id: SharedString = id.to_string().into();
    let moved = view.update(cx, |v, cx| {
        v.sel = Some(id);
        v.move_selected(dir, cx)
    });
    if confirm {
        let prefs = view.read(cx).prefs.clone();
        lumi_shell::toolbar_custom::editor::apply_edit(Target::EditorToolbar, prefs, cx);
    }
    (moved, view.read(cx).cands.iter().map(|c| c.id.to_string()).collect())
}

/// 끌어 놓은 것처럼(UI 시험): `from` 줄을 `to` 줄 앞으로. 옮겼는가를 돌려준다.
#[cfg(test)]
pub(crate) fn drag_for_test(from: &str, to: &str, cx: &mut App) -> bool {
    let Some(view) = cx.try_global::<Open>().and_then(|o| o.0.as_ref()).and_then(|(_, v)| v.upgrade()) else { return false };
    view.update(cx, |v, cx| {
        let (Some(a), Some(b)) = (v.cands.iter().position(|c| c.id.as_ref() == from), v.cands.iter().position(|c| c.id.as_ref() == to)) else {
            return false;
        };
        v.drag_move(a, b, cx)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn drops_stay_inside_one_group() {
        let g = |s: &str| Some(SharedString::from(s.to_string()));
        let groups = vec![g("a"), g("a"), g("b"), g("b"), None, None];
        // 같은 묶음 안
        assert!(drop_allowed(&groups, 0, 2), "a 의 끝으로");
        assert!(drop_allowed(&groups, 3, 2));
        assert!(drop_allowed(&groups, 4, 6), "맨 끝으로");
        // 제자리
        assert!(!drop_allowed(&groups, 0, 0));
        assert!(!drop_allowed(&groups, 0, 1));
        // 다른 묶음
        assert!(!drop_allowed(&groups, 0, 3));
        assert!(!drop_allowed(&groups, 2, 0));
        assert!(!drop_allowed(&groups, 2, 5));
        assert!(!drop_allowed(&groups, 5, 3));
    }
}
