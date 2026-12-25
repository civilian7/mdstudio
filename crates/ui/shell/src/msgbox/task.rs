//! TaskDialog 확장(2026-11-14 사용자 "윈도우의 TaskDialog 정도의 기능을 갖도록 확장해서 공용으로 사용하자", docs/91).
//!
//! 표준 메시지 상자([`super::MsgBox`])에 Windows `TaskDialogIndirect`의 요소를 더한다. 모두 선택 사항이고, 쓰지 않으면 예전
//! 메시지 상자와 같다(기존 호출은 그대로 컴파일·동작).
//!
//! ```text
//! ┌ 제목 ─────────────────────────────────────────────┐
//! │ [아이콘] 주 지시문(UI 13 굵게)                       │
//! │          본문(UI 13) · 보조 설명(12 흐림)            │
//! │          ▸ 자세히 보기 [복사]                        │
//! │          [자세히 보기 글 — 본문 쪽일 때, 높이 상한·스크롤] │
//! │          ◉ 라디오 1  ○ 라디오 2 …                   │
//! │          ➜ 명령 링크 제목 / 한 줄 설명 …             │
//! ├────────────────────────────────────────────────────┤ ← 단추 띠
//! │ ☐ 다시 묻지 않기                      [단추] [단추] │
//! ├────────────────────────────────────────────────────┤ ← 푸터 칸(있을 때만)
//! │ (i) 푸터 문구(12 흐림) · [자세히 보기 글 — 푸터 쪽일 때] │
//! └────────────────────────────────────────────────────┘
//! ```
//!
//! 2026-11-23(사용자 "위험한 SQL 문 대화상자에서 자세히 보기는 위치 조정이 필요함"): 「자세히 보기」를 단추 띠 왼쪽에서 본문
//! (내용 바로 아래, 펼친 글 위)으로 옮겼다 — 띠 왼쪽에 자세히 보기·확인 체크가 두 줄로 쌓여 단추가 그 사이 높이에 떠 있었다.
//! 띠 왼쪽에는 확인 체크만 남아 단추와 한 줄로 맞는다.
//!
//! 키: Enter = 초점이 있는 단추·명령 링크(자세히 보기에 있으면 접기/펼치기, 그 밖 — 라디오·확인 체크 — 이면 기본 단추),
//! Esc = 취소 단추, Tab = 본문 컨트롤(라디오 묶음 → 명령 링크) → 띠 왼쪽(자세히 보기 → 복사 → 확인 체크) → 단추,
//! ↑/↓ = 라디오 선택·명령 링크 사이, Space = 자세히 보기·명령 링크·확인 체크(체크 상자가 스스로), 접근 키(`&`) =
//! 단추 → 명령 링크 → 라디오 → 확인 체크 차례로 겹치지 않게.
//!
//! ```ignore
//! use lumi_shell::msgbox::{MsgKind, MsgRadio, CommandLink, TaskDialog, Buttons};
//! TaskDialog::task("HelpRun", || t!("run.title"))
//!     .icon(MsgKind::Warning)
//!     .instruction(|| t!("run.instruction"))
//!     .content(|| t!("run.body"))
//!     .expanded(move || sql.clone())
//!     .verification(|| lumi_shell::msgbox::dont_ask_label(), false)
//!     .buttons(Buttons::OkCancel)
//!     .on_task_result(|r, window, cx| if r.button == "ok" { run(r.verified, window, cx) })
//!     .open(window, cx);
//! ```

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{
    ActiveTheme as _, ThemeStyled as _, WindowExt as _,
    checkbox::Checkbox,
    h_flex,
    menu::lumi_menu::{mnemonic_label, parse_mnemonic},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout::{self, IconSize};

use super::{Fit, MsgBox, MsgButton, MsgKind, Role, State, access_keys, fit_px, icon_el, icon_gap, icon_size, plain, text_w};
use crate::chrome::{self, Line};
use crate::dialog_kit;

type Text = Rc<dyn Fn() -> String>;
type Act = Rc<dyn Fn(&mut Window, &mut App)>;
type OnTaskResult = Rc<dyn Fn(&TaskResult, &mut Window, &mut App)>;

/// 「다시 묻지 않기」 표준 문구(확인 체크 상자에 흔히 쓴다).
pub fn dont_ask_label() -> String {
    t!("msgbox.dont_ask")
}

// ── 요소 ─────────────────────────────────────────────────────────────────────

/// 라디오 선택지 하나. `label`은 그릴 때마다 불린다(`&` 접근 키 표기 가능).
pub struct MsgRadio {
    id: SharedString,
    label: Text,
}

impl MsgRadio {
    pub fn new(id: impl Into<SharedString>, label: impl Fn() -> String + 'static) -> Self {
        Self { id: id.into(), label: Rc::new(label) }
    }

    pub fn id(&self) -> &str {
        &self.id
    }
}

/// 명령 링크 하나(Windows `TDF_USE_COMMAND_LINKS`): 큰 행 = 화살표 + 제목 + 한 줄 설명. 누르면 그 ID 로 닫힌다.
pub struct CommandLink {
    id: SharedString,
    title: Text,
    note: Option<Text>,
    on_click: Option<Act>,
}

impl CommandLink {
    /// `title`은 그릴 때마다 불린다(`&` 접근 키 표기 가능).
    pub fn new(id: impl Into<SharedString>, title: impl Fn() -> String + 'static) -> Self {
        Self { id: id.into(), title: Rc::new(title), note: None, on_click: None }
    }

    /// 제목 아래 한 줄 설명(작은 글씨, 흐림).
    pub fn note(mut self, note: impl Fn() -> String + 'static) -> Self {
        self.note = Some(Rc::new(note));
        self
    }

    /// 이 링크를 골랐을 때만 하는 일(결과 콜백보다 먼저).
    pub fn on_click(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    pub fn id(&self) -> &str {
        &self.id
    }
}

/// 닫힌 결과(Windows `TaskDialogIndirect`의 `pnButton`·`pnRadioButton`·`pfVerificationFlagChecked`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskResult {
    /// 고른 단추 또는 명령 링크 ID(Esc = 취소 단추 ID).
    pub button: SharedString,
    /// 확인 체크 상자 상태(체크 상자가 없으면 `false`).
    pub verified: bool,
    /// 고른 라디오 ID(라디오가 없으면 `None`).
    pub radio: Option<SharedString>,
}

/// 자세히 보기(expanded information).
pub(super) struct Expanded {
    text: Text,
    open: bool,
    in_footer: bool,
}

/// TaskDialog 요소(빌더가 모은 것).
#[derive(Default)]
pub(super) struct Parts {
    instruction: Option<Text>,
    expanded: Option<Expanded>,
    verification: Option<Text>,
    verified: bool,
    radios: Vec<MsgRadio>,
    radio_default: Option<SharedString>,
    pub(super) links: Vec<CommandLink>,
    footer: Option<(MsgKind, Text)>,
    timeout: Option<(u32, SharedString)>,
    on_task_result: Option<OnTaskResult>,
}

// ── 빌더 메서드 ──────────────────────────────────────────────────────────────

impl MsgBox {
    /// TaskDialog 꼴로 시작한다: 아이콘 없음, 본문 없음, 단추 [확인]. [`Self::instruction`]·[`Self::content`] 등으로 채운다.
    pub fn task(help: &'static str, title: impl Fn() -> String + 'static) -> Self {
        Self::new(help, MsgKind::None, title, String::new)
    }

    /// 큰 아이콘(기본은 [`MsgBox::new`]에 넘긴 것).
    pub fn icon(mut self, kind: MsgKind) -> Self {
        self.kind = kind;
        self
    }

    /// 주 지시문(main instruction): 본문 위 한 줄, UI 13px 굵게(docs/91 '지시문 글꼴').
    pub fn instruction(mut self, text: impl Fn() -> String + 'static) -> Self {
        self.task.instruction = Some(Rc::new(text));
        self
    }

    /// 본문(content). [`MsgBox::new`]의 `message`와 같은 자리다(바꾼다).
    pub fn content(mut self, text: impl Fn() -> String + 'static) -> Self {
        self.message = Rc::new(text);
        self
    }

    /// 자세히 보기(expanded information): 띠 왼쪽 「자세히 보기 ▸」로 펼친다. 처음엔 접힘, 본문 아래에 놓인다.
    /// 길면 높이 상한 안에서 스크롤, [복사] 칩으로 글 전체를 클립보드에 넣는다(오류의 스택·SQL 원문 등).
    pub fn expanded(mut self, text: impl Fn() -> String + 'static) -> Self {
        self.task.expanded = Some(Expanded { text: Rc::new(text), open: false, in_footer: false });
        self
    }

    /// 자세히 보기를 처음부터 펼친다([`Self::expanded`] 뒤에 부른다).
    pub fn expanded_open(mut self, open: bool) -> Self {
        if let Some(e) = &mut self.task.expanded {
            e.open = open;
        }
        self
    }

    /// 자세히 보기 글을 본문 아래가 아니라 푸터 칸에 놓는다(Windows `TDF_EXPAND_FOOTER_AREA`).
    pub fn expanded_in_footer(mut self) -> Self {
        if let Some(e) = &mut self.task.expanded {
            e.in_footer = true;
        }
        self
    }

    /// 확인 체크 상자(verification, 띠 왼쪽): 「다시 묻지 않기」([`dont_ask_label`]) 같은 문구와 처음 상태.
    /// 상태는 [`Self::on_task_result`]로 받는다(저장은 부르는 쪽 몫).
    pub fn verification(mut self, label: impl Fn() -> String + 'static, checked: bool) -> Self {
        self.task.verification = Some(Rc::new(label));
        self.task.verified = checked;
        self
    }

    /// 라디오 묶음(세로). `default`가 없거나 맞는 ID 가 없으면 첫 선택지.
    pub fn radios(mut self, radios: Vec<MsgRadio>, default: Option<&str>) -> Self {
        self.task.radio_default = default.map(|d| SharedString::from(d.to_string()));
        self.task.radios = radios;
        self
    }

    /// 명령 링크(세로 큰 행). 단추를 따로 정하지 않으면 단추 띠에는 [취소] 하나만 남는다. 기본 초점 = 첫 링크
    /// ([`MsgBox::default_button`]으로 단추·다른 링크를 고를 수 있다). 폭은 최대 쪽(560).
    pub fn command_links(mut self, links: Vec<CommandLink>) -> Self {
        self.task.links = links;
        self
    }

    /// 푸터 문구(단추 띠 아래 칸, 작은 글씨 12 흐림 + 작은 아이콘). `kind`가 [`MsgKind::None`]이면 아이콘 없음.
    pub fn footer(mut self, kind: MsgKind, text: impl Fn() -> String + 'static) -> Self {
        self.task.footer = Some((kind, Rc::new(text)));
        self
    }

    /// 자동 닫힘: `secs`초 뒤 `button` 단추를 누른 것처럼 닫는다. 그 단추 글에 남은 초를 보인다(`확인 (5)`).
    /// 위험 단추에는 걸리지 않는다(무시). 초점·선택을 바꿔도 멈추지 않는다.
    pub fn timeout(mut self, secs: u32, button: impl Into<SharedString>) -> Self {
        self.task.timeout = Some((secs, button.into()));
        self
    }

    /// 닫힐 때 단추·명령 링크 ID, 확인 체크 상태, 고른 라디오를 함께 받는다([`MsgBox::on_result`] 다음에 불린다).
    pub fn on_task_result(mut self, f: impl Fn(&TaskResult, &mut Window, &mut App) + 'static) -> Self {
        self.task.on_task_result = Some(Rc::new(f));
        self
    }
}

// ── 실행 상태 ────────────────────────────────────────────────────────────────

/// 연 대화상자의 상태(펼침·체크·선택·초점·타이머).
pub(super) struct Runtime {
    /// 기본이 명령 링크면 그 번호.
    pub(super) default_link: Option<usize>,
    pub(super) open: Cell<bool>,
    pub(super) verified: Cell<bool>,
    pub(super) radio: Cell<usize>,
    pub(super) radio_focus: FocusHandle,
    pub(super) link_focus: Vec<FocusHandle>,
    pub(super) expander_focus: FocusHandle,
    copy_focus: FocusHandle,
    pub(super) timeout_ix: Option<usize>,
    pub(super) timeout_left: Cell<u32>,
    timer: RefCell<Option<Task<()>>>,
}

impl Runtime {
    pub(super) fn new(parts: &Parts, buttons: &[MsgButton], default: Option<&SharedString>, default_is_button: bool, cx: &mut App) -> Self {
        let link_default = default.and_then(|d| parts.links.iter().position(|l| &l.id == d));
        let default_link = if default_is_button { None } else { link_default.or((!parts.links.is_empty()).then_some(0)) };
        let radio = parts.radio_default.as_ref().and_then(|d| parts.radios.iter().position(|r| &r.id == d)).unwrap_or(0);
        let timeout = parts
            .timeout
            .as_ref()
            .and_then(|(secs, id)| buttons.iter().position(|b| &b.id == id && b.role != Role::Danger).map(|ix| (ix, *secs)))
            .filter(|(_, secs)| *secs > 0);
        Self {
            default_link,
            open: Cell::new(parts.expanded.as_ref().is_some_and(|e| e.open)),
            verified: Cell::new(parts.verified),
            radio: Cell::new(radio),
            radio_focus: cx.focus_handle().tab_stop(true),
            link_focus: parts.links.iter().map(|_| cx.focus_handle().tab_stop(true)).collect(),
            expander_focus: cx.focus_handle().tab_stop(true),
            copy_focus: cx.focus_handle(),
            timeout_ix: timeout.map(|(ix, _)| ix),
            timeout_left: Cell::new(timeout.map_or(0, |(_, s)| s)),
            timer: RefCell::default(),
        }
    }
}

/// 무엇을 골라 닫는가.
pub(super) enum Pick {
    Button(usize),
    Link(usize),
}

/// 초점이 어디 있는가.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Focus {
    Button(usize),
    Link(usize),
    Radio,
    Expander,
    Copy,
    Other,
}

/// 요소마다 접근 키(소문자). 단추 → 명령 링크 → 라디오 → 확인 체크 차례로 겹치지 않게 준다.
pub(super) struct Mnemonics {
    pub(super) buttons: Vec<Option<char>>,
    links: Vec<Option<char>>,
    radios: Vec<Option<char>>,
    verify: Option<char>,
}

fn take_key(label: &str, taken: &mut Vec<char>) -> Option<char> {
    let (_, k) = parse_mnemonic(label).1?;
    if taken.contains(&k) {
        return None;
    }
    taken.push(k);
    Some(k)
}

// ── 그리기·동작 ──────────────────────────────────────────────────────────────

impl State {
    pub(super) fn radio_id(&self) -> Option<SharedString> {
        self.task.radios.get(self.rt.radio.get()).map(|r| r.id.clone())
    }

    pub(super) fn mnemonics(&self) -> Mnemonics {
        let labels: Vec<String> = self.buttons.iter().map(|b| (b.label)()).collect();
        let roles: Vec<Role> = self.buttons.iter().map(|b| b.role).collect();
        let buttons = access_keys(&labels, &roles);
        let mut taken: Vec<char> = buttons.iter().flatten().copied().collect();
        let links = self.task.links.iter().map(|l| take_key(&(l.title)(), &mut taken)).collect();
        let radios = self.task.radios.iter().map(|r| take_key(&(r.label)(), &mut taken)).collect();
        let verify = self.task.verification.as_ref().and_then(|v| take_key(&v(), &mut taken));
        Mnemonics { buttons, links, radios, verify }
    }

    fn focus_at(&self, window: &Window) -> Focus {
        if let Some(i) = self.focused(window) {
            return Focus::Button(i);
        }
        if let Some(i) = self.rt.link_focus.iter().position(|f| f.is_focused(window)) {
            return Focus::Link(i);
        }
        if !self.task.radios.is_empty() && self.rt.radio_focus.is_focused(window) {
            return Focus::Radio;
        }
        if self.task.expanded.is_some() && self.rt.expander_focus.is_focused(window) {
            return Focus::Expander;
        }
        if self.task.expanded.is_some() && self.rt.copy_focus.is_focused(window) {
            return Focus::Copy;
        }
        Focus::Other
    }

    /// 대화상자를 닫고 고른 것의 일·결과 콜백을 부른다.
    pub(super) fn close(&self, pick: Pick, window: &mut Window, cx: &mut App) {
        for a in &self.arms {
            a.disarm();
        }
        self.rt.timer.borrow_mut().take();
        window.close_dialog(cx);
        let (id, on_click) = match pick {
            Pick::Button(ix) => match self.buttons.get(ix) {
                Some(b) => (b.id.clone(), b.on_click.clone()),
                None => return,
            },
            Pick::Link(ix) => match self.task.links.get(ix) {
                Some(l) => (l.id.clone(), l.on_click.clone()),
                None => return,
            },
        };
        if let Some(f) = on_click {
            f(window, cx);
        }
        if let Some(f) = &self.on_result {
            f(&id, window, cx);
        }
        if let Some(f) = &self.task.on_task_result {
            let r = TaskResult { button: id, verified: self.rt.verified.get(), radio: self.radio_id() };
            f(&r, window, cx);
        }
    }

    fn toggle_expanded(&self, window: &mut Window) {
        self.rt.open.set(!self.rt.open.get());
        window.refresh();
    }

    fn copy_expanded(&self, cx: &mut App) {
        if let Some(e) = &self.task.expanded {
            cx.write_to_clipboard(ClipboardItem::new_string((e.text)()));
        }
    }

    fn select_radio(&self, ix: usize, window: &mut Window) {
        if ix < self.task.radios.len() {
            self.rt.radio.set(ix);
            window.refresh();
        }
    }

    /// Enter(대화상자 `on_ok`).
    pub(super) fn enter(self: &Rc<Self>, window: &mut Window, cx: &mut App) {
        match self.focus_at(window) {
            Focus::Link(i) => self.close(Pick::Link(i), window, cx),
            Focus::Expander => self.toggle_expanded(window),
            Focus::Copy => self.copy_expanded(cx),
            Focus::Button(i) => self.press(i, window, cx),
            Focus::Radio | Focus::Other => match self.rt.default_link {
                Some(i) => self.close(Pick::Link(i), window, cx),
                None => self.press(self.default_ix, window, cx),
            },
        }
    }

    /// 키 누르기(본문·단추 띠). 처리했으면 `true`.
    pub(super) fn key(self: &Rc<Self>, ev: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
        let m = &ev.keystroke.modifiers;
        if m.control || m.platform || m.function {
            return false;
        }
        let key = ev.keystroke.key.as_str();
        let nav = !m.alt && !m.shift;
        let at = self.focus_at(window);
        match (key, at) {
            ("up" | "down", Focus::Radio) if nav => {
                let n = self.task.radios.len();
                let cur = self.rt.radio.get();
                self.select_radio(if key == "up" { (cur + n - 1) % n } else { (cur + 1) % n }, window);
                return true;
            }
            ("up" | "down", Focus::Link(i)) if nav => {
                let n = self.rt.link_focus.len();
                let next = if key == "up" { (i + n - 1) % n } else { (i + 1) % n };
                self.rt.link_focus[next].focus(window, cx);
                return true;
            }
            ("left" | "right", Focus::Button(_) | Focus::Other) if nav => {
                let roles: Vec<Role> = self.buttons.iter().map(|b| b.role).collect();
                let order = super::display_order(&roles);
                let at = self.focused(window).and_then(|f| order.iter().position(|&i| i == f)).unwrap_or(0);
                let n = order.len();
                let next = if key == "left" { (at + n - 1) % n } else { (at + 1) % n };
                self.focus[order[next]].focus(window, cx);
                return true;
            }
            ("space", Focus::Expander) => {
                self.toggle_expanded(window);
                return true;
            }
            ("space", Focus::Link(i)) => {
                self.close(Pick::Link(i), window, cx);
                return true;
            }
            _ => {}
        }
        let mut chars = key.chars();
        if let (Some(c), None) = (chars.next(), chars.next())
            && !m.shift
        {
            let c = c.to_lowercase().next().unwrap_or(c);
            let keys = self.mnemonics();
            if let Some(ix) = keys.buttons.iter().position(|k| *k == Some(c)) {
                self.press(ix, window, cx);
                return true;
            }
            if let Some(ix) = keys.links.iter().position(|k| *k == Some(c)) {
                self.close(Pick::Link(ix), window, cx);
                return true;
            }
            if let Some(ix) = keys.radios.iter().position(|k| *k == Some(c)) {
                self.select_radio(ix, window);
                self.rt.radio_focus.focus(window, cx);
                return true;
            }
            if keys.verify == Some(c) {
                self.rt.verified.set(!self.rt.verified.get());
                window.refresh();
                return true;
            }
        }
        false
    }

    /// 자동 닫힘 타이머를 건다(대화상자가 닫히면 상태와 함께 사라진다).
    pub(super) fn start_timer(self: &Rc<Self>, window: &mut Window, cx: &mut App) {
        let Some(ix) = self.rt.timeout_ix else { return };
        let weak = Rc::downgrade(self);
        let task = window.spawn(cx, async move |cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let Some(s) = weak.upgrade() else { break };
                let n = s.rt.timeout_left.get().saturating_sub(1);
                s.rt.timeout_left.set(n);
                if n == 0 {
                    // 자기 자신(이 일)을 지우지 않게 먼저 떼어 낸다
                    if let Some(t) = s.rt.timer.borrow_mut().take() {
                        t.detach();
                    }
                    let _ = cx.update(|window, cx| s.finish(ix, window, cx));
                    break;
                }
                let _ = cx.update(|window, _| window.refresh());
            }
        });
        *self.rt.timer.borrow_mut() = Some(task);
    }

    /// 본문: 큰 아이콘 + (지시문 · 본문 · 보조 설명 · 자세히 보기 · 라디오 · 명령 링크).
    pub(super) fn body(self: &Rc<Self>, window: &mut Window, cx: &mut App) -> Div {
        let icon = icon_el(self.kind, cx);
        let has_icon = icon.is_some();
        let message = (self.message)();
        let keys = self.mnemonics();
        let expanded_here = self.task.expanded.as_ref().is_some_and(|e| !e.in_footer) && self.rt.open.get();
        h_flex()
            .debug_selector(|| "msgbox-body".to_string())
            .w_full()
            .items_start()
            .gap(icon_gap(cx))
            .children(icon)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    // 한 줄 글은 아이콘 가운데에, 여러 줄은 위에서부터
                    .when(has_icon, |c| c.min_h(icon_size(cx)).justify_center())
                    .gap(layout::gap_sm(cx))
                    .when_some(self.task.instruction.clone(), |c, i| {
                        c.child(
                            div()
                                .debug_selector(|| "msgbox-instruction".to_string())
                                .w_full()
                                .text_ui()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(i()),
                        )
                    })
                    .when(!message.is_empty(), |c| {
                        c.child(div().debug_selector(|| "msgbox-message".to_string()).w_full().text_ui().child(message))
                    })
                    .when_some(self.detail.clone(), |c, d| c.child(dialog_kit::hint_text(d(), cx)))
                    .children(self.expander(window, cx))
                    .when(expanded_here, |c| c.child(self.expanded_block(cx)))
                    .when(!self.task.radios.is_empty(), |c| c.child(self.radio_group(&keys.radios, window, cx)))
                    .when(!self.task.links.is_empty(), |c| c.child(self.link_list(&keys.links, window, cx))),
            )
    }

    /// 자세히 보기 글: 1px 선 상자, 높이 상한(13px 일 때 160) 넘으면 스크롤바.
    fn expanded_block(&self, cx: &App) -> AnyElement {
        let Some(e) = &self.task.expanded else { return div().into_any_element() };
        let ui = lumi_theme::ui_font_size(cx).as_f32();
        v_flex()
            .id("msgbox-expanded")
            .debug_selector(|| "msgbox-expanded".to_string())
            .w_full()
            .max_h(px(layout::scale(ui, 160.0)))
            .px(layout::gap_md(cx))
            .py(layout::gap_sm(cx))
            .border_1()
            .border_color(chrome::line_color(Line::Inner, cx))
            .text_ui()
            .child(div().w_full().child((e.text)()))
            .overflow_y_scrollbar()
            .into_any_element()
    }

    /// 라디오 묶음: 초점 하나(묶음), ↑/↓로 고른다. 초점이 있으면 고른 행에 포커스 링.
    fn radio_group(self: &Rc<Self>, keys: &[Option<char>], window: &mut Window, cx: &mut App) -> AnyElement {
        let ui = lumi_theme::ui_font_size(cx).as_f32();
        let (dot, inner) = (px(layout::scale(ui, 14.0)), px(layout::scale(ui, 6.0)));
        let focused = self.rt.radio_focus.is_focused(window);
        let sel = self.rt.radio.get();
        let t = cx.theme();
        let (primary, input, bg) = (t.primary, t.input, t.background);
        v_flex()
            .id("msgbox-radios")
            .debug_selector(|| "msgbox-radios".to_string())
            .track_focus(&self.rt.radio_focus)
            .pt(layout::gap_sm(cx))
            .gap(layout::gap_sm(cx))
            .children(self.task.radios.iter().enumerate().map(|(i, r)| {
                let on = i == sel;
                let label = (r.label)();
                let selector = format!("msgbox-radio-{}", r.id);
                let s = self.clone();
                h_flex()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector.clone())
                    .relative()
                    .gap(layout::gap_icon(cx))
                    .items_center()
                    .px(layout::gap_xs(cx))
                    .rounded(cx.theme().radius)
                    .cursor_pointer()
                    .child(
                        div()
                            .flex_none()
                            .size(dot)
                            .rounded_full()
                            .border_1()
                            .border_color(if on { primary } else { input })
                            .bg(bg)
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(on, |d| d.child(div().size(inner).rounded_full().bg(primary))),
                    )
                    .child(div().text_ui().min_w_0().child(if keys.get(i).copied().flatten().is_some() {
                        mnemonic_label(&label, true)
                    } else {
                        plain(&label).into_any_element()
                    }))
                    .when(focused && on, |d| d.focus_ring_style(window, cx))
                    .on_click(move |_, window, cx| {
                        s.select_radio(i, window);
                        s.rt.radio_focus.focus(window, cx);
                    })
            }))
            .into_any_element()
    }

    /// 명령 링크 목록: 행마다 초점, 누르기·Enter·Space = 그 ID 로 닫기.
    fn link_list(self: &Rc<Self>, keys: &[Option<char>], window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.theme();
        let (accent, muted, hover) = (t.primary, t.muted_foreground, t.list_hover);
        v_flex()
            .debug_selector(|| "msgbox-links".to_string())
            .pt(layout::gap_sm(cx))
            .gap(layout::gap_xs(cx))
            .children(self.task.links.iter().enumerate().map(|(i, l)| {
                let title = (l.title)();
                let selector = format!("msgbox-link-{}", l.id);
                let focused = self.rt.link_focus[i].is_focused(window);
                let s = self.clone();
                h_flex()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector.clone())
                    .track_focus(&self.rt.link_focus[i])
                    .relative()
                    .w_full()
                    .items_start()
                    .gap(layout::gap_icon(cx))
                    .px(layout::gap_md(cx))
                    .py(layout::gap_md(cx))
                    .rounded(cx.theme().radius)
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .child(chrome::icon(Lucide::ArrowRight, IconSize::Medium, cx).flex_none().text_color(accent))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(layout::gap_xs(cx))
                            .child(div().text_ui().text_color(accent).child(
                                if keys.get(i).copied().flatten().is_some() {
                                    mnemonic_label(&title, true)
                                } else {
                                    plain(&title).into_any_element()
                                },
                            ))
                            .when_some(l.note.clone(), |c, n| c.child(div().text_small().text_color(muted).child(n()))),
                    )
                    .when(focused, |d| d.focus_ring_style(window, cx))
                    .on_click(move |_, window, cx| s.close(Pick::Link(i), window, cx))
            }))
            .into_any_element()
    }

    /// 단추 띠 왼쪽: 「자세히 보기」(+ 펼쳤을 때 [복사]) · 확인 체크 상자. 둘 다 없으면 `None`.
    /// 「자세히 보기」 접기·펼치기 줄(펼치면 [복사]). 본문 안, 내용 바로 아래에 둔다(2026-11-23).
    fn expander(self: &Rc<Self>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let open = self.rt.open.get();
        self.task.expanded.as_ref().map(|_| {
            let focused = self.rt.expander_focus.is_focused(window);
            let (s, s2) = (self.clone(), self.clone());
            let label = if open { t!("msgbox.less") } else { t!("msgbox.more") };
            h_flex()
                .gap(layout::gap_sm(cx))
                .items_center()
                .child(
                    h_flex()
                        .id("msgbox-expander")
                        .debug_selector(|| "msgbox-expander".to_string())
                        .track_focus(&self.rt.expander_focus)
                        .relative()
                        .gap(layout::gap_sm(cx))
                        .items_center()
                        .px(layout::gap_xs(cx))
                        .rounded(cx.theme().radius)
                        .cursor_pointer()
                        .child(chrome::icon(if open { Lucide::ChevronDown } else { Lucide::ChevronRight }, IconSize::Small, cx))
                        .child(div().text_ui().whitespace_nowrap().child(label))
                        .when(focused, |d| d.focus_ring_style(window, cx))
                        .on_click(move |_, window, _| s.toggle_expanded(window)),
                )
                .when(open, |r| {
                    r.child(
                        chrome::chip("msgbox-copy")
                            .icon(Lucide::Copy)
                            .label(t!("msgbox.copy"))
                            .debug_selector("msgbox-copy")
                            .build(cx)
                            .with_focus_handle(&self.rt.copy_focus)
                            .on_click(move |_, _, cx| s2.copy_expanded(cx)),
                    )
                })
                .into_any_element()
        })
    }

    pub(super) fn band_left(self: &Rc<Self>, _window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        if self.task.verification.is_none() {
            return None;
        }
        let keys = self.mnemonics();
        let verify = self.task.verification.as_ref().map(|label| {
            let label = label();
            let s = self.clone();
            Checkbox::new("msgbox-verify")
                .debug_selector(|| "msgbox-verify".to_string())
                .checked(self.rt.verified.get())
                .text_ui()
                .accessibility_label(plain(&label))
                .child(if keys.verify.is_some() { mnemonic_label(&label, true) } else { plain(&label).into_any_element() })
                .on_click(move |checked: &bool, window, _| {
                    s.rt.verified.set(*checked);
                    window.refresh();
                })
        });
        let _ = cx;
        verify.map(|v| v.into_any_element())
    }

    /// 단추 띠 아래 칸: 푸터 문구, 푸터 쪽 자세히 보기. 둘 다 없으면 `None`.
    pub(super) fn band_extra(self: &Rc<Self>, _window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let expanded_here = self.task.expanded.as_ref().is_some_and(|e| e.in_footer) && self.rt.open.get();
        if self.task.footer.is_none() && !expanded_here {
            return None;
        }
        let muted = cx.theme().muted_foreground;
        Some(
            v_flex()
                .gap(layout::gap_sm(cx))
                .when_some(self.task.footer.as_ref(), |c, (kind, text)| {
                    let kind = *kind;
                    c.child(
                        h_flex()
                            .debug_selector(|| "msgbox-footer".to_string())
                            .w_full()
                            .items_start()
                            .gap(layout::gap_icon(cx))
                            .children(kind.icon().map(|i| chrome::icon(i, IconSize::Small, cx).flex_none().text_color(kind.color(cx))))
                            .child(div().flex_1().min_w_0().text_small().text_color(muted).child(text())),
                    )
                })
                .when(expanded_here, |c| c.child(self.expanded_block(cx)))
                .into_any_element(),
        )
    }

    /// 내용 맞춤 폭: 지시문(굵게)·본문·보조 설명·라디오·띠 왼쪽·푸터를 재서 [`fit_px`] 규칙으로.
    pub(super) fn fit_width(&self, window: &mut Window, cx: &mut App) -> Pixels {
        let ui = lumi_theme::ui_font_size(cx);
        let small = lumi_theme::small_font_size(cx);
        let ui_f = ui.as_f32();
        let n = FontWeight::NORMAL;
        let mut text = text_w(&(self.message)(), ui, n, window, cx);
        if let Some(i) = &self.task.instruction {
            text = text.max(text_w(&i(), ui, FontWeight::SEMIBOLD, window, cx));
        }
        if let Some(d) = &self.detail {
            text = text.max(text_w(&d(), small, n, window, cx));
        }
        let radio_lead = layout::scale(ui_f, 14.0) + f32::from(layout::gap_icon(cx)) + f32::from(layout::gap_xs(cx)) * 2.0;
        for r in &self.task.radios {
            text = text.max(radio_lead + text_w(&plain(&(r.label)()), ui, n, window, cx));
        }
        let mut band_left = 0.0f32;
        if self.task.expanded.is_some() {
            let label = text_w(&t!("msgbox.more"), ui, n, window, cx).max(text_w(&t!("msgbox.less"), ui, n, window, cx));
            let copy = f32::from(layout::chip_pad_x(cx)) * 2.0
                + f32::from(IconSize::Small.px(cx))
                + f32::from(layout::gap_sm(cx))
                + text_w(&t!("msgbox.copy"), small, n, window, cx);
            // 자세히 보기는 본문 안(2026-11-23) — 본문 폭에 든다
            text = text.max(f32::from(IconSize::Small.px(cx)) + f32::from(layout::gap_sm(cx)) * 2.0 + label + copy);
        }
        if let Some(v) = &self.task.verification {
            // 체크 상자 표시(1rem) + 포크 간격(gap_2 = 8)
            let lead = layout::scale(ui_f, 16.0) + f32::from(layout::gap_md(cx));
            band_left = band_left.max(lead + text_w(&plain(&v()), ui, n, window, cx));
        }
        let footer = self.task.footer.as_ref().map_or(0.0, |(kind, f)| {
            let icon = if kind.icon().is_some() { f32::from(IconSize::Small.px(cx)) + f32::from(layout::gap_icon(cx)) } else { 0.0 };
            icon + text_w(&f(), small, n, window, cx)
        });
        let fit = Fit {
            icon: self.kind.icon().is_some(),
            text,
            band_left,
            buttons: self.buttons.len(),
            footer,
            max: !self.task.links.is_empty(),
        };
        fit_px(&fit, cx)
    }
}

