//! 북마크. 원본 `TMdDocTab.BookmarkToggle`·`BookmarkNext`·`BookmarkPrev`·`BookmarkClearAll`, `TfrmMain.BuildBookmarkMenu`.
//!
//! 원본 규칙:
//! - 북마크는 번호가 있다(1~9). 설정하면 **비어 있는 가장 작은 번호**를 단다. 1~9 가 다 찼으면 달지 않고 알린다
//!   (편집기의 열 번째 칸은 메뉴·단축키 어디서도 닿지 않는다).
//! - 키: Ctrl+F2 설정/해제, F2 / Shift+F2 다음/이전, Ctrl+1~9 그 번호로 이동, Ctrl+Shift+1~9 그 번호를 캐럿 줄에 지정.
//! - 거터 북마크 칸(맨 왼쪽)을 누르면 그 줄에서 설정/해제(원본 `bpoToggleBookmarkByClick`).
//! 저장(세션 사이 기억)은 하지 않는다 — 원본도 편집기 안의 상태였다.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::base::input::{BookmarkClickHandler, BookmarkGutterClick, next_bookmark_line};
use gpui_kit::component::input::EditorState;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use serde::Deserialize;

use super::{Kind, caret_line, notify, with_editor};

/// 번호 상한(원본 `MD_BOOKMARK_MAX`).
pub(crate) const MAX: u8 = 9;

const SET_MENU: &str = "go/bookmark_set";
const GOTO_MENU: &str = "go/bookmark_goto";

gpui_kit::actions!(md_bookmarks, [ToggleBookmark, NextBookmark, PrevBookmark, ClearBookmarks]);

/// 그 번호 북마크로 간다.
#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = md_bookmarks, no_json)]
pub struct GoToBookmark {
    pub number: u8,
}

/// 캐럿 줄에 그 번호를 단다(다른 줄에 있으면 옮겨 온다).
#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = md_bookmarks, no_json)]
pub struct SetBookmark {
    pub number: u8,
}

/// Shift+숫자를 OS 가 바꾼 글자로 보내는 경우(US 배열)도 함께 건다.
const SHIFTED_DIGITS: [&str; 10] = [")", "!", "@", "#", "$", "%", "^", "&", "*", "("];


pub(super) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.add_menu(SET_MENU, 310)?;
    reg.add_menu(GOTO_MENU, 320)?;
    reg.register(ActionSpec::new("go.bookmark_toggle", ToggleBookmark).icon(Lucide::Bookmark).key("ctrl-f2").menu(super::GO_MENU, 500).enabled_when(crate::menu_ctx::source))?;
    reg.register(ActionSpec::new("go.bookmark_next", NextBookmark).icon(Lucide::ArrowDown).key("f2").menu(super::GO_MENU, 510).enabled_when(crate::menu_ctx::has_bookmarks))?;
    reg.register(ActionSpec::new("go.bookmark_prev", PrevBookmark).icon(Lucide::ArrowUp).key("shift-f2").menu(super::GO_MENU, 520).enabled_when(crate::menu_ctx::has_bookmarks))?;
    reg.register(ActionSpec::new("go.bookmark_clear", ClearBookmarks).icon(Lucide::Eraser).menu(super::GO_MENU, 530).enabled_when(crate::menu_ctx::has_bookmarks))?;
    for n in 1..=MAX {
        reg.register(
            ActionSpec::new(format!("go.bookmark_set_{n}"), SetBookmark { number: n })
                .key(format!("secondary-shift-{n}"))
                .key(format!("secondary-{}", SHIFTED_DIGITS[n as usize]))
                .menu(SET_MENU, n as u32)
                .enabled_when(crate::menu_ctx::source),
        )?;
        reg.register(
            ActionSpec::new(format!("go.bookmark_goto_{n}"), GoToBookmark { number: n })
                .key(format!("secondary-{n}"))
                .menu(GOTO_MENU, n as u32)
                .enabled_when(move |cx| crate::menu_ctx::has_bookmark(n, cx)),
        )?;
    }
    Ok(())
}

/// 설정/해제 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Toggled {
    Set(u8),
    Removed,
    /// 1~9 가 다 찼다.
    Full,
}

/// 비어 있는 가장 작은 번호(1~9).
pub(crate) fn free_number(items: &[gpui_kit::base::input::LineBookmark]) -> Option<u8> {
    (1..=MAX).find(|n| !items.iter().any(|b| b.number == Some(*n)))
}

/// 그 줄의 북마크를 켜거나 끈다(원본 `BookmarkToggle`).
pub(crate) fn toggle_line(editor: &Entity<EditorState>, line: usize, cx: &mut App) -> Toggled {
    editor.update(cx, |s, cx| {
        if s.bookmark_at(line).is_some() {
            s.remove_bookmark(line, cx);
            return Toggled::Removed;
        }
        match free_number(s.bookmarks()) {
            Some(n) => {
                s.set_bookmark_number(line, Some(n), cx);
                Toggled::Set(n)
            }
            None => Toggled::Full,
        }
    })
}

/// 그 줄의 북마크를 켜거나 끄고(1~9 가 다 찼으면 알린다) 편집기에 초점을 준다 — 거터 칸 누르기·거터 문맥 메뉴가 쓴다.
pub(crate) fn toggle_and_report(editor: &Entity<EditorState>, line: usize, window: &mut Window, cx: &mut App) {
    if toggle_line(editor, line, cx) == Toggled::Full {
        notify(Kind::Info, t!("bookmark.limit", max = MAX), window, cx);
    }
    editor.update(cx, |s, cx| s.focus(window, cx));
}

/// 편집기에 북마크 거터를 켜고 칸 누르기를 단다.
pub(super) fn attach(editor: &Entity<EditorState>, cx: &mut App) {
    let weak = editor.downgrade();
    let handler: BookmarkClickHandler = std::rc::Rc::new(move |click: &BookmarkGutterClick, window: &mut Window, cx: &mut App| {
        if let Some(editor) = weak.upgrade() {
            toggle_and_report(&editor, click.line, window, cx);
        }
    });
    editor.update(cx, |s, cx| {
        s.set_bookmark_gutter(true, cx);
        s.set_bookmark_click_handler(Some(handler));
    });
}

fn jump(editor: &Entity<EditorState>, forward: bool, window: &mut Window, cx: &mut App) {
    let from = caret_line(editor, cx);
    if let Some(line) = next_bookmark_line(editor.read(cx).bookmarks(), from, forward) {
        editor.update(cx, |s, cx| {
            s.go_to_line(line, window, cx);
            s.focus(window, cx);
        });
    }
}

pub(super) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &ToggleBookmark, cx| {
        with_editor(cx, |e, w, cx| {
            let line = caret_line(&e, cx);
            toggle_and_report(&e, line, w, cx);
        })
    });
    cx.on_action(|_: &NextBookmark, cx| with_editor(cx, |e, w, cx| jump(&e, true, w, cx)));
    cx.on_action(|_: &PrevBookmark, cx| with_editor(cx, |e, w, cx| jump(&e, false, w, cx)));
    cx.on_action(|_: &ClearBookmarks, cx| with_editor(cx, |e, _, cx| e.update(cx, |s, cx| s.clear_bookmarks(cx))));
    cx.on_action(|a: &GoToBookmark, cx| {
        let n = a.number;
        with_editor(cx, move |e, w, cx| {
            let line = e.read(cx).bookmarks().iter().find(|b| b.number == Some(n)).map(|b| b.line);
            match line {
                Some(line) => e.update(cx, |s, cx| {
                    s.go_to_line(line, w, cx);
                    s.focus(w, cx);
                }),
                None => notify(Kind::Info, t!("bookmark.none", number = n), w, cx),
            }
        })
    });
    cx.on_action(|a: &SetBookmark, cx| {
        let n = a.number;
        with_editor(cx, move |e, w, cx| {
            let line = caret_line(&e, cx);
            e.update(cx, |s, cx| {
                s.set_bookmark_number(line, Some(n), cx);
                s.focus(w, cx);
            });
        })
    });
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use gpui_kit::base::input::LineBookmark;

    use super::*;

    #[test]
    fn smallest_free_number() {
        assert_eq!(free_number(&[]), Some(1));
        assert_eq!(free_number(&[LineBookmark::numbered(0, 1), LineBookmark::numbered(5, 3)]), Some(2));
        let full: Vec<_> = (1..=9).map(|n| LineBookmark::numbered(n as usize, n)).collect();
        assert_eq!(free_number(&full), None);
    }
}
