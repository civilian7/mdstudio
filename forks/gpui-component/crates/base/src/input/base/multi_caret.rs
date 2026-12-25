// lumiStudio: 새 파일 (2026-10-25) — 같은 낱말 여러 캐럿(다음·모두·빼기), 줄 끝마다 캐럿, Esc 는 마지막 캐럿만
//! Multi-caret commands for the code editor (DataGrip / IntelliJ keys, bound by the app).
//!
//! The upstream editor keeps several selections (`Selections`, index 0 is the
//! active one) and adds carets with Alt+click and Ctrl+Alt+↑/↓. This module adds
//! public methods on top (no key bindings here, the app binds its own keys):
//!
//! - [`InputBaseState::select_next_occurrence`] (Alt+J): with an empty caret, the
//!   word under every empty caret is selected; otherwise the next match of the
//!   newest selection's text after it is added (wraps around, skips matches
//!   already selected).
//! - [`InputBaseState::unselect_occurrence`] (Alt+Shift+J): removes the newest
//!   selection again.
//! - [`InputBaseState::select_all_occurrences`] (Ctrl+Alt+Shift+J): every match,
//!   up to a limit.
//! - [`InputBaseState::add_carets_to_line_ends`] (Alt+Shift+G): one caret at the
//!   end of every line a selection touches.
//! - Esc with several plain carets keeps the **newest** caret (IntelliJ's primary
//!   caret), a column block keeps its first row as before.
//!
//! Matching follows IntelliJ: **case-sensitive**; whole words when the text is a
//! word standing alone (what the first Alt+J selects), substring otherwise. A
//! word is a run of identifier characters, the same rule as the SQL and JS
//! completion (`char::is_alphanumeric`, `_`, `$`): Hangul, digits and `$` are
//! part of a word, quotes and punctuation are not. "Newest" is the selection
//! with the largest id (ids only grow).
use gpui::Context;
use std::ops::Range;

use super::{InputBaseState, InputModeKind, RopeExt as _, cursor::CursorSelection};

/// Default cap for [`InputBaseState::select_all_occurrences`].
pub const SELECT_ALL_OCCURRENCES_LIMIT: usize = 5_000;

/// A word character (identifier rule of the SQL and JS completion).
pub fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// The word touching byte `offset` (the word around it, or ending/starting at
/// it), `None` when there is no word character next to it.
pub fn word_range_at(text: &str, offset: usize) -> Option<Range<usize>> {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let before: usize = text[..offset].chars().rev().take_while(|c| is_word_char(*c)).map(char::len_utf8).sum();
    let after: usize = text[offset..].chars().take_while(|c| is_word_char(*c)).map(char::len_utf8).sum();
    (before + after > 0).then(|| offset - before..offset + after)
}

/// `range` is a whole word: word characters only, none right before or after.
fn is_whole_word(text: &str, range: &Range<usize>) -> bool {
    !range.is_empty()
        && text[range.clone()].chars().all(is_word_char)
        && !text[..range.start].chars().next_back().is_some_and(is_word_char)
        && !text[range.end..].chars().next().is_some_and(is_word_char)
}

fn overlaps(a: &Range<usize>, b: &(usize, usize)) -> bool {
    a.start < b.1 && b.0 < a.end
}

/// Matches of `needle` in `text[from..to]` (case-sensitive, whole words when
/// `whole_word`), as absolute ranges.
fn matches_in<'a>(
    text: &'a str,
    needle: &'a str,
    whole_word: bool,
    from: usize,
    to: usize,
) -> impl Iterator<Item = Range<usize>> + 'a {
    text[from..to]
        .match_indices(needle)
        .map(move |(i, _)| from + i..from + i + needle.len())
        .filter(move |r| !whole_word || is_whole_word(text, r))
}

/// The next match after `from`, wrapping to the start, skipping matches that
/// overlap `taken`.
pub(crate) fn find_next_occurrence(
    text: &str,
    needle: &str,
    whole_word: bool,
    from: usize,
    taken: &[(usize, usize)],
) -> Option<Range<usize>> {
    if needle.is_empty() {
        return None;
    }
    let from = from.min(text.len());
    let free = |r: &Range<usize>| !taken.iter().any(|t| overlaps(r, t));
    matches_in(text, needle, whole_word, from, text.len())
        .find(free)
        .or_else(|| {
            let to = (from + needle.len()).min(text.len());
            let to = (to..=text.len()).find(|&i| text.is_char_boundary(i)).unwrap_or(text.len());
            matches_in(text, needle, whole_word, 0, to).find(free)
        })
}

/// Every match (first `limit`) and the total count.
pub(crate) fn find_all_occurrences(text: &str, needle: &str, whole_word: bool, limit: usize) -> (Vec<Range<usize>>, usize) {
    if needle.is_empty() {
        return (Vec::new(), 0);
    }
    let mut out = Vec::new();
    let mut total = 0;
    for r in matches_in(text, needle, whole_word, 0, text.len()) {
        total += 1;
        if out.len() < limit {
            out.push(r);
        }
    }
    (out, total)
}

/// What [`InputBaseState::select_next_occurrence`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NextOccurrence {
    /// The first press: the word under the caret(s) is selected.
    Word,
    /// A match was added (its range).
    Added(Range<usize>),
    /// Every match is already selected.
    AllSelected,
    /// No word under the caret, or nothing selected to look for.
    Nothing,
}

/// What [`InputBaseState::select_all_occurrences`] selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllOccurrences {
    pub selected: usize,
    pub total: usize,
}

impl AllOccurrences {
    /// More matches than the limit: only the first ones are selected.
    pub fn truncated(&self) -> bool {
        self.total > self.selected
    }
}

impl<M: InputModeKind> InputBaseState<M> {
    /// Every selection as a byte range, the active one first.
    pub fn caret_ranges(&self) -> Vec<Range<usize>> {
        self.selections.iter().map(|s| s.start..s.end).collect()
    }

    /// How many carets (selections) there are, at least 1.
    pub fn caret_count(&self) -> usize {
        self.selections.len()
    }

    fn newest_selection(&self) -> CursorSelection {
        *self.selections.iter().max_by_key(|s| s.id).unwrap_or(self.selections.active())
    }

    /// The newest caret's selection (the last one added).
    pub fn newest_caret_range(&self) -> Range<usize> {
        let s = self.newest_selection();
        s.start..s.end
    }

    /// Esc with several carets: a column block keeps its first row (as before),
    /// plain carets keep the newest one.
    pub(super) fn collapse_to_primary_caret(&mut self) {
        if self.current_column_block().is_some() {
            self.selections.remove_all_but_active();
            return;
        }
        let newest = self.newest_selection();
        self.selections.replace_all(vec![newest]);
    }

    /// Add a caret above (`up`) or below every caret (Ctrl+Alt+↑/↓).
    pub fn add_caret_vertical(&mut self, up: bool, cx: &mut Context<Self>) {
        self.add_cursor_vertical(if up { -1 } else { 1 }, cx);
    }

    /// Alt+J. See the module docs.
    pub fn select_next_occurrence(&mut self, cx: &mut Context<Self>) -> NextOccurrence {
        if !self.is_multi_line() {
            return NextOccurrence::Nothing;
        }
        let text = self.text.to_string();
        let newest = self.newest_selection();
        if newest.is_empty() {
            // First press: the word under every empty caret.
            let mut any = false;
            let selections: Vec<CursorSelection> = self
                .selections
                .iter()
                .map(|s| {
                    let mut s = *s;
                    if s.is_empty()
                        && let Some(r) = word_range_at(&text, s.start)
                    {
                        s.start = r.start;
                        s.end = r.end;
                        s.reversed = false;
                        s.column_anchor = None;
                        any = true;
                    }
                    s
                })
                .collect();
            if !any {
                return NextOccurrence::Nothing;
            }
            self.undo_manager.break_transaction_coalescing();
            self.selections.replace_all(selections);
            self.selections.merge_overlapping();
            self.selected_word_range = None;
            self.pause_blink_cursor(cx);
            cx.notify();
            return NextOccurrence::Word;
        }
        let range = newest.start..newest.end;
        let needle = &text[range.clone()];
        let whole_word = is_whole_word(&text, &range);
        let taken: Vec<(usize, usize)> = self.selections.iter().map(|s| (s.start, s.end)).collect();
        match find_next_occurrence(&text, needle, whole_word, range.end, &taken) {
            Some(found) => {
                self.add_selection(found.clone(), cx);
                NextOccurrence::Added(found)
            }
            None => NextOccurrence::AllSelected,
        }
    }

    /// Alt+Shift+J: remove the newest selection (one selection left: unselect
    /// it, keeping the caret). Returns false when nothing changed.
    pub fn unselect_occurrence(&mut self, cx: &mut Context<Self>) -> bool {
        let newest = self.newest_selection();
        if self.selections.is_single() {
            if newest.is_empty() {
                return false;
            }
            let at = newest.cursor_offset();
            self.undo_manager.break_transaction_coalescing();
            self.selections.active_mut().place_at(at, None);
            cx.notify();
            return true;
        }
        let rest: Vec<CursorSelection> = self.selections.iter().filter(|s| s.id != newest.id).copied().collect();
        self.undo_manager.break_transaction_coalescing();
        self.selections.replace_all(rest);
        let reveal = self.newest_selection().cursor_offset();
        self.scroll_to(reveal, None, cx);
        cx.notify();
        true
    }

    /// Ctrl+Alt+Shift+J: select every match of the newest selection (with an
    /// empty caret, of the word under it), the first `limit` ones. The match
    /// at the newest selection stays the active one. `None` without a word.
    pub fn select_all_occurrences(&mut self, limit: usize, cx: &mut Context<Self>) -> Option<AllOccurrences> {
        if !self.is_multi_line() {
            return None;
        }
        let text = self.text.to_string();
        let newest = self.newest_selection();
        let range = if newest.is_empty() {
            word_range_at(&text, newest.start)?
        } else {
            newest.start..newest.end
        };
        let whole_word = is_whole_word(&text, &range);
        let (found, total) = find_all_occurrences(&text, &text[range.clone()], whole_word, limit.max(1));
        if found.is_empty() {
            return None;
        }
        let primary = found.iter().position(|r| *r == range).unwrap_or(0);
        let mut order: Vec<usize> = vec![primary];
        order.extend((0..found.len()).filter(|&i| i != primary));
        // Ids in document order after the primary, so the newest is the last match.
        let selections: Vec<CursorSelection> = order
            .iter()
            .map(|&i| CursorSelection::new(self.selections.generate_id(), found[i].start, found[i].end))
            .collect();
        self.undo_manager.break_transaction_coalescing();
        self.selections.replace_all(selections);
        self.selected_word_range = None;
        self.pause_blink_cursor(cx);
        self.scroll_to(found[primary].end, None, cx);
        cx.notify();
        Some(AllOccurrences { selected: found.len(), total })
    }

    /// Alt+Shift+G: a caret at the end of every line each selection touches
    /// (a selection ending at the start of a line does not touch that line).
    /// Returns the number of carets.
    pub fn add_carets_to_line_ends(&mut self, cx: &mut Context<Self>) -> usize {
        if !self.is_multi_line() {
            return self.selections.len();
        }
        let mut ends: Vec<usize> = Vec::new();
        for s in self.selections.iter() {
            let first = self.text.offset_to_point(s.start).row;
            let mut last = self.text.offset_to_point(s.end).row;
            if s.end > s.start && last > first && s.end == self.text.line_start_offset(last) {
                last -= 1;
            }
            for row in first..=last {
                let line = self.text.slice_line(row).to_string();
                let end = self.text.line_start_offset(row) + line.trim_end_matches('\r').len();
                if !ends.contains(&end) {
                    ends.push(end);
                }
            }
        }
        let selections: Vec<CursorSelection> = ends
            .iter()
            .map(|&at| {
                let mut s = CursorSelection::new(self.selections.generate_id(), at, at);
                s.column_anchor = self.preferred_column_for(at);
                s
            })
            .collect();
        let count = selections.len();
        self.undo_manager.break_transaction_coalescing();
        self.selections.replace_all(selections);
        self.selections.merge_overlapping();
        self.selected_word_range = None;
        self.pause_blink_cursor(cx);
        if let Some(&last) = ends.iter().max() {
            self.scroll_to(last, None, cx);
        }
        cx.notify();
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_follow_the_identifier_rule() {
        let t = "select 고객_id, $1, a.b \"이름 x\"";
        assert_eq!(word_range_at(t, 0), Some(0..6));
        assert_eq!(word_range_at(t, 6), Some(0..6)); // 낱말 바로 뒤
        assert_eq!(&t[word_range_at(t, 8).unwrap()], "고객_id");
        assert_eq!(&t[word_range_at(t, t.find('$').unwrap()).unwrap()], "$1");
        assert_eq!(&t[word_range_at(t, t.find("a.b").unwrap() + 2).unwrap()], "b");
        assert_eq!(&t[word_range_at(t, t.find("이름").unwrap() + 3).unwrap()], "이름");
        assert_eq!(word_range_at("a  b", 2), None);
        assert_eq!(word_range_at("", 0), None);
        // 글자 가운데 오프셋도 앞 경계로
        assert_eq!(word_range_at("한글", 1), Some(0..6));
    }

    #[test]
    fn next_wraps_and_skips_taken() {
        let t = "id x id customer_id id";
        // 낱말 단위: customer_id 안의 id 는 건너뜀
        assert_eq!(find_next_occurrence(t, "id", true, 2, &[(0, 2)]), Some(5..7));
        assert_eq!(find_next_occurrence(t, "id", true, 7, &[(0, 2), (5, 7)]), Some(20..22));
        // 끝에서 처음으로 돈다(이미 고른 것은 건너뜀)
        assert_eq!(find_next_occurrence(t, "id", true, 22, &[(5, 7), (20, 22)]), Some(0..2));
        assert_eq!(find_next_occurrence(t, "id", true, 22, &[(0, 2), (5, 7), (20, 22)]), None);
        // 글자 조각: 낱말 안도 찾는다
        assert_eq!(find_next_occurrence(t, "id", false, 7, &[(5, 7)]), Some(17..19));
        // 대소문자 구분
        assert_eq!(find_next_occurrence("Id id", "id", true, 0, &[(3, 5)]), None);
        // 한글
        let k = "고객 고객명 고객";
        assert_eq!(find_next_occurrence(k, "고객", true, 6, &[(0, 6)]), Some(k.len() - 6..k.len()));
    }

    #[test]
    fn all_respects_the_limit() {
        let t = "a a a a a";
        assert_eq!(find_all_occurrences(t, "a", true, 3), (vec![0..1, 2..3, 4..5], 5));
        assert_eq!(find_all_occurrences(t, "a", true, 100).1, 5);
        assert_eq!(find_all_occurrences(t, "", true, 100).1, 0);
        let all = AllOccurrences { selected: 3, total: 5 };
        assert!(all.truncated());
    }
}
