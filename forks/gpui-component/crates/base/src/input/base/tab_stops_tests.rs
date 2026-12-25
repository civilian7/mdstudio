// lumiStudio: 새 파일 (2026-11-19) — 탭 칸 시험(탭 하나 = 다음 탭 위치까지 폭, editor/display_map/tab_stops.rs)
use super::*;
use crate::input::{InlineBox, TabSize};
use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext};

type Input = Entity<InputBaseState<EditorMode>>;

fn editor(cx: &mut TestAppContext, text: &str, wrap: bool, tab: usize) -> (Input, VisualTestContext) {
    cx.update(crate::init);
    let view = InputView::<EditorMode>::build_editor(cx, move |s| {
        s.line_number(true).soft_wrap(wrap).tab_size(TabSize { tab_size: tab, hard_tabs: true })
    });
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input.clone();
    let text = text.to_string();
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value(text, window, cx);
            state.focus(window, cx);
        });
    });
    cx.run_until_parked();
    (input, cx)
}

fn bounds_of(cx: &mut VisualTestContext, input: &Input, offset: usize) -> Bounds<Pixels> {
    input.read_with(cx, |s, _| s.range_to_bounds(&(offset..offset)).expect("보이는 자리"))
}

/// 글 바이트 `offset` 의 x — 글 영역 왼쪽(0칸) 기준.
fn x_of(cx: &mut VisualTestContext, input: &Input, offset: usize) -> f32 {
    let left = input.read_with(cx, |s, _| s.text_geometry().expect("그린 뒤").text_left);
    f32::from(bounds_of(cx, input, offset).left() - left)
}

/// 공백 한 칸 폭(그린 글자에서 잰다).
fn space(cx: &mut VisualTestContext, input: &Input) -> f32 {
    f32::from(input.read_with(cx, |s, _| s.text_geometry().expect("그린 뒤").cell_width))
}

fn caret_to(cx: &mut VisualTestContext, input: &Input, offset: usize) {
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_selected_range(offset..offset, cx)));
    cx.run_until_parked();
}

fn cursor(cx: &mut VisualTestContext, input: &Input) -> usize {
    input.read_with(cx, |s, _| s.cursor())
}

/// 줄마다 시작 바이트.
fn starts(text: &str) -> Vec<usize> {
    std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.6
}

#[gpui::test]
fn tabs_reach_the_next_tab_stop(cx: &mut TestAppContext) {
    let text = "X\n\tX\n    X\n\t\tX\na\tX\n가\tX\nabcd\tX\n  \tX\nend";
    let (input, mut cx) = editor(cx, text, false, 4);
    caret_to(&mut cx, &input, text.len());
    let s = starts(text);
    let sp = space(&mut cx, &input);
    assert!(sp > 0.);
    let tab = sp * 4.;
    let x = |cx: &mut VisualTestContext, line: usize, col: usize| x_of(cx, &input, s[line] + col);
    assert!(near(x(&mut cx, 0, 0), 0.));
    assert!(near(x(&mut cx, 2, 4), tab), "공백 넷: {}", x(&mut cx, 2, 4));
    assert!(near(x(&mut cx, 1, 1), tab), "`\\tX`: {} / {tab}", x(&mut cx, 1, 1));
    assert!(near(x(&mut cx, 3, 2), tab * 2.), "`\\t\\tX`: {}", x(&mut cx, 3, 2));
    assert!(near(x(&mut cx, 3, 1), tab), "탭 둘 사이");
    assert!(near(x(&mut cx, 4, 2), tab), "`a\\tX`: {}", x(&mut cx, 4, 2));
    assert!(near(x(&mut cx, 4, 1), sp), "탭 앞은 그대로");
    // 한글 뒤 탭: 글자 폭과 무관하게 다음 위치
    let wide = x(&mut cx, 5, 3);
    assert!(wide > 0. && wide < tab, "한글 폭 {wide}");
    assert!(near(x(&mut cx, 5, 4), tab), "`가\\tX`: {}", x(&mut cx, 5, 4));
    // 위치를 꽉 채운 뒤 탭은 한 탭 전체
    assert!(near(x(&mut cx, 6, 5), tab * 2.), "`abcd\\tX`: {}", x(&mut cx, 6, 5));
    assert!(near(x(&mut cx, 7, 3), tab), "`  \\tX`: {}", x(&mut cx, 7, 3));
    // 탭 간격을 바꾸면 다시 배치
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_tab_size(TabSize { tab_size: 8, hard_tabs: true }, cx)));
    cx.run_until_parked();
    assert!(near(x(&mut cx, 1, 1), sp * 8.), "8칸: {}", x(&mut cx, 1, 1));
    assert!(near(x(&mut cx, 4, 2), sp * 8.));
}

#[gpui::test]
fn caret_moves_over_a_tab_as_one_cell_and_clicks_land_by_its_middle(cx: &mut TestAppContext) {
    let text = "first\na\tXY\nlast";
    let (input, mut cx) = editor(cx, text, false, 4);
    let s = starts(text);
    let sp = space(&mut cx, &input);
    // 캐럿 오른쪽: a 뒤 → 탭 뒤(한 번에 탭 위치로)
    caret_to(&mut cx, &input, s[1] + 1);
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    assert_eq!(cursor(&mut cx, &input), s[1] + 2);
    let caret_x = f32::from(input.read_with(&cx, |s, _| s.text_geometry().unwrap().caret_x - s.text_geometry().unwrap().text_left));
    assert!(near(caret_x, sp * 4.), "캐럿 x {caret_x}");
    cx.simulate_keystrokes("left");
    cx.run_until_parked();
    assert_eq!(cursor(&mut cx, &input), s[1] + 1);
    // 누르기: 탭 칸(1칸..4칸) 가운데 앞은 탭 앞, 뒤는 탭 뒤
    let click = |cx: &mut VisualTestContext, cells: f32| {
        let b = bounds_of(cx, &input, s[1]);
        let at = point(b.left() + px(sp * cells), b.center().y);
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
    };
    click(&mut cx, 1.8);
    assert_eq!(cursor(&mut cx, &input), s[1] + 1, "탭 앞쪽 절반");
    click(&mut cx, 3.4);
    assert_eq!(cursor(&mut cx, &input), s[1] + 2, "탭 뒤쪽 절반");
    click(&mut cx, 4.6);
    assert_eq!(cursor(&mut cx, &input), s[1] + 3, "X 와 Y 사이");
    // 선택 끝도 같은 x(선택 그리기·찾기 강조가 쓰는 자리)
    cx.update(|_, cx| input.update(cx, |st, cx| st.set_selected_range(s[1]..s[1] + 2, cx)));
    cx.run_until_parked();
    let g = input.read_with(&cx, |st, _| st.text_geometry().unwrap());
    let (a, b) = g.selection_x.expect("선택");
    assert!(near(f32::from(b - a), sp * 4.), "선택 폭 {:?}", b - a);
}

#[gpui::test]
fn tabs_mix_with_concealed_ranges_and_inline_boxes(cx: &mut TestAppContext) {
    // 줄 0 `**a**\tX`(감춘 `**` 둘), 줄 1 `[b]\tY`(덧그림 칸 2.5칸 폭), 줄 2 캐럿
    let text = "**a**\tX\n[b]\tY\nend";
    let (input, mut cx) = editor(cx, text, false, 4);
    let s = starts(text);
    caret_to(&mut cx, &input, text.len());
    let sp = space(&mut cx, &input);
    cx.update(|_, cx| {
        input.update(cx, |st, cx| {
            st.set_concealed_ranges(vec![0..2, 3..5], cx);
            st.set_inline_boxes(vec![InlineBox::new(s[1]..s[1] + 3, px(sp * 2.5), 1)], cx);
        })
    });
    cx.run_until_parked();
    // a 는 0칸, 탭은 a 뒤(1칸)에서 4칸까지
    assert!(near(x_of(&mut cx, &input, 2), 0.), "감춘 뒤 a: {}", x_of(&mut cx, &input, 2));
    assert!(near(x_of(&mut cx, &input, 6), sp * 4.), "`**a**\\tX` 의 X: {}", x_of(&mut cx, &input, 6));
    // 칸(2.5칸) 뒤 탭은 4칸까지
    assert!(near(x_of(&mut cx, &input, s[1] + 4), sp * 4.), "칸 뒤 Y: {}", x_of(&mut cx, &input, s[1] + 4));
    // 감추기를 풀면 탭은 `**a**`(5칸) 뒤 8칸까지
    cx.update(|_, cx| input.update(cx, |st, cx| st.set_concealed_ranges(Vec::new(), cx)));
    cx.run_until_parked();
    assert!(near(x_of(&mut cx, &input, 6), sp * 8.), "드러난 줄의 X: {}", x_of(&mut cx, &input, 6));
}

#[gpui::test]
fn whitespace_marks_follow_the_tab_cells(cx: &mut TestAppContext) {
    // 공백 표시: 탭 화살표는 탭 칸 시작, 그 뒤 공백 점은 탭 위치 뒤 칸 가운데
    let text = "a\t X\nend";
    let (input, mut cx) = editor(cx, text, false, 4);
    caret_to(&mut cx, &input, text.len());
    cx.update(|window, cx| input.update(cx, |s, cx| s.set_show_whitespaces(true, window, cx)));
    cx.run_until_parked();
    let sp = space(&mut cx, &input);
    let marks = input.read_with(&cx, |s, _| s.last_layout.as_ref().expect("그린 뒤").lines[0].whitespace_chars.clone());
    assert_eq!(marks.len(), 2, "{marks:?}");
    let (row, tab_x, is_tab) = marks[0];
    assert!(row == 0 && is_tab && near(f32::from(tab_x), sp), "탭 화살표 {marks:?}");
    let (_, dot_x, is_tab) = marks[1];
    // 공백 칸은 4칸..5칸, 점은 그 가운데에서 점 폭 절반 왼쪽 — 4칸보다 오른쪽, 5칸보다 왼쪽
    assert!(!is_tab && f32::from(dot_x) > sp * 4. - 0.6 && f32::from(dot_x) < sp * 5., "공백 점 {marks:?}");
}

#[gpui::test]
fn soft_wrap_uses_the_same_tab_width(cx: &mut TestAppContext) {
    // 줄 0: 탭으로 들여쓴 긴 줄 — 이어지는 행은 탭 뒤 글 x(4칸). 줄 1: 가운데 탭이 많은 긴 줄 — 어느 글자도 폭을 넘지 않는다.
    let words = "word ".repeat(60);
    let mid = format!("{}\t\t\t{}", "a".repeat(30), "b ".repeat(80));
    let text = format!("\t{words}\n{mid}\nend");
    let (input, mut cx) = editor(cx, &text, true, 4);
    caret_to(&mut cx, &input, text.len());
    let s = starts(&text);
    let sp = space(&mut cx, &input);
    let g = input.read_with(&cx, |st, _| st.text_geometry().unwrap());
    let right = f32::from(g.viewport.right() - g.text_left);
    // 줄 0
    let first_y = bounds_of(&mut cx, &input, 1).top();
    assert!(near(x_of(&mut cx, &input, 1), sp * 4.));
    let next = (1..s[1] - 1).find(|&o| bounds_of(&mut cx, &input, o).top() > first_y).expect("접힌다");
    assert!(near(x_of(&mut cx, &input, next), sp * 4.), "이어지는 행 x {} (탭 뒤 4칸)", x_of(&mut cx, &input, next));
    // 줄 1: 모든 글자가 폭 안, 탭 뒤 b 는 탭 위치
    let line1 = s[1]..s[2] - 1;
    for o in line1.clone() {
        let x = x_of(&mut cx, &input, o);
        assert!(x <= right + 0.6, "바이트 {o} x {x} > 폭 {right}");
    }
    let b_x = x_of(&mut cx, &input, s[1] + 33);
    let b_row = bounds_of(&mut cx, &input, s[1] + 33).top() == bounds_of(&mut cx, &input, s[1]).top();
    if b_row {
        // 30칸 + 탭 셋 = 32칸 → 36칸 → 40칸
        assert!(near(b_x, sp * 40.), "탭 셋 뒤 b: {b_x}");
    }
}
