//! lumiStudio: 새 파일 (2026-10-30) — `PlatformWindow::set_window_bounds`의 Windows 구현(창 위치 복구).
//!
//! 셸이 모니터가 빠져 창이 사라졌을 때 보이는 곳으로 옮기는 데 쓴다. 저장·복원과 같은 길
//! (`WINDOWPLACEMENT.rcNormalPosition`, 작업 영역 좌표)을 써서 GPUI 가 저장하는 값과 어긋나지 않게 한다.
//!
//! - 논리 경계는 **대상 모니터 배율**로 기기 픽셀로 바꾼다(창 열기 `retrieve_window_placement`와 같은 규칙).
//! - 배율이 다른 모니터로 옮기면 OS 가 `WM_DPICHANGED`로 제안 RECT 를 적용해 크기를 바꾸므로,
//!   같은 배치를 한 번 더 건다(두 번째는 이미 대상 배율이라 그대로 맞는다).
//! - 최대화: 보통 상태로 대상 모니터에 옮긴 뒤 최대화한다(최대화는 복원 경계가 있는 모니터에서 된다).
//! - 최소화된 창은 보이게 하지 않고 복원 경계만 바꾼다. 전체 화면 창은 건드리지 않는다.
//! - 활성화하지 않는다(`SW_SHOWNOACTIVATE`). 다만 최대화(`SW_SHOWMAXIMIZED`)는 OS 가 활성화할 수 있다.
//!
//! 이 PC 에서는 컴파일과 셸 단위 시험만 했다. 실제 모니터 해제·배율이 다른 모니터 이동은 수동 확인 몫이다.

use super::*;

pub(super) fn set_window_bounds(
    inner: &Rc<WindowsWindowInner>,
    bounds: WindowBounds,
    display: Option<DisplayId>,
) {
    let (logical, maximize) = match bounds {
        WindowBounds::Windowed(b) => (b, false),
        WindowBounds::Maximized(b) => (b, true),
        // 전체 화면은 다루지 않는다(복원 경계는 GPUI 가 따로 쥔다).
        WindowBounds::Fullscreen(_) => return,
    };
    if inner.state.is_fullscreen() {
        return;
    }
    let target = display
        .and_then(WindowsDisplay::new)
        .unwrap_or_else(|| inner.state.display.get());
    let device = logical.to_device_pixels(target.scale_factor());
    let this = inner.clone();
    inner
        .executor
        .spawn(async move {
            // 복원 경계와 표시 상태를 한 번 건다.
            let apply = |show: SHOW_WINDOW_CMD| -> Result<()> {
                let rect = calculate_window_rect(device, &this.state.border_offset);
                let mut placement = WINDOWPLACEMENT {
                    length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                unsafe { GetWindowPlacement(this.hwnd, &mut placement) }
                    .context("failed to get window placement")?;
                placement.rcNormalPosition = rect;
                placement.showCmd = show.0 as u32;
                unsafe { SetWindowPlacement(this.hwnd, &placement) }
                    .context("failed to set window placement")?;
                Ok(())
            };
            let minimized = unsafe { IsIconic(this.hwnd) }.as_bool();
            if minimized {
                // 복원할 때 대상 자리에 나타나게만 한다. 최대화로 복원할지는 표시를 건드린다.
                let mut placement = WINDOWPLACEMENT {
                    length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                if unsafe { GetWindowPlacement(this.hwnd, &mut placement) }.is_ok() {
                    placement.rcNormalPosition =
                        calculate_window_rect(device, &this.state.border_offset);
                    if maximize {
                        placement.flags |= WPF_RESTORETOMAXIMIZED;
                    } else {
                        placement.flags &= !WPF_RESTORETOMAXIMIZED;
                    }
                    unsafe { SetWindowPlacement(this.hwnd, &placement) }
                        .context("failed to set window placement")
                        .log_err();
                }
                return;
            }
            // 보통 상태로 대상 모니터에 놓는다(배율이 바뀌면 이 안에서 WM_DPICHANGED 가 처리된다) → 다시 정확히.
            apply(SW_SHOWNOACTIVATE).log_err();
            apply(SW_SHOWNOACTIVATE).log_err();
            if maximize {
                apply(SW_SHOWMAXIMIZED).log_err();
            }
        })
        .detach();
}
