//! 숫자 리터럴 보강(2026-11-12 전수 점검): 강조 정의 대부분은 숫자를 글자 집합 `.0123456789`(델파이 `Set`)으로만 고른다 — 집합 뒤에
//! 글자가 붙으면(지수 `1.5e-3`·접미사 `10UL`·`2.5f`·`3L`·`7u8`, 밑줄 `1_000`) 숫자 토큰이 되지 못하고 보통 글로 남았다. 16진
//! (`0x1F`)·2진(`0b101`)이 없는 정의(Python·SQL …)도 같다. tree-sitter 언어(Rust·JS·Go …)는 모두 숫자 색이라 언어마다 달라
//! 보였다 — 보통 글·기호(`.`·`+`·`-`)·숫자 토큰으로만 이뤄진 숫자 꼴을 [`TokenKind::Number`] 하나로 칠한다. 문자열·주석·키워드·
//! 이름과 겹치면 건드리지 않는다.
//!
//! 숫자 꼴: `0x…`·`0b…`·`0o…` | 숫자(`_` 허용) [`.`숫자] [`e`[±]숫자] | `.`숫자 …, 뒤에 붙은 영숫자 접미사까지. 앞 글자가 낱말
//! 글자(`x1`)거나 `.` 앞이 낱말(`t.0`)이면 숫자가 아니다.

use std::ops::Range;

use crate::TokenKind;

/// 보강하지 않는 정의: 글·로그·문서 꼴(날짜·판 번호가 이미 제 규칙으로 칠해지거나, 숫자를 칠하면 시끄럽다).
const SKIP: &[&str] =
    &["Text", "Text Simple", "Markdown", "Log file", "Rich Text Format", "MIME", "Git", "Diff", "HTTP", "Registry", "EBNF", "G-code"];

/// 이 정의에 숫자 보강을 쓰는가.
pub(crate) fn marks_numbers(def_name: &str) -> bool {
    !SKIP.contains(&def_name)
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `at` 에서 시작하는 숫자 꼴의 끝(바이트). 숫자 꼴이 아니면 `None`.
fn scan(bytes: &[u8], at: usize) -> Option<usize> {
    let n = bytes.len();
    let digit = |j: usize| j < n && bytes[j].is_ascii_digit();
    let mut j = at;
    if bytes[j] == b'0' && j + 2 < n && matches!(bytes[j + 1], b'x' | b'X' | b'b' | b'B' | b'o' | b'O') && bytes[j + 2].is_ascii_hexdigit() {
        j += 2;
        while j < n && (bytes[j].is_ascii_hexdigit() || bytes[j] == b'_') {
            j += 1;
        }
    } else {
        while j < n && (bytes[j].is_ascii_digit() || (j > at && bytes[j] == b'_')) {
            j += 1;
        }
        if j < n && bytes[j] == b'.' && digit(j + 1) {
            j += 1;
            while j < n && (bytes[j].is_ascii_digit() || bytes[j] == b'_') {
                j += 1;
            }
        }
        if j == at {
            return None;
        }
        if j < n && matches!(bytes[j], b'e' | b'E') {
            let mut k = j + 1;
            if k < n && matches!(bytes[k], b'+' | b'-') {
                k += 1;
            }
            if digit(k) {
                j = k;
                while digit(j) {
                    j += 1;
                }
            }
        }
    }
    // 접미사(`UL`·`f`·`u8`·`px` …)
    while j < n && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
        j += 1;
    }
    Some(j)
}

/// 숫자 꼴을 찾아 `Number` 로 칠한다. `spans` 는 차례대로·겹치지 않음. `limit` 바이트 뒤는 보지 않는다.
pub(crate) fn mark_numbers(code: &str, spans: Vec<(Range<usize>, TokenKind)>, limit: usize) -> Vec<(Range<usize>, TokenKind)> {
    let bytes = code.as_bytes();
    let limit = limit.min(code.len());
    // 숫자 꼴을 덮을 수 있는 토큰: 숫자 자신과 숫자 안에 오는 기호
    let soft = |r: &Range<usize>, k: TokenKind| match k {
        TokenKind::Number | TokenKind::HexNumber => true,
        TokenKind::Symbol => code[r.clone()].bytes().all(|b| matches!(b, b'.' | b'+' | b'-')),
        _ => false,
    };
    let mut found: Vec<Range<usize>> = Vec::new();
    let mut first = 0usize; // 아직 지나지 않은 첫 토큰
    let mut i = 0usize;
    while i < limit {
        let b = bytes[i];
        let starts = b.is_ascii_digit() || (b == b'.' && bytes.get(i + 1).is_some_and(u8::is_ascii_digit));
        if !starts || !code.is_char_boundary(i) {
            i += 1;
            continue;
        }
        let mut before = code[..i].chars().rev();
        let prev = before.next();
        let member = prev == Some('.') && before.next().is_some_and(is_word);
        if prev.is_some_and(is_word) || member || (b == b'.' && prev.is_some_and(|c| matches!(c, ')' | ']' | '.'))) {
            // 낱말 안(`x1`·`t.0`): 낱말 끝까지 건너뛴다
            i += 1;
            while i < limit && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            continue;
        }
        let Some(end) = scan(bytes, i) else {
            i += 1;
            continue;
        };
        let next_word = code[end..].chars().next().is_some_and(is_word);
        while first < spans.len() && spans[first].0.end <= i {
            first += 1;
        }
        let overlapping = spans[first..].iter().take_while(|(r, _)| r.start < end);
        let mut ok = !next_word;
        let mut inside_one = false;
        for (r, k) in overlapping {
            if !soft(r, *k) {
                ok = false;
                break;
            }
            if matches!(k, TokenKind::Number | TokenKind::HexNumber) && r.start <= i && end <= r.end {
                inside_one = true;
            }
        }
        if ok && !inside_one {
            found.push(i..end);
        }
        i = end.max(i + 1);
    }
    if found.is_empty() {
        return spans;
    }
    let mut out = Vec::with_capacity(spans.len() + found.len());
    let mut lit = found.iter().peekable();
    for (r, k) in spans {
        // 이 토큰보다 앞에서 끝나는 숫자 꼴은 먼저 넣는다
        let mut start = r.start;
        while let Some(l) = lit.peek() {
            if l.start >= r.end {
                break;
            }
            if l.end <= start {
                out.push(((*l).clone(), TokenKind::Number));
                lit.next();
                continue;
            }
            // 겹친다: 앞 조각만 남기고 숫자 꼴을 넣는다
            if start < l.start {
                out.push((start..l.start, k));
            }
            out.push(((*l).clone(), TokenKind::Number));
            start = start.max(l.end);
            lit.next();
        }
        if start < r.end {
            // 앞에서 넣은 숫자 꼴과 겹치는 뒤 토큰은 그 뒤부터
            let s = out.last().map_or(start, |(last, _)| start.max(last.end));
            if s < r.end {
                out.push((s..r.end, k));
            }
        }
    }
    out.extend(lit.map(|l| (l.clone(), TokenKind::Number)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbers(lang: &str, code: &str) -> Vec<String> {
        let def = crate::for_language(lang).unwrap();
        def.highlight_code(code, usize::MAX)
            .into_iter()
            .filter(|(_, k)| matches!(k, TokenKind::Number | TokenKind::HexNumber))
            .map(|(r, _)| code[r].to_string())
            .collect()
    }

    #[test]
    fn exponents_suffixes_and_bases_are_numbers() {
        let code = "x = 1.5e-3 + 10UL + 0x1F + 1_000 + 2.5f + 3L + 1e10 + .5 + 0b101 + 7u8;\n";
        let want = ["1.5e-3", "10UL", "0x1F", "1_000", "2.5f", "3L", "1e10", ".5", "0b101", "7u8"];
        for lang in ["c", "cpp", "csharp", "java", "kotlin", "swift", "go", "python", "ruby", "javascript", "typescript", "dart", "scala", "r", "lua", "d"] {
            assert_eq!(numbers(lang, code), want, "{lang}");
        }
    }

    #[test]
    fn not_numbers() {
        // 이름 안의 숫자·멤버 번호·범위·문자열·주석
        assert!(numbers("c", "int x1 = a2; f(x2e5); // 15\nchar *s = \"12\";\n").is_empty());
        assert_eq!(numbers("pascal", "for I := 1..3 do X := #13#10 + $FF;\n"), ["1..3", "#13#10", "$FF"]);
        assert_eq!(numbers("python", "a = [1, 2.0]\nb = obj.x1\n"), ["1", "2.0"]);
    }
}
