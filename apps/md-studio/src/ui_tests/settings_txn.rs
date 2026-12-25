//! 설정 대화상자 [저장]·[취소] 방식(`lumi_shell::settings_dialog::transactional`): 열려 있는 동안은 메모리에서만 바뀌고
//! 파일은 [저장]·Enter 에서만 쓴다. [취소]·Esc 는 열 때 값으로 되돌린다. 틀린 칸이 있으면 저장이 열린 채 남는다.

use super::*;
use gpui::{Modifiers, VisualTestContext};

fn config_text(h: &Harness) -> String {
    std::fs::read_to_string(h.dir.path().join("config.toml")).unwrap_or_default()
}

fn remember(cx: &mut TestAppContext) -> bool {
    cx.read(|cx| lumi_shell::shell_prefs(cx).window.remember)
}

/// 일반 쪽 「창 위치 기억」 체크 상자를 누른다(설정 값이 바뀐다).
fn toggle_remember(cx: &mut TestAppContext, h: &Harness) {
    frame(cx, h);
    let at = VisualTestContext::from_window(h.window, cx).debug_bounds("mdset-remember-window").expect("일반 쪽 칸");
    VisualTestContext::from_window(h.window, cx).simulate_click(at.center(), Modifiers::none());
    frame(cx, h);
}

fn idle(cx: &mut TestAppContext, h: &Harness) {
    cx.executor().advance_clock(Duration::from_secs(3));
    frame(cx, h);
}

/// 값을 바꿔도 열려 있는 동안 파일은 그대로다. Esc(취소)하면 값이 돌아오고 파일도 그대로다.
#[gpui::test]
fn cancel_restores_values_and_leaves_the_file(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(lumi_shell::flush_prefs);
    let before = config_text(&h);
    let orig = remember(cx);
    run_command(cx, &h, "app.settings");
    assert!(dialog_open(cx, &h));
    toggle_remember(cx, &h);
    assert_eq!(remember(cx), !orig, "화면에는 바로 반영(미리 보기)");
    idle(cx, &h);
    assert_eq!(config_text(&h), before, "열려 있는 동안은 저장하지 않는다");
    press(cx, &h, "escape");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
    assert_eq!(remember(cx), orig, "취소하면 열 때 값");
    idle(cx, &h);
    assert_eq!(config_text(&h), before, "파일 불변");
    assert!(!cx.read(|cx| lumi_shell::prefs_txn_open(cx)));
}

/// Enter(저장)하면 파일에 쓴다.
#[gpui::test]
fn save_writes_the_changed_value(cx: &mut TestAppContext) {
    let h = start(cx);
    let orig = remember(cx);
    run_command(cx, &h, "app.settings");
    toggle_remember(cx, &h);
    press(cx, &h, "enter");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h), "저장하면 닫힌다");
    idle(cx, &h);
    assert_eq!(remember(cx), !orig);
    assert!(config_text(&h).contains(&format!("remember = {}", !orig)), "{}", config_text(&h));
}

/// 틀린 값이 있으면 저장(Enter)은 대화상자를 열어 둔다. 고치면 저장된다. 취소하면 틀린 값은 반영된 적도 없다.
#[gpui::test]
fn invalid_value_keeps_the_dialog_open(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "app.settings");
    let d = cx.read(|cx| cx.global::<crate::ext::settings_ui::SettingsDialogHandle>().0.upgrade().unwrap());
    let tab0 = cx.read(|cx| lumi_shell::app_prefs::<Prefs>(cx).unwrap().document.tab_width);
    cx.update(|cx| d.update(cx, |d, cx| d.type_tab_width_for_test("0", cx)));
    assert_eq!(cx.read(|cx| d.read(cx).error_count()), 1);
    press(cx, &h, "enter");
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "틀린 칸이 있으면 저장이 열린 채");
    assert_eq!(cx.read(|cx| lumi_shell::app_prefs::<Prefs>(cx).unwrap().document.tab_width), tab0, "틀린 값은 반영되지 않는다");
    cx.update(|cx| d.update(cx, |d, cx| d.type_tab_width_for_test("6", cx)));
    assert_eq!(cx.read(|cx| d.read(cx).error_count()), 0);
    press(cx, &h, "enter");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
    assert_eq!(cx.read(|cx| lumi_shell::app_prefs::<Prefs>(cx).unwrap().document.tab_width), 6);
}
