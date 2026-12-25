//! 도구 왕복 대화: 모델이 도구를 부르면 실행하고 결과를 돌려주기를 `max_rounds`번까지 되풀이한다.
//! 도구 결과는 한 사용자 메시지에 모두 담는다(병렬 호출). 끝 알림([`StreamEvent::Finished`])은 마지막에 한 번.

use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use crate::error::AiError;
use crate::provider::{Provider, stream_once};
use crate::types::ToolOutput;
use crate::types::{Block, Message, Request, Role, StopReason, StreamEvent, Usage};

/// 도구 실행기(동기). 기다릴 일이 없는 처리기(MDStudio 문서 도구)는 이것을 구현한다.
/// 대화 루프는 [`SyncTools`] 어댑터로 [`AsyncToolHandler`]처럼 부른다.
pub trait ToolHandler: Send + Sync {
    fn call(&self, name: &str, input: &Value) -> ToolOutput;

    /// 끝난 답(도구 호출 없음)을 검토한다. 고칠 것이 있으면 모델에게 보낼 사용자 글을 돌려준다(한 대화에 한 번,
    /// 차례가 남았을 때만 보낸다). 기본은 검토하지 않는다.
    fn review(&self, _answer: &str) -> Option<String> {
        None
    }
}

/// 도구 실행기(비동기). 앱 명령처럼 다른 스레드(UI)의 답을 기다리는 처리기가 구현한다(docs/90 4.1 — `ToolBridge`).
///
/// 대화 루프는 한 차례의 호출들을 **차례로** 기다린다(병렬 금지 — 한 차례 쓰기 하나 규칙과 화면 순서).
/// 대화가 취소되면 기다리던 `call` 미래를 버린다(처리기는 버려져도 안전해야 한다 — 채널 수신자를 버리는 꼴).
#[async_trait::async_trait]
pub trait AsyncToolHandler: Send + Sync {
    async fn call(&self, name: &str, input: &Value) -> ToolOutput;

    /// [`ToolHandler::review`]와 같다.
    fn review(&self, _answer: &str) -> Option<String> {
        None
    }

    /// 모델 응답 하나의 도구 호출들을 실행하기 직전에 부른다(차례 경계). "한 차례 쓰기 하나" 같은 차례 단위 규칙용(docs/90 6절).
    fn round_start(&self) {}
}

/// 동기 [`ToolHandler`]를 [`AsyncToolHandler`]로 감싼다(바로 끝나는 미래).
pub struct SyncTools<'a>(pub &'a dyn ToolHandler);

#[async_trait::async_trait]
impl AsyncToolHandler for SyncTools<'_> {
    async fn call(&self, name: &str, input: &Value) -> ToolOutput {
        self.0.call(name, input)
    }

    fn review(&self, answer: &str) -> Option<String> {
        self.0.review(answer)
    }
}

/// 끝난 답의 SQL 을 실행하지 않고 검사하는 쪽(앱: 세션에서 준비·`EXPLAIN`). 오류가 있으면 DB 오류 글을 돌려준다.
/// [`converse_checked`]가 오류를 모델에게 한 번 돌려주어 고치게 한다(자가 수정).
#[async_trait::async_trait]
pub trait SqlChecker: Send + Sync {
    async fn check(&self, sql: &str) -> Option<String>;

    /// 검사 오류를 모델에게 돌려줄 글. 기본은 고친 SQL 블록을 달라는 [`check_failed_message`]다. 글이 답인 작업(설명·리뷰 …)은
    /// 답 전체를 다시 달라고 바꿀 수 있다([`check_failed_message_full`]).
    fn retry_message(&self, error: &str) -> String {
        check_failed_message(error)
    }
}

/// 한 답에서 검사할 최대 SQL 블록 수. 검사는 실행 없는 준비(EXPLAIN)라 싸지만 답이 길어도 끝이 있게 한다.
pub const MAX_CHECKED_BLOCKS: usize = 4;

/// 검사 오류를 모델에게 돌려줄 글.
pub fn check_failed_message(error: &str) -> String {
    format!(
        "A dry-run check of the SQL in your answer on the database failed (the query was prepared, not executed):\n\n{}\n\n\
         Fix the SQL. If a column or table name is wrong, use only names shown in the schema or call describe_table. \
         Reply with the corrected ```sql block.",
        error.trim()
    )
}

/// [`check_failed_message`]와 같되 답 전체(설명 글 포함)를 SQL 만 고쳐 다시 달라고 한다(글이 답인 작업용).
pub fn check_failed_message_full(error: &str) -> String {
    format!(
        "A dry-run check of the SQL in your answer on the database failed (the query was prepared, not executed):

{}

         Fix only the SQL. If a column or table name is wrong, use only names shown in the schema or call describe_table.          Reply with your whole answer again, with the corrected ```sql block(s).",
        error.trim()
    )
}

/// 답의 SQL 블록들을 차례로 검사해 오류를 모은다. 블록이 여럿이면 몇 번째 블록인지 붙인다. 오류가 없으면 `None`.
async fn check_blocks(checker: &dyn SqlChecker, blocks: &[String], cancel: &CancellationToken) -> Option<String> {
    let mut errors = Vec::new();
    for (i, sql) in blocks.iter().enumerate() {
        if cancel.is_cancelled() {
            return None;
        }
        if let Some(e) = checker.check(sql).await {
            errors.push(if blocks.len() > 1 { format!("SQL block {}: {}", i + 1, e.trim()) } else { e });
        }
    }
    (!errors.is_empty()).then(|| errors.join("

"))
}

/// 대화 결과.
#[derive(Debug, Clone, PartialEq)]
pub struct Conversation {
    /// 이번에 새로 생긴 메시지(모델 답, 도구 결과 …). 다음 요청의 기록에 그대로 붙인다.
    pub new_messages: Vec<Message>,
    pub stop: StopReason,
    pub usage: Usage,
    pub model: Option<String>,
    /// 도구를 부른 횟수.
    pub tool_calls: usize,
}

impl Conversation {
    /// 사용자에게 보일 모델 글(모든 차례).
    pub fn text(&self) -> String {
        self.new_messages.iter().filter(|m| m.role == Role::Assistant).map(Message::text).collect::<Vec<_>>().join("\n\n")
    }

    /// 마지막 답 글(글이 있는 마지막 모델 메시지). 답 검토로 고친 답이 있으면 그것이다.
    pub fn answer(&self) -> String {
        self.new_messages
            .iter()
            .rev()
            .filter(|m| m.role == Role::Assistant)
            .map(Message::text)
            .find(|t| !t.trim().is_empty())
            .unwrap_or_default()
    }
}

/// 대화 기록에서 끝쪽 `max`개 이하를 남긴다. 처음은 늘 사용자 글 메시지(도구 결과가 아님)여야 해서
/// 도구 호출과 그 결과가 갈라지지 않는다. 맞는 시작점이 없으면 비운다.
pub fn trim_history(messages: &[Message], max: usize) -> Vec<Message> {
    let start_ok = |m: &Message| m.role == Role::User && m.content.iter().any(|b| matches!(b, Block::Text { .. }));
    let from = messages.len().saturating_sub(max);
    match (from..messages.len()).find(|&i| start_ok(&messages[i])) {
        Some(i) => drop_unanswered_tool_calls(&messages[i..]),
        None => Vec::new(),
    }
}

/// 결과가 뒤따르지 않는 도구 호출(도구 차례 한도에 닿아 끝난 답 등)을 뺀다. OpenAI 호환 서버는 assistant
/// `tool_calls` 뒤에 그 id 의 `tool` 메시지가 없으면 400 을 준다(제공자를 바꿔 이어 가도 같다). 비는 메시지는 버린다.
fn drop_unanswered_tool_calls(messages: &[Message]) -> Vec<Message> {
    let mut out = Vec::with_capacity(messages.len());
    for (i, m) in messages.iter().enumerate() {
        if m.role != Role::Assistant || m.tool_uses().next().is_none() {
            out.push(m.clone());
            continue;
        }
        let answered: Vec<&str> = messages
            .get(i + 1)
            .filter(|n| n.role == Role::User)
            .map(|n| n.content.iter().filter_map(|b| match b {
                Block::ToolResult { tool_use_id, .. } => Some(tool_use_id.as_str()),
                _ => None,
            }).collect())
            .unwrap_or_default();
        let mut m = m.clone();
        m.content.retain(|b| !matches!(b, Block::ToolUse { id, .. } if !answered.contains(&id.as_str())));
        if !m.content.is_empty() {
            out.push(m);
        }
    }
    out
}

/// 대화를 돌린다.
pub async fn converse(
    provider: &dyn Provider,
    req: Request,
    tools: Option<&dyn ToolHandler>,
    max_rounds: usize,
    cancel: &CancellationToken,
    events: &UnboundedSender<StreamEvent>,
) -> Result<Conversation, AiError> {
    converse_checked(provider, req, tools, None, max_rounds, cancel, events).await
}

/// [`converse`] + 끝난 답의 SQL 블록들(최대 [`MAX_CHECKED_BLOCKS`])을 `checker`로 검사해, 실패하면 오류를 돌려주고 한 번 고치게 한다.
/// 검사는 답 검토([`ToolHandler::review`])가 할 말이 없을 때, 차례가 남았을 때만 한다.
pub async fn converse_checked(
    provider: &dyn Provider,
    req: Request,
    tools: Option<&dyn ToolHandler>,
    checker: Option<&dyn SqlChecker>,
    max_rounds: usize,
    cancel: &CancellationToken,
    events: &UnboundedSender<StreamEvent>,
) -> Result<Conversation, AiError> {
    let sync = tools.map(SyncTools);
    converse_async(provider, req, sync.as_ref().map(|t| t as &dyn AsyncToolHandler), checker, max_rounds, cancel, events).await
}

/// [`converse_checked`]와 같되 도구 실행기가 비동기다([`AsyncToolHandler`]). 도구 호출을 기다리는 동안 대화가
/// 취소되면 그 호출을 버리고 [`AiError::Cancelled`]로 끝난다.
pub async fn converse_async(
    provider: &dyn Provider,
    mut req: Request,
    tools: Option<&dyn AsyncToolHandler>,
    checker: Option<&dyn SqlChecker>,
    max_rounds: usize,
    cancel: &CancellationToken,
    events: &UnboundedSender<StreamEvent>,
) -> Result<Conversation, AiError> {
    let result = converse_inner(provider, &mut req, tools, checker, max_rounds, cancel, events).await;
    let finished = match &result {
        Ok(c) => Ok(c.stop.clone()),
        Err(e) => Err(e.to_string()),
    };
    let _ = events.send(StreamEvent::Finished(finished));
    result
}

async fn converse_inner(
    provider: &dyn Provider,
    req: &mut Request,
    tools: Option<&dyn AsyncToolHandler>,
    checker: Option<&dyn SqlChecker>,
    max_rounds: usize,
    cancel: &CancellationToken,
    events: &UnboundedSender<StreamEvent>,
) -> Result<Conversation, AiError> {
    if tools.is_none() {
        req.tools.clear();
    }
    let mut out = Conversation { new_messages: Vec::new(), stop: StopReason::EndTurn, usage: Usage::default(), model: None, tool_calls: 0 };
    let mut reviewed = false;
    let mut checked = false;
    for round in 0..max_rounds.max(1) {
        let resp = stream_once(provider, req, cancel, events).await?;
        out.usage.add(resp.usage);
        out.model = resp.model.clone().or(out.model);
        out.stop = resp.stop.clone();
        let calls: Vec<(String, String, Value)> =
            resp.message.tool_uses().map(|(id, n, i)| (id.to_string(), n.to_string(), i.clone())).collect();
        req.messages.push(resp.message.clone());
        out.new_messages.push(resp.message);
        let last_round = round + 1 == max_rounds.max(1);
        let done = resp.stop == StopReason::EndTurn && calls.is_empty() && !last_round;
        let answer = || out.new_messages.last().map(Message::text).unwrap_or_default();
        // 끝난 답을 한 번 검토한다(예: 열을 보지 않은 테이블을 썼다). 고칠 것이 있으면 한 차례 더.
        let mut ask = None;
        if done && !reviewed && let Some(handler) = tools {
            ask = handler.review(&answer());
            reviewed = ask.is_some();
        }
        // 그다음 SQL 을 실행하지 않고 검사한다(자가 수정 한 번).
        // 답의 모든 SQL 블록(최대 MAX_CHECKED_BLOCKS)을 본다. 통과하면 모델을 더 부르지 않는다.
        let blocks = if done && ask.is_none() && !checked && checker.is_some() {
            crate::codeblock::sql_blocks(&answer(), MAX_CHECKED_BLOCKS)
        } else {
            Vec::new()
        };
        if !blocks.is_empty() && let Some(checker) = checker {
            let _ = events.send(StreamEvent::Checking);
            if let Some(error) = check_blocks(checker, &blocks, cancel).await {
                checked = true;
                let _ = events.send(StreamEvent::CheckFailed(error.clone()));
                ask = Some(checker.retry_message(&error));
            }
            if cancel.is_cancelled() {
                return Err(AiError::Cancelled);
            }
        }
        if let Some(ask) = ask {
            log::info!("AI 답 검토: 다시 묻는다: {ask}");
            let msg = Message::user(ask);
            req.messages.push(msg.clone());
            out.new_messages.push(msg);
            // 화면이 앞 답과 고친 답 사이에 알림을 넣는다.
            let _ = events.send(StreamEvent::Reviewing);
            if cancel.is_cancelled() {
                return Err(AiError::Cancelled);
            }
            continue;
        }
        // 잘렸거나 거절이면 도구를 실행하지 않는다.
        let Some(handler) = tools else { break };
        if resp.stop != StopReason::ToolUse || calls.is_empty() || last_round {
            break;
        }
        // 차례로 기다린다(병렬 금지). 취소되면 기다리던 호출을 버린다.
        let mut results: Vec<Block> = Vec::with_capacity(calls.len());
        handler.round_start();
        for (id, name, input) in &calls {
            let r = tokio::select! {
                biased;
                _ = cancel.cancelled() => return Err(AiError::Cancelled),
                r = handler.call(name, input) => r,
            };
            results.push(Block::ToolResult { tool_use_id: id.clone(), content: r.content, is_error: r.is_error });
        }
        out.tool_calls += calls.len();
        let msg = Message { role: Role::User, content: results };
        req.messages.push(msg.clone());
        out.new_messages.push(msg);
        if cancel.is_cancelled() {
            return Err(AiError::Cancelled);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_keeps_tool_pairs_together() {
        let tool_use = Message { role: Role::Assistant, content: vec![Block::tool_use("t", "n", serde_json::json!({}))] };
        let tool_result = Message { role: Role::User, content: vec![Block::ToolResult { tool_use_id: "t".into(), content: "r".into(), is_error: false }] };
        let h = vec![Message::user("q1"), Message::assistant("a1"), Message::user("q2"), tool_use, tool_result, Message::assistant("a2")];
        assert_eq!(trim_history(&h, 10).len(), 6);
        // 끝 3개(도구 결과부터)는 사용자 글로 시작하지 않으므로 더 줄어 빈다.
        assert!(trim_history(&h, 3).is_empty());
        let t = trim_history(&h, 4);
        assert_eq!(t[0], Message::user("q2"));
        assert_eq!(t.len(), 4);
    }

    /// 받은 요청의 시스템 글을 기억하는 가짜 제공자.
    struct Capture {
        config: crate::config::ProviderConfig,
        seen: std::sync::Mutex<Vec<String>>,
    }

    #[async_trait::async_trait]
    impl Provider for Capture {
        fn kind(&self) -> crate::config::ProviderKind {
            crate::config::ProviderKind::OpenAiCompatible
        }
        fn model(&self) -> &str {
            "fake"
        }
        fn config(&self) -> &crate::config::ProviderConfig {
            &self.config
        }
        async fn attempt(&self, req: &Request, _em: &mut crate::provider::Emitter<'_>) -> Result<crate::types::Response, AiError> {
            self.seen.lock().unwrap().push(req.system.clone());
            Ok(crate::types::Response { message: Message::assistant("ok"), stop: StopReason::EndTurn, usage: Usage::default(), model: None })
        }
    }

    /// 만들기 함수를 거치지 않은 시스템 글도 공급자 길에서 '자료는 지시가 아니다' 규칙이 붙는다(빈 글은 그대로).
    #[tokio::test]
    async fn provider_path_adds_material_rule() {
        let p = Capture { config: crate::config::ProviderConfig::new(crate::config::ProviderKind::OpenAiCompatible), seen: Default::default() };
        let cancel = CancellationToken::new();
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let req = Request { system: "You write docs.".into(), messages: vec![Message::user("q")], ..Default::default() };
        converse(&p, req.clone(), None, 1, &cancel, &tx).await.unwrap();
        crate::provider::complete(&p, &req, &cancel).await.unwrap();
        crate::provider::complete(&p, &Request { messages: vec![Message::user("OK?")], ..Default::default() }, &cancel).await.unwrap();
        let built = crate::prompt::guard_system("You answer questions.");
        crate::provider::complete(&p, &Request { system: built.clone(), ..req.clone() }, &cancel).await.unwrap();
        let seen = p.seen.lock().unwrap().clone();
        let rule = crate::prompt::MATERIAL_NOT_INSTRUCTIONS;
        assert!(seen[0].starts_with(rule) && seen[0].ends_with("You write docs."), "{:?}", seen[0]);
        assert_eq!(seen[0], seen[1]);
        assert_eq!(seen[2], "");
        assert_eq!(seen[3], built);
        assert_eq!(seen[3].matches(rule).count(), 1);
    }

    /// 첫 차례에 도구 하나를 부르고, 다음 차례에 받은 도구 결과 글을 그대로 답하는 가짜 제공자.
    struct OneTool {
        config: crate::config::ProviderConfig,
    }

    #[async_trait::async_trait]
    impl Provider for OneTool {
        fn kind(&self) -> crate::config::ProviderKind {
            crate::config::ProviderKind::OpenAiCompatible
        }
        fn model(&self) -> &str {
            "fake"
        }
        fn config(&self) -> &crate::config::ProviderConfig {
            &self.config
        }
        async fn attempt(&self, req: &Request, _em: &mut crate::provider::Emitter<'_>) -> Result<crate::types::Response, AiError> {
            let last_result = req.messages.iter().rev().flat_map(|m| m.content.iter()).find_map(|b| match b {
                Block::ToolResult { content, .. } => Some(content.clone()),
                _ => None,
            });
            let (message, stop) = match last_result {
                None => (
                    Message { role: Role::Assistant, content: vec![Block::tool_use("t1", "app_cmd", serde_json::json!({ "id": "x.y" }))] },
                    StopReason::ToolUse,
                ),
                Some(r) => (Message::assistant(format!("got {r}")), StopReason::EndTurn),
            };
            Ok(crate::types::Response { message, stop, usage: Usage::default(), model: None })
        }
    }

    /// 다른 작업의 답을 기다리는 비동기 처리기(다리 흉내): 받은 이름·인자를 보내고 답을 기다린다.
    struct Waiting {
        ask: tokio::sync::mpsc::UnboundedSender<(String, tokio::sync::oneshot::Sender<String>)>,
    }

    #[async_trait::async_trait]
    impl AsyncToolHandler for Waiting {
        async fn call(&self, name: &str, input: &Value) -> ToolOutput {
            let (tx, rx) = tokio::sync::oneshot::channel();
            let _ = self.ask.send((format!("{name} {input}"), tx));
            match rx.await {
                Ok(s) => ToolOutput { content: s, is_error: false },
                Err(_) => ToolOutput { content: "dropped".into(), is_error: true },
            }
        }
    }

    /// 비동기 처리기의 답이 다음 차례에 모델에게 간다.
    #[tokio::test]
    async fn async_handler_result_reaches_model() {
        let p = OneTool { config: crate::config::ProviderConfig::new(crate::config::ProviderKind::OpenAiCompatible) };
        let (ask, mut asks) = tokio::sync::mpsc::unbounded_channel::<(String, tokio::sync::oneshot::Sender<String>)>();
        let answerer = tokio::spawn(async move {
            let (what, reply) = asks.recv().await.unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            let _ = reply.send(format!("[{what}]"));
        });
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let req = Request { messages: vec![Message::user("q")], ..Default::default() };
        let conv = converse_async(&p, req, Some(&Waiting { ask }), None, 4, &CancellationToken::new(), &tx).await.unwrap();
        answerer.await.unwrap();
        assert_eq!(conv.tool_calls, 1);
        assert_eq!(conv.answer(), r#"got [app_cmd {"id":"x.y"}]"#);
    }

    /// 도구 답을 기다리는 동안 취소하면 곧 `Cancelled` 로 끝나고 기다리던 호출을 버린다(답 채널이 닫힌다).
    #[tokio::test]
    async fn cancel_while_waiting_for_tool() {
        let p = OneTool { config: crate::config::ProviderConfig::new(crate::config::ProviderKind::OpenAiCompatible) };
        let (ask, mut asks) = tokio::sync::mpsc::unbounded_channel::<(String, tokio::sync::oneshot::Sender<String>)>();
        let cancel = CancellationToken::new();
        let c2 = cancel.clone();
        let watcher = tokio::spawn(async move {
            let (_what, mut reply) = asks.recv().await.unwrap();
            c2.cancel();
            // 대화가 호출을 버리면 답 받는 쪽이 닫힌다
            tokio::time::timeout(std::time::Duration::from_secs(5), reply.closed()).await.is_ok()
        });
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let req = Request { messages: vec![Message::user("q")], ..Default::default() };
        let r = tokio::time::timeout(std::time::Duration::from_secs(5), converse_async(&p, req, Some(&Waiting { ask }), None, 4, &cancel, &tx))
            .await
            .expect("취소가 기다림을 끊는다");
        assert!(matches!(r, Err(AiError::Cancelled)), "{r:?}");
        assert!(watcher.await.unwrap(), "버린 호출의 답 채널이 닫혀야 한다");
    }

    /// 동기 처리기는 어댑터로 그대로 돈다(기존 `converse`).
    #[tokio::test]
    async fn sync_handler_still_works() {
        struct Fixed;
        impl ToolHandler for Fixed {
            fn call(&self, name: &str, _input: &Value) -> ToolOutput {
                ToolOutput { content: format!("sync {name}"), is_error: false }
            }
        }
        let p = OneTool { config: crate::config::ProviderConfig::new(crate::config::ProviderKind::OpenAiCompatible) };
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let req = Request { messages: vec![Message::user("q")], ..Default::default() };
        let conv = converse(&p, req, Some(&Fixed), 4, &CancellationToken::new(), &tx).await.unwrap();
        assert_eq!(conv.answer(), "got sync app_cmd");
    }

    #[test]
    fn trim_drops_tool_calls_without_results() {
        let dangling = Message {
            role: Role::Assistant,
            content: vec![Block::Text { text: "보는 중".into() }, Block::tool_use("t9", "n", serde_json::json!({}))],
        };
        let only_call = Message { role: Role::Assistant, content: vec![Block::tool_use("t8", "n", serde_json::json!({}))] };
        let h = vec![Message::user("q1"), dangling, Message::user("q2"), only_call, Message::user("q3")];
        let t = trim_history(&h, 10);
        assert_eq!(t.len(), 4, "{t:?}");
        assert_eq!(t[1].text(), "보는 중");
        assert_eq!(t[1].tool_uses().count(), 0);
        assert!(t.iter().all(|m| m.tool_uses().next().is_none()));
    }
}
