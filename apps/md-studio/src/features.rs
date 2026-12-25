//! 기능 등록 한 곳. 기능을 더하면 여기 세 군데(`register`·`register_handlers`·`catalogs`)에 한 줄씩만 더한다.
//! 기능마다 자기 모듈 파일과 문구 파일(`resources/i18n/{ko,en}/<기능>.ftl`)을 갖는다 — 공용 파일(main.rs·area.rs·tab.rs)을 덜 건드리려고.

use gpui_kit::App;
use lumi_shell::{ActionRegistry, RegistryError};

/// 명령 등록(메뉴·단축키·도구 모음).
pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    crate::editing::register(reg)?;
    crate::outline_menu::register(reg)?;
    crate::tab_menu::register(reg)?;
    crate::find_panel::register(reg)?;
    crate::templates_ui::register(reg)?;
    crate::compose_cmd::register(reg)?;
    crate::ext::register(reg)?;
    crate::insert::register(reg)?;
    crate::export::register(reg)?;
    crate::structure::register(reg)?;
    crate::editor_split::register(reg)?;
    crate::box_draw::register(reg)?;
    crate::manage::register(reg)?;
    crate::hwp_import::register(reg)?;
    crate::external_tools::register(reg)?;
    crate::programs::register(reg)?;
    crate::file_assoc::register(reg)?;
    crate::area::groups::register(reg)?;
    crate::nav_links::register(reg)?;
    crate::context_bar::register(reg)?;
    crate::cmd_gaps::register(reg)?;
    crate::bundle_save::register(reg)?;
    crate::live_preview::register(reg)?;
    crate::hangul_fix::register(reg)?;
    crate::doc_window::register_move(reg)?;
    crate::tab_menu::register_window_docs(reg)?;
    // 문맥 메뉴 자리(이미 등록한 명령만 놓는다 — 맨 뒤)
    crate::editor_menu::register(reg)?;
    Ok(())
}

/// 명령 처리기 등록.
pub(crate) fn register_handlers(cx: &mut App) {
    crate::editing::register_handlers(cx);
    crate::outline_menu::register_handlers(cx);
    crate::tab_menu::register_handlers(cx);
    crate::find_panel::register_handlers(cx);
    crate::templates_ui::register_handlers(cx);
    crate::compose_cmd::register_handlers(cx);
    crate::ext::register_handlers(cx);
    crate::insert::register_handlers(cx);
    crate::export::register_handlers(cx);
    crate::structure::register_handlers(cx);
    crate::editor_split::register_handlers(cx);
    crate::box_draw::register_handlers(cx);
    crate::bookmark_store::register_handlers(cx);
    crate::manage::register_handlers(cx);
    crate::hwp_import::register_handlers(cx);
    crate::external_tools::register_handlers(cx);
    crate::programs::register_handlers(cx);
    crate::file_assoc::register_handlers(cx);
    crate::area::groups::register_handlers(cx);
    crate::nav_links::register_handlers(cx);
    crate::context_bar::register_handlers(cx);
    crate::cmd_gaps::register_handlers(cx);
    crate::bundle_save::register_handlers(cx);
    crate::preview::register_handlers(cx);
    crate::live_preview::register_handlers(cx);
    crate::hangul_fix::register_handlers(cx);
    crate::doc_window::register_move_handlers(cx);
    crate::editor_region_menu::register_handlers(cx);
    crate::editor_spot_menu::register_handlers(cx);
    crate::manage::editor_prefs::watch_theme(cx);
}
