// lumiStudio: 새 파일 (2026-10-25) — 상태 표시줄용 캐럿 요약(줄:열·선택 글자 수·캐럿 수·열 블록 크기), IME 조합 여부
//! Caret summary for an app status bar.
//!
//! [`InputBaseState::caret_summary`] reports where the active caret is
//! (buffer line and column, 0-based; the column counted in characters and in
//! display cells, the same cells as the column block) and what is selected.
//! It reads the rope around the caret only: the line prefix up to
//! [`CELL_SCAN_LIMIT`] bytes and `byte_to_char` for the selection length, so
//! it is cheap to call on every editor notification.
use ropey::LineType;

use super::{InputBaseState, InputModeKind, column_select::visual_width};

/// Longest line prefix (bytes) measured in display cells; beyond it `cells` is `None`.
pub const CELL_SCAN_LIMIT: usize = 16 * 1024;

/// What the carets look like right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CaretSummary {
    /// Buffer line of the active caret (0-based).
    pub line: usize,
    /// Column of the active caret in characters (0-based).
    pub column: usize,
    /// Column of the active caret in display cells (wide characters 2, tabs to
    /// the next stop), `None` on a very long line.
    pub cells: Option<usize>,
    /// Number of carets (selections).
    pub carets: usize,
    /// Characters in the active selection (0 without a selection).
    pub selected_chars: usize,
    /// Buffer lines the active selection touches (0 without a selection, 1 for
    /// a selection inside one line). A selection ending at the start of a line
    /// does not count that line.
    pub selected_lines: usize,
    /// A column block of two or more rows: `(rows, cells)`.
    pub block: Option<(usize, usize)>,
}

impl<M: InputModeKind> InputBaseState<M> {
    /// The status-bar summary of the carets. See [`CaretSummary`].
    pub fn caret_summary(&self) -> CaretSummary {
        let cursor = self.cursor().min(self.text.len());
        let line = self.text.byte_to_line_idx(cursor, LineType::LF);
        let line_start = self.text.line_to_byte_idx(line, LineType::LF);
        let column = self.text.byte_to_char_idx(cursor) - self.text.byte_to_char_idx(line_start);
        let cells = (cursor - line_start <= CELL_SCAN_LIMIT).then(|| {
            let prefix = self.text.slice(line_start..cursor).to_string();
            visual_width(&prefix, self.mode.tab_size().tab_size.max(1))
        });
        let range = self.selected_range();
        let (start, end) = (range.start.min(self.text.len()), range.end.min(self.text.len()));
        let selected_chars = self.text.byte_to_char_idx(end) - self.text.byte_to_char_idx(start.min(end));
        let selected_lines = if selected_chars == 0 {
            0
        } else {
            let first = self.text.byte_to_line_idx(start.min(end), LineType::LF);
            let mut last = self.text.byte_to_line_idx(end, LineType::LF);
            if last > first && self.text.line_to_byte_idx(last, LineType::LF) == end {
                last -= 1;
            }
            last - first + 1
        };
        let block = self
            .column_block_cells()
            .filter(|_| self.has_column_block())
            .map(|((ar, ac), (hr, hc))| (ar.abs_diff(hr) + 1, ac.abs_diff(hc)));
        CaretSummary {
            line,
            column,
            cells,
            carets: self.selections.iter().count().max(1),
            selected_chars,
            selected_lines,
            block,
        }
    }

    /// An IME composition is in progress (marked text not yet committed).
    pub fn is_composing(&self) -> bool {
        self.ime_marked_range.is_some()
    }
}
