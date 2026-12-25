// lumiStudio: 수정함 (2026-11-14) — UI 글꼴 13px 통일: 편집기 팝오버 바탕 글자 text_small → text_ui(코드 블록은 그대로)
// lumiStudio: 수정함 (2026-10-22) — 진단 카드 모듈(diagnostic_card.rs)
// lumiStudio: 수정함 (2026-10-21) — 글자 크기 정책(UI 13 / 작은 글씨 12): 편집기 팝오버 text_xs/11px → text_small(UI 글꼴, 코드 블록은 고정폭), lumi_text.rs 참고
use crate::TextRoleExt as _;
mod caret_anchored;
mod code_action_menu;
mod completion_menu;
// lumiStudio: 진단 카드(새 파일)
mod diagnostic_card;
mod diagnostic_popover;
mod hover_popover;

pub(crate) use caret_anchored::*;
pub(crate) use code_action_menu::*;
pub(crate) use completion_menu::*;
pub(crate) use diagnostic_popover::*;
pub(crate) use hover_popover::*;

use gpui::{
    App, Div, ElementId, InteractiveElement as _, SharedString, Stateful, StyleRefinement,
    Styled as _, Window, div, rems,
};

use crate::{
    ActiveTheme, ThemeStyled as _,
    text::{TextView, TextViewStyle},
};

pub(super) fn render_markdown(
    id: impl Into<ElementId>,
    markdown: impl Into<SharedString>,
    _: &mut Window,
    cx: &mut App,
) -> TextView {
    TextView::markdown(id, markdown)
        .style(
            TextViewStyle::default()
                .paragraph_gap(rems(0.5))
                .heading_font_size(|level, rem_size| match level {
                    1..=3 => rem_size * 1,
                    4 => rem_size * 0.9,
                    _ => rem_size * 0.8,
                })
                .code_block(
                    StyleRefinement::default()
                        .bg(cx.theme().transparent)
                        .p_0()
                        .text_small(),
                ),
        )
        .selectable(true)
}

pub(super) fn editor_popover(id: impl Into<ElementId>, cx: &App) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .occlude()
        .popover_style(cx)
        .shadow_md()
        .font_family(cx.theme().font_family.clone())
        .text_ui()
        .p_1()
}
