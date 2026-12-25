// lumiStudio: 새 파일 (2026-10-31) — 편집기 미니맵(문서 전체의 축소 개요, VS Code 식, 옵트인)
// lumiStudio: 수정함 (2026-11-07) — 닫기 단추(옵트인, minimap_close.rs): 띠 오른쪽 위에 그리고, 그 위 누르기는 미니맵 이동으로 처리하지 않음
// lumiStudio: 수정함 (2026-11-06) — `minimap_geometry` 공개(crate): 영역 판정의 「여기로 이동」(region_hit.rs)
// lumiStudio: 수정함 (2026-11-04, MDStudio 9차 H) — 줄마다 다른 높이(row_heights.rs): 미니맵 행 자리·높이·진단 표식을 세로 위치 표로
//! Minimap: a scaled-down overview of the whole document beside the editor.
//!
//! Off by default; [`InputBaseState::set_minimap`] turns it on for a code
//! editor. While on, the editor reserves a column on its right: the minimap
//! band, then the vertical scrollbar at the far right edge (the same place it
//! has with the minimap off). Nothing else changes the editor's width: hover
//! cards and completion menus float above it.
//!
//! Drawing: one row per visual row (display rows plus code-lens rows), each
//! line drawn as colored blocks for its non-blank runs, colored by the syntax
//! highlighter. A row is `row_h` tall (2 px at a 13 px editor font) and a
//! column `row_h / 2` wide. Only the rows the band shows are drawn, and a
//! line's blocks are computed once per document revision (and highlight
//! theme, tab size, width), then reused while scrolling.
//!
//! Long documents: when all rows do not fit, the minimap scrolls with the
//! editor, proportionally (VS Code's way): the top of the document at the top,
//! the end at the end. Scaling the whole document into the band instead would
//! make rows thinner than a pixel past a few hundred lines and the overview
//! would turn into noise.
//!
//! Mouse: a press moves the view so that row sits in the middle and grabs the
//! slider; dragging the slider scrolls; the wheel scrolls the editor (the
//! band is inside the editor's own wheel area).

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use gpui::{
    App, Bounds, ContentMask, CursorStyle, Element, ElementId, Entity, GlobalElementId, Hitbox,
    HitboxBehavior, Hsla, IntoElement, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Position, Style, Window, fill, point, px, relative, size,
};
use unicode_width::UnicodeWidthChar as _;

use super::{InputBaseState, InputModeKind, RopeExt as _};

// lumiStudio: 미니맵 닫기 단추 (새 파일)
#[path = "minimap_close.rs"]
mod close;
pub use close::{MinimapCloseHandler, MinimapCloseTooltip};

/// Minimap width in space widths of the editor font (13 px font → about 94 px, UI × 7).
pub(crate) const MINIMAP_COLUMNS_IN_SPACES: f32 = 12.0;
/// The width of a space before the first layout (a 13 px monospace font).
const DEFAULT_SPACE_WIDTH: Pixels = px(7.8);
/// Height of a drawn glyph row as a share of the minimap row (the rest is the gap between rows).
const MINIMAP_INK_HEIGHT: f32 = 0.55;
/// Fill opacity of the glyph blocks.
const MINIMAP_INK_OPACITY: f32 = 0.7;
/// Cached lines before the cache is dropped and rebuilt (bounds memory on huge files).
const CACHE_LIMIT: usize = 50_000;

/// A run of non-blank characters in one color, in minimap columns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MiniBlock {
    pub(crate) start: u16,
    pub(crate) end: u16,
    pub(crate) color: Hsla,
}

#[derive(Clone, Debug, PartialEq)]
struct CacheKey {
    revision: u64,
    resolver: usize,
    foreground: Hsla,
    tab: usize,
    columns: usize,
}

#[derive(Default)]
struct BlockCache {
    key: Option<CacheKey>,
    lines: HashMap<usize, Rc<[MiniBlock]>>,
}

/// What the last painted frame measured (tests and diagnostics).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MinimapStats {
    /// The band (window coordinates).
    pub band: Bounds<Pixels>,
    /// The visible-area slider (window coordinates).
    pub slider: Bounds<Pixels>,
    /// Height of one minimap row.
    pub row_height: Pixels,
    /// First visual row the band shows.
    pub first_row: usize,
    /// Rows drawn in the last frame.
    pub rows_painted: usize,
    /// Blocks drawn in the last frame.
    pub blocks_painted: usize,
    /// Lines whose blocks were computed (not taken from the cache) since the
    /// minimap was turned on, counting the last frame.
    pub lines_computed: usize,
    /// lumiStudio: the close button (window coordinates), when the app set a close handler (`minimap_close.rs`).
    pub close_button: Option<Bounds<Pixels>>,
}

/// Minimap state held by [`InputBaseState`].
#[derive(Default)]
pub(crate) struct Minimap {
    enabled: bool,
    /// Width of a space in the editor font, from the last layout.
    space_width: Cell<Option<Pixels>>,
    cache: RefCell<BlockCache>,
    /// While the slider is dragged: where in the slider it was grabbed.
    drag: Cell<Option<Pixels>>,
    stats: Cell<Option<MinimapStats>>,
    computed_total: Cell<usize>,
    /// The editor font's space width changed: paint one more frame.
    refresh: Cell<bool>,
    /// lumiStudio: the close button (opt-in, `minimap_close.rs`).
    close: close::MinimapClose,
}

impl Minimap {
    /// Drop the cached blocks (a background parse changed the colors without an edit).
    pub(crate) fn forget_blocks(&self) {
        let mut cache = self.cache.borrow_mut();
        cache.lines.clear();
        cache.key = None;
    }
}

/// Geometry of one frame; all the scroll ↔ minimap mapping lives here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MinimapGeometry {
    /// The band, window coordinates.
    pub(crate) band: Bounds<Pixels>,
    pub(crate) row_h: Pixels,
    pub(crate) col_w: Pixels,
    /// Editor line height (each visual row of content is this tall).
    pub(crate) line_h: Pixels,
    pub(crate) total_rows: usize,
    /// lumiStudio 9차 H: 미니맵 전체 높이(줄 높이 단위) — 줄마다 다른 높이(row_heights.rs)가 없으면 `total_rows`.
    pub(crate) total_units: f32,
    /// Height of the editor viewport (the text area).
    pub(crate) viewport_h: Pixels,
    /// Height of the scrollable content.
    pub(crate) content_h: Pixels,
    /// How far the editor is scrolled down (≥ 0).
    pub(crate) scroll_top: Pixels,
}

impl MinimapGeometry {
    pub(crate) fn max_scroll(&self) -> Pixels {
        (self.content_h - self.viewport_h).max(px(0.))
    }

    fn minimap_h(&self) -> Pixels {
        self.row_h * self.total_units
    }

    /// Per pixel of editor scroll, how far the minimap itself scrolls.
    fn minimap_rate(&self) -> f32 {
        let over = self.minimap_h() - self.band.size.height;
        let max = self.max_scroll();
        if over <= px(0.) || max <= px(0.) { 0. } else { over / max }
    }

    /// How far the minimap content is scrolled up inside the band (≥ 0).
    pub(crate) fn minimap_scroll(&self) -> Pixels {
        self.scroll_top.clamp(px(0.), self.max_scroll()) * self.minimap_rate()
    }

    /// First visual row with any part inside the band, and how many rows reach it.
    pub(crate) fn row_window(&self) -> (usize, usize) {
        if self.row_h <= px(0.) {
            return (0, 0);
        }
        let first = (self.minimap_scroll() / self.row_h).floor().max(0.) as usize;
        let count = (self.band.size.height / self.row_h).ceil() as usize + 1;
        let first = first.min(self.total_rows);
        (first, count.min(self.total_rows - first))
    }

    /// Top of a visual row (window coordinates).
    pub(crate) fn row_y(&self, row: usize) -> Pixels {
        self.row_y_units(row as f32)
    }

    /// lumiStudio 9차 H: 세로 위치(줄 높이 단위, row_heights.rs `y_units_for_display_row`)의 미니맵 y(창 좌표).
    pub(crate) fn row_y_units(&self, units: f32) -> Pixels {
        self.band.top() + self.row_h * units - self.minimap_scroll()
    }

    /// lumiStudio 9차 H: 띠에 보이는 세로 범위(줄 높이 단위).
    pub(crate) fn unit_window(&self) -> (f32, f32) {
        if self.row_h <= px(0.) {
            return (0., 0.);
        }
        let first = (self.minimap_scroll() / self.row_h).max(0.);
        (first, first + self.band.size.height / self.row_h + 1.)
    }

    /// Slider top as the slider would sit for `scroll_top`, relative to the band top.
    fn slider_rel(&self, scroll_top: Pixels) -> Pixels {
        let s = scroll_top.clamp(px(0.), self.max_scroll());
        s * (self.row_h / self.line_h) - s * self.minimap_rate()
    }

    /// The visible-area slider (window coordinates).
    pub(crate) fn slider(&self) -> Bounds<Pixels> {
        let h = (self.viewport_h * (self.row_h / self.line_h)).max(self.row_h * 2.).min(self.band.size.height);
        let top = self.band.top() + self.slider_rel(self.scroll_top);
        Bounds::new(point(self.band.left(), top), size(self.band.size.width, h))
    }

    /// Editor scroll that puts the slider top at `rel` (relative to the band top).
    pub(crate) fn scroll_for_slider(&self, rel: Pixels) -> Pixels {
        let max = self.max_scroll();
        if max <= px(0.) {
            return px(0.);
        }
        let k = self.slider_rel(max) / max;
        let scroll = if k > 1e-4 {
            rel / k
        } else {
            // the slider barely moves (a very tall viewport): map the band height instead
            let room = (self.band.size.height - self.slider().size.height).max(px(1.));
            max * (rel / room)
        };
        scroll.clamp(px(0.), max)
    }

    /// Editor scroll that centers the row under window y `y`.
    pub(crate) fn scroll_to_center(&self, y: Pixels) -> Pixels {
        let row = (y - self.band.top() + self.minimap_scroll()) / self.row_h;
        let row = row.clamp(0., self.total_units);
        (self.line_h * row - self.viewport_h / 2.).clamp(px(0.), self.max_scroll())
    }
}

/// Minimap width and row height for a space width (the editor font).
pub(crate) fn minimap_metrics(space_width: Pixels) -> (Pixels, Pixels) {
    let width = (space_width * MINIMAP_COLUMNS_IN_SPACES).round();
    let row_h = (space_width / 4.).round().max(px(2.));
    (width, row_h)
}

/// Blocks for one line: non-blank runs, colored by `color_at(byte offset in line)`.
/// `columns` is how many minimap columns there are; `tab` the tab width.
pub(crate) fn line_blocks(
    line: &str,
    columns: usize,
    tab: usize,
    mut color_at: impl FnMut(usize) -> Hsla,
) -> Vec<MiniBlock> {
    let mut out: Vec<MiniBlock> = Vec::new();
    let mut col = 0usize;
    let tab = tab.max(1);
    for (byte, ch) in line.char_indices() {
        if col >= columns {
            break;
        }
        let width = match ch {
            '\t' => tab - col % tab,
            '\n' | '\r' => break,
            c => c.width().unwrap_or(0),
        };
        if width == 0 {
            continue;
        }
        if !ch.is_whitespace() {
            let color = color_at(byte);
            let end = (col + width).min(columns);
            match out.last_mut() {
                Some(last) if last.end as usize == col && last.color == color => last.end = end as u16,
                _ => out.push(MiniBlock { start: col as u16, end: end as u16, color }),
            }
        }
        col += width;
    }
    out
}

impl<M: InputModeKind> InputBaseState<M> {
    /// lumiStudio: show the minimap (code editors only, off by default). See `minimap.rs`.
    pub fn set_minimap(&mut self, on: bool, cx: &mut gpui::Context<Self>) {
        if self.minimap.enabled != on {
            self.minimap.enabled = on;
            self.minimap.drag.set(None);
            self.minimap.stats.set(None);
            self.minimap.computed_total.set(0);
            cx.notify();
        }
    }

    /// Whether the minimap is turned on.
    pub fn minimap(&self) -> bool {
        self.minimap.enabled
    }

    /// What the last painted minimap frame measured. `None` while the minimap
    /// is off or before it has painted.
    pub fn minimap_stats(&self) -> Option<MinimapStats> {
        self.minimap_shown().then(|| self.minimap.stats.get()).flatten()
    }

    pub(crate) fn minimap_shown(&self) -> bool {
        self.minimap.enabled && M::CODE_EDITOR && M::MULTI_LINE
    }

    fn minimap_space_width(&self) -> Pixels {
        self.minimap.space_width.get().unwrap_or(DEFAULT_SPACE_WIDTH)
    }

    /// Width the minimap takes off the right of the text area (band + the
    /// scrollbar column), zero while off.
    pub(crate) fn minimap_reserved_width(&self) -> Pixels {
        if !self.minimap_shown() {
            return px(0.);
        }
        minimap_metrics(self.minimap_space_width()).0 + crate::Scrollbar::width()
    }

    /// Blocks of `line`, from the cache when the document and colors are unchanged.
    fn minimap_line_blocks(&self, line: usize, columns: usize, computed: &mut usize) -> Rc<[MiniBlock]> {
        let key = CacheKey {
            revision: self.document_revision,
            resolver: std::sync::Arc::as_ptr(&self.editor_style.highlight_styles) as *const () as usize,
            foreground: self.editor_style.foreground,
            tab: self.mode.tab_size().tab_size,
            columns,
        };
        let mut cache = self.minimap.cache.borrow_mut();
        if cache.key.as_ref() != Some(&key) || cache.lines.len() > CACHE_LIMIT {
            cache.lines.clear();
            cache.key = Some(key.clone());
        }
        if let Some(blocks) = cache.lines.get(&line) {
            return blocks.clone();
        }
        *computed += 1;
        let blocks: Rc<[MiniBlock]> = self.compute_line_blocks(line, columns, key.tab).into();
        cache.lines.insert(line, blocks.clone());
        blocks
    }

    fn compute_line_blocks(&self, line: usize, columns: usize, tab: usize) -> Vec<MiniBlock> {
        if line >= self.text.lines_len() {
            return Vec::new();
        }
        let start = self.text.line_start_offset(line);
        // Only the head of the line that fits the band (a line can be megabytes long).
        let mut head = String::new();
        let mut col = 0usize;
        for ch in self.text.slice_line(line).chars() {
            if col >= columns || ch == '\n' {
                break;
            }
            col += if ch == '\t' { tab.max(1) } else { ch.width().unwrap_or(0) };
            head.push(ch);
        }
        if head.trim().is_empty() {
            return Vec::new();
        }
        let fg = self.editor_style.foreground;
        let runs = self
            .mode
            .highlighter()
            .and_then(|cell| {
                let h = cell.try_borrow().ok()?;
                let h = h.as_ref()?;
                Some(h.styles(&(start..start + head.len()), self.editor_style.highlight_styles.as_ref()))
            })
            .unwrap_or_default();
        let mut i = 0usize;
        line_blocks(&head, columns, tab, |byte| {
            let at = start + byte;
            while i < runs.len() && runs[i].0.end <= at {
                i += 1;
            }
            runs.get(i).filter(|r| r.0.start <= at).and_then(|r| r.1.color).unwrap_or(fg)
        })
    }

    pub(crate) fn minimap_geometry(&self, scroll_top: Pixels) -> Option<MinimapGeometry> {
        let layout = self.last_layout.as_ref()?;
        let space = layout.space_width;
        if space > px(0.) {
            // The font (size) changed since the band was sized: the text area was laid out with the old width and the
            // rows with the old height, so draw once more with the new metrics (otherwise the first picture stays wrong
            // until the next event).
            if self.minimap.space_width.get().is_some_and(|old| (old - space).abs() > px(0.01)) {
                self.minimap.refresh.set(true);
            }
            self.minimap.space_width.set(Some(space));
        }
        let (width, row_h) = minimap_metrics(self.minimap_space_width());
        let pad = self.editor_paddings;
        let input = self.input_bounds;
        // The band ends where the scrollbar column starts; the scrollbar keeps the far right edge.
        let right = input.right() + pad.right + self.minimap_reserved_width() - crate::Scrollbar::width();
        let band = Bounds::new(
            point(right - width, input.top() - pad.top),
            size(width, input.size.height + pad.top + pad.bottom),
        );
        let total_rows = self.display_map.display_row_count() + self.display_map.code_lens_row_count();
        // lumiStudio 9차 H: 줄마다 다른 높이면 마지막 행 아래끝까지의 세로 위치(줄 높이 단위)
        let dm = &self.display_map;
        let total_units = if dm.has_fractional_rows() {
            let last = dm.display_row_count().saturating_sub(1);
            dm.y_units_for_display_row(last) + dm.row_height_units(last)
        } else {
            total_rows as f32
        };
        Some(MinimapGeometry {
            band,
            row_h,
            col_w: row_h / 2.,
            line_h: layout.line_height,
            total_rows,
            total_units,
            viewport_h: input.size.height,
            content_h: self.scroll_size.height,
            scroll_top,
        })
    }

    fn minimap_scroll_to(&mut self, top: Pixels, cx: &mut gpui::Context<Self>) {
        let x = self.scroll_handle.offset().x;
        self.update_scroll_offset(Some(point(x, -top)), cx);
    }
}

/// The minimap element. Added to the editor next to the scrollbar while the minimap is on.
pub(crate) struct EditorMinimap<M: InputModeKind> {
    state: Entity<InputBaseState<M>>,
}

impl<M: InputModeKind> EditorMinimap<M> {
    pub(crate) fn new(state: Entity<InputBaseState<M>>) -> Self {
        Self { state }
    }
}

impl<M: InputModeKind> IntoElement for EditorMinimap<M> {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

pub(crate) struct MinimapFrame {
    geom: MinimapGeometry,
    hitbox: Hitbox,
    /// lumiStudio: the close button element and where it sits (`minimap_close.rs`), painted over the band.
    close: Option<(gpui::AnyElement, Bounds<Pixels>)>,
    /// Whether the band was hovered when this frame was laid out (the button's look).
    band_hovered: bool,
    /// The reserved column right of the text (band + scrollbar column).
    column: Bounds<Pixels>,
}

impl<M: InputModeKind> Element for EditorMinimap<M> {
    type RequestLayoutState = ();
    type PrepaintState = Option<MinimapFrame>;

    fn id(&self) -> Option<ElementId> {
        Some("editor-minimap".into())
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
        if !state.minimap_shown() {
            return None;
        }
        // The offset the text was laid out with this frame (the scrollbar applies it after us).
        let offset = state
            .editor_scrollbar_snapshot
            .get()
            .map(|s| s.scroll_offset())
            .unwrap_or_else(|| state.scroll_handle.offset());
        let geom = state.minimap_geometry(-offset.y)?;
        if state.minimap.refresh.take() {
            window.refresh();
        }
        let pad = state.editor_paddings;
        let text_right = state.input_bounds.right();
        let column = Bounds::new(
            point(text_right, geom.band.top()),
            size(state.minimap_reserved_width() + pad.right, geom.band.size.height),
        );
        let hitbox = window.insert_hitbox(geom.band, HitboxBehavior::Normal);
        // lumiStudio: 닫기 단추(처리기가 있을 때만, minimap_close.rs). 상태를 빌린 채 prepaint 할 수 없어 설정을 복사한다.
        let band_hovered = hitbox.is_hovered(window);
        let close_setup = state.minimap.close.enabled().then(|| {
            (state.minimap.close.clone(), state.editor_style.foreground, state.editor_style.background)
        });
        let close = close_setup.and_then(|(setup, fg, bg)| {
            let at = close::close_button_bounds(geom.band, window.rem_size())?;
            close::layout_close_button(&setup, at, band_hovered, fg, bg, window, cx).map(|el| (el, at))
        });
        Some(MinimapFrame { geom, hitbox, column, close, band_hovered })
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        frame: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(frame) = frame.as_mut() else {
            return;
        };
        let geom = frame.geom;
        let close_at = frame.close.as_ref().map(|c| c.1);
        let state = self.state.read(cx);
        let style = &state.editor_style;
        // Cover the column: a long line's glyphs run past the text area and would show under the blocks.
        window.paint_quad(fill(frame.column, style.background));

        let (first, count) = geom.row_window();
        // Glyph blocks are snapped to whole device pixels: at a 2 px row pitch a fractional block straddles two pixels
        // and the rows smear into one gray bar.
        let scale = window.scale_factor();
        let snap = move |p: Pixels| px((f32::from(p) * scale).round() / scale);
        let one = px(1. / scale);
        let columns = (geom.band.size.width / geom.col_w).floor().max(0.) as usize;
        let dm = &state.display_map;
        let mut computed = 0usize;
        let mut blocks_painted = 0usize;
        let mut rows_painted = 0usize;

        // Current line or the selected lines (a pale band across the minimap).
        let selected = state.selected_range();
        let (sel_first, sel_last) = {
            let a = state.text.offset_to_point(selected.start).row;
            let b = state.text.offset_to_point(selected.end).row;
            (a, b)
        };
        let slider = geom.slider();
        let dragging = state.minimap.drag.get().is_some();
        let hovered = frame.hitbox.is_hovered(window);

        // lumiStudio 9차 H: 그릴 표시 행 (행, 위쪽 y, 높이). 줄마다 다른 높이(row_heights.rs)면 세로 위치 표로, 아니면 예전 시각 행.
        let frac = dm.has_fractional_rows();
        let rows: Vec<(usize, Pixels, Pixels)> = if frac {
            let (u0, u1) = geom.unit_window();
            let mut out = Vec::new();
            let n = dm.display_row_count();
            let mut r = dm.display_row_at_y(geom.line_h * u0, geom.line_h);
            while r < n {
                let u = dm.y_units_for_display_row(r);
                if u > u1 {
                    break;
                }
                out.push((r, geom.row_y_units(u), geom.row_h * dm.row_height_units(r)));
                r += 1;
            }
            out
        } else {
            (first..first + count)
                .filter_map(|row| dm.resolve_visual_row(row).ok().map(|d| (d, geom.row_y(row), geom.row_h))) // a code-lens row: nothing to draw
                .collect()
        };
        let mark_y = |line: usize| -> Option<Pixels> {
            if frac {
                let u = dm.y_units_for_display_row(dm.buffer_line_to_display_row(line));
                let (u0, u1) = geom.unit_window();
                (u >= u0 - 1. && u <= u1).then(|| geom.row_y_units(u))
            } else {
                let row = dm.visual_row_for_buffer_line(line);
                (row >= first && row < first + count).then(|| geom.row_y(row))
            }
        };

        window.with_content_mask(Some(ContentMask { bounds: geom.band }), |window| {
            for &(display_row, y, row_h) in &rows {
                let line = dm.display_row_to_buffer_line(display_row);
                if line >= sel_first && line <= sel_last {
                    let color = if selected.is_empty() { style.foreground.opacity(0.10) } else { style.selection };
                    window.paint_quad(fill(Bounds::new(point(geom.band.left(), y), size(geom.band.size.width, row_h)), color));
                }
                // A wrapped line draws on its first row only.
                if dm.buffer_line_to_display_row(line) != display_row {
                    continue;
                }
                rows_painted += 1;
                let blocks = state.minimap_line_blocks(line, columns, &mut computed);
                // A glyph row is about half the row height, centered, with a gap above and below: rows read as lines of
                // text instead of a solid bar, and the lighter fill keeps the overview from looking heavy.
                let block_h = snap(row_h * MINIMAP_INK_HEIGHT).max(one);
                let block_y = snap(y + (row_h - block_h) / 2.);
                for b in blocks.iter() {
                    let x = snap(geom.band.left() + geom.col_w * b.start as f32);
                    let w = snap(geom.col_w * (b.end - b.start) as f32).max(one);
                    window.paint_quad(fill(Bounds::new(point(x, block_y), size(w, block_h)), b.color.opacity(MINIMAP_INK_OPACITY)));
                    blocks_painted += 1;
                }
            }

            // Diagnostics: a short mark at the band's right edge per line (worst severity).
            if let Some(set) = state.mode.diagnostics().filter(|s| !s.is_empty()) {
                use crate::input::diagnostic_marks as marks;
                let colors = style.diagnostics;
                let w = (geom.row_h * 1.5).max(px(3.));
                let h = geom.row_h.max(px(2.));
                // lumiStudio: 같은 화소 줄의 표식은 한 번만(더 심한 것이 오면 덧칠) — 진단 수천 개여도 그리는 수는 띠 높이를 넘지 않는다.
                let mut last: Option<(i32, u8)> = None;
                for (&line, &sev) in marks::worst_by_line(set).iter() {
                    let Some(y) = mark_y(line) else { continue };
                    let (row, rank) = (y.as_f32().round() as i32, marks::severity_rank(sev));
                    if last.is_some_and(|(r, best)| r == row && rank <= best) {
                        continue;
                    }
                    last = Some((row, rank));
                    let at = point(geom.band.right() - w, y);
                    window.paint_quad(fill(Bounds::new(at, size(w, h)), marks::severity_color(sev, colors)));
                }
            }

            // The visible area.
            let alpha = if dragging { 0.20 } else if hovered { 0.14 } else { 0.08 };
            window.paint_quad(fill(slider, style.foreground.opacity(alpha)));
        });

        state.minimap.stats.set(Some(MinimapStats {
            band: geom.band,
            slider,
            row_height: geom.row_h,
            first_row: first,
            rows_painted,
            blocks_painted,
            lines_computed: state.minimap.computed_total.get() + computed,
            close_button: close_at,
        }));
        state.minimap.computed_total.set(state.minimap.computed_total.get() + computed);

        window.set_cursor_style(CursorStyle::Arrow, &frame.hitbox);

        // Press: center that row (or grab the slider where it was pressed) and start dragging.
        let hitbox = frame.hitbox.clone();
        let entity = self.state.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if !phase.bubble() || event.button != MouseButton::Left || !hitbox.is_hovered(window) {
                return;
            }
            // lumiStudio: 닫기 단추 위 누르기는 단추 몫(minimap_close.rs)
            if close_at.is_some_and(|b| b.contains(&event.position)) {
                return;
            }
            cx.stop_propagation();
            window.prevent_default();
            entity.update(cx, |s, cx| {
                let grab = if slider.contains(&event.position) {
                    event.position.y - slider.top()
                } else {
                    let top = geom.scroll_to_center(event.position.y);
                    s.minimap_scroll_to(top, cx);
                    // where the pressed row now sits in the moved slider
                    let moved = MinimapGeometry { scroll_top: top, ..geom };
                    event.position.y - moved.slider().top()
                };
                s.minimap.drag.set(Some(grab));
                s.focus(window, cx);
                cx.notify();
            });
        });
        let entity = self.state.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if !phase.bubble() {
                return;
            }
            let Some(grab) = entity.read(cx).minimap.drag.get() else {
                return;
            };
            if event.pressed_button != Some(MouseButton::Left) {
                entity.read(cx).minimap.drag.set(None);
                return;
            }
            cx.stop_propagation();
            let rel = event.position.y - geom.band.top() - grab;
            let top = geom.scroll_for_slider(rel);
            entity.update(cx, |s, cx| s.minimap_scroll_to(top, cx));
        });
        let entity = self.state.clone();
        window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
            if entity.read(cx).minimap.drag.get().is_some() {
                entity.update(cx, |s, cx| {
                    s.minimap.drag.set(None);
                    cx.notify();
                });
            }
        });

        // lumiStudio: 닫기 단추 — 띠 위에 마우스가 들고 날 때 모양(흐림 ↔ 또렷)이 바뀌므로 다시 그린다. 단추는 위 처리기들
        // 다음에 그려 그 누르기 처리기가 먼저 불린다(minimap_close.rs).
        if let Some((el, _)) = frame.close.as_mut() {
            let hitbox = frame.hitbox.clone();
            let painted = frame.band_hovered;
            window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, _| {
                if phase.bubble() && hitbox.is_hovered(window) != painted {
                    window.refresh();
                }
            });
            el.paint(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::hsla;

    fn geom(total_rows: usize, scroll_top: f32) -> MinimapGeometry {
        MinimapGeometry {
            band: Bounds::new(point(px(700.), px(0.)), size(px(94.), px(400.))),
            row_h: px(2.),
            col_w: px(1.),
            line_h: px(20.),
            total_rows,
            total_units: total_rows as f32,
            viewport_h: px(400.),
            content_h: px(20.) * total_rows as f32 + px(200.),
            scroll_top: px(scroll_top),
        }
    }

    #[test]
    fn short_documents_do_not_scroll_the_minimap() {
        let g = geom(100, 1000.);
        assert_eq!(g.minimap_scroll(), px(0.));
        assert_eq!(g.slider().top(), px(100.)); // 1000 / 20 rows × 2 px
        assert_eq!(g.scroll_for_slider(px(100.)), px(1000.));
    }

    #[test]
    fn long_documents_scroll_the_minimap_proportionally() {
        let g = geom(50_000, 0.);
        assert_eq!(g.minimap_scroll(), px(0.));
        assert_eq!(g.slider().top(), px(0.));
        let end = MinimapGeometry { scroll_top: g.max_scroll(), ..g };
        // at the end the last row sits at the band bottom
        assert!((end.row_y(50_000) - end.band.bottom()).abs() < px(0.01));
        // the slider covers the last rows (and the blank room below them, clipped by the band)
        let s = end.slider();
        assert!(s.top() < end.band.bottom() && s.top() <= end.row_y(50_000 - 10));
        // slider → scroll inverts
        let mid = MinimapGeometry { scroll_top: px(123_456.), ..g };
        let rel = mid.slider().top() - mid.band.top();
        assert!((mid.scroll_for_slider(rel) - px(123_456.)).abs() < px(1.));
    }

    #[test]
    fn a_press_centers_the_pressed_row() {
        let g = geom(1000, 0.);
        // row 100 sits at y = 200 in a non-scrolled minimap
        assert_eq!(g.scroll_to_center(px(200.)), px(2000. - 200.));
        assert_eq!(g.scroll_to_center(px(0.)), px(0.));
    }

    #[test]
    fn blocks_follow_words_and_colors() {
        let red = hsla(0., 1., 0.5, 1.);
        let blue = hsla(0.6, 1., 0.5, 1.);
        let b = line_blocks("\tSELECT a  -- 한글", 80, 4, |byte| if byte < 8 { red } else { blue });
        assert_eq!(
            b,
            vec![
                MiniBlock { start: 4, end: 10, color: red },
                MiniBlock { start: 11, end: 12, color: blue },
                MiniBlock { start: 14, end: 16, color: blue },
                MiniBlock { start: 17, end: 21, color: blue },
            ]
        );
        // clipped at the band width
        let b = line_blocks("abcdefghij", 4, 4, |_| red);
        assert_eq!(b, vec![MiniBlock { start: 0, end: 4, color: red }]);
    }

    #[test]
    fn metrics_follow_the_font() {
        assert_eq!(minimap_metrics(px(7.8)), (px(94.), px(2.)));
        assert_eq!(minimap_metrics(px(15.6)), (px(187.), px(4.)));
    }
}
