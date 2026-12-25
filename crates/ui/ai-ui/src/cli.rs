//! 설치된 AI CLI(`claude`·`codex`·`gemini`) 감지 결과와 상태 글. 호출 규칙은 `lumi_ai::cli`.
//!
//! - 감지: [`start_detection`]이 백그라운드로 `--version`·도움말만 실행한다(UI 멈춤 없음). 결과는 전역 [`CliRoster`]에 둔다.
//! - 시험 빌드: 앱이 `cfg!(test)`를 [`search_dirs`]에 넘겨, [`CliSearchDirs`]를 넣었을 때만 감지한다(이 PC 의 실제 CLI 를 보지 않게).
//! - 상태는 설치됨 / 설치 안 됨 / 찾았으나 실행 안 됨 셋뿐이다(옵션 확인 때문에 막지 않는다 — 2026-10-28 결정).
//! - 로그에는 상태만 남긴다(경로·홈 이름 없음).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::*;
use lumi_ai::cli::{Broken, CliStatus, Detection, detect};
use lumi_ai::preset::AiPreset;
use lumi_i18n::t;

/// `--version`·도움말 시간 제한(각각).
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(3);
/// Node 로 뜨는 CLI(Gemini CLI)의 시간 제한. 처음 실행이 느려(gemini 0.68.0 `--version` 1.8~3.8초) [`PROBE_TIMEOUT`]이면
/// '실행 안 됨'이 될 수 있다.
pub const SLOW_PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// 프리셋마다 감지 시간 제한.
pub fn probe_timeout(preset: AiPreset) -> Duration {
    if preset == AiPreset::GeminiCli { SLOW_PROBE_TIMEOUT } else { PROBE_TIMEOUT }
}

/// 감지 결과(프리셋별). 감지 전이면 비어 있다.
#[derive(Default, Clone)]
pub struct CliRoster {
    pub detections: BTreeMap<AiPreset, Detection>,
    pub detecting: bool,
    /// 한 번이라도 감지가 끝났는가.
    pub loaded: bool,
    /// 이번 실행 동안 전송 고지를 확인한 CLI('다시 묻지 않기'를 끈 경우).
    pub session_consent: BTreeSet<AiPreset>,
    /// 마지막 감지에서 찾아본 폴더(실행 파일 자리만, 툴팁에 홈을 가려 보인다).
    pub searched: Vec<PathBuf>,
}

impl Global for CliRoster {}

/// 시험: 검색 경로 주입. 시험 빌드는 이것이 없으면 감지하지 않는다.
#[derive(Clone, Default)]
pub struct CliSearchDirs(pub Vec<PathBuf>);

impl Global for CliSearchDirs {}

pub fn roster(cx: &App) -> CliRoster {
    cx.try_global::<CliRoster>().cloned().unwrap_or_default()
}

pub fn detection(cx: &App, preset: AiPreset) -> Option<Detection> {
    cx.try_global::<CliRoster>().and_then(|r| r.detections.get(&preset).cloned())
}

/// 설치됐고 부를 수 있다.
pub fn ready(cx: &App, preset: AiPreset) -> bool {
    cx.try_global::<CliRoster>().and_then(|r| r.detections.get(&preset)).is_some_and(|d| d.ready().is_some())
}

pub fn is_detecting(cx: &App) -> bool {
    cx.try_global::<CliRoster>().is_some_and(|r| r.detecting)
}

/// 감지가 한 번이라도 끝났는가.
pub fn is_loaded(cx: &App) -> bool {
    cx.try_global::<CliRoster>().is_some_and(|r| r.loaded)
}

/// 이번 실행에서 전송 고지를 확인한 CLI 인가.
pub fn session_consented(cx: &App, preset: AiPreset) -> bool {
    cx.try_global::<CliRoster>().is_some_and(|r| r.session_consent.contains(&preset))
}

/// 이번 실행 동안 전송 고지를 확인한 것으로 적는다.
pub fn note_session_consent(cx: &mut App, preset: AiPreset) {
    let mut r = roster(cx);
    r.session_consent.insert(preset);
    cx.set_global(r);
}

/// 감지에 쓸 검색 폴더. `test_build`가 참이면 [`CliSearchDirs`]가 있을 때만(없으면 `None` = 감지하지 않음).
pub fn search_dirs(cx: &App, test_build: bool) -> Option<Vec<PathBuf>> {
    if let Some(d) = cx.try_global::<CliSearchDirs>() {
        return Some(d.0.clone());
    }
    if test_build { None } else { Some(lumi_ai::cli::default_search_dirs()) }
}

/// 감지를 백그라운드로 시작한다. 끝나면 결과를 [`CliRoster`]에 넣고 `after`를 부른다.
/// 이미 감지 중이면 아무것도 하지 않는다.
pub fn start_detection(dirs: Vec<PathBuf>, cx: &mut App, after: impl FnOnce(&mut App) + 'static) {
    start_detection_with(dirs, cx, || (), move |(), cx| after(cx));
}

/// [`start_detection`] + 같은 백그라운드 일감에 앱의 일(`work`, 예: 키 저장소 읽기)을 얹는다. `after`가 그 결과를 받는다.
pub fn start_detection_with<T: Send + 'static>(dirs: Vec<PathBuf>, cx: &mut App, work: impl FnOnce() -> T + Send + 'static, after: impl FnOnce(T, &mut App) + 'static) {
    if is_detecting(cx) {
        return;
    }
    let mut r = roster(cx);
    r.detecting = true;
    cx.set_global(r);
    cx.spawn(async move |cx| {
        let searched = dirs.clone();
        let (dets, extra) = cx
            .background_spawn(async move {
                let dets = AiPreset::CLI.iter().filter_map(|p| p.cli_dialect().map(|d| (*p, detect(d, &dirs, probe_timeout(*p))))).collect::<Vec<(AiPreset, Detection)>>();
                (dets, work())
            })
            .await;
        cx.update(|cx| {
            let mut r = roster(cx);
            r.detecting = false;
            r.loaded = true;
            r.searched = searched;
            for (p, d) in dets {
                log::info!("AI CLI 감지 {}: {}", p.key(), status_code(&d));
                r.detections.insert(p, d);
            }
            cx.set_global(r);
            after(extra, cx);
            cx.refresh_windows();
        });
    })
    .detach();
}

/// 상태 코드(로그·진단·문구 키): `missing` / `unchecked`(시간 초과 — 다시 확인해도 응답이 없었다, "실행 안 됨"으로 단정하지 않음)
/// / `broken` / `ready`.
pub fn status_code(d: &Detection) -> &'static str {
    match &d.status {
        CliStatus::Missing => "missing",
        CliStatus::Broken { reason: Broken::Timeout, .. } => "unchecked",
        CliStatus::Broken { .. } => "broken",
        CliStatus::Ready { .. } => "ready",
    }
}

/// 등록 목록 배지(짧은 글)와 쓸 수 있는가.
pub fn badge(cx: &App, preset: AiPreset) -> (String, bool) {
    match detection(cx, preset) {
        None if is_detecting(cx) => (t!("aiui.cli.status.detecting"), false),
        None => (t!("aiui.cli.status.unknown"), false),
        Some(d) => (t!(&format!("aiui.cli.status.{}", status_code(&d))), d.ready().is_some()),
    }
}

/// [`badge`]와 같되 설치된 판을 붙인다(`설치됨 · 2.1.3`).
pub fn badge_with_version(cx: &App, preset: AiPreset) -> (String, bool) {
    match detection(cx, preset) {
        Some(d) => match (&d.status, d.version()) {
            (CliStatus::Ready { .. }, Some(v)) => (t!("aiui.cli.status.ready_v", version = v.to_string()), true),
            _ => badge(cx, preset),
        },
        None => badge(cx, preset),
    }
}

/// 자세한 한 줄(설정 대화상자): 경로·판, 없으면 설치 안내(앱은 설치하지 않는다), 실행 안 되면 까닭.
pub fn detail(cx: &App, preset: AiPreset) -> String {
    let program = preset.cli_program().unwrap_or("");
    match detection(cx, preset) {
        None => t!("aiui.cli.status.detecting"),
        Some(d) => match &d.status {
            CliStatus::Missing => t!("aiui.cli.detail.missing", program = program),
            CliStatus::Broken { path, reason: Broken::Timeout } => t!("aiui.cli.detail.unchecked", path = path.display().to_string()),
            CliStatus::Broken { path, reason } => t!("aiui.cli.detail.broken", path = path.display().to_string(), reason = broken_text(reason)),
            CliStatus::Ready { path, version, plan } => {
                let line = t!("aiui.cli.detail.ready", path = path.display().to_string(), version = version.clone().unwrap_or_else(|| "?".into()));
                // 도움말을 받지 못했다(시간 초과): 옵션(에이전트 모드 등)을 확인하지 못했다고 알린다
                if plan.help_read { line } else { format!("{line}
{}", t!("aiui.cli.detail.options_unchecked")) }
            }
        },
    }
}

/// 실행 안 되는 까닭 글.
pub fn broken_text(b: &Broken) -> String {
    match b {
        Broken::Timeout => t!("aiui.cli.broken.timeout"),
        Broken::Spawn(e) => e.clone(),
        Broken::Exit(code) => t!("aiui.cli.broken.exit", code = code.map(|c| c.to_string()).unwrap_or_else(|| "?".into())),
    }
}

/// CLI 항목 툴팁: 자세한 상태(경로·판·까닭) + 찾아본 위치(홈은 `<user>`) + 앱은 설치하지 않는다는 안내.
pub fn tooltip(cx: &App, preset: AiPreset) -> String {
    const MAX_DIRS: usize = 12;
    let mut s = detail(cx, preset);
    let r = roster(cx);
    if detection(cx, preset).is_some_and(|d| d.unchecked()) {
        // 확인하지 못함: 찾아본 위치·설치 안내가 아니라 다시 감지를 안내한다(상세 글에 있다)
        return lumi_diag::scrub(&s);
    }
    if !r.searched.is_empty() && !ready(cx, preset) {
        s.push_str("\n\n");
        s.push_str(&t!("aiui.cli.searched"));
        for d in r.searched.iter().take(MAX_DIRS) {
            s.push_str("\n  ");
            s.push_str(&d.display().to_string());
        }
        if r.searched.len() > MAX_DIRS {
            s.push_str("\n  ");
            s.push_str(&t!("aiui.cli.searched_more", count = (r.searched.len() - MAX_DIRS) as i64));
        }
        s.push_str("\n  ~/.codex/packages/*/releases/*/bin");
        s.push_str("\n\n");
        s.push_str(&t!("aiui.cli.no_install"));
    }
    lumi_diag::scrub(&s)
}

/// 진단 정보 한 토막: `claude_cli ready 2.1.312, codex_cli missing, gemini_cli missing`(경로 없음).
pub fn diag_summary(cx: &App) -> String {
    AiPreset::CLI
        .iter()
        .map(|p| match detection(cx, *p) {
            Some(d) => format!("{} {}{}", p.key(), status_code(&d), d.version().map(|v| format!(" {v}")).unwrap_or_default()),
            None => format!("{} -", p.key()),
        })
        .collect::<Vec<_>>()
        .join(", ")
}
