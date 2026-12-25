//! AI 제공자 여러 개 등록·프리셋(SQLStudio 'AI 제공자 등록'의 MDStudio 판). 순수 규칙은 `md_studio_ai::preset`.
//!
//! - 설정 > AI 쪽([`AiPage`]): 프리셋 8개(CLI 셋: Claude Code·Codex·Gemini) 등록 목록(키 등록됨/없음/키 없이 사용/설치됨/설치 안 됨, 기본 배지) → 고른 프리셋의
//!   주소·모델·effort·키([키 저장], OS 키 저장소 `ai:<프리셋>`)·[기본으로 쓰기]·[연결 시험], 작업별 (프리셋, 모델)(편집·채팅),
//!   공통 한도(최대 토큰·에이전트 글자 한도·CLI 시간 제한), [로컬 서버 안내...].
//! - 제공자 만들기([`build`]): HTTP 는 키 저장소에서 키를 읽어 `lumi_ai::build_provider`, CLI 는 `lumi_ai::cli`(감지·전송 고지).
//!   CLI 전송 고지는 처음 보낼 때 한 번([`with_consent`], 처음 초점 [취소]·Enter 로 보내지 않음, '다시 묻지 않기').
//!   HTTP 제공자도 (제공자, 호스트)마다 처음 한 번 고지한다(로컬 서버 제외, `[ai] http_consent`). 설정 > AI > 개인정보의
//!   [전송 동의 초기화]가 CLI·HTTP 동의를 모두 지우고, [저장된 키·토큰 모두 삭제]가 키 저장소의 AI 키·MCP 토큰·플러그인 비밀값을 지운다.
//! - 키 값은 화면에 보이지 않는다(있음·없음만). 키를 모델·주소 칸에 붙여 넣으면 저장하지 않고 알린다.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _,
    button::Button,
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputEvent, InputState},
    notification::Notification,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_ai::Provider;
use lumi_ai::cli::{CliOptions, CliProvider};
use lumi_ai_ui::cli as ui_cli;
use lumi_ai_ui::settings::{self as ai_settings, AiSettingsHost, KeyRowStatus, ProviderRow, RosterEntry, SaveMode, Tone};
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, LabelWidth};
use md_studio_ai::preset::{AiPreset, AiSettings, AutoPick, PresetDefaults as _, Resolved, Work};

use crate::ext::ext_prefs::{ext, update_ext};

/// 지금 AI 설정.
pub(crate) fn settings(cx: &App) -> AiSettings {
    ext(cx).ai
}

// ── 키 상태·CLI 감지(전역, 백그라운드로 채운다) ─────────────────────

/// 프리셋마다 키가 저장돼 있는가(값은 읽어도 쥐지 않는다 — 있음만).
#[derive(Default)]
pub(crate) struct KeyStates(BTreeMap<AiPreset, bool>);
impl Global for KeyStates {}

/// 키 저장소에서 HTTP 프리셋 다섯의 키가 있는지 읽는다(값은 쥐지 않는다). 배경 스레드에서 부른다 — Windows 자격 증명 관리자
/// 읽기는 항목마다 수 ms 지만 Linux Secret Service 는 처음 잠금 해제를 기다릴 수 있다.
fn read_key_states() -> BTreeMap<AiPreset, bool> {
    AiPreset::HTTP.iter().map(|p| (*p, crate::ext::secrets::get(p.secret_account()).ok().flatten().is_some_and(|k| !k.is_empty()))).collect()
}

/// 키 상태를 다시 읽는다(키 저장소는 느릴 수 있어 백그라운드).
pub(crate) fn refresh_keys(cx: &mut App) {
    let task = cx.background_spawn(async move { read_key_states() });
    cx.spawn(async move |cx| {
        let map = task.await;
        let _ = cx.update(|cx| {
            cx.set_global(KeyStates(map));
            cx.refresh_windows();
        });
    })
    .detach();
}

pub(crate) fn has_key(p: AiPreset, cx: &App) -> Option<bool> {
    cx.try_global::<KeyStates>().and_then(|k| k.0.get(&p).copied())
}

/// CLI 를 (다시) 찾는다. `--version`·도움말만 실행한다(결과는 공용 [`lumi_ai_ui::cli::CliRoster`], Gemini CLI 포함).
/// 끝나면 그 결과(쓸 수 있음·확인 못 함)로 자동 연결을 다시 맞춘다([`reconcile_auto`] — 사용자가 고른 값은 건드리지 않는다).
pub(crate) fn detect_cli(cx: &mut App) {
    // 시험에서도 실제 감지를 한다(이 앱의 시험은 감지 결과를 그대로 본다)
    let Some(dirs) = ui_cli::search_dirs(cx, false) else { return };
    ui_cli::start_detection(dirs, cx, |cx| {
        // 시험 빌드는 가짜 검색 폴더(`CliSearchDirs`)로 감지한 결과로만 자동 연결한다(이 PC 에 설치된 CLI 가 다른 시험의 설정을 바꾸지 않게)
        if cfg!(test) && !cx.has_global::<ui_cli::CliSearchDirs>() {
            return;
        }
        let found: BTreeSet<AiPreset> = AiPreset::CLI
            .iter()
            .copied()
            .filter(|p| ui_cli::detection(cx, *p).is_some_and(|d| d.ready().is_some() || d.unchecked()))
            .collect();
        cx.set_global(InstalledCli(Some(found.clone())));
        reconcile_auto(&found, keys_known(cx), cx);
    });
}

// ── 시작 때 설치된 CLI 찾기·자동 연결 ─────────────────────

/// 시작 때 찾은 CLI(실행 파일이 있는 것만 — 프로세스를 띄우지 않는다). 아직 찾기 전이면 `None`.
/// 자세한 감지(`--version`·도움말, [`detect_cli`])가 끝나면 그 결과로 바뀐다.
#[derive(Default)]
pub(crate) struct InstalledCli(pub Option<BTreeSet<AiPreset>>);
impl Global for InstalledCli {}

fn installed_cli(cx: &App) -> Option<&BTreeSet<AiPreset>> {
    cx.try_global::<InstalledCli>().and_then(|i| i.0.as_ref())
}

/// 실행 파일 자리만 본다: 검색 경로(PATH + 흔한 설치 폴더 + `~/.codex/packages/*/releases/*/bin` 폴더 이름)에서 `claude`·`codex`·`gemini`
/// 파일이 있는지(`lumi_ai::cli::find_program` — 파일 상태 확인뿐, 실행·로그인 확인·모델 호출 없음). CLI 설정 파일은 열지 않는다.
pub(crate) fn find_installed(dirs: &[std::path::PathBuf]) -> BTreeSet<AiPreset> {
    AiPreset::CLI.iter().copied().filter(|p| p.cli_program().is_some_and(|name| lumi_ai::cli::find_program(name, dirs).is_some())).collect()
}

/// 시작 때 배경에서 하는 찾기(시험은 [`StartupProbeForTest`] 로 바꾼다 — 실제 CLI·키 저장소를 보지 않게).
type FindFn = Arc<dyn Fn() -> BTreeSet<AiPreset> + Send + Sync>;
type KeysFn = Arc<dyn Fn() -> BTreeMap<AiPreset, bool> + Send + Sync>;

/// 시험: 시작 때 찾기·키 읽기를 가짜로(앱 스레드마다 — 병렬 시험이 섞이지 않게). 넣지 않으면 시험 빌드는 CLI 를 찾지 않고(빈 결과)
/// 키는 시험용 키 저장소 서비스(`MDStudio-uitest`)를 읽는다.
#[cfg(test)]
#[derive(Clone)]
pub(crate) struct StartupProbeForTest {
    pub find: FindFn,
    pub keys: Option<KeysFn>,
}

#[cfg(test)]
thread_local! {
    pub(crate) static STARTUP_PROBE: std::cell::RefCell<Option<StartupProbeForTest>> = const { std::cell::RefCell::new(None) };
    /// 시험: 띄운 자동 연결 알림 글.
    pub(crate) static AUTO_NOTES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn startup_probe() -> (FindFn, KeysFn) {
    #[cfg(test)]
    {
        let probe = STARTUP_PROBE.with(|p| p.borrow().clone());
        let find: FindFn = probe.as_ref().map(|p| p.find.clone()).unwrap_or_else(|| Arc::new(BTreeSet::new));
        let keys: KeysFn = probe.and_then(|p| p.keys).unwrap_or_else(|| Arc::new(read_key_states));
        (find, keys)
    }
    #[cfg(not(test))]
    {
        (Arc::new(|| find_installed(&lumi_ai::cli::default_search_dirs())), Arc::new(read_key_states))
    }
}

/// 시작 때 한 번(주 창을 연 뒤): 배경 스레드에서 설치된 CLI 를 찾고(파일 확인만) 키 상태를 읽은 뒤, 사용자가 제공자를 고른 적이 없으면
/// 찾은 CLI 를 기본으로 넣는다([`reconcile_auto`]). 주 스레드는 기다리지 않는다.
pub(crate) fn startup_scan(cx: &mut App) {
    let (find, keys) = startup_probe();
    let task = cx.background_spawn(async move {
        let started = std::time::Instant::now();
        let found = find();
        let keys = keys();
        (found, keys, started.elapsed())
    });
    cx.spawn(async move |cx| {
        let (found, keys, took) = task.await;
        let _ = cx.update(|cx| {
            log::info!("AI startup scan: {} CLI found, {} keys, {} ms", found.len(), keys.values().filter(|k| **k).count(), took.as_millis());
            // 그 사이 자세한 감지가 먼저 끝났으면 그 결과가 더 정확하다
            if installed_cli(cx).is_none() {
                cx.set_global(InstalledCli(Some(found.clone())));
            }
            let any_key = keys.values().any(|k| *k);
            cx.set_global(KeyStates(keys));
            let found = installed_cli(cx).cloned().unwrap_or(found);
            reconcile_auto(&found, Some(any_key), cx);
            cx.refresh_windows();
        });
    })
    .detach();
}

/// 키 상태를 읽었으면 「키가 하나라도 있는가」, 아직이면 `None`.
fn keys_known(cx: &App) -> Option<bool> {
    cx.try_global::<KeyStates>().map(|k| k.0.values().any(|v| *v))
}

/// 찾은 CLI 로 자동 연결을 맞춘다(`md_studio_ai::preset::AiSettings::auto_pick`). 키 상태를 모르면(`None`) 아무것도 하지 않는다 —
/// 키를 넣어 둔 사용자를 CLI 로 바꾸지 않게. 새로 연결했으면 알림 한 번.
pub(crate) fn reconcile_auto(found: &BTreeSet<AiPreset>, any_key: Option<bool>, cx: &mut App) {
    let Some(any_key) = any_key else { return };
    let installed: Vec<AiPreset> = found.iter().copied().collect();
    let pick = settings(cx).auto_pick(&installed, any_key);
    match pick {
        AutoPick::Keep => {}
        AutoPick::Pick(p) => {
            log::info!("AI provider auto-selected: {}", p.key());
            update_ext(cx, move |e| {
                e.ai.apply_auto(pick);
            });
            let name = p.product().to_string();
            #[cfg(test)]
            AUTO_NOTES.with(|n| n.borrow_mut().push(t!("aiprov.auto.picked", name = name.clone())));
            crate::with_window(cx, move |window, cx| {
                window.push_notification(Notification::info(t!("aiprov.auto.picked", name = name)).id::<AutoPickedNote>(), cx);
            });
        }
        AutoPick::Clear => {
            log::info!("AI provider auto-selection cleared (CLI no longer found)");
            update_ext(cx, move |e| {
                e.ai.apply_auto(pick);
            });
        }
    }
}

/// 자동 연결 알림 id(겹쳐 쌓이지 않게).
struct AutoPickedNote;

/// 지금 채팅이 쓸 제공자를 **쓸 수 없다고 알고 있는가**(빈 상태 [AI 설정] 버튼·모델 칩): 설치 안 된 CLI, 키가 필요한데 없는 HTTP 제공자.
/// 아직 모르면(키 상태를 읽기 전) `false` — 깜빡이지 않게.
pub(crate) fn chat_needs_setup(cx: &App) -> bool {
    let s = settings(cx);
    let p = s.resolve(Work::Chat).preset;
    if p.is_cli() {
        return !usable(p, &s, cx);
    }
    p.requires_key(&s.endpoint(p).base_url) && has_key(p, cx) == Some(false)
}

/// 설치된 CLI 도, 저장된 키도 없다고 알고 있는가(빈 상태 안내 글을 고른다).
pub(crate) fn nothing_installed(cx: &App) -> bool {
    let no_cli = if ui_cli::is_loaded(cx) { AiPreset::CLI.iter().all(|p| !ui_cli::ready(cx, *p)) } else { installed_cli(cx).is_some_and(|f| f.is_empty()) };
    no_cli && keys_known(cx) == Some(false)
}

/// 고를 수 있는가(키 없는 HTTP·설치 안 된 CLI 는 아니다). 아직 모르면 고를 수 있다고 본다(보낼 때 알린다).
/// CLI 는 자세한 감지 결과 → 없으면 시작 때 찾은 결과(실행 파일 유무) → 그것도 없으면 모름.
pub(crate) fn usable(p: AiPreset, s: &AiSettings, cx: &App) -> bool {
    if p.is_cli() {
        if ui_cli::is_loaded(cx) {
            return ui_cli::ready(cx, p);
        }
        return installed_cli(cx).is_none_or(|f| f.contains(&p));
    }
    !p.requires_key(&s.endpoint(p).base_url) || has_key(p, cx) != Some(false)
}

/// 등록 목록에 보일 상태 글.
#[cfg(test)]
pub(crate) fn status_text(p: AiPreset, s: &AiSettings, cx: &App) -> String {
    if p.is_cli() {
        return ui_cli::badge_with_version(cx, p).0;
    }
    if !p.requires_key(&s.endpoint(p).base_url) {
        return t!("aiprov.status.no_key_needed");
    }
    match has_key(p, cx) {
        None => t!("aiprov.status.checking"),
        Some(true) => t!("aiprov.status.key"),
        Some(false) => t!("aiprov.status.no_key"),
    }
}

// ── 제공자 만들기 ─────────────────────────────────────

/// 에이전트 모드 조각(앱이 연 세션의 MCP 다리·주소·토큰과 도구 안내).
pub(crate) struct AgentParts {
    pub mcp: lumi_ai::cli::AgentMcp,
    pub note: String,
}

/// CLI 에이전트 모드에서 쓰는 MCP 서버 이름. 사용자 범위로 등록하는 서버 이름(`md_studio_mcp::connect::SERVER_NAME` = `mdstudio`)과
/// 겹치지 않게 따로 둔다 — 겹치면 CLI 가 사용자 등록(넓은 범위 토큰)을 세션 서버 대신 실을 수 있다(docs/93 M10).
pub(crate) const AGENT_SERVER: &str = "mdstudio-session";

fn config_for(r: &Resolved) -> lumi_ai::ProviderConfig {
    let kind = if r.preset == AiPreset::Anthropic { lumi_ai::ProviderKind::Anthropic } else { lumi_ai::ProviderKind::OpenAiCompatible };
    let mut c = lumi_ai::ProviderConfig::new(kind);
    c.base_url = r.base_url.clone();
    c.model = r.model.clone();
    c.max_tokens = r.max_tokens;
    c.effort = Some(r.effort.trim().to_string()).filter(|e| !e.is_empty());
    c
}

/// 작업에 쓸 제공자를 만든다. CLI 는 감지(아직이면 이 자리에서)와 전송 고지 확인이 있어야 한다([`with_consent`]).
pub(crate) fn build(work: Work, agent: Option<AgentParts>, cx: &App) -> Task<Result<Arc<dyn Provider>, String>> {
    // 시험: 채팅 패널이 설정의 제공자 대신 대본대로 답하는 제공자를 쓰게 한다(`ui_tests/chat_scenarios.rs`)
    #[cfg(test)]
    if let Some(p) = cx.try_global::<ProviderForTest>() {
        return Task::ready(Ok(p.0.clone()));
    }
    let s = settings(cx);
    let r = s.resolve(work);
    // HTTP 전송 고지를 받지 않은 곳으로는 만들지 않는다([`with_consent`] 를 거치지 않은 길이 있어도 보내지 않는다)
    if !r.preset.is_cli() && !s.http_consented(r.preset, &r.base_url) {
        return Task::ready(Err(t!("aiprov.http_consent.needed", name = destination_label(r.preset, &r.base_url))));
    }
    build_resolved(r, &s, agent, cx)
}

/// 시험이 끼우는 제공자([`build`] 가 설정 대신 이것을 돌려준다).
#[cfg(test)]
pub(crate) struct ProviderForTest(pub Arc<dyn Provider>);
#[cfg(test)]
impl gpui_kit::Global for ProviderForTest {}

/// 이미 고른 값으로 제공자를 만든다(연결 시험도 이 길).
pub(crate) fn build_resolved(r: Resolved, s: &AiSettings, agent: Option<AgentParts>, cx: &App) -> Task<Result<Arc<dyn Provider>, String>> {
    if let Some(d) = r.preset.cli_dialect() {
        let consented = s.cli_consented(r.preset) || ui_cli::session_consented(cx, r.preset);
        let known = ui_cli::detection(cx, r.preset);
        let timeout = if agent.is_some() { md_studio_mcp::agent::AGENT_LIFETIME } else { Duration::from_secs(s.cli_timeout_secs.clamp(10, 3600)) };
        // 쓰기를 허락한 대화: 쓰기 도구는 앱의 확인 창이 호출마다 지키므로 CLI 쪽 승인은 묻지 않게 한다(Codex 는 그러지 않으면 막는다).
        // Gemini CLI 는 머리 없는 모드에서 믿지 않은 MCP 서버의 도구를 모두 거절하므로 공용 층이 늘 이 서버만 믿게 한다(`lumi_ai::cli::gemini`).
        let approve_tools = agent.is_some() && crate::ext::ai_agent::write_allowed(cx);
        // 감지 전이면 이 자리에서(Gemini CLI 는 Node 로 떠 처음 실행이 느려 공용 제한이 더 길다)
        let probe = ui_cli::probe_timeout(r.preset).max(Duration::from_secs(8));
        return cx.background_spawn(async move {
            if !consented {
                return Err(t!("aiprov.cli.need_consent", name = r.preset.product()));
            }
            let det = match known {
                Some(d) => d,
                None => lumi_ai::cli::detect(d, &lumi_ai::cli::default_search_dirs(), probe),
            };
            let Some((path, plan)) = det.ready() else {
                return Err(t!("aiprov.cli.unavailable", name = r.preset.product()));
            };
            if agent.is_some() && !plan.mcp {
                return Err(t!("aiprov.agent.no_mcp", name = r.preset.product()));
            }
            let (mcp, note) = match agent {
                Some(a) => (Some(a.mcp), Some(a.note)),
                None => (None, None),
            };
            let provider = CliProvider::new(CliOptions {
                program: path.to_path_buf(),
                plan: plan.clone(),
                model: r.model.clone(),
                effort: Some(r.effort.clone()).filter(|e| !e.is_empty()),
                timeout,
                scrub: Some(Arc::new(|s: &str| lumi_diag::scrub(s))),
                agent: mcp,
            })
            .with_agent_profile(lumi_ai::cli::AgentProfile { server_name: AGENT_SERVER.into(), tools_note: note, approve_tools })
            // 에이전트 모드: CLI 자체 도구(셸·파일·웹)를 끄고 이 세션 서버만 싣는다(할 수 있는 CLI 만 — 권한 카드가 사실대로 적는다, docs/93 M10)
            .with_agent_lockdown(true);
            Ok(Arc::new(provider) as Arc<dyn Provider>)
        });
    }
    let mut config = config_for(&r);
    cx.background_spawn(async move {
        let key = crate::ext::secrets::get(r.preset.secret_account()).map_err(|e| t!("ai.key_store_error", error = e))?;
        if let Some(k) = key.filter(|k| !k.is_empty()) {
            config.api_key = Some(lumi_ai::ApiKey::new(k));
        } else if r.preset.requires_key(&r.base_url) {
            return Err(t!("aiprov.no_key", name = r.preset.product()));
        }
        lumi_ai::build_provider(config).map_err(|e| e.to_string())
    })
}

/// 처음 보낼 때 전송 고지를 받고 `go`(이미 받았거나 로컬 서버면 바로 `go`). CLI 는 CLI 고지, HTTP 는 제공자(호스트)별 고지.
pub(crate) fn with_consent(work: Work, window: &mut Window, cx: &mut App, go: impl FnOnce(&mut Window, &mut App) + 'static) {
    let s = settings(cx);
    let r = s.resolve(work);
    let p = r.preset;
    if !p.is_cli() {
        // 시험이 끼운 가짜 제공자는 아무 데도 보내지 않는다(그 시험들은 고지가 아니라 대화 흐름을 본다)
        #[cfg(test)]
        if cx.has_global::<ProviderForTest>() {
            go(window, cx);
            return;
        }
        if s.http_consented(p, &r.base_url) {
            go(window, cx);
        } else {
            ask_http_consent(p, r.base_url, window, cx, go);
        }
        return;
    }
    let asked = s.cli_consented(p) || ui_cli::session_consented(cx, p);
    if asked {
        go(window, cx);
        return;
    }
    if !ui_cli::is_loaded(cx) {
        detect_cli(cx);
    }
    ask_consent(p, window, cx, go);
}

/// 전송 고지(격리가 아니라 "어디로 가는지" 알림). 틀은 공용(`lumi_ai_ui::consent`): 처음 초점 [취소], Enter 로 보내지 않는다.
fn ask_consent(p: AiPreset, window: &mut Window, cx: &mut App, go: impl FnOnce(&mut Window, &mut App) + 'static) {
    let go = std::cell::RefCell::new(Some(go));
    let on_send = move |remember: bool, window: &mut Window, cx: &mut App| {
        if remember {
            update_ext(cx, move |e| {
                if !e.ai.cli_consent.contains(&p) {
                    e.ai.cli_consent.push(p);
                }
            });
        } else {
            ui_cli::note_session_consent(cx, p);
        }
        if let Some(f) = go.borrow_mut().take() {
            f(window, cx);
        }
    };
    lumi_ai_ui::consent::ask(p, "HelpAi", t!("aiprov.consent.hint"), window, cx, on_send);
}

/// 전송 고지에 보일 받는 곳 이름: 사용자 지정(OpenAI 호환)은 주소 호스트, 다른 제공자는 제품 이름(기본 주소가 아니면 호스트를 붙인다).
pub(crate) fn destination_label(p: AiPreset, base_url: &str) -> String {
    use md_studio_ai::preset::url_host;
    let host = url_host(base_url);
    if host.is_empty() {
        return p.product().to_string();
    }
    if p == AiPreset::OpenAiCompatible {
        return host;
    }
    if host == url_host(p.default_base_url()) { p.product().to_string() } else { format!("{} ({host})", p.product()) }
}

/// HTTP 제공자 전송 고지(10.5.2): 처음 보낼 때 받는 곳을 알리고 [동의하고 보내기]를 눌러야 보낸다. 틀은 공용 확인 카드
/// (`lumi_ai_ui::card` — 처음 초점 [취소], Enter 로 보내지 않음, 바깥 누르기로 닫히지 않음). 동의는 (제공자, 호스트)마다 설정에 적는다
/// (`[ai] http_consent`, CLI 의 `cli_consent` 와 같은 절). [취소]는 아무것도 보내지 않고 입력도 그대로 둔다(`go` 를 부르지 않는다).
fn ask_http_consent(p: AiPreset, base_url: String, window: &mut Window, cx: &mut App, go: impl FnOnce(&mut Window, &mut App) + 'static) {
    use lumi_ai_ui::card::{self, Card, CardItem};
    let label = destination_label(p, &base_url);
    let go = std::cell::RefCell::new(Some(go));
    let on_send = move |_: &[bool], window: &mut Window, cx: &mut App| {
        let url = base_url.clone();
        update_ext(cx, move |e| e.ai.note_http_consent(p, &url));
        if let Some(f) = go.borrow_mut().take() {
            f(window, cx);
        }
    };
    let card = Card::new("HelpAi", || t!("aiprov.http_consent.title"), "ai-http-consent-send", t!("aiprov.http_consent.send"), on_send)
        .cancel_id("ai-http-consent-cancel")
        .body(move |_, _| vec![CardItem::Text(t!("aiprov.http_consent.body", name = label.clone())), CardItem::Hint(t!("aiprov.http_consent.hint"))]);
    card::ask(card, window, cx);
}

/// [전송 동의 초기화]: 확인 뒤 CLI·HTTP 전송 동의 기록(설정)과 이번 실행 동안의 CLI 동의를 모두 지운다. 다음에 보낼 때 다시 묻는다.
fn reset_consents(window: &mut Window, cx: &mut App) {
    lumi_shell::confirm::open_destructive(
        "HelpAi",
        window,
        cx,
        |alert, _, _| alert.title(t!("aiprov.consent_reset.title")).description(t!("aiprov.consent_reset.desc")),
        || t!("aiprov.consent_reset").into(),
        |window, cx| {
            update_ext(cx, |e| e.ai.clear_consents());
            if cx.has_global::<ui_cli::CliRoster>() {
                cx.global_mut::<ui_cli::CliRoster>().session_consent.clear();
            }
            window.push_notification(Notification::success(t!("aiprov.consent_reset.done")), cx);
            cx.refresh_windows();
        },
    );
}

/// 이 앱이 키 저장소에 두는 계정 이름 가운데 **아는 것** 전부: AI 키(`ai:<프리셋>`) + MCP 연결 토큰(`mcp_ui::TOKEN_ACCOUNT`) + 프록시 암호 + (Windows 밖) 복구 사본 키 +
/// 지금 설치된 플러그인(기본·내 플러그인, 숨긴 것 포함)이 머리에 적은 비밀값(`script:<id>:<이름>`). 키 저장소는 목록을 주지 않으므로
/// 이름을 짐작하지 않는다 — 이미 지운 플러그인의 비밀값은 찾을 수 없다(지울 때 `delete_plugin` 이 함께 지운다).
pub(crate) fn app_secret_accounts(cx: &App) -> Vec<String> {
    let mut out: Vec<String> = crate::ext::secrets::ai_key_accounts().into_iter().map(str::to_string).collect();
    out.push(crate::ext::mcp_ui::TOKEN_ACCOUNT.to_string());
    out.push(crate::system_prefs::PROXY_PASSWORD_ACCOUNT.to_string());
    // macOS·Linux 는 복구 사본 봉인 키도 키 저장소에 둔다(Windows 는 DPAPI 라 없음)
    #[cfg(not(windows))]
    out.push(crate::recovery::seal::KEY_ACCOUNT.to_string());
    for e in crate::ext::scripts_ui::discover_raw(cx) {
        if let Ok(m) = &e.found.manifest {
            out.extend(m.secrets.iter().map(|s| m.secret_account(&s.name)));
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|a| seen.insert(a.clone()));
    out
}

/// [저장된 키·토큰 모두 삭제](10.2.7): 확인 뒤 OS 키 저장소에서 이 앱이 아는 항목([`app_secret_accounts`])을 지운다.
/// 키 상태(키 등록됨·키 없음)는 곧바로 「키 없음」으로 바꾸고, 저장소를 다시 읽어 맞춘다. MCP 서버가 켜져 있으면 「토큰 새로 만들기」와
/// 같은 길로 다시 연다(새 토큰 — 옛 토큰을 쥔 세션은 끊긴다, 연결한 AI 앱은 설정을 다시 복사해야 한다).
fn delete_all_keys(window: &mut Window, cx: &mut App) {
    lumi_shell::confirm::open_destructive(
        "HelpAi",
        window,
        cx,
        |alert, _, _| alert.title(t!("aiprov.keys_clear.title")).description(t!("aiprov.keys_clear.desc")),
        || t!("aiprov.keys_clear").into(),
        |window, cx| {
            let accounts = app_secret_accounts(cx);
            let result = crate::ext::secrets::delete_accounts(&accounts);
            cx.set_global(KeyStates(AiPreset::HTTP.iter().map(|p| (*p, false)).collect()));
            refresh_keys(cx);
            // 설정 > MCP 의 토큰 표시(가린 값·보인 값)는 다시 읽게 한다
            crate::mcp_connect::forget(cx);
            let restarted = crate::ext::mcp_ui::is_on(cx);
            if restarted {
                crate::ext::mcp_ui::restart(cx);
            }
            let note = match result {
                Ok(0) => Notification::info(t!("aiprov.keys_clear.none")),
                Ok(n) => Notification::success(t!("aiprov.keys_clear.done", count = n as i64)),
                Err(e) => Notification::error(t!("mdset.ai.key_error", error = e)),
            };
            window.push_notification(note, cx);
            if restarted {
                window.push_notification(Notification::info(t!("aiprov.keys_clear.mcp_restarted")), cx);
            }
            cx.refresh_windows();
        },
    );
}

// 로컬 서버(Ollama·LM Studio) 연결 안내 대화상자는 2026-11-08 지웠다(사용자 — 사용 설명서 「AI」 쪽에서 다룬다).

// ── 설정 > AI 쪽 ─────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Field {
    Url,
    Model,
    Effort,
    Key,
    EditModel,
    ChatModel,
    MaxTokens,
    AgentChars,
    CliTimeout,
    HistoryDays,
}

/// 설정 대화상자의 AI 쪽(제 입력란을 따로 쥔다).
pub(crate) struct AiPage {
    selected: AiPreset,
    inputs: BTreeMap<Field, Entity<InputState>>,
    errors: BTreeMap<Field, String>,
    test: Option<Result<String, String>>,
    testing: bool,
    _subs: Vec<Subscription>,
}

impl AiPage {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let s = settings(cx);
        let selected = s.default_preset();
        let mut inputs = BTreeMap::new();
        let mut subs = Vec::new();
        for field in [Field::Url, Field::Model, Field::Effort, Field::Key, Field::EditModel, Field::ChatModel, Field::MaxTokens, Field::AgentChars, Field::CliTimeout, Field::HistoryDays] {
            let input = cx.new(|cx| {
                let s = InputState::new(window, cx);
                if field == Field::Key { s.masked(true) } else { s }
            });
            if field != Field::Key {
                subs.push(cx.subscribe(&input, move |this: &mut Self, input, ev: &InputEvent, cx| {
                    if matches!(ev, InputEvent::Change) {
                        let text = input.read(cx).value().to_string();
                        this.apply(field, &text, cx);
                    }
                }));
            }
            inputs.insert(field, input);
        }
        let mut this = Self { selected, inputs, errors: BTreeMap::new(), test: None, testing: false, _subs: subs };
        this.fill(window, cx);
        refresh_keys(cx);
        if !ui_cli::is_loaded(cx) {
            detect_cli(cx);
        }
        this
    }

    /// 칸을 지금 설정으로 채운다(고른 프리셋이 바뀌면 다시).
    fn fill(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let s = settings(cx);
        let p = self.selected;
        let raw = s.endpoint_raw(p);
        let model_ph = if p.is_cli() { t!("aiprov.cli_default_model") } else { p.default_model().to_string() };
        let values: [(Field, String, String); 10] = [
            (Field::Url, raw.base_url, p.default_base_url().to_string()),
            (Field::Model, raw.model, model_ph),
            (Field::Effort, raw.effort, if p.default_effort_text().is_empty() { t!("aiprov.effort_ph") } else { p.default_effort_text().to_string() }),
            (Field::Key, String::new(), t!("mdset.ai.key_placeholder")),
            (Field::EditModel, s.tasks.edit.model.clone(), t!("aiprov.task_model_ph")),
            (Field::ChatModel, s.tasks.chat.model.clone(), t!("aiprov.task_model_ph")),
            (Field::MaxTokens, s.max_tokens.to_string(), String::new()),
            (Field::AgentChars, s.agent.max_chars.to_string(), String::new()),
            (Field::CliTimeout, s.cli_timeout_secs.to_string(), String::new()),
            (Field::HistoryDays, s.chat_history.retention_days.to_string(), String::new()),
        ];
        for (f, v, ph) in values {
            self.inputs[&f].update(cx, |st, cx| {
                st.set_placeholder(ph, window, cx);
                st.set_value(v, window, cx);
            });
        }
        self.errors.clear();
        self.test = None;
    }

    fn select(&mut self, p: AiPreset, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = p;
        self.fill(window, cx);
        cx.notify();
    }

    fn apply(&mut self, field: Field, text: &str, cx: &mut Context<Self>) {
        let v = text.trim().to_string();
        let p = self.selected;
        let key_like = md_studio_ai::preset::looks_like_key(&v) && matches!(field, Field::Url | Field::Model | Field::Effort | Field::EditModel | Field::ChatModel);
        let result: Result<(), String> = if key_like {
            Err(t!("aiprov.key_in_field"))
        } else {
            match field {
                Field::Url => crate::ext::settings_ui::valid_ai_url(&v).map(|()| update_ext(cx, move |e| e.ai.set_endpoint(p, |ep| ep.base_url = v.clone()))),
                Field::Model => {
                    update_ext(cx, move |e| e.ai.set_endpoint(p, |ep| ep.model = v.clone()));
                    Ok(())
                }
                Field::Effort => {
                    if v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
                        update_ext(cx, move |e| e.ai.set_endpoint(p, |ep| ep.effort = v.clone()));
                        Ok(())
                    } else {
                        Err(t!("aiprov.effort_invalid"))
                    }
                }
                Field::EditModel | Field::ChatModel => {
                    let work = if field == Field::EditModel { Work::Edit } else { Work::Chat };
                    update_ext(cx, move |e| e.ai.route_mut(work).model = v.clone());
                    Ok(())
                }
                Field::MaxTokens => crate::ext::settings_ui::parse_in(&v, crate::ext::settings_ui::MAX_TOKENS_RANGE, "mdset.ai.max_tokens")
                    .map(|n| update_ext(cx, move |e| e.ai.max_tokens = n)),
                Field::AgentChars => crate::ext::settings_ui::parse_in(&v, md_studio_ai::preset::AGENT_MAX_CHARS, "aiprov.agent_chars")
                    .map(|n| update_ext(cx, move |e| e.ai.agent.max_chars = n)),
                Field::CliTimeout => crate::ext::settings_ui::parse_in(&v, 10u64..=3600, "aiprov.cli_timeout").map(|n| update_ext(cx, move |e| e.ai.cli_timeout_secs = n)),
                Field::HistoryDays => crate::ext::settings_ui::parse_in(&v, md_studio_ai::preset::HISTORY_DAYS, "aiprov.history.days")
                    .map(|n| update_ext(cx, move |e| e.ai.chat_history.retention_days = n)),
                Field::Key => Ok(()),
            }
        };
        match result {
            Ok(()) => {
                self.errors.remove(&field);
            }
            Err(e) => {
                self.errors.insert(field, e);
            }
        }
        cx.notify();
    }

    /// [키 저장]: 고른 프리셋의 키를 키 저장소에 쓴다(빈 칸이면 지운다). 칸은 비운다.
    fn save_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.inputs[&Field::Key].read(cx).value().trim().to_string();
        match crate::ext::secrets::set(self.selected.secret_account(), &key) {
            Ok(()) => {
                self.inputs[&Field::Key].update(cx, |s, cx| s.set_value(String::new(), window, cx));
                let msg = if key.is_empty() { t!("mdset.ai.key_deleted") } else { t!("mdset.ai.key_saved") };
                window.push_notification(Notification::success(msg), cx);
                refresh_keys(cx);
            }
            Err(e) => window.push_notification(Notification::error(t!("mdset.ai.key_error", error = e)), cx),
        }
        cx.notify();
    }

    /// [연결 시험]: 고른 프리셋으로 아주 짧은 요청 하나(문서 글은 보내지 않는다).
    fn run_test(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.testing {
            return;
        }
        let s = settings(cx);
        let ep = s.endpoint(self.selected);
        let r = Resolved { preset: self.selected, base_url: ep.base_url, model: ep.model, effort: ep.effort, max_tokens: 512, task_override: false };
        let preset = self.selected;
        let go = move |_: &mut Window, cx: &mut App, this: WeakEntity<AiPage>| {
            let s = settings(cx);
            let make = build_resolved(r, &s, None, cx);
            let _ = this.update(cx, |p, cx| {
                p.testing = true;
                p.test = None;
                cx.notify();
            });
            cx.spawn(async move |cx| {
                let result = match make.await {
                    Err(e) => Err(e),
                    Ok(provider) => {
                        let handle = crate::ext::ai_ui::runtime().handle().clone();
                        lumi_ai_ui::connection::run(provider, handle, preset.product().to_string(), |e| e.to_string()).await
                    }
                };
                let _ = this.update(cx, |p, cx| {
                    p.testing = false;
                    p.test = Some(result);
                    cx.notify();
                });
            })
            .detach();
        };
        let weak = cx.weak_entity();
        if preset.is_cli() && !s.cli_consented(preset) && !ui_cli::session_consented(cx, preset) {
            ask_consent(preset, window, cx, move |w, cx| go(w, cx, weak));
        } else {
            go(window, cx, weak);
        }
    }

    fn input(&self, f: Field) -> Input {
        Input::new(&self.inputs[&f]).small()
    }

    /// 등록 제공자 목록(공용 `lumi_ai_ui::settings` 줄 모양: 이름 · 모델 · 키 상태 색 · 배지, 줄 툴팁, 자동 감지 CLI 구분선).
    fn registered_list(&self, s: &AiSettings, cx: &mut Context<Self>) -> Div {
        let weak = cx.weak_entity();
        ai_settings::provider_list(
            self.roster_for(s, cx),
            Rc::new(move |i, window, cx| {
                let _ = weak.update(cx, |page, cx| page.select(AiPreset::EVERY[i], window, cx));
            }),
            cx,
        )
    }

    /// 등록 목록 값: 등록형 | 구분선(자동 감지) | CLI.
    fn roster_for(&self, s: &AiSettings, cx: &App) -> Vec<RosterEntry> {
        let default = s.default_preset();
        let row = |p: AiPreset| {
            let index = AiPreset::EVERY.iter().position(|e| *e == p).unwrap_or(0);
            let ep = s.endpoint(p);
            let (status, tone) = if p.is_cli() {
                let (text, ok) = ui_cli::badge_with_version(cx, p);
                (text, if ok { Tone::Good } else { Tone::Muted })
            } else if !p.requires_key(&ep.base_url) {
                (KeyRowStatus::Keyless.text(), KeyRowStatus::Keyless.tone())
            } else {
                match has_key(p, cx) {
                    None => (t!("aiprov.status.checking"), Tone::Muted),
                    Some(stored) => {
                        let st = KeyRowStatus::of(false, stored, false, stored);
                        (st.text(), st.tone())
                    }
                }
            };
            let ready = usable(p, s, cx);
            let badge = if p == default {
                Some(ai_settings::default_badge())
            } else if p.is_cli() && ready && ui_cli::is_loaded(cx) {
                Some(ai_settings::recommended_badge())
            } else {
                None
            };
            let tooltip = if p.is_cli() { ui_cli::tooltip(cx, p) } else { ep.base_url.clone() };
            RosterEntry::Row(ProviderRow { index, name: p.product().to_string(), model: ep.model, status, tone, badge, tooltip, selected: p == self.selected })
        };
        let mut out: Vec<RosterEntry> = AiPreset::HTTP.iter().copied().map(row).collect();
        out.push(RosterEntry::Separator(ai_settings::detected_group_label()));
        out.extend(AiPreset::CLI.iter().copied().map(row));
        out
    }

    fn route_row(&self, work: Work, s: &AiSettings, cx: &mut Context<Self>) -> Div {
        let route = s.route(work).clone();
        let label = route.preset.map(|p| p.product().to_string()).unwrap_or_else(|| t!("aiprov.follow_default"));
        let id = if work == Work::Edit { "aiprov-route-edit" } else { "aiprov-route-chat" };
        let field = if work == Work::Edit { Field::EditModel } else { Field::ChatModel };
        let key = if work == Work::Edit { "aiprov.task.edit" } else { "aiprov.task.chat" };
        let current = route.preset.and_then(|p| AiPreset::EVERY.iter().position(|e| *e == p));
        // 키가 없는 HTTP 제공자·설치 안 된 CLI 는 고를 수 없다(흐리게)
        let mut options: Vec<ai_settings::RouteOption> = Vec::new();
        for (n, p) in AiPreset::EVERY.iter().copied().enumerate() {
            if n == AiPreset::HTTP.len() {
                options.push(ai_settings::RouteOption::Separator);
            }
            let enabled = usable(p, s, cx);
            let label = match (enabled, p.is_cli()) {
                (true, _) => p.product().to_string(),
                (false, true) => ai_settings::cli_unavailable_label(p.product(), &ui_cli::badge(cx, p).0),
                (false, false) => ai_settings::no_key_label(p.product()),
            };
            options.push(ai_settings::RouteOption::Item { value: n, label, enabled });
        }
        let on_pick: Rc<dyn Fn(Option<usize>, &mut Window, &mut App)> = Rc::new(move |value, _, cx| {
            let preset = value.map(|i| AiPreset::EVERY[i]);
            update_ext(cx, move |e| e.ai.route_mut(work).preset = preset);
            cx.refresh_windows();
        });
        let picker = ai_settings::route_picker(id, LabelWidth::Long.px(cx), label, current, options, on_pick);
        dialog_kit::field_row(t!(key), LabelWidth::Long, h_flex().gap(dialog_kit::row_gap(cx)).items_center().child(picker).child(div().flex_1().child(self.input(field))), cx)
    }
}

impl AiSettingsHost for AiPage {
    /// 입력하는 즉시 설정에 쓴다(`update_ext`) — 대화상자에 쥐고 있는 초안이 없다.
    fn save_mode(&self) -> SaveMode {
        SaveMode::Immediate
    }

    fn roster(&self, cx: &App) -> Vec<RosterEntry> {
        self.roster_for(&settings(cx), cx)
    }
}

impl Render for AiPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = settings(cx);
        let p = self.selected;
        let is_default = s.default_preset() == p;
        let resolved_ok = usable(p, &s, cx);
        let body = v_flex()
            .gap(dialog_kit::row_gap(cx))
            .child(dialog_kit::group_first(t!("aiprov.registered"), cx))
            .child(self.registered_list(&s, cx))
            // 앱이 설치된 CLI 를 자동으로 고른 상태면 그렇다고 알린다(사용자가 [기본으로 쓰기]를 누르면 사라진다)
            .when(s.auto_preset && s.preset.is_some(), |d| d.child(dialog_kit::hint_text(t!("aiprov.auto.hint", name = s.default_preset().product()), cx)))
            .child(dialog_kit::group(p.product(), cx))
            .when(!p.is_cli(), |d| d.child(dialog_kit::field_row(t!("mdset.ai.url"), LabelWidth::Long, self.input(Field::Url), cx)))
            .child(dialog_kit::field_row(t!("mdset.ai.model"), LabelWidth::Long, self.input(Field::Model), cx))
            .child(dialog_kit::field_row(t!("aiprov.effort"), LabelWidth::Long, self.input(Field::Effort), cx))
            .when(!p.is_cli(), |d| {
                d.child(dialog_kit::field_row(
                    t!("mdset.ai.key"),
                    LabelWidth::Long,
                    h_flex()
                        .gap(dialog_kit::row_gap(cx))
                        .items_center()
                        .child(div().flex_1().child(self.input(Field::Key)))
                        .child(Button::new("aiprov-key-save").small().outline().label(t!("mdset.ai.key_save")).on_click(cx.listener(|d, _, window, cx| d.save_key(window, cx)))),
                    cx,
                ))
            })
            .when(p.is_cli(), |d| {
                d.child(dialog_kit::hint_text(t!("aiprov.cli.hint", program = p.cli_program().unwrap_or(""), vendor = p.vendor()), cx)).child(
                    Button::new("aiprov-cli-detect").small().outline().label(t!("aiprov.cli.detect")).on_click(cx.listener(|_, _, _, cx| {
                        detect_cli(cx);
                        cx.notify();
                    })),
                )
            })
            .child(
                h_flex()
                    .gap(dialog_kit::row_gap(cx))
                    .items_center()
                    .child(Button::new("aiprov-make-default").small().outline().label(t!("aiprov.make_default")).disabled(is_default || !resolved_ok).on_click(cx.listener(
                        move |_, _, _, cx| {
                            update_ext(cx, move |e| e.ai.set_default(p));
                            cx.notify();
                        },
                    )))
                    .child(Button::new("aiprov-test").small().outline().label(if self.testing { t!("aiprov.testing") } else { t!("aiprov.test") }).disabled(self.testing).on_click(
                        cx.listener(|d, _, window, cx| d.run_test(window, cx)),
                    ))
                    .child(div().flex_1().min_w_0().truncate().map(|d| match &self.test {
                        Some(Ok(m)) => d.text_color(cx.theme().success).child(t!("aiprov.test_ok", detail = m.clone())),
                        Some(Err(e)) => d.text_color(cx.theme().danger).child(e.clone()),
                        None => d,
                    })),
            )
            .child(dialog_kit::group(t!("aiprov.tasks"), cx))
            .child(self.route_row(Work::Edit, &s, cx))
            .child(self.route_row(Work::Chat, &s, cx))
            .child(dialog_kit::group(t!("aiprov.common"), cx))
            .child(dialog_kit::field_row(t!("mdset.ai.max_tokens"), LabelWidth::Long, div().w(LabelWidth::Short.px(cx)).child(self.input(Field::MaxTokens)), cx))
            .child(dialog_kit::field_row(t!("aiprov.agent_chars"), LabelWidth::Long, div().w(LabelWidth::Short.px(cx)).child(self.input(Field::AgentChars)), cx))
            .child(dialog_kit::field_row(t!("aiprov.cli_timeout"), LabelWidth::Long, div().w(LabelWidth::Short.px(cx)).child(self.input(Field::CliTimeout)), cx))
            .child(dialog_kit::group(t!("aiprov.history.section"), cx))
            .child(
                Checkbox::new("aiprov-history-save").small().label(t!("aiprov.history.save")).checked(s.chat_history.save).on_click(cx.listener(|_, on: &bool, _, cx| {
                    let on = *on;
                    update_ext(cx, move |e| e.ai.chat_history.save = on);
                    cx.notify();
                })),
            )
            .child(dialog_kit::field_row(t!("aiprov.history.days"), LabelWidth::Long, div().w(LabelWidth::Short.px(cx)).child(self.input(Field::HistoryDays)), cx))
            .child(
                h_flex()
                    .gap(dialog_kit::row_gap(cx))
                    .items_center()
                    .child(div().flex_1().min_w_0().child(dialog_kit::hint_text(t!("aiprov.history.hint"), cx)))
                    .child(Button::new("aiprov-history-clear").small().outline().label(t!("aiprov.history.clear")).on_click(|_, window, cx| clear_history(window, cx))),
            )
            .children(self.errors.values().map(|e| dialog_kit::error_text(e.clone(), cx)))
            // 개인정보: 전송 동의 철회(10.5.2)·키 저장소 정리(10.2.7 — 앱을 지워도 자격 증명 관리자 항목은 남는다)
            .child(dialog_kit::group(t!("aiprov.privacy.section"), cx))
            .child(
                h_flex()
                    .gap(dialog_kit::row_gap(cx))
                    .items_center()
                    .child(div().flex_1().min_w_0().child(dialog_kit::hint_text(t!("aiprov.consent_reset.hint"), cx)))
                    .child(Button::new("aiprov-consent-reset").debug_selector(|| "aiprov-consent-reset".to_string()).small().outline().label(t!("aiprov.consent_reset")).on_click(|_, window, cx| reset_consents(window, cx))),
            )
            .child(
                h_flex()
                    .gap(dialog_kit::row_gap(cx))
                    .items_center()
                    .child(div().flex_1().min_w_0().child(dialog_kit::hint_text(t!("mdset.ai.privacy"), cx)))
                    .child(Button::new("aiprov-keys-clear").debug_selector(|| "aiprov-keys-clear".to_string()).small().outline().label(t!("aiprov.keys_clear")).on_click(|_, window, cx| delete_all_keys(window, cx))),
            );
        // 쪽 안 스크롤은 두지 않는다(패널이 세로로 스크롤한다) — 스크롤 칸이 왼쪽으로 내어 쓴 묶음 머리의 첫 글자를 잘랐다(2026-11-13)
        div().id("aiprov-page").child(body)
    }
}

/// [대화 기록 지우기]: 확인 뒤 기록 파일의 모든 대화를 지운다(되돌릴 수 없음).
fn clear_history(window: &mut Window, cx: &mut App) {
    lumi_shell::confirm::open_destructive(
        "HelpAi",
        window,
        cx,
        |alert, _, _| alert.title(t!("aiprov.history.clear_title")).description(t!("aiprov.history.clear_desc")),
        || t!("aiprov.history.clear_ok").into(),
        |window, cx| {
            let n = crate::ext::ai_chat::open_store(cx).map(|s| s.clear()).unwrap_or(0);
            window.push_notification(gpui_kit::component::notification::Notification::success(t!("aiprov.history.cleared", count = n as i64)), cx);
        },
    );
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;


    use super::*;

    #[test]
    fn http_config_follows_preset() {
        let mut s = AiSettings::default();
        s.set_default(AiPreset::Gemini);
        let c = config_for(&s.resolve(Work::Chat));
        assert_eq!(c.kind, lumi_ai::ProviderKind::OpenAiCompatible);
        assert!(c.base_url.contains("generativelanguage"));
        s.set_default(AiPreset::Anthropic);
        assert_eq!(config_for(&s.resolve(Work::Chat)).kind, lumi_ai::ProviderKind::Anthropic);
        s.set_default(AiPreset::Meta);
        assert_eq!(config_for(&s.resolve(Work::Edit)).effort.as_deref(), Some("minimal"));
        assert!(AiPreset::ClaudeCli.cli_dialect().is_some() && AiPreset::OpenAi.cli_dialect().is_none());
    }

    #[test]
    fn page_strings_exist() {
        crate::load_catalogs().unwrap();
        let keys = [
            "aiprov.registered",
            "aiprov.make_default",
            "action.ai.edit.proofread",
            "action.ai.edit.links",
            "aiprov.status.key",
            "aiprov.task.edit",
            "aiprov.need_doc",
            "aiagent.card.title",
            "tool.scripts",
            "scriptmgr.calls",
        ];
        for k in keys {
            let v = t!(k);
            assert!(!v.is_empty() && v != k && v != k.replace('.', "-"), "{k} 문구 없음: {v}");
        }
    }
}
