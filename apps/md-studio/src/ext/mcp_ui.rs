//! MCP 서버 켜기·끄기와 앱 연결(원본 `LumiMD.McpToolsApp`·`ClaudeDesktop`). 서버·도구는 툴킷 독립 `md_studio_mcp`.
//!
//! - 설정 `[mcp] enabled`(기본 끔)·`port`·`allow_write`. 도구 > MCP 서버(체크)로도 켜고 끈다.
//! - 토큰: OS 키 저장소 계정 `mcp-token`(없으면 만든다). 설정 파일·로그에 쓰지 않는다.
//! - 읽기 도구는 앱이 0.5초마다 떠 두는 문서 사본을 본다(서버 스레드가 UI 를 기다리지 않게).
//! - 쓰기 도구: 앱이 **문장마다** 확인 대화상자를 띄운다(처음 초점 [거절], Enter 로 허락 안 됨). 그 사이 문서가 바뀌었으면 거절.
//!   허락하면 편집기에 한 번(되돌리기 한 걸음)으로 넣는다. 2분 안에 답이 없으면 거절하고 — 그때·클라이언트가 끊겼을 때 —
//!   대화상자를 닫고(못 닫으면 [허락]을 막고) 뒤늦은 허락은 아무것도 바꾸지 않는다(MCP 검토 B1). 읽기 전용 문서는 묻지 않고 거절(B2).
//!   허락한 쓰기·앱 도구 뒤에는 문서 사본을 곧바로 다시 뜬다(B4).
//! - 도구 > Claude Desktop 연결 설정 복사: MCP 다리 `MDStudio.MCP`(stdio ↔ HTTP 다리)를 부르는 설정 조각(토큰 값 없음 — 다리가 키 저장소에서 읽는다).

use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Disableable as _, WindowExt as _, notification::Notification, v_flex};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth};
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_mcp::{BoxFuture, Doc, DocHost, DocServer, Tools, WriteRequest};
use tokio::sync::{mpsc, oneshot};

use crate::area::AreaHandle;
use crate::ext::ext_menus::TOOLS;
use crate::ext::ext_prefs::{ext, update_ext};

gpui_kit::actions!(md_mcp, [ToggleMcp, CopyClaudeDesktop]);

/// 키 저장소 계정.
pub(crate) const TOKEN_ACCOUNT: &str = "mcp-token";
pub(crate) const ANSWER_TIMEOUT: Duration = Duration::from_secs(120);

type Ask = (WriteRequest, oneshot::Sender<Result<(), String>>);
/// 앱 도구 호출(도구 이름, 인자, 답).
type AppAsk = (String, serde_json::Value, crate::ext::mcp_tools_app::Reply);
/// 앱 도구 답 기한(확장 실행·확인 대화상자 포함).
const APP_TIMEOUT: Duration = Duration::from_secs(600);

struct Host {
    docs: Arc<Mutex<Vec<Doc>>>,
    /// 쓰기 허락(설정 `allow_write`) — 서버를 다시 열지 않고 바꾼다(바뀌면 세션에 `tools/list_changed`).
    writes: Arc<AtomicBool>,
    tx: mpsc::UnboundedSender<Ask>,
    app_tx: mpsc::UnboundedSender<AppAsk>,
    /// 도구 호출 기록(요청·응답) → 메시지 창(`messages_panel.rs`).
    trace_tx: mpsc::UnboundedSender<md_studio_mcp::Trace>,
}

impl DocHost for Host {
    fn trace(&self, event: md_studio_mcp::Trace) {
        let _ = self.trace_tx.send(event);
    }
    fn documents(&self) -> Vec<Doc> {
        self.docs.lock().map(|d| d.clone()).unwrap_or_default()
    }
    fn writes_enabled(&self) -> bool {
        self.writes.load(Ordering::SeqCst)
    }
    fn confirm_write(&self, req: WriteRequest) -> BoxFuture<Result<(), String>> {
        let (tx, rx) = oneshot::channel();
        let sent = self.tx.send((req, tx));
        Box::pin(async move {
            if sent.is_err() {
                return Err("MDStudio is closing".into());
            }
            match tokio::time::timeout(ANSWER_TIMEOUT, rx).await {
                Ok(Ok(r)) => r,
                Ok(Err(_)) => Err("the confirmation was closed".into()),
                Err(_) => Err("no answer from the user in time; nothing was changed".into()),
            }
        })
    }
    fn app_tools(&self) -> Vec<&'static str> {
        crate::ext::mcp_tools_app::app_tools()
    }
    fn app_call(&self, tool: &str, args: serde_json::Value) -> BoxFuture<Result<serde_json::Value, String>> {
        let (tx, rx) = oneshot::channel();
        let sent = self.app_tx.send((tool.to_string(), args, tx));
        Box::pin(async move {
            if sent.is_err() {
                return Err("MDStudio is closing".into());
            }
            match tokio::time::timeout(APP_TIMEOUT, rx).await {
                Ok(Ok(r)) => r,
                Ok(Err(_)) => Err("the request was closed (declined or timed out)".into()),
                Err(_) => Err("no answer in time; nothing was done".into()),
            }
        })
    }
}

/// 켜져 있는 서버.
struct Running {
    server: Option<DocServer>,
    url: String,
    /// 연 포트(설정이 바뀌어 포트가 같으면 다시 열지 않는다).
    port: u16,
    writes: Arc<AtomicBool>,
    sessions: md_studio_mcp::Sessions,
    _tasks: Vec<Task<()>>,
}
impl Global for Running {}

/// 서버 스레드가 보는 문서 사본(0.5초마다 + 앱이 바꾼 직후 [`refresh_now`]).
struct LiveDocs(Arc<Mutex<Vec<Doc>>>);
impl Global for LiveDocs {}

/// 문서 사본을 지금 다시 뜬다 — 새 문서·열기·허락한 쓰기 바로 뒤에 불러, 다음 도구 호출이 0.5초 묵은 사본을 보지 않게 한다(MCP 검토 B4).
pub(crate) fn refresh_now(cx: &App) {
    if let Some(live) = cx.try_global::<LiveDocs>() {
        let now = snapshot(cx);
        if let Ok(mut d) = live.0.lock() {
            *d = now;
        }
    }
}

pub(crate) fn is_on(cx: &App) -> bool {
    cx.try_global::<Running>().is_some()
}

/// 서버가 실제로 열려 있으면 그 주소(상태 표시줄 표시용 — 켜는 중이면 `None`).
pub(crate) fn listening_url(cx: &App) -> Option<String> {
    cx.try_global::<Running>().filter(|r| r.server.is_some()).map(|r| r.url.clone())
}

/// 상태 표시줄이 지켜보는 표지: 서버가 열리거나 닫힐 때마다 올린다.
pub(crate) struct McpStatusRev(pub(crate) u64);
impl Global for McpStatusRev {}

fn bump_status(cx: &mut App) {
    let n = cx.try_global::<McpStatusRev>().map_or(0, |s| s.0) + 1;
    cx.set_global(McpStatusRev(n));
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.register(ActionSpec::new("tools.mcp_toggle", ToggleMcp).icon(gpui_kit::assets::IconName::Server).menu(TOOLS, 500).checked(is_on))?;
    reg.register(ActionSpec::new("tools.mcp_claude_desktop", CopyClaudeDesktop).menu(TOOLS, 510))
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &ToggleMcp, cx| {
        let on = !ext(cx).mcp.enabled;
        update_ext(cx, move |e| e.mcp.enabled = on);
        apply_prefs(cx);
    });
    cx.on_action(|_: &CopyClaudeDesktop, cx| copy_claude_desktop(cx));
    // 4단계 이전 판이 등록한 AI 앱 항목을 새 꼴(다리 서버 확인·키 저장소만)로 — 배경에서 조용히(docs/93).
    // 패키지(스토어) 판은 다른 앱의 설정 파일을 고치지 않는다(첫 출시라 갱신할 옛 판도 없다 — `package::desktop_integration`)
    if crate::package::desktop_integration() {
        crate::mcp_connect::upgrade_old_registrations(cx);
    }
    // 시작할 때 켜 두었으면 연다. `--mcp`(AI 다리가 띄움)면 설정은 그대로 두고 이번 실행 동안만 켠다(6차 B)
    if ext(cx).mcp.enabled {
        cx.defer(apply_prefs);
    } else if crate::start_mode::flags(cx).mcp {
        cx.defer(start_for_bridge);
    }
}

/// AI 다리가 MCP 서버를 기다린다(`--mcp`, 또는 떠 있는 첫째가 표지를 받음): 설정을 바꾸지 않고 이번 실행 동안만 켠다.
/// 이미 켜져 있으면 그대로.
pub(crate) fn start_for_bridge(cx: &mut App) {
    if is_on(cx) {
        return;
    }
    let p = ext(cx).mcp;
    start(p.port, p.allow_write, cx);
    lumi_shell::refresh_menus(cx);
}

/// 설정대로 켜거나 끈다. 켜져 있고 포트가 같으면 **서버를 그대로 두고** 쓰기 허락만 바꾼다 — 연결된 세션이 끊기지 않고
/// `notifications/tools/list_changed` 를 받아 목록을 다시 읽는다. 포트가 바뀌었으면 닫고 다시 연다.
pub(crate) fn apply_prefs(cx: &mut App) {
    let p = ext(cx).mcp;
    if p.enabled
        && let Some(r) = cx.try_global::<Running>()
        && r.port == p.port
    {
        set_writes(r.writes.clone(), r.sessions.clone(), p.allow_write);
        lumi_shell::refresh_menus(cx);
        return;
    }
    stop(cx);
    if p.enabled {
        start(p.port, p.allow_write, cx);
    }
    lumi_shell::refresh_menus(cx);
}

/// 닫고 다시 연다(토큰을 새로 만든 뒤 — 옛 토큰을 쥔 세션은 끊긴다).
pub(crate) fn restart(cx: &mut App) {
    stop(cx);
    apply_prefs(cx);
}

/// 쓰기 허락을 바꾸고, 바뀌었으면 연결된 세션에 도구 목록이 바뀌었다고 알린다.
fn set_writes(flag: Arc<AtomicBool>, sessions: md_studio_mcp::Sessions, on: bool) {
    if flag.swap(on, Ordering::SeqCst) != on {
        crate::ext::ai_ui::runtime().spawn(async move {
            let n = sessions.notify_tools_changed().await;
            log::info!("MCP 쓰기 허락 {}: 세션 {n}개에 도구 목록 바뀜을 알림", if on { "켬" } else { "끔" });
        });
    }
}

fn stop(cx: &mut App) {
    if cx.has_global::<LiveDocs>() {
        cx.remove_global::<LiveDocs>();
    }
    if cx.has_global::<Running>() {
        let mut r = cx.remove_global::<Running>();
        if let Some(s) = r.server.take() {
            crate::ext::ai_ui::runtime().spawn(s.stop());
        }
        bump_status(cx);
    }
}

/// 토큰(없으면 만들어 키 저장소에 둔다).
pub(crate) fn token() -> Result<String, String> {
    match crate::ext::secrets::get(TOKEN_ACCOUNT)? {
        Some(t) if t.len() >= 32 => Ok(t),
        _ => {
            let t = md_studio_mcp::new_token();
            crate::ext::secrets::set(TOKEN_ACCOUNT, &t)?;
            Ok(t)
        }
    }
}

/// 문서 사본(번호 = 탭 엔터티 번호, 탭 차례가 바뀌어도 같다).
/// 사본을 다시 떠야 하는지 가리는 값(싸다 — 글을 복사하지 않는다): 지금 탭 + 탭마다 (번호, 글 판, 고른 범위, 수정 여부, 보기).
type SnapshotKey = (Option<EntityId>, Vec<(EntityId, u64, std::ops::Range<usize>, bool, String)>);

fn snapshot_key(cx: &App) -> SnapshotKey {
    let Some(area) = AreaHandle::get(cx) else { return (None, Vec::new()) };
    let a = area.read(cx);
    let tabs = a
        .tabs()
        .iter()
        .map(|t| {
            let tab = t.read(cx);
            let e = tab.editor().read(cx);
            let view = format!("{:?}/{}", view_of(t.entity_id(), cx), crate::live_preview::enabled(cx) && crate::live_preview::editor_mode_for(t.entity_id(), cx));
            (t.entity_id(), e.text_revision(), e.selected_range(), tab.is_dirty(), view)
        })
        .collect();
    (a.active_tab().map(|t| t.entity_id()), tabs)
}

/// 주기적으로 사본을 새로 뜨는 쪽(MCP 서버·AI 에이전트)이 쓴다: **바뀐 것이 있을 때만** 다시 뜬다.
///
/// 예전에는 0.5초마다 열린 문서 전부의 글을 UI 스레드에서 복사했다(2026-11-11 검토: 10MB 문서 하나면 초당 40MB). 이제 글 판·
/// 선택·수정 여부가 그대로면 건너뛴다. 디스크 상태(바깥에서 바뀜)는 글과 무관하게 변하므로 10번에 한 번(5초)은 그냥 다시 뜬다.
#[derive(Default)]
pub(crate) struct SnapshotFeed {
    key: Option<SnapshotKey>,
    ticks: u32,
}

impl SnapshotFeed {
    pub(crate) fn poll(&mut self, cx: &App) -> Option<Vec<Doc>> {
        self.ticks = self.ticks.wrapping_add(1);
        let key = snapshot_key(cx);
        if self.key.as_ref() == Some(&key) && self.ticks % 10 != 0 {
            return None;
        }
        self.key = Some(key);
        Some(snapshot(cx))
    }
}

pub(crate) fn snapshot(cx: &App) -> Vec<Doc> {
    let Some(area) = AreaHandle::get(cx) else { return Vec::new() };
    let a = area.read(cx);
    let active = a.active_tab();
    a.tabs()
        .iter()
        .map(|t| {
            let tab = t.read(cx);
            let e = tab.editor().read(cx);
            Doc {
                id: t.entity_id().as_u64() as i64,
                title: tab.title(),
                path: tab.path().map(std::path::Path::to_path_buf),
                text: e.value().to_string(),
                selection: e.selected_range(),
                active: active.as_ref() == Some(t),
                dirty: tab.is_dirty(),
                disk: disk_state(tab),
                view: view_of(t.entity_id(), cx),
                live_preview: crate::live_preview::enabled(cx) && crate::live_preview::editor_mode_for(t.entity_id(), cx),
            }
        })
        .collect()
}

/// 디스크 상태(원본 `DiskState`): 파일이 아니면 none, 없으면 missing, 읽거나 저장한 뒤 바깥에서 바뀌었으면 changed.
/// 「다시 불러오지 않음」으로 답한 변경은 감시가 도장을 새로 찍으므로 ok 로 보인다(원본과 같다).
/// 텍스트팩은 본문이 앱 작업 사본이라 사용자가 연 `.textpack` 을 본다(2026-11-13) — 탭 감시와 같은 판정(`MdTab::outside_changed`:
/// 문서 표식 또는 `BundleOrigin::pack_changed`)이라 바깥에서 바뀐 zip 도 changed, 지워졌으면 missing.
pub(crate) fn disk_state(tab: &crate::tab::MdTab) -> md_studio_mcp::Disk {
    let Some(path) = tab.path() else { return md_studio_mcp::Disk::None };
    let pack_gone = tab.files.bundle.as_ref().is_some_and(|b| b.pack && !b.bundle.exists());
    if pack_gone || (!md_studio_files::bundle::doc_exists(path) && !path.exists()) {
        return md_studio_mcp::Disk::Missing;
    }
    if tab.outside_changed() { md_studio_mcp::Disk::Changed } else { md_studio_mcp::Disk::Ok }
}

/// 탭의 보기 형태(`view_mode::current` 와 같은 판정 — 탭마다).
pub(crate) fn view_of(tab: gpui_kit::EntityId, cx: &App) -> md_studio_mcp::View {
    if crate::cmd_gaps::preview_only(tab, cx) {
        md_studio_mcp::View::Preview
    } else if lumi_shell::app_prefs::<crate::Prefs>(cx).is_some_and(|p| p.view.preview) {
        md_studio_mcp::View::Split
    } else {
        md_studio_mcp::View::Source
    }
}

/// 앱 쪽 연결(문서 사본·확인 대화상자·앱 도구 통로)을 깔고 서버가 쓸 도구 처리기를 돌려준다. 서버 없이 시험도 이것을 쓴다.
#[cfg(test)]
pub(crate) fn install(writes: bool, cx: &mut App) -> (Tools, Vec<Task<()>>) {
    install_with(Arc::new(AtomicBool::new(writes)), cx)
}

/// [`install`] 과 같되 쓰기 허락 표지를 함께 쥔다(설정이 바뀌면 이것을 바꾼다).
pub(crate) fn install_with(writes: Arc<AtomicBool>, cx: &mut App) -> (Tools, Vec<Task<()>>) {
    let docs = Arc::new(Mutex::new(snapshot(cx)));
    cx.set_global(LiveDocs(docs.clone()));
    let (tx, mut rx) = mpsc::unbounded_channel::<Ask>();
    let (app_tx, mut app_rx) = mpsc::unbounded_channel::<AppAsk>();
    let (trace_tx, mut trace_rx) = mpsc::unbounded_channel::<md_studio_mcp::Trace>();
    let host: Arc<dyn DocHost> = Arc::new(Host { docs: docs.clone(), writes, tx, app_tx, trace_tx });
    let tools = Tools::new(host, crate::APP_NAME, env!("CARGO_PKG_VERSION"));
    // 사본 갱신
    let refresh = cx.spawn({
        let docs = docs.clone();
        async move |cx| {
            let mut feed = SnapshotFeed::default();
            loop {
                cx.background_executor().timer(Duration::from_millis(500)).await;
                if let Some(now) = cx.update(|cx| feed.poll(cx))
                    && let Ok(mut d) = docs.lock()
                {
                    *d = now;
                }
            }
        }
    });
    // 쓰기 확인
    let asks = cx.spawn(async move |cx| {
        while let Some((req, reply)) = rx.recv().await {
            let _ = cx.update(|cx| crate::with_window(cx, move |window, cx| confirm(req, reply, window, cx)));
        }
    });
    // 앱 도구
    let app_asks = cx.spawn(async move |cx| {
        while let Some((tool, args, reply)) = app_rx.recv().await {
            let _ = cx.update(|cx| crate::with_window(cx, move |window, cx| crate::ext::mcp_tools_app::handle(tool, args, reply, window, cx)));
        }
    });
    // 요청·응답 기록: 메시지 창에 한 줄씩(인자·결과는 200자로 자른 것). 실패는 경고 색 — 메시지 창을 앞으로 당기지는 않는다
    let traces = cx.spawn(async move |cx| {
        while let Some(event) = trace_rx.recv().await {
            let _ = cx.update(|cx| {
                use lumi_script::Level;
                use md_studio_mcp::Trace;
                let (level, line) = match event {
                    Trace::Request { tool, args } => (Level::Info, t!("mcp.log_request", tool = tool, args = args)),
                    Trace::Response { tool, ok: true, text, ms } => (Level::Info, t!("mcp.log_ok", tool = tool, ms = ms as i64, text = text)),
                    Trace::Response { tool, ok: false, text, ms } => (Level::Warn, t!("mcp.log_error", tool = tool, ms = ms as i64, text = text)),
                };
                crate::ext::scripts_ui::log(cx, level, line);
            });
        }
    });
    (tools, vec![refresh, asks, app_asks, traces])
}

fn start(port: u16, writes: bool, cx: &mut App) {
    let flag = Arc::new(AtomicBool::new(writes));
    let (tools, tasks) = install_with(flag.clone(), cx);
    cx.set_global(Running { server: None, url: String::new(), port, writes: flag, sessions: tools.sessions(), _tasks: tasks });
    let tok = match token() {
        Ok(t) => t,
        Err(e) => {
            stop(cx);
            crate::with_window(cx, move |window, cx| window.push_notification(Notification::error(t!("mcp.token_error", error = e)), cx));
            return;
        }
    };
    let started = crate::ext::ai_ui::runtime().spawn(async move { DocServer::start(port, tok, tools).await });
    cx.spawn(async move |cx| {
        let result = started.await.map_err(|e| e.to_string()).and_then(|r| r.map_err(|e| e.to_string()));
        let _ = cx.update(|cx| match result {
            Ok(server) => {
                let url = server.url();
                if cx.has_global::<Running>() {
                    let r = cx.global_mut::<Running>();
                    r.url = url.clone();
                    r.server = Some(server);
                } else {
                    crate::ext::ai_ui::runtime().spawn(server.stop());
                    return;
                }
                // 켜짐 안내는 토스트 대신 상태 표시줄 `MCP` 칸으로 보인다
                bump_status(cx);
            }
            Err(e) => {
                stop(cx);
                lumi_shell::refresh_menus(cx);
                crate::with_window(cx, move |window, cx| window.push_notification(Notification::error(t!("mcp.start_error", error = e)), cx));
            }
        });
    })
    .detach();
}

/// 시험이 쓰기 확인 창의 [허락]을 누른다(단추와 같은 주 동작 손잡이).
#[cfg(test)]
pub(crate) struct WriteConfirmForTest(pub dialog_kit::FormSubmit);
#[cfg(test)]
impl Global for WriteConfirmForTest {}

/// 읽기 전용 문서를 고치려는 요청의 거절 문구(원본 `CanWrite` — 편집기의 읽기 전용은 코드 편집을 막지 않고,
/// 읽기 전용 편집기는 되돌리기도 거부하므로 고치면 사용자가 되돌릴 길이 없다).
pub(crate) const READ_ONLY_REFUSAL: &str = "the document is set to read-only in MDStudio; nothing was changed (ask the user to turn read-only off)";

/// 확인 대화상자의 답 통로: 한 번만 답하고, 서버가 더 기다리지 않으면(기한 지남·클라이언트 끊김) 「만료」로 본다.
pub(crate) struct Pending<T>(Arc<Mutex<Option<oneshot::Sender<T>>>>);

impl<T> Clone for Pending<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Pending<T> {
    pub(crate) fn new(tx: oneshot::Sender<T>) -> Self {
        Self(Arc::new(Mutex::new(Some(tx))))
    }

    /// 아직 답하지 않았고 받는 쪽이 살아 있으면 통로를 꺼낸다. 받는 쪽이 끊겼으면 통로를 버리고 `None`(아무것도 하지 않는다).
    pub(crate) fn take_live(&self) -> Option<oneshot::Sender<T>> {
        let tx = self.0.lock().ok()?.take()?;
        (!tx.is_closed()).then_some(tx)
    }

    /// 답하기 전에 받는 쪽이 끊겼는가(만료). 끊겼으면 통로를 버려 뒤늦은 허락이 아무것도 못 하게 한다.
    pub(crate) fn expired(&self) -> bool {
        let Ok(mut g) = self.0.lock() else { return false };
        match g.as_ref() {
            Some(tx) if tx.is_closed() => {
                *g = None;
                true
            }
            _ => false,
        }
    }

    /// 이미 답했는가(또는 만료로 버렸는가).
    pub(crate) fn settled(&self) -> bool {
        self.0.lock().map(|g| g.is_none()).unwrap_or(true)
    }
}

/// 확인 대화상자를 지켜보다가 서버가 더 기다리지 않으면(기한·끊김) 그 대화상자를 닫고 알린다(MCP 검토 B1).
/// `wrap` = 대화상자 내용의 초점 핸들 — 초점이 그 안에 있을 때만 닫는다(그 위에 다른 대화상자가 떠 있으면 남의 것을 닫지 않게).
/// 닫지 못해도 `expired` 표지가 서 있어 [허락]은 아무것도 하지 않는다.
pub(crate) fn watch_expiry<T: 'static>(pending: Pending<T>, wrap: FocusHandle, expired: Rc<Cell<bool>>, window: &mut Window, cx: &mut App) {
    window
        .spawn(cx, async move |cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(200)).await;
                if pending.settled() {
                    return;
                }
                if pending.expired() {
                    let _ = cx.update(|window, cx| {
                        expired.set(true);
                        if wrap.contains_focused(window, cx) {
                            window.close_dialog(cx);
                        }
                        window.push_notification(Notification::warning(t!("mcp.confirm.expired")), cx);
                        window.refresh();
                    });
                    return;
                }
            }
        })
        .detach();
}

/// 쓰기 확인 대화상자.
pub(crate) fn confirm(req: WriteRequest, reply: oneshot::Sender<Result<(), String>>, window: &mut Window, cx: &mut App) {
    // 읽기 전용 문서는 묻지 않고 거절(원본 MdAiRequireWritable)
    let read_only = AreaHandle::get(cx)
        .and_then(|a| a.read(cx).tabs().iter().find(|t| t.entity_id().as_u64() as i64 == req.doc).cloned())
        .is_some_and(|t| crate::tab_flags::is_read_only(&t, cx));
    if read_only {
        let _ = reply.send(Err(READ_ONLY_REFUSAL.into()));
        return;
    }
    let pending = Pending::new(reply);
    let expired = Rc::new(Cell::new(false));
    let body = format!("{}\n{}: {}\n\n{}", t!("mcp.confirm.body", tool = req.tool.clone()), t!("mcp.confirm.doc"), req.title, req.summary);
    let preview = req.preview.clone();
    let req = Arc::new(req);
    let form = dialog_kit::form_dialog("HelpMcp", || t!("mcp.confirm.title").into())
        .width(DialogWidth::M)
        .enter_submits(false)
        .on_submit({
            let (req, pending) = (req.clone(), pending.clone());
            move |window, cx| {
                // 서버가 더 기다리지 않으면(기한 지남·끊김) 아무것도 바꾸지 않는다 — 에이전트는 이미 「바뀌지 않았다」를 받았다
                match pending.take_live() {
                    Some(tx) => {
                        let r = apply_write(&req, window, cx);
                        refresh_now(cx);
                        let _ = tx.send(r);
                    }
                    None => window.push_notification(Notification::warning(t!("mcp.confirm.expired")), cx),
                }
                true
            }
        })
        .on_cancel({
            let pending = pending.clone();
            move |_, _| {
                if let Some(tx) = pending.take_live() {
                    let _ = tx.send(Err("the user declined the change".into()));
                }
            }
        });
    let submit = form.submitter();
    #[cfg(test)]
    cx.set_global(WriteConfirmForTest(submit.clone()));
    let cancel_focus = cx.focus_handle();
    let wrap = cx.focus_handle();
    let form = form.initial_focus(cancel_focus.clone());
    {
        let wrap = wrap.clone();
        let expired = expired.clone();
        form.open(window, cx, move |d, _, cx| {
            let gone = expired.get();
            d.child(
                v_flex()
                    .track_focus(&wrap)
                    .gap(dialog_kit::row_gap(cx))
                    .child(div().whitespace_normal().child(body.clone()))
                    // 승인할 내용을 끝까지 볼 수 있게 세로 스크롤바를 단다(잘라 숨기지 않는다)
                    .child(div().id("mcp-confirm-preview").p_2().max_h(px(200.)).overflow_y_scrollbar().whitespace_normal().child(preview.clone()))
                    .child(if gone { dialog_kit::error_text(t!("mcp.confirm.expired"), cx) } else { dialog_kit::warn_text(t!("mcp.confirm.warn"), cx) })
                    .child(
                        dialog_kit::button_row(cx)
                            .ok(submit.danger_button("mcp-allow", t!("common.ok")).disabled(gone))
                            .cancel(dialog_kit::cancel_button("mcp-deny").with_focus_handle(&cancel_focus)),
                    ),
            )
        });
    }
    watch_expiry(pending, wrap, expired, window, cx);
}

/// 허락된 쓰기를 그 탭 편집기에 넣는다(문서가 그 사이 바뀌었거나 읽기 전용이 됐으면 거절).
pub(crate) fn apply_write(req: &WriteRequest, window: &mut Window, cx: &mut App) -> Result<(), String> {
    let area = AreaHandle::get(cx).ok_or("no document area")?;
    let tab = area.read(cx).tabs().iter().find(|t| t.entity_id().as_u64() as i64 == req.doc).cloned().ok_or("the document was closed")?;
    if crate::tab_flags::is_read_only(&tab, cx) {
        return Err(READ_ONLY_REFUSAL.into());
    }
    let editor = tab.read(cx).editor().clone();
    if editor.read(cx).value().to_string() != req.base {
        return Err("the document changed since it was read; read it again".into());
    }
    let edits = req.edits.clone();
    editor.update(cx, |e, cx| e.apply_edits(edits, window, cx));
    Ok(())
}

/// Claude Desktop 설정 조각을 클립보드에.
fn copy_claude_desktop(cx: &mut App) {
    let port = ext(cx).mcp.port;
    let bridge = crate::package::bridge_path().display().to_string();
    let url = format!("http://127.0.0.1:{port}{}", md_studio_mcp::PATH);
    let text = md_studio_mcp::claude_desktop_snippet(&bridge, &url, &crate::ext::secrets::service(), TOKEN_ACCOUNT);
    cx.write_to_clipboard(ClipboardItem::new_string(text));
    let on = ext(cx).mcp.enabled;
    crate::with_window(cx, move |window, cx| {
        window.push_notification(Notification::info(t!("mcp.copied")), cx);
        if !on {
            window.push_notification(Notification::info(t!("mcp.copied_off")), cx);
        }
    });
}
