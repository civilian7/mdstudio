// lumiStudio: 수정함 (2026-12-09) — 한글 어절 단위 줄바꿈: 정확·표 끊기가 어절 안 줄바꿈 기회를 뺀다(`lumi_eojeol.rs`)
// lumiStudio: 수정함 (2026-10-26) — 시험용 LastLayout 에 코드 렌즈 칸(`line_tops`·`lens_rows`, 시험만)
// lumiStudio: 수정함 (2026-11-04, MDStudio 8차 E) — 줄 글자 배율(`row_scale`): 행 높이 = 줄 높이 × 배율(row_heights.rs)
// lumiStudio: 수정함 (2026-11-04, MDStudio 9차 H) — 배율 줄 소프트 줄 바꿈: 그 줄은 너비 ÷ 배율로 끊는다(`line_scales`, row_heights.rs)
// lumiStudio: 수정함 (2026-11-06) — 32 KiB 넘는 덩어리를 다시 감을 때도 글자 폭 표 길(`use_width_table`)
// lumiStudio: 수정함 (2026-11-19) — 이어지는 행 들여쓰기에 앱이 정한 줄별 들여쓰기(`hang_indents`·`set_hang_indents`)와 줄 앞 탭도(`indent_prefix`·`element_line_indent`): 세 끊기 길 모두 같은 규칙
// lumiStudio: 수정함 (2026-11-19) — 줄 배율 0(`NO_WRAP_SCALE`, 늘 덮은 블록 줄)은 끊지 않음
// lumiStudio: 수정함 (2026-11-19) — 탭 하나 = 다음 탭 위치까지 폭(`tab_size`·`set_tab_size`, tab_stops.rs): 끊기 세 길 모두 같은 탭 폭
// lumiStudio: 수정함 (2026-11-19) — 이모지 표현 자소(VS16·ZWJ·키캡)는 이모지 글꼴로 잰 폭의 요소(emoji_runs.rs, 그리기와 같은 규칙)
// lumiStudio: 수정함 (2026-11-18) — 평면 모드 조건을 줄 바꿈 꺼짐 하나로, 가장 긴 줄 갱신(다시 훑기 줄임·같은 길이는 앞 줄), 어림 끊기 넓은 글자 두 칸
use super::inline_line::InputLine;
use gpui::Half;
use std::borrow::Cow;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    App, Font, LineFragment, Pixels, Point, ShapedLine, Size, TextAlign, Window, point, px, size,
};
use ropey::Rope;
use smallvec::SmallVec;
use sum_tree::{Bias, Dimensions, SumTree};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::input::{
    Point as TreeSitterPoint, RopeExt,
    layout::{LastLayout, WhitespaceIndicators},
};

/// Controls how soft-wrapped continuation lines are indented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WrappingIndent {
    /// Continuation lines start flush-left at the full editor width.
    None,
    /// Continuation lines keep the same indentation as the first line.
    #[default]
    Same,
}

/// Choose Unicode line-break opportunities using the same shaped widths as
/// painting. Oversized words fall back to complete graphemes, never UTF-8 bytes.
fn measured_wrap_boundaries(
    text: &str,
    width: Pixels,
    wrapping_indent: WrappingIndent,
    hang: usize,
    mut measure: impl FnMut(&str) -> Pixels,
) -> Vec<gpui::Boundary> {
    measured_wrap_boundaries_by(text, width, wrapping_indent, hang, |r| measure(&text[r]))
}

/// lumiStudio (2026-11-19): [`measured_wrap_boundaries`] 의 바이트 범위로 재는 판 — 탭 폭이 줄 처음부터의 자리로 정해지므로
/// (tab_stops.rs) 잘라 낸 글만으로는 잴 수 없다.
fn measured_wrap_boundaries_by(
    text: &str,
    width: Pixels,
    wrapping_indent: WrappingIndent,
    hang: usize,
    mut measure: impl FnMut(Range<usize>) -> Pixels,
) -> Vec<gpui::Boundary> {
    let (indent_chars, indent) = indent_prefix(text, wrapping_indent, hang);
    let indent_width = measure(0..indent);
    let ends: Vec<usize> = text
        .grapheme_indices(true)
        .map(|(ix, grapheme)| ix + grapheme.len())
        .collect();
    let opportunities: Vec<usize> = unicode_linebreak::linebreaks(text)
        .map(|(ix, _)| ix)
        .filter(|ix| ends.binary_search(ix).is_ok())
        // lumiStudio (2026-12-09): 한글은 어절 단위(lumi_eojeol.rs)
        .filter(|&ix| super::lumi_eojeol::keeps_eojeol(text, ix))
        .collect();
    let mut result = Vec::new();
    let mut first = 0;
    let mut start = 0;
    while first < ends.len() {
        let available = if start == 0 {
            width
        } else {
            width - indent_width
        };
        // Find the fitting prefix locally. Exponential probing avoids shaping
        // the entire remaining logical line for every visual row of a long paste.
        let remaining = ends.len() - first;
        let mut low = 0;
        let mut high = 1;
        while measure(start..ends[first + high - 1]) <= available {
            low = high;
            if high == remaining {
                break;
            }
            high = (high * 2).min(remaining);
        }
        while low + 1 < high {
            let mid = (low + high) / 2;
            if measure(start..ends[first + mid - 1]) <= available {
                low = mid;
            } else {
                high = mid;
            }
        }
        // An indivisible grapheme wider than the viewport still consumes a row.
        let fitting_end = ends[first + low.max(1) - 1];
        if fitting_end == text.len() {
            break;
        }
        let candidate = opportunities.partition_point(|&ix| ix <= fitting_end);
        let end = candidate
            .checked_sub(1)
            .map(|ix| opportunities[ix])
            .filter(|&ix| ix > start && (start != 0 || ix > indent))
            .unwrap_or(fitting_end);
        result.push(gpui::Boundary {
            ix: end,
            next_indent: indent_chars as u32,
        });
        first = ends.partition_point(|&ix| ix <= end);
        start = end;
    }
    result
}

/// lumiStudio (2026-11-19): 이어지는 행 들여쓰기로 볼 줄 앞부분 — (글자 수, 바이트 수). 줄 앞 공백·탭, 그리고 앱이 이 줄에 정한
/// 들여쓰기 바이트 수 `hang`(예: MDStudio 실시간 미리보기의 목록 표지·인용 `>`·정의 `: ` 까지, [`TextWrapper::set_hang_indents`]) 중
/// 긴 쪽이며 `MAX_INDENT` 글자까지. [`WrappingIndent::None`] 이면 (0, 0). `hang` 이 0 이면 공백·탭만이다.
fn indent_prefix(text: &str, wrapping_indent: WrappingIndent, hang: usize) -> (usize, usize) {
    if wrapping_indent != WrappingIndent::Same {
        return (0, 0);
    }
    let blank = text.bytes().take_while(|&b| b == b' ' || b == b'\t').count();
    let mut target = blank.max(hang.min(text.len()));
    while !text.is_char_boundary(target) {
        target -= 1;
    }
    let (mut chars, mut bytes) = (0usize, 0usize);
    for c in text[..target].chars() {
        if chars >= gpui::LineWrapper::MAX_INDENT as usize {
            break;
        }
        chars += 1;
        bytes += c.len_utf8();
    }
    (chars, bytes)
}

/// lumiStudio (2026-11-19): 인라인 요소(감춘 표기·덧그림 칸)가 든 줄의 들여쓰기 — gpui 줄 나눔기는 앞 공백만 들여쓰기로 보므로,
/// 앞부분([`indent_prefix`])이 공백보다 길면(탭·앱이 정한 `hang`) (들여쓰기 글자 수, 공백 몇 칸 폭을 더 비울지)를 돌려준다. 앞부분 끝에
/// 걸친 요소는 그 요소 앞에서 자른다. 폭 = 요소 폭 + 글자 폭(`measure`), 칸 = 공백 폭으로 올림. 앞부분이 공백뿐이면 `None`(예전 길).
fn element_line_indent(
    text: &str,
    elements: &[(Range<usize>, Pixels)],
    wrapping_indent: WrappingIndent,
    hang: usize,
    mut measure: impl FnMut(&str) -> Pixels,
) -> Option<(u32, u32)> {
    let (_, mut bytes) = indent_prefix(text, wrapping_indent, hang);
    for (r, _) in elements {
        if r.start < bytes && r.end > bytes {
            bytes = r.start;
        }
    }
    let spaces = text.bytes().take_while(|&b| b == b' ').count();
    if bytes <= spaces {
        return None;
    }
    let mut width = px(0.);
    let mut at = 0;
    for (r, w) in elements.iter().filter(|(r, _)| r.end <= bytes) {
        if at < r.start {
            width += measure(&text[at..r.start]);
        }
        width += *w;
        at = r.end;
    }
    if at < bytes {
        width += measure(&text[at..bytes]);
    }
    let space = f32::from(measure(" ")).max(1.0);
    let columns = (f32::from(width) / space - 0.01).ceil().max(0.0) as u32;
    Some((text[..bytes].chars().count() as u32, columns.saturating_sub(spaces as u32)))
}

/// lumiStudio: 글자 하나의 폭 표(큰 문서 줄 끊기용). 기본 다국어 평면은 배열, 그 밖은 해시.
pub(crate) struct CharWidths {
    bmp: Vec<f32>,
    other: std::collections::HashMap<char, f32>,
}

impl Default for CharWidths {
    fn default() -> Self {
        Self { bmp: vec![-1.0; 0x1_0000], other: Default::default() }
    }
}

impl CharWidths {
    #[inline]
    fn get_or_measure(&mut self, c: char, measure: impl FnOnce(&str) -> f32) -> f32 {
        let code = c as usize;
        let known = if code < self.bmp.len() { Some(self.bmp[code]).filter(|w| *w >= 0.0) } else { self.other.get(&c).copied() };
        if let Some(w) = known {
            return w;
        }
        let mut buf = [0u8; 4];
        let w = measure(c.encode_utf8(&mut buf));
        if code < self.bmp.len() {
            self.bmp[code] = w;
        } else {
            self.other.insert(c, w);
        }
        w
    }
}

/// lumiStudio (2026-11-06): 글자 폭 표로 줄을 끊을지 — 글 전체가 256 KiB 를 넘거나, 다시 감는 덩어리(`new_text`)가 32 KiB 를
/// 넘을 때(폭·글꼴 변경으로 전체를 다시 감기, 큰 붙여 넣기). 작은 편집은 정확한 길(줄마다 재기)을 그대로 쓴다.
pub(crate) fn use_width_table(text_len: usize, rewrap_len: usize) -> bool {
    text_len > 262_144 || rewrap_len > 32_768
}

/// 글 전체에서 가장 긴 줄(행, 바이트 길이)을 한 번에 찾는다(조각을 훑는다 — 줄마다 로프를 거슬러 올라가지 않는다).
fn scan_longest(text: &Rope) -> (usize, usize) {
    let (mut best_row, mut best_len) = (0usize, 0usize);
    let (mut row, mut cur) = (0usize, 0usize);
    for chunk in text.chunks() {
        let bytes = chunk.as_bytes();
        let mut start = 0;
        while let Some(p) = bytes[start..].iter().position(|&c| c == 10u8) {
            cur += p;
            if cur > best_len {
                best_len = cur;
                best_row = row;
            }
            row += 1;
            cur = 0;
            start += p + 1;
        }
        cur += bytes.len() - start;
    }
    if cur > best_len {
        best_len = cur;
        best_row = row;
    }
    (best_row, best_len)
}

/// 평면 모드에서 한 번에 이만큼 넘는 줄이 바뀌면 가장 긴 줄을 글 전체에서 다시 찾는다(줄마다 찾는 것보다 빠르다).
const FLAT_RESCAN_ROWS: usize = 4096;

/// 이 길이(바이트) 이상인 한 줄은 정확한 끊기 대신 글자 수로 어림해 끊는다([`approx_wrap_boundaries`]).
const APPROX_WRAP_BYTES: usize = 1 << 20;

/// 아주 긴 한 줄(축소한 JSON·로그 한 줄, 20 MB 급)의 끊는 자리를 글자 수로 어림해 낸다 — 정확한 끊기(자소·줄 바꿈 기회·글자 폭 누적)는
/// 편집 한 번마다 줄 전체를 다시 훑어 20 MB 에서 글자당 0.2초였다. 어림은 줄 길이가 아니라 시각 행 수에 비례한다(ASCII 면 바이트 곱셈뿐).
/// 행마다 `width / 평균 글자 폭`(앞 2048 글자로 잰다) 글자씩 끊고, 단어 중간에서도 끊는다. 글자 폭이 고르지 않은 글은 몇 글자 넘치거나 모자랄
/// 수 있다(그리기는 행마다 따로라 깨지지 않는다).
fn approx_wrap_boundaries(text: &str, width: f32, avg_char_width: f32) -> Vec<gpui::Boundary> {
    let cols = ((width / avg_char_width.max(1.0)).floor() as usize).max(1);
    let mut result = Vec::with_capacity(text.len() / cols + 1);
    if text.is_ascii() {
        let mut ix = cols;
        while ix < text.len() {
            result.push(gpui::Boundary { ix, next_indent: 0 });
            ix += cols;
        }
    } else {
        // 넓은 글자(한글·한자·전각 등)는 두 칸으로 센다 — 글자 수만 세면 앞쪽이 영문이고 뒤쪽이 한글인 줄에서 행이 폭의 두 배가 되어
        // 오른쪽 절반이 잘려 보이지 않는다(줄 바꿈이 켜진 화면에는 가로 스크롤이 없다)
        let mut count = 0usize;
        for (ix, c) in text.char_indices() {
            let units = approx_units(c);
            if count > 0 && count + units > cols {
                result.push(gpui::Boundary { ix, next_indent: 0 });
                count = 0;
            }
            count += units;
        }
    }
    result
}

/// 어림 끊기에서 글자 하나가 차지하는 칸 수: 한글 자모(U+1100)부터는 넓은 글자로 보고 두 칸(좁은 글자를 넓게 잘못 세면 행이 덜 찰 뿐이다).
#[inline]
fn approx_units(c: char) -> usize {
    if (c as u32) < 0x1100 { 1 } else { 2 }
}

/// 글자 폭을 합으로 어림해 줄을 끊는다([`measured_wrap_boundaries`]와 같은 규칙, 앞 폭의 누적합으로 이분 탐색 한 번씩).
/// 들어가면 빈 목록.
#[cfg(test)]
fn table_wrap_boundaries(
    text: &str,
    width: f32,
    wrapping_indent: WrappingIndent,
    hang: usize,
    char_width: &mut impl FnMut(char) -> f32,
) -> Vec<gpui::Boundary> {
    table_wrap_boundaries_tabs(text, width, wrapping_indent, hang, 0.0, char_width)
}

/// lumiStudio (2026-11-19): [`table_wrap_boundaries`] 에 탭 위치 간격 `tab`(픽셀, 0 이면 탭도 글자 폭 표대로) — 탭은 줄 처음부터의
/// 누적 폭에서 다음 탭 위치까지(tab_stops.rs).
fn table_wrap_boundaries_tabs(
    text: &str,
    width: f32,
    wrapping_indent: WrappingIndent,
    hang: usize,
    tab: f32,
    char_width: &mut impl FnMut(char) -> f32,
) -> Vec<gpui::Boundary> {
    let mut char_width = |run: f32, c: char| -> f32 {
        if tab > 0.0 && c == '\t' { super::tab_stops::tab_advance(run, tab) } else { char_width(c) }
    };
    // 거의 모든 줄이 한 줄에 들어가므로 합만 먼저 본다(할당 없음)
    let mut total = 0.0f32;
    for c in text.chars() {
        total += char_width(total, c);
        if total > width {
            break;
        }
    }
    if total <= width {
        return Vec::new();
    }
    let (indent_chars, indent) = indent_prefix(text, wrapping_indent, hang);
    let mut indent_width = 0.0f32;
    for c in text[..indent].chars() {
        indent_width += char_width(indent_width, c);
    }
    let mut ends: Vec<usize> = Vec::new();
    let mut cum: Vec<f32> = Vec::new();
    let mut run = 0.0f32;
    // 글자가 모두 단순(라틴·한글 음절·한자 등 결합 글자·이모지 이음이 없음)이면 글자가 곧 자소 묶음이라 분해를 건너뛴다
    let simple = text.chars().all(|c| {
        let u = c as u32;
        (u >= 0x20 && u < 0x300) || (0xAC00..=0xD7A3).contains(&u) || (0x4E00..=0x9FFF).contains(&u) || (0x3000..=0x303F).contains(&u) && !(0x302A..=0x302F).contains(&u)
    });
    if simple {
        for (ix, c) in text.char_indices() {
            run += char_width(run, c);
            ends.push(ix + c.len_utf8());
            cum.push(run);
        }
    } else {
        for (ix, grapheme) in text.grapheme_indices(true) {
            for c in grapheme.chars() {
                run += char_width(run, c);
            }
            ends.push(ix + grapheme.len());
            cum.push(run);
        }
    }
    let opportunities: Vec<usize> = unicode_linebreak::linebreaks(text)
        .map(|(ix, _)| ix)
        .filter(|ix| ends.binary_search(ix).is_ok())
        // lumiStudio (2026-12-09): 한글은 어절 단위(lumi_eojeol.rs)
        .filter(|&ix| super::lumi_eojeol::keeps_eojeol(text, ix))
        .collect();
    let mut result = Vec::new();
    let mut first = 0;
    let mut start = 0;
    let mut base = 0.0f32;
    while first < ends.len() {
        let available = if start == 0 { width } else { width - indent_width };
        let fit = cum[first..].partition_point(|&c| c - base <= available);
        // An indivisible grapheme wider than the viewport still consumes a row.
        let fitting_end = ends[first + fit.max(1) - 1];
        if fitting_end == text.len() {
            break;
        }
        let candidate = opportunities.partition_point(|&ix| ix <= fitting_end);
        let end = candidate
            .checked_sub(1)
            .map(|ix| opportunities[ix])
            .filter(|&ix| ix > start && (start != 0 || ix > indent))
            .unwrap_or(fitting_end);
        result.push(gpui::Boundary { ix: end, next_indent: indent_chars as u32 });
        first = ends.partition_point(|&ix| ix <= end);
        start = end;
        base = if first > 0 { cum[first - 1] } else { 0.0 };
    }
    result
}

/// A line with soft wrapped lines info.
///
/// lumiStudio(2026-11-18): 줄마다 하나씩 쌓이는 항목이라 작게 둔다(100 MB·360만 줄 문서에서 48 → 24 바이트). 한 줄로 끝나는 줄(거의 모든 줄)은
/// 범위를 따로 담지 않고(`wrapped == None` = 0..len 한 행), 여러 행으로 나뉜 줄만 범위를 상자에 담는다.
#[derive(Debug, Clone)]
pub(crate) struct LineItem {
    /// The byte length of the line, without the end newline.
    len: u32,
    /// Number of leading characters of the line reserved as indentation for continuation wrapped
    /// lines, when [`WrappingIndent::Same`] is used.
    ///
    /// Zero when [`WrappingIndent::None`] is used or the line is not wrapped.
    pub(crate) indent: u32,
    /// The soft wrapped lines relative byte range (0..len) of this line (Include first line), only when it has more than one.
    wrapped: Option<Box<[Range<usize>]>>,
}

/// 한 줄의 시각 행 범위 보기(`LineItem::wrapped_lines`).
#[derive(Clone, Copy)]
pub(crate) struct WrappedRows<'a> {
    item: &'a LineItem,
}

impl<'a> WrappedRows<'a> {
    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.item.wrapped.as_ref().map_or(1, |w| w.len())
    }

    pub(crate) fn get(&self, i: usize) -> Option<Range<usize>> {
        match &self.item.wrapped {
            Some(w) => w.get(i).cloned(),
            None => (i == 0).then(|| 0..self.item.len()),
        }
    }

    pub(crate) fn last(&self) -> Option<Range<usize>> {
        match &self.item.wrapped {
            Some(w) => w.last().cloned(),
            None => Some(0..self.item.len()),
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = Range<usize>> + 'a {
        let item = self.item;
        (0..self.len()).filter_map(move |i| WrappedRows { item }.get(i))
    }

    #[cfg(test)]
    pub(crate) fn to_vec(&self) -> Vec<Range<usize>> {
        self.iter().collect()
    }
}

impl LineItem {
    pub(crate) fn new(len: usize, indent: u32, wrapped_lines: SmallVec<[Range<usize>; 1]>) -> Self {
        let single = wrapped_lines.len() == 1 && wrapped_lines[0] == (0..len);
        Self {
            len: len as u32,
            indent,
            wrapped: if single { None } else { Some(wrapped_lines.into_vec().into_boxed_slice()) },
        }
    }

    /// 시각 행 범위(첫 행 포함, 줄 끝 개행 제외).
    #[inline]
    pub(crate) fn wrapped_lines(&self) -> WrappedRows<'_> {
        WrappedRows { item: self }
    }

    /// Get the bytes length of this line.
    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.len as usize
    }

    /// Get number of soft wrapped lines of this line (include the first line).
    #[inline]
    pub(crate) fn lines_len(&self) -> usize {
        self.wrapped_lines().len()
    }
}

/// Summary of a subtree of [`LineItem`]s, maintained incrementally by the [`SumTree`].
#[derive(Debug, Clone)]
pub(crate) struct LineSummary {
    /// Number of buffer lines.
    buffer_rows: usize,
    /// Number of wrap rows (sum of each line's `lines_len()`).
    wrap_rows: usize,
    /// Sum of byte lengths of the buffer lines (without the trailing `\n`).
    bytes: usize,
    /// Byte length of the longest line in this subtree.
    max_line_len: usize,
    /// Buffer row (relative to this subtree) of the first line achieving `max_line_len`.
    longest_row: usize,
}

impl sum_tree::Summary for LineSummary {
    type Context<'a> = &'a ();

    fn zero(_: &()) -> Self {
        LineSummary {
            buffer_rows: 0,
            wrap_rows: 0,
            bytes: 0,
            max_line_len: 0,
            longest_row: 0,
        }
    }

    fn add_summary(&mut self, other: &Self, _: &()) {
        // Keep the leftmost row that achieves a strictly greater length
        if other.max_line_len > self.max_line_len {
            self.longest_row = self.buffer_rows + other.longest_row;
            self.max_line_len = other.max_line_len;
        }
        self.buffer_rows += other.buffer_rows;
        self.wrap_rows += other.wrap_rows;
        self.bytes += other.bytes;
    }
}

impl sum_tree::Item for LineItem {
    type Summary = LineSummary;

    fn summary(&self, _: &()) -> LineSummary {
        LineSummary {
            buffer_rows: 1,
            wrap_rows: self.lines_len(),
            bytes: self.len(),
            max_line_len: self.len(),
            longest_row: 0,
        }
    }
}

/// Cursor dimension counting buffer rows.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct BufferRows(pub usize);

impl<'a> sum_tree::Dimension<'a, LineSummary> for BufferRows {
    fn zero(_: &()) -> Self {
        BufferRows(0)
    }

    fn add_summary(&mut self, summary: &'a LineSummary, _: &()) {
        self.0 += summary.buffer_rows;
    }
}

/// Cursor dimension counting wrap rows.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct WrapRows(pub usize);

impl<'a> sum_tree::Dimension<'a, LineSummary> for WrapRows {
    fn zero(_: &()) -> Self {
        WrapRows(0)
    }

    fn add_summary(&mut self, summary: &'a LineSummary, _: &()) {
        self.0 += summary.wrap_rows;
    }
}

/// Used to prepare the text with soft wrap to be get lines to displayed in the Editor.
///
/// After use lines to calculate the scroll size of the Editor.
pub(crate) struct TextWrapper {
    text: Rope,
    font: Font,
    font_size: Pixels,
    /// If is none, it means the text is not wrapped
    wrap_width: Option<Pixels>,
    wrapping_indent: WrappingIndent,
    /// lumiStudio (2026-11-19): 앱이 정한 줄별 이어지는 행 들여쓰기(시작 순서, 각 범위 = 줄 처음..이어지는 행이 시작할 바이트,
    /// [`Self::set_hang_indents`]). 비면 줄 앞 공백·탭만(기본).
    hang_indents: Rc<[Range<usize>]>,
    /// The lines by split \n
    pub(crate) lines: SumTree<LineItem>,

    /// lumiStudio(2026-11-18) 평면 모드: 줄 바꿈이 꺼져 있으면(폭 없음) 모든 줄이 한 행이라 줄마다 항목을 쌓을 필요가 없다 —
    /// 줄 트리(`lines`)를 비우고 질의는 원문(`text`)에서 바로 계산한다(100 MB·360만 줄 문서에서 약 250 MB 와 열 때 줄 나눔 2초를 아낀다).
    /// `_update` 가 정하고, 시험이 `lines` 를 직접 채우면 꺼 둔 채 트리를 쓴다.
    flat: bool,
    /// 평면 모드에서 가장 긴 줄(행, 바이트 길이) — 편집 때마다 이어서 갱신한다(줄 수에 비례해 다시 훑지 않는다).
    flat_longest: (usize, usize),

    inline_metrics: Rc<[(Range<usize>, Pixels)]>,
    /// lumiStudio 9차 H: 버퍼 줄별 글자 배율(줄 순서, 1 이 아닌 것만) — 그 줄은 `너비 ÷ 배율`로 끊는다(글자 폭이 배율에 비례).
    line_scales: Rc<[(usize, f32)]>,
    /// lumiStudio (2026-11-19): 탭 위치 간격(공백 몇 칸, tab_stops.rs). 탭은 다음 탭 위치까지 폭으로 끊는다.
    tab_size: usize,
    _initialized: bool,
}

#[allow(unused)]
impl TextWrapper {
    pub(crate) fn new(font: Font, font_size: Pixels, wrap_width: Option<Pixels>) -> Self {
        Self {
            text: Rope::new(),
            font,
            font_size,
            wrap_width,
            wrapping_indent: WrappingIndent::default(),
            hang_indents: Rc::from([]),
            lines: SumTree::new(&()),
            flat: false,
            flat_longest: (0, 0),
            inline_metrics: Rc::from([]),
            line_scales: Rc::from([]),
            tab_size: 4,
            _initialized: false,
        }
    }

    /// lumiStudio (2026-11-19): 탭 위치 간격(공백 칸 수). 바뀌면 줄 바꿈이 켜져 있고 글에 탭이 있을 때 모두 다시 끊는다. 바뀌면 참.
    pub(crate) fn set_tab_size(&mut self, tab_size: usize, cx: &mut App) -> bool {
        let tab_size = tab_size.max(1);
        if tab_size == self.tab_size {
            return false;
        }
        self.tab_size = tab_size;
        if self._initialized && self.wrap_width.is_some() && self.text.bytes().any(|b| b == b'\t') {
            self.update_all(&self.text.clone(), cx);
        }
        true
    }

    #[inline]
    pub(crate) fn set_default_text(&mut self, text: &Rope) {
        self.text = text.clone();
    }

    /// Get reference to the rope text.
    #[inline]
    pub(crate) fn text(&self) -> &Rope {
        &self.text
    }

    /// Get the total number of lines including wrapped lines.
    #[inline]
    pub(crate) fn len(&self) -> usize {
        if self.flat {
            return self.text.lines_len();
        }
        self.lines.summary().wrap_rows
    }

    /// Get the total number of buffer lines.
    #[inline]
    pub(crate) fn lines_count(&self) -> usize {
        if self.flat {
            return self.text.lines_len();
        }
        self.lines.summary().buffer_rows
    }

    /// Get the 0-based row index of the longest line (by byte length).
    #[inline]
    pub(crate) fn longest_row(&self) -> usize {
        if self.flat {
            return self.flat_longest.0;
        }
        self.lines.summary().longest_row
    }

    /// Get the line item by buffer row index.
    #[inline]
    pub(crate) fn line(&self, row: usize) -> Option<Cow<'_, LineItem>> {
        if self.flat {
            if row >= self.text.lines_len() {
                return None;
            }
            let len = self.text.line_len(row);
            return Some(Cow::Owned(LineItem::new(len, 0, smallvec::smallvec![0..len])));
        }
        let mut cursor = self.lines.cursor::<BufferRows>(&());
        cursor.seek(&BufferRows(row), Bias::Right);
        cursor.item().map(Cow::Borrowed)
    }

    /// Iterate buffer lines in order.
    pub(crate) fn iter_lines(&self) -> Box<dyn Iterator<Item = Cow<'_, LineItem>> + '_> {
        if self.flat {
            return Box::new((0..self.text.lines_len()).filter_map(move |row| self.line(row)));
        }
        Box::new(self.lines.iter().map(Cow::Borrowed))
    }

    /// First wrap row of buffer line `row`. Returns the total wrap row count if `row` is
    /// out of range.
    pub(crate) fn buffer_line_to_first_wrap_row(&self, row: usize) -> usize {
        if self.flat {
            return row.min(self.text.lines_len());
        }
        let mut cursor = self.lines.cursor::<Dimensions<BufferRows, WrapRows>>(&());
        cursor.seek(&BufferRows(row), Bias::Right);
        cursor.start().1.0
    }

    /// Wrap row range of buffer line `row`.
    pub(crate) fn buffer_line_to_wrap_row_range(&self, row: usize) -> Range<usize> {
        if self.flat {
            let count = self.text.lines_len();
            return if row < count { row..row + 1 } else { count..count };
        }
        let mut cursor = self.lines.cursor::<Dimensions<BufferRows, WrapRows>>(&());
        cursor.seek(&BufferRows(row), Bias::Right);
        let start = cursor.start().1.0;
        let len = cursor.item().map(|l| l.lines_len()).unwrap_or(0);
        start..start + len
    }

    /// Buffer line containing wrap row `wrap_row`, clamped to the last line.
    pub(crate) fn wrap_row_to_buffer_line(&self, wrap_row: usize) -> usize {
        if self.flat {
            return wrap_row.min(self.text.lines_len().saturating_sub(1));
        }
        let mut cursor = self.lines.cursor::<Dimensions<WrapRows, BufferRows>>(&());
        cursor.seek(&WrapRows(wrap_row), Bias::Right);
        match cursor.item() {
            Some(_) => cursor.start().1.0,
            None => self.lines_count().saturating_sub(1),
        }
    }

    pub(crate) fn set_wrap_width(&mut self, wrap_width: Option<Pixels>, cx: &mut App) {
        if wrap_width == self.wrap_width {
            return;
        }

        self.wrap_width = wrap_width;
        self.update_all(&self.text.clone(), cx);
    }

    pub(crate) fn set_wrapping_indent(&mut self, wrapping_indent: WrappingIndent, cx: &mut App) {
        if wrapping_indent == self.wrapping_indent {
            return;
        }

        self.wrapping_indent = wrapping_indent;
        self.update_all(&self.text.clone(), cx);
    }

    /// lumiStudio (2026-11-19): 앱이 정한 줄별 이어지는 행 들여쓰기(각 범위 = 줄 처음..이어지는 행이 시작할 바이트). 시작이 줄 처음이
    /// 아니거나 빈 범위는 버린다. 바뀌면 참 — 줄 바꿈이 켜져 있으면 바뀐 줄만 다시 끊는다(꺼져 있으면 들여쓰기가 없어 다시 끊지 않고,
    /// 켤 때 `set_wrap_width` 가 이 값으로 끊는다).
    pub(crate) fn set_hang_indents(&mut self, ranges: Vec<Range<usize>>, cx: &mut App) -> bool {
        let text = self.text.clone();
        let mut ranges: Vec<Range<usize>> = ranges
            .into_iter()
            .filter(|r| r.end > r.start && r.end <= text.len() && text.line_start_offset(text.offset_to_point(r.start).row) == r.start)
            .collect();
        ranges.sort_by_key(|r| r.start);
        ranges.dedup_by_key(|r| r.start);
        if *self.hang_indents == *ranges {
            return false;
        }
        // 바뀐 줄(옛 표와 새 표의 차집합 양쪽)만 다시 끊는다
        let mut rows: Vec<usize> = self
            .hang_indents
            .iter()
            .filter(|r| !ranges.contains(r))
            .chain(ranges.iter().filter(|r| !self.hang_indents.contains(r)))
            .map(|r| text.offset_to_point(r.start.min(text.len())).row)
            .collect();
        self.hang_indents = ranges.into();
        if self.wrap_width.is_none() {
            return true;
        }
        rows.sort_unstable();
        rows.dedup();
        for row in rows.into_iter().filter(|r| *r < text.lines_len()) {
            let start = text.line_start_offset(row);
            let end = text.line_end_offset(row);
            self.update(&text, &(start..end), &Rope::from(text.slice(start..end).to_string()), cx);
        }
        true
    }

    /// lumiStudio (2026-11-19): 편집을 따라 줄별 들여쓰기를 옮긴다(편집이 닿은 것은 버린다 — 앱이 다시 정한다, 인라인 요소 폭과 같은 규칙).
    pub(crate) fn adjust_hang_indents(&mut self, range: &Range<usize>, new_len: usize) {
        if self.hang_indents.is_empty() {
            return;
        }
        let shift = new_len as isize - range.len() as isize;
        self.hang_indents = self
            .hang_indents
            .iter()
            .filter_map(|r| {
                if r.start < range.end && range.start < r.end {
                    return None;
                }
                if r.start >= range.end {
                    Some(r.start.checked_add_signed(shift)?..r.end.checked_add_signed(shift)?)
                } else {
                    Some(r.clone())
                }
            })
            .collect();
    }

    /// 줄 처음 `line_start` 에 앱이 정한 들여쓰기 바이트 수(없으면 0).
    fn hang_at(hangs: &[Range<usize>], line_start: usize) -> usize {
        hangs.binary_search_by_key(&line_start, |r| r.start).map_or(0, |k| hangs[k].end - hangs[k].start)
    }

    pub(crate) fn set_font(&mut self, font: Font, font_size: Pixels, cx: &mut App) {
        if self.font.eq(&font) && self.font_size == font_size {
            return;
        }

        self.font = font;
        self.font_size = font_size;
        self.update_all(&self.text.clone(), cx);
    }

    pub(crate) fn prepare_if_need(&mut self, text: &Rope, cx: &mut App) -> bool {
        if self._initialized {
            return false;
        }
        self._initialized = true;
        self.update_all(text, cx);
        true
    }

    /// Update the text wrapper and recalculate the wrapped lines.
    ///
    /// If the `text` is the same as the current text, do nothing.
    ///
    /// - `changed_text`: The text [`Rope`] that has changed.
    /// - `range`: The `selected_range` before change.
    /// - `new_text`: The inserted text.
    /// - `force`: Whether to force the update, if false, the update will be skipped if the text is the same.
    /// - `cx`: The application context.
    pub(crate) fn update(
        &mut self,
        changed_text: &Rope,
        range: &Range<usize>,
        new_text: &Rope,
        cx: &mut App,
    ) {
        let mut line_wrapper = cx
            .text_system()
            .line_wrapper(self.font.clone(), self.font_size);
        let metrics = self.inline_metrics.clone();
        let text_system = gpui::WindowTextSystem::new(cx.text_system().clone());
        let font = self.font.clone();
        let font_size = self.font_size;
        let wrapping_indent = self.wrapping_indent;
        let hangs = self.hang_indents.clone();
        let tab_size = self.tab_size.max(1) as f32;
        // lumiStudio: 큰 문서(256 KiB 넘음)는 줄마다 DirectWrite 로 재면 수십 초가 걸려서(5MB·6만 줄: 재기 47만 번, 45초),
        // 글자 하나의 폭을 한 번만 재 표에 두고 줄 폭을 합으로 어림한다. 어긋남은 글자 맞물림(kerning) 몫인 1~2% 안쪽이라
        // 끊는 자리가 한두 글자 달라질 뿐이고, 그리기는 끊긴 조각마다 따로 하므로 깨지지 않는다.
        // lumiStudio (2026-11-06): 큰 덩어리(32 KiB 넘는 글)를 한꺼번에 다시 감을 때도 같은 표 길을 쓴다 — 폭이 바뀌거나
        // (나란히 보기로 바꾸기·창 크기·글꼴: `update_all` 이 글 전체를 `new_text` 로 넘긴다) 큰 글을 붙여 넣을 때. 이때 모든 줄을
        // 재면 250 KiB 글에 2.5초 멈췄다(릴리스 실측 2,554 → 34 ms). 한 줄 고치기 같은 작은 편집은 정확한 길 그대로다.
        let big_doc = use_width_table(changed_text.len(), new_text.len());
        let char_widths: std::cell::RefCell<CharWidths> = Default::default();
        self._update(
            changed_text,
            range,
            new_text,
            &mut |line_str, wrap_width, line_start| {
                let hang = Self::hang_at(&hangs, line_start);
                let mut elements: Vec<(Range<usize>, Pixels)> = Vec::new();
                let first = metrics.partition_point(|(r, _)| r.end <= line_start);
                for (range, width) in &metrics[first..] {
                    if range.start >= line_start + line_str.len() {
                        break;
                    }
                    if range.start < line_start || range.end > line_start + line_str.len() {
                        continue;
                    }
                    let range = range.start - line_start..range.end - line_start;
                    if !line_str.is_char_boundary(range.start)
                        || !line_str.is_char_boundary(range.end)
                    {
                        continue;
                    }
                    elements.push((range, *width));
                }
                // lumiStudio (2026-11-19): 탭은 다음 탭 위치까지 폭인 요소(tab_stops.rs) — 그리기(conceal.rs `layout_line`)와 같은 규칙
                let tabs = super::tab_stops::has_tabs(line_str);
                let exact = |text: &str| {
                    text_system
                        .layout_line(
                            text,
                            font_size,
                            &[gpui::TextRun {
                                len: text.len(),
                                font: font.clone(),
                                color: gpui::black(),
                                background_color: None,
                                underline: None,
                                strikethrough: None,
                            }],
                            None,
                        )
                        .width
                };
                // lumiStudio (2026-11-19): 이모지 글꼴로 따로 그릴 자소(VS16·ZWJ·키캡, emoji_runs.rs)는 그 글꼴로 잰 폭의 요소 —
                // 그리기(conceal.rs `layout_line`)와 같은 범위·글꼴. 표식 바이트가 없는 줄은 바이트 검사 한 번
                let emoji = super::emoji_runs::emoji_ranges(line_str);
                if !emoji.is_empty() {
                    let emoji_font = super::emoji_runs::emoji_font();
                    let measured = emoji.into_iter().map(|r| {
                        let text = &line_str[r.clone()];
                        let width = text_system
                            .layout_line(
                                text,
                                font_size,
                                &[gpui::TextRun {
                                    len: text.len(),
                                    font: emoji_font.clone(),
                                    color: gpui::black(),
                                    background_color: None,
                                    underline: None,
                                    strikethrough: None,
                                }],
                                None,
                            )
                            .width;
                        (r, width)
                    });
                    elements = super::emoji_runs::with_emoji(&elements, measured);
                }
                if elements.is_empty() {
                    // lumiStudio (2026-11-05): 큰 문서를 열 때 모든 줄을 글자 크기를 재며 끊으면 수십 초가 걸린다
                    // (5MB·6만 줄: 줄마다 지수 탐색 + 이분 탐색으로 글자 폭을 재서). 한 글자가 글자 크기의 1.5배를 넘지
                    // 않는다고 보고, 탭 없는 줄이 그 상한으로도 한 줄에 들어가면 재지 않고 끊을 곳이 없다고 답한다.
                    if !line_str.contains(char::from(9u8))
                        && (line_str.chars().count() as f32) * f32::from(font_size) * 1.5 <= f32::from(wrap_width)
                    {
                        return Vec::new();
                    }
                    if line_str.len() >= APPROX_WRAP_BYTES {
                        let mut table = char_widths.borrow_mut();
                        // 칸(좁은 글자 하나) 평균 폭: 넓은 글자는 두 칸으로 센다(`approx_units`)
                        let (mut sum, mut n) = (0.0f32, 0usize);
                        for c in line_str.chars().take(2048) {
                            sum += table.get_or_measure(c, |s| f32::from(exact(s)));
                            n += approx_units(c);
                        }
                        return approx_wrap_boundaries(line_str, f32::from(wrap_width), sum / n.max(1) as f32);
                    }
                    if big_doc {
                        let mut table = char_widths.borrow_mut();
                        let tab = if tabs { table.get_or_measure(' ', |s| f32::from(exact(s))) * tab_size } else { 0.0 };
                        let mut width_of = |c: char| table.get_or_measure(c, |s| f32::from(exact(s)));
                        return table_wrap_boundaries_tabs(line_str, f32::from(wrap_width), wrapping_indent, hang, tab, &mut width_of);
                    }
                    if tabs {
                        // 위와 같은 어림: 탭은 한 탭 폭을 넘지 않으므로 그 상한으로도 들어가면 재지 않는다
                        let tab = exact(" ") * tab_size;
                        let tab_count = line_str.bytes().filter(|&b| b == b'\t').count() as f32;
                        let others = line_str.chars().count() as f32 - tab_count;
                        if others * f32::from(font_size) * 1.5 + tab_count * f32::from(tab) <= f32::from(wrap_width) {
                            return Vec::new();
                        }
                        // 바이트 범위의 폭 = 탭 사이 글 폭 + 그 범위 안 탭 폭(줄 처음부터의 자리로 정해 둔 것)
                        let tab_elements = super::tab_stops::with_tabs(line_str, &[], tab, |r| exact(&line_str[r]));
                        let measure = |r: Range<usize>| {
                            let mut width = px(0.);
                            let mut at = r.start;
                            let first = tab_elements.partition_point(|(t, _)| t.start < r.start);
                            for (t, w) in tab_elements[first..].iter().take_while(|(t, _)| t.end <= r.end) {
                                if at < t.start {
                                    width += exact(&line_str[at..t.start]);
                                }
                                width += *w;
                                at = t.end;
                            }
                            if at < r.end {
                                width += exact(&line_str[at..r.end]);
                            }
                            width
                        };
                        if measure(0..line_str.len()) <= wrap_width {
                            return Vec::new();
                        }
                        return measured_wrap_boundaries_by(line_str, wrap_width, wrapping_indent, hang, measure);
                    }
                    // 통째로 한 번 재어 들어가면 끝(들어가는 줄이 대부분이라 탐색을 건너뛴다)
                    if exact(line_str) <= wrap_width {
                        return Vec::new();
                    }
                    return measured_wrap_boundaries(line_str, wrap_width, wrapping_indent, hang, exact);
                }
                if tabs {
                    elements = super::tab_stops::with_tabs(line_str, &elements, exact(" ") * tab_size, |r| exact(&line_str[r]));
                }
                let mut fragments = Vec::with_capacity(elements.len() * 2 + 1);
                let mut offset = 0;
                for (range, width) in &elements {
                    if offset < range.start {
                        fragments.push(LineFragment::text(&line_str[offset..range.start]));
                    }
                    fragments.push(LineFragment::element(*width, range.len()));
                    offset = range.end;
                }
                if offset < line_str.len() {
                    fragments.push(LineFragment::text(&line_str[offset..]));
                }
                // lumiStudio (2026-11-19): 앞부분이 공백보다 길면(탭·앱이 정한 줄별 들여쓰기 `hang`) 그 폭만큼 공백 칸을 더 비우고,
                // 들여쓰기 글자 수는 앞부분 전체로 바꾼다(그리기가 첫 행에서 그 글자의 x 를 이어지는 행 들여쓰기로 쓴다)
                if let Some((chars, extra)) =
                    element_line_indent(line_str, &elements, wrapping_indent, hang, exact)
                {
                    return line_wrapper
                        .wrap_line(&fragments, wrap_width, gpui::IndentAdjustment::ExtraColumns(extra))
                        .map(|b| gpui::Boundary { ix: b.ix, next_indent: if b.next_indent > 0 { chars } else { 0 } })
                        .collect();
                }
                line_wrapper
                    .wrap_line(&fragments, wrap_width, gpui::IndentAdjustment::SameIndent)
                    .collect()
            },
        );
    }

    pub(crate) fn adjust_inline_metrics(&mut self, range: &Range<usize>, new_len: usize) {
        if self.inline_metrics.is_empty() {
            return;
        }
        let shift = new_len as isize - range.len() as isize;
        self.inline_metrics = self
            .inline_metrics
            .iter()
            .filter_map(|(token, width)| {
                if token.start < range.end && range.start < token.end {
                    return None;
                }
                let token = if token.start >= range.end {
                    token.start.checked_add_signed(shift)?..token.end.checked_add_signed(shift)?
                } else {
                    token.clone()
                };
                Some((token, *width))
            })
            .collect();
    }

    /// lumiStudio 9차 H: 줄 배율 표만 바꾼다(편집 뒤 블록이 옮겨진 자리 — 옮겨진 줄의 끊기는 그대로 맞아 다시 끊지 않는다).
    pub(crate) fn replace_line_scales(&mut self, scales: Rc<[(usize, f32)]>) {
        self.line_scales = scales;
    }

    /// lumiStudio 9차 H: 줄 배율 표를 바꾸고 배율이 달라진 줄만 다시 끊는다. 다시 끊었으면 참.
    pub(crate) fn set_line_scales(&mut self, scales: Rc<[(usize, f32)]>, cx: &mut App) -> bool {
        if self.line_scales == scales {
            return false;
        }
        let scale_of = |t: &[(usize, f32)], row: usize| t.binary_search_by_key(&row, |(r, _)| *r).map_or(1., |k| t[k].1);
        let mut rows: Vec<usize> = self.line_scales.iter().chain(scales.iter()).map(|(r, _)| *r).collect();
        rows.sort_unstable();
        rows.dedup();
        rows.retain(|&r| scale_of(&self.line_scales, r) != scale_of(&scales, r));
        self.line_scales = scales;
        if self.wrap_width.is_none() || rows.is_empty() {
            return false;
        }
        let text = self.text.clone();
        let lines = text.lines_len();
        for row in rows.into_iter().filter(|r| *r < lines) {
            let start = text.line_start_offset(row);
            let end = text.line_end_offset(row);
            self.update(&text, &(start..end), &Rope::from(text.slice(start..end).to_string()), cx);
        }
        true
    }

    pub(crate) fn set_inline_metrics(
        &mut self,
        metrics: Rc<[(Range<usize>, Pixels)]>,
        cx: &mut App,
    ) {
        if self.inline_metrics == metrics {
            return;
        }
        // Only rows whose element geometry changed need another wrap pass.
        let mut affected = Vec::new();
        let (mut old, mut new) = (
            self.inline_metrics.iter().peekable(),
            metrics.iter().peekable(),
        );
        while old.peek().is_some() || new.peek().is_some() {
            match (old.peek(), new.peek()) {
                (Some(a), Some(b)) if a == b => {
                    old.next();
                    new.next();
                }
                (Some(a), Some(b)) if a.0.start <= b.0.start => {
                    affected.push(a.0.clone());
                    old.next();
                }
                (Some(_), Some(b)) | (None, Some(b)) => {
                    affected.push(b.0.clone());
                    new.next();
                }
                (Some(a), None) => {
                    affected.push(a.0.clone());
                    old.next();
                }
                (None, None) => break,
            }
        }
        self.inline_metrics = metrics;
        // 줄 바꿈이 꺼져 있으면 다시 끊을 줄이 없다(평면 모드)
        if self.wrap_width.is_none() {
            return;
        }
        let text = self.text.clone();
        let mut rows: Vec<usize> = affected
            .iter()
            .map(|r| text.offset_to_point(r.start.min(text.len())).row)
            .collect();
        rows.sort_unstable();
        rows.dedup();
        for row in rows {
            let start = text.line_start_offset(row);
            let end = text.line_end_offset(row);
            self.update(
                &text,
                &(start..end),
                &Rope::from(text.slice(start..end).to_string()),
                cx,
            );
        }
    }

    /// 평면 모드 갱신: 줄 트리 없이 글만 바꾸고 가장 긴 줄을 이어서 갱신한다.
    fn update_flat(&mut self, changed_text: &Rope, range: &Range<usize>, new_text: &Rope) {
        let whole = range.start == 0 && range.end >= self.text.len() && new_text.len() >= changed_text.len();
        if !self.flat || whole {
            self.flat_longest = scan_longest(changed_text);
        } else {
            let old_count = self.text.lines_len();
            let start_row = self.text.offset_to_point(range.start).row.min(old_count.saturating_sub(1));
            let end_row = self.text.offset_to_point(range.end).row.min(old_count.saturating_sub(1));
            let new_start = changed_text.offset_to_point(range.start).row;
            let new_end = changed_text.offset_to_point(range.start + new_text.len()).row;
            let (lrow, llen) = self.flat_longest;
            if new_end - new_start >= FLAT_RESCAN_ROWS {
                // 줄을 아주 많이 넣었다(큰 붙여넣기): 줄마다 로프를 찾는 것보다 통째로 한 번 훑는 쪽이 빠르다
                self.flat_longest = scan_longest(changed_text);
            } else {
                // 고친 자리의 새 줄들 가운데 가장 긴 것(같은 길이면 앞 줄 — 줄 트리와 같은 규칙)
                let mut edited = (new_start, 0usize);
                for r in new_start..=new_end {
                    let len = changed_text.line_len(r);
                    if len > edited.1 {
                        edited = (r, len);
                    }
                }
                if lrow >= start_row && lrow <= end_row {
                    // 가장 긴 줄이 고쳐졌다. 그 줄보다 앞줄은 모두 더 짧고 뒷줄은 같거나 짧으므로, 새 줄이 옛 길이 이상이면 그 줄이
                    // 답이다(가장 긴 줄에서 글자를 칠 때마다 글 전체를 훑지 않는다). 짧아졌을 때만 다시 훑는다.
                    self.flat_longest = if edited.1 >= llen { edited } else { scan_longest(changed_text) };
                } else {
                    let shift = (new_end - new_start + 1) as isize - (end_row - start_row + 1) as isize;
                    let row = if lrow > end_row { lrow.checked_add_signed(shift).unwrap_or(0) } else { lrow };
                    self.flat_longest = if edited.1 > llen || (edited.1 == llen && edited.0 < row) { edited } else { (row, llen) };
                }
            }
        }
        self.flat = true;
        if !self.lines.is_empty() {
            self.lines = SumTree::new(&());
        }
        self.text = changed_text.clone();
    }

    fn _update<F>(
        &mut self,
        changed_text: &Rope,
        range: &Range<usize>,
        new_text: &Rope,
        wrap_line: &mut F,
    ) where
        F: FnMut(&str, Pixels, usize) -> Vec<gpui::Boundary>,
    {
        // 줄 바꿈이 꺼져 있으면 인라인 요소 폭·줄 배율이 있어도 평면 모드다 — 둘은 끊을 자리를 정할 때만 쓰이고(아래 `wrap_line`),
        // 폭이 없으면 모든 줄이 한 행이다. (전에는 둘이 비어야 했다: 실시간 미리보기를 켠 32~64 MB 문서에서 감춘 표기·제목 배율
        // 때문에 줄 트리를 통째로 다시 만들었다.)
        if self.wrap_width.is_none() {
            self.update_flat(changed_text, range, new_text);
            return;
        }
        if self.flat {
            // 평면 모드였다가 줄 트리가 필요해졌다(줄 바꿈을 켬 등): 비우고 글 전체를 새로 만든다
            self.flat = false;
            self.lines = SumTree::new(&());
            self.text = Rope::new();
            return self._update(changed_text, &(0..0), changed_text, wrap_line);
        }
        // Remove the old changed lines.
        let buffer_line_count = self.lines_count();
        let start_row = self.text.offset_to_point(range.start).row;
        let start_row = start_row.min(buffer_line_count.saturating_sub(1));
        let end_row = self.text.offset_to_point(range.end).row;
        let end_row = end_row.min(buffer_line_count.saturating_sub(1));

        // To add the new lines.
        let new_start_row = changed_text.offset_to_point(range.start).row;
        let new_end_row = changed_text
            .offset_to_point(range.start + new_text.len())
            .row;

        let mut new_lines = Vec::with_capacity(new_end_row.saturating_sub(new_start_row) + 1);
        let base_wrap_width = self.wrap_width;
        let scales = self.line_scales.clone();

        // line not contains `\n`.
        // lumiStudio: 줄이 많으면(2048줄 이상) 줄마다 로프를 다시 찾지 않고 글을 한 번 문자열로 펴서 줄바꿈으로 잘라 가며 훑는다
        // (줄마다 slice_line·line_start_offset 이 로프를 거슬러 올라가 6만 줄에 0.4초 넘게 걸렸다).
        let big_scan = new_end_row - new_start_row >= 2048;
        let scan_text: String = if big_scan { changed_text.to_string() } else { String::new() };
        let mut scan_off = if big_scan { changed_text.line_start_offset(new_start_row) } else { 0 };
        for row in new_start_row..=new_end_row {
            // lumiStudio 9차 H: 배율 줄은 너비 ÷ 배율로(기본 글자 크기로 재는 끊기와 큰 글씨 화면 폭이 같아진다)
            // lumiStudio (2026-11-19): 배율 0(`NO_WRAP_SCALE`) = 늘 덮은 블록 줄 — 끊지 않는다(row_heights.rs)
            let wrap_width = base_wrap_width.and_then(|w| match scales.binary_search_by_key(&row, |(r, _)| *r) {
                Ok(k) if scales[k].1 == crate::input::row_heights::NO_WRAP_SCALE => None,
                Ok(k) if scales[k].1 > 0. => Some(w / scales[k].1),
                _ => Some(w),
            });
            let (line_str, line_start): (Cow<str>, usize) = if big_scan {
                let rest = &scan_text[scan_off..];
                let end = rest.find('\n').unwrap_or(rest.len());
                let start = scan_off;
                scan_off += end + 1;
                (Cow::Borrowed(&rest[..end]), start)
            } else {
                (changed_text.slice_line(row).into(), changed_text.line_start_offset(row))
            };
            let mut wrapped_lines = SmallVec::<[Range<usize>; 1]>::new();
            let mut prev_boundary_ix = 0;
            let mut indent_chars = 0;

            // If wrap_width is Pixels::MAX, skip wrapping to disable word wrap
            if let Some(wrap_width) = wrap_width {
                match self.wrapping_indent {
                    WrappingIndent::Same => {
                        // Here only have wrapped line, if there is no wrap meet, the `line_wraps`
                        // result will empty.
                        for boundary in
                            wrap_line(&line_str, wrap_width, line_start)
                        {
                            wrapped_lines.push(prev_boundary_ix..boundary.ix);
                            prev_boundary_ix = boundary.ix;
                            indent_chars = boundary.next_indent;
                        }
                    }
                    WrappingIndent::None => {
                        // The first visual line keeps the line's leading indentation, so it is
                        // wrapped as is.
                        let boundaries =
                            wrap_line(&line_str, wrap_width, line_start);
                        if let Some(first_ix) = boundaries.first().map(|b| b.ix) {
                            wrapped_lines.push(prev_boundary_ix..first_ix);
                            prev_boundary_ix = first_ix;

                            for boundary in wrap_line(
                                &line_str[first_ix..],
                                wrap_width,
                                line_start + first_ix,
                            ) {
                                let ix = first_ix + boundary.ix;
                                wrapped_lines.push(prev_boundary_ix..ix);
                                prev_boundary_ix = ix;
                            }
                        }
                    }
                }
            }

            // Reset of the line
            if prev_boundary_ix < line_str.len() || prev_boundary_ix == 0 {
                wrapped_lines.push(prev_boundary_ix..line_str.len());
            }

            new_lines.push(LineItem::new(line_str.len(), indent_chars as u32, wrapped_lines));
        }

        if self.lines.is_empty() {
            self.lines = SumTree::from_iter(new_lines, &());
        } else {
            let mut cursor = self.lines.cursor::<BufferRows>(&());
            let mut new_tree = cursor.slice(&BufferRows(start_row), Bias::Right);
            // Skip the replaced rows
            cursor.seek_forward(&BufferRows(end_row + 1), Bias::Right);
            new_tree.extend(new_lines, &());
            // Untouched rows after the edit
            new_tree.append(cursor.suffix(), &());
            drop(cursor);
            self.lines = new_tree;
        }

        self.text = changed_text.clone();
    }

    /// Update the text wrapper and recalculate the wrapped lines.
    ///
    /// If the `text` is the same as the current text, do nothing.
    fn update_all(&mut self, text: &Rope, cx: &mut App) {
        self.update(text, &(0..text.len()), &text, cx);
    }

    /// Return display point (with soft wrap) from the given byte offset in the text.
    ///
    /// Panics if the `offset` is out of bounds.
    pub(crate) fn offset_to_display_point(&self, offset: usize) -> WrapDisplayPoint {
        self.offset_to_display_point_with_affinity(offset, false)
    }

    /// Like [`Self::offset_to_display_point`], but honours the caret's line-end affinity.
    ///
    /// A soft wrap boundary is one offset shared by two visual rows. Without affinity it always
    /// resolves to the start of the second row, which is wrong for a caret that is being drawn at
    /// the end of the first one -- vertical movement would then step from the row below the one
    /// the user can see.
    pub(crate) fn offset_to_display_point_with_affinity(
        &self,
        offset: usize,
        line_end_affinity: bool,
    ) -> WrapDisplayPoint {
        let row = self.text.offset_to_point(offset).row;
        let start = self.text.line_start_offset(row);

        if self.flat {
            let len = self.text.line_len(row);
            return WrapDisplayPoint::new(row, 0, offset.saturating_sub(start).min(len));
        }

        // Seek to buffer row
        let mut cursor = self.lines.cursor::<Dimensions<BufferRows, WrapRows>>(&());
        cursor.seek(&BufferRows(row), Bias::Right);
        let wrapped_row = cursor.start().1.0;
        let Some(line) = cursor.item() else {
            return WrapDisplayPoint::new(wrapped_row, 0, 0);
        };

        let local_offset = offset.saturating_sub(start);
        for (ix, range) in line.wrapped_lines().iter().enumerate() {
            // With affinity the boundary offset closes the current row instead of opening the
            // next one, so the range is matched inclusively.
            let matches =
                range.contains(&local_offset) || (line_end_affinity && local_offset == range.end);
            if matches {
                return WrapDisplayPoint::new(
                    wrapped_row + ix,
                    ix,
                    local_offset.saturating_sub(range.start),
                );
            }
        }

        // Otherwise return the eof of the line.
        let last_range = line.wrapped_lines().last().unwrap_or(0..0);
        let ix = line.lines_len().saturating_sub(1);
        return WrapDisplayPoint::new(wrapped_row + ix, ix, last_range.len());
    }

    /// Return byte offset in the text from the given display point (with soft wrap).
    ///
    /// Panics if the `point.row` is out of bounds.
    pub(crate) fn display_point_to_offset(&self, point: WrapDisplayPoint) -> usize {
        if self.flat {
            if point.row >= self.text.lines_len() {
                return self.text.len();
            }
            let len = self.text.line_len(point.row);
            return self.text.line_start_offset(point.row) + point.column.min(len);
        }
        // Seek to wrap row `point.row`
        let mut cursor = self.lines.cursor::<Dimensions<WrapRows, BufferRows>>(&());
        cursor.seek(&WrapRows(point.row), Bias::Right);
        let Some(line) = cursor.item() else {
            return self.text.len();
        };
        let wrapped_row = cursor.start().0.0;
        let row = cursor.start().1.0;

        let line_start = self.text.line_start_offset(row);
        let local_row = point.row.saturating_sub(wrapped_row);
        if let Some(range) = line.wrapped_lines().get(local_row) {
            line_start + (range.start + point.column).min(range.end)
        } else {
            // If not found, return the end of the line.
            line_start + line.len()
        }
    }

    pub(crate) fn display_point_to_point(&self, point: WrapDisplayPoint) -> TreeSitterPoint {
        let offset = self.display_point_to_offset(point);
        self.text.offset_to_point(offset)
    }

    pub(crate) fn point_to_display_point(&self, point: TreeSitterPoint) -> WrapDisplayPoint {
        let offset = self.text.point_to_offset(point);
        self.offset_to_display_point(offset)
    }
}

/// A display point within the soft-wrapped text.
///
/// This represents a position in the text after soft-wrapping,
/// with an additional `local_row` field tracking the wrap line
/// within the original buffer line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WrapDisplayPoint {
    /// The 0-based soft wrapped row index in the text.
    pub row: usize,
    /// The 0-based row index in local line (include first line).
    ///
    /// This value only valid when return from [`TextWrapper::offset_to_display_point`], otherwise it will be ignored.
    pub local_row: usize,
    /// The 0-based column byte index in the display line (with soft wrap).
    pub column: usize,
}

impl WrapDisplayPoint {
    pub(crate) fn new(row: usize, local_row: usize, column: usize) -> Self {
        Self {
            row,
            local_row,
            column,
        }
    }
}

/// The layout info of a line with soft wrapped lines.
pub(crate) struct LineLayout {
    /// Total bytes length of this line.
    len: usize,
    /// The soft wrapped lines of this line (Include the first line).
    pub(crate) wrapped_lines: SmallVec<[InputLine; 1]>,
    /// Extra left offset applied to continuation wrapped lines, used to reserve the first line's
    /// indentation when [`WrappingIndent::Same`] is used.
    pub(crate) wrap_indent: Pixels,
    pub(crate) longest_width: Pixels,
    pub(crate) whitespace_indicators: Option<WhitespaceIndicators>,
    /// Whitespace indicators: (line_index, x_position, is_tab)
    pub(crate) whitespace_chars: Vec<(usize, Pixels, bool)>,
    /// Whether any run of this line carries a background color, so [`Self::paint_background`]
    /// can skip the glyph walk for the common case of a line without highlights.
    has_background: bool,
    /// lumiStudio 8차 E: 이 줄의 글자 배율(행 높이 = 줄 높이 × 배율, 1 = 예전).
    pub(crate) row_scale: f32,
}

impl LineLayout {
    pub(crate) fn new() -> Self {
        Self {
            row_scale: 1.,
            len: 0,
            longest_width: px(0.),
            wrapped_lines: SmallVec::new(),
            wrap_indent: px(0.),
            whitespace_chars: Vec::new(),
            whitespace_indicators: None,
            has_background: false,
        }
    }

    /// Record whether any run of this line carries a background color.
    pub(crate) fn with_background(mut self, has_background: bool) -> Self {
        self.has_background = has_background;
        self
    }

    /// lumiStudio 8차 E: 글자 배율(행 높이 = 줄 높이 × 배율).
    pub(crate) fn row_scale(mut self, scale: f32) -> Self {
        self.row_scale = if scale > 0. { scale } else { 1. };
        self
    }

    /// lumiStudio 8차 E: 이 줄 행 하나의 높이.
    #[inline]
    pub(crate) fn row_height(&self, line_height: Pixels) -> Pixels {
        if self.row_scale == 1. { line_height } else { line_height * self.row_scale }
    }

    /// Set the left offset reserved for continuation wrapped lines.
    pub(crate) fn wrap_indent(mut self, wrap_indent: Pixels) -> Self {
        self.wrap_indent = wrap_indent;
        self
    }

    /// The pixel indent applied to the given visual line, relative to the line's
    /// leading text. Only continuation lines (index > 0) are indented.
    #[inline]
    fn line_indent(&self, line_index: usize) -> Pixels {
        if line_index == 0 {
            px(0.)
        } else {
            self.wrap_indent
        }
    }

    pub(crate) fn lines(mut self, wrapped_lines: SmallVec<[ShapedLine; 1]>) -> Self {
        self.set_wrapped_lines(wrapped_lines);
        self
    }

    pub(crate) fn set_wrapped_lines(&mut self, wrapped_lines: SmallVec<[ShapedLine; 1]>) {
        self.len = wrapped_lines.iter().map(|l| l.len).sum();
        let width = wrapped_lines
            .iter()
            .map(|l| l.width)
            .max()
            .unwrap_or_default();
        self.longest_width = width;
        self.wrapped_lines = wrapped_lines.into_iter().map(InputLine::from).collect();
    }

    pub(crate) fn inline_lines(mut self, lines: SmallVec<[InputLine; 1]>) -> Self {
        self.len = lines.iter().map(|line| line.len).sum();
        self.longest_width = lines
            .iter()
            .map(|line| line.width)
            .max()
            .unwrap_or_default();
        self.wrapped_lines = lines;
        self
    }

    pub(crate) fn with_whitespaces(mut self, indicators: Option<WhitespaceIndicators>) -> Self {
        self.whitespace_indicators = indicators;
        let Some(indicators) = self.whitespace_indicators.as_ref() else {
            return self;
        };

        let space_indicator_offset = indicators.space.width.half();

        for (line_index, wrapped_line) in self.wrapped_lines.iter().enumerate() {
            for (relative_offset, c) in wrapped_line.text.char_indices() {
                if matches!(c, ' ' | '\t') {
                    let is_tab = c == '\t';
                    let start_x = wrapped_line.x_for_index(relative_offset);
                    let end_x = wrapped_line.x_for_index(relative_offset + c.len_utf8());
                    // Center the indicator in the actual character's space
                    let x_position = if c == ' ' {
                        (start_x + end_x).half() - space_indicator_offset
                    } else {
                        start_x
                    };

                    self.whitespace_chars.push((line_index, x_position, is_tab));
                }
            }
        }
        self
    }

    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// Get the position (x, y) for the given index in this line layout.
    ///
    /// - The `offset` is a local byte index in this line layout.
    /// - When `line_end_affinity` is true, an offset at a soft wrap boundary is placed at
    ///   the end of the current visual line rather than the start of the next one.
    /// - The return value is relative to the top-left corner of this line layout, start from (0, 0)
    pub(crate) fn position_for_index(
        &self,
        offset: usize,
        last_layout: &LastLayout,
        line_end_affinity: bool,
    ) -> Option<Point<Pixels>> {
        let mut acc_len = 0;
        let mut offset_y = px(0.);

        let x_offset = last_layout.alignment_offset(self.longest_width);

        for (i, line) in self.wrapped_lines.iter().enumerate() {
            let is_last = i + 1 == self.wrapped_lines.len();

            let matches = if line.len == 0 {
                // Empty visual lines still own their boundary offset.
                offset == acc_len
            } else if is_last || line_end_affinity {
                // Inclusive: cursor can sit at end of this visual line.
                offset >= acc_len && offset <= acc_len + line.len
            } else {
                // Exclusive: boundary offset belongs to the next visual line.
                offset >= acc_len && offset < acc_len + line.len
            };

            if matches {
                let x = line.x_for_index(offset.saturating_sub(acc_len))
                    + x_offset
                    + self.line_indent(i);
                return Some(point(x, offset_y));
            }

            // Always advance by actual line length. The last line gets +1 so the
            // cursor can be placed after the final character.
            acc_len += if is_last { line.len + 1 } else { line.len };
            offset_y += self.row_height(last_layout.line_height);
        }

        None
    }

    /// Get the closest index for the given x in this line layout.
    ///
    /// This ignores y, so it only makes sense for a layout that is known to occupy a single
    /// visual line. Wrapped layouts must use [`Self::closest_index_for_position`], which also
    /// reports the caret affinity that a wrap boundary needs.
    pub(crate) fn closest_index_for_x(&self, x: Pixels, last_layout: &LastLayout) -> usize {
        let mut acc_len = 0;
        let x_offset = last_layout.alignment_offset(self.longest_width);
        let x = x - x_offset;

        for (i, line) in self.wrapped_lines.iter().enumerate() {
            let line_indent = self.line_indent(i);
            if x <= line_indent + line.width {
                return acc_len + line.closest_index_for_x(x - line_indent);
            }
            acc_len += line.len;
        }

        acc_len
    }

    /// Resolve `pos` to the wrapped sub-line under it.
    ///
    /// Returns the sub-line index, the byte offset that sub-line starts at within this line
    /// layout, and `pos.x` translated into that sub-line's own coordinate space.
    fn wrapped_line_at(
        &self,
        pos: Point<Pixels>,
        last_layout: &LastLayout,
    ) -> Option<(usize, usize, Pixels)> {
        let mut offset = 0;
        let mut line_top = px(0.);
        let x_offset = last_layout.alignment_offset(self.longest_width);

        for (i, line) in self.wrapped_lines.iter().enumerate() {
            let line_bottom = line_top + self.row_height(last_layout.line_height);
            if pos.y >= line_top && pos.y < line_bottom {
                return Some((i, offset, pos.x - x_offset - self.line_indent(i)));
            }

            offset += line.len;
            line_top = line_bottom;
        }

        None
    }

    /// Get the index for the given position (x, y) in this line layout.
    ///
    /// The `pos` is relative to the top-left corner of this line layout, start from (0, 0).
    ///
    /// Returns a local byte index in this line layout (start from 0) together with the caret
    /// affinity to use for it: `true` when the index landed on the wrap boundary of a non-final
    /// sub-line. That boundary offset is shared by the end of one visual line and the start of
    /// the next, so the affinity is what tells [`Self::position_for_index`] which of the two the
    /// caret belongs to. Without it a click past the last glyph of a wrapped line would put a
    /// visible caret on the following line.
    pub(crate) fn closest_index_for_position(
        &self,
        pos: Point<Pixels>,
        last_layout: &LastLayout,
    ) -> Option<(usize, bool)> {
        let (i, offset, x) = self.wrapped_line_at(pos, last_layout)?;
        let line = &self.wrapped_lines[i];
        let ix = line.closest_index_for_x(x);
        let line_end_affinity = i + 1 < self.wrapped_lines.len() && ix == line.len;

        Some((offset + ix, line_end_affinity))
    }

    /// How many columns the given position sits past the end of the line under it.
    ///
    /// Past the end of a line there is no glyph to hit-test against, so a position out
    /// there resolves to the line end and loses how far right it really was. The extra
    /// distance is reported here in whole spaces, letting a columnar selection keep its
    /// width over a short row. Only the final visual line of a wrapped layout has that
    /// trailing space; a continuation line ends at a wrap boundary, where the next glyph
    /// merely lives on the following row.
    ///
    /// The `pos` is relative to the top-left corner of this line layout, start from (0, 0).
    pub(crate) fn columns_past_line_end(
        &self,
        pos: Point<Pixels>,
        last_layout: &LastLayout,
    ) -> usize {
        let Some((i, _, x)) = self.wrapped_line_at(pos, last_layout) else {
            return 0;
        };

        if i + 1 < self.wrapped_lines.len() || last_layout.space_width <= px(0.) {
            return 0;
        }

        let past_end = x - self.wrapped_lines[i].width;
        if past_end <= px(0.) {
            return 0;
        }

        (past_end / last_layout.space_width).round() as usize
    }

    pub(crate) fn index_for_position(
        &self,
        pos: Point<Pixels>,
        last_layout: &LastLayout,
    ) -> Option<usize> {
        let (i, offset, x) = self.wrapped_line_at(pos, last_layout)?;

        Some(offset + self.wrapped_lines[i].index_for_x(x)?)
    }

    pub(crate) fn size(&self, line_height: Pixels) -> Size<Pixels> {
        let width = self
            .wrapped_lines
            .iter()
            .enumerate()
            .map(|(ix, line)| line.width + self.line_indent(ix))
            .max()
            .unwrap_or(self.longest_width);
        size(width, self.wrapped_lines.len() * self.row_height(line_height))
    }

    /// Paint only the glyph background quads of this line.
    ///
    /// gpui's [`ShapedLine::paint`] does not draw backgrounds, so every line painted with
    /// [`Self::paint`] needs this called first, with the same origin and align width.
    pub(crate) fn paint_background(
        &self,
        pos: Point<Pixels>,
        line_height: Pixels,
        text_align: TextAlign,
        align_width: Option<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Painting a background walks every glyph and pushes a scene layer, so skip the
        // whole pass for lines that have no background color to paint.
        if !self.has_background {
            return;
        }
        let line_height = self.row_height(line_height);

        for (ix, line) in self.wrapped_lines.iter().enumerate() {
            _ = line.paint_background(
                pos + point(self.line_indent(ix), ix * line_height),
                line_height,
                text_align,
                align_width,
                window,
                cx,
            );
        }
    }

    pub(crate) fn paint(
        &self,
        pos: Point<Pixels>,
        line_height: Pixels,
        text_align: TextAlign,
        align_width: Option<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let line_height = self.row_height(line_height);
        for (ix, line) in self.wrapped_lines.iter().enumerate() {
            _ = line.paint(
                pos + point(self.line_indent(ix), ix * line_height),
                line_height,
                text_align,
                align_width,
                window,
                cx,
            );
        }

        // Paint whitespace indicators
        if let Some(indicators) = self.whitespace_indicators.as_ref() {
            for (line_index, x_position, is_tab) in &self.whitespace_chars {
                let invisible = if *is_tab {
                    indicators.tab.clone()
                } else {
                    indicators.space.clone()
                };

                let origin = point(
                    pos.x + *x_position + self.line_indent(*line_index),
                    pos.y + *line_index as f32 * line_height,
                );

                _ = invisible.paint(origin, line_height, text_align, align_width, window, cx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    #[cfg(target_os = "linux")]
    use gpui::TestAppContext;
    use gpui::{Boundary, FontFeatures, FontStyle, FontWeight, px};

    #[cfg(target_os = "linux")]
    fn shaped_width(text: &str, font: &Font, font_size: Pixels, cx: &App) -> Pixels {
        gpui::WindowTextSystem::new(cx.text_system().clone())
            .layout_line(
                text,
                font_size,
                &[gpui::TextRun {
                    len: text.len(),
                    font: font.clone(),
                    color: gpui::black(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                }],
                None,
            )
            .width
    }

    // Linux exposes its native text engine without creating a desktop window.
    // macOS platform creation requires the main thread, and Windows headless
    // mode uses NoopTextSystem rather than native shaping.
    #[cfg(target_os = "linux")]
    fn shaping_test_context() -> TestAppContext {
        let platform = gpui_platform::current_platform(true);
        TestAppContext::build_with_text_system(
            gpui::TestDispatcher::new(0),
            None,
            platform.text_system(),
        )
    }

    /// 글자 폭 합으로 끊는 큰 문서 길은 글자 폭이 더해지는 글꼴에서 정확한 길과 같은 자리를 고른다.
    #[test]
    fn table_wrap_matches_measured_wrap_for_additive_widths() {
        let w = |c: char| if c.is_ascii() { 7.0f32 } else { 13.0 };
        let measure = |t: &str| px(t.chars().map(w).sum::<f32>());
        let samples = [
            "짧은 줄",
            "하나님이 천지를 창조하시니라 땅이 혼돈하고 공허하며 흑암이 깊음 위에 있고 하나님의 영은 수면 위에 운행하시니라",
            "    들여쓴 줄 indented line with many words that must wrap somewhere around here ok 한글도 섞어서 계속 이어 씁니다",
            "averyveryverylongwordwithoutanybreakopportunitiesatalleverythingisoneblockofletters1234567890abcdefghijklmnopqrstuvwxyz",
            "가나다라마바사아자차카타파하 가나다라마바사아자차카타파하 가나다라마바사아자차카타파하 가나다라마바사아자차카타파하",
        ];
        for indent in [WrappingIndent::None, WrappingIndent::Same] {
            for width in [60.0f32, 130.0, 200.0, 333.0, 800.0] {
                for text in samples {
                    let exact = measured_wrap_boundaries(text, px(width), indent, 0, measure);
                    let mut cw = w;
                    let table = table_wrap_boundaries(text, width, indent, 0, &mut cw);
                    let a: Vec<usize> = exact.iter().map(|b| b.ix).collect();
                    let b: Vec<usize> = table.iter().map(|b| b.ix).collect();
                    assert_eq!(a, b, "{indent:?} width={width} {text:?}");
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn production_wrap_keeps_shaped_cjk_latin_boundary_during_edits() {
        let cx = shaping_test_context();
        cx.update(|cx| {
            let font = test_font();
            let font_size = px(14.);
            let prefix = "abcd的";
            let width = shaped_width(prefix, &font, font_size, cx);
            assert!(shaped_width("abcd的s", &font, font_size, cx) > width);
            let mut wrapper = TextWrapper::new(font.clone(), font_size, Some(width));
            let mut previous = Rope::new();

            for value in ["abcd的", "abcd的s", "abcd的ss", "abcd的s", "abcd的"] {
                let text = Rope::from(value);
                let start = previous.len().min(text.len());
                let inserted = Rope::from(text.slice(start..).to_string());
                wrapper.update(&text, &(start..previous.len()), &inserted, cx);
                let expected = if value.ends_with('s') {
                    vec![0..prefix.len(), prefix.len()..value.len()]
                } else {
                    vec![0..prefix.len()]
                };
                assert_eq!(wrapper.line(0).unwrap().wrapped_lines().to_vec(), expected);
                for range in wrapper.line(0).unwrap().wrapped_lines().iter() {
                    assert!(shaped_width(&value[range.clone()], &font, font_size, cx) <= width);
                }
                assert_eq!(
                    wrapper.offset_to_display_point(value.len()).row,
                    usize::from(value.ends_with('s'))
                );
                previous = text;
            }
        });
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn production_wrap_preserves_words_and_complete_graphemes() {
        let cx = shaping_test_context();
        cx.update(|cx| {
            let font = test_font();
            let font_size = px(14.);
            for (value, prefix) in [("hello world", "hello "), ("a👩‍💻b", "a👩‍💻")] {
                // Either complete row must fit even when the native font makes
                // the second word wider than the first word and its space.
                let width = shaped_width(prefix, &font, font_size, cx).max(shaped_width(
                    &value[prefix.len()..],
                    &font,
                    font_size,
                    cx,
                ));
                assert!(shaped_width(value, &font, font_size, cx) > width);
                let text = Rope::from(value);
                let mut wrapper = TextWrapper::new(font.clone(), font_size, Some(width));
                wrapper.update(&text, &(0..0), &text, cx);
                assert_eq!(
                    wrapper.line(0).unwrap().wrapped_lines().to_vec(),
                    [0..prefix.len(), prefix.len()..value.len()]
                );
                for range in wrapper.line(0).unwrap().wrapped_lines().iter() {
                    assert!(shaped_width(&value[range.clone()], &font, font_size, cx) <= width);
                }
            }
        });
    }

    #[test]
    fn measured_wrap_keeps_cjk_latin_boundary_stable_during_edits() {
        let measure = |text: &str| {
            px(text
                .chars()
                .map(|c| if c.is_ascii() { 1. } else { 2. })
                .sum())
        };
        let mut wrapper = TextWrapper::new(gpui::font("Arial"), px(14.), Some(px(6.)));
        let mut previous = Rope::new();
        for value in ["abcd的", "abcd的s", "abcd的ss", "abcd的s", "abcd的"] {
            let text = Rope::from(value);
            let start = previous.len().min(text.len());
            let inserted = Rope::from(text.slice(start..).to_string());
            wrapper._update(
                &text,
                &(start..previous.len()),
                &inserted,
                &mut |line, width, _| {
                    measured_wrap_boundaries(line, width, WrappingIndent::None, 0, measure)
                },
            );
            let expected = if value.ends_with('s') {
                vec![0..7, 7..value.len()]
            } else {
                vec![0..7]
            };
            assert_eq!(wrapper.line(0).unwrap().wrapped_lines().to_vec(), expected);
            let cursor = wrapper.offset_to_display_point(value.len());
            assert_eq!(cursor.row, usize::from(value.ends_with('s')));
            previous = text;
        }
    }

    #[test]
    fn measured_wrap_preserves_words_graphemes_and_indentation() {
        let wrap = |text: &str, width, indent| {
            measured_wrap_boundaries(text, px(width), indent, 0, |s| {
                px(s.graphemes(true).count() as f32)
            })
            .into_iter()
            .map(|b| b.ix)
            .collect::<Vec<_>>()
        };
        assert_eq!(wrap("hello world", 8., WrappingIndent::None), vec![6]);
        assert_eq!(wrap("a👩‍💻b", 2., WrappingIndent::None), vec!["a👩‍💻".len()]);
        assert_eq!(wrap("  abcdefgh", 5., WrappingIndent::Same), vec![5, 8]);
        assert_eq!(wrap("  abcdefgh", 5., WrappingIndent::None), vec![2, 7]);
        assert!(wrap("", 0., WrappingIndent::None).is_empty());
        assert_eq!(wrap("abc", 0., WrappingIndent::None), vec![1, 2]);
        // Closing punctuation stays with the preceding Chinese character.
        assert_eq!(wrap("你好，世界", 2., WrappingIndent::None), vec![3, 9]);
    }

    /// lumiStudio (2026-11-19): 앱이 정한 줄별 들여쓰기(`hang` 바이트)도 이어지는 행 들여쓰기로 센다(정확한 길·표 길 같은 답).
    /// 0 은 예전(공백만 — 이제 탭도)과 같고, `WrappingIndent::None` 은 `hang` 과 무관하게 들여쓰지 않는다. 줄 앞 공백·탭이 더 길면 그쪽.
    #[test]
    fn hang_indent_extends_the_continuation_indent() {
        let unit = |s: &str| px(s.chars().count() as f32);
        let both = |text: &str, width: f32, indent, hang: usize| {
            let exact: Vec<(usize, u32)> =
                measured_wrap_boundaries(text, px(width), indent, hang, unit).into_iter().map(|b| (b.ix, b.next_indent)).collect();
            let mut one = |_: char| 1.0f32;
            let table: Vec<(usize, u32)> =
                table_wrap_boundaries(text, width, indent, hang, &mut one).into_iter().map(|b| (b.ix, b.next_indent)).collect();
            assert_eq!(exact, table, "{text:?} {hang}");
            exact
        };
        let quote = "> > aaaa bbbb cccc";
        // 기본: `>` 는 들여쓰기가 아니다
        assert!(both(quote, 9., WrappingIndent::Same, 0).iter().all(|(_, n)| *n == 0));
        // `> > ` 네 바이트를 주면 들여쓰기 — 이어지는 행은 폭 9 - 4 = 5 에 맞춰 끊긴다
        let got = both(quote, 9., WrappingIndent::Same, 4);
        assert!(!got.is_empty() && got.iter().all(|(_, n)| *n == 4), "{got:?}");
        assert_eq!(got.iter().map(|(ix, _)| *ix).collect::<Vec<_>>(), vec![9, 14]);
        // 목록 표지·번호·할 일 상자(글자 집합으로 못 가르는 것)도 앱이 준 길이대로
        assert!(both("1. aaaa bbbb cccc", 8., WrappingIndent::Same, 3).iter().all(|(_, n)| *n == 3));
        assert!(both("- [ ] aaaa bbbb cccc", 10., WrappingIndent::Same, 6).iter().all(|(_, n)| *n == 6));
        // 공백 들여쓰기가 더 길면 그쪽, 앞 공백 + 표지는 앱이 준 길이(공백 포함)
        assert!(both("    aaaa bbbb cccc", 10., WrappingIndent::Same, 2).iter().all(|(_, n)| *n == 4));
        assert!(both("  - aaaa bbbb cccc", 9., WrappingIndent::Same, 4).iter().all(|(_, n)| *n == 4));
        // 들여쓰기 없음 모드는 보지 않는다
        assert!(both(quote, 9., WrappingIndent::None, 4).iter().all(|(_, n)| *n == 0));
        // 줄 길이를 넘는 값·글자 중간 값은 줄 안 글자 경계로 줄인다
        assert_eq!(indent_prefix("가나 다", WrappingIndent::Same, 4), (1, 3));
        assert_eq!(indent_prefix("- a", WrappingIndent::Same, 99), (3, 3));
    }

    /// lumiStudio (2026-11-19): 줄 앞 탭도 이어지는 행 들여쓰기 — 폭은 탭 글자의 실제 폭(정확한 길은 잰 폭, 표 길은 글자 폭 표)으로.
    #[test]
    fn leading_tabs_indent_continuation_rows() {
        // 탭 = 4, 그 밖 = 1
        let w = |c: char| if c == '\t' { 4.0f32 } else { 1.0 };
        let measure = |s: &str| px(s.chars().map(w).sum::<f32>());
        let text = "\taaaa bbbb cccc";
        let exact: Vec<(usize, u32)> =
            measured_wrap_boundaries(text, px(10.), WrappingIndent::Same, 0, measure).into_iter().map(|b| (b.ix, b.next_indent)).collect();
        let mut cw = w;
        let table: Vec<(usize, u32)> =
            table_wrap_boundaries(text, 10., WrappingIndent::Same, 0, &mut cw).into_iter().map(|b| (b.ix, b.next_indent)).collect();
        assert_eq!(exact, table);
        // 첫 행 `\taaaa ` (폭 9), 이어지는 행은 탭 폭 4 를 빼고 6 → `bbbb ` · `cccc` 마다 한 행, 들여쓰기 한 글자(탭)
        assert_eq!(exact, vec![(6, 1), (11, 1)]);
        // 공백 + 탭 섞임도 앞부분 전체
        assert_eq!(indent_prefix(" \t x", WrappingIndent::Same, 0), (3, 3));
        // 들여쓰기 없음은 탭도 보지 않는다
        assert_eq!(indent_prefix("\tx", WrappingIndent::None, 0), (0, 0));
    }

    /// lumiStudio (2026-11-19): 탭은 줄 처음부터의 자리에서 다음 탭 위치까지 폭(tab_stops.rs) — 바이트 범위로 재는 정확한 길과 글자 폭
    /// 표 길이 같은 곳에서 끊는다.
    #[test]
    fn tab_stops_wrap_the_same_in_measured_and_table_paths() {
        use super::super::tab_stops::with_tabs;
        // 글자 1, 탭 위치 간격 4: `ab\tcd\tef gh ij` → 탭 폭 2·2
        let text = "ab\tcd\tef gh ij kl";
        let unit = |r: Range<usize>| px(text[r].chars().count() as f32);
        let tabs = with_tabs(text, &[], px(4.), unit);
        assert_eq!(tabs, vec![(2..3, px(2.)), (5..6, px(2.))]);
        let measure = |r: Range<usize>| {
            let mut w = px(0.);
            let mut at = r.start;
            for (t, tw) in tabs.iter().filter(|(t, _)| t.start >= r.start && t.end <= r.end) {
                w += unit(at..t.start) + *tw;
                at = t.end;
            }
            w + unit(at..r.end)
        };
        let exact: Vec<(usize, u32)> =
            measured_wrap_boundaries_by(text, px(10.), WrappingIndent::Same, 0, measure).into_iter().map(|b| (b.ix, b.next_indent)).collect();
        let mut one = |_: char| 1.0f32;
        let table: Vec<(usize, u32)> = table_wrap_boundaries_tabs(text, 10., WrappingIndent::Same, 0, 4., &mut one)
            .into_iter()
            .map(|b| (b.ix, b.next_indent))
            .collect();
        // `ab\tcd\tef` 가 폭 10 에 꽉 차고 뒤 공백은 넘친다 → 끊을 수 있는 마지막 자리(두 번째 탭 뒤, 바이트 6) — 둘 다 같은 자리
        assert_eq!(exact, table);
        assert_eq!(exact.first().map(|b| b.0), Some(6));
        // 탭 위치 간격 0 이면 예전처럼 탭도 글자 폭 표대로(1)
        let old: Vec<usize> = table_wrap_boundaries_tabs(text, 10., WrappingIndent::Same, 0, 0., &mut one).into_iter().map(|b| b.ix).collect();
        let mut one2 = |_: char| 1.0f32;
        let legacy: Vec<usize> = table_wrap_boundaries(text, 10., WrappingIndent::Same, 0, &mut one2).into_iter().map(|b| b.ix).collect();
        assert_eq!(old, legacy);
    }

    /// lumiStudio (2026-11-19): 인라인 요소가 든 줄의 들여쓰기 — 요소 폭 + 글자 폭을 공백 칸으로 올림, 걸친 요소는 그 앞에서 자른다.
    #[test]
    fn element_line_indent_counts_element_widths() {
        let unit = |s: &str| px(s.chars().count() as f32 * 10.);
        let same = WrappingIndent::Same;
        // `> ` 칸(폭 25 = 2.5칸 → 3칸), 글자 두 개
        assert_eq!(element_line_indent("> abc", &[(0..2, px(25.))], same, 2, unit), Some((2, 3)));
        // 앞 공백 두 칸 + 칸 → 더 비울 칸은 공백 뒤만
        assert_eq!(element_line_indent("  > abc", &[(2..4, px(20.))], same, 4, unit), Some((4, 2)));
        // 칸 없는 겹친 인용(글자 그대로)
        assert_eq!(element_line_indent("> > abc", &[(5..6, px(0.))], same, 4, unit), Some((4, 4)));
        // 목록 표지 칸(• 한 칸) + 빈칸
        assert_eq!(element_line_indent("- abc", &[(0..1, px(10.))], same, 2, unit), Some((2, 2)));
        // 앞부분 끝에 걸친 요소는 그 앞에서 자른다 → 공백뿐이면 예전 길
        assert_eq!(element_line_indent("> abc", &[(0..3, px(30.))], same, 2, unit), None);
        // 앱 들여쓰기 없음·들여쓰기 없음 모드·공백뿐 → 예전 길
        assert_eq!(element_line_indent("> abc", &[(0..2, px(20.))], same, 0, unit), None);
        assert_eq!(element_line_indent("> abc", &[(0..2, px(20.))], WrappingIndent::None, 2, unit), None);
        assert_eq!(element_line_indent("  abc", &[(2..3, px(20.))], same, 0, unit), None);
        // 줄 앞 탭(앱 들여쓰기 없이도): 탭 폭(여기선 한 글자 10)을 칸으로
        assert_eq!(element_line_indent("\tabc",&[(2..3, px(20.))], same, 0, unit), Some((1, 1)));
    }

    /// 표 길을 쓰는 조건: 큰 글 전체, 또는 큰 덩어리 다시 감기만. 작은 편집은 정확한 길.
    #[test]
    fn width_table_only_for_big_text_or_big_rewrap() {
        // 100 KiB 글에서 한 글자 고치기 → 정확한 길
        assert!(!use_width_table(100 * 1024, 1));
        // 같은 글 폭 변경(update_all: 글 전체를 다시 감음) → 표 길
        assert!(use_width_table(100 * 1024, 100 * 1024));
        // 32 KiB 이하 글의 폭 변경 → 정확한 길(예전과 같음)
        assert!(!use_width_table(32 * 1024, 32 * 1024));
        // 큰 붙여 넣기 → 표 길
        assert!(use_width_table(40 * 1024, 33 * 1024));
        // 256 KiB 넘는 글은 작은 편집도 표 길(예전과 같음)
        assert!(use_width_table(262_145, 1));
    }

    /// 한글·영문 섞임, 탭, 전각 글자: 표 길로 끊은 조각은 빈틈·겹침 없이 줄을 덮고, 조각마다 폭 안에 들어간다
    /// (폭보다 넓은 자소 하나는 제 줄을 차지한다). 끊는 자리는 늘 자소 묶음 경계다.
    #[test]
    fn table_wrap_mixed_scripts_tabs_fullwidth_never_clip() {
        fn w(c: char) -> f32 {
            match c {
                '\t' => 28.0,
                c if c.is_ascii() => 7.0,
                '\u{3000}'..='\u{303F}' | '\u{FF01}'..='\u{FF60}' => 14.0,
                _ => 13.0,
            }
        }
        let samples = [
            "SELECT 이름, 주소 FROM 고객 WHERE 지역 = '서울' AND 나이 > 30 ORDER BY 이름 한글과 English 가 섞인 줄",
            "\t탭으로\t나눈\tcolumns\tand\t값\t들이\t이어지는\t줄입니다\tok",
            "ＡＢＣ　전각　글자와　ｆｕｌｌｗｉｄｔｈ　문자，　그리고　반각 half width 가　섞임。",
            "    들여쓴 줄 with\ttab 과 전각　공백 그리고 아주긴낱말아주긴낱말아주긴낱말아주긴낱말아주긴낱말아주긴낱말",
            "a👩‍💻b 가ᄀᆞ 결합 글자 é 와 이모지 👨‍👩‍👧 섞임 1234567890 abcdefghij",
        ];
        for indent in [WrappingIndent::None, WrappingIndent::Same] {
            for width in [40.0f32, 61.0, 97.0, 150.0, 333.0] {
                for text in samples {
                    let bounds = table_wrap_boundaries(text, width, indent, 0, &mut w);
                    let graphemes: Vec<usize> = text.grapheme_indices(true).map(|(i, _)| i).collect();
                    let indent_w: f32 = if indent == WrappingIndent::Same {
                        text.chars().take_while(|&c| c == ' ' || c == '\t').map(w).sum()
                    } else {
                        0.0
                    };
                    let mut cuts: Vec<usize> = bounds.iter().map(|b| b.ix).collect();
                    cuts.push(text.len());
                    let mut start = 0;
                    for (k, &end) in cuts.iter().enumerate() {
                        assert!(end > start, "빈 조각·겹침 {indent:?} {width} {text:?}");
                        assert!(
                            end == text.len() || graphemes.binary_search(&end).is_ok(),
                            "자소 중간에서 끊음 {end} {text:?}"
                        );
                        let piece = &text[start..end];
                        let avail = if k == 0 { width } else { width - indent_w };
                        let pw: f32 = piece.chars().map(w).sum();
                        // 줄 끝 공백은 끊는 자리 뒤에 매달릴 수 있다(정확한 길과 같은 규칙)
                        let shown: f32 = piece.trim_end_matches([' ', '\u{3000}']).chars().map(w).sum();
                        let one_grapheme = piece.graphemes(true).count() == 1;
                        assert!(
                            shown <= avail + 0.001 || one_grapheme,
                            "폭 넘침 {indent:?} width={width} piece={piece:?} ({pw})"
                        );
                        start = end;
                    }
                    assert_eq!(start, text.len());
                }
            }
        }
    }

    /// 줄이 2048개를 넘으면 문자열을 한 번 펴서 훑는 길을 쓴다: 줄마다 로프를 찾는 길과 같은 결과여야 한다.
    #[test]
    fn linear_scan_matches_per_row_lookup_for_many_lines() {
        let font = gpui::Font {
            family: "Arial".into(),
            weight: FontWeight::default(),
            style: FontStyle::Normal,
            features: FontFeatures::default(),
            fallbacks: None,
        };
        let build = |rows: usize| {
            let mut t = String::new();
            for i in 0..rows {
                t.push_str(&"가나다 abc ".repeat(i % 7));
                if i % 11 == 0 {
                    t.push(char::from(13u8));
                }
                t.push(char::from(10u8));
            }
            Rope::from(t)
        };
        // 4 글자마다 끊는 가짜 끊기: 줄마다 끊김이 다르다
        fn fake(line: &str, _w: Pixels, start: usize) -> Vec<Boundary> {
            line.char_indices()
                .skip(4)
                .step_by(4)
                .map(|(ix, _)| Boundary { ix, next_indent: (start % 3) as u32 })
                .collect()
        }
        let small = build(2000);
        let big = build(2100);
        for text in [&small, &big] {
            let mut w = TextWrapper::new(font.clone(), px(14.), Some(px(100.)));
            w._update(text, &(0..text.len()), text, &mut fake);
            let mut offset = 0;
            let t = text.to_string();
            for (row, item) in w.iter_lines().enumerate() {
                let line = t[offset..].split(char::from(10u8)).next().unwrap();
                assert_eq!(item.len(), line.len(), "row {row}");
                let expected: Vec<usize> = fake(line, px(100.), offset).iter().map(|b| b.ix).collect();
                let got: Vec<usize> = item.wrapped_lines().iter().skip(1).map(|r| r.start).collect();
                assert_eq!(got, expected, "row {row}");
                offset += line.len() + 1;
            }
        }
    }

    #[test]
    fn test_update() {
        let font = gpui::Font {
            family: "Arial".into(),
            weight: FontWeight::default(),
            style: FontStyle::Normal,
            features: FontFeatures::default(),
            fallbacks: None,
        };

        let mut wrapper = TextWrapper::new(font, px(14.), None);
        let mut text = Rope::from(
            "Hello, 世界!\r\nThis is second line.\nThis is third line.\n这里是第 4 行。",
        );

        fn fake_wrap_line(_line: &str, _wrap_width: Pixels, _: usize) -> Vec<Boundary> {
            vec![]
        }

        #[track_caller]
        fn assert_wrapper_lines(text: &Rope, wrapper: &TextWrapper, expected_lines: &[&[&str]]) {
            let mut actual_lines = vec![];
            let mut offset = 0;
            for line in wrapper.iter_lines() {
                actual_lines.push(
                    line.wrapped_lines()
                        .iter()
                        .map(|range| text.slice(offset + range.start..offset + range.end))
                        .collect::<Vec<_>>(),
                );
                // +1 \n
                offset += line.len() + 1;
            }
            assert_eq!(actual_lines, expected_lines);
        }

        wrapper._update(&text, &(0..text.len()), &text, &mut fake_wrap_line);
        assert_eq!(wrapper.lines_count(), 4);
        assert_wrapper_lines(
            &text,
            &wrapper,
            &[
                &["Hello, 世界!\r"],
                &["This is second line."],
                &["This is third line."],
                &["这里是第 4 行。"],
            ],
        );

        // Add a new text to end
        let range = text.len()..text.len();
        let new_text = "New text";
        text.replace(range.clone(), new_text);
        wrapper._update(&text, &range, &Rope::from(new_text), &mut fake_wrap_line);
        assert_eq!(
            text.to_string(),
            "Hello, 世界!\r\nThis is second line.\nThis is third line.\n这里是第 4 行。New text"
        );
        assert_eq!(wrapper.lines_count(), 4);
        assert_eq!(wrapper.lines_count(), 4);
        assert_wrapper_lines(
            &text,
            &wrapper,
            &[
                &["Hello, 世界!\r"],
                &["This is second line."],
                &["This is third line."],
                &["这里是第 4 行。New text"],
            ],
        );

        // Replace first line `Hello` to `AAA`
        let range = 0..5;
        let new_text = "AAA";
        text.replace(range.clone(), new_text);
        wrapper._update(&text, &range, &Rope::from(new_text), &mut fake_wrap_line);
        assert_eq!(
            text.to_string(),
            "AAA, 世界!\r\nThis is second line.\nThis is third line.\n这里是第 4 行。New text"
        );
        assert_eq!(wrapper.lines_count(), 4);
        assert_wrapper_lines(
            &text,
            &wrapper,
            &[
                &["AAA, 世界!\r"],
                &["This is second line."],
                &["This is third line."],
                &["这里是第 4 行。New text"],
            ],
        );

        // Remove the second line
        let start_offset = text.line_start_offset(1);
        let end_offset = text.line_end_offset(1);
        let range = start_offset..end_offset + 1;
        text.replace(range.clone(), "");
        wrapper._update(&text, &range, &Rope::from(""), &mut fake_wrap_line);
        assert_eq!(
            text.to_string(),
            "AAA, 世界!\r\nThis is third line.\n这里是第 4 行。New text"
        );
        assert_eq!(wrapper.lines_count(), 3);
        assert_wrapper_lines(
            &text,
            &wrapper,
            &[
                &["AAA, 世界!\r"],
                &["This is third line."],
                &["这里是第 4 行。New text"],
            ],
        );

        // Replace the first 2 lines to "This is a new line."
        let range = text.line_start_offset(0)..text.line_end_offset(1) + 1;
        let new_text = "This is a new line.\nThis is new line 2.\n";
        text.replace(range.clone(), new_text);
        wrapper._update(&text, &range, &Rope::from(new_text), &mut fake_wrap_line);
        assert_eq!(
            text.to_string(),
            "This is a new line.\nThis is new line 2.\n这里是第 4 行。New text"
        );
        assert_eq!(wrapper.lines_count(), 3);
        assert_wrapper_lines(
            &text,
            &wrapper,
            &[
                &["This is a new line."],
                &["This is new line 2."],
                &["这里是第 4 行。New text"],
            ],
        );

        // Add a new line at the end
        let range = text.len()..text.len();
        let new_text = "\nThis is a new line at the end.";
        text.replace(range.clone(), new_text);
        wrapper._update(&text, &range, &Rope::from(new_text), &mut fake_wrap_line);
        assert_eq!(
            text.to_string(),
            "This is a new line.\nThis is new line 2.\n这里是第 4 行。New text\nThis is a new line at the end."
        );
        assert_eq!(wrapper.lines_count(), 4);
        assert_wrapper_lines(
            &text,
            &wrapper,
            &[
                &["This is a new line."],
                &["This is new line 2."],
                &["这里是第 4 行。New text"],
                &["This is a new line at the end."],
            ],
        );

        // Add a new line at the beginning
        let range = 0..0;
        let new_text = "This is a new line at the beginning.\n";
        text.replace(range.clone(), new_text);
        wrapper._update(&text, &range, &Rope::from(new_text), &mut fake_wrap_line);
        assert_eq!(
            text.to_string(),
            "This is a new line at the beginning.\nThis is a new line.\nThis is new line 2.\n这里是第 4 行。New text\nThis is a new line at the end."
        );
        assert_eq!(wrapper.lines_count(), 5);
        assert_wrapper_lines(
            &text,
            &wrapper,
            &[
                &["This is a new line at the beginning."],
                &["This is a new line."],
                &["This is new line 2."],
                &["这里是第 4 行。New text"],
                &["This is a new line at the end."],
            ],
        );

        // Remove all to at least one line in `lines`.
        let range = 0..text.len();
        let new_text = "";
        text.replace(range.clone(), new_text);
        wrapper._update(&text, &range, &Rope::from(new_text), &mut fake_wrap_line);
        assert_eq!(text.to_string(), "");
        assert_eq!(wrapper.lines_count(), 1);
        assert_eq!(wrapper.line(0).unwrap().wrapped_lines().to_vec(), [0..0]);

        // Test update_all
        let range = 0..text.len();
        let new_text = "This is a full text.\nThis is a second line.";
        text.replace(range.clone(), new_text);
        wrapper._update(&text, &range, &text, &mut fake_wrap_line);
        assert_eq!(
            text.to_string(),
            "This is a full text.\nThis is a second line."
        );
        assert_eq!(wrapper.lines_count(), 2);
    }

    fn test_font() -> gpui::Font {
        gpui::Font {
            family: "Arial".into(),
            weight: FontWeight::default(),
            style: FontStyle::Normal,
            features: FontFeatures::default(),
            fallbacks: None,
        }
    }

    /// The longest-row summary stays exact when the previously-longest line is shrunk.
    #[test]
    fn test_longest_row_after_shrink() {
        let mut wrapper = TextWrapper::new(test_font(), px(14.), None);
        let mut text = Rope::from("aa\nthis is the longest line\nbb");
        wrapper._update(&text, &(0..text.len()), &text, &mut |_, _, _| vec![]);
        assert_eq!(wrapper.longest_row(), 1);

        // Shrink line 1 so line 2-equivalent isn't longest.
        // Make line 0 the longest now.
        let start = text.line_start_offset(0);
        let end = text.line_end_offset(0);
        let range = start..end;
        let new_text = "a very very long first line now";
        text.replace(range.clone(), new_text);
        wrapper._update(&text, &range, &Rope::from(new_text), &mut |_, _, _| vec![]);
        assert_eq!(wrapper.longest_row(), 0);
    }

    /// Editing the last line and deleting everything must keep the tree consistent.
    #[test]
    fn test_edit_last_line_and_full_delete() {
        let mut wrapper = TextWrapper::new(test_font(), px(14.), None);
        let mut text = Rope::from("one\ntwo\nthree");
        wrapper._update(&text, &(0..text.len()), &text, &mut |_, _, _| vec![]);
        assert_eq!(wrapper.lines_count(), 3);

        // Replace the last line only.
        let start = text.line_start_offset(2);
        let range = start..text.len();
        let new_text = "THREE EDITED";
        text.replace(range.clone(), new_text);
        wrapper._update(&text, &range, &Rope::from(new_text), &mut |_, _, _| vec![]);
        assert_eq!(wrapper.lines_count(), 3);
        assert_eq!(wrapper.line(2).unwrap().len(), "THREE EDITED".len());

        // Delete everything.
        let range = 0..text.len();
        text.replace(range.clone(), "");
        wrapper._update(&text, &range, &Rope::from(""), &mut |_, _, _| vec![]);
        assert_eq!(wrapper.lines_count(), 1);
        assert_eq!(wrapper.len(), 1);
        assert_eq!(wrapper.line(0).unwrap().wrapped_lines().to_vec(), [0..0]);
    }

    #[test]
    fn test_wrap_row_buffer_line_boundaries() {
        let mut wrapper = TextWrapper::new(test_font(), px(14.), None);
        wrapper.text = Rope::from("aa\nbbbb\nc");
        wrapper.lines = SumTree::from_iter(
            vec![
                LineItem::new(2, 0, smallvec::smallvec![0..2]),
                LineItem::new(4, 0, smallvec::smallvec![0..2, 2..4]),
                LineItem::new(1, 0, smallvec::smallvec![0..1]),
            ],
            &(),
        );

        assert_eq!(wrapper.lines_count(), 3);
        assert_eq!(wrapper.len(), 4);

        assert_eq!(wrapper.buffer_line_to_first_wrap_row(0), 0);
        assert_eq!(wrapper.buffer_line_to_first_wrap_row(1), 1);
        assert_eq!(wrapper.buffer_line_to_first_wrap_row(2), 3);
        assert_eq!(wrapper.buffer_line_to_first_wrap_row(3), 4);

        assert_eq!(wrapper.buffer_line_to_wrap_row_range(0), 0..1);
        assert_eq!(wrapper.buffer_line_to_wrap_row_range(1), 1..3);
        assert_eq!(wrapper.buffer_line_to_wrap_row_range(2), 3..4);
        assert_eq!(wrapper.buffer_line_to_wrap_row_range(3), 4..4);

        assert_eq!(wrapper.wrap_row_to_buffer_line(0), 0);
        assert_eq!(wrapper.wrap_row_to_buffer_line(1), 1);
        assert_eq!(wrapper.wrap_row_to_buffer_line(2), 1);
        assert_eq!(wrapper.wrap_row_to_buffer_line(3), 2);
        assert_eq!(wrapper.wrap_row_to_buffer_line(4), 2);
    }

    #[test]
    fn test_wrap_row_queries_after_incremental_splice() {
        let mut wrapper = TextWrapper::new(test_font(), px(14.), Some(px(10.)));
        let mut text = Rope::from("aa\nbbbb\nc");
        let mut fake_wrap_line = |line: &str, _wrap_width: Pixels, _: usize| {
            if line.len() > 2 {
                vec![Boundary {
                    ix: 2,
                    next_indent: 0,
                }]
            } else {
                vec![]
            }
        };

        wrapper._update(&text, &(0..text.len()), &text, &mut fake_wrap_line);
        assert_eq!(wrapper.buffer_line_to_wrap_row_range(0), 0..1);
        assert_eq!(wrapper.buffer_line_to_wrap_row_range(1), 1..3);
        assert_eq!(wrapper.buffer_line_to_wrap_row_range(2), 3..4);

        let range = text.line_start_offset(1)..text.line_end_offset(1);
        let new_text = "dd\neeee";
        text.replace(range.clone(), new_text);
        wrapper._update(&text, &range, &Rope::from(new_text), &mut fake_wrap_line);

        assert_eq!(wrapper.lines_count(), 4);
        assert_eq!(wrapper.len(), 5);
        assert_eq!(wrapper.buffer_line_to_wrap_row_range(0), 0..1);
        assert_eq!(wrapper.buffer_line_to_wrap_row_range(1), 1..2);
        assert_eq!(wrapper.buffer_line_to_wrap_row_range(2), 2..4);
        assert_eq!(wrapper.buffer_line_to_wrap_row_range(3), 4..5);
        assert_eq!(wrapper.wrap_row_to_buffer_line(0), 0);
        assert_eq!(wrapper.wrap_row_to_buffer_line(1), 1);
        assert_eq!(wrapper.wrap_row_to_buffer_line(2), 2);
        assert_eq!(wrapper.wrap_row_to_buffer_line(3), 2);
        assert_eq!(wrapper.wrap_row_to_buffer_line(4), 3);
    }

    #[test]
    fn test_line_layout() {
        let mut line_layout = LineLayout::new();

        let line1 = ShapedLine::default().with_len(100);
        let line2 = ShapedLine::default().with_len(50);
        let wrapped_lines = smallvec::smallvec![line1, line2];
        line_layout.set_wrapped_lines(wrapped_lines);
        assert_eq!(line_layout.len(), 150);
        assert_eq!(line_layout.wrapped_lines.len(), 2);
    }

    /// A layout context whose only load-bearing field is the line height.
    fn test_last_layout(line_height: Pixels) -> LastLayout {
        LastLayout {
            visible_range: 0..1,
            visible_buffer_lines: vec![0],
            visible_line_byte_offsets: vec![0],
            visible_top: px(0.),
            visible_range_offset: 0..0,
            lines: Rc::new(vec![]),
            line_height,
            wrap_width: None,
            wrapping_indent: WrappingIndent::default(),
            line_number_width: px(0.),
            space_width: px(0.),
            cursor_bounds: None,
            text_align: TextAlign::Left,
            content_width: px(0.),
            line_tops: Default::default(),
            lens_rows: Default::default(),
        }
    }

    #[test]
    fn test_position_for_index_prefers_first_leading_empty_visual_line() {
        let mut line_layout = LineLayout::new();
        line_layout.set_wrapped_lines(smallvec::smallvec![
            ShapedLine::default(),
            ShapedLine::default(),
            ShapedLine::default().with_len(3),
        ]);

        assert_eq!(
            line_layout.position_for_index(0, &test_last_layout(px(20.)), false),
            Some(point(px(0.), px(0.)))
        );
    }

    #[test]
    fn clicking_past_a_wrapped_row_keeps_the_caret_on_that_row() {
        // One buffer line wrapped into two visual rows, splitting at byte 10.
        let mut line_layout = LineLayout::new();
        line_layout.set_wrapped_lines(smallvec::smallvec![
            ShapedLine::default().with_len(10),
            ShapedLine::default().with_len(5),
        ]);
        let last_layout = test_last_layout(px(20.));

        // Clicking past the last glyph of the first row resolves to the wrap boundary, which is
        // also the first offset of the second row -- hence the affinity.
        let (ix, line_end_affinity) = line_layout
            .closest_index_for_position(point(px(999.), px(5.)), &last_layout)
            .unwrap();
        assert_eq!(ix, 10);
        assert!(line_end_affinity);

        // Carrying that affinity is what keeps the caret on the row that was clicked; dropping it
        // is the bug -- the caret shows up one row below the pointer.
        assert_eq!(
            line_layout
                .position_for_index(ix, &last_layout, line_end_affinity)
                .map(|pos| pos.y),
            Some(px(0.))
        );
        assert_eq!(
            line_layout
                .position_for_index(ix, &last_layout, false)
                .map(|pos| pos.y),
            Some(px(20.))
        );

        // The final row owns the end of the line outright, so there is nothing to disambiguate.
        let (ix, line_end_affinity) = line_layout
            .closest_index_for_position(point(px(999.), px(25.)), &last_layout)
            .unwrap();
        assert_eq!(ix, 15);
        assert!(!line_end_affinity);
    }

    #[test]
    fn a_wrap_boundary_offset_resolves_to_the_row_the_caret_is_drawn_on() {
        let mut wrapper = TextWrapper::new(test_font(), px(14.), None);
        wrapper.text = Rope::from("first line\nthis one wraps");
        wrapper.lines = SumTree::from_iter(
            vec![
                LineItem::new(Rope::from("first line").len(), 0, smallvec::smallvec![0..10]),
                LineItem::new(Rope::from("this one wraps").len(), 0, smallvec::smallvec![0..9, 9..14]),
            ],
            &(),
        );

        // Offset 20 is the wrap boundary of the second buffer line: 11 (line start) + 9.
        // It is the last offset of wrap row 1 and the first of wrap row 2 at the same time, so
        // only the affinity can say which row a vertical move should step away from.
        assert_eq!(
            wrapper.offset_to_display_point_with_affinity(20, true),
            WrapDisplayPoint::new(1, 0, 9)
        );
        assert_eq!(
            wrapper.offset_to_display_point_with_affinity(20, false),
            WrapDisplayPoint::new(2, 1, 0)
        );
        assert_eq!(
            wrapper.offset_to_display_point(20),
            wrapper.offset_to_display_point_with_affinity(20, false)
        );

        // An offset that is not on a boundary is unaffected either way.
        for line_end_affinity in [false, true] {
            assert_eq!(
                wrapper.offset_to_display_point_with_affinity(23, line_end_affinity),
                WrapDisplayPoint::new(2, 1, 3)
            );
        }
    }

    #[test]
    fn test_offset_to_display_point() {
        let font = gpui::Font {
            family: "Arial".into(),
            weight: FontWeight::default(),
            style: FontStyle::Normal,
            features: FontFeatures::default(),
            fallbacks: None,
        };

        let mut wrapper = TextWrapper::new(font, px(14.), None);
        wrapper.text = Rope::from(
            "Hello, 世界!\r\nThis is second line.\nThis is third line.\n这里是第 4 行。",
        );
        wrapper.lines = SumTree::from_iter(
            vec![
                // range: 0..15
                LineItem::new(Rope::from("Hello, 世界!\r").len(), 0, smallvec::smallvec![0..15]),
                // range: 16..36
                LineItem::new(Rope::from("This is second line.\n").len(), 0, smallvec::smallvec![0..10, 10..20]),
                // range: 37..56
                LineItem::new(Rope::from("This is third line.\n").len(), 0, smallvec::smallvec![0..9, 9..15, 15..20]),
                // range: 57..79
                LineItem::new(Rope::from("这里是第 4 行。").len(), 0, smallvec::smallvec![0..22]),
            ],
            &(),
        );

        assert_eq!(
            wrapper.offset_to_display_point(12),
            WrapDisplayPoint::new(0, 0, 12)
        );
        assert_eq!(
            wrapper.offset_to_display_point(15),
            WrapDisplayPoint::new(0, 0, 15)
        );

        assert_eq!(
            wrapper.offset_to_display_point(16),
            WrapDisplayPoint::new(1, 0, 0)
        );
        assert_eq!(
            wrapper.offset_to_display_point(21),
            WrapDisplayPoint::new(1, 0, 5)
        );
        assert_eq!(
            wrapper.offset_to_display_point(27),
            WrapDisplayPoint::new(2, 1, 1)
        );
        assert_eq!(
            wrapper.offset_to_display_point(37),
            WrapDisplayPoint::new(3, 0, 0)
        );
        assert_eq!(
            wrapper.offset_to_display_point(54),
            WrapDisplayPoint::new(5, 2, 2)
        );
        assert_eq!(
            wrapper.offset_to_display_point(59),
            WrapDisplayPoint::new(6, 0, 2)
        );

        assert_eq!(
            wrapper.display_point_to_offset(WrapDisplayPoint::new(6, 0, 2)),
            59
        );
        assert_eq!(
            wrapper.display_point_to_offset(WrapDisplayPoint::new(5, 2, 2)),
            54
        );
        assert_eq!(
            wrapper.display_point_to_offset(WrapDisplayPoint::new(3, 0, 0)),
            37
        );
        assert_eq!(
            wrapper.display_point_to_offset(WrapDisplayPoint::new(2, 1, 1)),
            27
        );
        assert_eq!(
            wrapper.display_point_to_offset(WrapDisplayPoint::new(1, 0, 5)),
            21
        );
        assert_eq!(
            wrapper.display_point_to_offset(WrapDisplayPoint::new(1, 0, 0)),
            16
        );
        assert_eq!(
            wrapper.display_point_to_offset(WrapDisplayPoint::new(0, 0, 15)),
            15
        );
    }

    #[test]
    fn test_wrapping_indent_same_keeps_indent_reserved() {
        let mut wrapper = TextWrapper::new(test_font(), px(14.0), Some(px(10.)));
        wrapper.wrapping_indent = WrappingIndent::Same;
        let text = Rope::from("  abcdefghijklmnopqrstuv");
        let mut fake_wrap_line = |line: &str, _wrap_width: Pixels, _: usize| {
            if line.starts_with(' ') {
                vec![Boundary {
                    ix: 5,
                    next_indent: 2,
                }]
            } else {
                let mut boundaries = vec![];
                let mut i = 8;
                while i < line.len() {
                    boundaries.push(Boundary {
                        ix: i,
                        next_indent: 0,
                    });
                    i += 8;
                }
                boundaries
            }
        };

        wrapper._update(&text, &(0..text.len()), &text, &mut fake_wrap_line);

        let line = wrapper.line(0).unwrap();
        assert_eq!(line.indent, 2);
        assert_eq!(line.wrapped_lines().to_vec(), [0..5, 5..24]);
    }

    #[test]
    fn test_wrapping_indent_none_continuation_lines_wrapped_at_full_width() {
        let mut wrapper = TextWrapper::new(test_font(), px(14.0), Some(px(10.)));
        wrapper.wrapping_indent = WrappingIndent::None;
        let text = Rope::from("  abcdefghijklmnopqrstuv");
        let mut fake_wrap_line = |line: &str, _wrap_width: Pixels, _: usize| {
            if line.starts_with(' ') {
                vec![Boundary {
                    ix: 5,
                    next_indent: 2,
                }]
            } else {
                let mut boundaries = vec![];
                let mut i = 8;
                while i < line.len() {
                    boundaries.push(Boundary {
                        ix: i,
                        next_indent: 0,
                    });
                    i += 8;
                }
                boundaries
            }
        };

        wrapper._update(&text, &(0..text.len()), &text, &mut fake_wrap_line);

        let line = wrapper.line(0).unwrap();
        assert_eq!(line.indent, 0);
        assert_eq!(line.wrapped_lines().to_vec(), [0..5, 5..13, 13..21, 21..24]);
    }

    #[test]
    fn test_wrap_indent_offsets_continuation_lines() {
        let mut line_layout = LineLayout::new();
        line_layout.set_wrapped_lines(smallvec::smallvec![
            ShapedLine::default().with_len(5),
            ShapedLine::default().with_len(10),
        ]);

        line_layout = line_layout.wrap_indent(px(20.0));

        let last_layout = LastLayout {
            visible_range: 0..1,
            visible_buffer_lines: vec![0],
            visible_line_byte_offsets: vec![0],
            visible_top: px(0.),
            visible_range_offset: 0..0,
            lines: Rc::new(vec![]),
            line_height: px(20.0),
            wrap_width: Some(px(10.)),
            wrapping_indent: WrappingIndent::Same,
            line_number_width: px(0.),
            space_width: px(0.),
            cursor_bounds: None,
            text_align: TextAlign::Left,
            content_width: px(0.),
            line_tops: Default::default(),
            lens_rows: Default::default(),
        };

        assert_eq!(
            line_layout.position_for_index(0, &last_layout, false),
            Some(point(px(0.), px(0.))),
        );

        assert_eq!(
            line_layout.position_for_index(6, &last_layout, false),
            Some(point(px(20.), px(20.))),
        )
    }

    /// 평면 모드(줄 바꿈 없음, 줄 트리 없음)는 줄 트리 길(아주 넓은 폭이라 줄이 끊기지 않음)과 같은 답을 낸다 — 열기와 편집 뒤 모두.
    #[test]
    fn flat_mode_answers_like_the_tree() {
        let cx = gpui::TestAppContext::single();
        cx.update(|cx| {
            let font = test_font();
            let mut flat = TextWrapper::new(font.clone(), px(14.), None);
            let mut tree = TextWrapper::new(font, px(14.), Some(px(100_000.)));

            let check = |flat: &TextWrapper, tree: &TextWrapper, label: &str| {
                assert_eq!(flat.lines_count(), tree.lines_count(), "{label}: lines_count");
                assert_eq!(flat.len(), tree.len(), "{label}: wrap rows");
                let n = tree.lines_count();
                let longest = |w: &TextWrapper| w.line(w.longest_row()).map(|l| l.len()).unwrap_or(0);
                assert_eq!(longest(flat), longest(tree), "{label}: longest len");
                for row in 0..n + 2 {
                    assert_eq!(flat.line(row).map(|l| l.len()), tree.line(row).map(|l| l.len()), "{label}: line {row}");
                    assert_eq!(flat.buffer_line_to_first_wrap_row(row), tree.buffer_line_to_first_wrap_row(row), "{label}: first wrap {row}");
                    assert_eq!(flat.buffer_line_to_wrap_row_range(row), tree.buffer_line_to_wrap_row_range(row), "{label}: range {row}");
                    assert_eq!(flat.wrap_row_to_buffer_line(row), tree.wrap_row_to_buffer_line(row), "{label}: wrap_row_to_buffer_line {row}");
                    let p = WrapDisplayPoint::new(row, 0, 2);
                    assert_eq!(flat.display_point_to_offset(p), tree.display_point_to_offset(p), "{label}: display_point_to_offset {row}");
                }
                for offset in 0..=tree.text().len() {
                    for affinity in [false, true] {
                        assert_eq!(
                            flat.offset_to_display_point_with_affinity(offset, affinity),
                            tree.offset_to_display_point_with_affinity(offset, affinity),
                            "{label}: offset {offset} affinity {affinity}"
                        );
                    }
                }
            };

            // 열기: 글 전체
            let mut text = Rope::from("short
a much longer middle line

end");
            flat.update(&text, &(0..0), &text, cx);
            tree.update(&text, &(0..0), &text, cx);
            check(&flat, &tree, "open");
            assert!(flat.flat && flat.lines.is_empty(), "flat mode keeps no line tree");

            // 편집: (옛 글에서 바꾸는 범위, 넣는 글)
            let edits: [(Range<usize>, &str); 7] = [
                (0..0, "x"),                  // 첫 줄 앞에 글자
                (3..3, "
"),                 // 줄 하나를 둘로
                (0..0, "a very very very very long new first line
"), // 더 긴 줄을 앞에 넣음
                (5..7, ""),                   // 지움
                (12..30, ""),                 // 줄 경계를 가로질러 지움(줄이 합쳐짐)
                (0..2, "AB
CD
EF"),         // 바꾸면서 줄이 늘어남
                (1000..1000, "tail"),         // 끝(범위 밖은 끝으로 고쳐 쓴다)
            ];
            for (i, (range, ins)) in edits.into_iter().enumerate() {
                let len = text.len();
                let range = range.start.min(len)..range.end.min(len);
                let mut s = text.to_string();
                s.replace_range(range.clone(), ins);
                let new_text = Rope::from(ins);
                let changed = Rope::from(s);
                flat.update(&changed, &range, &new_text, cx);
                tree.update(&changed, &range, &new_text, cx);
                text = changed;
                check(&flat, &tree, &format!("edit {i}"));
            }

            // 줄 바꿈을 켰다 끄면 트리를 다시 만든다/비운다
            flat.set_wrap_width(Some(px(100_000.)), cx);
            assert!(!flat.flat);
            check(&flat, &tree, "wrap on");
            flat.set_wrap_width(None, cx);
            assert!(flat.flat && flat.lines.is_empty());
            check(&flat, &tree, "wrap off");
        });
    }

    /// 어림 끊기: 영문으로 시작해 한글이 이어지는 줄도 행이 폭을 넘지 않는다(넓은 글자 두 칸), 영문만이면 예전과 같은 자리.
    #[test]
    fn approx_wrap_counts_wide_chars_as_two() {
        // 칸 폭 8, 화면 폭 800 → 한 행 100칸
        let ascii = "a".repeat(1000);
        let b = approx_wrap_boundaries(&ascii, 800., 8.);
        assert_eq!(b.iter().map(|b| b.ix).collect::<Vec<_>>(), (1..10).map(|i| i * 100).collect::<Vec<_>>());

        let mixed = format!("{}{}{}", "a".repeat(150), "가".repeat(500), "b".repeat(33));
        let mut cuts: Vec<usize> = approx_wrap_boundaries(&mixed, 800., 8.).iter().map(|b| b.ix).collect();
        cuts.push(mixed.len());
        let mut start = 0;
        for end in cuts {
            assert!(mixed.is_char_boundary(end));
            let row = &mixed[start..end];
            let units: usize = row.chars().map(approx_units).sum();
            assert!(units <= 100, "행이 폭을 넘는다: {units}칸");
            assert!(end == mixed.len() || units >= 99, "행이 덜 찼다: {units}칸");
            start = end;
        }
        assert_eq!(start, mixed.len());
    }

    /// 평면 모드와 줄 트리 길을 무작위 편집 수천 번으로 견준다(끝 줄바꿈·`\r\n`·빈 글·한글·전체 지우기·같은 길이 줄 포함).
    /// 가장 긴 줄은 길이뿐 아니라 **행 번호**도 같아야 한다(트리는 같은 길이면 맨 앞 줄).
    #[test]
    fn flat_mode_matches_the_tree_under_random_edits() {
        let cx = gpui::TestAppContext::single();
        cx.update(|cx| {
            let pieces = ["a", "bcd", "\n", "\n\n", "가나", "\r\n", "xxxxxxxxxxxxxxxx", "\n", "e\nf", ""];
            for seed in 1u64..=12 {
                let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
                let mut next = move |n: usize| {
                    state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    ((state >> 33) as usize) % n.max(1)
                };
                let font = test_font();
                let mut flat = TextWrapper::new(font.clone(), px(14.), None);
                let mut tree = TextWrapper::new(font.clone(), px(14.), Some(px(100_000.)));
                // 폭은 없지만 인라인 요소 폭·줄 배율이 걸린 래퍼(실시간 미리보기): 그래도 평면 모드이고 답이 같다
                let mut decorated = TextWrapper::new(font, px(14.), None);
                decorated.inline_metrics = Rc::from([(0..1, px(0.)), (2..3, px(40.))]);
                decorated.line_scales = Rc::from([(0usize, 2.0f32), (3, 1.5)]);
                let mut text = String::new();
                for _ in 0..next(12) {
                    text.push_str(pieces[next(pieces.len())]);
                }
                let rope = Rope::from(text.as_str());
                flat.update(&rope, &(0..0), &rope, cx);
                tree.update(&rope, &(0..0), &rope, cx);
                decorated.update(&rope, &(0..0), &rope, cx);
                for step in 0..300 {
                    // 가끔 줄 바꿈을 켰다가(줄 트리) 몇 걸음 뒤 끈다(평면) — 넘어간 뒤에도 답이 같아야 한다
                    match step % 40 {
                        13 => flat.set_wrap_width(Some(px(100_000.)), cx),
                        19 => flat.set_wrap_width(None, cx),
                        _ => {}
                    }
                    let len = text.len();
                    let pick = |at: usize, text: &str| (0..=at).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0);
                    let range = match next(10) {
                        0 => 0..len,                       // 전체 바꾸기
                        1 => len..len,                     // 끝에 붙이기
                        _ => {
                            let a = pick(next(len + 1), &text);
                            let b = pick((a + next(if len > 200 { 60 } else { 8 })).min(len), &text);
                            a..b.max(a)
                        }
                    };
                    let mut ins = String::new();
                    for _ in 0..next(4) {
                        ins.push_str(pieces[next(pieces.len())]);
                    }
                    text.replace_range(range.clone(), &ins);
                    let changed = Rope::from(text.as_str());
                    let new_text = Rope::from(ins.as_str());
                    flat.update(&changed, &range, &new_text, cx);
                    tree.update(&changed, &range, &new_text, cx);
                    decorated.adjust_inline_metrics(&range, new_text.len());
                    decorated.update(&changed, &range, &new_text, cx);
                    if step % 7 == 0 {
                        decorated.set_inline_metrics(Rc::from([(0..text.len().min(1), px(12.))]), cx);
                    }
                    let label = format!("seed {seed} step {step} range {range:?} ins {ins:?} text {text:?}");
                    assert_eq!(flat.flat, flat.wrap_width.is_none(), "{label}: flat exactly when wrap is off");
                    assert!(!flat.flat || flat.lines.is_empty(), "{label}: flat keeps no tree");
                    assert!(decorated.flat && decorated.lines.is_empty(), "{label}: decorated stays flat");
                    assert_eq!(decorated.lines_count(), tree.lines_count(), "{label}: decorated lines_count");
                    assert_eq!(decorated.longest_row(), tree.longest_row(), "{label}: decorated longest row");
                    assert_eq!(flat.lines_count(), tree.lines_count(), "{label}: lines_count");
                    assert_eq!(flat.len(), tree.len(), "{label}: wrap rows");
                    assert_eq!(flat.longest_row(), tree.longest_row(), "{label}: longest row");
                    for row in 0..tree.lines_count() + 2 {
                        assert_eq!(flat.line(row).map(|l| l.len()), tree.line(row).map(|l| l.len()), "{label}: line {row}");
                        assert_eq!(flat.buffer_line_to_wrap_row_range(row), tree.buffer_line_to_wrap_row_range(row), "{label}: range {row}");
                        assert_eq!(flat.wrap_row_to_buffer_line(row), tree.wrap_row_to_buffer_line(row), "{label}: buffer line {row}");
                        let p = WrapDisplayPoint::new(row, 0, 3);
                        assert_eq!(flat.display_point_to_offset(p), tree.display_point_to_offset(p), "{label}: point {row}");
                    }
                    for offset in (0..=text.len()).filter(|i| text.is_char_boundary(*i)) {
                        assert_eq!(flat.offset_to_display_point(offset), tree.offset_to_display_point(offset), "{label}: offset {offset}");
                        assert_eq!(decorated.offset_to_display_point(offset), tree.offset_to_display_point(offset), "{label}: decorated offset {offset}");
                    }
                }
            }
        });
    }
}
