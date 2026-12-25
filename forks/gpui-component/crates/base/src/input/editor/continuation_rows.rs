// lumiStudio: 새 파일 (2026-11-19) — 소프트 줄 바꿈의 이어지는 행: 앱이 정한 줄별 들여쓰기(`set_wrap_hang_indents`)·띠(`RangeDecorationStyle::ContinuationStrip`)
//! Continuation rows of soft-wrapped lines.
//!
//! - [`InputBaseState::set_wrap_hang_indents`]: with [`WrappingIndent::Same`](super::WrappingIndent), continuation rows
//!   keep the width of the line's leading spaces and tabs. An app can give, per buffer line, a longer leading part that
//!   counts as that indentation (a hanging indent): each range runs from the start of a line to the byte where its
//!   continuation rows should start. MDStudio live preview passes list markers, task boxes, ordered numbers, quote
//!   markers and definition `: ` this way, so `- long item …` wraps with its continuation rows under the item text
//!   instead of under the bullet. The indent is the longer of the leading whitespace and the app's range; no range
//!   (the default) = whitespace only, as before. Ranges follow edits (an edit touching one drops it until the app sets
//!   them again). All three wrap paths (measured, width table, lines with inline elements) use the same rule; the flat
//!   (no wrap) mode is not affected.
//! - [`RangeDecorationStyle::ContinuationStrip`](super::RangeDecorationStyle::ContinuationStrip): a vertical strip
//!   painted over the continuation rows (second visual row onward) of the buffer line holding the decoration's start,
//!   at the first row's x of that start plus `dx`. The first row is left to the app (it usually draws its own marker
//!   there). A strip that would not fit inside the continuation indent (`wrap_indent`) is skipped, so it never
//!   covers text.
use std::ops::Range;

use gpui::{Bounds, Context, Pixels, point, px, size};

use super::{InputBaseState, InputModeKind, RangeDecorationStyle, layout::LastLayout};
use crate::input::InputExtras as _;

impl<M: InputModeKind> InputBaseState<M> {
    /// Per-line hanging indents for soft-wrapped continuation rows (with
    /// [`WrappingIndent::Same`](super::WrappingIndent::Same)): each range starts at a line start and ends at the byte
    /// where that line's continuation rows start. Ranges not starting at a line start, or empty, are ignored. Empty
    /// (the default) = leading spaces and tabs only. Only lines whose range changed are rewrapped (and only when soft
    /// wrap is on).
    pub fn set_wrap_hang_indents(&mut self, ranges: Vec<Range<usize>>, cx: &mut Context<Self>) {
        if self.display_map.set_hang_indents(ranges, cx) {
            cx.notify();
        }
    }

    /// Window bounds of the continuation strips painted in the last frame
    /// ([`RangeDecorationStyle::ContinuationStrip`](super::RangeDecorationStyle::ContinuationStrip)), in paint order.
    pub fn continuation_strip_bounds(&self) -> Vec<Bounds<Pixels>> {
        let (Some(layout), Some(bounds)) = (self.last_layout.as_ref(), self.last_bounds) else {
            return Vec::new();
        };
        let origin = bounds.origin + point(layout.line_number_width, px(0.));
        let spans = visible_spans(layout);
        self.extras
            .range_decorations(&spans)
            .into_iter()
            .flat_map(|d| match d.style() {
                RangeDecorationStyle::ContinuationStrip { dx, width } => strip_rects(d.range(), dx, width, layout),
                _ => Vec::new(),
            })
            .map(|r| Bounds { origin: origin + r.origin, size: r.size })
            .collect()
    }
}

/// Visible buffer spans of the last layout (folds split them), as the range decorations are queried.
fn visible_spans(layout: &LastLayout) -> Vec<Range<usize>> {
    let mut spans: Vec<Range<usize>> = Vec::new();
    for (&offset, line) in layout.visible_line_byte_offsets.iter().zip(layout.lines.iter()) {
        let end = (offset + line.len() + 1).min(layout.visible_range_offset.end);
        if let Some(previous) = spans.last_mut().filter(|span| span.end == offset) {
            previous.end = end;
        } else if offset < end {
            spans.push(offset..end);
        }
    }
    spans
}

/// Strip rectangles of one decoration, relative to the text origin (text column 0 of the element bounds, before
/// alignment): one rectangle covering the continuation rows of the visible buffer line holding `range.start`.
pub(super) fn strip_rects(range: &Range<usize>, dx: Pixels, width: Pixels, layout: &LastLayout) -> Vec<Bounds<Pixels>> {
    let offsets = &layout.visible_line_byte_offsets;
    let Some(vi) = offsets.partition_point(|&o| o <= range.start).checked_sub(1) else {
        return Vec::new();
    };
    let (Some(&line_offset), Some(line)) = (offsets.get(vi), layout.lines.get(vi)) else {
        return Vec::new();
    };
    let rows = line.wrapped_lines.len();
    if rows < 2 || range.start > line_offset + line.len() {
        return Vec::new();
    }
    let first = &line.wrapped_lines[0];
    let ix = range.start - line_offset;
    if ix > first.len {
        return Vec::new();
    }
    let left = first.x_for_index(ix) + dx;
    if left < px(0.) || left + width > line.wrap_indent {
        return Vec::new();
    }
    let row_h = line.row_height(layout.line_height);
    let x = layout.alignment_offset(line.longest_width) + left;
    let top = layout.line_top(vi) + row_h;
    vec![Bounds { origin: point(x, top), size: size(width, row_h * (rows - 1) as f32) }]
}

#[cfg(test)]
#[path = "continuation_rows_tests.rs"]
mod continuation_rows_tests;
