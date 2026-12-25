// lumiStudio: 새 파일 (2026-10-30) — 편집기 나누기: 같은 문서를 두 상태(칸)로 보이고 한쪽 편집을 다른 쪽에 미러링한다
// lumiStudio: 수정 (2026-11-04, MDStudio 9차 G) — 두 칸이 다른 창에 있어도 되게: 상대 칸 작업은 그 칸의 창으로 연다(`peer_window`)
//! Split editor panes: one document shown by two [`InputBaseState`]s.
//!
//! The fork's state owns text, history and view together, so a split is built from two states
//! (docs/49 option A1): the **primary** owns the document history, the **secondary** is a second
//! view of the same text. Every edit either state applies is mirrored to the other one:
//!
//! - All text changes of a multi-line editor go through `replace_text_in_ranges` (typing, paste,
//!   commands, `set_value`, history replay) or `replace_and_mark_text_in_range` (IME composition).
//!   Both call [`InputBaseState::split_after_edit`] with the edit as `(pre-edit byte range, new
//!   text)` pairs, which applies the same edits to the peer.
//! - The receiving state keeps its own carets, column block, folds and scroll anchor: carets map
//!   through the edits (`map_offset`), the top visible line stays on screen, its own folds,
//!   bookmarks, diagnostics and lenses follow by the code that already moves them with edits.
//! - **One history.** An edit made in the secondary is recorded in the primary (with the
//!   secondary's carets, so undo puts the caret back where it was typed). The secondary's
//!   undo/redo is forwarded to the primary ([`InputBaseState::split_forward_replay`]); the replayed
//!   edits come back to the secondary and its carets go to the restored selection.
//! - An IME composition in the secondary is bracketed in the primary as one transaction, so the
//!   whole composition is one undo step there too.
//! - Only the edited pane emits [`InputEvent::Change`](super::InputEvent) — the primary also
//!   emits it for an edit typed in the secondary (the primary is "the document"), the secondary
//!   never emits it for a mirrored edit.
//! - A mismatch after mirroring (a text path that bypassed the hooks) is repaired by copying the
//!   primary's text into the secondary, with a log line.
//! - **Panes in different windows** (MDStudio "move the editor to a new window"): set the peer's
//!   window with [`InputBaseState::set_split_peer_window`] on both panes. Every call into the peer
//!   (mirrored edits, forwarded undo/redo) then runs inside the peer's own window update, so the
//!   peer's scroll, IME and invalidation use its window and not the one the edit came from.

use std::ops::Range;

use gpui::{AnyWindowHandle, App, Context, Entity, Pixels, Point, WeakEntity, Window, px};

use super::{
    InputBaseState, InputModeKind, column_select::BlockCell, cursor::CursorSelection,
    line_ops::map_offset, undo_manager::EditIntent,
};

/// Which side of a split a state is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitRole {
    /// Owns the document history (the editor the app created first).
    Primary,
    /// The second view; its undo/redo is forwarded to the primary.
    Secondary,
}

/// The link from one pane to its peer (kept in the state as `split_link`).
pub(crate) struct SplitLink<M: InputModeKind> {
    peer: WeakEntity<InputBaseState<M>>,
    role: SplitRole,
    /// Set while this state applies an edit mirrored from the peer, so it is not sent back.
    applying: bool,
    /// Primary only: while replaying history for the secondary, the edits are collected here
    /// instead of being sent (the secondary is the one asking and is busy).
    collect: Option<Vec<Vec<(Range<usize>, String)>>>,
    /// Primary only: a history bracket opened because the secondary had one open (IME, multi-caret).
    bracket_open: bool,
    /// Primary only: the open bracket already holds a committed (non-composing) edit.
    bracket_committed: bool,
    /// The window the peer lives in, when it is not this pane's window.
    peer_window: Option<AnyWindowHandle>,
}

/// Runs `f` on the peer inside the peer's window (its own window when `peer_window` is another
/// window, else the caller's). `None` when the peer or its window is gone.
fn on_peer<M: InputModeKind, R>(
    peer: &WeakEntity<InputBaseState<M>>,
    peer_window: Option<AnyWindowHandle>,
    window: &mut Window,
    cx: &mut App,
    f: impl FnOnce(&mut InputBaseState<M>, &mut Window, &mut Context<InputBaseState<M>>) -> R,
) -> Option<R> {
    match peer_window.filter(|h| *h != window.window_handle()) {
        Some(h) => h.update(cx, |_, w, cx| peer.update(cx, |p, cx| f(p, w, cx)).ok()).ok().flatten(),
        None => peer.update(cx, |p, cx| f(p, window, cx)).ok(),
    }
}

/// The view a pane shows: carets, scroll position and folds. Used to move the working pane's view
/// into the primary when a split is closed.
#[derive(Clone, Debug)]
pub struct SplitPaneView {
    /// Selections as `(start, end, reversed)` byte ranges, the active one last.
    pub selections: Vec<(usize, usize, bool)>,
    /// Scroll offset of the viewport.
    pub scroll_offset: Point<Pixels>,
    /// Start lines of the folded ranges.
    pub folded_lines: Vec<usize>,
}

impl<M: InputModeKind> InputBaseState<M> {
    // ---------------------------------------------------------------- public API

    /// Links two editors into split panes of one document. `secondary` takes the text, the carets,
    /// the scroll position and the folds of `primary`; its own history is dropped. From now on an
    /// edit in either pane appears in the other at once and the history is the primary's.
    pub fn link_split_panes(
        primary: &Entity<Self>,
        secondary: &Entity<Self>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if primary == secondary {
            return;
        }
        let text = primary.read(cx).text.to_string();
        let view = primary.read(cx).split_pane_view();
        secondary.update(cx, |s, cx| {
            s.split_link = None;
            s.set_value(text.clone(), window, cx);
            s.restore_split_pane_view(&view, cx);
            s.split_link = Some(SplitLink {
                peer: primary.downgrade(),
                role: SplitRole::Secondary,
                applying: false,
                collect: None,
                bracket_open: false,
                bracket_committed: false,
                peer_window: None,
            });
        });
        primary.update(cx, |p, _| {
            p.split_link = Some(SplitLink {
                peer: secondary.downgrade(),
                role: SplitRole::Primary,
                applying: false,
                collect: None,
                bracket_open: false,
                bracket_committed: false,
                peer_window: None,
            });
        });
    }

    /// Ends the split for this state (the app calls it on both panes). An open history bracket
    /// opened for the peer is committed.
    pub fn unlink_split_pane(&mut self) {
        if let Some(link) = self.split_link.take()
            && link.bracket_open
        {
            self.undo_manager.commit_transaction();
        }
    }

    /// Tells this pane which window its peer is drawn in (`None` = the same window). Call it on
    /// both panes after [`link_split_panes`](Self::link_split_panes) when they live in different
    /// windows.
    pub fn set_split_peer_window(&mut self, window: Option<AnyWindowHandle>) {
        if let Some(link) = self.split_link.as_mut() {
            link.peer_window = window;
        }
    }

    /// This state's side of a split, `None` when not split.
    pub fn split_role(&self) -> Option<SplitRole> {
        self.split_link.as_ref().map(|l| l.role)
    }

    /// Carets, scroll position and folds of this pane.
    pub fn split_pane_view(&self) -> SplitPaneView {
        SplitPaneView {
            selections: self
                .selections
                .iter()
                .map(|s| (s.start, s.end, s.reversed))
                .collect(),
            scroll_offset: self
                .deferred_scroll_offset
                .unwrap_or_else(|| self.scroll_handle.offset()),
            folded_lines: self
                .display_map
                .folded_ranges()
                .iter()
                .map(|f| f.start_line)
                .collect(),
        }
    }

    /// Shows `view` in this pane (same text assumed; offsets are clamped).
    pub fn restore_split_pane_view(&mut self, view: &SplitPaneView, cx: &mut Context<Self>) {
        let len = self.text.len();
        if !view.selections.is_empty() {
            let mut sels = Vec::with_capacity(view.selections.len());
            for &(start, end, reversed) in &view.selections {
                let mut s = CursorSelection::new(self.selections.generate_id(), start.min(len), end.min(len));
                s.reversed = reversed && start != end;
                sels.push(s);
            }
            self.selections.replace_all(sels);
            self.selections.merge_overlapping();
        }
        self.column_block = None;
        self.display_map.clear_folds();
        for &line in &view.folded_lines {
            if self.display_map.is_fold_candidate(line) {
                self.display_map.set_folded(line, true);
            }
        }
        self.deferred_scroll_offset = Some(view.scroll_offset);
        cx.notify();
    }

    // ---------------------------------------------------------------- hooks (state.rs)

    /// Hook: an edit was applied to this state. `edits` are `(pre-edit byte range, new text)`,
    /// disjoint, any order; `selections_before` are this state's carets before the edit.
    pub(super) fn split_after_edit(
        &mut self,
        edits: &[(Range<usize>, &str)],
        selections_before: &[CursorSelection],
        intent: Option<EditIntent>,
        composing: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(link) = self.split_link.as_mut() else {
            return;
        };
        if link.applying || edits.is_empty() {
            return;
        }
        let owned: Vec<(Range<usize>, String)> =
            edits.iter().map(|(r, t)| (r.clone(), t.to_string())).collect();
        if let Some(collect) = link.collect.as_mut() {
            collect.push(owned);
            return;
        }
        let role = link.role;
        let peer = link.peer.clone();
        let peer_window = link.peer_window;
        // The primary edits on its own: a bracket opened for the secondary ends first.
        let close_bracket = role == SplitRole::Primary && link.bracket_open;
        if close_bracket {
            link.bracket_open = false;
            self.undo_manager.commit_transaction();
        }
        let sender_open = self.undo_manager.has_open_transaction();
        let my_len = self.text.len();
        let applied = on_peer(&peer, peer_window, window, cx, |peer, window, cx| {
            match role {
                // Primary → secondary: a plain view update, no history.
                SplitRole::Primary => peer.apply_split_edits(&owned, None, false, window, cx),
                // Secondary → primary: recorded in the document history with the typing carets.
                SplitRole::Secondary => peer.apply_split_edits(
                    &owned,
                    Some(SplitRecord {
                        selections: selections_before,
                        intent,
                        sender_open,
                        composing,
                    }),
                    !composing,
                    window,
                    cx,
                ),
            }
            peer.text.len()
        });
        match applied {
            Some(peer_len) if peer_len != my_len => self.split_resync(window, cx),
            Some(_) => {}
            // The peer is gone: this pane stands alone again.
            None => self.split_link = None,
        }
    }

    /// Hook: undo/redo in the secondary is forwarded to the primary. `true` when handled.
    pub(super) fn split_forward_replay(
        &mut self,
        undo: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(link) = self.split_link.as_ref() else {
            return false;
        };
        if link.role != SplitRole::Secondary {
            return false;
        }
        let peer = link.peer.clone();
        let peer_window = link.peer_window;
        let Some(result) = on_peer(&peer, peer_window, window, cx, |p, window, cx| p.replay_for_peer(undo, window, cx)) else {

            self.split_link = None;
            return false;
        };
        let Some((batches, restored)) = result else {
            return true;
        };
        for batch in &batches {
            self.apply_split_edits(batch, None, false, window, cx);
        }
        let len = self.text.len();
        if !restored.is_empty() {
            let sels: Vec<CursorSelection> = restored
                .into_iter()
                .map(|(start, end, reversed)| {
                    let mut s = CursorSelection::new(self.selections.generate_id(), start.min(len), end.min(len));
                    s.reversed = reversed && start != end;
                    s
                })
                .collect();
            self.selections.replace_all(sels);
            self.selections.merge_overlapping();
        }
        self.column_block = None;
        self.update_preferred_column();
        // The text changed by the document's history: the secondary reports it like an edit of its own
        // would not (the primary already emitted `Change` for the replay).
        cx.notify();
        let primary_len = peer.upgrade().map(|p| p.read(cx).text.len());
        if primary_len.is_some_and(|l| l != len) {
            self.split_resync(window, cx);
        }
        true
    }

    // ---------------------------------------------------------------- internals

    /// Primary: replays history for the secondary. Returns the replayed edit batches and the
    /// selections the history restored (for the secondary's carets); the primary keeps its own
    /// carets, mapped through the replay.
    #[allow(clippy::type_complexity)]
    fn replay_for_peer(
        &mut self,
        undo: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(Vec<Vec<(Range<usize>, String)>>, Vec<(usize, usize, bool)>)> {
        let link = self.split_link.as_mut()?;
        let close_bracket = std::mem::replace(&mut link.bracket_open, false);
        link.collect = Some(Vec::new());
        if close_bracket {
            self.undo_manager.commit_transaction();
        }
        let saved: Vec<CursorSelection> = self.selections.iter().copied().collect();
        if undo {
            self.undo(&super::state::Undo, window, cx);
        } else {
            self.redo(&super::state::Redo, window, cx);
        }
        let batches = self
            .split_link
            .as_mut()
            .and_then(|l| l.collect.take())
            .unwrap_or_default();
        if batches.is_empty() {
            return None;
        }
        let restored: Vec<(usize, usize, bool)> = self
            .selections
            .iter()
            .map(|s| (s.start, s.end, s.reversed))
            .collect();
        // The primary's own carets stay where they were, carried through the replayed edits.
        let len = self.text.len();
        let mapped: Vec<CursorSelection> = saved
            .into_iter()
            .map(|mut s| {
                for batch in &batches {
                    s.start = map_offset(s.start, batch);
                    s.end = map_offset(s.end, batch);
                }
                s.start = s.start.min(len);
                s.end = s.end.min(len);
                s.column_anchor = None;
                s
            })
            .collect();
        self.selections.replace_all(mapped);
        self.selections.merge_overlapping();
        cx.notify();
        Some((batches, restored))
    }

    /// Applies edits mirrored from the peer (`edits` in this state's pre-edit coordinates).
    fn apply_split_edits(
        &mut self,
        edits: &[(Range<usize>, String)],
        record: Option<SplitRecord<'_>>,
        emit: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if edits.is_empty() {
            return;
        }
        if let Some(link) = self.split_link.as_mut() {
            link.applying = true;
        }
        let saved: Vec<CursorSelection> = self.selections.iter().copied().collect();
        let block = self.current_column_block().map(|b| (b.anchor, b.head));
        let anchor = self.split_scroll_anchor();

        let was_ignoring = self.undo_manager.is_ignoring();
        match &record {
            Some(rec) => {
                // Mirror the sender's history bracket (IME composition, multi-caret typing).
                // A new composition after a committed one is a new bracket (one undo per syllable run).
                if let Some(link) = self.split_link.as_mut() {
                    let ends = link.bracket_open
                        && (!rec.sender_open || (rec.composing && link.bracket_committed));
                    if ends {
                        link.bracket_open = false;
                    }
                    let begins = rec.sender_open && !link.bracket_open;
                    if begins {
                        link.bracket_open = true;
                        link.bracket_committed = false;
                    }
                    if !rec.composing && link.bracket_open {
                        link.bracket_committed = true;
                    }
                    if ends {
                        self.undo_manager.commit_transaction();
                    }
                    if begins {
                        self.undo_manager
                            .begin_transaction_with(rec.intent.unwrap_or(EditIntent::Atomic));
                    }
                }
                // Record with the sender's carets: undo puts the caret where it was typed.
                let sels: Vec<CursorSelection> = rec
                    .selections
                    .iter()
                    .map(|s| {
                        let mut c = *s;
                        c.id = self.selections.generate_id();
                        c
                    })
                    .collect();
                if !sels.is_empty() {
                    self.selections.replace_all(sels);
                }
                if let Some(intent) = rec.intent {
                    self.undo_manager.set_pending_intent(intent);
                }
            }
            None => self.undo_manager.set_ignoring(true),
        }
        let (was_emit, was_silent) = (self.emit_events, self.silent_replace_text);
        self.emit_events = emit;
        self.silent_replace_text = true;
        self.with_edits_allowed(|this| this.replace_text_in_ranges(edits, window, cx));
        self.emit_events = was_emit;
        self.silent_replace_text = was_silent;
        if record.is_none() {
            self.undo_manager.set_ignoring(was_ignoring);
        }

        // Carets of this pane move with the text around them.
        let len = self.text.len();
        let mapped: Vec<CursorSelection> = saved
            .iter()
            .map(|s| {
                let mut c = *s;
                c.start = map_offset(s.start, edits).min(len);
                c.end = map_offset(s.end, edits).min(len);
                c.column_anchor = None;
                c
            })
            .collect();
        let first = mapped.iter().map(|s| s.start).min();
        let last = mapped.iter().map(|s| s.start).max();
        self.selections.replace_all(mapped);
        self.selections.merge_overlapping();
        // A column block keeps its columns; its rows are found again from its first and last caret.
        if let (Some((a, h)), Some(top), Some(bottom)) = (block, first, last) {
            let top = self.block_cell_at(top).row;
            let bottom = self.block_cell_at(bottom).row;
            let (ar, hr) = if a.row <= h.row { (top, bottom) } else { (bottom, top) };
            self.set_column_block(BlockCell { row: ar, col: a.col }, BlockCell { row: hr, col: h.col }, false, cx);
        }
        self.split_restore_scroll_anchor(anchor, edits);

        if let Some(link) = self.split_link.as_mut() {
            link.applying = false;
        }
        cx.notify();
    }

    /// The text offset at the top of the viewport, the display row it was on and the scroll offset.
    fn split_scroll_anchor(&self) -> Option<(usize, usize, Point<Pixels>, Pixels)> {
        let line_height = self.last_layout.as_ref()?.line_height;
        if line_height <= px(0.) {
            return None;
        }
        let offset = self
            .deferred_scroll_offset
            .unwrap_or_else(|| self.scroll_handle.offset());
        let rows = self.display_map.display_row_count().max(1);
        let top = ((-offset.y / line_height).floor().max(0.) as usize).min(rows - 1);
        let text_offset = self.display_map.display_row_column_to_offset(top, 0);
        Some((text_offset, top, offset, line_height))
    }

    /// Keeps the line that was at the top of the viewport at the top after edits above it.
    fn split_restore_scroll_anchor(
        &mut self,
        anchor: Option<(usize, usize, Point<Pixels>, Pixels)>,
        edits: &[(Range<usize>, String)],
    ) {
        let Some((text_offset, top, offset, line_height)) = anchor else {
            return;
        };
        let moved = map_offset(text_offset, edits).min(self.text.len());
        let point = self.display_map.offset_to_wrap_display_point(moved);
        let row = self
            .display_map
            .wrap_row_to_display_row(point.row)
            .unwrap_or_else(|| self.display_map.nearest_visible_display_row(point.row));
        if row == top {
            return;
        }
        let y = offset.y - line_height * (row as f32 - top as f32);
        let y = if y > px(0.) { px(0.) } else { y };
        self.deferred_scroll_offset = Some(Point::new(offset.x, y));
    }

    /// Repairs a pane that no longer has the document's text: the secondary takes the primary's.
    fn split_resync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(link) = self.split_link.as_ref() else {
            return;
        };
        let (weak, role, peer_window) = (link.peer.clone(), link.role, link.peer_window);
        let Some(peer) = weak.upgrade() else {
            return;
        };
        tracing::error!("split editor panes diverged; the secondary pane is reloaded from the primary");
        match role {
            SplitRole::Secondary => {
                let text = peer.read(cx).text.to_string();
                let edit = vec![(0..self.text.len(), text)];
                self.apply_split_edits(&edit, None, false, window, cx);
            }
            SplitRole::Primary => {
                let text = self.text.to_string();
                on_peer(&weak, peer_window, window, cx, |s, window, cx| {
                    let edit = vec![(0..s.text.len(), text)];
                    s.apply_split_edits(&edit, None, false, window, cx);
                });
            }
        }
    }
}

/// How the primary records an edit typed in the secondary.
struct SplitRecord<'a> {
    selections: &'a [CursorSelection],
    intent: Option<EditIntent>,
    /// The secondary had a history bracket open (IME composition, multi-caret typing).
    sender_open: bool,
    /// The edit is an IME composition step (not a commit).
    composing: bool,
}
