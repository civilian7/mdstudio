// lumiStudio: 새 파일 (2026-11-04) — 표기 감추기(conceal): 표시만 하는 폭 0 바이트 범위(마크다운 실시간 미리보기의 `**`·`#` …)
// lumiStudio: 수정함 (2026-11-05) — 범위 검사를 글 사본 없이 Rope 로(큰 문서에서 부를 때마다 문서 전체를 복사하지 않게)
// lumiStudio: 수정함 (2026-11-04, MDStudio 8차 E ④) — 줄 안 덧그림 칸(`InlineBox`: 범위를 그림 폭만큼의 빈 자리로, 앱이 그 위에 그린다)
// lumiStudio: 수정함 (2026-11-06, MDStudio 실시간 미리보기 2단계) — 드러내기 그룹(`conceal_reveal.rs`): 범위 짝 그룹·`InlineBox::reveal`·모드
// lumiStudio: 수정함 (2026-11-06, MDStudio 실시간 미리보기 3단계) — 누를 수 있는 칸(`inline_box_click.rs`): `InlineBox::clickable`·그린 칸 자리 기억
// lumiStudio: 수정함 (2026-11-06, MDStudio 실시간 미리보기 4단계) — 맞닿은 덧그림 칸은 둘 다 둔다(예전: 합쳐진 범위와 달라 둘 다 버림)
// lumiStudio: 수정함 (2026-11-19) — 탭 든 줄도 조각 배치(`layout_line`): 탭 = 다음 탭 위치까지 폭인 빈 조각(tab_stops.rs), 그 자리 바탕색
// lumiStudio: 수정함 (2026-11-19) — 이모지 표현 자소(VS16·ZWJ·키캡) 든 줄도 조각 배치: 그 자소는 이모지 글꼴로 따로 잡은 조각(emoji_runs.rs)
//! Display-only concealed byte ranges.
//!
//! An app marks source ranges to hide (for example Markdown markup) with
//! [`InputBaseState::set_concealed_ranges`]. They are **not** part of the
//! document: no history entry, no change event, copy and save see the source.
//!
//! - A concealed range is drawn with zero width: the line is laid out with the
//!   inline-fragment path the inline tokens use (text fragments shaped as usual,
//!   the hidden range an empty fragment), and the wrap map receives the same
//!   zero widths so soft wrap matches.
//! - **Every buffer line a selection touches shows its markup** (each caret of
//!   several carets, each row of a column block, every line of a multi-line
//!   selection). This is decided at layout time from the current selections,
//!   so the line under the caret is revealed in the same frame the caret
//!   arrives — the caret never sits inside a hidden range, and typing, IME
//!   composition, Backspace and the column block work on visible text.
//! - Edits move the ranges (ranges after the edit shift, ranges the edit
//!   touches are dropped) until the app sets new ones.
//! - Only lines with an effective range take the fragment path; other lines are
//!   laid out exactly as before. Nothing changes while no range is set.
//! - Not applied to single-line inputs, masked/secret inputs, or while inline
//!   tokens are shown (tokens own the fragment path then).
//! - lumiStudio 8차 E: **inline boxes** ([`InlineBox`]) are the same thing with
//!   a width: the range is laid out as an empty fragment `width` wide (the wrap
//!   map receives that width too) and the app's [`InlineBoxRenderer`] paints
//!   into the gap (e.g. a rendered `$…$` formula). Same reveal rule: a line a
//!   selection touches shows its source. Boxes never take the mouse — a click
//!   on one lands on the line (the caret goes to the range edge and reveals it).
use std::{ops::Range, rc::Rc};

use gpui::{AnyElement, App, Context, Hsla, Pixels, SharedString, Size, TextRun, Window, point, px};
use smallvec::SmallVec;

use super::{
    InputBaseState, InputModeKind, RopeExt as _,
    display_map::{InlineFragment, InputLine, LineLayout},
    layout::WhitespaceIndicators,
};

/// lumiStudio 8차 E: a display-only gap `width` wide in place of a source range (one line, non-empty).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct InlineBox {
    pub range: Range<usize>,
    /// Gap width in thousandths of a pixel (Eq/Hash friendly).
    pub width_milli: u32,
    /// App tag handed back to the renderer.
    pub id: u64,
    /// lumiStudio: reveal group in [`super::ConcealReveal::Groups`] mode (`None` = the box's own range).
    pub reveal: Option<Range<usize>>,
    /// lumiStudio: takes the left press (inline_box_click.rs) instead of putting the caret on the line.
    pub clickable: bool,
}

impl InlineBox {
    pub fn new(range: Range<usize>, width: Pixels, id: u64) -> Self {
        Self { range, width_milli: (f32::from(width).clamp(0., 4000.) * 1000.).round() as u32, id, reveal: None, clickable: false }
    }

    /// lumiStudio: the box takes the left press when the editor has a handler (inline_box_click.rs).
    pub fn with_click(mut self) -> Self {
        self.clickable = true;
        self
    }

    /// lumiStudio: the construct that reveals this box when a selection touches it ([`super::ConcealReveal::Groups`]).
    pub fn with_reveal(mut self, group: Range<usize>) -> Self {
        self.reveal = Some(group);
        self
    }

    pub fn width(&self) -> Pixels {
        px(self.width_milli as f32 / 1000.)
    }
}

/// lumiStudio 8차 E: paints one inline box into its gap (`size` = gap width × row height). `None` leaves the gap empty.
pub type InlineBoxRenderer = Rc<dyn Fn(&InlineBox, Size<Pixels>, &mut Window, &mut App) -> Option<AnyElement>>;

/// Concealed ranges kept in the display map (they follow edits there).
#[derive(Default, Clone)]
pub(crate) struct Concealed {
    /// What the app asked for: sorted, disjoint, each inside one line, non-empty.
    pub(crate) ranges: Rc<[Range<usize>]>,
    /// What the last layout hid (selection lines removed).
    effective: Rc<[Range<usize>]>,
    /// lumiStudio 8차 E: inline boxes as the app set them / as the last layout drew them.
    pub(crate) boxes: Rc<[InlineBox]>,
    effective_boxes: Rc<[InlineBox]>,
    box_renderer: Option<InlineBoxRenderer>,
    /// lumiStudio: reveal groups paired with `ranges` (`set_concealed_ranges_grouped`, empty otherwise).
    pub(crate) groups: Rc<[Range<usize>]>,
    /// lumiStudio: how ranges are shown again (conceal_reveal.rs).
    pub(crate) reveal: super::ConcealReveal,
    /// lumiStudio: press handler for clickable boxes and the clickable boxes the last frame painted (window rectangles).
    pub(crate) box_click: Option<super::InlineBoxClickHandler>,
    pub(crate) box_rects: Rc<[(InlineBox, gpui::Bounds<Pixels>)]>,
}

impl Concealed {
    /// Nothing set and nothing hidden: layout can skip this layer entirely.
    pub(crate) fn is_idle(&self) -> bool {
        self.ranges.is_empty() && self.effective.is_empty() && self.boxes.is_empty() && self.effective_boxes.is_empty()
    }

    /// Follow an edit: `range` (old bytes) was replaced by `new_len` bytes.
    pub(crate) fn adjust(&mut self, range: &Range<usize>, new_len: usize) {
        self.groups = super::conceal_reveal::adjust_groups(&self.ranges, &self.groups, range, new_len);
        self.ranges = adjust_ranges(&self.ranges, range, new_len);
        self.effective = adjust_ranges(&self.effective, range, new_len);
        self.boxes = adjust_boxes(&self.boxes, range, new_len);
        self.effective_boxes = adjust_boxes(&self.effective_boxes, range, new_len);
    }
}

/// Same rule as [`adjust_ranges`] for boxes (touched boxes drop, later ones shift).
fn adjust_boxes(boxes: &Rc<[InlineBox]>, edit: &Range<usize>, new_len: usize) -> Rc<[InlineBox]> {
    if boxes.is_empty() {
        return boxes.clone();
    }
    let ranges: Rc<[Range<usize>]> = boxes.iter().map(|b| b.range.clone()).collect();
    let moved = adjust_ranges(&ranges, edit, new_len);
    // adjust_ranges keeps order and drops touched ones: walk both in order
    let mut out = Vec::with_capacity(moved.len());
    let shift = new_len as isize - edit.len() as isize;
    for b in boxes.iter() {
        let r = &b.range;
        if r.start < edit.end && edit.start < r.end {
            continue;
        }
        let range = if r.start >= edit.end {
            match (r.start.checked_add_signed(shift), r.end.checked_add_signed(shift)) {
                (Some(a), Some(z)) => a..z,
                _ => continue,
            }
        } else {
            r.clone()
        };
        let reveal = b.reveal.as_ref().map(|g| super::conceal_reveal::adjust_group(g, edit, new_len));
        out.push(InlineBox { range, reveal, ..b.clone() });
    }
    debug_assert_eq!(out.len(), moved.len());
    out.into()
}

fn adjust_ranges(ranges: &Rc<[Range<usize>]>, edit: &Range<usize>, new_len: usize) -> Rc<[Range<usize>]> {
    if ranges.is_empty() {
        return ranges.clone();
    }
    let shift = new_len as isize - edit.len() as isize;
    ranges
        .iter()
        .filter_map(|r| {
            // 편집이 닿은 범위는 버린다(앱이 다시 정한다). 랩 층(`adjust_inline_metrics`)과 **같은 규칙**이어야
            // 랩이 쥔 폭 0 범위와 이 목록이 어긋나지 않는다.
            if r.start < edit.end && edit.start < r.end {
                return None;
            }
            if r.start >= edit.end {
                Some(r.start.checked_add_signed(shift)?..r.end.checked_add_signed(shift)?)
            } else {
                Some(r.clone())
            }
        })
        .collect()
}

/// Sort, drop empty / overlapping / line-crossing / non-boundary ranges.
#[cfg(test)]
pub(crate) fn normalize(text: &str, mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.retain(|r| {
        r.start < r.end
            && r.end <= text.len()
            && text.is_char_boundary(r.start)
            && text.is_char_boundary(r.end)
            && !text[r.clone()].contains('\n')
    });
    merge_sorted(ranges)
}

/// [`normalize`] on the rope itself (no copy of the whole text — each range costs a few lookups).
pub(crate) fn normalize_rope(text: &super::Rope, mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    let len = text.len();
    ranges.retain(|r| {
        r.start < r.end
            && r.end <= len
            && text.is_char_boundary(r.start)
            && text.is_char_boundary(r.end)
            // 같은 줄 안: 끝이 다음 줄 처음이면 줄바꿈을 품는다
            && text.offset_to_point(r.start).row == text.offset_to_point(r.end).row
    });
    merge_sorted(ranges)
}

fn merge_sorted(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|r| (r.start, r.end));
    let mut out: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for r in ranges {
        match out.last_mut() {
            // 겹치거나 맞닿으면 합친다
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

/// Remove ranges on lines in `lines` (sorted, disjoint buffer line ranges, inclusive ends).
pub(crate) fn without_lines(ranges: &[Range<usize>], line_of: impl Fn(usize) -> usize, lines: &[(usize, usize)]) -> Vec<Range<usize>> {
    ranges
        .iter()
        .filter(|r| {
            let line = line_of(r.start);
            let ix = lines.partition_point(|(_, end)| *end < line);
            !lines.get(ix).is_some_and(|(start, _)| *start <= line)
        })
        .cloned()
        .collect()
}

impl<M: InputModeKind> InputBaseState<M> {
    /// Hide these source byte ranges in the display (zero width). Display only:
    /// no history, no change event. Each range must lie inside one line;
    /// invalid or overlapping ranges are dropped. Lines a selection touches
    /// always show their text. An empty list shows everything again.
    pub fn set_concealed_ranges(&mut self, ranges: Vec<Range<usize>>, cx: &mut Context<Self>) {
        let ranges: Rc<[Range<usize>]> = normalize_rope(&self.text, ranges).into();
        if *ranges == *self.display_map.concealed.ranges && self.display_map.concealed.groups.is_empty() {
            return;
        }
        self.display_map.concealed.ranges = ranges;
        self.display_map.concealed.groups = Rc::from([]);
        cx.notify();
    }

    /// The concealed ranges as the app set them (moved by later edits).
    pub fn concealed_ranges(&self) -> Rc<[Range<usize>]> {
        self.display_map.concealed.ranges.clone()
    }

    /// The ranges the last layout actually hid (selection lines removed).
    pub fn effective_concealed_ranges(&self) -> Rc<[Range<usize>]> {
        self.display_map.concealed.effective.clone()
    }

    /// lumiStudio 8차 E: show these ranges as gaps `width` wide (display only, like concealed ranges), painted by the
    /// inline box renderer. Ranges must lie inside one line; invalid or overlapping ones are dropped. Lines a
    /// selection touches show their source. An empty list removes them.
    pub fn set_inline_boxes(&mut self, boxes: Vec<InlineBox>, cx: &mut Context<Self>) {
        // lumiStudio 4단계: 맞닿은 칸(인용 `> ` 바로 뒤 목록 표지 …)은 둘 다 둔다 — 겹치는 칸은 앞 것만
        let mut boxes: Vec<InlineBox> = boxes.into_iter().filter(|b| super::conceal_reveal::range_ok(&self.text, &b.range)).collect();
        boxes.sort_by_key(|b| (b.range.start, b.range.end));
        let mut kept: Vec<InlineBox> = Vec::with_capacity(boxes.len());
        for b in boxes {
            if kept.last().is_some_and(|last| b.range.start < last.range.end) {
                continue;
            }
            kept.push(b);
        }
        let boxes: Rc<[InlineBox]> = kept.into();
        if *boxes == *self.display_map.concealed.boxes {
            return;
        }
        self.display_map.concealed.boxes = boxes;
        cx.notify();
    }

    /// lumiStudio 8차 E: the inline boxes as set (moved by later edits).
    pub fn inline_boxes(&self) -> Rc<[InlineBox]> {
        self.display_map.concealed.boxes.clone()
    }

    /// lumiStudio 8차 E: the inline boxes the last layout drew as gaps (selection lines removed).
    pub fn effective_inline_boxes(&self) -> Rc<[InlineBox]> {
        self.display_map.concealed.effective_boxes.clone()
    }

    /// lumiStudio 8차 E: the inline box renderer (`None` = gaps stay empty).
    pub fn set_inline_box_renderer(&mut self, renderer: Option<InlineBoxRenderer>, cx: &mut Context<Self>) {
        self.display_map.concealed.box_renderer = renderer;
        cx.notify();
    }

    pub fn has_inline_box_renderer(&self) -> bool {
        self.display_map.concealed.box_renderer.is_some()
    }

    fn conceal_allowed(&self) -> bool {
        self.is_multi_line() && !self.masked && self.mask_pattern.is_none() && !self.tokens_visible()
    }

    /// Buffer line ranges (inclusive) touched by any selection, merged.
    /// lumiStudio: 블록 덧그림(blocks.rs)도 같은 판정을 쓴다.
    pub(crate) fn selection_lines(&self) -> Vec<(usize, usize)> {
        let len = self.text.len();
        let mut lines: Vec<(usize, usize)> = self
            .selections
            .iter()
            .map(|s| {
                let r: Range<usize> = (*s).into();
                let a = self.text.offset_to_point(r.start.min(len)).row;
                let b = self.text.offset_to_point(r.end.min(len)).row;
                (a.min(b), a.max(b))
            })
            .collect();
        if let Some(m) = self.ime_marked_range.as_ref() {
            let r: Range<usize> = (*m).into();
            let a = self.text.offset_to_point(r.start.min(len)).row;
            let b = self.text.offset_to_point(r.end.min(len)).row;
            lines.push((a.min(b), a.max(b)));
        }
        lines.sort_unstable();
        let mut merged: Vec<(usize, usize)> = Vec::with_capacity(lines.len());
        for (a, b) in lines {
            match merged.last_mut() {
                Some(last) if a <= last.1 + 1 => last.1 = last.1.max(b),
                _ => merged.push((a, b)),
            }
        }
        merged
    }

    /// Recompute what to hide now and hand the zero widths to the wrap map
    /// (prepaint, before the visible range is measured). Cheap and a no-op
    /// while nothing is concealed.
    pub(crate) fn sync_conceal_metrics(&mut self, cx: &mut App) {
        let allowed = self.conceal_allowed();
        // lumiStudio: 드러내기 그룹 모드(conceal_reveal.rs)는 줄이 아니라 그룹으로 정한다
        let (effective, effective_boxes) = match self.grouped_effective(allowed) {
            Some(v) => v,
            None => self.line_effective(allowed),
        };
        // 같으면 다시 넘기지 않는다(넘길 때마다 접기 투영을 다시 짓는다)
        if *effective == *self.display_map.concealed.effective && *effective_boxes == *self.display_map.concealed.effective_boxes {
            return;
        }
        let mut metrics: Vec<(Range<usize>, Pixels)> = effective.iter().map(|r| (r.clone(), px(0.))).collect();
        metrics.extend(effective_boxes.iter().map(|b| (b.range.clone(), b.width())));
        metrics.sort_by_key(|(r, _)| r.start);
        self.display_map.concealed.effective = effective;
        self.display_map.concealed.effective_boxes = effective_boxes;
        self.display_map.set_inline_metrics(metrics.into(), cx);
    }

    /// The conceal.rs rule: every range on a line a selection touches is shown.
    fn line_effective(&self, allowed: bool) -> (Rc<[Range<usize>]>, Rc<[InlineBox]>) {
        let ranges = self.display_map.concealed.ranges.clone();
        let boxes = self.display_map.concealed.boxes.clone();
        let lines = if (ranges.is_empty() && boxes.is_empty()) || !allowed { Vec::new() } else { self.selection_lines() };
        let line_of = |o: usize| self.text.offset_to_point(o).row;
        // lumiStudio 8차 E: 줄 안 덧그림 칸 — 선택이 닿은 줄은 원문(감추기와 같은 규칙)
        let effective_boxes: Rc<[InlineBox]> = if boxes.is_empty() || !allowed {
            Rc::from([])
        } else {
            let keep: Vec<Range<usize>> = without_lines(&boxes.iter().map(|b| b.range.clone()).collect::<Vec<_>>(), line_of, &lines);
            boxes.iter().filter(|b| keep.contains(&b.range)).cloned().collect()
        };
        let effective: Rc<[Range<usize>]> = if ranges.is_empty() || !allowed {
            Rc::from([])
        } else {
            // 덧그림 칸과 겹치는 감추기는 뺀다(칸이 그 자리를 갖는다)
            without_lines(&ranges, line_of, &lines)
                .into_iter()
                .filter(|r| !effective_boxes.iter().any(|b| b.range.start < r.end && r.start < b.range.end))
                .collect::<Vec<_>>()
                .into()
        };
        (effective, effective_boxes)
    }
}

/// Lay out one buffer line with its concealed ranges as zero-width fragments,
/// `None` when nothing on this line is hidden (the caller lays it out as usual).
///
/// `runs` / `run_offset` are the caller's highlight runs and this line's start
/// in them; `line_offset` is this line's start in the background segments.
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_line<M: InputModeKind>(
    state: &InputBaseState<M>,
    buffer_line: usize,
    line_text: &str,
    runs: &[TextRun],
    run_offset: usize,
    line_offset: usize,
    bg_segments: &[(Range<usize>, Hsla)],
    font_size: Pixels,
    whitespace: Option<WhitespaceIndicators>,
    window: &mut Window,
) -> Option<LineLayout> {
    let effective = &state.display_map.concealed.effective;
    let boxes = &state.display_map.concealed.effective_boxes;
    // lumiStudio (2026-11-19): 탭 든 줄도 이 길 — 탭은 다음 탭 위치까지 폭인 빈 조각(tab_stops.rs, 줄 나눔과 같은 규칙)
    let tabs = crate::input::display_map::tab_stops::has_tabs(line_text);
    // lumiStudio (2026-11-19): 이모지 표현 자소(VS16·ZWJ·키캡)는 이모지 글꼴로 따로 모양 잡은 조각(emoji_runs.rs, 줄 나눔과 같은 규칙)
    let emoji = crate::input::display_map::emoji_runs::emoji_ranges(line_text);
    if effective.is_empty() && boxes.is_empty() && !tabs && emoji.is_empty() {
        return None;
    }
    let line_start = state.text.line_start_offset(buffer_line);
    let line_end = line_start + line_text.len();
    let first = effective.partition_point(|r| r.end <= line_start);
    // (줄 안 범위, 폭): 감추기는 폭 0, lumiStudio 8차 E 덧그림 칸은 그 폭
    let mut hidden: Vec<(Range<usize>, Pixels)> = effective[first..]
        .iter()
        .take_while(|r| r.start < line_end)
        .filter(|r| r.start >= line_start && r.end <= line_end)
        .map(|r| (r.start - line_start..r.end - line_start, px(0.)))
        .collect();
    let first_box = boxes.partition_point(|b| b.range.end <= line_start);
    hidden.extend(
        boxes[first_box..]
            .iter()
            .take_while(|b| b.range.start < line_end)
            .filter(|b| b.range.start >= line_start && b.range.end <= line_end)
            .map(|b| (b.range.start - line_start..b.range.end - line_start, b.width())),
    );
    hidden.sort_by_key(|(r, _)| r.start);
    if hidden.is_empty() && !tabs && emoji.is_empty() {
        return None;
    }
    let item = state.display_map.line(buffer_line)?;
    let mut has_bg = false;
    let emoji_font = (!emoji.is_empty()).then(crate::input::display_map::emoji_runs::emoji_font);
    // `emoji`: 이 범위를 이모지 글꼴로(색·바탕·밑줄은 그 자리 강조 그대로 — 컬러 글리프는 글자색을 쓰지 않는다)
    let mut shape = |part: Range<usize>, emoji: bool, window: &mut Window| {
        let line_runs = super::element::runs_for_range(runs, run_offset, &part);
        let line_runs = if bg_segments.is_empty() {
            line_runs
        } else {
            super::element::split_runs_by_bg_segments(line_offset + part.start, &line_runs, bg_segments)
        };
        let text: SharedString = line_text[part].to_owned().into();
        let mut line_runs = super::element::align_runs_to_char_boundaries(&text, &line_runs).unwrap_or(line_runs);
        if let (true, Some(font)) = (emoji, &emoji_font) {
            for run in &mut line_runs {
                run.font = font.clone();
            }
        }
        has_bg |= line_runs.iter().any(|r| r.background_color.is_some());
        window.text_system().shape_line(text, font_size, &line_runs, None)
    };
    // 이모지 조각: 감춘 범위·덧그림 칸과 겹치지 않는 것만(그것들 몫), 폭 = 이모지 글꼴로 잡은 모양의 폭
    let mut emoji_shapes: Vec<(Range<usize>, gpui::ShapedLine)> = Vec::new();
    if !emoji.is_empty() {
        let free: Vec<Range<usize>> = emoji
            .into_iter()
            .filter(|r| !hidden.iter().any(|(h, _)| h.start < r.end && r.start < h.end))
            .collect();
        emoji_shapes = free.into_iter().map(|r| (r.clone(), shape(r, true, window))).collect();
        hidden = crate::input::display_map::emoji_runs::with_emoji(
            &hidden,
            emoji_shapes.iter().map(|(r, s)| (r.clone(), s.width)),
        );
    }
    if tabs {
        // 탭 위치 간격 = 이 줄 글자 크기(배율 줄은 큰 글씨)의 공백 폭 × tab_size, 앞 글 폭은 그릴 때와 같은 모양으로 잰다
        let font_id = window.text_system().resolve_font(&window.text_style().font());
        let space = window.text_system().layout_width(font_id, font_size, ' ');
        let tab = space * state.mode.tab_size().tab_size.max(1) as f32;
        hidden = crate::input::display_map::tab_stops::with_tabs(line_text, &hidden, tab, |r| shape(r, false, window).width);
    }
    // 탭 칸 바탕(인라인 코드·형광 등 그 자리 글의 바탕색)
    let tab_background = |ix: usize| -> Option<gpui::Hsla> {
        if line_text.as_bytes().get(ix) != Some(&b'\t') {
            return None;
        }
        let part = ix..ix + 1;
        let line_runs = super::element::runs_for_range(runs, run_offset, &part);
        let line_runs = if bg_segments.is_empty() {
            line_runs
        } else {
            super::element::split_runs_by_bg_segments(line_offset + part.start, &line_runs, bg_segments)
        };
        line_runs.first().and_then(|r| r.background_color)
    };
    let mut tab_has_bg = false;
    let mut lines: SmallVec<[InputLine; 1]> = SmallVec::new();
    for range in item.wrapped_lines().iter() {
        let mut fragments = Vec::new();
        let mut offset = range.start;
        let mut x = px(0.);
        for (h, gap) in hidden.iter().filter(|(h, _)| h.start < range.end && h.end > range.start) {
            let h = h.start.max(range.start)..h.end.min(range.end);
            if offset < h.start {
                let shaped = shape(offset..h.start, false, window);
                let width = shaped.width;
                fragments.push(InlineFragment { range: offset - range.start..h.start - range.start, x, width, text: Some(shaped), background: None });
                x += width;
            }
            // 이모지 조각은 이모지 글꼴로 잡은 모양을 그린다(줄 나눔은 이 요소를 나누지 않는다)
            if let Ok(k) = emoji_shapes.binary_search_by_key(&h.start, |(r, _)| r.start)
                && emoji_shapes[k].0 == h
            {
                let shaped = emoji_shapes[k].1.clone();
                fragments.push(InlineFragment { range: h.start - range.start..h.end - range.start, x, width: *gap, text: Some(shaped), background: None });
                x += *gap;
                offset = h.end;
                continue;
            }
            let background = if h.len() == 1 { tab_background(h.start) } else { None };
            tab_has_bg |= background.is_some();
            fragments.push(InlineFragment { range: h.start - range.start..h.end - range.start, x, width: *gap, text: None, background });
            x += *gap;
            offset = h.end;
        }
        if offset < range.end || fragments.is_empty() {
            let shaped = shape(offset..range.end, false, window);
            let width = shaped.width;
            fragments.push(InlineFragment { range: offset - range.start..range.end - range.start, x, width, text: Some(shaped), background: None });
        }
        lines.push(InputLine::inline(line_text[range.clone()].to_owned().into(), fragments));
    }
    let wrap_indent = if item.indent > 0 && lines.len() > 1 {
        let bytes = line_text.char_indices().nth(item.indent as usize).map_or(line_text.len(), |(ix, _)| ix);
        lines[0].x_for_index(bytes)
    } else {
        px(0.)
    };
    Some(LineLayout::new().inline_lines(lines).wrap_indent(wrap_indent).with_background(has_bg || tab_has_bg).with_whitespaces(whitespace))
}

/// lumiStudio 8차 E: 보이는 덧그림 칸 요소를 만들어 prepaint 한다(`element.rs`가 paint). `text_origin` = 글 0칸·0줄의 창 좌표
/// (스크롤 반영). 마우스는 받지 않는다(누르기는 그 줄로 — 캐럿이 범위 가장자리로 가 원문이 드러난다). 3단계: `with_click` 칸은
/// 창 자리를 기억해 두고(누르기는 inline_box_click.rs), 손가락 모양 마우스.
pub(crate) fn prepaint_inline_boxes<M: InputModeKind>(
    state: &gpui::Entity<InputBaseState<M>>,
    layout: &super::layout::LastLayout,
    text_origin: gpui::Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    use gpui::{InteractiveElement as _, IntoElement as _, ParentElement as _, Styled as _, prelude::FluentBuilder as _};
    let (renderer, boxes) = {
        let s = state.read(cx);
        let had_rects = !s.display_map.concealed.box_rects.is_empty();
        let boxes = s.display_map.concealed.effective_boxes.clone();
        match s.display_map.concealed.box_renderer.clone() {
            Some(r) if !boxes.is_empty() => (r, boxes),
            _ => {
                if had_rects {
                    state.update(cx, |s, _| s.display_map.concealed.box_rects = Rc::from([]));
                }
                return Vec::new();
            }
        }
    };
    let mut out = Vec::new();
    let mut rects: Vec<(InlineBox, gpui::Bounds<Pixels>)> = Vec::new();
    for (vi, line) in layout.lines.iter().enumerate() {
        let start = layout.visible_line_byte_offsets[vi];
        let end = start + line.len();
        let first = boxes.partition_point(|b| b.range.end <= start);
        for b in boxes[first..].iter().take_while(|b| b.range.start < end) {
            let Some(pos) = line.position_for_index(b.range.start - start, layout, false) else { continue };
            let row_h = line.row_height(layout.line_height);
            let size = gpui::size(b.width(), row_h);
            let Some(inner) = renderer(b, size, window, cx) else { continue };
            let origin = text_origin + point(pos.x, layout.line_top(vi) + pos.y);
            let id = b.id;
            if b.clickable {
                rects.push((b.clone(), gpui::Bounds::new(origin, size)));
            }
            let mut el = gpui::div()
                .debug_selector(move || format!("lumi-inline-box-{id}"))
                .w(size.width)
                .h(size.height)
                .overflow_hidden()
                .when(b.clickable, |d| d.cursor_pointer())
                .child(inner)
                .into_any_element();
            el.prepaint_as_root(origin, size.into(), window, cx);
            out.push(el);
        }
    }
    let rects: Rc<[(InlineBox, gpui::Bounds<Pixels>)]> = rects.into();
    if *rects != *state.read(cx).display_map.concealed.box_rects {
        state.update(cx, |s, _| s.display_map.concealed.box_rects = rects);
    }
    out
}

#[cfg(test)]
#[path = "inline_box_tests.rs"]
mod inline_box_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_drops_bad_ranges_and_merges() {
        let text = "**굵게** 글\n# 제목";
        // `**`=0..2, 8..10 · `# `=15..17. 3..4 는 '굵'(2..5) 가운데, 5..5 비어 있음, 12..16 은 줄을 넘음
        let r = normalize(text, vec![8..10, 0..2, 0..1, 3..4, 5..5, 12..16, 9..11, 15..17]);
        // 0..1 은 0..2 에, 9..11 은 8..10 에 합쳐진다
        assert_eq!(r, vec![0..2, 8..11, 15..17]);
        // 맞닿은 둘은 하나로
        assert_eq!(normalize("abcd", vec![0..1, 1..2]), vec![0..2]);
        // Rope 판도 같다
        let rope = super::super::Rope::from(text);
        assert_eq!(normalize_rope(&rope, vec![8..10, 0..2, 0..1, 3..4, 5..5, 12..16, 9..11, 15..17]), r);
        assert_eq!(normalize_rope(&super::super::Rope::from("ab\ncd"), vec![1..3, 3..4, 0..2]), vec![0..2, 3..4]);
    }

    #[test]
    fn adjust_shifts_after_and_drops_touched() {
        let rs: Rc<[Range<usize>]> = vec![0..2, 10..12, 20..22].into();
        // 5..5 에 3바이트 넣기: 뒤 둘이 3 밀린다
        assert_eq!(&*adjust_ranges(&rs, &(5..5), 3), &[0..2, 13..15, 23..25]);
        // 11..21 지우기: 닿은 둘은 버림
        assert_eq!(&*adjust_ranges(&rs, &(11..21), 0), &[0..2]);
        // 범위 바로 뒤(2..2) 넣기는 닿지 않음 — 뒤 범위만 민다
        assert_eq!(&*adjust_ranges(&rs, &(2..2), 1), &[0..2, 11..13, 21..23]);
        // 범위 맨 앞(10..10) 넣기도 닿지 않음 — 그 범위가 밀린다(랩 층과 같은 규칙)
        assert_eq!(&*adjust_ranges(&rs, &(10..10), 1), &[0..2, 11..13, 21..23]);
    }

    #[test]
    fn selection_lines_reveal() {
        let ranges = vec![0..2, 10..12, 20..22, 30..32];
        let line_of = |o: usize| o / 10;
        assert_eq!(without_lines(&ranges, line_of, &[(1, 2)]), vec![0..2, 30..32]);
        assert_eq!(without_lines(&ranges, line_of, &[(0, 0), (3, 3)]), vec![10..12, 20..22]);
        assert_eq!(without_lines(&ranges, line_of, &[]), ranges);
    }
}
