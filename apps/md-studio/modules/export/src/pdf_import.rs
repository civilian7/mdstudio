//! PDF → 마크다운(7차 C) — 원본 `LumiMD.Kordoc` 이 띄우던 Node 도구 kordoc(MIT, `src/pdf/*.ts`)의 PDF 갈래를 **순수 Rust** 로.
//!
//! - 글자 뽑기는 `pdf-extract`(MIT, lopdf 위): 글자마다 글자 공간 → 쪽 공간 행렬·폭·크기를 받는다. ToUnicode CMap·CID(Identity-H)·
//!   Type1/CFF 내장 부호화를 그 크레이트가 푼다(한글 CID 글꼴 포함). kordoc 은 pdf.js 의 TextItem 을 받았다 — 여기서는 글자를
//!   **가까이 붙은 것끼리 묶어** TextItem 꼴(낱말 조각)로 만든 뒤 kordoc 규칙을 그대로 건다.
//! - 옮긴 kordoc 규칙(이름은 원본 함수):
//!   - `normalizeItems`: 좌표 정수 반올림, 0pt·폭 0 숨은 글 버리기, **가짜 볼드**(같은 글을 ±3pt 안에 겹쳐 찍음) 지우기, 공백 글자 = 다음 조각의 낱말 경계 힌트.
//!   - `groupByY`(3pt) → `sortLineByX` → `mergeLineSimple`: 틈이 글자 크기 2배(또는 30pt)를 넘으면 탭, 공백 힌트, 마커(□○▶…) 뒤 공백,
//!     틈 > 0.17em 이면 공백, 한자·가나 ↔ 라틴 좁은 틈은 공백 아님, 균등배분(홀로 선 한글 셋 이상) 붙이기.
//!   - `mergeSuperscriptLines`: 본문 줄과 겹치는 작은 조각 줄(10자 이하·높이 0.8배 이하)을 본문 줄에 흡수.
//!   - `detectHeadings`: 글자 수로 센 글자 크기 중앙값의 1.5/1.3/1.15 배 이상, 200자 미만, 숫자뿐 아님 → `#`/`##`/`###`.
//!   - `bodyLineJoins`·`wrapJoiner`·`WrapLexicon`: 쪽 오른끝까지 찬 줄(0.25em), 넓은 줄(12em), 줄 간격 2em(이웃 줄 간격 1.05배, 3.5em 상한) 안,
//!     같은 크기, 새 항목 머리 아님 → 꺾임. 이음은 조사·어미(다음 줄 첫 어절)·받침 맞는 끝 어절·문서 어휘 증거(두 글자/한 글자 쌍)로
//!     붙이거나 띄운다.
//!   - `cleanPdfText`: 홀로 선 쪽 번호·`- 2 -`·`1 / 5` 줄 지우기, 띄어 찍은 점 리더 잇기.
//!   - 쪽 머리·꼬리(여러 쪽에 되풀이되는 맨 위·맨 아래 줄, 숫자는 같게 봄)를 지운다(kordoc `page-regions` 의 단순판).
//! - (8차 F) **괘선 표 격자**(`table-grid`·`cell-extract` 핵심, `pdf_geom`): 획·얇은 채움 경로의 괘선 → 격자 → 칸마다 글,
//!   병합 칸은 왼쪽 위 칸에. 괘선 없는 표는 예전처럼 **탭 칸 수가 같은 줄이 둘 이상이면 표**.
//! - (8차 F) **다단**: 골 찾기를 각 단 안에서 한 번 더(세·네 단, kordoc `xy-cut` 의 되풀이 나눔 단순판).
//! - (8차 F) **각주**(kordoc `page-regions` `noteLines`·`NOTE_START`): 쪽 맨 아래 본문보다 작은(0.9배 이하) 줄 띠이고 그중 하나가 각주 번호로
//!   시작하면 각주 띠. 본문의 작은 위첨자 번호가 그 번호와 맞으면 `[^N]` 참조 + 쪽 끝 `[^N]: …` 정의, 짝 없는 각주 줄은 글 그대로.
//! - (8차 F) **그림**: 쪽 내용 흐름의 그림 XObject 를 놓인 자리 차례로 `<이름>.assets/image<N>.{jpg,png,jp2}` 로(그림 폴더가 있을 때만).
//! - (9차 H) **칸 클립 표**(`pdf_clip`, kordoc `clip-cells`)·**괘선 없는 표**(`pdf_cluster`, `cluster-detector`)·짧은 괘선 사슬·
//!   적층/중첩 표 나누기(`pdf_geom`)·**쪽 사이 표 잇기**(kordoc `mergeCrossPageTables` 의 핵심: 앞 표가 쪽 아래 16% 띠에서 끝나고 뒤 표가
//!   다음 쪽 위 16% 띠에서 시작, 열 수·좌우 끝(폭 20%)·열 경계(2pt, 같은 거리 옮김 허용)가 같으면 한 표로, 되풀이 머리 행은 뺀다).
//! - (9차 H) 읽기 전 문서 고치기(`pdf_fix`): 색 공간 참조 사전 풀기(pdf-extract Lab panic), 크레이트가 넘기지 않는 칠하기(`B`·`f*`·`b`·`s`)와
//!   클립(`W n`)을 같은 뜻의 연산으로.
//! - (10차) **쪽 아래 두 단 영역**(`pdf_regions`, kordoc `splitTrailingColumnRegion`·`noteLines`): 위는 전폭 머리, 아래는 두 단인 쪽(논문 첫 쪽)을
//!   위 → 왼 단 → 오른 단(→ 단 아래 각주 띠)으로 읽고, 괘선 없는 표 찾기도 영역마다 따로 — 두 단 줄이 「두 칸 표」가 되지 않는다.
//!   쪽 옆 색인 탭은 같은 x 에 여러 토막으로 찍혀도 뺀다(`pdf_cluster::side_tab_glyphs`). 작은 표 셋(`pdf_cluster` 8항).
//! - **안 옮긴 것**: OCR·수식 모델(학습된 모델 파일 — 원본 LumiMD 도 kordoc-exe 에서 OCR 을 돌리지 않아 그림 파일을 들여오기 갈래에서 뺐다),
//!   `clip-cells` 의 괘선 틈 이웃(`findRuledGaps`, 셀 간격 표 — 시험한 실제 PDF 7개에 없음)·쪽 넘김 칸 이어짐(`continues` — 마크다운 칸은 두 쪽에
//!   걸칠 수 없어 쪽 사이 표 잇기가 대신한다).
//! - 암호 PDF: 빈 사용자 암호면 풀고, 아니면 [`DocError::Locked`] — 부르는 쪽이 암호를 물어 [`pdf_to_markdown_with_password`] 로 다시
//!   부른다(10차, 원본 `MdKordocImport` 의 `APassword`·`ALocked`). 틀린 암호도 `Locked`. 암호는 기록하지 않는다. 글이 하나도 없으면(스캔본) [`DocError::NoText`].
//! - pdf-extract 는 깨진 파일에서 panic 할 수 있어(`unwrap`·`expect` 다수) `catch_unwind` 로 감싼다.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use pdf_extract::{MediaBox, OutputDev, OutputError, Transform};
use regex::Regex;

use crate::doc_import::{Doc, DocError};
use crate::pdf_geom::{self, Grid, PageGeom, Placed};
use crate::{pdf_clip, pdf_cluster, pdf_columns, pdf_regions};

/// 쪽 수 상한 — 그보다 큰 문서는 앞부분만(원본 kordoc 은 시간 제한 3분).
const MAX_PAGES: u32 = 2_000;
/// 글자 수 상한.
const MAX_GLYPHS: usize = 8_000_000;

// ───────────────────────── 글자 모으기 ─────────────────────────

#[derive(Clone, Debug)]
struct Item {
    text: String,
    x: f64,
    y: f64,
    w: f64,
    size: f64,
    space_before: bool,
}

#[derive(Default)]
struct Collector {
    pages: Vec<Vec<Item>>,
    cur: Vec<Item>,
    run: Option<Item>,
    pending_space: bool,
    glyphs: usize,
    in_page: bool,
    /// 쪽마다 괘선·칸 클립·채움(8차 F·9차 H)
    geoms: Vec<PageGeom>,
    cur_geom: PageGeom,
    /// 쪽마다 넓이(배경 그림 거르기)
    areas: Vec<f64>,
    /// 쪽마다 (폭, 높이)
    dims: Vec<(f64, f64)>,
}

impl Collector {
    fn flush_run(&mut self) {
        if let Some(r) = self.run.take() {
            self.cur.push(r);
        }
    }
}

impl OutputDev for Collector {
    fn begin_page(&mut self, _page_num: u32, media_box: &MediaBox, _art_box: Option<(f64, f64, f64, f64)>) -> Result<(), OutputError> {
        self.cur.clear();
        self.cur_geom = PageGeom::default();
        let (w, h) = ((media_box.urx - media_box.llx).abs(), (media_box.ury - media_box.lly).abs());
        self.areas.push(w * h);
        self.dims.push((w, h));
        self.run = None;
        self.pending_space = false;
        self.in_page = true;
        Ok(())
    }
    fn end_page(&mut self) -> Result<(), OutputError> {
        self.flush_run();
        self.pages.push(std::mem::take(&mut self.cur));
        self.geoms.push(std::mem::take(&mut self.cur_geom));
        self.in_page = false;
        Ok(())
    }
    fn stroke(&mut self, ctm: &Transform, _cs: &pdf_extract::ColorSpace, _color: &[f64], path: &pdf_extract::Path) -> Result<(), OutputError> {
        if self.in_page {
            self.cur_geom.add_path(ctm, path, false);
        }
        Ok(())
    }
    fn fill(&mut self, ctm: &Transform, cs: &pdf_extract::ColorSpace, color: &[f64], path: &pdf_extract::Path) -> Result<(), OutputError> {
        if self.in_page {
            // 칸 클립 표지(pdf_fix::rewrite_paint_ops 가 `W n` 을 이 색 채움으로 바꿈)
            let mark = matches!(cs, pdf_extract::ColorSpace::DeviceRGB)
                && color.len() == 3
                && color.iter().zip(crate::pdf_fix::CLIP_MARK).all(|(a, b)| (a - b).abs() < 1e-4);
            if mark {
                self.cur_geom.add_clip(ctm, path);
            } else {
                self.cur_geom.add_path(ctm, path, true);
            }
        }
        Ok(())
    }
    fn output_character(&mut self, trm: &Transform, width: f64, _spacing: f64, font_size: f64, ch: &str) -> Result<(), OutputError> {
        self.glyphs += 1;
        if self.glyphs > MAX_GLYPHS {
            return Ok(());
        }
        let sx = trm.m11.hypot(trm.m12);
        let sy = trm.m21.hypot(trm.m22);
        let size = sx.max(sy) * font_size.abs();
        let (x, y) = (trm.m31, trm.m32);
        let w = width * sx * font_size.abs();
        // 제어 문자·빈 글자 = 공백(낱말 경계 힌트). U+0000 으로 매긴 공백 글리프도 같다(kordoc normalizeItems)
        let text: String = ch.chars().filter(|c| !c.is_control()).collect();
        if text.trim().is_empty() {
            self.flush_run();
            self.pending_space = true;
            return Ok(());
        }
        let text = nfkc_radicals(&text);
        if let Some(r) = &mut self.run {
            let end = r.x + r.w;
            let gap = x - end;
            if (y - r.y).abs() < 0.5 && (size - r.size).abs() < 0.5 && gap > -0.3 * size && gap < 0.1 * size.max(1.0) {
                r.text.push_str(&text);
                r.w = (x + w - r.x).max(r.w);
                return Ok(());
            }
        }
        self.flush_run();
        self.run = Some(Item { text, x, y, w, size, space_before: std::mem::take(&mut self.pending_space) });
        Ok(())
    }
    fn begin_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_line(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
}

/// 강희 부수(U+2F00~2FD5)로 매긴 한자 → 통합 한자(kordoc: NFKC, 부수 블록만). 표는 원본과 같은 NFKC 결과를 쓰려고 크레이트 없이
/// 앞 몇 개만 둔다 — 나머지는 그대로(드묾).
fn nfkc_radicals(s: &str) -> String {
    const MAP: &[(char, char)] = &[('\u{2F00}', '一'), ('\u{2F08}', '人'), ('\u{2F17}', '十'), ('\u{2F1D}', '口'), ('\u{2F1F}', '土'), ('\u{2F24}', '大'), ('\u{2F26}', '子'), ('\u{2F3C}', '心'), ('\u{2F47}', '日'), ('\u{2F49}', '月'), ('\u{2F4A}', '木'), ('\u{2F54}', '水'), ('\u{2F55}', '火'), ('\u{2F64}', '田'), ('\u{2F70}', '示'), ('\u{2F83}', '自'), ('\u{2F94}', '言')];
    if !s.chars().any(|c| ('\u{2F00}'..='\u{2FD5}').contains(&c)) {
        return s.to_string();
    }
    s.chars().map(|c| MAP.iter().find(|(a, _)| *a == c).map_or(c, |(_, b)| *b)).collect()
}

// ───────────────────────── 줄 ─────────────────────────

#[derive(Clone, Debug)]
struct Line {
    text: String,
    left: f64,
    right: f64,
    y: f64,
    size: f64,
    /// 같은 쪽 안 읽기 구간(단 나눔) 번호 — 구간이 바뀌면 문단을 잇지 않는다
    seg: usize,
    /// 다듬어 둔 마크다운 덩어리(표·그림·각주 정의, 8차 F) — 문단에 잇지 않고 그대로 낸다
    raw: Option<String>,
    /// 덩어리가 표면 쪽 사이 잇기 재료(9차 H)
    table: Option<TableMeta>,
}

/// 쪽 사이 표 잇기 재료(9차 H): 칸 글·쪽 좌표 상자·열 경계(괘선·클립 표만).
#[derive(Clone, Debug)]
struct TableMeta {
    rows: Vec<Vec<String>>,
    cols_x: Option<Vec<f64>>,
    x1: f64,
    x2: f64,
    top: f64,
    bottom: f64,
    page_h: f64,
}

/// 쪽 덩어리: 마크다운과(표면) 잇기 재료.
#[derive(Clone, Debug)]
struct Raw {
    md: String,
    table: Option<TableMeta>,
}

impl Raw {
    fn text(md: String) -> Raw {
        Raw { md, table: None }
    }
}

fn round_items(items: Vec<Item>) -> Vec<Item> {
    let mut out: Vec<Item> = items
        .into_iter()
        .filter_map(|mut i| {
            i.x = i.x.round();
            i.y = i.y.round();
            i.w = i.w.round().max(1.0);
            i.size = i.size.round();
            i.text = i.text.trim().to_string();
            // 0pt 글꼴 = 숨은 글(kordoc: 프롬프트 주입 막기)
            (i.size > 0.0 && !i.text.is_empty()).then_some(i)
        })
        .collect();
    out.sort_by(|a, b| b.y.total_cmp(&a.y).then(a.x.total_cmp(&b.x)));
    // 가짜 볼드 — 같은 글을 거의 같은 자리(±3pt, x 는 글자 폭 절반)에 여러 번
    let mut dedup: Vec<Item> = Vec::with_capacity(out.len());
    for it in out {
        let dup = dedup.iter().rev().take_while(|p| p.y - it.y <= 3.0).any(|p| {
            let xtol = (it.w * 0.5).clamp(0.5, 3.0);
            (p.y - it.y).abs() <= 3.0 && p.text == it.text && (p.x - it.x).abs() <= xtol
        });
        if !dup {
            dedup.push(it);
        }
    }
    dedup
}

fn group_by_y(items: Vec<Item>) -> Vec<Vec<Item>> {
    let mut lines: Vec<Vec<Item>> = Vec::new();
    let mut cur_y = f64::NAN;
    for it in items {
        if lines.is_empty() || (it.y - cur_y).abs() > 3.0 {
            cur_y = it.y;
            lines.push(Vec::new());
        }
        lines.last_mut().unwrap().push(it);
    }
    lines
}

/// 첨자 줄 병합(kordoc `mergeSuperscriptLines` 의 조각 규칙).
fn merge_superscript_lines(lines: Vec<Vec<Item>>) -> Vec<Vec<Item>> {
    let band = |l: &[Item]| {
        let bottom = l.iter().map(|i| i.y).fold(f64::INFINITY, f64::min);
        let top = l.iter().map(|i| i.y + i.size).fold(f64::NEG_INFINITY, f64::max);
        (bottom, top, top - bottom)
    };
    // (kordoc 4.24.35 `isFragmentLine`) 아이템 수가 아니라 덩어리 수(글자 크기 0.3배 안으로 붙은 무리) ≤ 8 — 한컴이 첨자를 글자마다
    // 따로 찍은 줄이 아이템 수 상한에 걸려 따로 남았다
    let is_frag = |l: &[Item]| {
        let total: usize = l.iter().map(|i| i.text.chars().count()).sum();
        if total == 0 || total > 10 {
            return false;
        }
        let mut by_x: Vec<&Item> = l.iter().collect();
        by_x.sort_by(|a, b| a.x.total_cmp(&b.x));
        let runs = 1 + by_x.windows(2).filter(|w| w[1].x - (w[0].x + w[0].w) > w[1].size * 0.3).count();
        runs <= 8
    };
    let mut out: Vec<Vec<Item>> = Vec::new();
    for cur in lines {
        if let Some(prev) = out.last_mut() {
            let (ab, at, ah) = band(prev);
            let (bb, bt, bh) = band(&cur);
            let overlap = at.min(bt) - ab.max(bb);
            let prev_frag = is_frag(prev) && ah <= bh * 0.8 && overlap >= ah * 0.5;
            let cur_frag = is_frag(&cur) && bh <= ah * 0.8 && overlap >= bh * 0.5;
            if prev_frag || cur_frag {
                prev.extend(cur);
                continue;
            }
        }
        out.push(cur);
    }
    out
}

fn is_hangul_syllable(c: char) -> bool {
    ('가'..='힣').contains(&c)
}

fn is_cjk_non_hangul(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}')
}

/// 균등배분 run 표시(kordoc `detectEvenSpacedItems` 의 핵심: 한글·숫자 한 글자 조각이 셋 이상, 조각 사이 틈 ≤ max(3em, 30)).
fn even_spaced(items: &[Item]) -> Vec<bool> {
    let mut res = vec![false; items.len()];
    let short = |t: &str| {
        let mut cs = t.chars();
        matches!((cs.next(), cs.next()), (Some(c), None) if is_hangul_syllable(c) || c.is_ascii_digit())
    };
    let mut start: Option<usize> = None;
    let close = |res: &mut Vec<bool>, s: usize, e: usize| {
        if e - s >= 3 {
            for r in res.iter_mut().take(e).skip(s + 1) {
                *r = true;
            }
        }
    };
    for i in 0..items.len() {
        let sh = short(&items[i].text);
        if sh && let Some(s) = start {
            let gap = items[i].x - (items[i - 1].x + items[i - 1].w);
            if items[i].space_before || gap > (items[i].size * 3.0).max(30.0) {
                close(&mut res, s, i);
                start = Some(i);
                continue;
            }
        }
        if sh {
            start.get_or_insert(i);
        } else if let Some(s) = start.take() {
            close(&mut res, s, i);
        }
    }
    if let Some(s) = start {
        close(&mut res, s, items.len());
    }
    res
}

fn merge_line(items: &mut [Item]) -> String {
    items.sort_by(|a, b| a.x.total_cmp(&b.x));
    let Some(first) = items.first() else { return String::new() };
    let even = even_spaced(items);
    // (kordoc 4.24.10) 한글 줄 속 한자 약칭 뒤 띄어쓰기는 진짜 공백이다("中 H형강") — 자동 간격으로 보지 않는다
    let hangul_line = items.iter().any(|i| i.text.chars().any(is_hangul_syllable));
    let mut out = first.text.clone();
    for i in 1..items.len() {
        let (p, c) = (&items[i - 1], &items[i]);
        let gap = c.x - (p.x + p.w);
        let fs = (c.size + p.size) / 2.0;
        if gap > (fs * 2.0).max(30.0) {
            out.push('\t');
        } else if even[i] {
            // 붙인다
        } else if gap < fs * 0.35
            && !hangul_line
            && let (Some(a), Some(b)) = (p.text.chars().last(), c.text.chars().next())
            && ((is_cjk_non_hangul(a) && b.is_ascii_alphanumeric()) || (a.is_ascii_alphanumeric() && is_cjk_non_hangul(b)))
        {
            // 아시아-라틴 자동 간격
        } else if c.space_before && gap >= fs * 0.05 {
            out.push(' ');
        } else if p.text.ends_with(['□', '■', '○', '●', '▶', '◆', '◇', 'ㅇ']) && c.text.starts_with(is_hangul_syllable) && gap > 1.0 {
            out.push(' ');
        } else if gap > (fs * 0.17).max(1.0) {
            out.push(' ');
        }
        out.push_str(&c.text);
    }
    out
}

fn dominant_size(items: &[Item]) -> f64 {
    let mut freq: HashMap<i64, usize> = HashMap::new();
    let mut best = (0usize, 0i64);
    for i in items {
        let n = i.text.chars().filter(|c| c.is_alphanumeric()).count().max(1);
        let e = freq.entry(i.size as i64).or_default();
        *e += n;
        if *e > best.0 {
            best = (*e, i.size as i64);
        }
    }
    best.1 as f64
}

/// 표·그림·각주 정의 자리 표지(사용자 영역 글자) — 뒤 번호가 쪽 덩어리 목록의 자리.
const RAW_MARK: char = '\u{E000}';
/// 각주 참조 앞·뒤 표지 — `md_escape` 를 지난 뒤 `[^`·`]` 로 바꾼다.
const NOTE_OPEN: char = '\u{E001}';
const NOTE_CLOSE: char = '\u{E002}';

fn to_line(mut l: Vec<Item>, seg: usize, raws: &[Raw]) -> Option<Line> {
    if let Some(m) = l.iter().find(|i| i.text.starts_with(RAW_MARK)) {
        let idx: usize = m.text[RAW_MARK.len_utf8()..].parse().ok()?;
        let r = raws.get(idx);
        return Some(Line { text: m.text.clone(), left: f64::NAN, right: f64::NAN, y: m.y, size: 0.0, seg, raw: r.map(|r| r.md.clone()), table: r.and_then(|r| r.table.clone()) });
    }
    let size = dominant_size(&l);
    let left = l.iter().map(|i| i.x).fold(f64::INFINITY, f64::min);
    let right = l.iter().map(|i| i.x + i.w).fold(f64::NEG_INFINITY, f64::max);
    // 줄 높이 기준은 대표 크기 조각의 기준선
    let y = l.iter().find(|i| i.size == size).map_or(l[0].y, |i| i.y);
    let text = merge_line(&mut l);
    let text = text.trim().to_string();
    (!text.is_empty()).then_some(Line { text, left, right, y, size, seg, raw: None, table: None })
}

/// 두 단 나눔 골(kordoc `columns`·`xy-cut` 의 단순판): 쪽 폭 30~70% 사이에서 줄을 가로지르는 조각이 가장 적은 세로 띠.
/// 띠는 글자 크기 중앙값 이상 넓고, 가로지르는 줄이 10% 이하이며, 양쪽에 줄이 30%씩은 있어야 한다.
fn find_gutter(lines: &[Vec<Item>]) -> Option<f64> {
    if lines.len() < 8 {
        return None;
    }
    let minx = lines.iter().flatten().map(|i| i.x).fold(f64::INFINITY, f64::min);
    let maxx = lines.iter().flatten().map(|i| i.x + i.w).fold(f64::NEG_INFINITY, f64::max);
    let width = maxx - minx;
    if width < 200.0 {
        return None;
    }
    let mut sizes: Vec<f64> = lines.iter().flatten().map(|i| i.size).collect();
    sizes.sort_by(f64::total_cmp);
    let em = sizes[sizes.len() / 2].max(4.0);
    let n = lines.len();
    let crossing = |g: f64| lines.iter().filter(|l| l.iter().any(|i| i.x < g && i.x + i.w > g)).count();
    let sides = |g: f64| {
        let left = lines.iter().filter(|l| l.iter().any(|i| i.x + i.w <= g)).count();
        let right = lines.iter().filter(|l| l.iter().any(|i| i.x >= g)).count();
        (left, right)
    };
    let mut best: Option<(f64, f64)> = None; // (골 가운데, 띠 폭)
    let mut run_start: Option<f64> = None;
    let mut x = minx + width * 0.3;
    let end = minx + width * 0.7;
    while x <= end + 1.0 {
        let ok = x <= end && crossing(x) * 10 <= n;
        match (ok, run_start) {
            (true, None) => run_start = Some(x),
            (false, Some(s)) => {
                let w = x - s;
                if w >= em && best.is_none_or(|(_, bw)| w > bw) {
                    best = Some(((s + x) / 2.0, w));
                }
                run_start = None;
            }
            _ => {}
        }
        x += 1.0;
    }
    let (g, _) = best?;
    let (l, r) = sides(g);
    (l * 10 >= n * 3 && r * 10 >= n * 3).then_some(g)
}

/// 줄마다 낱말 조각을 구절로 묶은 사각형(pdf_columns, kordoc TextItem 꼴).
fn row_phrases(row: &[Item]) -> Vec<pdf_columns::Rect> {
    pdf_columns::phrases(&row.iter().map(|i| (i.x, i.y, i.w, i.size)).collect::<Vec<_>>())
}

/// 쪽 두 단 골(9차 H): 예전 줄 가로지르기 골 → kordoc 기하 골(`detectColumnGutter`) → 위·아래 띠 되풀이 골(`detectPersistentColumnGutter`).
fn page_gutter(rows: &[Vec<Item>]) -> Option<f64> {
    find_gutter(rows).or_else(|| {
        let rects: Vec<pdf_columns::Rect> = rows.iter().flat_map(|r| row_phrases(r)).collect();
        pdf_columns::detect_column_gutter(&rects).or_else(|| pdf_columns::persistent_column_gutter(&rects))
    })
}

/// 쪽 아래쪽 두 단 영역(10차, kordoc `splitTrailingColumnRegion`) — (아래 영역 첫 줄 차례, 골 x).
fn trailing_split(rows: &[Vec<Item>]) -> Option<pdf_regions::TrailingSplit> {
    // 전후 비교용(시험 빌드만): `LUMI_PDF_NO_REGIONS=1` 이면 10차 쪽 아래 두 단 영역을 끈다
    #[cfg(test)]
    if std::env::var_os("LUMI_PDF_NO_REGIONS").is_some() {
        return None;
    }
    let segs: Vec<Vec<pdf_regions::Seg>> =
        rows.iter().map(|r| r.iter().map(|i| pdf_regions::Seg { x: i.x, w: i.w, y: i.y, size: i.size, chars: i.text.chars().filter(|c| !c.is_whitespace()).count() }).collect()).collect();
    pdf_regions::trailing_column_split(&segs)
}

/// 아래 영역을 자르는 y(위 영역 마지막 줄과 아래 영역 첫 줄 사이).
fn split_y(rows: &[Vec<Item>], start: usize) -> f64 {
    let avg = |r: &Vec<Item>| r.iter().map(|i| i.y).sum::<f64>() / r.len().max(1) as f64;
    (avg(&rows[start - 1]) + avg(&rows[start])) / 2.0
}

/// 단 맨 아래 각주 띠 줄 수(kordoc `noteLines`).
fn column_notes(rows: &[Vec<Item>]) -> usize {
    let lines: Vec<(f64, String)> = rows.iter().map(|r| (r.iter().map(|i| i.size).fold(0.0, f64::max), r.iter().map(|i| i.text.as_str()).collect::<Vec<_>>().join(" "))).collect();
    pdf_regions::note_lines(&lines)
}

/// 줄이 골을 가로지르나 — 구절(붙은 낱말 묶음)이 골에 걸치면 전폭 줄(제목·넓은 표).
fn row_crosses(row: &[Item], g: f64) -> bool {
    row.iter().any(|i| i.x < g && i.x + i.w > g) || row_phrases(row).iter().any(|r| r.x < g && r.x + r.w > g)
}

/// 문서 전체에 걸친 들여오기 상태(8차 F): 쪽 번호·그림 파일·쓴 각주 이름.
#[derive(Default)]
struct DocCtx {
    page: usize,
    /// 그림 폴더 앞붙이(`<이름>.assets/`) — 없으면 그림을 뽑지 않는다
    prefix: Option<String>,
    files: Vec<(String, Vec<u8>)>,
    labels: HashSet<String>,
    /// 그림 상한([`crate::import_limits`]) — 넘은 그림은 링크 없이 건너뛰고 센다
    budget: crate::import_limits::ImageBudget,
}

fn mark(idx: usize, x: f64, y: f64, w: f64) -> Item {
    Item { text: format!("{RAW_MARK}{idx}"), x, y, w: w.max(1.0), size: 10.0, space_before: false }
}

/// 칸 글 하나: 줄로 묶어 어절 규칙으로 잇는다(괘선·클립·무리 표 공용).
fn cell_text(mut v: Vec<Item>) -> String {
    v.sort_by(|a, b| b.y.total_cmp(&a.y).then(a.x.total_cmp(&b.x)));
    let mut out = String::new();
    for mut l in group_by_y(v) {
        let t = merge_line(&mut l).replace('\t', " ");
        let t = t.trim();
        if t.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push_str(wrap_joiner(&out, t, None));
        }
        out.push_str(t);
    }
    collapse_even_spacing(&out)
}

/// 칸 글 행들 → 마크다운 표(첫 행이 머리).
fn table_md(rows: &[Vec<String>]) -> String {
    let nc = rows.iter().map(Vec::len).max().unwrap_or(0);
    let pad = |r: &Vec<String>| -> Vec<String> {
        let mut r = r.clone();
        r.resize(nc, String::new());
        r
    };
    fn refs(r: &[String]) -> Vec<&str> {
        r.iter().map(String::as_str).collect()
    }
    let mut t = vec![pipe_row(&refs(&pad(&rows[0]))), format!("|{}", " --- |".repeat(nc))];
    t.extend(rows[1..].iter().map(|r| pipe_row(&refs(&pad(r)))));
    t.join("\n")
}

/// 격자 안 글자를 칸에 담아 표 행으로. 칸이 하나뿐(글상자)이거나 글이 없으면 None.
fn grid_table(g: &Grid, items: &[Item]) -> Option<(Vec<Vec<String>>, Vec<usize>)> {
    let nc = g.cols.len() - 1;
    let nr = g.rows.len() - 1;
    let anchors = g.anchors();
    let distinct: HashSet<usize> = anchors.iter().copied().collect();
    if distinct.len() < 2 {
        return None;
    }
    let mut cells: Vec<Vec<Item>> = vec![Vec::new(); nr * nc];
    let mut taken = Vec::new();
    for (k, it) in items.iter().enumerate() {
        let (cx, cy) = (it.x + it.w / 2.0, it.y + it.size * 0.35);
        if !g.contains(cx, cy) {
            continue;
        }
        if let Some((r, c)) = g.cell_at(cx, cy) {
            cells[anchors[r * nc + c]].push(it.clone());
            taken.push(k);
        }
    }
    if taken.is_empty() {
        return None;
    }
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut texts: Vec<Option<String>> = cells.into_iter().map(|v| (!v.is_empty()).then(|| cell_text(v))).collect();
    for r in 0..nr {
        let row: Vec<String> = (0..nc).map(|c| if anchors[r * nc + c] == r * nc + c { texts[r * nc + c].take().unwrap_or_default() } else { String::new() }).collect();
        if row.iter().any(|t| !t.is_empty()) {
            rows.push(row);
        }
    }
    if rows.is_empty() {
        return None;
    }
    Some((rows, taken))
}

static NOTE_START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:\d{1,3}\s|[*†‡§¹²³⁴⁵⁶⁷⁸⁹])").unwrap());
static NOTE_NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:(\d{1,3})\s+|([¹²³⁴⁵⁶⁷⁸⁹⁰]+)\s*)(.+)$").unwrap());

fn sup_to_ascii(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '⁰' => '0',
            '¹' => '1',
            '²' => '2',
            '³' => '3',
            '⁴'..='⁹' => char::from(b'0' + (c as u32 - '⁰' as u32) as u8),
            c => c,
        })
        .collect()
}

/// 쪽 아래 각주 띠(kordoc `noteLines`)를 떼어 각주 정의 덩어리로. 본문에 짝 위첨자가 없으면 그대로 둔다.
fn take_footnotes(rows: &mut Vec<Vec<Item>>, ctx: &mut DocCtx) -> Option<String> {
    let len = rows.len();
    if len < 4 {
        return None;
    }
    let sizes: Vec<f64> = rows.iter().map(|l| l.iter().map(|i| i.size).fold(0.0, f64::max)).collect();
    let body = sizes.iter().copied().filter(|s| sizes.iter().filter(|o| (*o - s).abs() < 0.5).count() * 4 >= len).fold(0.0, f64::max);
    let mut n = 0;
    while n < len && sizes[len - 1 - n] <= body * 0.9 {
        n += 1;
    }
    if n == 0 || len - n < 3 {
        return None;
    }
    let tail: Vec<String> = rows[len - n..].iter().map(|r| merge_line(&mut r.clone())).collect();
    if !tail.iter().any(|t| NOTE_START.is_match(t)) {
        return None;
    }
    // (번호, 글) — 번호 없는 줄은 앞 각주에 잇는다
    let mut notes: Vec<(Option<String>, String)> = Vec::new();
    for t in &tail {
        if let Some(c) = NOTE_NUM.captures(t) {
            let num = c.get(1).map_or_else(|| sup_to_ascii(&c[2]), |m| m.as_str().to_string());
            notes.push((Some(num), c[3].trim().to_string()));
        } else if t.trim_start().starts_with(['*', '†', '‡', '§']) || notes.is_empty() {
            notes.push((None, t.trim().to_string()));
        } else if let Some(last) = notes.last_mut() {
            let j = wrap_joiner(&last.1, t.trim(), None);
            last.1.push_str(j);
            last.1.push_str(t.trim());
        }
    }
    let nums: HashSet<&str> = notes.iter().filter_map(|(n, _)| n.as_deref()).collect();
    // 본문 줄의 작은 위첨자 번호(줄 머리가 아님)
    let mut hits: Vec<(usize, usize, String)> = Vec::new();
    for (ri, row) in rows[..len - n].iter().enumerate() {
        let dom = dominant_size(row);
        let minx = row.iter().map(|i| i.x).fold(f64::INFINITY, f64::min);
        for (ii, it) in row.iter().enumerate() {
            let d = sup_to_ascii(&it.text);
            if !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()) && nums.contains(d.as_str()) && it.size <= dom * 0.85 && it.x > minx + 0.5 {
                hits.push((ri, ii, d));
            }
        }
    }
    if hits.is_empty() {
        return None;
    }
    let mut label_of: HashMap<String, String> = HashMap::new();
    for (_, _, d) in &hits {
        if !label_of.contains_key(d) {
            let mut l = d.clone();
            if ctx.labels.contains(&l) {
                l = format!("{d}-{}", ctx.page + 1);
            }
            ctx.labels.insert(l.clone());
            label_of.insert(d.clone(), l);
        }
    }
    for (ri, ii, d) in &hits {
        rows[*ri][*ii].text = format!("{NOTE_OPEN}{}{NOTE_CLOSE}", label_of[d]);
    }
    rows.truncate(len - n);
    let defs: Vec<String> = notes
        .into_iter()
        .map(|(num, text)| match num.as_ref().and_then(|n| label_of.get(n)) {
            Some(l) => format!("[^{l}]: {}", md_escape(&text)),
            None => md_escape(&num.map_or(text.clone(), |n| format!("{n} {text}"))),
        })
        .collect();
    Some(defs.join("\n\n"))
}

fn page_lines(items: Vec<Item>, geom: &PageGeom, (page_w, page_h): (f64, f64), images: Vec<Placed>, freq: &mut HashMap<i64, usize>, ctx: &mut DocCtx) -> Vec<Line> {
    let mut items = round_items(items);
    // 실제 PDF 검토용(시험 빌드만): `LUMI_PDF_DUMP_PAGES=0,40` 이면 그 쪽 조각(x,y,폭,크기,글)을 줄마다 찍는다
    #[cfg(test)]
    if std::env::var("LUMI_PDF_DUMP_PAGES").is_ok_and(|v| v.split(',').any(|p| p.trim() == ctx.page.to_string())) {
        for r in group_by_y(items.clone()) {
            let s: Vec<String> = r.iter().map(|i| format!("[{:.0},{:.0} w{:.0} s{:.1}]{}", i.x, i.y, i.w, i.size, i.text)).collect();
            eprintln!("DUMP p{} {}", ctx.page, s.join(" "));
        }
    }
    // 쪽 옆 세로 색인 탭 글자(kordoc sideTabGlyphs·removeSideTabs) — 표 열이 되지 않게, 글 흐름에도 남기지 않는다
    {
        let probe: Vec<pdf_cluster::CItem> = items
            .iter()
            .enumerate()
            .map(|(k, i)| pdf_cluster::CItem { text: i.text.clone(), x: i.x, y: i.y, w: i.w, size: i.size, space_before: i.space_before, src: vec![k] })
            .collect();
        let tabs = pdf_cluster::side_tab_glyphs(&probe);
        if !tabs.is_empty() {
            items = items.into_iter().enumerate().filter(|(k, _)| !tabs.contains(k)).map(|(_, i)| i).collect();
        }
    }
    for i in &items {
        *freq.entry(i.size as i64).or_default() += i.text.chars().filter(|c| c.is_alphanumeric()).count();
    }
    let mut raws: Vec<Raw> = Vec::new();
    let mut marks: Vec<Item> = Vec::new();
    // 칸 클립 표(9차 H) → 괘선 표(8차 F, 클립 격자 안 것은 버림·클립 격자가 없는 쪽만 획 조각 사슬). 넓이 작은 격자부터 글을 가져간다(안쪽 표 먼저)
    let clip = pdf_clip::clip_grids(&geom.clips, page_w, page_h);
    let segs = geom.finish_segs(clip.is_empty());
    let line = pdf_clip::drop_line_grids_inside(pdf_geom::build_grids(&segs), &clip);
    let mut grids: Vec<(bool, Grid)> = clip.into_iter().map(|g| (true, g)).chain(line.into_iter().map(|g| (false, g))).collect();
    grids.sort_by(|a, b| (a.1.width() * (a.1.top() - a.1.bottom())).total_cmp(&(b.1.width() * (b.1.top() - b.1.bottom()))));
    let mut placed: Vec<(usize, Item)> = Vec::new();
    for (_, g) in &grids {
        // 벡터 차트의 격자·축 숫자(kordoc isChartTable)는 표가 아니다 — 글로 둔다
        if let Some((rows, taken)) = grid_table(g, &items).filter(|(rows, _)| !pdf_cluster::is_chart_table(rows)) {
            let taken: HashSet<usize> = taken.into_iter().collect();
            items = items.into_iter().enumerate().filter(|(k, _)| !taken.contains(k)).map(|(_, i)| i).collect();
            let meta = TableMeta { rows: rows.clone(), cols_x: Some(g.cols.clone()), x1: g.left(), x2: g.right(), top: g.top(), bottom: g.bottom(), page_h };
            placed.push((raws.len(), mark(raws.len(), g.left(), g.top(), g.width())));
            raws.push(Raw { md: table_md(&rows), table: Some(meta) });
        }
    }
    // 괘선 없는 표(9차 H, kordoc cluster-detector) — 남은 글에서
    {
        let citems: Vec<pdf_cluster::CItem> = items
            .iter()
            .enumerate()
            .map(|(k, i)| pdf_cluster::CItem { text: i.text.clone(), x: i.x, y: i.y, w: i.w, size: i.size, space_before: i.space_before, src: vec![k] })
            .collect();
        let snapshot = &items;
        let text = |src: &[usize]| cell_text(src.iter().filter_map(|k| snapshot.get(*k).cloned()).collect());
        // 두 단 본문은 쪽 전체에서 찾지 않고 단마다(kordoc: 두 단 줄이 한 표 행으로 섞이지 않게)
        let all_rows = group_by_y(items.clone());
        let gutter = page_gutter(&all_rows).or_else(|| pdf_cluster::two_column_prose_cut(&citems));
        // 10차: 쪽 아래쪽만 두 단(위는 전폭 머리) — 위 영역과 두 단을 따로(kordoc splitTrailingColumnRegion 이 표 찾기보다 먼저)
        let trailing = if gutter.is_none() { trailing_split(&all_rows).map(|t| (split_y(&all_rows, t.start), t.x)) } else { None };
        let tables = match (gutter, trailing) {
            (None, Some((cut, x))) => {
                let (lower, upper): (Vec<_>, Vec<_>) = citems.into_iter().partition(|i| i.y < cut);
                let (left, right): (Vec<_>, Vec<_>) = lower.into_iter().partition(|i| i.x + i.w <= x);
                let mut t = pdf_cluster::detect(upper, &text);
                t.extend(pdf_cluster::detect(left, &text));
                t.extend(pdf_cluster::detect(right, &text));
                t
            }
            (Some(g), _) => {
                let (left, rest): (Vec<_>, Vec<_>) = citems.into_iter().partition(|i| i.x + i.w <= g);
                let right: Vec<_> = rest.into_iter().filter(|i| i.x >= g).collect();
                let mut t = pdf_cluster::detect(left, &text);
                t.extend(pdf_cluster::detect(right, &text));
                t
            }
            (None, None) => pdf_cluster::detect(citems, &text),
        };
        if !tables.is_empty() {
            let mut taken: HashSet<usize> = HashSet::new();
            for t in tables {
                if t.used.iter().any(|k| taken.contains(k)) {
                    continue;
                }
                taken.extend(t.used.iter().copied());
                let meta = TableMeta { rows: t.cells.clone(), cols_x: None, x1: t.x1, x2: t.x2, top: t.y2, bottom: t.y1, page_h };
                placed.push((raws.len(), mark(raws.len(), t.x1, t.y2, t.x2 - t.x1)));
                raws.push(Raw { md: table_md(&t.cells), table: Some(meta) });
            }
            items = items.into_iter().enumerate().filter(|(k, _)| !taken.contains(k)).map(|(_, i)| i).collect();
        }
    }
    marks.extend(placed.into_iter().map(|(_, m)| m));
    if let Some(prefix) = ctx.prefix.clone() {
        for p in images {
            // 모을 때 메모리 상한으로 비운 그림(빈 바이트)도 여기서 건너뜀으로 센다
            if !ctx.budget.admit(p.bytes.len() as u64) {
                continue;
            }
            let name = format!("image{}.{}", ctx.files.len() + 1, p.ext);
            marks.push(mark(raws.len(), p.x, p.top, p.w));
            raws.push(Raw::text(format!("![]({prefix}{name})")));
            ctx.files.push((name, p.bytes));
        }
    }
    let mut rows = merge_superscript_lines(group_by_y(items));
    let notes = take_footnotes(&mut rows, ctx);
    marks.sort_by(|a, b| b.y.total_cmp(&a.y));
    for m in marks {
        let at = rows.iter().position(|r| r.first().is_some_and(|i| i.y < m.y)).unwrap_or(rows.len());
        rows.insert(at, vec![m]);
    }
    if let Some(defs) = notes {
        let bottom = rows.iter().flatten().map(|i| i.y).fold(f64::INFINITY, f64::min);
        let (minx, maxx) = rows.iter().flatten().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), i| (a.min(i.x), b.max(i.x + i.w)));
        rows.push(vec![mark(raws.len(), minx, bottom - 1.0, maxx - minx)]);
        raws.push(Raw::text(defs));
    }
    let mut out = Vec::new();
    let mut seg = 0;
    order_rows(rows, &mut seg, &mut out, &raws, 0);
    out
}

/// 쪽 끝·첫머리 띠(쪽 높이의 16%, kordoc `PAGE_EDGE_BAND`).
const PAGE_EDGE_BAND: f64 = 0.16;
/// 좌우 끝 차 상한(폭 대비, `NEIGHBOR_TABLE_EPSILON`).
const NEIGHBOR_TABLE_EPSILON: f64 = 0.2;
/// 열 경계 차 상한(pt, `CONTINUATION_COL_TOL`).
const CONTINUATION_COL_TOL: f64 = 2.0;

fn unit_row(rows: &[Vec<String>]) -> bool {
    static UNIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*\(\s*단위\s*[:：]").unwrap());
    rows.first().is_some_and(|r| r.first().is_some_and(|c| UNIT.is_match(c)) && r[1..].iter().all(|c| c.trim().is_empty()))
}

fn row_key(r: &[String]) -> String {
    r.iter().map(|c| c.split_whitespace().collect::<String>()).collect::<Vec<_>>().join("\u{1F}")
}

/// 쪽 사이 표 잇기(kordoc `mergeCrossPageTables` 핵심) — 이을 수 있으면 이은 표.
fn join_tables(prev: &TableMeta, cur: &TableMeta) -> Option<TableMeta> {
    let nc = |t: &TableMeta| t.rows.first().map_or(0, Vec::len);
    if nc(prev) != nc(cur) || nc(prev) == 0 {
        return None;
    }
    // 앞 표가 쪽 아래 띠에서 끝나고 뒤 표가 쪽 위 띠에서 시작
    if prev.bottom > prev.page_h * PAGE_EDGE_BAND || cur.top < cur.page_h * (1.0 - PAGE_EDGE_BAND) {
        return None;
    }
    if unit_row(&prev.rows) && unit_row(&cur.rows) {
        return None;
    }
    let width = (prev.x2 - prev.x1).max(cur.x2 - cur.x1).max(1.0);
    if (prev.x1 - cur.x1).abs() > width * NEIGHBOR_TABLE_EPSILON || (prev.x2 - cur.x2).abs() > width * NEIGHBOR_TABLE_EPSILON {
        return None;
    }
    if let (Some(px), Some(cx)) = (&prev.cols_x, &cur.cols_x) {
        if px.len() != cx.len() {
            return None;
        }
        let dx = px[px.len() - 1] - cx[cx.len() - 1];
        if !px.iter().zip(cx).all(|(a, b)| (a - b - dx).abs() <= CONTINUATION_COL_TOL) {
            return None;
        }
    }
    // 되풀이 머리 행 빼기
    let mut rows = prev.rows.clone();
    let skip = usize::from(cur.rows.len() > 1 && row_key(&prev.rows[0]) == row_key(&cur.rows[0]) && prev.rows[0].iter().any(|c| !c.trim().is_empty()));
    rows.extend(cur.rows[skip..].iter().cloned());
    Some(TableMeta { rows, cols_x: prev.cols_x.clone(), x1: prev.x1, x2: prev.x2, top: prev.top, bottom: cur.bottom, page_h: cur.page_h })
}

/// 골로 단을 나눠 읽기 차례로 줄을 낸다. 각 단 안에서 한 번 더 나눈다(세·네 단, 8차 F).
fn order_rows(rows: Vec<Vec<Item>>, seg: &mut usize, out: &mut Vec<Line>, raws: &[Raw], depth: u8) {
    // 9차 H: 전폭 제목·꼬리가 골을 가려도 위·아래 띠에서 되풀이 확인한 골(kordoc detectPersistentColumnGutter)
    let gutter = match depth {
        0 => page_gutter(&rows),
        1 => find_gutter(&rows),
        _ => None,
    };
    let Some(g) = gutter else {
        // 10차: 위 전폭 + 아래 두 단 — 위 줄들 → 왼 단 → 오른 단 → (단 아래 각주 띠) 왼 → 오른
        if depth == 0
            && let Some(t) = trailing_split(&rows)
        {
            let mut rows = rows;
            let lower = rows.split_off(t.start);
            out.extend(rows.into_iter().filter_map(|l| to_line(l, *seg, raws)));
            let (mut left, mut right): (Vec<Vec<Item>>, Vec<Vec<Item>>) = (Vec::new(), Vec::new());
            for row in lower {
                let (l, r): (Vec<Item>, Vec<Item>) = row.into_iter().partition(|i| i.x + i.w <= t.x);
                if !l.is_empty() {
                    left.push(l);
                }
                if !r.is_empty() {
                    right.push(r);
                }
            }
            let (nl, nr) = (column_notes(&left), column_notes(&right));
            let left_notes = left.split_off(left.len() - nl);
            let right_notes = right.split_off(right.len() - nr);
            for part in [left, right, left_notes, right_notes] {
                if !part.is_empty() {
                    *seg += 1;
                    order_rows(part, seg, out, raws, 2);
                }
            }
            *seg += 1;
            return;
        }
        out.extend(rows.into_iter().filter_map(|l| to_line(l, *seg, raws)));
        return;
    };
    // 골을 가로지르는 줄(제목·넓은 표)은 그대로 한 줄, 나머지가 이어진 구간은 왼쪽 단 줄들 → 오른쪽 단 줄들
    let mut left: Vec<Vec<Item>> = Vec::new();
    let mut right: Vec<Vec<Item>> = Vec::new();
    let flush = |left: &mut Vec<Vec<Item>>, right: &mut Vec<Vec<Item>>, seg: &mut usize, out: &mut Vec<Line>| {
        if left.is_empty() && right.is_empty() {
            return;
        }
        *seg += 1;
        order_rows(std::mem::take(left), seg, out, raws, depth + 1);
        *seg += 1;
        order_rows(std::mem::take(right), seg, out, raws, depth + 1);
        *seg += 1;
    };
    for row in rows {
        if row_crosses(&row, g) {
            flush(&mut left, &mut right, seg, out);
            out.extend(to_line(row, *seg, raws));
            continue;
        }
        let (l, r): (Vec<Item>, Vec<Item>) = row.into_iter().partition(|i| i.x + i.w <= g);
        if !l.is_empty() {
            left.push(l);
        }
        if !r.is_empty() {
            right.push(r);
        }
    }
    flush(&mut left, &mut right, seg, out);
}

// ───────────────────────── 쪽 머리·꼬리·쪽 번호 ─────────────────────────

static PAGE_NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:\d{1,4}|\d{1,4}\s*[|│]|[|│]\s*\d{1,4}|[-–—]\s*[-–—]?\d+[-–—]?\s*[-–—]?|\d+\s*/\s*\d+|(?i:page)\s*\d+(?:\s*(?:of|/)\s*\d+)?|\d+\s*쪽)$").unwrap());

fn page_key(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).map(|c| if c.is_ascii_digit() { '#' } else { c }).collect()
}

fn strip_running(pages: &mut [Vec<Line>]) {
    // 홀로 선 쪽 번호(맨 위·맨 아래 둘씩 안)
    for p in pages.iter_mut() {
        let n = p.len();
        let mut drop = HashSet::new();
        for k in (0..n.min(2)).chain(n.saturating_sub(2)..n) {
            if PAGE_NUMBER.is_match(p[k].text.trim()) {
                drop.insert(k);
            }
        }
        let mut k = 0;
        p.retain(|_| {
            k += 1;
            !drop.contains(&(k - 1))
        });
    }
    if pages.len() < 3 {
        return;
    }
    // 되풀이되는 머리·꼬리: 맨 위·맨 아래 줄 꼴이 쪽 절반 넘게(그리고 셋 이상) 같으면
    let mut count: HashMap<String, usize> = HashMap::new();
    for p in pages.iter() {
        let mut seen = HashSet::new();
        // 9차 H: 표·그림 덩어리 표지 줄(`RAW_MARK` + 번호)은 숫자를 같게 보는 키로 모두 같아져 머리·꼬리로 지워졌다 — 세지 않는다
        for l in p.iter().take(2).chain(p.iter().rev().take(2)).filter(|l| l.raw.is_none()) {
            let k = page_key(&l.text);
            if seen.insert(k.clone()) {
                *count.entry(k).or_default() += 1;
            }
        }
    }
    // 홀·짝 쪽 머리가 다른 문서(책)도 있어 쪽 30% 이상이면 되풀이로 본다
    let need = (pages.len() * 3 / 10).max(3);
    let running: HashSet<String> = count.into_iter().filter(|(_, c)| *c >= need).map(|(k, _)| k).collect();
    if running.is_empty() {
        return;
    }
    for p in pages.iter_mut() {
        for _ in 0..2 {
            if p.len() > 1 && p.first().is_some_and(|l| l.raw.is_none() && running.contains(&page_key(&l.text))) {
                p.remove(0);
            }
            if p.len() > 1 && p.last().is_some_and(|l| l.raw.is_none() && running.contains(&page_key(&l.text))) {
                p.pop();
            }
        }
    }
}

// ───────────────────────── 줄 꺾임 이음(kordoc line-wrap) ─────────────────────────

const TAIL: &str = r"[.,)」』’”]*";

static PARTICLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^(?:다\.|의|에|에서|에는|에게|에도|에서는|까지|부터|처럼|마다|만|도|들|들이|들의|들은|들을|들에게|서는|서도|라고|라며|은|는|을|를|으로|로|으로서|로서|으로써|로써|에서도|에서의|에서만|에서부터|에만|에의|에게는|에게도|께서|께서는|께서도|으로는|로는|으로도|로도|으로부터|로부터|부터는|까지는|까지도|보다도|라도|이라도|까지와|까지의|에서와|으로의|로의|들과|들과의|들로|들도|들에|들에서|들만|이다|이며|이나|이라는|이라고|이라며|인데|이므로|이지만|이면서){TAIL}$"
    ))
    .unwrap()
});
static PARTICLE_AFTER_CONS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"^(?:이|과|과의|이고|인|인지|임|임을|임에도|이어야){TAIL}$")).unwrap());
static PARTICLE_AFTER_VOWEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^(?:가|와|와의|라는){TAIL}$")).unwrap());
static ENDING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^(?:어야|아야|여야|므로|으므로|지만|면서|으면서|으며|거나|더라도|든지|었다|았다|였다|었으며|았으며|였으며|었고|았고|였고|였던|졌다|졌으며|졌고|졌던|는데|겠다|겠고|겠으며|습니다|니다|니까){TAIL}$"
    ))
    .unwrap()
});
static ADNOMINAL_HAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^한{TAIL}$")).unwrap());
static SUFFIX_JEOK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"^적(?:인|으로|이다|이며|이고|임|인데|이라|이지만|으로서){TAIL}$")).unwrap());
static SUFFIX_NOUN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^(?:화(?:하|한|할|함|했|해|된|되|됨|돼|됐)[가-힣]*|[량률율](?:을|이|은|의|에|도|과|으로|이다)|성(?:을|이|은|의|에|도|으로|이다)){TAIL}$"
    ))
    .unwrap()
});
static SPLIT_SEO: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^서(?:는|도|의|부터|만)?{TAIL}$")).unwrap());
static SPLIT_NA: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^나{TAIL}$")).unwrap());
static VERB_FORM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^(?:하는|하여|하고|하며|하였다|하였으며|하였고|하였다고|했다|했으며|했고|했다고|했다며|한다|한다고|한다며|한다는|할|함|하겠다|하겠다고|하겠습니다|하기로|하면|하면서|하도록|해야|되는|되어|된|된다|된다고|된다는|되었다|되었으며|되었고|됐다|됐으며|되며|되고|되면|됨|돼|하기|하게|하지|하거나|해서|하는데|함으로써|함에|함을|함이|하기에|하기도|되지|되기|되도록|되거나|되면서){TAIL}$"
    ))
    .unwrap()
});
static AUX_BEFORE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:야|도록|토록|로|게|도|히|고자|를|을|면|서|라고|다고|려고|자고|냐고|며|라|려|까지)$").unwrap());
static STANDALONE_SYLLABLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:및|등|수|것|그|이|저|더|또|각|약|총|중|간|때|뿐|듯|채|전|후|내|외|한|두|세|네|몇|새|첫|온|본|곧|꼭|잘|못|안|좀|늘|다|왜|뭐|시|할|데|뒤|된)$").unwrap()
});
static DATE_DAY_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|\s)\d*월\s+\d*일$").unwrap());
static COUNTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:명|일|월|년|개|원|건|회|차|호|조|항|층|톤|대|곳|시|분|초|배|위|점|주|종|억|만|천|%|퍼센트)").unwrap());
static ITEM_HEAD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:[□■◆◇○●◎◦▪▫•※▶▷►❍❏❑✓✔➢➤☞]|[①-⑳]|[-–·∙ㆍ*]\s|\(?\d{1,2}[.)](?:[^\d]|$)|\(?[가-하][.)]|\([가-하\d]{1,2}\)|[ⅠⅡⅢⅣⅤⅥⅦⅧⅨⅩ]|제\d+[조항호장절])").unwrap()
});
static MULTI_LEVEL_NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{1,2}(?:\.\d{1,3})+\.?\s").unwrap());
static SENTENCE_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"[.?!。][”"’」』)]?$"#).unwrap());
static BARE_UNIT_PAREN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\((?:%|‰|[가-힣]{1,3}|[A-Za-z]{1,5}|[A-Za-z]+/[A-Za-z]+)\)[.,]?$").unwrap());

const CLOSE_TAIL: &[char] = &['’', '”', '」', '』', ')', ']', '〉', '》', '>'];

fn has_batchim(c: char) -> bool {
    let k = c as u32;
    (0xAC00..0xAC00 + 11172).contains(&k) && (k - 0xAC00) % 28 != 0
}

fn hangul_run_end(s: &str) -> &str {
    let start = s.char_indices().rev().take_while(|(_, c)| is_hangul_syllable(*c)).last().map_or(s.len(), |(i, _)| i);
    &s[start..]
}

fn hangul_run_start(s: &str) -> &str {
    let end = s.char_indices().find(|(_, c)| !is_hangul_syllable(*c)).map_or(s.len(), |(i, _)| i);
    &s[..end]
}

/// 문서 어휘 증거(kordoc `WrapLexicon`) — 글자는 char 단위.
#[derive(Default)]
struct WrapLexicon {
    joined1: HashMap<(char, char), u32>,
    joined2: HashMap<((char, char), (char, char)), u32>,
    spaced1: HashMap<(char, char), u32>,
    spaced2: HashMap<((char, char), (char, char)), u32>,
    words: HashMap<String, u32>,
    pairs: HashSet<String>,
    heads: HashSet<String>,
    spaced_heads: HashSet<String>,
    /// 넓은 이웃 줄 사이 기준선 간격(글자 크기, 간격) — kordoc 4.24.15 `addPitch`/`bodyPitch`
    pitches: Vec<(f64, f64)>,
}

impl WrapLexicon {
    /// 줄 흐름의 이웃한 넓은 두 줄(같은 글자 크기) 사이 간격 하나를 더한다.
    fn add_pitch(&mut self, font_size: f64, pitch: f64) {
        if font_size > 0.0 && pitch > 0.0 && pitch < 4.0 * font_size {
            self.pitches.push((font_size, pitch));
        }
    }

    /// 이 글자 크기(±15%) 본문의 줄 간격 — 표본 넷 이상의 중앙값.
    fn body_pitch(&self, font_size: f64) -> Option<f64> {
        let mut ps: Vec<f64> = self.pitches.iter().filter(|(fs, _)| (fs - font_size).abs() <= 0.15 * font_size).map(|(_, p)| *p).collect();
        ps.sort_by(f64::total_cmp);
        (ps.len() >= 4).then(|| ps[ps.len() >> 1])
    }

    fn add_line(&mut self, text: &str) {
        for seg in text.split('\t') {
            let toks: Vec<Vec<char>> = seg.split(' ').filter(|t| !t.is_empty()).map(|t| t.chars().collect()).collect();
            for i in 0..toks.len() {
                let t = &toks[i];
                let n = t.len();
                let ts: String = t.iter().collect();
                if i > 0 && i + 1 < toks.len() {
                    *self.words.entry(ts.clone()).or_default() += 1;
                    let run = hangul_run_start(&ts);
                    let rc: Vec<char> = run.chars().collect();
                    for j in 2..=rc.len().min(6) {
                        self.heads.insert(rc[..j].iter().collect());
                    }
                }
                if i + 1 < toks.len() {
                    let next: String = toks[i + 1].iter().collect();
                    self.pairs.insert(format!("{ts} {next}"));
                    let tail = hangul_run_end(&ts);
                    if !tail.is_empty() {
                        self.spaced_heads.insert(format!("{tail} {}", toks[i + 1][0]));
                    }
                }
                for a in 0..n.saturating_sub(1) {
                    *self.joined1.entry((t[a], t[a + 1])).or_default() += 1;
                    if a >= 1 && a + 2 < n {
                        *self.joined2.entry(((t[a - 1], t[a]), (t[a + 1], t[a + 2]))).or_default() += 1;
                    }
                }
                if i + 1 < toks.len() {
                    let u = &toks[i + 1];
                    *self.spaced1.entry((t[n - 1], u[0])).or_default() += 1;
                    if n >= 2 && u.len() >= 2 {
                        *self.spaced2.entry(((t[n - 2], t[n - 1]), (u[0], u[1]))).or_default() += 1;
                    }
                }
            }
        }
    }
    fn is_word(&self, w: &str) -> bool {
        self.words.get(w).copied().unwrap_or(0) > 0
    }
    fn joined_word(&self, l: &str, r: &str) -> bool {
        self.is_word(&format!("{l}{r}")) && !self.pairs.contains(&format!("{l} {r}"))
    }
    fn evidence(&self, left: &str, right: &str) -> Option<&'static str> {
        let l: Vec<char> = left.chars().collect();
        let r: Vec<char> = right.chars().collect();
        let decide = |j: u32, s: u32| match (j > 0, s > 0) {
            (true, false) => Some(""),
            (false, true) => Some(" "),
            _ => None,
        };
        let n = l.len();
        if n >= 2 && r.len() >= 2 {
            let k = ((l[n - 2], l[n - 1]), (r[0], r[1]));
            if let Some(v) = decide(self.joined2.get(&k).copied().unwrap_or(0), self.spaced2.get(&k).copied().unwrap_or(0)) {
                return Some(v);
            }
        }
        if n > 0 && !r.is_empty() {
            let k = (l[n - 1], r[0]);
            return decide(self.joined1.get(&k).copied().unwrap_or(0), self.spaced1.get(&k).copied().unwrap_or(0));
        }
        None
    }
}

fn ends_as_word(word: &str) -> bool {
    let h = word.trim_end_matches(CLOSE_TAIL);
    let cs: Vec<char> = h.chars().collect();
    if cs.len() < 2 || !cs.iter().all(|c| is_hangul_syllable(*c)) {
        return false;
    }
    let last = cs[cs.len() - 1];
    if matches!(last, '을' | '를' | '는' | '은' | '히' | '른' | '할' | '야' | '게' | '의') {
        return true;
    }
    let prev = cs[cs.len() - 2];
    match last {
        '이' | '과' => has_batchim(prev),
        '가' | '와' => !has_batchim(prev),
        _ => false,
    }
}

fn particle_continues(left: &str, right_word: &str) -> bool {
    let right = right_word.find(['”', '’', '"', '」', '』']).map_or(right_word, |i| &right_word[..i]);
    let h = left.trim_end_matches(CLOSE_TAIL);
    let Some(last) = h.chars().last() else { return false };
    if !(is_hangul_syllable(last) || last.is_ascii_alphanumeric()) {
        return false;
    }
    if PARTICLE.is_match(right) {
        return true;
    }
    if !is_hangul_syllable(last) {
        return false;
    }
    let hlen = h.chars().count();
    if SUFFIX_JEOK.is_match(right) || (hlen >= 2 && SUFFIX_NOUN.is_match(right)) || ENDING.is_match(right) {
        return true;
    }
    if right.starts_with("다") && right.chars().nth(1).is_some_and(|c| matches!(c, '.' | ';' | ':' | '!' | '?')) {
        return true;
    }
    if (last == '에' && SPLIT_SEO.is_match(right)) || (last == '이' && SPLIT_NA.is_match(right)) {
        return true;
    }
    if PARTICLE_AFTER_CONS.is_match(right) {
        return has_batchim(last);
    }
    if PARTICLE_AFTER_VOWEL.is_match(right) {
        return !has_batchim(last);
    }
    let aux = AUX_BEFORE.is_match(&h.replace(['”', '’', '"', '」', '』', '“', '‘'], ""));
    if ADNOMINAL_HAN.is_match(right) {
        return hlen >= 2 && !aux && !h.ends_with(['는', '은', '한', '다', '어', '년']);
    }
    let become_ = right.starts_with(['되', '된', '됐', '됨', '돼']);
    VERB_FORM.is_match(right) && !aux && !((last == '이' || (last == '가' && hlen >= 3)) && become_)
}

fn starts_new_item(prev: &str, next: &str) -> bool {
    let t = next.trim_start();
    let prev = prev.trim_end();
    // (kordoc 4.24.35) 괄호 안 수에서 꺾인 줄("공모전’(4.1⏎6.~5.16.)")의 "6." 은 항목 번호가 아니라 수의 뒷자리다
    ITEM_HEAD.is_match(t)
        && !(t.starts_with("다.") && prev.ends_with(is_hangul_syllable))
        && !(PAREN_DECIMAL_END.is_match(prev) && t.starts_with(|c: char| c.is_ascii_digit()))
}

/// 괄호 안 소수·날짜가 줄 끝에서 갈렸나(`(4.1`·`(23.`) — kordoc `/\(\d+\.\d*$/`.
static PAREN_DECIMAL_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\(\d+\.\d*$").unwrap());

/// 수 가운데서 꺾인 줄(kordoc 4.24.35·4.24.36 `wrapJoiner`): 천 단위 묶음이 모자란 `1,2⏎96억`, 괄호 안 소수 `(23.⏎7개월)`·날짜
/// `(4.1⏎6.~5.16.)`, 네 자리 연도 `20⏎25년까지` 는 한 수라 붙인다.
fn split_number_joins(left: &str, right: &str) -> bool {
    let digits = |s: &str| s.chars().take_while(char::is_ascii_digit).count();
    // 천 단위 묶음: 왼쪽 끝 `숫자,d` 또는 `숫자,dd` + 오른쪽 머리 숫자가 정확히 3−묶음 길이
    let lc: Vec<char> = left.chars().collect();
    let tail = lc.iter().rev().take_while(|c| c.is_ascii_digit()).count();
    if (1..=2).contains(&tail) && lc.len() >= tail + 2 && lc[lc.len() - tail - 1] == ',' && lc[lc.len() - tail - 2].is_ascii_digit() {
        if digits(right) == 3 - tail {
            return true;
        }
    }
    // 괄호 안 소수: 오른쪽이 숫자로 시작하되 `숫자.` 하나뿐인 낱말(다음 항목 번호)은 아니다
    if PAREN_DECIMAL_END.is_match(left) && right.starts_with(|c: char| c.is_ascii_digit()) {
        let d = digits(right);
        if !(d > 0 && &right[d..] == ".") {
            return true;
        }
    }
    // 네 자리 연도: 왼쪽 끝 `19`·`20`(+한 자리) 앞이 숫자 아님, 오른쪽 `d{1,2}년`
    let rd = digits(right);
    if (1..=2).contains(&rd) && right[rd..].starts_with('년') && (2..=3).contains(&tail) {
        let head: String = lc[lc.len() - tail..].iter().collect();
        let before_ok = lc.len() == tail || !lc[lc.len() - tail - 1].is_ascii_digit();
        if before_ok && (head.starts_with("19") || head.starts_with("20")) && tail + rd == 4 {
            return true;
        }
    }
    false
}

fn is_cjk_punct(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{303F}' | '\u{3040}'..='\u{30FF}' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{FF00}'..='\u{FFEF}')
}

fn unspaced_cjk(prev: &str, next: &str) -> bool {
    let has_hangul = |s: &str| s.chars().any(|c| is_hangul_syllable(c) || ('ㄱ'..='ㅣ').contains(&c));
    prev.trim_end().chars().last().is_some_and(is_cjk_punct)
        && next.trim_start().chars().next().is_some_and(is_cjk_punct)
        && !has_hangul(prev)
        && !has_hangul(next)
}

/// 꺾인 자리 이음(kordoc `wrapJoiner`): "" 붙임, " " 띄움.
fn wrap_joiner(prev_text: &str, next_text: &str, lex: Option<&WrapLexicon>) -> &'static str {
    let prev = prev_text.trim_end();
    let next = next_text.trim_start();
    let (Some(a), Some(b)) = (prev.chars().last(), next.chars().next()) else { return " " };
    if matches!(a, ',' | ';' | ':' | '!' | '?') || (DATE_DAY_END.is_match(prev) && b != '(') {
        return " ";
    }
    if unspaced_cjk(prev, next) {
        return "";
    }
    let left = prev.rsplit(char::is_whitespace).next().unwrap_or(prev);
    let right = next.split(char::is_whitespace).next().unwrap_or(next);
    if split_number_joins(left, right) {
        return "";
    }
    if particle_continues(left, right) {
        return "";
    }
    if ends_as_word(left) {
        return " ";
    }
    let latin_only = !prev.chars().chain(next.chars()).any(is_hangul_syllable);
    if left.ends_with('-') && left.chars().rev().nth(1).is_some_and(|c| c.is_ascii_alphabetic()) && b.is_ascii_alphabetic() && latin_only {
        let r = right.trim_end_matches(['.', ',', ';', ':', '!', '?', ')']);
        return if lex.is_some_and(|l| l.joined_word(left, r)) { "" } else { " " };
    }
    if matches!(a, '·' | 'ㆍ' | '‧' | '-') && !prev.ends_with("··") && !prev.ends_with("…") && (is_hangul_syllable(b) || b.is_ascii_alphanumeric()) {
        return "";
    }
    if (a.is_ascii_alphabetic() && b.is_ascii_alphabetic()) || (a.is_ascii_digit() && b.is_ascii_digit()) {
        return " ";
    }
    if let Some(ev) = lex.and_then(|l| l.evidence(left, right)) {
        return ev;
    }
    let alnum_kr = |c: char| is_hangul_syllable(c) || c.is_ascii_alphanumeric();
    if let Some(l) = lex
        && left.chars().last().is_some_and(alnum_kr)
        && right.chars().next().is_some_and(alnum_kr)
        && l.joined_word(left, right.trim_end_matches(['.', ',', ')', '」', '』', '’', '”', ';', ':']))
    {
        return "";
    }
    if left.ends_with(|c: char| c.is_ascii_digit()) && COUNTER.is_match(right) {
        return "";
    }
    let single = |s: &str| {
        let mut c = s.chars();
        matches!((c.next(), c.next()), (Some(x), None) if is_hangul_syllable(x))
    };
    if let Some(l) = lex {
        if single(left) && right.starts_with(is_hangul_syllable) && !STANDALONE_SYLLABLE.is_match(left) && (right.chars().count() == 1 || !l.is_word(left)) {
            return "";
        }
        let r1 = right.trim_end_matches(['.', ',', ')', '」', '』', '’', '”']);
        if left.ends_with(is_hangul_syllable) && single(r1) && !STANDALONE_SYLLABLE.is_match(r1) && !l.is_word(r1) && !l.is_word(right) {
            return "";
        }
        let tail = hangul_run_end(left);
        let run = hangul_run_start(right);
        if !tail.is_empty() && !run.is_empty() && !STANDALONE_SYLLABLE.is_match(tail) {
            let head2: String = run.chars().take(2).collect();
            let first = run.chars().next().unwrap();
            if l.heads.contains(&format!("{tail}{head2}")) && !l.spaced_heads.contains(&format!("{tail} {first}")) {
                return "";
            }
        }
        let lc: Vec<char> = left.chars().collect();
        if lc.len() >= 2
            && lc[lc.len() - 2..].iter().all(|c| is_hangul_syllable(*c))
            && right.starts_with('(')
            && right[1..].find(')').is_some_and(|i| !right[1..1 + i].contains(['(', ' ']))
            && !ends_as_word(left)
            && !left.ends_with(['함', '음', '됨', '임', '다'])
            && !BARE_UNIT_PAREN.is_match(right)
            && !right[1..].starts_with(|c: char| c.is_ascii_digit())
        {
            return "";
        }
    }
    " "
}

/// 이웃한 두 줄 사이 이음(kordoc `bodyLineJoins`): "\n" 잇지 않음, "" 붙임, " " 띄움.
fn body_line_joins(lines: &[Line], lex: &WrapLexicon) -> Vec<&'static str> {
    const FULL_TOL: f64 = 0.25;
    const MIN_WIDTH_EM: f64 = 12.0;
    const MAX_PITCH_EM: f64 = 2.0;
    const MAX_PITCH_ABS_EM: f64 = 3.5;
    const PITCH_REL: f64 = 1.05;
    let right = lines.iter().map(|l| l.right).fold(f64::NEG_INFINITY, f64::max);
    let full = |l: &Line| right - l.right < FULL_TOL * l.size;
    let next_word_no_room = |a: &Line, b: &Line| {
        let t = b.text.trim();
        let n = t.chars().count();
        let Some(w) = t.split(char::is_whitespace).next() else { return false };
        if n == 0 {
            return false;
        }
        let em = (b.right - b.left) / n as f64;
        let adv = if unspaced_cjk(&a.text, &b.text) { 1.0 } else { w.chars().count() as f64 + 1.0 };
        right - a.right < adv * em
    };
    let cands: Vec<usize> = (0..lines.len()).filter(|&i| full(&lines[i]) || (i + 1 < lines.len() && next_word_no_room(&lines[i], &lines[i + 1]))).collect();
    let ragged = cands.iter().filter(|&&i| full(&lines[i])).count() * 2 < cands.len();
    let pitch = |k: usize| lines[k].y - lines[k + 1].y;
    let same = |k: usize| (lines[k + 1].size - lines[k].size).abs() <= 0.15 * lines[k].size;
    let (mut p1, mut p2, mut i1) = (f64::INFINITY, f64::INFINITY, usize::MAX);
    for k in 0..lines.len().saturating_sub(1) {
        let p = pitch(k);
        let narrow = (lines[k].right - lines[k].left).min(lines[k + 1].right - lines[k + 1].left) < 3.0 * lines[k].size;
        if p <= 0.0 || !same(k) || narrow {
            continue;
        }
        if p < p1 {
            p2 = p1;
            p1 = p;
            i1 = k;
        } else if p < p2 {
            p2 = p;
        }
    }
    let mut out = Vec::new();
    for i in 0..lines.len().saturating_sub(1) {
        let (a, b) = (&lines[i], &lines[i + 1]);
        let fs = a.size;
        // 다른 쌍이 없으면 쪽 줄 흐름의 본문 줄 간격(kordoc 4.24.15 `bodyPitch`) — 줄 둘뿐인 묶음이 넓은 줄 간격 본문을 문단 경계로 끊었다
        let own = if i == i1 { p2 } else { p1 };
        let others = if own.is_finite() { own } else { lex.body_pitch(fs).unwrap_or(f64::INFINITY) };
        let max_pitch = if others.is_finite() { (MAX_PITCH_ABS_EM * fs).min((MAX_PITCH_EM * fs).max(others * PITCH_REL)) } else { MAX_PITCH_EM * fs };
        let word_wrap = ragged && !full(a) && next_word_no_room(a, b) && !MULTI_LEVEL_NUMBER.is_match(b.text.trim_start());
        let wraps = fs > 0.0
            && (full(a) || word_wrap)
            && a.right - a.left >= MIN_WIDTH_EM * fs
            && a.y - b.y > 0.0
            && a.y - b.y < max_pitch
            && (b.size - fs).abs() <= 0.15 * fs
            && !a.text.contains('\t')
            && !b.text.contains('\t')
            && !starts_new_item(&a.text, &b.text)
            // (kordoc 4.24.31) 문장이 끝난 찬 줄 뒤 다단계 번호 줄도 새 조항 — "…참조할 수 있다." ⏎ "7.3.4 명명법"
            && !(SENTENCE_END.is_match(a.text.trim_end()) && MULTI_LEVEL_NUMBER.is_match(b.text.trim_start()));
        out.push(if !wraps {
            "\n"
        } else if word_wrap {
            if unspaced_cjk(&a.text, &b.text) { "" } else { " " }
        } else {
            wrap_joiner(&a.text, &b.text, Some(lex))
        });
    }
    out
}

// ───────────────────────── 블록·마크다운 ─────────────────────────

struct Block {
    text: String,
    size: f64,
    /// 쪽 끝 블록이 오른끝까지 찬 줄로 끝났나(쪽 넘김 잇기 후보)
    open_end: bool,
    page_start: bool,
    /// `text` 가 다듬은 마크다운 덩어리(표·그림·각주 정의)
    raw: bool,
    /// 표 덩어리면 쪽 사이 잇기 재료(9차 H)
    table: Option<TableMeta>,
}

/// 홀로 선 한 글자 셋 이상 연속 붙이기(kordoc `collapseEvenSpacing(text, false)`, 날짜 빈칸 "년 월 일"은 그대로).
fn collapse_even_spacing(text: &str) -> String {
    let toks: Vec<&str> = text.split(' ').collect();
    let single = |t: &str| {
        let mut c = t.chars();
        matches!((c.next(), c.next()), (Some(x), None) if is_hangul_syllable(x) || x.is_ascii_digit())
    };
    let hangul1 = |t: &str| {
        let mut c = t.chars();
        matches!((c.next(), c.next()), (Some(x), None) if is_hangul_syllable(x))
    };
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        if hangul1(toks[i]) {
            let mut j = i + 1;
            while j < toks.len() && single(toks[j]) {
                j += 1;
            }
            if j - i >= 3 {
                let run = &toks[i..j];
                let date_blank = run.iter().all(|t| !hangul1(t) || t.contains(['년', '월', '일', '시', '분', '초']));
                if !date_blank {
                    out.push(run.concat());
                    i = j;
                    continue;
                }
            }
        }
        out.push(toks[i].to_string());
        i += 1;
    }
    out.join(" ")
}

fn median_size(freq: &HashMap<i64, usize>) -> f64 {
    let total: usize = freq.values().sum();
    if total == 0 {
        return 0.0;
    }
    let mut v: Vec<(i64, usize)> = freq.iter().map(|(k, c)| (*k, *c)).collect();
    v.sort();
    let mid = total / 2;
    let mut cum = 0;
    for (s, c) in &v {
        cum += c;
        if cum > mid {
            return *s as f64;
        }
    }
    v.last().map_or(0.0, |x| x.0 as f64)
}

fn md_escape(s: &str) -> String {
    // 소프트 하이픈 → `-`·낱말 안 `_` 그대로(kordoc 4.24.13·4.22.7, 이 크레이트 공통 규칙)
    let s = crate::doc_import::soft_hyphens(s);
    let e = crate::doc_import::escape_underscores(&s.replace('\\', "\\\\").replace('`', "\\`").replace('*', "\\*").replace('[', "\\[").replace(']', "\\]").replace('<', "&lt;"));
    let t = e.trim_start();
    let numbered = t.split_once(". ").is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    if t.starts_with(['#', '>', '|', '+', '=']) || numbered || (t.starts_with('-') && !t.starts_with("- ")) {
        format!("\\{e}")
    } else {
        e
    }
}

fn bullet(s: &str) -> Option<&str> {
    for b in ['•', '◦', '▪', '∙', '●'] {
        if let Some(rest) = s.strip_prefix(b) {
            return Some(rest.trim_start());
        }
    }
    s.strip_prefix("- ").map(str::trim_start)
}

fn pipe_row(cells: &[&str]) -> String {
    // 칸 안은 줄 머리 규칙(번호·#)이 필요 없다 — 강조 표지와 칸 구분자만
    let c: Vec<String> = cells
        .iter()
        .map(|c| crate::doc_import::escape_underscores(&crate::doc_import::soft_hyphens(c.trim()).replace('\\', "\\\\").replace('*', "\\*").replace('`', "\\`").replace('|', "\\|")))
        .collect();
    format!("| {} |", c.join(" | "))
}

/// 블록들을 마크다운으로(제목·글머리표·탭 칸 표).
fn render(blocks: &[Block], median: f64) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < blocks.len() {
        let b = &blocks[i];
        if b.raw {
            out.push(b.text.clone());
            i += 1;
            continue;
        }
        // 탭 칸 표: 칸 수가 같은(2 이상) 블록이 둘 이상 이어짐
        let cols = b.text.split('\t').count();
        if cols >= 2 && !b.text.contains('\n') {
            let mut j = i + 1;
            while j < blocks.len() && !blocks[j].raw && !blocks[j].text.contains('\n') && blocks[j].text.split('\t').count() == cols {
                j += 1;
            }
            if j - i >= 2 {
                let rows: Vec<Vec<&str>> = blocks[i..j].iter().map(|b| b.text.split('\t').collect()).collect();
                let mut t = vec![pipe_row(&rows[0]), format!("|{}", " --- |".repeat(cols))];
                t.extend(rows[1..].iter().map(|r| pipe_row(r)));
                out.push(t.join("\n"));
                i = j;
                continue;
            }
        }
        let text = b.text.replace('\t', "  ");
        let plain = text.trim();
        let ratio = if median > 0.0 { b.size / median } else { 1.0 };
        let digits_only = plain.chars().all(|c| c.is_ascii_digit() || c.is_whitespace());
        let level = if plain.chars().count() >= 200 || digits_only || plain.contains('\n') {
            0
        } else if ratio >= 1.5 {
            1
        } else if ratio >= 1.3 {
            2
        } else if ratio >= 1.15 {
            3
        } else {
            0
        };
        if level > 0 {
            out.push(format!("{} {}", "#".repeat(level), md_escape(&collapse_even_spacing(plain))));
        } else if let Some(rest) = bullet(plain) {
            out.push(format!("- {}", md_escape(&collapse_even_spacing(rest))));
        } else {
            // 한 블록 안 줄바꿈(잇지 않은 줄)은 마크다운 줄 끝 두 칸 대신 그대로 문단 안 줄로 — 원문 줄을 지킨다
            let lines: Vec<String> = plain.split('\n').map(|l| md_escape(&collapse_even_spacing(l.trim()))).collect();
            out.push(lines.join("  \n"));
        }
        i += 1;
    }
    let mut s = out.join("\n\n");
    // 띄어 찍은 점 리더(". . . .") 잇기
    static LEADER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(?: \.){3,}").unwrap());
    s = LEADER.replace_all(&s, |c: &regex::Captures| ".".repeat(c[0].len().div_ceil(2))).into_owned();
    s.push('\n');
    s
}

/// 줄 묶음 → 문단 블록. 잇지 않는 자리마다 새 블록(같은 쪽 안).
fn page_blocks(all: &[Line], lex: &WrapLexicon) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut start = 0;
    while start < all.len() {
        let mut end = start + 1;
        while end < all.len() && all[end].seg == all[start].seg {
            end += 1;
        }
        let first_seg = start == 0;
        blocks.extend(seg_blocks(&all[start..end], lex, first_seg));
        start = end;
    }
    blocks
}

fn seg_blocks(lines: &[Line], lex: &WrapLexicon, page_start_flag: bool) -> Vec<Block> {
    let joins = body_line_joins(lines, lex);
    let mut blocks: Vec<Block> = Vec::new();
    let right = lines.iter().map(|l| l.right).fold(f64::NEG_INFINITY, f64::max);
    for (i, l) in lines.iter().enumerate() {
        if let Some(raw) = &l.raw {
            blocks.push(Block { text: raw.clone(), size: 0.0, open_end: false, page_start: blocks.is_empty() && page_start_flag, raw: true, table: l.table.clone() });
            continue;
        }
        let after_raw = i > 0 && lines[i - 1].raw.is_some();
        let join = if i == 0 || after_raw { "\n" } else { joins[i - 1] };
        if join == "\n" || blocks.is_empty() {
            blocks.push(Block { text: l.text.clone(), size: l.size, open_end: false, page_start: blocks.is_empty() && page_start_flag, raw: false, table: None });
        } else {
            let b = blocks.last_mut().unwrap();
            b.text.push_str(join);
            b.text.push_str(&l.text);
        }
        let b = blocks.last_mut().unwrap();
        b.open_end = right - l.right < 0.25 * l.size && l.right - l.left >= 12.0 * l.size && !l.text.contains('\t');
    }
    blocks
}

/// CID 글꼴 `/W` 의 범위 꼴(`첫 끝 폭`)을 배열 꼴(`첫 [폭 …]`)로 고쳐 쓴다.
///
/// pdf-extract 0.12.1 은 범위 꼴을 잘못 읽는다(끝 번호와 폭 자리에 첫 번호를 다시 읽고 범위를 비움 — `src/lib.rs` `PdfCIDFont::new`)
/// → 폭이 `/DW`(흔히 0)로 떨어져 글자 위치가 한 점에 겹친다(krilla·한컴 등 많은 생성기가 범위 꼴을 쓴다). 크레이트를 고치지 않고
/// 읽기 전에 문서를 고친다. 범위가 너무 크면(4096 넘음) 그대로 둔다.
fn normalize_cid_widths(doc: &mut pdf_extract::Document) {
    use pdf_extract::Object;
    // /W 배열이 있는 곳: 직접 값이면 (사전 번호, None), 참조면 (배열 번호)
    let mut direct = Vec::new();
    let mut indirect = Vec::new();
    for (id, obj) in &doc.objects {
        let Ok(d) = obj.as_dict() else { continue };
        let cid = d.get(b"Subtype").and_then(Object::as_name).is_ok_and(|n| n == b"CIDFontType0" || n == b"CIDFontType2");
        if !cid {
            continue;
        }
        match d.get(b"W") {
            Ok(Object::Array(_)) => direct.push(*id),
            Ok(Object::Reference(r)) => indirect.push(*r),
            _ => {}
        }
    }
    let fix = |w: &[Object]| -> Option<Vec<Object>> {
        let num = |o: &Object| o.as_float().ok().map(f64::from).or_else(|| o.as_i64().ok().map(|i| i as f64));
        let mut out = Vec::new();
        let mut i = 0;
        let mut changed = false;
        while i < w.len() {
            match w.get(i + 1)? {
                Object::Array(a) => {
                    out.push(w[i].clone());
                    out.push(Object::Array(a.clone()));
                    i += 2;
                }
                _ => {
                    let (first, last, width) = (w[i].as_i64().ok()?, w.get(i + 1)?.as_i64().ok()?, num(w.get(i + 2)?)?);
                    if last < first || last - first > 4096 {
                        return None;
                    }
                    out.push(Object::Integer(first));
                    out.push(Object::Array((first..=last).map(|_| Object::Real(width as f32)).collect()));
                    changed = true;
                    i += 3;
                }
            }
        }
        changed.then_some(out)
    };
    for id in direct {
        if let Some(Object::Dictionary(d)) = doc.objects.get_mut(&id)
            && let Ok(Object::Array(w)) = d.get(b"W")
            && let Some(n) = fix(w)
        {
            d.set("W", Object::Array(n));
        }
    }
    for id in indirect {
        if let Some(Object::Array(w)) = doc.objects.get_mut(&id)
            && let Some(n) = fix(w)
        {
            *w = n;
        }
    }
}

/// 내용을 풀면 `cap` 바이트를 넘는 FlateDecode 스트림을 비운다(빈 내용 — 그 쪽·그림은 깨진 것처럼 건너뛴다). 돌려주는 값 = 비운 수.
/// lopdf 0.42 `decompressed_content` 는 상한 없이 끝까지 풀므로(작은 파일 → 수 GB) 쓰기 전에 버리며 세어 본다. lopdf 처럼 zlib 이
/// 처음부터 실패하면 머리 2바이트를 건너뛴 raw deflate 로도 센다. ★ 읽을 때 lopdf 가 바로 푸는 객체 스트림(ObjStm)은 여기 오기 전이라 못 막는다.
fn drop_oversized_streams(doc: &mut pdf_extract::Document, cap: u64) -> usize {
    use std::io::Read;
    fn count(mut r: impl Read, cap: u64) -> (u64, bool) {
        let mut buf = [0u8; 64 * 1024];
        let mut n = 0u64;
        loop {
            match r.read(&mut buf) {
                Ok(0) => return (n, true),
                Ok(k) => {
                    n += k as u64;
                    if n > cap {
                        return (n, true);
                    }
                }
                Err(_) => return (n, false),
            }
        }
    }
    let mut dropped = 0;
    for obj in doc.objects.values_mut() {
        let pdf_extract::Object::Stream(s) = obj else { continue };
        let flate = s.filters().is_ok_and(|f| f.iter().any(|f| *f == b"FlateDecode"));
        if !flate || s.content.is_empty() {
            continue;
        }
        let (mut n, ok) = count(flate2::read::ZlibDecoder::new(s.content.as_slice()), cap);
        if !ok && n == 0 && s.content.len() > 2 {
            n = count(flate2::read::DeflateDecoder::new(&s.content[2..]), cap).0;
        }
        if n > cap {
            s.set_content(Vec::new());
            dropped += 1;
        }
    }
    dropped
}

/// PDF → 마크다운(그림은 뽑지 않음).
pub fn pdf_to_markdown(bytes: &[u8]) -> Result<Doc, DocError> {
    pdf_to_markdown_with_assets(bytes, None, "")
}

/// 읽은 쪽: 글자·괘선·그림.
type PageData = (Vec<Item>, PageGeom, (f64, f64), Vec<Placed>);

/// PDF → 마크다운. `asset_dir` 가 있으면 그림을 그 폴더에 `image<N>.<확장자>` 로 쓰고 `asset_prefix` 로 잇는다(8차 F).
pub fn pdf_to_markdown_with_assets(bytes: &[u8], asset_dir: Option<&std::path::Path>, asset_prefix: &str) -> Result<Doc, DocError> {
    pdf_to_markdown_with_password(bytes, asset_dir, asset_prefix, "")
}

/// [`pdf_to_markdown_with_assets`]와 같되 열기 암호(사용자 암호)를 준다. 빈 글 = 암호 없음. 맞지 않으면 [`DocError::Locked`].
pub fn pdf_to_markdown_with_password(bytes: &[u8], asset_dir: Option<&std::path::Path>, asset_prefix: &str, password: &str) -> Result<Doc, DocError> {
    let bytes = bytes.to_vec();
    let password = password.to_string();
    let want_images = asset_dir.is_some();
    let res = std::panic::catch_unwind(move || -> Result<Vec<PageData>, DocError> {
        // lopdf 0.42 는 읽을 때 암호를 받아 바로 푼다(틀리면 InvalidPassword, 암호 없이 못 풀면 Encrypt 를 남긴 빈 문서)
        let loaded = if password.is_empty() {
            pdf_extract::Document::load_mem(&bytes)
        } else {
            pdf_extract::Document::load_mem_with_options(&bytes, pdf_extract::LoadOptions::with_password(&password))
        };
        let mut doc = match loaded {
            Ok(d) => d,
            Err(pdf_extract::Error::InvalidPassword) => return Err(DocError::Locked),
            Err(e) => return Err(DocError::Open(e.to_string())),
        };
        if doc.is_encrypted() && doc.decrypt(&password).is_err() {
            return Err(DocError::Locked);
        }
        // 압축 폭탄: 풀면 상한을 넘는 Flate 스트림은 비운다(lopdf 는 끝까지 풀어 메모리를 채운다, docs/93)
        drop_oversized_streams(&mut doc, crate::import_limits::MAX_UNPACKED_BYTES);
        normalize_cid_widths(&mut doc);
        // 9차 H: 색 공간 참조 사전 풀기·크레이트가 못 받는 자원 색 공간 → 장치 색 공간, 칠하기·클립 연산 바꾸기(pdf_fix 머리 주석)
        crate::pdf_fix::inline_color_space_dicts(&mut doc);
        crate::pdf_fix::simplify_resource_color_spaces(&mut doc);
        crate::pdf_fix::rewrite_paint_ops(&mut doc);
        let mut c = Collector::default();
        let pages: Vec<(u32, pdf_extract::ObjectId)> = doc.get_pages().into_iter().take(MAX_PAGES as usize).collect();
        let mut imgs: Vec<Vec<Placed>> = Vec::new();
        // 모으는 동안의 메모리 상한: 그림 하나 상한을 넘거나 모은 바이트가 합계 상한의 두 배(로고 빼기 전 여유)를 넘으면 바이트를 비운다 —
        // 빈 그림은 쪽 줄을 만들 때 건너뜀으로 센다(`page_lines`)
        let lim = crate::import_limits::ImageBudget::new().limits();
        let mut held = 0u64;
        for (p, id) in &pages {
            let before = c.pages.len();
            // 쪽 하나가 깨져도(오류·크레이트 panic — 예: Lab 색 공간 `expect`) 나머지는 읽는다(8차 F: 쪽마다 catch_unwind)
            let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pdf_extract::output_doc_page(&doc, &mut c, *p).is_ok())).unwrap_or(false);
            if !ok && c.in_page {
                c.end_page().ok();
            }
            if c.pages.len() > before {
                let area = c.areas.last().copied().unwrap_or(0.0);
                // 그림 한 쪽이 깨져도(panic) 글은 살린다
                let mut one = if want_images { std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pdf_geom::page_images(&doc, *id, area))).unwrap_or_default() } else { Vec::new() };
                for i in &mut one {
                    let n = i.bytes.len() as u64;
                    if n > lim.image_bytes || held + n > lim.total_bytes.saturating_mul(2) {
                        i.bytes = Vec::new();
                    } else {
                        held += n;
                    }
                }
                imgs.push(one);
            }
        }
        // 같은 그림이 세 쪽 넘게 = 로고·꾸밈(쪽 머리처럼 뺀다)
        let mut seen: HashMap<(u32, u16), usize> = HashMap::new();
        for p in &imgs {
            let ids: HashSet<(u32, u16)> = p.iter().map(|i| i.id).filter(|id| *id != (0, 0)).collect();
            for id in ids {
                *seen.entry(id).or_default() += 1;
            }
        }
        for p in &mut imgs {
            p.retain(|i| seen.get(&i.id).is_none_or(|n| *n <= 3));
        }
        let geoms = std::mem::take(&mut c.geoms);
        let dims = std::mem::take(&mut c.dims);
        Ok(c.pages.into_iter().zip(geoms).zip(dims).zip(imgs).map(|(((a, b), d), c)| (a, b, d, c)).collect())
    });
    let pages = match res {
        Ok(r) => r?,
        Err(_) => return Err(DocError::Open("PDF 해석 실패".into())),
    };
    let mut freq = HashMap::new();
    let mut ctx = DocCtx { prefix: asset_dir.map(|_| asset_prefix.to_string()), budget: crate::import_limits::ImageBudget::new(), ..Default::default() };
    let mut lines: Vec<Vec<Line>> = Vec::with_capacity(pages.len());
    for (n, (items, geom, dims, imgs)) in pages.into_iter().enumerate() {
        ctx.page = n;
        lines.push(page_lines(items, &geom, dims, imgs, &mut freq, &mut ctx));
    }
    if lines.iter().all(Vec::is_empty) {
        return Err(DocError::NoText);
    }
    strip_running(&mut lines);
    let median = median_size(&freq);
    let mut lex = WrapLexicon::default();
    let mut blocks: Vec<Block> = Vec::new();
    for page in &lines {
        // 넓은 줄(글자 크기 12배 이상) 사이 기준선 간격도 모은다 — 줄 둘뿐인 묶음의 꺾임 판정 근거(kordoc 4.24.15)
        let mut prev: Option<(f64, f64)> = None;
        for l in page {
            lex.add_line(&l.text);
            let wide = l.raw.is_none() && l.size > 0.0 && l.right - l.left >= 12.0 * l.size;
            if wide && let Some((py, pfs)) = prev
                && (pfs - l.size).abs() <= 0.15 * l.size
            {
                lex.add_pitch(l.size, py - l.y);
            }
            prev = wide.then_some((l.y, l.size));
        }
        let pb = page_blocks(page, &lex);
        for b in pb {
            // 쪽 사이 표 잇기(9차 H)
            if b.page_start
                && let Some(prev) = blocks.last_mut()
                && let (Some(pt), Some(ct)) = (&prev.table, &b.table)
                && let Some(joined) = join_tables(pt, ct)
            {
                prev.text = table_md(&joined.rows);
                prev.table = Some(joined);
                continue;
            }
            // 쪽 넘김 잇기: 앞 쪽 끝 블록이 찬 줄로 끝났고, 이 쪽 첫 블록이 같은 크기·새 항목 아님
            if b.page_start
                && let Some(prev) = blocks.last_mut()
                && prev.open_end
                && (prev.size - b.size).abs() <= 0.15 * prev.size
                && !starts_new_item(&prev.text, &b.text)
                && !b.text.contains('\t')
                && !b.raw
                && !prev.raw
            {
                let tail = prev.text.rsplit('\n').next().unwrap_or("").to_string();
                let j = wrap_joiner(&tail, &b.text, Some(&lex));
                prev.text.push_str(j);
                prev.text.push_str(&b.text);
                prev.open_end = b.open_end;
                continue;
            }
            blocks.push(b);
        }
    }
    let markdown = render(&blocks, median).replace(NOTE_OPEN, "[^").replace(NOTE_CLOSE, "]");
    let images = ctx.files.len();
    if let Some(dir) = asset_dir
        && images > 0
    {
        std::fs::create_dir_all(dir).map_err(|e| DocError::Open(e.to_string()))?;
        for (name, bytes) in &ctx.files {
            std::fs::write(dir.join(name), bytes).map_err(|e| DocError::Open(e.to_string()))?;
        }
    }
    Ok(Doc { markdown, images, skipped_images: ctx.budget.skipped() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particle_and_word_rules() {
        assert_eq!(wrap_joiner("공공기관의 정보", "는 공개한다", None), "");
        assert_eq!(wrap_joiner("자료를", "공개한다", None), " ");
        assert_eq!(wrap_joiner("자체", "적으로 처리", None), "");
        assert_eq!(wrap_joiner("위원 2", "명을 둔다", None), "");
        assert_eq!(wrap_joiner("hello", "world", None), " ");
    }

    /// kordoc 4.21.31 → 4.24.52 줄 꺾임 규칙(PORTING 17차): 새 조사·어미, 수 가운데 꺾임, 괄호 안 수는 항목 아님.
    #[test]
    fn upstream_4_24_wrap_rules() {
        // 4.24.34 겹조사·어미("까지의"·"졌으며"·"는데")
        assert_eq!(wrap_joiner("2030년", "까지의 계획", None), "");
        assert_eq!(wrap_joiner("크게 늘어", "졌으며 앞으로", None), "");
        assert_eq!(wrap_joiner("검토했으나 그", "는데 다시", None), "");
        // 4.24.35 천 단위 묶음이 모자란 "1,2⏎96억" · 괄호 안 소수 "(23.⏎7개월)" · 날짜 "(4.1⏎6.~5.16.)"
        assert_eq!(wrap_joiner("총 1,2", "96억 원", None), "");
        assert_eq!(wrap_joiner("총 1,23", "4억 원", None), "");
        assert_eq!(wrap_joiner("총 1,2", "9억 원", None), " ");
        assert_eq!(wrap_joiner("평균 (23.", "7개월)", None), "");
        assert_eq!(wrap_joiner("공모전’(4.1", "6.~5.16.)", None), "");
        assert_eq!(wrap_joiner("기간 (4.", "2.", None), " ");
        assert!(!starts_new_item("공모전’(4.1", "6.~5.16.) 접수"));
        assert!(starts_new_item("공모전 접수", "6. 심사"));
        // 4.24.36 네 자리 연도 "20⏎25년까지"
        assert_eq!(wrap_joiner("오는 20", "25년까지 추진", None), "");
        assert_eq!(wrap_joiner("오는 202", "5년까지 추진", None), "");
        assert_eq!(wrap_joiner("오는 120", "25년까지 추진", None), " ");
    }

    /// kordoc 4.24.15 본문 줄 간격(`bodyPitch`)·4.24.31 문장 끝 + 다단계 번호.
    #[test]
    fn upstream_4_24_body_pitch_and_clause_numbers() {
        let line = |t: &str, y: f64| Line { text: t.into(), left: 0.0, right: 300.0, y, size: 10.0, seg: 0, raw: None, table: None };
        // 줄 둘뿐인 묶음, 간격 25pt(2.5em) — 견줄 다른 쌍이 없으면 2em 을 넘어 끊었다
        let pair = [line("두 줄뿐인 넓은 줄 간격 본문의 첫 줄로 오른끝까지 꽉 찬 줄입니다 이어지는", 100.0), line("둘째 줄", 75.0)];
        let mut lex = WrapLexicon::default();
        assert_eq!(body_line_joins(&pair, &lex), vec!["\n"]);
        for p in [25.0, 25.5, 24.5, 25.0, 25.0] {
            lex.add_pitch(10.0, p);
        }
        assert_eq!(lex.body_pitch(10.0), Some(25.0));
        assert_eq!(lex.body_pitch(20.0), None);
        assert_ne!(body_line_joins(&pair, &lex), vec!["\n"]);
        // 문장이 끝난 찬 줄 뒤 "7.3.4 명명법" 은 새 조항
        let clause = [line("이 표준은 다른 규격을 참조할 수 있다.", 100.0), line("7.3.4 명명법", 88.0), line("다음 줄", 76.0)];
        assert_eq!(body_line_joins(&clause, &WrapLexicon::default())[0], "\n");
    }

    /// kordoc 4.24.10 한글 줄의 한자 약칭 뒤 공백은 진짜 공백 · 0.35em 자동 간격.
    #[test]
    fn upstream_4_24_cjk_autospace() {
        let it = |t: &str, x: f64, w: f64| Item { text: t.into(), x, y: 0.0, w, size: 10.0, space_before: false };
        // 한자 + 라틴, 틈 3.2pt(0.32em) — 예전 0.3em 문턱에서는 띄웠다
        let mut a = vec![it("第", 0.0, 10.0), it("3者", 13.2, 15.0)];
        assert_eq!(merge_line(&mut a), "第3者");
        // 한글이 있는 줄은 자동 간격으로 보지 않는다
        let mut b = vec![it("中", 0.0, 10.0), it("H형강", 13.2, 30.0)];
        assert_eq!(merge_line(&mut b), "中 H형강");
    }

    #[test]
    fn lexicon_evidence_joins() {
        let mut lex = WrapLexicon::default();
        lex.add_line("이번 공상공무원 지원 계획을 알린다");
        // "공상공무" ⏎ "원" — 문서 안 한 어절 "공상공무원"
        assert_eq!(wrap_joiner("관련 공상공무", "원 지원", Some(&lex)), "");
    }

    #[test]
    fn even_spacing_and_new_items() {
        assert_eq!(collapse_even_spacing("홍 보 담 당 관"), "홍보담당관");
        assert_eq!(collapse_even_spacing("중동 사태 대응"), "중동 사태 대응");
        assert_eq!(collapse_even_spacing("년 월 일"), "년 월 일");
        assert!(starts_new_item("앞", "□ 개요"));
        assert!(starts_new_item("앞", "1. 목적"));
        assert!(!starts_new_item("하였", "다. 그리고"));
    }

    #[test]
    fn page_numbers_and_running_heads() {
        let l = |t: &str| Line { text: t.into(), left: 0.0, right: 100.0, y: 0.0, size: 10.0, seg: 0, raw: None, table: None };
        let mut pages: Vec<Vec<Line>> =
            (1..=4).map(|n| vec![l("행정안전부 보도자료"), l(&format!("본문 {n}")), l(&format!("- {n} -"))]).collect();
        strip_running(&mut pages);
        assert!(pages.iter().all(|p| p.len() == 1 && p[0].text.starts_with("본문")));
    }

    #[test]
    fn line_merge_spaces_and_tabs() {
        let it = |t: &str, x: f64, w: f64, sp: bool| Item { text: t.into(), x, y: 100.0, w, size: 10.0, space_before: sp };
        let mut items = vec![it("가나", 0.0, 20.0, false), it("다라", 22.0, 20.0, false), it("마", 43.0, 10.0, true), it("값", 120.0, 10.0, false)];
        assert_eq!(merge_line(&mut items), "가나 다라 마\t값");
    }

    /// docs/93: 풀면 상한을 넘는 Flate 스트림(압축 폭탄)은 비우고, 작은 스트림은 그대로.
    #[test]
    fn oversized_flate_streams_are_dropped() {
        use std::io::Write as _;
        use pdf_extract::{Dictionary, Document, Object, Stream};
        let z = |n: usize| {
            let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
            e.write_all(&vec![b'0'; n]).unwrap();
            e.finish().unwrap()
        };
        let mut doc = Document::with_version("1.5");
        let mut d = Dictionary::new();
        d.set("Filter", Object::Name(b"FlateDecode".to_vec()));
        let bomb = doc.add_object(Stream::new(d.clone(), z(5_000_000)));
        let small = doc.add_object(Stream::new(d, z(1_000)));
        let plain = doc.add_object(Stream::new(Dictionary::new(), vec![b'x'; 10]));
        assert_eq!(drop_oversized_streams(&mut doc, 1_000_000), 1);
        let content = |id| doc.get_object(id).unwrap().as_stream().unwrap().content.len();
        assert_eq!(content(bomb), 0);
        assert!(content(small) > 0);
        assert_eq!(content(plain), 10);
        assert_eq!(doc.get_object(small).unwrap().as_stream().unwrap().decompressed_content().unwrap().len(), 1_000);
    }

    /// 10차: 열기 암호 PDF(RC4 128, lopdf 로 짓고 잠금) — 암호 없이·틀린 암호는 `Locked`, 맞는 암호면 글을 읽는다.
    #[test]
    fn password_pdf_needs_the_open_password() {
        use pdf_extract::{Dictionary, Document, EncryptionState, EncryptionVersion, Object, Permissions, Stream, StringFormat};
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let mut font = Dictionary::new();
        font.set("Type", Object::Name(b"Font".to_vec()));
        font.set("Subtype", Object::Name(b"Type1".to_vec()));
        font.set("BaseFont", Object::Name(b"Helvetica".to_vec()));
        font.set("Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
        let font_id = doc.add_object(font);
        let mut fonts = Dictionary::new();
        fonts.set("F1", Object::Reference(font_id));
        let mut res = Dictionary::new();
        res.set("Font", Object::Dictionary(fonts));
        let content = b"BT /F1 12 Tf 72 700 Td (Secret document body for the password test) Tj ET".to_vec();
        let content_id = doc.add_object(Stream::new(Dictionary::new(), content));
        let mut page = Dictionary::new();
        page.set("Type", Object::Name(b"Page".to_vec()));
        page.set("Parent", Object::Reference(pages_id));
        page.set("Contents", Object::Reference(content_id));
        page.set("Resources", Object::Dictionary(res));
        page.set("MediaBox", Object::Array(vec![0.into(), 0.into(), 595.into(), 842.into()]));
        let page_id = doc.add_object(page);
        let mut pages = Dictionary::new();
        pages.set("Type", Object::Name(b"Pages".to_vec()));
        pages.set("Kids", Object::Array(vec![Object::Reference(page_id)]));
        pages.set("Count", Object::Integer(1));
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let mut catalog = Dictionary::new();
        catalog.set("Type", Object::Name(b"Catalog".to_vec()));
        catalog.set("Pages", Object::Reference(pages_id));
        let catalog_id = doc.add_object(catalog);
        doc.trailer.set("Root", Object::Reference(catalog_id));
        let id = Object::String(b"0123456789abcdef".to_vec(), StringFormat::Hexadecimal);
        doc.trailer.set("ID", Object::Array(vec![id.clone(), id]));
        let mut plain = Vec::new();
        doc.clone().save_to(&mut plain).unwrap();
        assert!(pdf_to_markdown(&plain).unwrap().markdown.contains("Secret document body"));
        let state = EncryptionState::try_from(EncryptionVersion::V2 { document: &doc, owner_password: "owner", user_password: "1234", key_length: 128, permissions: Permissions::all() }).unwrap();
        doc.encrypt(&state).unwrap();
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        assert!(!bytes.windows(6).any(|w| w == b"Secret"), "본문이 암호화되지 않았다");
        assert_eq!(pdf_to_markdown(&bytes).map(|_| ()), Err(DocError::Locked));
        assert_eq!(pdf_to_markdown_with_password(&bytes, None, "", "9999").map(|_| ()), Err(DocError::Locked));
        let m = pdf_to_markdown_with_password(&bytes, None, "", "1234").unwrap().markdown;
        assert!(m.contains("Secret document body for the password test"), "{m}");
    }

    /// 이 크레이트의 PDF 내보내기(krilla, CID 글꼴 + ToUnicode)로 지은 한글 PDF 를 다시 읽는다 — 시스템에 한글 글꼴이 없으면 건너뜀.
    #[test]
    fn korean_round_trip_through_own_pdf_export() {
        let Some(fonts) = crate::pdf::FontSet::system() else { return };
        let body = "공공기관은 국민의 알 권리를 보장하기 위하여 보유하고 있는 정보를 적극적으로 공개하여야 하며, 정보의 공개 여부를 결정할 때에는 공익과 사익을 함께 고려하여야 한다. ".repeat(3);
        let md = format!("# 정보 공개 안내\n\n{body}\n\n- 첫째 항목\n- 둘째 항목\n");
        let opts = crate::pdf::PdfOptions { page_numbers: true, ..Default::default() };
        let pdf = crate::pdf::render(&md, &opts, &fonts).unwrap();
        if let Some(p) = std::env::var_os("LUMI_PDF_DUMP") {
            std::fs::write(p, &pdf.bytes).unwrap();
        }
        let doc = pdf_to_markdown(&pdf.bytes).unwrap();
        let m = doc.markdown;
        assert!(m.starts_with("# 정보 공개 안내\n"), "{m}");
        assert!(m.contains("공공기관은 국민의 알 권리를 보장하기 위하여"), "{m}");
        // 꺾인 줄이 한 문단으로 이어진다(문단 안 줄 끝 두 칸이 없다)
        let para = m.split("\n\n").find(|p| p.starts_with("공공기관은")).unwrap();
        assert!(!para.contains('\n'), "{para}");
        assert!(para.contains("함께 고려하여야 한다."), "{para}");
        assert!(m.contains("- 첫째 항목") || m.contains("첫째 항목"), "{m}");
        // 쪽 번호 「1 / 1」은 지워진다
        assert!(!m.contains("1 / 1"), "{m}");
    }

    /// 그림 상한(2026-11-13): 이 크레이트의 PDF 내보내기로 그림 4장 PDF 를 짓고, 개수 상한 2 로 들여오면 2장만 풀고 2장은 건너뜀으로 센다.
    /// 기본 상한이면 4장 모두(정상 문서 무영향). 시스템에 글꼴이 없으면 건너뜀.
    #[test]
    fn pictures_over_the_limits_are_skipped_and_counted() {
        use crate::import_limits::{Limits, with_test_limits};
        let Some(fonts) = crate::pdf::FontSet::system() else { return };
        let dir = tempfile::tempdir().unwrap();
        let mut md = String::new();
        for (i, rgb) in [[200u8, 30, 30], [30, 200, 30], [30, 30, 200], [200, 200, 30]].iter().enumerate() {
            let mut buf = Vec::new();
            {
                let mut enc = png::Encoder::new(&mut buf, 64, 64);
                enc.set_color(png::ColorType::Rgb);
                enc.set_depth(png::BitDepth::Eight);
                let mut w = enc.write_header().unwrap();
                w.write_image_data(&rgb.repeat(64 * 64)).unwrap();
            }
            std::fs::write(dir.path().join(format!("p{i}.png")), &buf).unwrap();
            md.push_str(&format!("그림 {i} 앞 문단입니다.\n\n![](p{i}.png)\n\n"));
        }
        let opts = crate::pdf::PdfOptions { doc_dir: Some(dir.path().to_path_buf()), ..Default::default() };
        let pdf = crate::pdf::render(&md, &opts, &fonts).unwrap();
        let out = tempfile::tempdir().unwrap();
        let all = pdf_to_markdown_with_assets(&pdf.bytes, Some(out.path()), "x.assets/").unwrap();
        assert_eq!((all.images, all.skipped_images), (4, 0), "{}", all.markdown);
        let out = tempfile::tempdir().unwrap();
        let limits = Limits { count: 2, image_bytes: 10 << 20, total_bytes: 100 << 20 };
        let got = with_test_limits(limits, || pdf_to_markdown_with_assets(&pdf.bytes, Some(out.path()), "x.assets/")).unwrap();
        assert_eq!((got.images, got.skipped_images), (2, 2), "{}", got.markdown);
        assert_eq!(got.markdown.matches("![](x.assets/").count(), 2, "{}", got.markdown);
        assert!(got.markdown.contains("그림 3 앞 문단"), "글은 남는다: {}", got.markdown);
        assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 2);
    }

    /// 손 확인용: `LUMI_PDF_FILE=<경로> cargo test -p md-studio-export --lib pdf_probe -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn pdf_probe() {
        let Some(p) = std::env::var_os("LUMI_PDF_FILE") else { return };
        let t = std::time::Instant::now();
        let r = pdf_to_markdown(&std::fs::read(p).unwrap());
        match r {
            Ok(d) => println!("{}\n--- {} 자, {:?}", d.markdown.chars().take(6000).collect::<String>(), d.markdown.chars().count(), t.elapsed()),
            Err(e) => println!("ERR {e:?}"),
        }
    }

    fn item(t: &str, x: f64, y: f64, size: f64) -> Item {
        Item { text: t.into(), x, y, w: t.chars().count() as f64 * size, size, space_before: false }
    }

    use crate::pdf_geom::Seg;

    fn render_page(items: Vec<Item>, segs: &[Seg]) -> String {
        let mut freq = HashMap::new();
        let mut ctx = DocCtx::default();
        let geom = PageGeom { segs: segs.to_vec(), seg_thin: vec![false; segs.len()], ..Default::default() };
        let lines = page_lines(items, &geom, (595.0, 842.0), Vec::new(), &mut freq, &mut ctx);
        let lex = WrapLexicon::default();
        render(&page_blocks(&lines, &lex), median_size(&freq)).replace(NOTE_OPEN, "[^").replace(NOTE_CLOSE, "]")
    }

    /// 8차 F: 괘선 격자 안 글은 칸으로, 병합 칸은 왼쪽 위 칸에 — 흐름 글과 섞이지 않는다.
    #[test]
    fn ruled_grid_becomes_table() {
        let h = |y: f64| Seg { horiz: true, pos: y, a: 50.0, b: 350.0 };
        let v = |x: f64, a: f64| Seg { horiz: false, pos: x, a, b: 500.0 };
        // 3열 × 3행, 마지막 행 앞 두 칸은 세로선이 없어 병합
        let segs = vec![h(500.0), h(480.0), h(460.0), h(440.0), v(50.0, 440.0), v(150.0, 460.0), v(250.0, 440.0), v(350.0, 440.0)];
        let items = vec![
            item("앞 문단", 50.0, 600.0, 10.0),
            item("이름", 60.0, 485.0, 10.0),
            item("값", 160.0, 485.0, 10.0),
            item("비고", 260.0, 485.0, 10.0),
            item("가", 60.0, 465.0, 10.0),
            item("1", 160.0, 465.0, 10.0),
            item("메모", 260.0, 465.0, 10.0),
            item("합친 칸", 90.0, 445.0, 10.0),
            item("끝", 260.0, 445.0, 10.0),
            item("뒤 문단", 50.0, 400.0, 10.0),
        ];
        let md = render_page(items, &segs);
        assert_eq!(md, "앞 문단\n\n| 이름 | 값 | 비고 |\n| --- | --- | --- |\n| 가 | 1 | 메모 |\n| 합친 칸 |  | 끝 |\n\n뒤 문단\n", "{md}");
    }

    /// 9차 H: 테두리 없는 칸 클립(한컴 `W n`)도 표 — 병합 칸은 왼쪽 위.
    #[test]
    fn clip_cells_become_table() {
        use crate::pdf_geom::ClipRect;
        let r = |x1: f64, y1: f64, x2: f64, y2: f64| ClipRect { x1, y1, x2, y2 };
        let geom = PageGeom { clips: vec![r(50.0, 480.0, 250.0, 500.0), r(250.0, 480.0, 350.0, 500.0), r(50.0, 460.0, 150.0, 480.0), r(150.0, 460.0, 250.0, 480.0), r(250.0, 460.0, 350.0, 480.0)], ..Default::default() };
        let items = vec![item("앞 문단", 50.0, 600.0, 10.0), item("제목 칸", 60.0, 485.0, 10.0), item("비고", 260.0, 485.0, 10.0), item("가", 60.0, 465.0, 10.0), item("1", 160.0, 465.0, 10.0), item("메모", 260.0, 465.0, 10.0)];
        let mut freq = HashMap::new();
        let mut ctx = DocCtx::default();
        let lines = page_lines(items, &geom, (595.0, 842.0), Vec::new(), &mut freq, &mut ctx);
        let md = render(&page_blocks(&lines, &WrapLexicon::default()), median_size(&freq));
        assert_eq!(md, "앞 문단\n\n| 제목 칸 |  | 비고 |\n| --- | --- | --- |\n| 가 | 1 | 메모 |\n", "{md}");
    }

    /// 9차 H: 쪽 위·아래 표 덩어리 표지 줄은 되풀이 머리·꼬리로 지우지 않는다(표지 글이 번호만 달라 같은 키였다).
    #[test]
    fn table_marks_are_not_running_heads() {
        let line = |t: &str, raw: Option<&str>| Line { text: t.into(), left: 0.0, right: 100.0, y: 0.0, size: 10.0, seg: 0, raw: raw.map(String::from), table: None };
        const W: [&str; 4] = ["사과", "배", "감", "귤"];
        let mut pages: Vec<Vec<Line>> = (0..4)
            .map(|k| vec![line(&format!("{RAW_MARK}{k}"), Some("| a |")), line(&format!("{} 가", W[k]), None), line(&format!("{} 나", W[k]), None), line(&format!("{} 다", W[k]), None), line("머리", None)])
            .collect();
        strip_running(&mut pages);
        assert!(pages.iter().all(|p| p[0].raw.is_some()), "표 덩어리는 남는다");
        assert!(pages.iter().all(|p| p.len() == 4), "되풀이 꼬리 「머리」는 지운다");
    }

    /// 9차 H: 쪽 사이 표 잇기 — 쪽 끝 띠·첫머리 띠, 열 경계 같음(옮김 허용), 되풀이 머리 행 뺌. 열이 다르거나 쪽 가운데면 잇지 않는다.
    #[test]
    fn tables_join_across_pages() {
        let s = |v: &[&str]| v.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        let prev = TableMeta { rows: vec![s(&["구분", "값"]), s(&["가", "1"])], cols_x: Some(vec![50.0, 150.0, 300.0]), x1: 50.0, x2: 300.0, top: 400.0, bottom: 60.0, page_h: 800.0 };
        let cur = TableMeta { rows: vec![s(&["구분", "값"]), s(&["나", "2"])], cols_x: Some(vec![62.0, 162.0, 312.0]), x1: 62.0, x2: 312.0, top: 760.0, bottom: 600.0, page_h: 800.0 };
        let j = join_tables(&prev, &cur).expect("이음");
        assert_eq!(j.rows, vec![s(&["구분", "값"]), s(&["가", "1"]), s(&["나", "2"])]);
        assert_eq!(j.bottom, 600.0);
        // 앞 표가 쪽 가운데서 끝남
        assert!(join_tables(&TableMeta { bottom: 300.0, ..prev.clone() }, &cur).is_none());
        // 열 경계가 다름
        assert!(join_tables(&prev, &TableMeta { cols_x: Some(vec![62.0, 220.0, 312.0]), ..cur.clone() }).is_none());
    }

    /// 8차 F: 쪽 아래 작은 글 띠 + 본문 위첨자 번호 → 각주 참조·정의.
    #[test]
    fn bottom_band_becomes_footnotes() {
        let mut items = vec![
            item("첫째 줄 본문입니다", 50.0, 700.0, 10.0),
            item("둘째 줄 근거", 50.0, 680.0, 10.0),
            item("1", 112.0, 684.0, 6.0),
            item("셋째 줄 본문", 50.0, 660.0, 10.0),
            item("넷째 줄 본문", 50.0, 640.0, 10.0),
        ];
        items.push(item("1 출처 문헌, 2023.", 50.0, 100.0, 7.0));
        let md = render_page(items, &[]);
        assert!(md.contains("둘째 줄 근거[^1]"), "{md}");
        assert!(md.trim_end().ends_with("[^1]: 출처 문헌, 2023."), "{md}");
        // 짝 위첨자가 없으면 각주로 떼지 않는다
        let plain = render_page(
            vec![item("가 본문", 50.0, 700.0, 10.0), item("나 본문", 50.0, 680.0, 10.0), item("다 본문", 50.0, 660.0, 10.0), item("2 작은 글", 50.0, 100.0, 7.0)],
            &[],
        );
        assert!(!plain.contains("[^"), "{plain}");
    }

    #[test]
    fn garbage_is_open_error() {
        assert!(matches!(pdf_to_markdown(b"%PDF-1.7\nnot really"), Err(DocError::Open(_))));
    }
}
