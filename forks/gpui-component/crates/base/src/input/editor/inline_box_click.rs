// lumiStudio: 새 파일 (2026-11-06, MDStudio 실시간 미리보기 3단계) — 누를 수 있는 줄 안 덧그림 칸(conceal.rs `InlineBox`)
//! Clickable inline boxes.
//!
//! Inline boxes ([`InlineBox`]) normally don't take the mouse: a press on one lands on the line
//! (the caret goes to the range edge and reveals the source). A box made with
//! [`InlineBox::with_click`] takes the left press instead when the editor has a handler
//! ([`InputBaseState::set_inline_box_click_handler`]) — Markdown live preview toggles a task box
//! (`[ ]` ↔ `[x]`) that way without moving the caret (same idea as the gutter bookmark press,
//! bookmark_click.rs).
//!
//! - Only boxes the last frame painted can be pressed (their window rectangles are kept at prepaint).
//! - Left button only; Alt is left to multiple carets / column blocks. Double presses come as
//!   `click_count` 2 — the handler decides.
//! - The handler runs after the editor update ends (`window.defer`): it may edit this editor.
//! - Without a handler, or on a box without `with_click`, the press behaves as before.

use std::{ops::Range, rc::Rc};

use gpui::{App, Bounds, Context, Modifiers, MouseButton, MouseDownEvent, Pixels, Point, Window};

use super::{InlineBox, InputBaseState, InputModeKind};

/// A press on a clickable inline box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineBoxClick {
    /// The box's app tag.
    pub id: u64,
    /// The box's source range (as now — moved by edits).
    pub range: Range<usize>,
    pub modifiers: Modifiers,
    pub click_count: usize,
}

/// Runs after a press on a clickable inline box (after the editor update ends).
pub type InlineBoxClickHandler = Rc<dyn Fn(&InlineBoxClick, &mut Window, &mut App)>;

impl<M: InputModeKind> InputBaseState<M> {
    /// lumiStudio: handler for presses on clickable inline boxes (`None` = boxes don't take the mouse).
    pub fn set_inline_box_click_handler(&mut self, handler: Option<InlineBoxClickHandler>) {
        self.display_map.concealed.box_click = handler;
    }

    /// lumiStudio: is a press handler set?
    pub fn has_inline_box_click_handler(&self) -> bool {
        self.display_map.concealed.box_click.is_some()
    }

    /// lumiStudio: the clickable box the last frame painted under `position` (window coordinates).
    pub fn clickable_inline_box_at(&self, position: Point<Pixels>) -> Option<InlineBox> {
        self.display_map.concealed.box_rects.iter().find(|(_, r)| r.contains(&position)).map(|(b, _)| b.clone())
    }

    /// lumiStudio: window rectangle of a painted clickable box by its source start (UI tests send real mouse events there).
    pub fn clickable_inline_box_bounds(&self, range_start: usize) -> Option<Bounds<Pixels>> {
        self.display_map.concealed.box_rects.iter().find(|(b, _)| b.range.start == range_start).map(|(_, r)| *r)
    }

    /// lumiStudio: a press on a clickable box was handled (the rest of the press is skipped).
    pub(crate) fn handle_inline_box_press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if event.button != MouseButton::Left || event.modifiers.alt {
            return false;
        }
        let Some(handler) = self.display_map.concealed.box_click.clone() else { return false };
        let Some(b) = self.clickable_inline_box_at(event.position) else { return false };
        let click = InlineBoxClick { id: b.id, range: b.range, modifiers: event.modifiers, click_count: event.click_count };
        // 앱 처리기가 이 편집기를 고칠 수 있으니 지금 갱신이 끝난 뒤에 부른다
        window.defer(cx, move |window, cx| handler(&click, window, cx));
        cx.stop_propagation();
        true
    }
}

#[cfg(test)]
#[path = "inline_box_click_tests.rs"]
mod inline_box_click_tests;
