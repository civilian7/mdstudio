//! 묶음 E(설정·도움말·AI·스크립트·MCP·업데이트) 등록 한 곳. `features.rs` 가 여기 세 함수를 한 줄씩 부른다.
//! 하위 모듈의 파일은 `src/ext/` 에 있다(2026-11-11 — 예전에는 `#[path]` 로 `src/` 바로 아래의 파일을 붙여, 파일 자리와 모듈
//! 경로가 달랐다: `src/ai_chat.rs` 가 `crate::ext::ai_chat`).

pub(crate) mod ai_agent;
pub(crate) mod ai_review;
pub(crate) mod ai_chat;
pub(crate) mod ai_providers;
pub(crate) mod ai_ui;
pub(crate) mod data_pack;
pub(crate) mod data_pack_new;
pub(crate) mod ext_menus;
pub(crate) mod ext_prefs;
pub(crate) mod findings_panel;
pub(crate) mod help;
pub(crate) mod keymap_file;
pub(crate) mod mcp_tools_app;
pub(crate) mod mcp_tools_more;
pub(crate) mod mcp_ui;
pub(crate) mod scripts_author;
pub(crate) mod messages_panel;
pub(crate) mod plugin_assist;
pub(crate) mod plugin_bench;
pub(crate) mod plugin_header;
pub(crate) mod plugin_new;
pub(crate) mod plugin_manager;
pub(crate) mod plugin_package;
pub(crate) mod plugin_samples;
pub(crate) mod scripts_host;
pub(crate) mod scripts_slots;
pub(crate) mod scripts_ui;
pub(crate) mod secrets;
pub(crate) mod settings_ui;
// 설명서 「따라하기」 연습 파일(docs/100)
pub(crate) mod tutorials;
// 도움말 > 업데이트 확인(패키지 밖 실행만 — 스토어 판은 스토어가 업데이트한다, docs/93 M11, `package::updater_enabled`)
pub(crate) mod update_ui;

use gpui_kit::App;
use lumi_shell::{ActionRegistry, RegistryError};

/// 플러그인(JS 확장) 기능 켜짐. 2026-11-07 「패널이 난해함」으로 막았다가 2026-11-11 재설계(플러그인 관리자)와 함께 다시 켰다.
/// 끄면 진입점(메뉴·팔레트·`/script`·MCP·이벤트)이 모두 닫힌다.
pub(crate) const SCRIPTS_ENABLED: bool = true;

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    ext_menus::ensure(reg)?;
    help::register(reg)?;
    keymap_file::register(reg)?;
    ai_ui::register(reg)?;
    ai_chat::register(reg)?;
    // 도구 > 스크립트 ▸ 하위 메뉴(칸·새로·AI)를 먼저 — 관리·중지가 그 안에 놓인다
    scripts_slots::register(reg)?;
    scripts_ui::register(reg)?;
    mcp_ui::register(reg)?;
    if crate::package::updater_enabled() {
        update_ui::register(reg)?;
    }
    // 플러그인 매니저의 활동 바 단추는 도구 창 탭이 내는 것 하나뿐이다(AI 채팅 아래 — 빠른 동작 쪽 단추는 겹쳐서 뺐다, 2026-11-11 사용자 결정)
    if !SCRIPTS_ENABLED {
        // 진입점 닫기(칸 명령은 `scripts_slots::live`가 늘 None 이라 팔레트에 안 나온다)
        for id in ["tools.scripts", "tools.script_stop"] {
            reg.hide_in_palette(id)?;
        }
    }
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    // 도구 > 설정...(`app.settings`)이 설정 파일 대신 설정 대화상자를 연다
    lumi_shell::set_settings_opener(cx, settings_ui::open);
    // 왼쪽 사이드바(활동 바)의 오른쪽 누르기 메뉴는 쓰지 않는다(2026-11-11 사용자 결정) — 단추 구성은 설정 「도구 모음·단추」 쪽에서
    lumi_shell::set_activity_context_menu(cx, false);
    // 편집기 도구 모음·활동 바 사용자 지정 = 설정 「도구 모음·단추」 쪽
    // 편집기 도구 모음 사용자 지정은 MDStudio 의 **별도 창**이다(`editor_toolbar_window`, 2026-11-13 사용자: 주 창 안의 대화상자는
    // 고치는 대상인 편집기 도구 모음을 가린다 — 공용 「도구 모음·버튼」 화면은 그대로 두고 여기서 따로 만든다). 명령과 편집기 도구
    // 모음 우클릭 `사용자 지정...` 이 그 창을 열고, 다른 줄(활동 바·상태 표시줄)은 공용 대화상자 그대로
    lumi_shell::buttons_page::set_opener(cx, |tab, window, cx| {
        if tab == lumi_shell::buttons_page::ButtonsTab::EditorToolbar {
            crate::editor_toolbar_window::open(cx);
        } else {
            lumi_shell::buttons_page::open_dialog(tab, window, cx);
        }
    });
    // 첫 실행 배치(2026-11-20 사용자 결정): 좌우 도구 창 폭은 창 폭에 맞추고(`layout_default`), AI 채팅 창은 열어 둔다. 저장된
    // 배치(`layout.json`)가 있으면 그것이 이기고, 「기본 배치로 되돌리기」는 그때 창 폭으로 다시 계산한다
    lumi_shell::set_layout_default_with(cx, layout_default);
    help::register_handlers(cx);
    keymap_file::register_handlers(cx);
    ai_ui::register_handlers(cx);
    ai_chat::register_handlers(cx);
    scripts_ui::register_handlers(cx);
    scripts_slots::register_handlers(cx);
    mcp_ui::register_handlers(cx);
    if crate::package::updater_enabled() {
        update_ui::register_handlers(cx);
    }
}

/// 왼쪽(탐색기·목차) 폭 = 창 폭의 17%, 이 범위 안.
const LEFT_SHARE: (f32, f32, f32) = (0.17, 200.0, 260.0);
/// 오른쪽(AI 채팅) 폭 = 창 폭의 25%, 이 범위 안(아래 한계 300 = 채팅 카드·입력란 도구 줄이 넉넉히 들어가는 폭).
const RIGHT_SHARE: (f32, f32, f32) = (0.25, 300.0, 420.0);

/// MDStudio 첫 실행 배치(창 내용 폭 `window_w`, 논리 픽셀): 셸 기본에서 좌우 폭을 창 폭 비율로(1280 → 218·320,
/// 1920 → 260·420 — 가운데 문서 영역이 창의 절반 넘게 남는다), 오른쪽 도크 보임·고른 탭 AI 채팅.
pub(crate) fn layout_default(window_w: f32) -> lumi_shell::LayoutPrefs {
    let share = |(r, lo, hi): (f32, f32, f32)| (window_w * r).round().clamp(lo, hi);
    let mut d = lumi_shell::LayoutPrefs::default();
    d.left.size = share(LEFT_SHARE);
    d.right.size = share(RIGHT_SHARE);
    d.right.visible = true;
    d.tabs.insert(lumi_shell::ToolSide::Right.key().into(), ai_chat::CHAT_TAB.into());
    d
}

/// 오른쪽 도크(AI 채팅). `main.rs` 의 `WorkbenchParts.right` 가 부른다.
pub(crate) fn right_panel(window: &mut gpui_kit::Window, cx: &mut App) -> Option<lumi_shell::ToolWindow> {
    use gpui_kit::AppContext as _;
    let chat = cx.new(|cx| ai_chat::ChatPanel::new(window, cx));
    // 플러그인 매니저(`plugin_manager.rs`): 오른쪽 도구 창 탭 — 다른 도크로 끌어 옮길 수 있다(2026-11-11 사용자 결정)
    let mut tabs = vec![lumi_shell::ToolTab::new(ai_chat::CHAT_TAB, "tool.ai_chat", chat).icon(gpui_kit::assets::IconName::Bot)];
    if SCRIPTS_ENABLED {
        let manager = cx.new(|cx| plugin_manager::PluginManager::new(window, cx));
        tabs.push(lumi_shell::ToolTab::new(plugin_manager::TAB, "tool.scripts", manager).icon(gpui_kit::assets::IconName::SquareTerminal));
    }
    Some(lumi_shell::ToolWindow::tabbed(tabs))
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    /// 묶음 E 명령이 셸 표준 명령 위에 겹침 없이 등록된다(메뉴·ID·키).
    #[test]
    fn registers_on_top_of_standard() {
        let mut reg = lumi_shell::ActionRegistry::new();
        lumi_shell::register_standard(&mut reg).unwrap();
        super::register(&mut reg).unwrap();
        for id in ["help.manual", "tools.scripts", "ai.edit.summarize", "view.toggle_ai_chat"] {
            assert!(reg.get(id).is_some(), "{id}");
        }
    }
}
