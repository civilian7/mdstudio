// lumiStudio: 새 파일 (2026-11-04, MDStudio 8차 E) — 줄마다 다른 높이: 화소(줄 높이 단위 소수) 누적 높이 표
// lumiStudio: 수정함 (2026-11-10) — 좁은 줄(`Blocks::tight`): 행 높이만 줄인다(글자 크기 그대로, 괘선 줄)
// lumiStudio: 수정함 (2026-11-04, MDStudio 9차 H) — 배율 줄 소프트 줄 바꿈(`line_scales_from_blocks`)·미니맵·진단 눈금·IME 높이
// lumiStudio: 수정함 (2026-11-19) — 블록 전체 높이(`block_extra_below`: 덮는 줄이 접힌 만큼 빈 칸을 줄인다), 늘 덮은 블록 줄은 끊지 않음(`NO_WRAP_SCALE`)
//! 줄마다 다른 높이.
//!
//! 7차 D 까지 편집기 세로 좌표는 "표시 행은 모두 `line_height` 하나 + 끼운 줄(렌즈 줄·블록 빈 칸)도 한 줄 단위"였다
//! (`RowGaps`, blocks.rs). 이 파일은 그 위에 **소수 높이** 한 겹을 더한다:
//!
//! - **글자 배율**(`EditorBlock::text_scale`): 덮는 줄의 표시 행마다 행 높이 = `line_height × 배율`. 배치(element.rs
//!   `layout_lines`)도 그 줄을 `글자 크기 × 배율`로 모양 잡아(`LineLayout::row_scale`) 캐럿 x·선택·IME 자리·마우스 맞힘이
//!   큰 글씨와 맞는다(캐럿이 그 줄에 있어도).
//! - **소수 빈 칸**(`EditorBlock::extra_below`): 마지막 덮는 줄 아래 빈 칸에 반 줄·그림 높이만큼을 더한다.
//!
//! 세로 위치는 **줄 높이 단위 실수**로 센다: `y(표시 행 r) = line_height × (시각 행(r) + 앞 행들의 소수 높이 합)`.
//! 시각 행(정수, 렌즈 줄 + 블록 빈 칸 줄)은 그대로라 코드 렌즈·미니맵·눈금은 예전 값을 쓴다. 소수 높이가 하나도 없으면
//! 이 표는 비고 모든 함수가 예전 값과 같다(SQLStudio 편집기는 이 길을 밟지 않는다).
//!
//! 위치 → 행은 표시 행 위의 이분 탐색(단조 함수 `y`) — O(log n · log k).
//!
//! (9차 H) 소프트 줄 바꿈: 배율 줄은 표시 지도가 `너비 ÷ 배율`로 끊는다(`TextWrapper::line_scales` — 글자 폭이 배율에 비례하니
//! 기본 크기로 잰 끊기가 큰 글씨 화면 폭과 같다). 블록을 바꿀 때(`set_blocks`) 배율이 달라진 줄만 다시 끊고, 편집 때는 옮겨진
//! 블록 자리로 표만 바꾼다(옮겨진 줄의 끊기는 그대로 맞다).

use std::rc::Rc;

use gpui::Pixels;

use super::RopeExt as _;

/// lumiStudio (2026-11-19): 줄 배율 표(`line_scales_from_blocks` → `TextWrapper::line_scales`)에서 "이 줄은 소프트 줄 바꿈하지 않는다"
/// 표시(배율 0 은 실제 배율로 쓰이지 않는다 — 글자 배율은 0.5~4).
pub(crate) const NO_WRAP_SCALE: f32 = 0.;

/// 표시 행별 소수 높이(줄 높이 단위): `taller` = 그 행 자체가 더 높은 양(글자 배율 − 1), `after` = 그 행 아래 빈 칸.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct FracRows {
    rows: Vec<usize>,
    taller: Vec<f32>,
    /// `cum[k]` = `rows[..k]`의 (taller + after) 합.
    cum: Vec<f32>,
}

impl FracRows {
    /// (표시 행, 더 높은 양, 아래 빈 칸) 모음(순서 무관, 같은 행은 더함, 0 은 버림).
    pub(crate) fn new(mut items: Vec<(usize, f32, f32)>) -> Self {
        items.retain(|(_, t, a)| *t != 0. || *a != 0.);
        items.sort_by_key(|(r, _, _)| *r);
        let mut rows: Vec<usize> = Vec::with_capacity(items.len());
        let mut taller: Vec<f32> = Vec::with_capacity(items.len());
        let mut sums: Vec<f32> = Vec::with_capacity(items.len());
        for (r, t, a) in items {
            if rows.last() == Some(&r) {
                *taller.last_mut().unwrap() += t;
                *sums.last_mut().unwrap() += t + a;
            } else {
                rows.push(r);
                taller.push(t);
                sums.push(t + a);
            }
        }
        let mut cum = Vec::with_capacity(sums.len() + 1);
        cum.push(0.);
        for s in &sums {
            cum.push(cum.last().unwrap() + s);
        }
        Self { rows, taller, cum }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// 모든 소수 높이 합.
    pub(crate) fn total(&self) -> f32 {
        *self.cum.last().unwrap_or(&0.)
    }

    /// `row`보다 앞 행들의 소수 높이 합.
    pub(crate) fn before(&self, row: usize) -> f32 {
        self.cum[self.rows.partition_point(|&r| r < row)]
    }

    /// `row` 자체가 더 높은 양(글자 배율 − 1).
    pub(crate) fn taller_at(&self, row: usize) -> f32 {
        self.rows.binary_search(&row).map_or(0., |k| self.taller[k])
    }
}

/// 좁은 줄 범위를 첫 줄 순서로 맞춘다: 빈 범위·배율 1 이상·앞 범위와 겹치는 것은 버리고 배율은 0.5~1 로 자른다.
pub(crate) fn normalize_tight(mut lines: Vec<(std::ops::Range<usize>, f32)>) -> Vec<(std::ops::Range<usize>, f32)> {
    lines.retain(|(r, s)| r.end > r.start && s.is_finite() && *s < 1.);
    lines.sort_by_key(|(r, _)| r.start);
    let mut out: Vec<(std::ops::Range<usize>, f32)> = Vec::with_capacity(lines.len());
    for (r, s) in lines {
        if out.last().is_some_and(|(p, _)| p.end > r.start) {
            continue;
        }
        out.push((r, s.max(0.5)));
    }
    out
}

impl super::DisplayMap {
    /// lumiStudio 8차 E: 소수 높이 표(블록이 없거나 소수 높이 블록이 없으면 빈 표).
    pub(crate) fn frac_rows(&self) -> Rc<FracRows> {
        let key = (self.projection_rev(), self.blocks.rev());
        if let Some((k, f)) = self.blocks.fracs.borrow().as_ref()
            && *k == key
        {
            return f.clone();
        }
        let mut items = Vec::new();
        for b in self.blocks.items() {
            if !b.has_fractional_height() || !self.block_visible(b) {
                continue;
            }
            let taller = b.text_scale() - 1.;
            if taller != 0. {
                for line in b.lines.clone() {
                    if let Some(r) = self.buffer_line_to_display_row_range(line) {
                        items.extend(r.map(|row| (row, taller, 0.)));
                    }
                }
            }
            let extra = self.block_extra_below(b);
            if extra != 0.
                && let Some(r) = self.buffer_line_to_display_row_range(b.lines.end - 1)
                && r.end > r.start
            {
                items.push((r.end - 1, 0., extra));
            }
        }
        // 좁은 줄: 행 높이만 줄인다(블록이 글자 배율을 건 줄은 블록 몫)
        for (range, scale) in &self.blocks.tight {
            for line in range.start..range.end.min(self.buffer_line_count()) {
                if self.row_scale_for_buffer_line(line) != 1. {
                    continue;
                }
                if let Some(r) = self.buffer_line_to_display_row_range(line) {
                    items.extend(r.map(|row| (row, scale - 1., 0.)));
                }
            }
        }
        let f = Rc::new(FracRows::new(items));
        *self.blocks.fracs.borrow_mut() = Some((key, f.clone()));
        f
    }

    /// lumiStudio (2026-11-19): 블록 마지막 덮는 줄 아래 소수 빈 칸(줄 단위). 전체 높이(`EditorBlock::with_total_height`)를 정했으면
    /// 그 높이에서 덮는 줄의 지금 표시 높이(소프트 줄 바꿈 행 수 × 글자 배율)와 `rows_below` 를 뺀 값(0 아래로는 안 감), 아니면
    /// `extra_below` 그대로. 표시 지도가 바뀌면(폭·글꼴·접힘) 판이 올라 `frac_rows` 가 다시 센다.
    pub(crate) fn block_extra_below(&self, b: &super::EditorBlock) -> f32 {
        let Some(total) = b.total_height() else { return b.extra_below() };
        let rows: usize = b.lines.clone().map(|l| self.visible_wrap_row_count_for_buffer_line(l).max(1)).sum();
        (total - rows as f32 * b.text_scale() - b.rows_below as f32).max(0.)
    }

    /// lumiStudio 9차 H: 블록이 건 버퍼 줄 글자 배율 표(줄 순서, 1 이 아닌 것만 — 접힘과 무관: 숨은 줄 끊기는 쓰이지 않는다).
    pub(crate) fn line_scales_from_blocks(&self) -> Rc<[(usize, f32)]> {
        let mut v: Vec<(usize, f32)> = Vec::new();
        for b in self.blocks.items() {
            // lumiStudio (2026-11-19): 늘 덮은 블록(붙박은 덮개 + 전체 높이)의 줄은 끊지 않는다(배율 자리 [`NO_WRAP_SCALE`]) — 원문이
            // 보이지 않으니 접힌 행이 블록 높이만 키운다(그림보다 원문 접힌 행이 높아 위아래에 빈 띠, docs/99 3번)
            if b.pinned && b.cover && b.total_height().is_some() {
                v.extend(b.lines.clone().map(|l| (l, NO_WRAP_SCALE)));
                continue;
            }
            let s = b.text_scale();
            if (s - 1.).abs() > f32::EPSILON {
                v.extend(b.lines.clone().map(|l| (l, s)));
            }
        }
        v.sort_by_key(|(l, _)| *l);
        v.dedup_by_key(|(l, _)| *l);
        Rc::from(v)
    }

    /// lumiStudio 9차 H: 스크롤바 눈금 가운데의 세로 위치(줄 높이 단위): 그 줄 첫 행 위쪽 + 행 높이 절반.
    /// 소수 높이가 없으면 예전과 같은 `시각 행 + 0.5`.
    pub fn tick_center_units(&self, line: usize) -> f32 {
        if !self.has_fractional_rows() {
            return self.visual_row_for_buffer_line(line) as f32 + 0.5;
        }
        let row = self.buffer_line_to_display_row(line);
        self.y_units_for_display_row(row) + self.row_height_units(row) / 2.
    }

    /// lumiStudio 8차 E: 소수 높이가 있는가(없으면 세로 좌표는 정수 시각 행 경로 그대로).
    pub fn has_fractional_rows(&self) -> bool {
        self.has_row_heights() && !self.frac_rows().is_empty()
    }

    /// lumiStudio: 소수 높이를 낼 수 있는 것(블록·좁은 줄)이 있는가.
    fn has_row_heights(&self) -> bool {
        self.has_blocks() || !self.blocks.tight.is_empty()
    }

    /// lumiStudio: 버퍼 줄의 좁은 줄 배율(행 높이만 — 글자 크기에는 곱하지 않는다). 좁은 줄이 아니거나 블록이 글자 배율을
    /// 건 줄이면 1.
    pub fn tight_for_buffer_line(&self, line: usize) -> f32 {
        let t = &self.blocks.tight;
        if t.is_empty() {
            return 1.;
        }
        let k = t.partition_point(|(r, _)| r.end <= line);
        match t.get(k) {
            Some((r, s)) if r.start <= line && self.row_scale_for_buffer_line(line) == 1. => *s,
            _ => 1.,
        }
    }

    /// lumiStudio 8차 E: 버퍼 줄의 글자 배율(블록이 걸지 않았으면 1).
    pub fn row_scale_for_buffer_line(&self, line: usize) -> f32 {
        if !self.has_blocks() {
            return 1.;
        }
        let items = self.blocks.items();
        let k = items.partition_point(|b| b.lines.end <= line);
        match items.get(k) {
            Some(b) if b.lines.start <= line && b.text_scale_milli != 1000 && self.block_visible(b) => b.text_scale(),
            _ => 1.,
        }
    }

    /// lumiStudio 8차 E: 표시 행 위쪽의 세로 위치(줄 높이 단위). 소수 높이가 없으면 시각 행과 같다.
    pub fn y_units_for_display_row(&self, display_row: usize) -> f32 {
        let visual = self.visual_row_for_display_row(display_row) as f32;
        if !self.has_row_heights() {
            return visual;
        }
        visual + self.frac_rows().before(display_row)
    }

    /// lumiStudio 8차 E: 표시 행 위쪽 y(글 영역 기준, 스크롤 반영 전).
    pub fn y_for_display_row(&self, display_row: usize, line_height: Pixels) -> Pixels {
        line_height * self.y_units_for_display_row(display_row)
    }

    /// lumiStudio 8차 E: 버퍼 줄 첫 행 위쪽 y(접혀 있으면 가장 가까운 보이는 행).
    pub fn y_for_buffer_line(&self, line: usize, line_height: Pixels) -> Pixels {
        self.y_for_display_row(self.buffer_line_to_display_row(line), line_height)
    }

    /// lumiStudio 8차 E: 표시 행 높이(줄 높이 단위, 글자 배율 반영 — 아래 빈 칸은 뺀다).
    pub fn row_height_units(&self, display_row: usize) -> f32 {
        if !self.has_row_heights() {
            return 1.;
        }
        1. + self.frac_rows().taller_at(display_row)
    }

    /// lumiStudio 8차 E: 표시 행 말고 세로로 더한 높이 합(줄 높이 단위: 렌즈 줄 + 블록 빈 칸 + 소수 높이).
    pub fn extra_row_units(&self) -> f32 {
        let gaps = self.code_lens_row_count() as f32;
        if !self.has_row_heights() {
            return gaps;
        }
        gaps + self.frac_rows().total()
    }

    /// lumiStudio 8차 E: 세로 위치 y(글 영역 기준) 아래 표시 행: 위쪽이 y 이하인 가장 아래 행(끼운 줄·빈 칸은 그 위 행).
    pub fn display_row_at_y(&self, y: Pixels, line_height: Pixels) -> usize {
        let n = self.display_row_count();
        if n == 0 || line_height <= gpui::px(0.) {
            return 0;
        }
        let u = (y / line_height).max(0.);
        let (mut lo, mut hi) = (0usize, n - 1);
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            if self.y_units_for_display_row(mid) <= u {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        lo
    }
}

impl<M: super::InputModeKind> super::InputBaseState<M> {
    /// lumiStudio 8차 E: PageUp/Down 이 옮길 표시 행 수. 소수 높이가 없으면 `uniform`(보이는 칸 ÷ 줄 높이) 그대로,
    /// 있으면 캐럿 행의 y 에서 보이는 칸 높이만큼 위/아래 행까지(최소 1).
    pub(crate) fn page_rows(&self, uniform: isize, down: bool) -> isize {
        let dm = &self.display_map;
        let Some(layout) = self.last_layout.as_ref() else { return uniform };
        if !dm.has_fractional_rows() {
            return uniform;
        }
        let lh = layout.line_height;
        let point = self.text.offset_to_point(self.cursor());
        let row = dm.buffer_pos_to_display_pos(crate::input::BufferPoint::new(point.row, point.column)).row;
        let y = dm.y_for_display_row(row, lh);
        let height = self.input_bounds.size.height;
        let target = if down {
            dm.display_row_at_y(y + height, lh)
        } else {
            dm.display_row_at_y((y - height).max(gpui::px(0.)), lh)
        };
        (target as isize - row as isize).abs().max(1)
    }
}

#[cfg(test)]
#[path = "row_heights_tests.rs"]
mod ui_tests;

#[cfg(test)]
#[path = "row_heights_wrap_tests.rs"]
mod wrap_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frac_rows_sum_and_lookup() {
        // 행 2: 배율 2(+1), 행 3: 배율 2(+1) + 아래 0.5, 행 7: 아래 1.25
        let f = FracRows::new(vec![(3, 1., 0.), (2, 1., 0.), (3, 0., 0.5), (7, 0., 1.25), (9, 0., 0.)]);
        assert!(!f.is_empty());
        assert_eq!(f.total(), 3.75);
        assert_eq!(f.before(0), 0.);
        assert_eq!(f.before(2), 0.);
        assert_eq!(f.before(3), 1.);
        assert_eq!(f.before(4), 2.5);
        assert_eq!(f.before(8), 3.75);
        assert_eq!(f.taller_at(3), 1.);
        assert_eq!(f.taller_at(7), 0.);
        assert!(FracRows::new(vec![(1, 0., 0.)]).is_empty());
    }
}
