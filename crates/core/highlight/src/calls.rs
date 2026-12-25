//! 함수 호출 어림(2026-11-12): 강조 정의는 선언(`procedure Foo`·`def foo`)만 함수 이름으로 칠하고 호출(`WriteLn('x')`·`printf(…)`)은
//! 보통 글로 둔다. tree-sitter 언어는 호출도 함수 색이라 같은 코드가 언어마다 달라 보였다 — 코드 꼴 언어에서 보통 글 속 `이름(` 의
//! 이름을 [`TokenKind::MethodName`](함수 색)으로 칠한다. 키워드·문자열·주석은 이미 토큰이라 건드리지 않는다.
//!
//! 한계(어림): 델파이 형 변환 `Integer(x)`·C# `new Foo(` 도 함수 색이 된다. SQL·VB 처럼 `이름(` 이 함수가 아닐 때가 많은 언어는
//! 뺐다(표 [`CALL_LANGUAGES`]).

use std::ops::Range;

use crate::TokenKind;

/// 호출 어림을 쓰는 정의(이름).
const CALL_LANGUAGES: &[&str] = &[
    "Object Pascal",
    "Free Pascal",
    "DWScript",
    "Component Pascal",
    "C",
    "C++",
    "C#",
    "Objective-C",
    "Objective-C++",
    "Java",
    "Kotlin",
    "Swift",
    "Dart",
    "Scala",
    "Groovy",
    "PHP",
    "D",
    "Go",
    "Rust",
    "JavaScript",
    "TypeScript",
    "ActionScript",
    "Apex",
    "Arduino",
    "GLSL",
    "Solidity",
    "Zig",
    "V",
    "Odin",
    "Carbon",
    "Python",
];

/// `이름(` 꼴이지만 함수가 아닌 낱말(대소문자 무시) — 정의의 키워드 목록에 빠져 보통 글로 남은 제어문·연산자 키워드가 함수 색이
/// 되지 않게(2026-11-12 전수 점검: Kotlin·Scala·Python `switch (`, Go `while (`, Java·JS·Swift … `sizeof(`, 델파이 `return (`).
const NOT_CALLS: &[&str] = &[
    "if", "elif", "elseif", "else", "while", "for", "foreach", "until", "do", "switch", "case", "when", "match", "return", "yield", "await",
    "sizeof", "typeof", "alignof", "offsetof", "decltype", "nameof", "instanceof", "catch", "using", "lock", "fixed", "synchronized", "with",
    "and", "or", "not", "in", "is", "throw", "new", "delete",
];

/// 이 정의가 호출 어림을 쓰는가.
pub fn marks_calls(def_name: &str) -> bool {
    CALL_LANGUAGES.contains(&def_name)
}

/// `spans`(차례대로, 겹치지 않음) 사이 보통 글에서 `이름` 뒤(공백 건너)에 `(` 가 오는 이름을 `MethodName` 으로 끼워 넣는다.
/// `limit` 바이트 뒤는 보지 않는다(강조를 거기서 멈춘 큰 글).
pub(crate) fn mark_calls(code: &str, spans: Vec<(Range<usize>, TokenKind)>, limit: usize) -> Vec<(Range<usize>, TokenKind)> {
    let bytes = code.as_bytes();
    let limit = limit.min(code.len());
    let is_start = |c: char| c.is_alphabetic() || c == '_';
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = Vec::with_capacity(spans.len() + spans.len() / 4);
    let mut at = 0usize;
    let mut next = spans.into_iter().peekable();
    loop {
        let gap_end = next.peek().map_or(limit, |s| s.0.start).min(limit);
        if at < gap_end {
            let gap = &code[at..gap_end];
            let mut iter = gap.char_indices().peekable();
            let mut prev: Option<char> = None;
            while let Some((i, c)) = iter.next() {
                if is_start(c) && !prev.is_some_and(is_word) {
                    let mut end = i + c.len_utf8();
                    while let Some(&(j, d)) = iter.peek() {
                        if !is_word(d) {
                            break;
                        }
                        end = j + d.len_utf8();
                        iter.next();
                    }
                    // `(` 는 이 틈 안이거나, 바로 다음 토큰(기호)의 첫 글자
                    let mut k = at + end;
                    while k < bytes.len() && matches!(bytes[k], b' ' | b'\t') {
                        k += 1;
                    }
                    let paren = bytes.get(k) == Some(&b'(')
                        && (k < gap_end || next.peek().is_some_and(|s| s.0.start == k && s.1 == TokenKind::Symbol));
                    let word = &gap[i..end];
                    if paren && !NOT_CALLS.iter().any(|w| w.eq_ignore_ascii_case(word)) {
                        out.push((at + i..at + end, TokenKind::MethodName));
                    }
                    prev = gap[..end].chars().next_back();
                    continue;
                }
                prev = Some(c);
            }
        }
        match next.next() {
            Some(s) => {
                at = s.0.end;
                out.push(s);
            }
            None => break,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calls(lang: &str, code: &str) -> Vec<String> {
        let def = crate::for_language(lang).unwrap();
        def.highlight_code(code, usize::MAX)
            .into_iter()
            .filter(|(_, k)| *k == TokenKind::MethodName)
            .map(|(r, _)| code[r].trim().to_string())
            .collect()
    }

    #[test]
    fn pascal_and_c_calls() {
        let pas = "begin\n  WriteLn('a(b)', Format('%d', [5]));\n  Inc (i);\n  x := y;\n  // Foo(1)\nend;\n";
        assert_eq!(calls("pascal", pas), vec!["WriteLn", "Format", "Inc"]);
        let c = "int main(void) { printf(\"x(\"); return sizeof(int); }\n";
        assert_eq!(calls("c", c), vec!["main", "printf"]);
        // SQL 은 어림하지 않는다
        assert!(calls("sql", "insert into t (a) values (1);\n").is_empty());
    }
}
