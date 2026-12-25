//! 열 통계(툴킷 독립, docs/33 G8, 원본 LumiQuery `grid.header.column_stats`): 개수·NULL·고유 값·최소·최대·합·평균,
//! 글 열은 가장 짧은·긴 글. 읽은 행만 센다(서버에 다시 묻지 않는다).

use std::collections::HashSet;

use lumi_data::Value;

use crate::filter::key_text;
use crate::sort::compare_values;

/// 열 하나의 통계.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColumnStats {
    /// 센 행 수(NULL 포함).
    pub rows: usize,
    pub nulls: usize,
    /// 고유 값 수(NULL 빼고).
    pub distinct: usize,
    /// 최솟값·최댓값(값 정렬 순서, NULL 빼고).
    pub min: Option<Value>,
    pub max: Option<Value>,
    /// 숫자 셀 수와 합(평균 = 합 / 숫자 셀 수).
    pub numeric: usize,
    pub sum: f64,
    /// 글 셀 수와 가장 짧은·긴 글(글자 수가 같으면 먼저 나온 것).
    pub texts: usize,
    pub shortest: Option<String>,
    pub longest: Option<String>,
}

impl ColumnStats {
    /// 값 목록에서 센다.
    pub fn of(values: impl IntoIterator<Item = Value>) -> Self {
        let mut st = Self::default();
        let mut seen: HashSet<String> = HashSet::new();
        let mut buf = String::new();
        let (mut short_n, mut long_n) = (usize::MAX, 0usize);
        for v in values {
            st.rows += 1;
            if v.is_null() {
                st.nulls += 1;
                continue;
            }
            let k = key_text(&v, &mut buf);
            if !seen.contains(k) {
                seen.insert(k.to_string());
            }
            match &v {
                Value::Int(i) => {
                    st.numeric += 1;
                    st.sum += *i as f64;
                }
                Value::Float(f) => {
                    st.numeric += 1;
                    st.sum += *f;
                }
                Value::Decimal(d) => {
                    st.numeric += 1;
                    st.sum += d.to_string().parse::<f64>().unwrap_or(0.0);
                }
                Value::Text(s) => {
                    st.texts += 1;
                    let n = s.chars().count();
                    if n < short_n {
                        short_n = n;
                        st.shortest = Some(s.clone());
                    }
                    if n > long_n || st.longest.is_none() {
                        long_n = n;
                        st.longest = Some(s.clone());
                    }
                }
                _ => {}
            }
            if st.min.as_ref().is_none_or(|m| compare_values(&v, m).is_lt()) {
                st.min = Some(v.clone());
            }
            if st.max.as_ref().is_none_or(|m| compare_values(&v, m).is_gt()) {
                st.max = Some(v);
            }
        }
        st.distinct = seen.len();
        st
    }

    /// 평균(숫자 셀이 없으면 `None`).
    pub fn avg(&self) -> Option<f64> {
        (self.numeric > 0).then(|| self.sum / self.numeric as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_numbers_and_texts() {
        let st = ColumnStats::of([Value::Int(3), Value::Null, Value::Int(1), Value::Int(3), Value::Float(2.5)]);
        assert_eq!((st.rows, st.nulls, st.distinct, st.numeric), (5, 1, 3, 4));
        assert_eq!((&st.min, &st.max), (&Some(Value::Int(1)), &Some(Value::Int(3))));
        assert_eq!(st.avg(), Some(9.5 / 4.0));
        let st = ColumnStats::of(["가나다".into(), "a".into(), Value::Null, "abcd".into(), "b".into()]);
        assert_eq!((st.texts, st.shortest.as_deref(), st.longest.as_deref()), (4, Some("a"), Some("abcd")));
        assert_eq!((&st.min, &st.max), (&Some(Value::Text("a".into())), &Some(Value::Text("가나다".into()))));
        assert_eq!(st.avg(), None);
        assert_eq!(ColumnStats::of([]), ColumnStats::default());
    }
}
