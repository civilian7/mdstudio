// lumiStudio: 새 파일 (2026-10-26) — 코드 렌즈(code lens): 줄 위에 끼워 넣는 클릭 줄 (SQLStudio 문장 렌즈, docs/37)
// lumiStudio: 수정함 (2026-11-04) — 시각 행이 편집기 블록 빈 칸(blocks.rs)도 센다(블록이 없으면 예전 경로 그대로), 렌즈 판(`rev`)
//! 코드 렌즈.
//!
//! - 앱이 줄마다 렌즈 줄을 둔다([`CodeLens`]: 닻 줄·항목 목록). 렌즈 줄은 **닻 줄 바로 위에 끼워 넣는 한 줄**이고,
//!   높이는 편집기 한 줄(`line_height`)과 같다. 그래서 "표시 행은 모두 같은 높이" 가정이 그대로 남고, 세로 좌표에만
//!   **시각 행 = 표시 행 + 그 앞 렌즈 줄 수**(docs/37 3절) 한 겹이 더해진다. 표시 행 API·캐럿 이동·접기·열 블록·여러 캐럿·
//!   찾기·실행 취소는 렌즈를 모른다.
//! - 닻 줄이 접혀 숨으면 렌즈도 숨는다. 소프트 줄 바꿈이면 닻 줄의 첫 랩 행 위.
//! - 렌즈는 편집을 따라간다(북마크와 같은 규칙, [`crate::input::adjust_bookmarks_for_edit`]). 공급자
//!   ([`CodeLensProvider`])를 걸면 글이 바뀔 때마다(멈춘 뒤 [`CODE_LENS_DEBOUNCE`]) 다시 받는다.
//! - 렌즈 줄 위 누르기는 편집기에 가지 않는다(`block_mouse_except_scroll`): 캐럿·선택·초점이 그대로이고 휠은 편집기를
//!   굴린다. 항목을 누르면 처리기(또는 공급자 `on_click`)를 편집기 갱신이 끝난 뒤(`window.defer`) 부른다.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use anyhow::Result;
use gpui::{
    AnyElement, AnyView, App, Context, Hsla, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Pixels, SharedString, StatefulInteractiveElement as _, Styled as _, Task, Window, div, point,
    px, size,
};
use instant::Duration;
use ropey::Rope;

use super::{EditorMode, InputBaseState, InputModeKind, LineBookmark, adjust_bookmarks_for_edit};

/// 공급자를 다시 부르기 전 기다리는 시간(편집이 멈춘 뒤).
pub const CODE_LENS_DEBOUNCE: Duration = Duration::from_millis(250);

/// 렌즈 항목 사이 구분.
const SEPARATOR: &str = " | ";

/// 렌즈 줄의 항목 하나. `id`·`data`는 앱 몫(누르기 처리기가 받는다).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CodeLensItem {
    pub label: SharedString,
    pub tooltip: Option<SharedString>,
    /// 거짓이면 흐리게 그리고 누를 수 없다.
    pub enabled: bool,
    /// 경고 색으로 그린다(예: 위험 문장 칩).
    pub warning: bool,
    pub id: SharedString,
    pub data: u64,
}

impl CodeLensItem {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self { label: label.into(), tooltip: None, enabled: true, warning: false, id: id.into(), data: 0 }
    }

    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn warning(mut self, warning: bool) -> Self {
        self.warning = warning;
        self
    }

    pub fn data(mut self, data: u64) -> Self {
        self.data = data;
        self
    }
}

/// 렌즈 줄 하나. `line`(0부터)은 닻 줄 — 렌즈는 그 줄 바로 위에 그린다. 같은 줄에 렌즈가 여럿이면
/// [`InputBaseState::set_code_lenses`]가 `priority` 작은 것부터 항목을 이어 한 줄로 합친다.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CodeLens {
    pub line: usize,
    pub items: Vec<CodeLensItem>,
    pub priority: i32,
}

impl CodeLens {
    pub fn new(line: usize, items: Vec<CodeLensItem>) -> Self {
        Self { line, items, priority: 0 }
    }
}

/// 항목을 눌렀을 때(렌즈 줄, 항목).
pub type CodeLensHandler = Rc<dyn Fn(&CodeLens, &CodeLensItem, &mut Window, &mut App)>;
/// 항목 툴팁(앱 테마로 만든 뷰). 항목의 `tooltip`이 있을 때만 부른다.
pub type CodeLensTooltip = Rc<dyn Fn(&CodeLensItem, &mut Window, &mut App) -> AnyView>;

/// 렌즈 공급자. 글이 바뀔 때마다(멈춘 뒤) 다시 불린다.
pub trait CodeLensProvider {
    /// 지금 글의 렌즈.
    fn code_lenses(&self, text: &Rope, window: &mut Window, cx: &mut App) -> Task<Result<Vec<CodeLens>>>;

    /// 항목을 눌렀다(처리기를 따로 걸지 않았을 때 불린다).
    fn on_click(&self, _lens: &CodeLens, _item: &CodeLensItem, _window: &mut Window, _cx: &mut App) {}
}

/// 렌즈 줄 모양. `None`은 편집기 값(글씨 = 편집기 글꼴 × 12/13, 색 = 흐린 글자 색).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CodeLensStyle {
    pub text_size: Option<Pixels>,
    pub color: Option<Hsla>,
    /// 누를 수 있는 항목 위 글자 색.
    pub hover_color: Option<Hsla>,
    pub warning_color: Option<Hsla>,
}

/// 편집기의 렌즈 모음(표시 지도가 갖는다 — 세로 좌표가 렌즈를 알아야 해서).
#[derive(Default)]
pub(crate) struct CodeLenses {
    /// 줄 순서, 줄마다 하나.
    items: Vec<CodeLens>,
    handler: Option<CodeLensHandler>,
    tooltip: Option<CodeLensTooltip>,
    pub(crate) style: CodeLensStyle,
    provider: Option<Rc<dyn CodeLensProvider>>,
    task: Option<Task<()>>,
    /// (표시 지도 판, 보이는 닻 줄의 표시 행 — 오름차순).
    anchor_rows: RefCell<Option<(u64, Rc<Vec<usize>>)>>,
    /// 렌즈가 바뀔 때마다 오른다(블록 끼운 행 표 기억을 무른다, blocks.rs).
    rev: std::cell::Cell<u64>,
}

impl std::fmt::Debug for CodeLenses {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CodeLenses").field("items", &self.items).finish()
    }
}

impl CodeLenses {
    pub(crate) fn items(&self) -> &[CodeLens] {
        &self.items
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// `line`의 렌즈.
    pub(crate) fn at(&self, line: usize) -> Option<&CodeLens> {
        self.items.binary_search_by_key(&line, |l| l.line).ok().map(|i| &self.items[i])
    }

    /// 편집 하나를 반영한다(북마크와 같은 규칙: 위는 그대로, 아래는 밀고, 통째로 지운 줄의 렌즈는 사라진다).
    pub(crate) fn adjust_for_edit(&mut self, old_text: &Rope, range: &Range<usize>, new_text: &str) {
        if self.items.is_empty() {
            return;
        }
        self.items = adjust_code_lenses_for_edit(&self.items, old_text, range, new_text);
        self.rev.set(self.rev.get().wrapping_add(1));
    }

    pub(crate) fn invalidate(&self) {
        self.anchor_rows.borrow_mut().take();
        self.rev.set(self.rev.get().wrapping_add(1));
    }

    /// 렌즈 판(바뀔 때마다 오른다).
    pub(crate) fn rev(&self) -> u64 {
        self.rev.get()
    }

    /// 보이는 닻 줄의 표시 행(오름차순). `rev`가 같으면 기억한 값.
    pub(crate) fn anchor_rows(&self, rev: u64, row_of: impl Fn(usize) -> Option<usize>) -> Rc<Vec<usize>> {
        if let Some((r, rows)) = self.anchor_rows.borrow().as_ref()
            && *r == rev
        {
            return rows.clone();
        }
        let mut rows: Vec<usize> = self.items.iter().filter_map(|l| row_of(l.line)).collect();
        rows.sort_unstable();
        rows.dedup();
        let rows = Rc::new(rows);
        *self.anchor_rows.borrow_mut() = Some((rev, rows.clone()));
        rows
    }
}

/// 같은 줄의 렌즈를 우선순위 차례로 한 줄에 합치고 줄 순서로 놓는다. 항목이 없는 렌즈는 버린다.
pub fn normalize_code_lenses(mut lenses: Vec<CodeLens>) -> Vec<CodeLens> {
    lenses.sort_by_key(|l| (l.line, l.priority));
    let mut out: Vec<CodeLens> = Vec::with_capacity(lenses.len());
    for lens in lenses {
        if lens.items.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.line == lens.line => last.items.extend(lens.items),
            _ => out.push(lens),
        }
    }
    out
}

/// 편집 하나 뒤의 렌즈(렌즈마다 [`adjust_bookmarks_for_edit`]로 줄을 옮긴다, 줄 순서 유지, 같은 줄이 되면 합친다).
pub fn adjust_code_lenses_for_edit(items: &[CodeLens], old_text: &Rope, range: &Range<usize>, new_text: &str) -> Vec<CodeLens> {
    let moved: Vec<CodeLens> = items
        .iter()
        .filter_map(|l| {
            let moved = adjust_bookmarks_for_edit(&[LineBookmark::new(l.line)], old_text, range, new_text);
            moved.first().map(|b| CodeLens { line: b.line, ..l.clone() })
        })
        .collect();
    normalize_code_lenses(moved)
}

/// 시각 행 변환(렌즈 줄을 끼운 세로 행). `anchors` = 보이는 닻 줄의 표시 행(오름차순, 겹침 없음).
pub(crate) mod rows {
    /// 표시 행 `row`의 시각 행: 그 행 이하에 닻이 있는 렌즈 수만큼 내려간다.
    #[inline]
    pub(crate) fn visual_of(anchors: &[usize], row: usize) -> usize {
        row + anchors.partition_point(|&a| a <= row)
    }

    /// 시각 행 `visual`이 무엇인가: `Ok(표시 행)`은 글 행, `Err(닻 표시 행)`은 그 닻 줄 위 렌즈 줄.
    pub(crate) fn resolve(anchors: &[usize], visual: usize) -> Result<usize, usize> {
        // 렌즈 k 의 시각 행 = anchors[k] + k (오름차순).
        let (mut lo, mut hi) = (0, anchors.len());
        while lo < hi {
            let mid = (lo + hi) / 2;
            if anchors[mid] + mid <= visual {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        match lo.checked_sub(1) {
            Some(k) if anchors[k] + k == visual => Err(anchors[k]),
            _ => Ok(visual - lo),
        }
    }
}

impl super::DisplayMap {
    /// lumiStudio: 보이는(접히지 않은) 닻 줄의 표시 행.
    pub(crate) fn code_lens_anchor_rows(&self) -> Rc<Vec<usize>> {
        self.code_lenses.anchor_rows(self.projection_rev(), |line| {
            self.buffer_line_to_display_row_range(line).map(|r| r.start)
        })
    }

    /// lumiStudio: 보이는 렌즈 줄 수 + 편집기 블록 빈 칸 줄 수(세로로 끼운 줄 모두, blocks.rs).
    pub fn code_lens_row_count(&self) -> usize {
        if self.has_blocks() {
            return self.row_gaps().total();
        }
        if self.code_lenses.is_empty() { 0 } else { self.code_lens_anchor_rows().len() }
    }

    /// lumiStudio: 표시 행의 시각 행(렌즈 줄을 끼운 세로 행). 렌즈가 없으면 같은 값.
    pub fn visual_row_for_display_row(&self, display_row: usize) -> usize {
        if self.has_blocks() {
            return self.row_gaps().visual_of(display_row);
        }
        if self.code_lenses.is_empty() {
            return display_row;
        }
        rows::visual_of(&self.code_lens_anchor_rows(), display_row)
    }

    /// lumiStudio: 시각 행 → `Ok(표시 행)` 또는 `Err(닻 표시 행)`(렌즈 줄).
    pub fn resolve_visual_row(&self, visual_row: usize) -> Result<usize, usize> {
        if self.has_blocks() {
            return self.row_gaps().resolve(visual_row);
        }
        if self.code_lenses.is_empty() {
            return Ok(visual_row);
        }
        rows::resolve(&self.code_lens_anchor_rows(), visual_row)
    }

    /// lumiStudio: 버퍼 줄 첫 행의 시각 행(접혀 있으면 가장 가까운 보이는 행).
    pub fn visual_row_for_buffer_line(&self, line: usize) -> usize {
        self.visual_row_for_display_row(self.buffer_line_to_display_row(line))
    }

    /// lumiStudio: 이 버퍼 줄 위에 보이는 렌즈 줄이 있는가.
    pub fn has_visible_code_lens(&self, line: usize) -> bool {
        self.code_lenses.at(line).is_some() && !self.is_buffer_line_hidden(line)
    }
}

/// 렌즈 줄 하나를 그릴 자리(prepaint 가 모은다).
pub(crate) struct LensRowPlacement {
    pub(crate) line: usize,
    /// 편집기 원점(스크롤 반영)에서 렌즈 줄 위쪽까지.
    pub(crate) top: Pixels,
    /// 글 영역 안 항목 시작 x(들여쓰기, 가로 스크롤 반영).
    pub(crate) indent_x: Pixels,
}

/// 그리기에 필요한 렌즈 모음 사본(상태를 빌린 채로 요소를 prepaint 할 수 없어서).
pub(crate) struct LensPaintInfo {
    pub(crate) lenses: Vec<CodeLens>,
    pub(crate) handler: Option<CodeLensHandler>,
    pub(crate) provider: Option<Rc<dyn CodeLensProvider>>,
    pub(crate) tooltip: Option<CodeLensTooltip>,
    pub(crate) text_size: Pixels,
    pub(crate) color: Hsla,
    pub(crate) hover_color: Hsla,
    pub(crate) warning_color: Hsla,
}

impl LensPaintInfo {
    pub(crate) fn new<M: InputModeKind>(state: &InputBaseState<M>, rows: &[LensRowPlacement], editor_text_size: Pixels) -> Option<Self> {
        let set = &state.display_map.code_lenses;
        if set.is_empty() || rows.is_empty() {
            return None;
        }
        let lenses = rows.iter().filter_map(|r| set.at(r.line).cloned()).collect();
        let style = set.style;
        let muted = state.editor_style.muted_foreground;
        Some(Self {
            lenses,
            handler: set.handler.clone(),
            provider: set.provider.clone(),
            tooltip: set.tooltip.clone(),
            text_size: style.text_size.unwrap_or(editor_text_size * (12. / 13.)),
            color: style.color.unwrap_or(muted),
            hover_color: style.hover_color.unwrap_or(state.editor_style.foreground),
            warning_color: style.warning_color.unwrap_or(state.editor_style.diagnostics.warning),
        })
    }
}

/// 보이는 렌즈 줄 요소를 만들어 prepaint 한다(거터 줄 단추와 같은 방식, `element.rs`가 paint 한다).
/// `text_left` = 글 영역 왼쪽(가로 스크롤 없음), `origin_y` = 편집기 원점 y(세로 스크롤 반영), `width` = 글 영역 너비.
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_code_lenses<M: InputModeKind>(
    info: LensPaintInfo,
    rows: &[LensRowPlacement],
    text_left: Pixels,
    origin_y: Pixels,
    width: Pixels,
    line_height: Pixels,
    state: gpui::Entity<InputBaseState<M>>,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let mut out = Vec::with_capacity(rows.len());
    for (row, lens) in rows.iter().zip(info.lenses.iter()) {
        let line = row.line;
        let mut items = div().flex().flex_row().items_center().h(line_height).ml(row.indent_x.max(px(0.)));
        for (ix, item) in lens.items.iter().enumerate() {
            if ix > 0 {
                items = items.child(div().text_color(info.color).opacity(0.6).child(SEPARATOR));
            }
            let color = if item.warning { info.warning_color } else { info.color };
            let mut el = div()
                .id(SharedString::from(format!("lumi-code-lens-{line}-{ix}")))
                .debug_selector(move || format!("lumi-code-lens-{line}-{ix}"))
                .text_color(color)
                .whitespace_nowrap()
                .child(item.label.clone());
            if item.enabled {
                let hover = if item.warning { info.warning_color } else { info.hover_color };
                let (lens_c, item_c) = (lens.clone(), item.clone());
                let (handler, provider) = (info.handler.clone(), info.provider.clone());
                el = el
                    .cursor_pointer()
                    .hover(move |s| s.text_color(hover).underline())
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        cx.stop_propagation();
                        let (lens, item) = (lens_c.clone(), item_c.clone());
                        let (handler, provider) = (handler.clone(), provider.clone());
                        // 편집기 누르기 처리 중일 수 있다: 끝난 뒤 부른다(처리기가 편집기를 읽고 바꾼다).
                        window.defer(cx, move |window, cx| {
                            if let Some(h) = handler {
                                h(&lens, &item, window, cx);
                            } else if let Some(p) = provider {
                                p.on_click(&lens, &item, window, cx);
                            }
                        });
                    });
            } else {
                el = el.opacity(0.5);
            }
            if item.tooltip.is_some()
                && let Some(tip) = info.tooltip.clone()
            {
                let item = item.clone();
                el = el.tooltip(move |window, cx| tip(&item, window, cx));
            }
            items = items.child(el);
        }
        let mut el = div()
            .id(SharedString::from(format!("lumi-code-lens-row-{line}")))
            .debug_selector(move || format!("lumi-code-lens-row-{line}"))
            .w(width)
            .h(line_height)
            .overflow_hidden()
            .text_size(info.text_size)
            .line_height(line_height)
            // 렌즈 줄 위 누르기·움직임은 편집기에 가지 않는다(캐럿·선택·초점 그대로), 휠은 편집기로.
            .block_mouse_except_scroll()
            // 렌즈 줄 위에서는 호버·진단 카드를 닫는다(버튼을 가리지 않게, 편집기 이동 처리기는 막혀서 안 불린다).
            .on_mouse_move({
                let state = state.clone();
                move |_, _, cx| state.update(cx, |s, cx| s.lens_hovered(cx))
            })
            .child(items)
            .into_any_element();
        el.prepaint_as_root(point(text_left, origin_y + row.top), size(width, line_height).into(), window, cx);
        out.push(el);
    }
    out
}

impl InputBaseState<EditorMode> {
    /// lumiStudio: 렌즈를 바꾼다(같은 줄은 합치고 줄 순서로 놓는다). 첫 보이는 줄 위 렌즈 수가 바뀌면 글이 튀지
    /// 않게 스크롤을 그만큼 보정한다(맨 위에 붙어 있으면 보정하지 않아 첫 렌즈가 보인다).
    pub fn set_code_lenses(&mut self, lenses: Vec<CodeLens>, cx: &mut Context<Self>) {
        let lenses = normalize_code_lenses(lenses);
        if lenses == self.display_map.code_lenses.items {
            return;
        }
        let anchor = self.last_layout.as_ref().and_then(|l| l.visible_buffer_lines.first().copied());
        let before = anchor.map(|line| self.display_map.visual_row_for_buffer_line(line));
        self.display_map.code_lenses.items = lenses;
        self.display_map.code_lenses.invalidate();
        if let (Some(line), Some(before), Some(layout)) = (anchor, before, self.last_layout.as_ref()) {
            let after = self.display_map.visual_row_for_buffer_line(line);
            let offset = self.scroll_handle.offset();
            if after != before && offset.y < px(0.) {
                let delta = layout.line_height * (after as f32 - before as f32);
                self.scroll_handle.set_offset(point(offset.x, (offset.y - delta).min(px(0.))));
            }
        }
        cx.notify();
    }

    /// lumiStudio: 지금 렌즈(편집을 따라 옮겨진 줄).
    pub fn code_lenses(&self) -> &[CodeLens] {
        self.display_map.code_lenses.items()
    }

    /// lumiStudio: 항목 누르기 처리기(`None`이면 공급자 `on_click`)와 툴팁.
    pub fn set_code_lens_handler(
        &mut self,
        handler: Option<CodeLensHandler>,
        tooltip: Option<CodeLensTooltip>,
        cx: &mut Context<Self>,
    ) {
        let set = &mut self.display_map.code_lenses;
        set.handler = handler;
        set.tooltip = tooltip;
        cx.notify();
    }

    /// lumiStudio: 렌즈 줄 모양.
    pub fn set_code_lens_style(&mut self, style: CodeLensStyle, cx: &mut Context<Self>) {
        if self.display_map.code_lenses.style != style {
            self.display_map.code_lenses.style = style;
            cx.notify();
        }
    }

    /// lumiStudio: 공급자를 건다(`None`이면 끄고 렌즈도 비운다). 걸면 바로 한 번 받는다.
    pub fn set_code_lens_provider(
        &mut self,
        provider: Option<Rc<dyn CodeLensProvider>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let off = provider.is_none();
        self.display_map.code_lenses.provider = provider;
        self.display_map.code_lenses.task = None;
        if off {
            self.set_code_lenses(Vec::new(), cx);
        } else {
            self.request_code_lenses(Duration::ZERO, window, cx);
        }
    }

    /// lumiStudio: 공급자에게 다시 받는다(바깥 사정 — 설정·연결·언어 — 이 바뀌었을 때). 글이 바뀔 때는 편집기가 부른다.
    pub fn refresh_code_lenses(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.request_code_lenses(Duration::ZERO, window, cx);
    }

    /// 글이 바뀐 뒤(편집기가 부른다, 기다렸다가 받는다).
    pub(crate) fn code_lenses_on_text_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.display_map.code_lenses.provider.is_some() {
            self.request_code_lenses(CODE_LENS_DEBOUNCE, window, cx);
        }
    }

    fn request_code_lenses(&mut self, wait: Duration, window: &mut Window, cx: &mut Context<Self>) {
        let Some(provider) = self.display_map.code_lenses.provider.clone() else { return };
        let editor = cx.entity();
        // 앞 요청은 버린다(새 작업이 이전 작업을 떨어뜨린다).
        self.display_map.code_lenses.task = Some(cx.spawn_in(window, async move |_, cx| {
            if !wait.is_zero() {
                cx.background_executor().timer(wait).await;
            }
            let Ok((task, rev)) = cx.update(|window, cx| {
                let s = editor.read(cx);
                let text = s.text.clone();
                let rev = s.document_revision;
                (provider.code_lenses(&text, window, cx), rev)
            }) else {
                return;
            };
            let Ok(lenses) = task.await else { return };
            let _ = editor.update(cx, |s, cx| {
                // 받는 사이 글이 바뀌었으면 버린다(다음 요청이 온다).
                if s.document_revision == rev {
                    s.set_code_lenses(lenses, cx);
                }
            });
        }));
    }

    /// lumiStudio: `line` 렌즈의 `item` 번째 항목을 누른 것처럼 부른다(시험·키보드). 없거나 흐리면 거짓.
    pub fn trigger_code_lens(&self, line: usize, item: usize, window: &mut Window, cx: &mut App) -> bool {
        let set = &self.display_map.code_lenses;
        let Some(lens) = set.at(line).cloned() else { return false };
        let Some(it) = lens.items.get(item).cloned().filter(|i| i.enabled) else { return false };
        let (handler, provider) = (set.handler.clone(), set.provider.clone());
        if handler.is_none() && provider.is_none() {
            return false;
        }
        window.defer(cx, move |window, cx| {
            if let Some(h) = handler {
                h(&lens, &it, window, cx);
            } else if let Some(p) = provider {
                p.on_click(&lens, &it, window, cx);
            }
        });
        true
    }

    /// lumiStudio: `line`이 접기 후보면 접혀 있는가(`Some`), 후보가 아니면 `None`(렌즈 '접기'·'펼치기' 글에 쓴다).
    pub fn fold_state_at_line(&self, line: usize) -> Option<bool> {
        (self.mode.is_folding() && self.display_map.is_fold_candidate(line)).then(|| self.display_map.is_folded_at(line))
    }

    /// lumiStudio: `line`에서 시작하는 접기를 바꾼다(거터 접기 화살표와 같음). 후보가 아니면 거짓.
    pub fn toggle_fold_at_line(&mut self, line: usize, cx: &mut Context<Self>) -> bool {
        if self.fold_state_at_line(line).is_none() {
            return false;
        }
        self.display_map.toggle_fold(line);
        cx.notify();
        true
    }

    /// lumiStudio: 마지막 그리기에서 보인 렌즈 줄(닻 줄, 편집기 원점 기준 위쪽 y — 스크롤 반영 전). 시험용.
    pub fn visible_code_lens_rows(&self) -> Vec<(usize, Pixels)> {
        self.last_layout.as_ref().map(|l| l.lens_rows.iter().map(|&(vi, top)| (l.visible_buffer_lines[vi], top)).collect()).unwrap_or_default()
    }

    /// lumiStudio: 마지막 그리기에서 보인 버퍼 줄과 그 위쪽 y(스크롤 반영 전, 글 영역 기준). 시험용.
    pub fn visible_line_tops(&self) -> Vec<(usize, Pixels)> {
        self.last_layout
            .as_ref()
            .map(|l| l.visible_buffer_lines.iter().enumerate().map(|(vi, &line)| (line, l.line_top(vi))).collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "code_lens_tests.rs"]
mod ui_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn lens(line: usize, id: &str) -> CodeLens {
        CodeLens::new(line, vec![CodeLensItem::new(id.to_string(), id.to_string())])
    }

    #[test]
    fn visual_rows_skip_lens_rows() {
        // 닻 표시 행 0, 3, 4: 렌즈 줄 시각 행 = 0, 4, 6.
        let a = [0, 3, 4];
        assert_eq!(rows::visual_of(&a, 0), 1);
        assert_eq!(rows::visual_of(&a, 2), 3);
        assert_eq!(rows::visual_of(&a, 3), 5);
        assert_eq!(rows::visual_of(&a, 4), 7);
        assert_eq!(rows::visual_of(&a, 9), 12);
        let resolved: Vec<_> = (0..9).map(|v| rows::resolve(&a, v)).collect();
        assert_eq!(resolved, [Err(0), Ok(0), Ok(1), Ok(2), Err(3), Ok(3), Err(4), Ok(4), Ok(5)]);
        // 왕복
        for d in 0..20 {
            assert_eq!(rows::resolve(&a, rows::visual_of(&a, d)), Ok(d));
        }
        assert_eq!(rows::visual_of(&[], 7), 7);
        assert_eq!(rows::resolve(&[], 7), Ok(7));
    }

    #[test]
    fn lenses_merge_and_follow_edits() {
        let mut a = lens(2, "b");
        a.priority = 1;
        let merged = normalize_code_lenses(vec![a, lens(2, "a"), lens(0, "x"), CodeLens::new(5, vec![])]);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[1].items.iter().map(|i| i.id.as_ref()).collect::<Vec<_>>(), ["a", "b"]);

        let text = Rope::from("select 1;\nselect 2;\nselect 3;\n");
        let items = vec![lens(0, "a"), lens(2, "c")];
        // 앞에 줄 둘
        let out = adjust_code_lenses_for_edit(&items, &text, &(0..0), "-- a\n-- b\n");
        assert_eq!(out.iter().map(|l| l.line).collect::<Vec<_>>(), [2, 4]);
        // 1~2 줄을 통째로 지우면 2 줄 렌즈는 사라지고 0 줄 렌즈는 그대로
        let s = "select 1;\n".len();
        let out = adjust_code_lenses_for_edit(&items, &text, &(s..text.len()), "");
        assert_eq!(out.iter().map(|l| l.line).collect::<Vec<_>>(), [0]);
    }
}
