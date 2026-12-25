// lumiStudio: 새 파일 (2026-11-07) — 미니맵 닫기 단추(옵트인: 앱이 처리기를 걸 때만 띠 오른쪽 위에 그린다, minimap.rs)
//! 미니맵 닫기 단추.
//!
//! - 앱이 [`InputBaseState::set_minimap_close_handler`]로 처리기를 걸었을 때만 미니맵 띠 **오른쪽 위**에 작은 단추
//!   (`icons/x.svg`)를 그린다. 기본은 처리기 없음 — 단추가 없고 미니맵은 예전 그대로다.
//! - 모양: 평소에는 아이콘만 흐리게(미니맵을 가리지 않게), 미니맵 띠 위에 마우스가 오면 편집기 바탕 판 위에 또렷하게,
//!   단추 위에 오면 일반 호버 바탕(지우기가 아니라 닫기라 위험 색을 쓰지 않는다). 커서는 화살표.
//! - 크기는 UI 글꼴(rem) 비례: 상자 rem × 1.35(13px UI → 약 20px), 아이콘 rem × 0.8(약 12px), 띠 가장자리 여백은 상자의 15%.
//! - 단추 위 왼쪽 누르기는 단추만 반응한다(미니맵 이동·슬라이더 잡기 없음). 오른쪽 누르기는 단추가 받지 않아 미니맵
//!   영역 메뉴(region_hit.rs `EditorRegion::Minimap`) 그대로다.
//! - 처리기는 다음 틈(`window.defer`)에 불린다 — 처리기가 이 편집기를 다시 고쳐도(미니맵 끄기) 빌림이 겹치지 않는다.

use std::rc::Rc;

use gpui::{
    AnyElement, AnyView, App, Bounds, CursorStyle, Hsla, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Pixels, StatefulInteractiveElement as _, Styled as _, TransformationMatrix, Window, canvas, div,
    point, size,
};

use super::super::{InputBaseState, InputModeKind};

/// 단추 아이콘(자산 경로).
const CLOSE_ICON: &str = "icons/x.svg";
/// 단추 상자 크기(UI 글꼴 rem 배수).
const BUTTON_IN_REMS: f32 = 1.35;
/// 아이콘 크기(rem 배수).
const ICON_IN_REMS: f32 = 0.8;
/// 띠 가장자리와 단추 사이 여백(상자 크기 배수).
const MARGIN_IN_BUTTONS: f32 = 0.15;
/// 평소(띠 밖) 아이콘 불투명도.
const IDLE_OPACITY: f32 = 0.35;
/// 띠 위에 마우스가 있을 때 아이콘 불투명도.
const HOVER_OPACITY: f32 = 0.9;

/// 닫기 단추를 눌렀을 때(앱: 보통 미니맵 끄기 명령).
pub type MinimapCloseHandler = Rc<dyn Fn(&mut Window, &mut App)>;
/// 닫기 단추 툴팁(앱 테마로 만든 뷰).
pub type MinimapCloseTooltip = Rc<dyn Fn(&mut Window, &mut App) -> AnyView>;

/// 편집기가 쥔 닫기 단추 설정.
#[derive(Clone, Default)]
pub(crate) struct MinimapClose {
    handler: Option<MinimapCloseHandler>,
    tooltip: Option<MinimapCloseTooltip>,
}

impl MinimapClose {
    pub(crate) fn enabled(&self) -> bool {
        self.handler.is_some()
    }
}

/// 띠 안 단추 자리(창 좌표). 띠가 너무 좁거나 낮으면 `None`.
pub(crate) fn close_button_bounds(band: Bounds<Pixels>, rem: Pixels) -> Option<Bounds<Pixels>> {
    let side = (rem * BUTTON_IN_REMS).round();
    let margin = (side * MARGIN_IN_BUTTONS).round();
    if side + margin * 2. > band.size.width || side + margin * 2. > band.size.height {
        return None;
    }
    Some(Bounds::new(point(band.right() - margin - side, band.top() + margin), size(side, side)))
}

/// 단추 요소를 만들어 prepaint 한다(minimap.rs `prepaint`, paint 는 띠 다음).
/// `band_hovered` = 마우스가 띠 위에 있다(또렷하게), `fg`·`bg` = 편집기 글자색·바탕색.
pub(crate) fn layout_close_button(
    close: &MinimapClose,
    bounds: Bounds<Pixels>,
    band_hovered: bool,
    fg: Hsla,
    bg: Hsla,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let handler = close.handler.clone()?;
    let icon_side = (window.rem_size() * ICON_IN_REMS).round();
    let icon_color = fg.opacity(if band_hovered { HOVER_OPACITY } else { IDLE_OPACITY });
    // 띠 위에서는 막대 그림 위에 바탕 판을 깔아 아이콘이 읽히게, 평소에는 판 없이(미니맵을 가리지 않게)
    let plate = if band_hovered { bg.opacity(0.9) } else { bg.opacity(0.) };
    let hover_bg = bg.blend(fg.opacity(0.12));
    let mut el = div()
        .id("lumi-minimap-close")
        .debug_selector(|| "lumi-minimap-close".to_string())
        .size(bounds.size.width)
        .flex()
        .items_center()
        .justify_center()
        .rounded(bounds.size.width * 0.2)
        .bg(plate)
        .cursor(CursorStyle::Arrow)
        .hover(move |s| s.bg(hover_bg))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, cx| {
                    let _ = window.paint_svg(b, CLOSE_ICON.into(), None, TransformationMatrix::default(), icon_color, cx);
                },
            )
            .size(icon_side),
        )
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            // 미니맵 이동·슬라이더 잡기·글 선택으로 가지 않는다
            cx.stop_propagation();
            window.prevent_default();
            let handler = handler.clone();
            window.defer(cx, move |window, cx| handler(window, cx));
        });
    if let Some(tip) = close.tooltip.clone() {
        el = el.tooltip(move |window, cx| tip(window, cx));
    }
    let mut el = el.into_any_element();
    el.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
    Some(el)
}

impl<M: InputModeKind> InputBaseState<M> {
    /// lumiStudio: 미니맵 닫기 단추를 켜고(처리기 `Some`) 끈다(`None`). 단추는 미니맵이 보일 때만 그린다. 툴팁은 선택.
    /// 기본은 처리기 없음(단추 없음).
    pub fn set_minimap_close_handler(
        &mut self,
        handler: Option<MinimapCloseHandler>,
        tooltip: Option<MinimapCloseTooltip>,
        cx: &mut gpui::Context<Self>,
    ) {
        self.minimap.close = MinimapClose { handler, tooltip };
        cx.notify();
    }

    /// lumiStudio: 미니맵 닫기 단추 처리기가 걸려 있는가.
    pub fn minimap_close_enabled(&self) -> bool {
        self.minimap.close.enabled()
    }

    /// lumiStudio: 닫기 단추를 누른 것처럼 처리기를 부른다(시험·키보드). 처리기가 없거나 미니맵이 안 보이면 거짓.
    pub fn trigger_minimap_close(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> bool {
        match self.minimap.close.handler.clone() {
            Some(h) if self.minimap_shown() => {
                window.defer(cx, move |window, cx| h(window, cx));
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    #[test]
    fn the_button_sits_in_the_band_top_right() {
        let band = Bounds::new(point(px(700.), px(10.)), size(px(94.), px(400.)));
        let b = close_button_bounds(band, px(14.857)).expect("자리");
        assert_eq!(b.size, size(px(20.), px(20.)));
        assert_eq!(b.right(), band.right() - px(3.));
        assert_eq!(b.top(), band.top() + px(3.));
        // 너무 좁은 띠에는 그리지 않는다
        let narrow = Bounds::new(point(px(0.), px(0.)), size(px(20.), px(400.)));
        assert!(close_button_bounds(narrow, px(14.857)).is_none());
    }
}
