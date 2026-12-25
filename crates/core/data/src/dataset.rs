use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use rust_decimal::Decimal;

use crate::{ColumnType, Value};

/// 열 정보.
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnMeta {
    pub name: String,
    pub column_type: ColumnType,
}

/// 한 열의 값들. 타입별 벡터로 둬서 정렬, 필터, 합계를 열 단위로 처리한다. `None`이 NULL이다.
#[derive(Debug, Clone, PartialEq)]
pub enum ColumnData {
    Bool(Vec<Option<bool>>),
    Int(Vec<Option<i64>>),
    Float(Vec<Option<f64>>),
    Decimal(Vec<Option<Decimal>>),
    Text(Vec<Option<String>>),
    Bytes(Vec<Option<Vec<u8>>>),
    Date(Vec<Option<NaiveDate>>),
    DateTime(Vec<Option<NaiveDateTime>>),
    DateTimeTz(Vec<Option<DateTime<Utc>>>),
}

impl ColumnData {
    pub fn new(column_type: ColumnType, capacity: usize) -> Self {
        match column_type {
            ColumnType::Bool => ColumnData::Bool(Vec::with_capacity(capacity)),
            ColumnType::Int => ColumnData::Int(Vec::with_capacity(capacity)),
            ColumnType::Float => ColumnData::Float(Vec::with_capacity(capacity)),
            ColumnType::Decimal => ColumnData::Decimal(Vec::with_capacity(capacity)),
            ColumnType::Text => ColumnData::Text(Vec::with_capacity(capacity)),
            ColumnType::Bytes => ColumnData::Bytes(Vec::with_capacity(capacity)),
            ColumnType::Date => ColumnData::Date(Vec::with_capacity(capacity)),
            ColumnType::DateTime => ColumnData::DateTime(Vec::with_capacity(capacity)),
            ColumnType::DateTimeTz => ColumnData::DateTimeTz(Vec::with_capacity(capacity)),
        }
    }

    pub fn len(&self) -> usize {
        match self {
            ColumnData::Bool(v) => v.len(),
            ColumnData::Int(v) => v.len(),
            ColumnData::Float(v) => v.len(),
            ColumnData::Decimal(v) => v.len(),
            ColumnData::Text(v) => v.len(),
            ColumnData::Bytes(v) => v.len(),
            ColumnData::Date(v) => v.len(),
            ColumnData::DateTime(v) => v.len(),
            ColumnData::DateTimeTz(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn column_type(&self) -> ColumnType {
        match self {
            ColumnData::Bool(_) => ColumnType::Bool,
            ColumnData::Int(_) => ColumnType::Int,
            ColumnData::Float(_) => ColumnType::Float,
            ColumnData::Decimal(_) => ColumnType::Decimal,
            ColumnData::Text(_) => ColumnType::Text,
            ColumnData::Bytes(_) => ColumnType::Bytes,
            ColumnData::Date(_) => ColumnType::Date,
            ColumnData::DateTime(_) => ColumnType::DateTime,
            ColumnData::DateTimeTz(_) => ColumnType::DateTimeTz,
        }
    }

    /// 이 열에 `value`를 넣을 수 있는가 (`push`와 같은 규칙).
    pub fn accepts(&self, value: &Value) -> bool {
        match value.column_type() {
            None => true,
            Some(t) => {
                let own = self.column_type();
                t == own || (t == ColumnType::Int && matches!(own, ColumnType::Decimal | ColumnType::Float))
            }
        }
    }

    /// 값을 하나 덧붙인다. 타입이 열과 다르면 값을 돌려준다(Err).
    /// `Int`는 `Decimal`, `Float` 열에 넣을 수 있다.
    pub fn push(&mut self, value: Value) -> Result<(), Value> {
        match (self, value) {
            (ColumnData::Bool(v), Value::Null) => v.push(None),
            (ColumnData::Int(v), Value::Null) => v.push(None),
            (ColumnData::Float(v), Value::Null) => v.push(None),
            (ColumnData::Decimal(v), Value::Null) => v.push(None),
            (ColumnData::Text(v), Value::Null) => v.push(None),
            (ColumnData::Bytes(v), Value::Null) => v.push(None),
            (ColumnData::Date(v), Value::Null) => v.push(None),
            (ColumnData::DateTime(v), Value::Null) => v.push(None),
            (ColumnData::DateTimeTz(v), Value::Null) => v.push(None),
            (ColumnData::Bool(v), Value::Bool(x)) => v.push(Some(x)),
            (ColumnData::Int(v), Value::Int(x)) => v.push(Some(x)),
            (ColumnData::Float(v), Value::Float(x)) => v.push(Some(x)),
            (ColumnData::Float(v), Value::Int(x)) => v.push(Some(x as f64)),
            (ColumnData::Decimal(v), Value::Decimal(x)) => v.push(Some(x)),
            (ColumnData::Decimal(v), Value::Int(x)) => v.push(Some(Decimal::from(x))),
            (ColumnData::Text(v), Value::Text(x)) => v.push(Some(x)),
            (ColumnData::Bytes(v), Value::Bytes(x)) => v.push(Some(x)),
            (ColumnData::Date(v), Value::Date(x)) => v.push(Some(x)),
            (ColumnData::DateTime(v), Value::DateTime(x)) => v.push(Some(x)),
            (ColumnData::DateTimeTz(v), Value::DateTimeTz(x)) => v.push(Some(x)),
            (_, other) => return Err(other),
        }
        Ok(())
    }

    /// `row`의 값을 바꾼다. 타입이 맞지 않거나 범위를 벗어나면 값을 돌려준다(Err). 규칙은 [`push`](Self::push)와 같다.
    pub fn set(&mut self, row: usize, value: Value) -> Result<(), Value> {
        if row >= self.len() || !self.accepts(&value) {
            return Err(value);
        }
        // 맨 끝에 넣고 제자리로 옮긴다(타입별 분기를 push 하나로 끝내기 위해)
        self.push(value)?;
        macro_rules! mv {
            ($v:expr) => {{
                let last = $v.pop().unwrap();
                $v[row] = last;
            }};
        }
        match self {
            ColumnData::Bool(v) => mv!(v),
            ColumnData::Int(v) => mv!(v),
            ColumnData::Float(v) => mv!(v),
            ColumnData::Decimal(v) => mv!(v),
            ColumnData::Text(v) => mv!(v),
            ColumnData::Bytes(v) => mv!(v),
            ColumnData::Date(v) => mv!(v),
            ColumnData::DateTime(v) => mv!(v),
            ColumnData::DateTimeTz(v) => mv!(v),
        }
        Ok(())
    }

    /// `row`의 값. 범위를 벗어나면 `None`.
    pub fn get(&self, row: usize) -> Option<Value> {
        fn cell<T: Clone + Into<Value>>(v: &[Option<T>], row: usize) -> Option<Value> {
            v.get(row).map(|x| x.clone().map_or(Value::Null, Into::into))
        }
        match self {
            ColumnData::Bool(v) => cell(v, row),
            ColumnData::Int(v) => cell(v, row),
            ColumnData::Float(v) => cell(v, row),
            ColumnData::Decimal(v) => cell(v, row),
            ColumnData::Text(v) => cell(v, row),
            ColumnData::Bytes(v) => cell(v, row),
            ColumnData::Date(v) => cell(v, row),
            ColumnData::DateTime(v) => cell(v, row),
            ColumnData::DateTimeTz(v) => cell(v, row),
        }
    }
}

/// 열 하나 = 정보 + 값.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub meta: ColumnMeta,
    pub data: ColumnData,
}

/// 조회 결과. 열 지향이다.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dataset {
    columns: Vec<Column>,
    rows: usize,
}

impl Dataset {
    pub fn columns(&self) -> &[Column] {
        &self.columns
    }

    pub fn column_count(&self) -> usize {
        self.columns.len()
    }

    pub fn row_count(&self) -> usize {
        self.rows
    }

    /// 이름으로 열 번호를 찾는다(대소문자 무시).
    pub fn column_index(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|c| c.meta.name.eq_ignore_ascii_case(name))
    }

    pub fn column(&self, name: &str) -> Option<&Column> {
        self.column_index(name).map(|i| &self.columns[i])
    }

    /// 셀 값. 행이나 열이 범위를 벗어나면 `None`.
    pub fn value(&self, row: usize, col: usize) -> Option<Value> {
        self.columns.get(col)?.data.get(row)
    }

    /// 열들을 꺼낸다(편집 가능한 저장소로 옮길 때).
    pub fn into_columns(self) -> (Vec<Column>, usize) {
        (self.columns, self.rows)
    }

    /// 한 행을 `Value` 목록으로. 행 단위로 다뤄야 할 때(Delta 생성, 화면 바인딩)만 쓴다.
    pub fn row(&self, row: usize) -> Option<Vec<Value>> {
        (row < self.rows).then(|| self.columns.iter().map(|c| c.data.get(row).unwrap_or_default()).collect())
    }
}

/// 드라이버가 행 단위로 받은 결과를 열 지향 [`Dataset`]으로 쌓는다.
#[derive(Debug)]
pub struct DatasetBuilder {
    columns: Vec<Column>,
    rows: usize,
}

impl DatasetBuilder {
    pub fn new(metas: Vec<ColumnMeta>, capacity: usize) -> Self {
        let columns = metas
            .into_iter()
            .map(|meta| Column { data: ColumnData::new(meta.column_type, capacity), meta })
            .collect();
        Self { columns, rows: 0 }
    }

    pub fn column_types(&self) -> impl Iterator<Item = ColumnType> + '_ {
        self.columns.iter().map(|c| c.meta.column_type)
    }

    /// 한 행을 덧붙인다. 값 개수가 열 개수와 다르거나 타입이 맞지 않으면 오류 문자열을 돌려준다.
    pub fn push_row(&mut self, values: Vec<Value>) -> Result<(), String> {
        if values.len() != self.columns.len() {
            return Err(format!("값 {}개, 열 {}개", values.len(), self.columns.len()));
        }
        // 먼저 전부 검사한다. 중간에 실패하면 앞 열에만 값이 들어가 열 길이가 어긋나기 때문이다.
        if let Some((col, value)) = self.columns.iter().zip(&values).find(|(c, v)| !c.data.accepts(v)) {
            return Err(format!("열 '{}'({}) 에 {:?} 값을 넣을 수 없다", col.meta.name, col.meta.column_type, value.column_type()));
        }
        for (col, value) in self.columns.iter_mut().zip(values) {
            col.data.push(value).expect("accepts 로 검사했다");
        }
        self.rows += 1;
        Ok(())
    }

    pub fn finish(self) -> Dataset {
        Dataset { columns: self.columns, rows: self.rows }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(name: &str, t: ColumnType) -> ColumnMeta {
        ColumnMeta { name: name.into(), column_type: t }
    }

    #[test]
    fn builds_columnar_dataset_and_reads_back_rows() {
        let mut b = DatasetBuilder::new(vec![meta("id", ColumnType::Int), meta("name", ColumnType::Text), meta("amount", ColumnType::Decimal)], 2);
        b.push_row(vec![1.into(), "가나상사".into(), Decimal::new(123_456, 2).into()]).unwrap();
        b.push_row(vec![2.into(), Value::Null, 7.into()]).unwrap(); // Int → Decimal 열 허용
        let ds = b.finish();

        assert_eq!(ds.row_count(), 2);
        assert_eq!(ds.column_index("NAME"), Some(1));
        assert_eq!(ds.value(0, 1), Some(Value::Text("가나상사".into())));
        assert_eq!(ds.value(1, 1), Some(Value::Null));
        assert_eq!(ds.value(1, 2), Some(Value::Decimal(Decimal::from(7))));
        assert_eq!(ds.row(0).unwrap()[2], Value::Decimal(Decimal::new(123_456, 2)));
        assert!(matches!(&ds.columns()[0].data, ColumnData::Int(v) if v == &vec![Some(1), Some(2)]));
        assert_eq!(ds.value(5, 0), None);
    }

    #[test]
    fn set_replaces_in_place_with_push_rules() {
        let mut c = ColumnData::new(ColumnType::Decimal, 2);
        c.push(Value::Int(1)).unwrap();
        c.push(Value::Null).unwrap();
        c.set(1, Value::Int(5)).unwrap();
        c.set(0, Value::Null).unwrap();
        assert_eq!((c.get(0), c.get(1), c.len()), (Some(Value::Null), Some(Value::Decimal(Decimal::from(5))), 2));
        assert!(c.set(2, Value::Int(1)).is_err());
        assert!(c.set(0, Value::Text("x".into())).is_err());
    }

    #[test]
    fn rejects_wrong_type_and_wrong_width() {
        let mut b = DatasetBuilder::new(vec![meta("id", ColumnType::Int)], 1);
        assert!(b.push_row(vec!["x".into()]).unwrap_err().contains("'id'"));
        assert!(b.push_row(vec![1.into(), 2.into()]).is_err());
    }

    #[test]
    fn failed_row_leaves_columns_aligned() {
        let mut b = DatasetBuilder::new(vec![meta("id", ColumnType::Int), meta("name", ColumnType::Text)], 1);
        assert!(b.push_row(vec![1.into(), 2.into()]).is_err()); // 둘째 열에서 실패
        b.push_row(vec![3.into(), "ok".into()]).unwrap();
        let ds = b.finish();
        assert_eq!(ds.row_count(), 1);
        assert!(ds.columns().iter().all(|c| c.data.len() == 1));
        assert_eq!(ds.value(0, 0), Some(Value::Int(3)));
    }
}
