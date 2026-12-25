//! 접기 후보(2026-11-06): 마크다운은 제목 구역·울타리 코드 블록·표만 접는다 — 목록 항목마다 접기 단추가 붙지 않는다.

use super::*;

#[gpui::test]
fn only_sections_fences_and_tables_are_foldable(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let src = "# 제목\n\n- 가\n  - 나\n  - 다\n- 라\n- 마\n\n```\ncode\nmore\n```\n";
    set_text(cx, &h, src, 0..0);
    wait_until(cx, "접기 후보", |cx| {
        let e = editor(cx);
        cx.read(|cx| e.read(cx).fold_state_at_line(0).is_some())
    });
    let e = editor(cx);
    let at = |cx: &mut TestAppContext, line: usize| cx.read(|cx| e.read(cx).fold_state_at_line(line));
    assert!(at(cx, 0).is_some(), "제목 구역");
    assert!(at(cx, 8).is_some(), "울타리 코드 블록");
    for line in [2, 3, 5, 6] {
        assert!(at(cx, line).is_none(), "목록 항목(줄 {line})은 접기 후보가 아니다");
    }
}
