// lumiStudio: 새 파일 (2026-11-03, 2026-11-23 띠 문맥 메뉴 조회 sticky_range_at·line_span·sticky_go) — 고정 스크롤(sticky scroll): 화면 맨 위 줄을 감싼 범위의 머리 줄을 편집기 위에 고정
//! Sticky scroll: keep the header lines of the scopes that enclose the top of
//! the viewport pinned above the text (VS Code's "sticky scroll").
//!
//! The app gives the scopes through a provider ([`StickyProvider`]): a header
//! line and the last line the scope covers. The editor asks again when the
//! document changes (right away for short text, after a short pause on a
//! background thread for long text) and keeps the previous scopes meanwhile.
//!
//! Each frame the element picks the rows: the line under sticky row `n` is
//! the line under `viewport top + n × line height`; row `n` shows the
//! outermost scope that encloses that line and nests inside row `n − 1`'s
//! scope, up to [`STICKY_MAX_LINES`] rows (and at most a quarter of the
//! viewport). When a scope's last line reaches its row, the row is pushed up
//! with it.
//!
//! Drawing: after the text, carets, line numbers and gutter marks, every row
//! paints an opaque band over the full editor width — the gutter (the header's
//! line number) and the text area (the header line, syntax colored, scrolled
//! horizontally with the text and clipped to the text area) — then a hairline
//! under the band. Rows block the mouse (except the wheel), so a press there
//! never places the caret under it: a press moves the caret to the header and
//! scrolls it into view. Hover cards are suppressed over the band like over
//! code-lens rows.
//!
//! Revealing the caret keeps it below the band: the scroll-into-view paths add
//! the number of scopes enclosing the caret's line (the rows that would stand
//! above it) to their top margin.

use std::{cell::RefCell, rc::Rc, sync::Arc, time::Duration};

use gpui::{
    App, BorderStyle, Bounds, ContentMask, Context, CursorStyle, Edges, Hitbox, HitboxBehavior,
    MouseButton, MouseDownEvent, Pixels, Point, SharedString, ShapedLine, Task, TextAlign, TextRun,
    Window, fill, point, px, quad, size, transparent_black,
};

use super::{InputBaseState, InputModeKind, RopeExt as _, layout::LastLayout};

/// Most header rows shown at once.
pub const STICKY_MAX_LINES: usize = 3;
/// Text up to this size is re-scanned in the frame that needs it; longer text after
/// [`STICKY_DEBOUNCE`] on a background thread.
const SYNC_LIMIT: usize = 64 * 1024;
const STICKY_DEBOUNCE: Duration = Duration::from_millis(120);
/// Bytes of a header line that are shaped (the rest is off screen anyway).
const HEADER_BYTES: usize = 1024;

/// A scope: its header line and the last line it covers (zero based, `end_line > line`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StickyRange {
    pub line: usize,
    pub end_line: usize,
}

/// Computes the scopes of a document (called off the UI thread for long text).
pub type StickyProvider = Arc<dyn Fn(&str) -> Vec<StickyRange> + Send + Sync>;

/// What the last painted frame showed (tests and diagnostics).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StickyStats {
    /// Header lines, outermost first.
    pub lines: Vec<usize>,
    /// The visible part of each row (window coordinates), same order.
    pub rows: Vec<Bounds<Pixels>>,
    /// The whole band (window coordinates).
    pub band: Bounds<Pixels>,
}

/// Sticky scroll state held by [`InputBaseState`].
#[derive(Default)]
pub(crate) struct StickyScroll {
    enabled: bool,
    provider: Option<StickyProvider>,
    /// Sorted by header line.
    ranges: Rc<Vec<StickyRange>>,
    /// Document revision `ranges` were computed for.
    computed: Option<u64>,
    /// A background computation for this revision.
    pending: Option<(u64, Task<()>)>,
    stats: RefCell<Option<StickyStats>>,
}

/// Picks the rows: `line_at(n)` is the buffer line under sticky row `n` (`None` past the text).
/// Returns the scopes, outermost first.
pub(crate) fn pick_sticky(
    ranges: &[StickyRange],
    max: usize,
    line_at: impl Fn(usize) -> Option<usize>,
) -> Vec<StickyRange> {
    let mut shown: Vec<StickyRange> = Vec::new();
    while shown.len() < max {
        let Some(l) = line_at(shown.len()) else { break };
        // Scopes whose header is above `l` (ranges are sorted by header line).
        let above = &ranges[..ranges.partition_point(|r| r.line < l)];
        let next = above
            .iter()
            .filter(|r| r.end_line >= l)
            .filter(|r| shown.last().is_none_or(|s| r.line > s.line && r.end_line <= s.end_line))
            .min_by_key(|r| r.line);
        match next {
            Some(r) => shown.push(*r),
            None => break,
        }
    }
    shown
}

/// How many header rows would stand above `row` when it is the line right under the band.
pub(crate) fn rows_above(ranges: &[StickyRange], row: usize, max: usize) -> usize {
    let above = &ranges[..ranges.partition_point(|r| r.line < row)];
    above.iter().filter(|r| r.end_line >= row).count().min(max)
}

/// The most rows the viewport allows (a quarter of it, at most [`STICKY_MAX_LINES`]).
pub(crate) fn max_rows(viewport_h: Pixels, line_h: Pixels) -> usize {
    if line_h <= px(0.) {
        return 0;
    }
    ((viewport_h / line_h).floor() as usize / 4).min(STICKY_MAX_LINES)
}

impl<M: InputModeKind> InputBaseState<M> {
    /// lumiStudio: turns sticky scroll on or off (code editors only; needs a provider).
    pub fn set_sticky_scroll(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.sticky.enabled != on {
            self.sticky.enabled = on;
            self.sticky.stats.replace(None);
            cx.notify();
        }
    }

    pub fn sticky_scroll(&self) -> bool {
        self.sticky.enabled
    }

    /// lumiStudio: sets the scope provider (`None` drops the scopes). Scopes are computed again
    /// for the current text on the next frame.
    pub fn set_sticky_provider(&mut self, provider: Option<StickyProvider>, cx: &mut Context<Self>) {
        self.sticky.provider = provider;
        self.sticky.ranges = Rc::new(Vec::new());
        self.sticky.computed = None;
        self.sticky.pending = None;
        cx.notify();
    }

    /// lumiStudio: the scopes in use (tests).
    pub fn sticky_ranges(&self) -> Vec<StickyRange> {
        self.sticky.ranges.as_ref().clone()
    }

    /// lumiStudio: what the last frame showed (`None` when no row was shown).
    pub fn sticky_stats(&self) -> Option<StickyStats> {
        self.sticky.stats.borrow().clone()
    }

    /// lumiStudio (2026-11-23): the scope whose header row is under `p` (window coordinates) in the last
    /// frame's band — for an app context menu on the band (docs/55 gap 12).
    pub fn sticky_range_at(&self, p: Point<Pixels>) -> Option<StickyRange> {
        let stats = self.sticky.stats.borrow();
        let stats = stats.as_ref()?;
        if !stats.band.contains(&p) {
            return None;
        }
        let k = stats.rows.iter().position(|r| r.contains(&p))?;
        let line = *stats.lines.get(k)?;
        self.sticky.ranges.iter().find(|r| r.line == line).copied()
    }

    /// lumiStudio (2026-11-23): byte range from the start of `line` to the end of `end_line` (selecting a scope).
    pub fn line_span(&self, line: usize, end_line: usize) -> std::ops::Range<usize> {
        let last = self.text.lines_len().saturating_sub(1);
        let start = self.text.line_start_offset(line.min(last));
        let end_line = end_line.min(last);
        let end = self.text.line_start_offset(end_line) + self.text.slice_line(end_line).len();
        start..end.max(start)
    }

    /// lumiStudio (2026-11-23): public jump to a header line (band context menu).
    pub fn sticky_go(&mut self, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.sticky_jump(line, window, cx);
    }

    pub(crate) fn sticky_active(&self) -> bool {
        self.sticky.enabled && self.sticky.provider.is_some() && self.is_code_editor() && self.is_multi_line()
    }

    /// Scopes for the current frame, clamped to the text (they can lag one edit behind).
    pub(crate) fn sticky_ranges_rc(&self) -> Rc<Vec<StickyRange>> {
        self.sticky.ranges.clone()
    }

    /// Top margin the scroll-into-view paths keep for the band above `row`.
    pub(crate) fn sticky_margin_for(&self, row: usize, line_h: Pixels, viewport_h: Pixels) -> Pixels {
        if !self.sticky_active() {
            return px(0.);
        }
        line_h * rows_above(&self.sticky.ranges, row, max_rows(viewport_h, line_h)) as f32
    }

    /// Called by the element before layout: computes the scopes when the text changed.
    pub(crate) fn refresh_sticky(&mut self, cx: &mut Context<Self>) {
        if !self.sticky_active() {
            return;
        }
        let rev = self.document_revision;
        if self.sticky.computed == Some(rev) || self.sticky.pending.as_ref().is_some_and(|(r, _)| *r == rev) {
            return;
        }
        let Some(provider) = self.sticky.provider.clone() else { return };
        if self.text.len() <= SYNC_LIMIT {
            let mut ranges = provider(&self.text.to_string());
            ranges.sort_by_key(|r| r.line);
            self.sticky.ranges = Rc::new(ranges);
            self.sticky.computed = Some(rev);
            self.sticky.pending = None;
            return;
        }
        let text = self.text.clone();
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(STICKY_DEBOUNCE).await;
            let mut ranges = cx.background_executor().spawn(async move { provider(&text.to_string()) }).await;
            ranges.sort_by_key(|r| r.line);
            let _ = this.update(cx, |s, cx| {
                if s.sticky.pending.as_ref().is_some_and(|(r, _)| *r == rev) {
                    s.sticky.ranges = Rc::new(ranges);
                    s.sticky.computed = Some(rev);
                    s.sticky.pending = None;
                    cx.notify();
                }
            });
        });
        self.sticky.pending = Some((rev, task));
    }

    /// A press on a sticky row: caret to the header's first non-blank character, scrolled into view
    /// (below the rows that enclose it).
    pub(crate) fn sticky_jump(&mut self, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        let line = line.min(self.text.lines_len().saturating_sub(1));
        let start = self.text.line_start_offset(line);
        let head = self.text.slice_line(line).to_string();
        let indent = head.len() - head.trim_start().len();
        self.focus(window, cx);
        self.move_to(start + indent, None, cx);
    }

    pub(crate) fn set_sticky_stats(&self, stats: Option<StickyStats>) {
        self.sticky.stats.replace(stats);
    }
}

/// One laid-out row.
pub(crate) struct StickyRow {
    line: usize,
    /// Top of the row (window coordinates, after the push-up).
    y: Pixels,
    /// The visible part (an outer row can cover an inner one being pushed up).
    visible: Bounds<Pixels>,
    text: ShapedLine,
    number: Option<ShapedLine>,
    hitbox: Hitbox,
}

/// The band of one frame.
pub(crate) struct StickyLayout {
    rows: Vec<StickyRow>,
    band: Bounds<Pixels>,
    /// Left edge of the gutter (with the editor's left padding).
    gutter_left: Pixels,
    /// Where the text area starts (right of the gutter).
    text_left: Pixels,
    /// x of the header text (scrolled with the text).
    text_x: Pixels,
    /// x of the line number.
    number_x: Pixels,
    line_h: Pixels,
}

impl StickyLayout {
    /// Rectangles to keep hover cards away from.
    pub(crate) fn rects(&self) -> impl Iterator<Item = Bounds<Pixels>> + '_ {
        self.rows.iter().map(|r| r.visible)
    }
}

/// Lays out the band (`scrolled` = the text origin after scrolling, `input_bounds` = the visible editor).
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_sticky<M: InputModeKind>(
    state: &InputBaseState<M>,
    last_layout: &LastLayout,
    scrolled: Bounds<Pixels>,
    input_bounds: Bounds<Pixels>,
    line_number_len: usize,
    text_size: Pixels,
    window: &mut Window,
) -> Option<StickyLayout> {
    if !state.sticky_active() || state.text.len() == 0 {
        return None;
    }
    let ranges = state.sticky_ranges_rc();
    if ranges.is_empty() {
        return None;
    }
    let line_h = last_layout.line_height;
    let max = max_rows(input_bounds.size.height, line_h);
    if max == 0 {
        return None;
    }
    let top = input_bounds.top();
    // (buffer line, top, bottom) of the visible lines, window coordinates
    let spans: Vec<(usize, Pixels, Pixels)> = last_layout
        .visible_buffer_lines
        .iter()
        .enumerate()
        .map(|(vi, &line)| {
            let t = scrolled.origin.y + last_layout.line_top(vi);
            let rows = last_layout.lines.get(vi).map_or(1, |l| l.wrapped_lines.len().max(1));
            (line, t, t + line_h * rows as f32)
        })
        .collect();
    let line_count = state.text.lines_len();
    let line_at = |n: usize| -> Option<usize> {
        let y = top + line_h * n as f32 + px(0.5);
        spans.iter().find(|&&(_, _, b)| b > y).map(|&(l, _, _)| l).filter(|&l| l < line_count)
    };
    let picked = pick_sticky(&ranges, max, line_at);
    let picked: Vec<StickyRange> = picked.into_iter().filter(|r| r.line < line_count).collect();
    if picked.is_empty() {
        return None;
    }
    let bottom_of = |line: usize| spans.iter().find(|&&(l, _, _)| l == line).map(|&(_, _, b)| b);

    // Geometry shared by every row
    let number_shift = if state.display_map.bookmarks.gutter() {
        crate::input::bookmarks::BOOKMARK_GUTTER_WIDTH
    } else {
        px(0.)
    } + crate::input::diagnostic_marks::diagnostic_gutter_width(state.mode.diagnostics())
        + crate::input::gutter_actions::gutter_action_width(&state.display_map.gutter_actions);
    let gutter_left = input_bounds.origin.x - state.editor_paddings.left;
    let text_left = input_bounds.origin.x + last_layout.line_number_width;
    let right = input_bounds.right();
    let text_x = scrolled.origin.x + last_layout.line_number_width;
    let number_x = input_bounds.origin.x + number_shift;

    let text_style = window.text_style();
    let base_run = |len: usize| TextRun {
        len,
        font: text_style.font(),
        color: text_style.color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let tab = state.mode.tab_size().tab_size.max(1);

    let mut rows = Vec::with_capacity(picked.len());
    let mut prev_bottom = top;
    for (k, r) in picked.iter().enumerate() {
        let mut y = top + line_h * k as f32;
        // Push-up: the scope's last line is reaching this row.
        if let Some(b) = bottom_of(r.end_line) {
            y = y.min(b - line_h);
        }
        let visible_top = y.max(prev_bottom);
        let visible_bottom = (y + line_h).max(visible_top);
        if visible_bottom <= top {
            prev_bottom = prev_bottom.max(visible_bottom);
            continue;
        }
        let visible = Bounds::new(point(gutter_left, visible_top), size(right - gutter_left, visible_bottom - visible_top));
        prev_bottom = prev_bottom.max(visible_bottom);

        // Header text with syntax colors, tabs expanded
        let start = state.text.line_start_offset(r.line);
        let raw = state.text.slice_line(r.line).to_string();
        let mut cut = raw.trim_end_matches(['\r', '\n']).len().min(HEADER_BYTES);
        while !raw.is_char_boundary(cut) {
            cut -= 1;
        }
        let raw = &raw[..cut];
        let styles = state.syntax_styles(start..start + raw.len());
        let mut shown = String::with_capacity(raw.len());
        let mut runs: Vec<TextRun> = Vec::new();
        let mut col = 0usize;
        for (i, ch) in raw.char_indices() {
            let style = styles.iter().find(|(range, _)| range.start <= start + i && start + i < range.end).map(|(_, s)| *s);
            let piece_start = shown.len();
            if ch == '\t' {
                let n = tab - col % tab;
                shown.extend(std::iter::repeat_n(' ', n));
                col += n;
            } else {
                shown.push(ch);
                col += 1;
            }
            let len = shown.len() - piece_start;
            let run = match style {
                Some(s) => text_style.clone().highlight(s).to_run(len),
                None => base_run(len),
            };
            match runs.last_mut() {
                Some(last) if same_look(last, &run) => last.len += len,
                _ => runs.push(run),
            }
        }
        let shown: SharedString = shown.into();
        let text = window.text_system().shape_line(shown, text_size, &runs, None);
        let number = (state.mode.line_number() && last_layout.line_number_width > px(0.)).then(|| {
            let label: SharedString = format!("{:>width$}", (r.line + 1).min(9_999_999), width = line_number_len).into();
            let len = label.len();
            window.text_system().shape_line(
                label,
                text_size,
                &[TextRun { color: state.editor_style.muted_foreground, ..base_run(len) }],
                None,
            )
        });
        let hitbox = window.insert_hitbox(visible, HitboxBehavior::BlockMouseExceptScroll);
        rows.push(StickyRow { line: r.line, y, visible, text, number, hitbox });
    }
    if rows.is_empty() {
        return None;
    }
    let band = Bounds::new(point(gutter_left, top), size(right - gutter_left, prev_bottom - top));
    Some(StickyLayout { rows, band, gutter_left, text_left, text_x, number_x, line_h })
}

fn same_look(a: &TextRun, b: &TextRun) -> bool {
    a.font == b.font
        && a.color == b.color
        && a.background_color == b.background_color
        && a.underline == b.underline
        && a.strikethrough == b.strikethrough
}

/// Paints the band and hooks the row presses (`text_left` is where the gutter ends).
pub(crate) fn paint_sticky<M: InputModeKind>(
    layout: &StickyLayout,
    state_entity: &gpui::Entity<InputBaseState<M>>,
    window: &mut Window,
    cx: &mut App,
) {
    let (editor_bg, gutter_bg, border, hover) = {
        let s = state_entity.read(cx);
        let st = &s.editor_style;
        let bg = if s.disabled { st.background.opacity(0.5) } else { st.background };
        (bg, st.editor_gutter_background.unwrap_or(bg), st.border, st.foreground.opacity(0.06))
    };
    let line_h = layout.line_h;
    window.with_content_mask(Some(ContentMask { bounds: layout.band }), |window| {
        // Inner rows first: an outer row covers an inner one being pushed up.
        for row in layout.rows.iter().rev() {
            let full = Bounds::new(point(layout.gutter_left, row.y), size(layout.band.size.width, line_h));
            window.paint_quad(fill(full, editor_bg));
            let gutter = Bounds::new(full.origin, size(layout.text_left - layout.gutter_left, line_h));
            window.paint_quad(fill(gutter, gutter_bg));
            if row.hitbox.is_hovered(window) {
                window.paint_quad(fill(full, hover));
            }
            if let Some(number) = row.number.as_ref() {
                let _ = number.paint(point(layout.number_x, row.y), line_h, TextAlign::Left, None, window, cx);
            }
            let text_area = Bounds::new(
                point(layout.text_left, row.y),
                size((layout.band.right() - layout.text_left).max(px(0.)), line_h),
            );
            window.with_content_mask(Some(ContentMask { bounds: text_area }), |window| {
                let _ = row.text.paint(point(layout.text_x, row.y), line_h, TextAlign::Left, None, window, cx);
            });
        }
    });
    // Hairline under the band (a 1 px box with a top border, see docs/24 '구분선 규칙').
    let line = Bounds::new(point(layout.band.left(), layout.band.bottom()), size(layout.band.size.width, px(1.)));
    window.paint_quad(quad(
        line,
        px(0.),
        transparent_black(),
        Edges { top: px(1.), ..Default::default() },
        border,
        BorderStyle::Solid,
    ));
    for row in &layout.rows {
        window.set_cursor_style(CursorStyle::PointingHand, &row.hitbox);
    }
    let targets: Vec<(usize, Hitbox)> = layout.rows.iter().map(|r| (r.line, r.hitbox.clone())).collect();
    let state = state_entity.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if !phase.bubble() || event.button != MouseButton::Left {
            return;
        }
        if let Some((line, _)) = targets.iter().find(|(_, h)| h.is_hovered(window)) {
            let line = *line;
            state.update(cx, |s, cx| s.sticky_jump(line, window, cx));
            window.prevent_default();
            cx.stop_propagation();
        }
    });
    state_entity.read(cx).set_sticky_stats(Some(StickyStats {
        lines: layout.rows.iter().map(|r| r.line).collect(),
        rows: layout.rows.iter().map(|r| r.visible).collect(),
        band: layout.band,
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(line: usize, end_line: usize) -> StickyRange {
        StickyRange { line, end_line }
    }

    #[test]
    fn picks_outermost_nested_scopes_for_each_row() {
        // 0 region..20, 1 statement..15, 3 CTE..8, 10 sub..12
        let ranges = vec![r(0, 20), r(1, 15), r(3, 8), r(10, 12)];
        // viewport top on line 5: rows 0,1,2 show 0, 1, 3 (line under row n = 5 + n)
        assert_eq!(pick_sticky(&ranges, 3, |n| Some(5 + n)), vec![r(0, 20), r(1, 15), r(3, 8)]);
        // at most `max` rows
        assert_eq!(pick_sticky(&ranges, 2, |n| Some(5 + n)), vec![r(0, 20), r(1, 15)]);
        // top on line 9: CTE ended → 0, 1, then line 11 is under row 2 and the subquery (10..12) encloses it
        assert_eq!(pick_sticky(&ranges, 3, |n| Some(9 + n)), vec![r(0, 20), r(1, 15), r(10, 12)]);
        // the header itself at the top: nothing for its own scope
        assert_eq!(pick_sticky(&ranges, 3, |_| Some(0)), Vec::<StickyRange>::new());
        // past every scope
        assert!(pick_sticky(&ranges, 3, |n| Some(21 + n)).is_empty());
        assert!(pick_sticky(&ranges, 3, |_| None).is_empty());
    }

    #[test]
    fn margin_counts_enclosing_scopes_and_viewport_caps_rows() {
        let ranges = vec![r(0, 20), r(1, 15), r(3, 8), r(4, 6)];
        assert_eq!(rows_above(&ranges, 5, 3), 3);
        assert_eq!(rows_above(&ranges, 5, 9), 4);
        assert_eq!(rows_above(&ranges, 1, 3), 1, "a header line counts only the scopes around it");
        assert_eq!(rows_above(&ranges, 30, 3), 0);
        assert_eq!(max_rows(px(400.), px(20.)), 3);
        assert_eq!(max_rows(px(160.), px(20.)), 2);
        assert_eq!(max_rows(px(60.), px(20.)), 0);
    }
}
