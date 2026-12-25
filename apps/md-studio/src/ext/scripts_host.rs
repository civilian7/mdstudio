//! 스크립트 호스트 API 의 앱 쪽(Delphi ToolsAPI 에 해당, docs/71 11절). 규칙·검사는 툴킷 독립 `md_studio_scripts::hostapi`.
//!
//! - **앱 구성 사본**([`describe`]): 앱 정보·명령(ID·이름·켜짐·체크·단축키·메뉴 경로)·메뉴·작업 폴더·이벤트 이름. 실행 전에 떠서
//!   `Session::app` 에 싣는다(권한 `app.read`·`app.commands` 가 있는 스크립트만). 명령 목록에는 스크립트가 실행할 수 있는 것만
//!   들어간다 — 금지 목록(종료·설정·탐색기 파일 작업·스크립트·키맵 …, `mcp_tools_app::command_blocked`). MCP `list_commands` 는 더 좁은 허용 목록(`mcp_tools_app::mcp_command_allowed`).
//! - **요청 반영**([`apply_requests`]): 실행이 끝나고 글·저장이 들어간 뒤 명령 실행 → 상태 칸 → 알림. 그때 꺼져 있는 명령은
//!   건너뛰고 출력 판에 적는다.
//! - **상태 칸**: 스크립트마다 하나(상태 표시줄 오른쪽). 끄거나 없어진 스크립트의 칸은 그리지 않는다.
//! - **이벤트**([`document_saved`]·[`document_opened`]·[`document_closed`]): 매니페스트 `events` 로 이벤트에 동작을 묶은 스크립트를 차례로 돌린다. 켜져 있고
//!   실행을 허락한(함께 오는 것 또는 지문이 맞는) 스크립트만, 미리 보기·시작/끝 알림 없이(출력 판에는 적는다), 비밀값이 비면
//!   건너뛴다(창을 띄우지 않는다). 자동 저장·스크립트가 한 저장·AI 에이전트(MCP)가 한 저장에는 돌지 않는다([`suppress`]) — 저장이
//!   저장을 부르는 고리와, 문서 속 지시가 저장을 시켜 스크립트를 돌리는 길을 막는다. 같은 규칙으로 지난 세션 복원·스크립트·MCP 가 연
//!   파일은 `document.opened` 를 내지 않는다(`DocArea::open_paths` 가 [`suppressed`] 동안 들어온 경로를 기억한다). 이벤트가 부른 실행은
//!   파일·탭 명령(`file.*`·`tabs.*` — 열기·닫기·저장)을 요청해도 건너뛴다(열기 → 이벤트 → 열기 고리). 줄은 [`MAX_QUEUE`] 개까지.

use std::collections::VecDeque;
use std::path::PathBuf;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, notification::Notification};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_script::Level;
use md_studio_scripts::{Manifest, NetOptions, Session, StatusRequest};
use serde_json::{Value, json};

use crate::ext::scripts_ui;

/// 호스트 API 판(`app.describe` 의 `app.api`). 기능을 늘릴 때는 올리지 않고, 있는 것의 뜻이 바뀔 때만 올린다.
pub(crate) const API: u32 = 1;

/// 스크립트가 실행할 수 있는 명령인가.
pub(crate) fn command_allowed(id: &str) -> bool {
    !crate::ext::mcp_tools_app::command_blocked(id)
}

fn caption(spec: &lumi_shell::ActionSpec) -> String {
    let key = spec.title_key();
    let c = lumi_i18n::t(&key).replace('&', "");
    if c == key { spec.id().to_string() } else { c }
}

/// 앱 구성 사본.
pub(crate) fn describe(cx: &App) -> Value {
    let tr = lumi_i18n::global();
    let mut commands = Vec::new();
    let mut menus = Vec::new();
    if let Some(reg) = cx.try_global::<lumi_shell::ActionRegistry>() {
        for spec in reg.specs() {
            let id = spec.id().to_string();
            if !command_allowed(&id) {
                continue;
            }
            let mut item = json!({ "id": id, "title": caption(spec), "enabled": spec.is_enabled(cx) });
            if spec.checked_fn().is_some() {
                item["checked"] = Value::Bool(spec.is_checked(cx));
            }
            if let Some(k) = lumi_shell::keymap::current_keystrokes(cx, &id).first() {
                item["shortcut"] = Value::String(lumi_shell::keymap::display(k));
            }
            if let Some(place) = spec.menu_placement() {
                item["menu"] = Value::String(place.path.clone());
            }
            commands.push(item);
        }
        for path in reg.menu_paths() {
            menus.push(json!({ "path": path, "title": reg.menu_title(&path, tr).replace('&', "") }));
        }
    }
    let folders: Vec<String> = cx
        .try_global::<crate::explorer::ExplorerHandle>()
        .and_then(|e| e.0.upgrade())
        .map(|p| p.read(cx).roots().iter().map(|r| r.display().to_string()).collect())
        .unwrap_or_default();
    json!({
        "app": {
            "name": "MDStudio",
            "version": env!("CARGO_PKG_VERSION"),
            "api": API,
            "locale": tr.locale(),
            "theme": if cx.theme().is_dark() { "dark" } else { "light" },
        },
        "commands": commands,
        "menus": menus,
        "workspace": { "folders": folders },
        "events": md_studio_scripts::EVENTS,
    })
}

// ── 상태 칸 ──────────────────────────────────────────────────────────────

/// 스크립트 id → (이름, 칸). 바뀌면 상태 표시줄이 다시 그린다(`observe_global`).
#[derive(Default)]
pub(crate) struct ScriptStatus(Vec<(String, String, StatusRequest)>);
impl Global for ScriptStatus {}

fn set_status(id: &str, name: &str, req: &StatusRequest, cx: &mut App) {
    let mut all = cx.try_global::<ScriptStatus>().map(|s| s.0.clone()).unwrap_or_default();
    all.retain(|(i, _, _)| !i.eq_ignore_ascii_case(id));
    if !req.text.is_empty() {
        all.push((id.to_string(), name.to_string(), req.clone()));
    }
    cx.set_global(ScriptStatus(all));
}

/// 지금 보일 칸들(스크립트 기능이 꺼져 있거나 그 스크립트를 꺼 두면 안 보인다): (id, 글, 툴팁).
pub(crate) fn status_items(cx: &App) -> Vec<(String, String, String)> {
    if !enabled(cx) {
        return Vec::new();
    }
    let Some(s) = cx.try_global::<ScriptStatus>() else { return Vec::new() };
    s.0.iter()
        .filter(|(id, _, _)| !scripts_ui::is_disabled(id, cx))
        .map(|(id, name, r)| (id.clone(), r.text.clone(), if r.tooltip.is_empty() { name.clone() } else { format!("{name} — {}", r.tooltip) }))
        .collect()
}

/// 상태 표시줄 칸 화면(오른쪽 묶음 앞쪽).
pub(crate) fn status_chips(cx: &App) -> Vec<AnyElement> {
    status_items(cx)
        .into_iter()
        .enumerate()
        // 다른 상태 표시줄 칸과 같은 공용 칩(누르는 동작은 없다 — 툴팁만)
        .map(|(i, (_, text, tip))| {
            lumi_shell::chrome::chip(("md-status-script", i))
                .icon(Lucide::SquareTerminal)
                .label(text)
                .build(cx)
                .flex_none()
                .tooltip(tip)
                .into_any_element()
        })
        .collect()
}

// ── 요청 반영 ────────────────────────────────────────────────────────────

/// 끝난 실행의 요청을 반영한다: 명령 → 상태 칸 → 알림.
///
/// `from_event` = 이벤트로 돈 실행. 그런 실행이 파일·탭 명령(저장·열기·닫기 — `file.*`·`tabs.*`)을 요청하면 건너뛴다 — 저장 → 이벤트 →
/// 실행 → 저장(열기·닫기도 같다)이 끝없이 돈다(2026-11-11 검토, 2026-11-14 열기·닫기로 넓힘). 문서를 저장하려면 `document.save` 를
/// 쓴다(그 저장은 이벤트를 내지 않는다).
pub(crate) fn apply_requests(id: &str, name: &str, session: &Session, from_event: bool, window: &mut Window, cx: &mut App) {
    for command in &session.commands {
        let saves = from_event && event_loop_command(command);
        let action = cx
            .try_global::<lumi_shell::ActionRegistry>()
            .and_then(|reg| reg.get(command))
            .filter(|spec| !saves && command_allowed(command) && spec.is_enabled(cx))
            .map(|spec| spec.action().boxed_clone());
        match action {
            Some(a) => {
                scripts_ui::log(cx, Level::Info, t!("scripthost.command_run", name = name.to_string(), command = command.clone()));
                window.dispatch_action(a, cx);
            }
            None => scripts_ui::log(cx, Level::Warn, t!("scripthost.command_skipped", name = name.to_string(), command = command.clone())),
        }
    }
    if let Some(req) = &session.status {
        set_status(id, name, req, cx);
    }
    for n in &session.notices {
        let text = t!("scripthost.notice", name = name.to_string(), text = n.text.clone());
        let note = match n.level.as_str() {
            "success" => Notification::success(text),
            "warning" => Notification::warning(text),
            "error" => Notification::error(text),
            _ => Notification::info(text),
        };
        window.push_notification(note, cx);
    }
}

// ── 이벤트 ───────────────────────────────────────────────────────────────

/// 이벤트가 부른 실행이 요청해도 하지 않는 명령(파일을 열고·닫고·저장하는 명령 — 이벤트 고리).
pub(crate) fn event_loop_command(id: &str) -> bool {
    id.starts_with("file.") || id.starts_with("tabs.")
}

/// 줄 설 수 있는 이벤트 실행 수(넘으면 버리고 메시지 창에 적는다 — 탭 수십 개를 한 번에 닫을 때).
pub(crate) const MAX_QUEUE: usize = 32;

struct Pending {
    dir: PathBuf,
    manifest: Manifest,
    op: String,
    args: Value,
    /// 이벤트가 난 탭 — 문서 번호는 실행 직전에 다시 센다(줄 서 있는 동안 탭을 닫거나 옮기면 번호가 달라진다). 닫힘 이벤트는 탭이 없다.
    tab: Option<EntityId>,
    event: &'static str,
}

#[derive(Default)]
struct Events {
    /// 0 보다 크면 저장 이벤트를 내지 않는다(자동 저장·스크립트·MCP 가 하는 저장 동안).
    suppress: u32,
    queue: VecDeque<Pending>,
    /// 하나를 시작하라고 창에 맡겨 둔 사이(그 실행이 시작하기 전에 또 시작하지 않게).
    starting: bool,
}
impl Global for Events {}

/// 시험: 스크립트 기능이 막혀 있어도(`ext::SCRIPTS_ENABLED`) 이벤트·상태 칸을 돌린다.
#[cfg(test)]
pub(crate) struct ForceForTest;
#[cfg(test)]
impl Global for ForceForTest {}

fn enabled(cx: &App) -> bool {
    #[cfg(test)]
    if cx.has_global::<ForceForTest>() {
        return true;
    }
    let _ = cx;
    crate::ext::SCRIPTS_ENABLED
}

/// 지금 저장 이벤트를 내지 않는 중인가.
pub(crate) fn suppressed(cx: &App) -> bool {
    cx.try_global::<Events>().is_some_and(|e| e.suppress > 0)
}

/// `f` 가 하는 저장·열기·닫기는 이벤트를 내지 않는다(자동 저장·스크립트가 한 저장·MCP 저장, 세션 복원·스크립트·MCP 가 연 파일).
pub(crate) fn suppress<R>(cx: &mut App, f: impl FnOnce(&mut App) -> R) -> R {
    suppress_begin(cx);
    let r = f(cx);
    suppress_end(cx);
    r
}

/// [`suppress`] 의 앞쪽(엔터티를 빌린 채라 닫힘을 넘길 수 없는 곳 — 세션 복원). 반드시 [`suppress_end`] 와 짝.
pub(crate) fn suppress_begin(cx: &mut App) {
    cx.default_global::<Events>().suppress += 1;
}

pub(crate) fn suppress_end(cx: &mut App) {
    let e = cx.default_global::<Events>();
    e.suppress = e.suppress.saturating_sub(1);
}

/// 탭을 저장했다(`MdTab::save`·`save_as` 가 부른다 — 처리가 끝난 뒤에). `document.saved` 에 동작을 묶은 스크립트를 줄 세운다.
pub(crate) fn document_saved(tab: EntityId, cx: &mut App) {
    tab_event("document.saved", tab, cx);
}

/// 사용자가 파일을 열었다(`DocArea::finish_open` 이 부른다 — 복원·스크립트·MCP 가 연 것과 새 문서는 부르지 않는다).
pub(crate) fn document_opened(tab: EntityId, cx: &mut App) {
    tab_event("document.opened", tab, cx);
}

/// 파일이 있는 문서 탭을 닫았다(`DocArea::remove` 가 부른다). 탭이 이미 없으므로 문서 번호 없이 경로·제목만.
pub(crate) fn document_closed(path: String, title: String, cx: &mut App) {
    if !enabled(cx) {
        return;
    }
    queue_event("document.closed", None, json!({ "event": "document.closed", "path": path, "title": title }), cx);
}

fn tab_event(event: &'static str, tab: EntityId, cx: &mut App) {
    if !enabled(cx) {
        return;
    }
    // 문서 탭만(플러그인 코드 탭은 `doc_tabs` 에 없다)
    let found = scripts_ui::doc_tabs(cx).iter().enumerate().find(|(_, t)| t.entity_id() == tab).map(|(i, t)| {
        let t = t.read(cx);
        (i as i64 + 1, t.title(), t.path().map(|p| p.display().to_string()))
    });
    let Some((doc, title, path)) = found else { return };
    queue_event(event, Some(tab), json!({ "event": event, "doc": doc, "title": title, "path": path }), cx);
}

/// 그 이벤트에 동작을 묶은 스크립트를 줄 세우고 하나를 시작한다.
fn queue_event(event: &'static str, tab: Option<EntityId>, args: Value, cx: &mut App) {
    let mut seen: Vec<String> = Vec::new();
    for e in scripts_ui::discover_all(cx) {
        let Ok(m) = e.found.manifest.clone() else { continue };
        let Some(op) = m.event_operation(event).map(str::to_string) else { continue };
        // 같은 id 는 앞의 것만 — 팔레트·칸과 같은 규칙(기본 플러그인과 같은 id 의 사본은 원본을 이미 가렸다, `scripts_ui::visible`)
        if seen.iter().any(|s| s.eq_ignore_ascii_case(&m.id)) || !scripts_ui::runnable(&e, &m, cx) {
            continue;
        }
        seen.push(m.id.clone());
        if cx.default_global::<Events>().queue.len() >= MAX_QUEUE {
            scripts_ui::log(cx, Level::Warn, t!("scripthost.event_dropped", name = m.display_name().to_string(), event = event));
            continue;
        }
        cx.default_global::<Events>().queue.push_back(Pending { dir: e.found.dir.clone(), manifest: m, op, args: args.clone(), tab, event });
    }
    pump(cx);
}

/// 줄 선 이벤트 실행을 하나 시작한다(다른 스크립트가 돌고 있으면 그것이 끝날 때 다시 불린다).
pub(crate) fn pump(cx: &mut App) {
    loop {
        if scripts_ui::running(cx) || cx.try_global::<Events>().is_some_and(|e| e.starting) {
            return;
        }
        let Some(mut p) = cx.try_global::<Events>().is_some().then(|| cx.global_mut::<Events>().queue.pop_front()).flatten() else { return };
        // 문서 번호를 지금 차례로 다시 센다. 그 탭이 닫혔으면 버린다(닫힘 이벤트는 탭이 없다)
        if let Some(tab) = p.tab {
            let Some(doc) = scripts_ui::doc_tabs(cx).iter().position(|t| t.entity_id() == tab) else { continue };
            p.args["doc"] = json!(doc as i64 + 1);
        }
        // 그 사이 꺼졌으면 버린다
        if scripts_ui::is_disabled(&p.manifest.id, cx) {
            continue;
        }
        let name = p.manifest.display_name().to_string();
        let mut secrets = Vec::new();
        let mut missing = false;
        for s in &p.manifest.secrets {
            match crate::ext::secrets::get(&p.manifest.secret_account(&s.name)) {
                Ok(Some(v)) if !v.is_empty() => secrets.push((s.name.clone(), v)),
                _ => missing = true,
            }
        }
        if missing {
            scripts_ui::log(cx, Level::Warn, t!("scripthost.event_no_secret", name = name));
            continue;
        }
        scripts_ui::log(cx, Level::Info, t!("scripthost.event_run", name = name, event = p.event));
        let net = NetOptions { secrets, ..Default::default() };
        cx.default_global::<Events>().starting = true;
        crate::with_window(cx, move |window, cx| {
            cx.default_global::<Events>().starting = false;
            scripts_ui::start_quiet(p.dir, p.manifest, p.op, p.args, net, window, cx);
        });
        return;
    }
}

/// 시험: 줄 선 이벤트 실행 수.
#[cfg(test)]
pub(crate) fn queued_for_test(cx: &App) -> usize {
    cx.try_global::<Events>().map_or(0, |e| e.queue.len())
}
