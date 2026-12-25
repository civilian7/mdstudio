// lumiStudio: 새 파일 (2026-11-07) — 미니맵 닫기 단추 시험(`state.rs` 시험 모듈 안에 붙는다, minimap_close.rs)
use std::cell::Cell;
use std::rc::Rc;

use super::*;
use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext};

use crate::input::{EditorRegion, ScrollJump};

fn long_text(lines: usize) -> String {
    (0..lines).map(|i| format!("{i:04} SELECT a, b FROM t WHERE x = {i};")).collect::<Vec<_>>().join("\n")
}

/// 미니맵을 켠 긴 글 편집기(처리기는 `with_close`면 건다). 돌려주는 셈 칸은 처리기가 불린 횟수.
fn minimap_editor(cx: &mut TestAppContext, with_close: bool) -> (Entity<InputBaseState<EditorMode>>, VisualTestContext, Rc<Cell<usize>>) {
    cx.update(crate::init);
    let view = InputView::<EditorMode>::build_editor(cx, |s| s.line_number(true));
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input.clone();
    let calls = Rc::new(Cell::new(0usize));
    let text = long_text(400);
    let counter = calls.clone();
    cx.update(|window, cx| {
        input.update(cx, |s, cx| {
            s.set_value(&text, window, cx);
            s.set_minimap(true, cx);
            if with_close {
                let counter = counter.clone();
                s.set_minimap_close_handler(Some(Rc::new(move |_, _| counter.set(counter.get() + 1))), None, cx);
            }
        });
    });
    cx.run_until_parked();
    draw(&mut cx);
    (input, cx, calls)
}

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>, button: MouseButton) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_mouse_down(at, button, Modifiers::none());
    cx.simulate_mouse_up(at, button, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn no_handler_no_button(cx: &mut TestAppContext) {
    let (input, mut cx, _) = minimap_editor(cx, false);
    let stats = input.read_with(&cx, |s, _| s.minimap_stats().expect("미니맵"));
    assert!(stats.close_button.is_none(), "처리기가 없으면 단추를 그리지 않는다");
    assert!(cx.debug_bounds("lumi-minimap-close").is_none());
    assert!(!input.read_with(&cx, |s, _| s.minimap_close_enabled()));
}

#[gpui::test]
fn the_button_sits_at_the_band_top_right(cx: &mut TestAppContext) {
    let (input, mut cx, _) = minimap_editor(cx, true);
    let stats = input.read_with(&cx, |s, _| s.minimap_stats().expect("미니맵"));
    let b = stats.close_button.expect("단추");
    let band = stats.band;
    assert!(band.contains(&b.origin) && b.right() <= band.right() && b.bottom() <= band.bottom(), "띠 안: {b:?} / {band:?}");
    assert!(b.top() - band.top() < px(6.), "띠 위쪽");
    assert!(band.right() - b.right() < px(6.), "띠 오른쪽");
    assert!(b.size.width >= px(16.) && b.size.width <= px(24.), "상자 크기 {:?}", b.size);
    assert_eq!(b.size.width, b.size.height);
    // 그린 요소의 자리와 같다
    assert_eq!(cx.debug_bounds("lumi-minimap-close"), Some(b));
    // 미니맵을 끄면 단추도 없다
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_minimap(false, cx)));
    cx.run_until_parked();
    draw(&mut cx);
    assert!(input.read_with(&cx, |s, _| s.minimap_stats()).is_none());
    assert!(cx.debug_bounds("lumi-minimap-close").is_none());
}

#[gpui::test]
fn pressing_the_button_calls_the_handler_and_does_not_scroll(cx: &mut TestAppContext) {
    let (input, mut cx, calls) = minimap_editor(cx, true);
    // 가운데쯤으로 스크롤해 둔다(띠 위쪽을 누르면 원래는 위로 이동한다)
    cx.update(|_, cx| {
        input.update(cx, |s, cx| {
            for _ in 0..5 {
                s.scroll_jump(ScrollJump::PageDown, cx);
            }
        })
    });
    cx.run_until_parked();
    draw(&mut cx);
    let before = input.read_with(&cx, |s, _| (s.scroll_offset(), s.cursor()));
    assert!(before.0.y < px(0.), "스크롤됨");
    let b = input.read_with(&cx, |s, _| s.minimap_stats().unwrap().close_button.unwrap());
    click(&mut cx, b.center(), MouseButton::Left);
    assert_eq!(calls.get(), 1, "처리기 한 번");
    let after = input.read_with(&cx, |s, _| (s.scroll_offset(), s.cursor()));
    assert_eq!(after, before, "미니맵 이동·캐럿 이동 없음");
    // 슬라이더를 잡지 않았다: 누른 채 끌어도 스크롤이 그대로
    cx.simulate_mouse_move(point(b.center().x, b.center().y + px(80.)), Some(MouseButton::Left), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(input.read_with(&cx, |s, _| s.scroll_offset()), before.0, "끌기로 이동하지 않는다");

    // 단추 밖(같은 높이, 띠 왼쪽) 누르기는 예전처럼 미니맵 이동
    let band = input.read_with(&cx, |s, _| s.minimap_stats().unwrap().band);
    draw(&mut cx);
    click(&mut cx, point(band.left() + px(4.), b.center().y), MouseButton::Left);
    assert_eq!(calls.get(), 1, "단추 밖은 처리기를 부르지 않는다");
    assert_ne!(input.read_with(&cx, |s, _| s.scroll_offset()), before.0, "띠 누르기는 이동");
}

#[gpui::test]
fn right_click_on_the_button_is_the_minimap_region(cx: &mut TestAppContext) {
    let (input, mut cx, calls) = minimap_editor(cx, true);
    cx.update(|_, cx| input.update(cx, |s, _| s.set_region_context_menus(true)));
    let b = input.read_with(&cx, |s, _| s.minimap_stats().unwrap().close_button.unwrap());
    assert_eq!(input.read_with(&cx, |s, _| s.region_at(b.center())), EditorRegion::Minimap);
    let before = input.read_with(&cx, |s, _| (s.scroll_offset(), s.cursor()));
    click(&mut cx, b.center(), MouseButton::Right);
    assert_eq!(calls.get(), 0, "오른쪽 누르기는 단추가 받지 않는다");
    assert_eq!(input.read_with(&cx, |s, _| (s.scroll_offset(), s.cursor())), before);
}

#[gpui::test]
fn trigger_needs_a_handler_and_a_shown_minimap(cx: &mut TestAppContext) {
    let (input, mut cx, calls) = minimap_editor(cx, true);
    assert!(cx.update(|window, cx| input.update(cx, |s, cx| s.trigger_minimap_close(window, cx))));
    cx.run_until_parked();
    assert_eq!(calls.get(), 1);
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_minimap_close_handler(None, None, cx)));
    assert!(!cx.update(|window, cx| input.update(cx, |s, cx| s.trigger_minimap_close(window, cx))));
}
