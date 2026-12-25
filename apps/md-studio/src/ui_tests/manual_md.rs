//! 설명서 본문 읽기(검증 시험이 함께 쓰는 파서, docs/96 6절). 오탐을 줄이는 규칙을 한 곳에 모은다.
//!
//! - 코드 울타리(```·~~~) 안 줄은 통째로 뺀다.
//! - 인라인 코드(`…`, 여러 개 겹친 ``…`` 포함)는 `clean` 에서 지운다. `raw` 는 원문 그대로(단축키 괄호 안 코드를 읽을 때 쓴다).
//! - 링크 대상 `](…)` 은 `clean` 에서 지운다(링크 글자는 남는다). 표 셀은 줄 단위라 그대로 포함된다.

/// 본문 한 줄(울타리 밖).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Line {
    /// 1부터 센 원본 줄 번호.
    pub no: usize,
    pub raw: String,
    /// 인라인 코드·링크 대상을 지운 글.
    pub clean: String,
}

/// 울타리 밖 줄들.
pub(super) fn lines(text: &str) -> Vec<Line> {
    let mut out = Vec::new();
    let mut fence: Option<char> = None;
    for (i, raw) in text.lines().enumerate() {
        let t = raw.trim_start();
        let mark = if t.starts_with("```") {
            Some('`')
        } else if t.starts_with("~~~") {
            Some('~')
        } else {
            None
        };
        match (fence, mark) {
            (None, Some(c)) => {
                fence = Some(c);
                continue;
            }
            (Some(open), Some(c)) if open == c => {
                fence = None;
                continue;
            }
            (Some(_), _) => continue,
            _ => {}
        }
        out.push(Line { no: i + 1, raw: raw.to_string(), clean: clean(raw) });
    }
    out
}

/// 인라인 코드와 링크 대상을 지운다.
pub(super) fn clean(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '`' {
            let mut n = 0;
            while i + n < chars.len() && chars[i + n] == '`' {
                n += 1;
            }
            // 같은 길이의 닫는 묶음을 찾는다
            let mut j = i + n;
            let mut close = None;
            while j < chars.len() {
                if chars[j] == '`' {
                    let mut m = 0;
                    while j + m < chars.len() && chars[j + m] == '`' {
                        m += 1;
                    }
                    if m == n {
                        close = Some(j + m);
                        break;
                    }
                    j += m;
                } else {
                    j += 1;
                }
            }
            match close {
                Some(end) => i = end,
                None => {
                    // 닫히지 않은 백틱은 글자 그대로 둔다
                    out.extend(std::iter::repeat_n('`', n));
                    i += n;
                }
            }
            continue;
        }
        if chars[i] == ']' && chars.get(i + 1) == Some(&'(') {
            if let Some(rel) = chars[i + 2..].iter().position(|&c| c == ')') {
                out.push(']');
                i += 2 + rel + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// 글 안의 「…」 인용(안쪽 글).
pub(super) fn quotes(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(a) = rest.find('「') {
        let after = &rest[a + '「'.len_utf8()..];
        let Some(b) = after.find('」') else { break };
        out.push(after[..b].to_string());
        rest = &after[b + '」'.len_utf8()..];
    }
    out
}

/// 글에서 「…」 인용 부분(괄호 포함)을 뺀다.
pub(super) fn without_quotes(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('「') {
        out.push_str(&rest[..a]);
        let after = &rest[a..];
        match after.find('」') {
            Some(b) => rest = &after[b + '」'.len_utf8()..],
            None => {
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

/// 굵은 글(`**…**`) 조각과 그 뒤 글(원문 `raw` 기준).
pub(super) fn bolds(raw: &str) -> Vec<(String, &str)> {
    let mut out = Vec::new();
    let mut rest = raw;
    while let Some(a) = rest.find("**") {
        let after = &rest[a + 2..];
        let Some(b) = after.find("**") else { break };
        out.push((after[..b].to_string(), &after[b + 2..]));
        rest = &after[b + 2..];
    }
    out
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn fences_are_dropped_and_line_numbers_kept() {
        let text = "가\n```js\n단추\n```\n나\n~~~\n패널\n~~~\n다";
        let l = lines(text);
        assert_eq!(l.iter().map(|x| (x.no, x.raw.as_str())).collect::<Vec<_>>(), vec![(1, "가"), (5, "나"), (9, "다")]);
    }

    #[test]
    fn inline_code_and_link_targets_are_removed() {
        assert_eq!(clean("a `단추` b"), "a  b");
        assert_eq!(clean("a ``Ctrl+` `` b"), "a  b");
        assert_eq!(clean("[쪽](10-documents.md#앵커) 끝"), "[쪽] 끝");
        assert_eq!(clean("닫히지 않은 `코드"), "닫히지 않은 `코드");
        assert_eq!(clean("| `a` | 값 |"), "|  | 값 |");
    }

    #[test]
    fn quotes_and_bolds() {
        assert_eq!(quotes("「가」 나 「다…」"), vec!["가".to_string(), "다…".to_string()]);
        assert_eq!(without_quotes("가 「나」 다"), "가  다");
        let b = bolds("**A > B**(Ctrl+X) 와 **C**");
        assert_eq!(b[0], ("A > B".to_string(), "(Ctrl+X) 와 **C**"));
        assert_eq!(b[1].0, "C");
    }
}
