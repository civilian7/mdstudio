//! 지금 탭의 소스 편집기를 다루는 작은 도구(묶음 E 기능들이 같이 쓴다: AI 편집·스크립트·MCP).
//! 편집은 늘 한 번(`apply_edits`)이라 Ctrl+Z 한 번에 되돌린다. 위치는 편집기 글(LF)의 바이트.

use gpui_kit::component::input::EditorState;
use gpui_kit::*;

use crate::area::AreaHandle;

/// 지금 탭의 편집기.
pub(crate) fn active_editor(cx: &App) -> Option<Entity<EditorState>> {
    let area = AreaHandle::get(cx)?;
    let tab = area.read(cx).active_tab()?;
    Some(tab.read(cx).editor().clone())
}

/// 지금 문서 전체 글.
pub(crate) fn text(cx: &App) -> Option<String> {
    active_editor(cx).map(|e| e.read(cx).value().to_string())
}

/// 고른 글(없으면 `None`).
pub(crate) fn selected_text(cx: &App) -> Option<String> {
    let e = active_editor(cx)?;
    let e = e.read(cx);
    let r = e.selected_range();
    // 고른 부분만 꺼낸다(문서 전체를 글로 펴지 않는다)
    (!r.is_empty() && r.end <= e.text().len()).then(|| e.text().slice(r).to_string())
}

/// 고른 범위(바이트).
pub(crate) fn selected_range(cx: &App) -> Option<std::ops::Range<usize>> {
    active_editor(cx).map(|e| e.read(cx).selected_range())
}

/// 지금 문서 경로.
pub(crate) fn path(cx: &App) -> Option<std::path::PathBuf> {
    let area = AreaHandle::get(cx)?;
    let tab = area.read(cx).active_tab()?;
    tab.read(cx).path().map(std::path::Path::to_path_buf)
}

/// 범위를 글로 바꾼다. `caret` 은 넣은 글 안의 캐럿 자리(바이트, 없으면 넣은 글 끝).
pub(crate) fn replace_range(range: std::ops::Range<usize>, text: &str, caret: Option<usize>, window: &mut Window, cx: &mut App) -> bool {
    let Some(editor) = active_editor(cx) else { return false };
    // 읽기 전용 탭은 AI·스크립트·MCP 편집도 받지 않는다(6차 B)
    if crate::tab_flags::refuse_read_only(window, cx) {
        return false;
    }
    let text = text.replace("\r\n", "\n");
    editor.update(cx, |e, cx| {
        let len = e.value().len();
        let start = range.start.min(len);
        let end = range.end.clamp(start, len);
        let at = start + caret.unwrap_or(text.len()).min(text.len());
        e.apply_edits(vec![(start..end, text.clone())], window, cx);
        e.set_selected_range(at..at, cx);
    });
    editor.read(cx).focus_handle(cx).focus(window, cx);
    true
}

/// 고른 글(없으면 캐럿 자리)을 글로 바꾼다.
pub(crate) fn replace_selection(text: &str, caret: Option<usize>, window: &mut Window, cx: &mut App) -> bool {
    let Some(range) = selected_range(cx) else { return false };
    replace_range(range, text, caret, window, cx)
}
