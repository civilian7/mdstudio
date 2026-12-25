// lumiStudio: 새 파일 (2026-11-06) — 누를 수 있는 줄 안 칸(inline_box_click.rs) 머리 없는 창 시험(실제 마우스 사건)
use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, Modifiers, ParentElement as _, Pixels, Render, Size,
    Styled as _, TestAppContext, VisualTestContext, Window, div, px, size,
};

use crate::input::{ConcealReveal, EditorState, InlineBox, InlineBoxClick, InlineBoxRenderer};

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
    let window = cx.open_window(size(px(500.), px(300.)), |window, cx| {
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

fn renderer() -> InlineBoxRenderer {
    Rc::new(|_: &InlineBox, _: Size<Pixels>, _: &mut Window, _: &mut App| Some(div().size_full().into_any_element() as AnyElement))
}

const DOC: &str = "- [ ] 할 일\n- 항목\n끝";

/// `with_click` 칸 누르기 = 처리기(캐럿은 그대로 — 칸이 드러나지 않는다), 보통 칸 누르기 = 예전처럼 그 줄로 캐럿.
/// 처리기가 없으면 누를 수 있는 칸도 예전처럼.
#[gpui::test]
fn clickable_box_takes_the_press(cx: &mut TestAppContext) {
    let (e, mut cx) = editor(cx, DOC);
    let item = DOC.find("- 항목").unwrap();
    let end = DOC.len();
    let log: Rc<RefCell<Vec<InlineBoxClick>>> = Rc::default();
    e.update_in(&mut cx, |s, window, cx| {
        s.focus(window, cx);
        s.set_conceal_reveal(ConcealReveal::Groups, cx);
        s.set_inline_box_renderer(Some(renderer()), cx);
        s.set_inline_boxes(
            vec![InlineBox::new(0..5, px(16.), 10).with_reveal(0..DOC.find('\n').unwrap()).with_click(), InlineBox::new(item..item + 1, px(10.), 1)],
            cx,
        );
        s.set_selected_range(end..end, cx);
    });
    draw(&mut cx);
    let task = e.read_with(&cx, |s, _| s.clickable_inline_box_bounds(0)).expect("그린 할 일 칸");
    assert!(e.read_with(&cx, |s, _| s.clickable_inline_box_bounds(item)).is_none(), "보통 칸은 기억하지 않는다");
    // 처리기 없음: 예전처럼 줄로
    cx.simulate_click(task.center(), Modifiers::none());
    cx.run_until_parked();
    assert_ne!(e.read_with(&cx, |s, _| s.cursor()), end, "처리기가 없으면 캐럿이 그 줄로");
    // 처리기를 걸면 칸이 누르기를 받는다
    let l = log.clone();
    e.update(&mut cx, |s, cx| {
        s.set_inline_box_click_handler(Some(Rc::new(move |c: &InlineBoxClick, _: &mut Window, _: &mut App| l.borrow_mut().push(c.clone()))));
        s.set_selected_range(end..end, cx);
    });
    draw(&mut cx);
    let task = e.read_with(&cx, |s, _| s.clickable_inline_box_bounds(0)).expect("그린 할 일 칸");
    cx.simulate_click(task.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(log.borrow().len(), 1);
    assert_eq!((log.borrow()[0].id, log.borrow()[0].range.clone()), (10, 0..5));
    assert_eq!(e.read_with(&cx, |s, _| s.cursor()), end, "캐럿은 그대로");
    // Alt 누르기는 칸이 받지 않는다(여러 캐럿 몫)
    cx.simulate_click(task.center(), Modifiers { alt: true, ..Default::default() });
    cx.run_until_parked();
    assert_eq!(log.borrow().len(), 1);
    // 보통 칸 누르기: 줄로
    e.update(&mut cx, |s, cx| s.set_selected_range(end..end, cx));
    draw(&mut cx);
    let plain = cx.debug_bounds("lumi-inline-box-1").expect("보통 칸");
    cx.simulate_click(plain.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(log.borrow().len(), 1);
    assert_ne!(e.read_with(&cx, |s, _| s.cursor()), end);
}
