//! 설치된 AI CLI 자동 연결(2026-11-20 사용자 — 「기본으로 설치되어있는 cli를 찾아서 있으면 넣어줘」): 시작 때 배경에서 실행 파일 자리만
//! 찾고(`ai_providers::startup_scan`), 사용자가 제공자를 고른 적이 없으면 Claude Code → Codex → Gemini CLI 차례로 기본에 넣는다.
//! 모든 시험은 가짜 찾기·가짜 키 상태를 쓴다(`StartupProbeForTest`) — 이 PC 에 설치된 실제 CLI·키 저장소를 보지 않고 실행하지도 않는다.

use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::ext::ai_providers::{self, AUTO_NOTES, InstalledCli, STARTUP_PROBE, StartupProbeForTest};
use md_studio_ai::preset::{AiPreset, AiSettings, Work};

/// 가짜 찾기: `found` 를 돌려주고 불린 횟수를 센다. 키 상태는 `keys`(프리셋 → 있음).
struct Fake {
    found: Arc<Mutex<BTreeSet<AiPreset>>>,
    keys: Arc<Mutex<BTreeMap<AiPreset, bool>>>,
    calls: Arc<AtomicUsize>,
}

impl Fake {
    fn new(found: &[AiPreset]) -> Self {
        let f = Self {
            found: Arc::new(Mutex::new(found.iter().copied().collect())),
            keys: Arc::new(Mutex::new(AiPreset::HTTP.iter().map(|p| (*p, false)).collect())),
            calls: Arc::new(AtomicUsize::new(0)),
        };
        let (found, keys, calls) = (f.found.clone(), f.keys.clone(), f.calls.clone());
        let probe = StartupProbeForTest {
            find: Arc::new(move || {
                calls.fetch_add(1, Ordering::SeqCst);
                found.lock().unwrap().clone()
            }),
            keys: Some(Arc::new(move || keys.lock().unwrap().clone())),
        };
        STARTUP_PROBE.with(|p| *p.borrow_mut() = Some(probe));
        AUTO_NOTES.with(|n| n.borrow_mut().clear());
        f
    }

    fn set_found(&self, found: &[AiPreset]) {
        *self.found.lock().unwrap() = found.iter().copied().collect();
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        STARTUP_PROBE.with(|p| *p.borrow_mut() = None);
    }
}

/// 다시 시작한 것처럼 찾기를 한 번 더(시작 찾기 결과를 비우고).
fn rescan(cx: &mut TestAppContext, h: &Harness) {
    cx.update(|cx| {
        cx.set_global(InstalledCli(None));
        ai_providers::startup_scan(cx);
    });
    frame(cx, h);
}

fn ai(cx: &mut TestAppContext) -> AiSettings {
    cx.read(|cx| ai_providers::settings(cx))
}

fn notes() -> Vec<String> {
    AUTO_NOTES.with(|n| n.borrow().clone())
}

fn reset_ai(cx: &mut TestAppContext, h: &Harness) {
    cx.update(|cx| crate::ext::ext_prefs::update_ext(cx, |e| e.ai = AiSettings::default()));
    AUTO_NOTES.with(|n| n.borrow_mut().clear());
    frame(cx, h);
}

fn has(cx: &mut TestAppContext, h: &Harness, sel: &'static str) -> bool {
    gpui::VisualTestContext::from_window(h.window, cx).debug_bounds(sel).is_some()
}

/// 찾은 결과별 기본 고르기(없음/Claude/Codex/Gemini/여럿)와 알림 한 번. 찾기는 `startup_scan` 호출 안에서 돌지 않는다(배경 일감 —
/// 주 스레드는 결과를 기다리지 않는다): 호출 직후에는 아직 불리지 않았고, 일감이 돈 뒤에 한 번 불린다.
#[gpui::test]
fn startup_scan_picks_the_installed_cli_by_priority(cx: &mut TestAppContext) {
    let fake = Fake::new(&[]);
    let h = start(cx);
    assert_eq!(fake.calls.load(Ordering::SeqCst), 1, "시작 때 한 번 찾는다");
    assert_eq!((ai(cx).preset, ai(cx).auto_preset), (None, false), "없음 — 아무것도 고르지 않는다");
    assert!(notes().is_empty());

    // 주 스레드를 막지 않는다: 부르는 자리에서는 찾지 않고, 배경 일감이 끝난 뒤에야 결과가 들어온다
    fake.set_found(&[AiPreset::ClaudeCli]);
    cx.update(|cx| {
        cx.set_global(InstalledCli(None));
        ai_providers::startup_scan(cx);
        assert_eq!(fake.calls.load(Ordering::SeqCst), 1, "startup_scan 호출 안에서는 찾기를 부르지 않는다");
        assert_eq!(ai_providers::settings(cx).preset, None, "결과는 아직");
    });
    frame(cx, &h);
    assert_eq!(fake.calls.load(Ordering::SeqCst), 2);
    assert_eq!((ai(cx).preset, ai(cx).auto_preset), (Some(AiPreset::ClaudeCli), true));
    assert_eq!(notes().len(), 1, "알림 한 번");
    assert!(notes()[0].contains("Claude Code CLI"), "{:?}", notes());
    // 다음 시작에도 같은 CLI 면 다시 알리지 않는다
    rescan(cx, &h);
    assert_eq!(notes().len(), 1, "같은 CLI — 알림 없음");

    for (found, want) in [
        (&[AiPreset::CodexCli][..], AiPreset::CodexCli),
        (&[AiPreset::GeminiCli][..], AiPreset::GeminiCli),
        (&[AiPreset::GeminiCli, AiPreset::CodexCli, AiPreset::ClaudeCli][..], AiPreset::ClaudeCli),
        (&[AiPreset::GeminiCli, AiPreset::CodexCli][..], AiPreset::CodexCli),
    ] {
        reset_ai(cx, &h);
        fake.set_found(found);
        rescan(cx, &h);
        assert_eq!((ai(cx).preset, ai(cx).auto_preset), (Some(want), true), "{found:?}");
        assert_eq!(cx.read(|cx| ai_providers::settings(cx).resolve(Work::Chat).preset), want, "채팅이 그 CLI 로 간다");
        assert_eq!(notes().len(), 1, "{found:?}");
    }
}

/// 사용자가 고른 기본·키를 넣은 HTTP 제공자는 건드리지 않는다. 자동으로 고른 뒤 사용자가 고르면 그 뒤로는 바꾸지 않는다.
#[gpui::test]
fn user_choice_and_stored_keys_are_kept(cx: &mut TestAppContext) {
    let fake = Fake::new(&[AiPreset::ClaudeCli]);
    let h = start_with(cx, |p| p.ext.ai.set_default(AiPreset::OpenAi));
    assert_eq!((ai(cx).preset, ai(cx).auto_preset), (Some(AiPreset::OpenAi), false), "사용자가 고른 기본 그대로");
    assert!(notes().is_empty());

    // 키를 넣은 HTTP 제공자가 있으면 고른 적이 없어도 그대로
    reset_ai(cx, &h);
    fake.keys.lock().unwrap().insert(AiPreset::Gemini, true);
    rescan(cx, &h);
    assert_eq!(ai(cx).preset, None, "키가 있으면 CLI 로 바꾸지 않는다");
    assert!(notes().is_empty());
    fake.keys.lock().unwrap().insert(AiPreset::Gemini, false);

    // 자동 선택 → 사용자가 채팅 머리 메뉴(set_default)로 다른 것을 고름 → CLI 가 사라져도 그대로
    rescan(cx, &h);
    assert_eq!(ai(cx).preset, Some(AiPreset::ClaudeCli));
    cx.update(|cx| crate::ext::ext_prefs::update_ext(cx, |e| e.ai.set_default(AiPreset::CodexCli)));
    assert!(!ai(cx).auto_preset, "사용자가 고르면 자동 표시가 꺼진다");
    fake.set_found(&[]);
    rescan(cx, &h);
    assert_eq!((ai(cx).preset, ai(cx).auto_preset), (Some(AiPreset::CodexCli), false), "사용자 선택 보존");
}

/// 자동으로 고른 CLI 가 사라지면 다음 CLI 로, 하나도 없으면 빈 상태로 돌아가 [AI 설정] 버튼과 설치·키 안내를 보인다(모델 칩도 「AI 설정 필요」).
/// 찾으면 버튼은 사라지고 칩은 「제품」 이름이 된다.
#[gpui::test]
fn removed_cli_falls_back_and_empty_state_offers_settings(cx: &mut TestAppContext) {
    let fake = Fake::new(&[]);
    let h = start(cx);
    show_ai_chat(cx, &h);
    // 없음 + 키 없음: 빈 상태에 [AI 설정] 버튼, 안내는 「CLI 설치 또는 API 키」
    assert!(cx.read(|cx| ai_providers::chat_needs_setup(cx) && ai_providers::nothing_installed(cx)));
    assert!(has(cx, &h, "md-ai-empty"), "빈 상태");
    assert!(has(cx, &h, "md-ai-empty-settings"), "[AI 설정] 버튼");

    fake.set_found(&[AiPreset::ClaudeCli, AiPreset::GeminiCli]);
    rescan(cx, &h);
    assert_eq!(ai(cx).preset, Some(AiPreset::ClaudeCli));
    assert!(!cx.read(ai_providers::chat_needs_setup));
    assert!(!has(cx, &h, "md-ai-empty-settings"), "쓸 수 있으면 버튼 없음");

    // Claude Code 를 지웠다 → Gemini CLI 로(알림 다시)
    fake.set_found(&[AiPreset::GeminiCli]);
    rescan(cx, &h);
    assert_eq!((ai(cx).preset, ai(cx).auto_preset), (Some(AiPreset::GeminiCli), true));
    assert_eq!(notes().len(), 2);

    // 다 지웠다 → 기본을 비우고 빈 상태로(버튼 다시)
    fake.set_found(&[]);
    rescan(cx, &h);
    assert_eq!((ai(cx).preset, ai(cx).auto_preset), (None, false));
    assert!(has(cx, &h, "md-ai-empty-settings"), "[AI 설정] 버튼 다시");

    // 고른 제공자만 못 쓰는 경우(키를 넣은 다른 제공자는 있음)에도 버튼
    fake.keys.lock().unwrap().insert(AiPreset::OpenAi, true);
    rescan(cx, &h);
    assert!(cx.read(|cx| ai_providers::chat_needs_setup(cx) && !ai_providers::nothing_installed(cx)), "Anthropic 키 없음 — 다른 키는 있음");
    assert!(has(cx, &h, "md-ai-empty-settings"));
}

/// 시작 찾기는 실행 파일 자리만 본다: 내용이 빈 `codex.cmd`(실행하면 아무 일도 하지 않는 파일)도 「있음」 — 프로세스를 띄우지 않는다.
#[test]
fn startup_finder_only_checks_files() {
    let dir = tempfile::tempdir().unwrap();
    let name = if cfg!(windows) { "codex.cmd" } else { "codex" };
    std::fs::write(dir.path().join(name), "").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(dir.path().join(name), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let found = ai_providers::find_installed(&[dir.path().to_path_buf()]);
    assert_eq!(found.into_iter().collect::<Vec<_>>(), vec![AiPreset::CodexCli]);
    assert!(ai_providers::find_installed(&[]).is_empty());
}

/// 설정 > AI 의 [다시 찾기](자세한 감지 — 가짜 Codex CLI, `--version`·도움말만 답하는 대본)가 끝나면 그 결과로도 자동 연결한다
/// (설치 뒤 다시 시작하지 않아도). 설정 쪽에는 「자동으로 선택했습니다」 안내.
#[gpui::test]
fn detect_again_connects_a_newly_installed_cli(cx: &mut TestAppContext) {
    use lumi_ai::cli::CliDialect;
    use lumi_ai::cli::fake::{FakeCli, write_fake};
    let _fake = Fake::new(&[]);
    let bin = tempfile::tempdir().unwrap();
    write_fake(bin.path(), CliDialect::Codex, &FakeCli { version: Some("0.200.0".into()), help: "Usage: codex exec [OPTIONS]\n".into(), ..Default::default() }).unwrap();
    let h = start(cx);
    assert_eq!(ai(cx).preset, None);
    cx.update(|cx| {
        cx.set_global(lumi_ai_ui::cli::CliSearchDirs(vec![bin.path().to_path_buf()]));
        ai_providers::detect_cli(cx);
    });
    wait_until(cx, "가짜 Codex 감지", |cx| cx.read(|cx| lumi_ai_ui::cli::is_loaded(cx) && !lumi_ai_ui::cli::is_detecting(cx)));
    frame(cx, &h);
    assert_eq!((ai(cx).preset, ai(cx).auto_preset), (Some(AiPreset::CodexCli), true));
    assert_eq!(notes().len(), 1);
    crate::load_catalogs().unwrap();
    let hint = lumi_i18n::t!("aiprov.auto.hint", name = "Codex CLI");
    assert!(hint.contains("Codex CLI") && !hint.starts_with("aiprov"), "{hint}");
}
