//! 열로 그룹화(툴킷 독립, docs/33 G3, 원본 LumiQuery `grid.header.group_by`).
//!
//! - 그룹은 **읽은 행**(필터를 통과한 행)으로 만든다. 서버에 다시 묻지 않는다.
//! - 그룹 열이 여럿이면 차례로 안쪽 그룹이 된다. 그룹 순서는 그 열의 값 순서(머리글 정렬이 그 열이면 그 방향,
//!   아니면 오름차순, NULL 이 맨 앞), 그룹 안 행 순서는 지금 정렬을 지킨다(안정 정렬).
//! - 화면 순서(`GridModel::order`)에는 원천 행 번호 사이에 그룹 머리 줄이 [`GROUP_ROW`] 표시로 들어간다.
//!   접힌 그룹의 행·안쪽 그룹은 화면 순서에 넣지 않는다(가상화는 그대로 — 그리는 쪽은 보이는 줄만 본다).
//! - 접힘 상태는 그룹 경로(바깥 → 안쪽 값의 열쇠 글)로 기억한다. "모두 접기/펼치기"는 기본값을 바꾸고 예외를 비운다.
//!   같은 열 구성의 다음 페이지에도 그룹·접힘을 이어 간다.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use lumi_data::Value;

use crate::filter::key_text;
use crate::model::ColumnTotal;
use crate::data::{CellVal, ValueRef};
use crate::sort::{SortDir, compare_refs, compare_values};

/// 화면 순서에서 그룹 머리 줄을 나타내는 표시 비트(`GROUP_ROW | 그룹 번호`). 원천 행 번호는 이보다 작다.
pub(crate) const GROUP_ROW: usize = 1 << (usize::BITS - 1);

/// 그룹 머리 줄 하나.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupRow {
    /// 0 = 가장 바깥.
    pub depth: usize,
    /// 그룹 열.
    pub column: usize,
    /// 그룹 값(표시).
    pub value: Value,
    /// 이 그룹의 데이터 행 수(안쪽 그룹 포함, 접혀 있어도 센다).
    pub count: usize,
    pub collapsed: bool,
    /// 그룹 집계 재료(열마다, 지운 행 빼고: 개수·합·최소·최대). 그룹 집계가 꺼져 있으면 비어 있다.
    /// 무엇을 보일지는 [`GroupState::aggregate`]([`GroupAggregate`])가 정한다.
    pub sums: Vec<ColumnTotal>,
    /// 바깥 → 이 그룹까지 값의 열쇠(접힘 기억).
    pub path: Vec<String>,
    /// 트리 연결선(그리기): 같은 부모 아래 마지막 형제인가(`└`, 아니면 `├`). 깊이 0 은 늘 의미 없음.
    pub last: bool,
    /// 트리 연결선: 비트 `a`(1 ≤ a < depth)가 켜져 있으면 깊이 `a` 조상에게 다음 형제가 있어 그 세로선(`│`)이 이 줄을 지난다.
    pub through: u64,
}

/// 그룹 머리 줄 트리 연결선 재료(앞 순서로 늘어선 그룹의 깊이 목록 → 줄마다 (마지막 형제, 지나가는 조상 세로선 비트)).
///
/// 그룹 목록은 화면에 보이는 머리 줄만 앞 순서(바깥 → 안쪽)로 담고 있다(접힌 그룹의 안쪽은 없다).
/// 뒤에서부터 훑으며 "이 깊이에 뒤 형제가 있는가"를 기억한다: 더 얕은 그룹을 만나면 더 깊은 기억은 다른 부모 몫이라 지운다.
/// 깊이 64 이상은 비트를 두지 않는다(그룹 열 수가 그만큼일 일은 없다).
pub fn tree_links(depths: &[usize]) -> Vec<(bool, u64)> {
    let mut out = vec![(true, 0u64); depths.len()];
    // has_next 비트 d: 지금까지(뒤쪽에서) 같은 부모 아래 깊이 d 그룹을 보았다
    let mut has_next: u64 = 0;
    for (i, &d) in depths.iter().enumerate().rev() {
        let bit = |k: usize| if k < 64 { 1u64 << k } else { 0 };
        let last = has_next & bit(d) == 0;
        // 조상 세로선: 깊이 1..d 의 조상 중 뒤 형제가 있는 것
        let mask = if d >= 64 { u64::MAX } else { (1u64 << d) - 1 } & !1u64;
        out[i] = (last, has_next & mask);
        // 이 깊이를 보았다, 더 깊은 기억은 다른 부모 몫
        has_next |= bit(d);
        if d + 1 < 64 {
            has_next &= (1u64 << (d + 1)) - 1;
        }
    }
    out
}

/// 그룹 머리 줄에 보일 열 집계(행 수는 늘 보인다). NULL 은 세지 않는다. 합계·평균은 숫자 열만, 최솟값·최댓값은
/// 글·날짜·날짜시간 열도(원본 값, 값 정렬 순서 — [`Self::extreme`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GroupAggregate {
    #[default]
    Sum,
    Avg,
    Min,
    Max,
}

impl GroupAggregate {
    pub const ALL: [GroupAggregate; 4] = [Self::Sum, Self::Avg, Self::Min, Self::Max];

    /// 머리 줄 값 앞 표시(합계는 없음 — 예전 모양 그대로).
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Sum => "",
            Self::Avg => "avg ",
            Self::Min => "min ",
            Self::Max => "max ",
        }
    }

    /// 집계 값. 숫자 셀이 없으면 `None`.
    pub fn value(self, t: &ColumnTotal) -> Option<f64> {
        if t.numeric == 0 {
            return None;
        }
        match self {
            Self::Sum => Some(t.sum),
            Self::Avg => Some(t.sum / t.numeric as f64),
            Self::Min => t.min,
            Self::Max => t.max,
        }
    }

    /// 최솟값·최댓값 집계에서 숫자 셀이 없는 열(글·날짜·날짜시간)의 원본 값. 합계·평균이거나 숫자 셀이 있으면 `None`.
    pub fn extreme(self, t: &ColumnTotal) -> Option<&Value> {
        if t.numeric > 0 {
            return None;
        }
        match self {
            Self::Min => t.min_value.as_ref(),
            Self::Max => t.max_value.as_ref(),
            Self::Sum | Self::Avg => None,
        }
    }

    /// 최솟값·최댓값인가(숫자가 아닌 열도 집계한다).
    pub fn is_extreme(self) -> bool {
        matches!(self, Self::Min | Self::Max)
    }
}

/// 그룹 설정: 그룹 열, 그룹 열마다 방향, 접힘, 그룹 집계.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupState {
    /// 그룹 열(바깥부터).
    pub columns: Vec<usize>,
    /// 그룹 막대 칩에서 고른 방향(열 → 방향). 없으면 머리글 정렬이 그 열이면 그 방향, 아니면 오름차순.
    pub dirs: HashMap<usize, SortDir>,
    /// 기본으로 접혀 있는가("모두 접기").
    pub collapsed_default: bool,
    /// 기본값과 반대인 그룹 경로.
    pub toggled: HashSet<Vec<String>>,
    /// 그룹 머리 줄에 보일 집계(`None` = 행 수만).
    pub aggregate: Option<GroupAggregate>,
}

impl GroupState {
    pub fn is_collapsed(&self, path: &[String]) -> bool {
        self.collapsed_default ^ self.toggled.contains(path)
    }

    pub fn set_collapsed(&mut self, path: &[String], collapsed: bool) {
        if collapsed == self.collapsed_default {
            self.toggled.remove(path);
        } else {
            self.toggled.insert(path.to_vec());
        }
    }

    /// 모두 접거나 펼친다.
    pub fn set_all(&mut self, collapsed: bool) {
        self.collapsed_default = collapsed;
        self.toggled.clear();
    }
}

/// 값의 경로 열쇠: NULL 과 빈 글이 다르게.
pub fn path_key(v: &Value, buf: &mut String) -> String {
    match v {
        Value::Null => "\u{1}".to_string(),
        v => {
            let k = key_text(v, buf);
            let mut s = String::with_capacity(k.len() + 1);
            s.push('\u{2}');
            s.push_str(k);
            s
        }
    }
}

/// 숫자 셀을 합계에 더한다(합계 줄과 같은 규칙: NULL 은 세지 않고, 숫자만 더한다). 최소·최대도 함께 잰다.
/// 빌린 값을 받는다(셀 값을 복제하지 않는다, docs/88 10.3 Q4).
pub(crate) fn add_total_ref(t: &mut ColumnTotal, v: ValueRef<'_>) {
    if matches!(v, ValueRef::Null) {
        return;
    }
    t.count += 1;
    let n = match v {
        ValueRef::Int(i) => i as f64,
        ValueRef::Float(f) => f,
        ValueRef::Decimal(d) => crate::sort::decimal_f64(&d).unwrap_or(0.0),
        _ => return,
    };
    t.numeric += 1;
    t.sum += n;
    // 정확한 합계(Σ): 정수·고정 소수만. 실수가 섞이거나 넘치면 f64 합계를 쓴다
    let exact = match v {
        ValueRef::Int(i) => Some(rust_decimal::Decimal::from(i)),
        ValueRef::Decimal(d) => Some(d),
        _ => None,
    };
    match exact.and_then(|d| t.exact_sum.checked_add(d)) {
        Some(sum) if !t.inexact => t.exact_sum = sum,
        _ => t.inexact = true,
    }
    t.min = Some(t.min.map_or(n, |m| m.min(n)));
    t.max = Some(t.max.map_or(n, |m| m.max(n)));
}

/// 숫자가 아닌 셀(글·날짜·날짜시간)의 원본 값 최소·최대를 잰다(푸터 최솟값·최댓값과 같은 비교). NULL·숫자·바이너리는 건너뛴다.
pub(crate) fn add_extreme(t: &mut ColumnTotal, v: ValueRef<'_>) {
    if !matches!(v, ValueRef::Text(_) | ValueRef::Date(_) | ValueRef::DateTime(_) | ValueRef::DateTimeTz(_)) {
        return;
    }
    keep_extreme(t, v);
}

/// 새 최소·최대일 때만 값을 가진다(셀마다 복제하지 않는다).
fn keep_extreme(t: &mut ColumnTotal, v: ValueRef<'_>) {
    if t.min_value.as_ref().is_none_or(|m| compare_refs(v, ValueRef::of(m)).is_lt()) {
        t.min_value = Some(v.to_value());
    }
    if t.max_value.as_ref().is_none_or(|m| compare_refs(v, ValueRef::of(m)).is_gt()) {
        t.max_value = Some(v.to_value());
    }
}

/// 두 범위의 집계 재료를 합친다(바깥 그룹 = 안쪽 그룹들).
pub(crate) fn merge_total(t: &mut ColumnTotal, x: &ColumnTotal) {
    t.count += x.count;
    t.numeric += x.numeric;
    t.sum += x.sum;
    match t.exact_sum.checked_add(x.exact_sum) {
        Some(sum) if !t.inexact && !x.inexact => t.exact_sum = sum,
        _ => t.inexact = true,
    }
    if let Some(m) = x.min {
        t.min = Some(t.min.map_or(m, |a| a.min(m)));
    }
    if let Some(m) = x.max {
        t.max = Some(t.max.map_or(m, |a| a.max(m)));
    }
    for v in [&x.min_value, &x.max_value].into_iter().flatten() {
        keep_extreme(t, ValueRef::of(v));
    }
}

/// 그룹 순서로 정렬해 둔 데이터 행과 그룹 값(접기·펴기·그룹 합계는 다시 정렬하지 않고 이것으로 다시 묶는다).
#[derive(Debug, Default)]
pub(crate) struct Sorted {
    /// 그룹 열(바깥부터).
    pub columns: Vec<usize>,
    /// 그룹 순서의 데이터 행(접힌 그룹 행 포함).
    pub rows: Vec<usize>,
    /// `rows[i]`의 그룹 값(행마다 `columns.len()`개).
    pub keys: Vec<Value>,
}

/// 묶은 결과.
#[derive(Debug, Default)]
pub(crate) struct Built {
    /// 화면 순서(머리 줄 표시 포함, 접힌 그룹 안은 뺀다).
    pub order: Vec<usize>,
    pub groups: Vec<GroupRow>,
}

/// `data`(정렬된 원천 행)를 그룹 열 값으로 다시 정렬한다(안정 정렬: 그룹 안은 `data` 순서). `dirs`는 그룹 열마다 방향.
/// `value`는 빌린 값([`CellVal::Ref`])을 돌려줄 수 있다 — 정렬은 빌린 값으로 하고, 남겨 둘 그룹 값만 한 번 가진다.
pub(crate) fn sort_groups<'a, K: Into<CellVal<'a>>>(
    columns: &[usize],
    dirs: &[SortDir],
    data: Vec<usize>,
    value: impl Fn(usize, usize) -> K,
) -> Sorted {
    let l = columns.len();
    let n = data.len();
    let mut keys: Vec<CellVal<'a>> = Vec::with_capacity(n * l);
    for &r in &data {
        for &c in columns {
            keys.push(value(r, c).into());
        }
    }
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_by(|&a, &b| {
        for lv in 0..l {
            let o = compare_refs(keys[a * l + lv].get(), keys[b * l + lv].get());
            let o = if dirs.get(lv) == Some(&SortDir::Desc) { o.reverse() } else { o };
            if o != Ordering::Equal {
                return o;
            }
        }
        Ordering::Equal
    });
    let rows: Vec<usize> = idx.iter().map(|&i| data[i]).collect();
    // 정렬 순서로 옮긴다(가진 값은 옮기고 빌린 값만 한 번 복제한다)
    let mut slots: Vec<Option<CellVal<'a>>> = keys.into_iter().map(Some).collect();
    let mut sorted_keys: Vec<Value> = Vec::with_capacity(n * l);
    for &i in &idx {
        for slot in &mut slots[i * l..i * l + l] {
            sorted_keys.push(slot.take().map_or(Value::Null, CellVal::into_value));
        }
    }
    Sorted { columns: columns.to_vec(), rows, keys: sorted_keys }
}

struct Ctx<'a, V, D> {
    sorted: &'a Sorted,
    state: &'a GroupState,
    value: &'a V,
    deleted: &'a D,
    /// 집계를 낼 열(숫자 타입이거나 타입을 모르는 열, 최솟값·최댓값이면 글·날짜 열도). 비어 있으면 집계를 내지 않는다.
    numeric: &'a [bool],
    /// 숫자가 아닌 셀의 원본 값 최소·최대도 잰다(집계가 최솟값·최댓값).
    extremes: bool,
    out: &'a mut Built,
    path: Vec<String>,
    buf: String,
}

/// 정렬해 둔 행을 그룹 머리 줄과 함께 화면 순서로 묶는다. 접힌 그룹은 안쪽을 넣지 않는다.
/// `numeric[c]`인 열만 그룹 집계를 낸다(`state.aggregate`가 있을 때). 최솟값·최댓값이면 그 열의 글·날짜 값도 잰다
/// (부르는 쪽이 글·날짜 열도 `numeric`에 켠다).
pub(crate) fn walk_groups<'k, K: Into<CellVal<'k>>, V: Fn(usize, usize) -> K, D: Fn(usize) -> bool>(
    sorted: &Sorted,
    state: &GroupState,
    value: V,
    deleted: D,
    numeric: &[bool],
) -> Built {
    let mut out = Built { order: Vec::with_capacity(sorted.rows.len() + 16), groups: Vec::new() };
    let mut ctx = Ctx {
        sorted,
        state,
        value: &value,
        deleted: &deleted,
        numeric: if state.aggregate.is_some() { numeric } else { &[] },
        extremes: state.aggregate.is_some_and(GroupAggregate::is_extreme),
        out: &mut out,
        path: Vec::with_capacity(sorted.columns.len()),
        buf: String::new(),
    };
    walk(&mut ctx, 0, 0, sorted.rows.len());
    let depths: Vec<usize> = out.groups.iter().map(|g| g.depth).collect();
    for (g, (last, through)) in out.groups.iter_mut().zip(tree_links(&depths)) {
        g.last = last;
        g.through = through;
    }
    out
}

/// `start..end` 행을 `level` 그룹으로 묶는다. 그룹 합계가 켜져 있으면 이 범위의 합계를 돌려준다(바깥 그룹은 안쪽 합계를 더한다).
fn walk<'k, K: Into<CellVal<'k>>, V: Fn(usize, usize) -> K, D: Fn(usize) -> bool>(ctx: &mut Ctx<'_, V, D>, level: usize, start: usize, end: usize) -> Vec<ColumnTotal> {
    let l = ctx.sorted.columns.len();
    let mut total = vec![ColumnTotal::default(); ctx.numeric.len()];
    let mut s = start;
    while s < end {
        let key = &ctx.sorted.keys[s * l + level];
        let mut e = s + 1;
        while e < end && compare_values(&ctx.sorted.keys[e * l + level], key) == Ordering::Equal {
            e += 1;
        }
        let k = path_key(key, &mut ctx.buf);
        ctx.path.push(k);
        let collapsed = ctx.state.is_collapsed(&ctx.path);
        let g = ctx.out.groups.len();
        ctx.out.groups.push(GroupRow {
            depth: level,
            column: ctx.sorted.columns[level],
            value: key.clone(),
            count: e - s,
            collapsed,
            sums: Vec::new(),
            path: ctx.path.clone(),
            last: true,
            through: 0,
        });
        ctx.out.order.push(GROUP_ROW | g);
        let sums = if !collapsed && level + 1 < l {
            walk(ctx, level + 1, s, e)
        } else {
            if !collapsed {
                ctx.out.order.extend_from_slice(&ctx.sorted.rows[s..e]);
            }
            range_sums(ctx, s, e)
        };
        for (t, x) in total.iter_mut().zip(&sums) {
            merge_total(t, x);
        }
        ctx.out.groups[g].sums = sums;
        ctx.path.pop();
        s = e;
    }
    total
}

/// 행 범위의 열 합계(합계를 내는 열만, 지운 행 빼고).
fn range_sums<'k, K: Into<CellVal<'k>>, V: Fn(usize, usize) -> K, D: Fn(usize) -> bool>(ctx: &Ctx<'_, V, D>, s: usize, e: usize) -> Vec<ColumnTotal> {
    let mut sums = vec![ColumnTotal::default(); ctx.numeric.len()];
    if sums.is_empty() {
        return sums;
    }
    for &src in &ctx.sorted.rows[s..e] {
        if (ctx.deleted)(src) {
            continue;
        }
        for (c, t) in sums.iter_mut().enumerate() {
            if ctx.numeric[c] {
                let v: CellVal<'k> = (ctx.value)(src, c).into();
                add_total_ref(t, v.get());
                if ctx.extremes {
                    add_extreme(t, v.get());
                }
            }
        }
    }
    sums
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vals() -> Vec<Vec<Value>> {
        // city, n
        vec![
            vec!["서울".into(), 3.into()],
            vec!["부산".into(), 1.into()],
            vec!["서울".into(), 2.into()],
            vec![Value::Null, 5.into()],
            vec!["부산".into(), 4.into()],
        ]
    }

    #[test]
    fn groups_nest_collapse_and_sum() {
        let v = vals();
        let value = |r: usize, c: usize| v[r][c].clone();
        let mut st = GroupState { columns: vec![0], ..Default::default() };
        let build = |cols: &[usize], dirs: &[SortDir], st: &GroupState, deleted: &dyn Fn(usize) -> bool| {
            let sorted = sort_groups(cols, dirs, (0..5).collect(), value);
            let b = walk_groups(&sorted, st, value, deleted, &[false, true]);
            (sorted.rows, b)
        };
        let (data, b) = build(&[0], &[SortDir::Asc], &st, &|_| false);
        // NULL, 부산(1, 4), 서울(0, 2)
        assert_eq!(data, vec![3, 1, 4, 0, 2]);
        assert_eq!(b.order, vec![GROUP_ROW, 3, GROUP_ROW | 1, 1, 4, GROUP_ROW | 2, 0, 2]);
        assert_eq!(b.groups.iter().map(|g| g.count).collect::<Vec<_>>(), vec![1, 2, 2]);
        // 접기: 부산
        let busan = b.groups[1].path.clone();
        st.set_collapsed(&busan, true);
        st.aggregate = Some(GroupAggregate::Sum);
        let (data, b) = build(&[0], &[SortDir::Desc], &st, &|r| r == 2);
        assert_eq!(b.order, vec![GROUP_ROW, 0, 2, GROUP_ROW | 1, GROUP_ROW | 2, 3]);
        assert!(b.groups[1].collapsed);
        assert_eq!(b.groups[0].sums[1].sum, 3.0, "지운 행(2)은 합계에서 뺀다");
        assert_eq!(data.len(), 5, "접혀도 데이터 행은 모두");
        assert_eq!(b.groups[1].sums[1].sum, 5.0, "접힌 그룹도 합계");
        // 두 단계: city > n%2 (값 그대로)
        st.set_all(false);
        st.aggregate = Some(GroupAggregate::Sum);
        let (_, b) = build(&[0, 1], &[SortDir::Asc, SortDir::Asc], &st, &|_| false);
        assert_eq!(b.groups.iter().filter(|g| g.depth == 1).count(), 5);
        assert_eq!(b.groups[2].sums[1].sum, 5.0, "바깥 그룹(부산) = 안쪽 합");
        // 평균·최소·최대: 바깥 그룹은 안쪽 재료를 합쳐 잰다(부산 = 1, 4)
        let busan = &b.groups[2].sums[1];
        assert_eq!(GroupAggregate::Avg.value(busan), Some(2.5));
        assert_eq!(GroupAggregate::Min.value(busan), Some(1.0));
        assert_eq!(GroupAggregate::Max.value(busan), Some(4.0));
        assert_eq!(GroupAggregate::Avg.value(&ColumnTotal::default()), None, "숫자 셀 없음");
        assert_eq!(b.order.len(), 5 + 3 + 5);
        st.set_all(true);
        let (_, b) = build(&[0, 1], &[SortDir::Asc, SortDir::Asc], &st, &|_| false);
        assert_eq!(b.order.len(), 3, "모두 접으면 바깥 머리 줄만");
    }

    #[test]
    fn min_max_cover_text_and_dates() {
        let d = |s: &str| Value::Date(chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap());
        // city, day, name, n
        let v = vec![
            vec!["서울".into(), d("2026-03-01"), "kim".into(), 3.into()],
            vec!["서울".into(), d("2025-12-31"), "lee".into(), 1.into()],
            vec!["부산".into(), Value::Null, Value::Null, 2.into()],
            vec!["서울".into(), d("2026-01-15"), "ahn".into(), Value::Null],
        ];
        let value = |r: usize, c: usize| v[r][c].clone();
        let mask = [false, true, true, true];
        let build = |agg| {
            let st = GroupState { columns: vec![0], aggregate: Some(agg), ..Default::default() };
            let sorted = sort_groups(&[0], &[SortDir::Asc], (0..4).collect(), value);
            walk_groups(&sorted, &st, value, |_| false, &mask)
        };
        let b = build(GroupAggregate::Min);
        let seoul = &b.groups[1].sums;
        assert_eq!(GroupAggregate::Min.extreme(&seoul[1]), Some(&d("2025-12-31")), "날짜 최솟값");
        assert_eq!(GroupAggregate::Min.extreme(&seoul[2]), Some(&Value::Text("ahn".into())), "글 최솟값");
        assert_eq!(GroupAggregate::Max.extreme(&seoul[2]), Some(&Value::Text("lee".into())));
        assert_eq!(GroupAggregate::Min.extreme(&seoul[3]), None, "숫자 열은 숫자 값으로");
        assert_eq!(GroupAggregate::Min.value(&seoul[3]), Some(1.0));
        assert_eq!(GroupAggregate::Min.extreme(&b.groups[0].sums[1]), None, "모두 NULL");
        assert_eq!(GroupAggregate::Sum.extreme(&seoul[1]), None, "합계는 숫자만");
        // 합계 집계는 글·날짜 값을 재지 않는다
        let b = build(GroupAggregate::Sum);
        assert_eq!(b.groups[1].sums[1].min_value, None);
        // 두 단계: 바깥 그룹 = 안쪽 최소·최대를 합친다
        let st = GroupState { columns: vec![0, 3], aggregate: Some(GroupAggregate::Max), ..Default::default() };
        let sorted = sort_groups(&[0, 3], &[SortDir::Asc, SortDir::Asc], (0..4).collect(), value);
        let b = walk_groups(&sorted, &st, value, |_| false, &mask);
        let seoul = b.groups.iter().find(|g| g.depth == 0 && g.value == Value::Text("서울".into())).unwrap();
        assert_eq!(GroupAggregate::Max.extreme(&seoul.sums[1]), Some(&d("2026-03-01")));
        assert_eq!(GroupAggregate::Max.extreme(&seoul.sums[2]), Some(&Value::Text("lee".into())));
    }

    #[test]
    fn tree_links_mark_last_siblings_and_ancestor_lines() {
        // 서울 > {완료, 대기}, 부산 > {완료}
        assert_eq!(tree_links(&[0, 1, 1, 0, 1]), vec![(false, 0), (false, 0), (true, 0), (true, 0), (true, 0)]);
        // 단일 자식
        assert_eq!(tree_links(&[0, 1]), vec![(true, 0), (true, 0)]);
        // 세 단계: A > {a1 > {x, y}, a2 > {z}}, B
        //   x 는 a1 아래 첫째(뒤에 y) → 마지막 아님, 조상 a1 에게 뒤 형제 a2 → 비트 1
        //   z 는 a2 아래 마지막, a2 는 A 아래 마지막 → 조상 세로선 없음
        let links = tree_links(&[0, 1, 2, 2, 1, 2, 0]);
        assert_eq!(links[2], (false, 0b10), "x");
        assert_eq!(links[3], (true, 0b10), "y: 마지막이지만 a1 의 세로선은 지난다");
        assert_eq!(links[4], (true, 0), "a2: A 아래 마지막");
        assert_eq!(links[5], (true, 0), "z: 조상 a2 가 마지막이라 세로선 끊김");
        assert_eq!(links[6], (true, 0), "B");
        assert!(!links[0].0, "A 뒤에 B");
        // 접힌 부모: 안쪽이 목록에 없으면 그 부모는 형제만 본다
        assert_eq!(tree_links(&[0, 0, 1]), vec![(false, 0), (true, 0), (true, 0)]);
        assert!(tree_links(&[]).is_empty());
    }

    #[test]
    fn walk_fills_tree_links() {
        let v = vals();
        let value = |r: usize, c: usize| v[r][c].clone();
        let st = GroupState { columns: vec![0, 1], ..Default::default() };
        let sorted = sort_groups(&[0, 1], &[SortDir::Asc, SortDir::Asc], (0..5).collect(), value);
        let b = walk_groups(&sorted, &st, value, |_| false, &[]);
        // NULL > {5}, 부산 > {1, 4}, 서울 > {2, 3}
        let got: Vec<(usize, bool)> = b.groups.iter().map(|g| (g.depth, g.last)).collect();
        assert_eq!(got, vec![(0, false), (1, true), (0, false), (1, false), (1, true), (0, true), (1, false), (1, true)]);
    }

    #[test]
    fn null_and_empty_text_are_different_groups() {
        let mut buf = String::new();
        assert_ne!(path_key(&Value::Null, &mut buf), path_key(&Value::Text(String::new()), &mut buf));
    }
}
