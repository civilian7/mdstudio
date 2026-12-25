// lumiStudio: 새 파일 (2026-10-26) — 초점을 잃은 편집기의 선택을 비활성 선택색으로 계속 그린다(AI 에게 "지금 고른 블록"을 맡기려고)
//! Keep the selection visible while the input is not focused.
//!
//! The engine never clears the selection on blur (see `on_blur`): it only
//! stopped *painting* it. [`InputBaseState::set_inactive_selection`] opts an
//! input in to painting the selection in a separate, usually paler, colour
//! while neither the input nor its selection popup has focus, and while the
//! window itself is inactive. All selections paint: a column block and every
//! caret of a multi-caret selection. With the colour unset (`None`, the
//! default) nothing changes: an unfocused input paints no selection.
//!
//! The caret, search-match and hover highlights still need focus and an
//! active window, as before.
use gpui::{App, Context, Hsla, Window};

use super::{InputBaseState, InputModeKind};

impl<M: InputModeKind> InputBaseState<M> {
    /// Paint the selection in `color` while the input has no focus (or the
    /// window is inactive). `None` hides it, the upstream behaviour.
    pub fn set_inactive_selection(&mut self, color: Option<Hsla>, cx: &mut Context<Self>) {
        if self.inactive_selection != color {
            self.inactive_selection = color;
            cx.notify();
        }
    }

    /// The colour set by [`Self::set_inactive_selection`].
    pub fn inactive_selection(&self) -> Option<Hsla> {
        self.inactive_selection
    }

    /// Whether the selection would paint now even without focus.
    pub(crate) fn paints_unfocused_selection(&self) -> bool {
        self.inactive_selection.is_some()
    }

    /// The colour the selection paints in right now: the editor selection
    /// colour while focused in an active window, otherwise the inactive colour
    /// (`None`: do not paint).
    pub(crate) fn selection_paint_color(&self, window: &Window, cx: &App) -> Option<Hsla> {
        if window.is_window_active() && self.has_selection_focus(window, cx) {
            Some(self.editor_style.selection)
        } else {
            self.inactive_selection
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{
        AppContext as _, Background, Context, Entity, FocusHandle, IntoElement, ParentElement as _, Render,
        Styled as _, TestAppContext, VisualTestContext, Window, div, hsla, px, size,
    };

    use crate::input::EditorState;

    struct Harness(Entity<EditorState>);

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(self.0.clone())
        }
    }

    const INACTIVE: gpui::Hsla = hsla(0.6, 0.5, 0.3, 1.0);

    fn editor(cx: &mut TestAppContext, text: &str) -> (Entity<EditorState>, VisualTestContext) {
        cx.update(crate::init);
        let mut editor = None;
        let window = cx.open_window(size(px(320.), px(160.)), |window, cx| {
            let state = cx.new(|cx| EditorState::new(window, cx).default_value(text));
            editor = Some(state.clone());
            Harness(state)
        });
        (editor.unwrap(), VisualTestContext::from_window(window.into(), cx))
    }

    /// Paths of the last frame painted in `color`.
    fn painted(window: &mut Window, cx: &mut gpui::App, color: gpui::Hsla) -> usize {
        window.draw(cx).clear(cx);
        let want = Background::from(color);
        window.rendered_paths().iter().filter(|p| p.color == want).count()
    }

    fn active_color(editor: &Entity<EditorState>, cx: &gpui::App) -> gpui::Hsla {
        editor.read(cx).editor_style.selection
    }

    #[gpui::test]
    fn unfocused_selection_paints_inactive_and_returns_active(cx: &mut TestAppContext) {
        let (editor, mut cx) = editor(cx, "select a, b
from t
where x = 1");
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        cx.update(|window, cx| {
            assert!(window.is_window_active());
            let other: FocusHandle = cx.focus_handle();
            editor.update(cx, |s, cx| {
                s.set_inactive_selection(Some(INACTIVE), cx);
                s.set_selected_range(0..17, cx);
                s.focus(window, cx);
            });
            window.draw(cx).clear(cx);
            let active = active_color(&editor, cx);
            assert_ne!(active, INACTIVE);
            assert!(painted(window, cx, active) > 0, "초점: 활성 선택색");
            assert_eq!(painted(window, cx, INACTIVE), 0);

            // 다른 곳(AI 입력란·단추·도구 창)으로 초점이 가도 선택은 그대로, 비활성 색으로 보인다.
            other.focus(window, cx);
            assert!(!editor.read(cx).focus_handle.is_focused(window));
            assert_eq!(editor.read(cx).selected_range(), 0..17);
            assert!(painted(window, cx, INACTIVE) > 0, "초점 없음: 비활성 선택색");
            assert_eq!(painted(window, cx, active), 0, "초점 없음: 활성 색 아님");

            // 다시 초점을 받으면 같은 선택이 활성 색으로.
            editor.update(cx, |s, cx| s.focus(window, cx));
            assert_eq!(editor.read(cx).selected_range(), 0..17);
            assert_eq!(painted(window, cx, INACTIVE), 0);
            assert!(painted(window, cx, active) > 0);
        });
    }

    #[gpui::test]
    fn without_inactive_colour_an_unfocused_selection_is_not_painted(cx: &mut TestAppContext) {
        let (editor, mut cx) = editor(cx, "alpha beta");
        cx.update(|window, cx| {
            let other = cx.focus_handle();
            editor.update(cx, |s, cx| {
                s.set_selected_range(0..5, cx);
                s.focus(window, cx);
            });
            other.focus(window, cx);
            let active = active_color(&editor, cx);
            assert_eq!(painted(window, cx, active), 0);
            assert_eq!(painted(window, cx, INACTIVE), 0);
            assert_eq!(editor.read(cx).selected_range(), 0..5, "상태는 원래도 지우지 않는다");
        });
    }

    #[gpui::test]
    fn every_caret_of_a_multi_selection_paints_while_unfocused(cx: &mut TestAppContext) {
        let (editor, mut cx) = editor(cx, "foo bar\nfoo baz\nfoo qux");
        cx.update(|window, cx| {
            let other = cx.focus_handle();
            editor.update(cx, |s, cx| {
                s.set_inactive_selection(Some(INACTIVE), cx);
                s.focus(window, cx);
                s.set_selected_range(0..3, cx);
                s.select_next_occurrence(cx);
                s.select_next_occurrence(cx);
            });
            let ranges = |cx: &gpui::App| {
                let mut v = editor.read(cx).caret_ranges();
                v.sort_by_key(|r| r.start);
                v
            };
            let before = ranges(cx);
            assert_eq!(before.len(), 3);
            other.focus(window, cx);
            assert_eq!(ranges(cx), before, "여러 캐럿 선택 유지");
            assert!(painted(window, cx, INACTIVE) >= 3, "캐럿마다 칠한다");
        });
    }

    #[cfg(target_os = "macos")]
    const BLOCK_DOWN: &str = "cmd-ctrl-down";
    #[cfg(target_os = "macos")]
    const BLOCK_RIGHT: &str = "cmd-ctrl-right";
    #[cfg(not(target_os = "macos"))]
    const BLOCK_DOWN: &str = "alt-shift-down";
    #[cfg(not(target_os = "macos"))]
    const BLOCK_RIGHT: &str = "alt-shift-right";

    #[gpui::test]
    fn a_column_block_survives_blur_and_paints_every_row(cx: &mut TestAppContext) {
        let (editor, mut cx) = editor(cx, "abcd
abcd
abcd");
        cx.update(|window, cx| {
            editor.update(cx, |s, cx| {
                s.set_inactive_selection(Some(INACTIVE), cx);
                s.focus(window, cx);
                s.set_selected_range(1..1, cx);
            });
        });
        cx.run_until_parked();
        cx.simulate_keystrokes(&format!("{BLOCK_DOWN} {BLOCK_DOWN} {BLOCK_RIGHT} {BLOCK_RIGHT}"));
        let ranges = |cx: &mut VisualTestContext| {
            editor.read_with(cx, |s, _| {
                let mut v = s.caret_ranges();
                v.sort_by_key(|r| r.start);
                v
            })
        };
        let block = ranges(&mut cx);
        assert_eq!(block, vec![1..3, 6..8, 11..13]);
        cx.update(|window, cx| {
            let other = cx.focus_handle();
            other.focus(window, cx);
            assert!(editor.read(cx).has_column_block(), "블록 상태 유지");
            assert!(painted(window, cx, INACTIVE) >= 3, "줄마다 칠한다");
            editor.update(cx, |s, cx| s.focus(window, cx));
            assert!(editor.read(cx).has_column_block());
        });
        assert_eq!(ranges(&mut cx), block, "다시 초점을 받아도 같은 블록");
    }

    #[gpui::test]
    fn inactive_window_paints_the_inactive_colour(cx: &mut TestAppContext) {
        let (editor, mut cx) = editor(cx, "select 1");
        cx.update(|window, cx| {
            editor.update(cx, |s, cx| {
                s.set_inactive_selection(Some(INACTIVE), cx);
                s.set_selected_range(0..6, cx);
                s.focus(window, cx);
            });
        });
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        cx.deactivate_window();
        cx.update(|window, cx| {
            assert!(!window.is_window_active());
            assert!(painted(window, cx, INACTIVE) > 0, "창이 비활성이어도 선택이 보인다");
        });
    }
}
