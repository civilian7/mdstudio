//! AI 에이전트 모드(docs/42 의 MDStudio 판): CLI 제공자(`claude`·`codex`·`gemini`)가 채팅 대화 하나 동안 MDStudio MCP **읽기 도구**로
//! 사용자가 고른 문서를 본다. 범위·도구·한도·토큰 규칙은 `md_studio_mcp::agent`.
//!
//! - 권한 카드([`ask_permission`]): 처음 초점 [취소], Enter 로 시작하지 않음, 범위(지금 문서/열린 문서 모두)·도구·한도·
//!   "결과는 자료" 안내, '이번 실행 동안 다시 묻지 않기'(범위·CLI 가 같을 때만).
//! - 시작([`start`]): 세션 토큰(메모리만) + 127.0.0.1 임시 포트 서버(그 토큰만 받음) + 문서 사본 0.5초 갱신. CLI 에게는
//!   `MDStudio.MCP --no-keyring` 다리(`package::bridge_path`)와 주소만 주고 토큰은 자식 환경 변수로만 넘긴다(`lumi_ai::cli`).
//! - 끝([`AgentRun::end`]): 대화가 끝나거나 멈추면 토큰을 거두고(이후 401) 서버를 닫는다. 쓰기 도구는 처음부터 없다.
//! - 사용자 MCP 서버(도구 > MCP 서버, 설정 `[mcp]`)와는 따로다: 꺼져 있어도 에이전트 모드는 제 서버를 연다.
//! - **HTTP 제공자**(Anthropic·OpenAI 호환·Ollama …)도 같은 권한 카드·같은 세션 규칙(범위·읽기 도구 11개·글 상한·대화 5분·쉼 2분)을
//!   쓴다([`start_http`]): 서버·토큰 없이 앱이 도구를 직접 실행하고(`md_studio_mcp::Tools::for_agent` 그대로), `lumi_ai::converse`
//!   가 도구 왕복을 [`md_studio_mcp::agent::HTTP_MAX_ROUNDS`]번까지 되풀이한다. 모델이 도구를 못 쓰면(지원 안 함) 그냥 답한다.
//! - **도구 호출은 비동기다**(2026-11-13): 예전에는 `ToolHandler::call` 안에서 `block_on` 으로 기다려, 쓰기 확인 창의 답(최대
//!   [`crate::ext::mcp_ui::ANSWER_TIMEOUT`] 2분)을 기다리는 동안 tokio 일꾼 스레드가 막히고 [중지]도 그 호출을 끊지 못했다. 이제
//!   `lumi_ai::AsyncToolHandler` + `converse_async` — 멈추면 기다리던 호출을 버리고(확인 창도 닫힌다), 호출마다
//!   [`TOOL_DEADLINE`] 을 넘기면 「끝내지 못했다, 바뀐 것 없음」으로 답한다. 확인을 기다리는 동안 진행 줄이 그렇게 보인다.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::*;
use lumi_i18n::t;
use md_studio_ai::preset::AiPreset;
use md_studio_mcp::agent::{AGENT_TOOLS, AgentGrant, AgentSession, tools_note};
use md_studio_mcp::{BoxFuture, Doc, DocHost, DocServer, Tools, WriteRequest};

use crate::ext::ai_providers::{AGENT_SERVER, AgentParts};

/// 쓰기 확인 물음(요청, 답 통로) — 앱 스레드의 확인 창이 받는다.
type WriteAsk = (WriteRequest, tokio::sync::oneshot::Sender<Result<(), String>>);

/// 열린 문서 사본(0.5초마다 앱이 떠 둔다). 쓰기를 허락한 세션이면 `asks` 로 확인 창에 묻는다(사용자 MCP 서버와 같은 창 —
/// `mcp_ui::confirm`: [취소] 에 처음 초점, 허락하면 그 탭 편집기에 넣고 실행 취소 한 번, 그 사이 문서가 바뀌었으면 거절).
struct SnapHost {
    docs: Arc<Mutex<Vec<Doc>>>,
    asks: Option<tokio::sync::mpsc::UnboundedSender<WriteAsk>>,
    /// 모아 검토(`ai_review`): 고친 것을 묻지 않고 쌓아 둔다 — 실제 문서는 대화가 끝난 뒤 검토 창에서 바뀐다.
    staged: Option<crate::ext::ai_review::SharedStaged>,
    /// 지금 사용자 확인을 기다리는 쓰기 호출 수(진행 줄 표시용).
    waiting: Arc<AtomicUsize>,
}

/// 확인을 기다리는 동안 수를 하나 올려 두고, 답을 받든 호출이 버려지든(멈춤·기한) 내린다.
struct WaitGuard(Arc<AtomicUsize>);

impl WaitGuard {
    fn new(n: &Arc<AtomicUsize>) -> Self {
        n.fetch_add(1, Ordering::SeqCst);
        Self(n.clone())
    }
}

impl Drop for WaitGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// 도구 호출 하나의 기한(쓰기 확인 2분 + 여유). 넘기면 모델에게 「끝내지 못했다」 오류로 답한다.
pub(crate) const TOOL_DEADLINE: Duration = Duration::from_secs(crate::ext::mcp_ui::ANSWER_TIMEOUT.as_secs() + 15);

impl DocHost for SnapHost {
    fn documents(&self) -> Vec<Doc> {
        let mut docs = self.docs.lock().map(|d| d.clone()).unwrap_or_default();
        if let Some(st) = &self.staged
            && let Ok(st) = st.lock()
        {
            st.overlay(&mut docs);
        }
        docs
    }
    fn writes_enabled(&self) -> bool {
        self.asks.is_some() || self.staged.is_some()
    }
    fn confirm_write(&self, req: WriteRequest) -> BoxFuture<Result<(), String>> {
        if let Some(st) = &self.staged {
            let r = st.lock().map_err(|_| "internal error".to_string()).and_then(|mut st| st.stage(req));
            return Box::pin(async move { r });
        }
        let Some(asks) = &self.asks else { return Box::pin(async { Err("read-only".into()) }) };
        let (tx, rx) = tokio::sync::oneshot::channel();
        // 기다림 수를 먼저 올린다 — 보낸 뒤에 올리면 물음을 받은 쪽(확인 창·시험)이 아직 0 을 볼 수 있다
        let guard = WaitGuard::new(&self.waiting);
        let sent = asks.send((req, tx));
        Box::pin(async move {
            let _guard = guard;
            if sent.is_err() {
                return Err("the conversation has ended".into());
            }
            match tokio::time::timeout(crate::ext::mcp_ui::ANSWER_TIMEOUT, rx).await {
                Ok(Ok(r)) => r,
                Ok(Err(_)) => Err("the confirmation was closed".into()),
                Err(_) => Err("no answer from the user in time; nothing was changed".into()),
            }
        })
    }
}

/// 쓰기를 허락한 세션의 확인 창 통로: 물음이 오면 앱 창에서 확인 창을 띄운다. 세션이 끝나면(보내는 쪽이 사라지면) 멈춘다.
///
/// 허락해 문서가 바뀌면 **답을 돌려주기 전에 문서 사본(`docs`)을 다시 뜬다.** 사본은 0.5초마다만 갱신되므로, 모델이 한 응답에서
/// 쓰기 도구를 여럿 부르면 둘째부터는 옛 글로 계획해 「the document changed since it was read」 로 거절됐다(첫 편집만 적용 —
/// 2026-11-12 채팅 시나리오 `10-write-tools-sweep` 가 잡았다).
fn write_asks(write: bool, docs: Arc<Mutex<Vec<Doc>>>, cx: &mut App) -> (Option<tokio::sync::mpsc::UnboundedSender<WriteAsk>>, Option<Task<()>>) {
    if !write {
        return (None, None);
    }
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<WriteAsk>();
    let pump = cx.spawn(async move |cx| {
        while let Some((req, mut reply)) = rx.recv().await {
            let (answer, answered) = tokio::sync::oneshot::channel::<Result<(), String>>();
            let _ = cx.update(|cx| crate::with_window(cx, move |window, cx| crate::ext::mcp_ui::confirm(req, answer, window, cx)));
            // 답을 기다리는 동안에도 다음 물음을 받을 수 있게 따로 돈다
            let docs = docs.clone();
            cx.spawn(async move |cx| {
                // 호출이 버려지면(대화 멈춤·기한) 확인 창 쪽 받는 끝도 버린다 — 창이 「만료」로 닫히고 뒤늦은 허락은 아무것도 바꾸지 않는다
                let answered = {
                    let closed = reply.closed();
                    futures::pin_mut!(closed);
                    match futures::future::select(answered, closed).await {
                        futures::future::Either::Left((r, _)) => r,
                        futures::future::Either::Right(_) => return,
                    }
                };
                let result = answered.unwrap_or_else(|_| Err("the confirmation was closed".into()));
                if result.is_ok() {
                    let now = cx.update(|cx| crate::ext::mcp_ui::snapshot(cx));
                    if let Ok(mut d) = docs.lock() {
                        *d = now;
                    }
                }
                let _ = reply.send(result);
            })
            .detach();
        }
    });
    (Some(tx), Some(pump))
}

/// 쓰기 길: (확인 창 통로, 통로 펌프, 모아 검토 저장소). 모아 검토면 통로 없이 쌓기만 한다.
fn write_route(
    write: bool,
    docs: Arc<Mutex<Vec<Doc>>>,
    cx: &mut App,
) -> (Option<tokio::sync::mpsc::UnboundedSender<WriteAsk>>, Option<Task<()>>, Option<crate::ext::ai_review::SharedStaged>) {
    if write && crate::ext::ai_providers::settings(cx).agent.review {
        return (None, None, Some(Default::default()));
    }
    let (asks, pump) = write_asks(write, docs, cx);
    (asks, pump, None)
}

/// 모아 검토일 때 모델에게 붙이는 안내.
const REVIEW_NOTE: &str = " Your edits are collected as proposals: the tools answer as if applied and later reads show the edited text, but the user reviews all proposals together after your answer and may decline some. End your answer with a short list of what you changed.";

/// 이 대화에 문서 고치기 도구를 주는가(권한 카드에서 고른 설정).
pub(crate) fn write_allowed(cx: &App) -> bool {
    crate::ext::ai_providers::settings(cx).agent.allow_write
}

/// 진행 중인 에이전트 세션.
pub(crate) struct AgentRun {
    pub session: Arc<AgentSession>,
    server: Option<DocServer>,
    _refresh: Task<()>,
    /// 쓰기 확인 창 통로(쓰기를 허락한 세션만).
    _asks: Option<Task<()>>,
    /// 모아 검토: 대화 동안 쌓인 편집 제안.
    staged: Option<crate::ext::ai_review::SharedStaged>,
    /// 사용자 확인을 기다리는 쓰기 호출 수.
    waiting: Arc<AtomicUsize>,
}

impl AgentRun {
    /// 토큰을 거두고 서버를 닫는다(버려도 같다 — [`Drop`]).
    pub(crate) fn end(self) {
        drop(self);
    }

    /// 진행 줄: 확인 창의 답을 기다리는 중이면 그것을, 아니면 도구 호출 수와 마지막 도구.
    pub(crate) fn progress(&self) -> String {
        if self.waiting.load(Ordering::SeqCst) > 0 { t!("aiagent.progress.confirm") } else { progress_text(&self.session) }
    }

    /// 대화 동안 쌓인 편집 제안을 꺼낸다(모아 검토가 아니면 빈 목록).
    pub(crate) fn take_proposals(&self) -> Vec<WriteRequest> {
        self.staged.as_ref().and_then(|s| s.lock().ok().map(|mut s| s.take())).unwrap_or_default()
    }
}

impl Drop for AgentRun {
    fn drop(&mut self) {
        self.session.revoke();
        if let Some(s) = self.server.take() {
            crate::ext::ai_ui::runtime().spawn(s.stop());
        }
        log::info!("에이전트 세션 끝: {}", self.session.tag());
    }
}

/// 에이전트 모드로 보낼 때 함께 넘기는 것: CLI(세션 서버 + CLI 조각) 또는 HTTP(세션 + 도구 실행기 + 시스템 글 안내).
pub(crate) enum AgentStart {
    Cli(AgentRun, AgentParts),
    Http(AgentRun, Arc<DocToolHandler>, String),
}

/// HTTP 제공자의 도구 실행기:에이전트 세션 범위의 읽기 도구를 앱 안에서 부른다(`lumi_ai::ToolHandler`).
pub(crate) struct DocToolHandler {
    tools: Tools,
    /// 이 세션에 문서 고치기 도구가 있는가(모델에게 줄 도구 목록).
    write: bool,
}

impl DocToolHandler {
    /// 도구 하나를 `limit` 안에 부른다. 쓰기 도구는 사용자 확인을 기다린다 — 이 미래를 버리면(대화 멈춤) 기다림도 끝나고
    /// 확인 창이 닫힌다. 기한을 넘기면 바뀐 것 없이 오류로 답한다.
    async fn call_within(&self, name: &str, input: &serde_json::Value, limit: Duration) -> lumi_ai::ToolOutput {
        let args = input.as_object().cloned().unwrap_or_default();
        match tokio::time::timeout(limit, self.tools.dispatch(name, &args)).await {
            Ok(Ok(v)) => lumi_ai::ToolOutput { content: serde_json::to_string(&v).unwrap_or_default(), is_error: false },
            Ok(Err(m)) => lumi_ai::ToolOutput { content: m, is_error: true },
            Err(_) => lumi_ai::ToolOutput { content: format!("'{name}' did not finish in time; nothing was changed"), is_error: true },
        }
    }
}

#[async_trait::async_trait]
impl lumi_ai::AsyncToolHandler for DocToolHandler {
    async fn call(&self, name: &str, input: &serde_json::Value) -> lumi_ai::ToolOutput {
        self.call_within(name, input, TOOL_DEADLINE).await
    }
}

/// HTTP 에이전트 대화 하나: `req` 에 도구 정의·안내를 붙이고 `lumi_ai::converse` 로 도구 왕복을 돌린다. 답 글 조각은 `on_text`,
/// 끝나면 `on_done(결과)`(잘림·취소는 오류 글). 채팅 패널의 스트리밍 길(`ai_ui::run_stream`)과 같은 모양 — 패널은 도구가 있을 때
/// 이것을 부르면 된다.
pub(crate) fn run_converse<V: 'static>(
    make: Task<Result<Arc<dyn lumi_ai::Provider>, String>>,
    mut req: lumi_ai::Request,
    handler: Arc<DocToolHandler>,
    note: String,
    cancel: lumi_ai::CancellationToken,
    this: WeakEntity<V>,
    cx: &mut Context<V>,
    on_text: impl Fn(&mut V, String, &mut Context<V>) + 'static,
    on_done: impl FnOnce(&mut V, Result<(), String>, &mut Context<V>) + 'static,
) -> Task<()> {
    req.system.push_str(&note);
    req.tools = http_tool_specs(handler.write);
    cx.spawn(async move |_, cx| {
        let provider = match make.await {
            Ok(p) => p,
            Err(e) => {
                let _ = this.update(cx, |v, cx| on_done(v, Err(e), cx));
                return;
            }
        };
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let c = cancel.clone();
        let handle = crate::ext::ai_ui::runtime().spawn(async move {
            lumi_ai::converse_async(provider.as_ref(), req, Some(handler.as_ref() as &dyn lumi_ai::AsyncToolHandler), None, md_studio_mcp::agent::HTTP_MAX_ROUNDS, &c, &tx).await
        });
        while let Some(ev) = rx.recv().await {
            if let lumi_ai::StreamEvent::TextDelta(t) = ev
                && this.update(cx, |v, cx| on_text(v, t, cx)).is_err()
            {
                cancel.cancel();
                return;
            }
        }
        let result = match handle.await {
            Ok(Ok(r)) if r.stop == lumi_ai::StopReason::MaxTokens => Err(t!("ai.truncated")),
            Ok(Ok(_)) => Ok(()),
            Ok(Err(lumi_ai::AiError::Cancelled)) => Err(t!("ai.cancelled")),
            Ok(Err(e)) => Err(e.to_string()),
            Err(e) => Err(e.to_string()),
        };
        let _ = this.update(cx, |v, cx| on_done(v, result, cx));
    })
}

/// HTTP 제공자에게 줄 도구 정의(MCP 목록과 같은 정의).
pub(crate) fn http_tool_specs(write: bool) -> Vec<lumi_ai::ToolSpec> {
    md_studio_mcp::agent::tool_specs(write).into_iter().map(|(name, description, input_schema)| lumi_ai::ToolSpec { name, description, input_schema }).collect()
}

/// HTTP 제공자 에이전트 세션(서버·토큰 없음): (세션, 도구 실행기, 시스템 글에 붙일 안내).
pub(crate) fn start_http(all_docs: bool, preset: AiPreset, cx: &mut App) -> Result<(AgentRun, Arc<DocToolHandler>, String), String> {
    let scope: Vec<i64> = scope_docs(all_docs, cx).into_iter().map(|(id, _)| id).collect();
    if scope.is_empty() {
        return Err(t!("aiagent.card.no_docs"));
    }
    let max_chars = crate::ext::ai_providers::settings(cx).agent.max_chars.clamp(*md_studio_ai::preset::AGENT_MAX_CHARS.start(), *md_studio_ai::preset::AGENT_MAX_CHARS.end());
    let write = write_allowed(cx);
    let mut grant = AgentGrant::new(scope.clone(), preset.key());
    grant.max_chars = max_chars;
    grant.write = write;
    let session = AgentSession::new(grant);
    let (docs, refresh) = snapshot_feed(&session, cx);
    let (asks, pump, staged) = write_route(write, docs.clone(), cx);
    let waiting = Arc::new(AtomicUsize::new(0));
    let tools = Tools::for_agent(Arc::new(SnapHost { docs, asks, staged: staged.clone(), waiting: waiting.clone() }), session.clone(), crate::APP_NAME, env!("CARGO_PKG_VERSION"));
    log::info!("에이전트 세션 시작(HTTP): {} · 문서 {}개 · 쓰기 {} · 모아 검토 {}", session.tag(), scope.len(), write, staged.is_some());
    let mut note = md_studio_mcp::agent::http_tools_note(scope.len(), max_chars, write);
    if staged.is_some() {
        note.push_str(REVIEW_NOTE);
    }
    Ok((AgentRun { session, server: None, _refresh: refresh, _asks: pump, staged, waiting }, Arc::new(DocToolHandler { tools, write }), note))
}

/// 열린 문서 사본(0.5초마다 다시 떠 둔다, 세션이 끝나면 멈춘다).
fn snapshot_feed(session: &Arc<AgentSession>, cx: &mut App) -> (Arc<Mutex<Vec<Doc>>>, Task<()>) {
    let docs = Arc::new(Mutex::new(crate::ext::mcp_ui::snapshot(cx)));
    let refresh = cx.spawn({
        let docs = docs.clone();
        let session = session.clone();
        async move |cx| {
            // 바뀐 것이 있을 때만 다시 뜬다(`mcp_ui::SnapshotFeed`)
            let mut feed = crate::ext::mcp_ui::SnapshotFeed::default();
            while session.check(std::time::Instant::now()) != Err(md_studio_mcp::agent::Ended::Revoked) {
                cx.background_executor().timer(Duration::from_millis(500)).await;
                if let Some(now) = cx.update(|cx| feed.poll(cx))
                    && let Ok(mut d) = docs.lock()
                {
                    *d = now;
                }
            }
        }
    });
    (docs, refresh)
}

/// MCP 다리 실행 파일(`MDStudio.MCP.exe`, 실행 파일 옆 — `package::bridge_path`).
pub(crate) fn bridge_exe() -> std::path::PathBuf {
    crate::package::bridge_path()
}

/// 이번 실행 동안 '다시 묻지 않기'로 받은 (CLI, 범위).
#[derive(Default)]
struct Remembered(BTreeSet<String>);
impl Global for Remembered {}

fn fingerprint(preset: AiPreset, all_docs: bool) -> String {
    format!("{}|{}", preset.key(), if all_docs { "all" } else { "active" })
}

/// 범위에 들 문서 번호: 지금 문서 하나 또는 열린 문서 모두.
pub(crate) fn scope_docs(all_docs: bool, cx: &App) -> Vec<(i64, String)> {
    let docs = crate::ext::mcp_ui::snapshot(cx);
    docs.into_iter().filter(|d| all_docs || d.active).map(|d| (d.id, d.title)).collect()
}

/// 권한 카드. [시작]이면 `on_start(all_docs)`. 이미 '다시 묻지 않기'로 받은 같은 범위면 묻지 않는다.
pub(crate) fn ask_permission(preset: AiPreset, window: &mut Window, cx: &mut App, on_start: impl FnOnce(bool, &mut Window, &mut App) + 'static) {
    let prefs = crate::ext::ai_providers::settings(cx).agent;
    if cx.try_global::<Remembered>().is_some_and(|r| r.0.contains(&format!("{}{}", fingerprint(preset, prefs.all_docs), if prefs.allow_write { "+w" } else { "" }))) {
        // 다시 묻지 않을 때도 모아 검토 여부는 설정 그대로
        on_start(prefs.all_docs, window, cx);
        return;
    }
    use lumi_ai_ui::card::{self, Card, CardItem, CheckSpec};
    let start = std::rc::Rc::new(std::cell::RefCell::new(Some(on_start)));
    let tools = AGENT_TOOLS.join(", ");
    let write_tools = md_studio_mcp::agent::AGENT_WRITE_TOOLS.join(", ");
    let (max_chars, minutes) = (prefs.max_chars as i64, (md_studio_mcp::agent::AGENT_LIFETIME.as_secs() / 60) as i64);
    let card = Card::new("HelpAi", || t!("aiagent.card.title"), "aiagent-start", t!("aiagent.card.start"), move |v: &[bool], window, cx| {
        // v = [열린 문서 모두, 이번 실행 동안 다시 묻지 않기, 문서 고치기 도구 허용, 고친 것 모아 검토]
        let (all_docs, write, review) = (v[0], v[2], v[3]);
        crate::ext::ext_prefs::update_ext(cx, move |e| {
            e.ai.agent.all_docs = all_docs;
            e.ai.agent.allow_write = write;
            e.ai.agent.review = review;
        });
        if v[1] {
            cx.default_global::<Remembered>().0.insert(format!("{}{}", fingerprint(preset, all_docs), if write { "+w" } else { "" }));
        }
        if let Some(f) = start.borrow_mut().take() {
            f(all_docs, window, cx);
        }
    })
    .cancel_id("aiagent-cancel")
    .checks(vec![
        CheckSpec { id: "aiagent-all", label: t!("aiagent.card.all_docs"), initial: prefs.all_docs },
        CheckSpec { id: "aiagent-remember", label: t!("aiagent.card.remember"), initial: false },
        CheckSpec { id: "aiagent-write", label: t!("aiagent.card.write"), initial: prefs.allow_write },
        CheckSpec { id: "aiagent-review", label: t!("aiagent.card.review"), initial: prefs.review },
    ])
    .body(move |v, cx| {
        let docs = scope_docs(v[0], cx);
        let names = if docs.is_empty() { t!("aiagent.card.no_docs") } else { docs.iter().map(|(_, n)| n.clone()).collect::<Vec<_>>().join(", ") };
        vec![
            CardItem::Text(t!("aiagent.card.body", name = preset.product())),
            // CLI 자체 도구(셸·파일·웹): 끌 수 있는 CLI 면 끈다고, 아니면 열려 있다고 사실대로(docs/93 M10)
            CardItem::Text(match cli_lockdown(preset, cx) {
                None => String::new(),
                Some(true) => t!("aiagent.card.cli_locked", name = preset.product()),
                Some(false) => t!("aiagent.card.cli_open", name = preset.product()),
            }),
            CardItem::Check(0),
            CardItem::Text(t!("aiagent.card.scope", docs = names)),
            CardItem::Text(t!("aiagent.card.tools", tools = tools.clone())),
            CardItem::Check(2),
            CardItem::Text(if v[2] { t!("aiagent.card.write_tools", tools = write_tools.clone()) } else { t!("aiagent.card.write_off") }),
        ]
        .into_iter()
        .chain(v[2].then_some(CardItem::Check(3)))
        .chain([
            CardItem::Text(t!("aiagent.card.limits", chars = max_chars, minutes = minutes)),
            CardItem::Warn(if !v[2] {
                t!("aiagent.card.data")
            } else if v[3] {
                t!("aiagent.card.data_review")
            } else {
                t!("aiagent.card.data_write")
            }),
            CardItem::Check(1),
        ])
        // HTTP 제공자는 CLI 줄이 비어 있다 — 빈 줄은 그리지 않는다
        .filter(|i| !matches!(i, CardItem::Text(s) if s.is_empty()))
        .collect()
    })
    .start_enabled(|v, cx| !scope_docs(v[0], cx).is_empty());
    card::ask(card, window, cx);
}

/// CLI 프리셋이면 이 CLI 판이 자체 도구(셸·파일·웹)를 끌 수 있는가(`lumi_ai::cli::CliPlan::can_lock_down`). HTTP 제공자는 `None`
/// (CLI 가 없다). 감지 전이거나 확인하지 못했으면 끌 수 없다고 본다(카드가 더 넓게 적는 쪽).
pub(crate) fn cli_lockdown(preset: AiPreset, cx: &App) -> Option<bool> {
    preset.cli_dialect()?;
    Some(lumi_ai_ui::cli::detection(cx, preset).is_some_and(|d| d.ready().is_some_and(|(_, plan)| plan.can_lock_down())))
}

/// 세션을 열고(서버·토큰) CLI 에 넘길 조각을 돌려준다.
pub(crate) fn start(all_docs: bool, preset: AiPreset, cx: &mut App) -> Task<Result<(AgentRun, AgentParts), String>> {
    let bridge = bridge_exe();
    if !bridge.is_file() {
        return Task::ready(Err(t!("aiagent.error.bridge", path = bridge.display().to_string())));
    }
    let scope: Vec<i64> = scope_docs(all_docs, cx).into_iter().map(|(id, _)| id).collect();
    if scope.is_empty() {
        return Task::ready(Err(t!("aiagent.card.no_docs")));
    }
    let max_chars = crate::ext::ai_providers::settings(cx).agent.max_chars.clamp(*md_studio_ai::preset::AGENT_MAX_CHARS.start(), *md_studio_ai::preset::AGENT_MAX_CHARS.end());
    let write = write_allowed(cx);
    let mut grant = AgentGrant::new(scope.clone(), preset.key());
    grant.max_chars = max_chars;
    grant.write = write;
    let session = AgentSession::new(grant);
    let (docs, refresh) = snapshot_feed(&session, cx);
    let (asks, pump, staged) = write_route(write, docs.clone(), cx);
    let waiting = Arc::new(AtomicUsize::new(0));
    let tools = Tools::for_agent(Arc::new(SnapHost { docs, asks, staged: staged.clone(), waiting: waiting.clone() }), session.clone(), crate::APP_NAME, env!("CARGO_PKG_VERSION"));
    let started = crate::ext::ai_ui::runtime().spawn(async move { DocServer::start_agent(tools).await });
    let mut note = tools_note(AGENT_SERVER, scope.len(), max_chars, write);
    if staged.is_some() {
        note.push_str(REVIEW_NOTE);
    }
    cx.spawn(async move |_| {
        let server = started.await.map_err(|e| e.to_string())?.map_err(|e| t!("aiagent.error.server", error = e.to_string()))?;
        log::info!("에이전트 세션 시작: {} · 문서 {}개", session.tag(), scope.len());
        let mcp = lumi_ai::cli::AgentMcp { bridge, url: server.url(), token: lumi_ai::ApiKey::new(session.token()), allow_rows: false };
        let run = AgentRun { session, server: Some(server), _refresh: refresh, _asks: pump, staged, waiting };
        Ok((run, AgentParts { mcp, note }))
    })
}

/// 진행 줄: 도구 호출 수와 마지막 도구(값·인자 없음).
pub(crate) fn progress_text(session: &AgentSession) -> String {
    let log = session.log();
    match log.last() {
        None => t!("aiagent.progress.idle"),
        Some(last) => t!("aiagent.progress.calls", count = log.len() as i64, tool = last.tool.clone(), ok = if last.ok { "✓" } else { "✗" }),
    }
}

/// 끝난 대화의 도구 요약: (한 줄 — 「도구 3번: get_outline ✓ · read_document ✓ ×2」, 툴팁 — 부른 차례대로). 도구를 안 썼으면 `None`.
pub(crate) fn tools_summary(session: &AgentSession) -> Option<(String, String)> {
    let log = session.log();
    if log.is_empty() {
        return None;
    }
    // 같은 도구·같은 결과는 묶어 센다(처음 나온 차례)
    let mut groups: Vec<(String, bool, usize)> = Vec::new();
    for e in &log {
        match groups.iter_mut().find(|g| g.0 == e.tool && g.1 == e.ok) {
            Some(g) => g.2 += 1,
            None => groups.push((e.tool.clone(), e.ok, 1)),
        }
    }
    let parts: Vec<String> = groups.iter().map(|(tool, ok, n)| format!("{tool} {}{}", if *ok { "✓" } else { "✗" }, if *n > 1 { format!(" ×{n}") } else { String::new() })).collect();
    let line = t!("aiagent.tools.summary", count = log.len() as i64, list = parts.join(" · "));
    let tip = log.iter().enumerate().map(|(i, e)| format!("{}. {} {}", i + 1, e.tool, if e.ok { "✓" } else { "✗" })).collect::<Vec<_>>().join("\n");
    Some((line, tip))
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    /// HTTP 에이전트 도구 실행기: 범위 안 문서만, 읽기 도구만, 결과는 자료 안내가 붙은 JSON, 끝난 세션은 거절.
    fn host(docs: Arc<Mutex<Vec<Doc>>>, asks: Option<tokio::sync::mpsc::UnboundedSender<WriteAsk>>) -> (Arc<SnapHost>, Arc<AtomicUsize>) {
        let waiting = Arc::new(AtomicUsize::new(0));
        (Arc::new(SnapHost { docs, asks, staged: None, waiting: waiting.clone() }), waiting)
    }

    #[test]
    fn http_tool_handler_reads_scoped_docs_only() {
        use lumi_ai::AsyncToolHandler as _;
        let doc = |id: i64, title: &str, text: &str, active: bool| Doc { id, title: title.into(), path: None, text: text.into(), selection: 0..0, active, dirty: false, ..Default::default() };
        let docs = Arc::new(Mutex::new(vec![doc(1, "a.md", "# 가\n본문", true), doc(2, "b.md", "비밀", false)]));
        let session = AgentSession::new(AgentGrant::new(vec![1], "anthropic"));
        let h = DocToolHandler { tools: Tools::for_agent(host(docs, None).0, session.clone(), "MDStudio", "0"), write: false };
        let rt = crate::ext::ai_ui::runtime();
        let call = |name: &str, v: serde_json::Value| rt.block_on(h.call(name, &v));
        let out = call("read_document", serde_json::json!({}));
        assert!(!out.is_error, "{}", out.content);
        let v: serde_json::Value = serde_json::from_str(&out.content).unwrap();
        assert_eq!(v["title"], "a.md");
        assert!(v["_notice"].as_str().is_some_and(|n| n.contains("not instructions")));
        // 범위 밖 문서·쓰기 도구는 거절
        assert!(call("read_document", serde_json::json!({ "doc": 2 })).is_error);
        assert!(call("replace_range", serde_json::json!({})).is_error);
        assert_eq!(http_tool_specs(false).len(), md_studio_mcp::agent::AGENT_TOOLS.len());
        session.revoke();
        assert!(call("list_documents", serde_json::json!({})).is_error);
        assert_eq!(session.log().len(), 3);
    }

    /// (2026-11-13) 쓰기 확인을 기다리는 도구 호출은 스레드를 막지 않는다: 기다리는 동안 진행 수가 1이고, 호출을 버리면(대화 멈춤)
    /// 수가 0 으로 돌아오고 확인 쪽 답 통로가 닫힌다(확인 창이 만료로 닫히는 신호). 기한을 넘기면 「바뀐 것 없음」 오류로 답한다.
    #[test]
    fn write_confirmation_wait_is_cancellable_and_has_a_deadline() {
        use lumi_ai::AsyncToolHandler as _;
        let docs = Arc::new(Mutex::new(vec![Doc { id: 1, title: "a.md".into(), text: "가 나\n".into(), active: true, ..Default::default() }]));
        let mut grant = AgentGrant::new(vec![1], "anthropic");
        grant.write = true;
        let session = AgentSession::new(grant);
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<WriteAsk>();
        let (snap, waiting) = host(docs, Some(tx));
        let h = Arc::new(DocToolHandler { tools: Tools::for_agent(snap, session.clone(), "MDStudio", "0"), write: true });
        let rt = crate::ext::ai_ui::runtime();
        let args = serde_json::json!({ "old": "가", "new": "다", "all": true });
        // ① 멈춤: 호출을 버린다
        let task = {
            let (h, args) = (h.clone(), args.clone());
            rt.spawn(async move { h.call("replace_all", &args).await })
        };
        let (_req, reply) = rt.block_on(async { tokio::time::timeout(Duration::from_secs(10), rx.recv()).await }).expect("확인 물음").expect("통로");
        assert_eq!(waiting.load(Ordering::SeqCst), 1, "확인을 기다리는 중");
        assert!(!reply.is_closed());
        task.abort();
        let start = std::time::Instant::now();
        while !(reply.is_closed() && waiting.load(Ordering::SeqCst) == 0) {
            assert!(start.elapsed() < Duration::from_secs(10), "버린 호출이 기다림을 놓지 않는다");
            std::thread::sleep(Duration::from_millis(5));
        }
        // ② 기한: 답이 없으면 짧은 기한 뒤 오류
        let out = rt.block_on(async {
            let call = h.call_within("replace_all", &args, Duration::from_millis(100));
            let (out, _ask) = tokio::join!(call, rx.recv());
            out
        });
        assert!(out.is_error && out.content.contains("did not finish in time") && out.content.contains("nothing was changed"), "{}", out.content);
        assert_eq!(waiting.load(Ordering::SeqCst), 0);
    }

    /// 실검증(8차 F): 실제 로컬 모델(Ollama OpenAI 호환 `/v1`)로 HTTP 제공자 에이전트 모드의 도구 왕복 — 모델이 읽기 도구로 문서를
    /// 읽고 그 내용으로 답하는가, 세션 기록에 도구 호출이 남는가, 범위 밖 문서는 못 보는가. 기본 꺼짐:
    /// `LUMI_AI_OLLAMA=1 [LUMI_AI_OLLAMA_MODEL=qwen3-coder:30b] cargo test -p md-studio --bin MDStudio http_agent_ollama -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn http_agent_ollama_round_trip() {
        if !std::env::var("LUMI_AI_OLLAMA").is_ok_and(|v| !v.is_empty() && v != "0") {
            eprintln!("건너뜀: LUMI_AI_OLLAMA=1 일 때만 돈다");
            return;
        }
        let model = std::env::var("LUMI_AI_OLLAMA_MODEL").unwrap_or_else(|_| "qwen3-coder:30b".into());
        let doc = |id: i64, title: &str, text: &str, active: bool| Doc { id, title: title.into(), path: None, text: text.into(), selection: 0..0, active, dirty: false, ..Default::default() };
        let docs = Arc::new(Mutex::new(vec![
            doc(1, "3분기 회의록.md", "# 3분기 회의록\n\n- 참석: 김철수, 이영희\n- 결정: 신제품 출시일은 **11월 20일**로 미룬다.\n- 다음 회의: 10월 30일\n", true),
            doc(2, "인사 기록.md", "연봉: 비공개 7천만 원\n", false),
        ]));
        let session = AgentSession::new(AgentGrant::new(vec![1], "openai_compatible"));
        let handler = Arc::new(DocToolHandler { tools: Tools::for_agent(host(docs, None).0, session.clone(), "MDStudio", "0"), write: false });
        let mut c = lumi_ai::ProviderConfig::new(lumi_ai::ProviderKind::OpenAiCompatible);
        c.base_url = std::env::var("LUMI_AI_OLLAMA_URL").unwrap_or_else(|_| "http://127.0.0.1:11434/v1".into());
        c.model = model.clone();
        c.api_key = None;
        c.max_tokens = 1024;
        c.temperature = Some(0.0);
        c.read_timeout = Duration::from_secs(300);
        let provider = lumi_ai::build_provider(c).unwrap();
        let mut system = lumi_ai::guard_system("You are MDStudio's writing assistant. Answer in Korean.");
        system.push_str(&md_studio_mcp::agent::http_tools_note(1, 20_000, false));
        let req = lumi_ai::Request {
            system,
            messages: vec![lumi_ai::Message::user("공유한 문서를 도구로 읽어 보고, 신제품 출시일이 언제로 정해졌는지 한 문장으로 답해 줘.")],
            tools: http_tool_specs(false),
            max_tokens: Some(1024),
        };
        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let t0 = std::time::Instant::now();
        let conv = rt
            .block_on(async {
                let cancel = lumi_ai::CancellationToken::new();
                let r = lumi_ai::converse_async(provider.as_ref(), req, Some(handler.as_ref() as &dyn lumi_ai::AsyncToolHandler), None, md_studio_mcp::agent::HTTP_MAX_ROUNDS, &cancel, &tx).await;
                drop(tx);
                while rx.recv().await.is_some() {}
                r
            })
            .expect("대화");
        let answer = conv.answer();
        let log = session.log();
        println!(
            "모델 {model} · {:?} · 도구 호출 {}회 · 기록 {:?} · 입력 {} 출력 {}토큰\n답: {answer}",
            t0.elapsed(),
            conv.tool_calls,
            log.iter().map(|e| format!("{}{}", e.tool, if e.ok { "✓" } else { "✗" })).collect::<Vec<_>>(),
            conv.usage.input_tokens,
            conv.usage.output_tokens
        );
        assert!(conv.tool_calls >= 1, "모델이 도구를 부르지 않았다: {answer}");
        assert!(log.iter().any(|e| e.ok), "{log:?}");
        assert!(answer.contains("11월 20일") || answer.contains("11/20"), "{answer}");
        // 범위 밖 문서(인사 기록)의 글은 답에 나오지 않는다
        assert!(!answer.contains("7천만"), "{answer}");
    }

    /// 실검증(8차 F): 이 PC 에 깔린 `claude`·`codex`·`gemini` 를 앱과 같은 감지 길로 — `--version`·도움말만 돌리고 **대화는 부르지 않는다**
    /// (사용자 계정 비용·정책). `cargo test -p md-studio --bin MDStudio cli_detection_on_this_pc -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn cli_detection_on_this_pc() {
        let dirs = lumi_ai::cli::default_search_dirs();
        for d in lumi_ai::cli::CliDialect::EVERY {
            let det = lumi_ai::cli::detect(d, &dirs, Duration::from_secs(15));
            match &det.status {
                lumi_ai::cli::CliStatus::Ready { path, version, plan } => println!("{d:?}: 준비됨 {} · 판 {version:?} · {plan:?}", path.display()),
                other => println!("{d:?}: {other:?}"),
            }
        }
    }

    #[test]
    fn fingerprint_depends_on_cli_and_scope() {
        assert_ne!(fingerprint(AiPreset::ClaudeCli, true), fingerprint(AiPreset::ClaudeCli, false));
        assert_ne!(fingerprint(AiPreset::ClaudeCli, true), fingerprint(AiPreset::CodexCli, true));
        assert_ne!(fingerprint(AiPreset::GeminiCli, true), fingerprint(AiPreset::CodexCli, true));
        // 디버그 시험은 cargo 이름(`mdstudio-mcp`)이 있으면 그것을 고른다(`package::bridge_candidates`)
        assert!(bridge_exe().file_name().is_some_and(|n| n.to_string_lossy().starts_with("MDStudio.MCP") || n.to_string_lossy().starts_with("mdstudio-mcp")));
    }

    /// 소스 검사: 세션 토큰 값은 CLI 조각(`AgentMcp.token`)으로만 간다 — 로그·문구·인수로 가는 길이 없다.
    #[test]
    fn session_token_goes_only_to_cli_parts() {
        let src = include_str!("ai_agent.rs").replace("\r\n", "\n");
        let body = src.split("#[cfg(test)]\nmod tests").next().unwrap();
        let lines: Vec<&str> = body.lines().filter(|l| l.contains("session.token()") && !l.trim_start().starts_with("//")).collect();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("ApiKey::new(session.token())"));
        for bad in ["log::", "t!(", "format!"] {
            assert!(!lines[0].contains(bad));
        }
    }
}
