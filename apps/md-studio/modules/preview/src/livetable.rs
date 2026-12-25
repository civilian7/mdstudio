//! 미리보기 표 위 도구(묶음 N, 원본 `LumiMD.LiveTable` 의 표 위젯 몫을 미리보기 쪽으로): 열로 정렬·탭 글 복사.
//!
//! 정렬은 원문 표를 다시 쓴다(머리글·구분 행은 그대로, 본문 행만). 견주기는 원본 표 위젯과 같은 사람 눈 차례:
//! 양쪽 다 수(천 단위 쉼표·`%`·통화 기호 무시)면 수로, 아니면 대소문자 무시 글로, 빈 칸은 늘 뒤로. 같으면 원래 차례(안정 정렬).

use std::cmp::Ordering;

use md_studio_insert::table::{Table, table_at};

/// 칸 글을 수로 읽는다(`1,234`·`12.5%`·`₩3,000`·`$-1` 등). 아니면 `None`.
pub fn cell_number(s: &str) -> Option<f64> {
    let t: String = s.trim().chars().filter(|c| !matches!(c, ',' | '%' | '₩' | '$' | '€' | '¥' | ' ')).collect();
    if t.is_empty() {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// 칸 둘 견주기(오름차순 기준).
pub fn compare_cells(a: &str, b: &str) -> Ordering {
    let (ea, eb) = (a.trim().is_empty(), b.trim().is_empty());
    match (ea, eb) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        _ => {}
    }
    match (cell_number(a), cell_number(b)) {
        (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
        _ => a.trim().to_lowercase().cmp(&b.trim().to_lowercase()),
    }
}

/// 본문 행을 `col` 열로 정렬한 새 표. 빈 칸은 오름·내림 모두 뒤.
pub fn sorted(table: &Table, col: usize, descending: bool) -> Table {
    let mut t = table.clone();
    if t.rows.len() > 2 {
        let empty = String::new();
        t.rows[1..].sort_by(|a, b| {
            let (x, y) = (a.get(col).unwrap_or(&empty), b.get(col).unwrap_or(&empty));
            let base = compare_cells(x, y);
            // 빈 칸은 내림차순에서도 뒤로
            if descending && !x.trim().is_empty() && !y.trim().is_empty() { base.reverse() } else { base }
        });
    }
    t
}

/// 원문 `start` 바이트에서 시작하는 표를 정렬한 편집(바꿀 범위, 새 글). 이미 그 차례면 `None`.
pub fn sort_edit(text: &str, start: usize, col: usize, descending: bool) -> Option<(std::ops::Range<usize>, String)> {
    let at = table_at(text, start)?;
    if col >= at.table.col_count() {
        return None;
    }
    let after = sorted(&at.table, col, descending);
    (after.rows != at.table.rows).then(|| (at.range, after.to_markdown(true)))
}

/// 소스 편집기 안 표 위젯의 칸 접기 상한(행 하나가 차지할 수 있는 줄 수, 원본 `LiveTable` 의 칸 접기 상한).
pub const MAX_ROW_LINES: usize = 10;

/// 글 칸 수(한글·전각 2칸).
pub fn text_cells(s: &str) -> usize {
    s.chars().map(|c| if (c as u32) >= 0x1100 && !c.is_ascii() { 2 } else { 1 }).sum()
}

/// 표 위젯 배치(칸 단위 — 한 칸 = 편집기 글자 폭): 열 폭과 행마다 줄 수.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableLayout {
    /// 열 폭(칸, 안쪽 여백 2칸 포함).
    pub cols: Vec<usize>,
    /// 행마다 줄 수(1..=[`MAX_ROW_LINES`], 0 = 머리글).
    pub rows: Vec<usize>,
}

impl TableLayout {
    /// 그릴 높이(줄 단위): 머리글은 구분 줄까지 한 줄 더.
    pub fn total_lines(&self) -> usize {
        self.rows.iter().sum::<usize>() + usize::from(!self.rows.is_empty())
    }
}

/// 열 폭을 칸 글 너비로 재고(가장 긴 칸 + 여백 2, 3~60칸) 모자라면 넓은 열부터 줄인다(열마다 최소 6칸 또는 제 폭). 칸 글은 그 열
/// 폭 안에서 접어 행 높이를 늘린다(행마다 최대 [`MAX_ROW_LINES`] 줄). `avail` = 글 영역 폭(칸).
pub fn table_layout(table: &Table, avail: usize) -> TableLayout {
    let n = table.col_count();
    let natural: Vec<usize> =
        (0..n).map(|c| table.rows.iter().map(|r| r.get(c).map_or(0, |s| text_cells(s.trim()))).max().unwrap_or(0).clamp(1, 58) + 2).collect();
    let mut cols = natural.iter().map(|w| (*w).max(3)).collect::<Vec<_>>();
    let avail = avail.max(n * 3);
    let mut total: usize = cols.iter().sum();
    // 넓은 열부터 한 칸씩 줄인다(바닥 = min(제 폭, 6))
    while total > avail {
        let Some((i, _)) = cols.iter().enumerate().filter(|(i, w)| **w > natural[*i].min(6)).max_by_key(|(_, w)| **w) else { break };
        cols[i] -= 1;
        total -= 1;
    }
    let rows = table
        .rows
        .iter()
        .map(|r| {
            (0..n)
                .map(|c| {
                    let w = text_cells(r.get(c).map_or("", |s| s.trim()));
                    let room = cols[c].saturating_sub(2).max(1);
                    w.div_ceil(room).max(1)
                })
                .max()
                .unwrap_or(1)
                .min(MAX_ROW_LINES)
        })
        .collect();
    TableLayout { cols, rows }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_measures_columns_and_wraps_rows() {
        let t = Table {
            rows: vec![vec!["이름".into(), "설명".into()], vec!["가".into(), "아주 긴 설명 글이 여기에 들어갑니다".into()], vec!["나".into(), "x".repeat(400)]],
            aligns: vec![md_studio_insert::table::Align::None; 2],
        };
        // 넉넉하면 제 폭, 한 줄씩
        let wide = table_layout(&t, 200);
        assert_eq!(wide.cols[0], 6);
        assert_eq!(wide.rows[..2], [1, 1]);
        // 400칸 칸은 상한까지만
        assert_eq!(wide.rows[2], 7);
        assert_eq!(wide.total_lines(), 1 + 1 + 1 + 7);
        // 좁으면 넓은 열이 줄고 그 행이 접힌다(첫 열은 제 폭 그대로)
        let narrow = table_layout(&t, 30);
        assert_eq!(narrow.cols.iter().sum::<usize>(), 30);
        assert_eq!(narrow.cols[0], 6);
        assert_eq!(narrow.rows[1], 2);
        assert_eq!(narrow.rows[2], MAX_ROW_LINES);
    }

    #[test]
    fn numbers_text_and_blanks() {
        assert_eq!(cell_number("1,234"), Some(1234.0));
        assert_eq!(cell_number("12.5%"), Some(12.5));
        assert_eq!(cell_number("₩3,000"), Some(3000.0));
        assert_eq!(cell_number("가"), None);
        assert_eq!(compare_cells("9", "10"), Ordering::Less);
        assert_eq!(compare_cells("b", "A"), Ordering::Greater);
        assert_eq!(compare_cells("", "a"), Ordering::Greater);
    }

    #[test]
    fn sorts_body_rows_only() {
        let text = "앞 글\n\n| 이름 | 값 |\n|---|---:|\n| 나 | 10 |\n| 가 | 9 |\n|  | 1 |\n\n뒤";
        let start = text.find("| 이름").unwrap();
        let (range, new) = sort_edit(text, start, 1, false).unwrap();
        assert!(text[range.clone()].starts_with("| 이름"));
        assert!(new.starts_with("| 이름"), "{new}");
        let rows: Vec<&str> = new.lines().collect();
        assert!(rows[2].contains("| 1 "), "{new}");
        assert!(rows[4].contains("10"), "{new}");
        // 글 열 오름차순 → 내림차순, 빈 칸은 둘 다 뒤
        let (r, new) = sort_edit(text, start, 0, false).unwrap();
        let rows: Vec<&str> = new.lines().collect();
        assert!(rows[2].contains("가") && rows[3].contains("나") && rows[4].contains("| 1"), "{new}");
        let asc = format!("{}{}{}", &text[..r.start], new, &text[r.end..]);
        let (_, new) = sort_edit(&asc, start, 0, true).unwrap();
        let rows: Vec<&str> = new.lines().collect();
        assert!(rows[2].contains("나") && rows[3].contains("가") && rows[4].contains("| 1"), "{new}");
        // 이미 그 차례
        let (r2, sorted_text) = sort_edit(text, start, 1, false).unwrap();
        let again = format!("{}{}{}", &text[..r2.start], sorted_text, &text[r2.end..]);
        assert_eq!(sort_edit(&again, start, 1, false), None);
    }
}
