// lumiStudio: 새 파일 (2026-11-06) — 거터 줄 단추를 칸 없이 얇은 색 막대로(겹침 모드, MDStudio Git 변경 표식)
//! 거터 색 막대(겹침 모드).
//!
//! [`super::gutter_actions`]의 단추는 기본으로 거터에 단추 칸(16px)을 잡는다. 앱이 [`GutterBarStyle`]을 걸면
//! ([`InputBaseState::set_gutter_action_bars`]) 칸을 잡지 않고 단추마다 **거터 오른쪽 끝(본문과 맞닿는 곳)에 3px 색 막대**를
//! 그린다. 누르기·툴팁은 막대 왼쪽으로 넓힌 [`GUTTER_BAR_HIT_WIDTH`] 자리에서 받는다(번호 칸·접기 칸 위에 겹친다 —
//! 접기 아이콘이 있는 줄은 접기 단추가 먼저 받는다: 막대를 접기 아이콘보다 먼저 그린다).
//!
//! - 처리기·툴팁·편집 따라가기는 단추와 같다([`InputBaseState::set_gutter_action_handler`]).
//! - 막대 색·모양은 앱이 단추마다 고른다([`GutterBar`]: 줄 전체 [`GutterBarShape::Line`] / 줄 위 경계의 짧은 표식
//!   [`GutterBarShape::Above`] — 지운 줄 자리).
//! - 걸지 않으면(기본) 예전과 같다 — SQLStudio GROUP BY 차트 단추는 칸을 그대로 쓴다.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Half as _, Hsla, InteractiveElement as _, IntoElement as _, MouseButton, ParentElement as _, Pixels,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, fill, point, px, size,
};

use super::gutter_actions::{GutterAction, GutterActions};
use super::{EditorMode, InputBaseState};

/// 막대 굵기.
pub const GUTTER_BAR_WIDTH: Pixels = px(3.);
/// 누르기·툴팁을 받는 너비(거터 오른쪽 끝부터 왼쪽으로).
pub const GUTTER_BAR_HIT_WIDTH: Pixels = px(8.);
/// 「위 경계」 표식의 높이(줄 위 경계를 가운데로).
const ABOVE_MARK_HEIGHT: Pixels = px(4.);
/// 「위 경계」 표식을 누르기·툴팁으로 받는 높이.
const ABOVE_HIT_HEIGHT: Pixels = px(8.);
/// 「위 경계」 표식의 너비(줄 막대보다 넓혀 지운 자리가 따로 보이게).
const ABOVE_MARK_WIDTH: Pixels = px(6.);

/// 막대 모양.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GutterBarShape {
    /// 그 줄(감긴 줄 모두) 높이의 세로 막대 — 더한·고친 줄.
    Line,
    /// 그 줄 위 경계의 짧은 표식 — 그 위에서 지운 줄.
    Above,
}

/// 단추 하나의 막대.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GutterBar {
    pub color: Hsla,
    pub shape: GutterBarShape,
}

/// 단추 → 막대(`None`이면 그 단추는 그리지 않는다). 그릴 때마다 불린다(테마 색을 그때 읽는다).
pub type GutterBarStyle = Rc<dyn Fn(&GutterAction, &App) -> Option<GutterBar>>;

/// 보이는 줄의 막대 요소를 만들어 prepaint 한다. `right` = 거터 오른쪽 끝 x, `top` = 줄 위치 기준 y,
/// `rows` = (버퍼 줄, 기준에서의 y, 그 줄 전체 높이 — 감긴 줄 포함) 줄 순서.
pub(crate) fn layout_gutter_bars(
    actions: &GutterActions,
    style: &GutterBarStyle,
    right: Pixels,
    top: Pixels,
    rows: &[(usize, Pixels, Pixels)],
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let Some(handler) = actions.handler() else { return Vec::new() };
    let tooltip = actions.tooltip();
    let mut out = Vec::new();
    for (ix, a) in actions.items().iter().enumerate() {
        let Ok(i) = rows.binary_search_by_key(&a.line, |r| r.0) else { continue };
        let Some(bar) = style(a, cx) else { continue };
        let (_, y, h) = rows[i];
        // 위 경계 표식은 경계를 가운데로(받는 자리는 경계 둘레 ABOVE_HIT_HEIGHT)
        let (y, h) = match bar.shape {
            GutterBarShape::Line => (y, h),
            GutterBarShape::Above => (y - ABOVE_HIT_HEIGHT.half(), ABOVE_HIT_HEIGHT),
        };
        let origin = point(right - GUTTER_BAR_HIT_WIDTH, top + y);
        let (action, handler) = (a.clone(), handler.clone());
        let line = a.line;
        let mut el = div()
            .id(("lumi-gutter-bar", ix))
            .debug_selector(move || format!("lumi-gutter-action-{line}"))
            .w(GUTTER_BAR_HIT_WIDTH)
            .h(h)
            .cursor_pointer()
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds: Bounds<Pixels>, _, window, _| {
                        let r = bounds.right();
                        let quad = match bar.shape {
                            GutterBarShape::Line => {
                                Bounds::new(point(r - GUTTER_BAR_WIDTH, bounds.top()), size(GUTTER_BAR_WIDTH, bounds.size.height))
                            }
                            GutterBarShape::Above => {
                                let y = bounds.top() + (bounds.size.height - ABOVE_MARK_HEIGHT).half();
                                Bounds::new(point(r - ABOVE_MARK_WIDTH, y), size(ABOVE_MARK_WIDTH, ABOVE_MARK_HEIGHT))
                            }
                        };
                        window.paint_quad(fill(quad, bar.color));
                    },
                )
                .size_full(),
            )
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                handler(&action, window, cx);
            });
        if let Some(tip) = tooltip.clone() {
            let action = a.clone();
            el = el.tooltip(move |window, cx| tip(&action, window, cx));
        }
        let mut el = el.into_any_element();
        el.prepaint_as_root(origin, size(GUTTER_BAR_HIT_WIDTH, h).into(), window, cx);
        out.push(el);
    }
    out
}

impl InputBaseState<EditorMode> {
    /// lumiStudio: 거터 단추를 칸 없이 색 막대로 그린다(`Some`, 겹침 모드) / 칸 단추로 되돌린다(`None`, 기본).
    /// 막대 모드에서는 처리기를 걸어도 거터 너비가 늘지 않는다.
    pub fn set_gutter_action_bars(&mut self, style: Option<GutterBarStyle>, cx: &mut Context<Self>) {
        let was = self.display_map.gutter_actions.bars.is_some();
        self.display_map.gutter_actions.bars = style;
        if was != self.display_map.gutter_actions.bars.is_some() {
            cx.notify();
        }
    }

    /// lumiStudio: 거터 단추가 색 막대(겹침 모드)인가.
    pub fn gutter_action_bars_enabled(&self) -> bool {
        self.display_map.gutter_actions.bars.is_some()
    }
}
