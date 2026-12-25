//! 지금 읽어 온 행(페이지)만 정렬한다(클라이언트 정렬). 원천은 그대로 두고 화면 순서 → 원천 행 번호 표를 만든다.

use std::cmp::Ordering;

use lumi_data::Value;

use crate::data::{CellVal, GridSource, ValueRef};

/// 정렬 방향.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortDir {
    Asc,
    Desc,
}

/// 정렬 상태(열 하나).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SortState {
    pub column: usize,
    pub dir: SortDir,
}

/// 정렬을 누가 하는가.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SortMode {
    /// 그리드가 읽어 온 행만 정렬한다(기본).
    #[default]
    LoadedRows,
    /// 그리드는 표시만 바꾸고 이벤트로 알린다. 앱이 `ORDER BY`로 다시 조회한다.
    Delegate,
}

/// 머리글 정렬 표시를 누를 때마다: 없음 → 오름차순 → 내림차순 → 없음. 다른 열이면 오름차순부터.
pub fn next_sort(current: Option<SortState>, column: usize) -> Option<SortState> {
    match current {
        Some(SortState { column: c, dir: SortDir::Asc }) if c == column => Some(SortState {
            column,
            dir: SortDir::Desc,
        }),
        Some(SortState { column: c, dir: SortDir::Desc }) if c == column => None,
        _ => Some(SortState {
            column,
            dir: SortDir::Asc,
        }),
    }
}

/// 값 비교: NULL이 가장 작다. 숫자끼리는 값으로, 다른 타입끼리는 타입 순서로.
pub fn compare_values(a: &Value, b: &Value) -> Ordering {
    compare_refs(ValueRef::of(a), ValueRef::of(b))
}

/// 고정 소수 → `f64`. 예전 `d.to_string().parse()`와 같은 값(같은 10진 글을 표준 파서로 읽는다)이지만 힙을 쓰지 않는다
/// (혼합 Decimal/Float 정렬·합계가 셀마다 글을 할당하던 것, docs/88 10.3 Q4).
pub(crate) fn decimal_f64(d: &rust_decimal::Decimal) -> Option<f64> {
    use std::fmt::Write as _;
    struct Buf {
        b: [u8; 64],
        n: usize,
    }
    impl std::fmt::Write for Buf {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            let end = self.n + s.len();
            if end > self.b.len() {
                return Err(std::fmt::Error);
            }
            self.b[self.n..end].copy_from_slice(s.as_bytes());
            self.n = end;
            Ok(())
        }
    }
    let mut buf = Buf { b: [0; 64], n: 0 };
    if write!(buf, "{d}").is_err() {
        return d.to_string().parse().ok();
    }
    std::str::from_utf8(&buf.b[..buf.n]).ok()?.parse().ok()
}

/// 빌린 값 비교([`compare_values`]와 같은 규칙).
pub fn compare_refs(a: ValueRef<'_>, b: ValueRef<'_>) -> Ordering {
    use ValueRef::*;
    fn num(v: &ValueRef<'_>) -> Option<f64> {
        match v {
            Int(i) => Some(*i as f64),
            Float(f) => Some(*f),
            Decimal(d) => decimal_f64(d),
            _ => None,
        }
    }
    fn rank(v: &ValueRef<'_>) -> u8 {
        match v {
            Null => 0,
            Bool(_) => 1,
            Int(_) | Float(_) | Decimal(_) => 2,
            Date(_) | DateTime(_) | DateTimeTz(_) => 3,
            Text(_) => 4,
            Bytes(_) => 5,
        }
    }
    match (&a, &b) {
        (Null, Null) => Ordering::Equal,
        (Int(x), Int(y)) => x.cmp(y),
        (Decimal(x), Decimal(y)) => x.cmp(y),
        (Bool(x), Bool(y)) => x.cmp(y),
        (Text(x), Text(y)) => x.cmp(y),
        (Bytes(x), Bytes(y)) => x.cmp(y),
        (Date(x), Date(y)) => x.cmp(y),
        (DateTime(x), DateTime(y)) => x.cmp(y),
        (DateTimeTz(x), DateTimeTz(y)) => x.cmp(y),
        (Date(x), DateTime(y)) => x.and_hms_opt(0, 0, 0).map_or(Ordering::Equal, |x| x.cmp(y)),
        (DateTime(x), Date(y)) => y.and_hms_opt(0, 0, 0).map_or(Ordering::Equal, |y| x.cmp(&y)),
        _ => match (num(&a), num(&b)) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            _ => rank(&a).cmp(&rank(&b)),
        },
    }
}

/// 화면 순서 → 원천 행 번호. 같은 값은 원래 순서를 지킨다(안정 정렬).
pub fn sorted_order(source: &dyn GridSource, sort: Option<SortState>) -> Vec<usize> {
    sort_rows(source, (0..source.row_count()).collect(), sort)
}

/// 원천 행 목록(`rows`, 필터를 통과한 행)을 정렬한다. 같은 값은 목록 순서를 지킨다(안정 정렬).
pub fn sort_rows(source: &dyn GridSource, rows: Vec<usize>, sort: Option<SortState>) -> Vec<usize> {
    let Some(sort) = sort.filter(|s| s.column < source.columns().len()) else {
        return rows;
    };
    // 빌릴 수 있으면 빌린다(글 열 정렬이 셀마다 글을 복제하지 않게, docs/88 10.3 Q4)
    let mut keyed: Vec<(usize, CellVal<'_>)> = rows
        .into_iter()
        .map(|r| {
            let v = match source.value_ref(r, sort.column) {
                Some(v) => CellVal::Ref(v),
                None => CellVal::Own(source.value(r, sort.column)),
            };
            (r, v)
        })
        .collect();
    keyed.sort_by(|(_, a), (_, b)| {
        let o = compare_refs(a.get(), b.get());
        match sort.dir {
            SortDir::Asc => o,
            SortDir::Desc => o.reverse(),
        }
    });
    keyed.into_iter().map(|(r, _)| r).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{GridColumn, RowsSource};
    use lumi_data::ColumnType;

    fn src(vals: Vec<Value>) -> RowsSource {
        RowsSource {
            columns: vec![GridColumn::new("v", Some(ColumnType::Int))],
            rows: vals.into_iter().map(|v| vec![v]).collect(),
        }
    }

    #[test]
    fn cycle() {
        let s = next_sort(None, 2);
        assert_eq!(s, Some(SortState { column: 2, dir: SortDir::Asc }));
        let s = next_sort(s, 2);
        assert_eq!(s, Some(SortState { column: 2, dir: SortDir::Desc }));
        assert_eq!(next_sort(s, 2), None);
        assert_eq!(next_sort(s, 1), Some(SortState { column: 1, dir: SortDir::Asc }));
    }

    #[test]
    fn nulls_first_stable_and_desc() {
        let s = src(vec![Value::Int(3), Value::Null, Value::Int(1), Value::Int(3), Value::Float(2.5)]);
        let asc = sorted_order(&s, Some(SortState { column: 0, dir: SortDir::Asc }));
        assert_eq!(asc, vec![1, 2, 4, 0, 3]);
        let desc = sorted_order(&s, Some(SortState { column: 0, dir: SortDir::Desc }));
        assert_eq!(desc, vec![0, 3, 4, 2, 1]);
        assert_eq!(sorted_order(&s, None), vec![0, 1, 2, 3, 4]);
    }

    /// docs/88 10.3 Q4: 힙 없는 Decimal → f64 는 예전 `to_string().parse()`와 비트까지 같다.
    #[test]
    fn decimal_f64_matches_string_parse() {
        for s in ["0", "-0.5", "2.675", "0.1", "123456789.123456789", "-79228162514264337593543950335", "0.0000000000000000000000000001", "1e-5", "100.00"] {
            let d: rust_decimal::Decimal = match s.parse() {
                Ok(d) => d,
                Err(_) => rust_decimal::Decimal::from_scientific(s).unwrap(),
            };
            let old: f64 = d.to_string().parse().unwrap();
            assert_eq!(decimal_f64(&d).map(f64::to_bits), Some(old.to_bits()), "{s}");
        }
    }

    /// 혼합 Decimal/Float 정렬과 빌린 값 비교가 가진 값 비교와 같다.
    #[test]
    fn compare_refs_matches_values_and_sorts_mixed_numbers() {
        let d = |s: &str| Value::Decimal(s.parse().unwrap());
        let vals = vec![d("2.5"), Value::Float(2.4), Value::Int(3), d("-1.25"), Value::Null, Value::Text("a".into()), Value::Float(2.5)];
        for a in &vals {
            for b in &vals {
                assert_eq!(compare_refs(ValueRef::of(a), ValueRef::of(b)), compare_values(a, b), "{a:?} {b:?}");
            }
        }
        let s = src(vals);
        let asc = sorted_order(&s, Some(SortState { column: 0, dir: SortDir::Asc }));
        assert_eq!(asc, vec![4, 3, 1, 0, 6, 2, 5], "NULL, -1.25, 2.4, 2.5(Decimal), 2.5(Float, 안정), 3, 글");
    }

    #[test]
    fn mixed_types_order_by_rank() {
        assert_eq!(compare_values(&Value::Text("a".into()), &Value::Int(1)), Ordering::Greater);
        assert_eq!(compare_values(&Value::Null, &Value::Bool(false)), Ordering::Less);
        assert_eq!(compare_values(&Value::Text("가".into()), &Value::Text("나".into())), Ordering::Less);
    }
}
