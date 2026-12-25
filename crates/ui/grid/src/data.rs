//! 그리드 데이터 원천: 열 정보 + 행(`lumi_data::Value`) + 잘린 셀 집합.

use std::collections::HashMap;
use std::rc::Rc;

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use lumi_data::{ColumnData, ColumnType, Dataset, Value};
use rust_decimal::Decimal;

/// 빌린 셀 값: 글·바이트를 복제하지 않고 읽는다(그리기·선택 합계, docs/88 S5·S10). 나머지 타입은 복사가 싸다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ValueRef<'a> {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Decimal(Decimal),
    Text(&'a str),
    Bytes(&'a [u8]),
    Date(NaiveDate),
    DateTime(NaiveDateTime),
    DateTimeTz(DateTime<Utc>),
}

impl<'a> ValueRef<'a> {
        pub fn of(value: &'a Value) -> Self {
        match value {
            Value::Null => ValueRef::Null,
            Value::Bool(v) => ValueRef::Bool(*v),
            Value::Int(v) => ValueRef::Int(*v),
            Value::Float(v) => ValueRef::Float(*v),
            Value::Decimal(v) => ValueRef::Decimal(*v),
            Value::Text(v) => ValueRef::Text(v),
            Value::Bytes(v) => ValueRef::Bytes(v),
            Value::Date(v) => ValueRef::Date(*v),
            Value::DateTime(v) => ValueRef::DateTime(*v),
            Value::DateTimeTz(v) => ValueRef::DateTimeTz(*v),
        }
    }

    /// 가진 값으로(글·바이트는 복제한다).
    pub fn to_value(self) -> Value {
        match self {
            ValueRef::Null => Value::Null,
            ValueRef::Bool(v) => Value::Bool(v),
            ValueRef::Int(v) => Value::Int(v),
            ValueRef::Float(v) => Value::Float(v),
            ValueRef::Decimal(v) => Value::Decimal(v),
            ValueRef::Text(v) => Value::Text(v.to_string()),
            ValueRef::Bytes(v) => Value::Bytes(v.to_vec()),
            ValueRef::Date(v) => Value::Date(v),
            ValueRef::DateTime(v) => Value::DateTime(v),
            ValueRef::DateTimeTz(v) => Value::DateTimeTz(v),
        }
    }

    /// [`Dataset`] 열의 `row`번 값(범위 밖이면 `None`).
        pub fn in_column(data: &'a ColumnData, row: usize) -> Option<Self> {
        fn cell<T: Copy>(v: &[Option<T>], row: usize, f: impl FnOnce(T) -> ValueRef<'static>) -> Option<ValueRef<'static>> {
            v.get(row).map(|x| x.map_or(ValueRef::Null, f))
        }
        Some(match data {
            ColumnData::Bool(v) => cell(v, row, ValueRef::Bool)?,
            ColumnData::Int(v) => cell(v, row, ValueRef::Int)?,
            ColumnData::Float(v) => cell(v, row, ValueRef::Float)?,
            ColumnData::Decimal(v) => cell(v, row, ValueRef::Decimal)?,
            ColumnData::Text(v) => v.get(row)?.as_deref().map_or(ValueRef::Null, ValueRef::Text),
            ColumnData::Bytes(v) => v.get(row)?.as_deref().map_or(ValueRef::Null, ValueRef::Bytes),
            ColumnData::Date(v) => cell(v, row, ValueRef::Date)?,
            ColumnData::DateTime(v) => cell(v, row, ValueRef::DateTime)?,
            ColumnData::DateTimeTz(v) => cell(v, row, ValueRef::DateTimeTz)?,
        })
    }
}

/// 빌린 값이거나(원천이 빌려 줄 수 있으면) 가진 값(빌릴 수 없는 원천). 정렬·그룹·집계가 셀마다 글을 복제하지 않게
/// 쓴다(docs/88 10.3 Q4).
pub(crate) enum CellVal<'a> {
    Ref(ValueRef<'a>),
    Own(Value),
}

impl CellVal<'_> {
        pub(crate) fn get(&self) -> ValueRef<'_> {
        match self {
            CellVal::Ref(v) => *v,
            CellVal::Own(v) => ValueRef::of(v),
        }
    }

    pub(crate) fn into_value(self) -> Value {
        match self {
            CellVal::Ref(v) => v.to_value(),
            CellVal::Own(v) => v,
        }
    }
}

impl From<Value> for CellVal<'_> {
    fn from(v: Value) -> Self {
        CellVal::Own(v)
    }
}

impl<'a> From<ValueRef<'a>> for CellVal<'a> {
    fn from(v: ValueRef<'a>) -> Self {
        CellVal::Ref(v)
    }
}

/// 셀 글자 정렬 힌트.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Right,
    Center,
}

impl Align {
    /// 열 타입의 기본 정렬: 숫자는 오른쪽, 논리값은 가운데, 나머지는 왼쪽.
    pub fn for_type(t: Option<ColumnType>) -> Self {
        match t {
            Some(ColumnType::Int | ColumnType::Float | ColumnType::Decimal) => Align::Right,
            Some(ColumnType::Bool) => Align::Center,
            _ => Align::Left,
        }
    }
}

/// 열 하나의 표시 정보.
#[derive(Clone, Debug, PartialEq)]
pub struct GridColumn {
    /// 머리글 이름(복사할 때 열 이름으로도 쓴다).
    pub name: String,
    /// 타입 표시(머리글 오른쪽 흐린 글자). 예: `int`, `text`, `varchar(20)`.
    pub type_label: String,
    /// 논리 타입(정렬·복사 리터럴). 모르면 `None`.
    pub column_type: Option<ColumnType>,
    pub align: Align,
    /// 숫자 표시 마스크(Delphi `FormatFloat` 문법, `lumi_numfmt::delphi`). 없으면 기본 서식.
    pub display_format: Option<String>,
    /// 편집할 수 있는 열(그리드가 편집 가능할 때). 기본 `false`: 앱이 테이블 열로 확인한 열만 켠다.
    pub editable: bool,
    /// NULL 을 넣을 수 있다(NOT NULL 이면 `false`). 표시용(제약 검사는 DB 가 한다).
    pub nullable: bool,
    /// 새 행에서 처음 값을 `DEFAULT`로 둔다(DB 기본값·자동 증가가 있는 열).
    pub insert_default: bool,
}

impl GridColumn {
    pub fn new(name: impl Into<String>, column_type: Option<ColumnType>) -> Self {
        Self {
            name: name.into(),
            type_label: column_type.map(|t| t.name().to_string()).unwrap_or_default(),
            column_type,
            align: Align::for_type(column_type),
            display_format: None,
            editable: false,
            nullable: true,
            insert_default: false,
        }
    }

    pub fn type_label(mut self, label: impl Into<String>) -> Self {
        self.type_label = label.into();
        self
    }

    pub fn display_format(mut self, mask: impl Into<String>) -> Self {
        self.display_format = Some(mask.into());
        self
    }
}

/// 그리드가 읽는 데이터. 행·열 번호는 **원천 순서**(정렬 전)다.
pub trait GridSource {
    fn columns(&self) -> &[GridColumn];
    fn row_count(&self) -> usize;
    /// 셀 값. 범위 밖이면 `Null`.
    fn value(&self, row: usize, col: usize) -> Value;
    /// 셀 값을 복제 없이 빌린다(그리기·선택 합계). `None`이면 부르는 쪽이 [`Self::value`]를 쓴다(기본: 빌릴 수 없음).
    /// 값은 `value`와 같아야 한다.
    fn value_ref(&self, _row: usize, _col: usize) -> Option<ValueRef<'_>> {
        None
    }
    /// 길이 제한으로 잘린 셀인가("…" 표시).
    fn is_truncated(&self, _row: usize, _col: usize) -> bool {
        false
    }
    /// 잘린 셀의 원래 크기(바이트). 모르면 `None`(잘리지 않았거나 드라이버가 크기를 주지 않음).
    fn truncated_bytes(&self, _row: usize, _col: usize) -> Option<usize> {
        None
    }
    /// 보이지 않는 뒤쪽 열 수(예: 행 ID `__lumi_rowid`). 화면·복사에는 나오지 않고 편집 제출에만 쓴다.
    fn hidden_count(&self) -> usize {
        0
    }
    /// 숨은 열 값(`i`는 0부터).
    fn hidden_value(&self, _row: usize, _i: usize) -> Value {
        Value::Null
    }
    /// 이 셀을 고칠 수 있는가(열이 편집 가능할 때 셀마다 더 막는다 — 예: 합친 칸에 먹힌 자리). 기본은 모두 된다.
    fn cell_editable(&self, _row: usize, _col: usize) -> bool {
        true
    }
}

/// [`Dataset`] 원천(조회 결과 한 페이지).
#[derive(Clone, Debug, Default)]
pub struct DatasetSource {
    columns: Vec<GridColumn>,
    data: Dataset,
    /// 잘린 셀 → 원래 크기(바이트, 모르면 0).
    truncated: HashMap<(usize, usize), usize>,
    hidden: usize,
}

impl DatasetSource {
    /// 열 정보는 데이터셋의 이름·타입에서 만든다.
    pub fn new(data: Dataset) -> Self {
        let columns = data
            .columns()
            .iter()
            .map(|c| GridColumn::new(c.meta.name.clone(), Some(c.meta.column_type)))
            .collect();
        Self {
            columns,
            data,
            truncated: HashMap::new(),
            hidden: 0,
        }
    }

    /// 데이터셋의 뒤쪽 `n`개 열을 숨긴다(행 ID 등).
    pub fn with_hidden_tail(mut self, n: usize) -> Self {
        let n = n.min(self.columns.len());
        self.hidden = n;
        self.columns.truncate(self.columns.len() - n);
        self
    }

    /// 잘린 셀 (행, 열) 목록(원래 크기 모름).
    pub fn with_truncated(mut self, cells: impl IntoIterator<Item = (usize, usize)>) -> Self {
        self.truncated = cells.into_iter().map(|c| (c, 0)).collect();
        self
    }

    /// 잘린 셀 (행, 열)과 원래 크기(바이트, `lumi_db::TruncatedCell::original_bytes`).
    pub fn with_truncated_sizes(mut self, cells: impl IntoIterator<Item = ((usize, usize), usize)>) -> Self {
        self.truncated = cells.into_iter().collect();
        self
    }

    /// 열 정보를 바꾼다(타입 표시, 마스크). 개수가 다르면 무시한다.
    pub fn with_columns(mut self, columns: Vec<GridColumn>) -> Self {
        if columns.len() == self.columns.len() {
            self.columns = columns;
        }
        self
    }

    pub fn dataset(&self) -> &Dataset {
        &self.data
    }
}

impl GridSource for DatasetSource {
    fn columns(&self) -> &[GridColumn] {
        &self.columns
    }
    fn row_count(&self) -> usize {
        self.data.row_count()
    }
    fn value(&self, row: usize, col: usize) -> Value {
        self.data.value(row, col).unwrap_or_default()
    }
    fn value_ref(&self, row: usize, col: usize) -> Option<ValueRef<'_>> {
        ValueRef::in_column(&self.data.columns().get(col)?.data, row)
    }
    fn is_truncated(&self, row: usize, col: usize) -> bool {
        self.truncated.contains_key(&(row, col))
    }
    fn truncated_bytes(&self, row: usize, col: usize) -> Option<usize> {
        self.truncated.get(&(row, col)).copied().filter(|n| *n > 0)
    }
    fn hidden_count(&self) -> usize {
        self.hidden
    }
    fn hidden_value(&self, row: usize, i: usize) -> Value {
        self.data.value(row, self.columns.len() + i).unwrap_or_default()
    }
}

/// 메모리 원천: 행마다 보이는 값 + 숨은 값. 제출 결과를 반영한 새 원천([`crate::GridModel::apply_submitted`]).
#[derive(Clone, Debug, Default)]
pub struct MemorySource {
    pub columns: Vec<GridColumn>,
    /// 행 값(길이 = 열 수 + 숨은 열 수).
    pub rows: Vec<Vec<Value>>,
    pub hidden: usize,
    /// 잘린 셀 → 원래 크기(바이트, 모르면 0).
    pub truncated: HashMap<(usize, usize), usize>,
}

impl GridSource for MemorySource {
    fn columns(&self) -> &[GridColumn] {
        &self.columns
    }
    fn row_count(&self) -> usize {
        self.rows.len()
    }
    fn value(&self, row: usize, col: usize) -> Value {
        self.rows.get(row).and_then(|r| r.get(col)).cloned().unwrap_or_default()
    }
    fn value_ref(&self, row: usize, col: usize) -> Option<ValueRef<'_>> {
        self.rows.get(row).and_then(|r| r.get(col)).map(ValueRef::of)
    }
    fn is_truncated(&self, row: usize, col: usize) -> bool {
        self.truncated.contains_key(&(row, col))
    }
    fn truncated_bytes(&self, row: usize, col: usize) -> Option<usize> {
        self.truncated.get(&(row, col)).copied().filter(|n| *n > 0)
    }
    fn hidden_count(&self) -> usize {
        self.hidden
    }
    fn hidden_value(&self, row: usize, i: usize) -> Value {
        self.value(row, self.columns.len() + i)
    }
}

/// 행 목록으로 만든 원천(시험, 작은 표).
#[derive(Clone, Debug, Default)]
pub struct RowsSource {
    pub columns: Vec<GridColumn>,
    pub rows: Vec<Vec<Value>>,
}

impl GridSource for RowsSource {
    fn columns(&self) -> &[GridColumn] {
        &self.columns
    }
    fn row_count(&self) -> usize {
        self.rows.len()
    }
    fn value(&self, row: usize, col: usize) -> Value {
        self.rows
            .get(row)
            .and_then(|r| r.get(col))
            .cloned()
            .unwrap_or_default()
    }
    fn value_ref(&self, row: usize, col: usize) -> Option<ValueRef<'_>> {
        self.rows.get(row).and_then(|r| r.get(col)).map(ValueRef::of)
    }
}

/// 열 정보만 바꾼 원천(편집 가능 표시 등, [`crate::GridModel::set_columns`]): 행을 복사하지 않고 원래 원천을 감싼다
/// (docs/88 S1). `values`는 원래 원천 값을 덮어쓰는 셀(다시 읽은 전체 값·충돌 뒤 다시 읽은 행, 열 번호는 숨은 열
/// 포함)이고, 덮어쓴 셀은 잘린 셀이 아니다 — 예전 메모리 사본과 같은 값·잘림을 돌려준다.
pub(crate) struct ColumnsOverride {
    pub(crate) inner: Rc<dyn GridSource>,
    pub(crate) columns: Vec<GridColumn>,
    pub(crate) values: HashMap<(usize, usize), Value>,
}

impl GridSource for ColumnsOverride {
    fn columns(&self) -> &[GridColumn] {
        &self.columns
    }
    fn row_count(&self) -> usize {
        self.inner.row_count()
    }
    fn value(&self, row: usize, col: usize) -> Value {
        match self.values.get(&(row, col)) {
            Some(v) => v.clone(),
            None => self.inner.value(row, col),
        }
    }
    fn value_ref(&self, row: usize, col: usize) -> Option<ValueRef<'_>> {
        match self.values.get(&(row, col)) {
            Some(v) => Some(ValueRef::of(v)),
            None => self.inner.value_ref(row, col),
        }
    }
    fn is_truncated(&self, row: usize, col: usize) -> bool {
        !self.values.contains_key(&(row, col)) && self.inner.is_truncated(row, col)
    }
    fn truncated_bytes(&self, row: usize, col: usize) -> Option<usize> {
        if self.values.contains_key(&(row, col)) { None } else { self.inner.truncated_bytes(row, col) }
    }
    fn hidden_count(&self) -> usize {
        self.inner.hidden_count()
    }
    fn hidden_value(&self, row: usize, i: usize) -> Value {
        match self.values.get(&(row, self.columns.len() + i)) {
            Some(v) => v.clone(),
            None => self.inner.hidden_value(row, i),
        }
    }
    fn cell_editable(&self, row: usize, col: usize) -> bool {
        self.inner.cell_editable(row, col)
    }
}
