//! 린트 규칙 끄기 주석 문법(`// lumi-disable…`). ESLint 의 `eslint-disable-*`와 같은 꼴이다.

use std::ops::Range;

/// 이 줄에서 끄기.
pub const DISABLE_LINE: &str = "lumi-disable-line";
/// 다음 줄에서 끄기.
pub const DISABLE_NEXT_LINE: &str = "lumi-disable-next-line";
/// 이 문장(또는 다음 문장)에서 끄기.
pub const DISABLE: &str = "lumi-disable";

/// 억제 주석 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Line,
    NextLine,
    Statement,
}

/// 읽은 끄기 주석: (범위, 규칙 이름과 `body` 안 바이트 범위들).
pub type ParsedDirective = (Scope, Vec<(String, Range<usize>)>);

/// 주석 글(`//` 뒤)을 억제 주석으로 읽는다. 규칙 이름은 `body` 안의 바이트 범위와 함께.
pub fn parse_directive(body: &str) -> Option<ParsedDirective> {
    let lead = body.len() - body.trim_start().len();
    let body = body.trim_start();
    let (scope, rest) = if let Some(r) = body.strip_prefix(DISABLE_NEXT_LINE) {
        (Scope::NextLine, r)
    } else if let Some(r) = body.strip_prefix(DISABLE_LINE) {
        (Scope::Line, r)
    } else {
        (Scope::Statement, body.strip_prefix(DISABLE)?)
    };
    // `lumi-disabled` 같은 다른 낱말은 아니다.
    if rest.chars().next().is_some_and(|c| !c.is_whitespace() && c != ',') {
        return None;
    }
    let base = lead + (body.len() - rest.len());
    let rest = rest.split(" --").next().unwrap_or_default();
    let mut rules = Vec::new();
    let mut start: Option<usize> = None;
    for (i, c) in rest.char_indices().chain(std::iter::once((rest.len(), ' '))) {
        let sep = c == ',' || c.is_whitespace();
        match (sep, start) {
            (true, Some(s)) => {
                rules.push((rest[s..i].to_string(), base + s..base + i));
                start = None;
            }
            (false, None) => start = Some(i),
            _ => {}
        }
    }
    Some((scope, rules))
}
