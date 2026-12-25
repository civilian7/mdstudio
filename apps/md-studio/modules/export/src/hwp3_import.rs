//! HWP 3.0(한글 워드프로세서 3.x / 한글 97) 들여오기 — 13차. 원본은 `.hwp` 를 모두 kordoc 에 넘겼고(`LumiMD.Kordoc.pas` `IMPORTS` 'hwp'),
//! kordoc 은 OLE 가 아닌 HWP 3.0(`HWP Document File V3.00`)도 읽는다. 여기는 그 갈래를 **kordoc 4.21.31(MIT) `src/hwp3/*` 를 명세로** 옮긴 것이다
//! (kordoc 의 출처는 rhwp `src/parser/hwp3/*`, MIT — 바이트 소비 규칙이 같다).
//!
//! | 부분 | kordoc 원본 | 여기 |
//! |---|---|---|
//! | 머리(서명 30·문서 정보 128·요약 1008) | `records.ts` `readHeader` | [`read_header`] |
//! | 암호(DES-ECB, 비밀번호 → 링 버퍼 키) | `crypto.ts` `deriveDesKey`·`decryptHwp3Document` | [`derive_des_key`]·[`decrypt`] — `des` 0.9(잠금에 있던 판) |
//! | 본문(raw deflate)·글꼴/스타일 건너뛰기·문단 목록·제어 문자 | `parser.ts` | [`parse_paragraph_list`]·[`parse_char_stream`] |
//! | 조합형 글자 | `johab.ts` | [`crate::hwp3_johab`] |
//! | 표 격자(셀 기하) | `table.ts` `hwp3CellGrid` | [`cell_grid`] |
//! | 그리기 개체 글상자 | `drawing.ts` | [`drawing_text_boxes`] |
//!
//! 받는 것: 글·개요 번호(한글 97 기본 개요 모양)·표(셀 기하로 격자·병합, 병합 칸은 빈 칸)·글자처럼 취급한 표의 자리·수식(→ LaTeX, [`crate::hwpeqn_rev`])·
//! 각주/미주(본문 자리 `N)` + 문단 끝 `(주: …)`)·머리말/꼬리말(본문 앞·뒤 한 번, 쪽 번호뿐인 것은 버림)·포함 그림(추가 정보 블록 #1)·
//! 그리기 개체 안 글상자 글·하이퍼텍스트 단추 글. 숨은 설명은 넣지 않는다(한컴도 그리지 않는다). 글자 모양·배치는 버린다(kordoc 도 버린다).
//!
//! kordoc 과 다른 점(마크다운 꼴만): 표는 이 크레이트의 다른 갈래(HWP 5)와 같은 **파이프 표**(kordoc 은 병합이 있으면 HTML 표), 1×1 표는
//! 칸 글을 문단으로, 그림 이름은 `image<N>.<확장자>`. 캡션은 kordoc 처럼 표 앞에 굵게.

use std::collections::{HashMap, HashSet};
use std::io::Read as _;
use std::path::Path;

use crate::doc_import::{Doc, DocError};
use crate::hwp3_johab as johab;

/// 서명 앞 23바이트(뒤 7바이트는 파일마다 NUL 이 끼기도 해 보지 않는다 — kordoc 과 같다).
pub const SIGNATURE: &[u8] = b"HWP Document File V3.00";
const SIGNATURE_LEN: usize = 30;
const DOC_INFO_SIZE: usize = 128;
const DOC_SUMMARY_SIZE: usize = 9 * 112;
const FIXED_HEADER: usize = SIGNATURE_LEN + DOC_INFO_SIZE + DOC_SUMMARY_SIZE;
const PASSWORD_FLAG: usize = SIGNATURE_LEN + 96;
const COMPRESSION_FLAG: usize = SIGNATURE_LEN + 124;
const INFO_BLOCK_LEN: usize = SIGNATURE_LEN + 126;
/// 풀어 낸 암호 본문 앞 암호 확인 블록
const PASSWORD_PREFIX: usize = 256;
/// 압축 해제 상한(kordoc `MAX_DECOMPRESS_SIZE`)
const MAX_INFLATE: u64 = 100 << 20;
/// 그림 하나 상한(이 크레이트 HWP 5 갈래와 같다)
const MAX_BIN: usize = 200 << 20;
const MAX_DEPTH: usize = 16;
const PARA_SHAPE_SIZE: usize = 187;
const LINE_INFO_SIZE: usize = 14;
const INLINE_CHAR_SHAPE_SIZE: usize = 31;
const PIC_TYPE_DRAWING: u8 = 3;
const OBJ_EQUATION: u16 = 2;
const OPT_HYPERTEXT: u16 = 0x10;
const MAX_ROWS: usize = 1000;
const MAX_COLS: usize = 200;
/// 글자처럼 취급한 표의 자리(문단 글 안)
const INLINE_TABLE: char = '\u{FFF9}';

/// HWP 3.0 인가(내용으로).
pub fn is_hwp3(bytes: &[u8]) -> bool {
    bytes.starts_with(SIGNATURE)
}

/// 암호 문서인가(문서 정보 +96 u16).
pub fn is_encrypted(bytes: &[u8]) -> bool {
    bytes.len() >= FIXED_HEADER && u16::from_le_bytes([bytes[PASSWORD_FLAG], bytes[PASSWORD_FLAG + 1]]) != 0
}

/// 비밀번호 → DES 키 8바이트(kordoc `deriveDesKey`): UTF-16LE 바이트를 7바이트 링 버퍼에 `slot = ROL1(slot ^ byte)` 로 쌓고,
/// 그 56비트를 7비트씩 잘라 키 바이트마다 위 7비트에 둔다(맨 아래 비트 = 패리티 자리 0).
pub fn derive_des_key(password: &str) -> [u8; 8] {
    let mut ring = [0u8; 7];
    let mut index = 0usize;
    for unit in password.encode_utf16() {
        for byte in [(unit & 0xFF) as u8, (unit >> 8) as u8] {
            let slot = index % ring.len();
            ring[slot] = (ring[slot] ^ byte).rotate_left(1);
            index += 1;
        }
    }
    let mut key = [0u8; 8];
    for bit in 0..56 {
        let src = (ring[bit / 8] >> (7 - bit % 8)) & 1;
        key[bit / 7] |= src << (7 - bit % 7);
    }
    key
}

fn des_ecb(data: &mut [u8], key: [u8; 8], encrypt: bool) {
    use des::cipher::{Array, BlockCipherDecrypt as _, BlockCipherEncrypt as _, KeyInit as _};
    let cipher = des::Des::new(&Array(key));
    for chunk in data.chunks_exact_mut(8) {
        let mut b = Array([chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7]]);
        if encrypt {
            cipher.encrypt_block(&mut b);
        } else {
            cipher.decrypt_block(&mut b);
        }
        chunk.copy_from_slice(&b.0);
    }
}

fn inflate_capped(raw: &[u8]) -> Result<Vec<u8>, DocError> {
    let mut out = Vec::new();
    flate2::read::DeflateDecoder::new(raw).take(MAX_INFLATE + 1).read_to_end(&mut out).map_err(|e| DocError::Open(e.to_string()))?;
    if out.len() as u64 > MAX_INFLATE {
        return Err(DocError::TooLarge);
    }
    Ok(out)
}

fn payload_offset(bytes: &[u8]) -> Result<usize, DocError> {
    if bytes.len() < FIXED_HEADER {
        return Err(DocError::Open("HWP 3.0: header truncated".into()));
    }
    Ok(FIXED_HEADER + usize::from(u16::from_le_bytes([bytes[INFO_BLOCK_LEN], bytes[INFO_BLOCK_LEN + 1]])))
}

/// 암호 HWP 3.0 → 평문 HWP 3.0 바이트(kordoc `decryptHwp3Document`): 정보 블록 뒤 끝까지가 DES-ECB 암호문, 풀면 raw deflate,
/// 압축을 풀면 앞 256바이트가 암호 확인 블록. 검증 해시가 없어 **압축 무결성이 곧 인증**이다 — 틀린 암호는 [`DocError::Locked`].
/// 돌려주는 바이트는 암호·압축 표시를 지운 것이라 평문 경로를 그대로 탄다.
pub fn decrypt(bytes: &[u8], password: &str) -> Result<Vec<u8>, DocError> {
    let off = payload_offset(bytes)?;
    if off >= bytes.len() {
        return Err(DocError::Open("HWP 3.0: no body".into()));
    }
    if bytes[COMPRESSION_FLAG] == 0 {
        // kordoc 도 실물 표본이 없어 거절한다(「압축되지 않은 암호 본문」)
        return Err(DocError::Open("unsupported HWP 3.0 encryption (uncompressed body)".into()));
    }
    let payload = &bytes[off..];
    let mut aligned = payload[..payload.len() - payload.len() % 8].to_vec();
    if aligned.is_empty() {
        return Err(DocError::Open("HWP 3.0: encrypted body too short".into()));
    }
    des_ecb(&mut aligned, derive_des_key(password), false);
    let inflated = match inflate_capped(&aligned) {
        Ok(v) => v,
        Err(DocError::TooLarge) => return Err(DocError::TooLarge),
        Err(_) => return Err(DocError::Locked),
    };
    if inflated.len() <= PASSWORD_PREFIX {
        return Err(DocError::Locked);
    }
    let mut out = bytes[..off].to_vec();
    out.extend_from_slice(&inflated[PASSWORD_PREFIX..]);
    out[PASSWORD_FLAG] = 0;
    out[PASSWORD_FLAG + 1] = 0;
    out[COMPRESSION_FLAG] = 0;
    Ok(out)
}

// ───────────────────────── 읽개 ─────────────────────────

#[derive(Debug)]
struct Short;

type R<T> = Result<T, Short>;

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }
    fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }
    fn eof(&self) -> bool {
        self.pos >= self.buf.len()
    }
    fn bytes(&mut self, n: usize) -> R<&'a [u8]> {
        if n > self.remaining() {
            return Err(Short);
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    fn skip(&mut self, n: usize) -> R<()> {
        self.bytes(n).map(|_| ())
    }
    fn seek(&mut self, p: usize) -> R<()> {
        if p > self.buf.len() {
            return Err(Short);
        }
        self.pos = p;
        Ok(())
    }
    fn u8(&mut self) -> R<u8> {
        Ok(self.bytes(1)?[0])
    }
    fn u16(&mut self) -> R<u16> {
        let b = self.bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> R<u32> {
        let b = self.bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
}

fn le16(d: &[u8], o: usize) -> u16 {
    d.get(o..o + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
}

/// 머리에서 읽는 것.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Header {
    pub compressed: bool,
    pub encrypted: bool,
    pub info_block_len: usize,
    pub title: String,
    pub subject: String,
    pub author: String,
    pub date: String,
}

/// 서명 30 + 문서 정보 128 + 문서 요약 1008(kordoc `readHeader`).
pub fn read_header(bytes: &[u8]) -> Result<Header, DocError> {
    if !is_hwp3(bytes) {
        return Err(DocError::Open("not a HWP 3.0 document".into()));
    }
    if bytes.len() < FIXED_HEADER {
        return Err(DocError::Open("HWP 3.0: header truncated".into()));
    }
    let s = &bytes[SIGNATURE_LEN + DOC_INFO_SIZE..FIXED_HEADER];
    Ok(Header {
        compressed: bytes[COMPRESSION_FLAG] != 0,
        encrypted: is_encrypted(bytes),
        info_block_len: usize::from(le16(bytes, INFO_BLOCK_LEN)),
        title: johab::decode_hchar_string(&s[0..112]),
        subject: johab::decode_hchar_string(&s[112..224]),
        author: johab::decode_hchar_string(&s[224..336]),
        date: johab::decode_hchar_string(&s[336..448]),
    })
}

// ───────────────────────── 블록 ─────────────────────────

#[derive(Debug, Clone)]
enum Block {
    Para(String),
    Table(Table),
    /// 그림 번호(그림 이름 차례, 1부터)
    Image(u32),
}

#[derive(Debug, Clone)]
struct Table {
    rows: usize,
    cols: usize,
    cells: Vec<Cell>,
    caption: String,
}

#[derive(Debug, Clone)]
struct Cell {
    row: usize,
    col: usize,
    row_span: usize,
    col_span: usize,
    blocks: Vec<Block>,
}

struct Obj {
    blocks: Vec<Block>,
    table: bool,
}

#[derive(Default)]
struct Para {
    text: String,
    objects: Vec<Obj>,
    footnotes: Vec<String>,
    outline: Option<(usize, [u16; 7])>,
}

#[derive(Default)]
struct Ctx {
    header: Vec<Block>,
    footer: Vec<Block>,
    header_texts: HashSet<String>,
    page_numbers: usize,
    note_seq: [u32; 2],
    depth: usize,
    pic_ids: HashMap<String, u32>,
    /// 이미 마크다운인 조각(수식) — 글에는 사설 영역 글자 하나로 넣고 거르기 뒤에 바꾼다
    pieces: Vec<String>,
    partial: bool,
}

impl Ctx {
    fn token(&mut self, piece: String) -> String {
        if piece.is_empty() {
            return String::new();
        }
        let c = char::from_u32(0xF0000 + self.pieces.len() as u32).unwrap_or(' ');
        self.pieces.push(piece);
        c.to_string()
    }
    fn pic_id(&mut self, name: String) -> u32 {
        let n = self.pic_ids.len() as u32 + 1;
        *self.pic_ids.entry(name).or_insert(n)
    }
}

/// 블록 → 평문(kordoc `blocksPlainText`): 표는 칸 `" / "`·행 줄바꿈, 캡션 먼저.
fn plain_text(blocks: &[Block], sep: &str) -> String {
    blocks
        .iter()
        .filter_map(|b| match b {
            Block::Para(t) => Some(t.clone()),
            Block::Table(t) => Some(table_flat(t)),
            Block::Image(_) => None,
        })
        .filter(|s| !s.trim().is_empty())
        .collect::<Vec<_>>()
        .join(sep)
}

fn table_flat(t: &Table) -> String {
    let mut rows: Vec<Vec<String>> = vec![Vec::new(); t.rows];
    let mut cells: Vec<&Cell> = t.cells.iter().collect();
    cells.sort_by_key(|c| (c.row, c.col));
    for c in cells {
        if let Some(r) = rows.get_mut(c.row) {
            let s = plain_text(&c.blocks, " ");
            if !s.is_empty() {
                r.push(s);
            }
        }
    }
    let flat = rows.into_iter().filter(|r| !r.is_empty()).map(|r| r.join(" / ")).collect::<Vec<_>>().join("\n");
    if t.caption.is_empty() {
        flat
    } else if flat.is_empty() {
        t.caption.clone()
    } else {
        format!("{}\n{flat}", t.caption)
    }
}

// ───────────────────────── 문단 목록 ─────────────────────────

fn skip_fonts_and_styles(r: &mut Reader) -> R<()> {
    for _ in 0..7 {
        let n = usize::from(r.u16()?);
        r.skip(n * 40)?;
    }
    let n = usize::from(r.u16()?);
    r.skip(n * (20 + 31 + 187))
}

fn parse_paragraph_list(r: &mut Reader, ctx: &mut Ctx, sink: &mut Vec<Block>) -> R<()> {
    if ctx.depth >= MAX_DEPTH {
        return Err(Short);
    }
    ctx.depth += 1;
    let out = parse_paragraphs(r, ctx, sink);
    ctx.depth -= 1;
    out
}

fn parse_paragraphs(r: &mut Reader, ctx: &mut Ctx, sink: &mut Vec<Block>) -> R<()> {
    loop {
        if r.eof() {
            return Ok(());
        }
        let follow_prev = r.u8()?;
        let char_count = usize::from(r.u16()?);
        if char_count == 0 {
            r.skip(40)?;
            return Ok(());
        }
        let line_count = usize::from(r.u16()?);
        if char_count > 60000 || line_count > 4096 {
            ctx.partial = true;
            return Ok(());
        }
        let include_char_shape = r.u8()?;
        r.skip(1 + 4 + 1 + 31)?;
        if follow_prev == 0 {
            r.skip(PARA_SHAPE_SIZE)?;
        }
        r.skip(line_count * LINE_INFO_SIZE)?;
        if include_char_shape != 0 {
            for _ in 0..char_count {
                if r.u8()? != 1 {
                    r.skip(INLINE_CHAR_SHAPE_SIZE)?;
                }
            }
        }
        let mut para = Para::default();
        let res = parse_char_stream(r, char_count, ctx, &mut para);
        sink.extend(emit_paragraph(para));
        if res.is_err() {
            ctx.partial = true;
            return Ok(());
        }
    }
}

/// 한글 97 기본 개요 모양(kordoc `OUTLINE_FORMATS`): Ⅰ. / 1) / (1) / 가. / 가) / (가) / ①
fn outline_marker(level: usize, n: u16) -> Option<String> {
    if n == 0 {
        return None;
    }
    let n = u32::from(n);
    let s = match level {
        0 => format!("{}.", roman(n)),
        1 => format!("{n})"),
        2 => format!("({n})"),
        3 => format!("{}.", ganada(n - 1)),
        4 => format!("{})", ganada(n - 1)),
        5 => format!("({})", ganada(n - 1)),
        6 => circled(n - 1),
        _ => return None,
    };
    Some(s)
}

fn roman(n: u32) -> String {
    if n == 0 || n > 3999 {
        return n.to_string();
    }
    let table = [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let mut n = n;
    let mut out = String::new();
    for (v, s) in table {
        while n >= v {
            out.push_str(s);
            n -= v;
        }
    }
    out
}

/// 0부터: 가, 나, … 하, 거, …(kordoc `hangulOrdinal`)
fn ganada(n: u32) -> String {
    const INIT: [u32; 14] = [0, 2, 3, 5, 6, 7, 9, 11, 12, 14, 15, 16, 17, 18];
    const MED: [u32; 6] = [0, 4, 8, 13, 18, 20];
    let vowel = MED[((n / 14) as usize).min(MED.len() - 1)];
    char::from_u32(0xAC00 + INIT[(n % 14) as usize] * 588 + vowel * 28).map(String::from).unwrap_or_default()
}

/// 0부터: ①~⑳ ㉑~㉟ ㊱~㊿, 넘으면 (51)(kordoc `circledNumber`)
fn circled(n: u32) -> String {
    let cp = match n {
        0..20 => 0x2460 + n,
        20..35 => 0x3251 + n - 20,
        35..50 => 0x32B1 + n - 35,
        _ => return format!("({})", n + 1),
    };
    char::from_u32(cp).map(String::from).unwrap_or_default()
}

/// 문단 → 블록(kordoc `emitHwp3Paragraph` + `emitParagraphBlocks`).
fn emit_paragraph(para: Para) -> Vec<Block> {
    let mut text = para.text;
    let mut marker = None;
    if let Some((level, numbers)) = para.outline {
        marker = numbers.get(level).and_then(|&n| outline_marker(level, n));
        text = text.trim_start_matches(' ').to_string();
    }
    let text = text.trim().to_string();
    let note = (!para.footnotes.is_empty()).then(|| para.footnotes.join("; "));
    let compose = |t: &str, marker: Option<&String>, note: Option<&String>| {
        let mut s = match marker {
            Some(m) => format!("{m} {t}"),
            None => t.to_string(),
        };
        if let Some(n) = note {
            s.push_str(&format!(" (주: {n})"));
        }
        s
    };
    let mut blocks = Vec::new();
    if text.contains(INLINE_TABLE) {
        let segments: Vec<&str> = text.split(INLINE_TABLE).collect();
        let mut seg = 0;
        let mut first = true;
        let flush = |blocks: &mut Vec<Block>, seg: &mut usize, first: &mut bool| {
            if *seg >= segments.len() {
                return;
            }
            let s = segments[*seg].trim();
            *seg += 1;
            if s.is_empty() {
                return;
            }
            let m = if *first { marker.as_ref() } else { None };
            let n = if *first { note.as_ref() } else { None };
            blocks.push(Block::Para(compose(s, m, n)));
            *first = false;
        };
        for obj in para.objects {
            if obj.table {
                flush(&mut blocks, &mut seg, &mut first);
            }
            blocks.extend(obj.blocks);
        }
        while seg < segments.len() {
            flush(&mut blocks, &mut seg, &mut first);
        }
        if first && let Some(n) = &note {
            blocks.insert(0, Block::Para(format!("(주: {n})")));
        }
        return blocks;
    }
    if !text.is_empty() {
        blocks.push(Block::Para(compose(&text, marker.as_ref(), note.as_ref())));
    } else if let Some(n) = &note {
        blocks.push(Block::Para(format!("(주: {n})")));
    }
    for obj in para.objects {
        blocks.extend(obj.blocks);
    }
    blocks
}

/// 제어 문자 중 내용을 읽지 않는 것: (ch 뒤 더 읽을 바이트, char_count 에서 더 차지하는 hchar, 낼 글)
fn simple_ctrl(ch: u16) -> Option<(usize, usize, &'static str)> {
    Some(match ch {
        19..=21 => (6, 3, ""),
        22 => (22, 11, "\u{FFFC}"),
        23 => (8, 4, "\u{FFFC}"),
        24 => (4, 2, "-"),
        25 => (4, 2, ""),
        26 => (244, 122, "\u{FFFC}"),
        30 | 31 => (2, 1, " "),
        _ => return None,
    })
}

fn parse_char_stream(r: &mut Reader, char_count: usize, ctx: &mut Ctx, para: &mut Para) -> R<()> {
    let mut i = 0;
    while i < char_count {
        let ch = r.u16()?;
        i += 1;
        match ch {
            13 => para.text.push('\n'),
            0 => {}
            32.. => {
                if let Some(s) = johab::decode_text(ch) {
                    para.text.push_str(&s);
                }
            }
            9 => {
                r.skip(6)?;
                i += 3;
                para.text.push('\t');
            }
            18 => {
                let info = r.bytes(6)?;
                i += 3;
                let (kind, num) = (le16(info, 0), le16(info, 2));
                if kind == 0 {
                    ctx.page_numbers += 1;
                } else if num == 0 {
                    para.text.push(' ');
                } else if kind == 1 || kind == 2 {
                    para.text.push_str(&format!("{num})"));
                } else {
                    para.text.push_str(&num.to_string());
                }
            }
            28 => {
                let info = r.bytes(62)?;
                i += 31;
                if le16(info, 0) == 1 {
                    let mut numbers = [0u16; 7];
                    for (k, n) in numbers.iter_mut().enumerate() {
                        *n = le16(info, 4 + k * 2);
                    }
                    para.outline = Some((usize::from(info[3]).min(6), numbers));
                }
            }
            _ if simple_ctrl(ch).is_some() => {
                let (bytes, hchars, emit) = simple_ctrl(ch).unwrap_or((0, 0, ""));
                r.skip(bytes)?;
                i += hchars;
                para.text.push_str(emit);
            }
            _ => {
                // 8바이트 머리: ch(이미 읽음) + u32 + u16 — char_count 에서 4 hchar
                let head = r.u32()? as usize;
                r.u16()?;
                i += 3;
                match ch {
                    10 => parse_table_like(r, ctx, para)?,
                    11 => {
                        let blocks = parse_picture(r, ctx)?;
                        para.objects.push(Obj { blocks, table: false });
                    }
                    14 => r.skip(84)?,
                    15 => {
                        // 숨은 설명: 읽기만 한다
                        r.skip(8)?;
                        let mut hidden = Vec::new();
                        parse_paragraph_list(r, ctx, &mut hidden)?;
                    }
                    16 => {
                        let info = r.bytes(10)?;
                        let footer = info[8] == 1;
                        parse_header_footer(r, ctx, footer)?;
                    }
                    17 => {
                        let info = r.bytes(14)?;
                        let (number, endnote) = (le16(info, 8), le16(info, 10) == 1);
                        parse_note(r, ctx, para, number, usize::from(endnote))?;
                    }
                    5 => {
                        if head > 0 && head < 1_000_000 {
                            r.skip(head)?;
                        }
                    }
                    6 => r.skip(34)?,
                    7 => r.skip(76)?,
                    8 => r.skip(88)?,
                    29 => {
                        if head < 1_000_000 {
                            r.skip(head)?;
                        }
                    }
                    // 예약 코드(0~4·12·27): 8바이트 머리만(rhwp 실측)
                    _ => {}
                }
            }
        }
    }
    para.text = para.text.trim().to_string();
    Ok(())
}

fn parse_note(r: &mut Reader, ctx: &mut Ctx, para: &mut Para, number: u16, kind: usize) -> R<()> {
    let mut blocks = Vec::new();
    parse_paragraph_list(r, ctx, &mut blocks)?;
    let n = if number > 0 {
        u32::from(number)
    } else {
        ctx.note_seq[kind] += 1;
        ctx.note_seq[kind]
    };
    let marker = format!("{n})");
    para.text.push_str(&marker);
    let content = plain_text(&blocks, " ");
    if !content.is_empty() {
        para.footnotes.push(if content.starts_with(&marker) { content } else { format!("{marker} {content}") });
    }
    Ok(())
}

fn parse_header_footer(r: &mut Reader, ctx: &mut Ctx, footer: bool) -> R<()> {
    let before = ctx.page_numbers;
    let mut blocks = Vec::new();
    parse_paragraph_list(r, ctx, &mut blocks)?;
    let text = plain_text(&blocks, "\n");
    if text.is_empty() || (ctx.page_numbers > before && !text.chars().any(char::is_alphabetic)) {
        return Ok(());
    }
    let key = format!("{}{text}", if footer { "f:" } else { "h:" });
    if ctx.header_texts.insert(key) {
        (if footer { &mut ctx.footer } else { &mut ctx.header }).push(Block::Para(text));
    }
    Ok(())
}

fn parse_table_like(r: &mut Reader, ctx: &mut Ctx, para: &mut Para) -> R<()> {
    let info = r.bytes(84)?;
    let count = usize::from(le16(info, 80)).max(1);
    if 27 * count > r.remaining() {
        return Err(Short);
    }
    let cell_info = r.bytes(27 * count)?;
    let mut cell_blocks: Vec<Vec<Block>> = Vec::new();
    for _ in 0..count {
        let mut blocks = Vec::new();
        let res = parse_paragraph_list(r, ctx, &mut blocks);
        cell_blocks.push(blocks);
        if res.is_err() {
            para.objects.push(Obj { blocks: cell_blocks.into_iter().flatten().collect(), table: false });
            return Err(Short);
        }
    }
    let mut caption_blocks = Vec::new();
    parse_paragraph_list(r, ctx, &mut caption_blocks)?;
    let caption = plain_text(&caption_blocks, " ");
    let caption_obj = |caption: &str| Obj { blocks: vec![Block::Para(caption.to_string())], table: false };

    if le16(info, 78) == OBJ_EQUATION {
        let script = cell_blocks.first().map(|b| plain_text(b, "\n")).unwrap_or_default();
        let piece = crate::doc_import::equation_markdown(&script);
        let tok = ctx.token(piece);
        para.text.push_str(&tok);
        if !caption.is_empty() {
            para.objects.push(caption_obj(&caption));
        }
        return Ok(());
    }
    if le16(info, 14) & OPT_HYPERTEXT != 0 {
        let all: Vec<Block> = cell_blocks.into_iter().flatten().collect();
        para.text.push_str(&plain_text(&all, " "));
        if !caption.is_empty() {
            para.objects.push(caption_obj(&caption));
        }
        return Ok(());
    }
    let (rows, cols, pos) = cell_grid(cell_info, count);
    let mut cells: Vec<Cell> = cell_blocks
        .into_iter()
        .zip(pos)
        .map(|(blocks, (row, col, row_span, col_span))| Cell { row, col, row_span, col_span, blocks })
        .collect();
    cells.sort_by_key(|c| (c.row, c.col));
    let inline = info[8] == 0;
    if inline {
        para.text.push(INLINE_TABLE);
    }
    para.objects.push(Obj { blocks: vec![Block::Table(Table { rows, cols, cells, caption })], table: true });
    Ok(())
}

/// 셀 정보(27바이트 × n)의 기하 → (행 수, 열 수, 셀마다 (행, 열, 행 병합, 열 병합)) — kordoc `hwp3CellGrid` 규칙 그대로:
/// 열 경계 = 셀 왼쪽 변 전부 + 표 오른쪽 끝(허용치 없음), 행 경계 = 위쪽 변 전부 + 아래 끝, 셀 끝 = 같은 행(열)에 걸친 다음 이웃의 시작.
fn cell_grid(info: &[u8], count: usize) -> (usize, usize, Vec<(usize, usize, usize, usize)>) {
    #[derive(Clone, Copy)]
    struct Geo {
        x: u32,
        y: u32,
        r: u32,
        b: u32,
    }
    const SLACK: u32 = 10;
    const MAX_SCAN: usize = 2048;
    let geo: Vec<Geo> = (0..count)
        .map(|k| {
            let o = k * 27;
            let (x, y) = (u32::from(le16(info, o + 4)), u32::from(le16(info, o + 6)));
            Geo { x, y, r: x + u32::from(le16(info, o + 8)), b: y + u32::from(le16(info, o + 10)) }
        })
        .collect();
    let right = geo.iter().map(|g| g.r).max().unwrap_or(0);
    let bottom = geo.iter().map(|g| g.b).max().unwrap_or(0);
    let uniq = |mut v: Vec<u32>| {
        v.sort_unstable();
        v.dedup();
        v
    };
    let xs = uniq(geo.iter().map(|g| g.x).chain([right]).collect());
    let ys = uniq(geo.iter().map(|g| g.y).chain([bottom]).collect());
    let edge_at = |edges: &[u32], v: u32| edges.partition_point(|&e| e < v);
    let next_starts = |horizontal: bool| -> Vec<Option<u32>> {
        let start = |g: &Geo| if horizontal { g.x } else { g.y };
        let end = |g: &Geo| if horizontal { g.r } else { g.b };
        let overlap = |a: &Geo, b: &Geo| if horizontal { b.y < a.b && b.b > a.y } else { b.x < a.r && b.r > a.x };
        let mut order: Vec<usize> = (0..geo.len()).collect();
        order.sort_by_key(|&i| start(&geo[i]));
        let starts: Vec<u32> = order.iter().map(|&i| start(&geo[i])).collect();
        geo.iter()
            .map(|a| {
                let from = end(a).saturating_sub(SLACK).max(start(a) + 1);
                let k0 = starts.partition_point(|&s| s < from);
                order[k0..].iter().take(MAX_SCAN).map(|&j| &geo[j]).find(|b| start(b) > start(a) && overlap(a, b)).map(start)
            })
            .collect()
    };
    let next_x = next_starts(true);
    let next_y = next_starts(false);
    let cells = geo
        .iter()
        .enumerate()
        .map(|(k, g)| {
            let (col, row) = (edge_at(&xs, g.x), edge_at(&ys, g.y));
            let c2 = next_x[k].map_or(xs.len() - 1, |v| edge_at(&xs, v));
            let r2 = next_y[k].map_or(ys.len() - 1, |v| edge_at(&ys, v));
            (row, col, r2.saturating_sub(row).clamp(1, MAX_ROWS), c2.saturating_sub(col).clamp(1, MAX_COLS))
        })
        .collect();
    ((ys.len().saturating_sub(1)).clamp(1, MAX_ROWS), (xs.len().saturating_sub(1)).clamp(1, MAX_COLS), cells)
}

fn parse_picture(r: &mut Reader, ctx: &mut Ctx) -> R<Vec<Block>> {
    let info = r.bytes(348)?;
    let n_ext = u32::from_le_bytes([info[0], info[1], info[2], info[3]]) as usize;
    let ext = if n_ext > 0 && n_ext < (100 << 20) { Some(r.bytes(n_ext)?) } else { None };
    let mut blocks = Vec::new();
    match ext {
        Some(ext) if info[74] == PIC_TYPE_DRAWING => {
            // 그리기 개체 트리 — 확장 블록 조각만 읽으므로 실패해도 본문 동기는 깨지지 않는다
            for list in drawing_text_boxes(ext).unwrap_or_default() {
                let _ = parse_paragraph_list(&mut Reader::new(list), ctx, &mut blocks);
            }
        }
        _ => {
            let id = ctx.pic_id(johab::decode_hwp3_string(&info[83..83 + 256]));
            blocks.push(Block::Image(id));
        }
    }
    parse_paragraph_list(r, ctx, &mut blocks)?;
    Ok(blocks)
}

/// 그리기 개체 트리에서 글상자 문단 목록 조각을 차례로 모은다(kordoc `collectDrawingTextBoxLists`).
fn drawing_text_boxes(ext: &[u8]) -> Option<Vec<&[u8]>> {
    let mut r = Reader::new(ext);
    let frame_len = r.u32().ok()?;
    r.skip(4).ok()?;
    let objects = r.u32().ok()?;
    r.skip(16).ok()?;
    if frame_len > 24 {
        r.skip(621).ok()?;
    }
    if objects == 0 {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    let mut budget = 4096usize;
    walk_shapes(&mut r, &mut out, 0, &mut budget).ok()?;
    Some(out)
}

fn walk_shapes<'a>(r: &mut Reader<'a>, out: &mut Vec<&'a [u8]>, depth: usize, budget: &mut usize) -> R<()> {
    if depth > 256 {
        return Err(Short);
    }
    loop {
        if *budget == 0 {
            return Err(Short);
        }
        *budget -= 1;
        let conn = read_shape(r, out)?;
        if conn & 0x02 != 0 {
            walk_shapes(r, out, depth + 1, budget)?;
        }
        if conn & 0x01 == 0 {
            return Ok(());
        }
    }
}

fn read_shape<'a>(r: &mut Reader<'a>, out: &mut Vec<&'a [u8]>) -> R<u16> {
    let start = r.pos;
    let header_len = r.u32()? as usize;
    let kind = r.u16()?;
    let conn = r.u16()?;
    r.skip(40 + 40)?;
    let options = r.u32()?;
    if options & (1 << 17) != 0 {
        r.skip(32)?;
    }
    if options & (1 << 16) != 0 {
        r.skip(28)?;
    }
    if options & (1 << 18) != 0 {
        r.skip(278)?;
    }
    let consumed = r.pos;
    let declared = start + 4 + header_len;
    if declared > consumed && declared - consumed <= 64 * 1024 && declared <= r.buf.len() {
        let surplus = declared - consumed;
        let mut recovered = false;
        if kind != 6 && surplus >= 8 {
            let a = r.u32()? as usize;
            let b = r.u32()? as usize;
            if a + b == surplus - 8 && b > 0 {
                r.skip(a)?;
                out.push(r.bytes(b)?);
                recovered = true;
            }
        }
        if !recovered {
            r.seek(declared)?;
        }
    }
    let points = |r: &mut Reader<'a>, attrs: bool| -> R<()> {
        r.skip(4)?;
        let n = r.u32()? as usize;
        r.skip(4)?;
        let bytes = n.checked_mul(if attrs { 9 } else { 8 }).ok_or(Short)?;
        r.skip(bytes)
    };
    match kind {
        0 | 2 | 3 => r.skip(8)?,
        1 | 4 => r.skip(12)?,
        5 | 7 => points(r, false)?,
        6 => {
            r.skip(4)?;
            let n = r.u32()? as usize;
            if n > 0 {
                out.push(r.bytes(n)?);
            }
        }
        8 => r.skip(24)?,
        9 => {}
        10 | 11 => points(r, true)?,
        _ => {
            let a = r.u32()? as usize;
            r.skip(a)?;
            let b = r.u32()? as usize;
            r.skip(b)?;
        }
    }
    Ok(conn)
}

/// 본문 문단 목록 뒤 추가 정보 블록(u32 id·u32 길이·데이터, id 0 이 끝) — #1 이 포함 그림: 이름 16바이트, 32바이트째부터 그림 바이트.
fn embedded_images<'a>(r: &mut Reader<'a>, ctx: &mut Ctx) -> HashMap<u32, (&'a [u8], String)> {
    let mut out = HashMap::new();
    while r.remaining() >= 8 {
        let (Ok(id), Ok(len)) = (r.u32(), r.u32()) else { break };
        if id == 0 {
            break;
        }
        let Ok(data) = r.bytes(len as usize) else { break };
        if id != 1 || data.len() <= 32 {
            continue;
        }
        let name = johab::decode_hwp3_string(&data[..16]);
        let n = ctx.pic_id(name.clone());
        out.insert(n, (&data[32..], name));
    }
    out
}

// ───────────────────────── 마크다운 ─────────────────────────

/// 레이아웃 표 해체(kordoc `flattenLayoutTables`, HWP5·HWP3 에만 쓰는 정책): 행 3 이하·열 4 미만인 표가 줄바꿈이 많거나(>5)
/// 행 2 이하에 글이 많으면(>300) 칸마다 문단으로. 중첩 표를 품은 짧은 서식 틀(600자 이하)은 그대로.
fn flatten_layout_tables(blocks: Vec<Block>) -> Vec<Block> {
    let mut out = Vec::new();
    for b in blocks {
        let Block::Table(t) = &b else {
            out.push(b);
            continue;
        };
        if (t.rows == 1 && t.cols == 1) || t.rows > 3 {
            out.push(b);
            continue;
        }
        let texts: Vec<String> = t.cells.iter().map(|c| plain_text(&c.blocks, "\n")).collect();
        let newlines: usize = texts.iter().map(|s| s.matches('\n').count()).sum();
        let len: usize = texts.iter().map(|s| s.encode_utf16().count()).sum();
        let nested = t.cells.iter().any(|c| c.blocks.iter().any(|x| matches!(x, Block::Table(_))));
        let frame = nested && len <= 600;
        if !frame && t.cols < 4 && (newlines > 5 || (t.rows <= 2 && len > 300)) {
            let Block::Table(t) = b else { continue };
            for c in t.cells {
                if c.blocks.iter().any(|x| !matches!(x, Block::Para(_))) {
                    out.extend(flatten_layout_tables(c.blocks));
                } else {
                    let s = plain_text(&c.blocks, "\n");
                    out.extend(s.lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| Block::Para(l.to_string())));
                }
            }
            continue;
        }
        out.push(b);
    }
    out
}

/// 글 거르기: 이 크레이트 공통 + `$`(수식 표지) + `<`(글 속 `<평가 …>` 가 HTML 태그로 읽히지 않게 — kordoc `escapeLiteralTags` 와 같은 뜻).
fn escape(s: &str) -> String {
    crate::doc_import::escape_inline(s).replace('$', "\\$").replace('<', "\\<")
}

struct Render<'a> {
    images: &'a HashMap<u32, String>,
}

impl Render<'_> {
    fn blocks(&self, blocks: &[Block], out: &mut String) {
        for b in blocks {
            match b {
                Block::Para(t) => {
                    let body = t.trim_end_matches(['\r', '\n']);
                    if body.trim().is_empty() {
                        continue;
                    }
                    let md = body.lines().map(|l| crate::doc_import::escape_line_start(&escape(l))).collect::<Vec<_>>().join("  \n");
                    crate::doc_import::push_block(out, &md);
                }
                Block::Image(id) => {
                    if let Some(link) = self.images.get(id) {
                        crate::doc_import::push_block(out, link);
                    }
                }
                Block::Table(t) => self.table(t, out),
            }
        }
    }

    fn cell(&self, blocks: &[Block]) -> String {
        blocks
            .iter()
            .filter_map(|b| match b {
                Block::Para(t) => Some(escape(t.trim())),
                Block::Image(id) => self.images.get(id).cloned(),
                Block::Table(t) => Some(escape(&table_flat(t))),
            })
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn table(&self, t: &Table, out: &mut String) {
        // 캡션은 표 앞에 굵게(kordoc 과 같은 자리)
        if !t.caption.trim().is_empty() {
            crate::doc_import::push_block(out, &format!("**{}**", escape(t.caption.trim())));
        }
        if t.rows == 1 && t.cols == 1 {
            for c in &t.cells {
                self.blocks(&c.blocks, out);
            }
        } else {
            // 겹침 정리(kordoc `resolveCellOverlaps`의 뜻): 먼저 나온 셀이 칸을 차지하고, 앵커가 앞 셀 영역에 떨어진 셀은 글을 앞 셀에 잇는다
            let mut owner: HashMap<(usize, usize), usize> = HashMap::new();
            let mut grid = vec![vec![String::new(); t.cols]; t.rows];
            let mut anchor: Vec<(usize, usize)> = Vec::new();
            for c in &t.cells {
                let text = self.cell(&c.blocks);
                if let Some(&o) = owner.get(&(c.row, c.col)) {
                    let (r, cc) = anchor[o];
                    if !text.is_empty() {
                        let cell = &mut grid[r][cc];
                        if !cell.is_empty() {
                            cell.push('\n');
                        }
                        cell.push_str(&text);
                    }
                    continue;
                }
                if c.row >= t.rows || c.col >= t.cols {
                    continue;
                }
                let idx = anchor.len();
                anchor.push((c.row, c.col));
                for r in c.row..(c.row + c.row_span).min(t.rows) {
                    for cc in c.col..(c.col + c.col_span).min(t.cols) {
                        owner.entry((r, cc)).or_insert(idx);
                    }
                }
                grid[c.row][c.col] = text;
            }
            // 어느 셀도 시작하지 않는 열·행(셀 기하의 1단위 어긋남이 만든 가짜 경계 — 병합 폭으로만 덮인다)은 뺀다(kordoc 표 짓기와 같은 결과)
            let used_cols: Vec<bool> = (0..t.cols).map(|c| anchor.iter().any(|a| a.1 == c)).collect();
            let grid: Vec<Vec<String>> = grid
                .into_iter()
                .enumerate()
                .filter(|(r, _)| anchor.iter().any(|a| a.0 == *r))
                .map(|(_, row)| row.into_iter().zip(&used_cols).filter(|(_, u)| **u).map(|(c, _)| c).collect())
                .collect();
            // 오른쪽 끝 빈 열(서식의 빈 입력란)도 뺀다 — kordoc 기본(`--keep-empty-cols` 꺼짐)과 같다. 다만 중첩 표를 품은 칸이 있는
            // 열은 글이 없어도 남긴다(kordoc 4.24.43 `holdsTable` — 결재표 마지막 열이 빈 서명·체크 칸 표뿐이면 열째 잘렸다)
            let table_cols: Vec<bool> = (0..t.cols)
                .filter(|&c| used_cols[c])
                .map(|c| t.cells.iter().any(|x| x.col == c && x.row < t.rows && x.blocks.iter().any(|b| matches!(b, Block::Table(_)))))
                .collect();
            let keep = (0..grid.first().map_or(0, Vec::len))
                .rev()
                .find(|&c| table_cols.get(c).copied().unwrap_or(false) || grid.iter().any(|r| !r[c].trim().is_empty()))
                .map_or(1, |c| c + 1);
            let grid: Vec<Vec<String>> = grid.into_iter().map(|mut r| {
                r.truncate(keep);
                r
            }).collect();
            crate::doc_import::push_block(out, &crate::doc_import::pipe_table(&grid));
        }
    }
}

fn image_ext(name: &str, data: &[u8]) -> &'static str {
    let lower = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    for e in ["png", "jpg", "jpeg", "gif", "bmp", "wmf", "emf", "tif", "tiff"] {
        if lower == e {
            return e;
        }
    }
    if data.starts_with(b"\x89PNG") {
        "png"
    } else if data.starts_with(&[0xFF, 0xD8]) {
        "jpg"
    } else if data.starts_with(b"GIF8") {
        "gif"
    } else if data.starts_with(b"BM") {
        "bmp"
    } else {
        "bin"
    }
}

fn collect_images(blocks: &[Block], order: &mut Vec<u32>) {
    for b in blocks {
        match b {
            Block::Image(id) if !order.contains(id) => order.push(*id),
            Block::Table(t) => t.cells.iter().for_each(|c| collect_images(&c.blocks, order)),
            _ => {}
        }
    }
}

/// HWP 3.0 → 마크다운. 암호 문서는 `password` 로 푼다(비었거나 틀리면 [`DocError::Locked`] — 부르는 쪽이 다시 묻는다).
/// `asset_dir` 이 있으면 포함 그림을 `image<N>.<확장자>` 로 풀고 `asset_prefix` 를 붙여 잇는다(없으면 그림 없음 — HWP 5 갈래와 같다).
pub fn hwp3_to_markdown(bytes: &[u8], asset_dir: Option<&Path>, asset_prefix: &str, password: &str) -> Result<Doc, DocError> {
    let plain;
    let mut src = bytes;
    read_header(src)?;
    if is_encrypted(src) {
        if password.is_empty() {
            return Err(DocError::Locked);
        }
        plain = decrypt(src, password)?;
        src = &plain;
    }
    let header = read_header(src)?;
    let start = FIXED_HEADER + header.info_block_len;
    let tail = src.get(start..).ok_or_else(|| DocError::Open("HWP 3.0: info block truncated".into()))?;
    let body = if header.compressed { inflate_capped(tail)? } else { tail.to_vec() };

    let mut ctx = Ctx::default();
    let mut blocks = Vec::new();
    let mut r = Reader::new(&body);
    let mut bins = HashMap::new();
    if skip_fonts_and_styles(&mut r).is_ok() {
        if parse_paragraph_list(&mut r, &mut ctx, &mut blocks).is_err() {
            ctx.partial = true;
        }
        bins = embedded_images(&mut r, &mut ctx);
    }
    let mut all = std::mem::take(&mut ctx.header);
    all.extend(blocks);
    all.append(&mut ctx.footer);
    let mut all = flatten_layout_tables(all);

    // 그림: 문서에 나오는 차례로 image1.. — 바이트가 없는 그림(바깥 연결·OLE)은 뺀다
    let mut order = Vec::new();
    collect_images(&all, &mut order);
    // 본문 어디에서도 부르지 않는 포함 그림은 끝에 붙인다(kordoc 과 같다 — 실물 대조 한신교회중등부주보 `E$$00046.jpg`)
    let mut orphans: Vec<u32> = bins.keys().copied().filter(|id| !order.contains(id)).collect();
    orphans.sort_unstable();
    for id in orphans {
        order.push(id);
        all.push(Block::Image(id));
    }
    let mut links = HashMap::new();
    let mut images = 0usize;
    // 그림 상한(개수·하나·합계 — 넘으면 건너뛰고 센다). `order` 에 같은 id 가 두 번 있어도 한 번만 센다
    let mut budget = crate::import_limits::ImageBudget::new();
    let mut over = std::collections::HashSet::new();
    if let Some(dir) = asset_dir {
        for id in order {
            if links.contains_key(&id) || over.contains(&id) {
                continue;
            }
            let Some((data, name)) = bins.get(&id) else { continue };
            if data.len() > MAX_BIN {
                continue;
            }
            let ext = image_ext(name, data);
            if ext == "bin" {
                // 쓸 수 없는 그림 형식(PCX·EPS·AI 등) — kordoc 처럼 이름만 자리 표시로 남긴다(실물 대조에서 본 꼴 `[이미지 E$$00004.pcx]`)
                links.insert(id, format!("\\[이미지 {}\\]", escape(name)));
                continue;
            }
            if !budget.admit(data.len() as u64) {
                over.insert(id);
                continue;
            }
            images += 1;
            let file = format!("image{images}.{ext}");
            if std::fs::create_dir_all(dir).is_err() || std::fs::write(dir.join(&file), data).is_err() {
                images -= 1;
                continue;
            }
            let target = format!("{asset_prefix}{file}");
            links.insert(id, if target.contains(' ') { format!("![](<{target}>)") } else { format!("![]({target})") });
        }
    }

    let mut out = String::new();
    Render { images: &links }.blocks(&all, &mut out);
    if !ctx.pieces.is_empty() {
        out = out
            .chars()
            .map(|c| match (c as u32).checked_sub(0xF0000).and_then(|i| ctx.pieces.get(i as usize)) {
                Some(p) => p.clone(),
                None => c.to_string(),
            })
            .collect();
    }
    if !out.is_empty() {
        out.push('\n');
    }
    Ok(Doc { markdown: out, images, skipped_images: budget.skipped() })
}

/// 시험·짓기용: 최소 HWP 3.0 파일을 짓는다(kordoc 이 읽는 꼴 — 13차 고정물·오라클 대조).
#[cfg(test)]
pub(crate) mod build {
    use super::*;
    use std::io::Write as _;

    pub(crate) fn hchars(s: &str) -> Vec<u16> {
        s.chars().map(|c| johab::encode(c).expect("encodable")).collect()
    }

    /// 문단 글 조각.
    pub(crate) enum Piece {
        Text(String),
        /// 표·글상자·수식(84 info, 셀 기하, 셀 글, 캡션). `kind` 0 표·2 수식.
        Table { kind: u16, inline: bool, cells: Vec<((u16, u16, u16, u16), Vec<Vec<Piece>>)>, caption: Vec<Vec<Piece>> },
        /// 각주(번호, 내용 문단들)
        Note(u16, Vec<Vec<Piece>>),
        /// 개요 번호(수준, 수준별 번호)
        Outline(u8, [u16; 7]),
        /// 머리말(true = 꼬리말)
        HeaderFooter(bool, Vec<Vec<Piece>>),
        /// 숨은 설명
        Hidden(Vec<Vec<Piece>>),
        /// 포함 그림(내부 이름)
        Picture(String),
    }

    fn ctrl_head(out: &mut Vec<u8>, ch: u16, val: u32) {
        out.extend(ch.to_le_bytes());
        out.extend(val.to_le_bytes());
        out.extend(ch.to_le_bytes());
    }

    /// 문단 하나의 글자 흐름 → (바이트, hchar 수)
    fn stream(pieces: &[Piece]) -> (Vec<u8>, usize) {
        let mut out = Vec::new();
        let mut n = 0;
        for p in pieces {
            match p {
                Piece::Text(s) => {
                    for h in hchars(s) {
                        out.extend(h.to_le_bytes());
                        n += 1;
                    }
                }
                Piece::Outline(level, numbers) => {
                    out.extend(28u16.to_le_bytes());
                    let mut info = vec![0u8; 62];
                    info[0] = 1;
                    info[3] = *level;
                    for (k, v) in numbers.iter().enumerate() {
                        info[4 + k * 2..6 + k * 2].copy_from_slice(&v.to_le_bytes());
                    }
                    out.extend(info);
                    n += 32;
                }
                Piece::Table { kind, inline, cells, caption } => {
                    ctrl_head(&mut out, 10, 0);
                    let mut info = vec![0u8; 84];
                    info[8] = if *inline { 0 } else { 1 };
                    info[78..80].copy_from_slice(&kind.to_le_bytes());
                    info[80..82].copy_from_slice(&(cells.len() as u16).to_le_bytes());
                    out.extend(info);
                    for ((x, y, w, h), _) in cells {
                        let mut c = vec![0u8; 27];
                        for (o, v) in [(4, x), (6, y), (8, w), (10, h)] {
                            c[o..o + 2].copy_from_slice(&v.to_le_bytes());
                        }
                        out.extend(c);
                    }
                    for (_, paras) in cells {
                        out.extend(list(paras));
                    }
                    out.extend(list(caption));
                    n += 4;
                }
                Piece::Note(num, paras) => {
                    ctrl_head(&mut out, 17, 0);
                    let mut info = vec![0u8; 14];
                    info[8..10].copy_from_slice(&num.to_le_bytes());
                    out.extend(info);
                    out.extend(list(paras));
                    n += 4;
                }
                Piece::HeaderFooter(footer, paras) => {
                    ctrl_head(&mut out, 16, 0);
                    let mut info = vec![0u8; 10];
                    info[8] = u8::from(*footer);
                    out.extend(info);
                    out.extend(list(paras));
                    n += 4;
                }
                Piece::Hidden(paras) => {
                    ctrl_head(&mut out, 15, 0);
                    out.extend([0u8; 8]);
                    out.extend(list(paras));
                    n += 4;
                }
                Piece::Picture(name) => {
                    ctrl_head(&mut out, 11, 0);
                    let mut info = vec![0u8; 348];
                    info[74] = 2;
                    info[83..83 + name.len()].copy_from_slice(name.as_bytes());
                    out.extend(info);
                    out.extend(list(&[]));
                    n += 4;
                }
            }
        }
        out.extend(13u16.to_le_bytes());
        (out, n + 1)
    }

    /// 문단 목록(끝 = 빈 문단 43바이트)
    pub(crate) fn list(paras: &[Vec<Piece>]) -> Vec<u8> {
        let mut out = Vec::new();
        for p in paras {
            let (s, n) = stream(p);
            out.push(0); // follow_prev = 0 → 문단 모양 187바이트
            out.extend((n as u16).to_le_bytes());
            out.extend(1u16.to_le_bytes()); // 줄 1개
            out.push(0); // include_char_shape
            out.extend([0u8; 1 + 4 + 1 + 31]);
            out.extend([0u8; PARA_SHAPE_SIZE]);
            out.extend([0u8; LINE_INFO_SIZE]);
            out.extend(s);
        }
        out.extend([0u8; 43]);
        out
    }

    fn deflate(data: &[u8]) -> Vec<u8> {
        let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    /// HWP 3.0 파일. `password` 가 있으면 kordoc 이 푸는 꼴로 잠근다(압축 + 암호 확인 256바이트 + DES-ECB).
    pub(crate) fn document(title: &str, paras: &[Vec<Piece>], pictures: &[(&str, &[u8])], compressed: bool, password: Option<&str>) -> Vec<u8> {
        let mut body = Vec::new();
        for _ in 0..7 {
            body.extend(0u16.to_le_bytes());
        }
        body.extend(0u16.to_le_bytes());
        body.extend(list(paras));
        for (name, data) in pictures {
            let mut d = vec![0u8; 32];
            d[..name.len()].copy_from_slice(name.as_bytes());
            d.extend_from_slice(data);
            body.extend(1u32.to_le_bytes());
            body.extend((d.len() as u32).to_le_bytes());
            body.extend(d);
        }
        body.extend(0u32.to_le_bytes());

        let mut out = Vec::new();
        out.extend_from_slice(b"HWP Document File V3.00 \x1A\x01\x02\x03\x04\x05");
        let mut info = vec![0u8; DOC_INFO_SIZE];
        let compressed = compressed || password.is_some();
        info[96] = u8::from(password.is_some());
        info[124] = u8::from(compressed);
        out.extend(info);
        let mut summary = vec![0u8; DOC_SUMMARY_SIZE];
        for (k, h) in hchars(title).into_iter().take(55).enumerate() {
            summary[k * 2..k * 2 + 2].copy_from_slice(&h.to_le_bytes());
        }
        out.extend(summary);
        match password {
            Some(pw) => {
                let mut plain = vec![0x5Au8; PASSWORD_PREFIX];
                plain.extend(body);
                let mut z = deflate(&plain);
                while z.len() % 8 != 0 {
                    z.push(0);
                }
                des_ecb(&mut z, derive_des_key(pw), true);
                out.extend(z);
            }
            None if compressed => out.extend(deflate(&body)),
            None => out.extend(body),
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::build::{Piece, document};
    use super::*;

    fn t(s: &str) -> Piece {
        Piece::Text(s.into())
    }

    fn sample() -> Vec<Vec<Piece>> {
        vec![
            vec![Piece::HeaderFooter(false, vec![vec![t("머리말 글")]]), t("첫 문단입니다.")],
            vec![Piece::Outline(0, [2, 0, 0, 0, 0, 0, 0]), t("  사업 개요")],
            vec![Piece::Outline(3, [2, 1, 1, 3, 0, 0, 0]), t("세부 항목")],
            vec![t("각주 붙은 글"), Piece::Note(1, vec![vec![t("각주 내용")]]), t(" 뒤.")],
            vec![Piece::Hidden(vec![vec![t("숨은 설명")]]), t("숨김 뒤 글")],
            vec![Piece::Table {
                kind: 0,
                inline: false,
                cells: vec![
                    ((0, 0, 100, 50), vec![vec![t("항목")]]),
                    ((100, 0, 100, 50), vec![vec![t("값")]]),
                    ((0, 50, 100, 50), vec![vec![t("가")]]),
                    ((100, 50, 100, 50), vec![vec![t("1")]]),
                ],
                caption: vec![],
            }],
            vec![t("수식 "), Piece::Table { kind: 2, inline: true, cells: vec![((0, 0, 10, 10), vec![vec![t("a over b")]])], caption: vec![] }, t(" 끝")],
            vec![Piece::HeaderFooter(true, vec![vec![t("꼬리말 글")]]), t("마지막 *문단* $5")],
        ]
    }

    const WANT: &str = "머리말 글\n\n첫 문단입니다.\n\nII. 사업 개요\n\n다. 세부 항목\n\n각주 붙은 글1) 뒤. (주: 1) 각주 내용)\n\n숨김 뒤 글\n\n| 항목 | 값 |\n| --- | --- |\n| 가 | 1 |\n\n수식 $\\frac{a}{b}$ 끝\n\n마지막 \\*문단\\* \\$5\n\n꼬리말 글\n";

    #[test]
    fn plain_and_compressed_documents_read() {
        for compressed in [false, true] {
            let bytes = document("시험 제목", &sample(), &[], compressed, None);
            assert!(is_hwp3(&bytes));
            assert_eq!(read_header(&bytes).unwrap().title, "시험 제목");
            let d = hwp3_to_markdown(&bytes, None, "", "").unwrap();
            assert_eq!(d.markdown, WANT, "compressed={compressed}");
        }
    }

    #[test]
    fn sniff_routes_hwp3_and_locked_documents_need_the_right_password() {
        let sealed = document("t", &sample(), &[], true, Some("열쇠3"));
        assert_eq!(crate::doc_import::sniff(&sealed), crate::doc_import::DocKind::Hwp3);
        assert!(is_encrypted(&sealed));
        assert_eq!(crate::doc_import::to_markdown(&sealed, None, "").map(|_| ()), Err(DocError::Locked));
        assert_eq!(crate::doc_import::to_markdown_with_password(&sealed, None, "", "틀림").map(|_| ()), Err(DocError::Locked));
        let (kind, d) = crate::doc_import::to_markdown_with_password(&sealed, None, "", "열쇠3").unwrap();
        assert_eq!((kind, d.markdown.as_str()), (crate::doc_import::DocKind::Hwp3, WANT));
    }

    #[test]
    fn des_key_derivation_spreads_seven_bytes_over_eight() {
        // 빈 암호 = 0, 패리티 자리(맨 아래 비트)는 늘 0
        assert_eq!(derive_des_key(""), [0; 8]);
        for pw in ["a", "4321", "열쇠3", "아주 긴 비밀번호 1234567890"] {
            assert!(derive_des_key(pw).iter().all(|b| b & 1 == 0), "{pw}");
        }
        // "a" = UTF-16LE 61 00 → ring[0] = ROL1(0x61) = 0xC2, 나머지 0 → 첫 7비트 1100001, 다음 키 바이트에 남은 1비트 0
        assert_eq!(derive_des_key("a"), [0xC2, 0, 0, 0, 0, 0, 0, 0]);
        // DES 왕복
        let mut d = *b"12345678abcdefgh";
        des_ecb(&mut d, derive_des_key("pw"), true);
        assert_ne!(&d, b"12345678abcdefgh");
        des_ecb(&mut d, derive_des_key("pw"), false);
        assert_eq!(&d, b"12345678abcdefgh");
    }

    #[test]
    fn merged_cells_follow_the_kordoc_geometry_rule() {
        // 머리 칸이 두 열을 덮는 표: 위 (0,0,200), 아래 (0,·,100)·(100,·,100)
        let info: Vec<u8> = [(0u16, 0u16, 200u16, 50u16), (0, 50, 100, 50), (100, 50, 100, 50)]
            .iter()
            .flat_map(|&(x, y, w, h)| {
                let mut c = vec![0u8; 27];
                for (o, v) in [(4, x), (6, y), (8, w), (10, h)] {
                    c[o..o + 2].copy_from_slice(&v.to_le_bytes());
                }
                c
            })
            .collect();
        let (rows, cols, cells) = cell_grid(&info, 3);
        assert_eq!((rows, cols), (2, 2));
        assert_eq!(cells, vec![(0, 0, 1, 2), (1, 0, 1, 1), (1, 1, 1, 1)]);
    }

    #[test]
    fn pictures_are_saved_from_the_additional_info_block() {
        let dir = tempfile::tempdir().unwrap();
        let png = b"\x89PNG\r\n\x1a\nfakepng-bytes";
        let paras = vec![vec![t("그림 앞")], vec![Piece::Picture("E$$00000.png".into())], vec![Piece::Picture("missing.jpg".into())]];
        let bytes = document("t", &paras, &[("E$$00000.png", png)], true, None);
        let d = hwp3_to_markdown(&bytes, Some(dir.path()), "x.assets/", "").unwrap();
        assert_eq!(d.images, 1);
        assert_eq!(d.markdown, "그림 앞\n\n![](x.assets/image1.png)\n");
        assert_eq!(std::fs::read(dir.path().join("image1.png")).unwrap(), png);

        // 쓸 수 없는 형식(PCX)은 이름 자리 표시, 본문이 부르지 않는 그림은 끝에(kordoc 과 같다 — 실물 대조)
        let dir = tempfile::tempdir().unwrap();
        let paras = vec![vec![Piece::Picture("E$$00001.pcx".into())], vec![t("끝 글")]];
        let bytes = document("t", &paras, &[("E$$00001.pcx", b"\x0a\x05\x01pcx"), ("E$$00002.jpg", b"\xFF\xD8jpeg")], true, None);
        let d = hwp3_to_markdown(&bytes, Some(dir.path()), "", "").unwrap();
        assert_eq!(d.images, 1);
        assert_eq!(d.markdown, "\\[이미지 E\\$\\$00001.pcx\\]\n\n끝 글\n\n![](image1.jpg)\n");
    }

    /// 그림 상한(2026-11-13): 한 장 상한·개수를 넘는 그림은 건너뛰고 세며, 글은 그대로다. 경계 크기는 받는다.
    #[test]
    fn pictures_over_the_limits_are_skipped_and_counted() {
        use crate::import_limits::{Limits, with_test_limits};
        let png = |n: usize| [b"\x89PNG".as_slice(), &vec![0u8; n - 4]].concat();
        let (a, b, c, d) = (png(10), png(11), png(10), png(10));
        let names = ["E$$00000.png", "E$$00001.png", "E$$00002.png", "E$$00003.png"];
        let mut paras = vec![vec![t("앞 글")]];
        paras.extend(names.iter().map(|n| vec![Piece::Picture((*n).into())]));
        let bytes = document("t", &paras, &[(names[0], &a), (names[1], &b), (names[2], &c), (names[3], &d)], true, None);
        let dir = tempfile::tempdir().unwrap();
        let got = with_test_limits(Limits { count: 2, image_bytes: 10, total_bytes: 100 }, || hwp3_to_markdown(&bytes, Some(dir.path()), "x.assets/", "")).unwrap();
        // 10(경계) 받음 · 11 건너뜀 · 10 받음 · 10 개수 초과 건너뜀
        assert_eq!((got.images, got.skipped_images), (2, 2), "{}", got.markdown);
        assert_eq!(got.markdown, "앞 글\n\n![](x.assets/image1.png)\n\n![](x.assets/image2.png)\n");
        // 정상: 기본 상한이면 모두
        let dir = tempfile::tempdir().unwrap();
        let got = hwp3_to_markdown(&bytes, Some(dir.path()), "x.assets/", "").unwrap();
        assert_eq!((got.images, got.skipped_images), (4, 0));
    }

    #[test]
    fn broken_streams_keep_what_was_read() {
        let mut bytes = document("t", &sample(), &[], false, None);
        // 꼬리를 잘라도 앞 문단은 남는다
        bytes.truncate(bytes.len() - 120);
        let d = hwp3_to_markdown(&bytes, None, "", "").unwrap();
        assert!(d.markdown.starts_with("머리말 글\n\n첫 문단입니다."), "{}", d.markdown);
        // 머리가 잘리면 실패
        assert!(matches!(hwp3_to_markdown(&bytes[..500], None, "", ""), Err(DocError::Open(_))));
        // 압축 안 된 암호 본문은 kordoc 처럼 거절
        let mut odd = document("t", &sample(), &[], false, None);
        odd[PASSWORD_FLAG] = 1;
        assert!(matches!(hwp3_to_markdown(&odd, None, "", "x"), Err(DocError::Open(m)) if m.contains("uncompressed")));
    }

    /// 오라클 고정물: `LUMI_KORDOC_FIXTURES=<폴더>` 면 HWP 3.0 고정물을 써 둔다 — 원본 엔진 kordoc 으로 풀어 본다
    /// (`node kordoc/dist/cli.js <파일> [--password 4321]`, 결과는 PORTING.md 13차 절).
    #[test]
    #[ignore]
    fn write_kordoc_hwp3_fixtures() {
        let Some(dir) = std::env::var_os("LUMI_KORDOC_FIXTURES") else { return };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("plain3.hwp"), document("시험 제목", &sample(), &[], false, None)).unwrap();
        std::fs::write(dir.join("packed3.hwp"), document("시험 제목", &sample(), &[], true, None)).unwrap();
        std::fs::write(dir.join("locked3.hwp"), document("시험 제목", &sample(), &[], true, Some("4321"))).unwrap();
        std::fs::write(dir.join("ours3.md"), WANT).unwrap();
        let merged = merged_sample();
        std::fs::write(dir.join("merged3.hwp"), document("t", &merged, &[], true, None)).unwrap();
        std::fs::write(dir.join("merged3.md"), hwp3_to_markdown(&document("t", &merged, &[], true, None), None, "", "").unwrap().markdown).unwrap();
    }

    /// 실물 대조: `LUMI_HWP3_LIST=<경로 목록 파일>`·`LUMI_HWP3_OUT=<폴더>` 면 목록의 HWP 3.0 파일마다 `<차례>.ours.md` 를 쓴다(패닉도 잡아 적는다).
    /// kordoc 출력과 견주는 것은 PORTING.md 13차 절의 대조 스크립트.
    #[test]
    #[ignore]
    fn real_hwp3_corpus() {
        let (Some(list), Some(out)) = (std::env::var_os("LUMI_HWP3_LIST"), std::env::var_os("LUMI_HWP3_OUT")) else { return };
        let out = std::path::PathBuf::from(out);
        std::fs::create_dir_all(&out).unwrap();
        let list = std::fs::read_to_string(list).unwrap();
        let mut report = String::new();
        for (i, path) in list.lines().filter(|l| !l.trim().is_empty()).enumerate() {
            let bytes = std::fs::read(path.trim()).unwrap();
            let t0 = std::time::Instant::now();
            let assets = std::env::var_os("LUMI_HWP3_ASSETS").map(|_| out.join(format!("{i}.assets")));
            let r = std::panic::catch_unwind(|| hwp3_to_markdown(&bytes, assets.as_deref(), "", ""));
            let ms = t0.elapsed().as_millis();
            let status = match r {
                Ok(Ok(d)) => {
                    std::fs::write(out.join(format!("{i}.ours.md")), &d.markdown).unwrap();
                    format!("ok {} {}", d.markdown.chars().count(), d.images)
                }
                Ok(Err(e)) => format!("err {e}"),
                Err(_) => "panic".to_string(),
            };
            report.push_str(&format!("{i}\t{ms}\t{status}\t{}\n", path.trim()));
        }
        std::fs::write(out.join("report.tsv"), report).unwrap();
    }

    fn merged_sample() -> Vec<Vec<Piece>> {
        vec![
            vec![
                t("앞 글 "),
                Piece::Table {
                    kind: 0,
                    inline: true,
                    cells: vec![
                        ((0, 0, 200, 50), vec![vec![t("머리")]]),
                        ((0, 50, 100, 50), vec![vec![t("왼")]]),
                        ((100, 50, 100, 50), vec![vec![t("오른")]]),
                    ],
                    caption: vec![vec![t("표 1 시험")]],
                },
                t(" 뒤 글"),
            ],
            vec![t("끝 문단")],
        ]
    }

    /// 오른쪽 끝 빈 열이라도 중첩 표(빈 서명 칸 표)를 품은 칸의 열은 남긴다 — kordoc 4.24.43 `holdsTable`(PORTING 17차).
    #[test]
    fn trailing_column_with_nested_table_is_kept() {
        let cell = |row, col, blocks| Cell { row, col, row_span: 1, col_span: 1, blocks };
        let sign = Table { rows: 1, cols: 2, cells: vec![cell(0, 0, vec![]), cell(0, 1, vec![])], caption: String::new() };
        let outer = |nested: bool| Table {
            rows: 2,
            cols: 3,
            cells: vec![
                cell(0, 0, vec![Block::Para("담당".into())]),
                cell(0, 1, vec![Block::Para("과장".into())]),
                cell(0, 2, if nested { vec![Block::Table(sign.clone())] } else { vec![] }),
                cell(1, 0, vec![Block::Para("가".into())]),
                cell(1, 1, vec![]),
                cell(1, 2, vec![]),
            ],
            caption: String::new(),
        };
        let render = |t: Table| {
            let mut out = String::new();
            Render { images: &HashMap::new() }.blocks(&[Block::Table(t)], &mut out);
            out
        };
        assert_eq!(render(outer(false)), "| 담당 | 과장 |\n| --- | --- |\n| 가 |  |");
        assert!(render(outer(true)).starts_with("| 담당 | 과장 | "), "{}", render(outer(true)));
        assert_eq!(render(outer(true)).lines().next().unwrap().matches('|').count(), 4);
    }

    /// 병합 머리 칸·글자처럼 취급한 표(앞·뒤 글 조각)·캡션 — kordoc 과 같은 블록 차례(kordoc 은 병합 표를 HTML 로 낸다).
    #[test]
    fn inline_merged_table_splits_the_paragraph() {
        let d = hwp3_to_markdown(&document("t", &merged_sample(), &[], true, None), None, "", "").unwrap();
        assert_eq!(d.markdown, "앞 글\n\n**표 1 시험**\n\n| 머리 |  |\n| --- | --- |\n| 왼 | 오른 |\n\n뒤 글\n\n끝 문단\n");
    }
}
