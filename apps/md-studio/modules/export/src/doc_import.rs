//! 문서 들여오기 — 원본 `LumiMD.Kordoc`(Node 도구 kordoc 을 띄워 아래한글·PDF·엑셀·워드 → 마크다운)를 **Node 없이 순수 Rust**로
//! 다시 한 것(6차 B 재평가). 같은 입력 갈래 중 이 크레이트가 읽는 것:
//!
//! | 갈래 | 길 | 비고 |
//! |---|---|---|
//! | `.hwpx` | [`crate::hwpx_import`](묶음 K) | 그림·표·개요 |
//! | `.hwp`(HWP 5 바이너리) | 여기 [`hwp_to_markdown_with_assets`] — OLE 복합 문서(`cfb`) + 본문 스트림 풀기(`flate2`) + 레코드 | **글·개요 제목·표·그림·수식**(7차 C: `BinData` 저장소 그림 스트림, `HWPTAG_EQEDIT` 수식 스크립트 → LaTeX). 글맵시·글상자 모양은 없다(글상자 글은 문단으로). 암호·배포용 문서는 거절 |
//! | `.hwp`(HWP 3.0 / 한글 97) | [`crate::hwp3_import`](13차, kordoc `src/hwp3` 명세) | 글·개요 번호·표·수식·각주·머리말/꼬리말·포함 그림·글상자 글. 열기 암호(DES)도 kordoc 알고리즘대로 |
//! | `.docx` | 여기 [`docx_to_markdown`] — zip + XML | 제목(스타일 Heading/제목/개요)·목록·굵게/기울임/취소선·링크·표·그림(`media/`) |
//! | `.xlsx`·`.xls`·`.ods` | 여기 [`sheets_to_markdown`] — `calamine` | 시트마다 `## 시트` + 표 |
//! | `.pdf` | [`crate::pdf_import`](7차 C) — `pdf-extract` 로 글자 위치를 받아 kordoc 줄·문단·제목 규칙 | 글·제목·글머리표·탭 칸 표. 그림·표 격자·다단은 없다. 스캔본(글 층 없음)은 [`DocError::NoText`] |
//!
//! - 갈래는 **내용으로** 가린다(이름만 바꾼 파일이 흔하다): zip 안 `word/document.xml`·`xl/workbook.xml`·`mimetype`,
//!   OLE 머리 + `FileHeader` 스트림(HWP) / `Workbook` 스트림(XLS), `HWP Document File V3.00`(HWP 3.0), `%PDF`.
//! - 크기 상한: 압축 푼 스트림 64 MB, 시트 칸 2백만 개. 그림은 [`crate::import_limits`](개수·하나·합계, 넘으면 건너뛰고 [`Doc::skipped_images`] 로 센다).
//! - 그림 이름은 문서 안 이름을 쓰지 않는다(경로 조각·`..` 방지) — `image<N>.<확장자>`.

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::Path;

use crate::import_limits::ImageBudget;

const MAX_STREAM: u64 = 64 << 20;
const MAX_CELLS: usize = 2_000_000;

/// 내용으로 가린 갈래.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocKind {
    Hwpx,
    Hwp,
    /// HWP 3.0(한글 97, OLE 아님 — 13차 [`crate::hwp3_import`])
    Hwp3,
    Docx,
    Xlsx,
    Xls,
    Ods,
    Pdf,
    Unknown,
}

/// 들여오기 실패.
#[derive(Debug, PartialEq, Eq)]
pub enum DocError {
    /// 열지 못했다(깨진 파일).
    Open(String),
    /// 암호가 걸린 문서.
    Locked,
    /// HWP 배포용 문서(본문이 암호화되어 있다).
    Distribution,
    /// 읽지 않는 갈래(PDF 등).
    Unsupported(DocKind),
    /// 너무 크다.
    TooLarge,
    /// 글 층이 없다(스캔한 PDF).
    NoText,
}

impl std::fmt::Display for DocError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DocError::Open(e) => f.write_str(e),
            DocError::Locked => f.write_str("password protected"),
            DocError::Distribution => f.write_str("distribution document"),
            DocError::Unsupported(k) => write!(f, "unsupported: {k:?}"),
            DocError::TooLarge => f.write_str("too large"),
            DocError::NoText => f.write_str("no text layer"),
        }
    }
}

/// 들여온 결과.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Doc {
    pub markdown: String,
    pub images: usize,
    /// 그림 상한([`crate::import_limits`])을 넘어 건너뛴 그림 수.
    pub skipped_images: usize,
}

fn zip_has(bytes: &[u8], name: &str) -> bool {
    zip::ZipArchive::new(Cursor::new(bytes)).is_ok_and(|mut z| z.by_name(name).is_ok())
}

/// 내용으로 갈래를 가린다.
pub fn sniff(bytes: &[u8]) -> DocKind {
    // 창 스레드에서도 부른다: 깨진 zip·OLE 머리에서 패닉하면 「모르는 갈래」
    crate::contained(|| sniff_inner(bytes)).unwrap_or(DocKind::Unknown)
}

fn sniff_inner(bytes: &[u8]) -> DocKind {
    if bytes.starts_with(b"%PDF-") {
        return DocKind::Pdf;
    }
    if bytes.starts_with(b"PK") {
        if crate::hwpx_import::is_hwpx(bytes) {
            return DocKind::Hwpx;
        }
        if zip_has(bytes, "word/document.xml") {
            return DocKind::Docx;
        }
        if zip_has(bytes, "xl/workbook.xml") {
            return DocKind::Xlsx;
        }
        if zip_has(bytes, "content.xml") && zip_has(bytes, "mimetype") {
            return DocKind::Ods;
        }
        return DocKind::Unknown;
    }
    if crate::hwp3_import::is_hwp3(bytes) {
        return DocKind::Hwp3;
    }
    if crate::hwpx_import::is_legacy_hwp(bytes)
        && let Ok(cf) = cfb::CompoundFile::open(Cursor::new(bytes))
    {
        if cf.is_stream("/FileHeader") {
            return DocKind::Hwp;
        }
        if cf.is_stream("/Workbook") || cf.is_stream("/Book") {
            return DocKind::Xls;
        }
    }
    DocKind::Unknown
}

// ───────────────────────── 공통 글 규칙 ─────────────────────────

/// 줄(또는 칸·문단) 하나 통째의 글 거르기 — 글 끝은 줄 끝이다.
pub(crate) fn escape_inline(s: &str) -> String {
    escape_inline_with(s, true)
}

/// 글 조각(DOCX run·HWPX `hp:t` 조각처럼 앞뒤에 다른 조각이 붙을 수 있는 것)의 거르기 — 조각 끝에 닿은 `_` 는 이웃을 모르니 막는다.
pub(crate) fn escape_fragment(s: &str) -> String {
    escape_inline_with(s, false)
}

fn escape_inline_with(s: &str, edges_are_line_ends: bool) -> String {
    let s = soft_hyphens(s);
    escape_underscores_with(&s.replace('\\', "\\\\").replace('`', "\\`").replace('*', "\\*").replace('[', "\\[").replace(']', "\\]"), edges_are_line_ends)
}

/// 소프트 하이픈(U+00AD) — 한컴은 보이는 붙임표로 그린다(글머리 `­ 3D 프린터로…`, 증감 칸 `­7,445` = −7,445). 앞뒤가 모두 글자인
/// 낱말 안 꺾임 표시(`infor­mation`)만 두고 `-` 로(kordoc 4.24.13 `sanitizePua`).
pub(crate) fn soft_hyphens(s: &str) -> std::borrow::Cow<'_, str> {
    if !s.contains('\u{AD}') {
        return std::borrow::Cow::Borrowed(s);
    }
    let cs: Vec<char> = s.chars().collect();
    let letter = |i: Option<usize>| i.and_then(|i| cs.get(i)).is_some_and(|c| c.is_alphabetic());
    let out = cs.iter().enumerate().map(|(i, &c)| if c == '\u{AD}' && !(letter(i.checked_sub(1)) && letter(Some(i + 1))) { '-' } else { c }).collect();
    std::borrow::Cow::Owned(out)
}

/// `_` 막기(kordoc 4.22.7 `escapeGfm`): 밑줄 묶음의 양옆이 글자·숫자(낱말 안 `snake_case`)거나, 양옆이 공백·줄 끝(빈칸 선
/// `성명: ______`)이면 CommonMark 에서 강조를 열지도 닫지도 못해 그대로 둔다. 낱말 끝에 붙은 `_강조_` 와 밑줄(셋 이상)뿐인 줄(가로줄이
/// 된다)은 막는다. 글 끝은 줄 끝으로 본다.
pub(crate) fn escape_underscores(s: &str) -> String {
    escape_underscores_with(s, true)
}

/// `edges_are_line_ends` 가 거짓이면 글 앞뒤 끝을 모르는 이웃으로 본다(그 자리에 닿은 묶음은 막는다).
fn escape_underscores_with(s: &str, edges_are_line_ends: bool) -> String {
    if !s.contains('_') {
        return s.to_string();
    }
    let cs: Vec<char> = s.chars().collect();
    let word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric());
    let blank = |c: Option<&char>| match c {
        None => edges_are_line_ends,
        Some(c) => c.is_whitespace(),
    };
    let mut out = String::with_capacity(s.len() + 8);
    let mut i = 0;
    while i < cs.len() {
        if cs[i] != '_' {
            out.push(cs[i]);
            i += 1;
            continue;
        }
        let start = i;
        while i < cs.len() && cs[i] == '_' {
            i += 1;
        }
        let (before, after) = (start.checked_sub(1).map(|k| &cs[k]), cs.get(i));
        let keep = (word(before) && word(after)) || {
            let ls = cs[..start].iter().rposition(|&c| c == '\n').map_or(0, |k| k + 1);
            let le = cs[i..].iter().position(|&c| c == '\n').map_or(cs.len(), |k| i + k);
            let line = &cs[ls..le];
            let only_rule = line.iter().filter(|&&c| c == '_').count() >= 3 && line.iter().all(|&c| c == '_' || c == ' ' || c == '\t');
            blank(before) && blank(after) && !only_rule
        };
        for _ in start..i {
            out.push_str(if keep { "_" } else { "\\_" });
        }
    }
    out
}

/// 둘러싸인 숫자 n → 원 숫자 ⓪①~㊿(51 이상은 괄호 숫자, kordoc `enclosedNumber`·`circledNumber`).
fn enclosed_number(n: u32) -> String {
    let c = match n {
        0 => Some(0x24EA),
        1..=20 => Some(0x2460 + n - 1),
        21..=35 => Some(0x3251 + n - 21),
        36..=50 => Some(0x32B1 + n - 36),
        _ => None,
    };
    c.and_then(char::from_u32).map_or_else(|| format!("({n})"), |c| c.to_string())
}

/// 한컴 번호 글리프(사설 영역, kordoc 4.22.6 `shared/pua.ts`): 원 U+F0288~F0291 = 원 안 0~9(두 자리 번호의 십의 자리 조각도 된다),
/// U+F0292~F029B = 일의 자리 숫자, 네모 U+F02B0~F02B9 = 네모 안 0~9, U+F02BA~F02C2 = 왼쪽에 1~9 를 든 네모(십의 자리 조각),
/// U+F02C3~F02CC = 일의 자리 숫자. 이어진 십·일의 자리 조각은 한 번호(`F0289 F0298` = ⑯). 네모 숫자도 원 숫자로 — 글꼴 없는
/// 소비자가 읽는다.
fn pua_tens(c: char) -> Option<u32> {
    match c as u32 {
        k @ 0xF0288..=0xF0291 => Some(k - 0xF0288),
        k @ 0xF02BA..=0xF02C2 => Some(k - 0xF02B9),
        _ => None,
    }
}

fn pua_units(c: char) -> Option<u32> {
    match c as u32 {
        k @ 0xF0292..=0xF029B => Some(k - 0xF0292),
        k @ 0xF02C3..=0xF02CC => Some(k - 0xF02C3),
        _ => None,
    }
}

/// 글 속 한컴 번호 글리프를 맨 글자로(나머지 사설 영역 글자는 그대로 — 이 크레이트는 kordoc 의 사설 영역 기호 표를 옮기지 않았다).
pub(crate) fn map_pua_numbers(s: &str) -> std::borrow::Cow<'_, str> {
    if !s.chars().any(|c| (0xF0288..=0xF02CC).contains(&(c as u32))) {
        return std::borrow::Cow::Borrowed(s);
    }
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < cs.len() {
        if let (Some(t), Some(u)) = (pua_tens(cs[i]), cs.get(i + 1).copied().and_then(pua_units)) {
            out.push_str(&enclosed_number(t * 10 + u));
            i += 2;
            continue;
        }
        let c = cs[i];
        match (pua_tens(c), c as u32, pua_units(c)) {
            (Some(t), _, _) => out.push_str(&enclosed_number(t)),
            (None, k @ 0xF02B0..=0xF02B9, _) => out.push_str(&enclosed_number(k - 0xF02B0)),
            (None, _, Some(u)) => out.push(char::from_digit(u, 10).unwrap_or(c)),
            _ => out.push(c),
        }
        i += 1;
    }
    std::borrow::Cow::Owned(out)
}

/// 글자 겹치기(HWPX `hp:compose`·HWP 5 `tcps`)의 글(kordoc 4.22.6 `composeText`): 둘러싼 도형(원·사각형 …) 안 한두 자리 숫자는
/// 원 숫자, 그 밖은 겹친 글 그대로(번호 조각은 [`map_pua_numbers`]).
pub(crate) fn compose_text(chars: &str, enclosed: bool) -> String {
    let d = chars.chars().count();
    if enclosed && (1..=2).contains(&d) && chars.chars().all(|c| c.is_ascii_digit()) {
        return enclosed_number(chars.parse().unwrap_or(0));
    }
    map_pua_numbers(chars).into_owned()
}

/// 목록 항목 글 첫머리의 블록 표지 막기(kordoc 4.24.26 `escapeItemHead`): 항목 표지 뒤에 다시 목록 표지(`1. `·`- `·`+ `)나
/// 인용(`>`)이 오면 마크다운이 항목 안에 중첩 목록·인용을 연다(`- 1. 번호로 시작`). 글자 그대로 읽히게 그 표지만 막는다.
pub(crate) fn escape_item_head(s: &str) -> String {
    let spaced = |rest: &str| rest.is_empty() || rest.starts_with(char::is_whitespace);
    if let Some(c) = s.chars().next()
        && matches!(c, '-' | '+' | '*')
        && spaced(&s[1..])
    {
        return format!("\\{s}");
    }
    let d = s.chars().take_while(char::is_ascii_digit).count();
    if (1..=9).contains(&d) && s[d..].starts_with(['.', ')']) && spaced(&s[d + 1..]) {
        return format!("{}\\{}", &s[..d], &s[d..]);
    }
    if s.starts_with('>') {
        return format!("\\{s}");
    }
    s.to_string()
}

pub(crate) fn escape_line_start(s: &str) -> String {
    let t = s.trim_start();
    let numbered = t.split_once(". ").is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    if t.starts_with(['#', '>', '|', '-', '+']) || numbered { format!("\\{s}") } else { s.to_string() }
}

fn cell_text(s: &str) -> String {
    s.trim().replace('|', "\\|").replace('\n', "<br>")
}

/// 칸 격자(행 × 열, 병합으로 빈 칸은 빈 글) → 파이프 표. 첫 행이 머리글.
pub(crate) fn pipe_table(rows: &[Vec<String>]) -> String {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
    let mut out = String::new();
    for (i, r) in rows.iter().enumerate() {
        out.push('|');
        for c in 0..cols {
            out.push(' ');
            out.push_str(&cell_text(r.get(c).map_or("", String::as_str)));
            out.push_str(" |");
        }
        out.push('\n');
        if i == 0 {
            out.push('|');
            for _ in 0..cols {
                out.push_str(" --- |");
            }
            out.push('\n');
        }
    }
    out
}

pub(crate) fn push_block(out: &mut String, block: &str) {
    let block = block.trim_end();
    if block.is_empty() {
        return;
    }
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(block);
}

fn finish(mut out: String) -> String {
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

// ───────────────────────── HWP 5 바이너리 ─────────────────────────

const TAG_BIN_DATA: u16 = 0x12;
const TAG_STYLE: u16 = 0x1A;
const TAG_PARA_HEADER: u16 = 0x42;
const TAG_PARA_TEXT: u16 = 0x43;
const TAG_CTRL_HEADER: u16 = 0x47;
const TAG_LIST_HEADER: u16 = 0x48;
const TAG_TABLE: u16 = 0x4D;
/// 그림 개체(`HWPTAG_SHAPE_COMPONENT_PICTURE` = HWPTAG_BEGIN + 69)
const TAG_PICTURE: u16 = 0x55;
/// 수식 개체(`HWPTAG_EQEDIT` = HWPTAG_BEGIN + 72)
const TAG_EQEDIT: u16 = 0x58;
/// 문단 글 속 개체 자리(확장 조종 11: 그리기 개체·표·수식) — 뒤따르는 조종 머리가 채운다
const OBJ: char = '\u{FFFC}';

/// 레코드 하나.
struct Rec<'a> {
    tag: u16,
    level: u16,
    data: &'a [u8],
}

fn records(buf: &[u8]) -> Vec<Rec<'_>> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + 4 <= buf.len() {
        let h = u32::from_le_bytes([buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]);
        i += 4;
        let tag = (h & 0x3FF) as u16;
        let level = ((h >> 10) & 0x3FF) as u16;
        let mut size = (h >> 20) as usize;
        if size == 0xFFF {
            if i + 4 > buf.len() {
                break;
            }
            size = u32::from_le_bytes([buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]) as usize;
            i += 4;
        }
        let end = (i + size).min(buf.len());
        out.push(Rec { tag, level, data: &buf[i..end] });
        i = end;
    }
    out
}

fn u16_at(d: &[u8], o: usize) -> Option<u16> {
    d.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(d: &[u8], o: usize) -> Option<u32> {
    d.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// 문단 글 레코드(UTF-16LE + 조종 문자) → 글. 확장·인라인 조종 문자(8 글자 묶음)는 건너뛰고, 탭은 탭, 줄 나눔은 `\n`.
fn para_text(d: &[u8]) -> String {
    let units: Vec<u16> = d.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let mut out = Vec::<u16>::new();
    let mut i = 0;
    while i < units.len() {
        let c = units[i];
        match c {
            // 8 글자짜리 조종(확장·인라인): 그림·표·각주 자리 등 — 글이 아니다. 9 는 탭.
            1..=9 | 11 | 12 | 14..=23 => {
                if c == 9 {
                    out.push(b'\t' as u16);
                }
                if c == 11 {
                    out.push(OBJ as u16);
                }
                // 글자 겹침·덧말 자리 — 뒤따르는 조종 머리 `tcps` 가 겹친 글로 채운다(kordoc 4.22.6)
                if c == 23 {
                    out.push(COMPOSE as u16);
                }
                i += 8;
                continue;
            }
            10 => out.push(b'\n' as u16),
            13 => {}
            24 => out.push(b'-' as u16),
            25..=31 => out.push(b' ' as u16),
            0 => {}
            _ => out.push(c),
        }
        i += 1;
    }
    map_pua_numbers(&String::from_utf16_lossy(&out)).into_owned()
}

/// 글자 겹침 자리 표지(비문자 U+FDD0 — 글에 나오지 않는다, 남으면 지운다).
const COMPOSE: char = '\u{FDD0}';

/// `tcps` 조종 머리(ctrl id 뒤 글자 수 WORD·겹친 글자 WCHAR[n]·테두리 종류 BYTE, 0 = 없음) → 겹친 글(kordoc 4.22.6 `CTRL_TCPS`).
fn tcps_text(d: &[u8]) -> Option<String> {
    let n = u16_at(d, 4)? as usize;
    let u: Vec<u16> = d.get(6..6 + 2 * n)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    (n > 0).then(|| compose_text(&String::from_utf16_lossy(&u), d.get(6 + 2 * n).copied().unwrap_or(0) != 0))
}

/// 글 속 첫 겹침 자리를 채운다. 채웠으면 true.
fn fill_compose(text: &mut String, with: &str) -> bool {
    match text.find(COMPOSE) {
        Some(i) => {
            text.replace_range(i..i + COMPOSE.len_utf8(), with);
            true
        }
        None => false,
    }
}

/// 스트림 읽기(상한).
fn read_stream(cf: &mut cfb::CompoundFile<Cursor<&[u8]>>, path: &str) -> Result<Vec<u8>, DocError> {
    let s = cf.open_stream(path).map_err(|e| DocError::Open(e.to_string()))?;
    let mut buf = Vec::new();
    s.take(MAX_STREAM + 1).read_to_end(&mut buf).map_err(|e| DocError::Open(e.to_string()))?;
    if buf.len() as u64 > MAX_STREAM {
        return Err(DocError::TooLarge);
    }
    Ok(buf)
}

fn inflate(raw: &[u8]) -> Result<Vec<u8>, DocError> {
    let mut out = Vec::new();
    flate2::read::DeflateDecoder::new(raw).take(MAX_STREAM + 1).read_to_end(&mut out).map_err(|e| DocError::Open(e.to_string()))?;
    if out.len() as u64 > MAX_STREAM {
        return Err(DocError::TooLarge);
    }
    Ok(out)
}

/// 표 하나를 모으는 중.
struct TableAcc {
    level: u16,
    rows: usize,
    cols: usize,
    cells: HashMap<(usize, usize), String>,
    cur: Option<(usize, usize)>,
    /// `HWPTAG_TABLE` 을 읽었나 — 그 앞 문단 리스트 머리는 캡션이다
    seen_table: bool,
    /// 캡션 문단을 모으는 중
    in_caption: bool,
    caption: String,
    /// 캡션 속성 아래 두 비트 = 3(아래) — kordoc 4.24.5 `captionBelow`
    caption_below: bool,
}

/// DocInfo 의 바이너리 데이터 하나(`HWPTAG_BIN_DATA`): 저장소 이름 `BIN{id:04X}.{ext}`, 압축(0 문서 설정·1 압축·2 안 함).
/// 연결(LINK, 바깥 파일) 그림은 읽지 않는다(`stream` 없음).
struct BinItem {
    stream: Option<String>,
    ext: String,
    compress: u16,
}

fn bin_item(d: &[u8]) -> BinItem {
    let attr = u16_at(d, 0).unwrap_or(0);
    let kind = attr & 0xF;
    let compress = (attr >> 4) & 0x3;
    if kind == 1 || kind == 2 {
        let id = u16_at(d, 2).unwrap_or(0);
        let n = u16_at(d, 4).unwrap_or(0) as usize;
        let u: Vec<u16> = d.get(6..6 + n * 2).unwrap_or(&[]).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let ext = String::from_utf16_lossy(&u).to_ascii_lowercase();
        return BinItem { stream: Some(format!("/BinData/BIN{id:04X}.{ext}")), ext, compress };
    }
    BinItem { stream: None, ext: String::new(), compress }
}

/// 본문을 읽는 동안 쓰는 것(그림 풀기).
struct HwpCtx<'a, 'b> {
    cf: &'b mut cfb::CompoundFile<Cursor<&'a [u8]>>,
    compressed: bool,
    /// 암호 문서의 스트림 열쇠(그림 스트림도 같은 열쇠로 푼다).
    key: Option<[u8; 16]>,
    bins: Vec<BinItem>,
    asset_dir: Option<&'b Path>,
    asset_prefix: &'b str,
    images: usize,
    saved: HashMap<u16, String>,
    /// 그림 상한 몫과 상한 때문에 건너뛴 그림(같은 그림을 두 번 세지 않게)
    budget: ImageBudget,
    over: std::collections::HashSet<u16>,
    /// 이미 마크다운인 조각(그림·수식) — 글에는 사설 영역 글자 하나로 넣었다가 거르기(escape) 뒤에 바꾼다
    pieces: Vec<String>,
}

impl HwpCtx<'_, '_> {
    fn token(&mut self, piece: String) -> String {
        if piece.is_empty() {
            return String::new();
        }
        let c = char::from_u32(0xF0000 + self.pieces.len() as u32).unwrap_or(OBJ);
        self.pieces.push(piece);
        c.to_string()
    }

    /// 그림 개체의 BinItem 번호(1부터, DocInfo 의 차례) → 마크다운 그림 링크. 같은 그림은 한 번만 푼다. 못 풀면 None.
    fn picture(&mut self, bin_ref: u16) -> Option<String> {
        if let Some(link) = self.saved.get(&bin_ref) {
            return Some(link.clone());
        }
        if self.over.contains(&bin_ref) {
            return None;
        }
        let dir = self.asset_dir?;
        let item = self.bins.get(usize::from(bin_ref).checked_sub(1)?)?;
        let stream = item.stream.clone()?;
        // 그림 상한(개수·총량이 찼으면 읽지 않는다)
        if !self.budget.has_room() {
            return self.over_limit(bin_ref);
        }
        let raw = match read_stream(self.cf, &stream) {
            Ok(r) => r,
            Err(DocError::TooLarge) => return self.over_limit(bin_ref),
            Err(_) => return None,
        };
        let raw = match &self.key {
            Some(k) => crate::doc_crypt::hwp_decrypt_stream(&raw, k),
            None => raw,
        };
        let zipped = item.compress == 1 || (item.compress == 0 && self.compressed);
        let data = if zipped {
            // 압축 해제도 그림 상한까지만(전에는 상한을 넘으면 압축된 바이트를 그대로 썼다)
            let mut out = Vec::new();
            match flate2::read::DeflateDecoder::new(raw.as_slice()).take(self.budget.read_cap()).read_to_end(&mut out) {
                Ok(_) if out.len() as u64 >= self.budget.read_cap() => return self.over_limit(bin_ref),
                Ok(_) => out,
                Err(_) => raw,
            }
        } else {
            raw
        };
        if !self.budget.admit(data.len() as u64) {
            self.over.insert(bin_ref);
            return None;
        }
        let known = ["png", "jpg", "jpeg", "gif", "bmp", "webp", "svg", "wmf", "emf", "tif", "tiff"];
        let ext = if known.contains(&item.ext.as_str()) { item.ext.clone() } else { "bin".into() };
        self.images += 1;
        let name = format!("image{}.{ext}", self.images);
        std::fs::create_dir_all(dir).ok()?;
        std::fs::write(dir.join(&name), &data).ok()?;
        let target = format!("{}{name}", self.asset_prefix);
        let link = if target.contains(' ') { format!("![](<{target}>)") } else { format!("![]({target})") };
        self.saved.insert(bin_ref, link.clone());
        Some(link)
    }

    /// 상한을 넘은 그림 하나 — 건너뜀으로 센다(같은 그림은 한 번).
    fn over_limit(&mut self, bin_ref: u16) -> Option<String> {
        if self.over.insert(bin_ref) {
            self.budget.skip();
        }
        None
    }
}

/// 수식 스크립트 → 마크다운 수식(`$…$`). 옮기지 못하면 원래 스크립트를 글 그대로(인라인 코드) — [`crate::hwpeqn_rev`] 의 「모르면 실패」.
pub(crate) fn equation_markdown(script: &str) -> String {
    let script = script.trim();
    if script.is_empty() {
        return String::new();
    }
    match crate::hwpeqn_rev::hwp_to_tex(script) {
        Ok(tex) if !tex.is_empty() => format!("${tex}$"),
        _ => format!("`{}`", script.replace('`', "'").replace(['\r', '\n'], " ")),
    }
}

/// `HWPTAG_EQEDIT`: 속성 UINT32 뒤 WORD 길이 + WCHAR 스크립트.
fn eqedit_script(d: &[u8]) -> String {
    let n = u16_at(d, 4).unwrap_or(0) as usize;
    let u: Vec<u16> = d.get(6..6 + n * 2).unwrap_or(&[]).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&u)
}

/// HWP 5 바이너리 → 마크다운. 그림은 풀지 않는다(그림 폴더가 없음 — [`hwp_to_markdown_with_assets`]).
pub fn hwp_to_markdown(bytes: &[u8]) -> Result<Doc, DocError> {
    hwp_to_markdown_with_assets(bytes, None, "")
}

/// HWP 5 바이너리 → 마크다운(글·개요 제목·표·수식·그림). `asset_dir` 이 있으면 그림을 `image<N>.<확장자>` 로 풀고 `asset_prefix` 를 붙여 잇는다.
pub fn hwp_to_markdown_with_assets(bytes: &[u8], asset_dir: Option<&Path>, asset_prefix: &str) -> Result<Doc, DocError> {
    hwp_to_markdown_with_password(bytes, asset_dir, asset_prefix, "")
}

/// [`hwp_to_markdown_with_assets`]와 같되 열기 암호를 준다(원본 `PasswordForm` → kordoc `password`, [`crate::doc_crypt`]).
/// 암호 문서인데 암호가 비었거나 틀리면 [`DocError::Locked`] — 부르는 쪽이 (다시) 묻는다.
pub fn hwp_to_markdown_with_password(bytes: &[u8], asset_dir: Option<&Path>, asset_prefix: &str, password: &str) -> Result<Doc, DocError> {
    let mut cf = cfb::CompoundFile::open(Cursor::new(bytes)).map_err(|e| DocError::Open(e.to_string()))?;
    let header = read_stream(&mut cf, "/FileHeader")?;
    if !header.starts_with(b"HWP Document File") {
        return Err(DocError::Open("not a HWP document".into()));
    }
    let props = u32_at(&header, 36).unwrap_or(0);
    if props & 0x4 != 0 {
        return Err(DocError::Distribution);
    }
    let key = if props & 0x2 != 0 {
        if password.is_empty() {
            return Err(DocError::Locked);
        }
        let version = u32_at(&header, 44).unwrap_or(0);
        if version != crate::doc_crypt::HWP_ENCRYPT_VERSION {
            return Err(DocError::Open(format!("unsupported HWP encryption version {version}")));
        }
        Some(crate::doc_crypt::hwp_password_key(password))
    } else {
        None
    };
    let compressed = props & 0x1 != 0;
    let load = |cf: &mut cfb::CompoundFile<Cursor<&[u8]>>, path: &str| -> Result<Vec<u8>, DocError> {
        let raw = read_stream(cf, path)?;
        let raw = match &key {
            Some(k) => crate::doc_crypt::hwp_decrypt_stream(&raw, k),
            None => raw,
        };
        if compressed { inflate(&raw) } else { Ok(raw) }
    };
    // 틀린 암호 판정(kordoc `assertDecryptedDocInfo`): DocInfo 첫 레코드 DOCUMENT_PROPERTIES(16), ID_MAPPINGS(17) 있음
    if key.is_some() {
        let ok = load(&mut cf, "/DocInfo").ok().is_some_and(|info| {
            let recs = records(&info);
            recs.first().is_some_and(|r| r.tag == 16) && recs.iter().any(|r| r.tag == 17)
        });
        if !ok {
            return Err(DocError::Locked);
        }
    }
    // 스타일 이름(차례 = 스타일 번호) → 개요 제목 수준
    let mut styles: Vec<usize> = Vec::new();
    let mut bins: Vec<BinItem> = Vec::new();
    if let Ok(info) = load(&mut cf, "/DocInfo") {
        for r in records(&info) {
            if r.tag == TAG_STYLE {
                let n = u16_at(r.data, 0).unwrap_or(0) as usize;
                let name: Vec<u16> = r.data.get(2..2 + n * 2).unwrap_or(&[]).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                styles.push(crate::hwpx_import::heading_level_from_style_name(&String::from_utf16_lossy(&name)));
            } else if r.tag == TAG_BIN_DATA {
                bins.push(bin_item(r.data));
            }
        }
    }
    let mut out = String::new();
    let mut section = 0;
    let mut ctx = HwpCtx { cf: &mut cf, compressed, key, bins, asset_dir, asset_prefix, images: 0, saved: HashMap::new(), budget: ImageBudget::new(), over: Default::default(), pieces: Vec::new() };
    while ctx.cf.is_stream(&format!("/BodyText/Section{section}")) {
        let body = load(ctx.cf, &format!("/BodyText/Section{section}"))?;
        section_markdown(&body, &styles, &mut ctx, &mut out);
        section += 1;
    }
    if !ctx.pieces.is_empty() {
        out = out
            .chars()
            .map(|c| match (c as u32).checked_sub(0xF0000).and_then(|i| ctx.pieces.get(i as usize)) {
                Some(p) => p.clone(),
                None => c.to_string(),
            })
            .collect();
    }
    Ok(Doc { markdown: finish(out), images: ctx.images, skipped_images: ctx.budget.skipped() })
}

/// 글이 아직 다 차지 않은 문단 — 개체 자리 [`OBJ`] 를 뒤따르는 조종 머리(그림·수식)가 차례로 채운다.
struct PendingPara {
    level: u16,
    text: String,
    heading: usize,
    /// 이 문단의 개체 안(글상자 등)에서 나온 문단 — 이 문단 뒤에 낸다
    nested: Vec<(String, usize)>,
}

fn fill_obj(text: &mut String, with: &str) {
    if let Some(i) = text.find(OBJ) {
        text.replace_range(i..i + OBJ.len_utf8(), with);
    } else if !with.is_empty() {
        let t = text.trim_end().len();
        text.truncate(t);
        if !text.is_empty() && !text.ends_with(char::is_whitespace) {
            text.push(' ');
        }
        text.push_str(with);
    }
}

fn flush_pending(p: &mut Option<PendingPara>, out: &mut String) {
    if let Some(pp) = p.take() {
        paragraph_markdown(&pp.text.replace([OBJ, COMPOSE], ""), pp.heading, out);
        for (t, h) in pp.nested {
            paragraph_markdown(&t.replace([OBJ, COMPOSE], ""), h, out);
        }
    }
}

fn section_markdown(body: &[u8], styles: &[usize], ctx: &mut HwpCtx<'_, '_>, out: &mut String) {
    let recs = records(body);
    let mut table: Option<TableAcc> = None;
    let mut pending: Option<PendingPara> = None;
    let mut para_level: u16 = 0;
    // 머리말·꼬리말·각주·숨은 설명 등 본문이 아닌 조종의 수준(그 아래 글은 건너뛴다)
    let mut skip: Option<u16> = None;
    let mut style = 0usize;
    let mut i = 0;
    while i < recs.len() {
        let r = &recs[i];
        if skip.is_some_and(|l| r.level > l) {
            i += 1;
            continue;
        }
        skip = None;
        if let Some(t) = table.as_ref()
            && r.level <= t.level
        {
            let t = table.take().unwrap();
            push_block(out, &table_markdown(&t));
        }
        match r.tag {
            TAG_CTRL_HEADER => {
                let id = r.data.get(..4).map(|b| [b[3], b[2], b[1], b[0]]);
                match id.as_ref().map(|b| &b[..]) {
                    Some(b"tbl ") if table.is_none() => {
                        // 표 자리는 비우고 앞 글을 먼저 낸다(표는 블록)
                        if let Some(p) = pending.as_mut() {
                            fill_obj(&mut p.text, "");
                        }
                        flush_pending(&mut pending, out);
                        table = Some(TableAcc {
                            level: r.level,
                            rows: 0,
                            cols: 0,
                            cells: HashMap::new(),
                            cur: None,
                            seen_table: false,
                            in_caption: false,
                            caption: String::new(),
                            caption_below: false,
                        });
                    }
                    Some(b"head" | b"foot" | b"fn  " | b"en  " | b"tcmt" | b"tdut") => skip = Some(r.level),
                    Some(b"tcps") => {
                        if let Some(s) = tcps_text(r.data) {
                            // 표 칸이면 지금 칸, 아니면 가장 최근 문단(안쪽 문단 먼저)
                            let cell = table.as_mut().and_then(|t| t.cur.and_then(|c| t.cells.get_mut(&c)));
                            match cell {
                                Some(e) => {
                                    fill_compose(e, &s);
                                }
                                None => {
                                    if let Some(p) = pending.as_mut()
                                        && !p.nested.iter_mut().rev().any(|(t, _)| fill_compose(t, &s))
                                    {
                                        fill_compose(&mut p.text, &s);
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            TAG_TABLE => {
                if let Some(t) = table.as_mut()
                    && t.rows == 0
                {
                    t.rows = u16_at(r.data, 4).unwrap_or(0) as usize;
                    t.cols = u16_at(r.data, 6).unwrap_or(0) as usize;
                    t.seen_table = true;
                    t.in_caption = false;
                }
            }
            TAG_LIST_HEADER => {
                if let Some(t) = table.as_mut()
                    && r.level == t.level + 1
                    && !t.seen_table
                {
                    // 표 레코드 앞의 문단 리스트 머리 = 캡션(kordoc `parseTable`): 머리 8바이트 뒤 캡션 속성의 낮은 두 비트가 방향
                    // (0 왼쪽·1 오른쪽·2 위·3 아래). 예전엔 칸 주소로 잘못 읽어 캡션 글이 첫 칸에 섞일 수 있었다.
                    t.in_caption = true;
                    t.cur = None;
                    t.caption_below = u32_at(r.data, 8).is_some_and(|a| a & 3 == 3);
                } else if let Some(t) = table.as_mut()
                    && r.level == t.level + 1
                {
                    t.in_caption = false;
                    // 셀 속성: 문단 수 INT16·속성 UINT32·셀 확장 속성 UINT16 뒤 열·행 주소(8바이트째) — 한글이 짓는 34바이트 이상
                    // 꼴(rhwp `hwp_spec_errata` 10: 6~7은 안 여백·제목 칸 비트). 짧은 꼴(확장 속성 없음)은 6바이트째.
                    let at = |o: usize| Some((u16_at(r.data, o)? as usize, u16_at(r.data, o + 2)? as usize));
                    let order: &[usize] = if r.data.len() >= 34 { &[8, 6] } else { &[6, 8] };
                    t.cur = order.iter().copied().filter_map(at).find(|&(c, rr)| c < t.cols.max(1) && rr < t.rows.max(1)).map(|(c, rr)| (rr, c));
                }
            }
            TAG_PARA_HEADER => {
                style = r.data.get(10).copied().map_or(0, usize::from);
                para_level = r.level;
                if table.is_none() && pending.as_ref().is_some_and(|p| r.level <= p.level) {
                    flush_pending(&mut pending, out);
                }
            }
            TAG_PARA_TEXT => {
                let text = para_text(r.data);
                let heading = styles.get(style).copied().unwrap_or(0);
                if let Some(t) = table.as_mut() {
                    if t.in_caption {
                        let text = text.replace(COMPOSE, "");
                        let text = text.trim();
                        if !text.is_empty() {
                            if !t.caption.is_empty() {
                                t.caption.push(' ');
                            }
                            t.caption.push_str(text);
                        }
                    } else if let Some(cell) = t.cur {
                        let e = t.cells.entry(cell).or_default();
                        let text = text.trim();
                        if !text.is_empty() {
                            if !e.is_empty() {
                                e.push('\n');
                            }
                            e.push_str(text);
                        }
                    }
                } else if let Some(p) = pending.as_mut().filter(|p| para_level > p.level) {
                    p.nested.push((text, heading));
                } else {
                    flush_pending(&mut pending, out);
                    pending = Some(PendingPara { level: para_level, text, heading, nested: Vec::new() });
                }
            }
            TAG_PICTURE | TAG_EQEDIT => {
                let piece = if r.tag == TAG_PICTURE {
                    // 그림 정보(밝기·명암·효과 3바이트 뒤 BinItem 번호) — 테두리 12 + 이미지 사각형 32 + 자르기 16 + 안쪽 여백 8 = 68
                    u16_at(r.data, 71).and_then(|b| ctx.picture(b)).unwrap_or_default()
                } else {
                    equation_markdown(&eqedit_script(r.data))
                };
                let piece = ctx.token(piece);
                if let Some(t) = table.as_mut() {
                    if let Some(cell) = t.cur
                        && !piece.is_empty()
                    {
                        let e = t.cells.entry(cell).or_default();
                        if !e.is_empty() {
                            e.push(' ');
                        }
                        e.push_str(&piece);
                    }
                } else if let Some(p) = pending.as_mut() {
                    fill_obj(&mut p.text, &piece);
                } else if !piece.is_empty() {
                    push_block(out, &piece);
                }
            }
            _ => {}
        }
        i += 1;
    }
    if let Some(t) = table.take() {
        push_block(out, &table_markdown(&t));
    }
    flush_pending(&mut pending, out);
}

fn paragraph_markdown(text: &str, heading: usize, out: &mut String) {
    let text = text.trim_end_matches(['\r', '\n']);
    if text.trim().is_empty() {
        return;
    }
    let body = text.lines().map(|l| escape_line_start(&escape_inline(l))).collect::<Vec<_>>().join("  \n");
    if heading > 0 {
        push_block(out, &format!("{} {}", "#".repeat(heading), escape_inline(text.trim()).replace('\n', " ")));
    } else {
        push_block(out, &body);
    }
}

fn table_markdown(t: &TableAcc) -> String {
    let rows = t.rows.max(t.cells.keys().map(|k| k.0 + 1).max().unwrap_or(0));
    let cols = t.cols.max(t.cells.keys().map(|k| k.1 + 1).max().unwrap_or(0));
    if rows == 0 || cols == 0 {
        return String::new();
    }
    // 파일이 적어 준 행·열 수(각 u16)를 그대로 믿으면 65535×65535 칸을 만들다 메모리가 바닥난다 — 상한을 넘는 표는 건너뛴다
    if rows.saturating_mul(cols) > MAX_CELLS {
        return String::new();
    }
    let grid: Vec<Vec<String>> = (0..rows).map(|r| (0..cols).map(|c| t.cells.get(&(r, c)).map(|s| escape_inline(&s.replace(COMPOSE, ""))).unwrap_or_default()).collect()).collect();
    let md = pipe_table(&grid);
    let caption = t.caption.trim();
    if caption.is_empty() {
        return md;
    }
    // 캡션은 굵은 문단으로 표 앞, 표 아래 캡션은 표 뒤(kordoc 4.24.5 — 읽는 차례)
    let cap = format!("**{}**", escape_inline(caption));
    if t.caption_below { format!("{}\n\n{cap}", md.trim_end()) } else { format!("{cap}\n\n{md}") }
}

// ───────────────────────── DOCX ─────────────────────────

use quick_xml::Reader;
use quick_xml::events::Event;

fn attr(e: &quick_xml::events::BytesStart, name: &[u8]) -> Option<String> {
    e.attributes().flatten().find(|a| a.key.local_name().as_ref() == name).map(|a| {
        let raw = String::from_utf8_lossy(&a.value).into_owned();
        quick_xml::escape::unescape(&raw).map(|c| c.into_owned()).unwrap_or(raw)
    })
}

fn zip_text(z: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Option<String> {
    let f = z.by_name(name).ok()?;
    let mut s = String::new();
    f.take(MAX_STREAM).read_to_string(&mut s).ok()?;
    Some(s)
}

/// `word/_rels/document.xml.rels`: rId → (대상, 바깥 링크인가).
fn rels(xml: &str) -> HashMap<String, (String, bool)> {
    let mut out = HashMap::new();
    let mut r = Reader::from_str(xml);
    loop {
        match r.read_event() {
            Ok(Event::Empty(e) | Event::Start(e)) if e.local_name().as_ref() == b"Relationship" => {
                if let (Some(id), Some(target)) = (attr(&e, b"Id"), attr(&e, b"Target")) {
                    let external = attr(&e, b"TargetMode").is_some_and(|m| m == "External");
                    out.insert(id, (target, external));
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

/// `word/styles.xml`: 스타일 ID → 제목 수준.
fn heading_styles(xml: &str) -> HashMap<String, usize> {
    let mut out = HashMap::new();
    let mut r = Reader::from_str(xml);
    let mut cur: Option<String> = None;
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) if e.local_name().as_ref() == b"style" => cur = attr(&e, b"styleId"),
            Ok(Event::Empty(e)) if e.local_name().as_ref() == b"name" => {
                if let (Some(id), Some(name)) = (cur.as_ref(), attr(&e, b"val")) {
                    let lv = crate::hwpx_import::heading_level_from_style_name(&name);
                    if lv > 0 {
                        out.insert(id.clone(), lv);
                    }
                }
            }
            Ok(Event::End(e)) if e.local_name().as_ref() == b"style" => cur = None,
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

#[derive(Default)]
struct Run {
    bold: bool,
    italic: bool,
    strike: bool,
}

#[derive(Default)]
struct Para {
    text: String,
    heading: usize,
    list: Option<usize>,
    ordered: bool,
}

/// DOCX → 마크다운. 그림은 `asset_dir` 이 있으면 `image<N>.<확장자>` 로 풀고 링크 앞에 `asset_prefix` 를 붙인다.
pub fn docx_to_markdown(bytes: &[u8], asset_dir: Option<&Path>, asset_prefix: &str) -> Result<Doc, DocError> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| DocError::Open(e.to_string()))?;
    if z.by_name("EncryptedPackage").is_ok() {
        return Err(DocError::Locked);
    }
    let doc = zip_text(&mut z, "word/document.xml").ok_or_else(|| DocError::Open("word/document.xml".into()))?;
    let rel = zip_text(&mut z, "word/_rels/document.xml.rels").map(|s| rels(&s)).unwrap_or_default();
    let heads = zip_text(&mut z, "word/styles.xml").map(|s| heading_styles(&s)).unwrap_or_default();
    // 번호 목록인가: numbering.xml 의 abstractNum 첫 수준 numFmt 가 bullet 이 아니면 번호(어림)
    let ordered_nums = zip_text(&mut z, "word/numbering.xml").map(|s| ordered_numbering(&s)).unwrap_or_default();
    let mut images = 0usize;
    let mut saved: HashMap<String, String> = HashMap::new();
    // 그림 상한 몫과 상한을 넘어 건너뛴 관계 id(같은 그림을 두 번 세지 않게)
    let mut budget = ImageBudget::new();
    let mut over: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut out = String::new();
    let mut r = Reader::from_str(&doc);
    let mut para: Option<Para> = None;
    let mut run = Run::default();
    let mut in_text = false;
    let mut link: Option<(String, String)> = None; // (주소, 모은 글)
    // 표: 행들 · 지금 행 · 지금 칸 · 깊이
    let mut table_depth = 0usize;
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell: Option<String> = None;
    let mut in_del = false;
    loop {
        let ev = match r.read_event() {
            Ok(e) => e,
            Err(e) => return Err(DocError::Open(e.to_string())),
        };
        match ev {
            Event::Start(e) | Event::Empty(e) if matches!(e.local_name().as_ref(), b"p") && table_depth <= 1 => {
                para = Some(Para::default());
                let _ = e;
            }
            Event::Start(e) => match e.local_name().as_ref() {
                b"tbl" => {
                    table_depth += 1;
                    if table_depth == 1 {
                        rows.clear();
                    }
                }
                b"tr" if table_depth == 1 => row = Vec::new(),
                b"tc" if table_depth == 1 => cell = Some(String::new()),
                b"r" => run = Run::default(),
                b"t" => in_text = true,
                b"del" => in_del = true,
                b"hyperlink" => {
                    let target = attr(&e, b"id").and_then(|id| rel.get(&id).filter(|(_, ext)| *ext).map(|(t, _)| t.clone())).or_else(|| attr(&e, b"anchor").map(|a| format!("#{a}")));
                    link = target.map(|t| (t, String::new()));
                }
                _ => {}
            },
            Event::Empty(e) => match e.local_name().as_ref() {
                b"b" => run.bold = attr(&e, b"val").is_none_or(|v| v != "0" && v != "false"),
                b"i" => run.italic = attr(&e, b"val").is_none_or(|v| v != "0" && v != "false"),
                b"strike" => run.strike = attr(&e, b"val").is_none_or(|v| v != "0" && v != "false"),
                b"pStyle" => {
                    if let (Some(p), Some(v)) = (para.as_mut(), attr(&e, b"val")) {
                        p.heading = heads.get(&v).copied().unwrap_or_else(|| crate::hwpx_import::heading_level_from_style_name(&v));
                    }
                }
                b"ilvl" => {
                    if let Some(p) = para.as_mut() {
                        p.list = Some(attr(&e, b"val").and_then(|v| v.parse().ok()).unwrap_or(0));
                    }
                }
                b"numId" => {
                    if let Some(p) = para.as_mut() {
                        let id = attr(&e, b"val").unwrap_or_default();
                        if id != "0" {
                            p.list.get_or_insert(0);
                            p.ordered = ordered_nums.contains(&id);
                        } else {
                            p.list = None;
                        }
                    }
                }
                b"tab" => {
                    if let Some(p) = para.as_mut() {
                        p.text.push(' ');
                    }
                }
                b"br" => {
                    if let Some(p) = para.as_mut() {
                        p.text.push_str("  \n");
                    }
                }
                b"blip" => {
                    let Some(id) = attr(&e, b"embed") else { continue };
                    let Some((target, false)) = rel.get(&id).cloned() else { continue };
                    let name = match saved.get(&id) {
                        Some(n) => n.clone(),
                        None => {
                            let Some(dir) = asset_dir else { continue };
                            let path = if let Some(t) = target.strip_prefix('/') { t.to_string() } else { format!("word/{target}") };
                            let ext = Path::new(&target).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).filter(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg")).unwrap_or_else(|| "bin".into());
                            if over.contains(&id) {
                                continue;
                            }
                            let Ok(f) = z.by_name(&path) else { continue };
                            // 그림 상한: 개수·총량이 찼거나 선언 크기가 넘으면 풀지 않고, 풀어도 상한 + 1 에서 끊는다(zip 폭탄)
                            if !budget.has_room() || f.size() >= budget.read_cap() {
                                budget.skip();
                                over.insert(id);
                                continue;
                            }
                            let Some(data) = budget.read_limited(f) else {
                                budget.skip();
                                over.insert(id);
                                continue;
                            };
                            if !budget.admit(data.len() as u64) {
                                over.insert(id);
                                continue;
                            }
                            images += 1;
                            let name = format!("image{images}.{ext}");
                            std::fs::create_dir_all(dir).map_err(|e| DocError::Open(e.to_string()))?;
                            std::fs::write(dir.join(&name), &data).map_err(|e| DocError::Open(e.to_string()))?;
                            saved.insert(id, name.clone());
                            name
                        }
                    };
                    if let Some(p) = para.as_mut() {
                        p.text.push_str(&format!("![]({asset_prefix}{name})"));
                    }
                }
                _ => {}
            },
            Event::Text(t) if in_text && !in_del => {
                let s = t.decode().map(|c| c.into_owned()).unwrap_or_default();
                let s = quick_xml::escape::unescape(&s).map(|c| c.into_owned()).unwrap_or(s);
                if s.is_empty() {
                    continue;
                }
                let mut piece = escape_fragment(&s);
                let core = piece.trim().to_string();
                if !core.is_empty() {
                    let (lead, trail) = (&piece[..piece.len() - piece.trim_start().len()], &piece[piece.trim_end().len()..]);
                    let mut c = core;
                    if run.strike {
                        c = format!("~~{c}~~");
                    }
                    if run.italic {
                        c = format!("*{c}*");
                    }
                    if run.bold {
                        c = format!("**{c}**");
                    }
                    piece = format!("{lead}{c}{trail}");
                }
                match (link.as_mut(), para.as_mut()) {
                    (Some((_, acc)), _) => acc.push_str(&piece),
                    (None, Some(p)) => p.text.push_str(&piece),
                    _ => {}
                }
            }
            Event::GeneralRef(g) if in_text && !in_del => {
                let s = match g.decode().map(|c| c.into_owned()).unwrap_or_default().as_str() {
                    "amp" => "&".to_string(),
                    "lt" => "<".to_string(),
                    "gt" => ">".to_string(),
                    "quot" => "\"".to_string(),
                    "apos" => "'".to_string(),
                    _ => String::new(),
                };
                match (link.as_mut(), para.as_mut()) {
                    (Some((_, acc)), _) => acc.push_str(&s),
                    (None, Some(p)) => p.text.push_str(&s),
                    _ => {}
                }
            }
            Event::End(e) => match e.local_name().as_ref() {
                b"t" => in_text = false,
                b"del" => in_del = false,
                b"hyperlink" => {
                    if let (Some((url, text)), Some(p)) = (link.take(), para.as_mut()) {
                        let label = if text.trim().is_empty() { escape_inline(&url) } else { text };
                        p.text.push_str(&format!("[{label}](<{url}>)"));
                    }
                }
                b"p" if table_depth <= 1 => {
                    let Some(p) = para.take() else { continue };
                    if let Some(c) = cell.as_mut() {
                        let t = p.text.trim();
                        if !t.is_empty() {
                            if !c.is_empty() {
                                c.push('\n');
                            }
                            c.push_str(t);
                        }
                    } else if table_depth == 0 {
                        let text = p.text.trim_end();
                        if text.trim().is_empty() {
                            continue;
                        }
                        let block = if p.heading > 0 {
                            format!("{} {}", "#".repeat(p.heading), text.trim().replace("  \n", " "))
                        } else if let Some(lv) = p.list {
                            format!("{}{} {}", "  ".repeat(lv), if p.ordered { "1." } else { "-" }, escape_item_head(text.trim()))
                        } else {
                            escape_line_start(text)
                        };
                        // 목록 항목끼리는 빈 줄 없이
                        if p.list.is_some() && out.lines().last().is_some_and(|l| l.trim_start().starts_with(['-', '1'])) {
                            out.push('\n');
                            out.push_str(&block);
                        } else {
                            push_block(&mut out, &block);
                        }
                    }
                }
                b"tc" if table_depth == 1 => {
                    if let Some(c) = cell.take() {
                        row.push(c);
                    }
                }
                b"tr" if table_depth == 1 => {
                    rows.push(std::mem::take(&mut row));
                    if rows.iter().map(Vec::len).sum::<usize>() > MAX_CELLS {
                        return Err(DocError::TooLarge);
                    }
                }
                b"tbl" => {
                    table_depth = table_depth.saturating_sub(1);
                    if table_depth == 0 && !rows.is_empty() {
                        push_block(&mut out, &pipe_table(&rows));
                        rows.clear();
                    }
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(Doc { markdown: finish(out), images, skipped_images: budget.skipped() })
}

/// numbering.xml: 첫 수준이 글머리표가 아닌 번호 목록의 numId 들.
fn ordered_numbering(xml: &str) -> std::collections::HashSet<String> {
    let mut abs_ordered: HashMap<String, bool> = HashMap::new();
    let mut num_to_abs: Vec<(String, String)> = Vec::new();
    let mut r = Reader::from_str(xml);
    let mut cur_abs: Option<String> = None;
    let mut cur_lvl0 = false;
    let mut cur_num: Option<String> = None;
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                b"abstractNum" => cur_abs = attr(&e, b"abstractNumId"),
                b"lvl" => cur_lvl0 = attr(&e, b"ilvl").is_some_and(|v| v == "0"),
                b"num" => cur_num = attr(&e, b"numId"),
                _ => {}
            },
            Ok(Event::Empty(e)) => match e.local_name().as_ref() {
                b"numFmt" if cur_lvl0 => {
                    if let Some(a) = cur_abs.clone() {
                        abs_ordered.insert(a, attr(&e, b"val").is_some_and(|v| v != "bullet" && v != "none"));
                    }
                }
                b"abstractNumId" => {
                    if let (Some(n), Some(a)) = (cur_num.clone(), attr(&e, b"val")) {
                        num_to_abs.push((n, a));
                    }
                }
                _ => {}
            },
            Ok(Event::End(e)) if e.local_name().as_ref() == b"lvl" => cur_lvl0 = false,
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    num_to_abs.into_iter().filter(|(_, a)| abs_ordered.get(a).copied().unwrap_or(false)).map(|(n, _)| n).collect()
}

// ───────────────────────── 시트(XLSX·XLS·ODS) ─────────────────────────

/// 시트마다 `## 이름` + 표(빈 줄·빈 열은 뒤에서 걷는다).
pub fn sheets_to_markdown(bytes: &[u8]) -> Result<Doc, DocError> {
    use calamine::{Data, Reader as _, open_workbook_auto_from_rs};
    let mut wb = open_workbook_auto_from_rs(Cursor::new(bytes.to_vec())).map_err(|e| {
        let s = e.to_string();
        if s.to_ascii_lowercase().contains("password") || s.to_ascii_lowercase().contains("encrypt") { DocError::Locked } else { DocError::Open(s) }
    })?;
    let mut out = String::new();
    let names = wb.sheet_names().to_vec();
    let mut cells = 0usize;
    for name in names {
        let Ok(range) = wb.worksheet_range(&name) else { continue };
        let mut grid: Vec<Vec<String>> = range
            .rows()
            .map(|r| {
                r.iter()
                    .map(|c| match c {
                        Data::Empty => String::new(),
                        Data::String(s) => escape_inline(s),
                        Data::Float(f) => {
                            if f.fract() == 0.0 && f.abs() < 1e15 { format!("{}", *f as i64) } else { f.to_string() }
                        }
                        Data::Int(i) => i.to_string(),
                        Data::Bool(b) => b.to_string().to_uppercase(),
                        Data::DateTime(d) => d.to_string(),
                        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
                        Data::Error(e) => format!("{e:?}"),
                    })
                    .collect()
            })
            .collect();
        while grid.last().is_some_and(|r| r.iter().all(String::is_empty)) {
            grid.pop();
        }
        let cols = grid.iter().map(|r| r.iter().rposition(|c| !c.is_empty()).map_or(0, |i| i + 1)).max().unwrap_or(0);
        for r in &mut grid {
            r.truncate(cols);
        }
        cells += grid.len() * cols;
        if cells > MAX_CELLS {
            return Err(DocError::TooLarge);
        }
        push_block(&mut out, &format!("## {}", escape_inline(&name)));
        if cols > 0 {
            push_block(&mut out, &pipe_table(&grid));
        }
    }
    Ok(Doc { markdown: finish(out), images: 0, skipped_images: 0 })
}

/// 암호 걸린 Office 문서(DOCX·XLSX 등, ECMA-376 암호화)인가: OLE 안에 `EncryptionInfo`·`EncryptedPackage`.
pub fn is_encrypted_ooxml(bytes: &[u8]) -> bool {
    crate::hwpx_import::is_legacy_hwp(bytes)
        && cfb::CompoundFile::open(Cursor::new(bytes)).is_ok_and(|cf| cf.is_stream("/EncryptedPackage") && cf.is_stream("/EncryptionInfo"))
}

/// 갈래를 가려 들여온다(HWPX 는 [`crate::hwpx_import`], PDF 는 [`crate::pdf_import`] 로). 모르는 갈래는 [`DocError::Unsupported`].
pub fn to_markdown(bytes: &[u8], asset_dir: Option<&Path>, asset_prefix: &str) -> Result<(DocKind, Doc), DocError> {
    to_markdown_with_password(bytes, asset_dir, asset_prefix, "")
}

/// [`to_markdown`]와 같되 열기 암호를 준다. 암호를 받는 갈래는 원본 kordoc 과 같다: PDF(10차)·HWP 5·HWPX([`crate::doc_crypt`]).
/// 암호 DOCX(OLE 안 `EncryptedPackage`)·엑셀은 원본도 풀지 않았다 — [`DocError::Locked`] 로 알린다.
pub fn to_markdown_with_password(bytes: &[u8], asset_dir: Option<&Path>, asset_prefix: &str, password: &str) -> Result<(DocKind, Doc), DocError> {
    let kind = sniff(bytes);
    let doc = match kind {
        DocKind::Hwpx => {
            let plain;
            let bytes = if crate::doc_crypt::hwpx_is_encrypted(bytes) {
                if crate::doc_crypt::hwpx_is_distribution(bytes) {
                    return Err(DocError::Distribution);
                }
                if password.is_empty() {
                    return Err(DocError::Locked);
                }
                plain = crate::doc_crypt::hwpx_decrypt(bytes, password)?;
                plain.as_slice()
            } else {
                bytes
            };
            let r = crate::hwpx_import::to_markdown(bytes, asset_dir, asset_prefix).map_err(|e| DocError::Open(e.to_string()))?;
            Doc { markdown: r.markdown, images: r.images, skipped_images: r.skipped_images }
        }
        DocKind::Hwp => hwp_to_markdown_with_password(bytes, asset_dir, asset_prefix, password)?,
        DocKind::Hwp3 => crate::hwp3_import::hwp3_to_markdown(bytes, asset_dir, asset_prefix, password)?,
        // 암호 걸린 OOXML 은 zip 이 아니라 OLE(`EncryptedPackage` 스트림) — 갈래 판정이 「모름」이 되지 않게 여기서 거른다
        DocKind::Unknown if is_encrypted_ooxml(bytes) => return Err(DocError::Locked),
        DocKind::Docx => docx_to_markdown(bytes, asset_dir, asset_prefix)?,
        DocKind::Xlsx | DocKind::Xls | DocKind::Ods => sheets_to_markdown(bytes)?,
        DocKind::Pdf => crate::pdf_import::pdf_to_markdown_with_password(bytes, asset_dir, asset_prefix, password)?,
        DocKind::Unknown => return Err(DocError::Unsupported(kind)),
    };
    Ok((kind, doc))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn docx(document: &str, rels: &str, extra: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut z = zip::ZipWriter::new(Cursor::new(&mut buf));
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("[Content_Types].xml", o).unwrap();
            z.write_all(b"<Types/>").unwrap();
            z.start_file("word/document.xml", o).unwrap();
            z.write_all(document.as_bytes()).unwrap();
            z.start_file("word/_rels/document.xml.rels", o).unwrap();
            z.write_all(rels.as_bytes()).unwrap();
            z.start_file("word/styles.xml", o).unwrap();
            z.write_all(br#"<w:styles xmlns:w="w"><w:style w:styleId="H2"><w:name w:val="heading 2"/></w:style></w:styles>"#).unwrap();
            for (n, d) in extra {
                z.start_file(*n, o).unwrap();
                z.write_all(d).unwrap();
            }
            z.finish().unwrap();
        }
        buf
    }

    /// 그림 상한(2026-11-13): DOCX 그림이 개수·한 장·합계·압축 폭탄(선언 크기)을 넘으면 건너뛰고 세며, 글은 그대로 가져온다.
    #[test]
    fn docx_images_over_the_limits_are_skipped_and_counted() {
        use crate::import_limits::{Limits, with_test_limits};
        let ids = ["a", "z", "b", "c", "a", "d", "e", "f"];
        let paras: String = ids.iter().map(|i| format!(r#"<w:p><w:r><w:t>{i}</w:t></w:r><w:r><w:drawing><a:blip r:embed="r{i}"/></w:drawing></w:r></w:p>"#)).collect();
        let body = format!(r#"<w:document xmlns:w="w" xmlns:r="r" xmlns:a="a"><w:body>{paras}</w:body></w:document>"#);
        let rels: String = ["a", "z", "b", "c", "d", "e", "f"].iter().map(|i| format!(r#"<Relationship Id="r{i}" Target="media/{i}.png"/>"#)).collect();
        let rels = format!("<Relationships>{rels}</Relationships>");
        let bomb = vec![0u8; 1 << 20];
        let files: [(&str, &[u8]); 7] = [
            ("word/media/a.png", &[1; 10]),
            ("word/media/z.png", bomb.as_slice()),
            ("word/media/b.png", &[2; 11]),
            ("word/media/c.png", &[3; 10]),
            ("word/media/d.png", &[4; 6]),
            ("word/media/e.png", &[5; 5]),
            ("word/media/f.png", &[6; 1]),
        ];
        let bytes = docx(&body, &rels, &files);
        assert!(bytes.len() < 64 * 1024, "압축 폭탄 흉내: 1 MB 그림이 작은 zip 에 든다");
        let dir = tempfile::tempdir().unwrap();
        let d = with_test_limits(Limits { count: 3, image_bytes: 10, total_bytes: 25 }, || docx_to_markdown(&bytes, Some(dir.path()), "x.assets/")).unwrap();
        assert_eq!((d.images, d.skipped_images), (3, 4), "{}", d.markdown);
        assert_eq!(d.markdown.matches("![](").count(), 4, "{}", d.markdown);
        assert!(d.markdown.contains("![](x.assets/image1.png)") && d.markdown.contains("![](x.assets/image3.png)") && !d.markdown.contains("image4"), "{}", d.markdown);
        for i in ids {
            assert!(d.markdown.lines().any(|l| l.starts_with(i)), "글은 남는다: {i}\n{}", d.markdown);
        }
        assert_eq!(std::fs::read(dir.path().join("image3.png")).unwrap(), [5u8; 5]);
        // 정상 문서: 기본 상한에서는 모두 가져오고 건너뛴 것이 없다
        let d = docx_to_markdown(&bytes, Some(tempfile::tempdir().unwrap().path()), "x.assets/").unwrap();
        assert_eq!((d.images, d.skipped_images), (7, 0));
    }

    #[test]
    fn docx_headings_runs_links_tables_and_images() {
        let body = r#"<w:document xmlns:w="w" xmlns:r="r" xmlns:a="a"><w:body>
<w:p><w:pPr><w:pStyle w:val="H2"/></w:pPr><w:r><w:t>제목</w:t></w:r></w:p>
<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>굵게</w:t></w:r><w:r><w:t xml:space="preserve"> 보통 &amp; *별*</w:t></w:r></w:p>
<w:p><w:hyperlink r:id="rL"><w:r><w:t>링크</w:t></w:r></w:hyperlink></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>항목1</w:t></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="1"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>항목2</w:t></w:r></w:p>
<w:tbl><w:tr><w:tc><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B|C</w:t></w:r></w:p></w:tc></w:tr>
<w:tr><w:tc><w:p><w:r><w:t>1</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:drawing><a:blip r:embed="rI"/></w:drawing></w:r></w:p></w:tc></w:tr></w:tbl>
<w:p><w:del><w:r><w:t>지운 글</w:t></w:r></w:del><w:r><w:t>끝</w:t></w:r></w:p>
</w:body></w:document>"#;
        let rels = r#"<Relationships><Relationship Id="rL" Target="https://a.b/c" TargetMode="External"/><Relationship Id="rI" Target="media/x.png"/></Relationships>"#;
        let bytes = docx(body, rels, &[("word/media/x.png", b"\x89PNG")]);
        assert_eq!(sniff(&bytes), DocKind::Docx);
        let dir = tempfile::tempdir().unwrap();
        let d = docx_to_markdown(&bytes, Some(dir.path()), "doc.assets/").unwrap();
        let md = d.markdown;
        assert!(md.starts_with("## 제목\n\n**굵게** 보통 & \\*별\\*"), "{md}");
        assert!(md.contains("[링크](<https://a.b/c>)"), "{md}");
        assert!(md.contains("- 항목1\n  - 항목2"), "{md}");
        assert!(md.contains("| A | B\\|C |\n| --- | --- |\n| 1 | ![](doc.assets/image1.png) |"), "{md}");
        assert!(!md.contains("지운 글") && md.trim_end().ends_with("끝"), "{md}");
        assert_eq!(d.images, 1);
        assert!(dir.path().join("image1.png").is_file());
    }

    #[test]
    fn xlsx_sheets_become_tables() {
        // calamine 시험 파일 없이: 최소 xlsx 를 손으로 만든다
        let bytes = {
            let mut buf = Vec::new();
            let mut z = zip::ZipWriter::new(Cursor::new(&mut buf));
            let o = zip::write::SimpleFileOptions::default();
            let files: &[(&str, &str)] = &[
                ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#),
                ("_rels/.rels", r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#),
                ("xl/workbook.xml", r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="매출" sheetId="1" r:id="rId1"/></sheets></workbook>"#),
                ("xl/_rels/workbook.xml.rels", r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#),
                ("xl/worksheets/sheet1.xml", r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>품목</t></is></c><c r="B1" t="inlineStr"><is><t>수량</t></is></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>사과</t></is></c><c r="B2"><v>3</v></c></row></sheetData></worksheet>"#),
            ];
            for (n, d) in files {
                z.start_file(*n, o).unwrap();
                z.write_all(d.as_bytes()).unwrap();
            }
            z.finish().unwrap();
            buf
        };
        assert_eq!(sniff(&bytes), DocKind::Xlsx);
        let d = sheets_to_markdown(&bytes).unwrap();
        assert_eq!(d.markdown, "## 매출\n\n| 품목 | 수량 |\n| --- | --- |\n| 사과 | 3 |\n");
    }

    fn rec(tag: u16, level: u16, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let h = u32::from(tag) | (u32::from(level) << 10) | ((data.len() as u32).min(0xFFF) << 20);
        out.extend_from_slice(&h.to_le_bytes());
        if data.len() >= 0xFFF {
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        }
        out.extend_from_slice(data);
        out
    }

    fn utf16(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    fn para(level: u16, style: u8, text: &str) -> Vec<u8> {
        let mut h = vec![0u8; 12];
        h[10] = style;
        let mut t = utf16(text);
        t.extend_from_slice(&13u16.to_le_bytes());
        [rec(TAG_PARA_HEADER, level, &h), rec(TAG_PARA_TEXT, level + 1, &t)].concat()
    }

    fn style(name: &str) -> Vec<u8> {
        let mut d = (name.encode_utf16().count() as u16).to_le_bytes().to_vec();
        d.extend(utf16(name));
        d.extend_from_slice(&0u16.to_le_bytes());
        rec(TAG_STYLE, 0, &d)
    }

    /// kordoc 4.22.7 `escapeGfm` 밑줄 규칙·4.24.13 소프트 하이픈·4.24.26 항목 머리(PORTING 17차).
    #[test]
    fn upstream_4_24_escape_rules() {
        // 낱말 안 밑줄·빈칸 선은 그대로, 낱말 끝 강조 꼴·밑줄뿐인 줄은 막는다
        assert_eq!(escape_inline("snake_case MY_VAR"), "snake_case MY_VAR");
        assert_eq!(escape_inline("성명: ______ 전화 ___"), "성명: ______ 전화 ___");
        assert_eq!(escape_inline("_강조_ 와 __init__"), "\\_강조\\_ 와 \\_\\_init\\_\\_");
        assert_eq!(escape_inline("_____"), "\\_\\_\\_\\_\\_");
        assert_eq!(escape_inline("가 ___\n___"), "가 ___\n\\_\\_\\_");
        // 조각(run)은 끝에 닿은 밑줄의 이웃을 모르니 막는다 — 안쪽 규칙은 같다
        assert_eq!(escape_fragment("K+B+_"), "K+B+\\_");
        assert_eq!(escape_fragment("___"), "\\_\\_\\_");
        assert_eq!(escape_fragment("a_b"), "a_b");
        // 소프트 하이픈: 글자 사이만 남기고 "-"
        assert_eq!(escape_inline("\u{AD}7,445"), "-7,445");
        assert_eq!(escape_inline("\u{AD} 3D 프린터"), "- 3D 프린터");
        assert_eq!(escape_inline("infor\u{AD}mation"), "infor\u{AD}mation");
        assert_eq!(escape_inline("6:30\u{AD}7:00"), "6:30-7:00");
        // 항목 머리
        assert_eq!(escape_item_head("1. 번호로 시작"), "1\\. 번호로 시작");
        assert_eq!(escape_item_head("- 붙임"), "\\- 붙임");
        assert_eq!(escape_item_head("> 인용"), "\\> 인용");
        assert_eq!(escape_item_head("1.5배"), "1.5배");
        assert_eq!(escape_item_head("-3도"), "-3도");
    }

    /// kordoc 4.22.6 한컴 번호 글리프·글자 겹치기(`composeText`).
    #[test]
    fn upstream_4_22_compose_and_number_glyphs() {
        // 십의 자리 조각 + 일의 자리 숫자 = 한 번호, 네모 숫자도 원 숫자
        assert_eq!(map_pua_numbers("\u{F0289}\u{F0298}호"), "⑯호");
        assert_eq!(map_pua_numbers("\u{F02BA}\u{F02C3}"), "⑩");
        assert_eq!(map_pua_numbers("\u{F02B3}·\u{F028A}"), "③·②");
        assert_eq!(map_pua_numbers("\u{F0295}"), "3");
        assert_eq!(map_pua_numbers("보통 글"), "보통 글");
        assert_eq!(compose_text("16", true), "⑯");
        assert_eq!(compose_text("0", true), "⓪");
        assert_eq!(compose_text("21", true), "㉑");
        assert_eq!(compose_text("51", true), "(51)");
        assert_eq!(compose_text("16", false), "16");
        assert_eq!(compose_text("가", true), "가");
    }

    /// HWP 5 글자 겹침(조종 23 + `tcps` 조종 머리) — 종전엔 통째로 빠졌다(kordoc 4.22.6).
    #[test]
    fn hwp5_compose_control_text() {
        let mut text = utf16("토지 ");
        // 조종 23(8 글자 묶음)
        text.extend([23u16, 0, 0, 0, 0, 0, 0, 23].into_iter().flat_map(u16::to_le_bytes));
        text.extend(utf16(" 매수청구"));
        text.extend_from_slice(&13u16.to_le_bytes());
        let tcps = |chars: &str, border: u8| {
            let mut d = b"spct".to_vec();
            d.extend_from_slice(&(chars.encode_utf16().count() as u16).to_le_bytes());
            d.extend(utf16(chars));
            d.push(border);
            d
        };
        let body = [rec(TAG_PARA_HEADER, 0, &[0u8; 12]), rec(TAG_PARA_TEXT, 1, &text), rec(TAG_CTRL_HEADER, 1, &tcps("16", 1))].concat();
        assert_eq!(hwp_to_markdown(&hwp(0, &body)).unwrap().markdown, "토지 ⑯ 매수청구\n");
        // 겹친 글이 PUA 번호 조각이면 한 번호로, 테두리 없으면 글 그대로
        let body = [rec(TAG_PARA_HEADER, 0, &[0u8; 12]), rec(TAG_PARA_TEXT, 1, &text), rec(TAG_CTRL_HEADER, 1, &tcps("\u{F0289}\u{F0297}", 0))].concat();
        assert_eq!(hwp_to_markdown(&hwp(0, &body)).unwrap().markdown, "토지 ⑮ 매수청구\n");
        // 조종 머리가 없으면 자리 표지는 지운다
        let body = [rec(TAG_PARA_HEADER, 0, &[0u8; 12]), rec(TAG_PARA_TEXT, 1, &text)].concat();
        assert_eq!(hwp_to_markdown(&hwp(0, &body)).unwrap().markdown, "토지  매수청구\n");
    }

    /// HWP 5 표 캡션 — 표 레코드 앞 문단 리스트 머리, 캡션 속성 3 = 아래(kordoc 4.24.5). 예전엔 칸 주소로 읽어 첫 칸에 섞일 수 있었다.
    #[test]
    fn hwp5_table_caption_side() {
        let list = |a: u16, b: u16| {
            let mut d = vec![0u8; 6];
            d.extend_from_slice(&a.to_le_bytes());
            d.extend_from_slice(&b.to_le_bytes());
            d.extend_from_slice(&[0u8; 8]);
            d
        };
        let text = |level: u16, s: &str| {
            let mut t = utf16(s);
            t.extend_from_slice(&13u16.to_le_bytes());
            [rec(TAG_PARA_HEADER, level, &[0u8; 12]), rec(TAG_PARA_TEXT, level + 1, &t)].concat()
        };
        let mut tbl_data = vec![0u8; 4];
        tbl_data.extend_from_slice(&1u16.to_le_bytes());
        tbl_data.extend_from_slice(&2u16.to_le_bytes());
        let doc = |side: u16| {
            let mut cap = vec![0u8; 8];
            cap.extend_from_slice(&u32::from(side).to_le_bytes());
            let body = [
                rec(TAG_PARA_HEADER, 0, &[0u8; 12]),
                rec(TAG_CTRL_HEADER, 1, b" lbt"),
                rec(TAG_LIST_HEADER, 2, &cap),
                text(2, "표 1 인원"),
                rec(TAG_TABLE, 2, &tbl_data),
                rec(TAG_LIST_HEADER, 2, &list(0, 0)),
                text(2, "가"),
                rec(TAG_LIST_HEADER, 2, &list(1, 0)),
                text(2, "나"),
            ]
            .concat();
            hwp_to_markdown(&hwp(0, &body)).unwrap().markdown
        };
        assert_eq!(doc(2), "**표 1 인원**\n\n| 가 | 나 |\n| --- | --- |\n");
        assert_eq!(doc(3), "| 가 | 나 |\n| --- | --- |\n\n**표 1 인원**\n");
    }

    /// 그림 상한(2026-11-13): HWP 5 그림 스트림이 압축 폭탄(풀면 1 MB)이거나 한 장 상한을 넘으면 건너뛰고 센다. 경계 크기는 받는다.
    #[test]
    fn hwp5_pictures_over_the_limits_are_skipped_and_counted() {
        use crate::import_limits::{Limits, with_test_limits};
        let obj = |ctrl: &[u8; 4]| -> Vec<u8> {
            let u = [11u16, u16::from_le_bytes([ctrl[3], ctrl[2]]), u16::from_le_bytes([ctrl[1], ctrl[0]]), 0, 0, 0, 0, 11];
            u.into_iter().flat_map(u16::to_le_bytes).collect()
        };
        let ctrl = |id: &[u8; 4]| {
            let mut d = vec![id[3], id[2], id[1], id[0]];
            d.extend_from_slice(&[0u8; 8]);
            d
        };
        // 그림 1(10 바이트, 경계) · 2(압축 폭탄) · 3(11 바이트, 한 장 초과) · 1 다시(같은 그림 — 세지 않음)
        let mut body = Vec::new();
        for bin in [1u16, 2, 3, 1] {
            let mut text = utf16(&format!("그림{bin} "));
            text.extend(obj(b"gso "));
            text.extend_from_slice(&13u16.to_le_bytes());
            let mut pic = vec![0u8; 71];
            pic.extend_from_slice(&bin.to_le_bytes());
            pic.extend_from_slice(&[0u8; 8]);
            body.extend([rec(TAG_PARA_HEADER, 0, &[0u8; 12]), rec(TAG_PARA_TEXT, 1, &text), rec(TAG_CTRL_HEADER, 1, &ctrl(b"gso ")), rec(TAG_PICTURE, 3, &pic)].concat());
        }
        // BinData 항목: 저장소(2), 1·3 은 압축 안 함(2), 2 는 압축(1)
        let item = |id: u16, compress: u16| {
            let mut b = ((compress << 4) | 2).to_le_bytes().to_vec();
            b.extend_from_slice(&id.to_le_bytes());
            b.extend_from_slice(&3u16.to_le_bytes());
            b.extend(utf16("PNG"));
            rec(TAG_BIN_DATA, 0, &b)
        };
        let bomb = {
            let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
            e.write_all(&vec![0u8; 1 << 20]).unwrap();
            e.finish().unwrap()
        };
        assert!(bomb.len() < 16 * 1024);
        let mut cf = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
        let mut header = vec![0u8; 256];
        header[..17].copy_from_slice(b"HWP Document File");
        cf.create_stream("/FileHeader").unwrap().write_all(&header).unwrap();
        cf.create_stream("/DocInfo").unwrap().write_all(&[style("바탕글"), item(1, 2), item(2, 1), item(3, 2)].concat()).unwrap();
        cf.create_storage("/BodyText").unwrap();
        cf.create_stream("/BodyText/Section0").unwrap().write_all(&body).unwrap();
        cf.create_storage("/BinData").unwrap();
        cf.create_stream("/BinData/BIN0001.PNG").unwrap().write_all(&[1u8; 10]).unwrap();
        cf.create_stream("/BinData/BIN0002.PNG").unwrap().write_all(&bomb).unwrap();
        cf.create_stream("/BinData/BIN0003.PNG").unwrap().write_all(&[3u8; 11]).unwrap();
        cf.flush().unwrap();
        let bytes = cf.into_inner().into_inner();
        let dir = tempfile::tempdir().unwrap();
        let limits = Limits { count: 3, image_bytes: 10, total_bytes: 100 };
        let d = with_test_limits(limits, || hwp_to_markdown_with_assets(&bytes, Some(dir.path()), "x.assets/")).unwrap();
        assert_eq!((d.images, d.skipped_images), (1, 2), "{}", d.markdown);
        assert_eq!(d.markdown.matches("![](x.assets/image1.png)").count(), 2, "{}", d.markdown);
        assert!(d.markdown.contains("그림2") && d.markdown.contains("그림3") && !d.markdown.contains("image2"), "{}", d.markdown);
        assert_eq!(std::fs::read(dir.path().join("image1.png")).unwrap(), [1u8; 10]);
        // 정상: 기본 상한이면 셋 다 가져온다(압축 그림은 풀어서)
        let dir = tempfile::tempdir().unwrap();
        let d = hwp_to_markdown_with_assets(&bytes, Some(dir.path()), "x.assets/").unwrap();
        assert_eq!((d.images, d.skipped_images), (3, 0), "{}", d.markdown);
        assert_eq!(std::fs::metadata(dir.path().join("image2.png")).unwrap().len(), 1 << 20);
    }

    /// 압축 없는 HWP 5 를 손으로 짓는다(FileHeader·DocInfo·BodyText/Section0).
    fn hwp(props: u32, body: &[u8]) -> Vec<u8> {
        let mut cf = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
        let mut header = vec![0u8; 256];
        header[..17].copy_from_slice(b"HWP Document File");
        header[36..40].copy_from_slice(&props.to_le_bytes());
        cf.create_stream("/FileHeader").unwrap().write_all(&header).unwrap();
        let info = [style("바탕글"), style("개요 1"), style("개요 2")].concat();
        cf.create_stream("/DocInfo").unwrap().write_all(&info).unwrap();
        cf.create_storage("/BodyText").unwrap();
        cf.create_stream("/BodyText/Section0").unwrap().write_all(body).unwrap();
        cf.flush().unwrap();
        cf.into_inner().into_inner()
    }

    /// 그림(BinData 저장소 + 그림 개체)과 수식(`HWPTAG_EQEDIT`) — 문단 글 속 개체 자리(조종 11)에 차례로 들어간다.
    #[test]
    fn hwp5_pictures_and_equations() {
        let obj = |ctrl: &[u8; 4]| -> Vec<u8> {
            // 확장 조종 11(8 글자 묶음): 11, 조종 ID 4바이트(2 글자), 4 글자 빈칸, 11
            let mut u = vec![11u16, u16::from_le_bytes([ctrl[3], ctrl[2]]), u16::from_le_bytes([ctrl[1], ctrl[0]]), 0, 0, 0, 0, 11];
            u.truncate(8);
            u.into_iter().flat_map(u16::to_le_bytes).collect()
        };
        let mut text = utf16("넓이는 ");
        text.extend(obj(b"eqed"));
        text.extend(utf16(" 이고 그림은 "));
        text.extend(obj(b"gso "));
        text.extend(utf16(" 입니다"));
        text.extend_from_slice(&13u16.to_le_bytes());
        let ctrl = |id: &[u8; 4]| {
            let mut d = vec![id[3], id[2], id[1], id[0]];
            d.extend_from_slice(&[0u8; 8]);
            d
        };
        let script = "{a+b} over 2";
        let mut eq = vec![0u8; 4];
        eq.extend_from_slice(&(script.encode_utf16().count() as u16).to_le_bytes());
        eq.extend(utf16(script));
        let mut pic = vec![0u8; 71];
        pic.extend_from_slice(&1u16.to_le_bytes());
        pic.extend_from_slice(&[0u8; 8]);
        // 표 안 수식(알 수 없는 명령은 글 그대로)
        let bad = "FOOBAR x";
        let mut eq2 = vec![0u8; 4];
        eq2.extend_from_slice(&(bad.encode_utf16().count() as u16).to_le_bytes());
        eq2.extend(utf16(bad));
        let body = [
            rec(TAG_PARA_HEADER, 0, &[0u8; 12]),
            rec(TAG_PARA_TEXT, 1, &text),
            rec(TAG_CTRL_HEADER, 1, &ctrl(b"eqed")),
            rec(TAG_EQEDIT, 2, &eq),
            rec(TAG_CTRL_HEADER, 1, &ctrl(b"gso ")),
            rec(TAG_PICTURE, 3, &pic),
            para(0, 0, "다음 문단"),
            para(0, 0, "맺음"),
            rec(TAG_CTRL_HEADER, 1, &ctrl(b"eqed")),
            rec(TAG_EQEDIT, 2, &eq2),
        ]
        .concat();
        // DocInfo: 바탕글 스타일 + BinData(저장소, 압축 안 함=2, id 1, "png")
        let mut bin = ((2u16 << 4) | 2).to_le_bytes().to_vec();
        bin.extend_from_slice(&1u16.to_le_bytes());
        bin.extend_from_slice(&3u16.to_le_bytes());
        bin.extend(utf16("PNG"));
        let mut cf = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
        let mut header = vec![0u8; 256];
        header[..17].copy_from_slice(b"HWP Document File");
        cf.create_stream("/FileHeader").unwrap().write_all(&header).unwrap();
        cf.create_stream("/DocInfo").unwrap().write_all(&[style("바탕글"), rec(TAG_BIN_DATA, 0, &bin)].concat()).unwrap();
        cf.create_storage("/BodyText").unwrap();
        cf.create_stream("/BodyText/Section0").unwrap().write_all(&body).unwrap();
        cf.create_storage("/BinData").unwrap();
        cf.create_stream("/BinData/BIN0001.PNG").unwrap().write_all(b"\x89PNGDATA").unwrap();
        cf.flush().unwrap();
        let bytes = cf.into_inner().into_inner();
        let dir = tempfile::tempdir().unwrap();
        let assets = dir.path().join("문서.assets");
        let (kind, d) = to_markdown(&bytes, Some(&assets), "문서.assets/").unwrap();
        assert_eq!(kind, DocKind::Hwp);
        assert_eq!(d.images, 1);
        assert_eq!(d.markdown, "넓이는 $\\frac{{a + b}}{2}$ 이고 그림은 ![](문서.assets/image1.png) 입니다\n\n다음 문단\n\n맺음 `FOOBAR x`\n");
        assert_eq!(std::fs::read(assets.join("image1.png")).unwrap(), b"\x89PNGDATA");
        // 그림 폴더가 없으면 그림은 빠지고 수식은 남는다
        assert_eq!(hwp_to_markdown(&bytes).unwrap().images, 0);
    }

    /// 실제 파일 검토용(8차 F): `LUMI_DOC_FILES=<파일;파일…> LUMI_DOC_OUT=<폴더> cargo test -p md-studio-export --lib doc_probe -- --ignored --nocapture`
    /// — 파일마다 갈래·글자 수·제목·표·그림·각주·수식 수와 걸린 시간, 결과 마크다운은 `<폴더>/<n>.md`, 그림은 `<폴더>/<n>.assets/`.
    #[test]
    #[ignore]
    fn doc_probe() {
        // 파일이 많으면 `LUMI_DOC_LIST=<목록 파일>`(한 줄에 하나, kordoc 판 대조 — PORTING 17차)
        let files = match (std::env::var_os("LUMI_DOC_FILES"), std::env::var_os("LUMI_DOC_LIST")) {
            (Some(f), _) => f.to_string_lossy().split(';').map(str::to_string).collect::<Vec<_>>(),
            (None, Some(l)) => std::fs::read_to_string(l).unwrap().trim_start_matches('\u{FEFF}').lines().map(|s| s.trim().to_string()).collect(),
            (None, None) => return,
        };
        let out = std::path::PathBuf::from(std::env::var_os("LUMI_DOC_OUT").expect("LUMI_DOC_OUT"));
        std::fs::create_dir_all(&out).unwrap();
        for (n, f) in files.iter().map(String::as_str).filter(|s| !s.is_empty()).enumerate() {
            let t = std::time::Instant::now();
            let assets = out.join(format!("{n}.assets"));
            match to_markdown(&std::fs::read(f).unwrap(), Some(&assets), &format!("{n}.assets/")) {
                Ok((kind, d)) => {
                    let m = &d.markdown;
                    let heads = m.lines().filter(|l| l.starts_with('#')).count();
                    let tables = m.matches("\n| --- |").count() + m.matches("\n|---").count() + usize::from(m.starts_with("| "));
                    let notes = m.lines().filter(|l| l.starts_with("[^")).count();
                    println!(
                        "[{n}] {f}\n    {kind:?} 글 {}자 · 제목 {heads} · 표 {tables} · 그림 {} · 각주 {notes} · 수식 {} · {:?}",
                        m.chars().count(),
                        d.images,
                        m.matches('$').count() / 2,
                        t.elapsed()
                    );
                    std::fs::write(out.join(format!("{n}.md")), m).unwrap();
                }
                Err(e) => println!("[{n}] {f}\n    ERR {e:?}"),
            }
        }
    }

    /// 손 확인용: `LUMI_HWP_DIR=<폴더> cargo test -p md-studio-export --lib hwp_probe -- --ignored --nocapture` — 폴더의 .hwp 마다 그림·수식 수.
    #[test]
    #[ignore]
    fn hwp_probe() {
        let Some(dir) = std::env::var_os("LUMI_HWP_DIR") else { return };
        let out = tempfile::tempdir().unwrap();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| !x.eq_ignore_ascii_case("hwp")) {
                continue;
            }
            let t = std::time::Instant::now();
            let keep = std::env::var_os("LUMI_HWP_OUT").map(std::path::PathBuf::from);
            match hwp_to_markdown_with_assets(&std::fs::read(&p).unwrap(), Some(keep.as_deref().unwrap_or(out.path())), "a/") {
                Ok(d) => println!("{} 그림 {} 수식 {} 글 {}자 {:?}", p.display(), d.images, d.markdown.matches('$').count() / 2, d.markdown.chars().count(), t.elapsed()),
                Err(e) => println!("{} ERR {e:?}", p.display()),
            }
        }
    }

    #[test]
    fn hwp5_paragraphs_headings_and_tables() {
        let mut tbl_ctrl = b" lbt".to_vec();
        tbl_ctrl.extend_from_slice(&[0u8; 8]);
        let mut table = vec![0u8; 4];
        table.extend_from_slice(&2u16.to_le_bytes());
        table.extend_from_slice(&2u16.to_le_bytes());
        let cell = |c: u16, r: u16| {
            let mut d = vec![0u8; 6];
            d.extend_from_slice(&c.to_le_bytes());
            d.extend_from_slice(&r.to_le_bytes());
            d.extend_from_slice(&[0u8; 8]);
            rec(TAG_LIST_HEADER, 2, &d)
        };
        let mut tab_text = utf16("가");
        // 탭(인라인 조종, 8 글자 묶음)
        tab_text.extend(std::iter::once(9u16).chain([0u16; 6]).chain(std::iter::once(9u16)).flat_map(u16::to_le_bytes));
        tab_text.extend(utf16("나*"));
        let body = [
            para(0, 1, "큰 제목"),
            para(0, 0, "# 본문 첫 줄"),
            [rec(TAG_PARA_HEADER, 0, &[0u8; 12]), rec(TAG_PARA_TEXT, 1, &tab_text)].concat(),
            rec(TAG_CTRL_HEADER, 1, &tbl_ctrl),
            rec(TAG_TABLE, 2, &table),
            cell(0, 0),
            para(2, 0, "A"),
            cell(1, 0),
            para(2, 0, "B"),
            cell(0, 1),
            para(2, 0, "1"),
            cell(1, 1),
            para(2, 0, "2"),
            para(0, 2, "작은 제목"),
        ]
        .concat();
        let bytes = hwp(0, &body);
        assert_eq!(sniff(&bytes), DocKind::Hwp);
        let d = hwp_to_markdown(&bytes).unwrap();
        assert_eq!(d.markdown, "# 큰 제목\n\n\\# 본문 첫 줄\n\n가\t나\\*\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\n## 작은 제목\n");
        assert_eq!(hwp_to_markdown(&hwp(0x2, &body)), Err(DocError::Locked));
        assert_eq!(hwp_to_markdown(&hwp(0x4, &body)), Err(DocError::Distribution));
    }

    /// 원본 PasswordForm → kordoc 의 HWP 5 암호 갈래: 속성 비트 1 + EncryptVersion 4, 스트림마다 AES-128 CFB-1.
    #[test]
    fn hwp5_password_documents_open_with_the_right_password() {
        let key = crate::doc_crypt::hwp_password_key("열쇠9");
        let lock = |b: &[u8]| crate::doc_crypt::hwp_encrypt_stream(b, &key);
        let build = |version: u32, compressed: bool| {
            let mut cf = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
            let mut header = vec![0u8; 256];
            header[..17].copy_from_slice(b"HWP Document File");
            header[36..40].copy_from_slice(&(0x2u32 | u32::from(compressed)).to_le_bytes());
            header[44..48].copy_from_slice(&version.to_le_bytes());
            cf.create_stream("/FileHeader").unwrap().write_all(&header).unwrap();
            let squeeze = |b: &[u8]| -> Vec<u8> {
                if !compressed {
                    return b.to_vec();
                }
                let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                e.write_all(b).unwrap();
                e.finish().unwrap()
            };
            let info = [rec(16, 0, &[0u8; 26]), rec(17, 0, &[0u8; 72]), style("바탕글"), style("개요 1")].concat();
            cf.create_stream("/DocInfo").unwrap().write_all(&lock(&squeeze(&info))).unwrap();
            cf.create_storage("/BodyText").unwrap();
            let body = [para(0, 1, "비밀 제목"), para(0, 0, "본문입니다")].concat();
            cf.create_stream("/BodyText/Section0").unwrap().write_all(&lock(&squeeze(&body))).unwrap();
            cf.flush().unwrap();
            cf.into_inner().into_inner()
        };
        for compressed in [false, true] {
            let bytes = build(4, compressed);
            assert_eq!(hwp_to_markdown(&bytes), Err(DocError::Locked), "암호 없이");
            assert_eq!(hwp_to_markdown_with_password(&bytes, None, "", "틀림"), Err(DocError::Locked), "틀린 암호");
            let d = hwp_to_markdown_with_password(&bytes, None, "", "열쇠9").unwrap();
            assert_eq!(d.markdown, "# 비밀 제목\n\n본문입니다\n", "압축 {compressed}");
            let (kind, d2) = to_markdown_with_password(&bytes, None, "", "열쇠9").unwrap();
            assert_eq!((kind, d2.markdown), (DocKind::Hwp, d.markdown));
        }
        assert!(matches!(hwp_to_markdown_with_password(&build(3, false), None, "", "열쇠9"), Err(DocError::Open(m)) if m.contains("version 3")));
    }

    /// 원본 kordoc 의 HWPX 암호 갈래(매니페스트 encryption-data): 맞는 암호면 보통 HWPX 로 읽힌다.
    #[test]
    fn hwpx_password_documents_open_with_the_right_password() {
        // 우리 내보내기가 짓는 HWPX(한글 프로그램이 읽는 꼴)를 kordoc 이 읽는 암호 꼴로 잠근다
        let plain = crate::hwpx::render("# 잠긴 제목\n\n잠긴 문서의 본문\n", "t").unwrap().bytes;
        let want = to_markdown(&plain, None, "").unwrap().1.markdown;
        assert!(want.contains("잠긴 문서의 본문"), "{want}");
        let sealed = crate::doc_crypt::hwpx_encrypt(&plain, "pw!", &["Contents/header.xml", "Contents/section0.xml"], 2000).unwrap();
        assert_eq!(sniff(&sealed), DocKind::Hwpx);
        assert_eq!(to_markdown(&sealed, None, "").map(|_| ()), Err(DocError::Locked));
        assert_eq!(to_markdown_with_password(&sealed, None, "", "PW!").map(|_| ()), Err(DocError::Locked));
        assert_eq!(to_markdown_with_password(&sealed, None, "", "pw!").unwrap().1.markdown, want);
    }

    /// 암호 DOCX 는 zip 이 아니라 OLE(EncryptionInfo·EncryptedPackage) — 원본 kordoc 도 풀지 않았다. 「암호 문서」로 알린다.
    #[test]
    fn encrypted_ooxml_is_reported_as_locked() {
        let mut cf = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
        cf.create_stream("/EncryptionInfo").unwrap().write_all(&[4, 0, 4, 0, 0x40, 0, 0, 0]).unwrap();
        cf.create_stream("/EncryptedPackage").unwrap().write_all(&[0u8; 64]).unwrap();
        cf.flush().unwrap();
        let bytes = cf.into_inner().into_inner();
        assert!(is_encrypted_ooxml(&bytes));
        assert_eq!(to_markdown_with_password(&bytes, None, "", "아무").map(|_| ()), Err(DocError::Locked));
    }

    #[test]
    fn broken_pdf_and_unknown_are_refused() {
        assert!(matches!(to_markdown(b"%PDF-1.7\n", None, "").unwrap_err(), DocError::Open(_)));
        assert_eq!(sniff(b"plain"), DocKind::Unknown);
    }

    #[test]
    fn a_table_that_claims_billions_of_cells_is_skipped() {
        let t = TableAcc { level: 0, rows: 65535, cols: 65535, cells: HashMap::new(), cur: None, seen_table: true, in_caption: false, caption: String::new(), caption_below: false };
        assert_eq!(table_markdown(&t), "");
    }
}
