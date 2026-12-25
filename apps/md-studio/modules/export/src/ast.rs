//! 마크다운 → mdast. 미리보기(포크 `TextView`)와 **같은 파서·같은 구문 설정**을 쓴다:
//! GFM + 앞맺음(`---` YAML) + 수식(`$…$`·`$$…$$`). 내보내기가 미리보기와 다르게 읽으면 「화면에서 본 것」과
//! 나가는 것이 갈린다(원본 `LumiMD.HwpExport` 머리말의 원칙).

use std::collections::HashMap;

use markdown::ParseOptions;
use markdown::mdast::{Definition, Node};

/// 미리보기와 같은 구문 설정(포크 `markdown_ext::parse_options`).
pub fn parse_options() -> ParseOptions {
    let mut o = ParseOptions::gfm();
    o.constructs.frontmatter = true;
    o.constructs.math_text = true;
    o.constructs.math_flow = true;
    // `~x~` 는 아래첨자(`html_ext::flatten_text`) — 취소선은 `~~` 만(미리보기와 같다)
    o.gfm_strikethrough_single_tilde = false;
    o
}

/// 글 노드의 확장 문법(이모지·형광펜·첨자)을 풀어 쓴다.
fn flatten_texts(node: &mut Node) {
    if let Node::Text(t) = node {
        t.value = crate::html_ext::flatten_text(&t.value);
    }
    if let Some(children) = node.children_mut() {
        for c in children {
            flatten_texts(c);
        }
    }
}

/// 문서를 읽는다. markdown-rs 는 MDX 를 끈 설정에서 실패하지 않지만, 실패하거나 panic 하면(`md_studio_preview::safe`) 글 한 덩이로 둔다.
/// 확장 문법(`:::` 상자·알림·이모지·첨자 …)은 쪽 나눔 글로 풀어 읽는다(`html_ext`).
pub fn parse(md: &str) -> Node {
    parse_with_marks(md, false)
}

/// [`parse`] 와 같되 `marks` 면 형광펜·밑줄이 줄 안 HTML 꼬리표(`<mark>`·`<ins>`) 노드로 남는다(PDF 가 그린다).
pub fn parse_with_marks(md: &str, marks: bool) -> Node {
    let flat = crate::html_ext::flatten_with(md, marks);
    md_studio_preview::safe::parse_with(&flat, &parse_options())
        .map(|mut root| {
            flatten_texts(&mut root);
            root
        })
        .unwrap_or_else(|| {
        Node::Root(markdown::mdast::Root {
            children: vec![Node::Paragraph(markdown::mdast::Paragraph {
                children: vec![Node::Text(markdown::mdast::Text { value: md.to_string(), position: None })],
                position: None,
            })],
            position: None,
        })
    })
}

/// 노드의 글자만(서식·주소 없이).
pub fn plain_text(node: &Node) -> String {
    let mut s = String::new();
    collect_text(node, &mut s);
    s
}

fn collect_text(node: &Node, out: &mut String) {
    match node {
        Node::Text(t) => out.push_str(&t.value),
        Node::InlineCode(c) => out.push_str(&c.value),
        Node::InlineMath(m) => out.push_str(&m.value),
        Node::Break(_) => out.push(' '),
        Node::Image(i) => out.push_str(&i.alt),
        Node::Html(_) | Node::Yaml(_) | Node::Toml(_) => {}
        n => {
            if let Some(children) = n.children() {
                for c in children {
                    collect_text(c, out);
                }
            }
        }
    }
}

/// 참조식 링크·그림(`[글][이름]`)이 가리킬 정의들. 이름은 대소문자를 가리지 않는다.
pub fn definitions(root: &Node) -> HashMap<String, Definition> {
    let mut map = HashMap::new();
    walk_defs(root, &mut map);
    map
}

fn walk_defs(node: &Node, map: &mut HashMap<String, Definition>) {
    if let Node::Definition(d) = node {
        map.entry(d.identifier.to_lowercase()).or_insert_with(|| d.clone());
    }
    if let Some(children) = node.children() {
        for c in children {
            walk_defs(c, map);
        }
    }
}

/// 앞맺음의 `title:` 값(따옴표 벗김). 없으면 `None`.
pub fn front_matter_title(root: &Node) -> Option<String> {
    let Node::Root(r) = root else { return None };
    let Some(Node::Yaml(y)) = r.children.first() else { return None };
    y.value.lines().find_map(|line| {
        let rest = line.strip_prefix("title:")?;
        let v = rest.trim().trim_matches(['"', '\'']).trim();
        (!v.is_empty()).then(|| v.to_string())
    })
}

/// 문서 제목: 앞맺음 `title:` → 첫 1단계 제목 → 첫 제목 → `fallback`.
pub fn document_title(root: &Node, fallback: &str) -> String {
    if let Some(t) = front_matter_title(root) {
        return t;
    }
    let Node::Root(r) = root else { return fallback.to_string() };
    let headings: Vec<_> = r.children.iter().filter_map(|n| if let Node::Heading(h) = n { Some(h) } else { None }).collect();
    let pick = headings.iter().find(|h| h.depth == 1).or_else(|| headings.first());
    match pick {
        Some(h) => {
            let t = plain_text(&Node::Heading((*h).clone())).trim().to_string();
            if t.is_empty() { fallback.to_string() } else { t }
        }
        None => fallback.to_string(),
    }
}

/// HTML 글자 탈출(본문·속성 공용).
pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// 그림 주소 → 읽어도 되는 로컬 파일(문서 폴더 안). 미리보기(`src/preview.rs` `image_path`)와 같은 규칙:
/// 네트워크·절대 경로·드라이브·폴더 밖(`..`)은 `None`.
pub fn local_image_path(url: &str, dir: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    use std::path::{Component, Path};
    let dir = dir?;
    let u = url.trim();
    if u.is_empty() || u.contains(':') || u.starts_with('/') || u.starts_with('\\') {
        return None;
    }
    let u = u.split(['?', '#']).next().unwrap_or(u);
    let u = percent_decode(u);
    let rel = Path::new(&u);
    let mut depth = 0i32;
    for c in rel.components() {
        match c {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
            }
            Component::Prefix(_) | Component::RootDir => return None,
        }
    }
    Some(dir.join(rel))
}

/// `%20` 같은 퍼센트 부호를 푼다(그림 경로의 공백·한글). 깨진 부호는 그대로 둔다.
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

/// 그림 파일 확장자 → MIME. 모르는 것은 `None`.
pub fn image_mime(path: &std::path::Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        _ => return None,
    })
}
