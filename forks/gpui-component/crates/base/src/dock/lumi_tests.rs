//! lumiStudio 패치 시험(새 파일): P1 `Panel::accepts_tab_drop`(탭 묶기를 거부하는 그룹),
//! P2 `DockAreaRenderer::closed_dock_extent`(닫힌 도크가 남길 크기). `forks/CHANGES.md` 2026-10-25 '도킹 P1·P2'.
//!
//! 실제 마우스 사건(`simulate_mouse_*`)으로 끌어 놓는다: 스킨이 탭에 끌기를 달고 놓을 자리 미리 보기를 그린다.

use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, Modifiers, MouseButton, ParentElement as _, Render,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, TestAppContext,
    VisualTestContext, Window, div, point, prelude::FluentBuilder as _, px, size,
};

use super::{
    DockArea, DockAreaRenderer, DockLayout, DockPlacement, DropIndicator, PaneRef, Panel,
    PanelEvent, TabGroupContext, TabGroupRenderer,
};

/// 이름이 보이는 패널. `merge = false`면 그 그룹에 탭으로 들어오는 것을 거부한다(문서 영역).
struct Probe {
    name: &'static str,
    merge: bool,
    focus: FocusHandle,
}

impl Probe {
    fn new(name: &'static str, merge: bool, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self { name, merge, focus: cx.focus_handle() })
    }
}

impl Panel for Probe {
    fn panel_name(&self) -> &'static str {
        self.name
    }
    fn accepts_tab_drop(&self, _: &App) -> bool {
        self.merge
    }
}
impl EventEmitter<PanelEvent> for Probe {}
impl Focusable for Probe {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl Render for Probe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let name = self.name;
        div().size_full().debug_selector(move || format!("panel-{name}"))
    }
}

/// 탭에 끌기, 미리 보기 상자, 닫힌 도크 크기는 `closed`가 정한다.
struct Skin {
    closed: Option<gpui::Pixels>,
}

struct Tabs;

impl DockAreaRenderer for Skin {
    fn tab_group_renderer(&self) -> Rc<dyn TabGroupRenderer> {
        Rc::new(Tabs)
    }
    fn closed_dock_extent(&self, _: DockPlacement) -> Option<gpui::Pixels> {
        self.closed
    }
}

impl TabGroupRenderer for Tabs {
    fn frame(&self, group: &TabGroupContext, _: &mut Window, _: &mut App) -> Stateful<Div> {
        div().id(("group", group.node().as_u64()))
    }

    fn render_drop_indicator(&self, _: DropIndicator, _: &mut Window, _: &mut App) -> Option<AnyElement> {
        Some(div().absolute().size_full().debug_selector(|| "drop-indicator".into()).into_any_element())
    }

    fn render_tab_bar(&self, group: &TabGroupContext, _: &mut Window, cx: &mut App) -> AnyElement {
        div()
            .flex()
            .h(px(24.))
            .children(group.panels().iter().enumerate().map(|(ix, panel)| {
                let name = panel.panel_name(cx);
                div()
                    .id(SharedString::from(format!("tab-{name}")))
                    .debug_selector(move || format!("tab-{name}"))
                    .w(px(60.))
                    .h_full()
                    .when_some(group.drag_panel(ix, cx), |d, drag| {
                        d.on_drag(drag, |drag, offset, _, cx| {
                            drag.set_drag_offset(offset);
                            cx.new(|_| drag.clone())
                        })
                    })
            }))
            .into_any_element()
    }
}

fn frame(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

fn setup(closed: Option<gpui::Pixels>, cx: &mut TestAppContext) -> (Entity<DockArea>, &mut VisualTestContext) {
    cx.update(|cx| {
        let _ = crate::Theme::global_mut(cx);
    });
    let (area, cx) = cx.add_window_view(|window, cx| {
        DockArea::new("lumi-test", None, window, cx).with_renderer(Rc::new(Skin { closed }))
    });
    cx.simulate_resize(size(px(1000.), px(700.)));
    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.set_center(DockLayout::tabs().panel(Probe::new("docs", false, cx)), window, cx);
            area.set_dock(
                DockPlacement::Left,
                DockLayout::tabs().panel(Probe::new("a", true, cx)).panel(Probe::new("b", true, cx)),
                window,
                cx,
            );
            area.set_dock_size(DockPlacement::Left, px(240.), window, cx);
            area.set_dock(DockPlacement::Bottom, DockLayout::tabs().panel(Probe::new("c", true, cx)), window, cx);
            area.set_dock_size(DockPlacement::Bottom, px(200.), window, cx);
        });
    });
    cx.run_until_parked();
    frame(cx);
    (area, cx)
}

/// 가운데 트리를 글로: 탭 묶음은 `[이름,…]`, 분할은 `(…|…)`.
fn center(area: &Entity<DockArea>, cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| {
        let area = area.read(cx);
        fn node(n: &super::PaneNode, area: &DockArea, cx: &App) -> String {
            match n.kind() {
                PaneRef::Tabs { panels, .. } => {
                    let names: Vec<&str> = panels.iter().map(|p| area.panel(*p).map_or("?", |v| v.panel_name(cx))).collect();
                    format!("[{}]", names.join(","))
                }
                PaneRef::Split { children, .. } if children.len() == 1 => node(&children[0], area, cx),
                PaneRef::Split { children, .. } => {
                    let parts: Vec<String> = children.iter().map(|c| node(c, area, cx)).collect();
                    format!("({})", parts.join("|"))
                }
            }
        }
        node(area.layout(DockPlacement::Center).unwrap().root(), area, cx)
    })
}

/// 탭 `tab`을 잡아 `fx, fy`(가운데 패널 안 비율) 자리로 끌어 놓는다. 놓기 직전 미리 보기가 있었는지 돌려준다.
fn drag_to_center(cx: &mut VisualTestContext, tab: &'static str, fx: f32, fy: f32) -> bool {
    let from = cx.debug_bounds(tab).expect("탭").center();
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(from + point(px(10.), px(6.)), MouseButton::Left, Modifiers::none());
    frame(cx);
    let b = cx.debug_bounds("panel-docs").expect("문서 영역");
    let to = point(b.origin.x + b.size.width * fx, b.origin.y + b.size.height * fy);
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    frame(cx);
    cx.simulate_mouse_move(to + point(px(1.), px(1.)), MouseButton::Left, Modifiers::none());
    frame(cx);
    let seen = cx.debug_bounds("drop-indicator").is_some();
    cx.simulate_mouse_up(to + point(px(1.), px(1.)), MouseButton::Left, Modifiers::none());
    frame(cx);
    seen
}

/// P1: 탭 묶기를 거부하는 그룹(문서 영역)의 가운데에 놓으면 미리 보기가 없고 배치도 그대로다.
#[gpui::test]
fn a_group_that_refuses_tabs_shows_no_merge_and_ignores_the_drop(cx: &mut TestAppContext) {
    let (area, cx) = setup(None, cx);
    let seen = drag_to_center(cx, "tab-b", 0.5, 0.5);
    assert!(!seen, "가운데 칸에 '탭 묶기' 미리 보기를 그리지 않는다");
    assert_eq!(center(&area, cx), "[docs]", "탭으로 들어가지 않는다");
    let left = cx.update(|_, cx| area.read(cx).layout(DockPlacement::Left).unwrap().panels().count());
    assert_eq!(left, 2, "끈 패널은 제자리");
}

/// P1: 같은 그룹의 가장자리는 분할(허용) — 미리 보기도 그린다.
#[gpui::test]
fn a_group_that_refuses_tabs_still_splits_at_its_edges(cx: &mut TestAppContext) {
    let (area, cx) = setup(None, cx);
    let seen = drag_to_center(cx, "tab-b", 0.95, 0.5);
    assert!(seen, "가장자리에서는 분할 미리 보기");
    assert_eq!(center(&area, cx), "([docs]|[b])");
}

/// 아래 도크를 닫은 뒤 문서 영역 높이와 창 높이(탭 줄 24px 뺀 값).
fn closed_bottom(closed: Option<gpui::Pixels>, cx: &mut TestAppContext) -> (gpui::Pixels, gpui::Pixels) {
    let (area, vcx) = setup(closed, cx);
    let open_h = vcx.debug_bounds("panel-docs").unwrap().size.height;
    vcx.update(|window, cx| area.update(cx, |a, cx| a.toggle_dock(DockPlacement::Bottom, window, cx)));
    frame(vcx);
    let closed_h = vcx.debug_bounds("panel-docs").unwrap().size.height;
    assert!(closed_h > open_h);
    let full = vcx.update(|window, _| window.viewport_size().height) - px(24.);
    (closed_h, full)
}

/// P2: 스킨이 닫힌 도크 크기를 0으로 정하면 닫힌 아래 도크가 띠를 남기지 않는다.
#[gpui::test]
fn a_closed_bottom_dock_vanishes_when_the_skin_says_so(cx: &mut TestAppContext) {
    let (h, full) = closed_bottom(Some(px(0.)), cx);
    assert!((h - full).abs() < px(0.5), "띠 없이 문서 영역이 끝까지: {h:?} / {full:?}");
}

/// P2: 기본(None)은 원래대로 닫힌 아래 도크 띠가 남는다.
#[gpui::test]
fn a_closed_bottom_dock_keeps_its_strip_by_default(cx: &mut TestAppContext) {
    let (h, full) = closed_bottom(None, cx);
    assert!(h < full - px(20.), "닫힌 아래 도크 띠: {h:?} / {full:?}");
}
