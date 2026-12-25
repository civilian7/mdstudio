//! AI 제공자 프리셋(앱 공용·툴킷 독립). SQLStudio·MDStudio 가 같은 프리셋·키 계정·기본 주소를 쓰도록 한 곳에 둔다(docs/77).
//!
//! - 프리셋 8개: Anthropic / OpenAI / Google Gemini / Meta Muse / Ollama·기타 OpenAI 호환 / Claude Code CLI / Codex CLI /
//!   Gemini CLI. Anthropic 만 Messages API, HTTP 넷은 OpenAI 호환, CLI 셋은 설치된 실행 파일(키 없음).
//!   Gemini CLI 는 MDStudio 가 먼저 제 프리셋으로 두었다가(2026-11-13) 같은 날 공용으로 올렸다 — 직렬화 이름 `gemini_cli`·
//!   계정 `ai:gemini_cli`는 그때 값 그대로다.
//! - 직렬화 이름·키 저장소 계정(`ai:<프리셋>`)은 앱이 이미 쓰던 값 그대로다(기존 설정·저장된 키 호환).
//! - **앱마다 다른 값은 여기 없다**: 로컬 서버(Ollama)에 맞는 기본 모델처럼 앱의 용도에 따라 다른 값은 앱이 정한다
//!   ([`AiPreset::hosted_default_model`]은 클라우드 프리셋의 출발점만 준다). 설정 구조체(`[ai]` 표)·작업 갈래도 앱 몫이다.
//! - 모델 ID 는 시점마다 바뀐다. 기본값은 출발점일 뿐이고 늘 고칠 수 있다.

use serde::{Deserialize, Serialize};

use crate::cli::CliDialect;
use crate::config::ProviderKind;

/// 제공자 프리셋.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default, Hash, PartialOrd, Ord)]
pub enum AiPreset {
    #[default]
    #[serde(rename = "anthropic")]
    Anthropic,
    #[serde(rename = "openai")]
    OpenAi,
    #[serde(rename = "gemini")]
    Gemini,
    #[serde(rename = "meta")]
    Meta,
    /// Ollama·LM Studio·vLLM … 그 밖의 OpenAI 호환 서버(예전 `openai_compatible` 칸과 키를 그대로 쓴다).
    #[serde(rename = "openai_compatible", alias = "open_ai_compatible")]
    OpenAiCompatible,
    /// 이 PC 에 설치된 Claude Code CLI(`claude -p`, 키 없음).
    #[serde(rename = "claude_cli")]
    ClaudeCli,
    /// 이 PC 에 설치된 OpenAI Codex CLI(`codex exec`, 키 없음).
    #[serde(rename = "codex_cli")]
    CodexCli,
    /// 이 PC 에 설치된 Google Gemini CLI(`gemini -p ""`, 키 없음 — CLI 가 자기 로그인·키를 쓴다).
    #[serde(rename = "gemini_cli")]
    GeminiCli,
}

/// 프리셋이 쓰는 길.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Protocol {
    /// Anthropic Messages API.
    Anthropic,
    /// OpenAI 호환 Chat Completions.
    OpenAi,
    /// 설치된 CLI.
    Cli,
}

impl AiPreset {
    /// 키(OS 키 저장소)를 쓰는 HTTP 프리셋. 키 상태·비밀 관리·키 저장은 이것만 돈다.
    pub const HTTP: [AiPreset; 5] = [AiPreset::Anthropic, AiPreset::OpenAi, AiPreset::Gemini, AiPreset::Meta, AiPreset::OpenAiCompatible];
    /// 설치된 CLI 프리셋(키 없음). 여럿 쓸 수 있으면 Claude CLI → Codex CLI → Gemini CLI 차례다.
    pub const CLI: [AiPreset; 3] = [AiPreset::ClaudeCli, AiPreset::CodexCli, AiPreset::GeminiCli];
    /// 고르는 목록에 보일 모두(차례 = 화면 차례).
    pub const EVERY: [AiPreset; 8] = [
        AiPreset::Anthropic,
        AiPreset::OpenAi,
        AiPreset::Gemini,
        AiPreset::Meta,
        AiPreset::OpenAiCompatible,
        AiPreset::ClaudeCli,
        AiPreset::CodexCli,
        AiPreset::GeminiCli,
    ];

    /// 설정·문구 키(직렬화 이름과 같다).
    pub fn key(self) -> &'static str {
        match self {
            AiPreset::Anthropic => "anthropic",
            AiPreset::OpenAi => "openai",
            AiPreset::Gemini => "gemini",
            AiPreset::Meta => "meta",
            AiPreset::OpenAiCompatible => "openai_compatible",
            AiPreset::ClaudeCli => "claude_cli",
            AiPreset::CodexCli => "codex_cli",
            AiPreset::GeminiCli => "gemini_cli",
        }
    }

    /// 설정 이름에서 프리셋(예전 `open_ai_compatible`도 읽는다).
    pub fn from_key(key: &str) -> Option<AiPreset> {
        match key.trim() {
            "open_ai_compatible" => Some(AiPreset::OpenAiCompatible),
            k => AiPreset::EVERY.into_iter().find(|p| p.key() == k),
        }
    }

    /// 제품 이름(번역하지 않는 고유 이름).
    pub fn product(self) -> &'static str {
        match self {
            AiPreset::Anthropic => "Anthropic Claude",
            AiPreset::OpenAi => "OpenAI",
            AiPreset::Gemini => "Google Gemini",
            AiPreset::Meta => "Meta Muse",
            AiPreset::OpenAiCompatible => "Ollama / OpenAI compatible",
            AiPreset::ClaudeCli => "Claude Code CLI",
            AiPreset::CodexCli => "Codex CLI",
            AiPreset::GeminiCli => "Gemini CLI",
        }
    }

    pub fn protocol(self) -> Protocol {
        match self {
            AiPreset::Anthropic => Protocol::Anthropic,
            AiPreset::ClaudeCli | AiPreset::CodexCli | AiPreset::GeminiCli => Protocol::Cli,
            _ => Protocol::OpenAi,
        }
    }

    /// `lumi_ai::build_provider` 가 알아보는 제공자 종류.
    pub fn kind(self) -> ProviderKind {
        match self.protocol() {
            Protocol::Anthropic => ProviderKind::Anthropic,
            Protocol::OpenAi => ProviderKind::OpenAiCompatible,
            Protocol::Cli => ProviderKind::Cli,
        }
    }

    /// 설치된 CLI 프리셋인가(키·주소 없음).
    pub fn is_cli(self) -> bool {
        self.protocol() == Protocol::Cli
    }

    /// CLI 호출 방언(CLI 프리셋만).
    pub fn cli_dialect(self) -> Option<CliDialect> {
        match self {
            AiPreset::ClaudeCli => Some(CliDialect::Claude),
            AiPreset::CodexCli => Some(CliDialect::Codex),
            AiPreset::GeminiCli => Some(CliDialect::Gemini),
            _ => None,
        }
    }

    /// CLI 실행 파일 이름(확장자 없이).
    pub fn cli_program(self) -> Option<&'static str> {
        self.cli_dialect().map(CliDialect::program)
    }

    /// 요청이 가는 회사(전송 고지용). 임의 서버(OpenAI 호환)는 빈 글.
    pub fn vendor(self) -> &'static str {
        match self {
            AiPreset::Anthropic | AiPreset::ClaudeCli => "Anthropic",
            AiPreset::OpenAi | AiPreset::CodexCli => "OpenAI",
            AiPreset::Gemini | AiPreset::GeminiCli => "Google",
            AiPreset::Meta => "Meta",
            AiPreset::OpenAiCompatible => "",
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            AiPreset::Anthropic => "https://api.anthropic.com",
            AiPreset::OpenAi => "https://api.openai.com/v1",
            AiPreset::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai",
            AiPreset::Meta => "https://api.meta.ai/v1",
            AiPreset::OpenAiCompatible => "http://127.0.0.1:11434/v1",
            AiPreset::ClaudeCli | AiPreset::CodexCli | AiPreset::GeminiCli => "",
        }
    }

    /// 클라우드 프리셋의 기본 모델(출발점). 로컬 서버(OpenAI 호환)·CLI 는 `None` — 앱이 용도에 맞게 정한다(CLI 는 비우면 CLI 기본).
    pub fn hosted_default_model(self) -> Option<&'static str> {
        match self {
            AiPreset::Anthropic => Some("claude-sonnet-5-5"),
            AiPreset::OpenAi => Some("gpt-5-mini"),
            AiPreset::Gemini => Some("gemini-2.5-flash"),
            AiPreset::Meta => Some("muse-spark-1.1"),
            AiPreset::OpenAiCompatible | AiPreset::ClaudeCli | AiPreset::CodexCli | AiPreset::GeminiCli => None,
        }
    }

    /// 새 프리셋의 기본 effort. Meta Muse Spark 는 기본 effort 로 짧은 한도를 추론에 다 써서 답이 빈다(`minimal`).
    pub fn default_effort(self) -> Option<&'static str> {
        match self {
            AiPreset::Meta => Some("minimal"),
            _ => None,
        }
    }

    /// 키 저장소 계정(서비스 이름은 앱이 정한다). 예전 두 계정 이름 `ai:anthropic`·`ai:openai_compatible`은 그대로다.
    /// CLI 는 저장할 비밀이 없어 읽지도 쓰지도 않는다([`AiPreset::HTTP`]만 키 저장소를 돈다).
    pub fn secret_account(self) -> &'static str {
        match self {
            AiPreset::Anthropic => "ai:anthropic",
            AiPreset::OpenAi => "ai:openai",
            AiPreset::Gemini => "ai:gemini",
            AiPreset::Meta => "ai:meta",
            AiPreset::OpenAiCompatible => "ai:openai_compatible",
            AiPreset::ClaudeCli => "ai:claude_cli",
            AiPreset::CodexCli => "ai:codex_cli",
            AiPreset::GeminiCli => "ai:gemini_cli",
        }
    }

    /// 키가 꼭 있어야 하는가. OpenAI 호환은 로컬 서버(127.0.0.1·localhost)면 없어도 된다. CLI 는 늘 없음.
    pub fn requires_key(self, base_url: &str) -> bool {
        match self {
            AiPreset::ClaudeCli | AiPreset::CodexCli | AiPreset::GeminiCli => false,
            AiPreset::OpenAiCompatible => !is_local_url(base_url),
            _ => true,
        }
    }
}

/// 루프백 주소인가(`http(s)://127.0.0.1`·`localhost`·`[::1]`).
pub fn is_local_url(url: &str) -> bool {
    let t = url.trim();
    let Some(rest) = t.strip_prefix("http://").or_else(|| t.strip_prefix("https://")) else { return false };
    let host = if let Some(v6) = rest.strip_prefix('[') { v6.split(']').next().unwrap_or("") } else { rest.split([':', '/']).next().unwrap_or("") };
    matches!(host.to_ascii_lowercase().as_str(), "127.0.0.1" | "localhost" | "::1")
}

/// 비밀처럼 보이는 글이 모델 칸·주소 칸에 들어가지 않게(사용자가 키를 잘못된 칸에 붙여 넣는 실수) 거른다.
pub fn looks_like_key(text: &str) -> bool {
    let t = text.trim();
    t.starts_with("sk-") || t.starts_with("sk_") || t.starts_with("AIza") || (t.len() >= 40 && !t.contains(['/', ':', '.']))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_have_unique_keys_accounts_and_round_trip() {
        let mut keys: Vec<_> = AiPreset::EVERY.iter().map(|p| p.key()).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), 8);
        let mut acc: Vec<_> = AiPreset::EVERY.iter().map(|p| p.secret_account()).collect();
        acc.sort();
        acc.dedup();
        assert_eq!(acc.len(), 8);
        for p in AiPreset::EVERY {
            assert_eq!(AiPreset::from_key(p.key()), Some(p));
            assert!(p.secret_account().starts_with("ai:"));
        }
        assert_eq!(AiPreset::from_key("open_ai_compatible"), Some(AiPreset::OpenAiCompatible));
        assert!(AiPreset::CLI.iter().all(|p| p.is_cli() && p.cli_program().is_some() && p.cli_dialect().is_some() && !p.requires_key("")));
        assert!(AiPreset::HTTP.iter().all(|p| !p.is_cli() && p.cli_dialect().is_none()));
    }

    /// Gemini CLI: MDStudio 가 제 프리셋으로 저장하던 이름·계정 그대로, CLI 차례는 Claude → Codex → Gemini.
    #[test]
    fn gemini_cli_keeps_the_mdstudio_names() {
        let g = AiPreset::GeminiCli;
        assert_eq!((g.key(), g.secret_account(), g.product(), g.vendor()), ("gemini_cli", "ai:gemini_cli", "Gemini CLI", "Google"));
        assert_eq!((g.cli_dialect(), g.cli_program()), (Some(CliDialect::Gemini), Some("gemini")));
        assert!(g.is_cli() && g.kind() == ProviderKind::Cli && !g.requires_key("") && g.default_base_url().is_empty() && g.hosted_default_model().is_none());
        assert_eq!(AiPreset::CLI, [AiPreset::ClaudeCli, AiPreset::CodexCli, AiPreset::GeminiCli]);
        assert_eq!(&AiPreset::EVERY[..AiPreset::HTTP.len()], &AiPreset::HTTP);
        assert_eq!(&AiPreset::EVERY[AiPreset::HTTP.len()..], &AiPreset::CLI);
        assert_eq!(serde_json::from_str::<AiPreset>("\"gemini_cli\"").unwrap(), g);
        // CLI 방언과 1:1
        assert!(CliDialect::EVERY.iter().all(|d| AiPreset::CLI.iter().filter(|p| p.cli_dialect() == Some(*d)).count() == 1));
    }

    #[test]
    fn kinds_match_protocols() {
        assert_eq!(AiPreset::Anthropic.kind(), ProviderKind::Anthropic);
        assert_eq!(AiPreset::Gemini.kind(), ProviderKind::OpenAiCompatible);
        assert_eq!(AiPreset::CodexCli.kind(), ProviderKind::Cli);
        assert!(AiPreset::HTTP.iter().filter(|p| **p != AiPreset::OpenAiCompatible).all(|p| p.hosted_default_model().is_some()));
    }

    #[test]
    fn serde_names_are_the_settings_names() {
        #[derive(Serialize, Deserialize)]
        struct W {
            p: AiPreset,
        }
        for p in AiPreset::EVERY {
            let text = toml_edit::ser::to_string(&W { p }).unwrap();
            assert!(text.contains(&format!("\"{}\"", p.key())), "{text}");
        }
        let w: W = toml_edit::de::from_str("p = \"open_ai_compatible\"").unwrap();
        assert_eq!(w.p, AiPreset::OpenAiCompatible);
    }

    #[test]
    fn local_server_needs_no_key() {
        assert!(!AiPreset::OpenAiCompatible.requires_key("http://127.0.0.1:11434/v1"));
        assert!(!AiPreset::OpenAiCompatible.requires_key("http://localhost:1234/v1"));
        assert!(AiPreset::OpenAiCompatible.requires_key("https://api.example.com/v1"));
        assert!(AiPreset::Anthropic.requires_key("http://127.0.0.1:9"));
        assert!(!is_local_url("http://127.0.0.1.evil.com/") && is_local_url("http://[::1]:8080"));
    }

    #[test]
    fn key_shaped_text_is_caught() {
        assert!(looks_like_key("sk-abc") && looks_like_key("AIzaSy123"));
        assert!(!looks_like_key("claude-sonnet-5-5") && !looks_like_key("http://127.0.0.1:11434/v1"));
    }
}
