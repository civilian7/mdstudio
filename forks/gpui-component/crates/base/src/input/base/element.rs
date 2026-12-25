// lumiStudio: 수정함 (2026-11-25) — 활성 들여쓰기 안내선(캐럿이 든 블록, indent_guides.rs)을 따로 모아 `editor_indent_guide_active` 색으로
// lumiStudio: 수정함 (2026-11-19) — 탭 하나 = 다음 탭 위치까지 폭(tab_stops.rs): 랩에 탭 간격 넘기기, 탭 든 줄은 조각 배치(conceal.rs `layout_line`), 가장 긴 줄 폭에 탭 반영
// lumiStudio: 수정함 (2026-11-19) — 이어지는 행 띠 장식(`RangeDecorationStyle::ContinuationStrip`, continuation_rows.rs)
// lumiStudio: 수정함 (2026-11-19) — 북마크 칸 흐린 기호의 줄 판정 높이에 줄 글자 배율(`row_height`)
// lumiStudio: 수정함 (2026-11-10) — 좁은 줄(괘선 줄): 글자 크기는 그대로, 행 높이만(`layout_lines` 의 `tight_for_buffer_line`, row_heights.rs)
// lumiStudio: 수정함 (2026-11-06) — 좁은 거터 접기 칸 12px(`fold_hitbox_width`)·거터 색 막대 겹침 모드(gutter_bars.rs, 접기 아이콘 아래에 그린다)
// lumiStudio: 수정함 (2026-11-06) — 영역 판정(region_hit.rs)용 스크롤바 칸 읽기(`bar_geometry`)·접기 칸 너비·줄 번호 여백 공개(super)·스크롤바 오른쪽 누르기 넘기기(옵트인)
// lumiStudio: 수정함 (2026-11-05) — 그린 뒤 보이는 줄 범위 알림(viewport_watch.rs)
// lumiStudio: 수정함 (2026-11-04) — 편집기 블록(blocks.rs): 줄 위 끼운 줄 수로 줄 위쪽 y 표, 블록 요소 prepaint·paint, 줄 끝 글(line_end_text.rs)
// lumiStudio: 수정함 (2026-11-04) — 표기 감추기(conceal.rs): 감춘 범위를 랩에 넘기고 그 줄만 조각 배치, `split_runs_by_bg_segments` 공개(super)
// lumiStudio: 수정함 (2026-11-03) — 오른쪽 안내선·현재 줄 강조 끄기·찾은 글 색·지금 일치 색(lumi_editor_look.rs, 2026-11-04 지금 일치 색 추가)
// lumiStudio: 수정함 (2026-11-03) — 고정 스크롤 띠(sticky_scroll.rs): prepaint 에서 범위 다시 읽기·띠 배치·맞힘 자리, paint 끝에 띠·누르기, 캐럿 드러내기 위쪽 여백
// lumiStudio: 수정함 (2026-10-31) — 미니맵이 켜져 있으면 스크롤바 칸을 미니맵 칸까지 넓힘·이 프레임 스크롤 자리 읽기(minimap.rs)
// lumiStudio: 수정함 (2026-10-29) — 거터 북마크 칸 위 마우스 모양 화살표(`bookmark_column_hitbox`, bookmark_click.rs)
// lumiStudio: 수정함 (2026-10-27) — 거터 칸 너비 줄임(북마크 18→14, 진단 14→12, 접기 18→15, 줄 번호 오른쪽 여백 6→5)
// lumiStudio: 수정함 (2026-11-04, MDStudio 8차 E) — 줄 안 덧그림 칸(conceal.rs `InlineBox`) prepaint·paint
// lumiStudio: 수정함 (2026-11-04, MDStudio 8차 E) — 줄마다 다른 높이(row_heights.rs): 보이는 범위·내용 높이·줄 위쪽 y·캐럿·선택·줄 번호가 화소 누적 표를, 줄 글자 배율로 배치
// lumiStudio: 수정함 (2026-10-26) — 코드 렌즈 줄(code_lens.rs): 줄 위쪽 y 표(`line_tops`)로 그리기·맞힘, 시각 행으로 보이는 범위·스크롤·눈금, 렌즈 줄 요소, 끊긴 행은 다각형을 나눔
// lumiStudio: 수정함 (2026-10-26) — 초점 잃은 선택을 비활성 선택색으로 그림(`inactive_selection.rs`)
// lumiStudio: 수정함 (2026-10-15) — 줄 번호 간격 표시(1, 5, 10 …)와 현재 줄 번호 색 (SQLStudio M2)
// lumiStudio: 수정함 (2026-10-15) — 줄 북마크: 거터 칸·표식, 스크롤바 눈금
// lumiStudio: 수정함 (2026-10-22) — 진단 심각도 거터 표식·스크롤바 눈금(diagnostic_marks.rs)
// lumiStudio: 수정함 (2026-10-22) — 진단 칸을 북마크 칸과 따로(북마크 줄에도 표식), 눈금은 화면 줄 위치·누르면 이동
// lumiStudio: 수정함 (2026-10-22) — 진단 눈금 위 마우스 모양 손가락(prepaint 누르기 자리), 누르면 앱 처리기(on_tick_reveal)
// lumiStudio: 수정함 (2026-10-24) — 거터 줄 단추 칸(진단 칸 오른쪽, 줄 번호 앞)과 단추 요소(gutter_actions.rs)
// lumiStudio: 수정함 (2026-11-04, MDStudio 9차 H) — 스크롤바 진단·북마크 눈금이 화소 누적 높이를 따른다(row_heights.rs `tick_center_units`)
use crate::input::display_map::InputLine;
use crate::input::{InputExtras as _, InputModeKind};
use gpui::Corners;
use gpui::Half;
use gpui::{
    AnyElement, App, Bounds, Edges, Element, ElementId, ElementInputHandler, Entity,
    GlobalElementId,
};
use gpui::{
    HighlightStyle, Hitbox, HitboxBehavior, Hsla, InteractiveElement, IntoElement, LayoutId,
    LongPressEvent, MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement as _, Path, Pixels,
    Point, Position, ShapedLine, SharedString, Size, Style, Styled as _, TextAlign, TextRun,
    TextStyle, TouchDragEvent, TouchPhase, UnderlineStyle, Window, fill, point, px, relative, size,
};
use ropey::Rope;
use smallvec::SmallVec;
use std::{ops::Range, rc::Rc};

use crate::{
    Scrollbar,
    input::{RopeExt as _, blink_cursor::CURSOR_WIDTH, display_map::LineLayout},
};

use super::{
    InputBaseState, PrepaintCaretGeometry, RangeDecorationStyle, TextDecoration,
    layout::{LastLayout, WhitespaceIndicators},
    mode::LayoutMode,
};

fn diagnostic_highlight_style(
    severity: crate::input::DiagnosticSeverity,
    colors: crate::input::DiagnosticColors,
) -> HighlightStyle {
    let color = match severity {
        crate::input::DiagnosticSeverity::Error => colors.error,
        crate::input::DiagnosticSeverity::Warning => colors.warning,
        crate::input::DiagnosticSeverity::Info => colors.info,
        crate::input::DiagnosticSeverity::Hint => colors.hint,
    };
    HighlightStyle {
        underline: Some(UnderlineStyle {
            color: Some(color),
            // lumiStudio: 진단 물결 밑줄을 가늘게(1px 는 굵어 보였다, 2026-11-07)
            thickness: px(0.6),
            wavy: true,
        }),
        ..Default::default()
    }
}

const BOTTOM_MARGIN_ROWS: usize = 3;
pub(super) const RIGHT_MARGIN: Pixels = px(10.);
pub(super) const LINE_NUMBER_RIGHT_MARGIN: Pixels = px(5.);
/// lumiStudio: 좁은 거터(`set_compact_gutter`)의 줄 번호 오른쪽 여백. 끝 [`COMPACT_TEXT_GAP`]은 거터 바탕이 아니라 편집기 바탕으로
/// 칠해 거터 오른쪽 끝과 본문 사이를 띄운다(2026-11-08: 거터 바탕이 글자에 붙어 보였다).
const COMPACT_LINE_NUMBER_RIGHT_MARGIN: Pixels = px(8.);
/// lumiStudio: 좁은 거터 오른쪽 끝 ↔ 본문 사이 빈 칸(편집기 바탕).
const COMPACT_TEXT_GAP: Pixels = px(6.);

/// lumiStudio: 거터 바탕 밖(편집기 바탕)으로 남기는 본문 앞 빈 칸.
pub(crate) fn gutter_text_gap(compact: bool) -> Pixels {
    if compact { COMPACT_TEXT_GAP } else { px(0.) }
}

pub(super) fn line_number_margin(compact: bool) -> Pixels {
    if compact { COMPACT_LINE_NUMBER_RIGHT_MARGIN } else { LINE_NUMBER_RIGHT_MARGIN }
}

/// lumiStudio: 좁은 거터의 줄 번호는 본문 글자보다 한 단계 작게(85%).
fn number_font_size(text_size: Pixels, compact: bool) -> Pixels {
    if compact { text_size * 0.85 } else { text_size }
}
const FOLD_ICON_WIDTH: Pixels = px(14.);
pub(super) const FOLD_ICON_HITBOX_WIDTH: Pixels = px(15.);
/// lumiStudio: 좁은 거터(`set_compact_gutter`)의 접기 아이콘·칸 너비(거터를 줄인다, 2026-11-06).
const COMPACT_FOLD_ICON_WIDTH: Pixels = px(11.);
const COMPACT_FOLD_ICON_HITBOX_WIDTH: Pixels = px(12.);

/// lumiStudio: 접기 칸 너비(좁은 거터면 12px).
pub(super) fn fold_hitbox_width(compact: bool) -> Pixels {
    if compact { COMPACT_FOLD_ICON_HITBOX_WIDTH } else { FOLD_ICON_HITBOX_WIDTH }
}

/// lumiStudio: 접기 아이콘 크기(좁은 거터면 11px).
fn fold_icon_width(compact: bool) -> Pixels {
    if compact { COMPACT_FOLD_ICON_WIDTH } else { FOLD_ICON_WIDTH }
}
const MAX_HIGHLIGHT_LINE_LENGTH: usize = 10_000;
const MIN_LINE_NUMBER_DIGITS: usize = 3;
const MAX_LINE_NUMBER_DIGITS: usize = 7;
/// 한 줄이 이만큼 넘는 시각 행으로 나뉘면 화면 둘레 행만 글자 모양을 잡는다(`layout_lines`).
const LAZY_ROWS: usize = 256;
/// 화면 위·아래로 더 잡아 두는 시각 행 수.
const LAZY_MARGIN: usize = 64;
const MAX_DISPLAYED_LINE_NUMBER: usize = 9_999_999;

#[cfg(test)]
fn line_number_len(total_lines: usize) -> usize {
    line_number_len_min(total_lines, MIN_LINE_NUMBER_DIGITS)
}

fn line_number_len_min(total_lines: usize, min: usize) -> usize {
    (total_lines.max(1).ilog10() as usize + 1).clamp(min, MAX_LINE_NUMBER_DIGITS)
}

fn displayed_line_number(number: usize) -> usize {
    number.min(MAX_DISPLAYED_LINE_NUMBER)
}
const FOLD_CHEVRON_RIGHT_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6"/></svg>"#;
const FOLD_CHEVRON_DOWN_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>"#;

fn compose_decorations(
    mut styles: Vec<(Range<usize>, HighlightStyle)>,
    decorations: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>,
    visible_byte_range: Range<usize>,
) -> Option<Vec<(Range<usize>, HighlightStyle)>> {
    let mut visible_decorations = decorations
        .into_iter()
        .filter_map(|(range, style)| {
            let range =
                range.start.max(visible_byte_range.start)..range.end.min(visible_byte_range.end);
            (!range.is_empty()).then_some((range, style))
        })
        .peekable();

    if visible_decorations.peek().is_none() {
        return (!styles.is_empty()).then_some(styles);
    }
    if styles.is_empty() {
        styles.push((visible_byte_range.clone(), HighlightStyle::default()));
    }

    // Decorations are application-authored overrides and must win over syntax
    // and semantic highlighting when both set the same style property.
    Some(gpui::combine_highlights(styles, visible_decorations).collect())
}

fn compose_decoration_collections<'a>(
    mut styles: Vec<(Range<usize>, HighlightStyle)>,
    collections: impl IntoIterator<Item = &'a [TextDecoration]>,
    visible_byte_range: Range<usize>,
) -> Option<Vec<(Range<usize>, HighlightStyle)>> {
    // Apply collections in reverse creation order so the first collection is
    // composed last and retains its documented precedence.
    let collections = collections.into_iter().collect::<Vec<_>>();
    for decorations in collections.into_iter().rev() {
        styles = compose_decorations(
            styles,
            decorations
                .iter()
                .map(|decoration| (decoration.range.clone(), decoration.style)),
            visible_byte_range.clone(),
        )
        .unwrap_or_default();
    }

    (!styles.is_empty()).then_some(styles)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct EditorScrollbarLayout {
    bounds: Bounds<Pixels>,
    scroll_size: Size<Pixels>,
}

/// What the unwrapped width of the longest line depends on. While it holds,
/// prepaint reuses the stored width instead of copying the line and asking
/// the text system for it again on every frame.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct LongestLineKey {
    document_revision: u64,
    row: usize,
    len: usize,
    font: gpui::Font,
    text_size: Pixels,
    wrap_width: Option<Pixels>,
    /// lumiStudio (2026-11-19): 탭 위치 간격(탭은 다음 탭 위치까지 폭, tab_stops.rs).
    tab_size: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct EditorScrollbarSnapshot {
    layout: EditorScrollbarLayout,
    cursor_scroll_offset: Point<Pixels>,
    soft_wrap: bool,
}

impl EditorScrollbarSnapshot {
    fn new<M: InputModeKind>(
        input_bounds: Bounds<Pixels>,
        last_layout: &LastLayout,
        scroll_size: Size<Pixels>,
        cursor_scroll_offset: Point<Pixels>,
        state: &InputBaseState<M>,
    ) -> Self {
        // lumiStudio: 미니맵이 켜져 있으면 그 칸까지 넓혀 세로 스크롤바가 늘 편집기 오른쪽 끝에 붙는다(minimap.rs).
        let mut paddings = state.editor_paddings;
        paddings.right += state.minimap_reserved_width();
        Self {
            layout: EditorScrollbarLayout::new(
                input_bounds,
                last_layout.line_number_width,
                scroll_size,
                paddings,
            ),
            cursor_scroll_offset,
            soft_wrap: state.soft_wrap,
        }
    }

    /// lumiStudio: 이 프레임 글을 놓은 스크롤 자리(미니맵이 스크롤바보다 먼저 읽는다).
    pub(crate) fn scroll_offset(&self) -> Point<Pixels> {
        self.cursor_scroll_offset
    }

    /// lumiStudio: 스크롤바가 놓인 칸·내용 크기·줄 바꿈 여부(영역 판정, region_hit.rs).
    pub(crate) fn bar_geometry(&self) -> (Bounds<Pixels>, Size<Pixels>, bool) {
        (self.layout.bounds, self.layout.scroll_size, self.soft_wrap)
    }
}

impl EditorScrollbarLayout {
    fn new(
        input_bounds: Bounds<Pixels>,
        line_number_width: Pixels,
        scroll_size: Size<Pixels>,
        paddings: Edges<Pixels>,
    ) -> Self {
        let left = if line_number_width == px(0.) {
            px(0.)
        } else {
            paddings.left + line_number_width - LINE_NUMBER_RIGHT_MARGIN
        };

        Self {
            bounds: Bounds::new(
                point(
                    input_bounds.origin.x + left,
                    input_bounds.origin.y - paddings.top,
                ),
                size(
                    input_bounds.size.width - left + paddings.right,
                    input_bounds.size.height + paddings.top + paddings.bottom,
                ),
            ),
            scroll_size: size(
                scroll_size.width - left + paddings.right + RIGHT_MARGIN,
                scroll_size.height,
            ),
        }
    }
}

pub(super) struct EditorScrollbar<M: InputModeKind> {
    state: Entity<InputBaseState<M>>,
}

impl<M: InputModeKind> EditorScrollbar<M> {
    pub(super) fn new(state: Entity<InputBaseState<M>>) -> Self {
        Self { state }
    }
}

impl<M: InputModeKind> IntoElement for EditorScrollbar<M> {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

/// lumiStudio: 스크롤바 진단 눈금 자리와 막대 위·아래(진단 표식이 꺼졌거나 진단이 없거나 아직 그리지 않았으면 `None`).
fn diagnostic_scrollbar_ticks<M: InputModeKind>(
    state: &InputBaseState<M>,
) -> Option<(Vec<crate::input::diagnostic_marks::ScrollbarTick>, Option<(Pixels, Pixels)>)> {
    use crate::input::diagnostic_marks as marks;
    let snapshot = state.editor_scrollbar_snapshot.get()?;
    let layout = state.last_layout.as_ref()?;
    let set = state.mode.diagnostics().filter(|set| set.marks && !set.is_empty())?;
    let geom = marks::TickGeometry {
        bounds: snapshot.layout.bounds,
        pad_top: state.editor_paddings.top,
        pad_bottom: state.editor_paddings.bottom,
        line_height: layout.line_height,
        content_height: snapshot.layout.scroll_size.height,
    };
    let colors = state.editor_style.diagnostics;
    // 같은 진단·같은 배치면 지난 프레임의 눈금을 다시 쓴다(진단이 바뀌면 모음이 기억을 비운다)
    let bits = |p: Pixels| p.as_f32().to_bits() as u64;
    let hue = |c: gpui::Hsla| ((c.h.to_bits() as u64) << 32 | c.l.to_bits() as u64) ^ ((c.s.to_bits() as u64) << 16 | c.a.to_bits() as u64);
    let key: Vec<u64> = vec![
        bits(geom.bounds.origin.x),
        bits(geom.bounds.origin.y),
        bits(geom.bounds.size.width),
        bits(geom.bounds.size.height),
        bits(geom.pad_top),
        bits(geom.pad_bottom),
        bits(geom.line_height),
        bits(geom.content_height),
        state.display_map.projection_rev(),
        state.display_map.blocks.rev(),
        state.display_map.code_lens_row_count() as u64,
        hue(colors.error),
        hue(colors.warning),
        hue(colors.info),
        hue(colors.hint),
    ];
    let thumb = geom.thumb(state.scroll_handle.offset().y);
    if let Some((k, ticks)) = set.ticks.borrow().as_ref()
        && *k == key
    {
        return Some((ticks.as_ref().clone(), thumb));
    }
    let rows: Vec<(f32, usize, gpui::Hsla, u8)> = marks::worst_by_line(set)
        .iter()
        .map(|(&line, &sev)| (state.display_map.tick_center_units(line), line, marks::severity_color(sev, colors), marks::severity_rank(sev)))
        .collect();
    let ticks = marks::scrollbar_ticks(&geom, &rows);
    *set.ticks.borrow_mut() = Some((key, std::rc::Rc::new(ticks.clone())));
    Some((ticks, thumb))
}

impl InputBaseState<crate::input::EditorMode> {
    /// lumiStudio: 누를 수 있는 스크롤바 진단 눈금의 가운데(창 좌표)와 버퍼 줄(위에서부터). 시험·자동 조작용.
    pub fn diagnostic_tick_targets(&self) -> Vec<(Point<Pixels>, usize)> {
        diagnostic_scrollbar_ticks(self)
            .map(|(ticks, thumb)| {
                ticks
                    .iter()
                    .filter(|t| crate::input::diagnostic_marks::clickable_tick(t, thumb))
                    .map(|t| (t.hit.center(), t.line))
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// lumiStudio: 스크롤바 진단 눈금(prepaint 에서 자리를 잡고 누르기 자리마다 손가락 마우스 모양을 건다).
pub(super) struct DiagnosticTicks {
    ticks: Vec<crate::input::diagnostic_marks::ScrollbarTick>,
    thumb: Option<(Pixels, Pixels)>,
    hitboxes: Vec<Hitbox>,
}

impl<M: InputModeKind> Element for EditorScrollbar<M> {
    type RequestLayoutState = ();
    type PrepaintState = (Option<AnyElement>, Option<DiagnosticTicks>);

    fn id(&self) -> Option<ElementId> {
        Some("editor-scrollbar".into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.position = Position::Absolute;
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();

        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let state = self.state.read(cx);
        let Some(snapshot) = state.editor_scrollbar_snapshot.get() else {
            return (None, None);
        };
        let scroll_handle = state.scroll_handle.clone();

        if scroll_handle.offset() != snapshot.cursor_scroll_offset {
            scroll_handle.set_offset(snapshot.cursor_scroll_offset);
        }

        let mut scrollbar = if !snapshot.soft_wrap {
            Scrollbar::new(&scroll_handle)
        } else {
            Scrollbar::vertical(&scroll_handle)
        }
        .viewport_bounds(snapshot.layout.bounds)
        .scroll_size(snapshot.layout.scroll_size)
        // lumiStudio: 앱이 스크롤바 문맥 메뉴를 맡으면 오른쪽 누르기를 넘긴다(region_hit.rs)
        .pass_secondary_clicks(state.region_context_menus)
        .into_any_element();

        scrollbar.prepaint_as_root(
            snapshot.layout.bounds.origin,
            snapshot.layout.bounds.size.into(),
            window,
            cx,
        );
        // lumiStudio: 진단 위치 눈금(북마크 눈금 왼쪽 줄, 줄마다 가장 심한 것의 색). 누르기 자리는 막대보다 나중에 걸어 위에 둔다.
        let diag = diagnostic_scrollbar_ticks(self.state.read(cx)).map(|(ticks, thumb)| {
            let hitboxes = ticks
                .iter()
                .filter(|t| crate::input::diagnostic_marks::clickable_tick(t, thumb))
                .map(|t| window.insert_hitbox(t.hit, HitboxBehavior::Normal))
                .collect();
            DiagnosticTicks { ticks, thumb, hitboxes }
        });
        (Some(scrollbar), diag)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // lumiStudio: 눈금 자리(화면 줄 기준, 스크롤바 막대와 같은 비례 — diagnostic_marks.rs TickGeometry).
        let geom = {
            let state = self.state.read(cx);
            match (state.editor_scrollbar_snapshot.get(), state.last_layout.as_ref()) {
                (Some(snapshot), Some(layout)) => Some(crate::input::diagnostic_marks::TickGeometry {
                    bounds: snapshot.layout.bounds,
                    pad_top: state.editor_paddings.top,
                    pad_bottom: state.editor_paddings.bottom,
                    line_height: layout.line_height,
                    content_height: snapshot.layout.scroll_size.height,
                }),
                _ => None,
            }
        };
        // lumiStudio: 북마크 위치 눈금(스크롤바 오른쪽 끝, 막대보다 먼저 그려 막대가 덮는다).
        let ticks = {
            let state = self.state.read(cx);
            let b = &state.display_map.bookmarks;
            match geom {
                Some(geom) if b.gutter() && !b.items().is_empty() => {
                    // lumiStudio 9차 H: 줄마다 다른 높이면 세로 위치 표(row_heights.rs `tick_center_units`)
                    let rows: Vec<f32> =
                        b.items().iter().map(|m| state.display_map.tick_center_units(m.line)).collect();
                    Some((geom, rows, b.style().stripe))
                }
                _ => None,
            }
        };
        // lumiStudio: 진단 위치 눈금(자리는 prepaint 에서 잡았다). 누르면 그 줄의 문제로 간다.
        let (scrollbar, diag) = prepaint;
        if let Some(d) = diag.as_ref() {
            crate::input::diagnostic_marks::paint_scrollbar_ticks(&d.ticks, window);
        }
        if let Some((geom, rows, color)) = ticks {
            let (w, h) = (px(6.), px(2.));
            for row in rows {
                let at = point(geom.bounds.right() - w - px(2.), geom.y_units(row, h));
                window.paint_quad(fill(Bounds::new(at, size(w, h)), color));
            }
        }
        if let Some(scrollbar) = scrollbar.as_mut() {
            scrollbar.paint(window, cx);
        }
        // lumiStudio: 진단 눈금 누르기 = 그 줄의 가장 심한 문제로(캐럿·카드) + 앱 처리기(문제 목록에서 고르기).
        // 스크롤바보다 나중에 걸어 먼저 받는다. 눈금 위 마우스 모양은 손가락(막대 위는 끌기라 그대로).
        if let Some(d) = diag.as_ref().filter(|d| !d.ticks.is_empty()) {
            for hitbox in &d.hitboxes {
                window.set_cursor_style(gpui::CursorStyle::PointingHand, hitbox);
            }
            let hits: Vec<(Bounds<Pixels>, usize)> = d.ticks.iter().map(|t| (t.hit, t.line)).collect();
            let thumb = d.thumb;
            let state = self.state.clone();
            window.on_mouse_event(move |event: &gpui::MouseDownEvent, phase, window, cx| {
                if !phase.bubble() || event.button != gpui::MouseButton::Left {
                    return;
                }
                let Some(line) = crate::input::diagnostic_marks::tick_hit(&hits, event.position, thumb) else {
                    return;
                };
                cx.stop_propagation();
                let Ok(editor) = state.clone().into_any().downcast::<InputBaseState<crate::input::EditorMode>>() else {
                    return;
                };
                let revealed = editor.update(cx, |s, cx| {
                    let offset = s.diagnostics().and_then(|set| crate::input::diagnostic_marks::worst_offset_on_line(set, line))?;
                    s.reveal_diagnostic(offset, window, cx);
                    s.focus(window, cx);
                    let entry = s.diagnostics()?.iter().find(|e| e.range.start == offset).cloned()?;
                    Some((entry, s.lsp().diagnostic_card.on_tick_reveal.clone()?))
                });
                // 편집기 갱신이 끝난 뒤 부른다(처리기가 편집기를 읽어도 되게).
                if let Some((entry, handler)) = revealed {
                    handler(&entry, window, cx);
                }
            });
        }
    }
}

// Prepaint and retained state must use the same range, including after content shrinks.
pub(super) fn clamp_horizontal_scroll_offset(
    offset: Pixels,
    scroll_width: Pixels,
    input_width: Pixels,
    text_align: TextAlign,
) -> Pixels {
    let caret_clearance = if text_align == TextAlign::Left {
        px(0.)
    } else {
        -CURSOR_WIDTH
    };
    let min_offset = (input_width - scroll_width + caret_clearance).min(caret_clearance);
    offset.clamp(min_offset, px(0.))
}

fn clamp_vertical_scroll_offset(
    scroll_top: Pixels,
    scroll_height: Pixels,
    input_height: Pixels,
) -> Pixels {
    scroll_top.clamp((input_height - scroll_height).min(px(0.)), px(0.))
}

fn editor_gutter_bounds(
    input_bounds: Bounds<Pixels>,
    line_number_width: Pixels,
    ghost_lines_height: Pixels,
    paddings: Edges<Pixels>,
) -> Bounds<Pixels> {
    Bounds {
        origin: point(
            input_bounds.origin.x - paddings.left,
            input_bounds.origin.y - paddings.top,
        ),
        size: size(
            line_number_width + paddings.left,
            input_bounds.size.height + ghost_lines_height + paddings.top + paddings.bottom,
        ),
    }
}

use super::MASK_CHAR;

/// Convert a byte offset in the original text to a byte offset in the masked display string.
///
/// The masked string consists of `MASK_CHAR` repeated once per character in the original text.
/// Since `MASK_CHAR` may be multi-byte in UTF-8, the byte offset in the masked string is
/// `char_index * MASK_CHAR.len_utf8()`.
fn masked_display_offset(text: &Rope, original_offset: usize) -> usize {
    text.offset_to_char_index(original_offset) * MASK_CHAR.len_utf8()
}

/// Move the IME marked range (tracked against the original text) into the display text
/// coordinate space, so that a run boundary can't land inside a multi-byte `MASK_CHAR`
/// and panic text shaping on a non-char-boundary slice.
fn ime_marked_display_range(
    text: &Rope,
    marked_range: Option<Range<usize>>,
    masked: bool,
) -> Option<Range<usize>> {
    let marked = marked_range?;
    if masked {
        Some(masked_display_offset(text, marked.start)..masked_display_offset(text, marked.end))
    } else {
        Some(marked)
    }
}

/// Viewport capacity in display rows, independent of logical buffer lines.
///
/// Shared by both scroll-into-view paths (`layout_cursors` and
/// `scroll_to_with_padding`) so they agree on the visible-line count even
/// when soft-wrapped lines make logical and display rows diverge.
pub(super) fn viewport_visible_lines(viewport_height: Pixels, line_height: Pixels) -> usize {
    (viewport_height / line_height) as usize
}

/// Minimum pixel padding the cursor is kept clear of the viewport's
/// top/bottom edges before auto-scroll engages. Backs
/// [`InputBaseState::cursor_surrounding_lines`].
///
/// Auto-grow uses one line. Otherwise `None` falls back to the historical
/// heuristic ([`BOTTOM_MARGIN_ROWS`] lines, or one line on small
/// viewports); `Some(n)` uses `n` lines. The result is saturated against
/// half the viewport so an oversized override can't invert the
/// top/bottom thresholds into a scroll feedback loop. `visible_lines` is the
/// viewport capacity in display rows, independent of logical buffer lines.
pub(super) fn cursor_surrounding_padding(
    is_auto_grow: bool,
    override_lines: Option<usize>,
    visible_lines: usize,
    line_height: Pixels,
) -> Pixels {
    if is_auto_grow {
        return line_height;
    }
    let raw = match override_lines {
        Some(lines) => lines as f32 * line_height,
        None => {
            if visible_lines < BOTTOM_MARGIN_ROWS * 8 {
                line_height
            } else {
                BOTTOM_MARGIN_ROWS * line_height
            }
        }
    };
    // Saturate against half the viewport so top + bottom margins can coexist.
    let viewport_half = (visible_lines as f32 * line_height).half();
    raw.min(viewport_half)
}

/// Pixel height of the empty area below the last line in the editor's
/// scrollable region. Backs [`InputBaseState::scroll_beyond_last_line`].
///
/// `0` outside code-editor mode. Inside it, `None` is half the viewport
/// (floored at [`BOTTOM_MARGIN_ROWS`] line-heights); `Some(n)` is exactly
/// `n` line-heights.
fn empty_bottom_height(
    is_code_editor: bool,
    override_rows: Option<usize>,
    viewport_height: Pixels,
    line_height: Pixels,
) -> Pixels {
    if !is_code_editor {
        return px(0.);
    }
    match override_rows {
        Some(rows) => rows as f32 * line_height,
        None => viewport_height.half().max(BOTTOM_MARGIN_ROWS * line_height),
    }
}

/// lumiStudio: 글이 한 화면에 다 들어가면 끝줄 아래 여유(절반 화면)를 더하지 않는다 —
/// 굴릴 것이 없는데 스크롤바가 보이던 문제. 한 화면을 넘을 때만 끝줄 너머로 굴릴 수 있다.
fn bottom_room(content_height: Pixels, viewport_height: Pixels, empty: Pixels) -> Pixels {
    if content_height <= viewport_height { px(0.) } else { empty }
}

/// Layout information for fold icons.
struct FoldIconLayout {
    /// Hitbox for the line number area (used for hover detection)
    line_number_hitbox: Hitbox,
    /// List of (display_row, is_folded, icon_element) pairs for each fold candidate
    icons: Vec<(usize, bool, gpui::AnyElement)>,
}

pub(super) struct TextElement<M: InputModeKind> {
    pub(crate) state: Entity<InputBaseState<M>>,
    placeholder: SharedString,
}

impl<M: InputModeKind> TextElement<M> {
    pub(super) fn new(state: Entity<InputBaseState<M>>) -> Self {
        Self {
            state,
            placeholder: SharedString::default(),
        }
    }

    /// Set the placeholder text of the input field.
    pub(super) fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    fn paint_mouse_listeners(&mut self, hitbox: &Hitbox, window: &mut Window, _: &mut App) {
        // Every touch is offered as a drag first; that is how a tap's mouse
        // events are later told apart from a mouse's.
        window.on_mouse_event(move |event: &TouchDragEvent, phase, _, cx| {
            if phase.capture() && event.phase == TouchPhase::Started {
                crate::GlobalState::note_touch(cx);
            }
        });

        // A long press is touch's way to select: the word under the finger,
        // then whatever the finger sweeps over. Claiming it keeps the moves
        // out of the pan recognizer, so the input does not scroll instead.
        window.on_mouse_event({
            let state = self.state.clone();
            let hitbox = hitbox.clone();
            move |event: &LongPressEvent, phase, window, cx| {
                if !phase.bubble() {
                    return;
                }
                if event.phase == TouchPhase::Started {
                    if window.default_prevented() || !hitbox.is_hovered(window) {
                        return;
                    }
                    if !state.update(cx, |state, cx| state.on_long_press(event, window, cx)) {
                        return;
                    }
                    window.capture_long_press(&state);
                } else if !window.has_long_press_capture(&state) {
                    return;
                } else {
                    state.update(cx, |state, cx| {
                        state.on_long_press(event, window, cx);
                    });
                }
                window.prevent_default();
                cx.stop_propagation();
            }
        });

        window.on_mouse_event({
            let state = self.state.clone();

            move |event: &MouseMoveEvent, _, window, cx| {
                if event.pressed_button == Some(MouseButton::Left) {
                    state.update(cx, |state, cx| {
                        state.on_drag_move(event, window, cx);
                    });
                }
            }
        });

        window.on_mouse_event({
            let state = self.state.clone();
            move |_: &MouseUpEvent, phase, _, cx| {
                if !phase.bubble() {
                    return;
                }

                // Stop auto-scroll when mouse up, and also stop selecting.
                state.update(cx, |state, _| {
                    state.auto_scroll.stop();
                    state.selecting = false;
                    state.column_select_start = None;
                });
            }
        });
    }

    /// Lays out the carets and updates the scroll position for the active one.
    fn layout_cursors(
        &self,
        last_layout: &LastLayout,
        bounds: &mut Bounds<Pixels>,
        scroll_size: Size<Pixels>,
        _: &mut Window,
        cx: &mut App,
    ) -> (Vec<CursorRenderInfo>, Point<Pixels>, Option<usize>) {
        let state = self.state.read(cx);

        let line_height = last_layout.line_height;
        let visible_range = &last_layout.visible_range;
        let lines = &last_layout.lines;
        let line_number_width = last_layout.line_number_width;

        let active_id = state.active_selection().id;
        let mut scroll_offset = state.scroll_handle.offset();
        let mut current_row = None;
        let mut cursor_infos: Vec<CursorRenderInfo> = Vec::with_capacity(state.selections.len());

        // Padding kept between the cursor and the viewport's top/bottom
        // edges, used by the auto-scroll-into-view computation below.
        let top_bottom_margin = cursor_surrounding_padding(
            state.mode.is_auto_grow(),
            state.cursor_surrounding_lines,
            viewport_visible_lines(bounds.size.height, line_height),
            line_height,
        );

        // Resolve a cursor or selection endpoint to a content-space position.
        let visible_buffer_lines = &last_layout.visible_buffer_lines;
        let caret_for = |row: usize, offset: usize, affinity: bool| -> (Point<Pixels>, Pixels) {
            // y of the top of buffer line `row` in content space.
            // lumiStudio: 시각 행(코드 렌즈 줄을 셈한다), 보이는 줄이면 줄 위쪽 y 표.
            // lumiStudio 8차 E: 화소 누적 높이(줄마다 다른 높이, row_heights.rs). 둘째 값 = 그 줄 행 높이.
            let top = state.display_map.y_for_buffer_line(row, line_height);
            let mut line_origin = point(px(0.), top);

            if let Some(vi) = visible_buffer_lines.iter().position(|&bl| bl == row) {
                line_origin.y = last_layout.line_top(vi);
                let line = &lines[vi];
                let line_start = last_layout.visible_line_byte_offsets[vi];
                let local = offset.saturating_sub(line_start);
                if let Some(pos) = line.position_for_index(local, last_layout, affinity) {
                    return (line_origin + pos, line.row_height(line_height));
                }
            }
            (line_origin, line_height)
        };

        for selection in state.selections.iter() {
            let is_active = selection.id == active_id;

            let mut selected_range = *selection;
            let mut cursor = selection.cursor_offset();
            if is_active {
                if let Some(ime_marked_range) = &state.ime_marked_range {
                    selected_range = (ime_marked_range.end..ime_marked_range.end).into();
                    cursor = ime_marked_range.end;
                }
            }
            let is_selected_all = selected_range.len() == state.text.len();

            // Buffer rows from the raw (pre-mask) offsets, used to locate the cursor line.
            let cursor_row = state.text.offset_to_point(cursor).row;

            // Skip inactive cursors that are far outside the visible range. The
            // active cursor is always processed so scroll tracking keeps working.
            if !is_active
                && (cursor_row + 2 < visible_range.start || cursor_row > visible_range.end + 2)
            {
                continue;
            }

            let sel_start_row = state.text.offset_to_point(selected_range.start).row;
            let sel_end_row = state.text.offset_to_point(selected_range.end).row;
            if state.masked {
                selected_range.start = masked_display_offset(&state.text, selected_range.start);
                selected_range.end = masked_display_offset(&state.text, selected_range.end);
                cursor = masked_display_offset(&state.text, cursor);
            }

            let affinity = is_active && state.cursor_line_end_affinity;
            let (cursor_pos, cursor_row_height) = caret_for(cursor_row, cursor, affinity);
            let (cursor_start, _) = caret_for(sel_start_row, selected_range.start, false);
            let (cursor_end, _) = caret_for(sel_end_row, selected_range.end, false);
            let cursor_height = 0.85 * cursor_row_height;

            if is_active {
                current_row = Some(cursor_row);

                let selection_changed = state.last_selected_range != Some(selected_range);
                let auto_scrolling = state.auto_scroll.is_active();
                if selection_changed && !is_selected_all {
                    // For Right alignment use 0 margin: cursor is clamped to bounds separately,
                    // so we never scroll the text for cursor-at-edge, avoiding a first-click jump.
                    let safety_margin = match last_layout.text_align {
                        TextAlign::Left => RIGHT_MARGIN,
                        TextAlign::Right => px(0.),
                        TextAlign::Center => CURSOR_WIDTH,
                    };

                    scroll_offset.x = if scroll_offset.x + cursor_pos.x
                        > (bounds.size.width - line_number_width - safety_margin)
                    {
                        // cursor is out of right
                        bounds.size.width - line_number_width - safety_margin - cursor_pos.x
                    } else if scroll_offset.x + cursor_pos.x < px(0.) {
                        // cursor is out of left
                        -cursor_pos.x
                    } else {
                        scroll_offset.x
                    };

                    // Vertical cursor-follow is suppressed while auto-scroll manages the y axis,
                    // to prevent fighting the background scroll task.
                    if !auto_scrolling {
                        let sticky_margin =
                            state.sticky_margin_for(cursor_row, line_height, bounds.size.height);
                        // Scroll straight to the caret's line. This runs only on
                        // the frame the selection changed, so a one-line step
                        // would leave a far-off caret (e.g. after typing at the
                        // end of a long paste) outside the viewport.
                        scroll_offset.y = if scroll_offset.y + cursor_pos.y
                            > bounds.size.height - top_bottom_margin
                        {
                            // cursor is out of bottom
                            bounds.size.height - top_bottom_margin - cursor_pos.y
                        } else if scroll_offset.y + cursor_pos.y < top_bottom_margin + sticky_margin {
                            // cursor is out of top
                            // lumiStudio: 고정 스크롤 띠 아래로(sticky_scroll.rs).
                            (top_bottom_margin + sticky_margin - cursor_pos.y).min(px(0.))
                        } else {
                            scroll_offset.y
                        };
                    }

                    // For selection to move scroll
                    if selection.reversed {
                        if scroll_offset.x + cursor_start.x < px(0.) {
                            // selection start is out of left
                            scroll_offset.x = -cursor_start.x;
                        }
                        if !auto_scrolling && scroll_offset.y + cursor_start.y < px(0.) {
                            // selection start is out of top
                            scroll_offset.y = -cursor_start.y;
                        }
                    } else {
                        // TODO: Consider to remove this part,
                        // maybe is not necessary (But selection_reversed is needed).
                        if scroll_offset.x + cursor_end.x <= px(0.) {
                            // selection end is out of left
                            scroll_offset.x = -cursor_end.x;
                        }
                        if !auto_scrolling && scroll_offset.y + cursor_end.y <= px(0.) {
                            // selection end is out of top
                            scroll_offset.y = -cursor_end.y;
                        }
                    }
                }
            }

            // Apply the final horizontal offset to every caret after cursor-follow and
            // deferred scrolling have been resolved, regardless of selection order.
            let cursor_x = bounds.left() + cursor_pos.x + line_number_width;
            cursor_infos.push(CursorRenderInfo {
                bounds: Bounds::new(
                    point(
                        cursor_x,
                        bounds.top() + cursor_pos.y + ((cursor_row_height - cursor_height) / 2.),
                    ),
                    size(CURSOR_WIDTH, cursor_height),
                ),
                is_active,
            });
        }

        if let Some(deferred_scroll_offset) = state.deferred_scroll_offset {
            scroll_offset = deferred_scroll_offset;
        }
        scroll_offset.x = clamp_horizontal_scroll_offset(
            scroll_offset.x,
            scroll_size.width,
            bounds.size.width,
            last_layout.text_align,
        );
        for info in &mut cursor_infos {
            info.bounds.origin.x += scroll_offset.x;
            // Right-aligned text keeps the caret inside the viewport edge.
            if last_layout.text_align == TextAlign::Right {
                info.bounds.origin.x = info.bounds.origin.x.min(bounds.right() - CURSOR_WIDTH);
            }
        }
        scroll_offset.y =
            clamp_vertical_scroll_offset(scroll_offset.y, scroll_size.height, bounds.size.height);

        bounds.origin = bounds.origin + scroll_offset;

        (cursor_infos, scroll_offset, current_row)
    }

    /// Layout the match range to a Path.
    pub(crate) fn layout_match_range(
        range: Range<usize>,
        last_layout: &LastLayout,
        bounds: &Bounds<Pixels>,
    ) -> Option<Path<Pixels>> {
        let corners = Self::layout_range_corners(&range, last_layout)?;
        let origin = bounds.origin + point(last_layout.line_number_width, px(0.));
        let mut builder = gpui::PathBuilder::fill();
        // lumiStudio: 코드 렌즈 줄로 행이 끊기면 끊긴 덩어리마다 따로 닫는다(틈을 칠하지 않게).
        for group in contiguous_corner_groups(&corners) {
            let points = frame_outline_points(group);
            builder.move_to(origin + *points.first()?);
            for point in points.iter().skip(1) {
                builder.line_to(origin + *point);
            }
            builder.close();
        }
        builder.build().ok()
    }

    /// lumiStudio: `FillFullWidth` — 범위가 걸친 화면 행을 텍스트 영역 왼쪽 끝부터
    /// 보이는 영역 오른쪽 끝까지 칠한다(가로 스크롤을 따라가며 어긋나지 않는다).
    /// 코드 렌즈 줄로 끊긴 덩어리는 따로 닫아 렌즈 줄은 칠하지 않는다.
    pub(crate) fn layout_full_width_range(
        range: &Range<usize>,
        last_layout: &LastLayout,
        bounds: &Bounds<Pixels>,
        content_mask: Bounds<Pixels>,
    ) -> Option<Path<Pixels>> {
        let mut corners = Self::layout_range_corners(range, last_layout)?;
        let origin = bounds.origin + point(last_layout.line_number_width, px(0.));
        let left = content_mask.left() + last_layout.line_number_width - origin.x;
        let right = (content_mask.right() - origin.x).max(left);
        for c in corners.iter_mut() {
            c.top_left.x = left;
            c.bottom_left.x = left;
            c.top_right.x = right;
            c.bottom_right.x = right;
        }
        let mut builder = gpui::PathBuilder::fill();
        for group in contiguous_corner_groups(&corners) {
            let points = frame_outline_points(group);
            builder.move_to(origin + *points.first()?);
            for point in points.iter().skip(1) {
                builder.line_to(origin + *point);
            }
            builder.close();
        }
        builder.build().ok()
    }

    /// Project a buffer range through the visible (non-folded) shaped lines.
    /// Half-open intersections give soft-wrap ends their trailing affinity and
    /// prevent ranges on later lines from painting an earlier line's first glyph.
    fn layout_range_corners(
        range: &Range<usize>,
        last_layout: &LastLayout,
    ) -> Option<Vec<Corners<Point<Pixels>>>> {
        let range = range.start.max(last_layout.visible_range_offset.start)
            ..range.end.min(last_layout.visible_range_offset.end);
        if range.is_empty() {
            return None;
        }

        let mut corners = Vec::new();
        for (vi, (&line_offset, line)) in last_layout
            .visible_line_byte_offsets
            .iter()
            .zip(last_layout.lines.iter())
            .enumerate()
        {
            // lumiStudio: 줄 위쪽 y 표(코드 렌즈 줄을 셈한다).
            let mut y = last_layout.line_top(vi);
            let mut offset = line_offset;
            let alignment = last_layout.alignment_offset(line.longest_width);
            // lumiStudio 8차 E: 줄 글자 배율만큼 행이 높다.
            let row_h = line.row_height(last_layout.line_height);
            for (row, shaped) in line.wrapped_lines.iter().enumerate() {
                let end = offset + shaped.len;
                let start_ix = range.start.max(offset);
                let end_ix = range.end.min(end);
                let is_last = row + 1 == line.wrapped_lines.len();
                // A selected newline has a one-space cell, including empty lines.
                // A wrap boundary is not a newline and must not get such a cell.
                let newline = is_last && range.start <= end && range.end > end;
                if start_ix < end_ix || newline {
                    let indent = if row == 0 { px(0.) } else { line.wrap_indent };
                    let left = alignment + indent + shaped.x_for_index(start_ix.min(end) - offset);
                    let right = alignment
                        + indent
                        + if newline {
                            shaped.width + last_layout.space_width
                        } else {
                            shaped.x_for_index(end_ix - offset)
                        };
                    corners.push(Corners {
                        top_left: point(left, y),
                        top_right: point(right, y),
                        bottom_left: point(left, y + row_h),
                        bottom_right: point(right, y + row_h),
                    });
                }
                offset = end;
                y += row_h;
            }
        }
        (!corners.is_empty()).then_some(corners)
    }

    fn layout_range_decorations(
        &self,
        last_layout: &LastLayout,
        bounds: &Bounds<Pixels>,
        window: &Window,
        content_mask: Bounds<Pixels>,
        cx: &App,
    ) -> (Vec<(Path<Pixels>, Hsla)>, Vec<(Path<Pixels>, Hsla)>) {
        let state = self.state.read(cx);
        let mut fills = Vec::new();
        let mut frames = Vec::new();
        // Query separate buffer spans across folds instead of scanning annotations
        // in the hidden text between the first and last visible buffer offsets.
        let mut visible_spans: Vec<Range<usize>> = Vec::new();
        for (&offset, line) in last_layout
            .visible_line_byte_offsets
            .iter()
            .zip(last_layout.lines.iter())
        {
            let end = (offset + line.len() + 1).min(last_layout.visible_range_offset.end);
            if let Some(previous) = visible_spans.last_mut().filter(|span| span.end == offset) {
                previous.end = end;
            } else if offset < end {
                visible_spans.push(offset..end);
            }
        }
        for decoration in state.extras.range_decorations(&visible_spans) {
            match decoration.style() {
                RangeDecorationStyle::Fill => {
                    let color = decoration
                        .color()
                        .unwrap_or(state.editor_style.foreground.opacity(0.12));
                    if let Some(path) =
                        Self::layout_match_range(decoration.range().clone(), last_layout, bounds)
                    {
                        fills.push((path, color));
                    }
                }
                // lumiStudio: 글자 끝이 아니라 편집 영역 오른쪽 끝(보이는 폭)까지 칠한다.
                RangeDecorationStyle::FillFullWidth => {
                    let color = decoration
                        .color()
                        .unwrap_or(state.editor_style.foreground.opacity(0.12));
                    if let Some(path) = Self::layout_full_width_range(
                        decoration.range(),
                        last_layout,
                        bounds,
                        content_mask,
                    ) {
                        fills.push((path, color));
                    }
                }
                // lumiStudio (2026-11-19): 접힌 이어지는 행마다 세로 띠(continuation_rows.rs).
                RangeDecorationStyle::ContinuationStrip { dx, width } => {
                    let color = decoration.color().unwrap_or(state.editor_style.foreground);
                    let rects = super::continuation_rows::strip_rects(decoration.range(), dx, width, last_layout);
                    let origin = bounds.origin + point(last_layout.line_number_width, px(0.));
                    let mut builder = gpui::PathBuilder::fill();
                    for r in &rects {
                        builder.move_to(origin + r.origin);
                        builder.line_to(origin + r.top_right());
                        builder.line_to(origin + r.bottom_right());
                        builder.line_to(origin + r.bottom_left());
                        builder.close();
                    }
                    if !rects.is_empty()
                        && let Ok(path) = builder.build()
                    {
                        fills.push((path, color));
                    }
                }
                RangeDecorationStyle::Frame => {
                    let color = decoration.color().unwrap_or(state.editor_style.foreground);
                    let Some(corners) = Self::layout_range_corners(decoration.range(), last_layout)
                    else {
                        continue;
                    };
                    let origin = bounds.origin + point(last_layout.line_number_width, px(0.));
                    // lumiStudio: 코드 렌즈 줄로 끊긴 덩어리마다 테두리를 따로 그린다.
                    for group in contiguous_corner_groups(&corners) {
                        let corners = pad_frame_corners(group, px(1.));
                        let points = frame_outline_points(&corners)
                            .into_iter()
                            .map(|point| origin + point)
                            .collect::<Vec<_>>();
                        let (stroke_width, points) =
                            snap_frame_outline(&points, px(1.), window.scale_factor());
                        let points = clamp_frame_to_content_mask(points, stroke_width, content_mask);
                        let Some(first) = points.first().copied() else {
                            continue;
                        };
                        let mut builder = gpui::PathBuilder::stroke(stroke_width);
                        builder.move_to(first);
                        for point in points.iter().skip(1) {
                            builder.line_to(*point);
                        }
                        builder.close();
                        if let Ok(path) = builder.build() {
                            frames.push((path, color));
                        }
                    }
                }
            }
        }
        (fills, frames)
    }

    fn layout_search_matches(
        &self,
        last_layout: &LastLayout,
        bounds: &Bounds<Pixels>,
        cx: &mut App,
    ) -> Vec<(Path<Pixels>, bool)> {
        let state = self.state.read(cx);
        if !state.search_session.is_active() {
            return vec![];
        }
        let ranges = state.search_session.matcher.matched_ranges();
        let current_match_ix = state.search_session.matcher.current_match_index();

        // Matches are sorted and do not overlap, so only the ones that reach
        // into the visible range need a layout.
        let visible_range = &last_layout.visible_range_offset;
        let first = ranges.partition_point(|range| range.end <= visible_range.start);
        let mut paths = Vec::new();
        for (index, range) in ranges
            .iter()
            .enumerate()
            .skip(first)
            .take_while(|(_, range)| range.start < visible_range.end)
        {
            if let Some(path) = Self::layout_match_range(range.clone(), last_layout, bounds) {
                paths.push((path, current_match_ix == index));
            }
        }

        paths
    }

    fn layout_hover_highlight(
        &self,
        last_layout: &LastLayout,
        bounds: &Bounds<Pixels>,
        cx: &mut App,
    ) -> Option<Path<Pixels>> {
        let state = self.state.read(cx);
        let Some(symbol_range) = state.extras.hover_symbol_range() else {
            return None;
        };

        Self::layout_match_range(symbol_range, last_layout, bounds)
    }

    fn layout_document_colors(
        &self,
        document_colors: &[(Range<usize>, Hsla)],
        last_layout: &LastLayout,
        bounds: &Bounds<Pixels>,
        _cx: &mut App,
    ) -> Vec<(Path<Pixels>, Hsla)> {
        let mut paths = vec![];
        for (range, color) in document_colors.iter() {
            if let Some(path) = Self::layout_match_range(range.clone(), last_layout, bounds) {
                paths.push((path, *color));
            }
        }

        paths
    }

    fn layout_selections(
        &self,
        last_layout: &LastLayout,
        bounds: &mut Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<Path<Pixels>> {
        let state = self.state.read(cx);
        // lumiStudio: 비활성 선택색이 있으면 초점이 없어도 선택을 그린다(`inactive_selection.rs`).
        if !state.has_selection_focus(window, cx) && !state.paints_unfocused_selection() {
            return vec![];
        }

        let active_id = state.active_selection().id;
        let mut paths = Vec::new();

        for selection in state.selections.iter() {
            let is_active = selection.id == active_id;
            let mut selected_range = *selection;

            // IME composition replaces the active selection with a collapsed
            // caret, so it never paints a selection highlight.
            if is_active {
                if let Some(ime_marked_range) = &state.ime_marked_range {
                    if !ime_marked_range.is_empty() {
                        selected_range = (ime_marked_range.end..ime_marked_range.end).into();
                    }
                }
            }
            if selected_range.is_empty() {
                continue;
            }

            if state.masked {
                selected_range.start = masked_display_offset(&state.text, selected_range.start);
                selected_range.end = masked_display_offset(&state.text, selected_range.end);
            }

            let (start_ix, end_ix) = if selected_range.start < selected_range.end {
                (selected_range.start, selected_range.end)
            } else {
                (selected_range.end, selected_range.start)
            };

            let range = start_ix.max(last_layout.visible_range_offset.start)
                ..end_ix.min(last_layout.visible_range_offset.end);

            if range.is_empty() {
                continue;
            }

            // A selected token shows its own selected state, so the text
            // highlight stops at its edges instead of painting behind it.
            let mut start = range.start;
            if state.tokens_visible() {
                let spans = state.token_spans();
                let first = spans.partition_point(|s| s.range().end <= range.start);
                for span in spans[first..]
                    .iter()
                    .take_while(|s| s.range().start < range.end)
                {
                    if start < span.range().start {
                        paths.extend(Self::layout_match_range(
                            start..span.range().start,
                            last_layout,
                            bounds,
                        ));
                    }
                    start = span.range().end.max(start);
                }
            }
            if start < range.end {
                paths.extend(Self::layout_match_range(
                    start..range.end,
                    last_layout,
                    bounds,
                ));
            }
        }

        paths
    }

    /// Calculate the visible range of lines in the viewport.
    ///
    /// Returns
    ///
    /// - visible_range: The visible range is based on unwrapped lines (Zero based).
    /// - visible_buffer_lines: Indices of non-hidden buffer lines within the visible range.
    /// - visible_top: The top position of the first visible line in the scroll viewport.
    fn calculate_visible_range(
        &self,
        state: &InputBaseState<M>,
        line_height: Pixels,
        input_height: Pixels,
    ) -> (Range<usize>, Vec<usize>, Pixels) {
        // Add extra rows to avoid showing empty space when scroll to bottom.
        let extra_rows = 1;
        if state.is_single_line() {
            return (0..1, vec![0], px(0.));
        }

        let total_lines = state.display_map.wrap_row_count();
        let display_count = state.display_map.display_row_count();
        let buffer_line_count = state.display_map.buffer_line_count();
        if display_count == 0 || buffer_line_count == 0 {
            return (0..0, Vec::new(), px(0.));
        }

        let mut scroll_top = if let Some(deferred_scroll_offset) = state.deferred_scroll_offset {
            deferred_scroll_offset.y
        } else {
            state.scroll_handle.offset().y
        };
        // Clamp as `layout_cursors` does, so we lay out the rows we paint.
        // Ghost lines are left out: a tighter clamp only lays out extra rows
        // above, and the last row stays in range.
        // lumiStudio: 렌즈 줄도 한 줄 높이다(code_lens.rs).
        let lens_rows = state.display_map.code_lens_row_count();
        // lumiStudio 8차 E: 소수 높이(줄마다 다른 높이)가 있으면 화소 누적 표(row_heights.rs).
        let fractional = state.display_map.has_fractional_rows();
        let content_height = if fractional {
            line_height * (total_lines as f32 + state.display_map.extra_row_units())
        } else {
            line_height * (total_lines + lens_rows)
        };
        let scroll_height = content_height
            + bottom_room(
                content_height,
                input_height,
                empty_bottom_height(
                    state.is_code_editor(),
                    state.scroll_beyond_last_line,
                    input_height,
                    line_height,
                ),
            );
        scroll_top = clamp_vertical_scroll_offset(scroll_top, scroll_height, input_height);

        // Display rows are uniformly `line_height` tall, so the visible window maps
        // directly to a display-row range.
        let viewport_top = (-scroll_top).max(px(0.));
        let viewport_bottom = viewport_top + input_height;
        let line_height_f = f32::from(line_height);
        // lumiStudio: 세로 행은 시각 행(표시 행 + 렌즈 줄)이다. 렌즈 줄은 그 닻 줄로.
        let visual_count = display_count + lens_rows;
        let to_display = |visual: usize| match state.display_map.resolve_visual_row(visual) {
            Ok(row) | Err(row) => row.min(display_count - 1),
        };
        let (first_display, last_display) = if fractional {
            (
                state.display_map.display_row_at_y(viewport_top, line_height).min(display_count - 1),
                state.display_map.display_row_at_y(viewport_bottom, line_height).min(display_count - 1),
            )
        } else {
            (
                to_display(((f32::from(viewport_top) / line_height_f).floor() as usize).min(visual_count - 1)),
                to_display(((f32::from(viewport_bottom) / line_height_f).ceil() as usize).min(visual_count - 1)),
            )
        };

        let start_line = state.display_map.display_row_to_buffer_line(first_display);
        let end_line = state.display_map.display_row_to_buffer_line(last_display);

        // y of the top of the first visible buffer line (in content space).
        let visible_top = match state
            .display_map
            .buffer_line_to_display_row_range(start_line)
        {
            Some(range) => state.display_map.y_for_display_row(range.start, line_height),
            None => state.display_map.y_for_display_row(first_display, line_height),
        };

        let visible_range = start_line..(end_line + 1 + extra_rows).min(buffer_line_count);

        // Collect non-hidden buffer lines within the visible range
        let mut visible_buffer_lines = Vec::with_capacity(visible_range.len());
        for ix in visible_range.clone() {
            if state.display_map.visible_wrap_row_count_for_buffer_line(ix) > 0 {
                visible_buffer_lines.push(ix);
            }
        }

        (visible_range, visible_buffer_lines, visible_top)
    }

    /// Return (line_number_width, line_number_len)
    fn layout_line_numbers(
        state: &InputBaseState<M>,
        text: &Rope,
        font_size: Pixels,
        style: &TextStyle,
        window: &mut Window,
    ) -> (Pixels, usize) {
        let total_lines = text.lines_len();
        // Reserve three digits for small documents, then follow the actual
        // line count up to seven digits.
        let line_number_len = line_number_len_min(
            total_lines,
            state.min_line_number_digits.unwrap_or(if state.compact_gutter { 2 } else { MIN_LINE_NUMBER_DIGITS }),
        );

        let mut line_number_width = if state.mode.line_number() {
            let empty_line_number = window.text_system().shape_line(
                "0".repeat(line_number_len).into(), // lumiStudio: '+'는 비례 글꼴에서 숫자보다 훨씬 넓다
                font_size,
                &[TextRun {
                    len: line_number_len,
                    font: style.font(),
                    color: gpui::black(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                }],
                None,
            );

            empty_line_number.width + line_number_margin(state.compact_gutter)
        } else if state.is_code_editor() {
            line_number_margin(state.compact_gutter)
        } else {
            px(0.)
        };

        if state.mode.is_folding() {
            // Add extra space for fold icons
            line_number_width += fold_hitbox_width(state.compact_gutter)
        }
        // lumiStudio: 북마크 칸(가장 왼쪽, 줄 번호 앞). 줄 번호는 이 너비만큼 오른쪽으로 밀어 그린다.
        if state.display_map.bookmarks.gutter() && line_number_width > px(0.) {
            line_number_width += crate::input::bookmarks::BOOKMARK_GUTTER_WIDTH;
        }
        // lumiStudio: 진단 심각도 칸(북마크 칸 오른쪽, 줄 번호 앞). 북마크가 있는 줄에도 표식이 보인다.
        if line_number_width > px(0.) {
            line_number_width += crate::input::diagnostic_marks::diagnostic_gutter_width(state.mode.diagnostics());
            // lumiStudio: 거터 줄 단추 칸(진단 칸 오른쪽, 줄 번호 앞). 처리기를 건 편집기에만.
            line_number_width += crate::input::gutter_actions::gutter_action_width(&state.display_map.gutter_actions);
        }

        (line_number_width, line_number_len)
    }

    /// Layout shaped lines for whitespace indicators (space and tab).
    ///
    /// Returns `WhitespaceIndicators` with shaped lines for space and tab characters.
    fn layout_whitespace_indicators(
        state: &InputBaseState<M>,
        text_size: Pixels,
        style: &TextStyle,
        window: &mut Window,
        _cx: &App,
    ) -> Option<WhitespaceIndicators> {
        if !state.show_whitespaces {
            return None;
        }

        let invisible_color = state
            .editor_style
            .editor_invisible
            .unwrap_or(state.editor_style.muted_foreground);

        let space_font_size = text_size.half();
        let tab_font_size = text_size;

        let space_text = SharedString::new_static("•");
        let space = window.text_system().shape_line(
            space_text.clone(),
            space_font_size,
            &[TextRun {
                len: space_text.len(),
                font: style.font(),
                color: invisible_color,
                background_color: None,
                underline: None,
                strikethrough: None,
            }],
            None,
        );

        let tab_text = SharedString::new_static("→");
        let tab = window.text_system().shape_line(
            tab_text.clone(),
            tab_font_size,
            &[TextRun {
                len: tab_text.len(),
                font: style.font(),
                color: invisible_color,
                background_color: None,
                underline: None,
                strikethrough: None,
            }],
            None,
        );

        Some(WhitespaceIndicators { space, tab })
    }

    /// Compute inline completion ghost lines for rendering.
    ///
    /// Returns (first_line, ghost_lines) where:
    /// - first_line: Shaped text for the first line (goes after cursor on same line)
    /// - ghost_lines: Shaped lines for subsequent lines (shift content down)
    fn layout_inline_completion(
        state: &InputBaseState<M>,
        visible_range: &Range<usize>,
        font_size: Pixels,
        window: &mut Window,
        _cx: &App,
    ) -> (Option<ShapedLine>, Vec<ShapedLine>) {
        // Must be focused to show inline completion
        if !state.focus_handle.is_focused(window) {
            return (None, vec![]);
        }

        let Some(completion_item) = state.extras.inline_completion_item() else {
            return (None, vec![]);
        };

        // Get cursor row from cursor position
        let cursor_row = state.cursor_position().line as usize;

        // Only show if cursor row is visible
        if cursor_row < visible_range.start || cursor_row >= visible_range.end {
            return (None, vec![]);
        }

        let completion_text = &completion_item.insert_text;
        let completion_color = state.editor_style.muted_foreground.opacity(0.5);

        let text_style = window.text_style();
        let font = text_style.font();

        let lines: Vec<&str> = completion_text.split('\n').collect();
        if lines.is_empty() {
            return (None, vec![]);
        }

        // Shape first line (goes after cursor)
        let first_text: SharedString = lines[0].to_string().into();
        let first_line = if !first_text.is_empty() {
            let first_run = TextRun {
                len: first_text.len(),
                font: font.clone(),
                color: completion_color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            Some(
                window
                    .text_system()
                    .shape_line(first_text, font_size, &[first_run], None),
            )
        } else {
            None
        };

        // Shape ghost lines (lines 2+ that shift content down)
        let ghost_lines: Vec<ShapedLine> = lines[1..]
            .iter()
            .map(|line_text| {
                let text: SharedString = line_text.to_string().into();
                let len = text.len().max(1); // Ensure at least 1 for empty lines
                let run = TextRun {
                    len,
                    font: font.clone(),
                    color: completion_color,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                // Use space for empty lines so they take up height
                let shaped_text = if text.is_empty() { " ".into() } else { text };
                window
                    .text_system()
                    .shape_line(shaped_text, font_size, &[run], None)
            })
            .collect();

        (first_line, ghost_lines)
    }

    /// Return (line_number_width, line_number_len)
    /// Layout fold icon hitboxes during prepaint phase.
    ///
    /// This creates hitboxes for the fold icon area, positioned to the right of line numbers.
    /// Icons are created and prepainted here to avoid panics.
    /// lumiStudio: 보이는 코드 렌즈 줄 요소(code_lens.rs). 렌즈 줄은 닻 줄 위 한 줄, 항목은 닻 줄 들여쓰기에서 시작하고
    /// 가로 스크롤을 따른다. 캐럿 줄 뒤 유령 줄만큼 글이 밀리면 렌즈도 같이 민다.
    #[allow(clippy::too_many_arguments)]
    fn layout_code_lens_rows(
        &self,
        last_layout: &LastLayout,
        bounds: &Bounds<Pixels>,
        original_x: Pixels,
        input_width: Pixels,
        text_size: Pixels,
        current_row: Option<usize>,
        ghost_lines_height: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) -> (Vec<AnyElement>, Vec<Bounds<Pixels>>) {
        if last_layout.lens_rows.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let (rows, info) = {
            let state = self.state.read(cx);
            let ghost_vi =
                current_row.and_then(|row| last_layout.visible_buffer_lines.iter().position(|&l| l == row));
            let scroll_x = bounds.origin.x - original_x;
            let rows: Vec<crate::input::code_lens::LensRowPlacement> = last_layout
                .lens_rows
                .iter()
                .map(|&(vi, top)| {
                    let line = last_layout.visible_buffer_lines[vi];
                    let text = state.text.slice_line(line);
                    let indent = text.chars().take_while(|c| *c == ' ' || *c == '\t').map(char::len_utf8).sum::<usize>();
                    let indent_x = last_layout.lines[vi]
                        .position_for_index(indent, last_layout, false)
                        .map_or(px(0.), |p| p.x);
                    let shift = if ghost_vi.is_some_and(|g| vi > g) { ghost_lines_height } else { px(0.) };
                    crate::input::code_lens::LensRowPlacement { line, top: top + shift, indent_x: indent_x + scroll_x }
                })
                .collect();
            let info = crate::input::code_lens::LensPaintInfo::new(state, &rows, text_size);
            (rows, info)
        };
        let Some(info) = info else { return (Vec::new(), Vec::new()) };
        // lumiStudio: 렌즈 줄 화면 사각형(마우스가 렌즈 줄 위면 호버 카드를 억제한다).
        let rects = rows
            .iter()
            .map(|r| {
                Bounds::new(
                    point(original_x + last_layout.line_number_width, bounds.origin.y + r.top),
                    size((input_width - last_layout.line_number_width).max(px(1.)), last_layout.line_height),
                )
            })
            .collect();
        let elements = crate::input::code_lens::layout_code_lenses(
            info,
            &rows,
            original_x + last_layout.line_number_width,
            bounds.origin.y,
            (input_width - last_layout.line_number_width).max(px(1.)),
            last_layout.line_height,
            self.state.clone(),
            window,
            cx,
        );
        (elements, rects)
    }

    fn layout_fold_icons(
        &self,
        origin_x: Pixels,
        bounds: &Bounds<Pixels>,
        last_layout: &LastLayout,
        window: &mut Window,
        cx: &mut App,
    ) -> FoldIconLayout {
        // First pass: collect fold information from state
        struct FoldInfo {
            buffer_line: usize,
            is_folded: bool,
            display_row: usize,
            offset_y: Pixels,
        }

        let line_number_hitbox = window.insert_hitbox(
            Bounds::new(
                point(origin_x, bounds.origin.y + last_layout.visible_top),
                size(last_layout.line_number_width, bounds.size.height),
            ),
            HitboxBehavior::Normal,
        );

        let mut icon_layout = FoldIconLayout {
            line_number_hitbox,
            icons: vec![],
        };

        let fold_infos: Vec<FoldInfo> = {
            let state = self.state.read(cx);
            if !state.mode.is_folding() {
                return icon_layout;
            }

            let mut infos = Vec::with_capacity(last_layout.visible_buffer_lines.len());

            for (vi, &buffer_line) in last_layout.visible_buffer_lines.iter().enumerate() {
                // lumiStudio: 줄 위쪽 y 표(코드 렌즈 줄을 셈한다).
                let offset_y = last_layout.line_top(vi);
                if state.display_map.is_fold_candidate(buffer_line) {
                    let is_folded = state.display_map.is_folded_at(buffer_line);
                    infos.push(FoldInfo {
                        buffer_line,
                        is_folded,
                        display_row: buffer_line,
                        offset_y,
                    });
                }
            }

            infos
        }; // state is dropped here

        // Second pass: create and prepaint icons
        let line_height = last_layout.line_height;
        let compact = self.state.read(cx).compact_gutter;
        let (fold_hitbox_w, fold_icon_w) = (fold_hitbox_width(compact), fold_icon_width(compact));
        let line_number_width = last_layout.line_number_width - line_number_margin(compact) - fold_hitbox_w;
        let icon_relative_pos = point(
            (fold_hitbox_w - fold_icon_w).half(),
            (line_height - fold_icon_w).half(),
        );

        for (ix, info) in fold_infos.iter().enumerate() {
            // Position fold icon to the right of line numbers.
            // Use origin_x (unscrolled) so icons stay fixed in the gutter during horizontal scroll.
            let fold_icon_bounds = Bounds::new(
                point(
                    origin_x + icon_relative_pos.x + line_number_width,
                    bounds.origin.y + icon_relative_pos.y + info.offset_y,
                ),
                size(fold_hitbox_w, line_height),
            );

            // Create and prepaint icon
            let child = self
                .state
                .read(cx)
                .editor_style
                .fold_icon_renderer
                .as_ref()
                .map(|render| render(ix, info.is_folded))
                .unwrap_or_else(|| {
                    let (path, svg) = if info.is_folded {
                        ("input-fold-chevron-right", FOLD_CHEVRON_RIGHT_SVG)
                    } else {
                        ("input-fold-chevron-down", FOLD_CHEVRON_DOWN_SVG)
                    };
                    gpui::canvas(
                        |_, _, _| {},
                        move |bounds, _, window, cx| {
                            let color = window.text_style().color;
                            let _ = window.paint_svg(
                                bounds,
                                path.into(),
                                Some(svg),
                                gpui::TransformationMatrix::default(),
                                color,
                                cx,
                            );
                        },
                    )
                    .size(fold_icon_w)
                    .into_any_element()
                });
            let fold_line = info.buffer_line;
            let mut icon = gpui::div()
                .id(("fold", ix))
                // lumiStudio: 시험이 그린 자리를 읽는다(좁은 거터 접기 아이콘이 잘리지 않는지).
                .debug_selector(move || format!("lumi-fold-icon-{fold_line}"))
                .size(fold_icon_w)
                .child(child)
                .on_mouse_down(MouseButton::Left, {
                    let state = self.state.clone();
                    let buffer_line = info.buffer_line;
                    move |_, _: &mut Window, cx: &mut App| {
                        cx.stop_propagation();

                        state.update(cx, |state, cx| {
                            state.display_map.toggle_fold(buffer_line);
                            cx.notify();
                        });
                    }
                })
                .into_any_element();

            icon.prepaint_as_root(
                fold_icon_bounds.origin,
                fold_icon_bounds.size.into(),
                window,
                cx,
            );

            icon_layout
                .icons
                .push((info.display_row, info.is_folded, icon));
        }

        icon_layout
    }

    /// Paint fold icons using prepaint hitboxes.
    ///
    /// This handles:
    /// - Rendering fold icons (chevron-right for folded, chevron-down for expanded)
    /// - Mouse click handling to toggle fold state
    /// - Cursor style changes on hover
    /// - Only show icon on hover or for current line
    fn paint_fold_icons(
        &mut self,
        fold_icon_layout: &mut FoldIconLayout,
        current_row: Option<usize>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let is_hovered = fold_icon_layout.line_number_hitbox.is_hovered(window);
        if !fold_icon_layout.icons.is_empty() {
            // Mouse moves do not repaint the editor, so repaint when the pointer
            // enters or leaves the gutter to show or hide the hover chevrons.
            let hitbox = fold_icon_layout.line_number_hitbox.clone();
            let entity_id = self.state.entity_id();
            window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
                if phase.bubble() && hitbox.is_hovered(window) != is_hovered {
                    cx.notify(entity_id);
                }
            });
        }
        for (display_row, is_folded, icon) in fold_icon_layout.icons.iter_mut() {
            let is_current_line = current_row == Some(*display_row);

            if !is_hovered && !is_current_line && !*is_folded {
                continue;
            }

            icon.paint(window, cx);
        }
    }

    fn token_element(
        &self,
        token: &super::InlineTokenContext,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        use gpui::{
            InteractiveElement as _, StatefulInteractiveElement as _, prelude::FluentBuilder as _,
        };
        let presentation = self.state.read(cx).token_presentation.clone();
        let child = presentation.render(token, window, cx);
        // Preserve interaction state only for the same token occurrence and
        // hover eligibility. Replacements and re-enabling start fresh.
        let start = token.range().start;
        let down_state = self.state.clone();
        let click_state = self.state.clone();
        let move_state = self.state.clone();
        let hover_state = self.state.clone();
        let hover_token = token.token().clone();
        let disabled = token.is_disabled();
        let hover_enabled = presentation.has_hover_listener() && !disabled;
        let id = gpui::ElementId::from(("inline-token", start));
        let id = gpui::ElementId::from((id, token.token().id().clone()));
        let id = gpui::ElementId::from((id, token.token().text().clone()));
        let id = gpui::ElementId::from((id, token.token().label().clone()));
        let id = gpui::ElementId::from((
            id,
            gpui::SharedString::from(if hover_enabled {
                "hover-enabled"
            } else {
                "hover-disabled"
            }),
        ));
        let accessible = presentation.has_listener() && !disabled;
        let accessible_state = self.state.clone();
        gpui::div()
            .id(id)
            .flex()
            .items_center()
            .h(token.line_height())
            .max_w(token.available_width())
            .overflow_hidden()
            // A token is an object, not text: the arrow, never the I-beam.
            .cursor_default()
            .when(accessible, |this| {
                this.role(gpui::Role::Button)
                    .aria_label(token.token().label().clone())
                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                        let state = accessible_state.read(cx);
                        let activation = state
                            .token_spans()
                            .iter()
                            .find(|s| s.range().start == start)
                            .and_then(|span| {
                                state.range_to_bounds(&span.range()).and_then(|bounds| {
                                    state.token_activation(
                                        start,
                                        bounds,
                                        gpui::ClickEvent::Keyboard(gpui::KeyboardClickEvent {
                                            bounds,
                                            ..Default::default()
                                        }),
                                    )
                                })
                            });
                        if let Some((listener, event)) = activation {
                            listener(&event, window, cx);
                        }
                    })
            })
            .capture_any_mouse_down(move |_, window, cx| {
                if disabled {
                    window.prevent_default();
                    cx.stop_propagation();
                }
            })
            .capture_any_mouse_up(move |_, window, cx| {
                if disabled {
                    window.prevent_default();
                    cx.stop_propagation();
                }
            })
            .capture_key_down(move |_, _, cx| {
                if disabled {
                    cx.stop_propagation();
                }
            })
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                if window.default_prevented() {
                    return;
                }
                down_state.update(cx, |state, cx| {
                    state.pressed_token = None;
                    if event.click_count == 2 {
                        if let Some(span) = state
                            .token_spans()
                            .iter()
                            .find(|s| s.range().start == start)
                        {
                            state.set_selected_range(span.range(), cx);
                            state.focus(window, cx);
                            window.prevent_default();
                        }
                    } else if event.click_count == 1
                        && !event.modifiers.shift
                        && !event.modifiers.alt
                    {
                        state.pressed_token =
                            Some((start, state.document_revision, event.position));
                    }
                });
            })
            .on_mouse_move(move |event, _, cx| {
                move_state.update(cx, |state, _| {
                    if state.pressed_token.as_ref().is_some_and(|(_, _, p)| {
                        (event.position.x - p.x).abs() + (event.position.y - p.y).abs() > px(4.)
                    }) {
                        state.pressed_token = None;
                    }
                });
            })
            .on_click(move |event, window, cx| {
                let activation = click_state.update(cx, |state, cx| {
                    let (pressed, revision, _) = state.pressed_token.take()?;
                    if pressed != start || revision != state.document_revision {
                        return None;
                    }
                    if event.modifiers().shift || event.modifiers().alt {
                        return None;
                    }
                    let span = state
                        .token_spans()
                        .iter()
                        .find(|s| s.range().start == start)?
                        .clone();
                    // A click selects the whole token; opening it is the
                    // listener's decision.
                    state.set_selected_range(span.range(), cx);
                    let bounds = state.range_to_bounds(&span.range())?;
                    state.token_activation(start, bounds, event.clone())
                });
                if let Some((listener, event)) = activation {
                    listener(&event, window, cx);
                }
            })
            .on_hover(move |hovered, window, cx| {
                // Hover never selects or edits; it only reports presence so the
                // application can show a tooltip or run custom logic.
                let hovered = *hovered;
                let activation = hover_state.update(cx, |state, _| {
                    // Anchor to the real laid-out token rect, not the
                    // range-to-bounds guess: a token at a soft-wrap boundary
                    // would otherwise report a zero/negative width or a
                    // two-row height.
                    let bounds = if hovered {
                        state.token_bounds.get(&start).copied()?
                    } else {
                        // Exits use entry geometry even if an earlier callback
                        // removed the token and its current bounds.
                        Bounds::default()
                    };
                    state.token_hover(start, bounds, hovered, Some(&hover_token))
                });
                if let Some((listener, event)) = activation {
                    listener(&event, window, cx);
                }
            })
            .child(child)
            .into_any_element()
    }

    fn measure_tokens(
        &self,
        width: Pixels,
        line_height: Pixels,
        viewport: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) -> std::collections::HashMap<usize, (AnyElement, Size<Pixels>)> {
        // lumiStudio: 감출 범위(선택 줄 제외)를 폭 0 으로 랩에 넘긴다(conceal.rs, 없으면 아무 일 없음).
        if !self.state.read(cx).display_map.concealed.is_idle() {
            self.state.update(cx, |state, cx| state.sync_conceal_metrics(cx));
        }
        let style = window.text_style();
        let state = self.state.read(cx);
        let key = (
            style.font(),
            style.font_size.to_pixels(window.rem_size()),
            width,
            line_height,
            state.is_single_line() || !state.soft_wrap,
        );
        if !state.tokens_visible() {
            if state.token_layout_cache.is_none() {
                let mut exit = self.state.update(cx, |state, _| {
                    state.token_bounds.clear();
                    state.reconcile_token_hover()
                });
                while let Some((listener, event)) = exit {
                    listener(&event, window, cx);
                    exit = self
                        .state
                        .update(cx, |state, _| state.reconcile_token_hover());
                }
                return Default::default();
            }
            self.state.update(cx, |state, cx| {
                state.display_map.set_inline_metrics(Rc::from([]), cx);
                // lumiStudio: 토큰이 사라진 뒤에도 감춘 범위는 남긴다(conceal.rs).
                state.sync_conceal_metrics(cx);
            });
            let mut exit = self.state.update(cx, |state, _| {
                state.token_bounds.clear();
                state.reconcile_token_hover()
            });
            while let Some((listener, event)) = exit {
                listener(&event, window, cx);
                exit = self
                    .state
                    .update(cx, |state, _| state.reconcile_token_hover());
            }
            return Default::default();
        }
        let revision = state.document_revision;
        let cache = state.token_layout_cache.as_ref();
        let all = cache.is_none_or(|cache| {
            cache.key.as_ref() != Some(&key)
                || cache.revision != revision
                || state
                    .token_spans()
                    .iter()
                    .any(|span| !cache.widths.contains_key(span.token()))
        });
        let (visible, _, _) = self.calculate_visible_range(state, line_height, viewport);
        let start = state.text.line_start_offset(visible.start);
        let end = state.text.line_end_offset(visible.end.saturating_sub(1));
        let spans = state.token_spans();
        let first = if all {
            0
        } else {
            spans.partition_point(|s| s.range().end <= start)
        };
        let contexts: Vec<_> = spans[first..]
            .iter()
            .take_while(|s| all || s.range().start <= end)
            .filter(|span| {
                let range = span.range();
                (range.start <= end && range.end >= start)
                    || cache.is_none_or(|cache| {
                        cache.key.as_ref() != Some(&key) || !cache.widths.contains_key(span.token())
                    })
            })
            .map(|span| state.token_context(span, line_height, width))
            .collect();
        let mut elements = std::collections::HashMap::new();
        let mut measured = Vec::new();
        for token in contexts {
            let mut element = self.token_element(&token, window, cx);
            let size = element.layout_as_root(
                size(
                    gpui::AvailableSpace::MaxContent,
                    gpui::AvailableSpace::Definite(line_height),
                ),
                window,
                cx,
            );
            measured.push((token.token().clone(), size.width.min(width).max(px(1.))));
            elements.insert(token.range().start, (element, size));
        }
        self.state.update(cx, |state, cx| {
            let mut cache = state.token_layout_cache.take().unwrap_or_default();
            let mut changed = cache.key.as_ref() != Some(&key) || cache.revision != revision;
            if cache.key.as_ref() != Some(&key) {
                cache.widths.clear();
            }
            for (token, width) in measured {
                changed |= cache.widths.get(&token) != Some(&width);
                cache.widths.insert(token, width);
            }
            cache.key = Some(key);
            if changed {
                let spans = state.token_spans();
                let tokens: std::collections::HashSet<_> =
                    spans.iter().map(|s| s.token()).collect();
                cache.widths.retain(|token, _| tokens.contains(token));
                cache.metrics = spans
                    .iter()
                    .filter_map(|span| {
                        cache
                            .widths
                            .get(span.token())
                            .map(|width| (span.range(), *width))
                    })
                    .collect();
                cache.revision = revision;
                if state.is_single_line() || !state.soft_wrap {
                    let mut rows: Vec<_> = spans
                        .iter()
                        .map(|s| state.text.offset_to_point(s.range().start).row)
                        .collect();
                    rows.push(state.display_map.longest_row());
                    rows.sort_unstable();
                    rows.dedup();
                    cache.unwrapped_width = rows
                        .into_iter()
                        .map(|row| {
                            let start = state.text.line_start_offset(row);
                            let text = state.text.slice_line(row).to_string();
                            let mut offset = 0;
                            let mut width = px(0.);
                            let first = spans.partition_point(|s| s.range().end <= start);
                            for span in spans[first..]
                                .iter()
                                .take_while(|s| s.range().start < start + text.len())
                            {
                                let local = span.range().start - start..span.range().end - start;
                                let part = &text[offset..local.start];
                                width += window
                                    .text_system()
                                    .shape_line(
                                        part.to_owned().into(),
                                        style.font_size.to_pixels(window.rem_size()),
                                        &[style.to_run(part.len())],
                                        None,
                                    )
                                    .width;
                                width +=
                                    cache.widths.get(span.token()).copied().unwrap_or_default();
                                offset = local.end;
                            }
                            let part = &text[offset..];
                            width
                                + window
                                    .text_system()
                                    .shape_line(
                                        part.to_owned().into(),
                                        style.font_size.to_pixels(window.rem_size()),
                                        &[style.to_run(part.len())],
                                        None,
                                    )
                                    .width
                        })
                        .max()
                        .unwrap_or_default();
                }
            }
            let metrics = cache.metrics.clone();
            state.token_layout_cache = Some(cache);
            state.display_map.set_inline_metrics(metrics, cx);
            if state.mode.is_auto_grow() {
                let rows = state.mode.rows();
                state.mode.update_auto_grow(&state.display_map);
                if state.mode.rows() != rows {
                    cx.notify();
                }
            }
        });
        elements
    }

    fn layout_token_lines(
        state: &InputBaseState<M>,
        last_layout: &LastLayout,
        font_size: Pixels,
        runs: &[TextRun],
        window: &mut Window,
    ) -> Vec<LineLayout> {
        use crate::input::display_map::InlineFragment;
        let spans = state.token_spans();
        let cache = state
            .token_layout_cache
            .as_ref()
            .expect("tokens measured before shaping");
        let mut run_offset = 0;
        last_layout
            .visible_buffer_lines
            .iter()
            .map(|&row| {
                let line_start = state.text.line_start_offset(row);
                let text: String = state.text.slice_line(row).into();
                let ranges = if state.is_single_line() {
                    smallvec::smallvec![0..text.len()]
                } else {
                    state
                        .display_map
                        .line(row)
                        .expect("prepared line")
                        .wrapped_lines()
                        .iter()
                        .collect::<SmallVec<[std::ops::Range<usize>; 1]>>()
                };
                let mut lines: SmallVec<[InputLine; 1]> = SmallVec::new();
                for range in ranges {
                    let mut fragments = Vec::new();
                    let mut offset = range.start;
                    let mut x = px(0.);
                    let first =
                        spans.partition_point(|s| s.range().end <= line_start + range.start);
                    for span in spans[first..]
                        .iter()
                        .take_while(|s| s.range().start < line_start + range.end)
                    {
                        let local = span.range().start - line_start..span.range().end - line_start;
                        if offset < local.start {
                            let part = offset..local.start;
                            let shaped = window.text_system().shape_line(
                                text[part.clone()].to_owned().into(),
                                font_size,
                                &runs_for_range(runs, run_offset, &part),
                                None,
                            );
                            let width = shaped.width;
                            fragments.push(InlineFragment {
                                range: part.start - range.start..part.end - range.start,
                                x,
                                width,
                                text: Some(shaped),
                                background: None,
                            });
                            x += width;
                        }
                        let width = cache.widths.get(span.token()).copied().unwrap_or_default();
                        fragments.push(InlineFragment {
                            range: local.start - range.start..local.end - range.start,
                            x,
                            width,
                            text: None,
                            background: None,
                        });
                        x += width;
                        offset = local.end;
                    }
                    if offset < range.end {
                        let part = offset..range.end;
                        let shaped = window.text_system().shape_line(
                            text[part.clone()].to_owned().into(),
                            font_size,
                            &runs_for_range(runs, run_offset, &part),
                            None,
                        );
                        let width = shaped.width;
                        fragments.push(InlineFragment {
                            range: part.start - range.start..part.end - range.start,
                            x,
                            width,
                            text: Some(shaped),
                            background: None,
                        });
                    }
                    lines.push(InputLine::inline(text[range].to_owned().into(), fragments));
                }
                let indent = state.display_map.line(row).map_or(0, |line| line.indent);
                let wrap_indent = if indent > 0 && lines.len() > 1 {
                    let bytes = text
                        .char_indices()
                        .nth(indent as usize)
                        .map_or(text.len(), |(ix, _)| ix);
                    lines[0].x_for_index(bytes)
                } else {
                    px(0.)
                };
                run_offset += text.len() + 1;
                LineLayout::new()
                    .inline_lines(lines)
                    .wrap_indent(wrap_indent)
            })
            .collect()
    }

    fn prepaint_tokens(
        &self,
        layout: &LastLayout,
        bounds: Bounds<Pixels>,
        mut measured: std::collections::HashMap<usize, (AnyElement, Size<Pixels>)>,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let state = self.state.read(cx);
        if !state.tokens_visible() {
            let mut exit = self.state.update(cx, |state, _| {
                state.token_bounds.clear();
                state.reconcile_token_hover()
            });
            while let Some((listener, event)) = exit {
                listener(&event, window, cx);
                exit = self
                    .state
                    .update(cx, |state, _| state.reconcile_token_hover());
            }
            return vec![];
        }
        let width = state
            .token_layout_cache
            .as_ref()
            .and_then(|c| c.key.as_ref())
            .map_or(bounds.size.width, |k| k.2);
        let mut placements = Vec::new();
        for (ix, &row) in layout.visible_buffer_lines.iter().enumerate() {
            // lumiStudio: 줄 위쪽 y 표(코드 렌즈 줄을 셈한다).
            let y = layout.line_top(ix);
            let start = state.text.line_start_offset(row);
            let end = state.text.line_end_offset(row);
            let spans = state.token_spans();
            let first = spans.partition_point(|s| s.range().end <= start);
            for span in spans[first..].iter().take_while(|s| s.range().start < end) {
                if let Some(position) =
                    layout.lines[ix].position_for_index(span.range().start - start, layout, false)
                {
                    placements.push((
                        state.token_context(span, layout.line_height, width),
                        bounds.origin + position + point(layout.line_number_width, y),
                    ));
                }
            }
        }
        let mut out = Vec::new();
        let mut token_bounds = std::collections::HashMap::new();
        for (token, origin) in placements {
            let (mut element, element_size) = match measured.remove(&token.range().start) {
                Some(found) => found,
                None => {
                    let mut element = self.token_element(&token, window, cx);
                    let element_size = element.layout_as_root(
                        size(
                            gpui::AvailableSpace::MaxContent,
                            gpui::AvailableSpace::Definite(layout.line_height),
                        ),
                        window,
                        cx,
                    );
                    (element, element_size)
                }
            };
            element.prepaint_at(origin, window, cx);
            token_bounds.insert(token.range().start, Bounds::new(origin, element_size));
            out.push(element);
        }
        let mut exit = self.state.update(cx, |state, _| {
            state.token_bounds = token_bounds;
            state.reconcile_token_hover()
        });
        while let Some((listener, event)) = exit {
            listener(&event, window, cx);
            exit = self
                .state
                .update(cx, |state, _| state.reconcile_token_hover());
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn layout_lines(
        state: &InputBaseState<M>,
        display_text: &Rope,
        last_layout: &LastLayout,
        font_size: Pixels,
        runs: &[TextRun],
        bg_segments: &[(Range<usize>, Hsla)],
        whitespace_indicators: Option<WhitespaceIndicators>,
        viewport_height: Pixels,
        window: &mut Window,
    ) -> Vec<LineLayout> {
        let is_single_line = state.is_single_line();
        if state.tokens_visible() {
            return Self::layout_token_lines(state, last_layout, font_size, runs, window);
        }

        if is_single_line {
            let text: SharedString = display_text.to_string().into();
            let aligned_runs = align_runs_to_char_boundaries(&text, runs);
            let line_runs = aligned_runs.as_deref().unwrap_or(runs);
            let shaped_line = window
                .text_system()
                .shape_line(text, font_size, line_runs, None);

            let line_layout = LineLayout::new()
                .lines(smallvec::smallvec![shaped_line])
                .with_background(has_background(line_runs))
                .with_whitespaces(whitespace_indicators);
            return vec![line_layout];
        }

        // Empty to use placeholder, the placeholder is not in the wrapper map.
        if state.text.len() == 0 {
            let placeholder_text = display_text.to_string();
            let mut placeholder_lines = SmallVec::new();
            let mut line_has_background = false;

            for (line, line_runs) in placeholder_line_runs(&placeholder_text, runs) {
                let shaped_line = window.text_system().shape_line(
                    line.to_string().into(),
                    font_size,
                    &line_runs,
                    None,
                );
                line_has_background |= has_background(&line_runs);
                placeholder_lines.push(shaped_line);
            }

            // Keep placeholder lines in a single layout to stay parallel with visible_* metadata.
            let line_layout = LineLayout::new()
                .lines(placeholder_lines)
                .with_background(line_has_background)
                .with_whitespaces(whitespace_indicators);
            return vec![line_layout];
        }

        let mut lines = Vec::with_capacity(last_layout.visible_buffer_lines.len());
        // run_offset tracks position in the runs vec coordinate space (only visible line bytes).
        // This is separate from the visible_text offset because runs from highlight_lines
        // only cover visible (non-folded) lines.
        let mut run_offset = 0;
        let mut lazy_y = 0f32;

        for (vi, &buffer_line) in last_layout.visible_buffer_lines.iter().enumerate() {
            let line_text: String = display_text.slice_line(buffer_line).into();
            // lumiStudio 8차 E: 블록이 건 글자 배율(row_heights.rs) — 그 줄만 큰 글씨로 배치한다.
            let row_scale = state.display_map.row_scale_for_buffer_line(buffer_line);
            let font_size = if row_scale == 1. { font_size } else { font_size * row_scale };
            // lumiStudio: 좁은 줄(괘선 줄)은 글자 크기는 그대로 두고 행 높이만 줄인다(row_heights.rs `tight_for_buffer_line`)
            let row_scale = row_scale * state.display_map.tight_for_buffer_line(buffer_line);
            // lumiStudio: 표기 감추기(conceal.rs): 감춘 범위가 있는 줄만 조각으로 배치한다.
            if let Some(layout) = crate::input::conceal::layout_line(
                state,
                buffer_line,
                &line_text,
                runs,
                run_offset,
                last_layout.visible_line_byte_offsets[vi],
                bg_segments,
                font_size,
                whitespace_indicators.clone(),
                window,
            ) {
                lines.push(layout.row_scale(row_scale));
                run_offset += line_text.len() + 1;
                continue;
            }
            let line_item = state
                .display_map
                .line(buffer_line)
                .expect("line should exists in wrapper");

            debug_assert_eq!(line_item.len(), line_text.len());

            let mut wrapped_lines: SmallVec<[InputLine; 1]> = SmallVec::with_capacity(1);
            let mut line_has_background = false;

            // lumiStudio(2026-11-18, 한 줄 20 MB 글: 글자마다 1.4초): 시각 행이 아주 많은 줄은 화면 둘레 행만 글자 모양을 잡는다.
            // 한 글자만 쳐도 그 뒤 줄바꿈이 모두 밀려 20만 행을 다시 잡던 것이 원인이었다. 안 잡은 행은 빈 줄이고 화면 밖이다.
            let rows = line_item.wrapped_lines().len();
            let lazy = (rows > LAZY_ROWS && row_scale == 1. && !state.display_map.has_fractional_rows()).then(|| {
                let lh = f32::from(last_layout.line_height).max(1.);
                let scroll_y = state.deferred_scroll_offset.map_or_else(|| state.scroll_handle.offset().y, |d| d.y);
                let top = (-f32::from(scroll_y)).max(0.) - (f32::from(last_layout.visible_top) + lazy_y);
                let first = (top / lh).floor().max(0.) as usize;
                let last = ((top + f32::from(viewport_height)) / lh).ceil().max(0.) as usize;
                first.saturating_sub(LAZY_MARGIN)..(last + LAZY_MARGIN)
            });
            lazy_y += rows as f32 * f32::from(last_layout.line_height);
            for (row_ix, range) in line_item.wrapped_lines().iter().enumerate() {
                if lazy.as_ref().is_some_and(|w| !w.contains(&row_ix)) {
                    wrapped_lines.push(InputLine::blank(range.len()));
                    continue;
                }
                let line_runs = runs_for_range(runs, run_offset, &range);
                let line_runs = if bg_segments.is_empty() {
                    line_runs
                } else {
                    split_runs_by_bg_segments(
                        last_layout.visible_line_byte_offsets[vi] + (range.start),
                        &line_runs,
                        bg_segments,
                    )
                };

                let sub_line: SharedString = line_text[range.clone()].to_string().into();
                let line_runs =
                    align_runs_to_char_boundaries(&sub_line, &line_runs).unwrap_or(line_runs);
                let shaped_line = window
                    .text_system()
                    .shape_line(sub_line, font_size, &line_runs, None);

                line_has_background |= has_background(&line_runs);
                wrapped_lines.push(InputLine::from(shaped_line));
            }

            // Use the first visual line's indentation width for continuation lines.
            let wrap_indent = if line_item.indent > 0 && wrapped_lines.len() > 1 {
                let indent_byte_len = line_text
                    .char_indices()
                    .nth(line_item.indent as usize)
                    .map(|(ix, _)| ix)
                    .unwrap_or(line_text.len());
                wrapped_lines[0].x_for_index(indent_byte_len)
            } else {
                px(0.)
            };

            let line_layout = LineLayout::new()
                .inline_lines(wrapped_lines)
                .wrap_indent(wrap_indent)
                .with_background(line_has_background)
                .with_whitespaces(whitespace_indicators.clone())
                .row_scale(row_scale);
            lines.push(line_layout);

            // +1 for the `\n`
            run_offset += line_text.len() + 1;
        }

        lines
    }

    /// First usize is the offset of skipped.
    fn highlight_lines(
        &mut self,
        visible_buffer_lines: &[usize],
        _visible_top: Pixels,
        visible_byte_range: Range<usize>,
        cx: &mut App,
    ) -> Option<Vec<(Range<usize>, HighlightStyle)>> {
        let state = self.state.read(cx);
        let text = &state.text;
        let is_multi_line = state.is_multi_line();

        let (mut highlighter, diagnostics) = match &state.mode {
            LayoutMode::CodeEditor {
                highlighter,
                diagnostics,
                ..
            } => (highlighter.borrow_mut(), diagnostics),
            _ => {
                return (!state.masked)
                    .then(|| {
                        compose_decoration_collections(
                            Vec::new(),
                            state.extras.decoration_layers().into_iter(),
                            visible_byte_range,
                        )
                    })
                    .flatten();
            }
        };
        let Some(highlighter) = highlighter.as_mut() else {
            return (!state.masked)
                .then(|| {
                    compose_decoration_collections(
                        Vec::new(),
                        state.extras.decoration_layers().into_iter(),
                        visible_byte_range,
                    )
                })
                .flatten();
        };

        // lumiStudio: 보이는 범위를 강조기에 알린다(큰 문서의 창 방식 해석이 따라온다).
        highlighter.visible(&visible_byte_range);

        let mut styles = Vec::with_capacity(visible_buffer_lines.len());
        // Byte ranges of the flushed line groups; the composed styles are
        // clipped to these at the end so the resulting runs cover exactly the
        // visible (non-folded) lines' bytes.
        let mut group_ranges: Vec<Range<usize>> = Vec::new();

        // Helper to flush a contiguous range of lines. These ranges are disjoint,
        // so appending avoids repeatedly cloning and recombining prior styles.
        let mut flush_range =
            |start_line: usize, end_line: usize, skip: bool, styles: &mut Vec<_>| {
                let byte_start = text.line_start_offset(start_line);
                let byte_end = if is_multi_line {
                    // +1 for `\n`
                    text.line_start_offset(end_line + 1)
                } else {
                    text.line_end_offset(end_line)
                };
                let range_styles = if skip {
                    vec![(byte_start..byte_end, HighlightStyle::default())]
                } else {
                    highlighter.styles(
                        &(byte_start..byte_end),
                        state.editor_style.highlight_styles.as_ref(),
                    )
                };

                group_ranges.push(byte_start..byte_end);
                styles.extend(range_styles);
            };

        // Group contiguous visible lines into ranges and call styles() once per range
        let mut visible_iter = visible_buffer_lines.iter().peekable();
        let mut range_start: Option<usize> = None;

        while let Some(&line) = visible_iter.next() {
            // Check if this line is too long for highlighting
            let line_len = text.slice_line(line).len();
            if line_len > MAX_HIGHLIGHT_LINE_LENGTH {
                // Flush any accumulated range first
                if let Some(start) = range_start.take() {
                    flush_range(start, line - 1, false, &mut styles);
                }

                flush_range(line, line, true, &mut styles);
                continue;
            }

            range_start.get_or_insert(line);

            // Check if next line is contiguous, if so keep accumulating
            if visible_iter
                .peek()
                .map(|&&next| next == line + 1)
                .unwrap_or(false)
            {
                continue;
            }

            // Flush the contiguous range
            let start_line = range_start.take().unwrap();
            flush_range(start_line, line, false, &mut styles);
        }

        let diagnostic_styles: Vec<_> = diagnostics
            .range(visible_byte_range.clone())
            .map(|entry| {
                (
                    entry.range.clone(),
                    diagnostic_highlight_style(entry.severity, state.editor_style.diagnostics),
                )
            })
            .collect();

        // Range semantic tokens, resolved from the LSP provider's cached
        // result through the active highlight theme so it shares the same
        // colour vocabulary as the tree-sitter path. Empty Vec when no
        // provider is set, so `combine_highlights` short-circuits.
        let custom_styles = state.extras.semantic_token_styles(
            text,
            &visible_byte_range,
            state.editor_style.highlight_styles.as_ref(),
        );

        // hover definition style
        if let Some(hover_style) = M::hover_definition_style(self.state.read(cx), cx) {
            styles.push(hover_style);
        }

        // Compose tree-sitter, semantic, application, then diagnostic styles.
        styles = gpui::combine_highlights(custom_styles, styles).collect();
        if !state.masked {
            styles = compose_decoration_collections(
                styles,
                state.extras.decoration_layers().into_iter(),
                visible_byte_range.clone(),
            )
            .unwrap_or_default();
        }
        styles = gpui::combine_highlights(diagnostic_styles, styles).collect();

        // Some sources reach outside the flushed groups — a diagnostic
        // straddling the viewport edge, or any range inside a folded region —
        // which would inject extra bytes into the runs coordinate space and
        // shift every later run boundary (see `layout_lines`). Clip the
        // composed styles back to the groups.
        styles = clip_styles_to_ranges(styles, &group_ranges);

        Some(styles)
    }
}

/// Layout data for a single caret, produced by [`TextElement::layout_cursors`].
#[derive(Clone, Debug)]
struct CursorRenderInfo {
    bounds: Bounds<Pixels>,
    is_active: bool,
}

pub(super) struct PrepaintState {
    /// lumiStudio: 코드 렌즈 줄 요소(code_lens.rs).
    code_lens_elements: Vec<AnyElement>,
    /// lumiStudio: 편집기 블록(요소, 화면 사각형, 그린 블록 — blocks.rs).
    blocks: crate::input::blocks::PreparedBlocks,
    /// lumiStudio: 줄 끝 글(line_end_text.rs).
    line_end_texts: Vec<crate::input::line_end_text::LineEndPaint>,
    /// lumiStudio 8차 E: 줄 안 덧그림 칸 요소(conceal.rs `InlineBox`).
    inline_boxes: Vec<AnyElement>,
    /// lumiStudio: 고정 스크롤 띠(sticky_scroll.rs).
    sticky: Option<crate::input::sticky_scroll::StickyLayout>,
    code_lens_rects: Vec<Bounds<Pixels>>,
    /// The lines of entire lines.
    last_layout: LastLayout,
    token_elements: Vec<AnyElement>,
    /// The lines only contains the visible lines in the viewport, based on `visible_range`.
    ///
    /// The child is the soft lines.
    // lumiStudio: 줄마다 (줄 번호 모양, 시각 행 수) — 이어지는 행마다 빈 `ShapedLine`(1 KB 넘음)을 넣던 것을 행 수로 바꿨다(20만 행 한 줄에서 프레임마다 190 ms)
    line_numbers: Option<Vec<(ShapedLine, usize)>>,
    /// Size of the scrollable area by entire lines.
    scroll_size: Size<Pixels>,
    /// Caret bounds for every selection, active flagged.
    cursor_infos: Vec<CursorRenderInfo>,
    cursor_scroll_offset: Point<Pixels>,
    /// row index (zero based), no wrap, same line as the cursor.
    current_row: Option<usize>,
    selection_paths: Vec<Path<Pixels>>,
    hover_highlight_path: Option<Path<Pixels>>,
    search_match_paths: Vec<(Path<Pixels>, bool)>,
    document_color_paths: Vec<(Path<Pixels>, Hsla)>,
    range_decoration_fills: Vec<(Path<Pixels>, Hsla)>,
    range_decoration_frames: Vec<(Path<Pixels>, Hsla)>,
    hover_definition_hitbox: Option<Hitbox>,
    indent_guides_path: Option<Path<Pixels>>,
    /// lumiStudio: 캐럿이 든 블록의 활성 안내선(indent_guides.rs `active_guide`).
    indent_guides_active_path: Option<Path<Pixels>>,
    /// The whole input, for deciding whether a long press started in it.
    hitbox: Hitbox,
    bounds: Bounds<Pixels>,
    /// Fold icon layout data
    fold_icon_layout: FoldIconLayout,
    /// lumiStudio: 거터 줄 단추 요소(prepaint 끝남).
    gutter_actions: Vec<AnyElement>,
    /// lumiStudio: 거터 색 막대 요소(겹침 모드, prepaint 끝남, 접기 아이콘보다 먼저 그린다).
    gutter_bars: Vec<AnyElement>,
    /// lumiStudio: 거터 북마크 칸 누르기 자리(마우스 모양 화살표, bookmark_click.rs).
    bookmark_column_hitbox: Option<Hitbox>,
    // Inline completion rendering data
    /// Shaped ghost lines to paint after cursor row (completion lines 2+)
    ghost_lines: Vec<ShapedLine>,
    /// First line of inline completion (painted after cursor on same line)
    ghost_first_line: Option<ShapedLine>,
    ghost_lines_height: Pixels,
}

impl PrepaintState {
    /// Returns all cursor infos adjusted for scroll offset.
    fn cursor_infos_with_scroll(&self) -> Vec<CursorRenderInfo> {
        self.cursor_infos
            .iter()
            .map(|info| {
                let mut bounds = info.bounds;
                bounds.origin.y += self.cursor_scroll_offset.y;
                CursorRenderInfo {
                    bounds,
                    is_active: info.is_active,
                }
            })
            .collect()
    }
}

impl<M: InputModeKind> IntoElement for TextElement<M> {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

/// A debug function to print points as SVG path.
#[allow(unused)]
fn print_points_as_svg_path(
    line_corners: &Vec<gpui::Corners<Pixels>>,
    points: &Vec<Point<Pixels>>,
) {
    for corners in line_corners {
        println!(
            "tl: ({}, {}), tr: ({}, {}), bl: ({}, {}), br: ({}, {})",
            corners.top_left.as_f32() as i32,
            corners.top_left.as_f32() as i32,
            corners.top_right.as_f32() as i32,
            corners.top_right.as_f32() as i32,
            corners.bottom_left.as_f32() as i32,
            corners.bottom_left.as_f32() as i32,
            corners.bottom_right.as_f32() as i32,
            corners.bottom_right.as_f32() as i32,
        );
    }

    if points.len() > 0 {
        println!(
            "M{},{}",
            points[0].x.as_f32() as i32,
            points[0].y.as_f32() as i32
        );
        for p in points.iter().skip(1) {
            println!("L{},{}", p.x.as_f32() as i32, p.y.as_f32() as i32);
        }
    }
}

/// lumiStudio: 행 모서리를 세로로 이어진 덩어리로 나눈다(코드 렌즈 줄이 끼면 위 행 아래와 다음 행 위가 떨어진다).
fn contiguous_corner_groups(corners: &[Corners<Point<Pixels>>]) -> Vec<&[Corners<Point<Pixels>>]> {
    let mut groups = Vec::new();
    let mut start = 0;
    for i in 1..corners.len() {
        if corners[i].top_left.y > corners[i - 1].bottom_left.y + px(0.5) {
            groups.push(&corners[start..i]);
            start = i;
        }
    }
    if start < corners.len() {
        groups.push(&corners[start..]);
    }
    groups
}

fn frame_outline_points(corners: &[Corners<Point<Pixels>>]) -> Vec<Point<Pixels>> {
    let rects = corners
        .iter()
        .map(|corners| (corners.top_left, corners.bottom_right))
        .collect::<Vec<_>>();
    let mut points = Vec::with_capacity(rects.len() * 4);
    let first = rects[0];
    let last = rects[rects.len() - 1];
    points.push(first.0);
    points.push(point(first.1.x, first.0.y));
    for pair in rects.windows(2) {
        let current = pair[0];
        let next = pair[1];
        points.push(current.1);
        points.push(point(next.1.x, current.1.y));
        points.push(point(next.1.x, next.1.y));
    }
    if points.last() != Some(&last.1) {
        points.push(last.1);
    }
    points.push(point(last.0.x, last.1.y));
    for pair in rects.windows(2).rev() {
        let current = pair[1];
        let next = pair[0];
        points.push(point(current.0.x, current.0.y));
        points.push(point(next.0.x, current.0.y));
        points.push(point(next.0.x, next.0.y));
    }
    if points.last() != points.first() {
        points.push(points[0]);
    }
    points
}

fn pad_frame_corners(
    corners: &[Corners<Point<Pixels>>],
    horizontal_padding: Pixels,
) -> Vec<Corners<Point<Pixels>>> {
    corners
        .iter()
        .map(|corners| Corners {
            top_left: point(corners.top_left.x - horizontal_padding, corners.top_left.y),
            top_right: point(
                corners.top_right.x + horizontal_padding,
                corners.top_right.y,
            ),
            bottom_left: point(
                corners.bottom_left.x - horizontal_padding,
                corners.bottom_left.y,
            ),
            bottom_right: point(
                corners.bottom_right.x + horizontal_padding,
                corners.bottom_right.y,
            ),
        })
        .collect()
}

fn snap_frame_outline(
    points: &[Point<Pixels>],
    stroke_width: Pixels,
    scale_factor: f32,
) -> (Pixels, Vec<Point<Pixels>>) {
    let physical_width = ((stroke_width.as_f32() * scale_factor).abs() - 0.5)
        .ceil()
        .max(1.);
    let stroke_width = px(physical_width / scale_factor);
    let center_offset = if physical_width % 2. == 0. { 0. } else { 0.5 };
    let snap = |value: Pixels| {
        px(
            ((value.as_f32() * scale_factor - center_offset).round() + center_offset)
                / scale_factor,
        )
    };
    (
        stroke_width,
        points
            .iter()
            .map(|point| point.map(snap))
            .collect::<Vec<_>>(),
    )
}

fn clamp_frame_to_content_mask(
    points: Vec<Point<Pixels>>,
    stroke_width: Pixels,
    content_mask: Bounds<Pixels>,
) -> Vec<Point<Pixels>> {
    let half_width = stroke_width / 2.;
    let min_x = content_mask.left() + half_width;
    let max_x = (content_mask.right() - half_width).max(min_x);
    points
        .into_iter()
        .map(|p| point(p.x.max(min_x).min(max_x), p.y))
        .collect()
}

impl<M: InputModeKind> Element for TextElement<M> {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let state = self.state.read(cx);
        let line_height = window.line_height();

        let mut style = Style::default();
        style.size.width = relative(1.).into();
        if state.is_multi_line() {
            style.flex_grow = 1.0;
            style.size.height = relative(1.).into();
            // At least `rows` tall (auto grow: the content's rows, capped at
            // `max_rows`); a taller parent still fills it.
            let rows = state.mode.max_rows().min(state.mode.rows());
            style.min_size.height = (rows * line_height).into();
        } else {
            // For single-line inputs, the minimum height should be the line height
            style.size.height = line_height.into();
        };

        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let style = window.text_style();
        let font = style.font();
        let text_size = style.font_size.to_pixels(window.rem_size());
        // Past the end of a line there are no glyphs to hit-test against, so a pointer
        // out there is measured in spaces instead.
        let space_width = {
            let font_id = window.text_system().resolve_font(&font);
            window.text_system().layout_width(font_id, text_size, ' ')
        };

        self.state.update(cx, |state, cx| {
            state.display_map.set_font(font, text_size, cx);
            // lumiStudio (2026-11-19): 탭은 다음 탭 위치까지 폭(tab_stops.rs) — 간격이 바뀌면 다시 끊는다
            let tab_size = state.mode.tab_size().tab_size;
            state.display_map.set_tab_size(tab_size, cx);
            state.display_map.ensure_text_prepared(&state.text, cx);
            // lumiStudio: 고정 스크롤 범위(글이 바뀌었으면 다시 읽는다, sticky_scroll.rs).
            state.refresh_sticky(cx);
        });

        let state = self.state.read(cx);
        let multi_line = state.is_multi_line();
        let text = state.text.clone();
        let is_empty = text.len() == 0;
        let placeholder = self.placeholder.clone();

        let text_style = window.text_style();
        let disabled = state.disabled;
        let dim = |color: Hsla| if disabled { color.opacity(0.5) } else { color };
        let fg = dim(text_style.color);
        let (display_text, text_color) = if is_empty {
            (
                &Rope::from(placeholder.as_str()),
                dim(state.editor_style.muted_foreground),
            )
        } else if state.masked {
            (
                &Rope::from(MASK_CHAR.to_string().repeat(text.chars().count())),
                fg,
            )
        } else {
            (&text, fg)
        };

        // Calculate the width of the line numbers
        let (line_number_width, line_number_len) =
            Self::layout_line_numbers(&state, &text, number_font_size(text_size, state.compact_gutter), &text_style, window);

        let mut bounds = bounds;
        let wrap_width = if multi_line && state.soft_wrap {
            Some(bounds.size.width - line_number_width - RIGHT_MARGIN)
        } else {
            None
        };

        let wrapping_indent = state.wrapping_indent;
        let wrap_width_changed = state
            .last_layout
            .as_ref()
            .map(|l| l.wrap_width != wrap_width)
            .unwrap_or(true);

        let wrapping_indent_changed = state
            .last_layout
            .as_ref()
            .map(|l| l.wrapping_indent != wrapping_indent)
            .unwrap_or(true);

        if wrap_width_changed || wrapping_indent_changed {
            self.state.update(cx, |state, cx| {
                state.display_map.on_layout_changed(wrap_width, cx);
                state.display_map.set_wrapping_indent(wrapping_indent, cx);
            });
        }

        let line_height = window.line_height();
        let token_elements = self.measure_tokens(
            (bounds.size.width - line_number_width - RIGHT_MARGIN).max(px(1.)),
            line_height,
            bounds.size.height,
            window,
            cx,
        );
        let state = self.state.read(cx);

        let (visible_range, visible_buffer_lines, visible_top) =
            self.calculate_visible_range(&state, line_height, bounds.size.height);
        let visible_start_offset = state.text.line_start_offset(visible_range.start);
        let visible_end_offset = state
            .text
            .line_end_offset(visible_range.end.saturating_sub(1));

        let highlight_styles = self.highlight_lines(
            &visible_buffer_lines,
            visible_top,
            visible_start_offset..visible_end_offset,
            cx,
        );

        let state = self.state.read(cx);

        let visible_line_byte_offsets: Vec<usize> = visible_buffer_lines
            .iter()
            .map(|&bl| state.text.line_start_offset(bl))
            .collect();

        // For password input (masked: true), convert byte offsets to masked display byte offsets so that
        // layout_match_range and position_for_index work in the correct coordinate space.
        let (visible_line_byte_offsets, visible_range_offset) = if state.masked {
            let offsets = visible_line_byte_offsets
                .iter()
                .map(|&o| masked_display_offset(&text, o))
                .collect();
            let range_offset = masked_display_offset(&text, visible_start_offset)
                ..masked_display_offset(&text, visible_end_offset);
            (offsets, range_offset)
        } else {
            (
                visible_line_byte_offsets,
                visible_start_offset..visible_end_offset,
            )
        };

        let mut last_layout = LastLayout {
            visible_range,
            visible_buffer_lines,
            visible_line_byte_offsets,
            visible_top,
            visible_range_offset,
            line_height,
            wrap_width,
            wrapping_indent,
            line_number_width,
            space_width,
            lines: Rc::new(vec![]),
            cursor_bounds: None,
            text_align: state.text_align,
            content_width: bounds.size.width,
            line_tops: Default::default(),
            lens_rows: Default::default(),
        };

        let run = TextRun {
            len: display_text.len(),
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let marked_run = TextRun {
            len: 0,
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: Some(UnderlineStyle {
                thickness: px(1.),
                color: Some(text_color),
                wavy: false,
            }),
            strikethrough: None,
        };

        let ime_marked_range = ime_marked_display_range(
            &text,
            state.ime_marked_range.as_ref().map(|m| m.start..m.end),
            state.masked,
        );

        let runs = if let (false, Some(highlight_styles)) = (is_empty, highlight_styles) {
            let mut runs = Vec::with_capacity(highlight_styles.len() + 2);

            for (range, style) in &highlight_styles {
                let mut run = text_style.clone().highlight(*style).to_run(range.len());
                if disabled {
                    run.color = run.color.opacity(0.5);
                }

                runs.extend(split_run_for_ime_underline(
                    run,
                    range.clone(),
                    ime_marked_range.clone(),
                    marked_run.underline,
                ));
            }
            runs
        } else {
            split_run_for_ime_underline(
                run,
                0..display_text.len(),
                ime_marked_range,
                marked_run.underline,
            )
            .into_vec()
        };

        let document_colors = state
            .extras
            .document_color_swatches(&text, &last_layout.visible_range);

        // Create shaped lines for whitespace indicators before layout
        let whitespace_indicators =
            Self::layout_whitespace_indicators(&state, text_size, &text_style, window, cx);

        let lines = Self::layout_lines(
            &state,
            &display_text,
            &last_layout,
            text_size,
            &runs,
            &document_colors,
            whitespace_indicators,
            bounds.size.height,
            window,
        );

        let mut longest_line_width = wrap_width.unwrap_or(px(0.));
        // 1. Single line
        // 2. Multi-line with soft wrap disabled.
        if state.is_single_line() || !state.soft_wrap {
            let longest_row = state.display_map.longest_row();
            let longest_line = state.text.slice_line(longest_row);
            let key = LongestLineKey {
                document_revision: state.document_revision,
                row: longest_row,
                len: longest_line.len(),
                font: style.font(),
                text_size,
                wrap_width,
                tab_size: state.mode.tab_size().tab_size.max(1),
            };
            let cached = state
                .longest_line_width
                .take()
                .filter(|(cached_key, _)| *cached_key == key);
            longest_line_width = match cached {
                Some((_, width)) => width,
                None => {
                    let longest_line: SharedString = longest_line.to_string().into();
                    let shape = |text: SharedString, window: &mut Window| {
                        window
                            .text_system()
                            .shape_line(
                                text.clone(),
                                text_size,
                                &[TextRun {
                                    len: text.len(),
                                    font: key.font.clone(),
                                    color: gpui::black(),
                                    background_color: None,
                                    underline: None,
                                    strikethrough: None,
                                }],
                                wrap_width,
                            )
                            .width
                    };
                    if crate::input::display_map::tab_stops::has_tabs(&longest_line) {
                        // lumiStudio (2026-11-19): 탭은 다음 탭 위치까지 폭(tab_stops.rs)
                        let tab = space_width * key.tab_size as f32;
                        crate::input::display_map::tab_stops::line_width(&longest_line, tab, |r| {
                            shape(longest_line[r].to_string().into(), window)
                        })
                    } else {
                        shape(longest_line.clone(), window)
                    }
                }
            };
            state
                .longest_line_width
                .set(Some((key, longest_line_width)));
            // lumiStudio (2026-11-19): 가장 긴 줄은 바이트 수로 고르므로, 보이는 줄이 더 넓으면(탭이 많은 줄 등) 그 폭까지 스크롤한다
            for line in &lines {
                longest_line_width = longest_line_width.max(line.longest_width);
            }
        }
        if state.tokens_visible() {
            longest_line_width = if let Some(width) = wrap_width {
                width
            } else {
                state
                    .token_layout_cache
                    .as_ref()
                    .map_or(px(0.), |cache| cache.unwrapped_width)
            };
        }
        last_layout.lines = Rc::new(lines);
        // lumiStudio: 줄 위쪽 y 표(코드 렌즈 줄만큼 내려간다, layout.rs).
        if state.display_map.has_fractional_rows() {
            // lumiStudio 8차 E: 줄마다 다른 높이 — 화소 누적 표(row_heights.rs).
            last_layout.build_line_tops_from(
                |line| state.display_map.has_visible_code_lens(line),
                |line| state.display_map.y_for_buffer_line(line, line_height),
            );
        } else {
            last_layout.build_line_tops(
                |line| state.display_map.has_visible_code_lens(line),
                |line| state.display_map.gap_rows_above_line(line),
            );
        }

        let (ghost_first_line, ghost_lines) = Self::layout_inline_completion(
            state,
            &last_layout.visible_range,
            text_size,
            window,
            cx,
        );
        let ghost_line_count = ghost_lines.len();
        let ghost_lines_height = ghost_line_count as f32 * line_height;

        let total_wrapped_lines = state.display_map.wrap_row_count();
        let empty_bottom_height = empty_bottom_height(
            state.is_code_editor(),
            state.scroll_beyond_last_line,
            bounds.size.height,
            line_height,
        );

        // Empty bottom and ghost lines both describe extra height past the
        // last content row, so take the max rather than summing — summing
        // left a band of empty space the cursor could never reach.
        // lumiStudio 8차 E: 소수 높이 포함(없으면 렌즈 줄 수와 같다).
        let content_height =
            (total_wrapped_lines as f32 + state.display_map.extra_row_units()) * line_height;
        let mut scroll_size = size(
            if longest_line_width + line_number_width + RIGHT_MARGIN > bounds.size.width {
                longest_line_width + line_number_width + RIGHT_MARGIN
            } else {
                longest_line_width
            },
            (content_height
                + bottom_room(content_height, bounds.size.height, empty_bottom_height)
                    .max(ghost_lines_height))
            .max(bounds.size.height),
        );

        // TODO: should be add some gap to right, to convenient to focus on boundary position
        if last_layout.text_align == TextAlign::Right || last_layout.text_align == TextAlign::Center
        {
            scroll_size.width = longest_line_width + line_number_width;
        }

        // `position_for_index` for example
        //
        // #### text
        //
        // Hello 世界，this is GPUI component.
        // The GPUI Component is a collection of UI components for
        // GPUI framework, including Button, Input, Checkbox, Radio,
        // Dropdown, Tab, and more...
        //
        // wrap_width: 444px, line_height: 20px
        //
        // #### lines[0]
        //
        // | index | pos              | line |
        // |-------|------------------|------|
        // | 5     | (37 px, 0.0)     | 0    |
        // | 38    | (261.7 px, 20.0) | 0    |
        // | 40    | None             | -    |
        //
        // #### lines[1]
        //
        // | index | position              | line |
        // |-------|-----------------------|------|
        // | 5     | (43.578125 px, 0.0)   | 0    |
        // | 56    | (422.21094 px, 0.0)   | 0    |
        // | 57    | (11.6328125 px, 20.0) | 1    |
        // | 114   | (429.85938 px, 20.0)  | 1    |
        // | 115   | (11.3125 px, 40.0)    | 2    |

        // Calculate the scroll offset to keep the cursor in view

        // Save the unscrolled x before layout_cursors modifies bounds.origin with scroll_offset.
        // Fold icons and their hitboxes must use this value so they stay fixed in the gutter
        // regardless of horizontal scroll position.
        let input_bounds = bounds;
        let original_x = bounds.origin.x;

        let (cursor_infos, cursor_scroll_offset, current_row) =
            self.layout_cursors(&last_layout, &mut bounds, scroll_size, window, cx);
        // Completion/code-action menus position at the active caret.
        last_layout.cursor_bounds = cursor_infos
            .iter()
            .find(|info| info.is_active)
            .map(|info| info.bounds);

        // Stash the fresh caret geometry for caret-anchored popups. Their
        // deferred prepaint runs after this prepaint but before paint, so
        // they anchor to the current frame's caret instead of the previous
        // frame's. Only the positioning geometry is stashed here; the rest
        // of the paint-time state updates stay where they are.
        let caret_geometry = last_layout.cursor_bounds.map(|cursor_bounds| {
            let mut scroll_offset = cursor_scroll_offset;
            // Mirror update_scroll_offset's clamping with the fresh values,
            // so the stash matches what paint will publish.
            let state = self.state.read(cx);
            let safe_y_range = (-scroll_size.height + input_bounds.size.height).min(px(0.))..px(0.);
            scroll_offset.y = if state.is_single_line() {
                px(0.)
            } else {
                scroll_offset.y.clamp(safe_y_range.start, safe_y_range.end)
            };
            scroll_offset.x = clamp_horizontal_scroll_offset(
                scroll_offset.x,
                scroll_size.width,
                input_bounds.size.width,
                last_layout.text_align,
            );
            PrepaintCaretGeometry::new(cursor_bounds, line_height, input_bounds, scroll_offset)
        });
        self.state.update(cx, |state, _| {
            state.prepaint_caret_geometry = caret_geometry;
        });

        let search_match_paths = self.layout_search_matches(&last_layout, &mut bounds, cx);
        let selection_paths = self.layout_selections(&last_layout, &mut bounds, window, cx);
        let hover_highlight_path = self.layout_hover_highlight(&last_layout, &mut bounds, cx);
        let document_color_paths =
            self.layout_document_colors(&document_colors, &last_layout, &bounds, cx);
        let (range_decoration_fills, range_decoration_frames) = self.layout_range_decorations(
            &last_layout,
            &bounds,
            window,
            window.content_mask().bounds,
            cx,
        );

        let state = self.state.read(cx);
        let line_numbers = if state.mode.line_number() {
            let mut line_numbers = Vec::with_capacity(last_layout.visible_buffer_lines.len());
            let other_line_runs = vec![TextRun {
                len: line_number_len,
                font: style.font(),
                color: state.editor_style.muted_foreground,
                background_color: None,
                underline: None,
                strikethrough: None,
            }];
            let current_line_runs = vec![TextRun {
                len: line_number_len,
                font: style.font(),
                color: state
                    .active_line_number_color
                    .unwrap_or(state.editor_style.foreground),
                background_color: None,
                underline: None,
                strikethrough: None,
            }];

            // build line numbers
            for (row, (line, &buffer_line)) in last_layout
                .lines
                .iter()
                .zip(last_layout.visible_buffer_lines.iter())
                .enumerate()
            {
                let number = displayed_line_number(buffer_line + 1);
                // lumiStudio: 간격 표시면 1, 간격의 배수, 현재 줄만 숫자. 나머지는 가운데 점(길이를 맞춰 run 길이와 같게).
                let sparse = state.line_number_interval.is_some_and(|n| {
                    // 첫 줄(1번)과 화면 맨 위 줄은 늘 숫자: 기준점이 있어야 점만 있는 거터를 읽을 수 있다
                    number != 1 && row != 0 && number % n != 0 && current_row != Some(buffer_line)
                });
                let line_no: SharedString = if sparse {
                    // `·`는 UTF-8 2바이트: 공백을 하나 줄여 바이트 길이를 맞춘다(자릿수는 최소 3).
                    format!("{}·", " ".repeat(line_number_len.saturating_sub(2)))
                } else {
                    format!("{:>width$}", number, width = line_number_len)
                }
                .into();

                let runs = if current_row == Some(buffer_line) {
                    &current_line_runs
                } else {
                    &other_line_runs
                };

                let number_line = window
                    .text_system()
                    .shape_line(line_no, number_font_size(text_size, state.compact_gutter), &runs, None);
                line_numbers.push((number_line, line.wrapped_lines.len().max(1)));
            }
            Some(line_numbers)
        } else {
            None
        };

        let hover_definition_hitbox = M::hover_definition_hitbox(state, window, cx);
        let (indent_guides_path, indent_guides_active_path) =
            self.layout_indent_guides(state, &bounds, &last_layout, &text_style, window);
        state
            .editor_scrollbar_snapshot
            .set(Some(EditorScrollbarSnapshot::new(
                input_bounds,
                &last_layout,
                scroll_size,
                cursor_scroll_offset,
                state,
            )));
        // lumiStudio: 거터 색 막대(겹침 모드, gutter_bars.rs) — 거터 오른쪽 끝에 칸 없이. 접기 아이콘보다 먼저 만들고 먼저 그려
        // 접기 아이콘이 있는 줄은 접기 단추가 누르기를 먼저 받는다.
        let gutter_bars = {
            let state = self.state.read(cx);
            let g = &state.display_map.gutter_actions;
            match g.bars.clone() {
                Some(style) if g.enabled() && !g.items().is_empty() && last_layout.line_number_width > px(0.) => {
                    let rows: Vec<(usize, Pixels, Pixels)> = last_layout
                        .visible_buffer_lines
                        .iter()
                        .enumerate()
                        .map(|(vi, &line)| {
                            let wraps = last_layout.lines.get(vi).map_or(1, |l| l.wrapped_lines.len().max(1));
                            (line, last_layout.line_top(vi), last_layout.row_height_of(vi) * wraps as f32)
                        })
                        .collect();
                    Some((g.clone(), style, rows, gutter_text_gap(state.compact_gutter)))
                }
                _ => None,
            }
        }
        .map(|(g, style, rows, text_gap)| {
            crate::input::gutter_bars::layout_gutter_bars(
                &g,
                &style,
                // lumiStudio: 막대는 거터 바탕 오른쪽 끝(본문 앞 빈 칸 앞)에
                original_x + last_layout.line_number_width - text_gap,
                bounds.origin.y,
                &rows,
                window,
                cx,
            )
        })
        .unwrap_or_default();
        let fold_icon_layout =
            self.layout_fold_icons(original_x, &bounds, &last_layout, window, cx);
        // lumiStudio: 거터 줄 단추(접기 아이콘처럼 prepaint 에서 요소를 만든다, gutter_actions.rs).
        let gutter_actions = {
            let state = self.state.read(cx);
            let g = &state.display_map.gutter_actions;
            if g.enabled() && g.bars.is_none() && !g.items().is_empty() && last_layout.line_number_width > px(0.) {
                let x = original_x
                    + if state.display_map.bookmarks.gutter() {
                        crate::input::bookmarks::BOOKMARK_GUTTER_WIDTH
                    } else {
                        px(0.)
                    }
                    + crate::input::diagnostic_marks::diagnostic_gutter_width(state.mode.diagnostics());
                // lumiStudio: 줄 위쪽 y 표(코드 렌즈 줄을 셈한다).
                let rows: Vec<(usize, Pixels)> =
                    last_layout.visible_buffer_lines.iter().enumerate().map(|(vi, &line)| (line, last_layout.line_top(vi))).collect();
                let color = g.color().unwrap_or(state.editor_style.muted_foreground);
                let hover_bg = state.editor_style.foreground.opacity(0.1);
                // 상태를 빌린 채로 요소를 prepaint 할 수 없어 모음을 복사한다(줄 목록 + Rc 처리기).
                Some((g.clone(), x, rows, color, hover_bg))
            } else {
                None
            }
        }
        .map(|(g, x, rows, color, hover_bg)| {
            crate::input::gutter_actions::layout_gutter_actions(
                &g,
                x,
                bounds.origin.y,
                &rows,
                last_layout.line_height,
                color,
                hover_bg,
                window,
                cx,
            )
        })
        .unwrap_or_default();
        let hitbox = window.insert_hitbox(input_bounds, HitboxBehavior::Normal);
        // lumiStudio: 거터 북마크 칸(가장 왼쪽)은 누르면 북마크를 켜고 끈다 — 글 커서가 아닌 화살표(bookmark_click.rs).
        let bookmark_column_hitbox = (self.state.read(cx).display_map.bookmarks.gutter()
            && last_layout.line_number_width > px(0.))
        .then(|| {
            window.insert_hitbox(
                Bounds::new(
                    input_bounds.origin,
                    size(crate::input::bookmarks::BOOKMARK_GUTTER_WIDTH, input_bounds.size.height),
                ),
                HitboxBehavior::Normal,
            )
        });
        // lumiStudio: 코드 렌즈 줄 요소(편집기 누르기 자리보다 나중에 걸어 그 위에서 먼저 받는다, code_lens.rs).
        let (code_lens_elements, code_lens_rects) = self.layout_code_lens_rows(
            &last_layout,
            &bounds,
            original_x,
            input_bounds.size.width,
            text_size,
            current_row,
            ghost_lines_height,
            window,
            cx,
        );

        // lumiStudio: 편집기 블록(렌즈 줄처럼 편집기 누르기 자리보다 나중에 건다, blocks.rs)·줄 끝 글(line_end_text.rs).
        let blocks = crate::input::blocks::prepaint_blocks(
            &self.state,
            &last_layout.visible_range,
            &bounds,
            &input_bounds,
            original_x + last_layout.line_number_width,
            (input_bounds.size.width - last_layout.line_number_width).max(px(1.)),
            last_layout.line_height,
            text_size,
            current_row.filter(|_| ghost_lines_height > px(0.)).map(|row| (row, ghost_lines_height)),
            window,
            cx,
        );
        let line_end_texts =
            crate::input::line_end_text::layout_line_end_texts(self.state.read(cx), &last_layout, text_size, window);
        // lumiStudio 8차 E: 줄 안 덧그림 칸(conceal.rs) — 글 0칸·0줄 자리(스크롤 반영).
        let inline_boxes = crate::input::conceal::prepaint_inline_boxes(
            &self.state,
            &last_layout,
            point(bounds.origin.x + last_layout.line_number_width, bounds.origin.y),
            window,
            cx,
        );

        // lumiStudio: 고정 스크롤 띠(렌즈·접기·거터 단추보다 나중에 걸어 그 위에서 먼저 받는다, sticky_scroll.rs).
        let sticky = crate::input::sticky_scroll::layout_sticky(
            self.state.read(cx),
            &last_layout,
            bounds,
            input_bounds,
            line_number_len,
            text_size,
            window,
        );

        let token_elements = self.prepaint_tokens(&last_layout, bounds, token_elements, window, cx);
        PrepaintState {
            sticky,
            token_elements,
            hitbox,
            bounds,
            last_layout,
            scroll_size,
            line_numbers,
            cursor_infos,
            cursor_scroll_offset,
            current_row,
            selection_paths,
            search_match_paths,
            hover_highlight_path,
            hover_definition_hitbox,
            document_color_paths,
            range_decoration_fills,
            range_decoration_frames,
            indent_guides_path,
            indent_guides_active_path,
            fold_icon_layout,
            gutter_actions,
            gutter_bars,
            bookmark_column_hitbox,
            code_lens_elements,
            code_lens_rects,
            blocks,
            line_end_texts,
            inline_boxes,
            ghost_first_line,
            ghost_lines,
            ghost_lines_height,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        input_bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (focus_handle, show_cursor, disabled, selected_range, editor_style, editor_paddings) = {
            let state = self.state.read(cx);
            (
                state.focus_handle.clone(),
                state.show_cursor(window, cx),
                state.disabled,
                *state.active_selection(),
                state.editor_style.clone(),
                state.editor_paddings,
            )
        };
        let focused = focus_handle.is_focused(window);
        let bounds = prepaint.bounds;
        let text_align = prepaint.last_layout.text_align;

        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.state.clone()),
            cx,
        );

        // Paint multi line text
        let line_height = window.line_height();
        let origin = bounds.origin;

        // lumiStudio: 줄 위쪽 y(코드 렌즈 줄을 셈한 표) + 캐럿 줄 뒤 유령 줄 밀기(그리기만 민다, 예전과 같음).
        let ghost_vi = prepaint
            .current_row
            .and_then(|row| prepaint.last_layout.visible_buffer_lines.iter().position(|&l| l == row));
        let ghost_height = prepaint.ghost_lines_height;
        let top_of = |vi: usize| {
            prepaint.last_layout.line_top(vi)
                + if ghost_vi.is_some_and(|g| vi > g) { ghost_height } else { px(0.) }
        };
        // lumiStudio: 앱이 끈 편집기는 현재 줄 강조를 칠하지 않는다(lumi_editor_look.rs)
        let lumi_look = super::lumi_editor_look::look_of(self.state.entity_id(), cx);
        let active_line_color = editor_style
            .editor_active_line
            .filter(|_| !lumi_look.hide_active_line)
            .map(|color| if disabled { color.opacity(0.5) } else { color });
        let editor_background = if disabled {
            editor_style.background.opacity(0.5)
        } else {
            editor_style.background
        };

        // Paint active line
        if let Some(line_numbers) = prepaint.line_numbers.as_ref() {
            // Each item is the normal lines.
            for (vi, ((_, rows), &buffer_line)) in line_numbers
                .iter()
                .zip(prepaint.last_layout.visible_buffer_lines.iter())
                .enumerate()
            {
                let is_active = prepaint.current_row == Some(buffer_line);
                let p = point(input_bounds.origin.x, origin.y + top_of(vi));
                let height = prepaint.last_layout.row_height_of(vi) * *rows as f32;
                // Paint the current line background
                if is_active {
                    if let Some(bg_color) = active_line_color {
                        window.paint_quad(fill(
                            Bounds::new(p, size(bounds.size.width, height)),
                            bg_color,
                        ));
                    }
                }
            }
        }

        // Keep scrollbar offset always be positive，Start from the left position
        let scroll_offset = if text_align == TextAlign::Right {
            (prepaint.scroll_size.width - prepaint.bounds.size.width).max(px(0.))
        } else if text_align == TextAlign::Center {
            (prepaint.scroll_size.width - prepaint.bounds.size.width)
                .half()
                .max(px(0.))
        } else {
            px(0.)
        };

        // Paint glyph backgrounds
        //
        // gpui's `paint` only draws glyphs, underlines, and strikethroughs, so decoration
        // backgrounds need their own pass. It runs ahead of the indent guides, selections,
        // and text so a highlighted range sits under them instead of covering them.
        for (vi, line) in prepaint.last_layout.lines.iter().enumerate() {
            let p = point(
                origin.x + prepaint.last_layout.line_number_width + scroll_offset,
                origin.y + top_of(vi),
            );

            line.paint_background(
                p,
                line_height,
                text_align,
                Some(prepaint.last_layout.content_width),
                window,
                cx,
            );
        }

        // Paint indent guides
        if let Some(path) = prepaint.indent_guides_path.take() {
            window.paint_path(path, editor_style.border.opacity(0.85));
        }
        // lumiStudio: 캐럿이 든 블록의 활성 안내선(indent_guides.rs) — 테마 색, 없으면 안내선 색을 글자색 쪽으로 진하게.
        if let Some(path) = prepaint.indent_guides_active_path.take() {
            let color = editor_style
                .editor_indent_guide_active
                .unwrap_or_else(|| editor_style.border.blend(editor_style.foreground.opacity(0.35)));
            window.paint_path(path, color);
        }

        // lumiStudio: 오른쪽 안내선(lumi_editor_look.rs) — 공백 한 칸 폭 × N
        if let Some(column) = lumi_look.margin_column.filter(|_| self.state.read(cx).is_multi_line()) {
            let tab = self.state.read(cx).mode.tab_size().tab_size.max(1);
            let width = super::lumi_editor_look::space_width(&window.text_style(), tab, window);
            let x = origin.x + prepaint.last_layout.line_number_width + super::lumi_editor_look::margin_x(width, tab, column);
            if x < bounds.right() {
                window.paint_quad(fill(
                    Bounds::new(point(x, bounds.top()), size(px(1.), bounds.size.height)),
                    editor_style.border.opacity(0.7),
                ));
            }
        }

        // Application decorations sit below the user's selection.
        for (path, color) in &prepaint.range_decoration_fills {
            window.paint_path(path.clone(), *color);
        }
        for (path, color) in &prepaint.range_decoration_frames {
            window.paint_path(path.clone(), *color);
        }

        // Paint selections
        if window.is_window_active() {
            let secondary_selection = Hsla {
                s: 0.1,
                ..editor_style.selection
            };
            // lumiStudio: 앱이 준 찾은 글 색(lumi_editor_look.rs)
            let match_color = lumi_look.search_color.unwrap_or(secondary_selection);
            for (path, is_active) in prepaint.search_match_paths.iter() {
                window.paint_path(path.clone(), match_color);

                if *is_active {
                    // lumiStudio: 지금 일치 색(앱이 정했으면, lumi_editor_look.rs)
                    window.paint_path(path.clone(), lumi_look.search_current_color.unwrap_or(editor_style.selection));
                }
            }

        }

        // lumiStudio: 선택은 초점·창 활성이면 선택색, 아니면 비활성 선택색(설정했을 때만, `inactive_selection.rs`).
        let selection_color = self.state.read(cx).selection_paint_color(window, cx);
        for path in prepaint.selection_paths.drain(..) {
            if let Some(color) = selection_color {
                window.paint_path(path, color);
            }
        }

        if window.is_window_active() {
            let secondary_selection = Hsla {
                s: 0.1,
                ..editor_style.selection
            };
            // Paint hover highlight
            if let Some(path) = prepaint.hover_highlight_path.take() {
                window.paint_path(path, secondary_selection);
            }
        }

        // Paint document colors
        for (path, color) in prepaint.document_color_paths.iter() {
            let color = if disabled { color.opacity(0.5) } else { *color };
            window.paint_path(path.clone(), color);
        }

        // Paint text with inline completion ghost line support
        let ghost_lines = &prepaint.ghost_lines;
        let has_ghost_lines = !ghost_lines.is_empty();

        // Track the y-position of the cursor row for positioning the first line suffix
        let mut cursor_row_y = None;

        for (vi, (line, &buffer_line)) in prepaint
            .last_layout
            .lines
            .iter()
            .zip(prepaint.last_layout.visible_buffer_lines.iter())
            .enumerate()
        {
            let row = buffer_line;
            let line_y = origin.y + top_of(vi);
            let p = point(
                origin.x + prepaint.last_layout.line_number_width + (scroll_offset),
                line_y,
            );

            // Paint the actual line
            _ = line.paint(
                p,
                line_height,
                text_align,
                Some(prepaint.last_layout.content_width),
                window,
                cx,
            );
            let mut offset_y = line_y - origin.y + line.size(line_height).height;

            if Some(row) == prepaint.current_row {
                cursor_row_y = Some(line_y);
            }

            // After the cursor row, paint ghost lines (which shifts subsequent content down)
            if has_ghost_lines && Some(row) == prepaint.current_row {
                let ghost_x = origin.x + prepaint.last_layout.line_number_width;

                for ghost_line in ghost_lines {
                    let ghost_p = point(ghost_x, origin.y + offset_y);

                    // Paint semi-transparent background for ghost line
                    let ghost_bounds = Bounds::new(
                        ghost_p,
                        size(
                            bounds.size.width - prepaint.last_layout.line_number_width,
                            line_height,
                        ),
                    );
                    window.paint_quad(fill(ghost_bounds, editor_background));

                    // Paint ghost line text
                    _ = ghost_line.paint(
                        ghost_p,
                        line_height,
                        text_align,
                        Some(prepaint.last_layout.content_width),
                        window,
                        cx,
                    );
                    offset_y += line_height;
                }
            }
        }

        for element in &mut prepaint.token_elements {
            element.paint(window, cx);
        }

        // lumiStudio: 줄 끝 글(line_end_text.rs) — 블록 덧그림이 그 위를 덮는다.
        crate::input::line_end_text::paint_line_end_texts(
            &prepaint.line_end_texts,
            point(origin.x + prepaint.last_layout.line_number_width + scroll_offset, origin.y),
            &top_of,
            line_height,
            window,
            cx,
        );

        // lumiStudio: 코드 렌즈 줄(code_lens.rs). 거터(줄 번호) 바탕이 나중에 덮어 가로 스크롤 때 거터 밑으로 숨는다.
        for element in prepaint.code_lens_elements.iter_mut() {
            element.paint(window, cx);
        }
        // lumiStudio 8차 E: 줄 안 덧그림 칸(conceal.rs) — 비워 둔 칸 위에. 블록 덧그림이 그 위를 덮는다.
        for element in prepaint.inline_boxes.iter_mut() {
            element.paint(window, cx);
        }
        // lumiStudio: 편집기 블록(blocks.rs) — 덮는 줄 위 덧그림·줄 아래 빈 칸. 거터 바탕이 나중에 덮는다.
        for element in prepaint.blocks.0.iter_mut() {
            element.paint(window, cx);
        }

        // Paint blinking cursors (shared blink state for all carets)
        if focused && show_cursor {
            for cursor_info in prepaint.cursor_infos_with_scroll() {
                window.paint_quad(fill(cursor_info.bounds, editor_style.caret));
            }
        }

        // Paint line numbers
        if let Some(line_numbers) = prepaint.line_numbers.as_ref() {
            let number_shift = if self.state.read(cx).display_map.bookmarks.gutter() {
                crate::input::bookmarks::BOOKMARK_GUTTER_WIDTH
            } else {
                px(0.)
            } + crate::input::diagnostic_marks::diagnostic_gutter_width(self.state.read(cx).mode.diagnostics())
                + crate::input::gutter_actions::gutter_action_width(&self.state.read(cx).display_map.gutter_actions);

            // The gutter is a fixed overlay above horizontally scrolling text.
            // Always give it an opaque editor background when the theme does not
            // provide a dedicated gutter color, and cover the complete gutter so
            // text cannot show through its right-side spacing/fold-icon area.
            let gutter_bg = self
                .state
                .read(cx)
                .gutter_background
                .or(editor_style.editor_gutter_background)
                .unwrap_or(editor_background);
            let gutter_bounds = editor_gutter_bounds(
                input_bounds,
                prepaint.last_layout.line_number_width,
                prepaint.ghost_lines_height,
                editor_paddings,
            );
            // lumiStudio: 좁은 거터는 오른쪽 끝 빈 칸을 편집기 바탕으로(본문과 거터 바탕 사이를 띄운다)
            let text_gap = gutter_text_gap(self.state.read(cx).compact_gutter).min(gutter_bounds.size.width);
            let mut gutter_fill = gutter_bounds;
            gutter_fill.size.width -= text_gap;
            window.paint_quad(fill(gutter_fill, gutter_bg));
            if text_gap > px(0.) {
                let gap = Bounds::new(point(gutter_fill.right(), gutter_bounds.top()), size(text_gap, gutter_bounds.size.height));
                window.paint_quad(fill(gap, editor_background));
            }

            // lumiStudio: 번호 칸 너비(앞 칸들·오른쪽 여백·접기 칸 제외) — 줄 번호를 이 칸 오른쪽 끝에 붙인다.
            let number_col_w = {
                let st = self.state.read(cx);
                let fold = if st.mode.is_folding() { fold_hitbox_width(st.compact_gutter) } else { px(0.) };
                (prepaint.last_layout.line_number_width - number_shift - line_number_margin(st.compact_gutter) - fold).max(px(0.))
            };
            // lumiStudio: 여러 줄 선택이면 (첫 줄, 끝 줄)
            let multi_rows = {
                let st = self.state.read(cx);
                let (lo, hi) = (selected_range.start.min(selected_range.end), selected_range.start.max(selected_range.end));
                let (r0, mut r1) = (st.text.offset_to_point(lo).row, st.text.offset_to_point(hi).row);
                if r1 > r0 && st.text.line_start_offset(r1) == hi {
                    r1 -= 1;
                }
                (r1 > r0).then_some((r0, r1))
            };
            // Each item is the normal lines.
            for (vi, ((number_line, rows), &buffer_line)) in line_numbers
                .iter()
                .zip(prepaint.last_layout.visible_buffer_lines.iter())
                .enumerate()
            {
                // lumiStudio: 북마크 칸이 가장 왼쪽이라 줄 번호를 그 너비만큼 오른쪽으로 민다.
                let mut offset_y = top_of(vi);
                let p = point(input_bounds.origin.x + number_shift, origin.y + offset_y);
                let is_active = prepaint.current_row == Some(buffer_line);

                // lumiStudio 8차 E: 줄 글자 배율만큼 행이 높다.
                let row_h = prepaint.last_layout.row_height_of(vi);
                let height = row_h * *rows as f32;
                // lumiStudio: 여러 줄이 선택되면 선택된 줄의 거터 배경도 선택색으로(끝이 다음 줄 맨 앞이면 그 줄은 뺀다).
                if let (Some(sel), Some((r0, r1))) = (selection_color, multi_rows) {
                    if buffer_line >= r0 && buffer_line <= r1 {
                        window.paint_quad(fill(
                            Bounds::new(point(gutter_bounds.origin.x, p.y), size(gutter_bounds.size.width, height)),
                            sel.opacity(0.6),
                        ));
                    }
                }
                // paint active line number background
                if is_active {
                    if let Some(bg_color) = active_line_color {
                        window.paint_quad(fill(
                            Bounds::new(
                                point(gutter_bounds.origin.x, p.y),
                                size(gutter_bounds.size.width, height),
                            ),
                            bg_color,
                        ));
                    }
                }

                // 줄 번호는 첫 시각 행에만 그린다(이어지는 행은 빈 자리)
                {
                    let x = p.x + (number_col_w - number_line.width).max(px(0.));
                    _ = number_line.paint(point(x, origin.y + offset_y), row_h, TextAlign::Left, None, window, cx);
                    offset_y += row_h * *rows as f32;
                }
            }
        }

        // lumiStudio: 거터 색 막대(겹침 모드) — 접기 아이콘 아래(겹친 자리는 접기 단추가 먼저 받는다).
        for element in prepaint.gutter_bars.iter_mut() {
            element.paint(window, cx);
        }

        // Paint fold icons (only visible on hover or for current line)
        self.paint_fold_icons(
            &mut prepaint.fold_icon_layout,
            prepaint.current_row,
            window,
            cx,
        );

        // lumiStudio: 거터 줄 단추(gutter_actions.rs, 단추 칸 = 진단 칸 오른쪽).
        for element in prepaint.gutter_actions.iter_mut() {
            element.paint(window, cx);
        }

        // lumiStudio: 진단 심각도 표식(북마크 칸 오른쪽의 진단 칸, diagnostic_marks.rs).
        let severity_marks = {
            let state = self.state.read(cx);
            let b = &state.display_map.bookmarks;
            match state.mode.diagnostics() {
                Some(set) if set.marks && !set.is_empty() && prepaint.line_numbers.is_some() => Some((
                    crate::input::diagnostic_marks::worst_by_line(set),
                    if b.gutter() { crate::input::bookmarks::BOOKMARK_GUTTER_WIDTH } else { px(0.) },
                    state.editor_style.diagnostics,
                    state.editor_style.background,
                )),
                _ => None,
            }
        };
        if let Some((worst, bookmark_w, colors, inner)) = severity_marks {
            use crate::input::diagnostic_marks::DIAGNOSTIC_GUTTER_WIDTH;
            let column_x = input_bounds.origin.x + bookmark_w;
            for (vi, &buffer_line) in prepaint.last_layout.visible_buffer_lines.iter().enumerate() {
                if let Some(sev) = worst.get(&buffer_line) {
                    let y = origin.y + top_of(vi);
                    let cell = Bounds::new(point(column_x, y), size(DIAGNOSTIC_GUTTER_WIDTH, line_height));
                    crate::input::diagnostic_marks::paint_gutter_severity(cell, *sev, colors, inner, window);
                }
            }
        }

        // lumiStudio: 줄 북마크 표식(줄 번호와 접기 아이콘 사이 칸).
        let marks = {
            let state = self.state.read(cx);
            let b = &state.display_map.bookmarks;
            (b.gutter() && !b.items().is_empty() && prepaint.line_numbers.is_some())
                .then(|| (b.items().to_vec(), b.style()))
        };
        if let Some((items, style)) = marks {
            use crate::input::bookmarks::{BOOKMARK_GUTTER_WIDTH, paint_gutter_bookmark};
            // 가장 왼쪽(줄 번호 앞).
            let column_x = input_bounds.origin.x;
            let font = window.text_style().font();
            let text_size = window.text_style().font_size.to_pixels(window.rem_size());
            for (vi, &buffer_line) in prepaint.last_layout.visible_buffer_lines.iter().enumerate() {
                if let Ok(i) = items.binary_search_by_key(&buffer_line, |b| b.line) {
                    let y = origin.y + top_of(vi);
                    let cell = Bounds::new(point(column_x, y), size(BOOKMARK_GUTTER_WIDTH, line_height));
                    paint_gutter_bookmark(cell, items[i].number, style, &font, text_size, window, cx);
                }
            }
        }

        // lumiStudio: 북마크 칸 위에 마우스가 있으면 그 줄에 흐린 북마크 기호(눌러 달 수 있다는 암시).
        if let Some(hitbox) = prepaint.bookmark_column_hitbox.as_ref() {
            use crate::input::bookmarks::{BOOKMARK_GUTTER_WIDTH, paint_gutter_bookmark};
            // 칸 근처 마우스 움직임마다 다시 그려, 들어오고 나갈 때 기호가 따라온다
            let near = Bounds::new(
                point(input_bounds.origin.x, input_bounds.origin.y),
                size(BOOKMARK_GUTTER_WIDTH + px(48.), input_bounds.size.height),
            );
            window.on_mouse_event(move |ev: &MouseMoveEvent, _, window, _| {
                if near.contains(&ev.position) {
                    window.refresh();
                }
            });
            let mouse = window.mouse_position();
            if hitbox.is_hovered(window) {
                let existing: Vec<usize> = self.state.read(cx).display_map.bookmarks.items().iter().map(|b| b.line).collect();
                let style = self.state.read(cx).display_map.bookmarks.style();
                let font = window.text_style().font();
                let text_size = window.text_style().font_size.to_pixels(window.rem_size());
                for (vi, (line, &buffer_line)) in prepaint.last_layout.lines.iter().zip(prepaint.last_layout.visible_buffer_lines.iter()).enumerate() {
                    let top = origin.y + top_of(vi);
                    // lumiStudio (2026-11-19): 줄 글자 배율을 반영한 행 높이(누르기 판정 `bookmark_gutter_line_at` 과 같게)
                    let bottom = top + line.row_height(line_height) * line.wrapped_lines.len().max(1) as f32;
                    if mouse.y >= top && mouse.y < bottom {
                        if existing.binary_search(&buffer_line).is_err() {
                            let faint = crate::input::bookmarks::BookmarkStyle {
                                background: style.background.opacity(0.35),
                                foreground: style.foreground.opacity(0.35),
                                ..style
                            };
                            let cell = Bounds::new(point(input_bounds.origin.x, top), size(BOOKMARK_GUTTER_WIDTH, line_height));
                            paint_gutter_bookmark(cell, None, faint, &font, text_size, window, cx);
                        }
                        break;
                    }
                }
            }
        }

        // lumiStudio: 고정 스크롤 띠(글·캐럿·거터 위, sticky_scroll.rs).
        match prepaint.sticky.as_ref() {
            Some(layout) => crate::input::sticky_scroll::paint_sticky(layout, &self.state, window, cx),
            None => self.state.read(cx).set_sticky_stats(None),
        }

        self.state.update(cx, |state, cx| {
            let geometry_changed = state.last_bounds != Some(bounds)
                || state.input_bounds != input_bounds
                || state.scroll_size != prepaint.scroll_size
                || state.last_layout.as_ref().is_none_or(|layout| {
                    layout.cursor_bounds != prepaint.last_layout.cursor_bounds
                        || layout.line_height != prepaint.last_layout.line_height
                });
            state.last_layout = Some(prepaint.last_layout.clone());
            state.report_visible_range(cx);
            state.last_bounds = Some(bounds);
            state.lens_rects = prepaint.code_lens_rects.clone();
            // lumiStudio: 블록 위에서도 호버 카드를 막는다(렌즈 줄과 같은 길, blocks.rs).
            state.lens_rects.extend(prepaint.blocks.1.iter().copied());
            state.painted_blocks = prepaint.blocks.2.clone();
            // lumiStudio: 고정 스크롤 띠 위에서도 호버 카드를 막는다(렌즈 줄과 같은 길).
            if let Some(layout) = prepaint.sticky.as_ref() {
                state.lens_rects.extend(layout.rects());
            }
            state.last_cursor = Some(state.cursor());
            state.set_input_bounds(input_bounds, cx);
            state.last_selected_range = Some(selected_range);
            state.scroll_size = prepaint.scroll_size;
            state.update_scroll_offset(Some(prepaint.cursor_scroll_offset), cx);
            state.deferred_scroll_offset = None;

            // Layout consumers need changed geometry, not another notification
            // for every paint of an unchanged input.
            if geometry_changed {
                cx.notify();
            }
        });

        if let Some(hitbox) = prepaint.bookmark_column_hitbox.as_ref() {
            window.set_cursor_style(gpui::CursorStyle::Arrow, hitbox);
        }
        if let Some(hitbox) = prepaint.hover_definition_hitbox.as_ref()
            && !window.modifiers().alt
        {
            window.set_cursor_style(gpui::CursorStyle::PointingHand, &hitbox);
        }

        // Paint inline completion first line suffix (after cursor on same line)
        if focused {
            if let Some(first_line) = &prepaint.ghost_first_line {
                let active_cursor = prepaint
                    .cursor_infos_with_scroll()
                    .into_iter()
                    .find(|info| info.is_active);
                if let (Some(cursor_info), Some(cursor_row_y)) = (active_cursor, cursor_row_y) {
                    let cursor_bounds = cursor_info.bounds;
                    let first_line_x = cursor_bounds.origin.x + cursor_bounds.size.width;
                    let p = point(first_line_x, cursor_row_y);

                    // Paint background to cover any existing text
                    let bg_bounds = Bounds::new(p, size(first_line.width + px(4.), line_height));
                    window.paint_quad(fill(bg_bounds, editor_background));

                    // Paint first line completion text
                    _ = first_line.paint(p, line_height, text_align, None, window, cx);
                }
            }
        }

        self.paint_mouse_listeners(&prepaint.hitbox, window, cx);
    }
}

/// Split placeholder text into display lines and trim runs to each line.
fn placeholder_line_runs<'a>(
    display_text: &'a str,
    runs: &[TextRun],
) -> Vec<(&'a str, Vec<TextRun>)> {
    let mut result = Vec::new();
    let mut line_offset = 0;

    for line in display_text.split('\n') {
        let line_runs = runs_for_range(runs, line_offset, &(0..line.len()));
        debug_assert_eq!(
            line_runs.iter().map(|run| run.len).sum::<usize>(),
            line.len()
        );
        result.push((line, line_runs));
        // Advance in the whole-placeholder coordinate space, including the separator.
        line_offset += line.len() + 1;
    }

    result
}

/// Get the runs for the given range.
///
/// The range is the byte range of the wrapped line.
pub(super) fn runs_for_range(
    runs: &[TextRun],
    line_offset: usize,
    range: &Range<usize>,
) -> Vec<TextRun> {
    let mut result = vec![];
    let range = (line_offset + range.start)..(line_offset + range.end);
    let mut cursor = 0;

    for run in runs {
        let run_start = cursor;
        let run_end = cursor + run.len;

        if run_end <= range.start {
            cursor = run_end;
            continue;
        }

        if run_start >= range.end {
            break;
        }

        let start = range.start.max(run_start) - run_start;
        let end = range.end.min(run_end) - run_start;
        let len = end - start;

        if len > 0 {
            result.push(TextRun { len, ..run.clone() });
        }

        cursor = run_end;
    }

    result
}

/// Clip sorted `styles` to the sorted, disjoint `ranges`, splitting styles
/// that span several ranges and dropping coverage in the gaps between them.
fn clip_styles_to_ranges(
    styles: Vec<(Range<usize>, HighlightStyle)>,
    ranges: &[Range<usize>],
) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut result = Vec::with_capacity(styles.len());
    let mut range_ix = 0;

    for (style_range, style) in styles {
        while range_ix < ranges.len() && ranges[range_ix].end <= style_range.start {
            range_ix += 1;
        }

        let mut ix = range_ix;
        while ix < ranges.len() && ranges[ix].start < style_range.end {
            let start = style_range.start.max(ranges[ix].start);
            let end = style_range.end.min(ranges[ix].end);
            if start < end {
                result.push((start..end, style));
            }
            ix += 1;
        }
    }

    result
}

/// Snap run boundaries to char boundaries of `text` and cap them at its
/// length. Style ranges are byte offsets that can drift off char boundaries
/// (a stale syntax tree, a range in the wrong coordinate space) and the
/// platform text system panics when a run splits a multi-byte character.
///
/// Returns `None` when the runs are already aligned (the common case).
pub(super) fn align_runs_to_char_boundaries(text: &str, runs: &[TextRun]) -> Option<Vec<TextRun>> {
    let mut end = 0;
    let aligned = runs.iter().all(|run| {
        end += run.len;
        end <= text.len() && text.is_char_boundary(end)
    });
    if aligned {
        return None;
    }

    let mut result = Vec::with_capacity(runs.len());
    let mut cursor = 0;
    let mut raw_end = 0;
    for run in runs {
        raw_end = (raw_end + run.len).min(text.len());
        let mut end = raw_end;
        while !text.is_char_boundary(end) {
            end += 1;
        }
        if end > cursor {
            result.push(TextRun {
                len: end - cursor,
                ..run.clone()
            });
            cursor = end;
        }
    }

    Some(result)
}

fn split_run_for_ime_underline(
    run: TextRun,
    run_range: Range<usize>,
    marked_range: Option<Range<usize>>,
    marked_underline: Option<UnderlineStyle>,
) -> SmallVec<[TextRun; 3]> {
    if run.len == 0 {
        return SmallVec::new();
    }

    let Some(marked) = marked_range else {
        return [run].into_iter().collect();
    };

    let intersection_start = run_range.start.max(marked.start);
    let intersection_end = run_range.end.min(marked.end);
    if intersection_start >= intersection_end {
        return [run].into_iter().collect();
    }

    [
        TextRun {
            len: intersection_start - run_range.start,
            ..run.clone()
        },
        TextRun {
            len: intersection_end - intersection_start,
            underline: marked_underline,
            ..run.clone()
        },
        TextRun {
            len: run_range.end - intersection_end,
            ..run
        },
    ]
    .into_iter()
    .filter(|run| run.len > 0)
    .collect()
}

/// Whether any of these runs paints a glyph background, used to skip the background
/// paint pass for lines without highlights.
fn has_background(runs: &[TextRun]) -> bool {
    runs.iter().any(|run| run.background_color.is_some())
}

pub(super) fn split_runs_by_bg_segments(
    start_offset: usize,
    runs: &[TextRun],
    bg_segments: &[(Range<usize>, Hsla)],
) -> Vec<TextRun> {
    let mut result = vec![];

    let mut cursor = start_offset;
    for run in runs {
        let mut run_start = cursor;
        let run_end = cursor + run.len;

        for (bg_range, bg_color) in bg_segments {
            if run_end <= bg_range.start || run_start >= bg_range.end {
                continue;
            }

            // Overlap exists
            if run_start < bg_range.start {
                // Add the part before the background range
                result.push(TextRun {
                    len: bg_range.start - run_start,
                    ..run.clone()
                });
            }

            // Add the overlapping part with background color
            let overlap_start = run_start.max(bg_range.start);
            let overlap_end = run_end.min(bg_range.end);
            let text_color = if bg_color.l >= 0.5 {
                gpui::black()
            } else {
                gpui::white()
            };

            let run_len = overlap_end.saturating_sub(overlap_start);
            if run_len > 0 {
                result.push(TextRun {
                    len: run_len,
                    color: text_color,
                    ..run.clone()
                });

                cursor = bg_range.end;
                run_start = cursor;
            }
        }

        if run_end > cursor {
            // Add the part after the background range
            result.push(TextRun {
                len: run_end - cursor,
                ..run.clone()
            });
        }

        cursor = run_end;
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{EditorMode, EditorState, FoldRange, RangeDecoration, Redo, Undo};
    use gpui::{
        AppContext as _, Context, EntityInputHandler as _, Render, TestAppContext,
        VisualTestContext, div,
    };

    #[test]
    fn line_number_column_stays_at_three_digits_then_grows_up_to_seven() {
        assert_eq!(line_number_len(1), 3);
        assert_eq!(line_number_len(9), 3);
        assert_eq!(line_number_len(10), 3);
        assert_eq!(line_number_len(999), 3);
        assert_eq!(line_number_len(1_000), 4);
        assert_eq!(line_number_len(999_999), 6);
        assert_eq!(line_number_len(9_999_999), 7);
        assert_eq!(line_number_len(10_000_000), 7);
    }

    #[test]
    fn displayed_line_number_stays_within_seven_digits() {
        assert_eq!(displayed_line_number(42), 42);
        assert_eq!(displayed_line_number(9_999_999), 9_999_999);
        assert_eq!(displayed_line_number(10_000_000), 9_999_999);
    }

    struct DecorationHarness(Entity<EditorState>);

    impl Render for DecorationHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(self.0.clone())
        }
    }

    fn decoration_editor(
        cx: &mut TestAppContext,
        text: &str,
        wrap: bool,
    ) -> (Entity<EditorState>, gpui::WindowHandle<DecorationHarness>) {
        cx.update(crate::init);
        let mut editor = None;
        let window = cx.open_window(size(px(240.), px(140.)), |window, cx| {
            let state = cx.new(|cx| {
                EditorState::new(window, cx)
                    .soft_wrap(wrap)
                    .folding(true)
                    .default_value(text)
            });
            editor = Some(state.clone());
            DecorationHarness(state)
        });
        (editor.unwrap(), window)
    }

    struct TextareaHarness(Entity<crate::input::TextareaState>);

    impl Render for TextareaHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(self.0.clone())
        }
    }

    #[gpui::test]
    fn set_scroll_offset_past_the_end_is_clamped(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let text = (1..=40)
            .map(|line| format!("line {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut textarea = None;
        let window = cx.open_window(size(px(240.), px(400.)), |window, cx| {
            let state =
                cx.new(|cx| crate::input::TextareaState::new(window, cx).default_value(text));
            textarea = Some(state.clone());
            TextareaHarness(state)
        });
        let textarea = textarea.unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            textarea.update(cx, |state, cx| {
                state.set_scroll_offset(point(px(0.), px(-10_000.)), cx)
            });
            window.draw(cx).clear(cx);

            let state = textarea.read(cx);
            let painted = state
                .editor_scrollbar_snapshot
                .get()
                .unwrap()
                .cursor_scroll_offset;
            let furthest = (state.input_bounds.size.height - state.scroll_size.height).min(px(0.));
            assert!(furthest < px(0.));
            assert_eq!(painted.y, furthest);

            let layout = state.last_layout.as_ref().unwrap();
            let rows = viewport_visible_lines(state.input_bounds.size.height, layout.line_height);
            assert!(layout.visible_range.len() >= rows);
        });
    }

    #[gpui::test]
    fn set_scroll_offset_past_the_end_is_clamped_in_a_code_editor(cx: &mut TestAppContext) {
        let text = (1..=40)
            .map(|line| format!("line {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        let (editor, window) = decoration_editor(cx, &text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            editor.update(cx, |state, cx| {
                state.set_scroll_offset(point(px(0.), px(-10_000.)), cx)
            });
            window.draw(cx).clear(cx);

            let state = editor.read(cx);
            let painted = state
                .editor_scrollbar_snapshot
                .get()
                .unwrap()
                .cursor_scroll_offset;
            // The furthest offset includes the room below the last line.
            let furthest = state.input_bounds.size.height - state.scroll_size.height;
            assert!(-furthest > state.input_bounds.size.height);
            assert_eq!(painted.y, furthest);
        });
    }

    #[gpui::test]
    fn selection_paths_follow_the_input_and_its_menu_focus(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, "alpha beta", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let menu_focus = cx.focus_handle();
            let other_focus = cx.focus_handle();
            editor.update(cx, |state, cx| {
                state.set_selected_range(0..5, cx);
                state.focus(window, cx);
            });

            let selection_paths = |window: &mut Window, cx: &mut App| {
                window.draw(cx).clear(cx);
                let state = editor.read(cx);
                let layout = state.last_layout.clone().unwrap();
                let mut bounds = state.input_bounds;
                TextElement::new(editor.clone()).layout_selections(&layout, &mut bounds, window, cx)
            };
            let focused_paths = selection_paths(window, cx).len();
            assert!(focused_paths > 0);

            editor.update(cx, |state, cx| {
                state.set_selection_focus(Some(menu_focus.clone()), cx);
            });
            menu_focus.focus(window, cx);
            assert!(!editor.read(cx).focus_handle.is_focused(window));
            assert_eq!(selection_paths(window, cx).len(), focused_paths);
            // The opening frame can still use the input's old focus. Check
            // another frame with the menu already focused as well.
            assert_eq!(selection_paths(window, cx).len(), focused_paths);

            other_focus.focus(window, cx);
            assert!(selection_paths(window, cx).is_empty());
            assert_eq!(editor.read(cx).selected_range(), 0..5);

            menu_focus.focus(window, cx);
            editor.update(cx, |state, cx| state.set_selection_focus(None, cx));
            assert!(selection_paths(window, cx).is_empty());
            editor.update(cx, |state, cx| state.focus(window, cx));
            assert_eq!(selection_paths(window, cx).len(), focused_paths);

            // Retaining the input must not keep a removed menu alive.
            let weak_menu = menu_focus.downgrade();
            editor.update(cx, |state, cx| {
                state.set_selection_focus(Some(menu_focus.clone()), cx);
            });
            menu_focus.focus(window, cx);
            drop(menu_focus);
            assert!(weak_menu.upgrade().is_none());
            assert!(selection_paths(window, cx).is_empty());
        });
    }

    #[gpui::test]
    fn horizontal_scroll_is_clamped_before_text_and_caret_layout(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, "short text", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.clone().unwrap();
            let input_bounds = state.input_bounds;
            let scroll_size = input_bounds.size;
            let element = TextElement::new(editor.clone());
            let mut bounds = input_bounds;
            let (baseline, _, _) =
                element.layout_cursors(&layout, &mut bounds, scroll_size, window, cx);

            // Both a stale offset after deletion and a deferred scroll target must
            // be limited before either text or carets are positioned this frame.
            for deferred in [None, Some(point(px(-80.), px(0.)))] {
                editor.update(cx, |state, _| {
                    state.scroll_handle.set_offset(point(px(-40.), px(0.)));
                    state.deferred_scroll_offset = deferred;
                });
                let mut bounds = input_bounds;
                let (carets, offset, _) =
                    element.layout_cursors(&layout, &mut bounds, scroll_size, window, cx);
                assert_eq!(offset.x, px(0.));
                assert_eq!(bounds.origin.x, input_bounds.origin.x);
                assert_eq!(carets.len(), baseline.len());
                for (caret, original) in carets.iter().zip(&baseline) {
                    assert_eq!(caret.bounds.origin.x, original.bounds.origin.x);
                }
                editor.update(cx, |state, cx| {
                    state.scroll_size = scroll_size;
                    state.update_scroll_offset(Some(offset), cx);
                    assert_eq!(state.scroll_handle.offset().x, offset.x);
                });
            }
        });
    }

    #[gpui::test]
    fn aligned_horizontal_scroll_clamps_deferred_targets(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, &"wide text ".repeat(80), false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let mut layout = editor.read(cx).last_layout.clone().unwrap();
            let input_bounds = editor.read(cx).input_bounds;
            let element = TextElement::new(editor.clone());

            for alignment in [TextAlign::Left, TextAlign::Right, TextAlign::Center] {
                layout.text_align = alignment;
                for overflow in [px(0.), px(120.)] {
                    let scroll_size =
                        size(input_bounds.size.width + overflow, input_bounds.size.height);
                    let minimum = if alignment == TextAlign::Left {
                        -overflow
                    } else {
                        -overflow - CURSOR_WIDTH
                    };
                    editor.update(cx, |state, _| {
                        state.text_align = alignment;
                        state.last_selected_range = Some(*state.active_selection());
                        state.deferred_scroll_offset = Some(point(minimum, px(0.)));
                    });
                    let mut bounds = input_bounds;
                    let (expected, _, _) =
                        element.layout_cursors(&layout, &mut bounds, scroll_size, window, cx);

                    for target in [minimum - px(100.), px(100.)] {
                        editor.update(cx, |state, _| {
                            state.deferred_scroll_offset = Some(point(target, px(0.)));
                        });
                        let mut bounds = input_bounds;
                        let (carets, offset, _) =
                            element.layout_cursors(&layout, &mut bounds, scroll_size, window, cx);
                        let expected_offset = if target < minimum { minimum } else { px(0.) };
                        assert_eq!(offset.x, expected_offset);
                        assert_eq!(bounds.left(), input_bounds.left() + expected_offset);
                        if target < minimum {
                            assert_eq!(carets[0].bounds, expected[0].bounds);
                        }
                        if alignment == TextAlign::Right {
                            assert!(carets[0].bounds.right() <= input_bounds.right());
                        }
                        editor.update(cx, |state, cx| {
                            state.scroll_size = scroll_size;
                            state.update_scroll_offset(Some(offset), cx);
                            assert_eq!(state.scroll_handle.offset().x, expected_offset);
                        });
                    }
                }
            }
        });
    }

    #[gpui::test]
    fn deferred_horizontal_scroll_moves_every_caret(cx: &mut TestAppContext) {
        use super::super::{cursor::CursorSelection, selection::CursorId};

        let (editor, window) = decoration_editor(cx, &"wide text ".repeat(80), false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let layout = editor.read(cx).last_layout.clone().unwrap();
            let input_bounds = editor.read(cx).input_bounds;
            let scroll_size = size(input_bounds.size.width + px(120.), input_bounds.size.height);
            let element = TextElement::new(editor.clone());

            for offsets in [[0, 2, 4], [0, 4, 2], [4, 0, 2]] {
                editor.update(cx, |state, _| {
                    state.selections.replace_all(
                        offsets
                            .into_iter()
                            .enumerate()
                            .map(|(id, offset)| {
                                CursorSelection::new(CursorId::new(id), offset, offset)
                            })
                            .collect(),
                    );
                    state.last_selected_range = Some(*state.active_selection());
                    state.scroll_handle.set_offset(point(px(0.), px(0.)));
                    state.deferred_scroll_offset = None;
                });
                let mut bounds = input_bounds;
                let (baseline, _, _) =
                    element.layout_cursors(&layout, &mut bounds, scroll_size, window, cx);
                editor.update(cx, |state, _| {
                    state.deferred_scroll_offset = Some(point(px(-60.), px(0.)));
                });
                let mut bounds = input_bounds;
                let (carets, offset, _) =
                    element.layout_cursors(&layout, &mut bounds, scroll_size, window, cx);
                assert_eq!(offset.x, px(-60.));
                assert_eq!(carets.len(), 3);
                for (caret, original) in carets.iter().zip(baseline) {
                    assert_eq!(caret.bounds.left(), original.bounds.left() - px(60.));
                }
            }
        });
    }

    #[gpui::test]
    fn editor_line_number_gutter_resizes_with_document_lines(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, &"x\n".repeat(8), false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let narrow = editor
                .read(cx)
                .last_layout
                .as_ref()
                .unwrap()
                .line_number_width;

            let longer_text = "x\n".repeat(99);
            editor.update(cx, |state, cx| {
                state.set_value(longer_text.as_str(), window, cx)
            });
            window.draw(cx).clear(cx);
            let middle = editor
                .read(cx)
                .last_layout
                .as_ref()
                .unwrap()
                .line_number_width;
            assert_eq!(middle, narrow, "one to three digits must share a width");

            let longest_text = "x\n".repeat(999);
            editor.update(cx, |state, cx| {
                state.set_value(longest_text.as_str(), window, cx)
            });
            window.draw(cx).clear(cx);
            let wide = editor
                .read(cx)
                .last_layout
                .as_ref()
                .unwrap()
                .line_number_width;

            assert!(
                wide > narrow,
                "more line-number digits must widen the gutter"
            );
        });
    }

    #[gpui::test]
    fn geometric_decorations_clip_scrolled_viewport_and_cull_offscreen_ranges(
        cx: &mut TestAppContext,
    ) {
        let text = "abcdefghij\n".repeat(100);
        let (editor, window) = decoration_editor(cx, &text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                state.create_range_decorations_collection(
                    vec![
                        RangeDecoration::new(0..text.len()).with_style(RangeDecorationStyle::Fill),
                        RangeDecoration::new(0..text.len()),
                        RangeDecoration::new(0..3),
                        RangeDecoration::new(text.len() - 3..text.len()),
                    ],
                    cx,
                );
            });
            window.draw(cx).clear(cx);
            editor.update(cx, |state, cx| {
                let height = state.last_layout.as_ref().unwrap().line_height;
                state.set_scroll_offset(point(px(0.), -height * 40.), cx);
            });
            // Deferred scroll is committed by prepaint and reflected next frame.
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            assert!(layout.visible_range_offset.start > 0);
            assert!(layout.visible_range_offset.end < text.len());
            let all =
                TextElement::<EditorMode>::layout_range_corners(&(0..text.len()), layout).unwrap();
            let clipped = TextElement::<EditorMode>::layout_range_corners(
                &layout.visible_range_offset,
                layout,
            )
            .unwrap();
            assert_eq!(all, clipped);
            assert!(!all.is_empty());
            assert!(TextElement::<EditorMode>::layout_range_corners(&(0..3), layout).is_none());
            // Also execute the production path building seam, not just the corner helper.
            let (fills, frames) = TextElement::new(editor.clone()).layout_range_decorations(
                layout,
                &state.input_bounds,
                window,
                state.input_bounds,
                cx,
            );
            assert_eq!(fills.len(), 1);
            assert_eq!(frames.len(), 1);
        });
    }

    #[gpui::test]
    fn geometric_decorations_use_shaped_wrap_boundaries_and_newline_cells(cx: &mut TestAppContext) {
        let text = "    héllo world héllo world héllo world héllo world\n\nlast";
        let (editor, window) = decoration_editor(cx, text, true);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            let first = &layout.lines[0];
            assert!(first.wrapped_lines.len() > 1);
            assert!(first.wrap_indent > px(0.));
            let boundary = first.wrapped_lines[0].len;
            let first_row =
                TextElement::<EditorMode>::layout_range_corners(&(0..boundary), layout).unwrap();
            assert_eq!(
                first_row.len(),
                1,
                "a wrap end must not open the next visual row"
            );
            assert_eq!(first_row[0].top_right.x, first.wrapped_lines[0].width);
            let rest =
                TextElement::<EditorMode>::layout_range_corners(&(boundary..first.len()), layout)
                    .unwrap();
            assert_eq!(rest.len(), first.wrapped_lines.len() - 1);
            assert_eq!(rest[0].top_left.y, layout.visible_top + layout.line_height);
            for (index, corners) in rest.iter().enumerate() {
                assert_eq!(
                    corners.top_right.x,
                    first.wrap_indent + first.wrapped_lines[index + 1].width
                );
                assert_eq!(
                    corners.bottom_left.y - corners.top_left.y,
                    layout.line_height
                );
            }
            let blank_offset = text.find("\n\n").unwrap() + 1;
            let blank = TextElement::<EditorMode>::layout_range_corners(
                &(blank_offset..blank_offset + 1),
                layout,
            )
            .unwrap();
            assert_eq!(blank.len(), 1);
            assert_eq!(
                blank[0].top_right.x - blank[0].top_left.x,
                layout.space_width
            );
            // A later-line decoration cannot paint the first row via saturating_sub.
            let last_offset = text.rfind("last").unwrap();
            let last =
                TextElement::<EditorMode>::layout_range_corners(&(last_offset..text.len()), layout)
                    .unwrap();
            assert_eq!(last.len(), 1);
            assert!(last[0].top_left.y > rest.last().unwrap().top_left.y);
        });
    }

    #[gpui::test]
    fn full_width_fill_reaches_the_right_edge_and_plain_fill_does_not(cx: &mut TestAppContext) {
        let text = "ab
cd
ef";
        let (editor, window) = decoration_editor(cx, text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            let bounds = state.input_bounds;
            let range = 0..5;
            let plain = TextElement::<EditorMode>::layout_match_range(range.clone(), layout, &bounds)
                .unwrap();
            let full = TextElement::<EditorMode>::layout_full_width_range(
                &range, layout, &bounds, bounds,
            )
            .unwrap();
            assert!(full.bounds.size.width > plain.bounds.size.width);
            assert!((full.bounds.right() - bounds.right()).abs() < px(0.5));
            assert_eq!(full.bounds.size.height, plain.bounds.size.height);
        });
    }

    #[gpui::test]
    fn geometric_decorations_include_crlf_boundaries(cx: &mut TestAppContext) {
        let text = "one\r\ntwo\r\nthree";
        let (editor, window) = decoration_editor(cx, text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                state.create_range_decorations_collection(
                    vec![
                        RangeDecoration::new(0..8),
                        RangeDecoration::new(3..5),
                        RangeDecoration::new(4..5),
                        RangeDecoration::new(5..8),
                        RangeDecoration::new(9..10),
                    ],
                    cx,
                );
            });
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            // Shaping retains '\r'; only '\n' needs an additional newline cell.
            assert_eq!(layout.lines[0].len(), "one\r".len());
            assert_eq!(layout.visible_line_byte_offsets, vec![0, 5, 10]);
            let spanning =
                TextElement::<EditorMode>::layout_range_corners(&(0..8), layout).unwrap();
            assert_eq!(spanning.len(), 2);
            for range in [3..5, 4..5, 9..10] {
                let corners =
                    TextElement::<EditorMode>::layout_range_corners(&range, layout).unwrap();
                assert_eq!(corners.len(), 1);
                assert!(corners[0].top_right.x > corners[0].top_left.x);
            }
            let (fills, frames) = TextElement::new(editor.clone()).layout_range_decorations(
                layout,
                &state.input_bounds,
                window,
                state.input_bounds,
                cx,
            );
            assert!(fills.is_empty());
            assert_eq!(frames.len(), 5);
        });
    }

    #[gpui::test]
    fn geometric_decorations_project_folds_without_changing_tracked_ranges(
        cx: &mut TestAppContext,
    ) {
        let text = "top\nhidden one\nhidden two\nend\nlast";
        let (editor, window) = decoration_editor(cx, text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let hidden = 4..text.find("end").unwrap();
            let collection = editor.update(cx, |state, cx| {
                state.apply_highlighter_fold_candidates(vec![FoldRange::new(0, 3)], cx);
                state.display_map.set_folded(0, true);
                state.create_range_decorations_collection(
                    vec![RangeDecoration::new(hidden.clone())],
                    cx,
                )
            });
            window.draw(cx).clear(cx);
            {
                let state = editor.read(cx);
                let layout = state.last_layout.as_ref().unwrap();
                assert_eq!(layout.visible_buffer_lines, vec![0, 3, 4]);
                assert!(TextElement::<EditorMode>::layout_range_corners(&hidden, layout).is_none());
                let (_, frames) = TextElement::new(editor.clone()).layout_range_decorations(
                    layout,
                    &state.input_bounds,
                    window,
                    state.input_bounds,
                    cx,
                );
                assert!(frames.is_empty());
                let spanning =
                    TextElement::<EditorMode>::layout_range_corners(&(0..text.len()), layout)
                        .unwrap();
                assert_eq!(spanning.len(), 3);
                assert_eq!(spanning[1].top_left.y, spanning[0].bottom_left.y);
            }
            assert_eq!(collection.get_ranges(cx), vec![hidden.clone()]);
            editor.update(cx, |state, cx| {
                state.display_map.set_folded(0, false);
                cx.notify();
            });
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            let revealed =
                TextElement::<EditorMode>::layout_range_corners(&hidden, layout).unwrap();
            assert_eq!(revealed.len(), 2);
            assert_eq!(collection.get_ranges(cx), vec![hidden]);
        });
    }

    #[gpui::test]
    fn geometric_decorations_track_edits_history_replacement_and_owner_lifetime(
        cx: &mut TestAppContext,
    ) {
        let (editor, window) = decoration_editor(cx, "abc def", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let (first, second) = editor.update(cx, |state, cx| {
                (
                    state.create_range_decorations_collection(vec![RangeDecoration::new(4..7)], cx),
                    state.create_range_decorations_collection(vec![RangeDecoration::new(0..3)], cx),
                )
            });
            editor.update(cx, |state, cx| {
                state.set_selected_range(0..0, cx);
                state.replace_text_in_range(None, "\n", window, cx);
            });
            assert_eq!(first.get_ranges(cx), vec![5..8]);
            editor.update(cx, |state, cx| state.undo(&Undo, window, cx));
            assert_eq!(first.get_ranges(cx), vec![4..7]);
            editor.update(cx, |state, cx| state.redo(&Redo, window, cx));
            assert_eq!(first.get_ranges(cx), vec![5..8]);
            first.clear(cx);
            assert_eq!(second.get_ranges(cx), vec![1..4]);
            first.append(vec![RangeDecoration::new(5..8)], cx);
            editor.update(cx, |state, cx| state.replace_all("formatted", window, cx));
            assert_eq!(first.get_ranges(cx), vec![0..9]);
            editor.update(cx, |state, cx| state.undo(&Undo, window, cx));
            // Annotations are transformed, not snapshotted in undo history.
            assert_eq!(first.get_ranges(cx), vec![0..8]);
            editor.update(cx, |state, cx| state.set_value("new", window, cx));
            assert_eq!(first.get_ranges(cx), vec![0..3]);
            let clone = first.clone();
            first.dispose(cx);
            clone.append(vec![RangeDecoration::new(0..1)], cx);
            assert!(clone.get_ranges(cx).is_empty());
            assert_eq!(second.get_ranges(cx), vec![0..3]);
            editor.update(cx, |state, cx| state.set_value("", window, cx));
            assert!(second.get_ranges(cx).is_empty());
            window.draw(cx).clear(cx);
        });
    }

    #[test]
    fn frame_outline_is_continuous_across_different_line_widths() {
        let corners = [
            Corners {
                top_left: point(px(2.), px(0.)),
                top_right: point(px(20.), px(0.)),
                bottom_left: point(px(2.), px(10.)),
                bottom_right: point(px(20.), px(10.)),
            },
            Corners {
                top_left: point(px(0.), px(10.)),
                top_right: point(px(12.), px(10.)),
                bottom_left: point(px(0.), px(20.)),
                bottom_right: point(px(12.), px(20.)),
            },
        ];

        assert_eq!(
            frame_outline_points(&corners),
            vec![
                point(px(2.), px(0.)),
                point(px(20.), px(0.)),
                point(px(20.), px(10.)),
                point(px(12.), px(10.)),
                point(px(12.), px(20.)),
                point(px(0.), px(20.)),
                point(px(0.), px(10.)),
                point(px(2.), px(10.)),
                point(px(2.), px(0.)),
            ]
        );
    }

    #[test]
    fn frame_outline_keeps_horizontal_space_between_the_stroke_and_text() {
        let corners = [Corners {
            top_left: point(px(2.), px(0.)),
            top_right: point(px(20.), px(0.)),
            bottom_left: point(px(2.), px(10.)),
            bottom_right: point(px(20.), px(10.)),
        }];

        assert_eq!(
            pad_frame_corners(&corners, px(1.)),
            vec![Corners {
                top_left: point(px(1.), px(0.)),
                top_right: point(px(21.), px(0.)),
                bottom_left: point(px(1.), px(10.)),
                bottom_right: point(px(21.), px(10.)),
            }]
        );

        let points = frame_outline_points(&corners);
        assert_eq!(points.first(), points.last());
    }

    #[test]
    fn frame_outline_stroke_is_aligned_to_physical_pixels_at_each_scale_factor() {
        let points = vec![point(px(0.2), px(1.8)), point(px(10.7), px(20.3))];

        for (scale_factor, expected_width, expected_points) in [
            (
                1.,
                px(1.),
                vec![point(px(0.5), px(1.5)), point(px(10.5), px(20.5))],
            ),
            (
                1.5,
                px(2. / 3.),
                vec![
                    point(px(1. / 3.), px(5. / 3.)),
                    point(px(11.), px(61. / 3.)),
                ],
            ),
            (
                2.,
                px(1.),
                vec![point(px(0.), px(2.)), point(px(10.5), px(20.5))],
            ),
        ] {
            let (width, snapped) = snap_frame_outline(&points, px(1.), scale_factor);
            assert_eq!(width, expected_width);
            assert_eq!(snapped, expected_points);
        }
    }

    #[test]
    fn frame_outline_keeps_its_vertical_edges_inside_the_content_mask() {
        let points = vec![
            point(px(9.5), px(2.5)),
            point(px(20.5), px(2.5)),
            point(px(20.5), px(10.5)),
            point(px(9.5), px(10.5)),
            point(px(9.5), px(2.5)),
        ];
        let mask = Bounds::new(point(px(10.), px(0.)), size(px(10.), px(20.)));

        assert_eq!(
            clamp_frame_to_content_mask(points, px(1.), mask),
            vec![
                point(px(10.5), px(2.5)),
                point(px(19.5), px(2.5)),
                point(px(19.5), px(10.5)),
                point(px(10.5), px(10.5)),
                point(px(10.5), px(2.5)),
            ]
        );
    }

    #[test]
    fn test_plain_text_decorations_include_unstyled_gaps() {
        let decoration = HighlightStyle {
            background_color: Some(gpui::red()),
            ..Default::default()
        };
        let styles = compose_decorations(Vec::new(), [(2..5, decoration)], 0..10).unwrap();

        assert_eq!(
            styles
                .iter()
                .map(|(range, _)| range.clone())
                .collect::<Vec<_>>(),
            vec![0..2, 2..5, 5..10]
        );
        assert_eq!(styles[0].1, HighlightStyle::default());
        assert_eq!(styles[1].1.background_color, Some(gpui::red()));
        assert_eq!(styles[2].1, HighlightStyle::default());
    }

    #[test]
    fn test_first_decoration_collection_has_precedence() {
        let first = [TextDecoration::new(
            0..4,
            HighlightStyle {
                background_color: Some(gpui::red()),
                ..Default::default()
            },
        )];
        let second = [TextDecoration::new(
            0..4,
            HighlightStyle {
                background_color: Some(gpui::blue()),
                ..Default::default()
            },
        )];

        let styles =
            compose_decoration_collections(Vec::new(), [&first[..], &second[..]], 0..4).unwrap();

        assert_eq!(styles.len(), 1);
        assert_eq!(styles[0].1.background_color, Some(gpui::red()));
    }

    #[test]
    fn test_decorations_override_syntax_highlights() {
        let syntax = vec![(
            0..8,
            HighlightStyle {
                color: Some(gpui::blue()),
                ..Default::default()
            },
        )];
        let decoration = HighlightStyle {
            color: Some(gpui::red()),
            font_style: Some(gpui::FontStyle::Italic),
            ..Default::default()
        };

        let styles = compose_decorations(syntax, [(2..6, decoration)], 0..8).unwrap();

        assert_eq!(styles[1].0, 2..6);
        assert_eq!(styles[1].1.color, Some(gpui::red()));
        assert_eq!(styles[1].1.font_style, Some(gpui::FontStyle::Italic));
    }

    #[test]
    fn test_editor_scrollbar_layout_uses_current_scroll_size() {
        let input_bounds = Bounds::new(point(px(10.), px(20.)), size(px(300.), px(80.)));
        let paddings = Edges {
            top: px(2.),
            right: px(3.),
            bottom: px(5.),
            left: px(7.),
        };

        let layout =
            EditorScrollbarLayout::new(input_bounds, px(40.), size(px(1000.), px(200.)), paddings);

        assert_eq!(
            layout.bounds,
            Bounds::new(point(px(52.), px(18.)), size(px(261.), px(87.)))
        );
        assert_eq!(layout.scroll_size, size(px(971.), px(200.)));

        let layout_without_gutter =
            EditorScrollbarLayout::new(input_bounds, px(0.), size(px(500.), px(120.)), paddings);

        assert_eq!(
            layout_without_gutter.bounds,
            Bounds::new(point(px(10.), px(18.)), size(px(303.), px(87.)))
        );
        assert_eq!(layout_without_gutter.scroll_size, size(px(513.), px(120.)));
    }

    #[test]
    fn test_editor_gutter_covers_the_complete_fixed_column() {
        let input_bounds = Bounds::new(point(px(10.), px(20.)), size(px(300.), px(80.)));

        assert_eq!(
            editor_gutter_bounds(
                input_bounds,
                px(48.),
                px(16.),
                Edges {
                    top: px(2.),
                    right: px(3.),
                    bottom: px(5.),
                    left: px(7.),
                },
            ),
            Bounds::new(point(px(3.), px(18.)), size(px(55.), px(103.)))
        );
    }

    #[test]
    fn test_vertical_scroll_offset_is_clamped_to_current_viewport() {
        assert_eq!(
            clamp_vertical_scroll_offset(px(-260.), px(340.), px(160.)),
            px(-180.)
        );
        assert_eq!(
            clamp_vertical_scroll_offset(px(-40.), px(340.), px(160.)),
            px(-40.)
        );
        assert_eq!(
            clamp_vertical_scroll_offset(px(20.), px(340.), px(160.)),
            px(0.)
        );
        assert_eq!(
            clamp_vertical_scroll_offset(px(-40.), px(100.), px(160.)),
            px(0.)
        );
    }

    #[test]
    fn test_runs_for_range() {
        let run = TextRun {
            len: 0,
            font: gpui::font(".SystemUIFont"),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };

        // use hello this-is-test
        let runs = vec![
            // use
            TextRun {
                len: 3,
                ..run.clone()
            },
            // \s
            TextRun {
                len: 1,
                ..run.clone()
            },
            // hello
            TextRun {
                len: 5,
                ..run.clone()
            },
            // \s
            TextRun {
                len: 1,
                ..run.clone()
            },
            // this-is-test
            TextRun {
                len: 12,
                ..run.clone()
            },
        ];

        #[track_caller]
        fn assert_runs(actual: Vec<TextRun>, expected: &[usize]) {
            let left = actual.iter().map(|run| run.len).collect::<Vec<_>>();
            assert_eq!(left, expected);
        }

        assert_runs(runs_for_range(&runs, 0, &(0..0)), &[]);
        assert_runs(runs_for_range(&runs, 0, &(0..100)), &[3, 1, 5, 1, 12]);

        assert_runs(runs_for_range(&runs, 0, &(0..6)), &[3, 1, 2]);
        assert_runs(runs_for_range(&runs, 0, &(1..6)), &[2, 1, 2]);
        assert_runs(runs_for_range(&runs, 0, &(3..10)), &[1, 5, 1]);
        assert_runs(runs_for_range(&runs, 0, &(5..8)), &[3]);
        assert_runs(runs_for_range(&runs, 3, &(0..3)), &[1, 2]);
        assert_runs(runs_for_range(&runs, 3, &(2..10)), &[4, 1, 3]);
        assert_runs(runs_for_range(&runs, 9, &(0..8)), &[1, 7]);
    }

    #[test]
    fn test_split_runs_preserve_ime_underline_across_highlight_boundaries() {
        let underline = UnderlineStyle {
            thickness: px(1.),
            color: Some(gpui::black()),
            wavy: false,
        };

        let runs = [0..4, 4..10]
            .into_iter()
            .flat_map(|range| {
                split_run_for_ime_underline(
                    TextStyle::default().to_run(range.len()),
                    range,
                    Some(2..7),
                    Some(underline),
                )
            })
            .collect::<Vec<_>>();

        assert_eq!(
            runs.iter()
                .map(|run| (run.len, run.underline.is_some()))
                .collect::<Vec<_>>(),
            vec![(2, false), (2, true), (3, true), (3, false)]
        );
    }

    #[test]
    fn test_split_run_applies_ime_underline_without_highlighting() {
        let underline = UnderlineStyle {
            thickness: px(1.),
            color: Some(gpui::black()),
            wavy: false,
        };

        let runs = split_run_for_ime_underline(
            TextStyle::default().to_run(10),
            0..10,
            Some(2..7),
            Some(underline),
        );

        assert_eq!(
            runs.iter()
                .map(|run| (run.len, run.underline.is_some()))
                .collect::<Vec<_>>(),
            vec![(2, false), (5, true), (3, false)]
        );
        assert!(
            split_run_for_ime_underline(TextStyle::default().to_run(0), 0..0, None, None)
                .is_empty()
        );
    }

    #[test]
    fn test_masked_ime_underline_splits_on_mask_char_boundaries() {
        let underline = UnderlineStyle {
            thickness: px(1.),
            color: Some(gpui::black()),
            wavy: false,
        };
        let text = Rope::from("abcdef");
        let mask_len = MASK_CHAR.len_utf8();

        assert_eq!(
            ime_marked_display_range(&text, Some(4..6), false),
            Some(4..6)
        );
        assert_eq!(ime_marked_display_range(&text, None, true), None);
        assert_eq!(
            ime_marked_display_range(&text, Some(4..6), true),
            Some(4 * mask_len..6 * mask_len)
        );

        let display_text = MASK_CHAR.to_string().repeat(text.chars().count());
        let runs = split_run_for_ime_underline(
            TextStyle::default().to_run(display_text.len()),
            0..display_text.len(),
            ime_marked_display_range(&text, Some(4..6), true),
            Some(underline),
        );

        let mut offset = 0;
        for run in &runs {
            assert!(display_text.is_char_boundary(offset));
            offset += run.len;
        }
        assert_eq!(offset, display_text.len());
    }

    #[test]
    fn test_placeholder_line_runs() {
        let run = TextRun {
            len: 0,
            font: gpui::font(".SystemUIFont"),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };

        let runs = vec![
            TextRun {
                len: 2,
                ..run.clone()
            },
            TextRun {
                len: 2,
                ..run.clone()
            },
            TextRun { len: 1, ..run },
        ];

        let placeholder_runs = placeholder_line_runs("ab\n\nc", &runs);

        let lines = placeholder_runs
            .iter()
            .map(|(line, _)| *line)
            .collect::<Vec<_>>();
        assert_eq!(lines, vec!["ab", "", "c"]);

        let run_lengths = placeholder_runs
            .iter()
            .map(|(_, line_runs)| line_runs.iter().map(|run| run.len).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        assert_eq!(run_lengths, vec![vec![2], vec![], vec![1]]);
    }

    #[test]
    fn test_align_runs_to_char_boundaries() {
        let run = TextRun {
            len: 0,
            font: gpui::font(".SystemUIFont"),
            color: gpui::blue(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = |lens: &[usize]| {
            lens.iter()
                .map(|&len| TextRun { len, ..run.clone() })
                .collect::<Vec<_>>()
        };
        let lens = |runs: &[TextRun]| runs.iter().map(|run| run.len).collect::<Vec<_>>();

        // "你好，世界" is 15 bytes; boundaries at 0, 3, 6, 9, 12, 15.
        let text = "你好，世界";

        // Aligned runs pass through untouched.
        assert_eq!(align_runs_to_char_boundaries(text, &runs(&[3, 12])), None);

        // A mid-char boundary (4) snaps up to the next boundary (6).
        let aligned = align_runs_to_char_boundaries(text, &runs(&[4, 11])).unwrap();
        assert_eq!(lens(&aligned), vec![6, 9]);

        // Several boundaries inside the same char collapse into one run.
        let aligned = align_runs_to_char_boundaries(text, &runs(&[1, 1, 13])).unwrap();
        assert_eq!(lens(&aligned), vec![3, 12]);

        // Overshooting runs are capped at the text length.
        let aligned = align_runs_to_char_boundaries(text, &runs(&[3, 20])).unwrap();
        assert_eq!(lens(&aligned), vec![3, 12]);

        // Undershooting runs keep the shortfall (the tail is left unshaped,
        // matching `runs_for_range` clipping).
        assert_eq!(align_runs_to_char_boundaries(text, &runs(&[3, 3])), None);
    }

    #[test]
    fn test_clip_styles_to_ranges() {
        let style = HighlightStyle::default();
        let styles = vec![(0..4, style), (4..10, style), (12..20, style)];

        // Ranges with a gap (a folded region) drop the gap coverage and split
        // styles that span a range edge.
        let clipped = clip_styles_to_ranges(styles.clone(), &[2..6, 14..18]);
        assert_eq!(
            clipped
                .iter()
                .map(|(range, _)| range.clone())
                .collect::<Vec<_>>(),
            vec![2..4, 4..6, 14..18]
        );

        // Styles fully inside the ranges are unchanged.
        let clipped = clip_styles_to_ranges(styles.clone(), &[0..20]);
        assert_eq!(
            clipped
                .iter()
                .map(|(range, _)| range.clone())
                .collect::<Vec<_>>(),
            vec![0..4, 4..10, 12..20]
        );

        // A single style spanning several ranges splits into one piece per range.
        let clipped = clip_styles_to_ranges(vec![(0..30, style)], &[5..10, 20..25]);
        assert_eq!(
            clipped
                .iter()
                .map(|(range, _)| range.clone())
                .collect::<Vec<_>>(),
            vec![5..10, 20..25]
        );

        assert!(clip_styles_to_ranges(styles, &[]).is_empty());
    }

    #[test]
    fn test_split_runs_by_bg_segments() {
        let run = TextRun {
            len: 0,
            font: gpui::font(".SystemUIFont"),
            color: gpui::blue(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };

        let runs = vec![
            TextRun {
                len: 5,
                ..run.clone()
            },
            TextRun {
                len: 7,
                ..run.clone()
            },
            TextRun {
                len: 24,
                ..run.clone()
            },
        ];

        let bg_segments = vec![(8..12, gpui::red()), (12..18, gpui::blue())];
        let result = split_runs_by_bg_segments(5, &runs, &bg_segments);
        assert_eq!(
            result.iter().map(|run| run.len).collect::<Vec<_>>(),
            vec![3, 2, 2, 5, 1, 23]
        );
        assert_eq!(result[0].color, gpui::blue());
        assert_eq!(result[1].color, gpui::black());
        assert_eq!(result[2].color, gpui::black());
        assert_eq!(result[3].color, gpui::black());
        assert_eq!(result[4].color, gpui::black());
        assert_eq!(result[5].color, gpui::blue());
    }

    #[test]
    fn test_empty_bottom_height_outside_code_editor() {
        // Single-line / plain-text / auto-grow modes never reserve empty
        // bottom space, regardless of any override.
        for override_rows in [None, Some(0), Some(3), Some(99)] {
            assert_eq!(
                empty_bottom_height(false, override_rows, px(800.), px(20.)),
                px(0.),
            );
        }
    }

    #[test]
    fn test_empty_bottom_height_code_editor_default() {
        // `None`: roughly half the viewport, floored at
        // `BOTTOM_MARGIN_ROWS * line_height` so the empty area never
        // collapses to "less than a few lines" on tiny viewports.
        let line_height = px(20.);

        // Viewport much taller than the floor → half-viewport wins.
        assert_eq!(
            empty_bottom_height(true, None, px(800.), line_height),
            px(400.),
        );

        // Viewport shorter than 2 × floor → floor wins.
        let floor = BOTTOM_MARGIN_ROWS * line_height;
        assert_eq!(empty_bottom_height(true, None, px(40.), line_height), floor);
    }

    #[test]
    fn test_empty_bottom_height_explicit_row_count() {
        // `Some(n)`: exactly `n` line-heights. Caller fully controls
        // the trailing empty space; viewport size doesn't amplify it.
        let line_height = px(20.);

        for rows in [0_usize, 1, 3, 8, 64] {
            let expected = rows as f32 * line_height;
            assert_eq!(
                empty_bottom_height(true, Some(rows), px(800.), line_height),
                expected,
            );
            // Tiny viewport: still exactly `n × line_height`, no floor
            // applied when caller supplied an explicit count.
            assert_eq!(
                empty_bottom_height(true, Some(rows), px(20.), line_height),
                expected,
            );
        }
    }

    #[test]
    fn test_cursor_surrounding_padding_auto_grow() {
        // Auto-grow inputs always pad by one line, regardless of any
        // override or visible-lines count.
        let line_height = px(20.);
        for override_lines in [None, Some(0), Some(3), Some(99)] {
            for visible_lines in [0_usize, 1, 8, 64] {
                assert_eq!(
                    cursor_surrounding_padding(true, override_lines, visible_lines, line_height,),
                    line_height,
                );
            }
        }
    }

    #[test]
    fn test_cursor_surrounding_padding_default() {
        // `None`: historical heuristic — `BOTTOM_MARGIN_ROWS` for normal
        // viewports, falls back to one line on small viewports (less
        // than `BOTTOM_MARGIN_ROWS × 8` rows tall).
        let line_height = px(20.);

        // Small viewport → 1-line fallback.
        let small = BOTTOM_MARGIN_ROWS * 8 - 1;
        assert_eq!(
            cursor_surrounding_padding(false, None, small, line_height),
            line_height,
        );

        // Boundary at `BOTTOM_MARGIN_ROWS × 8` flips to the full margin.
        let boundary = BOTTOM_MARGIN_ROWS * 8;
        assert_eq!(
            cursor_surrounding_padding(false, None, boundary, line_height),
            BOTTOM_MARGIN_ROWS * line_height,
        );

        // Comfortably-large viewport.
        assert_eq!(
            cursor_surrounding_padding(false, None, 100, line_height),
            BOTTOM_MARGIN_ROWS * line_height,
        );
    }

    #[test]
    fn test_cursor_surrounding_padding_explicit() {
        // `Some(n)`: exactly `n × line_height` when the viewport has
        // room for it; saturated against half the viewport when it
        // doesn't.
        let line_height = px(20.);

        for lines in [0_usize, 1, 2, 5, 50] {
            let raw = lines as f32 * line_height;
            for visible_lines in [0_usize, 1, 8, 100] {
                let viewport_half = (visible_lines as f32 * line_height).half();
                assert_eq!(
                    cursor_surrounding_padding(false, Some(lines), visible_lines, line_height,),
                    raw.min(viewport_half),
                );
            }
        }
    }

    #[test]
    fn test_cursor_surrounding_padding_saturates_against_viewport() {
        // An aggressive override on a small viewport must not produce a
        // padding larger than half the visible region — otherwise the
        // bottom-edge auto-scroll-into-view threshold sinks below the
        // top-edge threshold and the per-frame scroll adjustment loses
        // a stable fixed point.
        let line_height = px(20.);

        // Override much larger than viewport → clamped to half.
        let visible_lines = 10;
        let viewport_half = (visible_lines as f32 * line_height).half();
        assert_eq!(
            cursor_surrounding_padding(false, Some(50), visible_lines, line_height),
            viewport_half,
        );

        // Override that fits → returned unchanged.
        let visible_lines = 40;
        assert_eq!(
            cursor_surrounding_padding(false, Some(3), visible_lines, line_height),
            3.0 * line_height,
        );

        // Default heuristic still saturates if BOTTOM_MARGIN_ROWS would
        // exceed the half-viewport bound (only possible at extreme
        // sizes — kept for defensive completeness).
        let visible_lines = BOTTOM_MARGIN_ROWS * 8;
        let half = (visible_lines as f32 * line_height).half();
        let raw = BOTTOM_MARGIN_ROWS * line_height;
        assert_eq!(
            cursor_surrounding_padding(false, None, visible_lines, line_height),
            raw.min(half),
        );
    }
}
