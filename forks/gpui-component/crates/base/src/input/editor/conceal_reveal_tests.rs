// lumiStudio: 새 파일 (2026-11-06) — 감춘 표기 드러내기 그룹(conceal_reveal.rs) 머리 없는 창 시험
// lumiStudio: 수정함 (2026-11-06) — 액티브 라인 모드 시험
use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Pixels, Render, Size, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px, size,
};

use crate::input::{ConcealReveal, EditorState, InlineBox, InlineBoxRenderer};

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

fn caret(cx: &mut VisualTestContext, e: &Entity<EditorState>, at: usize) {
    e.update(cx, |s, cx| s.set_selected_range(at..at, cx));
    draw(cx);
}

fn hidden(cx: &mut VisualTestContext, e: &Entity<EditorState>, text: &str) -> Vec<String> {
    e.read_with(cx, |s, _| s.effective_concealed_ranges().iter().map(|r| text[r.clone()].to_string()).collect())
}

/// 줄 0 `**ab** cd *ef*`: `**`(0..2·4..6, 그룹 0..6) · `*`(10..11·13..14, 그룹 10..14).
const DOC: &str = "**ab** cd *ef*\n# 제목 **x**\n";

fn grouped() -> Vec<(std::ops::Range<usize>, std::ops::Range<usize>)> {
    let h = DOC.find('#').unwrap();
    let x = DOC.find("**x").unwrap();
    vec![(0..2, 0..6), (4..6, 0..6), (10..11, 10..14), (13..14, 10..14), (h..h + 2, h..DOC.len() - 1), (x..x + 2, x..x + 5), (x + 3..x + 5, x..x + 5)]
}

/// 그룹 모드: 캐럿이 닿은 그룹(양 끝 포함)만 드러나고 같은 줄의 다른 표기는 감춘 채. 줄 머리 `# `는 줄 전체가 그룹.
/// 기본(줄 모드)은 예전처럼 캐럿 줄 전체.
#[gpui::test]
fn groups_reveal_only_the_touched_construct(cx: &mut TestAppContext) {
    let (e, mut cx) = editor(cx, DOC);
    e.update_in(&mut cx, |s, window, cx| {
        s.focus(window, cx);
        s.set_concealed_ranges_grouped(grouped(), cx);
    });
    let cd = DOC.find("cd").unwrap();
    // 기본 = 줄 모드: 캐럿 줄(0)은 모두 보인다
    caret(&mut cx, &e, cd);
    assert_eq!(hidden(&mut cx, &e, DOC), vec!["# ", "**", "**"]);
    e.update(&mut cx, |s, cx| s.set_conceal_reveal(ConcealReveal::Groups, cx));
    // 그룹 밖 캐럿: 같은 줄이어도 감춘다
    caret(&mut cx, &e, cd);
    assert_eq!(hidden(&mut cx, &e, DOC), vec!["**", "**", "*", "*", "# ", "**", "**"]);
    // 닫는 `**` 바로 뒤(6) = 그 그룹 끝 → `**ab**` 만 드러난다
    caret(&mut cx, &e, 6);
    assert_eq!(hidden(&mut cx, &e, DOC), vec!["*", "*", "# ", "**", "**"]);
    // 제목 줄 안 아무 곳 = `# ` 드러남, 안쪽 `**x**` 는 닿지 않았으면 감춘 채
    let title = DOC.find("제목").unwrap();
    caret(&mut cx, &e, title);
    assert_eq!(hidden(&mut cx, &e, DOC), vec!["**", "**", "*", "*", "**", "**"]);
    // 두 그룹에 걸친 선택은 둘 다
    e.update(&mut cx, |s, cx| s.set_selected_range(1..12, cx));
    draw(&mut cx);
    assert_eq!(hidden(&mut cx, &e, DOC), vec!["# ", "**", "**"]);
    // 글은 그대로
    assert_eq!(e.read_with(&cx, |s, _| s.value().to_string()), DOC);
}

/// 읽기 전용(그룹 모드): 캐럿이 어디 있든 드러내지 않는다.
#[gpui::test]
fn read_only_reveals_nothing_in_groups_mode(cx: &mut TestAppContext) {
    let (e, mut cx) = editor(cx, DOC);
    e.update_in(&mut cx, |s, window, cx| {
        s.focus(window, cx);
        s.set_concealed_ranges_grouped(grouped(), cx);
        s.set_conceal_reveal(ConcealReveal::Groups, cx);
        s.set_readonly(true, cx);
    });
    caret(&mut cx, &e, 1);
    assert_eq!(hidden(&mut cx, &e, DOC).len(), 7, "읽기 전용은 모두 감춘 채");
    e.update(&mut cx, |s, cx| s.set_readonly(false, cx));
    caret(&mut cx, &e, 1);
    assert_eq!(hidden(&mut cx, &e, DOC).len(), 5);
}

fn empty_renderer() -> InlineBoxRenderer {
    Rc::new(|_: &InlineBox, _: Size<Pixels>, _: &mut Window, _: &mut App| Some(div().size_full().into_any_element() as AnyElement))
}

/// 덧그림 칸: 드러내기 범위가 있으면 그 범위(줄 머리 표지 = 줄 전체), 없으면 칸 자체 범위가 그룹.
#[gpui::test]
fn inline_box_reveal_group(cx: &mut TestAppContext) {
    let text = "- 항목 $x$ 끝\n다음\n";
    let (e, mut cx) = editor(cx, text);
    let line_end = text.find('\n').unwrap();
    let math = text.find('$').unwrap();
    e.update_in(&mut cx, |s, window, cx| {
        s.focus(window, cx);
        s.set_conceal_reveal(ConcealReveal::Groups, cx);
        s.set_inline_box_renderer(Some(empty_renderer()), cx);
        s.set_inline_boxes(vec![InlineBox::new(0..1, px(12.), 1).with_reveal(0..line_end), InlineBox::new(math..math + 3, px(30.), 2)], cx);
    });
    let ids = |cx: &mut VisualTestContext| e.read_with(cx, |s, _| s.effective_inline_boxes().iter().map(|b| b.id).collect::<Vec<_>>());
    caret(&mut cx, &e, text.find("다음").unwrap());
    assert_eq!(ids(&mut cx), vec![1, 2]);
    // 줄 끝: 목록 표지는 드러나고(줄 그룹) 수식 칸은 닿지 않아 그대로
    caret(&mut cx, &e, line_end);
    assert_eq!(ids(&mut cx), vec![2]);
    // 수식 바로 앞: 둘 다
    caret(&mut cx, &e, math);
    assert!(ids(&mut cx).is_empty());
    // 앞에 넣으면 그룹도 따라 밀린다
    e.update_in(&mut cx, |s, window, cx| {
        s.set_selected_range(0..0, cx);
        s.replace("ZZ", window, cx);
    });
    e.read_with(&cx, |s, _| assert_eq!(s.inline_boxes()[0].reveal, Some(2..line_end + 2)));
}

/// 맞닿은 덧그림 칸(인용 `> ` 바로 뒤 목록 표지)은 둘 다 그려지고 나란히 놓인다(4단계 — 예전에는 둘 다 버려졌다).
#[gpui::test]
fn adjacent_inline_boxes_both_draw(cx: &mut TestAppContext) {
    let text = "> - 항목
끝";
    let (e, mut cx) = editor(cx, text);
    e.update_in(&mut cx, |s, window, cx| {
        s.focus(window, cx);
        s.set_conceal_reveal(ConcealReveal::Groups, cx);
        s.set_inline_box_renderer(Some(empty_renderer()), cx);
        s.set_inline_boxes(vec![InlineBox::new(0..2, px(20.), 1), InlineBox::new(2..3, px(9.), 2), InlineBox::new(2..4, px(9.), 3)], cx);
        let end = text.len();
        s.set_selected_range(end..end, cx);
    });
    draw(&mut cx);
    let ids = e.read_with(&cx, |s, _| s.effective_inline_boxes().iter().map(|b| b.id).collect::<Vec<_>>());
    assert_eq!(ids, vec![1, 2], "겹치는 칸(3)은 버리고 맞닿은 둘은 둔다");
    let a = cx.debug_bounds("lumi-inline-box-1").expect("첫 칸");
    let b = cx.debug_bounds("lumi-inline-box-2").expect("둘째 칸");
    assert!((b.left() - a.right()).abs() < px(0.5), "나란히: {a:?} {b:?}");
}

/// 액티브 라인: 캐럿 줄의 표기는 모두 원문, 다른 줄은 감춘 채. 여러 줄 그룹(울타리)은 블록 안 캐럿이면 두 울타리 다.
/// 읽기 전용은 아무것도 드러내지 않는다.
#[gpui::test]
fn active_lines_reveal_the_caret_line_and_fenced_blocks(cx: &mut TestAppContext) {
    let text = "**ab** cd *ef*
```rs
let x;
```
끝 **y**
";
    let (e, mut cx) = editor(cx, text);
    let open = text.find("```rs").unwrap();
    let close = text.rfind("```").unwrap();
    let block = open..close + 3;
    let y = text.find("**y").unwrap();
    let items = vec![
        (0..2, 0..6),
        (4..6, 0..6),
        (10..11, 10..14),
        (13..14, 10..14),
        (open..open + 5, block.clone()),
        (close..close + 3, block.clone()),
        (y..y + 2, y..y + 5),
        (y + 3..y + 5, y..y + 5),
    ];
    e.update_in(&mut cx, |s, window, cx| {
        s.focus(window, cx);
        s.set_concealed_ranges_grouped(items, cx);
        s.set_conceal_reveal(ConcealReveal::ActiveLines, cx);
    });
    // 첫 줄 `cd` 위: 그 줄 표기는 모두 원문(닿지 않은 `*ef*` 도)
    caret(&mut cx, &e, text.find("cd").unwrap());
    assert_eq!(hidden(&mut cx, &e, text), vec!["```rs", "```", "**", "**"]);
    // 코드 안: 두 울타리 다 원문, 다른 줄은 감춘 채
    caret(&mut cx, &e, text.find("let").unwrap());
    assert_eq!(hidden(&mut cx, &e, text), vec!["**", "**", "*", "*", "**", "**"]);
    // 마지막 줄
    caret(&mut cx, &e, y - 1);
    assert_eq!(hidden(&mut cx, &e, text), vec!["**", "**", "*", "*", "```rs", "```"]);
    // 읽기 전용
    e.update(&mut cx, |s, cx| s.set_readonly(true, cx));
    caret(&mut cx, &e, 1);
    assert_eq!(hidden(&mut cx, &e, text).len(), 8, "읽기 전용은 모두 감춘 채");
}
