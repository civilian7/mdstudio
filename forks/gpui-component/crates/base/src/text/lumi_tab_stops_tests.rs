// lumiStudio: 새 파일 (2026-11-19) — 미리보기(TextView) 탭 위치 시험: 탭은 다음 탭 위치까지(gpui lumi_tab_stops.rs), 원문 탭은 그대로
use std::sync::Arc;

use gpui::{
    AppContext as _, AvailableSpace, Context, Entity, IntoElement, Modifiers, MouseButton,
    ParentElement as _, Point, Render, SharedString, Styled as _, StyledText, TestApp,
    TestAppContext, TextLayout, TextStyle, TextStyleRefinement, VisualTestContext, Window, div,
    point, px, size,
};

use super::inline::{
    test_draw::in_prepaint,
    test_fonts::{BODY, WideMonoTextSystem},
    text_runs,
};
use super::{TextView, TextViewState};

/// Lays `text` out in the 8px-per-glyph body font at 16px (space 8px, so a
/// 4-space tab stop every 32px) with tab stops `tab_size`, and hands `f` the
/// layout and its origin.
fn with_layout<R: 'static>(
    text: &'static str,
    tab_size: Option<usize>,
    f: impl FnOnce(&TextLayout, Point<gpui::Pixels>) -> R + 'static,
) -> R {
    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    in_prepaint(&mut app, move |window, cx| {
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: px(16.).into(),
            ..Default::default()
        };
        let styled = StyledText::new(SharedString::from(text)).with_runs(text_runs(
            text.len(),
            &style,
            &[],
        ));
        let layout = styled.layout().clone();
        let mut element = styled.into_any_element();
        let origin = point(px(7.), px(11.));
        let refinement = TextStyleRefinement {
            font_family: Some(BODY.into()),
            font_size: Some(px(16.).into()),
            tab_size,
            ..Default::default()
        };
        window.with_text_style(Some(refinement), |window| {
            element.layout_as_root(
                size(AvailableSpace::Definite(px(1000.)), AvailableSpace::MinContent),
                window,
                cx,
            );
            element.prepaint_at(origin, window, cx);
        });
        f(&layout, origin)
    })
}

/// x of byte `offset` of `text` from the text's left edge.
fn x_of(text: &'static str, tab_size: Option<usize>, offset: usize) -> f32 {
    with_layout(text, tab_size, move |layout, origin| {
        f32::from(layout.position_for_index(offset).unwrap().x - origin.x)
    })
}

/// A line of `text` with 10px per character, as a shaper gives it; tabs get
/// `tab_glyph` px (and no glyph at all when `None` — shapers differ).
fn raw_layout(text: &str, tab_glyph: Option<f32>) -> gpui::LineLayout {
    let glyph = |index: usize, x: f32| gpui::ShapedGlyph {
        id: gpui::GlyphId(0),
        position: point(px(x), px(0.)),
        index,
        is_emoji: false,
    };
    let mut glyphs = Vec::new();
    let mut x = 0.;
    for (index, c) in text.char_indices() {
        if c == '\t' {
            if let Some(w) = tab_glyph {
                glyphs.push(glyph(index, x));
                x += w;
            }
            continue;
        }
        glyphs.push(glyph(index, x));
        x += 10.;
    }
    gpui::LineLayout {
        font_size: px(10.),
        width: px(x),
        runs: vec![gpui::ShapedRun { font_id: gpui::FontId(0), glyphs }],
        len: text.len(),
        ..Default::default()
    }
}

fn glyph_xs(layout: &gpui::LineLayout) -> Vec<(usize, f32)> {
    layout.runs[0].glyphs.iter().map(|g| (g.index, f32::from(g.position.x))).collect()
}

#[test]
fn stop_advance_goes_to_the_next_stop() {
    assert_eq!(gpui::tab_stop_advance(0., 40.), 40.);
    assert_eq!(gpui::tab_stop_advance(10., 40.), 30.);
    assert_eq!(gpui::tab_stop_advance(40., 40.), 40.);
    assert_eq!(gpui::tab_stop_advance(5., 0.), 0.);
}

/// 모양 잡은 줄 고치기(gpui `apply_tab_stops`): 탭 글리프가 없거나(0) 폭이 제각각이어도 탭 뒤 글자는 탭 위치에.
#[test]
fn shaped_lines_move_to_stops_with_or_without_a_tab_glyph() {
    for tab_glyph in [None, Some(0.), Some(10.), Some(55.)] {
        let text = "\tX";
        let mut l = raw_layout(text, tab_glyph);
        gpui::apply_tab_stops(&mut l, text, |_| px(40.));
        assert_eq!(*glyph_xs(&l).last().unwrap(), (1, 40.), "{tab_glyph:?}");
        assert_eq!(l.width, px(50.));

        let text = "a\tb\t\tc";
        let mut l = raw_layout(text, tab_glyph);
        gpui::apply_tab_stops(&mut l, text, |_| px(40.));
        let x_of = |i: usize| glyph_xs(&l).into_iter().find(|g| g.0 == i).unwrap().1;
        assert_eq!(x_of(2), 40.); // b
        assert_eq!(x_of(5), 120.); // c: b 끝 50 → 80 → 120
        assert_eq!(l.width, px(130.));
        if tab_glyph.is_some() {
            // 탭 글리프는 탭 칸 시작에
            assert_eq!(x_of(1), 10.);
            assert_eq!(x_of(4), 80.);
        }
    }
}

#[test]
fn lines_without_tabs_and_rtl_lines_are_untouched() {
    let mut l = raw_layout("abc", None);
    assert!(!gpui::apply_tab_stops(&mut l, "abc", |_| px(40.)));
    assert_eq!(l.width, px(30.));
    // 글리프가 글 순서가 아닌 줄(오른쪽에서 왼쪽): 그대로
    let text = "a\tb";
    let mut l = raw_layout(text, Some(0.));
    l.runs[0].glyphs.reverse();
    assert!(!gpui::apply_tab_stops(&mut l, text, |_| px(40.)));
}

#[test]
fn tabs_run_to_the_next_tab_stop() {
    // 예전(탭 위치 없음): 탭은 글꼴 탭 글리프 폭(여기서는 한 글자 8px)
    assert_eq!(x_of("\tX", None, 1), 8.);
    // 탭 위치 4칸(32px)
    assert_eq!(x_of("\tX", Some(4), 1), 32.);
    assert_eq!(x_of("\t\tX", Some(4), 2), 64.);
    assert_eq!(x_of("ab\tX", Some(4), 3), 32.);
    // 네 칸을 채운 뒤 탭은 한 탭 전체
    assert_eq!(x_of("abcd\tX", Some(4), 5), 64.);
    // 간격 8
    assert_eq!(x_of("a\tX", Some(8), 2), 64.);
    // 둘째 줄도 줄 처음부터
    assert_eq!(x_of("ab\tX\n\tY", Some(4), 6), 32.);
    // 탭 없는 줄은 그대로
    assert_eq!(x_of("abc", Some(4), 2), 16.);
}

#[test]
fn hit_testing_uses_the_tab_layout() {
    with_layout("\tX", Some(4), |layout, origin| {
        let y = origin.y + layout.line_height() / 2.;
        // 탭 칸 안(20px)은 탭(0), 32px 뒤는 X(1)
        assert_eq!(layout.index_for_position(point(origin.x + px(20.), y)), Ok(0));
        assert_eq!(layout.index_for_position(point(origin.x + px(33.), y)), Ok(1));
        // 탭 다음 글자 자리 = 탭 위치
        assert_eq!(layout.position_for_index(1).unwrap().x - origin.x, px(32.));
    });
}

struct Root {
    view: Entity<TextViewState>,
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(600.))
            .h(px(400.))
            .overflow_hidden()
            .child(crate::TextSelectionLayer)
            .child(TextView::new(&self.view).scrollable(true).selectable(true))
    }
}

fn settle(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

/// 미리보기(TextView) 기본 탭 위치 4칸: 펜스 코드·인라인 코드·문단의 `\t` 뒤 글자가 공백 네 칸 뒤와 같은 자리, 끌어 고르면 탭 그대로.
#[gpui::test]
fn text_view_lays_tabs_to_stops_and_copies_them(cx: &mut TestAppContext) {
    cx.update(crate::init);
    // 코드 블록 끝 행 `Z`: 다음 행이 있는 행은 반 줄 높이를 더 받으므로(`text_line_bounds`) 비교할 두 행 뒤에 한 행을 둔다
    let source = "```\n\tX\n    X\nZ\n```\n\n`\tX` and `    X`\n\nA\tB\n\nA   B\n";
    let (root, cx) = cx.add_window_view(|_, cx| Root { view: cx.new(|cx| TextViewState::markdown(source, cx)) });
    settle(cx);
    let bounds = root.read_with(cx, |root, cx| root.view.read(cx).selection_adapter.text_bounds());
    // 코드 블록 두 행(`\tX`, `    X`)의 폭이 같다
    // 행: 코드 3(`\tX`, `    X`, `Z`) + 인라인 코드 흐름 조각 3(`\tX`, ` and `, `    X`) + 문단 2
    assert_eq!(bounds.len(), 8, "{bounds:?}");
    let (tab_row, space_row) = (bounds[0], bounds[1]);
    assert_eq!(tab_row.size.width, space_row.size.width, "{bounds:?}");
    assert!(tab_row.size.width > bounds[2].size.width * 3., "{bounds:?}");
    // 인라인 코드 `\tX` 와 `    X` 조각도 같은 폭
    assert_eq!(bounds[3].size.width, bounds[5].size.width, "{bounds:?}");
    // 문단 `A\tB` 와 `A   B`(공백 셋 = A 뒤 다음 탭 위치)도 같은 폭
    let paragraph = |bounds: &[gpui::Bounds<gpui::Pixels>], ix: usize| bounds[bounds.len() - 2 + ix].size.width;
    assert_eq!(paragraph(&bounds, 0), paragraph(&bounds, 1), "{bounds:?}");

    // 코드 첫 행을 끌어 고르면 원문 탭 그대로
    let row = tab_row;
    let start = point(row.left() + px(0.1), row.top() + row.size.height / 2.);
    let end = point(row.right() - px(0.1), row.top() + row.size.height / 2.);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    settle(cx);
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    settle(cx);
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    settle(cx);
    let copied = root.read_with(cx, |root, cx| root.view.read(cx).selected_text_in(None));
    assert!(copied.starts_with("\tX"), "{copied:?}");
    assert!(!copied.contains("    "), "{copied:?}");
    // 복사(클립보드에 넣는 글)도 앞 탭을 남긴다
    assert!(super::text_view::copied_text(&copied).starts_with("\tX"), "{copied:?}");
}

#[test]
fn copy_keeps_tabs_but_drops_surrounding_white_space() {
    use super::text_view::copied_text;
    assert_eq!(copied_text("\tX\n"), "\tX");
    assert_eq!(copied_text("\n  \tX\t \n"), "\tX\t");
    assert_eq!(copied_text("  a b  "), "a b");
    assert_eq!(copied_text(" \n "), "");
}

/// 표 칸 폭 재기(`measure_table_text_columns`)도 탭 위치로: 탭 든 칸이 열 폭을 정해도 그 칸이 접히지 않는다.
#[gpui::test]
fn table_columns_measure_tabs_like_they_paint(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let source = "| h |\n|---|\n| x\tyyyy |\n";
    let (root, cx) = cx.add_window_view(|_, cx| Root { view: cx.new(|cx| TextViewState::markdown(source, cx)) });
    settle(cx);
    let bounds = root.read_with(cx, |root, cx| root.view.read(cx).selection_adapter.text_bounds());
    // 머리 `h` 한 행 + 칸 `x\tyyyy` 한 행(재기가 탭을 글리프 폭으로 재면 칸이 좁아 둘째 행으로 접힌다)
    assert_eq!(bounds.len(), 2, "{bounds:?}");
    let (head, cell) = (bounds[0], bounds[1]);
    assert!(cell.size.width > head.size.width * 5., "{bounds:?}");
}
