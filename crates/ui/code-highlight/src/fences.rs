//! 마크다운 울타리 코드 블록 찾기와 칠할 범위(툴킷 독립, docs/59 10절).
//!
//! - [`fences`]: CommonMark 울타리(```` ``` ````·`~~~`, 인용·목록 안 포함)를 줄 단위로 찾는다(O(글)).
//! - [`fence_spans`]: 문법이 없는 언어의 블록만, 문서 줄 창 안에서 (문서 바이트 범위, 테마 이름). 블록 강조 결과는
//!   (언어, 코드) 해시로 [`SpanCache`]에 기억한다.

use std::collections::HashMap;
use std::hash::{Hash as _, Hasher as _};
use std::ops::Range;
use std::sync::Arc;

/// 울타리 코드 블록 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fence {
    /// 여는 줄의 정보 문자열(앞뒤 공백 뺌). 비면 언어 없음.
    pub info: String,
    /// 내용 줄마다 (문서 줄 번호, 문서 바이트 범위). 인용 표시·울타리 들여쓰기·줄 끝 `\r` 은 뺐다.
    pub lines: Vec<(usize, Range<usize>)>,
}

fn leading_spaces(s: &str) -> usize {
    s.bytes().take_while(|&c| c == b' ').count()
}

/// 인용 표시(`>`, 앞 공백 셋까지·뒤 공백 하나)를 `max` 겹까지 걷는다 → (겹 수, 걷은 바이트).
fn strip_quotes(line: &str, max: usize) -> (usize, usize) {
    let b = line.as_bytes();
    let (mut depth, mut at) = (0, 0);
    while depth < max {
        let mut i = at;
        while i < b.len() && b[i] == b' ' && i - at < 3 {
            i += 1;
        }
        if i >= b.len() || b[i] != b'>' {
            break;
        }
        i += 1;
        if i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
            i += 1;
        }
        depth += 1;
        at = i;
    }
    (depth, at)
}

/// 목록 표시(`- `·`* `·`+ `·`1. `·`1) `) 뒤 내용이 시작하는 바이트.
fn list_marker(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let ind = leading_spaces(s);
    if ind > 3 {
        return None;
    }
    let mut i = ind;
    if i < b.len() && matches!(b[i], b'-' | b'*' | b'+') {
        i += 1;
    } else {
        let digits = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 || digits > 9 {
            return None;
        }
        i += digits;
        if i < b.len() && matches!(b[i], b'.' | b')') {
            i += 1;
        } else {
            return None;
        }
    }
    let sp = b[i..].iter().take_while(|&&c| c == b' ').count();
    (sp > 0).then_some(i + sp.min(4))
}

/// 울타리 줄 꼴 → (들여쓰기 칸, 글자, 길이, 정보 문자열).
fn fence_line(s: &str) -> Option<(usize, u8, usize, &str)> {
    let ind = leading_spaces(s);
    let rest = &s[ind..];
    let c = *rest.as_bytes().first()?;
    if c != b'`' && c != b'~' {
        return None;
    }
    let len = rest.bytes().take_while(|&x| x == c).count();
    if len < 3 {
        return None;
    }
    let info = &rest[len..];
    // 백틱 울타리의 정보 문자열에는 백틱이 올 수 없다(CommonMark)
    if c == b'`' && info.contains('`') {
        return None;
    }
    Some((ind, c, len, info))
}

/// 문서의 울타리 코드 블록(CommonMark 규칙: 같은 글자·여는 것보다 짧지 않은 닫는 줄, 닫히지 않으면 끝까지, 인용·목록 안도).
/// 네 칸 이상 들여 쓴 줄(목록 안이 아니면)은 울타리가 아니다. 줄 바꿈은 `\n`(앞 `\r` 은 내용에서 뺀다).
pub fn fences(text: &str) -> Vec<Fence> {
    struct Open {
        depth: usize,
        marker: u8,
        len: usize,
        col: usize,
        fence: Fence,
    }
    let mut out = Vec::new();
    let mut open: Option<Open> = None;
    let mut list_col: Option<usize> = None;
    let mut start = 0usize;
    for (no, raw) in text.split('\n').enumerate() {
        let line_start = start;
        start += raw.len() + 1;
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(o) = open.as_mut() {
            let (depth, at) = strip_quotes(line, o.depth);
            if depth == o.depth {
                let body = &line[at..];
                if let Some((ind, c, len, info)) = fence_line(body)
                    && ind <= o.col + 3
                    && c == o.marker
                    && len >= o.len
                    && info.trim().is_empty()
                {
                    out.push(open.take().map(|o| o.fence).unwrap_or_else(|| unreachable!()));
                    continue;
                }
                let strip = leading_spaces(body).min(o.col);
                o.fence.lines.push((no, line_start + at + strip..line_start + line.len()));
                continue;
            }
            // 인용이 끝났다 — 울타리도 끝난다(게으른 줄은 울타리를 잇지 못한다). 이 줄은 보통 줄로 본다
            out.push(open.take().map(|o| o.fence).unwrap_or_else(|| unreachable!()));
        }
        let (depth, at) = strip_quotes(line, usize::MAX);
        let body = &line[at..];
        let (base, rest) = match list_marker(body) {
            Some(w) => {
                list_col = Some(w);
                (w, &body[w..])
            }
            None => {
                if !body.trim().is_empty() && list_col.is_some_and(|c| leading_spaces(body) < c) {
                    list_col = None;
                }
                (0, body)
            }
        };
        if let Some((ind, marker, len, info)) = fence_line(rest) {
            let limit = if base > 0 { 3 } else { list_col.unwrap_or(0) + 3 };
            if ind <= limit {
                open = Some(Open { depth, marker, len, col: base + ind, fence: Fence { info: info.trim().to_string(), lines: Vec::new() } });
            }
        }
    }
    if let Some(o) = open {
        out.push(o.fence);
    }
    out
}

/// 강조 결과 기억: (정보 문자열, 코드) 해시 → 이름 붙은 범위(코드 기준). 모르는 언어는 `None`.
pub type SpanCache = HashMap<u64, Option<Arc<Vec<(Range<usize>, &'static str)>>>>;

/// 칠할 범위(문서 바이트, 테마 이름). `fences` 중 `has_grammar` 가 아니고 `lumi-highlight` 가 아는 언어, 문서 줄 `window`
/// 안만. 블록은 통째로 강조한다(여러 줄 주석 상태가 블록 처음부터 이어지므로) — `cache` 가 같은 블록을 다시 돌리지 않는다.
pub fn fence_spans(
    text: &str,
    fences: &[Fence],
    window: Range<usize>,
    has_grammar: &dyn Fn(&str) -> bool,
    cache: &mut SpanCache,
) -> Vec<(Range<usize>, &'static str)> {
    let mut out = Vec::new();
    let mut used = Vec::new();
    for f in fences {
        let (Some(first), Some(last)) = (f.lines.first(), f.lines.last()) else { continue };
        if last.0 < window.start || first.0 >= window.end || f.info.is_empty() || has_grammar(&f.info) {
            continue;
        }
        if lumi_highlight::resolve(&f.info).is_none() {
            continue;
        }
        // 블록 코드(줄마다 `\n`)와 줄 시작 표
        let mut code = String::new();
        let mut starts = Vec::with_capacity(f.lines.len());
        for (_, r) in &f.lines {
            starts.push(code.len());
            code.push_str(&text[r.clone()]);
            code.push('\n');
        }
        let key = {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            f.info.hash(&mut h);
            code.hash(&mut h);
            h.finish()
        };
        used.push(key);
        let spans = cache.entry(key).or_insert_with(|| crate::colors::spans(&f.info, &code).map(Arc::new)).clone();
        let Some(spans) = spans else { continue };
        for (range, name) in spans.iter() {
            // 줄을 넘는 범위(여러 줄 주석)는 줄마다 나눈다
            let mut li = starts.partition_point(|&s| s <= range.start).saturating_sub(1);
            while li < starts.len() && starts[li] < range.end {
                let (no, ref doc) = f.lines[li];
                let ls = starts[li];
                let le = ls + (doc.end - doc.start);
                let (a, b) = (range.start.max(ls), range.end.min(le));
                if a < b && window.contains(&no) {
                    out.push((doc.start + (a - ls)..doc.start + (b - ls), *name));
                }
                li += 1;
            }
        }
    }
    // 이번에 안 쓴 블록은 많이 쌓였을 때만 버린다(스크롤로 오가도 다시 돌리지 않게)
    if cache.len() > 256 {
        cache.retain(|k, _| used.contains(k));
    }
    out
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;
    use crate::decorate::MARGIN;

    fn bodies<'a>(text: &'a str, f: &Fence) -> Vec<&'a str> {
        f.lines.iter().map(|(_, r)| &text[r.clone()]).collect()
    }

    #[test]
    fn finds_fences_like_commonmark() {
        let t = "# t\n\n```csharp\nint a;\n```\n\n~~~~ps1 x\n$a = 1\n~~~\n~~~~\n\n    ```py\n    indented\n\n> ```kotlin\n> val x = 1\nlazy\n\n- item\n  ```ruby\n  puts 1\n  ```\n\n```\nno lang\n";
        let f = fences(t);
        let got: Vec<(&str, Vec<&str>)> = f.iter().map(|x| (x.info.as_str(), bodies(t, x))).collect();
        assert_eq!(
            got,
            vec![
                ("csharp", vec!["int a;"]),
                // 짧은 닫는 줄(~~~)은 내용, 같은 길이(~~~~)가 닫는다
                ("ps1 x", vec!["$a = 1", "~~~"]),
                // 인용 안: 인용이 끊기면 블록도 끝
                ("kotlin", vec!["val x = 1"]),
                ("ruby", vec!["puts 1"]),
                // 닫히지 않으면 끝까지
                ("", vec!["no lang", ""]),
            ]
        );
        // CRLF: 내용에서 `\r` 을 뺀다
        let crlf = "```cs\r\nint a;\r\n```\r\n";
        let f = fences(crlf);
        assert_eq!(bodies(crlf, &f[0]), vec!["int a;"]);
        // 백틱 정보 문자열에 백틱 → 울타리 아님
        assert!(fences("```a`b\nx\n```\n").len() == 1 && fences("```a`b\nx\n").is_empty());
    }

    #[test]
    fn spans_skip_grammar_languages_and_stay_in_window() {
        let t = "```python\nx = 1 # c\n```\n```csharp\n/* a\nb */ int n = 5;\n```\n";
        let f = fences(t);
        let grammar = |info: &str| info == "python";
        let mut cache = HashMap::new();
        let spans = fence_spans(t, &f, 0..100, &grammar, &mut cache);
        let at = |s: &str| spans.iter().find(|(r, _)| &t[r.clone()] == s).map(|(_, n)| *n);
        assert!(spans.iter().all(|(r, _)| r.start > t.find("```csharp").unwrap()), "python 은 tree-sitter 몫");
        // 여러 줄 주석은 줄마다 나뉜다
        assert_eq!(at("/* a"), Some("comment"));
        assert_eq!(at("b */"), Some("comment"));
        assert_eq!(at("int"), Some("keyword"));
        assert_eq!(at("5"), Some("number"));
        // 창 밖 줄은 칠하지 않는다(6번 줄 = `b */ …`)
        let only = fence_spans(t, &f, 4..5, &grammar, &mut cache);
        assert!(only.iter().all(|(r, _)| &t[r.clone()] == "/* a"), "{only:?}");
        assert_eq!(cache.len(), 1, "같은 블록은 한 번만 강조");
    }

    #[test]
    fn scan_and_spans_cost_on_a_big_document() {
        // 5만 줄(울타리 2,000개, 언어 섞임) 훑기 + 보이는 창(±MARGIN) 칠하기
        let mut t = String::new();
        let langs = ["csharp", "kotlin", "powershell", "php", "python", "ruby", "cpp", "pascal"];
        for i in 0..2_000 {
            t.push_str(&format!("## 절 {i}\n\n본문 줄입니다 **굵게**.\n\n```{}\n", langs[i % langs.len()]));
            for j in 0..19 {
                t.push_str(&format!("  public int F{j}(string s) {{ return s.Length + {j}; }} // c\n"));
            }
            t.push_str("```\n\n");
        }
        let lines = t.lines().count();
        assert!(lines >= 50_000, "{lines}");
        let grammar = |info: &str| info == "python";
        let started = std::time::Instant::now();
        let f = fences(&t);
        let scan = started.elapsed();
        assert_eq!(f.len(), 2_000);
        let mut cache = HashMap::new();
        let mid = lines / 2;
        let started = std::time::Instant::now();
        let spans = fence_spans(&t, &f, mid - MARGIN..mid + MARGIN, &grammar, &mut cache);
        let first = started.elapsed();
        let started = std::time::Instant::now();
        let again = fence_spans(&t, &f, mid - MARGIN..mid + MARGIN, &grammar, &mut cache);
        let cached = started.elapsed();
        assert_eq!(spans, again);
        assert!(!spans.is_empty());
        eprintln!("[측정] {lines}줄 {} KB: 훑기 {scan:?}, 창 칠하기 처음 {first:?} / 기억 {cached:?}, 꾸밈 {}개", t.len() / 1024, spans.len());
    }
}
