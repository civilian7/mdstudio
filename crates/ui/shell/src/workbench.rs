//! 주 창 화면: 제목 표시줄(앱 메뉴) + 작업 영역(도킹: 가운데 문서 영역 + 왼·오른·아래 도크) + 상태 표시줄.
//!
//! 패널은 맞붙고 사이에 1px 구분선만 있다(2026-10-15 사용자 결정: Islands의 둥근 섬·섬 사이 틈은
//! 작업 공간을 줄여서 쓰지 않는다. 색은 Islands 토큰을 그대로 쓴다).
//!
//! 작업 영역은 포크 `gpui_base::dock::DockArea`다(2026-10-25 사용자 결정 '완전 도킹', docs/34). 처음(M0)에는
//! 도킹이 필요 없어 손으로 짰으나, 도구 창을 끌어 옮기고 탭을 묶고 나누는 지금은 포크의 배치 트리·끌어 놓기·직렬화를
//! 쓰고 모양만 우리 스킨([`crate::dock`])으로 그린다. 기본 배치 화면은 도킹 전과 같다.
//!
//! 도크 안쪽 1px 구분선이 곧 크기 조절 손잡이다(끌면 도구 창 최소·가운데 최소를 지켜 크기를 바꾼다).

use lumi_theme::TextRoleExt as _;
use lumi_theme::layout::{self, IconSize};
use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::ElementExt as _;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, TitleBar, WindowExt as _,
    button::{Button, ButtonVariants as _},
    command::CommandState,
    h_flex,
    menu::{AppMenuBar, DropdownMenu as _, PopupMenuItem},

    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;

use crate::chrome::{self, Bar, Line};
use crate::actions::{OpenCommandPalette, SwitchLanguage, ToggleTheme};
use crate::dock::ResizeDock;

/// 포커스 없는 창의 캡션바 바탕 = 도구 모음 바탕에 앱 바탕을 이 비율로 섞은 색(라이트는 더 밝게, 다크는 더 어둡게).
const INACTIVE_CAPTION_MIX: f32 = 0.7;

/// 캡션바 (바탕, 글자) 덮어쓰기: 창이 활성이면 둘 다 `None`(포크 `TitleBar` 기본), 포커스가 없으면 흐리게.
/// 주 창과 직접 캡션바를 그리는 딸린 창(도움말 창 …)이 같이 쓴다.
pub fn caption_colors(window: &Window, cx: &App) -> (Option<Hsla>, Option<Hsla>) {
    if window.is_window_active() {
        return (None, None);
    }
    let t = cx.theme();
    let bg = hsla(lumi_theme::tokens(crate::current_theme(cx)).component.toolbar.bg);
    (Some(bg.blend(t.background.opacity(INACTIVE_CAPTION_MIX))), Some(t.muted_foreground))
}

/// 딸린 창(도움말·도구 모음·버튼 …)의 캡션바: 주 창과 같은 포크 `TitleBar`(창 단추·끌기·두 번 누르기) + 아이콘 + 제목.
/// 포커스가 없으면 주 창처럼 흐리다([`caption_colors`]).
pub fn window_caption(title: SharedString, icon: gpui_kit::assets::IconName, window: &Window, cx: &App) -> TitleBar {
    let (bg, fg) = caption_colors(window, cx);
    TitleBar::new().when_some(bg, |t, c| t.bg(c)).when_some(fg, |t, c| t.text_color(c)).child(
        h_flex()
            .debug_selector(|| "lumi-window-caption".to_string())
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(layout::gap_md(cx))
            .px(layout::gap_md(cx))
            .child(chrome::icon(icon, IconSize::Small, cx))
            .child(div().truncate().child(title)),
    )
}
use crate::dock::host::{DockHost, Edge};
use crate::dock::panel::PanelSpec;
use crate::layout::ToolSide;
use crate::palette;
use crate::prefs::{shell_prefs, update_shell_prefs};
use crate::registry::ActionRegistry;

/// 도구 창 하나: 머리글 제목(문구 키)과 내용 뷰. [`ToolWindow::tab`]을 더하면 머리글이 탭 줄이 된다.
pub struct ToolWindow {
    /// 패널 ID(탭 없는 도구 창, 배치 파일·명령이 가리킨다). 없으면 `tool-{자리}`.
    pub id: Option<SharedString>,
    pub title_key: SharedString,
    pub icon: Option<gpui_kit::assets::IconName>,
    pub view: AnyView,
    /// 탭(2개 이상이면 머리글에 탭 줄). 고른 탭은 설정(`layout.tabs`)에 남는다.
    pub tabs: Vec<ToolTab>,
}

/// 탭 도구 창의 탭 하나. 여는 명령은 [`crate::register_tool_panel`]. [`ToolTab::closable`]이면 탭에 닫기(×)가 있다
/// (누르면 숨긴다: 이웃 탭으로, 마지막이면 도구 창을 닫는다. 그 탭을 여는 명령이 다시 연다).
pub struct ToolTab {
    /// 안정된 ID(설정에 저장, 명령이 가리킨다).
    pub id: SharedString,
    pub title_key: SharedString,
    pub icon: Option<gpui_kit::assets::IconName>,
    pub view: AnyView,
    /// 탭 이름 뒤 배지(개수 등). 앱 화면이 스스로 그리고 바뀔 때 스스로 다시 그린다(빈 화면이면 안 보인다).
    pub badge: Option<AnyView>,
    /// 닫기(×)가 있다.
    pub closable: bool,
}

impl ToolTab {
    pub fn new(
        id: impl Into<SharedString>,
        title_key: impl Into<SharedString>,
        view: impl Into<AnyView>,
    ) -> Self {
        Self {
            id: id.into(),
            title_key: title_key.into(),
            icon: None,
            view: view.into(),
            badge: None,
            closable: false,
        }
    }

    /// 탭에 닫기(×)를 둔다.
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    pub fn icon(mut self, icon: impl Into<gpui_kit::assets::IconName>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// 탭 이름 뒤에 그릴 배지 화면(예: 문제 개수).
    pub fn badge(mut self, view: impl Into<AnyView>) -> Self {
        self.badge = Some(view.into());
        self
    }
}

impl ToolWindow {
    pub fn new(title_key: impl Into<SharedString>, view: impl Into<AnyView>) -> Self {
        Self {
            id: None,
            title_key: title_key.into(),
            icon: None,
            view: view.into(),
            tabs: Vec::new(),
        }
    }

    /// 패널 ID(탭 없는 도구 창). 배치 파일에 남으므로 정한 뒤 바꾸지 않는다.
    pub fn id(mut self, id: impl Into<SharedString>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// 탭들로 만든 도구 창. 첫 탭이 기본이다.
    pub fn tabbed(tabs: Vec<ToolTab>) -> Self {
        let first = tabs.first().expect("탭이 하나 이상 있어야 한다");
        Self {
            id: None,
            title_key: first.title_key.clone(),
            icon: first.icon.clone(),
            view: first.view.clone(),
            tabs,
        }
    }

    pub fn icon(mut self, icon: impl Into<gpui_kit::assets::IconName>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

/// 주 창을 채우는 앱 화면들. 가운데는 필수, 도구 창과 상태 표시줄 앱 영역은 선택이다.
/// 활동 바(왼쪽 사이드바)의 오른쪽 누르기 메뉴를 끈 앱의 표식.
pub(crate) struct ActivityContextMenuOff;
impl Global for ActivityContextMenuOff {}

/// 활동 바(왼쪽 사이드바)의 오른쪽 누르기 메뉴를 켜고 끈다(기본 켬). 끄면 단추·빈 자리의 오른쪽 누르기가 아무 일도 하지 않는다.
pub fn set_activity_context_menu(cx: &mut App, enabled: bool) {
    if enabled {
        if cx.has_global::<ActivityContextMenuOff>() {
            cx.remove_global::<ActivityContextMenuOff>();
        }
    } else {
        cx.set_global(ActivityContextMenuOff);
    }
}

pub struct WorkbenchParts {
    pub center: AnyView,
    pub left: Option<ToolWindow>,
    pub right: Option<ToolWindow>,
    pub bottom: Option<ToolWindow>,
    /// 상태 표시줄 왼쪽(넓은 칸)에 그릴 앱 화면. 없으면 "준비"를 쓴다.
    pub status: Option<AnyView>,
    /// 제목 표시줄 오른쪽(명령 찾기 칸과 언어 단추 사이)에 그릴 앱 화면: 알림 종·진행 표시 등(상태 표시줄이 기본 숨김이라,
    /// 2026-10-30 안 A). 없으면 아무것도 그리지 않는다.
    pub title_status: Option<AnyView>,
    /// 주 도구 모음에 끼울 앱 위젯(콤보 상자 등): (묶음, 순서, 화면). 같은 묶음의 단추들 사이에 순서대로 놓인다.
    pub toolbar_widgets: Vec<(SharedString, u32, AnyView)>,
}

/// 활동 바 항목: 도구 창 패널(이름) 또는 레지스트리 명령.
#[derive(Clone)]
enum ActEnt {
    Tool(&'static str),
    Act(SharedString),
}

/// 주 창 화면.
pub struct Workbench {
    focus_handle: FocusHandle,
    app_name: SharedString,
    parts: WorkbenchParts,
    menu_bar: Entity<AppMenuBar>,
    palette: Entity<CommandState>,
    palette_open: bool,
    /// 캡션바 검색 입력란의 창 좌표(명령 팔레트를 그 아래에 띄우는 데 쓴다).
    search_bounds: Rc<Cell<Bounds<Pixels>>>,
    /// 작업 영역 도킹(포크 `DockArea` + 앱 패널).
    pub(crate) dock: DockHost,
    /// 도크 영역의 지난 그리기 크기(창이 줄 때 가운데 최소를 지키는 데 쓴다).
    dock_region: Rc<Cell<Size<Pixels>>>,
    /// 활동 바의 지난 그리기 높이(넘침 계산용). 바뀌면 다시 그린다.
    activity_h: Rc<Cell<Pixels>>,
    /// 주 도구 모음의 지난 그리기 경계(키보드로 연 사용자 지정 메뉴를 그 아래 붙인다).
    toolbar_bounds: Rc<Cell<Bounds<Pixels>>>,
    /// 도구 모음에서 처음 넘친 칸 번호(없으면 모두 들어감). 그린 뒤 재고, 바뀌면 다시 그린다.
    toolbar_fit: Rc<Cell<Option<usize>>>,
    /// 열린 도구 모음 사용자 지정 메뉴(메뉴, 위치, 닫힘 구독).
    toolbar_menu: Option<(Entity<gpui_kit::component::menu::PopupMenu>, Point<Pixels>, Subscription)>,
    _subscriptions: Vec<Subscription>,
}

/// 토큰 색 → GPUI 색(옛 경로 호환: 새 코드는 `lumi_theme::hsla` 또는 `lumi_shell::chrome::hsla`).
pub use lumi_theme::hsla;

impl Workbench {
    pub(crate) fn new(
        app_name: SharedString,
        mut parts: WorkbenchParts,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let specs: Vec<(ToolSide, Vec<PanelSpec>)> = [
            (ToolSide::Left, parts.left.take()),
            (ToolSide::Right, parts.right.take()),
            (ToolSide::Bottom, parts.bottom.take()),
        ]
        .into_iter()
        .filter_map(|(side, tool)| tool.map(|t| (side, panel_specs(side, t))))
        .collect();
        let mut dock = DockHost::new(parts.center.clone(), specs, window, cx);
        crate::dock::persist::restore_or_default(&mut dock, window, cx);
        let menu_bar = AppMenuBar::new(cx);
        let palette = cx.new(|cx| CommandState::new(window, cx));
        // 창이 활성·비활성이 되면 캡션바 색이 바뀌어야 하니 다시 그린다(Windows 표준: 포커스 없는 창의 캡션바는 흐리다).
        let active_sub = cx.observe_window_activation(window, |_, _, cx| cx.notify());
        // 창 위치·크기가 바뀌면 설정에 적는다(저장은 조용해진 뒤 한 번).
        let bounds_sub = cx.observe_window_bounds(window, |_, window, cx| {
            // 명령줄(`--size`·`--pos`·`--monitor`)로 정한 창 자리는 이번 실행만 — 저장해 둔 자리를 덮지 않는다
            if crate::window_place::window_override(cx).is_some() {
                return;
            }
            let (bounds, maximized) = match window.window_bounds() {
                WindowBounds::Windowed(b) => (b, false),
                WindowBounds::Maximized(b) | WindowBounds::Fullscreen(b) => (b, true),
            };
            // 창이 있는 모니터(같은 좌표의 다른 모니터를 구별, docs/24 '창 위치 복구')
            let monitor = crate::window_place::current_monitor(window, cx);
            update_shell_prefs(cx, |p| {
                // 위치 기억을 끈 앱은 적지 않는다(저장해 둔 값은 그대로 — 다시 켜면 돌아온다)
                if !p.window.remember {
                    return;
                }
                p.window.maximized = maximized;
                p.window.x = bounds.origin.x.as_f32();
                p.window.y = bounds.origin.y.as_f32();
                p.window.width = bounds.size.width.as_f32();
                p.window.height = bounds.size.height.as_f32();
                p.window.monitor = monitor.clone();
            });
        });
        Self {
            focus_handle: cx.focus_handle(),
            app_name,
            parts,
            menu_bar,
            palette,
            palette_open: false,
            search_bounds: Rc::default(),
            dock,
            dock_region: Rc::default(),
            activity_h: Rc::default(),
            toolbar_bounds: Rc::default(),
            toolbar_fit: Rc::default(),
            toolbar_menu: None,
            _subscriptions: vec![bounds_sub, active_sub],
        }
    }

    pub(crate) fn menu_bar(&self) -> &Entity<AppMenuBar> {
        &self.menu_bar
    }

    /// 명령 팔레트를 연다. 이미 열려 있으면 입력란에 초점만 준다. 화면은 [`palette::view`](crate::palette).
    pub fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 확인(Enter)으로 닫힐 때는 on_close 가 불리지 않을 수 있어, 실제로 대화상자가 떠 있는지도 본다.
        if self.palette_open && window.has_active_dialog(cx) {
            self.palette.read(cx).focus_handle(cx).focus(window, cx);
            return;
        }
        self.palette_open = true;
        self.palette.update(cx, |p, cx| p.set_query("", window, cx));
        let owner = cx.weak_entity();
        let on_closed: Rc<dyn Fn(&mut App)> = Rc::new(move |cx| {
            _ = owner.update(cx, |wb, _| wb.palette_open = false);
        });
        palette::view::open(self.palette.clone(), self.search_bounds.get(), on_closed, window, cx);
    }

    fn on_resize_drag(&mut self, e: &DragMoveEvent<ResizeDock>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(side) = crate::dock::host::side_of(e.drag(cx).0) else { return };
        let b = e.bounds;
        let pos = e.event.position;
        // 패널이 맞붙어 있으므로 마우스 위치가 곧 구분선 위치다(작업 영역 기준).
        let (requested, container) = match side {
            ToolSide::Left => ((pos.x - b.left()).as_f32(), b.size.width.as_f32()),
            ToolSide::Right => ((b.right() - pos.x).as_f32(), b.size.width.as_f32()),
            ToolSide::Bottom => ((b.bottom() - pos.y).as_f32(), b.size.height.as_f32()),
        };
        self.dock.resize_dock(side, requested, container, window, cx);
    }

    /// 끄는 동안 창 가장자리 띠(닫혔거나 빈 도크 쪽 + 위). 열린 도크 위에는 두지 않는다(그 도크 탭 줄이 받아야 한다).
    fn edge_zone(&self, edge: Edge, inset: (Pixels, Pixels), cx: &mut Context<Self>) -> impl IntoElement {
        let key = edge.key();
        let accent = cx.theme().primary;
        let band = layout::row_h(cx);
        div()
            .id(SharedString::from(format!("lumi-shell-edge-{key}")))
            .debug_selector(move || format!("lumi-shell-edge-{key}"))
            .absolute()
            .map(|d| match edge {
                Edge::Left => d.left_0().top_0().h_full().w(band),
                Edge::Right => d.right_0().top_0().h_full().w(band),
                Edge::Bottom => d.left_0().bottom_0().w_full().h(band),
                Edge::Top => d.left(inset.0).right(inset.1).top_0().h(band),
            })
            .drag_over::<gpui_kit::base::dock::DragPanel>(move |s, _, _, _| s.bg(accent.opacity(0.25)))
            .on_drop(cx.listener(move |this, drag: &gpui_kit::base::dock::DragPanel, window, cx| {
                this.dock.panel_drag.set(false);
                this.dock.dock_to_edge(drag.panel(), edge, window, cx);
            }))
    }

    /// 도구 창 패널 `id`를 보이기/감추기하는 레지스트리 명령의 액션(툴팁 단축키·넘침 메뉴용).
    fn tool_command(id: &str, cx: &App) -> Option<(SharedString, Box<dyn Action>)> {
        let reg = ActionRegistry::global(cx);
        reg.specs()
            .iter()
            .find(|s| s.action().as_any().downcast_ref::<crate::actions::ToggleToolTab>().is_some_and(|a| a.tab == id))
            .map(|s| (SharedString::from(reg.title(s.id(), lumi_i18n::global())), s.action().boxed_clone()))
    }

    /// 활동 바(docs/34 D8, VS Code 모양): 창 왼쪽 가장자리 폭 고정 세로 줄. 위에서 아래로 왼쪽 도크 패널 | 아래 도크 패널 |
    /// 오른쪽 도크 패널(문서 영역 옆 포함) | 빠른 동작 …(공백)… 관리. 구역 사이는 1px 선, 구역 안 순서는 도킹 탭 순서.
    ///
    /// 도구 창 단추: 누르면 보이기/감추기(`dock.toggle`: 보이면 그 패널을 고르고, 이미 고른 패널이면 감춤), 두 번 누르면 최대화,
    /// 보이는(고른) 패널은 왼쪽 2px 주색 막대 + 탭 호버 바탕, 툴팁 = 이름 + 단축키, 문제 개수 같은 배지는 오른쪽 위에.
    /// 끌기: 아이콘을 탭처럼 끌어(`DragPanel`) 다른 아이콘 앞·구역 빈 곳(그 도크로)·도크 탭 줄에 놓는다(Esc 취소, 배치 잠금 존중).
    /// 높이가 모자라면 들어가는 만큼만 그리고 나머지는 `…` 넘침 메뉴(관리 묶음은 늘 보인다). 우클릭 = 사용자 지정 메뉴.
    fn render_activity_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        use crate::activity_bar as act;
        use crate::dock::DockPlacement as P;
        let cell = layout::activity_w(cx);
        let pad = layout::gap_sm(cx);
        let sep_h = layout::LINE + layout::gap_sm(cx) * 2.;
        let colors = chrome::tab_colors(cx);
        let accent = cx.theme().primary;
        let droppable = !self.dock.area.read(cx).is_locked();
        let flag = self.dock.panel_drag.clone();
        let dragging = droppable && cx.has_active_drag() && flag.get();

        let tool_ids = |ps: &[P], cx: &App| -> Vec<ActEnt> {
            let area = self.dock.area.read(cx);
            ps.iter()
                .filter_map(|p| area.layout(*p))
                .flat_map(|t| t.panels().filter_map(|q| self.dock.name_of(q, cx)).filter(|n| *n != crate::dock::DOCUMENTS).collect::<Vec<_>>())
                .map(ActEnt::Tool)
                .collect()
        };
        let mut groups: Vec<(&'static str, Option<Edge>, Vec<ActEnt>)> = vec![
            ("left", Some(Edge::Left), tool_ids(&[P::Left], cx)),
            ("bottom", Some(Edge::Bottom), tool_ids(&[P::Bottom], cx)),
            ("right", Some(Edge::Right), tool_ids(&[P::Right, P::Center], cx)),
        ];
        // 빠른 동작은 기본 순서의 백의 자리가 다르면 구분선으로 나눈다(파일 | 편집 | 서식 …)
        const QUICK_KEYS: [&str; 10] = ["quick", "quick-1", "quick-2", "quick-3", "quick-4", "quick-5", "quick-6", "quick-7", "quick-8", "quick-9"];
        let quick_first = cx.global::<crate::ShellRuntime>().config.activity_quick_first;
        let mut quick: Vec<(&'static str, Option<Edge>, Vec<ActEnt>)> = Vec::new();
        for (i, g) in act::quick_groups(cx).into_iter().enumerate() {
            quick.push((QUICK_KEYS[i.min(QUICK_KEYS.len() - 1)], None, g.into_iter().map(ActEnt::Act).collect()));
        }
        if quick_first {
            // 새 문서·열기 같은 빠른 동작이 맨 위(넘칠 때도 도구 창 단추보다 먼저 남는다)
            quick.append(&mut groups);
            groups = quick;
        } else {
            groups.append(&mut quick);
        }
        let manage: Vec<SharedString> = act::manage_items(cx);

        // 들어가는 만큼만: 관리 묶음 높이를 빼고 가운데 항목을 센다.
        let height = self.activity_h.get();
        let manage_h = cell * manage.len() as f32 + if manage.is_empty() { Pixels::ZERO } else { sep_h };
        let capacity = (height - pad * 2. - manage_h).as_f32().max(0.0);
        let sizes: Vec<usize> = groups.iter().map(|(.., e)| e.len()).filter(|n| *n > 0).collect();
        let mut remaining = if height > Pixels::ZERO {
            act::fit_count(&sizes, cell.as_f32(), sep_h.as_f32(), cell.as_f32(), capacity)
        } else {
            usize::MAX
        };
        let mut overflow: Vec<ActEnt> = Vec::new();
        for (_, _, ents) in groups.iter_mut() {
            let take = ents.len().min(remaining);
            remaining -= take;
            overflow.extend(ents.split_off(take));
        }
        // 비어 있는 도크 구역은 끄는 동안만 놓을 자리로 남긴다.
        groups.retain(|(_, edge, ents)| !ents.is_empty() || (dragging && edge.is_some()));

        let reg = ActionRegistry::global(cx);
        let tr = lumi_i18n::global();
        // 보이는 도구 창 표시 점: 칸 오른쪽 위 구석에서 조금 들여(작은 간격), 아이콘 간격만 한 크기
        let (dot_inset, dot) = (layout::gap_sm(cx), layout::gap_icon(cx));
        let shell_cell = |sel: String, selected: bool, child: AnyElement| -> Stateful<Div> {
            div()
                .id(SharedString::from(format!("{sel}-cell")))
                .relative()
                .flex_none()
                .size(cell)
                .flex()
                .items_center()
                .justify_center()
                .child(child)
                // 보이는 도구 창 표시: 오른쪽 위의 작은 점 하나(2026-11-11 사용자 결정 — 예전에는 왼쪽 2px 띠 + 바탕)
                .when(selected, |d| d.child(div().absolute().top(dot_inset).right(dot_inset).size(dot).rounded_full().bg(accent)))
        };
        let divider = |cx: &App| div().flex_none().w_full().px(layout::gap_md(cx)).py(layout::gap_sm(cx)).child(chrome::panel_divider(Line::Inner, cx));
        let mut body = v_flex().w_full().flex_1().min_h_0().overflow_hidden().py(pad);
        let mut first = true;
        for (key, edge, ents) in groups {
            if !first {
                body = body.child(divider(cx));
            }
            first = false;
            let mut buttons: Vec<AnyElement> = Vec::new();
            let mut act_ix = 0usize;
            for ent in ents {
                match ent {
                    ActEnt::Tool(id) => {
                        let Some(entity) = self.dock.panel(id, cx).cloned() else { continue };
                        let panel = entity.read(cx);
                        let icon = panel.icon.clone().unwrap_or(gpui_kit::assets::IconName::LayoutDashboard);
                        let title = SharedString::from(t!(&panel.title_key).to_string());
                        let badge = panel.badge.clone();
                        let shown = self.dock.tool_state(id, cx).is_some_and(|s| s.shown);
                        let sel = format!("lumi-shell-strip-{id}");
                        let mut b = chrome::icon_button(SharedString::from(sel.clone()), icon.clone(), IconSize::Large, cx)
                            .text_color(if shown { colors.fg } else { colors.fg_muted });
                        b = match Self::tool_command(id, cx) {
                            Some((_, a)) => b.tooltip_with_action(title.clone(), a.as_ref(), None),
                            None => b.tooltip(title.clone()),
                        };
                        let b = b.on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                            // 첫 누르기가 이미 보이기/감추기를 했다 → 두 번째는 최대화만(보이게 한 뒤).
                            if ev.click_count() >= 2 {
                                this.dock.zoom_panel(id, window, cx);
                            } else {
                                this.dock.toggle(id, window, cx);
                            }
                        }));
                        let pid = DockHost::pid(&entity);
                        let mut c = shell_cell(sel.clone(), shown, b.into_any_element())
                            .debug_selector(move || sel.clone())
                            .when_some(badge, |d, badge| d.child(div().absolute().top_0().right_0().child(badge)));
                        if droppable {
                            if let Some((_, source, ..)) = self.dock.locate(pid, cx) {
                                let drag = gpui_kit::base::dock::DragPanel::new(pid, source);
                                c = crate::dock::skin::attach_panel_drag(c, drag, Some(icon), title, flag.clone(), cx);
                            }
                            // 표식 판단에 쓸 그 패널의 묶음(그리는 지금 값; 끄는 동안 배치는 바뀌지 않는다).
                            let group: Option<Rc<Vec<gpui_kit::base::dock::PanelId>>> =
                                self.dock.locate(pid, cx).map(|(_, _, panels, _)| Rc::new(panels));
                            c = c
                                .drag_over::<gpui_kit::base::dock::DragPanel>(move |s, drag, _, _| {
                                    let ok = group.as_ref().is_some_and(|panels| {
                                        let before = panels.iter().position(|p| *p == pid).unwrap_or(0);
                                        drag.panel() != pid
                                            && crate::dock::skin::slot_for(panels, panels.contains(&drag.panel()), drag.panel(), before).is_some()
                                    });
                                    if ok { s.border_t_2().border_color(accent) } else { s }
                                })
                                .on_drop(cx.listener(move |this, drag: &gpui_kit::base::dock::DragPanel, window, cx| {
                                    this.dock.panel_drag.set(false);
                                    this.dock.insert_before(drag.panel(), id, window, cx);
                                    cx.stop_propagation();
                                }));
                        }
                        buttons.push(c.into_any_element());
                    }
                    ActEnt::Act(id) => {
                        let sel = format!("lumi-activity-{id}");
                        let on = reg.get(&id).is_some_and(|s| s.is_checked(cx));
                        let target = id.clone();
                        let button = chrome::command_button(id.clone()).icon_size(IconSize::Large).id(sel.clone()).into_any_element();
                        let c = shell_cell(sel.clone(), on, button)
                            .debug_selector(move || sel.clone())
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                                    cx.stop_propagation();
                                    this.open_activity_menu(Some(ev.position), Some(target.clone()), window, cx);
                                }),
                            );
                        let at = act_ix;
                        act_ix += 1;
                        buttons.push(Self::reorderable(c, act::QUICK, at, &id, droppable, accent, reg).into_any_element());
                    }
                }
            }
            let empty = buttons.is_empty();
            let mut zone = v_flex()
                .id(SharedString::from(format!("lumi-shell-activity-{key}")))
                .debug_selector(move || format!("lumi-shell-activity-{key}"))
                .w_full()
                .flex_none()
                .items_center()
                .when(empty, |d| d.h(cell / 2.))
                .children(buttons);
            if let (Some(edge), true) = (edge, droppable) {
                zone = zone
                    .drag_over::<gpui_kit::base::dock::DragPanel>(move |s, _, _, _| s.bg(accent.opacity(0.25)))
                    .on_drop(cx.listener(move |this, drag: &gpui_kit::base::dock::DragPanel, window, cx| {
                        this.dock.panel_drag.set(false);
                        this.dock.dock_to_edge(drag.panel(), edge, window, cx);
                    }));
            }
            body = body.child(zone);
        }
        if !overflow.is_empty() {
            body = body.child(
                div().flex_none().size(cell).flex().items_center().justify_center().child(
                    Button::new("lumi-activity-overflow")
                        .debug_selector(|| "lumi-activity-overflow".into())
                        .ghost()
                        .icon(Icon::new(gpui_kit::assets::IconName::Ellipsis))
                        .with_size(chrome::icon_button_size(IconSize::Large, cx))
                        .tooltip(t!("shell.activity.overflow"))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            let at = window.mouse_position();
                            let rest = overflow.clone();
                            this.open_popup(Some(at), window, cx, move |mut menu, _, cx| {
                                let reg = ActionRegistry::global(cx);
                                let tr = lumi_i18n::global();
                                for ent in &rest {
                                    match ent {
                                        ActEnt::Tool(id) => {
                                            if let Some((title, action)) = Self::tool_command(id, cx) {
                                                menu = menu.menu_with_check(title, crate::dock::is_shown(cx, id), action);
                                            }
                                        }
                                        ActEnt::Act(id) => {
                                            if let Some(spec) = reg.get(id) {
                                                menu = menu.menu_with_check_and_disabled(
                                                    reg.title(id, tr),
                                                    spec.is_checked(cx),
                                                    spec.action().boxed_clone(),
                                                    !spec.is_enabled(cx),
                                                );
                                            }
                                        }
                                    }
                                }
                                menu
                            });
                        })),
                ),
            );
        }
        let manage_cells: Vec<AnyElement> = manage
            .into_iter()
            .enumerate()
            .map(|(at, id)| {
                let sel = format!("lumi-activity-{id}");
                let target = id.clone();
                let key = id.clone();
                let button = chrome::command_button(id).icon_size(IconSize::Large).id(sel.clone()).into_any_element();
                let c = shell_cell(sel.clone(), false, button)
                    .debug_selector(move || sel.clone())
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.open_activity_menu(Some(ev.position), Some(target.clone()), window, cx);
                        }),
                    );
                Self::reorderable(c, act::MANAGE, at, &key, droppable, accent, reg).into_any_element()
            })
            .collect();
        let has_manage = !manage_cells.is_empty();
        let measured = self.activity_h.clone();
        let tokens = lumi_theme::tokens(crate::current_theme(cx));
        v_flex()
            .id("lumi-shell-activity-bar")
            .debug_selector(|| "lumi-shell-activity-bar".into())
            .aria_label(SharedString::from(tr.tr("shell.activity.label")))
            .flex_none()
            .h_full()
            .w(cell)
            .items_center()
            .bg(hsla(tokens.component.toolbar.bg))
            .on_prepaint(move |bounds, window, cx| {
                if (measured.get() - bounds.size.height).abs() > layout::LINE / 2. {
                    measured.set(bounds.size.height);
                    // 그리는 도중에는 `refresh` 가 무시된다 → 그리기가 끝난 뒤
                    window.defer(cx, |window, _| window.refresh());
                }
            })
            // 위/아래 화살표 = 앞뒤 단추로(Tab 순서와 같다).
            .on_key_down(cx.listener(|_, ev: &KeyDownEvent, window, cx| match ev.keystroke.key.as_str() {
                "down" => window.focus_next(cx),
                "up" => window.focus_prev(cx),
                _ => {}
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_activity_menu(Some(ev.position), None, window, cx);
                }),
            )
            .child(body)
            .when(has_manage, |d| {
                d.child(divider(cx)).child(
                    v_flex()
                        .id("lumi-shell-activity-manage")
                        .debug_selector(|| "lumi-shell-activity-manage".into())
                        .flex_none()
                        .w_full()
                        .pb(pad)
                        .items_center()
                        .children(manage_cells),
                )
            })
            .into_any_element()
    }

    /// 활동 바 빠른 동작·관리 단추에 끌어 순서 바꾸기를 단다(같은 묶음 안에서만, 배치 잠금이면 끌기 없음).
    /// 놓을 자리는 단추 위쪽 2px 주색 막대. 결과는 `[activitybar] order`에 저장된다.
    fn reorderable(cell: Stateful<Div>, group: &'static str, at: usize, id: &SharedString, enabled: bool, accent: Hsla, reg: &ActionRegistry) -> Stateful<Div> {
        if !enabled {
            return cell;
        }
        let (icon, label) = (reg.get(id).and_then(|s| s.icon_name().cloned()), SharedString::from(reg.title(id, lumi_i18n::global())));
        let scope = SharedString::from(format!("activity-{group}"));
        let cell = crate::reorder::attach_source(cell, true, scope.clone(), at, id.clone(), icon, label.clone());
        // 키보드 대안: 단추에 초점이 있을 때 Alt+↑/↓ 로 같은 묶음 안에서 한 칸 옮긴다(Tab 으로 단추에 간다)
        let key_id = id.clone();
        let cell = cell.aria_label(SharedString::from(lumi_i18n::t!("shell.activity.item_aria", name = label.to_string())));
        let (back_id, fwd_id) = (key_id.clone(), key_id);
        let cell = cell
            .key_context(crate::reorder::KEY_CONTEXT_V)
            .on_action(move |_: &crate::reorder::MoveBack, _, cx| {
                crate::activity_bar::move_item(cx, &back_id, -1);
            })
            .on_action(move |_: &crate::reorder::MoveForward, _, cx| {
                crate::activity_bar::move_item(cx, &fwd_id, 1);
            });
        crate::reorder::attach_target(
            cell,
            scope,
            at,
            true,
            accent,
            std::rc::Rc::new(move |from, to, cx| crate::activity_bar::can_drag(cx, group, from, to)),
            std::rc::Rc::new(move |from, to, _, cx| {
                crate::activity_bar::drag_item(cx, group, from, to);
            }),
        )
    }

    /// 활동 바 사용자 지정 메뉴를 연다(`on` = 누른 단추의 명령 ID: 있으면 위/아래 이동이 먼저 나온다).
    pub fn open_activity_menu(&mut self, position: Option<Point<Pixels>>, on: Option<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        // 앱이 활동 바의 오른쪽 누르기 메뉴를 껐으면(`set_activity_context_menu`) 마우스로는 열지 않는다(명령으로 여는 것은 그대로)
        if position.is_some() && cx.has_global::<ActivityContextMenuOff>() {
            return;
        }
        let at = position.unwrap_or_else(|| point(layout::activity_w(cx), Bar::Bar.height(cx)));
        self.open_popup(Some(at), window, cx, move |menu, window, cx| {
            crate::activity_bar::fill_menu(menu, on.clone(), window, cx)
        });
    }

    fn render_title_bar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 정보 대화상자와 같은 출처(ShellConfig.version)
        let (version, logo) = {
            let config = &cx.global::<crate::ShellRuntime>().config;
            (config.version.clone(), config.logo.clone())
        };
        let theme = cx.theme();
        // 다른 입력란(포크 `Input`, 패널 찾기 칸 `SearchInput`)과 같은 토큰: 바탕 `input_background()`, 테두리 `input` 1px,
        // 호버해도 테두리는 그대로(전에는 `secondary` 바탕 + 호버 때 `muted_foreground` 테두리라 이 칸만 진하게 보였다, 2026-10-29).
        let (box_bg, box_border, muted) = (theme.input_background(), theme.input, theme.muted_foreground);
        // 캡션바 검색: 입력란 모양(안내 글 · 단축키 키캡 · 돋보기). 누르면 명령 팔레트가 열린다.
        let kbd = gpui_kit::component::kbd::Kbd::binding_for_action(&OpenCommandPalette, None, window);
        let search_box = h_flex()
            .id("lumi-shell-palette")
            .relative()
            .child({
                let cell = self.search_bounds.clone();
                canvas(move |bounds, _, _| cell.set(bounds), |_, _, _, _| {})
                    .absolute()
                    .size_full()
            })
            // 실제 입력을 받는 칸이 아니라 누르면 팔레트가 열리는 버튼이다 — 폭은 내용만큼(안내 글 + 키캡 + 돋보기). 예전에는 패널 찾기
            // 입력란 폭(240)으로 고정해 빈 칸이 넓었다(2026-11-12 사용자 지적).
            .flex_none()
            // 제목 표시줄(포크 고정 34px) 안 입력란 모양: UI 13px 일 때 26
            .h(px(layout::scale(lumi_theme::ui_font_size(cx).as_f32(), 26.0)))
            .px(layout::pad_x(cx))
            .gap(layout::gap_md(cx))
            .items_center()
            // 입력란이므로 컨트롤 반지름(S2)
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(box_border)
            .bg(box_bg)
            .cursor_pointer()
            .debug_selector(|| "lumi-shell-palette".to_string())
            .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenCommandPalette), cx))
            .child(div().flex_none().whitespace_nowrap().text_ui().text_color(muted).child(t!("shell.search.placeholder")))
            .when_some(kbd, |d, k| d.child(k))
            .child(chrome::icon(IconName::Search, IconSize::Small, cx).text_color(muted));
        let theme_icon = if cx.theme().mode.is_dark() {
            IconName::Sun
        } else {
            IconName::Moon
        };
        // 포커스가 없는 창은 캡션바를 흐리게(Windows 표준): 바탕을 앱 바탕 쪽으로 섞고 글자를 보조색으로. 활성이면 그대로.
        let (caption_bg, caption_fg) = caption_colors(window, cx);
        TitleBar::new()
            .when_some(caption_bg, |t, c| t.bg(c))
            .when_some(caption_fg, |t, c| t.text_color(c))
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    // 창이 좁으면 메뉴 막대가 줄어들어 넘친 메뉴를 `»`로 묶는다
                    .flex_1()
                    .min_w_0()
                    // 앱 이름과 버전은 한 칩 안에(버전만 작게)
                    .child(crate::version_chip::version_chip(&self.app_name, &version, logo, cx))
                    .when(!cfg!(target_os = "macos"), |this| {
                        this.child(self.menu_bar.clone())
                    }),
            )
            .child(
                h_flex()
                    .items_center()
                    .justify_end()
                    .px_2()
                    .gap_1()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(search_box)
                    .children(self.parts.title_status.clone())
                    // 언어를 바꿀 수 없는 앱(`ShellConfig::language_switch` 거짓)에는 언어 버튼을 두지 않는다
                    .when(crate::language_switch(cx), |this| this.child(language_button()))
                    .child(
                        Button::new("lumi-shell-theme")
                            .debug_selector(|| "lumi-shell-theme".to_string())
                            .accessibility_label(t!("action.app.toggle_theme"))
                            .icon(theme_icon)
                            .small()
                            .ghost()
                            .tooltip_with_action(t!("action.app.toggle_theme"), &ToggleTheme, None)
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(ToggleTheme), cx)
                            }),
                    ),
            )
    }

    /// 상태 표시줄(`layout::status_h` 28). 왼쪽 = 앱 영역(연결·진행·알림), 오른쪽 = 앱 영역(편집기·실행 상태) · 크기 조절
    /// 그립. 칩은 [`crate::statusbar`]로 끌 수 있고, 오른쪽 누르면 그 메뉴가 열린다. 언어·테마는 제목 표시줄 단추로,
    /// 버전·보유자는 제목 표시줄 버전 칩과 정보 대화상자로 옮겼다(2026-10-30).
    fn render_status_bar(&self, window_maximized: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = lumi_theme::tokens(crate::current_theme(cx));
        let height = Bar::Status.height(cx);
        let fg = hsla(tokens.component.statusbar.fg);
        h_flex()
            .id("lumi-shell-status")
            .debug_selector(|| "lumi-shell-status".to_string())
            .h(height)
            .flex_none()
            .px(layout::row_pad_x(cx))
            .gap(layout::gap_md(cx))
            .items_center()
            // 상태 표시줄은 보조 정보: 작은 글씨(UI - 1px).
            .text_size(lumi_theme::small_font_size(cx))
            .text_color(fg)
            // 오른쪽 누르기(빈 곳·칩 위) = 칩 사용자 지정 메뉴.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_statusbar_menu(ev.position, window, cx);
                }),
            )
            .child(match &self.parts.status {
                Some(view) => div().flex_1().min_w_0().h_full().child(view.clone()),
                None => div().flex_1().child(t!("shell.status.ready")),
            })
            .when(!window_maximized, |this| this.child(resize_grip(cx)))
    }

    /// 상태 표시줄 칩 사용자 지정 메뉴를 연다(누른 자리).
    pub fn open_statusbar_menu(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_popup(Some(position), window, cx, |menu, window, cx| crate::statusbar::fill_menu(menu, window, cx));
    }

    /// 주 도구 모음(제목 표시줄 아래, `layout::toolbar_h` 36px): 기본 집합(`.toolbar()`) − 숨긴 것 + 올린 것([`crate::toolbar_custom`])
    /// + 앱 위젯. 묶음 사이 구분선(빈 묶음은 구분선째 접힘, 좌우 `toolbar_sep_x` 8), 단추 사이 `toolbar_gap` 4.
    /// 단추는 [`chrome::command_button`]`.main_toolbar()`(아이콘 18 · 단추 24, 아이콘 없는 명령은 짧은 글자 단추, 툴팁
    /// "제목 + 단축키", 흐림·눌림은 `enabled_when`/`checked`), 세그먼트 항목([`crate::ActionSpec::toolbar_segments`])은
    /// [`chrome::command_segments`]. 오른쪽 끝 묶음([`crate::ActionSpec::toolbar_end`])은 늘어나는 빈 칸 뒤 따로 그리고
    /// 넘치지 않는다: 창이 좁으면 **왼쪽 단추부터** 감추고 왼쪽 묶음 끝 `»` 넘침 메뉴로 보낸다.
    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::toolbar_custom::{Piece, Slot, arrange_with, candidates, short_label, toolbar_pieces};
        let tokens = lumi_theme::tokens(crate::current_theme(cx));
        let bg = hsla(tokens.component.toolbar.bg);
        let prefs = shell_prefs(cx).toolbar.clone();
        let mut pieces: Vec<(SharedString, u32, Piece<AnyView>)> = toolbar_pieces(&candidates(cx), &prefs);
        for (g, o, view) in &self.parts.toolbar_widgets {
            pieces.push((g.clone(), *o, Piece::Widget(view.clone())));
        }
        // 묶음(밴드) 단위로 끈 것은 통째로 뺀다(앱이 묶음 기본·재정의를 쓰지 않으면 모두 보인다 — `toolbar_custom::group_shown`)
        pieces.retain(|(g, _, _)| crate::toolbar_custom::group_shown(cx, g));
        let ends = ActionRegistry::global(cx).toolbar_end_groups().clone();
        let mut slots = arrange_with(pieces, &prefs, &ends);
        // 늘어나는 빈 칸 뒤 = 오른쪽 끝 묶음(넘침 계산에 들지 않는다)
        let end_slots: Vec<Slot<AnyView>> = match slots.iter().position(|s| matches!(s, Slot::Spacer)) {
            Some(at) => slots.split_off(at).into_iter().skip(1).collect(),
            None => Vec::new(),
        };
        let count = slots.len();
        let fit = self.toolbar_fit.get().filter(|n| *n < count);
        let reg = ActionRegistry::global(cx);
        let overflow: Vec<SharedString> = fit
            .map(|n| {
                slots[n..]
                    .iter()
                    .filter_map(|s| match s {
                        Slot::Action(id) => Some(id.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();

        // 칸 하나 그리기(왼쪽·오른쪽 공용). `shown`이 거짓이면 자리만 두고 보이지 않게(넘침 위치를 다음 그리기에서 다시 잰다).
        let mut seps = 0usize;
        let mut slot_el = |slot: Slot<AnyView>, shown: bool, sep_shown: bool, cx: &App| -> AnyElement {
            match slot {
                Slot::Separator => {
                    let n = seps;
                    seps += 1;
                    chrome::main_toolbar_separator(cx)
                        .when(sep_shown, |d| d.debug_selector(move || format!("lumi-tb-sep-{n}")))
                        .when(!sep_shown, |d| d.invisible())
                        .into_any_element()
                }
                Slot::Spacer => div().flex_1().into_any_element(),
                Slot::Widget(view) => div().flex_none().when(!shown, |d| d.invisible()).child(view).into_any_element(),
                Slot::Action(id) => {
                    let spec = reg.get(&id);
                    let segments: Vec<SharedString> = spec.map(|s| s.toolbar_segment_ids().to_vec()).unwrap_or_default();
                    let sel = if shown { format!("lumi-tb-{id}") } else { format!("lumi-tb-hidden-{id}") };
                    if !segments.is_empty() {
                        return div()
                            .flex_none()
                            .when(!shown, |d| d.invisible())
                            .child(chrome::command_segments(sel, &segments))
                            .into_any_element();
                    }
                    let has_icon = spec.and_then(|s| s.icon_name()).is_some();
                    let mut b = chrome::command_button(id.clone()).main_toolbar();
                    if !has_icon {
                        b = b.label(short_label(&reg.title(&id, lumi_i18n::global())));
                    }
                    div().flex_none().when(!shown, |d| d.invisible()).child(b.id(sel)).into_any_element()
                }
            }
        };

        let bounds_cell = self.toolbar_bounds.clone();
        let fit_cell = self.toolbar_fit.clone();
        // 왼쪽 단추 줄: 넘친 단추도 자리는 그대로 두고(보이지 않게) 다음 그리기에서 넘침 위치를 다시 잰다.
        let mut inner = h_flex()
            .debug_selector(|| "lumi-tb-start".into())
            .flex_1()
            .min_w_0()
            .h_full()
            .gap(layout::toolbar_gap(cx))
            .items_center()
            .overflow_x_hidden()
            .relative()
            .child(canvas(move |b, _, _| bounds_cell.set(b), |_, _, _, _| {}).absolute().size_full())
            .on_children_prepainted({
                let bounds_cell = self.toolbar_bounds.clone();
                move |children, window, cx| {
                    let limit = bounds_cell.get().right().round();
                    let first_out =
                        children.iter().skip(1).position(|b| b.size.width > Pixels::ZERO && b.right().round() > limit);
                    if fit_cell.get() != first_out {
                        fit_cell.set(first_out);
                        // 그리는 도중에는 `refresh` 가 무시된다 → 그리기가 끝난 뒤
                        window.defer(cx, |window, _| window.refresh());
                    }
                }
            });
        for (ix, slot) in slots.into_iter().enumerate() {
            let shown = fit.is_none_or(|n| ix < n);
            // 넘침 바로 앞 구분선도 감춘다(끝에 구분선만 남지 않게).
            let sep_shown = fit.is_none_or(|f| ix + 1 < f);
            inner = inner.child(slot_el(slot, shown, sep_shown, cx));
        }
        let end_row = (!end_slots.is_empty()).then(|| {
            let mut row = h_flex()
                .debug_selector(|| "lumi-tb-end".into())
                .flex_none()
                .h_full()
                .gap(layout::toolbar_gap(cx))
                .items_center();
            for slot in end_slots {
                row = row.child(slot_el(slot, true, true, cx));
            }
            row
        });
        // Islands 의 패널 테두리는 도구 모음 배경과 같은 색이라 보이지 않는다. 도구 모음 아래 경계 선은 이 줄의 아래 변
        // 하나뿐이다(작업 영역은 위 선이 없다). 색은 위 선(제목 표시줄 아래 선)과 같은 대비 보장 색: `border`(1.25:1)는
        // 위·아래가 모두 옅은 회색 면이라 안 보였다. 전에는 줄 아래에 높이 1px + 위 테두리 상자를 따로 두었는데,
        // 포크 GPUI 셰이더가 1 기기 px 두께 상자의 위 테두리를 그리지 않아(화소 중심이 가운데 → 아래 변 0 을 고름)
        // 배율 1.0 에서 선이 사라졌다(2026-10-29 "툴바 하단 테두리가 안 보임", 셰이더도 고침 — forks/CHANGES.md).
        let line = hsla(lumi_theme::title_divider(tokens));
        let row = h_flex()
            .id("lumi-shell-toolbar")
            .debug_selector(|| "lumi-shell-toolbar".into())
            .flex_none()
            .w_full()
            .h(layout::toolbar_h(cx))
            .px(layout::pad_x(cx))
            .gap(layout::toolbar_gap(cx))
            .items_center()
            .bg(bg)
            .border_b_1()
            .border_color(line)
            // 제목 표시줄과 도구 모음 사이 1px 은 제목 표시줄(포크 `TitleBar`)의 아래 선 하나다. 여기서 위 선을 또 그리면
            // 두 선이 맞닿아 2px 로 보인다(2026-10-29 "툴바 위아래의 선이 2px", docs/24 '구분선 규칙').
            // 오른쪽 누르기(빈 곳·단추 위) = 사용자 지정 메뉴. 단추를 모두 숨겨도 줄 높이는 그대로라 누를 곳이 남는다.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_toolbar_menu(Some(ev.position), window, cx);
                }),
            )
            .child(inner)
            .when(!overflow.is_empty(), |row| {
                let ids = overflow.clone();
                row.child(
                    Button::new("lumi-tb-overflow")
                        .debug_selector(|| "lumi-tb-overflow".into())
                        .ghost()
                        .icon(Icon::new(gpui_kit::assets::IconName::ChevronsRight))
                        .with_size(chrome::toolbar_button_size(cx))
                        .tooltip(t!("shell.toolbar.overflow"))
                        .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                            let _ = ev;
                            let at = window.mouse_position();
                            let ids = ids.clone();
                            this.open_popup(Some(at), window, cx, move |menu, _, cx| {
                                crate::toolbar_custom::menu::fill_overflow(menu, &ids, cx)
                            });
                        })),
                )
            })
            .children(end_row);
        row
    }

    /// 도구 모음 사용자 지정 메뉴를 연다(우클릭 = 누른 자리, `toolbar.customize` = 도구 모음 왼쪽 아래).
    /// 이미 열려 있으면 새 자리에서 다시 연다.
    pub fn open_toolbar_menu(&mut self, position: Option<Point<Pixels>>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_popup(position, window, cx, |menu, window, cx| crate::toolbar_custom::menu::fill(menu, window, cx));
    }

    /// 앱 편집기 도구 모음 사용자 지정 메뉴를 연다(줄 오른쪽 누르기 = 누른 자리).
    pub fn open_editor_toolbar_menu(&mut self, position: Option<Point<Pixels>>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_popup(position, window, cx, |menu, window, cx| crate::toolbar_custom::menu::fill_editor(menu, window, cx));
    }

    /// 도구 모음 자리 팝업 메뉴(사용자 지정·넘침)를 연다. 위치가 없으면 도구 모음 왼쪽 아래(숨겼으면 메뉴 막대 아래).
    fn open_popup(
        &mut self,
        position: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
        fill: impl Fn(
            gpui_kit::component::menu::PopupMenu,
            &mut Window,
            &mut Context<gpui_kit::component::menu::PopupMenu>,
        ) -> gpui_kit::component::menu::PopupMenu
        + 'static,
    ) {
        let position = position.unwrap_or_else(|| {
            let b = self.toolbar_bounds.get();
            if b.size.width > Pixels::ZERO && crate::toolbar_shown(cx) {
                point(b.origin.x, b.bottom() + layout::gap_sm(cx))
            } else {
                point(layout::pad_x(cx), layout::toolbar_h(cx) + layout::gap_sm(cx))
            }
        });
        let back = window.focused(cx).unwrap_or_else(|| self.focus_handle.clone());
        let menu = gpui_kit::component::menu::PopupMenu::build(window, cx, move |menu, window, cx| {
            fill(menu.action_context(back.clone()), window, cx)
        });
        menu.focus_handle(cx).focus(window, cx);
        let sub = cx.subscribe_in(&menu, window, |this, _, _: &DismissEvent, _, cx| {
            this.toolbar_menu = None;
            cx.notify();
        });
        self.toolbar_menu = Some((menu, position, sub));
        cx.notify();
    }

    /// 열린 도구 모음 사용자 지정 메뉴(시험용).
    pub fn toolbar_menu(&self) -> Option<Entity<gpui_kit::component::menu::PopupMenu>> {
        self.toolbar_menu.as_ref().map(|(m, ..)| m.clone())
    }

    fn render_toolbar_menu(&self, cx: &App) -> Option<impl IntoElement> {
        let (menu, position, _) = self.toolbar_menu.as_ref()?;
        Some(
            deferred(anchored().position(*position).snap_to_window_with_margin(layout::pad_x(cx)).child(menu.clone()))
                .with_priority(gpui_kit::base::POPUP_PRIORITY),
        )
    }

}

impl Focusable for Workbench {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Workbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = lumi_theme::tokens(crate::current_theme(cx));
        let border = hsla(tokens.semantic.border.panel);

        // 가장자리 띠는 패널 끌기일 때만(문서 탭·크기 조절 끌기에는 없다): 스킨의 끌기 생성자가 표시를 켠다.
        if !cx.has_active_drag() {
            self.dock.panel_drag.set(false);
            crate::reorder::clear_if_idle(cx);
        }
        {
            let locked = self.dock.area.read(cx).is_locked();
            crate::reorder::set_locked(cx, locked);
        }
        let dragging = cx.has_active_drag() && self.dock.panel_drag.get() && !self.dock.area.read(cx).is_locked();
        let (closed, inset) = {
            use crate::dock::DockPlacement as P;
            let area = self.dock.area.read(cx);
            let open = |p| area.is_dock_open(p);
            let width = |p| if open(p) { area.dock_size(p).unwrap_or_default() } else { Pixels::ZERO };
            (
                [(Edge::Left, P::Left), (Edge::Right, P::Right), (Edge::Bottom, P::Bottom)]
                    .into_iter()
                    .filter(|(_, p)| !open(*p))
                    .map(|(e, _)| e)
                    .collect::<Vec<_>>(),
                (width(P::Left), width(P::Right)),
            )
        };
        // 도크 영역(포크 DockArea + 끄는 동안 가장자리 띠). 크기 조절 끌기는 이 영역 기준으로 잰다(띠 밖).
        let measured = self.dock_region.clone();
        let wb = cx.weak_entity();
        let mut dock_region = div()
            .id("lumi-shell-dock-region")
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .on_drag_move(cx.listener(Self::on_resize_drag))
            // 창이 줄면 가운데(문서 영역) 최소를 지키도록 도크를 줄인다(재는 값이 바뀔 때만).
            .on_prepaint(move |bounds, window, cx| {
                if measured.replace(bounds.size) != bounds.size {
                    let wb = wb.clone();
                    window.defer(cx, move |window, cx| {
                        _ = wb.update(cx, |wb, cx| wb.dock.clamp_to(bounds.size, window, cx));
                    });
                }
            })
            .child(self.dock.area.clone());
        if dragging {
            dock_region = dock_region.child(self.edge_zone(Edge::Top, inset, cx));
            for e in closed {
                dock_region = dock_region.child(self.edge_zone(e, inset, cx));
            }
        }
        let activity = shell_prefs(cx).layout.strips.then(|| self.render_activity_bar(cx));
        // 상태 표시줄(기본 숨김, `보기 > 상태 표시줄`). 숨기면 작업 영역이 창 맨 아래까지 가고 아래 선도 없다(창 가장자리).
        let statusbar = shell_prefs(cx).layout.statusbar;
        let work_area = div()
            .id("lumi-shell-work-area")
            .debug_selector(|| "lumi-shell-work-area".to_string())
            .flex()
            .flex_row()
            .flex_1()
            .min_h_0()
            .w_full()
            // 위 경계는 그리지 않는다: 바로 위가 도구 모음 아래 선이거나(도구 모음을 숨기면) 제목 표시줄 아래 선이라
            // 여기서 또 그리면 2px 로 겹친다. 아래 선은 상태 표시줄과의 경계 하나(상태 표시줄은 위 선이 없다) — 상태
            // 표시줄을 숨기면 창 가장자리라 선을 그리지 않는다.
            .when(statusbar, |d| d.border_b_1().border_color(border))
            .when_some(activity, |d, bar| d.child(bar).child(chrome::vline(Line::Between, cx)))
            .child(dock_region);

        v_flex()
            .id("lumi-shell-workbench")
            .key_context("Workbench")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(hsla(tokens.component.window.bg))
            .text_color(cx.theme().foreground)
            // 크기를 정하지 않은 글자의 기본 = UI 글꼴(13px). rem은 UI/0.875라 1rem을 그대로 물려주면 커진다.
            .text_size(lumi_theme::ui_font_size(cx))
            // Alt를 누르고 떼면 메뉴 막대의 접근 키 밑줄을 보였다 감춘다.
            .on_modifiers_changed(|_, window, _| window.refresh())
            // 패널을 끄는 중 Esc = 끌기 취소(GPUI 는 끌기를 Esc 로 멈추지 않는다). 초점이 어디 있든 먼저 받는다(capture).
            .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" && cx.has_active_drag() && this.dock.panel_drag.get() {
                    cx.stop_active_drag(window);
                    this.dock.panel_drag.set(false);
                    cx.stop_propagation();
                }
            }))
            .child(self.render_title_bar(window, cx))
            .when(crate::toolbar_shown(cx), |this| this.child(self.render_toolbar(cx)))
            .child(work_area)
            .when(statusbar, |this| this.child(self.render_status_bar(window.is_maximized(), cx)))
            .children(self.render_toolbar_menu(cx))
    }
}

/// 앱 도구 창 → 도킹 패널 재료. 탭 도구 창은 탭마다 패널 하나, 탭 없는 도구 창은 패널 하나.
fn panel_specs(side: ToolSide, tool: ToolWindow) -> Vec<PanelSpec> {
    // 패널 이름은 `&'static str`(포크 배치 형식). 앱 탭 ID 는 시작 때 한 번 정해지는 상수라 남겨 둔다.
    fn leak(id: &SharedString) -> &'static str {
        Box::leak(id.to_string().into_boxed_str())
    }
    if tool.tabs.is_empty() {
        let id = tool.id.clone().unwrap_or_else(|| SharedString::from(format!("tool-{}", side.key())));
        return vec![PanelSpec {
            id: leak(&id),
            title_key: tool.title_key,
            icon: tool.icon,
            view: tool.view,
            badge: None,
            closable: false,
        }];
    }
    tool.tabs
        .into_iter()
        .map(|t| PanelSpec {
            id: leak(&t.id),
            title_key: t.title_key,
            icon: t.icon,
            view: t.view,
            badge: t.badge,
            closable: t.closable,
        })
        .collect()
}

/// 제목 표시줄 언어 단추(테마 단추 바로 왼쪽, 같은 작은 고스트 아이콘 단추). 누르면 언어 목록 팝업(지금 언어에 체크),
/// 고르면 [`crate::set_language`]. 툴팁 = "언어 전환: 지금 언어" + 언어 전환 명령의 키캡(있으면).
fn language_button() -> impl IntoElement {
    fn name_of(locale: &str) -> String {
        t!(&format!("action.app.language.{locale}"))
    }
    let i18n = lumi_i18n::global();
    let current = i18n.locale();
    let locales = i18n.locales();
    let now = name_of(&current);
    Button::new("lumi-shell-language")
        .debug_selector(|| "lumi-shell-language".to_string())
        // 아이콘 대신 「가A」(한글·영문) — Lucide `Languages`(文A)는 한자라 이 앱에 맞지 않는다(2026-11-14 사용자)
        .child(
            // 원래 아이콘(文A)처럼 「가」는 왼쪽 위, 「A」는 오른쪽 아래로 엇갈려 놓는다(2026-11-14 사용자 「좌상우하에 배치」)
            div()
                .relative()
                .size_4()
                .child(div().absolute().top_0().left_0().text_tiny().line_height(gpui_kit::relative(1.)).child("가"))
                .child(div().absolute().bottom_0().right_0().text_tiny().line_height(gpui_kit::relative(1.)).child("A")),
        )
        // 아이콘 단추와 같은 정사각(포크 Small 아이콘 단추 = size_6) — 테마 단추와 나란히 같은 크기
        .size_6()
        .p_0()
        .small()
        .ghost()
        .accessibility_label(t!("shell.title.language", name = now.clone()))
        .tooltip_with_action(t!("shell.title.language", name = now), &SwitchLanguage, None)
        .dropdown_menu(move |mut menu, _, _| {
            for l in &locales {
                let l = l.clone();
                let checked = l == current;
                let (name, sel) = (name_of(&l), format!("lumi-shell-language-{l}"));
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| {
                        let sel = sel.clone();
                        div().flex_1().min_w_0().debug_selector(move || sel.clone()).child(name.clone())
                    })
                    .checked(checked)
                    .on_click(move |_, _, cx| crate::set_language(cx, &l)),
                );
            }
            menu
        })
}

/// 창 오른쪽 아래 크기 조절 그립(대각선 점 6개). 누르면 OS 크기 조절을 시작한다. 최대화 중에는 그리지 않는다.
fn resize_grip(cx: &App) -> impl IntoElement {
    let dot = cx.theme().muted_foreground.opacity(0.7);
    div()
        .id("lumi-shell-resize-grip")
        .flex_none()
        .size(IconSize::Small.px(cx))
        .ml(layout::gap_sm(cx))
        .cursor(CursorStyle::ResizeUpLeftDownRight)
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    // 오른쪽 아래 삼각형에 2px 점 6개(3x3 칸 중 대각선 아래).
                    let cell = bounds.size.width / 3.;
                    for (x, y) in [(2., 0.), (1., 1.), (2., 1.), (0., 2.), (1., 2.), (2., 2.)] {
                        let origin = bounds.origin
                            + point(cell * x + (cell - px(2.)) / 2., cell * y + (cell - px(2.)) / 2.);
                        window.paint_quad(fill(Bounds::new(origin, gpui_kit::size(px(2.), px(2.))), dot));
                    }
                },
            )
            .size_full(),
        )
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            cx.stop_propagation();
            window.start_window_resize(ResizeEdge::BottomRight);
        })
}
