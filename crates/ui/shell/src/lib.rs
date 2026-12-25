//! 주 창, 도구 창 배치(Islands), 액션 레지스트리, 명령 팔레트, 셸 설정.
//!
//! 앱에 독립적이다(SQL 같은 앱 고유 코드가 없다). 앱은 다음 순서로 쓴다.
//!
//! ```ignore
//! gpui_kit::application().with_assets(gpui_kit::assets::AllAssets).run(|cx| {
//!     gpui_kit::init(cx);
//!     let mut reg = ActionRegistry::new();
//!     lumi_shell::actions::register_standard(&mut reg)?;          // app.command_palette, app.quit …
//!     register_tool_window_toggle(&mut reg, "view.toggle_explorer", ToolSide::Left, Some("alt-1"), 100)?;
//!     let (store, _report) = SettingsStore::<Prefs>::open(Location::Auto);
//!     lumi_shell::init(cx, ShellConfig { app_name: "SQLStudio".into(), version: "0.1.0".into() }, reg, Box::new(store))?;
//!     lumi_shell::open_main_window(cx, |window, cx| WorkbenchParts { center, left, right, bottom })?;
//! });
//! ```
//!
//! - 명령은 모두 [`ActionRegistry`]에 ID로 등록한다. 메뉴·단축키·명령 팔레트가 여기서 만들어지고,
//!   [`dispatch`]로 ID만 가지고 실행할 수 있다(MCP 도구, UI 시험).
//! - 테마·언어 전환([`set_theme`], [`set_language`])은 재시작 없이 메뉴와 gpui-component 내장 문구까지 바꾼다.
//! - 창 위치·크기, 테마, 언어, 도구 창 배치는 `lumi-settings`로 `config.toml`에 저장된다([`prefs`]).

pub mod about;
pub mod buttons_page;
pub mod ai_chat;
pub mod actions;
pub mod chrome;
pub mod choice;
pub mod commands;
pub mod confirm;
pub mod dialog_kit;
pub mod dock;
pub mod doc_tabs;
pub mod editor_split;
pub mod help_window;
pub mod keymap;
pub mod layout;
pub mod list_keys;
pub mod mac_menu;
pub mod modal_keys;
pub mod msgbox;
pub mod palette;
pub mod prefs;
pub mod pump;
pub mod registry;
pub mod reorder;
pub mod relocalize;
pub mod tab_fit;
pub mod trunc_tip;
pub mod toolbar_custom;
pub mod activity_bar;
pub mod search_input;
pub mod settings_dialog;
pub mod statusbar;
pub mod statusbar_editor;
pub mod update_card;
pub mod version_chip;
pub mod window_fit;
pub mod word_fix;
mod window_place;
pub mod workbench;

use gpui_kit::component::{ActiveTheme as _, GlobalState, TitleBar};
use gpui_kit::*;

pub use actions::{ToggleToolTab, register_standard, register_tool_panel, register_tool_window_toggle};
pub use layout::{LayoutPrefs, ToolSide, ToolSlot};
pub use prefs::{
    AppearancePrefs, DOC_ZOOM_MAX_PERCENT, DOC_ZOOM_MIN_PERCENT, DOC_ZOOM_STEP_PERCENT, FONT_SIZE_MAX, FONT_SIZE_MIN, editor_font_range, HasShellPrefs, PrefsBackend, ShellPrefs, WindowPrefs, app_prefs, begin_prefs_txn,
    commit_prefs_txn, flush_prefs, prefs_path, prefs_txn_open, rollback_prefs_txn, shell_prefs, update_app_prefs, update_shell_prefs,
};
pub use registry::{
    ActionRegistry, ActionSpec, KeySpec, MenuPlacement, PopupEntry, RegistryError, Translate,
};
pub use chrome::{Bar, CommandButton, EmptyState, Line, Tone, command_button, hsla};
pub use doc_tabs::{DocTab, DocTabBar, doc_tab_colors};
pub use search_input::{SearchInput, search_input_state};
pub use version_chip::{UpdateAvailable, set_update_available, update_available};
pub use workbench::{set_activity_context_menu, ToolTab, ToolWindow, Workbench, WorkbenchParts};
pub use window_place::{WindowOverride, current_monitor, placement_for, set_window_override, watch_window_displays};

/// 주 창 손잡이(보조 창이 주 창에 일을 시킬 때, docs/53 '창 구조'). 주 창이 아직 없으면 `None`.
pub fn main_window(cx: &App) -> Option<AnyWindowHandle> {
    cx.try_global::<ShellRuntime>().and_then(|rt| rt.main.as_ref().map(|(h, _)| *h))
}

use crate::actions::*;
use crate::prefs::PrefsGlobal;

/// 셸 공통 문구(바이너리에 내장).
pub const SHELL_CATALOGS: &[(&str, &str, &str)] = &[
    ("ko", "shell.ftl", include_str!("../locales/ko/shell.ftl")),
    ("en", "shell.ftl", include_str!("../locales/en/shell.ftl")),
];

/// 앱 로고 출처(`ShellConfig.logo`).
#[derive(Clone, Debug)]
pub enum LogoSource {
    /// 단색 아이콘(글자색·주색으로 칠한다).
    Icon(gpui_kit::assets::IconName),
    /// 색이 있는 그림(앱 자산 경로, PNG·SVG). 작은 자리(버전 칩, 16 논리 px)와 큰 자리(정보 대화상자 48 논리 px)에
    /// 맞는 크기를 따로 준다 — 큰 그림을 크게 줄이면 거칠어진다(밉맵 없음).
    Image { small: SharedString, large: SharedString },
}

impl From<gpui_kit::assets::IconName> for LogoSource {
    fn from(icon: gpui_kit::assets::IconName) -> Self {
        Self::Icon(icon)
    }
}

/// 앱 정보(창 제목, 상태 표시줄 오른쪽 "보유자 · v버전", 정보 대화상자).
#[derive(Clone, Debug)]
pub struct ShellConfig {
    /// 표시 이름(창 제목, 정보 대화상자).
    pub app_name: SharedString,
    pub version: SharedString,
    /// 라이선스 보유자(설정 `[license] holder`). 있으면 정보 대화상자에만 보이고, 없으면 아무것도 보이지 않는다
    /// (2026-10-30 상태 표시줄 "보유자 · v버전"/"미등록" 표시 제거. 라이선스 활성화 기능은 없다).
    pub license_holder: Option<SharedString>,
    /// 판(예: Community). 없으면 보이지 않는다.
    pub edition: Option<SharedString>,
    /// 빌드 정보(커밋 해시 등).
    pub build: Option<SharedString>,
    /// 빌드 세부(정보 대화상자 빌드 줄, 커밋 해시 뒤에 ` · `로 잇는다): 날짜·프로필(release/debug)·대상(OS/아키텍처).
    pub build_details: Vec<SharedString>,
    /// 저작권 한 줄(정보 대화상자).
    pub copyright: Option<SharedString>,
    /// 앱 로고(제목 표시줄 버전 칩 맨 앞·정보 대화상자). 없으면 그리지 않는다.
    pub logo: Option<LogoSource>,
    /// 정보 대화상자 단추(레지스트리 명령 ID, 왼쪽부터 — 맨 오른쪽에 [닫기]가 붙는다).
    pub about_buttons: Vec<AboutCommand>,
    /// 활동 바에서 빠른 동작(새 문서·열기·저장 …)을 도구 창 단추 위에 둔다. 기본은 거짓(도구 창 → 빠른 동작 — SQLStudio·eGovStudio 그대로).
    pub activity_quick_first: bool,
    /// 확대·축소(Ctrl+= / Ctrl+- / 슬라이더)가 편집기(문서) 글꼴에만 적용된다. 기본은 거짓(앱 전체 — SQLStudio·eGovStudio 그대로).
    pub zoom_editor_only: bool,
    /// 꺼진 명령(`enabled_when` 이 거짓)은 **단축키로도 실행되지 않는다**. 기본은 거짓(SQLStudio·eGovStudio 그대로 — 메뉴·팔레트·
    /// 도구 모음만 켜짐 판정을 본다). 켜면 셸이 키 입력에서 온 액션을 캡처 단계에서 받아, 꺼져 있으면 어느 처리기에도 보내지 않는다.
    /// 입력란과 함께 쓰는 액션(`input::…` — 복사·붙여넣기·실행 취소 …)은 건드리지 않는다: 문서가 없어도 대화상자 입력란에서는
    /// 돌아야 한다.
    pub guard_disabled_actions: bool,
    /// 정보 대화상자 흐린 글 링크(레지스트리 명령 ID: 홈페이지·업데이트 확인 …).
    pub about_links: Vec<SharedString>,
    /// 오픈소스 고지: (구성 요소, 라이선스·출처). 정보 대화상자는 `about_buttons`가 비었을 때만 이 목록을 보인다
    /// (라이선스 화면이 있는 앱은 단추로 넘긴다).
    pub notices: Vec<(SharedString, SharedString)>,
    /// 사용자가 UI 언어를 바꿀 수 있다(제목 표시줄 언어 버튼). 기본은 참(SQLStudio·eGovStudio 그대로). 거짓이면 언어 버튼을
    /// 그리지 않는다 — 언어 명령(`app.switch_language`·`app.language.*`)의 메뉴·팔레트 자리는 앱이 뺀다. 설정의
    /// `[appearance] language` 읽기와 언어 코드 경로는 그대로라 다시 켜면 한 줄이다(MDStudio 첫 출시는 한국어만, Store 정책 10.7).
    pub language_switch: bool,
}

impl Default for ShellConfig {
    fn default() -> Self {
        Self {
            app_name: SharedString::default(),
            version: SharedString::default(),
            license_holder: None,
            edition: None,
            build: None,
            build_details: Vec::new(),
            copyright: None,
            logo: None,
            about_buttons: Vec::new(),
            activity_quick_first: false,
            zoom_editor_only: false,
            guard_disabled_actions: false,
            about_links: Vec::new(),
            notices: Vec::new(),
            language_switch: true,
        }
    }
}

/// 정보 대화상자 단추 하나: 레지스트리 명령과, 누르면 정보 대화상자를 먼저 닫는가(문서 탭을 여는 명령).
#[derive(Clone, Debug)]
pub struct AboutCommand {
    pub id: SharedString,
    pub closes: bool,
}

impl AboutCommand {
    pub fn new(id: impl Into<SharedString>, closes: bool) -> Self {
        Self { id: id.into(), closes }
    }
}

impl ShellConfig {
    pub fn new(app_name: impl Into<SharedString>, version: impl Into<SharedString>) -> Self {
        Self {
            app_name: app_name.into(),
            version: version.into(),
            ..Default::default()
        }
    }
}

/// 셸 초기화 오류.
#[derive(Debug)]
pub enum ShellError {
    I18n(lumi_i18n::Error),
    Theme(lumi_theme::InstallError),
    Window(String),
}

impl std::fmt::Display for ShellError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            // 시작 실패(문구 카탈로그를 못 읽었을 수도 있다): 영어와 한국어 둘 다(docs/32 대화상자 11.5)
            Self::I18n(e) => write!(f, "text catalog / 문구 카탈로그: {e}"),
            Self::Theme(e) => write!(f, "theme install / 테마 설치: {e}"),
            Self::Window(e) => write!(f, "open window / 창 열기: {e}"),
        }
    }
}

impl std::error::Error for ShellError {}

/// 실행 중 상태: 앱 정보와 주 창.
pub(crate) struct ShellRuntime {
    pub(crate) config: ShellConfig,
    pub(crate) main: Option<(AnyWindowHandle, WeakEntity<Workbench>)>,
    /// 모니터 연결·해제 관찰(주 창이 사라지면 옮긴다, [`window_place`]).
    display_watch: Option<Subscription>,
}

impl Global for ShellRuntime {}

/// 주 도구 모음의 앱 기본 보임(설정 `[layout] toolbar`가 없을 때). 없으면 보임.
struct ToolbarDefault(bool);

impl Global for ToolbarDefault {}

/// 주 도구 모음을 처음에 보일지(앱 기본). 사용자가 `보기 > 도구 창 > 주 도구 모음`으로 한 번이라도 고르면 그 값이 이긴다.
/// 셸 기본은 보임 — MDStudio 는 숨김(2026-11-06 사용자 결정).
pub fn set_toolbar_default(cx: &mut App, shown: bool) {
    cx.set_global(ToolbarDefault(shown));
}

/// 첫 실행 도구 창 배치의 앱 기본(창 내용 폭 → 보임·크기·고른 탭). 없으면 [`LayoutPrefs::default`].
struct LayoutDefault(std::rc::Rc<dyn Fn(f32) -> LayoutPrefs>);

impl Global for LayoutDefault {}

/// 첫 실행(배치 파일·옛 `[layout]` 값 없음)과 `보기 > 도구 창 > 기본 배치로 되돌리기`가 쓸 앱 기본 배치를 정한다(고정값).
/// 저장된 배치(`layout.json`)가 있으면 그것이 이긴다. 셸 기본(SQLStudio·eGovStudio)은 [`LayoutPrefs::default`] 그대로.
/// 창 폭에 맞추려면 [`set_layout_default_with`]. 창을 열기 전에 부른다.
pub fn set_layout_default(cx: &mut App, prefs: LayoutPrefs) {
    set_layout_default_with(cx, move |_| prefs.clone());
}

/// [`set_layout_default`]와 같고, 기본 배치를 그 순간 창 내용 폭(논리 픽셀)으로 계산한다 — 첫 실행에 한 번, 되돌리기 때마다
/// 한 번. 계산한 크기는 배치 파일에 저장되므로 그 뒤 창 크기가 바뀌어도 다시 계산하지 않는다(사용자가 끈 폭 유지).
/// MDStudio: 왼쪽·오른쪽 폭을 창 폭 비율로, AI 채팅 보임(2026-11-20 사용자 결정).
pub fn set_layout_default_with(cx: &mut App, f: impl Fn(f32) -> LayoutPrefs + 'static) {
    cx.set_global(LayoutDefault(std::rc::Rc::new(f)));
}

/// 앱 기본 배치(창 내용 폭 `window_width`일 때). 앱이 정하지 않았으면 셸 기본.
pub fn layout_default(cx: &App, window_width: f32) -> LayoutPrefs {
    cx.try_global::<LayoutDefault>().map(|d| (d.0)(window_width)).unwrap_or_default()
}

/// 앱이 주 도구 모음을 아예 쓰지 않는가(설정값이 있어도 보이지 않는다). MDStudio 는 활동 바로 대신한다(2026-11-07 사용자 결정).
struct ToolbarUnavailable;

impl Global for ToolbarUnavailable {}

/// 주 도구 모음을 이 앱에서 쓸 수 없게 한다(보이기/감추기 불가, 설정값도 무시). 활동 바가 대신한다.
pub fn set_toolbar_unavailable(cx: &mut App) {
    cx.set_global(ToolbarUnavailable);
}

/// 이 앱이 주 도구 모음을 쓰는가([`set_toolbar_unavailable`]로 끄지 않았는가).
pub fn toolbar_available(cx: &App) -> bool {
    cx.try_global::<ToolbarUnavailable>().is_none()
}

/// 주 도구 모음이 지금 보이는가(설정값, 없으면 앱 기본). 쓸 수 없게 한 앱에서는 늘 거짓.
pub fn toolbar_shown(cx: &App) -> bool {
    if cx.try_global::<ToolbarUnavailable>().is_some() {
        return false;
    }
    shell_prefs(cx).layout.toolbar.unwrap_or_else(|| cx.try_global::<ToolbarDefault>().is_none_or(|d| d.0))
}

/// 셸을 초기화한다. `gpui_kit::init(cx)` 다음, 창을 열기 전에 한 번 부른다.
///
/// 하는 일: 셸 문구 적재, 저장된 테마·언어 적용, 레지스트리의 단축키 등록, 셸 액션 처리기 등록, 메뉴 생성.
pub fn init(
    cx: &mut App,
    config: ShellConfig,
    registry: ActionRegistry,
    prefs: Box<dyn PrefsBackend>,
) -> Result<(), ShellError> {
    let i18n = lumi_i18n::global();
    for (locale, name, text) in SHELL_CATALOGS {
        i18n.add_ftl(locale, name, text).map_err(ShellError::I18n)?;
    }

    cx.set_global(PrefsGlobal::new(prefs));
    let guard_keys = config.guard_disabled_actions;
    cx.set_global(ShellRuntime { config, main: None, display_watch: None });

    // 확대 비율을 기억하지 않으면(앱 설정) 확대 전 크기로 연다. 기본은 기억(예전 동작)
    update_shell_prefs(cx, |p| {
        p.appearance.restore_zoom_on_start();
    });
    let appearance = shell_prefs(cx).appearance.clone();
    lumi_theme::install(cx, appearance.theme_mode()).map_err(ShellError::Theme)?;
    apply_font_sizes(cx);
    // 언어 전환을 막은 앱(`language_switch = false`, 예: 한국어 전용 첫 출시)은 저장된 언어를 무시하고 기본 언어로 연다 —
    // 화면에서 되돌릴 방법이 없는데 예전에 고른 다른 언어로 갇히지 않게(설정 파일 값은 지우지 않는다).
    let wanted = if language_switch(cx) { appearance.language.clone() } else { prefs::AppearancePrefs::default().language };
    // 스레드 언어를 건 시험(`lumi_i18n::set_thread_locale`)은 그 언어로 띄운다(전에도 스레드 언어가 이겼다) — 전역 언어와
    // gpui-component 내장 문구 언어(프로세스 전역)는 건드리지 않는다: 나란히 도는 다른 시험의 문구가 바뀌지 않게
    if !lumi_i18n::thread_locale_pinned() {
        let locale = i18n.set_locale(&wanted).unwrap_or_else(|e| {
            log::warn!("저장된 언어를 쓸 수 없어 기본 언어로 시작: {e}");
            i18n.locale()
        });
        gpui_kit::component::set_locale(&locale);
    }

    cx.bind_keys(registry.key_bindings());
    if guard_keys {
        guard_disabled_actions(cx, &registry);
    }
    bind_menu_access_keys(cx, &registry);
    {
        // 메뉴 항목 아이콘: 레지스트리의 `ActionSpec::icon`.
        use gpui_kit::component::menu::lumi_menu::MenuIconProvider;
        cx.set_global(MenuIconProvider(Box::new(|action, cx| {
            ActionRegistry::global(cx).icon_for(action)
        })));
    }
    cx.set_global(registry);
    register_handlers(cx);
    modal_keys::install(cx);
    reorder::install(cx);
    palette::view::install(cx);
    refresh_menus(cx);

    cx.on_app_quit(|cx| {
        flush_prefs(cx);
        async {}
    })
    .detach();
    // 마지막 창이 닫히면 끝낸다(Windows·Linux. macOS도 이 앱은 창 하나 구조다).
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
    Ok(())
}

fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &ToggleTheme, cx| set_theme(cx, current_theme(cx).toggled()));
    cx.on_action(|_: &UseDarkTheme, cx| set_theme(cx, lumi_theme::Mode::Dark));
    cx.on_action(|_: &UseLightTheme, cx| set_theme(cx, lumi_theme::Mode::Light));
    cx.on_action(|_: &SwitchLanguage, cx| {
        let i18n = lumi_i18n::global();
        let locales = i18n.locales();
        let current = i18n.locale();
        let next = locales
            .iter()
            .position(|l| *l == current)
            .map(|i| locales[(i + 1) % locales.len()].clone())
            .unwrap_or(current);
        set_language(cx, &next);
    });
    cx.on_action(|_: &ZoomIn, cx| zoom(cx, 1.0));
    cx.on_action(|_: &ZoomOut, cx| zoom(cx, -1.0));
    cx.on_action(|_: &ZoomReset, cx| zoom(cx, 0.0));
    cx.on_action(|_: &UseKorean, cx| set_language(cx, "ko"));
    cx.on_action(|_: &UseEnglish, cx| set_language(cx, "en"));
    cx.on_action(|_: &Quit, cx| request_quit(cx));
    cx.on_action(|_: &HideApp, cx| cx.hide());
    cx.on_action(|_: &HideOtherApps, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAllApps, cx| cx.unhide_other_apps());
    cx.on_action(|_: &OpenSettings, cx| match cx.try_global::<SettingsOpener>().map(|o| o.0.clone()) {
        // 앱이 설정 대화상자를 걸었으면 그것을, 아니면 설정 파일을 연다
        Some(open) => with_workbench(cx, move |_, window, cx| open(window, cx)),
        None => open_settings_file(cx),
    });
    cx.on_action(|_: &ShowAbout, cx| {
        let config = cx.global::<ShellRuntime>().config.clone();
        with_workbench(cx, move |_, window, cx| about::open(&config, window, cx));
    });
    cx.on_action(|_: &OpenCommandPalette, cx| {
        with_workbench(cx, |wb, window, cx| wb.open_palette(window, cx))
    });
    cx.on_action(|_: &ToggleLeftToolWindow, cx| toggle_tool_window(cx, ToolSide::Left));
    cx.on_action(|_: &ToggleRightToolWindow, cx| toggle_tool_window(cx, ToolSide::Right));
    cx.on_action(|_: &ToggleBottomToolWindow, cx| toggle_tool_window(cx, ToolSide::Bottom));
    cx.on_action(|_: &ResetLayout, cx| with_workbench(cx, |wb, window, cx| wb.dock.reset(window, cx)));
    cx.on_action(|_: &ToggleLayoutLock, cx| {
        let locked = dock::snapshot(cx).locked();
        with_workbench(cx, move |wb, window, cx| wb.dock.set_locked(!locked, window, cx));
    });
    cx.on_action(|_: &ToggleToolStrips, cx| {
        update_shell_prefs(cx, |p| p.layout.strips = !p.layout.strips);
        refresh_menus(cx);
        cx.refresh_windows();
    });
    use dock::Edge;
    cx.on_action(|_: &MovePanelLeft, cx| with_workbench(cx, |wb, window, cx| wb.dock.move_current(Edge::Left, window, cx)));
    cx.on_action(|_: &MovePanelRight, cx| with_workbench(cx, |wb, window, cx| wb.dock.move_current(Edge::Right, window, cx)));
    cx.on_action(|_: &MovePanelBottom, cx| with_workbench(cx, |wb, window, cx| wb.dock.move_current(Edge::Bottom, window, cx)));
    cx.on_action(|_: &MovePanelTop, cx| with_workbench(cx, |wb, window, cx| wb.dock.move_current(Edge::Top, window, cx)));
    cx.on_action(|_: &HidePanel, cx| with_workbench(cx, |wb, window, cx| wb.dock.hide_current(window, cx)));
    cx.on_action(|_: &ToggleZoomPanel, cx| with_workbench(cx, |wb, window, cx| wb.dock.toggle_zoom_current(window, cx)));
    // 사용자 지정 명령 = 설정 대화상자 「도구 모음·단추」 쪽(해당 탭). 우클릭 메뉴는 그대로 빠른 켜기/끄기다.
    cx.on_action(|_: &CustomizeToolbar, cx| buttons_page::open_in_workbench(buttons_page::ButtonsTab::Toolbar, cx));
    cx.on_action(|_: &ResetToolbar, cx| toolbar_custom::reset(cx));
    cx.on_action(|_: &CustomizeStatusbar, cx| buttons_page::open_in_workbench(buttons_page::ButtonsTab::Statusbar, cx));
    cx.on_action(|_: &CustomizeActivityBar, cx| buttons_page::open_in_workbench(buttons_page::ButtonsTab::Activity, cx));
    cx.on_action(|_: &ToggleStatusbar, cx| {
        update_shell_prefs(cx, |p| p.layout.statusbar = !p.layout.statusbar);
        refresh_menus(cx);
        cx.refresh_windows();
    });
    cx.on_action(|_: &ToggleToolbar, cx| {
        let shown = toolbar_shown(cx);
        update_shell_prefs(cx, |p| p.layout.toolbar = Some(!shown));
        refresh_menus(cx);
        cx.refresh_windows();
    });
    cx.on_action(|a: &OpenMenuByKey, cx| {
        let key = a.key;
        with_workbench(cx, move |wb, window, cx| {
            let bar = wb.menu_bar().clone();
            bar.update(cx, |bar, cx| {
                if let Some(ix) = bar.menu_index_for_mnemonic(key, cx) {
                    bar.open_menu(ix, window, cx);
                }
            });
        });
    });
    cx.on_action(|a: &ToggleToolTab, cx| {
        // 패널 ID 로 찾는다: 패널을 어느 도크로 옮겼든 그 패널을 연다.
        let tab = a.tab.clone();
        with_workbench(cx, move |wb, window, cx| wb.dock.toggle(&tab, window, cx));
    });
}

/// 주 창 화면에 창 문맥을 붙여 일을 시킨다. 액션 처리 중에는 창이 빌려져 있으므로 미뤄서 한다.
fn with_workbench(
    cx: &mut App,
    f: impl FnOnce(&mut Workbench, &mut Window, &mut Context<Workbench>) + 'static,
) {
    let Some((handle, wb)) = cx.global::<ShellRuntime>().main.clone() else {
        return;
    };
    cx.defer(move |cx| {
        let _ = handle.update(cx, |_, window, cx| {
            let _ = wb.update(cx, |wb, cx| f(wb, window, cx));
        });
    });
}

/// 종료 가드: 끝내기 전에 앱이 확인한다(예: 커밋하지 않은 트랜잭션). `true`면 바로 끝내고,
/// `false`면 앱이 스스로 묻고 나중에 [`quit_now`]를 부른다.
type QuitGuardFn = std::rc::Rc<dyn Fn(&mut Window, &mut App) -> bool>;

struct QuitGuard(QuitGuardFn);

impl Global for QuitGuard {}

/// 종료 가드를 건다(`app.quit` 명령과 주 창 닫기 단추 모두).
pub fn set_quit_guard(cx: &mut App, guard: impl Fn(&mut Window, &mut App) -> bool + 'static) {
    cx.set_global(QuitGuard(std::rc::Rc::new(guard)));
}

fn quit_allowed(window: &mut Window, cx: &mut App) -> bool {
    match cx.try_global::<QuitGuard>().map(|g| g.0.clone()) {
        Some(guard) => guard(window, cx),
        None => true,
    }
}

/// 끝내기를 요청한다. 가드가 있으면 묻고, 없거나 허락하면 끝낸다.
pub fn request_quit(cx: &mut App) {
    let main = cx.global::<ShellRuntime>().main.clone();
    cx.defer(move |cx| {
        let allowed = match main {
            Some((handle, _)) => handle.update(cx, |_, window, cx| quit_allowed(window, cx)).unwrap_or(true),
            None => true,
        };
        if allowed {
            quit_now(cx);
        }
    });
}

/// 가드 없이 바로 끝낸다(설정 저장 후).
pub fn quit_now(cx: &mut App) {
    flush_prefs(cx);
    cx.quit();
}

/// 현재 테마 모드.
pub fn current_theme(cx: &App) -> lumi_theme::Mode {
    if cx.theme().mode.is_dark() {
        lumi_theme::Mode::Dark
    } else {
        lumi_theme::Mode::Light
    }
}

/// 테마를 바꾸고 저장한다. 모든 창이 다시 그려지고 메뉴 체크 표시도 바뀐다.
pub fn set_theme(cx: &mut App, mode: lumi_theme::Mode) {
    lumi_theme::set_mode(cx, mode);
    // 테마를 다시 불러오면 글꼴 크기가 토큰 값으로 돌아가므로 설정 값을 다시 건다.
    apply_font_sizes(cx);
    update_shell_prefs(cx, |p| p.appearance.theme = mode.name().to_string());
    refresh_menus(cx);
}

/// 설정의 글꼴 크기·이름을 테마에 건다.
pub fn apply_font_sizes(cx: &mut App) {
    let a = shell_prefs(cx).appearance.clone();
    let (ui, editor) = a.font_sizes();
    lumi_theme::set_font_sizes(cx, ui, editor);
    // 이름을 고른 적이 없으면 테마가 이미 기본 글꼴이라 건너뛴다(글꼴 목록 읽기 비용)
    if !a.ui_font_family.is_empty() || !a.editor_font_family.is_empty() || cx.has_global::<FamiliesApplied>() {
        lumi_theme::set_font_families(cx, Some(&a.ui_font_family), Some(&a.editor_font_family));
        cx.set_global(FamiliesApplied);
    }
}

/// 글꼴 이름을 한 번이라도 걸었다(되돌릴 때 기본으로 다시 걸어야 한다).
struct FamiliesApplied;
impl gpui_kit::Global for FamiliesApplied {}

/// 글꼴 확대(`delta` > 0)·축소(< 0)·기본값(0). 설정에 저장한다.
pub fn zoom(cx: &mut App, delta: f32) {
    let only = zoom_editor_only(cx);
    update_shell_prefs(cx, move |p| p.appearance.zoom_scoped(delta, only));
    apply_font_sizes(cx);
}

/// 확대 비율(%)을 바로 정한다(상태 표시줄 슬라이더 등).
pub fn set_zoom_percent(cx: &mut App, percent: u32) {
    let only = zoom_editor_only(cx);
    update_shell_prefs(cx, move |p| p.appearance.zoom_to_scoped(percent, only));
    apply_font_sizes(cx);
}

/// 지금 확대 비율(%)과 고를 수 있는 범위.
pub fn zoom_state(cx: &App) -> (u32, (u32, u32)) {
    let only = zoom_editor_only(cx);
    let a = &shell_prefs(cx).appearance;
    (a.zoom_percent_scoped(only), a.zoom_percent_range_scoped(only))
}

/// 사용자가 UI 언어를 바꿀 수 있는 앱인가(`ShellConfig::language_switch`). 셸을 띄우기 전(시험 등)이면 참.
pub fn language_switch(cx: &App) -> bool {
    cx.try_global::<ShellRuntime>().is_none_or(|r| r.config.language_switch)
}

/// 확대·축소가 편집기 글꼴에만 적용되는 앱인가(`ShellConfig::zoom_editor_only`).
pub fn zoom_editor_only(cx: &App) -> bool {
    cx.try_global::<ShellRuntime>().is_some_and(|r| r.config.zoom_editor_only)
}

/// 편집기 글꼴 확대 비율(1.0 = 기본). 문서 미리보기처럼 편집기와 함께 커져야 하는 곳이 쓴다.
pub fn editor_zoom_ratio(cx: &App) -> f32 {
    let a = &shell_prefs(cx).appearance;
    let d = AppearancePrefs::default();
    a.font_sizes().1 / d.editor_font_size
}

/// 언어를 바꾸고 저장한다. 우리 카탈로그, gpui-component 내장 문구, 메뉴가 함께 바뀐다(재시작 불필요).
pub fn set_language(cx: &mut App, locale: &str) {
    let chosen = match lumi_i18n::global().set_locale(locale) {
        Ok(l) => l,
        Err(e) => {
            log::warn!("언어 전환 실패: {e}");
            return;
        }
    };
    if !lumi_i18n::thread_locale_pinned() {
        gpui_kit::component::set_locale(&chosen);
    }
    update_shell_prefs(cx, |p| p.appearance.language = chosen.clone());
    refresh_menus(cx);
    // 열려 있는 대화상자의 입력란 플레이스홀더 등(만들 때 넣은 글)을 새 언어로 다시 건다
    relocalize::relocalize(cx);
    cx.refresh_windows();
}

/// 도구 패널을 보이고 고른다(앱이 부른다. 예: 오류가 나면 "출력"). 패널이 **어느 도크에 있든** 찾아 연다(닫힌 도크는
/// 열고, 숨긴 패널은 다시 보인다). 초점은 옮기지 않는다. 지금 처리가 끝난 뒤에 한다(앱 엔터티를 고치는 도중에 불러도 된다).
pub fn show_tool(cx: &mut App, tab: &str) {
    let tab = tab.to_string();
    with_workbench(cx, move |wb, window, cx| wb.dock.reveal(&tab, window, cx));
}

/// 주 창(작업 영역)이 준비됐는가 — 아니면 도크·도구 창 명령은 조용히 버려진다(앱 시작 직후).
pub fn workbench_ready(cx: &App) -> bool {
    cx.try_global::<ShellRuntime>().is_some_and(|r| r.main.is_some())
}

/// 도크를 열거나 닫는다(이미 그 상태면 그대로). 실행 시점의 실제 상태를 보므로 지난 그리기의 사본이 늦어도 틀리지 않는다.
pub fn set_tool_window_open(cx: &mut App, side: ToolSide, open: bool) {
    with_workbench(cx, move |wb, window, cx| wb.dock.set_side_open(side, open, window, cx));
}

/// 도크(왼쪽·오른쪽·아래 도구 창) 열기/닫기.
pub fn toggle_tool_window(cx: &mut App, side: ToolSide) {
    with_workbench(cx, move |wb, window, cx| wb.dock.toggle_dock(side, window, cx));
}

/// 도크 크기(내용 폭·높이, 논리 픽셀)를 정한다. 도구 창 최소·가운데 최소를 지킨다(시험·명령).
pub fn set_tool_window_size(cx: &mut App, side: ToolSide, size: f32) {
    with_workbench(cx, move |wb, window, cx| {
        // 도크 영역(도구 창 띠 안쪽)의 지난 그리기 크기. 아직 그리지 않았으면 창 크기.
        let measured = wb.dock.area.read(cx).bounds().size;
        let viewport = if measured.width > Pixels::ZERO { measured } else { window.viewport_size() };
        let container = match side {
            ToolSide::Bottom => viewport.height.as_f32(),
            _ => viewport.width.as_f32(),
        };
        wb.dock.resize_dock(side, size, container, window, cx);
    });
}

/// 메뉴 접근 키마다 Alt+글자 단축키를 건다(이미 건 글자는 다시 걸지 않는다).
/// 지금 처리하는 액션이 **키 입력에서 온 것**인가(키를 받을 때 켜고, 그 키의 처리가 끝나면 끈다).
#[derive(Default)]
struct KeyDispatch {
    active: bool,
    _watch: Option<Subscription>,
}
impl Global for KeyDispatch {}

/// 꺼진 명령을 **단축키로** 실행하지 못하게 한다([`ShellConfig::guard_disabled_actions`]).
///
/// 단축키는 액션을 곧바로 처리기에 보낸다 — 메뉴·팔레트·도구 모음과 달리 `enabled_when` 을 거치지 않는다. 그래서 메뉴에서는
/// 흐린 명령이 키로는 돌았다(읽기 전용 문서에서 서식 키 등, 2026-11-11 검토). 여기서 켜짐 판정이 있는 명령의 액션 형마다 캡처
/// 단계 리스너를 걸어, **키 입력에서 온** 액션이고 그 형을 쓰는 명령이 **모두** 꺼져 있으면 전달을 멈춘다.
///
/// - 키 입력에서 온 것만 막는다: 화면의 단추(표 위의 도구 줄, 거터의 변경 막대 …)는 제 문맥으로 명령을 보낸다 — 전역 사본으로
///   본 켜짐 판정(캐럿이 표 안인가 등)과 어긋나도 돌아야 한다.
/// - 같은 형을 여러 명령이 쓰면(칸 번호를 든 액션) 어느 것인지 가릴 수 없어 하나라도 켜져 있으면 보낸다.
/// - `input::…` 액션은 입력란도 쓰므로 뺀다(문서가 없어도 대화상자 입력란의 복사·붙여넣기는 돌아야 한다).
fn guard_disabled_actions(cx: &mut App, registry: &ActionRegistry) {
    use std::collections::BTreeMap;
    let watch = cx.intercept_keystrokes(|_, _, cx| {
        cx.default_global::<KeyDispatch>().active = true;
        // 이 키의 처리(액션 전달)가 끝난 뒤에 끈다 — 처리기가 미뤄 보내는 다른 명령은 키 입력에서 온 것이 아니다
        cx.defer(|cx| cx.default_global::<KeyDispatch>().active = false);
    });
    cx.default_global::<KeyDispatch>()._watch = Some(watch);
    let mut by_type: BTreeMap<std::any::TypeId, Vec<SharedString>> = BTreeMap::new();
    for spec in registry.specs().iter().filter(|s| s.has_enabled_when()) {
        if spec.action().name().starts_with("input::") {
            continue;
        }
        by_type.entry(spec.action().as_any().type_id()).or_default().push(spec.id().clone());
    }
    for (ty, ids) in by_type {
        cx.on_action_capture_by_type(ty, move |cx| {
            if !cx.try_global::<KeyDispatch>().is_some_and(|k| k.active) {
                return;
            }
            let Some(reg) = cx.try_global::<ActionRegistry>() else { return };
            // 등록된 것 가운데 하나라도 켜져 있으면 보낸다(지워진 명령은 세지 않는다)
            let mut any = false;
            let mut enabled = false;
            for id in &ids {
                if let Some(spec) = reg.get(id) {
                    any = true;
                    enabled |= spec.is_enabled(cx);
                }
            }
            if any && !enabled {
                cx.stop_propagation();
            }
        });
    }
}

fn bind_menu_access_keys(cx: &mut App, registry: &ActionRegistry) {
    let keys = registry.top_menu_access_keys(lumi_i18n::global());
    bind_access_key_chars(cx, &keys);
}

#[derive(Default)]
struct BoundAccessKeys(std::collections::BTreeSet<char>);

impl Global for BoundAccessKeys {}

fn bind_access_key_chars(cx: &mut App, keys: &[char]) {
    let bound = cx.default_global::<BoundAccessKeys>();
    let new: Vec<char> = keys.iter().copied().filter(|c| bound.0.insert(*c)).collect();
    if new.is_empty() {
        return;
    }
    cx.bind_keys(new.into_iter().map(|c| {
        KeyBinding::new(&format!("alt-{c}"), OpenMenuByKey { key: c }, None)
    }));
}

/// [`refresh_menus_soon`]이 걸어 둔 다시 만들기가 있는가, [`refresh_menus`]를 몇 번 돌았나(시험).
#[derive(Default)]
struct MenuRefreshPending(bool, u64);

impl Global for MenuRefreshPending {}

/// 메뉴 다시 만들기를 이번 처리 끝(`defer`)으로 미루고 여러 번 부른 것을 한 번으로 합친다.
///
/// 선택·초점처럼 짧은 사이에 여러 번 바뀌는 상태를 따라 메뉴를 맞출 때 쓴다(탐색기 화살표 키 반복, 초점 이동의 나감+들어옴).
/// 흐림·체크 상태는 같은 처리 끝에서 [`refresh_menus`]와 똑같이 갱신된다. 곧바로 맞아야 하면 [`refresh_menus`]를 쓴다.
pub fn refresh_menus_soon(cx: &mut App) {
    let pending = cx.default_global::<MenuRefreshPending>();
    if pending.0 {
        return;
    }
    pending.0 = true;
    cx.defer(|cx| {
        cx.default_global::<MenuRefreshPending>().0 = false;
        refresh_menus(cx);
    });
}

/// 미뤄 둔 다시 만들기가 있는가(시험).
pub fn menu_refresh_pending(cx: &App) -> bool {
    cx.try_global::<MenuRefreshPending>().is_some_and(|p| p.0)
}

/// 지금까지 [`refresh_menus`]로 메뉴를 다시 만든 횟수(시험: 선택 하나에 한 번인지 센다).
pub fn menu_refresh_count(cx: &App) -> u64 {
    cx.try_global::<MenuRefreshPending>().map_or(0, |p| p.1)
}

/// 레지스트리로 메뉴를 다시 만든다(언어, 체크 상태가 바뀐 뒤).
///
/// macOS는 시스템 메뉴 막대(`set_menus`), Windows·Linux는 제목 표시줄의 `AppMenuBar`가 같은 메뉴를 그린다.
pub fn refresh_menus(cx: &mut App) {
    cx.default_global::<MenuRefreshPending>().1 += 1;
    let build = |cx: &App| {
        let reg = ActionRegistry::global(cx);
        reg.build_menus_dynamic(
            lumi_i18n::global(),
            &|spec| spec.is_checked(cx),
            &|spec| spec.is_enabled(cx),
            &|spec| if spec.is_menu_visible(cx) { spec.dynamic_title(cx) } else { Some(None) },
            false,
        )
    };
    let mut menus = build(cx);
    // macOS 는 첫 메뉴를 앱 메뉴(제목 = 프로세스 이름)로 쓴다 — 앱 메뉴를 따로 넣고 정보·설정·종료를 그리로 옮긴다(mac_menu)
    if cfg!(target_os = "macos") {
        menus = mac_menu::arrange(menus, cx);
    }
    cx.set_menus(menus);
    // 앱 메뉴 막대(Windows·Linux)는 접근 키 `&` 표시가 든 이름을 쓴다.
    let owned = {
        let reg = ActionRegistry::global(cx);
        reg.build_menus_dynamic(
            lumi_i18n::global(),
            &|spec| spec.is_checked(cx),
            &|spec| spec.is_enabled(cx),
            &|spec| if spec.is_menu_visible(cx) { spec.dynamic_title(cx) } else { Some(None) },
            true,
        )
    }
    .into_iter()
    .map(Menu::owned)
    .collect();
    let registry_keys = ActionRegistry::global(cx).top_menu_access_keys(lumi_i18n::global());
    bind_access_key_chars(cx, &registry_keys);
    GlobalState::global_mut(cx).set_app_menus(owned);

    let menu_bar = cx
        .global::<ShellRuntime>()
        .main
        .as_ref()
        .and_then(|(_, wb)| wb.upgrade())
        .map(|wb| wb.read(cx).menu_bar().clone());
    if let Some(bar) = menu_bar {
        bar.update(cx, |bar, cx| bar.reload(cx));
    }
    // 도구 모음의 흐림·체크 상태도 같은 때 다시 그린다.
    cx.refresh_windows();
}

/// 레지스트리의 팝업 묶음 `group`으로 문맥 메뉴를 채운다. 체크·흐림 상태는 지금 값으로 묻는다.
///
/// ```ignore
/// div().context_menu(|menu, _, cx| lumi_shell::fill_popup_menu(menu, "explorer/node", cx))
/// ```
pub fn fill_popup_menu(
    mut menu: gpui_kit::component::menu::PopupMenu,
    group: &str,
    cx: &App,
) -> gpui_kit::component::menu::PopupMenu {
    let entries = ActionRegistry::global(cx).popup_entries_with(
        group,
        lumi_i18n::global(),
        &|spec| spec.is_checked(cx),
        &|spec| spec.is_popup_enabled(cx),
        &|spec| spec.is_popup_visible(cx),
    );
    for entry in entries {
        menu = match entry {
            PopupEntry::Separator => menu.separator(),
            PopupEntry::Action {
                title,
                action,
                checked,
                disabled,
                ..
            } => menu.menu_with_check_and_disabled(title, checked, action, disabled),
            // 창 문맥이 없어 하위 메뉴를 만들 수 없다: 하위 메뉴가 있는 묶음은 [`fill_popup_menu_in`]을 쓴다.
            PopupEntry::Submenu { .. } => menu,
        };
    }
    menu
}

/// [`fill_popup_menu`]와 같고, 하위 메뉴([`ActionRegistry::add_popup_menu`])도 만든다(창 문맥이 필요하다).
///
/// ```ignore
/// div().context_menu(|menu, window, cx| lumi_shell::fill_popup_menu_in(menu, "explorer/relation", window, cx))
/// ```
pub fn fill_popup_menu_in(
    menu: gpui_kit::component::menu::PopupMenu,
    group: &str,
    window: &mut Window,
    cx: &mut Context<gpui_kit::component::menu::PopupMenu>,
) -> gpui_kit::component::menu::PopupMenu {
    let entries = ActionRegistry::global(cx).popup_entries_with(
        group,
        lumi_i18n::global(),
        &|spec| spec.is_checked(cx),
        &|spec| spec.is_popup_enabled(cx),
        &|spec| spec.is_popup_visible(cx),
    );
    fill_entries(menu, entries, window, cx)
}

/// [`fill_popup_menu_in`]과 같되 항목 이름에 **접근 키(`&`)를 붙이지 않는다**. 한 메뉴에 묶음 여럿을 이어 붙일 때 쓴다 —
/// 묶음마다 따로 정한 접근 키가 서로 겹치므로(같은 글자가 두 항목), 겹칠 수 있는 묶음은 키 없이 보인다. 하위 메뉴는 그대로.
pub fn fill_popup_menu_plain_in(
    menu: gpui_kit::component::menu::PopupMenu,
    group: &str,
    window: &mut Window,
    cx: &mut Context<gpui_kit::component::menu::PopupMenu>,
) -> gpui_kit::component::menu::PopupMenu {
    let entries = {
        let reg = ActionRegistry::global(cx);
        let tr = lumi_i18n::global();
        let mut entries = reg.popup_entries_with(group, tr, &|spec| spec.is_checked(cx), &|spec| spec.is_popup_enabled(cx), &|spec| spec.is_popup_visible(cx));
        for e in &mut entries {
            if let PopupEntry::Action { id, title, .. } = e {
                *title = registry::mnemonic_label(&reg.menu_item_title(id, tr), None);
            }
        }
        entries
    };
    fill_entries(menu, entries, window, cx)
}

fn fill_entries(
    mut menu: gpui_kit::component::menu::PopupMenu,
    entries: Vec<PopupEntry>,
    window: &mut Window,
    cx: &mut Context<gpui_kit::component::menu::PopupMenu>,
) -> gpui_kit::component::menu::PopupMenu {
    for entry in entries {
        menu = match entry {
            PopupEntry::Separator => menu.separator(),
            PopupEntry::Action { title, action, checked, disabled, .. } => {
                menu.menu_with_check_and_disabled(title, checked, action, disabled)
            }
            // 하위 메뉴는 열 때의 체크·흐림 상태로 다시 묻는다.
            PopupEntry::Submenu { title, path, .. } => {
                menu.submenu(title, window, cx, move |sub, window, cx| fill_popup_menu_in(sub, &path, window, cx))
            }
        };
    }
    menu
}

/// ID로 명령을 실행한다(MCP 도구, UI 시험, 스크립트, 단추). 활성 창이 있으면 그 창으로, 없으면 전역 처리기로 보낸다.
///
/// 창 이벤트 처리 중(단추 `on_click` 등)에는 창이 빌려져 있어 바로 보내면 "window not found"가 나므로
/// 이번 처리가 끝난 뒤(`defer`) 보낸다. ID 확인은 바로 한다.
pub fn dispatch(cx: &mut App, id: &str) -> Result<(), RegistryError> {
    let action = ActionRegistry::global(cx).build_action(id)?;
    cx.defer(move |cx| cx.dispatch_action(action.as_ref()));
    Ok(())
}

/// 설정 파일을 시스템 기본 프로그램으로 연다(설정 화면은 나중 단계).
/// `app.settings`(설정...)가 열 앱 화면. 없으면 설정 파일(`config.toml`)을 시스템 편집기로 연다.
struct SettingsOpener(std::rc::Rc<dyn Fn(&mut Window, &mut App)>);

impl Global for SettingsOpener {}

/// `app.settings`(Ctrl+Alt+S)가 설정 파일 대신 이 화면(앱 설정 대화상자)을 열게 한다.
pub fn set_settings_opener(cx: &mut App, open: impl Fn(&mut Window, &mut App) + 'static) {
    cx.set_global(SettingsOpener(std::rc::Rc::new(open)));
}

/// 설정 파일(`config.toml`)을 시스템 편집기로 연다(저장해 둔 뒤). 메모리로만 도는 중이면 알림.
pub fn open_settings_file(cx: &mut App) {
    flush_prefs(cx);
    match prefs_path(cx) {
        Some(path) if path.exists() => cx.open_with_system(&path),
        _ => {
            let msg = lumi_i18n::t!("shell.settings.memory_only");
            with_workbench(cx, move |_, window, cx| {
                use gpui_kit::component::WindowExt as _;
                window.push_notification(
                    gpui_kit::component::notification::Notification::warning(msg),
                    cx,
                );
            });
        }
    }
}

/// 주 창을 연다. `build`가 앱 화면(가운데, 도구 창)을 만든다.
pub fn open_main_window(
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> WorkbenchParts,
) -> Result<AnyWindowHandle, ShellError> {
    let config = cx.global::<ShellRuntime>().config.clone();
    // 저장 위치를 지금 모니터 구성에 맞춘다(모니터를 뺐으면 보이는 곳으로, docs/24 '창 위치 복구').
    let placement = window_place::initial_placement(cx);
    let options = WindowOptions {
        window_bounds: Some(placement.bounds),
        display_id: placement.display,
        window_min_size: Some(size(
            px(window_fit::MIN_SIZE.0),
            px(window_fit::MIN_SIZE.1),
        )),
        ..TitleBar::window_options()
    };
    let app_name = config.app_name.clone();
    let (handle, workbench) = gpui_kit::open_window(options, cx, move |window, cx| {
        let parts = build(window, cx);
        let wb = cx.new(|cx| Workbench::new(app_name, parts, window, cx));
        let focus = wb.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| {
            if window.focused(cx).is_none() {
                focus.focus(window, cx);
            }
        });
        wb
    })
    .map_err(|e| ShellError::Window(e.to_string()))?;

    let title = config.app_name.clone();
    let _ = handle.update(cx, |_, window, cx| {
        window.set_window_title(&title);
        window.activate_window();
        // 창 닫기 단추도 종료 가드를 거친다
        window.on_window_should_close(cx, quit_allowed);
        if placement.recovered {
            // 첫 화면이 그려진 뒤 한 번 알린다.
            window.defer(cx, window_place::notify_moved);
        }
    });
    let watch = window_place::watch_displays(handle, cx);
    let rt = cx.global_mut::<ShellRuntime>();
    rt.main = Some((handle, workbench.downgrade()));
    rt.display_watch = Some(watch);
    refresh_menus(cx);
    Ok(handle)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "tests/language_switch.rs"]
mod language_switch_tests;
