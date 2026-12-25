//! 터미널 세션 하나: PTY(ConPTY/openpty)에 붙은 셸 + `alacritty_terminal` 격자.
//!
//! 소유권은 한 곳이다: [`Session`]을 버리면 이벤트를 끊고, 자식(과 Windows 에서는 그 자손)을 끝내고,
//! 입출력 스레드를 따로 거둔다(UI 스레드가 ConPTY 닫기에서 막히지 않게). 종료한 세션은 다시 쓰지 않고
//! 새 세션을 만든다(Delphi `TSCTerminal`의 "종료한 세션을 덮어써 누수" 함정, docs/39 1.2).

use std::borrow::Cow;
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Direction, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::search::{RegexIter, RegexSearch};
use alacritty_terminal::term::{Config, Osc52, Term, TermMode, viewport_to_point};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor};

use crate::job::{Job, ProcessHandle, allow_ctrl_c};
use crate::shells::ShellInfo;

/// 세션을 시작하는 값.
#[derive(Clone, Debug)]
pub struct SessionConfig {
    pub shell: ShellInfo,
    pub cwd: Option<PathBuf>,
    /// 추가 환경 변수(`TERM` 등 기본값 포함). 나머지는 앱 환경을 물려받는다.
    pub env: Vec<(String, String)>,
    /// 스크롤백 줄 수.
    pub scrollback: usize,
    pub cols: u16,
    pub rows: u16,
    /// 셀 크기(px, 프로그램에 알리는 값일 뿐이다).
    pub cell_w: u16,
    pub cell_h: u16,
}

/// 세션이 알리는 사건. 어느 스레드에서든 올 수 있다(받는 쪽이 UI 스레드로 넘긴다).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionEvent {
    /// 화면이 바뀌었다([`Session::frame`]으로 읽는다). 읽기 전까지 한 번만 온다.
    Changed,
    Title(String),
    ResetTitle,
    Bell,
    /// 셸이 끝났다. 종료 코드(알 수 없으면 `None`).
    Exited(Option<i32>),
}

pub type Listener = Arc<dyn Fn(SessionEvent) + Send + Sync>;

/// 셀 색(테마에 매핑하는 쪽이 정한다).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellColor {
    /// 기본 전경색.
    Fg,
    /// 기본 배경색.
    Bg,
    /// ANSI 0~15.
    Ansi(u8),
    /// 256색 표 16~255.
    Indexed(u8),
    Rgb(u8, u8, u8),
}

/// 셀 속성.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CellFlags(u16);

impl CellFlags {
    pub const BOLD: u16 = 1;
    pub const ITALIC: u16 = 1 << 1;
    pub const UNDERLINE: u16 = 1 << 2;
    pub const INVERSE: u16 = 1 << 3;
    pub const DIM: u16 = 1 << 4;
    pub const HIDDEN: u16 = 1 << 5;
    pub const STRIKE: u16 = 1 << 6;
    /// 전각 글자의 왼쪽 칸(2칸을 차지한다).
    pub const WIDE: u16 = 1 << 7;
    /// 전각 글자의 오른쪽 칸(그리지 않는다).
    pub const SPACER: u16 = 1 << 8;
    /// 선택된 칸.
    pub const SELECTED: u16 = 1 << 9;
    /// 찾기 일치.
    pub const MATCH: u16 = 1 << 10;
    /// 찾기에서 지금 고른 일치.
    pub const CURRENT: u16 = 1 << 11;

    /// 비트 값에서 만든다(시험·다른 크레이트용).
    pub fn from_bits(bits: u16) -> Self {
        Self(bits)
    }

    pub fn has(self, flag: u16) -> bool {
        self.0 & flag != 0
    }
    fn set(&mut self, flag: u16) {
        self.0 |= flag;
    }
}

/// 화면 칸 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    /// 결합 문자 등(드물다).
    pub extra: Option<Box<[char]>>,
    pub fg: CellColor,
    pub bg: CellColor,
    pub flags: CellFlags,
}

impl Cell {
    fn blank() -> Self {
        Self { ch: ' ', extra: None, fg: CellColor::Fg, bg: CellColor::Bg, flags: CellFlags::default() }
    }
}

/// 커서 모양.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorKind {
    Block,
    Underline,
    Beam,
    /// 초점이 없을 때 속 빈 블록.
    HollowBlock,
}

/// 커서 자리(보일 때만).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorInfo {
    pub col: usize,
    pub row: usize,
    pub kind: CursorKind,
}

/// 프로그램이 켠 모드(입력 처리에 필요한 것만).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modes {
    pub app_cursor: bool,
    pub bracketed_paste: bool,
    /// 마우스 보고 아무 종류.
    pub mouse_report: bool,
    pub mouse_drag: bool,
    pub mouse_motion: bool,
    pub sgr_mouse: bool,
    pub alt_screen: bool,
    pub alternate_scroll: bool,
    pub focus_in_out: bool,
}

impl Modes {
    fn from(mode: TermMode) -> Self {
        Self {
            app_cursor: mode.contains(TermMode::APP_CURSOR),
            bracketed_paste: mode.contains(TermMode::BRACKETED_PASTE),
            mouse_report: mode.intersects(TermMode::MOUSE_REPORT_CLICK | TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION),
            mouse_drag: mode.contains(TermMode::MOUSE_DRAG),
            mouse_motion: mode.contains(TermMode::MOUSE_MOTION),
            sgr_mouse: mode.contains(TermMode::SGR_MOUSE),
            alt_screen: mode.contains(TermMode::ALT_SCREEN),
            alternate_scroll: mode.contains(TermMode::ALTERNATE_SCROLL),
            focus_in_out: mode.contains(TermMode::FOCUS_IN_OUT),
        }
    }
}

/// 화면 복사본(그리기용).
#[derive(Clone, Debug)]
pub struct Frame {
    pub cols: usize,
    pub rows: usize,
    /// 행 우선 `rows × cols`.
    pub cells: Vec<Cell>,
    pub cursor: Option<CursorInfo>,
    /// 스크롤백을 얼마나 올려 봤는가(0 = 맨 아래).
    pub display_offset: usize,
    /// 스크롤백에 쌓인 줄 수.
    pub history: usize,
    pub modes: Modes,
}

impl Frame {
    pub fn cell(&self, col: usize, row: usize) -> &Cell {
        &self.cells[row * self.cols + col]
    }

    /// 한 행의 글자(전각 오른쪽 칸 건너뜀, 끝 공백 제거).
    pub fn row_text(&self, row: usize) -> String {
        let mut s = String::new();
        for col in 0..self.cols {
            let c = self.cell(col, row);
            if c.flags.has(CellFlags::SPACER) {
                continue;
            }
            s.push(c.ch);
            if let Some(extra) = &c.extra {
                s.extend(extra.iter());
            }
        }
        s.trim_end().to_string()
    }

    /// 화면 전체 글(행마다 줄바꿈, 끝의 빈 줄 제거).
    pub fn text(&self) -> String {
        let lines: Vec<String> = (0..self.rows).map(|r| self.row_text(r)).collect();
        lines.join("\n").trim_end().to_string()
    }
}

/// 선택 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionKind {
    Simple,
    /// Alt+끌기 사각형.
    Block,
    /// 더블 클릭: 낱말.
    Word,
    /// 트리플 클릭: 줄.
    Line,
}

struct Size {
    cols: usize,
    rows: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

/// 이벤트 중계(`alacritty_terminal` 입출력 스레드에서 불린다. 격자 잠금을 쥔 채일 수 있어 잠그지 않는다).
#[derive(Clone)]
struct Proxy {
    listener: Listener,
    dirty: Arc<AtomicBool>,
    sender: Arc<OnceLock<EventLoopSender>>,
    size: Arc<Mutex<WindowSize>>,
    exited: Arc<AtomicBool>,
    exit_code: Arc<Mutex<Option<i32>>>,
    process: Arc<Mutex<Option<ProcessHandle>>>,
}

impl Proxy {
    fn write(&self, bytes: Vec<u8>) {
        if bytes.is_empty() {
            return;
        }
        if let Some(tx) = self.sender.get() {
            let _ = tx.send(Msg::Input(Cow::Owned(bytes)));
        }
    }
}

impl EventListener for Proxy {
    fn send_event(&self, event: Event) {
        match event {
            Event::Wakeup | Event::MouseCursorDirty | Event::CursorBlinkingChange => {
                if !self.dirty.swap(true, Ordering::AcqRel) {
                    (self.listener)(SessionEvent::Changed);
                }
            }
            Event::Title(t) => (self.listener)(SessionEvent::Title(t)),
            Event::ResetTitle => (self.listener)(SessionEvent::ResetTitle),
            Event::Bell => (self.listener)(SessionEvent::Bell),
            Event::PtyWrite(text) => self.write(text.into_bytes()),
            Event::TextAreaSizeRequest(format) => {
                let size = *self.size.lock().unwrap_or_else(|e| e.into_inner());
                self.write(format(size).into_bytes());
            }
            Event::ChildExit(status) => {
                if let Some(code) = status.code() {
                    *self.exit_code.lock().unwrap_or_else(|e| e.into_inner()) = Some(code);
                }
            }
            Event::Exit => {
                if !self.exited.swap(true, Ordering::AcqRel) {
                    let mut code = *self.exit_code.lock().unwrap_or_else(|e| e.into_inner());
                    if code.is_none() {
                        code = self.process.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(ProcessHandle::exit_code);
                    }
                    (self.listener)(SessionEvent::Exited(code));
                    if !self.dirty.swap(true, Ordering::AcqRel) {
                        (self.listener)(SessionEvent::Changed);
                    }
                }
            }
            // 프로그램이 클립보드를 읽거나 쓰는 요청, 색 질의는 따르지 않는다(보안·단순함, docs/39)
            Event::ClipboardStore(..) | Event::ClipboardLoad(..) | Event::ColorRequest(..) => {}
        }
    }
}

/// 돌고 있는 터미널 세션.
pub struct Session {
    search: Mutex<Option<SearchState>>,
    term: Arc<FairMutex<Term<Proxy>>>,
    sender: EventLoopSender,
    thread: Option<JoinHandle<()>>,
    dirty: Arc<AtomicBool>,
    size: Arc<Mutex<WindowSize>>,
    exited: Arc<AtomicBool>,
    exit_code: Arc<Mutex<Option<i32>>>,
    job: Option<Job>,
    pid: Option<u32>,
}

impl Session {
    /// 셸을 띄운다. 실패하면 이유를 문자열로 돌려준다(ConPTY 가 없는 Windows 등).
    pub fn spawn(config: SessionConfig, listener: Listener) -> Result<Self, String> {
        let cols = config.cols.max(2);
        let rows = config.rows.max(1);
        let window_size = WindowSize { num_lines: rows, num_cols: cols, cell_width: config.cell_w.max(1), cell_height: config.cell_h.max(1) };

        let program = quote_program(&config.shell.program.to_string_lossy());
        let mut env: HashMap<String, String> = HashMap::new();
        for (k, v) in &config.env {
            env.insert(k.clone(), v.clone());
        }
        let options = tty::Options {
            shell: Some(tty::Shell::new(program, config.shell.args.clone())),
            working_directory: config.cwd.clone(),
            drain_on_exit: true,
            env,
            #[cfg(windows)]
            escape_args: true,
        };

        // 부모에게서 물려받은 'Ctrl+C 무시' 표시를 자식 셸이 물려받지 않게 한다
        allow_ctrl_c();
        // alacritty_terminal 은 ConPTY 생성 실패에서 패닉한다 → 오류로 바꾼다
        let pty = catch_unwind(AssertUnwindSafe(|| tty::new(&options, window_size, 0)))
            .map_err(|_| "의사 콘솔(ConPTY)을 만들지 못했다. Windows 10 1809 이상이 필요하다".to_string())?
            .map_err(|e| format!("셸을 시작하지 못했다: {e}"))?;

        let job = Job::new();
        let (pid, process) = child_of(&pty, job.as_ref());

        let dirty = Arc::new(AtomicBool::new(false));
        let size = Arc::new(Mutex::new(window_size));
        let exited = Arc::new(AtomicBool::new(false));
        let exit_code = Arc::new(Mutex::new(None));
        let sender_cell = Arc::new(OnceLock::new());
        let proxy = Proxy {
            listener,
            dirty: dirty.clone(),
            sender: sender_cell.clone(),
            size: size.clone(),
            exited: exited.clone(),
            exit_code: exit_code.clone(),
            process: Arc::new(Mutex::new(process)),
        };

        let term_config = Config { scrolling_history: config.scrollback, osc52: Osc52::Disabled, ..Config::default() };
        let term = Arc::new(FairMutex::new(Term::new(term_config, &Size { cols: cols as usize, rows: rows as usize }, proxy.clone())));
        let event_loop = EventLoop::new(term.clone(), proxy, pty, true, false).map_err(|e| format!("터미널 입출력을 시작하지 못했다: {e}"))?;
        let sender = event_loop.channel();
        let _ = sender_cell.set(sender.clone());
        let handle = event_loop.spawn();
        // 입출력 스레드가 끝나면 EventLoop(와 안의 PTY)가 반환값에 실려 온다. 거두는 쪽에서 버린다.
        let thread = std::thread::Builder::new()
            .name("terminal-reaper".into())
            .spawn(move || {
                let _ = handle.join();
            })
            .ok();

        Ok(Self { search: Mutex::new(None), term, sender, thread, dirty, size, exited, exit_code, job, pid })
    }

    /// 자식 셸의 프로세스 번호.
    pub fn pid(&self) -> Option<u32> {
        self.pid
    }

    /// 셸이 끝났는가. 끝났으면 `Some(종료 코드)`.
    pub fn exit_status(&self) -> Option<Option<i32>> {
        self.exited.load(Ordering::Acquire).then(|| *self.exit_code.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// PTY 로 바이트를 보낸다(키 입력·붙여넣기·마우스 보고).
    pub fn write(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        let bytes = bytes.into();
        if bytes.is_empty() || self.exited.load(Ordering::Acquire) {
            return;
        }
        let _ = self.sender.send(Msg::Input(bytes));
    }

    /// 글을 입력한다(UTF-8). 스크롤백을 보고 있으면 맨 아래로 돌아오고 선택은 풀린다.
    pub fn send_text(&self, text: &str) {
        self.prepare_input();
        self.write(text.as_bytes().to_vec());
    }

    /// 키 바이트를 보낸다(입력 준비 포함).
    pub fn send_bytes(&self, bytes: Vec<u8>) {
        self.prepare_input();
        self.write(bytes);
    }

    fn prepare_input(&self) {
        let mut term = self.term.lock();
        if term.grid().display_offset() > 0 {
            term.scroll_display(Scroll::Bottom);
        }
        term.selection = None;
    }

    /// 크기를 바꾼다(격자와 PTY 함께).
    pub fn resize(&self, cols: u16, rows: u16, cell_w: u16, cell_h: u16) {
        let (cols, rows) = (cols.max(2), rows.max(1));
        let ws = WindowSize { num_lines: rows, num_cols: cols, cell_width: cell_w.max(1), cell_height: cell_h.max(1) };
        {
            let mut cur = self.size.lock().unwrap_or_else(|e| e.into_inner());
            if cur.num_cols == ws.num_cols && cur.num_lines == ws.num_lines {
                cur.cell_width = ws.cell_width;
                cur.cell_height = ws.cell_height;
                return;
            }
            *cur = ws;
        }
        self.term.lock().resize(Size { cols: cols as usize, rows: rows as usize });
        if !self.exited.load(Ordering::Acquire) {
            let _ = self.sender.send(Msg::Resize(ws));
        }
        self.dirty.store(false, Ordering::Release);
    }

    /// 현재 열·행.
    pub fn grid_size(&self) -> (usize, usize) {
        let t = self.term.lock();
        (t.columns(), t.screen_lines())
    }

    /// 프로그램이 켠 모드.
    pub fn modes(&self) -> Modes {
        Modes::from(*self.term.lock().mode())
    }

    /// 화면 복사본. 다음 변경 알림을 다시 받게 한다.
    pub fn frame(&self, focused: bool) -> Frame {
        self.dirty.store(false, Ordering::Release);
        let term = self.term.lock();
        let content = term.renderable_content();
        let (cols, rows) = (term.columns(), term.screen_lines());
        let offset = content.display_offset;
        let mut cells = vec![Cell::blank(); cols * rows];
        let selection = content.selection;
        for indexed in content.display_iter {
            let row = indexed.point.line.0 + offset as i32;
            if row < 0 || row as usize >= rows || indexed.point.column.0 >= cols {
                continue;
            }
            let cell = indexed.cell;
            let mut flags = CellFlags::default();
            let f = cell.flags;
            if f.contains(Flags::BOLD) {
                flags.set(CellFlags::BOLD);
            }
            if f.contains(Flags::ITALIC) {
                flags.set(CellFlags::ITALIC);
            }
            if f.intersects(Flags::ALL_UNDERLINES) {
                flags.set(CellFlags::UNDERLINE);
            }
            if f.contains(Flags::INVERSE) {
                flags.set(CellFlags::INVERSE);
            }
            if f.contains(Flags::DIM) {
                flags.set(CellFlags::DIM);
            }
            if f.contains(Flags::HIDDEN) {
                flags.set(CellFlags::HIDDEN);
            }
            if f.contains(Flags::STRIKEOUT) {
                flags.set(CellFlags::STRIKE);
            }
            if f.contains(Flags::WIDE_CHAR) {
                flags.set(CellFlags::WIDE);
            }
            if f.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                flags.set(CellFlags::SPACER);
            }
            if selection.is_some_and(|s| s.contains(indexed.point)) {
                flags.set(CellFlags::SELECTED);
            }
            cells[row as usize * cols + indexed.point.column.0] = Cell {
                ch: cell.c,
                extra: cell.zerowidth().map(|z| z.to_vec().into_boxed_slice()),
                fg: map_color(cell.fg),
                bg: map_color(cell.bg),
                flags,
            };
        }
        if let Some(st) = self.search.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            for (i, m) in st.matches.iter().enumerate() {
                let bits = if st.current == Some(i) { CellFlags::MATCH | CellFlags::CURRENT } else { CellFlags::MATCH };
                for line in m.start.0..=m.end.0 {
                    let row = line + offset as i32;
                    if row < 0 || row as usize >= rows {
                        continue;
                    }
                    let from = if line == m.start.0 { m.start.1 } else { 0 };
                    let to = if line == m.end.0 { m.end.1 } else { cols - 1 };
                    for col in from..=to.min(cols - 1) {
                        cells[row as usize * cols + col].flags.set(bits);
                    }
                }
            }
        }
        let mode = content.mode;
        let cursor = (mode.contains(TermMode::SHOW_CURSOR) && content.cursor.shape != CursorShape::Hidden)
            .then(|| {
                let row = content.cursor.point.line.0 + offset as i32;
                (row >= 0 && (row as usize) < rows && content.cursor.point.column.0 < cols).then(|| CursorInfo {
                    col: content.cursor.point.column.0,
                    row: row as usize,
                    kind: if !focused {
                        CursorKind::HollowBlock
                    } else {
                        match content.cursor.shape {
                            CursorShape::Underline => CursorKind::Underline,
                            CursorShape::Beam => CursorKind::Beam,
                            CursorShape::HollowBlock => CursorKind::HollowBlock,
                            _ => CursorKind::Block,
                        }
                    },
                })
            })
            .flatten();
        Frame { cols, rows, cells, cursor, display_offset: offset, history: term.history_size(), modes: Modes::from(mode) }
    }

    /// 스크롤백을 `lines` 줄 올린다(음수는 내린다).
    pub fn scroll(&self, lines: i32) {
        self.term.lock().scroll_display(Scroll::Delta(lines));
        self.dirty.store(false, Ordering::Release);
    }

    pub fn scroll_page(&self, up: bool) {
        self.term.lock().scroll_display(if up { Scroll::PageUp } else { Scroll::PageDown });
        self.dirty.store(false, Ordering::Release);
    }

    pub fn scroll_to_bottom(&self) {
        self.term.lock().scroll_display(Scroll::Bottom);
        self.dirty.store(false, Ordering::Release);
    }

    /// 스크롤바 끌기: 올려 본 줄 수를 직접 정한다.
    pub fn set_display_offset(&self, offset: usize) {
        let mut term = self.term.lock();
        let cur = term.grid().display_offset() as i32;
        let target = offset.min(term.history_size()) as i32;
        term.scroll_display(Scroll::Delta(target - cur));
        self.dirty.store(false, Ordering::Release);
    }

    /// 선택을 시작한다. `row`는 화면 행, `right`는 칸 오른쪽 절반을 눌렀는가.
    pub fn selection_start(&self, col: usize, row: usize, right: bool, kind: SelectionKind) {
        let mut term = self.term.lock();
        let point = viewport_to_point(term.grid().display_offset(), Point::new(row, Column(col)));
        let ty = match kind {
            SelectionKind::Simple => SelectionType::Simple,
            SelectionKind::Block => SelectionType::Block,
            SelectionKind::Word => SelectionType::Semantic,
            SelectionKind::Line => SelectionType::Lines,
        };
        term.selection = Some(Selection::new(ty, point, if right { Side::Right } else { Side::Left }));
    }

    pub fn selection_update(&self, col: usize, row: usize, right: bool) {
        let mut term = self.term.lock();
        let point = viewport_to_point(term.grid().display_offset(), Point::new(row, Column(col)));
        if let Some(sel) = term.selection.as_mut() {
            sel.update(point, if right { Side::Right } else { Side::Left });
        }
    }

    pub fn selection_clear(&self) {
        self.term.lock().selection = None;
    }

    /// 스크롤백(화면 위로 밀려난 줄)을 지운다. 지금 화면은 그대로다.
    pub fn clear_scrollback(&self) {
        let mut term = self.term.lock();
        term.grid_mut().clear_history();
        term.selection = None;
        self.dirty.store(false, Ordering::Release);
    }

    /// 격자 전체(스크롤백 포함)를 고른다.
    pub fn select_all(&self) {
        let mut term = self.term.lock();
        let start = Point::new(term.topmost_line(), Column(0));
        let end = Point::new(term.bottommost_line(), term.last_column());
        let mut sel = Selection::new(SelectionType::Simple, start, Side::Left);
        sel.update(end, Side::Right);
        term.selection = Some(sel);
    }

    /// 고른 글(없거나 비었으면 `None`).
    pub fn selection_text(&self) -> Option<String> {
        self.term.lock().selection_to_string().filter(|s| !s.is_empty())
    }

    /// 화면 왼쪽-위 좌표 하나가 격자 줄 번호 `Line`인가(시험·진단용).
    #[doc(hidden)]
    pub fn display_offset(&self) -> usize {
        self.term.lock().grid().display_offset()
    }

    /// 셸(과 Windows 에서는 그 자손)을 끝낸다. 세션을 버려도 같은 일이 일어난다.
    pub fn terminate(&self) {
        if let Some(job) = &self.job {
            job.kill();
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // 더 알리지 않는다
        self.exited.store(true, Ordering::Release);
        let _ = self.sender.send(Msg::Shutdown);
        // Windows: Job 안 모든 프로세스를 끝낸다(필드 정리에서 Job 이 닫히며 한 번 더 보장). 입출력 스레드는 기다리지 않는다.
        self.terminate();
        drop(self.thread.take());
    }
}

fn quote_program(p: &str) -> String {
    if cfg!(windows) && p.contains(' ') && !p.starts_with('"') { format!("\"{p}\"") } else { p.to_string() }
}

/// 방금 띄운 자식의 번호·종료 코드 조회용 핸들을 얻고 Job 에 넣는다.
#[cfg(windows)]
fn child_of(pty: &tty::Pty, job: Option<&Job>) -> (Option<u32>, Option<ProcessHandle>) {
    let watcher = pty.child_watcher();
    let raw = watcher.raw_handle();
    let pid = watcher.pid().map(|p| p.get());
    if let Some(job) = job {
        job.assign(raw as _);
    }
    (pid, ProcessHandle::duplicate(raw as _))
}

#[cfg(not(windows))]
fn child_of(pty: &tty::Pty, _job: Option<&Job>) -> (Option<u32>, Option<ProcessHandle>) {
    (Some(pty.child().id()), None)
}

fn map_color(color: Color) -> CellColor {
    match color {
        Color::Spec(rgb) => CellColor::Rgb(rgb.r, rgb.g, rgb.b),
        Color::Indexed(i) => {
            if i < 16 {
                CellColor::Ansi(i)
            } else {
                CellColor::Indexed(i)
            }
        }
        Color::Named(n) => match n {
            NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::DimForeground | NamedColor::Cursor => CellColor::Fg,
            NamedColor::Background => CellColor::Bg,
            other => {
                let v = other as usize;
                match v {
                    0..=15 => CellColor::Ansi(v as u8),
                    // DimBlack(259) … DimWhite(266) → 같은 번호 어두운 색
                    259..=266 => CellColor::Ansi((v - 259) as u8),
                    _ => CellColor::Fg,
                }
            }
        },
    }
}

// ── 찾기(스크롤백 포함 화면 전체) ──

/// 일치 하나(격자 좌표: 줄은 스크롤백이 음수, 열).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchMatch {
    pub start: (i32, usize),
    pub end: (i32, usize),
}

/// 찾기 결과 요약.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchInfo {
    pub total: usize,
    /// 지금 고른 일치(0부터).
    pub current: Option<usize>,
    /// 일치가 상한을 넘어 잘렸다.
    pub truncated: bool,
}

struct SearchState {
    query: String,
    case_sensitive: bool,
    matches: Vec<SearchMatch>,
    current: Option<usize>,
    truncated: bool,
}

/// 일치를 모으는 상한(한 화면 강조·이동에 충분하고 메모리를 막는다).
pub const SEARCH_LIMIT: usize = 10_000;

/// 정규식 특수 문자를 글자 그대로 찾게 이스케이프한다.
pub fn escape_regex(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        if "\\.+*?()|[]{}^$".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

impl Session {
    /// 찾는다(빈 글이면 찾기를 끈다). 일치는 글자 그대로(정규식 특수 문자는 이스케이프). 처음 고르는 일치는 화면 맨 위
    /// 줄 이후 첫 일치(없으면 마지막)이고 그 일치가 보이게 스크롤한다.
    pub fn set_search(&self, query: &str, case_sensitive: bool) -> SearchInfo {
        self.run_search(query, case_sensitive, false)
    }

    /// 새 출력이 와서 줄 번호가 밀렸을 수 있을 때 같은 글로 다시 찾는다(고른 번호·스크롤은 유지).
    pub fn refresh_search(&self) -> SearchInfo {
        let (q, c) = match self.search.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            Some(st) => (st.query.clone(), st.case_sensitive),
            None => return SearchInfo::default(),
        };
        self.run_search(&q, c, true)
    }

    fn run_search(&self, query: &str, case_sensitive: bool, keep: bool) -> SearchInfo {
        if query.is_empty() {
            *self.search.lock().unwrap_or_else(|e| e.into_inner()) = None;
            return SearchInfo::default();
        }
        let pattern = format!("{}{}", if case_sensitive { "" } else { "(?i)" }, escape_regex(query));
        let Ok(mut regex) = RegexSearch::new(&pattern) else {
            *self.search.lock().unwrap_or_else(|e| e.into_inner()) = None;
            return SearchInfo::default();
        };
        let (matches, truncated, top_line) = {
            let term = self.term.lock();
            let start = Point::new(term.topmost_line(), Column(0));
            let end = Point::new(term.bottommost_line(), term.last_column());
            let mut out = Vec::new();
            let mut truncated = false;
            for m in RegexIter::new(start, end, Direction::Right, &term, &mut regex) {
                if out.len() >= SEARCH_LIMIT {
                    truncated = true;
                    break;
                }
                out.push(SearchMatch { start: (m.start().line.0, m.start().column.0), end: (m.end().line.0, m.end().column.0) });
            }
            (out, truncated, -(term.grid().display_offset() as i32))
        };
        let prev = self.search.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|s| s.current);
        let current = if matches.is_empty() {
            None
        } else if keep {
            prev.map(|i| i.min(matches.len() - 1)).or(Some(0))
        } else {
            Some(matches.iter().position(|m| m.start.0 >= top_line).unwrap_or(matches.len() - 1))
        };
        let info = SearchInfo { total: matches.len(), current, truncated };
        let line = current.map(|i| matches[i].start.0);
        *self.search.lock().unwrap_or_else(|e| e.into_inner()) =
            Some(SearchState { query: query.to_string(), case_sensitive, matches, current, truncated });
        if let (false, Some(line)) = (keep, line) {
            self.reveal_line(line);
        }
        info
    }

    /// 다음(`forward`)·이전 일치로 가서 보이게 한다(끝에서 돌아간다).
    pub fn search_step(&self, forward: bool) -> SearchInfo {
        let line = {
            let mut guard = self.search.lock().unwrap_or_else(|e| e.into_inner());
            let Some(st) = guard.as_mut().filter(|s| !s.matches.is_empty()) else { return SearchInfo::default() };
            let n = st.matches.len();
            let cur = st.current.unwrap_or(if forward { n - 1 } else { 0 });
            let next = if forward { (cur + 1) % n } else { (cur + n - 1) % n };
            st.current = Some(next);
            st.matches[next].start.0
        };
        self.reveal_line(line);
        self.search_info()
    }

    pub fn search_info(&self) -> SearchInfo {
        match self.search.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            Some(st) => SearchInfo { total: st.matches.len(), current: st.current, truncated: st.truncated },
            None => SearchInfo::default(),
        }
    }

    /// 찾기를 끈다(강조 지움).
    pub fn clear_search(&self) {
        *self.search.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.dirty.store(false, Ordering::Release);
    }

    /// 격자 줄이 화면 가운데쯤 보이게 스크롤한다(이미 보이면 그대로).
    fn reveal_line(&self, line: i32) {
        let mut term = self.term.lock();
        let rows = term.screen_lines() as i32;
        let offset = term.grid().display_offset() as i32;
        let row = line + offset;
        if (0..rows).contains(&row) {
            return;
        }
        let want = (rows / 2 - line).clamp(0, term.history_size() as i32);
        term.scroll_display(Scroll::Delta(want - offset));
        self.dirty.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod search_tests {
    use super::*;

    #[test]
    fn special_characters_are_literal() {
        assert_eq!(escape_regex("a.b*c"), "a\\.b\\*c");
        assert_eq!(escape_regex("(x)[y]{z}|^$+?\\"), "\\(x\\)\\[y\\]\\{z\\}\\|\\^\\$\\+\\?\\\\");
        assert_eq!(escape_regex("한글 abc"), "한글 abc");
    }
}
