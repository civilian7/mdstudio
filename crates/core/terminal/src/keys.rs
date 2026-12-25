//! 키·마우스·붙여넣기를 PTY 로 보낼 바이트로 바꾼다(xterm 방식). 툴킷 독립.
//!
//! 키 이름은 GPUI `Keystroke.key` 와 같은 소문자 이름(`enter`·`up`·`f5`·`pageup` …)이다.
//! 글자 입력(수정 키 없는 문자)은 `None` 을 돌려준다: 입력기(IME) 경로로 들어온다.

/// 수정 키.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

impl Mods {
    /// xterm 수정 키 값(1 + shift + 2·alt + 4·ctrl). 없으면 `None`.
    fn param(self) -> Option<u8> {
        let v = 1 + u8::from(self.shift) + 2 * u8::from(self.alt) + 4 * u8::from(self.ctrl);
        (v > 1).then_some(v)
    }
}

fn csi_letter(letter: u8, mods: Mods, app: bool) -> Vec<u8> {
    match mods.param() {
        Some(m) => format!("\x1b[1;{m}{}", letter as char).into_bytes(),
        None if app => vec![0x1b, b'O', letter],
        None => vec![0x1b, b'[', letter],
    }
}

fn csi_tilde(n: u8, mods: Mods) -> Vec<u8> {
    match mods.param() {
        Some(m) => format!("\x1b[{n};{m}~").into_bytes(),
        None => format!("\x1b[{n}~").into_bytes(),
    }
}

/// 키 하나의 바이트. `key_char` 는 입력된 글자(Shift 반영), `app_cursor` 는 애플리케이션 커서 키 모드.
pub fn encode_key(key: &str, key_char: Option<&str>, mods: Mods, app_cursor: bool) -> Option<Vec<u8>> {
    let alt_prefix = |mut v: Vec<u8>| {
        if mods.alt {
            v.insert(0, 0x1b);
        }
        v
    };
    match key {
        "enter" => return Some(alt_prefix(vec![b'\r'])),
        "tab" => {
            return Some(if mods.shift { b"\x1b[Z".to_vec() } else { alt_prefix(vec![b'\t']) });
        }
        "escape" => return Some(vec![0x1b]),
        "backspace" => return Some(alt_prefix(vec![if mods.ctrl { 0x08 } else { 0x7f }])),
        "up" => return Some(csi_letter(b'A', mods, app_cursor)),
        "down" => return Some(csi_letter(b'B', mods, app_cursor)),
        "right" => return Some(csi_letter(b'C', mods, app_cursor)),
        "left" => return Some(csi_letter(b'D', mods, app_cursor)),
        "home" => return Some(csi_letter(b'H', mods, app_cursor)),
        "end" => return Some(csi_letter(b'F', mods, app_cursor)),
        "pageup" => return Some(csi_tilde(5, mods)),
        "pagedown" => return Some(csi_tilde(6, mods)),
        "insert" => return Some(csi_tilde(2, mods)),
        "delete" => return Some(csi_tilde(3, mods)),
        "f1" | "f2" | "f3" | "f4" => {
            let letter = b'P' + (key.as_bytes()[1] - b'1');
            return Some(match mods.param() {
                Some(m) => format!("\x1b[1;{m}{}", letter as char).into_bytes(),
                None => vec![0x1b, b'O', letter],
            });
        }
        "f5" => return Some(csi_tilde(15, mods)),
        "f6" => return Some(csi_tilde(17, mods)),
        "f7" => return Some(csi_tilde(18, mods)),
        "f8" => return Some(csi_tilde(19, mods)),
        "f9" => return Some(csi_tilde(20, mods)),
        "f10" => return Some(csi_tilde(21, mods)),
        "f11" => return Some(csi_tilde(23, mods)),
        "f12" => return Some(csi_tilde(24, mods)),
        _ => {}
    }
    // 한 글자 키: Ctrl/Alt 조합만 여기서 처리한다(그냥 글자는 입력기 경로)
    let ch = if key == "space" { ' ' } else { single_char(key)? };
    if mods.ctrl {
        let byte = match ch.to_ascii_lowercase() {
            c @ 'a'..='z' => c as u8 - b'a' + 1,
            ' ' | '@' | '2' => 0,
            '[' | '3' => 0x1b,
            '\\' | '4' => 0x1c,
            ']' | '5' => 0x1d,
            '^' | '6' => 0x1e,
            '_' | '-' | '/' | '7' => 0x1f,
            '8' => 0x7f,
            _ => return None,
        };
        return Some(alt_prefix(vec![byte]));
    }
    if mods.alt {
        // Meta: ESC + 글자(Shift 가 있으면 입력된 글자)
        let text = key_char.filter(|t| !t.is_empty()).map(str::to_string).unwrap_or_else(|| ch.to_string());
        let mut v = vec![0x1b];
        v.extend_from_slice(text.as_bytes());
        return Some(v);
    }
    None
}

fn single_char(key: &str) -> Option<char> {
    let mut it = key.chars();
    let c = it.next()?;
    it.next().is_none().then_some(c)
}

/// 붙여넣을 바이트. 줄 끝은 CR 하나로(CRLF 를 보내면 PowerShell 이 연속 입력 `>>` 를 띄운다),
/// ESC 와 그 밖의 제어 문자는 뺀다(붙여넣기 구간을 일찍 끝내거나 Ctrl+C 를 보내는 것을 막는다).
/// 셸이 bracketed paste 를 켰으면 `ESC[200~ … ESC[201~` 로 감싼다.
pub fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    let mut s = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                s.push('\r');
            }
            '\n' => s.push('\r'),
            '\t' => s.push('\t'),
            c if c.is_control() => {}
            c => s.push(c),
        }
    }
    if bracketed {
        format!("\x1b[200~{s}\x1b[201~").into_bytes()
    } else {
        s.into_bytes()
    }
}

/// 붙여넣을 글이 여러 줄인가(확인 대화상자용).
pub fn is_multiline(text: &str) -> bool {
    text.trim_end_matches(['\r', '\n']).contains(['\r', '\n'])
}

/// 마우스 사건 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseKind {
    Press,
    Release,
    Drag,
    Move,
    WheelUp,
    WheelDown,
}

/// 마우스 보고. `button`: 0 왼쪽, 1 가운데, 2 오른쪽. `col`·`row` 는 0부터. SGR 이면 `ESC[<b;x;yM/m`,
/// 아니면 옛 방식(좌표 223 초과는 못 보낸다 → `None`).
pub fn encode_mouse(sgr: bool, button: u8, kind: MouseKind, mods: Mods, col: usize, row: usize) -> Option<Vec<u8>> {
    let mut b = match kind {
        MouseKind::Press | MouseKind::Release => button.min(2),
        MouseKind::Drag => button.min(2) + 32,
        MouseKind::Move => 35,
        MouseKind::WheelUp => 64,
        MouseKind::WheelDown => 65,
    };
    if mods.shift {
        b += 4;
    }
    if mods.alt {
        b += 8;
    }
    if mods.ctrl {
        b += 16;
    }
    let (x, y) = (col + 1, row + 1);
    if sgr {
        let end = if kind == MouseKind::Release { 'm' } else { 'M' };
        Some(format!("\x1b[<{b};{x};{y}{end}").into_bytes())
    } else {
        if x > 223 || y > 223 {
            return None;
        }
        let b = if kind == MouseKind::Release { 3 + (b & !3) } else { b };
        Some(vec![0x1b, b'[', b'M', b + 32, x as u8 + 32, y as u8 + 32])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Mods = Mods { shift: false, ctrl: false, alt: false };
    const CTRL: Mods = Mods { shift: false, ctrl: true, alt: false };
    const ALT: Mods = Mods { shift: false, ctrl: false, alt: true };

    fn enc(key: &str, mods: Mods) -> Option<Vec<u8>> {
        encode_key(key, None, mods, false)
    }

    #[test]
    fn control_letters() {
        assert_eq!(enc("c", CTRL), Some(vec![3]));
        assert_eq!(enc("d", CTRL), Some(vec![4]));
        assert_eq!(enc("z", CTRL), Some(vec![26]));
        assert_eq!(enc("l", CTRL), Some(vec![12]));
        assert_eq!(enc("space", CTRL), Some(vec![0]));
        assert_eq!(enc("[", CTRL), Some(vec![0x1b]));
    }

    #[test]
    fn plain_characters_go_through_the_ime_path() {
        assert_eq!(enc("a", NONE), None);
        assert_eq!(enc("space", NONE), None);
        assert_eq!(enc("가", NONE), None);
    }

    #[test]
    fn alt_is_meta() {
        assert_eq!(enc("b", ALT), Some(b"\x1bb".to_vec()));
        assert_eq!(encode_key("b", Some("B"), Mods { shift: true, alt: true, ctrl: false }, false), Some(b"\x1bB".to_vec()));
        assert_eq!(enc("backspace", ALT), Some(vec![0x1b, 0x7f]));
    }

    #[test]
    fn enter_is_a_single_cr() {
        assert_eq!(enc("enter", NONE), Some(vec![b'\r']));
    }

    #[test]
    fn arrows_follow_the_application_cursor_mode() {
        assert_eq!(encode_key("up", None, NONE, false), Some(b"\x1b[A".to_vec()));
        assert_eq!(encode_key("up", None, NONE, true), Some(b"\x1bOA".to_vec()));
        assert_eq!(enc("left", CTRL), Some(b"\x1b[1;5D".to_vec()));
        assert_eq!(enc("right", ALT), Some(b"\x1b[1;3C".to_vec()));
        // 수정 키가 있으면 애플리케이션 모드여도 CSI 1;m
        assert_eq!(encode_key("up", None, CTRL, true), Some(b"\x1b[1;5A".to_vec()));
    }

    #[test]
    fn editing_and_function_keys() {
        assert_eq!(enc("delete", NONE), Some(b"\x1b[3~".to_vec()));
        assert_eq!(enc("pageup", NONE), Some(b"\x1b[5~".to_vec()));
        assert_eq!(enc("f1", NONE), Some(b"\x1bOP".to_vec()));
        assert_eq!(enc("f5", NONE), Some(b"\x1b[15~".to_vec()));
        assert_eq!(enc("f12", CTRL), Some(b"\x1b[24;5~".to_vec()));
        assert_eq!(enc("tab", Mods { shift: true, ..NONE }), Some(b"\x1b[Z".to_vec()));
    }

    #[test]
    fn paste_normalizes_line_ends_and_strips_controls() {
        assert_eq!(paste_bytes("a\r\nb\nc\rd", false), b"a\rb\rc\rd");
        assert_eq!(paste_bytes("x\x1b[201~y\x03z", false), b"x[201~yz");
        assert_eq!(paste_bytes("ls", true), b"\x1b[200~ls\x1b[201~");
        assert_eq!(paste_bytes("한글\t끝", false), "한글\t끝".as_bytes());
        assert!(is_multiline("a\nb"));
        assert!(!is_multiline("a\n"));
        assert!(!is_multiline("abc"));
    }

    #[test]
    fn mouse_reports() {
        assert_eq!(encode_mouse(true, 0, MouseKind::Press, NONE, 0, 0), Some(b"\x1b[<0;1;1M".to_vec()));
        assert_eq!(encode_mouse(true, 0, MouseKind::Release, NONE, 9, 4), Some(b"\x1b[<0;10;5m".to_vec()));
        assert_eq!(encode_mouse(true, 0, MouseKind::WheelUp, NONE, 0, 0), Some(b"\x1b[<64;1;1M".to_vec()));
        assert_eq!(encode_mouse(true, 0, MouseKind::Drag, CTRL, 1, 1), Some(b"\x1b[<48;2;2M".to_vec()));
        assert_eq!(encode_mouse(false, 0, MouseKind::Press, NONE, 0, 0), Some(vec![0x1b, b'[', b'M', 32, 33, 33]));
        assert_eq!(encode_mouse(false, 0, MouseKind::Press, NONE, 300, 0), None);
    }
}
