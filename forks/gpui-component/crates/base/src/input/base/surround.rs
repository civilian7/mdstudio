// lumiStudio: 새 파일 (2026-11-07) — 글을 고른 채 여는 글자(백틱·`*`·`"`·`(` 등)를 치면 선택을 그 짝으로 감싼다(VS Code 의 surround)
//! Typing an opening character over a non-empty selection wraps the selection.
//!
//! Opt-in per editor: [`InputBaseState::set_surround_pairs`] gives `(typed char, closing text)` pairs.
//! The wrap is one edit (one undo step) and keeps the original text selected, so typing the same
//! character again wraps once more (backtick twice gives a double backtick).
use std::ops::Range;

use gpui::{Context, Window};

use super::{InputBaseState, InputModeKind};

impl<M: InputModeKind> InputBaseState<M> {
    /// `(typed, closing)` pairs; empty (the default) turns the feature off.
    pub fn set_surround_pairs(&mut self, pairs: Vec<(char, String)>) {
        self.surround_pairs = pairs;
    }

    /// Wrap the selection when `new_text` is a single configured opener typed over a non-empty selection.
    /// Returns `true` when handled (the caller does nothing more).
    pub(super) fn try_surround(&mut self, range: &Range<usize>, new_text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.surround_pairs.is_empty()
            || range.is_empty()
            || self.ime_marked_range.is_some()
            || self.silent_replace_text
            || self.replaying_history
            || !self.selections.is_single()
        {
            return false;
        }
        let mut chars = new_text.chars();
        let (Some(ch), None) = (chars.next(), chars.next()) else { return false };
        let Some(close) = self.surround_pairs.iter().find(|(c, _)| *c == ch).map(|(_, s)| s.clone()) else { return false };
        if range.end > self.text.len() || !self.text.is_char_boundary(range.start) || !self.text.is_char_boundary(range.end) {
            return false;
        }
        let picked = self.text.slice(range.clone()).to_string();
        let replacement = format!("{new_text}{picked}{close}");
        self.replace_text_in_ranges(&[(range.clone(), replacement)], window, cx);
        // 원래 글을 그대로 고른 채 둔다(같은 글자를 또 치면 한 겹 더 감싼다)
        let start = range.start + new_text.len();
        self.set_selected_range(start..start + picked.len(), cx);
        true
    }
}
