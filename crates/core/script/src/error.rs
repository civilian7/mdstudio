//! 스크립트 오류(위치 포함)와 호스트 함수 오류.

use crate::control::{StopReason, WaitError};

/// 오류 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// 구문 오류(실행 전 컴파일).
    Syntax,
    /// 스크립트가 던진 예외(호스트 오류 포함).
    Exception,
    /// 권한 거부(호스트가 [`HostError::Denied`]로 던진 `PermissionError`: 쓰기·DDL·위험 문장·네트워크·파일 허가 밖). CLI 종료 코드 3.
    Permission,
    /// 사용자가 중지했다.
    Cancelled,
    /// 벽시계 한도.
    Timeout,
    /// JS 실행 시간 한도(무한 루프 등).
    CpuLimit,
    /// JS 힙 한도.
    Memory,
    /// JS 스택 한도(깊은 재귀).
    Stack,
    /// 호스트 함수가 패닉했다(버그). 스크립트 스레드는 살아 있다.
    HostPanic,
    /// 엔진·스레드를 만들지 못했다.
    Engine,
    /// 스크립트가 `exit(code)`(0 아닌 값, 1~255)로 끝냈다. `exit(0)`은 오류가 아니다(성공).
    Exit(u8),
}

/// 스크립트 실행 오류. 위치는 스크립트 파일 기준(줄·열 1부터).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptError {
    pub kind: ErrorKind,
    pub message: String,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    /// JS 스택(있으면).
    pub stack: Option<String>,
    /// 오류가 첫 스크립트가 아닌 모듈(`import`한 파일)에서 났으면 그 자리 `파일:줄:열`. 이때 `line`·`column`은 첫 스크립트에서 그 모듈을
    /// 부른 자리(스택에 있으면)이고, 없으면(모듈을 읽을 때 난 오류) 비어 있다.
    pub origin: Option<String>,
}

impl ScriptError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into(), file: None, line: None, column: None, stack: None, origin: None }
    }

    pub(crate) fn stopped(reason: StopReason) -> Self {
        match reason {
            StopReason::Cancelled => Self::new(ErrorKind::Cancelled, "cancelled"),
            StopReason::WallTimeout => Self::new(ErrorKind::Timeout, "time limit exceeded"),
            StopReason::CpuTimeout => Self::new(ErrorKind::CpuLimit, "script CPU time limit exceeded"),
            StopReason::Exit(code) => Self::new(ErrorKind::Exit(code.clamp(0, 255) as u8), format!("exit({code})")),
        }
    }

    /// `exit(n)`으로 끝났으면 n.
    pub fn exit_code(&self) -> Option<i32> {
        match self.kind {
            ErrorKind::Exit(c) => Some(i32::from(c)),
            _ => None,
        }
    }

    /// `파일:줄:열` (있는 것만).
    pub fn location(&self) -> Option<String> {
        let line = self.line?;
        let file = self.file.as_deref().unwrap_or("");
        Some(match self.column {
            Some(c) => format!("{file}:{line}:{c}"),
            None => format!("{file}:{line}"),
        })
    }
}

impl std::fmt::Display for ScriptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (&self.origin, self.location()) {
            (Some(o), Some(at)) => write!(f, "{} ({o}, {at})", self.message),
            (Some(o), None) => write!(f, "{} ({o})", self.message),
            (None, Some(at)) => write!(f, "{} ({at})", self.message),
            (None, None) => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for ScriptError {}

/// 호스트 함수가 돌려주는 오류. 엔진이 JS 예외로 바꿔 던진다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostError {
    /// `Error(message)`.
    Message(String),
    /// `TypeError(message)`(인자 타입이 틀림).
    Type(String),
    /// `RangeError(message)`.
    Range(String),
    /// 권한 거부: JS `PermissionError`(name)로 던진다 — 스크립트가 `e.name === 'PermissionError'`로 가를 수 있고, 잡지 않으면
    /// [`ErrorKind::Permission`].
    Denied(String),
    /// 실행이 멈췄다(취소·한도). 엔진이 실행을 끊는다 — JS 가 잡아도 이어서 돌지 않는다.
    Stopped(StopReason),
}

impl HostError {
    pub fn msg(m: impl Into<String>) -> Self {
        HostError::Message(m.into())
    }

    pub fn type_err(m: impl Into<String>) -> Self {
        HostError::Type(m.into())
    }
}

impl From<WaitError> for HostError {
    fn from(e: WaitError) -> Self {
        match e {
            WaitError::Stopped(r) => HostError::Stopped(r),
            WaitError::Deadline => HostError::Message("statement time limit exceeded; the statement was cancelled".into()),
        }
    }
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HostError::Message(m) | HostError::Type(m) | HostError::Range(m) | HostError::Denied(m) => f.write_str(m),
            HostError::Stopped(r) => write!(f, "{}", ScriptError::stopped(*r).message),
        }
    }
}

impl std::error::Error for HostError {}

/// JS 스택 글에서 `file` 의 첫 위치(줄, 열)를 찾는다. 꼴: `    at f (a.js:3:5)`, `    at a.js:3:5`.
pub(crate) fn location_in_stack(stack: &str, file: &str) -> Option<(u32, Option<u32>)> {
    for line in stack.lines() {
        let Some(pos) = line.find(file) else { continue };
        let rest = &line[pos + file.len()..];
        let Some(rest) = rest.strip_prefix(':') else { continue };
        let mut parts = rest.split(|c: char| !c.is_ascii_digit());
        let l = parts.next().and_then(|s| s.parse::<u32>().ok());
        let c = rest
            .split_once(':')
            .map(|(_, r)| r.chars().take_while(char::is_ascii_digit).collect::<String>())
            .and_then(|s| s.parse::<u32>().ok());
        if let Some(l) = l {
            return Some((l, c));
        }
    }
    None
}

/// 스택의 첫 사용자 자리(`<lumi-db>` 같은 머리글 자리는 건너뜀): (파일, 줄, 열).
pub(crate) fn first_user_frame(stack: &str) -> Option<(String, u32, Option<u32>)> {
    for line in stack.lines() {
        let t = line.trim();
        let Some(t) = t.strip_prefix("at ") else { continue };
        // `f (a.js:3:5)` 또는 `a.js:3:5`
        let loc = match (t.rfind('('), t.ends_with(')')) {
            (Some(p), true) => &t[p + 1..t.len() - 1],
            _ => t,
        };
        if loc.starts_with('<') || loc == "native" {
            continue;
        }
        let mut it = loc.rsplitn(3, ':');
        let (a, b, c) = (it.next(), it.next(), it.next());
        let (file, l, col) = match (a, b, c) {
            (Some(col), Some(l), Some(file)) if l.chars().all(|c| c.is_ascii_digit()) && col.chars().all(|c| c.is_ascii_digit()) => (file, l, Some(col)),
            (Some(l), Some(file), _) if l.chars().all(|c| c.is_ascii_digit()) => (file, l, None),
            _ => continue,
        };
        if let Ok(l) = l.parse::<u32>() {
            return Some((file.to_string(), l, col.and_then(|c| c.parse().ok())));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_user_frame_skips_preludes() {
        let s = "    at sel (<lumi-db>:12:3)
    at f (lib/a.js:2:42)
    at <anonymous> (main.js:3:3)
";
        assert_eq!(first_user_frame(s), Some(("lib/a.js".into(), 2, Some(42))));
        assert_eq!(first_user_frame("    at main.js:7
"), Some(("main.js".into(), 7, None)));
        assert_eq!(first_user_frame("    at native
"), None);
    }

    #[test]
    fn finds_first_frame_in_script_file() {
        let s = "    at sel (<lumi-db>:12:3)\n    at <eval> (월매출.js:7:14)\n    at <eval> (월매출.js:2:1)\n";
        assert_eq!(location_in_stack(s, "월매출.js"), Some((7, Some(14))));
        assert_eq!(location_in_stack("    at a.js:3\n", "a.js"), Some((3, None)));
        assert_eq!(location_in_stack("    at native\n", "a.js"), None);
    }
}
