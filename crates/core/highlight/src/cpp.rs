//! C++ 정의 보정(2026-11-12 전수 점검): 델파이 C++ 정의는 `#include <vector>` 의 `<…>` 를 문자열로 칠하려고 **어디서나** `<` 를
//! 문자열 범위로 연다 — `std::vector<int>`·`template <typename T>`·`a<b` 의 `int`·`typename`·`b` 가 문자열 색이 됐다. 또 지시어가
//! 낱말 하나(`#include`)에서 끝나 C 정의(줄 전체가 지시어)와 달랐다.
//!
//! - `#` 으로 시작하는 줄: `#` 부터 줄 끝(뒤 주석 앞)까지 지시어 하나 — C 정의와 같다.
//! - 지시어 줄 밖에서 `<` 바로 뒤에 온 문자열 토큰: 그 글을 다시 강조해 키워드·이름·숫자로 되돌린다.

use std::ops::Range;

use crate::{Definition, TokenKind};

/// 이 보정을 쓰는 정의.
pub(crate) fn applies(def_name: &str) -> bool {
    def_name == "C++"
}

fn is_comment(k: TokenKind) -> bool {
    matches!(
        k,
        TokenKind::Comment | TokenKind::CommentTagBang | TokenKind::CommentTagQuestion | TokenKind::CommentTagStar | TokenKind::CommentTagTodo
    )
}

pub(crate) fn fix(def: &Definition, code: &str, spans: Vec<(Range<usize>, TokenKind)>, limit: usize) -> Vec<(Range<usize>, TokenKind)> {
    let bytes = code.as_bytes();
    let limit = limit.min(code.len());
    // 지시어 줄의 지시어 범위
    let mut directives: Vec<Range<usize>> = Vec::new();
    let mut pos = 0usize;
    let mut si = 0usize;
    while pos < limit {
        let end = bytes[pos..].iter().position(|&b| b == b'\n' || b == b'\r').map_or(code.len(), |i| pos + i);
        let indent = code[pos..end].len() - code[pos..end].trim_start().len();
        let start = pos + indent;
        if bytes.get(start) == Some(&b'#') {
            while si < spans.len() && spans[si].0.end <= start {
                si += 1;
            }
            // 줄 뒤 주석(`// …`·`/* …`) 앞까지 — `#` 자리의 토큰이 주석이면(여러 줄 주석 안) 지시어가 아니다
            let comment = spans[si..].iter().take_while(|(r, _)| r.start < end).find(|(_, k)| is_comment(*k)).map(|(r, _)| r.start);
            let stop = comment.unwrap_or(end);
            let stop = start + code[start..stop].trim_end().len();
            if comment != Some(start) && stop > start {
                directives.push(start..stop);
            }
        }
        pos = end;
        if bytes.get(pos) == Some(&b'\r') {
            pos += 1;
        }
        if bytes.get(pos) == Some(&b'\n') {
            pos += 1;
        }
    }
    let in_directive = |r: &Range<usize>| {
        let i = directives.partition_point(|d| d.start <= r.start);
        i > 0 && r.end <= directives[i - 1].end
    };
    let mut out = Vec::with_capacity(spans.len());
    for (r, k) in spans {
        if in_directive(&r) && !is_comment(k) {
            continue;
        }
        let angle = k == TokenKind::String && r.start > 0 && bytes[r.start - 1] == b'<' && !matches!(bytes[r.start], b'"' | b'\'');
        if angle {
            let text = &code[r.clone()];
            out.extend(def.highlight_limited(text, usize::MAX).into_iter().map(|(s, k)| (r.start + s.start..r.start + s.end, k)));
        } else {
            out.push((r, k));
        }
    }
    out.extend(directives.into_iter().map(|d| (d, TokenKind::Directive)));
    out.sort_by_key(|(r, _)| r.start);
    out
}
