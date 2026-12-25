//! 찾기 결과 바꾸기의 계획(원본 `FindResultList`는 읽기 전용 — 바꾸기는 MDStudio 에서 더한 것).
//!
//! 규칙:
//! - 바꾸기는 **계획 → 미리 보기 → 적용** 차례다. 계획은 글을 고치지 않고 줄마다 전·후와 편집(바이트 범위)을 낸다.
//! - 적용은 부르는 쪽이 한다: 열린 탭은 편집기에 편집 한 번으로 넣고(실행 취소 한 번), 열려 있지 않은 파일은 [`apply`] 로 고친 글을
//!   디스크에 쓴다(앱 `find_replace.rs`, 2026-11-15 — 탭을 열지 않는다). 이 모듈은 디스크를 건드리지 않는다.
//! - 찾기와 같은 맞추기: 정규식이 아니면 글 그대로, 낱말 단위면 앞뒤가 낱말 글자가 아니어야, 대소문자 무시 가능.
//! - 정규식이면 바꿀 글의 `$1`·`${name}` 을 푼다. 글 그대로면 `$` 도 그대로 넣는다.
//! - 한 줄 안에서만 맞춘다(찾기 결과가 줄 단위다). `keep_line` 이 거절한 줄(`line:`·`-낱말`)은 건드리지 않는다.

use std::collections::BTreeSet;
use std::ops::Range;

use regex::{NoExpand, Regex, RegexBuilder};

/// 찾을 말을 **어떻게 읽을 것인가**(원본 `LumiMD.DocTab` `TMdSearchMode`). 셋은 서로 배타다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchMode {
    /// 있는 그대로 — 특수 글자도 글자로 본다(원본 `msmPlain`).
    #[default]
    Plain,
    /// `*`·`?` 만 뜻이 있다(원본 `msmWildcard`).
    Wildcard,
    /// 정규식(원본 `msmRegex`).
    Regex,
}

/// 와일드카드 → 정규식 본문.
///
/// 원본 엔진 `TextEditor.Search.Wildcard` `WildCardToRegExpr` 의 뜻을 따른다:
/// - `*` → `.*`(한 줄 안 아무 글자 0개 이상, 탐욕),
/// - `?` → `.?`(**아무 글자 0개 또는 1개** — "정확히 한 글자"가 아니다. 원본이 그렇다).
///
/// 그 밖의 글자는 **모두 글자 그대로**(`regex::escape`). 원본은 `. \ | ( ) ^ $` 만 풀어 두고
/// `+ [ ] { }` 를 정규식 뜻 그대로 흘려보냈고(`a+` 가 「a 여럿」, `[x` 는 정규식 오류),
/// `#` 을 숫자 한 글자로 읽었다. 원본 화면 계약은 「`*` 와 `?` 만 뜻이 있다」(`TMdSearchMode`
/// 주석)라서 그 계약대로 고쳤다 — 와일드카드 무늬는 어떤 글이든 틀린 정규식이 되지 않는다.
pub fn wildcard_to_regex(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len() * 2);
    let mut buf = [0u8; 4];
    for c in pattern.chars() {
        match c {
            '*' => out.push_str(".*"),
            '?' => out.push_str(".?"),
            _ => out.push_str(&regex::escape(c.encode_utf8(&mut buf))),
        }
    }
    out
}

/// 찾을 무늬.
#[derive(Clone, Debug)]
pub struct Matcher {
    re: Regex,
    expand: bool,
}

impl Matcher {
    /// 무늬를 짓는다. 정규식이 틀리면 그 까닭.
    pub fn new(pattern: &str, case: bool, word: bool, regex: bool) -> Result<Self, String> {
        Self::with_mode(pattern, case, word, if regex { SearchMode::Regex } else { SearchMode::Plain })
    }

    /// 읽는 법을 골라 무늬를 짓는다. 바꿀 글의 `$1` 은 정규식일 때만 푼다(와일드카드에는 잡는 무리가 없다).
    pub fn with_mode(pattern: &str, case: bool, word: bool, mode: SearchMode) -> Result<Self, String> {
        if pattern.is_empty() {
            return Err("empty".into());
        }
        let body = match mode {
            SearchMode::Plain => regex::escape(pattern),
            SearchMode::Wildcard => wildcard_to_regex(pattern),
            SearchMode::Regex => pattern.to_string(),
        };
        // \b 는 유니코드 낱말 경계 — 한글 낱말도 낱말로 센다
        let body = if word { format!(r"\b(?:{body})\b") } else { body };
        let re = RegexBuilder::new(&body).case_insensitive(!case).multi_line(true).build().map_err(|e| e.to_string())?;
        Ok(Self { re, expand: mode == SearchMode::Regex })
    }

    /// 한 줄 안 일치 범위들(빈 일치는 뺀다).
    pub fn find_in(&self, line: &str) -> Vec<Range<usize>> {
        self.re.find_iter(line).filter(|m| !m.is_empty()).map(|m| m.range()).collect()
    }

    fn replace_one(&self, line: &str, range: Range<usize>, with: &str) -> String {
        if !self.expand {
            return with.to_string();
        }
        // 그 자리의 잡힌 무리로 바꿀 글을 푼다
        match self.re.captures_at(line, range.start) {
            Some(caps) if caps.get(0).is_some_and(|m| m.range() == range) => {
                let mut out = String::new();
                caps.expand(with, &mut out);
                out
            }
            _ => self.re.replace(&line[range], NoExpand(with)).into_owned(),
        }
    }
}

/// 바뀌는 줄 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineChange {
    /// 줄 번호(0부터).
    pub line: usize,
    pub before: String,
    pub after: String,
    /// 그 줄에서 바뀌는 수.
    pub count: usize,
}

/// 파일 하나의 계획.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilePlan {
    pub changes: Vec<LineChange>,
    /// 글 전체 기준 바이트 범위와 넣을 글(겹치지 않음, 앞에서부터).
    pub edits: Vec<(Range<usize>, String)>,
}

impl FilePlan {
    pub fn count(&self) -> usize {
        self.changes.iter().map(|c| c.count).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.edits.is_empty()
    }
}

/// 계획을 세운다. `only` 가 있으면 그 줄들만(사용자가 미리 보기에서 끈 줄은 빠진다).
pub fn plan(text: &str, m: &Matcher, with: &str, keep_line: impl Fn(&str) -> bool, only: Option<&BTreeSet<usize>>) -> FilePlan {
    let mut out = FilePlan::default();
    for (ln, (offset, line)) in lines(text).enumerate() {
        if only.is_none_or(|s| s.contains(&ln)) && keep_line(line) {
            let ranges = m.find_in(line);
            if !ranges.is_empty() {
                let mut after = String::with_capacity(line.len());
                let mut last = 0;
                for r in &ranges {
                    let new = m.replace_one(line, r.clone(), with);
                    after.push_str(&line[last..r.start]);
                    after.push_str(&new);
                    last = r.end;
                    out.edits.push((offset + r.start..offset + r.end, new));
                }
                after.push_str(&line[last..]);
                if after != line {
                    out.changes.push(LineChange { line: ln, before: line.to_string(), after, count: ranges.len() });
                } else {
                    // 바꿔도 같은 글이면 편집도 빼낸다
                    let n = ranges.len();
                    out.edits.truncate(out.edits.len() - n);
                }
            }
        }
    }
    out
}

/// 줄마다 (글 전체 기준 시작 바이트, 줄 끝 글자를 뺀 줄). 줄 끝은 `\n`·`\r\n`·홀로 선 `\r` 모두(문서 모듈이 열 때 맞추는 규칙과
/// 같다 — 디스크 원문을 그대로 계획해도 줄 번호가 편집기와 같다). 줄 끝 글자는 줄에 들지 않으므로 편집 범위에도 들지 않는다 —
/// 바꾸지 않은 줄의 줄 끝(섞여 있어도)은 [`apply`] 뒤에도 바이트 그대로다(재점검 4, 2026-11-15).
fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let b = text.as_bytes();
    let mut next = Some(0usize);
    std::iter::from_fn(move || {
        let from = next?;
        match b[from..].iter().position(|&c| c == b'\n' || c == b'\r') {
            Some(k) => {
                let end = from + k;
                next = Some(end + if b[end] == b'\r' && b.get(end + 1) == Some(&b'\n') { 2 } else { 1 });
                Some((from, &text[from..end]))
            }
            None => {
                next = None;
                Some((from, &text[from..]))
            }
        }
    })
}

/// **하나 바꾸기**(원본 `LumiMD.SourceFind` `MdSourceReplace(AAll=False)`): `from`(바이트) 자리 또는 그 뒤의 첫 일치,
/// 없으면 맨 앞부터 한 바퀴 돌아 첫 일치. 돌려주는 것은 (글 전체 기준 범위, 넣을 글).
///
/// 부르는 쪽은 `from` 에 **고른 글의 머리**를 넘긴다 — 원본이 「고른 것이 있으면 그 머리로 캐럿을 되돌린다」로
/// 지금 강조된 일치를 건너뛰지 않게 한 규칙이다. `keep_line` 이 거절한 줄(`line:`·`-낱말`)은 건너뛴다.
pub fn replace_next(text: &str, m: &Matcher, with: &str, keep_line: impl Fn(&str) -> bool, from: usize) -> Option<(Range<usize>, String)> {
    let mut first: Option<(Range<usize>, String)> = None;
    for (offset, line) in lines(text) {
        if keep_line(line) {
            for r in m.find_in(line) {
                let abs = offset + r.start..offset + r.end;
                if abs.start >= from {
                    return Some((abs, m.replace_one(line, r, with)));
                }
                if first.is_none() {
                    first = Some((abs, m.replace_one(line, r, with)));
                }
            }
        }
    }
    first
}

/// 계획을 글에 적용한 결과(열려 있지 않은 파일을 디스크에서 고칠 때·시험 — 열린 탭은 편집기에 편집으로 넣는다).
pub fn apply(text: &str, plan: &FilePlan) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (r, new) in &plan.edits {
        out.push_str(&text[last..r.start]);
        out.push_str(new);
        last = r.end;
    }
    out.push_str(&text[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 재점검 4(2026-11-15): 디스크 원문(줄 끝이 섞인 글)을 그대로 계획한다 — 줄 번호는 `\n`·`\r\n`·홀로 선 `\r` 을 모두 줄 끝으로
    /// 세고(편집기와 같다), 바꾸지 않은 곳은 줄 끝까지 바이트 그대로 남는다.
    #[test]
    fn mixed_line_endings_stay_byte_for_byte() {
        let m = Matcher::new("old", true, false, false).unwrap();
        let text = "old a\r\nkeep\nold b\rkeep\r\n\r\nold c";
        let p = plan(text, &m, "새것", |_| true, None);
        assert_eq!(p.changes.iter().map(|c| (c.line, c.before.as_str())).collect::<Vec<_>>(), [(0, "old a"), (2, "old b"), (5, "old c")]);
        assert_eq!(apply(text, &p), "새것 a\r\nkeep\n새것 b\rkeep\r\n\r\n새것 c");
        // 줄을 골라도 같은 번호
        let only = BTreeSet::from([2]);
        assert_eq!(apply(text, &plan(text, &m, "x", |_| true, Some(&only))), "old a\r\nkeep\nx b\rkeep\r\n\r\nold c");
        // 줄 끝 글자는 줄에 들지 않는다(`$` 정규식이 `\r` 앞에서 맞는다)
        let end = Matcher::new("a$", true, false, true).unwrap();
        assert_eq!(apply("a\r\na\ra\n", &plan("a\r\na\ra\n", &end, "b", |_| true, None)), "b\r\nb\rb\n");
        // LF 뿐인 글은 예전과 같다(마지막 빈 줄 포함)
        assert_eq!(lines("a\nb\n").collect::<Vec<_>>(), [(0, "a"), (2, "b"), (4, "")]);
        assert_eq!(replace_next(text, &m, "x", |_| true, 3), Some((12..15, "x".to_string())));
    }

    #[test]
    fn literal_case_insensitive() {
        let m = Matcher::new("foo", false, false, false).unwrap();
        let p = plan("a Foo b\nno\nfoo foo $1", &m, "bar$1", |_| true, None);
        assert_eq!(p.count(), 3);
        assert_eq!(apply("a Foo b\nno\nfoo foo $1", &p), "a bar$1 b\nno\nbar$1 bar$1 $1");
        assert_eq!(p.changes[1].line, 2);
    }

    #[test]
    fn regex_groups_and_word() {
        let m = Matcher::new(r"(\d+)원", true, false, true).unwrap();
        let p = plan("값 100원, 2000원", &m, "₩$1", |_| true, None);
        assert_eq!(apply("값 100원, 2000원", &p), "값 ₩100, ₩2000");
        let w = Matcher::new("예산", true, true, false).unwrap();
        let p = plan("예산 예산안", &w, "X", |_| true, None);
        assert_eq!(apply("예산 예산안", &p), "X 예산안");
    }

    #[test]
    fn skipped_lines_and_only() {
        let m = Matcher::new("a", true, false, false).unwrap();
        let only: BTreeSet<usize> = [1].into_iter().collect();
        let text = "a\na\na draft";
        let p = plan(text, &m, "b", |l| !l.contains("draft"), Some(&only));
        assert_eq!(apply(text, &p), "a\nb\na draft");
        assert!(Matcher::new("(", true, false, true).is_err());
    }

    #[test]
    fn wildcard_follows_original_engine_meaning() {
        // 원본 WildCardToRegExpr: * → .*, ? → .? (0개 또는 1개)
        assert_eq!(wildcard_to_regex("a*b?c"), "a.*b.?c");
        let m = Matcher::with_mode("제*서", true, false, SearchMode::Wildcard).unwrap();
        let hay = "보고서·제안서 끝";
        let hits = m.find_in(hay);
        assert_eq!(hits.len(), 1);
        assert_eq!(&hay[hits[0].clone()], "제안서");
        let q = Matcher::with_mode("ab?c", true, false, SearchMode::Wildcard).unwrap();
        assert_eq!(q.find_in("ac abc abbc").len(), 2, "? 는 0개 또는 1개: ac·abc 는 맞고 abbc 는 아니다");
        // 그 밖의 정규식 글자는 글자 그대로 — 원본이 새게 둔 + [ ] { } # 도
        for lit in ["a+b", "[x", "x{2}", "(y)", "a.b", "^$", r"c:\d", "#1", "a|b"] {
            let m = Matcher::with_mode(lit, true, false, SearchMode::Wildcard).unwrap_or_else(|e| panic!("{lit}: {e}"));
            let hay = format!("앞 {lit} 뒤");
            let hits = m.find_in(&hay);
            assert_eq!(hits.len(), 1, "{lit}");
            assert_eq!(&hay[hits[0].clone()], lit);
        }
        assert!(Matcher::with_mode("a.b", true, false, SearchMode::Wildcard).unwrap().find_in("axb").is_empty(), ". 은 글자");
        // 대소문자·낱말 단위도 같이 먹는다
        let ci = Matcher::with_mode("HEL*", false, true, SearchMode::Wildcard).unwrap();
        assert_eq!(ci.find_in("hello").len(), 1);
        // 와일드카드 바꾸기는 $ 를 풀지 않는다
        let r = Matcher::with_mode("x*", true, false, SearchMode::Wildcard).unwrap();
        let p = plan("xyz", &r, "$1", |_| true, None);
        assert_eq!(apply("xyz", &p), "$1");
    }

    #[test]
    fn replace_next_from_selection_head_and_wraps() {
        let m = Matcher::new("a", true, false, false).unwrap();
        let text = "a b a\nc a";
        // 캐럿(고른 글 머리)이 둘째 a 위면 그것을 바꾼다
        assert_eq!(replace_next(text, &m, "Z", |_| true, 4), Some((4..5, "Z".into())));
        // 마지막 일치 뒤면 한 바퀴 돌아 첫 일치
        assert_eq!(replace_next(text, &m, "Z", |_| true, 9), Some((0..1, "Z".into())));
        // 줄 조건이 거절한 줄은 건너뛴다
        assert_eq!(replace_next(text, &m, "Z", |l| !l.starts_with('c'), 6), Some((0..1, "Z".into())));
        assert_eq!(replace_next("없음", &m, "Z", |_| true, 0), None);
        // 정규식 무리 풀기
        let re = Matcher::new(r"(\d+)원", true, false, true).unwrap();
        assert_eq!(replace_next("값 100원", &re, "₩$1", |_| true, 0), Some((4..10, "₩100".into())));
        // CRLF 줄도 자리가 맞다
        let x = Matcher::new("x", true, false, false).unwrap();
        assert_eq!(replace_next("a\r\nx", &x, "y", |_| true, 0), Some((3..4, "y".into())));
    }

    #[test]
    fn crlf_lines_keep_offsets() {
        let m = Matcher::new("x", true, false, false).unwrap();
        let text = "x\r\nyx";
        let p = plan(text, &m, "zz", |_| true, None);
        assert_eq!(apply(text, &p), "zz\r\nyzz");
    }
}
