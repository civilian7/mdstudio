//! 열 정의·열 폭 분배·고정 열·저장 배치(툴킷 독립 계산 — GPUI 없이 시험한다).
//!
//! 폭은 **기준 단위**(UI 글꼴 13px 일 때의 px)로 정하고, 그릴 때 `scale = UI 글꼴 / 13`을 곱한다 — 확대·축소를 따르고
//! 저장한 배치([`ReportLayout`])도 글꼴 크기와 무관하다.

use std::collections::HashMap;

use gpui_kit::SharedString;
use serde::{Deserialize, Serialize};

/// 열 폭 정하는 법.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColumnWidth {
    /// 고정 폭(기준 단위).
    Fixed(f32),
    /// 남는 폭을 비율로 나눈다(같은 줄의 비율 열끼리).
    Fraction(f32),
    /// 머리글과 앞쪽 행(최대 200행)의 글 길이로 어림한 폭.
    Auto,
}

/// 칸 안 글 정렬.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// 열 하나. 앱은 열만 정의하면 된다(칸 내용은 [`crate::ReportDelegate::cell`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    /// 열 ID(델리게이트가 칸을 고를 때·저장 배치의 열쇠).
    pub id: SharedString,
    /// 머리글 글.
    pub title: SharedString,
    pub width: ColumnWidth,
    /// 최소 폭(기준 단위).
    pub min_width: f32,
    pub align: Align,
    /// 머리글 오른쪽 가장자리를 끌어 폭을 바꿀 수 있다.
    pub resizable: bool,
    /// 머리글을 누르면 정렬을 요청한다(정렬 자체는 앱이 한다).
    pub sortable: bool,
    /// 가로 스크롤해도 왼쪽에 고정. **앞쪽에서 이어진** 고정 열만 고정된다(사이에 낀 고정 열은 보통 열로).
    pub frozen: bool,
    pub visible: bool,
}

/// 열 기본 최소 폭(기준 단위).
pub const MIN_WIDTH: f32 = 32.0;

impl Column {
    /// 비율 1 열(크기 조절 가능, 정렬 안 함, 보임).
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            width: ColumnWidth::Fraction(1.0),
            min_width: MIN_WIDTH,
            align: Align::Left,
            resizable: true,
            sortable: false,
            frozen: false,
            visible: true,
        }
    }
    /// 고정 폭(기준 단위). 최소 폭이 더 크면 이 폭까지 낮춘다.
    pub fn fixed(mut self, base: f32) -> Self {
        self.width = ColumnWidth::Fixed(base);
        self.min_width = self.min_width.min(base);
        self
    }
    pub fn fraction(mut self, f: f32) -> Self {
        self.width = ColumnWidth::Fraction(f);
        self
    }
    pub fn auto(mut self) -> Self {
        self.width = ColumnWidth::Auto;
        self
    }
    pub fn min_width(mut self, base: f32) -> Self {
        self.min_width = base;
        self
    }
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }
    pub fn right(self) -> Self {
        self.align(Align::Right)
    }
    pub fn resizable(mut self, on: bool) -> Self {
        self.resizable = on;
        self
    }
    pub fn sortable(mut self, on: bool) -> Self {
        self.sortable = on;
        self
    }
    pub fn frozen(mut self, on: bool) -> Self {
        self.frozen = on;
        self
    }
    pub fn visible(mut self, on: bool) -> Self {
        self.visible = on;
        self
    }
}

/// 배치를 셈한 열 하나(px).
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnGeometry {
    /// `columns` 안 차례.
    pub index: usize,
    pub width: f32,
    pub frozen: bool,
}

/// 배치 계산 결과(px).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geometry {
    /// 보이는 열(고정 열 먼저, 정의 차례).
    pub columns: Vec<ColumnGeometry>,
    /// 체크 상자 칸 폭(없으면 0).
    pub check_w: f32,
    /// 행 번호 칸 폭(없으면 0).
    pub number_w: f32,
    /// 고정 영역 폭(체크 상자 + 행 번호 + 고정 열).
    pub frozen_w: f32,
    /// 스크롤 영역 내용 폭(보통 열 합).
    pub scroll_w: f32,
}

impl Geometry {
    pub fn total_w(&self) -> f32 {
        self.frozen_w + self.scroll_w
    }
    /// 가로 스크롤 최대(보이는 폭 `available`에서).
    pub fn max_offset(&self, available: f32) -> f32 {
        (self.total_w() - available).max(0.0)
    }
    pub fn frozen_columns(&self) -> impl Iterator<Item = &ColumnGeometry> {
        self.columns.iter().filter(|c| c.frozen)
    }
    pub fn scroll_columns(&self) -> impl Iterator<Item = &ColumnGeometry> {
        self.columns.iter().filter(|c| !c.frozen)
    }
}

/// 열 폭을 나눈다.
///
/// - `available`: 목록 폭(px), `scale`: UI 글꼴 / 13, `extras`: (체크 상자, 행 번호) 칸 폭(px, 고정 영역에 든다).
/// - `user`: 사용자가 끌어 정한 폭(기준 단위) — 정의보다 앞선다(비율 열도 고정 폭이 된다).
/// - `auto`: 자동 열의 어림 폭(기준 단위, 열 차례로 찾는다).
/// - 비율 열은 (가용 폭 − 고정·자동·여분 합)을 비율대로 나누되 최소 폭 아래로 내려가지 않는다 — 모자라면 가로 스크롤.
pub fn compute(columns: &[Column], user: &HashMap<SharedString, f32>, auto: &dyn Fn(usize) -> f32, available: f32, scale: f32, extras: (f32, f32)) -> Geometry {
    let lead_frozen = columns.iter().filter(|c| c.visible).take_while(|c| c.frozen).count();
    let mut out = Vec::new();
    let mut fixed_sum = 0.0;
    let mut frac_sum = 0.0;
    let mut pending: Vec<(usize, f32)> = Vec::new(); // (out 차례, 비율)
    for (seen, (i, c)) in columns.iter().enumerate().filter(|(_, c)| c.visible).enumerate() {
        let frozen = seen < lead_frozen;
        let min = (c.min_width * scale).max(0.0);
        let w = match (user.get(&c.id), c.width) {
            (Some(b), _) => Some(*b * scale),
            (None, ColumnWidth::Fixed(b)) => Some(b * scale),
            (None, ColumnWidth::Auto) => Some(auto(i) * scale),
            (None, ColumnWidth::Fraction(f)) => {
                let f = if f.is_finite() && f > 0.0 { f } else { 1.0 };
                frac_sum += f;
                pending.push((out.len(), f));
                None
            }
        };
        let w = w.map(|w| w.max(min).round());
        if let Some(w) = w {
            fixed_sum += w;
        }
        out.push(ColumnGeometry { index: i, width: w.unwrap_or(min), frozen });
    }
    let (check_w, number_w) = extras;
    let rest = (available - fixed_sum - check_w - number_w).max(0.0);
    // 비율 열: 최소 폭에 걸린 열은 빼고 다시 나눈다(넘치는 몫이 다른 열로 간다)
    let mut open: Vec<(usize, f32)> = pending;
    let mut room = rest;
    loop {
        let fsum: f32 = open.iter().map(|(_, f)| f).sum();
        if open.is_empty() || fsum <= 0.0 {
            break;
        }
        let mut pinned = Vec::new();
        for (k, &(o, f)) in open.iter().enumerate() {
            let c = &columns[out[o].index];
            let min = c.min_width * scale;
            if room * f / fsum < min {
                pinned.push(k);
            }
        }
        if pinned.is_empty() {
            // 반올림 오차는 마지막 비율 열이 받는다(합이 가용 폭과 꼭 맞게)
            let mut used = 0.0;
            for (k, &(o, f)) in open.iter().enumerate() {
                let w = if k + 1 == open.len() { (room - used).max(0.0) } else { (room * f / fsum).floor() };
                used += w;
                out[o].width = w;
            }
            break;
        }
        for k in pinned.into_iter().rev() {
            let (o, _) = open.remove(k);
            let min = (columns[out[o].index].min_width * scale).round();
            out[o].width = min;
            room = (room - min).max(0.0);
        }
    }
    let _ = frac_sum;
    let frozen_cols: f32 = out.iter().filter(|c| c.frozen).map(|c| c.width).sum();
    let scroll_w: f32 = out.iter().filter(|c| !c.frozen).map(|c| c.width).sum();
    Geometry { columns: out, check_w, number_w, frozen_w: check_w + number_w + frozen_cols, scroll_w }
}

/// 가로 스크롤 위치를 범위 안으로.
pub fn clamp_offset(offset: f32, geometry: &Geometry, available: f32) -> f32 {
    offset.clamp(0.0, geometry.max_offset(available))
}

/// 글 폭 어림(px): 한글·한자·전각은 1em, 그 밖은 0.6em. 실제 글꼴을 재지 않는다(자동 폭·두 번 누르기 맞춤용).
pub fn estimate_text_width(text: &str, em: f32) -> f32 {
    text.chars().map(|c| if is_wide(c) { 1.0 } else { 0.6 }).sum::<f32>() * em
}

fn is_wide(c: char) -> bool {
    let u = c as u32;
    matches!(u, 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x20000..=0x3FFFD)
}

/// 행 번호 칸에 필요한 자릿수(최소 2).
pub fn digits(n: usize) -> usize {
    n.max(1).to_string().len().max(2)
}

// ── 저장 배치 ───────────────────────────────────────────────────────────────

/// 열 하나의 저장 상태.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColumnLayout {
    pub id: String,
    /// 사용자가 정한 폭(기준 단위). `None` = 정의대로.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    #[serde(default = "yes")]
    pub visible: bool,
}

fn yes() -> bool {
    true
}

/// 정렬 상태.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortState {
    pub column: String,
    pub ascending: bool,
}

/// 열 폭·표시·정렬을 담는 저장 배치(앱이 설정 파일에 저장, [`crate::ReportList::layout`]·[`crate::ReportList::apply_layout`]).
/// 모르는 열 ID 는 되돌릴 때 무시한다(열 정의가 바뀌어도 깨지지 않는다).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ReportLayout {
    #[serde(default)]
    pub columns: Vec<ColumnLayout>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<SortState>,
}

impl ReportLayout {
    /// 열 정의 + 사용자 폭 + 정렬에서 배치를 만든다.
    pub fn capture(columns: &[Column], user: &HashMap<SharedString, f32>, sort: Option<&(SharedString, bool)>) -> Self {
        Self {
            columns: columns.iter().map(|c| ColumnLayout { id: c.id.to_string(), width: user.get(&c.id).copied(), visible: c.visible }).collect(),
            sort: sort.map(|(c, a)| SortState { column: c.to_string(), ascending: *a }),
        }
    }

    /// 열 정의·사용자 폭에 되돌린다. 돌려주는 값 = 정렬(모르는 열이면 `None`).
    pub fn restore(&self, columns: &mut [Column], user: &mut HashMap<SharedString, f32>) -> Option<(SharedString, bool)> {
        for l in &self.columns {
            let Some(c) = columns.iter_mut().find(|c| c.id.as_ref() == l.id) else { continue };
            c.visible = l.visible;
            match l.width {
                Some(w) if w.is_finite() && w > 0.0 => {
                    user.insert(c.id.clone(), w.max(c.min_width));
                }
                _ => {
                    user.remove(&c.id);
                }
            }
        }
        let s = self.sort.as_ref()?;
        columns.iter().find(|c| c.id.as_ref() == s.column).map(|c| (c.id.clone(), s.ascending))
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    fn cols() -> Vec<Column> {
        vec![
            Column::new("sev", "심각도").fixed(24.0).frozen(true),
            Column::new("msg", "메시지").fraction(3.0).min_width(80.0),
            Column::new("rule", "규칙").fraction(1.0).min_width(40.0),
            Column::new("pos", "위치").fixed(60.0),
        ]
    }

    fn no_auto(_: usize) -> f32 {
        50.0
    }

    #[test]
    fn fractions_share_the_rest_and_sum_to_available() {
        let g = compute(&cols(), &HashMap::new(), &no_auto, 400.0, 1.0, (0.0, 0.0));
        let w: Vec<f32> = g.columns.iter().map(|c| c.width).collect();
        assert_eq!(w[0], 24.0);
        assert_eq!(w[3], 60.0);
        // 남은 316 을 3:1
        assert_eq!(w[1], 237.0);
        assert_eq!(w[2], 79.0);
        assert_eq!(g.total_w(), 400.0);
        assert_eq!(g.max_offset(400.0), 0.0);
    }

    #[test]
    fn frozen_only_leading_run_and_extras_are_frozen() {
        let mut c = cols();
        c[3].frozen = true; // 사이에 낀 고정 열 → 보통 열
        let g = compute(&c, &HashMap::new(), &no_auto, 500.0, 1.0, (20.0, 30.0));
        assert_eq!(g.frozen_columns().map(|c| c.index).collect::<Vec<_>>(), vec![0]);
        assert_eq!(g.frozen_w, 20.0 + 30.0 + 24.0);
        assert_eq!(g.total_w(), 500.0);
    }

    #[test]
    fn narrow_width_pins_minimums_and_overflows() {
        let g = compute(&cols(), &HashMap::new(), &no_auto, 150.0, 1.0, (0.0, 0.0));
        let w: Vec<f32> = g.columns.iter().map(|c| c.width).collect();
        assert_eq!(w, vec![24.0, 80.0, 40.0, 60.0]);
        assert_eq!(g.max_offset(150.0), 54.0);
        assert_eq!(clamp_offset(999.0, &g, 150.0), 54.0);
        assert_eq!(clamp_offset(-5.0, &g, 150.0), 0.0);
    }

    #[test]
    fn min_pinned_fraction_gives_rest_to_others() {
        // 남은 폭이 작아 규칙 열(최소 40)이 최소에 걸리면 나머지는 메시지 열로
        let g = compute(&cols(), &HashMap::new(), &no_auto, 220.0, 1.0, (0.0, 0.0));
        let w: Vec<f32> = g.columns.iter().map(|c| c.width).collect();
        assert_eq!(w, vec![24.0, 96.0, 40.0, 60.0]);
        assert_eq!(g.total_w(), 220.0);
    }

    #[test]
    fn user_width_overrides_and_scale_applies() {
        let mut user = HashMap::new();
        user.insert(SharedString::from("msg"), 100.0);
        let g = compute(&cols(), &user, &no_auto, 800.0, 2.0, (0.0, 0.0));
        let w: Vec<f32> = g.columns.iter().map(|c| c.width).collect();
        assert_eq!(w[0], 48.0);
        assert_eq!(w[1], 200.0);
        assert_eq!(w[3], 120.0);
        assert_eq!(w[2], 800.0 - 48.0 - 200.0 - 120.0, "남는 폭은 남은 비율 열로");
    }

    #[test]
    fn auto_and_hidden_columns() {
        let c = vec![Column::new("a", "A").auto(), Column::new("b", "B").visible(false), Column::new("c", "C")];
        let g = compute(&c, &HashMap::new(), &|i| if i == 0 { 70.0 } else { 0.0 }, 300.0, 1.0, (0.0, 0.0));
        assert_eq!(g.columns.iter().map(|c| (c.index, c.width)).collect::<Vec<_>>(), vec![(0, 70.0), (2, 230.0)]);
    }

    #[test]
    fn text_estimate_and_digits() {
        assert_eq!(estimate_text_width("ab", 10.0), 12.0);
        assert_eq!(estimate_text_width("한글", 10.0), 20.0);
        assert_eq!(digits(0), 2);
        assert_eq!(digits(1_000_000), 7);
    }

    #[test]
    fn layout_round_trip_ignores_unknown() {
        let mut c = cols();
        let mut user = HashMap::new();
        user.insert(SharedString::from("rule"), 77.0);
        c[3].visible = false;
        let sort = (SharedString::from("rule"), false);
        let l = ReportLayout::capture(&c, &user, Some(&sort));
        let json = serde_json::to_string(&l).unwrap();
        let back: ReportLayout = serde_json::from_str(&json).unwrap();
        assert_eq!(back, l);
        let mut fresh = cols();
        let mut u2 = HashMap::new();
        assert_eq!(back.restore(&mut fresh, &mut u2), Some(sort));
        assert!(!fresh[3].visible);
        assert_eq!(u2.get("rule"), Some(&77.0));
        // 모르는 열·깨진 폭은 무시, 빠진 칸은 기본값
        let odd: ReportLayout = serde_json::from_str(r#"{"columns":[{"id":"zzz","width":5},{"id":"msg","width":-1}],"sort":{"column":"nope","ascending":true}}"#).unwrap();
        let mut f3 = cols();
        let mut u3 = HashMap::new();
        u3.insert(SharedString::from("msg"), 9.0);
        assert_eq!(odd.restore(&mut f3, &mut u3), None);
        assert!(u3.is_empty(), "깨진 폭이면 정의대로");
        assert!(f3.iter().all(|c| c.visible));
    }
}
