//! 창 위치 복구의 GPUI 쪽: 시작 때 저장 위치를 지금 모니터에 맞추고, 실행 중 모니터가 빠지면 주 창을 옮긴다.
//! 판정은 모두 툴킷 독립 [`crate::window_fit`]이 한다.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::*;

use crate::prefs::shell_prefs;
use crate::window_fit::{self, DisplayInfo, FitResult, Rect, SavedMonitor};

/// 모니터 이벤트가 잇따라 와도 마지막 상태로 한 번만 본다(OS 가 먼저 창을 옮길 시간도 준다).
const DISPLAY_DEBOUNCE: Duration = Duration::from_millis(800);

fn rect_of(b: &Bounds<Pixels>) -> Rect {
    Rect::new(b.origin.x.as_f32(), b.origin.y.as_f32(), b.size.width.as_f32(), b.size.height.as_f32())
}

fn bounds_of(r: &Rect) -> Bounds<Pixels> {
    Bounds { origin: point(px(r.x), px(r.y)), size: size(px(r.width), px(r.height)) }
}

/// 모니터 키 후보(앞이 우선): 모니터 장치 키(Windows, 포크 `PlatformDisplay::monitor_key`) → 화면 UUID.
/// `DisplayId`는 연결이 바뀔 때마다 달라져(Windows 는 HMONITOR) 저장하지 않는다.
fn display_keys(d: &dyn PlatformDisplay) -> Vec<String> {
    let mut keys = Vec::with_capacity(2);
    if let Some(k) = d.monitor_key().filter(|k| !k.is_empty()) {
        keys.push(format!("monitor:{k}"));
    }
    if let Ok(u) = d.uuid() {
        keys.push(format!("uuid:{u}"));
    }
    keys
}

/// 지금 모니터 목록(판정용 정보, 모니터 ID, 모니터 키 후보, 주 모니터 번호).
fn displays(cx: &App) -> (Vec<DisplayInfo>, Vec<DisplayId>, Vec<Vec<String>>, Option<usize>) {
    let list = cx.displays();
    let primary = cx.primary_display().map(|p| p.id());
    let infos = list
        .iter()
        .map(|d| DisplayInfo { bounds: rect_of(&d.bounds()), work: rect_of(&d.visible_bounds()) })
        .collect();
    let ids: Vec<DisplayId> = list.iter().map(|d| d.id()).collect();
    let keys = list.iter().map(|d| display_keys(d.as_ref())).collect();
    let primary = primary.and_then(|p| ids.iter().position(|id| *id == p));
    (infos, ids, keys, primary)
}

/// 창이 지금 있는 모니터(설정에 창 경계와 함께 남긴다). 모니터를 모르거나 키가 없으면 `None`.
pub fn current_monitor(window: &Window, cx: &App) -> Option<SavedMonitor> {
    let d = window.display(cx)?;
    let id = display_keys(d.as_ref()).into_iter().next()?;
    let b = rect_of(&d.bounds());
    Some(SavedMonitor { id, x: b.x, y: b.y, width: b.width, height: b.height, scale: window.scale_factor() })
}

/// 명령줄(`--size`·`--pos`·`--monitor`)이 준 창 자리. **이번 실행에만** 쓰고 설정에 적지 않는다(저장해 둔 창 자리를 덮지 않게).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowOverride {
    /// 창 크기(논리 픽셀).
    pub size: Option<(f32, f32)>,
    /// 창 위치(논리 픽셀, 모니터 좌표계).
    pub pos: Option<(f32, f32)>,
    /// 창을 둘 모니터 번호(1부터, [`App::displays`] 차례).
    pub monitor: Option<u32>,
}

impl Global for WindowOverride {}

/// 명령줄이 준 창 자리를 이번 실행에 적용하도록 둔다(주 창을 열기 **전에** 부른다). 셋 다 비면 아무것도 하지 않는다.
pub fn set_window_override(cx: &mut App, o: WindowOverride) {
    if o.size.is_some() || o.pos.is_some() || o.monitor.is_some() {
        cx.set_global(o);
    }
}

/// 지금 적용 중인 명령줄 창 자리.
pub(crate) fn window_override(cx: &App) -> Option<WindowOverride> {
    cx.try_global::<WindowOverride>().copied()
}

/// 명령줄 창 자리 → 저장 위치처럼 쓸 사각형. `base` 는 저장해 둔 값, `work` 는 고른 모니터(없으면 주 모니터)의 작업 영역.
/// 크기는 명령줄 > 저장값 > 기본, 위치는 명령줄 > (모니터를 골랐으면 그 가운데) > 저장값 > 작업 영역 가운데.
pub(crate) fn override_rect(o: &WindowOverride, base: Option<Rect>, work: Option<Rect>) -> Rect {
    let (w, h) = o.size.or(base.map(|r| (r.width, r.height))).unwrap_or(window_fit::DEFAULT_SIZE);
    let centered = |a: &Rect| (a.x + (a.width - w) / 2.0, a.y + (a.height - h) / 2.0);
    let (x, y) = match (o.pos, o.monitor, base, work) {
        (Some(p), _, _, _) => p,
        (None, Some(_), _, Some(a)) => centered(&a),
        (None, None, Some(b), _) => (b.x, b.y),
        (None, _, None, Some(a)) => centered(&a),
        (None, _, Some(b), None) => (b.x, b.y),
        (None, _, None, None) => (0.0, 0.0),
    };
    Rect::new(x, y, w, h)
}

/// 주 창을 열 때의 자리.
pub(crate) struct InitialPlacement {
    pub bounds: WindowBounds,
    /// 창을 둘 모니터(그 모니터 배율로 논리 좌표를 되돌린다).
    pub display: Option<DisplayId>,
    /// 저장 위치가 지금 모니터 구성에서 보이지 않아 옮겼다.
    pub recovered: bool,
}

fn to_window_bounds(fit: &FitResult) -> WindowBounds {
    let b = bounds_of(&fit.bounds);
    if fit.maximized { WindowBounds::Maximized(b) } else { WindowBounds::Windowed(b) }
}

/// 저장된 창 위치를 지금 모니터에 맞춘 시작 자리.
pub(crate) fn initial_placement(cx: &App) -> InitialPlacement {
    let w = &shell_prefs(cx).window;
    let (infos, ids, keys, primary) = displays(cx);
    let over = window_override(cx);
    // 저장한 모니터가 지금 있으면 그 모니터의 지금 자리로 옮긴 값을 저장 위치로 본다(모니터 배치를 바꿨어도 제자리).
    let saved_rect = w.saved_rect().map(|r| {
        w.monitor
            .as_ref()
            .and_then(|m| {
                let a = window_fit::reanchor_to_monitor(r, m, &infos, &keys)?;
                if a != r {
                    log::info!("창 위치: 저장한 모니터({}, 배율 {}) 자리로 {:?} → {:?}", m.id, m.scale, r, a);
                }
                Some(a)
            })
            .unwrap_or(r)
    });
    let saved = match over {
        Some(o) => {
            // 고른 모니터(없는 번호면 주 모니터)의 작업 영역
            let pick = o.monitor.and_then(|n| (n as usize).checked_sub(1)).filter(|&i| i < infos.len()).or(primary);
            let work = pick.and_then(|i| infos.get(i)).map(|d| if d.work.is_valid() { d.work } else { d.bounds });
            if o.monitor.is_some() && o.monitor.and_then(|n| (n as usize).checked_sub(1)).is_none_or(|i| i >= infos.len()) {
                log::warn!("--monitor {:?}: 그런 모니터가 없다(모니터 {}개) — 무시", o.monitor, infos.len());
            }
            Some(override_rect(&o, saved_rect, work))
        }
        None => saved_rect,
    };
    // 기억 끔: 저장 값이 있어도 최대화도 쓰지 않는다(기본 크기·가운데). 명령줄로 크기를 정했으면 최대화하지 않는다
    let maximized = w.maximized && w.remember && !over.is_some_and(|o| o.size.is_some());
    match window_fit::fit_window_bounds(saved, maximized, &infos, primary) {
        Some(fit) => {
            if fit.moved {
                log::info!(
                    "창 위치 복구: 저장 {:?}(최대화 {}) → {:?}(모니터 {:?})",
                    saved,
                    maximized,
                    fit.bounds,
                    fit.display
                );
            }
            InitialPlacement {
                bounds: to_window_bounds(&fit),
                display: fit.display.and_then(|i| ids.get(i).copied()),
                recovered: fit.moved && saved.is_some(),
            }
        }
        // 모니터를 하나도 모른다: 툴킷 기본(가운데).
        None => InitialPlacement {
            bounds: WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(window_fit::DEFAULT_SIZE.0), px(window_fit::DEFAULT_SIZE.1)),
                cx,
            )),
            display: None,
            recovered: false,
        },
    }
}

/// 보조 창(쿼리 빌더 등, docs/53)의 시작 자리: 저장 위치가 있으면 주 창과 같은 규칙([`window_fit::fit_window_bounds`])으로
/// 지금 모니터에 맞추고, 없으면 주 모니터 가운데 `default` 크기(작업 영역보다 크면 줄인다). 돌려준 값: (경계, 모니터, 복구했는가).
/// `monitor`는 저장 때 창이 있던 모니터([`current_monitor`]) — 지금 있으면 그 모니터의 지금 자리로 옮겨 맞춘다.
pub fn placement_for(
    saved: Option<Rect>,
    monitor: Option<&SavedMonitor>,
    maximized: bool,
    default: (f32, f32),
    cx: &App,
) -> (WindowBounds, Option<DisplayId>, bool) {
    let (infos, ids, keys, primary) = displays(cx);
    if saved.is_some()
        && let Some(fit) = window_fit::fit_saved_window(saved, monitor, maximized, &infos, &keys, primary)
    {
        return (to_window_bounds(&fit), fit.display.and_then(|i| ids.get(i).copied()), fit.moved);
    }
    let area = primary.and_then(|p| infos.get(p)).map(|d| if d.work.is_valid() { d.work } else { d.bounds });
    let (w, h) = match area {
        Some(a) => (default.0.min(a.width - 2.0 * window_fit::MARGIN).max(window_fit::MIN_SIZE.0), default.1.min(a.height - 2.0 * window_fit::MARGIN).max(window_fit::MIN_SIZE.1)),
        None => default,
    };
    (WindowBounds::Windowed(Bounds::centered(None, size(px(w), px(h)), cx)), None, false)
}

/// 보조 창도 모니터가 빠지면 보이는 곳으로 옮긴다(주 창과 같은 판정·알림). 돌려준 구독을 창 수명 동안 쥔다.
pub fn watch_window_displays(window: AnyWindowHandle, cx: &mut App) -> Subscription {
    watch_displays(window, cx)
}

/// 실행 중 모니터가 바뀌면(연결·해제·해상도) 주 창이 여전히 보이는지 보고, 아니면 옮긴다.
/// 돌려준 구독을 창 수명 동안 쥐고 있어야 한다.
pub(crate) fn watch_displays(window: AnyWindowHandle, cx: &mut App) -> Subscription {
    let generation = Rc::new(Cell::new(0u64));
    cx.observe_displays(move |_event, cx| {
        let my = generation.get().wrapping_add(1);
        generation.set(my);
        let generation = generation.clone();
        cx.spawn(async move |cx| {
            cx.background_executor().timer(DISPLAY_DEBOUNCE).await;
            if generation.get() != my {
                return; // 더 새 이벤트가 있다
            }
            let _ = cx.update(|cx| recheck(window, cx));
        })
        .detach();
    })
}

fn recheck(handle: AnyWindowHandle, cx: &mut App) {
    let (infos, ids, _, primary) = displays(cx);
    let _ = handle.update(cx, |_, window, cx| {
        // 최소화·숨김 창은 좌표가 의미 없다(Windows 는 -32000). 복원할 때 OS 가 다시 맞춘다.
        if window.visibility() != WindowVisibility::Visible || window.is_fullscreen() {
            return;
        }
        let (restore, maximized) = match window.window_bounds() {
            WindowBounds::Windowed(b) => (b, false),
            WindowBounds::Maximized(b) => (b, true),
            WindowBounds::Fullscreen(_) => return,
        };
        let actual = rect_of(&window.bounds());
        let Some(fit) = window_fit::runtime_fit(actual, rect_of(&restore), maximized, &infos, primary) else {
            return;
        };
        log::info!(
            "창 위치 복구(모니터 변경): 지금 {:?} → {:?}(최대화 {}, 모니터 {:?})",
            actual,
            fit.bounds,
            fit.maximized,
            fit.display
        );
        let display = fit.display.and_then(|i| ids.get(i).copied());
        window.set_window_bounds(to_window_bounds(&fit), display);
        notify_moved(window, cx);
    });
}

/// "창을 지금 화면으로 옮겼습니다" 알림 한 줄.
pub(crate) fn notify_moved(window: &mut Window, cx: &mut App) {
    use gpui_kit::component::WindowExt as _;
    let msg = lumi_i18n::t!("shell.window.recovered");
    window.push_notification(gpui_kit::component::notification::Notification::info(msg), cx);
}

#[cfg(test)]
mod override_tests {
    use core::prelude::v1::test;

    use super::*;

    const WORK2: Rect = Rect::new(2560.0, -79.0, 2560.0, 1392.0);

    #[test]
    fn size_comes_from_the_command_line_then_saved_then_default() {
        let saved = Some(Rect::new(10.0, 20.0, 900.0, 700.0));
        let o = WindowOverride { size: Some((1024.0, 768.0)), ..Default::default() };
        let r = override_rect(&o, saved, Some(WORK2));
        assert_eq!((r.width, r.height), (1024.0, 768.0));
        // 위치는 저장값을 그대로(모니터를 고르지 않았으니)
        assert_eq!((r.x, r.y), (10.0, 20.0));
        let none = override_rect(&WindowOverride { pos: Some((5.0, 6.0)), ..Default::default() }, saved, None);
        assert_eq!((none.width, none.height, none.x, none.y), (900.0, 700.0, 5.0, 6.0));
        let def = override_rect(&WindowOverride { pos: Some((0.0, 0.0)), ..Default::default() }, None, None);
        assert_eq!((def.width, def.height), window_fit::DEFAULT_SIZE);
    }

    #[test]
    fn monitor_centers_the_window_unless_a_position_is_given() {
        let o = WindowOverride { size: Some((1000.0, 700.0)), monitor: Some(1), ..Default::default() };
        let r = override_rect(&o, Some(Rect::new(1.0, 2.0, 3.0, 4.0)), Some(WORK2));
        assert_eq!((r.x, r.y), (2560.0 + 780.0, -79.0 + 346.0));
        let with_pos = WindowOverride { pos: Some((2600.0, 0.0)), ..o };
        let r = override_rect(&with_pos, None, Some(WORK2));
        assert_eq!((r.x, r.y), (2600.0, 0.0), "--pos 가 모니터 가운데보다 앞선다");
        // 저장값도 모니터도 없으면 작업 영역 가운데
        let r = override_rect(&WindowOverride { size: Some((1000.0, 700.0)), ..Default::default() }, None, Some(WORK2));
        assert_eq!((r.x, r.y), (2560.0 + 780.0, -79.0 + 346.0));
    }

    #[test]
    fn empty_override_is_not_installed() {
        assert_eq!(WindowOverride::default(), WindowOverride { size: None, pos: None, monitor: None });
    }
}
