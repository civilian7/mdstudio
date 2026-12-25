//! 아래한글 바이너리 문서(.hwp, HWP 5.0) 내보내기 — 원본 `LumiMD.HwpExport`(`SaveTo` 의 `hfHwp` 갈래, 엔진 sc_rhwp.dll)를
//! **엔진 없이** 다시 지었다(10차 이후, PORTING.md HwpDoc 줄).
//!
//! HWP 5.0 은 OLE 복합 문서(CFB)다: `FileHeader`(256바이트) · `DocInfo`(글꼴·글자 모양·문단 모양·테두리·스타일 레코드) ·
//! `BodyText/Section0`(문단 레코드) · `BinData/BINxxxx.*`(그림) · 요약 정보·미리 보기. 레코드 스트림은 raw deflate 로 눌러 담는다.
//!
//! **빈 문서 틀**(`hwp_template/blank.hwp`)은 원본 엔진 rhwp(MIT, `saved/blank2010.hwp`, 포크 rev `4782e6224` — 엔진이
//! 「새 문서」에 쓰는 내장 틀, 한글에서 저장된 빈 문서)를 그대로 담았다. `.hwpx` 틀(`hwpx_template/`)과 같은 출처다. 여기는
//! - 틀의 `DocInfo` 에 글자 모양(`HWPTAG_CHAR_SHAPE`)·문단 모양(`HWPTAG_PARA_SHAPE`)·칸 테두리(`HWPTAG_BORDER_FILL`)·
//!   그림 목록(`HWPTAG_BIN_DATA`)을 **필요한 만큼 덧붙이고** `HWPTAG_ID_MAPPINGS` 개수를 고치며(새 것은 틀의 0번 레코드를 떠서
//!   크기·굵기·정렬 등 필요한 칸만 바꾼다),
//! - 본문은 [`crate::hwpx`] 와 같은 규칙으로 mdast 에서 짓는다(같은 크기·간격·표 폭). 첫 문단은 틀의 구역 정의(`secd`)·
//!   단 정의(`cold`) 조종을 그대로 이어받는다.
//!
//! 레코드 모양은 한글이 저장한 견본에서 떴다(rhwp 저장소 `samples/`: 표 `table-001.hwp`, 수식 `eq-01.hwp`, 그림
//! `pic-crop-01.hwp`, rhwp `mydocs/tech/hwp_save_guide.md`·`hwp_spec_errata.md`): 표 CTRL_HEADER 46바이트·셀 LIST_HEADER
//! 47바이트(열·행 주소는 8바이트째부터 — 6~7은 셀 확장 속성), 수식 CTRL_HEADER + EQEDIT, 그림 CTRL_HEADER + SHAPE_COMPONENT
//! 196바이트 + SHAPE_COMPONENT_PICTURE(한글 견본 82바이트 + 원본 엔진이 붙이는 원본 크기 9바이트).
//!
//! 줄 배치(`PARA_LINE_SEG`): 줄을 정확히 나누려면 조판기가 있어야 한다. 글만 있는 문단·표 문단은 **비운다** — 한글은 열 때 스스로
//! 조판하고(한글 2024 도 지연 조판된 문단을 줄 배치 없이 저장한다 — rhwp `hangul_version_oracle.md` 「NO_LS」), rhwp 도 글만 있는
//! 문단은 실제 폭으로 다시 나눈다. 글자처럼 놓인 그림·수식이 있는 문단만 **어림 줄 배치**([`guess_lines`])를 「구현 편의」 비트를
//! 켜서 쓴다 — 줄 배치가 없으면 rhwp(원본 엔진·rhwp 기반 뷰어)가 그림을 그리지 않고 수식 줄이 겹쳤다(시험에서 확인).
//!
//! 한계(정직하게): 링크는 「글(주소)」, 코드 블록은 고정폭 글꼴 없이 음영만(원본도 같다), 탭은 공백 넷, 미리 보기 그림
//! (`PrvImage`)은 틀의 빈 쪽 그대로. **한글 프로그램으로 여는 확인은 이 PC 에서 하지 못했다**(한글이 없다) — 우리 들여오기
//! ([`crate::doc_import`])와 rhwp 기반 뷰어로 다시 읽는 시험으로 대신했다.

use std::collections::HashMap;
use std::io::{Cursor, Read as _, Write as _};

use markdown::mdast::{AlignKind, Definition, Node};

use crate::ast;
use crate::hwpx::{HwpxResult, equation_size, image_info};

const TEMPLATE: &[u8] = include_bytes!("hwp_template/blank.hwp");

// 레코드 태그(HWPTAG_BEGIN = 0x10)
const TAG_ID_MAPPINGS: u16 = 0x11;
const TAG_BIN_DATA: u16 = 0x12;
const TAG_BORDER_FILL: u16 = 0x14;
const TAG_CHAR_SHAPE: u16 = 0x15;
const TAG_PARA_SHAPE: u16 = 0x19;
const TAG_PARA_HEADER: u16 = 0x42;
const TAG_PARA_TEXT: u16 = 0x43;
const TAG_PARA_CHAR_SHAPE: u16 = 0x44;
const TAG_PARA_LINE_SEG: u16 = 0x45;
const TAG_CTRL_HEADER: u16 = 0x47;
const TAG_LIST_HEADER: u16 = 0x48;
const TAG_SHAPE_COMPONENT: u16 = 0x4C;
const TAG_TABLE: u16 = 0x4D;
const TAG_SHAPE_PICTURE: u16 = 0x55;
const TAG_EQEDIT: u16 = 0x58;

/// 본문 폭(HWPUNIT) — 틀의 쪽 설정(A4, 좌우 30mm)과 같다.
const TEXT_WIDTH: i32 = 42520;
/// 표 폭(`.hwpx` 와 같다).
const TABLE_WIDTH: i32 = 41954;
/// 표 행 높이(`.hwpx` 와 같다).
const ROW_HEIGHT: u32 = 1282;
/// 칸 안쪽 여백(왼·오·위·아래, HWPUNIT — `.hwpx` 의 `inMargin` 과 같다).
const CELL_PAD: [u16; 4] = [510, 510, 141, 141];

/// 칸 테두리(실선 0.12mm 넷, 대각선 없음, 채우기 없음) — 한글이 표를 만들 때 짓는 테두리(`table-001.hwp` 의 3번)와 같은 바이트.
const CELL_BORDER: [u8; 40] = [
    0, 0, 1, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

/// 조종 ID(`'tbl '` 등) — 레코드·글에는 이 값을 LE 로 쓴다.
const fn ctrl_id(s: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*s)
}

/// 글자 모양(크기는 1/100pt). `.hwpx` 와 같은 칸.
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

/// 문단 모양(값은 `.hwpx` 와 같은 HWPUNIT).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct ParaStyle {
    /// 0 양쪽 · 1 왼쪽 · 2 오른쪽 · 3 가운데
    align: u32,
    left: i32,
    prev: i32,
    next: i32,
}

impl ParaStyle {
    fn body() -> Self {
        Self { align: 0, left: 0, prev: 0, next: 400 }
    }
}

/// 문단 글 속 개체.
enum Ctrl {
    /// 틀에서 이어받은 레코드(태그, 수준, 내용) — 첫 문단의 구역·단 정의.
    Raw(Vec<(u16, u16, Vec<u8>)>),
    Table(Table),
    Equation { script: String, width: u32, height: u32, base: u32, color: u32, comment: String },
    Picture { bin: u16, width: u32, height: u32, nat_w: u32, nat_h: u32, comment: String },
}

struct Cell {
    col: u16,
    row: u16,
    width: u32,
    header: bool,
    para: Para,
}

struct Table {
    rows: u16,
    cols: u16,
    width: u32,
    cells: Vec<Cell>,
}

/// 문단 하나: 글(UTF-16 단위, 조종 글자 포함 — 끝의 문단 끝 13 은 쓸 때 붙인다)·글자 모양 바뀌는 자리·개체.
struct Para {
    shape: usize,
    style: u8,
    brk: u8,
    units: Vec<u16>,
    runs: Vec<(u32, u32)>,
    ctrls: Vec<Ctrl>,
}

impl Para {
    fn new(shape: usize, style: u8) -> Self {
        Self { shape, style, brk: 0, units: Vec::new(), runs: Vec::new(), ctrls: Vec::new() }
    }

    fn set_shape(&mut self, cs: u32) {
        let pos = self.units.len() as u32;
        match self.runs.last_mut() {
            Some(last) if last.1 == cs => {}
            Some(last) if last.0 == pos => last.1 = cs,
            _ => self.runs.push((pos, cs)),
        }
    }

    fn push_text(&mut self, text: &str, cs: u32) {
        let mut units = Vec::new();
        for c in text.chars() {
            match c {
                '\t' => units.extend([32u16; 4]),
                c if c.is_control() => {}
                c => {
                    let mut b = [0u16; 2];
                    units.extend_from_slice(c.encode_utf16(&mut b));
                }
            }
        }
        if units.is_empty() {
            return;
        }
        self.set_shape(cs);
        self.units.extend(units);
    }

    /// 확장 조종 글자(8 단위: 코드, ID 4바이트, 빈칸 4 단위, 코드)와 그 개체.
    fn push_ctrl(&mut self, code: u16, id: u32, ctrl: Ctrl, cs: u32) {
        self.set_shape(cs);
        let b = id.to_le_bytes();
        self.units.extend([code, u16::from_le_bytes([b[0], b[1]]), u16::from_le_bytes([b[2], b[3]]), 0, 0, 0, 0, code]);
        self.ctrls.push(ctrl);
    }
}

/// 글 조각: 글, 개체 표지(개체 번호), 줄 나눔.
enum Piece {
    Text(String),
    Obj(usize),
    Break,
}

/// 담은 그림 하나(`BinData/BIN000n.ext`).
struct Bin {
    ext: &'static str,
    bytes: Vec<u8>,
}

struct Writer {
    base_chars: usize,
    base_paras: usize,
    char_proto: Vec<u8>,
    para_proto: Vec<u8>,
    chars: Vec<CharStyle>,
    char_ids: HashMap<CharStyle, usize>,
    para_styles: Vec<ParaStyle>,
    para_ids: HashMap<ParaStyle, usize>,
    paras: Vec<Para>,
    defs: HashMap<String, Definition>,
    images: usize,
    doc_dir: Option<std::path::PathBuf>,
    bins: Vec<Bin>,
    bin_index: HashMap<std::path::PathBuf, usize>,
    objects: Vec<Option<Ctrl>>,
    equations: usize,
    math_as_text: usize,
    in_cell: bool,
}

fn color_ref(hex: &str) -> u32 {
    let h = hex.trim_start_matches('#');
    let v = u32::from_str_radix(h, 16).unwrap_or(0);
    let (r, g, b) = ((v >> 16) & 0xFF, (v >> 8) & 0xFF, v & 0xFF);
    r | (g << 8) | (b << 16)
}

impl Writer {
    fn char_id(&mut self, s: &CharStyle) -> u32 {
        if let Some(i) = self.char_ids.get(s) {
            return *i as u32;
        }
        let id = self.base_chars + self.chars.len();
        self.chars.push(s.clone());
        self.char_ids.insert(s.clone(), id);
        id as u32
    }

    fn para_id(&mut self, s: &ParaStyle) -> usize {
        if let Some(i) = self.para_ids.get(s) {
            return *i;
        }
        let id = self.base_paras + self.para_styles.len();
        self.para_styles.push(s.clone());
        self.para_ids.insert(s.clone(), id);
        id
    }

    fn object(&mut self, c: Ctrl) -> Piece {
        self.objects.push(Some(c));
        Piece::Obj(self.objects.len() - 1)
    }

    // ── 글 모으기(`.hwpx` 와 같은 규칙) ──

    fn inline(&mut self, nodes: &[Node], s: &CharStyle, out: &mut Vec<(Piece, CharStyle)>) {
        for n in nodes {
            match n {
                Node::Text(t) => out.push((Piece::Text(t.value.replace('\n', " ")), s.clone())),
                Node::Break(_) => out.push((Piece::Break, s.clone())),
                Node::InlineCode(c) => out.push((Piece::Text(c.value.clone()), CharStyle { shade: Some("#F2F2F2"), ..s.clone() })),
                Node::InlineMath(m) => match self.equation(&m.value, s) {
                    Some(p) => out.push((p, s.clone())),
                    None => out.push((Piece::Text(format!("${}$", m.value)), s.clone())),
                },
                Node::Strong(x) => self.inline(&x.children, &CharStyle { bold: true, ..s.clone() }, out),
                Node::Emphasis(x) => self.inline(&x.children, &CharStyle { italic: true, ..s.clone() }, out),
                Node::Delete(x) => self.inline(&x.children, &CharStyle { strike: true, ..s.clone() }, out),
                Node::Link(l) => {
                    let st = CharStyle { color: "#1A6FC4", underline: true, ..s.clone() };
                    self.inline(&l.children, &st, out);
                    if !l.url.is_empty() && ast::plain_text(n).trim() != l.url.trim() {
                        out.push((Piece::Text(format!("({})", l.url)), s.clone()));
                    }
                }
                Node::LinkReference(r) => {
                    let st = CharStyle { color: "#1A6FC4", underline: true, ..s.clone() };
                    self.inline(&r.children, &st, out);
                    if let Some(d) = self.defs.get(&r.identifier.to_lowercase()) {
                        out.push((Piece::Text(format!("({})", d.url)), s.clone()));
                    }
                }
                Node::Image(i) => match self.picture(&i.url, &i.alt) {
                    Some(p) => out.push((p, s.clone())),
                    None => {
                        self.images += 1;
                        out.push((Piece::Text(format!("[그림: {}]", label(&i.alt, &i.url))), s.clone()));
                    }
                },
                Node::ImageReference(i) => {
                    self.images += 1;
                    out.push((Piece::Text(format!("[그림: {}]", label(&i.alt, ""))), s.clone()));
                }
                Node::FootnoteReference(r) => {
                    out.push((Piece::Text(format!("[{}]", r.label.clone().unwrap_or_else(|| r.identifier.clone()))), s.clone()));
                }
                Node::Html(h) => {
                    if matches!(h.value.trim().to_ascii_lowercase().as_str(), "<br>" | "<br/>" | "<br />") {
                        out.push((Piece::Break, s.clone()));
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

    /// 조각들 → 문단들(줄 나눔은 문단을 나눈다 — `.hwpx` 와 같다).
    fn emit_pieces(&mut self, pieces: Vec<(Piece, CharStyle)>, ps: &ParaStyle, style: u8) {
        let shape = self.para_id(ps);
        let mut para = Para::new(shape, style);
        let mut last = CharStyle::body();
        for (piece, st) in pieces {
            last = st.clone();
            match piece {
                Piece::Break => {
                    self.finish_para(std::mem::replace(&mut para, Para::new(shape, style)), &st);
                }
                Piece::Text(t) => {
                    let cs = self.char_id(&st);
                    para.push_text(&t, cs);
                }
                Piece::Obj(ix) => {
                    let cs = self.char_id(&st);
                    self.push_object(&mut para, ix, cs);
                }
            }
        }
        self.finish_para(para, &last);
    }

    fn push_object(&mut self, para: &mut Para, ix: usize, cs: u32) {
        let Some(ctrl) = self.objects.get_mut(ix).and_then(Option::take) else { return };
        let id = match &ctrl {
            Ctrl::Equation { .. } => ctrl_id(b"eqed"),
            Ctrl::Picture { .. } => ctrl_id(b"gso "),
            Ctrl::Table(_) => ctrl_id(b"tbl "),
            Ctrl::Raw(_) => return,
        };
        para.push_ctrl(11, id, ctrl, cs);
    }

    fn finish_para(&mut self, mut para: Para, st: &CharStyle) {
        if para.runs.is_empty() {
            let cs = self.char_id(st);
            para.runs.push((0, cs));
        }
        self.paras.push(para);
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
                self.emit_pieces(pieces, ps, 0);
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
                // 스타일 「개요 N」(틀의 2..=8번) — 한글 개요 보기·우리 들여오기가 제목 수준을 읽는다. 문단 모양은 번호 없는 제 것.
                self.emit_pieces(pieces, &para, 1 + h.depth.clamp(1, 7));
            }
            Node::Code(c) => {
                let st = CharStyle { shade: Some("#F2F2F2"), height: 950, ..cs.clone() };
                let para = ParaStyle { align: 1, next: 0, ..ps.clone() };
                let lines: Vec<&str> = c.value.split('\n').collect();
                let n = lines.len();
                for (i, line) in lines.into_iter().enumerate() {
                    let p = if i + 1 == n { ParaStyle { next: 400, ..para.clone() } } else { para.clone() };
                    let text = if line.is_empty() { " " } else { line };
                    self.emit_pieces(vec![(Piece::Text(text.to_string()), st.clone())], &p, 0);
                }
            }
            Node::Math(m) => {
                let para = ParaStyle { align: 3, ..ps.clone() };
                let piece = self.equation(&m.value, cs).unwrap_or_else(|| Piece::Text(format!("$${}$$", m.value)));
                self.emit_pieces(vec![(piece, cs.clone())], &para, 0);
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
                let para = ParaStyle { align: 3, ..ps.clone() };
                self.emit_pieces(vec![(Piece::Text("─".repeat(30)), st)], &para, 0);
            }
            Node::FootnoteDefinition(f) => {
                let label = f.label.clone().unwrap_or_else(|| f.identifier.clone());
                let st = CharStyle { height: 900, ..cs.clone() };
                let mut pieces = vec![(Piece::Text(format!("[{label}] ")), st.clone())];
                for c in &f.children {
                    if let Node::Paragraph(p) = c {
                        self.inline(&p.children, &st, &mut pieces);
                    }
                }
                self.emit_pieces(pieces, ps, 0);
            }
            Node::Yaml(_) | Node::Toml(_) | Node::Definition(_) | Node::Html(_) => {}
            other => {
                if let Some(ch) = other.children() {
                    self.blocks(ch, cs, ps);
                }
            }
        }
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
                            pieces.push((Piece::Text(mark.clone()), cs.clone()));
                        }
                        self.inline(&p.children, cs, &mut pieces);
                        self.emit_pieces(pieces, &para, 0);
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

    // ── 개체 ──

    /// 문서 폴더 안 로컬 그림 → 그림 개체(글자처럼 취급). 못 넣으면 `None`(부르는 쪽이 글로 남긴다).
    fn picture(&mut self, url: &str, alt: &str) -> Option<Piece> {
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
        let (_, pw, ph) = image_info(&self.bins[ix].bytes)?;
        // 96dpi 화면 크기(1px = 75 HWPUNIT), 본문 폭·쪽 높이의 2/3 에 맞춰 줄인다(`.hwpx` 와 같다)
        let (nat_w, nat_h) = (pw.saturating_mul(75), ph.saturating_mul(75));
        let scale = (TEXT_WIDTH as f64 / nat_w as f64).min(56000.0 / nat_h as f64).min(1.0);
        let (w, h) = (((nat_w as f64) * scale).round().max(1.0) as u32, ((nat_h as f64) * scale).round().max(1.0) as u32);
        let bin = u16::try_from(ix + 1).ok()?;
        Some(self.object(Ctrl::Picture { bin, width: w, height: h, nat_w, nat_h, comment: label(alt, url) }))
    }

    /// TeX → 한글 수식 개체. 옮기지 못하거나 표 칸 안이면 `None`(원문 글로 — 원본과 같다).
    fn equation(&mut self, tex: &str, s: &CharStyle) -> Option<Piece> {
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
        let (width, height) = equation_size(&script, base);
        self.equations += 1;
        Some(self.object(Ctrl::Equation { script, width, height, base, color: color_ref(s.color), comment: tex.to_string() }))
    }

    fn table(&mut self, t: &markdown::mdast::Table, cs: &CharStyle, ps: &ParaStyle) {
        let rows: Vec<&Vec<Node>> = t.children.iter().filter_map(|r| if let Node::TableRow(r) = r { Some(&r.children) } else { None }).collect();
        let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        if cols == 0 || cols > u16::MAX as usize || rows.len() > u16::MAX as usize {
            return;
        }
        // 칸 폭: 글자 폭(한글 2칸)에 비례, 칸마다 최소 2000(`.hwpx` 와 같다)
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
        let mut cells = Vec::new();
        for (ri, r) in rows.iter().enumerate() {
            for (ci, w) in widths.iter().enumerate() {
                let align = match t.align.get(ci) {
                    Some(AlignKind::Right) => 2,
                    Some(AlignKind::Center) => 3,
                    _ => 1,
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
                let shape = self.para_id(&ParaStyle { align, left: 0, prev: 0, next: 0 });
                let mut para = Para::new(shape, 0);
                for (piece, s) in pieces {
                    let id = self.char_id(&s);
                    match piece {
                        Piece::Text(text) => para.push_text(&text, id),
                        Piece::Break => para.push_text(" ", id),
                        Piece::Obj(_) => {}
                    }
                }
                if para.runs.is_empty() {
                    para.runs.push((0, self.char_id(&st)));
                }
                cells.push(Cell { col: ci as u16, row: ri as u16, width: (*w).max(1) as u32, header: ri == 0, para });
            }
        }
        let width: i32 = widths.iter().sum();
        let table = Table { rows: rows.len() as u16, cols: cols as u16, width: width.max(1) as u32, cells };
        let cid = self.char_id(cs);
        let shape = self.para_id(&ParaStyle { next: 400, ..ps.clone() });
        let mut para = Para::new(shape, 0);
        para.push_ctrl(11, ctrl_id(b"tbl "), Ctrl::Table(table), cid);
        self.paras.push(para);
    }

    // ── DocInfo 레코드 ──

    fn char_shape_bytes(&self, s: &CharStyle) -> Vec<u8> {
        let mut d = self.char_proto.clone();
        d.resize(d.len().max(74), 0);
        d[42..46].copy_from_slice(&(s.height as i32).to_le_bytes());
        let mut attr = u32::from_le_bytes([d[46], d[47], d[48], d[49]]);
        attr &= !(0x3 | (0x3 << 2) | (0xF << 4) | (0x7 << 18) | (0xF << 26));
        if s.italic {
            attr |= 1;
        }
        if s.bold {
            attr |= 2;
        }
        if s.underline {
            attr |= 1 << 2; // 글자 아래, 모양 0 = 실선
        }
        if s.strike {
            attr |= 1 << 18; // 모양(26~29) 0 = 실선
        } else {
            attr |= 15 << 26; // 한글이 쓰는 「취소선 없음」 자리 값(rhwp `is_real_strike_shape_id`)
        }
        d[46..50].copy_from_slice(&attr.to_le_bytes());
        d[52..56].copy_from_slice(&color_ref(s.color).to_le_bytes());
        let shade = s.shade.map_or(0xFFFF_FFFF, color_ref);
        d[60..64].copy_from_slice(&shade.to_le_bytes());
        d
    }

    fn para_shape_bytes(&self, s: &ParaStyle) -> Vec<u8> {
        let mut d = self.para_proto.clone();
        d.resize(d.len().max(54), 0);
        let mut attr = u32::from_le_bytes([d[0], d[1], d[2], d[3]]);
        attr = (attr & !(0x7 << 2)) | ((s.align & 0x7) << 2);
        d[0..4].copy_from_slice(&attr.to_le_bytes());
        // 바이너리 값 = HWPX 의 기본 갈래(`hp:default`) 값 — `.hwpx` 의 `ParaStyle` 숫자를 그대로 쓴다
        d[4..8].copy_from_slice(&s.left.to_le_bytes());
        d[8..12].copy_from_slice(&0i32.to_le_bytes());
        d[12..16].copy_from_slice(&0i32.to_le_bytes());
        d[16..20].copy_from_slice(&s.prev.to_le_bytes());
        d[20..24].copy_from_slice(&s.next.to_le_bytes());
        d
    }
}

fn label(alt: &str, url: &str) -> String {
    if !alt.trim().is_empty() {
        return alt.trim().to_string();
    }
    url.rsplit(['/', '\\']).next().unwrap_or("").to_string()
}

// ───────────────────────── 레코드 ─────────────────────────

fn records(buf: &[u8]) -> Vec<(u16, u16, Vec<u8>)> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + 4 <= buf.len() {
        let h = u32::from_le_bytes([buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]);
        i += 4;
        let mut size = (h >> 20) as usize;
        if size == 0xFFF {
            if i + 4 > buf.len() {
                break;
            }
            size = u32::from_le_bytes([buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]) as usize;
            i += 4;
        }
        let end = (i + size).min(buf.len());
        out.push(((h & 0x3FF) as u16, ((h >> 10) & 0x3FF) as u16, buf[i..end].to_vec()));
        i = end;
    }
    out
}

fn rec(out: &mut Vec<u8>, tag: u16, level: u16, data: &[u8]) {
    let big = data.len() >= 0xFFF;
    let size = if big { 0xFFF } else { data.len() as u32 };
    out.extend_from_slice(&(u32::from(tag) | (u32::from(level) << 10) | (size << 20)).to_le_bytes());
    if big {
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    }
    out.extend_from_slice(data);
}

fn utf16_string(out: &mut Vec<u8>, s: &str) {
    let u: Vec<u16> = s.encode_utf16().take(u16::MAX as usize).collect();
    out.extend_from_slice(&(u.len() as u16).to_le_bytes());
    for x in u {
        out.extend_from_slice(&x.to_le_bytes());
    }
}

/// 개체 공통 속성(CTRL_HEADER: 조종 ID + 46바이트 꼴 + 설명 글 — 스펙 표 69 「개체 설명문」, `.hwpx` 의 `shapeComment`).
fn common_obj(id: u32, attr: u32, (width, height): (u32, u32), z: i32, margin: [i16; 4], inst: u32, comment: &str) -> Vec<u8> {
    let mut d = Vec::with_capacity(46);
    d.extend_from_slice(&id.to_le_bytes());
    d.extend_from_slice(&attr.to_le_bytes());
    d.extend_from_slice(&0u32.to_le_bytes()); // 세로 위치
    d.extend_from_slice(&0u32.to_le_bytes()); // 가로 위치
    d.extend_from_slice(&width.to_le_bytes());
    d.extend_from_slice(&height.to_le_bytes());
    d.extend_from_slice(&z.to_le_bytes());
    for m in margin {
        d.extend_from_slice(&m.to_le_bytes());
    }
    d.extend_from_slice(&inst.to_le_bytes());
    d.extend_from_slice(&0i32.to_le_bytes()); // 쪽 나눔 방지
    utf16_string(&mut d, comment); // 설명 글(길이 + UTF-16)
    d
}

/// 본문 레코드 짓기(개체 번호·z 순서 셈).
struct Body {
    out: Vec<u8>,
    inst: u32,
    z: i32,
    /// 글자 모양 번호 → 글자 크기(1/100pt). 틀의 모양은 10pt.
    heights: HashMap<u32, u32>,
    /// 문단 모양 번호 → 왼쪽 여백.
    lefts: HashMap<usize, i32>,
}

/// 줄 배치 어림 하나(시작 글 자리·줄 높이·기준선).
struct LineGuess {
    start: u32,
    height: i32,
    baseline: i32,
}

/// 글자처럼 놓인 개체가 있는 문단의 줄 나눔 어림(조판기 없이): 한글·전각은 글자 크기만큼, 그 밖은 반, 개체는 제 폭.
/// 라틴 글은 낱말(빈칸) 단위, 한글·한자는 글자 단위로 나눈다(틀의 문단 모양 = 한글 「글자」 단위 줄 나눔), 한 줄보다 긴 낱말은
/// 글자에서 자른다. 한글은 열 때 다시 조판하므로 이 값은 rhwp 같은
/// 「저장된 줄 배치를 믿는」 읽기 프로그램이 개체 높이를 알게 하는 용도다.
fn guess_lines(p: &Para, width: i32, heights: &HashMap<u32, u32>) -> Vec<LineGuess> {
    let width = width.max(1000);
    // 글 자리마다 (폭, 높이, 뒤에서 나눌 수 있나(빈칸), 앞에서 나눌 수 있나(한글·한자·개체))
    let mut cells: Vec<(i32, i32, bool, bool)> = Vec::with_capacity(p.units.len());
    let mut objs = p.ctrls.iter().filter(|c| !matches!(c, Ctrl::Raw(_)));
    let mut run = 0usize;
    let mut i = 0usize;
    while i < p.units.len() {
        while run + 1 < p.runs.len() && p.runs[run + 1].0 as usize <= i {
            run += 1;
        }
        let size = p.runs.get(run).and_then(|r| heights.get(&r.1)).copied().unwrap_or(1000) as i32;
        let c = p.units[i];
        if c < 32 {
            let (w, h) = if c == 11 {
                match objs.next() {
                    Some(Ctrl::Picture { width, height, .. } | Ctrl::Equation { width, height, .. }) => (*width as i32 + 112, *height as i32),
                    _ => (0, size),
                }
            } else {
                (0, size)
            };
            cells.push((w, h, false, true));
            cells.extend(std::iter::repeat_n((0, 0, false, false), 7));
            i += 8;
            continue;
        }
        let ch = char::from_u32(u32::from(c)).unwrap_or('가');
        let w = if c == 32 {
            size / 4
        } else if (0xD800..0xE000).contains(&c) || ch.is_ascii() {
            size / 2
        } else {
            size
        };
        cells.push((w, size, c == 32, w == size));
        i += 1;
    }
    let mut lines = Vec::new();
    let mut start = 0usize;
    while start < cells.len() || lines.is_empty() {
        let mut x = 0;
        let mut end = start;
        let mut last_break = None;
        while end < cells.len() {
            let (w, _, after, before) = cells[end];
            if before && end > start {
                last_break = Some(end);
            }
            if x + w > width && end > start {
                break;
            }
            x += w;
            if after {
                last_break = Some(end + 1);
            }
            end += 1;
        }
        if end < cells.len()
            && let Some(b) = last_break.filter(|&b| b > start)
        {
            end = b;
        }
        let h = cells[start..end].iter().map(|c| c.1).max().unwrap_or(1000).max(1);
        lines.push(LineGuess { start: start as u32, height: h, baseline: h * 85 / 100 });
        if end == start {
            break;
        }
        start = end;
    }
    lines
}

impl Body {
    fn next_inst(&mut self) -> u32 {
        self.inst = self.inst.wrapping_add(1);
        self.inst
    }

    /// 문단 목록 하나(같은 수준). 마지막 문단은 글 수 최상위 비트를 켠다(한글 저장 계약).
    fn paras(&mut self, paras: &[Para], level: u16, width: i32) {
        for (i, p) in paras.iter().enumerate() {
            self.para(p, level, i + 1 == paras.len(), width);
        }
    }

    fn para(&mut self, p: &Para, level: u16, last: bool, width: i32) {
        let nchars = p.units.len() as u32 + 1;
        let mut mask = 0u32;
        let mut i = 0;
        while i < p.units.len() {
            let c = p.units[i];
            if c < 32 {
                mask |= 1 << c;
                i += 8;
            } else {
                i += 1;
            }
        }
        // 줄 배치: 글자처럼 놓인 그림·수식이 있는 문단만 어림 줄 배치(모듈 머리말). 글만 있는 문단·표 문단은 비운다.
        let has_obj = p.ctrls.iter().any(|c| matches!(c, Ctrl::Picture { .. } | Ctrl::Equation { .. }));
        let seg_width = (width - self.lefts.get(&p.shape).copied().unwrap_or(0)).max(0);
        let guesses = if has_obj { guess_lines(p, seg_width, &self.heights) } else { Vec::new() };
        let mut h = Vec::with_capacity(24);
        h.extend_from_slice(&(nchars | if last { 0x8000_0000 } else { 0 }).to_le_bytes());
        h.extend_from_slice(&mask.to_le_bytes());
        h.extend_from_slice(&(p.shape as u16).to_le_bytes());
        h.push(p.style);
        h.push(p.brk);
        h.extend_from_slice(&(p.runs.len() as u16).to_le_bytes());
        h.extend_from_slice(&0u16.to_le_bytes()); // 영역 태그
        h.extend_from_slice(&(guesses.len() as u16).to_le_bytes()); // 줄 배치 수
        h.extend_from_slice(&0u32.to_le_bytes()); // 문단 인스턴스 ID
        h.extend_from_slice(&0u16.to_le_bytes()); // 변경 추적 병합
        rec(&mut self.out, TAG_PARA_HEADER, level, &h);
        if nchars > 1 {
            let mut t = Vec::with_capacity(p.units.len() * 2 + 2);
            for u in &p.units {
                t.extend_from_slice(&u.to_le_bytes());
            }
            t.extend_from_slice(&13u16.to_le_bytes());
            rec(&mut self.out, TAG_PARA_TEXT, level + 1, &t);
        }
        let mut cs = Vec::with_capacity(p.runs.len() * 8);
        for (pos, id) in &p.runs {
            cs.extend_from_slice(&pos.to_le_bytes());
            cs.extend_from_slice(&id.to_le_bytes());
        }
        rec(&mut self.out, TAG_PARA_CHAR_SHAPE, level + 1, &cs);
        if !guesses.is_empty() {
            let mut seg = Vec::with_capacity(36 * guesses.len());
            let mut y = 0i32;
            for g in &guesses {
                for v in [g.start as i32, y, g.height, g.height, g.baseline, 600, 0, seg_width] {
                    seg.extend_from_slice(&v.to_le_bytes());
                }
                // 첫·끝 세그먼트 + 「구현 편의」 비트(31): 한글은 무시하고, rhwp 는 합성 줄로 보아 쪽 나눔 신호로 쓰지 않는다
                seg.extend_from_slice(&0x8006_0000u32.to_le_bytes());
                y += g.height + 600;
            }
            rec(&mut self.out, TAG_PARA_LINE_SEG, level + 1, &seg);
        }
        for c in &p.ctrls {
            self.ctrl(c, level + 1);
        }
    }

    fn ctrl(&mut self, c: &Ctrl, level: u16) {
        match c {
            Ctrl::Raw(recs) => {
                for (tag, lv, d) in recs {
                    rec(&mut self.out, *tag, *lv, d);
                }
            }
            Ctrl::Equation { script, width, height, base, color, comment } => {
                // 한글 견본(eq-01.hwp): 글자처럼 취급·문단 기준·번호 종류 수식(0x0C2A2311), 바깥 여백 좌우 56
                let inst = self.next_inst();
                let z = self.z;
                self.z += 1;
                rec(&mut self.out, TAG_CTRL_HEADER, level, &common_obj(ctrl_id(b"eqed"), 0x0C2A_2311, (*width, *height), z, [56, 56, 0, 0], inst, comment));
                let mut d = Vec::new();
                d.extend_from_slice(&0u32.to_le_bytes()); // 속성(수식 범위 = 글자)
                utf16_string(&mut d, script);
                d.extend_from_slice(&base.to_le_bytes()); // 글자 크기
                d.extend_from_slice(&color.to_le_bytes());
                d.extend_from_slice(&85i16.to_le_bytes()); // 기준선(rhwp #5896 과 같은 85)
                d.extend_from_slice(&0u16.to_le_bytes()); // 스펙에 없는 칸(hwplib·rhwp 와 같다)
                utf16_string(&mut d, "Equation Version 60");
                rec(&mut self.out, TAG_EQEDIT, level + 1, &d);
            }
            Ctrl::Picture { bin, width, height, nat_w, nat_h, comment } => {
                // 한글 견본(rhwp hwp_save_guide 4.3 「글자처럼」 그림): 0x040A6311 — 글자처럼·문단 기준·번호 종류 그림
                let inst = self.next_inst();
                let z = self.z;
                self.z += 1;
                rec(&mut self.out, TAG_CTRL_HEADER, level, &common_obj(ctrl_id(b"gso "), 0x040A_6311, (*width, *height), z, [0, 0, 0, 0], inst, comment));
                let (w, h) = (*width, *height);
                let mut s = Vec::with_capacity(196);
                let pic = ctrl_id(b"$pic");
                s.extend_from_slice(&pic.to_le_bytes());
                s.extend_from_slice(&pic.to_le_bytes()); // 맨 위 개체는 ID 두 번
                s.extend_from_slice(&0i32.to_le_bytes()); // x
                s.extend_from_slice(&0i32.to_le_bytes()); // y
                s.extend_from_slice(&0u16.to_le_bytes()); // 묶음 수준
                s.extend_from_slice(&1u16.to_le_bytes()); // 판
                // 처음 크기 = 지금 크기(배율 행렬은 단위 — 크기를 두 자리에 겹쳐 적지 않는다)
                for v in [w, h, w, h] {
                    s.extend_from_slice(&v.to_le_bytes());
                }
                s.extend_from_slice(&0u32.to_le_bytes()); // 뒤집기
                s.extend_from_slice(&0i16.to_le_bytes()); // 회전각
                s.extend_from_slice(&((w / 2) as i32).to_le_bytes());
                s.extend_from_slice(&((h / 2) as i32).to_le_bytes());
                s.extend_from_slice(&1u16.to_le_bytes()); // 행렬 묶음 수
                for _ in 0..3 {
                    for v in [1.0f64, 0.0, 0.0, 0.0, 1.0, 0.0] {
                        s.extend_from_slice(&v.to_le_bytes());
                    }
                }
                rec(&mut self.out, TAG_SHAPE_COMPONENT, level + 1, &s);
                let mut p = Vec::with_capacity(82);
                p.extend_from_slice(&0u32.to_le_bytes()); // 테두리 색
                p.extend_from_slice(&42i32.to_le_bytes()); // 테두리 굵기(한글 기본)
                p.extend_from_slice(&0xC000_0001u32.to_le_bytes()); // 테두리 속성(한글 기본)
                for (x, y) in [(0u32, 0u32), (w, 0), (w, h), (0, h)] {
                    p.extend_from_slice(&x.to_le_bytes());
                    p.extend_from_slice(&y.to_le_bytes());
                }
                for v in [0u32, 0, *nat_w, *nat_h] {
                    p.extend_from_slice(&v.to_le_bytes()); // 자르기(원본 크기 전체)
                }
                p.extend_from_slice(&[0u8; 8]); // 안쪽 여백
                p.extend_from_slice(&[0, 0, 0]); // 밝기·명암·효과(그대로)
                p.extend_from_slice(&bin.to_le_bytes());
                p.push(0); // 테두리 투명도
                p.extend_from_slice(&inst.to_le_bytes());
                p.extend_from_slice(&0u32.to_le_bytes());
                // 원본 그림 크기(HWPX `imgDim`)·투명도 — 원본 엔진(rhwp `serialize_picture_data`)이 붙이는 9바이트
                p.extend_from_slice(&nat_w.to_le_bytes());
                p.extend_from_slice(&nat_h.to_le_bytes());
                p.push(0);
                rec(&mut self.out, TAG_SHAPE_PICTURE, level + 2, &p);
            }
            Ctrl::Table(t) => self.table(t, level),
        }
    }

    fn table(&mut self, t: &Table, level: u16) {
        let inst = self.next_inst();
        let height = u32::from(t.rows) * ROW_HEIGHT;
        // 한글 견본(table-001.hwp) 0x082A2211 에서 「글자처럼」만 끈 값 — 쪽을 넘는 표가 쪽마다 나뉜다(`.hwpx` 의 treatAsChar="0" 과 같다). 문단 기준·위아래 배치·번호 종류 표, 바깥 여백 141(0.5mm)
        rec(&mut self.out, TAG_CTRL_HEADER, level, &common_obj(ctrl_id(b"tbl "), 0x082A_2210, (t.width, height), 0, [141, 141, 141, 141], inst, ""));
        let mut d = Vec::new();
        d.extend_from_slice(&0x0400_0006u32.to_le_bytes()); // 쪽 경계에서 칸 단위로 나눔 + 제목 줄 반복
        d.extend_from_slice(&t.rows.to_le_bytes());
        d.extend_from_slice(&t.cols.to_le_bytes());
        d.extend_from_slice(&0u16.to_le_bytes()); // 칸 간격
        for m in CELL_PAD {
            d.extend_from_slice(&m.to_le_bytes());
        }
        for _ in 0..t.rows {
            d.extend_from_slice(&t.cols.to_le_bytes()); // 줄마다 칸 수
        }
        d.extend_from_slice(&BORDER_REF.to_le_bytes());
        d.extend_from_slice(&0u16.to_le_bytes()); // 영역 속성 수
        rec(&mut self.out, TAG_TABLE, level + 1, &d);
        for c in &t.cells {
            let mut l = Vec::with_capacity(47);
            l.extend_from_slice(&1u16.to_le_bytes()); // 문단 수
            l.extend_from_slice(&0x0020_0000u32.to_le_bytes()); // 세로 가운데(rhwp 정오표 3)
            l.extend_from_slice(&(if c.header { 4u16 } else { 0 }).to_le_bytes()); // 셀 확장 속성: 제목 칸(정오표 10)
            for v in [c.col, c.row, 1, 1] {
                l.extend_from_slice(&v.to_le_bytes());
            }
            l.extend_from_slice(&c.width.to_le_bytes());
            l.extend_from_slice(&ROW_HEIGHT.to_le_bytes());
            for m in CELL_PAD {
                l.extend_from_slice(&m.to_le_bytes());
            }
            l.extend_from_slice(&BORDER_REF.to_le_bytes());
            l.extend_from_slice(&c.width.to_le_bytes()); // 글 폭(한글 견본과 같이 칸 폭)
            l.extend_from_slice(&[0u8; 9]);
            rec(&mut self.out, TAG_LIST_HEADER, level + 1, &l);
            let inner = c.width as i32 - i32::from(CELL_PAD[0]) - i32::from(CELL_PAD[1]);
            self.para(&c.para, level + 1, true, inner.max(0));
        }
    }
}

/// 칸 테두리 번호(1부터) — 틀의 테두리 둘 뒤에 덧붙인 셋째. [`render_in`] 이 틀의 개수로 확인한다.
const BORDER_REF: u16 = 3;

// ───────────────────────── 틀 · 묶기 ─────────────────────────

fn deflate(data: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(data)?;
    e.finish()
}

fn inflate(raw: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    flate2::read::DeflateDecoder::new(raw).read_to_end(&mut out)?;
    Ok(out)
}

fn bad(msg: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, msg.to_string())
}

/// 요약 정보(`\x05HwpSummaryInformation`): 표준 OLE 속성 묶음, 한컴 FMTID, 글은 VT_LPWSTR — 원본 엔진(rhwp 패치 0003
/// `summary_info.rs`)과 같은 꼴. 제목만 넣는다(틀의 요약 정보에 든 작성자·날짜는 담지 않는다).
fn summary_stream(title: &str) -> Vec<u8> {
    const FMTID: [u8; 16] = [0x60, 0xb6, 0xa2, 0x9f, 0x61, 0x10, 0xd4, 0x11, 0xb4, 0xc6, 0x00, 0x60, 0x97, 0xc0, 0x9d, 0x8c];
    let lpwstr = |text: &str| {
        let mut v = 31u32.to_le_bytes().to_vec();
        let u: Vec<u16> = text.encode_utf16().collect();
        v.extend_from_slice(&((u.len() + 1) as u32).to_le_bytes());
        for x in u {
            v.extend_from_slice(&x.to_le_bytes());
        }
        v.extend_from_slice(&[0, 0]);
        while !v.len().is_multiple_of(4) {
            v.push(0);
        }
        v
    };
    let props: [(u32, &str); 6] = [(2, title), (3, ""), (4, ""), (5, ""), (6, ""), (8, "")];
    let head = 8 + 8 * props.len();
    let (mut pairs, mut values) = (Vec::new(), Vec::new());
    for (pid, text) in props {
        pairs.extend_from_slice(&pid.to_le_bytes());
        pairs.extend_from_slice(&((head + values.len()) as u32).to_le_bytes());
        values.extend(lpwstr(text));
    }
    let mut out = Vec::new();
    out.extend_from_slice(&0xFFFEu16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0x0002_0602u32.to_le_bytes());
    out.extend_from_slice(&FMTID);
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&FMTID);
    out.extend_from_slice(&48u32.to_le_bytes());
    out.extend_from_slice(&((head + values.len()) as u32).to_le_bytes());
    out.extend_from_slice(&(props.len() as u32).to_le_bytes());
    out.extend(pairs);
    out.extend(values);
    out
}

/// 마크다운 → .hwp 바이트(그림 기준 폴더 없음 — 그림은 글로).
pub fn render(md: &str, title: &str) -> std::io::Result<HwpxResult> {
    render_in(md, title, None)
}

/// 마크다운 → .hwp(HWP 5.0) 바이트. `doc_dir` 안의 로컬 그림은 그림 개체로 담는다(`.hwpx` 와 같은 규칙).
pub fn render_in(md: &str, title: &str, doc_dir: Option<&std::path::Path>) -> std::io::Result<HwpxResult> {
    // 틀 읽기
    let mut tpl = cfb::CompoundFile::open(Cursor::new(TEMPLATE))?;
    let mut read = |path: &str| -> std::io::Result<Vec<u8>> {
        let mut b = Vec::new();
        tpl.open_stream(path)?.read_to_end(&mut b)?;
        Ok(b)
    };
    let header = read("/FileHeader")?;
    let compressed = header.get(36).is_some_and(|b| b & 1 != 0);
    let unpack = |raw: Vec<u8>| if compressed { inflate(&raw) } else { Ok(raw) };
    let info = records(&unpack(read("/DocInfo")?)?);
    let section = records(&unpack(read("/BodyText/Section0")?)?);
    let keep: Vec<(String, Vec<u8>)> = {
        let names: Vec<String> = tpl.walk().filter(|e| e.is_stream()).map(|e| e.path().to_string_lossy().replace('\\', "/")).collect();
        let mut v = Vec::new();
        for n in names {
            if matches!(n.as_str(), "/FileHeader" | "/DocInfo" | "/BodyText/Section0" | "/PrvText") || n.ends_with("HwpSummaryInformation") {
                continue;
            }
            let mut b = Vec::new();
            tpl.open_stream(&n)?.read_to_end(&mut b)?;
            v.push((n, b));
        }
        v
    };
    let ids = info.iter().find(|r| r.0 == TAG_ID_MAPPINGS).ok_or_else(|| bad("template: no ID_MAPPINGS"))?;
    let count = |i: usize| ids.2.get(i * 4..i * 4 + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    if count(0) != 0 || count(8) + 1 != usize::from(BORDER_REF) {
        return Err(bad("template: unexpected counts"));
    }
    let char_proto = info.iter().find(|r| r.0 == TAG_CHAR_SHAPE).map(|r| r.2.clone()).ok_or_else(|| bad("template: no CHAR_SHAPE"))?;
    let para_proto = info.iter().find(|r| r.0 == TAG_PARA_SHAPE).map(|r| r.2.clone()).ok_or_else(|| bad("template: no PARA_SHAPE"))?;
    // 첫 문단: 구역·단 정의 조종 글자(앞 16 단위)·레코드
    let first_head = section.first().filter(|r| r.0 == TAG_PARA_HEADER).ok_or_else(|| bad("template: no first paragraph"))?;
    let lead_units: Vec<u16> = section
        .iter()
        .find(|r| r.0 == TAG_PARA_TEXT)
        .map(|r| r.2.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take(16).collect())
        .unwrap_or_default();
    let lead_ctrls: Vec<(u16, u16, Vec<u8>)> = section.iter().skip(1).filter(|r| !matches!(r.0, TAG_PARA_TEXT | TAG_PARA_CHAR_SHAPE | TAG_PARA_LINE_SEG)).cloned().collect();
    if lead_units.len() != 16 || lead_ctrls.iter().any(|r| r.0 == TAG_PARA_HEADER) {
        return Err(bad("template: unexpected first paragraph"));
    }

    // 본문 짓기
    let root = ast::parse(md);
    let title = if title.trim().is_empty() { ast::document_title(&root, "") } else { title.to_string() };
    let mut w = Writer {
        base_chars: count(9),
        base_paras: count(13),
        char_proto,
        para_proto,
        chars: Vec::new(),
        char_ids: HashMap::new(),
        para_styles: Vec::new(),
        para_ids: HashMap::new(),
        paras: Vec::new(),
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
    if w.paras.is_empty() {
        let shape = w.para_id(&ParaStyle::body());
        let cs = w.char_id(&CharStyle::body());
        let mut p = Para::new(shape, 0);
        p.runs.push((0, cs));
        w.paras.push(p);
    }
    // 표로 끝나면 빈 문단 하나(한글이 표 뒤 캐럿 자리로 짓는 꼴 — rhwp hwp_save_guide 4.2)
    if w.paras.last().is_some_and(|p| p.ctrls.iter().any(|c| matches!(c, Ctrl::Table(_)))) {
        let shape = w.para_id(&ParaStyle::body());
        let cs = w.char_id(&CharStyle::body());
        let mut p = Para::new(shape, 0);
        p.runs.push((0, cs));
        w.paras.push(p);
    }
    // 첫 문단 앞에 구역·단 정의(글 자리 16 단위, 글자 모양 자리를 그만큼 민다)
    {
        let first = &mut w.paras[0];
        first.brk = first_head.2.get(11).copied().unwrap_or(0);
        let mut units = lead_units;
        units.extend_from_slice(&first.units);
        first.units = units;
        let mut runs = vec![(0u32, first.runs.first().map_or(0, |r| r.1))];
        runs.extend(first.runs.iter().skip(1).map(|(p, id)| (p + 16, *id)));
        first.runs = runs;
        first.ctrls.insert(0, Ctrl::Raw(lead_ctrls));
    }

    // DocInfo
    let mut doc_info = Vec::new();
    let last_of = |t: u16| info.iter().rposition(|r| r.0 == t);
    let (last_bf, last_cs, last_ps) = (last_of(TAG_BORDER_FILL), last_of(TAG_CHAR_SHAPE), last_of(TAG_PARA_SHAPE));
    for (idx, (tag, level, data)) in info.iter().enumerate() {
        if *tag == TAG_ID_MAPPINGS {
            let mut d = data.clone();
            let mut set = |i: usize, v: usize| {
                if let Some(b) = d.get_mut(i * 4..i * 4 + 4) {
                    b.copy_from_slice(&(v as u32).to_le_bytes());
                }
            };
            set(0, w.bins.len());
            set(8, count(8) + 1);
            set(9, count(9) + w.chars.len());
            set(13, count(13) + w.para_styles.len());
            rec(&mut doc_info, *tag, *level, &d);
            for (i, b) in w.bins.iter().enumerate() {
                let mut bd = 1u16.to_le_bytes().to_vec(); // 담음(embedding), 압축은 문서 설정을 따름
                bd.extend_from_slice(&((i + 1) as u16).to_le_bytes());
                utf16_string(&mut bd, b.ext);
                rec(&mut doc_info, TAG_BIN_DATA, level + 1, &bd);
            }
            continue;
        }
        rec(&mut doc_info, *tag, *level, data);
        if Some(idx) == last_bf {
            rec(&mut doc_info, TAG_BORDER_FILL, *level, &CELL_BORDER);
        } else if Some(idx) == last_cs {
            for s in &w.chars {
                rec(&mut doc_info, TAG_CHAR_SHAPE, *level, &w.char_shape_bytes(s));
            }
        } else if Some(idx) == last_ps {
            for s in &w.para_styles {
                rec(&mut doc_info, TAG_PARA_SHAPE, *level, &w.para_shape_bytes(s));
            }
        }
    }

    // BodyText/Section0
    let paras = std::mem::take(&mut w.paras);
    let mut heights: HashMap<u32, u32> = (0..w.base_chars as u32).map(|i| (i, 1000)).collect();
    heights.extend(w.chars.iter().enumerate().map(|(i, c)| ((w.base_chars + i) as u32, c.height)));
    let lefts: HashMap<usize, i32> = w.para_styles.iter().enumerate().map(|(i, s)| (w.base_paras + i, s.left)).collect();
    let mut body = Body { out: Vec::new(), inst: 0x7C00_0000, z: 0, heights, lefts };
    body.paras(&paras, 0, TEXT_WIDTH);

    // 미리 보기 글(한글처럼 문단을 줄 바꿈으로)
    let mut prv: Vec<u16> = Vec::new();
    for p in &paras {
        let mut i = 0;
        while i < p.units.len() && prv.len() < 1024 {
            let c = p.units[i];
            if c < 32 {
                i += 8;
                continue;
            }
            prv.push(c);
            i += 1;
        }
        prv.extend([13u16, 10]);
        if prv.len() >= 1024 {
            break;
        }
    }
    prv.truncate(1024);

    // CFB(v3, 512바이트 섹터 — 한글이 쓰는 판)
    let mut cf = cfb::CompoundFile::create_with_version(cfb::Version::V3, Cursor::new(Vec::new()))?;
    let put = |cf: &mut cfb::CompoundFile<Cursor<Vec<u8>>>, path: &str, data: &[u8]| -> std::io::Result<()> {
        if let Some(parent) = std::path::Path::new(path).parent() {
            let p = parent.to_string_lossy().replace('\\', "/");
            if p != "/" && !p.is_empty() && !cf.is_storage(&p) {
                cf.create_storage_all(&p)?;
            }
        }
        cf.create_stream(path)?.write_all(data)
    };
    let pack = |d: &[u8]| if compressed { deflate(d) } else { Ok(d.to_vec()) };
    put(&mut cf, "/FileHeader", &header)?;
    put(&mut cf, "/DocInfo", &pack(&doc_info)?)?;
    put(&mut cf, "/BodyText/Section0", &pack(&body.out)?)?;
    put(&mut cf, "/\u{5}HwpSummaryInformation", &summary_stream(&title))?;
    put(&mut cf, "/PrvText", &prv.iter().flat_map(|u| u.to_le_bytes()).collect::<Vec<u8>>())?;
    for (i, b) in w.bins.iter().enumerate() {
        put(&mut cf, &format!("/BinData/BIN{:04X}.{}", i + 1, b.ext), &pack(&b.bytes)?)?;
    }
    for (n, b) in &keep {
        put(&mut cf, n, b)?;
    }
    cf.flush()?;
    let bytes = cf.into_inner().into_inner();
    Ok(HwpxResult { bytes, images_as_text: w.images, pictures: w.bins.len(), equations: w.equations, math_as_text: w.math_as_text })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc_import;

    fn tiny_png(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut e = png::Encoder::new(&mut out, w, h);
            e.set_color(png::ColorType::Rgb);
            let mut wr = e.write_header().unwrap();
            wr.write_image_data(&vec![200u8; (w * h * 3) as usize]).unwrap();
        }
        out
    }

    /// 우리 들여오기로 다시 읽은 마크다운.
    fn back(bytes: &[u8]) -> String {
        let (kind, d) = doc_import::to_markdown(bytes, None, "").unwrap();
        assert_eq!(kind, doc_import::DocKind::Hwp);
        d.markdown
    }

    fn streams(bytes: &[u8]) -> HashMap<String, Vec<u8>> {
        let mut cf = cfb::CompoundFile::open(Cursor::new(bytes)).unwrap();
        let names: Vec<String> = cf.walk().filter(|e| e.is_stream()).map(|e| e.path().to_string_lossy().replace('\\', "/")).collect();
        names
            .into_iter()
            .map(|n| {
                let mut b = Vec::new();
                cf.open_stream(&n).unwrap().read_to_end(&mut b).unwrap();
                (n, b)
            })
            .collect()
    }

    #[test]
    fn template_layout_is_kept() {
        let r = render("본문", "제목").unwrap();
        let s = streams(&r.bytes);
        for n in ["/FileHeader", "/DocInfo", "/BodyText/Section0", "/PrvText", "/PrvImage", "/DocOptions/_LinkDoc", "/Scripts/DefaultJScript", "/Scripts/JScriptVersion"] {
            assert!(s.contains_key(n), "{n}");
        }
        assert!(s.keys().any(|k| k.ends_with("HwpSummaryInformation")));
        assert!(s["/FileHeader"].starts_with(b"HWP Document File"));
        // 틀의 작성자 이름은 담지 않는다
        let sum = s.iter().find(|(k, _)| k.ends_with("HwpSummaryInformation")).unwrap().1;
        let text = String::from_utf16_lossy(&sum.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>());
        assert!(!text.contains("cabso") && text.contains("제목"));
        // 첫 문단은 구역·단 정의를 품는다
        let sec = records(&inflate(&s["/BodyText/Section0"]).unwrap());
        assert_eq!(sec[0].0, TAG_PARA_HEADER);
        let ctrls: Vec<&[u8]> = sec.iter().filter(|r| r.0 == TAG_CTRL_HEADER).map(|r| &r.2[..4]).collect();
        assert_eq!(ctrls, [b"dces".as_slice(), b"dloc".as_slice()]);
        // 마지막(유일한) 문단은 글 수 최상위 비트
        assert_ne!(u32::from_le_bytes(sec[0].2[..4].try_into().unwrap()) & 0x8000_0000, 0);
        assert_eq!(back(&r.bytes), "본문\n");
    }

    #[test]
    fn headings_paragraphs_lists_and_tables_round_trip() {
        let md = "# 큰 제목\n\n본문 **굵게** 와 *기울임*.\n\n## 작은 제목\n\n- 하나\n- 둘\n\n1. 첫째\n2. 둘째\n\n| 이름 | 수량 |\n|:--|--:|\n| 사과 | 3 |\n| 배 | 12 |\n\n> 인용\n\n```\ncode  line\n```\n";
        let r = render(md, "").unwrap();
        assert_eq!(
            back(&r.bytes),
            "# 큰 제목\n\n본문 굵게 와 기울임.\n\n## 작은 제목\n\n• 하나\n\n• 둘\n\n\\1. 첫째\n\n\\2. 둘째\n\n| 이름 | 수량 |\n| --- | --- |\n| 사과 | 3 |\n| 배 | 12 |\n\n인용\n\ncode  line\n"
        );
        // DocInfo: 늘린 개수와 실제 레코드 수가 맞는다
        let s = streams(&r.bytes);
        let info = records(&inflate(&s["/DocInfo"]).unwrap());
        let ids = &info.iter().find(|r| r.0 == TAG_ID_MAPPINGS).unwrap().2;
        let n = |i: usize| u32::from_le_bytes(ids[i * 4..i * 4 + 4].try_into().unwrap()) as usize;
        assert_eq!(n(8), info.iter().filter(|r| r.0 == TAG_BORDER_FILL).count());
        assert_eq!(n(9), info.iter().filter(|r| r.0 == TAG_CHAR_SHAPE).count());
        assert_eq!(n(13), info.iter().filter(|r| r.0 == TAG_PARA_SHAPE).count());
        // 본문의 글자·문단 모양 번호는 모두 있는 것
        let sec = records(&inflate(&s["/BodyText/Section0"]).unwrap());
        for r in &sec {
            if r.0 == TAG_PARA_HEADER {
                assert!((u16::from_le_bytes([r.2[8], r.2[9]]) as usize) < n(13));
            }
            if r.0 == TAG_PARA_CHAR_SHAPE {
                for c in r.2.as_chunks::<8>().0 {
                    assert!((u32::from_le_bytes([c[4], c[5], c[6], c[7]]) as usize) < n(9));
                }
            }
        }
        // 굵은 글자 모양이 하나는 있다
        assert!(info.iter().filter(|r| r.0 == TAG_CHAR_SHAPE).any(|r| r.2[46] & 2 != 0));
    }

    #[test]
    fn equations_and_pictures_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.png"), tiny_png(4, 2)).unwrap();
        let md = "넓이는 $\\frac{a}{2}$ 이고 그림은 ![설명](a.png) 입니다\n\n$$x^2$$\n\n![없음](없는.png)\n";
        let r = render_in(md, "", Some(dir.path())).unwrap();
        assert_eq!((r.pictures, r.equations, r.images_as_text, r.math_as_text), (1, 2, 1, 0));
        let s = streams(&r.bytes);
        assert!(s.contains_key("/BinData/BIN0001.png"));
        let out = tempfile::tempdir().unwrap();
        let (_, d) = doc_import::to_markdown(&r.bytes, Some(out.path()), "a/").unwrap();
        assert_eq!(d.images, 1);
        // 수식은 우리 역변환기(hwpeqn_rev)가 묶음 괄호를 덧붙인 꼴로 돌아온다(뜻은 같다)
        assert_eq!(d.markdown, "넓이는 ${\\frac{{a}}{{2}}}$ 이고 그림은 ![](a/image1.png) 입니다\n\n$x^{{2}}$\n\n\\[그림: 없음\\]\n");
        assert_eq!(std::fs::read(out.path().join("image1.png")).unwrap(), tiny_png(4, 2));
    }

    #[test]
    fn empty_and_table_last_documents() {
        assert_eq!(back(&render("", "").unwrap().bytes), "");
        let r = render("| a |\n|---|\n| 1 |\n", "").unwrap();
        assert_eq!(back(&r.bytes), "| a |\n| --- |\n| 1 |\n");
        let sec = records(&inflate(&streams(&r.bytes)["/BodyText/Section0"]).unwrap());
        // 표 문단 + 표 뒤 빈 문단
        assert_eq!(sec.iter().filter(|r| r.0 == TAG_PARA_HEADER && r.1 == 0).count(), 2);
    }

    /// 손 확인용: `LUMI_HWP_OUT=<파일.hwp> LUMI_MD_IN=<파일.md> cargo test -p md-studio-export --lib hwp5_probe -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn hwp5_probe() {
        let (Some(input), Some(out)) = (std::env::var_os("LUMI_MD_IN"), std::env::var_os("LUMI_HWP_OUT")) else { return };
        let input = std::path::PathBuf::from(input);
        let md = std::fs::read_to_string(&input).unwrap();
        let r = render_in(&md, "", input.parent()).unwrap();
        std::fs::write(&out, &r.bytes).unwrap();
        println!("그림 {} 수식 {} 글로 남은 그림 {} 원문 수식 {}", r.pictures, r.equations, r.images_as_text, r.math_as_text);
    }
}
