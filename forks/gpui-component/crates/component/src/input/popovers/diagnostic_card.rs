// lumiStudio: 새 파일 (2026-10-22) — 진단 마우스 카드(VS Code 호버 카드): 심각도 아이콘·메시지·출처/규칙·빠른 수정·문제 보기
//! 진단 카드 내용. [`super::DiagnosticPopover`]가 [`super::Popover`] 안에 그린다.
//!
//! ```text
//! ⓧ 메시지 (여러 줄 가능)
//!   SQL 검사 · eq-null
//! ─────────────────────────────
//! 💡 IS NULL 로 바꾸기   → 문제 보기 F8
//! ─────────────────────────────
//! (같은 자리의 마우스 설명, merge_hover 일 때)
//! ```
//!
//! 빠른 수정은 편집기의 코드 동작 공급자(`Lsp::code_action_providers`)에게 진단 범위로 물어 받는다(카드가 뜰 때 한 번).

use std::rc::Rc;

use gpui::{
    AnyElement, App, Entity, Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    SharedString, Styled as _, Window, div,
};
use gpui_base::input::{CodeActionItem, DiagnosticCardOptions, DiagnosticEntry, DiagnosticSeverity};

use crate::{
    ActiveTheme as _, Icon, Sizable as _, TextRoleExt as _, h_flex,
    input::{EditorState, popovers::render_markdown},
    v_flex,
};

/// 카드에 넣을 것.
pub(crate) struct DiagnosticCardContent {
    pub entry: Rc<DiagnosticEntry>,
    pub options: DiagnosticCardOptions,
    pub actions: Vec<CodeActionItem>,
    /// 같은 자리 마우스 설명(마크다운).
    pub hover: Option<SharedString>,
}

fn severity_icon(s: DiagnosticSeverity) -> gpui_kit_assets::IconName {
    use gpui_kit_assets::IconName as L;
    match s {
        DiagnosticSeverity::Error => L::CircleX,
        DiagnosticSeverity::Warning => L::TriangleAlert,
        DiagnosticSeverity::Info => L::Info,
        DiagnosticSeverity::Hint => L::Lightbulb,
    }
}

/// 출처·규칙 줄 기본값: `source(code)`, 하나만 있으면 그것.
fn default_describe(entry: &DiagnosticEntry) -> Option<SharedString> {
    match (&entry.source, &entry.code) {
        (Some(s), Some(c)) => Some(format!("{s}({c})").into()),
        (Some(s), None) => Some(s.clone()),
        (None, Some(c)) => Some(c.clone()),
        (None, None) => None,
    }
}

/// 마우스 설명 → 마크다운 글.
pub(crate) fn hover_markdown(hover: &lsp_types::Hover) -> String {
    match hover.contents.clone() {
        lsp_types::HoverContents::Scalar(lsp_types::MarkedString::String(s)) => s,
        lsp_types::HoverContents::Scalar(lsp_types::MarkedString::LanguageString(ls)) => ls.value,
        lsp_types::HoverContents::Array(arr) => arr
            .into_iter()
            .map(|item| match item {
                lsp_types::MarkedString::String(s) => s,
                lsp_types::MarkedString::LanguageString(ls) => ls.value,
            })
            .collect::<Vec<_>>()
            .join("\n\n"),
        lsp_types::HoverContents::Markup(m) => m.value,
    }
}

/// 링크 한 줄(아이콘 + 이름 + 단축키 글). 누르면 `on_click`.
fn link(
    id: impl Into<gpui::ElementId>,
    icon: gpui_kit_assets::IconName,
    label: SharedString,
    shortcut: Option<SharedString>,
    accent: Hsla,
    muted: Hsla,
    hover_bg: Hsla,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    h_flex()
        .id(id)
        .gap_1()
        .px_1()
        .py_0p5()
        .items_center()
        .cursor_pointer()
        .text_color(accent)
        .hover(move |s| s.bg(hover_bg))
        .child(Icon::new(icon).xsmall())
        .child(label)
        .when_some(shortcut, |el, k| el.child(div().text_color(muted).child(k)))
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            on_click(window, cx);
        })
        .into_any_element()
}

use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;

/// 카드 본문을 만든다.
pub(crate) fn render_card(state: Entity<EditorState>, content: &DiagnosticCardContent, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme();
    let (muted, border, accent, hover_bg) = (theme.muted_foreground, theme.border, theme.link, theme.list_hover);
    let entry = content.entry.clone();
    let color = crate::highlighter::diagnostic_foreground(entry.severity, cx);
    let describe = match &content.options.describe {
        Some(f) => f(&entry.diagnostic),
        None => default_describe(&entry),
    };

    let head = h_flex()
        .items_start()
        .gap_1p5()
        .px_1()
        .py_0p5()
        .child(div().pt_0p5().flex_none().text_color(color).child(Icon::new(severity_icon(entry.severity)).small()))
        .child(
            v_flex()
                .min_w_0()
                .gap_0p5()
                .child(div().text_ui().child(render_markdown("diagnostic-message", entry.message.clone(), window, cx)))
                .when_some(describe, |el, d| el.child(div().text_small().text_color(muted).child(d))),
        );

    // 빠른 수정 + 문제 보기
    let mut links: Vec<AnyElement> = Vec::new();
    for (i, item) in content.actions.iter().enumerate() {
        let item = item.clone();
        let state = state.clone();
        links.push(link(
            ("diagnostic-fix", i),
            gpui_kit_assets::IconName::Lightbulb,
            item.action.title.clone().into(),
            None,
            accent,
            muted,
            hover_bg,
            move |window, cx| {
                state.update(cx, |s, cx| {
                    s.clear_diagnostic_popover(cx);
                    s.perform_code_action(&item, window, cx);
                });
            },
        ));
    }
    if let Some((label, key, handler)) = content.options.view_problem.clone() {
        let entry = entry.clone();
        let state = state.clone();
        links.push(link(
            "diagnostic-view",
            gpui_kit_assets::IconName::ArrowRight,
            label,
            key,
            accent,
            muted,
            hover_bg,
            move |window, cx| {
                state.update(cx, |s, cx| s.clear_diagnostic_popover(cx));
                handler(&entry, window, cx);
            },
        ));
    }

    // 마우스가 카드 위에 있으면 닫기 예약을 취소하고, 떠나면 다시 예약한다(밑줄에서 카드로 옮기는 사이 사라지지 않게)
    let hover_state = state.clone();
    v_flex()
        .id("diagnostic-card")
        .min_w_0()
        .on_hover(move |hovered, _, cx| {
            let hovered = *hovered;
            hover_state.update(cx, |s, cx| s.set_diagnostic_card_hovered(hovered, cx));
        })
        .child(head)
        .when(!links.is_empty(), |el| {
            el.child(
                h_flex()
                    .mt_1()
                    .pt_0p5()
                    .border_t_1()
                    .border_color(border)
                    .flex_wrap()
                    .gap_x_2()
                    .text_small()
                    .when_some(content.options.quick_fix_label.clone().filter(|_| !content.actions.is_empty()), |el, l| {
                        el.child(div().px_1().text_color(muted).child(l))
                    })
                    .children(links),
            )
        })
        .when_some(content.hover.clone(), |el, md| {
            el.child(
                div()
                    .mt_1()
                    .pt_1()
                    .px_1()
                    .border_t_1()
                    .border_color(border)
                    .child(render_markdown("diagnostic-hover", md, window, cx)),
            )
        })
        .into_any_element()
}
