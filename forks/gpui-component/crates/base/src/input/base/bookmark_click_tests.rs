// lumiStudio: 새 파일 (2026-10-29) — 거터 북마크 칸 누르기 시험(`state.rs` 시험 모듈 안에 붙는다, bookmark_click.rs)
// lumiStudio: 수정함 (2026-11-19) — 배율 줄 칸 판정 시험
use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext};

use crate::input::BookmarkGutterClick;

/// 줄 번호·북마크 거터를 켠 편집기(초점, 캐럿은 0).
fn editor_with(
    cx: &mut TestAppContext,
    text: &str,
    f: impl FnOnce(InputBaseState<EditorMode>) -> InputBaseState<EditorMode> + 'static,
) -> (Entity<InputBaseState<EditorMode>>, VisualTestContext) {
    cx.update(crate::init);
    let view = InputView::<EditorMode>::build_editor(cx, move |s| f(s.line_number(true).bookmark_gutter(true)));
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input.clone();
    let text = text.to_string();
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value(&text, window, cx);
            state.focus(window, cx);
        });
    });
    cx.run_until_parked();
    (input, cx)
}

fn marks(cx: &mut VisualTestContext, input: &Entity<InputBaseState<EditorMode>>) -> Vec<usize> {
    input.read_with(cx, |s, _| s.bookmarks().iter().map(|b| b.line).collect())
}

fn gutter_point(cx: &mut VisualTestContext, input: &Entity<InputBaseState<EditorMode>>, line: usize) -> Point<Pixels> {
    input.read_with(cx, |s, _| s.bookmark_gutter_point(line).expect("북마크 칸 자리"))
}

fn press(cx: &mut VisualTestContext, at: Point<Pixels>, button: MouseButton, modifiers: Modifiers) {
    cx.simulate_mouse_move(at, None, modifiers);
    cx.simulate_mouse_down(at, button, modifiers);
    cx.simulate_mouse_up(at, button, modifiers);
    cx.run_until_parked();
}

const TEXT: &str = "SELECT 1;\nSELECT 2;\nSELECT 3;\nSELECT 4;";

#[gpui::test]
fn gutter_click_toggles_bookmark_and_moves_caret(cx: &mut TestAppContext) {
    let (input, mut cx) = editor_with(cx, TEXT, |s| s);
    // 고른 글이 있어도 칸을 누르면 그 줄 처음으로 캐럿(선택은 접힌다, 델파이 DoOnLeftMarginClick)
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_selected_range(2..5, cx)));
    let at = gutter_point(&mut cx, &input, 2);
    press(&mut cx, at, MouseButton::Left, Modifiers::none());
    assert_eq!(marks(&mut cx, &input), vec![2]);
    input.read_with(&cx, |s, _| {
        assert_eq!(s.cursor(), 20, "그 줄 처음");
        assert!(s.selected_range().is_empty(), "선택이 접힌다");
        assert_eq!(s.text.to_string(), TEXT, "글은 그대로");
    });
    // 다른 줄도 켜고, 같은 줄을 다시 누르면 끈다
    let at0 = gutter_point(&mut cx, &input, 0);
    press(&mut cx, at0, MouseButton::Left, Modifiers::none());
    assert_eq!(marks(&mut cx, &input), vec![0, 2]);
    press(&mut cx, at, MouseButton::Left, Modifiers::none());
    assert_eq!(marks(&mut cx, &input), vec![0]);
    // 실행 취소는 글 기록이라 북마크와 무관하다(되돌릴 편집이 없다)
    cx.update(|window, cx| input.update(cx, |s, cx| s.undo(&Undo, window, cx)));
    assert_eq!(marks(&mut cx, &input), vec![0]);
    // 칸을 눌러 켠 북마크도 편집을 따라간다(맨 앞에 줄 하나)
    cx.update(|window, cx| {
        input.update(cx, |s, cx| {
            s.set_selected_range(0..0, cx);
            s.insert("-- x\n", window, cx);
        })
    });
    assert_eq!(marks(&mut cx, &input), vec![1]);
}

#[gpui::test]
fn other_gutter_parts_and_buttons_do_not_toggle(cx: &mut TestAppContext) {
    let (input, mut cx) = editor_with(cx, TEXT, |s| s);
    let at = gutter_point(&mut cx, &input, 1);
    // 줄 번호 쪽(북마크 칸 바로 오른쪽)
    let beside = at + point(crate::input::bookmarks::BOOKMARK_GUTTER_WIDTH, px(0.));
    press(&mut cx, beside, MouseButton::Left, Modifiers::none());
    assert!(marks(&mut cx, &input).is_empty(), "줄 번호 누르기는 토글하지 않는다");
    // 오른쪽 단추, Alt(여러 캐럿 몫)
    press(&mut cx, at, MouseButton::Right, Modifiers::none());
    assert!(marks(&mut cx, &input).is_empty(), "오른쪽 단추");
    press(&mut cx, at, MouseButton::Left, Modifiers { alt: true, ..Default::default() });
    assert!(marks(&mut cx, &input).is_empty(), "Alt+누르기");
    // 거터를 끄면 칸이 없다
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_bookmark_gutter(false, cx)));
    cx.run_until_parked();
    input.read_with(&cx, |s, _| assert!(s.bookmark_gutter_point(1).is_none()));
    press(&mut cx, at, MouseButton::Left, Modifiers::none());
    assert!(marks(&mut cx, &input).is_empty(), "거터가 꺼지면 토글 없음");
}

/// (2026-11-19) 글자 배율 줄(MDStudio 제목 줄)의 칸 판정은 배율 행 높이 전체 — 예전엔 기본 줄 높이만이라 아래쪽(배율 2 면 절반)이
/// `None` 이었다(docs/99 7번).
#[gpui::test]
fn scaled_row_gutter_cell_covers_the_whole_row(cx: &mut TestAppContext) {
    use crate::input::{BlockContext, BlockRenderer, EditorBlock};
    let (input, mut cx) = editor_with(cx, TEXT, |s| s);
    let nothing: BlockRenderer =
        Rc::new(|_: &EditorBlock, _: &BlockContext, _: &mut Window, _: &mut App| None::<gpui::AnyElement>);
    cx.update(|_, cx| {
        input.update(cx, |s, cx| {
            s.set_block_renderer(Some(nothing), cx);
            s.set_blocks(vec![EditorBlock::new(1..2, 0, false, 1).with_text_scale(2.)], cx);
        })
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
    let (x, top1, h) = input.read_with(&cx, |s, _| {
        let layout = s.last_layout.as_ref().unwrap();
        let p = s.bookmark_gutter_point(1).unwrap();
        (p.x, s.last_bounds.unwrap().origin.y + layout.line_top(1), layout.line_height)
    });
    let line_at = |cx: &mut VisualTestContext, dy: f32| input.read_with(cx, |s, _| s.bookmark_gutter_line_at(point(x, top1 + px(dy))));
    // 배율 2 줄: 위쪽 끝부터 아래쪽 끝 바로 앞까지 그 줄, 그 아래는 다음 줄
    let row = f32::from(h) * 2.;
    for dy in [1.0, f32::from(h) * 0.5, f32::from(h) * 1.2, row - 1.] {
        assert_eq!(line_at(&mut cx, dy), Some(1), "dy={dy} (행 높이 {row})");
    }
    assert_eq!(line_at(&mut cx, row + 1.), Some(2));
    // 누르기도 같은 판정: 아래쪽 절반을 눌러도 그 줄 북마크
    press(&mut cx, point(x, top1 + px(row * 0.8)), MouseButton::Left, Modifiers::none());
    assert_eq!(marks(&mut cx, &input), vec![1]);
}

#[gpui::test]
fn handler_receives_click_instead_of_default_toggle(cx: &mut TestAppContext) {
    let seen: Rc<RefCell<Vec<BookmarkGutterClick>>> = Rc::default();
    let got = seen.clone();
    let (input, mut cx) = editor_with(cx, TEXT, move |s| {
        s.on_bookmark_gutter_click(move |click, _, _| got.borrow_mut().push(*click))
    });
    let at = gutter_point(&mut cx, &input, 3);
    let ctrl = Modifiers { control: true, ..Default::default() };
    press(&mut cx, at, MouseButton::Left, ctrl);
    let seen = seen.borrow().clone();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].line, 3);
    assert!(seen[0].modifiers.control);
    assert!(marks(&mut cx, &input).is_empty(), "처리기가 있으면 편집기는 직접 토글하지 않는다");
    input.read_with(&cx, |s, _| assert_eq!(s.cursor(), 30, "처리기 전에 캐럿은 그 줄 처음"));
}
