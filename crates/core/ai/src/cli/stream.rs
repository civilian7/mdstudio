//! CLI 출력 읽기. Claude Code `--output-format stream-json`: 줄마다 JSON 사건
//! (`system`/`init`의 `model`, `stream_event`의 `content_block_delta`·`text_delta` 조각, `assistant` 메시지,
//! 마지막 `result`(`result` 글·`is_error`·`subtype`·`usage`·`stop_reason`)). `json`은 끝의 `result` 하나, `text`는 글 그대로.
//! 모르는 사건·JSON 이 아닌 줄은 무시한다(버전 차이에 견딘다).

use serde_json::Value;

use super::OutputMode;
use crate::error::AiError;
use crate::provider::Emitter;
use crate::types::{Message, Response, StopReason, Usage};

pub(crate) struct Parser {
    mode: OutputMode,
    /// 조각으로 이미 보낸 글.
    streamed: String,
    /// `assistant` 메시지 글.
    assistant: String,
    result: Option<Value>,
    model: Option<String>,
    /// text·json 모드의 출력 전체.
    raw: String,
    /// Gemini: 도구 호출이 있었다(다음 글 조각 앞에 단락을 나눈다).
    tool_break: bool,
    /// Gemini: 마지막 `error` 사건 글(`result`에 오류 글이 없을 때 쓴다).
    last_error: Option<String>,
}

/// 로그인이 필요해 보이는 글.
fn looks_auth(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    ["/login", "not logged in", "invalid api key", "authentication", "unauthorized", "please log in", "oauth token", "gemini_api_key"].iter().any(|w| t.contains(w))
}

/// Gemini CLI 가 로그인·키가 없을 때 끝내는 종료 코드(FatalAuthenticationError, 0.68.0 에서 실행으로 확인).
const GEMINI_AUTH_EXIT: i32 = 41;

fn short(text: &str) -> String {
    let t = text.trim();
    let mut s: String = t.chars().take(500).collect();
    if t.chars().count() > 500 {
        s.push('…');
    }
    s
}

impl Parser {
    pub(crate) fn new(mode: OutputMode) -> Self {
        Self { mode, streamed: String::new(), assistant: String::new(), result: None, model: None, raw: String::new(), tool_break: false, last_error: None }
    }

    /// 답 글을 따로 받았다(Codex `--output-last-message` 파일). 글 모드에서 표준 출력 대신 이것을 답으로 쓴다.
    pub(crate) fn set_final(&mut self, text: String) {
        if self.mode == OutputMode::Text {
            self.raw = text;
        }
    }

    pub(crate) fn line(&mut self, line: &str, em: &mut Emitter<'_>) {
        match self.mode {
            OutputMode::Text | OutputMode::Json => self.raw.push_str(line),
            OutputMode::StreamJson { .. } => {
                let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { return };
                self.event(v, em);
            }
            OutputMode::GeminiStreamJson => {
                let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { return };
                self.gemini_event(v, em);
            }
        }
    }

    /// Gemini CLI stream-json 사건(모듈 [`super::gemini`] 머리). 사용자 글(`role: user`)은 되풀이라 버린다.
    fn gemini_event(&mut self, v: Value, em: &mut Emitter<'_>) {
        match v.get("type").and_then(Value::as_str).unwrap_or("") {
            "init" => {
                if let Some(m) = v.get("model").and_then(Value::as_str) {
                    self.model = Some(m.to_string());
                }
            }
            "message" if v["role"] == "assistant" => {
                let Some(t) = v.get("content").and_then(Value::as_str).filter(|t| !t.is_empty()) else { return };
                // 도구 호출 앞뒤 글은 사이 없이 이어 오므로 단락을 나눈다
                if self.tool_break && !self.streamed.trim().is_empty() {
                    let sep = if self.streamed.ends_with("\n\n") {
                        ""
                    } else if self.streamed.ends_with('\n') {
                        "\n"
                    } else {
                        "\n\n"
                    };
                    if !sep.is_empty() {
                        self.streamed.push_str(sep);
                        em.text(sep);
                    }
                }
                self.tool_break = false;
                self.streamed.push_str(t);
                em.text(t);
            }
            "tool_use" => self.tool_break = true,
            "error" => {
                if let Some(m) = v.get("message").and_then(Value::as_str) {
                    self.last_error = Some(m.to_string());
                }
            }
            "result" => self.result = Some(v),
            _ => {}
        }
    }

    /// Gemini 끝: `result.status`가 error 면 오류(글은 `result.error.message` → 마지막 `error` 사건 → 표준 오류), 아니면 조각 모은 글.
    /// `result` 없이 끝났으면(로그인·키 없음은 종료 코드 41 + 표준 오류) 종료 오류.
    fn finish_gemini(self, exit_ok: bool, code: Option<i32>, stderr: &str, scrub: &dyn Fn(&str) -> String) -> Result<Response, AiError> {
        let auth = |text: &str| code == Some(GEMINI_AUTH_EXIT) || looks_auth(text);
        let Some(r) = &self.result else {
            if !exit_ok {
                let detail = if stderr.trim().is_empty() { self.last_error.clone().unwrap_or_default() } else { short(stderr) };
                let kind = if auth(&detail) { "authentication_error" } else { "cli_exit" };
                let code = code.map(|c| c.to_string()).unwrap_or_else(|| "?".into());
                return Err(AiError::Stream { kind: kind.into(), message: scrub(&format!("exit {code}: {detail}")) });
            }
            if self.streamed.trim().is_empty() {
                return Err(AiError::Stream { kind: "empty".into(), message: "빈 응답(글 없음)".into() });
            }
            return Ok(Response { message: Message::assistant(self.streamed), stop: StopReason::EndTurn, usage: Usage::default(), model: self.model });
        };
        if r.get("status").and_then(Value::as_str) == Some("error") {
            let body = r["error"]["message"].as_str().map(str::to_string).or_else(|| self.last_error.clone()).unwrap_or_else(|| short(stderr));
            let kind = if auth(&body) { "authentication_error".to_string() } else { r["error"]["type"].as_str().unwrap_or("cli_error").to_string() };
            return Err(AiError::Stream { kind, message: scrub(&short(&body)) });
        }
        let s = &r["stats"];
        let n = |k: &str| s.get(k).and_then(Value::as_u64).unwrap_or(0);
        let usage = Usage { input_tokens: n("input_tokens"), output_tokens: n("output_tokens"), cache_read_tokens: n("cached") };
        let model = self.model.clone().or_else(|| s.get("models").and_then(Value::as_object).and_then(|m| m.keys().next().cloned()));
        if self.streamed.trim().is_empty() {
            return Err(AiError::Stream { kind: "empty".into(), message: "빈 응답(글 없음)".into() });
        }
        Ok(Response { message: Message::assistant(self.streamed), stop: StopReason::EndTurn, usage, model })
    }

    fn event(&mut self, v: Value, em: &mut Emitter<'_>) {
        match v.get("type").and_then(Value::as_str).unwrap_or("") {
            "system" => {
                if let Some(m) = v.get("model").and_then(Value::as_str) {
                    self.model = Some(m.to_string());
                }
            }
            "stream_event" => {
                let ev = &v["event"];
                if ev["type"] == "content_block_delta" && ev["delta"]["type"] == "text_delta"
                    && let Some(t) = ev["delta"]["text"].as_str()
                {
                    self.streamed.push_str(t);
                    em.text(t);
                }
            }
            "assistant" => {
                let msg = &v["message"];
                if let Some(m) = msg.get("model").and_then(Value::as_str) {
                    self.model.get_or_insert_with(|| m.to_string());
                }
                if let Some(blocks) = msg.get("content").and_then(Value::as_array) {
                    for b in blocks {
                        if b["type"] == "text"
                            && let Some(t) = b["text"].as_str()
                        {
                            if !self.assistant.is_empty() && !self.assistant.ends_with('\n') {
                                self.assistant.push_str("\n\n");
                            }
                            self.assistant.push_str(t);
                        }
                    }
                }
            }
            "result" => self.result = Some(v),
            _ => {}
        }
    }

    pub(crate) fn finish(
        mut self,
        exit_ok: bool,
        code: Option<i32>,
        stderr: &str,
        em: &mut Emitter<'_>,
        scrub: &dyn Fn(&str) -> String,
    ) -> Result<Response, AiError> {
        if self.mode == OutputMode::GeminiStreamJson {
            return self.finish_gemini(exit_ok, code, stderr, scrub);
        }
        if self.mode == OutputMode::Json
            && let Ok(v) = serde_json::from_str::<Value>(self.raw.trim())
        {
            self.result = Some(v);
        }
        let mut usage = Usage::default();
        let mut stop = StopReason::EndTurn;
        let mut text = String::new();
        if let Some(r) = &self.result {
            let is_error = r.get("is_error").and_then(Value::as_bool).unwrap_or(false)
                || r.get("subtype").and_then(Value::as_str).is_some_and(|s| s.starts_with("error"));
            let body = r.get("result").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| {
                r.get("errors").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("; ")).unwrap_or_default()
            });
            if is_error {
                let kind = if looks_auth(&body) { "authentication_error".to_string() } else { r.get("subtype").and_then(Value::as_str).unwrap_or("cli_error").to_string() };
                return Err(AiError::Stream { kind, message: scrub(&short(&body)) });
            }
            let u = &r["usage"];
            let n = |k: &str| u.get(k).and_then(Value::as_u64).unwrap_or(0);
            usage = Usage {
                input_tokens: n("input_tokens") + n("cache_creation_input_tokens") + n("cache_read_input_tokens"),
                output_tokens: n("output_tokens"),
                cache_read_tokens: n("cache_read_input_tokens"),
            };
            if let Some(s) = r.get("stop_reason").and_then(Value::as_str) {
                stop = StopReason::from_anthropic(s);
            }
            if self.model.is_none() {
                self.model = r.get("modelUsage").and_then(Value::as_object).and_then(|m| m.keys().next().cloned());
            }
            text = body;
        }
        if text.trim().is_empty() {
            text = if !self.assistant.trim().is_empty() {
                std::mem::take(&mut self.assistant)
            } else if !self.streamed.trim().is_empty() {
                self.streamed.clone()
            } else if self.mode == OutputMode::Text {
                self.raw.trim().to_string()
            } else {
                String::new()
            };
        }
        if !exit_ok && self.result.is_none() {
            let detail = if stderr.trim().is_empty() { short(&self.raw) } else { short(stderr) };
            let kind = if looks_auth(stderr) || looks_auth(&text) { "authentication_error" } else { "cli_exit" };
            let code = code.map(|c| c.to_string()).unwrap_or_else(|| "?".into());
            return Err(AiError::Stream { kind: kind.into(), message: scrub(&format!("exit {code}: {detail}")) });
        }
        if text.trim().is_empty() {
            return Err(AiError::Stream { kind: "empty".into(), message: "빈 응답(글 없음)".into() });
        }
        if self.streamed.is_empty() {
            em.text(&text);
        }
        Ok(Response { message: Message::assistant(text), stop, usage, model: self.model })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::StreamEvent;

    fn run(mode: OutputMode, lines: &[&str], ok: bool) -> (Result<Response, AiError>, Vec<String>) {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut em = Emitter::new(&tx);
        let mut p = Parser::new(mode);
        for l in lines {
            p.line(&format!("{l}\n"), &mut em);
        }
        let r = p.finish(ok, Some(if ok { 0 } else { 1 }), "", &mut em, &|s| s.to_string());
        drop(tx);
        let mut chunks = Vec::new();
        while let Ok(StreamEvent::TextDelta(t)) = rx.try_recv() {
            chunks.push(t);
        }
        (r, chunks)
    }

    #[test]
    fn stream_json_chunks_and_result() {
        let lines = [
            r#"{"type":"system","subtype":"init","model":"claude-sonnet-5-5","tools":[]}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"```sql\nSELECT "}}}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"1\n```"}}}"#,
            "not json",
            r#"{"type":"assistant","message":{"model":"claude-sonnet-5-5","content":[{"type":"text","text":"```sql\nSELECT 1\n```"}]}}"#,
            r#"{"type":"result","subtype":"success","is_error":false,"result":"```sql\nSELECT 1\n```","stop_reason":"end_turn","usage":{"input_tokens":10,"cache_creation_input_tokens":5,"cache_read_input_tokens":100,"output_tokens":7}}"#,
        ];
        let (r, chunks) = run(OutputMode::StreamJson { partial: true }, &lines, true);
        let r = r.unwrap();
        assert_eq!(chunks.concat(), "```sql\nSELECT 1\n```", "조각만 한 번 보낸다");
        assert_eq!(r.message.text(), "```sql\nSELECT 1\n```");
        assert_eq!((r.usage.input_tokens, r.usage.output_tokens, r.usage.cache_read_tokens), (115, 7, 100));
        assert_eq!(r.model.as_deref(), Some("claude-sonnet-5-5"));
    }

    #[test]
    fn without_partials_text_is_sent_once_at_end() {
        let lines = [r#"{"type":"result","subtype":"success","is_error":false,"result":"OK","modelUsage":{"m1":{}}}"#];
        let (r, chunks) = run(OutputMode::StreamJson { partial: false }, &lines, true);
        assert_eq!(chunks, ["OK"]);
        assert_eq!(r.unwrap().model.as_deref(), Some("m1"));
        let (r, chunks) = run(OutputMode::Json, &[r#"{"type":"result","is_error":false,"result":"J"}"#], true);
        assert_eq!((r.unwrap().message.text(), chunks), ("J".into(), vec!["J".to_string()]));
        let (r, _) = run(OutputMode::Text, &["plain", "text"], true);
        assert_eq!(r.unwrap().message.text(), "plain\ntext");
    }

    /// Gemini stream-json: 사용자 글 되풀이는 버리고, 조각은 하나씩 보내고, 도구 호출 뒤에는 단락을 나눈다. 사용량·모델은 `result.stats`.
    #[test]
    fn gemini_stream_json_chunks_tools_and_stats() {
        let lines = [
            r#"{"type":"init","timestamp":"t","session_id":"s","model":"gemini-2.5-pro"}"#,
            r#"{"type":"message","timestamp":"t","role":"user","content":"<system>…</system> 질문"}"#,
            r#"{"type":"message","timestamp":"t","role":"assistant","content":"문서를 읽겠습니다.","delta":true}"#,
            r#"{"type":"tool_use","timestamp":"t","tool_name":"mcp_mdstudio_read_document","tool_id":"1","parameters":{}}"#,
            r#"{"type":"tool_result","timestamp":"t","tool_id":"1","status":"success","output":"..."}"#,
            r#"{"type":"message","timestamp":"t","role":"assistant","content":"출시일은 ","delta":true}"#,
            r#"{"type":"message","timestamp":"t","role":"assistant","content":"11월 20일입니다.","delta":true}"#,
            r#"{"type":"result","timestamp":"t","status":"success","stats":{"total_tokens":130,"input_tokens":100,"output_tokens":30,"cached":40,"input":60,"duration_ms":900,"tool_calls":1,"models":{"gemini-2.5-pro":{}}}}"#,
        ];
        let (r, chunks) = run(OutputMode::GeminiStreamJson, &lines, true);
        let r = r.unwrap();
        assert_eq!(r.message.text(), "문서를 읽겠습니다.\n\n출시일은 11월 20일입니다.");
        assert_eq!(chunks.concat(), r.message.text(), "보낸 조각을 이으면 답 전체");
        assert!(!chunks.concat().contains("질문"), "사용자 글은 되풀이하지 않는다");
        assert_eq!((r.usage.input_tokens, r.usage.output_tokens, r.usage.cache_read_tokens), (100, 30, 40));
        assert_eq!(r.model.as_deref(), Some("gemini-2.5-pro"));
    }

    /// Gemini 오류: `result.status = error`(글은 result.error → error 사건), 키·로그인 없음(종료 41, result 없음), 빈 답.
    #[test]
    fn gemini_errors() {
        let (r, _) = run(
            OutputMode::GeminiStreamJson,
            &[r#"{"type":"result","status":"error","error":{"type":"FatalTurnLimitedError","message":"Reached max session turns"},"stats":{}}"#],
            false,
        );
        assert!(matches!(&r, Err(AiError::Stream { kind, message }) if kind == "FatalTurnLimitedError" && message.contains("max session")), "{r:?}");
        let (r, _) = run(
            OutputMode::GeminiStreamJson,
            &[r#"{"type":"error","severity":"error","message":"The response was blocked"}"#, r#"{"type":"result","status":"error","stats":{}}"#],
            true,
        );
        assert!(matches!(&r, Err(AiError::Stream { message, .. }) if message.contains("blocked")), "{r:?}");
        // 로그인·키 없음: result 없이 표준 오류 + 종료 41
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut em = Emitter::new(&tx);
        let p = Parser::new(OutputMode::GeminiStreamJson);
        let r = p.finish(false, Some(41), "When using Gemini API, you must specify the GEMINI_API_KEY environment variable.", &mut em, &|s| s.to_string());
        assert!(matches!(&r, Err(AiError::Stream { kind, message }) if kind == "authentication_error" && message.starts_with("exit 41")), "{r:?}");
        let (r, _) = run(OutputMode::GeminiStreamJson, &[r#"{"type":"result","status":"success","stats":{}}"#], true);
        assert!(matches!(&r, Err(AiError::Stream { kind, .. }) if kind == "empty"), "{r:?}");
    }

    #[test]
    fn errors_and_empty_answers() {
        let (r, _) = run(OutputMode::StreamJson { partial: true }, &[r#"{"type":"result","subtype":"success","is_error":true,"result":"Invalid API key · Please run /login"}"#], false);
        assert!(matches!(r, Err(AiError::Stream { ref kind, .. }) if kind == "authentication_error"), "{r:?}");
        let (r, _) = run(OutputMode::StreamJson { partial: true }, &[r#"{"type":"result","subtype":"error_max_turns","is_error":false}"#], true);
        assert!(matches!(r, Err(AiError::Stream { ref kind, .. }) if kind == "error_max_turns"), "{r:?}");
        let (r, _) = run(OutputMode::StreamJson { partial: true }, &[r#"{"type":"result","subtype":"success","is_error":false,"result":""}"#], true);
        assert!(matches!(r, Err(AiError::Stream { ref kind, .. }) if kind == "empty"), "{r:?}");
        let (r, _) = run(OutputMode::StreamJson { partial: true }, &[], false);
        assert!(matches!(r, Err(AiError::Stream { ref kind, .. }) if kind == "cli_exit"), "{r:?}");
    }
}
