//! 메뉴·문맥 메뉴 항목의 흐림 판정(2026-11-07 사용자 요청: 지금 문맥에서 쓸 수 없는 항목은 흐린다).
//!
//! 판정 함수(`enabled_when`)는 메뉴를 다시 만들 때마다 불리고, 그때가 탭 영역·탭·편집기를 갱신하는 도중일 수 있다.
//! 그래서 판정은 **엔터티를 읽지 않고** 전역 사본만 본다(읽으면 GPUI 「already being updated」 패닉, UI 시험 `reentry`):
//!
//! - [`DocsState`](crate::area::docs_state) — 탭 영역이 그릴 때 뜬다(`area/menu_state.rs`). 이 파일의
//!   [`editor_state_of`]가 지금 탭에서 선택·캐럿 개체(표·HTML 표·링크)·실행 취소 기록·북마크·나뉨을 함께 뜬다.
//! - 탭 깃발(읽기 전용·미리보기만, `cmd_gaps`)·설정.
//!
//! 갱신 시점: 탭 영역이 그릴 때(탭 전환·닫기·선택 바뀜 — `context_bar::watch`가 편집기를 지켜보다 선택이 멈추면
//! (0.3초) 다시 그린다. 같은 감시가 북마크·실행 취소 기록 [`EditorSig`]가 바뀌면 곧바로 다시 그리게 한다). 사본이
//! **실제로 바뀐 때만** 메뉴를 다시 만든다(`publish_docs_state`, 캐럿이 줄 안에서만 움직이면 메뉴는 그대로).
//! 편집기 문맥 메뉴는 열 때 누른 칸에서 다시 떠([`sync_from_pane`]) 오른쪽 누르기로 옮긴 캐럿을 바로 반영한다.
//!
//! 캐럿 개체 판정은 캐럿 둘레 줄만 본다([`window_around`]: 캐럿이 든 빈 줄 없는 덩어리 + 위아래 [`CONTEXT`]줄,
//! 덩어리는 [`MAX_BLOCK`]줄까지) — 큰 문서에서 캐럿을 옮길 때마다 문서 전체를 훑지 않는다. 같은 (편집기, 선택,
//! 캐럿, 글 길이)면 다시 재지 않는다.

use std::cell::RefCell;
use std::ops::Range;

use gpui_kit::component::input::{EditorState, Rope, RopeExt as _};
use gpui_kit::*;
use md_studio_insert::{table, table_html};
use md_studio_nav::resolve;

use crate::area::docs_state;
use crate::tab::MdTab;
use crate::view_mode::{self, ViewMode};

/// 캐럿 위아래로 늘 보는 줄 수(수식 덩어리 창 60줄보다 조금 넉넉히).
const CONTEXT: usize = 64;
/// 빈 줄 없는 덩어리(표)를 따라가는 상한.
const MAX_BLOCK: usize = 4000;

/// 캐럿 자리의 개체.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct CaretFlags {
    /// 파이프 표 안(표 맞추기·행/열 넣기·TSV 복사 …).
    pub table: bool,
    /// HTML 표(`<table>`) 안(표 편집).
    pub html_table: bool,
    /// 링크·그림·위키 링크 위(링크 따라가기).
    pub link: bool,
}

/// 탭 하나에서 뜬 편집 상태(`DocsState`에 옮겨 담는다).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct EditorSnapshot {
    pub split: bool,
    pub caret: CaretFlags,
    pub can_undo: bool,
    pub can_redo: bool,
    pub bookmarks: u16,
    /// 찾을 글이 있다(편집기 찾기 줄이나 아래 찾기 창) — 다음·이전 찾기.
    pub searching: bool,
    /// 이 편집기에서 고친 적이 있다 — 마지막 편집 위치로.
    pub last_edit: bool,
    /// 문서에 제목 줄이 있다 — 다음·이전 제목, 제목 번호.
    pub headings: bool,
    /// 수정된 문서다 — 저장.
    pub dirty: bool,
}

/// 편집기의 메뉴 관련 상태 가운데 **선택과 상관없이** 바뀌는 것(북마크·실행 취소 기록)의 서명 — 바뀌면 탭 영역을
/// 곧바로 다시 그려 사본을 새로 뜬다(`context_bar::watch`). 선택·캐럿이 바뀐 것은 문맥 도구의 멈춤 재기(0.3초 뒤 다시
/// 그림)가 맡는다 — 타자마다 탭 영역을 다시 그리지 않는다.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct EditorSig {
    bookmarks: u16,
    undo: (bool, bool),
    /// 찾을 글이 있나(찾기 줄에 글을 치거나 지우면 다음·이전 찾기가 켜지고 꺼진다).
    searching: bool,
}

/// 편집기 서명(싸다 — 캐럿이 깜빡일 때마다 불린다).
pub(crate) fn sig_of(editor: &EditorState) -> EditorSig {
    EditorSig { bookmarks: bookmark_mask(editor), undo: (editor.can_undo(), editor.can_redo()), searching: !editor.search_session().query.is_empty() }
}

fn bookmark_mask(editor: &EditorState) -> u16 {
    editor.bookmarks().iter().fold(0u16, |m, b| m | 1 | b.number.filter(|n| *n <= 15).map_or(0, |n| 1 << n))
}

thread_local! {
    /// 마지막 캐럿 판정((편집기, 선택, 캐럿, 글 길이) → 개체).
    static CARET: RefCell<Option<((EntityId, Range<usize>, usize, usize), CaretFlags)>> = const { RefCell::new(None) };
    /// 마지막 제목 판정((편집기, 글 판) → 제목 줄이 있나).
    static HEADINGS: RefCell<Option<((EntityId, u64), bool)>> = const { RefCell::new(None) };
}

/// 탭의 편집 상태를 뜬다(탭 영역이 그릴 때·문맥 메뉴를 열 때 — 탭·편집기는 빌려 있지 않다).
pub(crate) fn editor_state_of(tab: &Entity<MdTab>, cx: &App) -> EditorSnapshot {
    let t = tab.read(cx);
    let pane = t.editor();
    let mut snap = pane_state(pane, cx);
    // 나눈 칸의 실행 취소는 주 칸 기록으로 간다(포크 mirror.rs)
    let primary = t.primary_editor().read(cx);
    snap.can_undo = primary.can_undo();
    snap.can_redo = primary.can_redo();
    snap.split = t.panes().len() > 1;
    // 아래 찾기 창에 찾을 글이 있어도 다음·이전 찾기는 그 글로 찾는다(`MdTab::find_step`)
    snap.searching |= crate::find_panel::shared_query(cx).is_some();
    snap.last_edit = crate::editing::has_last_edit(pane, cx);
    snap.dirty = t.is_dirty();
    snap
}

/// 앞쪽 [`HEADING_SCAN_LINES`]줄 안에 ATX 제목 줄(`# …`)이 있나. 그보다 긴 문서에서 못 찾으면 있다고 본다(큰 문서를 끝까지
/// 훑지 않는다 — 틀려도 명령이 「제목이 없습니다」로 끝난다). 코드 블록 안의 `#` 줄을 제목으로 볼 수 있다(싼 판정).
fn has_headings(pane: &Entity<EditorState>, e: &EditorState) -> bool {
    const HEADING_SCAN_LINES: usize = 3000;
    let key = (pane.entity_id(), e.text_revision());
    if let Some(v) = HEADINGS.with(|h| h.borrow().as_ref().filter(|(k, _)| *k == key).map(|(_, v)| *v)) {
        return v;
    }
    let rope = e.text();
    let total = rope.lines_len();
    let found = (0..total.min(HEADING_SCAN_LINES)).any(|r| {
        let line = rope.slice_line(r).to_string();
        let t = line.trim_start_matches(' ');
        let hashes = t.bytes().take_while(|b| *b == b'#').count();
        (1..=6).contains(&hashes) && line.len() - t.len() <= 3 && t[hashes..].starts_with([' ', '\t'])
    });
    let v = found || total > HEADING_SCAN_LINES;
    HEADINGS.with(|h| *h.borrow_mut() = Some((key, v)));
    v
}

/// 편집기 칸 하나의 캐럿 개체·북마크·실행 취소(나뉨은 탭이 채운다).
fn pane_state(pane: &Entity<EditorState>, cx: &App) -> EditorSnapshot {
    let e = pane.read(cx);
    let sel = e.selected_range();
    let sel = sel.start.min(sel.end)..sel.start.max(sel.end);
    let cursor = e.cursor();
    let key = (pane.entity_id(), sel.clone(), cursor, e.text().len());
    let cached = CARET.with(|c| c.borrow().as_ref().filter(|(k, _)| *k == key).map(|(_, f)| *f));
    let caret = cached.unwrap_or_else(|| {
        let f = caret_flags_in(e.text(), sel.start, cursor);
        CARET.with(|c| *c.borrow_mut() = Some((key, f)));
        f
    });
    EditorSnapshot {
        caret,
        can_undo: e.can_undo(),
        can_redo: e.can_redo(),
        bookmarks: bookmark_mask(e),
        searching: !e.search_session().query.is_empty(),
        headings: has_headings(pane, e),
        ..Default::default()
    }
}

/// 캐럿 둘레 줄(`window_around`)에서 개체를 판정한다. 표는 선택 시작(표 명령과 같은 자리), 링크는 캐럿.
pub(crate) fn caret_flags_in(rope: &Rope, sel_start: usize, cursor: usize) -> CaretFlags {
    let (text, base) = window_around(rope, sel_start);
    let at = |offset: usize| {
        let mut o = offset.saturating_sub(base).min(text.len());
        while !text.is_char_boundary(o) {
            o -= 1;
        }
        o
    };
    let s = at(sel_start);
    let lines: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let line_of = |o: usize| text[..o].matches('\n').count();
    let table = table::table_at(&text, s).is_some();
    let html_table = table_html::find_at(&lines, line_of(s)).is_some();
    // 링크는 캐럿 줄만 보므로 캐럿이 창 밖이면(긴 선택) 따로 판정한다
    let link = if cursor >= base && cursor <= base + text.len() {
        resolve::link_at(&text, at(cursor)).is_some()
    } else {
        let (t2, b2) = window_around(rope, cursor);
        resolve::link_at(&t2, cursor.saturating_sub(b2).min(t2.len())).is_some()
    };
    CaretFlags { table, html_table, link }
}

/// 캐럿 둘레 글과 그 시작 바이트: 캐럿이 든 빈 줄 없는 덩어리(최대 [`MAX_BLOCK`]줄) ∪ 위아래 [`CONTEXT`]줄.
fn window_around(rope: &Rope, offset: usize) -> (String, usize) {
    let total = rope.lines_len().max(1);
    let row = rope.offset_to_point(offset.min(rope.len())).row.min(total - 1);
    let blank = |r: usize| rope.slice_line(r).chars().all(char::is_whitespace);
    let mut first = row;
    while first > 0 && row - first < MAX_BLOCK && !blank(first - 1) {
        first -= 1;
    }
    let mut last = row;
    while last + 1 < total && last - row < MAX_BLOCK && !blank(last + 1) {
        last += 1;
    }
    let first = first.min(row.saturating_sub(CONTEXT));
    let last = last.max((row + CONTEXT).min(total - 1));
    let base = rope.line_start_offset(first);
    (rope.slice_lines(first..last + 1).to_string(), base)
}

/// 편집기 문맥 메뉴를 열 때: 그 칸에서 캐럿·선택 상태를 다시 떠 사본에 넣는다(오른쪽 누르기가 옮긴 캐럿을 바로
/// 반영 — 탭 영역이 아직 다시 그리기 전일 수 있다). 바뀌었으면 메뉴 막대도 (미뤄서) 다시 만든다.
pub(crate) fn sync_from_pane(pane: &Entity<EditorState>, cx: &mut App) {
    let Some(st) = cx.try_global::<crate::area::DocsState>().cloned() else { return };
    if st.active.is_none() {
        return;
    }
    let snap = pane_state(pane, cx);
    let sel = pane.read(cx).selected_range();
    let mut next = st.clone();
    next.active_selection = sel.start != sel.end;
    next.caret = snap.caret;
    next.bookmarks = snap.bookmarks;
    if next != st {
        cx.set_global(next);
        cx.defer(lumi_shell::refresh_menus);
    }
}

// ---- 판정(모두 전역 사본만 읽는다) ----

/// 열린 문서가 있다.
pub(crate) fn doc(cx: &App) -> bool {
    crate::area::has_docs(cx)
}

/// 마크다운 전용 명령을 켤 수 있다: 지금 탭이 마크다운 문서다(문서가 없을 때는 막지 않는다 — 원래 조건이 판정한다).
pub(crate) fn md(cx: &App) -> bool {
    !doc(cx) || docs_state(cx).active_markdown
}

/// 지금 탭이 읽기 전용이다.
pub(crate) fn read_only(cx: &App) -> bool {
    docs_state(cx).active.is_some_and(|t| crate::tab_flags::tab_read_only(t, cx))
}

/// 소스 편집기가 보인다(문서가 있고 「미리보기만」이 아니다) — 캐럿·편집기에 일하는 명령.
pub(crate) fn source(cx: &App) -> bool {
    doc(cx) && view_mode::current(cx) != ViewMode::Preview
}

/// 다음·이전 찾기: 찾을 글이 있다. 미리보기만 보기에서는 미리보기 찾기 줄을 열므로 늘 켠다.
pub(crate) fn find_step(cx: &App) -> bool {
    doc(cx) && (docs_state(cx).searching || view_mode::current(cx) == ViewMode::Preview)
}

/// 마지막 편집 위치로: 이 편집기에서 고친 적이 있다.
pub(crate) fn last_edit(cx: &App) -> bool {
    docs_state(cx).last_edit
}

/// 다음·이전 제목, 제목 번호: 문서에 제목 줄이 있다.
pub(crate) fn headings(cx: &App) -> bool {
    docs_state(cx).headings
}

/// 저장: 수정된 문서이거나 아직 파일이 없는 새 문서다.
pub(crate) fn save(cx: &App) -> bool {
    let s = docs_state(cx);
    s.active.is_some() && (s.active_dirty || !s.active_path)
}

/// 모두 저장: 수정된 문서가 하나라도 있다.
pub(crate) fn save_all(cx: &App) -> bool {
    docs_state(cx).any_dirty
}

/// 글을 고칠 수 있다(편집기가 보이고 읽기 전용이 아니다).
pub(crate) fn write(cx: &App) -> bool {
    source(cx) && !read_only(cx)
}

/// 고른 글을 고칠 수 있다(잘라내기·고른 글 AI 고치기 …).
pub(crate) fn write_selection(cx: &App) -> bool {
    write(cx) && docs_state(cx).active_selection
}

/// 복사: 편집기에 고른 글이 있거나 미리보기가 보인다(미리보기 선택은 앱이 모른다 — 미리보기 문맥 메뉴의 복사).
pub(crate) fn copy(cx: &App) -> bool {
    doc(cx) && (docs_state(cx).active_selection || view_mode::current(cx) != ViewMode::Editor)
}

/// 캐럿이 파이프 표 안이다(읽기만 하는 표 명령).
pub(crate) fn in_table(cx: &App) -> bool {
    source(cx) && docs_state(cx).caret.table
}

/// 캐럿 표를 고칠 수 있다.
pub(crate) fn write_table(cx: &App) -> bool {
    write(cx) && docs_state(cx).caret.table
}

/// 표 편집 창: 파이프 표나 HTML 표 안.
pub(crate) fn edit_table(cx: &App) -> bool {
    let c = docs_state(cx).caret;
    write(cx) && (c.table || c.html_table)
}

/// 캐럿이 링크·그림 위다.
pub(crate) fn on_link(cx: &App) -> bool {
    source(cx) && docs_state(cx).caret.link
}

/// 실행 취소 기록이 있다.
pub(crate) fn undo(cx: &App) -> bool {
    write(cx) && docs_state(cx).can_undo
}

/// 다시 실행 기록이 있다.
pub(crate) fn redo(cx: &App) -> bool {
    write(cx) && docs_state(cx).can_redo
}

/// 북마크가 하나라도 있다.
pub(crate) fn has_bookmarks(cx: &App) -> bool {
    source(cx) && docs_state(cx).bookmarks & 1 != 0
}

/// 그 번호 북마크가 있다.
pub(crate) fn has_bookmark(n: u8, cx: &App) -> bool {
    source(cx) && n <= 15 && docs_state(cx).bookmarks & (1 << n) != 0
}

/// 지금 탭 편집기가 나뉘어 있다.
pub(crate) fn split(cx: &App) -> bool {
    source(cx) && docs_state(cx).active_split
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    fn flags(text: &str, at: usize) -> CaretFlags {
        caret_flags_in(&Rope::from(text), at, at)
    }

    #[test]
    fn caret_objects() {
        let t = "글\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n[링크](b.md) 와 ![그림](a.png)\n\n<table>\n<tr><td>x</td></tr>\n</table>\n끝";
        let cell = t.find("| 1").unwrap() + 2;
        assert_eq!(flags(t, cell), CaretFlags { table: true, ..Default::default() });
        assert_eq!(flags(t, 0), CaretFlags::default());
        assert!(flags(t, t.find("링크").unwrap()).link);
        assert!(flags(t, t.find("그림").unwrap()).link);
        assert!(flags(t, t.find("<td>").unwrap()).html_table);
        assert!(!flags(t, t.find("끝").unwrap()).html_table);
    }

    /// 큰 문서: 캐럿 둘레 창만 보아도 긴 표(머리글이 수천 줄 위)는 찾는다.
    #[test]
    fn long_table_far_from_header() {
        let mut t = String::from("머리\n\n| a | b |\n|---|---|\n");
        for i in 0..3000 {
            t.push_str(&format!("| {i} | x |\n"));
        }
        t.push_str("\n끝\n");
        let at = t.find("| 2900 |").unwrap() + 2;
        assert!(flags(&t, at).table);
        let end = t.find("끝").unwrap();
        assert!(!flags(&t, end).table);
    }
}
