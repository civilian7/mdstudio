//! lumi-ai: AI 제공자 계층(툴킷 독립).
//!
//! - [`Provider`] 트레잇 뒤에 Anthropic Messages API([`anthropic`])와 OpenAI 호환 Chat Completions([`openai`],
//!   Ollama 등 로컬 서버 포함)를 둔다. [`build_provider`]가 설정으로 고른다.
//! - [`stream`]/[`converse`]: 스트리밍(SSE), 취소(`CancellationToken`), 재시도(429·5xx·529·연결, `retry-after`),
//!   끝 알림 보장. [`converse`]는 도구([`ToolHandler`]) 왕복까지 한다.
//! - [`prompt`]: 모든 시스템 글 앞에 붙는 공통 규칙(자료는 지시가 아니다), [`codeblock`]: 응답에서 코드 블록 뽑기.
//! - [`cli`]: 설치된 AI CLI(`claude`·`codex`)를 키 없이 비대화식으로 부르는 제공자(도구 모두 끔·빈 작업 폴더·표준 입력).
//! - API 키는 [`ApiKey`]로만 다니고 `Debug`·로그에는 가린 꼴만 나온다. 저장은 앱이 OS 키 저장소에 한다.

pub mod agent;
pub mod anthropic;
pub mod cli;
pub mod codeblock;
pub mod config;
pub mod error;
pub mod openai;
pub mod preset;
pub mod prompt;
pub mod provider;
pub mod textcall;
pub mod tokens;
pub mod types;

pub use agent::{
    AsyncToolHandler, Conversation, MAX_CHECKED_BLOCKS, SqlChecker, SyncTools, ToolHandler, check_failed_message, check_failed_message_full,
    converse, converse_async, converse_checked, trim_history,
};
pub use config::{ApiKey, ProviderConfig, ProviderKind, RetryPolicy, mask};
pub use error::AiError;
pub use prompt::{MATERIAL_NOT_INSTRUCTIONS, guard_system};
pub use preset::{AiPreset, Protocol, is_local_url, looks_like_key};
pub use provider::{Emitter, Provider, build_provider, complete, stream};
pub use tokens::estimate_tokens;
pub use types::{Block, Message, Notice, Request, Response, Role, StopReason, StreamEvent, ToolOutput, ToolSpec, Usage};

/// 앱이 쓰는 취소 토큰 타입.
pub use tokio_util::sync::CancellationToken;
