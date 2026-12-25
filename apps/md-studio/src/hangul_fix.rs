//! 한영 변환: 자판 상태를 잘못 두고 친 글을 **단축키로** 바꾼다(`gksrmf` ↔ `한글`, `ㅅ뮤ㅣㄷ` ↔ `table`).
//!
//! 전에는 낱말이 끝날 때 자동으로 바꿨다(한영 자동 전환). 영어 낱말을 한글로 바꾸는 일(`title` → `샤싣`)을 목록·모양 규칙으로는
//! 끝내 막지 못해서, 판정을 사용자에게 맡긴다(2026-11-13 사용자: 「자동 대신 핫키로 바꿀 수 있도록 해서 사용자에게 위임」).
//! 그래서 여기에는 어림 규칙이 없다 — 시킨 대로 바꾼다.
//!
//! - 명령 `tools.hangul_fix`(도구 > 한영 변환, Ctrl+Alt+H).
//! - **선택이 있으면** 선택 안의 영문자 덩어리는 한글로, 한글 덩어리는 친 키(영문)로 바꾼다. 숫자·공백·구두점은 그대로.
//! - **선택이 없으면** 캐럿 바로 앞 낱말(영문자만 또는 한글만 이어진 덩어리)을 바꾼다.
//! - `apply_edits` 한 번 → Ctrl+Z 한 번이면 돌아온다.

use std::ops::Range;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::*;

gpui_kit::actions!(md_hangul_fix, [SwapHangul]);

pub(crate) fn register(reg: &mut lumi_shell::ActionRegistry) -> Result<(), lumi_shell::RegistryError> {
    reg.register(lumi_shell::ActionSpec::new("tools.hangul_fix", SwapHangul).icon(Lucide::Languages).key("ctrl-alt-h").menu(crate::ext::ext_menus::TOOLS, 590))
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &SwapHangul, cx| {
        let Some(editor) = crate::editor_ops::active_editor(cx) else { return };
        crate::with_window(cx, move |window, cx| {
            if crate::tab_flags::refuse_read_only(window, cx) {
                return;
            }
            editor.update(cx, |e, cx| {
                let text = e.value().to_string();
                let sel = e.selected_range();
                let Some((range, new)) = swap_at(&text, sel.clone()) else { return };
                let end = range.start + new.len();
                // 선택을 바꿨으면 바뀐 글을 다시 선택하고(한 번 더 눌러 되돌릴 수 있게), 낱말을 바꿨으면 캐럿을 그 끝에
                let after = if sel.is_empty() { end..end } else { range.start..end };
                e.apply_edits(vec![(range, new)], window, cx);
                e.set_selected_range(after, cx);
            });
        });
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// 영문자 — 한글로 조합한다.
    Ascii,
    /// 한글(음절·낱자) — 친 키로 되돌린다.
    Hangul,
    Other,
}

fn kind(c: char) -> Kind {
    if c.is_ascii_alphabetic() {
        Kind::Ascii
    } else if lumi_hangul_fix::is_hangul(c) {
        Kind::Hangul
    } else {
        Kind::Other
    }
}

/// 한 덩어리(같은 종류 글자만)를 바꾼다. 바꿀 수 없으면(조합되지 않는 키 …) 그대로.
fn swap_run(run: &str, k: Kind) -> String {
    let swapped = match k {
        Kind::Ascii => lumi_hangul_fix::compose(run),
        Kind::Hangul => lumi_hangul_fix::to_keys(run),
        Kind::Other => None,
    };
    swapped.unwrap_or_else(|| run.to_string())
}

/// 글 조각 전체를 덩어리마다 바꾼다.
fn swap_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut start = 0;
    let mut cur: Option<Kind> = None;
    for (i, c) in s.char_indices() {
        let k = kind(c);
        if cur.is_some_and(|p| p != k) {
            out.push_str(&swap_run(&s[start..i], cur.unwrap_or(Kind::Other)));
            start = i;
        }
        cur = Some(k);
    }
    if let Some(k) = cur {
        out.push_str(&swap_run(&s[start..], k));
    }
    out
}

/// 바꿀 (범위, 새 글). 선택이 있으면 선택, 없으면 캐럿 바로 앞 낱말. 바뀌는 것이 없으면 `None`.
pub(crate) fn swap_at(text: &str, sel: Range<usize>) -> Option<(Range<usize>, String)> {
    if sel.end > text.len() || !text.is_char_boundary(sel.start) || !text.is_char_boundary(sel.end) {
        return None;
    }
    let range = if sel.is_empty() {
        let before = &text[..sel.start];
        let k = kind(before.chars().next_back()?);
        if k == Kind::Other {
            return None;
        }
        let len: usize = before.chars().rev().take_while(|c| kind(*c) == k).map(char::len_utf8).sum();
        sel.start - len..sel.start
    } else {
        sel
    };
    let old = &text[range.clone()];
    let new = swap_text(old);
    (new != old).then_some((range, new))
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    /// 캐럿이 글 끝에 있을 때 바꾼 결과.
    fn word(text: &str) -> Option<String> {
        let (r, new) = swap_at(text, text.len()..text.len())?;
        Some(format!("{}{new}{}", &text[..r.start], &text[r.end..]))
    }

    #[test]
    fn the_word_before_the_caret_swaps_both_ways() {
        assert_eq!(word("오늘은 gksrmf").as_deref(), Some("오늘은 한글"));
        assert_eq!(word("표는 ㅅ뮤ㅣㄷ").as_deref(), Some("표는 table"));
        // 어림 규칙이 없다: 자동일 때 일부러 건드리지 않던 것도 시키면 바꾼다
        assert_eq!(word("title").as_deref(), Some("샤싣"));
        assert_eq!(word("샤싣").as_deref(), Some("title"));
        assert_eq!(word("햣").as_deref(), Some("git"));
        // 한글 바로 앞의 영문 낱말만(한글 덩어리는 건드리지 않는다)
        assert_eq!(word("안녕dkssud").as_deref(), Some("안녕안녕"));
        // 낱말이 없으면 아무 일도 없다
        assert_eq!(word("끝. "), None);
        assert_eq!(word(""), None);
        assert_eq!(word("123"), None);
    }

    #[test]
    fn a_selection_swaps_each_run_and_keeps_the_rest() {
        let text = "a gksrmf 1, ㅅ뮤ㅣㄷ!";
        let (r, new) = swap_at(text, 2..text.len()).unwrap();
        assert_eq!(r, 2..text.len());
        assert_eq!(new, "한글 1, table!");
        // 다시 바꾸면 한글은 친 키로 돌아가고, 한글로 조합되지 않는 영문(`table`)은 그대로 남는다
        let again = swap_at(&new, 0..new.len()).unwrap().1;
        assert_eq!(again, "gksrmf 1, table!");
        // 글자 경계가 아닌 선택은 받지 않는다
        assert_eq!(swap_at("한글", 1..3), None);
    }
}
