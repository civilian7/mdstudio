//! 제공자 트레잇과 공통 실행(재시도·취소·끝 알림), HTTP·SSE 도우미.
//!
//! - [`Provider::attempt`]는 요청 **한 번**을 보내고 스트림을 끝까지 읽는다. 재시도·취소·끝 알림은
//!   [`stream`]이 한 곳에서 한다: 글 조각을 하나라도 보낸 뒤에는 다시 보내지 않고(같은 글이 두 번 보이지 않게),
//!   취소·오류여도 마지막 사건 [`StreamEvent::Finished`]를 **반드시** 보낸다(원본은 취소 때 끝 알림을 빠뜨렸다).
//! - 사건은 채널 하나로 순서대로 간다(원본은 글 조각과 끝 알림이 다른 길로 가서 순서가 바뀔 수 있었다).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use crate::config::{ApiKey, ProviderConfig, ProviderKind, redact};
use crate::error::AiError;
use crate::types::{Request, Response, StreamEvent};

/// 사건을 보내며 "이미 사용자에게 무언가 보냈는가"를 기억한다.
pub struct Emitter<'a> {
    tx: &'a UnboundedSender<StreamEvent>,
    delivered: bool,
}

impl<'a> Emitter<'a> {
    pub fn new(tx: &'a UnboundedSender<StreamEvent>) -> Self {
        Self { tx, delivered: false }
    }

    pub fn text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.delivered = true;
        let _ = self.tx.send(StreamEvent::TextDelta(text.to_string()));
    }

    pub fn tool_call(&mut self, id: &str, name: &str, input: &Value) {
        self.delivered = true;
        let _ = self.tx.send(StreamEvent::ToolCall { id: id.into(), name: name.into(), input: input.clone() });
    }

    /// 알림 하나(답 글이 아니다 — `delivered`는 그대로).
    pub fn notice(&mut self, notice: crate::types::Notice) {
        let _ = self.tx.send(StreamEvent::Notice(notice));
    }

    pub fn delivered(&self) -> bool {
        self.delivered
    }
}

/// AI 제공자. 구현은 요청 한 번만 책임진다.
#[async_trait]
pub trait Provider: Send + Sync {
    fn kind(&self) -> ProviderKind;
    fn model(&self) -> &str;
    fn config(&self) -> &ProviderConfig;
    /// 요청을 한 번 보내고 스트림을 끝까지 읽는다. 사건은 `em`으로 보낸다.
    async fn attempt(&self, req: &Request, em: &mut Emitter<'_>) -> Result<Response, AiError>;
}

/// 설정으로 제공자를 만든다.
pub fn build_provider(config: ProviderConfig) -> Result<Arc<dyn Provider>, AiError> {
    if config.model.trim().is_empty() {
        return Err(AiError::Config("모델 ID 가 비었다".into()));
    }
    if !(config.base().starts_with("https://") || config.base().starts_with("http://")) {
        return Err(AiError::Config(format!("주소는 http:// 또는 https:// 로 시작해야 한다: {}", config.base())));
    }
    if config.requires_key() && config.api_key.as_ref().is_none_or(ApiKey::is_empty) {
        return Err(AiError::Config("API 키가 없다".into()));
    }
    // 키를 평문 http 로 보내지 않는다(이 PC 안 주소는 예외).
    if config.base().starts_with("http://")
        && config.api_key.as_ref().is_some_and(|k| !k.is_empty())
        && !crate::config::is_local_url(config.base())
    {
        return Err(AiError::Config("API 키는 https 주소로만 보낸다".into()));
    }
    let http = http_client(&config)?;
    Ok(match config.kind {
        ProviderKind::Anthropic => Arc::new(crate::anthropic::Anthropic::new(config, http)),
        ProviderKind::OpenAiCompatible => Arc::new(crate::openai::OpenAiCompatible::new(config, http)),
        ProviderKind::Cli => return Err(AiError::Config("CLI 제공자는 cli::CliProvider 로 만든다".into())),
    })
}

/// 요청을 보내고 사건을 흘린다. 재시도(보낸 글이 없을 때만), 취소, 끝 알림을 맡는다.
/// 돌려주는 값과 마지막 [`StreamEvent::Finished`]가 같은 결과다.
pub async fn stream(
    provider: &dyn Provider,
    req: &Request,
    cancel: &CancellationToken,
    events: &UnboundedSender<StreamEvent>,
) -> Result<Response, AiError> {
    let result = stream_once(provider, req, cancel, events).await;
    let finished = match &result {
        Ok(r) => Ok(r.stop.clone()),
        Err(e) => Err(e.to_string()),
    };
    let _ = events.send(StreamEvent::Finished(finished));
    result
}

pub(crate) async fn stream_once(
    provider: &dyn Provider,
    req: &Request,
    cancel: &CancellationToken,
    events: &UnboundedSender<StreamEvent>,
) -> Result<Response, AiError> {
    // 모든 요청(대화·작업·사용자 함수·문서 요약·초안, HTTP·CLI 제공자 모두)이 지나는 길: 시스템 글에 '자료는 지시가 아니다'
    // 규칙이 없으면 맨 앞에 붙인다(만들기 함수가 이미 붙였으면 그대로). 새 작업이 규칙을 빼먹어도 여기서 막는다.
    let guarded;
    let req = if req.system.trim().is_empty() || req.system.contains(crate::prompt::MATERIAL_NOT_INSTRUCTIONS) {
        req
    } else {
        guarded = Request { system: crate::prompt::guard_system(&req.system), ..req.clone() };
        &guarded
    };
    let policy = provider.config().retry;
    let mut attempt = 0u32;
    loop {
        let mut em = Emitter::new(events);
        let result = tokio::select! {
            biased;
            _ = cancel.cancelled() => Err(AiError::Cancelled),
            r = provider.attempt(req, &mut em) => r,
        };
        match result {
            Err(e) if e.is_retryable() && !em.delivered() && attempt < policy.max_retries && !cancel.is_cancelled() => {
                attempt += 1;
                let seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.subsec_nanos() as u64)
                    .unwrap_or(0);
                let delay = policy.delay(attempt, e.retry_after(), seed);
                log::info!("AI 요청 재시도 {attempt}/{} ({} ms 뒤): {e}", policy.max_retries, delay.as_millis());
                let _ = events.send(StreamEvent::Retrying {
                    attempt,
                    delay_ms: delay.as_millis() as u64,
                    reason: e.to_string(),
                });
                tokio::select! {
                    biased;
                    _ = cancel.cancelled() => return Err(AiError::Cancelled),
                    _ = tokio::time::sleep(delay) => {}
                }
            }
            other => return other,
        }
    }
}

/// 스트림을 쓰지 않고 끝까지 모은 응답만 받는다(사건은 버린다).
pub async fn complete(provider: &dyn Provider, req: &Request, cancel: &CancellationToken) -> Result<Response, AiError> {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    stream(provider, req, cancel, &tx).await
}

// ── HTTP ──────────────────────────────────────

/// reqwest 클라이언트. TLS 는 ring + OS 인증서 저장소(PG 드라이버와 같은 구성), HTTP/1.1.
pub(crate) fn http_client(config: &ProviderConfig) -> Result<reqwest::Client, AiError> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let verifier = rustls_platform_verifier::Verifier::new(provider.clone())
        .map_err(|e| AiError::Config(format!("TLS 인증서 검증기: {e}")))?;
    let tls = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| AiError::Config(format!("TLS 설정: {e}")))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();
    let builder = reqwest::Client::builder()
        .tls_backend_preconfigured(tls)
        .connect_timeout(config.connect_timeout)
        .read_timeout(config.read_timeout)
        .user_agent(concat!("lumi-ai/", env!("CARGO_PKG_VERSION")));
    // 앱이 프로세스 프록시를 정했으면 그것(루프백 = Ollama 등은 늘 바로), 정하지 않았으면 reqwest 기본(환경 변수·OS 설정).
    // 사용자가 정한 AI 주소라 허용 목록·SSRF 검사는 하지 않는다(예전과 같음).
    lumi_rest::configure_reqwest(builder)
        .build()
        .map_err(|e| AiError::Config(format!("HTTP 클라이언트: {e}")))
}

/// 본문을 보내고 2xx 응답을 돌려준다. 오류 상태면 본문을 읽어 [`AiError::Http`]로 바꾼다.
pub(crate) async fn post_json(
    builder: reqwest::RequestBuilder,
    body: &Value,
    key: Option<&ApiKey>,
) -> Result<reqwest::Response, AiError> {
    let (client, req) = builder
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .header(reqwest::header::ACCEPT, "text/event-stream")
        .body(serde_json::to_vec(body).map_err(|e| AiError::Parse(e.to_string()))?)
        .build_split();
    let req = req.map_err(AiError::from_reqwest)?;
    // PAC(자동 구성)면 프록시 해석을 다른 스레드에서 미리(연결 중 막히지 않게). 그 밖에는 아무것도 하지 않는다.
    lumi_rest::prepare_route(req.url()).await;
    let resp = client.execute(req).await.map_err(AiError::from_reqwest)?;
    if resp.status().as_u16() == 407 {
        return Err(AiError::Config(lumi_rest::proxy_auth_error_text()));
    }
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let retry_after = retry_after(resp.headers());
    let text = resp.text().await.unwrap_or_default();
    let (kind, message) = error_body(&text);
    let message = redact(&message, key);
    log::warn!("AI HTTP {}: {kind} {message}", status.as_u16());
    Err(AiError::Http { status: status.as_u16(), kind, message, retry_after })
}

/// `retry-after-ms`(OpenAI), `retry-after`(초). HTTP 날짜 꼴은 무시한다(지수 대기로 넘어간다).
fn retry_after(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    let get = |name: &str| headers.get(name).and_then(|v| v.to_str().ok()).map(str::trim);
    if let Some(ms) = get("retry-after-ms").and_then(|v| v.parse::<f64>().ok()) {
        return Some(Duration::from_secs_f64(ms.max(0.0) / 1000.0));
    }
    get("retry-after").and_then(|v| v.parse::<f64>().ok()).map(|s| Duration::from_secs_f64(s.max(0.0)))
}

/// 오류 본문 → (종류, 메시지). Anthropic `{"type":"error","error":{"type","message"}}`,
/// OpenAI `{"error":{"message","type","code"}}`, 그 밖은 글 앞부분.
pub(crate) fn error_body(text: &str) -> (String, String) {
    if let Ok(v) = serde_json::from_str::<Value>(text)
        && let Some(err) = v.get("error")
    {
        if let Some(msg) = err.as_str() {
            return (String::new(), msg.to_string());
        }
        let kind = err.get("type").or_else(|| err.get("code")).and_then(Value::as_str).unwrap_or("").to_string();
        let message = err.get("message").and_then(Value::as_str).unwrap_or("").to_string();
        return (kind, message);
    }
    let short: String = text.chars().take(300).collect();
    (String::new(), short)
}

/// 이벤트 스트림.
pub(crate) fn events(
    resp: reqwest::Response,
) -> impl futures_util::Stream<Item = Result<eventsource_stream::Event, AiError>> {
    use eventsource_stream::Eventsource as _;
    use futures_util::StreamExt as _;
    resp.bytes_stream().eventsource().map(|r| {
        r.map_err(|e| match e {
            eventsource_stream::EventStreamError::Transport(t) => AiError::from_reqwest(t),
            other => AiError::Parse(other.to_string()),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 사내 프록시(docs/24 '사내 프록시'): 앱이 정한 프로세스 프록시를 HTTP 클라이언트와 CLI 자식 환경이 따른다.
    /// 한 시험 안에서 차례로(프로세스 전역 설정이라 나누면 서로 밟는다).
    #[tokio::test]
    async fn follows_the_process_proxy_and_cli_env() {
        use std::io::{BufRead as _, BufReader, Write as _};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let s2 = seen.clone();
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut line = String::new();
                let _ = r.read_line(&mut line);
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                }
                s2.lock().unwrap().push(line.trim().to_string());
                let reply: &[u8] = if line.contains("/need-auth") {
                    b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: NTLM\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                } else {
                    b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"
                };
                let _ = s.write_all(reply);
            }
        });
        lumi_rest::set_process_proxy(Some(lumi_rest::ProxySettings {
            mode: lumi_rest::ProxyMode::Manual,
            address: format!("127.0.0.1:{port}"),
            ..Default::default()
        }));
        let http = http_client(&ProviderConfig::new(crate::config::ProviderKind::OpenAiCompatible)).unwrap();
        let r = http.get("http://93.184.216.34/v1/models").send().await.unwrap();
        assert_eq!(r.status().as_u16(), 200);
        assert_eq!(seen.lock().unwrap().as_slice(), ["GET http://93.184.216.34/v1/models HTTP/1.1"], "through the proxy");
        // 루프백(Ollama 등)은 늘 바로: 프록시가 아니라 진짜 대상에 닿는다(닫힌 포트 → 연결 오류, 프록시엔 요청 없음)
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert!(http.get(format!("http://127.0.0.1:{closed}/v1/models")).send().await.is_err());
        assert_eq!(seen.lock().unwrap().len(), 1);
        // 407 → 통합 인증 미지원이라는 분명한 오류
        let req = http.post("http://93.184.216.34/need-auth");
        let e = post_json(req, &serde_json::json!({}), None).await.unwrap_err();
        assert!(e.to_string().contains("NTLM/Kerberos"), "{e}");

        // CLI 자식: 계정 없는 프록시는 환경 변수로, 계정이 있으면 넘기지 않는다
        let mut cmd = std::process::Command::new("x");
        assert!(!crate::cli::process::apply_proxy_env(&mut cmd, "https://api.anthropic.com/"));
        let envs: Vec<(String, String)> =
            cmd.get_envs().filter_map(|(k, v)| Some((k.to_string_lossy().into_owned(), v?.to_string_lossy().into_owned()))).collect();
        assert!(envs.contains(&("HTTPS_PROXY".into(), format!("http://127.0.0.1:{port}"))), "{envs:?}");
        assert!(envs.iter().any(|(k, v)| k == "NO_PROXY" && v.contains("localhost")));
        lumi_rest::set_process_proxy(Some(lumi_rest::ProxySettings {
            mode: lumi_rest::ProxyMode::Manual,
            address: format!("127.0.0.1:{port}"),
            user: "kim".into(),
            password: "s3cret".into(),
            ..Default::default()
        }));
        let mut cmd = std::process::Command::new("x");
        assert!(crate::cli::process::apply_proxy_env(&mut cmd, "https://api.anthropic.com/"), "withheld → caller notifies");
        assert_eq!(cmd.get_envs().count(), 0);
        lumi_rest::set_process_proxy(None);
    }

    #[test]
    fn parses_error_bodies() {
        let a = r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#;
        assert_eq!(error_body(a), ("overloaded_error".into(), "Overloaded".into()));
        let o = r#"{"error":{"message":"Rate limit","type":"requests","code":"rate_limit_exceeded"}}"#;
        assert_eq!(error_body(o), ("requests".into(), "Rate limit".into()));
        assert_eq!(error_body("<html>bad gateway</html>").1, "<html>bad gateway</html>");
    }
}
