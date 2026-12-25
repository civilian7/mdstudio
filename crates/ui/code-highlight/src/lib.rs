//! 코드 구문 강조 연결(docs/59 11절) — 툴킷 독립 강조 엔진 `lumi-highlight`(델파이 TextEditor 정의 125종)와 포크
//! gpui-component 의 tree-sitter 강조기를 앱에 잇는다. MDStudio 에서 떼어 냈다(2026-11-17) — 앞으로 만들 개발도구가 같은 길을 쓴다.
//!
//! 차례: 앱에 들어 있는 tree-sitter 문법이 먼저(문법을 아는 강조가 더 정확하다), 그 밖 언어는 강조 정의. 색은 둘 다 같은 테마
//! (`HighlightTheme`)의 같은 이름(`keyword`·`string`·`comment` …)에서 온다.
//!
//! - [`install`]: 포크 대체 강조기 고리(`highlighter::set_code_block_fallback`)에 [`spans`]를 건다 — 미리보기(마크다운 `TextView`)
//!   코드 블록 중 문법이 없는 언어를 칠한다.
//! - [`fences`]·[`fence_spans`]: 마크다운 울타리 코드 블록 찾기와 칠할 범위(툴킷 독립).
//! - [`attach`]·[`attach_whole`]: 편집기(`EditorState`) 글자 꾸밈으로 칠한다 — 마크다운 편집기의 문법 없는 울타리 블록, 또는
//!   문법 없는 언어의 코드 편집기 문서 전체. 켜짐 여부는 앱이 [`HighlightHost`]로 정한다.
//! - [`attach_folds`]: 문법 없는 언어의 코드 편집기에 접기 후보(색 없음).
//! - [`route`]·[`definition_for_path`]·[`tree_sitter_language`]: 경로 → 강조 길(tree-sitter / 강조 정의 / 안 칠함).
//!
//! 앱이 할 일(README): ① 앱 `Cargo.toml` 에서 `gpui-kit` tree-sitter 기능 고르기 ② 첫 창 전에 [`install`] ③ 편집기를 만들 때
//! [`attach`](마크다운) 또는 [`attach_whole`] + [`attach_folds`](코드 탭).

mod colors;
mod decorate;
mod fences;
mod folds;
mod route;

pub use colors::{MAX_BLOCK_BYTES, install, spans};
pub use decorate::{HighlightHost, MARGIN, attach, attach_whole, has_host, refresh_all, set_host};
#[doc(hidden)]
pub use decorate::{painted_for_test, rescan_for_test, ui_copies_for_test, window_for_test};
pub use fences::{Fence, SpanCache, fence_spans, fences};
pub use folds::attach_folds;
pub use route::{Route, definition_for_path, route, tree_sitter_language};
