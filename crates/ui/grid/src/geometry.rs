//! 그리드 기하(픽셀 단위 f32, 툴킷 독립): 열 위치, 보이는 행·열 범위, 누른 위치 찾기, 스크롤 맞추기.
//!
//! 좌표계: 본문 영역(머리글·행 번호 칸을 뺀 부분)의 왼쪽 위가 (0, 0)이고 `scroll`만큼 밀려 있다.

use std::ops::Range;

/// 열 경계 위치(누적 너비). `edges[i]`는 열 `i`의 왼쪽, `edges[n]`은 전체 너비.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColumnEdges {
    edges: Vec<f32>,
}

impl ColumnEdges {
    pub fn new(widths: &[f32]) -> Self {
        let mut edges = Vec::with_capacity(widths.len() + 1);
        let mut x = 0.0;
        edges.push(0.0);
        for w in widths {
            x += w;
            edges.push(x);
        }
        Self { edges }
    }

    pub fn count(&self) -> usize {
        self.edges.len().saturating_sub(1)
    }

    pub fn total(&self) -> f32 {
        self.edges.last().copied().unwrap_or(0.0)
    }

    pub fn left(&self, col: usize) -> f32 {
        self.edges.get(col).copied().unwrap_or_else(|| self.total())
    }

    pub fn right(&self, col: usize) -> f32 {
        self.edges.get(col + 1).copied().unwrap_or_else(|| self.total())
    }

    /// 콘텐츠 x(스크롤 포함)에 있는 열. 오른쪽 빈 곳이면 `None`.
    pub fn column_at(&self, x: f32) -> Option<usize> {
        if x < 0.0 || x >= self.total() {
            return None;
        }
        Some(self.edges.partition_point(|e| *e <= x).saturating_sub(1))
    }

    /// 열 오른쪽 경계 근처(±`tolerance`)면 그 열(크기 조절 손잡이).
    pub fn edge_near(&self, x: f32, tolerance: f32) -> Option<usize> {
        (0..self.count()).find(|&c| (self.right(c) - x).abs() <= tolerance)
    }

    /// 보이는 열 범위(`scroll_x`, 폭 `width`).
    pub fn visible(&self, scroll_x: f32, width: f32) -> Range<usize> {
        let n = self.count();
        if n == 0 || width <= 0.0 {
            return 0..0;
        }
        let start = self.edges.partition_point(|e| *e <= scroll_x).saturating_sub(1).min(n);
        let end = self.edges.partition_point(|e| *e < scroll_x + width).min(n);
        start..end.max(start)
    }
}

/// 보이는 행 범위.
pub fn visible_rows(scroll_y: f32, height: f32, row_h: f32, rows: usize) -> Range<usize> {
    if rows == 0 || row_h <= 0.0 || height <= 0.0 {
        return 0..0;
    }
    let start = ((scroll_y / row_h).floor().max(0.0) as usize).min(rows);
    let end = (((scroll_y + height) / row_h).ceil().max(0.0) as usize).min(rows);
    start..end
}

/// 스크롤 최댓값으로 자른다.
pub fn clamp_scroll(scroll: f32, content: f32, viewport: f32) -> f32 {
    scroll.clamp(0.0, (content - viewport).max(0.0))
}

/// `[start, end)` 구간이 보이도록 스크롤 위치를 고친다(이미 보이면 그대로).
pub fn scroll_into_view(scroll: f32, start: f32, end: f32, viewport: f32) -> f32 {
    if start < scroll {
        start
    } else if end > scroll + viewport {
        (end - viewport).min(start)
    } else {
        scroll
    }
}

/// 스크롤 막대 손잡이(위치, 길이). 내용이 다 보이면 `None`.
pub fn scrollbar_thumb(scroll: f32, content: f32, viewport: f32, track: f32, min_len: f32) -> Option<(f32, f32)> {
    if content <= viewport || track <= 0.0 {
        return None;
    }
    let len = (viewport / content * track).max(min_len).min(track);
    let max_scroll = content - viewport;
    let pos = (scroll / max_scroll).clamp(0.0, 1.0) * (track - len);
    Some((pos, len))
}

/// 손잡이를 `delta` 픽셀 끌었을 때의 스크롤 변화.
pub fn thumb_drag_to_scroll(delta: f32, content: f32, viewport: f32, track: f32, thumb_len: f32) -> f32 {
    let room = track - thumb_len;
    if room <= 0.0 {
        return 0.0;
    }
    delta / room * (content - viewport).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_hit_testing() {
        let e = ColumnEdges::new(&[100.0, 50.0, 80.0]);
        assert_eq!(e.total(), 230.0);
        assert_eq!(e.column_at(0.0), Some(0));
        assert_eq!(e.column_at(99.9), Some(0));
        assert_eq!(e.column_at(100.0), Some(1));
        assert_eq!(e.column_at(229.0), Some(2));
        assert_eq!(e.column_at(230.0), None);
        assert_eq!(e.edge_near(152.0, 4.0), Some(1));
        assert_eq!(e.edge_near(125.0, 4.0), None);
    }

    #[test]
    fn visible_ranges() {
        let e = ColumnEdges::new(&[100.0; 50]);
        assert_eq!(e.visible(0.0, 250.0), 0..3);
        assert_eq!(e.visible(150.0, 100.0), 1..3);
        assert_eq!(e.visible(4900.0, 500.0), 49..50);
        assert_eq!(visible_rows(0.0, 100.0, 20.0, 1000), 0..5);
        assert_eq!(visible_rows(30.0, 100.0, 20.0, 1000), 1..7);
        assert_eq!(visible_rows(0.0, 100.0, 20.0, 3), 0..3);
    }

    #[test]
    fn scrolling_math() {
        assert_eq!(clamp_scroll(500.0, 1000.0, 600.0), 400.0);
        assert_eq!(clamp_scroll(-5.0, 1000.0, 600.0), 0.0);
        assert_eq!(clamp_scroll(10.0, 100.0, 600.0), 0.0);
        assert_eq!(scroll_into_view(100.0, 50.0, 70.0, 200.0), 50.0);
        assert_eq!(scroll_into_view(100.0, 290.0, 310.0, 200.0), 110.0);
        assert_eq!(scroll_into_view(100.0, 150.0, 170.0, 200.0), 100.0);
        let (pos, len) = scrollbar_thumb(0.0, 1000.0, 100.0, 100.0, 20.0).unwrap();
        assert_eq!((pos, len), (0.0, 20.0));
        let (pos, _) = scrollbar_thumb(900.0, 1000.0, 100.0, 100.0, 20.0).unwrap();
        assert_eq!(pos, 80.0);
        assert!(scrollbar_thumb(0.0, 50.0, 100.0, 100.0, 20.0).is_none());
        assert_eq!(thumb_drag_to_scroll(40.0, 1000.0, 100.0, 100.0, 20.0), 450.0);
    }
}
