// lumiStudio: 새 파일 (2026-11-04, MDStudio 8차 E ④) — 줄 안 덧그림 칸(conceal.rs `InlineBox`) 머리 없는 창 시험
use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, Modifiers, ParentElement as _, Pixels, Render, Size,
    Styled as _, TestAppContext, VisualTestContext, Window, div, point, px, size,
};

use crate::input::{EditorState, InlineBox, InlineBoxRenderer};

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

fn renderer(log: Rc<RefCell<Vec<(u64, Size<Pixels>)>>>) -> InlineBoxRenderer {
    Rc::new(move |b: &InlineBox, sz: Size<Pixels>, _: &mut Window, _: &mut App| {
        log.borrow_mut().push((b.id, sz));
        Some(div().size_full().into_any_element() as AnyElement)
    })
}

const DOC: &str = "ab $x$ cd\nnext\n";

/// 칸 하나: 그 범위가 칸 폭만큼 비고(뒤 글이 밀림), 그리기가 그 자리·크기를 받는다. 캐럿이 그 줄에 오면 원문(같은 프레임).
/// 끄면 예전 자리. 기록·글은 그대로.
#[gpui::test]
fn inline_box_reserves_its_width_and_reveals_on_the_caret_line(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, DOC);
    let log: Rc<RefCell<Vec<(u64, Size<Pixels>)>>> = Rc::default();
    let next = DOC.find("next").unwrap();

    // 칸 없을 때 범위 끝(6) x
    editor.update_in(&mut cx, |s, window, cx| {
        s.focus(window, cx);
        s.set_selected_range(6..6, cx);
    });
    draw(&mut cx);
    let plain_x = editor.read_with(&cx, |s, _| s.text_geometry().unwrap().caret_x);
    let src_w = editor.read_with(&cx, |s, _| s.text_geometry().unwrap().cell_width) * 3.; // "$x$"
    editor.update(&mut cx, |s, cx| {
        s.set_inline_box_renderer(Some(renderer(log.clone())), cx);
        s.set_inline_boxes(vec![InlineBox::new(3..6, px(80.), 7)], cx);
        s.set_selected_range(next..next, cx);
    });
    draw(&mut cx);
    draw(&mut cx);
    editor.read_with(&cx, |s, _| assert_eq!(&*s.effective_inline_boxes(), &[InlineBox::new(3..6, px(80.), 7)]));
    let (id, sz) = *log.borrow().last().expect("그리기가 불림");
    let lh = editor.read_with(&cx, |s, _| s.last_layout.as_ref().unwrap().line_height);
    assert_eq!((id, sz), (7, size(px(80.), lh)));
    let el = cx.debug_bounds("lumi-inline-box-7").expect("칸 요소");
    let g = editor.read_with(&cx, |s, _| s.text_geometry().unwrap());
    let ab = g.cell_width * 3.; // "ab "
    assert!((el.left() - (g.text_left + ab)).abs() < px(1.), "칸은 'ab ' 뒤: {el:?} / {:?}", g.text_left);
    // 칸 오른쪽 바로 뒤 누르기 = "cd" 앞(칸은 마우스를 받지 않는다 — 줄로)
    cx.simulate_click(point(el.right() + px(1.), el.center().y), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(editor.read_with(&cx, |s, _| s.cursor()), 6, "칸 뒤 = 범위 끝($x$ 뒤)");
    // 캐럿이 그 줄: 원문(같은 프레임), 범위 끝 x 는 칸 없을 때와 같다
    draw(&mut cx);
    editor.read_with(&cx, |s, _| assert!(s.effective_inline_boxes().is_empty(), "캐럿 줄은 원문"));
    let x = editor.read_with(&cx, |s, _| s.text_geometry().unwrap().caret_x);
    assert!((x - plain_x).abs() < px(1.), "드러나면 원래 자리: {x:?} / {plain_x:?}");
    // 다른 줄로 가면 다시 칸 — 그 줄 "cd" 는 칸 폭만큼 오른쪽(원문 폭 대신)
    editor.update(&mut cx, |s, cx| s.set_selected_range(next..next, cx));
    draw(&mut cx);
    let el = cx.debug_bounds("lumi-inline-box-7").expect("칸 다시");
    assert!(el.size.width == px(80.) && src_w < px(80.));
    // 칸 뒤 편집은 칸을 밀고, 칸에 닿는 편집은 칸을 버린다
    editor.update_in(&mut cx, |s, window, cx| {
        s.set_selected_range(0..0, cx);
        s.replace("Z", window, cx);
    });
    editor.read_with(&cx, |s, _| assert_eq!(s.inline_boxes()[0].range, 4..7));
    editor.update_in(&mut cx, |s, window, cx| {
        s.set_selected_range(5..6, cx);
        s.replace("", window, cx);
    });
    editor.read_with(&cx, |s, _| assert!(s.inline_boxes().is_empty(), "닿은 칸은 버림"));
    assert!(editor.read_with(&cx, |s, _| s.value().to_string()).starts_with("Zab "));
}
