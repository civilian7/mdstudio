//! 내장 터미널 도구 창(docs/39): `lumi-terminal`(alacritty_terminal + ConPTY/openpty) 세션을 GPUI 로 그리고 입력을 잇는다.
//! SQLStudio 와 MDStudio 가 같이 쓴다(2026-11-07 SQLStudio `src/terminal/`에서 옮김).
//!
//! - 패널 [`TerminalPanel`]: 세션 칩 줄·셀 격자 그리기·선택·스크롤백·스크롤바·찾기 줄·입력기(`EntityInputHandler`)·붙여넣기 확인.
//! - 키 규칙 [`routing`]: 터미널 초점에서는 모든 키가 셸로 간다. 앱으로 통과시키는 키는 목록뿐이다([`PassKeys`]로 앱마다 고른다).
//! - 앱 차이는 [`TerminalHost`] 하나: 설정(셸·스크롤백·깜빡임·붙여넣기 확인·글꼴 크기), 시작 폴더, 덧붙일 환경 변수, 통과 키.
//! - **입력은 사용자가 낸 것만 셸로 간다.** 이 크레이트에는 AI·스크립트·MCP 가 쓰는 입력 경로가 없다.
//!
//! 앱이 할 일: [`set_host`](시작 때 한 번) → [`install_key_intercept`] → 패널을 만들어 `cx.set_global(TerminalPanelHandle(..))` →
//! 도구 창 탭으로 등록. 문구는 앱 카탈로그가 [`REQUIRED_KEYS`]를 갖고 있어야 한다(SQLStudio `main.ftl`, MDStudio `terminal.ftl`).
//! 붙여넣기 확인 대화상자의 F1 문맥은 [`HELP_CONTEXT`], 패널 키 문맥은 [`TERMINAL_CONTEXT`]다.

mod palette;
pub mod panel;
mod plan;
pub mod routing;
#[doc(hidden)]
pub mod scrollbar;

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::{App, Global};

pub use panel::{TerminalPanel, TerminalPanelHandle};
pub use routing::{NewTerminalKey, PassKeys};

/// 패널 키 문맥(F1 도움말 쪽 고르기·키 가로채기·키맵 시험이 이 이름을 본다).
pub const TERMINAL_CONTEXT: &str = "LumiTerminal";
/// 여러 줄 붙여넣기 확인 대화상자의 F1 문맥.
pub const HELP_CONTEXT: &str = "HelpTerminal";

/// 패널이 쓰는 문구 키(앱 카탈로그에 있어야 한다).
pub const REQUIRED_KEYS: &[&str] = &[
    "terminal-new",
    "terminal-shells",
    "terminal-close",
    "terminal-copy",
    "terminal-paste",
    "terminal-select_all",
    "terminal-clear",
    "terminal-restart",
    "terminal-exited",
    "terminal-exited-unknown",
    "terminal-exited-short",
    "terminal-empty-title",
    "terminal-empty-hint",
    "terminal-error-title",
    "terminal-paste-title",
    "terminal-paste-message",
    "terminal-paste-ok",
    "terminal-find-placeholder",
    "terminal-find-none",
    "terminal-find-prev",
    "terminal-find-next",
    "terminal-find-case",
    "terminal-find-close",
];

/// 패널이 새 터미널을 열 때 읽는 설정(앱 설정 `[terminal]`의 공통 칸).
#[derive(Clone, Debug, PartialEq)]
pub struct TerminalOptions {
    /// 셸: `auto`(pwsh → Windows PowerShell → cmd) · `pwsh` · `powershell` · `cmd` · `gitbash` · 실행 파일 경로.
    pub shell: String,
    /// 스크롤백 줄 수.
    pub scrollback: usize,
    /// 커서 깜빡임.
    pub cursor_blink: bool,
    /// 여러 줄 붙여넣기 확인.
    pub confirm_paste: bool,
    /// 글꼴 크기(px). `None` = 편집기 글꼴 크기(확대·축소를 따른다).
    pub font_size: Option<f32>,
}

impl Default for TerminalOptions {
    fn default() -> Self {
        Self { shell: "auto".into(), scrollback: 5_000, cursor_blink: true, confirm_paste: true, font_size: None }
    }
}

/// 새 터미널의 시작 자리.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StartSpec {
    /// 시작 폴더(`None` = 셸 기본).
    pub cwd: Option<PathBuf>,
    /// 기본 환경(`TERM`·`COLORTERM`·`TERM_PROGRAM`) 뒤에 덧붙일 변수(같은 이름이면 이것이 이긴다). **비밀을 넣지 않는다.**
    pub env: Vec<(String, String)>,
}

/// 앱이 패널에 알려 주는 것.
pub trait TerminalHost: 'static {
    /// 지금 설정.
    fn options(&self, cx: &App) -> TerminalOptions;
    /// 새 터미널의 시작 폴더·덧붙일 환경 변수(새 터미널을 열 때마다 묻는다).
    fn start(&self, cx: &App) -> StartSpec;
    /// 터미널 안에서도 앱으로 통과시키는 키.
    fn pass_keys(&self) -> PassKeys {
        PassKeys::default()
    }
    /// 새 터미널의 `TERM_PROGRAM`(부르는 앱 이름). 기본은 예전 고정값(`lumi_terminal::env::DEFAULT_TERM_PROGRAM`).
    fn program_name(&self) -> &'static str {
        lumi_terminal::env::DEFAULT_TERM_PROGRAM
    }
}

struct HostGlobal(Rc<dyn TerminalHost>);
impl Global for HostGlobal {}

/// 앱 시작 때 한 번 건다.
pub fn set_host(cx: &mut App, host: impl TerminalHost) {
    cx.set_global(HostGlobal(Rc::new(host)));
}

fn host(cx: &App) -> Option<Rc<dyn TerminalHost>> {
    cx.try_global::<HostGlobal>().map(|h| h.0.clone())
}

pub(crate) fn options(cx: &App) -> TerminalOptions {
    host(cx).map(|h| h.options(cx)).unwrap_or_default()
}

pub(crate) fn start_spec(cx: &App) -> StartSpec {
    host(cx).map(|h| h.start(cx)).unwrap_or_default()
}

pub(crate) fn program_name(cx: &App) -> &'static str {
    host(cx).map_or(lumi_terminal::env::DEFAULT_TERM_PROGRAM, |h| h.program_name())
}

pub(crate) fn pass_keys(cx: &App) -> PassKeys {
    host(cx).map(|h| h.pass_keys()).unwrap_or_default()
}

/// 터미널에 초점이 있으면 키를 앱 단축키보다 먼저 받는다(통과 목록 밖의 키는 모두 셸로). 앱 시작 때 한 번.
pub fn install_key_intercept(cx: &mut App) {
    cx.intercept_keystrokes(|ev, window, cx| {
        if !ev.context_stack.iter().any(|c| c.contains(TERMINAL_CONTEXT)) {
            return;
        }
        let Some(h) = cx.try_global::<TerminalPanelHandle>().map(|h| h.0.clone()) else { return };
        let handled = h.update(cx, |p, cx| p.on_keystroke(&ev.keystroke, window, cx)).unwrap_or(false);
        if handled {
            cx.stop_propagation();
        }
    })
    .detach();
}

/// 홈 폴더(있을 때만).
pub fn home_dir() -> Option<PathBuf> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_dir())
}

/// 시험용: 스크롤바 막대 모양(트랙 위 y·길이).
#[doc(hidden)]
pub fn scrollbar_geometry_for_test(track: f32, rows: usize, history: usize, offset: usize, min_thumb: f32) -> Option<scrollbar::Geom> {
    scrollbar::geometry(track, rows, history, offset, min_thumb)
}
