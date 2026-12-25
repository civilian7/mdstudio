// lumiStudio: 새 파일 (2026-11-19) — 줄별 이어지는 행 들여쓰기·줄 앞 탭·띠(continuation_rows.rs) 머리 없는 창 시험
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Pixels, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px, size,
};

use crate::input::{EditorState, InlineBox, RangeDecoration, RangeDecorationStyle};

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
    let window = cx.open_window(size(px(240.), px(200.)), |window, cx| {
        let state = cx.new(|cx| EditorState::new(window, cx).soft_wrap(true).default_value(text));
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

/// (첫 줄 행 수, 첫 줄 이어지는 행 들여쓰기 px, 줄 높이)
fn first_line(editor: &Entity<EditorState>, cx: &mut VisualTestContext) -> (usize, Pixels, Pixels) {
    cx.read(|cx| {
        let s = editor.read(cx);
        let layout = s.last_layout.as_ref().unwrap();
        (layout.lines[0].wrapped_lines.len(), layout.lines[0].wrap_indent, layout.line_height)
    })
}

const QUOTE: &str = "> quoted words wrap over several rows in a narrow window and keep going on\nend";

fn strip_deco(cx: &mut VisualTestContext, editor: &Entity<EditorState>, start: usize) {
    let c = editor.update(cx, |s, cx| s.create_range_decorations_collection(Vec::new(), cx));
    cx.update(|_, cx| {
        c.set(
            vec![RangeDecoration::new(start..start + 1)
                .with_style(RangeDecorationStyle::ContinuationStrip { dx: px(2.), width: px(3.) })],
            cx,
        )
    });
}

/// 기본(앱 들여쓰기 없음)은 예전 그대로 `>` 줄의 이어지는 행이 0 에서 시작하고, 띠는 들여쓰기에 들어가지 않아 그리지 않는다.
/// 줄 처음..`> ` 를 들여쓰기로 주면 이어지는 행이 `> ` 폭만큼 들여써지고 띠가 이어지는 행 전체(첫 행 아래)를 덮는다.
#[gpui::test]
fn hang_indents_indent_continuation_rows_and_strips_paint_there(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, QUOTE);
    strip_deco(&mut cx, &editor, 0);
    draw(&mut cx);
    let (rows, indent, line_h) = first_line(&editor, &mut cx);
    assert!(rows > 1, "좁은 창에서 접혀야 한다");
    assert_eq!(indent, px(0.), "기본은 공백만 들여쓰기");
    assert!(cx.read(|cx| editor.read(cx).continuation_strip_bounds()).is_empty(), "들여쓰기 없으면 띠 없음");

    editor.update(&mut cx, |s, cx| s.set_wrap_hang_indents(vec![0..2], cx));
    draw(&mut cx);
    let (rows, indent, _) = first_line(&editor, &mut cx);
    assert!(rows > 1);
    assert!(indent > px(0.), "`> ` 폭만큼 들여쓰기: {indent:?}");
    let (strips, text_left, top) = cx.read(|cx| {
        let s = editor.read(cx);
        let g = s.text_geometry().unwrap();
        let top = s.last_bounds.unwrap().origin.y + s.last_layout.as_ref().unwrap().line_top(0);
        (s.continuation_strip_bounds(), g.text_left, top)
    });
    assert_eq!(strips.len(), 1, "{strips:?}");
    let strip = strips[0];
    assert!((strip.origin.x - text_left - px(2.)).abs() < px(0.01), "x = 첫 행 표지 x + dx: {strip:?} {text_left:?}");
    assert_eq!(strip.size.width, px(3.));
    assert!((strip.origin.y - (top + line_h)).abs() < px(0.01), "첫 행 아래부터: {strip:?}");
    assert!((strip.size.height - line_h * (rows - 1) as f32).abs() < px(0.01), "이어지는 행 전체: {strip:?}");

    // 되돌리면 예전 그대로
    editor.update(&mut cx, |s, cx| s.set_wrap_hang_indents(Vec::new(), cx));
    draw(&mut cx);
    assert_eq!(first_line(&editor, &mut cx).1, px(0.));
    assert!(cx.read(|cx| editor.read(cx).continuation_strip_bounds()).is_empty());
}

/// 덧그림 칸이 든 줄(gpui 줄 나눔기 길)도 같은 규칙: `> ` 를 칸으로 바꾼 줄은 칸 폭만큼 들여쓴다. 칸이 넓으면(공백 두 칸보다)
/// 그 폭을 비운다 — 이어지는 행이 폭을 넘지 않는다.
#[gpui::test]
fn lines_with_inline_boxes_use_the_same_indent_rule(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, QUOTE);
    editor.update(&mut cx, |s, cx| {
        s.set_wrap_hang_indents(vec![0..2], cx);
        s.set_inline_boxes(vec![InlineBox::new(0..2, px(30.), 1)], cx);
        s.set_selected_range(QUOTE.len()..QUOTE.len(), cx);
    });
    strip_deco(&mut cx, &editor, 0);
    draw(&mut cx);
    let (rows, indent, _) = first_line(&editor, &mut cx);
    assert!(rows > 1);
    assert!((indent - px(30.)).abs() < px(0.01), "칸 폭만큼: {indent:?}");
    let (widths, wrap_width) = cx.read(|cx| {
        let s = editor.read(cx);
        let layout = s.last_layout.as_ref().unwrap();
        let line = &layout.lines[0];
        (line.wrapped_lines.iter().map(|l| l.width).collect::<Vec<_>>(), layout.wrap_width.unwrap())
    });
    for w in &widths[1..] {
        assert!(indent + *w <= wrap_width + px(1.), "이어지는 행이 폭을 넘음: {widths:?} {wrap_width:?}");
    }
    let strips = cx.read(|cx| editor.read(cx).continuation_strip_bounds());
    assert_eq!(strips.len(), 1, "{strips:?}");
}

/// 이어지는 행 들여쓰기 px(첫 줄)와 그 줄 바이트 `ix` 의 첫 행 x(글 0칸 기준).
fn indent_and_x(editor: &Entity<EditorState>, ix: usize, cx: &mut VisualTestContext) -> (Pixels, Pixels) {
    cx.read(|cx| {
        let s = editor.read(cx);
        let line = &s.last_layout.as_ref().unwrap().lines[0];
        (line.wrap_indent, line.wrapped_lines[0].x_for_index(ix))
    })
}

const ITEM: &str = "- [ ] task words wrap over several rows in a narrow window and keep going on\nend";

fn replace(editor: &Entity<EditorState>, range: std::ops::Range<usize>, text: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| editor.update(cx, |s, cx| s.replace_text_in_range_silent(Some(range), text, window, cx)));
}

/// 목록 표지·할 일 상자처럼 글자 모음으로 못 가르는 앞부분도 앱이 준 길이대로: 이어지는 행이 글 첫 글자 x 에서 시작한다
/// (상자를 덧그림 칸으로 바꾼 줄도). 범위는 편집을 따라간다 — 위에 줄을 넣으면 옮겨지고, 앞부분을 고치면 버린다(앱이 다시 정한다).
#[gpui::test]
fn hang_indents_follow_list_markers_and_edits(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, ITEM);
    draw(&mut cx);
    assert_eq!(first_line(&editor, &mut cx).1, px(0.), "기본은 표지 아래(0)");
    editor.update(&mut cx, |s, cx| s.set_wrap_hang_indents(vec![0..6], cx));
    draw(&mut cx);
    let (rows, _, _) = first_line(&editor, &mut cx);
    assert!(rows > 1);
    let (indent, text_x) = indent_and_x(&editor, 6, &mut cx);
    assert!(indent > px(0.) && (indent - text_x).abs() < px(0.01), "글 첫 글자 x: {indent:?} {text_x:?}");

    // 상자를 칸(폭 20)으로 바꾼 줄: 칸 + 빈칸 폭
    editor.update(&mut cx, |s, cx| {
        s.set_inline_boxes(vec![InlineBox::new(0..5, px(20.), 1)], cx);
        s.set_selected_range(ITEM.len()..ITEM.len(), cx);
    });
    draw(&mut cx);
    let (indent, text_x) = indent_and_x(&editor, 6, &mut cx);
    assert!((indent - text_x).abs() < px(0.01) && indent > px(20.), "칸 뒤 글 x: {indent:?} {text_x:?}");
    editor.update(&mut cx, |s, cx| s.set_inline_boxes(Vec::new(), cx));

    // 맨 앞에 줄을 넣으면 범위가 따라 옮겨져 둘째 줄(같은 항목)에 그대로 걸린다
    replace(&editor, 0..0, "top\n", &mut cx);
    draw(&mut cx);
    let item_indent = cx.read(|cx| {
        let s = editor.read(cx);
        let layout = s.last_layout.as_ref().unwrap();
        layout.lines[1].wrap_indent
    });
    assert!(item_indent > px(0.), "옮겨진 범위가 그대로: {item_indent:?}");
    // 앞부분 안을 고치면 그 범위는 버린다(표지 아래로)
    replace(&editor, 4..5, "*", &mut cx);
    draw(&mut cx);
    let item_indent = cx.read(|cx| editor.read(cx).last_layout.as_ref().unwrap().lines[1].wrap_indent);
    assert_eq!(item_indent, px(0.));
}

/// 목록 안 인용 `- > 글`: 들여쓰기가 `- > ` 전체면 `>` 자리 띠가 이어지는 행에도 그려진다(예전엔 들여쓰기가 모자라 건너뜀).
#[gpui::test]
fn strip_after_list_marker_paints_with_full_hang(cx: &mut TestAppContext) {
    const NESTED: &str = "- > quoted words wrap over several rows in a narrow window and keep going on\nend";
    let (editor, mut cx) = editor(cx, NESTED);
    strip_deco(&mut cx, &editor, 2);
    editor.update(&mut cx, |s, cx| s.set_wrap_hang_indents(vec![0..2], cx));
    draw(&mut cx);
    assert!(cx.read(|cx| editor.read(cx).continuation_strip_bounds()).is_empty(), "`- ` 만이면 띠 자리가 없다");
    editor.update(&mut cx, |s, cx| s.set_wrap_hang_indents(vec![0..4], cx));
    draw(&mut cx);
    let (strips, x2) = cx.read(|cx| {
        let s = editor.read(cx);
        let g = s.text_geometry().unwrap();
        let x = s.last_layout.as_ref().unwrap().lines[0].wrapped_lines[0].x_for_index(2);
        (s.continuation_strip_bounds(), g.text_left + x)
    });
    assert_eq!(strips.len(), 1, "{strips:?}");
    assert!((strips[0].origin.x - x2 - px(2.)).abs() < px(0.01), "`>` x + dx: {strips:?} {x2:?}");
}

/// 줄 앞 탭: 앱 들여쓰기 없이도 이어지는 행이 탭 뒤 글 x 에서 시작한다(공백 들여쓰기와 같은 규칙).
#[gpui::test]
fn leading_tab_indents_continuation_rows(cx: &mut TestAppContext) {
    const TABBED: &str = "\ttabbed words wrap over several rows in a narrow window and keep going on\nend";
    let (editor, mut cx) = editor(cx, TABBED);
    draw(&mut cx);
    let (rows, _, _) = first_line(&editor, &mut cx);
    assert!(rows > 1);
    let (indent, text_x) = indent_and_x(&editor, 1, &mut cx);
    assert!(indent > px(0.) && (indent - text_x).abs() < px(0.01), "탭 뒤 글 x: {indent:?} {text_x:?}");
    let (widths, wrap_width) = cx.read(|cx| {
        let s = editor.read(cx);
        let layout = s.last_layout.as_ref().unwrap();
        (layout.lines[0].wrapped_lines.iter().map(|l| l.width).collect::<Vec<_>>(), layout.wrap_width.unwrap())
    });
    for w in &widths[1..] {
        assert!(indent + *w <= wrap_width + px(1.), "이어지는 행이 폭을 넘음: {widths:?} {wrap_width:?}");
    }
}
