//! lumiStudio: 할 일 목록 상자 누르기(MDStudio 미리보기 체크 상자 토글).
//!
//! 원본은 할 일 상자를 그리기만 한다. 앱이 [`MarkdownExtensions::on_task_toggle`]로 처리기를 걸면
//! 상자를 누를 때 그 목록 항목의 **원문 바이트 시작 자리**와 지금 상태를 넘긴다. 원문을 고치는 것은 앱 몫이다.
//! 처리기는 그리기 전용(파서 설정이 아님)이라 문서를 다시 파싱하지 않는다.

use std::sync::Arc;

use gpui::{AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div};

use super::MarkdownExtensions;

/// 상자를 누르면 부른다: (목록 항목의 원문 시작 바이트, 누르기 전 체크 여부).
pub type TaskToggleFn = dyn Fn(usize, bool, &mut Window, &mut App) + Send + Sync;

impl MarkdownExtensions {
    /// 할 일 상자 누르기 처리기를 건다.
    pub fn on_task_toggle<F>(mut self, handler: F) -> Self
    where
        F: Fn(usize, bool, &mut Window, &mut App) + Send + Sync + 'static,
    {
        self.task_toggle = Some(Arc::new(handler));
        self
    }
}

/// 처리기가 있고 원문 자리를 알면 상자를 누를 수 있게 감싼다.
pub(crate) fn clickable(checkbox: impl IntoElement, extensions: &MarkdownExtensions, item_start: Option<usize>, checked: bool) -> AnyElement {
    match (extensions.task_toggle.clone(), item_start) {
        (Some(handler), Some(start)) => div()
            .id(("lumi-task-toggle", start))
            .cursor_pointer()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                handler(start, checked, window, cx);
            })
            .child(checkbox)
            .into_any_element(),
        _ => checkbox.into_any_element(),
    }
}
