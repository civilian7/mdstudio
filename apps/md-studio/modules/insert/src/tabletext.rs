//! 표 ↔ 구분 글(TSV·CSV). 원본 `LumiMD.TableText`.
//!
//! - **자동으로 바꾸는 것은 탭뿐이다**(쉼표는 평범한 문장에도 흔하다). 쉼표 CSV 는 사용자가 「CSV를 표로」를 눌렀을 때만.
//! - 탭 글 자동 변환은 일부러 까다롭다: 두 행 이상, 모든 행의 칸 수가 같고 둘 이상, 모든 행의 첫 칸이 비지 않음(탭 들여쓰기 코드 거르기).
//! - 따옴표는 **칸의 첫 글자**일 때만 여는 표시다. 안에서는 구분자·줄바꿈도 글자, `""`는 따옴표 한 글자.
//! - 구분자 짐작: 탭 → 쉼표 → 세미콜론 중 모든 행 칸 수가 고른 것(칸이 많은 쪽, 같으면 앞 후보),
//!   없으면 첫 행 칸이 가장 많은 것. 앞 200줄로 고르고 못 고르면 전체를 본다.

use crate::table::{Align, Table};

const GUESS_SAMPLE_LINES: usize = 200;

/// 구분 글을 행·칸으로 읽는다. 따옴표가 닫히지 않았으면 `None`. 끝의 빈 줄은 행이 아니다.
pub fn parse_delimited(text: &str, delim: char) -> Option<Vec<Vec<String>>> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut in_quote = false;
    let mut cell_start = true;
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if in_quote {
            if c == '"' {
                if it.peek() == Some(&'"') {
                    cell.push('"');
                    it.next();
                    continue;
                }
                in_quote = false;
            } else {
                cell.push(c);
            }
            continue;
        }
        if c == '"' && cell_start {
            in_quote = true;
            cell_start = false;
            continue;
        }
        if c == delim {
            row.push(std::mem::take(&mut cell));
            cell_start = true;
            continue;
        }
        if c == '\n' {
            row.push(std::mem::take(&mut cell));
            rows.push(std::mem::take(&mut row));
            cell_start = true;
            continue;
        }
        cell.push(c);
        cell_start = false;
    }
    if in_quote {
        return None;
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    while rows.last().is_some_and(|r| r.len() == 1 && r[0].trim().is_empty()) {
        rows.pop();
    }
    Some(rows)
}

fn uniform_cols(rows: &[Vec<String>]) -> Option<usize> {
    let n = rows.first()?.len();
    rows.iter().all(|r| r.len() == n).then_some(n)
}

fn guess_in(text: &str) -> Option<char> {
    let (mut best_uniform, mut best_first) = (1usize, 1usize);
    let (mut result, mut fallback) = (None, None);
    for d in ['\t', ',', ';'] {
        let Some(rows) = parse_delimited(text, d) else { continue };
        if rows.is_empty() {
            continue;
        }
        if let Some(u) = uniform_cols(&rows)
            && u > best_uniform
        {
            best_uniform = u;
            result = Some(d);
        }
        if rows[0].len() > best_first {
            best_first = rows[0].len();
            fallback = Some(d);
        }
    }
    result.or(fallback)
}

/// 구분자 짐작(없으면 `None`).
pub fn guess_delimiter(text: &str) -> Option<char> {
    let cut = text.match_indices('\n').nth(GUESS_SAMPLE_LINES - 1).map(|(i, _)| i + 1);
    match cut {
        None => guess_in(text),
        Some(c) => guess_in(&text[..c]).or_else(|| guess_in(text)),
    }
}

fn rows_to_markdown(rows: &[Vec<String>]) -> String {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut t = Table { rows: rows.iter().map(|r| r.iter().map(|c| c.trim().to_string()).collect()).collect(), aligns: vec![Align::None; cols] };
    t.make_rect();
    t.to_markdown(true)
}

/// 붙여넣은 글이 탭으로 가른 표면 파이프 표로(아니면 `None`).
pub fn tabbed_text_to_table(text: &str) -> Option<String> {
    let rows = parse_delimited(text, '\t')?;
    if rows.len() < 2 || uniform_cols(&rows)? < 2 {
        return None;
    }
    if rows.iter().all(|r| r[0].trim().is_empty()) {
        return None;
    }
    let md = rows_to_markdown(&rows);
    (!md.is_empty()).then_some(md)
}

/// 고른 CSV·TSV 를 파이프 표로(구분자 짐작, 들쭉날쭉한 행은 빈칸으로 채움).
pub fn delimited_text_to_table(text: &str) -> Option<String> {
    let d = guess_delimiter(text)?;
    let rows = parse_delimited(text, d)?;
    if rows.is_empty() {
        return None;
    }
    let md = rows_to_markdown(&rows);
    (!md.is_empty()).then_some(md)
}

/// `<br>`·`<br/>`·`<BR />` → LF(표 칸 원문 → 보이는 글: TSV 복사, 그리드 표 편집).
pub fn br_to_lf(s: &str) -> String {
    let lower = s.to_ascii_lowercase();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if lower[i..].starts_with("<br") {
            let rest = &lower[i + 3..];
            let ws = rest.len() - rest.trim_start().len();
            let after = &rest[ws..];
            let close = if after.starts_with("/>") {
                Some(2)
            } else if after.starts_with('>') {
                Some(1)
            } else {
                None
            };
            if let Some(n) = close {
                out.push('\n');
                i += 3 + ws + n;
                continue;
            }
        }
        let ch = s[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn tsv_cell(c: &str) -> String {
    let s = br_to_lf(c);
    if s.contains(['\t', '\n', '"']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

/// 보이는 칸 글(줄바꿈 그대로) → 탭 글(엑셀 인용 규칙, 행은 CRLF). 그리드 표 편집의 복사.
pub fn rows_to_tsv(rows: &[Vec<String>]) -> String {
    rows.iter().map(|r| r.iter().map(|c| tsv_cell(c)).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\r\n")
}

/// 붙여넣을 글 → 덩어리(그리드 표 편집의 붙여넣기). 탭이 있으면 TSV(엑셀 복사), 탭이 없고 두 행 이상이 쉼표·세미콜론으로
/// 고르게 둘 이상 칸이면 CSV, 아니면 줄마다 한 칸(한 줄이면 칸 하나 — 문장 속 쉼표로 칸을 가르지 않는다).
/// 따옴표가 닫히지 않으면 글 그대로 칸 하나.
pub fn paste_rows(text: &str) -> Vec<Vec<String>> {
    if text.is_empty() {
        return Vec::new();
    }
    let csv = (!text.contains('\t'))
        .then(|| guess_delimiter(text))
        .flatten()
        .filter(|d| *d != '\t')
        .and_then(|d| parse_delimited(text, d))
        .filter(|rows| rows.len() >= 2 && uniform_cols(rows).is_some_and(|n| n >= 2));
    if let Some(rows) = csv {
        return rows;
    }
    parse_delimited(text, '\t').filter(|r| !r.is_empty()).unwrap_or_else(|| vec![vec![text.to_string()]])
}

/// 표 → 탭 글(엑셀 붙여넣기용). 행은 CRLF 로 잇는다.
pub fn table_to_tsv(t: &Table) -> String {
    t.rows.iter().map(|r| r.iter().map(|c| tsv_cell(c)).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn br_variants() {
        assert_eq!(br_to_lf("a<br>b<BR/>c<br />d<bra>"), "a\nb\nc\nd<bra>");
    }

    #[test]
    fn paste_rows_reads_excel_csv_and_plain_text() {
        let s = |rows: Vec<Vec<&str>>| rows.into_iter().map(|r| r.into_iter().map(String::from).collect::<Vec<_>>()).collect::<Vec<_>>();
        // 엑셀 복사(TSV, 인용 칸 안 줄바꿈)
        assert_eq!(paste_rows("a\tb\r\n\"줄\n바꿈\"\tc\r\n"), s(vec![vec!["a", "b"], vec!["줄\n바꿈", "c"]]));
        // 한 열 여러 행
        assert_eq!(paste_rows("x\r\ny\r\n"), s(vec![vec!["x"], vec!["y"]]));
        // 고른 CSV
        assert_eq!(paste_rows("이름,값\n가,1\n"), s(vec![vec!["이름", "값"], vec!["가", "1"]]));
        // 문장 한 줄의 쉼표는 칸을 가르지 않는다
        assert_eq!(paste_rows("하나, 둘"), s(vec![vec!["하나, 둘"]]));
        assert!(paste_rows("").is_empty());
        // 왕복
        assert_eq!(paste_rows(&rows_to_tsv(&s(vec![vec!["a\"b", "c\td"], vec!["e\nf", ""]]))), s(vec![vec!["a\"b", "c\td"], vec!["e\nf", ""]]));
    }
}
