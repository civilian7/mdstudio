//! 터미널 도구 창(docs/39). 세션 칩 줄 + 셀 격자 그리기 + 마우스·키·입력기 연결. 앱 차이는 [`crate::TerminalHost`].
//!
//! - 셸 입출력은 `lumi-terminal`(alacritty_terminal + ConPTY)이 하고, 여기는 그리기와 입력만 맡는다.
//! - **키는 모두 셸로 간다**(앱 단축키는 가려진다). 앱으로 통과시키는 키는 [`super::routing`]의 목록뿐이며,
//!   앱 단축키보다 먼저 받으려고 키 가로채기(`App::intercept_keystrokes`, [`crate::install_key_intercept`])를 쓴다.
//! - 글자 입력(한글 조합 포함)은 입력기 경로(`EntityInputHandler`)로 들어온다.
//! - 사용자가 낸 입력만 셸에 간다. 이 패널에는 AI·스크립트가 쓰는 입력 경로가 없다.

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem},
    tooltip::Tooltip,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::chrome::{self, Bar, EmptyState};
use lumi_terminal::{SearchInfo, CursorKind, Frame, Modes, SelectionKind, Session, SessionConfig, SessionEvent, env, keys, shells};
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout::{self, IconSize, RADIUS_MINI};

use super::palette::Palette;
use super::plan;
use super::routing::{self, Route};
use super::scrollbar;

/// 터미널 스크롤바 치수: 공용 스크롤바(`gpui_base::Scrollbar`)와 같다 — 막대 폭 6·안쪽 여백 4·최소 길이 48·누르는 띠 16.
const SCROLLBAR_THUMB_W: f32 = 6.0;
const SCROLLBAR_INSET: f32 = 4.0;
const SCROLLBAR_MIN_THUMB: f32 = 48.0;
const SCROLLBAR_HIT_W: f32 = 16.0;

/// 패널 손잡이(키 가로채기·명령이 찾는다).
pub struct TerminalPanelHandle(pub WeakEntity<TerminalPanel>);

impl Global for TerminalPanelHandle {}

/// 깜빡임 간격.
const BLINK: Duration = Duration::from_millis(530);

/// 마지막에 그린 격자의 자리(마우스 좌표 → 칸).
#[derive(Clone, Copy, Debug)]
struct Surface {
    /// 격자 왼쪽 위(안쪽 여백 안).
    origin: Point<Pixels>,
    cell_w: Pixels,
    cell_h: Pixels,
    cols: usize,
    rows: usize,
    /// 캐럿 칸(입력기 창 자리).
    cursor: Option<(usize, usize)>,
    /// 격자를 그린 영역 전체(스크롤바 자리).
    bounds: Bounds<Pixels>,
    /// 스크롤바가 있을 때 (화면 줄 수, 스크롤백 줄 수, 올려 본 줄 수). 대체 화면·스크롤백 없음이면 `None`.
    scroll: Option<(usize, usize, usize)>,
}

/// 터미널 하나.
struct Pane {
    id: u64,
    /// 셸 이름(칩 제목의 기본).
    shell_name: String,
    /// 셸이 보고한 제목(OSC).
    title: Option<String>,
    config: SessionConfig,
    session: Option<Rc<Session>>,
    /// 끝났으면 종료 코드(알 수 없으면 안쪽 `None`).
    exit: Option<Option<i32>>,
    bell: bool,
    /// 입력기 조합 중인 글.
    marked: Option<String>,
    /// 확정한 글이 셸에 에코되기 전까지 조합 미리 보기를 옮길 칸 수(에코 없는 TUI 대비, Delphi `FLastCursorX` 미리 전진).
    ime_advance: usize,
    /// 시작 실패 이유.
    error: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    /// 스크롤바 막대 끌기(막대 위쪽에서 잡은 곳까지의 거리).
    Thumb(f32),
    /// 글 선택 끌기.
    Select,
    /// 마우스 보고 끌기(단추 번호).
    Report(u8),
}

/// 찾기 줄.
struct FindBar {
    input: Entity<InputState>,
    case: bool,
    info: SearchInfo,
    _sub: Subscription,
}

pub struct TerminalPanel {
    find: Option<FindBar>,
    focus: FocusHandle,
    panes: Vec<Pane>,
    active: usize,
    next_id: u64,
    events: tokio::sync::mpsc::UnboundedSender<(u64, SessionEvent)>,
    _pump: Task<()>,
    _blink: Task<()>,
    surface: Rc<Cell<Option<Surface>>>,
    blink_on: bool,
    drag: Option<Drag>,
    /// 휠 픽셀 누적(트랙패드).
    wheel_px: f32,
    /// 첫 터미널을 자동으로 열어 봤는가.
    auto_started: bool,
    shells: Vec<shells::ShellInfo>,
    /// 터미널을 열기 전 초점(토글로 닫으면 돌려준다).
    return_focus: Option<WeakFocusHandle>,
}

impl TerminalPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(u64, SessionEvent)>();
        let pump = cx.spawn(async move |this, cx| {
            while let Some(first) = rx.recv().await {
                let mut batch = vec![first];
                while let Ok(more) = rx.try_recv() {
                    batch.push(more);
                }
                let alive = this.update(cx, |this, cx| {
                    for (id, ev) in batch {
                        this.on_event(id, ev, cx);
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        let blink = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(BLINK).await;
                let alive = this.update(cx, |this, cx| {
                    this.blink_on = !this.blink_on;
                    if this.should_blink(cx) {
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        Self {
            focus: cx.focus_handle(),
            panes: Vec::new(),
            active: 0,
            next_id: 1,
            events: tx,
            _pump: pump,
            _blink: blink,
            surface: Rc::new(Cell::new(None)),
            blink_on: true,
            drag: None,
            wheel_px: 0.0,
            auto_started: false,
            shells: shells::detect(),
            return_focus: None,
            find: None,
        }
    }

    /// 초점을 터미널로.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    /// 열 때: 직전 초점을 기억하고 터미널에 초점을 준다.
    pub fn focus_from(&mut self, prev: Option<WeakFocusHandle>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.contains_focused(window, cx) {
            self.return_focus = prev;
        }
        self.focus.focus(window, cx);
    }

    /// 닫을 때: 기억해 둔 직전 초점(한 번만).
    pub fn take_return_focus(&mut self) -> Option<WeakFocusHandle> {
        self.return_focus.take()
    }

    // ── 찾기 ──

    /// 찾기 줄을 연다(이미 열려 있으면 입력란에 초점). 터미널에서 고른 한 줄 글이 있으면 미리 채운다.
    pub fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(f) = &self.find {
            let h = f.input.read(cx).focus_handle(cx);
            window.focus(&h, cx);
            return;
        }
        let input = lumi_shell::search_input_state(t!("terminal.find.placeholder"), window, cx);
        let prefill = self
            .active_session()
            .and_then(|s| s.selection_text())
            .filter(|t| !t.contains(['\n', '\r']) && t.chars().count() <= 200);
        if let Some(t) = prefill {
            input.update(cx, |s, cx| s.set_value(t, window, cx));
        }
        let sub = cx.subscribe(&input, |this, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                this.run_find(cx);
            }
        });
        let h = input.read(cx).focus_handle(cx);
        self.find = Some(FindBar { input, case: false, info: SearchInfo::default(), _sub: sub });
        window.focus(&h, cx);
        self.run_find(cx);
    }

    /// 입력란 글로 찾는다(정규식 특수 문자는 글자 그대로).
    fn run_find(&mut self, cx: &mut Context<Self>) {
        let Some(f) = &self.find else { return };
        let (query, case) = (f.input.read(cx).value().to_string(), f.case);
        let info = self.active_session().map(|s| s.set_search(&query, case)).unwrap_or_default();
        if let Some(f) = self.find.as_mut() {
            f.info = info;
        }
        cx.notify();
    }

    /// 다음(`forward`)·이전 일치로.
    pub fn find_step(&mut self, forward: bool, cx: &mut Context<Self>) {
        if self.find.is_none() {
            return;
        }
        let info = self.active_session().map(|s| s.search_step(forward)).unwrap_or_default();
        if let Some(f) = self.find.as_mut() {
            f.info = info;
        }
        cx.notify();
    }

    fn toggle_find_case(&mut self, cx: &mut Context<Self>) {
        if let Some(f) = self.find.as_mut() {
            f.case = !f.case;
        }
        self.run_find(cx);
    }

    /// 찾기 줄을 닫고 강조를 지운 뒤 초점을 터미널로.
    pub fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.find.take().is_none() {
            return;
        }
        for p in &self.panes {
            if let Some(s) = &p.session {
                s.clear_search();
            }
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// 찾기 줄이 열린 채 터미널 말고 찾기 줄에 초점이 있을 때의 키. 셸로는 아무것도 보내지 않는다.
    fn find_key(&mut self, ks: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let m = ks.modifiers;
        match ks.key.as_str() {
            "escape" if !m.control && !m.alt => {
                self.close_find(window, cx);
                true
            }
            "enter" | "f3" if !m.control && !m.alt => {
                self.find_step(!m.shift, cx);
                true
            }
            "f" if m.control && m.shift && !m.alt => {
                self.open_find(window, cx);
                true
            }
            _ => false,
        }
    }

    /// 활동 터미널이 바뀌거나 다시 시작했을 때 같은 글로 다시 찾는다.
    fn reapply_find(&mut self, cx: &mut Context<Self>) {
        if self.find.is_some() {
            self.run_find(cx);
        }
    }

    #[doc(hidden)]
    pub fn find_info_for_test(&self) -> Option<SearchInfo> {
        self.find.as_ref().map(|f| f.info)
    }

    #[doc(hidden)]
    pub fn find_input_for_test(&self) -> Option<Entity<InputState>> {
        self.find.as_ref().map(|f| f.input.clone())
    }

    // ── 스크롤바 ──

    /// 스크롤바 위(오른쪽 가장자리 띠)를 눌렀는가: 막대 모양과 눌린 곳.
    fn scrollbar_hit(&self, pos: Point<Pixels>) -> Option<(scrollbar::Geom, scrollbar::Hit)> {
        let s = self.surface.get()?;
        let (rows, history, offset) = s.scroll?;
        let b = s.bounds;
        // 누르는 띠 = 다른 스크롤바와 같은 폭(`SCROLLBAR_HIT_W`)
        if pos.x < b.right() - px_f(SCROLLBAR_HIT_W).max(s.cell_w) || pos.x > b.right() || pos.y < b.top() || pos.y > b.bottom() {
            return None;
        }
        let g = scrollbar::geometry(f32::from(b.size.height), rows, history, offset, SCROLLBAR_MIN_THUMB)?;
        Some((g, scrollbar::hit(&g, f32::from(pos.y - b.top()))))
    }

    #[doc(hidden)]
    pub fn scrollbar_for_test(&self) -> Option<(Bounds<Pixels>, usize, usize, usize, Pixels)> {
        let s = self.surface.get()?;
        let (rows, history, offset) = s.scroll?;
        Some((s.bounds, rows, history, offset, s.cell_w))
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }

    /// 터미널 수.
    pub fn count(&self) -> usize {
        self.panes.len()
    }

    /// 고른 터미널이 돌고 있다.
    pub fn has_live_session(&self) -> bool {
        self.panes.get(self.active).is_some_and(|p| p.session.is_some() && p.exit.is_none())
    }

    fn prefs(cx: &App) -> crate::TerminalOptions {
        crate::options(cx)
    }

    fn should_blink(&self, cx: &App) -> bool {
        self.has_live_session() && Self::prefs(cx).cursor_blink
    }

    // ── 세션 ──

    /// 새 터미널(설정의 셸, 또는 지정한 셸 id). 실패하면 그 이유를 칩에 남긴다.
    pub fn new_terminal(&mut self, shell: Option<&str>, cx: &mut Context<Self>) {
        let prefs = Self::prefs(cx);
        let setting = shell.unwrap_or(&prefs.shell).to_string();
        let id = self.next_id;
        self.next_id += 1;
        let (cols, rows, cell_w, cell_h) = match self.surface.get() {
            Some(s) => (s.cols as u16, s.rows as u16, f32::from(s.cell_w) as u16, f32::from(s.cell_h) as u16),
            None => (80, 24, 8, 16),
        };
        let resolved = shells::resolve(&setting);
        let pane = match resolved {
            Ok(info) => {
                // 기본 환경 + 앱이 덧붙이는 변수(비밀 없음, 같은 이름이면 앱 값이 이긴다)
                let start = crate::start_spec(cx);
                let mut env_list = env::base_env_for(crate::program_name(cx));
                env_list.extend(start.env);
                let cwd = start.cwd;
                let config = SessionConfig {
                    shell: info.clone(),
                    cwd,
                    env: env_list,
                    scrollback: prefs.scrollback,
                    cols: cols.max(2),
                    rows: rows.max(1),
                    cell_w: cell_w.max(1),
                    cell_h: cell_h.max(1),
                };
                let mut pane = Pane {
                    id,
                    shell_name: info.name.clone(),
                    title: None,
                    config: config.clone(),
                    session: None,
                    exit: None,
                    bell: false,
                    marked: None,
                    ime_advance: 0,
                    error: None,
                };
                match self.spawn_session(id, config) {
                    Ok(s) => pane.session = Some(s),
                    Err(e) => pane.error = Some(e),
                }
                pane
            }
            Err(e) => Pane {
                id,
                shell_name: setting.clone(),
                title: None,
                config: SessionConfig {
                    shell: shells::ShellInfo { id: setting.clone(), name: setting, program: Default::default(), args: Vec::new() },
                    cwd: None,
                    env: Vec::new(),
                    scrollback: prefs.scrollback,
                    cols: 80,
                    rows: 24,
                    cell_w: 8,
                    cell_h: 16,
                },
                session: None,
                exit: None,
                bell: false,
                marked: None,
                ime_advance: 0,
                error: Some(e),
            },
        };
        self.panes.push(pane);
        self.active = self.panes.len() - 1;
        cx.notify();
    }

    fn spawn_session(&self, id: u64, config: SessionConfig) -> Result<Rc<Session>, String> {
        let tx = self.events.clone();
        let listener: lumi_terminal::Listener = std::sync::Arc::new(move |ev| {
            let _ = tx.send((id, ev));
        });
        Session::spawn(config, listener).map(Rc::new)
    }

    /// 열 때 시작 폴더 맞추기(앱이 부른다): 지금 시작 폴더(`TerminalHost::start`)와 같은 폴더에서 시작한 터미널이 있으면 그것을 고르고,
    /// 없으면 그 폴더에서 새 터미널을 연다(폴더마다 하나씩만 쌓인다). 터미널이 하나도 없으면 아무것도 하지 않는다(처음 보일 때 자동 시작이 한다).
    pub fn follow_start_dir(&mut self, cx: &mut Context<Self>) {
        if self.panes.is_empty() {
            return;
        }
        let Some(dir) = crate::start_spec(cx).cwd else { return };
        if self.panes.get(self.active).is_some_and(|p| p.config.cwd.as_ref() == Some(&dir)) {
            return;
        }
        match self.panes.iter().position(|p| p.config.cwd.as_ref() == Some(&dir)) {
            Some(ix) => self.select(ix, cx),
            None => self.new_terminal(None, cx),
        }
    }

    /// 끝난 터미널을 같은 설정으로 다시 시작한다.
    pub fn restart(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get(ix) else { return };
        let (old_id, config) = (pane.id, pane.config.clone());
        let _ = old_id;
        let id = self.next_id;
        self.next_id += 1;
        let result = if config.shell.program.as_os_str().is_empty() {
            shells::resolve(&config.shell.id).map_err(|e| e.to_string()).and_then(|info| {
                let mut c = config.clone();
                c.shell = info;
                self.spawn_session(id, c)
            })
        } else {
            self.spawn_session(id, config)
        };
        let pane = &mut self.panes[ix];
        pane.id = id;
        pane.title = None;
        pane.exit = None;
        pane.bell = false;
        pane.marked = None;
        pane.ime_advance = 0;
        match result {
            Ok(s) => {
                pane.session = Some(s);
                pane.error = None;
            }
            Err(e) => {
                pane.session = None;
                pane.error = Some(e);
            }
        }
        cx.notify();
    }

    /// 터미널을 닫는다(돌고 있는 셸과 그 자식은 끝난다).
    pub fn close(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix >= self.panes.len() {
            return;
        }
        self.panes.remove(ix);
        if self.active >= self.panes.len() {
            self.active = self.panes.len().saturating_sub(1);
        } else if ix < self.active {
            self.active -= 1;
        }
        self.drag = None;
        self.reapply_find(cx);
        cx.notify();
    }

    pub fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.panes.len() && ix != self.active {
            self.active = ix;
            self.drag = None;
            self.reapply_find(cx);
            cx.notify();
        }
        if let Some(p) = self.panes.get_mut(self.active) {
            p.bell = false;
        }
    }

    fn on_event(&mut self, id: u64, ev: SessionEvent, cx: &mut Context<Self>) {
        let changed = matches!(ev, SessionEvent::Changed);
        // 찾기 줄이 열려 있으면 새 출력으로 줄 번호가 밀렸을 수 있어 같은 글로 다시 찾는다
        if changed && self.find.is_some() && self.panes.get(self.active).is_some_and(|p| p.id == id) {
            if let Some(info) = self.active_session().map(|s| s.refresh_search()) {
                if let Some(f) = self.find.as_mut() {
                    f.info = info;
                }
            }
        }
        let Some(pane) = self.panes.iter_mut().find(|p| p.id == id) else { return };
        match ev {
            // 셸이 무언가 그렸다 = 확정한 글의 에코가 커서를 옮겼을 수 있다
            SessionEvent::Changed => pane.ime_advance = 0,
            SessionEvent::Title(t) => pane.title = Some(clean_title(&t)).filter(|t| !t.is_empty() && !looks_like_program_path(t)),
            SessionEvent::ResetTitle => pane.title = None,
            SessionEvent::Bell => {
                pane.bell = true;
            }
            SessionEvent::Exited(code) => pane.exit = Some(code),
        }
        cx.notify();
    }

    fn active_session(&self) -> Option<Rc<Session>> {
        let p = self.panes.get(self.active)?;
        if p.exit.is_some() {
            return None;
        }
        p.session.clone()
    }

    // ── 입력 ──

    /// 키 가로채기에서 부른다. 처리했으면 `true`(앱 단축키로 가지 않는다).
    pub fn on_keystroke(&mut self, ks: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // 찾기 줄에 초점이 있으면(터미널 문맥 안이라 가로채기에 들어온다) 셸로 아무것도 보내지 않고 찾기 키만 처리한다
        if self.find.is_some() && !self.focus.is_focused(window) {
            return self.find_key(ks, window, cx);
        }
        if self.find.is_some() && ks.key == "f3" && !ks.modifiers.control && !ks.modifiers.alt {
            self.find_step(!ks.modifiers.shift, cx);
            return true;
        }
        let m = routing::M {
            ctrl: ks.modifiers.control,
            alt: ks.modifiers.alt,
            shift: ks.modifiers.shift,
            platform: ks.modifiers.platform,
        };
        // 조합 중에는 조합을 편집하는 키를 가로채지 않는다(Delphi `FComposing`: 입력기가 Backspace 로 자모를 지우고, Enter 로
        // 확정하고, Esc 로 취소해야 한다). Windows 는 이런 키를 입력기가 먼저 먹지만 macOS·Linux 는 앱 키 처리가 먼저일 수 있다.
        if self.panes.get(self.active).is_some_and(|p| p.marked.is_some())
            && !ks.modifiers.control
            && !ks.modifiers.alt
            && is_composition_key(&ks.key)
        {
            return false;
        }
        let modes = self.active_session().map(|s| s.modes()).unwrap_or_default();
        match routing::route_with(&ks.key, m, modes.alt_screen, crate::pass_keys(cx)) {
            Route::App => false,
            Route::Ignore => true,
            Route::Copy => {
                self.copy(cx);
                true
            }
            Route::Paste => {
                self.paste_request(cx);
                true
            }
            Route::Find => {
                self.open_find(window, cx);
                true
            }
            Route::SelectAll => {
                if let Some(s) = self.active_session() {
                    s.select_all();
                    cx.notify();
                }
                true
            }
            Route::ScrollPage { up } => {
                if let Some(s) = self.active_session() {
                    s.scroll_page(up);
                    cx.notify();
                }
                true
            }
            Route::ScrollEdge { top } => {
                if let Some(s) = self.active_session() {
                    if top {
                        s.set_display_offset(usize::MAX);
                    } else {
                        s.scroll_to_bottom();
                    }
                    cx.notify();
                }
                true
            }
            Route::Shell => {
                // AltGr(Ctrl+Alt) 로 만든 글자는 글자 입력 경로로
                if m.ctrl && m.alt && ks.key_char.as_deref().is_some_and(|c| !c.is_empty() && !c.chars().all(char::is_control)) {
                    return false;
                }
                let Some(session) = self.active_session() else {
                    // 끝났거나 시작 못 한 터미널: 키를 먹기만 한다(앱 단축키로 새지 않게). 글자 입력은 무시된다.
                    return !(ks.key_char.is_some() && !m.ctrl && !m.alt);
                };
                let mods = keys::Mods { shift: m.shift, ctrl: m.ctrl, alt: m.alt };
                match keys::encode_key(&ks.key, ks.key_char.as_deref(), mods, modes.app_cursor) {
                    Some(bytes) => {
                        session.send_bytes(bytes);
                        self.blink_on = true;
                        if let Some(p) = self.panes.get_mut(self.active) {
                            p.bell = false;
                        }
                        cx.notify();
                        true
                    }
                    None => false,
                }
            }
        }
    }

    pub fn copy(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.active_session() else { return };
        if let Some(text) = s.selection_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    /// 붙여넣기. 여러 줄이면 설정에 따라 먼저 묻는다.
    pub fn paste_request(&mut self, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) else { return };
        if text.is_empty() || self.active_session().is_none() {
            return;
        }
        if Self::prefs(cx).confirm_paste && keys::is_multiline(&text) {
            let lines = text.trim_end_matches(['\r', '\n']).lines().count();
            let weak = cx.entity().downgrade();
            cx.defer(move |cx| {
                let Some(window) = cx.active_window() else { return };
                let _ = window.update(cx, |_, window, cx| {
                    lumi_shell::confirm::open_destructive(
                        crate::HELP_CONTEXT,
                        window,
                        cx,
                        move |alert, _, _| {
                            alert.title(t!("terminal.paste.title")).description(t!("terminal.paste.message", lines = lines as i64))
                        },
                        || t!("terminal.paste.ok").into(),
                        {
                            let (weak, text) = (weak.clone(), text.clone());
                            move |_, cx| {
                                let _ = weak.update(cx, |p, cx| p.paste_now(&text, cx));
                            }
                        },
                    );
                });
            });
        } else {
            self.paste_now(&text, cx);
        }
    }

    pub fn paste_now(&mut self, text: &str, cx: &mut Context<Self>) {
        let Some(s) = self.active_session() else { return };
        let bracketed = s.modes().bracketed_paste;
        s.send_bytes(keys::paste_bytes(text, bracketed));
        cx.notify();
    }

    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.active_session() {
            s.select_all();
            cx.notify();
        }
    }

    pub fn clear_scrollback(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.active_session() {
            s.clear_scrollback();
            cx.notify();
        }
    }

    // ── 마우스 ──

    /// 화면 좌표 → (열, 행, 칸 오른쪽 절반인가). `clamp`면 격자 밖도 가장자리 칸으로.
    fn cell_at(&self, pos: Point<Pixels>, clamp: bool) -> Option<(usize, usize, bool)> {
        let s = self.surface.get()?;
        let x = f32::from(pos.x - s.origin.x) / f32::from(s.cell_w);
        let y = f32::from(pos.y - s.origin.y) / f32::from(s.cell_h);
        if !clamp && (x < 0.0 || y < 0.0 || x >= s.cols as f32 || y >= s.rows as f32) {
            return None;
        }
        let col = (x.floor().max(0.0) as usize).min(s.cols.saturating_sub(1));
        let row = (y.floor().max(0.0) as usize).min(s.rows.saturating_sub(1));
        Some((col, row, x.fract() >= 0.5))
    }

    fn report(&self, session: &Session, button: u8, kind: keys::MouseKind, m: &Modifiers, col: usize, row: usize) {
        let modes = session.modes();
        let mods = keys::Mods { shift: m.shift, ctrl: m.control, alt: m.alt };
        if let Some(bytes) = keys::encode_mouse(modes.sgr_mouse, button, kind, mods, col, row) {
            session.write(bytes);
        }
    }

    fn on_mouse_down(&mut self, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        if let Some(p) = self.panes.get_mut(self.active) {
            p.bell = false;
        }
        let Some(session) = self.active_session() else { return };
        // 스크롤바: 막대를 잡아 끌고, 막대 바깥은 한 화면씩
        if ev.button == MouseButton::Left {
            if let Some((_, hit)) = self.scrollbar_hit(ev.position) {
                match hit {
                    scrollbar::Hit::Thumb { grab } => self.drag = Some(Drag::Thumb(grab)),
                    scrollbar::Hit::PageUp => session.scroll_page(true),
                    scrollbar::Hit::PageDown => session.scroll_page(false),
                }
                cx.notify();
                return;
            }
        }
        let Some((col, row, right)) = self.cell_at(ev.position, false) else { return };
        let modes: Modes = session.modes();
        let button = match ev.button {
            MouseButton::Left => 0,
            MouseButton::Middle => 1,
            MouseButton::Right => 2,
            _ => return,
        };
        // 마우스 보고 모드(Shift 를 누르면 선택으로 돌아간다)
        if modes.mouse_report && !ev.modifiers.shift {
            self.report(&session, button, keys::MouseKind::Press, &ev.modifiers, col, row);
            self.drag = Some(Drag::Report(button));
            return;
        }
        match ev.button {
            MouseButton::Left => {
                let kind = match ev.click_count {
                    0 | 1 => {
                        if ev.modifiers.alt {
                            SelectionKind::Block
                        } else {
                            SelectionKind::Simple
                        }
                    }
                    2 => SelectionKind::Word,
                    _ => SelectionKind::Line,
                };
                session.selection_start(col, row, right, kind);
                self.drag = Some(Drag::Select);
                cx.notify();
            }
            MouseButton::Middle => self.paste_request(cx),
            _ => {}
        }
    }

    fn on_mouse_move(&mut self, ev: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(drag) = self.drag else { return };
        if ev.pressed_button.is_none() {
            self.drag = None;
            return;
        }
        let Some(session) = self.active_session() else { return };
        if let Drag::Thumb(grab) = drag {
            if let Some(s) = self.surface.get() {
                if let Some((rows, history, offset)) = s.scroll {
                    let track = f32::from(s.bounds.size.height);
                    if let Some(g) = scrollbar::geometry(track, rows, history, offset, SCROLLBAR_MIN_THUMB) {
                        let top = f32::from(ev.position.y - s.bounds.top()) - grab;
                        session.set_display_offset(scrollbar::offset_for_top(&g, top, history));
                        cx.notify();
                    }
                }
            }
            return;
        }
        let Some((col, row, right)) = self.cell_at(ev.position, true) else { return };
        match drag {
            Drag::Thumb(_) => {}
            Drag::Select => {
                // 격자 위·아래로 벗어나면 스크롤하며 고른다
                if let Some(s) = self.surface.get() {
                    if ev.position.y < s.origin.y {
                        session.scroll(1);
                    } else if ev.position.y > s.origin.y + s.cell_h * s.rows as f32 {
                        session.scroll(-1);
                    }
                }
                session.selection_update(col, row, right);
                cx.notify();
            }
            Drag::Report(button) => {
                let modes = session.modes();
                if modes.mouse_drag || modes.mouse_motion {
                    self.report(&session, button, keys::MouseKind::Drag, &ev.modifiers, col, row);
                }
            }
        }
    }

    fn on_mouse_up(&mut self, ev: &MouseUpEvent, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else { return };
        let Some(session) = self.active_session() else { return };
        if let Drag::Report(button) = drag {
            if let Some((col, row, _)) = self.cell_at(ev.position, true) {
                self.report(&session, button, keys::MouseKind::Release, &ev.modifiers, col, row);
            }
        }
        cx.notify();
    }

    fn on_scroll(&mut self, ev: &ScrollWheelEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.active_session() else { return };
        let Some(s) = self.surface.get() else { return };
        let delta = ev.delta.pixel_delta(s.cell_h).y;
        self.wheel_px += f32::from(delta);
        let lines = (self.wheel_px / f32::from(s.cell_h)).trunc() as i32;
        if lines == 0 {
            return;
        }
        self.wheel_px -= lines as f32 * f32::from(s.cell_h);
        let modes = session.modes();
        let up = lines > 0;
        let count = lines.unsigned_abs() as usize;
        if modes.mouse_report && !ev.modifiers.shift {
            if let Some((col, row, _)) = self.cell_at(ev.position, true) {
                let kind = if up { keys::MouseKind::WheelUp } else { keys::MouseKind::WheelDown };
                for _ in 0..count {
                    self.report(&session, 0, kind, &ev.modifiers, col, row);
                }
            }
        } else if modes.alt_screen && modes.alternate_scroll {
            let key = if up { "up" } else { "down" };
            for _ in 0..count {
                if let Some(b) = keys::encode_key(key, None, keys::Mods::default(), modes.app_cursor) {
                    session.write(b);
                }
            }
        } else {
            session.scroll(lines);
        }
        let _ = window;
        cx.notify();
    }

    // ── 시험용 ──

    #[doc(hidden)]
    pub fn session_for_test(&self) -> Option<Rc<Session>> {
        self.panes.get(self.active).and_then(|p| p.session.clone())
    }

    #[doc(hidden)]
    pub fn pane_count_for_test(&self) -> usize {
        self.panes.len()
    }

    #[doc(hidden)]
    pub fn exit_for_test(&self, ix: usize) -> Option<Option<i32>> {
        self.panes.get(ix).and_then(|p| p.exit)
    }

    #[doc(hidden)]
    pub fn error_for_test(&self) -> Option<String> {
        self.panes.get(self.active).and_then(|p| p.error.clone())
    }

    #[doc(hidden)]
    pub fn marked_for_test(&self) -> Option<String> {
        self.panes.get(self.active).and_then(|p| p.marked.clone())
    }

    #[doc(hidden)]
    pub fn ime_advance_for_test(&self) -> usize {
        self.panes.get(self.active).map_or(0, |p| p.ime_advance)
    }

    #[doc(hidden)]
    pub fn active_for_test(&self) -> usize {
        self.active
    }
}

/// 셸이 처음에 제목으로 내보내는 실행 파일 경로(cmd 는 `C:\WINDOWS\system32\cmd.exe`)는 칩 제목으로 쓰지 않는다.
fn looks_like_program_path(t: &str) -> bool {
    let lower = t.trim().to_lowercase();
    lower.ends_with(".exe") && (lower.contains('\\') || lower.contains('/'))
}

/// 조합을 편집하는 키(입력기 몫). 조합 중에는 앱이 가로채지 않는다.
fn is_composition_key(key: &str) -> bool {
    matches!(
        key,
        "backspace" | "enter" | "escape" | "space" | "left" | "right" | "up" | "down" | "home" | "end" | "delete"
    )
}

/// 조합 미리 보기가 시작할 칸: 커서에서 `advance`칸 뒤, 줄 끝을 넘으면 다음 줄 처음(마지막 줄이면 마지막 줄에 머문다).
pub(crate) fn preview_start(col: usize, row: usize, advance: usize, cols: usize, rows: usize) -> (usize, usize) {
    let cols = cols.max(1);
    let total = col + advance;
    let (r, c) = (row + total / cols, total % cols);
    if r >= rows { (c, rows.saturating_sub(1)) } else { (c, r) }
}

/// 셸이 보고한 제목의 정리: 제어 문자를 지우고 너무 길면 자른다.
fn clean_title(t: &str) -> String {
    let s: String = t.chars().filter(|c| !c.is_control()).collect();
    let s = s.trim().to_string();
    if s.chars().count() > 60 { s.chars().take(60).collect::<String>() + "…" } else { s }
}

impl Focusable for TerminalPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

// ── 입력기(IME) ──

impl EntityInputHandler for TerminalPanel {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let marked = self.panes.get(self.active)?.marked.clone()?;
        let u16s: Vec<u16> = marked.encode_utf16().collect();
        let end = range.end.min(u16s.len());
        let start = range.start.min(end);
        *actual = Some(start..end);
        Some(String::from_utf16_lossy(&u16s[start..end]))
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        let len = self.panes.get(self.active).and_then(|p| p.marked.as_ref()).map_or(0, |m| m.encode_utf16().count());
        Some(UTF16Selection { range: len..len, reversed: false })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let m = self.panes.get(self.active)?.marked.as_ref()?;
        Some(0..m.encode_utf16().count())
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(p) = self.panes.get_mut(self.active) {
            p.marked = None;
        }
        cx.notify();
    }

    fn replace_text_in_range(&mut self, _: Option<Range<usize>>, text: &str, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(p) = self.panes.get_mut(self.active) {
            p.marked = None;
        }
        if let Some(s) = self.active_session() {
            // 줄바꿈 글자는 Enter 로 간다(키 가로채기가 먼저 받으므로 여기 오는 건 붙여넣은 글자 등)
            let text: String = text.chars().filter(|c| !c.is_control() || *c == '\t').collect();
            if !text.is_empty() {
                // 에코가 오기 전에 다음 조합이 시작돼도 겹치지 않게 미리 전진해 둔다
                let width: usize = text.chars().map(lumi_terminal::char_width).sum();
                if let Some(p) = self.panes.get_mut(self.active) {
                    p.ime_advance += width;
                }
                s.send_text(&text);
            }
        }
        self.blink_on = true;
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        new_text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(p) = self.panes.get_mut(self.active) {
            p.marked = Some(new_text.to_string()).filter(|t| !t.is_empty());
        }
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let s = self.surface.get()?;
        let (col, row) = s.cursor?;
        let _ = (range, element_bounds);
        Some(Bounds::new(
            point(s.origin.x + s.cell_w * col as f32, s.origin.y + s.cell_h * row as f32),
            size(s.cell_w, s.cell_h),
        ))
    }

    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }

    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        self.has_live_session()
    }
}

// ── 그리기 ──

/// 그리기 준비 결과(prepaint → paint).
struct Prepared {
    frame: Frame,
    plan: plan::Plan,
    palette: Palette,
    font: Font,
    font_size: Pixels,
    origin: Point<Pixels>,
    cell_w: Pixels,
    cell_h: Pixels,
    cursor: Option<lumi_terminal::CursorInfo>,
    marked: Option<String>,
    advance: usize,
    underline_thickness: Pixels,
}

#[allow(clippy::too_many_arguments)]
fn prepare(
    bounds: Bounds<Pixels>,
    session: &Session,
    marked: Option<String>,
    advance: usize,
    focus: &FocusHandle,
    surface: &Cell<Option<Surface>>,
    cursor_visible: bool,
    pad: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> Prepared {
    let font = Font { family: lumi_theme::mono_font_family(cx), ..Font::default() };
    // 설정 글꼴 크기(없으면 편집기 글꼴 크기 — 확대·축소를 따른다)
    let font_size = crate::options(cx).font_size.map(px).unwrap_or_else(|| lumi_theme::mono_font_size(cx));
    let (cell_w, cell_h) = {
        let ts = window.text_system();
        let id = ts.resolve_font(&font);
        let w = ts.advance(id, font_size, 'm').map(|s| s.width).unwrap_or(font_size * 0.6);
        (w, (font_size * 1.35).round())
    };
    let origin = point(bounds.origin.x + pad, bounds.origin.y + pad);
    let inner_w = (bounds.size.width - pad * 2.0).max(cell_w * 2.0);
    let inner_h = (bounds.size.height - pad * 2.0).max(cell_h);
    let cols = (f32::from(inner_w) / f32::from(cell_w)).floor().max(2.0) as u16;
    let rows = (f32::from(inner_h) / f32::from(cell_h)).floor().max(1.0) as u16;
    session.resize(cols, rows, f32::from(cell_w) as u16, f32::from(cell_h) as u16);
    let focused = focus.is_focused(window);
    let frame = session.frame(focused);
    let palette = Palette::of(cx);
    // 조합 중에는 커서를 그리지 않는다(밑줄 친 조합 글이 커서 자리를 대신한다)
    let draw_cursor = frame
        .cursor
        .filter(|c| marked.is_none() && (!focused || cursor_visible || c.kind == CursorKind::HollowBlock));
    let plan = plan::plan(&frame, &palette, draw_cursor.filter(|c| c.kind == CursorKind::Block));
    surface.set(Some(Surface {
        origin,
        cell_w,
        cell_h,
        cols: frame.cols,
        rows: frame.rows,
        cursor: frame.cursor.map(|c| preview_start(c.col, c.row, advance, frame.cols, frame.rows)),
        bounds,
        scroll: (!frame.modes.alt_screen && frame.history > 0).then_some((frame.rows, frame.history, frame.display_offset)),
    }));
    Prepared {
        frame,
        plan,
        palette,
        font,
        font_size,
        origin,
        cell_w,
        cell_h,
        cursor: draw_cursor,
        marked,
        advance,
        underline_thickness: layout::LINE,
    }
}

fn px_f(v: f32) -> Pixels {
    Pixels::from(v)
}

fn paint_surface(
    bounds: Bounds<Pixels>,
    prep: Prepared,
    entity: &Entity<TerminalPanel>,
    focus: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
) {
    let Prepared { frame, plan, palette, font, font_size, origin, cell_w, cell_h, cursor, marked, advance, underline_thickness } = prep;
    window.paint_quad(fill(bounds, palette.bg));
    window.handle_input(focus, ElementInputHandler::new(bounds, entity.clone()), cx);

    // 마우스 끌기·놓기는 격자 밖에서도 받는다
    window.on_mouse_event({
        let entity = entity.clone();
        move |ev: &MouseMoveEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture {
                entity.update(cx, |p, cx| p.on_mouse_move(ev, cx));
            }
        }
    });
    window.on_mouse_event({
        let entity = entity.clone();
        move |ev: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture {
                entity.update(cx, |p, cx| p.on_mouse_up(ev, cx));
            }
        }
    });

    let at = |col: usize, row: usize| point(origin.x + cell_w * col as f32, origin.y + cell_h * row as f32);

    for bg in &plan.bgs {
        window.paint_quad(fill(Bounds::new(at(bg.col, bg.row), size(cell_w * bg.cells as f32, cell_h)), bg.color));
    }

    for run in &plan.texts {
        let text: SharedString = run.text.clone().into();
        let tr = TextRun {
            len: text.len(),
            font: Font {
                weight: if run.bold { FontWeight::BOLD } else { FontWeight::NORMAL },
                style: if run.italic { FontStyle::Italic } else { FontStyle::Normal },
                ..font.clone()
            },
            color: run.fg,
            background_color: None,
            underline: run.underline.then_some(UnderlineStyle { thickness: underline_thickness, color: Some(run.fg), wavy: false }),
            strikethrough: run.strike.then_some(StrikethroughStyle { thickness: underline_thickness, color: Some(run.fg) }),
        };
        let force = if run.wide { cell_w * 2.0 } else { cell_w };
        let shaped = window.text_system().shape_line(text, font_size, &[tr], Some(force));
        let _ = shaped.paint(at(run.col, run.row), cell_h, TextAlign::Left, None, window, cx);
    }

    // 블록이 아닌 커서
    if let Some(c) = cursor {
        let cell_bounds = Bounds::new(at(c.col, c.row), size(cell_w, cell_h));
        match c.kind {
            CursorKind::Block => {}
            CursorKind::HollowBlock => window.paint_quad(outline(cell_bounds, palette.cursor, BorderStyle::Solid)),
            CursorKind::Underline => {
                let h = (cell_h * 0.12).max(layout::LINE);
                window.paint_quad(fill(
                    Bounds::new(point(cell_bounds.origin.x, cell_bounds.origin.y + cell_h - h), size(cell_w, h)),
                    palette.cursor,
                ));
            }
            CursorKind::Beam => {
                let w = (cell_w * 0.15).max(layout::LINE);
                window.paint_quad(fill(Bounds::new(cell_bounds.origin, size(w, cell_h)), palette.cursor));
            }
        }
    }

    // 입력기 조합 글(밑줄). 커서 자리에서 시작한다.
    if let (Some(text), Some(c)) = (marked.as_deref(), frame.cursor) {
        let (mut col, row) = preview_start(c.col, c.row, advance, frame.cols, frame.rows);
        for ch in text.chars() {
            let w = lumi_terminal::char_width(ch).max(1);
            if col + w > frame.cols {
                break;
            }
            let cell_bounds = Bounds::new(at(col, row), size(cell_w * w as f32, cell_h));
            window.paint_quad(fill(cell_bounds, palette.selection));
            let s: SharedString = ch.to_string().into();
            let tr = TextRun {
                len: s.len(),
                font: font.clone(),
                color: palette.fg,
                background_color: None,
                underline: Some(UnderlineStyle { thickness: underline_thickness, color: Some(palette.fg), wavy: false }),
                strikethrough: None,
            };
            let shaped = window.text_system().shape_line(s, font_size, &[tr], Some(cell_w * w as f32));
            let _ = shaped.paint(cell_bounds.origin, cell_h, TextAlign::Left, None, window, cx);
            col += w;
        }
    }

    // 스크롤백 위치 표시(오른쪽 가장자리 가는 막대)
    // 대체 화면(vim 등)에는 스크롤백이 없어 숨긴다. 끌 수 있는 막대(오른쪽 띠 한 칸 폭이 누르는 자리)
    if !frame.modes.alt_screen {
        if let Some(g) = scrollbar::geometry(f32::from(bounds.size.height), frame.rows, frame.history, frame.display_offset, SCROLLBAR_MIN_THUMB) {
            // 다른 스크롤바(공용 `Scrollbar`)와 같은 모양: 폭 6px·오른쪽에서 4px 안쪽·모서리 각짐·테마 막대 색(2026-11-07 사용자 지적)
            let thumb = cx.theme().scrollbar_thumb;
            window.paint_quad(fill(
                Bounds::new(
                    point(bounds.origin.x + bounds.size.width - px_f(SCROLLBAR_INSET + SCROLLBAR_THUMB_W), bounds.origin.y + px_f(g.top)),
                    size(px_f(SCROLLBAR_THUMB_W), px_f(g.len)),
                ),
                thumb.opacity(if frame.display_offset > 0 { 1.0 } else { 0.6 }),
            ));
        }
    }
}

impl Render for TerminalPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 처음 보일 때 터미널 하나를 연다(앱이 켜질 때마다 셸을 띄우지 않는다).
        if !self.auto_started {
            self.auto_started = true;
            if self.panes.is_empty() {
                cx.defer_in(window, |this, _, cx| {
                    if this.panes.is_empty() {
                        this.new_terminal(None, cx);
                    }
                });
            }
        }
        let theme = cx.theme();
        let (muted, fg, hover) = (theme.muted_foreground, theme.foreground, theme.list_hover);
        let focused = self.focus.contains_focused(window, cx);
        // 초점을 잃으면 조합 미리 보기를 지운다(입력기가 다른 곳에서 끝나므로 남기면 밑줄 글이 굳는다)
        if !focused {
            for p in &mut self.panes {
                p.marked = None;
            }
        }
        let entity = cx.entity();
        let weak = entity.downgrade();

        // 세션 칩(같은 이름이 둘 이상이면 번호를 붙인다)
        let labels = self.labels();
        let chips = self.panes.iter().enumerate().map(|(ix, pane)| {
            let active = ix == self.active;
            let weak_close = weak.clone();
            h_flex()
                .id(("terminal-chip", ix))
                .debug_selector(move || format!("terminal-chip-{ix}"))
                .flex_none()
                .h(layout::row_h(cx))
                .px(layout::pad_x(cx))
                .gap(layout::gap_icon(cx))
                .items_center()
                .max_w(layout::search_w(cx))
                .rounded(RADIUS_MINI)
                .cursor_pointer()
                .text_ui()
                .text_color(if active { fg } else { muted })
                .when(active, |d| d.bg(chrome::selection_bg(focused, cx)))
                .when(!active, |d| d.hover(move |s| s.bg(hover)))
                .child(chrome::icon(Lucide::Terminal, IconSize::Medium, cx))
                .child(chrome::tab_title(labels[ix].clone()))
                .when(pane.bell && !active, |d| d.child(chrome::status_dot(chrome::Tone::Warning, cx)))
                .when(pane.exit.is_some(), |d| d.child(div().text_small().child(t!("terminal.exited.short"))))
                .child(
                    chrome::close_button(("terminal-close", ix), cx)
                        .tooltip(|window, cx| Tooltip::new(t!("terminal.close")).build(window, cx))
                        .on_click(move |_, _, cx| {
                            let _ = weak_close.update(cx, |p, cx| p.close(ix, cx));
                        }),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.select(ix, cx);
                    this.focus.focus(window, cx);
                }))
        });

        let shell_items: Vec<(String, String)> = self.shells.iter().map(|s| (s.id.clone(), s.name.clone())).collect();
        let weak_new = weak.clone();
        let weak_menu = weak.clone();
        let live = self.has_live_session();
        let has_selection = self.active_session().is_some_and(|s| s.selection_text().is_some());
        let toolbar = chrome::panel_toolbar(Bar::Side, cx)
            .debug_selector(|| "terminal-toolbar".into())
            .child(h_flex().flex_1().min_w_0().gap(layout::gap_xs(cx)).overflow_hidden().children(chips))
            .child(
                h_flex()
                    .flex_none()
                    .gap(layout::gap_xs(cx))
                    .child(
                        chrome::icon_button("terminal-new", Lucide::Plus, IconSize::Medium, cx)
                            .tooltip(t!("terminal.new"))
                            .on_click(move |_, window, cx| {
                                let _ = weak_new.update(cx, |p, cx| {
                                    p.new_terminal(None, cx);
                                    p.focus(window, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("terminal-shells")
                            .debug_selector(|| "terminal-shells".into())
                            .ghost()
                            .icon(Lucide::ChevronDown)
                            .with_size(chrome::icon_button_size(IconSize::Medium, cx))
                            .tooltip(t!("terminal.shells"))
                            .dropdown_menu(move |mut m, _, _| {
                                for (id, name) in &shell_items {
                                    let (weak, id) = (weak_menu.clone(), id.clone());
                                    m = m.item(PopupMenuItem::new(name.clone()).on_click(move |_, window, cx| {
                                        let _ = weak.update(cx, |p, cx| {
                                            p.new_terminal(Some(&id), cx);
                                            p.focus(window, cx);
                                        });
                                    }));
                                }
                                m
                            }),
                    )
                    .child(chrome::toolbar_separator(Bar::Side, cx))
                    .child(
                        chrome::icon_button("terminal-copy", Lucide::Copy, IconSize::Medium, cx)
                            .tooltip(t!("terminal.copy"))
                            .disabled(!has_selection)
                            .on_click(cx.listener(|this, _, _, cx| this.copy(cx))),
                    )
                    .child(
                        chrome::icon_button("terminal-paste", Lucide::ClipboardPaste, IconSize::Medium, cx)
                            .tooltip(t!("terminal.paste"))
                            .disabled(!live)
                            .on_click(cx.listener(|this, _, _, cx| this.paste_request(cx))),
                    ),
            );

        let pane = self.panes.get(self.active);
        let prefs = Self::prefs(cx);
        let body = match pane {
            None => EmptyState::new(t!("terminal.empty.title"))
                .icon(Lucide::Terminal)
                .hint(t!("terminal.empty.hint"))
                .debug_selector("terminal-empty")
                .action(
                    chrome::chip("terminal-empty-new")
                        .primary()
                        .label(t!("terminal.new"))
                        .debug_selector("terminal-empty-new")
                        .build(cx)
                        .on_click(cx.listener(|this, _, _, cx| this.new_terminal(None, cx))),
                )
                .into_any_element(),
            Some(p) if p.session.is_none() => EmptyState::new(t!("terminal.error.title"))
                .icon(Lucide::TriangleAlert)
                .hint(p.error.clone().unwrap_or_default())
                .debug_selector("terminal-error")
                .action(
                    chrome::chip("terminal-error-retry")
                        .primary()
                        .label(t!("terminal.restart"))
                        .debug_selector("terminal-error-retry")
                        .build(cx)
                        .on_click(cx.listener(|this, _, _, cx| {
                            let ix = this.active;
                            this.restart(ix, cx);
                        })),
                )
                .into_any_element(),
            Some(p) => {
                let session = p.session.clone().expect("session");
                let marked = p.marked.clone();
                let advance = p.ime_advance;
                let (focus, surface) = (self.focus.clone(), self.surface.clone());
                let cursor_visible = !prefs.cursor_blink || self.blink_on;
                let pad = layout::gap_md(cx);
                let (entity_p, focus_p) = (entity.clone(), self.focus.clone());
                let weak_ctx = weak.clone();
                div()
                    .id("terminal-surface")
                    .debug_selector(|| "terminal-surface".into())
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .overflow_hidden()
                    .cursor(CursorStyle::IBeam)
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, ev, window, cx| this.on_mouse_down(ev, window, cx)))
                    .on_mouse_down(MouseButton::Middle, cx.listener(|this, ev, window, cx| this.on_mouse_down(ev, window, cx)))
                    .on_scroll_wheel(cx.listener(|this, ev, window, cx| this.on_scroll(ev, window, cx)))
                    .child(
                        canvas(
                            move |bounds, window, cx| {
                                prepare(bounds, &session, marked, advance, &focus, &surface, cursor_visible, pad, window, cx)
                            },
                            move |bounds, prep, window, cx| paint_surface(bounds, prep, &entity_p, &focus_p, window, cx),
                        )
                        .size_full(),
                    )
                    .context_menu(move |menu, _, _| {
                        let (w1, w2, w3, w4) = (weak_ctx.clone(), weak_ctx.clone(), weak_ctx.clone(), weak_ctx.clone());
                        menu.item(PopupMenuItem::new(t!("terminal.copy")).disabled(!has_selection).on_click(move |_, _, cx| {
                            let _ = w1.update(cx, |p, cx| p.copy(cx));
                        }))
                        .item(PopupMenuItem::new(t!("terminal.paste")).on_click(move |_, _, cx| {
                            let _ = w2.update(cx, |p, cx| p.paste_request(cx));
                        }))
                        .item(PopupMenuItem::new(t!("terminal.select_all")).on_click(move |_, _, cx| {
                            let _ = w3.update(cx, |p, cx| p.select_all(cx));
                        }))
                        .separator()
                        .item(PopupMenuItem::new(t!("terminal.clear")).on_click(move |_, _, cx| {
                            let _ = w4.update(cx, |p, cx| p.clear_scrollback(cx));
                        }))
                    })
                    .into_any_element()
            }
        };

        // 찾기 줄: 입력란 · 일치 수 · 이전/다음 · 대소문자 · 닫기
        let find_bar = self.find.as_ref().map(|f| {
            let info = f.info;
            let empty = f.input.read(cx).value().is_empty();
            let count: String = if empty {
                String::new()
            } else if info.total == 0 {
                t!("terminal.find.none")
            } else {
                let plus = if info.truncated { "+" } else { "" };
                format!("{}/{}{}", info.current.map_or(0, |c| c + 1), info.total, plus)
            };
            let case = f.case;
            chrome::panel_toolbar(Bar::Subbar, cx)
                .debug_selector(|| "terminal-find".into())
                .child(div().w(layout::search_w(cx)).child(lumi_shell::SearchInput::new("terminal-find-input", &f.input)))
                .child(div().text_small().text_color(muted).min_w(layout::search_w(cx) / 3.0).child(count))
                .child(
                    chrome::icon_button("terminal-find-prev", Lucide::ChevronUp, IconSize::Medium, cx)
                        .tooltip(t!("terminal.find.prev"))
                        .on_click(cx.listener(|this, _, _, cx| this.find_step(false, cx))),
                )
                .child(
                    chrome::icon_button("terminal-find-next", Lucide::ChevronDown, IconSize::Medium, cx)
                        .tooltip(t!("terminal.find.next"))
                        .on_click(cx.listener(|this, _, _, cx| this.find_step(true, cx))),
                )
                .child(
                    chrome::chip("terminal-find-case")
                        .debug_selector("terminal-find-case")
                        .label("Aa")
                        .selected(case)
                        .build(cx)
                        .tooltip(t!("terminal.find.case"))
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_find_case(cx))),
                )
                .child(div().flex_1())
                .child(
                    chrome::icon_button("terminal-find-close", Lucide::Close, IconSize::Medium, cx)
                        .tooltip(t!("terminal.find.close"))
                        .on_click(cx.listener(|this, _, window, cx| this.close_find(window, cx))),
                )
        });

        // 끝난 터미널: 아래 줄에 종료 알림과 [다시 시작]
        let footer = pane.and_then(|p| p.exit).map(|code| {
            let text = match code {
                Some(c) => t!("terminal.exited", code = c as i64),
                None => t!("terminal.exited.unknown"),
            };
            chrome::panel_toolbar(Bar::Footer, cx)
                .debug_selector(|| "terminal-exited".into())
                .child(div().text_small().text_color(muted).child(text))
                .child(div().flex_1())
                .child(
                    chrome::chip("terminal-restart")
                        .debug_selector("terminal-restart")
                        .icon(Lucide::RotateCcw)
                        .label(t!("terminal.restart"))
                        .build(cx)
                        .on_click(cx.listener(|this, _, _, cx| {
                            let ix = this.active;
                            this.restart(ix, cx);
                        })),
                )
        });

        v_flex()
            .key_context(super::TERMINAL_CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .child(toolbar)
            .children(find_bar)
            .child(body)
            .children(footer)
    }
}

impl TerminalPanel {
    /// 칩 제목: 셸이 보고한 제목, 없으면 셸 이름. 같은 제목이 둘 이상이면 `(2)`처럼 번호를 붙인다.
    fn labels(&self) -> Vec<SharedString> {
        let base: Vec<String> = self.panes.iter().map(|p| p.title.clone().unwrap_or_else(|| p.shell_name.clone())).collect();
        base.iter()
            .enumerate()
            .map(|(i, b)| {
                let same_before = base[..i].iter().filter(|x| *x == b).count();
                let total = base.iter().filter(|x| *x == b).count();
                if total > 1 && same_before > 0 { format!("{b} ({})", same_before + 1).into() } else { b.clone().into() }
            })
            .collect()
    }

    #[doc(hidden)]
    pub fn labels_for_test(&self) -> Vec<String> {
        self.labels().into_iter().map(|s| s.to_string()).collect()
    }
}

#[cfg(test)]
mod ime_tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn preview_advances_and_wraps() {
        assert_eq!(preview_start(3, 1, 0, 80, 24), (3, 1));
        assert_eq!(preview_start(3, 1, 4, 80, 24), (7, 1));
        assert_eq!(preview_start(78, 1, 4, 80, 24), (2, 2));
        assert_eq!(preview_start(78, 23, 4, 80, 24), (2, 23));
    }

    #[test]
    fn composition_keys_are_left_to_the_input_method() {
        for k in ["backspace", "enter", "escape", "space", "left"] {
            assert!(is_composition_key(k), "{k}");
        }
        // Tab 은 조합을 편집하지 않는다(입력기가 확정하고 Tab 이 셸 자동완성으로 간다)
        assert!(!is_composition_key("tab"));
        assert!(!is_composition_key("a"));
        assert!(!is_composition_key("f5"));
    }
}
