//! 셸이 처리하는 GPUI 액션과 표준 명령 등록.
//!
//! 액션 타입은 셸이 정의하고 처리기도 셸이 단다([`crate::init`]). **ID와 메뉴 위치는 등록할 때 정한다.**
//! 그래서 도구 창 전환처럼 앱마다 이름이 다른 명령(SQLStudio의 `view.toggle_explorer`)도
//! 같은 액션 타입을 앱 고유 ID로 등록해 쓴다.

use gpui_kit::Action;
use serde::Deserialize;

use crate::layout::ToolSide;

/// 앱 메뉴 막대의 메뉴를 접근 키로 연다(Alt+글자). 셸이 메뉴 접근 키마다 단축키를 건다.
#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = lumi_shell, no_json)]
pub struct OpenMenuByKey {
    pub key: char,
}

/// 도구 패널 하나를 열거나 닫는다([`register_tool_panel`]으로 앱 고유 ID에 붙인다). 패널은 ID 로 찾는다 —
/// 어느 도크에 있든 그 패널이다(자리는 사용자 배치가 정한다).
#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = lumi_shell, no_json)]
pub struct ToggleToolTab {
    pub tab: String,
}
use crate::registry::{ActionRegistry, ActionSpec, RegistryError};

gpui_kit::actions!(
    lumi_shell,
    [
        /// 명령 팔레트를 연다.
        OpenCommandPalette,
        /// 다크 ↔ 라이트.
        ToggleTheme,
        /// 다크 테마.
        UseDarkTheme,
        /// 라이트 테마.
        UseLightTheme,
        /// 등록된 언어를 차례로 바꾼다.
        SwitchLanguage,
        /// 한국어.
        UseKorean,
        /// 영어.
        UseEnglish,
        /// 설정 파일을 연다(설정 화면은 나중 단계).
        OpenSettings,
        /// 프로그램 정보.
        ShowAbout,
        /// 종료(설정을 저장한다).
        Quit,
        /// macOS 앱 메뉴: 이 앱 가리기.
        HideApp,
        /// macOS 앱 메뉴: 다른 앱 가리기.
        HideOtherApps,
        /// macOS 앱 메뉴: 모두 보기.
        ShowAllApps,
        /// 왼쪽 도구 창 보이기/숨기기.
        ToggleLeftToolWindow,
        /// 오른쪽 도구 창 보이기/숨기기.
        ToggleRightToolWindow,
        /// 아래 도구 창 보이기/숨기기.
        ToggleBottomToolWindow,
        /// 글꼴 크게(UI·에디터 함께 1px).
        ZoomIn,
        /// 글꼴 작게.
        ZoomOut,
        /// 글꼴 크기 기본값.
        ZoomReset,
        /// 주 도구 모음 보이기/숨기기.
        ToggleToolbar,
        /// 주 도구 모음 사용자 지정: 설정 대화상자 「도구 모음·단추」 쪽(주 도구 모음 탭)을 연다.
        CustomizeToolbar,
        /// 주 도구 모음을 기본값(모두 보임·등록 순서)으로.
        ResetToolbar,
        /// 활동 바 사용자 지정: 설정 대화상자 「도구 모음·단추」 쪽(활동 바 탭).
        CustomizeActivityBar,
        /// 상태 표시줄 사용자 지정(칩 켜기/끄기·구역 안 순서): 설정 대화상자 「도구 모음·단추」 쪽(상태 표시줄 탭).
        CustomizeStatusbar,
        /// 도구 창 배치를 기본으로 되돌린다(docs/34).
        ResetLayout,
        /// 도구 창 배치 잠금(끌어 옮기기 막기) 켜기/끄기.
        ToggleLayoutLock,
        /// 창 왼·오른 가장자리 도구 창 띠(패널 아이콘) 보이기/숨기기.
        ToggleToolStrips,
        /// 창 맨 아래 상태 표시줄 보이기/숨기기(기본 숨김).
        ToggleStatusbar,
        /// 지금 패널을 왼쪽 도크로.
        MovePanelLeft,
        /// 지금 패널을 오른쪽 도크로.
        MovePanelRight,
        /// 지금 패널을 아래 도크로.
        MovePanelBottom,
        /// 지금 패널을 문서 영역 위로(가운데 분할).
        MovePanelTop,
        /// 지금 패널 숨기기(탭 × 와 같다).
        HidePanel,
        /// 지금 패널의 그룹 최대화 / 되돌리기.
        ToggleZoomPanel,
    ]
);

/// 표준 메뉴 경로와 순서. 앱은 이 사이에 자기 메뉴를 끼울 수 있다(예: `query` = 300).
pub mod menus {
    pub const FILE: &str = "file";
    pub const EDIT: &str = "edit";
    pub const VIEW: &str = "view";
    pub const VIEW_APPEARANCE: &str = "view/appearance";
    pub const VIEW_LANGUAGE: &str = "view/language";
    pub const VIEW_TOOL_WINDOWS: &str = "view/tool_windows";
    /// 보기 > 도구 창 > 패널 옮기기 ▸
    pub const VIEW_TOOL_WINDOWS_MOVE: &str = "view/tool_windows/move";
    pub const HELP: &str = "help";
}

/// 표준 메뉴(파일, 편집, 보기, 도움말)와 표준 명령을 등록한다.
///
/// | ID | 기본 단축키 | 메뉴 |
/// |---|---|---|
/// | `app.command_palette` | Ctrl+K, Ctrl+Shift+P (macOS Cmd+K) | 보기 |
/// | `app.settings` | Ctrl+Alt+S | 파일 |
/// | `app.quit` | Ctrl+Q (macOS Cmd+Q) | 파일 |
/// | `app.toggle_theme` | — | 보기 > 모양 |
/// | `app.theme.dark`, `app.theme.light` | — | 보기 > 모양 (체크) |
/// | `app.switch_language` | — | 보기 > 언어 |
/// | `app.language.ko`, `app.language.en` | — | 보기 > 언어 (체크) |
/// | `view.zoom_in`, `view.zoom_out`, `view.zoom_reset` | Ctrl+=, Ctrl+-, Ctrl+0 | 보기 |
/// | `app.about` | — | 도움말 |
///
/// 도구 창 전환은 앱이 [`register_tool_window_toggle`]로 자기 ID를 붙여 등록한다.
pub fn register_standard(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.add_menu(menus::FILE, 100)?;
    reg.add_menu(menus::EDIT, 200)?;
    reg.add_menu(menus::VIEW, 500)?;
    reg.add_menu(menus::VIEW_TOOL_WINDOWS, 100)?;
    reg.add_menu(menus::VIEW_APPEARANCE, 300)?;
    reg.add_menu(menus::VIEW_LANGUAGE, 310)?;
    reg.add_menu(menus::HELP, 900)?;

    reg.register(
        ActionSpec::new("app.settings", OpenSettings)
            .icon(gpui_kit::assets::IconName::Settings)
            .activity("manage", 100)
            .key("ctrl-alt-s")
            .menu(menus::FILE, 800),
    )?;
    reg.register(
        ActionSpec::new("app.quit", Quit)
            .icon(gpui_kit::assets::IconName::LogOut)
            .key("secondary-q")
            .menu(menus::FILE, 900),
    )?;

    reg.register(
        ActionSpec::new("app.command_palette", OpenCommandPalette)
            .icon(gpui_kit::assets::IconName::Command)
            // 세 앱 공통 Ctrl+K(macOS Cmd+K, 사용자 결정 2026-11-06). Ctrl+Shift+P 는 VS Code 습관용 별칭.
            // 나중에 등록한 바인딩이 우선이라 메뉴·팔레트에는 Ctrl+K가 보인다.
            .key("secondary-shift-p")
            .key("secondary-k")
            .menu(menus::VIEW, 200),
    )?;

    reg.register(
        ActionSpec::new("view.zoom_in", ZoomIn)
            .icon(gpui_kit::assets::IconName::ZoomIn)
            .key("secondary-=")
            .key("secondary-+")
            .menu(menus::VIEW, 400),
    )?;
    reg.register(
        ActionSpec::new("view.zoom_out", ZoomOut)
            .icon(gpui_kit::assets::IconName::ZoomOut)
            .key("secondary--")
            .menu(menus::VIEW, 410),
    )?;
    reg.register(
        ActionSpec::new("view.zoom_reset", ZoomReset)
            .key("secondary-0")
            .menu(menus::VIEW, 420),
    )?;

    reg.register(
        ActionSpec::new("app.toggle_theme", ToggleTheme)
            .icon(gpui_kit::assets::IconName::SunMoon).menu(menus::VIEW_APPEARANCE, 100),
    )?;
    reg.register(
        ActionSpec::new("app.theme.dark", UseDarkTheme)
            .menu(menus::VIEW_APPEARANCE, 200)
            .checked(|cx| crate::current_theme(cx).is_dark()),
    )?;
    reg.register(
        ActionSpec::new("app.theme.light", UseLightTheme)
            .menu(menus::VIEW_APPEARANCE, 210)
            .checked(|cx| !crate::current_theme(cx).is_dark()),
    )?;

    reg.register(
        ActionSpec::new("app.switch_language", SwitchLanguage).menu(menus::VIEW_LANGUAGE, 100),
    )?;
    reg.register(
        ActionSpec::new("app.language.ko", UseKorean)
            .menu(menus::VIEW_LANGUAGE, 200)
            .checked(|_| lumi_i18n::global().locale() == "ko"),
    )?;
    reg.register(
        ActionSpec::new("app.language.en", UseEnglish)
            .menu(menus::VIEW_LANGUAGE, 210)
            .checked(|_| lumi_i18n::global().locale() == "en"),
    )?;

    reg.register(ActionSpec::new("app.about", ShowAbout)
            .icon(gpui_kit::assets::IconName::Info).activity("manage", 130).menu(menus::HELP, 900))?;
    reg.register(
        ActionSpec::new("view.toggle_toolbar", ToggleToolbar)
            .menu(menus::VIEW_TOOL_WINDOWS, 50)
            .checked(crate::toolbar_shown),
    )?;
    // 도구 모음 사용자 지정(우클릭 메뉴를 키보드로). 단추마다 보임 토글은 메뉴 전용 항목이라 명령이 아니다.
    reg.register(ActionSpec::new("toolbar.customize", CustomizeToolbar).menu(menus::VIEW_TOOL_WINDOWS, 55))?;
    reg.register(ActionSpec::new("toolbar.reset", ResetToolbar))?;
    // 도구 창 도킹(docs/34): 도구 창 띠(체크) · 왼·오른·아래 도크 열기/닫기(체크) · 패널 옮기기 ▸ · 숨기기 · 최대화(체크)
    // · 기본 배치로 되돌리기 · 배치 잠금(체크). 옮기기·숨기기·최대화는 탭 문맥 메뉴(`dock/tab`)에도.
    reg.add_menu(menus::VIEW_TOOL_WINDOWS_MOVE, 800)?;
    reg.register(
        ActionSpec::new("view.activity_bar", ToggleToolStrips)
            .menu(menus::VIEW_TOOL_WINDOWS, 60)
            .checked(|cx| crate::prefs::shell_prefs(cx).layout.strips),
    )?;
    reg.register(ActionSpec::new("view.activity_bar_customize", CustomizeActivityBar).menu(menus::VIEW_TOOL_WINDOWS, 61))?;
    // 상태 표시줄(체크, 기본 꺼짐 — 안 A, docs/24 '상태 표시줄 숨김(안 A)')
    reg.register(
        ActionSpec::new("view.statusbar", ToggleStatusbar)
            .menu(menus::VIEW, 250)
            .checked(|cx| crate::prefs::shell_prefs(cx).layout.statusbar),
    )?;
    reg.register(ActionSpec::new("view.statusbar_customize", CustomizeStatusbar).menu(menus::VIEW_TOOL_WINDOWS, 62))?;
    for (id, side, order) in [
        ("view.dock.left", ToolSide::Left, 200),
        ("view.dock.right", ToolSide::Right, 210),
        ("view.dock.bottom", ToolSide::Bottom, 220),
    ] {
        let spec = match side {
            ToolSide::Left => ActionSpec::new(id, ToggleLeftToolWindow),
            ToolSide::Right => ActionSpec::new(id, ToggleRightToolWindow),
            ToolSide::Bottom => ActionSpec::new(id, ToggleBottomToolWindow),
        };
        reg.register(
            spec.menu(menus::VIEW_TOOL_WINDOWS, order)
                .checked(move |cx| crate::dock::snapshot(cx).dock_open(side))
                .enabled_when(move |cx| crate::dock::snapshot(cx).dock_has_panels(side)),
        )?;
    }
    let tab_menu = crate::dock::TAB_MENU;
    reg.register(ActionSpec::new("view.dock.hide", HidePanel).menu(menus::VIEW_TOOL_WINDOWS, 810).popup(tab_menu, 100))?;
    reg.register(ActionSpec::new("view.dock.move_left", MovePanelLeft).menu(menus::VIEW_TOOL_WINDOWS_MOVE, 100).popup(tab_menu, 200))?;
    reg.register(ActionSpec::new("view.dock.move_right", MovePanelRight).menu(menus::VIEW_TOOL_WINDOWS_MOVE, 110).popup(tab_menu, 210))?;
    reg.register(ActionSpec::new("view.dock.move_bottom", MovePanelBottom).menu(menus::VIEW_TOOL_WINDOWS_MOVE, 120).popup(tab_menu, 220))?;
    reg.register(ActionSpec::new("view.dock.move_top", MovePanelTop).menu(menus::VIEW_TOOL_WINDOWS_MOVE, 130).popup(tab_menu, 230))?;
    reg.register(
        ActionSpec::new("view.dock.zoom", ToggleZoomPanel)
            .menu(menus::VIEW_TOOL_WINDOWS, 820)
            .popup(tab_menu, 300)
            .checked(|cx| crate::dock::snapshot(cx).zoomed()),
    )?;
    reg.register(ActionSpec::new("view.reset_layout", ResetLayout).menu(menus::VIEW_TOOL_WINDOWS, 900))?;
    reg.register(
        ActionSpec::new("view.lock_layout", ToggleLayoutLock)
            .menu(menus::VIEW_TOOL_WINDOWS, 910)
            .checked(|cx| crate::dock::snapshot(cx).locked()),
    )?;
    Ok(())
}

/// 도구 창 전환 명령을 앱 고유 ID로 등록한다. 메뉴는 보기 > 도구 창, 체크 표시는 현재 보임 여부.
///
/// ```ignore
/// register_tool_window_toggle(&mut reg, "view.toggle_explorer", ToolSide::Left, Some("alt-1"), 100)?;
/// ```
pub fn register_tool_window_toggle(
    reg: &mut ActionRegistry,
    id: &'static str,
    side: ToolSide,
    key: Option<&str>,
    order: u32,
) -> Result<(), RegistryError> {
    let spec = match side {
        ToolSide::Left => ActionSpec::new(id, ToggleLeftToolWindow),
        ToolSide::Right => ActionSpec::new(id, ToggleRightToolWindow),
        ToolSide::Bottom => ActionSpec::new(id, ToggleBottomToolWindow),
    };
    let spec = spec
        .menu(menus::VIEW_TOOL_WINDOWS, order)
        .checked(move |cx| crate::dock::snapshot(cx).dock_open(side));
    let spec = match key {
        Some(k) => spec.key(k),
        None => spec,
    };
    reg.register(spec)
}

/// 도구 패널 하나를 여는 명령을 앱 고유 ID로 등록한다(예: `view.output`, `view.services`).
/// 누르면 그 패널이 **어느 도크에 있든** 보이고 골라진다. 이미 보이고 골라져 있으면 그 도크를 닫는다.
/// 체크 표시는 "보이고 골라짐"일 때. 메뉴는 보기 > 도구 창.
pub fn register_tool_panel(
    reg: &mut ActionRegistry,
    id: &'static str,
    tab: &'static str,
    key: Option<&str>,
    order: u32,
) -> Result<(), RegistryError> {
    let mut spec = ActionSpec::new(id, ToggleToolTab { tab: tab.to_string() })
    .menu(menus::VIEW_TOOL_WINDOWS, order)
    .checked(move |cx| crate::dock::is_shown(cx, tab));
    if let Some(key) = key {
        spec = spec.key(key);
    }
    reg.register(spec)
}
