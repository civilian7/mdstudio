// lumiStudio: 새 파일 (2026-11-07) — 실행 취소·다시 실행 기록이 있는가(앱 메뉴 흐림 판정)
//! Whether the input has something to undo or redo.
//!
//! Apps grey out their Undo / Redo menu items with these. They only read the
//! undo manager; nothing changes. A split pane forwards its undo to the
//! primary state (`mirror.rs`), so ask the primary state.

use super::{InputBaseState, InputModeKind};

impl<M: InputModeKind> InputBaseState<M> {
    /// There is an edit to undo (including an open, non-empty transaction).
    pub fn can_undo(&self) -> bool {
        self.undo_manager.has_undo()
    }

    /// There is an undone edit to redo.
    pub fn can_redo(&self) -> bool {
        self.undo_manager.has_redo()
    }
}
