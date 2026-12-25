// lumiStudio: 새 파일 (2026-11-03) — 편집기 모양 몇 가지: 오른쪽 안내선·현재 줄 강조 끄기·찾은 글 색(MDStudio 묶음 N)·지금 일치 색(2026-11-04)
//!
//! 원본 LumiMD 「소스 편집기」 설정 칸 가운데 포크 편집기에 없던 셋:
//! - **오른쪽 안내선**(`margin guide`): 글 영역 왼쪽에서 N 칸 자리에 세로 1px 선(고정폭 글꼴의 한 칸 = 공백 폭).
//! - **현재 줄 강조 끄기**: 테마 `editor_active_line` 색을 칠하지 않는다(기본은 칠함 — 예전과 같다).
//! - **찾은 글 색**: 찾기 일치 칠(기본은 선택색을 흐린 색)을 앱이 준 색으로.
//!
//! 상태 구조체(`state.rs`)를 건드리지 않으려고 편집기 엔터티 ID 를 열쇠로 한 전역 표에 둔다. 엔터티가 없어진 칸은
//! 그 ID 를 다시 쓰지 않으므로 남아도 해가 없고, 앱이 [`EditorState::clear_lumi_look`]로 지울 수 있다.

use std::collections::HashMap;

use gpui::{App, Context, EntityId, Global, Hsla};

use super::{EditorMode, InputBaseState};

/// 편집기 하나의 모양 설정.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    pub(crate) margin_column: Option<usize>,
    pub(crate) hide_active_line: bool,
    pub(crate) search_color: Option<Hsla>,
    /// 지금 일치 하나의 색(없으면 선택색 — 예전과 같다). 2026-11-04 MDStudio 15차 `findCurrentColor`.
    pub(crate) search_current_color: Option<Hsla>,
}

impl Default for Look {
    fn default() -> Self {
        Self { margin_column: None, hide_active_line: false, search_color: None, search_current_color: None }
    }
}

#[derive(Default)]
struct Looks(HashMap<EntityId, Look>);

impl Global for Looks {}

/// 그리기가 읽는다(없으면 기본).
pub(crate) fn look_of(id: EntityId, cx: &App) -> Look {
    cx.try_global::<Looks>().and_then(|l| l.0.get(&id).copied()).unwrap_or_default()
}

impl InputBaseState<EditorMode> {
    fn update_look(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Look)) {
        let id = cx.entity_id();
        let looks = cx.default_global::<Looks>();
        let entry = looks.0.entry(id).or_default();
        let before = *entry;
        f(entry);
        if *entry != before {
            cx.notify();
        }
    }

    /// 오른쪽 안내선 칸(`None` 이면 없음).
    pub fn set_margin_guide(&mut self, column: Option<usize>, cx: &mut Context<Self>) {
        self.update_look(cx, |l| l.margin_column = column.filter(|c| *c > 0));
    }

    /// 현재 줄 배경 강조를 칠하는가(기본 참).
    pub fn set_active_line_highlight(&mut self, on: bool, cx: &mut Context<Self>) {
        self.update_look(cx, |l| l.hide_active_line = !on);
    }

    /// 찾기 일치 색(`None` 이면 기본 — 흐린 선택색).
    pub fn set_search_match_color(&mut self, color: Option<Hsla>, cx: &mut Context<Self>) {
        self.update_look(cx, |l| l.search_color = color);
    }

    /// 찾기에서 지금 고른 일치 하나의 색(`None` 이면 기본 — 선택색).
    pub fn set_search_current_color(&mut self, color: Option<Hsla>, cx: &mut Context<Self>) {
        self.update_look(cx, |l| l.search_current_color = color);
    }

    /// 이 편집기의 모양 칸을 지운다(닫을 때).
    pub fn clear_lumi_look(&mut self, cx: &mut Context<Self>) {
        let id = cx.entity_id();
        if let Some(looks) = cx.try_global::<Looks>() {
            if looks.0.contains_key(&id) {
                cx.default_global::<Looks>().0.remove(&id);
            }
        }
    }
}

/// 공백 `columns` 칸의 폭(들여쓰기 안내선과 같은 잼 — indent.rs `measure_indent_width` 와 같은 길).
pub(crate) fn space_width(style: &gpui::TextStyle, columns: usize, window: &gpui::Window) -> gpui::Pixels {
    let font_size = style.font_size.to_pixels(window.rem_size());
    window
        .text_system()
        .shape_line(
            gpui::SharedString::from(" ".repeat(columns)),
            font_size,
            &[gpui::TextRun { len: columns, font: style.font(), color: Hsla::default(), background_color: None, strikethrough: None, underline: None }],
            None,
        )
        .width
}

/// 안내선 x(글 영역 왼쪽 기준): 공백 `tab_size` 칸 폭이 `indent_width` 일 때 `column` 칸.
pub(crate) fn margin_x(indent_width: gpui::Pixels, tab_size: usize, column: usize) -> gpui::Pixels {
    indent_width * (column as f32 / tab_size.max(1) as f32)
}

#[cfg(test)]
mod tests {
    use gpui::px;

    use super::*;

    #[test]
    fn margin_column_scales_by_space_width() {
        assert_eq!(margin_x(px(32.), 4, 80), px(640.));
        assert_eq!(margin_x(px(16.), 2, 100), px(800.));
        assert_eq!(Look::default().margin_column, None);
    }
}
