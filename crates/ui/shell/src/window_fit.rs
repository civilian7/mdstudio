//! 창 위치 복구: 저장된 창 경계를 지금 모니터 구성에 맞춘다(툴킷 독립 순수 함수).
//!
//! 듀얼 모니터에서 하나를 빼면(노트북에서 흔하다) 저장된 위치가 사라진 화면 위일 수 있다.
//! 그대로 열면 창이 보이지 않거나 제목 표시줄을 잡을 수 없다. 이 모듈은 좌표만 보고 판정한다.
//!
//! 정책(docs/24 '창 위치 복구'):
//! - **보임**: 창 위쪽 [`TITLE_STRIP`]px 띠(제목 표시줄)가 어느 한 모니터의 작업 영역과
//!   가로 `min(`[`MIN_GRAB_W`]`, 창 폭)` × 세로 [`MIN_GRAB_H`] 이상 겹친다. 한 픽셀만 걸친 것은 보이지 않음.
//! - 보이면 저장 위치를 존중한다. 다만 창이 그 모니터 작업 영역보다 크면 줄이고 안으로 넣는다.
//! - 안 보이면 저장 중심에서 가장 가까운 모니터(같으면 주 모니터)로 옮긴다. 크기는
//!   `min(저장 크기, 작업 영역 − 여백×2)`, 저장 사각형이 그 모니터와 겹치면 자리를 끌어 넣고 아니면 가운데.
//! - 최대화로 저장했는데 그 화면이 없으면 주 모니터에서 최대화한다(복원 크기도 맞춘다).
//! - 최소 크기 [`MIN_SIZE`] 보장(모니터가 그보다 작으면 작업 영역 크기).
//! - 모니터가 없거나 좌표가 NaN·무한·0 크기면 기본값(주 모니터 가운데 [`DEFAULT_SIZE`]).
//!
//! 좌표는 GPUI 논리 픽셀이다. Windows 는 모니터마다 자기 배율로 나눈 좌표라 배율이 다른 모니터가 섞이면
//! 논리 공간이 겹치거나 틈이 생길 수 있다. 창은 늘 자기가 있던 모니터의 배율로 저장되므로 같은 모니터의
//! 논리 경계와 견주는 것은 맞고, 결과의 `display`를 창 열기 옵션에 넘겨 그 모니터 배율로 되돌린다.

/// 논리 픽셀 사각형.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }

    fn right(&self) -> f32 {
        self.x + self.width
    }

    fn bottom(&self) -> f32 {
        self.y + self.height
    }

    fn center(&self) -> (f32, f32) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    /// 유한한 좌표와 양의 크기인가.
    pub fn is_valid(&self) -> bool {
        [self.x, self.y, self.width, self.height].iter().all(|v| v.is_finite())
            && self.width > 0.0
            && self.height > 0.0
    }

    /// 겹치는 부분의 (폭, 높이). 겹치지 않으면 0.
    fn overlap(&self, other: &Rect) -> (f32, f32) {
        let w = self.right().min(other.right()) - self.x.max(other.x);
        let h = self.bottom().min(other.bottom()) - self.y.max(other.y);
        (w.max(0.0), h.max(0.0))
    }

    /// 점에서 이 사각형까지의 거리(안이면 0).
    fn distance_to(&self, (px, py): (f32, f32)) -> f32 {
        let dx = (self.x - px).max(0.0).max(px - self.right());
        let dy = (self.y - py).max(0.0).max(py - self.bottom());
        (dx * dx + dy * dy).sqrt()
    }
}

/// 모니터 하나. `work`는 작업 표시줄·독을 뺀 영역(없으면 `bounds`와 같게).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayInfo {
    pub bounds: Rect,
    pub work: Rect,
}

impl DisplayInfo {
    /// 쓸 수 있는 영역. 작업 영역이 깨졌으면 전체 영역.
    fn area(&self) -> Rect {
        if self.work.is_valid() { self.work } else { self.bounds }
    }
}

/// 맞춘 결과.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FitResult {
    /// 창 경계(최대화면 복원 경계).
    pub bounds: Rect,
    pub maximized: bool,
    /// 창을 둘 모니터(`displays`의 번호). 모니터가 없으면 `None`.
    pub display: Option<usize>,
    /// 저장 값에서 위치·크기·최대화 대상이 바뀌었는가(복구가 일어났는가).
    pub moved: bool,
}

/// 제목 표시줄로 보는 창 위쪽 띠 높이.
pub const TITLE_STRIP: f32 = 40.0;
/// 잡을 수 있다고 보는 제목 표시줄 최소 폭.
pub const MIN_GRAB_W: f32 = 160.0;
/// 잡을 수 있다고 보는 제목 표시줄 최소 높이.
pub const MIN_GRAB_H: f32 = 20.0;
/// 옮길 때 작업 영역 가장자리에서 띄우는 여백.
pub const MARGIN: f32 = 24.0;
/// 창 최소 크기(주 창 `window_min_size`와 같다).
pub const MIN_SIZE: (f32, f32) = (720.0, 480.0);
/// 저장 값이 없을 때의 크기.
pub const DEFAULT_SIZE: (f32, f32) = (1400.0, 900.0);

/// 창 제목 표시줄이 이 모니터에서 잡을 수 있을 만큼 보이는가.
fn title_visible_on(win: &Rect, display: &DisplayInfo) -> bool {
    let strip = Rect::new(win.x, win.y, win.width, TITLE_STRIP.min(win.height));
    let (w, h) = strip.overlap(&display.area());
    w >= MIN_GRAB_W.min(win.width) && h >= MIN_GRAB_H.min(strip.height)
}

/// 제목 표시줄이 보이는 모니터 중 띠가 가장 많이 겹치는 것.
pub fn visible_display(win: &Rect, displays: &[DisplayInfo]) -> Option<usize> {
    let strip = Rect::new(win.x, win.y, win.width, TITLE_STRIP.min(win.height));
    displays
        .iter()
        .enumerate()
        .filter(|(_, d)| title_visible_on(win, d))
        .max_by(|(_, a), (_, b)| {
            let (aw, ah) = strip.overlap(&a.area());
            let (bw, bh) = strip.overlap(&b.area());
            (aw * ah).total_cmp(&(bw * bh))
        })
        .map(|(i, _)| i)
}

/// 창이 지금 모니터 구성에서 충분히 보이는가.
pub fn is_visible(win: &Rect, displays: &[DisplayInfo]) -> bool {
    win.is_valid() && visible_display(win, displays).is_some()
}

/// 작업 영역 안에 들어갈 크기: 저장 크기를 `작업 영역 − 여백×2`로 줄이고 최소 크기를 지킨다
/// (작업 영역이 최소보다 작으면 작업 영역 크기).
fn fit_size(width: f32, height: f32, area: &Rect, margin: f32) -> (f32, f32) {
    let one = |want: f32, room: f32, min: f32| {
        let inner = (room - margin * 2.0).max(0.0);
        let w = want.min(inner).max(min);
        w.min(room)
    };
    (
        one(width, area.width, MIN_SIZE.0),
        one(height, area.height, MIN_SIZE.1),
    )
}

/// `[lo, hi]`로 끌어 넣기(hi < lo 면 lo).
fn clamp(v: f32, lo: f32, hi: f32) -> f32 {
    if hi < lo { lo } else { v.clamp(lo, hi) }
}

/// 크기 `(w, h)` 창을 영역 안에 둔다. `keep`이면 저장 자리를 끌어 넣고 아니면 가운데.
fn place_in(want: &Rect, (w, h): (f32, f32), area: &Rect, keep: bool, margin: f32) -> Rect {
    if keep {
        // 여백은 들어갈 때만(창이 영역과 거의 같으면 여백 없이 끝에 붙인다).
        let mx = if area.width - w >= margin * 2.0 { margin } else { 0.0 };
        let my = if area.height - h >= margin * 2.0 { margin } else { 0.0 };
        Rect::new(
            clamp(want.x, area.x + mx, area.right() - w - mx),
            clamp(want.y, area.y + my, area.bottom() - h - my),
            w,
            h,
        )
    } else {
        Rect::new(
            area.x + (area.width - w) / 2.0,
            area.y + (area.height - h) / 2.0,
            w,
            h,
        )
    }
}

/// 저장 중심에서 가장 가까운 모니터(거리가 같으면 주 모니터).
fn nearest_display(win: &Rect, displays: &[DisplayInfo], primary: usize) -> usize {
    let c = win.center();
    let mut best = primary;
    let mut best_d = displays[primary].area().distance_to(c);
    for (i, d) in displays.iter().enumerate() {
        let dist = d.area().distance_to(c);
        if dist < best_d {
            best = i;
            best_d = dist;
        }
    }
    best
}

/// 저장된 창 경계를 지금 모니터 구성에 맞춘다.
///
/// - `saved`: 저장된 창 경계(최대화였으면 복원 경계). `None`이면 저장 값이 없다.
/// - `primary`: 주 모니터 번호(`displays` 안, 모르면 `None` → 첫 번째).
///
/// 모니터가 하나도 없으면 `None`(호출 쪽이 툴킷 기본값을 쓴다).
pub fn fit_window_bounds(
    saved: Option<Rect>,
    maximized: bool,
    displays: &[DisplayInfo],
    primary: Option<usize>,
) -> Option<FitResult> {
    let displays_ok = displays.iter().any(|d| d.area().is_valid());
    if !displays_ok {
        return None;
    }
    // 깨진 모니터 항목은 빼고 원래 번호를 지킨다.
    let usable: Vec<(usize, DisplayInfo)> = displays
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, d)| d.area().is_valid())
        .collect();
    let list: Vec<DisplayInfo> = usable.iter().map(|(_, d)| *d).collect();
    let to_orig = |i: usize| usable[i].0;
    // 주 모니터가 없거나 깨졌으면 첫 번째.
    let primary_local = primary
        .and_then(|p| usable.iter().position(|(i, _)| *i == p))
        .unwrap_or(0);

    let default_on = |idx: usize| {
        let area = list[idx].area();
        let size = fit_size(DEFAULT_SIZE.0, DEFAULT_SIZE.1, &area, MARGIN);
        place_in(&area, size, &area, false, MARGIN)
    };

    let Some(saved) = saved.filter(Rect::is_valid) else {
        // 저장 값이 없거나 깨졌다: 주 모니터 가운데 기본 크기. 깨진 값이었으면 복구로 본다.
        return Some(FitResult {
            bounds: default_on(primary_local),
            maximized: saved.is_some() && maximized,
            display: Some(to_orig(primary_local)),
            moved: saved.is_some(),
        });
    };

    if let Some(idx) = visible_display(&saved, &list) {
        // 보인다: 저장 위치를 존중. 그 모니터보다 크면 줄이고 안으로 넣는다.
        let area = list[idx].area();
        let fits = saved.width <= area.width && saved.height <= area.height;
        let bounds = if fits {
            saved
        } else {
            // 최대화였어도 복원 경계를 맞춘다(최대화는 그 모니터에서 다시 된다).
            let size = fit_size(saved.width, saved.height, &area, 0.0);
            place_in(&saved, size, &area, true, 0.0)
        };
        return Some(FitResult {
            bounds,
            maximized,
            display: Some(to_orig(idx)),
            moved: bounds != saved,
        });
    }

    // 안 보인다: 옮긴다. 최대화였으면 주 모니터에서 최대화, 아니면 가장 가까운 모니터.
    let idx = if maximized {
        primary_local
    } else {
        nearest_display(&saved, &list, primary_local)
    };
    let area = list[idx].area();
    let size = fit_size(saved.width, saved.height, &area, MARGIN);
    let (ow, oh) = saved.overlap(&area);
    let keep = ow > 0.0 && oh > 0.0;
    let bounds = place_in(&saved, size, &area, keep, MARGIN);
    Some(FitResult {
        bounds,
        maximized,
        display: Some(to_orig(idx)),
        moved: true,
    })
}

/// 창을 저장할 때 있던 모니터(docs/24 '창 위치 복구' — 모니터 기억). 예전 설정 파일에는 없다(`None`).
///
/// 좌표만으로는 같은 자리에 놓인 다른 모니터(배치를 바꿨거나 맞바꿨거나 다른 모니터를 꽂음)를 구별하지 못해
/// 모니터 키와 그때 모니터 영역을 함께 남긴다.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SavedMonitor {
    /// 모니터 키: `monitor:<장치 경로>`(Windows 모니터 장치) 또는 `uuid:<화면 UUID>`. 비면 모른다.
    pub id: String,
    /// 저장 때 그 모니터의 전체 영역(논리 픽셀).
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// 저장 때 창 배율(1.0 = 96dpi, 0 = 모름). 로그·진단용 — 자리 환산은 모니터 영역 비율로 한다
    /// (Windows 논리 좌표는 이미 모니터 배율로 나눈 값이라 배율이 바뀌면 그 모니터 논리 영역 크기가 바뀐다).
    pub scale: f32,
}

impl SavedMonitor {
    fn area(&self) -> Rect {
        Rect::new(self.x, self.y, self.width, self.height)
    }
}

/// 저장한 모니터를 지금 모니터 목록에서 키로 찾아, 저장 경계를 그 모니터의 **지금 자리**로 옮긴다.
///
/// - `keys[i]`는 `displays[i]`의 키 후보들(앞이 우선, 어느 하나만 같아도 같은 모니터).
/// - 모니터 영역 크기가 같으면 원점 차이만큼 평행 이동, 다르면(해상도·배율이 바뀜) 모니터 안 상대 위치를 비율로
///   옮긴다. 크기는 논리 픽셀이라 그대로 두고, 넘치면 [`fit_window_bounds`]가 줄인다.
/// - 키가 없거나 그 모니터가 지금 없으면 `None`(좌표만으로 판정 — 예전 동작).
pub fn reanchor_to_monitor(
    saved: Rect,
    monitor: &SavedMonitor,
    displays: &[DisplayInfo],
    keys: &[Vec<String>],
) -> Option<Rect> {
    if monitor.id.is_empty() || !saved.is_valid() {
        return None;
    }
    let idx = keys.iter().position(|k| k.iter().any(|k| *k == monitor.id))?;
    let to = displays.get(idx)?.bounds;
    let from = monitor.area();
    if !to.is_valid() || !from.is_valid() {
        return None;
    }
    let same = (to.width - from.width).abs() < 0.5 && (to.height - from.height).abs() < 0.5;
    let (fx, fy) = if same { (1.0, 1.0) } else { (to.width / from.width, to.height / from.height) };
    Some(Rect::new(
        to.x + (saved.x - from.x) * fx,
        to.y + (saved.y - from.y) * fy,
        saved.width,
        saved.height,
    ))
}

/// [`reanchor_to_monitor`](저장한 모니터가 있으면 그 자리로) 뒤 [`fit_window_bounds`].
///
/// 모니터를 찾아 옮긴 것은 복구가 아니라 '제자리'라서 `moved`는 옮긴 경계를 기준으로 본다(알림 없음).
pub fn fit_saved_window(
    saved: Option<Rect>,
    monitor: Option<&SavedMonitor>,
    maximized: bool,
    displays: &[DisplayInfo],
    keys: &[Vec<String>],
    primary: Option<usize>,
) -> Option<FitResult> {
    let anchored = match (saved, monitor) {
        (Some(s), Some(m)) => Some(reanchor_to_monitor(s, m, displays, keys).unwrap_or(s)),
        (s, _) => s,
    };
    fit_window_bounds(anchored, maximized, displays, primary)
}

/// 실행 중 판정(모니터가 바뀐 뒤): 지금 그려진 창이 충분히 보이면 `None`(OS 가 이미 옮겼거나 영향 없음),
/// 아니면 옮길 자리.
///
/// `actual`은 지금 화면의 창 경계(최대화면 최대화된 경계), `restore`는 복원 경계.
pub fn runtime_fit(
    actual: Rect,
    restore: Rect,
    maximized: bool,
    displays: &[DisplayInfo],
    primary: Option<usize>,
) -> Option<FitResult> {
    if displays.is_empty() || is_visible(&actual, displays) {
        return None;
    }
    let fit = fit_window_bounds(Some(restore), maximized, displays, primary)?;
    // 최대화 창의 복원 경계가 보이는 모니터에 있으면 fit 은 '안 옮김'이지만, 지금 그려진 창은 안 보이므로 옮긴다.
    Some(FitResult { moved: true, ..fit })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_os_already_moved_window_is_left_alone() {
        let d = [mon(0.0, 0.0, 1920.0, 1080.0)];
        let r = Rect::new(200.0, 100.0, 1200.0, 800.0);
        assert!(runtime_fit(r, r, false, &d, Some(0)).is_none());
    }

    #[test]
    fn runtime_window_on_removed_monitor_is_moved() {
        let d = [mon(0.0, 0.0, 1920.0, 1080.0)];
        let r = Rect::new(2300.0, 100.0, 1200.0, 800.0);
        let fit = runtime_fit(r, r, false, &d, Some(0)).unwrap();
        assert!(fit.moved);
        assert_eq!(fit.display, Some(0));
        assert!(is_visible(&fit.bounds, &d));
    }

    #[test]
    fn runtime_maximized_left_on_gone_monitor_is_remaximized() {
        // 최대화 창이 사라진 모니터 좌표에 남았다(복원 경계는 보이는 곳이어도 옮긴다)
        let d = [mon(0.0, 0.0, 1920.0, 1080.0)];
        let actual = Rect::new(1920.0, 0.0, 2560.0, 1392.0);
        let restore = Rect::new(100.0, 100.0, 1200.0, 800.0);
        let fit = runtime_fit(actual, restore, true, &d, Some(0)).unwrap();
        assert!(fit.maximized);
        assert_eq!(fit.display, Some(0));
        assert_eq!(fit.bounds, restore);
    }

    #[test]
    fn runtime_maximized_already_on_remaining_monitor_is_left_alone() {
        let d = [mon(0.0, 0.0, 1920.0, 1080.0)];
        let actual = Rect::new(0.0, 0.0, 1920.0, 1032.0);
        let restore = Rect::new(2300.0, 100.0, 1200.0, 800.0);
        assert!(runtime_fit(actual, restore, true, &d, Some(0)).is_none());
    }

    #[test]
    fn runtime_no_displays_does_nothing() {
        let r = Rect::new(0.0, 0.0, 800.0, 600.0);
        assert!(runtime_fit(r, r, false, &[], None).is_none());
    }

    fn mon(x: f32, y: f32, w: f32, h: f32) -> DisplayInfo {
        // 아래 48px 작업 표시줄
        DisplayInfo {
            bounds: Rect::new(x, y, w, h),
            work: Rect::new(x, y, w, h - 48.0),
        }
    }

    fn inside(r: &Rect, d: &DisplayInfo) -> bool {
        let a = d.area();
        r.x >= a.x - 0.01 && r.y >= a.y - 0.01 && r.right() <= a.right() + 0.01 && r.bottom() <= a.bottom() + 0.01
    }

    const LAPTOP: (f32, f32) = (1920.0, 1080.0);

    #[test]
    fn visible_window_is_kept() {
        let d = [mon(0.0, 0.0, LAPTOP.0, LAPTOP.1)];
        let saved = Rect::new(100.0, 80.0, 1200.0, 800.0);
        let r = fit_window_bounds(Some(saved), false, &d, Some(0)).unwrap();
        assert_eq!(r.bounds, saved);
        assert!(!r.moved);
        assert_eq!(r.display, Some(0));
    }

    #[test]
    fn partly_offscreen_but_title_grabbable_is_kept() {
        let d = [mon(0.0, 0.0, LAPTOP.0, LAPTOP.1)];
        // 오른쪽으로 많이 나갔지만 제목 표시줄 왼쪽 300px 이 보인다
        let saved = Rect::new(1620.0, 100.0, 1200.0, 800.0);
        let r = fit_window_bounds(Some(saved), false, &d, Some(0)).unwrap();
        assert_eq!(r.bounds, saved);
        assert!(!r.moved);
    }

    #[test]
    fn one_pixel_overlap_is_not_visible() {
        let d = [mon(0.0, 0.0, LAPTOP.0, LAPTOP.1)];
        let saved = Rect::new(1919.0, 100.0, 1200.0, 800.0);
        assert!(!is_visible(&saved, &d));
        let r = fit_window_bounds(Some(saved), false, &d, Some(0)).unwrap();
        assert!(r.moved);
        assert!(inside(&r.bounds, &d[0]));
        // 겹치니 자리를 끌어 넣는다(오른쪽 끝에 붙음)
        assert_eq!(r.bounds.right(), LAPTOP.0 - MARGIN);
    }

    #[test]
    fn title_bar_above_screen_is_not_visible() {
        let d = [mon(0.0, 0.0, LAPTOP.0, LAPTOP.1)];
        // 몸통은 보이지만 제목 표시줄이 화면 위로 나갔다
        let saved = Rect::new(100.0, -35.0, 1200.0, 800.0);
        let r = fit_window_bounds(Some(saved), false, &d, Some(0)).unwrap();
        assert!(r.moved);
        assert!(r.bounds.y >= 0.0);
        assert_eq!(r.bounds.x, 100.0);
    }

    #[test]
    fn title_bar_under_taskbar_is_not_visible() {
        let d = [mon(0.0, 0.0, LAPTOP.0, LAPTOP.1)];
        let saved = Rect::new(100.0, 1040.0, 1200.0, 800.0);
        let r = fit_window_bounds(Some(saved), false, &d, Some(0)).unwrap();
        assert!(r.moved);
        assert!(inside(&r.bounds, &d[0]));
    }

    #[test]
    fn second_monitor_removed_moves_to_remaining() {
        // 예전: 노트북(0,0) + 오른쪽 외부 모니터(1920,0) 2560×1440. 창은 외부 모니터에 있었다.
        let saved = Rect::new(2200.0, 200.0, 1600.0, 1000.0);
        let both = [mon(0.0, 0.0, LAPTOP.0, LAPTOP.1), mon(1920.0, 0.0, 2560.0, 1440.0)];
        let r = fit_window_bounds(Some(saved), false, &both, Some(0)).unwrap();
        assert_eq!(r.display, Some(1));
        assert!(!r.moved);
        // 외부 모니터를 뺐다
        let one = [mon(0.0, 0.0, LAPTOP.0, LAPTOP.1)];
        let r = fit_window_bounds(Some(saved), false, &one, Some(0)).unwrap();
        assert!(r.moved);
        assert_eq!(r.display, Some(0));
        assert!(inside(&r.bounds, &one[0]));
        // 폭은 들어가니 그대로, 높이는 작업 영역 − 여백으로 줄인다
        assert_eq!(r.bounds.width, 1600.0);
        assert_eq!(r.bounds.height, LAPTOP.1 - 48.0 - 2.0 * MARGIN);
    }

    #[test]
    fn large_saved_window_shrinks_to_small_monitor() {
        let saved = Rect::new(5000.0, 100.0, 2400.0, 1300.0);
        let d = [mon(0.0, 0.0, 1366.0, 768.0)];
        let r = fit_window_bounds(Some(saved), false, &d, Some(0)).unwrap();
        assert!(r.moved);
        assert_eq!(r.bounds.width, 1366.0 - 2.0 * MARGIN);
        assert_eq!(r.bounds.height, 720.0 - 2.0 * MARGIN);
        assert!(inside(&r.bounds, &d[0]));
    }

    #[test]
    fn visible_but_bigger_than_monitor_shrinks_in_place() {
        let d = [mon(0.0, 0.0, 1366.0, 768.0)];
        let saved = Rect::new(10.0, 10.0, 1900.0, 1000.0);
        let r = fit_window_bounds(Some(saved), false, &d, Some(0)).unwrap();
        assert!(r.moved);
        assert_eq!((r.bounds.width, r.bounds.height), (1366.0, 720.0));
        assert!(inside(&r.bounds, &d[0]));
    }

    #[test]
    fn minimum_size_is_kept() {
        let d = [mon(0.0, 0.0, LAPTOP.0, LAPTOP.1)];
        let saved = Rect::new(-9000.0, -9000.0, 300.0, 200.0);
        let r = fit_window_bounds(Some(saved), false, &d, Some(0)).unwrap();
        assert_eq!((r.bounds.width, r.bounds.height), MIN_SIZE);
        // 전혀 안 겹치니 가운데
        let a = d[0].area();
        assert_eq!(r.bounds.x, (a.width - MIN_SIZE.0) / 2.0);
    }

    #[test]
    fn tiny_monitor_uses_work_area() {
        let d = [mon(0.0, 0.0, 640.0, 480.0)];
        let saved = Rect::new(-3000.0, 0.0, 1000.0, 700.0);
        let r = fit_window_bounds(Some(saved), false, &d, Some(0)).unwrap();
        assert_eq!((r.bounds.width, r.bounds.height), (640.0, 432.0));
        assert!(inside(&r.bounds, &d[0]));
    }

    #[test]
    fn maximized_on_removed_monitor_goes_to_primary() {
        // 주 모니터가 오른쪽에 있고 왼쪽(음수 좌표) 모니터에서 최대화했었다. 남은 것: 주 + 위쪽 모니터.
        let saved = Rect::new(-2400.0, 100.0, 1600.0, 900.0);
        let d = [mon(0.0, -1080.0, LAPTOP.0, LAPTOP.1), mon(0.0, 0.0, 2560.0, 1440.0)];
        let r = fit_window_bounds(Some(saved), true, &d, Some(1)).unwrap();
        assert!(r.maximized);
        assert!(r.moved);
        assert_eq!(r.display, Some(1));
        assert!(inside(&r.bounds, &d[1]));
    }

    #[test]
    fn maximized_on_present_monitor_stays() {
        let d = [mon(0.0, 0.0, LAPTOP.0, LAPTOP.1), mon(-2560.0, 0.0, 2560.0, 1440.0)];
        let saved = Rect::new(-2400.0, 100.0, 1600.0, 900.0);
        let r = fit_window_bounds(Some(saved), true, &d, Some(0)).unwrap();
        assert!(r.maximized);
        assert!(!r.moved);
        assert_eq!(r.display, Some(1));
    }

    #[test]
    fn negative_coordinates_left_monitor_kept() {
        let d = [mon(-1920.0, 0.0, LAPTOP.0, LAPTOP.1), mon(0.0, 0.0, LAPTOP.0, LAPTOP.1)];
        let saved = Rect::new(-1700.0, 50.0, 1200.0, 800.0);
        let r = fit_window_bounds(Some(saved), false, &d, Some(1)).unwrap();
        assert!(!r.moved);
        assert_eq!(r.display, Some(0));
    }

    #[test]
    fn stacked_monitors_upper_removed() {
        // 위에 쌓인 모니터(y 음수)를 뺐다
        let saved = Rect::new(300.0, -900.0, 1200.0, 700.0);
        let d = [mon(0.0, 0.0, LAPTOP.0, LAPTOP.1)];
        let r = fit_window_bounds(Some(saved), false, &d, Some(0)).unwrap();
        assert!(r.moved);
        assert!(inside(&r.bounds, &d[0]));
    }

    #[test]
    fn nearest_monitor_is_chosen() {
        // 주 모니터는 가운데, 왼쪽·오른쪽 모니터. 창은 오른쪽 모니터 오른쪽 바깥에 있었다.
        let d = [
            mon(-1920.0, 0.0, LAPTOP.0, LAPTOP.1),
            mon(0.0, 0.0, LAPTOP.0, LAPTOP.1),
            mon(1920.0, 0.0, LAPTOP.0, LAPTOP.1),
        ];
        let saved = Rect::new(4500.0, 100.0, 1000.0, 700.0);
        let r = fit_window_bounds(Some(saved), false, &d, Some(1)).unwrap();
        assert_eq!(r.display, Some(2));
        assert!(inside(&r.bounds, &d[2]));
    }

    #[test]
    fn invalid_saved_values_fall_back_to_default() {
        let d = [mon(0.0, 0.0, LAPTOP.0, LAPTOP.1)];
        for bad in [
            Rect::new(f32::NAN, 0.0, 1000.0, 700.0),
            Rect::new(0.0, f32::INFINITY, 1000.0, 700.0),
            Rect::new(0.0, 0.0, 0.0, 700.0),
        ] {
            let r = fit_window_bounds(Some(bad), false, &d, Some(0)).unwrap();
            assert!(r.moved);
            assert!(r.bounds.is_valid());
            assert!(inside(&r.bounds, &d[0]));
        }
    }

    #[test]
    fn no_saved_value_centers_default_on_primary() {
        let d = [mon(-1920.0, 0.0, LAPTOP.0, LAPTOP.1), mon(0.0, 0.0, 1366.0, 768.0)];
        let r = fit_window_bounds(None, false, &d, Some(1)).unwrap();
        assert!(!r.moved);
        assert_eq!(r.display, Some(1));
        assert!(inside(&r.bounds, &d[1]));
        assert_eq!(r.bounds.width, 1366.0 - 2.0 * MARGIN);
    }

    #[test]
    fn no_displays_returns_none() {
        assert!(fit_window_bounds(Some(Rect::new(0.0, 0.0, 800.0, 600.0)), false, &[], None).is_none());
        let broken = [DisplayInfo {
            bounds: Rect::new(0.0, 0.0, 0.0, 0.0),
            work: Rect::new(0.0, 0.0, 0.0, 0.0),
        }];
        assert!(fit_window_bounds(None, false, &broken, Some(0)).is_none());
    }

    #[test]
    fn broken_display_entry_keeps_original_index() {
        let d = [
            DisplayInfo {
                bounds: Rect::new(0.0, 0.0, 0.0, 0.0),
                work: Rect::new(0.0, 0.0, 0.0, 0.0),
            },
            mon(0.0, 0.0, LAPTOP.0, LAPTOP.1),
        ];
        let r = fit_window_bounds(Some(Rect::new(-5000.0, 0.0, 1000.0, 700.0)), false, &d, Some(1)).unwrap();
        assert_eq!(r.display, Some(1));
    }

    #[test]
    fn primary_out_of_range_uses_first() {
        let d = [mon(0.0, 0.0, LAPTOP.0, LAPTOP.1)];
        let r = fit_window_bounds(Some(Rect::new(-5000.0, 0.0, 1000.0, 700.0)), true, &d, Some(7)).unwrap();
        assert_eq!(r.display, Some(0));
        assert!(r.maximized);
    }

    #[test]
    fn work_area_missing_uses_full_bounds() {
        let d = [DisplayInfo {
            bounds: Rect::new(0.0, 0.0, LAPTOP.0, LAPTOP.1),
            work: Rect::new(0.0, 0.0, 0.0, 0.0),
        }];
        let saved = Rect::new(100.0, 100.0, 1000.0, 700.0);
        let r = fit_window_bounds(Some(saved), false, &d, Some(0)).unwrap();
        assert_eq!(r.bounds, saved);
    }

    fn saved_on(id: &str, d: &DisplayInfo) -> SavedMonitor {
        let b = d.bounds;
        SavedMonitor { id: id.into(), x: b.x, y: b.y, width: b.width, height: b.height, scale: 1.0 }
    }

    fn keys(ids: &[&str]) -> Vec<Vec<String>> {
        ids.iter().map(|k| vec![(*k).to_string()]).collect()
    }

    #[test]
    fn same_monitor_moved_origin_is_reanchored() {
        // 외부 모니터 A 가 노트북 오른쪽(1920,0)에 있었는데 왼쪽(-2560,0)으로 옮겼다
        let before = mon(1920.0, 0.0, 2560.0, 1440.0);
        let m = saved_on("monitor:A", &before);
        let saved = Rect::new(2200.0, 200.0, 1200.0, 800.0);
        let now = [mon(0.0, 0.0, LAPTOP.0, LAPTOP.1), mon(-2560.0, 0.0, 2560.0, 1440.0)];
        let k = keys(&["monitor:L", "monitor:A"]);
        let r = fit_saved_window(Some(saved), Some(&m), false, &now, &k, Some(0)).unwrap();
        assert_eq!(r.display, Some(1));
        assert_eq!(r.bounds, Rect::new(-2560.0 + 280.0, 200.0, 1200.0, 800.0));
        assert!(!r.moved, "저장한 모니터의 제자리는 복구 알림 대상이 아니다");
        // 최대화도 그 모니터에서
        let r = fit_saved_window(Some(saved), Some(&m), true, &now, &k, Some(0)).unwrap();
        assert!(r.maximized);
        assert_eq!(r.display, Some(1));
    }

    #[test]
    fn same_coordinates_other_monitor_goes_to_the_saved_monitor() {
        // 두 모니터를 맞바꿨다: 같은 좌표(1920,0)에 이제 B 가 있고 A 는 (-1920,0)
        let a_before = mon(1920.0, 0.0, LAPTOP.0, LAPTOP.1);
        let m = saved_on("monitor:A", &a_before);
        let saved = Rect::new(2100.0, 100.0, 1000.0, 700.0);
        let now = [mon(0.0, 0.0, LAPTOP.0, LAPTOP.1), mon(1920.0, 0.0, LAPTOP.0, LAPTOP.1), mon(-1920.0, 0.0, LAPTOP.0, LAPTOP.1)];
        let k = keys(&["monitor:L", "monitor:B", "monitor:A"]);
        // 좌표만 보면 B(1번)에 그대로 열린다
        assert_eq!(fit_window_bounds(Some(saved), false, &now, Some(0)).unwrap().display, Some(1));
        let r = fit_saved_window(Some(saved), Some(&m), false, &now, &k, Some(0)).unwrap();
        assert_eq!(r.display, Some(2));
        assert_eq!(r.bounds, Rect::new(-1920.0 + 180.0, 100.0, 1000.0, 700.0));
    }

    #[test]
    fn missing_monitor_falls_back_to_coordinates() {
        let m = saved_on("monitor:GONE", &mon(1920.0, 0.0, 2560.0, 1440.0));
        let saved = Rect::new(2200.0, 200.0, 1600.0, 1000.0);
        let now = [mon(0.0, 0.0, LAPTOP.0, LAPTOP.1)];
        let k = keys(&["monitor:L"]);
        assert!(reanchor_to_monitor(saved, &m, &now, &k).is_none());
        let with = fit_saved_window(Some(saved), Some(&m), false, &now, &k, Some(0)).unwrap();
        let without = fit_window_bounds(Some(saved), false, &now, Some(0)).unwrap();
        assert_eq!(with, without);
        assert!(with.moved);
        // 키가 비었거나(예전 값) 모니터 정보가 없어도 예전 동작
        let empty = SavedMonitor::default();
        assert_eq!(fit_saved_window(Some(saved), Some(&empty), false, &now, &k, Some(0)).unwrap(), without);
        assert_eq!(fit_saved_window(Some(saved), None, false, &now, &k, Some(0)).unwrap(), without);
    }

    #[test]
    fn any_key_candidate_matches() {
        // 저장 때 장치 키를 못 얻어 uuid 로 남겼어도 지금 그 모니터의 두 번째 후보와 맞으면 같은 모니터
        let m = saved_on("uuid:1234", &mon(0.0, 0.0, LAPTOP.0, LAPTOP.1));
        let now = [mon(0.0, 0.0, LAPTOP.0, LAPTOP.1), mon(1920.0, 0.0, LAPTOP.0, LAPTOP.1)];
        let k = vec![vec!["monitor:X".to_string()], vec!["monitor:Y".to_string(), "uuid:1234".to_string()]];
        let r = reanchor_to_monitor(Rect::new(100.0, 100.0, 800.0, 600.0), &m, &now, &k).unwrap();
        assert_eq!((r.x, r.y), (2020.0, 100.0));
    }

    #[test]
    fn resolution_or_scale_change_keeps_relative_position() {
        // 같은 모니터가 100% 2560×1440 → 150%(논리 1706.67×960): 모니터 안 상대 위치를 비율로, 크기는 논리 그대로
        let m = saved_on("monitor:A", &mon(0.0, 0.0, 2560.0, 1440.0));
        let saved = Rect::new(1280.0, 720.0, 900.0, 600.0);
        let now = [mon(0.0, 0.0, 2560.0 / 1.5, 1440.0 / 1.5)];
        let k = keys(&["monitor:A"]);
        let a = reanchor_to_monitor(saved, &m, &now, &k).unwrap();
        assert!((a.x - 2560.0 / 3.0).abs() < 0.01 && (a.y - 480.0).abs() < 0.01, "{a:?}");
        assert_eq!((a.width, a.height), (900.0, 600.0));
        let r = fit_saved_window(Some(saved), Some(&m), false, &now, &k, Some(0)).unwrap();
        assert_eq!(r.display, Some(0));
        assert!(is_visible(&r.bounds, &now));
    }

    #[test]
    fn result_is_stable_on_second_pass() {
        // 한 번 맞춘 결과를 다시 넣으면 그대로(시작 때 옮긴 뒤 실행 중 검사가 다시 옮기지 않는다)
        let d = [mon(0.0, 0.0, 1366.0, 768.0)];
        for saved in [
            Rect::new(5000.0, 100.0, 2400.0, 1300.0),
            Rect::new(1365.0, 300.0, 900.0, 600.0),
            Rect::new(10.0, -30.0, 900.0, 600.0),
        ] {
            let first = fit_window_bounds(Some(saved), false, &d, Some(0)).unwrap();
            let second = fit_window_bounds(Some(first.bounds), false, &d, Some(0)).unwrap();
            assert!(!second.moved, "{saved:?} → {first:?} → {second:?}");
        }
    }
}
