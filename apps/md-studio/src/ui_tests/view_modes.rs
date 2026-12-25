//! 보기 형태 셋(편집기 | 편집기+미리보기 | 미리보기)과 "문서 나누기는 편집기 단독일 때만" 규칙.

use super::*;
use crate::view_mode::{ViewMode, current};

fn mode(cx: &mut TestAppContext) -> ViewMode {
    cx.read(|cx| current(cx))
}

#[gpui::test]
fn three_view_modes_and_split_only_in_editor_mode(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "가\n나\n다\n", 0..0);
    run_command(cx, &h, "view.mode_split");
    assert_eq!(mode(cx), ViewMode::Split);
    run_command(cx, &h, "view.split_down");
    let t = active_tab(cx);
    assert!(!cx.read(|cx| t.read(cx).split.is_split()), "미리보기가 함께 보이면 문서를 나누지 않는다");
    run_command(cx, &h, "view.mode_editor");
    assert_eq!(mode(cx), ViewMode::Editor);
    run_command(cx, &h, "view.split_down");
    assert!(cx.read(|cx| t.read(cx).split.is_split()), "편집기 단독이면 나뉜다");
    run_command(cx, &h, "view.mode_preview");
    assert_eq!(mode(cx), ViewMode::Preview);
    assert!(!cx.read(|cx| t.read(cx).split.is_split()), "다른 보기로 가면 하나로 합친다");
    run_command(cx, &h, "view.preview"); // F9: 차례로 넘긴다 (미리보기 → 편집기)
    assert_eq!(mode(cx), ViewMode::Editor);
}
