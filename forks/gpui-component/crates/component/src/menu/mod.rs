// lumiStudio: 수정함 (2026-10-15) — 메뉴 모양(접근 키 밑줄·키캡·아이콘 열·행 높이 28px), lumi_menu.rs 참고; (2026-10-28) 툴팁 있는 항목 lumi_menu_tip.rs
use gpui::App;

mod app_menu_bar;
mod context_menu;
mod dropdown_menu;
pub mod lumi_menu;
pub mod lumi_menu_tip;
mod menu_item;
mod popup_menu;

pub use app_menu_bar::AppMenuBar;
pub use context_menu::{ContextMenu, ContextMenuExt, ContextMenuState};
pub use dropdown_menu::DropdownMenu;
pub use popup_menu::{PopupMenu, PopupMenuItem};

pub(crate) fn init(cx: &mut App) {
    app_menu_bar::init(cx);
    popup_menu::init(cx);
}
