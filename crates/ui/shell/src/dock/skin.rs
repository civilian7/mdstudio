//! 도킹 스킨: 포크 `gpui_base::dock`(모양 없음)에 우리 모양을 입힌다(docs/34 2.1·4.1).
//!
//! 모양은 도킹 전 작업대와 같다: 맞붙은 패널, 사이 1px 구분선(`Line::Between`), 도구 창 머리 줄 `bar_h`,
//! 탭 폭 배분 `tab_fit`(고른 탭은 늘 전부), 글꼴 UI 13 · 작은 12. 안쪽 패널에 둥근 모서리·틈을 두지 않는다(사용자 UI 원칙).
//! 문서 영역 그룹은 탭 줄이 없다(문서 탭 줄은 앱 `ConsoleArea`가 그린다).

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::dock::{
    DockArea, DockAreaRenderer, DockContext, DockPlacement, DragPanel, DropIndicator, NodeId, Panel, PanelEvent,
    PanelId, PanelState, PanelView, TabGroupContext, TabGroupRenderer,
};
use gpui_kit::base::{ElementExt as _, HandleEdge, ResizeHandleContext, resize_handle};
use gpui_kit::component::{
    ActiveTheme as _, IconName, 
    h_flex,
    menu::ContextMenuExt as _,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;

use super::host::placement_key;
use super::panel::{DocumentsPanel, ShellPanel};
use crate::chrome::{self, Line};
use crate::tab_fit::{self, TabMode, TabSpec};
use crate::workbench::Workbench;

/// 스킨이 작업대와 나누는 것: 작업대(누르기 → 셸 명령), 도크 영역(그룹 자리·폭), 그룹 폭 측정값, 패널 끌기 표시.
pub(crate) struct SkinShared {
    wb: WeakEntity<Workbench>,
    area: OnceCell<WeakEntity<DockArea>>,
    /// 그룹 폭(지난 그리기 측정값, 도크 뿌리가 아닌 그룹의 탭 폭 배분에 쓴다).
    widths: RefCell<HashMap<u64, f32>>,
    panel_drag: Rc<Cell<bool>>,
    /// 그룹마다 탭 줄 가로 스크롤 핸들과, 마지막으로 드러낸 (고른 탭, 줄 폭)(둘 중 하나가 바뀔 때만 고른 탭이 보이게 스크롤한다 —
    /// 사용자가 굴린 자리를 매 그리기마다 되돌리지 않으려고).
    tab_scroll: RefCell<HashMap<u64, (ScrollHandle, (Option<&'static str>, i32))>>,
    /// 도구 창 탭마다 초점 핸들(패널 ID 기준 — 탭이 다른 칸·다른 묶음으로 옮겨도 같은 핸들이라 초점이 남는다).
    tab_focus: RefCell<HashMap<&'static str, FocusHandle>>,
}

impl SkinShared {
    pub(crate) fn new(wb: WeakEntity<Workbench>, panel_drag: Rc<Cell<bool>>) -> Self {
        Self {
            wb,
            area: OnceCell::new(),
            widths: RefCell::default(),
            panel_drag,
            tab_scroll: RefCell::default(),
            tab_focus: RefCell::default(),
        }
    }

    /// 도구 창 탭 `id`의 초점 핸들(Tab 으로 가는 자리).
    fn tab_focus(&self, id: &'static str, cx: &App) -> FocusHandle {
        self.tab_focus.borrow_mut().entry(id).or_insert_with(|| cx.focus_handle().tab_stop(true)).clone()
    }

    /// 그룹 탭 줄의 스크롤 핸들.
    fn scroll_handle(&self, node: NodeId) -> ScrollHandle {
        self.tab_scroll.borrow_mut().entry(node.as_u64()).or_default().0.clone()
    }

    /// 고른 탭이나 줄 폭이 지난번과 다르면 참(다르게 적어 둔다).
    fn note_active(&self, node: NodeId, active: Option<&'static str>, width: f32) -> bool {
        let mut map = self.tab_scroll.borrow_mut();
        let slot = map.entry(node.as_u64()).or_default();
        let key = (active, width.round() as i32);
        let changed = slot.1 != key;
        slot.1 = key;
        changed
    }

    pub(crate) fn set_area(&self, area: WeakEntity<DockArea>) {
        let _ = self.area.set(area);
    }

    fn area(&self) -> Option<Entity<DockArea>> {
        self.area.get().and_then(|a| a.upgrade())
    }

    /// 작업대 도킹 상태로 일을 시킨다(누르기 처리 중 — 작업대는 빌려져 있지 않다).
    fn with_host(&self, window: &mut Window, cx: &mut App, f: impl FnOnce(&mut super::host::DockHost, &mut Window, &mut Context<Workbench>)) {
        if let Some(wb) = self.wb.upgrade() {
            wb.update(cx, |wb, cx| f(&mut wb.dock, window, cx));
        }
    }

    /// 그룹이 든 자리와, 그 자리 도크의 뿌리 그룹인가.
    fn placement_of(&self, node: NodeId, cx: &App) -> Option<(DockPlacement, bool)> {
        let area = self.area()?;
        let area = area.read(cx);
        [DockPlacement::Left, DockPlacement::Right, DockPlacement::Bottom, DockPlacement::Center]
            .into_iter()
            .find_map(|p| {
                let tree = area.layout(p)?;
                tree.find_node(node)?;
                Some((p, tree.root().id() == node))
            })
    }

    /// 그룹 폭: 도크 뿌리면 도크 크기에서 바로(지금 작업대와 같은 계산 — 첫 화면부터 맞다), 아니면 지난 측정값.
    fn group_width(&self, node: NodeId, at: Option<(DockPlacement, bool)>, window: &Window, cx: &App) -> f32 {
        let line = super::host::layout_line();
        let measured = self.widths.borrow().get(&node.as_u64()).copied();
        let Some(area) = self.area() else { return measured.unwrap_or(f32::MAX) };
        let area = area.read(cx);
        let open = |p: DockPlacement| if area.is_dock_open(p) { area.dock_size(p).map_or(0.0, |s| s.as_f32()) } else { 0.0 };
        match at {
            Some((p @ (DockPlacement::Left | DockPlacement::Right), true)) => open(p) - line,
            Some((DockPlacement::Bottom, true)) => {
                // 도크 영역 폭(도구 창 띠 안쪽, 지난 그리기). 아직 없으면 창 폭.
                let w = match area.bounds().size.width {
                    w if w > Pixels::ZERO => w,
                    _ => window.viewport_size().width,
                };
                f32::from(w) - open(DockPlacement::Left) - open(DockPlacement::Right)
            }
            _ => measured.unwrap_or(f32::MAX),
        }
    }
}

pub(crate) struct Skin {
    shared: Rc<SkinShared>,
}

impl Skin {
    pub(crate) fn new(shared: Rc<SkinShared>) -> Self {
        Self { shared }
    }
}

/// 도크 크기 조절 끌기의 운반 값(작업대가 `on_drag_move`로 받는다).
#[derive(Clone, Copy)]
pub(crate) struct ResizeDock(pub DockPlacement);

/// 끄는 동안 마우스 밑에 그릴 것(없음).
pub(crate) struct NoGhost;

impl Render for NoGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// 패널 바탕(모서리 없음). 패널은 맞붙고 사이에 1px 구분선만 있다(2026-10-15 사용자 결정).
fn panel_bg(cx: &App) -> Hsla {
    crate::hsla(lumi_theme::tokens(crate::current_theme(cx)).semantic.surface.panel)
}

impl DockAreaRenderer for Skin {
    fn tab_group_renderer(&self) -> Rc<dyn TabGroupRenderer> {
        Rc::new(Tabs { shared: self.shared.clone() })
    }

    fn split_frame(&self, node: NodeId, _: Axis, _: &mut Window, cx: &mut App) -> Stateful<Div> {
        div().id(("lumi-dock-split", node.as_u64())).bg(panel_bg(cx))
    }

    /// 분할 사이 = 1px 패널 사이 선(지금 구분선과 같은 색). 잡는 자리·커서·끌기는 포크가 단다.
    fn render_split_handle(&self, _: &ResizeHandleContext, _: &mut Window, cx: &mut App) -> Option<AnyElement> {
        Some(div().size_full().bg(chrome::line_color(Line::Between, cx)).into_any_element())
    }

    /// 도크 = 내용 + 가운데 쪽 1px 구분선(도크 크기에 들어간다) + 그 선 위 크기 조절 띠(도크 안쪽).
    fn render_dock(&self, dock: &DockContext, content: AnyElement, _: &mut Window, cx: &mut App) -> AnyElement {
        let p = dock.placement();
        let key = placement_key(p);
        let (axis, edge) = match p {
            DockPlacement::Left => (Axis::Horizontal, HandleEdge::Trailing),
            DockPlacement::Right => (Axis::Horizontal, HandleEdge::Leading),
            _ => (Axis::Vertical, HandleEdge::Leading),
        };
        let accent = cx.theme().primary;
        let handle = resize_handle::<ResizeDock, NoGhost>(SharedString::from(format!("lumi-shell-split-{key}")), axis)
            .inside(edge)
            .with_appearance(Rc::new(move |h, _, _| {
                let hot = h.is_active() || h.state() == gpui_kit::base::ResizeHandleState::Hovered;
                // 다른 스플리터와 같은 방식: 호버·끌기 때 가운데 쪽 가장자리의 1px 선이 주색(띠 아님)
                let line = div().size_full().when(hot, |d| match p {
                    DockPlacement::Left => d.border_r_1().border_color(accent),
                    DockPlacement::Right => d.border_l_1().border_color(accent),
                    _ => d.border_t_1().border_color(accent),
                });
                Some(line.into_any_element())
            }))
            .on_drag(ResizeDock(p), |_, _, _, cx| cx.new(|_| NoGhost));
        let body = v_flex().flex_1().min_w_0().min_h_0().overflow_hidden().child(content);
        let frame = match p {
            // 가로 줄이지만 `h_flex`(가운데 맞춤)가 아니다: 내용이 도크 높이를 다 채워야 한다.
            DockPlacement::Left => div().flex().flex_row().child(body).child(chrome::vline(Line::Between, cx)),
            DockPlacement::Right => div().flex().flex_row().child(chrome::vline(Line::Between, cx)).child(body),
            _ => v_flex().child(chrome::panel_divider(Line::Between, cx)).child(body),
        };
        frame
            .id(SharedString::from(format!("lumi-shell-dock-{key}")))
            .debug_selector(move || format!("lumi-shell-dock-{key}"))
            .relative()
            .size_full()
            .child(handle)
            .into_any_element()
    }

    /// 닫힌 도크는 자리를 남기지 않는다(아래 도크 띠도 없음, 포크 P2). 다시 열기는 명령·메뉴(D4: 아이콘 띠).
    fn closed_dock_extent(&self, _: DockPlacement) -> Option<Pixels> {
        Some(Pixels::ZERO)
    }

    /// 이 빌드가 모르는 패널(옛 판·지운 기능)은 보이지 않는 자리 지킴이로 — 다음 저장까지 원래 상태를 들고 간다.
    fn build_placeholder(&self, state: &PanelState, _: &mut Window, cx: &mut App) -> Option<Arc<dyn PanelView>> {
        let state = state.clone();
        Some(Arc::new(cx.new(|cx| Placeholder { state, focus: cx.focus_handle() })))
    }
}

/// 모르는 패널의 자리 지킴이(보이지 않음, 상태 보존).
struct Placeholder {
    state: PanelState,
    focus: FocusHandle,
}

impl Panel for Placeholder {
    fn panel_name(&self) -> &'static str {
        "lumi-placeholder"
    }
    fn visible(&self, _: &App) -> bool {
        false
    }
    fn dump(&self, _: &App) -> PanelState {
        self.state.clone()
    }
}
impl EventEmitter<PanelEvent> for Placeholder {}
impl Focusable for Placeholder {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl Render for Placeholder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// 탭 그룹 모양.
struct Tabs {
    shared: Rc<SkinShared>,
}

/// 그룹의 패널: (전체 목록에서 칸, 셸 패널). 문서 영역·자리 지킴이는 `None`.
fn shell_panels(group: &TabGroupContext) -> Vec<(usize, Option<Entity<ShellPanel>>)> {
    group.panels().iter().enumerate().map(|(ix, p)| (ix, p.view().downcast::<ShellPanel>().ok())).collect()
}

fn is_documents(group: &TabGroupContext) -> bool {
    group.panels().iter().any(|p| p.view().downcast::<DocumentsPanel>().is_ok())
}

impl TabGroupRenderer for Tabs {
    fn frame(&self, group: &TabGroupContext, _: &mut Window, cx: &mut App) -> Stateful<Div> {
        let node = group.node();
        let shared = self.shared.clone();
        div()
            .id(("lumi-dock-group", node.as_u64()))
            .bg(panel_bg(cx))
            .on_prepaint(move |bounds, window, cx| {
                let w = bounds.size.width.as_f32();
                let old = shared.widths.borrow_mut().insert(node.as_u64(), w);
                // 측정 폭으로 탭 줄을 다시 맞춘다(도크 뿌리가 아닌 그룹만 측정값을 쓴다).
                // 그리는 도중에는 `refresh`가 무시된다 → 그리기가 끝난 뒤(작업대 도구 모음 맞춤과 같은 수정, b7233585)
                if old.is_some_and(|o| (o - w).abs() > 0.5) {
                    window.defer(cx, |window, _| window.refresh());
                }
            })
    }

    fn content_frame(&self, group: &TabGroupContext, _: &mut Window, cx: &mut App) -> Stateful<Div> {
        // 시험용 이름: 그룹의 첫 패널 ID(`lumi-shell-group-output`).
        let first = group.panels().first().map(|p| p.panel_name(cx)).unwrap_or("empty");
        div()
            .id(("lumi-dock-content", group.node().as_u64()))
            .debug_selector(move || format!("lumi-shell-group-{first}"))
            .relative()
    }

    /// 놓을 자리 미리 보기: 반투명 주색(25%) 채움 + 1px 주색 테두리, 둥근 모서리 없음(UI 원칙: 안쪽 패널은 각지다).
    /// 가장자리 띠([`crate::workbench`])·탭 사이 표식과 같은 색이다.
    fn render_drop_indicator(&self, indicator: DropIndicator, _: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let to = indicator.to();
        let accent = cx.theme().primary;
        Some(
            div()
                .debug_selector(|| "lumi-shell-drop-indicator".into())
                .absolute()
                .left(to.origin().x)
                .top(to.origin().y)
                .w(to.size().width)
                .h(to.size().height)
                .bg(accent.opacity(0.25))
                .border_1()
                .border_color(accent)
                .into_any_element(),
        )
    }

    fn render_tab_bar(&self, group: &TabGroupContext, window: &mut Window, cx: &mut App) -> AnyElement {
        if is_documents(group) {
            return Empty.into_any_element();
        }
        let panels = shell_panels(group);
        let visible: Vec<(usize, Entity<ShellPanel>)> = panels
            .iter()
            .filter_map(|(ix, p)| p.clone().filter(|p| !p.read(cx).hidden).map(|p| (*ix, p)))
            .collect();
        if visible.is_empty() {
            return Empty.into_any_element();
        }
        let node = group.node();
        let at = self.shared.placement_of(node, cx);
        let key = at.map_or("center", |(p, _)| placement_key(p));
        let panel_w = self.shared.group_width(node, at, window, cx);
        let active_id = group.active_panel().and_then(|p| p.view().downcast::<ShellPanel>().ok()).map(|p| p.read(cx).id);
        // 탭이 하나뿐인 패널(탐색기)도 같은 탭 줄 모양: 아이콘 + 제목 + 고른 탭 밑줄(2026-10-26 탭 규격 통일).
        let header = self.tab_strip(group, &visible, active_id, panel_w, cx);
        let hide_id = SharedString::from(format!("lumi-shell-hide-{key}"));
        let shared = self.shared.clone();
        let header_sel = format!("lumi-shell-tool-header-{key}");
        // 줄 겉모양 = 문서 탭 줄과 같은 공용 규격(`chrome::tab_strip`: bar_h 32, 탭 바탕, 아래 1px 선)
        chrome::tab_strip(cx)
            .id(SharedString::from(format!("lumi-shell-tool-header-{}", node.as_u64())))
            .debug_selector(move || header_sel.clone())
            // 탭 줄에 놓기 = 이 그룹의 탭(내용 칸 가운데와 같은 뜻). 탭 묶기를 거부하는 그룹은 받지 않는다.
            .when(group.is_droppable() && group.accepts_tab_drop(), |d| {
                let ctx = group.clone();
                d.on_drop(move |drag: &DragPanel, window, cx| ctx.drop_panel(drag.clone(), None, true, window, cx))
            })
            .child(header)
            .child(div().flex_none().debug_selector({
                let sel = hide_id.to_string();
                move || sel.clone()
            }).child(
                chrome::icon_chip(hide_id, IconName::Minus, lumi_theme::layout::IconSize::Small, cx)
                    .tooltip(t!("shell.tool_window.hide"))
                    .on_click(move |_, window, cx| {
                        shared.with_host(window, cx, |host, window, cx| host.hide_group(node, window, cx));
                    }),
            ))
            .into_any_element()
    }
}

impl Tabs {
    /// 끌기 운반 값(잠겼으면 없음). 포크의 `is_draggable()`(도크의 마지막 패널은 못 끈다)은 따르지 않는다 —
    /// 마지막 패널을 빼면 그 도크는 비고 작업대가 닫는다(docs/34 2.3).
    fn drag_for(&self, group: &TabGroupContext, ix: usize, cx: &App) -> Option<DragPanel> {
        if group.is_locked() {
            return None;
        }
        group.drag_panel(ix, cx)
    }

    /// 끌기를 단다. 끄는 동안 마우스 밑에 탭 모양 작은 상자(아이콘 + 이름, [`DragGhost`])를 그리고, 그 크기를 포크에 알려
    /// 놓을 자리 미리 보기가 상자에서 날아들게 한다. 끌기가 시작되면 "패널 끌기" 표시를 켠다(가장자리 띠·Esc 는 이것만 본다).
    fn attach_drag(
        &self,
        el: Stateful<Div>,
        drag: DragPanel,
        icon: Option<gpui_kit::assets::IconName>,
        title: SharedString,
        cx: &App,
    ) -> Stateful<Div> {
        attach_panel_drag(el, drag, icon, title, self.shared.panel_drag.clone(), cx)
    }

    /// 키보드: Tab 으로 탭에 초점(Enter/Space = 고르기), 끌 수 있는 탭이면 **Alt+←/→** = 같은 묶음 안 보이는 이웃과 자리 바꾸기
    /// (상태 표시줄 칩과 같은 키·문맥 [`crate::reorder::KEY_CONTEXT_H`], 배치 잠금이면 없음). 초점 핸들은 패널 ID 기준이라
    /// 옮긴 뒤에도 같은 탭에 초점이 남는다. 마우스 누르기는 탭이 아니라 그룹(`group_focus`)에 초점을 준다(예전 동작 그대로).
    fn keyboard_tab(
        &self,
        tab: Stateful<Div>,
        id: &'static str,
        movable: bool,
        title: &SharedString,
        group_focus: Option<FocusHandle>,
        cx: &App,
    ) -> Stateful<Div> {
        let focus = self.shared.tab_focus(id, cx);
        let ring = chrome::tab_colors(cx).hover_bg;
        let tab = tab
            .track_focus(&focus)
            .focus_visible(move |s| s.bg(ring))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if window.default_prevented() {
                    return;
                }
                window.prevent_default();
                if let Some(f) = &group_focus {
                    window.focus(f, cx);
                }
            });
        // 문맥 `tool_tab = 패널 ID`는 늘(어느 탭에 초점이 있는지 시험·바인딩이 본다), 순서 키 문맥은 옮길 수 있을 때만
        let mut context = KeyContext::default();
        context.set("tool_tab", id);
        if !movable {
            return tab.aria_label(title.clone()).key_context(context);
        }
        context.add(crate::reorder::KEY_CONTEXT_H);
        let (back, fwd) = (self.shared.clone(), self.shared.clone());
        tab.aria_label(SharedString::from(t!("shell.tool_window.tab_aria", name = title.to_string()).to_string()))
            .key_context(context)
            .on_action(move |_: &crate::reorder::MoveBack, window, cx| {
                back.with_host(window, cx, |host, window, cx| {
                    host.step_tab(id, -1, window, cx);
                });
            })
            .on_action(move |_: &crate::reorder::MoveForward, window, cx| {
                fwd.with_host(window, cx, |host, window, cx| {
                    host.step_tab(id, 1, window, cx);
                });
            })
    }

    /// 오른쪽 누르기 = 패널 문맥 메뉴(숨기기 · …로 옮기기 · 최대화, 레지스트리 팝업 묶음 [`super::TAB_MENU`]).
    /// 메뉴 명령이 이 패널에 작용하도록 누르는 순간 대상으로 적어 둔다.
    fn with_menu(&self, el: Stateful<Div>, id: &'static str) -> AnyElement {
        let shared = self.shared.clone();
        el.on_mouse_down(MouseButton::Right, move |_, window, cx| {
            shared.with_host(window, cx, |host, _, _| host.set_menu_target(id));
        })
        .context_menu(|menu, window, cx| crate::fill_popup_menu_in(menu, super::TAB_MENU, window, cx))
        .into_any_element()
    }

    /// 탭 줄(지금 작업대 `tool_panel`과 같은 모양·폭 배분).
    fn tab_strip(
        &self,
        group: &TabGroupContext,
        visible: &[(usize, Entity<ShellPanel>)],
        active_id: Option<&'static str>,
        panel_w: f32,
        cx: &App,
    ) -> AnyElement {
        let accent = cx.theme().primary;
        // 폭 배분: 고른 탭은 늘 전부 보이고, 나머지가 먼저 줄어든다(`tab_fit`). 치수는 그리는 값과 같은 layout 토큰.
        let font_px = f32::from(lumi_theme::ui_font_size(cx));
        let l = lumi_theme::Layout::of(cx);
        let titles: Vec<SharedString> =
            visible.iter().map(|(_, p)| SharedString::from(t!(&p.read(cx).title_key).to_string())).collect();
        let specs: Vec<TabSpec> = visible
            .iter()
            .zip(&titles)
            .map(|((_, p), title)| {
                let p = p.read(cx);
                let active = Some(p.id) == active_id;
                let text = tab_fit::text_width(title, font_px * 12.0 / 13.0) * 1.05 + 2.0;
                let icon = if p.icon.is_some() { l.icon_medium + l.gap_icon } else { 0.0 };
                let badge = if p.badge.is_some() { font_px * 30.0 / 13.0 } else { 0.0 };
                let close = if p.closable { l.close_box + l.gap_icon } else { 0.0 };
                let pad = l.pad_x * 2.0;
                TabSpec {
                    full: pad + icon + text + badge + close,
                    min_truncated: pad + icon + (font_px * 3.0 + l.pad_x) + close,
                    icon_only: p.icon.is_some().then_some(pad + l.icon_medium),
                    active,
                }
            })
            .collect();
        // 탭 줄 폭 = 패널 폭 - 좌우 여백(gap_sm × 2) - 탭 줄과 숨기기 단추 사이(gap_sm) - 숨기기 단추(xsmall, 1.25 rem).
        let hide_w = f32::from(cx.theme().font_size) * 1.25;
        let avail = panel_w - (l.gap_sm * 3.0 + hide_w);
        let modes = tab_fit::fit(&specs, avail, l.gap_sm);
        // 아이콘만으로도 모자라면 탭을 감추지 않고 가로로 스크롤한다(문서 탭 줄과 같다): 끌기 중 가장자리에서 자동 스크롤.
        let overflow = modes.contains(&TabMode::Hidden);
        let modes: Vec<TabMode> = modes
            .into_iter()
            .zip(&specs)
            .map(|(m, s)| match m {
                TabMode::Hidden if s.icon_only.is_some() => TabMode::IconOnly,
                TabMode::Hidden => TabMode::Truncated(s.min_truncated),
                other => other,
            })
            .collect();
        // 탭 사이에 놓기: 탭 위 = 그 탭 앞(왼쪽 2px 주색 표식), 마지막 탭 뒤 빈칸 = 맨 뒤. 제자리 놓기는 표식도 동작도 없다.
        let ids: Rc<Vec<PanelId>> = Rc::new(group.panels().iter().map(|p| p.panel_id(cx)).collect());
        let node = group.node();
        let can_insert = group.is_droppable() && group.accepts_tab_drop();
        // 넘칠 때: 끄는 포인터가 줄 가장자리에 잘린 탭 위에 오면 그 탭을 온전히 드러내 놓을 자리 표식(왼쪽 2px)이 보이게 한다.
        let handle = self.shared.scroll_handle(node);
        let strip_bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::default();
        // 탭을 마우스로 누르면 예전처럼 그룹(고른 패널)이 초점을 받는다 — 포크 `TabGroup`이 누르기로 옮기는 것과 같은 핸들
        let group_focus = group.active_panel().map(|p| p.focus_handle(cx));
        let mut tabs = Vec::new();
        for (((ix, entity), title), mode) in visible.iter().zip(titles).zip(modes.iter().copied()) {
            if mode == TabMode::Hidden {
                continue;
            }
            let p = entity.read(cx);
            let id = p.id;
            let active = Some(id) == active_id;
            let icon_only = mode == TabMode::IconOnly;
            let hover_group: SharedString = format!("lumi-shell-tabg-{id}").into();
            // 닫기(×) = 숨기기: 고른 탭에는 늘, 다른 탭은 마우스를 올렸을 때 보인다.
            let close = (p.closable && !icon_only).then(|| {
                let shared = self.shared.clone();
                let selector = format!("lumi-shell-tab-close-{id}");
                chrome::close_button(SharedString::from(selector.clone()), cx)
                    .debug_selector(move || selector.clone())
                    .when(!active, |d| d.opacity(0.).group_hover(hover_group.clone(), |s| s.opacity(1.)))
                    .tooltip(|window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(t!("shell.tool_window.close_tab")).build(window, cx)
                    })
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        shared.with_host(window, cx, |host, window, cx| host.close_tab(id, window, cx));
                    })
            });
            let selector = format!("lumi-shell-tab-{id}");
            let tip_title = title.clone();
            let shared = self.shared.clone();
            // 겉모양 = 문서 탭과 같은 공용 탭(`chrome::tab_item`: pad_x, 밑줄 2px, 마우스 올림 바탕)
            let tab = chrome::tab_item(SharedString::from(selector.clone()), active, hover_group.clone(), cx)
                .debug_selector(move || selector.clone())
                .when_some(
                    match mode {
                        TabMode::Truncated(w) => Some(w),
                        _ => None,
                    },
                    |d, w| d.w(px(w)),
                )
                .when(icon_only, |d| {
                    d.tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip_title.clone()).build(window, cx))
                })
                .when_some(p.icon.clone(), |this, icon| this.child(div().flex_none().child(chrome::tab_icon(icon, cx))))
                .when(!icon_only, |this| this.child(chrome::tab_title(title)))
                .when(!icon_only, |this| this.when_some(p.badge.clone(), |this, badge| this.child(div().flex_none().child(badge))))
                .children(close)
                // 탭 누르기 = 그 패널을 고른다(초점은 옮기지 않는다 — 도킹 전 동작과 같다, docs/34 4.3).
                // 두 번 누르기 = 그 패널 최대화 / 되돌리기(`view.dock.zoom`, JetBrains 와 같다).
                .on_click(move |ev, window, cx| {
                    let double = ev.click_count() >= 2;
                    shared.with_host(window, cx, |host, window, cx| {
                        if double {
                            host.zoom_panel(id, window, cx);
                        } else {
                            host.reveal(id, window, cx);
                        }
                    });
                });
            let drag = self.drag_for(group, *ix, cx);
            let tab = self.keyboard_tab(tab, id, drag.is_some(), &title_for_ghost(&p.title_key), group_focus.clone(), cx);
            let tab = match drag {
                Some(drag) => self.attach_drag(tab, drag, p.icon.clone(), title_for_ghost(&p.title_key), cx),
                None => tab,
            };
            let tab = if can_insert { insert_target(tab, group, ids.clone(), *ix, accent) } else { tab };
            // 넘침 판단(`tab_fit`)은 글자 폭 추정이라 실제 그린 폭이 더 크면 `overflow`가 거짓이어도 줄이 넘칠 수 있다 —
            // 드러내기는 넘칠 때만 움직이므로(`reveal_shift` = 0) 늘 건다.
            let tab = if can_insert { reveal_clipped(tab, &handle, strip_bounds.clone()) } else { tab };
            tabs.push(self.with_menu(tab, id));
        }
        // 마지막 탭 뒤 빈칸: 맨 뒤에 놓기 표식(놓기 자체는 머리 줄이 받는다 — 덧붙이기).
        // 넘칠 때는 빈칸이 0 폭이 되지 않게 최소 폭을 둔다(끝까지 스크롤하면 "맨 뒤" 자리가 보인다).
        let tail = div()
            .id(("lumi-dock-tail", node.as_u64()))
            .debug_selector(move || format!("lumi-shell-tab-tail-{}", node.as_u64()))
            .flex_1()
            .h_full()
            .when(overflow && can_insert, |d| d.flex_none().w(px(l.row_h)))
            .when(can_insert, |d| {
                let ids = ids.clone();
                let len = ids.len();
                d.drag_over::<DragPanel>(move |s, drag, _, _| match insert_slot(&ids, node, drag, len) {
                    Some(_) => s.border_l_2().border_color(accent),
                    None => s,
                })
            });
        // 고른 탭이 바뀌면(넘칠 때만) 그 탭이 보이게 스크롤한다
        let active_pos = visible.iter().position(|(_, p)| Some(p.read(cx).id) == active_id);
        let changed = self.shared.note_active(node, active_id, avail);
        // 폭 판단(`tab_fit`)은 글자 폭 추정이라 실제로는 넘치는데 `overflow`가 거짓일 수 있다: 바뀌었으면 늘 실제 탭 경계로
        // "고른 탭이 보이게"를 건다(이번 그리기의 prepaint 에서 최소 이동, 탭은 스크롤 칸의 바로 아래 자식이다).
        if changed && let Some(a) = active_pos {
            handle.scroll_to_item(a);
        }
        if changed && overflow {
            // 고른 탭이 줄 안에 온전히 들어오게 스크롤 자리를 직접 정한다(첫 그리기부터 맞다): 그 탭 오른쪽 끝을 줄 오른쪽에 맞추되 왼쪽 끝은 넘지 않는다
            let width_of = |m: &TabMode, s: &TabSpec| match m {
                TabMode::Full => s.full,
                TabMode::Truncated(w) => *w,
                TabMode::IconOnly => s.icon_only.unwrap_or(s.min_truncated),
                TabMode::Hidden => 0.0,
            };
            let a = active_pos.unwrap_or(0);
            let before: f32 = modes.iter().zip(&specs).take(a).map(|(m, s)| width_of(m, s) + l.gap_sm).sum();
            let own = modes.get(a).zip(specs.get(a)).map_or(0.0, |(m, s)| width_of(m, s));
            let off = (before + own - avail).max(0.0).min(before);
            handle.set_offset(point(px(-off), gpui_kit::Pixels::ZERO));
        }
        let strip = h_flex()
            .id(("lumi-dock-tab-scroll", node.as_u64()))
            .flex_1()
            .min_w_0()
            .overflow_x_scroll()
            .track_scroll(&handle)
            .h_full()
            .gap(px(l.gap_sm))
            .items_center()
            .children(tabs)
            .child(tail)
            .when(can_insert, |d| {
                let sb = strip_bounds.clone();
                d.on_drag_move::<DragPanel>(move |ev, _, _| sb.set(Some(ev.bounds)))
            });
        crate::reorder::auto_scroll::<DragPanel, _>(strip, &handle, false, lumi_theme::layout::row_h(cx) * 2.0).into_any_element()
    }
}

/// 패널 끌기를 단다(탭·머리 줄·도구 창 띠 아이콘 공용). 끄는 동안 마우스 밑에 탭 모양 작은 상자([`DragGhost`])를 그리고
/// 그 크기를 포크에 알려 놓을 자리 미리 보기가 상자에서 날아들게 한다. 끌기가 시작되면 "패널 끌기" 표시(`flag`)를 켠다
/// (가장자리 띠·Esc 는 이것만 본다).
pub(crate) fn attach_panel_drag(
    el: Stateful<Div>,
    drag: DragPanel,
    icon: Option<gpui_kit::assets::IconName>,
    title: SharedString,
    flag: Rc<Cell<bool>>,
    cx: &App,
) -> Stateful<Div> {
    let l = lumi_theme::Layout::of(cx);
    let font_px = f32::from(lumi_theme::ui_font_size(cx));
    let w = l.pad_x * 2.0 + tab_fit::text_width(&title, font_px * 12.0 / 13.0) + if icon.is_some() { l.icon_medium + l.gap_icon } else { 0.0 };
    let ghost_size = gpui_kit::size(px(w), px(l.row_h));
    el.on_drag(drag, move |drag, offset, _, cx| {
        flag.set(true);
        drag.set_drag_offset(offset);
        drag.set_preview_size(ghost_size);
        let (icon, title) = (icon.clone(), title.clone());
        cx.new(|_| DragGhost { icon, title })
    })
}

fn title_for_ghost(key: &SharedString) -> SharedString {
    SharedString::from(t!(key).to_string())
}

/// 탭 `before` 앞에 놓을 때 포크에 줄 칸(그룹 전체 목록 기준). 같은 그룹 안에서 옮기면 빠진 뒤 칸으로 고치고,
/// 제자리(바로 앞·바로 뒤)면 `None`.
pub(crate) fn insert_slot(ids: &[PanelId], node: NodeId, drag: &DragPanel, before: usize) -> Option<usize> {
    slot_for(ids, drag.source() == node, drag.panel(), before)
}

pub(crate) fn slot_for(ids: &[PanelId], same_group: bool, dragged: PanelId, before: usize) -> Option<usize> {
    if !same_group {
        return Some(before);
    }
    match ids.iter().position(|p| *p == dragged) {
        Some(from) if before == from || before == from + 1 => None,
        Some(from) if from < before => Some(before - 1),
        _ => Some(before),
    }
}

/// 넘친 탭 줄에서 패널을 끄는 포인터가 줄 가장자리에 잘린 탭 위에 오면 그 탭이 온전히 보이게 스크롤한다
/// (놓을 자리 표식은 탭 왼쪽 2px 라 왼쪽이 잘리면 안 보인다). 줄 바깥 칸은 지난 끌기 이동에서 잰 줄 테두리.
fn reveal_clipped(tab: Stateful<Div>, handle: &ScrollHandle, strip: Rc<Cell<Option<Bounds<Pixels>>>>) -> Stateful<Div> {
    let handle = handle.clone();
    tab.on_drag_move::<DragPanel>(move |ev, window, _| {
        let (Some(sb), b, p) = (strip.get(), ev.bounds, ev.event.position) else { return };
        if !b.contains(&p) || !sb.contains(&p) {
            return;
        }
        let dx = reveal_shift(b.left().as_f32(), b.right().as_f32(), sb.left().as_f32(), sb.right().as_f32());
        if dx != 0.0 {
            let o = handle.offset();
            handle.set_offset(point(o.x + px(dx), o.y));
            window.refresh();
        }
    })
}

/// 탭 `[left, right]`를 줄 `[s_left, s_right]` 안에 드러내려면 스크롤 자리(x)를 얼마나 옮길지: 왼쪽이 잘리면 +(오른쪽으로 밀기),
/// 오른쪽이 잘리면 −. 탭이 줄보다 넓으면 왼쪽(표식 자리)을 우선한다.
pub(crate) fn reveal_shift(left: f32, right: f32, s_left: f32, s_right: f32) -> f32 {
    if left < s_left {
        s_left - left
    } else if right > s_right {
        -(right - s_right).min(left - s_left)
    } else {
        0.0
    }
}

/// 탭 하나를 "이 앞에 놓기" 자리로: 끄는 동안 왼쪽 2px 주색 표식, 놓으면 그 칸으로 옮긴다.
fn insert_target(tab: Stateful<Div>, group: &TabGroupContext, ids: Rc<Vec<PanelId>>, before: usize, accent: Hsla) -> Stateful<Div> {
    let node = group.node();
    let ctx = group.clone();
    let over_ids = ids.clone();
    tab.drag_over::<DragPanel>(move |s, drag, _, _| match insert_slot(&over_ids, node, drag, before) {
        Some(_) => s.border_l_2().border_color(accent),
        None => s,
    })
    .on_drop(move |drag: &DragPanel, window, cx| {
        if let Some(slot) = insert_slot(&ids, node, drag, before) {
            ctx.drop_panel(drag.clone(), Some(slot), true, window, cx);
        }
    })
}

/// 끄는 동안 마우스 밑 미리 보기: 탭 모양 작은 상자(아이콘 + 이름). 각진 상자(도구 창 탭과 같은 모양), 주색 1px 테두리.
pub(crate) struct DragGhost {
    icon: Option<gpui_kit::assets::IconName>,
    title: SharedString,
}

impl Render for DragGhost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 문서 탭을 끌 때와 같은 상자(`chrome::tab_drag_ghost`)
        chrome::tab_drag_ghost(self.icon.clone().map(Into::into), self.title.clone(), cx)
            .debug_selector(|| "lumi-shell-drag-ghost".into())
    }
}
