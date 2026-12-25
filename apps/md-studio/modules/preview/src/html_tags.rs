//! 원시 HTML 첨자·정의 목록 읽기(docs/98 #27·#33, docs/80 #13). 툴킷 독립.
//!
//! - [`pair_scripts`]: 문단·표 칸 안의 `<sub>`/`<sup>` 짝(markdown-rs 는 태그마다 따로 `Html` 노드를 준다)을 마크다운 첨자 `~x~`·`^x^`
//!   와 같은 이름 붙은 요소([`SUB`]·[`SUP`])로 바꾼다 — 앱 인라인 플러그인이 같은 모양으로 그린다. mdast 단계라 글을 바꾸지 않아 원문
//!   자리 짝(선택·찾기·두 번 누르기)이 그대로이고, 코드(`InlineCode`/`Code`)는 이미 따로 떼어져 있어 건드릴 일이 없다.
//! - [`html_deflist`]: `<dl>` HTML 블록을 정의 목록 항목([`DefItem`])으로 — 앱의 정의 목록 그리기(용어 굵게·뜻풀이 들여쓰기)를 그대로
//!   쓴다. 용어·뜻풀이 글은 HTML 조각을 줄 안 마크다운으로 옮긴 것이다(글자는 이스케이프해 마크다운으로 읽히지 않게, 태그는 그대로 —
//!   `<b>`·`<sup>` 같은 꾸밈이 산다).
//!
//! HTML 블록(`<table>` 등) **안**의 `<sub>`/`<sup>` 는 포크 `html.rs` 가 같은 이름 규칙(`sub`/`sup`)으로 플러그인에 넘긴다
//! (`lumi_html_script.rs`).

use markdown::mdast::{MdxJsxTextElement, Node};
use markdown::unist::Position;

use crate::syntax_ext::{DefItem, SUB, SUP};

// ── 첨자 짝 ──────────────────────────────────────────────────────────────

/// 줄 안 HTML 노드가 태그 하나면 (닫는 태그인가, 소문자 이름). 자기 닫힘(`<sup/>`)·주석은 아니다.
fn inline_tag(node: &Node) -> Option<(bool, String)> {
    let Node::Html(h) = node else { return None };
    let inner = h.value.trim().strip_prefix('<')?.strip_suffix('>')?;
    if inner.ends_with('/') {
        return None;
    }
    let (closing, rest) = match inner.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, inner),
    };
    let len = rest.bytes().take_while(u8::is_ascii_alphanumeric).count();
    // 이름 뒤는 끝이거나 공백(속성)이어야 한다 — `<sup-x>` 같은 다른 이름은 아님
    if len == 0 || rest[len..].chars().next().is_some_and(|c| !c.is_whitespace()) {
        return None;
    }
    Some((closing, rest[..len].to_ascii_lowercase()))
}

fn script_name(tag: &str) -> Option<&'static str> {
    match tag {
        "sub" => Some(SUB),
        "sup" => Some(SUP),
        _ => None,
    }
}

/// `open` 의 짝인 닫는 태그(같은 이름의 안쪽 짝은 건너뛴다).
fn matching_close(children: &[Option<Node>], open: usize, name: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (ix, child) in children.iter().enumerate().skip(open + 1) {
        match child.as_ref().and_then(inline_tag) {
            Some((false, tag)) if tag == name => depth += 1,
            Some((true, tag)) if tag == name => {
                if depth == 0 {
                    return Some(ix);
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    None
}

/// 형제 노드 사이 `<sub …>`…`</sub>`·`<sup …>`…`</sup>` 를 [`SUB`]·[`SUP`] 요소로(대소문자·속성 무시, 안쪽도 같은 규칙).
/// 닫는 짝이 없는 여는 태그·짝 없는 닫는 태그는 그대로 둔다(예전처럼 태그만 안 보인다). 요소의 위치는 여는 태그 처음 ~ 닫는 태그 끝.
pub fn pair_scripts(children: Vec<Node>) -> Vec<Node> {
    if !children.iter().any(|c| inline_tag(c).is_some_and(|(close, tag)| !close && script_name(&tag).is_some())) {
        return children;
    }
    let mut slots: Vec<Option<Node>> = children.into_iter().map(Some).collect();
    let mut out = Vec::with_capacity(slots.len());
    let mut ix = 0;
    while ix < slots.len() {
        let Some(node) = slots[ix].as_ref() else {
            ix += 1;
            continue;
        };
        if let Some((false, tag)) = inline_tag(node)
            && let Some(name) = script_name(&tag)
        {
            if let Some(close) = matching_close(&slots, ix, &tag) {
                let open_node = slots[ix].take().expect("open");
                let close_node = slots[close].take().expect("close");
                let inner: Vec<Node> = (ix + 1..close).filter_map(|k| slots[k].take()).collect();
                let position = match (open_node.position(), close_node.position()) {
                    (Some(a), Some(b)) => Some(Position { start: a.start.clone(), end: b.end.clone() }),
                    _ => None,
                };
                out.push(Node::MdxJsxTextElement(MdxJsxTextElement {
                    children: pair_scripts(inner),
                    position,
                    name: Some(name.to_string()),
                    attributes: Vec::new(),
                }));
                ix = close + 1;
                continue;
            }
        }
        out.push(slots[ix].take().expect("node"));
        ix += 1;
    }
    out
}

// ── 정의 목록 ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    /// 여는 태그(소문자 이름).
    Open(String),
    Close(String),
    Text,
    /// 주석·`<!…>`·`<?…>`.
    Other,
}

/// HTML 을 (토큰, 바이트 범위) 로 가볍게 나눈다(따옴표 안 `>` 는 태그 끝이 아니다). 태그처럼 생기지 않은 `<` 는 글.
fn tokens(src: &str) -> Vec<(Tok, std::ops::Range<usize>)> {
    let b = src.as_bytes();
    let mut out = Vec::new();
    let mut text_start = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        let tag = if src[i..].starts_with("<!--") {
            let end = src[i + 4..].find("-->").map_or(b.len(), |k| i + 4 + k + 3);
            Some((Tok::Other, end))
        } else if matches!(b.get(i + 1), Some(b'!' | b'?')) {
            let end = src[i..].find('>').map_or(b.len(), |k| i + k + 1);
            Some((Tok::Other, end))
        } else {
            let closing = b.get(i + 1) == Some(&b'/');
            let name_at = i + 1 + closing as usize;
            let name_len = b[name_at.min(b.len())..].iter().take_while(|c| c.is_ascii_alphanumeric()).count();
            if name_len == 0 || !b[name_at].is_ascii_alphabetic() {
                None
            } else {
                // 따옴표를 건너뛰며 `>` 를 찾는다
                let mut k = name_at + name_len;
                let mut quote: Option<u8> = None;
                let mut end = None;
                while k < b.len() {
                    match (quote, b[k]) {
                        (Some(q), c) if c == q => quote = None,
                        (Some(_), _) => {}
                        (None, b'"' | b'\'') => quote = Some(b[k]),
                        (None, b'>') => {
                            end = Some(k + 1);
                            break;
                        }
                        _ => {}
                    }
                    k += 1;
                }
                end.map(|end| {
                    let name = src[name_at..name_at + name_len].to_ascii_lowercase();
                    (if closing { Tok::Close(name) } else { Tok::Open(name) }, end)
                })
            }
        };
        match tag {
            Some((tok, end)) => {
                if text_start < i {
                    out.push((Tok::Text, text_start..i));
                }
                out.push((tok, i..end));
                i = end;
                text_start = end;
            }
            None => i += 1,
        }
    }
    if text_start < b.len() {
        out.push((Tok::Text, text_start..b.len()));
    }
    out
}

/// HTML 블록이 정의 목록(`<dl>` 로 시작 — 또는 빈 줄로 끊겨 이어지는 `<dt>`/`<dd>` 로 시작)이면 항목들. 목록 밖에 다른 글·태그가
/// 있으면(`<dl>…</dl><p>…`, `<div><dl>…`) `None` — 예전 그리기로 둔다. `dt`·`dd` 의 닫는 태그는 없어도 된다(HTML 규칙).
/// 뜻풀이 안의 `<dl>` 은 그 뜻풀이 글에 그대로 남는다(안쪽 그리기가 다시 이 함수로 읽는다).
pub fn html_deflist(src: &str) -> Option<Vec<DefItem>> {
    let head = src.trim_start().as_bytes();
    let name_ok = head.len() >= 3 && matches!(&head[..3].to_ascii_lowercase()[..], b"<dl" | b"<dt" | b"<dd");
    if !name_ok || head.get(3).is_some_and(|&c| c != b'>' && c != b'/' && !c.is_ascii_whitespace()) {
        return None;
    }
    let toks = tokens(src);
    let blank = |r: &std::ops::Range<usize>| src[r.clone()].trim().is_empty();
    let mut it = toks.iter().filter(|(t, r)| !(matches!(t, Tok::Other) || (*t == Tok::Text && blank(r)))).peekable();
    let top = match it.peek()? {
        (Tok::Open(n), _) if n == "dl" => {
            it.next();
            1
        }
        (Tok::Open(n), _) if n == "dt" || n == "dd" => 0,
        _ => return None,
    };
    let mut depth = top;
    let mut cur: Option<(bool, usize)> = None;
    let mut parts: Vec<(bool, String)> = Vec::new();
    let mut closed = false;
    let finish = |cur: &mut Option<(bool, usize)>, end: usize, parts: &mut Vec<(bool, String)>| {
        if let Some((term, start)) = cur.take() {
            parts.push((term, inline_markdown(&src[start..end])));
        }
    };
    for (tok, r) in it {
        if closed {
            return None;
        }
        match tok {
            Tok::Open(n) if n == "dl" => {
                if cur.is_none() {
                    return None;
                }
                depth += 1;
            }
            Tok::Close(n) if n == "dl" => {
                if depth > top {
                    depth -= 1;
                } else {
                    finish(&mut cur, r.start, &mut parts);
                    closed = true;
                }
            }
            Tok::Open(n) if depth == top && (n == "dt" || n == "dd") => {
                finish(&mut cur, r.start, &mut parts);
                cur = Some((n == "dt", r.end));
            }
            Tok::Close(n) if depth == top && (n == "dt" || n == "dd") => {
                if cur.is_some_and(|(term, _)| term == (n == "dt")) {
                    finish(&mut cur, r.start, &mut parts);
                }
            }
            _ if cur.is_none() => return None,
            _ => {}
        }
    }
    finish(&mut cur, src.len(), &mut parts);
    if parts.is_empty() {
        return None;
    }
    let mut items: Vec<DefItem> = Vec::new();
    for (term, text) in parts {
        if term {
            items.push(DefItem { term: Some(text), defs: Vec::new() });
        } else if let Some(last) = items.last_mut() {
            last.defs.push(text);
        } else {
            items.push(DefItem { term: None, defs: vec![text] });
        }
    }
    Some(items)
}

/// HTML 조각 → 줄 안 마크다운: 공백 묶음은 한 칸(HTML 처럼), 글자의 마크다운 기호는 이스케이프(문자 참조 `&amp;` 는 그대로),
/// 태그는 그대로(꾸밈 태그·첨자가 마크다운 쪽에서 다시 읽힌다), 주석은 지운다.
pub fn inline_markdown(fragment: &str) -> String {
    let mut out = String::with_capacity(fragment.len() + 8);
    for (tok, r) in tokens(fragment) {
        let piece = &fragment[r];
        match tok {
            Tok::Other => {}
            Tok::Open(_) | Tok::Close(_) => push_spaced(&mut out, piece, false),
            Tok::Text => push_spaced(&mut out, piece, true),
        }
    }
    out.trim().to_string()
}

/// [`inline_markdown`] 결과의 보이는 글(태그를 빼고 이스케이프·흔한 문자 참조를 푼다) — 미리보기 글(찾기·복사)용.
pub fn visible_text(md: &str) -> String {
    let mut out = String::with_capacity(md.len());
    for (tok, r) in tokens(md) {
        if tok != Tok::Text {
            continue;
        }
        let mut chars = md[r].chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\\' && chars.peek().is_some_and(|n| n.is_ascii_punctuation()) {
                out.extend(chars.next());
            } else {
                out.push(c);
            }
        }
    }
    for (entity, ch) in [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&nbsp;", "\u{a0}"), ("&amp;", "&")] {
        out = out.replace(entity, ch);
    }
    out
}

fn push_spaced(out: &mut String, piece: &str, escape: bool) {
    let mut chars = piece.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c.is_whitespace() {
            if !out.ends_with(' ') {
                out.push(' ');
            }
            continue;
        }
        if escape && c == '&' {
            // 문자 참조는 그대로(`&amp;`·`&#169;`·`&nbsp;`)
            let rest = &piece[i + 1..];
            if let Some(semi) = rest.find(';')
                && semi > 0
                && semi <= 32
                && rest[..semi].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'#')
            {
                out.push('&');
                out.push_str(&rest[..=semi]);
                for _ in 0..rest[..=semi].chars().count() {
                    chars.next();
                }
                continue;
            }
        }
        if escape && c.is_ascii_punctuation() && !matches!(c, '&' | ';' | ',' | '\'' | '"' | '/' | '?' | '@' | '(' | ')') {
            out.push('\\');
        }
        out.push(c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_inline(md: &str) -> Vec<Node> {
        let root = markdown::to_mdast(md, &crate::parse_options()).unwrap();
        let Node::Root(mut r) = root else { panic!() };
        let Some(Node::Paragraph(p)) = r.children.pop() else { panic!("{md}") };
        p.children
    }

    /// (이름, 글, 원문) — 요소만.
    fn scripts(md: &str) -> Vec<(String, String, String)> {
        pair_scripts(parse_inline(md))
            .iter()
            .filter_map(|n| match n {
                Node::MdxJsxTextElement(e) => {
                    let p = e.position.as_ref().unwrap();
                    Some((e.name.clone().unwrap(), n.to_string(), md[p.start.offset..p.end.offset].to_string()))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn sub_and_sup_tags_pair_into_script_elements() {
        assert_eq!(
            scripts("H<sub>2</sub>O and 9m<sup>2</sup>"),
            vec![(SUB.into(), "2".into(), "<sub>2</sub>".into()), (SUP.into(), "2".into(), "<sup>2</sup>".into())]
        );
        // 속성·대소문자
        assert_eq!(scripts("x<SUP class=\"n\" title='a>b'>10</Sup>"), vec![(SUP.into(), "10".into(), "<SUP class=\"n\" title='a>b'>10</Sup>".into())]);
        // 안쪽 꾸밈·공백
        assert_eq!(scripts("E = mc<sup>**2** x</sup>")[0].1, "2 x");
    }

    #[test]
    fn nested_and_broken_script_tags_stay_safe() {
        // 중첩: 바깥 하나, 안쪽도 요소
        let nodes = pair_scripts(parse_inline("a<sup>b<sup>c</sup>d</sup>e"));
        let Some(Node::MdxJsxTextElement(outer)) = nodes.iter().find(|n| matches!(n, Node::MdxJsxTextElement(_))) else { panic!() };
        assert_eq!(outer.name.as_deref(), Some(SUP));
        assert!(outer.children.iter().any(|c| matches!(c, Node::MdxJsxTextElement(e) if e.name.as_deref() == Some(SUP))));
        // 닫는 태그 없음·짝 없는 닫기·자기 닫힘: 그대로
        for md in ["a<sup>b", "a</sup>b", "a<sup/>b", "a<supx>b</supx>"] {
            assert!(scripts(md).is_empty(), "{md}");
        }
        // 엇갈린 태그: 먼저 닫히는 쪽만
        assert_eq!(scripts("<sup>a<sub>b</sup>c</sub>").len(), 1);
        // 섞인 짝
        assert_eq!(scripts("<sub>a</sub><sup>b</sup>").len(), 2);
    }

    #[test]
    fn code_and_markdown_scripts_are_untouched() {
        // 인라인 코드 안은 글(`InlineCode`)이라 태그가 아니다
        assert!(scripts("`<sup>2</sup>`").is_empty());
        // 마크다운 첨자 문법·취소선은 태그가 없으니 그대로(그것은 syntax_ext 몫)
        let nodes = parse_inline("x^2^ ~~del~~");
        assert_eq!(pair_scripts(nodes.clone()), nodes);
    }

    fn dl(src: &str) -> Vec<(Option<String>, Vec<String>)> {
        html_deflist(src).unwrap_or_default().into_iter().map(|i| (i.term, i.defs)).collect()
    }

    #[test]
    fn html_dl_becomes_definition_items() {
        assert_eq!(
            dl("<dl><dt>HTML 용어</dt><dd>HTML 뜻풀이</dd></dl>"),
            vec![(Some("HTML 용어".into()), vec!["HTML 뜻풀이".into()])]
        );
        // 여러 줄·여러 용어·여러 뜻풀이·닫는 태그 생략·대소문자·속성·주석
        let src = "<DL class=\"x\">\n  <dt>사과\n  <dd>빨간 <b>과일</b>\n  <dd>회사 이름</dd>\n  <!-- 주석 -->\n  <dt id=a>배</dt>\n  <dt>배나무</dt>\n  <dd>H<sub>2</sub>O 9m<sup>2</sup></dd>\n</dl>\n";
        assert_eq!(
            dl(src),
            vec![
                (Some("사과".into()), vec!["빨간 <b>과일</b>".into(), "회사 이름".into()]),
                (Some("배".into()), vec![]),
                (Some("배나무".into()), vec!["H<sub>2</sub>O 9m<sup>2</sup>".into()]),
            ]
        );
        // 빈 줄로 끊긴 뒷부분(`<dd>` 로 시작)
        assert_eq!(dl("<dd>뜻만</dd>\n</dl>"), vec![(None, vec!["뜻만".into()])]);
    }

    #[test]
    fn html_dl_text_is_escaped_and_nested_dl_kept() {
        // 마크다운 기호는 글자 그대로, 문자 참조는 그대로
        assert_eq!(dl("<dl><dt>*a* &amp; 1. #b</dt></dl>"), vec![(Some("\\*a\\* &amp; 1\\. \\#b".into()), vec![])]);
        assert_eq!(visible_text("\\*a\\* &amp; <b>1\\.</b> x<sup>2</sup>"), "*a* & 1. x2");
        // 뜻풀이 안의 dl 은 그 뜻풀이 글에 남는다
        let got = dl("<dl><dt>a</dt><dd><dl><dt>b</dt><dd>c</dd></dl></dd><dt>d</dt></dl>");
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].1, vec!["<dl><dt>b</dt><dd>c</dd></dl>".to_string()]);
        assert_eq!(got[1].0.as_deref(), Some("d"));
    }

    #[test]
    fn non_deflist_html_is_left_alone() {
        for src in ["<div><dl><dt>a</dt></dl></div>", "<dl><dt>a</dt></dl><p>b</p>", "<dl>stray</dl>", "<dlx>a</dlx>", "<table></table>", "<dl></dl>"] {
            assert!(html_deflist(src).is_none(), "{src}");
        }
    }
}
