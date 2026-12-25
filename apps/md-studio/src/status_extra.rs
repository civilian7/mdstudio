//! 상태 표시줄에 덧붙는 글: 캐럿 자리의 **제목 경로**(`파일명 > 제목 > 제목`).
//!
//! 예전에는 `cmd_gaps.rs`(「Delphi 와의 명령 공백」 묶음)에 섞여 있었다 — 2026-11-11 구조 정리로 뺐다.
//! 블레임(그 줄을 마지막으로 고친 커밋)은 2026-11-13 Git 기능과 함께 없앴다(사용자 결정).

use gpui_kit::component::input::EditorState;
use gpui_kit::*;

use crate::cmd_gaps::display;

thread_local! {
    /// 제목 목록 캐시: (편집기, 글 판, 제목들). 상태 표시줄은 캐럿·스크롤 알림마다 다시 그려지므로 글 전체를 매번 훑지 않는다.
    static HEADINGS: std::cell::RefCell<Option<(EntityId, u64, Vec<md_studio_document::scan::Heading>)>> = const { std::cell::RefCell::new(None) };
}

thread_local! {
    /// 큰 글의 제목을 배경에서 다시 읽는 중.
    static HEADINGS_JOB: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// 이 크기 이상인 글은 제목을 쉼 뒤 배경에서 다시 읽는다(그 사이는 이전 목록 — 같은 편집기면 — 으로 경로를 보인다).
const HEADINGS_SYNC_BYTES: usize = 256 * 1024;
/// 이 크기 이상인 글은 제목 경로를 만들지 않는다 — 제목 90만 개가 든 100 MB 문서에서 제목 목록이 90 MB 를 쥐고, 입력 때마다 배경에서
/// 글 전체(100 MB)를 다시 펴서 훑는다(2026-11-18). 상태 표시줄 제목 경로만 빠지고 다른 기능은 그대로다.
const HEADINGS_MAX_BYTES: usize = 32 << 20;
/// 큰 글에서 제목을 다시 읽기 전 쉼.
const HEADINGS_DELAY: std::time::Duration = std::time::Duration::from_millis(300);

/// 큰 글의 제목을 쉼 뒤 배경에서 다시 읽는다(한 번에 하나 — 끝났을 때 글이 또 바뀌었으면 다음 그리기가 다시 부른다).
fn schedule_headings(editor: &Entity<EditorState>, cx: &mut App) {
    if HEADINGS_JOB.with(|j| j.replace(true)) {
        return;
    }
    let weak = editor.downgrade();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(HEADINGS_DELAY).await;
        // 쉼이 끝난 때의 글(Rope 복제 — 복사 없음)을 배경에서 글로 펴서 훑는다
        let snap = cx.update(|cx| weak.upgrade().map(|e| (e.entity_id(), e.read(cx).text_revision(), e.read(cx).text().clone())));
        if let Some((id, rev, rope)) = snap {
            let list = cx.background_spawn(async move { md_studio_document::scan::headings(&rope.to_string()) }).await;
            HEADINGS.with(|c| *c.borrow_mut() = Some((id, rev, list)));
        }
        HEADINGS_JOB.with(|j| j.set(false));
        cx.update(|cx| cx.refresh_windows());
    })
    .detach();
}

/// `line`(0부터) 줄이 속한 제목 경로(`장 › 절`). 글이 바뀐 때만 제목을 다시 읽는다(큰 글은 쉼 뒤 배경에서).
fn heading_path_cached(editor: &Entity<EditorState>, line: usize, cx: &mut App) -> Vec<(String, usize)> {
    if editor.read(cx).text().len() >= HEADINGS_MAX_BYTES {
        HEADINGS.with(|c| *c.borrow_mut() = None);
        return Vec::new();
    }
    let rev = editor.read(cx).text_revision();
    let fresh = HEADINGS.with(|c| c.borrow().as_ref().is_some_and(|(id, r, _)| *id == editor.entity_id() && *r == rev));
    if !fresh {
        if editor.read(cx).text().len() < HEADINGS_SYNC_BYTES {
            let list = md_studio_document::scan::headings(&editor.read(cx).text().to_string());
            HEADINGS.with(|c| *c.borrow_mut() = Some((editor.entity_id(), rev, list)));
        } else {
            schedule_headings(editor, cx);
        }
    }
    HEADINGS.with(|c| {
        let c = c.borrow();
        // 다른 편집기의 목록이면(큰 글을 처음 연 때) 다 읽을 때까지 경로를 보이지 않는다
        let Some(list) = c.as_ref().filter(|(id, _, _)| *id == editor.entity_id()).map(|(_, _, l)| l) else { return Vec::new() };
        let mut stack: Vec<(usize, &str, usize)> = Vec::new();
        for h in list.iter() {
            if h.line > line {
                break;
            }
            while stack.last().is_some_and(|(lv, _, _)| *lv >= h.level) {
                stack.pop();
            }
            stack.push((h.level, h.title.as_str(), h.line));
        }
        stack.into_iter().map(|(_, t, l)| (t.to_string(), l)).collect()
    })
}

/// 상태 표시줄 왼쪽에 이어 붙일 제목 경로(제목, 줄 0부터). `line`은 0부터. 보기 > 편집기 표시 > 제목 경로가 꺼져 있으면 빈 목록.
pub(crate) fn heading_path(editor: &Entity<EditorState>, line: usize, cx: &mut App) -> Vec<(String, usize)> {
    if display(cx).heading_path { heading_path_cached(editor, line, cx) } else { Vec::new() }
}
