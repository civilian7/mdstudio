// lumiStudio: 수정함 (2026-10-26) — 보이는 줄 위쪽 y 표(`line_tops`)와 렌즈 줄(`lens_rows`), 코드 렌즈(docs/37)
// lumiStudio: 수정함 (2026-11-04) — 줄 위 끼운 줄이 여럿(편집기 블록 빈 칸 + 렌즈 줄, blocks.rs)
// lumiStudio: 수정함 (2026-11-04, MDStudio 8차 E) — 줄마다 다른 높이: 줄 위쪽 y 를 화소 누적 표에서(`build_line_tops_from`, row_heights.rs)
use std::{ops::Range, rc::Rc};

use gpui::{Bounds, Half, Pixels, ShapedLine, TextAlign, px};

use super::{WrappingIndent, display_map::LineLayout};

#[derive(Clone, Default)]
pub(crate) struct WhitespaceIndicators {
    pub(crate) space: ShapedLine,
    pub(crate) tab: ShapedLine,
}

#[derive(Clone)]
pub(crate) struct LastLayout {
    pub(super) visible_range: Range<usize>,
    pub(super) visible_buffer_lines: Vec<usize>,
    pub(super) visible_line_byte_offsets: Vec<usize>,
    pub(super) visible_top: Pixels,
    pub(super) visible_range_offset: Range<usize>,
    pub(super) lines: Rc<Vec<LineLayout>>,
    pub(super) line_height: Pixels,
    pub(super) wrap_width: Option<Pixels>,
    pub(super) wrapping_indent: WrappingIndent,
    pub(super) line_number_width: Pixels,
    /// Width of one space in the editor font.
    ///
    /// Past the end of a line there are no glyphs to hit-test against, so this is the
    /// step used to measure how far past the end a pointer sits.
    pub(super) space_width: Pixels,
    pub(super) cursor_bounds: Option<Bounds<Pixels>>,
    pub(super) text_align: TextAlign,
    pub(super) content_width: Pixels,
    /// lumiStudio: 보이는 줄마다 첫 행의 위쪽 y(글 영역 기준, 스크롤 반영 전). 코드 렌즈 줄만큼 내려간다.
    /// 비어 있으면 [`Self::line_top`]이 예전처럼 차례로 더한다.
    pub(super) line_tops: Rc<Vec<Pixels>>,
    /// lumiStudio: 보이는 렌즈 줄(닻 줄의 보이는 줄 번호 `vi`, 렌즈 줄 위쪽 y).
    pub(super) lens_rows: Rc<Vec<(usize, Pixels)>>,
}

impl LastLayout {
    pub(crate) fn line(&self, row: usize) -> Option<&LineLayout> {
        let pos = self.visible_buffer_lines.binary_search(&row).ok()?;
        self.lines.get(pos)
    }

    /// lumiStudio: 보이는 줄 `vi`의 위쪽 y(글 영역 기준, 스크롤 반영 전). 코드 렌즈 줄을 셈한다.
    pub(crate) fn line_top(&self, vi: usize) -> Pixels {
        if let Some(top) = self.line_tops.get(vi) {
            return *top;
        }
        self.visible_top
            + self.lines.iter().take(vi).map(|l| l.wrapped_lines.len() as f32 * self.line_height).fold(px(0.), |a, b| a + b)
    }

    /// lumiStudio: 줄 위쪽 y 표를 만든다: 첫 줄은 `visible_top`, 다음 줄은 앞 줄 높이 + (그 줄 위 렌즈 줄이면 한 줄).
    /// 렌즈가 없으면 예전 누적과 같은 값이다.
    /// lumiStudio: `gap_rows(줄)` = 그 줄 위에 끼운 줄 수(앞 블록 빈 칸 + 렌즈 줄 — 렌즈 줄은 늘 줄 바로 위).
    pub(super) fn build_line_tops(&mut self, has_lens: impl Fn(usize) -> bool, gap_rows: impl Fn(usize) -> usize) {
        let mut tops = Vec::with_capacity(self.lines.len());
        let mut lens_rows = Vec::new();
        let mut y = self.visible_top;
        for (vi, (line, &buffer_line)) in self.lines.iter().zip(self.visible_buffer_lines.iter()).enumerate() {
            if vi > 0 {
                y += self.line_height * gap_rows(buffer_line);
            }
            if has_lens(buffer_line) {
                lens_rows.push((vi, y - self.line_height));
            }
            tops.push(y);
            y += line.wrapped_lines.len() as f32 * line.row_height(self.line_height);
        }
        self.line_tops = Rc::new(tops);
        self.lens_rows = Rc::new(lens_rows);
    }

    /// lumiStudio 8차 E: 줄 위쪽 y 표를 표시 지도의 화소 누적 높이(`top_of(버퍼 줄)`)로 만든다(줄마다 높이가 다를 때).
    /// 렌즈 줄은 늘 줄 바로 위 한 줄이다.
    pub(super) fn build_line_tops_from(&mut self, has_lens: impl Fn(usize) -> bool, top_of: impl Fn(usize) -> Pixels) {
        let mut tops = Vec::with_capacity(self.lines.len());
        let mut lens_rows = Vec::new();
        for (vi, &buffer_line) in self.visible_buffer_lines.iter().enumerate().take(self.lines.len()) {
            let y = top_of(buffer_line);
            if has_lens(buffer_line) {
                lens_rows.push((vi, y - self.line_height));
            }
            tops.push(y);
        }
        self.line_tops = Rc::new(tops);
        self.lens_rows = Rc::new(lens_rows);
    }

    /// lumiStudio 8차 E: 보이는 줄 `vi`의 행 하나 높이(글자 배율 반영).
    pub(crate) fn row_height_of(&self, vi: usize) -> Pixels {
        self.lines.get(vi).map_or(self.line_height, |l| l.row_height(self.line_height))
    }

    pub(super) fn alignment_offset(&self, line_width: Pixels) -> Pixels {
        match self.text_align {
            TextAlign::Left => px(0.),
            TextAlign::Center => (self.content_width - line_width).half().max(px(0.)),
            TextAlign::Right => (self.content_width - line_width).max(px(0.)),
        }
    }
}
