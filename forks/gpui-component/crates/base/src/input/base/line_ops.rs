// lumiStudio: 새 파일 (2026-10-25) — 줄 명령(복제·삭제·위아래 이동), 선택 글 바꾸기(대/소문자), 편집 묶음 적용, 줄 바꿈 상태
//! Line commands and whole-selection text transforms for the code editor.
//!
//! The upstream editor has no line commands. This module adds them as public
//! methods (no key bindings: the app binds its own keys and calls these):
//!
//! - [`InputBaseState::duplicate_lines`]: with a selection (every selection
//!   non-empty, not a column block) the selected text is copied right after
//!   itself and the copy is selected; otherwise the lines the carets touch are
//!   copied below and the carets move to the copy.
//! - [`InputBaseState::delete_lines`]: removes every line a caret or
//!   selection touches.
//! - [`InputBaseState::move_lines`]: swaps the touched lines with the line
//!   above or below. Nothing happens if any group is already at the edge.
//! - [`InputBaseState::transform_selections`]: replaces each selection (or the
//!   word at an empty caret) by `f(text)` — upper/lower case.
//! - [`InputBaseState::apply_edits`]: applies `(range, text)` edits as one
//!   undo step and maps the selections through them.
//! - [`InputBaseState::find_from_cursor`]: F3 / Shift+F3 from the caret, with
//!   or without the search panel.
//! - [`InputBaseState::apply_soft_wrap`]: soft wrap toggle without a window.
//!
//! Every command works on all carets (several carets, a column block), is one
//! undo step, and keeps a column block a block when the rows only shift.
//! Rows are buffer lines (`\n`), not soft-wrapped display rows.
use gpui::{Context, Window};
use ropey::Rope;
use std::ops::Range;

use super::{
    InputBaseState, InputModeKind, RopeExt as _, column_select::BlockCell, cursor::CursorSelection,
    undo_manager::EditIntent,
};

/// What a line command does: edits on the pre-edit text and the selections
/// afterwards (byte ranges in the post-edit text; index 0 is the active one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LinePlan {
    pub(crate) edits: Vec<(Range<usize>, String)>,
    pub(crate) selections: Vec<(usize, usize)>,
    /// A column block stays a block (its rows only shifted with the text).
    pub(crate) keep_block: bool,
}

/// The first and last row a selection touches. A selection that ends at the
/// very start of a row (a whole-line selection) does not touch that row.
fn rows_of(text: &Rope, start: usize, end: usize) -> (usize, usize) {
    let first = text.offset_to_point(start).row;
    let mut last = text.offset_to_point(end).row;
    if end > start && last > first && end == text.line_start_offset(last) {
        last -= 1;
    }
    (first, last)
}

/// Rows touched by the selections, as sorted groups of contiguous rows.
/// Returns the groups and, per selection, the index of its group.
fn row_groups(text: &Rope, selections: &[(usize, usize)]) -> (Vec<(usize, usize)>, Vec<usize>) {
    let spans: Vec<(usize, usize)> = selections.iter().map(|&(s, e)| rows_of(text, s, e)).collect();
    let mut sorted = spans.clone();
    sorted.sort_unstable();
    let mut groups: Vec<(usize, usize)> = Vec::new();
    for (a, b) in sorted {
        match groups.last_mut() {
            Some(last) if a <= last.1 + 1 => last.1 = last.1.max(b),
            _ => groups.push((a, b)),
        }
    }
    let owner = spans
        .iter()
        .map(|&(a, _)| groups.iter().position(|&(g0, g1)| a >= g0 && a <= g1).unwrap_or(0))
        .collect();
    (groups, owner)
}

/// End of `row` without its `\n`.
fn row_end(text: &Rope, row: usize) -> usize {
    text.line_start_offset(row) + text.slice_line(row).len()
}

/// Duplicate the selected text (every selection non-empty and not a block) or
/// the touched lines.
pub(crate) fn plan_duplicate(text: &Rope, selections: &[(usize, usize)], block: bool) -> LinePlan {
    if !block && selections.iter().all(|&(s, e)| e > s) {
        // Selection mode: copy each selection right after itself and select the copy.
        let mut order: Vec<usize> = (0..selections.len()).collect();
        order.sort_by_key(|&i| selections[i].0);
        let mut shift = vec![0usize; selections.len()];
        let mut cumulative = 0;
        for &i in &order {
            shift[i] = cumulative;
            cumulative += selections[i].1 - selections[i].0;
        }
        let edits = selections
            .iter()
            .map(|&(s, e)| (e..e, text.slice(s..e).to_string()))
            .collect();
        let selections = selections
            .iter()
            .enumerate()
            .map(|(i, &(s, e))| {
                let start = e + shift[i];
                (start, start + (e - s))
            })
            .collect();
        return LinePlan {
            edits,
            selections,
            keep_block: false,
        };
    }

    let (groups, owner) = row_groups(text, selections);
    let mut inserted = Vec::with_capacity(groups.len());
    let mut edits = Vec::with_capacity(groups.len());
    for &(r0, r1) in &groups {
        let start = text.line_start_offset(r0);
        let end = row_end(text, r1);
        let copy = format!("\n{}", text.slice(start..end));
        inserted.push(copy.len());
        edits.push((end..end, copy));
    }
    // Every caret moves by what was inserted at or before its group (its own
    // copy included), which puts it on the same column of the copy.
    let mut through = Vec::with_capacity(groups.len());
    let mut sum = 0;
    for len in &inserted {
        sum += len;
        through.push(sum);
    }
    let selections = selections
        .iter()
        .zip(&owner)
        .map(|(&(s, e), &g)| (s + through[g], e + through[g]))
        .collect();
    LinePlan {
        edits,
        selections,
        keep_block: groups.len() == 1,
    }
}

/// Delete every touched line. One caret per group, at the start of the line
/// that took the deleted lines' place.
pub(crate) fn plan_delete(text: &Rope, selections: &[(usize, usize)]) -> LinePlan {
    let (groups, owner) = row_groups(text, selections);
    let rows = text.lines_len();
    let mut edits = Vec::with_capacity(groups.len());
    let mut carets = Vec::with_capacity(groups.len());
    let mut removed = 0usize;
    for &(r0, r1) in &groups {
        let range = if r1 + 1 < rows {
            text.line_start_offset(r0)..text.line_start_offset(r1 + 1)
        } else if r0 > 0 {
            // The last lines: take the `\n` before them instead.
            row_end(text, r0 - 1)..text.len()
        } else {
            0..text.len()
        };
        let caret = if r1 + 1 >= rows && r0 > 0 {
            text.line_start_offset(r0 - 1) - removed
        } else {
            range.start - removed
        };
        removed += range.len();
        carets.push(caret);
        edits.push((range, String::new()));
    }
    // The active caret's group first.
    let active = owner.first().copied().unwrap_or(0);
    let mut order: Vec<usize> = vec![active];
    order.extend((0..groups.len()).filter(|&g| g != active));
    LinePlan {
        edits,
        selections: order.into_iter().map(|g| (carets[g], carets[g])).collect(),
        keep_block: false,
    }
}

/// Swap the touched lines with the line above (`up`) or below. `None` when a
/// group is already at the first or the last line.
pub(crate) fn plan_move(text: &Rope, selections: &[(usize, usize)], up: bool) -> Option<LinePlan> {
    let (groups, owner) = row_groups(text, selections);
    let rows = text.lines_len();
    if up && groups.first()?.0 == 0 {
        return None;
    }
    if !up && groups.last()?.1 + 1 >= rows {
        return None;
    }
    let mut edits = Vec::with_capacity(groups.len());
    let mut shifts = Vec::with_capacity(groups.len());
    for &(r0, r1) in &groups {
        let (a, b) = if up { (r0 - 1, r1) } else { (r0, r1 + 1) };
        let lines: Vec<String> = (a..=b).map(|r| text.slice_line(r).to_string()).collect();
        let swapped = if up {
            let mut v = lines[1..].to_vec();
            v.push(lines[0].clone());
            v
        } else {
            let last = lines.len() - 1;
            let mut v = vec![lines[last].clone()];
            v.extend_from_slice(&lines[..last]);
            v
        };
        let neighbour = if up { &lines[0] } else { &lines[lines.len() - 1] };
        let delta = neighbour.len() as isize + 1;
        shifts.push(if up { -delta } else { delta });
        edits.push((text.line_start_offset(a)..row_end(text, b), swapped.join("\n")));
    }
    // Each region keeps its length, so only the moved lines' carets change.
    let selections = selections
        .iter()
        .zip(&owner)
        .map(|(&(s, e), &g)| {
            let d = shifts[g];
            ((s as isize + d) as usize, (e as isize + d) as usize)
        })
        .collect();
    Some(LinePlan {
        edits,
        selections,
        keep_block: true,
    })
}

/// Map an offset of the pre-edit text through `edits` (disjoint, any order).
/// An offset inside a replaced range keeps its distance from the range start,
/// clipped to the replacement.
pub(crate) fn map_offset(offset: usize, edits: &[(Range<usize>, String)]) -> usize {
    let mut sorted: Vec<&(Range<usize>, String)> = edits.iter().collect();
    sorted.sort_by_key(|(r, _)| r.start);
    let mut delta: isize = 0;
    for (range, new) in sorted {
        if offset <= range.start {
            // Before this edit (a caret at an insertion point stays before it).
            break;
        }
        if offset >= range.end {
            delta += new.len() as isize - range.len() as isize;
            continue;
        }
        return (range.start as isize + delta) as usize + (offset - range.start).min(new.len());
    }
    (offset as isize + delta) as usize
}

impl<M: InputModeKind> InputBaseState<M> {
    /// Selections as byte ranges, the active one first.
    fn selection_ranges(&self) -> Vec<(usize, usize)> {
        self.selections.iter().map(|s| (s.start, s.end)).collect()
    }

    /// Run a planned edit as one undo step, then put the selections (and a
    /// column block that only shifted) where the plan says.
    fn run_plan(&mut self, plan: LinePlan, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_editable() || plan.edits.is_empty() {
            return;
        }
        // A block's anchor and head cells are display rows: after the edit they are found
        // again from where the first and the last row's selections went.
        let block = self.current_column_block().map(|b| (b.anchor, b.head));
        let old = self.selection_ranges();
        let first = (0..old.len()).min_by_key(|&i| old[i].0).unwrap_or(0);
        let last = (0..old.len()).max_by_key(|&i| old[i].0).unwrap_or(0);
        let ids: Vec<_> = self.selections.iter().map(|s| (s.id, s.reversed)).collect();
        self.undo_manager.break_transaction_coalescing();
        self.undo_manager.set_pending_intent(EditIntent::Atomic);
        self.replace_text_in_ranges(&plan.edits, window, cx);
        let len = self.text.len();
        let mut selections = Vec::with_capacity(plan.selections.len());
        for (i, &(start, end)) in plan.selections.iter().enumerate() {
            let (start, end) = (start.min(len), end.min(len));
            let mut s = match ids.get(i) {
                Some(&(id, reversed)) => {
                    let mut s = CursorSelection::new(id, start, end);
                    s.reversed = reversed && start != end;
                    s
                }
                None => CursorSelection::new(self.selections.generate_id(), start, end),
            };
            s.column_anchor = None;
            selections.push(s);
        }
        self.selections.replace_all(selections);
        self.selections.merge_overlapping();
        if let (Some((anchor, head)), true) = (block, plan.keep_block)
            && let (Some(&(top, _)), Some(&(bottom, _))) =
                (plan.selections.get(first), plan.selections.get(last))
        {
            let top = self.block_cell_at(top.min(len)).row;
            let bottom = self.block_cell_at(bottom.min(len)).row;
            let (anchor_row, head_row) = if anchor.row <= head.row {
                (top, bottom)
            } else {
                (bottom, top)
            };
            self.set_column_block(
                BlockCell { row: anchor_row, col: anchor.col },
                BlockCell { row: head_row, col: head.col },
                false,
                cx,
            );
        }
        self.update_preferred_column();
        self.scroll_to(self.cursor(), None, cx);
        cx.notify();
    }

    /// Duplicate the selected text, or the lines under the carets (module docs).
    pub fn duplicate_lines(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_single_line() {
            return;
        }
        let block = self.current_column_block().is_some();
        let plan = plan_duplicate(&self.text, &self.selection_ranges(), block);
        self.run_plan(plan, window, cx);
    }

    /// Delete the lines under the carets and selections.
    pub fn delete_lines(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_single_line() {
            return;
        }
        let plan = plan_delete(&self.text, &self.selection_ranges());
        self.run_plan(plan, window, cx);
    }

    /// Move the lines under the carets one line up or down. Returns false
    /// when they are already at the edge (nothing changes).
    pub fn move_lines(&mut self, up: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.is_single_line() {
            return false;
        }
        let Some(plan) = plan_move(&self.text, &self.selection_ranges(), up) else {
            return false;
        };
        self.run_plan(plan, window, cx);
        true
    }

    /// Replace every selection with `f(selected text)`. An empty caret applies
    /// `f` to the word under it (the caret stays). Selections stay selected.
    /// Returns how many places changed.
    pub fn transform_selections(
        &mut self,
        f: impl Fn(&str) -> String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> usize {
        let ranges = self.selection_ranges();
        // Empty carets take the word under them only when nothing is selected (a column block's
        // short rows are empty carets and must stay untouched).
        let words = ranges.iter().all(|&(s, e)| s == e);
        let mut edits: Vec<(Range<usize>, String)> = Vec::new();
        for &(s, e) in &ranges {
            let range = if e > s {
                Some(s..e)
            } else if words {
                self.text.word_range(s)
            } else {
                None
            };
            let Some(range) = range else { continue };
            if edits.iter().any(|(r, _)| r.start < range.end && range.start < r.end) {
                continue;
            }
            let old = self.text.slice(range.clone()).to_string();
            let new = f(&old);
            if new != old {
                edits.push((range, new));
            }
        }
        if edits.is_empty() {
            return 0;
        }
        let count = edits.len();
        let same_length = edits.iter().all(|(r, n)| r.len() == n.len());
        let selections = ranges
            .iter()
            .map(|&(s, e)| {
                if e > s {
                    // A changed selection keeps covering its (maybe longer) text.
                    match edits.iter().find(|(r, _)| r.start == s && r.end == e) {
                        Some((_, new)) => {
                            let start = map_offset(s, &edits);
                            (start, start + new.len())
                        }
                        None => (map_offset(s, &edits), map_offset(e, &edits)),
                    }
                } else {
                    let at = map_offset(s, &edits);
                    (at, at)
                }
            })
            .collect();
        self.run_plan(
            LinePlan {
                edits,
                selections,
                keep_block: same_length,
            },
            window,
            cx,
        );
        count
    }

    /// Apply `edits` (byte ranges in the current text, disjoint) as one undo
    /// step. The selections move with the text around them.
    pub fn apply_edits(
        &mut self,
        edits: Vec<(Range<usize>, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let edits: Vec<_> = edits
            .into_iter()
            .filter(|(r, n)| self.text.slice(r.clone()) != n.as_str())
            .collect();
        if edits.is_empty() {
            return;
        }
        let same_length = edits.iter().all(|(r, n)| r.len() == n.len());
        let selections = self
            .selection_ranges()
            .into_iter()
            .map(|(s, e)| (map_offset(s, &edits), map_offset(e, &edits)))
            .collect();
        self.run_plan(
            LinePlan {
                edits,
                selections,
                keep_block: same_length,
            },
            window,
            cx,
        );
    }

    /// Find the next (`forward`) or previous match **from the caret** and select it
    /// (F3 / Shift+F3). Without a search query the single-line selection becomes the
    /// query. The search stays active (matches highlighted) with or without the panel.
    /// Returns the selected match, `None` without a query or a match.
    pub fn find_from_cursor(&mut self, forward: bool, cx: &mut Context<Self>) -> Option<Range<usize>> {
        let case_insensitive = self.search_session.case_insensitive;
        if self.search_session.query.is_empty() {
            let selected = self.selected_text().to_string();
            if selected.is_empty() || selected.contains('\n') {
                return None;
            }
            self.search_session.update_query(selected, case_insensitive);
        }
        self.search_session.activate();
        self.search_session.matcher.update(&self.text);
        let ranges = self.search_session.matcher.matched_ranges();
        let selected = self.selected_range();
        let index = if forward {
            ranges.iter().position(|r| r.start >= selected.end).unwrap_or(0)
        } else {
            ranges
                .iter()
                .rposition(|r| r.end <= selected.start)
                .unwrap_or(ranges.len().saturating_sub(1))
        };
        let Some(range) = ranges.get(index).cloned() else {
            cx.notify();
            return None;
        };
        // Make it the matcher's current match (the panel shows `n/m` from it). Matches do
        // not overlap, so the first match ending at or after `start + 1` is this one.
        self.search_session
            .matcher
            .update_cursor_by_offset(range.start + 1);
        self.set_selected_range(range.clone(), cx);
        self.scroll_to(range.end, None, cx);
        cx.notify();
        Some(range)
    }

    /// Whether long lines wrap (soft wrap).
    pub fn soft_wrap_enabled(&self) -> bool {
        self.soft_wrap
    }

    /// Turn soft wrap on or off without a window (settings applied from a
    /// view's render). Same as [`InputBaseState::set_soft_wrap`]; nothing
    /// happens when the mode does not change.
    pub fn apply_soft_wrap(&mut self, wrap: bool, cx: &mut Context<Self>) {
        if self.soft_wrap == wrap {
            return;
        }
        self.soft_wrap = wrap;
        if wrap {
            let wrap_width = self
                .last_layout
                .as_ref()
                .and_then(|b| b.wrap_width)
                .unwrap_or(self.input_bounds.size.width);
            self.display_map.on_layout_changed(Some(wrap_width), cx);
            let mut offset = self.scroll_handle.offset();
            offset.x = gpui::px(0.);
            self.scroll_handle.set_offset(offset);
        } else {
            self.display_map.on_layout_changed(None, cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(text: &str, plan: &LinePlan) -> String {
        let mut rope = Rope::from(text);
        let mut edits = plan.edits.clone();
        edits.sort_by_key(|(r, _)| std::cmp::Reverse(r.start));
        for (r, n) in edits {
            rope.replace(r, &n);
        }
        rope.to_string()
    }

    #[test]
    fn duplicate_line_and_selection() {
        let t = Rope::from("a\nbc\nd");
        // caret on "bc" col 1 → copy below, caret on the copy
        let p = plan_duplicate(&t, &[(3, 3)], false);
        assert_eq!(apply("a\nbc\nd", &p), "a\nbc\nbc\nd");
        assert_eq!(p.selections, vec![(6, 6)]);
        // last line without a newline
        let p = plan_duplicate(&t, &[(6, 6)], false);
        assert_eq!(apply("a\nbc\nd", &p), "a\nbc\nd\nd");
        assert_eq!(p.selections, vec![(8, 8)]);
        // selection → the selection is copied after itself and the copy selected
        let p = plan_duplicate(&t, &[(2, 4)], false);
        assert_eq!(apply("a\nbc\nd", &p), "a\nbcbc\nd");
        assert_eq!(p.selections, vec![(4, 6)]);
        // a whole-line selection (ending at the next row's start) duplicates as a selection
        let p = plan_duplicate(&t, &[(2, 5)], false);
        assert_eq!(apply("a\nbc\nd", &p), "a\nbc\nbc\nd");
        // a column block duplicates its rows and shifts by the row count
        let p = plan_duplicate(&t, &[(0, 1), (2, 3)], true);
        assert_eq!(apply("a\nbc\nd", &p), "a\nbc\na\nbc\nd");
        assert!(p.keep_block);
        assert_eq!(p.selections, vec![(5, 6), (7, 8)]);
    }

    #[test]
    fn delete_lines_keeps_one_caret_per_group() {
        let t = Rope::from("a\nbc\nd");
        let p = plan_delete(&t, &[(3, 3)]);
        assert_eq!(apply("a\nbc\nd", &p), "a\nd");
        assert_eq!(p.selections, vec![(2, 2)]);
        // the last line takes the newline before it; caret to the previous line start
        let p = plan_delete(&t, &[(6, 6)]);
        assert_eq!(apply("a\nbc\nd", &p), "a\nbc");
        assert_eq!(p.selections, vec![(2, 2)]);
        // two separate lines
        let p = plan_delete(&Rope::from("a\nb\nc\nd"), &[(0, 0), (4, 4)]);
        assert_eq!(apply("a\nb\nc\nd", &p), "b\nd");
        assert_eq!(p.selections, vec![(0, 0), (2, 2)]);
        // only line
        let p = plan_delete(&Rope::from("abc"), &[(1, 1)]);
        assert_eq!(apply("abc", &p), "");
    }

    #[test]
    fn move_lines_up_and_down() {
        let src = "a\nbc\nd";
        let t = Rope::from(src);
        let p = plan_move(&t, &[(3, 3)], true).unwrap();
        assert_eq!(apply(src, &p), "bc\na\nd");
        assert_eq!(p.selections, vec![(1, 1)]);
        let p = plan_move(&t, &[(3, 3)], false).unwrap();
        assert_eq!(apply(src, &p), "a\nd\nbc");
        assert_eq!(p.selections, vec![(5, 5)]);
        assert!(plan_move(&t, &[(0, 0)], true).is_none());
        assert!(plan_move(&t, &[(6, 6)], false).is_none());
        // two rows together (a block), Hangul keeps byte offsets right
        let src = "가\n나다\n라";
        let t = Rope::from(src);
        let p = plan_move(&t, &[(4, 7), (11, 11)], true).unwrap();
        assert_eq!(apply(src, &p), "나다\n라\n가");
        assert_eq!(p.selections, vec![(0, 3), (7, 7)]);
        assert!(p.keep_block);
    }

    #[test]
    fn offsets_map_through_edits() {
        let edits = vec![(2..4, "XYZ".to_string()), (6..6, "--".to_string())];
        assert_eq!(map_offset(1, &edits), 1);
        assert_eq!(map_offset(5, &edits), 6);
        assert_eq!(map_offset(6, &edits), 7);
        assert_eq!(map_offset(7, &edits), 10);
        assert_eq!(map_offset(3, &edits), 3);
    }
}
