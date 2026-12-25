//! 명령 장부(docs/90 2.3): 인자를 가진 앱 명령을 ID 로 등록·찾기·실행한다.
//!
//! - 정의는 툴킷 독립 크레이트 `lumi-command`([`CommandMeta`]·[`Kind`]·[`ArgSpec`]·[`Outcome`] …)에 있고, 여기는
//!   GPUI 쪽 실행 장부다. GPUI 전역 [`CommandRegistry`] 하나.
//! - 기존 [`ActionRegistry`]의 액션은 **고치지 않는다**. 허용 목록에 올린 것만 [`CommandRegistry::expose_action`]으로
//!   "인자 0개 명령"으로 감싼다(기본 닫힘). 액션과 명령은 같은 ID 이름공간이다 — 같은 ID 를 둘 다 쓰면 등록 오류.
//! - [`run`]/[`invoke`]는 (1) 있는가 (2) 노출(부른 쪽 [`Origin`]의 통로) (3) 인자 검사(스키마) (4) 켜짐 조건·실행 문맥
//!   (5) 사람이 아닌 쪽이 부른 `Write`/`Exec` 은 앱 확인 카드([`CommandRegistry::set_confirm`])로 — 카드가 없으면 거절,
//!   있으면 `Outcome::Pending { ticket }`을 돌려주고 사람이 [`answer`]하면 실행, 부른 쪽은 [`wait`]로 기다리고 기한·취소면
//!   [`withdraw`](E2) — 순서로 거른 뒤 처리기를 UI 스레드에서 부르고 [`Outcome`]을 돌려준다. 거를 때는 처리기를 부르지 않고
//!   `Outcome::Refused`.
//! - 노출되지 않은 명령은 사람이 아닌 쪽에게 "unknown command"(없는 명령과 같은 문구, docs/42 4절 규칙).
//!
//! 재진입: 처리기는 장부 전역을 빌린 채로 부르지 않는다(처리기를 복제해 꺼낸 뒤 부른다) — 처리기 안에서 장부를 고치거나
//! 다른 명령을 [`run`] 해도 이중 빌림이 없다. 다만 창을 이미 빌린 채(창 `update` 안) 같은 창으로 [`run`]하면 GPUI 가
//! 창을 못 찾으므로 "window is busy" 거절이 된다 — 창 안에서는 [`invoke`]를 쓴다.

use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;

use gpui_kit::{AnyWindowHandle, App, BorrowAppContext as _, Global, Task, Window};
use serde_json::{Value, json};

pub use lumi_command::{ArgError, ArgSpec, ArgType, CommandMeta, Exposure, Kind, Needs, Outcome, Undo};

use crate::registry::{ActionRegistry, EnabledFn, RegistryError};

/// 누가 불렀나. 노출 통로와 확인 규칙이 여기서 갈린다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// 사람(팔레트·메뉴·행동 카드 [실행]).
    User,
    /// 앱 챗(HTTP 제공자 도구 루프). `tainted` = 대화에 바깥 자료가 들어왔다(docs/90 6절).
    Chat { conv: u64, tainted: bool },
    /// CLI 에이전트(MCP 세션).
    Agent { session: String, tainted: bool },
    /// 플러그인.
    Plugin { id: String },
}

impl Origin {
    pub fn is_user(&self) -> bool {
        matches!(self, Self::User)
    }

    /// 이 쪽이 지나야 하는 노출 통로. 사람은 거르지 않는다([`Exposure::NONE`]).
    pub fn channel(&self) -> Exposure {
        match self {
            Self::User => Exposure::NONE,
            Self::Chat { .. } => Exposure::AI,
            Self::Agent { .. } => Exposure::AGENT_CLI,
            Self::Plugin { .. } => Exposure::PLUGIN,
        }
    }

    /// 감사·로그 꼬리표(`user`·`chat:3`·`agent:<id>`·`plugin:<id>`).
    pub fn tag(&self) -> String {
        match self {
            Self::User => "user".into(),
            Self::Chat { conv, .. } => format!("chat:{conv}"),
            Self::Agent { session, .. } => format!("agent:{session}"),
            Self::Plugin { id } => format!("plugin:{id}"),
        }
    }
}

/// 처리기가 받는 호출 하나. `args` 는 검사를 지난 객체(선택 인자의 `null` 은 빠진다).
#[derive(Debug, Clone)]
pub struct Invocation {
    pub args: Value,
    pub origin: Origin,
    pub window: AnyWindowHandle,
}

/// 명령 처리기. UI 스레드에서 부른다. 바로 끝나면 `Task::ready(outcome)`.
pub type Handler = Rc<dyn Fn(Invocation, &mut Window, &mut App) -> Task<Outcome>>;

/// 실행 문맥 판정([`Needs`] → 지금 있는가). 앱이 [`CommandRegistry::set_needs_check`]로 준다. 없으면 늘 있음.
pub type NeedsFn = Rc<dyn Fn(Needs, &App) -> bool>;

/// 사람이 아닌 쪽(챗·에이전트·플러그인)이 부른 `Write`/`Exec` 명령의 확인 요청(docs/90 6절). 앱의 확인 카드가 보이고
/// 사람이 [`answer`]로 답한다. 그동안 부른 쪽은 `Outcome::Pending { ticket }` 을 받고 [`wait`]로 기다린다.
#[derive(Debug, Clone)]
pub struct ConfirmReq {
    pub ticket: u64,
    pub meta: CommandMeta,
    /// 검사를 지난 인자.
    pub args: Value,
    pub origin: Origin,
}

/// 확인 카드를 거두는 함수(기한·취소로 [`withdraw`]할 때). 카드가 이미 닫혔으면 아무것도 하지 않아야 한다.
pub type Closer = Box<dyn FnOnce(&mut App)>;

/// 확인 카드를 띄우는 앱 쪽 함수. 띄우지 못하면 `None`(→ 거절). 띄웠으면 거둘 함수.
pub type ConfirmFn = Rc<dyn Fn(ConfirmReq, &mut Window, &mut App) -> Option<Closer>>;

/// 확인을 기다리는 실행 하나.
#[derive(Default)]
struct Ticket {
    /// 승인되면 부를 것.
    call: Option<(Backing, CommandMeta, Invocation)>,
    result: Option<Outcome>,
    wakers: Vec<std::task::Waker>,
    closer: Option<Closer>,
}

type TicketRef = Rc<std::cell::RefCell<Ticket>>;

fn resolve(t: &TicketRef, outcome: Outcome) {
    let wakers = {
        let mut t = t.borrow_mut();
        if t.result.is_some() {
            return;
        }
        t.result = Some(outcome);
        t.call = None;
        std::mem::take(&mut t.wakers)
    };
    for w in wakers {
        w.wake();
    }
}

/// 장부 오류(등록 코드의 잘못이라 영어 고정).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    /// 같은 ID 의 명령이 이미 있다.
    DuplicateId(String),
    /// 같은 ID 의 액션이 이미 있다(같은 이름공간).
    ActionIdTaken(String),
    /// 감쌀 액션이 레지스트리에 없다.
    UnknownAction(String),
    /// 정의 오류(ID 형식·인자 이름·중복·범위).
    BadDefinition(String),
    /// 등록되지 않은 명령.
    UnknownId(String),
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateId(id) => write!(f, "duplicate command ID: {id}"),
            Self::ActionIdTaken(id) => write!(f, "command ID is already an action ID: {id}"),
            Self::UnknownAction(id) => write!(f, "cannot expose unregistered action: {id}"),
            Self::BadDefinition(e) => write!(f, "{e}"),
            Self::UnknownId(id) => write!(f, "unregistered command: {id}"),
        }
    }
}

impl std::error::Error for CommandError {}

impl From<RegistryError> for CommandError {
    fn from(e: RegistryError) -> Self {
        match e {
            RegistryError::UnknownId(id) => Self::UnknownAction(id),
            other => Self::BadDefinition(other.to_string()),
        }
    }
}

#[derive(Clone)]
enum Backing {
    /// 인자 명령의 처리기.
    Handler(Handler),
    /// 감싼 액션(같은 ID 의 액션을 창에 보낸다).
    Action,
}

struct Entry {
    meta: CommandMeta,
    backing: Backing,
    enabled: Option<EnabledFn>,
}

/// 찾기 결과 한 줄.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub id: String,
    /// 지금 언어 제목.
    pub title: String,
    /// 지금 언어 설명(없으면 빈 글).
    pub desc: String,
    pub kind: Kind,
    /// 인자 JSON Schema.
    pub schema: Value,
    /// 지금 실행할 수 있는가(켜짐 조건·실행 문맥).
    pub enabled: bool,
}

impl Hit {
    /// 모델에게 줄 모양(`{id, title, desc, kind, args, enabled}`).
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "title": self.title,
            "desc": self.desc,
            "kind": self.kind.as_str(),
            "args": self.schema,
            "enabled": self.enabled,
        })
    }
}

/// 명령 장부. GPUI 전역.
#[derive(Default)]
pub struct CommandRegistry {
    entries: Vec<Entry>,
    by_id: BTreeMap<String, usize>,
    needs: Option<NeedsFn>,
    /// 확인 카드(없으면 사람이 아닌 쪽의 쓰기·실행은 거절).
    confirm: Option<ConfirmFn>,
    next_ticket: u64,
    tickets: BTreeMap<u64, TicketRef>,
}

/// 실행 전 거르기를 지난 것.
enum Prepared {
    Run(Backing, CommandMeta, Value),
    /// 사람의 확인이 먼저 필요하다.
    Confirm(Backing, CommandMeta, Value),
}

impl Global for CommandRegistry {}

impl CommandRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// 전역 장부(없으면 `None`).
    pub fn global(cx: &App) -> Option<&Self> {
        cx.try_global::<Self>()
    }

    /// 인자 명령을 등록한다. 정의 검사, 명령 ID 중복, 액션 ID 와의 충돌(같은 이름공간)을 본다.
    pub fn register(&mut self, actions: &ActionRegistry, meta: CommandMeta, handler: Handler) -> Result<(), CommandError> {
        meta.check().map_err(CommandError::BadDefinition)?;
        if actions.get(&meta.id).is_some() {
            return Err(CommandError::ActionIdTaken(meta.id));
        }
        self.insert(meta, Backing::Handler(handler))
    }

    /// 기존 액션 `id` 를 인자 0개 명령으로 감싼다(허용 목록). 제목은 액션 문구(`action.<id>`), 설명은
    /// `action.<id>.desc` 문구가 있으면 그것. 실행 = 액션을 그 창에 보낸다(GPUI 가 처리 뒤로 미룬다).
    pub fn expose_action(&mut self, actions: &ActionRegistry, id: &str, kind: Kind, exposure: Exposure) -> Result<(), CommandError> {
        let spec = actions.get(id).ok_or_else(|| CommandError::UnknownAction(id.to_string()))?;
        let mut meta = CommandMeta::new(id, kind).title_key(spec.title_key()).expose(exposure);
        let desc = format!("{}.desc", spec.title_key());
        if lumi_i18n::global().has(&desc) {
            meta = meta.desc_key(desc);
        }
        meta.check().map_err(CommandError::BadDefinition)?;
        self.insert(meta, Backing::Action)
    }

    fn insert(&mut self, meta: CommandMeta, backing: Backing) -> Result<(), CommandError> {
        if self.by_id.contains_key(&meta.id) {
            return Err(CommandError::DuplicateId(meta.id));
        }
        self.by_id.insert(meta.id.clone(), self.entries.len());
        self.entries.push(Entry { meta, backing, enabled: None });
        Ok(())
    }

    /// 명령을 내린다(플러그인 끄기·다시 읽기, docs/90 E5). 없으면 `false`. 확인을 기다리는 표는 그대로 둔다.
    pub fn unregister(&mut self, id: &str) -> bool {
        let Some(i) = self.by_id.remove(id) else { return false };
        self.entries.remove(i);
        self.by_id = self.entries.iter().enumerate().map(|(i, e)| (e.meta.id.clone(), i)).collect();
        true
    }

    /// 이미 올린 명령을 통로 `extra` 에도 연다(노출 OR — 닫지는 않는다). 플러그인 허용 목록이 AI 허용 목록과 같은 명령을 연다(E5).
    pub fn open_to(&mut self, id: &str, extra: Exposure) -> Result<(), CommandError> {
        let i = *self.by_id.get(id).ok_or_else(|| CommandError::UnknownId(id.to_string()))?;
        let e = &mut self.entries[i].meta.exposure;
        *e = Exposure { ai: e.ai || extra.ai, plugin: e.plugin || extra.plugin, agent_cli: e.agent_cli || extra.agent_cli };
        Ok(())
    }

    /// 켜짐 조건을 단다(감싼 액션은 액션 자신의 조건과 AND).
    pub fn set_enabled_when(&mut self, id: &str, f: impl Fn(&App) -> bool + 'static) -> Result<(), CommandError> {
        let i = *self.by_id.get(id).ok_or_else(|| CommandError::UnknownId(id.to_string()))?;
        self.entries[i].enabled = Some(Rc::new(f));
        Ok(())
    }

    /// 실행 문맥 판정을 준다(앱).
    pub fn set_needs_check(&mut self, f: impl Fn(Needs, &App) -> bool + 'static) {
        self.needs = Some(Rc::new(f));
    }

    /// 확인 카드를 준다(앱). 이것이 있어야 사람이 아닌 쪽의 `Write`/`Exec` 이 확인을 거쳐 돈다(없으면 거절).
    pub fn set_confirm(&mut self, f: impl Fn(ConfirmReq, &mut Window, &mut App) -> Option<Closer> + 'static) {
        self.confirm = Some(Rc::new(f));
    }

    /// 사람의 답을 기다리는 표 번호들(오래된 것부터).
    pub fn pending_tickets(&self) -> Vec<u64> {
        self.tickets.iter().filter(|(_, t)| t.borrow().call.is_some()).map(|(k, _)| *k).collect()
    }

    pub fn get(&self, id: &str) -> Option<&CommandMeta> {
        self.by_id.get(id).map(|&i| &self.entries[i].meta)
    }

    /// 등록 순서대로의 메타.
    pub fn metas(&self) -> impl Iterator<Item = &CommandMeta> {
        self.entries.iter().map(|e| &e.meta)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 감싼 액션인가.
    pub fn is_action(&self, id: &str) -> bool {
        self.by_id.get(id).is_some_and(|&i| matches!(self.entries[i].backing, Backing::Action))
    }

    /// 지금 실행할 수 있는가: 명령 켜짐 조건, (감싼 액션이면) 액션 켜짐 조건, 실행 문맥. 없는 명령은 `false`.
    pub fn is_enabled(&self, id: &str, cx: &App) -> bool {
        self.by_id.get(id).is_some_and(|&i| self.entry_enabled(&self.entries[i], cx))
    }

    fn entry_enabled(&self, e: &Entry, cx: &App) -> bool {
        e.enabled.as_ref().is_none_or(|f| f(cx))
            && (!matches!(e.backing, Backing::Action)
                || cx.try_global::<ActionRegistry>().and_then(|a| a.get(&e.meta.id)).is_some_and(|s| s.is_enabled(cx)))
            && (e.meta.needs == Needs::Any || self.needs.as_ref().is_none_or(|f| f(e.meta.needs, cx)))
    }

    /// 제목·설명·ID 로 찾는다(지금 언어). `filter` 통로에 열린 명령만([`Exposure::NONE`]이면 모두), 점수 순 앞 `limit` 개.
    pub fn find(&self, query: &str, filter: Exposure, limit: usize, cx: &App) -> Vec<Hit> {
        let i18n = lumi_i18n::global();
        let shown: Vec<(&Entry, String, String)> = self
            .entries
            .iter()
            .filter(|e| e.meta.exposure.matches(filter))
            .map(|e| {
                let title = i18n.tr(&e.meta.title_key);
                let desc = e.meta.desc_key.as_deref().filter(|k| i18n.has(k)).map(|k| i18n.tr(k)).unwrap_or_default();
                (e, title, desc)
            })
            .collect();
        let order = lumi_command::search::rank(
            query,
            shown.iter().map(|(e, title, desc)| lumi_command::search::SearchText { id: &e.meta.id, title, desc }),
            limit,
        );
        order
            .into_iter()
            .map(|i| {
                let (e, title, desc) = &shown[i];
                Hit {
                    id: e.meta.id.clone(),
                    title: title.clone(),
                    desc: desc.clone(),
                    kind: e.meta.kind,
                    schema: e.meta.json_schema(),
                    enabled: self.entry_enabled(e, cx),
                }
            })
            .collect()
    }

    /// 실행 전 거르기. 지나면 (처리 방법, 메타, 검사된 인자) — 사람의 확인이 먼저 필요하면 [`Prepared::Confirm`].
    fn prepare(&self, id: &str, args: &Value, origin: &Origin, cx: &App) -> Result<Prepared, Outcome> {
        let unknown = || Outcome::refused(format!("unknown command: {id}"));
        let &i = self.by_id.get(id).ok_or_else(unknown)?;
        let e = &self.entries[i];
        if !e.meta.exposure.matches(origin.channel()) {
            // 닫힌 명령은 없는 것과 같은 글
            return Err(unknown());
        }
        let args = e.meta.validate_args(args).map_err(|err| Outcome::refused(format!("invalid arguments: {err}")))?;
        if !self.entry_enabled(e, cx) {
            return Err(Outcome::refused(format!("{id} is not available right now")));
        }
        if !origin.is_user() && e.meta.kind.needs_confirmation() {
            // 확인 카드(docs/90 6절)가 없으면 사람이 아닌 쪽의 쓰기·실행은 막는다.
            if self.confirm.is_none() {
                return Err(Outcome::refused(format!("{id} needs user confirmation, which is not available")));
            }
            return Ok(Prepared::Confirm(e.backing.clone(), e.meta.clone(), Value::Object(args)));
        }
        Ok(Prepared::Run(e.backing.clone(), e.meta.clone(), Value::Object(args)))
    }
}

/// 전역 장부를 고친다(없으면 만든다). 액션 레지스트리가 없으면 빈 것으로 본다.
pub fn update_registry<R>(cx: &mut App, f: impl FnOnce(&mut CommandRegistry, &ActionRegistry) -> R) -> R {
    cx.update_default_global::<CommandRegistry, R>(|reg, cx| {
        let empty = ActionRegistry::new();
        let actions = cx.try_global::<ActionRegistry>().unwrap_or(&empty);
        f(reg, actions)
    })
}

/// 인자 명령을 전역 장부에 등록한다([`CommandRegistry::register`]).
pub fn register(cx: &mut App, meta: CommandMeta, handler: Handler) -> Result<(), CommandError> {
    update_registry(cx, |reg, actions| reg.register(actions, meta, handler))
}

/// 전역 장부에서 명령을 내린다([`CommandRegistry::unregister`]).
pub fn unregister(cx: &mut App, id: &str) -> bool {
    update_registry(cx, |reg, _| reg.unregister(id))
}

/// 액션을 감싸 전역 장부에 올린다([`CommandRegistry::expose_action`]).
pub fn expose_action(cx: &mut App, id: &str, kind: Kind, exposure: Exposure) -> Result<(), CommandError> {
    update_registry(cx, |reg, actions| reg.expose_action(actions, id, kind, exposure))
}

/// 전역 장부에서 찾는다(장부가 없으면 빈 목록).
pub fn find(cx: &App, query: &str, filter: Exposure, limit: usize) -> Vec<Hit> {
    CommandRegistry::global(cx).map(|r| r.find(query, filter, limit, cx)).unwrap_or_default()
}

fn prepare(id: &str, args: &Value, origin: &Origin, cx: &App) -> Result<Prepared, Outcome> {
    match CommandRegistry::global(cx) {
        Some(reg) => reg.prepare(id, args, origin, cx),
        None => Err(Outcome::refused(format!("unknown command: {id}"))),
    }
}

/// 감싼 액션 실행: 액션을 창에 보내고(GPUI 가 지금 처리 뒤로 미룬다), 그 뒤에 끝났다고 알린다.
/// 메뉴 이름이 `…`로 끝나는 명령(대화상자를 여는 것)은 "사용자가 마친다"고 적는다.
fn run_action(meta: &CommandMeta, window: &mut Window, cx: &mut App) -> Task<Outcome> {
    let action = match cx.try_global::<ActionRegistry>().map(|a| a.build_action(&meta.id)) {
        Some(Ok(a)) => a,
        _ => return Task::ready(Outcome::refused(format!("unknown command: {}", meta.id))),
    };
    let title = lumi_i18n::global().tr(&meta.title_key);
    let opens_dialog = title.ends_with('…') || title.ends_with("...");
    window.dispatch_action(action, cx);
    let id = meta.id.clone();
    let summary = if opens_dialog { format!("{title}: opened, the user finishes it") } else { title };
    // 미룬 액션 처리가 끝난 뒤(다음 전경 차례) 답한다.
    cx.spawn(async move |_| Outcome::done_with(json!({ "id": id, "runs": if opens_dialog { "user" } else { "now" } }), summary))
}

fn call(backing: Backing, meta: CommandMeta, inv: Invocation, window: &mut Window, cx: &mut App) -> Task<Outcome> {
    log::info!("명령 실행 {} ({})", meta.id, inv.origin.tag());
    match backing {
        Backing::Handler(h) => h(inv, window, cx),
        Backing::Action => run_action(&meta, window, cx),
    }
}

/// ID 로 명령을 실행한다(창 밖에서 — 다리 펌프·시험). 창 `window` 를 빌려 처리기를 부른다. 창이 닫혔으면
/// (또는 이미 빌려져 있으면) 거절. 거르기 규칙은 모듈 설명.
pub fn run(cx: &mut App, id: &str, args: Value, origin: Origin, window: AnyWindowHandle) -> Task<Outcome> {
    let prepared = match prepare(id, &args, &origin, cx) {
        Ok(p) => p,
        Err(o) => return Task::ready(o),
    };
    let r = window.update(cx, move |_, window, cx| match prepared {
        Prepared::Run(backing, meta, args) => call(backing, meta, Invocation { args, origin, window: window.window_handle() }, window, cx),
        Prepared::Confirm(backing, meta, args) => {
            Task::ready(ask_confirm(backing, meta, Invocation { args, origin, window: window.window_handle() }, window, cx))
        }
    });
    match r {
        Ok(task) => task,
        Err(_) => Task::ready(Outcome::refused("the window is closed or busy")),
    }
}

/// [`run`]과 같되 이미 빌린 창에서 부른다(행동 카드 [실행] 같은 창 안의 처리기). `inv.window` 는 이 창이어야 한다.
pub fn invoke(id: &str, inv: Invocation, window: &mut Window, cx: &mut App) -> Task<Outcome> {
    match prepare(id, &inv.args, &inv.origin, cx) {
        Ok(Prepared::Run(backing, meta, args)) => call(backing, meta, Invocation { args, ..inv }, window, cx),
        Ok(Prepared::Confirm(backing, meta, args)) => Task::ready(ask_confirm(backing, meta, Invocation { args, ..inv }, window, cx)),
        Err(o) => Task::ready(o),
    }
}

// ── 확인(docs/90 6절): 사람이 아닌 쪽의 Write/Exec ──

/// 표를 만들고 확인 카드를 띄운다. 돌려주는 것은 `Pending`(띄웠다) 또는 `Refused`(띄우지 못함).
fn ask_confirm(backing: Backing, meta: CommandMeta, inv: Invocation, window: &mut Window, cx: &mut App) -> Outcome {
    let Some(confirm) = CommandRegistry::global(cx).and_then(|r| r.confirm.clone()) else {
        return Outcome::refused(format!("{} needs user confirmation, which is not available", meta.id));
    };
    let ticket = update_registry(cx, |reg, _| {
        reg.next_ticket += 1;
        reg.next_ticket
    });
    let req = ConfirmReq { ticket, meta: meta.clone(), args: inv.args.clone(), origin: inv.origin.clone() };
    let title = lumi_i18n::global().tr(&meta.title_key);
    let slot: TicketRef = Rc::new(std::cell::RefCell::new(Ticket { call: Some((backing, meta, inv)), ..Default::default() }));
    update_registry(cx, |reg, _| reg.tickets.insert(ticket, slot.clone()));
    log::info!("명령 확인 요청 #{ticket} {} ({})", req.meta.id, req.origin.tag());
    match confirm(req, window, cx) {
        Some(closer) => {
            // 카드가 띄우자마자 답했으면 거둘 일이 없다. 그 결과는 `wait` 가 받는다(풀린 표도 `wait`·`withdraw` 까지 남는다).
            let mut t = slot.borrow_mut();
            if t.result.is_none() && t.call.is_some() {
                t.closer = Some(closer);
            }
            drop(t);
            Outcome::Pending { ticket, summary: format!("waiting for the user to confirm: {title}") }
        }
        None => {
            take_ticket(cx, ticket);
            resolve(&slot, Outcome::refused("could not ask the user to confirm"));
            Outcome::refused("could not ask the user to confirm")
        }
    }
}

fn take_ticket(cx: &mut App, ticket: u64) -> Option<TicketRef> {
    update_registry(cx, |reg, _| reg.tickets.remove(&ticket))
}

fn find_ticket(cx: &App, ticket: u64) -> Option<TicketRef> {
    CommandRegistry::global(cx).and_then(|r| r.tickets.get(&ticket).cloned())
}

/// 확인 카드의 답. 승인이면 명령을 실행하고(창 처리 뒤로 미룬다 — 카드 단추 처리기 안에서 불러도 된다) 그 결과로,
/// 거절이면 `Refused("the user declined")`로 표를 푼다. 이미 풀린 표(기한·취소)는 아무것도 하지 않는다.
pub fn answer(cx: &mut App, ticket: u64, approved: bool) {
    let Some(slot) = find_ticket(cx, ticket) else { return };
    {
        let mut t = slot.borrow_mut();
        // 이미 답했거나 거둔 표
        if t.result.is_some() || t.call.is_none() {
            return;
        }
        // 카드는 스스로 닫히므로 거둘 함수는 버린다
        t.closer = None;
    }
    if !approved {
        log::info!("명령 확인 #{ticket}: 거절");
        resolve(&slot, Outcome::refused("the user declined"));
        return;
    }
    let Some((backing, meta, inv)) = slot.borrow_mut().call.take() else { return };
    log::info!("명령 확인 #{ticket}: 승인 {}", meta.id);
    cx.defer(move |cx| {
        let win = inv.window;
        let task = win.update(cx, move |_, window, cx| call(backing, meta, inv, window, cx));
        match task {
            Ok(task) => {
                let slot = slot.clone();
                cx.spawn(async move |_| {
                    let o = task.await;
                    resolve(&slot, o);
                })
                .detach();
            }
            Err(_) => resolve(&slot, Outcome::refused("the window is closed or busy")),
        }
    });
}

/// `App` 없이 표를 거절로 푸는 손잡이 — 확인 카드가 단추 없이 버려질 때(`Drop` 안) 쓴다. 이미 승인·거절·거둔 표에는 아무것도 하지 않는다.
pub struct Decline(TicketRef);

impl Decline {
    pub fn decline(&self) {
        let pending = {
            let mut t = self.0.borrow_mut();
            t.closer = None;
            t.call.is_some() && t.result.is_none()
        };
        if pending {
            resolve(&self.0, Outcome::refused("the user declined"));
        }
    }
}

/// 표의 [`Decline`] 손잡이(모르는 표면 `None`).
pub fn decline_handle(cx: &App, ticket: u64) -> Option<Decline> {
    find_ticket(cx, ticket).map(Decline)
}

/// 표가 풀리기를 기다린다(승인된 실행의 결과·거절·거둠). 모르는 표는 바로 거절.
pub fn wait(cx: &mut App, ticket: u64) -> Task<Outcome> {
    let slot = match find_ticket(cx, ticket) {
        Some(s) => s,
        None => return Task::ready(Outcome::refused(format!("unknown or finished confirmation #{ticket}"))),
    };
    cx.spawn(async move |cx| {
        let o = std::future::poll_fn(move |c| {
            let mut t = slot.borrow_mut();
            if let Some(o) = &t.result {
                return std::task::Poll::Ready(o.clone());
            }
            if !t.wakers.iter().any(|w| w.will_wake(c.waker())) {
                t.wakers.push(c.waker().clone());
            }
            std::task::Poll::Pending
        })
        .await;
        // 받아 갔으니 표를 지운다
        cx.update(|cx| take_ticket(cx, ticket));
        o
    })
}

/// 확인을 거둔다(부른 쪽의 기한·취소). 카드를 닫고 `Refused(reason)`으로 표를 푼다. 이미 답한 표는 아무것도 하지 않는다.
pub fn withdraw(cx: &mut App, ticket: u64, reason: &str) {
    let Some(slot) = take_ticket(cx, ticket) else { return };
    log::info!("명령 확인 #{ticket}: 거둠({reason})");
    let closer = slot.borrow_mut().closer.take();
    resolve(&slot, Outcome::refused(reason));
    if let Some(close) = closer {
        close(cx);
    }
}

#[cfg(test)]
mod tests;
