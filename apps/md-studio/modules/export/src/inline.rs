//! 붙여넣기용 **인라인 스타일 HTML** — 원본 「인라인 스타일 HTML」 대상(`exportHtml.ts` 의 `naver` 갈래).
//!
//! 네이버 스마트에디터·티스토리·브런치처럼 `<style>` 을 버리고 인라인 `style` 만 받는 편집기에 붙여넣는다.
//! 원본은 웹 페이지가 그린 DOM 을 고쳐 지었고, 여기는 mdast 에서 곧장 짓는다. 규칙은 원본 그대로다:
//!
//! 1. 제목 태그가 없다 — 제목은 **글자가 큰 `<p>`**(크기는 네이버 눈금 13·15·16·19·24·28 위의 수).
//! 2. 서식이 바뀔 때마다 `<span>` 을 끊고(납작한 런), 굵기는 `<b>` 로도 함께 담는다.
//! 3. **런마다 크기·굵기·기울임·밑줄을 기본값까지 전부 적는다**(`normal`·`none`) — 적지 않은 런은 앞 런의
//!    서식을 물려받는다(원본 실측 2026-09-07). 가장 어기기 쉬운 규칙이다.
//! 4. 블록에는 여백만(표만 테두리) — 테두리·배경을 준 `<p>` 는 표가 된다.
//! 5. 코드 블록은 `<p>` + `<br>` 로 다시 짓고 **4500자 이하 덩이로 줄 경계에서만** 나눈다.
//! 6. 그림은 「그림 #N. 설명」 자리 표시자로 바꾼다(그림만 있는 문단은 가운데 캡션 줄).
//! 7. 목록은 기호(•◦‣·번호·☑☐)를 붙인 `<p>` 들로 펴고 단계마다 22px 들여 쓴다.
//! 8. 수식은 원문(`$…$`·`$$…$$`) 글자로 둔다.

use std::collections::HashMap;
use std::fmt::Write as _;

use markdown::mdast::{AlignKind, Definition, Node};

use crate::ast::{self, escape_html};

/// 본문 글자 크기(px) — 네이버 기본이자 눈금 위의 값.
pub const BODY_PX: u32 = 15;
/// 코드 글자 크기(px) — 눈금의 13.
pub const CODE_PX: u32 = 13;
/// 목록 한 단계 들여쓰기(px).
pub const INDENT_PX: u32 = 22;
/// 코드 블록 한 덩이의 최대 글자 수(네이버 5000자 제약에 여유).
pub const CODE_MAX_CHARS: usize = 4500;
const CODE_FONT: &str = "Consolas,'D2Coding ligature','D2Coding',monospace";
const LINK_COLOR: &str = "#1a6fc4";

fn fs_class(px: u32) -> Option<&'static str> {
    Some(match px {
        13 => "se-fs-fs13",
        15 => "se-fs-fs15",
        16 => "se-fs-fs16",
        19 => "se-fs-fs19",
        24 => "se-fs-fs24",
        28 => "se-fs-fs28",
        _ => return None,
    })
}

/// 제목 단계별 크기 — 편집기 화면 크기를 눈금에 붙인 값(원본 `HEADING_PX`).
pub fn heading_px(depth: u8) -> u32 {
    match depth {
        1 => 24,
        2 => 19,
        3 => 16,
        4 | 5 => BODY_PX,
        _ => 13,
    }
}

fn heading_margin(depth: u8) -> &'static str {
    match depth {
        1 => "margin:20px 0 10px;line-height:1.4;",
        2 => "margin:18px 0 9px;line-height:1.4;",
        3 => "margin:16px 0 8px;line-height:1.4;",
        4 => "margin:14px 0 7px;line-height:1.5;",
        _ => "margin:12px 0 6px;line-height:1.6;",
    }
}

const P_STYLE: &str = "margin:6px 0;line-height:1.7;";
const BLOCKQUOTE_STYLE: &str = "margin:8px 0;";
const TABLE_STYLE: &str = "border-collapse:collapse;margin:10px 0;";
const TH_STYLE: &str = "border:1px solid #c8c8c8;padding:6px 10px;background-color:#f2f2f2;text-align:left;";
const TD_STYLE: &str = "border:1px solid #c8c8c8;padding:6px 10px;";
const HR_STYLE: &str = "border:none;border-top:1px solid #c8c8c8;margin:16px 0;";

/// 결과.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InlineResult {
    /// 본문 조각(껍데기 없음).
    pub html: String,
    /// 자리 표시자로 바꾼 그림 수.
    pub image_count: usize,
}

#[derive(Clone, Default, PartialEq, Eq, Debug)]
struct Flags {
    bold: bool,
    italic: bool,
    strike: bool,
    underline: bool,
    code: bool,
    href: String,
}

#[derive(Clone, Debug)]
struct Run {
    /// `"\n"` 이면 줄바꿈(`<br>`).
    text: String,
    flags: Flags,
}

struct Ctx {
    defs: HashMap<String, Definition>,
    images: usize,
}

/// 마크다운 → 붙여넣기용 인라인 스타일 HTML.
pub fn inline_html(md: &str) -> InlineResult {
    let root = ast::parse(md);
    let mut cx = Ctx { defs: ast::definitions(&root), images: 0 };
    let mut out = String::new();
    if let Some(children) = root.children() {
        blocks(children, &mut cx, &mut out);
    }
    InlineResult { html: out, image_count: cx.images }
}

fn blocks(nodes: &[Node], cx: &mut Ctx, out: &mut String) {
    for n in nodes {
        block(n, cx, out);
    }
}

fn block(node: &Node, cx: &mut Ctx, out: &mut String) {
    match node {
        Node::Paragraph(p) => {
            // 그림 하나만 있는 문단은 가운데 캡션 줄로
            if let [only] = p.children.as_slice()
                && let Some((alt, url)) = image_of(only, cx)
            {
                cx.images += 1;
                let text = caption_text(&alt, &url, cx.images);
                let _ = write!(
                    out,
                    "<p style=\"margin:8px 0;text-align:center;line-height:1.6;\"><span class=\"{}\" style=\"font-size:{CODE_PX}px;font-weight:normal;font-style:normal;text-decoration:none;color:#767676;\">{}</span></p>",
                    fs_class(CODE_PX).unwrap_or_default(),
                    escape_html(&text)
                );
                return;
            }
            let runs = collect(&p.children, cx);
            paragraph(P_STYLE, &runs, BODY_PX, false, out);
        }
        Node::Heading(h) => {
            let runs = collect(&h.children, cx);
            paragraph(heading_margin(h.depth), &runs, heading_px(h.depth), true, out);
        }
        Node::Code(c) => code_block(&c.value, out),
        Node::Math(m) => {
            let runs = vec![Run { text: format!("$${}$$", m.value), flags: Flags::default() }];
            paragraph(P_STYLE, &runs, BODY_PX, false, out);
        }
        Node::Blockquote(q) => {
            let _ = write!(out, "<blockquote style=\"{BLOCKQUOTE_STYLE}\">");
            blocks(&q.children, cx, out);
            out.push_str("</blockquote>");
        }
        Node::List(_) => list(node, 0, cx, out),
        Node::Table(t) => {
            let _ = write!(out, "<table style=\"{TABLE_STYLE}\"><tbody>");
            for (ri, row) in t.children.iter().enumerate() {
                let Node::TableRow(row) = row else { continue };
                out.push_str("<tr>");
                for (ci, cell) in row.children.iter().enumerate() {
                    let Node::TableCell(cell) = cell else { continue };
                    let (tag, base, bold) = if ri == 0 { ("th", TH_STYLE, true) } else { ("td", TD_STYLE, false) };
                    let align = match t.align.get(ci) {
                        Some(AlignKind::Left) => "text-align:left;",
                        Some(AlignKind::Right) => "text-align:right;",
                        Some(AlignKind::Center) => "text-align:center;",
                        _ => "",
                    };
                    let _ = write!(out, "<{tag} style=\"{base}{align}\">");
                    let runs = collect(&cell.children, cx);
                    spans(&runs, BODY_PX, bold, out);
                    let _ = write!(out, "</{tag}>");
                }
                out.push_str("</tr>");
            }
            out.push_str("</tbody></table>");
        }
        Node::ThematicBreak(_) => {
            let _ = write!(out, "<hr style=\"{HR_STYLE}\">");
        }
        Node::FootnoteDefinition(f) => {
            let label = f.label.clone().unwrap_or_else(|| f.identifier.clone());
            let mut runs = vec![Run { text: format!("[{label}] "), flags: Flags::default() }];
            for c in &f.children {
                match c {
                    Node::Paragraph(p) => runs.extend(collect(&p.children, cx)),
                    other => {
                        if !runs.is_empty() {
                            paragraph(P_STYLE, &runs, BODY_PX, false, out);
                            runs.clear();
                        }
                        block(other, cx, out);
                    }
                }
            }
            if !runs.is_empty() {
                paragraph(P_STYLE, &runs, BODY_PX, false, out);
            }
        }
        // 앞맺음·정의·원시 HTML 블록은 붙여넣을 글이 아니다(원시 HTML 은 받는 쪽이 어차피 버린다)
        Node::Yaml(_) | Node::Toml(_) | Node::Definition(_) | Node::Html(_) => {}
        other => {
            if let Some(children) = other.children() {
                blocks(children, cx, out);
            }
        }
    }
}

fn image_of(node: &Node, cx: &Ctx) -> Option<(String, String)> {
    match node {
        Node::Image(i) => Some((i.alt.clone(), i.url.clone())),
        Node::ImageReference(r) => {
            let url = cx.defs.get(&r.identifier.to_lowercase()).map(|d| d.url.clone()).unwrap_or_default();
            Some((r.alt.clone(), url))
        }
        _ => None,
    }
}

/// 「그림 #N. 설명」 — 설명이 없으면 파일 이름, 그것도 없으면 번호만.
pub fn caption_text(alt: &str, url: &str, index: usize) -> String {
    let mut label = alt.trim().to_string();
    if label.is_empty() {
        let name = url.rsplit(['/', '\\']).next().unwrap_or_default();
        label = name.split(['?', '#']).next().unwrap_or_default().to_string();
    }
    if label.is_empty() { format!("그림 #{index}.") } else { format!("그림 #{index}. {label}") }
}

fn paragraph(style: &str, runs: &[Run], px: u32, base_bold: bool, out: &mut String) {
    if runs.iter().all(|r| r.text.trim().is_empty() && r.text != "\n") {
        return;
    }
    let _ = write!(out, "<p style=\"{style}\">");
    spans(runs, px, base_bold, out);
    out.push_str("</p>");
}

fn collect(nodes: &[Node], cx: &mut Ctx) -> Vec<Run> {
    let mut out = Vec::new();
    collect_into(nodes, &Flags::default(), cx, &mut out);
    out
}

fn push(out: &mut Vec<Run>, text: impl Into<String>, flags: &Flags) {
    let text = text.into();
    if text.is_empty() {
        return;
    }
    // 같은 서식이 이어지면 한 런으로(span 을 덜 끊는다)
    if text != "\n"
        && let Some(last) = out.last_mut()
        && last.text != "\n"
        && last.flags == *flags
    {
        last.text.push_str(&text);
        return;
    }
    out.push(Run { text, flags: flags.clone() });
}

fn collect_into(nodes: &[Node], flags: &Flags, cx: &mut Ctx, out: &mut Vec<Run>) {
    let mut f = flags.clone();
    for n in nodes {
        match n {
            Node::Text(t) => push(out, t.value.replace('\n', " "), &f),
            Node::Break(_) => push(out, "\n", &f),
            Node::InlineCode(c) => push(out, c.value.clone(), &Flags { code: true, ..f.clone() }),
            Node::InlineMath(m) => push(out, format!("${}$", m.value), &f),
            Node::Strong(s) => collect_into(&s.children, &Flags { bold: true, ..f.clone() }, cx, out),
            Node::Emphasis(e) => collect_into(&e.children, &Flags { italic: true, ..f.clone() }, cx, out),
            Node::Delete(d) => collect_into(&d.children, &Flags { strike: true, ..f.clone() }, cx, out),
            Node::Link(l) => collect_into(&l.children, &Flags { href: l.url.clone(), ..f.clone() }, cx, out),
            Node::LinkReference(r) => {
                let href = cx.defs.get(&r.identifier.to_lowercase()).map(|d| d.url.clone()).unwrap_or_default();
                collect_into(&r.children, &Flags { href, ..f.clone() }, cx, out);
            }
            Node::Image(_) | Node::ImageReference(_) => {
                if let Some((alt, url)) = image_of(n, cx) {
                    cx.images += 1;
                    let text = caption_text(&alt, &url, cx.images);
                    push(out, text, &f);
                }
            }
            Node::FootnoteReference(r) => {
                let label = r.label.clone().unwrap_or_else(|| r.identifier.clone());
                push(out, format!("[{label}]"), &f);
            }
            // 문장 속 원시 HTML: 줄바꿈과 단순 서식 태그만 알아듣는다(그 밖은 받는 쪽이 어차피 버린다)
            Node::Html(h) => match h.value.trim().to_ascii_lowercase().as_str() {
                "<br>" | "<br/>" | "<br />" => push(out, "\n", &f),
                "<u>" | "<ins>" => f.underline = true,
                "</u>" | "</ins>" => f.underline = false,
                "<b>" | "<strong>" => f.bold = true,
                "</b>" | "</strong>" => f.bold = flags.bold,
                "<i>" | "<em>" => f.italic = true,
                "</i>" | "</em>" => f.italic = flags.italic,
                "<s>" | "<del>" | "<strike>" => f.strike = true,
                "</s>" | "</del>" | "</strike>" => f.strike = flags.strike,
                _ => {}
            },
            other => {
                if let Some(children) = other.children() {
                    collect_into(children, &f, cx, out);
                }
            }
        }
    }
}

/// 런 하나의 **완성된** 인라인 스타일(기본값까지 적는다 — 머리말 규칙 3).
fn run_style(f: &Flags, px: u32, base_bold: bool) -> String {
    let mut s = String::new();
    if f.code {
        let _ = write!(s, "font-family:{CODE_FONT};background-color:#f2f2f2;");
    }
    let size = if f.code { CODE_PX } else { px };
    let _ = write!(
        s,
        "font-size:{size}px;font-weight:{};font-style:{};",
        if f.bold || base_bold { "bold" } else { "normal" },
        if f.italic { "italic" } else { "normal" }
    );
    let mut deco = Vec::new();
    if f.strike {
        deco.push("line-through");
    }
    if f.underline || !f.href.is_empty() {
        deco.push("underline");
    }
    let _ = write!(s, "text-decoration:{};", if deco.is_empty() { "none".to_string() } else { deco.join(" ") });
    if !f.href.is_empty() {
        let _ = write!(s, "color:{LINK_COLOR};");
    }
    s
}

fn spans(runs: &[Run], px: u32, base_bold: bool, out: &mut String) {
    for r in runs {
        if r.text == "\n" {
            out.push_str("<br>");
            continue;
        }
        let mut inner = escape_html(&r.text);
        let wrap = |tag: &str, inner: &mut String| *inner = format!("<{tag}>{inner}</{tag}>");
        if r.flags.underline {
            wrap("u", &mut inner);
        }
        if r.flags.strike {
            wrap("s", &mut inner);
        }
        if r.flags.italic {
            wrap("i", &mut inner);
        }
        if r.flags.bold || base_bold {
            wrap("b", &mut inner);
        }
        let size = if r.flags.code { CODE_PX } else { px };
        let class = fs_class(size).map(|c| format!(" class=\"{c}\"")).unwrap_or_default();
        let span = format!("<span{class} style=\"{}\">{inner}</span>", run_style(&r.flags, px, base_bold));
        // 위험한 주소(`javascript:` …, docs/93 M2)는 링크 없이 글자만
        if r.flags.href.is_empty() || !crate::sanitize::safe_url(&r.flags.href, false) {
            out.push_str(&span);
        } else {
            let _ = write!(out, "<a href=\"{}\">{span}</a>", escape_html(&r.flags.href));
        }
    }
}

/// 코드 블록 → 4500자 이하 덩이들(줄 가운데서는 자르지 않는다).
pub fn code_chunks(code: &str) -> Vec<Vec<String>> {
    let text = code.replace("\r\n", "\n").replace('\r', "\n");
    let mut chunks = Vec::new();
    let mut chunk: Vec<String> = Vec::new();
    let mut chars = 0usize;
    for line in text.split('\n') {
        let n = line.chars().count();
        if !chunk.is_empty() && chars + n + 1 > CODE_MAX_CHARS {
            chunks.push(std::mem::take(&mut chunk));
            chars = 0;
        }
        chunk.push(line.to_string());
        chars += n + 1;
    }
    if !chunk.is_empty() {
        chunks.push(chunk);
    }
    chunks
}

fn code_block(code: &str, out: &mut String) {
    let style = run_style(&Flags { code: true, ..Flags::default() }, CODE_PX, false);
    let class = fs_class(CODE_PX).unwrap_or_default();
    for chunk in code_chunks(code) {
        out.push_str("<p style=\"margin:8px 0;line-height:1.6;\">");
        for (i, line) in chunk.iter().enumerate() {
            if i > 0 {
                out.push_str("<br>");
            }
            // 앞 공백은 붙여넣는 쪽이 접어 버리므로 줄바꿈 없는 공백(nbsp)으로, 빈 줄도 nbsp 하나
            let indent = line.len() - line.trim_start_matches(' ').len();
            let body = if line.is_empty() {
                "\u{a0}".to_string()
            } else {
                format!("{}{}", "\u{a0}".repeat(indent), &line[indent..])
            };
            let _ = write!(out, "<span class=\"{class}\" style=\"{style}\">{}</span>", escape_html(&body));
        }
        out.push_str("</p>");
    }
}

fn bullet_mark(depth: usize) -> &'static str {
    ["•", "◦", "‣"][depth % 3]
}

fn list(node: &Node, depth: usize, cx: &mut Ctx, out: &mut String) {
    let Node::List(l) = node else { return };
    let mut index = l.start.unwrap_or(1);
    for item in &l.children {
        let Node::ListItem(li) = item else { continue };
        let mark = match li.checked {
            Some(true) => "☑".to_string(),
            Some(false) => "☐".to_string(),
            None if l.ordered => {
                let m = format!("{index}.");
                index += 1;
                m
            }
            None => bullet_mark(depth).to_string(),
        };
        let mut runs = vec![Run { text: format!("{mark} "), flags: Flags::default() }];
        let mut after = String::new();
        let mut nested = Vec::new();
        for c in &li.children {
            match c {
                Node::Paragraph(p) => {
                    if runs.len() > 1 {
                        runs.push(Run { text: "\n".into(), flags: Flags::default() });
                    }
                    runs.extend(collect(&p.children, cx));
                }
                Node::Heading(h) => runs.extend(collect(&h.children, cx)),
                Node::List(_) => nested.push(c),
                other => block(other, cx, &mut after),
            }
        }
        let style = format!("margin:2px 0 2px {}px;line-height:1.7;", depth as u32 * INDENT_PX);
        let _ = write!(out, "<p style=\"{style}\">");
        spans(&runs, BODY_PX, false, out);
        out.push_str("</p>");
        out.push_str(&after);
        for n in nested {
            list(n, depth + 1, cx, out);
        }
    }
}
