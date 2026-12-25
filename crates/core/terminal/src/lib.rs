//! 내장 터미널 엔진(docs/39). `alacritty_terminal`(VT 해석·격자·선택·스크롤백·PTY)을 툴킷 독립으로 감싼다.
//!
//! - [`Session`]: 셸 하나(ConPTY/openpty)와 화면 복사본 [`Frame`].
//! - [`keys`]: 키·마우스·붙여넣기 → PTY 바이트.
//! - [`shells`]: 설치된 셸 찾기(`pwsh` → Windows PowerShell → cmd).
//! - [`env`]: 자식 환경 변수. 데이터 소스 정보는 비밀 없이 이름·드라이버·호스트·포트·DB 이름만.
//!
//! 입력은 사용자가 낸 것만 보낸다: 이 크레이트에는 AI·스크립트가 쓰는 "명령 실행" 경로가 없다.

pub mod env;
mod job;
pub mod keys;
mod session;
pub mod shells;

pub use session::{
    Cell, CellColor, CellFlags, CursorInfo, CursorKind, Frame, Listener, Modes, SEARCH_LIMIT, SearchInfo, SearchMatch, SelectionKind, Session, SessionConfig, SessionEvent, escape_regex,
};

/// 글자가 차지하는 칸 수(0 = 결합 문자, 1, 2 = 전각·한글). 화면 그리기와 IME 미리 보기에 쓴다.
pub fn char_width(c: char) -> usize {
    unicode_width::UnicodeWidthChar::width(c).unwrap_or(0)
}
