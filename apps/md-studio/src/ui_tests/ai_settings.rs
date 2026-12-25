//! 설정 > AI 쪽이 공용 제공자 목록(`lumi_ai_ui::settings`)으로 그려지는지(docs/77 12절): 모델 열·키 상태·자동 감지 구분선·
//! 작업별 제공자 드롭다운, 저장 방식은 즉시 저장.

use super::*;
use lumi_ai_ui::settings::{AiSettingsHost, RosterEntry, SaveMode};

/// 등록 목록은 HTTP 제공자 5개 → 구분선 → CLI 3개(Claude Code·Codex·Gemini)이고, 줄마다 모델·상태가 있다. 이 화면은 입력하는 즉시 저장한다.
#[gpui::test]
fn ai_page_uses_the_shared_provider_list(cx: &mut TestAppContext) {
    let h = start(cx);
    let page = cx.update_window(h.window, |_, window, cx| cx.new(|cx| crate::ext::ai_providers::AiPage::new(window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| page.read(cx).save_mode()), SaveMode::Immediate);
    let entries = cx.read(|cx| page.read(cx).roster(cx));
    assert_eq!(entries.len(), 5 + 1 + 3, "HTTP 5 + 구분선 + CLI 3");
    assert!(matches!(entries[5], RosterEntry::Separator(_)), "자동 감지 구분선은 HTTP 와 CLI 사이");
    let rows: Vec<_> = entries.iter().filter_map(|e| if let RosterEntry::Row(r) = e { Some(r) } else { None }).collect();
    assert_eq!(rows.len(), 8);
    assert_eq!(rows.iter().skip(5).map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Claude Code CLI", "Codex CLI", "Gemini CLI"]);
    assert!(rows.iter().take(5).all(|r| !r.model.is_empty() || r.name.contains("호환")), "HTTP 줄에는 모델 열이 채워진다(로컬 서버 제외)");
    assert_eq!(rows.iter().filter(|r| r.badge.as_deref() == Some(&lumi_ai_ui::settings::default_badge())).count(), 1, "기본 배지는 한 줄");
    assert_eq!(rows.iter().filter(|r| r.selected).count(), 1, "편집 중인 줄은 하나");
}

/// gemini-cli 0.68.0 `gemini --help` 의 옵션 줄(일부).
const GEMINI_HELP: &str = "Usage: gemini [options] [command]\n  gemini mcp  Manage MCP servers\n  -m, --model  Model  [string]\n  -p, --prompt  headless  [string]\n      --skip-trust  Trust the current workspace for this session.\n      --allowed-mcp-server-names  Allowed MCP server names  [array]\n  -o, --output-format  The format of the CLI output.  [string] [choices: \"text\", \"json\", \"stream-json\"]\n";

/// Gemini CLI(가짜 `gemini`): 감지되면 등록 목록에 판과 함께 「설치됨」으로 보이고, 채팅 머리·작업별 목록에서 고를 수 있으며,
/// 기본으로 고르면 채팅이 그 CLI 로 간다(`-p "" --output-format stream-json`, 답은 stream-json 조각).
#[gpui::test]
fn gemini_cli_preset_is_listed_and_usable(cx: &mut TestAppContext) {
    use lumi_ai::cli::CliDialect;
    use lumi_ai::cli::fake::{FakeCli, gemini_stream_answer, read_log, write_fake};
    use md_studio_ai::preset::{AiPreset, Work};
    let bin = tempfile::tempdir().unwrap();
    write_fake(
        bin.path(),
        CliDialect::Gemini,
        &FakeCli { version: Some("0.68.0".into()), help: GEMINI_HELP.into(), output: gemini_stream_answer("gemini-test", "제미나이 가짜 답입니다"), ..Default::default() },
    )
    .unwrap();
    let h = start(cx);
    // 이 PC 의 실제 CLI 대신 가짜 폴더만 찾는다(Claude·Codex 는 없음)
    cx.update(|cx| {
        cx.set_global(lumi_ai_ui::cli::CliSearchDirs(vec![bin.path().to_path_buf()]));
        crate::ext::ai_providers::detect_cli(cx);
    });
    wait_until(cx, "Gemini CLI 감지", |cx| cx.read(|cx| lumi_ai_ui::cli::is_loaded(cx) && !lumi_ai_ui::cli::is_detecting(cx)));
    cx.read(|cx| {
        let s = crate::ext::ai_providers::settings(cx);
        assert!(lumi_ai_ui::cli::ready(cx, AiPreset::GeminiCli));
        assert!(crate::ext::ai_providers::usable(AiPreset::GeminiCli, &s, cx), "고를 수 있다");
        assert!(!crate::ext::ai_providers::usable(AiPreset::ClaudeCli, &s, cx), "없는 CLI 는 흐리다");
        assert!(crate::ext::ai_providers::status_text(AiPreset::GeminiCli, &s, cx).contains("0.68.0"));
        assert!(lumi_ai_ui::cli::tooltip(cx, AiPreset::GeminiCli).contains("0.68.0"));
    });
    let page = cx.update_window(h.window, |_, window, cx| cx.new(|cx| crate::ext::ai_providers::AiPage::new(window, cx))).unwrap();
    cx.run_until_parked();
    let rows: Vec<_> = cx.read(|cx| page.read(cx).roster(cx)).into_iter().filter_map(|e| if let RosterEntry::Row(r) = e { Some(r) } else { None }).collect();
    let gemini = rows.iter().find(|r| r.name == "Gemini CLI").expect("Gemini CLI 줄");
    assert!(gemini.status.contains("0.68.0") && gemini.badge.is_some(), "설치됨 · 판 + 추천 배지: {:?} {:?}", gemini.status, gemini.badge);
    // 채팅 머리 빠른 전환과 같은 길로 기본을 바꾸고(전송 고지는 이미 받은 것으로) 채팅을 보낸다
    cx.update(|cx| {
        crate::ext::ext_prefs::update_ext(cx, |e| {
            e.ai.set_default(AiPreset::GeminiCli);
            e.ai.cli_consent.push(AiPreset::GeminiCli);
        })
    });
    assert_eq!(cx.read(|cx| crate::ext::ai_providers::settings(cx).resolve(Work::Chat).preset), AiPreset::GeminiCli);
    show_ai_chat(cx, &h);
    let panel = cx.read(|cx| cx.try_global::<crate::ext::ai_chat::ChatHandle>().and_then(|h| h.0.upgrade())).expect("AI 채팅 도구 창");
    let input = cx.read(|cx| panel.read(cx).input_for_test());
    cx.update_window(h.window, |_, window, cx| input.update(cx, |s, cx| s.set_value("안녕", window, cx))).unwrap();
    frame(cx, &h);
    let b = gpui::VisualTestContext::from_window(h.window, cx).debug_bounds("md-ai-send").expect("보내기 버튼");
    {
        let mut v = gpui::VisualTestContext::from_window(h.window, cx);
        v.simulate_mouse_move(b.center(), None, gpui::Modifiers::none());
        v.simulate_mouse_down(b.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
        v.simulate_mouse_up(b.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
    }
    wait_until(cx, "Gemini CLI 답", |cx| {
        cx.read(|cx| {
            let (running, cards) = panel.read(cx).cards_for_test();
            !running && cards.last().is_some_and(|c| !c.0 && (c.1.contains("제미나이") || c.2.is_some()))
        })
    });
    let (_, cards) = cx.read(|cx| panel.read(cx).cards_for_test());
    let last = cards.last().unwrap();
    assert_eq!((last.1.as_str(), &last.2), ("제미나이 가짜 답입니다", &None), "답 카드");
    let args = read_log(bin.path(), "args.txt");
    // 빈 프롬프트 인자: Windows 가짜(.cmd `echo %*`)는 따옴표째, 유닉스 가짜(`echo "$@"`)는 빈 낱말(공백 둘)로 적는다
    let empty_prompt = if cfg!(windows) { "-p \"\"" } else { "-p  -" };
    assert!(args.trim_start().starts_with(empty_prompt) && args.contains("stream-json"), "{args}");
}
