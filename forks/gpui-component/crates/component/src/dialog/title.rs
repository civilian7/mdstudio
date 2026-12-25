// lumiStudio: 수정함 (2026-10-21, 2026-11-05 제목 줄 끌기 이동 시작점) — 글자 크기 정책(UI 13 / 작은 글씨 12): 제목 text_base → text_ui(굵게는 유지), lumi_text.rs 참고
use crate::TextRoleExt as _;
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, MouseButton, ParentElement, RenderOnce,
    StyleRefinement, Styled, Window, div, relative,
};
use gpui_base::DialogTitle as BaseDialogTitle;

use crate::StyledExt as _;

/// Title element for a dialog header.
#[derive(IntoElement)]
pub struct DialogTitle {
    base: BaseDialogTitle,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl DialogTitle {
    pub fn new() -> Self {
        Self {
            base: BaseDialogTitle::new(),
            style: StyleRefinement::default(),
            children: vec![],
        }
    }
}

impl ParentElement for DialogTitle {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for DialogTitle {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for DialogTitle {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        // 제목을 누르고 끌면 대화상자가 따라 움직인다(`dialog/drag.rs`). 제목 안에 단추·입력을 넣었다면 그 요소가 누르기를 먼저 받는다.
        div()
            .cursor_move()
            .on_mouse_down(MouseButton::Left, |event, window, cx| super::begin_title_drag(event, window, cx))
            .child(
                self.base
                    .text_ui()
                    .font_semibold()
                    .line_height(relative(1.25))
                    .refine_style(&self.style)
                    .children(self.children),
            )
    }
}
