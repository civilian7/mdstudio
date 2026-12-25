//! Word 문서(.docx) 내보내기 — Pandoc 없이 직접 짓는다(사용자 지적 2026-11-06 「내보내기에 .docx 가 없다」).
//!
//! .docx 는 zip + XML(WordprocessingML, ECMA-376 Transitional)이다. 크레이트(docx-rs 등)는 잠금 파일에 없고, 여기서 쓰는
//! 요소는 문단·런·표·번호·그림·각주 정도라 **zip(이미 쓰는 판) + 직접 쓰는 XML** 이 가장 가볍다([`crate::hwpx`] 와 같은 방식).
//! 읽기는 [`crate::doc_import::docx_to_markdown`] — 시험이 둘을 왕복시킨다.
//!
//! 지은 부품: `[Content_Types].xml`·`_rels/.rels`·`docProps/{core,app}.xml`·`word/{document,styles,numbering,settings}.xml`·
//! `word/_rels/document.xml.rels`·(각주가 있으면) `word/footnotes.xml`·`word/media/imageN.*`.
//!
//! - 제목 H1~H6 = Word 내장 스타일(styleId `Heading1`…, 이름 `heading 1`…). Word 는 내장 스타일을 **이름**으로 알아보므로
//!   한국어 Word 에서도 「제목 1」로 보이고 탐색 창·목차에 잡힌다(`outlineLvl` 도 단다).
//! - 본문 맑은 고딕 11pt(`eastAsia` 포함, 언어 ko-KR), A4·여백 20mm. 코드는 Consolas(동아시아 D2Coding) + 음영.
//! - 목록 = `numbering.xml`(글머리표 하나 + 번호 목록마다 새 번호 매기기로 시작 번호를 지킨다), 중첩은 `ilvl`.
//!   할 일 목록은 번호 없이 ☐/☑ + 들여쓰기.
//! - 링크 = 하이퍼링크 관계(바깥 주소). 문서 안 `#앵커`는 책갈피가 없어 링크 모양 글로만.
//! - 그림 = 문서 폴더 안 로컬 PNG·JPEG·GIF·BMP 를 `word/media/` 에 담고 `wp:inline`(원 비율, 본문·칸 폭 안). 원격·없는 그림은
//!   `[그림: 대체 텍스트]` 글. 그림 바이트는 담을 때 한 번 더 읽는다(그림 많은 문서에서 메모리에 모두 쥐지 않는다).
//! - 수식 = [`MathMode::Image`] 면 RaTeX 로 구운 PNG 그림(문장 속은 베이스라인에 맞춰 내림), 아니면·못 구우면 원문 `$…$`.
//! - 각주 = `footnotes.xml`(진짜 Word 각주). 같은 각주를 두 번 가리키면 두 번째는 위첨자 번호 글, 각주 안의 링크·그림은 글로.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use markdown::mdast::{AlignKind, Definition, List, Node, Table};
use zip::write::SimpleFileOptions;

use crate::ast;
use crate::math_bake::MathMode;

/// A4(twip, 1/20pt).
const PAGE_W: i64 = 11906;
const PAGE_H: i64 = 16838;
/// 여백 20mm.
const MARGIN: i64 = 1134;
const TEXT_W: i64 = PAGE_W - 2 * MARGIN;
const TEXT_H: i64 = PAGE_H - 2 * MARGIN;
const EMU_PER_TWIP: i64 = 635;
/// 96dpi 화소 하나.
const EMU_PER_PX: f64 = 9525.0;
/// 목록 한 단계 들여쓰기·인용 들여쓰기(twip).
const LIST_STEP: i64 = 400;
const QUOTE_STEP: i64 = 400;
/// 표 칸 좌우 여백(twip).
const CELL_MARGIN: i64 = 100;
/// 글머리표 목록 번호(`numbering.xml`), 번호 목록은 이 뒤부터 하나씩.
const BULLET_NUM: u32 = 1;
/// 그림 파일 상한.
const MAX_IMAGE: u64 = 64 * 1024 * 1024;
const BODY_FONT: &str = "맑은 고딕";
const CODE_FONT: &str = "Consolas";
const CODE_FONT_EA: &str = "D2Coding";
const HEADINGS: [&str; 6] = ["Heading1", "Heading2", "Heading3", "Heading4", "Heading5", "Heading6"];

const NS_W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_WP: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_PIC: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// 내보내기 옵션.
#[derive(Clone, Debug, Default)]
pub struct DocxOptions {
    /// 문서 속성 제목(비면 앞맺음 `title:`·첫 제목).
    pub title: String,
    /// 문서 속성 작성자(비면 적지 않는다).
    pub author: String,
    /// 그림 기준 폴더(없으면 그림은 글로).
    pub doc_dir: Option<PathBuf>,
    /// 수식을 그림으로 낼지.
    pub math: MathMode,
}

/// 결과와 알릴 거리.
#[derive(Debug, Default)]
pub struct DocxResult {
    pub bytes: Vec<u8>,
    /// 그림으로 담은 수.
    pub pictures: usize,
    /// 글로 남긴 그림 수(원격·없는 그림·각주 안).
    pub images_as_text: usize,
    /// 그림으로 구운 수식 수.
    pub math_images: usize,
    /// 원문으로 남긴 수식 수(설정이 TeX 면 셈하지 않는다).
    pub math_as_text: usize,
    /// Word 각주로 넣은 수.
    pub footnotes: usize,
}

// ───────────────────────── 모양 ─────────────────────────

#[derive(Clone, Default)]
struct RStyle {
    bold: bool,
    italic: bool,
    strike: bool,
    code: bool,
    link: bool,
    sup: bool,
}

#[derive(Clone, Default)]
struct PStyle {
    style: Option<&'static str>,
    keep_next: bool,
    num: Option<(u32, u32)>,
    quote: u32,
    rule: bool,
    after: Option<u32>,
    ind: i64,
    jc: Option<&'static str>,
}

/// 문단 안 조각.
enum Inl {
    Text(String, RStyle),
    Br,
    /// 다 지은 `<w:r>…</w:r>`(그림·각주 참조).
    Raw(String),
    /// 하이퍼링크(관계 ID, 안 조각).
    Link(String, Vec<Inl>),
}

/// 담을 그림 하나: 파일(담을 때 다시 읽는다) 또는 구운 바이트(수식).
enum MediaSrc {
    File(PathBuf),
    Bytes(Vec<u8>),
}

struct Media {
    src: MediaSrc,
    ext: &'static str,
    rid: String,
}

/// 구운 수식 그림: (그림 번호, 논리 너비, 높이, 베이스라인).
type MathPic = (usize, f32, f32, f32);

struct Writer<'a> {
    opts: &'a DocxOptions,
    defs: HashMap<String, Definition>,
    foot_defs: HashMap<String, Vec<Node>>,
    body: String,
    /// (ID, 종류 꼬리, 대상, 바깥인가).
    rels: Vec<(String, &'static str, String, bool)>,
    link_rel: HashMap<String, String>,
    next_rel: usize,
    media: Vec<Media>,
    /// 파일 그림: 경로 → (번호, 화소 너비, 높이).
    media_by_path: HashMap<PathBuf, (usize, u32, u32)>,
    /// 수식: (TeX, 블록) → (번호, 논리 너비, 높이, 베이스라인).
    math_cache: HashMap<(String, bool), Option<MathPic>>,
    doc_pr: u32,
    /// 번호 목록마다(numId, ilvl, 시작 번호).
    ordered: Vec<(u32, u32, u32)>,
    foot_ids: HashMap<String, u32>,
    foot_queue: Vec<(u32, String)>,
    footnotes: Vec<String>,
    in_note: bool,
    /// 앞으로 짓는 첫 문단 맨 앞에 넣을 런(각주 표지).
    prefix: Option<String>,
    /// 표 칸 안이면 그림을 맞출 폭(EMU).
    cell_width: Option<i64>,
    result: DocxResult,
}

// ───────────────────────── XML 조각 ─────────────────────────

/// XML 글자 탈출 — XML 1.0 이 못 담는 제어 문자는 버린다.
fn xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
    out
}

/// 하이퍼링크 대상: 공백·한글·URI 에 못 쓰는 글자를 퍼센트 부호로(Word 는 잘못된 URI 를 「읽을 수 없는 내용」으로 본다).
fn uri(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    for b in url.trim().bytes() {
        let ok = b.is_ascii_alphanumeric() || b"-._~:/?#[]@!$&'()*+,;=%".contains(&b);
        if ok {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn rpr(s: &RStyle) -> String {
    let mut x = String::new();
    if s.link {
        x.push_str("<w:rStyle w:val=\"Hyperlink\"/>");
    }
    if s.code {
        let _ = write!(x, "<w:rFonts w:ascii=\"{CODE_FONT}\" w:hAnsi=\"{CODE_FONT}\" w:eastAsia=\"{CODE_FONT_EA}\" w:cs=\"{CODE_FONT}\"/>");
    }
    if s.bold {
        x.push_str("<w:b/><w:bCs/>");
    }
    if s.italic {
        x.push_str("<w:i/><w:iCs/>");
    }
    if s.strike {
        x.push_str("<w:strike/>");
    }
    if s.code {
        x.push_str("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F2F2F2\"/>");
    }
    if s.sup {
        x.push_str("<w:vertAlign w:val=\"superscript\"/>");
    }
    if x.is_empty() { x } else { format!("<w:rPr>{x}</w:rPr>") }
}

/// 문단 속성 — 스키마 순서(pStyle, keepNext, numPr, pBdr, spacing, ind, jc)를 지킨다.
fn ppr(p: &PStyle) -> String {
    let mut x = String::new();
    if let Some(s) = p.style {
        let _ = write!(x, "<w:pStyle w:val=\"{s}\"/>");
    }
    if p.keep_next {
        x.push_str("<w:keepNext/>");
    }
    if let Some((id, lvl)) = p.num {
        let _ = write!(x, "<w:numPr><w:ilvl w:val=\"{lvl}\"/><w:numId w:val=\"{id}\"/></w:numPr>");
    }
    if p.quote > 0 || p.rule {
        x.push_str("<w:pBdr>");
        if p.quote > 0 {
            x.push_str("<w:left w:val=\"single\" w:sz=\"18\" w:space=\"8\" w:color=\"BFBFBF\"/>");
        }
        if p.rule {
            x.push_str("<w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"BFBFBF\"/>");
        }
        x.push_str("</w:pBdr>");
    }
    if let Some(a) = p.after {
        let _ = write!(x, "<w:spacing w:before=\"0\" w:after=\"{a}\"/>");
    }
    match p.num {
        // 번호 목록의 들여쓰기는 numbering.xml 이 준다 — 인용 안이면 그만큼 더 민다
        Some((_, lvl)) if p.ind > 0 => {
            let _ = write!(x, "<w:ind w:left=\"{}\" w:hanging=\"{LIST_STEP}\"/>", p.ind + LIST_STEP * (i64::from(lvl) + 1));
        }
        Some(_) => {}
        None if p.ind > 0 => {
            let _ = write!(x, "<w:ind w:left=\"{}\"/>", p.ind);
        }
        None => {}
    }
    if let Some(j) = p.jc {
        let _ = write!(x, "<w:jc w:val=\"{j}\"/>");
    }
    if x.is_empty() { x } else { format!("<w:pPr>{x}</w:pPr>") }
}

fn text_run(text: &str, s: &RStyle, out: &mut String) {
    if text.is_empty() {
        return;
    }
    out.push_str("<w:r>");
    out.push_str(&rpr(s));
    let mut buf = String::new();
    let flush = |buf: &mut String, out: &mut String| {
        if !buf.is_empty() {
            let _ = write!(out, "<w:t xml:space=\"preserve\">{}</w:t>", xml(buf));
            buf.clear();
        }
    };
    for c in text.chars() {
        match c {
            '\t' => {
                flush(&mut buf, out);
                out.push_str("<w:tab/>");
            }
            '\n' => {
                flush(&mut buf, out);
                out.push_str("<w:br/>");
            }
            c => buf.push(c),
        }
    }
    flush(&mut buf, out);
    out.push_str("</w:r>");
}

fn write_runs(items: &[Inl], out: &mut String) {
    for it in items {
        match it {
            Inl::Text(t, s) => text_run(t, s, out),
            Inl::Br => out.push_str("<w:r><w:br/></w:r>"),
            Inl::Raw(r) => out.push_str(r),
            Inl::Link(rid, inner) => {
                let _ = write!(out, "<w:hyperlink r:id=\"{rid}\" w:history=\"1\">");
                write_runs(inner, out);
                out.push_str("</w:hyperlink>");
            }
        }
    }
}

fn label(alt: &str, url: &str) -> String {
    if !alt.trim().is_empty() {
        return alt.trim().to_string();
    }
    url.rsplit(['/', '\\']).next().unwrap_or("").to_string()
}

/// 그림 하나(`wp:inline`). 크기는 EMU.
fn drawing(rid: &str, cx: i64, cy: i64, id: u32, descr: &str, position: Option<i64>) -> String {
    let descr = xml(descr);
    let pos = position.filter(|p| *p != 0).map(|p| format!("<w:rPr><w:position w:val=\"{p}\"/></w:rPr>")).unwrap_or_default();
    format!(
        "<w:r>{pos}<w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/>\
<wp:effectExtent l=\"0\" t=\"0\" r=\"0\" b=\"0\"/><wp:docPr id=\"{id}\" name=\"그림 {id}\" descr=\"{descr}\"/>\
<wp:cNvGraphicFramePr><a:graphicFrameLocks xmlns:a=\"{NS_A}\" noChangeAspect=\"1\"/></wp:cNvGraphicFramePr>\
<a:graphic xmlns:a=\"{NS_A}\"><a:graphicData uri=\"{NS_PIC}\"><pic:pic xmlns:pic=\"{NS_PIC}\">\
<pic:nvPicPr><pic:cNvPr id=\"{id}\" name=\"image{id}\" descr=\"{descr}\"/><pic:cNvPicPr/></pic:nvPicPr>\
<pic:blipFill><a:blip r:embed=\"{rid}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
<pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr>\
</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"
    )
}

// ───────────────────────── 짓기 ─────────────────────────

impl Writer<'_> {
    fn rel(&mut self, kind: &'static str, target: String, external: bool) -> String {
        self.next_rel += 1;
        let id = format!("rId{}", self.next_rel);
        self.rels.push((id.clone(), kind, target, external));
        id
    }

    fn para(&mut self, p: &PStyle, items: &[Inl]) {
        self.body.push_str("<w:p>");
        self.body.push_str(&ppr(p));
        if let Some(pre) = self.prefix.take() {
            self.body.push_str(&pre);
        }
        let mut runs = String::new();
        write_runs(items, &mut runs);
        self.body.push_str(&runs);
        self.body.push_str("</w:p>");
    }

    fn inline(&mut self, nodes: &[Node], s: &RStyle, out: &mut Vec<Inl>) {
        for n in nodes {
            match n {
                Node::Text(t) => out.push(Inl::Text(t.value.replace('\n', " "), s.clone())),
                Node::Break(_) => out.push(Inl::Br),
                Node::InlineCode(c) => out.push(Inl::Text(c.value.clone(), RStyle { code: true, ..s.clone() })),
                Node::InlineMath(m) => match self.math(&m.value, false) {
                    Some(r) => out.push(r),
                    None => out.push(Inl::Text(format!("${}$", m.value), s.clone())),
                },
                Node::Strong(x) => self.inline(&x.children, &RStyle { bold: true, ..s.clone() }, out),
                Node::Emphasis(x) => self.inline(&x.children, &RStyle { italic: true, ..s.clone() }, out),
                Node::Delete(x) => self.inline(&x.children, &RStyle { strike: true, ..s.clone() }, out),
                Node::Link(l) => self.link(&l.url, &l.children, s, out),
                Node::LinkReference(r) => match self.defs.get(&r.identifier.to_lowercase()).map(|d| d.url.clone()) {
                    Some(url) => self.link(&url, &r.children, s, out),
                    None => self.inline(&r.children, s, out),
                },
                Node::Image(i) => self.image(&i.url, &i.alt, s, out),
                Node::ImageReference(i) => {
                    let url = self.defs.get(&i.identifier.to_lowercase()).map(|d| d.url.clone()).unwrap_or_default();
                    self.image(&url, &i.alt, s, out);
                }
                Node::FootnoteReference(r) => {
                    let label = r.label.clone().unwrap_or_else(|| r.identifier.clone());
                    out.push(self.footnote_ref(&r.identifier, &label, s));
                }
                Node::Html(h) => {
                    if matches!(h.value.trim().to_ascii_lowercase().as_str(), "<br>" | "<br/>" | "<br />") {
                        out.push(Inl::Br);
                    }
                }
                other => {
                    if let Some(ch) = other.children() {
                        self.inline(ch, s, out);
                    }
                }
            }
        }
    }

    fn link(&mut self, url: &str, children: &[Node], s: &RStyle, out: &mut Vec<Inl>) {
        let url = url.trim();
        let ls = RStyle { link: true, ..s.clone() };
        // 각주 안(관계를 따로 두지 않는다)·빈 주소·문서 안 앵커(책갈피 없음)는 링크 모양 글로
        if self.in_note || url.is_empty() || url.starts_with('#') {
            // 각주 안은 누를 수 없으니 링크 모양도 내지 않는다(글 뒤에 주소)
            let st = if self.in_note { s.clone() } else { ls };
            self.inline(children, &st, out);
            if self.in_note && !url.is_empty() && !url.starts_with('#') {
                out.push(Inl::Text(format!(" ({url})"), s.clone()));
            }
            return;
        }
        let target = uri(url);
        let rid = match self.link_rel.get(&target) {
            Some(r) => r.clone(),
            None => {
                let r = self.rel("hyperlink", target.clone(), true);
                self.link_rel.insert(target, r.clone());
                r
            }
        };
        let mut inner = Vec::new();
        self.inline(children, &ls, &mut inner);
        if inner.is_empty() {
            inner.push(Inl::Text(url.to_string(), ls));
        }
        out.push(Inl::Link(rid, inner));
    }

    fn image(&mut self, url: &str, alt: &str, s: &RStyle, out: &mut Vec<Inl>) {
        match self.picture(url, alt) {
            Some(r) => {
                self.result.pictures += 1;
                out.push(r);
            }
            None => {
                self.result.images_as_text += 1;
                out.push(Inl::Text(format!("[그림: {}]", label(alt, url)), s.clone()));
            }
        }
    }

    fn next_doc_pr(&mut self) -> u32 {
        self.doc_pr += 1;
        self.doc_pr
    }

    fn max_width(&self) -> f64 {
        self.cell_width.unwrap_or(TEXT_W * EMU_PER_TWIP) as f64
    }

    /// 문서 폴더 안 로컬 그림 → 그림 런. 못 담으면 `None`.
    fn picture(&mut self, url: &str, alt: &str) -> Option<Inl> {
        if self.in_note {
            return None;
        }
        let path = ast::local_image_path(url, self.opts.doc_dir.as_deref())?;
        let (ix, pw, ph) = match self.media_by_path.get(&path) {
            Some(v) => *v,
            None => {
                std::fs::metadata(&path).ok().filter(|m| m.is_file() && m.len() <= MAX_IMAGE)?;
                let bytes = std::fs::read(&path).ok()?;
                let (ext, w, h) = crate::hwpx::image_info(&bytes)?;
                drop(bytes);
                let rid = self.rel("image", String::new(), false);
                let ix = self.media.len();
                self.rels.last_mut().expect("방금 넣음").2 = format!("media/image{}.{ext}", ix + 1);
                self.media.push(Media { src: MediaSrc::File(path.clone()), ext, rid });
                self.media_by_path.insert(path, (ix, w, h));
                (ix, w, h)
            }
        };
        let (w, h) = (f64::from(pw) * EMU_PER_PX, f64::from(ph) * EMU_PER_PX);
        let scale = (self.max_width() / w).min(TEXT_H as f64 * EMU_PER_TWIP as f64 * 0.9 / h).min(1.0);
        let (cx, cy) = ((w * scale).round().max(1.0) as i64, (h * scale).round().max(1.0) as i64);
        let id = self.next_doc_pr();
        let rid = self.media[ix].rid.clone();
        Some(Inl::Raw(drawing(&rid, cx, cy, id, &label(alt, url), None)))
    }

    /// 다이어그램 코드 블록 → 구운 PNG 그림 런(밝은 테마). 다이어그램 언어가 아니거나 굽지 못하면 `None`.
    fn diagram(&mut self, lang: &str, source: &str) -> Option<Inl> {
        let kind = md_studio_render::diagram_kind(lang)?;
        let pic = md_studio_render::diagram_png(kind, source, &md_studio_render::DiagramOptions::default()).ok()?;
        let rid = self.rel("image", String::new(), false);
        let ix = self.media.len();
        self.rels.last_mut().expect("방금 넣음").2 = format!("media/image{}.png", ix + 1);
        self.media.push(Media { src: MediaSrc::Bytes(pic.png), ext: "png", rid: rid.clone() });
        let (w, h) = (f64::from(pic.width) * EMU_PER_PX, f64::from(pic.height) * EMU_PER_PX);
        let scale = (self.max_width() / w).min(TEXT_H as f64 * EMU_PER_TWIP as f64 * 0.9 / h).min(1.0);
        let (cx, cy) = ((w * scale).round().max(1.0) as i64, (h * scale).round().max(1.0) as i64);
        let id = self.next_doc_pr();
        self.result.pictures += 1;
        Some(Inl::Raw(drawing(&rid, cx, cy, id, "diagram", None)))
    }

    /// 수식 → 구운 PNG 그림 런. 설정이 TeX 이거나 못 구우면 `None`(부르는 쪽이 원문 글로).
    fn math(&mut self, tex: &str, display: bool) -> Option<Inl> {
        if self.opts.math == MathMode::Tex {
            return None;
        }
        if self.in_note {
            self.result.math_as_text += 1;
            return None;
        }
        let key = (tex.to_string(), display);
        let got = match self.math_cache.get(&key) {
            Some(g) => *g,
            None => {
                // 본문 11pt = 96dpi 에서 14.67px, 두 배로 구워 인쇄에도 또렷하게
                let opts = md_studio_render::MathOptions { font_px: 11.0 * 96.0 / 72.0, display, color: [0x1f, 0x1f, 0x1f], scale: 2.0 };
                let g = md_studio_render::math_png(tex, &opts).ok().map(|p| {
                    let rid = self.rel("image", String::new(), false);
                    let ix = self.media.len();
                    self.rels.last_mut().expect("방금 넣음").2 = format!("media/image{}.png", ix + 1);
                    self.media.push(Media { src: MediaSrc::Bytes(p.png), ext: "png", rid });
                    (ix, p.width, p.height, p.baseline.unwrap_or(p.height))
                });
                self.math_cache.insert(key, g);
                g
            }
        };
        let Some((ix, w, h, base)) = got else {
            self.result.math_as_text += 1;
            return None;
        };
        let below = f64::from((h - base).max(0.0));
        let (w, h) = (f64::from(w) * EMU_PER_PX, f64::from(h) * EMU_PER_PX);
        let scale = (self.max_width() / w).min(1.0);
        let (cx, cy) = ((w * scale).round().max(1.0) as i64, (h * scale).round().max(1.0) as i64);
        // 문장 속 수식: 그림 아래 끝을 베이스라인 아래로(반 포인트, 96dpi px × 0.75pt × 2)
        let position = (!display).then(|| -((below * 0.75 * 2.0 * scale).round() as i64));
        let id = self.next_doc_pr();
        let rid = self.media[ix].rid.clone();
        self.result.math_images += 1;
        Some(Inl::Raw(drawing(&rid, cx, cy, id, tex.trim(), position)))
    }

    fn footnote_ref(&mut self, identifier: &str, label: &str, s: &RStyle) -> Inl {
        let key = identifier.to_lowercase();
        let sup = RStyle { sup: true, ..s.clone() };
        if self.in_note || !self.foot_defs.contains_key(&key) {
            return Inl::Text(format!("[{label}]"), s.clone());
        }
        if let Some(n) = self.foot_ids.get(&key) {
            // Word 각주는 한 자리에서만 가리킨다 — 다시 가리키면 그 번호를 위첨자 글로
            return Inl::Text(n.to_string(), sup);
        }
        let n = self.foot_ids.len() as u32 + 1;
        self.foot_ids.insert(key.clone(), n);
        self.foot_queue.push((n, key));
        Inl::Raw(format!("<w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr><w:footnoteReference w:id=\"{n}\"/></w:r>"))
    }

    fn blocks(&mut self, nodes: &[Node], cs: &RStyle, ps: &PStyle) {
        for n in nodes {
            self.block(n, cs, ps);
        }
    }

    fn block(&mut self, node: &Node, cs: &RStyle, ps: &PStyle) {
        match node {
            Node::Paragraph(p) => {
                let mut items = Vec::new();
                self.inline(&p.children, cs, &mut items);
                self.para(ps, &items);
            }
            Node::Heading(h) => {
                let d = usize::from(h.depth.clamp(1, 6));
                let mut items = Vec::new();
                self.inline(&h.children, cs, &mut items);
                self.para(&PStyle { style: Some(HEADINGS[d - 1]), ..ps.clone() }, &items);
            }
            // 다이어그램 코드 블록(mermaid·dot)은 구운 그림으로 — 굽지 못하면 코드 그대로(2026-11-10)
            Node::Code(c) if c.lang.as_deref().is_some_and(|l| md_studio_render::diagram_kind(l).is_some()) && !self.in_note => {
                match c.lang.as_deref().and_then(|l| self.diagram(l, &c.value)) {
                    Some(item) => self.para(&PStyle { jc: Some("center"), ..ps.clone() }, &[item]),
                    None => {
                        let st = PStyle { style: Some("CodeBlock"), ..ps.clone() };
                        let mut x = String::new();
                        text_run(&c.value, &RStyle::default(), &mut x);
                        self.para(&st, &[Inl::Raw(x)]);
                    }
                }
            }
            Node::Code(c) => {
                let st = PStyle { style: Some("CodeBlock"), ..ps.clone() };
                let mut x = String::new();
                text_run(&c.value, &RStyle::default(), &mut x);
                self.para(&st, &[Inl::Raw(x)]);
            }
            Node::Math(m) => {
                let st = PStyle { jc: Some("center"), ..ps.clone() };
                let item = self.math(&m.value, true).unwrap_or_else(|| Inl::Text(format!("$${}$$", m.value), cs.clone()));
                self.para(&st, &[item]);
            }
            Node::Blockquote(q) => {
                let st = PStyle { style: ps.style.or(Some("Quote")), quote: ps.quote + 1, ind: ps.ind + QUOTE_STEP, ..ps.clone() };
                self.blocks(&q.children, cs, &st);
            }
            Node::List(l) => self.list(l, 0, cs, ps),
            Node::Table(t) => self.table(t, cs, ps),
            Node::ThematicBreak(_) => self.para(&PStyle { rule: true, ..ps.clone() }, &[]),
            Node::FootnoteDefinition(_) | Node::Yaml(_) | Node::Toml(_) | Node::Definition(_) | Node::Html(_) => {}
            other => {
                if let Some(ch) = other.children() {
                    self.blocks(ch, cs, ps);
                }
            }
        }
    }

    fn list(&mut self, l: &List, depth: u32, cs: &RStyle, ps: &PStyle) {
        let lvl = depth.min(8);
        let num = if l.ordered {
            let id = BULLET_NUM + 2 + self.ordered.len() as u32;
            self.ordered.push((id, lvl, l.start.unwrap_or(1)));
            id
        } else {
            BULLET_NUM
        };
        let cont = PStyle { num: None, ind: ps.ind + LIST_STEP * (i64::from(lvl) + 1), after: Some(60), ..ps.clone() };
        for item in &l.children {
            let Node::ListItem(li) = item else { continue };
            let mut first = true;
            for c in &li.children {
                match c {
                    Node::Paragraph(p) if first => {
                        let mut items = Vec::new();
                        let st = match li.checked {
                            Some(done) => {
                                items.push(Inl::Text(if done { "☑ " } else { "☐ " }.into(), cs.clone()));
                                cont.clone()
                            }
                            None => PStyle { num: Some((num, lvl)), after: Some(60), ..ps.clone() },
                        };
                        self.inline(&p.children, cs, &mut items);
                        self.para(&st, &items);
                        first = false;
                    }
                    Node::List(inner) => self.list(inner, depth + 1, cs, ps),
                    other => {
                        self.block(other, cs, &cont);
                        first = false;
                    }
                }
            }
            if first && li.children.is_empty() {
                let st = PStyle { num: Some((num, lvl)), after: Some(60), ..ps.clone() };
                self.para(&st, &[]);
            }
        }
    }

    fn table(&mut self, t: &Table, cs: &RStyle, ps: &PStyle) {
        let rows: Vec<&Vec<Node>> = t.children.iter().filter_map(|r| if let Node::TableRow(r) = r { Some(&r.children) } else { None }).collect();
        let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        if cols == 0 {
            return;
        }
        // 칸 폭: 글자 폭(한글 2칸)에 비례
        let mut weight = vec![2usize; cols];
        for r in &rows {
            for (ci, c) in r.iter().enumerate() {
                let w: usize = ast::plain_text(c).chars().map(|ch| if ch.is_ascii() { 1 } else { 2 }).sum();
                weight[ci] = weight[ci].max(w.min(60));
            }
        }
        let avail = (TEXT_W - ps.ind).max(TEXT_W / 2);
        let total: usize = weight.iter().sum();
        let mut widths: Vec<i64> = weight.iter().map(|w| ((*w as f64 / total as f64) * avail as f64) as i64).map(|w| w.max(600)).collect();
        let sum: i64 = widths.iter().sum();
        if sum > avail {
            widths = widths.iter().map(|w| (*w as f64 * avail as f64 / sum as f64) as i64).collect();
        }
        let table_w: i64 = widths.iter().sum();
        // 표가 맞붙으면 Word 가 하나로 합친다 — 사이에 빈 문단
        if self.body.ends_with("</w:tbl>") {
            self.body.push_str("<w:p/>");
        }
        let mut x = String::new();
        let _ = write!(x, "<w:tbl><w:tblPr><w:tblW w:w=\"{table_w}\" w:type=\"dxa\"/>");
        if ps.ind > 0 {
            let _ = write!(x, "<w:tblInd w:w=\"{}\" w:type=\"dxa\"/>", ps.ind);
        }
        x.push_str("<w:tblBorders>");
        for side in ["top", "left", "bottom", "right", "insideH", "insideV"] {
            let _ = write!(x, "<w:{side} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"BFBFBF\"/>");
        }
        let _ = write!(
            x,
            "</w:tblBorders><w:tblLayout w:type=\"fixed\"/><w:tblCellMar><w:left w:w=\"{CELL_MARGIN}\" w:type=\"dxa\"/><w:right w:w=\"{CELL_MARGIN}\" w:type=\"dxa\"/></w:tblCellMar><w:tblLook w:val=\"04A0\"/></w:tblPr><w:tblGrid>"
        );
        for w in &widths {
            let _ = write!(x, "<w:gridCol w:w=\"{w}\"/>");
        }
        x.push_str("</w:tblGrid>");
        self.body.push_str(&x);
        for (ri, r) in rows.iter().enumerate() {
            self.body.push_str("<w:tr>");
            if ri == 0 {
                self.body.push_str("<w:trPr><w:tblHeader/></w:trPr>");
            }
            for (ci, w) in widths.iter().enumerate() {
                let jc = match t.align.get(ci) {
                    Some(AlignKind::Right) => "right",
                    Some(AlignKind::Center) => "center",
                    _ => "left",
                };
                let st = RStyle { bold: ri == 0 || cs.bold, ..cs.clone() };
                let mut items = Vec::new();
                if let Some(cell) = r.get(ci)
                    && let Some(ch) = cell.children()
                {
                    let saved = self.cell_width.replace((w - 2 * CELL_MARGIN).max(100) * EMU_PER_TWIP);
                    self.inline(ch, &st, &mut items);
                    self.cell_width = saved;
                }
                let _ = write!(self.body, "<w:tc><w:tcPr><w:tcW w:w=\"{w}\" w:type=\"dxa\"/>");
                if ri == 0 {
                    self.body.push_str("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F2F2F2\"/>");
                }
                self.body.push_str("</w:tcPr>");
                // 칸에도 문단이 꼭 하나 있어야 한다(빈 칸 포함)
                self.para(&PStyle { jc: Some(jc), after: Some(0), ..PStyle::default() }, &items);
                self.body.push_str("</w:tc>");
            }
            self.body.push_str("</w:tr>");
        }
        self.body.push_str("</w:tbl>");
    }

    /// 가리킨 각주들을 `footnotes.xml` 조각으로.
    fn footnote_bodies(&mut self) {
        let queue = std::mem::take(&mut self.foot_queue);
        self.in_note = true;
        for (n, key) in queue {
            let Some(children) = self.foot_defs.get(&key).cloned() else { continue };
            let outer = std::mem::take(&mut self.body);
            self.prefix = Some("<w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space=\"preserve\"> </w:t></w:r>".into());
            let ps = PStyle { style: Some("FootnoteText"), ..PStyle::default() };
            self.blocks(&children, &RStyle::default(), &ps);
            if self.prefix.is_some() {
                self.para(&ps, &[]);
            }
            if self.body.ends_with("</w:tbl>") {
                self.body.push_str("<w:p/>");
            }
            let inner = std::mem::replace(&mut self.body, outer);
            self.footnotes.push(format!("<w:footnote w:id=\"{n}\">{inner}</w:footnote>"));
        }
        self.in_note = false;
        self.result.footnotes = self.footnotes.len();
    }
}

fn collect_footnotes(node: &Node, map: &mut HashMap<String, Vec<Node>>) {
    if let Node::FootnoteDefinition(f) = node {
        map.entry(f.identifier.to_lowercase()).or_insert_with(|| f.children.clone());
    }
    if let Some(ch) = node.children() {
        for c in ch {
            collect_footnotes(c, map);
        }
    }
}

// ───────────────────────── 부품 ─────────────────────────

fn styles_xml() -> String {
    let mut x = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:styles xmlns:w=\"{NS_W}\">\
<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"{BODY_FONT}\" w:eastAsia=\"{BODY_FONT}\" w:hAnsi=\"{BODY_FONT}\" w:cs=\"{BODY_FONT}\"/>\
<w:sz w:val=\"22\"/><w:szCs w:val=\"22\"/><w:lang w:val=\"en-US\" w:eastAsia=\"ko-KR\" w:bidi=\"ar-SA\"/></w:rPr></w:rPrDefault>\
<w:pPrDefault><w:pPr><w:spacing w:after=\"120\" w:line=\"288\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>\
<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>\
<w:style w:type=\"character\" w:default=\"1\" w:styleId=\"DefaultParagraphFont\"><w:name w:val=\"Default Paragraph Font\"/><w:uiPriority w:val=\"1\"/><w:semiHidden/><w:unhideWhenUsed/></w:style>\
<w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/><w:uiPriority w:val=\"99\"/><w:semiHidden/><w:unhideWhenUsed/>\
<w:tblPr><w:tblInd w:w=\"0\" w:type=\"dxa\"/><w:tblCellMar><w:top w:w=\"0\" w:type=\"dxa\"/><w:left w:w=\"108\" w:type=\"dxa\"/><w:bottom w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style>\
<w:style w:type=\"numbering\" w:default=\"1\" w:styleId=\"NoList\"><w:name w:val=\"No List\"/><w:uiPriority w:val=\"99\"/><w:semiHidden/><w:unhideWhenUsed/></w:style>"
    );
    let sizes = [32, 28, 26, 24, 22, 22];
    for (i, sz) in sizes.iter().enumerate() {
        let before = if i < 2 { 360 } else { 240 };
        let _ = write!(
            x,
            "<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"heading {n}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:uiPriority w:val=\"9\"/><w:qFormat/>\
<w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before=\"{before}\" w:after=\"120\"/><w:outlineLvl w:val=\"{i}\"/></w:pPr>\
<w:rPr><w:b/><w:bCs/>{ital}<w:color w:val=\"1F1F1F\"/><w:sz w:val=\"{sz}\"/><w:szCs w:val=\"{sz}\"/></w:rPr></w:style>",
            id = HEADINGS[i],
            n = i + 1,
            ital = if i == 5 { "<w:i/><w:iCs/>" } else { "" },
        );
    }
    let _ = write!(
        x,
        "<w:style w:type=\"paragraph\" w:styleId=\"Quote\"><w:name w:val=\"Quote\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:uiPriority w:val=\"29\"/><w:qFormat/>\
<w:rPr><w:color w:val=\"595959\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"CodeBlock\"><w:name w:val=\"Code Block\"/><w:basedOn w:val=\"Normal\"/><w:qFormat/>\
<w:pPr><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F2F2F2\"/><w:spacing w:before=\"60\" w:after=\"180\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr>\
<w:rPr><w:rFonts w:ascii=\"{CODE_FONT}\" w:hAnsi=\"{CODE_FONT}\" w:eastAsia=\"{CODE_FONT_EA}\" w:cs=\"{CODE_FONT}\"/><w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/></w:rPr></w:style>\
<w:style w:type=\"character\" w:styleId=\"Hyperlink\"><w:name w:val=\"Hyperlink\"/><w:basedOn w:val=\"DefaultParagraphFont\"/><w:uiPriority w:val=\"99\"/><w:unhideWhenUsed/>\
<w:rPr><w:color w:val=\"0563C1\"/><w:u w:val=\"single\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"FootnoteText\"><w:name w:val=\"footnote text\"/><w:basedOn w:val=\"Normal\"/><w:uiPriority w:val=\"99\"/><w:unhideWhenUsed/>\
<w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr><w:rPr><w:sz w:val=\"18\"/><w:szCs w:val=\"18\"/></w:rPr></w:style>\
<w:style w:type=\"character\" w:styleId=\"FootnoteReference\"><w:name w:val=\"footnote reference\"/><w:basedOn w:val=\"DefaultParagraphFont\"/><w:uiPriority w:val=\"99\"/><w:unhideWhenUsed/>\
<w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr></w:style></w:styles>"
    );
    x
}

fn numbering_xml(ordered: &[(u32, u32, u32)]) -> String {
    let mut x = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:numbering xmlns:w=\"{NS_W}\">");
    // 0 = 글머리표, 1 = 번호
    for abs in 0..2 {
        let _ = write!(x, "<w:abstractNum w:abstractNumId=\"{abs}\"><w:multiLevelType w:val=\"hybridMultilevel\"/>");
        for i in 0..9u32 {
            let (fmt, text) = if abs == 0 {
                ("bullet", ["•", "○", "■"][i as usize % 3].to_string())
            } else {
                (["decimal", "lowerLetter", "lowerRoman"][i as usize % 3], format!("%{}.", i + 1))
            };
            let left = LIST_STEP * (i64::from(i) + 1);
            let font = if abs == 0 { format!("<w:rPr><w:rFonts w:ascii=\"{BODY_FONT}\" w:hAnsi=\"{BODY_FONT}\" w:eastAsia=\"{BODY_FONT}\" w:hint=\"eastAsia\"/></w:rPr>") } else { String::new() };
            let _ = write!(
                x,
                "<w:lvl w:ilvl=\"{i}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{fmt}\"/><w:lvlText w:val=\"{text}\"/><w:lvlJc w:val=\"left\"/>\
<w:pPr><w:ind w:left=\"{left}\" w:hanging=\"{LIST_STEP}\"/></w:pPr>{font}</w:lvl>"
            );
        }
        x.push_str("</w:abstractNum>");
    }
    let _ = write!(x, "<w:num w:numId=\"{BULLET_NUM}\"><w:abstractNumId w:val=\"0\"/></w:num><w:num w:numId=\"{}\"><w:abstractNumId w:val=\"1\"/></w:num>", BULLET_NUM + 1);
    for (id, lvl, start) in ordered {
        let _ = write!(x, "<w:num w:numId=\"{id}\"><w:abstractNumId w:val=\"1\"/><w:lvlOverride w:ilvl=\"{lvl}\"><w:startOverride w:val=\"{start}\"/></w:lvlOverride></w:num>");
    }
    x.push_str("</w:numbering>");
    x
}

fn settings_xml(footnotes: bool) -> String {
    let notes = if footnotes { "<w:footnotePr><w:footnote w:id=\"-1\"/><w:footnote w:id=\"0\"/></w:footnotePr>" } else { "" };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:settings xmlns:w=\"{NS_W}\"><w:zoom w:percent=\"100\"/>\
<w:defaultTabStop w:val=\"800\"/><w:characterSpacingControl w:val=\"doNotCompress\"/>{notes}\
<w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat>\
<w:themeFontLang w:val=\"en-US\" w:eastAsia=\"ko-KR\"/></w:settings>"
    )
}

fn footnotes_xml(notes: &[String]) -> String {
    let sep = "<w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr>";
    let mut x = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:footnotes xmlns:w=\"{NS_W}\" xmlns:r=\"{NS_R}\">\
<w:footnote w:type=\"separator\" w:id=\"-1\"><w:p>{sep}<w:r><w:separator/></w:r></w:p></w:footnote>\
<w:footnote w:type=\"continuationSeparator\" w:id=\"0\"><w:p>{sep}<w:r><w:continuationSeparator/></w:r></w:p></w:footnote>"
    );
    for n in notes {
        x.push_str(n);
    }
    x.push_str("</w:footnotes>");
    x
}

fn content_types(exts: &[&str], footnotes: bool) -> String {
    let mut x = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>",
    );
    for e in exts {
        let mime = match *e {
            "png" => "image/png",
            "jpg" => "image/jpeg",
            "gif" => "image/gif",
            _ => "image/bmp",
        };
        let _ = write!(x, "<Default Extension=\"{e}\" ContentType=\"{mime}\"/>");
    }
    let main = "application/vnd.openxmlformats-officedocument.wordprocessingml";
    let _ = write!(
        x,
        "<Override PartName=\"/word/document.xml\" ContentType=\"{main}.document.main+xml\"/>\
<Override PartName=\"/word/styles.xml\" ContentType=\"{main}.styles+xml\"/>\
<Override PartName=\"/word/numbering.xml\" ContentType=\"{main}.numbering+xml\"/>\
<Override PartName=\"/word/settings.xml\" ContentType=\"{main}.settings+xml\"/>"
    );
    if footnotes {
        let _ = write!(x, "<Override PartName=\"/word/footnotes.xml\" ContentType=\"{main}.footnotes+xml\"/>");
    }
    x.push_str(
        "<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>\
<Override PartName=\"/docProps/app.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.extended-properties+xml\"/></Types>",
    );
    x
}

const ROOT_RELS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
<Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/>\
<Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties\" Target=\"docProps/app.xml\"/></Relationships>";

const APP_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\"><Application>MDStudio</Application></Properties>";

fn core_xml(title: &str, author: &str) -> String {
    let now = now_w3c();
    let creator = if author.trim().is_empty() { String::new() } else { format!("<dc:creator>{0}</dc:creator><cp:lastModifiedBy>{0}</cp:lastModifiedBy>", xml(author.trim())) };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" \
xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:dcmitype=\"http://purl.org/dc/dcmitype/\" \
xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><dc:title>{}</dc:title>{creator}\
<dcterms:created xsi:type=\"dcterms:W3CDTF\">{now}</dcterms:created><dcterms:modified xsi:type=\"dcterms:W3CDTF\">{now}</dcterms:modified></cp:coreProperties>",
        xml(title)
    )
}

/// 지금 시각(UTC) `YYYY-MM-DDThh:mm:ssZ`.
fn now_w3c() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    // 날 수 → 그레고리력(Howard Hinnant civil_from_days)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem / 60 % 60, rem % 60)
}

/// 마크다운 → .docx 바이트.
pub fn render(md: &str, opts: &DocxOptions) -> std::io::Result<DocxResult> {
    let root = ast::parse(md);
    let title = if opts.title.trim().is_empty() { ast::document_title(&root, "") } else { opts.title.clone() };
    let mut foot_defs = HashMap::new();
    collect_footnotes(&root, &mut foot_defs);
    let mut w = Writer {
        opts,
        defs: ast::definitions(&root),
        foot_defs,
        body: String::with_capacity(md.len() * 3),
        rels: Vec::new(),
        link_rel: HashMap::new(),
        // rId1~4 는 styles·settings·numbering·footnotes 몫
        next_rel: 4,
        media: Vec::new(),
        media_by_path: HashMap::new(),
        math_cache: HashMap::new(),
        doc_pr: 0,
        ordered: Vec::new(),
        foot_ids: HashMap::new(),
        foot_queue: Vec::new(),
        footnotes: Vec::new(),
        in_note: false,
        prefix: None,
        cell_width: None,
        result: DocxResult::default(),
    };
    if let Some(ch) = root.children() {
        w.blocks(ch, &RStyle::default(), &PStyle::default());
    }
    // 가리키지 않은 각주 정의는 문서 끝에 글로
    let mut orphans: Vec<(String, Vec<Node>)> = Vec::new();
    if let Node::Root(r) = &root {
        for n in &r.children {
            if let Node::FootnoteDefinition(f) = n
                && !w.foot_ids.contains_key(&f.identifier.to_lowercase())
            {
                orphans.push((f.label.clone().unwrap_or_else(|| f.identifier.clone()), f.children.clone()));
            }
        }
    }
    for (label, children) in orphans {
        w.prefix = Some(format!("<w:r><w:t xml:space=\"preserve\">[{}] </w:t></w:r>", xml(&label)));
        let ps = PStyle { style: Some("FootnoteText"), ..PStyle::default() };
        w.blocks(&children, &RStyle::default(), &ps);
        if w.prefix.is_some() {
            w.para(&ps, &[]);
        }
    }
    let body = std::mem::take(&mut w.body);
    w.footnote_bodies();
    let has_notes = !w.footnotes.is_empty();

    let mut document = String::with_capacity(body.len() + 1024);
    let _ = write!(
        document,
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"{NS_W}\" xmlns:r=\"{NS_R}\" xmlns:wp=\"{NS_WP}\" xmlns:a=\"{NS_A}\" xmlns:pic=\"{NS_PIC}\"><w:body>"
    );
    document.push_str(&body);
    drop(body);
    let _ = write!(
        document,
        "<w:sectPr><w:pgSz w:w=\"{PAGE_W}\" w:h=\"{PAGE_H}\"/><w:pgMar w:top=\"{MARGIN}\" w:right=\"{MARGIN}\" w:bottom=\"{MARGIN}\" w:left=\"{MARGIN}\" w:header=\"567\" w:footer=\"567\" w:gutter=\"0\"/>\
<w:cols w:space=\"425\"/><w:docGrid w:linePitch=\"360\"/></w:sectPr></w:body></w:document>"
    );

    let mut doc_rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"{REL}/styles\" Target=\"styles.xml\"/><Relationship Id=\"rId2\" Type=\"{REL}/settings\" Target=\"settings.xml\"/>\
<Relationship Id=\"rId3\" Type=\"{REL}/numbering\" Target=\"numbering.xml\"/>"
    );
    if has_notes {
        let _ = write!(doc_rels, "<Relationship Id=\"rId4\" Type=\"{REL}/footnotes\" Target=\"footnotes.xml\"/>");
    }
    for (id, kind, target, external) in &w.rels {
        let mode = if *external { " TargetMode=\"External\"" } else { "" };
        let _ = write!(doc_rels, "<Relationship Id=\"{id}\" Type=\"{REL}/{kind}\" Target=\"{}\"{mode}/>", xml(target));
    }
    doc_rels.push_str("</Relationships>");

    let mut exts: Vec<&str> = w.media.iter().map(|m| m.ext).collect();
    exts.sort_unstable();
    exts.dedup();

    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let deflated = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let mut parts: Vec<(&str, String)> = vec![
            ("[Content_Types].xml", content_types(&exts, has_notes)),
            ("_rels/.rels", ROOT_RELS.to_string()),
            ("docProps/core.xml", core_xml(&title, &opts.author)),
            ("docProps/app.xml", APP_XML.to_string()),
            ("word/document.xml", document),
            ("word/_rels/document.xml.rels", doc_rels),
            ("word/styles.xml", styles_xml()),
            ("word/numbering.xml", numbering_xml(&w.ordered)),
            ("word/settings.xml", settings_xml(has_notes)),
        ];
        if has_notes {
            parts.push(("word/footnotes.xml", footnotes_xml(&w.footnotes)));
        }
        for (name, body) in parts {
            z.start_file(name, deflated)?;
            z.write_all(body.as_bytes())?;
        }
        // 그림은 이미 눌린 형식 — 한 장씩 읽어 그대로 담는다
        for (i, m) in w.media.iter().enumerate() {
            z.start_file(format!("word/media/image{}.{}", i + 1, m.ext), stored)?;
            match &m.src {
                MediaSrc::Bytes(b) => z.write_all(b)?,
                MediaSrc::File(p) => {
                    let mut f = std::fs::File::open(p)?;
                    std::io::copy(&mut f, &mut z)?;
                }
            }
        }
        z.finish()?;
    }
    let mut result = w.result;
    result.bytes = buf.into_inner();
    Ok(result)
}

/// 그림 기준 폴더만 주는 줄임 꼴.
pub fn render_in(md: &str, title: &str, doc_dir: Option<&Path>) -> std::io::Result<DocxResult> {
    render(md, &DocxOptions { title: title.to_string(), doc_dir: doc_dir.map(Path::to_path_buf), ..Default::default() })
}

#[cfg(test)]
mod tests;
