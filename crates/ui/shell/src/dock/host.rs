//! 작업대의 도킹 연결: 포크 `DockArea`와 앱 패널 엔터티, 셸 명령(열기·숨기기·옮기기)·배치 상태 사본.
//!
//! - 패널 엔터티는 여기서 한 번 만들고 [`register_panel`]이 늘 같은 것을 돌려준다(배치를 읽어도 새로 만들지 않는다).
//! - 셸 명령(보기 > 도구 창, Alt+숫자)은 패널 **ID**만 가리킨다. 패널이 어느 도크로 옮겨졌든 찾아서 연다.
//! - 메뉴 체크·흐림은 엔터티를 읽지 않고 전역 사본([`DockSnapshot`])을 읽는다(그리는 중 작업대를 다시 빌리지 않게).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::Placement;
use gpui_kit::base::dock::{
    DockArea, DockEvent, DockLayout, DockPlacement, InsertTarget, NodeId, PaneNode, PaneRef, PanelId, PanelView,
    register_panel,
};
use gpui_kit::*;

use super::panel::{DocumentsPanel, PanelSpec, ShellPanel, hidden_in};
use super::skin::{Skin, SkinShared};
use super::{DockSnapshot, ToolState};
use crate::layout::{LayoutPrefs, MIN_CENTER_SIZE, MIN_TOOL_SIZE, ToolSide, clamp_size};
use crate::workbench::Workbench;

/// 배치 형식 판(`layout.json`의 `dock.version`). 바뀌면 옛 파일은 기본 배치로 되돌린다(docs/34 4.4).
pub const LAYOUT_VERSION: usize = 1;

/// 도크 자리(셸 `ToolSide` ↔ 포크 `DockPlacement`).
pub(crate) fn placement(side: ToolSide) -> DockPlacement {
    match side {
        ToolSide::Left => DockPlacement::Left,
        ToolSide::Right => DockPlacement::Right,
        ToolSide::Bottom => DockPlacement::Bottom,
    }
}

pub(crate) fn side_of(p: DockPlacement) -> Option<ToolSide> {
    match p {
        DockPlacement::Left => Some(ToolSide::Left),
        DockPlacement::Right => Some(ToolSide::Right),
        DockPlacement::Bottom => Some(ToolSide::Bottom),
        DockPlacement::Center => None,
    }
}

pub(crate) fn placement_key(p: DockPlacement) -> &'static str {
    match p {
        DockPlacement::Left => "left",
        DockPlacement::Right => "right",
        DockPlacement::Bottom => "bottom",
        DockPlacement::Center => "center",
    }
}

pub(crate) const SIDES: [DockPlacement; 3] = [DockPlacement::Left, DockPlacement::Right, DockPlacement::Bottom];
const ALL: [DockPlacement; 4] = [DockPlacement::Left, DockPlacement::Right, DockPlacement::Bottom, DockPlacement::Center];

/// 창 가장자리(끌어 놓기 띠). 위쪽 도크는 포크에 없다 → 가운데(문서 영역) 위를 나눈다(docs/34 Q1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Bottom,
    Top,
}

impl Edge {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Edge::Left => "left",
            Edge::Right => "right",
            Edge::Bottom => "bottom",
            Edge::Top => "top",
        }
    }
}

/// 앱이 정한 기본 자리: 도크마다 패널 ID(순서대로).
#[derive(Clone, Default)]
pub(crate) struct Defaults {
    pub left: Vec<&'static str>,
    pub right: Vec<&'static str>,
    pub bottom: Vec<&'static str>,
}

impl Defaults {
    pub(crate) fn of(&self, side: ToolSide) -> &[&'static str] {
        match side {
            ToolSide::Left => &self.left,
            ToolSide::Right => &self.right,
            ToolSide::Bottom => &self.bottom,
        }
    }

    pub(crate) fn side_of(&self, id: &str) -> Option<ToolSide> {
        ToolSide::ALL.into_iter().find(|s| self.of(*s).contains(&id))
    }
}

/// 작업대가 가진 도킹 상태.
pub(crate) struct DockHost {
    pub(crate) area: Entity<DockArea>,
    pub(crate) docs: Entity<DocumentsPanel>,
    /// 도구 패널(기본 배치 순서).
    pub(crate) panels: Vec<Entity<ShellPanel>>,
    pub(crate) defaults: Defaults,
    /// 끌기 중 "패널 끌기"인가(스킨의 끌기 생성자가 켠다. 문서 탭·크기 조절 끌기에는 가장자리 띠를 그리지 않는다).
    pub(crate) panel_drag: Rc<Cell<bool>>,
    /// 마지막으로 적은 배치 글(같으면 저장하지 않는다).
    pub(crate) last_saved: RefCell<Option<String>>,
    pub(crate) save_scheduled: Cell<bool>,
    /// 마지막으로 고르거나 연 패널(키보드 옮기기 명령의 대상, 초점이 패널에 없을 때).
    last_panel: Cell<Option<&'static str>>,
    /// 탭 문맥 메뉴를 연 패널(메뉴 명령 한 번에 쓰고 지운다).
    menu_target: Cell<Option<&'static str>>,
    _subscription: Subscription,
}

impl DockHost {
    pub(crate) fn new(
        center: AnyView,
        specs: Vec<(ToolSide, Vec<PanelSpec>)>,
        window: &mut Window,
        cx: &mut Context<Workbench>,
    ) -> Self {
        let docs = DocumentsPanel::new(center, cx);
        let mut panels = Vec::new();
        let mut defaults = Defaults::default();
        for (side, list) in specs {
            for spec in list {
                let id = spec.id;
                match side {
                    ToolSide::Left => defaults.left.push(id),
                    ToolSide::Right => defaults.right.push(id),
                    ToolSide::Bottom => defaults.bottom.push(id),
                }
                panels.push(ShellPanel::new(spec, cx));
            }
        }
        // 배치를 읽을 때(`DockArea::load`) 이름 → 앱이 가진 같은 엔터티. 숨김은 파일의 패널 정보에서.
        {
            let docs = docs.clone();
            register_panel(cx, super::DOCUMENTS, move |_, _, _| Arc::new(docs.clone()) as Arc<dyn PanelView>);
        }
        for panel in &panels {
            let (id, entity) = (panel.read(cx).id, panel.clone());
            register_panel(cx, id, move |ctx, _, cx| {
                let hidden = hidden_in(ctx.info());
                entity.update(cx, |p, _| p.hidden = hidden);
                Arc::new(entity.clone()) as Arc<dyn PanelView>
            });
        }
        let panel_drag = Rc::new(Cell::new(false));
        let shared = Rc::new(SkinShared::new(cx.weak_entity(), panel_drag.clone()));
        let skin = Rc::new(Skin::new(shared.clone()));
        let area = cx.new(|cx| DockArea::new("workbench", Some(LAYOUT_VERSION), window, cx).with_renderer(skin));
        shared.set_area(area.downgrade());
        let subscription = cx.subscribe_in(&area, window, |wb: &mut Workbench, _, ev: &DockEvent, window, cx| {
            if let DockEvent::LayoutChanged = ev {
                wb.dock.after_change(window, cx);
            }
        });
        Self {
            area,
            docs,
            panels,
            defaults,
            panel_drag,
            last_saved: RefCell::new(None),
            save_scheduled: Cell::new(false),
            last_panel: Cell::new(None),
            menu_target: Cell::new(None),
            _subscription: subscription,
        }
    }

    pub(crate) fn panel(&self, id: &str, cx: &App) -> Option<&Entity<ShellPanel>> {
        self.panels.iter().find(|p| p.read(cx).id == id)
    }

    pub(crate) fn pid(entity: &Entity<ShellPanel>) -> PanelId {
        PanelId::from(entity.entity_id())
    }

    /// 패널 ID → 패널 이름(배치 글·사본용).
    pub(crate) fn name_of(&self, pid: PanelId, cx: &App) -> Option<&'static str> {
        if pid == PanelId::from(self.docs.entity_id()) {
            return Some(super::DOCUMENTS);
        }
        self.panels.iter().find(|p| Self::pid(p) == pid).map(|p| p.read(cx).id)
    }

    /// 패널이 든 자리·그룹·그룹의 패널들·고른 칸.
    pub(crate) fn locate(&self, pid: PanelId, cx: &App) -> Option<(DockPlacement, NodeId, Vec<PanelId>, usize)> {
        let area = self.area.read(cx);
        for p in ALL {
            let Some(tree) = area.layout(p) else { continue };
            let Some(node) = tree.find_panel_node(pid) else { continue };
            if let Some(n) = tree.find_node(node)
                && let PaneRef::Tabs { panels, active_ix } = n.kind()
            {
                return Some((p, node, panels.to_vec(), active_ix));
            }
        }
        None
    }

    fn is_visible(&self, pid: PanelId, cx: &App) -> bool {
        if pid == PanelId::from(self.docs.entity_id()) {
            return true;
        }
        // 모르는 패널(자리 지킴이)은 보이지 않는다.
        self.panels.iter().find(|p| Self::pid(p) == pid).is_some_and(|p| !p.read(cx).hidden)
    }

    /// 그룹에서 그려지는 패널(고른 칸이 숨었으면 첫 보이는 패널 — 포크 규칙과 같다).
    fn displayed(&self, panels: &[PanelId], active_ix: usize, cx: &App) -> Option<PanelId> {
        match panels.get(active_ix) {
            Some(p) if self.is_visible(*p, cx) => Some(*p),
            _ => panels.iter().copied().find(|p| self.is_visible(*p, cx)),
        }
    }

    pub(crate) fn region_open(&self, p: DockPlacement, cx: &App) -> bool {
        p == DockPlacement::Center || self.area.read(cx).is_dock_open(p)
    }

    // ───────────── 기본 배치 ─────────────

    /// 기본 배치를 짓는다. `prefs`는 옛 설정 `[layout]`(보임·크기·고른 탭·닫은 탭) — 처음 실행에 사용자 배치를 옮긴다.
    pub(crate) fn apply_defaults(&mut self, prefs: &LayoutPrefs, window: &mut Window, cx: &mut Context<Workbench>) {
        for p in &self.panels {
            let (side, id) = (self.defaults.side_of(p.read(cx).id), p.read(cx).id);
            let hidden = side.is_some_and(|s| prefs.is_tab_closed(s, id));
            p.update(cx, |p, _| p.hidden = hidden);
        }
        let entries: Vec<(ToolSide, Vec<Entity<ShellPanel>>, usize)> = ToolSide::ALL
            .into_iter()
            .filter_map(|side| {
                let ids = self.defaults.of(side);
                let list: Vec<Entity<ShellPanel>> = ids.iter().filter_map(|id| self.panel(id, cx).cloned()).collect();
                if list.is_empty() {
                    return None;
                }
                let current = prefs.current_tab(side, ids);
                let active = current.and_then(|c| ids.iter().position(|i| *i == c)).unwrap_or(0);
                Some((side, list, active))
            })
            .collect();
        let docs = self.docs.clone();
        let prefs = prefs.clone();
        self.area.update(cx, |area, cx| {
            // 먼저 모두 비운다: 같은 패널이 잠깐이라도 두 트리에 있으면 안 된다(docs/34 9절 2).
            for p in SIDES {
                area.remove_dock(p, window, cx);
            }
            area.set_center(DockLayout::tabs().panel(docs), window, cx);
            for (side, list, active) in entries {
                let mut layout = DockLayout::tabs();
                for e in list {
                    layout = layout.panel(e);
                }
                let p = placement(side);
                area.set_dock(p, layout.active_index(active), window, cx);
                // 도크 크기 = 내용 + 안쪽 1px 구분선(스킨이 도크 안에 그린다). 지금 화면과 같은 내용 폭.
                area.set_dock_size(p, px(prefs.slot(side).size + layout_line()), window, cx);
                if !prefs.slot(side).visible && area.is_dock_open(p) {
                    area.toggle_dock(p, window, cx);
                }
            }
        });
        self.after_change(window, cx);
    }

    // ───────────── 명령 ─────────────

    /// 패널이 **어디 있든** 보이고 고른다(닫힌 도크면 연다, 숨겼으면 다시 보인다). 초점은 옮기지 않는다(docs/34 9절 1).
    pub(crate) fn reveal(&mut self, id: &str, window: &mut Window, cx: &mut Context<Workbench>) {
        let Some(entity) = self.panel(id, cx).cloned() else { return };
        entity.update(cx, |p, _| p.hidden = false);
        self.last_panel.set(Some(entity.read(cx).id));
        let pid = Self::pid(&entity);
        let Some((p, node, ..)) = self.locate(pid, cx) else { return };
        self.area.update(cx, |area, cx| {
            // 다른 그룹이 최대화(줌)돼 있으면 풀어야 그 패널이 보인다.
            if area.zoomed_group().is_some_and(|z| z != node) {
                area.set_zoomed_out(window, cx);
            }
            if p != DockPlacement::Center && !area.is_dock_open(p) {
                area.toggle_dock(p, window, cx);
            }
            area.select_panel(pid, window, cx);
        });
        self.after_change(window, cx);
    }

    /// 패널 명령(Alt+6 등): 보이고 골라져 있으면 그 도크를 닫고(가운데면 숨긴다), 아니면 [`Self::reveal`].
    pub(crate) fn toggle(&mut self, id: &str, window: &mut Window, cx: &mut Context<Workbench>) {
        let state = self.tool_state(id, cx);
        match state {
            Some(s) if s.shown => {
                if s.placement == DockPlacement::Center {
                    if let Some(e) = self.panel(id, cx).cloned() {
                        e.update(cx, |p, _| p.hidden = true);
                    }
                    self.after_change(window, cx);
                } else {
                    self.set_dock_open(s.placement, false, window, cx);
                }
            }
            _ => self.reveal(id, window, cx),
        }
    }

    /// 탭 닫기(×) = 숨기기. 지금 탭이면 오른쪽(없으면 왼쪽) 보이는 탭으로. 그룹의 마지막 보이는 탭이면
    /// 그 도크를 닫고 그룹의 숨긴 표시를 지운다(다시 열면 탭이 모두 있다 — 지금 동작과 같다).
    pub(crate) fn close_tab(&mut self, id: &str, window: &mut Window, cx: &mut Context<Workbench>) {
        let Some(entity) = self.panel(id, cx).cloned() else { return };
        let pid = Self::pid(&entity);
        let Some((p, _, panels, active_ix)) = self.locate(pid, cx) else { return };
        let others: Vec<PanelId> = panels.iter().copied().filter(|q| *q != pid && self.is_visible(*q, cx)).collect();
        if others.is_empty() && p != DockPlacement::Center {
            for q in &panels {
                if let Some(e) = self.panels.iter().find(|e| Self::pid(e) == *q).cloned() {
                    e.update(cx, |p, _| p.hidden = false);
                }
            }
            self.set_dock_open(p, false, window, cx);
            return;
        }
        if self.displayed(&panels, active_ix, cx) == Some(pid) {
            let at = panels.iter().position(|q| *q == pid).unwrap_or(0);
            let next = panels[at + 1..]
                .iter()
                .chain(panels[..at].iter().rev())
                .copied()
                .find(|q| others.contains(q));
            if let Some(next) = next {
                self.area.update(cx, |area, cx| area.select_panel(next, window, cx));
            }
        }
        entity.update(cx, |p, _| p.hidden = true);
        self.after_change(window, cx);
    }

    /// 그룹 머리 줄의 숨기기(−): 도크 안이면 그 도크를 닫고, 가운데(문서 영역 옆)면 그 그룹 패널을 숨긴다.
    pub(crate) fn hide_group(&mut self, node: NodeId, window: &mut Window, cx: &mut Context<Workbench>) {
        let (p, panels) = {
            let area = self.area.read(cx);
            let Some(p) = ALL.into_iter().find(|p| area.layout(*p).is_some_and(|t| t.find_node(node).is_some())) else {
                return;
            };
            let panels = area.layout(p).and_then(|t| t.find_node(node)).map(|n| match n.kind() {
                PaneRef::Tabs { panels, .. } => panels.to_vec(),
                PaneRef::Split { .. } => Vec::new(),
            });
            (p, panels.unwrap_or_default())
        };
        if p == DockPlacement::Center {
            for q in panels {
                if let Some(e) = self.panels.iter().find(|e| Self::pid(e) == q).cloned() {
                    e.update(cx, |p, _| p.hidden = true);
                }
            }
            self.after_change(window, cx);
        } else {
            self.set_dock_open(p, false, window, cx);
        }
    }

    /// 도크 열기/닫기(보기 > 도구 창 > 왼쪽·오른쪽·아래). 모두 숨긴 도크를 열면 숨김을 푼다.
    pub(crate) fn toggle_dock(&mut self, side: ToolSide, window: &mut Window, cx: &mut Context<Workbench>) {
        let p = placement(side);
        if self.area.read(cx).is_zoomed() {
            self.area.update(cx, |area, cx| area.set_zoomed_out(window, cx));
        }
        let open = self.area.read(cx).is_dock_open(p);
        self.set_dock_open(p, !open, window, cx);
    }

    /// 도크를 열거나 닫는다(이미 그 상태면 아무것도 안 함). 토글과 달리 실행 시점의 실제 상태를 본다.
    pub(crate) fn set_side_open(&mut self, side: ToolSide, open: bool, window: &mut Window, cx: &mut Context<Workbench>) {
        self.set_dock_open(placement(side), open, window, cx);
    }

    pub(crate) fn set_dock_open(&mut self, p: DockPlacement, open: bool, window: &mut Window, cx: &mut Context<Workbench>) {
        if open {
            let ids: Vec<PanelId> = self.area.read(cx).layout(p).map(|t| t.panels().collect()).unwrap_or_default();
            if ids.is_empty() {
                return;
            }
            if !ids.iter().any(|q| self.is_visible(*q, cx)) {
                for q in &ids {
                    if let Some(e) = self.panels.iter().find(|e| Self::pid(e) == *q).cloned() {
                        e.update(cx, |p, _| p.hidden = false);
                    }
                }
            }
        }
        self.area.update(cx, |area, cx| {
            if area.is_dock_open(p) != open {
                area.toggle_dock(p, window, cx);
            }
        });
        self.after_change(window, cx);
    }

    /// 도크 크기(내용 폭·높이, 논리 픽셀). 도구 창 최소·가운데 최소를 지킨다(지금 `LayoutPrefs::resize`와 같은 규칙).
    pub(crate) fn resize_dock(&mut self, side: ToolSide, requested: f32, container: f32, window: &mut Window, cx: &mut Context<Workbench>) {
        let p = placement(side);
        let others = {
            let area = self.area.read(cx);
            let opp = match side {
                ToolSide::Left => Some(DockPlacement::Right),
                ToolSide::Right => Some(DockPlacement::Left),
                ToolSide::Bottom => None,
            };
            opp.filter(|o| area.is_dock_open(*o)).and_then(|o| area.dock_size(o)).map_or(0.0, |s| s.as_f32())
        };
        let max = (container - others - MIN_CENTER_SIZE).max(MIN_TOOL_SIZE);
        let size = clamp_size(requested, MIN_TOOL_SIZE, max) + layout_line();
        self.area.update(cx, |area, cx| area.set_dock_size(p, px(size), window, cx));
    }

    // ───────────── 옮기기·숨기기·최대화(D4: 탭 문맥 메뉴·키보드 명령) ─────────────

    /// 탭 문맥 메뉴를 연 패널을 적어 둔다(메뉴 명령이 그 패널에 작용한다).
    pub(crate) fn set_menu_target(&self, id: &'static str) {
        self.menu_target.set(Some(id));
        self.last_panel.set(Some(id));
    }

    /// 명령이 작용할 패널: 방금 문맥 메뉴를 연 패널 → 초점이 든 패널 → 마지막으로 고르거나 연 패널.
    pub(crate) fn current_panel(&self, window: &Window, cx: &App) -> Option<&'static str> {
        if let Some(id) = self.menu_target.take() {
            return Some(id);
        }
        let focused = self
            .panels
            .iter()
            .find(|p| p.read(cx).focus_handle(cx).contains_focused(window, cx))
            .map(|p| p.read(cx).id);
        focused.or_else(|| self.last_panel.get().filter(|id| self.panel(id, cx).is_some()))
    }

    /// 패널을 그 가장자리로 옮기고 보인다(키보드·메뉴 길, 끌기와 같은 결과: 가장자리 띠에 놓기).
    /// 이미 그 도크(위쪽은 문서 영역 옆)에 있으면 옮기지 않고 보이기만 한다. 배치 잠금 중에도 명령은 된다(끌기만 막는다).
    pub(crate) fn move_to(&mut self, id: &str, edge: Edge, window: &mut Window, cx: &mut Context<Workbench>) {
        let Some(entity) = self.panel(id, cx).cloned() else { return };
        entity.update(cx, |p, _| p.hidden = false);
        let pid = Self::pid(&entity);
        let Some((now, ..)) = self.locate(pid, cx) else { return };
        let target = match edge {
            Edge::Left => DockPlacement::Left,
            Edge::Right => DockPlacement::Right,
            Edge::Bottom => DockPlacement::Bottom,
            Edge::Top => DockPlacement::Center,
        };
        if now != target {
            if self.area.read(cx).is_zoomed() {
                self.area.update(cx, |area, cx| area.set_zoomed_out(window, cx));
            }
            self.dock_to_edge(pid, edge, window, cx);
        }
        self.reveal(id, window, cx);
    }

    pub(crate) fn move_current(&mut self, edge: Edge, window: &mut Window, cx: &mut Context<Workbench>) {
        if let Some(id) = self.current_panel(window, cx) {
            self.move_to(id, edge, window, cx);
        }
    }

    /// 지금 패널 숨기기(탭 × 와 같다).
    pub(crate) fn hide_current(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        if let Some(id) = self.current_panel(window, cx) {
            self.close_tab(id, window, cx);
        }
    }

    /// 지금 패널의 그룹을 작업 영역 전체로(최대화) / 되돌리기. 최대화 중이면 어느 패널에서 불러도 되돌린다.
    pub(crate) fn toggle_zoom_current(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        if self.area.read(cx).is_zoomed() {
            self.area.update(cx, |area, cx| area.set_zoomed_out(window, cx));
            self.after_change(window, cx);
            return;
        }
        let Some(id) = self.current_panel(window, cx) else { return };
        self.reveal(id, window, cx);
        let Some(entity) = self.panel(id, cx).cloned() else { return };
        let Some((_, node, ..)) = self.locate(Self::pid(&entity), cx) else { return };
        self.area.update(cx, |area, cx| area.set_zoomed_in(node, window, cx));
        self.after_change(window, cx);
    }

    /// 그 패널을 최대화 / 되돌리기(탭·머리 줄·띠 아이콘 두 번 누르기 = `view.dock.zoom`과 같은 동작).
    pub(crate) fn zoom_panel(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Workbench>) {
        self.set_menu_target(id);
        self.toggle_zoom_current(window, cx);
    }

    /// 띠 아이콘 위에 놓기: 끈 패널을 `target` 패널 **앞**에 넣는다(그 패널의 탭 묶음, 다른 도크·다른 띠여도).
    /// 같은 묶음 안 제자리(바로 앞·뒤)면 아무것도 하지 않는다(`None`). 보임·닫힌 도크는 그대로 둔다 —
    /// 띠 안 순서만 바꾸는 끌기가 도크를 열지 않도록. 옮겼으면 `true`.
    pub(crate) fn insert_before(&mut self, dragged: PanelId, target: &str, window: &mut Window, cx: &mut Context<Workbench>) -> bool {
        let Some(slot) = self.insert_before_slot(dragged, target, cx) else { return false };
        let (node, ix) = slot;
        self.area.update(cx, |area, cx| {
            area.move_panel(dragged, InsertTarget::Tabs { node, ix: Some(ix), activate: false }, window, cx)
        });
        self.after_change(window, cx);
        true
    }

    /// 키보드 순서 바꾸기(도구 창 탭에서 Alt+←/→): 패널 `id`를 같은 묶음 안 **보이는** 이웃 너머로 한 칸 옮긴다(`delta` < 0 = 앞).
    /// 숨긴 탭은 건너뛰고, 묶음 끝이면 아무것도 하지 않는다. 고른 탭은 고른 채로 남는다. 옮겼으면 `true`.
    pub(crate) fn step_tab(&mut self, id: &str, delta: isize, window: &mut Window, cx: &mut Context<Workbench>) -> bool {
        let Some(entity) = self.panel(id, cx) else { return false };
        let pid = Self::pid(entity);
        let Some((_, node, panels, active_ix)) = self.locate(pid, cx) else { return false };
        let shown: Vec<usize> = (0..panels.len()).filter(|&i| self.is_visible(panels[i], cx)).collect();
        let Some(k) = shown.iter().position(|&i| panels[i] == pid) else { return false };
        // `before` = 이 칸 앞에 넣는다(그룹 전체 목록 기준, 빠지기 전)
        let before = if delta < 0 {
            match k.checked_sub(1) {
                Some(j) => shown[j],
                None => return false,
            }
        } else {
            if k + 1 >= shown.len() {
                return false;
            }
            shown.get(k + 2).copied().unwrap_or(panels.len())
        };
        let Some(ix) = super::skin::slot_for(&panels, true, pid, before) else { return false };
        let activate = panels.get(active_ix) == Some(&pid);
        self.area.update(cx, |area, cx| area.move_panel(pid, InsertTarget::Tabs { node, ix: Some(ix), activate }, window, cx));
        self.after_change(window, cx);
        true
    }

    /// [`Self::insert_before`]가 넣을 (묶음, 칸). 끄는 동안 표식을 그릴지도 이것으로 정한다.
    pub(crate) fn insert_before_slot(&self, dragged: PanelId, target: &str, cx: &App) -> Option<(NodeId, usize)> {
        let t = self.panel(target, cx)?;
        let tpid = Self::pid(t);
        if tpid == dragged {
            return None;
        }
        let (_, node, panels, _) = self.locate(tpid, cx)?;
        let before = panels.iter().position(|p| *p == tpid)?;
        let ix = super::skin::slot_for(&panels, panels.contains(&dragged), dragged, before)?;
        Some((node, ix))
    }

    /// 창이 줄었을 때 가운데(문서 영역) 최소 폭·높이를 지킨다: 넘치는 만큼 큰 도크부터 줄인다(도구 창 최소 아래로는 안 줄임).
    pub(crate) fn clamp_to(&mut self, container: Size<Pixels>, window: &mut Window, cx: &mut Context<Workbench>) {
        let line = layout_line();
        let (w, h) = (container.width.as_f32(), container.height.as_f32());
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let sizes = {
            let area = self.area.read(cx);
            SIDES.map(|p| area.is_dock_open(p).then(|| area.dock_size(p).map_or(0.0, |s| s.as_f32())).unwrap_or(0.0))
        };
        let floor = MIN_TOOL_SIZE + line;
        let mut new = sizes;
        // 왼·오른: 넘치는 만큼 큰 쪽부터
        let mut over = new[0] + new[1] - (w - MIN_CENTER_SIZE);
        while over > 0.5 {
            let ix = if new[0] >= new[1] { 0 } else { 1 };
            let room = (new[ix] - floor).max(0.0);
            if room <= 0.0 {
                let other = 1 - ix;
                let room = (new[other] - floor).max(0.0);
                if room <= 0.0 {
                    break;
                }
                let cut = room.min(over);
                new[other] -= cut;
                over -= cut;
                continue;
            }
            let cut = room.min(over);
            new[ix] -= cut;
            over -= cut;
        }
        let over = new[2] - (h - MIN_CENTER_SIZE);
        if over > 0.5 {
            new[2] = (new[2] - over).max(floor);
        }
        if new == sizes {
            return;
        }
        self.area.update(cx, |area, cx| {
            for (ix, p) in SIDES.into_iter().enumerate() {
                if new[ix] != sizes[ix] && area.is_dock_open(p) {
                    area.set_dock_size(p, px(new[ix]), window, cx);
                }
            }
        });
    }

    /// 배치 잠금(끌어 옮기기 막기, 크기 조절은 그대로, docs/34 Q7).
    pub(crate) fn set_locked(&mut self, locked: bool, window: &mut Window, cx: &mut Context<Workbench>) {
        self.area.update(cx, |area, cx| area.set_locked(locked, window, cx));
        self.after_change(window, cx);
    }

    /// 기본 배치로 되돌리기(보기 > 도구 창). 숨긴 패널도 다시 보인다. 잠금은 그대로.
    pub(crate) fn reset(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let defaults = crate::layout_default(cx, f32::from(window.viewport_size().width));
        self.apply_defaults(&defaults, window, cx);
    }

    /// 기본 배치에 있는데 지금 배치(읽은 파일)에 없는 패널을 기본 자리로 더한다(새 기능 패널, docs/34 4.4 병합).
    pub(crate) fn merge_missing(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let present: Vec<PanelId> = {
            let area = self.area.read(cx);
            ALL.into_iter().filter_map(|p| area.layout(p)).flat_map(|t| t.panels().collect::<Vec<_>>()).collect()
        };
        let defaults = crate::layout_default(cx, f32::from(window.viewport_size().width));
        for side in ToolSide::ALL {
            let missing: Vec<Entity<ShellPanel>> = self
                .defaults
                .of(side)
                .iter()
                .filter_map(|id| self.panel(id, cx).cloned())
                .filter(|e| !present.contains(&Self::pid(e)))
                .collect();
            if missing.is_empty() {
                continue;
            }
            let p = placement(side);
            self.area.update(cx, |area, cx| {
                let created = !area.has_dock(p);
                for e in missing {
                    area.add_panel(e, p, None, window, cx);
                }
                if created {
                    area.set_dock_size(p, px(defaults.slot(side).size + layout_line()), window, cx);
                    if !defaults.slot(side).visible && area.is_dock_open(p) {
                        area.toggle_dock(p, window, cx);
                    }
                }
            });
        }
    }

    /// 가장자리 띠에 놓기: 그 도크(없거나 닫혔어도)로 옮기고 연다. 위쪽은 가운데를 나눈다.
    pub(crate) fn dock_to_edge(&mut self, pid: PanelId, edge: Edge, window: &mut Window, cx: &mut Context<Workbench>) {
        self.area.update(cx, |area, cx| {
            let placement = match edge {
                Edge::Left => DockPlacement::Left,
                Edge::Right => DockPlacement::Right,
                Edge::Bottom => DockPlacement::Bottom,
                Edge::Top => {
                    if let Some(node) = area.layout(DockPlacement::Center).map(|t| t.root().id()) {
                        area.move_panel(pid, InsertTarget::Split { node, placement: Placement::Top, size: None }, window, cx);
                    }
                    return;
                }
            };
            if !area.has_dock(placement) {
                area.set_dock(placement, DockLayout::tabs(), window, cx);
            }
            let Some(root) = area.layout(placement).map(|t| t.root().clone()) else { return };
            let target = match root.kind() {
                PaneRef::Tabs { .. } => InsertTarget::Tabs { node: root.id(), ix: None, activate: true },
                PaneRef::Split { .. } => InsertTarget::Split {
                    node: root.id(),
                    placement: match edge {
                        Edge::Left => Placement::Left,
                        Edge::Right => Placement::Right,
                        _ => Placement::Bottom,
                    },
                    size: None,
                },
            };
            area.move_panel(pid, target, window, cx);
            if !area.is_dock_open(placement) {
                area.toggle_dock(placement, window, cx);
            }
        });
        self.after_change(window, cx);
    }

    // ───────────── 바뀐 뒤 ─────────────

    /// 배치·숨김이 바뀐 뒤: 빈 도크 닫기, 사본 갱신, 저장 예약, 메뉴 체크·화면 다시 그리기.
    pub(crate) fn after_change(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        self.close_empty_docks(window, cx);
        let snap = self.snapshot(cx);
        let changed = cx.try_global::<DockSnapshot>() != Some(&snap);
        cx.set_global(snap);
        self.schedule_save(cx);
        if changed {
            // 메뉴 체크 표시: 작업대를 고치는 중이라 끝난 뒤에(`refresh_menus`는 작업대를 읽는다).
            cx.defer(|cx| crate::refresh_menus(cx));
        }
        window.refresh();
    }

    /// 보이는 패널이 없는 도크는 닫는다(마지막 패널이 나갔거나 모두 숨겼다). 도크는 남아 가장자리 놓기 대상이 된다.
    fn close_empty_docks(&mut self, window: &mut Window, cx: &mut Context<Workbench>) {
        let empty: Vec<DockPlacement> = SIDES
            .into_iter()
            .filter(|p| {
                let area = self.area.read(cx);
                area.is_dock_open(*p) && !area.layout(*p).is_some_and(|t| t.panels().any(|q| self.is_visible(q, cx)))
            })
            .collect();
        if empty.is_empty() {
            return;
        }
        self.area.update(cx, |area, cx| {
            for p in empty {
                area.toggle_dock(p, window, cx);
            }
        });
    }

    /// 지금 배치의 사본(메뉴 체크·시험·상태 조회).
    pub(crate) fn snapshot(&self, cx: &App) -> DockSnapshot {
        let mut tools = Vec::new();
        for e in &self.panels {
            let id = e.read(cx).id;
            if let Some(s) = self.tool_state(id, cx) {
                tools.push((id.to_string(), s));
            }
        }
        let area = self.area.read(cx);
        DockSnapshot {
            tools,
            open: SIDES.map(|p| area.is_dock_open(p)),
            has_panels: SIDES.map(|p| area.layout(p).is_some_and(|t| t.panels().next().is_some())),
            locked: area.is_locked(),
            zoomed: area.is_zoomed(),
            layout: self.describe(cx),
        }
    }

    pub(crate) fn tool_state(&self, id: &str, cx: &App) -> Option<ToolState> {
        let entity = self.panel(id, cx)?;
        let pid = Self::pid(entity);
        let hidden = entity.read(cx).hidden;
        let (p, _, panels, active_ix) = self.locate(pid, cx)?;
        let selected = self.displayed(&panels, active_ix, cx) == Some(pid);
        Some(ToolState { placement: p, selected, hidden, shown: selected && !hidden && self.region_open(p, cx) })
    }

    /// 배치를 사람이 읽는 글로(시험·로그): `left=[explorer] center=[documents] right(닫힘)=[ai*,sqlref] bottom=[…]`.
    /// 별표 = 그려지는 탭(탭이 둘 이상일 때), `~` = 숨김, `|`·`/` = 가로·세로 분할.
    pub(crate) fn describe(&self, cx: &App) -> String {
        let area = self.area.read(cx);
        let node = |n: &PaneNode| -> String { self.describe_node(n, cx) };
        let mut out = Vec::new();
        for p in [DockPlacement::Left, DockPlacement::Center, DockPlacement::Right, DockPlacement::Bottom] {
            if let Some(t) = area.layout(p) {
                let open = p == DockPlacement::Center || area.is_dock_open(p);
                out.push(format!("{}{}={}", placement_key(p), if open { "" } else { "(닫힘)" }, node(t.root())));
            }
        }
        out.join(" ")
    }

    fn describe_node(&self, n: &PaneNode, cx: &App) -> String {
        match n.kind() {
            PaneRef::Tabs { panels, active_ix } => {
                let shown = self.displayed(panels, active_ix, cx);
                let items: Vec<String> = panels
                    .iter()
                    .map(|p| {
                        let name = self.name_of(*p, cx).unwrap_or("?");
                        let mark = if !self.is_visible(*p, cx) {
                            "~"
                        } else if panels.len() > 1 && shown == Some(*p) {
                            "*"
                        } else {
                            ""
                        };
                        format!("{name}{mark}")
                    })
                    .collect();
                format!("[{}]", items.join(","))
            }
            PaneRef::Split { children, .. } if children.len() == 1 => self.describe_node(&children[0], cx),
            PaneRef::Split { axis, children, .. } => {
                let sep = if axis == Axis::Horizontal { "|" } else { "/" };
                let parts: Vec<String> = children.iter().map(|c| self.describe_node(c, cx)).collect();
                format!("({})", parts.join(sep))
            }
        }
    }

    /// 저장 예약(D2 `persist`). 시험·메모리 설정이면 아무것도 하지 않는다.
    fn schedule_save(&self, cx: &mut Context<Workbench>) {
        super::persist::schedule_save(self, cx);
    }
}

/// 도크 안쪽 구분선 두께(도크 크기에 들어간다).
pub(crate) fn layout_line() -> f32 {
    lumi_theme::layout::LINE.as_f32()
}

