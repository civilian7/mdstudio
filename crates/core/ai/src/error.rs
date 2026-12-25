//! 오류. 재시도할 수 있는지(429·5xx·529·연결)를 구별한다.

use std::time::Duration;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum AiError {
    /// 설정이 틀렸다(키 없음, 주소 잘못).
    #[error("AI 설정 오류: {0}")]
    Config(String),
    /// 서버가 오류 상태를 돌려줬다.
    #[error("HTTP {status} {kind}: {message}")]
    Http {
        status: u16,
        /// 제공자 오류 종류(`rate_limit_error`, `overloaded_error` …). 모르면 빈 글.
        kind: String,
        message: String,
        /// `retry-after` 머리글.
        retry_after: Option<Duration>,
    },
    /// 스트림 안에서 온 오류 사건.
    #[error("AI 응답 오류 {kind}: {message}")]
    Stream { kind: String, message: String },
    /// 연결·전송 실패.
    #[error("연결 실패: {0}")]
    Network(String),
    /// 시간 초과.
    #[error("시간 초과: {0}")]
    Timeout(String),
    /// 응답을 해석하지 못했다.
    #[error("응답 해석 실패: {0}")]
    Parse(String),
    /// 사용자가 취소했다.
    #[error("취소됨")]
    Cancelled,
}

impl AiError {
    /// 같은 요청을 다시 보내도 되는가. 4xx(429 빼고)는 다시 보내도 같다.
    pub fn is_retryable(&self) -> bool {
        match self {
            AiError::Http { status, .. } => matches!(status, 408 | 409 | 429) || *status >= 500,
            AiError::Stream { kind, .. } => matches!(kind.as_str(), "overloaded_error" | "rate_limit_error" | "api_error"),
            AiError::Network(_) | AiError::Timeout(_) => true,
            AiError::Config(_) | AiError::Parse(_) | AiError::Cancelled => false,
        }
    }

    /// 서버가 요구한 대기 시간.
    pub fn retry_after(&self) -> Option<Duration> {
        match self {
            AiError::Http { retry_after, .. } => *retry_after,
            _ => None,
        }
    }

    /// 인증 문제(키를 다시 넣게 안내한다).
    pub fn is_auth(&self) -> bool {
        matches!(self, AiError::Http { status: 401 | 403, .. })
    }

    pub(crate) fn from_reqwest(e: reqwest::Error) -> Self {
        // 메시지에 URL 이 들어갈 수 있지만 키는 머리글에만 있으므로 새지 않는다.
        // 사내 프록시가 CONNECT 에 407(인증 요구)로 답했다: 원인별 분명한 글(통합 인증 중계기가 거절당했으면 그 글, 아니면 계정·통합 인증 꺼짐)
        let mut cur: Option<&(dyn std::error::Error + 'static)> = Some(&e);
        while let Some(x) = cur {
            if x.to_string().contains("proxy authorization required") {
                return AiError::Config(lumi_rest::proxy_auth_error_text());
            }
            cur = x.source();
        }
        if e.is_timeout() {
            AiError::Timeout(e.to_string())
        } else {
            AiError::Network(e.to_string())
        }
    }
}
