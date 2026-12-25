//! 선택: 기준점(anchor) + 커서 두 셀로 정하는 직사각형 하나. 행 번호·머리글을 누르면 행·열 전체.
//! 행 번호는 **화면 순서**(정렬 뒤)다.

use std::ops::Range;

/// 셀 위치(화면 행, 열).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash, PartialOrd, Ord)]
pub struct CellPos {
    pub row: usize,
    pub col: usize,
}

impl CellPos {
    pub fn new(row: usize, col: usize) -> Self {
        Self { row, col }
    }
}

/// 선택 방식.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SelectionMode {
    /// 셀 범위.
    #[default]
    Cells,
    /// 행 전체(행 번호를 눌렀다).
    Rows,
    /// 열 전체(머리글을 눌렀다).
    Columns,
}

/// 선택 범위(반열린 구간).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelRect {
    pub rows: Range<usize>,
    pub cols: Range<usize>,
}

impl SelRect {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty() || self.cols.is_empty()
    }
    pub fn contains(&self, row: usize, col: usize) -> bool {
        self.rows.contains(&row) && self.cols.contains(&col)
    }
}

/// 그리드 선택 상태.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Selection {
    pub anchor: CellPos,
    pub cursor: CellPos,
    pub mode: SelectionMode,
}

impl Selection {
    /// 셀 하나.
    pub fn cell(pos: CellPos) -> Self {
        Self {
            anchor: pos,
            cursor: pos,
            mode: SelectionMode::Cells,
        }
    }

    /// 화면 크기(`rows`×`cols`)에 맞춘 선택 범위. 데이터가 없으면 빈 범위.
    pub fn rect(&self, rows: usize, cols: usize) -> SelRect {
        if rows == 0 || cols == 0 {
            return SelRect { rows: 0..0, cols: 0..0 };
        }
        let r0 = self.anchor.row.min(self.cursor.row).min(rows - 1);
        let r1 = self.anchor.row.max(self.cursor.row).min(rows - 1) + 1;
        let c0 = self.anchor.col.min(self.cursor.col).min(cols - 1);
        let c1 = self.anchor.col.max(self.cursor.col).min(cols - 1) + 1;
        match self.mode {
            SelectionMode::Cells => SelRect { rows: r0..r1, cols: c0..c1 },
            SelectionMode::Rows => SelRect { rows: r0..r1, cols: 0..cols },
            SelectionMode::Columns => SelRect { rows: 0..rows, cols: c0..c1 },
        }
    }

    /// 셀이 선택 안에 있는가.
    pub fn contains(&self, row: usize, col: usize, rows: usize, cols: usize) -> bool {
        self.rect(rows, cols).contains(row, col)
    }

    /// 누르기: `extend`(Shift)이면 기준점은 두고 커서만 옮긴다.
    pub fn click(&mut self, pos: CellPos, extend: bool) {
        self.cursor = pos;
        if !extend {
            self.anchor = pos;
        }
        self.mode = SelectionMode::Cells;
    }

    /// 행 번호 누르기.
    pub fn click_row(&mut self, row: usize, extend: bool) {
        let col = self.cursor.col;
        self.cursor = CellPos::new(row, col);
        if !extend || self.mode != SelectionMode::Rows {
            self.anchor = CellPos::new(row, col);
        }
        self.mode = SelectionMode::Rows;
    }

    /// 머리글 누르기.
    pub fn click_column(&mut self, col: usize, extend: bool) {
        let row = self.cursor.row;
        self.cursor = CellPos::new(row, col);
        if !extend || self.mode != SelectionMode::Columns {
            self.anchor = CellPos::new(row, col);
        }
        self.mode = SelectionMode::Columns;
    }

    /// 끌기 중 커서 이동(방식은 그대로).
    pub fn drag_to(&mut self, pos: CellPos) {
        self.cursor = pos;
    }

    /// 모두 선택.
    pub fn select_all(&mut self, rows: usize, cols: usize) {
        self.anchor = CellPos::new(0, 0);
        self.cursor = CellPos::new(rows.saturating_sub(1), cols.saturating_sub(1));
        self.mode = SelectionMode::Cells;
    }

    /// 키보드 이동: 커서를 `(dr, dc)`만큼 옮기고 범위 안으로 자른다. `extend`(Shift)가 아니면 선택을 셀 하나로 줄인다.
    pub fn move_by(&mut self, dr: isize, dc: isize, extend: bool, rows: usize, cols: usize) {
        if rows == 0 || cols == 0 {
            return;
        }
        let row = clamp_add(self.cursor.row, dr, rows);
        let col = clamp_add(self.cursor.col, dc, cols);
        self.move_to(CellPos::new(row, col), extend, rows, cols);
    }

    /// 키보드 이동(절대 위치).
    pub fn move_to(&mut self, pos: CellPos, extend: bool, rows: usize, cols: usize) {
        if rows == 0 || cols == 0 {
            return;
        }
        let pos = CellPos::new(pos.row.min(rows - 1), pos.col.min(cols - 1));
        if extend {
            // 행·열 전체 선택 중 Shift 이동은 같은 방식으로 넓힌다.
            self.cursor = pos;
        } else {
            *self = Selection::cell(pos);
        }
    }

    /// 데이터 크기가 바뀌었을 때 범위 안으로 자른다.
    pub fn clamp(&mut self, rows: usize, cols: usize) {
        let r = rows.saturating_sub(1);
        let c = cols.saturating_sub(1);
        self.anchor = CellPos::new(self.anchor.row.min(r), self.anchor.col.min(c));
        self.cursor = CellPos::new(self.cursor.row.min(r), self.cursor.col.min(c));
    }
}

fn clamp_add(v: usize, d: isize, len: usize) -> usize {
    (v as isize + d).clamp(0, len as isize - 1) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_and_shift_extend_make_rect() {
        let mut s = Selection::default();
        s.click(CellPos::new(5, 2), false);
        s.click(CellPos::new(2, 4), true);
        assert_eq!(s.rect(10, 10), SelRect { rows: 2..6, cols: 2..5 });
        assert!(s.contains(3, 3, 10, 10));
        assert!(!s.contains(6, 3, 10, 10));
    }

    #[test]
    fn rows_and_columns() {
        let mut s = Selection::default();
        s.click_row(3, false);
        s.click_row(5, true);
        assert_eq!(s.rect(10, 4), SelRect { rows: 3..6, cols: 0..4 });
        s.click_column(1, false);
        s.click_column(2, true);
        assert_eq!(s.rect(10, 4), SelRect { rows: 0..10, cols: 1..3 });
        // 다른 방식에서 Shift+머리글은 새로 시작한다
        s.click_row(1, false);
        s.click_column(3, true);
        assert_eq!(s.rect(10, 4), SelRect { rows: 0..10, cols: 3..4 });
    }

    #[test]
    fn keyboard_moves_clamp_and_collapse() {
        let mut s = Selection::cell(CellPos::new(0, 0));
        s.move_by(-1, -1, false, 5, 3);
        assert_eq!(s.cursor, CellPos::new(0, 0));
        s.move_by(2, 1, true, 5, 3);
        assert_eq!(s.rect(5, 3), SelRect { rows: 0..3, cols: 0..2 });
        s.move_by(100, 100, false, 5, 3);
        assert_eq!(s, Selection::cell(CellPos::new(4, 2)));
        s.move_to(CellPos::new(0, 0), true, 5, 3);
        assert_eq!(s.rect(5, 3), SelRect { rows: 0..5, cols: 0..3 });
    }

    #[test]
    fn select_all_and_empty() {
        let mut s = Selection::default();
        s.select_all(3, 2);
        assert_eq!(s.rect(3, 2), SelRect { rows: 0..3, cols: 0..2 });
        assert!(s.rect(0, 2).is_empty());
        s.clamp(1, 1);
        assert_eq!(s.cursor, CellPos::new(0, 0));
    }
}
