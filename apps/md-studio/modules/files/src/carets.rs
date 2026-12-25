//! 파일마다 저장할 때의 캐럿 자리(원본 `TMdSettings.RememberCaret`·`TryCaretPlace`, `LumiMD.Settings.pas` 2078~2137줄,
//! `md.caretPlaces`). 저장할 때 적고, 그 파일을 다시 열면 그 자리로 간다(`LumiMD.DocumentService.pas` 838~852·1615~1625줄).
//!
//! - 줄·칸은 1부터(원본과 같다). 칸은 글자 수(바이트가 아니다).
//! - 첫 줄 첫 칸은 담지 않는다(「아직 아무 데도 가지 않았다」와 같다) — 있던 자리만 지운다.
//! - 가장 최근이 맨 앞, 같은 파일은 하나(Windows 는 대소문자 무시), 최대 [`MAX`]개.

use serde::{Deserialize, Serialize};

/// 기억할 파일 수(원본 `MD_CARET_MAX`).
pub const MAX: usize = 200;

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct CaretPlace {
    pub path: String,
    pub line: usize,
    pub column: usize,
}

fn same_path(a: &str, b: &str) -> bool {
    if cfg!(windows) { a.to_lowercase() == b.to_lowercase() } else { a == b }
}

/// 저장할 때: 그 파일의 자리를 맨 앞에 둔다(1:1 이면 지우기만).
pub fn remember(list: &mut Vec<CaretPlace>, path: &str, line: usize, column: usize) {
    if path.is_empty() {
        return;
    }
    list.retain(|p| !same_path(&p.path, path));
    if line <= 1 && column <= 1 {
        return;
    }
    list.insert(0, CaretPlace { path: path.to_string(), line: line.max(1), column: column.max(1) });
    list.truncate(MAX);
}

/// 열 때: 기억한 (줄, 칸).
pub fn find(list: &[CaretPlace], path: &str) -> Option<(usize, usize)> {
    list.iter().find(|p| same_path(&p.path, path)).map(|p| (p.line, p.column))
}

/// 바이트 자리 → (줄, 칸), 1부터. 칸은 줄 머리부터 센 글자 수 + 1.
pub fn line_column(text: &str, offset: usize) -> (usize, usize) {
    let mut at = offset.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    let head = text[..at].rfind('\n').map_or(0, |i| i + 1);
    (text[..at].matches('\n').count() + 1, text[head..at].chars().count() + 1)
}

/// (줄, 칸) → 바이트 자리. 줄이 모자라면 글 끝, 칸이 줄보다 길면 줄 끝(파일이 바깥에서 바뀌었을 수 있다).
pub fn offset_of(text: &str, line: usize, column: usize) -> usize {
    let mut start = 0;
    for _ in 1..line.max(1) {
        match text[start..].find('\n') {
            Some(i) => start += i + 1,
            None => return text.len(),
        }
    }
    let end = text[start..].find('\n').map_or(text.len(), |i| start + i);
    let line_text = text[start..end].strip_suffix('\r').unwrap_or(&text[start..end]);
    start + line_text.char_indices().nth(column.saturating_sub(1)).map_or(line_text.len(), |(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remember_keeps_newest_first_without_duplicates() {
        let mut l = Vec::new();
        remember(&mut l, "C:/a.md", 3, 2);
        remember(&mut l, "C:/b.md", 5, 1);
        remember(&mut l, "C:/a.md", 7, 4);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].path, "C:/a.md");
        assert_eq!(find(&l, "C:/a.md"), Some((7, 4)));
        if cfg!(windows) {
            assert_eq!(find(&l, "C:/A.MD"), Some((7, 4)));
        }
        // 첫 줄 첫 칸은 지우기만
        remember(&mut l, "C:/b.md", 1, 1);
        assert_eq!(find(&l, "C:/b.md"), None);
        for i in 0..(MAX + 10) {
            remember(&mut l, &format!("C:/{i}.md"), 2, 2);
        }
        assert_eq!(l.len(), MAX);
    }

    #[test]
    fn line_column_round_trips_with_korean_and_crlf() {
        let t = "첫 줄\r\n둘째 줄 가나다\n셋";
        let at = t.find("가나").unwrap();
        assert_eq!(line_column(t, at), (2, 6));
        assert_eq!(offset_of(t, 2, 6), at);
        assert_eq!(offset_of(t, 1, 99), "첫 줄".len());
        assert_eq!(offset_of(t, 9, 1), t.len());
        assert_eq!(line_column(t, 0), (1, 1));
    }
}
