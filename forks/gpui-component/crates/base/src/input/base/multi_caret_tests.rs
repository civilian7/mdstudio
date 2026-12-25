// lumiStudio: 새 파일 (2026-10-25) — 여러 캐럿 명령 시험(`state.rs` 시험 모듈 안에 붙는다)
use super::*;
use gpui::{ClipboardItem, TestAppContext, VisualTestContext};
use crate::input::{AllOccurrences, NextOccurrence};

fn editor_with(cx: &mut TestAppContext, text: &str, caret: usize) -> (Entity<InputBaseState<EditorMode>>, VisualTestContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input.clone();
    let text = text.to_string();
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value(&text, window, cx);
            state.focus(window, cx);
            let id = state.selections.generate_id();
            state.selections.replace_all(vec![CursorSelection::new(id, caret, caret)]);
            cx.notify();
        });
    });
    cx.run_until_parked();
    (input, cx)
}

/// 같은 편집기에 새 글과 캐럿 하나.
fn reset(cx: &mut VisualTestContext, input: &Entity<InputBaseState<EditorMode>>, text: &str, caret: usize) {
    let text = text.to_string();
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value(&text, window, cx);
            let id = state.selections.generate_id();
            state.selections.replace_all(vec![CursorSelection::new(id, caret, caret)]);
            cx.notify();
        })
    });
    cx.run_until_parked();
}

fn sorted(cx: &mut VisualTestContext, input: &Entity<InputBaseState<EditorMode>>) -> Vec<(usize, usize)> {
    input.read_with(cx, |state, _| {
        let mut v: Vec<_> = state.caret_ranges().into_iter().map(|r| (r.start, r.end)).collect();
        v.sort();
        v
    })
}

fn text(cx: &mut VisualTestContext, input: &Entity<InputBaseState<EditorMode>>) -> String {
    input.read_with(cx, |state, _| state.text.to_string())
}

fn next(cx: &mut VisualTestContext, input: &Entity<InputBaseState<EditorMode>>) -> NextOccurrence {
    cx.update(|_, cx| input.update(cx, |s, cx| s.select_next_occurrence(cx)))
}

#[cfg(target_os = "macos")]
const UNDO: &str = "cmd-z";
#[cfg(not(target_os = "macos"))]
const UNDO: &str = "ctrl-z";

#[gpui::test]
fn next_occurrence_selects_word_then_matches_and_wraps(cx: &mut TestAppContext) {
    // id(0..2) customer_id(4..15) id(17..19) / id(27..29)
    let src = "id, customer_id, id\nselect id";
    let (input, mut cx) = editor_with(cx, src, 18);
    assert_eq!(next(&mut cx, &input), NextOccurrence::Word);
    assert_eq!(sorted(&mut cx, &input), vec![(17, 19)]);
    // 낱말 단위: customer_id 안의 id 는 건너뛴다, 끝에서 처음으로 돈다
    assert_eq!(next(&mut cx, &input), NextOccurrence::Added(27..29));
    assert_eq!(next(&mut cx, &input), NextOccurrence::Added(0..2));
    assert_eq!(next(&mut cx, &input), NextOccurrence::AllSelected);
    assert_eq!(sorted(&mut cx, &input), vec![(0, 2), (17, 19), (27, 29)]);

    // 입력은 모든 선택을 바꾸고 실행 취소 한 번에 돌아온다(선택도)
    // (선택을 바꾸는 첫 글자가 한 단계 — 원래 입력 묶기 규칙)
    cx.simulate_keystrokes("k");
    assert_eq!(text(&mut cx, &input), "k, customer_id, k\nselect k");
    cx.simulate_keystrokes(UNDO);
    assert_eq!(text(&mut cx, &input), src);
    assert_eq!(sorted(&mut cx, &input), vec![(0, 2), (17, 19), (27, 29)]);
}

#[gpui::test]
fn unselect_and_escape_keep_the_newest(cx: &mut TestAppContext) {
    let (input, mut cx) = editor_with(cx, "a b a b a", 0);
    next(&mut cx, &input);
    next(&mut cx, &input);
    next(&mut cx, &input);
    assert_eq!(sorted(&mut cx, &input), vec![(0, 1), (4, 5), (8, 9)]);
    // 마지막에 더한 것(8..9)을 뺀다
    assert!(cx.update(|_, cx| input.update(cx, |s, cx| s.unselect_occurrence(cx))));
    assert_eq!(sorted(&mut cx, &input), vec![(0, 1), (4, 5)]);
    input.read_with(&cx, |s, _| assert_eq!(s.newest_caret_range(), 4..5));
    // 다시 더하면 같은 자리
    assert_eq!(next(&mut cx, &input), NextOccurrence::Added(8..9));
    // Esc: 마지막(주) 캐럿만 남는다
    cx.simulate_keystrokes("escape");
    assert_eq!(sorted(&mut cx, &input), vec![(8, 9)]);
    // 하나 남은 선택을 빼면 캐럿만
    assert!(cx.update(|_, cx| input.update(cx, |s, cx| s.unselect_occurrence(cx))));
    assert_eq!(sorted(&mut cx, &input), vec![(9, 9)]);
    assert!(!cx.update(|_, cx| input.update(cx, |s, cx| s.unselect_occurrence(cx))));
}

#[gpui::test]
fn escape_keeps_newest_added_caret_and_block_first_row(cx: &mut TestAppContext) {
    let (input, mut cx) = editor_with(cx, "ab\nab\nab", 1);
    cx.update(|_, cx| {
        input.update(cx, |s, cx| {
            s.add_caret_vertical(false, cx);
            s.add_caret_vertical(false, cx);
        })
    });
    assert_eq!(sorted(&mut cx, &input).len(), 3);
    cx.simulate_keystrokes("escape");
    assert_eq!(sorted(&mut cx, &input), vec![(7, 7)], "가장 새 캐럿(맨 아래)");
    // 열 블록은 예전처럼 첫 줄을 남긴다
    #[cfg(target_os = "macos")]
    cx.simulate_keystrokes("cmd-ctrl-up cmd-ctrl-up");
    #[cfg(not(target_os = "macos"))]
    cx.simulate_keystrokes("alt-shift-up alt-shift-up");
    input.read_with(&cx, |s, _| assert!(s.has_column_block()));
    cx.simulate_keystrokes("escape");
    assert_eq!(sorted(&mut cx, &input), vec![(1, 1)]);
}

#[gpui::test]
fn select_all_occurrences_with_limit(cx: &mut TestAppContext) {
    let src = "고객 고객명 x 고객\n고객";
    let (input, mut cx) = editor_with(cx, src, src.find('x').unwrap() + 3);
    let all = cx.update(|_, cx| input.update(cx, |s, cx| s.select_all_occurrences(100, cx))).unwrap();
    assert_eq!(all, AllOccurrences { selected: 3, total: 3 });
    let k = "고객".len();
    let third = src.find("x ").unwrap() + 2;
    let last = src.len() - k;
    assert_eq!(sorted(&mut cx, &input), vec![(0, k), (third, third + k), (last, last + k)]);
    // 주 캐럿은 캐럿이 있던 낱말
    input.read_with(&cx, |s, _| assert_eq!(s.selected_range(), third..third + k));
    // 상한
    reset(&mut cx, &input, "a a a a a", 0);
    let all = cx.update(|_, cx| input.update(cx, |s, cx| s.select_all_occurrences(2, cx))).unwrap();
    assert!(all.truncated());
    assert_eq!((all.selected, all.total), (2, 5));
    // 선택한 글자 조각은 낱말 안에서도 찾는다
    reset(&mut cx, &input, "a_id id", 0);
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_selected_range(2..4, cx)));
    cx.update(|_, cx| input.update(cx, |s, cx| s.select_all_occurrences(100, cx)));
    assert_eq!(sorted(&mut cx, &input), vec![(2, 4), (5, 7)]);
}

#[gpui::test]
fn carets_at_line_ends_edit_together(cx: &mut TestAppContext) {
    let (input, mut cx) = editor_with(cx, "a\nbb\nccc\nd", 0);
    // 1~3줄을 고른다(4줄 처음에서 끝나면 4줄은 빠짐)
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_selected_range(0..9, cx)));
    let n = cx.update(|_, cx| input.update(cx, |s, cx| s.add_carets_to_line_ends(cx)));
    assert_eq!(n, 3);
    assert_eq!(sorted(&mut cx, &input), vec![(1, 1), (4, 4), (8, 8)]);
    cx.simulate_keystrokes(", backspace ;");
    assert_eq!(text(&mut cx, &input), "a;\nbb;\nccc;\nd");
    // 줄 명령도 모든 캐럿에, 실행 취소 한 번
    cx.update(|window, cx| input.update(cx, |s, cx| s.duplicate_lines(window, cx)));
    assert_eq!(text(&mut cx, &input), "a;\nbb;\nccc;\na;\nbb;\nccc;\nd");
    cx.simulate_keystrokes(UNDO);
    assert_eq!(text(&mut cx, &input), "a;\nbb;\nccc;\nd");
}

#[gpui::test]
fn paste_and_ime_on_occurrence_carets(cx: &mut TestAppContext) {
    let (input, mut cx) = editor_with(cx, "x = x + x", 0);
    cx.update(|_, cx| input.update(cx, |s, cx| s.select_all_occurrences(100, cx)));
    assert_eq!(sorted(&mut cx, &input).len(), 3);
    // 줄 수 = 캐럿 수면 줄마다 하나씩(캐럿 순서는 문서 순서)
    cx.update(|window, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("a\nb\nc".into()));
        input.update(cx, |s, cx| s.paste(&Paste, window, cx))
    });
    cx.run_until_parked();
    assert_eq!(text(&mut cx, &input), "a = b + c");
    cx.simulate_keystrokes(UNDO);
    assert_eq!(text(&mut cx, &input), "x = x + x");

    // 한글 조합: 첫 캐럿에서 조합하고 확정 글을 나머지에 복제, 실행 취소 한 번
    reset(&mut cx, &input, "x = x + x", 0);
    cx.update(|_, cx| input.update(cx, |s, cx| s.select_all_occurrences(100, cx)));
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_and_mark_text_in_range(None, "ㄱ", None, window, cx);
            state.replace_and_mark_text_in_range(None, "값", None, window, cx);
            state.replace_text_in_range(None, "값", window, cx);
        })
    });
    assert_eq!(text(&mut cx, &input), "값 = 값 + 값");
    assert_eq!(sorted(&mut cx, &input).len(), 3);
    cx.simulate_keystrokes("1");
    assert_eq!(text(&mut cx, &input), "값1 = 값1 + 값1");
    cx.simulate_keystrokes(UNDO);
    cx.simulate_keystrokes(UNDO);
    assert_eq!(text(&mut cx, &input), "x = x + x");
}

#[gpui::test]
fn backspace_and_delete_on_every_caret(cx: &mut TestAppContext) {
    let (input, mut cx) = editor_with(cx, "ab\ncd\nef", 0);
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_selected_range(0..8, cx)));
    cx.update(|_, cx| input.update(cx, |s, cx| s.add_carets_to_line_ends(cx)));
    cx.simulate_keystrokes("backspace");
    assert_eq!(text(&mut cx, &input), "a\nc\ne");
    cx.simulate_keystrokes("home delete");
    assert_eq!(text(&mut cx, &input), "\n\n");
    cx.simulate_keystrokes(UNDO);
    cx.simulate_keystrokes(UNDO);
    assert_eq!(text(&mut cx, &input), "ab\ncd\nef");
}
