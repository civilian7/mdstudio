//! 탭마다의 상태(설정 파일에 남기지 않는다): **읽기 전용**·미리보기만. 그리고 읽기 전용 문서를 지키는 가드.
//!
//! 문서를 고치는 명령은 [`guarded_edits`](편집기에 넣기 직전) 또는 [`refuse_read_only`](명령 머리)를 거친다.
//! 예전에는 `cmd_gaps.rs` 에 있었다 — 2026-11-11 구조 정리로 뺐다(읽기 전용을 찾으러 「명령 공백」 파일을 열어야 했다).

use std::collections::HashSet;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::EditorState;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;
use lumi_i18n::t;

use crate::area::AreaHandle;
use crate::tab::MdTab;

/// 탭마다의 상태(설정 파일에 남기지 않는다): 읽기 전용·미리보기만.
#[derive(Default)]
pub(crate) struct TabFlags {
    pub(crate) read_only: HashSet<EntityId>,
    pub(crate) preview_only: HashSet<EntityId>,
}

impl Global for TabFlags {}

pub(crate) fn flags(cx: &mut App) -> &mut TabFlags {
    if cx.try_global::<TabFlags>().is_none() {
        cx.set_global(TabFlags::default());
    }
    cx.global_mut::<TabFlags>()
}

/// 탭이 닫혔다 — 그 탭의 상태를 지운다(`MdTab` 이 사라질 때 부른다).
pub(crate) fn forget(tab: EntityId, cx: &mut App) {
    if cx.try_global::<TabFlags>().is_some() {
        let f = cx.global_mut::<TabFlags>();
        f.read_only.remove(&tab);
        f.preview_only.remove(&tab);
    }
}

/// 그 탭을 읽기 전용으로 켰는가(보기 > 편집기 표시 > 읽기 전용). 고치는 명령이 이것을 보고 물러난다(원본 DocTab ReadOnly, 6차 B).
pub(crate) fn is_read_only(tab: &Entity<MdTab>, cx: &App) -> bool {
    tab_read_only(tab.entity_id(), cx)
}

/// 그 탭(ID)이 읽기 전용인가 — 탭 엔터티를 읽지 않아 메뉴 판정(`menu_ctx`)에서 쓴다.
pub(crate) fn tab_read_only(tab: EntityId, cx: &App) -> bool {
    cx.try_global::<TabFlags>().is_some_and(|f| f.read_only.contains(&tab))
}

/// 문서 편집기에 편집을 넣는다 — **읽기 전용이면 넣지 않는다**. 편집기의 `set_readonly` 는 사람의 입력만 막고 코드의
/// `apply_edits` 는 그대로 받는다. 단축키는 메뉴의 켜짐 판정을 거치지 않고 처리기로 오므로(2026-11-11 검토), 명령마다 검사를
/// 빠뜨리면 읽기 전용 문서가 고쳐진다. 문서를 고치는 명령은 `apply_edits` 대신 이것을 부른다.
pub(crate) fn guarded_edits(e: &mut EditorState, edits: Vec<(std::ops::Range<usize>, String)>, window: &mut Window, cx: &mut Context<EditorState>) {
    if !e.is_editable() {
        return;
    }
    e.apply_edits(edits, window, cx);
}

/// 지금 탭이 읽기 전용이면 알리고 참(고치는 명령은 물러난다). 편집기 `set_readonly` 는 사람의 입력만 막고
/// 코드의 `apply_edits` 는 막지 않아서 명령 쪽에서 본다.
pub(crate) fn refuse_read_only(window: &mut Window, cx: &mut App) -> bool {
    let Some(tab) = AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab()) else { return false };
    if !is_read_only(&tab, cx) {
        return false;
    }
    window.push_notification(Notification::warning(t!("doc.read_only_refused")), cx);
    true
}

