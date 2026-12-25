//! 첫 실행 배치(2026-11-20 사용자 결정): 좌우 도구 창 폭은 창 폭 비율(왼쪽 17% 200~260, 오른쪽 25% 300~420), AI 채팅 창은
//! 열어 둔다(`ext::layout_default` → `lumi_shell::set_layout_default_with`). 사용자가 고친 배치는 그대로, 「기본 배치로
//! 되돌리기」는 그때 창 폭으로 다시 계산한다.

use super::*;
use gpui::{Bounds, Pixels, VisualTestContext, px};

fn bounds(cx: &mut TestAppContext, h: &Harness, sel: &'static str) -> Option<Bounds<Pixels>> {
    frame(cx, h);
    VisualTestContext::from_window(h.window, cx).debug_bounds(sel)
}

/// 도크 내용 폭(도크 틀 폭 − 안쪽 구분선 1px).
fn dock_width(cx: &mut TestAppContext, h: &Harness, side: &'static str) -> f32 {
    let b = bounds(cx, h, side).unwrap_or_else(|| panic!("화면에 없음: {side}"));
    f32::from(b.size.width) - 1.0
}

fn chat_shown(cx: &mut TestAppContext) -> bool {
    cx.read(|cx| lumi_shell::dock::is_shown(cx, crate::ext::ai_chat::CHAT_TAB))
}

fn resize(cx: &mut TestAppContext, h: &Harness, w: f32, hgt: f32) {
    VisualTestContext::from_window(h.window, cx).simulate_resize(gpui::size(px(w), px(hgt)));
    frame(cx, h);
}

/// 비율 규칙: 1280 → 218·320, 1920 → 260·420(상한), 좁은 창 → 하한 200·300. 어느 크기든 가운데가 창의 절반 넘게 남는다.
#[test]
fn side_widths_follow_the_window_width() {
    for (w, left, right) in [(1000.0, 200.0, 300.0), (1280.0, 218.0, 320.0), (1600.0, 260.0, 400.0), (1920.0, 260.0, 420.0), (2560.0, 260.0, 420.0)] {
        let d = crate::ext::layout_default(w);
        assert_eq!((d.left.size, d.right.size), (left, right), "창 {w}");
        assert!(d.right.visible && d.left.visible);
        if w >= 1280.0 {
            assert!(w - 48.0 - left - right - 2.0 > w / 2.0, "창 {w}: 가운데가 절반 넘게");
        }
    }
}

/// 첫 실행(설정·배치 파일 없음): 오른쪽 도크가 열리고 고른 탭이 AI 채팅, 좌우 폭은 그때 창 폭으로 계산, 제공자가 없으면 빈
/// 상태 안내. 「기본 배치로 되돌리기」는 지금 창 폭(1280×800)으로 다시 계산한다.
#[gpui::test]
fn first_run_opens_ai_chat_with_width_based_sides(cx: &mut TestAppContext) {
    let h = start(cx);
    let w0 = cx.update_window(h.window, |_, window, _| f32::from(window.viewport_size().width)).unwrap();
    let first = crate::ext::layout_default(w0);
    let snap = cx.read(lumi_shell::dock::snapshot);
    assert!(snap.dock_open(lumi_shell::ToolSide::Left) && snap.dock_open(lumi_shell::ToolSide::Right), "{}", snap.layout());
    assert_eq!(snap.selected_in(lumi_shell::ToolSide::Right), Some(crate::ext::ai_chat::CHAT_TAB), "{}", snap.layout());
    assert!(chat_shown(cx));
    let left = dock_width(cx, &h, "lumi-shell-dock-left");
    assert!((left - first.left.size).abs() < 0.6, "탐색기 폭 {left} (창 {w0})");
    let right = dock_width(cx, &h, "lumi-shell-dock-right");
    assert!((right - first.right.size).abs() < 0.6, "AI 채팅 폭 {right} (창 {w0})");
    // 제공자를 설정하지 않은 첫 실행: 채팅 창은 빈 상태 안내를 보인다
    assert!(bounds(cx, &h, "md-ai-empty").is_some(), "빈 상태 안내");

    // 고친 뒤 되돌리기 = 지금 창 폭의 앱 기본
    resize(cx, &h, 1280.0, 800.0);
    run_command(cx, &h, "view.toggle_ai_chat");
    assert!(!chat_shown(cx), "토글로 닫힌다");
    cx.update(|cx| lumi_shell::set_tool_window_size(cx, lumi_shell::ToolSide::Left, 320.0));
    frame(cx, &h);
    assert!((dock_width(cx, &h, "lumi-shell-dock-left") - 320.0).abs() < 0.6);
    run_command(cx, &h, "view.reset_layout");
    assert!(chat_shown(cx), "되돌리면 AI 채팅이 다시 열린다");
    assert!((dock_width(cx, &h, "lumi-shell-dock-left") - 218.0).abs() < 0.6, "1280 창에서 되돌리면 218");
    assert!((dock_width(cx, &h, "lumi-shell-dock-right") - 320.0).abs() < 0.6, "1280 창에서 되돌리면 320");
}

/// 사용자가 고친 배치(설정 `[layout]` — 배치 파일이 없을 때 읽는다)는 앱 기본보다 앞선다. 배치 파일(`layout.json`)이
/// 있을 때 그것이 이기는 것은 공용 셸 시험(`dock::tests::app_layout_default_applies_on_first_run_and_reset`)이 본다.
#[gpui::test]
fn customized_layout_is_kept_over_the_app_default(cx: &mut TestAppContext) {
    let h = start_with(cx, |p| {
        let l = &mut lumi_shell::HasShellPrefs::shell_mut(p).layout;
        l.left.size = 300.0;
    });
    resize(cx, &h, 1280.0, 800.0);
    assert!(!chat_shown(cx), "고친 옛 배치(오른쪽 닫힘)를 따른다");
    assert!((dock_width(cx, &h, "lumi-shell-dock-left") - 300.0).abs() < 0.6);
}
