//! 제목 앵커(슬러그). 원본 `LumiMD.Toc` 의 앵커 규칙 — 목차를 지어 넣는 기능은 2026-11-12 뺐다(사용자 결정: 넣은 목차는
//! 제목을 고치면 낡는다, 편집 중 탐색은 목차 도구 창이 한다). 제목 번호의 「앵커 링크 따라 고치기」가 이 규칙을 쓴다.
//!
//! 앵커 규칙은 원본 미리보기(markdown-it-anchor 기본 slugify)의 것을 그대로 쓴다:
//! `encodeURIComponent(글자.trim().toLowerCase().replace(/\s+/g, '-'))`, 중복은 `-1`·`-2`….
//! 원본은 뷰어가 실제로 붙인 id 를 먼저 쓰고 없을 때만 계산했다. 여기 미리보기(`TextView`)는 id 를 알려 주지 않으므로
//! 늘 계산한다(손수 붙인 `{#아이디}`는 그대로 쓴다). 제목 글자는 페이지의 `getTokensText`처럼 표시를 걷어 낸 평문이 재료다.

use std::sync::LazyLock;

use regex::Regex;

use crate::lines::trim;

fn re(p: &str) -> Regex {
    Regex::new(p).expect("목차 패턴")
}

static STRIPS: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    vec![
        // 그림부터(링크보다 먼저 지워야 뒷부분이 링크로 남지 않는다). 대체 글자도 슬러그에 들지 않는다
        (re(r"!\[\[[^\]]*\]\]"), ""),
        (re(r"!\[[^\]]*\]\([^)]*\)"), ""),
        // 위키링크: [[대상|보일 글자]] → 보일 글자
        (re(r"\[\[[^\]|]*\|([^\]]*)\]\]"), "$1"),
        (re(r"\[\[([^\]]*)\]\]"), "$1"),
        // 각주 표시는 통째로(참조 링크보다 먼저: [^7][^16] 이 그 꼴에 걸린다)
        (re(r"\[\^[^\]]*\]"), ""),
        (re(r"\[([^\]]*)\]\([^)]*\)"), "$1"),
        (re(r"\[([^\]]*)\]\[[^\]]*\]"), "$1"),
        (re(r"<[^>]+>"), ""),
        // 짝이 맞는 강조만 걷는다
        (re(r"\*\*(.+?)\*\*"), "$1"),
        (re(r"__(.+?)__"), "$1"),
        (re(r"~~(.+?)~~"), "$1"),
        (re(r"==(.+?)=="), "$1"),
        (re(r"`(.+?)`"), "$1"),
        (re(r"\*(.+?)\*"), "$1"),
    ]
});

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

/// `(?<![A-Za-z0-9])_(.+?)_(?![A-Za-z0-9])` → `$1` (Rust 정규식에 앞뒤 보기가 없어 손으로 한다).
fn strip_underscore_emphasis(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '_' && (i == 0 || !is_word(chars[i - 1])) {
            // 가장 짧은 짝: 안쪽 한 글자 이상, 닫는 `_` 뒤가 낱말 글자가 아니다
            let close = (i + 2..chars.len()).find(|&j| chars[j] == '_' && chars.get(j + 1).is_none_or(|c| !is_word(*c)));
            if let Some(j) = close {
                out.extend(&chars[i + 1..j]);
                i = j + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// 제목 글자에서 인라인 표시를 걷어 낸 평문(원본 `MdHeadingPlainText`).
pub fn heading_plain_text(title: &str) -> String {
    let mut s = title.to_string();
    for (r, with) in STRIPS.iter() {
        s = r.replace_all(&s, *with).into_owned();
    }
    s = strip_underscore_emphasis(&s);
    trim(&s).to_string()
}

/// 자바스크립트 `\s`에 드는 글자(전각 공백·줄바꿈 없는 공백 포함).
fn is_js_space(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{FEFF}' | '\u{3000}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{1680}')
        || ('\u{2000}'..='\u{200A}').contains(&c)
}

fn encode_uri_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// 앵커 하나(중복 처리 전, `#` 없이). 로캘을 타지 않는 유니코드 소문자(JS `toLowerCase`와 같다).
pub fn slugify(plain: &str) -> String {
    let t = plain.trim_matches(is_js_space);
    let mut s = String::with_capacity(t.len());
    let mut was_space = false;
    for c in t.chars() {
        if is_js_space(c) {
            was_space = true;
            continue;
        }
        if was_space {
            s.push('-');
            was_space = false;
        }
        s.extend(c.to_lowercase());
    }
    encode_uri_component(&s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_follow_markdown_it_anchor() {
        assert_eq!(slugify("  Hello  World "), "hello-world");
        assert_eq!(slugify("개요"), "%EA%B0%9C%EC%9A%94");
        assert_eq!(slugify("1) A&B"), "1)-a%26b");
        assert_eq!(slugify("a\u{3000}b"), "a-b");
    }

    #[test]
    fn plain_text_strips_marks_like_the_page() {
        assert_eq!(heading_plain_text("**굵은** 제목"), "굵은 제목");
        assert_eq!(heading_plain_text("![그림](a.png) [링크](u) `코드`"), "링크 코드");
        assert_eq!(heading_plain_text("[[대상|보일 글]] 끝[^1][^2]"), "보일 글 끝");
        assert_eq!(heading_plain_text("snake_case_name 와 _기울임_"), "snake_case_name 와 기울임");
        assert_eq!(heading_plain_text("2 * 3"), "2 * 3");
    }
}
