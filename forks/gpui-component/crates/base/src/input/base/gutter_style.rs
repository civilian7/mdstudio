// lumiStudio: 새 파일 (2026-11-05) — 거터 바탕색과 좁은 줄 번호 칸(MDStudio: 거터를 본문보다 진하게, 폭을 줄임)
//! Per-editor gutter styling.
use gpui::{Context, Hsla};

use super::{InputBaseState, InputModeKind};

impl<M: InputModeKind> InputBaseState<M> {
    /// Paint the gutter in `color` instead of the theme gutter colour. `None` restores the theme.
    pub fn set_gutter_background(&mut self, color: Option<Hsla>, cx: &mut Context<Self>) {
        if self.gutter_background != color {
            self.gutter_background = color;
            cx.notify();
        }
    }

    /// Fix the minimum number of line-number digits so the gutter width does not change when a document is
    /// loaded or switched (clamped to 1..=7; `None` restores the default rule).
    pub fn set_min_line_number_digits(&mut self, digits: Option<usize>, cx: &mut Context<Self>) {
        let digits = digits.map(|d| d.clamp(1, 7));
        if self.min_line_number_digits != digits {
            self.min_line_number_digits = digits;
            cx.notify();
        }
    }

    /// Reserve only two digits (not three) for small documents' line numbers.
    pub fn set_compact_gutter(&mut self, compact: bool, cx: &mut Context<Self>) {
        if self.compact_gutter != compact {
            self.compact_gutter = compact;
            cx.notify();
        }
    }
}
