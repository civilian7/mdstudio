// lumiStudio: 새 파일 (2026-10-23) — 열 블록(사각형) 선택
// lumiStudio: 수정함 (2026-11-07) — 열 블록 선택 모드(`set_column_mode`: 수정 키 없는 끌기도 열 블록)
//! Column (block) selection.
//!
//! The upstream editor already keeps several selections at once and builds a
//! block from an Alt+drag. This module turns that into a column block mode:
//!
//! - The block is measured in **display cells**, not bytes: a wide (CJK/Hangul)
//!   grapheme is two cells, a tab advances to the next tab stop, everything
//!   else is its `unicode-width`. A monospace font draws one cell per column,
//!   so the block is a real rectangle on screen.
//! - Rows shorter than the block are clipped to their end. The column the
//!   block reached is kept in [`ColumnBlock`] (a "virtual" column), so growing
//!   the block over a short row does not narrow it for the rows that follow.
//! - Keyboard: `ColumnSelect*` actions grow the block from its anchor
//!   (Alt+Shift+arrows/Home/End/PageUp/PageDown on Windows and Linux,
//!   Cmd+Alt+Shift+… on macOS).
//! - Backspace/Delete remove only each row's selected part, copy joins the
//!   rows with `\n` (short rows contribute an empty line) and marks the
//!   clipboard item as a block, paste of a block at a single caret inserts
//!   row by row at the same column.
//! - An IME composition with several carets composes at the active caret and
//!   mirrors the committed text to the others (see [`ImeMirror`]).
//! - Column selection mode ([`InputBaseState::set_column_mode`]): while on, a
//!   plain left drag (no modifier) builds the block exactly like Alt+Shift+drag.
//!   Clicks, double/triple clicks, Shift+click and Alt+click keep their usual
//!   meaning, and the keyboard is untouched (IME too).
use gpui::{App, ClipboardItem, Context, KeyBinding, Window, actions};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation as _;
use unicode_width::UnicodeWidthStr as _;

use super::{
    InputBaseState, InputModeKind, RopeExt as _, SelectToEndOfLine, SelectToStartOfLine,
    cursor::CursorSelection, state::CONTEXT, undo_manager::EditIntent,
};
#[cfg(target_os = "linux")]
use super::{SelectToNextWordEnd, SelectToPreviousWordStart};
#[cfg(not(target_os = "linux"))]
use crate::actions::{SelectLeft, SelectRight};

actions!(
    input,
    [
        /// Grow the column block one row up.
        ColumnSelectUp,
        /// Grow the column block one row down.
        ColumnSelectDown,
        /// Move the block's moving edge one column left.
        ColumnSelectLeft,
        /// Move the block's moving edge one column right.
        ColumnSelectRight,
        /// Move the block's moving edge to column 0.
        ColumnSelectHome,
        /// Move the block's moving edge to the end of the longest row in the block.
        ColumnSelectEnd,
        /// Grow the column block one page up.
        ColumnSelectPageUp,
        /// Grow the column block one page down.
        ColumnSelectPageDown,
    ]
);

/// Metadata string written with a block copy.
pub(crate) const COLUMN_BLOCK_CLIPBOARD_METADATA: &str = r#"{"lumi_column_block":true}"#;

pub(super) fn bind_keys(cx: &mut App) {
    // Bound after the upstream bindings so these win over Windows'
    // `shift-alt-left/right` (SelectLeft/Right) and Linux's `shift-alt-up/down`
    // (AddCursorAbove/Below) and `alt-shift-left/right` (word selection). With
    // several plain cursors the actions fall back to those behaviors.
    #[cfg(not(target_os = "macos"))]
    cx.bind_keys([
        KeyBinding::new("alt-shift-up", ColumnSelectUp, Some(CONTEXT)),
        KeyBinding::new("alt-shift-down", ColumnSelectDown, Some(CONTEXT)),
        KeyBinding::new("alt-shift-left", ColumnSelectLeft, Some(CONTEXT)),
        KeyBinding::new("alt-shift-right", ColumnSelectRight, Some(CONTEXT)),
        KeyBinding::new("alt-shift-home", ColumnSelectHome, Some(CONTEXT)),
        KeyBinding::new("alt-shift-end", ColumnSelectEnd, Some(CONTEXT)),
        KeyBinding::new("alt-shift-pageup", ColumnSelectPageUp, Some(CONTEXT)),
        KeyBinding::new("alt-shift-pagedown", ColumnSelectPageDown, Some(CONTEXT)),
    ]);
    // macOS keeps Option+Shift+arrows for word selection (VS Code uses
    // Cmd+Control+arrows for the column block there (3 keys max)).
    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new("cmd-ctrl-up", ColumnSelectUp, Some(CONTEXT)),
        KeyBinding::new("cmd-ctrl-down", ColumnSelectDown, Some(CONTEXT)),
        KeyBinding::new("cmd-ctrl-left", ColumnSelectLeft, Some(CONTEXT)),
        KeyBinding::new("cmd-ctrl-right", ColumnSelectRight, Some(CONTEXT)),
        KeyBinding::new("cmd-ctrl-home", ColumnSelectHome, Some(CONTEXT)),
        KeyBinding::new("cmd-ctrl-end", ColumnSelectEnd, Some(CONTEXT)),
        KeyBinding::new("cmd-ctrl-pageup", ColumnSelectPageUp, Some(CONTEXT)),
        KeyBinding::new("cmd-ctrl-pagedown", ColumnSelectPageDown, Some(CONTEXT)),
    ]);
}

// ---------------------------------------------------------------------------
// Display cells (pure functions, tested below)
// ---------------------------------------------------------------------------

/// Cells a grapheme occupies when it starts at `col`.
fn grapheme_cells(grapheme: &str, col: usize, tab: usize) -> usize {
    if grapheme == "\t" {
        let tab = tab.max(1);
        tab - col % tab
    } else {
        grapheme.width()
    }
}

/// Cells the whole of `text` occupies (a line without its `\n`).
pub(crate) fn visual_width(text: &str, tab: usize) -> usize {
    text.graphemes(true)
        .fold(0, |col, g| col + grapheme_cells(g, col, tab))
}

/// The cell column of byte `byte` in `text` (clipped to a grapheme boundary
/// at or before it).
pub(crate) fn visual_column_of(text: &str, byte: usize, tab: usize) -> usize {
    let mut col = 0;
    for (index, g) in text.grapheme_indices(true) {
        if index + g.len() > byte {
            break;
        }
        col += grapheme_cells(g, col, tab);
    }
    col
}

/// The byte in `text` at cell column `col`.
///
/// A column inside a wide grapheme (or a tab) resolves to its start, or with
/// `round_up` to its end, so a block edge never splits a character. A column
/// past the end resolves to `text.len()`.
pub(crate) fn byte_at_column(text: &str, col: usize, tab: usize, round_up: bool) -> usize {
    let mut cur = 0;
    for (index, g) in text.grapheme_indices(true) {
        if cur >= col {
            return index;
        }
        let width = grapheme_cells(g, cur, tab);
        if cur + width > col {
            return if round_up { index + g.len() } else { index };
        }
        cur += width;
    }
    text.len()
}

/// The next grapheme boundary column after `col`, or `col + 1` past the end.
pub(crate) fn next_column_stop(text: &str, col: usize, tab: usize) -> usize {
    let mut cur = 0;
    for g in text.graphemes(true) {
        cur += grapheme_cells(g, cur, tab);
        if cur > col {
            return cur;
        }
    }
    col + 1
}

/// The previous grapheme boundary column before `col` (one cell at a time
/// past the end of the text).
pub(crate) fn previous_column_stop(text: &str, col: usize, tab: usize) -> usize {
    let width = visual_width(text, tab);
    if col > width {
        return col - 1;
    }
    let mut cur = 0;
    let mut last = 0;
    for g in text.graphemes(true) {
        if cur >= col {
            break;
        }
        last = cur;
        cur += grapheme_cells(g, cur, tab);
    }
    last
}

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

/// A row and a cell column in display rows (after folding and wrapping).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BlockCell {
    pub(crate) row: usize,
    pub(crate) col: usize,
}

/// The column block the current selections were built from.
///
/// It stays the source of truth only while the selections and the document
/// are exactly what it produced; any other edit or selection change makes it
/// stale and [`InputBaseState::current_column_block`] stops returning it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ColumnBlock {
    pub(crate) anchor: BlockCell,
    pub(crate) head: BlockCell,
    /// The selections the block produced, sorted.
    ranges: Vec<(usize, usize)>,
    revision: u64,
}

/// The other carets of an IME composition started with several carets.
///
/// The platform composes at one caret only, so the composition runs at the
/// active caret and its committed text is inserted at the others afterwards,
/// in the same undo step.
#[derive(Debug, Clone)]
pub(crate) struct ImeMirror {
    others: Vec<CursorSelection>,
    text_len_before: usize,
    active_start: usize,
}

#[derive(Clone, Copy)]
enum Step {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
}

impl<M: InputModeKind> InputBaseState<M> {
    fn block_tab(&self) -> usize {
        self.mode.tab_size().tab_size.max(1)
    }

    /// Start offset and text (without line break) of a display row.
    fn display_row_text(&self, row: usize) -> (usize, String) {
        let start = self.display_map.display_row_column_to_offset(row, 0);
        let end = self
            .display_map
            .display_row_column_to_offset(row, self.text.len())
            .max(start);
        let mut text = self.text.slice(start..end).to_string();
        while text.ends_with(['\n', '\r']) {
            text.pop();
        }
        (start, text)
    }

    fn display_row_of(&self, offset: usize) -> usize {
        let point = self.display_map.offset_to_wrap_display_point(offset);
        self.display_map
            .wrap_row_to_display_row(point.row)
            .unwrap_or_else(|| self.display_map.nearest_visible_display_row(point.row))
    }

    /// The display cell of a text offset.
    pub(crate) fn block_cell_at(&self, offset: usize) -> BlockCell {
        let row = self.display_row_of(offset);
        let (start, text) = self.display_row_text(row);
        BlockCell {
            row,
            col: visual_column_of(&text, offset.saturating_sub(start), self.block_tab()),
        }
    }

    /// The cell column of `offset` on display row `row`.
    pub(super) fn block_column_on_row(&self, row: usize, offset: usize) -> usize {
        let (start, text) = self.display_row_text(row);
        visual_column_of(&text, offset.saturating_sub(start), self.block_tab())
    }

    /// The block the selections were built from, if it still describes them.
    pub(crate) fn current_column_block(&self) -> Option<&ColumnBlock> {
        let block = self.column_block.as_ref()?;
        if block.revision != self.document_revision {
            return None;
        }
        let mut ranges: Vec<(usize, usize)> =
            self.selections.iter().map(|s| (s.start, s.end)).collect();
        ranges.sort_unstable();
        (ranges == block.ranges).then_some(block)
    }

    /// Column selection mode: while on, a plain left drag (no modifier) selects
    /// a column block, the same as Alt+Shift+drag. The app owns the toggle (a
    /// menu command); the editor only remembers it.
    pub fn set_column_mode(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.column_mode != on {
            self.column_mode = on;
            cx.notify();
        }
    }

    /// Whether column selection mode is on.
    pub fn column_mode(&self) -> bool {
        self.column_mode
    }

    /// A press with these modifiers starts a column block because the mode is on
    /// (plain press only — Shift+click still extends, Alt+click still adds a
    /// caret, Ctrl/Cmd+click stays with the app).
    pub(super) fn column_mode_drag(&self, modifiers: &gpui::Modifiers) -> bool {
        self.column_mode
            && !modifiers.alt
            && !modifiers.shift
            && !modifiers.control
            && !modifiers.platform
            && !modifiers.function
    }

    /// Whether the selections form a column block of two or more rows.
    pub fn has_column_block(&self) -> bool {
        self.current_column_block()
            .is_some_and(|block| block.ranges.len() > 1)
    }

    /// The column block as `(anchor, head)` display cells `(row, column)`, if
    /// any. Columns are display cells (wide characters take two).
    pub fn column_block_cells(&self) -> Option<((usize, usize), (usize, usize))> {
        self.current_column_block()
            .map(|b| ((b.anchor.row, b.anchor.col), (b.head.row, b.head.col)))
    }

    /// Select the block between two display cells, one selection per row.
    pub(crate) fn set_column_block(
        &mut self,
        anchor: BlockCell,
        head: BlockCell,
        reveal: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.is_multi_line() {
            return;
        }
        let row_count = self.display_map.display_row_count().max(1);
        let anchor = BlockCell {
            row: anchor.row.min(row_count - 1),
            ..anchor
        };
        let head = BlockCell {
            row: head.row.min(row_count - 1),
            ..head
        };
        self.undo_manager.break_transaction_coalescing();

        let tab = self.block_tab();
        let (r0, r1) = (anchor.row.min(head.row), anchor.row.max(head.row));
        let (c0, c1) = (anchor.col.min(head.col), anchor.col.max(head.col));
        let reversed = head.col < anchor.col;

        let mut selections = Vec::with_capacity(r1 - r0 + 1);
        let mut head_offset = None;
        for row in r0..=r1 {
            let (start, text) = self.display_row_text(row);
            let sel_start = start + byte_at_column(&text, c0, tab, false);
            let sel_end = if c1 == c0 {
                sel_start
            } else {
                start + byte_at_column(&text, c1, tab, true)
            };
            let mut selection =
                CursorSelection::new(self.selections.generate_id(), sel_start, sel_end);
            selection.reversed = reversed && sel_start != sel_end;
            if row == head.row {
                head_offset = Some(selection.cursor_offset());
            }
            selections.push(selection);
        }

        let mut ranges: Vec<(usize, usize)> = selections.iter().map(|s| (s.start, s.end)).collect();
        ranges.sort_unstable();
        self.selections.replace_all(selections);
        self.column_block = Some(ColumnBlock {
            anchor,
            head,
            ranges,
            revision: self.document_revision,
        });
        if reveal && let Some(offset) = head_offset {
            self.scroll_to(offset, None, cx);
        }
        cx.notify();
    }

    fn column_select(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_multi_line() || self.ime_marked_range.is_some() {
            return;
        }
        self.pause_blink_cursor(cx);

        let (anchor, mut head) = match self.current_column_block() {
            Some(block) => (block.anchor, block.head),
            None if self.selections.is_single() => {
                let selection = *self.active_selection();
                let head = selection.cursor_offset();
                let anchor = if selection.reversed {
                    selection.end
                } else {
                    selection.start
                };
                (self.block_cell_at(anchor), self.block_cell_at(head))
            }
            None => {
                // Several plain cursors: keep what these keys did before.
                match step {
                    // Linux bound Alt+Shift+←/→ to word selection upstream.
                    #[cfg(target_os = "linux")]
                    Step::Left => self.select_to_previous_word(&SelectToPreviousWordStart, window, cx),
                    #[cfg(target_os = "linux")]
                    Step::Right => self.select_to_next_word(&SelectToNextWordEnd, window, cx),
                    #[cfg(not(target_os = "linux"))]
                    Step::Left => self.select_left(&SelectLeft, window, cx),
                    #[cfg(not(target_os = "linux"))]
                    Step::Right => self.select_right(&SelectRight, window, cx),
                    Step::Up => self.add_cursor_vertical(-1, cx),
                    Step::Down => self.add_cursor_vertical(1, cx),
                    Step::Home => self.select_to_start_of_line(&SelectToStartOfLine, window, cx),
                    Step::End => self.select_to_end_of_line(&SelectToEndOfLine, window, cx),
                    Step::PageUp | Step::PageDown => {}
                }
                return;
            }
        };

        let tab = self.block_tab();
        let last_row = self.display_map.display_row_count().saturating_sub(1);
        let page = self
            .last_layout
            .as_ref()
            .map(|layout| (self.input_bounds.size.height / layout.line_height) as usize)
            .unwrap_or(1)
            .max(1);
        match step {
            Step::Up => head.row = head.row.saturating_sub(1),
            Step::Down => head.row = (head.row + 1).min(last_row),
            Step::PageUp => head.row = head.row.saturating_sub(page),
            Step::PageDown => head.row = (head.row + page).min(last_row),
            Step::Left => {
                let (_, text) = self.display_row_text(head.row);
                head.col = previous_column_stop(&text, head.col, tab);
            }
            Step::Right => {
                let (_, text) = self.display_row_text(head.row);
                head.col = next_column_stop(&text, head.col, tab);
            }
            Step::Home => head.col = 0,
            Step::End => {
                let (r0, r1) = (anchor.row.min(head.row), anchor.row.max(head.row));
                head.col = (r0..=r1)
                    .map(|row| visual_width(&self.display_row_text(row).1, tab))
                    .max()
                    .unwrap_or(0);
            }
        }
        self.set_column_block(anchor, head, true, cx);
    }

    pub(super) fn column_select_up(&mut self, _: &ColumnSelectUp, w: &mut Window, cx: &mut Context<Self>) {
        self.column_select(Step::Up, w, cx);
    }
    pub(super) fn column_select_down(&mut self, _: &ColumnSelectDown, w: &mut Window, cx: &mut Context<Self>) {
        self.column_select(Step::Down, w, cx);
    }
    pub(super) fn column_select_left(&mut self, _: &ColumnSelectLeft, w: &mut Window, cx: &mut Context<Self>) {
        self.column_select(Step::Left, w, cx);
    }
    pub(super) fn column_select_right(&mut self, _: &ColumnSelectRight, w: &mut Window, cx: &mut Context<Self>) {
        self.column_select(Step::Right, w, cx);
    }
    pub(super) fn column_select_home(&mut self, _: &ColumnSelectHome, w: &mut Window, cx: &mut Context<Self>) {
        self.column_select(Step::Home, w, cx);
    }
    pub(super) fn column_select_end(&mut self, _: &ColumnSelectEnd, w: &mut Window, cx: &mut Context<Self>) {
        self.column_select(Step::End, w, cx);
    }
    pub(super) fn column_select_page_up(&mut self, _: &ColumnSelectPageUp, w: &mut Window, cx: &mut Context<Self>) {
        self.column_select(Step::PageUp, w, cx);
    }
    pub(super) fn column_select_page_down(&mut self, _: &ColumnSelectPageDown, w: &mut Window, cx: &mut Context<Self>) {
        self.column_select(Step::PageDown, w, cx);
    }

    // -----------------------------------------------------------------------
    // Clipboard
    // -----------------------------------------------------------------------

    /// The clipboard item for Copy/Cut: a block copies every row (an empty
    /// line for a row the block does not reach) and is marked as a block.
    pub(super) fn selection_clipboard_item(&self, plain: Vec<String>) -> ClipboardItem {
        if let Some(block) = self.current_column_block()
            && block.ranges.len() > 1
        {
            let text = block
                .ranges
                .iter()
                .map(|&(start, end)| self.text.slice(start..end).to_string())
                .collect::<Vec<_>>()
                .join("\n");
            return ClipboardItem::new_string_with_metadata(
                text,
                COLUMN_BLOCK_CLIPBOARD_METADATA.to_string(),
            );
        }
        ClipboardItem::new_string(plain.join("\n"))
    }

    /// Paste a block copy at a single caret: line `i` goes into row
    /// `caret row + i` at the caret's column, padding short rows with spaces
    /// and adding rows past the end. Returns false when this is not a block
    /// paste (the normal paste then runs).
    pub(super) fn paste_column_block(
        &mut self,
        clipboard: &ClipboardItem,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let is_block = clipboard
            .metadata()
            .is_some_and(|meta| meta.contains("lumi_column_block"));
        let lines: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches('\r')).collect();
        if !is_block
            || lines.len() < 2
            || !self.selections.is_single()
            || !self.active_selection().is_empty()
        {
            return false;
        }

        let tab = self.block_tab();
        let offset = self.cursor();
        let first_row = self.text.offset_to_point(offset).row;
        let line_start = self.text.line_start_offset(first_row);
        let line_text = self.text.slice_line(first_row).to_string();
        let col = visual_column_of(line_text.trim_end_matches('\r'), offset - line_start, tab);
        let line_count = self.text.lines_len();
        let text_len = self.text.len();

        let mut edits: Vec<(Range<usize>, String)> = Vec::with_capacity(lines.len());
        let mut tail = String::new();
        for (i, piece) in lines.iter().enumerate() {
            let row = first_row + i;
            if row < line_count {
                let start = self.text.line_start_offset(row);
                let row_text = self.text.slice_line(row).to_string();
                let row_text = row_text.trim_end_matches('\r');
                let width = visual_width(row_text, tab);
                let (at, insert) = if col > width {
                    (start + row_text.len(), format!("{}{piece}", " ".repeat(col - width)))
                } else {
                    (start + byte_at_column(row_text, col, tab, false), piece.to_string())
                };
                edits.push((at..at, insert));
            } else {
                tail.push('\n');
                tail.push_str(&" ".repeat(col));
                tail.push_str(piece);
            }
        }
        if !tail.is_empty() {
            match edits.last_mut() {
                Some((range, insert)) if range.start == text_len => insert.push_str(&tail),
                _ => edits.push((text_len..text_len, tail)),
            }
        }

        self.undo_manager.set_pending_intent(EditIntent::Atomic);
        self.replace_text_in_ranges(&edits, window, cx);
        true
    }

    // -----------------------------------------------------------------------
    // Backspace / Delete
    // -----------------------------------------------------------------------

    /// Backspace/Delete in a block of two or more rows: remove each row's
    /// selected part only. A zero-width block (a column of carets) deletes one
    /// grapheme per row, skipping rows that do not reach the block's column.
    /// Returns false when there is no block (the normal deletion then runs).
    pub(super) fn delete_in_column_block(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(block) = self.current_column_block().cloned() else {
            return false;
        };
        if block.ranges.len() < 2 {
            return false;
        }
        if !self.is_editable() {
            return true;
        }
        let tab = self.block_tab();
        let c0 = block.anchor.col.min(block.head.col);
        let zero_width = block.anchor.col == block.head.col;

        // (caret before the edit, removed range) per row, in document order.
        let mut rows: Vec<(usize, Option<Range<usize>>)> = Vec::with_capacity(block.ranges.len());
        for &(start, end) in &block.ranges {
            if start != end {
                rows.push((start, Some(start..end)));
                continue;
            }
            let edit = if zero_width {
                let row = self.display_row_of(start);
                let (row_start, text) = self.display_row_text(row);
                let reaches = visual_column_of(&text, start - row_start, tab) == c0
                    && visual_width(&text, tab) >= c0;
                if !reaches {
                    None
                } else if forward && start < row_start + text.len() {
                    Some(start..self.next_boundary(start))
                } else if !forward && start > row_start {
                    Some(self.previous_boundary(start)..start)
                } else {
                    None
                }
            } else {
                None
            };
            rows.push((start, edit));
        }
        let edits: Vec<(Range<usize>, String)> = rows
            .iter()
            .filter_map(|(_, edit)| edit.clone().map(|range| (range, String::new())))
            .collect();
        if edits.is_empty() {
            return true;
        }

        let intent = if !zero_width {
            EditIntent::Atomic
        } else if forward {
            EditIntent::DeleteForward
        } else {
            EditIntent::Backspace
        };
        self.undo_manager.begin_transaction_with(intent);
        self.undo_manager.set_pending_intent(intent);
        self.replace_text_in_ranges(&edits, window, cx);
        self.undo_manager.commit_transaction();

        // Every row keeps a caret, also the ones nothing was deleted from.
        let mut removed = 0usize;
        let mut carets = Vec::with_capacity(rows.len());
        for (caret, edit) in &rows {
            let at = match edit {
                Some(range) => {
                    let at = range.start - removed;
                    removed += range.len();
                    at
                }
                None => caret - removed,
            };
            carets.push(at);
        }
        let head_index = (block.head.row.saturating_sub(block.anchor.row.min(block.head.row)))
            .min(carets.len() - 1);
        let new_col = if zero_width {
            self.block_cell_at(carets[head_index]).col
        } else {
            c0
        };
        let selections: Vec<CursorSelection> = carets
            .iter()
            .map(|&at| CursorSelection::new(self.selections.generate_id(), at, at))
            .collect();
        let mut ranges: Vec<(usize, usize)> = carets.iter().map(|&at| (at, at)).collect();
        ranges.sort_unstable();
        self.selections.replace_all(selections);
        self.column_block = Some(ColumnBlock {
            anchor: BlockCell {
                row: block.anchor.row,
                col: new_col,
            },
            head: BlockCell {
                row: block.head.row,
                col: new_col,
            },
            ranges,
            revision: self.document_revision,
        });
        cx.notify();
        true
    }

    // -----------------------------------------------------------------------
    // IME with several carets
    // -----------------------------------------------------------------------

    /// Remember the other carets when a composition starts with several.
    pub(super) fn begin_ime_mirror(&mut self) {
        self.ime_mirror = None;
        if !self.is_multi_line() || self.selections.is_single() {
            return;
        }
        let active = *self.active_selection();
        let others = self.selections.iter().skip(1).copied().collect();
        self.ime_mirror = Some(ImeMirror {
            others,
            text_len_before: self.text.len(),
            active_start: active.start,
        });
    }

    /// The other carets moved by what the composition did at the active caret.
    fn shifted_mirror_ranges(&self, mirror: &ImeMirror) -> Vec<Range<usize>> {
        let delta = self.text.len() as isize - mirror.text_len_before as isize;
        let mut ranges: Vec<Range<usize>> = mirror
            .others
            .iter()
            .map(|sel| {
                if sel.start > mirror.active_start {
                    let start = (sel.start as isize + delta).max(0) as usize;
                    let end = (sel.end as isize + delta).max(0) as usize;
                    start.min(self.text.len())..end.min(self.text.len())
                } else {
                    sel.start..sel.end
                }
            })
            .collect();
        ranges.sort_by_key(|range| range.start);
        ranges
    }

    /// A canceled composition gives the other carets back.
    pub(super) fn cancel_ime_mirror(&mut self) {
        let Some(mirror) = self.ime_mirror.take() else {
            return;
        };
        let active = *self.active_selection();
        let mut selections = vec![active];
        for range in self.shifted_mirror_ranges(&mirror) {
            selections.push(CursorSelection::new(
                self.selections.generate_id(),
                range.start,
                range.end,
            ));
        }
        self.selections.replace_all(selections);
        self.selections.merge_overlapping();
    }

    /// Insert the committed composition text at the other carets too. Runs
    /// inside the composition's undo transaction, so one undo removes it from
    /// every row.
    pub(super) fn finish_ime_mirror(
        &mut self,
        committed: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(mirror) = self.ime_mirror.take() else {
            return;
        };
        let ranges = self.shifted_mirror_ranges(&mirror);
        if ranges.is_empty() {
            return;
        }
        let active = self.active_selection().cursor_offset();
        let edits: Vec<(Range<usize>, String)> = ranges
            .iter()
            .map(|range| (range.clone(), committed.to_string()))
            .collect();
        self.undo_manager.set_pending_intent(EditIntent::Atomic);
        self.replace_text_in_ranges(&edits, window, cx);

        // The active caret moves by the edits before it; the others sit after
        // their inserted text.
        let mut delta = 0isize;
        let mut active_after = active as isize;
        let mut carets = Vec::with_capacity(ranges.len());
        for range in &ranges {
            let grow = committed.len() as isize - range.len() as isize;
            if range.start < active {
                active_after += grow;
            }
            carets.push((range.start as isize + delta + committed.len() as isize) as usize);
            delta += grow;
        }
        // `carets` used the running delta of the edits before each one, but
        // the active caret's own composition is already in the text, so no
        // further adjustment is needed for it.
        let mut selections = vec![CursorSelection::new(
            self.selections.generate_id(),
            active_after.max(0) as usize,
            active_after.max(0) as usize,
        )];
        for at in carets {
            selections.push(CursorSelection::new(self.selections.generate_id(), at, at));
        }
        self.selections.replace_all(selections);
        self.selections.merge_overlapping();
        cx.notify();
    }

    /// Composition ended without a commit text (`unmark_text`): the marked
    /// text stays, so mirror it.
    pub(super) fn finish_ime_mirror_with_marked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ime_mirror.is_none() {
            return;
        }
        let Some(marked) = self.ime_marked_range else {
            self.ime_mirror = None;
            return;
        };
        let text = self.text.slice(marked.start..marked.end).to_string();
        self.finish_ime_mirror(&text, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_count_wide_and_tab() {
        assert_eq!(visual_width("abc", 4), 3);
        assert_eq!(visual_width("한글", 4), 4);
        assert_eq!(visual_width("a\tb", 4), 5);
        assert_eq!(visual_width("\t", 4), 4);
        assert_eq!(visual_width("ab\t", 4), 4);
        // 결합 문자는 앞 글자와 한 칸
        assert_eq!(visual_width("e\u{301}x", 4), 2);
    }

    #[test]
    fn columns_and_bytes() {
        let s = "a한b"; // a(0) 한(1..3) b(3)
        assert_eq!(visual_column_of(s, 0, 4), 0);
        assert_eq!(visual_column_of(s, 1, 4), 1);
        assert_eq!(visual_column_of(s, 4, 4), 3);
        assert_eq!(visual_column_of(s, 5, 4), 4);
        // 한 글자 가운데 열(2)은 앞(내림)·뒤(올림)으로
        assert_eq!(byte_at_column(s, 2, 4, false), 1);
        assert_eq!(byte_at_column(s, 2, 4, true), 4);
        assert_eq!(byte_at_column(s, 3, 4, false), 4);
        assert_eq!(byte_at_column(s, 9, 4, false), 5);
        // 탭 안쪽
        assert_eq!(byte_at_column("\tx", 2, 4, false), 0);
        assert_eq!(byte_at_column("\tx", 2, 4, true), 1);
    }

    #[test]
    fn column_stops() {
        let s = "a한b";
        assert_eq!(next_column_stop(s, 0, 4), 1);
        assert_eq!(next_column_stop(s, 1, 4), 3);
        assert_eq!(next_column_stop(s, 4, 4), 5);
        assert_eq!(next_column_stop(s, 7, 4), 8);
        assert_eq!(previous_column_stop(s, 3, 4), 1);
        assert_eq!(previous_column_stop(s, 1, 4), 0);
        assert_eq!(previous_column_stop(s, 0, 4), 0);
        assert_eq!(previous_column_stop(s, 7, 4), 6);
        assert_eq!(previous_column_stop(s, 5, 4), 4);
    }
}
