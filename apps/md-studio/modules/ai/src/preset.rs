//! AI 제공자 프리셋과 설정(`[ai]`) 해석 — SQLStudio `ai::preset` 의 MDStudio 판(바이너리 크레이트라 가져다 쓸 수 없어 다시 지었다).
//!
//! - 프리셋 8개: Anthropic / OpenAI / Google Gemini / Meta Muse / Ollama·기타 OpenAI 호환 / Claude Code CLI / Codex CLI /
//!   Gemini CLI. Anthropic 만 Messages API, 나머지 HTTP 넷은 OpenAI 호환, CLI 셋은 설치된 실행 파일(키 없음).
//!   프리셋 본체는 공용 [`lumi_ai::preset::AiPreset`]이다(Gemini CLI 도 2026-11-13 공용으로 올렸다 — 저장 이름 `gemini_cli` 그대로).
//! - 프리셋마다 주소·모델·effort([`Endpoint`], 설정 `[ai.endpoints.<프리셋>]`)와 키(OS 키 저장소 계정 `ai:<프리셋>`)를 **따로** 둔다.
//!   여러 개를 등록해 두고 기본 하나([`AiSettings::preset`])를 고르며, 작업(편집·채팅)마다 다른 (프리셋, 모델)을 쓸 수 있다.
//! - 예전 설정(`provider = "anthropic" | "openai_compatible"`, `base_url`·`model`, `edit_model`·`chat_model`)은 그대로 읽는다:
//!   예전 제공자가 기본 프리셋이 되고, 예전 주소·모델은 그 프리셋의 값, 예전 작업 모델은 그 프리셋을 쓸 때의 모델이다.
//! - **비밀(키)은 여기 없다.** 이 구조체를 직렬화한 글에 키가 들어갈 칸이 없다(시험).
//! - 툴킷·`lumi-ai` 독립: 앱이 [`Resolved`]를 `lumi_ai::ProviderConfig`(또는 CLI 제공자)로 바꾼다.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

// 프리셋 본체(직렬화 이름·키 계정·기본 주소·CLI 방언)는 SQLStudio 와 함께 쓰는 공용 규칙이다(`lumi_ai::preset`, docs/77).
pub use lumi_ai::preset::{AiPreset, Protocol, is_local_url, looks_like_key};

/// MDStudio 가 정하는 프리셋 기본값(문서 편집·채팅 용도). 클라우드 프리셋은 공용 값, 로컬 서버는 일반 글에 맞는 작은 모델.
pub trait PresetDefaults {
    /// 기본 모델(출발점). CLI 는 비우면 CLI 기본 모델.
    fn default_model(self) -> &'static str;
    /// 기본 effort(없으면 빈 글).
    fn default_effort_text(self) -> &'static str;
}

impl PresetDefaults for AiPreset {
    fn default_model(self) -> &'static str {
        match self {
            AiPreset::OpenAiCompatible => "qwen3:8b",
            AiPreset::ClaudeCli | AiPreset::CodexCli | AiPreset::GeminiCli => "",
            hosted => hosted.hosted_default_model().unwrap_or(""),
        }
    }

    fn default_effort_text(self) -> &'static str {
        self.default_effort().unwrap_or("")
    }
}

/// 프리셋 하나의 주소·모델·effort(비면 프리셋 기본값).
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Eq, Debug)]
#[serde(default)]
pub struct Endpoint {
    pub base_url: String,
    pub model: String,
    pub effort: String,
}

/// 작업 하나가 쓸 (프리셋, 모델). 비면 기본을 따른다.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Eq, Debug)]
#[serde(default)]
pub struct TaskRoute {
    pub preset: Option<AiPreset>,
    pub model: String,
}

/// 작업 갈래.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    /// 고른 글·문서 AI 편집(요약·번역·다듬기·교정·목차 …).
    Edit,
    /// AI 채팅(에이전트 모드 포함).
    Chat,
}

/// `[ai.tasks]`.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Eq, Debug)]
#[serde(default)]
pub struct Tasks {
    pub edit: TaskRoute,
    pub chat: TaskRoute,
}

/// `[ai.agent]` 에이전트 모드(docs/42 의 MDStudio 판). 기본 꺼짐.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(default)]
pub struct AgentPrefs {
    /// 채팅의 '에이전트 모드' 마지막 상태(CLI 제공자일 때만 쓴다).
    pub enabled: bool,
    /// 범위: 지금 문서만(false) / 열린 문서 모두(true).
    pub all_docs: bool,
    /// 결과 한 값의 최대 글자 수(문서 글을 읽을 때 잘라 보낸다).
    pub max_chars: usize,
    /// 문서 고치기 도구도 준다(호출마다 확인 창, 권한 카드에서 고른다 — 기본 끔).
    #[serde(default)]
    pub allow_write: bool,
    /// 고친 것을 모아 답이 끝난 뒤 한 창에서 검토한다(**기본 끔** — [`Default`] 의 `review: false`). 끄면 호출마다 확인 창.
    pub review: bool,
}

impl Default for AgentPrefs {
    fn default() -> Self {
        Self { enabled: false, all_docs: false, max_chars: 20_000, allow_write: false, review: false }
    }
}

/// `[ai.chat_history]` 대화 기록(9차 G, 원본 `TSCAIChatHistorySQLite`): 원본은 늘 저장했고 보존 30일 — 기본값도 같다.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(default)]
pub struct ChatHistoryPrefs {
    /// 답이 끝날 때마다 대화를 저장한다(끄면 [대화 저장]을 누른 것만).
    pub save: bool,
    /// 마지막 갱신 뒤 이 날 수가 지난 대화를 시작할 때 지운다(0 = 지우지 않음).
    pub retention_days: u32,
}

impl Default for ChatHistoryPrefs {
    fn default() -> Self {
        Self { save: true, retention_days: crate::history::DEFAULT_RETENTION_DAYS }
    }
}

/// 보존 기간 범위(일).
pub const HISTORY_DAYS: std::ops::RangeInclusive<u32> = 0..=3650;

/// 에이전트 결과 값 한도 범위.
pub const AGENT_MAX_CHARS: std::ops::RangeInclusive<usize> = 1_000..=200_000;

/// `[ai]` 전체(키 제외).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct AiSettings {
    /// 기본 프리셋. 없으면 예전 `provider`.
    pub preset: Option<AiPreset>,
    /// `preset` 을 사용자가 아니라 앱이 골랐다(설치된 CLI 자동 연결, [`AiSettings::auto_pick`]). 사용자가 기본을 고르면
    /// ([`AiSettings::set_default`]) 꺼진다. 켜져 있는 동안만 다음 감지 결과로 바꾸거나 비운다.
    #[serde(skip_serializing_if = "is_false")]
    pub auto_preset: bool,
    pub endpoints: BTreeMap<String, Endpoint>,
    pub tasks: Tasks,
    pub max_tokens: u32,
    /// CLI 전송 고지를 '다시 묻지 않기'로 받은 프리셋.
    pub cli_consent: Vec<AiPreset>,
    /// HTTP 전송 고지에 동의한 곳(`<프리셋>@<호스트>`, [`http_destination`]). 로컬 서버는 묻지 않아 적지 않는다.
    pub http_consent: Vec<String>,
    /// CLI 실행 시간 제한(초).
    pub cli_timeout_secs: u64,
    pub agent: AgentPrefs,
    pub chat_history: ChatHistoryPrefs,
    /// AI 채팅 즐겨찾기: 자주 쓰는 명령(입력 글)을 적어 두고 [★] 단추로 불러 쓴다.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub favorites: Vec<String>,
    // ── 예전 칸(읽기만 — 새 값은 위 칸에 쓴다) ──
    /// 예전 `anthropic` | `openai_compatible` | `cli`.
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub edit_model: String,
    pub chat_model: String,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            preset: None,
            auto_preset: false,
            endpoints: BTreeMap::new(),
            tasks: Tasks::default(),
            max_tokens: 4096,
            cli_consent: Vec::new(),
            http_consent: Vec::new(),
            cli_timeout_secs: 180,
            agent: AgentPrefs::default(),
            chat_history: ChatHistoryPrefs::default(),
            favorites: Vec::new(),
            provider: String::new(),
            base_url: String::new(),
            model: String::new(),
            edit_model: String::new(),
            chat_model: String::new(),
        }
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// 설치된 CLI 를 자동으로 연결할 때의 차례: Claude Code → Codex → Gemini CLI.
/// - Claude Code 만 잠근 에이전트 모드(CLI 자체 셸·파일·웹 도구를 끄고 MDStudio 도구만 — `CliPlan::can_lock_down`, docs/93 M10)를 할 수 있다.
/// - Codex 는 MCP 에이전트는 되지만 자체 도구를 끄지 못한다. Gemini CLI 는 Node 로 떠 처음 실행이 느리고(감지 제한 10초),
///   머리 없는 모드에서 MCP 서버 신뢰를 따로 맞춰야 해 마지막.
pub const AUTO_CLI_ORDER: [AiPreset; 3] = [AiPreset::ClaudeCli, AiPreset::CodexCli, AiPreset::GeminiCli];

/// 자동 연결 결과([`AiSettings::auto_pick`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoPick {
    /// 그대로 둔다(사용자가 골랐거나 이미 같은 값).
    Keep,
    /// 이 CLI 를 기본으로(자동 표시).
    Pick(AiPreset),
    /// 앱이 골라 둔 CLI 가 사라졌다: 기본을 비운다(빈 상태 — [AI 설정] 안내).
    Clear,
}

/// 작업에 쓸 값(키 제외).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Resolved {
    pub preset: AiPreset,
    pub base_url: String,
    pub model: String,
    /// 비면 모델 기본.
    pub effort: String,
    pub max_tokens: u32,
    /// 작업에 따로 지정한 (프리셋·모델)이 있다.
    pub task_override: bool,
}

impl AiSettings {
    /// 예전 `provider` 가 가리키는 프리셋(없으면 없음).
    fn legacy_preset(&self) -> Option<AiPreset> {
        match self.provider.trim() {
            "" => None,
            "cli" => Some(AiPreset::ClaudeCli),
            k => AiPreset::from_key(k),
        }
    }

    /// 기본 프리셋.
    pub fn default_preset(&self) -> AiPreset {
        self.preset.or_else(|| self.legacy_preset()).unwrap_or_default()
    }

    /// 프리셋 하나의 값(빈 칸은 기본값으로 채운다). 등록 값이 없고 예전 제공자와 같으면 예전 주소·모델.
    pub fn endpoint(&self, p: AiPreset) -> Endpoint {
        let stored = self.endpoints.get(p.key()).cloned().unwrap_or_else(|| {
            if self.legacy_preset() == Some(p) {
                Endpoint { base_url: self.base_url.clone(), model: self.model.clone(), effort: String::new() }
            } else {
                Endpoint::default()
            }
        });
        let pick = |v: &str, d: &str| if v.trim().is_empty() { d.to_string() } else { v.trim().to_string() };
        Endpoint { base_url: pick(&stored.base_url, p.default_base_url()), model: pick(&stored.model, p.default_model()), effort: pick(&stored.effort, p.default_effort_text()) }
    }

    /// 화면 칸에 보일 등록 값 그대로(빈 칸은 빈 채 — 자리 표시가 기본값을 보인다).
    pub fn endpoint_raw(&self, p: AiPreset) -> Endpoint {
        self.endpoints.get(p.key()).cloned().unwrap_or_else(|| {
            if self.legacy_preset() == Some(p) {
                Endpoint { base_url: self.base_url.clone(), model: self.model.clone(), effort: String::new() }
            } else {
                Endpoint::default()
            }
        })
    }

    /// 프리셋 값을 고친다(예전 칸은 그 프리셋 몫이면 옮겨 비운다 — 두 곳에 남지 않게).
    pub fn set_endpoint(&mut self, p: AiPreset, f: impl FnOnce(&mut Endpoint)) {
        let mut e = self.endpoint_raw(p);
        f(&mut e);
        if self.legacy_preset() == Some(p) {
            self.base_url.clear();
            self.model.clear();
        }
        self.endpoints.insert(p.key().to_string(), e);
    }

    /// 기본 프리셋을 바꾼다(예전 `provider`는 비운다 — 예전 프리셋 값은 먼저 옮긴다).
    pub fn set_default(&mut self, p: AiPreset) {
        if let Some(old) = self.legacy_preset() {
            if !self.endpoints.contains_key(old.key()) && (!self.base_url.is_empty() || !self.model.is_empty()) {
                let e = Endpoint { base_url: std::mem::take(&mut self.base_url), model: std::mem::take(&mut self.model), effort: String::new() };
                self.endpoints.insert(old.key().to_string(), e);
            }
            // 예전 작업 모델은 예전 기본 프리셋 몫이었다
            for (route, legacy) in [(&mut self.tasks.edit, &mut self.edit_model), (&mut self.tasks.chat, &mut self.chat_model)] {
                if route.preset.is_none() && route.model.is_empty() && !legacy.is_empty() {
                    route.preset = Some(old);
                    route.model = std::mem::take(legacy);
                }
            }
            self.provider.clear();
        }
        self.preset = Some(p);
        self.auto_preset = false;
    }

    /// 사용자가 AI 제공자를 직접 고른 흔적이 있는가: 기본을 고름(자동 선택 제외)·예전 `provider`·작업별 제공자·
    /// 키를 넣은 HTTP 제공자(`any_key`). 하나라도 있으면 자동 연결은 아무것도 바꾸지 않는다.
    pub fn user_chose_provider(&self, any_key: bool) -> bool {
        (self.preset.is_some() && !self.auto_preset) || self.legacy_preset().is_some() || self.tasks.edit.preset.is_some() || self.tasks.chat.preset.is_some() || any_key
    }

    /// 설치된 CLI(`installed`, 찾은 것)로 기본 제공자를 자동으로 정한다. 사용자가 고른 적이 있으면 [`AutoPick::Keep`].
    /// 고른 적이 없으면 [`AUTO_CLI_ORDER`] 차례로 첫 CLI. 앱이 골라 둔 CLI 가 사라졌고 다른 것도 없으면 [`AutoPick::Clear`](빈 상태로).
    pub fn auto_pick(&self, installed: &[AiPreset], any_key: bool) -> AutoPick {
        if self.user_chose_provider(any_key) {
            return AutoPick::Keep;
        }
        match AUTO_CLI_ORDER.into_iter().find(|p| installed.contains(p)) {
            Some(p) if self.preset == Some(p) => AutoPick::Keep,
            Some(p) => AutoPick::Pick(p),
            None if self.preset.is_some() => AutoPick::Clear,
            None => AutoPick::Keep,
        }
    }

    /// [`Self::auto_pick`] 결과를 적용한다(바뀌었으면 `true`).
    pub fn apply_auto(&mut self, pick: AutoPick) -> bool {
        match pick {
            AutoPick::Keep => false,
            AutoPick::Pick(p) => {
                self.preset = Some(p);
                self.auto_preset = true;
                true
            }
            AutoPick::Clear => {
                self.preset = None;
                self.auto_preset = false;
                true
            }
        }
    }

    pub fn route(&self, work: Work) -> &TaskRoute {
        match work {
            Work::Edit => &self.tasks.edit,
            Work::Chat => &self.tasks.chat,
        }
    }

    pub fn route_mut(&mut self, work: Work) -> &mut TaskRoute {
        match work {
            Work::Edit => &mut self.tasks.edit,
            Work::Chat => &mut self.tasks.chat,
        }
    }

    /// 작업에 쓸 값. 작업 지정(프리셋·모델)이 있으면 그것, 없으면 기본 프리셋 + (예전 작업 모델이 있으면 그것).
    pub fn resolve(&self, work: Work) -> Resolved {
        let route = self.route(work);
        let default = self.default_preset();
        let preset = route.preset.unwrap_or(default);
        let ep = self.endpoint(preset);
        let legacy_task_model = match work {
            Work::Edit => self.edit_model.trim(),
            Work::Chat => self.chat_model.trim(),
        };
        let model = if !route.model.trim().is_empty() {
            route.model.trim().to_string()
        } else if route.preset.is_none() && !legacy_task_model.is_empty() && preset == default {
            legacy_task_model.to_string()
        } else {
            ep.model
        };
        let task_override = route.preset.is_some() || !route.model.trim().is_empty();
        Resolved { preset, base_url: ep.base_url, model, effort: ep.effort, max_tokens: self.max_tokens.clamp(256, 64_000), task_override }
    }

    /// 이 CLI 프리셋의 전송 고지를 다시 묻지 않는가.
    pub fn cli_consented(&self, p: AiPreset) -> bool {
        self.cli_consent.contains(&p)
    }

    /// 이 HTTP 프리셋·주소로 보내도 되는가(동의를 받았거나, 로컬 서버라 물을 필요가 없다). CLI 는 [`Self::cli_consented`].
    pub fn http_consented(&self, p: AiPreset, base_url: &str) -> bool {
        match http_destination(p, base_url) {
            None => true,
            Some(d) => self.http_consent.contains(&d),
        }
    }

    /// 이 HTTP 프리셋·주소로 보내는 데 동의했다고 적는다(로컬·CLI 는 적지 않는다).
    pub fn note_http_consent(&mut self, p: AiPreset, base_url: &str) {
        if let Some(d) = http_destination(p, base_url)
            && !self.http_consent.contains(&d)
        {
            self.http_consent.push(d);
        }
    }

    /// 전송 동의 기록(CLI·HTTP)을 모두 지운다. 다음에 보낼 때 다시 묻는다.
    pub fn clear_consents(&mut self) {
        self.cli_consent.clear();
        self.http_consent.clear();
    }
}

/// 주소의 호스트(소문자, IPv6 는 괄호 없이). 읽을 수 없으면 빈 글.
pub fn url_host(url: &str) -> String {
    let t = url.trim();
    let rest = t.split_once("://").map(|(_, r)| r).unwrap_or(t);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit_once('@').map(|(_, h)| h).unwrap_or(authority);
    let host = if let Some(v6) = authority.strip_prefix('[') { v6.split(']').next().unwrap_or("") } else { authority.split(':').next().unwrap_or("") };
    host.to_ascii_lowercase()
}

/// HTTP 전송 고지를 물어야 하는 곳의 기록 이름(`<프리셋>@<호스트>`). CLI(따로 묻는다)·로컬 서버(PC 밖으로 나가지 않는다)는 `None`.
/// 호스트까지 적는 까닭: 같은 프리셋이라도 주소를 바꾸면 내용이 가는 곳이 달라진다(다른 곳이면 다시 묻는다).
pub fn http_destination(p: AiPreset, base_url: &str) -> Option<String> {
    if p.is_cli() || is_local_url(base_url) {
        return None;
    }
    Some(format!("{}@{}", p.key(), url_host(base_url)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_settings_still_work() {
        let s: AiSettings = toml_from("provider = \"openai_compatible\"\nbase_url = \"http://127.0.0.1:11434/v1\"\nmodel = \"m\"\nedit_model = \"small\"\n");
        assert_eq!(s.default_preset(), AiPreset::OpenAiCompatible);
        let r = s.resolve(Work::Edit);
        assert_eq!((r.preset, r.model.as_str(), r.base_url.as_str()), (AiPreset::OpenAiCompatible, "small", "http://127.0.0.1:11434/v1"));
        assert_eq!(s.resolve(Work::Chat).model, "m", "작업 모델이 비면 기본 모델");
        assert!(!r.task_override);
        // 아무 설정도 없으면 Anthropic 기본
        let d = AiSettings::default();
        assert_eq!(d.default_preset(), AiPreset::Anthropic);
        assert_eq!(d.resolve(Work::Chat).model, AiPreset::Anthropic.default_model());
    }

    #[test]
    fn set_default_moves_legacy_values_without_loss() {
        let mut s: AiSettings = toml_from("provider = \"anthropic\"\nmodel = \"claude-x\"\nchat_model = \"claude-chat\"\n");
        s.set_default(AiPreset::Gemini);
        assert_eq!(s.default_preset(), AiPreset::Gemini);
        assert_eq!(s.endpoint(AiPreset::Anthropic).model, "claude-x", "예전 값은 Anthropic 몫으로 옮겨졌다");
        assert_eq!(s.resolve(Work::Chat).preset, AiPreset::Anthropic, "예전 채팅 모델은 예전 제공자 그대로");
        assert_eq!(s.resolve(Work::Chat).model, "claude-chat");
        assert_eq!(s.resolve(Work::Edit).preset, AiPreset::Gemini);
        assert_eq!(s.resolve(Work::Edit).model, AiPreset::Gemini.default_model());
        assert!(s.provider.is_empty() && s.model.is_empty());
    }

    #[test]
    fn task_routes_and_endpoints_are_separate() {
        let mut s = AiSettings::default();
        s.set_default(AiPreset::OpenAi);
        s.set_endpoint(AiPreset::OpenAiCompatible, |e| e.model = "qwen3-coder:30b".into());
        s.route_mut(Work::Edit).preset = Some(AiPreset::OpenAiCompatible);
        let e = s.resolve(Work::Edit);
        assert_eq!((e.preset, e.model.as_str()), (AiPreset::OpenAiCompatible, "qwen3-coder:30b"));
        assert!(e.task_override);
        assert_eq!(s.resolve(Work::Chat).preset, AiPreset::OpenAi);
        s.route_mut(Work::Chat).model = "gpt-5".into();
        assert_eq!(s.resolve(Work::Chat).model, "gpt-5");
        assert_eq!(s.endpoint(AiPreset::Meta).effort, "minimal");
    }

    #[test]
    fn serialized_settings_hold_no_secret_fields() {
        let mut s = AiSettings::default();
        s.set_default(AiPreset::Meta);
        s.set_endpoint(AiPreset::Meta, |e| e.model = "muse".into());
        let out = toml_edit_free(&s);
        for word in ["api_key", "\"token", "secret", "password"] {
            assert!(!out.contains(word), "{word} 칸이 없다: {out}");
        }
        let back: AiSettings = serde_json::from_str(&out).unwrap();
        assert_eq!(back, s);
    }

    /// 프리셋 = 공용 8개(Gemini CLI 포함). 예전에 MDStudio 제 프리셋으로 저장한 `gemini_cli` 설정을 그대로 읽는다.
    #[test]
    fn gemini_cli_settings_round_trip() {
        let g = AiPreset::GeminiCli;
        assert_eq!(AiPreset::EVERY.len(), 8);
        assert_eq!((g.key(), g.secret_account(), g.product()), ("gemini_cli", "ai:gemini_cli", "Gemini CLI"));
        assert!(g.is_cli() && !g.requires_key("") && g.kind() == lumi_ai::config::ProviderKind::Cli && g.default_model().is_empty());
        let mut s = AiSettings::default();
        s.set_default(g);
        s.cli_consent.push(g);
        let text = serde_json::to_string(&s).unwrap();
        assert!(text.contains("\"gemini_cli\""), "{text}");
        assert_eq!(serde_json::from_str::<AiSettings>(&text).unwrap(), s);
    }

    /// HTTP 전송 고지: 로컬 서버·CLI 는 묻지 않고, 동의는 (프리셋, 호스트)마다 — 주소를 바꾸면 다시 묻는다. 초기화는 CLI·HTTP 모두.
    #[test]
    fn http_consent_is_per_provider_and_host() {
        let mut s = AiSettings::default();
        let anth = s.endpoint(AiPreset::Anthropic).base_url;
        assert!(!s.http_consented(AiPreset::Anthropic, &anth));
        for local in ["http://127.0.0.1:11434/v1", "http://localhost:1234/v1", "http://[::1]:8080/v1"] {
            assert!(s.http_consented(AiPreset::OpenAiCompatible, local), "{local}");
            assert_eq!(http_destination(AiPreset::OpenAiCompatible, local), None);
        }
        assert!(s.http_consented(AiPreset::ClaudeCli, ""), "CLI 는 따로 묻는다");
        s.note_http_consent(AiPreset::Anthropic, &anth);
        s.note_http_consent(AiPreset::Anthropic, &anth);
        assert_eq!(s.http_consent.len(), 1);
        assert!(s.http_consented(AiPreset::Anthropic, &anth));
        assert!(!s.http_consented(AiPreset::OpenAi, &s.endpoint(AiPreset::OpenAi).base_url), "제공자마다");
        assert!(!s.http_consented(AiPreset::Anthropic, "https://proxy.example.com/v1"), "주소가 바뀌면 다시");
        assert_eq!(url_host("https://User@API.Example.com:8443/v1?x=1"), "api.example.com");
        assert_eq!(url_host("http://[2001:db8::1]:80/"), "2001:db8::1");
        s.cli_consent.push(AiPreset::CodexCli);
        let text = serde_json::to_string(&s).unwrap();
        assert!(text.contains("\"http_consent\":[\"anthropic@"), "{text}");
        s.clear_consents();
        assert!(s.cli_consent.is_empty() && s.http_consent.is_empty());
    }

    /// 설치된 CLI 자동 연결: 없음/하나/여럿(차례 Claude Code → Codex → Gemini CLI), 사용자 선택·키·작업별 제공자·예전 설정은 보존,
    /// 자동 선택 뒤 CLI 가 사라지면 다음 것으로 또는 빈 상태로, 사용자가 고르면 자동 표시가 꺼진다. 표시는 저장·복원된다.
    #[test]
    fn auto_pick_follows_installed_clis_until_the_user_chooses() {
        use AiPreset::{ClaudeCli as C, CodexCli as X, GeminiCli as G};
        let d = AiSettings::default();
        assert_eq!(d.auto_pick(&[], false), AutoPick::Keep, "없음 — 그대로(빈 상태)");
        assert_eq!(d.auto_pick(&[C], false), AutoPick::Pick(C));
        assert_eq!(d.auto_pick(&[X], false), AutoPick::Pick(X));
        assert_eq!(d.auto_pick(&[G], false), AutoPick::Pick(G));
        assert_eq!(d.auto_pick(&[G, X, C], false), AutoPick::Pick(C), "여럿 — Claude Code 먼저");
        assert_eq!(d.auto_pick(&[G, X], false), AutoPick::Pick(X), "Codex 가 Gemini CLI 보다 먼저");
        // 키를 넣은 HTTP 제공자가 있으면 건드리지 않는다
        assert_eq!(d.auto_pick(&[C], true), AutoPick::Keep);
        // 사용자가 고른 기본·작업별 제공자·예전 설정은 그대로
        let mut user = AiSettings::default();
        user.set_default(AiPreset::OpenAi);
        assert_eq!(user.auto_pick(&[C], false), AutoPick::Keep);
        let mut route = AiSettings::default();
        route.route_mut(Work::Chat).preset = Some(AiPreset::Gemini);
        assert_eq!(route.auto_pick(&[C], false), AutoPick::Keep);
        assert_eq!(toml_from("provider = \"anthropic\"\n").auto_pick(&[C], false), AutoPick::Keep);
        // 자동으로 고른 뒤: 같으면 그대로, 사라지면 다음 것 → 다 사라지면 빈 상태
        let mut s = AiSettings::default();
        assert!(s.apply_auto(s.auto_pick(&[C, G], false)));
        assert_eq!((s.preset, s.auto_preset), (Some(C), true));
        assert_eq!(s.auto_pick(&[C, G], false), AutoPick::Keep);
        let text = serde_json::to_string(&s).unwrap();
        assert!(text.contains("\"auto_preset\":true"), "{text}");
        assert_eq!(serde_json::from_str::<AiSettings>(&text).unwrap(), s);
        assert!(s.apply_auto(s.auto_pick(&[G], false)));
        assert_eq!((s.preset, s.auto_preset), (Some(G), true));
        assert!(s.apply_auto(s.auto_pick(&[], false)));
        assert_eq!((s.preset, s.auto_preset, s.default_preset()), (None, false, AiPreset::Anthropic));
        // 자동 선택 뒤 사용자가 고르면 표시가 꺼지고 다시는 바꾸지 않는다(같은 CLI 를 골라도)
        let mut s = AiSettings::default();
        s.apply_auto(AutoPick::Pick(X));
        s.set_default(X);
        assert!(!s.auto_preset);
        assert_eq!(s.auto_pick(&[], false), AutoPick::Keep, "사용자가 고른 CLI 는 사라져도 그대로");
        assert!(!serde_json::to_string(&AiSettings::default()).unwrap().contains("auto_preset"), "꺼져 있으면 저장하지 않는다");
    }

    #[test]
    fn key_like_text_is_caught() {
        assert!(looks_like_key("sk-ant-api03-xxxxxxxx") && looks_like_key("AIzaSyD-xxxx"));
        assert!(!looks_like_key("claude-sonnet-5-5") && !looks_like_key("http://127.0.0.1:11434/v1"));
    }

    /// 시험용: TOML 대신 JSON 으로 같은 구조를 읽는다(이 크레이트는 TOML 의존이 없다). `key = "v"` 줄만 받는다.
    fn toml_from(text: &str) -> AiSettings {
        let mut m = serde_json::Map::new();
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let (k, v) = line.split_once('=').unwrap();
            m.insert(k.trim().to_string(), serde_json::Value::String(v.trim().trim_matches('"').to_string()));
        }
        serde_json::from_value(serde_json::Value::Object(m)).unwrap()
    }

    fn toml_edit_free(s: &AiSettings) -> String {
        serde_json::to_string(s).unwrap()
    }
}
