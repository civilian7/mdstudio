//! 줄 단위 결과 → 편집기 편집 목록(원래 글 기준, 겹치지 않고 앞에서 뒤로 정렬된 바이트 범위 → 새 글).
//!
//! 원본은 `ReplaceLines`로 문서를 통째로 갈아 끼웠다(실행 취소 한 번). 여기는 **바뀐 줄만** 편집으로 넘긴다 —
//! 실행 취소는 여전히 한 번이고(편집기 `apply_edits`가 한 단위로 묶는다), 바뀌지 않은 줄의 북마크·접기가 제자리에 남는다.

use std::ops::Range;

/// 글의 줄마다 (내용 범위, 다음 줄 처음). 줄바꿈은 `\n`·`\r\n`·`\r`. 빈 글은 줄 하나(빈 줄).
pub fn line_spans(text: &str) -> Vec<(Range<usize>, usize)> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let (mut start, mut i) = (0, 0);
    while i < b.len() {
        if b[i] == b'\n' || b[i] == b'\r' {
            let end = i;
            if b[i] == b'\r' && i + 1 < b.len() && b[i + 1] == b'\n' {
                i += 1;
            }
            out.push((start..end, i + 1));
            start = i + 1;
        }
        i += 1;
    }
    out.push((start..text.len(), text.len()));
    out
}

/// 글의 줄 끝(첫 줄바꿈을 따른다, 줄바꿈이 없으면 `\n`). 자동 수정이 줄을 넣을 때 쓴다.
pub fn newline_of(text: &str) -> &'static str {
    match text.find(['\n', '\r']) {
        Some(i) if text.as_bytes()[i] == b'\r' => {
            if text.as_bytes().get(i + 1) == Some(&b'\n') {
                "\r\n"
            } else {
                "\r"
            }
        }
        _ => "\n",
    }
}

/// 줄마다 새 내용(`None` = 그 줄을 지운다)을 편집 목록으로. `new`는 줄 수가 같아야 한다(짧으면 나머지는 그대로).
pub fn edits_from_lines(text: &str, new: &[Option<String>]) -> Vec<(Range<usize>, String)> {
    let spans = line_spans(text);
    let mut out: Vec<(Range<usize>, String)> = Vec::new();
    let last = spans.len().saturating_sub(1);
    for (i, (content, next)) in spans.iter().enumerate() {
        let Some(slot) = new.get(i) else { break };
        match slot {
            Some(s) if s.as_str() != &text[content.clone()] => out.push((content.clone(), s.clone())),
            Some(_) => {}
            None if i < last => out.push((content.start..*next, String::new())),
            // 마지막 줄을 지우면 남는 마지막 줄 뒤의 줄바꿈부터 끝까지 지운다(그 사이 줄들의 지우기 편집은 이것에 합친다)
            None => {
                let kept = (0..i).rev().find(|&k| new.get(k).is_some_and(Option::is_some));
                let from = kept.map_or(0, |k| spans[k].0.end);
                while out.last().is_some_and(|(r, _)| r.start >= from) {
                    out.pop();
                }
                out.push((from..text.len(), String::new()));
            }
        }
    }
    out
}

/// 줄 `first..=last`를 `lines`로 바꾸는 편집 하나(줄바꿈은 `\n`).
pub fn replace_lines(text: &str, first: usize, last: usize, lines: &[String]) -> Option<(Range<usize>, String)> {
    let spans = line_spans(text);
    let from = spans.get(first)?.0.start;
    let to = spans.get(last.max(first))?.0.end;
    Some((from..to, lines.join("\n")))
}

/// 편집을 글에 적용한다(시험·미리 보기용). 편집은 정렬돼 있고 겹치지 않아야 한다.
pub fn apply(text: &str, edits: &[(Range<usize>, String)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (r, s) in edits {
        out.push_str(&text[at..r.start]);
        out.push_str(s);
        at = r.end;
    }
    out.push_str(&text[at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str, new: &[Option<&str>]) -> String {
        let new: Vec<Option<String>> = new.iter().map(|o| o.map(str::to_string)).collect();
        apply(text, &edits_from_lines(text, &new))
    }

    #[test]
    fn changes_and_drops_lines() {
        assert_eq!(run("a\nb\nc", &[Some("a"), Some("B"), Some("c")]), "a\nB\nc");
        assert_eq!(run("a\nb\nc", &[Some("a"), None, Some("c")]), "a\nc");
        assert_eq!(run("a\nb\nc", &[Some("a"), Some("b"), None]), "a\nb");
        assert_eq!(run("a\nb\nc", &[Some("a"), None, None]), "a");
        assert_eq!(run("a\r\nb\r\nc", &[Some("a"), None, Some("x")]), "a\r\nx");
    }

    #[test]
    fn spans_and_replace() {
        assert_eq!(line_spans("a\n"), vec![(0..1, 2), (2..2, 2)]);
        let e = replace_lines("x\ny\nz", 1, 1, &["1".into(), "2".into()]).unwrap();
        assert_eq!(apply("x\ny\nz", &[e]), "x\n1\n2\nz");
    }
}
