//! 6차 A: 편집기 나누기 손잡이(실제 마우스 끌기), 설정 「네트워크」·프록시 적용, Everything 키 이주([find] → [files]),
//! 크래시 알림·동의, 확대 상한, MCP 연결 칸.

use super::*;
use gpui::VisualTestContext;

fn prefs(cx: &mut TestAppContext) -> Prefs {
    cx.read(|cx| lumi_shell::app_prefs::<Prefs>(cx).cloned().unwrap_or_default())
}

fn handle_bounds(cx: &mut TestAppContext, h: &Harness, selector: &'static str) -> Option<gpui::Bounds<gpui::Pixels>> {
    frame(cx, h);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.debug_bounds(selector)
}

/// 편집기 나누기는 단축키·메뉴 명령으로만 한다: 우상단 끌기 손잡이는 없다(2026-11-06 제거).
#[gpui::test]
fn split_has_no_drag_handle_and_commands_split(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor"); // 문서 나누기는 편집기 단독 보기에서만
    set_text(cx, &h, "가
나
다
", 0..0);
    assert!(handle_bounds(cx, &h, "md-split-handle-top").is_none() && handle_bounds(cx, &h, "md-split-handle-right").is_none(), "끌기 손잡이 없음");
    run_command(cx, &h, "view.split_down");
    frame(cx, &h);
    let t = active_tab(cx);
    let (active, primary) = cx.read(|cx| (t.read(cx).editor().clone(), t.read(cx).primary_editor().clone()));
    assert_ne!(active, primary, "명령으로 나뉘었다");
    run_command(cx, &h, "view.unsplit");
}

/// 설정 「네트워크」 쪽이 열리고, 프록시 설정이 `lumi-rest` 프로세스 프록시로 걸린다(암호는 설정 파일에 없음).
#[gpui::test]
fn network_page_and_proxy_applied(cx: &mut TestAppContext) {
    let h = start(cx);
    assert_eq!(prefs(cx).system.network.proxy, crate::system_prefs::ProxyChoice::System, "원본 기본");
    cx.update_window(h.window, |_, window, cx| crate::ext::settings_ui::open_page(crate::ext::settings_ui::Page::Network, window, cx)).unwrap();
    settle(cx, &h);
    assert!(dialog_open(cx, &h));
    cx.update(|cx| {
        lumi_shell::update_app_prefs::<Prefs>(cx, |p| {
            p.system.network.proxy = crate::system_prefs::ProxyChoice::Manual;
            p.system.network.address = "proxy.example:3128".into();
            p.system.network.bypass = "<local>".into();
        });
        crate::system_prefs::apply_network(cx);
    });
    let got = lumi_rest::process_proxy().expect("프로세스 프록시");
    assert_eq!((got.mode, got.address.as_str(), got.bypass.as_str()), (lumi_rest::ProxyMode::Manual, "proxy.example:3128", "<local>"));
    // 틀린 주소는 프록시 없이(사설 주소 검사는 그대로)
    cx.update(|cx| {
        lumi_shell::update_app_prefs::<Prefs>(cx, |p| p.system.network.address = "socks5://x".into());
        crate::system_prefs::apply_network(cx);
    });
    assert_eq!(lumi_rest::process_proxy().unwrap().mode, lumi_rest::ProxyMode::Direct);
    close_dialog(cx, &h);
    lumi_rest::set_process_proxy(None);
}

/// Everything 설정 키: 옛 `[find] everything` 을 읽고, 바꾸면 SQLStudio 와 같은 `[files] everything` 에 쓰고 옛 키를 지운다.
#[gpui::test]
fn everything_key_migrates_to_files(cx: &mut TestAppContext) {
    use crate::ext::ext_prefs::{EverythingIndex, everything_index, set_everything_index};
    let _h = start_with(cx, |p| p.ext.find.everything = Some(EverythingIndex::Auto));
    assert_eq!(cx.read(everything_index), EverythingIndex::Auto, "옛 키를 읽는다");
    cx.update(|cx| set_everything_index(cx, EverythingIndex::Off));
    let p = prefs(cx);
    assert_eq!((p.files.everything, p.ext.find.everything), (Some(EverythingIndex::Off), None));
}

/// 지난 실행의 미니덤프: 묻기(기본)면 동의 대화상자, [계속 남기기](Enter)면 남기기로. 알린 파일은 다시 알리지 않는다.
#[gpui::test]
fn crash_dump_asks_for_consent_once(cx: &mut TestAppContext) {
    let h = start(cx);
    let dir = h.dir.path().join("crash");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("minidump-20261104-090000.000-42.dmp"), b"MDMP").unwrap();
    cx.update_window(h.window, |_, window, cx| crate::system_prefs::notify_previous_in(&dir, window, cx)).unwrap();
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "동의 대화상자");
    press(cx, &h, "enter");
    settle(cx, &h);
    assert_eq!(prefs(cx).system.crash.minidumps, crate::system_prefs::MinidumpChoice::On);
    assert!(!dialog_open(cx, &h));
    cx.update_window(h.window, |_, window, cx| crate::system_prefs::notify_previous_in(&dir, window, cx)).unwrap();
    settle(cx, &h);
    assert!(!dialog_open(cx, &h), "한 번 알린 덤프는 다시 묻지 않는다");
}

/// 업데이트 뒤 「새 기능」 알림: 버전이 올라간 첫 시작에만 하나 뜨고, 같은 버전으로 다시 시작하면 뜨지 않는다.
#[gpui::test]
fn whats_new_notice_appears_once_after_an_update(cx: &mut TestAppContext) {
    let h = start(cx);
    let notes = |cx: &mut TestAppContext| cx.update_window(h.window, |_, window, cx| gpui_kit::component::WindowExt::notifications(window, cx).len()).unwrap();
    let dir = h.dir.path().join("whats-new");
    let before = notes(cx);
    let history = "## 1.0.1\n- 표 칸 접힘 수정\n\n## 1.0.0\n- 첫 출시\n";
    for (version, expect) in [("1.0.0", false), ("1.0.1", true), ("1.0.1", false)] {
        let shown = notes(cx);
        if crate::whats_new::check_in(&dir, version) == crate::whats_new::Decision::Updated {
            cx.update_window(h.window, |_, window, cx| crate::whats_new::show(version, history, window, cx)).unwrap();
        }
        settle(cx, &h);
        assert_eq!(notes(cx) > shown, expect, "{version}");
    }
    assert_eq!(notes(cx), before + 1, "알림은 한 번만");
}

/// 확대 상한: 150% 면 보기 › 확대를 여러 번 눌러도 150% 를 넘지 않는다.
#[gpui::test]
fn zoom_limit_caps_zoom_in(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(|cx| lumi_shell::update_shell_prefs(cx, |p| p.appearance.zoom_max_percent = 150));
    for _ in 0..20 {
        run_command(cx, &h, "view.zoom_in");
    }
    // 확대는 편집기 글꼴에만 적용된다(MDStudio) — 비율도 편집기 글꼴 기준
    let pct = cx.read(|cx| lumi_shell::zoom_state(cx).0);
    assert!((140..=150).contains(&pct), "{pct}");
    run_command(cx, &h, "view.zoom_reset");
}

/// MCP 쪽 연결 칸: 토큰을 누르기 전에는 가린다(그리기에서 키 저장소를 읽지 않는다), 앱 조각을 복사할 수 있다. 스토어 판.
#[gpui::test]
fn mcp_connect_rows_render_masked(cx: &mut TestAppContext) {
    mcp_connect_rows(cx, false);
}

/// 같은 칸, zip 판: [등록]이 있다.
#[gpui::test]
fn mcp_connect_rows_have_register_in_zip_build(cx: &mut TestAppContext) {
    mcp_connect_rows(cx, true);
}

fn mcp_connect_rows(cx: &mut TestAppContext, zip: bool) {
    let _mode = crate::package::set_desktop_integration_for_test(zip);
    let h = start(cx);
    cx.update_window(h.window, |_, window, cx| crate::ext::settings_ui::open_page(crate::ext::settings_ui::Page::Mcp, window, cx)).unwrap();
    settle(cx, &h);
    assert!(dialog_open(cx, &h));
    let shown = cx.read(|cx| crate::mcp_connect::shown_for_test(cx));
    assert!(shown.is_none(), "처음은 가림");
    // 앱마다 [복사]는 늘 있고, [등록]은 패키지 밖(zip) 판에만 있다(스토어 판은 다른 앱의 설정 파일을 고치지 않는다)
    let mut vis = gpui::VisualTestContext::from_window(h.window, cx);
    // 주요 에이전트 넷: Claude Desktop · Claude Code · Codex · Gemini CLI(Gemini 는 어느 빌드에도 [등록] 없음)
    for id in ["mdsys-mcp-copy-desktop", "mdsys-mcp-copy-0", "mdsys-mcp-copy-2", "mdsys-mcp-copy-1"] {
        assert!(vis.debug_bounds(id).is_some(), "{id}");
    }
    assert!(vis.debug_bounds("mdsys-mcp-register-1").is_none());
    for id in ["mdsys-mcp-claude-desktop", "mdsys-mcp-register-0", "mdsys-mcp-register-2"] {
        assert_eq!(vis.debug_bounds(id).is_some(), zip, "{id}");
    }
    close_dialog(cx, &h);
}
