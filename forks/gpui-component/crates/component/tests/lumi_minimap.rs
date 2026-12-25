// lumiStudio: 새 파일 (2026-10-31) — 편집기 미니맵 시험(옵트인, base/src/input/editor/minimap.rs)
//! lumiStudio: the editor minimap.
//!
//! Off by default. On, it takes a column at the editor's right: the band, then
//! the vertical scrollbar at the far right edge — the same place the bar has
//! with the minimap off. A press centers the pressed row, dragging the slider
//! scrolls, and floating cards do not move any of it.

#[cfg(feature = "gpui-fast")]
extern crate gpui_fast as gpui;

use std::time::Instant;

use gpui::{
    AppContext as _, Bounds, Context, Entity, IntoElement, Modifiers, MouseButton, ParentElement as _,
    Pixels, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, point, px, size,
};
use gpui_component::input::{Editor, EditorState};
use lsp_types::{Hover, HoverContents, MarkupContent, MarkupKind};

struct Harness {
    state: Entity<EditorState>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(Editor::new(&self.state).appearance(false).bordered(false).size_full())
    }
}

fn text(lines: usize) -> String {
    (0..lines).map(|i| format!("SELECT col_{i}, other_{i} FROM some_table_{i} WHERE x = {i};\n")).collect()
}

fn setup(cx: &mut TestAppContext, lines: usize) -> (Entity<EditorState>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        // the bar is painted every frame, so its quads can be measured
        gpui_component::Theme::set_scrollbar_mode(gpui_component::scroll::ScrollbarMode::Always, cx);
    });
    let mut state = None;
    let body = text(lines);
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

/// Text area and the painted vertical scrollbar quads hugging the window's right edge (device px).
fn measure(cx: &mut VisualTestContext, state: &Entity<EditorState>) -> (Bounds<Pixels>, Vec<(f32, f32)>) {
    draw(cx);
    let bounds = cx.read(|cx| state.read(cx).input_bounds());
    let bars = VisualTestContext::update(cx, |window, _| {
        let w = f32::from(window.bounds().size.width) * window.scale_factor();
        let mut v: Vec<(f32, f32)> = window
            .rendered_quads()
            .iter()
            .filter(|q| {
                q.bounds.size.width.0 > 0.0
                    && q.bounds.size.width.0 < 24.0
                    && q.bounds.size.height.0 > 20.0
                    && q.bounds.origin.x.0 + q.bounds.size.width.0 > w - 20.0
            })
            .map(|q| (q.bounds.origin.x.0, q.bounds.size.width.0))
            .collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v
    });
    (bounds, bars)
}

fn set_minimap(cx: &mut VisualTestContext, state: &Entity<EditorState>, on: bool) {
    VisualTestContext::update(cx, |_, cx| state.update(cx, |s, cx| s.set_minimap(on, cx)));
    draw(cx);
    draw(cx); // the second frame uses the measured font width
}

fn stats(cx: &mut VisualTestContext, state: &Entity<EditorState>) -> gpui_base::input::MinimapStats {
    cx.read(|cx| state.read(cx).minimap_stats()).expect("minimap painted")
}

/// Quads painted inside `band` (window px → device px), excluding full-width fills.
fn quads_in(cx: &mut VisualTestContext, band: Bounds<Pixels>) -> Vec<Bounds<f32>> {
    VisualTestContext::update(cx, |window, _| {
        let s = window.scale_factor();
        let f = |p: Pixels| f32::from(p) * s;
        let (l, t, r, b) = (f(band.left()), f(band.top()), f(band.right()), f(band.bottom()));
        window
            .rendered_quads()
            .iter()
            .map(|q| Bounds::new(point(q.bounds.origin.x.0, q.bounds.origin.y.0), size(q.bounds.size.width.0, q.bounds.size.height.0)))
            .filter(|q| q.origin.x >= l - 0.5 && q.origin.x + q.size.width <= r + 0.5 && q.origin.y >= t - 0.5 && q.origin.y + q.size.height <= b + 0.5)
            .filter(|q| q.size.width < (r - l) - 1.0)
            .collect()
    })
}

#[gpui::test]
fn off_by_default_and_the_scrollbar_keeps_its_place(cx: &mut TestAppContext) {
    let (state, cx) = setup(cx, 400);
    let (off_bounds, off_bars) = measure(cx, &state);
    assert!(!cx.read(|cx| state.read(cx).minimap()), "off by default");
    assert!(cx.read(|cx| state.read(cx).minimap_stats()).is_none());
    assert!(!off_bars.is_empty(), "the vertical bar must be painted");

    set_minimap(cx, &state, true);
    let (on_bounds, on_bars) = measure(cx, &state);
    let st = stats(cx, &state);
    eprintln!("off {off_bounds:?} {off_bars:?} / on {on_bounds:?} {on_bars:?} band {:?}", st.band);
    // the text area gave up the band plus the scrollbar column
    let lost = off_bounds.size.width - on_bounds.size.width;
    assert!(lost >= st.band.size.width, "text area must leave room for the band: lost {lost:?}");
    assert!(st.band.left() >= on_bounds.right(), "band right of the text");
    // the vertical bar did not move
    assert_eq!(on_bars, off_bars, "turning the minimap on moved the vertical scrollbar");
    // and the bar sits right of the band
    let bar_left = on_bars[0].0 / cx.update(|window, _| window.scale_factor());
    assert!(bar_left >= f32::from(st.band.right()) - 0.5, "bar {bar_left} overlaps band {:?}", st.band);
    // blocks are drawn: one or more per visible row
    let blocks = quads_in(cx, st.band);
    assert!(st.rows_painted > 100 && st.blocks_painted >= st.rows_painted, "{st:?}");
    assert!(blocks.len() >= st.blocks_painted, "painted {} quads in the band, expected ≥ {}", blocks.len(), st.blocks_painted);
    assert_eq!(st.row_height, px(2.));

    set_minimap(cx, &state, false);
    let (again, bars_again) = measure(cx, &state);
    assert_eq!(again, off_bounds);
    assert_eq!(bars_again, off_bars);
    assert!(cx.read(|cx| state.read(cx).minimap_stats()).is_none());
}

#[gpui::test]
fn press_centers_the_row_and_dragging_scrolls(cx: &mut TestAppContext) {
    let (state, cx) = setup(cx, 2000);
    set_minimap(cx, &state, true);
    let st = stats(cx, &state);
    let line_h = cx.read(|cx| state.read(cx).line_height()).unwrap();
    let viewport = cx.read(|cx| state.read(cx).input_bounds()).size.height;
    assert_eq!(cx.read(|cx| state.read(cx).scroll_offset()).y, px(0.));

    // press row 150 (minimap not scrolled yet)
    let at = point(st.band.left() + px(20.), st.band.top() + st.row_height * 150.);
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    draw(cx);
    let y = -cx.read(|cx| state.read(cx).scroll_offset()).y;
    let expect = line_h * 150. - viewport / 2.;
    eprintln!("press: scroll {y:?}, expected about {expect:?}");
    assert!((y - expect).abs() < line_h, "press must center row 150: {y:?} vs {expect:?}");

    // drag the slider down by 40 px
    let to = point(at.x, at.y + px(40.));
    cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
    draw(cx);
    let dragged = -cx.read(|cx| state.read(cx).scroll_offset()).y;
    eprintln!("drag: scroll {dragged:?}");
    assert!(dragged > y + line_h * 10., "dragging must scroll down: {y:?} → {dragged:?}");
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    draw(cx);

    // the press did not place the caret
    assert_eq!(cx.read(|cx| state.read(cx).cursor()), 0);
    // the slider follows the scroll
    let st2 = stats(cx, &state);
    assert!(st2.slider.top() > st.slider.top());
}

#[gpui::test]
fn the_wheel_over_the_band_scrolls_the_editor(cx: &mut TestAppContext) {
    let (state, cx) = setup(cx, 2000);
    set_minimap(cx, &state, true);
    let st = stats(cx, &state);
    let at = point(st.band.left() + px(20.), st.band.top() + px(50.));
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_event(gpui::ScrollWheelEvent {
        position: at,
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-300.))),
        ..Default::default()
    });
    draw(cx);
    let y = -cx.read(|cx| state.read(cx).scroll_offset()).y;
    assert!(y >= px(299.), "wheel over the minimap must scroll the editor: {y:?}");
}

#[gpui::test]
fn a_hover_card_moves_neither_the_band_nor_the_bar(cx: &mut TestAppContext) {
    let (state, cx) = setup(cx, 400);
    set_minimap(cx, &state, true);
    let (before, bars_before) = measure(cx, &state);
    let band_before = stats(cx, &state).band;

    VisualTestContext::update(cx, |_, cx| {
        state.update(cx, |state, cx| {
            state.present_hover(
                7..12,
                Hover {
                    contents: HoverContents::Markup(MarkupContent { kind: MarkupKind::Markdown, value: "**col_0** integer".into() }),
                    range: None,
                },
                cx,
            )
        })
    });
    let (during, bars_during) = measure(cx, &state);
    assert_eq!(during, before, "a hover card moved the text area");
    assert_eq!(bars_during, bars_before, "a hover card moved the vertical bar");
    assert_eq!(stats(cx, &state).band, band_before, "a hover card moved the minimap");
}

/// [측정] 5만 줄: 미니맵 켬/끔 그리기 시간, 입력 한 번 뒤 다시 계산한 줄 수.
#[gpui::test]
fn fifty_thousand_lines_cost(cx: &mut TestAppContext) {
    let (state, cx) = setup(cx, 50_000);
    let frames = 20;
    let time = |cx: &mut VisualTestContext| {
        draw(cx);
        let t = Instant::now();
        for _ in 0..frames {
            VisualTestContext::update(cx, |window, cx| {
                window.refresh();
                window.draw(cx).clear(cx)
            });
        }
        t.elapsed().as_secs_f64() * 1000. / frames as f64
    };
    let off = time(cx);
    set_minimap(cx, &state, true);
    let on = time(cx);
    let st = stats(cx, &state);

    // scroll to the middle: the band moves, new lines are computed once
    let before_scroll = stats(cx, &state).lines_computed;
    let t = Instant::now();
    // (the test context draws a dirty window when the update ends)
    VisualTestContext::update(cx, |_, cx| state.update(cx, |s, cx| s.set_scroll_offset(point(px(0.), px(-500_000.)), cx)));
    draw(cx);
    let scrolled = t.elapsed().as_secs_f64() * 1000.;
    let mid = stats(cx, &state);
    let scroll_computed = mid.lines_computed - before_scroll;

    // type one character where the view is: the cache is rebuilt for the shown rows only
    let len = cx.read(|cx| state.read(cx).value().len());
    let at = cx.read(|cx| {
        let s = state.read(cx);
        let text = s.value().to_string();
        text.match_indices('\n').nth(25_000).map(|(i, _)| i).unwrap()
    });
    VisualTestContext::update(cx, |window, cx| {
        state.update(cx, |s, cx| {
            s.set_selected_range(at..at, cx);
            s.insert("x", window, cx)
        })
    });
    assert_eq!(cx.read(|cx| state.read(cx).value().len()), len + 1, "typed");
    let t = Instant::now();
    draw(cx);
    let typed = t.elapsed().as_secs_f64() * 1000.;
    let after = stats(cx, &state);
    let typed_computed = after.lines_computed - mid.lines_computed;
    eprintln!(
        "[측정] 50,000줄: 끔 {off:.2} ms/frame, 켬(캐시) {on:.2} ms/frame (rows {} blocks {}), 가운데로 굴림 2프레임 {scrolled:.1} ms (first row {}, 계산 {scroll_computed}줄), 입력 뒤 1프레임 {typed:.1} ms (계산 {typed_computed}줄)",
        st.rows_painted, st.blocks_painted, mid.first_row,
    );
    assert!(mid.first_row > 1000, "the minimap scrolled with the editor: {mid:?}");
    assert!(scroll_computed > 0 && scroll_computed <= mid.rows_painted + 2, "only the shown rows are computed: {scroll_computed}");
    assert!(typed_computed > 0, "an edit rebuilds the shown rows: {after:?}");
    assert!(typed_computed <= after.rows_painted + 2, "only the shown rows are computed: {typed_computed}");
}
