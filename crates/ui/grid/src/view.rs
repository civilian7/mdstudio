//! GPUI 그리드 뷰. 요소 하나(`canvas`)가 **보이는 행·열만** 직접 그린다(두 방향 가상화).
//!
//! - 배치: 왼쪽 위 모서리 | 머리글(고정) / 행 번호 칸(고정) | 본문. 스크롤 막대는 본문 위에 얇게 겹친다.
//! - 셀 글꼴은 고정폭(테마 `mono_font_*`, 확대·축소를 따른다), 머리글은 UI 글꼴.
//! - 마우스: 셀 누르기·Shift·끌기(범위), 행 번호·머리글(행·열 전체), 왼쪽 위 모서리(모두), 머리글 경계 끌기(너비),
//!   경계 두 번 누르기(내용에 맞춤), 머리글 오른쪽 정렬 표시(정렬 순환), 휠(Shift = 가로), 스크롤 막대 끌기.
//! - 키보드: 문맥 [`KEY_CONTEXT`]에서 화살표·Home/End·Ctrl+Home/End·PageUp/Down(+Shift), Ctrl+A, Ctrl+C(TSV).
//! - 편집(M3, [`GridModel::editable`]): F2·Enter·두 번 누르기·글자 입력으로 셀 위에 편집기(여러 줄 입력란, 1~8줄로
//!   늘어남)를 연다. Enter 확정+아래, Tab/Shift+Tab 확정+옆, Shift+Enter 줄바꿈, Esc 취소, 다른 곳을 누르면 확정.
//!   입력이 열 타입에 맞지 않으면 편집기를 그대로 두고 [`GridEvent::EditRejected`]를 보낸다(앱이 문구를 보인다).
//!   논리 열은 F2·Enter·스페이스로 뒤집는다. 지운 행은 흐리게 줄을 긋는다.
//! - 색은 `lumi-theme` `component.grid.*` 토큰. 안쪽 둥근 모서리는 없다.

use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _,
    input::{InputEvent, Textarea, TextareaState},
    menu::{ContextMenuExt as _, PopupMenu},
};
use gpui_kit::prelude::FluentBuilder as _;
use lumi_data::ColumnType;
use gpui_kit::*;

use crate::copy::CopyFormat;
use crate::edit::{EditRejection, edit_text};
use crate::data::{Align, GridColumn, GridSource};
use crate::format::CellKind;
use crate::geometry::{
    ColumnEdges, clamp_scroll, scroll_into_view, scrollbar_thumb, thumb_drag_to_scroll, visible_rows,
};
use crate::model::GridModel;
use crate::overlay::CellState;
use crate::selection::CellPos;
use crate::sort::{SortDir, SortMode, SortState, next_sort};
use crate::width::WidthRules;
use crate::{
    CancelEdit, CommitEdit, CommitEditNext, CommitEditPrev, Copy, DeleteRows, DuplicateRows, EDITOR_CONTEXT,
    InsertRow, KEY_CONTEXT, MoveDown, MoveFirst, MoveLast, MoveLeft, MoveRight, MoveRowEnd, MoveRowStart,
    MoveUp, PageDown, PageUp, SelectAll, SelectDown, SelectFirst, SelectLast, SelectLeft,
    Paste, RevertAll, RevertSelected, SelectPageDown, SelectPageUp, SelectRight, SelectRowEnd, SelectRowStart,
    SelectUp, SetDefault, SetNull, StartEdit, EnterKey,
};

#[path = "blob_hover.rs"]
mod blob_hover;
pub use blob_hover::{HOVER_DELAY as BLOB_HOVER_DELAY, blob_image_format};

/// 스크롤 막대 두께와 손잡이 최소 길이(px).
const SCROLLBAR: f32 = 8.0;
const THUMB_MIN: f32 = 24.0;
/// 머리글 경계 크기 조절 손잡이 반폭.
const EDGE_GRIP: f32 = 4.0;
/// 머리글 오른쪽 정렬 표시 자리.
const SORT_ZONE: f32 = 18.0;
/// 정렬 표시 왼쪽의 필터 표시(깔때기) 자리.
const FILTER_ZONE: f32 = 16.0;
/// 셀 좌우 여백.
const CELL_PAD: f32 = 6.0;
/// 고정 열 경계선 두께.
const FROZEN_LINE: f32 = 2.0;
/// 그룹 칩 테두리 두께.
const CHIP_BORDER: f32 = 1.0;
/// 그룹 칩 안쪽 좌우 여백(= `layout::chip_pad_x` 기준 값). 높이는 공용 칩 높이(`layout::chip_h`), 글자는 작은 글씨
/// 보통 굵기(docs/24 '칩 규격').
const CHIP_PAD: f32 = 6.0;

/// 그리드가 앱에 알리는 일.
#[derive(Clone, Debug, PartialEq)]
pub enum GridEvent {
    /// 정렬 표시를 눌렀다. `SortMode::Delegate`면 앱이 `ORDER BY`로 다시 조회한다.
    SortChanged(Option<SortState>),
    SelectionChanged,
    /// 제출 전 변경이 바뀌었다(건수 표시, 제출 단추).
    ChangesChanged,
    /// 편집을 거절했다(읽기 전용, 형식 오류 …). 앱이 문구로 보인다.
    EditRejected(EditRejection),
    /// 머리글 필터 표시(깔때기)를 눌렀다: 앱이 그 열의 필터 대화상자를 연다.
    FilterRequested(usize),
    /// 보기(필터·숨긴 열·고정·합계 줄)가 바뀌었다(푸터 갱신).
    ViewChanged,
    /// 셀을 두 번 눌렀는데 편집할 수 없는 셀이다(잘린 값·바이너리 → 앱이 값 보기를 연다).
    CellActivated(CellPos),
}

/// 오른쪽 단추를 누른 곳(문맥 메뉴 고르기).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ContextTarget {
    /// 머리글을 눌렀다.
    pub header: bool,
    /// 누른 열(머리글이면 그 열, 셀이면 그 셀 열).
    pub column: Option<usize>,
    /// 푸터(합계 줄) 칸을 눌렀다(그 열의 푸터 집계 메뉴).
    pub footer: bool,
}

/// 열려 있는 셀 편집기.
struct CellEditor {
    /// 원천 행 번호(정렬이 바뀌어도 같은 행).
    src: usize,
    col: usize,
    state: Entity<TextareaState>,
    /// 형식 오류 문구(앱이 [`DataGrid::show_editor_error`]로 준다).
    error: Option<SharedString>,
    /// 지난번 그린 화면 행(그릴 때마다 화면 순서 전체를 찾지 않게, docs/88 10.3 Q9). 정렬·그룹이 바뀌면 다시 찾는다.
    row_hint: std::cell::Cell<usize>,
    _subscription: Subscription,
}

/// 확정 뒤 커서 이동.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitMove {
    Stay,
    Down,
    Right,
    Left,
}

type MenuBuilder = Rc<dyn Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu>;

#[derive(Clone, Copy, Debug)]
enum Drag {
    Cells,
    Rows,
    Columns,
    Resize { col: usize, start_x: f32, start_w: f32 },
    VThumb { start: f32, scroll: f32, thumb: f32 },
    HThumb { start: f32, scroll: f32, thumb: f32 },
    /// 그룹 막대 칩을 누른 채(놓을 때 움직임이 없으면 방향 뒤집기, 옆으로 끌었으면 순서 바꾸기).
    Chip,
}

/// 칩 끌기: 누른 칩 번호, 누른 x, 지금 x, 끌기로 넘어갔는가(4px 넘게 움직임).
#[derive(Clone, Copy, Debug)]
struct ChipDrag {
    index: usize,
    start_x: f32,
    x: f32,
    moved: bool,
}

/// 마지막으로 그린 배치(창 좌표 px).
///
/// 고정 열(G4): 왼쪽 `frozen`개 열은 본문 왼쪽 `frozen_w`폭에 굴리지 않고 그린다. 나머지 열은 그 오른쪽에서
/// `scroll_x`만큼 밀려 그린다(화면 x = 본문 x + 열 왼쪽 − scroll_x). 가로 굴림 최댓값은 고정이 없을 때와 같다.
#[derive(Clone, Debug, Default)]
struct Layout {
    origin: (f32, f32),
    size: (f32, f32),
    header_h: f32,
    row_h: f32,
    gutter_w: f32,
    /// 합계 줄 높이(꺼져 있으면 0).
    footer_h: f32,
    /// 그룹 막대 높이(그룹이 없고 머리글을 끌지 않으면 0, G3).
    group_bar_h: f32,
    edges: ColumnEdges,
    frozen: usize,
    frozen_w: f32,
}

impl Layout {
    /// 머리글 위 끝(그룹 막대 아래).
    fn header_y(&self) -> f32 {
        self.origin.1 + self.group_bar_h
    }
    fn body_x(&self) -> f32 {
        self.origin.0 + self.gutter_w
    }
    fn body_y(&self) -> f32 {
        self.header_y() + self.header_h
    }
    fn body_w(&self) -> f32 {
        (self.size.0 - self.gutter_w).max(0.0)
    }
    fn body_h(&self) -> f32 {
        (self.size.1 - self.group_bar_h - self.header_h - self.footer_h).max(0.0)
    }
    /// 그룹 머리 줄 한 단계 들여쓰기(고정폭 두 칸).
    fn group_indent(&self, char_w: f32) -> f32 {
        (char_w * 2.0).max(self.row_h * 0.75)
    }
    fn content_h(&self, rows: usize) -> f32 {
        rows as f32 * self.row_h
    }
    fn page_rows(&self) -> usize {
        ((self.body_h() / self.row_h).floor() as usize).saturating_sub(1).max(1)
    }
    fn vbar_track(&self) -> (f32, f32, f32) {
        // (x, y, 길이)
        (self.origin.0 + self.size.0 - SCROLLBAR, self.body_y(), self.body_h() - SCROLLBAR)
    }
    fn hbar_track(&self) -> (f32, f32, f32) {
        (
            self.body_x() + self.frozen_w,
            self.body_y() + self.body_h() - SCROLLBAR,
            (self.body_w() - self.frozen_w - SCROLLBAR).max(0.0),
        )
    }
    /// 굴리는 열의 내용 폭과 보이는 폭(가로 스크롤 막대).
    fn scroll_content_w(&self) -> f32 {
        (self.edges.total() - self.frozen_w).max(0.0)
    }
    fn scroll_view_w(&self) -> f32 {
        (self.body_w() - self.frozen_w).max(0.0)
    }
    /// 열의 왼쪽 화면 x(본문 x 기준이 아닌 창 좌표).
    fn col_x(&self, col: usize, scroll_x: f32) -> f32 {
        if col < self.frozen {
            self.body_x() + self.edges.left(col)
        } else {
            self.body_x() + self.edges.left(col) - scroll_x
        }
    }
    /// 창 x → 내용 x(고정 영역 안이면 굴림 없이). 열 찾기에 쓴다.
    fn content_x(&self, x: f32, scroll_x: f32) -> f32 {
        let bx = x - self.body_x();
        if bx < self.frozen_w { bx } else { bx + scroll_x }
    }
    /// 보이는 열: 고정 열 + 굴리는 영역에 보이는 열(폭 0 인 숨긴 열은 뺀다).
    fn visible_cols(&self, scroll_x: f32) -> Vec<usize> {
        let mut out: Vec<usize> = (0..self.frozen.min(self.edges.count())).collect();
        let scroll = self.edges.visible(scroll_x + self.frozen_w, self.scroll_view_w());
        out.extend(scroll.filter(|c| *c >= self.frozen));
        out.retain(|c| self.edges.right(*c) > self.edges.left(*c));
        out
    }
}

/// 데이터 그리드.
pub struct DataGrid {
    model: GridModel,
    focus_handle: FocusHandle,
    scroll_x: f32,
    scroll_y: f32,
    layout: Layout,
    drag: Option<Drag>,
    /// 행 번호 시작값(페이지 넘김: 501부터).
    row_number_offset: usize,
    rules: WidthRules,
    menu: Option<MenuBuilder>,
    editor: Option<CellEditor>,
    /// 다음 배치 뒤 커서 행을 보이게 한다(아직 그리지 않은 그리드에서 [`Self::select_row`]).
    reveal_pending: bool,
    /// 마지막 오른쪽 누르기 자리(문맥 메뉴 고르기).
    context: ContextTarget,
    /// 합계 줄(G7)을 보인다.
    totals_on: bool,
    /// 행 번호 칸을 보인다(끄면 칸 폭 0).
    row_numbers: bool,
    /// 그룹 막대를 그룹이 없어도 늘 보인다(빈 막대에 안내 글).
    group_bar_always: bool,
    /// 교대 행 색(`None` = 설정 `[grid] striped`를 따른다).
    striped: Option<bool>,
    /// 푸터(합계 줄) 계산 결과(모델이 바뀌면 다시 센다).
    totals: Option<crate::FooterData>,
    /// 푸터 칸을 왼쪽 단추로 눌러 연 집계 메뉴(메뉴, 자리, 닫힘 구독).
    footer_menu: Option<(Entity<PopupMenu>, Point<Pixels>, Subscription)>,
    /// 머리글을 누른 자리(열, y): 위로 끌면 그룹 끌기가 된다(G3).
    header_press: Option<(usize, f32)>,
    /// 그룹 막대로 끌고 있는 열과 지금 마우스 자리.
    group_drag: Option<(usize, f32, f32)>,
    /// 그룹 막대의 칩(마지막 배치, 창 좌표).
    chips: Vec<GroupChip>,
    /// 그룹 막대 칩을 누르거나 끄는 중.
    chip_drag: Option<ChipDrag>,
    /// 옅게 칠할 원천 행(차트 평행 좌표 범위 거르기에 남은 행, [`Self::set_marked_rows`]).
    marked: Option<Rc<std::collections::HashSet<usize>>>,
    /// BLOB 셀 마우스 올림 미리 보기(`blob_hover`).
    blob_hover: blob_hover::BlobHover,
    /// 머리글처럼 그릴 앞쪽 원천 행 수(굵은 글·머리글 바탕, [`Self::set_heading_rows`]).
    heading_rows: usize,
    /// 머리글 도구(정렬·필터 표시, 위로 끌어 그룹)를 둔다([`Self::set_header_tools`]).
    header_tools: bool,
    /// 편집기 안 Enter 로 확정한 뒤 갈 곳([`Self::set_enter_commit`]).
    enter_commit: CommitMove,
}

/// 그룹 막대의 칩 하나(방향 ▲/▼ + 그룹 열 이름 + 빼기 ×). 누르면 방향 뒤집기, 옆으로 끌면 순서 바꾸기.
#[derive(Clone, Debug)]
struct GroupChip {
    col: usize,
    dir: SortDir,
    /// (x, y, 폭, 높이)
    rect: (f32, f32, f32, f32),
    /// × 자리 왼쪽 x.
    close_x: f32,
    label: SharedString,
}

impl GroupChip {
    fn contains(&self, x: f32, y: f32) -> bool {
        let (cx, cy, w, h) = self.rect;
        x >= cx && x < cx + w && y >= cy && y < cy + h
    }
}

/// 칩을 `x`에 놓으면 들어갈 자리(끈 칩을 뺀 목록 기준): 끈 칩 말고 가운데가 `x`보다 왼쪽인 칩 수.
fn chip_drop_index(chips: &[GroupChip], from: usize, x: f32) -> usize {
    chips
        .iter()
        .enumerate()
        .filter(|(i, c)| *i != from && c.rect.0 + c.rect.2 / 2.0 < x)
        .count()
}

/// 칩 끌기 중 놓을 자리 표식의 x(그 자리 앞 칩의 왼쪽 끝 − 반 칸, 맨 뒤면 마지막 칩 오른쪽 + 반 칸).
/// 제자리면 `None`.
fn chip_drop_marker(chips: &[GroupChip], from: usize, x: f32, gap: f32) -> Option<f32> {
    let to = chip_drop_index(chips, from, x);
    if to == from {
        return None;
    }
    let others: Vec<&GroupChip> = chips.iter().enumerate().filter(|(i, _)| *i != from).map(|(_, c)| c).collect();
    match others.get(to) {
        Some(c) => Some(c.rect.0 - gap / 2.0),
        None => others.last().map(|c| c.rect.0 + c.rect.2 + gap / 2.0),
    }
}

impl EventEmitter<GridEvent> for DataGrid {}

impl Focusable for DataGrid {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl DataGrid {
    pub fn new(cx: &mut Context<Self>) -> Self {
        // 새 그리드의 보이기 기본값(설정 > 그리드)
        let shown = crate::display::display(cx);
        Self {
            model: GridModel::default(),
            focus_handle: cx.focus_handle(),
            scroll_x: 0.0,
            scroll_y: 0.0,
            layout: Layout::default(),
            drag: None,
            row_number_offset: 0,
            rules: WidthRules::default(),
            menu: None,
            editor: None,
            reveal_pending: false,
            context: ContextTarget::default(),
            totals_on: shown.footer,
            row_numbers: shown.row_numbers,
            group_bar_always: shown.group_bar_always,
            striped: None,
            totals: None,
            footer_menu: None,
            header_press: None,
            group_drag: None,
            chips: Vec::new(),
            chip_drag: None,
            marked: None,
            blob_hover: Default::default(),
            heading_rows: 0,
            header_tools: true,
            enter_commit: CommitMove::Down,
        }
    }

    /// 앞쪽 `n`개 원천 행을 머리글처럼 그린다(굵은 글·머리글 바탕) — 첫 행이 머리글인 표 편집. 데이터·편집은 그대로.
    pub fn set_heading_rows(&mut self, n: usize, cx: &mut Context<Self>) {
        self.heading_rows = n;
        cx.notify();
    }

    /// 머리글 도구(정렬·필터 표시, 위로 끌어 그룹)를 켜고 끈다. 행 순서가 곧 문서인 표 편집은 끈다.
    pub fn set_header_tools(&mut self, on: bool, cx: &mut Context<Self>) {
        self.header_tools = on;
        if !on {
            self.model.set_sort(None);
        }
        cx.notify();
    }

    /// 편집기 안 Enter 로 확정한 뒤 커서가 갈 곳(기본 아래). Tab·Shift+Tab 은 그대로 옆 칸.
    pub fn set_enter_commit(&mut self, mv: CommitMove) {
        self.enter_commit = mv;
    }

    pub fn enter_commit(&self) -> CommitMove {
        self.enter_commit
    }

    /// 같은 표의 새 판으로 데이터를 바꾼다(구조 편집·실행 취소): 스크롤은 두고(넘치면 줄인다), 끌어 정한 너비는 열 수가 같으면
    /// 남기며, 커서는 `cursor` 한 칸. 편집기는 닫고 제출 전 변경은 버린다([`GridModel::replace_source`]).
    pub fn replace_source(&mut self, source: Rc<dyn GridSource>, cursor: CellPos, cx: &mut Context<Self>) {
        self.editor = None;
        self.model.replace_source(source, cursor);
        self.totals = None;
        self.marked = None;
        self.clamp_scroll();
        self.reveal_pending = true;
        self.after_selection(true, cx);
    }

    /// 데이터 행 순번(차트 데이터 행 = [`GridModel::data_rows`]의 번호)들을 옅게 칠한다(차트 평행 좌표 범위 거르기 →
    /// 표). `None` = 지움. 행 선택·필터와 따로이고, 데이터를 바꾸면([`Self::set_source`]) 지운다.
    pub fn set_marked_rows(&mut self, rows: Option<&[usize]>, cx: &mut Context<Self>) {
        let order = self.model.data_rows();
        self.marked = rows.map(|r| Rc::new(r.iter().filter_map(|i| order.get(*i).copied()).collect()));
        cx.notify();
    }

    /// 칠한 행 수(`None` = 칠하지 않음).
    pub fn marked_count(&self) -> Option<usize> {
        self.marked.as_ref().map(|m| m.len())
    }

    pub fn model(&self) -> &GridModel {
        &self.model
    }

    /// 데이터를 바꾼다. `keep_layout`이면(같은 열의 다음 페이지) 너비·정렬·필터·숨긴 열·고정을 두고 맨 위로 간다.
    /// 편집 가능 여부는 그대로 둔다(앱이 [`Self::set_editable`]로 다시 정한다). 제출 전 변경은 버린다.
    pub fn set_source(&mut self, source: Rc<dyn GridSource>, keep_layout: bool, cx: &mut Context<Self>) {
        self.editor = None;
        self.model.set_source(source, keep_layout);
        self.totals = None;
        self.marked = None;
        self.scroll_y = 0.0;
        if !keep_layout {
            self.scroll_x = 0.0;
        }
        cx.notify();
    }

    /// 열의 사용자 숫자 서식을 정한다. 열 너비는 서식한 글이 잘리지 않게 다시 잰다.
    pub fn set_number_format(&mut self, col: usize, format: crate::ColumnNumberFormat, cx: &mut Context<Self>) {
        if self.model.set_number_format(col, format) {
            let rules = self.rules;
            self.model.fit_number_column(col, &rules);
            self.clamp_scroll();
            cx.notify();
        }
    }

    /// 열의 사용자 날짜 서식을 정한다. 열 너비는 숫자 서식과 같은 규칙으로 다시 잰다.
    pub fn set_date_format(&mut self, col: usize, format: crate::ColumnDateFormat, cx: &mut Context<Self>) {
        if self.model.set_date_format(col, format) {
            let rules = self.rules;
            self.model.fit_number_column(col, &rules);
            self.clamp_scroll();
            cx.notify();
        }
    }

    /// 편집 가능 여부와 열 정보(열마다 편집 가능·DEFAULT)를 정한다. 열 수가 다르면 열은 그대로 둔다.
    pub fn set_editable(&mut self, editable: bool, columns: Option<Vec<GridColumn>>, cx: &mut Context<Self>) {
        if let Some(columns) = columns {
            self.model.set_columns(columns);
        }
        self.model.editable = editable;
        if !editable {
            self.editor = None;
        }
        cx.notify();
    }

    /// 제출 중 잠금([`crate::GridModel::set_locked`]). 켜면 열린 셀 편집기를 닫는다(앱은 제출 전에 편집기를 확정한다).
    pub fn set_locked(&mut self, locked: bool, cx: &mut Context<Self>) {
        self.model.set_locked(locked);
        if locked {
            self.editor = None;
        }
        cx.notify();
    }

    /// 모델을 고친다(제출 결과 반영, 다시 읽기 등). 편집기는 닫고 변경 알림을 보낸다.
    pub fn update_model<R>(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut GridModel) -> R) -> R {
        self.editor = None;
        let r = f(&mut self.model);
        self.totals = None;
        cx.emit(GridEvent::ChangesChanged);
        cx.notify();
        r
    }

    // ── 보기: 필터·숨긴 열·고정·합계 줄(docs/33 G2·G4·G5·G7) ──

    fn view_changed(&mut self, cx: &mut Context<Self>) {
        self.totals = None;
        self.clamp_scroll();
        cx.emit(GridEvent::ViewChanged);
        cx.emit(GridEvent::SelectionChanged);
        cx.notify();
    }

    /// 열 필터를 바꾼다(`None` = 그 열 필터 지우기). 맨 위로 간다.
    pub fn set_filter(&mut self, col: usize, filter: Option<crate::ColumnFilter>, cx: &mut Context<Self>) {
        self.editor = None;
        self.model.set_filter(col, filter);
        self.scroll_y = 0.0;
        self.view_changed(cx);
    }

    /// 모든 필터를 지운다.
    pub fn clear_filters(&mut self, cx: &mut Context<Self>) {
        self.editor = None;
        self.model.clear_filters();
        self.view_changed(cx);
    }

    /// 열을 숨기거나 보인다(보이는 열이 하나도 남지 않게는 숨기지 않는다 → `false`).
    pub fn set_column_hidden(&mut self, col: usize, hidden: bool, cx: &mut Context<Self>) -> bool {
        self.editor = None;
        let ok = self.model.set_column_hidden(col, hidden);
        self.view_changed(cx);
        ok
    }

    /// 숨긴 열을 모두 보인다.
    pub fn show_all_columns(&mut self, cx: &mut Context<Self>) {
        self.model.show_all_columns();
        self.view_changed(cx);
    }

    /// `n`열까지 고정한다(0 = 해제).
    pub fn set_frozen(&mut self, n: usize, cx: &mut Context<Self>) {
        self.editor = None;
        self.model.set_frozen(n);
        self.view_changed(cx);
    }

    /// 열 하나를 내용에 맞춘다(머리글 경계 두 번 누르기와 같다).
    pub fn fit_column(&mut self, col: usize, cx: &mut Context<Self>) {
        let rules = self.rules;
        self.model.fit_column(col, &rules);
        self.clamp_scroll();
        cx.notify();
    }

    /// 머리글 정렬과 같다(문맥 메뉴 오름·내림·정렬 해제). [`GridEvent::SortChanged`]를 보낸다.
    pub fn set_sort(&mut self, sort: Option<SortState>, cx: &mut Context<Self>) {
        self.model.set_sort(sort);
        self.totals = None;
        cx.emit(GridEvent::SortChanged(sort));
        cx.notify();
    }

    /// 합계 줄을 보이거나 숨긴다.
    pub fn set_totals_visible(&mut self, on: bool, cx: &mut Context<Self>) {
        self.totals_on = on;
        self.view_changed(cx);
    }

    pub fn totals_visible(&self) -> bool {
        self.totals_on
    }

    /// 행 번호 칸을 보이거나 숨긴다(숨기면 칸 폭 0, 행 고르기는 셀 끌기·Shift+누르기로).
    pub fn set_row_numbers_visible(&mut self, on: bool, cx: &mut Context<Self>) {
        self.row_numbers = on;
        self.view_changed(cx);
    }

    pub fn row_numbers_visible(&self) -> bool {
        self.row_numbers
    }

    /// 그룹 막대를 늘 보일지(끄면 그룹이 있거나 머리글을 끄는 동안만).
    pub fn set_group_bar_always(&mut self, on: bool, cx: &mut Context<Self>) {
        self.group_bar_always = on;
        self.view_changed(cx);
    }

    pub fn group_bar_always(&self) -> bool {
        self.group_bar_always
    }

    /// 그룹 막대가 지금 보이는가(그룹이 있거나, 늘 보이기이거나, 머리글을 끄는 중).
    pub fn group_bar_visible(&self) -> bool {
        self.group_bar_always || self.model.is_grouped() || self.group_drag.is_some()
    }

    /// 교대 행 색을 이 그리드만 정한다(`None` = 설정을 따른다).
    pub fn set_striped(&mut self, on: Option<bool>, cx: &mut Context<Self>) {
        self.striped = on;
        cx.notify();
    }

    /// 이 그리드만 정한 교대 행 색(`None` = 설정을 따른다).
    pub fn striped_override(&self) -> Option<bool> {
        self.striped
    }

    /// 교대 행 색을 지금 칠하는가(이 그리드 값, 없으면 설정).
    pub fn striped_shown(&self, cx: &App) -> bool {
        self.striped.unwrap_or_else(|| crate::display::display(cx).striped)
    }

    /// 합계 줄 값(보이는 행 기준, 캐시). 두 번째 값이 `false`면 앞쪽 셀만 셌다.
    pub fn totals(&mut self) -> (Vec<crate::ColumnTotal>, bool) {
        let f = self.footer_data();
        (f.cells.iter().map(|c| c.total.clone()).collect(), f.complete)
    }

    /// 푸터 재료(보이는 행 기준, 모델이 바뀔 때만 다시 센다).
    pub fn footer_data(&mut self) -> crate::FooterData {
        if self.totals.is_none() {
            self.totals = Some(self.model.footer_totals());
        }
        self.totals.clone().unwrap_or_default()
    }

    /// 열 하나의 푸터 집계를 정한다(`None` = 열 타입 기본값). 그 열에서 고를 수 없으면 `false`. 다른 열은 그대로.
    pub fn set_footer_agg(&mut self, col: usize, agg: Option<crate::FooterAgg>, cx: &mut Context<Self>) -> bool {
        let ok = self.model.set_footer_agg(col, agg);
        if ok {
            self.totals = None;
            cx.emit(GridEvent::ViewChanged);
            cx.notify();
        }
        ok
    }

    /// 모든 열의 푸터 집계를 기본값으로.
    pub fn reset_footer_aggs(&mut self, cx: &mut Context<Self>) {
        self.model.reset_footer_aggs();
        self.totals = None;
        cx.emit(GridEvent::ViewChanged);
        cx.notify();
    }

    /// 푸터 칸 `col` 가운데의 창 좌표(푸터가 보이지 않거나 열이 화면 밖이면 `None`, 시험·자동화).
    pub fn footer_point(&self, col: usize) -> Option<Point<Pixels>> {
        let l = &self.layout;
        if l.footer_h <= 0.0 || col >= l.edges.count() {
            return None;
        }
        let x = l.col_x(col, self.scroll_x) + (l.edges.right(col) - l.edges.left(col)) / 2.0;
        (x >= l.body_x() && x < l.body_x() + l.body_w()).then(|| point(px(x), px(l.body_y() + l.body_h() + l.footer_h / 2.0)))
    }

    /// 열마다 푸터 칸에 보일 값 글(집계 없음·값 없음은 `None`)과 행 번호 칸 글(시험·자동화).
    pub fn footer_texts(&mut self) -> (Vec<Option<String>>, String) {
        let data = self.footer_data();
        let m = &self.model;
        let cells = (0..m.column_count()).map(|c| data.cells.get(c).and_then(|t| footer_text(t, m, c, m.footer_agg(c)))).collect();
        (cells, gutter_footer_text(&data))
    }

    /// 푸터 집계 메뉴가 열려 있다(왼쪽 단추로 연 것, 시험).
    pub fn footer_menu_open(&self) -> bool {
        self.footer_menu.is_some()
    }

    /// 푸터 칸 집계 메뉴를 연다(앱의 문맥 메뉴 빌더가 `ContextTarget::footer`로 푸터 메뉴를 고른다).
    fn open_footer_menu(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(builder) = self.menu.clone() else { return };
        let me = cx.weak_entity();
        // 메뉴를 채울 때 명령이 그리드를 읽으므로 이 갱신이 끝난 뒤 연다
        window.defer(cx, move |window, cx| {
            let menu = PopupMenu::build(window, cx, move |m, window, cx| builder(m, window, cx));
            menu.focus_handle(cx).focus(window, cx);
            let _ = me.update(cx, |g, cx| {
                let sub = cx.subscribe_in(&menu, window, |g: &mut DataGrid, _, _: &DismissEvent, window, cx| {
                    g.footer_menu = None;
                    g.focus_handle.focus(window, cx);
                    cx.notify();
                });
                g.footer_menu = Some((menu, position, sub));
                cx.notify();
            });
        });
    }

    // ── 그룹(G3) ──

    /// 그룹 열을 정한다(빈 목록 = 그룹 해제).
    pub fn set_group_columns(&mut self, columns: Vec<usize>, cx: &mut Context<Self>) {
        self.editor = None;
        self.model.set_group_columns(columns);
        self.view_changed(cx);
    }

    /// 열을 그룹 열에 더한다(이미 그룹 열이면 뺀다 — "이 열로 그룹화" 체크 항목).
    pub fn toggle_group_column(&mut self, col: usize, cx: &mut Context<Self>) {
        self.editor = None;
        if self.model.group_columns().contains(&col) {
            self.model.remove_group_column(col);
        } else {
            self.model.add_group_column(col);
        }
        self.view_changed(cx);
    }

    /// 모든 그룹을 접거나 편다.
    pub fn set_all_groups_collapsed(&mut self, collapsed: bool, cx: &mut Context<Self>) {
        self.editor = None;
        self.model.set_all_groups_collapsed(collapsed);
        self.reveal_cursor();
        self.view_changed(cx);
    }

    /// 화면 행의 그룹을 접거나 편다(`None` = 뒤집기). 그룹 머리 줄이 아니면 `false`.
    pub fn set_group_collapsed(&mut self, row: usize, collapsed: Option<bool>, cx: &mut Context<Self>) -> bool {
        self.editor = None;
        if !self.model.set_group_collapsed(row, collapsed) {
            return false;
        }
        self.reveal_cursor();
        self.view_changed(cx);
        true
    }

    /// 그룹 머리 줄 합계를 켜고 끈다.
    pub fn set_group_sums(&mut self, on: bool, cx: &mut Context<Self>) {
        self.model.set_group_sums(on);
        self.view_changed(cx);
    }

    /// 그룹 머리 줄 집계(합계·평균·최소·최대, `None` = 행 수만).
    pub fn set_group_aggregate(&mut self, aggregate: Option<crate::group::GroupAggregate>, cx: &mut Context<Self>) {
        self.model.set_group_aggregate(aggregate);
        self.view_changed(cx);
    }

    /// 그룹 열의 방향을 뒤집는다(칩 누르기와 같다).
    pub fn toggle_group_dir(&mut self, col: usize, cx: &mut Context<Self>) {
        self.editor = None;
        if self.model.toggle_group_dir(col) {
            self.view_changed(cx);
        }
    }

    /// 그룹 열 순서를 바꾼다(칩 끌기와 같다).
    pub fn move_group_column(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        self.editor = None;
        if self.model.move_group_column(from, to) {
            self.view_changed(cx);
        }
    }

    /// 머리글 이름 자리에서 위(그룹 막대)로 끌어 놓을 때의 (누를 자리, 놓을 자리) 창 좌표(시험·자동화).
    pub fn group_drag_points(&self, col: usize) -> Option<(Point<Pixels>, Point<Pixels>)> {
        let (_, name) = self.header_points(col)?;
        let l = &self.layout;
        // 머리글 위 끝보다 위(그룹 막대가 아직 없으면 그리드 위 끝 바로 위)
        let to = point(name.x, px(l.header_y() - l.header_h.min(l.row_h) / 2.0 - 2.0));
        Some((name, to))
    }

    /// 그룹 막대 칩 `i`의 (가운데, × 자리) 창 좌표(시험·자동화).
    pub fn group_chip_points(&self, i: usize) -> Option<(Point<Pixels>, Point<Pixels>)> {
        let c = self.chips.get(i)?;
        let (x, y, w, h) = c.rect;
        Some((point(px(x + w / 2.0), px(y + h / 2.0)), point(px((c.close_x + x + w) / 2.0), px(y + h / 2.0))))
    }

    /// 화면 행 가운데의 창 좌표(본문 왼쪽 끝 + `dx`). 그린 적이 없거나 보이지 않으면 `None`(시험·자동화).
    pub fn row_point(&self, row: usize, dx: f32) -> Option<Point<Pixels>> {
        let l = &self.layout;
        if l.row_h <= 0.0 {
            return None;
        }
        let y = l.body_y() + row as f32 * l.row_h - self.scroll_y + l.row_h / 2.0;
        (y >= l.body_y() && y < l.body_y() + l.body_h()).then(|| point(px(l.body_x() + dx), px(y)))
    }

    /// 화면 셀(`row`, `col`) 가운데의 창 좌표. 그린 적이 없거나 보이지 않으면 `None`(시험·자동화).
    pub fn cell_point(&self, row: usize, col: usize) -> Option<Point<Pixels>> {
        let l = &self.layout;
        if col >= l.edges.count() {
            return None;
        }
        let x = l.col_x(col, self.scroll_x) + (l.edges.right(col) - l.edges.left(col)) / 2.0;
        let p = self.row_point(row, 0.0)?;
        (x >= l.body_x() && x < l.body_x() + l.body_w()).then(|| point(px(x), p.y))
    }

    /// 잘린 셀의 전체 값을 넣는다(원천 행·열). 편집기는 닫는다.
    pub fn set_full_value(&mut self, src: usize, col: usize, value: lumi_data::Value, cx: &mut Context<Self>) {
        self.editor = None;
        self.model.set_full_value(src, col, value);
        self.totals = None;
        cx.notify();
    }

    /// 마지막 오른쪽 누르기 자리(머리글/셀, 열). 앱의 문맥 메뉴 빌더가 읽는다.
    pub fn context_target(&self) -> ContextTarget {
        self.context
    }

    /// 머리글·셀 문맥 명령이 다룰 열: 머리글을 눌렀으면 그 열, 아니면 커서 열.
    pub fn target_column(&self) -> Option<usize> {
        let col = if self.context.header || self.context.footer { self.context.column } else { None }.unwrap_or(self.model.cursor().col);
        (col < self.model.column_count()).then_some(col)
    }

    /// 머리글 열의 (필터 표시 가운데, 이름 자리) 창 좌표. 그린 적이 없거나 보이지 않으면 `None`(시험·자동화).
    pub fn header_points(&self, col: usize) -> Option<(Point<Pixels>, Point<Pixels>)> {
        let l = &self.layout;
        if l.row_h <= 0.0 || col >= l.edges.count() {
            return None;
        }
        let x = l.col_x(col, self.scroll_x);
        let w = l.edges.right(col) - l.edges.left(col);
        let y = l.header_y() + l.header_h / 2.0;
        Some((point(px(x + w - SORT_ZONE - FILTER_ZONE / 2.0), px(y)), point(px(x + CELL_PAD + 4.0), px(y))))
    }

    /// 문맥 메뉴가 닫힌 뒤(명령을 다른 곳에서 부를 때) 머리글 표시를 지운다.
    pub fn clear_context(&mut self) {
        self.context = ContextTarget::default();
    }

    /// 편집기가 열려 있는가.
    pub fn is_editing(&self) -> bool {
        self.editor.is_some()
    }

    /// 열린 셀 편집기의 지금 글(없으면 `None`, 시험·자동화).
    pub fn editor_text(&self, cx: &App) -> Option<String> {
        self.editor.as_ref().map(|e| e.state.read(cx).value().to_string())
    }

    /// 편집기 아래에 오류 문구를 보인다(없으면 지운다).
    pub fn show_editor_error(&mut self, text: Option<String>, cx: &mut Context<Self>) {
        if let Some(e) = self.editor.as_mut() {
            e.error = text.map(Into::into);
            cx.notify();
        }
    }

    // ── 편집 ──

    fn reject(&mut self, r: EditRejection, cx: &mut Context<Self>) {
        cx.emit(GridEvent::EditRejected(r));
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.totals = None;
        cx.emit(GridEvent::ChangesChanged);
        cx.notify();
    }

    /// 커서 셀 편집을 시작한다. `initial`이 있으면 그 글로 바꿔 시작(글자 입력), 없으면 지금 값.
    /// 논리 열은 편집기 없이 뒤집는다.
    pub fn start_edit(&mut self, initial: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if self.editor.is_some() {
            return;
        }
        let pos = self.model.cursor();
        if self.model.group_at(pos.row).is_some() {
            return; // 그룹 머리 줄: 편집할 셀이 없다
        }
        if let Err(r) = self.model.can_edit(pos.row, pos.col) {
            self.reject(r, cx);
            return;
        }
        let Some(src) = self.model.source_row(pos.row) else {
            return;
        };
        let column_type = self.model.columns()[pos.col].column_type;
        if column_type == Some(ColumnType::Bool) && initial.as_deref().is_none_or(|t| t == " ") {
            if let Err(r) = self.model.toggle_bool(pos.row, pos.col) {
                self.reject(r, cx);
            }
            self.changed(cx);
            return;
        }
        let text = match initial {
            Some(t) => t,
            None => match self.model.overlay().inserted_cells(src).and_then(|c| c.get(pos.col)) {
                Some(crate::CellInput::Default) => String::new(),
                _ => edit_text(&self.model.value_at(src, pos.col)),
            },
        };
        let state = cx.new(|cx| {
            let mut s = TextareaState::new(window, cx).auto_grow(1, 8);
            s.set_value(text.clone(), window, cx);
            s
        });
        let subscription = cx.subscribe_in(&state, window, |this, state, ev: &InputEvent, window, cx| match ev {
            // 다른 곳을 누르면(초점을 잃으면) 확정한다. 확정하지 못하면(형식 오류) 편집기를 그대로 둔다.
            InputEvent::Blur => {
                if this.editor.as_ref().is_some_and(|e| e.state == *state) {
                    this.commit_edit(CommitMove::Stay, false, window, cx);
                }
            }
            InputEvent::Change => {
                if let Some(e) = this.editor.as_mut().filter(|e| e.error.is_some()) {
                    e.error = None;
                    cx.notify();
                }
            }
            _ => {}
        });
        state.update(cx, |s, cx| {
            s.focus(window, cx);
            let end = s.value().len();
            s.set_selected_range(end..end, cx);
        });
        self.editor = Some(CellEditor { src, col: pos.col, state, error: None, row_hint: std::cell::Cell::new(pos.row), _subscription: subscription });
        self.reveal_cursor();
        cx.notify();
    }

    /// 편집기 값을 확정한다. 성공하면 `true`(편집기를 닫고 커서를 옮긴다). 형식 오류면 편집기를 두고 `false`.
    /// 편집기가 없으면 `true`.
    pub fn commit_edit(&mut self, mv: CommitMove, refocus: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(editor) = self.editor.as_ref() else {
            return true;
        };
        let (src, col) = (editor.src, editor.col);
        let text = editor.state.read(cx).value().to_string();
        let Some(row) = self.model.view_row(src) else {
            self.editor = None;
            return true;
        };
        // 바뀌지 않았으면 아무것도 쓰지 않는다(DEFAULT·잘린 값·서식 차이를 지킨다)
        let unchanged = match self.model.overlay().inserted_cells(src).and_then(|c| c.get(col)) {
            Some(crate::CellInput::Default) => text.is_empty(),
            _ => text == edit_text(&self.model.value_at(src, col)),
        };
        if !unchanged && let Err(r) = self.model.set_text(row, col, &text) {
            self.reject(r, cx);
            if let Some(e) = self.editor.as_ref() {
                let state = e.state.clone();
                state.update(cx, |s, cx| s.focus(window, cx));
            }
            return false;
        }
        self.editor = None;
        match mv {
            CommitMove::Stay => {}
            CommitMove::Down => self.move_by(1, 0, false, cx),
            CommitMove::Right => self.move_by(0, 1, false, cx),
            CommitMove::Left => self.move_by(0, -1, false, cx),
        }
        if refocus {
            self.focus_handle.focus(window, cx);
        }
        self.changed(cx);
        true
    }

    /// 편집을 버린다.
    pub fn cancel_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.editor.take().is_some() {
            self.focus_handle.focus(window, cx);
            cx.notify();
        }
    }

    /// 열린 편집기를 확정한다(제출 전에 앱이 부른다). 형식 오류면 `false`.
    pub fn flush_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.commit_edit(CommitMove::Stay, true, window, cx)
    }

    fn edit_op(&mut self, window: &mut Window, cx: &mut Context<Self>, f: impl FnOnce(&mut GridModel) -> Result<usize, EditRejection>) {
        if self.editor.is_some() {
            self.cancel_edit(window, cx);
        }
        match f(&mut self.model) {
            Ok(_) => self.changed(cx),
            Err(r) => self.reject(r, cx),
        }
        // 도구 모음 단추로 불렀어도 키보드는 그리드로(이어서 F2·글자 입력)
        self.focus_handle.focus(window, cx);
        self.reveal_cursor();
    }

    /// 선택 셀을 NULL로.
    pub fn set_null(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_op(window, cx, |m| m.set_selection_null());
    }

    /// 선택 셀을 DEFAULT로(새 행만).
    pub fn set_default(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_op(window, cx, |m| m.set_selection_default());
    }

    /// 새 행을 끝에 붙이고 첫 편집 가능 열로 간다.
    pub fn insert_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.commit_edit(CommitMove::Stay, true, window, cx) {
            return;
        }
        self.edit_op(window, cx, |m| {
            let row = m.insert_row()?;
            if let Some(col) = m.columns().iter().position(|c| c.editable && !c.insert_default) {
                m.selection = crate::Selection::cell(CellPos::new(row, col));
            }
            Ok(row)
        });
    }

    pub fn duplicate_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_op(window, cx, |m| m.duplicate_rows());
    }

    pub fn delete_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_op(window, cx, |m| m.delete_selected_rows());
    }

    pub fn revert_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_op(window, cx, |m| Ok(m.revert_selection()));
    }

    pub fn revert_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_op(window, cx, |m| {
            m.revert_all();
            Ok(0)
        });
    }

    /// TSV 글을 붙여 넣는다(클립보드 등).
    pub fn paste_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.to_string();
        self.edit_op(window, cx, move |m| m.paste_tsv(&text));
    }

    /// 클립보드 항목을 붙여 넣는다. 그리드에서 복사한 TSV 면 NULL 이던 칸을 NULL 로 되살린다([`clipboard_item`]).
    pub fn paste_clipboard(&mut self, item: &ClipboardItem, window: &mut Window, cx: &mut Context<Self>) {
        // 글이 빈 항목(`text()`가 없음)은 NULL 한 칸만 복사한 것일 수 있다
        let text = item.text().unwrap_or_default();
        let nulls = clipboard_nulls(item, &text);
        if text.is_empty() && nulls.is_empty() {
            return;
        }
        self.edit_op(window, cx, move |m| m.paste_tsv_with_nulls(&text, &nulls));
    }

    fn on_start_edit(&mut self, _: &StartEdit, window: &mut Window, cx: &mut Context<Self>) {
        self.start_edit(None, window, cx);
    }
    fn on_enter_key(&mut self, _: &EnterKey, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.model.cursor().row;
        if self.model.group_at(row).is_some() {
            self.set_group_collapsed(row, None, cx);
            return;
        }
        match crate::display::display(cx).enter {
            crate::EnterAction::Edit => self.start_edit(None, window, cx),
            crate::EnterAction::MoveDown => self.move_by(1, 0, false, cx),
        }
    }
    fn on_commit_edit(&mut self, _: &CommitEdit, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_edit(self.enter_commit, true, window, cx);
    }
    fn on_commit_next(&mut self, _: &CommitEditNext, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_edit(CommitMove::Right, true, window, cx);
    }
    fn on_commit_prev(&mut self, _: &CommitEditPrev, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_edit(CommitMove::Left, true, window, cx);
    }
    fn on_cancel_edit(&mut self, _: &CancelEdit, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel_edit(window, cx);
    }
    fn on_set_null(&mut self, _: &SetNull, window: &mut Window, cx: &mut Context<Self>) {
        self.set_null(window, cx);
    }
    fn on_set_default(&mut self, _: &SetDefault, window: &mut Window, cx: &mut Context<Self>) {
        self.set_default(window, cx);
    }
    fn on_insert_row(&mut self, _: &InsertRow, window: &mut Window, cx: &mut Context<Self>) {
        self.insert_row(window, cx);
    }
    fn on_delete_rows(&mut self, _: &DeleteRows, window: &mut Window, cx: &mut Context<Self>) {
        self.delete_rows(window, cx);
    }
    fn on_duplicate_rows(&mut self, _: &DuplicateRows, window: &mut Window, cx: &mut Context<Self>) {
        self.duplicate_rows(window, cx);
    }
    fn on_revert_selected(&mut self, _: &RevertSelected, window: &mut Window, cx: &mut Context<Self>) {
        self.revert_selected(window, cx);
    }
    fn on_revert_all(&mut self, _: &RevertAll, window: &mut Window, cx: &mut Context<Self>) {
        self.revert_all(window, cx);
    }
    fn on_paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = cx.read_from_clipboard() {
            self.paste_clipboard(&item, window, cx);
        }
    }

    /// 글자 입력으로 편집 시작(편집기가 없고 그리드에 초점이 있을 때). 한글 IME 조합은 받지 못한다(F2 로 연다).
    fn on_key_down(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.editor.is_some() || !self.focus_handle.is_focused(window) {
            return;
        }
        let m = &e.keystroke.modifiers;
        if m.control || m.alt || m.platform || m.function {
            return;
        }
        // 그룹 머리 줄: 스페이스 = 접기·펴기, 그 밖 글자는 편집을 시작하지 않는다
        let row = self.model.cursor().row;
        if self.model.group_at(row).is_some() {
            if e.keystroke.key == "space" {
                self.set_group_collapsed(row, None, cx);
                cx.stop_propagation();
            }
            return;
        }
        if !self.model.accepts_edits() {
            return;
        }
        let Some(ch) = e.keystroke.key_char.clone().filter(|c| !c.is_empty() && !c.chars().any(char::is_control)) else {
            return;
        };
        self.start_edit(Some(ch), window, cx);
        cx.stop_propagation();
    }

    pub fn set_row_number_offset(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.row_number_offset = offset;
        cx.notify();
    }

    pub fn set_sort_mode(&mut self, mode: SortMode) {
        self.model.sort_mode = mode;
    }

    /// 문맥 메뉴(오른쪽 단추). 메뉴 항목은 앱이 정한다(예: 액션 레지스트리의 팝업 묶음).
    pub fn on_context_menu(
        &mut self,
        f: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) {
        self.menu = Some(Rc::new(f));
    }

    /// 선택 범위를 글로.
    pub fn copy_text(&self, format: &CopyFormat, with_header: bool) -> String {
        self.model.copy(format, with_header)
    }

    /// 선택 범위를 클립보드로. 복사한 셀 수를 돌려준다.
    pub fn copy_to_clipboard(&self, format: &CopyFormat, with_header: bool, cx: &mut App) -> usize {
        let rect = self.model.selection_rect();
        if rect.is_empty() {
            return 0;
        }
        cx.write_to_clipboard(self.clipboard_item(format, with_header));
        rect.rows.len() * rect.cols.len()
    }

    /// 선택 범위의 클립보드 항목. TSV 면 NULL 칸 위치를 메타데이터로 싣는다(다른 프로그램에는 글만 간다).
    pub fn clipboard_item(&self, format: &CopyFormat, with_header: bool) -> ClipboardItem {
        clipboard_item_for(&self.model, format, with_header)
    }

    /// 화면 행 `row` 전체를 고르고 보이게 스크롤한다(차트 점 누르기 → 행). 아직 그리지 않았거나 숨어 있으면
    /// 다음 배치 때 스크롤한다. 범위 밖이면 무시하고 거짓.
    ///
    /// `row`는 **데이터 행 순번**([`GridModel::data_rows`]의 번호)이다. 그룹이 없으면 화면 행과 같고, 그룹이 있으면
    /// 머리 줄을 건너뛰어 세며 접힌 그룹 안이면 편다(차트 데이터는 `data_rows` 순서).
    pub fn select_row(&mut self, row: usize, cx: &mut Context<Self>) -> bool {
        let Some(row) = self.model.reveal_data_row(row) else {
            return false;
        };
        self.model.selection.click_row(row, false);
        self.reveal_pending = true;
        self.after_selection(true, cx);
        true
    }

    /// 데이터 행 순번 `index`([`GridModel::data_rows`]의 번호)의 `col` 셀 하나를 커서로 고르고 보이게 스크롤한다
    /// (레코드 보기의 행·필드 이동). 접힌 그룹 안이면 편다. 범위 밖이면 무시하고 거짓.
    pub fn select_cell(&mut self, index: usize, col: usize, cx: &mut Context<Self>) -> bool {
        if col >= self.model.column_count() {
            return false;
        }
        let Some(row) = self.model.reveal_data_row(index) else {
            return false;
        };
        self.model.selection = crate::selection::Selection::cell(CellPos::new(row, col));
        self.reveal_pending = true;
        self.after_selection(true, cx);
        true
    }

    /// 화면 셀 하나에 입력 글을 쓴다(그리드 셀 편집기 확정과 같은 규칙: 편집 가능 검사 → 열 타입으로 읽기 → 편집 오버레이).
    /// 지금 값과 같은 글이면 쓰지 않고 `Ok(false)`. 거절이면 `GridEvent::EditRejected`도 보낸다(레코드 보기 편집).
    /// 바깥 화면(레코드 보기)용 새 행: 끝에 붙이고 커서를 새 행의 첫 편집 가능 열로. 초점·셀 편집기는 건드리지 않는다.
    pub fn insert_row_quiet(&mut self, cx: &mut Context<Self>) -> Result<usize, EditRejection> {
        match self.model.insert_row() {
            Ok(row) => {
                if let Some(col) = self.model.columns().iter().position(|c| c.editable && !c.insert_default) {
                    self.model.selection = crate::Selection::cell(CellPos::new(row, col));
                }
                self.changed(cx);
                Ok(row)
            }
            Err(r) => {
                self.reject(r.clone(), cx);
                Err(r)
            }
        }
    }

    /// 바깥 화면용: 화면 행 `row`를 지운다(새 행은 없애고, 원천 행은 지움 표시). 커서 열은 그대로. 초점은 건드리지 않는다.
    pub fn delete_row_quiet(&mut self, row: usize, cx: &mut Context<Self>) -> Result<usize, EditRejection> {
        let col = self.model.cursor().col;
        self.model.selection = crate::Selection::cell(CellPos::new(row, col));
        match self.model.delete_selected_rows() {
            Ok(n) => {
                self.changed(cx);
                Ok(n)
            }
            Err(r) => {
                self.reject(r.clone(), cx);
                Err(r)
            }
        }
    }

    /// 바깥 화면용: 화면 행 `row` 전체를 되돌린다(지움 표시 풀기·고친 칸 원래대로, 새 행이면 없앤다). 되돌린 칸 수.
    pub fn revert_row_quiet(&mut self, row: usize, cx: &mut Context<Self>) -> usize {
        let col = self.model.cursor().col;
        let last = self.model.column_count().saturating_sub(1);
        self.model.selection = crate::Selection::cell(CellPos::new(row, 0));
        self.model.selection.move_to(CellPos::new(row, last), true, self.model.row_count(), self.model.column_count());
        let n = self.model.revert_selection();
        let rows = self.model.row_count();
        self.model.selection = crate::Selection::cell(CellPos::new(row.min(rows.saturating_sub(1)), col));
        self.changed(cx);
        n
    }

    pub fn set_cell_text(&mut self, row: usize, col: usize, text: &str, cx: &mut Context<Self>) -> Result<bool, EditRejection> {
        let Some(src) = self.model.source_row(row) else {
            return Err(EditRejection::ReadOnlyGrid);
        };
        let unchanged = match self.model.overlay().inserted_cells(src).and_then(|c| c.get(col)) {
            Some(crate::CellInput::Default) => text.is_empty(),
            _ => col < self.model.column_count() && text == edit_text(&self.model.value_at(src, col)),
        };
        if unchanged {
            return Ok(false);
        }
        match self.model.set_text(row, col, text) {
            Ok(()) => {
                self.changed(cx);
                Ok(true)
            }
            Err(r) => {
                self.reject(r.clone(), cx);
                Err(r)
            }
        }
    }

    /// 화면 셀 하나를 값으로(레코드 보기의 NULL로). 규칙은 [`Self::set_cell_text`]와 같다.
    pub fn set_cell_value(&mut self, row: usize, col: usize, value: lumi_data::Value, cx: &mut Context<Self>) -> Result<(), EditRejection> {
        match self.model.set_value(row, col, value) {
            Ok(()) => {
                self.changed(cx);
                Ok(())
            }
            Err(r) => {
                self.reject(r.clone(), cx);
                Err(r)
            }
        }
    }

    /// 화면 셀 하나의 제출 전 변경을 되돌린다(새 행·지울 행은 그대로 — 행 전체 되돌리기는 그리드 명령). 되돌렸으면 참.
    pub fn revert_cell(&mut self, row: usize, col: usize, cx: &mut Context<Self>) -> bool {
        let Some(src) = self.model.source_row(row) else { return false };
        let o = self.model.overlay();
        if o.is_inserted(src) || o.is_deleted(src) || o.edited(src, col).is_none() {
            return false;
        }
        let keep = self.model.selection.clone();
        self.model.selection = crate::Selection::cell(CellPos::new(row, col));
        let n = self.model.revert_selection();
        self.model.selection = keep;
        if n > 0 {
            self.changed(cx);
        }
        n > 0
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus_handle.focus(window, cx);
    }

    // ── 내부: 이동 ──

    fn after_selection(&mut self, scroll_to_cursor: bool, cx: &mut Context<Self>) {
        if scroll_to_cursor {
            self.reveal_cursor();
        }
        cx.emit(GridEvent::SelectionChanged);
        cx.notify();
    }

    fn reveal_cursor(&mut self) {
        let l = &self.layout;
        if l.row_h <= 0.0 {
            return;
        }
        let pos = self.model.cursor();
        let top = pos.row as f32 * l.row_h;
        self.scroll_y = scroll_into_view(self.scroll_y, top, top + l.row_h, l.body_h() - SCROLLBAR);
        // 고정 열은 늘 보인다. 굴리는 열은 고정 영역 오른쪽에 보이게.
        if pos.col < l.edges.count() && pos.col >= l.frozen {
            self.scroll_x = scroll_into_view(
                self.scroll_x,
                l.edges.left(pos.col) - l.frozen_w,
                l.edges.right(pos.col) - l.frozen_w,
                l.scroll_view_w() - SCROLLBAR,
            );
        }
        self.clamp_scroll();
    }

    fn clamp_scroll(&mut self) {
        let l = &self.layout;
        self.scroll_x = clamp_scroll(self.scroll_x, l.scroll_content_w() + SCROLLBAR, l.scroll_view_w());
        self.scroll_y = clamp_scroll(self.scroll_y, l.content_h(self.model.row_count()) + SCROLLBAR, l.body_h());
    }

    fn move_by(&mut self, dr: isize, dc: isize, extend: bool, cx: &mut Context<Self>) {
        self.context = ContextTarget::default();
        // 그룹 머리 줄에서 ←: 접기(접혀 있으면 바깥 머리 줄로), →: 펴기(펴져 있으면 아래로)
        let row = self.model.cursor().row;
        if dr == 0 && dc != 0 && !extend
            && let Some(collapsed) = self.model.group_at(row).map(|g| g.collapsed)
        {
            match (dc < 0, collapsed) {
                (true, false) | (false, true) => {
                    self.set_group_collapsed(row, Some(dc < 0), cx);
                    return;
                }
                (true, true) => {
                    if let Some(parent) = self.model.parent_group_row(row) {
                        let col = self.model.cursor().col;
                        self.model.selection = crate::Selection::cell(CellPos::new(parent, col));
                    }
                    self.after_selection(true, cx);
                    return;
                }
                (false, false) => {
                    self.model.move_cursor(1, 0, false);
                    self.after_selection(true, cx);
                    return;
                }
            }
        }
        self.model.move_cursor(dr, dc, extend);
        self.after_selection(true, cx);
    }

    fn move_to(&mut self, row: Option<usize>, col: Option<usize>, extend: bool, cx: &mut Context<Self>) {
        self.context = ContextTarget::default();
        self.model.move_cursor_to(row, col, extend);
        self.after_selection(true, cx);
    }

    fn page(&self) -> isize {
        self.layout.page_rows() as isize
    }

    fn on_move_up(&mut self, _: &MoveUp, _: &mut Window, cx: &mut Context<Self>) {
        self.move_by(-1, 0, false, cx);
    }
    fn on_move_down(&mut self, _: &MoveDown, _: &mut Window, cx: &mut Context<Self>) {
        self.move_by(1, 0, false, cx);
    }
    fn on_move_left(&mut self, _: &MoveLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.move_by(0, -1, false, cx);
    }
    fn on_move_right(&mut self, _: &MoveRight, _: &mut Window, cx: &mut Context<Self>) {
        self.move_by(0, 1, false, cx);
    }
    fn on_select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        self.move_by(-1, 0, true, cx);
    }
    fn on_select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        self.move_by(1, 0, true, cx);
    }
    fn on_select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.move_by(0, -1, true, cx);
    }
    fn on_select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.move_by(0, 1, true, cx);
    }
    fn on_row_start(&mut self, _: &MoveRowStart, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(None, Some(0), false, cx);
    }
    fn on_row_end(&mut self, _: &MoveRowEnd, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(None, Some(usize::MAX), false, cx);
    }
    fn on_select_row_start(&mut self, _: &SelectRowStart, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(None, Some(0), true, cx);
    }
    fn on_select_row_end(&mut self, _: &SelectRowEnd, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(None, Some(usize::MAX), true, cx);
    }
    fn on_first(&mut self, _: &MoveFirst, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(Some(0), Some(0), false, cx);
    }
    fn on_last(&mut self, _: &MoveLast, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(Some(usize::MAX), Some(usize::MAX), false, cx);
    }
    fn on_select_first(&mut self, _: &SelectFirst, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(Some(0), Some(0), true, cx);
    }
    fn on_select_last(&mut self, _: &SelectLast, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(Some(usize::MAX), Some(usize::MAX), true, cx);
    }
    fn on_page_up(&mut self, _: &PageUp, _: &mut Window, cx: &mut Context<Self>) {
        let n = self.page();
        self.move_by(-n, 0, false, cx);
    }
    fn on_page_down(&mut self, _: &PageDown, _: &mut Window, cx: &mut Context<Self>) {
        let n = self.page();
        self.move_by(n, 0, false, cx);
    }
    fn on_select_page_up(&mut self, _: &SelectPageUp, _: &mut Window, cx: &mut Context<Self>) {
        let n = self.page();
        self.move_by(-n, 0, true, cx);
    }
    fn on_select_page_down(&mut self, _: &SelectPageDown, _: &mut Window, cx: &mut Context<Self>) {
        let n = self.page();
        self.move_by(n, 0, true, cx);
    }
    fn on_select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        let (rows, cols) = (self.model.row_count(), self.model.column_count());
        self.model.selection.select_all(rows, cols);
        self.after_selection(false, cx);
    }
    fn on_copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        self.copy_to_clipboard(&CopyFormat::Tsv, false, cx);
    }

    // ── 내부: 마우스 ──

    /// 창 좌표 → 본문 셀(범위 밖이면 가장자리로 자른다).
    fn cell_at(&self, x: f32, y: f32) -> CellPos {
        let l = &self.layout;
        let rows = self.model.row_count();
        let cols = self.model.column_count();
        let cy = (y - l.body_y() + self.scroll_y).max(0.0);
        let row = ((cy / l.row_h.max(1.0)) as usize).min(rows.saturating_sub(1));
        let cx = l.content_x(x, self.scroll_x).clamp(0.0, (l.edges.total() - 0.5).max(0.0));
        let col = l.edges.column_at(cx).unwrap_or(cols.saturating_sub(1));
        CellPos::new(row, col)
    }

    fn mouse_down(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.blob_hover_close(cx);
        // 편집 중이면 먼저 확정한다(형식 오류면 그대로 둔다)
        if self.editor.is_some() && !self.commit_edit(CommitMove::Stay, false, window, cx) {
            return;
        }
        self.focus_handle.focus(window, cx);
        let (x, y) = (f32::from(e.position.x), f32::from(e.position.y));
        let l = self.layout.clone();
        let rows = self.model.row_count();
        let cols = self.model.column_count();
        let extend = e.modifiers.shift;
        let left = e.button == MouseButton::Left;
        self.context = ContextTarget::default();

        // 스크롤 막대
        if left {
            let (vx, vy, vlen) = l.vbar_track();
            if x >= vx && y >= vy && y < l.body_y() + l.body_h()
                && let Some((pos, len)) = scrollbar_thumb(self.scroll_y, l.content_h(rows) + SCROLLBAR, l.body_h(), vlen, THUMB_MIN)
            {
                if y >= vy + pos && y <= vy + pos + len {
                    self.drag = Some(Drag::VThumb { start: y, scroll: self.scroll_y, thumb: len });
                } else {
                    // 막대 빈 곳: 한 화면
                    let dir = if y < vy + pos { -1.0 } else { 1.0 };
                    self.scroll_y += dir * l.body_h();
                    self.clamp_scroll();
                }
                cx.notify();
                return;
            }
            let (hx, hy, hlen) = l.hbar_track();
            if y >= hy && y < l.body_y() + l.body_h() && x >= hx
                && let Some((pos, len)) = scrollbar_thumb(self.scroll_x, l.scroll_content_w() + SCROLLBAR, l.scroll_view_w(), hlen, THUMB_MIN)
            {
                if x >= hx + pos && x <= hx + pos + len {
                    self.drag = Some(Drag::HThumb { start: x, scroll: self.scroll_x, thumb: len });
                } else {
                    let dir = if x < hx + pos { -1.0 } else { 1.0 };
                    self.scroll_x += dir * l.scroll_view_w();
                    self.clamp_scroll();
                }
                cx.notify();
                return;
            }
        }

        self.header_press = None;
        // 그룹 막대: 칩 × = 그 그룹 열 빼기, 칩 몸 = 누르고 놓으면 방향 뒤집기·옆으로 끌면 순서 바꾸기
        if y < l.header_y() {
            if left && let Some((index, chip)) = self.chips.iter().enumerate().find(|(_, c)| c.contains(x, y)).map(|(i, c)| (i, c.clone())) {
                if x >= chip.close_x {
                    self.model.remove_group_column(chip.col);
                    self.view_changed(cx);
                } else {
                    self.chip_drag = Some(ChipDrag { index, start_x: x, x, moved: false });
                    self.drag = Some(Drag::Chip);
                }
            }
            return;
        }
        let in_header = y < l.body_y();
        let in_gutter = x < l.body_x();
        if cols == 0 {
            return;
        }
        if y >= l.body_y() + l.body_h() {
            // 푸터(합계 줄): 열 칸을 누르면(왼쪽·오른쪽) 그 열의 푸터 집계 메뉴
            if l.footer_h > 0.0 && y < l.body_y() + l.body_h() + l.footer_h && !in_gutter
                && let Some(col) = l.edges.column_at(l.content_x(x, self.scroll_x))
                && !self.model.is_column_hidden(col)
            {
                self.context = ContextTarget { header: false, column: Some(col), footer: true };
                if left {
                    self.open_footer_menu(e.position, window, cx);
                }
            }
            return;
        }
        if in_header && in_gutter {
            if left {
                self.model.selection.select_all(rows, cols);
                self.after_selection(false, cx);
            }
            return;
        }
        if in_header {
            let content_x = l.content_x(x, self.scroll_x);
            if left && let Some(col) = l.edges.edge_near(content_x, EDGE_GRIP) {
                if e.click_count >= 2 {
                    self.model.fit_column(col, &self.rules);
                    self.drag = None;
                } else {
                    self.drag = Some(Drag::Resize { col, start_x: x, start_w: self.model.widths()[col] });
                }
                cx.notify();
                return;
            }
            let Some(col) = l.edges.column_at(content_x) else {
                return;
            };
            if left && self.header_tools && content_x >= l.edges.right(col) - SORT_ZONE {
                let sort = next_sort(self.model.sort(), col);
                self.model.set_sort(sort);
                self.totals = None;
                cx.emit(GridEvent::SortChanged(sort));
                cx.notify();
                return;
            }
            if left
                && self.header_tools
                && content_x >= l.edges.right(col) - SORT_ZONE - FILTER_ZONE
                && l.edges.right(col) - l.edges.left(col) >= SORT_ZONE + FILTER_ZONE + 24.0
            {
                cx.emit(GridEvent::FilterRequested(col));
                return;
            }
            if !left {
                self.context = ContextTarget { header: true, column: Some(col), footer: false };
            }
            if !left && self.model.selection_rect().cols.contains(&col) && rows > 0 {
                return; // 오른쪽 단추: 선택 안이면 그대로
            }
            self.model.selection.click_column(col, extend);
            if left {
                self.drag = Some(Drag::Columns);
                // 위로 끌면 그룹 막대에 놓는 끌기(G3)
                if self.header_tools {
                    self.header_press = Some((col, y));
                }
            }
            self.after_selection(false, cx);
            return;
        }
        if rows == 0 {
            return;
        }
        let pos = self.cell_at(x, y);
        if y - l.body_y() + self.scroll_y >= l.content_h(rows) && !in_gutter {
            return; // 마지막 행 아래 빈 곳
        }
        if in_gutter {
            if !left && self.model.selection_rect().rows.contains(&pos.row) {
                return;
            }
            self.model.selection.click_row(pos.row, extend);
            if left {
                self.drag = Some(Drag::Rows);
            }
        } else if self.model.group_at(pos.row).is_some() {
            // 그룹 머리 줄: 고르기, 펼침 표시(▸/▾)·두 번 누르기 = 접기·펴기
            let depth = self.model.group_at(pos.row).map_or(0, |g| g.depth);
            let indent = l.group_indent(self.rules.char_width.max(1.0));
            let glyph_end = l.body_x() + (depth + 1) as f32 * indent + CELL_PAD;
            if !left {
                self.context = ContextTarget { header: false, column: Some(pos.col), footer: false };
                if self.model.selection_rect().rows.contains(&pos.row) {
                    return;
                }
            }
            self.model.selection.click(pos, extend);
            let on_glyph = x < glyph_end;
            if left && !extend && ((on_glyph && e.click_count == 1) || (!on_glyph && e.click_count >= 2)) {
                self.drag = None;
                self.set_group_collapsed(pos.row, None, cx);
                return;
            }
            if left {
                self.drag = Some(Drag::Cells);
            }
        } else {
            if !left {
                self.context = ContextTarget { header: false, column: Some(pos.col), footer: false };
            }
            if !left && self.model.is_selected(pos.row, pos.col) {
                return;
            }
            self.model.selection.click(pos, extend);
            if left {
                self.drag = Some(Drag::Cells);
            }
            if left && e.click_count >= 2 && !extend {
                self.drag = None;
                self.after_selection(false, cx);
                // 편집할 수 있으면 편집, 아니면(읽기 전용·잘린 값·바이너리) 앱이 값 보기를 연다
                if self.model.can_edit(pos.row, pos.col).is_ok() {
                    self.start_edit(None, window, cx);
                } else {
                    cx.emit(GridEvent::CellActivated(pos));
                }
                return;
            }
        }
        self.after_selection(false, cx);
    }

    fn mouse_move(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(drag) = self.drag else {
            return;
        };
        if e.pressed_button != Some(MouseButton::Left) {
            self.drag = None;
            self.header_press = None;
            let chip = self.chip_drag.take().is_some_and(|d| d.moved);
            if self.group_drag.take().is_some() || chip {
                cx.notify();
            }
            return;
        }
        let (x, y) = (f32::from(e.position.x), f32::from(e.position.y));
        let l = self.layout.clone();
        let rows = self.model.row_count();
        match drag {
            Drag::Resize { col, start_x, start_w } => {
                self.model.set_width(col, start_w + (x - start_x), &self.rules);
            }
            Drag::VThumb { start, scroll, thumb } => {
                let (_, _, track) = l.vbar_track();
                self.scroll_y = scroll + thumb_drag_to_scroll(y - start, l.content_h(rows) + SCROLLBAR, l.body_h(), track, thumb);
                self.clamp_scroll();
            }
            Drag::HThumb { start, scroll, thumb } => {
                let (_, _, track) = l.hbar_track();
                self.scroll_x = scroll + thumb_drag_to_scroll(x - start, l.scroll_content_w() + SCROLLBAR, l.scroll_view_w(), track, thumb);
                self.clamp_scroll();
            }
            Drag::Chip => {
                if let Some(d) = self.chip_drag.as_mut() {
                    d.x = x;
                    d.moved |= (x - d.start_x).abs() > 4.0;
                }
            }
            Drag::Columns if self.header_press.is_some() && self.group_drag_update(x, y, &l) => {}
            Drag::Cells | Drag::Rows | Drag::Columns => {
                // 본문 밖으로 끌면 그쪽으로 스크롤한다.
                if y < l.body_y() {
                    self.scroll_y -= l.row_h;
                } else if y > l.body_y() + l.body_h() {
                    self.scroll_y += l.row_h;
                }
                if x < l.body_x() && !matches!(drag, Drag::Rows) {
                    self.scroll_x -= 20.0;
                } else if x > l.body_x() + l.body_w() {
                    self.scroll_x += 20.0;
                }
                self.clamp_scroll();
                let pos = self.cell_at(x.max(l.body_x()), y.max(l.body_y()));
                let cur = self.model.cursor();
                let pos = match drag {
                    Drag::Rows => CellPos::new(pos.row, cur.col),
                    Drag::Columns => CellPos::new(cur.row, pos.col),
                    _ => pos,
                };
                if pos != cur {
                    self.model.selection.drag_to(pos);
                    cx.emit(GridEvent::SelectionChanged);
                }
            }
        }
        cx.notify();
    }

    /// 머리글 끌기 중: 누른 자리보다 머리글 반 높이 넘게 위로 가면 그룹 끌기(그룹 막대가 나타난다), 본문까지
    /// 내려오면 다시 열 고르기. 그룹 끌기 중이면 `true`(열 고르기를 하지 않는다).
    fn group_drag_update(&mut self, x: f32, y: f32, l: &Layout) -> bool {
        let Some((col, press_y)) = self.header_press else { return false };
        let up = y < press_y - l.header_h / 2.0;
        if self.group_drag.is_some() {
            if y >= l.body_y() {
                self.group_drag = None;
                return false;
            }
            self.group_drag = Some((col, x, y));
            return true;
        }
        if up && !self.model.group_columns().contains(&col) {
            self.group_drag = Some((col, x, y));
            return true;
        }
        false
    }

    /// 마우스를 놓았다. 그룹 끌기였고 머리글 위에서 놓았으면 그 열로 그룹화한다. 끌던 것이 있었으면 `true`.
    fn end_drag(&mut self, e: &MouseUpEvent, cx: &mut Context<Self>) -> bool {
        let was = self.drag.take().is_some();
        self.header_press = None;
        if let Some(d) = self.chip_drag.take() {
            self.editor = None;
            match (d.moved, self.chips.get(d.index).map(|c| c.col)) {
                (false, Some(col)) => {
                    self.model.toggle_group_dir(col);
                }
                (true, Some(_)) => {
                    let to = chip_drop_index(&self.chips, d.index, f32::from(e.position.x));
                    self.model.move_group_column(d.index, to);
                }
                _ => {}
            }
            self.view_changed(cx);
            return was;
        }
        if let Some((col, _, _)) = self.group_drag.take() {
            if f32::from(e.position.y) < self.layout.header_y() {
                self.editor = None;
                self.model.add_group_column(col);
                self.view_changed(cx);
            } else {
                cx.notify();
            }
        } else if was {
            cx.notify();
        }
        was
    }

    fn scroll_wheel(&mut self, e: &ScrollWheelEvent, cx: &mut Context<Self>) {
        let line = px(self.layout.row_h.max(16.0));
        let mut d = gpui_kit::component::wheel_lines::scaled_pixel_delta(&e.delta, line);
        if e.modifiers.shift && d.x == px(0.) {
            d = point(d.y, d.x);
        }
        self.scroll_x -= f32::from(d.x);
        self.scroll_y -= f32::from(d.y);
        self.clamp_scroll();
        cx.notify();
    }
}

impl Render for DataGrid {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let editor = self.render_editor(cx);
        let blob_preview = self.render_blob_preview(window, cx);
        let root = div()
            .id("lumi-grid")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .size_full()
            .relative()
            .overflow_hidden()
            .on_action(cx.listener(Self::on_move_up))
            .on_action(cx.listener(Self::on_move_down))
            .on_action(cx.listener(Self::on_move_left))
            .on_action(cx.listener(Self::on_move_right))
            .on_action(cx.listener(Self::on_select_up))
            .on_action(cx.listener(Self::on_select_down))
            .on_action(cx.listener(Self::on_select_left))
            .on_action(cx.listener(Self::on_select_right))
            .on_action(cx.listener(Self::on_row_start))
            .on_action(cx.listener(Self::on_row_end))
            .on_action(cx.listener(Self::on_select_row_start))
            .on_action(cx.listener(Self::on_select_row_end))
            .on_action(cx.listener(Self::on_first))
            .on_action(cx.listener(Self::on_last))
            .on_action(cx.listener(Self::on_select_first))
            .on_action(cx.listener(Self::on_select_last))
            .on_action(cx.listener(Self::on_page_up))
            .on_action(cx.listener(Self::on_page_down))
            .on_action(cx.listener(Self::on_select_page_up))
            .on_action(cx.listener(Self::on_select_page_down))
            .on_action(cx.listener(Self::on_select_all))
            .on_action(cx.listener(Self::on_copy))
            .on_action(cx.listener(Self::on_start_edit))
            .on_action(cx.listener(Self::on_commit_edit))
            .on_action(cx.listener(Self::on_commit_next))
            .on_action(cx.listener(Self::on_commit_prev))
            .on_action(cx.listener(Self::on_cancel_edit))
            .on_action(cx.listener(Self::on_enter_key))
            .on_action(cx.listener(Self::on_set_null))
            .on_action(cx.listener(Self::on_set_default))
            .on_action(cx.listener(Self::on_insert_row))
            .on_action(cx.listener(Self::on_delete_rows))
            .on_action(cx.listener(Self::on_duplicate_rows))
            .on_action(cx.listener(Self::on_revert_selected))
            .on_action(cx.listener(Self::on_revert_all))
            .on_action(cx.listener(Self::on_paste))
            // 편집 메뉴의 표준 편집 액션(입력란 것, 앱 메뉴가 초점에 보낸다)도 그리드 동작으로(docs/88 F11).
            // 셀 편집기 안에서는 편집기가 먼저 받는다.
            .on_action(cx.listener(|g, _: &gpui_kit::component::input::Copy, w, cx| g.on_copy(&Copy, w, cx)))
            .on_action(cx.listener(|g, _: &gpui_kit::component::input::Paste, w, cx| g.on_paste(&Paste, w, cx)))
            .on_action(cx.listener(|g, _: &gpui_kit::component::input::SelectAll, w, cx| g.on_select_all(&SelectAll, w, cx)))
            .on_key_down(cx.listener(Self::on_key_down))
            .capture_key_down(cx.listener(|g, _: &KeyDownEvent, _, cx| g.blob_hover_close(cx)))
            .child(
                canvas(
                    {
                        let entity = entity.clone();
                        move |bounds, window, cx| prepaint(&entity, bounds, window, cx)
                    },
                    move |bounds, frame, window, cx| paint(&entity, bounds, frame, window, cx),
                )
                .size_full(),
            )
            .children(editor)
            .children(blob_preview)
            .children(self.footer_menu.as_ref().map(|(menu, position, _)| {
                deferred(anchored().position(*position).snap_to_window_with_margin(lumi_theme::layout::pad_x(cx)).child(menu.clone()))
                    .with_priority(gpui_kit::base::POPUP_PRIORITY)
            }));
        match self.menu.clone() {
            Some(menu) => root
                .context_menu(move |m, window, cx| menu(m, window, cx))
                .into_any_element(),
            None => root.into_any_element(),
        }
    }
}

// ── 입력기(IME): 조합으로 셀 편집 시작 ──
//
// 그리드에 초점이 있고 편집기가 없을 때 그리드가 입력 처리기를 건다(그래야 OS 가 입력기를 켠다). 한글처럼 조합으로 시작하는
// 글자는 키 누름(`on_key_down`)에 글자가 없어 편집을 열지 못했다(그래서 F2 를 먼저 눌러야 했다) — 첫 조합
// (`replace_and_mark_text_in_range`)에서 편집기를 열고 조합을 넘긴다. 편집기가 그려져 제 처리기를 걸기 전까지(다음 그리기)
// 그리드 처리기로 오는 조합·글자는 모두 편집기 것이므로 그대로 넘긴다. 영문 첫 글자는 키 누름이 편집을 열며 전파를 멈춰
// 플랫폼이 글자 메시지를 다시 보내지 않는다(두 번 들어가지 않는다).

impl DataGrid {
    /// 조합·글자를 넘길 편집기.
    fn ime_target(&self) -> Option<Entity<TextareaState>> {
        self.editor.as_ref().map(|e| e.state.clone())
    }

    /// 입력기 위치(커서 셀).
    fn cursor_cell_bounds(&self) -> Option<Bounds<Pixels>> {
        let l = &self.layout;
        let cur = self.model.cursor();
        if l.row_h <= 0.0 || cur.col >= l.edges.count() {
            return None;
        }
        let x = l.col_x(cur.col, self.scroll_x);
        let y = l.body_y() + cur.row as f32 * l.row_h - self.scroll_y;
        Some(rect_b(x, y, l.edges.right(cur.col) - l.edges.left(cur.col), l.row_h))
    }
}

impl EntityInputHandler for DataGrid {
    fn text_for_range(&mut self, range: std::ops::Range<usize>, adjusted: &mut Option<std::ops::Range<usize>>, window: &mut Window, cx: &mut Context<Self>) -> Option<String> {
        let s = self.ime_target()?;
        s.update(cx, |s, cx| s.text_for_range(range, adjusted, window, cx))
    }

    fn selected_text_range(&mut self, ignore_disabled: bool, window: &mut Window, cx: &mut Context<Self>) -> Option<UTF16Selection> {
        match self.ime_target() {
            Some(s) => s.update(cx, |s, cx| s.selected_text_range(ignore_disabled, window, cx)),
            None => Some(UTF16Selection { range: 0..0, reversed: false }),
        }
    }

    fn marked_text_range(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<std::ops::Range<usize>> {
        let s = self.ime_target()?;
        s.update(cx, |s, cx| s.marked_text_range(window, cx))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(s) = self.ime_target() {
            s.update(cx, |s, cx| s.unmark_text(window, cx));
        }
    }

    fn replace_text_in_range(&mut self, range: Option<std::ops::Range<usize>>, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        // 확정 글·글자: 편집기가 있으면 그리로. 편집기가 없을 때 오는 글(키 누름이 처리하지 않은 글자)은 그 글로 편집을 연다.
        if let Some(s) = self.ime_target() {
            s.update(cx, |s, cx| s.replace_text_in_range(range, text, window, cx));
            return;
        }
        if self.editor.is_none() && self.model.accepts_edits() && !text.is_empty() && !text.chars().any(char::is_control) {
            self.start_edit(Some(text.to_string()), window, cx);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<std::ops::Range<usize>>,
        text: &str,
        selected: Option<std::ops::Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editor.is_none() {
            if !self.model.accepts_edits() || text.is_empty() {
                return;
            }
            self.start_edit(Some(String::new()), window, cx);
            if self.editor.is_none() {
                return; // 편집할 수 없는 셀(거절은 이미 알렸다)
            }
            // 처음 조합: 빈 편집기에 그대로(그리드 쪽 범위는 뜻이 없다)
            if let Some(s) = self.ime_target() {
                s.update(cx, |s, cx| s.replace_and_mark_text_in_range(None, text, selected, window, cx));
            }
            return;
        }
        if let Some(s) = self.ime_target() {
            s.update(cx, |s, cx| s.replace_and_mark_text_in_range(range, text, selected, window, cx));
        }
    }

    fn bounds_for_range(&mut self, _: std::ops::Range<usize>, _: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        self.cursor_cell_bounds()
    }

    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }

    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        self.model.accepts_edits()
    }
}

impl DataGrid {
    /// 셀 편집기: 커서 셀 위(그리드 안 좌표), 너비는 셀 이상(최소 160px), 아래로 늘어난다. 오류 문구는 아래 줄.
    fn render_editor(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let e = self.editor.as_ref()?;
        let hint = e.row_hint.get();
        let row = if self.model.order().get(hint) == Some(&e.src) { hint } else { self.model.view_row(e.src)? };
        e.row_hint.set(row);
        let l = &self.layout;
        if l.row_h <= 0.0 || e.col >= l.edges.count() {
            return None;
        }
        let x = l.col_x(e.col, self.scroll_x) - l.origin.0;
        let y = l.header_h + row as f32 * l.row_h - self.scroll_y;
        let w = (l.edges.right(e.col) - l.edges.left(e.col)).max(160.0);
        let tokens = lumi_theme::tokens(mode(cx));
        let ring = hsla(tokens.semantic.focus.ring);
        let bg = hsla(tokens.component.grid.bg);
        let danger = hsla(tokens.semantic.status.error.fg);
        let theme = cx.theme();
        let font_family = crate::display::cell_font_family(cx);
        let font_family_inner = font_family.clone();
        let font_size = theme.mono_font_size;
        let small = lumi_theme::small_font_size(cx);
        let border = if e.error.is_some() { danger } else { ring };
        Some(
            div()
                .absolute()
                .left(px(x.max(l.gutter_w)))
                .top(px(y.max(l.header_h)))
                .w(px(w))
                .key_context(EDITOR_CONTEXT)
                .child(
                    div()
                        .min_h(px(l.row_h))
                        .bg(bg)
                        .border_1()
                        .border_color(border)
                        .font_family(font_family)
                        .text_size(font_size)
                        // Textarea(Input)는 자기 크기(text_sm = UI)를 다시 거므로 고정폭 크기를 Textarea 에 직접 건다.
                        .child(
                            Textarea::new(&e.state)
                                .appearance(false)
                                .bordered(false)
                                .font_family(font_family_inner)
                                .text_size(font_size),
                        ),
                )
                .when_some(e.error.clone(), |d, err| {
                    d.child(
                        div()
                            .px_1()
                            .bg(bg)
                            .border_1()
                            .border_color(danger)
                            .text_color(danger)
                            .text_size(small)
                            .child(err),
                    )
                })
                .into_any_element(),
        )
    }
}

// ── 그리기 ──────────────────────────────────────────────

fn mode(cx: &App) -> lumi_theme::Mode {
    if cx.theme().mode.is_dark() {
        lumi_theme::Mode::Dark
    } else {
        lumi_theme::Mode::Light
    }
}

/// 테마 색 → `Hsla`(공용 변환, docs/32 T7).
fn hsla(c: lumi_theme::Color) -> Hsla {
    lumi_theme::hsla(c)
}

struct Frame {
    hitbox: Hitbox,
    edge_hitboxes: Vec<Hitbox>,
}

/// 배치를 계산해 그리드에 남기고(마우스 처리에 쓴다) 맞힘 상자를 넣는다. 처음 그릴 때 자동 열 너비를 정한다.
fn prepaint(entity: &Entity<DataGrid>, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> Frame {
    let theme = cx.theme();
    let mono = font(crate::display::cell_font_family(cx));
    let ui = font(theme.font_family.clone());
    let mono_size = theme.mono_font_size;
    let ui_size = lumi_theme::ui_font_size(cx);
    // 실제 글꼴(대체 글꼴 포함)로 모양을 만들어 한 칸 너비를 잰다.
    let measure = |text: &str, font: &Font, size: Pixels, window: &mut Window| {
        let run = TextRun {
            len: text.len(),
            font: font.clone(),
            color: Hsla::default(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        f32::from(window.text_system().shape_line(text.to_string().into(), size, &[run], None).width())
            / text.chars().count() as f32
    };
    let char_w = measure("0123456789abcdefghij", &mono, mono_size, window).max(1.0);
    // 행 번호는 작은 글씨로 그리므로 번호 칸 폭도 그 크기의 숫자 폭으로 잰다(4·5자리에서도 잘리지 않게)
    let gutter_digit_w = measure("0123456789", &mono, lumi_theme::small_font_size(cx), window).max(1.0);
    let header_char_w = measure("abcdefghij_klmnopqrst", &FontWeight::SEMIBOLD.apply(&ui), ui_size, window).max(1.0);
    let tokens = lumi_theme::tokens(mode(cx));
    let row_h = (tokens.metrics.size.row_height_compact).max(f32::from(mono_size) * 1.6).round();
    let header_h = (row_h + 4.0).max(f32::from(ui_size) * 1.9).round();
    // 그룹 막대(G3): 그룹이 있거나 머리글을 위로 끌고 있을 때만. 칩 = 열 이름 + ×.
    let (bar_on, chip_labels) = {
        let g = entity.read(cx);
        let names: Vec<(usize, String, SortDir)> = g
            .model
            .group_columns()
            .iter()
            .map(|&c| (c, g.model.columns().get(c).map(|c| c.name.clone()).unwrap_or_default(), g.model.group_dir(c)))
            .collect();
        (g.group_bar_visible(), names)
    };
    // 칩 높이(`layout::chip_h`) + 위·아래 여백 2px 씩 + 아래 구분선 1px (여백이 위 2·아래 1로 치우치던 것을 맞춘다)
    let chip_h = lumi_theme::layout::chip_h(cx).as_f32();
    let chip_text = lumi_theme::small_font_size(cx);
    let group_bar_h = if bar_on { chip_h + 5.0 } else { 0.0 };
    let chip_widths: Vec<f32> = chip_labels.iter().map(|(_, n, _)| if n.is_empty() { 0.0 } else { measure(n, &ui, chip_text, window) * n.chars().count() as f32 })
        .collect();

    let (auto_numbers, time_zone) = {
        let d = crate::display::display(cx);
        (d.auto_numbers, d.time_zone)
    };
    let edge_hitboxes = entity.update(cx, |g, _| {
        // 숫자 자동 서식(설정 > 그리드): 바뀌면 자동 너비 숫자 열을 다시 잰다
        g.model.set_auto_numbers(auto_numbers);
        // 표시 시간대(설정 > 그리드): 바뀌면 자동 너비 시간대 열을 다시 잰다
        g.model.set_time_zone(time_zone);
        g.rules.char_width = char_w;
        g.rules.header_char_width = header_char_w;
        g.rules.padding = CELL_PAD * 2.0 + 4.0;
        g.rules.header_extra = if g.header_tools { SORT_ZONE + FILTER_ZONE } else { 0.0 };
        if g.model.needs_auto_size() {
            let rules = g.rules;
            g.model.auto_size(&rules, false);
        }
        let last_row = g.row_number_offset + g.model.row_count();
        let mut digits = last_row.max(1).to_string().len().max(2);
        // 푸터가 보이면 행 번호 칸에 보이는 행 수(거름: 보이는/읽은)가 들어가게 넓힌다
        if g.totals_on {
            digits = digits.max(gutter_footer_text(&g.footer_data()).chars().count());
        }
        let gutter_w = if g.row_numbers { (digits as f32 * gutter_digit_w + 14.0).ceil() } else { 0.0 };
        let edges = ColumnEdges::new(&g.model.layout_widths());
        // 고정 열이 본문의 3/4 를 넘으면 굴릴 자리가 없으므로 고정을 쉰다(창을 넓히면 다시 고정)
        let body_w = (f32::from(bounds.size.width) - gutter_w).max(0.0);
        let mut frozen = g.model.frozen();
        if edges.left(frozen) > body_w * 0.75 {
            frozen = 0;
        }
        g.layout = Layout {
            origin: (f32::from(bounds.origin.x), f32::from(bounds.origin.y)),
            size: (f32::from(bounds.size.width), f32::from(bounds.size.height)),
            header_h,
            row_h,
            gutter_w,
            footer_h: if g.totals_on { row_h } else { 0.0 },
            group_bar_h,
            frozen_w: edges.left(frozen),
            frozen,
            edges,
        };
        // 그룹 막대 칩 자리
        let (ox, oy) = g.layout.origin;
        let close_w = (chip_h * 0.75).round();
        // 방향 표시(▲/▼) 자리: 머리글 정렬 표시와 같은 작은 글씨 한 칸 + 여백
        let dir_w = (chip_h * 0.6).round();
        let mut x = ox + CELL_PAD;
        g.chips = chip_labels
            .iter()
            .zip(&chip_widths)
            .map(|((col, name, dir), w)| {
                let w = (CHIP_PAD + dir_w + w + CHIP_PAD + close_w).ceil();
                let chip = GroupChip { col: *col, dir: *dir, rect: (x, oy + 2.0, w, chip_h), close_x: x + w - close_w, label: name.clone().into() };
                x += w + char_w * 1.5;
                chip
            })
            .collect();
        g.clamp_scroll();
        if std::mem::take(&mut g.reveal_pending) {
            g.reveal_cursor();
        }
        // 머리글 경계 손잡이(커서 모양). 고정 영역 뒤로 굴러 들어간 경계는 뺀다.
        let l = &g.layout;
        l.visible_cols(g.scroll_x)
            .into_iter()
            .filter_map(|c| {
                let x = l.col_x(c, g.scroll_x) + l.edges.right(c) - l.edges.left(c);
                let hidden_under_frozen = c >= l.frozen && x < l.body_x() + l.frozen_w;
                (x <= l.origin.0 + l.size.0 && !hidden_under_frozen).then(|| {
                    Bounds::new(point(px(x - EDGE_GRIP), px(l.header_y())), size(px(EDGE_GRIP * 2.0), px(l.header_h)))
                })
            })
            .collect::<Vec<_>>()
    });
    let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
    let edge_hitboxes = edge_hitboxes
        .into_iter()
        .map(|b| window.insert_hitbox(b, HitboxBehavior::Normal))
        .collect();
    Frame { hitbox, edge_hitboxes }
}

/// 그릴 머리글 하나.
struct HeaderPaint {
    bounds: Bounds<Pixels>,
    name: SharedString,
    type_label: SharedString,
    sort: Option<SortDir>,
    selected: bool,
    /// 필터가 걸린 열(깔때기를 진하게).
    filtered: bool,
    frozen: bool,
}

/// 그릴 셀 하나.
struct CellPaint {
    bounds: Bounds<Pixels>,
    text: SharedString,
    color: Hsla,
    align: Align,
    /// 지운 행: 줄 긋기.
    strike: bool,
    /// 머리글 행([`DataGrid::set_heading_rows`]): 굵게.
    bold: bool,
    /// 고정 열(굴리지 않는 영역에 그린다).
    frozen: bool,
    /// 바이너리 셀: 글 대신 그릴 종류 아이콘(화면 행, 열, 자산 경로).
    icon: Option<(usize, usize, &'static str)>,
}

/// 그릴 그룹 머리 줄 하나(G3).
struct GroupPaint {
    y: f32,
    /// 들여쓴 왼쪽 x(펼침 표시 자리).
    x: f32,
    glyph: &'static str,
    label: SharedString,
    selected: bool,
    depth: usize,
    /// 트리 연결선(같은 부모 아래 마지막 형제, 지나가는 조상 세로선 비트).
    last: bool,
    through: u64,
}

/// 그룹 머리 줄 하나의 트리 연결선 사각형(x, y, 폭, 높이; 1px 선).
///
/// - 깊이 `d` 줄: 부모 펼침 표시 가운데 x(`x0 + (d-1)·indent + gc`)에서 세로선(위 끝 → 가운데, 마지막 형제가 아니면 아래 끝까지)
///   + 가운데 높이에서 자기 펼침 표시 앞까지 가로선(`└`/`├`).
/// - 조상 깊이 `a`(1 ≤ a < d)의 세로선이 이 줄을 지나면(`through` 비트 `a`) 그 x 에 줄 높이만큼 세로선(`│`).
/// - 모두 이 줄의 들여쓰기 칸(`x0 .. x0 + d·indent + gc`) 안이라 이름 글자와 겹치지 않는다.
///   데이터 행은 들여쓰지 않으므로(첫 열 글자가 본문 왼쪽 끝에서 시작) 데이터 행 구간에는 그리지 않는다.
/// `x0` = 본문 왼쪽, `gc` = 들여쓰기 칸 안 펼침 표시 가운데, `gap` = 펼침 표시 반 폭 + 여백.
/// 펼침 표시(▸/▾)의 들여쓰기 칸 안 가운데: 표시는 `(x, indent + CELL_PAD)` 칸 가운데에 그려진다(`paint_text`가 좌우 CELL_PAD 를 둔다).
fn glyph_center(indent: f32) -> f32 {
    (indent + CELL_PAD) / 2.0
}

/// 가로선 끝과 펼침 표시 사이(표시 반 폭 + 2px).
fn glyph_gap(small: f32) -> f32 {
    small * 0.35 + 2.0
}

/// 그룹 트리 연결선 색: 그리드 보조 글자색(NULL 글자와 같은 흐린 색, 테마를 따른다).
pub fn tree_line_color(cx: &App) -> Hsla {
    hsla(lumi_theme::tokens(mode(cx)).component.grid.null_fg)
}

fn tree_line_rects(depth: usize, last: bool, through: u64, x0: f32, y: f32, row_h: f32, indent: f32, gc: f32, gap: f32) -> Vec<(f32, f32, f32, f32)> {
    if depth == 0 {
        return Vec::new();
    }
    let line_x = |a: usize| (x0 + (a - 1) as f32 * indent + gc).floor();
    let mut out = Vec::with_capacity(depth + 1);
    for a in 1..depth.min(64) {
        if through & (1u64 << a) != 0 {
            out.push((line_x(a), y, 1.0, row_h));
        }
    }
    let x = line_x(depth);
    let mid = (y + row_h / 2.0).floor();
    out.push((x, y, 1.0, if last { mid - y + 1.0 } else { row_h }));
    let end = (x0 + depth as f32 * indent + gc - gap).floor();
    if end > x + 1.0 {
        out.push((x + 1.0, mid, end - x - 1.0, 1.0));
    }
    out
}

/// 푸터 행 번호 칸 글: 보이는 행 수(거르기를 했으면 `보이는/읽은`), 앞쪽만 셌으면 `…`.
fn gutter_footer_text(f: &crate::FooterData) -> String {
    let mut s = if f.filtered { format!("{}/{}", f.shown, f.loaded) } else { f.shown.to_string() };
    if !f.complete {
        s.push('…');
    }
    s
}

/// 정수 개수를 천 단위 쉼표로.
fn count_text(n: usize) -> String {
    crate::AutoNumber { decimals: 0 }.format(&lumi_data::Value::Int(n as i64)).unwrap_or_else(|| n.to_string())
}

/// 푸터 칸 값 글(집계가 없거나 값이 없으면 `None`). 숫자는 열 숫자 서식을 따른다.
fn footer_text(cell: &crate::FooterCell, m: &GridModel, col: usize, agg: crate::FooterAgg) -> Option<String> {
    use crate::FooterAgg as A;
    match agg {
        A::None => None,
        A::Count => Some(count_text(cell.total.count)),
        A::Sum => total_text(&cell.total, m, col),
        A::Avg => group_agg_text(&cell.total, m, col, crate::group::GroupAggregate::Avg).map(|t| t.trim_start_matches(crate::group::GroupAggregate::Avg.prefix()).to_string()),
        A::Min => cell.min.as_ref().map(|v| m.value_text(v, col)),
        A::Max => cell.max.as_ref().map(|v| m.value_text(v, col)),
        A::Distinct => cell.distinct.map(|n| if cell.distinct_partial { format!("{}…", count_text(n)) } else { count_text(n) }),
    }
}

/// 푸터 칸 하나(그리기).
struct FooterPaint {
    bounds: Bounds<Pixels>,
    label: SharedString,
    symbol: SharedString,
    value: SharedString,
    frozen: bool,
}

/// 합계 줄 값을 셀 글자로: 숫자가 있으면 합계(정수 열은 정수), 없으면 빈 칸.
/// 열의 숫자 서식(사용자·앱 기본)을 따른다.
fn total_text(t: &crate::ColumnTotal, m: &GridModel, col: usize) -> Option<String> {
    if t.numeric == 0 {
        return None;
    }
    let column = &m.columns()[col];
    // 정수·고정 소수만이면 정확한 합계(f64 는 큰 값의 끝자리를 잃는다, docs/88 4절)
    let v = t.sum_value(column.column_type == Some(ColumnType::Int));
    Some(m.value_text(&v, col))
}

/// 그룹 머리 줄의 열 집계 글(합계는 예전 모양 그대로, 평균·최소·최대는 앞에 `avg `·`min `·`max `).
/// 정수 열의 합·최소·최대는 정수로, 평균은 서식 마스크가 없으면 소수 넷째 자리까지(끝 0 떼고).
fn group_agg_text(t: &crate::ColumnTotal, m: &GridModel, col: usize, agg: crate::group::GroupAggregate) -> Option<String> {
    use crate::group::GroupAggregate;
    // 최솟값·최댓값: 글·날짜 열은 원본 값을 열 표시 규칙대로(날짜 서식 포함)
    if let Some(v) = agg.extreme(t) {
        return Some(format!("{}{}", agg.prefix(), m.value_text(v, col)));
    }
    let v = agg.value(t)?;
    let column = &m.columns()[col];
    if agg == GroupAggregate::Sum && t.exact().is_some() {
        return Some(m.value_text(&t.sum_value(column.column_type == Some(ColumnType::Int)), col));
    }
    let int = column.column_type == Some(ColumnType::Int) && agg != GroupAggregate::Avg && v.abs() < 9.0e15;
    let text = if int {
        m.value_text(&lumi_data::Value::Int(v as i64), col)
    } else if agg == GroupAggregate::Avg && !matches!(m.number_display(col), Some(crate::NumberDisplay::Mask(_))) {
        match m.number_display(col) {
            // 자동 서식: 열 자릿수와 평균에 필요한 자릿수(≤ 4) 중 큰 쪽
            Some(crate::NumberDisplay::Auto(a)) => {
                let decimals = a.decimals.max(crate::numformat::float_decimals(v, 4));
                crate::AutoNumber { decimals }.format(&lumi_data::Value::Float(v)).unwrap_or_default()
            }
            _ => {
                let s = format!("{v:.4}");
                let s = s.trim_end_matches('0').trim_end_matches('.');
                if s == "-0" { "0".to_string() } else { s.to_string() }
            }
        }
    } else {
        m.value_text(&lumi_data::Value::Float(v), col)
    };
    Some(format!("{}{text}", agg.prefix()))
}

fn paint(entity: &Entity<DataGrid>, bounds: Bounds<Pixels>, frame: Frame, window: &mut Window, cx: &mut App) {
    // 입력기: 편집할 수 있는 그리드에 초점이 있으면 처리기를 건다(조합으로 셀 편집 시작, 위 `EntityInputHandler`)
    let ime_focus = {
        let g = entity.read(cx);
        (g.model.accepts_edits() && g.editor.is_none()).then(|| g.focus_handle.clone())
    };
    if let Some(focus) = ime_focus {
        window.handle_input(&focus, ElementInputHandler::new(bounds, entity.clone()), cx);
    }
    let theme = cx.theme();
    let mono = font(crate::display::cell_font_family(cx));
    let ui = font(theme.font_family.clone());
    let mono_size = theme.mono_font_size;
    let ui_size = lumi_theme::ui_font_size(cx);
    let small = lumi_theme::small_font_size(cx);
    let tokens = lumi_theme::tokens(mode(cx));
    let g_tok = &tokens.component.grid;
    let bg = hsla(g_tok.bg);
    let fg = hsla(g_tok.fg);
    let header_bg = hsla(g_tok.header_bg);
    let header_fg = hsla(g_tok.header_fg);
    let header_border = hsla(g_tok.header_border);
    let line = hsla(g_tok.line);
    let stripe = hsla(g_tok.stripe);
    let null_fg = hsla(g_tok.null_fg);
    let shown = crate::display::display(cx);
    // 이번에 그린 바이너리 아이콘(시험·자동화가 읽는다, [`DataGrid::painted_blob_icons`])
    let painted_icons = entity.read(cx).blob_hover.painted.clone();
    painted_icons.borrow_mut().clear();
    // NULL 칸 배경: NULL 글자색을 옅게(테마를 따른다)
    let null_bg = null_fg.opacity(0.12);
    let number_fg = fg;
    let bool_fg = hsla(tokens.semantic.status.info.fg);
    let ring = hsla(tokens.semantic.focus.ring);
    let accent = ring;
    let thumb = hsla(tokens.component.scrollbar.thumb);
    let thumb_hover = hsla(tokens.component.scrollbar.thumb_hover);
    let pending = [
        hsla(g_tok.pending_edit_bg),
        hsla(g_tok.pending_insert_bg),
        hsla(g_tok.pending_delete_bg),
    ];

    // ── 그릴 것 모으기(모델 빌림을 짧게) ──
    // (칸, 색, 고정 열인가)
    let mut fills: Vec<(Bounds<Pixels>, Hsla, bool)> = Vec::new();
    let mut cells: Vec<CellPaint> = Vec::new();
    let mut headers: Vec<HeaderPaint> = Vec::new();
    let mut gutter: Vec<(Bounds<Pixels>, SharedString, bool)> = Vec::new();
    // (x, 고정 열인가)
    let mut vlines: Vec<(f32, bool)> = Vec::new();
    let mut hlines: Vec<f32> = Vec::new();
    let mut cursor_box: Option<(Bounds<Pixels>, bool)> = None;
    let mut vthumb: Option<Bounds<Pixels>> = None;
    let mut hthumb: Option<Bounds<Pixels>> = None;
    // 푸터(합계 줄): 열마다 고른 집계 칸, 행 번호 칸 글
    let mut totals: Vec<FooterPaint> = Vec::new();
    let mut gutter_footer = SharedString::default();
    // 그룹(G3): 머리 줄, 머리 줄 합계 (칸, 글, 고정 열인가), 머리 줄 커서, 막대 칩, 끄는 열 (이름, x, y)
    let mut group_rows: Vec<GroupPaint> = Vec::new();
    let mut group_sums: Vec<(Bounds<Pixels>, SharedString, bool)> = Vec::new();
    let mut group_cursor: Option<Bounds<Pixels>> = None;
    let chips: Vec<GroupChip>;
    let chip_drag: Option<ChipDrag>;
    let group_ghost: Option<(String, f32, f32)>;
    // 그룹 막대를 늘 보일 때 그룹이 없으면 안내 글
    let group_hint: Option<SharedString>;
    let dragging_thumb;
    let focused;
    let layout;
    let heading_rows;
    let header_tools;
    {
        let totals_data = entity.update(cx, |g, _| g.totals_on.then(|| g.footer_data()));
        let g = entity.read(cx);
        let striped = g.striped_shown(cx);
        heading_rows = g.heading_rows;
        header_tools = g.header_tools;
        group_hint = (g.group_bar_always && !g.model.is_grouped() && g.group_drag.is_none()).then(|| crate::display::group_bar_hint(cx));
        focused = g.focus_handle.contains_focused(window, cx);
        let sel_bg = hsla(if focused { g_tok.selection_bg } else { g_tok.selection_bg_inactive });
        let l = g.layout.clone();
        let m = &g.model;
        let rows = m.row_count();
        let cols = m.column_count();
        let rect = m.selection_rect();
        let row_range = visible_rows(g.scroll_y, l.body_h(), l.row_h, rows);
        let vis = l.visible_cols(g.scroll_x);
        let bx = l.body_x();
        let by = l.body_y();
        let char_w = g.rules.char_width.max(1.0);
        let indent = l.group_indent(char_w);
        let agg = m.group_aggregate().unwrap_or_default();
        // 차트 범위 거르기에 남은 행: 초점 고리 색 옅게
        let marked = g.marked.clone();
        let mark_bg = ring.opacity(0.14);
        for r in row_range.clone() {
            let y = by + r as f32 * l.row_h - g.scroll_y;
            // 그룹 머리 줄(G3): 띠 + ▸/▾ + "열: 값 (개수)", 그룹 합계는 열 자리에
            if let Some(gr) = m.group_at(r) {
                let column = &m.columns()[gr.column];
                let value = if gr.value.is_null() {
                    shown.null_text.to_string()
                } else {
                    m.value_text(&gr.value, gr.column)
                };
                let label = format!("{}: {}  ({})", column.name, value, gr.count);
                let label_x = bx + gr.depth as f32 * indent;
                let label_end = label_x + indent + CELL_PAD * 2.0 + unicode_width::UnicodeWidthStr::width(label.as_str()) as f32 * char_w;
                let selected_row = rect.rows.contains(&r) && !rect.is_empty();
                for &c in &vis {
                    let Some(text) = gr.sums.get(c).and_then(|t| group_agg_text(t, m, c, agg)) else { continue };
                    let x = l.col_x(c, g.scroll_x);
                    let frozen = c < l.frozen;
                    // 이름 글자에 겹치는 칸(고정 열이거나 굴린 뒤에도 이름 자리에 오는 칸)은 건너뛴다
                    if x < label_end {
                        continue;
                    }
                    let w = l.edges.right(c) - l.edges.left(c);
                    group_sums.push((rect_b(x, y, w, l.row_h), text.into(), frozen));
                }
                group_rows.push(GroupPaint {
                    y,
                    x: label_x,
                    glyph: if gr.collapsed { "▸" } else { "▾" },
                    label: label.into(),
                    selected: selected_row,
                    depth: gr.depth,
                    last: gr.last,
                    through: gr.through,
                });
                hlines.push(y + l.row_h - 1.0);
                gutter.push((rect_b(l.origin.0, y, l.gutter_w, l.row_h), SharedString::default(), selected_row));
                continue;
            }
            // 머리글 행(표 편집): 머리글 바탕 + 굵은 글
            let heading = m.source_row(r).is_some_and(|src| src < heading_rows);
            if heading {
                fills.push((rect_b(bx, y, l.body_w(), l.row_h), header_bg, false));
                fills.push((rect_b(bx, y, l.frozen_w, l.row_h), header_bg, true));
            } else if striped && r % 2 == 1 {
                fills.push((rect_b(bx, y, l.body_w(), l.row_h), stripe, false));
                fills.push((rect_b(bx, y, l.frozen_w, l.row_h), stripe, true));
            }
            if let Some(mk) = &marked
                && m.source_row(r).is_some_and(|src| mk.contains(&src))
            {
                fills.push((rect_b(bx, y, l.body_w(), l.row_h), mark_bg, false));
                fills.push((rect_b(bx, y, l.frozen_w, l.row_h), mark_bg, true));
            }
            for &c in &vis {
                let frozen = c < l.frozen;
                let x = l.col_x(c, g.scroll_x);
                let w = l.edges.right(c) - l.edges.left(c);
                let cell_b = rect_b(x, y, w, l.row_h);
                let state = m.cell_state(r, c);
                match state {
                    CellState::Clean => {}
                    CellState::Edited => fills.push((cell_b, pending[0], frozen)),
                    CellState::Inserted => fills.push((cell_b, pending[1], frozen)),
                    CellState::Deleted => fills.push((cell_b, pending[2], frozen)),
                }
                let t = m.cell_text(r, c);
                if shown.null_background && t.kind == CellKind::Null && state == CellState::Clean {
                    fills.push((cell_b, null_bg, frozen));
                }
                if rect.contains(r, c) {
                    fills.push((cell_b, sel_bg, frozen));
                }
                let color = match t.kind {
                    CellKind::Null => null_fg,
                    CellKind::Number => number_fg,
                    CellKind::Bool => bool_fg,
                    CellKind::Normal => fg,
                    CellKind::Blob(_) => null_fg,
                };
                let deleted = state == CellState::Deleted;
                let color = if deleted { color.opacity(0.55) } else { color };
                // 보이는 만큼만 모양을 만든다(고정폭: 칸 수 + 여유).
                let max_chars = (w / char_w) as usize + 2;
                // 비례 글꼴(UI)은 고정폭 한 칸보다 좁은 글자가 많다: 넉넉히 잘라 둔다(그리기가 칸에서 자른다)
                let max_chars = if shown.font == crate::CellFont::Ui { max_chars * 2 } else { max_chars };
                let icon = match t.kind {
                    CellKind::Blob(path) => Some((r, c, path)),
                    _ => None,
                };
                let text: String = if t.kind == CellKind::Null {
                    shown.null_text.to_string()
                } else if icon.is_some() {
                    String::new()
                } else {
                    t.text.chars().take(max_chars).collect()
                };
                let align = match t.kind {
                    CellKind::Null => Align::Left,
                    _ => m.columns()[c].align,
                };
                cells.push(CellPaint { bounds: cell_b, text: text.into(), color, align, strike: deleted, bold: heading, frozen, icon });
            }
            hlines.push(y + l.row_h - 1.0);
            let selected_row = rect.rows.contains(&r) && !rect.is_empty();
            // 새 행은 번호 대신 `+`
            let number: SharedString =
                if m.is_inserted_row(r) {
                    "+".into()
                } else if m.is_grouped() {
                    // 그룹 중에는 결과의 행 번호(원천 순서)
                    m.source_row(r).map_or(SharedString::default(), |src| (g.row_number_offset + src + 1).to_string().into())
                } else {
                    (g.row_number_offset + r + 1).to_string().into()
                };
            gutter.push((rect_b(l.origin.0, y, l.gutter_w, l.row_h), number, selected_row));
        }
        for &c in &vis {
            let frozen = c < l.frozen;
            let left = l.col_x(c, g.scroll_x);
            let w = l.edges.right(c) - l.edges.left(c);
            vlines.push((left + w - 1.0, frozen));
            let col = &m.columns()[c];
            let sort = m.sort().filter(|s| s.column == c).map(|s| s.dir);
            let selected = rect.cols.contains(&c) && !rect.is_empty() && rows > 0;
            headers.push(HeaderPaint {
                bounds: rect_b(left, l.header_y(), w, l.header_h),
                name: col.name.clone().into(),
                type_label: col.type_label.clone().into(),
                sort,
                selected,
                filtered: m.filter(c).is_some(),
                frozen,
            });
        }
        // 합계 줄(G7)
        if let Some(data) = totals_data {
            gutter_footer = gutter_footer_text(&data).into();
            let y = by + l.body_h();
            for &c in &vis {
                let agg = m.footer_agg(c);
                let Some(text) = data.cells.get(c).and_then(|t| footer_text(t, m, c, agg)) else { continue };
                let w = l.edges.right(c) - l.edges.left(c);
                totals.push(FooterPaint {
                    bounds: rect_b(l.col_x(c, g.scroll_x), y, w, l.footer_h),
                    label: crate::display::footer_label(cx, agg),
                    symbol: agg.symbol().into(),
                    value: text.into(),
                    frozen: c < l.frozen,
                });
            }
        }
        // 커서 셀 테두리(여러 셀을 골랐거나 초점이 있을 때)
        if rows > 0 && cols > 0 && focused {
            let cur = m.cursor();
            let x = l.col_x(cur.col, g.scroll_x);
            let y = by + cur.row as f32 * l.row_h - g.scroll_y;
            if m.group_at(cur.row).is_some() {
                group_cursor = Some(rect_b(bx, y, l.body_w(), l.row_h));
            } else {
                cursor_box = Some((rect_b(x, y, l.edges.right(cur.col) - l.edges.left(cur.col), l.row_h), cur.col < l.frozen));
            }
        }
        chips = g.chips.clone();
        group_ghost = g.group_drag.and_then(|(c, x, y)| m.columns().get(c).map(|col| (col.name.clone(), x, y)));
        chip_drag = g.chip_drag.filter(|d| d.moved);
        // 스크롤 막대
        let (vx, vy, vlen) = l.vbar_track();
        if let Some((pos, len)) = scrollbar_thumb(g.scroll_y, l.content_h(rows) + SCROLLBAR, l.body_h(), vlen, THUMB_MIN) {
            vthumb = Some(rect_b(vx + 1.0, vy + pos, SCROLLBAR - 2.0, len));
        }
        let (hx, hy, hlen) = l.hbar_track();
        if let Some((pos, len)) = scrollbar_thumb(g.scroll_x, l.scroll_content_w() + SCROLLBAR, l.scroll_view_w(), hlen, THUMB_MIN) {
            hthumb = Some(rect_b(hx + pos, hy + 1.0, len, SCROLLBAR - 2.0));
        }
        dragging_thumb = matches!(g.drag, Some(Drag::VThumb { .. } | Drag::HThumb { .. }));
        layout = l;
    }

    let l = &layout;
    let mono_bold = FontWeight::SEMIBOLD.apply(&mono);
    // 본문 두 영역: 고정 열(굴리지 않음) | 굴리는 열
    let frozen_area = rect_b(l.body_x(), l.body_y(), l.frozen_w, l.body_h());
    let scroll_area = rect_b(l.body_x() + l.frozen_w, l.body_y(), l.body_w() - l.frozen_w, l.body_h());
    window.paint_quad(fill(bounds, bg));

    // ── 본문 ──
    for (area, frozen) in [(scroll_area, false), (frozen_area, true)] {
        if f32::from(area.size.width) <= 0.0 {
            continue;
        }
        window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
            if frozen {
                window.paint_quad(fill(area, bg));
            }
            for (b, c, f) in &fills {
                if *f == frozen {
                    window.paint_quad(fill(*b, *c));
                }
            }
            for y in &hlines {
                paint_hairline(window, rect_b(l.body_x(), *y, l.body_w(), 1.0), line);
            }
            for (x, f) in &vlines {
                if *f == frozen {
                    paint_hairline(window, rect_b(*x, l.body_y(), 1.0, l.body_h()), line);
                }
            }
            for cell in cells.iter().filter(|c| c.frozen == frozen) {
                if let Some((r, c, path)) = cell.icon {
                    blob_hover::paint_blob_icon(window, cx, cell.bounds, path, cell.color, cell.align, CELL_PAD);
                    painted_icons.borrow_mut().push((r, c, path));
                    continue;
                }
                let font = if cell.bold { &mono_bold } else { &mono };
                let w = paint_text(window, cx, cell.bounds, &cell.text, font, mono_size, cell.color, cell.align, l.row_h);
                if cell.strike && w > 0.0 {
                    // 지운 행: 글자 가운데에 줄(글자가 없으면 칸 전체)
                    let b = cell.bounds;
                    let x0 = f32::from(b.origin.x) + CELL_PAD;
                    let avail = f32::from(b.size.width) - CELL_PAD * 2.0;
                    let len = w.min(avail).max(0.0);
                    let start = match cell.align {
                        Align::Left => x0,
                        Align::Right => x0 + (avail - len).max(0.0),
                        Align::Center => x0 + ((avail - len) / 2.0).max(0.0),
                    };
                    let y = f32::from(b.origin.y) + l.row_h / 2.0;
                    window.paint_quad(fill(rect_b(start, y, len, 1.0), cell.color));
                }
            }
            if let Some((b, f)) = cursor_box
                && f == frozen
            {
                window.paint_quad(outline(b, ring, BorderStyle::Solid));
            }
        });
    }
    // ── 그룹 머리 줄(G3): 고정·굴리는 영역을 가로지르는 띠, 이름은 굴리지 않는다 ──
    if !group_rows.is_empty() {
        let body = rect_b(l.body_x(), l.body_y(), l.body_w(), l.body_h());
        let indent = l.group_indent(entity.read(cx).rules.char_width.max(1.0));
        let label_font = FontWeight::SEMIBOLD.apply(&ui);
        let tree_line = tree_line_color(cx);
        window.with_content_mask(Some(ContentMask { bounds: body }), |window| {
            let sel = hsla(if focused { g_tok.selection_bg } else { g_tok.selection_bg_inactive });
            for gp in &group_rows {
                let band = rect_b(l.body_x(), gp.y, l.body_w(), l.row_h);
                window.paint_quad(fill(band, header_bg));
                if gp.selected {
                    window.paint_quad(fill(band, sel));
                }
                paint_hairline(window, rect_b(l.body_x(), gp.y + l.row_h - 1.0, l.body_w(), 1.0), line);
                // 트리 연결선(하위 그룹): 들여쓰기 칸 안에만, 1px 사각형(글꼴과 무관)
                for (x, y, w, h) in tree_line_rects(gp.depth, gp.last, gp.through, l.body_x(), gp.y, l.row_h, indent, glyph_center(indent), glyph_gap(f32::from(small))) {
                    window.paint_quad(fill(rect_b(x, y, w, h), tree_line));
                }
                paint_text(window, cx, rect_b(gp.x, gp.y, indent + CELL_PAD, l.row_h), &SharedString::from(gp.glyph), &ui, small, header_fg, Align::Center, l.row_h);
                let lx = gp.x + indent;
                paint_text(window, cx, rect_b(lx, gp.y, (l.body_x() + l.body_w() - lx).max(0.0), l.row_h), &gp.label, &label_font, ui_size, header_fg, Align::Left, l.row_h);
            }
        });
        for (frozen, area) in [
            (false, rect_b(l.body_x() + l.frozen_w, l.body_y(), l.body_w() - l.frozen_w, l.body_h())),
            (true, rect_b(l.body_x(), l.body_y(), l.frozen_w, l.body_h())),
        ] {
            window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
                for (b, text, f) in &group_sums {
                    if *f == frozen {
                        paint_text(window, cx, *b, text, &FontWeight::SEMIBOLD.apply(&mono), mono_size, header_fg, Align::Right, l.row_h);
                    }
                }
            });
        }
        if let Some(b) = group_cursor {
            window.with_content_mask(Some(ContentMask { bounds: body }), |window| window.paint_quad(outline(b, ring, BorderStyle::Solid)));
        }
    }
    if l.frozen_w > 0.0 {
        // 고정 열 경계(머리글부터 합계 줄까지)
        window.paint_quad(fill(
            rect_b(l.body_x() + l.frozen_w - FROZEN_LINE / 2.0, l.header_y(), FROZEN_LINE, l.header_h + l.body_h() + l.footer_h),
            header_border,
        ));
    }

    // ── 행 번호 칸(숨기면 폭 0 — 그리지 않는다) ──
    let gutter_area = rect_b(l.origin.0, l.body_y(), l.gutter_w, l.body_h());
    if l.gutter_w > 0.0 {
        window.paint_quad(fill(gutter_area, header_bg));
        window.with_content_mask(Some(ContentMask { bounds: gutter_area }), |window| {
            let sel = hsla(g_tok.selection_bg_inactive);
            for (b, text, selected) in &gutter {
                if *selected {
                    window.paint_quad(fill(*b, sel));
                }
                // paint_text 가 좌우 CELL_PAD 를 안쪽에 두므로 칸 전체 폭을 넘긴다(오른쪽 여백 6px, 글 영역 = 자릿수 × 글자폭 + 2)
                let inner = rect_b(f32::from(b.origin.x), f32::from(b.origin.y), l.gutter_w, l.row_h);
                paint_text(window, cx, inner, text, &mono, small, null_fg, Align::Right, l.row_h);
            }
        });
        paint_hairline(window, rect_b(l.body_x() - 1.0, l.body_y(), 1.0, l.body_h()), header_border);
    }

    // ── 합계 줄(G7) ──
    if l.footer_h > 0.0 {
        let y = l.body_y() + l.body_h();
        window.paint_quad(fill(rect_b(l.origin.0, y, l.size.0, l.footer_h), header_bg));
        paint_hairline(window, rect_b(l.origin.0, y, l.size.0, 1.0), header_border);
        // 행 번호 칸: 보이는 행 수(행 번호와 같은 자리·글씨, paint_text 가 좌우 CELL_PAD 를 두므로 칸 전체 폭을 넘긴다)
        if l.gutter_w > 0.0 {
            paint_text(window, cx, rect_b(l.origin.0, y, l.gutter_w, l.footer_h), &gutter_footer, &mono, small, header_fg, Align::Right, l.footer_h);
        }
        let value_font = FontWeight::SEMIBOLD.apply(&mono);
        for (frozen, area) in [
            (false, rect_b(l.body_x() + l.frozen_w, y, l.body_w() - l.frozen_w, l.footer_h)),
            (true, rect_b(l.body_x(), y, l.frozen_w, l.footer_h)),
        ] {
            window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
                for fp in totals.iter().filter(|f| f.frozen == frozen) {
                    // 값은 오른쪽, 이름(작은 글씨·보조 색)은 왼쪽. 칸이 좁으면 이름 → 기호 → 값만
                    let avail = f32::from(fp.bounds.size.width) - CELL_PAD * 2.0;
                    let vw = shaped_width(window, &fp.value, &value_font, mono_size);
                    let gap = f32::from(small) * 0.5;
                    let label = [&fp.label, &fp.symbol]
                        .into_iter()
                        .find(|t| !t.is_empty() && shaped_width(window, t, &ui, small) + gap + vw <= avail);
                    if let Some(label) = label {
                        paint_text(window, cx, fp.bounds, label, &ui, small, null_fg, Align::Left, l.footer_h);
                    }
                    paint_text(window, cx, fp.bounds, &fp.value, &value_font, mono_size, header_fg, Align::Right, l.footer_h);
                }
            });
        }
    }

    // ── 머리글 ──
    let header_scroll = rect_b(l.body_x() + l.frozen_w, l.header_y(), l.body_w() - l.frozen_w, l.header_h);
    let header_frozen = rect_b(l.body_x(), l.header_y(), l.frozen_w, l.header_h);
    window.paint_quad(fill(rect_b(l.origin.0, l.header_y(), l.size.0, l.header_h), header_bg));
    let funnel = gpui_kit::assets::IconName::Funnel.path();
    for (area, frozen) in [(header_scroll, false), (header_frozen, true)] {
        if f32::from(area.size.width) <= 0.0 {
            continue;
        }
        window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
            let sel = hsla(g_tok.selection_bg_inactive);
            for h in headers.iter().filter(|h| h.frozen == frozen) {
                if h.selected {
                    window.paint_quad(fill(h.bounds, sel));
                }
                let x = f32::from(h.bounds.origin.x);
                let w = f32::from(h.bounds.size.width);
                paint_hairline(window, rect_b(x + w - 1.0, l.header_y(), 1.0, l.header_h), header_border);
                // 필터 표시 자리가 들어갈 만큼 넓은 열에만 깔때기를 둔다(머리글 도구를 끄면 정렬·필터 자리 없음)
                let show_filter = header_tools && w >= SORT_ZONE + FILTER_ZONE + 24.0;
                let zones = if header_tools { SORT_ZONE } else { 0.0 } + if show_filter { FILTER_ZONE } else { 0.0 };
                // 이름 + 흐린 타입
                let name_w = paint_text(
                    window,
                    cx,
                    rect_b(x, l.header_y(), w - zones, l.header_h),
                    &h.name,
                    &FontWeight::SEMIBOLD.apply(&ui),
                    ui_size,
                    header_fg,
                    Align::Left,
                    l.header_h,
                );
                if !h.type_label.is_empty() && name_w + 24.0 < w - zones {
                    paint_text(
                        window,
                        cx,
                        rect_b(x + name_w + 4.0, l.header_y(), w - zones - name_w - 4.0, l.header_h),
                        &h.type_label,
                        &ui,
                        small,
                        null_fg,
                        Align::Left,
                        l.header_h,
                    );
                }
                // 필터 표시: 걸려 있으면 강조색, 아니면 흐리게
                if show_filter {
                    let icon = f32::from(small).round();
                    let fx = x + w - SORT_ZONE - FILTER_ZONE + (FILTER_ZONE - icon) / 2.0;
                    let fy = l.header_y() + (l.header_h - icon) / 2.0;
                    let color = if h.filtered { accent } else { null_fg.opacity(0.45) };
                    let _ = window.paint_svg(rect_b(fx, fy, icon, icon), funnel.clone(), None, TransformationMatrix::unit(), color, cx);
                }
                // 정렬 표시: 정렬 중이면 진하게, 아니면 흐린 ⇅
                if !header_tools {
                    continue;
                }
                let (glyph, color) = match h.sort {
                    Some(SortDir::Asc) => ("▲", header_fg),
                    Some(SortDir::Desc) => ("▼", header_fg),
                    None => ("⇅", null_fg.opacity(0.5)),
                };
                paint_text(
                    window,
                    cx,
                    rect_b(x + w - SORT_ZONE - 2.0, l.header_y(), SORT_ZONE, l.header_h),
                    &SharedString::from(glyph),
                    &ui,
                    small,
                    color,
                    Align::Center,
                    l.header_h,
                );
            }
        });
    }
    paint_hairline(window, rect_b(l.origin.0, l.body_y() - 1.0, l.size.0, 1.0), header_border);

    // ── 그룹 막대(G3): 칩(열 이름 + ×), 머리글을 끌고 있으면 놓을 자리 강조 ──
    if l.group_bar_h > 0.0 {
        let bar = rect_b(l.origin.0, l.origin.1, l.size.0, l.group_bar_h);
        window.paint_quad(fill(bar, header_bg));
        if let Some((_, _, gy)) = &group_ghost
            && *gy < l.header_y()
        {
            window.paint_quad(fill(bar, accent.opacity(0.12)));
        }
        paint_hairline(window, rect_b(l.origin.0, l.header_y() - 1.0, l.size.0, 1.0), header_border);
        let chip_h = lumi_theme::layout::chip_h(cx).as_f32();
        let radius = px(cx.theme().radius.as_f32().min(chip_h / 2.0));
        let dir_w = (chip_h * 0.6).round();
        let gap = entity.read(cx).rules.char_width.max(1.0) * 1.5;
        window.with_content_mask(Some(ContentMask { bounds: bar }), |window| {
            for (i, c) in chips.iter().enumerate() {
                let (x, y, w, h) = c.rect;
                if i > 0 {
                    paint_text(window, cx, rect_b(x - CELL_PAD * 2.0, y, CELL_PAD * 2.0, h), &SharedString::from("›"), &ui, small, null_fg, Align::Center, h);
                }
                // 끄는 칩은 주색 테두리
                let dragged = chip_drag.is_some_and(|d| d.index == i);
                window.paint_quad(quad(rect_b(x, y, w, h), radius, bg, px(CHIP_BORDER), if dragged { accent } else { header_border }, BorderStyle::Solid));
                let arrow = match c.dir {
                    SortDir::Asc => "▲",
                    SortDir::Desc => "▼",
                };
                // paint_text 는 칸 안쪽 좌우에 CELL_PAD 를 두고 그 안에서만 그리므로, 칩 조각(화살표·이름·×)의 실제 자리에
                // CELL_PAD 를 양쪽으로 더한 칸을 넘겨야 잘리지 않는다
                paint_text(window, cx, rect_b(x + CHIP_PAD - CELL_PAD, y, dir_w + CELL_PAD * 2.0, h), &SharedString::from(arrow), &ui, small, header_fg, Align::Center, h);
                let lx = x + CHIP_PAD + dir_w;
                paint_text(window, cx, rect_b(lx - CELL_PAD, y, c.close_x - lx + CELL_PAD * 2.0, h), &c.label, &ui, small, header_fg, Align::Left, h);
                paint_text(window, cx, rect_b(c.close_x - CELL_PAD, y, x + w - c.close_x + CELL_PAD * 2.0, h), &SharedString::from("×"), &ui, small, null_fg, Align::Center, h);
            }
            // 늘 보이는 빈 막대: 안내 글(보조 색, 막대 왼쪽 칩 자리부터)
            if let Some(hint) = &group_hint {
                paint_text(window, cx, rect_b(l.origin.0, l.origin.1, l.size.0, l.group_bar_h - 1.0), hint, &ui, small, null_fg, Align::Left, l.group_bar_h - 1.0);
            }
            // 칩 끌기: 놓을 자리 2px 주색 막대
            if let Some(d) = chip_drag
                && let Some(mx) = chip_drop_marker(&chips, d.index, d.x, gap)
                && let Some(first) = chips.first()
            {
                let (_, y, _, h) = first.rect;
                window.paint_quad(fill(rect_b(mx - 1.0, y, 2.0, h), accent));
            }
        });
    }
    // 끄는 열(마우스 옆 칩)
    if let Some((name, gx, gy)) = &group_ghost {
        let label: SharedString = format!("⊞ {name}").into();
        let w = (unicode_width::UnicodeWidthStr::width(label.as_ref()) as f32 * entity.read(cx).rules.header_char_width.max(1.0)) + CELL_PAD * 3.0;
        let b = rect_b(gx + CELL_PAD, gy - l.row_h / 2.0, w, l.row_h);
        let radius = px(cx.theme().radius.as_f32().min(l.row_h / 2.0));
        window.paint_quad(quad(b, radius, header_bg, px(CHIP_BORDER), accent, BorderStyle::Solid));
        paint_text(window, cx, b, &label, &FontWeight::SEMIBOLD.apply(&ui), ui_size, header_fg, Align::Left, l.row_h);
    }

    // ── 스크롤 막대 ──
    let thumb_color = if dragging_thumb { thumb_hover } else { thumb };
    if let Some(b) = vthumb {
        window.paint_quad(fill(b, thumb_color));
    }
    if let Some(b) = hthumb {
        window.paint_quad(fill(b, thumb_color));
    }

    // ── 커서 모양, 마우스 ──
    for h in &frame.edge_hitboxes {
        window.set_cursor_style(CursorStyle::ResizeLeftRight, h);
    }
    let hitbox = frame.hitbox;
    {
        let entity = entity.clone();
        let hitbox = hitbox.clone();
        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && hitbox.is_hovered(window) {
                entity.update(cx, |g, cx| g.mouse_down(e, window, cx));
                if e.button == MouseButton::Left {
                    window.capture_pointer(hitbox.id);
                }
            }
        });
    }
    {
        let entity = entity.clone();
        let hitbox = hitbox.clone();
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                let inside = hitbox.is_hovered(window);
                entity.update(cx, |g, cx| {
                    g.blob_hover_move(e.position, inside, window, cx);
                    g.mouse_move(e, cx)
                });
            }
        });
    }
    {
        let entity = entity.clone();
        window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                let was = entity.update(cx, |g, cx| g.end_drag(e, cx));
                if was {
                    window.release_pointer();
                }
            }
        });
    }
    {
        let entity = entity.clone();
        window.on_mouse_event(move |e: &ScrollWheelEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && hitbox.should_handle_scroll(window) {
                entity.update(cx, |g, cx| g.scroll_wheel(e, cx));
                cx.stop_propagation();
            }
        });
    }
}

fn rect_b(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(x), px(y)), size(px(w.max(0.0)), px(h.max(0.0))))
}

/// 1px 격자선·경계선(`b`는 높이 1 = 가로선, 폭 1 = 세로선). 배경 1px 막대로 칠하면 GPUI 가 위·아래(왼·오른) 끝을 따로
/// 기기 px 로 반올림해 1.25·1.5배에서 어떤 줄은 2 기기 px 가 된다. 테두리 한 변으로 그리면 두께는 선 규칙(기기 1px,
/// 1.75배 이상 2px)을 따라 줄마다 같다(docs/24 '구분선 규칙').
fn paint_hairline(window: &mut Window, b: Bounds<Pixels>, color: Hsla) {
    let one = lumi_theme::layout::LINE;
    let edges = if b.size.height <= one { Edges { top: one, ..Default::default() } } else { Edges { left: one, ..Default::default() } };
    window.paint_quad(quad(b, Pixels::ZERO, gpui_kit::transparent_black(), edges, color, BorderStyle::Solid));
}

/// 셀 안에 한 줄 글자를 그린다(좌우 여백, 세로 가운데, 칸 밖은 자른다). 그린 글자 너비를 돌려준다.
#[allow(clippy::too_many_arguments)]
fn paint_text(
    window: &mut Window,
    cx: &mut App,
    cell: Bounds<Pixels>,
    text: &SharedString,
    font: &Font,
    font_size: Pixels,
    color: Hsla,
    align: Align,
    row_h: f32,
) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let run = TextRun {
        len: text.len(),
        font: font.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shaped = window.text_system().shape_line(text.clone(), font_size, &[run], None);
    let w = f32::from(shaped.width());
    let cx0 = f32::from(cell.origin.x) + CELL_PAD;
    let avail = f32::from(cell.size.width) - CELL_PAD * 2.0;
    let x = match align {
        Align::Left => cx0,
        Align::Right => cx0 + (avail - w).max(0.0),
        Align::Center => cx0 + ((avail - w) / 2.0).max(0.0),
    };
    let line_h = font_size * 1.3;
    let y = f32::from(cell.origin.y) + (row_h - f32::from(line_h)) / 2.0;
    let clip = rect_b(cx0 - 1.0, f32::from(cell.origin.y), avail + 2.0, f32::from(cell.size.height));
    window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
        let _ = shaped.paint(point(px(x), px(y)), line_h, TextAlign::Left, None, window, cx);
    });
    w
}

/// 글 한 줄의 폭(그리지 않고 잰다).
fn shaped_width(window: &mut Window, text: &SharedString, font: &Font, font_size: Pixels) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let run = TextRun { len: text.len(), font: font.clone(), color: Hsla::default(), background_color: None, underline: None, strikethrough: None };
    f32::from(window.text_system().shape_line(text.clone(), font_size, &[run], None).width())
}

/// 글꼴 굵기를 바꾼 사본.
trait WeightExt {
    fn apply(self, font: &Font) -> Font;
}

impl WeightExt for FontWeight {
    fn apply(self, font: &Font) -> Font {
        Font {
            weight: self,
            ..font.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{glyph_center, glyph_gap, tree_line_rects};

    #[::core::prelude::v1::test]
    fn tree_lines_stay_in_indent_and_join_rows() {
        let (x0, row_h, indent) = (100.0, 22.0, 16.0);
        let (gc, gap) = (glyph_center(indent), glyph_gap(12.0));
        assert!(tree_line_rects(0, true, 0, x0, 0.0, row_h, indent, gc, gap).is_empty(), "바깥 그룹은 선 없음");
        // 깊이 1, 마지막 아님: 세로선 줄 전체 + 가로선
        let r = tree_line_rects(1, false, 0, x0, 50.0, row_h, indent, gc, gap);
        assert_eq!(r.len(), 2);
        let (vx, vy, vw, vh) = r[0];
        assert_eq!((vx, vy, vw, vh), ((x0 + gc).floor(), 50.0, 1.0, row_h), "세로선은 부모 표시 가운데, 줄 위 끝부터 아래 끝까지");
        let (hx, hy, hw, hh) = r[1];
        assert_eq!(hh, 1.0);
        assert_eq!(hy, (50.0 + row_h / 2.0).floor());
        assert_eq!(hx, vx + 1.0);
        assert!(hx + hw <= x0 + indent + gc - gap + 0.01, "가로선은 자기 펼침 표시 앞에서 멈춘다");
        // 마지막 형제: 세로선은 가운데까지(`└`)
        let r = tree_line_rects(1, true, 0, x0, 50.0, row_h, indent, gc, gap);
        assert_eq!(r[0].1 + r[0].3, (50.0 + row_h / 2.0).floor() + 1.0);
        // 깊이 2, 조상 깊이 1 세로선이 지남: 선 3개, 모두 이름(= x0 + 2·indent + indent) 왼쪽
        let r = tree_line_rects(2, true, 0b10, x0, 0.0, row_h, indent, gc, gap);
        assert_eq!(r.len(), 3);
        assert_eq!(r[0], ((x0 + gc).floor(), 0.0, 1.0, row_h), "조상 세로선");
        assert_eq!(r[1].0, (x0 + indent + gc).floor());
        for (x, _, w, _) in r {
            assert!(x + w <= x0 + 3.0 * indent, "이름 글자 자리를 넘지 않는다");
        }
        // 조상이 마지막이면 그 세로선은 끊긴다
        assert_eq!(tree_line_rects(2, true, 0, x0, 0.0, row_h, indent, gc, gap).len(), 2);
    }
}

/// 클립보드 메타데이터 키: TSV 덩어리 안 NULL 칸 `[[줄, 칸], …]`.
const CLIP_NULLS: &str = "lumi_grid_nulls";
/// 메타데이터에 싣는 NULL 칸 수 상한(넘으면 싣지 않는다 — 글 열의 빈 칸은 `''`로 붙는다).
const CLIP_NULLS_MAX: usize = 200_000;

/// [`DataGrid::clipboard_item`]의 모델 쪽(시험).
pub fn clipboard_item_for(model: &GridModel, format: &CopyFormat, with_header: bool) -> ClipboardItem {
    let text = model.copy(format, with_header);
    if *format == CopyFormat::Tsv {
        let nulls = model.copy_null_cells(with_header);
        if !nulls.is_empty() && nulls.len() <= CLIP_NULLS_MAX {
            let meta = serde_json::json!({ CLIP_NULLS: nulls, "len": text.len() });
            return ClipboardItem::new_string_with_json_metadata(text, meta);
        }
    }
    ClipboardItem::new_string(text)
}

/// 클립보드 항목에 실린 NULL 칸(그리드에서 복사한 그 글일 때만).
pub fn clipboard_nulls(item: &ClipboardItem, text: &str) -> Vec<(usize, usize)> {
    let Some(meta) = item.entries().iter().find_map(|e| match e {
        ClipboardEntry::String(s) => s.metadata_json::<serde_json::Value>(),
        _ => None,
    }) else {
        return Vec::new();
    };
    if meta.get("len").and_then(|v| v.as_u64()) != Some(text.len() as u64) {
        return Vec::new();
    }
    meta.get(CLIP_NULLS)
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|p| Some((p.get(0)?.as_u64()? as usize, p.get(1)?.as_u64()? as usize)))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod clipboard_tests {
    use core::prelude::v1::test;

    use super::*;
    use crate::data::RowsSource;
    use crate::selection::{CellPos, Selection};
    use lumi_data::Value;

    /// TSV 복사 항목에 NULL 칸이 실리고, 같은 글일 때만 되읽힌다.
    #[test]
    fn tsv_clipboard_item_carries_null_cells() {
        let mut m = GridModel::new(Rc::new(RowsSource {
            columns: vec![GridColumn::new("a", Some(ColumnType::Text)), GridColumn::new("b", Some(ColumnType::Text))],
            rows: vec![vec![Value::Null, Value::Text("x".into())], vec![Value::Text(String::new()), Value::Null]],
        }));
        m.selection = Selection::cell(CellPos::new(0, 0));
        m.selection.click(CellPos::new(1, 1), true);
        let item = clipboard_item_for(&m, &CopyFormat::Tsv, false);
        let text = item.text().unwrap();
        assert_eq!(text, "\tx\n\t\n");
        assert_eq!(clipboard_nulls(&item, &text), vec![(0, 0), (1, 1)]);
        assert!(clipboard_nulls(&item, "다른 글").is_empty(), "글이 바뀌면 버린다");
        // CSV 등 다른 형식은 싣지 않는다
        let csv = clipboard_item_for(&m, &CopyFormat::Csv, false);
        assert!(clipboard_nulls(&csv, &csv.text().unwrap()).is_empty());
    }
}
