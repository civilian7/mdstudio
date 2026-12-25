//! 도구 > 외부 프로그램(`src/programs.rs`): 메뉴(하위 메뉴·항목 하나짜리 메뉴 금지)·명령 팔레트·단축키 칸 · 설정 창(추가·순서·삭제·
//! 검사·저장·지문) · 실행(시스템의 읽기 전용 프로그램 `where.exe` 로 출력 받기 — 새 문서·메시지 창) · 처음 실행 확인 · 셸 주입 거절.

use super::*;
use crate::programs::{self, Output, Program, dialog::test_api};

fn approved(mut p: Program) -> Program {
    p.approved = programs::fingerprint(&p);
    p
}

/// 시스템의 읽기 전용 찾기 프로그램: Windows `where.exe`, 그 밖 `/usr/bin/find`(파일을 찾아 경로만 출력한다).
fn where_exe() -> String {
    if cfg!(windows) {
        let sys = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        Path::new(&sys).join("System32").join("where.exe").display().to_string()
    } else {
        "/usr/bin/find".into()
    }
}

/// [`where_exe`] 로 `dir` 아래에서 이름이 `name` 인 파일을 찾는 인자(매크로 그대로).
fn find_args(dir: &str, name: &str) -> String {
    if cfg!(windows) { format!("/R {dir} {name}") } else { format!("{dir} -name {name}") }
}

fn sample(name: &str, args: &str, output: Output) -> Program {
    let mut p = Program { name: name.into(), path: where_exe(), args: args.into(), ..Default::default() };
    p.set_output(output);
    p
}

fn tools_menu(cx: &mut TestAppContext, h: &Harness) -> Vec<String> {
    cx.update(lumi_shell::refresh_menus);
    frame(cx, h);
    let menus = app_menus(cx);
    let tools = action_name_menu(&menus, "도구");
    tools.into_iter().map(|(n, _)| n.replace('&', "")).collect()
}

fn action_name_menu(menus: &[(String, Vec<(String, bool)>)], top: &str) -> Vec<(String, bool)> {
    menus.iter().find(|(n, _)| n.replace('&', "").starts_with(top)).map(|(_, i)| i.clone()).unwrap_or_else(|| panic!("{top} 메뉴 없음: {menus:?}"))
}

fn palette(cx: &mut TestAppContext, id: &str) -> Option<String> {
    cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get(id).and_then(|s| s.dynamic_palette_title(cx)).flatten())
}

fn log_text(cx: &mut TestAppContext) -> String {
    cx.read(|cx| crate::ext::scripts_ui::log_lines(cx).into_iter().map(|(_, _, t)| t).collect::<Vec<_>>().join("\n"))
}

/// 등록한 것이 없으면 도구 메뉴에 「외부 프로그램 설정...」 하나, 있으면 하위 메뉴 [1 이름 …] | [외부 프로그램 설정...].
/// 팔레트는 등록한 칸만, 단축키 설정 목록도 등록한 칸 + 설정 명령 하나.
#[gpui::test]
fn menu_palette_and_keymap_follow_the_list(cx: &mut TestAppContext) {
    let h = start(cx);
    let tools = tools_menu(cx, &h);
    assert!(tools.iter().any(|n| n.starts_with("외부 프로그램 설정")), "{tools:?}");
    assert!(!tools.iter().any(|n| n.starts_with("[외부 프로그램")), "빈 목록이면 하위 메뉴가 없다: {tools:?}");
    assert_eq!(palette(cx, "tools.program_1"), None);

    cx.update(|cx| programs::set_for_test(vec![approved(sample("찾기 A", "a.md", Output::None)), approved(sample("찾기 B", "b.md", Output::Messages))], cx));
    let tools = tools_menu(cx, &h);
    let at = tools.iter().position(|n| n.starts_with("[외부 프로그램")).unwrap_or_else(|| panic!("하위 메뉴: {tools:?}"));
    assert_eq!(&tools[at + 1..at + 5], ["  1 찾기 A", "  2 찾기 B", "  ---", "  외부 프로그램 설정(C)..."], "{tools:?}");
    assert!(!tools[..at].iter().chain(&tools[at + 5..]).any(|n| n.starts_with("외부 프로그램 설정")), "설정 명령은 하위 메뉴 안에만: {tools:?}");
    assert_eq!(palette(cx, "tools.program_2").as_deref(), Some("외부 프로그램: 찾기 B"));
    assert_eq!(palette(cx, "tools.program_3"), None, "빈 칸은 팔레트에 없다");
    // 단축키 설정 목록: 칸 둘 + 설정 명령, 메뉴 전용 「처음」 명령은 없다
    let rows = cx.read(crate::manage::keymap_ui::build_rows);
    let ids: Vec<&str> = rows.iter().map(|r| r.id.as_ref()).filter(|id| id.starts_with("tools.program")).collect();
    assert!(ids.contains(&"tools.program_1") && ids.contains(&"tools.programs") && !ids.contains(&"tools.programs_first"), "{ids:?}");
}

/// 설정 창: 추가(찾아보기 대신 칸에 적기) → 매크로 넣기 → 순서 → 삭제 → 틀린 값은 저장을 막고 그 항목을 고른다 → 저장하면 지문.
/// 설정 파일에서 들어와 확인받지 않은 항목은 창에서 저장해도 확인받지 않은 채로 남는다.
#[gpui::test]
fn dialog_adds_orders_validates_and_saves(cx: &mut TestAppContext) {
    let h = start(cx);
    let foreign = sample("가져온 것", "x", Output::None);
    cx.update(|cx| programs::set_for_test(vec![foreign.clone()], cx));
    run_command(cx, &h, "tools.programs");
    assert!(dialog_open(cx, &h));
    cx.update_window(h.window, |_, window, cx| {
        test_api::add("하나", &where_exe(), "", "", Output::Messages, window, cx);
        test_api::insert_macro(true, "FilePath", window, cx);
        test_api::insert_macro(true, "Line", window, cx);
        test_api::add("둘", &where_exe(), "--x", "", Output::None, window, cx);
    })
    .unwrap();
    frame(cx, &h);
    let rows = cx.read(test_api::rows);
    assert_eq!(rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["가져온 것", "하나", "둘"]);
    assert_eq!(rows[1].1, "$(FilePath) $(Line)", "매크로는 빈칸을 띄워 끝에 넣는다");
    // 순서: 「둘」을 맨 위로
    assert!(cx.update(|cx| test_api::move_by(-1, cx)));
    assert!(cx.update(|cx| test_api::move_by(-1, cx)));
    assert!(!cx.update(|cx| test_api::move_by(-1, cx)), "맨 위에서 더 올라가지 않는다");
    // 틀린 실행 파일은 저장을 막는다(Windows = 배치 파일 — .exe 만, 그 밖 OS = 전체 경로가 아닌 것)
    let (bad, why) = if cfg!(windows) { (r"C:\x\run.bat", ".exe") } else { ("run.sh", "전체 경로") };
    cx.update_window(h.window, |_, window, cx| test_api::add("틀림", bad, "", "", Output::None, window, cx)).unwrap();
    run_command_ok(cx, &h);
    assert!(dialog_open(cx, &h), "틀린 항목이 있으면 닫지 않는다");
    assert!(cx.read(test_api::error).is_some_and(|e| e.contains(why)), "{:?}", cx.read(test_api::error));
    cx.update_window(h.window, |_, window, cx| test_api::remove(window, cx)).unwrap();
    // 모르는 매크로도 막는다
    cx.update_window(h.window, |_, window, cx| {
        test_api::select(0, window, cx);
        test_api::insert_macro(true, "Bogus", window, cx);
    })
    .unwrap();
    run_command_ok(cx, &h);
    assert!(cx.read(test_api::error).is_some_and(|e| e.contains("$(Bogus)")));
    cx.update_window(h.window, |_, window, cx| {
        test_api::remove(window, cx);
        test_api::add("둘", &where_exe(), "--x", "", Output::None, window, cx);
    })
    .unwrap();
    run_command_ok(cx, &h);
    settle(cx, &h);
    assert!(!dialog_open(cx, &h), "저장하면 닫힌다");
    let saved = cx.read(programs::programs);
    assert_eq!(saved.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["가져온 것", "하나", "둘"]);
    assert!(!saved[0].is_approved(), "창에 보였다는 것만으로 확인받은 것으로 치지 않는다");
    assert!(saved[1].is_approved() && saved[2].is_approved(), "창에서 만든 항목은 확인한 것");
    assert_eq!(saved[1].output(), Output::Messages);
    // 설정 파일에 남는다(다시 읽어도 같다)
    cx.update(lumi_shell::flush_prefs);
    let path = cx.read(|cx| lumi_shell::prefs_path(cx)).expect("설정 파일");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("[[programs.items]]") && text.contains("$(FilePath) $(Line)"), "{text}");
    let back: crate::Prefs = toml_edit::de::from_str(&text).unwrap();
    assert_eq!(back.programs.items, saved);
    // 삭제·[취소]: 고친 것은 버린다
    run_command(cx, &h, "tools.programs");
    cx.update_window(h.window, |_, window, cx| test_api::remove(window, cx)).unwrap();
    close_dialog(cx, &h);
    assert_eq!(cx.read(programs::programs).len(), 3, "[취소]는 버린다");
}

/// 창의 주 동작(Enter 와 같은 [저장]).
fn run_command_ok(cx: &mut TestAppContext, h: &Harness) {
    cx.update_window(h.window, |_, window, cx| window.dispatch_action(Box::new(gpui_kit::component::dialog::Confirm { secondary: false }), cx)).unwrap();
    frame(cx, h);
}

/// 단축키로 칸 명령을 실행해 출력을 새 문서로 받는다(`where.exe /R <문서 폴더> <문서 이름>` — 파일을 찾아 경로만 출력한다).
#[gpui::test]
fn shortcut_runs_program_and_output_opens_as_new_document(cx: &mut TestAppContext) {
    let h = start(cx);
    let doc = save_to(cx, &h, "보고 & 정리.md", "# 보고\n");
    cx.update(|cx| programs::set_for_test(vec![approved(sample("where", &find_args("$(FileDir)", "$(FileName)"), Output::NewDocument))], cx));
    cx.update(|cx| {
        let reg = lumi_shell::ActionRegistry::global(cx);
        let mut ov = lumi_shell::keymap::current_overrides(cx);
        lumi_shell::keymap::set_keys(reg, &mut ov, "tools.program_1", vec!["ctrl-alt-shift-f9".into()]);
        lumi_shell::keymap::apply_overrides(cx, ov);
    });
    focus_editor(cx, &h);
    let before = tab_count(cx);
    let fired = press(cx, &h, "ctrl-alt-shift-f9");
    assert!(fired.iter().any(|a| a.contains("RunProgram")), "{fired:?}");
    wait_until(cx, "출력 새 문서", |cx| tab_count(cx) == before + 1 && !cx.read(programs::running));
    assert!(text(cx).contains("보고 & 정리.md"), "빈칸·& 든 파일 이름이 인자 하나로 갔다: {:?}", text(cx));
    assert!(text(cx).contains(&doc.parent().unwrap().display().to_string()));
    assert!(log_text(cx).contains("종료 코드 0"), "{}", log_text(cx));
}

/// 메시지 창으로 받기 + 설정 창 밖에서 들어온 항목은 처음 실행할 때 묻는다(묻는 동안·[아니요]면 실행하지 않는다, [예]면 지문을 적는다).
#[gpui::test]
fn unconfirmed_program_asks_first_and_messages_get_output(cx: &mut TestAppContext) {
    let h = start(cx);
    save_to(cx, &h, "a.md", "x\n");
    cx.update(|cx| programs::set_for_test(vec![sample("찾기", &find_args("$(FileDir)", "a.md"), Output::Messages)], cx));
    run_command(cx, &h, "tools.program_1");
    wait_until(cx, "확인 창", |cx| dialog_open_cx(cx, &h));
    assert!(!log_text(cx).contains("▶ 찾기"), "묻는 동안 실행하지 않는다");
    // 파괴 확인 대화상자의 [예]: 첫 누르기는 무장, 다시 누르면 실행
    for _ in 0..2 {
        frame(cx, &h);
        let b = gpui::VisualTestContext::from_window(h.window, cx).debug_bounds("destructive-ok").expect("[예] 버튼");
        let mut v = gpui::VisualTestContext::from_window(h.window, cx);
        v.simulate_mouse_move(b.center(), None, gpui::Modifiers::none());
        v.simulate_mouse_down(b.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
        v.simulate_mouse_up(b.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
        cx.run_until_parked();
    }
    wait_until(cx, "메시지 창 출력", |cx| log_text(cx).contains("종료 코드 0"));
    let log = log_text(cx);
    assert!(log.contains("▶ 찾기") && log.contains("a.md"), "{log}");
    assert!(cx.read(programs::programs)[0].is_approved(), "[예]를 누르면 지문을 적는다 — 다음에는 묻지 않는다");
}

/// macOS·Linux: 실행 권한이 있는 `#!` 스크립트(`.command`)는 등록해 실행한다 — 셸 문자가 든 문서 이름도 `$1` 하나로 그대로 간다
/// (명령으로 돌지 않는다). 실행 권한이 없는 스크립트는 실행하지 않는다.
#[cfg(unix)]
#[gpui::test]
fn unix_scripts_run_with_verbatim_arguments_and_need_the_execute_bit(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let h = start(cx);
    let doc = save_to(cx, &h, "a; touch PWNED $(touch PWNED2).md", "# x\n");
    let dir = doc.parent().unwrap().to_path_buf();
    let tools = tempfile::tempdir().unwrap();
    let script = tools.path().join("show-arg.command");
    std::fs::write(&script, "#!/bin/sh\nprintf 'ARG[%s]\\n' \"$1\"\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let no_x = tools.path().join("no-x.sh");
    std::fs::write(&no_x, "#!/bin/sh\necho ran\n").unwrap();
    std::fs::set_permissions(&no_x, std::fs::Permissions::from_mode(0o644)).unwrap();
    let mk = |name: &str, path: &Path| {
        let mut p = Program { name: name.into(), path: path.display().to_string(), args: "$(FileName)".into(), ..Default::default() };
        p.set_output(Output::NewDocument);
        approved(p)
    };
    cx.update(|cx| programs::set_for_test(vec![mk("권한 없음", &no_x), mk("보이기", &script)], cx));
    focus_editor(cx, &h);
    let before = tab_count(cx);
    run_command(cx, &h, "tools.program_1");
    settle(cx, &h);
    assert!(!log_text(cx).contains('▶') && tab_count(cx) == before, "실행 권한 없는 스크립트는 실행하지 않는다: {}", log_text(cx));
    focus_editor(cx, &h);
    run_command(cx, &h, "tools.program_2");
    wait_until(cx, "출력 새 문서", |cx| tab_count(cx) == before + 1 && !cx.read(programs::running));
    assert!(text(cx).contains("ARG[a; touch PWNED $(touch PWNED2).md]"), "{:?}", text(cx));
    assert!(!dir.join("PWNED").exists() && !dir.join("PWNED2").exists() && !tools.path().join("PWNED").exists());
}

fn dialog_open_cx(cx: &mut TestAppContext, h: &Harness) -> bool {
    dialog_open(cx, h)
}

/// 셸(cmd.exe)에 특수 문자가 든 선택 텍스트를 넘기지 않는다 — 실행하지 않고 알린다. 없는 실행 파일·저장 안 한 문서의 파일 매크로도.
#[gpui::test]
fn shell_injection_and_missing_values_are_refused(cx: &mut TestAppContext) {
    let h = start(cx);
    focus_editor(cx, &h);
    set_text(cx, &h, "x & calc", 0..8);
    let (cmd, args) = if cfg!(windows) {
        let sys = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        (Path::new(&sys).join("System32").join("cmd.exe").display().to_string(), "/c echo $(SelText)")
    } else {
        ("/bin/sh".to_string(), "-c echo $(SelText)")
    };
    let mut shell = Program { name: "셸".into(), path: cmd, args: args.into(), ..Default::default() };
    shell.set_output(Output::Messages);
    let needs_file = sample("파일", "$(FilePath)", Output::Messages);
    let missing = Program { name: "없음".into(), path: if cfg!(windows) { r"C:\nowhere\none.exe" } else { "/nowhere/none" }.into(), ..Default::default() };
    cx.update(|cx| programs::set_for_test(vec![approved(shell), approved(needs_file), approved(missing)], cx));
    for id in ["tools.program_1", "tools.program_2", "tools.program_3"] {
        run_command(cx, &h, id);
        settle(cx, &h);
    }
    assert!(!log_text(cx).contains('▶'), "하나도 실행하지 않았다: {}", log_text(cx));
    assert!(!cx.read(programs::running));
}
