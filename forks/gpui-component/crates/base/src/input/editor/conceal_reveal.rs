// lumiStudio: 새 파일 (2026-11-06, MDStudio 실시간 미리보기 2단계) — 감춘 표기의 드러내기 단위(그룹, conceal.rs)
// lumiStudio: 수정함 (2026-11-06, 실시간 미리보기 액티브 라인) — `ConcealReveal::ActiveLines`(캐럿 줄만 원문, 여러 줄 그룹은 그룹째)
//! Reveal groups for concealed ranges (opt-in).
//!
//! The default rule ([`ConcealReveal::Lines`]) shows every concealed range on a
//! line a selection touches (conceal.rs). Markdown live preview wants the
//! original `LivePreview` rule instead ([`ConcealReveal::Groups`]):
//!
//! - Each concealed range carries a **reveal group** — the whole construct it
//!   belongs to (`**bold**` for both `**`, the whole line for a heading `# `, a
//!   list marker or a quote `>`, the whole block for a code fence). An inline box
//!   ([`InlineBox::reveal`]) carries one too (its own range when unset).
//! - A range is shown only when a caret, a selection or the IME composition
//!   touches its group, both ends included: the caret right after a closing `**`
//!   still reveals it, so the caret never sits inside a hidden range.
//!   A selection that ends at the very start of a line does not reach that
//!   line's groups (it selected nothing there).
//! - Read-only editors reveal nothing (the document can't be edited, so markup
//!   that follows the caret only gets in the way of reading). Cover blocks
//!   (blocks.rs) follow the same rule.
//! - Groups follow edits: a group after the edit shifts, a group the edit falls
//!   into grows or shrinks with it. The ranges themselves follow the conceal.rs
//!   rule (touched ones drop) until the app sets new ones.
//!
//! Nothing changes for editors that never call [`InputBaseState::set_conceal_reveal`].
use std::{ops::Range, rc::Rc};

use gpui::Context;

use super::{InlineBox, InputBaseState, InputModeKind, Rope, RopeExt as _};

/// When concealed ranges are shown again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConcealReveal {
    /// Every range on a line a selection touches (the conceal.rs rule).
    #[default]
    Lines,
    /// Only ranges whose reveal group a selection touches; read-only editors reveal nothing.
    Groups,
    /// lumiStudio: the active-line rule of the original `LivePreview` — every range on a line a selection
    /// touches is shown (like `Lines`), and a range whose group spans several lines (a code fence) is
    /// shown while a selection touches that group (the caret anywhere in the block opens both fences).
    /// Read-only editors reveal nothing (like `Groups`).
    ActiveLines,
}

/// Inside one line, non-empty, on char boundaries (same rule as `normalize_rope`).
pub(crate) fn range_ok(text: &Rope, r: &Range<usize>) -> bool {
    r.start < r.end
        && r.end <= text.len()
        && text.is_char_boundary(r.start)
        && text.is_char_boundary(r.end)
        && text.offset_to_point(r.start).row == text.offset_to_point(r.end).row
}

/// Sorted by start, overlapping ones dropped (the first wins), adjacent ones kept apart (they may belong to
/// different groups), each group widened to hold its range and clamped to the text.
pub(crate) fn normalize_grouped(text: &Rope, mut items: Vec<(Range<usize>, Range<usize>)>) -> Vec<(Range<usize>, Range<usize>)> {
    let len = text.len();
    items.retain(|(r, _)| range_ok(text, r));
    items.sort_by_key(|(r, _)| (r.start, r.end));
    let mut out: Vec<(Range<usize>, Range<usize>)> = Vec::with_capacity(items.len());
    for (r, g) in items {
        if out.last().is_some_and(|(last, _)| r.start < last.end) {
            continue;
        }
        let g = g.start.min(r.start).min(len)..g.end.max(r.end).min(len);
        out.push((r, g));
    }
    out
}

/// A group after one edit (`edit` old bytes replaced by `new_len` bytes): after it shifts, around it grows or shrinks.
pub(crate) fn adjust_group(g: &Range<usize>, edit: &Range<usize>, new_len: usize) -> Range<usize> {
    let shift = |o: usize| o - edit.len() + new_len;
    // 처음: 편집 끝 이후(맨 앞에 넣기 포함)는 밀리고, 편집 안이면 편집 처음
    let start = if g.start >= edit.end { shift(g.start) } else if g.start > edit.start { edit.start } else { g.start };
    // 끝: 편집 끝 뒤면 밀리고(끝 바로 뒤에 넣기는 그룹 밖), 편집 안이면 바뀐 글 끝
    let end = if g.end > edit.end || (g.end == edit.end && !edit.is_empty()) {
        shift(g.end)
    } else if g.end > edit.start {
        edit.start + new_len
    } else {
        g.end
    };
    start..end.max(start)
}

/// Groups paired with `ranges` after one edit — the pairs whose range the edit touches drop (conceal.rs rule).
pub(crate) fn adjust_groups(ranges: &[Range<usize>], groups: &Rc<[Range<usize>]>, edit: &Range<usize>, new_len: usize) -> Rc<[Range<usize>]> {
    if groups.is_empty() {
        return groups.clone();
    }
    ranges
        .iter()
        .zip(groups.iter())
        .filter(|(r, _)| !(r.start < edit.end && edit.start < r.end))
        .map(|(_, g)| adjust_group(g, edit, new_len))
        .collect()
}

/// Does `sel` touch group `g` (both ends included)? A non-empty selection that ends at the start of the group's line
/// selected nothing on that line.
fn touches(text: &Rope, sel: &Range<usize>, g: &Range<usize>) -> bool {
    if sel.start > g.end || sel.end < g.start {
        return false;
    }
    if sel.start < sel.end && sel.end == g.start && text.offset_to_point(sel.end).column == 0 {
        return false;
    }
    true
}

/// Merge touching / adjacent ranges (the wrap layer always got merged ranges).
fn merge_adjacent(ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for r in ranges {
        match out.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

impl<M: InputModeKind> InputBaseState<M> {
    /// lumiStudio: how concealed ranges and inline boxes are shown again ([`ConcealReveal`], default `Lines`).
    pub fn set_conceal_reveal(&mut self, mode: ConcealReveal, cx: &mut Context<Self>) {
        if self.display_map.concealed.reveal == mode {
            return;
        }
        self.display_map.concealed.reveal = mode;
        cx.notify();
    }

    /// lumiStudio: the reveal mode.
    pub fn conceal_reveal(&self) -> ConcealReveal {
        self.display_map.concealed.reveal
    }

    /// lumiStudio: hide these ranges, each with its reveal group (`(range, group)`; used in
    /// [`ConcealReveal::Groups`] mode — the `Lines` mode ignores the groups). Ranges must lie inside one line;
    /// invalid or overlapping ones are dropped, adjacent ones stay apart. Display only, like
    /// [`Self::set_concealed_ranges`].
    pub fn set_concealed_ranges_grouped(&mut self, items: Vec<(Range<usize>, Range<usize>)>, cx: &mut Context<Self>) {
        let items = normalize_grouped(&self.text, items);
        let ranges: Rc<[Range<usize>]> = items.iter().map(|(r, _)| r.clone()).collect();
        let groups: Rc<[Range<usize>]> = items.into_iter().map(|(_, g)| g).collect();
        let c = &self.display_map.concealed;
        if *ranges == *c.ranges && *groups == *c.groups {
            return;
        }
        self.display_map.concealed.ranges = ranges;
        self.display_map.concealed.groups = groups;
        cx.notify();
    }

    /// lumiStudio: the reveal groups paired with [`Self::concealed_ranges`] (empty when set without groups).
    pub fn concealed_groups(&self) -> Rc<[Range<usize>]> {
        self.display_map.concealed.groups.clone()
    }

    /// `Groups` or `ActiveLines`: the grouped path (`grouped_effective`) and the read-only rule.
    fn groups_mode(&self) -> bool {
        self.display_map.concealed.reveal != ConcealReveal::Lines
    }

    /// Byte ranges that reveal (selections + IME composition); none in a read-only editor in `Groups` mode.
    fn reveal_selection_ranges(&self) -> Vec<Range<usize>> {
        if self.readonly {
            return Vec::new();
        }
        let len = self.text.len();
        let mut out: Vec<Range<usize>> = self
            .selections
            .iter()
            .map(|s| {
                let r: Range<usize> = (*s).into();
                r.start.min(len)..r.end.min(len)
            })
            .collect();
        if let Some(m) = self.ime_marked_range.as_ref() {
            let r: Range<usize> = (*m).into();
            out.push(r.start.min(len)..r.end.min(len));
        }
        out
    }

    /// lumiStudio: lines whose cover blocks show their source (blocks.rs) — the selection lines, none in a
    /// read-only editor in `Groups` mode.
    pub(crate) fn block_reveal_lines(&self) -> Vec<(usize, usize)> {
        if self.groups_mode() && self.readonly { Vec::new() } else { self.selection_lines() }
    }

    /// `Groups` mode: (hidden ranges, drawn boxes) now. `None` in `Lines` mode (conceal.rs decides).
    pub(crate) fn grouped_effective(&self, allowed: bool) -> Option<(Rc<[Range<usize>]>, Rc<[InlineBox]>)> {
        if !self.groups_mode() {
            return None;
        }
        let c = &self.display_map.concealed;
        if !allowed || (c.ranges.is_empty() && c.boxes.is_empty()) {
            return Some((Rc::from([]), Rc::from([])));
        }
        let sels = self.reveal_selection_ranges();
        let touched = |g: &Range<usize>| sels.iter().any(|s| touches(&self.text, s, g));
        // 액티브 라인: 선택이 닿은 줄(읽기 전용이면 없음) 또는 여러 줄 그룹(울타리)에 닿음
        let active = c.reveal == ConcealReveal::ActiveLines;
        let lines = if active && !sels.is_empty() { self.selection_lines() } else { Vec::new() };
        let row = |o: usize| self.text.offset_to_point(o).row;
        let shown = |r: &Range<usize>, g: &Range<usize>| {
            if !active {
                return touched(g);
            }
            let l = row(r.start);
            lines.iter().any(|(a, b)| *a <= l && l <= *b) || (row(g.start) != row(g.end) && touched(g))
        };
        let boxes: Rc<[InlineBox]> = c.boxes.iter().filter(|b| !shown(&b.range, b.reveal.as_ref().unwrap_or(&b.range))).cloned().collect();
        let paired = c.groups.len() == c.ranges.len();
        let hidden: Vec<Range<usize>> = c
            .ranges
            .iter()
            .enumerate()
            .filter(|(i, r)| !shown(r, if paired { &c.groups[*i] } else { r }))
            .map(|(_, r)| r.clone())
            // 덧그림 칸과 겹치는 감추기는 뺀다(칸이 그 자리를 갖는다)
            .filter(|r| !boxes.iter().any(|b| b.range.start < r.end && r.start < b.range.end))
            .collect();
        Some((merge_adjacent(hidden).into(), boxes))
    }
}

#[cfg(test)]
#[path = "conceal_reveal_tests.rs"]
mod conceal_reveal_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouped_keeps_adjacent_and_widens_groups() {
        let text = Rope::from("**[a](u)** b\nx");
        // `**`0..2 + `[`2..3 맞닿음 — 따로 둔다. 줄을 넘는 것·겹치는 것은 버린다
        let r = normalize_grouped(&text, vec![(2..3, 2..8), (0..2, 0..10), (1..2, 0..10), (11..14, 11..14), (4..8, 5..6)]);
        assert_eq!(r, vec![(0..2, 0..10), (2..3, 2..8), (4..8, 4..8)]);
    }

    #[test]
    fn group_follows_edits() {
        // 뒤 편집: 그대로, 앞 편집: 밀림, 안쪽 편집: 늘어남
        assert_eq!(adjust_group(&(10..20), &(30..30), 5), 10..20);
        assert_eq!(adjust_group(&(10..20), &(2..4), 0), 8..18);
        assert_eq!(adjust_group(&(10..20), &(12..12), 3), 10..23);
        assert_eq!(adjust_group(&(10..20), &(15..25), 1), 10..16);
        // 그룹 끝 바로 뒤에 넣기는 그룹 밖, 맨 앞에 넣기는 그룹이 밀린다(범위 규칙과 같다)
        assert_eq!(adjust_group(&(10..20), &(20..20), 2), 10..20);
        assert_eq!(adjust_group(&(10..20), &(10..10), 2), 12..22);
    }

    #[test]
    fn touch_rule_includes_ends() {
        let text = Rope::from("ab\n**cd**\n");
        let g = 3..9;
        assert!(touches(&text, &(9..9), &g), "닫는 표기 바로 뒤 캐럿");
        assert!(touches(&text, &(3..3), &g), "여는 표기 바로 앞 캐럿");
        assert!(!touches(&text, &(2..2), &g));
        assert!(!touches(&text, &(0..3), &g), "다음 줄 처음에서 끝난 선택은 그 줄을 고르지 않았다");
        assert!(touches(&text, &(0..4), &g));
    }
}
