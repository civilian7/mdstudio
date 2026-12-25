//! 아래 도크 「터미널」 UI 시험: 실제 ConPTY/openpty 로 셸을 띄운다(몇 초). 방식은 SQLStudio `ui_tests::terminal_panel`과 같다
//! (셸은 빠르게 `cmd` / `/bin/sh`, 화면은 세션의 화면 복사본 `Frame`으로 본다).

use gpui::TestAppContext;
use lumi_terminal::Frame;

use super::*;
use crate::terminal::{TERMINAL_TAB, TerminalPanel, TerminalPanelHandle};

fn test_shell() -> &'static str {
    if cfg!(windows) { "cmd" } else { "/bin/sh" }
}

fn start_terminal_app(cx: &mut TestAppContext, prepare: impl FnOnce(&mut Prefs)) -> Harness {
    start_with(cx, |p| {
        p.terminal.shell = test_shell().into();
        p.terminal.cursor_blink = false;
        prepare(p);
    })
}

fn panel(cx: &mut TestAppContext) -> Entity<TerminalPanel> {
    cx.read(|cx| cx.try_global::<TerminalPanelHandle>().and_then(|h| h.0.upgrade())).expect("터미널 패널")
}

/// `view.terminal`로 도구 창을 열고 첫 터미널이 뜨기를 기다린다.
fn open_terminal(cx: &mut TestAppContext, h: &Harness) -> Entity<TerminalPanel> {
    run_command(cx, h, "view.terminal");
    frame(cx, h);
    frame(cx, h);
    let p = panel(cx);
    wait_until(cx, "첫 터미널", |cx| cx.read(|cx| p.read(cx).count() >= 1 && p.read(cx).session_for_test().is_some()));
    p
}

fn frame_of(cx: &mut TestAppContext, p: &Entity<TerminalPanel>) -> Frame {
    cx.read(|cx| p.read(cx).session_for_test().expect("세션").frame(true))
}

fn wait_cond(cx: &mut TestAppContext, h: &Harness, p: &Entity<TerminalPanel>, what: &str, mut pred: impl FnMut(&Frame) -> bool) {
    let start = Instant::now();
    wait_until(cx, what, |cx| {
        frame(cx, h);
        let f = frame_of(cx, p);
        if pred(&f) {
            return true;
        }
        if start.elapsed() > Duration::from_secs(20) {
            panic!("시간 초과: {what}\n--- 화면 ---\n{}", f.text());
        }
        false
    });
}

fn send_line(cx: &mut TestAppContext, p: &Entity<TerminalPanel>, line: &str) {
    cx.read(|cx| {
        let s = p.read(cx).session_for_test().expect("세션");
        s.send_text(line);
        s.send_bytes(vec![b'\r']);
    });
}

fn focus_terminal(cx: &mut TestAppContext, h: &Harness, p: &Entity<TerminalPanel>) {
    cx.update_window(h.window, |_, window, cx| {
        let f = p.read(cx).focus_handle().clone();
        window.focus(&f, cx);
    })
    .unwrap();
    frame(cx, h);
}

/// 줄 비교용: 경로 글을 소문자·`/`로(Windows 셸은 드라이브 글자 대소문자를 바꿔 보일 수 있다).
fn norm(s: &str) -> String {
    s.trim().trim_end_matches(['\\', '/']).replace('\\', "/").to_lowercase()
}

/// 도구 창이 열리면 셸이 뜨고 `echo` 출력이 화면 격자에 나오며, 시작 폴더는 지금 문서가 있는 폴더다.
#[gpui::test]
fn terminal_opens_in_the_document_folder_and_echoes(cx: &mut TestAppContext) {
    let h = start_terminal_app(cx, |_| {});
    let p = panel(cx);
    assert_eq!(cx.read(|cx| p.read(cx).count()), 0, "보이기 전에는 셸을 띄우지 않는다");
    let doc = save_to(cx, &h, "term.md", "# 터미널\n");
    let p = open_terminal(cx, &h);
    send_line(cx, &p, "echo lumi-md-echo");
    wait_cond(cx, &h, &p, "명령 줄과 출력 줄", |f| f.text().lines().filter(|l| l.contains("lumi-md-echo")).count() >= 2);
    let fr = frame_of(cx, &p);
    assert!(fr.cols >= 2 && fr.rows >= 1);
    // 시작 폴더 = 문서 폴더
    // 셸은 실제 경로를 보일 수 있다(맥 임시 폴더 `/var/…` → `pwd` 는 `/private/var/…`) — 표기와 실제 경로 둘 다 맞는 답
    let parent = doc.parent().unwrap();
    let real = std::fs::canonicalize(parent).map(|r| r.display().to_string().trim_start_matches(r"\\?\").to_string()).unwrap_or_default();
    let dirs = [norm(&parent.display().to_string()), norm(&real)];
    send_line(cx, &p, if cfg!(windows) { "cd" } else { "pwd" });
    wait_cond(cx, &h, &p, "시작 폴더", |f| f.text().lines().any(|l| dirs.contains(&norm(l))));
}

/// 터미널을 다시 열 때 지금 문서 폴더로 맞춘다: 같은 폴더면 그대로, 다른 폴더의 문서면 그 폴더에서 새 터미널(폴더마다 하나).
#[gpui::test]
fn reopening_the_terminal_follows_the_document_folder(cx: &mut TestAppContext) {
    let h = start_terminal_app(cx, |_| {});
    let _a = save_to(cx, &h, "a.md", "# a
");
    let p = open_terminal(cx, &h);
    assert_eq!(cx.read(|cx| p.read(cx).pane_count_for_test()), 1);
    // 닫았다 같은 폴더 문서로 다시 열기 = 그대로 하나
    run_command(cx, &h, "view.terminal");
    frame(cx, &h);
    run_command(cx, &h, "view.terminal");
    frame(cx, &h);
    frame(cx, &h);
    assert_eq!(cx.read(|cx| p.read(cx).pane_count_for_test()), 1, "같은 폴더면 새로 만들지 않는다");
    // 다른 폴더의 문서를 열고 다시 열면 그 폴더에서 새 터미널
    let other = h.work().join("다른 폴더");
    std::fs::create_dir_all(&other).unwrap();
    let b = other.join("b.md");
    std::fs::write(&b, "# b
").unwrap();
    let area = area(cx);
    cx.update_window(h.window, |_, window, cx| area.update(cx, |a, cx| a.open_paths(vec![b.clone()], window, cx))).unwrap();
    settle(cx, &h);
    run_command(cx, &h, "view.terminal");
    frame(cx, &h);
    run_command(cx, &h, "view.terminal");
    frame(cx, &h);
    wait_until(cx, "새 터미널", |cx| cx.read(|cx| p.read(cx).pane_count_for_test()) == 2);
    assert_eq!(cx.read(|cx| p.read(cx).active_for_test()), 1, "새 터미널이 고른 상태");
}

/// 키는 모두 셸로 간다. MDStudio 의 Alt+숫자(제목)·Ctrl+B(굵게)·Ctrl+Shift+T(표 편집)도 셸로 가고, 통과 키
/// (Ctrl+Shift+` = 새 터미널, Ctrl+` = 토글)만 앱으로 간다. Ctrl+C 는 셸에서 실행 중인 명령을 끊는다.
#[gpui::test]
fn terminal_keys_go_to_the_shell_except_the_pass_through_list(cx: &mut TestAppContext) {
    let h = start_terminal_app(cx, |_| {});
    set_text(cx, &h, "abc", 0..3);
    let before = text(cx);
    let p = open_terminal(cx, &h);
    focus_terminal(cx, &h, &p);
    let stack = context_stack_text(cx, &h);
    assert!(stack.contains(lumi_terminal_view::TERMINAL_CONTEXT), "초점이 터미널에 있다: {stack}");

    for key in ["alt-1", "ctrl-b", "secondary-shift-t"] {
        let acts = press(cx, &h, key);
        assert!(acts.is_empty(), "{key}: 터미널 안에서 앱 단축키가 새면 안 된다: {acts:?}");
        press(cx, &h, "escape");
    }
    assert_eq!(text(cx), before, "문서가 바뀌지 않았다");

    let (slow, interrupted) = if cfg!(windows) { ("ping -n 40 127.0.0.1", "^C") } else { ("sleep 40", "^C") };
    send_line(cx, &p, slow);
    wait_cond(cx, &h, &p, "느린 명령 시작", |f| {
        if cfg!(windows) { f.text().lines().filter(|l| l.contains("127.0.0.1")).count() >= 2 } else { f.text().contains("sleep 40") }
    });
    press(cx, &h, "ctrl-c");
    wait_cond(cx, &h, &p, "Ctrl+C 중단", |f| f.text().contains(interrupted));

    // 통과 키: Ctrl+Shift+` = 새 터미널
    let acts = press(cx, &h, "secondary-shift-`");
    assert!(acts.iter().any(|a| a.contains("NewTerminal")), "Ctrl+Shift+` 는 앱 명령이다: {acts:?}");
    wait_until(cx, "두 번째 터미널", |cx| cx.read(|cx| p.read(cx).count() == 2));
    // Ctrl+` = 터미널 닫기(토글), 초점은 편집기로
    focus_terminal(cx, &h, &p);
    let acts = press(cx, &h, "secondary-`");
    assert!(acts.iter().any(|a| a.contains("ToggleToolTab")), "Ctrl+` 는 앱 명령이다: {acts:?}");
    settle(cx, &h);
    assert!(!cx.read(|cx| lumi_shell::dock::is_shown(cx, TERMINAL_TAB)), "토글로 닫혔다");
}

fn context_stack_text(cx: &mut TestAppContext, h: &Harness) -> String {
    cx.update_window(h.window, |_, window, _| window.context_stack()).unwrap().iter().map(|c| format!("{c:?}")).collect::<Vec<_>>().join(" > ")
}

/// `LUMI_DOC`은 켠 때만, 지금 문서 경로 하나. 끄면(기본) 없다.
#[gpui::test]
fn terminal_document_env_is_off_by_default(cx: &mut TestAppContext) {
    let h = start_terminal_app(cx, |_| {});
    let doc = save_to(cx, &h, "env.md", "x\n");
    let p = open_terminal(cx, &h);
    let cmd = if cfg!(windows) { "if defined LUMI_DOC (echo doc=[%LUMI_DOC%]) else (echo doc=none)" } else { "echo doc=[${LUMI_DOC:-none}]" };
    send_line(cx, &p, cmd);
    wait_cond(cx, &h, &p, "끔 결과", |f| f.text().lines().any(|l| l.trim() == "doc=none" || l.trim() == "doc=[none]"));
    cx.update(|cx| lumi_shell::update_app_prefs::<Prefs>(cx, |p| p.terminal.document_env = true));
    run_command(cx, &h, "terminal.new");
    wait_until(cx, "두 번째 터미널", |cx| cx.read(|cx| p.read(cx).count() == 2 && p.read(cx).session_for_test().is_some()));
    send_line(cx, &p, cmd);
    let want = format!("doc=[{}]", norm(&doc.display().to_string()));
    wait_cond(cx, &h, &p, "켬 결과", |f| f.text().lines().any(|l| norm(l) == want));
}

/// 터미널을 닫으면 세션이 버려지고(남은 참조 없음) 셸 프로세스가 끝난다(엔진의 Job 객체가 자식 트리를 끝낸다).
#[gpui::test]
fn terminal_close_ends_the_shell_process(cx: &mut TestAppContext) {
    let h = start_terminal_app(cx, |_| {});
    let p = open_terminal(cx, &h);
    let session = cx.read(|cx| p.read(cx).session_for_test().unwrap());
    let pid = session.pid().expect("셸 PID");
    assert!(process_alive(pid), "셸이 돈다");
    assert_eq!(std::rc::Rc::strong_count(&session), 2);
    cx.update(|cx| p.update(cx, |p, cx| p.close(0, cx)));
    frame(cx, &h);
    assert_eq!(std::rc::Rc::strong_count(&session), 1, "닫은 뒤 패널이 세션을 쥐고 있다");
    drop(session);
    let start = Instant::now();
    while process_alive(pid) {
        assert!(start.elapsed() < Duration::from_secs(15), "닫은 뒤에도 셸 {pid}이 남았다");
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn process_alive(pid: u32) -> bool {
    if cfg!(windows) {
        let out = std::process::Command::new("tasklist").args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"]).output().unwrap();
        String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\""))
    } else {
        std::process::Command::new("kill").args(["-0", &pid.to_string()]).status().is_ok_and(|s| s.success())
    }
}

/// 설정 「터미널」 쪽: 없는 셸·범위 밖 값은 오류, 맞는 값은 `[terminal]`에 들어간다. 보기 > 도구 창에 터미널 항목이 있다.
#[gpui::test]
fn terminal_settings_page_and_menu(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update_window(h.window, |_, window, cx| crate::ext::settings_ui::open_page(crate::ext::settings_ui::Page::Terminal, window, cx)).unwrap();
    frame(cx, &h);
    let page = cx.update_window(h.window, |_, window, cx| cx.new(|cx| crate::terminal::TerminalPage::new(window, cx))).unwrap();
    cx.update(|cx| {
        page.update(cx, |pg, cx| {
            pg.type_for_test("shell", "nonexistent-shell-xyz", cx);
            pg.type_for_test("scrollback", "3", cx);
            pg.type_for_test("font", "200", cx);
        })
    });
    assert_eq!(cx.read(|cx| page.read(cx).error_count_for_test()), 3);
    cx.update(|cx| {
        page.update(cx, |pg, cx| {
            pg.type_for_test("shell", test_shell(), cx);
            pg.type_for_test("scrollback", "8000", cx);
            pg.type_for_test("font", "15", cx);
        })
    });
    assert_eq!(cx.read(|cx| page.read(cx).error_count_for_test()), 0);
    let t = cx.read(|cx| lumi_shell::app_prefs::<Prefs>(cx).unwrap().terminal.clone());
    assert_eq!((t.shell.as_str(), t.scrollback, t.font_size), (test_shell(), 8000, 15.0));
    close_dialog(cx, &h);
    let reg = cx.read(|cx| lumi_shell::ActionRegistry::global(cx).menu_item_title("view.terminal", lumi_i18n::global()));
    assert!(reg.starts_with("터미널"), "{reg}");
}
