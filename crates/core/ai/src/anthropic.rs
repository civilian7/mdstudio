//! Anthropic Messages API(`POST {base}/v1/messages`, `stream: true`).
//!
//! - 머리글 `x-api-key`, `anthropic-version: 2023-06-01`.
//! - 시스템 글에 `cache_control`(같은 시스템 글·스키마를 되풀이해 보내므로 캐시 이득).
//! - `temperature`는 설정했을 때만, 그리고 Claude 5 세대 이상에는 설정해도 보내지 않는다(기본값이 아니면 400,
//!   [`accepts_temperature`]).
//! - 공식 주소면 서버 쪽 대체 모델(`fallbacks: "default"`, 머리글 `server-side-fallback-2026-07-01`)을 켠다:
//!   안전 분류기가 거절(`stop_reason: refusal`)하면 같은 호출 안에서 다른 모델이 이어 답한다.
//! - 스트림의 블록은 종류와 상관없이 JSON 으로 모은다. 글·도구가 아닌 블록(`thinking` 등)은 [`Block::Opaque`]로
//!   남겨 다음 요청에 그대로 돌려준다(도구 왕복에서 thinking 블록을 빼면 안 된다).

use serde_json::{Map, Value, json};

use crate::config::{ProviderConfig, ProviderKind};
use crate::error::AiError;
use crate::provider::{Emitter, Provider, events, post_json};
use crate::types::{Block, Message, Request, Response, Role, StopReason, Usage};

pub struct Anthropic {
    config: ProviderConfig,
    http: reqwest::Client,
}

const OFFICIAL_HOST: &str = "https://api.anthropic.com";
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

/// 이 모델에 `temperature`를 보내도 되는가. Claude 5 세대 이상(`claude-sonnet-5-5`, `claude-opus-5…`)은 기본값이 아닌
/// 온도를 400 으로 거절하므로 보내지 않는다. 세대 숫자는 `claude-` 뒤 첫 숫자 조각(`claude-3-7-sonnet` → 3,
/// `claude-haiku-4-5` → 4)이다. Claude 이름이 아니거나 숫자를 못 읽으면(프록시의 다른 모델) 보낸다.
pub fn accepts_temperature(model: &str) -> bool {
    let m = model.trim().to_ascii_lowercase();
    let Some(rest) = m.strip_prefix("claude-") else { return true };
    match rest.split(['-', '.', '@']).find_map(|p| p.parse::<u32>().ok()) {
        Some(generation) => generation < 5,
        None => true,
    }
}

impl Anthropic {
    pub(crate) fn new(config: ProviderConfig, http: reqwest::Client) -> Self {
        Self { config, http }
    }

    fn url(&self) -> String {
        let base = self.config.base();
        if base.ends_with("/v1") { format!("{base}/messages") } else { format!("{base}/v1/messages") }
    }

    fn official(&self) -> bool {
        self.config.base() == OFFICIAL_HOST || self.config.base() == "https://api.anthropic.com/v1"
    }

    /// 요청 본문(시험에서 모양을 본다).
    pub fn body(&self, req: &Request) -> Value {
        let mut body = Map::new();
        body.insert("model".into(), json!(self.config.model));
        body.insert("max_tokens".into(), json!(req.max_tokens.unwrap_or(self.config.max_tokens)));
        body.insert("stream".into(), json!(true));
        if !req.system.is_empty() {
            body.insert(
                "system".into(),
                json!([{ "type": "text", "text": req.system, "cache_control": { "type": "ephemeral" } }]),
            );
        }
        body.insert("messages".into(), Value::Array(req.messages.iter().filter_map(message_json).collect()));
        if !req.tools.is_empty() {
            let tools: Vec<Value> = req
                .tools
                .iter()
                .map(|t| {
                    json!({
                        "name": t.name,
                        "description": t.description,
                        "input_schema": t.input_schema,
                        // 입력을 모으지 않고 흘려 받는다. 대신 받은 JSON 을 직접 검사한다(`content_block_stop`).
                        "eager_input_streaming": true,
                    })
                })
                .collect();
            body.insert("tools".into(), Value::Array(tools));
        }
        if let Some(t) = self.config.temperature
            && accepts_temperature(&self.config.model)
        {
            body.insert("temperature".into(), crate::config::temperature_json(t));
        }
        if let Some(effort) = self.config.effort.as_deref().filter(|e| !e.is_empty()) {
            body.insert("output_config".into(), json!({ "effort": effort }));
        }
        if self.config.fallbacks && self.official() {
            body.insert("fallbacks".into(), json!("default"));
        }
        Value::Object(body)
    }
}

fn message_json(m: &Message) -> Option<Value> {
    let content: Vec<Value> = m
        .content
        .iter()
        .filter_map(|b| match b {
            Block::Text { text } if !text.is_empty() => Some(json!({ "type": "text", "text": text })),
            Block::Text { .. } => None,
            Block::ToolUse { id, name, input, .. } => Some(json!({ "type": "tool_use", "id": id, "name": name, "input": input })),
            Block::ToolResult { tool_use_id, content, is_error } => Some(json!({
                "type": "tool_result", "tool_use_id": tool_use_id, "content": content, "is_error": is_error,
            })),
            Block::Opaque { provider, raw } if provider == "anthropic" => Some(raw.clone()),
            Block::Opaque { .. } => None,
        })
        .collect();
    if content.is_empty() {
        return None;
    }
    let role = match m.role {
        Role::User => "user",
        Role::Assistant => "assistant",
    };
    Some(json!({ "role": role, "content": content }))
}

/// 스트림 사건을 모으는 상태(시험이 직접 먹인다).
#[derive(Default)]
pub(crate) struct Collector {
    blocks: Vec<Option<Value>>,
    partial_json: Vec<String>,
    stop: Option<StopReason>,
    usage: Usage,
    /// 캐시에 쓴 입력 토큰(`cache_creation_input_tokens`). Anthropic 의 `input_tokens`에는 캐시 쓰기·읽기가 들어 있지 않다.
    cache_write: u64,
    model: Option<String>,
    done: bool,
}

impl Collector {
    fn slot(&mut self, i: usize) {
        if self.blocks.len() <= i {
            self.blocks.resize(i + 1, None);
            self.partial_json.resize(i + 1, String::new());
        }
    }

    /// 사건 하나(`data` JSON)를 먹는다.
    pub(crate) fn feed(&mut self, data: &Value, em: &mut Emitter<'_>) -> Result<(), AiError> {
        let ty = data.get("type").and_then(Value::as_str).unwrap_or("");
        let index = data.get("index").and_then(Value::as_u64).map(|i| i as usize);
        match ty {
            "message_start" => {
                let msg = &data["message"];
                self.model = msg.get("model").and_then(Value::as_str).map(str::to_string);
                self.read_usage(&msg["usage"]);
            }
            "content_block_start" => {
                let i = index.ok_or_else(|| AiError::Parse("content_block_start 에 index 가 없다".into()))?;
                self.slot(i);
                self.blocks[i] = Some(data["content_block"].clone());
                if let Some(t) = data["content_block"].get("text").and_then(Value::as_str) {
                    em.text(t);
                }
            }
            "content_block_delta" => {
                let i = index.ok_or_else(|| AiError::Parse("content_block_delta 에 index 가 없다".into()))?;
                self.slot(i);
                let delta = &data["delta"];
                let block = self.blocks[i].get_or_insert_with(|| json!({ "type": "text", "text": "" }));
                match delta.get("type").and_then(Value::as_str).unwrap_or("") {
                    "text_delta" => {
                        let t = delta.get("text").and_then(Value::as_str).unwrap_or("");
                        append(block, "text", t);
                        em.text(t);
                    }
                    "input_json_delta" => {
                        let p = delta.get("partial_json").and_then(Value::as_str).unwrap_or("");
                        self.partial_json[i].push_str(p);
                    }
                    "thinking_delta" => {
                        append(block, "thinking", delta.get("thinking").and_then(Value::as_str).unwrap_or(""));
                    }
                    "signature_delta" => {
                        if let (Some(obj), Some(sig)) = (block.as_object_mut(), delta.get("signature")) {
                            obj.insert("signature".into(), sig.clone());
                        }
                    }
                    _ => {}
                }
            }
            "content_block_stop" => {
                let i = index.ok_or_else(|| AiError::Parse("content_block_stop 에 index 가 없다".into()))?;
                self.slot(i);
                let partial = std::mem::take(&mut self.partial_json[i]);
                if let Some(block) = self.blocks[i].as_mut()
                    && block.get("type").and_then(Value::as_str) == Some("tool_use")
                {
                    // 흘려 받은 입력은 서버가 검사하지 않는다: 잘리거나 틀린 JSON 은 오류 표시로 바꿔 둔다.
                    let input = if partial.trim().is_empty() {
                        block.get("input").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}))
                    } else {
                        serde_json::from_str::<Value>(&partial)
                            .ok()
                            .filter(Value::is_object)
                            .unwrap_or_else(|| json!({ "__invalid_json": partial }))
                    };
                    block["input"] = input.clone();
                    let id = block.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                    let name = block.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                    em.tool_call(&id, &name, &input);
                }
            }
            "message_delta" => {
                if let Some(s) = data["delta"].get("stop_reason").and_then(Value::as_str) {
                    self.stop = Some(StopReason::from_anthropic(s));
                }
                self.read_usage(&data["usage"]);
            }
            "message_stop" => self.done = true,
            "error" => {
                let err = &data["error"];
                return Err(AiError::Stream {
                    kind: err.get("type").and_then(Value::as_str).unwrap_or("").to_string(),
                    message: err.get("message").and_then(Value::as_str).unwrap_or("").to_string(),
                });
            }
            _ => {} // ping, 새 사건 종류
        }
        Ok(())
    }

    fn read_usage(&mut self, u: &Value) {
        let n = |k: &str| u.get(k).and_then(Value::as_u64);
        if let Some(v) = n("input_tokens") {
            self.usage.input_tokens = v;
        }
        if let Some(v) = n("output_tokens") {
            self.usage.output_tokens = v;
        }
        if let Some(v) = n("cache_read_input_tokens") {
            self.usage.cache_read_tokens = v;
        }
        if let Some(v) = n("cache_creation_input_tokens") {
            self.cache_write = v;
        }
    }

    pub(crate) fn finish(self) -> Result<Response, AiError> {
        if !self.done {
            return Err(AiError::Network("응답 스트림이 끝나기 전에 끊겼다".into()));
        }
        let content = self
            .blocks
            .into_iter()
            .flatten()
            .map(|b| match b.get("type").and_then(Value::as_str) {
                Some("text") => Block::Text { text: b.get("text").and_then(Value::as_str).unwrap_or("").to_string() },
                Some("tool_use") => Block::ToolUse {
                    id: b.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
                    name: b.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                    input: b.get("input").cloned().unwrap_or_else(|| json!({})),
                    extra: None,
                },
                _ => Block::Opaque { provider: "anthropic".into(), raw: b },
            })
            .collect();
        // OpenAI 호환과 같게 `input_tokens`는 캐시 읽기·쓰기를 포함한 프롬프트 전체, `cache_read_tokens`는 그중 읽은 몫이다.
        let mut usage = self.usage;
        usage.input_tokens += usage.cache_read_tokens + self.cache_write;
        Ok(Response {
            message: Message { role: Role::Assistant, content },
            stop: self.stop.unwrap_or(StopReason::EndTurn),
            usage,
            model: self.model,
        })
    }
}

fn append(block: &mut Value, field: &str, s: &str) {
    if let Some(obj) = block.as_object_mut() {
        let cur = obj.get(field).and_then(Value::as_str).unwrap_or("").to_string();
        obj.insert(field.into(), Value::String(cur + s));
    }
}

#[async_trait::async_trait]
impl Provider for Anthropic {
    fn kind(&self) -> ProviderKind {
        ProviderKind::Anthropic
    }

    fn model(&self) -> &str {
        &self.config.model
    }

    fn config(&self) -> &ProviderConfig {
        &self.config
    }

    async fn attempt(&self, req: &Request, em: &mut Emitter<'_>) -> Result<Response, AiError> {
        use futures_util::StreamExt as _;
        let body = self.body(req);
        let key = self.config.api_key.as_ref();
        let mut builder = self.http.post(self.url()).header("anthropic-version", "2023-06-01");
        if let Some(k) = key {
            builder = builder.header("x-api-key", k.expose());
        }
        if body.get("fallbacks").is_some() {
            builder = builder.header("anthropic-beta", FALLBACK_BETA);
        }
        let resp = post_json(builder, &body, key).await?;
        let mut stream = std::pin::pin!(events(resp));
        let mut c = Collector::default();
        while let Some(ev) = stream.next().await {
            let ev = ev?;
            if ev.data.is_empty() {
                continue;
            }
            let data: Value = serde_json::from_str(&ev.data).map_err(|e| AiError::Parse(format!("{e}: {}", ev.data)))?;
            c.feed(&data, em)?;
            if c.done {
                break;
            }
        }
        c.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ToolSpec;

    fn provider(base: &str) -> Anthropic {
        let mut cfg = ProviderConfig::new(ProviderKind::Anthropic);
        cfg.base_url = base.into();
        { let h = crate::provider::http_client(&cfg).unwrap(); Anthropic::new(cfg, h) }
    }

    #[test]
    fn temperature_only_for_models_that_accept_it() {
        assert!(!accepts_temperature("claude-sonnet-5-5"));
        assert!(!accepts_temperature("claude-opus-5-5"));
        assert!(!accepts_temperature("Claude-Opus-6"));
        assert!(accepts_temperature("claude-haiku-4-5"));
        assert!(accepts_temperature("claude-3-7-sonnet-20250219"));
        assert!(accepts_temperature("claude-sonnet-4-5@20250929"));
        assert!(accepts_temperature("my-proxy-model"));
        let mut cfg = ProviderConfig::new(ProviderKind::Anthropic);
        cfg.temperature = Some(0.1);
        let req = Request { messages: vec![Message::user("hi")], ..Default::default() };
        let h = crate::provider::http_client(&cfg).unwrap();
        // 기본 모델(5 세대)에는 보내지 않는다.
        assert!(Anthropic::new(cfg.clone(), h.clone()).body(&req).get("temperature").is_none());
        cfg.model = "claude-haiku-4-5".into();
        let b = Anthropic::new(cfg, h).body(&req);
        assert_eq!(b["temperature"].to_string(), "0.1", "f32 오차 없이");
    }

    #[test]
    fn body_shape() {
        let p = provider("https://api.anthropic.com/");
        let req = Request {
            system: "sys".into(),
            messages: vec![
                Message::user("hi"),
                Message {
                    role: Role::Assistant,
                    content: vec![
                        Block::Opaque { provider: "anthropic".into(), raw: json!({"type":"thinking","thinking":"","signature":"s"}) },
                        Block::Opaque { provider: "openai".into(), raw: json!({"x":1}) },
                        // 다른 제공자의 부가값(Gemini 서명)은 Anthropic 본문에 넣지 않는다.
                        Block::ToolUse { id: "t1".into(), name: "list_tables".into(), input: json!({}), extra: Some(json!({"extra_content":{"google":{"thought_signature":"g"}}})) },
                    ],
                },
                Message { role: Role::User, content: vec![Block::ToolResult { tool_use_id: "t1".into(), content: "a, b".into(), is_error: false }] },
            ],
            tools: vec![ToolSpec { name: "list_tables".into(), description: "d".into(), input_schema: json!({"type":"object"}) }],
            max_tokens: None,
        };
        let b = p.body(&req);
        assert_eq!(b["model"], "claude-sonnet-5-5");
        assert_eq!(b["stream"], true);
        assert_eq!(b["system"][0]["cache_control"]["type"], "ephemeral");
        assert!(b.get("temperature").is_none());
        assert_eq!(b["fallbacks"], "default");
        let asst = &b["messages"][1]["content"];
        assert_eq!(asst.as_array().unwrap().len(), 2, "다른 제공자 블록은 빠진다");
        assert_eq!(asst[0]["type"], "thinking");
        assert!(asst[1].get("extra").is_none() && asst[1].get("extra_content").is_none(), "{}", asst[1]);
        assert_eq!(b["messages"][2]["content"][0]["type"], "tool_result");
        assert_eq!(b["tools"][0]["eager_input_streaming"], true);
        // 프록시·다른 주소에는 대체 모델을 보내지 않는다.
        assert!(provider("https://proxy.example.com").body(&req).get("fallbacks").is_none());
        assert_eq!(provider("https://proxy.example.com/v1").url(), "https://proxy.example.com/v1/messages");
    }

    #[test]
    fn collects_text_thinking_and_tool_use() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut em = Emitter::new(&tx);
        let mut c = Collector::default();
        let feed = [
            json!({"type":"message_start","message":{"model":"claude-sonnet-5-5","usage":{"input_tokens":10,"output_tokens":1}}}),
            json!({"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":""}}),
            json!({"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"SIG"}}),
            json!({"type":"content_block_stop","index":0}),
            json!({"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}),
            json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"안녕"}}),
            json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"하세요"}}),
            json!({"type":"content_block_stop","index":1}),
            json!({"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"tu","name":"describe_table","input":{}}}),
            json!({"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"{\"table\":"}}),
            json!({"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"\"orders\"}"}}),
            json!({"type":"content_block_stop","index":2}),
            json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":42}}),
            json!({"type":"message_stop"}),
        ];
        for f in &feed {
            c.feed(f, &mut em).unwrap();
        }
        let r = c.finish().unwrap();
        assert_eq!(r.stop, StopReason::ToolUse);
        assert_eq!(r.usage.input_tokens, 10);
        assert_eq!(r.usage.output_tokens, 42);
        assert_eq!(r.message.text(), "안녕하세요");
        assert!(matches!(&r.message.content[0], Block::Opaque { raw, .. } if raw["signature"] == "SIG"));
        let (_, name, input) = r.message.tool_uses().next().unwrap();
        assert_eq!((name, input["table"].as_str()), ("describe_table", Some("orders")));
        drop(tx);
        let mut texts = String::new();
        let mut tools = 0;
        while let Ok(ev) = rx.try_recv() {
            match ev {
                crate::types::StreamEvent::TextDelta(t) => texts.push_str(&t),
                crate::types::StreamEvent::ToolCall { .. } => tools += 1,
                _ => {}
            }
        }
        assert_eq!((texts.as_str(), tools), ("안녕하세요", 1));
    }

    #[test]
    fn input_tokens_include_cache_reads_and_writes() {
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut em = Emitter::new(&tx);
        let mut c = Collector::default();
        for f in [
            json!({"type":"message_start","message":{"model":"m","usage":{"input_tokens":103,"cache_creation_input_tokens":2749,"cache_read_input_tokens":5,"output_tokens":1}}}),
            json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":9}}),
            json!({"type":"message_stop"}),
        ] {
            c.feed(&f, &mut em).unwrap();
        }
        let r = c.finish().unwrap();
        assert_eq!((r.usage.input_tokens, r.usage.cache_read_tokens, r.usage.output_tokens), (103 + 2749 + 5, 5, 9));
    }

    #[test]
    fn invalid_tool_json_is_marked_and_stream_error_surfaces() {
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut em = Emitter::new(&tx);
        let mut c = Collector::default();
        c.feed(&json!({"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"a","name":"n","input":{}}}), &mut em).unwrap();
        c.feed(&json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"tab"}}), &mut em).unwrap();
        c.feed(&json!({"type":"content_block_stop","index":0}), &mut em).unwrap();
        assert!(c.blocks[0].as_ref().unwrap()["input"].get("__invalid_json").is_some());
        let e = c.feed(&json!({"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}), &mut em).unwrap_err();
        assert!(e.is_retryable());
        // message_stop 없이 끝나면 끊김
        assert!(Collector::default().finish().is_err());
    }
}
