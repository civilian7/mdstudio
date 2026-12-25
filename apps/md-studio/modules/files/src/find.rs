//! 문서 안 찾기 결과 목록(원본 `LumiMD.FindInDocFrame`·`FindResultList`의 순수 부분): 찾은 자리를 줄 목록으로.
//!
//! - 줄마다 한 항목(그 줄의 모든 일치 범위를 함께), 미리 보기는 앞뒤 공백을 걷은 줄(길면 첫 일치 둘레만).
//! - 대소문자 무시는 **글자 단위**로 견준다(바이트 위치가 원문과 어긋나지 않게: 소문자로 바꾸면 길이가 바뀌는 글자가 있다).
//! - 낱말 단위: 앞뒤가 글자·숫자·`_` 가 아니어야 한다.

use std::ops::Range;

/// 한 줄 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocHit {
    /// 줄 번호(0부터).
    pub line: usize,
    /// 그 줄 첫 일치의 문서 안 바이트 범위(편집기에서 고를 때).
    pub first: Range<usize>,
    /// 일치 수.
    pub count: usize,
    pub preview: String,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn eq_char(a: char, b: char, case: bool) -> bool {
    if case { a == b } else { a == b || a.to_lowercase().eq(b.to_lowercase()) }
}

/// `line` 안에서 `needle` 이 나오는 바이트 범위들.
fn find_in_line(line: &str, needle: &[char], case: bool, word: bool) -> Vec<Range<usize>> {
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let mut out = Vec::new();
    let n = needle.len();
    if n == 0 || chars.len() < n {
        return out;
    }
    let mut i = 0;
    while i + n <= chars.len() {
        if (0..n).all(|k| eq_char(chars[i + k].1, needle[k], case)) {
            let start = chars[i].0;
            let end = chars.get(i + n).map_or(line.len(), |c| c.0);
            let before_ok = i == 0 || !is_word(chars[i - 1].1);
            let after_ok = i + n == chars.len() || !is_word(chars[i + n].1);
            if !word || (before_ok && after_ok) {
                out.push(start..end);
                i += n;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// 미리 보기: 앞뒤 공백을 걷고, 200글자 넘으면 첫 일치 40글자 앞부터.
fn preview(line: &str, first: &Range<usize>) -> String {
    let trimmed = line.trim();
    if trimmed.chars().count() <= 200 {
        return trimmed.to_string();
    }
    let lead_chars = line[..first.start].chars().count();
    let skip = lead_chars.saturating_sub(40);
    let s: String = line.chars().skip(skip).take(200).collect();
    format!("{}{}…", if skip > 0 { "…" } else { "" }, s.trim())
}

/// 글 전체에서 찾는다(LF 글). 결과 줄 수 상한 `max`.
pub fn find_in_text(text: &str, query: &str, case: bool, word: bool, max: usize) -> Vec<DocHit> {
    let needle: Vec<char> = query.chars().collect();
    find_in_text_with(text, max, |line| find_in_line(line, &needle, case, word))
}

/// 줄마다 일치 범위를 내는 함수로 찾는다(와일드카드·정규식 — 원본 `MdCollectFindLines`: 줄마다 한 항목, 수는 센다).
/// `find` 는 한 줄(줄 끝 `\n` 없음)을 받아 그 줄 안 바이트 범위를 앞에서부터 낸다.
pub fn find_in_text_with(text: &str, max: usize, find: impl Fn(&str) -> Vec<Range<usize>>) -> Vec<DocHit> {
    let mut out = Vec::new();
    let mut offset = 0;
    for (ln, line) in text.split('\n').enumerate() {
        let ranges = find(line);
        if let Some(first) = ranges.first() {
            out.push(DocHit {
                line: ln,
                first: offset + first.start..offset + first.end,
                count: ranges.len(),
                preview: preview(line, first),
            });
            if out.len() >= max {
                break;
            }
        }
        offset += line.len() + 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_per_line_with_case_and_word_rules() {
        let text = "Alpha beta\n  alphabet ALPHA\n없음\n한글 알파 알파";
        let hits = find_in_text(text, "alpha", false, false, 100);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].line, 0);
        assert_eq!(&text[hits[0].first.clone()], "Alpha");
        assert_eq!(hits[1].count, 2);
        assert_eq!(hits[1].preview, "alphabet ALPHA", "앞뒤 공백을 걷는다");
        let word = find_in_text(text, "alpha", false, true, 100);
        assert_eq!(word.iter().map(|h| h.count).collect::<Vec<_>>(), vec![1, 1], "alphabet 은 낱말이 아니다");
        let case = find_in_text(text, "ALPHA", true, false, 100);
        assert_eq!(case.len(), 1);
        let ko = find_in_text(text, "알파", false, false, 100);
        assert_eq!(ko[0].count, 2);
        assert_eq!(&text[ko[0].first.clone()], "알파");
        assert_eq!(find_in_text(text, "a", false, false, 1).len(), 1, "상한");
        assert!(find_in_text(text, "", false, false, 10).is_empty());
    }

    #[test]
    fn custom_line_finder_keeps_per_line_rows() {
        let text = "ab ab\n  cab\nx";
        let hits = find_in_text_with(text, 10, |l| l.match_indices("ab").map(|(i, s)| i..i + s.len()).collect());
        assert_eq!(hits.len(), 2);
        assert_eq!((hits[0].line, hits[0].count, hits[0].first.clone()), (0, 2, 0..2));
        assert_eq!((hits[1].line, hits[1].count), (1, 1));
        assert_eq!(&text[hits[1].first.clone()], "ab", "문서 기준 바이트 범위");
    }
}
