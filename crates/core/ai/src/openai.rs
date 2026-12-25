//! OpenAI 호환 Chat Completions(`POST {base}/chat/completions`, `stream: true`).
//! OpenAI 외에 Ollama(`http://127.0.0.1:11434/v1`), LM Studio, vLLM 등 같은 꼴의 서버에 쓴다.
//!
//! - 키가 있으면 `Authorization: Bearer`. 로컬 서버는 키 없이도 된다.
//! - 추론 모델(`o1`·`o3`·`o4`·`gpt-5…`)은 `max_tokens` 대신 `max_completion_tokens`, `temperature`를 보내지 않는다.
//! - `stream_options.include_usage`로 마지막 조각에서 사용량을 받는다. 서버가 그 칸 때문에 400 을 주면
//!   한 번 빼고 다시 보내고, 그 제공자로는 더 보내지 않는다(사용량은 0).
//! - 도구 호출 인자는 조각으로 오므로 `index`별로 이어 붙였다가 끝에서 JSON 으로 푼다. `index`가 없으면
//!   (Gemini OpenAI 호환) `id`·이름으로 호출을 나눈다.
//! - 호출에 붙어 온 `extra_content`(Gemini 3 `google.thought_signature`)는 [`Block::ToolUse`]의 `extra`에
//!   받은 주소와 함께 담았다가, 같은 주소로 보낼 때 같은 tool_call 에 그대로 되붙인다(없으면 아무것도 붙이지 않는다).
//! - Google Gemini(`https://generativelanguage.googleapis.com/v1beta/openai`), Meta(`https://api.meta.ai/v1`)도
//!   이 제공자로 쓴다. 프리셋(주소·모델·키 계정)은 앱이 정한다.
//! - 서버가 못 알아본 도구 호출이 글로 오면(로컬 모델이 형식을 어긴 경우) [`crate::textcall`]로 되살린다.
//!   그럴 수 있는 부분은 스트리밍 중 화면에 보내지 않고 붙잡아 둔다.

use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Map, Value, json};

use crate::config::{ProviderConfig, ProviderKind};
use crate::error::AiError;
use crate::provider::{Emitter, Provider, events, post_json};
use crate::types::{Block, Message, Request, Response, Role, StopReason, Usage};

pub struct OpenAiCompatible {
    config: ProviderConfig,
    http: reqwest::Client,
    /// 서버가 `stream_options`를 거절했다(400). 이 제공자로는 다시 보내지 않는다(사용량은 못 받는다).
    no_stream_options: AtomicBool,
}

/// 추론 모델 이름인가(`max_completion_tokens`를 쓰고 `temperature`를 보내지 않는다).
/// OpenAI `o1`·`o3`·`o4…`, `gpt-5`·`gpt-5.5`·`gpt-5-mini`… 프록시 꼴 `openai/gpt-5`도 마지막 `/` 뒤로 본다.
/// `gpt-5-chat-latest`(비추론)도 걸리지만 `max_completion_tokens`는 받고, effort 는 사용자가 비우면 보내지 않는다.
pub(crate) fn reasoning_model(model: &str) -> bool {
    let m = model.trim().to_ascii_lowercase();
    let m = m.rsplit('/').next().unwrap_or(&m);
    if m.starts_with("gpt-5") {
        return true;
    }
    // o 다음 숫자(o1, o3-mini, o4-mini …). `olmo`·`openchat` 같은 로컬 모델은 아니다.
    let mut c = m.chars();
    c.next() == Some('o') && c.next().is_some_and(|d| d.is_ascii_digit())
}

impl OpenAiCompatible {
    pub(crate) fn new(config: ProviderConfig, http: reqwest::Client) -> Self {
        Self { config, http, no_stream_options: AtomicBool::new(false) }
    }

    fn url(&self) -> String {
        format!("{}/chat/completions", self.config.base())
    }

    fn reasoning_model(&self) -> bool {
        reasoning_model(&self.config.model)
    }

    pub fn body(&self, req: &Request) -> Value {
        let mut messages = Vec::new();
        if !req.system.is_empty() {
            messages.push(json!({ "role": "system", "content": req.system }));
        }
        for m in &req.messages {
            push_messages(m, self.config.base(), &mut messages);
        }
        let mut body = Map::new();
        body.insert("model".into(), json!(self.config.model));
        body.insert("messages".into(), Value::Array(messages));
        body.insert("stream".into(), json!(true));
        if !self.no_stream_options.load(Ordering::Relaxed) {
            body.insert("stream_options".into(), json!({ "include_usage": true }));
        }
        let max = req.max_tokens.unwrap_or(self.config.max_tokens);
        if self.reasoning_model() {
            body.insert("max_completion_tokens".into(), json!(max));
        } else {
            body.insert("max_tokens".into(), json!(max));
            if let Some(t) = self.config.temperature {
                body.insert("temperature".into(), crate::config::temperature_json(t));
            }
        }
        // 추론 모델(OpenAI, Meta Muse Spark …)은 출력 한도 안에서 추론 토큰도 쓴다. 낮추면 답이 비지 않는다.
        if let Some(effort) = self.config.effort.as_deref().filter(|e| !e.is_empty()) {
            body.insert("reasoning_effort".into(), json!(effort));
        }
        if !req.tools.is_empty() {
            let tools: Vec<Value> = req
                .tools
                .iter()
                .map(|t| {
                    json!({ "type": "function", "function": {
                        "name": t.name, "description": t.description, "parameters": t.input_schema,
                    }})
                })
                .collect();
            body.insert("tools".into(), Value::Array(tools));
        }
        Value::Object(body)
    }
}

/// 받은 호출의 부가값에서 보낼 때 되붙일 `extra_content`. 같은 주소(제공자)에서 받은 것만 되붙인다:
/// 대화 중 제공자를 바꿔도 다른 서버의 서명이 새 서버로 가지 않는다.
fn extra_content_for<'a>(extra: Option<&'a Value>, base: &str) -> Option<&'a Value> {
    let e = extra?;
    if e.get("origin").and_then(Value::as_str) != Some(base) {
        return None;
    }
    e.get("extra_content").filter(|v| !v.is_null())
}

fn push_messages(m: &Message, base: &str, out: &mut Vec<Value>) {
    match m.role {
        Role::User => {
            let mut text = String::new();
            for b in &m.content {
                match b {
                    Block::Text { text: t } => text.push_str(t),
                    Block::ToolResult { tool_use_id, content, is_error } => {
                        let content = if *is_error { format!("ERROR: {content}") } else { content.clone() };
                        out.push(json!({ "role": "tool", "tool_call_id": tool_use_id, "content": content }));
                    }
                    _ => {}
                }
            }
            if !text.is_empty() {
                out.push(json!({ "role": "user", "content": text }));
            }
        }
        Role::Assistant => {
            let text = m.text();
            let calls: Vec<Value> = m
                .content
                .iter()
                .filter_map(|b| match b {
                    Block::ToolUse { id, name, input, extra } => {
                        let mut call = json!({ "id": id, "type": "function", "function": { "name": name, "arguments": input.to_string() } });
                        // Gemini 3: 받은 thought_signature 를 같은 호출에 그대로 되돌려 보낸다(없으면 400).
                        if let Some(x) = extra_content_for(extra.as_ref(), base) {
                            call["extra_content"] = x.clone();
                        }
                        Some(call)
                    }
                    _ => None,
                })
                .collect();
            let mut msg = json!({ "role": "assistant", "content": if text.is_empty() { Value::Null } else { json!(text) } });
            if !calls.is_empty() {
                msg["tool_calls"] = Value::Array(calls);
            }
            out.push(msg);
        }
    }
}

#[derive(Default)]
struct PendingCall {
    id: String,
    name: String,
    args: String,
    /// 호출에 붙어 온 `extra_content`(Gemini thought_signature 등).
    extra_content: Option<Value>,
}

/// 조각을 모으는 상태.
#[derive(Default)]
pub(crate) struct Collector {
    text: String,
    /// 요청에 넣은 도구(글로 새어 나온 호출을 되살릴 때만 쓴다).
    tools: Vec<crate::textcall::KnownTool>,
    /// `text`에서 화면에 이미 보낸 바이트 수.
    emitted: usize,
    calls: Vec<PendingCall>,
    stop: Option<StopReason>,
    usage: Usage,
    model: Option<String>,
    /// 받은 주소(부가값에 적어 두고, 같은 주소로 보낼 때만 되붙인다).
    origin: String,
    pub(crate) done: bool,
}

impl Collector {
    pub(crate) fn with_tools(tools: Vec<crate::textcall::KnownTool>) -> Self {
        Self { tools, ..Self::default() }
    }

    fn origin(mut self, base: &str) -> Self {
        self.origin = base.to_string();
        self
    }

    /// `index`가 없는 호출 조각의 자리(Gemini OpenAI 호환은 스트리밍 `tool_calls`에 `index`를 빼고,
    /// 호출마다 이름·인자를 다 담은 조각을 따로 보낸다). 같은 `id`면 그 호출, `id`나 이름이 있으면 새 호출,
    /// 둘 다 없으면(인자 조각만) 마지막 호출에 잇는다.
    fn unindexed_slot(&mut self, c: &Value) -> usize {
        let id = c.get("id").and_then(Value::as_str).filter(|s| !s.is_empty());
        let name = c["function"].get("name").and_then(Value::as_str).filter(|s| !s.is_empty());
        if let Some(id) = id
            && let Some(i) = self.calls.iter().position(|p| p.id == id)
        {
            return i;
        }
        if (id.is_some() || name.is_some()) || self.calls.is_empty() {
            self.calls.push(PendingCall::default());
        }
        self.calls.len() - 1
    }

    pub(crate) fn feed(&mut self, data: &str, em: &mut Emitter<'_>) -> Result<(), AiError> {
        if data.trim() == "[DONE]" {
            self.done = true;
            return Ok(());
        }
        let v: Value = serde_json::from_str(data).map_err(|e| AiError::Parse(format!("{e}: {data}")))?;
        if let Some(err) = v.get("error") {
            return Err(AiError::Stream {
                kind: err.get("type").or_else(|| err.get("code")).and_then(Value::as_str).unwrap_or("").to_string(),
                message: err.get("message").and_then(Value::as_str).unwrap_or_else(|| err.as_str().unwrap_or("")).to_string(),
            });
        }
        if self.model.is_none() {
            self.model = v.get("model").and_then(Value::as_str).map(str::to_string);
        }
        if let Some(u) = v.get("usage").filter(|u| u.is_object()) {
            self.usage.input_tokens = u.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0);
            self.usage.output_tokens = u.get("completion_tokens").and_then(Value::as_u64).unwrap_or(0);
            self.usage.cache_read_tokens = u["prompt_tokens_details"].get("cached_tokens").and_then(Value::as_u64).unwrap_or(0);
        }
        let Some(choice) = v.get("choices").and_then(|c| c.get(0)) else {
            return Ok(());
        };
        let delta = &choice["delta"];
        if let Some(t) = delta.get("content").and_then(Value::as_str) {
            self.text.push_str(t);
            let upto = if self.tools.is_empty() { self.text.len() } else { crate::textcall::hold_from(&self.text, &self.tools) };
            if upto > self.emitted {
                em.text(&self.text[self.emitted..upto]);
                self.emitted = upto;
            }
        }
        if let Some(calls) = delta.get("tool_calls").and_then(Value::as_array) {
            for c in calls {
                let indexed = c.get("index").and_then(Value::as_u64);
                let i = match indexed {
                    Some(i) => i as usize,
                    None => self.unindexed_slot(c),
                };
                if self.calls.len() <= i {
                    self.calls.resize_with(i + 1, PendingCall::default);
                }
                let p = &mut self.calls[i];
                if let Some(id) = c.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                    p.id = id.to_string();
                }
                if let Some(x) = c.get("extra_content").filter(|v| !v.is_null()) {
                    p.extra_content = Some(x.clone());
                }
                let f = &c["function"];
                if let Some(name) = f.get("name").and_then(Value::as_str) {
                    // index 가 있으면 OpenAI 꼴(이름이 조각으로 올 수 있다), 없으면 조각마다 같은 이름이 다시 올 수 있다.
                    if indexed.is_some() {
                        p.name.push_str(name);
                    } else if p.name.is_empty() {
                        p.name = name.to_string();
                    }
                }
                if let Some(a) = f.get("arguments").and_then(Value::as_str) {
                    p.args.push_str(a);
                }
            }
        }
        if let Some(r) = choice.get("finish_reason").and_then(Value::as_str) {
            self.stop = Some(StopReason::from_openai(r));
        }
        Ok(())
    }

    pub(crate) fn finish(mut self, em: &mut Emitter<'_>) -> Result<Response, AiError> {
        if !self.done && self.stop.is_none() {
            return Err(AiError::Network("응답 스트림이 끝나기 전에 끊겼다".into()));
        }
        // 글로 새어 나온 도구 호출(서버가 못 알아본 것)을 되살린다. 아니면 붙잡아 둔 글을 마저 보낸다.
        let recovered = if self.calls.is_empty() && !matches!(self.stop, Some(StopReason::MaxTokens)) {
            crate::textcall::parse(&self.text, &self.tools)
        } else {
            None
        };
        match recovered {
            // 이미 보낸 글(끝 공백 빼고)이 남길 앞 글 안에 있을 때만.
            Some((prefix, calls)) if prefix.len() >= self.text[..self.emitted].trim_end().len() => {
                log::info!("글로 온 도구 호출 {}개를 되살렸다: {}", calls.len(), calls.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", "));
                if let Some(rest) = prefix.get(self.emitted..) {
                    em.text(rest);
                }
                self.text = prefix;
                let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros()).unwrap_or(0);
                self.calls = calls
                    .into_iter()
                    .enumerate()
                    .map(|(n, c)| PendingCall { id: format!("call_text_{stamp}_{n}"), name: c.name, args: c.input.to_string(), extra_content: None })
                    .collect();
                if matches!(self.stop, None | Some(StopReason::EndTurn)) {
                    self.stop = Some(StopReason::ToolUse);
                }
            }
            _ => {
                if self.text.len() > self.emitted {
                    em.text(&self.text[self.emitted..]);
                }
            }
        }
        let mut content = Vec::new();
        if !self.text.is_empty() {
            content.push(Block::Text { text: self.text });
        }
        for (n, c) in self.calls.into_iter().enumerate() {
            let input = if c.args.trim().is_empty() {
                json!({})
            } else {
                serde_json::from_str::<Value>(&c.args)
                    .ok()
                    .filter(Value::is_object)
                    .unwrap_or_else(|| json!({ "__invalid_json": c.args }))
            };
            let id = if c.id.is_empty() { format!("call_{n}") } else { c.id };
            em.tool_call(&id, &c.name, &input);
            let extra = c.extra_content.map(|x| json!({ "origin": self.origin, "extra_content": x }));
            content.push(Block::ToolUse { id, name: c.name, input, extra });
        }
        let has_tools = content.iter().any(|b| matches!(b, Block::ToolUse { .. }));
        // 글도 도구 호출도 없는 응답: 추론에 출력 한도를 다 쓴 경우가 흔하다(Muse Spark 는 스트림이 그냥 `stop`으로 끝난다).
        if content.is_empty() {
            return Err(AiError::Parse(
                "빈 응답이다. 추론 모델이 출력 한도(최대 토큰)를 추론에 다 썼을 수 있다: effort 를 낮추거나(minimal·low) 최대 토큰을 올린다".into(),
            ));
        }
        let stop = match self.stop {
            Some(s) => s,
            None if has_tools => StopReason::ToolUse,
            None => StopReason::EndTurn,
        };
        Ok(Response { message: Message { role: Role::Assistant, content }, stop, usage: self.usage, model: self.model })
    }
}

#[async_trait::async_trait]
impl Provider for OpenAiCompatible {
    fn kind(&self) -> ProviderKind {
        ProviderKind::OpenAiCompatible
    }

    fn model(&self) -> &str {
        &self.config.model
    }

    fn config(&self) -> &ProviderConfig {
        &self.config
    }

    async fn attempt(&self, req: &Request, em: &mut Emitter<'_>) -> Result<Response, AiError> {
        use futures_util::StreamExt as _;
        let key = self.config.api_key.as_ref().filter(|k| !k.is_empty());
        let send = |body: Value| {
            let mut builder = self.http.post(self.url());
            if let Some(k) = key {
                builder = builder.bearer_auth(k.expose());
            }
            async move { post_json(builder, &body, key).await }
        };
        let body = self.body(req);
        let resp = match send(body.clone()).await {
            // 사용량 조각(`stream_options`)을 모르는 서버: 그 칸만 빼고 한 번 다시 보낸다(사용량은 0 으로 남는다).
            Err(e) if rejects_stream_options(&e) && body.get("stream_options").is_some() => {
                log::info!("서버가 stream_options 를 거절했다. 빼고 다시 보낸다: {e}");
                self.no_stream_options.store(true, Ordering::Relaxed);
                send(self.body(req)).await?
            }
            r => r?,
        };
        let mut stream = std::pin::pin!(events(resp));
        let mut c = Collector::with_tools(req.tools.iter().map(crate::textcall::KnownTool::from_spec).collect())
            .origin(self.config.base());
        while let Some(ev) = stream.next().await {
            let ev = ev?;
            if ev.data.is_empty() {
                continue;
            }
            c.feed(&ev.data, em)?;
            if c.done {
                break;
            }
        }
        c.finish(em)
    }
}

/// 400 이고 오류 글에 `stream_options`가 들어 있다.
fn rejects_stream_options(e: &AiError) -> bool {
    matches!(e, AiError::Http { status: 400, message, kind, .. }
        if message.to_ascii_lowercase().contains("stream_options") || kind.to_ascii_lowercase().contains("stream_options"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provider(model: &str) -> OpenAiCompatible {
        let mut cfg = ProviderConfig::new(ProviderKind::OpenAiCompatible);
        cfg.model = model.into();
        cfg.temperature = Some(0.2);
        { let h = crate::provider::http_client(&cfg).unwrap(); OpenAiCompatible::new(cfg, h) }
    }

    #[test]
    fn body_converts_tools_and_results() {
        let req = Request {
            system: "sys".into(),
            messages: vec![
                Message::user("q"),
                Message {
                    role: Role::Assistant,
                    content: vec![Block::tool_use("c1", "list_tables", json!({"pattern":"ord"}))],
                },
                Message { role: Role::User, content: vec![Block::ToolResult { tool_use_id: "c1".into(), content: "orders".into(), is_error: false }] },
            ],
            tools: vec![],
            max_tokens: Some(100),
        };
        let b = provider("llama3.1").body(&req);
        let msgs = b["messages"].as_array().unwrap();
        assert_eq!(msgs[0]["role"], "system");
        assert_eq!(msgs[2]["tool_calls"][0]["function"]["arguments"], "{\"pattern\":\"ord\"}");
        assert_eq!(msgs[3]["role"], "tool");
        assert_eq!(b["max_tokens"], 100);
        assert!((b["temperature"].as_f64().unwrap() - 0.2).abs() < 1e-6);
        let r = provider("gpt-5-mini").body(&req);
        assert_eq!(r["max_completion_tokens"], 100);
        assert!(r.get("temperature").is_none());
    }

    #[test]
    fn reasoning_effort_is_sent_only_when_set_and_empty_answers_are_errors() {
        let req = Request { messages: vec![Message::user("x")], ..Default::default() };
        assert!(provider("muse-spark-1.1").body(&req).get("reasoning_effort").is_none());
        let mut cfg = ProviderConfig::new(ProviderKind::OpenAiCompatible);
        cfg.model = "muse-spark-1.1".into();
        cfg.effort = Some("minimal".into());
        let h = crate::provider::http_client(&cfg).unwrap();
        assert_eq!(OpenAiCompatible::new(cfg, h).body(&req)["reasoning_effort"], "minimal");
        // Muse Spark: 추론에 한도를 다 쓰면 스트림이 내용 없이 `stop` 으로 끝난다
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut em = Emitter::new(&tx);
        let mut c = Collector::default();
        c.feed(r#"{"model":"m","choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}"#, &mut em).unwrap();
        c.feed("[DONE]", &mut em).unwrap();
        let e = c.finish(&mut em).unwrap_err();
        assert!(e.to_string().contains("빈 응답"), "{e}");
    }

    #[test]
    fn collects_deltas_and_split_tool_arguments() {
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut em = Emitter::new(&tx);
        let mut c = Collector::default();
        for d in [
            r#"{"model":"m","choices":[{"index":0,"delta":{"role":"assistant","content":"SEL"}}]}"#,
            r#"{"choices":[{"index":0,"delta":{"content":"ECT 1"}}]}"#,
            r#"{"choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"id":"c9","function":{"name":"describe_table","arguments":"{\"ta"}}]}}]}"#,
            r#"{"choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"function":{"arguments":"ble\":\"x\"}"}}]}}]}"#,
            r#"{"choices":[{"index":0,"delta":{},"finish_reason":"tool_calls"}]}"#,
            r#"{"choices":[],"usage":{"prompt_tokens":5,"completion_tokens":7}}"#,
            "[DONE]",
        ] {
            c.feed(d, &mut em).unwrap();
        }
        let r = c.finish(&mut em).unwrap();
        assert_eq!(r.message.text(), "SELECT 1");
        assert_eq!(r.stop, StopReason::ToolUse);
        assert_eq!((r.usage.input_tokens, r.usage.output_tokens), (5, 7));
        let (id, _, input) = r.message.tool_uses().next().unwrap();
        assert_eq!((id, input["table"].as_str()), ("c9", Some("x")));
    }

    /// 실제 모델(Qwen3-Coder, Ollama 0.40)에서 본 꼴: 서버가 못 알아본 호출이 글로 온다. 설명 글은 보이고
    /// 호출 부분은 화면에 새지 않고 도구 호출로 바뀐다.
    #[test]
    fn recovers_tool_call_leaked_as_text() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut em = Emitter::new(&tx);
        let mut c = Collector::with_tools(vec!["list_tables".into(), "describe_table".into()]);
        for d in [
            r#"{"choices":[{"index":0,"delta":{"content":"테이블을 봅니다.\n<func"}}]}"#,
            r#"{"choices":[{"index":0,"delta":{"content":"tion=describe_table>\n<parameter=table>\nreturns\n</parameter>\n"}}]}"#,
            r#"{"choices":[{"index":0,"delta":{"content":"</function>\n</tool_call>"}}]}"#,
            r#"{"choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}"#,
            "[DONE]",
        ] {
            c.feed(d, &mut em).unwrap();
        }
        let r = c.finish(&mut em).unwrap();
        assert_eq!(r.stop, StopReason::ToolUse);
        assert_eq!(r.message.text(), "테이블을 봅니다.");
        let (_, name, input) = r.message.tool_uses().next().unwrap();
        assert_eq!((name, input["table"].as_str()), ("describe_table", Some("returns")));
        let mut shown = String::new();
        while let Ok(e) = rx.try_recv() {
            if let crate::types::StreamEvent::TextDelta(t) = e {
                shown.push_str(&t);
            }
        }
        assert_eq!(shown, "테이블을 봅니다.\n", "호출 글은 화면에 보내지 않는다");

        // 도구가 없는 요청이면 같은 글도 그대로 보인다(되살리지 않는다).
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut em = Emitter::new(&tx);
        let mut c = Collector::default();
        c.feed(r#"{"choices":[{"index":0,"delta":{"content":"{\"name\": \"list_tables\", \"arguments\": {}}"},"finish_reason":"stop"}]}"#, &mut em).unwrap();
        let r = c.finish(&mut em).unwrap();
        assert_eq!((r.stop, r.message.tool_uses().count()), (StopReason::EndTurn, 0));

        // 붙잡아 둔 `{` 글이 호출이 아니면 끝에서 모두 보낸다.
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut em = Emitter::new(&tx);
        let mut c = Collector::with_tools(vec!["list_tables".into()]);
        c.feed(r#"{"choices":[{"index":0,"delta":{"content":"{\"a\": 1}"},"finish_reason":"stop"}]}"#, &mut em).unwrap();
        assert!(rx.try_recv().is_err(), "아직 보내지 않는다");
        let r = c.finish(&mut em).unwrap();
        assert_eq!(r.message.text(), "{\"a\": 1}");
        assert_eq!(rx.try_recv().ok(), Some(crate::types::StreamEvent::TextDelta("{\"a\": 1}".into())));
    }

    /// Gemini OpenAI 호환 꼴: 스트리밍 `tool_calls`에 `index`가 없고 호출마다 따로(또는 한 배열에) 온다.
    /// 첫 호출에만 `extra_content.google.thought_signature`가 붙는다(병렬 호출).
    #[test]
    fn splits_unindexed_tool_calls_and_keeps_signature() {
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut em = Emitter::new(&tx);
        let mut c = Collector::default().origin("https://g.example/v1beta/openai");
        for d in [
            r#"{"model":"gemini-3-pro","choices":[{"index":0,"delta":{"role":"assistant","tool_calls":[{"id":"fc-1","type":"function","extra_content":{"google":{"thought_signature":"SIG-A"}},"function":{"name":"describe_table","arguments":"{\"table\":\"orders\"}"}}]}}]}"#,
            r#"{"choices":[{"index":0,"delta":{"tool_calls":[{"id":"fc-2","type":"function","function":{"name":"describe_table","arguments":"{\"table\":"}}]}}]}"#,
            // 같은 id 의 인자 조각(이름이 다시 와도 겹치지 않는다)
            r#"{"choices":[{"index":0,"delta":{"tool_calls":[{"id":"fc-2","function":{"name":"describe_table","arguments":"\"items\"}"}}]}}]}"#,
            // 한 배열에 id 없는 두 호출
            r#"{"choices":[{"index":0,"delta":{"tool_calls":[{"function":{"name":"list_tables","arguments":"{}"}},{"function":{"name":"list_tables","arguments":"{\"pattern\":\"o\"}"}}]},"finish_reason":"tool_calls"}]}"#,
            "[DONE]",
        ] {
            c.feed(d, &mut em).unwrap();
        }
        let r = c.finish(&mut em).unwrap();
        let calls: Vec<_> = r.message.content.iter().filter_map(|b| match b {
            Block::ToolUse { id, name, input, extra } => Some((id.clone(), name.clone(), input.clone(), extra.clone())),
            _ => None,
        }).collect();
        assert_eq!(calls.len(), 4, "{calls:?}");
        assert_eq!((calls[0].0.as_str(), calls[0].2["table"].as_str()), ("fc-1", Some("orders")));
        assert_eq!((calls[1].0.as_str(), calls[1].1.as_str(), calls[1].2["table"].as_str()), ("fc-2", "describe_table", Some("items")));
        assert_eq!((calls[2].0.as_str(), calls[2].2.clone()), ("call_2", json!({})));
        assert_eq!((calls[3].0.as_str(), calls[3].2["pattern"].as_str()), ("call_3", Some("o")));
        let extra = calls[0].3.as_ref().expect("서명 보존");
        assert_eq!(extra["extra_content"]["google"]["thought_signature"], "SIG-A");
        assert!(calls[1].3.is_none() && calls[2].3.is_none());
    }

    #[test]
    fn signature_goes_back_only_to_the_same_server() {
        let sig = json!({"origin":"https://generativelanguage.googleapis.com/v1beta/openai","extra_content":{"google":{"thought_signature":"S"}}});
        let req = Request {
            messages: vec![
                Message::user("q"),
                Message {
                    role: Role::Assistant,
                    content: vec![
                        Block::ToolUse { id: "a".into(), name: "list_tables".into(), input: json!({}), extra: Some(sig) },
                        Block::tool_use("b", "list_tables", json!({})),
                    ],
                },
            ],
            ..Default::default()
        };
        let mut cfg = ProviderConfig::new(ProviderKind::OpenAiCompatible);
        cfg.base_url = "https://generativelanguage.googleapis.com/v1beta/openai/".into();
        cfg.model = "gemini-3-pro-preview".into();
        let h = crate::provider::http_client(&cfg).unwrap();
        let b = OpenAiCompatible::new(cfg, h).body(&req);
        let calls = &b["messages"][1]["tool_calls"];
        assert_eq!(calls[0]["extra_content"]["google"]["thought_signature"], "S");
        assert!(calls[1].get("extra_content").is_none(), "서명이 없으면 붙이지 않는다");
        assert!(calls[0].get("origin").is_none());
        // 다른 서버(대화 중 OpenAI 로 바꿈)에는 보내지 않는다.
        let o = provider("gpt-5-mini").body(&req);
        assert!(o["messages"][1]["tool_calls"][0].get("extra_content").is_none());
    }

    #[test]
    fn reasoning_model_names() {
        for m in ["gpt-5", "gpt-5-mini", "gpt-5.5", "GPT-5.1-codex", "gpt-5-chat-latest", "o1", "o3-mini", "o4-mini", "openai/gpt-5.5"] {
            assert!(reasoning_model(m), "{m}");
        }
        for m in ["gpt-4.1", "gpt-4o", "olmo2", "openchat", "gemini-2.5-flash", "muse-spark-1.1", "qwen3-coder:30b", ""] {
            assert!(!reasoning_model(m), "{m}");
        }
    }

    #[test]
    fn stream_options_rejection_is_detected() {
        let e = |status, message: &str| AiError::Http { status, kind: String::new(), message: message.into(), retry_after: None };
        assert!(rejects_stream_options(&e(400, "Invalid JSON payload received. Unknown name \"stream_options\": Cannot find field.")));
        assert!(!rejects_stream_options(&e(400, "model not found")));
        assert!(!rejects_stream_options(&e(500, "stream_options")));
    }
}
