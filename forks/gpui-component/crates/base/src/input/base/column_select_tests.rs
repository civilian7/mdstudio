// lumiStudio: 새 파일 (2026-10-23) — 열 블록 선택 시험(`state.rs` 시험 모듈 안에 붙는다)
use super::*;
use gpui::{TestAppContext, VisualTestContext};

/// An editor with `text`, focused, with one caret at `caret`.
fn editor_with(
    cx: &mut TestAppContext,
    text: &str,
    caret: usize,
) -> (Entity<InputBaseState<EditorMode>>, VisualTestContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input.clone();
    let text = text.to_string();
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value(&text, window, cx);
            state.focus(window, cx);
            let id = state.selections.generate_id();
            state
                .selections
                .replace_all(vec![CursorSelection::new(id, caret, caret)]);
            cx.notify();
        });
    });
    cx.run_until_parked();
    (input, cx)
}

fn ranges(cx: &mut VisualTestContext, input: &Entity<InputBaseState<EditorMode>>) -> Vec<(usize, usize)> {
    input.read_with(cx, |state, _| {
        let mut v: Vec<_> = state.selections.iter().map(|s| (s.start, s.end)).collect();
        v.sort();
        v
    })
}

fn text(cx: &mut VisualTestContext, input: &Entity<InputBaseState<EditorMode>>) -> String {
    input.read_with(cx, |state, _| state.text.to_string())
}

#[cfg(target_os = "macos")]
const UP: &str = "cmd-ctrl-up";
#[cfg(target_os = "macos")]
const DOWN: &str = "cmd-ctrl-down";
#[cfg(target_os = "macos")]
const RIGHT: &str = "cmd-ctrl-right";
#[cfg(target_os = "macos")]
const END: &str = "cmd-ctrl-end";
#[cfg(not(target_os = "macos"))]
const UP: &str = "alt-shift-up";
#[cfg(not(target_os = "macos"))]
const DOWN: &str = "alt-shift-down";
#[cfg(not(target_os = "macos"))]
const RIGHT: &str = "alt-shift-right";
#[cfg(not(target_os = "macos"))]
const END: &str = "alt-shift-end";
#[cfg(target_os = "macos")]
const UNDO: &str = "cmd-z";
#[cfg(not(target_os = "macos"))]
const UNDO: &str = "ctrl-z";

#[gpui::test]
fn column_block_keys_type_and_undo(cx: &mut TestAppContext) {
    // 0..4 "abcd", 5..7 "ab", 8..12 "abcd"
    let (input, mut cx) = editor_with(cx, "abcd\nab\nabcd", 1);
    cx.simulate_keystrokes(&format!("{DOWN} {DOWN} {RIGHT} {RIGHT}"));
    // 짧은 줄(ab)은 줄 끝에서 잘린다.
    assert_eq!(ranges(&mut cx, &input), vec![(1, 3), (6, 7), (9, 11)]);
    input.read_with(&cx, |state, _| {
        assert!(state.has_column_block());
        assert_eq!(state.column_block_cells(), Some(((0, 1), (2, 3))));
    });

    cx.simulate_keystrokes("x");
    assert_eq!(text(&mut cx, &input), "axd\nax\naxd");
    cx.simulate_keystrokes(UNDO);
    assert_eq!(text(&mut cx, &input), "abcd\nab\nabcd");
    // 실행 취소는 블록 선택을 되돌린다.
    assert_eq!(ranges(&mut cx, &input), vec![(1, 3), (6, 7), (9, 11)]);
}

#[gpui::test]
fn column_block_keeps_virtual_column_over_short_rows(cx: &mut TestAppContext) {
    // 열 4 에서 짧은 줄을 지나도 아래 긴 줄은 열 4 를 유지한다.
    let (input, mut cx) = editor_with(cx, "abcdef\nab\nabcdef", 4);
    cx.simulate_keystrokes(&format!("{DOWN} {DOWN}"));
    assert_eq!(ranges(&mut cx, &input), vec![(4, 4), (9, 9), (14, 14)]);
    input.read_with(&cx, |state, _| {
        assert_eq!(state.column_block_cells(), Some(((0, 4), (2, 4))));
    });
    cx.simulate_keystrokes(UP);
    assert_eq!(ranges(&mut cx, &input), vec![(4, 4), (9, 9)]);
}

#[gpui::test]
fn column_block_measures_display_cells(cx: &mut TestAppContext) {
    // "가나다" 는 한 글자 3바이트·2칸. 둘째 줄 열 2(c 앞) 에서 위로, 오른쪽 둘.
    let (input, mut cx) = editor_with(cx, "가나다\nabcdef", 12);
    cx.simulate_keystrokes(&format!("{UP} {RIGHT} {RIGHT}"));
    // 머리 줄(가나다)에서 한 번에 한 글자(2칸)씩 → 열 2..6
    assert_eq!(ranges(&mut cx, &input), vec![(3, 9), (12, 16)]);

    cx.update(|window, cx| input.update(cx, |state, cx| state.copy(&Copy, window, cx)));
    let item = cx.read_from_clipboard().unwrap();
    assert_eq!(item.text().as_deref(), Some("나다\ncdef"));
    assert!(item.metadata().is_some_and(|m| m.contains("lumi_column_block")));
}

#[gpui::test]
fn column_block_end_reaches_longest_row(cx: &mut TestAppContext) {
    let (input, mut cx) = editor_with(cx, "ab\nabcdef\nabc", 1);
    cx.simulate_keystrokes(&format!("{DOWN} {DOWN} {END}"));
    assert_eq!(ranges(&mut cx, &input), vec![(1, 2), (4, 9), (11, 13)]);
}

#[gpui::test]
fn column_block_backspace_deletes_only_the_block(cx: &mut TestAppContext) {
    // 가운데 줄 "a" 는 블록(열 1..3)에 닿지 않아 그대로.
    let (input, mut cx) = editor_with(cx, "abcd\na\nabcd", 1);
    cx.simulate_keystrokes(&format!("{DOWN} {DOWN} {RIGHT} {RIGHT}"));
    assert_eq!(ranges(&mut cx, &input), vec![(1, 3), (6, 6), (8, 10)]);
    cx.simulate_keystrokes("backspace");
    assert_eq!(text(&mut cx, &input), "ad\na\nad");
    // 줄마다 캐럿이 남고 블록은 폭 0 으로 이어진다.
    assert_eq!(ranges(&mut cx, &input), vec![(1, 1), (4, 4), (6, 6)]);
    input.read_with(&cx, |state, _| assert!(state.has_column_block()));
    cx.simulate_keystrokes("x");
    assert_eq!(text(&mut cx, &input), "axd\nax\naxd");
    cx.simulate_keystrokes(UNDO);
    cx.simulate_keystrokes(UNDO);
    assert_eq!(text(&mut cx, &input), "abcd\na\nabcd");
}

#[gpui::test]
fn zero_width_block_backspace_and_delete(cx: &mut TestAppContext) {
    // 열 2 캐럿 세로줄. 가운데 줄 "a" 는 열 2 에 닿지 않아 건너뛴다.
    let (input, mut cx) = editor_with(cx, "abc\na\nabc", 2);
    cx.simulate_keystrokes(&format!("{DOWN} {DOWN}"));
    cx.simulate_keystrokes("backspace");
    assert_eq!(text(&mut cx, &input), "ac\na\nac");
    assert_eq!(ranges(&mut cx, &input), vec![(1, 1), (4, 4), (6, 6)]);
    cx.simulate_keystrokes("delete");
    assert_eq!(text(&mut cx, &input), "a\na\na");
}

#[gpui::test]
fn column_block_paste_at_single_caret(cx: &mut TestAppContext) {
    let (input, mut cx) = editor_with(cx, "abX\ncdY", 0);
    cx.simulate_keystrokes(&format!("{DOWN} {RIGHT} {RIGHT}"));
    cx.update(|window, cx| input.update(cx, |state, cx| state.copy(&Copy, window, cx)));

    // 열 1 에 줄마다, 짧은 줄은 공백으로 채우고 끝을 넘으면 줄을 더한다.
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("12\n3", window, cx);
            let id = state.selections.generate_id();
            state.selections.replace_all(vec![CursorSelection::new(id, 1, 1)]);
        })
    });
    cx.update(|window, cx| input.update(cx, |state, cx| state.paste(&Paste, window, cx)));
    assert_eq!(text(&mut cx, &input), "1ab2\n3cd");

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("zzz", window, cx);
            let id = state.selections.generate_id();
            state.selections.replace_all(vec![CursorSelection::new(id, 2, 2)]);
        })
    });
    cx.update(|window, cx| input.update(cx, |state, cx| state.paste(&Paste, window, cx)));
    assert_eq!(text(&mut cx, &input), "zzabz\n  cd");
    // 한 번에 되돌린다.
    cx.simulate_keystrokes(UNDO);
    assert_eq!(text(&mut cx, &input), "zzz");
}

#[gpui::test]
fn column_block_copy_keeps_empty_rows_and_pastes_per_row(cx: &mut TestAppContext) {
    let (input, mut cx) = editor_with(cx, "abc\na\nabc", 1);
    cx.simulate_keystrokes(&format!("{DOWN} {DOWN} {RIGHT} {RIGHT}"));
    cx.update(|window, cx| input.update(cx, |state, cx| state.cut(&Cut, window, cx)));
    assert_eq!(cx.read_from_clipboard().and_then(|i| i.text()).as_deref(), Some("bc\n\nbc"));
    assert_eq!(text(&mut cx, &input), "a\na\na");
    // 블록 캐럿 3개에 3줄 → 줄마다 하나씩
    cx.update(|window, cx| input.update(cx, |state, cx| state.paste(&Paste, window, cx)));
    assert_eq!(text(&mut cx, &input), "abc\na\nabc");
}

#[gpui::test]
fn escape_ends_the_block(cx: &mut TestAppContext) {
    let (input, mut cx) = editor_with(cx, "abc\nabc", 0);
    cx.simulate_keystrokes(&format!("{DOWN} {RIGHT}"));
    assert_eq!(ranges(&mut cx, &input).len(), 2);
    cx.simulate_keystrokes("escape");
    assert_eq!(ranges(&mut cx, &input).len(), 1);
    input.read_with(&cx, |state, _| assert!(!state.has_column_block()));
}

#[gpui::test]
fn ime_composition_is_mirrored_to_every_caret(cx: &mut TestAppContext) {
    let (input, mut cx) = editor_with(cx, "ab\nab\nab", 1);
    cx.simulate_keystrokes(&format!("{DOWN} {DOWN}"));
    assert_eq!(ranges(&mut cx, &input), vec![(1, 1), (4, 4), (7, 7)]);
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_and_mark_text_in_range(None, "ㅎ", None, window, cx);
            state.replace_and_mark_text_in_range(None, "하", None, window, cx);
            state.replace_and_mark_text_in_range(None, "한", None, window, cx);
            state.replace_text_in_range(None, "한", window, cx);
        })
    });
    assert_eq!(text(&mut cx, &input), "a한b\na한b\na한b");
    // 캐럿은 줄마다 확정 글 뒤
    assert_eq!(ranges(&mut cx, &input), vec![(4, 4), (10, 10), (16, 16)]);
    // 다음 음절도 모든 줄에
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_and_mark_text_in_range(None, "ㄱ", None, window, cx);
            state.replace_text_in_range(None, "글", window, cx);
        })
    });
    assert_eq!(text(&mut cx, &input), "a한글b\na한글b\na한글b");
    cx.simulate_keystrokes(UNDO);
    cx.simulate_keystrokes(UNDO);
    assert_eq!(text(&mut cx, &input), "ab\nab\nab");
}

#[gpui::test]
fn ime_cancel_gives_the_carets_back(cx: &mut TestAppContext) {
    let (input, mut cx) = editor_with(cx, "ab\nab", 1);
    cx.simulate_keystrokes(DOWN);
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_and_mark_text_in_range(None, "ㅎ", None, window, cx);
            state.replace_and_mark_text_in_range(None, "", None, window, cx);
        })
    });
    assert_eq!(text(&mut cx, &input), "ab\nab");
    assert_eq!(ranges(&mut cx, &input), vec![(1, 1), (4, 4)]);
}

#[gpui::test]
fn alt_shift_drag_builds_a_block(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (input, mut cx) = editor_with(cx, "abcdef\nab\nabcdef", 0);
    let (origin, gutter, line_height, cell) = input.read_with(&cx, |state, _| {
        let layout = state.last_layout.as_ref().unwrap();
        (
            state.last_bounds.unwrap().origin,
            layout.line_number_width,
            layout.line_height,
            layout.space_width,
        )
    });
    let at = |row: usize, col: usize| {
        origin + point(gutter + cell * col as f32 + px(1.), line_height * (row as f32 + 0.5))
    };
    let modifiers = gpui::Modifiers {
        alt: true,
        shift: true,
        ..Default::default()
    };
    cx.simulate_mouse_down(at(0, 1), MouseButton::Left, modifiers);
    cx.simulate_mouse_move(at(2, 4), Some(MouseButton::Left), modifiers);
    cx.simulate_mouse_up(at(2, 4), MouseButton::Left, modifiers);
    assert_eq!(ranges(&mut cx, &input), vec![(1, 4), (8, 9), (11, 14)]);
    input.read_with(&cx, |state, _| assert!(state.has_column_block()));
    // 끌어서 만든 블록도 키로 이어서 넓힌다.
    cx.simulate_keystrokes(RIGHT);
    assert_eq!(ranges(&mut cx, &input), vec![(1, 5), (8, 9), (11, 15)]);
}

// lumiStudio (2026-10-25): 상태 표시줄 캐럿 요약(`caret_status.rs`)
#[gpui::test]
fn caret_summary_lines_chars_cells_and_blocks(cx: &mut TestAppContext) {
    // 줄 1 "a한\tb" (a 1칸, 한 2칸, 탭 → 4칸 자리), 줄 2 "xy"
    let (input, mut cx) = editor_with(cx, "a한\tb\nxy", "a한\t".len());
    input.read_with(&cx, |state, _| {
        let s = state.caret_summary();
        assert_eq!((s.line, s.column, s.cells, s.carets, s.selected_chars, s.block), (0, 3, Some(4), 1, 0, None));
        assert!(!state.is_composing());
    });
    // 선택: 글자 수(바이트 아님)
    cx.update(|_, cx| input.update(cx, |state, cx| state.set_selected_range(0.."a한\tb".len(), cx)));
    input.read_with(&cx, |state, _| assert_eq!(state.caret_summary().selected_chars, 4));
    input.read_with(&cx, |state, _| assert_eq!(state.caret_summary().selected_lines, 1));
    // 여러 줄 선택: 걸친 줄 수, 다음 줄 맨 앞에서 끝나면 그 줄은 세지 않는다(2026-10-30)
    cx.update(|_, cx| input.update(cx, |state, cx| state.set_selected_range(0.."a한\tb\nx".len(), cx)));
    input.read_with(&cx, |state, _| assert_eq!(state.caret_summary().selected_lines, 2));
    cx.update(|_, cx| input.update(cx, |state, cx| state.set_selected_range(0.."a한\tb\n".len(), cx)));
    input.read_with(&cx, |state, _| assert_eq!(state.caret_summary().selected_lines, 1));
    // 열 블록 2줄 × 1칸
    cx.update(|_, cx| input.update(cx, |state, cx| state.set_selected_range(0..0, cx)));
    cx.simulate_keystrokes(&format!("{DOWN} {RIGHT}"));
    input.read_with(&cx, |state, _| {
        let s = state.caret_summary();
        assert_eq!(s.block, Some((2, 1)), "{s:?}");
        assert_eq!(s.carets, 2);
    });
}

// lumiStudio (2026-11-07): 열 블록 선택 모드(`set_column_mode`)
/// 화면 좌표: (줄, 그 줄 글자 번호)의 가운데 높이.
fn cell_point(
    cx: &mut VisualTestContext,
    input: &Entity<InputBaseState<EditorMode>>,
    row: usize,
    index: usize,
) -> gpui::Point<Pixels> {
    input.read_with(cx, |state, _| {
        let layout = state.last_layout.as_ref().unwrap();
        let origin = state.last_bounds.unwrap().origin;
        let local = layout.lines[row].position_for_index(index, layout, false).unwrap();
        origin + point(layout.line_number_width + local.x, layout.line_height * (row as f32 + 0.5))
    })
}

fn drag(cx: &mut VisualTestContext, from: gpui::Point<Pixels>, to: gpui::Point<Pixels>, modifiers: gpui::Modifiers) {
    // 마지막 칸 경계에 딱 맞으면 반올림으로 다음 칸이 잡힐 수 있어 조금 안쪽으로
    let to = point(to.x - px(0.5), to.y);
    cx.simulate_mouse_down(from, MouseButton::Left, modifiers);
    cx.simulate_mouse_move(to, MouseButton::Left, modifiers);
    cx.simulate_mouse_up(to, MouseButton::Left, modifiers);
}

#[gpui::test]
fn column_mode_plain_drag_selects_a_block(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (input, mut cx) = editor_with(cx, "abcd
abcd
abcd", 0);
    // 꺼져 있으면 보통 끌기 = 한 덩어리 선택
    let (from, to) = (cell_point(&mut cx, &input, 0, 1), cell_point(&mut cx, &input, 2, 3));
    drag(&mut cx, from, to, gpui::Modifiers::default());
    assert_eq!(ranges(&mut cx, &input), vec![(1, 13)]);
    assert!(input.read_with(&cx, |s, _| !s.column_mode()));
    // 켜면 수정 키 없는 끌기 = 열 블록(Alt+Shift+끌기와 같은 결과)
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_column_mode(true, cx)));
    drag(&mut cx, from, to, gpui::Modifiers::default());
    assert_eq!(ranges(&mut cx, &input), vec![(1, 3), (6, 8), (11, 13)]);
    assert!(input.read_with(&cx, |s, _| s.has_column_block()));
    // 블록 안 입력은 줄마다
    cx.simulate_keystrokes("x");
    assert_eq!(text(&mut cx, &input), "axd
axd
axd");
    // 누르기만(끌기 없음)은 캐럿만 옮긴다
    let at = cell_point(&mut cx, &input, 1, 1);
    cx.simulate_mouse_down(at, MouseButton::Left, gpui::Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Left, gpui::Modifiers::default());
    assert_eq!(ranges(&mut cx, &input), vec![(5, 5)]);
    // 끄면 다시 보통 선택
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_column_mode(false, cx)));
    let (from, to) = (cell_point(&mut cx, &input, 0, 1), cell_point(&mut cx, &input, 2, 2));
    drag(&mut cx, from, to, gpui::Modifiers::default());
    assert_eq!(ranges(&mut cx, &input), vec![(1, 10)]);
}

#[gpui::test]
fn column_mode_keeps_shift_click_alt_click_and_esc(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (input, mut cx) = editor_with(cx, "abcd
abcd
abcd", 1);
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_column_mode(true, cx)));
    // Shift+누르기는 여전히 선택 넓히기(한 덩어리)
    let at = cell_point(&mut cx, &input, 1, 2);
    let shift = gpui::Modifiers { shift: true, ..Default::default() };
    cx.simulate_mouse_down(at, MouseButton::Left, shift);
    cx.simulate_mouse_up(at, MouseButton::Left, shift);
    assert_eq!(ranges(&mut cx, &input), vec![(1, 7)]);
    // Alt+누르기는 여전히 캐럿 더하기
    let alt = gpui::Modifiers { alt: true, ..Default::default() };
    let at = cell_point(&mut cx, &input, 2, 3);
    cx.simulate_mouse_down(at, MouseButton::Left, alt);
    cx.simulate_mouse_up(at, MouseButton::Left, alt);
    assert_eq!(ranges(&mut cx, &input).len(), 2);
    // 블록을 만든 뒤 Esc 는 블록(여러 캐럿)을 끝내고 모드는 그대로
    let (from, to) = (cell_point(&mut cx, &input, 0, 0), cell_point(&mut cx, &input, 2, 2));
    drag(&mut cx, from, to, gpui::Modifiers::default());
    assert_eq!(ranges(&mut cx, &input).len(), 3);
    cx.simulate_keystrokes("escape");
    assert_eq!(ranges(&mut cx, &input).len(), 1);
    assert!(input.read_with(&cx, |s, _| s.column_mode()));
    // 키보드 열 블록(Alt+Shift+방향키)은 모드와 무관하게 그대로
    cx.simulate_keystrokes(DOWN);
    assert!(input.read_with(&cx, |s, _| s.has_column_block()));
}
