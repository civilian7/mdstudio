//! 탭 문맥 메뉴·여러 탭 닫기·모두 저장·고정·최근 파일 메뉴(원본 `LumiMD.DocWindow`·`SavableTab`·셸 MRU).
//!
//! - 탭 오른쪽 누르기 = 그 탭을 고른 뒤 메뉴(셸 `DocTabBar` 규칙): 닫기·다른 탭 닫기·오른쪽 탭 닫기·저장한 탭 닫기·모두 닫기 |
//!   고정 | 경로 복사·파일 탐색기에서 보기.
//! - 고정 탭은 여러 탭 닫기에서 빠진다. 수정한 탭은 바로 닫지 않고 저장 확인을 거친다.
//! - 최근 파일: 파일 > 최근 파일 ▸ 10칸(없으면 빠짐) + 목록 지우기. 열지 못한 파일은 목록에서 뺀다.

use std::path::PathBuf;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::*;
use lumi_shell::actions::menus;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_files::recent;
use serde::Deserialize;

use crate::area::{AreaHandle, CloseWhich, DocArea};
use crate::prefs::Prefs;

const POPUP: &str = "md_tabs";
const RECENT_MENU: &str = "file/recent";

gpui_kit::actions!(
    md_tabs,
    [
        CloseOtherTabs,
        CloseTabsToRight,
        CloseSavedTabs,
        CloseAllTabs,
        SaveAllDocuments,
        TogglePinTab,
        CopyTabPath,
        RevealTabFile,
        ClearRecentFiles,
    ]
);

/// 최근 파일 열기(목록 순번).
#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = md_tabs, no_json)]
pub struct OpenRecentFile {
    pub index: usize,
}

/// 창 메뉴 끝 열린 문서로 가기(원본 `MakeActivateTabProc`, 탭 차례).
#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = md_tabs, no_json)]
pub struct ActivateDocument {
    pub index: usize,
}

/// 창 메뉴 열린 문서 칸 이름: `1  이름`(열 번째는 0, 원본 `'&%d %s'`).
fn window_doc_label(index: usize, title: &str) -> String {
    format!("{}  {title}", (index + 1) % 10)
}

/// 창 메뉴 끝 열린 문서 칸(창 메뉴가 생긴 뒤 — `features::register` 끝에서 부른다).
pub(crate) fn register_window_docs(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    use crate::area::docs_state;
    // 창 메뉴 끝: 열린 문서 목록(원본 `UpdateWindowMenu` — 처음 열 개, 지금 문서에 체크)
    for index in 0..crate::area::WINDOW_DOC_SLOTS {
        reg.register(
            ActionSpec::new(format!("window.doc_{index}"), ActivateDocument { index })
                .menu(crate::area::groups::WINDOW_MENU, 900 + index as u32)
                .dynamic_label(move |cx| docs_state(cx).titles.get(index).map(|t| window_doc_label(index, t)))
                .checked(move |cx| {
                    let s = docs_state(cx);
                    s.selected == index && index < s.count && !s.home_active
                })
                .hidden_in_palette(),
        )?;
    }
    Ok(())
}

/// 탭 줄 문맥 메뉴를 채운다.
pub(crate) fn fill(menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    lumi_shell::fill_popup_menu_in(menu, POPUP, window, cx)
}

fn active_path(cx: &App) -> Option<PathBuf> {
    AreaHandle::get(cx)?.read(cx).active_tab()?.read(cx).path().map(PathBuf::from)
}

fn with_area(cx: &mut App, f: impl FnOnce(&mut DocArea, &mut Window, &mut Context<DocArea>) + 'static) {
    let Some(area) = AreaHandle::get(cx) else { return };
    crate::with_window(cx, move |window, cx| area.update(cx, |a, cx| f(a, window, cx)));
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    // 판정은 전역 사본만 읽는다(탭 영역을 갱신하는 도중에 메뉴를 만들면 영역을 읽다 패닉 — UI 시험 reentry)
    use crate::area::docs_state;
    // 홈 탭이 앞이면 고정할 문서가 없다
    let has_doc = |cx: &App| crate::area::has_docs(cx);
    // 여러 탭 닫기는 닫을 탭(고정 탭 빼고)이 있을 때만(area/menu_state.rs `closable`)
    let many = |cx: &App| docs_state(cx).closable[0];
    let has_right = |cx: &App| docs_state(cx).closable[1];
    let has_saved = |cx: &App| docs_state(cx).closable[2];
    let has_unpinned = |cx: &App| docs_state(cx).closable[3];
    let has_path = |cx: &App| docs_state(cx).active_path;
    // 문서 탭의 「닫기」는 이미 있는 명령(file.close)을 메뉴에 함께 둔다
    reg.place_popup("file.close", POPUP, 100)?;
    reg.register(ActionSpec::new("tabs.close_others", CloseOtherTabs).popup(POPUP, 110).enabled_when(many))?;
    reg.register(ActionSpec::new("tabs.close_right", CloseTabsToRight).popup(POPUP, 120).enabled_when(has_right))?;
    reg.register(ActionSpec::new("tabs.close_saved", CloseSavedTabs).popup(POPUP, 130).enabled_when(has_saved))?;
    reg.register(ActionSpec::new("tabs.close_all", CloseAllTabs).key("secondary-shift-w").menu(menus::FILE, 410).popup(POPUP, 140).enabled_when(has_unpinned))?;
    reg.register(
        ActionSpec::new("tabs.pin", TogglePinTab)
            .icon(Lucide::Pin)
            .popup(POPUP, 200)
            .enabled_when(has_doc)
            .checked(|cx| docs_state(cx).active_pinned),
    )?;
    reg.register(ActionSpec::new("tabs.copy_path", CopyTabPath).popup(POPUP, 300).enabled_when(has_path))?;
    reg.register(ActionSpec::new("tabs.reveal", RevealTabFile).popup(POPUP, 310).enabled_when(has_path))?;
    reg.register(
        ActionSpec::new("file.save_all", SaveAllDocuments)
            .icon(Lucide::SaveAll)
            // 키 없음(원본 `mdcSaveAll`도 키 없음): Ctrl+Alt+S 는 셸 `app.settings`(설정...)와 겹쳐 설정 키가 죽었다(UI 시험 keymap)
            .menu(menus::FILE, 320)
            .enabled_when(|cx| docs_state(cx).any_dirty),
    )?;
    reg.add_menu(RECENT_MENU, 220)?;
    for index in 0..recent::MENU_RECENT {
        reg.register(
            ActionSpec::new(format!("file.recent_{index}"), OpenRecentFile { index })
                .menu(RECENT_MENU, 100 + index as u32)
                .dynamic_label(move |cx| {
                    let p = lumi_shell::app_prefs::<Prefs>(cx)?;
                    p.files.recent.get(index).filter(|_| index < crate::media_prefs::recent_max(cx)).map(|path| recent::menu_label(index, path))
                })
                .hidden_in_palette(),
        )?;
    }
    reg.register(
        ActionSpec::new("file.clear_recent", ClearRecentFiles)
            .menu(RECENT_MENU, 200)
            .enabled_when(|cx| lumi_shell::app_prefs::<Prefs>(cx).is_some_and(|p| !p.files.recent.is_empty())),
    )?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &CloseOtherTabs, cx| with_area(cx, |a, w, cx| a.close_many(CloseWhich::Others, w, cx)));
    cx.on_action(|_: &CloseTabsToRight, cx| with_area(cx, |a, w, cx| a.close_many(CloseWhich::Right, w, cx)));
    cx.on_action(|_: &CloseSavedTabs, cx| with_area(cx, |a, w, cx| a.close_many(CloseWhich::Saved, w, cx)));
    cx.on_action(|_: &CloseAllTabs, cx| with_area(cx, |a, w, cx| a.close_many(CloseWhich::All, w, cx)));
    cx.on_action(|_: &SaveAllDocuments, cx| with_area(cx, |a, w, cx| a.save_all(w, cx)));
    cx.on_action(|_: &TogglePinTab, cx| {
        // 체크는 탭 영역이 다시 그릴 때 사본이 바뀌어 메뉴가 다시 만들어진다(바로 부르면 바꾸기 전 상태로 만들었다)
        with_area(cx, |a, _, cx| a.toggle_pin(cx));
    });
    cx.on_action(|_: &CopyTabPath, cx| {
        if let Some(p) = active_path(cx) {
            cx.write_to_clipboard(ClipboardItem::new_string(p.display().to_string()));
        }
    });
    cx.on_action(|_: &RevealTabFile, cx| {
        if let Some(p) = active_path(cx) {
            cx.reveal_path(&p);
        }
    });
    cx.on_action(|a: &ActivateDocument, cx| {
        let ix = a.index;
        with_area(cx, move |a, w, cx| {
            if ix < a.tabs().len() {
                a.select(ix, w, cx);
            }
        });
    });
    cx.on_action(|a: &OpenRecentFile, cx| {
        let Some(path) = lumi_shell::app_prefs::<Prefs>(cx).and_then(|p| p.files.recent.get(a.index).cloned()) else { return };
        let path = PathBuf::from(path);
        if !md_studio_files::bundle::doc_exists(&path) {
            // 없어진 파일은 목록에서 뺀다
            let s = path.display().to_string();
            lumi_shell::update_app_prefs::<Prefs>(cx, move |p| recent::remove(&mut p.files.recent, &s));
            lumi_shell::refresh_menus(cx);
            crate::with_window(cx, move |window, cx| {
                use gpui_kit::component::WindowExt as _;
                window.push_notification(
                    gpui_kit::component::notification::Notification::warning(lumi_i18n::t!("files.recent.missing", path = path.display().to_string())),
                    cx,
                );
            });
            return;
        }
        with_area(cx, move |a, w, cx| a.open_paths(vec![path], w, cx));
    });
    cx.on_action(|_: &ClearRecentFiles, cx| {
        lumi_shell::update_app_prefs::<Prefs>(cx, |p| p.files.recent.clear());
        lumi_shell::refresh_menus(cx);
    });
}
