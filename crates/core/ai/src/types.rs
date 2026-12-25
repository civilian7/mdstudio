//! 제공자와 무관한 메시지·도구 호출 모델. 각 제공자가 자기 형식으로 바꾼다.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 메시지 역할. 시스템 지시는 [`Request::system`]에 따로 둔다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

/// 메시지 내용 조각.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Block {
    Text { text: String },
    /// 모델이 부른 도구. `input`은 JSON 객체.
    ///
    /// `extra`는 제공자가 호출에 붙여 보낸 **불투명 부가값**이다. 다음 요청의 같은 호출에 그대로 되돌려 보낸다.
    /// 예: Gemini(OpenAI 호환) 3 계열의 `extra_content.google.thought_signature`(되돌려 보내지 않으면 400).
    /// OpenAI 호환 제공자는 `{"extra_content": …}` 꼴로 담고 보낼 때 tool_call 에 다시 붙인다. 다른 제공자는 무시한다.
    /// 없으면 직렬화하지 않는다(예전 대화 기록 파일과 같은 꼴).
    ToolUse {
        id: String,
        name: String,
        input: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        extra: Option<Value>,
    },
    /// 도구 결과(사용자 차례에 넣는다).
    ToolResult { tool_use_id: String, content: String, is_error: bool },
    /// 제공자 고유 블록(Anthropic `thinking`·`redacted_thinking` 등). 다음 요청에 **바꾸지 않고** 돌려준다.
    /// 다른 제공자는 버린다.
    Opaque { provider: String, raw: Value },
}

/// 대화 메시지 하나.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub content: Vec<Block>,
}

impl Message {
    pub fn user(text: impl Into<String>) -> Self {
        Self { role: Role::User, content: vec![Block::Text { text: text.into() }] }
    }

    pub fn assistant(text: impl Into<String>) -> Self {
        Self { role: Role::Assistant, content: vec![Block::Text { text: text.into() }] }
    }

    /// 글 조각을 이어 붙인 것.
    pub fn text(&self) -> String {
        self.content
            .iter()
            .filter_map(|b| match b {
                Block::Text { text } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    /// 이 메시지의 도구 호출들.
    pub fn tool_uses(&self) -> impl Iterator<Item = (&str, &str, &Value)> {
        self.content.iter().filter_map(|b| match b {
            Block::ToolUse { id, name, input, .. } => Some((id.as_str(), name.as_str(), input)),
            _ => None,
        })
    }
}

impl Block {
    /// 부가값 없는 도구 호출.
    pub fn tool_use(id: impl Into<String>, name: impl Into<String>, input: Value) -> Self {
        Self::ToolUse { id: id.into(), name: name.into(), input, extra: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 예전 대화 기록(부가값 칸 없음)을 그대로 읽고, 부가값이 없으면 칸을 쓰지 않는다.
    #[test]
    fn tool_use_extra_is_optional_in_json() {
        let old = serde_json::json!({"kind":"tool_use","id":"c1","name":"list_tables","input":{}});
        let b: Block = serde_json::from_value(old.clone()).unwrap();
        assert_eq!(b, Block::tool_use("c1", "list_tables", serde_json::json!({})));
        assert_eq!(serde_json::to_value(&b).unwrap(), old);
        let sig = Block::ToolUse {
            id: "c2".into(),
            name: "n".into(),
            input: serde_json::json!({}),
            extra: Some(serde_json::json!({"extra_content":{"google":{"thought_signature":"SIG"}}})),
        };
        let v = serde_json::to_value(&sig).unwrap();
        assert_eq!(v["extra"]["extra_content"]["google"]["thought_signature"], "SIG");
        assert_eq!(serde_json::from_value::<Block>(v).unwrap(), sig);
    }
}

/// 모델에게 알리는 도구(클라이언트가 실행한다).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    /// JSON Schema(객체).
    pub input_schema: Value,
}

/// 요청 하나.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Request {
    pub system: String,
    pub messages: Vec<Message>,
    pub tools: Vec<ToolSpec>,
    /// 없으면 제공자 설정값.
    pub max_tokens: Option<u32>,
}

/// 생성이 멈춘 까닭.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum StopReason {
    /// 정상 끝.
    EndTurn,
    /// 출력 한도에 닿아 잘렸다(사용자에게 알린다).
    MaxTokens,
    /// 도구를 불렀다.
    ToolUse,
    /// 안전 분류기가 거절했다.
    Refusal,
    /// 그 밖(제공자가 보낸 값).
    Other(String),
}

impl StopReason {
    pub fn from_anthropic(s: &str) -> Self {
        match s {
            "end_turn" | "stop_sequence" => Self::EndTurn,
            "max_tokens" => Self::MaxTokens,
            "tool_use" => Self::ToolUse,
            "refusal" => Self::Refusal,
            other => Self::Other(other.to_string()),
        }
    }

    pub fn from_openai(s: &str) -> Self {
        match s {
            "stop" => Self::EndTurn,
            "length" => Self::MaxTokens,
            "tool_calls" | "function_call" => Self::ToolUse,
            "content_filter" => Self::Refusal,
            other => Self::Other(other.to_string()),
        }
    }
}

/// 토큰 사용량(제공자가 알려 준 값).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Usage {
    /// 프롬프트 전체(캐시에서 읽거나 캐시에 쓴 몫 포함).
    pub input_tokens: u64,
    pub output_tokens: u64,
    /// `input_tokens` 중 캐시에서 읽은 몫.
    pub cache_read_tokens: u64,
}

impl Usage {
    pub fn add(&mut self, other: Usage) {
        self.input_tokens += other.input_tokens;
        self.output_tokens += other.output_tokens;
        self.cache_read_tokens += other.cache_read_tokens;
    }
}

/// 끝난 응답.
#[derive(Debug, Clone, PartialEq)]
pub struct Response {
    pub message: Message,
    pub stop: StopReason,
    pub usage: Usage,
    /// 실제로 답한 모델(대체 모델로 넘어갔으면 그 이름).
    pub model: Option<String>,
}

/// [`StreamEvent::Notice`] 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// 사내 프록시에 계정·암호가 있어 CLI 자식 프로세스에 프록시 환경 변수를 넘기지 않았다(환경 변수는 다른 프로세스가 볼 수 있다).
    ProxyCredentialsWithheld,
}

/// 스트리밍 중 알림. 한 채널로 순서대로 오고, 마지막은 늘 [`StreamEvent::Finished`]다(취소·오류도).
#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    /// 글 조각.
    TextDelta(String),
    /// 도구 호출 하나가 다 모였다.
    ToolCall { id: String, name: String, input: Value },
    /// 끝난 답을 검토해 한 번 더 묻는다([`crate::agent::ToolHandler::review`]). 앞 답 다음에 고친 답이 이어진다.
    /// SQL 검사 실패로 되묻을 때는 바로 앞에 [`StreamEvent::CheckFailed`]가 온다.
    Reviewing,
    /// 끝난 답의 SQL 을 실행하지 않고 검사하기 시작한다([`crate::agent::SqlChecker`]).
    Checking,
    /// SQL 검사가 DB 오류를 냈다(오류 글). 곧 [`StreamEvent::Reviewing`]이 오고 고친 답이 이어진다.
    CheckFailed(String),
    /// 재시도한다(시도 번호 1부터, 기다릴 시간).
    Retrying { attempt: u32, delay_ms: u64, reason: String },
    /// 알릴 일(답은 그대로 이어진다). 화면 문구는 앱이 고른다.
    Notice(Notice),
    /// 끝(성공이면 `Ok`).
    Finished(Result<StopReason, String>),
}

/// 도구 결과.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutput {
    pub content: String,
    pub is_error: bool,
}
