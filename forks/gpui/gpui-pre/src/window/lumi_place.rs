//! lumiStudio: 새 파일 (2026-10-30) — 창을 다른 자리·모니터로 옮기는 공개 API(창 위치 복구).
//!
//! 원본 GPUI 에는 열린 창을 옮기는 공개 함수가 없다(`resize`는 크기만). 셸이 모니터가 빠져
//! 창이 사라졌을 때 보이는 곳으로 옮기는 데 쓴다. 실제 동작은 백엔드의
//! [`PlatformWindow::set_window_bounds`](crate::PlatformWindow::set_window_bounds)가 하고,
//! 구현하지 않은 백엔드(macOS·Linux·웹·시험)에서는 아무 일도 없다.

use crate::{DisplayId, Window, WindowBounds};

impl Window {
    /// 창을 `bounds`(논리 픽셀, `display` 모니터 배율 기준)로 옮긴다. `Maximized(b)`면 그 모니터에서
    /// 최대화하고 복원 경계를 `b`로 둔다. `display`가 `None`이면 지금 모니터 배율로 본다.
    /// 옮기기는 비동기로 일어나고, 끝나면 평소처럼 창 경계 관찰자가 불린다.
    pub fn set_window_bounds(&self, bounds: WindowBounds, display: Option<DisplayId>) {
        self.platform_window.set_window_bounds(bounds, display);
    }
}
