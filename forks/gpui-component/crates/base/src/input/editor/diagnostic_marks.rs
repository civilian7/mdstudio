// lumiStudio: 새 파일 (2026-10-22) — 진단이 편집을 따라가기, 거터 심각도 표식, 스크롤바 눈금 (SQLStudio 문제 보기)
// lumiStudio: 수정함 (2026-11-04, MDStudio 9차 H) — 스크롤바 눈금이 세로 위치(줄 높이 단위)를 받는다(줄마다 다른 높이, row_heights.rs)
//! 진단(밑줄) 보조.
//!
//! - **편집 따라가기**([`adjust_diagnostics_for_edit`]): 원본은 글이 바뀔 때마다 진단을 모두 지웠다(공급자가 다시
//!   낼 때까지 밑줄이 사라졌다 나타났다). 이제 편집 하나마다 위치를 옮긴다: 편집 앞 진단은 그대로, 뒤 진단은 늘고 준
//!   바이트만큼 밀고, 걸친 진단은 끝을 편집 뒤로 옮긴다. 진단 범위를 통째로 지우면 그 진단은 사라진다.
//! - **거터·스크롤바 표식**: 켜면([`InputBaseState::diagnostic_marks`]) 줄마다 가장 심한 진단의 모양(오류 원·
//!   경고 삼각형·정보 원)을 거터의 진단 칸([`DIAGNOSTIC_GUTTER_WIDTH`], 북마크 칸 오른쪽·줄 번호 앞)에 그린다.
//!   북마크와 칸이 따로라 북마크가 있는 줄에도 보인다. 스크롤바에는 위치 눈금을 그린다.
//! - **F8 카드 고정**([`InputBaseState::reveal_diagnostic`]): 마우스 이동·굴리기로 닫지 않고 Esc·편집·편집기 누르기·
//!   초점 잃기에 닫는다(VS Code 의 다음 문제 창처럼).

use std::collections::BTreeMap;
use std::ops::Range;
use std::time::Duration;

/// 마우스가 진단 범위를 벗어난 뒤 카드를 닫기까지 기다리는 시간(카드로 마우스를 옮길 틈).
pub(crate) const DIAGNOSTIC_CLOSE_GRACE: Duration = Duration::from_millis(400);

use gpui::{Bounds, Context, Hsla, Pixels, Window, fill, point, px, size};
use ropey::Rope;

use super::{DiagnosticColors, DiagnosticSet, DiagnosticSeverity, EditorMode, InputBaseState, RopeExt as _};

/// 거터 진단 칸 너비(북마크 칸 오른쪽, 줄 번호 앞). 표식을 켠 편집기에만 생긴다.
pub(crate) const DIAGNOSTIC_GUTTER_WIDTH: Pixels = px(12.);

/// 거터에 더할 진단 칸 너비: 표식이 켜져 있으면 [`DIAGNOSTIC_GUTTER_WIDTH`], 아니면 0.
pub(crate) fn diagnostic_gutter_width(set: Option<&DiagnosticSet>) -> Pixels {
    if set.is_some_and(|s| s.marks) { DIAGNOSTIC_GUTTER_WIDTH } else { px(0.) }
}

/// 심각도 순위(클수록 심하다).
pub fn severity_rank(s: DiagnosticSeverity) -> u8 {
    match s {
        DiagnosticSeverity::Error => 3,
        DiagnosticSeverity::Warning => 2,
        DiagnosticSeverity::Info => 1,
        DiagnosticSeverity::Hint => 0,
    }
}

/// 시작점을 편집에 맞춰 옮긴다. 시작 바로 앞에 넣은 글은 진단에 들어가지 않는다(시작이 밀린다).
fn map_start(p: usize, range: &Range<usize>, new_len: usize) -> usize {
    let end_new = range.start + new_len;
    if p < range.start {
        p
    } else if p >= range.end {
        p - range.end + end_new
    } else {
        end_new // 지운 범위 안: 새 글 뒤
    }
}

/// 끝점을 편집에 맞춰 옮긴다. 끝 바로 뒤에 넣은 글은 진단에 들어가지 않는다(끝이 그대로).
fn map_end(p: usize, range: &Range<usize>, new_len: usize) -> usize {
    let end_new = range.start + new_len;
    if p <= range.start {
        p
    } else if p >= range.end {
        p - range.end + end_new
    } else {
        range.start // 지운 범위 안: 새 글 앞
    }
}

/// 편집 하나(`range`를 길이 `new_len` 글로 바꿈, `new_text`는 바꾼 뒤 글)를 진단 모음에 반영한다.
///
/// 글자를 칠 때마다 불린다. 예전에는 진단마다 위치 ↔ 바이트 변환(로프 찾기)을 네 번씩 해서, 진단이 수만 개 걸린 큰 문서에서는
/// 글자 하나에 수십 ms 가 들었다(2026-11-11 측정: 9 MB 마크다운 + 린트에서 키 처리 100 ms 중 80 ms). 이제 편집 앞 진단은 그대로
/// 두고, 편집 뒤 진단은 바이트는 더하기로, 줄·열은 셈으로 옮긴다(편집이 끝난 줄에 있는 것만 열이 바뀌고, 그 아래 줄은 줄 번호만
/// 바뀐다). 편집에 걸친 몇 개만 로프로 다시 잰다. 결과는 예전 길([`adjust_diagnostics_slow`], 시험이 견준다)과 같다.
pub fn adjust_diagnostics_for_edit(set: &mut DiagnosticSet, range: &Range<usize>, new_len: usize, new_text: &Rope) {
    if set.is_empty() {
        set.reset(new_text);
        return;
    }
    let old_text = set.text().clone();
    if range.end > old_text.len() || range.start > range.end {
        // 기준 글과 맞지 않는 편집(있어서는 안 된다) — 느리지만 늘 맞는 길
        adjust_diagnostics_slow(set, range, new_len, new_text);
        return;
    }
    let old_end = old_text.offset_to_position(range.end);
    let new_end_offset = (range.start + new_len).min(new_text.len());
    let new_end = new_text.offset_to_position(new_end_offset);
    // 편집 끝(옛 글) 뒤의 위치를 새 글의 위치로: 같은 줄이면 열을, 아래 줄이면 줄 번호만 옮긴다
    let shift = |p: lsp_types::Position| -> Option<lsp_types::Position> {
        if p.line == old_end.line {
            Some(lsp_types::Position { line: new_end.line, character: new_end.character + p.character.checked_sub(old_end.character)? })
        } else if p.line > old_end.line {
            Some(lsp_types::Position { line: (p.line as i64 + new_end.line as i64 - old_end.line as i64) as u32, character: p.character })
        } else {
            None
        }
    };
    let delta = new_end_offset as i64 - range.end as i64;
    let mut out = Vec::with_capacity(set.len());
    for e in set.iter() {
        let old = e.range.clone();
        // 진단 범위를 통째로 지우거나 바꿨다
        if !range.is_empty() && !old.is_empty() && old.start >= range.start && old.end <= range.end {
            continue;
        }
        if old.end <= range.start {
            // 편집 앞: 앞 글은 그대로라 위치도 맞다
            out.push(e.clone());
            continue;
        }
        let mut e = e.clone();
        // 편집 뒤에서 시작하는 진단: 바이트는 더하기, 줄·열은 셈
        if old.start >= range.end
            && let (Some(s), Some(en)) = (shift(e.diagnostic.range.start), shift(e.diagnostic.range.end))
        {
            let (bs, be) = ((old.start as i64 + delta) as usize, (old.end as i64 + delta) as usize);
            if be <= new_text.len() {
                e.range = bs..be;
                e.diagnostic.range = s..en;
                out.push(e);
                continue;
            }
        }
        // 편집에 걸친 진단(몇 개뿐): 로프로 다시 잰다
        let s = map_start(old.start, range, new_len).min(new_text.len());
        let en = map_end(old.end, range, new_len).max(s).min(new_text.len());
        e.range = s..en;
        e.diagnostic.range = new_text.offset_to_position(s)..new_text.offset_to_position(en);
        out.push(e);
    }
    set.replace_entries(new_text, out);
}

/// 예전 길: 진단마다 위치를 로프로 다시 잰다(느리지만 단순하다). 기준 글이 맞지 않을 때의 대비와 시험의 견줌에 쓴다.
fn adjust_diagnostics_slow(set: &mut DiagnosticSet, range: &Range<usize>, new_len: usize, new_text: &Rope) {
    let entries: Vec<_> = set.iter().cloned().collect();
    set.reset(new_text);
    for mut e in entries {
        let old = e.range.clone();
        // 진단 범위를 통째로 지우거나 바꿨다
        if !range.is_empty() && !old.is_empty() && old.start >= range.start && old.end <= range.end {
            continue;
        }
        if old.end <= range.start {
            // 편집 앞: 앞 글은 그대로라 위치도 맞다
            set.push(e.diagnostic);
            continue;
        }
        let s = map_start(old.start, range, new_len).min(new_text.len());
        let en = map_end(old.end, range, new_len).max(s).min(new_text.len());
        e.diagnostic.range = new_text.offset_to_position(s)..new_text.offset_to_position(en);
        set.push(e.diagnostic);
    }
}

/// 줄마다 가장 심한 진단(줄 = 진단 시작 줄).
///
/// 프레임마다 여러 번(거터·스크롤바 눈금·미니맵) 불리므로 모음에 넣어 두고 진단이 바뀔 때만 다시 만든다.
pub(crate) fn worst_by_line(set: &DiagnosticSet) -> std::sync::Arc<BTreeMap<usize, DiagnosticSeverity>> {
    set.worst.get_or_init(|| std::sync::Arc::new(build_worst_by_line(set))).clone()
}

fn build_worst_by_line(set: &DiagnosticSet) -> BTreeMap<usize, DiagnosticSeverity> {
    let mut out: BTreeMap<usize, DiagnosticSeverity> = BTreeMap::new();
    for e in set.iter() {
        let line = e.diagnostic.range.start.line as usize;
        out.entry(line)
            .and_modify(|s| {
                if severity_rank(e.severity) > severity_rank(*s) {
                    *s = e.severity;
                }
            })
            .or_insert(e.severity);
    }
    out
}

pub(crate) fn severity_color(s: DiagnosticSeverity, colors: DiagnosticColors) -> Hsla {
    match s {
        DiagnosticSeverity::Error => colors.error,
        DiagnosticSeverity::Warning => colors.warning,
        DiagnosticSeverity::Info => colors.info,
        DiagnosticSeverity::Hint => colors.hint,
    }
}

/// 거터 표식 하나: 오류 = 원 안 ×, 경고 = 삼각형 안 !, 정보·힌트 = 원 안 i. `cell`은 칸 × 줄 높이.
pub(crate) fn paint_gutter_severity(
    cell: Bounds<Pixels>,
    severity: DiagnosticSeverity,
    colors: DiagnosticColors,
    inner: Hsla,
    window: &mut Window,
) {
    let color = severity_color(severity, colors);
    let d = (cell.size.height - px(6.)).clamp(px(8.), px(11.));
    let left = cell.origin.x + (cell.size.width - d) / 2.;
    let top = cell.origin.y + (cell.size.height - d) / 2.;
    let c = point(left + d / 2., top + d / 2.);
    match severity {
        DiagnosticSeverity::Warning => {
            let mut b = gpui::PathBuilder::fill();
            b.move_to(point(c.x, top));
            b.line_to(point(left + d, top + d));
            b.line_to(point(left, top + d));
            b.close();
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
            // 느낌표: 막대 + 점
            let w = px(1.4);
            window.paint_quad(fill(Bounds::new(point(c.x - w / 2., top + d * 0.36), size(w, d * 0.32)), inner));
            window.paint_quad(fill(Bounds::new(point(c.x - w / 2., top + d * 0.76), size(w, w)), inner));
        }
        DiagnosticSeverity::Error => {
            window.paint_quad(fill(Bounds::new(point(left, top), size(d, d)), color).corner_radii(d / 2.));
            let r = d * 0.2;
            let mut b = gpui::PathBuilder::stroke(px(1.3));
            b.move_to(point(c.x - r, c.y - r));
            b.line_to(point(c.x + r, c.y + r));
            b.move_to(point(c.x + r, c.y - r));
            b.line_to(point(c.x - r, c.y + r));
            if let Ok(path) = b.build() {
                window.paint_path(path, inner);
            }
        }
        DiagnosticSeverity::Info | DiagnosticSeverity::Hint => {
            window.paint_quad(fill(Bounds::new(point(left, top), size(d, d)), color).corner_radii(d / 2.));
            let w = px(1.4);
            window.paint_quad(fill(Bounds::new(point(c.x - w / 2., top + d * 0.2), size(w, w)), inner));
            window.paint_quad(fill(Bounds::new(point(c.x - w / 2., top + d * 0.42), size(w, d * 0.38)), inner));
        }
    }
}

/// 스크롤바 눈금 자리 계산(화면 줄 기준). 스크롤바 막대와 같은 비례를 쓴다: 글 전체 높이(줄 수 × 줄 높이 + 끝 여백)
/// 가 보이는 높이보다 작으면 줄이 실제로 그려진 자리, 크면 그 비율 자리다(짧은 문서에서 줄과 눈금이 어긋나지 않는다).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TickGeometry {
    /// 스크롤바 영역(편집기 안쪽 + 위아래 여백).
    pub(crate) bounds: Bounds<Pixels>,
    pub(crate) pad_top: Pixels,
    pub(crate) pad_bottom: Pixels,
    pub(crate) line_height: Pixels,
    /// 스크롤할 글 높이(`scroll_size.height`).
    pub(crate) content_height: Pixels,
}

impl TickGeometry {
    fn input_height(&self) -> Pixels {
        (self.bounds.size.height - self.pad_top - self.pad_bottom).max(px(1.))
    }

    /// 화면 줄(접기·줄 바꿈 뒤 줄) `row`의 높이 `h` 눈금 위쪽 y.
    #[cfg(test)]
    pub(crate) fn y(&self, row: usize, h: Pixels) -> Pixels {
        self.y_units(row as f32 + 0.5, h)
    }

    /// lumiStudio 9차 H: 세로 위치(줄 높이 단위, 눈금 가운데 — row_heights.rs)의 높이 `h` 눈금 위쪽 y.
    pub(crate) fn y_units(&self, center_units: f32, h: Pixels) -> Pixels {
        let input_h = self.input_height();
        let content = self.content_height.max(input_h);
        let center = self.line_height * center_units;
        let y = self.bounds.top() + self.pad_top + input_h * (center / content).clamp(0., 1.) - h / 2.;
        y.max(self.bounds.top()).min(self.bounds.bottom() - h)
    }

    /// 스크롤바 막대(thumb)의 위·아래 y 근사(스크롤할 것이 없으면 `None`). 막대 위 누르기는 끌기로 둔다.
    pub(crate) fn thumb(&self, scroll_offset_y: Pixels) -> Option<(Pixels, Pixels)> {
        let input_h = self.input_height();
        if self.content_height <= input_h + px(1.) {
            return None;
        }
        let track = self.bounds.size.height;
        let len = (track * (input_h / self.content_height)).max(px(48.)).min(track);
        let ratio = ((-scroll_offset_y) / (self.content_height - input_h)).clamp(0., 1.);
        let top = self.bounds.top() + (track - len) * ratio;
        Some((top, top + len))
    }
}

/// 진단 눈금 너비·높이·오른쪽 끝에서 떨어진 거리(북마크 눈금 바로 왼쪽 줄).
const DIAG_TICK: (Pixels, Pixels, Pixels) = (px(6.), px(3.), px(10.));

/// 스크롤바 진단 눈금 하나: 그릴 자리, 누르기 자리(눈금 ± 몇 px), 버퍼 줄, 색.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ScrollbarTick {
    pub(crate) rect: Bounds<Pixels>,
    pub(crate) hit: Bounds<Pixels>,
    pub(crate) line: usize,
    pub(crate) color: Hsla,
}

/// 스크롤바 진단 눈금(세로 위치 = 그 줄 가운데의 줄 높이 단위, 버퍼 줄, 색)의 자리를 계산한다(prepaint 에서 누르기 자리·마우스 모양을 건다).
/// lumiStudio 9차 H: 줄마다 다른 높이(row_heights.rs)면 화면 줄 대신 세로 위치를 받는다.
///
/// `ticks` 는 줄 순(세로 위치 오름차순)이고 넷째 값은 심각도 순위다. **같은 화소 줄에 떨어지는 눈금은 하나로 합친다**(가장 심한
/// 것, 같으면 앞의 것): 진단이 수천 개인 큰 문서에서 눈금·누르기 자리가 진단 수만큼 생겨 프레임마다 그리기와 마우스 판정이
/// 느려지던 것(2026-11-12 측정: 41 MB·진단 5천 개에서 글자 하나 키 처리 +22 ms·그리기 +10 ms). 눈금 수는 스크롤바 높이(px)를 넘지 않는다.
pub(crate) fn scrollbar_ticks(geom: &TickGeometry, ticks: &[(f32, usize, Hsla, u8)]) -> Vec<ScrollbarTick> {
    let (w, h, gap) = DIAG_TICK;
    let x = geom.bounds.right() - w - gap;
    let mut out: Vec<ScrollbarTick> = Vec::new();
    let mut last: Option<(i32, u8)> = None;
    for &(center, line, color, rank) in ticks {
        let y = geom.y_units(center, h);
        let row = y.as_f32().round() as i32;
        let tick = ScrollbarTick {
            rect: Bounds::new(point(x, y), size(w, h)),
            hit: Bounds::new(point(x - px(2.), y - px(3.)), size(w + px(4.), h + px(6.))),
            line,
            color,
        };
        match last {
            Some((r, best)) if r == row => {
                if rank > best {
                    *out.last_mut().expect("같은 화소 줄의 앞 눈금") = tick;
                    last = Some((row, rank));
                }
            }
            _ => {
                out.push(tick);
                last = Some((row, rank));
            }
        }
    }
    out
}

/// 스크롤바 진단 눈금을 그린다.
pub(crate) fn paint_scrollbar_ticks(ticks: &[ScrollbarTick], window: &mut Window) {
    for t in ticks {
        window.paint_quad(fill(t.rect, t.color));
    }
}

/// y 가 스크롤바 막대 위인가(막대 위 누르기는 끌기로 둔다).
pub(crate) fn on_thumb(thumb: Option<(Pixels, Pixels)>, y: Pixels) -> bool {
    thumb.is_some_and(|(top, bottom)| y >= top && y <= bottom)
}

/// 누르면 그 문제로 가는 눈금(누르기 자리 가운데가 막대 위가 아닌 것). 이 자리에서 마우스 모양이 손가락이 된다.
pub(crate) fn clickable_tick(t: &ScrollbarTick, thumb: Option<(Pixels, Pixels)>) -> bool {
    !on_thumb(thumb, t.hit.center().y)
}

/// 눈금 누르기 자리에서 그 줄을 찾는다(막대 위는 제외, 겹치면 누른 자리에 가까운 것).
pub(crate) fn tick_hit(
    hits: &[(Bounds<Pixels>, usize)],
    at: gpui::Point<Pixels>,
    thumb: Option<(Pixels, Pixels)>,
) -> Option<usize> {
    if on_thumb(thumb, at.y) {
        return None;
    }
    hits.iter()
        .filter(|(b, _)| b.contains(&at))
        .min_by(|a, b| {
            let da = (a.0.center().y - at.y).abs();
            let db = (b.0.center().y - at.y).abs();
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(_, line)| *line)
}

/// 그 줄에서 가장 심한 진단의 시작(같으면 앞의 것).
pub(crate) fn worst_offset_on_line(set: &DiagnosticSet, line: usize) -> Option<usize> {
    set.iter()
        .filter(|e| e.diagnostic.range.start.line as usize == line)
        .max_by(|a, b| severity_rank(a.severity).cmp(&severity_rank(b.severity)).then(b.range.start.cmp(&a.range.start)))
        .map(|e| e.range.start)
}

impl InputBaseState<EditorMode> {
    /// lumiStudio: 거터(북마크 칸)와 스크롤바에 진단 심각도 표식을 그린다. 기본은 꺼짐. 코드 편집기에서만 뜻이 있다.
    pub fn diagnostic_marks(mut self, enabled: bool) -> Self {
        if let Some(set) = self.diagnostics_mut() {
            set.marks = enabled;
        }
        self
    }

    /// lumiStudio: 진단 표식을 실행 중에 켜거나 끈다.
    pub fn set_diagnostic_marks(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if let Some(set) = self.diagnostics_mut() {
            set.marks = enabled;
        }
        cx.notify();
    }

    /// lumiStudio: 진단 위치로 캐럿을 옮기고(접힌 곳은 편다) 그 진단의 마우스 카드를 띄운다(F8 다음 문제).
    pub fn reveal_diagnostic(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        let offset = offset.min(self.text.len());
        let pos = self.text.offset_to_position(offset);
        self.unfold_at(pos, cx);
        self.set_cursor_position(pos, window, cx);
        let entry = self.diagnostics().and_then(|set| set.iter().find(|e| e.range.start == offset).cloned());
        match entry {
            Some(e) => {
                self.present_diagnostic(e, cx);
                // 마우스를 움직여도 닫지 않는다(Esc·편집·누르기·초점 잃기에 닫힘).
                self.diagnostic_card_pinned = true;
            }
            None => self.clear_diagnostic_popover(cx),
        }
    }

    /// lumiStudio: 진단 카드가 F8 로 고정돼 떠 있는가.
    pub fn is_diagnostic_card_pinned(&self) -> bool {
        self.diagnostic_card_pinned_open()
    }
}

impl<M: super::InputModeKind> InputBaseState<M> {
    /// 고정한 진단 카드(F8, [`InputBaseState::reveal_diagnostic`])가 떠 있다: 마우스 이동·굴리기로 바꾸거나 닫지 않는다.
    pub(crate) fn diagnostic_card_pinned_open(&self) -> bool {
        self.diagnostic_card_pinned && self.diagnostic_popover.is_some()
    }

    /// 고정한 진단 카드를 닫는다(편집기 안 누르기).
    pub(crate) fn unpin_diagnostic_card(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.diagnostic_card_pinned) && self.diagnostic_popover.take().is_some() {
            cx.notify();
        }
    }

    /// 마우스가 진단 범위를 벗어났다: 바로 닫지 않고 [`DIAGNOSTIC_CLOSE_GRACE`] 뒤에 닫는다. 그 사이에 마우스가 카드 위로
    /// 들어오면([`Self::set_diagnostic_card_hovered`]) 닫지 않는다 — 밑줄에서 카드로 옮기는 동안 사라지던 문제.
    pub(crate) fn schedule_diagnostic_close(&mut self, cx: &mut Context<Self>) {
        if self.diagnostic_popover.is_none() || self.diagnostic_close_task.is_some() || self.diagnostic_card_pinned_open() {
            return;
        }
        self.diagnostic_close_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DIAGNOSTIC_CLOSE_GRACE).await;
            let _ = this.update(cx, |s, cx| {
                s.diagnostic_close_task = None;
                if !s.diagnostic_card_hovered && !s.diagnostic_card_pinned_open() && s.diagnostic_popover.take().is_some() {
                    cx.notify();
                }
            });
        }));
    }

    /// 마우스가 진단 카드 위에 들어왔다/나갔다(카드 요소가 부른다). 들어오면 예약된 닫기를 취소하고, 나가면 다시 예약한다.
    pub fn set_diagnostic_card_hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.diagnostic_card_hovered = hovered;
        if hovered {
            self.diagnostic_close_task = None;
        } else {
            self.schedule_diagnostic_close(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Diagnostic, Position};

    fn set_with(text: &str, ranges: &[(Range<usize>, &str)]) -> (Rope, DiagnosticSet) {
        let rope = Rope::from(text);
        let mut set = DiagnosticSet::new(&rope);
        for (r, m) in ranges {
            set.push(Diagnostic::new(rope.offset_to_position(r.start)..rope.offset_to_position(r.end), m.to_string()));
        }
        (rope, set)
    }

    /// 편집을 하고 진단 범위(바이트)와 위치가 새 글에서 같은 낱말을 가리키는지.
    fn edit(text: &str, ranges: &[(Range<usize>, &str)], at: Range<usize>, insert: &str) -> (String, Vec<(Range<usize>, String)>) {
        let (mut rope, mut set) = set_with(text, ranges);
        rope.replace(at.clone(), insert);
        adjust_diagnostics_for_edit(&mut set, &at, insert.len(), &rope);
        let new = rope.to_string();
        let out = set
            .iter()
            .map(|e| {
                assert_eq!(rope.position_to_offset(&e.diagnostic.range.start), e.range.start, "위치와 바이트가 맞다");
                (e.range.clone(), new[e.range.clone()].to_string())
            })
            .collect();
        (new, out)
    }

    /// 빠른 길(셈으로 옮기기)은 예전 길(로프로 다시 재기)과 같은 결과를 낸다: 한글·여러 줄·줄 넣기/지우기·줄 끝 편집.
    #[test]
    fn fast_path_matches_the_slow_path() {
        let text = "가나 다라\nSELECT * FROM t\n  WHERE a = NULL;\n끝 줄 abc\n";
        // 낱말마다 진단 하나
        let mut ranges = Vec::new();
        let mut at = 0;
        for w in text.split_inclusive([' ', '\n']) {
            let word = w.trim_end_matches([' ', '\n']);
            if !word.is_empty() {
                ranges.push((at..at + word.len(), "w"));
            }
            at += w.len();
        }
        let edits: Vec<(Range<usize>, &str)> = vec![
            (0..0, "x"),
            (0..0, "한\n"),
            (7..7, "\n\n"),
            (text.find("FROM").unwrap()..text.find("FROM").unwrap() + 4, ""),
            (text.find("SELECT").unwrap()..text.find("WHERE").unwrap(), "가\n나"),
            (text.find('\n').unwrap()..text.find('\n').unwrap() + 1, ""),
            (text.len() - 1..text.len(), ""),
            (text.len()..text.len(), "뒤"),
            (3..text.len() - 3, "통째"),
        ];
        for (at, insert) in edits {
            let (mut rope, mut fast) = set_with(text, &ranges);
            let mut slow = fast.clone();
            rope.replace(at.clone(), insert);
            adjust_diagnostics_for_edit(&mut fast, &at, insert.len(), &rope);
            adjust_diagnostics_slow(&mut slow, &at, insert.len(), &rope);
            let pick = |s: &DiagnosticSet| s.iter().map(|e| (e.range.clone(), e.diagnostic.range.clone())).collect::<Vec<_>>();
            assert_eq!(pick(&fast), pick(&slow), "편집 {at:?} ← {insert:?}");
            // 이어서 한 번 더 편집해도(기준 글이 따라온다) 같다
            let at2 = 0..0;
            rope.replace(at2.clone(), "z");
            adjust_diagnostics_for_edit(&mut fast, &at2, 1, &rope);
            adjust_diagnostics_slow(&mut slow, &at2, 1, &rope);
            assert_eq!(pick(&fast), pick(&slow), "둘째 편집 뒤({at:?} ← {insert:?})");
        }
    }

    /// 같은 화소 줄에 떨어지는 눈금은 하나로(가장 심한 것) — 진단 수천 개여도 눈금은 스크롤바 높이를 넘지 않는다.
    #[test]
    fn scrollbar_ticks_merge_per_pixel_row() {
        let geom = TickGeometry {
            bounds: Bounds::new(point(px(0.), px(0.)), size(px(100.), px(400.))),
            pad_top: px(0.),
            pad_bottom: px(0.),
            line_height: px(20.),
            content_height: px(20. * 100_000.),
        };
        let (info, error) = (gpui::blue(), gpui::red());
        let rows: Vec<(f32, usize, Hsla, u8)> =
            (0..5000).map(|i| (i as f32 * 20. + 0.5, i * 20, if i == 7 { error } else { info }, if i == 7 { 3 } else { 1 })).collect();
        let ticks = scrollbar_ticks(&geom, &rows);
        assert!(ticks.len() <= 401, "눈금 {}개 — 스크롤바 높이(400px)를 넘지 않는다", ticks.len());
        assert!(ticks.len() > 100, "합치기만 하고 버리지는 않는다: {}", ticks.len());
        // 첫 화소 줄에는 오류(7번째)가 이긴다
        assert_eq!((ticks[0].color, ticks[0].line), (error, 140));
    }

    #[test]
    fn follows_inserts_and_deletes() {
        let text = "SELECT *\nFROM t WHERE a = NULL;";
        let star = 7..8;
        let eq = text.find("= NULL").unwrap()..text.len() - 1;
        // 맨 앞에 줄 넣기: 둘 다 밀림
        let (_, out) = edit(text, &[(star.clone(), "s"), (eq.clone(), "n")], 0..0, "-- 머리\n");
        assert_eq!(out.iter().map(|(_, s)| s.as_str()).collect::<Vec<_>>(), ["*", "= NULL"]);
        // 둘 사이에 글 넣기: 앞은 그대로, 뒤만 밀림
        let (_, out) = edit(text, &[(star.clone(), "s"), (eq.clone(), "n")], 9..9, "  ");
        assert_eq!(out[0].0, star);
        assert_eq!(out[1].1, "= NULL");
        // 진단 안에 넣기: 늘어남
        let (_, out) = edit(text, &[(eq.clone(), "n")], eq.start + 1..eq.start + 1, "=");
        assert_eq!(out[0].1, "== NULL");
        // 진단을 통째로 지우면 사라짐
        let (_, out) = edit(text, &[(star.clone(), "s"), (eq.clone(), "n")], 7..8, "");
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].1, "= NULL");
        // 진단 끝에 바로 붙여 쓰기는 진단에 들어가지 않는다, 시작 바로 앞도 아니다
        let (_, out) = edit(text, &[(star.clone(), "s")], 8..8, "x");
        assert_eq!(out[0].1, "*");
        let (_, out) = edit(text, &[(star.clone(), "s")], 7..7, "x");
        assert_eq!(out[0].1, "*");
        // 걸쳐 지우기: 남은 쪽만
        let (_, out) = edit(text, &[(eq.clone(), "n")], eq.start - 2..eq.start + 2, "");
        assert_eq!(out[0].1, "NULL");
        // 한글이 낀 줄도 위치가 맞다
        let (_, out) = edit(text, &[(eq.clone(), "n")], 0..0, "가나다 ");
        assert_eq!(out[0].1, "= NULL");
    }

    #[test]
    fn ticks_follow_display_rows_and_click_to_line() {
        use gpui::{Bounds, point, size};
        // 높이 200(위·아래 여백 4) 편집기, 줄 높이 20
        let geom = |content: f32| TickGeometry {
            bounds: Bounds::new(point(px(0.), px(100.)), size(px(16.), px(200.))),
            pad_top: px(4.),
            pad_bottom: px(4.),
            line_height: px(20.),
            content_height: px(content),
        };
        // 짧은 문서(5줄 = 100px < 192px): 눈금은 그 줄이 실제로 그려진 자리(줄 가운데)
        let short = geom(100.);
        assert_eq!(short.y(0, px(2.)), px(100. + 4. + 10. - 1.));
        assert_eq!(short.y(3, px(2.)), px(100. + 4. + 70. - 1.));
        assert_eq!(short.thumb(px(0.)), None, "스크롤할 것이 없다");
        // 긴 문서(1000px): 비율 자리, 끝 줄도 영역 안
        let long = geom(1000.);
        let mid = long.y(24, px(2.));
        assert!((mid - px(100. + 4. + 192. * 0.49 - 1.)).abs() < px(0.01), "{mid:?}");
        assert!(long.y(1000, px(2.)) <= px(298.));
        let (top, bottom) = long.thumb(px(0.)).unwrap();
        assert_eq!(top, px(100.));
        assert!(bottom > top + px(30.));
        let (top2, _) = long.thumb(px(-808.)).unwrap();
        assert!((top2 + (bottom - top) - px(300.)).abs() < px(0.01), "끝까지 내리면 막대가 바닥");
        // 누르기: 눈금 근처는 그 줄, 막대 위는 아님, 겹치면 가까운 것
        let hits = vec![
            (Bounds::new(point(px(0.), px(110.)), size(px(10.), px(9.))), 2usize),
            (Bounds::new(point(px(0.), px(115.)), size(px(10.), px(9.))), 3usize),
        ];
        assert_eq!(tick_hit(&hits, point(px(5.), px(112.)), None), Some(2));
        assert_eq!(tick_hit(&hits, point(px(5.), px(122.)), None), Some(3));
        assert_eq!(tick_hit(&hits, point(px(5.), px(150.)), None), None);
        assert_eq!(tick_hit(&hits, point(px(5.), px(112.)), Some((px(100.), px(130.)))), None, "막대 위는 끌기");
        // 눈금 자리: 그릴 자리는 누르기 자리 안, 막대 위 눈금은 누르기(손가락 마우스 모양) 대상이 아니다
        let red = gpui::Hsla::default();
        let ticks = scrollbar_ticks(&long, &[(0.5, 0, red, 3), (40.5, 41, red, 3)]);
        assert_eq!(ticks.len(), 2);
        assert!(ticks.iter().all(|t| t.hit.contains(&t.rect.center())));
        assert_eq!((ticks[0].line, ticks[1].line), (0, 41));
        let thumb = long.thumb(px(0.));
        assert!(!clickable_tick(&ticks[0], thumb), "맨 위 눈금은 막대 위");
        assert!(clickable_tick(&ticks[1], thumb));
        assert!(clickable_tick(&ticks[0], None));
        // 그 줄에서 가장 심한 진단의 시작
        let (_, mut set) = set_with("a b c\nd", &[(0..1, "i"), (2..3, "e"), (4..5, "e2")]);
        let entries: Vec<_> = set.iter().cloned().collect();
        set.reset(&Rope::from("a b c\nd"));
        for (e, sev) in entries.into_iter().zip([DiagnosticSeverity::Info, DiagnosticSeverity::Error, DiagnosticSeverity::Error]) {
            set.push(e.diagnostic.with_severity(sev));
        }
        assert_eq!(worst_offset_on_line(&set, 0), Some(2), "가장 심한 것 중 앞의 것");
        assert_eq!(worst_offset_on_line(&set, 1), None);
    }

    #[test]
    fn gutter_column_only_when_marks_on() {
        let rope = Rope::from("a");
        let mut set = DiagnosticSet::new(&rope);
        assert_eq!(diagnostic_gutter_width(None), px(0.));
        assert_eq!(diagnostic_gutter_width(Some(&set)), px(0.), "기본은 꺼짐");
        set.marks = true;
        assert_eq!(diagnostic_gutter_width(Some(&set)), DIAGNOSTIC_GUTTER_WIDTH);
    }

    #[test]
    fn worst_severity_per_line() {
        let rope = Rope::from("a\nb");
        let mut set = DiagnosticSet::new(&rope);
        set.push(Diagnostic::new(Position::new(0, 0)..Position::new(0, 1), "i").with_severity(DiagnosticSeverity::Info));
        set.push(Diagnostic::new(Position::new(0, 0)..Position::new(0, 1), "e").with_severity(DiagnosticSeverity::Error));
        set.push(Diagnostic::new(Position::new(1, 0)..Position::new(1, 1), "w").with_severity(DiagnosticSeverity::Warning));
        let w = worst_by_line(&set);
        assert_eq!(w.get(&0), Some(&DiagnosticSeverity::Error));
        assert_eq!(w.get(&1), Some(&DiagnosticSeverity::Warning));
    }
}
