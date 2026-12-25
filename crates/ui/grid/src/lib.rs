//! lumi-grid: 범용 데이터 그리드. 읽기와 편집(오버레이 + 셀 편집기, M3).
//!
//! - 모델(툴킷 독립, 단위 시험): [`data`](원천·열), [`format`](셀 글자), [`selection`], [`sort`](읽은 행 정렬),
//!   [`copy`](TSV/CSV/JSON/Markdown/SQL INSERT), [`width`](자동 너비), [`geometry`](가상화 계산),
//!   [`overlay`](제출 전 변경), [`edit`](입력 검사·TSV), [`model`](이들을 묶은 [`GridModel`]).
//! - 뷰: [`DataGrid`](GPUI, 보이는 셀만 직접 그린다).
//!
//! 앱이 하는 일: [`init`]으로 키 바인딩, [`DataGrid::set_source`]로 데이터, 문맥 메뉴 항목(복사 변형 등)은
//! [`DataGrid::on_context_menu`]로 넘기고 명령 처리기에서 [`DataGrid::copy_to_clipboard`]를 부른다.

pub mod blob;
pub mod copy;
pub mod data;
pub mod dateformat;
pub mod display;
pub mod edit;
pub mod filter;
pub mod footer;
pub mod format;
pub mod geometry;
pub mod group;
pub mod model;
pub mod numformat;
pub mod overlay;
pub mod selection;
pub mod sort;
pub mod stats;
pub mod timezone;
pub mod view;
pub mod width;

pub use copy::{CopyFormat, SqlInsertOptions, SqlLiteralDialect};
pub use display::{CellFont, EnterAction, FooterLabeler, GridDisplay, display, set_display, set_footer_labels, set_group_bar_hint};
pub use data::{Align, DatasetSource, GridColumn, GridSource, MemorySource, RowsSource, ValueRef};
pub use edit::{EditRejection, edit_text, parse_input, parse_input_in, parse_tsv};
pub use filter::{ColumnFilter, DistinctValue, filter_from, matches_search};
pub use format::{CellKind, CellText, NULL_TEXT, display_text, display_text_full, display_text_in, display_text_ref, display_text_with, display_text_zoned, plain_text};
pub use timezone::{KST_MINUTES, OffsetError, TimeZoneSetting, format_offset, parse_offset};
pub use dateformat::{ColumnDateFormat, DateMask, DateMaskError, DateNames, set_date_names};
pub use numformat::{AutoNumber, ColumnNumberFormat, MaskError, NumberDisplay, NumberMask};
pub use footer::{FOOTER_DISTINCT_MAX, FooterAgg, FooterCell, FooterData};
pub use group::{GroupAggregate, GroupRow};
pub use stats::ColumnStats;
pub use model::{ColumnTotal, DEFAULT_TEXT, GridModel, PendingChanges, SelectionStats, TOTALS_MAX_CELLS};
pub use overlay::{CellInput, CellState, EditOverlay};
pub use selection::{CellPos, SelRect, Selection, SelectionMode};
pub use sort::{SortDir, SortMode, SortState};
pub use view::{BLOB_HOVER_DELAY, DataGrid, GridEvent, blob_image_format};
pub use width::WidthRules;

/// 키 문맥(그리드에 초점이 있을 때).
pub const KEY_CONTEXT: &str = "LumiGrid";

gpui_kit::actions!(
    lumi_grid,
    [
        MoveUp,
        MoveDown,
        MoveLeft,
        MoveRight,
        SelectUp,
        SelectDown,
        SelectLeft,
        SelectRight,
        /// 행의 첫 열(Home).
        MoveRowStart,
        /// 행의 마지막 열(End).
        MoveRowEnd,
        SelectRowStart,
        SelectRowEnd,
        /// 첫 셀(Ctrl+Home).
        MoveFirst,
        /// 마지막 셀(Ctrl+End).
        MoveLast,
        SelectFirst,
        SelectLast,
        PageUp,
        PageDown,
        SelectPageUp,
        SelectPageDown,
        /// 모두 선택.
        SelectAll,
        /// 선택 범위를 TSV로 복사.
        Copy,
        /// 커서 셀 편집 시작(F2). 논리 열은 뒤집는다.
        StartEdit,
        /// 편집기 밖 Enter: 설정([`GridDisplay::enter`])에 따라 편집 시작(기본) 또는 아래 셀로.
        EnterKey,
        /// 편집 확정 후 아래로(편집기 안 Enter).
        CommitEdit,
        /// 편집 확정 후 오른쪽으로(Tab).
        CommitEditNext,
        /// 편집 확정 후 왼쪽으로(Shift+Tab).
        CommitEditPrev,
        /// 편집 취소(Esc).
        CancelEdit,
        /// 선택 셀을 NULL로.
        SetNull,
        /// 선택 셀을 DEFAULT로(새 행만).
        SetDefault,
        /// 새 행.
        InsertRow,
        /// 선택 행 지우기.
        DeleteRows,
        /// 선택 행 복제.
        DuplicateRows,
        /// 선택 범위 되돌리기.
        RevertSelected,
        /// 모든 변경 되돌리기.
        RevertAll,
        /// 클립보드 TSV 붙여넣기.
        Paste,
    ]
);

/// 셀 편집기 키 문맥(그리드 안 편집기에 초점이 있을 때 `LumiGrid > LumiGridEditor > Input`).
pub const EDITOR_CONTEXT: &str = "LumiGridEditor";

/// 키 바인딩(앱 시작 때 한 번). 앱이 같은 키를 레지스트리로 다시 걸면 나중 것이 이긴다.
pub fn init(cx: &mut gpui_kit::App) {
    cx.bind_keys(key_bindings());
}

/// 그리드 키 바인딩 목록(등록 순서). 앱의 키맵 충돌 시험이 이 목록을 읽는다.
pub fn key_bindings() -> Vec<gpui_kit::KeyBinding> {
    use gpui_kit::KeyBinding;
    let c = Some(KEY_CONTEXT);
    let mut out = vec![
        KeyBinding::new("up", MoveUp, c),
        KeyBinding::new("down", MoveDown, c),
        KeyBinding::new("left", MoveLeft, c),
        KeyBinding::new("right", MoveRight, c),
        KeyBinding::new("shift-up", SelectUp, c),
        KeyBinding::new("shift-down", SelectDown, c),
        KeyBinding::new("shift-left", SelectLeft, c),
        KeyBinding::new("shift-right", SelectRight, c),
        KeyBinding::new("home", MoveRowStart, c),
        KeyBinding::new("end", MoveRowEnd, c),
        KeyBinding::new("shift-home", SelectRowStart, c),
        KeyBinding::new("shift-end", SelectRowEnd, c),
        KeyBinding::new("secondary-home", MoveFirst, c),
        KeyBinding::new("secondary-end", MoveLast, c),
        KeyBinding::new("secondary-shift-home", SelectFirst, c),
        KeyBinding::new("secondary-shift-end", SelectLast, c),
        KeyBinding::new("pageup", PageUp, c),
        KeyBinding::new("pagedown", PageDown, c),
        KeyBinding::new("shift-pageup", SelectPageUp, c),
        KeyBinding::new("shift-pagedown", SelectPageDown, c),
        KeyBinding::new("secondary-a", SelectAll, c),
        KeyBinding::new("secondary-c", Copy, c),
        // Tab 은 옆 셀로(그리드 밖으로 초점이 나가지 않게)
        KeyBinding::new("tab", MoveRight, c),
        KeyBinding::new("shift-tab", MoveLeft, c),
        KeyBinding::new("f2", StartEdit, c),
        KeyBinding::new("enter", EnterKey, c),
        KeyBinding::new("secondary-alt-n", SetNull, c),
        KeyBinding::new("secondary-alt-d", SetDefault, c),
        KeyBinding::new("alt-insert", InsertRow, c),
        KeyBinding::new("secondary-y", DeleteRows, c),
        KeyBinding::new("secondary-d", DuplicateRows, c),
        KeyBinding::new("secondary-alt-z", RevertSelected, c),
        KeyBinding::new("secondary-v", Paste, c),
    ];
    // 편집기 안: 입력란의 같은 키(Enter 줄바꿈, Tab 들여쓰기, Esc)보다 나중에 등록해 이긴다.
    // Shift+Enter 는 입력란 것 그대로(줄바꿈).
    let e = Some("LumiGridEditor > Input");
    out.extend([
        KeyBinding::new("enter", CommitEdit, e),
        KeyBinding::new("tab", CommitEditNext, e),
        KeyBinding::new("shift-tab", CommitEditPrev, e),
        KeyBinding::new("escape", CancelEdit, e),
    ]);
    out
}
