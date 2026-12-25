// lumiStudio: 새 파일 (2026-11-20) — 앱이 코드로 여는 열 블록(MDStudio MCP `select` block=true)
//! Programmatic column block.
//!
//! [`InputBaseState::select_column_block`] builds the same block an
//! Alt+Shift+drag from one point to another builds: both corners resolve to
//! a display row and a display-cell column (wide characters take two cells,
//! a tab runs to the next tab stop), `past_end` cells count past the end of
//! a corner's row (the "virtual" column a pointer past the row end reaches),
//! and every row between gets one selection clipped to its own end. It goes
//! through the same `build_columnar_selection` as the mouse, so typing,
//! Backspace/Delete, copy and the status bar treat it as a column block.
use gpui::Context;

use super::{InputBaseState, InputModeKind, RopeExt as _, state::ColumnarPoint};

impl<M: InputModeKind> InputBaseState<M> {
    /// Select the column block between `anchor` and `head` (UTF-8 byte
    /// offsets, clipped to the text and to character boundaries), as an
    /// Alt+Shift+drag between those points would. `anchor_past_end` /
    /// `head_past_end` are extra display cells beyond the end of that
    /// corner's row (0 = at the offset). A single-line input keeps its
    /// selection. The view scrolls to `head`.
    pub fn select_column_block(
        &mut self,
        anchor: usize,
        anchor_past_end: usize,
        head: usize,
        head_past_end: usize,
        cx: &mut Context<Self>,
    ) {
        if !self.is_multi_line() {
            return;
        }
        let len = self.text.len();
        let anchor = self.text.clip_offset(anchor.min(len), sum_tree::Bias::Left);
        let head = self.text.clip_offset(head.min(len), sum_tree::Bias::Left);
        self.build_columnar_selection(
            ColumnarPoint::new(anchor, anchor_past_end),
            ColumnarPoint::new(head, head_past_end),
            cx,
        );
        self.scroll_to(head, None, cx);
    }
}
