//! 도킹 패널 두 종류: 앱 도구 탭을 감싼 [`ShellPanel`]과 가운데 문서 영역 [`DocumentsPanel`].
//!
//! 둘 다 앱 시작 때 한 번 만들고 배치를 읽을 때(`DockArea::load`)도 **같은 엔터티**를 돌려준다(`register_panel`).
//! 그래서 패널을 옮기거나 배치를 되돌려도 앱 화면 상태가 그대로다(docs/34 6절 스파이크).

use gpui_kit::base::dock::{Panel, PanelEvent, PanelInfo, PanelState};
use gpui_kit::component::v_flex;
use gpui_kit::*;

/// 가운데 문서 영역 패널 이름(배치 파일에 쓰인다 — 바꾸지 않는다).
pub const DOCUMENTS: &str = "documents";

/// 앱 도구 탭 하나(탐색기·출력·문제·AI …). 패널 이름 = 탭 ID(배치 파일·명령이 가리킨다).
pub struct ShellPanel {
    pub(crate) id: &'static str,
    pub(crate) title_key: SharedString,
    pub(crate) icon: Option<gpui_kit::assets::IconName>,
    pub(crate) view: AnyView,
    pub(crate) badge: Option<AnyView>,
    /// 탭에 닫기(×)가 있다(누르면 숨기기).
    pub(crate) closable: bool,
    /// 숨김: 배치 자리는 그대로 두고 탭에서 빠진다. 여는 명령이 다시 보인다(docs/34 4.6 Q3).
    pub(crate) hidden: bool,
    focus: FocusHandle,
}

impl ShellPanel {
    pub(crate) fn new(spec: PanelSpec, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self {
            id: spec.id,
            title_key: spec.title_key,
            icon: spec.icon,
            view: spec.view,
            badge: spec.badge,
            closable: spec.closable,
            hidden: false,
            focus: cx.focus_handle(),
        })
    }

    pub fn id(&self) -> &'static str {
        self.id
    }

    pub fn is_hidden(&self) -> bool {
        self.hidden
    }
}

/// [`ShellPanel`]을 만들 재료(앱 `ToolTab`·`ToolWindow`에서 온다).
pub(crate) struct PanelSpec {
    pub id: &'static str,
    pub title_key: SharedString,
    pub icon: Option<gpui_kit::assets::IconName>,
    pub view: AnyView,
    pub badge: Option<AnyView>,
    pub closable: bool,
}

/// 패널 상태(배치 파일 `info`): 숨김만 적는다.
pub(crate) fn hidden_in(info: &PanelInfo) -> bool {
    matches!(info, PanelInfo::Panel(v) if v.get("hidden").and_then(|h| h.as_bool()) == Some(true))
}

impl Panel for ShellPanel {
    fn panel_name(&self) -> &'static str {
        self.id
    }
    fn visible(&self, _: &App) -> bool {
        !self.hidden
    }
    fn closable(&self, _: &App) -> bool {
        self.closable
    }
    /// 최대화(그룹 하나가 작업 영역 전체): 탭 문맥 메뉴·`view.dock.zoom`.
    fn zoomable(&self, _: &App) -> bool {
        true
    }
    fn dump(&self, _: &App) -> PanelState {
        let mut state = PanelState::new(self.id);
        if self.hidden {
            state.info = PanelInfo::panel(serde_json::json!({ "hidden": true }));
        }
        state
    }
}

impl EventEmitter<PanelEvent> for ShellPanel {}

impl Focusable for ShellPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ShellPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // 지금 도구 창 내용 칸과 같다: 남은 높이 전부, 넘치면 자른다.
        v_flex().size_full().min_h_0().overflow_hidden().child(self.view.clone())
    }
}

/// 가운데 문서 영역(앱 `ConsoleArea`: 문서 탭 줄 + 콘솔·ERD·디자이너). 탭 줄이 없고 끌리지 않으며, 도구 패널이
/// 탭으로 섞여 들어오지 않는다(포크 P1 `accepts_tab_drop`). 옆·위로 나뉘어 들어오는 것은 허용한다(Q1).
pub struct DocumentsPanel {
    view: AnyView,
    focus: FocusHandle,
}

impl DocumentsPanel {
    pub(crate) fn new(view: AnyView, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self { view, focus: cx.focus_handle() })
    }
}

impl Panel for DocumentsPanel {
    fn panel_name(&self) -> &'static str {
        DOCUMENTS
    }
    fn closable(&self, _: &App) -> bool {
        false
    }
    fn zoomable(&self, _: &App) -> bool {
        false
    }
    fn accepts_tab_drop(&self, _: &App) -> bool {
        false
    }
}

impl EventEmitter<PanelEvent> for DocumentsPanel {}

impl Focusable for DocumentsPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for DocumentsPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex().size_full().min_h_0().overflow_hidden().child(self.view.clone())
    }
}
