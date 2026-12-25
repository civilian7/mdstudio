// lumiStudio: 새 파일 (2026-11-03) — 고정 스크롤 시험(base/src/input/editor/sticky_scroll.rs)
//! lumiStudio: sticky scroll.
//!
//! Off by default. On with a provider, the header lines of the scopes that
//! enclose the top of the viewport stand over the text (outermost first, at
//! most three); a press on a row moves the caret to that header; revealing the
//! caret keeps it below the band; a scope's end pushes its row up.

#[cfg(feature = "gpui-fast")]
extern crate gpui_fast as gpui;

use std::sync::Arc;

use gpui::{
    AppContext as _, Context, Entity, IntoElement, Modifiers, MouseButton, ParentElement as _, Pixels, Render,
    Styled as _, TestAppContext, VisualTestContext, Window, div, point, px, size,
};
use gpui_component::input::{Editor, EditorState};
use gpui_base::input::{Position, StickyRange};

struct Harness {
    state: Entity<EditorState>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(Editor::new(&self.state).appearance(false).bordered(false).size_full())
    }
}

fn setup(cx: &mut TestAppContext) -> (Entity<EditorState>, &mut VisualTestContext) {
    cx.update(|cx| gpui_component::init(cx));
    let mut state = None;
    let body: String = (0..300).map(|i| format!("    line_{i} = {i}\n")).collect();
    let (_, vcx) = cx.add_window_view(|window, cx| {
        let editor = cx.new(|cx| EditorState::new(window, cx).default_value(body));
        state = Some(editor.clone());
        Harness { state: editor }
    });
    VisualTestContext::update(vcx, |window, _| window.resize(size(px(800.), px(500.))));
    (state.unwrap(), vcx)
}

fn draw(cx: &mut VisualTestContext) {
    VisualTestContext::update(cx, |window, cx| window.draw(cx).clear(cx));
}

/// The editor's laid-out line height (its text style, not the window's).
fn line_height(cx: &mut VisualTestContext, state: &Entity<EditorState>) -> Pixels {
    draw(cx);
    cx.read(|cx| state.read(cx).line_height()).expect("laid out")
}

fn ranges() -> Vec<StickyRange> {
    vec![
        StickyRange { line: 0, end_line: 199 },
        StickyRange { line: 2, end_line: 150 },
        StickyRange { line: 5, end_line: 100 },
    ]
}

fn turn_on(cx: &mut VisualTestContext, state: &Entity<EditorState>) {
    VisualTestContext::update(cx, |_, cx| {
        state.update(cx, |s, cx| {
            s.set_sticky_provider(Some(Arc::new(|_: &str| ranges())), cx);
            s.set_sticky_scroll(true, cx);
        })
    });
    draw(cx);
}

fn scroll_to_line(cx: &mut VisualTestContext, state: &Entity<EditorState>, line: f32) {
    let lh = line_height(cx, &state);
    VisualTestContext::update(cx, |_, cx| state.update(cx, |s, cx| s.set_scroll_offset(point(px(0.), -lh * line), cx)));
    draw(cx);
    draw(cx);
}

#[gpui::test]
fn off_by_default_then_shows_nested_headers(cx: &mut TestAppContext) {
    let (state, cx) = setup(cx);
    scroll_to_line(cx, &state, 20.);
    assert!(!cx.read(|cx| state.read(cx).sticky_scroll()), "off by default");
    assert!(cx.read(|cx| state.read(cx).sticky_stats()).is_none());

    turn_on(cx, &state);
    draw(cx);
    let lh = line_height(cx, &state);
    let st = cx.read(|cx| state.read(cx).sticky_stats()).expect("band painted");
    assert_eq!(st.lines, vec![0, 2, 5], "outermost first");
    let input = cx.read(|cx| state.read(cx).input_bounds());
    assert_eq!(st.band.top(), input.top());
    assert!(st.band.left() <= input.left(), "the band covers the gutter too");
    assert!((st.band.size.height - lh * 3.).abs() < px(0.5), "{:?}", st.band);

    // the header itself at the top of the viewport: nothing for it
    scroll_to_line(cx, &state, 0.);
    assert!(cx.read(|cx| state.read(cx).sticky_stats()).is_none());

    // past every scope
    scroll_to_line(cx, &state, 250.);
    assert!(cx.read(|cx| state.read(cx).sticky_stats()).is_none());

    // turning it off removes the band
    scroll_to_line(cx, &state, 20.);
    VisualTestContext::update(cx, |_, cx| state.update(cx, |s, cx| s.set_sticky_scroll(false, cx)));
    draw(cx);
    assert!(cx.read(|cx| state.read(cx).sticky_stats()).is_none());
}

#[gpui::test]
fn a_press_jumps_to_the_header_and_does_not_place_the_caret_below(cx: &mut TestAppContext) {
    let (state, cx) = setup(cx);
    turn_on(cx, &state);
    scroll_to_line(cx, &state, 20.);
    let lh = line_height(cx, &state);
    let st = cx.read(|cx| state.read(cx).sticky_stats()).expect("band painted");
    let row = st.rows[1];
    let at = point(row.left() + px(200.), row.top() + lh / 2.);
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    draw(cx);
    draw(cx);
    let (cursor, line2) = cx.read(|cx| {
        let s = state.read(cx);
        let text = s.value().to_string();
        let start: usize = text.split_inclusive('\n').take(2).map(str::len).sum();
        (s.cursor(), start + 4) // first non-blank character of line 2
    });
    assert_eq!(cursor, line2, "caret on the header line, not on the text under the band");
    // line 2 is revealed right below the one row (line 0) that encloses it
    let y = -cx.read(|cx| state.read(cx).scroll_offset()).y;
    assert!((y - lh).abs() < px(0.5), "scrolled to {y:?}");
    let st = cx.read(|cx| state.read(cx).sticky_stats()).expect("line 0 still stands above");
    assert_eq!(st.lines, vec![0]);
}

#[gpui::test]
fn revealing_the_caret_keeps_it_below_the_band(cx: &mut TestAppContext) {
    let (state, cx) = setup(cx);
    turn_on(cx, &state);
    scroll_to_line(cx, &state, 50.);
    let lh = line_height(cx, &state);
    VisualTestContext::update(cx, |window, cx| {
        state.update(cx, |s, cx| s.set_cursor_position(Position::new(51, 0), window, cx))
    });
    draw(cx);
    draw(cx);
    // three scopes enclose line 51 → it stands at row 3
    let y = -cx.read(|cx| state.read(cx).scroll_offset()).y;
    assert!((y - lh * 48.).abs() < px(0.5), "scrolled to {y:?}");

    // off: the old margin (the line just at the top)
    VisualTestContext::update(cx, |_, cx| state.update(cx, |s, cx| s.set_sticky_scroll(false, cx)));
    scroll_to_line(cx, &state, 50.);
    VisualTestContext::update(cx, |window, cx| {
        state.update(cx, |s, cx| s.set_cursor_position(Position::new(50, 2), window, cx))
    });
    draw(cx);
    let y = -cx.read(|cx| state.read(cx).scroll_offset()).y;
    assert!((y - lh * 50.).abs() < px(0.5), "no extra margin when off: {y:?}");
}

#[gpui::test]
fn a_scope_end_pushes_its_row_up(cx: &mut TestAppContext) {
    let (state, cx) = setup(cx);
    turn_on(cx, &state);
    let lh = line_height(cx, &state);
    // line 100 (the end of 5..100) sits half a line into row 2
    scroll_to_line(cx, &state, 98.5);
    let st = cx.read(|cx| state.read(cx).sticky_stats()).expect("band painted");
    assert_eq!(st.lines, vec![0, 2, 5]);
    assert!((st.rows[2].size.height - lh / 2.).abs() < px(0.5), "half pushed out: {:?}", st.rows[2]);
    assert!((st.band.size.height - lh * 2.5).abs() < px(0.5));
}

#[gpui::test]
fn scopes_follow_edits(cx: &mut TestAppContext) {
    let (state, cx) = setup(cx);
    VisualTestContext::update(cx, |_, cx| {
        state.update(cx, |s, cx| {
            // one scope over the whole text
            s.set_sticky_provider(
                Some(Arc::new(|t: &str| vec![StickyRange { line: 0, end_line: t.lines().count().saturating_sub(1) }])),
                cx,
            );
            s.set_sticky_scroll(true, cx);
        })
    });
    draw(cx);
    assert_eq!(cx.read(|cx| state.read(cx).sticky_ranges()), vec![StickyRange { line: 0, end_line: 299 }]);
    VisualTestContext::update(cx, |window, cx| state.update(cx, |s, cx| s.set_value("a\nb\nc", window, cx)));
    draw(cx);
    assert_eq!(cx.read(|cx| state.read(cx).sticky_ranges()), vec![StickyRange { line: 0, end_line: 2 }]);
}

/// lumiStudio (2026-11-23): the scope under a point of the band (app context menu) and the byte span of a scope.
#[gpui::test]
fn range_under_the_band_and_its_span(cx: &mut TestAppContext) {
    let (state, cx) = setup(cx);
    turn_on(cx, &state);
    scroll_to_line(cx, &state, 20.);
    let lh = line_height(cx, &state);
    let st = cx.read(|cx| state.read(cx).sticky_stats()).expect("band painted");
    let row = st.rows[1];
    let at = point(row.left() + px(200.), row.top() + lh / 2.);
    assert_eq!(cx.read(|cx| state.read(cx).sticky_range_at(at)), Some(StickyRange { line: 2, end_line: 150 }));
    let below = point(row.left() + px(200.), st.band.bottom() + lh * 3.);
    assert_eq!(cx.read(|cx| state.read(cx).sticky_range_at(below)), None, "text under the band");
    let (span, text) = cx.read(|cx| {
        let s = state.read(cx);
        (s.line_span(2, 4), s.value().to_string())
    });
    assert_eq!(&text[span], "    line_2 = 2
    line_3 = 3
    line_4 = 4");
}

