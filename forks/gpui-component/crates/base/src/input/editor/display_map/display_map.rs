// lumiStudio: 수정함 (2026-11-19) — 줄별 이어지는 행 들여쓰기(`set_hang_indents`, editor/continuation_rows.rs), 탭 위치 간격(`set_tab_size`, tab_stops.rs)
// lumiStudio: 수정함 (2026-11-04, MDStudio 9차 H) — 블록 글자 배율 줄의 소프트 줄 바꿈(`sync_line_scales`, row_heights.rs)
// lumiStudio: 수정함 (2026-11-04) — 편집기 블록·줄 끝 글을 갖고 편집마다 따라가게 한다(`blocks`·`line_end_texts`, blocks.rs·line_end_text.rs)
// lumiStudio: 수정함 (2026-11-04) — 표기 감추기 범위를 갖고 편집마다 따라가게 한다(`concealed`, conceal.rs)
// lumiStudio: 수정함 (2026-10-15) — 영역 지시어(`{$REGION}`) 접기: 편집 뒤 영역 갱신, 켜기/끄기
// lumiStudio: 수정함 (2026-10-15) — 줄 북마크를 갖고 편집마다 따라가게 한다(`bookmarks`)
// lumiStudio: 수정함 (2026-10-24) — 거터 줄 단추를 갖고 편집마다 따라가게 한다(`gutter_actions`)
// lumiStudio: 수정함 (2026-10-26) — 코드 렌즈를 갖고 편집마다 따라가게 한다(`code_lenses`), 투영 판(`projection_rev`)
// lumiStudio: 수정함 (2026-10-26) — 영역 지시어 꼴 고르기(`RegionMarkers`: SQL `-- region`·JS `// #region`)
/// DisplayMap: Public facade for Editor/Input display mapping.
///
/// This combines WrapMap and FoldMap to provide a unified API:
/// - BufferPoint ↔ DisplayPoint conversion
/// - Fold management (candidates, toggle, query)
/// - Automatic projection updates on text/layout changes
use std::ops::Range;

use gpui::{App, Font, Pixels};
use ropey::Rope;

use super::fold_map::FoldMap;
use super::folding::FoldRange;
use super::region::{RegionMarkers, lines_touch_directive, scan_regions_with};
pub use super::text_wrapper::WrappingIndent;
use super::text_wrapper::{LineItem, WrapDisplayPoint};
use super::wrap_map::WrapMap;
use super::{BufferPoint, DisplayPoint};
use crate::input::Point as TreeSitterPoint;
use crate::input::display_map::WrapPoint;
use crate::input::rope_ext::RopeExt as _;

/// DisplayMap is the main interface for Editor/Input coordinate mapping.
///
/// It manages the two-layer projection:
/// 1. Buffer → Wrap (soft-wrapping)
/// 2. Wrap → Display (folding)
///
/// Editor/Input only needs to work with BufferPoint and DisplayPoint.
pub struct DisplayMap {
    wrap_map: WrapMap,
    fold_map: FoldMap,
    /// lumiStudio: `{$REGION}` 영역 접기를 켰는가.
    region_folding: bool,
    /// lumiStudio: 볼 영역 지시어 꼴.
    region_markers: RegionMarkers,
    /// lumiStudio: [`Self::adjust_folds_for_edit`]와 [`Self::on_text_changed`] 사이에 넘기는 편집 정보.
    region_edit: Option<RegionEdit>,
    /// lumiStudio: 줄 북마크(편집을 따라간다, [`crate::input::LineBookmark`]).
    pub(crate) bookmarks: crate::input::bookmarks::Bookmarks,
    /// lumiStudio: 거터 줄 단추(편집을 따라간다, [`crate::input::GutterAction`]).
    pub(crate) gutter_actions: crate::input::gutter_actions::GutterActions,
    /// lumiStudio: 코드 렌즈(닻 줄 위에 끼우는 줄, 편집을 따라간다, [`crate::input::CodeLens`]).
    pub(crate) code_lenses: crate::input::code_lens::CodeLenses,
    /// lumiStudio: 투영(랩·접기)이 바뀔 때마다 오르는 판. 렌즈 닻 행 기억을 무르는 데 쓴다.
    projection_rev: u64,
    /// lumiStudio: 마지막으로 받은 글꼴(같으면 `set_font`가 판을 올리지 않는다 — prepaint 가 매 프레임 부른다).
    font_key: (Font, Pixels),
    /// lumiStudio: 표기 감추기(표시만 하는 폭 0 범위, 편집을 따라간다, conceal.rs).
    pub(crate) concealed: crate::input::conceal::Concealed,
    /// lumiStudio: 편집기 블록(덧그림·줄 아래 빈 칸, 편집을 따라간다, blocks.rs).
    pub(crate) blocks: crate::input::blocks::Blocks,
    /// lumiStudio: 줄 끝 글(블레임 등, 편집을 따라간다, line_end_text.rs).
    pub(crate) line_end_texts: crate::input::line_end_text::LineEndTexts,
}

/// lumiStudio: 영역을 다시 스캔할지 정하는 편집 정보.
#[derive(Clone, Copy)]
struct RegionEdit {
    start_line: usize,
    new_lines: usize,
    /// 편집 전 줄들에 `{$`가 있었다.
    touched: bool,
}

impl DisplayMap {
    pub fn new(font: Font, font_size: Pixels, wrap_width: Option<Pixels>) -> Self {
        Self {
            font_key: (font.clone(), font_size),
            wrap_map: WrapMap::new(font, font_size, wrap_width),
            fold_map: FoldMap::new(),
            region_folding: false,
            region_markers: RegionMarkers::Delphi,
            region_edit: None,
            bookmarks: Default::default(),
            gutter_actions: Default::default(),
            code_lenses: Default::default(),
            projection_rev: 0,
            concealed: Default::default(),
            blocks: Default::default(),
            line_end_texts: Default::default(),
        }
    }

    // ==================== Core Coordinate Mapping ====================

    /// Convert buffer position to display position
    pub fn buffer_pos_to_display_pos(&self, pos: BufferPoint) -> DisplayPoint {
        // Buffer → Wrap
        let wrap_pos = self.wrap_map.buffer_pos_to_wrap_pos(pos);

        // Wrap → Display
        if let Some(display_row) = self.fold_map.wrap_row_to_display_row(wrap_pos.row) {
            DisplayPoint::new(display_row, wrap_pos.col)
        } else {
            // Cursor is in a folded region, find nearest visible row
            let display_row = self.fold_map.nearest_visible_display_row(wrap_pos.row);
            DisplayPoint::new(display_row, 0) // Column 0 at fold boundary
        }
    }

    /// Convert display position to buffer position
    pub fn display_pos_to_buffer_pos(&self, pos: DisplayPoint) -> BufferPoint {
        // Display → Wrap
        let wrap_row = self.fold_map.display_row_to_wrap_row(pos.row).unwrap_or(0);

        // Wrap → Buffer
        let wrap_pos = WrapPoint::new(wrap_row, pos.col);
        self.wrap_map.wrap_pos_to_buffer_pos(wrap_pos)
    }

    /// Get total number of visible display rows
    #[inline]
    pub fn display_row_count(&self) -> usize {
        self.fold_map.display_row_count()
    }

    /// Get the buffer line for a given display row
    pub fn display_row_to_buffer_line(&self, display_row: usize) -> usize {
        // Display → Wrap
        let wrap_row = self
            .fold_map
            .display_row_to_wrap_row(display_row)
            .unwrap_or(0);

        // Wrap → Buffer line
        self.wrap_map.wrap_row_to_buffer_line(wrap_row)
    }

    /// Get the display row range for a buffer line: [start, end)
    /// Returns None if the buffer line is completely hidden
    pub fn buffer_line_to_display_row_range(&self, line: usize) -> Option<Range<usize>> {
        // Buffer line → Wrap row range
        let wrap_row_range = self.wrap_map.buffer_line_to_wrap_row_range(line);

        // Find first and last visible display rows in this range
        let mut first_display_row = None;
        let mut last_display_row = None;

        for wrap_row in wrap_row_range {
            if let Some(display_row) = self.fold_map.wrap_row_to_display_row(wrap_row) {
                if first_display_row.is_none() {
                    first_display_row = Some(display_row);
                }
                last_display_row = Some(display_row);
            }
        }

        if let (Some(start), Some(end)) = (first_display_row, last_display_row) {
            Some(start..end + 1)
        } else {
            None // Completely folded
        }
    }

    /// Check if a buffer line is completely hidden
    #[inline]
    pub fn is_buffer_line_hidden(&self, line: usize) -> bool {
        self.buffer_line_to_display_row_range(line).is_none()
    }

    /// First display row of a buffer line. If the line is fully folded, returns the
    /// nearest visible display row.
    pub fn buffer_line_to_display_row(&self, line: usize) -> usize {
        match self.buffer_line_to_display_row_range(line) {
            Some(range) => range.start,
            None => {
                let wrap_row = self.wrap_map.buffer_line_to_first_wrap_row(line);
                self.fold_map.nearest_visible_display_row(wrap_row)
            }
        }
    }

    /// Set fold candidates (from tree-sitter/LSP)
    pub fn set_fold_candidates(&mut self, candidates: Vec<FoldRange>) {
        self.fold_map.set_candidates(candidates);
        self.rebuild_fold_projection();
    }

    /// Set a fold at the given start_line (must be in candidates)
    pub fn set_folded(&mut self, start_line: usize, folded: bool) {
        self.fold_map.set_folded(start_line, folded);
        self.rebuild_fold_projection();
    }

    /// Toggle fold at the given start_line
    pub fn toggle_fold(&mut self, start_line: usize) {
        self.fold_map.toggle_fold(start_line);
        self.rebuild_fold_projection();
    }

    /// Check if a line is currently folded
    #[inline]
    pub fn is_folded_at(&self, start_line: usize) -> bool {
        self.fold_map.is_folded_at(start_line)
    }

    /// Check if a line is a fold candidate
    #[inline]
    pub fn is_fold_candidate(&self, start_line: usize) -> bool {
        self.fold_map.is_fold_candidate(start_line)
    }

    /// Get all currently folded ranges
    #[inline]
    pub fn folded_ranges(&self) -> &[FoldRange] {
        self.fold_map.folded_ranges()
    }

    /// Clear all folds
    pub fn clear_folds(&mut self) {
        self.fold_map.clear_folds();
        self.rebuild_fold_projection();
    }

    // ==================== lumiStudio: 영역 지시어 접기 ====================

    /// 영역 지시어(`{$REGION}` … `{$ENDREGION}`) 접기를 켜거나 끈다. 켜면 `text`를 바로 스캔한다.
    pub fn set_region_folding(&mut self, enabled: bool, text: &Rope) {
        self.region_folding = enabled;
        self.region_edit = None;
        self.rescan_regions(text);
    }

    /// 영역 지시어 접기가 켜져 있는가.
    #[inline]
    pub fn region_folding(&self) -> bool {
        self.region_folding
    }

    /// 볼 영역 지시어 꼴을 바꾸고 `text`를 다시 스캔한다.
    pub fn set_region_markers(&mut self, markers: RegionMarkers, text: &Rope) {
        self.region_markers = markers;
        self.region_edit = None;
        self.rescan_regions(text);
    }

    /// 볼 영역 지시어 꼴.
    #[inline]
    pub fn region_markers(&self) -> RegionMarkers {
        self.region_markers
    }

    /// 영역을 처음부터 다시 찾는다(꺼져 있으면 비운다).
    pub fn rescan_regions(&mut self, text: &Rope) {
        let regions = if self.region_folding {
            scan_regions_with(text, self.region_markers)
                .into_iter()
                .map(|r| r.range)
                .collect()
        } else {
            Vec::new()
        };
        self.fold_map.set_regions(regions);
        self.rebuild_fold_projection();
    }

    /// 지금 영역 후보(시작 줄 순서).
    #[inline]
    pub fn region_ranges(&self) -> &[FoldRange] {
        self.fold_map.regions()
    }

    // ==================== Text and Layout Updates ====================

    /// Adjust folds and candidates for a text edit before updating the wrap map.
    ///
    /// Must be called with the OLD text (before replacement) and the edit range/new_text
    /// so we can compute which old lines were affected.
    pub fn adjust_folds_for_edit(&mut self, old_text: &Rope, range: &Range<usize>, new_text: &str) {
        // lumiStudio: 북마크도 같은 편집 정보로 따라간다(접기와 무관).
        self.bookmarks.adjust_for_edit(old_text, range, new_text);
        // lumiStudio: 거터 줄 단추도 같은 규칙으로 따라간다.
        self.gutter_actions.adjust_for_edit(old_text, range, new_text);
        // lumiStudio: 코드 렌즈도 같은 규칙으로 따라간다.
        self.code_lenses.adjust_for_edit(old_text, range, new_text);
        // lumiStudio: 블록·줄 끝 글도 같은 규칙으로 따라간다.
        self.blocks.adjust_for_edit(old_text, range, new_text);
        self.line_end_texts.adjust_for_edit(old_text, range, new_text);
        // lumiStudio: 영역은 구문 후보가 없어도 따라간다.
        if self.region_folding {
            let edit_start_line = old_text.offset_to_point(range.start).row;
            let edit_end_line = old_text.offset_to_point(range.end.min(old_text.len())).row;
            let new_lines = new_text.bytes().filter(|b| *b == b'\n').count();
            let line_delta = new_lines as isize - (edit_end_line - edit_start_line) as isize;
            let touched = lines_touch_directive(
                old_text,
                edit_start_line,
                edit_end_line,
                self.region_markers,
            );
            if !touched {
                self.fold_map.shift_regions_for_edit(edit_end_line, line_delta);
            }
            self.region_edit = Some(RegionEdit {
                start_line: edit_start_line,
                new_lines,
                touched,
            });
        }

        if self.fold_map.folded_ranges().is_empty() && self.fold_map.fold_candidates().is_empty() {
            return;
        }

        let edit_start_line = old_text.offset_to_point(range.start).row;
        let edit_end_line = old_text.offset_to_point(range.end.min(old_text.len())).row;

        let old_lines_in_range = edit_end_line.saturating_sub(edit_start_line);
        let new_lines_in_range = new_text.chars().filter(|c| *c == '\n').count();
        let line_delta = new_lines_in_range as isize - old_lines_in_range as isize;

        self.fold_map
            .adjust_folds_for_edit(edit_start_line, edit_end_line, line_delta);
    }

    /// Incrementally update fold candidates after a text edit.
    ///
    /// Extracts new fold candidates only within the edited byte range
    /// and merges them with existing (already adjusted) candidates.
    pub fn update_fold_candidates_for_edit(
        &mut self,
        extract_fold_ranges: impl FnOnce(Range<usize>, &Rope) -> Vec<FoldRange>,
        edit_byte_range: Range<usize>,
        new_text: &Rope,
    ) {
        let new_start_line = new_text.offset_to_point(edit_byte_range.start).row;
        let new_end_line = new_text
            .offset_to_point(edit_byte_range.end.min(new_text.len()))
            .row;

        let new_candidates = extract_fold_ranges(edit_byte_range, new_text);
        self.fold_map
            .merge_candidates_for_edit(new_start_line, new_end_line, new_candidates);
    }

    /// Update text (incremental or full)
    pub fn on_text_changed(
        &mut self,
        changed_text: &Rope,
        range: &Range<usize>,
        new_text: &Rope,
        cx: &mut App,
    ) {
        // lumiStudio 9차 H: 블록은 이미 편집을 따라 옮겨졌다(adjust_folds_for_edit) — 줄 배율 표도 그 자리로(row_heights.rs)
        if self.has_blocks() {
            let scales = self.line_scales_from_blocks();
            self.wrap_map.replace_line_scales(scales);
        }
        self.wrap_map
            .on_text_changed(changed_text, range, new_text, cx);
        // lumiStudio: 감춘 범위가 편집을 따라간다(conceal.rs).
        self.concealed.adjust(range, new_text.len());
        // lumiStudio: 지시어 줄을 건드린 편집(편집 전 줄들 또는 편집 뒤 줄들에 `{$`)이면 영역을 다시 찾는다.
        if let Some(edit) = self.region_edit.take()
            && self.region_folding
        {
            let touched = edit.touched
                || lines_touch_directive(
                    changed_text,
                    edit.start_line,
                    edit.start_line + edit.new_lines,
                    self.region_markers,
                );
            if touched {
                self.fold_map.set_regions(
                    scan_regions_with(changed_text, self.region_markers)
                        .into_iter()
                        .map(|r| r.range)
                        .collect(),
                );
            }
        }
        self.rebuild_fold_projection();
    }

    /// Update layout parameters (wrap width or font)
    pub(crate) fn set_inline_metrics(
        &mut self,
        metrics: std::rc::Rc<[(std::ops::Range<usize>, Pixels)]>,
        cx: &mut App,
    ) {
        self.wrap_map.set_inline_metrics(metrics, cx);
        self.rebuild_fold_projection();
    }

    /// lumiStudio 9차 H: 블록 글자 배율을 소프트 줄 바꿈에 반영한다(배율이 달라진 줄만 다시 끊는다).
    pub(crate) fn sync_line_scales(&mut self, cx: &mut App) {
        let scales = self.line_scales_from_blocks();
        if self.wrap_map.set_line_scales(scales, cx) {
            self.rebuild_fold_projection();
        }
    }

    pub fn on_layout_changed(&mut self, wrap_width: Option<Pixels>, cx: &mut App) {
        self.wrap_map.on_layout_changed(wrap_width, cx);
        self.rebuild_fold_projection();
    }

    /// Set the wrapping indent for continuation lines.
    pub fn set_wrapping_indent(&mut self, wrapping_indent: WrappingIndent, cx: &mut App) {
        self.wrap_map.set_wrapping_indent(wrapping_indent, cx);
        self.rebuild_fold_projection();
    }

    /// lumiStudio (2026-11-19): 앱이 정한 줄별 이어지는 행 들여쓰기(editor/continuation_rows.rs).
    pub(crate) fn set_hang_indents(&mut self, ranges: Vec<Range<usize>>, cx: &mut App) -> bool {
        let changed = self.wrap_map.set_hang_indents(ranges, cx);
        if changed {
            self.rebuild_fold_projection();
        }
        changed
    }

    /// lumiStudio (2026-11-19): 탭 위치 간격(공백 칸 수) — 탭은 다음 탭 위치까지 폭(tab_stops.rs). prepaint 가 매 프레임 부른다.
    pub(crate) fn set_tab_size(&mut self, tab_size: usize, cx: &mut App) {
        if self.wrap_map.set_tab_size(tab_size, cx) {
            self.rebuild_fold_projection();
        }
    }

    /// Set font parameters
    pub fn set_font(&mut self, font: Font, font_size: Pixels, cx: &mut App) {
        // lumiStudio: 글꼴이 같으면 랩이 그대로라(TextWrapper::set_font 도 그냥 돌아간다) 투영 판을 올리지 않는다.
        let same = self.font_key.0 == font && self.font_key.1 == font_size;
        self.font_key = (font.clone(), font_size);
        self.wrap_map.set_font(font, font_size, cx);
        if same {
            self.rebuild_fold_projection_keep_rev();
        } else {
            self.rebuild_fold_projection();
        }
    }

    /// Ensure text is prepared (initializes wrapper if needed)
    pub fn ensure_text_prepared(&mut self, text: &Rope, cx: &mut App) {
        let did_initialize = self.wrap_map.ensure_text_prepared(text, cx);
        if did_initialize {
            self.rebuild_fold_projection();
        }
    }

    /// Initialize with text
    pub fn set_text(&mut self, text: &Rope, cx: &mut App) {
        self.wrap_map.set_text(text, cx);
        self.rebuild_fold_projection();
    }

    // ==================== Internal Helpers ====================

    /// Rebuild fold projection after wrap_map or fold state changes
    /// Only rebuilds if there are actually folded ranges
    fn rebuild_fold_projection(&mut self) {
        // lumiStudio: 렌즈 닻 행 기억을 무른다.
        self.projection_rev = self.projection_rev.wrapping_add(1);
        self.rebuild_fold_projection_keep_rev();
    }

    /// lumiStudio: 투영 판을 그대로 두고 다시 만든다(입력이 바뀌지 않았을 때).
    fn rebuild_fold_projection_keep_rev(&mut self) {
        if !self.fold_map.folded_ranges().is_empty() {
            self.fold_map.rebuild(&self.wrap_map);
        } else {
            // No active folds: identity mapping (wrap_row == display_row).
            // Just update cached count so query methods work without Vec allocation.
            self.fold_map
                .mark_dirty_with_wrap_count(self.wrap_map.wrap_row_count());
        }
    }

    /// lumiStudio: 투영 판(랩·접기·글이 바뀔 때마다 오른다).
    #[inline]
    pub(crate) fn projection_rev(&self) -> u64 {
        self.projection_rev
    }

    // ==================== Wrap Display Point Operations ====================

    /// Convert byte offset to wrap display point (with soft wrap info).
    #[inline]
    pub(crate) fn offset_to_wrap_display_point(&self, offset: usize) -> WrapDisplayPoint {
        self.wrap_map.wrapper().offset_to_display_point(offset)
    }

    /// Like [`Self::offset_to_wrap_display_point`], but honours the caret's line-end affinity so
    /// an offset on a soft wrap boundary resolves to the row the caret is drawn on.
    #[inline]
    pub(crate) fn offset_to_wrap_display_point_with_affinity(
        &self,
        offset: usize,
        line_end_affinity: bool,
    ) -> WrapDisplayPoint {
        self.wrap_map
            .wrapper()
            .offset_to_display_point_with_affinity(offset, line_end_affinity)
    }

    /// Convert wrap display point to byte offset.
    #[inline]
    pub(crate) fn wrap_display_point_to_offset(&self, point: WrapDisplayPoint) -> usize {
        self.wrap_map.wrapper().display_point_to_offset(point)
    }

    /// Convert wrap display point to TreeSitterPoint (buffer line/col).
    #[inline]
    pub(crate) fn wrap_display_point_to_point(&self, point: WrapDisplayPoint) -> TreeSitterPoint {
        self.wrap_map.wrapper().display_point_to_point(point)
    }

    /// Convert a wrap row to a display row (skipping folded rows).
    /// Returns None if the wrap row is folded.
    #[inline]
    pub fn wrap_row_to_display_row(&self, wrap_row: usize) -> Option<usize> {
        self.fold_map.wrap_row_to_display_row(wrap_row)
    }

    /// Find the nearest visible display row for a given wrap row.
    #[inline]
    pub fn nearest_visible_display_row(&self, wrap_row: usize) -> usize {
        self.fold_map.nearest_visible_display_row(wrap_row)
    }

    /// Convert a display row to a wrap row.
    #[inline]
    pub fn display_row_to_wrap_row(&self, display_row: usize) -> Option<usize> {
        self.fold_map.display_row_to_wrap_row(display_row)
    }

    pub(crate) fn display_row_column_to_offset(&self, display_row: usize, column: usize) -> usize {
        let wrap_row = self
            .fold_map
            .display_row_to_wrap_row(display_row)
            .unwrap_or(0);
        self.wrap_map
            .wrapper()
            .display_point_to_offset(WrapDisplayPoint::new(wrap_row, 0, column))
    }

    /// Get the longest row index (by byte length).
    #[inline]
    pub(crate) fn longest_row(&self) -> usize {
        self.wrap_map.wrapper().longest_row()
    }

    // ==================== Access Methods ====================

    /// Get the line item by buffer row index.
    #[inline]
    pub(crate) fn line(&self, row: usize) -> Option<std::borrow::Cow<'_, LineItem>> {
        self.wrap_map.line(row)
    }

    /// Get the rope text
    #[inline]
    pub fn text(&self) -> &Rope {
        self.wrap_map.text()
    }

    /// Calculate how many wrap rows of a buffer line are visible (not folded)
    #[inline]
    pub fn visible_wrap_row_count_for_buffer_line(&self, line: usize) -> usize {
        self.wrap_map
            .visible_wrap_row_count_for_line(line, &self.fold_map)
    }

    /// Get the wrap row count (before folding)
    #[inline]
    pub fn wrap_row_count(&self) -> usize {
        self.wrap_map.wrap_row_count()
    }

    /// Get the buffer line count (logical lines)
    #[inline]
    pub fn buffer_line_count(&self) -> usize {
        self.wrap_map.buffer_line_count()
    }
}
