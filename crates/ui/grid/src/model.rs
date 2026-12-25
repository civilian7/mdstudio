//! 그리드 모델(툴킷 독립): 원천 + 화면 순서(정렬) + 선택 + 열 너비 + 편집 오버레이.
//! 뷰([`crate::DataGrid`])는 이 모델을 그리기만 한다. 단위 시험은 여기서 한다.
//!
//! 편집(M3): [`GridModel::editable`]이 켜져 있고 열이 [`GridColumn::editable`]일 때 셀을 고칠 수 있다.
//! 변경은 [`EditOverlay`]에 원천 행 번호를 키로 쌓이므로 정렬해도 어긋나지 않는다. 새 행은 정렬과 무관하게 끝에 둔다.
//! 제출은 앱이 [`GridModel::pending`]을 DML 로 바꿔 실행하고, 성공하면 [`GridModel::apply_submitted`]로
//! 돌려받은 값(RETURNING)을 반영한 새 원천을 만든다.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use lumi_data::{ColumnType, Value};

use crate::copy::{CopyFormat, serialize_cols};
use crate::data::{CellVal, ColumnsOverride, GridColumn, GridSource, MemorySource, RowsSource, ValueRef};
use crate::edit::{EditRejection, parse_input_in, parse_tsv};
use crate::filter::{ColumnFilter, DistinctValue, distinct};
use crate::footer::{FooterAcc, FooterAgg, FooterData};
use crate::dateformat::{ColumnDateFormat, DateMask};
use crate::format::{CellKind, CellText, display_text_ref, display_text_zoned, plain_text};
use crate::timezone::TimeZoneSetting;
use crate::numformat::{AutoNumber, ColumnNumberFormat, NumberDisplay, NumberMask, auto_decimals};
use crate::group::{GROUP_ROW, GroupAggregate, GroupRow, GroupState, add_total_ref, path_key};
use crate::overlay::{CellInput, CellState, EditOverlay};
use crate::selection::{CellPos, SelRect, Selection};
use crate::sort::{SortDir, SortMode, SortState, sort_rows};
use crate::stats::ColumnStats;
use crate::width::{SAMPLE_ROWS, WidthRules, estimate_width};

/// 새 행 셀의 DEFAULT 표시.
pub const DEFAULT_TEXT: &str = "<default>";

/// 제출할 변경(전체 행 값, 숨은 열 포함. 원천 행 번호 순서).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PendingChanges {
    /// (원천 행, 원래 값, 지금 값)
    pub modified: Vec<(usize, Vec<Value>, Vec<Value>)>,
    /// (원천 행, 원래 값)
    pub deleted: Vec<(usize, Vec<Value>)>,
    /// (새 행 번호, 셀)
    pub inserted: Vec<(usize, Vec<CellInput>)>,
}

impl PendingChanges {
    pub fn is_empty(&self) -> bool {
        self.modified.is_empty() && self.deleted.is_empty() && self.inserted.is_empty()
    }
    pub fn len(&self) -> usize {
        self.modified.len() + self.deleted.len() + self.inserted.len()
    }
}

/// 선택 범위 요약.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SelectionStats {
    pub cells: usize,
    /// 숫자 셀 수(합계·평균 대상).
    pub numeric: usize,
    pub sum: f64,
}

/// 합계 줄(바닥글)의 열 하나: 보이는 행(필터 통과)의 요약.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColumnTotal {
    /// NULL 이 아닌 셀 수.
    pub count: usize,
    /// 숫자 셀 수(0 이면 합계를 보이지 않는다).
    pub numeric: usize,
    pub sum: f64,
    /// 숫자 셀의 최소·최대(그룹 집계 G3).
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// 숫자가 아닌 셀(글·날짜·날짜시간)의 원본 값 최소·최대(값 정렬 순서). 그룹 집계가 최솟값·최댓값일 때만 잰다.
    pub min_value: Option<Value>,
    pub max_value: Option<Value>,
    /// 정수·고정 소수 셀만의 정확한 합계(Σ 표시, docs/88 4절). `sum`(f64)은 큰 값의 끝자리를 잃는다.
    pub exact_sum: rust_decimal::Decimal,
    /// 실수 셀이 있었거나 정확한 합계가 넘쳤다(그때는 `sum`을 보인다).
    pub inexact: bool,
}

impl ColumnTotal {
    /// 정확한 합계: 숫자 셀이 모두 정수·고정 소수이고 넘치지 않았을 때.
    pub fn exact(&self) -> Option<rust_decimal::Decimal> {
        (self.numeric > 0 && !self.inexact).then_some(self.exact_sum)
    }

    /// 보일 합계 값: 정확하면 고정 소수(정수 열의 정수는 `Int`), 아니면 실수(정수 열은 ±9e15 안에서 `Int`).
    pub fn sum_value(&self, int_column: bool) -> Value {
        use rust_decimal::prelude::ToPrimitive as _;
        match self.exact() {
            Some(d) if int_column && d.fract().is_zero() => d.to_i64().map_or(Value::Decimal(d), Value::Int),
            Some(d) => Value::Decimal(d),
            None if int_column && self.sum.abs() < 9.0e15 => Value::Int(self.sum as i64),
            None => Value::Float(self.sum),
        }
    }
}

/// 합계 줄을 계산할 최대 셀 수(그 뒤는 세지 않고 "앞 N행" 으로 알린다).
pub const TOTALS_MAX_CELLS: usize = 5_000_000;

/// 그리드 모델.
pub struct GridModel {
    source: Rc<dyn GridSource>,
    /// 화면 행 → 원천 행(새 행은 `원천 행 수 + n`).
    order: Vec<usize>,
    sort: Option<SortState>,
    pub sort_mode: SortMode,
    pub selection: Selection,
    widths: Vec<f32>,
    /// 사용자가 끌어서 정한 너비(자동 너비가 덮어쓰지 않는다).
    manual: Vec<bool>,
    overlay: EditOverlay,
    /// 편집할 수 있는가(앱이 결과가 테이블 하나에서 왔고 키가 있을 때 켠다).
    pub editable: bool,
    /// 제출 중 잠금: 앱이 변경을 DB 로 보내는 동안 편집·붙여넣기·행 추가/삭제·되돌리기를 모두 막는다
    /// (보낸 변경과 화면 변경이 어긋나지 않게 — 제출 결과 반영 `apply_submitted`는 지금 변경을 '보냈다'로 본다).
    locked: bool,
    /// 잘린 셀을 다시 읽은 전체 값(원천 행·열). 원천 값 대신 쓴다. 원천이 바뀌면 비운다.
    full: HashMap<(usize, usize), Value>,
    /// 열 필터(열 → 남길 값). 같은 열의 다음 페이지에는 이어 간다.
    filters: BTreeMap<usize, ColumnFilter>,
    /// 사용자가 숨긴 열.
    col_hidden: Vec<bool>,
    /// 왼쪽에 고정한 열 수(가로로 굴려도 그대로).
    frozen: usize,
    /// 열로 그룹화(G3): 그룹 열·접힘·그룹 합계.
    group: GroupState,
    /// 그룹 머리 줄(`order`의 [`GROUP_ROW`] 표시가 가리킨다).
    groups: Vec<GroupRow>,
    /// 데이터 행만의 화면 순서(접힌 그룹 안 행 포함, 새 행은 끝). 그룹이 없으면 `order`와 같다.
    data_order: Vec<usize>,
    /// 그룹 순서로 정렬해 둔 행(접기·펴기·그룹 합계는 다시 정렬하지 않는다).
    group_sorted: Option<crate::group::Sorted>,
    /// 사용자 숫자 서식(열마다, "숫자 서식..." 대화상자). 같은 열의 다음 페이지에는 이어 간다.
    num_user: Vec<ColumnNumberFormat>,
    /// 숫자 자동 서식 켜짐(설정 > 그리드, 뷰가 넣는다. 기본 켬).
    num_auto_on: bool,
    /// 열마다 자동 서식 소수 자릿수(읽은 원천 값 전체의 최댓값, 숫자 값이 없으면 `None`). 원천이 바뀔 때 다시 재고,
    /// 편집·새 행·제출로 들어온 값은 그 값만 견줘 늘린다([`Self::grow_auto`], 줄이지 않는다).
    num_auto: Vec<Option<u32>>,
    /// 열마다 지난 페이지에서 이어 온 자동 자릿수(같은 열의 다음 페이지, 되돌린 뒤 다시 잴 때 이보다 줄이지 않는다).
    num_floor: Vec<Option<u32>>,
    /// 자동 자릿수가 편집·되돌리기로 바뀌어 너비를 다시 맞출 열(사용자가 정한 너비만, 다음 그리기 때 넓히기만).
    num_refit: Vec<bool>,
    /// 열마다 쓰는 숫자 표시(사용자 마스크 > 열 `display_format` > 자동).
    num_effective: Vec<Option<NumberDisplay>>,
    /// 사용자 날짜 서식(열마다, "날짜 서식..." 대화상자). 같은 열의 다음 페이지에는 이어 간다.
    date_user: Vec<ColumnDateFormat>,
    /// 열마다 고른 푸터 집계(`None` = 열 타입 기본값). 같은 열의 다음 페이지에는 이어 간다.
    footer: Vec<Option<FooterAgg>>,
    /// 표시 시간대(설정 > 그리드, 뷰가 그릴 때 넣는다. 기본 KST). 시간대 있는 값의 표시·오프셋 없는 입력에만.
    zone: TimeZoneSetting,
    /// [`Self::set_columns`]가 만든 열 덮어쓰기 원천(`source`와 같은 것일 때만 쓴다). 다시 부르면 이것을 겹쳐 싸지
    /// 않고 안쪽 원천을 다시 감싼다.
    columns_override: Option<Rc<ColumnsOverride>>,
    /// 데이터 판: 셀 값(원천·편집·다시 읽은 값)이나 화면 순서가 바뀔 때마다 올린다(선택 합계 캐시 키).
    rev: u64,
    /// 선택 합계 캐시(상태 표시줄·결과 바닥줄이 그릴 때마다 부른다, docs/88 S5).
    stats_cache: RefCell<Option<(StatsKey, SelectionStats)>>,
    /// 선택 합계를 실제로 계산한 횟수(시험).
    stats_runs: Cell<usize>,
}

/// 선택 합계 캐시 키: 데이터 판 + 선택 행 범위 + 보이는 선택 열.
#[derive(Clone, Debug, PartialEq)]
struct StatsKey {
    rev: u64,
    rows: std::ops::Range<usize>,
    cols: Vec<usize>,
}

impl Default for GridModel {
    fn default() -> Self {
        Self::new(Rc::new(RowsSource::default()))
    }
}

impl GridModel {
    pub fn new(source: Rc<dyn GridSource>) -> Self {
        let mut m = Self {
            source: Rc::new(RowsSource::default()),
            order: Vec::new(),
            sort: None,
            sort_mode: SortMode::default(),
            selection: Selection::default(),
            widths: Vec::new(),
            manual: Vec::new(),
            overlay: EditOverlay::default(),
            editable: false,
            locked: false,
            full: HashMap::new(),
            filters: BTreeMap::new(),
            col_hidden: Vec::new(),
            frozen: 0,
            group: GroupState::default(),
            groups: Vec::new(),
            data_order: Vec::new(),
            group_sorted: None,
            num_user: Vec::new(),
            num_auto_on: true,
            num_auto: Vec::new(),
            num_floor: Vec::new(),
            num_refit: Vec::new(),
            num_effective: Vec::new(),
            date_user: Vec::new(),
            footer: Vec::new(),
            zone: TimeZoneSetting::default(),
            columns_override: None,
            rev: 0,
            stats_cache: RefCell::new(None),
            stats_runs: Cell::new(0),
        };
        m.set_source(source, false);
        m
    }

    /// 원천을 바꾼다. `keep_layout`이고 열 이름이 같으면 너비·정렬·선택·필터·숨긴 열·고정을 이어 간다(페이지 넘기기).
    /// 제출 전 변경은 버린다(앱이 먼저 묻는다).
    pub fn set_source(&mut self, source: Rc<dyn GridSource>, keep_layout: bool) {
        let same_columns = keep_layout
            && source.columns().len() == self.source.columns().len()
            && source
                .columns()
                .iter()
                .zip(self.source.columns())
                .all(|(a, b)| a.name == b.name);
        self.source = source;
        self.columns_override = None;
        self.touch();
        self.overlay_mut().clear();
        self.full.clear();
        if !same_columns {
            let n = self.source.columns().len();
            self.widths = vec![0.0; n];
            self.manual = vec![false; n];
            self.sort = None;
            self.selection = Selection::default();
            self.filters.clear();
            self.col_hidden = vec![false; n];
            self.frozen = 0;
            self.group = GroupState::default();
            self.num_user = vec![ColumnNumberFormat::Auto; n];
            self.date_user = vec![ColumnDateFormat::Auto; n];
            self.num_auto = vec![None; n];
            self.num_floor = vec![None; n];
            self.num_refit = vec![false; n];
            self.footer = vec![None; n];
        }
        self.measure_auto(same_columns);
        self.refresh_masks();
        self.resort();
        self.selection.clamp(self.row_count(), self.column_count());
    }

    /// 같은 표의 새 판(구조 편집·실행 취소처럼 앱이 데이터를 다시 만든 경우)으로 바꾼다. 열 수가 같으면 사용자가 끌어 정한
    /// 너비만 남기고(나머지 열은 다음 그리기 때 내용에 맞춰 다시 잰다), 커서는 `cursor`(범위 안으로 자름) 한 칸.
    /// 필터·정렬·숨긴 열·고정·그룹은 새로 시작하고 제출 전 변경은 버린다(앱이 먼저 거둔다).
    pub fn replace_source(&mut self, source: Rc<dyn GridSource>, cursor: CellPos) {
        let same = source.columns().len() == self.column_count();
        let manual = same.then(|| (self.widths.clone(), self.manual.clone()));
        self.set_source(source, false);
        if let Some((widths, manual)) = manual {
            self.widths = widths.iter().zip(&manual).map(|(w, m)| if *m { *w } else { 0.0 }).collect();
            self.manual = manual;
        }
        let (rows, cols) = (self.row_count(), self.column_count());
        if rows > 0 && cols > 0 {
            self.selection = Selection::cell(CellPos::new(cursor.row.min(rows - 1), cursor.col.min(cols - 1)));
        }
    }

    /// 열 정보만 바꾼다(편집 가능 표시 등). 개수가 다르면 무시한다. 행은 복사하지 않고 원천을 감싼다(docs/88 S1).
    pub fn set_columns(&mut self, columns: Vec<GridColumn>) {
        if columns.len() != self.column_count() {
            return;
        }
        self.wrap_source(columns, |_, _| {});
        self.refresh_masks();
    }

    /// 원천을 열 덮어쓰기 원천([`ColumnsOverride`])으로 바꾼다: 다시 읽은 전체 값(`full`)은 원천 값이 되고(비운다),
    /// `patch`가 덮어쓸 셀을 더한다. 이미 감싼 원천이면 겹쳐 싸지 않고 안쪽 원천을 다시 감싼다.
    fn wrap_source(&mut self, columns: Vec<GridColumn>, patch: impl FnOnce(&dyn GridSource, &mut HashMap<(usize, usize), Value>)) {
        let (inner, mut values) = match self.columns_override.take() {
            Some(w) if std::ptr::addr_eq(Rc::as_ptr(&w), Rc::as_ptr(&self.source)) => {
                drop(std::mem::replace(&mut self.source, Rc::new(RowsSource::default())));
                match Rc::try_unwrap(w) {
                    Ok(w) => (w.inner, w.values),
                    Err(w) => (w.inner.clone(), w.values.clone()),
                }
            }
            _ => (self.source.clone(), HashMap::new()),
        };
        values.extend(self.full.drain());
        patch(&*inner, &mut values);
        let wrapped = Rc::new(ColumnsOverride { inner, columns, values });
        self.source = wrapped.clone();
        self.columns_override = Some(wrapped);
        self.touch();
    }

    /// 데이터 판을 올린다(셀 값·화면 순서가 바뀌었다 — 선택 합계 캐시를 버린다).
    fn touch(&mut self) {
        self.rev = self.rev.wrapping_add(1);
    }

    /// 편집 오버레이를 고친다(데이터 판을 올린다).
    fn overlay_mut(&mut self) -> &mut EditOverlay {
        self.touch();
        &mut self.overlay
    }

    pub fn source(&self) -> &Rc<dyn GridSource> {
        &self.source
    }

    pub fn columns(&self) -> &[GridColumn] {
        self.source.columns()
    }

    pub fn column_count(&self) -> usize {
        self.source.columns().len()
    }

    pub fn row_count(&self) -> usize {
        self.order.len()
    }

    /// 화면 행의 원천 행 번호(그룹 머리 줄이면 `None`).
    pub fn source_row(&self, row: usize) -> Option<usize> {
        self.order.get(row).copied().filter(|r| *r < GROUP_ROW)
    }

    /// 원천 행 번호의 화면 행.
    pub fn view_row(&self, source_row: usize) -> Option<usize> {
        self.order.iter().position(|r| *r == source_row)
    }

    /// 화면 순서(원천 행 번호, 그룹 머리 줄은 표시 값 — [`Self::source_row`]·[`Self::group_at`]으로 읽는다).
    pub fn order(&self) -> &[usize] {
        &self.order
    }

    /// 데이터 행의 화면 순서(그룹 머리 줄 빼고, 접힌 그룹 안 행 포함). 내보내기·차트가 쓴다.
    pub fn data_rows(&self) -> &[usize] {
        &self.data_order
    }

    pub fn overlay(&self) -> &EditOverlay {
        &self.overlay
    }

    /// 원천 행·열의 지금 값(고친 값, 새 행 값. DEFAULT 는 NULL).
    pub fn value_at(&self, src: usize, col: usize) -> Value {
        if let Some(cells) = self.overlay.inserted_cells(src) {
            return cells.get(col).map(CellInput::value).unwrap_or_default();
        }
        match self.overlay.edited(src, col) {
            Some(v) => v.clone(),
            None => self.source_value(src, col),
        }
    }

    /// 원천 행·열의 지금 값을 빌려 `f`에 준다(글·바이트를 복제하지 않는다 — 그리기·선택 합계, docs/88 S5·S10).
    /// 규칙은 [`Self::value_at`]과 같다.
    fn with_value<R>(&self, src: usize, col: usize, f: impl FnOnce(ValueRef<'_>) -> R) -> R {
        match self.value_ref_at(src, col) {
            Some(v) => f(v),
            None => {
                let v = self.source.value(src, col);
                f(ValueRef::of(&v))
            }
        }
    }

    /// 원천 행·열의 지금 값을 빌린다([`Self::value_at`]과 같은 규칙). 원천이 빌려 줄 수 없으면 `None`.
        fn value_ref_at(&self, src: usize, col: usize) -> Option<ValueRef<'_>> {
        if let Some(cells) = self.overlay.inserted_cells(src) {
            return Some(match cells.get(col) {
                Some(CellInput::Value(v)) => ValueRef::of(v),
                _ => ValueRef::Null,
            });
        }
        if let Some(v) = self.overlay.edited(src, col).or_else(|| self.full.get(&(src, col))) {
            return Some(ValueRef::of(v));
        }
        self.source.value_ref(src, col)
    }

    /// 빌릴 수 있으면 빌린 값, 아니면 가진 값(정렬·그룹·집계, docs/88 10.3 Q4).
        fn cell_val(&self, src: usize, col: usize) -> CellVal<'_> {
        match self.value_ref_at(src, col) {
            Some(v) => CellVal::Ref(v),
            None => CellVal::Own(self.source.value(src, col)),
        }
    }

    /// 원천 값(다시 읽은 전체 값이 있으면 그것).
    fn source_value(&self, src: usize, col: usize) -> Value {
        match self.full.get(&(src, col)) {
            Some(v) => v.clone(),
            None => self.source.value(src, col),
        }
    }

    /// 원천 셀이 잘려 있는가(전체 값을 읽었거나 고쳤으면 아님).
    fn src_truncated(&self, src: usize, col: usize) -> bool {
        src < self.source.row_count()
            && self.overlay.edited(src, col).is_none()
            && !self.full.contains_key(&(src, col))
            && self.source.is_truncated(src, col)
    }

    /// 화면 셀이 잘려 있는가(값 보기·전체 읽기).
    pub fn is_truncated(&self, row: usize, col: usize) -> bool {
        self.source_row(row).is_some_and(|src| src < self.source.row_count() && col < self.column_count() && self.src_truncated(src, col))
    }

    /// 화면 셀이 잘렸으면 원래 크기(바이트, 드라이버가 알려 준 값).
    pub fn truncated_bytes(&self, row: usize, col: usize) -> Option<usize> {
        let src = self.source_row(row)?;
        self.src_truncated(src, col).then(|| self.source.truncated_bytes(src, col)).flatten()
    }

    /// 화면 셀의 지금 값(값 보기).
    pub fn cell_value(&self, row: usize, col: usize) -> Option<Value> {
        let src = self.source_row(row)?;
        (col < self.column_count()).then(|| self.value_at(src, col))
    }

    /// 잘린 셀의 전체 값을 넣는다(원천 행·열). 그 셀은 더 이상 잘린 셀이 아니고 편집할 수 있다.
    pub fn set_full_value(&mut self, src: usize, col: usize, value: Value) {
        if src < self.source.row_count() && col < self.column_count() {
            self.full.insert((src, col), value);
            self.touch();
        }
    }

    /// 다시 읽은 전체 값 수(시험·상태).
    pub fn full_value_count(&self) -> usize {
        self.full.len()
    }

    /// 행 전체 원래 값(숨은 열 포함).
    fn original_row(&self, src: usize) -> Vec<Value> {
        let n = self.column_count();
        (0..n)
            .map(|c| self.source_value(src, c))
            .chain((0..self.source.hidden_count()).map(|i| self.source.hidden_value(src, i)))
            .collect()
    }

    /// 행 전체 지금 값(숨은 열 포함).
    fn current_row(&self, src: usize) -> Vec<Value> {
        if let Some(cells) = self.overlay.inserted_cells(src) {
            return cells.iter().map(CellInput::value).collect();
        }
        let mut row = self.original_row(src);
        for (c, v) in self.overlay.row_edits(src) {
            row[c] = v.clone();
        }
        row
    }

    /// 화면 셀 글자.
    pub fn cell_text(&self, row: usize, col: usize) -> CellText {
        let Some(src) = self.source_row(row) else {
            return CellText { text: String::new(), kind: CellKind::Normal };
        };
        if let Some(CellInput::Default) = self.overlay.inserted_cells(src).and_then(|c| c.get(col)) {
            return CellText { text: DEFAULT_TEXT.to_string(), kind: CellKind::Null };
        }
        let truncated = self.src_truncated(src, col);
        self.with_value(src, col, |v| display_text_ref(v, self.number_display(col), self.date_display(col), self.zone, truncated))
    }

    // ── 표시 시간대(표시·오프셋 없는 입력만 — 값·정렬·거르기·기본 복사는 원본 절대 시각) ──

    /// 지금 표시 시간대.
    pub fn time_zone(&self) -> TimeZoneSetting {
        self.zone
    }

    /// 표시 시간대를 바꾼다(설정). 바뀌었으면 `true`이고, 사용자가 너비를 정하지 않은 시간대 있는 열은 너비를 다시 잰다.
    pub fn set_time_zone(&mut self, zone: TimeZoneSetting) -> bool {
        if self.zone == zone {
            return false;
        }
        self.zone = zone;
        for c in 0..self.column_count() {
            let tz = self.columns()[c].column_type == Some(ColumnType::DateTimeTz)
                || (self.columns()[c].column_type.is_none()
                    && (0..self.source.row_count().min(SAMPLE_ROWS)).any(|r| matches!(self.value_at(r, c), Value::DateTimeTz(_))));
            if tz && !self.manual[c] {
                self.widths[c] = 0.0; // 다음 그리기 때 자동 너비
            }
        }
        true
    }

    // ── 숫자 서식(표시만 — 값·정렬·거르기·편집·기본 복사는 원본 값) ──

    /// 자동 서식 소수 자릿수를 원천 값 전체에서 잰다(열마다 한 번, 원천이 바뀔 때만). `keep`이면(같은 열의 다음
    /// 페이지) 지난 값보다 줄이지 않는다 — 굴리거나 더 읽어도 열 서식이 바뀌어 깜빡이지 않게.
    fn measure_auto(&mut self, keep: bool) {
        let n = self.column_count();
        self.num_auto.resize(n, None);
        self.num_floor.resize(n, None);
        self.num_refit.resize(n, false);
        let rows = self.source.row_count();
        for c in 0..n {
            let t = self.source.columns()[c].column_type;
            let found = match t {
                Some(ColumnType::Int) => Some(0),
                Some(ColumnType::Float | ColumnType::Decimal) | None => auto_decimals((0..rows).map(|r| self.source.value(r, c))),
                Some(_) => None,
            };
            let old = if keep { self.num_auto[c] } else { None };
            self.num_floor[c] = old;
            self.num_auto[c] = max_decimals(old, found);
        }
    }

    /// 되돌린 값이 그 열 자동 자릿수를 정했을 수 있으면(값의 자릿수 = 지금 자릿수) 그 열을 지금 값 전체로 다시 잰다
    /// (줄어들 수 있다, 지난 페이지에서 이어 온 자릿수보다는 줄이지 않는다). 열마다 한 번. 다시 잰 열 수.
    fn shrink_auto_after_revert(&mut self, reverted: &[(usize, Value)]) -> usize {
        let mut cols: Vec<usize> = reverted
            .iter()
            .filter(|(c, v)| {
                let now = self.num_auto.get(*c).copied().flatten();
                now.is_some() && auto_decimals(std::iter::once(v.clone())) == now
            })
            .map(|(c, _)| *c)
            .collect();
        cols.sort_unstable();
        cols.dedup();
        for &c in &cols {
            self.remeasure_auto(c);
        }
        cols.len()
    }

    /// 열 하나의 자동 자릿수를 지금 값(고친 값·새 행 포함, 지운 표시 행도 화면에 있으니 포함)으로 다시 잰다.
    /// 바뀌면 그 열 숫자 표시와 너비 맞춤 표시를 갱신한다.
    pub fn remeasure_auto(&mut self, col: usize) {
        let Some(column) = self.source.columns().get(col) else { return };
        let found = match column.column_type {
            Some(ColumnType::Int) => Some(0),
            Some(ColumnType::Float | ColumnType::Decimal) | None => {
                let rows = self.source.row_count();
                let inserted: Vec<usize> = self.overlay.inserted_rows().collect();
                auto_decimals((0..rows).chain(inserted).map(|r| self.value_at(r, col)))
            }
            Some(_) => None,
        };
        let new = max_decimals(self.num_floor.get(col).copied().flatten(), found);
        if self.num_auto.get(col).is_some_and(|old| *old != new) {
            self.num_auto[col] = new;
            self.refresh_number(col);
        }
    }

    /// 열 `col`의 숫자 표시를 다시 정하고, 표시가 바뀌었으면 너비를 맞추게 한다(자동 너비 열 = 다음 그리기 때 다시
    /// 재기, 사용자가 정한 너비 = 다음 그리기 때 넓히기만 — 숫자 서식을 바꿀 때와 같은 규칙).
    fn refresh_number(&mut self, col: usize) {
        let (Some(user), true) = (self.num_user.get(col).cloned(), col < self.num_effective.len()) else { return };
        let next = self.resolve_number(col, &user);
        if self.num_effective[col] == next {
            return;
        }
        self.num_effective[col] = next;
        if col < self.widths.len() {
            if self.manual[col] {
                self.num_refit[col] = true;
            } else {
                self.widths[col] = 0.0;
            }
        }
    }

    /// 편집·새 행으로 들어온 값 하나로 자동 서식 자릿수를 늘린다(전체를 다시 재지 않고 그 값만 견준다, 줄이지 않는다).
    /// 정수 열은 0 그대로, 숫자가 아닌 값·숫자가 아닌 열은 무시. 바뀌면 그 열의 숫자 표시만 다시 정한다.
    fn grow_auto(&mut self, col: usize, value: &Value) {
        let Some(column) = self.source.columns().get(col) else { return };
        if !matches!(column.column_type, Some(ColumnType::Float | ColumnType::Decimal) | None) {
            return;
        }
        let Some(d) = auto_decimals(std::iter::once(value.clone())) else { return };
        let Some(slot) = self.num_auto.get_mut(col) else { return };
        if slot.is_some_and(|old| old >= d) {
            return;
        }
        *slot = Some(slot.map_or(d, |old| old.max(d)));
        self.refresh_number(col);
    }

    /// 열마다 쓰는 숫자 표시를 다시 정한다.
    fn refresh_masks(&mut self) {
        let n = self.column_count();
        self.num_user.resize(n, ColumnNumberFormat::Auto);
        self.date_user.resize(n, ColumnDateFormat::Auto);
        self.num_auto.resize(n, None);
        self.num_effective = (0..n).map(|c| self.resolve_number(c, &self.num_user[c])).collect();
    }

    /// 사용자 서식 `user`를 열 `col`에 쓰면 나올 숫자 표시(대화상자 미리 보기도 쓴다).
    pub fn resolve_number(&self, col: usize, user: &ColumnNumberFormat) -> Option<NumberDisplay> {
        match user {
            ColumnNumberFormat::Mask(m) => Some(NumberDisplay::Mask(m.clone())),
            ColumnNumberFormat::Plain => None,
            ColumnNumberFormat::Auto => {
                let column = self.source.columns().get(col)?;
                match column.display_format.as_deref().filter(|m| !m.trim().is_empty()) {
                    Some(m) => Some(NumberDisplay::Mask(NumberMask::lenient(m))),
                    None if self.num_auto_on => self.num_auto.get(col).copied().flatten().map(|decimals| NumberDisplay::Auto(AutoNumber { decimals })),
                    None => None,
                }
            }
        }
    }

    /// 열에 쓰는 숫자 표시(사용자 마스크 > 열 `display_format` > 자동). 없으면 `None`(원본 그대로).
    pub fn number_display(&self, col: usize) -> Option<&NumberDisplay> {
        self.num_effective.get(col).and_then(Option::as_ref)
    }

    /// 사용자가 정한 열 숫자 서식(기본 [`ColumnNumberFormat::Auto`]).
    pub fn number_format(&self, col: usize) -> ColumnNumberFormat {
        self.num_user.get(col).cloned().unwrap_or_default()
    }

    /// 사용자 숫자 서식을 정한다. 바뀌었으면 `true`.
    pub fn set_number_format(&mut self, col: usize, format: ColumnNumberFormat) -> bool {
        let Some(slot) = self.num_user.get_mut(col) else { return false };
        if *slot == format {
            return false;
        }
        *slot = format;
        self.refresh_masks();
        true
    }

    /// 숫자 자동 서식 켜기·끄기(설정). 바뀌었으면 `true`이고, 사용자가 너비를 정하지 않은 열 중 표시가 바뀐 열은
    /// 너비를 다시 잰다.
    pub fn set_auto_numbers(&mut self, on: bool) -> bool {
        if self.num_auto_on == on {
            return false;
        }
        let before = self.num_effective.clone();
        self.num_auto_on = on;
        self.refresh_masks();
        for c in 0..self.column_count() {
            if before.get(c) != self.num_effective.get(c) && !self.manual[c] {
                self.widths[c] = 0.0; // 다음 그리기 때 자동 너비
            }
        }
        true
    }

    /// 숫자 열인가(타입이 숫자, 타입을 모르면 첫 NULL 아닌 값이 숫자). "숫자 서식..." 메뉴.
    pub fn is_numeric_column(&self, col: usize) -> bool {
        let Some(c) = self.columns().get(col) else { return false };
        match c.column_type {
            Some(ColumnType::Int | ColumnType::Float | ColumnType::Decimal) => true,
            Some(_) => false,
            None => (0..self.source.row_count().min(SAMPLE_ROWS))
                .map(|r| self.value_at(r, col))
                .find(|v| !v.is_null())
                .is_some_and(|v| matches!(v, Value::Int(_) | Value::Float(_) | Value::Decimal(_))),
        }
    }

    // ── 날짜 서식(표시만, 숫자 서식과 같은 원본 보존 규칙) ──

    /// 열에 쓰는 날짜 마스크(사용자가 고른 마스크만, 자동·서식 없음은 `None` = 기본 표기).
    pub fn date_display(&self, col: usize) -> Option<&DateMask> {
        match self.date_user.get(col)? {
            ColumnDateFormat::Mask(m) => Some(m),
            _ => None,
        }
    }

    /// 사용자가 정한 열 날짜 서식(기본 [`ColumnDateFormat::Auto`]).
    pub fn date_format(&self, col: usize) -> ColumnDateFormat {
        self.date_user.get(col).cloned().unwrap_or_default()
    }

    /// 사용자 날짜 서식을 정한다. 바뀌었으면 `true`(너비는 뷰가 숫자 서식과 같은 규칙으로 다시 잰다).
    pub fn set_date_format(&mut self, col: usize, format: ColumnDateFormat) -> bool {
        let Some(slot) = self.date_user.get_mut(col) else { return false };
        if *slot == format {
            return false;
        }
        *slot = format;
        true
    }

    /// 날짜 열인가(타입이 날짜·날짜시간, 타입을 모르면 첫 NULL 아닌 값이 날짜). "날짜 서식..." 메뉴.
    pub fn is_date_column(&self, col: usize) -> bool {
        let Some(c) = self.columns().get(col) else { return false };
        match c.column_type {
            Some(ColumnType::Date | ColumnType::DateTime | ColumnType::DateTimeTz) => true,
            Some(_) => false,
            None => (0..self.source.row_count().min(SAMPLE_ROWS))
                .map(|r| self.value_at(r, col))
                .find(|v| !v.is_null())
                .is_some_and(|v| matches!(v, Value::Date(_) | Value::DateTime(_) | Value::DateTimeTz(_))),
        }
    }

    /// 값 하나를 이 열의 화면 글로(합계 줄·그룹 머리·필터 목록). NULL 은 `<null>`. 숫자·날짜 서식을 따른다.
    pub fn value_text(&self, value: &Value, col: usize) -> String {
        display_text_zoned(value, self.number_display(col), self.date_display(col), self.zone, false).text
    }

    /// 선택 범위를 "보이는 대로" TSV 로: 숫자 서식(자동 포함)이 있는 열은 서식한 글, 나머지는 기본 복사와 같다.
    pub fn copy_displayed(&self, with_header: bool) -> String {
        let rect = self.selection_rect();
        let cols = self.visible_cols(rect.cols.clone());
        let rows: Vec<usize> = rect.rows.filter_map(|r| self.source_row(r)).collect();
        serialize_cols(&DisplayedValues(self), &rows, 0..rows.len(), &cols, &CopyFormat::Tsv, with_header)
    }

    /// 화면 셀의 제출 전 상태(대기 셀 색).
    pub fn cell_state(&self, row: usize, col: usize) -> CellState {
        self.source_row(row).map_or(CellState::Clean, |src| self.overlay.state(src, col))
    }

    /// 화면 행이 새 행인가.
    pub fn is_inserted_row(&self, row: usize) -> bool {
        self.source_row(row).is_some_and(|s| self.overlay.is_inserted(s))
    }

    // ── 정렬 ──

    pub fn sort(&self) -> Option<SortState> {
        self.sort
    }

    /// 정렬을 바꾼다. `LoadedRows`면 화면 순서를 다시 만들고, `Delegate`면 표시만 바꾼다(앱이 다시 조회).
    pub fn set_sort(&mut self, sort: Option<SortState>) {
        self.sort = sort;
        self.resort();
    }

    fn resort(&mut self) {
        self.touch();
        let sort = match self.sort_mode {
            SortMode::LoadedRows => self.sort,
            SortMode::Delegate => None,
        };
        let rows = self.filtered_rows(None);
        let current = CurrentValues(self);
        let mut data = sort_rows(&current, rows, sort);
        let columns: Vec<usize> = self.group.columns.iter().copied().filter(|c| *c < self.column_count()).collect();
        if columns.is_empty() {
            data.extend(self.overlay.inserted_rows());
            self.groups.clear();
            self.group_sorted = None;
            self.order = data.clone();
            self.data_order = data;
            return;
        }
        // 그룹 방향: 칩에서 고른 방향 → 머리글 정렬이 그 열이면 그 방향 → 오름차순
        let dirs: Vec<SortDir> = columns.iter().map(|c| self.group_dir(*c)).collect();
        // 그룹 값은 가진 값으로 한 번 만든다(남겨 둘 값이고, 행 순서로 만든 사본이 빌린 값보다 정렬이 빠르다 — 측정 docs/88 10.3 Q4).
        // 정렬 순서로 옮길 때는 복제하지 않는다.
        let sorted = crate::group::sort_groups(&columns, &dirs, data, |r, c| self.value_at(r, c));
        let mut data = sorted.rows.clone();
        data.extend(self.overlay.inserted_rows());
        self.data_order = data;
        self.group_sorted = Some(sorted);
        self.rewalk();
    }

    /// 정렬해 둔 그룹 행으로 화면 순서를 다시 묶는다(접기·펴기·그룹 합계). 정렬해 둔 것이 없으면 다시 정렬한다.
    fn rewalk(&mut self) {
        self.touch();
        let Some(sorted) = self.group_sorted.as_ref() else {
            self.resort();
            return;
        };
        // 집계할 열: 숫자(또는 타입 모름), 최솟값·최댓값이면 글·날짜·날짜시간 열도
        let extremes = self.group.aggregate.is_some_and(GroupAggregate::is_extreme);
        let numeric: Vec<bool> = self
            .columns()
            .iter()
            .map(|c| match c.column_type {
                None | Some(ColumnType::Int | ColumnType::Float | ColumnType::Decimal) => true,
                Some(ColumnType::Text | ColumnType::Date | ColumnType::DateTime | ColumnType::DateTimeTz) => extremes,
                Some(ColumnType::Bool | ColumnType::Bytes) => false,
            })
            .collect();
        let built = crate::group::walk_groups(sorted, &self.group, |r, c| self.cell_val(r, c), |r| self.overlay.is_deleted(r), &numeric);
        let mut order = built.order;
        order.extend(self.overlay.inserted_rows());
        self.groups = built.groups;
        self.order = order;
    }

    // ── 그룹(G3) ──

    /// 화면 행이 그룹 머리 줄이면 그 그룹.
    pub fn group_at(&self, row: usize) -> Option<&GroupRow> {
        let r = *self.order.get(row)?;
        if r >= GROUP_ROW { self.groups.get(r & !GROUP_ROW) } else { None }
    }

    /// 그룹 열(바깥부터).
    pub fn group_columns(&self) -> &[usize] {
        &self.group.columns
    }

    pub fn is_grouped(&self) -> bool {
        !self.group.columns.is_empty()
    }

    /// 그룹 열을 정한다(빈 목록 = 그룹 해제). 같은 열은 한 번만.
    pub fn set_group_columns(&mut self, columns: Vec<usize>) {
        let mut out: Vec<usize> = Vec::new();
        for c in columns {
            if c < self.column_count() && !out.contains(&c) {
                out.push(c);
            }
        }
        if out.is_empty() {
            self.group = GroupState { aggregate: self.group.aggregate, ..GroupState::default() };
        } else {
            self.group.dirs.retain(|c, _| out.contains(c));
            self.group.columns = out;
        }
        self.regroup();
    }

    /// 그룹 열 `col`의 그룹 순서 방향: 칩에서 고른 방향 → 머리글 정렬이 그 열이면 그 방향 → 오름차순.
    pub fn group_dir(&self, col: usize) -> SortDir {
        if let Some(d) = self.group.dirs.get(&col) {
            return *d;
        }
        self.sort.filter(|s| s.column == col).map_or(SortDir::Asc, |s| s.dir)
    }

    /// 그룹 열의 방향을 정한다(칩 누르기). 그룹 열이 아니면 아무것도 하지 않는다(`false`). 그룹 안 행 순서는 그대로.
    pub fn set_group_dir(&mut self, col: usize, dir: SortDir) -> bool {
        if !self.group.columns.contains(&col) {
            return false;
        }
        if self.group_dir(col) != dir || self.group.dirs.get(&col) != Some(&dir) {
            self.group.dirs.insert(col, dir);
            self.regroup();
        }
        true
    }

    /// 그룹 열의 방향을 뒤집는다(오름 ↔ 내림).
    pub fn toggle_group_dir(&mut self, col: usize) -> bool {
        let next = match self.group_dir(col) {
            SortDir::Asc => SortDir::Desc,
            SortDir::Desc => SortDir::Asc,
        };
        self.set_group_dir(col, next)
    }

    /// 그룹 열 순서를 바꾼다(칩 끌기): `from` 번째 그룹 열을 빼서 `to` 자리(뺀 뒤 목록 기준)에 넣는다.
    /// 경로가 바뀌므로 접힘은 모두 펼친 기본으로 돌아간다. 바뀌었으면 `true`.
    pub fn move_group_column(&mut self, from: usize, to: usize) -> bool {
        let n = self.group.columns.len();
        if from >= n || to >= n || from == to {
            return false;
        }
        let c = self.group.columns.remove(from);
        self.group.columns.insert(to, c);
        self.group.toggled.clear();
        self.group.collapsed_default = false;
        self.regroup();
        true
    }

    /// 그룹 머리 줄 집계(`None` = 행 수만).
    pub fn group_aggregate(&self) -> Option<GroupAggregate> {
        self.group.aggregate
    }

    /// 그룹 머리 줄 집계를 정한다. 정렬은 다시 하지 않고 다시 묶기만 한다.
    pub fn set_group_aggregate(&mut self, aggregate: Option<GroupAggregate>) {
        if self.group.aggregate != aggregate {
            self.group.aggregate = aggregate;
            if self.is_grouped() {
                self.rewalk();
            }
        }
    }

    /// 열을 그룹 열 끝(가장 안쪽)에 더한다. 이미 있으면 그대로.
    pub fn add_group_column(&mut self, col: usize) {
        let mut cols = self.group.columns.clone();
        cols.push(col);
        self.set_group_columns(cols);
    }

    /// 그룹 열에서 뺀다.
    pub fn remove_group_column(&mut self, col: usize) {
        let cols = self.group.columns.iter().copied().filter(|c| *c != col).collect();
        self.set_group_columns(cols);
    }

    /// 그룹 머리 줄 합계를 켜고 끈다.
    pub fn set_group_sums(&mut self, on: bool) {
        self.set_group_aggregate(on.then_some(GroupAggregate::Sum));
    }

    /// 그룹 합계(집계 = 합)가 켜져 있다.
    pub fn group_sums(&self) -> bool {
        self.group.aggregate == Some(GroupAggregate::Sum)
    }

    /// 화면 행의 그룹을 접거나 편다(`None` = 뒤집기). 커서는 그 머리 줄에 둔다. 그룹 줄이 아니면 `false`.
    pub fn set_group_collapsed(&mut self, row: usize, collapsed: Option<bool>) -> bool {
        let Some(g) = self.group_at(row) else { return false };
        let path = g.path.clone();
        let next = collapsed.unwrap_or(!g.collapsed);
        if next == g.collapsed {
            return true;
        }
        self.group.set_collapsed(&path, next);
        let col = self.cursor().col;
        self.rewalk();
        self.selection.clamp(self.row_count(), self.column_count());
        if let Some(r) = self.group_row_of(&path) {
            self.selection = Selection::cell(CellPos::new(r, col));
        }
        true
    }

    /// 모든 그룹을 접거나 편다. 커서는 지금 자리의 가장 가까운 보이는 그룹 머리 줄로.
    pub fn set_all_groups_collapsed(&mut self, collapsed: bool) {
        if !self.is_grouped() {
            return;
        }
        let keep = self.cursor_group_path();
        self.group.set_all(collapsed);
        let col = self.cursor().col;
        self.rewalk();
        self.selection.clamp(self.row_count(), self.column_count());
        let target = keep.and_then(|p| (1..=p.len()).rev().find_map(|n| self.group_row_of(&p[..n])));
        if let Some(r) = target {
            self.selection = Selection::cell(CellPos::new(r, col));
        }
    }

    /// 커서가 있는 행(머리 줄이면 그 그룹, 데이터 행이면 그 행의 그룹)의 경로.
    fn cursor_group_path(&self) -> Option<Vec<String>> {
        let row = self.cursor().row;
        if let Some(g) = self.group_at(row) {
            return Some(g.path.clone());
        }
        let src = self.source_row(row)?;
        Some(self.group_path_of(src))
    }

    /// 원천 행이 속한 가장 안쪽 그룹의 경로.
    fn group_path_of(&self, src: usize) -> Vec<String> {
        let mut buf = String::new();
        self.group.columns.iter().map(|&c| path_key(&self.value_at(src, c), &mut buf)).collect()
    }

    /// 경로가 같은 그룹 머리 줄의 화면 행.
    fn group_row_of(&self, path: &[String]) -> Option<usize> {
        self.order.iter().position(|&r| r >= GROUP_ROW && self.groups.get(r & !GROUP_ROW).is_some_and(|g| g.path == path))
    }

    /// 화면 행의 바깥 그룹 머리 줄(머리 줄이면 한 단계 바깥, 데이터 행이면 가장 안쪽 그룹).
    pub fn parent_group_row(&self, row: usize) -> Option<usize> {
        let depth = match self.group_at(row) {
            Some(g) if g.depth == 0 => return None,
            Some(g) => g.depth - 1,
            None => usize::MAX,
        };
        (0..row).rev().find(|&r| self.group_at(r).is_some_and(|g| depth == usize::MAX || g.depth == depth))
    }

    /// 다시 묶는다(선택은 범위 안으로).
    fn regroup(&mut self) {
        self.resort();
        self.selection.clamp(self.row_count(), self.column_count());
    }

    /// 원천 행이 보이게(접힌 바깥 그룹을 편다) 하고 그 화면 행을 돌려준다.
    pub fn reveal_source_row(&mut self, src: usize) -> Option<usize> {
        if let Some(r) = self.view_row(src) {
            return Some(r);
        }
        if !self.is_grouped() || self.overlay.is_inserted(src) || !self.data_order.contains(&src) {
            return None;
        }
        let path = self.group_path_of(src);
        for n in 1..=path.len() {
            self.group.set_collapsed(&path[..n], false);
        }
        self.rewalk();
        self.selection.clamp(self.row_count(), self.column_count());
        self.view_row(src)
    }

    /// 데이터 행 순번([`Self::data_rows`]의 번호) → 화면 행(접힌 그룹이면 펴서).
    pub fn reveal_data_row(&mut self, index: usize) -> Option<usize> {
        let src = *self.data_order.get(index)?;
        self.reveal_source_row(src)
    }

    // ── 필터(G2) ──

    /// 필터를 통과한 원천 행(새 행 빼고). `except`열의 필터는 보지 않는다(그 열의 고유 값 목록).
    fn filtered_rows(&self, except: Option<usize>) -> Vec<usize> {
        let n = self.source.row_count();
        let active: Vec<(usize, &ColumnFilter)> =
            self.filters.iter().filter(|(c, _)| Some(**c) != except && **c < self.column_count()).map(|(c, f)| (*c, f)).collect();
        if active.is_empty() {
            return (0..n).collect();
        }
        let mut buf = String::new();
        // 원천 행만(새 행은 없다) — 고친 값·다시 읽은 전체 값·원천 값을 빌려 본다(셀마다 글을 복제하지 않는다, docs/88 10.3 Q4)
        (0..n)
            .filter(|&r| active.iter().all(|(c, f)| self.with_value(r, *c, |v| f.accepts_ref(v, &mut buf))))
            .collect()
    }

    /// 열의 필터.
    pub fn filter(&self, col: usize) -> Option<&ColumnFilter> {
        self.filters.get(&col)
    }

    /// 필터가 걸린 열(작은 번호부터).
    pub fn filtered_columns(&self) -> Vec<usize> {
        self.filters.keys().copied().collect()
    }

    pub fn has_filters(&self) -> bool {
        !self.filters.is_empty()
    }

    /// 열 필터를 바꾼다(`None` = 지우기). 화면 순서를 다시 만들고 선택을 범위 안으로.
    pub fn set_filter(&mut self, col: usize, filter: Option<ColumnFilter>) {
        if col >= self.column_count() {
            return;
        }
        match filter {
            Some(f) => {
                self.filters.insert(col, f);
            }
            None => {
                self.filters.remove(&col);
            }
        }
        self.resort();
        self.selection.clamp(self.row_count(), self.column_count());
    }

    /// 모든 필터를 지운다.
    pub fn clear_filters(&mut self) {
        if !self.filters.is_empty() {
            self.filters.clear();
            self.resort();
            self.selection.clamp(self.row_count(), self.column_count());
        }
    }

    /// 필터로 가려진 원천 행 수.
    pub fn filtered_out(&self) -> usize {
        let shown = self.data_order.len().saturating_sub(self.overlay.inserted_rows().count());
        self.source.row_count().saturating_sub(shown)
    }

    /// 열의 고유 값과 개수(다른 열 필터를 통과한 행에서, 지금 값 기준). 체크 목록을 만든다.
    /// 열 필터의 남길 값을 원래 값으로 되돌린다(그룹 → 쿼리 `WHERE … IN`): 읽은 행에서 열쇠가 같은 첫 값.
    /// (NULL 을 남기는가, 값(정렬 순서), 찾지 못한 열쇠 수). 필터가 없으면 `None`.
    pub fn filter_values(&self, col: usize) -> Option<(bool, Vec<Value>, usize)> {
        let f = self.filters.get(&col)?;
        let mut want: std::collections::HashSet<&str> = f.values.iter().map(String::as_str).collect();
        let mut found: Vec<Value> = Vec::new();
        let mut buf = String::new();
        for src in 0..self.source.row_count() {
            if want.is_empty() {
                break;
            }
            let v = self.value_at(src, col);
            if v.is_null() {
                continue;
            }
            let hit = want.remove(crate::filter::key_text(&v, &mut buf));
            if hit {
                found.push(v);
            }
        }
        found.sort_by(crate::sort::compare_values);
        Some((f.null, found, want.len()))
    }

    pub fn distinct_values(&self, col: usize) -> Vec<DistinctValue> {
        if col >= self.column_count() {
            return Vec::new();
        }
        let rows = self.filtered_rows(Some(col));
        distinct(rows.into_iter().map(|r| self.value_at(r, col)))
    }

    // ── 열 숨기기·고정(G4·G5) ──

    /// 열을 숨기거나 보인다. 보이는 열이 하나도 남지 않게는 숨기지 않는다(`false`).
    pub fn set_column_hidden(&mut self, col: usize, hidden: bool) -> bool {
        if col >= self.col_hidden.len() {
            return false;
        }
        if hidden && self.visible_column_count() <= 1 && !self.col_hidden[col] {
            return false;
        }
        self.col_hidden[col] = hidden;
        if hidden && self.cursor().col == col {
            self.step_to_visible(1, false);
        }
        true
    }

    pub fn is_column_hidden(&self, col: usize) -> bool {
        self.col_hidden.get(col).copied().unwrap_or(false)
    }

    /// 숨긴 열(작은 번호부터).
    pub fn hidden_columns(&self) -> Vec<usize> {
        self.col_hidden.iter().enumerate().filter(|(_, h)| **h).map(|(c, _)| c).collect()
    }

    /// 모든 열을 보인다.
    pub fn show_all_columns(&mut self) {
        self.col_hidden.iter_mut().for_each(|h| *h = false);
    }

    pub fn visible_column_count(&self) -> usize {
        self.col_hidden.iter().filter(|h| !**h).count()
    }

    /// 범위 안의 보이는 열.
    pub fn visible_cols(&self, cols: std::ops::Range<usize>) -> Vec<usize> {
        cols.filter(|c| !self.is_column_hidden(*c)).collect()
    }

    /// 화면 배치용 열 너비: 숨긴 열은 0.
    pub fn layout_widths(&self) -> Vec<f32> {
        self.widths.iter().enumerate().map(|(c, w)| if self.is_column_hidden(c) { 0.0 } else { *w }).collect()
    }

    /// 왼쪽에 고정한 열 수.
    pub fn frozen(&self) -> usize {
        self.frozen.min(self.column_count())
    }

    /// `n`열까지 고정한다(0 = 고정 해제). "이 열까지 고정"은 `열 + 1`.
    pub fn set_frozen(&mut self, n: usize) {
        self.frozen = n.min(self.column_count());
    }

    /// 커서 열이 숨은 열이면 `dir` 쪽(없으면 반대쪽)의 보이는 열로 옮긴다.
    pub fn step_to_visible(&mut self, dir: isize, extend: bool) {
        let cols = self.column_count();
        let rows = self.row_count();
        if cols == 0 || self.visible_column_count() == 0 {
            return;
        }
        let start = self.cursor().col;
        if !self.is_column_hidden(start) {
            return;
        }
        let find = |d: isize| {
            let mut c = start as isize + d;
            while c >= 0 && (c as usize) < cols {
                if !self.is_column_hidden(c as usize) {
                    return Some(c as usize);
                }
                c += d;
            }
            None
        };
        let dir = if dir < 0 { -1 } else { 1 };
        if let Some(c) = find(dir).or_else(|| find(-dir)) {
            let row = self.cursor().row;
            self.selection.move_to(CellPos::new(row, c), extend, rows, cols);
        }
    }

    /// 키보드 이동(숨긴 열은 건너뛴다).
    pub fn move_cursor(&mut self, dr: isize, dc: isize, extend: bool) {
        let (rows, cols) = (self.row_count(), self.column_count());
        self.selection.move_by(dr, dc, extend, rows, cols);
        if dc != 0 {
            // 숨긴 열이면 같은 쪽으로 더 간다(끝이면 되돌아온다)
            self.step_to_visible(dc.signum(), extend);
        }
    }

    /// 키보드 이동(지정 칸, 숨긴 열이면 가까운 보이는 열).
    pub fn move_cursor_to(&mut self, row: Option<usize>, col: Option<usize>, extend: bool) {
        let (rows, cols) = (self.row_count(), self.column_count());
        let cur = self.cursor();
        let target_col = col.unwrap_or(cur.col);
        let pos = CellPos::new(row.unwrap_or(cur.row), target_col);
        self.selection.move_to(pos, extend, rows, cols);
        // End(맨 끝)는 왼쪽으로, 그 밖은 오른쪽으로 보이는 열을 찾는다
        let dir = if target_col == usize::MAX { -1 } else { 1 };
        self.step_to_visible(dir, extend);
    }

    // ── 합계 줄(G7) ──

    /// 보이는 행(필터 통과, 지운 행 빼고)의 열별 요약. 셀이 [`TOTALS_MAX_CELLS`]를 넘으면 앞쪽만 세고 `false`.
    pub fn column_totals(&self) -> (Vec<ColumnTotal>, bool) {
        let cols = self.column_count();
        let mut out = vec![ColumnTotal::default(); cols];
        let mut seen = 0usize;
        for &src in &self.data_order {
            if self.overlay.is_deleted(src) {
                continue;
            }
            if seen + cols > TOTALS_MAX_CELLS {
                return (out, false);
            }
            seen += cols;
            for (c, t) in out.iter_mut().enumerate() {
                self.with_value(src, c, |v| add_total_ref(t, v));
            }
        }
        (out, true)
    }

    // ── 푸터 열별 집계(G7 확장) ──

    /// 열의 푸터 집계(고르지 않았으면 열 타입 기본값: 숫자 = 합계, 그 밖 = 개수).
    pub fn footer_agg(&self, col: usize) -> FooterAgg {
        self.footer.get(col).copied().flatten().unwrap_or_else(|| FooterAgg::default_for(self.is_numeric_column(col)))
    }

    /// 열에서 고를 수 있는 푸터 집계인가.
    pub fn footer_agg_allowed(&self, col: usize, agg: FooterAgg) -> bool {
        let Some(c) = self.columns().get(col) else { return false };
        agg.allowed(self.is_numeric_column(col), c.column_type == Some(ColumnType::Bytes))
    }

    /// 열이 기본값이 아닌 집계를 골랐는가(`None` = 기본값).
    pub fn footer_choice(&self, col: usize) -> Option<FooterAgg> {
        self.footer.get(col).copied().flatten()
    }

    /// 열의 푸터 집계를 정한다(`None` = 기본값). 그 열에서 고를 수 없는 집계면 무시하고 `false`. 다른 열은 그대로.
    pub fn set_footer_agg(&mut self, col: usize, agg: Option<FooterAgg>) -> bool {
        if col >= self.column_count() || agg.is_some_and(|a| !self.footer_agg_allowed(col, a)) {
            return false;
        }
        if self.footer.len() < self.column_count() {
            self.footer.resize(self.column_count(), None);
        }
        self.footer[col] = agg;
        true
    }

    /// 모든 열을 기본값으로.
    pub fn reset_footer_aggs(&mut self) {
        self.footer = vec![None; self.column_count()];
    }

    /// 푸터 재료: 보이는 행(거르기 통과, 지운 행 빼고)을 한 번 훑어 열마다 개수·숫자 합/최소/최대, 최솟값·최댓값을 고른 열은
    /// 원본 값 최소/최대, 고유 값 개수를 고른 열은 고유 값 수를 잰다. 셀이 [`TOTALS_MAX_CELLS`]를 넘으면 앞쪽만 센다.
    pub fn footer_totals(&self) -> FooterData {
        let cols = self.column_count();
        let aggs: Vec<FooterAgg> = (0..cols).map(|c| self.footer_agg(c)).collect();
        let mut acc = FooterAcc::new(&aggs);
        let mut seen = 0usize;
        let mut complete = true;
        let mut shown = 0usize;
        for &src in &self.data_order {
            if self.overlay.is_deleted(src) {
                continue;
            }
            shown += 1;
            if !complete {
                continue;
            }
            if seen + cols > TOTALS_MAX_CELLS {
                complete = false;
                continue;
            }
            seen += cols;
            for c in 0..cols {
                self.with_value(src, c, |v| acc.add_ref(c, v));
            }
        }
        FooterData { cells: acc.finish(), shown, loaded: self.loaded_row_count(), filtered: self.has_filters(), complete }
    }

    // ── 열 통계(G8) ──

    /// 열 통계. `shown_only`면 보이는 행(필터 통과, 접힌 그룹 안 포함), 아니면 읽은 행 전부(필터 무시). 지운 행은 뺀다.
    pub fn column_stats(&self, col: usize, shown_only: bool) -> ColumnStats {
        if col >= self.column_count() {
            return ColumnStats::default();
        }
        let live = |src: &usize| !self.overlay.is_deleted(*src);
        if shown_only {
            ColumnStats::of(self.data_order.iter().filter(|s| live(s)).map(|&s| self.value_at(s, col)))
        } else {
            let all = (0..self.source.row_count()).chain(self.overlay.inserted_rows());
            ColumnStats::of(all.filter(live).map(|s| self.value_at(s, col)))
        }
    }

    /// 보이는 데이터 행 수(필터 통과, 접힌 그룹 안 포함, 지운 행 빼고).
    pub fn shown_row_count(&self) -> usize {
        self.data_order.iter().filter(|r| !self.overlay.is_deleted(**r)).count()
    }

    /// 읽은 데이터 행 수(필터 무시, 지운 행 빼고).
    pub fn loaded_row_count(&self) -> usize {
        (0..self.source.row_count()).filter(|r| !self.overlay.is_deleted(*r)).count() + self.overlay.inserted_rows().count()
    }

    // ── 열 너비 ──

    pub fn widths(&self) -> &[f32] {
        &self.widths
    }

    /// 아직 너비가 없는 열이 있는가(뷰가 글자 너비를 알 때 [`Self::auto_size`]를 부른다). 자동 숫자 자릿수가 바뀌어
    /// 넓혀 볼 사용자 너비 열이 있어도 그렇다.
    pub fn needs_auto_size(&self) -> bool {
        self.widths.iter().any(|w| *w <= 0.0) || self.num_refit.iter().any(|r| *r)
    }

    /// 자동 너비: 머리글 + 앞쪽 [`SAMPLE_ROWS`]행의 화면 글자. 사용자가 정한 열은 두고, `all`이면 모두 다시.
    /// 자동 숫자 자릿수가 바뀐 사용자 너비 열은 서식한 글이 잘리지 않게 넓히기만 한다.
    pub fn auto_size(&mut self, rules: &WidthRules, all: bool) {
        for c in 0..self.column_count() {
            if std::mem::take(&mut self.num_refit[c]) && self.manual[c] {
                let w = self.estimate_column(c, rules);
                self.widths[c] = self.widths[c].max(w);
                continue;
            }
            if self.manual[c] || (!all && self.widths[c] > 0.0) {
                continue;
            }
            self.widths[c] = self.estimate_column(c, rules);
        }
    }

    /// 열 하나를 내용에 맞춘다(머리글 경계 두 번 누르기).
    pub fn fit_column(&mut self, col: usize, rules: &WidthRules) {
        if col < self.column_count() {
            self.widths[col] = self.estimate_column(col, rules);
            self.manual[col] = true;
        }
    }

    fn estimate_column(&self, col: usize, rules: &WidthRules) -> f32 {
        let rows = self.row_count().min(SAMPLE_ROWS);
        let texts: Vec<String> = (0..rows).map(|r| self.cell_text(r, col).text).collect();
        let c = &self.columns()[col];
        estimate_width(&c.name, &c.type_label, texts.iter().map(String::as_str), rules)
    }

    /// 숫자 서식을 바꾼 뒤 열 너비: 자동 너비 열은 다음 그리기 때 다시 재고(뷰가 실제 글꼴 너비로), 사용자가 정한
    /// 너비는 서식한 글이 잘리지 않게 넓히기만 한다.
    pub fn fit_number_column(&mut self, col: usize, rules: &WidthRules) {
        if col < self.column_count() {
            if self.manual[col] {
                let w = self.estimate_column(col, rules);
                self.widths[col] = self.widths[col].max(w);
            } else {
                self.widths[col] = 0.0;
            }
        }
    }

    /// 사용자가 끌어서 정한 너비.
    pub fn set_width(&mut self, col: usize, width: f32, rules: &WidthRules) {
        if col < self.column_count() {
            self.widths[col] = width.clamp(rules.min.min(24.0), 2000.0).round();
            self.manual[col] = true;
        }
    }

    // ── 선택·복사 ──

    pub fn selection_rect(&self) -> SelRect {
        self.selection.rect(self.row_count(), self.column_count())
    }

    pub fn is_selected(&self, row: usize, col: usize) -> bool {
        self.selection_rect().contains(row, col)
    }

    pub fn cursor(&self) -> CellPos {
        self.selection.cursor
    }

    /// 선택 범위를 복사 글로(제출 전 값 포함, 숨긴 열 빼고).
    pub fn copy(&self, format: &CopyFormat, with_header: bool) -> String {
        let rect = self.selection_rect();
        let cols = self.visible_cols(rect.cols.clone());
        // 그룹 머리 줄은 뺀다
        let rows: Vec<usize> = rect.rows.filter_map(|r| self.source_row(r)).collect();
        serialize_cols(&CurrentValues(self), &rows, 0..rows.len(), &cols, format, with_header)
    }

    /// 커서 셀의 지금 값 글(값 보기 등).
    pub fn cursor_plain_text(&self) -> Option<String> {
        let pos = self.cursor();
        let src = self.source_row(pos.row)?;
        (pos.col < self.column_count()).then(|| plain_text(&self.value_at(src, pos.col)))
    }

    /// 선택 범위 요약: 셀 수, 숫자 셀 수·합계(상태 줄 "합계·평균"). 아주 큰 범위는 앞 20만 셀만 더한다.
    /// 선택과 데이터 판이 같으면 지난 결과를 돌려준다(상태 표시줄·결과 바닥줄이 그릴 때마다 부른다, docs/88 S5).
    pub fn selection_stats(&self) -> SelectionStats {
        let rect = self.selection_rect();
        let key = StatsKey { rev: self.rev, rows: rect.rows.clone(), cols: self.visible_cols(rect.cols.clone()) };
        if let Some((k, st)) = &*self.stats_cache.borrow()
            && *k == key
        {
            return *st;
        }
        let st = self.compute_selection_stats(&key.rows, &key.cols);
        *self.stats_cache.borrow_mut() = Some((key, st));
        st
    }

    fn compute_selection_stats(&self, rows: &std::ops::Range<usize>, cols: &[usize]) -> SelectionStats {
        self.stats_runs.set(self.stats_runs.get() + 1);
        let data_rows = rows.clone().filter(|r| self.source_row(*r).is_some()).count();
        let mut st = SelectionStats { cells: data_rows * cols.len(), ..Default::default() };
        let mut seen = 0usize;
        let mut buf = String::new();
        'rows: for r in rows.clone() {
            let Some(src) = self.source_row(r) else { continue };
            for &c in cols {
                seen += 1;
                if seen > 200_000 {
                    break 'rows;
                }
                // 값을 복제하지 않고 읽는다(글 셀도 복제하지 않는다)
                let v = self.with_value(src, c, |v| match v {
                    ValueRef::Int(i) => Some(i as f64),
                    ValueRef::Float(f) => Some(f),
                    ValueRef::Decimal(d) => Some(decimal_to_f64(&d, &mut buf)),
                    _ => None,
                });
                let Some(v) = v else { continue };
                st.numeric += 1;
                st.sum += v;
            }
        }
        st
    }

    // ── 편집 ──

    /// 편집을 받을 수 있나(편집 가능 + 제출 중 잠금 아님).
    pub fn accepts_edits(&self) -> bool {
        self.editable && !self.locked
    }

    /// 제출 중 잠금(앱이 제출을 시작할 때 켜고, 답을 받으면 끈다).
    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    fn check_writable(&self) -> Result<(), EditRejection> {
        if self.locked {
            return Err(EditRejection::Busy);
        }
        if !self.editable {
            return Err(EditRejection::ReadOnlyGrid);
        }
        Ok(())
    }

    /// 제출 전 변경 건수(고친 행 + 지운 행 + 새 행).
    pub fn change_count(&self) -> usize {
        self.overlay.change_count()
    }

    pub fn has_changes(&self) -> bool {
        !self.overlay.is_empty()
    }

    /// 화면 셀을 편집할 수 있는가.
    pub fn can_edit(&self, row: usize, col: usize) -> Result<(), EditRejection> {
        self.check_writable()?;
        let (Some(src), Some(c)) = (self.source_row(row), self.columns().get(col)) else {
            return Err(EditRejection::ReadOnlyGrid);
        };
        let column = c.name.clone();
        if !c.editable {
            return Err(EditRejection::ReadOnlyColumn { column });
        }
        if c.column_type == Some(ColumnType::Bytes) {
            return Err(EditRejection::Binary { column });
        }
        if src < self.source.row_count() && !self.source.cell_editable(src, col) {
            return Err(EditRejection::ReadOnlyCell { column });
        }
        if self.overlay.is_deleted(src) {
            return Err(EditRejection::DeletedRow);
        }
        if self.src_truncated(src, col) {
            return Err(EditRejection::Truncated { column });
        }
        Ok(())
    }

    /// 화면 셀 값을 바꾼다.
    pub fn set_value(&mut self, row: usize, col: usize, value: Value) -> Result<(), EditRejection> {
        self.can_edit(row, col)?;
        let src = self.order[row];
        self.grow_auto(col, &value);
        if self.overlay.is_inserted(src) {
            self.overlay_mut().set_inserted(src, col, CellInput::Value(value));
        } else {
            let original = self.source_value(src, col);
            self.overlay_mut().set(src, col, value, &original);
        }
        Ok(())
    }

    /// 입력 글을 열 타입으로 읽어 셀에 넣는다.
    pub fn set_text(&mut self, row: usize, col: usize, text: &str) -> Result<(), EditRejection> {
        self.can_edit(row, col)?;
        let value = self.parse(col, text)?;
        self.set_value(row, col, value)
    }

    fn parse(&self, col: usize, text: &str) -> Result<Value, EditRejection> {
        let c = &self.columns()[col];
        parse_input_in(text, c.column_type, self.zone).map_err(|expected| EditRejection::Parse { column: c.name.clone(), expected, text: text.to_string() })
    }

    /// 붙여 넣는 칸 하나(`row`는 화면 행): 복사 때 NULL 이던 빈 칸, 또는 글이 아닌 열의 빈 칸은 NULL.
    /// 다만 글이 아닌 열이 NOT NULL 로 알려져 있으면([`GridColumn::nullable`]) 빈 칸은 붙여넣기에서 거절한다 — 제출 때에야
    /// 오류가 나지 않게(docs/88 R14). 새 행의 DEFAULT 열(자동 증가 등)은 예전처럼 NULL 을 둔다.
    fn parse_pasted(&self, row: usize, col: usize, text: &str, was_null: bool) -> Result<Value, EditRejection> {
        let c = &self.columns()[col];
        let typed = c.column_type.is_some_and(|t| t != ColumnType::Text);
        if typed && text.trim().is_empty() && !c.nullable {
            let new_default = c.insert_default && self.source_row(row).is_some_and(|src| self.overlay.is_inserted(src));
            if !new_default {
                return Err(EditRejection::Parse {
                    column: c.name.clone(),
                    expected: c.column_type.unwrap_or(ColumnType::Text),
                    text: text.to_string(),
                });
            }
        }
        if (was_null && text.is_empty()) || (typed && text.trim().is_empty()) {
            return Ok(Value::Null);
        }
        self.parse(col, text)
    }

    /// 지금 선택을 TSV 로 복사할 때 NULL 인 칸(덩어리 좌표 `(줄, 칸)`, 머리 줄을 넣으면 줄은 1부터).
    /// 클립보드 메타데이터로 실어 [`Self::paste_tsv_with_nulls`]가 NULL 을 되살린다.
    pub fn copy_null_cells(&self, with_header: bool) -> Vec<(usize, usize)> {
        let rect = self.selection_rect();
        let cols = self.visible_cols(rect.cols.clone());
        let skip = usize::from(with_header);
        let mut out = Vec::new();
        for (i, src) in rect.rows.filter_map(|r| self.source_row(r)).enumerate() {
            for (j, &c) in cols.iter().enumerate() {
                if self.value_at(src, c).is_null() {
                    out.push((i + skip, j));
                }
            }
        }
        out
    }

    /// 논리 셀 뒤집기(NULL → true).
    pub fn toggle_bool(&mut self, row: usize, col: usize) -> Result<(), EditRejection> {
        self.can_edit(row, col)?;
        let src = self.order[row];
        let next = !matches!(self.value_at(src, col), Value::Bool(true));
        self.set_value(row, col, Value::Bool(next))
    }

    /// 선택 셀 모두 NULL.
    pub fn set_selection_null(&mut self) -> Result<usize, EditRejection> {
        self.fill_selection(|_| Some(CellInput::Value(Value::Null)))
    }

    /// 선택 셀 모두 DEFAULT(새 행만).
    pub fn set_selection_default(&mut self) -> Result<usize, EditRejection> {
        let rect = self.selection_rect();
        if rect.rows.clone().any(|r| self.source_row(r).is_some() && !self.is_inserted_row(r)) {
            return Err(EditRejection::DefaultOnlyForNewRows);
        }
        self.fill_selection(|_| Some(CellInput::Default))
    }

    /// 선택 셀마다 값을 넣는다(모두 검사한 뒤 넣는다). 넣은 셀 수.
    fn fill_selection(&mut self, f: impl Fn(usize) -> Option<CellInput>) -> Result<usize, EditRejection> {
        let rect = self.selection_rect();
        let cols = self.visible_cols(rect.cols.clone());
        // 그룹 머리 줄은 건너뛴다
        let rows: Vec<usize> = rect.rows.clone().filter(|r| self.source_row(*r).is_some()).collect();
        for &r in &rows {
            for &c in &cols {
                self.can_edit(r, c)?;
            }
        }
        let mut n = 0;
        for &r in &rows {
            for &c in &cols {
                let Some(input) = f(c) else { continue };
                let src = self.order[r];
                match input {
                    CellInput::Value(v) if !self.overlay.is_inserted(src) => {
                        let original = self.source_value(src, c);
                        self.overlay_mut().set(src, c, v, &original);
                    }
                    input => self.overlay_mut().set_inserted(src, c, input),
                }
                n += 1;
            }
        }
        Ok(n)
    }

    /// 새 행을 끝에 붙이고 그 화면 행을 고른다. 셀은 `insert_default` 열이면 DEFAULT, 아니면 NULL.
    pub fn insert_row(&mut self) -> Result<usize, EditRejection> {
        self.check_writable()?;
        let cells: Vec<CellInput> = self
            .columns()
            .iter()
            .map(|c| if c.insert_default { CellInput::Default } else { CellInput::Value(Value::Null) })
            .chain((0..self.source.hidden_count()).map(|_| CellInput::Value(Value::Null)))
            .collect();
        Ok(self.push_inserted(cells))
    }

    fn push_inserted(&mut self, cells: Vec<CellInput>) -> usize {
        for (c, cell) in cells.iter().enumerate().take(self.column_count()) {
            if let CellInput::Value(v) = cell {
                self.grow_auto(c, v);
            }
        }
        let rows = self.source.row_count();
        self.overlay_mut().insert_row(rows, cells);
        self.resort();
        let row = self.row_count() - 1;
        let col = self.cursor().col.min(self.column_count().saturating_sub(1));
        self.selection = Selection::cell(CellPos::new(row, col));
        row
    }

    /// 선택한 행들을 복제해 끝에 붙인다(`insert_default` 열은 DEFAULT, 숨은 열은 비운다). 붙인 행 수.
    pub fn duplicate_rows(&mut self) -> Result<usize, EditRejection> {
        self.check_writable()?;
        let rect = self.selection_rect();
        let n = self.column_count();
        let rows: Vec<Vec<CellInput>> = rect
            .rows
            .clone()
            .filter_map(|r| self.source_row(r))
            .map(|src| {
                let values = self.current_row(src);
                values
                    .into_iter()
                    .enumerate()
                    .map(|(c, v)| match self.columns().get(c) {
                        Some(col) if col.insert_default => CellInput::Default,
                        Some(_) => CellInput::Value(v),
                        None if c >= n => CellInput::Value(Value::Null),
                        None => CellInput::Value(v),
                    })
                    .collect()
            })
            .collect();
        let count = rows.len();
        for cells in rows {
            self.push_inserted(cells);
        }
        Ok(count)
    }

    /// 선택한 행을 지운다(새 행은 바로 없어지고, 원천 행은 지움 표시). 지운 행 수.
    pub fn delete_selected_rows(&mut self) -> Result<usize, EditRejection> {
        self.check_writable()?;
        let rect = self.selection_rect();
        let rows: Vec<usize> = rect.rows.clone().filter_map(|r| self.source_row(r)).collect();
        // 새 행은 바로 없어진다: 그 값들이 자동 자릿수를 정했으면 다시 잰다
        let gone: Vec<(usize, Value)> = rows.iter().flat_map(|&src| self.inserted_values(src)).collect();
        let mut removed = false;
        for &src in &rows {
            removed |= self.overlay_mut().delete_row(src);
        }
        if removed {
            self.shrink_auto_after_revert(&gone);
            self.resort();
            self.selection.clamp(self.row_count(), self.column_count());
        }
        Ok(rows.len())
    }

    /// 선택 범위를 되돌린다: 새 행은 없애고, 지운 행은 살리고, 고친 셀은 원래 값으로. 제출 중 잠금이면 아무것도 하지 않는다.
    pub fn revert_selection(&mut self) -> usize {
        if self.locked {
            return 0;
        }
        let rect = self.selection_rect();
        let mut n = 0;
        let mut removed = false;
        // 되돌려 사라지는 값(자동 숫자 자릿수를 다시 잴지 정한다)
        let mut reverted: Vec<(usize, Value)> = Vec::new();
        for r in rect.rows.clone() {
            let Some(src) = self.source_row(r) else { continue };
            if self.overlay.is_inserted(src) || self.overlay.is_deleted(src) {
                removed |= self.overlay.is_inserted(src);
                reverted.extend(self.inserted_values(src));
                reverted.extend(self.overlay.row_edits(src).map(|(c, v)| (c, v.clone())));
                self.overlay_mut().revert_row(src);
                n += 1;
                continue;
            }
            for c in rect.cols.clone() {
                if let Some(v) = self.overlay.edited(src, c) {
                    reverted.push((c, v.clone()));
                    self.overlay_mut().revert_cell(src, c);
                    n += 1;
                }
            }
        }
        self.shrink_auto_after_revert(&reverted);
        if removed {
            self.resort();
            self.selection.clamp(self.row_count(), self.column_count());
        }
        n
    }

    /// 새 행이면 그 셀 값들 `(열, 값)`(DEFAULT 는 빼고), 아니면 없음.
    fn inserted_values(&self, src: usize) -> Vec<(usize, Value)> {
        let n = self.column_count();
        self.overlay
            .inserted_cells(src)
            .map(|cells| {
                cells
                    .iter()
                    .take(n)
                    .enumerate()
                    .filter_map(|(c, cell)| match cell {
                        CellInput::Value(v) => Some((c, v.clone())),
                        CellInput::Default => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 모든 변경을 되돌린다. 제출 중 잠금이면 아무것도 하지 않는다.
    pub fn revert_all(&mut self) {
        if !self.locked && !self.overlay.is_empty() {
            let mut reverted: Vec<(usize, Value)> = Vec::new();
            for src in self.overlay.modified_rows().into_iter().chain(self.overlay.deleted_rows().collect::<Vec<_>>()) {
                reverted.extend(self.overlay.row_edits(src).map(|(c, v)| (c, v.clone())));
            }
            for id in self.overlay.inserted_rows().collect::<Vec<_>>() {
                reverted.extend(self.inserted_values(id));
            }
            self.overlay_mut().clear();
            self.shrink_auto_after_revert(&reverted);
            self.resort();
            self.selection.clamp(self.row_count(), self.column_count());
        }
    }

    /// TSV 를 붙여 넣는다. 한 칸이고 여러 셀을 골랐으면 모두 채우고, 아니면 선택 왼쪽 위부터 덩어리를 넣는다
    /// (행·열 끝에서 자른다. 새 행은 만들지 않는다). 모두 검사한 뒤 넣는다. 넣은 셀 수.
    /// 글이 아닌 열(숫자·날짜 …)의 빈 칸은 NULL 이다(Excel 의 빈 셀).
    pub fn paste_tsv(&mut self, text: &str) -> Result<usize, EditRejection> {
        self.paste_tsv_with_nulls(text, &[])
    }

    /// [`Self::paste_tsv`] + 복사할 때 NULL 이던 칸(덩어리 좌표 `(줄, 칸)`, [`Self::copy_null_cells`]): 그 칸이 비어 있으면
    /// 글 열에도 `''`가 아니라 NULL 을 넣는다(그리드 → 그리드 복사·붙여넣기가 NULL 을 지킨다, docs/88 4절).
    pub fn paste_tsv_with_nulls(&mut self, text: &str, nulls: &[(usize, usize)]) -> Result<usize, EditRejection> {
        let mut block = parse_tsv(text);
        // NULL 한 칸만 복사하면 글이 비어 있다
        if block.is_empty() && text.is_empty() && nulls.contains(&(0, 0)) {
            block = vec![vec![String::new()]];
        }
        if block.is_empty() {
            return Ok(0);
        }
        let nulls: std::collections::HashSet<(usize, usize)> = nulls.iter().copied().collect();
        let rect = self.selection_rect();
        let (rows, cols) = (self.row_count(), self.column_count());
        let mut cells: Vec<(usize, usize, Value)> = Vec::new();
        // 숨긴 열은 건너뛴다(복사가 숨긴 열을 빼므로 붙여넣기도 보이는 열에 차례로)
        let rect_cols = self.visible_cols(rect.cols.clone());
        let right_cols = self.visible_cols(rect.cols.start..cols);
        // 그룹 머리 줄은 건너뛴다
        let rect_rows: Vec<usize> = rect.rows.clone().filter(|r| self.source_row(*r).is_some()).collect();
        if block.len() == 1 && block[0].len() == 1 && rect_rows.len() * rect_cols.len() > 1 {
            for &r in &rect_rows {
                for &c in &rect_cols {
                    self.can_edit(r, c)?;
                    cells.push((r, c, self.parse_pasted(r, c, &block[0][0], nulls.contains(&(0, 0)))?));
                }
            }
        } else {
            let down: Vec<usize> = (rect.rows.start..rows).filter(|r| self.source_row(*r).is_some()).take(block.len()).collect();
            for (i, (line, &r)) in block.iter().zip(&down).enumerate() {
                for (j, (text, &c)) in line.iter().zip(&right_cols).enumerate() {
                    self.can_edit(r, c)?;
                    cells.push((r, c, self.parse_pasted(r, c, text, nulls.contains(&(i, j)))?));
                }
            }
        }
        let n = cells.len();
        for (r, c, v) in cells {
            self.set_value(r, c, v)?;
        }
        Ok(n)
    }

    /// 제출할 변경. 지운 행의 고침과, 원래대로 돌아온 행은 빠진다.
    pub fn pending(&self) -> PendingChanges {
        let mut out = PendingChanges::default();
        for src in self.overlay.modified_rows() {
            out.modified.push((src, self.original_row(src), self.current_row(src)));
        }
        for src in self.overlay.deleted_rows() {
            out.deleted.push((src, self.original_row(src)));
        }
        for id in self.overlay.inserted_rows() {
            out.inserted.push((id, self.overlay.inserted_cells(id).unwrap_or_default().to_vec()));
        }
        out
    }

    /// 제출에 성공했다: 지운 행은 빼고, 고친 값·새 행을 원천에 넣고, 돌려받은 값(`원천 행 번호 → (열, 값)`,
    /// 열 번호는 숨은 열 포함)을 덮어쓴 새 원천을 만든다. 변경은 비운다. 너비·정렬은 그대로.
    pub fn apply_submitted(&mut self, returned: &HashMap<usize, Vec<(usize, Value)>>) {
        let mut mem = MemorySource {
            columns: self.columns().to_vec(),
            rows: Vec::new(),
            hidden: self.source.hidden_count(),
            truncated: HashMap::new(),
        };
        let cursor_src = self.source_row(self.cursor().row);
        let mut new_cursor = None;
        // 제출 뒤 돌려받은 값(RETURNING·기본값)도 자동 서식 자릿수에 견준다
        for (c, v) in returned.values().flatten() {
            self.grow_auto(*c, v);
        }
        let apply = |row: &mut Vec<Value>, src: usize| {
            for (c, v) in returned.get(&src).into_iter().flatten() {
                if let Some(slot) = row.get_mut(*c) {
                    *slot = v.clone();
                }
            }
        };
        for src in 0..self.source.row_count() {
            if self.overlay.is_deleted(src) {
                continue;
            }
            let mut row = self.current_row(src);
            apply(&mut row, src);
            let new = mem.rows.len();
            for c in 0..self.column_count() {
                if self.src_truncated(src, c) {
                    mem.truncated.insert((new, c), self.source.truncated_bytes(src, c).unwrap_or(0));
                }
            }
            if cursor_src == Some(src) {
                new_cursor = Some(new);
            }
            mem.rows.push(row);
        }
        for id in self.overlay.inserted_rows().collect::<Vec<_>>() {
            let mut row = self.current_row(id);
            apply(&mut row, id);
            if cursor_src == Some(id) {
                new_cursor = Some(mem.rows.len());
            }
            mem.rows.push(row);
        }
        self.source = Rc::new(mem);
        self.columns_override = None;
        self.overlay_mut().clear();
        self.full.clear();
        self.resort();
        if let Some(src) = new_cursor
            && let Some(row) = self.view_row(src)
        {
            let col = self.cursor().col;
            self.selection = Selection::cell(CellPos::new(row, col));
        }
        self.selection.clamp(self.row_count(), self.column_count());
    }

    /// 원천 행의 원래 값을 DB 에서 다시 읽은 값으로 바꾼다(충돌 뒤 "다시 읽기"). 고친 셀은 남기고, 새 원래 값과
    /// 같아진 고침은 지운다. `values`는 숨은 열 포함 전체 행. `None`이면(행이 없어졌다) 그 행을 지움 표시한다.
    pub fn replace_original_row(&mut self, src: usize, values: Option<Vec<Value>>) {
        if src >= self.source.row_count() {
            return;
        }
        let Some(values) = values else {
            self.overlay_mut().revert_row(src);
            self.overlay_mut().delete_row(src);
            return;
        };
        let edits: Vec<(usize, Value)> = self.overlay.row_edits(src).map(|(c, v)| (c, v.clone())).collect();
        // 행 전체를 복사하지 않고 그 행 값만 덮어쓴다(docs/88 S1)
        let n = self.column_count();
        let width = n + self.source.hidden_count();
        let columns = self.columns().to_vec();
        self.wrap_source(columns, |inner, patch| {
            for (c, v) in values.into_iter().take(width).enumerate() {
                patch.insert((src, c), v);
            }
            // 다시 읽은 행은 잘린 셀이 아니다(값이 모자란 열도)
            for c in 0..n {
                if !patch.contains_key(&(src, c)) && inner.is_truncated(src, c) {
                    patch.insert((src, c), inner.value(src, c));
                }
            }
        });
        for (c, v) in edits {
            let original = self.source.value(src, c);
            self.overlay_mut().set(src, c, v, &original);
        }
    }
}

/// 10의 거듭제곱 0~22(모두 f64 로 정확하다).
const POW10: [f64; 23] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
];

/// Decimal → f64(선택 합계). 결과는 글로 바꿔 읽은 값(`to_string().parse()`, 가장 가까운 실수)과 같다: 가수가 2^53
/// 미만이고 소수 자릿수가 22 이하면 정확한 두 실수의 나눗셈 한 번(올바른 반올림)이라 글을 거치지 않는다. 그 밖은
/// 받은 버퍼에 글로 써서 읽는다(할당 없이).
fn decimal_to_f64(d: &rust_decimal::Decimal, buf: &mut String) -> f64 {
    let (m, s) = (d.mantissa(), d.scale() as usize);
    if m.unsigned_abs() < (1u128 << 53) && s < POW10.len() {
        return m as f64 / POW10[s];
    }
    use std::fmt::Write as _;
    buf.clear();
    let _ = write!(buf, "{d}");
    buf.parse().unwrap_or(0.0)
}

/// "보이는 대로 복사": 숫자 서식이 있는 열의 숫자는 서식한 글(`Value::Text`), 나머지는 지금 값.
struct DisplayedValues<'a>(&'a GridModel);

impl GridSource for DisplayedValues<'_> {
    fn columns(&self) -> &[GridColumn] {
        self.0.columns()
    }
    fn row_count(&self) -> usize {
        self.0.source.row_count()
    }
    fn value(&self, row: usize, col: usize) -> Value {
        let v = self.0.value_at(row, col);
        let zone = self.0.zone;
        let shown = self
            .0
            .number_display(col)
            .and_then(|m| m.format(&v))
            .or_else(|| self.0.date_display(col).and_then(|m| m.format_in(&v, zone)))
            // 시간대 있는 값은 마스크가 없어도 화면의 시간대 표기로
            .or_else(|| if let Value::DateTimeTz(d) = &v { Some(crate::timezone::default_text(*d, zone)) } else { None });
        match shown {
            Some(text) => Value::Text(text),
            None => v,
        }
    }
}

/// 제출 전 값을 반영한 읽기 전용 보기(정렬·복사가 지금 값을 쓰게).
struct CurrentValues<'a>(&'a GridModel);

impl GridSource for CurrentValues<'_> {
    fn columns(&self) -> &[GridColumn] {
        self.0.columns()
    }
    fn row_count(&self) -> usize {
        self.0.source.row_count()
    }
    fn value(&self, row: usize, col: usize) -> Value {
        self.0.value_at(row, col)
    }
    fn value_ref(&self, row: usize, col: usize) -> Option<ValueRef<'_>> {
        self.0.value_ref_at(row, col)
    }
    fn is_truncated(&self, row: usize, col: usize) -> bool {
        row < self.0.source.row_count() && self.0.src_truncated(row, col)
    }
}

/// 두 자동 자릿수 중 큰 쪽(없는 쪽은 무시).
fn max_decimals(a: Option<u32>, b: Option<u32>) -> Option<u32> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sort::{SortDir, SortState};
    use lumi_data::{ColumnType, Value};

    fn editable_numbers() -> GridModel {
        let mut m = numbers();
        m.editable = true;
        let cols: Vec<GridColumn> = m.columns().iter().cloned().map(|mut c| { c.editable = true; c }).collect();
        m.set_columns(cols);
        m
    }

    /// 자동 자릿수가 편집으로 늘면 그 열만 너비를 다시 맞춘다: 자동 너비 열은 다시 재고, 사용자 너비는 넓히기만.
    #[test]
    fn grown_auto_decimals_refit_only_that_column() {
        let rules = WidthRules::default();
        let mut m = editable_numbers();
        m.auto_size(&rules, true);
        assert!(!m.needs_auto_size());
        let (w1, w2) = (m.widths()[1], m.widths()[2]);
        // 자동 너비 열(1): 4자리로 늘면 다음 그리기 때 다시 잰다(넓어진다), 다른 열은 그대로
        m.set_text(0, 1, "1.2345").unwrap();
        assert!(m.needs_auto_size());
        m.auto_size(&rules, false);
        assert!(m.widths()[1] > w1, "{} → {}", w1, m.widths()[1]);
        assert_eq!(m.widths()[2], w2);
        // 사용자 너비 열(2): 아주 좁게 정해 두면 넓혀 주고, 아주 넓게 정해 두면 줄이지 않는다
        m.set_width(2, 30.0, &rules);
        m.set_text(0, 2, "0.125").unwrap();
        assert!(m.needs_auto_size());
        m.auto_size(&rules, false);
        assert!(m.widths()[2] > 30.0, "잘리지 않게 넓힘");
        m.set_width(2, 900.0, &rules);
        m.set_text(1, 2, "0.12345").unwrap();
        m.auto_size(&rules, false);
        assert_eq!(m.widths()[2], 900.0, "넓은 사용자 너비는 그대로");
        // 자릿수가 안 바뀌면 너비 맞춤도 없다
        m.set_text(1, 2, "0.5").unwrap();
        assert!(!m.needs_auto_size());
    }

    /// 되돌리면(셀·행·모두·새 행 지우기) 자동 자릿수를 지금 값으로 다시 재어 줄어들 수 있다(지난 페이지 자릿수 아래로는 아님).
    #[test]
    fn reverted_values_shrink_auto_decimals() {
        let mut m = editable_numbers();
        let text = |m: &GridModel| m.cell_text(0, 1).text;
        assert_eq!(text(&m), "12.50");
        // 셀 되돌리기
        m.set_text(1, 1, "1.2345").unwrap();
        assert_eq!(text(&m), "12.5000");
        m.selection = Selection::cell(CellPos::new(1, 1));
        assert_eq!(m.revert_selection(), 1);
        assert_eq!(text(&m), "12.50", "되돌리면 2자리로");
        // 자릿수를 정하지 않은 값은 되돌려도 다시 재지 않는다(그대로)
        m.set_text(1, 1, "1.2345").unwrap();
        m.set_text(3, 1, "7.5").unwrap();
        m.selection = Selection::cell(CellPos::new(3, 1));
        m.revert_selection();
        assert_eq!(text(&m), "12.5000");
        // 모두 되돌리기
        m.revert_all();
        assert_eq!(text(&m), "12.50");
        // 새 행 지우기
        m.selection = Selection::cell(CellPos::new(0, 2));
        let row = m.insert_row().unwrap();
        m.set_text(row, 2, "0.125").unwrap();
        assert_eq!(m.cell_text(0, 2).text, "0.300");
        m.selection = Selection::cell(CellPos::new(row, 2));
        m.delete_selected_rows().unwrap();
        assert_eq!(m.cell_text(0, 2).text, "0.3", "새 행이 없어지면 1자리로");
        // 다음 페이지에서 이어 온 자릿수 아래로는 줄지 않는다
        let page2 = Rc::new(RowsSource {
            columns: m.columns().to_vec(),
            rows: vec![vec![Value::Int(7), Value::Decimal(rust_decimal::Decimal::new(5, 0)), Value::Float(1.0), Value::Null]],
        });
        m.set_source(page2, true);
        assert_eq!(m.cell_text(0, 1).text, "5.00", "지난 페이지 2자리");
        m.set_text(0, 1, "1.234").unwrap();
        m.selection = Selection::cell(CellPos::new(0, 1));
        m.revert_selection();
        assert_eq!(m.cell_text(0, 1).text, "5.00", "이어 온 2자리 아래로는 아님");
    }

    /// [측정] 50만 행 열 하나 다시 재기(되돌리기 때 그 열 한 번). `cargo test -p lumi-grid --release -- --ignored remeasure`
    #[test]
    #[ignore]
    fn remeasure_auto_500k_rows_cost() {
        let rows: Vec<Vec<Value>> = (0..500_000)
            .map(|i| vec![Value::Decimal(rust_decimal::Decimal::new(i * 7 + 1, (i % 4) as u32)), Value::Float(i as f64 / 8.0)])
            .collect();
        let mut m = GridModel::new(Rc::new(RowsSource {
            columns: vec![GridColumn::new("d", Some(ColumnType::Decimal)), GridColumn::new("f", Some(ColumnType::Float))],
            rows,
        }));
        for col in 0..2 {
            let t = std::time::Instant::now();
            m.remeasure_auto(col);
            eprintln!("remeasure col {col}: {:?}", t.elapsed());
        }
    }

    fn model() -> GridModel {
        GridModel::new(Rc::new(RowsSource {
            columns: vec![
                GridColumn::new("id", Some(ColumnType::Int)),
                GridColumn::new("name", Some(ColumnType::Text)),
            ],
            rows: vec![
                vec![Value::Int(2), Value::Text("b".into())],
                vec![Value::Int(1), Value::Text("a".into())],
                vec![Value::Int(3), Value::Null],
            ],
        }))
    }

    /// 편집 가능한 모델: id 는 DEFAULT(자동 증가), name 은 글자, amount 는 고정 소수, 숨은 행 ID 하나.
    fn editable() -> GridModel {
        let mut id = GridColumn::new("id", Some(ColumnType::Int));
        id.editable = true;
        id.insert_default = true;
        let mut name = GridColumn::new("name", Some(ColumnType::Text));
        name.editable = true;
        let mut amount = GridColumn::new("amount", Some(ColumnType::Decimal));
        amount.editable = true;
        let calc = GridColumn::new("calc", Some(ColumnType::Int));
        let dec = |s: &str| Value::Decimal(s.parse().unwrap());
        let mut m = GridModel::new(Rc::new(MemorySource {
            columns: vec![id, name, amount, calc],
            rows: vec![
                vec![2.into(), "b".into(), dec("2.50"), 0.into(), 102.into()],
                vec![1.into(), "a".into(), dec("1.00"), 0.into(), 101.into()],
                vec![3.into(), "c".into(), dec("3.00"), 0.into(), 103.into()],
            ],
            hidden: 1,
            truncated: [((2, 1), 5000)].into_iter().collect(),
        }));
        m.editable = true;
        m
    }

    /// 제출 중 잠금: 편집·붙여넣기·행 추가/복제/삭제·되돌리기가 모두 막히고 변경은 그대로다. 풀면 다시 된다.
    #[test]
    fn locked_model_refuses_every_change() {
        let mut m = editable();
        m.set_text(0, 1, "x").unwrap();
        assert_eq!(m.change_count(), 1);
        m.set_locked(true);
        assert!(!m.accepts_edits() && m.is_locked());
        assert_eq!(m.set_text(0, 1, "y"), Err(EditRejection::Busy));
        assert_eq!(m.set_value(1, 1, "y".into()), Err(EditRejection::Busy));
        assert_eq!(m.insert_row(), Err(EditRejection::Busy));
        assert_eq!(m.duplicate_rows(), Err(EditRejection::Busy));
        assert_eq!(m.delete_selected_rows(), Err(EditRejection::Busy));
        assert_eq!(m.paste_tsv("z"), Err(EditRejection::Busy));
        assert_eq!(m.set_selection_null(), Err(EditRejection::Busy));
        m.selection = Selection::cell(CellPos::new(0, 1));
        assert_eq!(m.revert_selection(), 0);
        m.revert_all();
        assert_eq!(m.change_count(), 1, "잠긴 동안 변경은 그대로");
        assert_eq!(m.pending().modified[0].2[1], Value::Text("x".into()));
        m.set_locked(false);
        assert!(m.accepts_edits());
        m.set_text(0, 1, "y").unwrap();
        m.revert_all();
        assert_eq!(m.change_count(), 0);
    }

    #[test]
    fn sorting_maps_view_rows_and_copy_follows_view_order() {
        let mut m = model();
        m.set_sort(Some(SortState { column: 0, dir: SortDir::Asc }));
        assert_eq!(m.order(), &[1, 0, 2]);
        assert_eq!(m.cell_text(0, 1).text, "a");
        m.selection.click(CellPos::new(0, 0), false);
        m.selection.click(CellPos::new(1, 1), true);
        assert_eq!(m.copy(&CopyFormat::Tsv, true), "id\tname\n1\ta\n2\tb\n");
        // 위임 모드: 표시만 바꾸고 순서는 원천 그대로
        m.sort_mode = SortMode::Delegate;
        m.set_sort(Some(SortState { column: 0, dir: SortDir::Desc }));
        assert_eq!(m.order(), &[0, 1, 2]);
        assert_eq!(m.sort().unwrap().dir, SortDir::Desc);
    }

    #[test]
    fn auto_size_respects_manual_and_keep_layout() {
        let mut m = model();
        assert!(m.needs_auto_size());
        let rules = WidthRules::default();
        m.auto_size(&rules, false);
        assert!(!m.needs_auto_size());
        m.set_width(1, 250.0, &rules);
        m.auto_size(&rules, true);
        assert_eq!(m.widths()[1], 250.0);
        // 같은 열의 다음 페이지: 너비 유지
        let next = Rc::new(RowsSource {
            columns: m.columns().to_vec(),
            rows: vec![vec![Value::Int(9), Value::Text("z".into())]],
        });
        m.set_source(next, true);
        assert_eq!(m.widths()[1], 250.0);
        assert_eq!(m.row_count(), 1);
        // 다른 열: 새로
        m.set_source(Rc::new(RowsSource::default()), true);
        assert_eq!(m.widths().len(), 0);
    }

    #[test]
    fn null_cell_and_cursor_text() {
        let m = model();
        assert_eq!(m.cell_text(2, 1).kind, crate::CellKind::Null);
        assert_eq!(m.cell_state(0, 0), CellState::Clean);
        assert_eq!(m.cursor_plain_text().as_deref(), Some("2"));
        // 편집 꺼짐
        assert_eq!(m.can_edit(0, 0), Err(EditRejection::ReadOnlyGrid));
        // 선택 요약: 숫자 열만 더한다
        let mut m = m;
        m.selection.select_all(3, 2);
        let st = m.selection_stats();
        assert_eq!((st.cells, st.numeric, st.sum), (6, 3, 6.0));
    }

    #[test]
    fn edits_follow_source_rows_under_sorting() {
        let mut m = editable();
        m.set_sort(Some(SortState { column: 0, dir: SortDir::Asc })); // 화면: id 1, 2, 3 → 원천 1, 0, 2
        m.set_text(0, 1, "가").unwrap(); // 원천 1
        m.set_text(1, 2, "7.10").unwrap(); // 원천 0, 고정 소수 자릿수 그대로
        assert_eq!(m.cell_state(0, 1), CellState::Edited);
        assert_eq!(m.cell_text(1, 2).text, "7.10", "화면은 자동 서식(열 소수 자릿수)");
        // 정렬을 바꿔도 같은 원천 행에 붙어 있다
        m.set_sort(Some(SortState { column: 0, dir: SortDir::Desc })); // 화면: 3, 2, 1
        assert_eq!(m.cell_text(2, 1).text, "가");
        assert_eq!(m.cell_state(1, 2), CellState::Edited);
        // 같은 값으로 되돌리면 변경이 없어진다
        m.set_text(2, 1, "a").unwrap();
        assert_eq!(m.change_count(), 1);
        // 검사: 정수 열에 글자, 계산 열, 잘린 셀(원천 2 의 name)
        assert!(matches!(m.set_text(0, 0, "x"), Err(EditRejection::Parse { expected: ColumnType::Int, .. })));
        assert!(matches!(m.can_edit(0, 3), Err(EditRejection::ReadOnlyColumn { .. })));
        assert!(matches!(m.can_edit(0, 1), Err(EditRejection::Truncated { .. })));
        let p = m.pending();
        assert_eq!(p.modified.len(), 1);
        let (src, orig, cur) = &p.modified[0];
        assert_eq!((*src, orig.len(), &cur[2]), (0, 5, &Value::Decimal("7.10".parse().unwrap())));
        assert_eq!(cur[4], Value::Int(102), "숨은 행 ID 가 따라온다");
    }

    /// docs/88 4절: Σ 합계는 정수·고정 소수면 정확하다(f64 는 큰 값의 끝자리를 잃는다). 실수가 섞이면 f64.
    #[test]
    fn totals_keep_decimal_precision() {
        let dec = |s: &str| Value::Decimal(s.parse().unwrap());
        let m = GridModel::new(Rc::new(RowsSource {
            columns: vec![
                GridColumn::new("d", Some(ColumnType::Decimal)),
                GridColumn::new("i", Some(ColumnType::Int)),
                GridColumn::new("f", Some(ColumnType::Float)),
            ],
            rows: vec![
                vec![dec("12345678901234567.89"), Value::Int(9_007_199_254_740_993), Value::Float(0.1)],
                vec![dec("0.01"), Value::Int(1), dec("0.2")],
                vec![Value::Null, Value::Null, Value::Null],
            ],
        }));
        let (t, complete) = m.column_totals();
        assert!(complete);
        assert_eq!(t[0].exact(), Some("12345678901234567.90".parse().unwrap()));
        assert_eq!(t[0].sum_value(false), dec("12345678901234567.90"));
        assert_eq!(t[1].sum_value(true), Value::Int(9_007_199_254_740_994), "2^53 + 2: f64 로는 틀린다");
        assert_eq!(t[2].exact(), None, "실수가 섞이면 정확한 합계 없음");
        assert!(matches!(t[2].sum_value(false), Value::Float(_)));
        // 그룹 합치기(바깥 그룹 = 안쪽 합)도 정확하다
        let mut outer = ColumnTotal::default();
        crate::group::merge_total(&mut outer, &t[0]);
        crate::group::merge_total(&mut outer, &t[0]);
        assert_eq!(outer.exact(), Some("24691357802469135.80".parse().unwrap()));
        crate::group::merge_total(&mut outer, &t[2]);
        assert_eq!(outer.exact(), None);
    }

    /// docs/88 4절: 그리드 → 그리드 복사·붙여넣기가 NULL 을 지킨다(글 열은 메타데이터로, 숫자 열의 빈 칸은 언제나 NULL).
    #[test]
    fn paste_keeps_nulls_from_grid_copy() {
        let mut m = editable();
        // 원천 0 행의 name 을 NULL 로
        m.selection = Selection::cell(CellPos::new(0, 1));
        m.set_selection_null().unwrap();
        // name·amount 두 칸 복사: NULL 칸 = (0, 0)
        m.selection.click(CellPos::new(0, 1), false);
        m.selection.click(CellPos::new(0, 2), true);
        let text = m.copy(&CopyFormat::Tsv, false);
        assert_eq!(text, "\t2.5\n");
        let nulls = m.copy_null_cells(false);
        assert_eq!(nulls, vec![(0, 0)]);
        assert_eq!(m.copy_null_cells(true), vec![(1, 0)], "머리 줄이 있으면 한 줄 아래");
        // 1 행에 붙이기: 메타데이터가 있으면 name 이 '' 가 아니라 NULL
        m.selection = Selection::cell(CellPos::new(1, 1));
        assert_eq!(m.paste_tsv_with_nulls(&text, &nulls).unwrap(), 2);
        assert_eq!(m.cell_value(1, 1), Some(Value::Null));
        // 메타데이터가 없으면(다른 프로그램) 글 열은 '' 그대로(원천 2 의 name 은 잘린 값이라 1 행에)
        m.selection = Selection::cell(CellPos::new(1, 1));
        m.paste_tsv(&text).unwrap();
        assert_eq!(m.cell_value(1, 1), Some(Value::Text(String::new())));
        // 숫자 열의 빈 칸은 거절하지 않고 NULL
        m.selection = Selection::cell(CellPos::new(2, 2));
        assert_eq!(m.paste_tsv("\n").unwrap(), 1);
        assert_eq!(m.cell_value(2, 2), Some(Value::Null));
        // NULL 한 칸만 복사하면 글이 비어 있다: 메타데이터로 NULL 을 넣는다
        m.selection = Selection::cell(CellPos::new(0, 1));
        assert_eq!(m.copy(&CopyFormat::Tsv, false), "");
        let one = m.copy_null_cells(false);
        m.selection = Selection::cell(CellPos::new(1, 1));
        assert_eq!(m.paste_tsv_with_nulls("", &one).unwrap(), 1);
        assert_eq!(m.cell_value(1, 1), Some(Value::Null));
        assert_eq!(m.paste_tsv("").unwrap(), 0, "메타데이터 없는 빈 글은 아무것도 하지 않는다");
    }

    /// docs/88 R14: NOT NULL 로 알려진 숫자·날짜 열에 빈 칸을 붙이면 제출 때가 아니라 붙여넣기에서 거절한다(형식 오류와 같은
    /// 알림, 아무것도 바꾸지 않는다). NULL 허용 열·글 열·새 행의 DEFAULT 열은 예전과 같다.
    #[test]
    fn paste_blank_into_not_null_typed_column_is_rejected() {
        let mut m = editable();
        let mut cols = m.columns().to_vec();
        cols[0].nullable = false; // id: NOT NULL + DEFAULT(자동 증가)
        cols[1].nullable = false; // name: NOT NULL 글
        cols[2].nullable = false; // amount: NOT NULL 고정 소수
        m.set_columns(cols);
        let before = (m.cell_value(0, 1), m.cell_value(0, 2));
        m.selection = Selection::cell(CellPos::new(0, 2));
        assert!(matches!(m.paste_tsv("\n"), Err(EditRejection::Parse { ref column, .. }) if column == "amount"));
        // 덩어리 중 한 칸이라도 거절이면 아무것도 바꾸지 않는다
        m.selection = Selection::cell(CellPos::new(0, 1));
        assert!(m.paste_tsv("x\t \n").is_err());
        assert_eq!((m.cell_value(0, 1), m.cell_value(0, 2)), before);
        // 글 열의 빈 칸은 빈 글(값이다)
        m.selection = Selection::cell(CellPos::new(0, 1));
        assert_eq!(m.paste_tsv("\n").unwrap(), 1);
        assert_eq!(m.cell_value(0, 1), Some(Value::Text(String::new())));
        // 원천 행의 id(NOT NULL) 빈 칸도 거절
        m.selection = Selection::cell(CellPos::new(0, 0));
        assert!(m.paste_tsv("\n").is_err());
        // 새 행의 DEFAULT 열은 예전처럼 NULL
        let r = m.insert_row().unwrap();
        m.selection = Selection::cell(CellPos::new(r, 0));
        assert_eq!(m.paste_tsv("\n").unwrap(), 1);
        // NULL 허용 숫자 열은 예전처럼 NULL
        let mut cols = m.columns().to_vec();
        cols[2].nullable = true;
        m.set_columns(cols);
        m.selection = Selection::cell(CellPos::new(0, 2));
        assert_eq!(m.paste_tsv("\n").unwrap(), 1);
        assert_eq!(m.cell_value(0, 2), Some(Value::Null));
    }

    #[test]
    fn insert_duplicate_delete_revert_and_paste() {
        let mut m = editable();
        // 다시 읽기는 잘린 표시를 지운다(이 시험에서는 원천 2 도 편집한다)
        m.replace_original_row(2, Some(vec![3.into(), "c".into(), Value::Decimal("3.00".parse().unwrap()), 0.into(), 103.into()]));
        m.set_sort(Some(SortState { column: 0, dir: SortDir::Desc }));
        let r = m.insert_row().unwrap();
        assert_eq!(r, 3);
        assert_eq!(m.cell_text(3, 0).text, DEFAULT_TEXT);
        assert_eq!(m.cell_state(3, 1), CellState::Inserted);
        m.set_text(3, 1, "새").unwrap();
        // 정렬해도 새 행은 끝에
        m.set_sort(Some(SortState { column: 1, dir: SortDir::Asc }));
        assert_eq!(m.cell_text(3, 1).text, "새");
        // 복제: id 는 DEFAULT, 나머지 값 복사
        m.selection = Selection::cell(CellPos::new(3, 1));
        assert_eq!(m.duplicate_rows().unwrap(), 1);
        assert_eq!((m.cell_text(4, 0).text.as_str(), m.cell_text(4, 1).text.as_str()), (DEFAULT_TEXT, "새"));
        // 원천 행 지우기 → 지움 표시, 새 행 지우기 → 없어짐
        let first_src = m.source_row(0).unwrap();
        m.selection = Selection::cell(CellPos::new(0, 0));
        m.delete_selected_rows().unwrap();
        assert_eq!(m.cell_state(0, 2), CellState::Deleted);
        assert_eq!(m.can_edit(0, 1), Err(EditRejection::DeletedRow));
        m.selection = Selection::cell(CellPos::new(4, 0));
        m.delete_selected_rows().unwrap();
        assert_eq!(m.row_count(), 4);
        // DEFAULT 는 새 행만, NULL 은 어디든
        m.selection = Selection::cell(CellPos::new(1, 1));
        assert_eq!(m.set_selection_default(), Err(EditRejection::DefaultOnlyForNewRows));
        m.set_selection_null().unwrap();
        let p = m.pending();
        assert_eq!((p.modified.len(), p.deleted.len(), p.inserted.len()), (1, 1, 1));
        assert_eq!(p.deleted[0].0, first_src);
        assert_eq!(p.inserted[0].1[0], CellInput::Default);
        // 붙여넣기: 덩어리(끝에서 자름), 한 칸 → 범위 채우기, 형식 오류면 아무것도 바꾸지 않는다
        m.selection = Selection::cell(CellPos::new(1, 1));
        assert_eq!(m.paste_tsv("p\t9.5\nq\t1\n").unwrap(), 4);
        assert_eq!(m.cell_text(2, 1).text, "q");
        let before = m.pending();
        assert!(matches!(m.paste_tsv("x\tnot-a-number"), Err(EditRejection::Parse { .. })));
        assert_eq!(m.pending(), before);
        m.selection.click(CellPos::new(1, 2), false);
        m.selection.click(CellPos::new(2, 2), true);
        assert_eq!(m.paste_tsv("0").unwrap(), 2);
        // 선택 되돌리기, 모두 되돌리기
        m.selection.click(CellPos::new(0, 0), false);
        m.selection.click(CellPos::new(0, 3), true);
        assert!(m.revert_selection() >= 1);
        assert_eq!(m.cell_state(0, 0), CellState::Clean);
        m.revert_all();
        assert!(!m.has_changes());
        assert_eq!(m.row_count(), 3);
    }

    #[test]
    fn apply_submitted_rebuilds_source_with_returned_values() {
        let mut m = editable();
        m.set_text(0, 1, "B").unwrap(); // 원천 0
        m.selection = Selection::cell(CellPos::new(1, 0));
        m.delete_selected_rows().unwrap(); // 원천 1
        let new = m.insert_row().unwrap();
        m.set_text(new, 1, "n").unwrap();
        let new_src = m.source_row(new).unwrap();
        let returned: HashMap<usize, Vec<(usize, Value)>> =
            [(0, vec![(4, Value::Int(900))]), (new_src, vec![(0, Value::Int(4)), (4, Value::Int(104))])].into_iter().collect();
        m.apply_submitted(&returned);
        assert!(!m.has_changes());
        assert_eq!(m.row_count(), 3);
        assert_eq!((m.cell_text(0, 1).text.as_str(), m.value_at(0, 4)), ("B", Value::Int(900)));
        assert_eq!(m.value_at(1, 0), Value::Int(3), "지운 행이 빠졌다");
        assert_eq!((m.value_at(2, 0), m.value_at(2, 1)), (Value::Int(4), Value::Text("n".into())));
        assert!(m.cell_text(1, 1).text.ends_with('…'), "잘린 표시가 따라온다");
        // 다시 읽기: 원래 값이 바뀌고 내 고침은 남는다
        m.set_text(0, 2, "9").unwrap();
        m.replace_original_row(0, Some(vec![2.into(), "DB".into(), Value::Decimal("5".parse().unwrap()), 0.into(), 900.into()]));
        assert_eq!(m.cell_text(0, 1).text, "DB");
        assert_eq!(m.cell_state(0, 2), CellState::Edited);
        m.replace_original_row(0, None);
        assert_eq!(m.cell_state(0, 0), CellState::Deleted, "DB 에서 없어진 행");
    }

    /// 필터(G2): 다른 열 필터를 통과한 행의 고유 값, 정렬과 함께, 새 행은 늘 보임, 같은 열 다음 페이지에 이어 감.
    #[test]
    fn filters_combine_with_sort_and_distinct_respects_other_filters() {
        let mut m = GridModel::new(Rc::new(RowsSource {
            columns: vec![GridColumn::new("city", Some(ColumnType::Text)), GridColumn::new("n", Some(ColumnType::Int))],
            rows: vec![
                vec!["서울".into(), 3.into()],
                vec!["부산".into(), 1.into()],
                vec!["서울".into(), 2.into()],
                vec![Value::Null, 5.into()],
                vec!["대구".into(), 1.into()],
            ],
        }));
        let d = m.distinct_values(0);
        assert_eq!(d.iter().map(|d| (d.key.as_str(), d.count, d.null)).collect::<Vec<_>>(), vec![("", 1, true), ("대구", 1, false), ("부산", 1, false), ("서울", 2, false)]);
        m.set_filter(0, Some(ColumnFilter::only(&Value::Text("서울".into()))));
        assert_eq!(m.order(), &[0, 2]);
        assert_eq!(m.filtered_out(), 3);
        m.set_sort(Some(SortState { column: 1, dir: SortDir::Asc }));
        assert_eq!(m.order(), &[2, 0], "거른 뒤 정렬");
        // n 열의 고유 값은 city 필터를 통과한 행에서만
        let dn = m.distinct_values(1);
        assert_eq!(dn.iter().map(|d| d.key.as_str()).collect::<Vec<_>>(), vec!["2", "3"]);
        // 두 열 필터
        m.set_filter(1, Some(ColumnFilter::only(&Value::Int(3))));
        assert_eq!(m.order(), &[0]);
        // 필터 값 → 원래 값(그룹 → 쿼리): 다른 열 필터와 무관하게 읽은 행 전체에서, 못 찾은 열쇠는 센다
        let mut f = ColumnFilter::only(&Value::Int(1));
        f.values.insert("2".into());
        f.values.insert("99".into());
        f.null = true;
        m.set_filter(1, Some(f));
        assert_eq!(m.filter_values(1), Some((true, vec![Value::Int(1), Value::Int(2)], 1)));
        assert_eq!(m.filter_values(0).map(|(n, v, miss)| (n, v, miss)), Some((false, vec![Value::Text("서울".into())], 0)));
        m.set_filter(1, Some(ColumnFilter::only(&Value::Int(3))));
        assert_eq!(m.order(), &[0]);
        // 같은 열의 다음 페이지: 필터를 이어 간다
        let next = Rc::new(RowsSource { columns: m.columns().to_vec(), rows: vec![vec!["서울".into(), 3.into()], vec!["부산".into(), 3.into()]] });
        m.set_source(next, true);
        assert_eq!((m.order(), m.has_filters()), (&[0usize][..], true));
        m.clear_filters();
        assert_eq!(m.row_count(), 2);
        // 다른 열 구성이면 필터를 버린다
        m.set_filter(0, Some(ColumnFilter::only(&Value::Null)));
        m.set_source(Rc::new(RowsSource { columns: vec![GridColumn::new("x", None)], rows: vec![vec![1.into()]] }), true);
        assert!(!m.has_filters());
    }

    #[test]
    fn filter_keeps_new_rows_and_uses_edited_values() {
        let mut m = editable();
        m.set_filter(1, Some(ColumnFilter::only(&Value::Text("a".into()))));
        assert_eq!(m.row_count(), 1);
        m.set_text(0, 1, "b").unwrap();
        assert_eq!(m.row_count(), 1, "고쳐도 바로 빠지지 않는다(다음 정렬·거르기 때까지)");
        m.insert_row().unwrap();
        assert_eq!(m.row_count(), 1, "다시 거르면 고친 값(b) 행은 빠지고, 새 행은 필터와 무관하게 보인다");
        assert!(m.is_inserted_row(0));
        m.set_filter(1, Some(ColumnFilter::only(&Value::Text("b".into()))));
        assert_eq!(m.row_count(), 3, "고친 값(b) 행 + 원래 b 행 + 새 행");
    }

    /// 숨긴 열(G5): 복사·요약·키 이동에서 빠지고, 마지막 보이는 열은 숨기지 않는다. 고정(G4)은 열 수로 자른다.
    #[test]
    fn hidden_columns_skip_copy_moves_and_fill() {
        let mut m = editable();
        assert!(m.set_column_hidden(1, true));
        assert_eq!(m.layout_widths().len(), 4);
        m.auto_size(&WidthRules::default(), true);
        assert_eq!(m.layout_widths()[1], 0.0);
        m.selection.select_all(m.row_count(), m.column_count());
        assert_eq!(m.copy(&CopyFormat::Tsv, true).lines().next(), Some("id\tamount\tcalc"));
        assert_eq!(m.selection_stats().cells, 9);
        // 키 이동: 0 → (1 숨김) → 2
        m.selection = Selection::cell(CellPos::new(0, 0));
        m.move_cursor(0, 1, false);
        assert_eq!(m.cursor().col, 2);
        m.move_cursor(0, -1, false);
        assert_eq!(m.cursor().col, 0);
        // NULL 넣기는 숨긴 열을 건드리지 않는다
        m.selection.click(CellPos::new(0, 0), false);
        m.selection.click(CellPos::new(0, 2), true);
        m.set_selection_null().unwrap();
        assert_eq!(m.cell_state(0, 1), CellState::Clean);
        // 마지막 보이는 열은 못 숨긴다
        for c in [0, 2, 3] {
            m.set_column_hidden(c, true);
        }
        assert_eq!(m.visible_column_count(), 1);
        assert!(!m.set_column_hidden(3, true) || m.visible_column_count() == 1);
        m.show_all_columns();
        assert_eq!(m.hidden_columns(), Vec::<usize>::new());
        m.set_frozen(9);
        assert_eq!(m.frozen(), 4);
    }

    /// 잘린 셀의 전체 값(G16): 넣으면 잘림 표시가 사라지고 편집할 수 있으며, 제출 반영 뒤에도 원천 값이 된다. 합계 줄(G7).
    #[test]
    fn full_value_replaces_truncated_cell_and_totals() {
        let mut m = editable();
        assert!(m.is_truncated(2, 1));
        assert_eq!(m.truncated_bytes(2, 1), Some(5000));
        assert!(matches!(m.can_edit(2, 1), Err(EditRejection::Truncated { .. })));
        m.set_full_value(2, 1, Value::Text("c-전체".into()));
        assert!(!m.is_truncated(2, 1));
        assert_eq!(m.cell_text(2, 1).text, "c-전체");
        m.set_text(2, 1, "x").unwrap();
        let p = m.pending();
        assert_eq!(p.modified[0].1[1], Value::Text("c-전체".into()), "원래 값 = 전체 값(WHERE)");
        m.apply_submitted(&HashMap::new());
        assert_eq!((m.full_value_count(), m.is_truncated(2, 1)), (0, false));
        let (t, complete) = m.column_totals();
        assert!(complete);
        assert_eq!((t[0].sum, t[0].numeric, t[1].numeric, t[1].count), (6.0, 3, 0, 3));
        assert_eq!(t[2].sum, 6.5);
    }

    fn cities() -> GridModel {
        GridModel::new(Rc::new(RowsSource {
            columns: vec![GridColumn::new("city", Some(ColumnType::Text)), GridColumn::new("n", Some(ColumnType::Int))],
            rows: vec![
                vec!["서울".into(), 3.into()],
                vec!["부산".into(), 1.into()],
                vec!["서울".into(), 2.into()],
                vec![Value::Null, 5.into()],
                vec!["부산".into(), 4.into()],
            ],
        }))
    }

    /// 그룹(G3): 머리 줄 끼우기, 그룹 안 정렬, 접기·펴기, 필터·합계·복사·편집이 머리 줄을 건너뜀, 다음 페이지에 이어 감.
    #[test]
    fn grouping_inserts_headers_and_follows_sort_filter_and_collapse() {
        let mut m = cities();
        m.set_sort(Some(SortState { column: 1, dir: SortDir::Desc }));
        m.add_group_column(0);
        // NULL(3) | 부산(4, 1) | 서울(0, 2) — 그룹 안은 n 내림차순
        assert_eq!(m.row_count(), 8);
        assert_eq!(m.data_rows(), &[3, 4, 1, 0, 2]);
        assert!(m.group_at(0).is_some() && m.source_row(0).is_none());
        assert_eq!((m.source_row(2), m.source_row(3), m.source_row(4)), (None, Some(4), Some(1)));
        assert_eq!(m.view_row(1), Some(4));
        assert_eq!(m.group_at(5).map(|g| (g.count, g.value.clone())), Some((2, Value::Text("서울".into()))));
        // 머리글 정렬이 그룹 열이면 그룹 순서도 그 방향
        m.set_sort(Some(SortState { column: 0, dir: SortDir::Desc }));
        assert_eq!(m.group_at(0).map(|g| g.value.clone()), Some(Value::Text("서울".into())));
        m.set_sort(None);
        // 복사·선택 요약은 머리 줄을 뺀다
        m.selection.select_all(m.row_count(), m.column_count());
        assert_eq!(m.copy(&CopyFormat::Tsv, false).lines().count(), 5);
        assert_eq!(m.selection_stats().cells, 10);
        // 접기: 부산 머리 줄(2) → 화면에서 행 둘이 빠지고 커서는 머리 줄에
        assert!(m.set_group_collapsed(2, Some(true)));
        assert_eq!((m.row_count(), m.cursor().row), (6, 2));
        assert_eq!(m.data_rows().len(), 5, "접혀도 데이터 행은 그대로(내보내기·차트)");
        // 숨은 행 드러내기: 원천 1(부산)
        assert_eq!(m.reveal_source_row(1), Some(3));
        assert!(!m.group_at(2).unwrap().collapsed);
        // 모두 접기 / 펴기
        m.set_all_groups_collapsed(true);
        assert_eq!(m.row_count(), 3);
        assert_eq!(m.reveal_data_row(4).and_then(|r| m.source_row(r)), m.data_rows().get(4).copied());
        m.set_all_groups_collapsed(false);
        assert_eq!(m.row_count(), 8);
        // 부모 머리 줄
        assert_eq!(m.parent_group_row(4), Some(2));
        assert_eq!(m.parent_group_row(2), None);
        // 필터와 함께: 서울만
        m.set_filter(0, Some(ColumnFilter::only(&Value::Text("서울".into()))));
        assert_eq!(m.row_count(), 3);
        assert_eq!(m.filtered_out(), 3);
        // 그룹 합계
        m.set_group_sums(true);
        assert_eq!(m.group_at(0).unwrap().sums[1].sum, 5.0);
        m.clear_filters();
        // 다음 페이지(같은 열): 그룹 유지, 다른 열: 해제
        let next = Rc::new(RowsSource { columns: m.columns().to_vec(), rows: vec![vec!["대구".into(), 1.into()]] });
        m.set_source(next, true);
        assert_eq!((m.is_grouped(), m.row_count()), (true, 2));
        m.set_source(Rc::new(RowsSource { columns: vec![GridColumn::new("x", None)], rows: vec![vec![1.into()]] }), true);
        assert!(!m.is_grouped());
    }

    #[test]
    fn grouping_two_levels_and_edits_skip_headers() {
        let mut m = editable();
        m.set_group_columns(vec![2, 9, 0, 2]);
        assert_eq!(m.group_columns(), &[2, 0], "범위 밖·중복은 뺀다");
        assert_eq!(m.row_count(), 3 + 3 + 3);
        // NULL 넣기: 머리 줄이 섞인 범위도 데이터 행만
        m.selection.click(CellPos::new(0, 1), false);
        m.selection.click(CellPos::new(2, 1), true);
        assert_eq!(m.set_selection_null().unwrap(), 1);
        // 새 행은 그룹 밖 끝에
        let r = m.insert_row().unwrap();
        assert_eq!((r, m.group_at(r).is_none()), (m.row_count() - 1, true));
        m.remove_group_column(2);
        m.remove_group_column(0);
        assert!(!m.is_grouped());
        assert_eq!(m.row_count(), 4);
    }

    /// 그룹 후속: 칩 방향(머리글 정렬보다 먼저, 그룹 안 순서는 그대로), 칩 끌어 순서 바꾸기(접힘은 풀림),
    /// 평균·최소·최대 집계(다시 정렬하지 않음), 그룹 해제 뒤에도 집계 선택은 남는다.
    #[test]
    fn group_direction_order_and_aggregates() {
        let mut m = cities();
        m.set_sort(Some(SortState { column: 1, dir: SortDir::Desc }));
        m.add_group_column(0);
        assert_eq!(m.group_dir(0), SortDir::Asc);
        assert!(m.toggle_group_dir(0));
        assert_eq!(m.group_dir(0), SortDir::Desc);
        // 서울(0, 2) | 부산(4, 1) | NULL(3) — 그룹 안은 그대로 n 내림차순
        assert_eq!(m.group_at(0).map(|g| g.value.clone()), Some(Value::Text("서울".into())));
        assert_eq!(m.data_rows(), &[0, 2, 4, 1, 3]);
        assert!(!m.toggle_group_dir(1), "그룹 열이 아니면 그대로");
        // 머리글 정렬을 그 열로 바꿔도 칩 방향이 이긴다
        m.set_sort(Some(SortState { column: 0, dir: SortDir::Asc }));
        assert_eq!(m.group_at(0).map(|g| g.value.clone()), Some(Value::Text("서울".into())));
        // 두 단계 → 순서 바꾸기: n > city
        m.set_sort(None);
        m.add_group_column(1);
        m.set_all_groups_collapsed(true);
        assert_eq!(m.row_count(), 3);
        assert!(m.move_group_column(1, 0));
        assert_eq!(m.group_columns(), &[1, 0]);
        assert_eq!(m.group_at(0).map(|g| (g.column, g.value.clone())), Some((1, Value::Int(1))));
        assert_eq!(m.row_count(), 5 + 5 + 5, "순서를 바꾸면 접힘은 풀린다");
        assert_eq!(m.group_dir(0), SortDir::Desc, "방향은 열을 따라간다");
        assert!(!m.move_group_column(0, 0) && !m.move_group_column(0, 5));
        // 집계: 한 단계 city(내림) → 부산 그룹 = 1, 4
        m.set_group_columns(vec![0]);
        m.set_group_aggregate(Some(GroupAggregate::Avg));
        let busan = m.group_at(3).expect("부산").clone();
        assert_eq!(busan.value, Value::Text("부산".into()));
        assert_eq!(GroupAggregate::Avg.value(&busan.sums[1]), Some(2.5));
        assert_eq!((busan.sums[1].min, busan.sums[1].max), (Some(1.0), Some(4.0)));
        assert!(!m.group_sums());
        m.set_group_sums(true);
        assert_eq!(m.group_aggregate(), Some(GroupAggregate::Sum));
        m.set_group_columns(Vec::new());
        assert_eq!(m.group_aggregate(), Some(GroupAggregate::Sum), "그룹 해제 뒤에도 집계 선택은 남는다");
    }

    /// 열 통계(G8): 보이는 행 / 읽은 행(필터 무시), 지운 행 빼고.
    #[test]
    fn column_stats_shown_and_loaded() {
        let mut m = cities();
        m.set_filter(0, Some(ColumnFilter::only(&Value::Text("부산".into()))));
        let shown = m.column_stats(1, true);
        let all = m.column_stats(1, false);
        assert_eq!((shown.rows, shown.sum, shown.min.clone()), (2, 5.0, Some(Value::Int(1))));
        assert_eq!((all.rows, all.sum, all.distinct, all.max), (5, 15.0, 5, Some(Value::Int(5))));
        let city = m.column_stats(0, false);
        assert_eq!((city.nulls, city.distinct, city.shortest.as_deref()), (1, 2, Some("서울")));
        assert_eq!((m.shown_row_count(), m.loaded_row_count()), (2, 5));
    }

    /// 숫자 서식 시험용: 정수·고정 소수(섞인 scale)·실수(잡음)·NULL·음수·큰 수.
    /// 푸터 열별 집계: 열마다 다른 종류, 기본값, 허용, 거르기·지운 행 반영, 다음 페이지에 이어 감.
    #[test]
    fn footer_aggregates_per_column() {
        use crate::FooterAgg;
        let mut m = cities();
        assert_eq!((m.footer_agg(0), m.footer_agg(1)), (FooterAgg::Count, FooterAgg::Sum), "기본: 글 = 개수, 숫자 = 합계");
        assert!(!m.set_footer_agg(0, Some(FooterAgg::Avg)), "글 열은 평균 없음");
        assert!(m.set_footer_agg(0, Some(FooterAgg::Distinct)));
        assert!(m.set_footer_agg(1, Some(FooterAgg::Max)));
        assert_eq!(m.footer_agg(1), FooterAgg::Max);
        let f = m.footer_totals();
        assert_eq!((f.shown, f.loaded, f.filtered, f.complete), (5, 5, false, true));
        assert_eq!(f.cells[0].distinct, Some(2), "서울·부산(NULL 빼고)");
        assert_eq!(f.cells[1].max, Some(Value::Int(5)));
        // 한 열만 바꾸면 다른 열은 그대로
        assert!(m.set_footer_agg(1, Some(FooterAgg::Min)));
        assert_eq!(m.footer_agg(0), FooterAgg::Distinct);
        // 거르기 반영
        m.set_filter(0, Some(ColumnFilter::only(&Value::Text("서울".into()))));
        let f = m.footer_totals();
        assert_eq!((f.shown, f.loaded, f.filtered), (2, 5, true));
        assert_eq!((f.cells[0].distinct, f.cells[1].min.clone()), (Some(1), Some(Value::Int(2))));
        // 다음 페이지(같은 열): 고른 집계를 이어 간다
        let next = Rc::new(RowsSource { columns: m.columns().to_vec(), rows: vec![vec!["서울".into(), 9.into()]] });
        m.set_source(next, true);
        assert_eq!((m.footer_agg(0), m.footer_agg(1)), (FooterAgg::Distinct, FooterAgg::Min));
        m.reset_footer_aggs();
        assert_eq!((m.footer_agg(0), m.footer_agg(1)), (FooterAgg::Count, FooterAgg::Sum));
        assert!(m.set_footer_agg(1, Some(FooterAgg::None)));
        assert_eq!(m.footer_agg(1), FooterAgg::None);
    }

    #[test]
    fn footer_skips_deleted_rows() {
        let mut m = editable();
        let before = m.footer_totals();
        m.selection = Selection::cell(CellPos::new(0, 0));
        m.delete_selected_rows().unwrap();
        let after = m.footer_totals();
        assert_eq!(after.shown + 1, before.shown, "지운 행은 보이는 행에서 뺀다");
        assert_eq!(after.cells[0].total.count + 1, before.cells[0].total.count);
    }

    fn numbers() -> GridModel {
        let d = |s: &str| Value::Decimal(<rust_decimal::Decimal as std::str::FromStr>::from_str(s).unwrap());
        GridModel::new(Rc::new(RowsSource {
            columns: vec![
                GridColumn::new("n", Some(ColumnType::Int)),
                GridColumn::new("amt", Some(ColumnType::Decimal)),
                GridColumn::new("f", Some(ColumnType::Float)),
                GridColumn::new("t", Some(ColumnType::Text)),
            ],
            rows: vec![
                vec![Value::Int(1234567), d("12.5"), Value::Float(0.1 + 0.2), Value::Text("a".into())],
                vec![Value::Int(-5), d("-1000.25"), Value::Float(2.0), Value::Text("1000".into())],
                vec![Value::Null, Value::Null, Value::Null, Value::Null],
                vec![Value::Int(30), d("1234567890123456789012345.1"), Value::Float(-1234.5), Value::Text("b".into())],
            ],
        }))
    }

    #[test]
    fn auto_number_format_and_original_values() {
        let mut m = numbers();
        let col = |m: &GridModel, c: usize| (0..m.row_count()).map(|r| m.cell_text(r, c).text).collect::<Vec<_>>();
        assert_eq!(col(&m, 0), ["1,234,567", "-5", "<null>", "30"]);
        // Decimal: 읽은 값 scale 최댓값(2)에 맞춤, 28자리도 정확(글자 길)
        assert_eq!(col(&m, 1), ["12.50", "-1,000.25", "<null>", "1,234,567,890,123,456,789,012,345.10"]);
        // Float: 잡음(0.30000000000000004)은 1자리로
        assert_eq!(col(&m, 2), ["0.3", "2.0", "<null>", "-1,234.5"]);
        assert_eq!(col(&m, 3), ["a", "1000", "<null>", "b"]);
        // 기본 복사·값은 원본
        m.selection.select_all(m.row_count(), m.column_count());
        let raw = m.copy(&CopyFormat::Tsv, false);
        assert!(raw.starts_with("1234567	12.5	0.30000000000000004	a
"), "{raw}");
        // 보이는 대로 복사
        let shown = m.copy_displayed(false);
        assert!(shown.starts_with("1,234,567	12.50	0.3	a
"), "{shown}");
        assert!(shown.contains("			
"), "NULL 은 빈 칸: {shown}");
        // 정렬은 값 기준(글자 "1,234,567" < "30" 이 아니라 -5 < 30 < 1234567)
        m.set_sort(Some(SortState { column: 0, dir: SortDir::Asc }));
        assert_eq!(col(&m, 0), ["<null>", "-5", "30", "1,234,567"]);
        // 자동 끄기 → 원본
        assert!(m.set_auto_numbers(false));
        assert_eq!(col(&m, 0), ["<null>", "-5", "30", "1234567"]);
        assert!(m.set_auto_numbers(true));
    }

    #[test]
    fn edited_and_inserted_values_grow_auto_decimals() {
        let mut m = numbers();
        m.editable = true;
        let cols: Vec<GridColumn> = m.columns().iter().cloned().map(|mut c| { c.editable = true; c }).collect();
        m.set_columns(cols);
        let col = |m: &GridModel, c: usize| (0..m.row_count()).map(|r| m.cell_text(r, c).text).collect::<Vec<_>>();
        assert_eq!(m.cell_text(0, 1).text, "12.50");
        // 소수 2자리 열에 1.2345 → 4자리로 늘어 열 전체가 4자리
        m.set_text(1, 1, "1.2345").unwrap();
        assert_eq!(col(&m, 1), ["12.5000", "1.2345", "<null>", "1,234,567,890,123,456,789,012,345.1000"]);
        // 원본 값·정렬은 그대로
        assert_eq!(m.cell_value(0, 1), m.source().value(0, 1).into());
        assert_eq!(m.cell_value(1, 1).map(|v| v.to_string()), Some("1.2345".to_string()));
        m.set_sort(Some(SortState { column: 1, dir: SortDir::Asc }));
        assert_eq!(col(&m, 1), ["<null>", "1.2345", "12.5000", "1,234,567,890,123,456,789,012,345.1000"]);
        m.set_sort(None);
        // 자릿수가 적은 값으로 고쳐도 줄지 않는다
        m.set_text(1, 1, "3").unwrap();
        assert_eq!(m.cell_text(1, 1).text, "3.0000");
        // 정수 열은 0 그대로, 글 열은 무시
        m.set_text(0, 3, "1.23456").unwrap();
        assert_eq!(m.cell_text(0, 0).text, "1,234,567");
        // 새 행(복제·붙여넣기): 실수 열에 소수 3자리
        m.selection = Selection::cell(CellPos::new(0, 2));
        let row = m.insert_row().unwrap();
        m.selection = Selection::cell(CellPos::new(row, 2));
        m.paste_tsv("0.125").unwrap();
        assert_eq!(m.cell_text(0, 2).text, "0.300", "실수 열 1 → 3자리");
        m.selection = Selection::cell(CellPos::new(row, 2));
        m.duplicate_rows().unwrap();
        assert_eq!(m.cell_text(m.row_count() - 1, 2).text, "0.125");
        // 사용자 마스크가 있으면 마스크 그대로
        assert!(m.set_number_format(1, ColumnNumberFormat::Mask(NumberMask::parse("0.0").unwrap())));
        m.set_text(0, 1, "1.234567").unwrap();
        assert_eq!(m.cell_text(0, 1).text, "1.2");
        assert!(m.set_number_format(1, ColumnNumberFormat::Auto));
        assert_eq!(m.cell_text(0, 1).text, "1.234567", "자동으로 돌아오면 늘어난 자릿수(6)");
    }

    #[test]
    fn user_number_format_overrides_auto_and_follows_pages() {
        let mut m = numbers();
        let mask = NumberMask::parse("#,##0.0").unwrap();
        assert!(m.set_number_format(0, ColumnNumberFormat::Mask(mask.clone())));
        assert!(!m.set_number_format(0, ColumnNumberFormat::Mask(mask)), "같은 값");
        assert_eq!(m.cell_text(0, 0).text, "1,234,567.0");
        assert!(m.set_number_format(1, ColumnNumberFormat::Plain));
        assert_eq!(m.cell_text(0, 1).text, "12.5");
        // 합계 줄·그룹 값 글도 같은 서식
        assert_eq!(m.value_text(&Value::Int(1234597), 0), "1,234,597.0");
        // 거르기 고유 값은 원본 값 기준(서식으로 합쳐지지 않는다)
        let mut m2 = numbers();
        m2.set_number_format(2, ColumnNumberFormat::Mask(NumberMask::parse("0").unwrap()));
        assert_eq!(m2.distinct_values(2).len(), 4);
        // 같은 열의 다음 페이지: 사용자 서식 유지, 자동 자릿수는 줄지 않는다
        let page2 = Rc::new(RowsSource {
            columns: m.columns().to_vec(),
            rows: vec![vec![Value::Int(7), Value::Decimal(rust_decimal::Decimal::new(5, 0)), Value::Float(1.0), Value::Null]],
        });
        let mut auto = numbers();
        auto.set_source(page2.clone(), true);
        assert_eq!(auto.cell_text(0, 1).text, "5.00", "앞 페이지 자릿수(2) 유지");
        assert_eq!(auto.cell_text(0, 2).text, "1.0");
        m.set_source(page2, true);
        assert_eq!(m.cell_text(0, 0).text, "7.0");
        assert_eq!(m.number_format(1), ColumnNumberFormat::Plain);
        // 다른 열 구성이면 지운다
        m.set_source(Rc::new(RowsSource { columns: vec![GridColumn::new("x", Some(ColumnType::Int))], rows: vec![vec![Value::Int(1000)]] }), true);
        assert_eq!(m.number_format(0), ColumnNumberFormat::Auto);
        assert_eq!(m.cell_text(0, 0).text, "1,000");
    }

    #[test]
    fn number_format_widens_column() {
        let mut m = numbers();
        let rules = WidthRules::default();
        m.auto_size(&rules, true);
        let before = m.widths()[0];
        m.set_width(0, 40.0, &rules);
        m.set_number_format(0, ColumnNumberFormat::Mask(NumberMask::parse("#,##0.000000").unwrap()));
        m.fit_number_column(0, &rules);
        assert!(m.widths()[0] > before, "사용자 너비도 서식 글이 잘리지 않게 넓힌다");
        // "1,234,567.000000" 16칸 × 8 + 16
        assert_eq!(m.widths()[0], 144.0);
    }

    fn dates() -> GridModel {
        let d = |y, mo, da| Value::Date(chrono::NaiveDate::from_ymd_opt(y, mo, da).unwrap());
        let dt = |y, mo, da, h| Value::DateTime(chrono::NaiveDate::from_ymd_opt(y, mo, da).unwrap().and_hms_opt(h, 30, 0).unwrap());
        GridModel::new(Rc::new(RowsSource {
            columns: vec![GridColumn::new("d", Some(ColumnType::Date)), GridColumn::new("ts", Some(ColumnType::DateTime)), GridColumn::new("n", Some(ColumnType::Int))],
            rows: vec![
                vec![d(2026, 12, 1), dt(2026, 1, 2, 9), Value::Int(1)],
                vec![d(2025, 3, 9), dt(2024, 11, 30, 23), Value::Int(2)],
                vec![Value::Null, Value::Null, Value::Null],
                vec![d(2026, 2, 15), dt(2025, 6, 7, 0), Value::Int(3)],
            ],
        }))
    }

    #[test]
    fn date_format_is_display_only() {
        use crate::dateformat::DateMask;
        let mut m = dates();
        let col = |m: &GridModel, c: usize| (0..m.row_count()).map(|r| m.cell_text(r, c).text).collect::<Vec<_>>();
        assert!(m.is_date_column(0) && m.is_date_column(1) && !m.is_date_column(2));
        assert_eq!(col(&m, 0), ["2026-12-01", "2025-03-09", "<null>", "2026-02-15"]);
        // 마스크: 열 화면 글만 바뀐다
        assert!(m.set_date_format(0, ColumnDateFormat::Mask(DateMask::parse("dd.MM.yy").unwrap())));
        assert!(!m.set_date_format(0, ColumnDateFormat::Mask(DateMask::parse("dd.MM.yy").unwrap())), "같은 값");
        assert!(m.set_date_format(1, ColumnDateFormat::Mask(DateMask::parse("yyyy/MM/dd HH시").unwrap())));
        assert_eq!(col(&m, 0), ["01.12.26", "09.03.25", "<null>", "15.02.26"]);
        assert_eq!(col(&m, 1), ["2026/01/02 09시", "2024/11/30 23시", "<null>", "2025/06/07 00시"]);
        assert_eq!(m.date_format(0), ColumnDateFormat::Mask(DateMask::parse("dd.MM.yy").unwrap()));
        assert_eq!(m.date_format(2), ColumnDateFormat::Auto);
        // 정렬은 원본 값 기준(글자 "01.12.26" < "09.03.25" 가 아니라 날짜 순)
        m.set_sort(Some(SortState { column: 0, dir: SortDir::Asc }));
        assert_eq!(col(&m, 0), ["<null>", "09.03.25", "15.02.26", "01.12.26"]);
        // 기본 복사는 원본, 보이는 대로 복사는 서식 글
        m.selection.select_all(m.row_count(), m.column_count());
        let raw = m.copy(&CopyFormat::Tsv, false);
        assert!(raw.contains("2025-03-09\t2024-11-30 23:30:00\t2"), "{raw}");
        let shown = m.copy_displayed(false);
        assert!(shown.contains("09.03.25\t2024/11/30 23시\t2"), "{shown}");
        // 푸터 최솟값·최댓값·필터 목록 글(value_text)도 서식, 집계 값은 원본
        assert!(m.set_footer_agg(0, Some(FooterAgg::Min)));
        let f = m.footer_totals();
        let min = f.cells[0].min.clone();
        assert_eq!(min, Some(Value::Date(chrono::NaiveDate::from_ymd_opt(2025, 3, 9).unwrap())));
        assert_eq!(m.value_text(&min.unwrap(), 0), "09.03.25");
        // 서식 없음·자동 = 기본 표기
        assert!(m.set_date_format(0, ColumnDateFormat::Plain));
        assert_eq!(m.date_display(0), None);
        assert_eq!(col(&m, 0)[1], "2025-03-09");
        // 다음 페이지(같은 열)에는 이어 가고, 다른 열 구성이면 지운다
        let src = m.source.clone();
        let rows: Vec<Vec<Value>> = (0..src.row_count()).map(|r| (0..3).map(|c| src.value(r, c)).collect()).collect();
        m.set_source(Rc::new(RowsSource { columns: src.columns().to_vec(), rows }), true);
        assert_eq!(m.date_format(1), ColumnDateFormat::Mask(DateMask::parse("yyyy/MM/dd HH시").unwrap()));
        m.set_source(Rc::new(RowsSource { columns: vec![GridColumn::new("x", Some(ColumnType::Date))], rows: vec![] }), true);
        assert_eq!(m.date_format(0), ColumnDateFormat::Auto);
    }

    /// 표시 시간대: 시간대 있는 열만 표시가 바뀌고(기본 KST), 정렬·기본 복사·값은 원본 절대 시각, 시간대 없는 열은 그대로.
    #[test]
    fn time_zone_is_display_only() {
        use chrono::TimeZone as _;
        let utc = |d, h| Value::DateTimeTz(chrono::Utc.with_ymd_and_hms(2026, 10, d, h, 0, 0).unwrap());
        let naive = Value::DateTime(chrono::NaiveDate::from_ymd_opt(2026, 10, 28).unwrap().and_hms_opt(15, 0, 0).unwrap());
        let mut m = GridModel::new(Rc::new(RowsSource {
            columns: vec![GridColumn::new("tz", Some(ColumnType::DateTimeTz)), GridColumn::new("ts", Some(ColumnType::DateTime))],
            rows: vec![vec![utc(28, 15), naive.clone()], vec![utc(28, 1), naive.clone()], vec![Value::Null, Value::Null]],
        }));
        let col = |m: &GridModel, c: usize| (0..m.row_count()).map(|r| m.cell_text(r, c).text).collect::<Vec<_>>();
        assert_eq!(m.time_zone(), TimeZoneSetting::Kst, "기본 KST");
        // 15:00 UTC = 다음 날 00:00 KST
        assert_eq!(col(&m, 0), ["2026-10-29 00:00:00 +09:00", "2026-10-28 10:00:00 +09:00", "<null>"]);
        assert_eq!(col(&m, 1), ["2026-10-28 15:00:00", "2026-10-28 15:00:00", "<null>"], "시간대 없는 값은 그대로");
        let rules = WidthRules::default();
        m.auto_size(&rules, true);
        assert!(!m.set_time_zone(TimeZoneSetting::Kst), "같은 값");
        assert!(m.set_time_zone(TimeZoneSetting::Utc));
        assert!(m.needs_auto_size(), "시간대 열 너비를 다시 잰다");
        assert_eq!(m.widths()[1] > 0.0, true, "시간대 없는 열 너비는 그대로");
        assert_eq!(col(&m, 0)[0], "2026-10-28 15:00:00 +00:00");
        assert!(m.set_time_zone(TimeZoneSetting::Fixed(-300)));
        assert_eq!(col(&m, 0)[0], "2026-10-28 10:00:00 -05:00");
        assert_eq!(col(&m, 1)[0], "2026-10-28 15:00:00");
        m.set_time_zone(TimeZoneSetting::Kst);
        // 정렬은 절대 시각(값) 기준
        m.set_sort(Some(SortState { column: 0, dir: SortDir::Asc }));
        assert_eq!(col(&m, 0), ["<null>", "2026-10-28 10:00:00 +09:00", "2026-10-29 00:00:00 +09:00"]);
        // 기본 복사는 원본(UTC 표기), 보이는 대로 복사는 화면 시간대
        m.selection.select_all(m.row_count(), m.column_count());
        let raw = m.copy(&CopyFormat::Tsv, false);
        assert!(raw.contains("2026-10-28 15:00:00+00:00"), "{raw}");
        let shown = m.copy_displayed(false);
        assert!(shown.contains("2026-10-29 00:00:00 +09:00\t2026-10-28 15:00:00"), "{shown}");
        // 푸터 최솟값: 값은 원본, 글은 화면 시간대
        assert!(m.set_footer_agg(0, Some(FooterAgg::Max)));
        let max = m.footer_totals().cells[0].max.clone().unwrap();
        assert_eq!(max, utc(28, 15));
        assert_eq!(m.value_text(&max, 0), "2026-10-29 00:00:00 +09:00");
        // 사용자 마스크도 화면 시간대로, `zzz` = 그 오프셋
        m.set_date_format(0, ColumnDateFormat::Mask(DateMask::parse("MM-dd HH:mm zzz").unwrap()));
        assert_eq!(m.value_text(&max, 0), "10-29 00:00 +09:00");
        // 오프셋 없이 친 시각은 화면 시간대로 읽는다(제출 값은 절대 시각)
        m.editable = true;
        let cols: Vec<GridColumn> = m.columns().iter().cloned().map(|mut c| { c.editable = true; c }).collect();
        m.set_columns(cols);
        let row = (0..m.row_count()).find(|&r| m.source_row(r) == Some(1)).unwrap();
        m.set_text(row, 0, "2026-10-28 09:00").unwrap();
        m.set_text(row, 1, "2026-10-28 09:00").unwrap();
        let p = m.pending();
        assert_eq!(p.modified[0].2[0], utc(28, 0), "KST 09:00 = UTC 00:00");
        assert_eq!(p.modified[0].2[1], Value::DateTime(chrono::NaiveDate::from_ymd_opt(2026, 10, 28).unwrap().and_hms_opt(9, 0, 0).unwrap()));
    }

    /// 셀마다 막는 원천: 합친 칸에 먹힌 자리처럼 그 셀만 편집을 거절한다.
    struct Locked(RowsSource);
    impl GridSource for Locked {
        fn columns(&self) -> &[GridColumn] {
            &self.0.columns
        }
        fn row_count(&self) -> usize {
            self.0.rows.len()
        }
        fn value(&self, row: usize, col: usize) -> Value {
            self.0.value(row, col)
        }
        fn cell_editable(&self, row: usize, col: usize) -> bool {
            (row, col) != (1, 1)
        }
    }

    fn text_cols(n: usize) -> Vec<GridColumn> {
        (0..n).map(|i| {
            let mut c = GridColumn::new(format!("c{i}"), Some(ColumnType::Text));
            c.editable = true;
            c
        }).collect()
    }

    #[test]
    fn source_can_lock_single_cells() {
        let rows = vec![vec!["a".into(), "b".into()], vec!["c".into(), "d".into()]];
        let mut m = GridModel::new(Rc::new(Locked(RowsSource { columns: text_cols(2), rows })));
        m.editable = true;
        assert_eq!(m.can_edit(1, 1), Err(EditRejection::ReadOnlyCell { column: "c1".into() }));
        assert!(m.can_edit(1, 0).is_ok() && m.can_edit(0, 1).is_ok());
        assert!(m.set_text(1, 1, "x").is_err());
        assert_eq!(m.value_at(1, 1), Value::from("d"));
    }

    /// 같은 표의 새 판: 끌어 정한 너비만 남고(열 수가 같을 때) 커서는 준 칸(범위 안으로), 변경은 버린다.
    #[test]
    fn replace_source_keeps_manual_widths_and_sets_cursor() {
        let rules = WidthRules::default();
        let rows = |n: usize| (0..n).map(|r| vec![Value::from(format!("r{r}")), Value::from("x")]).collect::<Vec<_>>();
        let mut m = GridModel::new(Rc::new(RowsSource { columns: text_cols(2), rows: rows(3) }));
        m.editable = true;
        m.auto_size(&rules, true);
        m.set_width(1, 333.0, &rules);
        m.set_text(0, 0, "고침").unwrap();
        m.replace_source(Rc::new(RowsSource { columns: text_cols(2), rows: rows(5) }), CellPos::new(4, 1));
        assert!(!m.has_changes());
        assert_eq!((m.row_count(), m.cursor()), (5, CellPos::new(4, 1)));
        assert_eq!(m.widths()[1], 333.0, "끌어 정한 너비는 그대로");
        assert_eq!(m.widths()[0], 0.0, "자동 너비 열은 다시 잰다");
        // 열 수가 바뀌면 모두 다시, 커서는 범위 안으로
        m.replace_source(Rc::new(RowsSource { columns: text_cols(3), rows: rows(2).into_iter().map(|mut r| { r.push("y".into()); r }).collect() }), CellPos::new(9, 9));
        assert_eq!(m.cursor(), CellPos::new(1, 2));
        assert!(m.widths().iter().all(|w| *w == 0.0));
    }

    // ── docs/88 S1·S5·S10 ──

    /// 값 읽기를 세는 원천(빌림 접근 없음 — 기본 `value_ref` = None 경로도 시험한다).
    struct Counting {
        inner: MemorySource,
        values: Cell<usize>,
        truncated: Cell<usize>,
    }
    impl GridSource for Counting {
        fn columns(&self) -> &[GridColumn] {
            &self.inner.columns
        }
        fn row_count(&self) -> usize {
            self.inner.rows.len()
        }
        fn value(&self, row: usize, col: usize) -> Value {
            self.values.set(self.values.get() + 1);
            self.inner.value(row, col)
        }
        fn is_truncated(&self, row: usize, col: usize) -> bool {
            self.truncated.set(self.truncated.get() + 1);
            self.inner.is_truncated(row, col)
        }
        fn truncated_bytes(&self, row: usize, col: usize) -> Option<usize> {
            self.inner.truncated_bytes(row, col)
        }
        fn hidden_count(&self) -> usize {
            self.inner.hidden
        }
        fn hidden_value(&self, row: usize, i: usize) -> Value {
            self.inner.hidden_value(row, i)
        }
    }

    /// S1: 열 정보만 바꿀 때 행을 복사하지 않는다(원천 값·잘림을 한 번도 묻지 않고, 원래 원천을 감싼다. 다시
    /// 불러도 겹쳐 싸지 않는다).
    #[test]
    fn set_columns_wraps_source_without_copying_rows() {
        let base = editable();
        let mem = MemorySource {
            columns: base.columns().iter().cloned().map(|mut c| { c.editable = false; c }).collect(),
            rows: (0..base.source.row_count()).map(|r| base.original_row(r)).collect(),
            hidden: 1,
            truncated: [((2, 1), 5000)].into_iter().collect(),
        };
        let src = Rc::new(Counting { inner: mem, values: Cell::new(0), truncated: Cell::new(0) });
        let dyn_src: Rc<dyn GridSource> = src.clone();
        let mut m = GridModel::new(dyn_src.clone());
        src.values.set(0);
        src.truncated.set(0);
        for _ in 0..3 {
            m.set_columns(base.columns().to_vec());
        }
        assert_eq!((src.values.get(), src.truncated.get()), (0, 0), "set_columns 가 원천 셀을 읽었다");
        let w = m.columns_override.as_ref().expect("감싼 원천");
        assert!(Rc::ptr_eq(&w.inner, &dyn_src), "안쪽은 원래 원천 그대로(겹쳐 싸지 않음)");
        assert!(std::ptr::addr_eq(Rc::as_ptr(w), Rc::as_ptr(m.source())));
        assert!(m.columns().iter().all(|c| c.name == "calc" || c.editable));
        // 값·잘림·숨은 열은 그대로
        assert_eq!(m.value_at(2, 1), Value::Text("c".into()));
        assert!(m.is_truncated(2, 1));
        assert_eq!(m.truncated_bytes(2, 1), Some(5000));
        assert_eq!(m.source().hidden_value(1, 0), Value::Int(101));
        // 빌림 접근이 없는 원천도 그리기 글이 같다
        assert_eq!(m.cell_text(1, 1).text, "a");
        assert_eq!(m.cell_text(2, 1).text, "c…");
    }

    /// 모델이 보이는 모든 것(값·글·잘림·상태·제출할 변경).
    fn snapshot(m: &GridModel) -> Vec<String> {
        let mut out = Vec::new();
        for r in 0..m.row_count() {
            for c in 0..m.column_count() {
                out.push(format!(
                    "{r},{c}: {:?} {:?} {} {:?} {:?} {:?}",
                    m.cell_value(r, c),
                    m.cell_text(r, c),
                    m.is_truncated(r, c),
                    m.truncated_bytes(r, c),
                    m.cell_state(r, c),
                    m.can_edit(r, c)
                ));
            }
        }
        out.push(format!("{:?}", m.pending()));
        out.push(format!("{:?}", m.column_totals()));
        out
    }

    /// S1: 다시 읽은 전체 값·편집·제출·충돌 뒤 다시 읽기가 열 정보를 바꾸기 전과 똑같이 동작한다.
    #[test]
    fn set_columns_keeps_full_values_edits_and_submit() {
        let prepare = |wrap: bool| {
            let mut m = editable();
            m.set_full_value(0, 1, Value::Text("b-전체".into()));
            if wrap {
                m.set_columns(m.columns().to_vec());
                // 예전 사본과 같게: 다시 읽은 전체 값은 원천 값이 된다
                assert_eq!(m.full_value_count(), 0);
                assert_eq!(m.source().value(0, 1), Value::Text("b-전체".into()));
            }
            m
        };
        let (mut a, mut b) = (prepare(false), prepare(true));
        assert_eq!(snapshot(&a), snapshot(&b));
        for m in [&mut a, &mut b] {
            m.set_text(0, 2, "7.25").unwrap();
            m.set_full_value(2, 1, Value::Text("c-전체".into()));
            m.set_text(2, 1, "x").unwrap();
            let row = m.insert_row().unwrap();
            m.set_text(row, 1, "새").unwrap();
            m.set_sort(Some(SortState { column: 0, dir: SortDir::Desc }));
        }
        assert_eq!(snapshot(&a), snapshot(&b));
        // 충돌 뒤 다시 읽기(값이 모자란 행 포함), 열 정보를 또 바꾸기
        for m in [&mut a, &mut b] {
            m.replace_original_row(1, Some(vec![1.into(), "DB".into()]));
            m.replace_original_row(2, Some(vec![3.into(), "c2".into(), Value::Decimal("3".parse().unwrap()), 0.into(), 333.into()]));
        }
        b.set_columns(b.columns().to_vec());
        assert_eq!(snapshot(&a), snapshot(&b));
        let returned: HashMap<usize, Vec<(usize, Value)>> = [(0, vec![(4, Value::Int(900))])].into_iter().collect();
        a.apply_submitted(&returned);
        b.apply_submitted(&returned);
        assert_eq!(snapshot(&a), snapshot(&b));
        assert!(b.columns_override.is_none());
    }

    /// 예전 선택 합계 계산(값 복제 + Decimal 글 거치기) — 결과 비교용.
    fn stats_reference(m: &GridModel) -> SelectionStats {
        let rect = m.selection_rect();
        let cols = m.visible_cols(rect.cols.clone());
        let data_rows = rect.rows.clone().filter(|r| m.source_row(*r).is_some()).count();
        let mut st = SelectionStats { cells: data_rows * cols.len(), ..Default::default() };
        for r in rect.rows.clone() {
            let Some(src) = m.source_row(r) else { continue };
            for &c in &cols {
                let v = match m.value_at(src, c) {
                    Value::Int(i) => i as f64,
                    Value::Float(f) => f,
                    Value::Decimal(d) => d.to_string().parse().unwrap_or(0.0),
                    _ => continue,
                };
                st.numeric += 1;
                st.sum += v;
            }
        }
        st
    }

    /// S5: 같은 선택·같은 데이터면 다시 계산하지 않고, 선택·편집·정렬·숨긴 열·다시 읽은 값이 바뀌면 다시 계산한다.
    /// 값은 예전 계산과 같다.
    #[test]
    fn selection_stats_cached_until_selection_or_data_changes() {
        let mut m = editable();
        m.selection.select_all(m.row_count(), m.column_count());
        let runs = |m: &GridModel| m.stats_runs.get();
        let first = m.selection_stats();
        assert_eq!(first, stats_reference(&m));
        let n = runs(&m);
        for _ in 0..5 {
            assert_eq!(m.selection_stats(), first);
        }
        assert_eq!(runs(&m), n, "같은 선택은 다시 계산하지 않는다");
        let check = |m: &mut GridModel, what: &str, f: &dyn Fn(&mut GridModel)| {
            let before = runs(m);
            f(m);
            let st = m.selection_stats();
            assert_eq!(runs(m), before + 1, "{what} 뒤 다시 계산");
            assert_eq!(st, stats_reference(m), "{what}");
            m.selection_stats();
            assert_eq!(runs(m), before + 1, "{what} 뒤 두 번째는 캐시");
        };
        check(&mut m, "편집", &|m| m.set_text(0, 2, "10.5").unwrap());
        check(&mut m, "선택 바꾸기", &|m| m.selection = Selection::cell(CellPos::new(0, 0)));
        check(&mut m, "넓히기", &|m| m.selection.select_all(m.row_count(), m.column_count()));
        check(&mut m, "정렬", &|m| m.set_sort(Some(SortState { column: 2, dir: SortDir::Desc })));
        check(&mut m, "열 숨기기", &|m| {
            m.set_column_hidden(2, true);
        });
        check(&mut m, "열 보이기", &|m| m.show_all_columns());
        check(&mut m, "새 행", &|m| {
            m.insert_row().unwrap();
            m.selection.select_all(m.row_count(), m.column_count());
        });
        check(&mut m, "새 행 값", &|m| {
            let r = m.row_count() - 1;
            m.set_text(r, 2, "1.125").unwrap();
        });
        check(&mut m, "되돌리기", &|m| m.revert_all());
        check(&mut m, "전체 값", &|m| m.set_full_value(2, 1, Value::Text("c".into())));
        check(&mut m, "열 정보", &|m| m.set_columns(m.columns().to_vec()));
        check(&mut m, "다시 읽기", &|m| {
            m.replace_original_row(1, Some(vec![1.into(), "a".into(), Value::Decimal("4.75".parse().unwrap()), 0.into(), 101.into()]))
        });
        check(&mut m, "제출", &|m| m.apply_submitted(&HashMap::new()));
        check(&mut m, "필터", &|m| m.set_filter(1, Some(ColumnFilter::only(&Value::Text("b".into())))));
        check(&mut m, "그룹", &|m| {
            m.clear_filters();
            m.add_group_column(3);
            m.selection.select_all(m.row_count(), m.column_count());
        });
        check(&mut m, "새 원천", &|m| {
            let rows = vec![vec![1.into(), "z".into(), Value::Decimal("0.1".parse().unwrap()), 2.into()]];
            m.set_source(Rc::new(RowsSource { columns: m.columns().to_vec(), rows }), true)
        });
    }

    /// S5: Decimal → f64 가 글로 바꿔 읽은 값과 같다(빠른 길·느린 길 모두).
    #[test]
    fn decimal_to_f64_matches_string_parse() {
        use rust_decimal::Decimal;
        let mut buf = String::new();
        let mut cases: Vec<Decimal> = [
            "0", "-0", "0.1", "-0.1", "2.675", "1.00", "123456789.123456789", "9007199254740991", "9007199254740993",
            "0.0000000000000000000000000001", "79228162514264337593543950335", "-79228162514264337593543950335",
            "3.1415926535897932384626433832", "12345678901234567890.12345678",
        ]
        .iter()
        .map(|s| s.parse().unwrap())
        .collect();
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        for _ in 0..20_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let m = (x >> (x % 40)) as i64 / 2 * if x & 1 == 0 { 1 } else { -1 };
            cases.push(Decimal::new(m, (x % 29) as u32));
        }
        for d in cases {
            let want: f64 = d.to_string().parse().unwrap_or(0.0);
            let got = decimal_to_f64(&d, &mut buf);
            assert!(got == want, "{d}: {got} != {want}");
        }
    }

    /// S10: 빌린 값으로 그린 글이 예전(값 복제) 글과 같다 — 여러 줄·긴 글·바이트·잘림·편집·새 행 DEFAULT.
    #[test]
    fn cell_text_from_borrowed_values_matches_owned() {
        let long = "가\r\n나\t다".repeat(600);
        let png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
        let mut cols = text_cols(2);
        cols.push(GridColumn::new("b", Some(ColumnType::Bytes)));
        cols.push(GridColumn::new("n", Some(ColumnType::Decimal)));
        cols.push(GridColumn::new("d", Some(ColumnType::Date)));
        cols[0].insert_default = true;
        let date = Value::Date(chrono::NaiveDate::from_ymd_opt(2026, 11, 12).unwrap());
        let rows = vec![
            vec![Value::Text(long.clone()), Value::Null, Value::Bytes(png), Value::Decimal("12.3400".parse().unwrap()), date.clone()],
            vec![Value::Text("x".into()), Value::Text("짧은".into()), Value::Bytes(vec![1, 2]), Value::Null, Value::Null],
        ];
        let ds = {
            let metas = cols.iter().map(|c| lumi_data::ColumnMeta { name: c.name.clone(), column_type: c.column_type.unwrap() }).collect();
            let mut b = lumi_data::DatasetBuilder::new(metas, 2);
            for r in &rows {
                b.push_row(r.clone()).unwrap();
            }
            b.finish()
        };
        let sources: Vec<Rc<dyn GridSource>> = vec![
            Rc::new(crate::DatasetSource::new(ds).with_columns(cols.clone()).with_truncated([(0, 0), (1, 2)])),
            Rc::new(MemorySource { columns: cols.clone(), rows: rows.clone(), hidden: 0, truncated: [((0, 0), 0), ((1, 2), 0)].into_iter().collect() }),
            Rc::new(RowsSource { columns: cols.clone(), rows }),
        ];
        for src in sources {
            let mut m = GridModel::new(src);
            m.editable = true;
            m.set_text(1, 1, "고친\n값").unwrap();
            m.insert_row().unwrap();
            for r in 0..m.row_count() {
                for c in 0..m.column_count() {
                    let src = m.source_row(r).unwrap();
                    let want = if let Some(CellInput::Default) = m.overlay.inserted_cells(src).and_then(|x| x.get(c)) {
                        CellText { text: DEFAULT_TEXT.to_string(), kind: CellKind::Null }
                    } else {
                        display_text_zoned(&m.value_at(src, c), m.number_display(c), m.date_display(c), m.zone, m.src_truncated(src, c))
                    };
                    assert_eq!(m.cell_text(r, c), want, "{r},{c}");
                }
            }
        }
    }
}
