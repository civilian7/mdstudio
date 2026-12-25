// lumiStudio: 새 파일 (2026-11-04) — 글 영역 기하 읽기(거터 폭·글자 칸 폭·가로 스크롤·캐럿/선택 x): 앱 눈금자가 쓴다
//! Text-area geometry for drawing next to the editor (an app column ruler).
//!
//! [`InputBaseState::text_geometry`] reports where the text column 0 sits in
//! window coordinates, the gutter (line number area) width, the width of one
//! character cell (a space in the editor font — exact for monospace fonts), the
//! horizontal scroll offset, and the x of the active caret and of the active
//! selection's two ends. Everything comes from the last painted frame, so a
//! view painted *after* the editor in the same frame reads this frame's values.
use gpui::{Bounds, Pixels, px};
use ropey::LineType;

use super::{InputBaseState, InputModeKind, column_select::visual_width};

/// Geometry of the editor's text area from the last paint. See
/// [`InputBaseState::text_geometry`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextGeometry {
    /// The visible editor text box (window coordinates, without scroll, without paddings).
    pub viewport: Bounds<Pixels>,
    /// Width of the gutter (line numbers, fold icons, marks) inside `viewport`.
    pub gutter_width: Pixels,
    /// Window x of the right edge of the gutter: text never paints left of this.
    pub gutter_right: Pixels,
    /// Window x of text column 0 (scroll applied: goes left when scrolled right).
    pub text_left: Pixels,
    /// Horizontal scroll offset (0 or negative).
    pub scroll_x: Pixels,
    /// Width of one character cell (a space in the editor font).
    pub cell_width: Pixels,
    /// Laid-out line height.
    pub line_height: Pixels,
    /// Window x of the active caret.
    pub caret_x: Pixels,
    /// Window x of the active selection's start and end (`None` without a selection).
    pub selection_x: Option<(Pixels, Pixels)>,
}

impl<M: InputModeKind> InputBaseState<M> {
    /// Text-area geometry from the last paint, `None` before the first paint.
    ///
    /// Caret and selection x come from the laid-out line when the offset is on a
    /// visible line (exact, wrap-aware); otherwise from the column in display
    /// cells (wide characters 2, tabs to the next stop) times `cell_width`.
    pub fn text_geometry(&self) -> Option<TextGeometry> {
        let layout = self.last_layout.as_ref()?;
        let bounds = self.last_bounds?;
        let viewport = self.input_bounds;
        let gutter_width = layout.line_number_width;
        let text_left = bounds.origin.x + gutter_width;
        let cell_width = if layout.space_width > px(0.) { layout.space_width } else { px(1.) };
        let x_of = |offset: usize| -> Pixels {
            let (_, _, pos) = self.line_and_position_for_offset(offset);
            match pos {
                Some(p) => bounds.origin.x + p.x,
                None => text_left + cell_width * self.cell_column(offset) as f32,
            }
        };
        let caret_x = x_of(self.cursor().min(self.text.len()));
        let range = self.selected_range();
        let selection_x = (range.start != range.end).then(|| {
            let len = self.text.len();
            (x_of(range.start.min(len)), x_of(range.end.min(len)))
        });
        Some(TextGeometry {
            viewport,
            gutter_width,
            gutter_right: viewport.origin.x + gutter_width,
            text_left,
            scroll_x: self.scroll_handle.offset().x,
            cell_width,
            line_height: layout.line_height,
            caret_x,
            selection_x,
        })
    }

    /// Column of `offset` in display cells on its buffer line (capped scan).
    fn cell_column(&self, offset: usize) -> usize {
        let line = self.text.byte_to_line_idx(offset, LineType::LF);
        let start = self.text.line_to_byte_idx(line, LineType::LF);
        if offset - start > crate::input::CELL_SCAN_LIMIT {
            // 아주 긴 줄: 칸 대신 바이트 수(어림)
            return offset - start;
        }
        let prefix = self.text.slice(start..offset).to_string();
        visual_width(&prefix, self.mode.tab_size().tab_size.max(1))
    }
}
