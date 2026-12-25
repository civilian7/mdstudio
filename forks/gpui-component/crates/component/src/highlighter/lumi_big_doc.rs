// lumiStudio: 새 파일 (2026-11-12) — 큰 문서의 창 방식 구문 해석(화면 둘레 구간만 tree-sitter 로 읽는다) 등록·셈 도우미
//! lumiStudio: windowed parsing for big documents.
//!
//! A whole-document tree-sitter parse is linear in the document: a 41 MB
//! Markdown file takes 9 s to parse the first time, and with the Markdown
//! grammar an edit in the middle re-reads everything after it (3.3 s), plus
//! 1.9 s of injection layers and 0.4 s of fold candidates (2026-11-12, release
//! build). All of that runs in the background, but colors and folds lag by
//! that much on every pause, and nothing is colored for 11 s after opening.
//!
//! For a language with [`BigDocSupport`] installed, the editor highlighter
//! (`input_adapter.rs`) parses only a **window** of a big document: the bytes
//! around what is visible, cut at block boundaries the application computes.
//! Scrolling near a window edge re-parses a new window in the background
//! (about 0.1 s for 0.5 MB). Edits inside the window are parsed incrementally
//! against the small window tree. Fold candidates come from the application's
//! whole-document line scan instead of the tree.
//!
//! The application owns the language knowledge:
//!
//! - `window(text, wanted)` returns a byte range that contains `wanted` with
//!   some margin, **starts at a line start where a parse may begin** (for
//!   Markdown: after a blank line, outside a fenced code block), and ends at
//!   such a place or at the end of the text. It runs on a background thread.
//! - `folds(text)` returns the fold candidates of the whole document. It runs
//!   on a background thread after edits settle.
//!
//! Without support for a language, big documents keep the whole-document path.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, RwLock};

use gpui_base::input::FoldRange;
use ropey::Rope;
use tree_sitter::{InputEdit, Point};

/// `(text, wanted byte range) -> window byte range`.
pub type BigDocWindowFn = dyn Fn(&Rope, Range<usize>) -> Range<usize> + Send + Sync;
/// `text -> fold candidates of the whole document`.
pub type BigDocFoldsFn = dyn Fn(&Rope) -> Vec<FoldRange> + Send + Sync;

/// What an application provides so a language's big documents are parsed by window.
#[derive(Clone)]
pub struct BigDocSupport {
    pub window: Arc<BigDocWindowFn>,
    pub folds: Option<Arc<BigDocFoldsFn>>,
}

/// Documents at least this big are parsed by window (when the language has support).
pub const BIG_DOC_MIN_BYTES: usize = 2 << 20;
/// A windowed document goes back to whole-document parsing below this
/// (lower than [`BIG_DOC_MIN_BYTES`], so typing around the threshold does not flip modes).
pub(crate) const BIG_DOC_LEAVE_BYTES: usize = 3 << 19;
/// A new window is parsed once the visible range comes this close to a window edge.
pub(crate) const BIG_DOC_EDGE_BYTES: usize = 64 * 1024;

static SUPPORT: RwLock<Option<HashMap<String, BigDocSupport>>> = RwLock::new(None);

/// Installs (or with `None` removes) windowed parsing for `language`
/// (the highlighter language name, e.g. `"markdown"`).
pub fn set_big_doc_support(language: &str, support: Option<BigDocSupport>) {
    if let Ok(mut slot) = SUPPORT.write() {
        let map = slot.get_or_insert_with(HashMap::new);
        match support {
            Some(s) => {
                map.insert(language.to_string(), s);
            }
            None => {
                map.remove(language);
            }
        }
    }
}

pub(crate) fn big_doc_support(language: &str) -> Option<BigDocSupport> {
    SUPPORT.read().ok()?.as_ref()?.get(language).cloned()
}

/// The parsed window: its bytes in the document and the row of its first line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Win {
    pub(crate) range: Range<usize>,
    pub(crate) start_row: usize,
}

/// Where an edit falls relative to the window.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum EditPlace {
    /// Wholly before the window: the window only moves.
    Before,
    /// Wholly after the window: nothing changes.
    After,
    /// Inside the window: the window tree is edited.
    Inside,
    /// Across a window edge: the window is thrown away.
    Across,
}

/// Classify `edit` (document coordinates) against `win`. `old_len` is the
/// document length before the edit.
///
/// A pure insertion at the window start belongs to the window (its first
/// line), and one at the window end belongs to it only when the window ends
/// the document (appending).
pub(crate) fn place_edit(win: &Win, edit: &InputEdit, old_len: usize) -> EditPlace {
    let (start, old_end) = (edit.start_byte, edit.old_end_byte);
    let w = &win.range;
    if old_end < w.start || (old_end == w.start && start < w.start) {
        return EditPlace::Before;
    }
    if start > w.end || (start == w.end && w.end < old_len) {
        return EditPlace::After;
    }
    if start >= w.start && old_end <= w.end {
        return EditPlace::Inside;
    }
    EditPlace::Across
}

/// Move the window for an edit wholly before it.
pub(crate) fn shift_win(win: &mut Win, edit: &InputEdit) {
    let bytes = edit.new_end_byte as isize - edit.old_end_byte as isize;
    let rows = edit.new_end_position.row as isize - edit.old_end_position.row as isize;
    win.range.start = (win.range.start as isize + bytes).max(0) as usize;
    win.range.end = (win.range.end as isize + bytes).max(0) as usize;
    win.start_row = (win.start_row as isize + rows).max(0) as usize;
}

/// `edit` in window coordinates. The window starts at a line start, so
/// columns stay as they are and rows only lose the window's first row.
pub(crate) fn local_edit(win: &Win, edit: &InputEdit) -> InputEdit {
    let point = |p: Point| Point::new(p.row.saturating_sub(win.start_row), p.column);
    InputEdit {
        start_byte: edit.start_byte - win.range.start,
        old_end_byte: edit.old_end_byte - win.range.start,
        new_end_byte: edit.new_end_byte - win.range.start,
        start_position: point(edit.start_position),
        old_end_position: point(edit.old_end_position),
        new_end_position: point(edit.new_end_position),
    }
}

/// Whether a new window is needed to show `wanted` (the visible bytes) in a
/// document of `len` bytes.
pub(crate) fn needs_window(win: Option<&Win>, wanted: &Range<usize>, len: usize) -> bool {
    let Some(win) = win else {
        return true;
    };
    let w = &win.range;
    let low = w.start == 0 || wanted.start >= w.start + BIG_DOC_EDGE_BYTES;
    let high = w.end >= len || wanted.end + BIG_DOC_EDGE_BYTES <= w.end;
    !(low && high)
}

/// Clamp what the application returned to a usable window: inside the text,
/// not empty unless the text is, and starting at a line start.
pub(crate) fn clamp_window(text: &Rope, wanted: &Range<usize>, range: Range<usize>) -> Range<usize> {
    use gpui_base::input::RopeExt as _;
    let len = text.len();
    let mut start = range.start.min(len).min(wanted.start.min(len));
    let end = range.end.max(wanted.end).min(len).max(start);
    // Back to the start of the line (a window in the middle of a line would
    // shift every column).
    let row = text.offset_to_point(start).row;
    start = text.line_start_offset(row);
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(start: usize, old_end: usize, new_end: usize) -> InputEdit {
        InputEdit {
            start_byte: start,
            old_end_byte: old_end,
            new_end_byte: new_end,
            start_position: Point::new(5, 0),
            old_end_position: Point::new(5, 0),
            new_end_position: Point::new(if new_end > old_end { 7 } else { 5 }, 0),
        }
    }

    #[test]
    fn edits_are_placed_against_the_window() {
        let win = Win { range: 100..200, start_row: 5 };
        assert_eq!(place_edit(&win, &edit(10, 20, 30), 1000), EditPlace::Before);
        assert_eq!(place_edit(&win, &edit(90, 100, 100), 1000), EditPlace::Before, "지우기가 창 처음에서 끝난다");
        assert_eq!(place_edit(&win, &edit(100, 100, 101), 1000), EditPlace::Inside, "창 처음에 넣기 = 창의 첫 줄");
        assert_eq!(place_edit(&win, &edit(150, 160, 150), 1000), EditPlace::Inside);
        assert_eq!(place_edit(&win, &edit(200, 200, 201), 1000), EditPlace::After, "창 끝에 넣기(문서는 더 있다)");
        assert_eq!(place_edit(&win, &edit(200, 200, 201), 200), EditPlace::Inside, "문서 끝에 덧붙이기");
        assert_eq!(place_edit(&win, &edit(300, 310, 300), 1000), EditPlace::After);
        assert_eq!(place_edit(&win, &edit(90, 110, 90), 1000), EditPlace::Across);
        assert_eq!(place_edit(&win, &edit(190, 210, 190), 1000), EditPlace::Across);
    }

    #[test]
    fn window_moves_with_edits_before_it() {
        let mut win = Win { range: 100..200, start_row: 5 };
        shift_win(&mut win, &edit(10, 10, 30));
        assert_eq!(win, Win { range: 120..220, start_row: 7 });
        let e = local_edit(&win, &edit(130, 130, 131));
        assert_eq!((e.start_byte, e.old_end_byte, e.new_end_byte), (10, 10, 11));
        assert_eq!(e.start_position.row, 0, "행은 창 첫 행만큼 준다(음수는 0)");
    }

    #[test]
    fn a_new_window_is_wanted_near_the_edges() {
        let len = 10 << 20;
        let win = Win { range: (1 << 20)..(2 << 20), start_row: 0 };
        let mid = (1 << 20) + (512 << 10);
        assert!(!needs_window(Some(&win), &(mid..mid + 4096), len));
        assert!(needs_window(Some(&win), &((1 << 20) + 100..(1 << 20) + 4096), len), "아래 가장자리 가까이");
        assert!(needs_window(Some(&win), &((2 << 20) - 5000..(2 << 20) - 100), len), "위 가장자리 가까이");
        assert!(needs_window(None, &(0..10), len));
        // 문서 처음·끝에 닿은 창은 그 가장자리에서 더 옮길 데가 없다
        let top = Win { range: 0..(1 << 20), start_row: 0 };
        assert!(!needs_window(Some(&top), &(0..4096), len));
        let bottom = Win { range: (9 << 20)..len, start_row: 0 };
        assert!(!needs_window(Some(&bottom), &(len - 4096..len), len));
    }

    #[test]
    fn window_is_clamped_to_line_starts() {
        let text = Rope::from("가나다\n둘째 줄\n셋째\n");
        let second = "가나다\n".len();
        assert_eq!(clamp_window(&text, &(second + 3..second + 6), second + 3..1000), second..text.len());
        assert_eq!(clamp_window(&text, &(0..3), 5..2), 0..3, "바라는 범위는 늘 든다");
    }
}
