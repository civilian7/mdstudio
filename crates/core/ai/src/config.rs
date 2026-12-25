//! 제공자 설정, API 키(가림), 재시도 정책.

use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// 제공자 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    /// Anthropic Messages API(`/v1/messages`).
    #[default]
    Anthropic,
    /// OpenAI 호환 Chat Completions(`/chat/completions`): OpenAI, Ollama(`http://127.0.0.1:11434/v1`), LM Studio, vLLM …
    /// 설정 값은 [`ProviderKind::key`]와 같은 `openai_compatible`(snake_case 자동 이름 `open_ai_compatible`도 읽는다).
    #[serde(rename = "openai_compatible", alias = "open_ai_compatible")]
    OpenAiCompatible,
    /// 이 PC 에 설치된 AI CLI(`claude`·`codex`)를 비대화식으로 부른다([`crate::cli::CliProvider`]). HTTP·키 없음.
    /// [`crate::build_provider`]로 만들지 않는다(실행 파일·호출 계획이 따로 필요하다). [`ProviderKind::ALL`]에 넣지 않는다.
    Cli,
}

impl ProviderKind {
    pub const ALL: [ProviderKind; 2] = [ProviderKind::Anthropic, ProviderKind::OpenAiCompatible];

    pub fn key(self) -> &'static str {
        match self {
            ProviderKind::Anthropic => "anthropic",
            ProviderKind::OpenAiCompatible => "openai_compatible",
            ProviderKind::Cli => "cli",
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            ProviderKind::Anthropic => "https://api.anthropic.com",
            ProviderKind::OpenAiCompatible => "https://api.openai.com/v1",
            ProviderKind::Cli => "",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            ProviderKind::Anthropic => "claude-sonnet-5-5",
            ProviderKind::OpenAiCompatible => "gpt-5",
            // 비우면 CLI 기본 모델
            ProviderKind::Cli => "",
        }
    }

    /// 키 저장소 계정 이름(서비스는 앱이 정한다).
    pub fn secret_account(self) -> &'static str {
        match self {
            ProviderKind::Anthropic => "ai:anthropic",
            ProviderKind::OpenAiCompatible => "ai:openai_compatible",
            // 저장할 비밀이 없다(CLI 가 자기 로그인을 쓴다). 이 계정에는 아무것도 쓰지 않는다.
            ProviderKind::Cli => "ai:cli",
        }
    }
}

/// API 키. `Debug`·`Display`는 가린 값만 보인다(로그에 새지 않게).
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    pub fn new(key: impl Into<String>) -> Self {
        Self(key.into().trim().to_string())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// 화면·로그용 가린 꼴: 앞 4자 + … + 끝 4자(짧으면 모두 가림).
    pub fn masked(&self) -> String {
        mask(&self.0)
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ApiKey({})", self.masked())
    }
}

impl fmt::Display for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.masked())
    }
}

/// 비밀 글을 가린다.
pub fn mask(secret: &str) -> String {
    let chars: Vec<char> = secret.chars().collect();
    if chars.len() <= 12 {
        return "•".repeat(chars.len().min(8));
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}…{tail}")
}

/// 글 안에 키가 있으면 가린다(오류 본문을 로그에 남기기 전에).
pub fn redact(text: &str, key: Option<&ApiKey>) -> String {
    match key {
        Some(k) if k.0.len() >= 8 => text.replace(&k.0, &k.masked()),
        _ => text.to_string(),
    }
}

/// 재시도 정책: 지수 대기 + 흔들기, `retry-after` 우선. 스트림이 글을 보내기 시작한 뒤에는 다시 보내지 않는다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RetryPolicy {
    /// 첫 시도 뒤 최대 재시도 수.
    pub max_retries: u32,
    pub base_delay: Duration,
    pub max_delay: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self { max_retries: 3, base_delay: Duration::from_millis(800), max_delay: Duration::from_secs(20) }
    }
}

impl RetryPolicy {
    pub fn none() -> Self {
        Self { max_retries: 0, ..Self::default() }
    }

    /// `attempt`(1부터)번째 재시도 전에 기다릴 시간. `seed`는 흔들기용(시각 등).
    pub fn delay(&self, attempt: u32, retry_after: Option<Duration>, seed: u64) -> Duration {
        if let Some(ra) = retry_after {
            return ra.min(self.max_delay.max(Duration::from_secs(60)));
        }
        let exp = self.base_delay.saturating_mul(1u32 << attempt.saturating_sub(1).min(16));
        let capped = exp.min(self.max_delay);
        // 0.75 ~ 1.0 배 흔들기(같은 순간 몰린 클라이언트를 흩는다)
        let jitter = 750 + (seed % 251);
        capped.mul_f64(jitter as f64 / 1000.0)
    }
}

/// 제공자 설정(키 제외 값은 설정 파일에 저장한다).
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderConfig {
    pub kind: ProviderKind,
    /// 끝 `/`는 무시한다.
    pub base_url: String,
    pub model: String,
    pub api_key: Option<ApiKey>,
    pub max_tokens: u32,
    /// 보내지 않으면 모델 기본값(Claude 5 세대 이상은 기본값이 아니면 400 이라 기본은 보내지 않는다).
    pub temperature: Option<f32>,
    /// Anthropic `output_config.effort`(`low`…`max`). 없으면 모델 기본.
    pub effort: Option<String>,
    /// Anthropic 서버 쪽 대체 모델(`fallbacks: "default"`). api.anthropic.com 일 때만 보낸다.
    pub fallbacks: bool,
    pub connect_timeout: Duration,
    /// 바이트 사이 최대 대기(스트림이 멈췄다고 볼 시간).
    pub read_timeout: Duration,
    pub retry: RetryPolicy,
}

impl ProviderConfig {
    pub fn new(kind: ProviderKind) -> Self {
        Self {
            kind,
            base_url: kind.default_base_url().to_string(),
            model: kind.default_model().to_string(),
            api_key: None,
            max_tokens: 16_000,
            temperature: None,
            effort: None,
            fallbacks: true,
            connect_timeout: Duration::from_secs(10),
            read_timeout: Duration::from_secs(120),
            retry: RetryPolicy::default(),
        }
    }

    pub(crate) fn base(&self) -> &str {
        self.base_url.trim().trim_end_matches('/')
    }

    /// 키가 꼭 있어야 하는가. OpenAI 호환은 로컬 서버(Ollama 등)라면 없어도 된다.
    pub fn requires_key(&self) -> bool {
        match self.kind {
            ProviderKind::Anthropic => true,
            ProviderKind::OpenAiCompatible => !is_local_url(self.base()),
            ProviderKind::Cli => false,
        }
    }
}

/// 온도 값(JSON). f32 를 그대로 넣으면 0.1 이 `0.10000000149011612`로 가므로 소수 넷째 자리로 맞춘다.
pub(crate) fn temperature_json(t: f32) -> serde_json::Value {
    serde_json::json!((f64::from(t) * 10_000.0).round() / 10_000.0)
}

/// 이 PC 안 주소인가(로컬 모델 서버).
pub fn is_local_url(url: &str) -> bool {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let host = rest.split(['/', ':']).next().unwrap_or("");
    matches!(host, "127.0.0.1" | "localhost" | "[::1]" | "::1") || rest.starts_with("[::1]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_kind_serde_matches_key() {
        for k in ProviderKind::ALL {
            assert_eq!(serde_json::to_value(k).unwrap(), serde_json::json!(k.key()));
            assert_eq!(serde_json::from_value::<ProviderKind>(serde_json::json!(k.key())).unwrap(), k);
        }
        let old: ProviderKind = serde_json::from_value(serde_json::json!("open_ai_compatible")).unwrap();
        assert_eq!(old, ProviderKind::OpenAiCompatible);
    }

    #[test]
    fn key_is_masked_in_debug_and_display() {
        let k = ApiKey::new("sk-ant-api03-ABCDEFGHIJKLMNOP-xyz9");
        assert_eq!(k.masked(), "sk-a…xyz9");
        assert!(!format!("{k:?}").contains("ABCDEFG"));
        assert!(!format!("{k}").contains("ABCDEFG"));
        assert_eq!(mask("short"), "•••••");
        let body = "invalid x-api-key sk-ant-api03-ABCDEFGHIJKLMNOP-xyz9 given";
        assert!(!redact(body, Some(&k)).contains("ABCDEFG"));
    }

    #[test]
    fn retry_delay_grows_and_honors_retry_after() {
        let p = RetryPolicy::default();
        let d1 = p.delay(1, None, 0);
        let d3 = p.delay(3, None, 0);
        assert!(d3 > d1, "{d1:?} {d3:?}");
        assert!(p.delay(10, None, 250) <= p.max_delay);
        assert_eq!(p.delay(1, Some(Duration::from_secs(7)), 0), Duration::from_secs(7));
    }

    #[test]
    fn local_urls_need_no_key() {
        let mut c = ProviderConfig::new(ProviderKind::OpenAiCompatible);
        assert!(c.requires_key());
        c.base_url = "http://127.0.0.1:11434/v1/".into();
        assert!(!c.requires_key());
        c.base_url = "http://localhost:1234/v1".into();
        assert!(!c.requires_key());
        assert!(ProviderConfig::new(ProviderKind::Anthropic).requires_key());
    }
}
