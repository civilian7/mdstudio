// lumiStudio: 새 파일 (2026-11-05) — 보이는 줄 범위가 바뀌면 앱에 알림(MDStudio 실시간 미리보기 구간 파싱)
//! Visible-range listener.
//!
//! [`InputBaseState::set_visible_range_listener`]: the app learns the buffer-line range the last
//! layout drew (the same range as [`InputBaseState::visible_row_range`]) whenever it changes —
//! wheel scrolling, scrollbar dragging, resizing, caret auto-scroll, edits. Scrolling with the
//! scrollbar or resizing does not notify the state entity, so observing the entity alone misses
//! them. The call is deferred (it runs after the frame, never inside layout) and only when the
//! range differs from the last one reported.

use std::{ops::Range, rc::Rc};

use gpui::App;

use super::{InputBaseState, InputModeKind};

/// Called with the visible buffer-line range (end exclusive) after a frame that changed it.
pub type VisibleRangeListener = Rc<dyn Fn(Range<usize>, &mut App)>;

pub(super) struct ViewportWatch {
    listener: VisibleRangeListener,
    reported: Option<Range<usize>>,
}

impl<M: InputModeKind> InputBaseState<M> {
    /// Install (or remove) the visible-range listener. A new listener hears the range of the next
    /// frame even when it did not change.
    pub fn set_visible_range_listener(&mut self, listener: Option<VisibleRangeListener>) {
        self.viewport_watch = listener.map(|listener| ViewportWatch { listener, reported: None });
    }

    /// Reports the range of the frame just laid out (called from paint, after `last_layout` is set).
    pub(super) fn report_visible_range(&mut self, cx: &mut App) {
        let Some(range) = self.last_layout.as_ref().map(|l| l.visible_range.clone()) else { return };
        let Some(watch) = self.viewport_watch.as_mut() else { return };
        if watch.reported.as_ref() == Some(&range) {
            return;
        }
        watch.reported = Some(range.clone());
        let listener = watch.listener.clone();
        cx.defer(move |cx| listener(range, cx));
    }
}
