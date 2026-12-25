// lumiStudio: 새 파일 (2026-11-04, MDStudio 8차 E) — 줄마다 다른 높이 머리 없는 창 시험(row_heights.rs)
use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, Modifiers, ParentElement as _, Pixels, Render,
    Styled as _, TestAppContext, VisualTestContext, Window, div, point, px, size,
};

use crate::input::{BlockContext, BlockRenderer, EditorBlock, EditorState, RopeExt as _};

struct Harness(Entity<EditorState>);

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.0.clone())
    }
}

fn editor(cx: &mut TestAppContext, text: &str) -> (Entity<EditorState>, VisualTestContext) {
    cx.update(crate::init);
    let mut editor = None;
    let text = text.to_string();
    let window = cx.open_window(size(px(400.), px(300.)), |window, cx| {
        let state = cx.new(|cx| EditorState::new(window, cx).soft_wrap(false).default_value(text));
        editor = Some(state.clone());
        Harness(state)
    });
    (editor.unwrap(), VisualTestContext::from_window(window.into(), cx))
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
}

fn lh(editor: &Entity<EditorState>, cx: &mut VisualTestContext) -> Pixels {
    editor.read_with(cx, |s, _| s.last_layout.as_ref().unwrap().line_height)
}

/// 아무것도 그리지 않는 처리기(덮지 않는 블록만 쓴다 — 원문이 보인다).
fn nothing() -> BlockRenderer {
    Rc::new(|_: &EditorBlock, _: &BlockContext, _: &mut Window, _: &mut App| None::<AnyElement>)
}

fn caret(editor: &Entity<EditorState>, cx: &mut VisualTestContext) -> gpui::Bounds<Pixels> {
    editor.read_with(cx, |s, _| {
        let b = s.last_layout.as_ref().unwrap().cursor_bounds.unwrap();
        let o = s.last_bounds.unwrap().origin;
        gpui::Bounds::new(b.origin - o, b.size)
    })
}

const DOC: &str = "# Title\none\ntwo\nthree\nfour\nfive\n";

#[gpui::test]
fn fractional_heights_push_lines_by_pixels(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, DOC);
    editor.update(&mut cx, |s, cx| {
        s.set_block_renderer(Some(nothing()), cx);
        s.set_blocks(
            vec![
                // 0 줄: 글자 1.5배 → 행 높이 1.5
                EditorBlock::new(0..1, 0, false, 1).with_text_scale(1.5),
                // 2 줄 아래: 빈 칸 1줄 + 반 줄
                EditorBlock::new(2..3, 1, false, 2).with_extra_below(0.5),
            ],
            cx,
        );
    });
    draw(&mut cx);
    let h = lh(&editor, &mut cx);
    let tops = editor.read_with(&cx, |s, _| s.visible_line_tops());
    assert_eq!(&tops[..5], &[(0, px(0.)), (1, h * 1.5), (2, h * 2.5), (3, h * 5.), (4, h * 6.)]);
    editor.read_with(&cx, |s, _| {
        let dm = &s.display_map;
        assert!(dm.has_fractional_rows());
        assert_eq!(dm.extra_row_units(), 2.);
        assert_eq!(dm.row_scale_for_buffer_line(0), 1.5);
        assert_eq!(dm.row_scale_for_buffer_line(1), 1.);
        // 위치 → 행: 큰 줄 아래쪽(1.4)도 0 행, 빈 칸(3.9)은 그 위 행(2), 4.0 아래는 3 행
        assert_eq!(dm.display_row_at_y(h * 1.4, h), 0);
        assert_eq!(dm.display_row_at_y(h * 1.6, h), 1);
        assert_eq!(dm.display_row_at_y(h * 4.9, h), 2);
        assert_eq!(dm.display_row_at_y(h * 5.1, h), 3);
        // 표시 행 API 는 그대로
        assert_eq!(dm.buffer_line_to_display_row(3), 3);
    });
    // 블록을 끄면 예전 자리
    editor.update(&mut cx, |s, cx| s.set_block_renderer(None, cx));
    draw(&mut cx);
    let tops = editor.read_with(&cx, |s, _| s.visible_line_tops());
    assert_eq!(&tops[..3], &[(0, px(0.)), (1, h), (2, h * 2.)]);
    assert!(!editor.read_with(&cx, |s, _| s.display_map.has_fractional_rows()));
}

#[gpui::test]
fn scaled_line_keeps_caret_selection_and_hit_test_on_big_glyphs(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, DOC);
    let end = "# Title".len();
    editor.update_in(&mut cx, |s, window, cx| {
        s.focus(window, cx);
        s.set_selected_range(end..end, cx);
    });
    draw(&mut cx);
    let h = lh(&editor, &mut cx);
    let small = caret(&editor, &mut cx);

    // 캐럿이 그 줄에 있어도 큰 글씨로 배치한다(덮지 않는 블록).
    editor.update(&mut cx, |s, cx| {
        s.set_block_renderer(Some(nothing()), cx);
        s.set_blocks(vec![EditorBlock::new(0..1, 0, false, 1).with_text_scale(2.)], cx);
    });
    draw(&mut cx);
    let big = caret(&editor, &mut cx);
    let gutter = editor.read_with(&cx, |s, _| s.last_layout.as_ref().unwrap().line_number_width);
    let ratio = f32::from(big.origin.x - gutter) / f32::from(small.origin.x - gutter);
    assert!((1.8..2.2).contains(&ratio), "캐럿 x 가 큰 글씨 끝: {small:?} → {big:?} ({ratio})");
    assert!(big.size.height > small.size.height * 1.9, "캐럿 높이도 배율만큼: {small:?} → {big:?}");
    assert!(big.origin.y < h * 2., "캐럿은 0 줄 안");

    // 큰 글씨 한가운데 누르기 → 그 글자 근처(작은 글씨 자리가 아니다)
    let origin = editor.read_with(&cx, |s, _| s.last_bounds.unwrap().origin);
    let mid_x = (big.origin.x - gutter) / 2. + gutter;
    cx.simulate_click(point(origin.x + mid_x, origin.y + h * 1.5), Modifiers::none());
    cx.run_until_parked();
    let at = editor.read_with(&cx, |s, _| s.cursor());
    assert!((2..=5).contains(&at), "가운데 누르기는 # Title 가운데 글자: {at}");

    // 다음 줄(1 줄)은 큰 줄 아래 2h 에서 시작 — 그 아래 누르기는 1 줄
    cx.simulate_click(point(origin.x + gutter + px(2.), origin.y + h * 2.5), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(editor.read_with(&cx, |s, _| s.cursor()), DOC.find("one").unwrap());

    // 0 줄 전체 선택 → 칠한 선택 높이가 2h(행 높이)
    editor.update(&mut cx, |s, cx| s.set_selected_range(0..end, cx));
    draw(&mut cx);
    let tops = editor.read_with(&cx, |s, _| s.visible_line_tops());
    assert_eq!(tops[1], (1, h * 2.));

    // 위아래 이동은 행으로(큰 줄에서 아래 = 1 줄)
    editor.update(&mut cx, |s, cx| s.set_selected_range(2..2, cx));
    cx.simulate_keystrokes("down");
    let c = editor.read_with(&cx, |s, _| s.cursor());
    assert!(c >= DOC.find("one").unwrap() && c <= DOC.find("one").unwrap() + 3, "아래 = 1 줄: {c}");
}

#[gpui::test]
fn page_down_and_reveal_use_pixel_heights(cx: &mut TestAppContext) {
    let text: String = (0..200).map(|i| format!("line {i}\n")).collect();
    let (editor, mut cx) = editor(cx, &text);
    editor.update_in(&mut cx, |s, window, cx| {
        s.set_block_renderer(Some(nothing()), cx);
        // 짝수 줄마다 글자 2배 → 내용 높이 = 200 + 100 줄
        s.set_blocks((0..200).step_by(2).map(|l| EditorBlock::new(l..l + 1, 0, false, l as u64).with_text_scale(2.)).collect(), cx);
        s.focus(window, cx);
        s.set_selected_range(0..0, cx);
    });
    draw(&mut cx);
    let h = lh(&editor, &mut cx);
    let (scroll_h, view_h) = editor.read_with(&cx, |s, _| (s.scroll_size.height, s.input_bounds.size.height));
    assert!(scroll_h >= h * 300., "내용 높이에 소수 높이까지: {scroll_h:?}");

    // PageDown: 한 화면 높이만큼(행 수 = 화면 ÷ 1.5 줄 정도), 균일 높이 행 수보다 적다
    let uniform = (view_h / h) as usize;
    cx.simulate_keystrokes("pagedown");
    draw(&mut cx);
    let line = editor.read_with(&cx, |s, _| s.text.offset_to_point(s.cursor()).row);
    assert!(line > 0 && line < uniform, "PageDown 행 수 {line} < 균일 {uniform}");

    // 끝으로 가면 캐럿이 보인다(드러내기가 화소 높이를 셈)
    editor.update(&mut cx, |s, cx| {
        let n = s.text.len();
        s.set_selected_range(n..n, cx);
    });
    draw(&mut cx);
    draw(&mut cx);
    // 캐럿 사각형은 스크롤 반영 전 — 세로 스크롤을 더해 보이는 칸 안인지 본다.
    let (c, input_top, scroll) = editor.read_with(&cx, |s, _| {
        (s.last_layout.as_ref().unwrap().cursor_bounds.unwrap(), s.input_bounds.top(), s.scroll_handle.offset().y)
    });
    let rel = c.origin.y - input_top + scroll;
    assert!(rel >= px(0.) && rel + c.size.height <= view_h + h, "끝 캐럿이 보인다: {c:?} 위 {input_top:?} / {view_h:?}");
    let tops = editor.read_with(&cx, |s, _| s.visible_line_tops());
    assert!(tops.iter().any(|(l, _)| *l == 199), "마지막 줄이 보이는 범위에");
}

/// lumiStudio (2026-11-10): 좁은 줄 — 블록 없이도 그 줄들의 행 높이만 줄어 아래 줄이 당겨진다. 글자 배율은 1 그대로.
#[gpui::test]
fn tight_lines_shrink_only_the_row_height(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, DOC);
    draw(&mut cx);
    editor.update(&mut cx, |s, cx| {
        // 1~2 줄을 0.8 배, 겹치는 범위·1 이상·빈 범위는 버린다
        s.set_tight_lines(vec![(1..3, 0.8), (2..4, 0.7), (4..5, 1.0), (5..5, 0.6)], cx);
        assert_eq!(s.tight_lines(), &[(1..3, 0.8)]);
    });
    draw(&mut cx);
    let h = lh(&editor, &mut cx);
    let tops = editor.read_with(&cx, |s, _| s.visible_line_tops());
    let near = |a: Pixels, b: Pixels| (f32::from(a) - f32::from(b)).abs() < 0.01;
    assert!(near(tops[1].1, h) && near(tops[2].1, h * 1.8) && near(tops[3].1, h * 2.6) && near(tops[4].1, h * 3.6), "{tops:?}");
    editor.read_with(&cx, |s, _| {
        let dm = &s.display_map;
        assert!(dm.has_fractional_rows());
        assert_eq!(dm.tight_for_buffer_line(1), 0.8);
        assert_eq!(dm.tight_for_buffer_line(3), 1.);
        assert_eq!(dm.row_scale_for_buffer_line(1), 1., "글자 크기는 그대로");
        assert!((dm.row_height_units(2) - 0.8).abs() < 1e-6);
        assert_eq!(dm.display_row_at_y(h * 1.7, h), 1);
        assert_eq!(dm.display_row_at_y(h * 1.9, h), 2);
    });
    // 비우면 예전 자리
    editor.update(&mut cx, |s, cx| s.set_tight_lines(Vec::new(), cx));
    draw(&mut cx);
    let tops = editor.read_with(&cx, |s, _| s.visible_line_tops());
    assert_eq!(&tops[..3], &[(0, px(0.)), (1, h), (2, h * 2.)]);
    assert!(!editor.read_with(&cx, |s, _| s.display_map.has_fractional_rows()));
}
