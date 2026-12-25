//! `lumimd.ast.get`·`lumimd.outline.get`: markdown-rs(mdast, 포크 TextView·lumi-ai 와 같은 판)로 읽어 mdast 꼴 JSON 마디를 낸다.
//! 위치는 원본처럼 `position.start/end = {line(1부터), column(코드 포인트 1부터), offset(UTF-16)}` — JS `text.slice(offset)` 가 맞는다.

use markdown::mdast::Node;
use markdown::{Constructs, ParseOptions};
use md_studio_ai::textpos;
use serde_json::{Value, json};

fn options() -> ParseOptions {
    ParseOptions { constructs: Constructs { frontmatter: true, ..Constructs::gfm() }, ..ParseOptions::gfm() }
}

/// mdast 마디 이름(원본 mdast 표기 그대로).
fn type_name(n: &Node) -> &'static str {
    match n {
        Node::Root(_) => "root",
        Node::Blockquote(_) => "blockquote",
        Node::FootnoteDefinition(_) => "footnoteDefinition",
        Node::List(_) => "list",
        Node::Toml(_) => "toml",
        Node::Yaml(_) => "yaml",
        Node::Break(_) => "break",
        Node::InlineCode(_) => "inlineCode",
        Node::InlineMath(_) => "inlineMath",
        Node::Delete(_) => "delete",
        Node::Emphasis(_) => "emphasis",
        Node::FootnoteReference(_) => "footnoteReference",
        Node::Html(_) => "html",
        Node::Image(_) => "image",
        Node::ImageReference(_) => "imageReference",
        Node::Link(_) => "link",
        Node::LinkReference(_) => "linkReference",
        Node::Strong(_) => "strong",
        Node::Text(_) => "text",
        Node::Code(_) => "code",
        Node::Math(_) => "math",
        Node::Heading(_) => "heading",
        Node::Table(_) => "table",
        Node::TableRow(_) => "tableRow",
        Node::TableCell(_) => "tableCell",
        Node::ThematicBreak(_) => "thematicBreak",
        Node::Definition(_) => "definition",
        Node::Paragraph(_) => "paragraph",
        Node::ListItem(_) => "listItem",
        _ => "other",
    }
}

fn point(text: &str, byte: usize) -> Value {
    let lc = textpos::byte_to_linecol(text, byte);
    json!({ "line": lc.line, "column": lc.column, "offset": textpos::byte_to_utf16(text, byte) })
}

fn node_json(text: &str, n: &Node) -> Value {
    let mut o = serde_json::Map::new();
    o.insert("type".into(), json!(type_name(n)));
    match n {
        Node::Text(t) => {
            o.insert("value".into(), json!(t.value));
        }
        Node::InlineCode(c) => {
            o.insert("value".into(), json!(c.value));
        }
        Node::Code(c) => {
            o.insert("value".into(), json!(c.value));
            o.insert("lang".into(), json!(c.lang));
        }
        Node::Html(h) => {
            o.insert("value".into(), json!(h.value));
        }
        Node::Link(l) => {
            o.insert("url".into(), json!(l.url));
            o.insert("title".into(), json!(l.title));
        }
        Node::Image(i) => {
            o.insert("url".into(), json!(i.url));
            o.insert("alt".into(), json!(i.alt));
            o.insert("title".into(), json!(i.title));
        }
        Node::Definition(d) => {
            o.insert("url".into(), json!(d.url));
            o.insert("identifier".into(), json!(d.identifier));
            o.insert("label".into(), json!(d.label));
        }
        Node::Heading(h) => {
            o.insert("depth".into(), json!(h.depth));
        }
        Node::ListItem(li) => {
            o.insert("checked".into(), json!(li.checked));
        }
        Node::List(l) => {
            o.insert("ordered".into(), json!(l.ordered));
        }
        _ => {}
    }
    if let Some(p) = n.position() {
        o.insert("position".into(), json!({ "start": point(text, p.start.offset), "end": point(text, p.end.offset) }));
    }
    Value::Object(o)
}

fn walk<'a>(n: &'a Node, out: &mut Vec<&'a Node>) {
    out.push(n);
    if let Some(ch) = n.children() {
        for c in ch {
            walk(c, out);
        }
    }
}

/// 마디들(문서 차례). `types` 가 비면 모두(root 제외).
pub fn nodes(text: &str, types: &[String]) -> Result<Vec<Value>, String> {
    let root = md_studio_preview::safe::parse_with_reason(text, &options())?;
    let mut all = Vec::new();
    walk(&root, &mut all);
    Ok(all.into_iter().filter(|n| !matches!(n, Node::Root(_))).filter(|n| types.is_empty() || types.iter().any(|t| t == type_name(n))).map(|n| node_json(text, n)).collect())
}

/// 문서가 가리키는 주소들(링크·그림·참조 정의·HTML `<img src>`) — `lumimd.ast.get` 이 플러그인에 보이는 것과 같은 마디에서 뽑는다
/// (그림 점검·문서 링크 점검이 보는 주소와 어긋나지 않게). 코드 안은 마디가 아니라 빠진다. 읽지 못하면(너무 깊음) 빈 목록.
pub(crate) fn ref_urls(text: &str) -> Vec<String> {
    let Ok(root) = md_studio_preview::safe::parse_with_reason(text, &options()) else { return Vec::new() };
    let mut all = Vec::new();
    walk(&root, &mut all);
    let mut out = Vec::new();
    for n in all {
        match n {
            Node::Image(i) => out.push(i.url.clone()),
            Node::Link(l) => out.push(l.url.clone()),
            Node::Definition(d) => out.push(d.url.clone()),
            Node::Html(h) => out.extend(img_srcs(&h.value)),
            _ => {}
        }
    }
    out
}

/// HTML 주석(`<!-- … -->`, 닫히지 않았으면 끝까지)을 같은 길이의 공백으로 지운다(바이트 자리는 그대로).
fn blank_comments(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find("<!--") {
        out.push_str(&rest[..i]);
        let end = rest[i + 4..].find("-->").map_or(rest.len(), |e| i + 4 + e + 3);
        out.extend(std::iter::repeat_n(' ', end - i));
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// HTML 조각의 `<img … src="…">` 값들(따옴표로 감싼 것만 — 그림 점검 플러그인과 같은 규칙). **주석(`<!-- … -->`) 안은 세지 않는다** —
/// 화면에 그려지지 않는 주석 한 줄(`<!-- <img src="../비밀/x.md"> -->`)로 플러그인의 문서 범위([`crate::workspace::DocScope`])가
/// 넓어지지 않게(docs/93 재점검 7).
fn img_srcs(html: &str) -> Vec<String> {
    let html = &blank_comments(html);
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = lower[at..].find("<img") {
        let start = at + i + 4;
        let end = lower[start..].find('>').map_or(lower.len(), |e| start + e);
        let tag = &lower[start..end];
        let mut k = 0;
        while let Some(j) = tag[k..].find("src") {
            let p = k + j;
            let before_ok = p > 0 && tag.as_bytes()[p - 1].is_ascii_whitespace();
            let rest = tag[p + 3..].trim_start();
            if before_ok && let Some(v) = rest.strip_prefix('=') {
                let v = v.trim_start();
                if let Some(q) = v.chars().next().filter(|c| *c == '"' || *c == '\'') {
                    let vstart = start + (tag.len() - v.len()) + 1;
                    if let Some(close) = html[vstart..end].find(q) {
                        out.push(html[vstart..vstart + close].to_string());
                    }
                }
                break;
            }
            k = p + 3;
        }
        at = end;
    }
    out
}

/// 제목 목록: `{level, title, line}`.
pub fn outline(text: &str) -> Result<Vec<Value>, String> {
    let root = md_studio_preview::safe::parse_with_reason(text, &options())?;
    let mut all = Vec::new();
    walk(&root, &mut all);
    Ok(all
        .into_iter()
        .filter_map(|n| match n {
            Node::Heading(h) => {
                let line = n.position().map(|p| p.start.line).unwrap_or(0);
                Some(json!({ "level": h.depth, "title": n.to_string(), "line": line }))
            }
            _ => None,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// docs/93 재점검 7: HTML 주석 속 `<img src>` 는 문서가 가리키는 주소로 세지 않는다 — 화면에 그려지지 않는 주석 한 줄로 플러그인의
    /// 문서 범위가 넓어지지 않게. 주석 밖 `<img>`·링크·그림·참조 정의는 그대로 센다.
    #[test]
    fn img_inside_html_comments_is_not_a_reference() {
        assert_eq!(img_srcs(r#"<img src="a.png"><!-- <img src="hidden.md"> --><img alt=x src='b.png'>"#), vec!["a.png", "b.png"]);
        assert_eq!(img_srcs(r#"<!-- <img src="hidden.md">"#), Vec::<String>::new(), "닫히지 않은 주석은 끝까지 주석");
        assert_eq!(img_srcs(r#"<!----><img src="한글.png"><!-- 가 <img src="x"> 나 -->"#), vec!["한글.png"], "주석 뒤 자리(바이트)가 어긋나지 않는다");
        assert_eq!(blank_comments("a<!-- 가 -->b<!--c"), format!("a{}b{}", " ".repeat("<!-- 가 -->".len()), " ".repeat(5)));
        let doc = "![그림](pics/a.png)\n\n<!-- <img src=\"../secret/notes.md\"> -->\n\n<img src=\"pics/y.png\">\n\n\
                   글 <!-- <img src=\"inline-hidden.md\"> --> 끝 [링크](sub/b.md)\n\n<!--\n\n<img src=\"multi/hidden.md\">\n\n-->\n\n[r]: refs/z.png\n";
        let urls = ref_urls(doc);
        for want in ["pics/a.png", "pics/y.png", "sub/b.md", "refs/z.png"] {
            assert!(urls.iter().any(|u| u == want), "{want}: {urls:?}");
        }
        for hidden in ["../secret/notes.md", "inline-hidden.md", "multi/hidden.md"] {
            assert!(!urls.iter().any(|u| u == hidden), "{hidden}: {urls:?}");
        }
    }
}
