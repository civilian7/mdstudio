// lumiStudio: 새 파일 (2026-10-31) — 마우스 설명·진단 카드가 떠도 편집기 자리(스크롤바)가 그대로인지 시험
//! lumiStudio: a hover card or diagnostic card must not move the editor.
//!
//! The floating overlays are children of the input's frame (an `h_flex` with a
//! gap). Each one lays out as an empty flex item, and a flex gap is added
//! between every pair of items — so the editor beside them lost `gap_x` of
//! width while a card was up, and its vertical scrollbar slid left by that much.

#[cfg(feature = "gpui-fast")]
extern crate gpui_fast as gpui;

use gpui::{
    AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Pixels, Render,
    Styled as _, TestAppContext, VisualTestContext, Window, div, px, size,
};
use gpui_base::input::{Diagnostic, DiagnosticEntry};
use gpui_component::input::{Editor, EditorState};
use lsp_types::{Hover, HoverContents, MarkupContent, MarkupKind};

struct Harness {
    state: Entity<EditorState>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            Editor::new(&self.state)
                .appearance(false)
                .bordered(false)
                .size_full(),
        )
    }
}

fn long_text() -> String {
    (0..400).map(|i| format!("SELECT col_{i} FROM some_table_{i};\n")).collect()
}

/// The editor's text area and the painted vertical scrollbar quads near the
/// right edge (left, width), in device pixels.
fn measure(cx: &mut VisualTestContext, state: &Entity<EditorState>) -> (Bounds<Pixels>, Vec<(f32, f32)>) {
    VisualTestContext::update(cx, |window, cx| window.draw(cx).clear(cx));
    let bounds = cx.read(|cx| state.read(cx).input_bounds());
    let bars = VisualTestContext::update(cx, |window, _| {
        let w = f32::from(window.bounds().size.width) * window.scale_factor();
        let mut v: Vec<(f32, f32)> = window
            .rendered_quads()
            .iter()
            .filter(|q| {
                // a narrow, tall quad hugging the right side of the window
                q.bounds.size.width.0 > 0.0
                    && q.bounds.size.width.0 < 24.0
                    && q.bounds.size.height.0 > 20.0
                    && q.bounds.origin.x.0 + q.bounds.size.width.0 > w - 40.0
            })
            .map(|q| (q.bounds.origin.x.0, q.bounds.size.width.0))
            .collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v
    });
    (bounds, bars)
}

fn setup(cx: &mut TestAppContext) -> (Entity<EditorState>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        // the bar is painted every frame, so its quads can be measured
        gpui_component::Theme::set_scrollbar_mode(gpui_component::scroll::ScrollbarMode::Always, cx);
    });
    let mut state = None;
    let (_, vcx) = cx.add_window_view(|window, cx| {
        let editor = cx.new(|cx| EditorState::new(window, cx).default_value(long_text()));
        state = Some(editor.clone());
        Harness { state: editor }
    });
    VisualTestContext::update(vcx, |window, _| window.resize(size(px(800.), px(500.))));
    (state.unwrap(), vcx)
}

#[gpui::test]
fn hover_card_does_not_move_the_editor(cx: &mut TestAppContext) {
    let (state, cx) = setup(cx);
    let (before, thumb_before) = measure(cx, &state);
    assert!(before.size.width > px(0.));
    assert!(!thumb_before.is_empty(), "the vertical bar must be painted");
    let quads_before = VisualTestContext::update(cx, |window, _| window.rendered_quads().len());

    VisualTestContext::update(cx, |_, cx| {
        state.update(cx, |state, cx| {
            state.present_hover(
                7..12,
                Hover {
                    contents: HoverContents::Markup(MarkupContent {
                        kind: MarkupKind::Markdown,
                        value: "**col_0** integer".into(),
                    }),
                    range: None,
                },
                cx,
            )
        })
    });
    let (during, thumb_during) = measure(cx, &state);
    eprintln!("hover: before {before:?} {thumb_before:?} / during {during:?} {thumb_during:?}");
    let quads_during = VisualTestContext::update(cx, |window, _| window.rendered_quads().len());
    assert!(quads_during > quads_before, "the hover card must still be painted");
    assert_eq!(during, before, "a hover card moved the editor's text area");
    assert_eq!(thumb_during, thumb_before, "a hover card moved the vertical thumb");

    VisualTestContext::update(cx, |_, cx| state.update(cx, |state, cx| state.clear_hover_state(cx)));
    let (after, thumb_after) = measure(cx, &state);
    assert_eq!(after, before);
    assert_eq!(thumb_after, thumb_before);
}

#[gpui::test]
fn diagnostic_card_does_not_move_the_editor(cx: &mut TestAppContext) {
    let (state, cx) = setup(cx);
    let (before, thumb_before) = measure(cx, &state);

    VisualTestContext::update(cx, |_, cx| {
        state.update(cx, |state, cx| {
            let mut diagnostic = Diagnostic::default();
            diagnostic.message = "unknown column".into();
            state.present_diagnostic(DiagnosticEntry { range: 7..12, diagnostic }, cx)
        })
    });
    let (during, thumb_during) = measure(cx, &state);
    eprintln!("diagnostic: before {before:?} {thumb_before:?} / during {during:?} {thumb_during:?}");
    assert_eq!(during, before, "a diagnostic card moved the editor's text area");
    assert_eq!(thumb_during, thumb_before, "a diagnostic card moved the vertical thumb");
}

#[gpui::test]
fn completion_menu_does_not_move_the_editor(cx: &mut TestAppContext) {
    let (state, cx) = setup(cx);
    let (before, thumb_before) = measure(cx, &state);

    VisualTestContext::update(cx, |_, cx| {
        state.update(cx, |state, cx| {
            let item = lsp_types::CompletionItem { label: "col_0".into(), ..Default::default() };
            state.present_completion_items(7, "col", vec![item], cx)
        })
    });
    let (during, thumb_during) = measure(cx, &state);
    assert_eq!(during, before, "a completion menu moved the editor's text area");
    assert_eq!(thumb_during, thumb_before, "a completion menu moved the vertical thumb");
}
