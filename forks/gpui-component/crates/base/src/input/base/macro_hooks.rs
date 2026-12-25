// lumiStudio: 새 파일 (2026-11-03) — 편집기 매크로 녹화·재생 고리(SQLStudio 편집 > 매크로)
//! Hooks for keyboard-macro recording and replay.
//!
//! - [`InputBaseState::set_text_input_observer`]: the app learns every piece of text the user
//!   *typed* — a key that produced characters or a committed IME composition — exactly as the
//!   platform handed it to the input (before auto-close or skip-over). Silent replacements, history
//!   replay and compositions in progress are not reported. Edits done by actions (Enter, Paste,
//!   line commands …) also pass through the same entry; the app tells them apart by the action the
//!   keystroke resolved to.
//! - [`InputBaseState::begin_undo_group`] / [`InputBaseState::end_undo_group`]: bracket several
//!   edits (typed text and actions) into **one** undo entry. Brackets nest with the ones the edits
//!   open themselves.
//! - [`InputBaseState::type_text`]: replay a typed piece the way the platform would deliver it
//!   (auto-close, skip-over, linked editing and multi-caret typing included).

use std::rc::Rc;

use gpui::{Context, EntityInputHandler as _, Window};

use super::{InputBaseState, InputModeKind};

/// Called with the text the user typed (never empty).
pub type TextInputObserver = Rc<dyn Fn(&str)>;

impl<M: InputModeKind> InputBaseState<M> {
    /// Install (or remove) the typed-text observer.
    pub fn set_text_input_observer(&mut self, observer: Option<TextInputObserver>) {
        self.text_input_observer = observer;
    }

    /// Whether a typed-text observer is installed.
    pub fn has_text_input_observer(&self) -> bool {
        self.text_input_observer.is_some()
    }

    /// Reports `text` to the observer when it is user input (not silent, not a history replay).
    pub(super) fn notify_text_input(&self, text: &str) {
        if text.is_empty() || self.silent_replace_text || self.replaying_history {
            return;
        }
        if let Some(observer) = &self.text_input_observer {
            observer(text);
        }
    }

    /// Open an undo group: every edit until the matching [`Self::end_undo_group`] becomes one undo entry.
    pub fn begin_undo_group(&mut self) {
        self.undo_manager.begin_transaction();
    }

    /// Close the group opened by [`Self::begin_undo_group`].
    pub fn end_undo_group(&mut self) {
        self.undo_manager.commit_transaction();
    }

    /// Type `text` at the selections as if the user typed it.
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if text.is_empty() {
            return;
        }
        self.replace_text_in_range(None, text, window, cx);
    }
}
