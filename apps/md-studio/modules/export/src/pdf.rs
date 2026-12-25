//! PDF 내보내기 — 원본 「PDF 로 내보내기」(웹뷰 인쇄 → PDF)를 **웹뷰 없이** 다시 지었다.
//!
//! 구조: mdast → 직접 배치(줄 나눔·쪽 나눔) → 그림 목록(쪽마다 글·사각형·선·그림·링크) → `krilla` 로 PDF.
//! krilla(typst 팀, MIT/Apache)가 글꼴 부분 집합·CID·ToUnicode 를 맡아 **한글이 검색·복사되는 PDF** 가 나온다.
//!
//! 평가(README 에 같은 표): printpdf 는 HTML 배치를 위해 큰 레이아웃 엔진을 끌어오고, Typst 는 컴파일러 전체를
//! 싣는다(수십 MB). pdf-writer 직접은 CID 글꼴·부분 집합을 손으로 해야 한다. krilla 는 그 사이 — 글꼴·그림·링크만
//! 맡기고 배치는 우리가 한다.
//!
//! 배치 규칙(미리보기 모양을 따른다): A4, 여백 20mm, 본문 10.5pt·줄 높이 1.6, 제목 6단계, 코드 블록은 고정폭·옅은
//! 바탕, 인용은 왼쪽 막대·회색 글, 목록은 단계마다 들여 쓰고 기호(•·◦·번호·□/■), 표는 내용 폭에 비례한 칸·테두리,
//! 로컬 그림(문서 폴더 안 png·jpg·gif·webp)은 폭에 맞춰 줄이고, 링크는 파란 글 + PDF 링크 주석, 기울임은 기울인
//! 변환으로 흉내 낸다(기울임 글꼴을 따로 싣지 않는다). 쪽 아래 가운데에 `n / N`.
//!
//! 한계: 줄 나눔은 공백 기준(긴 낱말은 글자 단위로 자름), 커닝·합자 없이 너비를 잰다(그리기는 krilla 가 모양
//! 잡기를 한다 — 그래서 실제 폭이 잰 폭보다 조금 좁을 수는 있어도 넘지는 않는다), 표 행은 쪽을 넘어 나누지 않는다,
//! 원시 HTML 블록은 버린다.
//!
//! 수식(9차 G, 원본 `MdBakeHtmlMath`·`MdRenderMathPng`): 기본([`crate::math_bake::MathMode::Image`])은 RaTeX 로 조판해 **벡터 경로**
//! 로 그린다(문장 속 `$…$` 는 글줄 베이스라인에 맞추고 줄 높이를 넓힌다, `$$` 는 가운데 블록 — 폭을 넘으면 줄인다). 조판하지 못한
//! 수식과 [`MathMode::Tex`](crate::math_bake::MathMode::Tex)(설정 「내보내기 수식: 원문 TeX」)는 예전처럼 TeX 원문을 고정폭 기울임으로.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect, Size, Transform};
use krilla::paint::{Fill, Stroke};
use krilla::text::{Font, TextDirection};
use markdown::mdast::{AlignKind, Definition, Node};

use crate::ast;

/// 글꼴 파일 하나(모음 파일이면 몇 번째).
#[derive(Clone)]
pub struct FontFile {
    pub data: Arc<Vec<u8>>,
    pub index: u32,
}

/// 쓰는 글꼴 셋. 고정폭에 없는 글자(한글 등)는 본문 글꼴로 그린다.
#[derive(Clone)]
pub struct FontSet {
    pub regular: FontFile,
    pub bold: FontFile,
    pub mono: FontFile,
    /// 이모지 글꼴(있으면 — 본문 글꼴에 없는 글자를 여기서 찾는다, 2026-11-10: 이모지가 빈 상자로 나오던 것).
    pub emoji: Option<FontFile>,
}

/// 한글을 담은 본문 글꼴 후보(차례대로).
pub const SANS_FAMILIES: [&str; 7] =
    ["Malgun Gothic", "맑은 고딕", "Apple SD Gothic Neo", "Noto Sans CJK KR", "Noto Sans KR", "NanumGothic", "Nanum Gothic"];
/// 이모지 글꼴 후보(OS 마다 있는 것).
pub const EMOJI_FAMILIES: [&str; 4] = ["Segoe UI Emoji", "Apple Color Emoji", "Noto Color Emoji", "Segoe UI Symbol"];

/// 고정폭 후보(D2Coding 은 한글까지 담는다).
pub const MONO_FAMILIES: [&str; 5] = ["D2Coding", "D2Coding ligature", "Consolas", "Menlo", "DejaVu Sans Mono"];

impl FontSet {
    /// 시스템 글꼴에서 찾는다. 한글 본문 글꼴이 없으면 `None`.
    pub fn system() -> Option<Self> {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        Self::from_db(&db)
    }

    /// 시스템 글꼴 + 넘겨받은 글꼴 파일(앱이 번들한 D2Coding — 시스템에 없어도 고정폭 글의 한글 폭이 맞게, 2026-11-10).
    pub fn system_with(extra: &[&[u8]]) -> Option<Self> {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        for bytes in extra {
            db.load_font_data(bytes.to_vec());
        }
        Self::from_db(&db)
    }

    /// 글꼴 DB 에서 찾는다(시험은 파일 몇 개만 실은 DB 를 넘긴다).
    pub fn from_db(db: &fontdb::Database) -> Option<Self> {
        let find = |families: &[&str], weight: fontdb::Weight| -> Option<FontFile> {
            families.iter().find_map(|name| {
                let q = fontdb::Query { families: &[fontdb::Family::Name(name)], weight, ..fontdb::Query::default() };
                let id = db.query(&q)?;
                let (src, index) = db.face_source(id)?;
                let data = match src {
                    fontdb::Source::File(p) => std::fs::read(p).ok()?,
                    fontdb::Source::Binary(b) => b.as_ref().as_ref().to_vec(),
                    fontdb::Source::SharedFile(_, b) => b.as_ref().as_ref().to_vec(),
                };
                Some(FontFile { data: Arc::new(data), index })
            })
        };
        let regular = find(&SANS_FAMILIES, fontdb::Weight::NORMAL)?;
        let bold = find(&SANS_FAMILIES, fontdb::Weight::BOLD).unwrap_or_else(|| regular.clone());
        let mono = find(&MONO_FAMILIES, fontdb::Weight::NORMAL).unwrap_or_else(|| regular.clone());
        let emoji = find(&EMOJI_FAMILIES, fontdb::Weight::NORMAL);
        Some(Self { regular, bold, mono, emoji })
    }
}

/// PDF 설정.
#[derive(Clone, Debug)]
pub struct PdfOptions {
    /// 문서 제목(PDF 정보). 비면 문서에서 고른다.
    pub title: String,
    /// 상대 경로 그림을 찾을 문서 폴더.
    pub doc_dir: Option<PathBuf>,
    /// 쪽 크기(pt). 기본 A4.
    pub page_size: (f32, f32),
    /// 여백(pt).
    pub margin: f32,
    /// 본문 글자 크기(pt).
    pub body_size: f32,
    /// 쪽 아래 「n / 전체」 번호(원본 인쇄 설정 「제목과 쪽 번호」).
    pub page_numbers: bool,
    /// 쪽 위 머리말(문서 제목). 비면 그리지 않는다.
    pub header: String,
    /// 수식을 그림(벡터)으로 그릴지 원문 TeX 로 쓸지(9차 G).
    pub math: crate::math_bake::MathMode,
}

impl Default for PdfOptions {
    fn default() -> Self {
        Self {
            title: String::new(),
            doc_dir: None,
            page_size: (595.28, 841.89),
            margin: 56.7,
            body_size: 10.5,
            page_numbers: true,
            header: String::new(),
            math: crate::math_bake::MathMode::default(),
        }
    }
}

/// 실패.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdfError {
    /// 글꼴을 읽지 못했다.
    BadFont,
    /// krilla 가 PDF 를 짓지 못했다.
    Write(String),
}

/// 내보낸 결과.
pub struct PdfResult {
    pub bytes: Vec<u8>,
    pub pages: usize,
    /// 넣지 못한 그림(없음·폴더 밖·형식) 수.
    pub missing_images: usize,
    /// 그림(벡터)으로 그린 수식 수와 조판하지 못해 원문으로 쓴 수(9차 G).
    pub math_drawn: usize,
    pub math_failed: usize,
}

// ───────────────────────── 그림 목록 ─────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum FontId {
    Regular,
    Bold,
    Mono,
    /// 이모지 글꼴(본문 글꼴에 없는 글자).
    Emoji,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Color(u8, u8, u8);

const BLACK: Color = Color(0x1f, 0x1f, 0x1f);
const GRAY: Color = Color(0x55, 0x55, 0x55);
const LINK: Color = Color(0x1a, 0x6f, 0xc4);
const RULE: Color = Color(0xc8, 0xc8, 0xc8);
const CODE_BG: Color = Color(0xf5, 0xf5, 0xf5);
const TH_BG: Color = Color(0xf2, 0xf2, 0xf2);
/// 형광펜 바탕(내보낸 HTML 의 `mark` 와 같은 색).
const MARK_BG: Color = Color(0xff, 0xf3, 0xa3);

enum Item {
    Text { x: f32, y: f32, font: FontId, size: f32, color: Color, italic: bool, text: String },
    Rect { x: f32, y: f32, w: f32, h: f32, color: Color },
    Line { x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: Color },
    Image { x: f32, y: f32, w: f32, h: f32, image: usize },
    Link { x: f32, y: f32, w: f32, h: f32, url: String },
    /// 조판한 수식(왼쪽 위 `x`·`y`, 배율 `scale`).
    Math { x: f32, y: f32, scale: f32, math: usize },
}

/// 글줄 안 수식 자리(조판한 수식 번호·크기, pt).
#[derive(Clone, Copy, Debug, PartialEq)]
struct MathSlot {
    idx: usize,
    w: f32,
    /// 베이스라인 위·아래.
    asc: f32,
    desc: f32,
}

// ───────────────────────── 글자 폭 ─────────────────────────

struct Measurer {
    fonts: FontSet,
    cache: HashMap<(FontId, char), Option<f32>>,
}

impl Measurer {
    fn file(&self, f: FontId) -> &FontFile {
        match f {
            FontId::Regular => &self.fonts.regular,
            FontId::Bold => &self.fonts.bold,
            FontId::Mono => &self.fonts.mono,
            FontId::Emoji => self.fonts.emoji.as_ref().unwrap_or(&self.fonts.regular),
        }
    }

    /// 1pt 크기에서의 너비. 글꼴에 글자가 없으면 `None`.
    fn advance(&mut self, f: FontId, c: char) -> Option<f32> {
        if let Some(v) = self.cache.get(&(f, c)) {
            return *v;
        }
        let file = self.file(f).clone();
        let v = ttf_parser::Face::parse(&file.data, file.index).ok().and_then(|face| {
            let gid = face.glyph_index(c)?;
            let adv = face.glyph_hor_advance(gid)? as f32;
            Some(adv / face.units_per_em() as f32)
        });
        self.cache.insert((f, c), v);
        v
    }

    /// 글꼴의 타고난 줄 높이(위 + 아래, 글자 크기의 배수 — 1~1.5 로 자른다). 괘선 문자는 이 높이를 꽉 채운다.
    fn natural_line(&self, f: FontId) -> f32 {
        let file = self.file(f);
        ttf_parser::Face::parse(&file.data, file.index)
            .ok()
            .map(|face| (f32::from(face.ascender()) - f32::from(face.descender())) / f32::from(face.units_per_em()))
            .filter(|r| r.is_finite())
            .map_or(1.2, |r| r.clamp(1.0, 1.5))
    }

    /// 이 글자를 그릴 글꼴(없으면 본문 글꼴로 물러선다).
    fn font_for(&mut self, f: FontId, c: char) -> FontId {
        if c.is_whitespace() || self.advance(f, c).is_some() {
            return f;
        }
        if f != FontId::Regular && self.advance(FontId::Regular, c).is_some() {
            return FontId::Regular;
        }
        if self.fonts.emoji.is_some() && self.advance(FontId::Emoji, c).is_some() {
            return FontId::Emoji;
        }
        f
    }

    fn width(&mut self, f: FontId, size: f32, text: &str) -> f32 {
        text.chars()
            .map(|c| {
                let f2 = self.font_for(f, c);
                self.advance(f2, c).unwrap_or(0.5) * size
            })
            .sum()
    }

    fn has(&mut self, f: FontId, c: char) -> bool {
        self.advance(f, c).is_some()
    }
}

// ───────────────────────── 줄 나눔 ─────────────────────────

#[derive(Clone, Debug, PartialEq)]
struct Style {
    font: FontId,
    size: f32,
    color: Color,
    italic: bool,
    underline: bool,
    strike: bool,
    code_bg: bool,
    /// 형광펜 바탕(`==글==`·`<mark>`).
    mark: bool,
    link: Option<String>,
    /// 이 조각이 조판한 문장 속 수식이면 그 자리(글 대신 그린다).
    math: Option<MathSlot>,
}

impl Style {
    fn body(size: f32) -> Self {
        Self { font: FontId::Regular, size, color: BLACK, italic: false, underline: false, strike: false, code_bg: false, mark: false, link: None, math: None }
    }
}

/// 글 조각(`text == "\n"` 이면 강제 줄바꿈).
#[derive(Clone, Debug)]
struct Span {
    text: String,
    style: Style,
}

#[derive(Clone, Debug)]
struct Atom {
    text: String,
    style: Style,
    width: f32,
    space: bool,
}

#[derive(Clone, Debug, Default)]
struct WrappedLine {
    atoms: Vec<Atom>,
    width: f32,
    height: f32,
    max_size: f32,
}

/// 줄 하나를 쪼갤 수 있는 글자인가(한자·가나는 글자마다 끊는다; 한글은 낱말 단위).
fn breakable_char(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF)
}

fn atoms(spans: &[Span], m: &mut Measurer) -> Vec<Atom> {
    let mut out = Vec::new();
    for s in spans {
        if let Some(m) = s.style.math {
            // 조판한 문장 속 수식은 쪼개지 않는 한 덩어리
            out.push(Atom { text: s.text.clone(), style: s.style.clone(), width: m.w, space: false });
            continue;
        }
        if s.text == "\n" {
            out.push(Atom { text: "\n".into(), style: s.style.clone(), width: 0.0, space: false });
            continue;
        }
        let mut word = String::new();
        let flush = |word: &mut String, out: &mut Vec<Atom>, m: &mut Measurer| {
            if !word.is_empty() {
                let w = m.width(s.style.font, s.style.size, word);
                out.push(Atom { text: std::mem::take(word), style: s.style.clone(), width: w, space: false });
            }
        };
        for c in s.text.chars() {
            if c == ' ' || c == '\t' || c == '\n' {
                flush(&mut word, &mut out, m);
                let w = m.width(s.style.font, s.style.size, " ");
                out.push(Atom { text: " ".into(), style: s.style.clone(), width: w, space: true });
            } else if breakable_char(c) {
                flush(&mut word, &mut out, m);
                word.push(c);
                flush(&mut word, &mut out, m);
            } else {
                word.push(c);
            }
        }
        flush(&mut word, &mut out, m);
    }
    out
}

fn line_height(size: f32, factor: f32) -> f32 {
    size * factor
}

fn wrap(spans: &[Span], max_w: f32, factor: f32, m: &mut Measurer) -> Vec<WrappedLine> {
    let mut lines = Vec::new();
    let mut cur = WrappedLine::default();
    let finish = |cur: &mut WrappedLine, lines: &mut Vec<WrappedLine>| {
        while cur.atoms.last().is_some_and(|a| a.space) {
            let a = cur.atoms.pop().unwrap();
            cur.width -= a.width;
        }
        if cur.max_size == 0.0 {
            cur.max_size = spans.first().map(|s| s.style.size).unwrap_or(10.0);
        }
        cur.height = line_height(cur.max_size, factor);
        // 문장 속 수식이 글줄보다 크면 줄을 넓힌다(베이스라인이 줄 가운데 + 0.35 글자 크기에 오므로 위·아래를 따로 잰다)
        let lift = cur.max_size * 0.35;
        for a in &cur.atoms {
            if let Some(m) = a.style.math {
                cur.height = cur.height.max(2.0 * (m.asc - lift) + 2.0).max(2.0 * (m.desc + lift) + 2.0);
            }
        }
        lines.push(std::mem::take(cur));
    };
    for a in atoms(spans, m) {
        if a.text == "\n" {
            cur.max_size = cur.max_size.max(a.style.size);
            finish(&mut cur, &mut lines);
            continue;
        }
        if a.space && cur.atoms.is_empty() {
            continue;
        }
        if cur.width + a.width > max_w && !cur.atoms.is_empty() && !a.space {
            finish(&mut cur, &mut lines);
        }
        if a.width > max_w && !a.space && a.style.math.is_none() {
            // 한 낱말이 줄보다 길다 — 글자 단위로 자른다
            let mut piece = String::new();
            let mut pw = 0.0;
            for c in a.text.chars() {
                let cw = m.width(a.style.font, a.style.size, &c.to_string());
                if pw + cw > max_w && !piece.is_empty() {
                    cur.max_size = cur.max_size.max(a.style.size);
                    cur.atoms.push(Atom { text: std::mem::take(&mut piece), style: a.style.clone(), width: pw, space: false });
                    cur.width += pw;
                    finish(&mut cur, &mut lines);
                    pw = 0.0;
                }
                piece.push(c);
                pw += cw;
            }
            if !piece.is_empty() {
                cur.max_size = cur.max_size.max(a.style.size);
                cur.width += pw;
                cur.atoms.push(Atom { text: piece, style: a.style, width: pw, space: false });
            }
            continue;
        }
        cur.max_size = cur.max_size.max(a.style.size);
        cur.width += a.width;
        cur.atoms.push(a);
    }
    if !cur.atoms.is_empty() || lines.is_empty() {
        finish(&mut cur, &mut lines);
    }
    lines
}

// ───────────────────────── 배치 ─────────────────────────

struct Layout<'a> {
    m: &'a mut Measurer,
    opts: &'a PdfOptions,
    pages: Vec<Vec<Item>>,
    y: f32,
    top: f32,
    bottom: f32,
    left: f32,
    right: f32,
    /// 지금 걸린 인용 막대의 x 들.
    bars: Vec<f32>,
    defs: HashMap<String, Definition>,
    images: Vec<krilla::image::Image>,
    image_index: HashMap<PathBuf, usize>,
    missing_images: usize,
    /// 조판한 수식(같은 원문·크기는 한 번만).
    maths: Vec<md_studio_render::MathVector>,
    math_index: HashMap<(String, bool, u32), Option<usize>>,
    math_drawn: usize,
    math_failed: usize,
    /// 줄 하나도 두지 않은 새 쪽인가(빈 간격을 쪽 맨 위에 두지 않는다).
    fresh: bool,
}

impl<'a> Layout<'a> {
    fn page(&mut self) -> &mut Vec<Item> {
        if self.pages.is_empty() {
            self.pages.push(Vec::new());
        }
        self.pages.last_mut().unwrap()
    }

    fn new_page(&mut self) {
        self.pages.push(Vec::new());
        self.y = self.top;
        self.fresh = true;
    }

    fn gap(&mut self, pt: f32) {
        if !self.fresh {
            self.y += pt;
        }
    }

    /// 높이 `h` 자리를 잡는다(넘치면 새 쪽). 잡은 칸의 위쪽 y.
    fn reserve(&mut self, h: f32) -> f32 {
        if self.y + h > self.bottom && !self.fresh {
            self.new_page();
        }
        let top = self.y;
        self.y += h;
        self.fresh = false;
        // 인용 막대는 줄마다 그어 쪽을 넘어도 이어진다
        for bx in self.bars.clone() {
            self.page().push(Item::Rect { x: bx, y: top, w: 2.5, h, color: RULE });
        }
        top
    }

    fn width(&self) -> f32 {
        self.right - self.left
    }

    fn emit_line(&mut self, line: &WrappedLine, x0: f32, top: f32) {
        let baseline = top + line.height / 2.0 + line.max_size * 0.35;
        let mut x = x0;
        let mut i = 0;
        while i < line.atoms.len() {
            // 같은 모양이 이어지는 조각을 한 번에 그린다
            let style = line.atoms[i].style.clone();
            let mut text = String::new();
            let mut w = 0.0;
            while i < line.atoms.len() && line.atoms[i].style == style {
                text.push_str(&line.atoms[i].text);
                w += line.atoms[i].width;
                i += 1;
            }
            self.emit_run(&text, &style, x, baseline, w, top, line.height);
            x += w;
        }
    }

    /// 수식 하나를 조판한다(그림 모드가 아니거나 못 하면 `None` — 부르는 쪽이 원문을 쓴다). `size` 는 pt.
    fn math(&mut self, tex: &str, display: bool, size: f32) -> Option<usize> {
        if self.opts.math != crate::math_bake::MathMode::Image {
            return None;
        }
        let key = (tex.to_string(), display, size.to_bits());
        if let Some(v) = self.math_index.get(&key) {
            if v.is_some() {
                self.math_drawn += 1;
            } else {
                self.math_failed += 1;
            }
            return *v;
        }
        // 벡터라 단위는 아무래도 좋다 — 글자 크기를 pt 그대로 넘겨 좌표가 곧 pt 가 되게 한다
        let opts = md_studio_render::MathOptions { font_px: size, display, color: [BLACK.0, BLACK.1, BLACK.2], scale: 1.0 };
        let v = match md_studio_render::math_vector(tex, &opts) {
            Ok(v) if !v.paths.is_empty() => {
                self.maths.push(v);
                self.math_drawn += 1;
                Some(self.maths.len() - 1)
            }
            _ => {
                self.math_failed += 1;
                None
            }
        };
        self.math_index.insert(key, v);
        v
    }

    /// 블록 수식(`$$`) 그림: 가운데, 폭을 넘으면 줄인다. 그리지 못하면 `false`.
    fn math_block(&mut self, tex: &str) -> bool {
        let size = self.opts.body_size * 1.1;
        let Some(idx) = self.math(tex, true, size) else { return false };
        let (w, h) = (self.maths[idx].width, self.maths[idx].height);
        let scale = (self.width() / w.max(1.0)).min(1.0);
        self.gap(self.opts.body_size * 0.5);
        let top = self.reserve(h * scale + 4.0);
        let x = self.left + (self.width() - w * scale) / 2.0;
        self.page().push(Item::Math { x, y: top + 2.0, scale, math: idx });
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_run(&mut self, text: &str, style: &Style, x: f32, baseline: f32, w: f32, top: f32, lh: f32) {
        if let Some(m) = style.math {
            self.page().push(Item::Math { x, y: baseline - m.asc, scale: 1.0, math: m.idx });
            return;
        }
        if style.mark && !text.is_empty() {
            let h = style.size * 1.3;
            self.page().push(Item::Rect { x, y: baseline - style.size * 0.95, w, h, color: MARK_BG });
        }
        if style.code_bg && !text.trim().is_empty() {
            let h = style.size * 1.35;
            self.page().push(Item::Rect { x: x - 1.0, y: baseline - style.size * 0.95, w: w + 2.0, h, color: CODE_BG });
        }
        // 글꼴 대체 구간마다 나눠 그린다
        let mut seg = String::new();
        let mut seg_font = None;
        let mut sx = x;
        let flush = |this: &mut Self, seg: &mut String, font: Option<FontId>, sx: &mut f32| {
            if seg.is_empty() {
                return;
            }
            let f = font.unwrap_or(style.font);
            let segw = this.m.width(f, style.size, seg);
            if !seg.trim().is_empty() {
                this.page().push(Item::Text {
                    x: *sx,
                    y: baseline,
                    font: f,
                    size: style.size,
                    color: style.color,
                    italic: style.italic,
                    text: std::mem::take(seg),
                });
            } else {
                seg.clear();
            }
            *sx += segw;
        };
        for c in text.chars() {
            let f = self.m.font_for(style.font, c);
            if seg_font.is_some_and(|sf| sf != f) {
                flush(self, &mut seg, seg_font, &mut sx);
            }
            seg_font = Some(f);
            seg.push(c);
        }
        flush(self, &mut seg, seg_font, &mut sx);
        let thick = (style.size / 16.0).max(0.5);
        if style.underline || style.link.is_some() {
            let uy = baseline + style.size * 0.12;
            self.page().push(Item::Line { x1: x, y1: uy, x2: x + w, y2: uy, width: thick, color: style.color });
        }
        if style.strike {
            let sy = baseline - style.size * 0.3;
            self.page().push(Item::Line { x1: x, y1: sy, x2: x + w, y2: sy, width: thick, color: style.color });
        }
        if let Some(url) = &style.link {
            self.page().push(Item::Link { x, y: top, w, h: lh, url: url.clone() });
        }
    }

    fn paragraph(&mut self, spans: &[Span], factor: f32, indent: f32, align_center: bool) {
        let max_w = (self.width() - indent).max(20.0);
        let lines = wrap(spans, max_w, factor, self.m);
        for line in &lines {
            let top = self.reserve(line.height);
            let x = if align_center { self.left + indent + (max_w - line.width) / 2.0 } else { self.left + indent };
            self.emit_line(line, x, top);
        }
    }

    // ── 글 모으기 ──

    fn spans(&mut self, nodes: &[Node], style: &Style) -> Vec<Span> {
        let mut out = Vec::new();
        self.collect(nodes, style, &mut out);
        out
    }

    fn collect(&mut self, nodes: &[Node], style: &Style, out: &mut Vec<Span>) {
        // 줄 안 HTML 서식 꼬리표(`<mark>`·`<u>`·`<ins>`·`<kbd>` …): 여는 꼬리표부터 닫는 꼬리표까지 형제 노드에 모양을 건다
        let base = style.clone();
        let mut cur = style.clone();
        let mut open: Vec<String> = Vec::new();
        for n in nodes {
            if let Node::Html(h) = n
                && let Some((close, name)) = inline_tag(&h.value)
            {
                if close {
                    if let Some(at) = open.iter().rposition(|t| *t == name) {
                        open.remove(at);
                    }
                } else if tag_style(&name, &base).is_some() {
                    open.push(name);
                }
                cur = open.iter().fold(base.clone(), |st, t| tag_style(t, &st).unwrap_or(st));
                continue;
            }
            let style = &cur;
            match n {
                Node::Text(t) => out.push(Span { text: t.value.replace('\n', " "), style: style.clone() }),
                Node::Break(_) => out.push(Span { text: "\n".into(), style: style.clone() }),
                Node::InlineCode(c) => out.push(Span {
                    text: c.value.clone(),
                    style: Style { font: FontId::Mono, size: style.size * 0.9, code_bg: true, ..style.clone() },
                }),
                Node::InlineMath(mm) => match self.math(&mm.value, false, style.size) {
                    Some(idx) => {
                        let v = &self.maths[idx];
                        let slot = MathSlot { idx, w: v.width, asc: v.baseline, desc: v.height - v.baseline };
                        out.push(Span { text: mm.value.clone(), style: Style { math: Some(slot), ..style.clone() } });
                    }
                    None => out.push(Span {
                        text: mm.value.clone(),
                        style: Style { font: FontId::Mono, italic: true, size: style.size * 0.95, ..style.clone() },
                    }),
                },
                Node::Strong(s) => {
                    let st = Style { font: if style.font == FontId::Mono { FontId::Mono } else { FontId::Bold }, ..style.clone() };
                    self.collect(&s.children, &st, out);
                }
                Node::Emphasis(e) => self.collect(&e.children, &Style { italic: true, ..style.clone() }, out),
                Node::Delete(d) => self.collect(&d.children, &Style { strike: true, ..style.clone() }, out),
                Node::Link(l) => {
                    let link = safe_link(&l.url);
                    let st = Style { color: if link.is_some() { LINK } else { style.color }, link, ..style.clone() };
                    self.collect(&l.children, &st, out);
                }
                Node::LinkReference(r) => {
                    let link = self.defs.get(&r.identifier.to_lowercase()).and_then(|d| safe_link(&d.url));
                    let st = Style { color: if link.is_some() { LINK } else { style.color }, link, ..style.clone() };
                    self.collect(&r.children, &st, out);
                }
                Node::Image(i) => out.push(Span { text: format!("[{}]", alt_or(&i.alt, &i.url)), style: style.clone() }),
                Node::ImageReference(i) => out.push(Span { text: format!("[{}]", alt_or(&i.alt, "")), style: style.clone() }),
                Node::FootnoteReference(r) => out.push(Span {
                    text: format!("[{}]", r.label.clone().unwrap_or_else(|| r.identifier.clone())),
                    style: Style { size: style.size * 0.8, ..style.clone() },
                }),
                Node::Html(h) => {
                    if matches!(h.value.trim().to_ascii_lowercase().as_str(), "<br>" | "<br/>" | "<br />") {
                        out.push(Span { text: "\n".into(), style: style.clone() });
                    }
                }
                other => {
                    if let Some(ch) = other.children() {
                        self.collect(ch, style, out);
                    }
                }
            }
        }
    }

    // ── 블록 ──

    fn blocks(&mut self, nodes: &[Node], style: &Style) {
        for n in nodes {
            self.block(n, style);
        }
    }

    fn block(&mut self, node: &Node, style: &Style) {
        let body = self.opts.body_size;
        match node {
            Node::Paragraph(p) => {
                if let [only] = p.children.as_slice()
                    && let Some(url) = image_url(only, &self.defs)
                    && self.image_block(&url)
                {
                    return;
                }
                self.gap(body * 0.5);
                let spans = self.spans(&p.children, style);
                self.paragraph(&spans, 1.6, 0.0, false);
            }
            Node::Heading(h) => {
                let size = match h.depth {
                    1 => body * 1.9,
                    2 => body * 1.55,
                    3 => body * 1.3,
                    4 => body * 1.12,
                    5 => body,
                    _ => body * 0.92,
                };
                self.gap(size * 0.9);
                // 제목이 쪽 맨 아래에 홀로 남지 않게: 제목 + 한 줄 자리가 없으면 넘긴다
                if self.y + size * 1.4 + body * 1.6 > self.bottom && !self.fresh {
                    self.new_page();
                }
                let st = Style { font: FontId::Bold, size, ..style.clone() };
                let spans = self.spans(&h.children, &st);
                self.paragraph(&spans, 1.35, 0.0, false);
                if h.depth <= 2 {
                    let top = self.reserve(size * 0.25);
                    let (l, r) = (self.left, self.right);
                    self.page().push(Item::Line { x1: l, y1: top + 1.0, x2: r, y2: top + 1.0, width: 0.6, color: RULE });
                }
            }
            // 다이어그램 코드 블록(mermaid·dot)은 그림으로 — 굽지 못하면 코드 그대로(2026-11-10, 예전에는 늘 원문이었다)
            Node::Code(c) if c.lang.as_deref().is_some_and(|l| self.diagram_block(l, &c.value)) => {}
            Node::Code(c) => self.code_block(&c.value),
            Node::Math(mm) if self.math_block(&mm.value) => {}
            Node::Math(mm) => {
                self.gap(body * 0.5);
                let spans = vec![Span { text: mm.value.clone(), style: Style { font: FontId::Mono, italic: true, ..style.clone() } }];
                self.paragraph(&spans, 1.6, 0.0, true);
            }
            Node::Blockquote(q) => {
                self.gap(body * 0.5);
                let bar = self.left;
                self.bars.push(bar);
                self.left += 12.0;
                let st = Style { color: GRAY, ..style.clone() };
                let was = self.fresh;
                self.fresh = true; // 인용 첫 문단 위 간격은 이미 줬다
                self.blocks(&q.children, &st);
                if self.fresh {
                    self.fresh = was;
                }
                self.left -= 12.0;
                self.bars.pop();
            }
            Node::List(_) => {
                self.gap(body * 0.4);
                self.list(node, 0, style);
            }
            Node::Table(t) => {
                self.gap(body * 0.6);
                self.table(t, style);
            }
            Node::ThematicBreak(_) => {
                self.gap(body * 0.8);
                let top = self.reserve(body);
                let (l, r) = (self.left, self.right);
                self.page().push(Item::Line { x1: l, y1: top + body / 2.0, x2: r, y2: top + body / 2.0, width: 0.8, color: RULE });
            }
            Node::FootnoteDefinition(f) => {
                self.gap(body * 0.3);
                let label = f.label.clone().unwrap_or_else(|| f.identifier.clone());
                let st = Style { size: body * 0.85, ..style.clone() };
                let mut spans = vec![Span { text: format!("[{label}] "), style: st.clone() }];
                for c in &f.children {
                    if let Node::Paragraph(p) = c {
                        spans.extend(self.spans(&p.children, &st));
                    }
                }
                self.paragraph(&spans, 1.5, 0.0, false);
            }
            Node::Yaml(_) | Node::Toml(_) | Node::Definition(_) | Node::Html(_) => {}
            other => {
                if let Some(ch) = other.children() {
                    self.blocks(ch, style);
                }
            }
        }
    }

    fn code_block(&mut self, code: &str) {
        let body = self.opts.body_size;
        let size = body * 0.88;
        self.gap(body * 0.5);
        let st = Style { font: FontId::Mono, size, ..Style::body(size) };
        let pad = 6.0;
        let max_w = self.width() - pad * 2.0;
        let text = code.replace("\r\n", "\n").replace('\t', "    ");
        // 괘선 문자가 든 블록은 줄 높이를 글꼴의 타고난 높이로 — 세로선이 줄 사이에서 이어지게(2026-11-10, 미리보기·편집기와 같은 규칙)
        let boxed = text.chars().any(|c| ('\u{2500}'..='\u{257F}').contains(&c));
        let factor = if boxed { self.m.natural_line(FontId::Mono) } else { 1.45 };
        let mut first = true;
        let lines: Vec<&str> = text.split('\n').collect();
        let count = lines.len();
        for (li, raw) in lines.into_iter().enumerate() {
            // 줄 앞 공백을 지키려고 낱말 나눔 대신 글자 단위로 감싼다
            let mut pieces = Vec::new();
            let mut piece = String::new();
            let mut pw = 0.0;
            for c in raw.chars() {
                let cw = self.m.width(FontId::Mono, size, &c.to_string());
                if pw + cw > max_w && !piece.is_empty() {
                    pieces.push((std::mem::take(&mut piece), pw));
                    pw = 0.0;
                }
                piece.push(c);
                pw += cw;
            }
            pieces.push((piece, pw));
            let last_line = li + 1 == count;
            let n = pieces.len();
            for (pi, (p, w)) in pieces.into_iter().enumerate() {
                let extra_top = if first { pad } else { 0.0 };
                let extra_bottom = if last_line && pi + 1 == n { pad } else { 0.0 };
                let lh = line_height(size, factor);
                let h = lh + extra_top + extra_bottom;
                let top = self.reserve(h);
                let (l, wdt) = (self.left, self.width());
                self.page().push(Item::Rect { x: l, y: top, w: wdt, h, color: CODE_BG });
                let line = WrappedLine {
                    atoms: vec![Atom { text: p, style: st.clone(), width: w, space: false }],
                    width: w,
                    height: lh,
                    max_size: size,
                };
                self.emit_line(&line, l + pad, top + extra_top);
                first = false;
            }
        }
    }

    fn list(&mut self, node: &Node, depth: usize, style: &Style) {
        let Node::List(l) = node else { return };
        let body = self.opts.body_size;
        let indent = 16.0;
        let mut index = l.start.unwrap_or(1);
        self.left += indent;
        for item in &l.children {
            let Node::ListItem(li) = item else { continue };
            let mark = match li.checked {
                Some(true) => self.pick_mark(&["☑", "■"]),
                Some(false) => self.pick_mark(&["☐", "□"]),
                None if l.ordered => {
                    let m = format!("{index}.");
                    index += 1;
                    m
                }
                None => self.pick_mark(match depth % 3 {
                    0 => &["•", "-"],
                    1 => &["◦", "-"],
                    _ => &["▪", "-"],
                }),
            };
            let mut first = true;
            for c in &li.children {
                match c {
                    Node::Paragraph(p) => {
                        if !first {
                            self.gap(body * 0.3);
                        }
                        let spans = self.spans(&p.children, style);
                        let max_w = self.width().max(20.0);
                        let lines = wrap(&spans, max_w, 1.6, self.m);
                        for (i, line) in lines.iter().enumerate() {
                            let top = self.reserve(line.height);
                            if first && i == 0 {
                                let mw = self.m.width(FontId::Regular, body, &mark);
                                let mline = WrappedLine {
                                    atoms: vec![Atom { text: mark.clone(), style: Style::body(body), width: mw, space: false }],
                                    width: mw,
                                    height: line.height,
                                    max_size: line.max_size,
                                };
                                let mx = self.left - mw - 4.0;
                                self.emit_line(&mline, mx, top);
                            }
                            let x = self.left;
                            self.emit_line(line, x, top);
                        }
                        first = false;
                    }
                    Node::List(_) => self.list(c, depth + 1, style),
                    other => {
                        self.block(other, style);
                        first = false;
                    }
                }
            }
        }
        self.left -= indent;
    }

    fn pick_mark(&mut self, choices: &[&str]) -> String {
        for c in choices {
            if c.chars().all(|ch| self.m.has(FontId::Regular, ch)) {
                return (*c).to_string();
            }
        }
        choices.last().copied().unwrap_or("-").to_string()
    }

    fn table(&mut self, t: &markdown::mdast::Table, style: &Style) {
        let body = self.opts.body_size;
        let size = body * 0.95;
        let pad = 4.0;
        let rows: Vec<Vec<Vec<Span>>> = t
            .children
            .iter()
            .enumerate()
            .filter_map(|(ri, r)| if let Node::TableRow(r) = r { Some((ri, r)) } else { None })
            .map(|(ri, r)| {
                let st = Style { font: if ri == 0 { FontId::Bold } else { style.font }, size, ..style.clone() };
                r.children.iter().map(|c| self.spans(c.children().map(|v| v.as_slice()).unwrap_or(&[]), &st)).collect()
            })
            .collect();
        let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        if cols == 0 {
            return;
        }
        // 칸 폭: 한 줄로 쓴 내용 폭(상한 있음)에 비례
        let avail = self.width();
        let mut natural = vec![20.0f32; cols];
        for r in &rows {
            for (ci, cell) in r.iter().enumerate() {
                let w: f32 = cell.iter().map(|s| self.m.width(s.style.font, s.style.size, &s.text)).sum::<f32>() + pad * 2.0;
                natural[ci] = natural[ci].max((w + 1.0).min(avail * 0.6));
            }
        }
        let total: f32 = natural.iter().sum();
        let widths: Vec<f32> = if total <= avail { natural } else { natural.iter().map(|w| w / total * avail).collect() };
        for (ri, r) in rows.iter().enumerate() {
            let wrapped: Vec<Vec<WrappedLine>> =
                (0..cols).map(|ci| r.get(ci).map(|c| wrap(c, (widths[ci] - pad * 2.0).max(8.0), 1.4, self.m)).unwrap_or_default()).collect();
            let row_h = wrapped.iter().map(|ls| ls.iter().map(|l| l.height).sum::<f32>()).fold(size * 1.4, f32::max) + pad * 2.0;
            let top = self.reserve(row_h);
            let mut x = self.left;
            for ci in 0..cols {
                let w = widths[ci];
                if ri == 0 {
                    self.page().push(Item::Rect { x, y: top, w, h: row_h, color: TH_BG });
                }
                let mut ly = top + pad;
                for line in &wrapped[ci] {
                    let lx = match t.align.get(ci) {
                        Some(AlignKind::Right) => x + w - pad - line.width,
                        Some(AlignKind::Center) => x + (w - line.width) / 2.0,
                        _ => x + pad,
                    };
                    self.emit_line(line, lx, ly);
                    ly += line.height;
                }
                // 칸 테두리
                for (x1, y1, x2, y2) in [(x, top, x + w, top), (x, top + row_h, x + w, top + row_h), (x, top, x, top + row_h), (x + w, top, x + w, top + row_h)] {
                    self.page().push(Item::Line { x1, y1, x2, y2, width: 0.6, color: RULE });
                }
                x += w;
            }
        }
    }

    /// 그림만 있는 문단 → 그림 블록. 넣지 못하면 `false`(대신 글로 쓴다).
    fn image_block(&mut self, url: &str) -> bool {
        let Some(path) = ast::local_image_path(url, self.opts.doc_dir.as_deref()) else {
            if !url.contains("://") {
                self.missing_images += 1;
            }
            return false;
        };
        let idx = match self.image_index.get(&path) {
            Some(i) => *i,
            None => match load_image(&path) {
                Some(img) => {
                    self.images.push(img);
                    let i = self.images.len() - 1;
                    self.image_index.insert(path.clone(), i);
                    i
                }
                None => {
                    self.missing_images += 1;
                    return false;
                }
            },
        };
        self.place_image(idx, 1.0);
        true
    }

    /// 다이어그램 코드 블록 → 그림 블록(밝은 테마로 굽는다). 다이어그램 언어가 아니거나 굽지 못하면 `false`.
    fn diagram_block(&mut self, lang: &str, source: &str) -> bool {
        let Some(kind) = md_studio_render::diagram_kind(lang) else { return false };
        let opts = md_studio_render::DiagramOptions::default();
        let Ok(pic) = md_studio_render::diagram_png(kind, source, &opts) else { return false };
        let data: krilla::Data = pic.png.into();
        let Ok(img) = krilla::image::Image::from_png(data, true) else { return false };
        self.images.push(img);
        self.place_image(self.images.len() - 1, opts.scale.max(1.0));
        true
    }

    /// 그림 하나를 가운데에 놓는다. `px_scale` = 그림 픽셀 ÷ 논리 픽셀(구운 그림은 배율만큼 크다).
    fn place_image(&mut self, idx: usize, px_scale: f32) {
        let (pw, ph) = self.images[idx].size();
        // 96dpi 기준 화면 크기(px × 0.75pt), 폭·쪽 높이에 맞춰 줄인다
        let mut w = pw as f32 * 0.75 / px_scale;
        let mut h = ph as f32 * 0.75 / px_scale;
        let max_w = self.width();
        let max_h = (self.bottom - self.top) * 0.9;
        if w > max_w {
            h *= max_w / w;
            w = max_w;
        }
        if h > max_h {
            w *= max_h / h;
            h = max_h;
        }
        self.gap(self.opts.body_size * 0.5);
        let top = self.reserve(h);
        let x = self.left + (self.width() - w) / 2.0;
        self.page().push(Item::Image { x, y: top, w, h, image: idx });
    }
}

/// 줄 안 HTML 꼬리표 하나(`<이름 …>`·`</이름>`)의 (닫는 것인가, 소문자 이름).
fn inline_tag(value: &str) -> Option<(bool, String)> {
    let inner = value.trim().strip_prefix('<')?.strip_suffix('>')?;
    let (close, name) = match inner.strip_prefix('/') {
        Some(n) => (true, n),
        None => (false, inner.split([' ', '\t']).next().unwrap_or("")),
    };
    (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric())).then(|| (close, name.to_ascii_lowercase()))
}

/// 서식 꼬리표가 거는 모양(모르는 꼬리표는 `None` — `<br>` 등은 부르는 쪽이 따로 다룬다).
fn tag_style(name: &str, st: &Style) -> Option<Style> {
    Some(match name {
        "mark" => Style { mark: true, ..st.clone() },
        "u" | "ins" => Style { underline: true, ..st.clone() },
        "b" | "strong" => Style { font: if st.font == FontId::Mono { FontId::Mono } else { FontId::Bold }, ..st.clone() },
        "i" | "em" => Style { italic: true, ..st.clone() },
        "s" | "del" | "strike" => Style { strike: true, ..st.clone() },
        "kbd" | "code" | "samp" | "tt" => Style { font: FontId::Mono, size: st.size * 0.9, code_bg: true, ..st.clone() },
        _ => return None,
    })
}

fn safe_link(url: &str) -> Option<String> {
    let lower = url.trim().to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")).then(|| url.trim().to_string())
}

fn alt_or(alt: &str, url: &str) -> String {
    if !alt.trim().is_empty() {
        return alt.trim().to_string();
    }
    url.rsplit(['/', '\\']).next().unwrap_or("").to_string()
}

fn image_url(node: &Node, defs: &HashMap<String, Definition>) -> Option<String> {
    match node {
        Node::Image(i) => Some(i.url.clone()),
        Node::ImageReference(r) => defs.get(&r.identifier.to_lowercase()).map(|d| d.url.clone()),
        _ => None,
    }
}

fn load_image(path: &Path) -> Option<krilla::image::Image> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > crate::html::MAX_EMBED_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let data: krilla::Data = bytes.into();
    match ast::image_mime(path)? {
        "image/png" => krilla::image::Image::from_png(data, true).ok(),
        "image/jpeg" => krilla::image::Image::from_jpeg(data, true).ok(),
        "image/gif" => krilla::image::Image::from_gif(data, true).ok(),
        "image/webp" => krilla::image::Image::from_webp(data, true).ok(),
        _ => None,
    }
}

/// 마크다운 → PDF 바이트.
pub fn render(md: &str, opts: &PdfOptions, fonts: &FontSet) -> Result<PdfResult, PdfError> {
    for f in [&fonts.regular, &fonts.bold, &fonts.mono] {
        ttf_parser::Face::parse(&f.data, f.index).map_err(|_| PdfError::BadFont)?;
    }
    // 형광펜·밑줄은 꼬리표로 받아 그린다(다른 쪽 나눔 내보내기는 표기만 지운다)
    let root = ast::parse_with_marks(md, true);
    let title = if opts.title.trim().is_empty() { ast::document_title(&root, "") } else { opts.title.clone() };
    let mut m = Measurer { fonts: fonts.clone(), cache: HashMap::new() };
    let (pw, ph) = opts.page_size;
    let mut lay = Layout {
        m: &mut m,
        opts,
        pages: vec![Vec::new()],
        y: opts.margin,
        top: opts.margin,
        bottom: ph - opts.margin,
        left: opts.margin,
        right: pw - opts.margin,
        bars: Vec::new(),
        defs: ast::definitions(&root),
        images: Vec::new(),
        image_index: HashMap::new(),
        missing_images: 0,
        maths: Vec::new(),
        math_index: HashMap::new(),
        math_drawn: 0,
        math_failed: 0,
        fresh: true,
    };
    if let Some(ch) = root.children() {
        let st = Style::body(opts.body_size);
        lay.blocks(ch, &st);
    }
    let Layout { pages, images, missing_images, maths, math_drawn, math_failed, .. } = lay;
    let bytes = write_pdf(&pages, &images, &maths, &title, opts, fonts, &mut m)?;
    Ok(PdfResult { bytes, pages: pages.len(), missing_images, math_drawn, math_failed })
}

/// 조판한 수식의 경로를 `x`·`y`(왼쪽 위)에 `scale` 배로 그린다.
fn draw_math(s: &mut krilla::surface::Surface, v: &md_studio_render::MathVector, x: f32, y: f32, scale: f32) {
    use md_studio_render::PathCmd;
    s.push_transform(&Transform::from_row(scale, 0.0, 0.0, scale, x, y));
    for p in &v.paths {
        let mut pb = PathBuilder::new();
        for c in &p.cmds {
            match *c {
                PathCmd::Move(a, b) => pb.move_to(a, b),
                PathCmd::Line(a, b) => pb.line_to(a, b),
                PathCmd::Quad(a, b, c2, d) => pb.quad_to(a, b, c2, d),
                PathCmd::Cubic(a, b, c2, d, e, f) => pb.cubic_to(a, b, c2, d, e, f),
                PathCmd::Close => pb.close(),
            }
        }
        let Some(path) = pb.finish() else { continue };
        match p.fill {
            Some([r, g, b]) => {
                let rule = if p.even_odd { krilla::paint::FillRule::EvenOdd } else { krilla::paint::FillRule::NonZero };
                s.set_fill(Some(Fill { paint: rgb::Color::new(r, g, b).into(), rule, ..Fill::default() }));
            }
            None => s.set_fill(None),
        }
        match p.stroke {
            Some(([r, g, b], w)) => s.set_stroke(Some(Stroke { paint: rgb::Color::new(r, g, b).into(), width: w, ..Stroke::default() })),
            None => s.set_stroke(None),
        }
        s.draw_path(&path);
    }
    s.pop();
}

fn to_font(f: &FontFile) -> Result<Font, PdfError> {
    Font::new(krilla::Data::from(f.data.clone()), f.index).ok_or(PdfError::BadFont)
}

fn fill(c: Color) -> Fill {
    Fill { paint: rgb::Color::new(c.0, c.1, c.2).into(), ..Fill::default() }
}

fn write_pdf(
    pages: &[Vec<Item>],
    images: &[krilla::image::Image],
    maths: &[md_studio_render::MathVector],
    title: &str,
    opts: &PdfOptions,
    fonts: &FontSet,
    m: &mut Measurer,
) -> Result<Vec<u8>, PdfError> {
    let regular = to_font(&fonts.regular)?;
    let bold = to_font(&fonts.bold)?;
    let mono = to_font(&fonts.mono)?;
    // 이모지 글꼴을 읽지 못하면 본문 글꼴로(그 글자는 빈 상자)
    let emoji = fonts.emoji.as_ref().and_then(|f| to_font(f).ok()).unwrap_or_else(|| regular.clone());
    let font_of = |f: FontId| match f {
        FontId::Regular => regular.clone(),
        FontId::Bold => bold.clone(),
        FontId::Mono => mono.clone(),
        FontId::Emoji => emoji.clone(),
    };
    let mut doc = krilla::Document::new();
    let mut meta = krilla::metadata::Metadata::new().creator("MDStudio".to_string()).language("ko".to_string());
    if !title.is_empty() {
        meta = meta.title(title.to_string());
    }
    doc.set_metadata(meta);
    let (pw, ph) = opts.page_size;
    let total = pages.len();
    for (pi, items) in pages.iter().enumerate() {
        let settings = krilla::page::PageSettings::from_wh(pw, ph).ok_or_else(|| PdfError::Write("page size".into()))?;
        let mut page = doc.start_page_with(settings);
        let mut links = Vec::new();
        {
            let mut s = page.surface();
            for it in items {
                match it {
                    Item::Rect { x, y, w, h, color } => {
                        if let Some(r) = Rect::from_xywh(*x, *y, w.max(0.1), h.max(0.1)) {
                            let mut pb = PathBuilder::new();
                            pb.push_rect(r);
                            if let Some(p) = pb.finish() {
                                s.set_fill(Some(fill(*color)));
                                s.set_stroke(None);
                                s.draw_path(&p);
                            }
                        }
                    }
                    Item::Line { x1, y1, x2, y2, width, color } => {
                        let mut pb = PathBuilder::new();
                        pb.move_to(*x1, *y1);
                        pb.line_to(*x2, *y2);
                        if let Some(p) = pb.finish() {
                            s.set_fill(None);
                            s.set_stroke(Some(Stroke { paint: rgb::Color::new(color.0, color.1, color.2).into(), width: *width, ..Stroke::default() }));
                            s.draw_path(&p);
                        }
                    }
                    Item::Text { x, y, font, size, color, italic, text } => {
                        s.set_stroke(None);
                        s.set_fill(Some(fill(*color)));
                        if *italic {
                            // 기울임 글꼴이 없으니 기울인 변환으로 흉내 낸다(기준선을 축으로 12°)
                            s.push_transform(&Transform::from_row(1.0, 0.0, -0.21, 1.0, *x + 0.21 * *y, 0.0));
                            s.draw_text(Point::from_xy(0.0, *y), font_of(*font), *size, text, false, TextDirection::Auto);
                            s.pop();
                        } else {
                            s.draw_text(Point::from_xy(*x, *y), font_of(*font), *size, text, false, TextDirection::Auto);
                        }
                    }
                    Item::Image { x, y, w, h, image } => {
                        if let Some(size) = Size::from_wh(*w, *h) {
                            s.push_transform(&Transform::from_translate(*x, *y));
                            s.draw_image(images[*image].clone(), size);
                            s.pop();
                        }
                    }
                    Item::Link { x, y, w, h, url } => links.push((*x, *y, *w, *h, url.clone())),
                    Item::Math { x, y, scale, math } => draw_math(&mut s, &maths[*math], *x, *y, *scale),

                }
            }
            // 쪽 번호·머리말
            let size = 8.5;
            s.set_stroke(None);
            s.set_fill(Some(fill(GRAY)));
            if opts.page_numbers {
                let label = format!("{} / {}", pi + 1, total);
                let lw = m.width(FontId::Regular, size, &label);
                s.draw_text(Point::from_xy((pw - lw) / 2.0, ph - opts.margin / 2.0), regular.clone(), size, &label, false, TextDirection::Auto);
            }
            if !opts.header.trim().is_empty() {
                let head = opts.header.trim();
                s.draw_text(Point::from_xy(opts.margin, (opts.margin / 2.0).max(size)), regular.clone(), size, head, false, TextDirection::Auto);
            }
            s.finish();
        }
        for (x, y, w, h, url) in links {
            if let Some(r) = Rect::from_xywh(x, y, w.max(1.0), h.max(1.0)) {
                let target = krilla::annotation::Target::Action(krilla::action::LinkAction::new(url).into());
                page.add_annotation(krilla::annotation::LinkAnnotation::new(r, target).into());
            }
        }
        page.finish();
    }
    doc.finish().map_err(|e| PdfError::Write(format!("{e:?}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fonts() -> Option<FontSet> {
        FontSet::system()
    }

    #[test]
    fn breakable_rules() {
        assert!(breakable_char('漢'));
        assert!(!breakable_char('한'));
        assert!(!breakable_char('a'));
    }

    /// 한글 글꼴이 있는 기계에서만(Windows 는 맑은 고딕).
    #[test]
    fn renders_korean_pdf_with_pages_and_text() {
        let Some(f) = fonts() else { return };
        let mut md = String::from("# 제목\n\n본문 **굵게** *기울임* `코드` [링크](https://a.b)\n\n| 가 | 나 |\n|---|--:|\n| 1 | 2 |\n\n> 인용\n\n- 하나\n  - 둘\n- [x] 끝\n\n```\nlet a = 1;\n```\n\n---\n\n");
        for i in 0..80 {
            md.push_str(&format!("문단 {i}: 긴 글이 여러 쪽으로 넘어가는지 본다. 한글과 English 가 섞인 문장.\n\n"));
        }
        let r = render(&md, &PdfOptions::default(), &f).unwrap();
        assert!(r.bytes.starts_with(b"%PDF-"));
        assert!(r.pages >= 2, "쪽 {}", r.pages);
        // 링크 주석
        let s = String::from_utf8_lossy(&r.bytes);
        assert!(s.contains("/URI"), "링크 주석이 있어야 한다");
        // ToUnicode(한글 검색·복사)
        assert!(s.contains("ToUnicode"));
    }

    /// (9차 G) 수식은 벡터 경로로(문장 속은 줄을 넓혀 한 줄에, 블록은 가운데), 원문 TeX 모드·조판 실패는 글로.
    #[test]
    fn math_is_drawn_as_vectors_or_kept_as_tex() {
        let Some(f) = fonts() else { return };
        let md = "앞 $\\frac{a}{b}$ 뒤\n\n$$\n\\sum_{i=1}^{n} i^2\n$$\n\n틀림 $\\frac{$\n";
        let r = render(md, &PdfOptions::default(), &f).unwrap();
        assert_eq!((r.math_drawn, r.math_failed), (2, 1));
        let tex = render(md, &PdfOptions { math: crate::math_bake::MathMode::Tex, ..PdfOptions::default() }, &f).unwrap();
        assert_eq!((tex.math_drawn, tex.math_failed), (0, 0));
        assert!(r.bytes.len() > tex.bytes.len(), "경로가 든 쪽이 더 크다: {} / {}", r.bytes.len(), tex.bytes.len());
        // 문장 속 수식이 든 줄은 글줄보다 높다
        let mut m = Measurer { fonts: f, cache: HashMap::new() };
        let slot = MathSlot { idx: 0, w: 20.0, asc: 14.0, desc: 6.0 };
        let spans = vec![
            Span { text: "글 ".into(), style: Style::body(10.0) },
            Span { text: "x".into(), style: Style { math: Some(slot), ..Style::body(10.0) } },
        ];
        let lines = wrap(&spans, 200.0, 1.6, &mut m);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].height >= 2.0 * (14.0 - 3.5), "{}", lines[0].height);
    }

    #[test]
    fn wrap_breaks_long_words_and_respects_width() {
        let Some(f) = fonts() else { return };
        let mut m = Measurer { fonts: f, cache: HashMap::new() };
        let spans = vec![Span { text: "가나다라마바사 아자차카타파하 ".repeat(10) + &"x".repeat(300), style: Style::body(10.0) }];
        let lines = wrap(&spans, 200.0, 1.6, &mut m);
        assert!(lines.len() > 3);
        for l in &lines {
            assert!(l.width <= 200.0 + 0.01, "{}", l.width);
            assert!(!l.atoms.last().unwrap().space);
        }
    }

    #[test]
    fn local_images_go_in_and_missing_are_counted() {
        let Some(f) = fonts() else { return };
        let dir = tempfile::tempdir().unwrap();
        // 1×1 PNG
        let png: &[u8] = &[
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F,
            0x15, 0xC4, 0x89, 0, 0, 0, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0, 0x1F, 0, 0x05, 0x00, 0x01, 0xFF,
            0x89, 0x99, 0x3D, 0x1D, 0, 0, 0, 0, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ];
        std::fs::write(dir.path().join("a.png"), png).unwrap();
        let opts = PdfOptions { doc_dir: Some(dir.path().to_path_buf()), ..PdfOptions::default() };
        let r = render("![a](a.png)\n\n![b](nope.png)\n\n![c](../out.png)", &opts, &f).unwrap();
        assert_eq!(r.missing_images, 2);
        assert!(String::from_utf8_lossy(&r.bytes).contains("/Image"));
    }
}
