//! 목록 화면([`ReportList`]): 머리글·고정 영역·가로 스크롤 영역·가상화한 행·공용 목록 키·이벤트.

use std::cell::Cell as StdCell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu};
use gpui_kit::component::scroll::{ScrollableElement as _, Scrollbar, ScrollbarHandle};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_shell::chrome::{self, Line};
use lumi_shell::list_keys as lk;
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout::{self, IconSize, Layout, RADIUS_MINI};

use crate::column::{self, Align, Column, ColumnWidth, Geometry, ReportLayout};
use crate::delegate::{Cell, ReportDelegate, RowKey, RowKind};

/// 키 문맥(앱이 [`ReportList::key_context`]로 더한 이름, [`lk::LIST_CONTEXT`]와 함께 걸린다).
pub const CONTEXT: &str = "ReportList";

/// 자동 폭을 어림할 때 보는 앞쪽 행 수.
const AUTO_SAMPLE: usize = 200;
/// 칸 좌우 여백(기준 단위 = `layout::pad_x`의 13px 값).
const CELL_PAD_BASE: f32 = 8.0;
/// 아이콘 + 간격(기준 단위 = `IconSize::Medium` + `gap_icon`).
const ICON_BASE: f32 = 14.0 + 6.0;

/// 머리글(작은 글씨)과 칸 글(UI 글꼴)에 맞는 폭(기준 단위, 어림).
fn text_fit(title: &str, cells: impl Iterator<Item = Cell>) -> f32 {
    let pad = 2.0 * CELL_PAD_BASE;
    let mut w = column::estimate_text_width(title, layout::BASE_SMALL) + pad;
    for cell in cells {
        let icon = if cell.icon.is_some() { ICON_BASE } else { 0.0 };
        w = w.max(column::estimate_text_width(&cell.text, layout::BASE_UI) + pad + icon);
    }
    w.ceil()
}

/// 목록이 내는 사건. 앱은 `cx.subscribe`로 받는다(문맥 메뉴 내용·정렬·묶음 접기는 앱이 한다).
#[derive(Clone, Debug, PartialEq)]
pub enum ReportEvent {
    /// 고른 행이 바뀌었다(누르기·키). 프로그램이 [`ReportList::select_index`]로 바꾼 때는 내지 않는다.
    SelectionChanged { row: Option<usize>, key: Option<RowKey> },
    /// 왼쪽 단추 한 번 누르기(고른 다음).
    Clicked { row: usize, key: RowKey },
    /// 실행: Enter·두 번 누르기(`alt` = Ctrl+Enter).
    Activated { row: usize, key: RowKey, alt: bool },
    /// Space(체크 상자가 없을 때): 초점은 목록에 둔 채 미리 보기.
    Preview { row: usize, key: RowKey },
    /// 체크 집합이 바뀌었다([`ReportList::checked`]).
    ChecksChanged,
    /// 열 폭을 끌어 바꿨다(기준 단위).
    ColumnResized { column: SharedString, width: f32 },
    /// 머리글을 눌러 정렬을 요청했다(정렬은 앱이, 표시는 목록이 바꿔 둔다).
    SortRequested { column: SharedString, ascending: bool },
    /// 오른쪽 누르기(`row` = 누른 행, 빈 곳이면 `None`).
    ContextMenu { row: Option<usize> },
    /// 묶음 머리 행 접기/펴기 요청(누르기·←/→).
    GroupToggled { row: usize, key: RowKey },
    /// Delete.
    DeleteRequested,
    /// Ctrl+F(찾기 칸으로).
    FocusSearch,
}

/// 머리글 체크 상자 상태.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckState {
    Unchecked,
    /// 일부만.
    Mixed,
    Checked,
}

/// 문맥 메뉴 만들기(앱): (메뉴, 오른쪽 누른 행, 창, 앱) → 메뉴.
pub type MenuBuilder = dyn Fn(PopupMenu, Option<usize>, &mut Window, &mut App) -> PopupMenu;

/// 가로 스크롤 상태(포크 `Scrollbar`가 끌기로 바꾼다).
#[derive(Clone, Default)]
struct HScroll(Rc<HInner>);

#[derive(Default)]
struct HInner {
    offset: StdCell<f32>,
    content: StdCell<f32>,
    viewport: StdCell<Bounds<Pixels>>,
}

impl HScroll {
    fn get(&self) -> f32 {
        self.0.offset.get()
    }
    fn max(&self) -> f32 {
        (self.0.content.get() - self.0.viewport.get().size.width.as_f32()).max(0.0)
    }
    fn set(&self, v: f32) {
        self.0.offset.set(v.clamp(0.0, self.max()));
    }
}

impl ScrollbarHandle for HScroll {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.0.viewport.get()
    }
    fn offset(&self) -> Point<Pixels> {
        point(px(-self.get()), Pixels::ZERO)
    }
    fn set_offset(&self, offset: Point<Pixels>) {
        self.set(-offset.x.as_f32());
    }
    fn content_size(&self) -> Size<Pixels> {
        size(px(self.0.content.get()), self.0.viewport.get().size.height)
    }
}

struct Resize {
    column: SharedString,
    start_x: f32,
    start_w: f32,
}

/// Windows ListView(리포트 보기) 같은 목록. [`crate`] 문서 참고.
pub struct ReportList {
    delegate: Rc<dyn ReportDelegate>,
    columns: Vec<Column>,
    user_widths: HashMap<SharedString, f32>,
    auto_widths: HashMap<usize, f32>,
    auto_dirty: bool,
    sort: Option<(SharedString, bool)>,
    show_header: bool,
    checkboxes: bool,
    row_numbers: bool,
    multi_select: bool,
    grid_lines: bool,
    selector: SharedString,
    extra_context: SharedString,
    sel: lk::RangeSelection,
    cursor_key: Option<RowKey>,
    /// Ctrl+누르기로 더한 행(키).
    extra_sel: HashSet<RowKey>,
    checked: HashSet<RowKey>,
    prune_checks: bool,
    item_count: usize,
    row_count: usize,
    counted_rows: Option<usize>,
    geometry: Geometry,
    /// 목록 폭(px, 지난 그리기).
    available: Rc<StdCell<f32>>,
    hscroll: HScroll,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    ahead: lk::TypeAhead,
    resizing: Option<Resize>,
    context_row: Option<usize>,
    menu: Option<Rc<MenuBuilder>>,
}

impl EventEmitter<ReportEvent> for ReportList {}

impl Focusable for ReportList {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ReportList {
    /// 새 목록. `selector`는 시험 선택자 앞붙이(행 = `{selector}-{행}`).
    pub fn new(selector: impl Into<SharedString>, delegate: impl ReportDelegate, columns: Vec<Column>, cx: &mut Context<Self>) -> Self {
        Self {
            delegate: Rc::new(delegate),
            columns,
            user_widths: HashMap::new(),
            auto_widths: HashMap::new(),
            auto_dirty: true,
            sort: None,
            show_header: true,
            checkboxes: false,
            row_numbers: false,
            multi_select: false,
            grid_lines: false,
            selector: selector.into(),
            extra_context: SharedString::default(),
            sel: lk::RangeSelection::default(),
            cursor_key: None,
            extra_sel: HashSet::new(),
            checked: HashSet::new(),
            prune_checks: false,
            item_count: 0,
            row_count: 0,
            counted_rows: None,
            geometry: Geometry::default(),
            available: Rc::new(StdCell::new(0.0)),
            hscroll: HScroll::default(),
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            ahead: lk::TypeAhead::default(),
            resizing: None,
            context_row: None,
            menu: None,
        }
    }

    // ── 만들 때 고르는 것 ──

    /// 머리글 보이기(기본 켬).
    pub fn header(mut self, on: bool) -> Self {
        self.show_header = on;
        self
    }
    /// 선택용 체크 상자 열(고정 영역 맨 앞).
    pub fn checkboxes(mut self, on: bool) -> Self {
        self.checkboxes = on;
        self
    }
    /// 행 번호 열(고정 영역, 1부터).
    pub fn row_numbers(mut self, on: bool) -> Self {
        self.row_numbers = on;
        self
    }
    /// Shift·Ctrl 여러 행 고르기.
    pub fn multi_select(mut self, on: bool) -> Self {
        self.multi_select = on;
        self
    }
    /// 행 사이 가로 선.
    pub fn grid_lines(mut self, on: bool) -> Self {
        self.grid_lines = on;
        self
    }
    /// 키 문맥 이름 더하기(앱 단축키·도움말 문맥용, 예: `"MdProblems"`).
    pub fn key_context(mut self, name: impl Into<SharedString>) -> Self {
        self.extra_context = name.into();
        self
    }
    /// 문맥 메뉴(앱이 만든다). 오른쪽 누른 행이 넘어온다.
    pub fn context_menu(mut self, f: impl Fn(PopupMenu, Option<usize>, &mut Window, &mut App) -> PopupMenu + 'static) -> Self {
        self.menu = Some(Rc::new(f));
        self
    }

    // ── 바꾸기(델리게이트를 부르지 않는다 — 어디서든 쓸 수 있다) ──

    /// 데이터가 바뀌었다(행 수가 같아도). 체크 집합에서 없어진 키를 다음 그리기에 걷고, 자동 폭을 다시 어림한다.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.prune_checks = true;
        self.counted_rows = None;
        self.auto_dirty = true;
        cx.notify();
    }

    pub fn columns(&self) -> &[Column] {
        &self.columns
    }

    /// 열 정의를 바꾼다(사용자 폭은 같은 ID 열에 남는다).
    pub fn set_columns(&mut self, columns: Vec<Column>, cx: &mut Context<Self>) {
        self.columns = columns;
        self.auto_dirty = true;
        cx.notify();
    }

    pub fn set_header(&mut self, on: bool, cx: &mut Context<Self>) {
        self.show_header = on;
        cx.notify();
    }

    /// 열 보이기·숨기기.
    pub fn set_column_visible(&mut self, id: &str, visible: bool, cx: &mut Context<Self>) {
        if let Some(c) = self.columns.iter_mut().find(|c| c.id.as_ref() == id) {
            c.visible = visible;
            cx.notify();
        }
    }

    /// 정렬 표시(앱이 정렬을 마친 뒤 또는 되돌릴 때).
    pub fn set_sort(&mut self, sort: Option<(SharedString, bool)>, cx: &mut Context<Self>) {
        self.sort = sort;
        cx.notify();
    }

    pub fn sort(&self) -> Option<&(SharedString, bool)> {
        self.sort.as_ref()
    }

    /// 지금 배치(열 폭·표시·정렬) — 앱이 저장한다.
    pub fn layout(&self) -> ReportLayout {
        ReportLayout::capture(&self.columns, &self.user_widths, self.sort.as_ref())
    }

    /// 저장한 배치를 되돌린다.
    pub fn apply_layout(&mut self, layout: &ReportLayout, cx: &mut Context<Self>) {
        self.sort = layout.restore(&mut self.columns, &mut self.user_widths);
        cx.notify();
    }

    /// 열 폭(px, 지난 그리기).
    pub fn column_width(&self, id: &str) -> Option<Pixels> {
        let i = self.columns.iter().position(|c| c.id.as_ref() == id)?;
        self.geometry.columns.iter().find(|g| g.index == i).map(|g| px(g.width))
    }

    /// 사용자 폭을 정한다(기준 단위, `None` = 정의대로).
    pub fn set_column_width(&mut self, id: &str, base: Option<f32>, cx: &mut Context<Self>) {
        let Some(c) = self.columns.iter().find(|c| c.id.as_ref() == id) else { return };
        match base {
            Some(w) => self.user_widths.insert(c.id.clone(), w.max(c.min_width)),
            None => self.user_widths.remove(&c.id),
        };
        cx.notify();
    }

    /// 고른 행(커서).
    pub fn cursor(&self) -> Option<usize> {
        self.sel.cursor
    }

    /// 고른 행의 키(그린 뒤에 맞다).
    pub fn cursor_key(&self) -> Option<&RowKey> {
        self.cursor_key.as_ref()
    }

    /// 프로그램이 고른다(사건 없음). `None`이면 고르기를 푼다.
    pub fn select_index(&mut self, row: Option<usize>, cx: &mut Context<Self>) {
        self.sel.set(row);
        self.cursor_key = None;
        self.extra_sel.clear();
        if let Some(r) = row {
            self.scroll.scroll_to_item(r, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    /// 그 행이 보이게 스크롤한다.
    pub fn scroll_to(&self, row: usize) {
        self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
    }

    /// 체크한 키.
    pub fn checked(&self) -> &HashSet<RowKey> {
        &self.checked
    }

    pub fn is_checked(&self, key: &str) -> bool {
        self.checked.contains(key)
    }

    /// 체크 집합을 바꾼다(사건 없음).
    pub fn set_checked(&mut self, keys: impl IntoIterator<Item = RowKey>, cx: &mut Context<Self>) {
        self.checked = keys.into_iter().collect();
        cx.notify();
    }

    /// 머리글 체크 상자 상태(지난 그리기의 행 수 기준).
    pub fn check_state(&self) -> CheckState {
        match self.checked.len() {
            0 => CheckState::Unchecked,
            n if n >= self.item_count && self.item_count > 0 => CheckState::Checked,
            _ => CheckState::Mixed,
        }
    }

    /// 가로 스크롤 위치(px).
    pub fn h_offset(&self) -> f32 {
        self.hscroll.get()
    }

    pub fn set_h_offset(&mut self, offset: f32, cx: &mut Context<Self>) {
        self.hscroll.set(offset);
        cx.notify();
    }

    /// 지난 그리기의 배치(px).
    pub fn geometry(&self) -> &Geometry {
        &self.geometry
    }

    pub fn row_count(&self) -> usize {
        self.row_count
    }

    // ── 델리게이트를 부른다 ──

    /// 고른 행들(범위 + Ctrl 로 더한 행, 행 차례). **델리게이트를 부른다.**
    pub fn selected_rows(&self, cx: &App) -> Vec<usize> {
        let n = self.delegate.row_count(cx);
        let mut out: Vec<usize> = self.sel.range().map(|r| r.filter(|&i| i < n).collect()).unwrap_or_default();
        if !self.extra_sel.is_empty() {
            for i in 0..n {
                if !out.contains(&i) && self.extra_sel.contains(&self.delegate.row_key(i, cx)) {
                    out.push(i);
                }
            }
            out.sort_unstable();
        }
        out
    }

    /// 모든 보통 행을 체크하거나(`on`) 모두 푼다. **델리게이트를 부른다**(켤 때 행 전체).
    pub fn check_all(&mut self, on: bool, cx: &mut Context<Self>) {
        if on {
            let d = self.delegate.clone();
            let n = d.row_count(cx);
            let groups = d.has_groups(cx);
            self.checked = (0..n).filter(|&i| !groups || d.row_kind(i, cx) == RowKind::Item).map(|i| d.row_key(i, cx)).collect();
        } else {
            self.checked.clear();
        }
        cx.emit(ReportEvent::ChecksChanged);
        cx.notify();
    }

    // ── 안쪽 ──

    fn layout_metrics(cx: &App) -> Layout {
        Layout::of(cx)
    }

    fn scale(cx: &App) -> f32 {
        lumi_theme::ui_font_size(cx).as_f32() / layout::BASE_UI
    }

    /// 데이터와 고른 행을 맞춘다(그리기 앞).
    fn sync(&mut self, cx: &mut Context<Self>) {
        let d = self.delegate.clone();
        let n = d.row_count(cx);
        self.row_count = n;
        // 고른 행: 같은 자리 키가 같으면 그대로(빠른 길), 다르면 키로 다시 찾는다
        if let Some(c) = self.sel.cursor {
            match self.cursor_key.clone() {
                Some(k) if c < n && d.row_key(c, cx) == k => {}
                Some(k) => match (0..n).find(|&i| d.row_key(i, cx) == k) {
                    Some(i) => {
                        let shift = i as isize - c as isize;
                        let anchor = self.sel.anchor.map(|a| (a as isize + shift).clamp(0, n as isize - 1) as usize);
                        self.sel.cursor = Some(i);
                        self.sel.anchor = anchor;
                    }
                    None => {
                        self.sel.set(None);
                        self.cursor_key = None;
                    }
                },
                None if c < n => self.cursor_key = Some(d.row_key(c, cx)),
                None => self.sel.set(None),
            }
            self.sel.clamp(n);
        }
        if self.checkboxes && (self.counted_rows != Some(n) || self.prune_checks) {
            let groups = d.has_groups(cx);
            if self.prune_checks && !self.checked.is_empty() {
                let mut keep = HashSet::new();
                for i in 0..n {
                    let k = d.row_key(i, cx);
                    if self.checked.contains(&k) {
                        keep.insert(k);
                    }
                }
                self.checked = keep;
            }
            self.item_count = if groups { (0..n).filter(|&i| d.row_kind(i, cx) == RowKind::Item).count() } else { n };
            self.counted_rows = Some(n);
        }
        self.prune_checks = false;
        if self.auto_dirty {
            self.auto_dirty = false;
            self.auto_widths.clear();
            for (i, c) in self.columns.iter().enumerate() {
                if c.width != ColumnWidth::Auto {
                    continue;
                }
                let rows = (0..n.min(AUTO_SAMPLE)).filter(|&r| d.row_kind(r, cx) == RowKind::Item).map(|r| d.cell(r, c, cx));
                let w = text_fit(&c.title, rows);
                self.auto_widths.insert(i, w);
            }
        }
    }

    fn recompute_geometry(&mut self, cx: &App) {
        let l = Self::layout_metrics(cx);
        let scale = Self::scale(cx);
        let check_w = if self.checkboxes { l.icon_medium + 2.0 * l.pad_x } else { 0.0 };
        let number_w = if self.row_numbers {
            column::estimate_text_width(&"0".repeat(column::digits(self.row_count)), lumi_theme::small_font_size(cx).as_f32()) + 2.0 * l.pad_x
        } else {
            0.0
        };
        let auto = &self.auto_widths;
        self.geometry = column::compute(&self.columns, &self.user_widths, &|i| auto.get(&i).copied().unwrap_or(column::MIN_WIDTH * 3.0), self.available.get(), scale, (check_w.ceil(), number_w.ceil()));
        self.hscroll.0.content.set(self.geometry.scroll_w);
        let off = column::clamp_offset(self.hscroll.get(), &self.geometry, self.available.get());
        self.hscroll.0.offset.set(off);
    }

    fn key_at(&self, row: usize, cx: &App) -> RowKey {
        self.delegate.row_key(row, cx)
    }

    fn emit_selection(&mut self, cx: &mut Context<Self>) {
        let row = self.sel.cursor;
        self.cursor_key = row.map(|r| self.key_at(r, cx));
        cx.emit(ReportEvent::SelectionChanged { row, key: self.cursor_key.clone() });
        cx.notify();
    }

    /// 커서를 `delta`만큼(`extend`면 범위를 넓힌다).
    fn move_cursor(&mut self, delta: isize, extend: bool, cx: &mut Context<Self>) {
        let n = self.delegate.row_count(cx);
        let Some(next) = lk::step_index(self.sel.cursor, n, delta) else { return };
        if extend && self.multi_select {
            self.sel.extend(next);
        } else {
            self.sel.set(Some(next));
            self.extra_sel.clear();
        }
        self.scroll.scroll_to_item(next, ScrollStrategy::Nearest);
        self.emit_selection(cx);
    }

    fn page(&self, cx: &App) -> isize {
        let viewport = self.scroll.0.borrow().base_handle.bounds().size.height;
        lk::page_step(viewport, layout::row_h(cx)) as isize
    }

    fn is_selected(&self, row: usize, key: &RowKey) -> bool {
        self.sel.contains(row) || (!self.extra_sel.is_empty() && self.extra_sel.contains(key))
    }

    fn toggle_check(&mut self, key: RowKey, cx: &mut Context<Self>) {
        if !self.checked.remove(&key) {
            self.checked.insert(key);
        }
        cx.emit(ReportEvent::ChecksChanged);
        cx.notify();
    }

    fn row_click(&mut self, row: usize, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        let key = self.key_at(row, cx);
        let m = ev.modifiers;
        if self.multi_select && m.shift {
            self.sel.extend(row);
        } else if self.multi_select && (m.control || m.platform) {
            if !self.extra_sel.remove(&key) {
                self.extra_sel.insert(key.clone());
            }
            self.sel.anchor = Some(row);
            self.sel.cursor = Some(row);
        } else {
            self.sel.set(Some(row));
            self.extra_sel.clear();
        }
        self.emit_selection(cx);
        if ev.click_count >= 2 {
            cx.emit(ReportEvent::Activated { row, key, alt: false });
        } else {
            cx.emit(ReportEvent::Clicked { row, key });
        }
    }

    fn activate(&mut self, alt: bool, cx: &mut Context<Self>) {
        let Some(row) = self.sel.cursor.filter(|&r| r < self.delegate.row_count(cx)) else { return };
        let key = self.key_at(row, cx);
        cx.emit(ReportEvent::Activated { row, key, alt });
    }

    fn space(&mut self, cx: &mut Context<Self>) {
        let Some(row) = self.sel.cursor.filter(|&r| r < self.delegate.row_count(cx)) else { return };
        if self.checkboxes {
            let d = self.delegate.clone();
            let rows = self.selected_rows(cx);
            let items: Vec<RowKey> = rows.into_iter().filter(|&r| d.row_kind(r, cx) == RowKind::Item).map(|r| d.row_key(r, cx)).collect();
            // 고른 행 중 하나라도 안 켜졌으면 모두 켜고, 모두 켜졌으면 모두 끈다(탐색기 체크 상자와 같은 규칙)
            let on = items.iter().any(|k| !self.checked.contains(k));
            for k in items {
                if on {
                    self.checked.insert(k);
                } else {
                    self.checked.remove(&k);
                }
            }
            cx.emit(ReportEvent::ChecksChanged);
            cx.notify();
        } else {
            let key = self.key_at(row, cx);
            cx.emit(ReportEvent::Preview { row, key });
        }
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        let rows = self.selected_rows(cx);
        if rows.is_empty() {
            return;
        }
        let text = rows.iter().map(|&r| self.delegate.copy_text(r, &self.columns, cx)).collect::<Vec<_>>().join("\n");
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }

    fn collapse_or_expand(&mut self, expand: bool, cx: &mut Context<Self>) -> bool {
        let Some(row) = self.sel.cursor.filter(|&r| r < self.delegate.row_count(cx)) else { return false };
        let d = self.delegate.clone();
        match d.row_kind(row, cx) {
            RowKind::Group { collapsed } if collapsed == expand => {
                let key = d.row_key(row, cx);
                cx.emit(ReportEvent::GroupToggled { row, key });
                true
            }
            RowKind::Item if !expand && d.has_groups(cx) => {
                // 묶음 안 행에서 ← = 그 묶음 머리로
                if let Some(g) = (0..row).rev().find(|&i| matches!(d.row_kind(i, cx), RowKind::Group { .. })) {
                    self.sel.set(Some(g));
                    self.scroll.scroll_to_item(g, ScrollStrategy::Nearest);
                    self.emit_selection(cx);
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ahead.active(std::time::Instant::now()).is_empty() {
            self.ahead.reset();
            return;
        }
        if self.sel.collapse() || !self.extra_sel.is_empty() {
            self.extra_sel.clear();
            cx.notify();
            return;
        }
        lk::leave_list(window, cx);
    }

    fn type_ahead(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let d = self.delegate.clone();
        let n = d.row_count(cx);
        let cols = self.columns.clone();
        let app: &App = cx;
        if let Some(hit) = lk::type_ahead(&mut self.ahead, ev, n, self.sel.cursor, |i| d.search_text(i, &cols, app).to_string()) {
            cx.stop_propagation();
            if hit != self.sel.cursor
                && let Some(r) = hit
            {
                self.sel.set(Some(r));
                self.extra_sel.clear();
                self.scroll.scroll_to_item(r, ScrollStrategy::Nearest);
                self.emit_selection(cx);
            }
        }
    }

    fn start_resize(&mut self, ci: usize, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let Some(c) = self.columns.get(ci) else { return };
        let id = c.id.clone();
        if ev.click_count >= 2 {
            // 두 번 누르기 = 머리글과 보이는 행 글에 맞춘다
            let w = self.fit_width(ci, cx);
            self.user_widths.insert(id.clone(), w);
            cx.emit(ReportEvent::ColumnResized { column: id, width: w });
            cx.notify();
            return;
        }
        let start_w = self.column_width(&id).map(|p| p.as_f32()).unwrap_or(0.0);
        self.resizing = Some(Resize { column: id, start_x: ev.position.x.as_f32(), start_w });
        let _ = window;
    }

    /// 머리글 + 보이는 행의 글 폭(기준 단위). **델리게이트를 부른다.**
    fn fit_width(&self, ci: usize, cx: &App) -> f32 {
        let c = &self.columns[ci];
        let n = self.delegate.row_count(cx);
        let vis = self.visible_rows(cx);
        let range = if vis.start < n { vis.start..vis.end.min(n) } else { 0..n.min(AUTO_SAMPLE) };
        let rows = range.filter(|&r| self.delegate.row_kind(r, cx) == RowKind::Item).map(|r| self.delegate.cell(r, c, cx));
        text_fit(&c.title, rows).max(c.min_width)
    }

    /// 지금 보이는 행 범위(어림).
    fn visible_rows(&self, cx: &App) -> Range<usize> {
        let h = self.scroll.0.borrow().base_handle.bounds().size.height.as_f32();
        let off = -self.scroll.0.borrow().base_handle.offset().y.as_f32();
        let row = layout::row_h(cx).as_f32().max(1.0);
        let first = (off / row).floor().max(0.0) as usize;
        first..first + (h / row).ceil() as usize + 1
    }

    fn drag_resize(&mut self, ev: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(r) = &self.resizing else { return };
        if ev.pressed_button != Some(MouseButton::Left) {
            self.resizing = None;
            return;
        }
        let Some(c) = self.columns.iter().find(|c| c.id == r.column) else { return };
        let scale = Self::scale(cx);
        let w = ((r.start_w + ev.position.x.as_f32() - r.start_x) / scale).max(c.min_width).round();
        if self.user_widths.get(&c.id) == Some(&w) {
            return;
        }
        let id = c.id.clone();
        self.user_widths.insert(id.clone(), w);
        cx.emit(ReportEvent::ColumnResized { column: id, width: w });
        cx.notify();
    }

    fn header_click(&mut self, ci: usize, cx: &mut Context<Self>) {
        let Some(c) = self.columns.get(ci).filter(|c| c.sortable) else { return };
        let ascending = match &self.sort {
            Some((id, asc)) if *id == c.id => !asc,
            _ => true,
        };
        let id = c.id.clone();
        self.sort = Some((id.clone(), ascending));
        cx.emit(ReportEvent::SortRequested { column: id, ascending });
        cx.notify();
    }

    fn header_check_click(&mut self, cx: &mut Context<Self>) {
        let on = self.check_state() != CheckState::Checked;
        self.check_all(on, cx);
    }

    // ── 그리기 ──

    fn check_box(&self, state: CheckState, cx: &App) -> Div {
        let l = Self::layout_metrics(cx);
        let t = cx.theme();
        let on = state != CheckState::Unchecked;
        div()
            .flex_none()
            .size(px(l.icon_medium))
            .flex()
            .items_center()
            .justify_center()
            .rounded(RADIUS_MINI)
            .border_1()
            .border_color(if on { t.primary } else { t.input })
            .when(on, |d| d.bg(t.primary))
            .when(on, |d| {
                let icon = if state == CheckState::Mixed { Lucide::Minus } else { Lucide::Check };
                d.child(chrome::icon(icon, IconSize::Small, cx).text_color(t.primary_foreground))
            })
    }

    fn cell_box(width: f32, align: Align, l: &Layout) -> Div {
        div()
            .flex_none()
            .w(px(width))
            .h_full()
            .px(px(l.pad_x))
            .flex()
            .items_center()
            .gap(px(l.gap_icon))
            .overflow_hidden()
            .map(|d| match align {
                Align::Left => d.justify_start(),
                Align::Center => d.justify_center(),
                Align::Right => d.justify_end(),
            })
    }

    fn cell_content(cell: Cell, cx: &App) -> AnyElement {
        if let Some(el) = cell.element {
            return el;
        }
        let t = cx.theme();
        let color = cell.color.unwrap_or(if cell.muted { t.muted_foreground } else { t.foreground });
        let hl_bg = t.warning.opacity(0.35);
        let text = cell.text;
        let valid: Vec<Range<usize>> =
            cell.highlights.into_iter().filter(|r| r.start < r.end && r.end <= text.len() && text.is_char_boundary(r.start) && text.is_char_boundary(r.end)).collect();
        let body: AnyElement = if valid.is_empty() {
            div().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(text).into_any_element()
        } else {
            let mut row = h_flex().min_w_0().overflow_hidden().whitespace_nowrap();
            let mut at = 0;
            for r in valid {
                if r.start < at {
                    continue;
                }
                if r.start > at {
                    row = row.child(text[at..r.start].to_string());
                }
                row = row.child(div().bg(hl_bg).child(text[r.clone()].to_string()));
                at = r.end;
            }
            if at < text.len() {
                row = row.child(text[at..].to_string());
            }
            row.into_any_element()
        };
        h_flex()
            .min_w_0()
            .gap(layout::gap_icon(cx))
            .items_center()
            .text_color(color)
            .when(cell.mono, |d| d.font_family(lumi_theme::mono_font_family(cx)))
            .when_some(cell.icon, |d, i| {
                let i = chrome::icon(i, IconSize::Medium, cx);
                d.child(match cell.icon_color {
                    Some(c) => i.text_color(c),
                    None => i,
                })
            })
            .child(body)
            .into_any_element()
    }

    /// 고정 영역 + 스크롤 영역으로 나눈 한 줄(머리글·행 공용). `cells`는 보이는 열 차례의 요소.
    fn split_row(&self, lead: Vec<AnyElement>, cells: Vec<AnyElement>, cx: &App) -> Vec<AnyElement> {
        let off = self.hscroll.get();
        let mut frozen = Vec::with_capacity(lead.len() + cells.len());
        frozen.extend(lead);
        let mut scrolled = Vec::new();
        for (g, el) in self.geometry.columns.iter().zip(cells) {
            if g.frozen {
                frozen.push(el);
            } else {
                scrolled.push(el);
            }
        }
        let has_frozen = self.geometry.frozen_w > 0.0;
        let mut out = Vec::with_capacity(3);
        if has_frozen {
            // 가로로 굴렸으면 고정 영역 오른쪽 끝에 경계선(자리를 차지하지 않게 겹쳐 그린다 — 머리글·행 칸 자리가 같다)
            out.push(
                h_flex()
                    .flex_none()
                    .relative()
                    .h_full()
                    .w(px(self.geometry.frozen_w))
                    .children(frozen)
                    .when(off > 0.0, |d| d.child(chrome::vline(Line::Inner, cx).absolute().top_0().right_0()))
                    .into_any_element(),
            );
        }
        out.push(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_hidden()
                .child(h_flex().h_full().relative().left(px(-off)).w(px(self.geometry.scroll_w)).children(scrolled))
                .into_any_element(),
        );
        out
    }

    fn render_header(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let l = Self::layout_metrics(cx);
        let muted = cx.theme().muted_foreground;
        let sel = self.selector.clone();
        let mut lead = Vec::new();
        if self.checkboxes {
            let state = self.check_state();
            let s = sel.clone();
            lead.push(
                h_flex()
                    .id("report-check-all")
                    .debug_selector(move || format!("{s}-check-all"))
                    .flex_none()
                    .w(px(self.geometry.check_w))
                    .h_full()
                    .justify_center()
                    .items_center()
                    .cursor_pointer()
                    .child(self.check_box(state, cx))
                    .tooltip(|window, cx| gpui_kit::component::tooltip::Tooltip::new(lumi_i18n::t!("report-list-select-all")).build(window, cx))
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.header_check_click(cx);
                    }))
                    .into_any_element(),
            );
        }
        if self.row_numbers {
            lead.push(
                Self::cell_box(self.geometry.number_w, Align::Right, &l)
                    .child(div().pr(layout::LINE).child(lumi_i18n::t!("report-list-row-number")))
                    .into_any_element(),
            );
        }
        let geometry = self.geometry.columns.clone();
        let mut cells = Vec::with_capacity(geometry.len());
        for g in geometry {
            let c = self.columns[g.index].clone();
            let ci = g.index;
            let sorted = self.sort.as_ref().filter(|(id, _)| *id == c.id).map(|(_, a)| *a);
            let s = sel.clone();
            let id = c.id.clone();
            let mut cell = div()
                .id(ElementId::Name(format!("report-head-{}", c.id).into()))
                .debug_selector(move || format!("{s}-head-{id}"))
                .flex_none()
                .relative()
                .w(px(g.width))
                .h_full()
                .flex()
                .items_center()
                .child(
                    Self::cell_box(g.width - layout::LINE.as_f32(), c.align, &l)
                        .child(div().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(c.title.clone()))
                        .when_some(sorted, |d, asc| d.child(chrome::icon(if asc { Lucide::ChevronUp } else { Lucide::ChevronDown }, IconSize::Small, cx))),
                )
                .child(chrome::vline(Line::Inner, cx));
            if c.sortable {
                cell = cell.cursor_pointer().on_click(cx.listener(move |this, _, _, cx| this.header_click(ci, cx)));
            }
            if c.resizable {
                let s = sel.clone();
                let id = c.id.clone();
                cell = cell.child(
                    div()
                        .id(ElementId::Name(format!("report-resize-{}", c.id).into()))
                        .debug_selector(move || format!("{s}-resize-{id}"))
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right_0()
                        .w(px(l.gap_md))
                        .cursor(CursorStyle::ResizeLeftRight)
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, ev: &MouseDownEvent, window, cx| this.start_resize(ci, ev, window, cx))),
                );
            }
            cells.push(cell.into_any_element());
        }
        let parts = self.split_row(lead, cells, cx);
        let s = sel.clone();
        h_flex()
            .debug_selector(move || format!("{s}-header"))
            .flex_none()
            .w_full()
            .h(px(l.subbar_h))
            .text_ui()
            .text_color(muted)
            .border_b_1()
            .border_color(chrome::line_color(Line::Inner, cx))
            .children(parts)
            .into_any_element()
    }

    fn render_rows(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let l = Self::layout_metrics(cx);
        let d = self.delegate.clone();
        let focused = self.focus.contains_focused(window, cx);
        let hover = cx.theme().list_hover;
        let groups = d.has_groups(cx);
        let n = d.row_count(cx);
        let line = chrome::line_color(Line::Inner, cx);
        let indent_step = l.icon_medium + l.gap_icon;
        range
            .filter(|&ix| ix < n)
            .map(|ix| {
                let key = d.row_key(ix, cx);
                let selected = self.is_selected(ix, &key);
                let sel = self.selector.clone();
                let kind = if groups { d.row_kind(ix, cx) } else { RowKind::Item };
                let base = h_flex()
                    .id(("report-row", ix))
                    .debug_selector(move || format!("{sel}-{ix}"))
                    .w_full()
                    .h(px(l.row_h))
                    .flex_none()
                    .items_center()
                    .when(self.grid_lines, |r| r.border_b_1().border_color(line))
                    .when_some(chrome::row_bg(selected, focused, cx), |r, bg| r.bg(bg))
                    .when(!selected, |r| r.hover(move |s| s.bg(hover)))
                    .on_mouse_down(MouseButton::Left, cx.listener(move |this, ev: &MouseDownEvent, window, cx| this.row_click(ix, ev, window, cx)))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            this.focus.focus(window, cx);
                            if !this.sel.contains(ix) {
                                this.sel.set(Some(ix));
                                this.extra_sel.clear();
                                this.emit_selection(cx);
                            }
                            this.context_row = Some(ix);
                            cx.emit(ReportEvent::ContextMenu { row: Some(ix) });
                        }),
                    );
                match kind {
                    RowKind::Group { collapsed } => {
                        let s = self.selector.clone();
                        let gkey = key.clone();
                        base.pl(px(l.pad_x))
                            .gap(px(l.gap_icon))
                            .child(
                                div()
                                    .id(("report-fold", ix))
                                    .debug_selector(move || format!("{s}-fold-{ix}"))
                                    .flex_none()
                                    .cursor_pointer()
                                    .child(chrome::icon(if collapsed { Lucide::ChevronRight } else { Lucide::ChevronDown }, IconSize::Medium, cx))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.focus.focus(window, cx);
                                            this.sel.set(Some(ix));
                                            this.emit_selection(cx);
                                            cx.emit(ReportEvent::GroupToggled { row: ix, key: gkey.clone() });
                                        }),
                                    ),
                            )
                            .child(div().flex_1().min_w_0().overflow_hidden().child(Self::cell_content(d.group_cell(ix, cx), cx)))
                            .into_any_element()
                    }
                    RowKind::Item => {
                        let mut lead = Vec::new();
                        if self.checkboxes {
                            let state = if self.checked.contains(&key) { CheckState::Checked } else { CheckState::Unchecked };
                            let s = self.selector.clone();
                            let k = key.clone();
                            lead.push(
                                h_flex()
                                    .id(("report-check", ix))
                                    .debug_selector(move || format!("{s}-check-{ix}"))
                                    .flex_none()
                                    .w(px(self.geometry.check_w))
                                    .h_full()
                                    .justify_center()
                                    .items_center()
                                    .cursor_pointer()
                                    .child(self.check_box(state, cx))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.focus.focus(window, cx);
                                            this.toggle_check(k.clone(), cx);
                                        }),
                                    )
                                    .into_any_element(),
                            );
                        }
                        if self.row_numbers {
                            lead.push(
                                Self::cell_box(self.geometry.number_w, Align::Right, &l)
                                    .text_small()
                                    .text_color(cx.theme().muted_foreground)
                                    .child((ix + 1).to_string())
                                    .into_any_element(),
                            );
                        }
                        let indent = d.row_indent(ix, cx) as f32 * indent_step;
                        let mut first = true;
                        let cells: Vec<AnyElement> = self
                            .geometry
                            .columns
                            .iter()
                            .map(|g| {
                                let c = &self.columns[g.index];
                                let s = self.selector.clone();
                                let id = c.id.clone();
                                let pad_left = if std::mem::take(&mut first) { indent } else { 0.0 };
                                Self::cell_box(g.width, c.align, &l)
                                    .debug_selector(move || format!("{s}-cell-{ix}-{id}"))
                                    .when(pad_left > 0.0, |b| b.pl(px(l.pad_x + pad_left)))
                                    .child(Self::cell_content(d.cell(ix, c, cx), cx))
                                    .into_any_element()
                            })
                            .collect();
                        base.children(self.split_row(lead, cells, cx)).into_any_element()
                    }
                }
            })
            .collect()
    }

    fn list_actions(&self, el: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        el.on_action(cx.listener(|this, _: &lk::SelectPrev, _, cx| this.move_cursor(-1, false, cx)))
            .on_action(cx.listener(|this, _: &lk::SelectNext, _, cx| this.move_cursor(1, false, cx)))
            .on_action(cx.listener(|this, _: &lk::ExtendPrev, _, cx| this.move_cursor(-1, true, cx)))
            .on_action(cx.listener(|this, _: &lk::ExtendNext, _, cx| this.move_cursor(1, true, cx)))
            .on_action(cx.listener(|this, _: &lk::PageUp, _, cx| {
                let p = this.page(cx);
                this.move_cursor(-p, false, cx)
            }))
            .on_action(cx.listener(|this, _: &lk::PageDown, _, cx| {
                let p = this.page(cx);
                this.move_cursor(p, false, cx)
            }))
            .on_action(cx.listener(|this, _: &lk::SelectFirst, _, cx| this.move_cursor(isize::MIN / 2, false, cx)))
            .on_action(cx.listener(|this, _: &lk::SelectLast, _, cx| this.move_cursor(isize::MAX / 2, false, cx)))
            .on_action(cx.listener(|this, _: &lk::Activate, _, cx| this.activate(false, cx)))
            .on_action(cx.listener(|this, _: &lk::ActivateAlt, _, cx| this.activate(true, cx)))
            .on_action(cx.listener(|this, _: &lk::Preview, _, cx| this.space(cx)))
            .on_action(cx.listener(|this, _: &lk::Delete, _, cx| {
                if this.sel.cursor.is_some() {
                    cx.emit(ReportEvent::DeleteRequested);
                } else {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &lk::SelectAll, _, cx| {
                if this.multi_select {
                    let n = this.delegate.row_count(cx);
                    this.sel.all(n);
                    this.emit_selection(cx);
                } else {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &lk::Copy, _, cx| this.copy(cx)))
            .on_action(cx.listener(|this, _: &lk::Collapse, _, cx| {
                if !this.collapse_or_expand(false, cx) {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &lk::Expand, _, cx| {
                if !this.collapse_or_expand(true, cx) {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &lk::Cancel, window, cx| this.cancel(window, cx)))
            .on_action(cx.listener(|_, _: &lk::FocusSearch, _, cx| cx.emit(ReportEvent::FocusSearch)))
    }
}

impl Render for ReportList {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync(cx);
        self.recompute_geometry(cx);
        let count = self.row_count;
        let header = self.show_header.then(|| self.render_header(cx));
        let entity = cx.entity().entity_id();
        let available = self.available.clone();
        let hscroll = self.hscroll.clone();
        let frozen_w = self.geometry.frozen_w;
        let overflow = self.geometry.max_offset(self.available.get()) > 0.0;
        let list = uniform_list("report-rows", count, cx.processor(Self::render_rows)).track_scroll(&self.scroll).size_full();
        // 목록 폭·가로 스크롤 영역을 그리기 뒤에 잰다(폭이 바뀌면 다시 그린다)
        let probe = canvas(
            move |bounds, _, cx| {
                let w = bounds.size.width.as_f32();
                hscroll.0.viewport.set(Bounds::new(point(bounds.origin.x + px(frozen_w), bounds.origin.y), size((bounds.size.width - px(frozen_w)).max(Pixels::ZERO), bounds.size.height)));
                if (available.get() - w).abs() > 0.5 {
                    available.set(w);
                    cx.notify(entity);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();
        let row_h = layout::row_h(cx);
        let mut body = div()
            .id("report-body")
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(probe)
            .child(list)
            .vertical_scrollbar(&self.scroll)
            .capture_any_mouse_down(cx.listener(|this, ev: &MouseDownEvent, _, _| {
                if ev.button == MouseButton::Right {
                    this.context_row = None;
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    if this.context_row.is_none() {
                        this.focus.focus(window, cx);
                        cx.emit(ReportEvent::ContextMenu { row: None });
                    }
                }),
            )
            .on_scroll_wheel(cx.listener(move |this, ev: &ScrollWheelEvent, _, cx| {
                let d = ev.delta.pixel_delta(row_h);
                let dx = if ev.modifiers.shift && d.x == Pixels::ZERO { d.y } else { d.x };
                if dx != Pixels::ZERO && this.geometry.max_offset(this.available.get()) > 0.0 {
                    let before = this.hscroll.get();
                    this.hscroll.set(before - dx.as_f32());
                    if this.hscroll.get() != before {
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
            }));
        if overflow {
            body = body.child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right_0()
                    .left(px(frozen_w))
                    .child(Scrollbar::horizontal(&self.hscroll).viewport_from_layout()),
            );
        }
        let body: AnyElement = match self.menu.clone() {
            Some(menu) => {
                let weak = cx.entity().downgrade();
                body.context_menu(move |m, window, cx| {
                    let row = weak.upgrade().and_then(|l| l.read(cx).context_row);
                    menu(m, row, window, cx)
                })
                .into_any_element()
            }
            None => body.into_any_element(),
        };
        let context = if self.extra_context.is_empty() {
            format!("{CONTEXT} {}", lk::LIST_CONTEXT)
        } else {
            format!("{CONTEXT} {} {}", self.extra_context, lk::LIST_CONTEXT)
        };
        let s = self.selector.clone();
        let root = v_flex()
            .id("report-list")
            .debug_selector(move || format!("{s}-list"))
            .key_context(context.as_str())
            .track_focus(&self.focus)
            .size_full()
            .text_ui()
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.type_ahead(ev, cx)))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| this.drag_resize(ev, cx)))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, _| this.resizing = None))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, _| this.resizing = None))
            .children(header)
            .child(body);
        self.list_actions(root, cx)
    }
}

/// 목록을 거르는 찾기 칸(`SearchInput::drives_list`)의 ↑↓·PgUp/Dn·Enter·Ctrl+Enter 를 목록으로 넘긴다. 찾기 칸과 목록을 함께 감싼
/// 요소에 건다(목록 안에서 온 같은 액션은 목록이 먼저 받아 여기까지 오지 않는다). 넘길 때 초점을 목록으로 옮긴다
/// (Enter 는 고른 행이 없으면 첫 행을 고르기만, 있으면 실행).
pub fn forward_search_keys<E: InteractiveElement>(el: E, list: &Entity<ReportList>) -> E {
    fn with(list: &WeakEntity<ReportList>, window: &mut Window, cx: &mut App, f: impl FnOnce(&mut ReportList, &mut Context<ReportList>)) {
        let Some(l) = list.upgrade() else { return };
        l.update(cx, |l, cx| {
            l.focus.focus(window, cx);
            f(l, cx);
        });
    }
    let w = list.downgrade();
    let (w1, w2, w3, w4, w5, w6) = (w.clone(), w.clone(), w.clone(), w.clone(), w.clone(), w);
    el.on_action(move |_: &lk::SelectNext, window, cx| with(&w1, window, cx, |l, cx| l.move_cursor(1, false, cx)))
        .on_action(move |_: &lk::SelectPrev, window, cx| with(&w2, window, cx, |l, cx| l.move_cursor(-1, false, cx)))
        .on_action(move |_: &lk::PageDown, window, cx| {
            with(&w3, window, cx, |l, cx| {
                let p = l.page(cx);
                l.move_cursor(p, false, cx)
            })
        })
        .on_action(move |_: &lk::PageUp, window, cx| {
            with(&w4, window, cx, |l, cx| {
                let p = l.page(cx);
                l.move_cursor(-p, false, cx)
            })
        })
        .on_action(move |_: &lk::Activate, window, cx| {
            with(&w5, window, cx, |l, cx| if l.sel.cursor.is_none() { l.move_cursor(1, false, cx) } else { l.activate(false, cx) })
        })
        .on_action(move |_: &lk::ActivateAlt, window, cx| with(&w6, window, cx, |l, cx| l.activate(true, cx)))
}
