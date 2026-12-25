//! Microsoft Store 정책 7.20 보강(AI 쪽): 부적절한 응답 신고(11.16)·HTTP 제공자 첫 전송 고지와 철회(10.5.2)·
//! 저장된 AI 키 모두 삭제(10.2.7).

use std::cell::Cell;

use super::*;
use crate::ext::ai_providers;
use crate::ext::ext_prefs::update_ext;
use md_studio_ai::preset::{AiPreset, Work};

fn chat_panel(cx: &mut TestAppContext) -> Entity<crate::ext::ai_chat::ChatPanel> {
    cx.read(|cx| cx.try_global::<crate::ext::ai_chat::ChatHandle>().and_then(|h| h.0.upgrade())).expect("AI 채팅 도구 창")
}

fn bounds_of(cx: &mut TestAppContext, h: &Harness, selector: &'static str) -> Option<gpui::Bounds<gpui::Pixels>> {
    frame(cx, h);
    gpui::VisualTestContext::from_window(h.window, cx).debug_bounds(selector)
}

fn click_on(cx: &mut TestAppContext, h: &Harness, selector: &'static str) {
    let b = bounds_of(cx, h, selector).unwrap_or_else(|| panic!("화면에 없다: {selector}"));
    let mut v = gpui::VisualTestContext::from_window(h.window, cx);
    v.simulate_mouse_move(b.center(), None, gpui::Modifiers::none());
    v.simulate_mouse_down(b.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
    v.simulate_mouse_up(b.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
    cx.run_until_parked();
    frame(cx, h);
}

/// 설정 쪽 아래에 있는 버튼이 창 안에 들어오게 패널을 굴린다(설정 > AI 쪽은 길어 맨 아래가 창 밖이다).
fn scroll_into_view(cx: &mut TestAppContext, h: &Harness, selector: &'static str) {
    let mut last = None;
    for _ in 0..30 {
        let b = bounds_of(cx, h, selector).unwrap_or_else(|| panic!("화면에 없다: {selector}"));
        let vp = cx.update_window(h.window, |_, window, _| window.viewport_size()).unwrap();
        // 창 가운데쯤까지(대화상자 아래 단추 띠에 가리지 않게), 더 굴러가지 않으면 거기가 끝
        if (b.bottom() < vp.height / 2. && b.top() > gpui::px(0.)) || last == Some(b.top()) {
            return;
        }
        last = Some(b.top());
        let at = gpui::point(b.center().x, vp.height / 2.);
        gpui::VisualTestContext::from_window(h.window, cx).simulate_event(gpui::ScrollWheelEvent {
            position: at,
            delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(-200.))),
            modifiers: gpui::Modifiers::none(),
            ..Default::default()
        });
        cx.run_until_parked();
    }
    panic!("창 안으로 굴리지 못했다: {selector}");
}

fn notes(cx: &mut TestAppContext, h: &Harness) -> usize {
    cx.update_window(h.window, |_, window, cx| gpui_kit::component::WindowExt::notifications(window, cx).len()).unwrap()
}

/// 파괴 확인 대화상자의 [예]: 2단계 확인이라 첫 누르기는 무장, 다시 누르면 실행.
fn confirm_yes(cx: &mut TestAppContext, h: &Harness) {
    wait_until(cx, "확인 대화상자", |cx| bounds_of(cx, h, "destructive-ok").is_some());
    click_on(cx, h, "destructive-ok");
    click_on(cx, h, "destructive-ok");
    settle(cx, h);
}

/// 답 카드 머리에만 [부적절한 응답 신고]가 있고(질문 카드에는 없다), 누르면 지원 페이지를 바깥 주소 관문으로 열며
/// "응답을 복사해 붙여 달라"는 알림 하나를 띄운다. 설정에는 아무것도 적지 않는다. AI 편집 미리보기 창에도 같은 버튼이 있다.
#[gpui::test]
fn report_button_is_on_answer_cards_and_opens_the_support_page(cx: &mut TestAppContext) {
    let h = start(cx);
    show_ai_chat(cx, &h);
    let panel = chat_panel(cx);
    cx.update(|cx| panel.update(cx, |p, cx| p.push_chat_for_test("질문입니다", "신고할 답입니다", cx)));
    frame(cx, &h);
    assert!(bounds_of(cx, &h, "md-ai-user-copy-0").is_some(), "질문 카드가 그려졌다");
    assert!(bounds_of(cx, &h, "md-ai-ans-report-1").is_some(), "답 카드에 신고 버튼");
    assert!(bounds_of(cx, &h, "md-ai-ans-report-0").is_none() && bounds_of(cx, &h, "md-ai-user-report-0").is_none(), "질문 카드에는 없다");
    let before_ai = cx.read(|cx| ai_providers::settings(cx));
    let before_notes = notes(cx, &h);
    click_on(cx, &h, "md-ai-ans-report-1");
    assert_eq!(cx.opened_url().as_deref(), Some(crate::ext::help::SUPPORT_URL), "지원 페이지");
    assert_eq!(notes(cx, &h), before_notes + 1, "복사해 붙여 달라는 알림");
    assert_eq!(cx.read(|cx| ai_providers::settings(cx)), before_ai, "설정에 적지 않는다");
    assert_eq!(cx.read(|cx| panel.read(cx).cards_for_test().1.len()), 2, "아무것도 보내지 않았다");

    // AI 편집 미리보기 창(답을 다 받은 뒤): 왼쪽 아래 같은 버튼
    cx.update_window(h.window, |_, window, cx| {
        crate::ext::ai_ui::open_ready_preview(md_studio_ai::prompt::EditTask::Summarize, 0..0, String::new(), String::new(), "AI 답".into(), window, cx)
    })
    .unwrap();
    settle(cx, &h);
    assert!(dialog_open(cx, &h));
    click_on(cx, &h, "ai-edit-report");
    assert_eq!(notes(cx, &h), before_notes + 2, "편집 미리보기에서도 신고");
    assert!(dialog_open(cx, &h), "신고는 미리보기 창을 닫지 않는다");
    close_dialog(cx, &h);
}

/// HTTP 제공자 첫 전송 고지: 처음 보낼 때 [동의하고 보내기]·[취소] 카드. [취소]는 아무것도 보내지 않고 입력을 남긴다.
/// 동의는 (제공자, 호스트)마다 설정에 적고 다음부터 묻지 않는다. 로컬 서버(127.0.0.1)는 묻지 않는다.
#[gpui::test]
fn http_provider_asks_once_before_sending(cx: &mut TestAppContext) {
    let h = start(cx);
    // 사용자 지정(OpenAI 호환) 바깥 주소: 키가 없어 보낸 뒤 '키 없음'으로 끝난다(네트워크에 닿지 않는다)
    cx.update(|cx| {
        update_ext(cx, |e| {
            e.ai.set_default(AiPreset::OpenAiCompatible);
            e.ai.set_endpoint(AiPreset::OpenAiCompatible, |ep| ep.base_url = "https://ai.example.com/v1".into());
        })
    });
    assert_eq!(ai_providers::destination_label(AiPreset::OpenAiCompatible, "https://ai.example.com/v1"), "ai.example.com", "사용자 지정은 호스트");
    assert_eq!(ai_providers::destination_label(AiPreset::Anthropic, AiPreset::Anthropic.default_base_url()), AiPreset::Anthropic.product(), "기본 주소면 제공자 이름");
    show_ai_chat(cx, &h);
    let panel = chat_panel(cx);
    let input = cx.read(|cx| panel.read(cx).input_for_test());
    cx.update_window(h.window, |_, window, cx| input.update(cx, |s, cx| s.set_value("안녕", window, cx))).unwrap();
    click_on(cx, &h, "md-ai-send");
    wait_until(cx, "전송 고지", |cx| bounds_of(cx, &h, "ai-http-consent-send").is_some());
    // [취소]: 보내지 않고 입력은 그대로, 동의도 적지 않는다
    click_on(cx, &h, "ai-http-consent-cancel");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
    assert_eq!(cx.read(|cx| panel.read(cx).cards_for_test().1.len()), 0, "보내지 않았다");
    assert_eq!(cx.read(|cx| input.read(cx).value().to_string()), "안녕", "입력이 남는다");
    assert!(cx.read(|cx| ai_providers::settings(cx).http_consent.is_empty()));
    // [동의하고 보내기]: 동의를 적고 보낸다
    click_on(cx, &h, "md-ai-send");
    wait_until(cx, "전송 고지 다시", |cx| bounds_of(cx, &h, "ai-http-consent-send").is_some());
    click_on(cx, &h, "ai-http-consent-send");
    wait_until(cx, "보냄(키 없음으로 끝남)", |cx| {
        cx.read(|cx| {
            let (running, cards) = panel.read(cx).cards_for_test();
            !running && cards.len() == 2
        })
    });
    assert_eq!(cx.read(|cx| ai_providers::settings(cx).http_consent.clone()), vec!["openai_compatible@ai.example.com".to_string()]);
    // 다음부터는 묻지 않는다
    let went = std::rc::Rc::new(Cell::new(false));
    let w = went.clone();
    cx.update_window(h.window, |_, window, cx| ai_providers::with_consent(Work::Chat, window, cx, move |_, _| w.set(true))).unwrap();
    settle(cx, &h);
    assert!(went.get() && !dialog_open(cx, &h), "동의한 곳은 바로 보낸다");
    // 주소(호스트)를 바꾸면 다시 묻는다
    cx.update(|cx| update_ext(cx, |e| e.ai.set_endpoint(AiPreset::OpenAiCompatible, |ep| ep.base_url = "https://other.example.org/v1".into())));
    let went = std::rc::Rc::new(Cell::new(false));
    let w = went.clone();
    cx.update_window(h.window, |_, window, cx| ai_providers::with_consent(Work::Chat, window, cx, move |_, _| w.set(true))).unwrap();
    settle(cx, &h);
    assert!(!went.get() && bounds_of(cx, &h, "ai-http-consent-send").is_some(), "다른 호스트는 다시 묻는다");
    click_on(cx, &h, "ai-http-consent-cancel");
    settle(cx, &h);
    assert!(!went.get(), "취소하면 보내지 않는다");
    // 로컬 서버는 묻지 않는다
    cx.update(|cx| update_ext(cx, |e| e.ai.set_endpoint(AiPreset::OpenAiCompatible, |ep| ep.base_url = "http://127.0.0.1:11434/v1".into())));
    let went = std::rc::Rc::new(Cell::new(false));
    let w = went.clone();
    cx.update_window(h.window, |_, window, cx| ai_providers::with_consent(Work::Chat, window, cx, move |_, _| w.set(true))).unwrap();
    settle(cx, &h);
    assert!(went.get() && !dialog_open(cx, &h), "로컬 서버는 고지 없이");
}

/// 설정 > AI > [전송 동의 초기화]: 확인 대화상자 뒤 CLI·HTTP 동의 기록과 이번 실행 동안의 CLI 동의를 모두 지운다.
#[gpui::test]
fn consent_reset_clears_cli_and_http_consent(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(|cx| {
        update_ext(cx, |e| {
            e.ai.cli_consent.push(AiPreset::CodexCli);
            e.ai.note_http_consent(AiPreset::Anthropic, AiPreset::Anthropic.default_base_url());
        });
        lumi_ai_ui::cli::note_session_consent(cx, AiPreset::ClaudeCli);
    });
    run_command(cx, &h, "ai.settings");
    settle(cx, &h);
    // [아니요]면 그대로
    scroll_into_view(cx, &h, "aiprov-consent-reset");
    click_on(cx, &h, "aiprov-consent-reset");
    wait_until(cx, "확인 대화상자", |cx| bounds_of(cx, &h, "destructive-cancel").is_some());
    click_on(cx, &h, "destructive-cancel");
    settle(cx, &h);
    assert_eq!(cx.read(|cx| ai_providers::settings(cx).http_consent.len()), 1, "아니요는 지우지 않는다");
    let before = notes(cx, &h);
    click_on(cx, &h, "aiprov-consent-reset");
    confirm_yes(cx, &h);
    cx.read(|cx| {
        let s = ai_providers::settings(cx);
        assert!(s.cli_consent.is_empty() && s.http_consent.is_empty(), "설정의 동의 기록을 지웠다");
        assert!(!lumi_ai_ui::cli::session_consented(cx, AiPreset::ClaudeCli), "이번 실행 동안의 CLI 동의도");
        assert!(!s.http_consented(AiPreset::Anthropic, AiPreset::Anthropic.default_base_url()));
    });
    assert_eq!(notes(cx, &h), before + 1, "초기화했다는 알림");
}

/// 설정 > AI > [저장된 키·토큰 모두 삭제]: 확인 뒤 이 앱이 아는 항목 — AI 키(`ai:<프리셋>`)·MCP 연결 토큰·설치된 플러그인이
/// 머리에 적은 비밀값 — 만 지우고, 같은 서비스의 다른 이름(설치되지 않은 플러그인 이름 꼴 포함)은 남는다. 키 상태 표시가 곧바로
/// 「키 없음」이 된다. (시험의 키 저장소 서비스는 `MDStudio-uitest`.)
#[gpui::test]
fn delete_all_keys_removes_only_the_app_ai_keys(cx: &mut TestAppContext) {
    use crate::ext::mcp_ui::TOKEN_ACCOUNT;
    use crate::ext::secrets;
    const OTHER: &str = "uitest:not-an-ai-key";
    const GONE_PLUGIN: &str = "script:uitest-not-installed:token";
    let accounts = secrets::ai_key_accounts();
    assert_eq!(accounts.len(), AiPreset::EVERY.len());
    assert!(accounts.iter().all(|a| a.starts_with("ai:")), "AI 키 이름만: {accounts:?}");
    let h = start(cx);
    // 설치된 플러그인 하나(비밀값 `token` 을 머리에 적었다)
    let root = tempfile::tempdir().unwrap();
    let plugin = root.path().join("secret-user.js");
    std::fs::write(&plugin, "/**
 * @name 비밀 쓰는 플러그인
 * @network api.example.com
 * @secret token 접속 토큰
 */
sc.operation('run', async () => {});
").unwrap();
    let plugin_account = md_studio_scripts::load_manifest(&plugin).unwrap().secret_account("token");
    let folder = root.path().display().to_string();
    cx.update(|cx| update_ext(cx, move |e| e.scripts.folder = folder.clone()));
    let known = cx.read(ai_providers::app_secret_accounts);
    assert!(known.contains(&TOKEN_ACCOUNT.to_string()) && known.contains(&plugin_account), "MCP 토큰·플러그인 비밀값도 안다: {known:?}");
    assert!(known.contains(&crate::system_prefs::PROXY_PASSWORD_ACCOUNT.to_string()), "프록시 암호도 안다: {known:?}");
    assert!(!known.iter().any(|a| a == OTHER || a == GONE_PLUGIN), "모르는 이름은 짐작하지 않는다");
    // 다른 시험이 쓰던 MCP 토큰은 끝나고 되돌린다
    let old_token = secrets::get(TOKEN_ACCOUNT).unwrap();
    secrets::set(AiPreset::Anthropic.secret_account(), "sk-ant-uitest-1").unwrap();
    secrets::set(AiPreset::OpenAi.secret_account(), "sk-uitest-2").unwrap();
    secrets::set(TOKEN_ACCOUNT, "uitest-mcp-token-0123456789abcdef0123456789").unwrap();
    secrets::set(&plugin_account, "plugin-secret").unwrap();
    secrets::set(OTHER, "keep").unwrap();
    secrets::set(GONE_PLUGIN, "keep-too").unwrap();
    run_command(cx, &h, "ai.settings");
    settle(cx, &h);
    wait_until(cx, "키 상태 읽기", |cx| cx.read(|cx| ai_providers::has_key(AiPreset::Anthropic, cx) == Some(true)));
    let before = notes(cx, &h);
    scroll_into_view(cx, &h, "aiprov-keys-clear");
    click_on(cx, &h, "aiprov-keys-clear");
    confirm_yes(cx, &h);
    let after = (
        secrets::get(AiPreset::Anthropic.secret_account()).unwrap(),
        secrets::get(AiPreset::OpenAi.secret_account()).unwrap(),
        secrets::get(TOKEN_ACCOUNT).unwrap(),
        secrets::get(&plugin_account).unwrap(),
        secrets::get(OTHER).unwrap(),
        secrets::get(GONE_PLUGIN).unwrap(),
    );
    // 뒷정리(검사가 실패해도 남지 않게 먼저)
    let _ = secrets::delete(OTHER);
    let _ = secrets::delete(GONE_PLUGIN);
    if let Some(t) = &old_token {
        let _ = secrets::set(TOKEN_ACCOUNT, t);
    }
    assert_eq!((after.0, after.1), (None, None), "AI 키");
    assert_eq!(after.2, None, "MCP 연결 토큰");
    assert_eq!(after.3, None, "설치된 플러그인의 비밀값");
    assert_eq!(after.4.as_deref(), Some("keep"), "이 앱이 모르는 이름은 건드리지 않는다");
    assert_eq!(after.5.as_deref(), Some("keep-too"), "설치되지 않은 플러그인 이름은 짐작하지 않는다");
    cx.read(|cx| {
        let s = ai_providers::settings(cx);
        assert_eq!(ai_providers::has_key(AiPreset::Anthropic, cx), Some(false));
        assert_eq!(ai_providers::has_key(AiPreset::OpenAi, cx), Some(false));
        assert_eq!(ai_providers::status_text(AiPreset::Anthropic, &s, cx), lumi_i18n::t!("aiprov.status.no_key"), "키 상태가 바로 바뀐다");
    });
    assert_eq!(notes(cx, &h), before + 1, "지웠다는 알림(MCP 서버는 꺼져 있어 다시 열지 않는다)");
    assert!(!cx.read(crate::ext::mcp_ui::is_on));
    // 다시 누르면 지울 것이 없다고 알린다(MCP 토큰을 되돌렸으면 그것 하나를 다시 지운다 — 다시 되돌린다)
    let old_token = secrets::get(TOKEN_ACCOUNT).unwrap();
    click_on(cx, &h, "aiprov-keys-clear");
    confirm_yes(cx, &h);
    if let Some(t) = &old_token {
        let _ = secrets::set(TOKEN_ACCOUNT, t);
    }
    assert_eq!(notes(cx, &h), before + 2);
    wait_until(cx, "키 상태 다시 읽기", |cx| cx.read(|cx| ai_providers::has_key(AiPreset::Anthropic, cx) == Some(false)));
}
