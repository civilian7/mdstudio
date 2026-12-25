//! lumiStudio: HTML 표 `rowspan`/`colspan` 열 맞춤(2026-11-19, MDStudio 미리보기 docs/98 #32).
//!
//! 원본 `html.rs` 는 두 속성을 읽지 않아 병합 칸 다음 칸, 위 행에서 내려온 칸의 아래 행
//! 칸들이 왼쪽으로 밀려 **틀린 열**에 놓였다. 여기서는 브라우저 표 모델(HTML 표 처리 규칙)처럼
//! 칸마다 열 위치를 잡고, 병합으로 덮인 자리에 **빈 칸**을 넣어 행마다 칸 수를 맞춘다.
//! 병합 칸을 실제로 여러 열·행에 걸쳐 그리지는 않는다 — 표 그리기는 행마다 독립된 flex 줄이고
//! (행 가상화·칸 번호 기반 선택·복사가 이 구조에 기대므로) 덮인 자리는 빈 칸으로 보인다.
//!
//! 규칙(브라우저와 같게, 비정상 값은 안전하게):
//! - 값은 앞 공백 뒤 숫자만 읽는다(`"2px"` → 2). 숫자가 없거나 음수면 1.
//! - `colspan` 0 → 1, 최대 1000(HTML 규격 상한), 그리고 표의 구조 열 수(병합을 뺀 열 수) 이내.
//! - `rowspan` 0 → 그 행 묶음(`thead`/`tbody`/`tfoot`) 끝까지, 최대 65534(규격 상한).
//!   행 묶음을 넘어 내려가지 않는다(브라우저와 같음) — 행을 새로 만들지 않는다.
//! - 빈 칸 수는 행마다 `max(구조 열 수, 1000)` 열을 넘지 않는다(거대한 값으로 칸이 폭증하지 않게).

use crate::text::node::{Paragraph, TableCell, TableRow};

/// `colspan` 상한(HTML 규격).
const MAX_COLSPAN: usize = 1000;
/// `rowspan` 상한(HTML 규격).
const MAX_ROWSPAN: usize = 65534;

/// 열 위치를 잡기 전의 칸: 내용과 원래 속성 값.
pub(super) struct RawCell {
    pub cell: TableCell,
    pub colspan: Option<String>,
    pub rowspan: Option<String>,
}

pub(super) type RawRow = Vec<RawCell>;

/// HTML "음이 아닌 정수 읽기": 앞 공백을 건너뛰고 이어지는 숫자만. 실패면 `None`.
fn parse_non_negative(value: &str) -> Option<usize> {
    let s = value.trim_start_matches([' ', '\t', '\n', '\r', '\u{c}']);
    let s = s.strip_prefix('+').unwrap_or(s);
    let digits = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    // 아주 긴 숫자는 넘치지 않게 포화시킨다.
    Some(
        s[..digits]
            .bytes()
            .fold(0usize, |n, b| n.saturating_mul(10).saturating_add((b - b'0') as usize)),
    )
}

fn colspan_of(value: Option<&str>) -> usize {
    match value.and_then(parse_non_negative) {
        Some(0) | None => 1,
        Some(n) => n.min(MAX_COLSPAN),
    }
}

fn rowspan_of(value: Option<&str>) -> usize {
    match value.and_then(parse_non_negative) {
        None => 1,
        // 0 은 행 묶음 끝까지 — 묶음 끝에서 잘리므로 상한으로 둔다.
        Some(0) => MAX_ROWSPAN,
        Some(n) => n.min(MAX_ROWSPAN),
    }
}

fn empty_cell() -> TableCell {
    TableCell {
        children: Paragraph::default(),
        width: None,
    }
}

/// 한 행 묶음을 배치해 행마다 `(원본 칸 번호 | 빈 칸, 열 위치)` 목록을 `emit_row` 에 넘긴다.
/// `col_cap` 1 이면 모든 `colspan` 을 1 로 본다(구조 열 수 재기). `width_limit` 열을 넘는
/// 빈 칸은 만들지 않는다(원본 칸은 언제나 넣는다).
fn lay_out_group(
    group: &[RawRow],
    col_cap: usize,
    width_limit: usize,
    mut emit_row: impl FnMut(Vec<(Option<usize>, usize)>),
) {
    // 열마다 아래로 더 덮을 행 수.
    let mut pending: Vec<usize> = Vec::new();
    for raw_row in group {
        // 이 행에서 위 칸에 덮인 열(행 시작 때 한 번 정하고 줄인다).
        let covered: Vec<bool> = pending.iter().map(|&p| p > 0).collect();
        for p in pending.iter_mut() {
            *p = p.saturating_sub(1);
        }
        // (원본 칸 번호 또는 빈 칸, 열 위치)
        let mut out: Vec<(Option<usize>, usize)> = Vec::with_capacity(raw_row.len());
        let mut col = 0usize;
        for (ix, raw) in raw_row.iter().enumerate() {
            while covered.get(col).copied().unwrap_or(false) {
                out.push((None, col));
                col += 1;
            }
            let cs = colspan_of(raw.colspan.as_deref()).min(col_cap.max(1));
            let rs = rowspan_of(raw.rowspan.as_deref());
            out.push((Some(ix), col));
            // 덮인 열 표시(빈 칸 폭증을 막는 한도 안에서만)
            let end = (col + cs).min(width_limit.max(col + 1));
            if rs > 1 {
                if pending.len() < end {
                    pending.resize(end, 0);
                }
                for p in &mut pending[col..end] {
                    *p = (*p).max(rs - 1);
                }
            }
            for k in col + 1..end {
                out.push((None, k));
            }
            col = end;
        }
        // 마지막 칸 뒤에도 위에서 덮인 열이 있으면 그 자리까지 빈 칸.
        if let Some(last) = covered.iter().rposition(|&c| c) {
            while col <= last {
                out.push((None, col));
                col += 1;
            }
        }
        emit_row(out);
    }
}

/// 행 묶음들(`thead`/`tbody`/`tfoot`, 또는 묶음 없는 `tr` 들)을 열 위치에 맞춘 표 행으로.
///
/// 병합이 하나도 없는 표는 칸을 그대로 옮긴다(결과가 예전과 같다).
pub(super) fn lay_out(groups: Vec<Vec<RawRow>>) -> Vec<TableRow> {
    let has_span = groups.iter().flatten().flatten().any(|raw| {
        colspan_of(raw.colspan.as_deref()) > 1 || rowspan_of(raw.rowspan.as_deref()) > 1
    });
    if !has_span {
        return groups
            .into_iter()
            .flatten()
            .map(|row| TableRow {
                children: row.into_iter().map(|raw| raw.cell).collect(),
            })
            .collect();
    }

    // 1) 구조 열 수: colspan 을 모두 1 로 보고(행 덮임만 반영) 가장 긴 행.
    let mut structural = 0usize;
    for group in &groups {
        lay_out_group(group, 1, usize::MAX, |out| {
            structural = structural.max(out.len());
        });
    }
    let col_cap = structural.clamp(1, MAX_COLSPAN);
    let width_limit = structural.max(MAX_COLSPAN);

    // 2) 실제 배치.
    let mut rows = Vec::new();
    for group in groups {
        let mut placed: Vec<Vec<(Option<usize>, usize)>> = Vec::with_capacity(group.len());
        lay_out_group(&group, col_cap, width_limit, |out| placed.push(out));
        for (raw_row, out) in group.into_iter().zip(placed) {
            let mut cells: Vec<Option<TableCell>> =
                raw_row.into_iter().map(|raw| Some(raw.cell)).collect();
            let children = out
                .into_iter()
                .map(|(ix, _)| match ix {
                    Some(ix) => cells[ix].take().unwrap_or_else(empty_cell),
                    None => empty_cell(),
                })
                .collect();
            rows.push(TableRow { children });
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::{colspan_of, parse_non_negative, rowspan_of};
    use crate::text::node::{BlockNode, NodeContext, Table};

    fn find_table(node: &BlockNode) -> Option<&Table> {
        match node {
            BlockNode::Table(table) => Some(table),
            BlockNode::Root { children, .. } => children.iter().find_map(find_table),
            _ => None,
        }
    }

    /// HTML 을 읽어 첫 표의 칸 글자를 행마다.
    fn grid(html: &str) -> Vec<Vec<String>> {
        let doc = super::super::parse(html, &mut NodeContext::default()).expect("parse");
        let table = doc.blocks.iter().find_map(find_table).expect("table");
        table
            .children
            .iter()
            .map(|row| {
                row.children
                    .iter()
                    .map(|cell| cell.children.text().trim().to_string())
                    .collect()
            })
            .collect()
    }

    fn rows(rows: &[&[&str]]) -> Vec<Vec<String>> {
        rows.iter()
            .map(|r| r.iter().map(|s| s.to_string()).collect())
            .collect()
    }

    #[test]
    fn colspan_keeps_following_cells_in_their_columns() {
        let html = "<table><tr><th colspan=\"2\">A</th><th>B</th></tr>\
                    <tr><td>1</td><td>2</td><td>3</td></tr>\
                    <tr><td>4</td><td colspan=\"2\">5</td></tr></table>";
        assert_eq!(
            grid(html),
            rows(&[&["A", "", "B"], &["1", "2", "3"], &["4", "5", ""]])
        );
    }

    #[test]
    fn rowspan_moves_lower_cells_right() {
        let html = "<table><tr><th>구분</th><th>항목</th><th>값</th></tr>\
                    <tr><td rowspan=\"2\">가</td><td>a</td><td>1</td></tr>\
                    <tr><td>b</td><td>2</td></tr>\
                    <tr><td>나</td><td>c</td><td rowspan=\"2\">3</td></tr>\
                    <tr><td>다</td><td>d</td></tr></table>";
        assert_eq!(
            grid(html),
            rows(&[
                &["구분", "항목", "값"],
                &["가", "a", "1"],
                &["", "b", "2"],
                &["나", "c", "3"],
                &["다", "d", ""],
            ])
        );
    }

    #[test]
    fn rowspan_and_colspan_together() {
        let html = "<table><tr><td rowspan=\"2\" colspan=\"2\">M</td><td>c</td></tr>\
                    <tr><td>d</td></tr>\
                    <tr><td>e</td><td>f</td><td>g</td></tr></table>";
        assert_eq!(
            grid(html),
            rows(&[&["M", "", "c"], &["", "", "d"], &["e", "f", "g"]])
        );
    }

    #[test]
    fn abnormal_span_values_are_limited() {
        // 0·음수·글자는 1, 아주 큰 colspan 은 표 열 수(3)까지
        let html = "<table><tr><th>a</th><th>b</th><th>c</th></tr>\
                    <tr><td colspan=\"0\">x</td><td colspan=\"-1\">y</td><td rowspan=\"abc\">z</td></tr>\
                    <tr><td colspan=\"99999\">w</td></tr>\
                    <tr><td rowspan=\"-3\">p</td><td>q</td><td>r</td></tr>\
                    <tr><td>s</td><td>t</td><td>u</td></tr></table>";
        assert_eq!(
            grid(html),
            rows(&[
                &["a", "b", "c"],
                &["x", "y", "z"],
                &["w", "", ""],
                &["p", "q", "r"],
                &["s", "t", "u"],
            ])
        );

        // 거대한 값이 빈 칸을 폭증시키지 않는다
        let mut html = String::from("<table><tr>");
        for i in 0..50 {
            html.push_str(&format!("<td colspan=\"1000\" rowspan=\"65535\">{i}</td>"));
        }
        html.push_str("</tr><tr><td>end</td></tr></table>");
        let g = grid(&html);
        assert!(g.iter().all(|row| row.len() <= 50 + 1000), "{}", g[0].len());
        assert_eq!(g[0][0], "0");
        // colspan 은 구조 열 수(첫 행 50칸 + 아래 행 1칸 = 51)까지
        assert_eq!(g[0].iter().position(|s| s == "1"), Some(51));
        assert_eq!(g[1].last().map(String::as_str), Some("end"));
    }

    #[test]
    fn rowspan_zero_reaches_group_end_and_stops_at_group_boundary() {
        // thead 의 rowspan 은 tbody 로 내려가지 않는다(브라우저와 같음), rowspan=0 은 묶음 끝까지
        let html = "<table><thead><tr><th rowspan=\"3\">H</th><th>I</th></tr></thead>\
                    <tbody><tr><td rowspan=\"0\">1</td><td>2</td></tr>\
                    <tr><td>3</td></tr><tr><td>4</td></tr></tbody>\
                    <tfoot><tr><td>f1</td><td>f2</td></tr></tfoot></table>";
        assert_eq!(
            grid(html),
            rows(&[
                &["H", "I"],
                &["1", "2"],
                &["", "3"],
                &["", "4"],
                &["f1", "f2"],
            ])
        );
    }

    #[test]
    fn empty_cells_keep_their_column_and_plain_tables_are_unchanged() {
        let html = "<table><tr><th>a</th><th>b</th><th>c</th></tr>\
                    <tr><td></td><td>2</td><td>3</td></tr>\
                    <tr><td>4</td><td></td><td>6</td></tr></table>";
        assert_eq!(
            grid(html),
            rows(&[&["a", "b", "c"], &["", "2", "3"], &["4", "", "6"]])
        );
    }

    #[test]
    fn span_values_are_read_like_browsers() {
        assert_eq!(parse_non_negative(" 2px"), Some(2));
        assert_eq!(parse_non_negative("+3"), Some(3));
        assert_eq!(parse_non_negative("-1"), None);
        assert_eq!(parse_non_negative("abc"), None);
        assert_eq!(parse_non_negative("99999999999999999999999999"), Some(usize::MAX));

        assert_eq!(colspan_of(None), 1);
        assert_eq!(colspan_of(Some("0")), 1);
        assert_eq!(colspan_of(Some("-4")), 1);
        assert_eq!(colspan_of(Some("x")), 1);
        assert_eq!(colspan_of(Some("3")), 3);
        assert_eq!(colspan_of(Some("100000")), 1000);

        assert_eq!(rowspan_of(None), 1);
        assert_eq!(rowspan_of(Some("-2")), 1);
        assert_eq!(rowspan_of(Some("0")), 65534);
        assert_eq!(rowspan_of(Some("2")), 2);
        assert_eq!(rowspan_of(Some("9999999")), 65534);
    }
}
