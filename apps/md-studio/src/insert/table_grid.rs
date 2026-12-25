//! 표 편집 창 — 파이프 표·HTML 표를 **그리드**(`lumi-grid`, SQLStudio 결과 그리드와 같은 그리드)에서 고친다.
//! 원본 `LumiMD.TableForm`(TSCGrid)을 명세로 삼았다(2026-11-08 사용자 "표편집은 그리드를 사용할 것").
//!
//! 원본에서 가져온 규칙:
//! - **격자가 곧 표다.** 첫 행이 머리글(굵게·머리글 바탕), 열 제목은 엑셀 식 글자(A, B, …)와 그 열의 정렬 표시. 칸 글은 그 열
//!   정렬대로 보인다(보이는 것이 곧 결과). 행 번호는 모든 행에.
//! - **정렬·필터를 켜지 않는다**(행 순서가 곧 문서의 줄 순서) — 그리드 머리글 도구를 끈다.
//! - 도구: 위·아래에 행 추가, 행 삭제, 왼쪽·오른쪽에 열 추가, 열 삭제, 병합·병합 해제(HTML 표만), 정렬 넷, Enter 키 동작
//!   (제자리·오른쪽 칸·아래 행). 왼쪽 보조 단추 「HTML 표로 바꾸기」/「마크다운 표로 바꾸기」(묻고 바꾼 뒤 닫는다).
//! - 머리글 행은 지우지 않고, 마지막 한 열은 남긴다. 병합이 있는 HTML 표는 행·열을 옮기지 않는다(합친 칸이 어디까지 먹는지가 바뀐다).
//! - 구조를 바꾸기 전에 편집 중인 칸을 먼저 확정해 거둔다(원본 `CommitGrid` — 친 글자가 말없이 사라지지 않게).
//!
//! 이 창에서 더한 것: 행·열 옮기기, 엑셀·TSV·CSV 붙여넣기(모자라면 행·열을 늘린다), 선택 범위 TSV 복사, 내용 지우기(Delete),
//! 창 안 실행 취소·다시 실행(Ctrl+Z / Ctrl+Shift+Z), 고친 것이 있을 때 Esc·[취소]는 버릴지 묻는다.
//! [확인]은 문서를 한 번에 되쓴다(Ctrl+Z 한 번). 고친 것이 없으면 문서를 건드리지 않는다.
//!
//! 칸 글: 파이프 표는 `<br>` ↔ 줄바꿈(편집기 안 Shift+Enter), `\|` ↔ `|`(되쓸 때 `table::escape_cell`). HTML 표는 원문(태그 포함)
//! 그대로이고 붙여넣은 글만 이스케이프한다. 합친 칸에 먹힌 자리는 흐린 표시(←·↑·↖)이고 고칠 수 없다.

use std::cell::Cell;
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    button::{Button, ButtonVariant},
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_data::{ColumnType, Value};
use lumi_grid::view::CommitMove;
use lumi_grid::{CellPos, DataGrid, EditRejection, GridColumn, GridEvent, GridSource, SelRect, Selection};
use lumi_i18n::t;
use lumi_shell::chrome::{self, Bar};
use lumi_shell::dialog_kit::{self, DialogWidth};
use lumi_theme::layout::{self, IconSize};
use md_studio_insert::table::{Align, Table};
use md_studio_insert::table_html::{self, HtmlTable, MergeError};
use md_studio_insert::tabletext;

gpui_kit::actions!(
    md_table_grid,
    [
        Undo,
        Redo,
        ClearCells,
        RowAbove,
        RowBelow,
        RowDelete,
        ColLeft,
        ColRight,
        ColDelete,
        RowUp,
        RowDown,
        ColMoveLeft,
        ColMoveRight,
        AlignLeft,
        AlignCenter,
        AlignRight,
        AlignNone,
        MergeCells,
        SplitCells,
        CopyCells,
        PasteCells,
    ]
);

/// 표 편집 창 키 문맥(그리드 바깥 틀).
const CONTEXT: &str = "MdTableGrid";
/// 그리드에 초점이 있을 때의 키 문맥(편집기 안 입력란은 더 깊어 거기 키가 이긴다).
const GRID_KEYS: &str = "MdTableGrid > LumiGrid";
/// 창 안 실행 취소 기록 한도.
const UNDO_LIMIT: usize = 200;

/// 키 바인딩(앱 시작 때 한 번). 그리드 기본 키(`lumi_grid::init`)도 함께 건다.
/// 행 넣기 Alt+Insert·행 지우기 Ctrl+Y·붙여넣기 Ctrl+V·복사 Ctrl+C 는 그리드 키를 이 창이 가로채 표 동작으로 바꾼다.
pub(super) fn init(cx: &mut App) {
    lumi_grid::init(cx);
    let c = Some(GRID_KEYS);
    cx.bind_keys([
        KeyBinding::new("secondary-z", Undo, c),
        KeyBinding::new("secondary-shift-z", Redo, c),
        KeyBinding::new("delete", ClearCells, c),
        KeyBinding::new("alt-shift-insert", ColRight, c),
        KeyBinding::new("secondary-shift-y", ColDelete, c),
        KeyBinding::new("secondary-alt-up", RowUp, c),
        KeyBinding::new("secondary-alt-down", RowDown, c),
        KeyBinding::new("secondary-alt-left", ColMoveLeft, c),
        KeyBinding::new("secondary-alt-right", ColMoveRight, c),
    ]);
}

/// Enter 키 동작(세션 동안 기억 — 원본은 컴포넌트 설정에 남겼다).
struct EnterPref(CommitMove);
impl Global for EnterPref {}

fn enter_pref(cx: &App) -> CommitMove {
    cx.try_global::<EnterPref>().map_or(CommitMove::Down, |p| p.0)
}

// ───────────────────────── 표 모델(두 갈래) ─────────────────────────

/// 창이 고치는 표.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Doc {
    Md(Table),
    Html(HtmlTable),
}

impl Doc {
    fn is_html(&self) -> bool {
        matches!(self, Doc::Html(_))
    }

    fn rows(&self) -> usize {
        match self {
            Doc::Md(t) => t.row_count(),
            Doc::Html(h) => h.row_count(),
        }
    }

    fn cols(&self) -> usize {
        match self {
            Doc::Md(t) => t.col_count(),
            Doc::Html(h) => h.col_count(),
        }
    }

    fn aligns(&self) -> &[Align] {
        match self {
            Doc::Md(t) => &t.aligns,
            Doc::Html(h) => &h.aligns,
        }
    }

    fn aligns_mut(&mut self) -> &mut Vec<Align> {
        match self {
            Doc::Md(t) => &mut t.aligns,
            Doc::Html(h) => &mut h.aligns,
        }
    }

    /// 머리글처럼 그릴 앞 행 수.
    fn heading_rows(&self) -> usize {
        match self {
            Doc::Md(_) => 1,
            Doc::Html(h) => h.head_rows,
        }
    }

    fn covered(&self, r: usize, c: usize) -> bool {
        match self {
            Doc::Md(_) => false,
            Doc::Html(h) => h.rows.get(r).and_then(|row| row.get(c)).is_some_and(|x| x.covered),
        }
    }

    /// 칸에 보일(편집기에 넣을) 글. 파이프 표는 `<br>` → 줄바꿈, HTML 은 원문. 먹힌 자리는 주인 쪽 화살표.
    fn cell_text(&self, r: usize, c: usize) -> String {
        match self {
            Doc::Md(t) => tabletext::br_to_lf(t.rows.get(r).and_then(|row| row.get(c)).map_or("", String::as_str)),
            Doc::Html(h) => {
                let Some(cell) = h.rows.get(r).and_then(|row| row.get(c)) else { return String::new() };
                if !cell.covered {
                    return cell.text.clone();
                }
                let (ar, ac) = h.anchor_of(r, c).unwrap_or((r, c));
                if ar == r {
                    "←".into()
                } else if ac == c {
                    "↑".into()
                } else {
                    "↖".into()
                }
            }
        }
    }

    /// 복사할 글(먹힌 자리는 빈 칸).
    fn copy_text(&self, r: usize, c: usize) -> String {
        if self.covered(r, c) { String::new() } else { self.cell_text(r, c) }
    }

    /// 그리드에서 고친 글을 칸에 넣는다(먹힌 자리는 무시).
    fn set_cell(&mut self, r: usize, c: usize, text: String) {
        match self {
            Doc::Md(t) => {
                t.make_rect();
                if let Some(slot) = t.rows.get_mut(r).and_then(|row| row.get_mut(c)) {
                    *slot = text;
                }
            }
            Doc::Html(h) => {
                if let Some(cell) = h.rows.get_mut(r).and_then(|row| row.get_mut(c))
                    && !cell.covered
                {
                    cell.text = text;
                }
            }
        }
    }

    fn insert_row(&mut self, at: usize) {
        match self {
            Doc::Md(t) => t.insert_row(at),
            Doc::Html(h) => h.insert_row(at),
        }
    }

    fn delete_row(&mut self, at: usize) {
        match self {
            Doc::Md(t) => t.delete_row(at),
            Doc::Html(h) => h.delete_row(at),
        }
    }

    fn insert_col(&mut self, at: usize) {
        match self {
            Doc::Md(t) => t.insert_col(at),
            Doc::Html(h) => h.insert_col(at),
        }
    }

    fn delete_col(&mut self, at: usize) {
        match self {
            Doc::Md(t) => t.delete_col(at),
            Doc::Html(h) => h.delete_col(at),
        }
    }

    fn move_row(&mut self, from: usize, to: usize) -> bool {
        match self {
            Doc::Md(t) => t.move_row(from, to),
            Doc::Html(h) => h.move_row(from, to),
        }
    }

    fn move_col(&mut self, from: usize, to: usize) -> bool {
        match self {
            Doc::Md(t) => t.move_col(from, to),
            Doc::Html(h) => h.move_col(from, to),
        }
    }

    fn paste_block(&mut self, r: usize, c: usize, block: &[Vec<String>]) -> Option<(usize, usize)> {
        match self {
            Doc::Md(t) => t.paste_block(r, c, block),
            Doc::Html(h) => h.paste_block(r, c, block),
        }
    }

    fn has_merge(&self) -> bool {
        matches!(self, Doc::Html(h) if h.has_merge())
    }

    /// 열 제목: 엑셀 식 글자(원본 `ColumnName`).
    fn column_name(i: usize) -> String {
        let mut out = String::new();
        let mut left = i as i64;
        loop {
            out.insert(0, char::from(b'A' + (left % 26) as u8));
            left = left / 26 - 1;
            if left < 0 {
                break;
            }
        }
        out
    }

    /// 열 제목 옆 흐린 표시: 정렬(구분 줄 모양) + HTML 열 폭.
    fn column_label(&self, c: usize) -> String {
        let mark = match self.aligns().get(c).copied().unwrap_or_default() {
            Align::None => "",
            Align::Left => ":--",
            Align::Center => ":-:",
            Align::Right => "--:",
        };
        match self {
            Doc::Html(h) => {
                let w = h.widths.get(c).map_or("", String::as_str);
                [mark, w].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ")
            }
            Doc::Md(_) => mark.to_string(),
        }
    }

    /// 그리드 원천(글 열, 모두 편집 가능, 먹힌 자리만 잠금).
    fn source(&self) -> Rc<dyn GridSource> {
        let cols = self.cols();
        let columns = (0..cols)
            .map(|c| {
                let mut col = GridColumn::new(Self::column_name(c), Some(ColumnType::Text)).type_label(self.column_label(c));
                col.editable = true;
                col.align = match self.aligns().get(c).copied().unwrap_or_default() {
                    Align::Center => lumi_grid::Align::Center,
                    Align::Right => lumi_grid::Align::Right,
                    // 정하지 않은 열은 마크다운이 왼쪽으로 보인다(원본 `MdGridAlignOf`)
                    Align::None | Align::Left => lumi_grid::Align::Left,
                };
                col
            })
            .collect();
        let rows = (0..self.rows()).map(|r| (0..cols).map(|c| Value::Text(self.cell_text(r, c))).collect()).collect();
        let locked = (0..self.rows()).flat_map(|r| (0..cols).map(move |c| (r, c))).filter(|(r, c)| self.covered(*r, *c)).collect();
        Rc::new(CellsSource { columns, rows, locked })
    }
}

/// 표 칸 원천: 글 열 + 먹힌 자리(잠금).
struct CellsSource {
    columns: Vec<GridColumn>,
    rows: Vec<Vec<Value>>,
    locked: HashSet<(usize, usize)>,
}

impl GridSource for CellsSource {
    fn columns(&self) -> &[GridColumn] {
        &self.columns
    }
    fn row_count(&self) -> usize {
        self.rows.len()
    }
    fn value(&self, row: usize, col: usize) -> Value {
        self.rows.get(row).and_then(|r| r.get(col)).cloned().unwrap_or_default()
    }
    fn cell_editable(&self, row: usize, col: usize) -> bool {
        !self.locked.contains(&(row, col))
    }
}

// ───────────────────────── 창 ─────────────────────────

/// 표 편집 동작.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Op {
    RowAbove,
    RowBelow,
    RowDelete,
    ColLeft,
    ColRight,
    ColDelete,
    RowUp,
    RowDown,
    ColMoveLeft,
    ColMoveRight,
    Align(Align),
    Merge,
    Split,
    Clear,
}

pub(crate) struct TableGridEditor {
    doc: Doc,
    pub(crate) grid: Entity<DataGrid>,
    undo: Vec<(Doc, CellPos)>,
    redo: Vec<(Doc, CellPos)>,
    /// 무엇이든 고쳤다(되쓰기·버리기 확인).
    dirty: bool,
    /// HTML 표: 커서 열의 폭 칸.
    width: Option<Entity<InputState>>,
    /// 폭 칸이 가리키는 열(커서 열이 바뀌면 칸 글을 바꾼다).
    width_col: Rc<Cell<usize>>,
    /// 폭을 이어 치는 열(그동안 실행 취소 한 단위).
    width_streak: Option<usize>,
    _subs: Vec<Subscription>,
}

impl TableGridEditor {
    fn new(doc: Doc, cursor: CellPos, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let html = doc.is_html();
        let source = doc.source();
        let heading = doc.heading_rows();
        let enter = enter_pref(cx);
        let grid = cx.new(|cx| {
            let mut g = DataGrid::new(cx);
            g.set_header_tools(false, cx);
            g.set_striped(Some(false), cx);
            g.set_row_numbers_visible(true, cx);
            g.set_editable(true, None, cx);
            g.set_heading_rows(heading, cx);
            g.set_enter_commit(enter);
            g.replace_source(source, cursor, cx);
            g
        });
        grid.update(cx, |g, cx| {
            let focus = g.focus_handle(cx);
            g.on_context_menu(move |m, _, _| context_menu(m, html, focus.clone()));
        });
        let mut subs = vec![cx.subscribe_in(&grid, window, |v: &mut Self, _, ev: &GridEvent, window, cx| v.on_grid_event(ev, window, cx))];
        let width_col = Rc::new(Cell::new(cursor.col));
        let width = match &doc {
            Doc::Html(h) => {
                let text = h.widths.get(cursor.col).cloned().unwrap_or_default();
                let input = cx.new(|cx| InputState::new(window, cx).default_value(text));
                let col = width_col.clone();
                subs.push(cx.subscribe_in(&input, window, move |v: &mut Self, input, ev: &InputEvent, window, cx| {
                    if matches!(ev, InputEvent::Change) {
                        let w = input.read(cx).value().trim().to_string();
                        v.set_width(col.get(), w, window, cx);
                    }
                }));
                Some(input)
            }
            Doc::Md(_) => None,
        };
        Self { doc, grid, undo: Vec::new(), redo: Vec::new(), dirty: false, width, width_col, width_streak: None, _subs: subs }
    }

    #[cfg(test)]
    pub(crate) fn doc(&self) -> &Doc {
        &self.doc
    }

    #[cfg(test)]
    pub(crate) fn is_dirty(&self) -> bool {
        self.dirty
    }

    fn cursor(&self, cx: &App) -> CellPos {
        self.grid.read(cx).model().cursor()
    }

    fn rect(&self, cx: &App) -> SelRect {
        self.grid.read(cx).model().selection_rect()
    }

    /// 그리드가 받아 둔 칸 편집(편집 오버레이)을 표로 거둔다. 거둔 것이 있으면 참(실행 취소 한 단위).
    fn harvest(&mut self, cx: &App) -> bool {
        let model = self.grid.read(cx).model();
        let overlay = model.overlay();
        let edits: Vec<(usize, usize, String)> = overlay
            .modified_rows()
            .into_iter()
            .flat_map(|r| overlay.row_edits(r).map(move |(c, v)| (r, c, lumi_grid::edit_text(v))).collect::<Vec<_>>())
            .collect();
        if edits.is_empty() {
            return false;
        }
        let cursor = model.cursor();
        self.push_undo(self.doc.clone(), cursor);
        for (r, c, text) in edits {
            self.doc.set_cell(r, c, text);
        }
        self.dirty = true;
        true
    }

    fn push_undo(&mut self, doc: Doc, cursor: CellPos) {
        self.width_streak = None;
        self.undo.push((doc, cursor));
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// 표를 그리드에 다시 싣는다(편집 표시는 지우고 커서는 `cursor`, `select`면 그 범위를 고른다).
    fn reload(&mut self, cursor: CellPos, select: Option<(CellPos, CellPos)>, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.doc.source();
        let heading = self.doc.heading_rows();
        self.grid.update(cx, |g, cx| {
            g.set_heading_rows(heading, cx);
            g.replace_source(source, cursor, cx);
            if let Some((anchor, end)) = select {
                g.update_model(cx, |m| {
                    let mut s = Selection::cell(anchor);
                    s.cursor = end;
                    m.selection = s;
                });
            }
            g.focus(window, cx);
        });
        self.sync_width(true, window, cx);
        cx.notify();
    }

    /// 커서 열의 폭 칸 글을 맞춘다(HTML 표). `force`면 같은 열이어도(실행 취소로 폭이 바뀐 경우).
    fn sync_width(&mut self, force: bool, window: &mut Window, cx: &mut Context<Self>) {
        let col = self.cursor(cx).col;
        let Some(input) = self.width.clone() else { return };
        if self.width_col.get() == col && !force {
            return;
        }
        self.width_col.set(col);
        let text = match &self.doc {
            Doc::Html(h) => h.widths.get(col).cloned().unwrap_or_default(),
            Doc::Md(_) => return,
        };
        if input.read(cx).value().trim() != text {
            // 칸 글만 맞춘다(바뀜 알림이 표를 다시 고치지 않게 같은 값이면 건드리지 않는다)
            input.update(cx, |s, cx| s.set_value(text, window, cx));
        }
        cx.notify();
    }

    fn set_width(&mut self, col: usize, w: String, window: &mut Window, cx: &mut Context<Self>) {
        let Doc::Html(h) = &mut self.doc else { return };
        if h.widths.get(col).is_none_or(|x| *x == w) {
            return;
        }
        let before = self.doc.clone();
        if let Doc::Html(h) = &mut self.doc {
            h.widths[col] = w;
        }
        // 한 열 폭을 이어 치는 동안은 실행 취소 한 단위
        if self.width_streak != Some(col) {
            self.push_undo(before, self.cursor(cx));
            self.width_streak = Some(col);
        }
        self.dirty = true;
        // 머리글 표시만 바뀐다 — 초점은 폭 칸에 두고 그리드만 다시 싣는다
        let source = self.doc.source();
        let cursor = self.cursor(cx);
        self.grid.update(cx, |g, cx| g.replace_source(source, cursor, cx));
        let _ = window;
        cx.notify();
    }

    fn on_grid_event(&mut self, ev: &GridEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            GridEvent::ChangesChanged => {
                if self.harvest(cx) {
                    let cursor = self.cursor(cx);
                    // 편집기를 닫은 뒤라 초점은 그리드에 있다(다시 실어 편집 표시를 지운다)
                    let source = self.doc.source();
                    self.grid.update(cx, |g, cx| g.replace_source(source, cursor, cx));
                    cx.notify();
                }
            }
            GridEvent::SelectionChanged => {
                self.sync_width(false, window, cx);
            }
            GridEvent::EditRejected(EditRejection::ReadOnlyCell { .. }) => super::info(window, cx, t!("mdmedia.thtml.covered")),
            _ => {}
        }
    }

    /// 열린 칸 편집을 확정하고 거둔다. 확정하지 못하면 `false`(글 열이라 실제로는 늘 된다).
    fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let ok = self.grid.update(cx, |g, cx| g.flush_editor(window, cx));
        self.harvest(cx);
        ok
    }

    /// 표 동작(단추·문맥 메뉴·키 공용).
    pub(crate) fn apply(&mut self, op: Op, window: &mut Window, cx: &mut Context<Self>) {
        if !self.commit(window, cx) {
            return;
        }
        let cur = self.cursor(cx);
        let rect = self.rect(cx);
        let before = self.doc.clone();
        let (rows, cols) = (self.doc.rows(), self.doc.cols());
        let md = !self.doc.is_html();
        let mut next = cur;
        let mut select = None;
        // 옮기기는 병합이 있는 HTML 표에서 거절한다
        let moving = matches!(op, Op::RowUp | Op::RowDown | Op::ColMoveLeft | Op::ColMoveRight);
        if moving && self.doc.has_merge() {
            super::info(window, cx, t!("mdmedia.thtml.structure_locked"));
            return;
        }
        match op {
            Op::RowAbove => {
                // 머리글(0) 위에는 넣지 못한다(파이프 표는 1 로 민다)
                let at = if md { cur.row.max(1) } else { cur.row };
                self.doc.insert_row(at);
                next.row = at;
            }
            Op::RowBelow => {
                let at = match &self.doc {
                    Doc::Html(h) => {
                        let (ar, ac) = h.anchor_of(cur.row, cur.col).unwrap_or((cur.row, cur.col));
                        ar + h.rows[ar][ac].row_span.max(1)
                    }
                    Doc::Md(_) => cur.row + 1,
                };
                self.doc.insert_row(at);
                next.row = at;
            }
            Op::RowDelete => {
                if md && rect.rows.start == 0 && rect.rows.end == 1 {
                    super::info(window, cx, t!("ins.table.header_kept"));
                    return;
                }
                for r in rect.rows.clone().rev() {
                    self.doc.delete_row(r);
                }
                next.row = rect.rows.start.min(self.doc.rows().saturating_sub(1));
            }
            Op::ColLeft => {
                self.doc.insert_col(cur.col);
            }
            Op::ColRight => {
                self.doc.insert_col(cur.col + 1);
                next.col = cur.col + 1;
            }
            Op::ColDelete => {
                for c in rect.cols.clone().rev() {
                    self.doc.delete_col(c);
                }
                next.col = rect.cols.start.min(self.doc.cols().saturating_sub(1));
            }
            Op::RowUp if cur.row > 0 && self.doc.move_row(cur.row, cur.row - 1) => next.row = cur.row - 1,
            Op::RowDown if cur.row + 1 < rows && self.doc.move_row(cur.row, cur.row + 1) => next.row = cur.row + 1,
            Op::ColMoveLeft if cur.col > 0 && self.doc.move_col(cur.col, cur.col - 1) => next.col = cur.col - 1,
            Op::ColMoveRight if cur.col + 1 < cols && self.doc.move_col(cur.col, cur.col + 1) => next.col = cur.col + 1,
            Op::RowUp | Op::RowDown | Op::ColMoveLeft | Op::ColMoveRight => {}
            Op::Align(a) => {
                for c in rect.cols.clone() {
                    if let Some(x) = self.doc.aligns_mut().get_mut(c) {
                        *x = a;
                    }
                }
                select = Some((CellPos::new(rect.rows.start, rect.cols.start), CellPos::new(rect.rows.end - 1, rect.cols.end - 1)));
            }
            Op::Merge => {
                let Doc::Html(h) = &mut self.doc else { return };
                let mut probe = h.clone();
                let (r0, c0, r1, c1) = (rect.rows.start, rect.cols.start, rect.rows.end - 1, rect.cols.end - 1);
                match probe.merge(r0, c0, r1, c1) {
                    Ok(true) => {
                        // 사라지는 글이 있으면 먼저 묻는다(원본: 왼쪽 위 칸의 글만 남는다)
                        let view = cx.entity().downgrade();
                        lumi_shell::choice::open_choice(
                            "HelpInsertTable",
                            || t!("mdmedia.thtml.merge_title"),
                            || t!("mdmedia.thtml.merge_lost"),
                            None,
                            vec![
                                lumi_shell::choice::Choice::new(|| t!("common.ok"), ButtonVariant::Primary, move |window, cx| {
                                    let probe = probe.clone();
                                    let _ = view.update(cx, |v, cx| v.replace_doc(Doc::Html(probe), CellPos::new(r0, c0), window, cx));
                                }),
                                lumi_shell::choice::Choice::cancel(),
                            ],
                            1,
                            window,
                            cx,
                        );
                        return;
                    }
                    Ok(false) => {
                        *h = probe;
                        next = CellPos::new(r0, c0);
                    }
                    Err(e) => {
                        super::info(window, cx, merge_error(e));
                        return;
                    }
                }
            }
            Op::Split => {
                let Doc::Html(h) = &mut self.doc else { return };
                if let Err(e) = h.split(cur.row, cur.col) {
                    super::info(window, cx, merge_error(e));
                    return;
                }
                if let Some((ar, ac)) = h.anchor_of(cur.row, cur.col) {
                    next = CellPos::new(ar, ac);
                }
            }
            Op::Clear => {
                for r in rect.rows.clone() {
                    for c in rect.cols.clone() {
                        self.doc.set_cell(r, c, String::new());
                    }
                }
                select = Some((CellPos::new(rect.rows.start, rect.cols.start), CellPos::new(rect.rows.end - 1, rect.cols.end - 1)));
            }
        }
        if self.doc != before {
            self.push_undo(before, cur);
            self.dirty = true;
        }
        self.reload(next, select, window, cx);
    }

    /// 확인을 거친 새 표(병합 확인 뒤).
    fn replace_doc(&mut self, doc: Doc, cursor: CellPos, window: &mut Window, cx: &mut Context<Self>) {
        if doc == self.doc {
            return;
        }
        let before = std::mem::replace(&mut self.doc, doc);
        self.push_undo(before, self.cursor(cx));
        self.dirty = true;
        self.reload(cursor, None, window, cx);
    }

    pub(crate) fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(window, cx);
        let Some((doc, cursor)) = self.undo.pop() else { return };
        let now = self.cursor(cx);
        self.redo.push((std::mem::replace(&mut self.doc, doc), now));
        self.dirty = true;
        self.reload(cursor, None, window, cx);
    }

    pub(crate) fn redo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(window, cx);
        let Some((doc, cursor)) = self.redo.pop() else { return };
        let now = self.cursor(cx);
        self.undo.push((std::mem::replace(&mut self.doc, doc), now));
        self.dirty = true;
        self.reload(cursor, None, window, cx);
    }

    /// 선택 범위를 탭 글로 복사(엑셀에 붙여넣을 수 있다). 먹힌 자리는 빈 칸.
    pub(crate) fn copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(window, cx);
        let rect = self.rect(cx);
        if rect.is_empty() {
            return;
        }
        let rows: Vec<Vec<String>> = rect.rows.clone().map(|r| rect.cols.clone().map(|c| self.doc.copy_text(r, c)).collect()).collect();
        cx.write_to_clipboard(ClipboardItem::new_string(tabletext::rows_to_tsv(&rows)));
    }

    /// 글 붙여넣기: 덩어리면 선택 왼쪽 위부터 덮어쓰고 모자라면 행·열을 늘린다. 한 칸 글을 여러 칸 위에 붙이면 모두 채운다.
    pub(crate) fn paste_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.commit(window, cx) {
            return;
        }
        let block = tabletext::paste_rows(text);
        if block.is_empty() {
            return;
        }
        let rect = self.rect(cx);
        let cur = self.cursor(cx);
        let before = self.doc.clone();
        let html = self.doc.is_html();
        let (start, end) = if block.len() == 1 && block[0].len() == 1 && rect.rows.len() * rect.cols.len() > 1 {
            let value = &block[0][0];
            for r in rect.rows.clone() {
                for c in rect.cols.clone() {
                    let text = if html { html_escape(value) } else { value.clone() };
                    self.doc.set_cell(r, c, text);
                }
            }
            (CellPos::new(rect.rows.start, rect.cols.start), CellPos::new(rect.rows.end - 1, rect.cols.end - 1))
        } else {
            let at = CellPos::new(rect.rows.start, rect.cols.start);
            let Some((r1, c1)) = self.doc.paste_block(at.row, at.col, &block) else { return };
            (at, CellPos::new(r1, c1))
        };
        if self.doc != before {
            self.push_undo(before, cur);
            self.dirty = true;
        }
        self.reload(start, Some((start, end)), window, cx);
    }

    fn paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
            self.paste_text(&text, window, cx);
        }
    }

    fn set_enter(&mut self, mv: CommitMove, cx: &mut Context<Self>) {
        cx.set_global(EnterPref(mv));
        self.grid.update(cx, |g, _| g.set_enter_commit(mv));
        cx.notify();
    }

    fn set_head_row(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(window, cx);
        let before = self.doc.clone();
        if let Doc::Html(h) = &mut self.doc {
            h.head_rows = usize::from(on);
        }
        if self.doc != before {
            self.push_undo(before, self.cursor(cx));
            self.dirty = true;
        }
        let cur = self.cursor(cx);
        self.reload(cur, None, window, cx);
    }

    /// 확인: 고친 표를 거둔다. 문서에 쓸 글(고친 것이 없으면 `None`).
    fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<String> {
        self.commit(window, cx);
        self.dirty.then(|| render_doc(&self.doc))
    }
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn merge_error(e: MergeError) -> String {
    t!(match e {
        MergeError::AlreadyMerged => "mdmedia.thtml.already_merged",
        MergeError::NotMerged => "mdmedia.thtml.not_merged",
        MergeError::TooSmall => "mdmedia.thtml.select_first",
        MergeError::OutOfRange => "mdmedia.thtml.edge",
    })
}

/// 칸 문맥 메뉴(오른쪽 단추). 항목은 이 창의 액션이라 키와 같은 길로 간다.
fn context_menu(m: PopupMenu, html: bool, focus: FocusHandle) -> PopupMenu {
    let m = m
        .action_context(focus)
        .menu(t!("ins.table.copy"), Box::new(CopyCells))
        .menu(t!("ins.table.paste"), Box::new(PasteCells))
        .menu(t!("ins.table.clear"), Box::new(ClearCells))
        .separator()
        .menu(t!("ins.table.row_above"), Box::new(RowAbove))
        .menu(t!("ins.table.row_below"), Box::new(RowBelow))
        .menu(t!("ins.table.row_delete"), Box::new(RowDelete))
        .separator()
        .menu(t!("ins.table.col_left"), Box::new(ColLeft))
        .menu(t!("ins.table.col_right"), Box::new(ColRight))
        .menu(t!("ins.table.col_delete"), Box::new(ColDelete))
        .separator()
        .menu(t!("ins.table.row_up"), Box::new(RowUp))
        .menu(t!("ins.table.row_down"), Box::new(RowDown))
        .menu(t!("ins.table.col_move_left"), Box::new(ColMoveLeft))
        .menu(t!("ins.table.col_move_right"), Box::new(ColMoveRight))
        .separator();
    let m = if html { m.menu(t!("mdmedia.thtml.merge"), Box::new(MergeCells)).menu(t!("mdmedia.thtml.split"), Box::new(SplitCells)).separator() } else { m };
    m.menu(t!("ins.table.align_left"), Box::new(AlignLeft))
        .menu(t!("ins.table.align_center"), Box::new(AlignCenter))
        .menu(t!("ins.table.align_right"), Box::new(AlignRight))
        .menu(t!("ins.table.align_none"), Box::new(AlignNone))
}

impl Render for TableGridEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let html = self.doc.is_html();
        let tip_ctx = Some(GRID_KEYS);
        let btn = |id: &'static str, icon: Lucide, tip: String, action: &dyn Action, op: Op, cx: &mut Context<Self>| {
            chrome::icon_button(id, icon, IconSize::Medium, cx).tooltip_with_action(tip, action, tip_ctx).on_click(cx.listener(move |v, _, window, cx| v.apply(op, window, cx)))
        };
        let sep = |cx: &App| chrome::toolbar_separator(Bar::Subbar, cx);
        let enter = enter_pref(cx);
        let enter_short = match enter {
            CommitMove::Stay => t!("ins.table.enter_short_stay"),
            CommitMove::Right => t!("ins.table.enter_short_right"),
            _ => t!("ins.table.enter_short_down"),
        };
        let view = cx.entity().downgrade();
        let enter_menu = chrome::chip("md-tg-enter")
            .label(t!("ins.table.enter_caption", key = enter_short))
            .dropdown(true)
            .build(cx)
            .tooltip(t!("ins.table.enter"))
            .dropdown_menu(move |m, _, _| {
                let item = |m: PopupMenu, label: String, mv: CommitMove| {
                    let view = view.clone();
                    m.item(PopupMenuItem::new(label).checked(enter == mv).on_click(move |_, _, cx| {
                        let _ = view.update(cx, |v, cx| v.set_enter(mv, cx));
                    }))
                };
                let m = item(m, t!("ins.table.enter_stay"), CommitMove::Stay);
                let m = item(m, t!("ins.table.enter_right"), CommitMove::Right);
                item(m, t!("ins.table.enter_down"), CommitMove::Down)
            });
        let can_undo = !self.undo.is_empty();
        let can_redo = !self.redo.is_empty();
        let tools = chrome::panel_toolbar(Bar::Subbar, cx)
            .child(btn("md-tg-row-above", Lucide::BetweenHorizontalStart, t!("ins.table.row_above"), &RowAbove, Op::RowAbove, cx))
            .child(btn("md-tg-row-below", Lucide::BetweenHorizontalEnd, t!("ins.table.row_below"), &RowBelow, Op::RowBelow, cx))
            .child(btn("md-tg-row-delete", Lucide::ListX, t!("ins.table.row_delete"), &RowDelete, Op::RowDelete, cx))
            .child(sep(cx))
            .child(btn("md-tg-col-left", Lucide::BetweenVerticalStart, t!("ins.table.col_left"), &ColLeft, Op::ColLeft, cx))
            .child(btn("md-tg-col-right", Lucide::BetweenVerticalEnd, t!("ins.table.col_right"), &ColRight, Op::ColRight, cx))
            .child(btn("md-tg-col-delete", Lucide::Grid2x2X, t!("ins.table.col_delete"), &ColDelete, Op::ColDelete, cx))
            .child(sep(cx))
            .child(btn("md-tg-row-up", Lucide::ArrowUp, t!("ins.table.row_up"), &RowUp, Op::RowUp, cx))
            .child(btn("md-tg-row-down", Lucide::ArrowDown, t!("ins.table.row_down"), &RowDown, Op::RowDown, cx))
            .child(btn("md-tg-col-mleft", Lucide::ArrowLeft, t!("ins.table.col_move_left"), &ColMoveLeft, Op::ColMoveLeft, cx))
            .child(btn("md-tg-col-mright", Lucide::ArrowRight, t!("ins.table.col_move_right"), &ColMoveRight, Op::ColMoveRight, cx))
            .child(sep(cx))
            .when(html, |d| {
                d.child(btn("md-tg-merge", Lucide::TableCellsMerge, t!("mdmedia.thtml.merge"), &MergeCells, Op::Merge, cx))
                    .child(btn("md-tg-split", Lucide::TableCellsSplit, t!("mdmedia.thtml.split"), &SplitCells, Op::Split, cx))
                    .child(sep(cx))
            })
            .child(btn("md-tg-al", Lucide::TextAlignStart, t!("ins.table.align_left"), &AlignLeft, Op::Align(Align::Left), cx))
            .child(btn("md-tg-ac", Lucide::TextAlignCenter, t!("ins.table.align_center"), &AlignCenter, Op::Align(Align::Center), cx))
            .child(btn("md-tg-ar", Lucide::TextAlignEnd, t!("ins.table.align_right"), &AlignRight, Op::Align(Align::Right), cx))
            .child(btn("md-tg-an", Lucide::Eraser, t!("ins.table.align_none"), &AlignNone, Op::Align(Align::None), cx))
            .child(sep(cx))
            .child(
                chrome::icon_button("md-tg-undo", Lucide::Undo2, IconSize::Medium, cx)
                    .disabled(!can_undo)
                    .tooltip_with_action(t!("ins.table.undo"), &Undo, tip_ctx)
                    .on_click(cx.listener(|v, _, window, cx| v.undo(window, cx))),
            )
            .child(
                chrome::icon_button("md-tg-redo", Lucide::Redo2, IconSize::Medium, cx)
                    .disabled(!can_redo)
                    .tooltip_with_action(t!("ins.table.redo"), &Redo, tip_ctx)
                    .on_click(cx.listener(|v, _, window, cx| v.redo(window, cx))),
            )
            .child(sep(cx))
            .child(enter_menu);
        // 그리드가 창 대부분을 쓴다(원본: 표 편집은 자리가 곧 쓸모)
        let grid_h = (window.viewport_size().height * 0.55).max(layout::row_h(cx) * 8.);
        let html_row = match (&self.doc, &self.width) {
            (Doc::Html(h), Some(width)) => Some(
                h_flex()
                    .gap(dialog_kit::group_gap(cx))
                    .items_center()
                    .child(Checkbox::new("md-tg-head").small().label(t!("mdmedia.thtml.head_row")).checked(h.head_rows > 0).on_click(cx.listener(
                        |v, on: &bool, window, cx| v.set_head_row(*on, window, cx),
                    )))
                    .child(
                        h_flex()
                            .gap(dialog_kit::label_gap(cx))
                            .items_center()
                            .child(t!("mdmedia.thtml.width", col = Doc::column_name(self.width_col.get())))
                            .child(div().w(px(layout::scale(lumi_theme::ui_font_size(cx).as_f32(), 120.))).child(Input::new(width).small())),
                    ),
            ),
            _ => None,
        };
        v_flex()
            .key_context(CONTEXT)
            .gap(dialog_kit::row_gap(cx))
            .on_action(cx.listener(|v, _: &Undo, w, cx| v.undo(w, cx)))
            .on_action(cx.listener(|v, _: &Redo, w, cx| v.redo(w, cx)))
            .on_action(cx.listener(|v, _: &ClearCells, w, cx| v.apply(Op::Clear, w, cx)))
            .on_action(cx.listener(|v, _: &RowAbove, w, cx| v.apply(Op::RowAbove, w, cx)))
            .on_action(cx.listener(|v, _: &RowBelow, w, cx| v.apply(Op::RowBelow, w, cx)))
            .on_action(cx.listener(|v, _: &RowDelete, w, cx| v.apply(Op::RowDelete, w, cx)))
            .on_action(cx.listener(|v, _: &ColLeft, w, cx| v.apply(Op::ColLeft, w, cx)))
            .on_action(cx.listener(|v, _: &ColRight, w, cx| v.apply(Op::ColRight, w, cx)))
            .on_action(cx.listener(|v, _: &ColDelete, w, cx| v.apply(Op::ColDelete, w, cx)))
            .on_action(cx.listener(|v, _: &RowUp, w, cx| v.apply(Op::RowUp, w, cx)))
            .on_action(cx.listener(|v, _: &RowDown, w, cx| v.apply(Op::RowDown, w, cx)))
            .on_action(cx.listener(|v, _: &ColMoveLeft, w, cx| v.apply(Op::ColMoveLeft, w, cx)))
            .on_action(cx.listener(|v, _: &ColMoveRight, w, cx| v.apply(Op::ColMoveRight, w, cx)))
            .on_action(cx.listener(|v, _: &AlignLeft, w, cx| v.apply(Op::Align(Align::Left), w, cx)))
            .on_action(cx.listener(|v, _: &AlignCenter, w, cx| v.apply(Op::Align(Align::Center), w, cx)))
            .on_action(cx.listener(|v, _: &AlignRight, w, cx| v.apply(Op::Align(Align::Right), w, cx)))
            .on_action(cx.listener(|v, _: &AlignNone, w, cx| v.apply(Op::Align(Align::None), w, cx)))
            .on_action(cx.listener(|v, _: &MergeCells, w, cx| v.apply(Op::Merge, w, cx)))
            .on_action(cx.listener(|v, _: &SplitCells, w, cx| v.apply(Op::Split, w, cx)))
            .on_action(cx.listener(|v, _: &CopyCells, w, cx| v.copy(w, cx)))
            .on_action(cx.listener(|v, _: &PasteCells, w, cx| v.paste(w, cx)))
            // 그리드 기본 동작 중 DB 편집용(새 행은 끝에·지운 행은 줄 긋기·NULL·DEFAULT)은 표 동작으로 바꾸거나 막는다
            .capture_action(cx.listener(|v, _: &lumi_grid::InsertRow, w, cx| {
                cx.stop_propagation();
                v.apply(Op::RowBelow, w, cx);
            }))
            .capture_action(cx.listener(|v, _: &lumi_grid::DeleteRows, w, cx| {
                cx.stop_propagation();
                v.apply(Op::RowDelete, w, cx);
            }))
            .capture_action(cx.listener(|v, _: &lumi_grid::SetNull, w, cx| {
                cx.stop_propagation();
                v.apply(Op::Clear, w, cx);
            }))
            .capture_action(cx.listener(|v, _: &lumi_grid::Paste, w, cx| {
                cx.stop_propagation();
                v.paste(w, cx);
            }))
            .capture_action(cx.listener(|v, _: &lumi_grid::Copy, w, cx| {
                cx.stop_propagation();
                v.copy(w, cx);
            }))
            .capture_action(cx.listener(|_, _: &lumi_grid::DuplicateRows, _, cx| cx.stop_propagation()))
            .capture_action(cx.listener(|_, _: &lumi_grid::SetDefault, _, cx| cx.stop_propagation()))
            .capture_action(cx.listener(|_, _: &lumi_grid::RevertSelected, _, cx| cx.stop_propagation()))
            .capture_action(cx.listener(|_, _: &lumi_grid::RevertAll, _, cx| cx.stop_propagation()))
            .child(tools)
            .child(div().id("md-tg-grid").h(grid_h).w_full().border_1().border_color(theme.border).child(self.grid.clone()))
            .children(html_row)
    }
}

// ───────────────────────── 열기 ─────────────────────────

/// 시험이 열린 창의 모델·[확인]을 잡는다.
#[cfg(test)]
pub(crate) struct TableGridForTest(pub WeakEntity<TableGridEditor>, pub dialog_kit::FormSubmit);
#[cfg(test)]
impl Global for TableGridForTest {}

/// 캐럿의 파이프 표를 편집 창으로 연다(캐럿 칸에 커서, 원본 `TMdTableContext`).
pub(super) fn open_markdown(window: &mut Window, cx: &mut App) {
    let Some(at) = super::table_at_caret(window, cx) else { return };
    let (row, col) = super::text_and_sel(cx).map_or((0, 0), |(text, sel)| at.cell_at(&text, sel.start));
    let mut table = at.table.clone();
    table.make_rect();
    open(Doc::Md(table), CellPos::new(row, col), at.range, window, cx);
}

/// 캐럿의 HTML 표를 편집 창으로 연다. 표가 아니면 `false`(부르는 쪽이 파이프 표로). 못 읽는 표는 까닭만 알린다.
pub(super) fn open_html_at_caret(window: &mut Window, cx: &mut App) -> bool {
    let Some((range, before)) = super::table_html_ui::html_table_at_caret(cx) else { return false };
    let table = match table_html::parse(&before) {
        Ok(t) => t,
        Err(e) => {
            use gpui_kit::component::WindowExt as _;
            window.push_notification(
                gpui_kit::component::notification::Notification::warning(t!("mdmedia.thtml.fix_manually", reason = super::table_html_ui::reason(&e))),
                cx,
            );
            return true;
        }
    };
    open(Doc::Html(table), CellPos::new(0, 0), range, window, cx);
    true
}

/// 표 글(되쓸 모양).
fn render_doc(doc: &Doc) -> String {
    match doc {
        Doc::Md(t) => t.to_markdown(true),
        Doc::Html(h) => h.to_html(),
    }
}

fn open(doc: Doc, cursor: CellPos, range: Range<usize>, window: &mut Window, cx: &mut App) {
    let html = doc.is_html();
    // 고쳤다가 되돌려 같은 표가 되면 되쓰지 않는다(같은 규칙으로 적은 글끼리 견준다)
    let source = render_doc(&doc);
    let view = cx.new(|cx| TableGridEditor::new(doc, cursor, window, cx));
    let first = view.read(cx).grid.read(cx).focus_handle(cx);
    let weak = view.downgrade();
    let title = if html { "mdmedia.thtml.title" } else { "ins.table.edit_title" };
    let submit_range = range.clone();
    let form = dialog_kit::form_dialog("HelpInsertTable", move || t!(title).into())
        .width(DialogWidth::Xxl)
        .initial_focus(first)
        .on_submit(move |window, cx| {
            let Some(v) = weak.upgrade() else { return true };
            let Some(after) = v.update(cx, |v, cx| v.finish(window, cx)) else { return true };
            if after != source {
                super::replace(submit_range.clone(), after, Some(0..0), window, cx);
                super::success(window, cx, t!(if html { "mdmedia.thtml.edited" } else { "ins.table.edited" }));
            }
            true
        })
        .cancel_guard({
            let weak = view.downgrade();
            move |window, cx| {
                let Some(v) = weak.upgrade() else { return true };
                let dirty = v.update(cx, |v, cx| {
                    v.commit(window, cx);
                    v.dirty
                });
                if dirty {
                    confirm_discard(window, cx);
                }
                !dirty
            }
        });
    let submit = form.submitter();
    #[cfg(test)]
    cx.set_global(TableGridForTest(view.downgrade(), submit.clone()));
    let convert_view = view.downgrade();
    form.open(window, cx, move |d, window, cx| {
        let w = (window.viewport_size().width * 0.85).min(DialogWidth::Xxl.px(cx) * 1.6).max(DialogWidth::Xxl.px(cx).min(window.viewport_size().width));
        let label = t!(if html { "mdmedia.thtml.to_markdown" } else { "ins.table.as_html" });
        let cv = convert_view.clone();
        let range = range.clone();
        let convert_btn = Button::new("md-tg-convert").outline().label(label).on_click(move |_, window, cx| convert(cv.clone(), range.clone(), window, cx));
        d.w(w).child(
            v_flex().gap(dialog_kit::row_gap(cx)).child(view.clone()).child(
                dialog_kit::button_row_with_left(convert_btn, cx)
                    .ok(submit.button("md-tg-ok", t!("common.ok")))
                    .cancel(dialog_kit::cancel_button("md-tg-cancel")),
            ),
        )
    });
}

/// 고친 것을 버릴지 묻는다(Esc·[취소]·×). [버리기]면 표 편집 창을 닫는다.
fn confirm_discard(window: &mut Window, cx: &mut App) {
    lumi_shell::choice::open_choice(
        "HelpInsertTable",
        || t!("ins.table.discard_title"),
        || t!("ins.table.discard_msg"),
        None,
        vec![
            lumi_shell::choice::Choice::new(|| t!("common.ok"), ButtonVariant::Danger, |window, cx| {
                // 확인 창이 닫힌 뒤 표 편집 창을 닫는다
                window.defer(cx, |window, cx| {
                    use gpui_kit::component::WindowExt as _;
                    window.close_dialog(cx);
                });
            }),
            lumi_shell::choice::Choice::cancel(),
        ],
        1,
        window,
        cx,
    );
}

/// 「HTML 표로 바꾸기」(파이프 표) / 「마크다운 표로 바꾸기」(HTML 표): 묻고, 거두고, 바꿔 쓴 뒤 닫는다. 돌아오는 길은 없다.
/// HTML → 마크다운은 병합이 있으면 막고 까닭을 말한다(파이프 표에는 병합 문법이 없다).
pub(crate) fn convert(view: WeakEntity<TableGridEditor>, range: Range<usize>, window: &mut Window, cx: &mut App) {
    let Some(v) = view.upgrade() else { return };
    let doc = v.update(cx, |v, cx| {
        v.commit(window, cx);
        v.doc.clone()
    });
    let (title, warn, ok, out, done): (&str, &str, &str, String, &str) = match &doc {
        Doc::Md(t) => ("ins.table.to_html_title", "ins.table.to_html_warn", "ins.table.to_html_ok", t.to_html(), "ins.table.converted_html"),
        Doc::Html(h) => {
            let Some(pipe) = h.to_table() else {
                super::info(window, cx, t!("mdmedia.thtml.merged_cells"));
                return;
            };
            ("mdmedia.thtml.to_markdown", "mdmedia.thtml.to_md_warn", "ins.table.to_html_ok", pipe.to_markdown(true), "mdmedia.thtml.converted_md")
        }
    };
    lumi_shell::choice::open_choice(
        "HelpInsertTable",
        move || t!(title),
        move || t!(warn),
        None,
        vec![
            lumi_shell::choice::Choice::new(move || t!(ok), ButtonVariant::Primary, move |window, cx| {
                let (range, out) = (range.clone(), out.clone());
                window.defer(cx, move |window, cx| {
                    use gpui_kit::component::WindowExt as _;
                    window.close_dialog(cx);
                    super::replace(range, out, None, window, cx);
                    super::success(window, cx, t!(done));
                });
            }),
            lumi_shell::choice::Choice::cancel(),
        ],
        1,
        window,
        cx,
    );
}
