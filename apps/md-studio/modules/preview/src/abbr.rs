//! 약어 `*[HTML]: Hyper Text Markup Language` (docs/80 P1, 원본 `sc-mdview` 의 `markdown-it-abbr`).
//!
//! - **정의 줄**: 줄 맨 앞(들여쓰기 3칸까지)이 `*[이름]:` 이고 뒤에 풀이가 있는 줄. 이름 안 `[` 는 안 되고 `\` 는 다음 글자를 그대로
//!   (원본 `abbr_def`). 정의 줄은 문단을 끊고 미리보기에서 사라진다 — 파싱 전에 같은 바이트 수의 공백으로 바꾼다
//!   ([`crate::syntax_ext::prepare_blocks`]). 같은 이름은 처음 것이 이긴다. 울타리 코드·앞맺음 안은 보지 않는다.
//! - **쓰인 자리**: 글 노드 안에서 이름이 통째로 나오고 앞뒤가 글 끝·공백·문장 부호일 때(원본 정규식 `(^|P|Z|[ \r\n$+<=>^`|~])이름($|…)`).
//!   긴 이름 먼저. 한글이 바로 붙은 `HTML은` 은 원본처럼 약어가 아니다. 코드·수식 안은 mdast 가 이미 뗐다.
//!
//! 정의는 **문서 전체**에서 모은다(원본 `env.abbreviations` — 정의가 쓰인 곳보다 뒤에 있어도, `:::` 상자 안 글에도 걸린다).

use std::hash::{Hash, Hasher};
use std::ops::Range;

use crate::syntax_ext::{fence_closes, fence_open};

/// 문서의 약어 정의(이름 긴 것 먼저).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Abbrs {
    items: Vec<(String, String)>,
    hash: u64,
}

impl Abbrs {
    /// (이름, 풀이) 목록으로(같은 이름은 처음 것).
    pub fn new(list: impl IntoIterator<Item = (String, String)>) -> Self {
        let mut items: Vec<(String, String)> = Vec::new();
        for (label, title) in list {
            if !items.iter().any(|(l, _)| *l == label) {
                items.push((label, title));
            }
        }
        // 길이가 같은 것끼리는 정의 차례 그대로(안정 정렬)
        items.sort_by_key(|(l, _)| std::cmp::Reverse(l.len()));
        let mut h = std::collections::hash_map::DefaultHasher::new();
        items.hash(&mut h);
        let hash = if items.is_empty() { 0 } else { h.finish() };
        Self { items, hash }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// 정의 내용의 해시(비면 0) — 미리보기가 정의가 바뀌면 다시 파싱하도록 파서 판에 섞는다.
    pub fn hash(&self) -> u64 {
        self.hash
    }

    /// 이름의 풀이.
    pub fn title(&self, label: &str) -> Option<&str> {
        self.items.iter().find(|(l, _)| l == label).map(|(_, t)| t.as_str())
    }

    /// 글에서 약어가 쓰인 자리(바이트 범위, 풀이). `usable(k)` 가 거짓인 바이트를 걸치는 것은 뺀다.
    pub fn find<'a>(&'a self, text: &str, usable: impl Fn(usize) -> bool) -> Vec<(Range<usize>, &'a str)> {
        if self.items.is_empty() || !self.items.iter().any(|(l, _)| text.contains(l.as_str())) {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut k = 0;
        while k < text.len() {
            if !text.is_char_boundary(k) || !text[..k].chars().next_back().is_none_or(boundary) {
                k += 1;
                continue;
            }
            let hit = self.items.iter().find(|(l, _)| {
                text[k..].starts_with(l.as_str()) && text[k + l.len()..].chars().next().is_none_or(boundary)
            });
            match hit {
                Some((l, t)) if (k..k + l.len()).all(&usable) => {
                    out.push((k..k + l.len(), t.as_str()));
                    k += l.len();
                }
                _ => k += 1,
            }
        }
        out
    }
}

/// 이름 앞뒤로 올 수 있는 글자(원본: 유니코드 문장 부호·공백 + `\r\n$+<=>^`|~`). ASCII 밖은 글자·숫자가 아니면 문장 부호로 친다.
fn boundary(c: char) -> bool {
    c.is_whitespace() || c.is_control() || c.is_ascii_punctuation() || (!c.is_ascii() && !c.is_alphanumeric())
}

/// 정의 줄이면 (이름, 풀이).
pub fn def_line(line: &str) -> Option<(String, String)> {
    let line = line.strip_suffix('\r').unwrap_or(line);
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = line[indent..].strip_prefix("*[")?;
    let b = rest.as_bytes();
    let mut i = 0;
    let end = loop {
        match b.get(i)? {
            b'[' => return None,
            b']' => break i,
            b'\\' => i += 2,
            _ => i += 1,
        }
    };
    let after = rest.get(end + 1..)?.strip_prefix(':')?;
    let raw = &rest[..end];
    let mut label = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c == '\\'
            && let Some(n) = chars.next()
        {
            label.push(n);
        } else {
            label.push(c);
        }
    }
    let title = after.trim();
    (!label.is_empty() && !title.is_empty()).then(|| (label, title.to_string()))
}

/// 문서의 정의 줄 번호(0부터)와 정의. 앞맺음·울타리 코드 안은 보지 않는다. `*[` 가 없으면 훑지 않는다.
pub fn def_lines(text: &str) -> Vec<(usize, (String, String))> {
    if !text.contains("*[") {
        return Vec::new();
    }
    let lines: Vec<&str> = text.split('\n').collect();
    let body = |i: usize| lines[i].strip_suffix('\r').unwrap_or(lines[i]);
    let mut i = 0;
    if body(0).trim_end() == "---"
        && let Some(end) = (1..lines.len()).find(|&j| matches!(body(j).trim_end(), "---" | "..."))
    {
        i = end + 1;
    }
    let mut fence: Option<(u8, usize)> = None;
    let mut out = Vec::new();
    while i < lines.len() {
        let line = body(i);
        if let Some((ch, len)) = fence {
            if fence_closes(line, ch, len) {
                fence = None;
            }
        } else if let Some(f) = fence_open(line) {
            fence = Some(f);
        } else if let Some(d) = def_line(line) {
            out.push((i, d));
        }
        i += 1;
    }
    out
}

/// 문서 전체의 약어 정의.
pub fn defs(text: &str) -> Abbrs {
    Abbrs::new(def_lines(text).into_iter().map(|(_, d)| d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definition_lines() {
        assert_eq!(def_line("*[HTML]: Hyper Text Markup Language"), Some(("HTML".into(), "Hyper Text Markup Language".into())));
        assert_eq!(def_line("   *[W3C]:  World Wide Web Consortium  \r"), Some(("W3C".into(), "World Wide Web Consortium".into())));
        assert_eq!(def_line(r"*[a\]b]: 이스케이프"), Some(("a]b".into(), "이스케이프".into())));
        assert_eq!(def_line("    *[HTML]: 들여쓰기 4칸은 코드"), None);
        assert_eq!(def_line("*[HTML]:"), None); // 풀이 없음
        assert_eq!(def_line("*[]: 이름 없음"), None);
        assert_eq!(def_line("*[a[b]: 괄호"), None);
        assert_eq!(def_line("*[HTML] 쌍점 없음"), None);
        assert_eq!(def_line("본문 *[HTML]: 줄 가운데"), None);
    }

    #[test]
    fn document_definitions_skip_code_and_front_matter() {
        let text = "---\nx: 1\n*[FM]: 앞맺음 안\n---\n*[HTML]: Hyper\n```\n*[CODE]: 울타리 안\n```\n*[HTML]: 두 번째는 무시\n*[CSS]: Style\n";
        let d = defs(text);
        assert_eq!(d.len(), 2);
        assert_eq!(d.title("HTML"), Some("Hyper"));
        assert_eq!(d.title("CSS"), Some("Style"));
        assert!(d.title("CODE").is_none() && d.title("FM").is_none());
        assert_ne!(d.hash(), 0);
        assert_eq!(defs("정의 없음").hash(), 0);
    }

    #[test]
    fn usages_need_word_boundaries() {
        let d = Abbrs::new([("HTML".into(), "H".into()), ("HTML5".into(), "H5".into()), ("W3C".into(), "W".into())]);
        let words = |t: &str| d.find(t, |_| true).into_iter().map(|(r, title)| (t[r].to_string(), title.to_string())).collect::<Vec<_>>();
        assert_eq!(words("HTML 과 HTML5, (W3C)."), vec![("HTML".into(), "H".into()), ("HTML5".into(), "H5".into()), ("W3C".into(), "W".into())]);
        // 글자가 붙으면 아님(한글 조사 포함 — 원본과 같다)
        assert!(words("XHTML HTMLs HTML은").is_empty());
        // 문장 부호·기호는 경계
        assert_eq!(words("<HTML>|HTML~").len(), 2);
        // 쓸 수 없는 바이트를 걸치면 뺀다
        assert!(d.find("HTML", |k| k != 2).is_empty());
    }
}
