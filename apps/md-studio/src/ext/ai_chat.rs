//! AI 채팅 도구 창(오른쪽 도크). **SQLStudio AI 채팅 패널(docs/24 'AI 채팅 패널 UI 정리')과 같은 구성·동작**
//! (2026-11-04 사용자 "MDStudio 의 AI 채팅창을 SQLStudio 와 동일하게"):
//!
//! | 구역 | 내용 |
//! |---|---|
//! | 머리 줄 | `Bar::Side` · AI 아이콘 · 모델 ▾(제공자 빠른 전환, 키 없는 HTTP·설치 안 된 CLI 는 흐림, 작업별 지정이면 •) · 새 대화 · 설정 |
//! | 대화 | 질문 카드(오른쪽, 주색 옅은 바탕) · 답 카드(선 테두리). 카드 = 고정 높이 헤더 줄(종류·모델 + 아이콘 단추) + 본문 |
//! | 작성부 | 자료 칩(보낼 자료: 없음/고른 글/지금 문서/열린 문서 모두 ▾, 에이전트 칩) · 입력란(자동 6줄, 손잡이로 높이) · 도구 줄 |
//! | 도구 줄 | [요약][교정][다듬기][AI 함수 ▾] ┊ [보낼 내용 ▾] [보내기·중지]. 좁으면 아이콘만(`lumi_shell::ai_chat::toolbar_look`) |
//! | 슬래시 | 입력이 `/`로 시작·공백 전이면 입력란 위 목록(이름·별칭 거르기, ↑↓·Enter/Tab·Esc). 작업·관리·자료 고르기 |
//!
//! SQLStudio 의 SQL 전용 부분(스키마·지식 팩·SQL 실행)은 **문서 편집 작업**으로 바꿨다: 답 카드의 단추는 [문서에 넣기](캐럿)·
//! [바꾸기 미리 보기](고른 글 또는 작업 대상 → 미리 보기 창 [넣기])·[답 복사]. 작업 단추(요약·교정 등)는 고른 글(없으면 작업 규칙대로
//! 문서 전체)을 보내고 답을 패널에 받는다 — 메뉴의 같은 작업은 예전처럼 미리 보기 창으로 바로 간다.
//!
//! 보안 규칙(CLAUDE.md 'AI 보안'):
//! - 시스템 글 맨 앞 `lumi_ai::MATERIAL_NOT_INSTRUCTIONS`(`guard_system`, 공급자 길도 한 번 더). 문서 글은 꼬리표로 감싼 자료다.
//! - **자동 적용·자동 실행 없음**: 답은 [문서에 넣기]·[바꾸기 미리 보기 → 넣기]를 눌러야 들어간다. 그 사이 문서가 바뀌면 거절.
//! - 자유 대화에 문서를 붙이는 것은 자료 칩을 고른 때만(기본 '보내지 않음'). 키는 OS 키 저장소에서만(제공자 계층).
//! - CLI 제공자는 처음 보낼 때 전송 고지, 에이전트 모드는 권한 카드(읽기 도구만, 끝나면 토큰 거둠).

use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, WindowExt as _,
    button::Button,
    h_flex,
    input::{InputEvent, TextareaState},
    menu::{DropdownMenu as _, PopupMenuItem},
    notification::Notification,
    text::TextViewState,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_ai::{CancellationToken, Message, Request};
use lumi_i18n::t;
use lumi_ai_ui::composer::{ComposerState, FrameSpec};
use lumi_shell::ai_chat::{self as kit, ToolbarLook, composer};
use lumi_shell::chrome::{self, Tone};
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use lumi_theme::layout;
use md_studio_ai::preset::{AiPreset, Work};
use md_studio_ai::prompt::{self, EditTask};

use crate::ext::ai_providers;
use crate::ext::ai_ui;
use crate::editor_ops;
use crate::ext::ext_menus::AI as AI_MENU;

mod history;
mod slash;
pub(crate) use history::{history_scope, open_chat_list, open_store};
#[cfg(test)]
pub(crate) use history::history_path;

#[cfg(test)]
thread_local! {
    /// 시험: 대화 카드를 만든 횟수(가상화 — 보이는 것만 만든다).
    pub(crate) static CARDS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(crate) const CHAT_TAB: &str = "ai_chat";
/// 패널 키 문맥.
pub(crate) const AI_CONTEXT: &str = "MdAiPanel";
/// 채팅 입력란을 감싸는 요소의 키 문맥.
const INPUT_CONTEXT: &str = "MdAiComposer";

gpui_kit::actions!(
    md_ai_chat,
    [
        /// 새 대화.
        AiNewChat,
        /// 돌던 요청 멈추기.
        AiCancel,
        /// 입력란의 위 키: 슬래시 목록이 열려 있으면 한 줄 위, 아니면 입력 기록 이전.
        InputPrev,
        /// 입력란의 아래 키.
        InputNext,
        /// 입력란의 Enter·Tab: 슬래시 목록이 열려 있으면 고르기.
        InputAccept,
        /// 입력란의 Esc: 슬래시 목록이 열려 있으면 닫기.
        InputClose,
    ]
);

/// 자유 대화에 붙일 자료.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Material {
    /// 보내지 않음(기본).
    #[default]
    None,
    /// 지금 문서의 고른 글.
    Selection,
    /// 지금 문서 전체.
    Document,
    /// 열린 문서 모두.
    OpenDocs,
}

impl Material {
    const ALL: [Material; 4] = [Material::None, Material::Selection, Material::Document, Material::OpenDocs];

    fn key(self) -> &'static str {
        match self {
            Material::None => "none",
            Material::Selection => "selection",
            Material::Document => "document",
            Material::OpenDocs => "open_docs",
        }
    }
}

/// 패널 작업 단추·슬래시가 부르는 편집 작업(요약·교정·다듬기는 도구 줄, 나머지는 'AI 함수 ▾').
const TOOLBAR_TASKS: [(EditTask, Lucide); 3] = [(EditTask::Summarize, Lucide::ListCollapse), (EditTask::Proofread, Lucide::SpellCheck), (EditTask::Polish, Lucide::Sparkles)];
const MORE_TASKS: [EditTask; 7] = [
    EditTask::TranslateEn,
    EditTask::TranslateKo,
    EditTask::Simplify,
    EditTask::Title,
    EditTask::Structure,
    EditTask::Improve,
    EditTask::LinkSuggest,
];

fn task_title(task: EditTask) -> String {
    t!(&format!("action.ai.edit.{}", task.key()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ItemKind {
    User,
    Assistant,
}

/// 답을 문서에 되돌려 넣을 자리(편집 작업으로 보낸 답).
#[derive(Clone, Debug)]
struct EditTarget {
    task: EditTask,
    range: Range<usize>,
    selection: String,
    base: String,
    candidates: Vec<(String, String)>,
}

/// 다시 보내기 재료.
#[derive(Clone, Debug)]
enum Resend {
    Chat { question: String, material: Material },
    Task(EditTask),
    /// AI 로 스크립트 만들기(`/script`, 도구 > 스크립트 ▸ AI로 스크립트 만들기...).
    Script(String),
}

/// AI 로 만드는 스크립트 한 건(답 카드 번호에 묶는다): 첫 답이 검사에 걸리면 한 번만 되묻는다(`attempt` 1).
#[derive(Clone, Debug)]
struct ScriptJob {
    request: String,
    attempt: u8,
    /// 검사를 지난 초안(답이 끝난 뒤). [미리 보기·저장]으로 연다 — 자동 저장·실행 없음.
    draft: Option<md_studio_scripts::author::Draft>,
}

struct Item {
    kind: ItemKind,
    /// 질문 카드 헤더 이름(작업 이름, 없으면 '질문').
    title: Option<String>,
    text: String,
    view: Entity<TextViewState>,
    error: Option<String>,
    /// 끝까지 오지 않은 답(오류·중지·잘림).
    partial: bool,
    /// 답한 모델. 지금 답 카드 헤더에 보이지 않는다(값만 채운다).
    #[allow(dead_code)]
    model: Option<String>,
    /// 보낸 시각(hh:mm).
    time: Option<String>,
    /// 함께 보낸 자료 한 줄(질문 카드).
    note: Option<String>,
    agent: bool,
    resend: Option<Resend>,
    target: Option<EditTarget>,
    /// 자유 대화 차례인가(다음 요청 기록에 붙인다).
    chat: bool,
    /// 대화 저장용 자료 이름.
    attached: Option<String>,
}

/// 슬래시 항목이 하는 일.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SlashAction {
    Task(EditTask),
    NewChat,
    Settings,
    Save,
    List,
    Agent,
    Material(Material),
    /// 다음 보내기를 '스크립트 만들기'로.
    Script,
}

/// 슬래시 표 한 줄: (문구 접두 `aichat-slash-<id>`의 id, 동작). 목록 순서: 작업 → 자료 → 관리.
const SLASH: [(&str, SlashAction); 19] = [
    ("summarize", SlashAction::Task(EditTask::Summarize)),
    ("proofread", SlashAction::Task(EditTask::Proofread)),
    ("polish", SlashAction::Task(EditTask::Polish)),
    ("translate_en", SlashAction::Task(EditTask::TranslateEn)),
    ("translate_ko", SlashAction::Task(EditTask::TranslateKo)),
    ("simplify", SlashAction::Task(EditTask::Simplify)),
    ("title", SlashAction::Task(EditTask::Title)),
    ("structure", SlashAction::Task(EditTask::Structure)),
    ("improve", SlashAction::Task(EditTask::Improve)),
    ("links", SlashAction::Task(EditTask::LinkSuggest)),
    ("script", SlashAction::Script),
    ("nodoc", SlashAction::Material(Material::None)),
    ("selection", SlashAction::Material(Material::Selection)),
    ("doc", SlashAction::Material(Material::Document)),
    ("docs", SlashAction::Material(Material::OpenDocs)),
    ("agent", SlashAction::Agent),
    ("newchat", SlashAction::NewChat),
    ("save", SlashAction::Save),
    ("settings", SlashAction::Settings),
];

#[derive(Clone, Debug)]
struct SlashItem {
    name: String,
    aliases: Vec<String>,
    desc: String,
    action: SlashAction,
}

/// [/] 단추의 글이자 명령 목록을 여는 글자.
const SLASH_LABEL: &str = "/";

/// 문서에서 타자를 치는 동안 자료 칩을 다시 그리기까지 기다리는 시간.
const CHIP_DEBOUNCE: Duration = Duration::from_millis(300);

/// 즐겨찾기 개수 한도.
const FAVORITES_MAX: usize = 50;

fn slash_items() -> Vec<SlashItem> {
    let mut v: Vec<SlashItem> = SLASH
        .iter()
        // 스크립트 기능을 막아 둔 동안은 `/script` 도 뺀다
        .filter(|(_, action)| crate::ext::SCRIPTS_ENABLED || !matches!(action, SlashAction::Script))
        .map(|(id, action)| {
            let names = t!(&format!("aichat.slash.{id}"));
            let mut it = names.split_whitespace().map(str::to_string);
            let name = it.next().unwrap_or_else(|| id.to_string());
            SlashItem { name, aliases: it.collect(), desc: t!(&format!("aichat.slash.{id}_desc")), action: *action }
        })
        .collect();
    v.push(SlashItem { name: t!("aichat.slash.list"), aliases: vec!["list".into()], desc: t!("aichat.slash.list_desc"), action: SlashAction::List });
    v
}

/// `/script 할 일` 이면 `Some(할 일)`(빈 글이면 '스크립트 만들기'만 켠다). 이름은 `script` 와 문구 카탈로그의 이름·별칭.
fn script_command_rest(text: &str) -> Option<String> {
    let body = text.strip_prefix('/')?;
    let (word, rest) = body.split_once(char::is_whitespace).unwrap_or((body, ""));
    let names = t!("aichat.slash.script");
    let known = word.eq_ignore_ascii_case("script") || names.split_whitespace().any(|n| n.eq_ignore_ascii_case(word));
    known.then(|| rest.trim().to_string())
}

pub(crate) struct ChatPanel {
    input: Entity<TextareaState>,
    items: Vec<Item>,
    material: Material,
    /// 기록에 든 대화면 그 id(대화 기록 `ai-chat-history.db`): 답이 끝날 때마다 같은 대화에 덧쓴다.
    conv: Option<i64>,
    running: Option<(CancellationToken, Task<()>)>,
    /// '에이전트 모드'(CLI·API 제공자 모두, 설정 `[ai.agent] enabled`).
    agent_on: bool,
    agent: Option<crate::ext::ai_agent::AgentRun>,
    _tick: Option<Task<()>>,
    /// 대화 목록(가상화 — 보이는 카드만 만든다). 맨 아래에 있으면 새 글을 따라간다(`lumi_ai_ui::chat::messages_list`).
    list: ListState,
    // 작성부
    composer: ComposerState,
    // 입력 기록·슬래시
    sent_inputs: Vec<String>,
    hist_ix: Option<usize>,
    hist_draft: String,
    hist_moved: bool,
    slash_sel: usize,
    slash_closed: bool,
    slash_scroll: ScrollHandle,
    /// 지켜보는 편집기(선택이 바뀌면 자료 칩을 다시 그린다).
    watched: Option<(EntityId, Subscription)>,
    /// 자료 칩에 마지막으로 반영한 값과, 다시 그리기를 미루는 작업(`watch_editor`).
    chip_seen: Option<(Material, std::ops::Range<usize>, usize, usize)>,
    chip_task: Option<Task<()>>,
    lang: lumi_i18n::LanguageWatch,
    /// 다음 보내기가 '스크립트 만들기'인가(`/script`·메뉴로 켬, 칩 ×·보낸 뒤 끔).
    script_mode: bool,
    /// 답 카드 번호 → 스크립트 만들기 한 건.
    scripts: std::collections::HashMap<usize, ScriptJob>,
    /// 에이전트 답마다 쓴 도구 요약(답 카드 아래 한 줄 — 끝난 뒤에도 남는다, 2026-11-10). 키 = 답 카드 번호.
    tool_notes: std::collections::HashMap<usize, (String, String)>,
    _subs: Vec<Subscription>,
}

pub(crate) struct ChatHandle(pub WeakEntity<ChatPanel>);
impl Global for ChatHandle {}

pub(crate) fn chat_panel(cx: &App) -> Option<Entity<ChatPanel>> {
    cx.try_global::<ChatHandle>().and_then(|h| h.0.upgrade())
}

/// 데이터 폴더 `ai/composer.json`(입력란 수동 높이, 형식은 SQLStudio 와 같다).
fn composer_path() -> Option<std::path::PathBuf> {
    crate::data_dir().map(|d| d.join("ai").join("composer.json"))
}

fn now_hm() -> String {
    chrono::Local::now().format("%H:%M").to_string()
}

impl ChatPanel {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx).auto_grow(composer::AUTO_MIN_ROWS, composer::AUTO_MAX_ROWS).submit_on_enter(true).placeholder(t!("ai.chat.placeholder"))
        });
        let subs = vec![cx.subscribe_in(&input, window, |this: &mut Self, _, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { shift: false, .. } => this.send(window, cx),
            InputEvent::Change => {
                this.slash_closed = false;
                this.slash_sel = 0;
                if !std::mem::take(&mut this.hist_moved) {
                    this.hist_ix = None;
                }
                cx.notify();
            }
            _ => {}
        })];
        let agent_on = ai_providers::settings(cx).agent.enabled;
        cx.set_global(ChatHandle(cx.entity().downgrade()));
        Self {
            input,
            items: Vec::new(),
            material: Material::None,
            conv: None,
            running: None,
            agent_on,
            agent: None,
            _tick: None,
            list: lumi_ai_ui::chat::messages_state(cx),
            composer: ComposerState::new(composer_path(), cx),
            sent_inputs: Vec::new(),
            hist_ix: None,
            hist_draft: String::new(),
            hist_moved: false,
            slash_sel: 0,
            slash_closed: false,
            slash_scroll: ScrollHandle::new(),
            watched: None,
            chip_seen: None,
            chip_task: None,
            lang: lumi_i18n::LanguageWatch::new(),
            script_mode: false,
            scripts: std::collections::HashMap::new(),
            tool_notes: std::collections::HashMap::new(),
            _subs: subs,
        }
    }

    fn agent_possible(_cx: &App) -> bool {
        // CLI 는 MCP 다리로, HTTP 제공자는 앱 안 도구 왕복으로(`ai_agent::start_http`) — 늘 된다
        true
    }

    /// 표시용 모델 이름 `제품 - 모델`(예: `Claude - claude-sonnet-4-5`): 회사 이름은 빼서 머리 줄을 짧게(2026-11-20 사용자 지시).
    /// 모델을 정하지 않은 CLI 는 제품 이름만(「CLI 기본 모델」은 무엇인지 알려 주지 않는다).
    fn model_label(work: Work, cx: &App) -> String {
        let r = ai_providers::settings(cx).resolve(work);
        let name = short_product(r.preset);
        if r.model.trim().is_empty() { name.to_string() } else { format!("{name} - {}", r.model.trim()) }
    }

    /// 지금까지의 자유 대화(끝난 답만)를 요청 메시지로.
    fn history(&self) -> Vec<Message> {
        let mut out = Vec::new();
        for pair in self.items.windows(2) {
            let (q, a) = (&pair[0], &pair[1]);
            if q.kind == ItemKind::User && q.chat && a.kind == ItemKind::Assistant && a.error.is_none() && !a.partial && !a.text.is_empty() {
                out.push(Message::user(q.text.clone()));
                out.push(Message::assistant(a.text.clone()));
            }
        }
        out
    }

    // ── 자료 ──

    /// 자료 칩에 보일 고른 글 (줄, 글자).
    /// 문서 글을 복사하지 않고 센다(그릴 때마다 불린다).
    fn selection_info(cx: &App) -> Option<(usize, usize)> {
        let e = editor_ops::active_editor(cx)?;
        let e = e.read(cx);
        let r = e.selected_range();
        if r.is_empty() || r.end > e.text().len() {
            return None;
        }
        let s = e.text().slice(r);
        let (mut chars, mut breaks, mut blank, mut last) = (0usize, 0usize, true, ' ');
        for c in s.chars() {
            chars += 1;
            breaks += usize::from(c == '\n');
            blank &= c.is_whitespace();
            last = c;
        }
        // 줄 수: 줄바꿈 수 + 1(줄바꿈으로 끝나면 그 뒤 빈 줄은 세지 않는다)
        (!blank).then(|| ((breaks + usize::from(last != '\n')).max(1), chars))
    }

    /// 자료 칩의 글이 달라질 수 있는 것만 모은 값(싸다 — 길이만 본다): (자료, 고른 범위, 문서 바이트 수, 탭 수).
    fn chip_key(&self, cx: &App) -> (Material, std::ops::Range<usize>, usize, usize) {
        let (sel, chars) = editor_ops::active_editor(cx).map(|e| (e.read(cx).selected_range(), e.read(cx).text().len())).unwrap_or((0..0, 0));
        let tabs = crate::area::AreaHandle::get(cx).map(|a| a.read(cx).tabs().len()).unwrap_or(0);
        match self.material {
            Material::None => (Material::None, 0..0, 0, 0),
            Material::Selection => (Material::Selection, sel, 0, 0),
            Material::Document => (Material::Document, 0..0, chars, 0),
            Material::OpenDocs => (Material::OpenDocs, 0..0, 0, tabs),
        }
    }

    /// 지금 자료 고르기로 보낼 (이름, 글) 목록. 고른 글을 골랐는데 선택이 없으면 빈 목록.
    fn gather(material: Material, cx: &App) -> Vec<(String, String)> {
        let doc_name = || editor_ops::path(cx).and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_else(|| t!("doc.untitled"));
        match material {
            Material::None => Vec::new(),
            Material::Selection => editor_ops::selected_text(cx).filter(|s| !s.trim().is_empty()).map(|s| vec![(t!("aichat.material.selection_name", name = doc_name()), s)]).unwrap_or_default(),
            Material::Document => editor_ops::text(cx).map(|t| vec![(doc_name(), t)]).unwrap_or_default(),
            Material::OpenDocs => crate::ext::mcp_ui::snapshot(cx).into_iter().map(|d| (d.title, d.text)).collect(),
        }
    }

    fn material_label(&self, cx: &App) -> (String, bool) {
        match self.material {
            Material::None => (t!("aichat.material.none"), false),
            Material::Selection => match Self::selection_info(cx) {
                Some((lines, chars)) => (t!("aichat.material.selection", lines = lines as i64, chars = chars as i64), false),
                None => (t!("aichat.material.selection_empty"), true),
            },
            Material::Document => {
                let chars = editor_ops::active_editor(cx).map(|e| e.read(cx).text().chars().count()).unwrap_or(0);
                (t!("aichat.material.document", chars = chars as i64), false)
            }
            Material::OpenDocs => {
                let n = crate::area::AreaHandle::get(cx).map(|a| a.read(cx).tabs().len()).unwrap_or(0);
                (t!("aichat.material.open_docs", count = n as i64), n == 0)
            }
        }
    }

    fn set_material(&mut self, m: Material, cx: &mut Context<Self>) {
        self.material = m;
        cx.notify();
    }

    /// 지금 편집기를 지켜본다(선택·글자 수가 바뀌면 칩을 다시 그린다).
    ///
    /// 편집기는 글자 하나·캐럿 이동마다 알린다. 그때마다 이 창을 다시 그리면 대화 전체를 다시 배치한다(2026-11-11 검토:
    /// 대화 40쌍에서 글자 하나에 1.6초). 그래서 **칩에 보일 값이 달라졌을 때만**, 그것도 입력이 잠깐 멎은 뒤에 한 번 그린다.
    fn watch_editor(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = editor_ops::active_editor(cx) else {
            self.watched = None;
            return;
        };
        if self.watched.as_ref().is_some_and(|(id, _)| *id == editor.entity_id()) {
            return;
        }
        let sub = cx.observe(&editor, |this, _, cx| {
            let key = this.chip_key(cx);
            if this.chip_seen.as_ref() == Some(&key) {
                return;
            }
            this.chip_seen = Some(key);
            this.chip_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(CHIP_DEBOUNCE).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            }));
        });
        self.chip_seen = Some(self.chip_key(cx));
        self.watched = Some((editor.entity_id(), sub));
    }

    // ── 보내기 ──

    /// 입력란 글로 자유 대화.
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.running.is_some() {
            return;
        }
        let question = self.input.read(cx).value().trim().to_string();
        if question.is_empty() {
            return;
        }
        // `/script 할 일`(또는 그 문구 이름) 꼴로 바로 써도 스크립트 만들기
        if let Some(rest) = script_command_rest(&question) {
            if rest.is_empty() {
                self.set_script_mode(true, window, cx);
                self.input.update(cx, |s, cx| s.set_value("", window, cx));
                return;
            }
            self.ask_script(rest, window, cx);
            return;
        }
        if self.script_mode {
            self.ask_script(question, window, cx);
            return;
        }
        let material = self.material;
        self.ask(question, material, window, cx);
    }

    /// '스크립트 만들기' 켜기·끄기(켜면 입력란에 초점).
    pub(crate) fn set_script_mode(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.script_mode = on;
        if on {
            self.input.update(cx, |s, cx| s.focus(window, cx));
        }
        cx.notify();
    }

    /// '스크립트 만들기'를 켜고 요청 칸을 이 글로 채운다(「새 플러그인」 대화상자의 [AI로 만들기] — 보내지는 않는다).
    pub(crate) fn set_script_request(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |s, cx| s.set_value(text, window, cx));
        self.set_script_mode(true, window, cx);
    }

    /// AI 로 스크립트 만들기: 요청 글만 보낸다(문서 글은 보내지 않는다).
    fn ask_script(&mut self, request: String, window: &mut Window, cx: &mut Context<Self>) {
        let weak = cx.weak_entity();
        window.defer(cx, move |window, cx| {
            ai_providers::with_consent(Work::Chat, window, cx, move |window, cx| {
                let _ = weak.update(cx, |p, cx| p.dispatch_script(request, window, cx));
            });
        });
    }

    fn dispatch_script(&mut self, request: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.running.is_some() {
            return;
        }
        use md_studio_scripts::author;
        let req = Request {
            system: lumi_ai::guard_system(author::SYSTEM),
            messages: vec![Message::user(author::user_message(&request))],
            tools: Vec::new(),
            max_tokens: None,
        };
        self.input.update(cx, |s, cx| s.set_value("", window, cx));
        self.script_mode = false;
        let title = t!("aichat.script.title");
        let user = Item {
            kind: ItemKind::User,
            title: Some(title),
            text: request.clone(),
            view: cx.new(|cx| TextViewState::markdown(&request, cx)),
            error: None,
            partial: false,
            model: None,
            time: Some(now_hm()),
            note: Some(t!("aichat.script.note")),
            agent: false,
            resend: Some(Resend::Script(request.clone())),
            target: None,
            chat: false,
            attached: None,
        };
        self.dispatch(user, req, Work::Chat, None, None, cx);
        self.scripts.insert(self.items.len() - 1, ScriptJob { request, attempt: 0, draft: None });
    }

    /// 첫 답이 검사에 걸렸을 때 한 번 되묻는다(같은 대화: 요청 → 그 답 → 고칠 점).
    fn retry_script(&mut self, request: String, answer: String, error: String, cx: &mut Context<Self>) {
        use md_studio_scripts::author;
        let req = Request {
            system: lumi_ai::guard_system(author::SYSTEM),
            messages: vec![Message::user(author::user_message(&request)), Message::assistant(answer), Message::user(author::fix_message(&error))],
            tools: Vec::new(),
            max_tokens: None,
        };
        let title = t!("aichat.script.retry_title");
        let note = t!("aichat.script.retry_note", error = error.chars().take(300).collect::<String>());
        let user = Item {
            kind: ItemKind::User,
            title: Some(title.clone()),
            text: note.clone(),
            view: cx.new(|cx| TextViewState::markdown(&note, cx)),
            error: None,
            partial: false,
            model: None,
            time: Some(now_hm()),
            note: None,
            agent: false,
            resend: None,
            target: None,
            chat: false,
            attached: None,
        };
        self.dispatch(user, req, Work::Chat, None, None, cx);
        self.scripts.insert(self.items.len() - 1, ScriptJob { request, attempt: 1, draft: None });
    }

    /// 답이 끝난 스크립트 만들기: 풀고 검사한다. 걸리면 처음 한 번만 되묻는다.
    fn check_script_answer(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(job) = self.scripts.get(&ix).cloned() else { return };
        let Some(text) = self.items.get(ix).map(|i| i.text.clone()) else { return };
        match md_studio_scripts::author::parse_answer(&text) {
            Ok(d) => {
                if let Some(j) = self.scripts.get_mut(&ix) {
                    j.draft = Some(d);
                }
            }
            Err(e) if job.attempt == 0 => self.retry_script(job.request, text, e, cx),
            Err(e) => {
                if let Some(item) = self.items.get_mut(ix) {
                    item.error = Some(t!("aichat.script.check_failed", error = e));
                }
            }
        }
    }

    fn ask(&mut self, question: String, material: Material, window: &mut Window, cx: &mut Context<Self>) {
        let docs = Self::gather(material, cx);
        if material == Material::Selection && docs.is_empty() {
            window.push_notification(Notification::info(t!("ai.need_selection")), cx);
            return;
        }
        let preset = ai_providers::settings(cx).resolve(Work::Chat).preset;
        let agent = self.agent_on;
        let weak = cx.weak_entity();
        // CLI 전송 고지 → (에이전트 모드면) 권한 카드 → 세션 열기 → 보내기. 대화상자는 이 패널 갱신 밖에서 연다.
        window.defer(cx, move |window, cx| {
            ai_providers::with_consent(Work::Chat, window, cx, move |window, cx| {
                if !agent {
                    let _ = weak.update(cx, |p, cx| p.dispatch_chat(question, material, docs, None, window, cx));
                    return;
                }
                crate::ext::ai_agent::ask_permission(preset, window, cx, move |all_docs, window, cx| {
                    // HTTP 제공자: 서버 없이 앱 안에서 도구를 돌린다(같은 세션 규칙)
                    if !preset.is_cli() {
                        match crate::ext::ai_agent::start_http(all_docs, preset, cx) {
                            Ok((run, handler, note)) => {
                                let agent = crate::ext::ai_agent::AgentStart::Http(run, handler, note);
                                let _ = weak.update(cx, |p, cx| p.dispatch_chat(question, material, docs, Some(agent), window, cx));
                            }
                            Err(e) => window.push_notification(Notification::error(e), cx),
                        }
                        return;
                    }
                    let start = crate::ext::ai_agent::start(all_docs, preset, cx);
                    cx.spawn(async move |cx| {
                        let r = start.await;
                        let _ = cx.update(|cx| {
                            crate::with_window(cx, move |window, cx| match r {
                                Ok((run, parts)) => {
                                    let agent = crate::ext::ai_agent::AgentStart::Cli(run, parts);
                                    let _ = weak.update(cx, |p, cx| p.dispatch_chat(question, material, docs, Some(agent), window, cx));
                                }
                                Err(e) => window.push_notification(Notification::error(e), cx),
                            })
                        });
                    })
                    .detach();
                });
            });
        });
    }

    fn dispatch_chat(
        &mut self,
        question: String,
        material: Material,
        docs: Vec<(String, String)>,
        agent: Option<crate::ext::ai_agent::AgentStart>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.running.is_some() {
            return;
        }
        let pairs: Vec<(&str, &str)> = docs.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
        let content = prompt::chat_message_docs(&question, &pairs);
        let mut messages = self.history();
        messages.push(Message::user(content));
        let req = Request { system: lumi_ai::guard_system(prompt::CHAT_SYSTEM), messages, tools: Vec::new(), max_tokens: None };
        self.input.update(cx, |s, cx| s.set_value("", window, cx));
        if self.sent_inputs.last() != Some(&question) {
            self.sent_inputs.push(question.clone());
        }
        self.hist_ix = None;
        let note = match docs.len() {
            0 => None,
            1 => Some(t!("ai.chat.attached", name = docs[0].0.clone())),
            n => Some(t!("aichat.material.sent_docs", count = n as i64)),
        };
        let attached = (!docs.is_empty()).then(|| docs.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", "));
        let is_agent = agent.is_some();
        let user = Item {
            kind: ItemKind::User,
            title: None,
            text: question.clone(),
            view: cx.new(|cx| TextViewState::markdown(&question, cx)),
            error: None,
            partial: false,
            model: None,
            time: Some(now_hm()),
            note,
            agent: is_agent,
            resend: Some(Resend::Chat { question, material }),
            target: None,
            chat: true,
            attached,
        };
        self.dispatch(user, req, Work::Chat, agent, None, cx);
    }

    /// 편집 작업(요약·교정 등)을 패널에서: 고른 글(없으면 작업 규칙대로 문서 전체)을 보내고 답을 카드로 받는다.
    fn run_task(&mut self, task: EditTask, window: &mut Window, cx: &mut Context<Self>) {
        if self.running.is_some() {
            return;
        }
        let (Some(text), Some(sel)) = (editor_ops::text(cx), editor_ops::selected_range(cx)) else {
            window.push_notification(Notification::info(t!("ai.need_selection")), cx);
            return;
        };
        let Some((material, range)) = ai_ui::edit_target(task, &text, sel) else {
            let key = if task.whole_doc_ok() { "aiprov.need_doc" } else { "ai.need_selection" };
            window.push_notification(Notification::info(t!(key)), cx);
            return;
        };
        let candidates = if task == EditTask::LinkSuggest { ai_ui::link_candidates(cx) } else { Vec::new() };
        if task == EditTask::LinkSuggest && candidates.is_empty() {
            window.push_notification(Notification::info(t!("aiprov.links.no_candidates")), cx);
            return;
        }
        let target = EditTarget { task, range, selection: material, base: text, candidates };
        let weak = cx.weak_entity();
        window.defer(cx, move |window, cx| {
            ai_providers::with_consent(Work::Edit, window, cx, move |_, cx| {
                let _ = weak.update(cx, |p, cx| p.dispatch_task(target, cx));
            });
        });
    }

    fn dispatch_task(&mut self, target: EditTarget, cx: &mut Context<Self>) {
        if self.running.is_some() {
            return;
        }
        let task = target.task;
        let (system, user_text) =
            if task == EditTask::LinkSuggest { prompt::link_request(&target.selection, &target.candidates) } else { prompt::edit_request(task, &target.selection) };
        let req = Request { system: lumi_ai::guard_system(&system), messages: vec![Message::user(user_text)], tools: Vec::new(), max_tokens: None };
        let whole = target.range.start == 0 && target.range.end >= target.base.len() || task.always_whole_doc();
        let lines = target.selection.lines().count().max(1);
        let chars = target.selection.chars().count();
        let note = if whole { t!("aichat.task.whole_doc", chars = chars as i64) } else { t!("aichat.material.selection", lines = lines as i64, chars = chars as i64) };
        let title = task_title(task);
        let user = Item {
            kind: ItemKind::User,
            title: Some(title.clone()),
            text: title.clone(),
            view: cx.new(|cx| TextViewState::markdown(&note, cx)),
            error: None,
            partial: false,
            model: None,
            time: Some(now_hm()),
            note: None,
            agent: false,
            resend: Some(Resend::Task(task)),
            target: None,
            chat: false,
            attached: None,
        };
        self.dispatch(user, req, Work::Edit, None, Some(target), cx);
    }

    /// 실제로 보낸다(고지·권한 확인 뒤): 질문 카드 + 빈 답 카드를 붙이고 스트리밍.
    fn dispatch(
        &mut self,
        user: Item,
        req: Request,
        work: Work,
        agent: Option<crate::ext::ai_agent::AgentStart>,
        target: Option<EditTarget>,
        cx: &mut Context<Self>,
    ) {
        let is_agent = agent.is_some();
        self.items.push(user);
        self.items.push(Item {
            kind: ItemKind::Assistant,
            title: None,
            text: String::new(),
            view: cx.new(|cx| TextViewState::markdown("", cx)),
            error: None,
            partial: true,
            model: Some(Self::model_label(work, cx)),
            time: None,
            note: None,
            agent: is_agent,
            resend: None,
            target,
            chat: false,
            attached: None,
        });
        let ix = self.items.len() - 1;
        let (run, parts, http) = match agent {
            Some(crate::ext::ai_agent::AgentStart::Cli(r, p)) => (Some(r), Some(p), None),
            Some(crate::ext::ai_agent::AgentStart::Http(r, h, note)) => (Some(r), None, Some((h, note))),
            None => (None, None, None),
        };
        let make = ai_providers::build(work, parts, cx);
        self.agent = run;
        if self.agent.is_some() {
            self._tick = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_millis(500)).await;
                    let live = this.update(cx, |p, cx| {
                        cx.notify();
                        p.agent.is_some()
                    });
                    if !matches!(live, Ok(true)) {
                        break;
                    }
                }
            }));
        }
        lumi_ai_ui::chat::follow_messages(&self.list);
        let cancel = CancellationToken::new();
        let weak = cx.weak_entity();
        let on_text = move |p: &mut ChatPanel, t: String, cx: &mut Context<ChatPanel>| {
            if let Some(item) = p.items.get_mut(ix) {
                item.text.push_str(&t);
                item.view.update(cx, |s, cx| s.push_str(&t, cx));
            }
            cx.notify();
        };
        let on_done = move |p: &mut ChatPanel, result, cx: &mut Context<ChatPanel>| p.finish(ix, result, cx);
        // HTTP 에이전트 모드면 도구 왕복 대화, 아니면 스트리밍 한 번
        let job = match http {
            Some((handler, note)) => crate::ext::ai_agent::run_converse(make, req, handler, note, cancel.clone(), weak, cx, on_text, on_done),
            None => ai_ui::run_stream(make, req, cancel.clone(), weak, cx, on_text, on_done),
        };
        self.running = Some((cancel, job));
        cx.notify();
    }

    fn finish(&mut self, ix: usize, result: Result<(), String>, cx: &mut Context<Self>) {
        self.running = None;
        self.end_agent(cx);
        if let Some(item) = self.items.get_mut(ix) {
            match result {
                Ok(()) => {
                    item.partial = false;
                    // 링크 제안: 후보 밖 경로를 버린 목록만 남긴다
                    if let Some(t) = item.target.as_ref().filter(|t| t.task == EditTask::LinkSuggest) {
                        let (kept, n) = prompt::filter_link_suggestions(&item.text, &t.candidates);
                        if n == 0 {
                            item.error = Some(t!("aiprov.links.none"));
                        }
                        item.text = kept.clone();
                        item.view.update(cx, |s, cx| s.set_text(&kept, cx));
                    }
                }
                Err(e) => item.error = Some(e),
            }
        }
        if self.items.get(ix).is_some_and(|i| !i.partial && i.error.is_none()) && self.scripts.contains_key(&ix) {
            self.check_script_answer(ix, cx);
        }
        // 원본은 답마다 대화 기록에 쌓았다(`SaveTurn`) — 설정 「대화 기록 저장」을 끄면 [저장]을 누른 대화만 이어 쓴다
        if self.conv.is_some() || crate::ext::ext_prefs::ext(cx).ai.chat_history.save {
            let _ = self.save_conv(cx);
        }
        cx.notify();
    }

    /// 다시 보내기(질문 카드 헤더).
    fn resend(&mut self, r: Resend, window: &mut Window, cx: &mut Context<Self>) {
        match r {
            Resend::Chat { question, material } => self.ask(question, material, window, cx),
            Resend::Task(task) => self.run_task(task, window, cx),
            Resend::Script(request) => self.ask_script(request, window, cx),
        }
    }

    fn end_agent(&mut self, cx: &mut App) {
        if let Some(run) = self.agent.take() {
            // 이 대화에서 쓴 도구를 마지막 에이전트 답 카드에 적어 둔다(도구 이름·성공 여부만 — 값·인자는 없다)
            if let (Some(note), Some(ix)) = (crate::ext::ai_agent::tools_summary(&run.session), self.items.iter().rposition(|it| it.agent && it.kind == ItemKind::Assistant)) {
                self.tool_notes.insert(ix, note);
            }
            // 모아 검토: 쌓인 편집 제안을 한 창에서 고른다(답이 끝났든 멈췄든 — 실제 문서는 아직 그대로다)
            let proposals = run.take_proposals();
            run.end();
            if !proposals.is_empty() {
                cx.defer(move |cx| crate::with_window(cx, move |window, cx| crate::ext::ai_review::review(proposals, window, cx)));
            }
        }
        self._tick = None;
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        if let Some((c, _)) = &self.running {
            c.cancel();
        }
        self.end_agent(cx);
        cx.notify();
    }

    fn new_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel(cx);
        self.running = None;
        self.items.clear();
        self.scripts.clear();
        self.tool_notes.clear();
        self.conv = None;
        lumi_ai_ui::chat::follow_messages(&self.list);
        self.input.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    fn set_agent(&mut self, on: bool, cx: &mut Context<Self>) {
        crate::ext::ext_prefs::update_ext(cx, move |e| e.ai.agent.enabled = on);
        self.agent_on = on;
        cx.notify();
    }

    // ── 대화 저장 ──

    /// 지금 대화를 대화 기록에 저장한다(문서 글은 넣지 않는다 — 질문·답과 붙인 자료 이름만). 범위는 대화를 처음 저장할 때의
    /// 활성 문서 경로(원본 `ChatGetHistoryScope`).
    fn save_conv(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        use md_studio_ai::history;
        let turns: Vec<history::SavedTurn> = self
            .items
            .windows(2)
            .filter(|w| w[0].kind == ItemKind::User && w[1].kind == ItemKind::Assistant && w[1].error.is_none() && !w[1].partial && !w[1].text.is_empty())
            .map(|w| history::SavedTurn { user: w[0].text.clone(), attached: w[0].attached.clone(), answer: w[1].text.clone() })
            .collect();
        if turns.is_empty() {
            return Err(t!("aichat.nothing"));
        }
        let title = history::title_from(&turns[0].user);
        let model = crate::ext::ext_prefs::ext(cx).ai.resolve(Work::Chat).model;
        let mut store = open_store(cx)?;
        let id = match self.conv {
            // 다른 곳(목록 창)에서 지웠으면 새 대화로 다시 만든다
            Some(id) if store.load(id).is_ok() => id,
            _ => store.create(&history_scope(cx), &title, &model)?,
        };
        store.save_turns(id, &title, &model, &turns)?;
        self.conv = Some(id);
        Ok(())
    }

    fn load_conv(&mut self, id: i64, cx: &mut Context<Self>) -> Result<(), String> {
        if self.running.is_some() {
            return Err(t!("aichat.busy"));
        }
        let c = open_store(cx)?.load(id)?;
        self.items.clear();
        self.scripts.clear();
        self.tool_notes.clear();
        for turn in c.turns {
            let note = turn.attached.as_ref().map(|n| t!("ai.chat.attached", name = n.clone()));
            let (q, a) = (turn.user.clone(), turn.answer.clone());
            self.items.push(Item {
                kind: ItemKind::User,
                title: None,
                view: cx.new(|cx| TextViewState::markdown(&q, cx)),
                text: turn.user,
                error: None,
                partial: false,
                model: None,
                time: None,
                note,
                agent: false,
                resend: Some(Resend::Chat { question: q, material: Material::None }),
                target: None,
                chat: true,
                attached: turn.attached,
            });
            self.items.push(Item {
                kind: ItemKind::Assistant,
                title: None,
                view: cx.new(|cx| TextViewState::markdown(&a, cx)),
                text: turn.answer,
                error: None,
                partial: false,
                model: (!c.model.is_empty()).then(|| c.model.clone()),
                time: None,
                note: None,
                agent: false,
                resend: None,
                target: None,
                chat: false,
                attached: None,
            });
        }
        self.conv = Some(id);
        lumi_ai_ui::chat::follow_messages(&self.list);
        cx.notify();
        Ok(())
    }

    // ── 그리기 ──

    /// 머리 줄: AI 아이콘 · 모델 ▾ · 새 대화 · 설정(그리기는 공용 `lumi_ai_ui::chat::model_header`).
    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = ai_providers::settings(cx);
        let chat = s.resolve(Work::Chat);
        // 쓸 수 없는 제공자(빈 상태가 [AI 설정]을 보일 때)는 모델 대신 「AI 설정 필요」 — 빈 상태와 같은 판단(`chat_needs_setup`)
        let setup = ai_providers::chat_needs_setup(cx);
        let label = if setup { t!("aichat.model_setup") } else { format!("{}{}", Self::model_label(Work::Chat, cx), if chat.task_override { " •" } else { "" }) };
        let current = s.default_preset();
        let mut entries = Vec::new();
        for (i, p) in AiPreset::EVERY.iter().copied().enumerate() {
            if i == AiPreset::HTTP.len() {
                entries.push(lumi_ai_ui::chat::ModelEntry::Separator);
            }
            entries.push(lumi_ai_ui::chat::ModelEntry::Item(lumi_ai_ui::chat::ModelItem {
                text: p.product().into(),
                tip: None,
                checked: p == current,
                enabled: ai_providers::usable(p, &s, cx),
            }));
        }
        lumi_ai_ui::chat::model_header(
            lumi_ai_ui::chat::ModelHeader {
                header_id: "md-ai-header",
                chip_id: "md-ai-model",
                new_chat_id: "md-ai-new-chat",
                settings_id: "md-ai-settings",
                label,
                tip: if setup {
                    t!("aichat.model_setup_tip")
                } else if chat.task_override {
                    t!("aiprov.quick.override_tip")
                } else {
                    t!("aiprov.quick.tip")
                },
                menu_title: t!("aichat.switch_title"),
                settings_label: t!("action.ai.settings"),
                entries,
            },
            Rc::new(|i, _, cx| {
                let Some(p) = AiPreset::EVERY.get(i).copied() else { return };
                crate::ext::ext_prefs::update_ext(cx, move |e| e.ai.set_default(p));
                cx.refresh_windows();
            }),
            Rc::new(|window, cx| window.dispatch_action(Box::new(ai_ui::AiSettings), cx)),
            cx,
        )
    }

    /// 빈 상태(공용 모양): 아이콘·제목·안내 한 줄. 지금 채팅 제공자를 쓸 수 없다고 알면(설치 안 된 CLI·키 없는 제공자) 안내를 바꾸고
    /// [AI 설정] 버튼을 보인다 — CLI 도 키도 없으면 「CLI 설치 또는 API 키 입력」, 고른 제공자만 못 쓰면 그 이름.
    fn render_empty(&self, cx: &mut Context<Self>) -> AnyElement {
        let setup = ai_providers::chat_needs_setup(cx);
        let hint = if !setup {
            t!("aichat.empty_hint")
        } else if ai_providers::nothing_installed(cx) {
            t!("aichat.empty_setup")
        } else {
            t!("aichat.empty_unusable", name = ai_providers::settings(cx).resolve(Work::Chat).preset.product())
        };
        lumi_ai_ui::chat::empty_state("md-ai-empty", "md-ai-empty-settings", t!("aichat.empty_title"), Some(hint), setup, t!("action.ai.settings"), cx)
    }

    /// 카드 하나: 헤더 줄(고정 높이, 아래 1px 선: 왼쪽 종류·모델, 오른쪽 아이콘 단추) + 본문.
    fn render_item(&self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        #[cfg(test)]
        CARDS_BUILT.with(|c| c.set(c.get() + 1));
        use lumi_ai_ui::message::{self as msg, AnswerCard, UserCard};
        let item = &self.items[ix];
        let muted = cx.theme().muted_foreground;
        let small = lumi_theme::small_font_size(cx);
        let running_here = self.running.is_some() && ix + 1 == self.items.len();
        let body = msg::body_view(&item.view, None, cx);
        let hbtn = |id: String, icon: Lucide, tip: String, cx: &App| msg::icon_button(id, icon, tip, cx);
        let busy = self.running.is_some();
        match item.kind {
            ItemKind::User => {
                let text = item.text.clone();
                let mut buttons: Vec<AnyElement> = vec![
                    hbtn(format!("md-ai-user-copy-{ix}"), Lucide::Copy, t!("aichat.card.copy"), cx)
                        .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(text.clone())))
                        .into_any_element(),
                ];
                if item.chat {
                    let text = item.text.clone();
                    buttons.push(
                        hbtn(format!("md-ai-user-insert-{ix}"), Lucide::TextCursorInput, t!("aichat.card.insert_tip"), cx)
                            .on_click(move |_, window, cx| {
                                editor_ops::replace_selection(&text, None, window, cx);
                            })
                            .into_any_element(),
                    );
                }
                if let Some(r) = item.resend.clone() {
                    buttons.push(
                        hbtn(format!("md-ai-user-resend-{ix}"), Lucide::RotateCw, t!("aichat.card.resend"), cx)
                            .disabled(busy)
                            .on_click(cx.listener(move |this, _, window, cx| this.resend(r.clone(), window, cx)))
                            .into_any_element(),
                    );
                }
                let foot = h_flex()
                    .w_full()
                    .min_w_0()
                    .justify_end()
                    .gap(layout::gap_xs(cx))
                    .text_size(small)
                    .text_color(muted)
                    .when_some(item.note.clone(), |b, n| b.child(div().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(n)))
                    .when_some(item.time.clone(), |b, at| b.child(div().flex_none().child(at)));
                msg::user_card(
                    UserCard {
                        id: format!("md-ai-user-{ix}"),
                        head_id: format!("md-ai-user-head-{ix}"),
                        title: item.title.clone().unwrap_or_else(|| t!("aichat.card.question")),
                        sub: item.agent.then(|| t!("aiagent.turn_badge")),
                        buttons,
                        top_note: None,
                        body: body.into_any_element(),
                        foot: foot.into_any_element(),
                    },
                    cx,
                )
            }
            ItemKind::Assistant => {
                let ready = !item.partial && item.error.is_none() && !item.text.trim().is_empty();
                let mut buttons: Vec<AnyElement> = Vec::new();
                let answer = item.text.clone();
                buttons.push(
                    hbtn(format!("md-ai-ans-insert-{ix}"), Lucide::TextCursorInput, t!("aichat.card.insert_tip"), cx)
                        .disabled(!ready)
                        .on_click({
                            let answer = answer.clone();
                            move |_, window, cx| insert_at_caret(&answer, window, cx)
                        })
                        .into_any_element(),
                );
                let target = item.target.clone();
                let replace_tip = match &target {
                    Some(t) => t!("aichat.card.replace_task_tip", task = task_title(t.task)),
                    None => t!("aichat.card.replace_tip"),
                };
                buttons.push(
                    hbtn(format!("md-ai-ans-replace-{ix}"), Lucide::Replace, replace_tip, cx)
                        .disabled(!ready)
                        .on_click({
                            let answer = answer.clone();
                            move |_, window, cx| open_replace(target.clone(), &answer, window, cx)
                        })
                        .into_any_element(),
                );
                let has_answer = !answer.is_empty();
                buttons.push(
                    hbtn(format!("md-ai-ans-copy-{ix}"), Lucide::Copy, t!("aichat.card.copy_answer"), cx)
                        .disabled(!has_answer)
                        .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(answer.clone())))
                        .into_any_element(),
                );
                // 부적절한 응답 신고(Store 정책 11.16): 지원 페이지만 연다 — 응답은 보내지 않는다(질문 카드에는 없다)
                buttons.push(
                    hbtn(format!("md-ai-ans-report-{ix}"), Lucide::Flag, t!("ai.report"), cx)
                        .disabled(!has_answer)
                        .on_click(|_, window, cx| crate::ext::ai_ui::report_response(window, cx))
                        .into_any_element(),
                );
                let agent_line = (running_here && item.agent).then(|| self.agent.as_ref().map(|run| run.progress())).flatten();
                let mut below: Vec<AnyElement> = Vec::new();
                if running_here {
                    below.push(msg::progress_line(agent_line.unwrap_or_else(|| t!("ai.writing")), cx));
                }
                if !running_here && let Some((line, tip)) = self.tool_notes.get(&ix).cloned() {
                    below.push(msg::meta_line(format!("md-ai-tools-{ix}"), line, tip, cx.theme().muted_foreground).into_any_element());
                }
                if let Some(e) = item.error.clone() {
                    below.push(msg::error_line(e, cx));
                }
                // AI 로 만든 스크립트: 요약 + [미리 보기·저장](자동 저장·실행 없음)
                if let Some(d) = self.scripts.get(&ix).and_then(|j| j.draft.clone()) {
                    below.push(crate::ext::scripts_author::draft_row(ix, d, cx));
                }
                msg::answer_card(
                    AnswerCard {
                        id: format!("md-ai-answer-{ix}"),
                        head_id: format!("md-ai-ans-head-{ix}"),
                        label: t!("aichat.card.answer"),
                        // 답 머리에는 모델·에이전트 이름을 보이지 않는다(2026-11-07 사용자 결정) — 어떤 모델인지는 패널 머리 모델 칩에서 본다
                        sub: None,
                        buttons,
                        body: body.into_any_element(),
                        inside: None,
                        below,
                    },
                    cx,
                )
            }
        }
    }

    /// 작성부 맨 위 자료 칩 줄: [보낼 자료 ▾] + 에이전트 칩.
    fn render_context_chips(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        self.watch_editor(cx);
        let (label, warn) = self.material_label(cx);
        let current = self.material;
        let weak = cx.weak_entity();
        let warn_color = chrome::tone_colors(Tone::Warning, cx).0;
        let agent_chip = self.agent_on && Self::agent_possible(cx);
        h_flex()
            .w_full()
            .min_w_0()
            .gap(layout::gap_sm(cx))
            .items_center()
            .overflow_hidden()
            .debug_selector(|| "md-ai-context-row".into())
            .child(
                chrome::chip("md-ai-material")
                    .debug_selector("md-ai-material")
                    .icon(match current {
                        Material::None => Lucide::FileX,
                        Material::Selection => Lucide::SquareDashed,
                        Material::Document => Lucide::FileText,
                        Material::OpenDocs => Lucide::Files,
                    })
                    .label(label)
                    .dropdown(true)
                    .build(cx)
                    .when(warn, |b| b.text_color(warn_color))
                    .when(current == Material::None, |b| b.opacity(0.75))
                    .tooltip(t!("aichat.material.tip"))
                    .dropdown_menu(move |mut m, _, _| {
                        m = m.label(t!("aichat.material.title"));
                        for mat in Material::ALL {
                            let weak = weak.clone();
                            m = m.item(PopupMenuItem::new(t!(&format!("aichat.material.pick.{}", mat.key()))).checked(mat == current).on_click(move |_, _, cx| {
                                let _ = weak.update(cx, |p, cx| p.set_material(mat, cx));
                            }));
                        }
                        m
                    }),
            )
            .when(self.script_mode, |b| {
                b.child(
                    chrome::chip("md-ai-chip-script")
                        .debug_selector("md-ai-chip-script")
                        .icon(Lucide::SquareTerminal)
                        .label(t!("aichat.script.chip"))
                        .selected(true)
                        .build(cx)
                        .tooltip(t!("aichat.script.chip_tip"))
                        .on_click(cx.listener(|this, _, window, cx| this.set_script_mode(false, window, cx))),
                )
            })
            .when(agent_chip, |b| {
                b.child(
                    chrome::chip("md-ai-chip-agent")
                        .debug_selector("md-ai-chip-agent")
                        .icon(Lucide::Bot)
                        .label(t!("aiagent.toggle"))
                        .build(cx)
                        .text_color(warn_color)
                        .tooltip(t!("aichat.agent_chip_tip"))
                        .on_click(cx.listener(|this, _, _, cx| this.set_agent(false, cx))),
                )
            })
    }

    /// 슬래시 목록: 위쪽 대화 영역 전체를 덮어 보인다(2026-11-11 사용자 결정 — 잠깐 떴다 사라지는 목록이라 자리를 다 쓴다).
    fn render_slash(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let text = self.input.read(cx).value().to_string();
        let (items, shown) = self.slash_view_for(&text)?;
        let sel = self.slash_sel.min(shown.len() - 1);
        let rows: Vec<lumi_ai_ui::chat::SlashRow> = shown
            .iter()
            .map(|ix| {
                let item = &items[*ix];
                lumi_ai_ui::chat::SlashRow { name: item.name.clone().into(), desc: item.desc.clone().into(), enabled: self.slash_enabled(item.action, cx), kbd: None }
            })
            .collect();
        let actions: Vec<SlashAction> = shown.iter().map(|ix| items[*ix].action).collect();
        let (hover_this, pick_this) = (cx.entity().downgrade(), cx.entity().downgrade());
        Some(lumi_ai_ui::chat::slash_cover(
            lumi_ai_ui::chat::SlashIds { list: "md-ai-slash", row: "md-ai-slash-row" },
            rows,
            sel,
            &self.slash_scroll,
            None,
            Rc::new(move |n, cx| {
                let _ = hover_this.update(cx, |this, cx| {
                    if this.slash_sel != n {
                        this.slash_sel = n;
                        cx.notify();
                    }
                });
            }),
            Rc::new(move |n, window, cx| {
                if let Some(action) = actions.get(n).copied() {
                    let _ = pick_this.update(cx, |this, cx| this.run_slash(action, window, cx));
                }
            }),
            cx,
        ))
    }

    /// 작성부: 자료 칩 줄 / 입력란(자동 6줄, 손잡이로 수동 높이) / 도구 줄. 틀(치수 재기·손잡이·입력란 상자)은 `lumi_ai_ui::composer`.
    fn render_composer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.composer.apply_grow(&self.input, cx);
        let running = self.running.is_some();
        let look = self.toolbar_look(cx);
        let icons_only = look != ToolbarLook::Full;
        let has_doc = crate::area::has_docs(cx);
        let task_btn = |task: EditTask, icon: Lucide, cx: &mut Context<Self>| -> Button {
            let title = task_title(task);
            chrome::chip(SharedString::from(format!("md-ai-task-{}", task.key())))
                .debug_selector(format!("md-ai-task-{}", task.key()))
                .icon(icon)
                .when(!icons_only, |c| c.label(title.clone()))
                .build(cx)
                .tooltip(title)
                .disabled(running || !has_doc)
                .on_click(cx.listener(move |this, _, window, cx| this.run_task(task, window, cx)))
        };
        let weak_more = cx.weak_entity();
        let functions = chrome::chip("md-ai-more")
            .debug_selector("md-ai-more")
            .icon(Lucide::WandSparkles)
            .when(!icons_only, |c| c.label(t!("aichat.functions")))
            .dropdown(!icons_only)
            .build(cx)
            .tooltip(t!("aichat.functions_tip"))
            .disabled(running || !has_doc)
            .dropdown_menu(move |mut m, _, _| {
                for task in MORE_TASKS {
                    let weak = weak_more.clone();
                    m = m.item(PopupMenuItem::new(task_title(task)).on_click(move |_, window, cx| {
                        let _ = weak.update(cx, |p, cx| p.run_task(task, window, cx));
                    }));
                }
                m
            });
        let weak_opt = cx.weak_entity();
        let cli = Self::agent_possible(cx);
        let agent_on = self.agent_on;
        let can_save = !running && self.items.iter().any(|i| i.kind == ItemKind::Assistant && !i.partial && i.error.is_none() && !i.text.is_empty());
        let saved = self.conv.is_some();
        let options = chrome::chip("md-ai-options")
            .debug_selector("md-ai-options")
            .icon(Lucide::SlidersHorizontal)
            .when(!icons_only, |c| c.label(t!("aichat.options")))
            .dropdown(true)
            .build(cx)
            .tooltip(t!("aichat.options_tip"))
            .dropdown_menu(move |m, _, _| {
                let (w1, w2, w3) = (weak_opt.clone(), weak_opt.clone(), weak_opt.clone());
                m.label(t!("aichat.options.agent_section"))
                    .item(PopupMenuItem::new(t!("aichat.options.agent")).checked(agent_on && cli).disabled(!cli || running).on_click(move |_, _, cx| {
                        let _ = w1.update(cx, |p, cx| p.set_agent(!agent_on, cx));
                    }))
                    .separator()
                    .label(t!("aichat.options.conv_section"))
                    .item(PopupMenuItem::new(if saved { t!("aichat.saved") } else { t!("aichat.save") }).disabled(!can_save).on_click(move |_, window, cx| {
                        if let Ok(Err(e)) = w2.update(cx, |p, cx| {
                            let r = p.save_conv(cx);
                            cx.notify();
                            r
                        }) {
                            window.push_notification(Notification::error(e), cx);
                        }
                    }))
                    .item(PopupMenuItem::new(format!("{}...", t!("aichat.list"))).on_click(move |_, window, cx| open_chat_list(w3.clone(), window, cx)))
            });
        let send = if running {
            let b = lumi_shell::command_button("ai.cancel").id("md-ai-stop");
            if look == ToolbarLook::Tight { b.into_any_element() } else { b.label(t!("ai.stop")).into_any_element() }
        } else {
            chrome::chip("md-ai-send")
                .debug_selector("md-ai-send")
                .primary()
                .icon(Lucide::SendHorizontal)
                .when(look != ToolbarLook::Tight, |c| c.label(t!("ai.send")))
                .build(cx)
                .tooltip(t!("aichat.send_tip"))
                .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                .into_any_element()
        };
        // 슬래시 목록은 대화 영역을 덮는다(`render`) — 입력란 위 팝업으로는 넘기지 않는다
        let slash: Option<AnyElement> = None;
        // [/] 단추(2026-11-11 사용자 결정): `/` 로 명령 목록을 부를 수 있음을 보이는 자리 — 누르면 입력란에 `/` 를 넣어 목록을 연다
        let slash_btn = chrome::chip("md-ai-slash")
            .debug_selector("md-ai-slash")
            .outline()
            .label(SLASH_LABEL)
            .build(cx)
            .tooltip(t!("aichat.slash_btn_tip"))
            .on_click(cx.listener(|this, _, window, cx| this.open_slash(window, cx)));
        let fav_btn = self.render_favorites(cx);
        let mut tasks = lumi_ai_ui::composer::tools_row(cx).child(slash_btn).child(fav_btn);
        for (task, icon) in TOOLBAR_TASKS {
            tasks = tasks.child(task_btn(task, icon, cx));
        }
        let chips = self.render_context_chips(cx).into_any_element();
        let send_group = lumi_ai_ui::composer::send_row(cx).child(options).child(send);
        lumi_ai_ui::composer::frame::<Self>(
            FrameSpec {
                composer_id: "md-ai-composer",
                toolbar_id: "md-ai-toolbar",
                input_id: "md-ai-input",
                resize_id: "md-ai-composer-resize",
                input_context: INPUT_CONTEXT,
                input_label: t!("ai.chat.placeholder"),
                resize_label: t!("aichat.resize"),
                resize_tip: t!("aichat.resize_tip"),
            },
            |this| &mut this.composer,
            &self.composer,
            &self.input,
            chips,
            tasks.child(functions),
            send_group,
            slash,
            |d, cx| {
                d.on_action(cx.listener(|this, _: &InputPrev, window, cx| this.on_input_move(true, window, cx)))
                    .on_action(cx.listener(|this, _: &InputNext, window, cx| this.on_input_move(false, window, cx)))
                    .on_action(cx.listener(|this, _: &InputAccept, window, cx| this.on_input_accept(window, cx)))
                    .on_action(cx.listener(|this, _: &InputClose, _, cx| this.on_input_close(cx)))
            },
            window,
            cx,
        )
    }

    // ── 시험용 ──

    #[cfg(test)]
    pub(crate) fn push_chat_for_test(&mut self, question: &str, answer: &str, cx: &mut Context<Self>) {
        for (kind, text) in [(ItemKind::User, question), (ItemKind::Assistant, answer)] {
            self.items.push(Item {
                kind,
                title: None,
                text: text.to_string(),
                view: cx.new(|cx| TextViewState::markdown(text, cx)),
                error: None,
                partial: false,
                model: (kind == ItemKind::Assistant).then(|| "test-model".to_string()),
                time: None,
                note: None,
                agent: false,
                resend: (kind == ItemKind::User).then(|| Resend::Chat { question: question.to_string(), material: Material::None }),
                target: None,
                chat: kind == ItemKind::User,
                attached: None,
            });
        }
        cx.notify();
    }

    /// 스크립트 만들기 답이 들어온 것처럼(요청 → 답 → `finish`). 망 없이 검사·되묻기·미리 보기 길을 시험한다.
    #[cfg(test)]
    pub(crate) fn push_script_answer_for_test(&mut self, request: &str, answer: &str, attempt: u8, cx: &mut Context<Self>) {
        self.push_chat_for_test(request, answer, cx);
        let ix = self.items.len() - 1;
        self.items[ix].partial = false;
        self.scripts.insert(ix, ScriptJob { request: request.to_string(), attempt, draft: None });
        self.finish(ix, Ok(()), cx);
    }

    #[cfg(test)]
    pub(crate) fn script_state_for_test(&self) -> (bool, Option<md_studio_scripts::author::Draft>, Vec<Option<String>>, usize) {
        let last = self.items.len().saturating_sub(1);
        (self.script_mode, self.scripts.get(&last).and_then(|j| j.draft.clone()), self.items.iter().map(|i| i.error.clone()).collect(), self.items.len())
    }

    #[cfg(test)]
    pub(crate) fn script_command_for_test(text: &str) -> Option<String> {
        script_command_rest(text)
    }

    /// 답이 끝난 것처럼(저장 규칙 `finish` 와 같은 길).
    #[cfg(test)]
    pub(crate) fn finish_last_for_test(&mut self, cx: &mut Context<Self>) {
        let ix = self.items.len().saturating_sub(1);
        self.finish(ix, Ok(()), cx);
    }

    /// 시나리오 시험: 에이전트 모드 켜기(옵션 메뉴와 같은 길).
    #[cfg(test)]
    pub(crate) fn set_agent_for_test(&mut self, on: bool, cx: &mut Context<Self>) {
        self.set_agent(on, cx);
    }

    /// 시나리오 시험: 답이 오는 중인가, 그리고 카드마다 (질문인가, 글, 오류, 끝까지 오지 않았나, 에이전트 대화인가).
    #[cfg(test)]
    pub(crate) fn cards_for_test(&self) -> (bool, Vec<(bool, String, Option<String>, bool, bool)>) {
        (self.running.is_some(), self.items.iter().map(|i| (i.kind == ItemKind::User, i.text.clone(), i.error.clone(), i.partial, i.agent)).collect())
    }

    /// 시나리오 시험: 마지막 에이전트 답 카드에 적힌 도구 요약(한 줄, 툴팁 — 도구 이름·성공 여부).
    #[cfg(test)]
    pub(crate) fn last_tool_note_for_test(&self) -> Option<(String, String)> {
        self.tool_notes.iter().max_by_key(|(ix, _)| **ix).map(|(_, note)| note.clone())
    }

    #[cfg(test)]
    pub(crate) fn conv_for_test(&self) -> Option<i64> {
        self.conv
    }

    #[cfg(test)]
    pub(crate) fn load_conv_for_test(&mut self, id: i64, cx: &mut Context<Self>) -> Result<(), String> {
        self.load_conv(id, cx)
    }

    #[cfg(test)]
    pub(crate) fn new_chat_for_test(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_chat(window, cx);
    }

    #[cfg(test)]
    pub(crate) fn input_for_test(&self) -> Entity<TextareaState> {
        self.input.clone()
    }

    #[cfg(test)]
    pub(crate) fn slash_state_for_test(&self, cx: &App) -> (bool, Vec<String>, usize) {
        let text = self.input.read(cx).value().to_string();
        match self.slash_view_for(&text) {
            Some((items, shown)) => (true, shown.iter().map(|i| items[*i].name.clone()).collect(), self.slash_sel.min(shown.len() - 1)),
            None => (false, Vec::new(), self.slash_sel),
        }
    }

    #[cfg(test)]
    pub(crate) fn state_for_test(&self) -> (usize, Material, Vec<String>) {
        (self.items.len(), self.material, self.history().iter().map(|m| format!("{m:?}")).collect())
    }

    #[cfg(test)]
    pub(crate) fn set_material_for_test(&mut self, m: Material, cx: &mut Context<Self>) {
        self.set_material(m, cx);
    }

    #[cfg(test)]
    pub(crate) fn composer_rows_for_test(&self) -> (Option<usize>, (usize, usize)) {
        (self.composer.rows, self.composer.grow_applied)
    }
}

/// [문서에 넣기]: 답을 캐럿 자리(고른 글이 있으면 그 자리)에 넣는다 — 감싼 코드 울타리는 벗기고, 편집 한 번(Ctrl+Z 한 번).
fn insert_at_caret(answer: &str, window: &mut Window, cx: &mut App) {
    if editor_ops::active_editor(cx).is_none() {
        window.push_notification(Notification::info(t!("aiprov.need_doc")), cx);
        return;
    }
    let text = prompt::clean_answer(answer);
    editor_ops::replace_selection(&text, None, window, cx);
}

/// [바꾸기 미리 보기]: 작업 답이면 그 작업의 자리(읽은 범위·덧붙이기 규칙)에, 대화 답이면 지금 고른 글 자리에 — 미리 보기 창
/// [넣기]를 눌러야 들어간다(그 사이 문서가 바뀌었으면 거절).
fn open_replace(target: Option<EditTarget>, answer: &str, window: &mut Window, cx: &mut App) {
    match target {
        Some(t) => ai_ui::open_ready_preview(t.task, t.range, t.selection, t.base, answer.to_string(), window, cx),
        None => {
            let (Some(text), Some(sel)) = (editor_ops::text(cx), editor_ops::selected_range(cx)) else {
                window.push_notification(Notification::info(t!("aiprov.need_doc")), cx);
                return;
            };
            if sel.is_empty() {
                window.push_notification(Notification::info(t!("aichat.card.need_selection")), cx);
                return;
            }
            let selection = text.get(sel.clone()).unwrap_or_default().to_string();
            ai_ui::open_ready_preview(EditTask::Polish, sel, selection, text, answer.to_string(), window, cx);
        }
    }
}

impl Render for ChatPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.lang.changed() {
            let placeholder = t!("ai.chat.placeholder");
            self.input.update(cx, |s, cx| s.set_placeholder(placeholder, window, cx));
        }
        // 대화 목록은 보이는 카드만 만든다(가상화). 항목 수를 먼저 맞춘다
        lumi_ai_ui::chat::sync_messages(&self.list, self.items.len());
        let messages = if self.items.is_empty() {
            self.render_empty(cx)
        } else {
            let card = cx.processor(|this: &mut Self, n: usize, _: &mut Window, cx: &mut Context<Self>| {
                if n < this.items.len() { this.render_item(n, cx) } else { div().into_any_element() }
            });
            lumi_ai_ui::chat::messages_list("md-ai-messages", &self.list, card, cx)
        };
        // `/` 목록이 떠 있으면 대화 영역 전체를 덮는다
        let cover = self.render_slash(cx);
        let messages = div().relative().flex_1().min_h_0().flex().flex_col().child(messages).children(cover).into_any_element();
        let panel_h = lumi_ai_ui::chat::panel_height_probe(self.composer.panel_height_sink());
        let root = v_flex()
            .id("md-ai-panel")
            .debug_selector(|| "md-ai-panel".into())
            .key_context(AI_CONTEXT)
            .relative()
            .size_full()
            .text_size(lumi_theme::ui_font_size(cx))
            .bg(cx.theme().background);
        lumi_ai_ui::composer::wire_drag::<Self, _>(root, |this| &mut this.composer, cx)
            .child(panel_h)
            .child(self.render_header(cx))
            .child(messages)
            .child(self.render_composer(window, cx))
    }
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.register(ActionSpec::new("ai.new_chat", AiNewChat).icon(Lucide::MessageSquarePlus).menu(AI_MENU, 20))?;
    // 실행 중인 요청 멈추기. SQLStudio 는 Ctrl+F2 지만 MDStudio 에서는 Ctrl+F2 가 북마크 켜기/끄기(원본 LumiMD 키)라 키를 두지 않는다
    reg.register(ActionSpec::new("ai.cancel", AiCancel).icon(Lucide::CircleStop).hidden_in_palette())?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    // 입력란(`Input`)의 기본 위·아래·Enter·Esc 는 처리하고 끝나 요소의 키 처리기까지 오지 않으므로 더 깊은 문맥으로 먼저 받는다.
    let ctx = Some("MdAiComposer > Input");
    cx.bind_keys([
        KeyBinding::new("up", InputPrev, ctx),
        KeyBinding::new("down", InputNext, ctx),
        KeyBinding::new("enter", InputAccept, ctx),
        KeyBinding::new("tab", InputAccept, ctx),
        KeyBinding::new("escape", InputClose, ctx),
    ]);
    cx.on_action(|_: &AiNewChat, cx| {
        lumi_shell::show_tool(cx, CHAT_TAB);
        if let Some(p) = chat_panel(cx) {
            crate::with_window(cx, move |window, cx| p.update(cx, |p, cx| p.new_chat(window, cx)));
        }
    });
    cx.on_action(|_: &AiCancel, cx| {
        if let Some(p) = chat_panel(cx) {
            p.update(cx, |p, cx| p.cancel(cx));
        }
    });
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    /// 슬래시 표·자료 고르기·카드 문구가 ko/en 카탈로그에 모두 있고 비어 있지 않다.
    #[test]
    fn every_chat_text_has_both_languages() {
        let mut keys: Vec<String> = SLASH.iter().flat_map(|(id, _)| [format!("aichat-slash-{id}"), format!("aichat-slash-{id}_desc")]).collect();
        keys.extend(Material::ALL.iter().map(|m| format!("aichat-material-pick-{}", m.key())));
        for k in [
            "aichat-slash-list",
            "aichat-slash-list_desc",
            "aichat-card-question",
            "aichat-card-answer",
            "aichat-card-copy",
            "aichat-card-copy_answer",
            "aichat-card-resend",
            "aichat-card-insert_tip",
            "aichat-card-replace_tip",
            "aichat-card-replace_task_tip",
            "aichat-replace_preview",
            "action-ai-new_chat",
            "action-ai-cancel",
        ] {
            keys.push(k.to_string());
        }
        for (lang, text) in [("ko", include_str!("../../resources/i18n/ko/aichat.ftl")), ("en", include_str!("../../resources/i18n/en/aichat.ftl"))] {
            for key in &keys {
                let line = text.lines().find_map(|l| l.strip_prefix(&format!("{key} = "))).unwrap_or_else(|| panic!("{lang} 에 {key} 없음"));
                assert!(!line.trim().is_empty(), "{lang} {key} 비어 있음");
            }
        }
    }

    #[test]
    fn slash_table_ids_are_unique() {
        let mut ids: Vec<_> = SLASH.iter().map(|(id, _)| *id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), SLASH.len());
    }
}

/// 머리 줄에 보일 짧은 제품 이름(회사 이름 없이). 고르는 목록(드롭다운)은 공용 `AiPreset::product` 그대로 쓴다.
fn short_product(p: AiPreset) -> &'static str {
    match p {
        AiPreset::Anthropic => "Claude",
        AiPreset::OpenAi => "GPT",
        AiPreset::Gemini => "Gemini",
        AiPreset::Meta => "Muse",
        AiPreset::OpenAiCompatible => "Ollama",
        AiPreset::ClaudeCli => "Claude Code",
        AiPreset::CodexCli => "Codex",
        AiPreset::GeminiCli => "Gemini CLI",
    }
}

#[cfg(test)]
mod short_product_tests {
    #[test]
    fn header_names_drop_the_company() {
        use md_studio_ai::preset::AiPreset;
        for p in AiPreset::EVERY.iter().copied() {
            let s = super::short_product(p);
            assert!(!s.is_empty());
            for company in ["Anthropic", "OpenAI", "Google", "Meta"] {
                assert!(!s.contains(company), "{p:?}: {s}");
            }
        }
    }
}
