//! 미니맵 오른쪽 위 닫기 단추(포크 minimap_close.rs, 앱 연결 `cmd_gaps::setup_editor`, 2026-11-07).
//! 실제 마우스 왼쪽 누르기로 끄면 `[display] minimap = false`가 되고 미니맵·단추가 사라진다. 나눈 둘째 칸에도 단추가 있다.

use super::*;
use gpui::{Modifiers, MouseButton, VisualTestContext};

fn prefs(cx: &mut TestAppContext) -> Prefs {
    cx.read(|cx| lumi_shell::app_prefs::<Prefs>(cx).cloned().unwrap_or_default())
}

fn long_doc(lines: usize) -> String {
    (0..lines).map(|i| format!("줄 {i} {}\n", "가나다라 ".repeat(20))).collect()
}

fn close_button(cx: &mut TestAppContext, e: &Entity<gpui_kit::component::input::EditorState>) -> Option<gpui::Bounds<gpui::Pixels>> {
    cx.read(|cx| e.read(cx).minimap_stats()).and_then(|s| s.close_button)
}

fn minimap_on(cx: &mut TestAppContext, h: &Harness) {
    if !prefs(cx).display.minimap {
        run_command(cx, h, "view.minimap");
    }
    frame(cx, h);
    frame(cx, h);
}

#[gpui::test]
fn close_button_turns_the_minimap_off(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, &long_doc(300), 0..0);
    minimap_on(cx, &h);
    let e = editor(cx);
    let stats = cx.read(|cx| e.read(cx).minimap_stats()).expect("미니맵 켜짐");
    let b = stats.close_button.expect("닫기 단추");
    assert!(b.top() - stats.band.top() < gpui::px(6.) && stats.band.right() - b.right() < gpui::px(6.), "띠 오른쪽 위: {b:?} / {:?}", stats.band);
    let scroll = cx.read(|cx| e.read(cx).scroll_offset());
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(b.center(), None, Modifiers::none());
    vcx.simulate_mouse_down(b.center(), MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(b.center(), MouseButton::Left, Modifiers::none());
    vcx.run_until_parked();
    frame(cx, &h);
    wait_until(cx, "미니맵 꺼짐", |cx| !prefs(cx).display.minimap);
    frame(cx, &h);
    let e = editor(cx);
    assert!(!cx.read(|cx| e.read(cx).minimap()), "편집기 미니맵 꺼짐");
    assert!(close_button(cx, &e).is_none(), "단추도 사라진다");
    assert_eq!(cx.read(|cx| e.read(cx).scroll_offset()), scroll, "누르기로 스크롤하지 않는다");
    // 메뉴 명령으로 다시 켤 수 있다
    run_command(cx, &h, "view.minimap");
    frame(cx, &h);
    assert!(prefs(cx).display.minimap);
    assert!(close_button(cx, &e).is_some(), "다시 켜면 단추도");
    run_command(cx, &h, "view.minimap");
}

#[gpui::test]
fn split_second_pane_has_the_button_and_off_means_none(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, &long_doc(300), 0..0);
    minimap_on(cx, &h);
    run_command(cx, &h, "view.split_down");
    frame(cx, &h);
    frame(cx, &h);
    let t = active_tab(cx);
    let (active, primary) = cx.read(|cx| (t.read(cx).editor().clone(), t.read(cx).primary_editor().clone()));
    assert_ne!(active, primary, "나뉘었다");
    assert!(close_button(cx, &primary).is_some(), "주 칸 단추");
    assert!(close_button(cx, &active).is_some(), "둘째 칸 단추");
    // 둘째 칸 단추를 누르는 것과 같은 처리기: 모든 칸이 꺼진다
    cx.update_window(h.window, |_, window, cx| active.update(cx, |s, cx| assert!(s.trigger_minimap_close(window, cx)))).unwrap();
    wait_until(cx, "미니맵 꺼짐", |cx| !prefs(cx).display.minimap);
    frame(cx, &h);
    assert!(close_button(cx, &primary).is_none() && close_button(cx, &active).is_none(), "설정이 꺼지면 단추 없음");
    assert!(cx.read(|cx| primary.read(cx).minimap_close_enabled()), "처리기는 남아 다시 켜면 단추가 생긴다");
    run_command(cx, &h, "view.unsplit");
}
