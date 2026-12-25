//! 소스 편집기·미리보기 문맥 메뉴(원본 `TfrmMain.BuildEditorPopup`·`BuildViewerPopup`, `LumiMD.MainForm.pas` 3747~3840줄).
//!
//! - 소스 편집기: [누른 자리 묶음들 — 선택·링크·그림·표·코드 블록(+JSON/XML 서식)·제목·목록·인용·문단·빈 줄·낱말·문제,
//!   src/editor_spot_menu.rs |] 실행 취소·다시 실행 | 잘라내기·복사 | 붙여넣기·코드 블록으로 붙여넣기 | 삭제(선택 시) | 모두 선택 |
//!   찾기 | 줄 복제·줄 지우기. 표 명령·선택한 텍스트를 새 문서로는 누른 자리 묶음으로 옮겼다(2026-11-12). 줄 ▸·선택 ▸ 하위 메뉴는
//!   없앴다(2026-11-13 — 줄 복제·지우기는 여기, 여러 캐럿 항목은 선택 묶음에 풀어 놓음).
//!   북마크는 거터 영역 메뉴(src/editor_region_menu.rs). 포크 편집기의 기본 메뉴(잘라내기·복사·붙여넣기만)는 이 메뉴가 대신한다.
//! - 미리보기: 복사·모두 선택 | 찾기·다음 찾기·이전 찾기 | 인쇄·내보내기(원본은 고치는 명령을 두지 않는다).
//!
//! - 탭 문맥 메뉴 끝: 문서 주소 복사(원본 `AddGroupTabMenu`, MainForm 8966~8990줄). 에이전트용 참조 복사는 문맥 메뉴에서 뺐다
//!   (2026-11-12 사용자: 용도를 알기 어렵다 — 바깥 MCP 에이전트를 쓸 때만 뜻이 있어 명령 팔레트에만 둔다).
//!
//! 명령은 모두 이미 있는 레지스트리 명령이다(새 실행 경로 없음) — 메뉴 자리만 더한다.

use gpui_kit::component::menu::PopupMenu;
use gpui_kit::*;
use lumi_shell::{ActionRegistry, RegistryError};

pub(crate) const EDITOR_POPUP: &str = "md_editor";
pub(crate) const PREVIEW_POPUP: &str = "md_preview";

/// 소스 편집기 문맥 메뉴(원본 `BuildEditorPopup` 차례). (명령 ID, 묶음 안 순서) — 백의 자리가 구분선 묶음.
const EDITOR_ITEMS: &[(&str, u32)] = &[
    ("edit.undo", 100),
    ("edit.redo", 110),
    ("edit.cut", 200),
    ("edit.copy", 210),
    ("edit.paste", 300),
    ("edit.paste_as_code", 310),
    ("edit.delete", 500),
    ("edit.select_all", 600),
    // 찾기 | 줄 복제·줄 지우기(2026-11-13, 어느 탭에서나 — 예전 줄 ▸ 하위 메뉴 대신)
    ("edit.find", 700),
    ("editor.line_duplicate", 800),
    ("editor.line_delete", 810),
];

/// 미리보기 문맥 메뉴(원본 `BuildViewerPopup`).
const PREVIEW_ITEMS: &[(&str, u32)] = &[
    ("edit.copy", 100),
    ("edit.select_all", 110),
    ("edit.find", 200),
    ("edit.find_next", 210),
    ("edit.find_previous", 220),
    ("file.export", 410),
];

/// 메뉴 자리를 더한다(명령 등록이 모두 끝난 뒤에 부른다 — 이미 있는 명령만 놓는다).
pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    // 본문 팝업은 지금 할 수 있는 일만 보인다(2026-11-07 사용자 결정): 표·선택이 필요한 항목은 흐리지 않고 감춘다.
    // 복사·잘라내기·붙여넣기·실행 취소·모두 선택은 자리가 늘 같게 흐림으로 둔다. 붙여넣기류는 클립보드에 내용이 있을 때만 켠다.
    for id in ["table.copy_tsv", "table.fit", "table.compact"] {
        reg.set_popup_visible_when(id, crate::menu_ctx::in_table)?;
    }
    for id in ["edit.delete", "edit.extract_note"] {
        reg.set_popup_visible_when(id, crate::menu_ctx::write_selection)?;
    }
    for id in ["edit.paste", "edit.paste_as_code"] {
        reg.set_popup_enabled_when(id, |cx| cx.read_from_clipboard().is_some())?;
    }
    // 미리보기 문맥 메뉴: 복사는 미리보기에서 고른 글이 있을 때만, 다음·이전 찾기는 찾은 곳이 있을 때만(본문 메뉴에는 영향 없다)
    reg.set_popup_enabled_when("edit.copy", |cx| !preview_menu(cx).open || preview_menu(cx).selection)?;
    for id in ["edit.find_next", "edit.find_previous"] {
        reg.set_popup_enabled_when(id, |cx| !preview_menu(cx).open || preview_menu(cx).matches)?;
    }
    // JSON/XML 서식 정리는 캐럿·선택이 그 글(코드 블록·.json/.xml 파일) 안일 때만 팝업 맨 위에 나온다
    reg.place_popup("edit.code_format", CODE_POPUP, 100)?;
    reg.place_popup("edit.code_minify", CODE_POPUP, 110)?;
    for &(id, order) in EDITOR_ITEMS {
        reg.place_popup(id, EDITOR_POPUP, order)?;
    }
    // 삽입 ▸ 는 본문 메뉴에 두지 않는다(2026-11-12 사용자) — 서식 메뉴가 한다.
    // 북마크는 거터 영역 메뉴가 맡는다(본문 메뉴는 본문 기능에만 집중, 2026-11-07 사용자 결정)
    for &(id, order) in PREVIEW_ITEMS {
        reg.place_popup(id, PREVIEW_POPUP, order)?;
    }
    // 탭 문맥 메뉴 끝 묶음(원본 `AddGroupTabMenu`: 문서 주소 복사)
    // 누른 자리 묶음(src/editor_spot_menu.rs — 표 명령·선택한 텍스트를 새 문서로도 여기에 놓인다)
    crate::editor_spot_menu::register(reg)?;
    // 거터·미니맵·스크롤바 영역 메뉴(src/editor_region_menu.rs)
    crate::editor_region_menu::register(reg)?;
    Ok(())
}

/// JSON/XML 서식 정리 묶음(해당할 때만 본문 팝업 맨 위에 붙는다).
const CODE_POPUP: &str = "md_editor/code";

/// 이 편집기의 캐럿·선택이 서식을 정리할 JSON/XML 글 안인가.
fn code_target_applies(pane: &Entity<gpui_kit::component::input::EditorState>, cx: &App) -> bool {
    let e = pane.read(cx);
    let (sel, caret) = (e.selected_range(), e.cursor());
    let path = crate::editor_ops::path(cx);
    let ext = path.as_deref().and_then(|p| p.extension()).and_then(|x| x.to_str()).map(str::to_string);
    crate::structure::code_target_exists(&e.value(), sel, caret, ext.as_deref())
}

/// 소스 편집기 문맥 메뉴를 채운다. `panes`(그 탭의 편집기 칸들) 중 하나의 거터·미니맵·스크롤바 위면 그 영역 메뉴,
/// 아니면(본체) 위 편집기 메뉴(src/editor_region_menu.rs).
/// 지금 열린 팝업이 미리보기 메뉴인가와 그 조건(메뉴를 채우기 직전에 적어 둔다 — 항목의 켜짐 조건이 읽는다).
#[derive(Clone, Copy, Default)]
struct PreviewMenu {
    open: bool,
    selection: bool,
    matches: bool,
}

impl Global for PreviewMenu {}

/// 시험: 미리보기 메뉴가 열린 것으로 보고 조건을 적는다.
#[cfg(test)]
pub(crate) fn set_preview_menu_for_test(selection: bool, matches: bool, cx: &mut App) {
    cx.set_global(PreviewMenu { open: true, selection, matches });
}

fn preview_menu(cx: &App) -> PreviewMenu {
    cx.try_global::<PreviewMenu>().copied().unwrap_or_default()
}

pub(crate) fn fill_editor(

    menu: PopupMenu,
    panes: &[Entity<gpui_kit::component::input::EditorState>],
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    cx.set_global(PreviewMenu::default());
    match crate::editor_region_menu::try_fill(menu, panes, window, cx) {
        Ok(menu) => {
            crate::editor_spot_menu::clear(cx);
            menu
        }
        Err(menu) => {
            // 오른쪽 누르기가 옮긴 캐럿·선택을 흐림 판정 사본에 바로(탭 영역이 다시 그리기 전일 수 있다) — 초점 칸 기준.
            // 글 영역의 오른쪽 누르기는 캐럿을 누른 자리로 옮기므로(고른 글 안이면 선택 유지) 캐럿·선택이 곧 누른 자리다
            let pane = panes.iter().find(|p| p.read(cx).focus_handle(cx).is_focused(window)).or(panes.first()).cloned();
            if let Some(pane) = &pane {
                crate::menu_ctx::sync_from_pane(pane, cx);
            }
            let applies = pane.as_ref().is_some_and(|p| code_target_applies(p, cx));
            let groups = match &pane {
                Some(p) => crate::editor_spot_menu::capture(p, window, cx),
                None => {
                    crate::editor_spot_menu::clear(cx);
                    Vec::new()
                }
            };
            // 누른 자리 묶음을 맨 위에(묶음 사이 구분선). JSON/XML 서식은 코드 블록 묶음 바로 뒤, 코드 블록이 아니면(.json 파일 …) 맨 끝
            let mut menu = menu;
            let mut code_done = false;
            // 누른 자리 묶음은 접근 키 없이 보인다(2026-11-13 재검토): 묶음마다 따로 정한 키가 한 메뉴에 이어 붙으면 서로, 그리고
            // 기본 묶음과 겹쳤다(선택·표·목록·제목 묶음의 글자들). 접근 키는 늘 같은 자리인 기본 묶음에만 둔다
            for g in groups {
                menu = lumi_shell::fill_popup_menu_plain_in(menu, g, window, cx);
                if g == crate::editor_spot_menu::CODE_BLOCK_POPUP && applies {
                    menu = lumi_shell::fill_popup_menu_plain_in(menu, CODE_POPUP, window, cx);
                    code_done = true;
                }
                menu = menu.separator();
            }
            if applies && !code_done {
                menu = lumi_shell::fill_popup_menu_plain_in(menu, CODE_POPUP, window, cx).separator();
            }
            lumi_shell::fill_popup_menu_in(menu, EDITOR_POPUP, window, cx)
        }
    }
}

/// 새 창 편집기(doc_window.rs): 거터·미니맵·스크롤바 영역 메뉴만 채운다. 본체는 빈 메뉴(띄우지 않음) — 편집기 자체 메뉴가
/// 그 칸에 일한다(앱 편집 명령은 주 창 탭 편집기에 일하므로 새 창 본체에는 놓지 않는다).
pub(crate) fn fill_regions_only(
    menu: PopupMenu,
    pane: &Entity<gpui_kit::component::input::EditorState>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    crate::editor_region_menu::try_fill(menu, std::slice::from_ref(pane), window, cx).unwrap_or_else(|empty| empty)
}

/// 미리보기 문맥 메뉴를 채운다.
pub(crate) fn fill_preview(menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    // 지금 탭 미리보기의 고른 글·찾은 곳을 적어 둔다(항목의 켜짐 조건이 읽는다)
    let (selection, matches) = crate::area::AreaHandle::get(cx)
        .and_then(|a| a.read(cx).active_tab())
        .map(|t| {
            let p = t.read(cx).preview_entity().read(cx);
            (p.has_selection(cx), p.find_has_matches())
        })
        .unwrap_or_default();
    cx.set_global(PreviewMenu { open: true, selection, matches });
    lumi_shell::fill_popup_menu_in(menu, PREVIEW_POPUP, window, cx)
}
