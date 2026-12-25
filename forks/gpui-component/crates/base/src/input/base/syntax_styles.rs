// lumiStudio: 새 파일 (2026-10-28) — 편집기 구문 색을 그리는 그대로 읽기(SQLStudio 스크립트 안 SQL 색 UI 시험)
//! Read the syntax highlight runs the editor paints.
//!
//! [`InputBaseState::syntax_styles`] asks the current highlighter for the
//! styles of a byte range with the editor's highlight theme, the same call the
//! element makes while painting, without decorations, diagnostics or the
//! selection. It lets an app check what color a token gets (an injected SQL
//! keyword in a JavaScript string, for instance) without reading pixels.
use std::ops::Range;

use gpui::HighlightStyle;

use super::{InputBaseState, InputModeKind};

impl<M: InputModeKind> InputBaseState<M> {
    /// Highlight runs for `range` (bytes), resolved with the editor's
    /// highlight theme. Empty without a highlighter (not a code editor, or a
    /// language without a grammar).
    pub fn syntax_styles(&self, range: Range<usize>) -> Vec<(Range<usize>, HighlightStyle)> {
        let Some(cell) = self.mode.highlighter() else {
            return Vec::new();
        };
        let highlighter = cell.borrow();
        let Some(highlighter) = highlighter.as_ref() else {
            return Vec::new();
        };
        let end = range.end.min(self.text.len());
        let start = range.start.min(end);
        highlighter.styles(&(start..end), self.editor_style.highlight_styles.as_ref())
    }
}
