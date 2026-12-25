//! lumiStudio 추가 파일 (2026-11-05): 대화상자 제목 줄 끌기 이동.
//!
//! 대화상자는 OS 창이 아니라 앱 창 안 오버레이라서 캡션바처럼 끌어 옮길 수 없었다. 제목(`DialogTitle`)을 누르고 끌면
//! 그 대화상자의 위치만 바뀐다(크기·레이아웃은 그대로, `Dialog` 가 위치 점에 오프셋을 더한다).
//!
//! - 상태는 층(`layer_ix`)마다 한 칸이고 앱 전역([`DialogDrags`])에 둔다. 대화상자는 `RenderOnce` 라 그릴 때마다 새로 만들어지므로
//!   위치를 거기 둘 수 없다. 같은 층에 **다른 대화상자**가 열리면(초점 핸들이 다르면) 위치를 버리고 기본 위치로 간다(위치 기억 없음).
//! - 끌기 시작은 제목 줄의 마우스 누르기([`begin`]), 이동·끝은 대화상자 바깥 층(창 전체를 덮는 `div`)의 마우스 이동·떼기에서 받는다
//!   ([`on_move`]·[`end`]) — 포인터가 제목 줄 밖으로 나가도 계속 따라온다. 누른 단추가 없으면(창 밖에서 뗐을 때) 끝낸다.
//! - 위치는 창 안에 머물게 제한한다(`Positioner` 도 대화상자를 뷰포트 안으로 끌어 넣는다 — 여기서 먼저 제한해 포인터를 반대로 움직일
//!   때 끈적이지 않게 한다). 제목 줄은 늘 보인다.
//! - 끌기를 시작하지 않는 곳: 제목 줄 안의 단추·입력(그 요소가 마우스 누르기를 먼저 처리해 전파를 멈춘다) — 닫기 ×는 제목 줄 밖(절대 위치)이다.

use gpui::{App, FocusHandle, Global, WeakFocusHandle, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Size, Window, point, px};

use crate::root::WindowState;

/// 제목 줄이 창 안에 남아 있어야 하는 높이(아래쪽 한계 계산용).
const TITLE_VISIBLE: f32 = 48.;

/// 층마다의 끌기 상태.
#[derive(Clone, Debug, Default)]
struct DragState {
    /// 이 상태를 쓰는 대화상자(초점 핸들, 약한 참조). 다르면 새 대화상자라 위치를 버린다.
    owner: Option<WeakFocusHandle>,
    /// 기본 위치에서 옮긴 만큼.
    offset: Point<Pixels>,
    /// 끌고 있는 중이면 (누른 지점, 그때의 오프셋).
    grab: Option<(Point<Pixels>, Point<Pixels>)>,
}

/// 앱 전역 끌기 상태(층 번호 = 인덱스).
#[derive(Default)]
pub(crate) struct DialogDrags {
    layers: Vec<DragState>,
}

impl Global for DialogDrags {}

impl DialogDrags {
    fn layer_mut(&mut self, layer: usize) -> &mut DragState {
        if self.layers.len() <= layer {
            self.layers.resize_with(layer + 1, DragState::default);
        }
        &mut self.layers[layer]
    }
}

/// 위치를 제한하는 값(그리기 때 계산해 이동 처리기에 넘긴다).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Limits {
    pub min: Point<Pixels>,
    pub max: Point<Pixels>,
}

impl Limits {
    /// 기본 위치 (`base_x`, `base_y`)·폭·뷰포트·여백에서 오프셋 한계를 계산한다.
    /// 가로는 대화상자 전체가 여백 안에 들어오게, 세로는 위쪽은 여백까지·아래쪽은 제목 줄 한 줄이 보이는 곳까지.
    pub(crate) fn new(base_x: Pixels, base_y: Pixels, width: Pixels, view: Size<Pixels>, margin: Pixels) -> Self {
        let min_x = margin - base_x;
        let max_x = (view.width - width - margin - base_x).max(min_x);
        let min_y = margin - base_y;
        let max_y = (view.height - px(TITLE_VISIBLE) - base_y).max(min_y);
        Self { min: point(min_x, min_y), max: point(max_x, max_y) }
    }

    pub(crate) fn clamp(self, p: Point<Pixels>) -> Point<Pixels> {
        point(p.x.max(self.min.x).min(self.max.x), p.y.max(self.min.y).min(self.max.y))
    }
}

/// 지금 이 층 대화상자의 오프셋(다른 대화상자가 열려 있던 층이면 버리고 0).
pub(crate) fn offset(layer: usize, owner: &FocusHandle, limits: Limits, cx: &mut App) -> Point<Pixels> {
    if !cx.has_global::<DialogDrags>() {
        cx.set_global(DialogDrags::default());
    }
    let state = cx.global_mut::<DialogDrags>().layer_mut(layer);
    if state.owner.as_ref().is_none_or(|w| w != owner) {
        *state = DragState { owner: Some(owner.downgrade()), ..DragState::default() };
    }
    // 창이 줄어 한계가 바뀌었으면 안으로 당긴다(저장 값은 그대로 두고 쓸 때만 제한)
    limits.clamp(state.offset)
}

/// 제목 줄 마우스 누르기: 가장 위 대화상자의 끌기를 시작한다. 왼쪽 단추만.
pub(crate) fn begin(event: &MouseDownEvent, window: &mut Window, cx: &mut App) {
    if event.button != MouseButton::Left {
        return;
    }
    let layers = WindowState::read(window, cx).active_dialogs.len();
    let Some(top) = layers.checked_sub(1) else { return };
    if !cx.has_global::<DialogDrags>() {
        return;
    }
    let state = cx.global_mut::<DialogDrags>().layer_mut(top);
    state.grab = Some((event.position, state.offset));
    // 제목 글자가 선택되거나 바깥 누르기 처리로 번지지 않게 한다
    cx.stop_propagation();
}

/// 마우스 이동(대화상자 바깥 층): 끌고 있으면 오프셋을 갱신하고 다시 그리게 한다.
pub(crate) fn on_move(layer: usize, event: &MouseMoveEvent, limits: Limits, window: &mut Window, cx: &mut App) {
    if !cx.has_global::<DialogDrags>() {
        return;
    }
    let state = cx.global_mut::<DialogDrags>().layer_mut(layer);
    let Some((from, start)) = state.grab else { return };
    // 단추를 놓은 뒤(창 밖에서 떼었을 수 있다)에는 끌기를 끝낸다
    if event.pressed_button != Some(MouseButton::Left) {
        state.grab = None;
        return;
    }
    let next = limits.clamp(point(start.x + (event.position.x - from.x), start.y + (event.position.y - from.y)));
    if next != state.offset {
        state.offset = next;
        window.refresh();
    }
}

/// 마우스 떼기: 끌기를 끝낸다(위치는 그대로).
pub(crate) fn end(layer: usize, cx: &mut App) {
    if cx.has_global::<DialogDrags>() {
        cx.global_mut::<DialogDrags>().layer_mut(layer).grab = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(w: f32, h: f32) -> Size<Pixels> {
        gpui::size(px(w), px(h))
    }

    #[test]
    fn limits_keep_the_dialog_inside_the_window_and_the_title_visible() {
        // 뷰포트 1000×800, 폭 400 → 기본 x = 300, 기본 y = 80, 여백 16
        let l = Limits::new(px(300.), px(80.), px(400.), size(1000., 800.), px(16.));
        assert_eq!(l.min, point(px(16. - 300.), px(16. - 80.)));
        assert_eq!(l.max.x, px(1000. - 400. - 16. - 300.));
        assert_eq!(l.max.y, px(800. - TITLE_VISIBLE - 80.));
        // 한계 밖은 안으로
        assert_eq!(l.clamp(point(px(-9999.), px(-9999.))), l.min);
        assert_eq!(l.clamp(point(px(9999.), px(9999.))), l.max);
        // 안쪽은 그대로
        assert_eq!(l.clamp(point(px(10.), px(-5.))), point(px(10.), px(-5.)));
    }

    #[test]
    fn limits_never_invert_when_the_dialog_is_wider_than_the_window() {
        let l = Limits::new(px(0.), px(10.), px(900.), size(500., 300.), px(16.));
        assert!(l.min.x <= l.max.x && l.min.y <= l.max.y);
    }
}
