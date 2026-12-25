//! 가짜 서버(axum, 127.0.0.1 임의 포트)로 실제 HTTP·SSE 경로를 시험한다: 스트리밍, 오류 상태, 재시도(`retry-after`),
//! 스트림 안 오류, 취소, 도구 왕복, OpenAI 호환. 키가 없어도 돈다(실제 API 를 부르지 않는다).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use lumi_ai::{
    ApiKey, CancellationToken, ProviderConfig, ProviderKind, Request, RetryPolicy, StopReason, StreamEvent, ToolOutput,
    build_provider,
};
use serde_json::{Value, json};

/// 시나리오: 요청 번호(0부터)별로 응답을 고른다.
type Script = Arc<dyn Fn(usize, &Value, &HeaderMap) -> Response + Send + Sync>;

#[derive(Clone)]
struct Fake {
    hits: Arc<AtomicUsize>,
    bodies: Arc<std::sync::Mutex<Vec<Value>>>,
    script: Script,
}

async fn handler(State(f): State<Fake>, headers: HeaderMap, body: String) -> Response {
    let n = f.hits.fetch_add(1, Ordering::SeqCst);
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    f.bodies.lock().unwrap().push(v.clone());
    (f.script)(n, &v, &headers)
}

async fn serve(script: Script) -> (String, Fake) {
    let fake = Fake { hits: Arc::default(), bodies: Arc::default(), script };
    let app = Router::new()
        .route("/v1/messages", post(handler))
        .route("/v1/chat/completions", post(handler))
        .with_state(fake.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (format!("http://{addr}"), fake)
}

fn sse(events: &[Value]) -> String {
    events
        .iter()
        .map(|e| format!("event: {}\ndata: {}\n\n", e["type"].as_str().unwrap_or("message"), e))
        .collect()
}

fn sse_response(text: String) -> Response {
    ([("content-type", "text/event-stream")], text).into_response()
}

fn anthropic_text(text: &[&str], stop: &str) -> String {
    let mut ev = vec![
        json!({"type":"message_start","message":{"model":"claude-sonnet-5-5","usage":{"input_tokens":12,"output_tokens":1}}}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}),
        json!({"type":"ping"}),
    ];
    for t in text {
        ev.push(json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":t}}));
    }
    ev.push(json!({"type":"content_block_stop","index":0}));
    ev.push(json!({"type":"message_delta","delta":{"stop_reason":stop},"usage":{"output_tokens":9}}));
    ev.push(json!({"type":"message_stop"}));
    sse(&ev)
}

fn config(kind: ProviderKind, base: &str) -> ProviderConfig {
    let mut c = ProviderConfig::new(kind);
    c.base_url = match kind {
        ProviderKind::Anthropic => base.to_string(),
        ProviderKind::OpenAiCompatible => format!("{base}/v1"),
        ProviderKind::Cli => unreachable!(),
    };
    c.api_key = Some(ApiKey::new("sk-test-0123456789abcdef"));
    c.retry = RetryPolicy { max_retries: 3, base_delay: Duration::from_millis(20), max_delay: Duration::from_millis(200) };
    c.read_timeout = Duration::from_secs(5);
    c
}

fn drain(rx: &mut tokio::sync::mpsc::UnboundedReceiver<StreamEvent>) -> Vec<StreamEvent> {
    let mut v = Vec::new();
    while let Ok(e) = rx.try_recv() {
        v.push(e);
    }
    v
}

fn texts(ev: &[StreamEvent]) -> String {
    ev.iter()
        .filter_map(|e| match e {
            StreamEvent::TextDelta(t) => Some(t.as_str()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn anthropic_streams_text_with_headers() {
    let (base, fake) = serve(Arc::new(|_, _, h| {
        assert_eq!(h.get("x-api-key").unwrap(), "sk-test-0123456789abcdef");
        assert_eq!(h.get("anthropic-version").unwrap(), "2023-06-01");
        assert!(h.get("anthropic-beta").is_none(), "대체 모델은 공식 주소에서만");
        // 한글이 바이트 경계에서 갈리게 큰 조각 + 작은 조각
        sse_response(anthropic_text(&["SELECT ", "고객", " FROM t"], "end_turn"))
    }))
    .await;
    let p = build_provider(config(ProviderKind::Anthropic, &base)).unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let r = lumi_ai::stream(p.as_ref(), &Request { system: "s".into(), messages: vec![lumi_ai::Message::user("q")], ..Default::default() }, &CancellationToken::new(), &tx)
        .await
        .unwrap();
    assert_eq!(r.message.text(), "SELECT 고객 FROM t");
    assert_eq!(r.usage.output_tokens, 9);
    let ev = drain(&mut rx);
    assert_eq!(texts(&ev), "SELECT 고객 FROM t");
    assert_eq!(ev.last(), Some(&StreamEvent::Finished(Ok(StopReason::EndTurn))));
    assert_eq!(fake.hits.load(Ordering::SeqCst), 1);
    assert_eq!(fake.bodies.lock().unwrap()[0]["stream"], true);
}

#[tokio::test]
async fn retries_429_and_529_then_succeeds() {
    let (base, fake) = serve(Arc::new(|n, _, _| match n {
        0 => (StatusCode::TOO_MANY_REQUESTS, [("retry-after", "0.05")], r#"{"type":"error","error":{"type":"rate_limit_error","message":"slow down"}}"#).into_response(),
        1 => Response::builder().status(529).body(Body::from(r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#)).unwrap(),
        _ => sse_response(anthropic_text(&["ok"], "end_turn")),
    }))
    .await;
    let p = build_provider(config(ProviderKind::Anthropic, &base)).unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let r = lumi_ai::stream(p.as_ref(), &Request { messages: vec![lumi_ai::Message::user("q")], ..Default::default() }, &CancellationToken::new(), &tx)
        .await
        .unwrap();
    assert_eq!(r.message.text(), "ok");
    assert_eq!(fake.hits.load(Ordering::SeqCst), 3);
    let ev = drain(&mut rx);
    let retries: Vec<_> = ev.iter().filter(|e| matches!(e, StreamEvent::Retrying { .. })).collect();
    assert_eq!(retries.len(), 2);
    assert!(matches!(retries[0], StreamEvent::Retrying { attempt: 1, delay_ms: 50, .. }), "{:?}", retries[0]);
}

#[tokio::test]
async fn non_retryable_error_stops_and_redacts_key() {
    let (base, fake) = serve(Arc::new(|_, _, _| {
        (StatusCode::UNAUTHORIZED, r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key sk-test-0123456789abcdef"}}"#).into_response()
    }))
    .await;
    let p = build_provider(config(ProviderKind::Anthropic, &base)).unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let e = lumi_ai::stream(p.as_ref(), &Request { messages: vec![lumi_ai::Message::user("q")], ..Default::default() }, &CancellationToken::new(), &tx)
        .await
        .unwrap_err();
    assert!(e.is_auth(), "{e:?}");
    assert!(!e.to_string().contains("0123456789abcdef"), "키가 오류에 새면 안 된다: {e}");
    assert_eq!(fake.hits.load(Ordering::SeqCst), 1);
    assert!(matches!(drain(&mut rx).last(), Some(StreamEvent::Finished(Err(_)))));
}

#[tokio::test]
async fn gives_up_after_max_retries() {
    let (base, fake) = serve(Arc::new(|_, _, _| (StatusCode::SERVICE_UNAVAILABLE, "busy").into_response())).await;
    let p = build_provider(config(ProviderKind::Anthropic, &base)).unwrap();
    let e = lumi_ai::complete(p.as_ref(), &Request { messages: vec![lumi_ai::Message::user("q")], ..Default::default() }, &CancellationToken::new())
        .await
        .unwrap_err();
    assert!(matches!(e, lumi_ai::AiError::Http { status: 503, .. }), "{e:?}");
    assert_eq!(fake.hits.load(Ordering::SeqCst), 4, "처음 + 재시도 3");
}

#[tokio::test]
async fn stream_error_after_text_is_not_retried() {
    let (base, fake) = serve(Arc::new(|_, _, _| {
        let mut s = String::new();
        s.push_str(&sse(&[
            json!({"type":"message_start","message":{"model":"m","usage":{"input_tokens":1}}}),
            json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}),
            json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"부분"}}),
            json!({"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}),
        ]));
        sse_response(s)
    }))
    .await;
    let p = build_provider(config(ProviderKind::Anthropic, &base)).unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let e = lumi_ai::stream(p.as_ref(), &Request { messages: vec![lumi_ai::Message::user("q")], ..Default::default() }, &CancellationToken::new(), &tx)
        .await
        .unwrap_err();
    assert!(matches!(e, lumi_ai::AiError::Stream { .. }));
    assert_eq!(fake.hits.load(Ordering::SeqCst), 1, "글을 보낸 뒤에는 다시 보내지 않는다");
    assert_eq!(texts(&drain(&mut rx)), "부분");
}

#[tokio::test]
async fn cancel_stops_a_hanging_stream_and_still_finishes() {
    let (base, _fake) = serve(Arc::new(|_, _, _| {
        // 첫 조각만 보내고 오래 멈추는 스트림
        let first = sse(&[
            json!({"type":"message_start","message":{"model":"m","usage":{}}}),
            json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}),
            json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"생각 중"}}),
        ]);
        let stream = futures_util::stream::unfold(0, move |i| {
            let first = first.clone();
            async move {
                match i {
                    0 => Some((Ok::<_, std::io::Error>(first), 1)),
                    _ => {
                        tokio::time::sleep(Duration::from_secs(30)).await;
                        None
                    }
                }
            }
        });
        Response::builder().header("content-type", "text/event-stream").body(Body::from_stream(stream)).unwrap()
    }))
    .await;
    let p = build_provider(config(ProviderKind::Anthropic, &base)).unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let cancel = CancellationToken::new();
    let c2 = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        c2.cancel();
    });
    let started = Instant::now();
    let e = lumi_ai::stream(p.as_ref(), &Request { messages: vec![lumi_ai::Message::user("q")], ..Default::default() }, &cancel, &tx)
        .await
        .unwrap_err();
    assert_eq!(e, lumi_ai::AiError::Cancelled);
    assert!(started.elapsed() < Duration::from_secs(5));
    let ev = drain(&mut rx);
    assert_eq!(texts(&ev), "생각 중");
    assert!(matches!(ev.last(), Some(StreamEvent::Finished(Err(_)))), "취소에도 끝 알림: {ev:?}");
}

#[tokio::test]
async fn tool_round_trip_with_schema_tools() {
    let (base, fake) = serve(Arc::new(|n, body, _| {
        if n == 0 {
            assert!(body["tools"].as_array().is_some_and(|t| t.len() == 2));
            sse_response(sse(&[
                json!({"type":"message_start","message":{"model":"m","usage":{"input_tokens":3}}}),
                json!({"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"tu1","name":"list_tables","input":{}}}),
                json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"pattern\":\"ord\"}"}}),
                json!({"type":"content_block_stop","index":0}),
                json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":5}}),
                json!({"type":"message_stop"}),
            ]))
        } else {
            // 두 번째 요청에는 도구 결과가 들어 있다
            let last = &body["messages"].as_array().unwrap().last().unwrap()["content"][0];
            assert_eq!(last["type"], "tool_result");
            assert_eq!(last["tool_use_id"], "tu1");
            assert_eq!(last["content"], "orders");
            sse_response(anthropic_text(&["```sql\nSELECT * FROM orders\n```"], "end_turn"))
        }
    }))
    .await;
    struct Fixed;
    impl lumi_ai::ToolHandler for Fixed {
        fn call(&self, name: &str, input: &Value) -> ToolOutput {
            assert_eq!((name, input["pattern"].as_str()), ("list_tables", Some("ord")));
            ToolOutput { content: "orders".into(), is_error: false }
        }
    }
    let p = build_provider(config(ProviderKind::Anthropic, &base)).unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let req = Request { messages: vec![lumi_ai::Message::user("주문")], tools: tool_specs(), ..Default::default() };
    let conv = lumi_ai::converse(p.as_ref(), req, Some(&Fixed), 4, &CancellationToken::new(), &tx).await.unwrap();
    assert_eq!(conv.tool_calls, 1);
    assert_eq!(conv.new_messages.len(), 3);
    assert_eq!(lumi_ai::codeblock::first_sql(&conv.text()).as_deref(), Some("SELECT * FROM orders"));
    assert_eq!(conv.usage.output_tokens, 5 + 9);
    assert_eq!(fake.hits.load(Ordering::SeqCst), 2);
    let ev = drain(&mut rx);
    assert_eq!(ev.iter().filter(|e| matches!(e, StreamEvent::Finished(_))).count(), 1, "끝 알림은 한 번");
}

#[tokio::test]
async fn openai_compatible_without_key_on_localhost() {
    let (base, _fake) = serve(Arc::new(|_, body, h| {
        assert!(h.get("authorization").is_none());
        assert_eq!(body["stream_options"]["include_usage"], true);
        let chunks = [
            r#"{"model":"llama3.1","choices":[{"index":0,"delta":{"role":"assistant","content":"안"}}]}"#,
            r#"{"choices":[{"index":0,"delta":{"content":"녕"},"finish_reason":"length"}]}"#,
            r#"{"choices":[],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#,
            "[DONE]",
        ];
        sse_response(chunks.iter().map(|c| format!("data: {c}\n\n")).collect())
    }))
    .await;
    let mut cfg = config(ProviderKind::OpenAiCompatible, &base);
    cfg.api_key = None;
    cfg.model = "llama3.1".into();
    let p = build_provider(cfg).unwrap();
    let r = lumi_ai::complete(p.as_ref(), &Request { messages: vec![lumi_ai::Message::user("q")], ..Default::default() }, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(r.message.text(), "안녕");
    assert_eq!(r.stop, StopReason::MaxTokens, "잘림을 알린다");
    assert_eq!(r.usage.output_tokens, 2);
}

/// OpenAI 호환 SSE 응답(글 조각들 + 끝 까닭).
fn openai_text(parts: &[&str], finish: &str) -> Response {
    let mut out = String::new();
    for p in parts {
        out.push_str(&format!("data: {}

", json!({"model":"m","choices":[{"index":0,"delta":{"content":p}}]})));
    }
    out.push_str(&format!("data: {}

", json!({"choices":[{"index":0,"delta":{},"finish_reason":finish}]})));
    out.push_str("data: [DONE]

");
    sse_response(out)
}

fn local_config(base: &str) -> ProviderConfig {
    let mut cfg = config(ProviderKind::OpenAiCompatible, base);
    cfg.api_key = None;
    cfg.model = "qwen".into();
    cfg
}

/// 실제 로컬 모델(Qwen2.5-Coder + Ollama)에서 본 꼴: 서버가 도구 호출을 못 알아보고 JSON 을 글로 보낸다.
/// 글로 온 호출을 되살려 도구를 실행하고, 그 JSON 은 화면 사건으로 새지 않는다.
#[tokio::test]
async fn openai_compatible_recovers_tool_call_sent_as_text() {
    let (base, fake) = serve(Arc::new(|n, body, _| {
        if n == 0 {
            openai_text(&["{\"name\": \"describe", "_table\", \"arguments\": {\"table\": \"orders\"}}"], "stop")
        } else {
            // 되살린 호출이 OpenAI 꼴(assistant tool_calls + tool 결과)로 돌아간다.
            let msgs = body["messages"].as_array().unwrap();
            let call = &msgs[msgs.len() - 2];
            assert_eq!(call["tool_calls"][0]["function"]["name"], "describe_table");
            assert_eq!(msgs.last().unwrap()["role"], "tool");
            assert_eq!(msgs.last().unwrap()["content"], "TABLE orders");
            openai_text(&["```sql
SELECT 1
```"], "stop")
        }
    }))
    .await;
    struct Fixed;
    impl lumi_ai::ToolHandler for Fixed {
        fn call(&self, name: &str, input: &Value) -> ToolOutput {
            assert_eq!((name, input["table"].as_str()), ("describe_table", Some("orders")));
            ToolOutput { content: "TABLE orders".into(), is_error: false }
        }
    }
    let p = build_provider(local_config(&base)).unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let req = Request { messages: vec![lumi_ai::Message::user("q")], tools: tool_specs(), ..Default::default() };
    let conv = lumi_ai::converse(p.as_ref(), req, Some(&Fixed), 4, &CancellationToken::new(), &tx).await.unwrap();
    assert_eq!((conv.tool_calls, fake.hits.load(Ordering::SeqCst)), (1, 2));
    assert_eq!(conv.answer(), "```sql
SELECT 1
```");
    let shown = texts(&drain(&mut rx));
    assert!(!shown.contains("describe_table"), "호출 JSON 이 화면에 새지 않는다: {shown}");
}

/// 답 검토: 처리기가 고칠 것을 알리면 한 번 더 묻고, 마지막 답이 고친 답이다. 끝 알림은 한 번.
#[tokio::test]
async fn review_asks_once_more_and_answer_is_the_corrected_one() {
    let (base, fake) = serve(Arc::new(|n, body, _| {
        if n == 1 {
            let last = body["messages"].as_array().unwrap().last().unwrap().clone();
            assert_eq!(last["role"], "user");
            assert!(last["content"].as_str().unwrap().contains("REVIEW"), "{last}");
        }
        match n {
            0 => openai_text(&["```sql
SELECT bad FROM t
```"], "stop"),
            _ => openai_text(&["```sql
SELECT good FROM t
```"], "stop"),
        }
    }))
    .await;
    struct Reviewer;
    impl lumi_ai::ToolHandler for Reviewer {
        fn call(&self, _: &str, _: &Value) -> ToolOutput {
            ToolOutput { content: String::new(), is_error: true }
        }
        fn review(&self, answer: &str) -> Option<String> {
            answer.contains("bad").then(|| "REVIEW: fix it".to_string())
        }
    }
    let p = build_provider(local_config(&base)).unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let req = Request { messages: vec![lumi_ai::Message::user("q")], tools: tool_specs(), ..Default::default() };
    let conv = lumi_ai::converse(p.as_ref(), req, Some(&Reviewer), 4, &CancellationToken::new(), &tx).await.unwrap();
    assert_eq!(fake.hits.load(Ordering::SeqCst), 2, "검토는 한 번만");
    assert_eq!(lumi_ai::codeblock::first_sql(&conv.answer()).as_deref(), Some("SELECT good FROM t"));
    assert_eq!(conv.new_messages.len(), 3, "답 + 검토 요청 + 고친 답");
    let ev = drain(&mut rx);
    let at = ev.iter().position(|e| *e == StreamEvent::Reviewing).expect("검토 알림");
    assert!(texts(&ev[..at]).contains("bad") && texts(&ev[at..]).contains("good"), "알림은 두 답 사이: {ev:?}");
    assert_eq!(ev.iter().filter(|e| matches!(e, StreamEvent::Finished(_))).count(), 1);
}

/// SQL 검사(자가 수정): 검사가 실패하면 DB 오류를 한 번만 돌려준다(고친 답이 또 틀려도 더 묻지 않는다).
#[tokio::test]
async fn sql_check_feeds_the_error_back_once() {
    let (base, fake) = serve(Arc::new(|n, body, _| {
        if n == 1 {
            let last = body["messages"].as_array().unwrap().last().unwrap().clone();
            let t = last["content"].as_str().unwrap();
            assert!(t.contains("no such column: nme") && t.contains("dry-run"), "{last}");
        }
        match n {
            0 => openai_text(&["```sql\nSELECT nme FROM t\n```"], "stop"),
            1 => openai_text(&["```sql\nSELECT nam FROM t\n```"], "stop"),
            _ => openai_text(&["```sql\nSELECT name FROM t\n```"], "stop"),
        }
    }))
    .await;
    struct Checker(AtomicUsize);
    #[async_trait::async_trait]
    impl lumi_ai::SqlChecker for Checker {
        async fn check(&self, sql: &str) -> Option<String> {
            self.0.fetch_add(1, Ordering::SeqCst);
            (!sql.contains("name")).then(|| format!("no such column: {}", sql.split_whitespace().nth(1).unwrap()))
        }
    }
    let checker = Checker(AtomicUsize::new(0));
    let p = build_provider(local_config(&base)).unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let req = Request { messages: vec![lumi_ai::Message::user("q")], ..Default::default() };
    let conv = lumi_ai::converse_checked(p.as_ref(), req, None, Some(&checker), 4, &CancellationToken::new(), &tx)
        .await
        .unwrap();
    assert_eq!(fake.hits.load(Ordering::SeqCst), 2, "검사 되묻기는 한 번만");
    assert_eq!(checker.0.load(Ordering::SeqCst), 1);
    assert_eq!(lumi_ai::codeblock::first_sql(&conv.answer()).as_deref(), Some("SELECT nam FROM t"));
    let ev = drain(&mut rx);
    assert_eq!(ev.iter().filter(|e| **e == StreamEvent::Reviewing).count(), 1);
    assert_eq!(ev.iter().filter(|e| matches!(e, StreamEvent::Finished(_))).count(), 1);
    // 알림 순서: 검사 시작 → 실패(오류 글) → 되묻기. 고친 답은 다시 검사하지 않는다(한 번만).
    let checking = ev.iter().position(|e| *e == StreamEvent::Checking).expect("검사 시작 알림");
    let failed = ev.iter().position(|e| matches!(e, StreamEvent::CheckFailed(m) if m.contains("no such column: nme"))).expect("검사 실패 알림");
    let review = ev.iter().position(|e| *e == StreamEvent::Reviewing).unwrap();
    assert!(checking < failed && failed < review, "{ev:?}");
    assert_eq!(ev.iter().filter(|e| matches!(e, StreamEvent::CheckFailed(_))).count(), 1);
    assert_eq!(ev.iter().filter(|e| **e == StreamEvent::Checking).count(), 1);
    // 검사기 없이는 그대로(converse 와 같다)
    let (base, fake) = serve(Arc::new(|_, _, _| openai_text(&["```sql\nSELECT nme FROM t\n```"], "stop"))).await;
    let p = build_provider(local_config(&base)).unwrap();
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let req = Request { messages: vec![lumi_ai::Message::user("q")], ..Default::default() };
    lumi_ai::converse_checked(p.as_ref(), req, None, None, 4, &CancellationToken::new(), &tx).await.unwrap();
    assert_eq!(fake.hits.load(Ordering::SeqCst), 1);
}

/// SQL 검사는 답의 모든 SQL 블록을 본다: 둘째 블록만 틀려도 되묻고(몇 번째 블록인지 붙여), 검사기의 되묻기 글을 쓴다.
/// 모두 통과하면 모델을 더 부르지 않는다(지연·토큰 증가 없음). SQL 블록이 없는 글 답은 검사하지 않는다.
#[tokio::test]
async fn sql_check_covers_every_block_and_uses_checker_message() {
    struct Checker(AtomicUsize);
    #[async_trait::async_trait]
    impl lumi_ai::SqlChecker for Checker {
        async fn check(&self, sql: &str) -> Option<String> {
            self.0.fetch_add(1, Ordering::SeqCst);
            sql.contains("nme").then(|| "no such column: nme".to_string())
        }
        fn retry_message(&self, error: &str) -> String {
            lumi_ai::check_failed_message_full(error)
        }
    }
    // 둘째 블록이 틀림 → 되묻기 한 번(글 전체를 다시 달라는 글)
    let (base, fake) = serve(Arc::new(|n, body, _| {
        if n == 1 {
            let last = body["messages"].as_array().unwrap().last().unwrap().clone();
            let t = last["content"].as_str().unwrap();
            assert!(t.contains("SQL block 2: no such column: nme") && t.contains("whole answer"), "{last}");
        }
        match n {
            0 => openai_text(&["설명입니다.\n\n```sql\nSELECT name FROM t\n```\n\n고친 꼴:\n\n```sql\nSELECT nme FROM t\n```"], "stop"),
            _ => openai_text(&["설명입니다.\n\n```sql\nSELECT name FROM t\n```"], "stop"),
        }
    }))
    .await;
    let checker = Checker(AtomicUsize::new(0));
    let p = build_provider(local_config(&base)).unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let req = Request { messages: vec![lumi_ai::Message::user("q")], ..Default::default() };
    lumi_ai::converse_checked(p.as_ref(), req, None, Some(&checker), 4, &CancellationToken::new(), &tx).await.unwrap();
    assert_eq!(fake.hits.load(Ordering::SeqCst), 2);
    assert_eq!(checker.0.load(Ordering::SeqCst), 2, "블록 둘을 모두 검사");
    let ev = drain(&mut rx);
    assert!(ev.iter().any(|e| matches!(e, StreamEvent::CheckFailed(m) if m.starts_with("SQL block 2:"))), "{ev:?}");

    // 모두 통과: 모델 한 번만
    let (base, fake) = serve(Arc::new(|_, _, _| openai_text(&["```sql\nSELECT name FROM t\n```\n```sql\nSELECT id FROM t\n```"], "stop"))).await;
    let checker = Checker(AtomicUsize::new(0));
    let p = build_provider(local_config(&base)).unwrap();
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let req = Request { messages: vec![lumi_ai::Message::user("q")], ..Default::default() };
    lumi_ai::converse_checked(p.as_ref(), req, None, Some(&checker), 4, &CancellationToken::new(), &tx).await.unwrap();
    assert_eq!((fake.hits.load(Ordering::SeqCst), checker.0.load(Ordering::SeqCst)), (1, 2));

    // SQL 블록 없는 글 답: 검사 없음, 검사 시작 알림도 없음
    let (base, fake) = serve(Arc::new(|_, _, _| openai_text(&["이 쿼리는 주문을 셉니다."], "stop"))).await;
    let checker = Checker(AtomicUsize::new(0));
    let p = build_provider(local_config(&base)).unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let req = Request { messages: vec![lumi_ai::Message::user("q")], ..Default::default() };
    lumi_ai::converse_checked(p.as_ref(), req, None, Some(&checker), 4, &CancellationToken::new(), &tx).await.unwrap();
    assert_eq!((fake.hits.load(Ordering::SeqCst), checker.0.load(Ordering::SeqCst)), (1, 0));
    assert!(!drain(&mut rx).contains(&StreamEvent::Checking));
}

/// Gemini OpenAI 호환 모양: `index` 없는 병렬 tool_calls 둘(첫 호출에 thought_signature), 그다음 요청에는
/// 같은 호출에 서명이 그대로 되돌아가야 한다(Gemini 3 은 없으면 400 — 가짜 서버도 그렇게 군다).
#[tokio::test]
async fn gemini_unindexed_tool_calls_and_thought_signature_round_trip() {
    let (base, fake) = serve(Arc::new(|n, body, _| {
        if n == 0 {
            let chunks = [
                json!({"model":"gemini-3-flash","choices":[{"index":0,"delta":{"role":"assistant","tool_calls":[
                    {"id":"function-call-1","type":"function","extra_content":{"google":{"thought_signature":"c2lnLUE="}},
                     "function":{"name":"describe_table","arguments":"{\"table\":\"orders\"}"}}]}}]}),
                json!({"choices":[{"index":0,"delta":{"tool_calls":[
                    {"id":"function-call-2","type":"function","function":{"name":"describe_table","arguments":"{\"table\":\"items\"}"}}]},
                    "finish_reason":"tool_calls"}]}),
            ];
            let mut s: String = chunks.iter().map(|c| format!("data: {c}\n\n")).collect();
            s.push_str("data: [DONE]\n\n");
            return sse_response(s);
        }
        let msgs = body["messages"].as_array().unwrap();
        let asst = msgs.iter().find(|m| m["role"] == "assistant").unwrap();
        let calls = asst["tool_calls"].as_array().unwrap();
        if calls.len() != 2 || calls[0]["extra_content"]["google"]["thought_signature"] != "c2lnLUE=" {
            return (StatusCode::BAD_REQUEST, r#"{"error":{"code":400,"message":"Function call is missing a thought_signature in functionCall parts.","status":"INVALID_ARGUMENT"}}"#).into_response();
        }
        assert!(calls[1].get("extra_content").is_none(), "서명이 없던 호출에는 붙이지 않는다");
        let results: Vec<_> = msgs.iter().filter(|m| m["role"] == "tool").collect();
        assert_eq!(results.len(), 2);
        assert_eq!((results[0]["tool_call_id"].as_str(), results[1]["tool_call_id"].as_str()), (Some("function-call-1"), Some("function-call-2")));
        openai_text(&["```sql\nSELECT * FROM orders JOIN items USING (order_id)\n```"], "stop")
    }))
    .await;
    struct Tables;
    impl lumi_ai::ToolHandler for Tables {
        fn call(&self, _: &str, input: &Value) -> ToolOutput {
            ToolOutput { content: format!("TABLE {}", input["table"].as_str().unwrap()), is_error: false }
        }
    }
    let mut cfg = config(ProviderKind::OpenAiCompatible, &base);
    cfg.model = "gemini-3-flash".into();
    let p = build_provider(cfg).unwrap();
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let req = Request { messages: vec![lumi_ai::Message::user("q")], tools: tool_specs(), ..Default::default() };
    let conv = lumi_ai::converse(p.as_ref(), req, Some(&Tables), 4, &CancellationToken::new(), &tx).await.unwrap();
    assert_eq!((conv.tool_calls, fake.hits.load(Ordering::SeqCst)), (2, 2));
    assert!(conv.answer().contains("JOIN items"));
    // 대화 기록(JSON)에 서명이 남아 다음 차례에도 되돌려 보낼 수 있다.
    let saved = serde_json::to_string(&conv.new_messages).unwrap();
    assert!(saved.contains("c2lnLUE="), "{saved}");
    let back: Vec<lumi_ai::Message> = serde_json::from_str(&saved).unwrap();
    assert_eq!(back, conv.new_messages);
}

/// `stream_options`를 모르는 서버(400): 그 칸만 빼고 한 번 다시 보내고, 같은 제공자로는 다시 보내지 않는다.
#[tokio::test]
async fn retries_once_without_stream_options_when_rejected() {
    let (base, fake) = serve(Arc::new(|_, body, _| {
        if body.get("stream_options").is_some() {
            return (StatusCode::BAD_REQUEST, r#"[{"error":{"code":400,"message":"Invalid JSON payload received. Unknown name \"stream_options\": Cannot find field.","status":"INVALID_ARGUMENT"}}]"#).into_response();
        }
        openai_text(&["ok"], "stop")
    }))
    .await;
    let p = build_provider(local_config(&base)).unwrap();
    let q = || Request { messages: vec![lumi_ai::Message::user("q")], ..Default::default() };
    let r = lumi_ai::complete(p.as_ref(), &q(), &CancellationToken::new()).await.unwrap();
    assert_eq!(r.message.text(), "ok");
    assert_eq!(r.usage.input_tokens, 0, "사용량은 못 받는다");
    assert_eq!(fake.hits.load(Ordering::SeqCst), 2);
    lumi_ai::complete(p.as_ref(), &q(), &CancellationToken::new()).await.unwrap();
    assert_eq!(fake.hits.load(Ordering::SeqCst), 3, "두 번째 요청은 처음부터 빼고 보낸다");
    // 다른 400 은 그대로 오류(다시 보내지 않는다)
    let (base, fake) = serve(Arc::new(|_, _, _| (StatusCode::BAD_REQUEST, r#"{"error":{"message":"model not found"}}"#).into_response())).await;
    let p = build_provider(local_config(&base)).unwrap();
    assert!(lumi_ai::complete(p.as_ref(), &q(), &CancellationToken::new()).await.is_err());
    assert_eq!(fake.hits.load(Ordering::SeqCst), 1);
}

/// 빈 응답(추론에 한도를 다 씀)은 HTTP 경로에서도 오류다(기존 Muse Spark 대응 유지).
#[tokio::test]
async fn empty_answer_is_an_error_over_http() {
    let (base, _fake) = serve(Arc::new(|_, _, _| openai_text(&[], "stop"))).await;
    let p = build_provider(local_config(&base)).unwrap();
    let e = lumi_ai::complete(p.as_ref(), &Request { messages: vec![lumi_ai::Message::user("q")], ..Default::default() }, &CancellationToken::new())
        .await
        .unwrap_err();
    assert!(e.to_string().contains("빈 응답"), "{e}");
}

#[test]
fn refuses_bad_configs() {
    let mut c = ProviderConfig::new(ProviderKind::Anthropic);
    assert!(build_provider(c.clone()).is_err(), "키 없음");
    c.api_key = Some(ApiKey::new("sk-ant-xxxxxxxxxxxxxxxxxxxx"));
    c.base_url = "http://api.example.com".into();
    assert!(build_provider(c.clone()).is_err(), "키를 평문 http 로 보내지 않는다");
    c.base_url = "ftp://x".into();
    assert!(build_provider(c).is_err());
}

/// 시험용 도구 정의 둘(`list_tables`·`describe_table`).
fn tool_specs() -> Vec<lumi_ai::ToolSpec> {
    let spec = |name: &str, key: &str| lumi_ai::ToolSpec {
        name: name.into(),
        description: "d".into(),
        input_schema: serde_json::json!({ "type": "object", "properties": { key: { "type": "string" } }, "additionalProperties": false }),
    };
    vec![spec("list_tables", "pattern"), spec("describe_table", "table")]
}
