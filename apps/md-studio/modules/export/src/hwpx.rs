//! 아래한글 표준 문서(.hwpx) 내보내기 — 원본 `LumiMD.HwpExport`·`HwpDoc`(sc_rhwp.dll 엔진)를 **엔진 없이** 다시 지었다.
//!
//! HWPX 는 zip + XML(OWPML, KS X 6101)이다. 빈 문서의 틀(`hwpx_template/`)은 원본이 쓰던 엔진 rhwp(MIT,
//! `E:\SmartWorks\Component\dll\rhwp`, 포크 rev `4782e6224`)가 내장 빈 문서에서 지은 HWPX 를 그대로 떠 왔다 — 글꼴·스타일·
//! 쪽 설정이 한글이 여는 모양 그대로다. 여기는 그 틀에
//! - 글자 모양(`hh:charPr`: 크기·굵게·기울임·밑줄·취소선·글자색·음영)과 문단 모양(`hh:paraPr`: 정렬·왼쪽 여백·
//!   위아래 간격)을 **필요한 만큼 덧붙이고**(itemCnt 갱신),
//! - 본문(`section0.xml`)을 mdast 에서 짓는다.
//!
//! 원본(엔진)보다 나은 점: 엔진은 글자 모양을 문단 통째로만 칠했지만(원본 머리말 「v1 이 하지 않는 것」), 여기는
//! 런마다 모양을 단다 — 문장 가운데 굵게·기울임·링크 색이 산다. 표 칸 안 서식도 산다.
//!
//! 그림·수식 개체(묶음 N): 문서 폴더 안 로컬 그림(PNG·JPEG·GIF·BMP)은 `BinData/imageN.*` 로 담고 `hp:pic`(글자처럼 취급,
//! 원본 엔진이 짓는 꼴 그대로 — `orgSz`·`imgClip`·`imgDim`·`content.hpf` 의 `isEmbeded="1"`)로, 수식(`$…$`·`$$…$$`)은
//! `hwpeqn::tex_to_hwp` 로 한글 수식 스크립트를 지어 `hp:equation`(`Equation Version 60`·`HYhwpEQ`)으로 넣는다. 옮기지 못한
//! 수식·표 칸 안의 그림·수식·원격/폴더 밖 그림은 예전처럼 글로 남긴다. 수식 개체 크기는 어림이다(원본 엔진은 실제로 조판해 잰다).
//!
//! 한계(정직하게): 링크는 「글(주소)」로 펴고 하이퍼링크 컨트롤은 없음, 코드 블록은 고정폭 글꼴 없이 음영만. .hwp(바이너리)는 같은 규칙으로 [`crate::hwp5`].
//! **한글 프로그램으로 여는 확인은 이 PC 에서 하지 못했다** — 같은 틀을 rhwp 가 다시 읽는 시험으로 대신했다.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;

use markdown::mdast::{AlignKind, Definition, Node};
use zip::write::SimpleFileOptions;

use crate::ast::{self, escape_html as esc};

const HEADER: &str = include_str!("hwpx_template/header.xml");
const SECTION_HEAD: &str = include_str!("hwpx_template/section_head.xml");
const CONTENT_HPF: &str = include_str!("hwpx_template/content.hpf");
const VERSION: &str = include_str!("hwpx_template/version.xml");
const SETTINGS: &str = include_str!("hwpx_template/settings.xml");
const CONTAINER: &str = include_str!("hwpx_template/container.xml");
const CONTAINER_RDF: &str = include_str!("hwpx_template/container.rdf");
const MANIFEST: &str = include_str!("hwpx_template/manifest.xml");

/// 틀에 이미 있는 글자 모양 수(새 것은 이 번호부터).
const BASE_CHAR_PRS: usize = 7;
/// 틀에 이미 있는 문단 모양 수.
const BASE_PARA_PRS: usize = 20;
/// 표 칸 테두리(실선)로 덧붙이는 테두리 번호.
const CELL_BORDER_ID: usize = 3;
/// 본문 폭(HWPUNIT) — A4 에서 좌우 여백 30mm 를 뺀 폭(틀의 쪽 설정).
const TEXT_WIDTH: i32 = 42520;
/// 표 폭(rhwp 가 짓는 기본 표와 같다).
const TABLE_WIDTH: i32 = 41954;

/// 글자 모양(크기는 1/100pt).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct CharStyle {
    height: u32,
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    color: &'static str,
    shade: Option<&'static str>,
}

impl CharStyle {
    fn body() -> Self {
        Self { height: 1000, bold: false, italic: false, underline: false, strike: false, color: "#000000", shade: None }
    }
}

/// 문단 모양(HWPUNIT).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct ParaStyle {
    align: &'static str,
    left: i32,
    prev: i32,
    next: i32,
}

impl ParaStyle {
    fn body() -> Self {
        Self { align: "JUSTIFY", left: 0, prev: 0, next: 400 }
    }
}

struct Para {
    style: usize,
    /// `<hp:run>…</hp:run>` 들(또는 표 런).
    runs: String,
    /// 표를 담은 문단이면 줄 배치 정보를 단다(rhwp 와 같게).
    table: bool,
}

/// 결과와 알릴 거리.
#[derive(Debug, Default)]
pub struct HwpxResult {
    pub bytes: Vec<u8>,
    /// 글로 남긴 그림 수.
    pub images_as_text: usize,
    /// 그림 개체로 담은 수(묶음 N).
    pub pictures: usize,
    /// 수식 개체로 넣은 수(묶음 N).
    pub equations: usize,
    /// 한글 수식으로 옮기지 못해 원문으로 남긴 수식 수.
    pub math_as_text: usize,
}

/// 담은 그림 하나(`BinData/imageN.ext`).
struct Bin {
    ext: &'static str,
    bytes: Vec<u8>,
}

/// 글 조각 대신 넣는 개체 표지(`emit_pieces` 가 알아본다).
const OBJ_MARK: char = '\u{1}';

struct Writer {
    chars: Vec<CharStyle>,
    char_ids: HashMap<CharStyle, usize>,
    paras_styles: Vec<ParaStyle>,
    para_ids: HashMap<ParaStyle, usize>,
    paras: Vec<Para>,
    next_id: usize,
    defs: HashMap<String, Definition>,
    images: usize,
    /// 그림 기준 폴더(없으면 그림은 글로).
    doc_dir: Option<std::path::PathBuf>,
    bins: Vec<Bin>,
    bin_index: HashMap<std::path::PathBuf, usize>,
    /// 조각 자리에 넣을 개체 XML(`OBJ_MARK` + 번호).
    objects: Vec<String>,
    equations: usize,
    math_as_text: usize,
    /// 표 칸 안(개체를 넣지 않는다 — 원본과 같다).
    in_cell: bool,
}

impl Writer {
    fn char_id(&mut self, s: &CharStyle) -> usize {
        if let Some(i) = self.char_ids.get(s) {
            return *i;
        }
        let id = BASE_CHAR_PRS + self.chars.len();
        self.chars.push(s.clone());
        self.char_ids.insert(s.clone(), id);
        id
    }

    fn para_id(&mut self, s: &ParaStyle) -> usize {
        if let Some(i) = self.para_ids.get(s) {
            return *i;
        }
        let id = BASE_PARA_PRS + self.paras_styles.len();
        self.paras_styles.push(s.clone());
        self.para_ids.insert(s.clone(), id);
        id
    }

    fn pid(&mut self) -> usize {
        self.next_id += 1;
        self.next_id
    }

    fn run(&mut self, text: &str, s: &CharStyle) -> String {
        let id = self.char_id(s);
        // 탭은 한글 탭 컨트롤, 나머지 제어 문자는 버린다
        let mut t = String::new();
        for c in text.chars() {
            match c {
                '\t' => t.push_str("<hp:tab/>"),
                c if c.is_control() => {}
                c => t.push_str(&esc(&c.to_string())),
            }
        }
        format!("<hp:run charPrIDRef=\"{id}\"><hp:t>{t}</hp:t></hp:run>")
    }

    fn push_para(&mut self, style: &ParaStyle, runs: String) {
        let style = self.para_id(style);
        self.paras.push(Para { style, runs, table: false });
    }

    // ── 글 모으기: (글, 모양) 조각들 ──

    fn inline(&mut self, nodes: &[Node], s: &CharStyle, out: &mut Vec<(String, CharStyle)>) {
        for n in nodes {
            match n {
                Node::Text(t) => out.push((t.value.replace('\n', " "), s.clone())),
                Node::Break(_) => out.push(("\n".into(), s.clone())),
                Node::InlineCode(c) => out.push((c.value.clone(), CharStyle { shade: Some("#F2F2F2"), ..s.clone() })),
                Node::InlineMath(m) => match self.equation(&m.value, s) {
                    Some(obj) => out.push((obj, s.clone())),
                    None => out.push((format!("${}$", m.value), s.clone())),
                },
                Node::Strong(x) => self.inline(&x.children, &CharStyle { bold: true, ..s.clone() }, out),
                Node::Emphasis(x) => self.inline(&x.children, &CharStyle { italic: true, ..s.clone() }, out),
                Node::Delete(x) => self.inline(&x.children, &CharStyle { strike: true, ..s.clone() }, out),
                Node::Link(l) => {
                    let st = CharStyle { color: "#1A6FC4", underline: true, ..s.clone() };
                    self.inline(&l.children, &st, out);
                    if !l.url.is_empty() && ast::plain_text(n).trim() != l.url.trim() {
                        out.push((format!("({})", l.url), s.clone()));
                    }
                }
                Node::LinkReference(r) => {
                    let st = CharStyle { color: "#1A6FC4", underline: true, ..s.clone() };
                    self.inline(&r.children, &st, out);
                    if let Some(d) = self.defs.get(&r.identifier.to_lowercase()) {
                        out.push((format!("({})", d.url), s.clone()));
                    }
                }
                Node::Image(i) => match self.picture(&i.url, &i.alt) {
                    Some(obj) => out.push((obj, s.clone())),
                    None => {
                        self.images += 1;
                        out.push((format!("[그림: {}]", label(&i.alt, &i.url)), s.clone()));
                    }
                },
                Node::ImageReference(i) => {
                    self.images += 1;
                    out.push((format!("[그림: {}]", label(&i.alt, "")), s.clone()));
                }
                Node::FootnoteReference(r) => out.push((format!("[{}]", r.label.clone().unwrap_or_else(|| r.identifier.clone())), s.clone())),
                Node::Html(h) => {
                    if matches!(h.value.trim().to_ascii_lowercase().as_str(), "<br>" | "<br/>" | "<br />") {
                        out.push(("\n".into(), s.clone()));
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

    /// 조각들 → 문단들(`\n` 은 문단을 나눈다 — 한글 줄바꿈 컨트롤 대신).
    fn emit_pieces(&mut self, pieces: Vec<(String, CharStyle)>, para: &ParaStyle) {
        let mut runs = String::new();
        let mut any = false;
        for (text, st) in pieces {
            if text == "\n" {
                self.push_para(para, std::mem::take(&mut runs));
                any = false;
                continue;
            }
            if let Some(ix) = text.strip_prefix(OBJ_MARK).and_then(|n| n.parse::<usize>().ok()) {
                // 개체는 제 런 하나(원본 엔진과 같은 꼴: `<hp:run><hp:pic|equation …/></hp:run>`)
                let id = self.char_id(&st);
                let obj = std::mem::take(&mut self.objects[ix]);
                let _ = write!(runs, "<hp:run charPrIDRef=\"{id}\">{obj}</hp:run>");
                any = true;
                continue;
            }
            if !text.is_empty() {
                let r = self.run(&text, &st);
                runs.push_str(&r);
                any = true;
            }
        }
        if any || runs.is_empty() {
            if runs.is_empty() {
                runs = self.run("", &CharStyle::body());
            }
            self.push_para(para, runs);
        }
    }

    fn blocks(&mut self, nodes: &[Node], cs: &CharStyle, ps: &ParaStyle) {
        for n in nodes {
            self.block(n, cs, ps);
        }
    }

    fn block(&mut self, node: &Node, cs: &CharStyle, ps: &ParaStyle) {
        match node {
            Node::Paragraph(p) => {
                let mut pieces = Vec::new();
                self.inline(&p.children, cs, &mut pieces);
                self.emit_pieces(pieces, ps);
            }
            Node::Heading(h) => {
                let height = match h.depth {
                    1 => 2000,
                    2 => 1600,
                    3 => 1400,
                    4 => 1200,
                    5 => 1100,
                    _ => 1000,
                };
                let st = CharStyle { height, bold: true, ..cs.clone() };
                let para = ParaStyle { prev: if h.depth <= 2 { 1200 } else { 800 }, next: 600, ..ps.clone() };
                let mut pieces = Vec::new();
                self.inline(&h.children, &st, &mut pieces);
                self.emit_pieces(pieces, &para);
            }
            // 다이어그램 코드 블록(mermaid·dot)은 구운 그림 개체로 — 굽지 못하면 아래 갈래가 코드 그대로(2026-11-10)
            Node::Code(c) if c.lang.as_deref().is_some_and(|l| md_studio_render::diagram_kind(l).is_some()) && !self.in_cell => {
                match c.lang.as_deref().and_then(|l| self.diagram(l, &c.value)) {
                    Some(obj) => self.emit_pieces(vec![(obj, cs.clone())], &ParaStyle { align: "CENTER", ..ps.clone() }),
                    None => {
                        let plain = Node::Code(markdown::mdast::Code { lang: None, ..c.clone() });
                        self.block(&plain, cs, ps);
                    }
                }
            }
            Node::Code(c) => {
                let st = CharStyle { shade: Some("#F2F2F2"), height: 950, ..cs.clone() };
                let para = ParaStyle { align: "LEFT", next: 0, ..ps.clone() };
                let lines: Vec<&str> = c.value.split('\n').collect();
                let n = lines.len();
                for (i, line) in lines.into_iter().enumerate() {
                    let p = if i + 1 == n { ParaStyle { next: 400, ..para.clone() } } else { para.clone() };
                    // 앞 공백은 한글이 접지 않으므로 그대로
                    let r = self.run(if line.is_empty() { " " } else { line }, &st);
                    self.push_para(&p, r);
                }
            }
            Node::Math(m) => {
                let para = ParaStyle { align: "CENTER", ..ps.clone() };
                let piece = self.equation(&m.value, cs).unwrap_or_else(|| format!("$${}$$", m.value));
                self.emit_pieces(vec![(piece, cs.clone())], &para);
            }
            Node::Blockquote(q) => {
                let st = CharStyle { color: "#555555", ..cs.clone() };
                let para = ParaStyle { left: ps.left + 2000, ..ps.clone() };
                self.blocks(&q.children, &st, &para);
            }
            Node::List(_) => self.list(node, 0, cs, ps),
            Node::Table(t) => self.table(t, cs, ps),
            Node::ThematicBreak(_) => {
                let st = CharStyle { color: "#AAAAAA", ..cs.clone() };
                let para = ParaStyle { align: "CENTER", ..ps.clone() };
                let r = self.run(&"─".repeat(30), &st);
                self.push_para(&para, r);
            }
            Node::FootnoteDefinition(f) => {
                let label = f.label.clone().unwrap_or_else(|| f.identifier.clone());
                let st = CharStyle { height: 900, ..cs.clone() };
                let mut pieces = vec![(format!("[{label}] "), st.clone())];
                for c in &f.children {
                    if let Node::Paragraph(p) = c {
                        self.inline(&p.children, &st, &mut pieces);
                    }
                }
                self.emit_pieces(pieces, ps);
            }
            Node::Yaml(_) | Node::Toml(_) | Node::Definition(_) | Node::Html(_) => {}
            other => {
                if let Some(ch) = other.children() {
                    self.blocks(ch, cs, ps);
                }
            }
        }
    }

    // ── 개체(묶음 N): 그림·수식 ──

    /// 개체 XML 을 맡기고 조각 표지를 돌려준다.
    fn object(&mut self, xml: String) -> String {
        self.objects.push(xml);
        format!("{OBJ_MARK}{}", self.objects.len() - 1)
    }

    /// 문서 폴더 안 로컬 그림 → `hp:pic` 조각. 못 넣으면 `None`(부르는 쪽이 글로 남긴다).
    fn picture(&mut self, url: &str, alt: &str) -> Option<String> {
        if self.in_cell {
            return None;
        }
        let path = ast::local_image_path(url, self.doc_dir.as_deref())?;
        let ix = match self.bin_index.get(&path) {
            Some(i) => *i,
            None => {
                std::fs::metadata(&path).ok().filter(|m| m.is_file() && m.len() <= 64 * 1024 * 1024)?;
                let bytes = std::fs::read(&path).ok()?;
                let (ext, _, _) = image_info(&bytes)?;
                self.bins.push(Bin { ext, bytes });
                self.bin_index.insert(path, self.bins.len() - 1);
                self.bins.len() - 1
            }
        };
        Some(self.pic_object(ix, &label(alt, url), 1.0))
    }

    /// 다이어그램 코드 블록 → 구운 PNG 의 `hp:pic` 조각(밝은 테마). 다이어그램 언어가 아니거나 굽지 못하거나 표 칸 안이면 `None`.
    fn diagram(&mut self, lang: &str, source: &str) -> Option<String> {
        if self.in_cell {
            return None;
        }
        let kind = md_studio_render::diagram_kind(lang)?;
        let opts = md_studio_render::DiagramOptions::default();
        let pic = md_studio_render::diagram_png(kind, source, &opts).ok()?;
        image_info(&pic.png)?;
        self.bins.push(Bin { ext: "png", bytes: pic.png });
        let ix = self.bins.len() - 1;
        Some(self.pic_object(ix, "diagram", f64::from(opts.scale.max(1.0))))
    }

    /// 담은 그림 `ix` 의 `hp:pic` 조각. `px_scale` = 그림 픽셀 ÷ 화면 픽셀(구운 그림은 배율만큼 크다).
    fn pic_object(&mut self, ix: usize, comment: &str, px_scale: f64) -> String {
        let (_, pw, ph) = image_info(&self.bins[ix].bytes).unwrap_or(("png", 1, 1));
        // 96dpi 화면 크기(1px = 75 HWPUNIT), 본문 폭·쪽 높이의 2/3 에 맞춰 줄인다(비율 유지)
        let (nat_w, nat_h) = (pw.saturating_mul(75), ph.saturating_mul(75));
        let scale = (TEXT_WIDTH as f64 / (nat_w as f64 / px_scale)).min(56000.0 / (nat_h as f64 / px_scale)).min(1.0) / px_scale;
        let (w, h) = (((nat_w as f64) * scale).round().max(1.0) as u32, ((nat_h as f64) * scale).round().max(1.0) as u32);
        let id = self.pid();
        let comment = esc(comment);
        let xml = format!(
            "<hp:pic id=\"{id}\" zOrder=\"{z}\" numberingType=\"NONE\" textWrap=\"SQUARE\" textFlow=\"BOTH_SIDES\" lock=\"0\" dropcapstyle=\"None\" href=\"\" groupLevel=\"0\" instid=\"{id}\" reverse=\"0\">\
<hp:offset x=\"0\" y=\"0\"/><hp:orgSz width=\"{w}\" height=\"{h}\"/><hp:curSz width=\"{w}\" height=\"{h}\"/><hp:flip horizontal=\"0\" vertical=\"0\"/>\
<hp:rotationInfo angle=\"0\" centerX=\"0\" centerY=\"0\" rotateimage=\"0\"/><hp:renderingInfo><hc:transMatrix e1=\"1\" e2=\"0\" e3=\"0\" e4=\"0\" e5=\"1\" e6=\"0\"/>\
<hc:scaMatrix e1=\"1\" e2=\"0\" e3=\"0\" e4=\"0\" e5=\"1\" e6=\"0\"/><hc:rotMatrix e1=\"1\" e2=\"0\" e3=\"0\" e4=\"0\" e5=\"1\" e6=\"0\"/></hp:renderingInfo>\
<hp:imgRect><hc:pt0 x=\"0\" y=\"0\"/><hc:pt1 x=\"{w}\" y=\"0\"/><hc:pt2 x=\"{w}\" y=\"{h}\"/><hc:pt3 x=\"0\" y=\"{h}\"/></hp:imgRect>\
<hp:imgClip left=\"0\" right=\"{nat_w}\" top=\"0\" bottom=\"{nat_h}\"/><hp:inMargin left=\"0\" right=\"0\" top=\"0\" bottom=\"0\"/>\
<hp:imgDim dimwidth=\"{nat_w}\" dimheight=\"{nat_h}\"/><hc:img binaryItemIDRef=\"image{n}\" bright=\"0\" contrast=\"0\" effect=\"REAL_PIC\" alpha=\"0\"/><hp:effects></hp:effects>\
<hp:sz width=\"{w}\" widthRelTo=\"ABSOLUTE\" height=\"{h}\" heightRelTo=\"ABSOLUTE\" protect=\"0\"/>\
<hp:pos treatAsChar=\"1\" affectLSpacing=\"0\" flowWithText=\"0\" allowOverlap=\"0\" holdAnchorAndSO=\"0\" vertRelTo=\"PARA\" horzRelTo=\"PARA\" vertAlign=\"TOP\" horzAlign=\"LEFT\" vertOffset=\"0\" horzOffset=\"0\"/>\
<hp:outMargin left=\"0\" right=\"0\" top=\"0\" bottom=\"0\"/><hp:shapeComment>{comment}</hp:shapeComment></hp:pic>",
            z = self.objects.len(),
            n = ix + 1,
        );
        self.object(xml)
    }

    /// TeX → 한글 수식 개체 조각. 옮기지 못하거나 표 칸 안이면 `None`(원문 글로).
    fn equation(&mut self, tex: &str, s: &CharStyle) -> Option<String> {
        if self.in_cell {
            return None;
        }
        let Ok(script) = crate::hwpeqn::tex_to_hwp(tex) else {
            self.math_as_text += 1;
            return None;
        };
        if script.trim().is_empty() {
            self.math_as_text += 1;
            return None;
        }
        let base = s.height;
        let (w, h) = equation_size(&script, base);
        let id = self.pid();
        self.equations += 1;
        let xml = format!(
            "<hp:equation id=\"{id}\" zOrder=\"{z}\" numberingType=\"EQUATION\" textWrap=\"TOP_AND_BOTTOM\" textFlow=\"BOTH_SIDES\" lock=\"0\" dropcapstyle=\"None\" \
version=\"Equation Version 60\" baseLine=\"85\" textColor=\"{color}\" baseUnit=\"{base}\" lineMode=\"CHAR\" font=\"HYhwpEQ\"><hp:script>{script}</hp:script>\
<hp:sz width=\"{w}\" widthRelTo=\"ABSOLUTE\" height=\"{h}\" heightRelTo=\"ABSOLUTE\"/>\
<hp:pos treatAsChar=\"1\" affectLSpacing=\"0\" flowWithText=\"1\" allowOverlap=\"0\" holdAnchorAndSO=\"0\" vertRelTo=\"PARA\" horzRelTo=\"PARA\" vertAlign=\"TOP\" horzAlign=\"LEFT\" vertOffset=\"0\" horzOffset=\"0\"/>\
<hp:outMargin left=\"56\" right=\"56\" top=\"0\" bottom=\"0\"/><hp:shapeComment>{comment}</hp:shapeComment></hp:equation>",
            z = self.objects.len(),
            color = s.color,
            script = esc(&script),
            comment = esc(tex),
        );
        Some(self.object(xml))
    }

    fn list(&mut self, node: &Node, depth: usize, cs: &CharStyle, ps: &ParaStyle) {
        let Node::List(l) = node else { return };
        let mut index = l.start.unwrap_or(1);
        let para = ParaStyle { left: ps.left + 1600 * (depth as i32 + 1), next: 100, ..ps.clone() };
        for item in &l.children {
            let Node::ListItem(li) = item else { continue };
            let mark = match li.checked {
                Some(true) => "☑ ".to_string(),
                Some(false) => "☐ ".to_string(),
                None if l.ordered => {
                    let m = format!("{index}. ");
                    index += 1;
                    m
                }
                None => format!("{} ", ["•", "◦", "▪"][depth % 3]),
            };
            let mut first = true;
            for c in &li.children {
                match c {
                    Node::Paragraph(p) => {
                        let mut pieces = Vec::new();
                        if first {
                            pieces.push((mark.clone(), cs.clone()));
                        }
                        self.inline(&p.children, cs, &mut pieces);
                        self.emit_pieces(pieces, &para);
                        first = false;
                    }
                    Node::List(_) => self.list(c, depth + 1, cs, ps),
                    other => {
                        self.block(other, cs, &para);
                        first = false;
                    }
                }
            }
        }
    }

    fn table(&mut self, t: &markdown::mdast::Table, cs: &CharStyle, ps: &ParaStyle) {
        let rows: Vec<&Vec<Node>> = t.children.iter().filter_map(|r| if let Node::TableRow(r) = r { Some(&r.children) } else { None }).collect();
        let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        if cols == 0 {
            return;
        }
        // 칸 폭: 글자 폭(한글 2칸)에 비례, 칸마다 최소 2000
        let mut weight = vec![2usize; cols];
        for r in &rows {
            for (ci, c) in r.iter().enumerate() {
                let w: usize = ast::plain_text(c).chars().map(|ch| if ch.is_ascii() { 1 } else { 2 }).sum();
                weight[ci] = weight[ci].max(w.min(60));
            }
        }
        let total: usize = weight.iter().sum();
        let mut widths: Vec<i32> = weight.iter().map(|w| ((*w as f64 / total as f64) * TABLE_WIDTH as f64) as i32).map(|w| w.max(2000)).collect();
        let sum: i32 = widths.iter().sum();
        if sum > TABLE_WIDTH {
            widths = widths.iter().map(|w| (*w as f64 * TABLE_WIDTH as f64 / sum as f64) as i32).collect();
        }
        let table_w: i32 = widths.iter().sum();
        let tbl_id = self.pid();
        let mut x = String::new();
        let _ = write!(
            x,
            "<hp:tbl id=\"{tbl_id}\" zOrder=\"0\" numberingType=\"NONE\" textWrap=\"TOP_AND_BOTTOM\" textFlow=\"BOTH_SIDES\" lock=\"0\" dropcapstyle=\"None\" pageBreak=\"CELL\" repeatHeader=\"1\" rowCnt=\"{}\" colCnt=\"{cols}\" cellSpacing=\"0\" borderFillIDRef=\"{CELL_BORDER_ID}\" noAdjust=\"0\">\
<hp:sz width=\"{table_w}\" widthRelTo=\"ABSOLUTE\" height=\"{}\" heightRelTo=\"ABSOLUTE\" protect=\"0\"/>\
<hp:pos treatAsChar=\"0\" affectLSpacing=\"0\" flowWithText=\"0\" allowOverlap=\"0\" holdAnchorAndSO=\"0\" vertRelTo=\"PARA\" horzRelTo=\"PARA\" vertAlign=\"TOP\" horzAlign=\"LEFT\" vertOffset=\"0\" horzOffset=\"0\"/>\
<hp:outMargin left=\"283\" right=\"283\" top=\"283\" bottom=\"283\"/><hp:inMargin left=\"510\" right=\"510\" top=\"141\" bottom=\"141\"/>",
            rows.len(),
            rows.len() as i32 * 1282,
        );
        for (ri, r) in rows.iter().enumerate() {
            x.push_str("<hp:tr>");
            for (ci, w) in widths.iter().enumerate() {
                let align = match t.align.get(ci) {
                    Some(AlignKind::Right) => "RIGHT",
                    Some(AlignKind::Center) => "CENTER",
                    _ => "LEFT",
                };
                let st = CharStyle { bold: ri == 0 || cs.bold, ..cs.clone() };
                let mut pieces = Vec::new();
                if let Some(cell) = r.get(ci)
                    && let Some(ch) = cell.children()
                {
                    self.in_cell = true;
                    self.inline(ch, &st, &mut pieces);
                    self.in_cell = false;
                }
                let mut runs = String::new();
                for (text, s) in pieces {
                    let text = if text == "\n" { " ".to_string() } else { text };
                    let r = self.run(&text, &s);
                    runs.push_str(&r);
                }
                if runs.is_empty() {
                    runs = self.run("", &st);
                }
                let para = self.para_id(&ParaStyle { align, left: 0, prev: 0, next: 0 });
                let pid = self.pid();
                let inner = w - 1020;
                let _ = write!(
                    x,
                    "<hp:tc name=\"\" header=\"{hdr}\" hasMargin=\"0\" protect=\"0\" editable=\"0\" dirty=\"0\" borderFillIDRef=\"{CELL_BORDER_ID}\">\
<hp:subList id=\"\" textDirection=\"HORIZONTAL\" lineWrap=\"BREAK\" vertAlign=\"CENTER\" linkListIDRef=\"0\" linkListNextIDRef=\"0\" textWidth=\"0\" textHeight=\"0\" hasTextRef=\"0\" hasNumRef=\"0\">\
<hp:p id=\"{pid}\" paraPrIDRef=\"{para}\" styleIDRef=\"0\" pageBreak=\"0\" columnBreak=\"0\" merged=\"0\">{runs}\
<hp:linesegarray><hp:lineseg textpos=\"0\" vertpos=\"0\" vertsize=\"1000\" textheight=\"1000\" baseline=\"850\" spacing=\"600\" horzpos=\"0\" horzsize=\"{inner}\" flags=\"393216\"/></hp:linesegarray></hp:p></hp:subList>\
<hp:cellAddr colAddr=\"{ci}\" rowAddr=\"{ri}\"/><hp:cellSpan colSpan=\"1\" rowSpan=\"1\"/><hp:cellSz width=\"{w}\" height=\"1282\"/>\
<hp:cellMargin left=\"510\" right=\"510\" top=\"141\" bottom=\"141\"/></hp:tc>",
                    hdr = u8::from(ri == 0),
                );
            }
            x.push_str("</hp:tr>");
        }
        x.push_str("</hp:tbl>");
        let cid = self.char_id(cs);
        let style = self.para_id(&ParaStyle { next: 400, ..ps.clone() });
        self.paras.push(Para { style, runs: format!("<hp:run charPrIDRef=\"{cid}\">{x}</hp:run>"), table: true });
    }
}

/// 그림 머리에서 형식과 화소 크기(PNG·JPEG·GIF·BMP). 모르면 `None`(그림은 글로 남는다).
pub fn image_info(b: &[u8]) -> Option<(&'static str, u32, u32)> {
    let be16 = |i: usize| b.get(i..i + 2).map(|x| u16::from_be_bytes([x[0], x[1]]) as u32);
    let le16 = |i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as u32);
    let be32 = |i: usize| b.get(i..i + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]));
    let le32 = |i: usize| b.get(i..i + 4).map(|x| i32::from_le_bytes([x[0], x[1], x[2], x[3]]).unsigned_abs());
    let got = if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        ("png", be32(16)?, be32(20)?)
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        ("gif", le16(6)?, le16(8)?)
    } else if b.starts_with(b"BM") {
        ("bmp", le32(18)?, le32(22)?)
    } else if b.starts_with(&[0xFF, 0xD8]) {
        // SOF 표지까지 걸어간다
        let mut i = 2;
        loop {
            if *b.get(i)? != 0xFF {
                return None;
            }
            let m = *b.get(i + 1)?;
            if matches!(m, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
                break ("jpg", be16(i + 7)?, be16(i + 5)?);
            }
            i += 2 + be16(i + 2)? as usize;
        }
    } else {
        return None;
    };
    (got.1 > 0 && got.2 > 0).then_some(got)
}

/// 수식 개체 크기 어림(HWPUNIT): 원본 엔진은 조판해 재지만 여기는 글자 수·분수 겹 수로 어림한다.
pub fn equation_size(script: &str, base: u32) -> (u32, u32) {
    let words = ["over", "sqrt", "left", "right", "rm", "it", "bold", "matrix", "pmatrix", "bmatrix", "cases", "sum", "int", "lim", "prod"];
    let mut visible = 0usize;
    let mut word = String::new();
    let flush = |w: &mut String, v: &mut usize| {
        if !w.is_empty() {
            let lower = w.to_ascii_lowercase();
            *v += if lower == "over" { 0 } else if words.contains(&lower.as_str()) { 1 } else { w.chars().count() };
            w.clear();
        }
    };
    for c in script.chars() {
        if c.is_ascii_alphabetic() {
            word.push(c);
            continue;
        }
        flush(&mut word, &mut visible);
        if !matches!(c, '{' | '}' | ' ' | '`' | '~' | '#' | '&') {
            visible += 1;
        }
    }
    flush(&mut word, &mut visible);
    let overs = script.split_whitespace().filter(|w| w.eq_ignore_ascii_case("over")).count();
    let rows = script.matches('#').count();
    let lines = 1 + overs.min(4) + rows.min(20);
    let base = base.max(100);
    // 분수는 분자·분모가 한 칸 폭을 나눠 쓴다(한 겹에 반 글자 줄인다)
    let width = ((visible.max(1) as u32) * base * 55 / 100).saturating_sub(overs as u32 * base * 275 / 1000);
    (width.max(base / 2), (base * 122 / 100) * lines as u32)
}

fn label(alt: &str, url: &str) -> String {
    if !alt.trim().is_empty() {
        return alt.trim().to_string();
    }
    url.rsplit(['/', '\\']).next().unwrap_or("").to_string()
}

fn char_pr_xml(id: usize, s: &CharStyle) -> String {
    let mut x = format!(
        "<hh:charPr id=\"{id}\" height=\"{}\" textColor=\"{}\" shadeColor=\"{}\" useFontSpace=\"0\" useKerning=\"0\" symMark=\"NONE\" borderFillIDRef=\"2\">\
<hh:fontRef hangul=\"1\" latin=\"1\" hanja=\"1\" japanese=\"1\" other=\"1\" symbol=\"1\" user=\"1\"/>\
<hh:ratio hangul=\"100\" latin=\"100\" hanja=\"100\" japanese=\"100\" other=\"100\" symbol=\"100\" user=\"100\"/>\
<hh:spacing hangul=\"0\" latin=\"0\" hanja=\"0\" japanese=\"0\" other=\"0\" symbol=\"0\" user=\"0\"/>\
<hh:relSz hangul=\"100\" latin=\"100\" hanja=\"100\" japanese=\"100\" other=\"100\" symbol=\"100\" user=\"100\"/>\
<hh:offset hangul=\"0\" latin=\"0\" hanja=\"0\" japanese=\"0\" other=\"0\" symbol=\"0\" user=\"0\"/>",
        s.height,
        s.color,
        s.shade.unwrap_or("none"),
    );
    if s.bold {
        x.push_str("<hh:bold/>");
    }
    if s.italic {
        x.push_str("<hh:italic/>");
    }
    let _ = write!(
        x,
        "<hh:underline type=\"{}\" shape=\"SOLID\" color=\"{}\"/><hh:strikeout shape=\"{}\" color=\"{}\"/>\
<hh:outline type=\"NONE\"/><hh:shadow type=\"NONE\" color=\"#B2B2B2\" offsetX=\"10\" offsetY=\"10\"/></hh:charPr>",
        if s.underline { "BOTTOM" } else { "NONE" },
        s.color,
        if s.strike { "SOLID" } else { "NONE" },
        s.color,
    );
    x
}

fn para_pr_xml(id: usize, s: &ParaStyle) -> String {
    // HwpUnitChar 갈래(case)는 기본 갈래 값의 절반을 적는다(rhwp·한글이 그렇게 쓴다)
    let margin = |div: i32| {
        format!(
            "<hh:margin><hc:intent value=\"0\" unit=\"HWPUNIT\"/><hc:left value=\"{}\" unit=\"HWPUNIT\"/><hc:right value=\"0\" unit=\"HWPUNIT\"/>\
<hc:prev value=\"{}\" unit=\"HWPUNIT\"/><hc:next value=\"{}\" unit=\"HWPUNIT\"/></hh:margin><hh:lineSpacing type=\"PERCENT\" value=\"160\" unit=\"HWPUNIT\"/>",
            s.left / div,
            s.prev / div,
            s.next / div
        )
    };
    format!(
        "<hh:paraPr id=\"{id}\" tabPrIDRef=\"0\" condense=\"0\" fontLineHeight=\"0\" snapToGrid=\"1\" suppressLineNumbers=\"0\" checked=\"0\">\
<hh:align horizontal=\"{}\" vertical=\"BASELINE\"/><hh:heading type=\"NONE\" idRef=\"0\" level=\"0\"/>\
<hh:breakSetting breakLatinWord=\"KEEP_WORD\" breakNonLatinWord=\"KEEP_WORD\" widowOrphan=\"0\" keepWithNext=\"0\" keepLines=\"0\" pageBreakBefore=\"0\" lineWrap=\"BREAK\"/>\
<hh:autoSpacing eAsianEng=\"0\" eAsianNum=\"0\"/><hp:switch><hp:case hp:required-namespace=\"http://www.hancom.co.kr/hwpml/2016/HwpUnitChar\">{}</hp:case>\
<hp:default>{}</hp:default></hp:switch><hh:border borderFillIDRef=\"2\" offsetLeft=\"0\" offsetRight=\"0\" offsetTop=\"0\" offsetBottom=\"0\" connect=\"0\" ignoreMargin=\"0\"/></hh:paraPr>",
        s.align,
        margin(2),
        margin(1)
    )
}

const CELL_BORDER_XML: &str = "<hh:borderFill id=\"3\" threeD=\"0\" shadow=\"0\" centerLine=\"NONE\" breakCellSeparateLine=\"0\">\
<hh:slash type=\"NONE\" Crooked=\"0\" isCounter=\"0\"/><hh:backSlash type=\"NONE\" Crooked=\"0\" isCounter=\"0\"/>\
<hh:leftBorder type=\"SOLID\" width=\"0.12 mm\" color=\"#000000\"/><hh:rightBorder type=\"SOLID\" width=\"0.12 mm\" color=\"#000000\"/>\
<hh:topBorder type=\"SOLID\" width=\"0.12 mm\" color=\"#000000\"/><hh:bottomBorder type=\"SOLID\" width=\"0.12 mm\" color=\"#000000\"/>\
<hh:diagonal type=\"SOLID\" width=\"0.1 mm\" color=\"#000000\"/></hh:borderFill>";

/// `<tag itemCnt="n">…</tag>` 의 끝에 항목을 덧붙이고 개수를 고친다.
fn append_items(xml: &str, tag: &str, items: &str, added: usize) -> String {
    let open = format!("<{tag} itemCnt=\"");
    let Some(at) = xml.find(&open) else { return xml.to_string() };
    let num_start = at + open.len();
    let num_end = num_start + xml[num_start..].find('"').unwrap_or(0);
    let count: usize = xml[num_start..num_end].parse().unwrap_or(0);
    let close = format!("</{tag}>");
    let Some(close_at) = xml[num_end..].find(&close).map(|i| num_end + i) else { return xml.to_string() };
    format!("{}{}{}{}{}", &xml[..num_start], count + added, &xml[num_end..close_at], items, &xml[close_at..])
}

fn header_xml(w: &Writer) -> String {
    let chars: String = w.chars.iter().enumerate().map(|(i, s)| char_pr_xml(BASE_CHAR_PRS + i, s)).collect();
    let paras: String = w.paras_styles.iter().enumerate().map(|(i, s)| para_pr_xml(BASE_PARA_PRS + i, s)).collect();
    let h = append_items(HEADER, "hh:borderFills", CELL_BORDER_XML, 1);
    let h = append_items(&h, "hh:charProperties", &chars, w.chars.len());
    append_items(&h, "hh:paraProperties", &paras, w.paras_styles.len())
}

/// `content.hpf`: 제목과 담은 그림 목록(원본 엔진과 같은 꼴 `isEmbeded="1"`).
fn content_hpf(title: &str, bins: &[Bin]) -> String {
    let items: String = bins
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let mime = match b.ext {
                "jpg" => "image/jpeg",
                "gif" => "image/gif",
                "bmp" => "image/bmp",
                _ => "image/png",
            };
            format!("<opf:item id=\"image{n}\" href=\"BinData/image{n}.{}\" media-type=\"{mime}\" isEmbeded=\"1\"/>", b.ext, n = i + 1)
        })
        .collect();
    CONTENT_HPF.replace("{TITLE}", &esc(title)).replacen("</opf:manifest>", &format!("{items}</opf:manifest>"), 1)
}

fn section_xml(w: &Writer) -> String {
    let mut x = String::from(SECTION_HEAD);
    // 첫 문단(쪽 설정을 담은 문단)에 첫 블록의 글을 잇는다 — 맨 앞에 빈 줄이 생기지 않게
    let mut it = w.paras.iter();
    match it.next() {
        Some(first) if !first.table => {
            x.push_str(&first.runs);
            x.push_str("</hp:p>");
        }
        Some(first) => {
            x.push_str("<hp:run charPrIDRef=\"0\"><hp:t></hp:t></hp:run></hp:p>");
            write_para(&mut x, first, 1_000_000);
        }
        None => x.push_str("<hp:run charPrIDRef=\"0\"><hp:t></hp:t></hp:run></hp:p>"),
    }
    for (i, p) in it.enumerate() {
        write_para(&mut x, p, 1_000_001 + i);
    }
    x.push_str("</hs:sec>");
    x
}

fn write_para(x: &mut String, p: &Para, id: usize) {
    let _ = write!(x, "<hp:p id=\"{id}\" paraPrIDRef=\"{}\" styleIDRef=\"0\" pageBreak=\"0\" columnBreak=\"0\" merged=\"0\">{}", p.style, p.runs);
    if p.table {
        let _ = write!(
            x,
            "<hp:linesegarray><hp:lineseg textpos=\"0\" vertpos=\"0\" vertsize=\"1000\" textheight=\"1000\" baseline=\"850\" spacing=\"600\" horzpos=\"0\" horzsize=\"{TEXT_WIDTH}\" flags=\"393216\"/></hp:linesegarray>"
        );
    }
    x.push_str("</hp:p>");
}

/// 마크다운 → .hwpx 바이트(그림 기준 폴더 없음 — 그림은 글로).
pub fn render(md: &str, title: &str) -> std::io::Result<HwpxResult> {
    render_in(md, title, None)
}

/// 마크다운 → .hwpx 바이트. `doc_dir` 안의 로컬 그림은 그림 개체로 담는다(묶음 N).
pub fn render_in(md: &str, title: &str, doc_dir: Option<&std::path::Path>) -> std::io::Result<HwpxResult> {
    let root = ast::parse(md);
    let title = if title.trim().is_empty() { ast::document_title(&root, "") } else { title.to_string() };
    let mut w = Writer {
        chars: Vec::new(),
        char_ids: HashMap::new(),
        paras_styles: Vec::new(),
        para_ids: HashMap::new(),
        paras: Vec::new(),
        next_id: 0,
        defs: ast::definitions(&root),
        images: 0,
        doc_dir: doc_dir.map(std::path::Path::to_path_buf),
        bins: Vec::new(),
        bin_index: HashMap::new(),
        objects: Vec::new(),
        equations: 0,
        math_as_text: 0,
        in_cell: false,
    };
    if let Some(ch) = root.children() {
        w.blocks(ch, &CharStyle::body(), &ParaStyle::body());
    }
    let plain: String = ast::plain_text(&root).chars().take(1024).collect();
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let deflated = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        // ★mimetype 은 첫 항목·압축 없음(ODF·EPUB 와 같은 규칙)
        z.start_file("mimetype", stored)?;
        z.write_all(b"application/hwp+zip")?;
        for (name, body) in [
            ("version.xml", VERSION.to_string()),
            ("Contents/header.xml", header_xml(&w)),
            ("Contents/section0.xml", section_xml(&w)),
            ("Preview/PrvText.txt", plain),
            ("settings.xml", SETTINGS.to_string()),
            ("META-INF/container.rdf", CONTAINER_RDF.to_string()),
            ("Contents/content.hpf", content_hpf(&title, &w.bins)),
            ("META-INF/container.xml", CONTAINER.to_string()),
            ("META-INF/manifest.xml", MANIFEST.to_string()),
        ] {
            z.start_file(name, deflated)?;
            z.write_all(body.as_bytes())?;
        }
        // 그림은 이미 눌린 형식이라 그대로 담는다
        for (i, b) in w.bins.iter().enumerate() {
            z.start_file(format!("BinData/image{}.{}", i + 1, b.ext), stored)?;
            z.write_all(&b.bytes)?;
        }
        z.finish()?;
    }
    Ok(HwpxResult { bytes: buf.into_inner(), images_as_text: w.images, pictures: w.bins.len(), equations: w.equations, math_as_text: w.math_as_text })
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;

    fn unzip(bytes: &[u8]) -> HashMap<String, String> {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut out = HashMap::new();
        for i in 0..z.len() {
            let mut f = z.by_index(i).unwrap();
            let mut s = String::new();
            f.read_to_string(&mut s).unwrap();
            out.insert(f.name().to_string(), s);
        }
        out
    }

    #[test]
    fn package_layout_and_mimetype_first_stored() {
        let r = render("# 제목\n\n본문", "").unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(&r.bytes)).unwrap();
        let first = z.by_index(0).unwrap();
        assert_eq!(first.name(), "mimetype");
        assert_eq!(first.compression(), zip::CompressionMethod::Stored);
        drop(first);
        let files = unzip(&r.bytes);
        for f in ["version.xml", "Contents/header.xml", "Contents/section0.xml", "Contents/content.hpf", "META-INF/container.xml"] {
            assert!(files.contains_key(f), "{f}");
        }
        assert!(files["Contents/content.hpf"].contains("<opf:title>제목</opf:title>"));
    }

    #[test]
    fn run_level_styles_and_counts() {
        let r = render("본문 **굵게** *기울임* ~~취소~~ [링크](https://a.b)", "").unwrap();
        let f = unzip(&r.bytes);
        let h = &f["Contents/header.xml"];
        let s = &f["Contents/section0.xml"];
        // 덧붙인 개수가 itemCnt 에 맞다
        let count = |tag: &str, item: &str| {
            let n: usize = h.split(&format!("<{tag} itemCnt=\"")).nth(1).unwrap().split('"').next().unwrap().parse().unwrap();
            let real = h.matches(&format!("<{item} id=")).count();
            (n, real)
        };
        let (n, real) = count("hh:charProperties", "hh:charPr");
        assert_eq!(n, real);
        let (n, real) = count("hh:paraProperties", "hh:paraPr");
        assert_eq!(n, real);
        let (n, real) = count("hh:borderFills", "hh:borderFill");
        assert_eq!(n, real);
        assert!(h.contains("<hh:bold/>") && h.contains("<hh:italic/>"));
        assert!(h.contains("<hh:strikeout shape=\"SOLID\""));
        assert!(s.contains("<hp:t>굵게</hp:t>") && s.contains("<hp:t>(https://a.b)</hp:t>"));
        // 문서는 여닫힘이 맞는 XML 이어야 한다
        assert_eq!(s.matches("<hp:p ").count(), s.matches("</hp:p>").count());
        assert!(s.ends_with("</hs:sec>"));
    }

    #[test]
    fn tables_lists_code_and_images() {
        let md = "| 가 | 나 |\n|---|--:|\n| 1 | 2 |\n\n- 하나\n  - 둘\n1. 셋\n\n```\n  코드 <b>\n```\n\n![고양이](a.png)";
        let r = render(md, "").unwrap();
        let s = &unzip(&r.bytes)["Contents/section0.xml"];
        assert!(s.contains("rowCnt=\"2\" colCnt=\"2\""));
        assert_eq!(s.matches("<hp:tc ").count(), 4);
        assert!(s.contains("<hp:t>• </hp:t>") || s.contains("• "));
        assert!(s.contains("◦ "));
        assert!(s.contains("1. "));
        assert!(s.contains("  코드 &lt;b&gt;"));
        assert!(s.contains("[그림: 고양이]"));
        assert_eq!(r.images_as_text, 1);
    }

    /// 아주 작은 PNG(빨강 w×h, 압축 없는 deflate 저장 블록).
    pub(crate) fn tiny_png(w: u32, h: u32) -> Vec<u8> {
        let mut raw = Vec::new();
        for _ in 0..h {
            raw.push(0u8);
            for _ in 0..w {
                raw.extend_from_slice(&[255, 0, 0]);
            }
        }
        let mut z = vec![0x78, 0x01, 1];
        z.extend_from_slice(&(raw.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(raw.len() as u16)).to_le_bytes());
        z.extend_from_slice(&raw);
        let (mut a, mut b) = (1u32, 0u32);
        for x in &raw {
            a = (a + *x as u32) % 65521;
            b = (b + a) % 65521;
        }
        z.extend_from_slice(&((b << 16) | a).to_be_bytes());
        let chunk = |t: &[u8], d: &[u8]| {
            let mut c = (d.len() as u32).to_be_bytes().to_vec();
            c.extend_from_slice(t);
            c.extend_from_slice(d);
            let mut crc = 0xFFFF_FFFFu32;
            for byte in t.iter().chain(d) {
                crc ^= *byte as u32;
                for _ in 0..8 {
                    crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
                }
            }
            c.extend_from_slice(&(!crc).to_be_bytes());
            c
        };
        let mut ihdr = w.to_be_bytes().to_vec();
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        out.extend(chunk(b"IHDR", &ihdr));
        out.extend(chunk(b"IDAT", &z));
        out.extend(chunk(b"IEND", &[]));
        out
    }

    fn entries(bytes: &[u8]) -> HashMap<String, Vec<u8>> {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        (0..z.len())
            .map(|i| {
                let mut f = z.by_index(i).unwrap();
                let mut v = Vec::new();
                f.read_to_end(&mut v).unwrap();
                (f.name().to_string(), v)
            })
            .collect()
    }

    #[test]
    fn image_header_sizes() {
        assert_eq!(image_info(&tiny_png(4, 3)), Some(("png", 4, 3)));
        assert_eq!(image_info(b"GIF89a\x0a\x00\x05\x00rest"), Some(("gif", 10, 5)));
        let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0, 0, 0xFF, 0xC0, 0x00, 0x11, 8, 0x00, 0x20, 0x00, 0x40];
        jpg.extend_from_slice(&[0; 12]);
        assert_eq!(image_info(&jpg), Some(("jpg", 64, 32)));
        assert_eq!(image_info(b"RIFFxxxxWEBP"), None);
    }

    #[test]
    fn pictures_and_equations_as_objects() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("img")).unwrap();
        std::fs::write(dir.path().join("img/a.png"), tiny_png(40, 30)).unwrap();
        let md = "그림 ![고양이](img/a.png) 과 같은 그림 ![다시](img/a.png)\n\n문장 속 $a^2 + b^2$ 수식\n\n$$\n\\frac{1}{2}\n$$\n\n![밖](../x.png) ![원격](https://a.b/c.png)\n\n| $x$ | ![칸](img/a.png) |\n|---|---|\n| 1 | 2 |\n";
        let r = render_in(md, "t", Some(dir.path())).unwrap();
        assert_eq!((r.pictures, r.equations), (1, 2), "같은 그림은 한 번만 담는다");
        assert_eq!(r.images_as_text, 3, "폴더 밖·원격·표 칸 안");
        let e = entries(&r.bytes);
        assert_eq!(e["BinData/image1.png"], tiny_png(40, 30));
        let hpf = String::from_utf8(e["Contents/content.hpf"].clone()).unwrap();
        assert!(hpf.contains("<opf:item id=\"image1\" href=\"BinData/image1.png\" media-type=\"image/png\" isEmbeded=\"1\"/></opf:manifest>"), "{hpf}");
        let s = String::from_utf8(e["Contents/section0.xml"].clone()).unwrap();
        assert_eq!(s.matches("<hp:pic ").count(), 2);
        assert!(s.contains("binaryItemIDRef=\"image1\""));
        // 40×30 px → 3000×2250 HWPUNIT(1px = 75)
        assert!(s.contains("<hp:orgSz width=\"3000\" height=\"2250\"/>"), "{s}");
        assert_eq!(s.matches("<hp:equation ").count(), 2);
        assert!(s.contains("over"), "분수는 한글 수식 over: {s}");
        // 표 칸 안 수식은 원문
        assert!(s.contains("$x$"), "{s}");
        // 개체 표지가 새지 않는다
        assert!(!s.contains('\u{1}'));
    }

    #[test]
    fn our_importer_reads_the_picture_back() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("p.png"), tiny_png(8, 8)).unwrap();
        let r = render_in("앞 글\n\n![설명](p.png)\n", "t", Some(dir.path())).unwrap();
        let out = tempfile::tempdir().unwrap();
        let got = crate::hwpx_import::to_markdown(&r.bytes, Some(&out.path().join("x.assets")), "x.assets/").unwrap();
        assert_eq!(got.images, 1, "{}", got.markdown);
        assert!(got.markdown.contains("x.assets/image1.png"), "{}", got.markdown);
        assert_eq!(std::fs::read(out.path().join("x.assets/image1.png")).unwrap(), tiny_png(8, 8));
    }

    #[test]
    fn equation_size_grows_with_fractions() {
        let (w1, h1) = equation_size("a + b", 1000);
        let (_, h2) = equation_size("{a} over {b}", 1000);
        assert!(w1 > 1000 && h2 > h1);
    }
}
