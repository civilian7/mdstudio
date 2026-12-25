//! 편집·탐색 명령 묶음(원본 `LumiMD.EditActions`의 이동·도구 명령, `LumiMD.Shortcuts`의 그 키).
//! 글 규칙은 툴킷 독립 `md_studio_editing`, 여기서는 명령 등록·대화상자·편집기 적용만 한다.
//!
//! - [`nav`]: 줄로 이동·마지막 편집 자리·다음/이전 제목·코드에서 붙여넣기 (메뉴 `이동`, `편집`)
//! - [`tools`]: 제목 번호·자동 교정·문서 정보 (메뉴 `도구`)
//! - [`bookmarks`]: 북마크 1~9(설정/해제·다음/이전·번호로 이동·번호 지정·모두 지우기)와 거터 칸
//! - [`folding`]: 접기·펼치기·모두·제목 수준까지 (메뉴 `보기 > 접기`)
//! - [`status`]: 상태 표시줄 문서 정보(캐럿 줄:열·글자·단어·읽는 시간)
//!
//! 편집기마다 붙이는 것(북마크 거터·마지막 편집 기록)은 탭 영역을 지켜보다 처음 보는 편집기에 한 번 붙인다
//! (공용 파일 `tab.rs`를 건드리지 않으려고).

mod bookmarks;
pub(crate) mod complete;
mod folding;
mod nav;
mod picker;
pub(crate) mod status;
pub(crate) mod tools;

use std::collections::{HashMap, HashSet};

use gpui_kit::component::input::{EditorState, RopeExt as _};
use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;
use lumi_shell::{ActionRegistry, RegistryError};

use crate::area::AreaHandle;

/// `[editing]` 설정(원본 `LumiMD.Settings`의 같은 칸).
#[derive(serde::Serialize, serde::Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct EditingPrefs {
    /// 박스 트리 선 모양: `line`(괘선, 기본) | `ascii`(원본 `BoxTreeStyle`).
    pub box_tree_style: String,
    /// 박스 표 맞추기가 글꼴에 없거나 칸 폭이 안 맞는 기호(✓ ▾ 🚫 …)를 같은 뜻의 칸 폭 맞는 글자로 바꾸지 않는다(기본 거짓 = 바꾼다).
    pub box_keep_symbols: bool,
}

/// 메뉴 `이동`(편집 200 과 서식 300 사이).
/// 「검색」 메뉴(찾기·바꾸기 + 예전 이동 메뉴, 2026-11-12 병합). 경로는 예전 이름 `go` 그대로다.
pub(crate) const GO_MENU: &str = "go";
/// 메뉴 `도구`(서식 300 과 보기 500 사이). 다른 기능도 이 메뉴에 항목을 둘 수 있다(`.menu("tools", 순서)`).
pub(crate) const TOOLS_MENU: &str = "tools";

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.add_menu(GO_MENU, 250)?;
    match reg.add_menu(TOOLS_MENU, 450) {
        Ok(()) | Err(RegistryError::DuplicateMenu(_)) => {}
        Err(e) => return Err(e),
    }
    nav::register(reg)?;
    bookmarks::register(reg)?;
    tools::register(reg)?;
    folding::register(reg)?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    nav::register_handlers(cx);
    bookmarks::register_handlers(cx);
    tools::register_handlers(cx);
    folding::register_handlers(cx);
    // 탭 영역이 생기면(전역 손잡이) 지켜본다: 처음 보는 편집기에 북마크 거터·마지막 편집 기록을 붙인다
    cx.observe_global::<AreaHandle>(|cx| {
        if let Some(area) = AreaHandle::get(cx) {
            attach_active(&area, cx);
            cx.observe(&area, |area, cx| attach_active(&area, cx)).detach();
        }
    })
    .detach();
}

/// 편집기마다 붙인 것.
#[derive(Default)]
struct Attached {
    seen: HashSet<EntityId>,
    /// 편집기별 마지막 편집 자리(바이트 오프셋, 편집 직후 캐럿).
    last_edit: HashMap<EntityId, usize>,
    /// 편집기별 구독(글 바뀜 + 해제) — 편집기가 사라지면 함께 지운다(예전에는 탭을 닫아도 계속 쌓였다).
    subs: HashMap<EntityId, [Subscription; 2]>,
}
impl Global for Attached {}

/// 그 줄의 북마크를 켜거나 끈다(거터 문맥 메뉴, src/editor_region_menu.rs).
pub(crate) fn toggle_bookmark_at_line(editor: &Entity<EditorState>, line: usize, window: &mut Window, cx: &mut App) {
    bookmarks::toggle_and_report(editor, line, window, cx);
}

/// 편집기를 만들 때 북마크 거터를 미리 켠다 — 탭이 처음 보일 때(`attach_active`) 켜면 거터 너비(북마크 칸)가 그때 바뀐다.
pub(crate) fn prepare_gutter(editor: &Entity<EditorState>, cx: &mut App) {
    // 거터는 좁게(2026-11-12 사용자 「기본 너비가 너무 넓음」): 줄 번호 자리를 두 자리부터, 접기 칸·여백도 좁은 쪽으로
    editor.update(cx, |s, cx| s.set_compact_gutter(true, cx));
    bookmarks::attach(editor, cx);
}

fn attach_active(area: &Entity<crate::area::DocArea>, cx: &mut App) {
    let tab = area.read(cx).active_tab();
    let Some(tab) = tab else { return };
    let editor = tab.read(cx).editor().clone();
    let id = editor.entity_id();
    if cx.default_global::<Attached>().seen.contains(&id) {
        return;
    }
    let sub = cx.subscribe(&editor, |editor, ev: &gpui_kit::component::input::InputEvent, cx| {
        if matches!(ev, gpui_kit::component::input::InputEvent::Change) {
            let at = editor.read(cx).cursor();
            let first = cx.default_global::<Attached>().last_edit.insert(editor.entity_id(), at).is_none();
            // 처음 고친 때: 「마지막 편집 위치로」가 켜지도록 탭 영역을 다시 그려 메뉴 사본을 새로 뜬다
            if first {
                cx.defer(|cx| {
                    if let Some(area) = AreaHandle::get(cx) {
                        area.update(cx, |_, cx| cx.notify());
                    }
                });
            }
        }
    });
    let gone = cx.observe_release(&editor, move |_, cx| {
        let a = cx.default_global::<Attached>();
        a.seen.remove(&id);
        a.last_edit.remove(&id);
        a.subs.remove(&id);
    });
    let a = cx.default_global::<Attached>();
    a.seen.insert(id);
    a.subs.insert(id, [sub, gone]);
    bookmarks::attach(&editor, cx);
    complete::attach(&editor, cx);
}

/// 그 편집기에서 고친 적이 있는가(메뉴 켜짐 판정 — `menu_ctx`).
pub(crate) fn has_last_edit(editor: &Entity<EditorState>, cx: &App) -> bool {
    last_edit_of(editor, cx).is_some()
}

/// 그 편집기의 마지막 편집 자리.
fn last_edit_of(editor: &Entity<EditorState>, cx: &App) -> Option<usize> {
    cx.try_global::<Attached>().and_then(|a| a.last_edit.get(&editor.entity_id()).copied())
}

/// 지금 탭의 소스 편집기.
pub(crate) fn active_editor(cx: &App) -> Option<Entity<EditorState>> {
    let area = AreaHandle::get(cx)?;
    let tab = area.read(cx).active_tab()?;
    Some(tab.read(cx).editor().clone())
}

/// 지금 편집기로 일을 시킨다(창 문맥에서, 액션 처리가 끝난 뒤).
fn with_editor(cx: &mut App, f: impl FnOnce(Entity<EditorState>, &mut Window, &mut App) + 'static) {
    let Some(editor) = active_editor(cx) else { return };
    crate::with_window(cx, move |window, cx| f(editor, window, cx));
}

/// 지금 탭이 있는가(메뉴 켜기 판정용) — 탭 영역이 그릴 때 떠 두는 사본을 읽는다(`crate::area::has_docs`).
fn has_doc(cx: &App) -> bool {
    crate::area::has_docs(cx)
}

/// 캐럿 줄(0부터).
fn caret_line(editor: &Entity<EditorState>, cx: &App) -> usize {
    let s = editor.read(cx);
    s.text().offset_to_point(s.cursor()).row
}

/// 상태 알림(원본 `ShowStatus`: 성공·정보).
#[derive(Clone, Copy)]
enum Kind {
    Info,
    Success,
}

fn notify(kind: Kind, message: String, window: &mut Window, cx: &mut App) {
    let n = match kind {
        Kind::Info => Notification::info(message),
        Kind::Success => Notification::success(message),
    };
    window.push_notification(n, cx);
}

/// 편집기 글과 줄들(줄바꿈 없이).
fn text_and_lines(editor: &Entity<EditorState>, cx: &App) -> (String, Vec<String>) {
    let text = editor.read(cx).text().to_string();
    let lines = md_studio_editing::edits::line_spans(&text).into_iter().map(|(r, _)| text[r].to_string()).collect();
    (text, lines)
}
