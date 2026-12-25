//! 한영 자동 교정의 편집기 쪽 공통부(세 앱이 같은 코드를 따로 갖고 있었다 — 2026-11-11 공용화).
//!
//! 앱마다 다른 것은 "이 낱말을 무엇으로 바꿀까"(어휘·글 자리 판별) 뿐이다. 여기에는 그 앞뒤가 있다:
//!
//! - **낱말이 끝났는가**([`WordFix::changed`]): 편집기 글이 바뀔 때 앞 글(로프 복제, O(1))과 견줘 "캐럿 자리에 경계
//!   글자(공백·Enter·구두점)로 시작하는 글을 끼워 넣었다"일 때만. 길이·캐럿·둘레 몇 글자만 본다. IME 조합 중·선택·
//!   캐럿 여럿이면 아니다.
//! - **바꾸기**([`WordFix::replace`]): `apply_edits` 한 번(실행 취소 한 단위)을 미뤄 건다. 미룬 사이 글이 달라졌으면 하지 않는다.
//! - **되돌림 기억**: 바꾼 뒤 친 그대로가 돌아왔으면(Ctrl+Z) 그 낱말은 이 편집기에서 다시 바꾸지 않는다([`WordFix::is_rejected`]).
//!
//! 판정·자모 변환은 툴킷 독립 `lumi_hangul_fix`.

use std::collections::HashSet;

use gpui_kit::base::input::{InputBaseState, InputModeKind};
use gpui_kit::component::input::Rope;
use gpui_kit::*;

/// 한 번에 끼워 넣은 글이 이보다 길면 친 글이 아니라고 본다(바이트).
const MAX_INSERT: usize = 64;
/// 끼워 넣은 자리 둘레에서 앞뒤 글이 그대로인지 보는 글자 수.
const AROUND: usize = 16;

/// 창 문맥에서 돌 일(앱의 `with_window` 에 넘긴다).
pub type WindowJob = Box<dyn FnOnce(&mut Window, &mut App) + 'static>;

/// 편집기 하나의 교정 상태.
#[derive(Default)]
pub struct WordFix {
    prev: Option<Rope>,
    last: Option<Applied>,
    /// 실행 취소로 되돌린 낱말(이 편집기에서 다시 바꾸지 않는다).
    rejected: HashSet<String>,
}

struct Applied {
    start: usize,
    original: String,
    replacement: String,
    /// 바뀐 글을 한 번 봤다.
    fixed: bool,
}

/// 낱말이 막 끝났다: 경계 글자가 들어온 자리 바로 앞의 글.
pub struct Ended {
    /// 바뀐 뒤의 편집기 글.
    pub text: Rope,
    /// 경계 글자 바로 앞까지의 짧은 글(낱말 최대 길이 + 1 글자). 낱말은 이 글의 끝에 있다.
    pub window: String,
    /// `window` 가 `text` 에서 시작하는 바이트 자리.
    pub window_start: usize,
}

/// 로프의 바이트 범위 글(범위 밖·글자 경계 아님이면 `None`).
pub fn slice(rope: &Rope, start: usize, end: usize) -> Option<String> {
    (start <= end && end <= rope.len() && rope.is_char_boundary(start) && rope.is_char_boundary(end)).then(|| rope.slice(start..end).to_string())
}

fn back_chars(rope: &Rope, at: usize, chars: usize) -> usize {
    let c = rope.byte_to_char_idx(at);
    rope.char_to_byte_idx(c.saturating_sub(chars))
}

fn forward_chars(rope: &Rope, at: usize, chars: usize) -> usize {
    let c = rope.byte_to_char_idx(at);
    rope.char_to_byte_idx((c + chars).min(rope.len_chars()))
}

/// 앞 글 `old` 의 한 자리에 글을 끼워 `new` 가 됐고 끼운 글이 `cursor` 를 품는가(둘레만 본다). 끼운 글은 경계 글자로 시작해야 한다.
pub fn inserted_at(old: &Rope, new: &Rope, cursor: usize) -> Option<usize> {
    let (ol, nl) = (old.len(), new.len());
    if nl <= ol || nl - ol > MAX_INSERT {
        return None;
    }
    let d = nl - ol;
    for p in cursor.saturating_sub(d)..=cursor.min(ol) {
        if !old.is_char_boundary(p) || !new.is_char_boundary(p) || !new.is_char_boundary(p + d) {
            continue;
        }
        let first = new.slice(p..p + d).chars().next()?;
        if !lumi_hangul_fix::is_boundary(first) {
            continue;
        }
        let b = back_chars(old, p, AROUND);
        let a = forward_chars(old, p, AROUND);
        if slice(old, b, p) == slice(new, b, p) && slice(old, p, a) == slice(new, p + d, p + d + (a - p)) {
            return Some(p);
        }
    }
    None
}

/// `word` 가 `at` 밖 다른 곳에도 낱말로 있다(→ 일부러 쓰는 낱말).
pub fn appears_elsewhere(text: &str, word: &str, at: usize) -> bool {
    text.match_indices(word).any(|(i, _)| {
        i != at
            && !text[..i].chars().next_back().is_some_and(lumi_hangul_fix::is_word_char)
            && !text[i + word.len()..].chars().next().is_some_and(lumi_hangul_fix::is_word_char)
    })
}

impl WordFix {
    /// 편집기 글이 바뀌었다(`InputEvent::Change`) — 바뀔 때마다 부른다(앞 글과 되돌림 기억을 여기서 챙긴다).
    /// 낱말이 막 끝났으면 그 둘레를 돌려준다.
    pub fn changed<M: InputModeKind + 'static>(&mut self, editor: &Entity<InputBaseState<M>>, cx: &App) -> Option<Ended> {
        let (new, cursor, composing, caret) = {
            let s = editor.read(cx);
            (s.text().clone(), s.cursor(), s.is_composing(), s.caret_summary())
        };
        let old = self.prev.replace(new.clone());
        self.check_undo(&new);
        let old = old?;
        if composing || caret.carets > 1 || caret.selected_chars > 0 {
            return None;
        }
        let p = inserted_at(&old, &new, cursor)?;
        let window_start = back_chars(&new, p, lumi_hangul_fix::MAX_WORD_CHARS + 1);
        let window = slice(&new, window_start, p)?;
        Some(Ended { text: new, window, window_start })
    }

    /// 실행 취소로 되돌린 낱말인가.
    pub fn is_rejected(&self, word: &str) -> bool {
        self.rejected.contains(word)
    }

    /// `start` 자리의 `word` 를 `replacement` 로 바꾸기를 미뤄 건다. `defer` 는 앱의 `with_window`(창 문맥에서 미뤄 돌리기),
    /// `applied` 는 실제로 바꾼 뒤에 돈다(상태 표시줄 알림 등).
    pub fn replace<M: InputModeKind + 'static>(
        &mut self,
        editor: &Entity<InputBaseState<M>>,
        start: usize,
        word: String,
        replacement: String,
        defer: impl FnOnce(&mut App, WindowJob),
        applied: impl FnOnce(&mut App) + 'static,
        cx: &mut App,
    ) {
        let editor = editor.clone();
        let (orig, repl) = (word.clone(), replacement.clone());
        defer(
            cx,
            Box::new(move |window, cx| {
                let ok = {
                    let s = editor.read(cx);
                    !s.is_composing() && slice(s.text(), start, start + orig.len()).as_deref() == Some(orig.as_str())
                };
                if !ok {
                    return;
                }
                editor.update(cx, |s, cx| s.apply_edits(vec![(start..start + orig.len(), repl)], window, cx));
                applied(cx);
            }),
        );
        self.last = Some(Applied { start, original: word, replacement, fixed: false });
    }

    /// 바꾼 뒤: 바뀐 글을 본 다음 친 그대로가 돌아왔으면(실행 취소) 그 낱말은 이 편집기에서 다시 바꾸지 않는다.
    fn check_undo(&mut self, text: &Rope) {
        let Some(a) = self.last.as_mut() else { return };
        let at = |w: &str| slice(text, a.start, a.start + w.len()).as_deref() == Some(w);
        if at(&a.replacement) {
            a.fixed = true;
        } else if at(&a.original) {
            if a.fixed {
                self.rejected.insert(a.original.clone());
                self.last = None;
            }
            // 아직 바꾸기 전(미룬 바꾸기가 돌기 전의 사건)
        } else {
            self.last = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn insertion_detection() {
        let old = Rope::from("select ㄹ개ㅡ");
        let new = Rope::from("select ㄹ개ㅡ ");
        assert_eq!(inserted_at(&old, &new, new.len()), Some(old.len()));
        // 자동 닫기 `()` — 캐럿은 괄호 사이
        let new = Rope::from("select 채ㅕㅜㅅ()");
        let old2 = Rope::from("select 채ㅕㅜㅅ");
        assert_eq!(inserted_at(&old2, &new, old2.len() + 1), Some(old2.len()));
        // Enter + 들여쓰기
        let new = Rope::from("select ㄹ개ㅡ\n    ");
        assert_eq!(inserted_at(&old, &new, new.len()), Some(old.len()));
        // 낱말 글자를 쳤다 → 경계 아님
        let new = Rope::from("select ㄹ개ㅡㅅ");
        assert_eq!(inserted_at(&old, &new, new.len()), None);
        let word_char = Rope::from("select ㄹ개ㅡa");
        assert_eq!(inserted_at(&old, &word_char, word_char.len()), None);
        // 글이 줄었다(실행 취소·지우기)
        assert_eq!(inserted_at(&new, &old, old.len()), None);
        // 다른 곳이 함께 바뀜(긴 바꾸기) → 아님
        let old = Rope::from("ab ㄹ개ㅡ");
        let new = Rope::from("xy ㄹ개ㅡ ");
        assert_eq!(inserted_at(&old, &new, new.len()), None);
    }

    #[core::prelude::v1::test]
    fn a_word_used_elsewhere_is_intentional() {
        let t = "gksrmf and gksrmf";
        assert!(appears_elsewhere(t, "gksrmf", 0));
        assert!(!appears_elsewhere("gksrmf xgksrmfy", "gksrmf", 0));
    }
}
