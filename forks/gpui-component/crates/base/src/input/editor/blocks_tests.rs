// lumiStudio: 새 파일 (2026-11-04) — 편집기 블록 머리 없는 창 시험(blocks.rs)
// lumiStudio: 수정함 (2026-11-06) — 드러내기 줄(`reveal_lines`) 시험
// lumiStudio: 수정함 (2026-11-12) — 붙박은 덮개(`pinned`) 시험
// lumiStudio: 수정함 (2026-11-19) — 블록 전체 높이(`with_total_height`)·늘 덮은 줄 끊지 않기 시험
use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AppContext as _, Context, Entity, IntoElement, Modifiers, Pixels, Render, TestAppContext, VisualTestContext, Window,
    div, px, size,
};

use super::*;
use crate::input::{CodeLens, CodeLensItem, EditorState};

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

/// 그리기마다 받은 자리를 적는 처리기(덧그림은 `lumi-test-block-<id>` 요소).
fn renderer(log: Rc<RefCell<Vec<(u64, BlockContext)>>>) -> BlockRenderer {
    Rc::new(move |b: &EditorBlock, ctx: &BlockContext, _: &mut Window, _: &mut App| {
        log.borrow_mut().push((b.id, *ctx));
        let id = b.id;
        Some(div().size_full().debug_selector(move || format!("lumi-test-block-{id}")).into_any_element())
    })
}

const DOC: &str = "zero\none\ntwo\nthree\nfour\nfive\n";

#[gpui::test]
fn block_rows_push_lines_down_and_carets_skip_them(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, DOC);
    let log = Rc::default();
    editor.update(&mut cx, |s, cx| {
        s.set_block_renderer(Some(renderer(log)), cx);
        // 0 줄 아래 빈 칸 2줄(제목처럼), 2~3 줄 덮고 아래 1줄(표처럼)
        s.set_blocks(vec![EditorBlock::new(0..1, 2, false, 1), EditorBlock::new(2..4, 1, true, 2)], cx);
    });
    draw(&mut cx);
    let h = lh(&editor, &mut cx);
    let tops = editor.read_with(&cx, |s, _| s.visible_line_tops());
    assert_eq!(&tops[..5], &[(0, px(0.)), (1, h * 3.), (2, h * 4.), (3, h * 5.), (4, h * 7.)]);
    editor.read_with(&cx, |s, _| {
        // 표시 행 API 는 블록을 모른다, 시각 행만 다르다.
        assert_eq!(s.display_map.buffer_line_to_display_row(4), 4);
        assert_eq!(s.display_map.visual_row_for_buffer_line(4), 7);
        assert_eq!(s.display_map.resolve_visual_row(1), Err(1));
        assert_eq!(s.display_map.resolve_visual_row(6), Err(4));
        assert_eq!(s.display_map.code_lens_row_count(), 3);
    });
    // 위·아래 이동은 빈 칸을 건너뛴다(행 번호로).
    editor.update_in(&mut cx, |s, window, cx| {
        s.focus(window, cx);
        s.set_selected_range(0..0, cx);
    });
    cx.simulate_keystrokes("down");
    assert_eq!(editor.read_with(&cx, |s, _| s.cursor()), 5, "1 줄 처음");
    // 블록을 끄면 예전 자리
    editor.update(&mut cx, |s, cx| s.set_block_renderer(None, cx));
    draw(&mut cx);
    let tops = editor.read_with(&cx, |s, _| s.visible_line_tops());
    assert_eq!(&tops[..3], &[(0, px(0.)), (1, h), (2, h * 2.)]);
}

#[gpui::test]
fn cover_hides_until_a_selection_touches_the_lines(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, DOC);
    let log: Rc<RefCell<Vec<(u64, BlockContext)>>> = Rc::default();
    editor.update_in(&mut cx, |s, window, cx| {
        s.set_block_renderer(Some(renderer(log.clone())), cx);
        s.set_blocks(vec![EditorBlock::new(2..4, 1, true, 7)], cx);
        s.focus(window, cx);
        s.set_selected_range(0..0, cx);
    });
    draw(&mut cx);
    let h = lh(&editor, &mut cx);
    // 캐럿이 밖: 덮는 줄 + 빈 칸 전체를 덮는다
    assert_eq!(editor.read_with(&cx, |s, _| s.visible_blocks()), vec![(7, h * 2., false)]);
    let last = log.borrow().last().unwrap().1;
    assert_eq!((last.cover_height, last.size.height), (h * 2., h * 3.));
    let el = cx.debug_bounds("lumi-test-block-7").expect("덧그림");
    assert_eq!(el.size.height, h * 3.);

    // 캐럿이 덮는 줄에 들어가면 같은 프레임에 드러난다(그리기는 빈 칸에만)
    let three = DOC.find("three").unwrap() + 2;
    editor.update(&mut cx, |s, cx| s.set_selected_range(three..three, cx));
    draw(&mut cx);
    assert_eq!(editor.read_with(&cx, |s, _| s.visible_blocks()), vec![(7, h * 4., true)]);
    assert_eq!(log.borrow().last().unwrap().1.size.height, h);

    // 여러 줄 선택이 닿아도 드러난다, 닿지 않으면 다시 덮는다
    editor.update(&mut cx, |s, cx| s.set_selected_range(0..6, cx));
    draw(&mut cx);
    assert_eq!(editor.read_with(&cx, |s, _| s.visible_blocks()), vec![(7, h * 2., false)]);
    editor.update(&mut cx, |s, cx| s.set_selected_range(0..DOC.find("two").unwrap() + 1, cx));
    draw(&mut cx);
    assert_eq!(editor.read_with(&cx, |s, _| s.visible_blocks()), vec![(7, h * 4., true)]);
}

#[gpui::test]
fn clicking_a_cover_puts_the_caret_on_that_line(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, DOC);
    editor.update_in(&mut cx, |s, window, cx| {
        s.set_block_renderer(Some(renderer(Rc::default())), cx);
        s.set_blocks(vec![EditorBlock::new(2..4, 1, true, 3)], cx);
        s.focus(window, cx);
        s.set_selected_range(0..0, cx);
    });
    draw(&mut cx);
    let h = lh(&editor, &mut cx);
    let b = cx.debug_bounds("lumi-test-block-3").expect("덧그림");
    // 둘째 덮는 줄(3 줄) 누르기 → 3 줄 처음, 드러남
    cx.simulate_click(gpui::point(b.left() + px(20.), b.top() + h * 1.5), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(editor.read_with(&cx, |s, _| s.cursor()), DOC.find("three").unwrap());
    draw(&mut cx);
    assert!(editor.read_with(&cx, |s, _| s.visible_blocks())[0].2, "드러남");
}

#[gpui::test]
fn blocks_follow_edits_and_undo_and_share_rows_with_lenses(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, DOC);
    editor.update_in(&mut cx, |s, window, cx| {
        s.set_block_renderer(Some(renderer(Rc::default())), cx);
        s.set_blocks(vec![EditorBlock::new(1..2, 1, false, 1), EditorBlock::new(5..6, 2, false, 2)], cx);
        // 2 줄 위 렌즈 = 1 줄 블록 빈 칸과 같은 닻
        s.set_code_lenses(vec![CodeLens::new(2, vec![CodeLensItem::new("a", "a")])], cx);
        s.focus(window, cx);
        s.set_selected_range(0..0, cx);
    });
    draw(&mut cx);
    let h = lh(&editor, &mut cx);
    let tops = editor.read_with(&cx, |s, _| s.visible_line_tops());
    assert_eq!(&tops[..3], &[(0, px(0.)), (1, h), (2, h * 4.)], "빈 칸 1 + 렌즈 1");
    // 렌즈 줄은 닻 줄 바로 위
    assert_eq!(editor.read_with(&cx, |s, _| s.visible_code_lens_rows()), vec![(2, h * 3.)]);
    // 문서 끝 블록(닻이 마지막 행 뒤): 내용 높이에 들어간다
    assert_eq!(editor.read_with(&cx, |s, _| s.display_map.code_lens_row_count()), 4);

    // 앞에 줄 넣기 → 블록이 따라 내려간다, 실행 취소로 돌아온다
    cx.simulate_keystrokes("x enter");
    assert_eq!(editor.read_with(&cx, |s, _| s.blocks().iter().map(|b| b.lines.clone()).collect::<Vec<_>>()), vec![2..3, 6..7]);
    cx.simulate_keystrokes("ctrl-z ctrl-z");
    let lines = editor.read_with(&cx, |s, _| s.blocks().iter().map(|b| b.lines.clone()).collect::<Vec<_>>());
    assert!(lines == vec![1..2, 5..6], "실행 취소 뒤: {lines:?}");
    assert_eq!(editor.read_with(&cx, |s, _| s.value().to_string()), DOC);
}

#[gpui::test]
fn folded_block_lines_hide_the_block(cx: &mut TestAppContext) {
    // 접기 후보가 없는 편집기에서도 숨은 줄 판정은 표시 지도로 한다 — 여기서는 블록 줄 범위가 문서 밖이면 숨는다.
    let (editor, mut cx) = editor(cx, "a\nb\n");
    editor.update(&mut cx, |s, cx| {
        s.set_block_renderer(Some(renderer(Rc::default())), cx);
        s.set_blocks(vec![EditorBlock::new(1..9, 3, true, 1)], cx);
    });
    draw(&mut cx);
    assert_eq!(editor.read_with(&cx, |s, _| s.display_map.code_lens_row_count()), 0);
    assert!(editor.read_with(&cx, |s, _| s.visible_blocks()).is_empty());
}

/// 드러내기 줄: 덮는 줄(1)보다 넓은 줄(1~3)에 캐럿이 오면 덮개가 드러나고, 밖이면 덮는다. 편집을 따라 밀린다.
#[gpui::test]
fn reveal_lines_open_the_cover_from_a_wider_range(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, DOC);
    let log = Rc::default();
    editor.update(&mut cx, |s, cx| {
        s.set_block_renderer(Some(renderer(log)), cx);
        s.set_blocks(vec![EditorBlock::new(1..2, 0, true, 7).with_reveal_lines(1..4)], cx);
    });
    let revealed = |cx: &mut VisualTestContext| editor.read_with(cx, |s, _| s.visible_blocks().iter().find(|(id, _, _)| *id == 7).map(|b| b.2));
    let at = |line: usize| DOC.split('\n').take(line).map(|l| l.len() + 1).sum::<usize>();
    for (line, want) in [(0, Some(false)), (1, None), (2, None), (3, None), (4, Some(false))] {
        editor.update(&mut cx, |s, cx| s.set_selected_range(at(line)..at(line), cx));
        draw(&mut cx);
        // 드러나면 빈 칸이 없어 그리지 않는다(덮개만 있는 블록)
        assert_eq!(revealed(&mut cx), want, "줄 {line}");
    }
    // 앞에 줄 하나 넣으면 둘 다 밀린다
    editor.update_in(&mut cx, |s, window, cx| {
        s.set_selected_range(0..0, cx);
        s.replace("앞\n", window, cx);
    });
    let b = editor.read_with(&cx, |s, _| s.blocks()[0].clone());
    assert_eq!((b.lines, b.reveal_lines), (2..3, Some(2..5)));
}

/// 붙박은 덮개(`pinned`): 캐럿·선택이 덮는 줄에 닿아도 덮은 채(덮는 줄 + 빈 칸 전체), 붙박이를 끄면 같은 규칙대로 드러난다. 편집을 따라가도 값은 그대로.
#[gpui::test]
fn pinned_cover_stays_shut_when_the_selection_touches_it(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, DOC);
    let log: Rc<RefCell<Vec<(u64, BlockContext)>>> = Rc::default();
    let three = DOC.find("three").unwrap() + 2;
    editor.update_in(&mut cx, |s, window, cx| {
        s.set_block_renderer(Some(renderer(log.clone())), cx);
        s.set_blocks(vec![EditorBlock::new(2..4, 1, true, 7).with_pinned(true)], cx);
        s.focus(window, cx);
        s.set_selected_range(three..three, cx);
    });
    draw(&mut cx);
    let h = lh(&editor, &mut cx);
    assert_eq!(editor.read_with(&cx, |s, _| s.visible_blocks()), vec![(7, h * 2., false)]);
    assert_eq!(log.borrow().last().unwrap().1.size.height, h * 3.);
    // 여러 줄 선택이 걸쳐도 덮은 채
    editor.update(&mut cx, |s, cx| s.set_selected_range(0..DOC.len(), cx));
    draw(&mut cx);
    assert_eq!(editor.read_with(&cx, |s, _| s.visible_blocks()), vec![(7, h * 2., false)]);
    // 붙박이를 끄면 닿은 선택에 드러난다
    editor.update(&mut cx, |s, cx| {
        let b: Vec<EditorBlock> = s.blocks().iter().cloned().map(|b| b.with_pinned(false)).collect();
        s.set_blocks(b, cx);
        s.set_selected_range(three..three, cx);
    });
    draw(&mut cx);
    assert_eq!(editor.read_with(&cx, |s, _| s.visible_blocks()), vec![(7, h * 4., true)]);
    // 편집을 따라 밀려도 붙박이 값은 그대로
    editor.update(&mut cx, |s, cx| {
        let b: Vec<EditorBlock> = s.blocks().iter().cloned().map(|b| b.with_pinned(true)).collect();
        s.set_blocks(b, cx);
    });
    editor.update_in(&mut cx, |s, window, cx| {
        s.set_selected_range(0..0, cx);
        s.replace("앞\n", window, cx);
    });
    let b = editor.read_with(&cx, |s, _| s.blocks()[0].clone());
    assert_eq!((b.lines, b.pinned), (3..5, true));
}

/// (2026-11-19) 블록 전체 높이(`with_total_height`): 덮는 원문 줄이 소프트 줄 바꿈으로 여러 행이 되어도 블록(덮는 줄 + 빈 칸)은
/// 정한 높이 그대로다 — 예전엔 앱이 "원문 한 줄 = 한 행"으로 빈 칸을 셈해 접힌 행 수만큼 빈 띠가 생겼다(docs/99 2·3번).
/// 덮는 줄이 정한 높이보다 높으면 빈 칸 없이 덮는 줄 높이다.
#[gpui::test]
fn total_height_absorbs_wrapped_cover_rows(cx: &mut TestAppContext) {
    const LONG: &str = "zero\n| a | very long table cell that wraps over several rows in a narrow editor window |\nafter\n";
    cx.update(crate::init);
    let mut slot = None;
    let window = cx.open_window(size(px(240.), px(400.)), |window, cx| {
        let state = cx.new(|cx| EditorState::new(window, cx).soft_wrap(true).default_value(LONG));
        slot = Some(state.clone());
        Harness(state)
    });
    let editor = slot.unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let log: Rc<RefCell<Vec<(u64, BlockContext)>>> = Rc::default();
    let set_pinned = |total: f32, pinned: bool, editor: &Entity<EditorState>, cx: &mut VisualTestContext| {
        let log = log.clone();
        editor.update(cx, |s, cx| {
            s.set_block_renderer(Some(renderer(log)), cx);
            s.set_blocks(vec![EditorBlock::new(1..2, 0, true, 9).with_total_height(total).with_pinned(pinned)], cx);
        });
        draw(cx);
        draw(cx);
    };
    let set = |total: f32, editor: &Entity<EditorState>, cx: &mut VisualTestContext| set_pinned(total, false, editor, cx);
    set(10., &editor, &mut cx);
    let h = lh(&editor, &mut cx);
    let rows = editor.read_with(&cx, |s, _| s.display_map.visible_wrap_row_count_for_buffer_line(1));
    assert!(rows > 1, "좁은 창에서 접혀야 한다: {rows}");
    let tops = editor.read_with(&cx, |s, _| s.visible_line_tops());
    let top = |l: usize| tops.iter().find(|(x, _)| *x == l).unwrap().1;
    assert!((top(2) - top(1) - h * 10.).abs() < px(0.01), "블록 높이 = 정한 10줄: {tops:?} rows={rows}");
    assert!((log.borrow().last().unwrap().1.size.height - h * 10.).abs() < px(0.01));
    // 정한 높이가 덮는 줄보다 낮으면 빈 칸 없이 덮는 줄 높이
    set(1., &editor, &mut cx);
    let tops = editor.read_with(&cx, |s, _| s.visible_line_tops());
    let top = |l: usize| tops.iter().find(|(x, _)| *x == l).unwrap().1;
    assert!((top(2) - top(1) - h * rows as f32).abs() < px(0.01), "{tops:?} rows={rows}");
    // 늘 덮은 블록(붙박이 + 전체 높이)의 줄은 끊지 않는다 — 원문이 보이지 않으니 블록이 정한 높이 그대로(그림보다 원문 접힌 행이 높던 빈 띠)
    set_pinned(2., true, &editor, &mut cx);
    assert_eq!(editor.read_with(&cx, |s, _| s.display_map.visible_wrap_row_count_for_buffer_line(1)), 1);
    let tops = editor.read_with(&cx, |s, _| s.visible_line_tops());
    let top = |l: usize| tops.iter().find(|(x, _)| *x == l).unwrap().1;
    assert!((top(2) - top(1) - h * 2.).abs() < px(0.01), "{tops:?}");
    // 붙박이를 풀면(코드 편집) 다시 끊는다
    set_pinned(2., false, &editor, &mut cx);
    assert_eq!(editor.read_with(&cx, |s, _| s.display_map.visible_wrap_row_count_for_buffer_line(1)), rows);
}
