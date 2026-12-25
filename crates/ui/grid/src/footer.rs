//! 푸터(합계 줄) 열별 집계(툴킷 독립, docs/33 G7 확장).
//!
//! - 열마다 푸터 종류를 따로 고른다: 없음·개수·합계·평균·최솟값·최댓값·고유 값 개수. 고르지 않은 열은 열 타입 기본값
//!   (숫자 열 = 합계, 그 밖 = 개수).
//! - 합계·평균은 숫자 열만, 최솟값·최댓값은 바이너리 열을 뺀 모든 열(값 정렬 순서로 비교 — 날짜·글도 원본 값), 개수·고유 값 개수는 모든 열.
//! - 계산은 보이는 행(거르기 통과, 접힌 그룹 안 포함, 지운 행 빼고)을 한 번 훑는다. 고유 값 개수는 그 종류를 고른 열에서만
//!   해시 집합으로 센다(비싸다) — [`FOOTER_DISTINCT_MAX`]개를 넘으면 더 세지 않고 "…"로 알린다.
//! - 개수는 NULL 이 아닌 셀 수(SQL `COUNT(열)`), 보이는 행 수는 행 번호 칸에 따로 보인다.

use std::collections::HashSet;

use lumi_data::Value;

use crate::model::ColumnTotal;

/// 고유 값 개수를 셀 최대 개수(열마다). 넘으면 더 세지 않고 부분 결과로 알린다.
pub const FOOTER_DISTINCT_MAX: usize = 1_000_000;

/// 푸터 칸 하나에 보일 집계.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FooterAgg {
    /// 아무것도 보이지 않는다.
    None,
    /// NULL 이 아닌 셀 수.
    #[default]
    Count,
    Sum,
    Avg,
    Min,
    Max,
    /// 고유 값 개수(NULL 빼고).
    Distinct,
}

impl FooterAgg {
    pub const ALL: [FooterAgg; 7] = [Self::None, Self::Count, Self::Sum, Self::Avg, Self::Min, Self::Max, Self::Distinct];

    /// 열 타입 기본값: 숫자 열 = 합계, 그 밖 = 개수.
    pub fn default_for(numeric: bool) -> Self {
        if numeric { Self::Sum } else { Self::Count }
    }

    /// 이 열에서 고를 수 있는가(`numeric` = 숫자 열, `binary` = 바이너리 열).
    pub fn allowed(self, numeric: bool, binary: bool) -> bool {
        match self {
            Self::Sum | Self::Avg => numeric,
            Self::Min | Self::Max => !binary,
            Self::None | Self::Count | Self::Distinct => true,
        }
    }

    /// 좁은 칸의 짧은 표시.
    pub fn symbol(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Count => "n",
            Self::Sum => "Σ",
            Self::Avg => "x̄",
            Self::Min => "↓",
            Self::Max => "↑",
            Self::Distinct => "#",
        }
    }

    /// 앱이 이름을 걸지 않았을 때의 이름(영어).
    pub fn default_label(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Count => "Count",
            Self::Sum => "Sum",
            Self::Avg => "Avg",
            Self::Min => "Min",
            Self::Max => "Max",
            Self::Distinct => "Distinct",
        }
    }

    /// 설정·기억용 이름.
    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Count => "count",
            Self::Sum => "sum",
            Self::Avg => "avg",
            Self::Min => "min",
            Self::Max => "max",
            Self::Distinct => "distinct",
        }
    }
}

/// 푸터 칸 하나의 재료.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FooterCell {
    /// 개수·숫자 합·숫자 최소/최대(그룹 집계와 같은 재료).
    pub total: ColumnTotal,
    /// 최솟값·최댓값(원본 값, 값 정렬 순서, NULL 빼고). 최솟값·최댓값을 고른 열만 잰다.
    pub min: Option<Value>,
    pub max: Option<Value>,
    /// 고유 값 개수(고른 열만).
    pub distinct: Option<usize>,
    /// 고유 값이 [`FOOTER_DISTINCT_MAX`]를 넘어 더 세지 않았다.
    pub distinct_partial: bool,
}

/// 푸터 전체 재료(뷰가 모델이 바뀔 때만 한 번 계산해 둔다).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FooterData {
    pub cells: Vec<FooterCell>,
    /// 보이는 데이터 행 수(거르기 통과, 지운 행 빼고).
    pub shown: usize,
    /// 읽은 데이터 행 수(거르기 무시, 지운 행 빼고).
    pub loaded: usize,
    /// 거르기가 걸려 있다(행 번호 칸에 `보이는/읽은`).
    pub filtered: bool,
    /// 셀 수 상한([`crate::TOTALS_MAX_CELLS`])을 넘어 앞쪽만 셌다.
    pub complete: bool,
}

/// 한 번 훑기의 열별 일꾼.
pub(crate) struct FooterAcc {
    minmax: Vec<bool>,
    sets: Vec<Option<HashSet<String>>>,
    buf: String,
    pub cells: Vec<FooterCell>,
}

impl FooterAcc {
    pub(crate) fn new(aggs: &[FooterAgg]) -> Self {
        Self {
            minmax: aggs.iter().map(|a| matches!(a, FooterAgg::Min | FooterAgg::Max)).collect(),
            sets: aggs.iter().map(|a| (*a == FooterAgg::Distinct).then(HashSet::new)).collect(),
            buf: String::new(),
            cells: vec![FooterCell::default(); aggs.len()],
        }
    }

    #[cfg(test)]
    pub(crate) fn add(&mut self, col: usize, v: Value) {
        self.add_ref(col, crate::data::ValueRef::of(&v));
    }

    /// 빌린 값으로 더한다(셀 값을 복제하지 않는다 — 새 최솟값·최댓값과 새 고유 값만 가진다, docs/88 10.3 Q4).
    pub(crate) fn add_ref(&mut self, col: usize, v: crate::data::ValueRef<'_>) {
        use crate::data::ValueRef;
        let cell = &mut self.cells[col];
        crate::group::add_total_ref(&mut cell.total, v);
        if matches!(v, ValueRef::Null) {
            return;
        }
        if let Some(set) = &mut self.sets[col] {
            let k = crate::filter::key_text_ref(v, &mut self.buf);
            if !set.contains(k) {
                if set.len() < FOOTER_DISTINCT_MAX {
                    set.insert(k.to_string());
                } else {
                    cell.distinct_partial = true;
                }
            }
        }
        if self.minmax[col] {
            if cell.min.as_ref().is_none_or(|m| crate::sort::compare_refs(v, ValueRef::of(m)).is_lt()) {
                cell.min = Some(v.to_value());
            }
            if cell.max.as_ref().is_none_or(|m| crate::sort::compare_refs(v, ValueRef::of(m)).is_gt()) {
                cell.max = Some(v.to_value());
            }
        }
    }

    pub(crate) fn finish(mut self) -> Vec<FooterCell> {
        for (cell, set) in self.cells.iter_mut().zip(self.sets) {
            cell.distinct = set.map(|s| s.len());
        }
        self.cells
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(aggs: &[FooterAgg], rows: &[Vec<Value>]) -> Vec<FooterCell> {
        let mut acc = FooterAcc::new(aggs);
        for r in rows {
            for (c, v) in r.iter().enumerate() {
                acc.add(c, v.clone());
            }
        }
        acc.finish()
    }

    #[test]
    fn aggregates_numbers_dates_texts_and_nulls() {
        use FooterAgg::{Count, Distinct, Max, Min, Sum};
        let d = |s: &str| Value::Date(chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap());
        let rows = vec![
            vec![Value::Int(3), d("2026-03-01"), "나".into(), Value::Int(i64::MAX / 2)],
            vec![Value::Null, d("2025-12-31"), "가".into(), Value::Int(i64::MAX / 2)],
            vec![Value::Int(-1), Value::Null, "나".into(), Value::Null],
        ];
        let c = run(&[Sum, Count, Count, Count], &rows);
        assert_eq!((c[0].total.count, c[0].total.numeric, c[0].total.sum), (2, 2, 2.0), "NULL 은 세지 않는다");
        assert_eq!((c[1].min.clone(), c[2].distinct), (None, None), "고르지 않은 열은 최솟값·고유 값을 재지 않는다");
        let c = run(&[Count, Min, Distinct, Max], &rows);
        assert_eq!(c[0].total.count, 2);
        assert_eq!(c[1].min, Some(d("2025-12-31")), "날짜 최솟값은 원본 값 비교");
        assert_eq!(c[1].max, Some(d("2026-03-01")));
        assert_eq!(c[2].distinct, Some(2), "고유 값(NULL 빼고)");
        assert_eq!(c[3].max, Some(Value::Int(i64::MAX / 2)), "큰 수는 원본 값 그대로");
        assert_eq!(c[0].distinct, None, "고르지 않은 열은 고유 값을 세지 않는다");
        assert!(run(&[Distinct], &[]).first().is_some_and(|c| c.distinct == Some(0) && c.total.count == 0), "빈 행");
    }

    #[test]
    fn allowed_and_defaults() {
        use FooterAgg::{Avg, Count, Distinct, Max, Min, Sum};
        assert_eq!(FooterAgg::default_for(true), Sum);
        assert_eq!(FooterAgg::default_for(false), Count);
        assert!(!Sum.allowed(false, false) && !Avg.allowed(false, false));
        assert!(Min.allowed(false, false) && !Min.allowed(false, true), "바이너리 열은 최솟값 없음");
        assert!(FooterAgg::ALL.iter().all(|a| !matches!(a, Sum | Avg | Min | Max) || a.allowed(true, false)));
        assert!(Distinct.allowed(false, true) && Count.allowed(false, true));
    }
}
