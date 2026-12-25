//! 도구 창 탭 줄의 폭 배분(순수 계산, 화면 없음).
//!
//! 규칙: 고른 탭은 늘 전부(아이콘 + 이름 + 배지 + 닫기 ×) 보인다. 공간이 모자라면 고르지 않은 탭이 먼저 줄어든다.
//! 이름 말줄임(`Truncated`) -> 더 모자라면 아이콘만(`IconOnly`, 아이콘 없는 탭은 최소 말줄임 폭) ->
//! 그래도 모자라면 고른 탭에서 먼 탭부터 `Hidden`으로 표시한다. 도킹 스킨(`dock/skin.rs`)은 `Hidden`을 감추지 않고 아이콘만(없으면 최소
//! 말줄임 폭)으로 그리며 탭 줄을 가로로 스크롤한다(끌기 중 가장자리 자동 스크롤, 2026-10-28).

/// 탭 하나의 크기 정보(논리 픽셀).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabSpec {
    /// 아이콘 + 이름 + 배지 + 닫기를 모두 그린 폭.
    pub full: f32,
    /// 말줄임 최소 폭(여백 + 아이콘 + 이름 몇 글자 + 배지/닫기 없음).
    pub min_truncated: f32,
    /// 아이콘만 그린 폭. 아이콘이 없으면 `None`.
    pub icon_only: Option<f32>,
    pub active: bool,
}

/// 탭 하나의 표시 방식.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TabMode {
    /// 자기 폭 전체.
    Full,
    /// 주어진 폭 안에서 이름을 말줄임.
    Truncated(f32),
    /// 아이콘만(툴팁에 전체 이름).
    IconOnly,
    /// 자리가 없어 감춤.
    Hidden,
}

/// 가용 폭 `avail`, 탭 사이 간격 `gap`에서 각 탭의 표시 방식을 정한다. 고른 탭은 늘 `Full`.
pub fn fit(tabs: &[TabSpec], avail: f32, gap: f32) -> Vec<TabMode> {
    let n = tabs.len();
    let gaps = |count: usize| gap * count.saturating_sub(1) as f32;
    let total_full: f32 = tabs.iter().map(|t| t.full).sum::<f32>() + gaps(n);
    if total_full <= avail {
        return vec![TabMode::Full; n];
    }
    let mut modes: Vec<TabMode> = tabs.iter().map(|t| if t.active { TabMode::Full } else { TabMode::Truncated(t.min_truncated) }).collect();
    let active_w: f32 = tabs.iter().filter(|t| t.active).map(|t| t.full).sum();
    let inactive: Vec<usize> = (0..n).filter(|&i| !tabs[i].active).collect();
    let budget = avail - active_w - gaps(n);
    let sum_full: f32 = inactive.iter().map(|&i| tabs[i].full).sum();
    let sum_min: f32 = inactive.iter().map(|&i| tabs[i].min_truncated).sum();
    if budget >= sum_min {
        // 1단계: 이름 말줄임(모두 같은 비율로 줄인다).
        let t = if sum_full > sum_min { ((budget - sum_min) / (sum_full - sum_min)).clamp(0.0, 1.0) } else { 0.0 };
        for &i in &inactive {
            let w = tabs[i].min_truncated + (tabs[i].full - tabs[i].min_truncated) * t;
            modes[i] = TabMode::Truncated(w);
        }
        return modes;
    }
    // 2단계: 아이콘만(아이콘 없는 탭은 최소 말줄임 폭 그대로).
    for &i in &inactive {
        if tabs[i].icon_only.is_some() {
            modes[i] = TabMode::IconOnly;
        }
    }
    // 3단계: 그래도 넘치면 고른 탭에서 먼 탭부터 감춘다(감추면 간격도 준다).
    let active_ix = tabs.iter().position(|t| t.active).unwrap_or(0);
    let mut order = inactive;
    order.sort_by_key(|&i| std::cmp::Reverse(i.abs_diff(active_ix)));
    for i in order {
        if total_width(tabs, &modes, gap) <= avail {
            break;
        }
        modes[i] = TabMode::Hidden;
    }
    modes
}

/// 화면에 쓰는 폭 합(간격 포함). 시험과 판정용.
pub fn total_width(tabs: &[TabSpec], modes: &[TabMode], gap: f32) -> f32 {
    let mut sum = 0.0;
    let mut shown = 0usize;
    for (t, m) in tabs.iter().zip(modes) {
        let w = match m {
            TabMode::Full => t.full,
            TabMode::Truncated(w) => *w,
            TabMode::IconOnly => t.icon_only.unwrap_or(t.min_truncated),
            TabMode::Hidden => continue,
        };
        sum += w;
        shown += 1;
    }
    sum + gap * shown.saturating_sub(1) as f32
}

/// 글자 폭 추정(13px 기준): 한글·전각은 한 칸, 그 밖은 0.55칸.
pub fn text_width(s: &str, font_px: f32) -> f32 {
    s.chars().map(|c| if (c as u32) < 0x2E80 { font_px * 0.58 } else { font_px }).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(full: f32, active: bool) -> TabSpec {
        TabSpec { full, min_truncated: 44.0, icon_only: Some(32.0), active }
    }

    #[test]
    fn everything_fits() {
        let tabs = [spec(100.0, false), spec(120.0, true), spec(90.0, false)];
        let m = fit(&tabs, 400.0, 4.0);
        assert!(m.iter().all(|m| *m == TabMode::Full));
    }

    #[test]
    fn inactive_truncate_first() {
        let tabs = [spec(100.0, false), spec(120.0, true), spec(100.0, false)];
        let m = fit(&tabs, 290.0, 4.0);
        assert_eq!(m[1], TabMode::Full);
        assert!(matches!(m[0], TabMode::Truncated(_)) && matches!(m[2], TabMode::Truncated(_)));
        assert!(total_width(&tabs, &m, 4.0) <= 290.0 + 0.01);
    }

    #[test]
    fn icon_only_when_tight() {
        let tabs = [spec(100.0, false), spec(120.0, true), spec(100.0, false)];
        let m = fit(&tabs, 200.0, 4.0);
        assert_eq!(m, vec![TabMode::IconOnly, TabMode::Full, TabMode::IconOnly]);
        assert!(total_width(&tabs, &m, 4.0) <= 200.0);
    }

    #[test]
    fn active_is_always_full_even_when_hopeless() {
        let tabs = [spec(100.0, false), spec(100.0, false), spec(120.0, true), spec(100.0, false), spec(100.0, false)];
        for w in [60.0, 130.0, 160.0, 200.0, 250.0] {
            let m = fit(&tabs, w, 4.0);
            assert_eq!(m[2], TabMode::Full, "width {w}");
        }
        // 매우 좁으면 먼 탭부터 감춘다.
        let m = fit(&tabs, 160.0, 4.0);
        assert_eq!(m[0], TabMode::Hidden);
        assert_eq!(m[4], TabMode::Hidden);
        assert!(total_width(&tabs, &m, 4.0) <= 160.0);
    }

    #[test]
    fn fits_or_only_active_remains() {
        let tabs = [spec(100.0, true), spec(100.0, false), spec(100.0, false), spec(100.0, false)];
        for w in (40..420).step_by(7) {
            let w = w as f32;
            let m = fit(&tabs, w, 4.0);
            assert_eq!(m[0], TabMode::Full);
            let total = total_width(&tabs, &m, 4.0);
            let only_active = m[1..].iter().all(|m| *m == TabMode::Hidden);
            assert!(total <= w + 0.01 || only_active, "width {w} total {total} {m:?}");
        }
    }

    #[test]
    fn tabs_without_icon_keep_min_width() {
        let mut tabs = [spec(100.0, false), spec(120.0, true)];
        tabs[0].icon_only = None;
        let m = fit(&tabs, 130.0, 4.0);
        assert_eq!(m[1], TabMode::Full);
        assert_ne!(m[0], TabMode::IconOnly);
    }
}
