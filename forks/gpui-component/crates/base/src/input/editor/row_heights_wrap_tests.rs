// lumiStudio: 새 파일 (2026-11-04, MDStudio 9차 H) — 배율 줄 소프트 줄 바꿈·눈금·IME 높이 머리 없는 창 시험(row_heights.rs)
use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, EntityInputHandler as _, IntoElement, ParentElement as _, Pixels, Render,
    Styled as _, TestAppContext, VisualTestContext, Window, div, point, px, size,
};

use crate::input::{BlockContext, BlockRenderer, EditorBlock, EditorState};

struct Harness(Entity<EditorState>);

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.0.clone())
    }
}

fn editor(cx: &mut TestAppContext, text: &str, wrap: bool) -> (Entity<EditorState>, VisualTestContext) {
    cx.update(crate::init);
    let mut editor = None;
    let text = text.to_string();
    let window = cx.open_window(size(px(400.), px(300.)), |window, cx| {
        let state = cx.new(|cx| EditorState::new(window, cx).soft_wrap(wrap).default_value(text));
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

fn nothing() -> BlockRenderer {
    Rc::new(|_: &EditorBlock, _: &BlockContext, _: &mut Window, _: &mut App| None::<AnyElement>)
}

fn rows_of(editor: &Entity<EditorState>, cx: &mut VisualTestContext, line: usize) -> usize {
    editor.read_with(cx, |s, _| s.display_map.buffer_line_to_display_row_range(line).map_or(0, |r| r.len()))
}

fn lh(editor: &Entity<EditorState>, cx: &mut VisualTestContext) -> Pixels {
    editor.read_with(cx, |s, _| s.last_layout.as_ref().unwrap().line_height)
}

const LONG: &str = "# alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma\nnext\n";

#[gpui::test]
fn scaled_line_wraps_at_scaled_width(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, LONG, true);
    draw(&mut cx);
    draw(&mut cx);
    let plain = rows_of(&editor, &mut cx, 0);
    assert!(plain >= 2, "기본 크기로도 줄이 꺾인다: {plain}");
    editor.update(&mut cx, |s, cx| {
        s.set_block_renderer(Some(nothing()), cx);
        s.set_blocks(vec![EditorBlock::new(0..1, 0, false, 1).with_text_scale(2.)], cx);
    });
    draw(&mut cx);
    let big = rows_of(&editor, &mut cx, 0);
    assert!(big >= plain * 2 - 1 && big > plain, "글자 2배 줄은 너비 ÷ 2 로 꺾인다: {plain} → {big}");
    // 다른 줄은 그대로, 다음 줄은 한 행
    assert_eq!(rows_of(&editor, &mut cx, 1), 1);
    // 큰 줄의 각 행 글이 보이는 칸 안(화면 폭 ÷ 배율)에 들어간다
    let (shown, input_w) = editor.read_with(&cx, |s, _| {
        let l = s.last_layout.as_ref().unwrap();
        let w = l.lines.first().map(|line| line.longest_width).unwrap_or_default();
        (w, s.input_bounds.size.width)
    });
    assert!(shown <= input_w + px(1.), "큰 줄 행 폭 {shown:?} ≤ 칸 {input_w:?}");

    // 편집으로 큰 줄이 아래로 밀려도(블록이 따라감) 꺾임 그대로
    editor.update_in(&mut cx, |s, window, cx| {
        s.replace_text_in_range(Some(0..0), "top\n", window, cx);
    });
    draw(&mut cx);
    assert_eq!(rows_of(&editor, &mut cx, 0), 1, "새 0 줄");
    assert_eq!(rows_of(&editor, &mut cx, 1), big, "밀린 큰 줄");

    // 배율을 지우면 예전 꺾임
    editor.update(&mut cx, |s, cx| s.set_blocks(Vec::new(), cx));
    draw(&mut cx);
    assert_eq!(rows_of(&editor, &mut cx, 1), plain);
}

#[gpui::test]
fn ticks_and_ime_follow_pixel_heights(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, "# Title\none\ntwo\n", false);
    editor.update_in(&mut cx, |s, window, cx| {
        s.focus(window, cx);
        s.set_block_renderer(Some(nothing()), cx);
        s.set_blocks(vec![EditorBlock::new(0..1, 0, false, 1).with_text_scale(1.5)], cx);
    });
    draw(&mut cx);
    let h = lh(&editor, &mut cx);
    editor.read_with(&cx, |s, _| {
        let dm = &s.display_map;
        // 눈금 가운데: 0 줄 = 0.75, 1 줄 = 1.5 + 0.5
        assert_eq!(dm.tick_center_units(0), 0.75);
        assert_eq!(dm.tick_center_units(1), 2.);
    });
    // IME 후보 자리: 큰 줄은 행 높이 1.5h, 다음 줄은 h
    let ime = |cx: &mut VisualTestContext, at: usize| -> Bounds<Pixels> {
        editor.update_in(cx, |s, window, cx| {
            let b = Bounds::new(point(px(0.), px(0.)), size(px(400.), px(300.)));
            s.bounds_for_range(at..at, b, window, cx).unwrap()
        })
    };
    let big = ime(&mut cx, 2);
    assert!((big.size.height - h * 1.5).abs() < px(0.5), "큰 줄 IME 높이 {:?} = 1.5h({h:?})", big.size.height);
    let small = ime(&mut cx, "# Title\n".len() + 1);
    assert!((small.size.height - h).abs() < px(0.5), "보통 줄 IME 높이 {:?}", small.size.height);
    assert!(small.origin.y >= big.origin.y + h * 1.5 - px(0.5), "다음 줄은 큰 줄 아래");
}
