// lumiStudio: 새 파일 (2026-10-27) — 연동 편집(linked editing): 한 곳을 고치면 짝지은 다른 곳이 같은 글로 따라 바뀐다
//! Linked editing: typing, deleting or pasting inside a **primary** range is mirrored into the
//! **mirror** ranges in the same undo step.
//!
//! The app supplies a [`LinkProvider`]. It is asked for a [`LinkedEdit`] only when a single-caret
//! edit happens and no group covers the edit yet (the first keystroke of a "session"); later
//! keystrokes reuse the group, whose ranges are mapped through every edit. A group is dropped by
//! an edit that straddles one of its ranges, by undo/redo, and by replacing the whole text.
//!
//! - Every mirrored keystroke is one batch with one change per range, committed with the
//!   keystroke's intent, so a burst of them coalesces into one undo step exactly like multi-caret
//!   typing, and undo restores the single caret.
//! - [`LinkedEdit::accept`] sees the new primary text. When it refuses (a half-typed name that is
//!   empty, reserved or already taken), only the primary changes and the mirrors are **held**; the
//!   next accepted keystroke rewrites each diverged mirror with the whole primary text.
//! - Not used with several carets, a column block, history replay or silent edits. An IME composition (lumiStudio
//!   2026-11-24) finds the group when it starts, maps it through the marked text and syncs the mirrors when the
//!   composition is committed (one undo step with the commit); while composing only the primary shows the text.

use std::ops::Range;
use std::rc::Rc;

use gpui::{App, Context, Window};
use ropey::Rope;

use super::{
    InputBaseState, InputModeKind, cursor::CursorSelection, undo_manager::EditIntent,
};

/// One linked group (byte ranges in the current text, disjoint).
#[derive(Clone)]
pub struct LinkedEdit {
    /// The range the user edits.
    pub primary: Range<usize>,
    /// Ranges that follow the primary.
    pub mirrors: Vec<Range<usize>>,
    /// Whether the new primary text may be mirrored. `false` holds the mirrors.
    pub accept: Rc<dyn Fn(&str) -> bool>,
}

impl std::fmt::Debug for LinkedEdit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LinkedEdit").field("primary", &self.primary).field("mirrors", &self.mirrors).finish_non_exhaustive()
    }
}

/// Finds the group for an edit at `offset` in the text (called on the first keystroke only).
pub type LinkProvider = Rc<dyn Fn(&Rope, usize, &App) -> Option<LinkedEdit>>;

fn within(inner: &Range<usize>, outer: &Range<usize>) -> bool {
    inner.start >= outer.start && inner.end <= outer.end
}

/// Maps `r` through `edits` (ascending, disjoint, pre-edit coordinates). Edits inside `r`
/// (ends included) grow or shrink it, edits before it shift it, a straddling edit gives `None`.
fn map_range(r: &Range<usize>, edits: &[(Range<usize>, String)]) -> Option<Range<usize>> {
    let (mut before, mut inside) = (0isize, 0isize);
    for (er, text) in edits {
        let d = text.len() as isize - er.len() as isize;
        if within(er, r) {
            inside += d;
        } else if er.end <= r.start {
            before += d;
        } else if er.start >= r.end {
        } else {
            return None;
        }
    }
    let start = (r.start as isize + before).max(0) as usize;
    let end = (r.end as isize + before + inside).max(start as isize) as usize;
    Some(start..end)
}

impl<M: InputModeKind> InputBaseState<M> {
    /// Install (or remove) the provider. Clears the current group.
    pub fn set_link_provider(&mut self, provider: Option<LinkProvider>) {
        self.link_provider = provider;
        self.linked = None;
    }

    /// The current group, if a session is running.
    pub fn linked_edit(&self) -> Option<&LinkedEdit> {
        self.linked.as_ref()
    }

    /// Drop the current group.
    pub fn clear_linked_edit(&mut self) {
        self.linked = None;
    }

    /// Map the group through `edits` (ascending, pre-edit coordinates) after they were applied.
    pub(super) fn remap_linked(&mut self, edits: &[(Range<usize>, String)]) {
        let Some(g) = self.linked.take() else { return };
        let mapped = map_range(&g.primary, edits).and_then(|primary| {
            let mirrors: Option<Vec<_>> = g.mirrors.iter().map(|m| map_range(m, edits)).collect();
            Some((primary, mirrors?))
        });
        if let Some((primary, mirrors)) = mapped {
            self.linked = Some(LinkedEdit { primary, mirrors, accept: g.accept });
        }
    }

    /// lumiStudio (2026-11-24): an IME composition starts at `range`. Find the group now, while the text still has
    /// the old name (the provider cannot match the references once the primary holds composed text). Marked edits
    /// then map the group ([`Self::remap_linked`]) and the commit syncs the mirrors
    /// ([`Self::sync_linked_after_composition`]).
    pub(super) fn begin_linked_composition(&mut self, range: &Range<usize>, cx: &mut Context<Self>) {
        if self.link_provider.is_none() || self.silent_replace_text || self.replaying_history || !self.selections.is_single() {
            return;
        }
        let group_ok = |g: &LinkedEdit, len: usize| g.primary.end <= len && g.mirrors.iter().all(|m| m.end <= len);
        if !self.linked.as_ref().is_some_and(|g| within(range, &g.primary) && group_ok(g, self.text.len())) {
            let found = self.link_provider.clone().and_then(|p| p(&self.text, range.start, cx));
            self.linked = found.filter(|g| within(range, &g.primary) && group_ok(g, self.text.len()));
        }
    }

    /// lumiStudio (2026-11-24): after a composition is committed (inside its transaction, so the commit and the
    /// mirrors undo together), rewrite every mirror that differs from the primary with the primary text, unless
    /// [`LinkedEdit::accept`] holds them. The caret stays where the commit left it.
    pub(super) fn sync_linked_after_composition(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(g) = self.linked.clone() else { return };
        let len = self.text.len();
        if g.primary.end > len || g.mirrors.iter().any(|m| m.end > len) {
            self.linked = None;
            return;
        }
        let primary = self.text.slice(g.primary.clone()).to_string();
        if g.mirrors.is_empty() || !(g.accept)(&primary) {
            return;
        }
        let mut edits: Vec<(Range<usize>, String)> =
            g.mirrors.iter().filter(|m| self.text.slice((*m).clone()).to_string() != primary).map(|m| (m.clone(), primary.clone())).collect();
        if edits.is_empty() {
            return;
        }
        edits.sort_by_key(|(r, _)| r.start);
        let caret = self.cursor();
        let shift: isize = edits.iter().filter(|(r, _)| r.end <= caret).map(|(r, t)| t.len() as isize - r.len() as isize).sum();
        self.replace_text_in_ranges(&edits, window, cx);
        let at = ((caret as isize + shift).max(0) as usize).min(self.text.len());
        let id = self.selections.generate_id();
        self.selections.replace_all(vec![CursorSelection::new(id, at, at)]);
        self.update_preferred_column();
    }

    /// Single-caret edit of `range` → `new_text`: when it lies in a linked group, apply it to the
    /// primary and mirror it. Returns `true` when handled here (the caller does nothing more).
    pub(super) fn try_linked_edit(
        &mut self,
        range: &Range<usize>,
        new_text: &str,
        intent: Option<EditIntent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.link_provider.is_none()
            || self.ime_marked_range.is_some()
            || self.silent_replace_text
            || self.replaying_history
            || !self.selections.is_single()
        {
            return false;
        }
        let group_ok = |g: &LinkedEdit, len: usize| g.primary.end <= len && g.mirrors.iter().all(|m| m.end <= len);
        if !self.linked.as_ref().is_some_and(|g| within(range, &g.primary) && group_ok(g, self.text.len())) {
            let found = self.link_provider.clone().and_then(|p| p(&self.text, range.start, cx));
            self.linked = found.filter(|g| within(range, &g.primary) && group_ok(g, self.text.len()));
        }
        let Some(g) = self.linked.clone() else { return false };
        let old = self.text.slice(g.primary.clone()).to_string();
        let rel = range.start - g.primary.start..range.end - g.primary.start;
        if !old.is_char_boundary(rel.start) || !old.is_char_boundary(rel.end) {
            return false;
        }
        let mut new_primary = old.clone();
        new_primary.replace_range(rel.clone(), new_text);
        if g.mirrors.is_empty() || !(g.accept)(&new_primary) {
            // held: only the primary changes (the normal path maps the group)
            return false;
        }
        let mut edits = vec![(range.clone(), new_text.to_string())];
        for m in &g.mirrors {
            let mt = self.text.slice(m.clone()).to_string();
            if mt == old {
                edits.push((m.start + rel.start..m.start + rel.end, new_text.to_string()));
            } else {
                // diverged while held: rewrite the whole mirror
                edits.push((m.clone(), new_primary.clone()));
            }
        }
        edits.sort_by_key(|(r, _)| r.start);
        let selection_before = *self.active_selection();
        let shift_before: isize = edits
            .iter()
            .filter(|(r, _)| r.start < range.start)
            .map(|(r, t)| t.len() as isize - r.len() as isize)
            .sum();
        let intent = intent.unwrap_or_else(|| self.typing_intent(&edits, new_text));
        self.undo_manager.begin_transaction_with(intent);
        self.undo_manager.set_pending_intent(intent);
        self.replace_text_in_ranges(&edits, window, cx);
        // one caret again, at the end of what was typed in the primary
        let caret = ((range.start as isize + shift_before) as usize + new_text.len()).min(self.text.len());
        let id = self.selections.generate_id();
        self.selections.replace_all(vec![CursorSelection::new(id, caret, caret)]);
        self.update_preferred_column();
        self.undo_manager.record_selections(vec![selection_before], self.selections.iter().copied().collect());
        self.undo_manager.commit_transaction();
        true
    }
}
