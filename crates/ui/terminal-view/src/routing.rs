//! 터미널에 초점이 있을 때 키가 어디로 가는가(docs/39 4.3). 순수 규칙이라 시험할 수 있다.
//!
//! 원칙: **모든 키는 셸로 간다**(Ctrl+C/D/Z/L/R, Tab, Esc …). 앱으로 통과시키는 키는 아래 목록뿐이다.
//! - F1(도움말), Alt+숫자(도구 창 토글), Ctrl+Tab·Ctrl+Shift+Tab(문서 탭), Ctrl+F4·Alt+F4(탭·창 닫기),
//!   Ctrl+`(터미널 토글), Ctrl+Shift+T(새 터미널).
//! - 터미널 자신의 명령: Ctrl+Shift+C/V/A(복사·붙여넣기·모두 선택), Ctrl+Insert / Shift+Insert, macOS Cmd+C/V/A,
//!   Shift+PageUp/PageDown/Home/End(스크롤백, 전체 화면 프로그램 안에서는 프로그램에게).
//! - macOS Cmd 키는 셸에 뜻이 없다. 위 통과 키의 Cmd 판(Cmd+`·새 터미널 키)과 앱·창 키(Cmd+Q·W·H·M, Cmd+Shift+[ / ] 탭 넘기기)만
//!   앱으로 가고, 나머지 Cmd 키는 먹기만 한다(2026-11-26 맥 점검: 전에는 모두 앱으로 가서 Cmd+B·Cmd+Shift+T 같은 문서 편집 명령이
//!   터미널에 초점이 있는데도 문서에 들었다 — Windows 에서는 같은 키 Ctrl+B 가 셸로 간다).

/// 수정 키.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct M {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub platform: bool,
}

/// 키의 갈 곳.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// 앱 단축키에 맡긴다.
    App,
    Copy,
    Paste,
    SelectAll,
    /// 찾기 줄 열기(Ctrl+Shift+F).
    Find,
    ScrollPage { up: bool },
    ScrollEdge { top: bool },
    /// 셸로 보낸다(글자 입력은 입력기 경로).
    Shell,
    /// 먹기만 한다(셸에도 앱 단축키에도 보내지 않는다 — 셸에 뜻이 없는 macOS Cmd 키).
    Ignore,
}

/// 앱 전역 키 중 터미널 안에서도 살려 두는 키 이름 목록(문서·시험용, 기본 [`PassKeys`]).
pub const PASS_THROUGH: &[&str] = &["F1", "Alt+0..9", "Ctrl+Tab", "Ctrl+Shift+Tab", "Ctrl+F4", "Alt+F4", "Ctrl+`", "Ctrl+Shift+T", "Ctrl+Shift+F(찾기)"];

/// '새 터미널' 키(터미널 안에서도 앱으로 통과).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NewTerminalKey {
    /// Ctrl+Shift+T(SQLStudio).
    #[default]
    CtrlShiftT,
    /// Ctrl+Shift+`(VS Code, MDStudio — Ctrl+Shift+T 는 표 편집).
    CtrlShiftBacktick,
}

/// 앱마다 다른 통과 키.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassKeys {
    /// Alt+숫자를 앱으로(SQLStudio = 도구 창 토글). 끄면 셸로(MDStudio 는 Alt+숫자가 제목 서식이라 터미널 안에서는 뜻이 없다).
    pub alt_digits: bool,
    pub new_terminal: NewTerminalKey,
}

impl Default for PassKeys {
    fn default() -> Self {
        Self { alt_digits: true, new_terminal: NewTerminalKey::CtrlShiftT }
    }
}

/// 기본 통과 키([`PassKeys::default`], SQLStudio)로 고른다.
pub fn route(key: &str, m: M, alt_screen: bool) -> Route {
    route_with(key, m, alt_screen, PassKeys::default())
}

pub fn route_with(key: &str, m: M, alt_screen: bool, pass: PassKeys) -> Route {
    if m.platform && !m.ctrl && !m.alt {
        return match key {
            "c" if !m.shift => Route::Copy,
            "v" if !m.shift => Route::Paste,
            "a" if !m.shift => Route::SelectAll,
            "f" if !m.shift => Route::Find,
            // 앱·창 키(Windows 의 Alt+F4·Ctrl+F4 자리), 탭 넘기기(Ctrl+Tab 자리)
            "q" | "w" | "h" | "m" if !m.shift => Route::App,
            "[" | "]" | "{" | "}" if m.shift => Route::App,
            "`" if !m.shift => Route::App,
            "t" if m.shift && pass.new_terminal == NewTerminalKey::CtrlShiftT => Route::App,
            "`" | "~" if m.shift && pass.new_terminal == NewTerminalKey::CtrlShiftBacktick => Route::App,
            _ => Route::Ignore,
        };
    }
    if m.platform {
        // Cmd 와 Ctrl·Alt 를 함께 누른 것: 탭·창 키만 앱으로, 나머지는 셸에 뜻이 없어 먹는다
        return if key == "tab" || key == "f4" { Route::App } else { Route::Ignore };
    }
    if key == "f1" && !m.ctrl && !m.alt && !m.shift {
        return Route::App;
    }
    if pass.alt_digits && m.alt && !m.ctrl && key.len() == 1 && key.as_bytes()[0].is_ascii_digit() {
        return Route::App;
    }
    if (m.ctrl && key == "tab") || (m.ctrl && key == "f4") || (m.alt && key == "f4") {
        return Route::App;
    }
    if m.ctrl && !m.alt && !m.shift && key == "`" {
        return Route::App;
    }
    if m.ctrl && m.shift && !m.alt {
        match key {
            "t" if pass.new_terminal == NewTerminalKey::CtrlShiftT => return Route::App,
            "`" | "~" if pass.new_terminal == NewTerminalKey::CtrlShiftBacktick => return Route::App,
            "c" => return Route::Copy,
            "v" => return Route::Paste,
            "a" => return Route::SelectAll,
            "f" => return Route::Find,
            _ => {}
        }
    }
    if key == "insert" && !m.alt {
        if m.ctrl && !m.shift {
            return Route::Copy;
        }
        if m.shift && !m.ctrl {
            return Route::Paste;
        }
    }
    if m.shift && !m.ctrl && !m.alt && !alt_screen {
        match key {
            "pageup" => return Route::ScrollPage { up: true },
            "pagedown" => return Route::ScrollPage { up: false },
            "home" => return Route::ScrollEdge { top: true },
            "end" => return Route::ScrollEdge { top: false },
            _ => {}
        }
    }
    Route::Shell
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: M = M { ctrl: false, alt: false, shift: false, platform: false };
    const CTRL: M = M { ctrl: true, ..NONE };
    const ALT: M = M { alt: true, ..NONE };
    const CS: M = M { ctrl: true, shift: true, ..NONE };

    #[test]
    fn shell_signals_stay_in_the_shell() {
        for k in ["c", "d", "z", "l", "r", "a", "e", "u", "w", "s", "q", "o"] {
            assert_eq!(route(k, CTRL, false), Route::Shell, "Ctrl+{k}");
        }
        assert_eq!(route("tab", NONE, false), Route::Shell);
        assert_eq!(route("escape", NONE, false), Route::Shell);
        assert_eq!(route("f5", NONE, false), Route::Shell);
        assert_eq!(route("enter", CTRL, false), Route::Shell);
        assert_eq!(route("b", ALT, false), Route::Shell);
    }

    #[test]
    fn app_keys_pass_through() {
        assert_eq!(route("f1", NONE, false), Route::App);
        assert_eq!(route("1", ALT, false), Route::App);
        assert_eq!(route("9", ALT, false), Route::App);
        assert_eq!(route("tab", CTRL, false), Route::App);
        assert_eq!(route("tab", CS, false), Route::App);
        assert_eq!(route("f4", CTRL, false), Route::App);
        assert_eq!(route("`", CTRL, false), Route::App);
        assert_eq!(route("t", CS, false), Route::App);
    }

    #[test]
    fn terminal_commands() {
        assert_eq!(route("c", CS, false), Route::Copy);
        assert_eq!(route("v", CS, false), Route::Paste);
        assert_eq!(route("a", CS, false), Route::SelectAll);
        assert_eq!(route("f", CS, false), Route::Find);
        assert_eq!(route("f", CTRL, false), Route::Shell, "Ctrl+F 는 셸(readline 앞으로)");
        assert_eq!(route("insert", CTRL, false), Route::Copy);
        assert_eq!(route("insert", M { shift: true, ..NONE }, false), Route::Paste);
        let mac = M { platform: true, ..NONE };
        assert_eq!(route("c", mac, false), Route::Copy);
        assert_eq!(route("q", mac, false), Route::App);
    }

    /// macOS Cmd: 통과 키의 Cmd 판·앱·창 키만 앱으로, 문서 편집 명령 키(Cmd+B 등)는 먹는다.
    #[test]
    fn mac_command_keys_pass_only_app_and_window_keys() {
        let cmd = M { platform: true, ..NONE };
        let cmd_shift = M { platform: true, shift: true, ..NONE };
        for k in ["q", "w", "h", "m", "`"] {
            assert_eq!(route(k, cmd, false), Route::App, "Cmd+{k}");
        }
        assert_eq!(route("]", cmd_shift, false), Route::App, "Cmd+Shift+] 탭 넘기기");
        assert_eq!(route("t", cmd_shift, false), Route::App, "기본(SQLStudio) 새 터미널");
        for k in ["b", "i", "s", "k", "1", "e"] {
            assert_eq!(route(k, cmd, false), Route::Ignore, "Cmd+{k} 는 문서에 들면 안 된다");
        }
        let md = PassKeys { alt_digits: false, new_terminal: NewTerminalKey::CtrlShiftBacktick };
        assert_eq!(route_with("t", cmd_shift, false, md), Route::Ignore, "MDStudio Cmd+Shift+T 는 표 편집 — 터미널 안에서는 먹는다");
        assert_eq!(route_with("`", cmd_shift, false, md), Route::App, "MDStudio 새 터미널");
    }

    #[test]
    fn pass_keys_choose_alt_digits_and_the_new_terminal_key() {
        let md = PassKeys { alt_digits: false, new_terminal: NewTerminalKey::CtrlShiftBacktick };
        assert_eq!(route_with("1", ALT, false, md), Route::Shell, "Alt+숫자는 셸로");
        assert_eq!(route_with("t", CS, false, md), Route::Shell, "Ctrl+Shift+T 는 셸로");
        assert_eq!(route_with("`", CS, false, md), Route::App);
        assert_eq!(route_with("~", CS, false, md), Route::App);
        assert_eq!(route_with("`", CTRL, false, md), Route::App, "Ctrl+` 는 늘 앱(토글)");
        assert_eq!(route_with("f1", NONE, false, md), Route::App);
        assert_eq!(route_with("f", CS, false, md), Route::Find);
        assert_eq!(route("`", CS, false), Route::Shell, "기본(SQLStudio)은 Ctrl+Shift+` 를 셸로");
    }

    #[test]
    fn shift_page_keys_scroll_the_history_except_in_full_screen_programs() {
        let s = M { shift: true, ..NONE };
        assert_eq!(route("pageup", s, false), Route::ScrollPage { up: true });
        assert_eq!(route("end", s, false), Route::ScrollEdge { top: false });
        assert_eq!(route("pageup", s, true), Route::Shell);
        assert_eq!(route("pageup", NONE, false), Route::Shell);
    }
}
