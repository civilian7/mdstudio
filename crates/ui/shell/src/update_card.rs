//! 새 버전 알림 카드(공용): 창 오른쪽 위에 뜨는 카드 — 주색 그라데이션 머리(앱 아이콘·"새 버전이 있습니다"·`현재 → 새` 알약),
//! 업데이트 내용(Markdown, 스크롤), [릴리스 노트 전체 보기] 링크, 아래 **같은 크기 세 단추 `[업데이트] [보류] [건너뛰기]`**(2026-11-24 사용자 지시).
//!
//! - 셸은 업데이트를 모른다: 버전·노트와 [업데이트]·[건너뛰기]가 하는 일은 앱이 [`UpdateCard`]로 준다(SQLStudio `update/card.rs`,
//!   MDStudio `ext/update_ui.rs`). 단추 글자는 셸이 정한다(앱마다 같게).
//! - [업데이트]: 앱이 준 일(자동 설치, 못 하면 릴리스 페이지 열기). 없으면 흐림.
//! - [보류]: 카드만 닫는다. 앱이 [`crate::set_update_available`]로 알렸으면 제목 표시줄 버전 칩이 계속 깜빡여 다시 열 수 있다.
//! - [건너뛰기]: 이 판을 건너뛴다(앱이 준 일). 이미 건너뛴 판이면(일 없음) 흐림.
//! - 처음 초점은 카드 자체(Enter 로 어떤 단추도 눌리지 않는다). Esc 는 보류.
//! - 노트의 링크는 열지 않는다(앱이 정화한 글을 준다 — 두 겹으로 막음). 전체 보기는 앱이 주는 처리기로만.

use std::rc::Rc;

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::text::{TextView, TextViewState};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout;

/// 단추 처리기.
pub type CardAction = Rc<dyn Fn(&mut Window, &mut App)>;

/// 카드 재료.
#[derive(Clone)]
pub struct UpdateCard {
    /// 지금 버전(`v` 없이, 예: `0.13.0`).
    pub current: SharedString,
    /// 새 버전.
    pub new: SharedString,
    /// 업데이트 내용(Markdown, 앱이 정화한 글). 없으면 칸을 그리지 않는다.
    pub notes_md: Option<String>,
    /// 노트 아래 [릴리스 노트 전체 보기] 링크가 하는 일(릴리스 페이지·변경 내용 주소 열기). 글자는 셸이 정한다 — 저장소가
    /// GitHub 이든 사내 서버든 같은 말(2026-11-24 사용자 지적: "GitHub 고정 방식은 아님").
    pub full_notes: Option<CardAction>,
    /// [업데이트]가 하는 일(자동 설치, 못 하면 릴리스 페이지 열기). 없으면 흐림.
    pub update: Option<CardAction>,
    /// [업데이트]의 시험 선택자(`update-install`·`update-release-page` 등 — 무엇을 하는지 시험이 가른다).
    pub primary_id: &'static str,
    /// 노트 위 알림 줄들(검증 상태·설치 폴더 등). `true`면 경고색.
    pub notes_above: Vec<(SharedString, bool)>,
    /// [건너뛰기]가 하는 일(이 판 건너뛰기). 없으면(이미 건너뜀) 흐림.
    pub skip: Option<CardAction>,
}

/// 카드 폭(논리 px, UI 글씨 크기에 맞춰 늘린다).
const WIDTH: f32 = 380.;
/// 앱 아이콘 칸.
const LOGO: f32 = 56.;

/// 카드를 연다(오른쪽 위, 제목 표시줄 아래). 같은 창에 이미 열린 대화상자 위에 쌓인다.
pub fn open(card: UpdateCard, window: &mut Window, cx: &mut App) {
    let config = cx.try_global::<crate::ShellRuntime>().map(|r| r.config.clone());
    let logo = config.as_ref().and_then(|c| c.logo.clone());
    let notes = card.notes_md.as_ref().filter(|n| !n.trim().is_empty()).map(|n| cx.new(|cx| TextViewState::markdown(n, cx)));
    let later = cx.focus_handle();
    let f = later.clone();
    window.open_dialog(cx, move |d, window, cx| {
        let ui = lumi_theme::ui_font_size(cx).as_f32();
        let w = px(layout::scale(ui, WIDTH));
        let view_w = window.viewport_size().width;
        let margin = px(layout::scale(ui, 12.));
        d.w(w)
            .left((view_w - w - margin).max(margin))
            .margin_top(gpui_kit::component::TITLE_BAR_HEIGHT + margin)
            .close_button(false)
            .p_0()
            .on_close(|_, _, _| {})
            // Enter(대화상자 확인)로는 닫지도 업데이트하지도 않는다
            .on_ok(|_, _, _| false)
            .child(render(&card, logo.clone(), notes.clone(), &later, cx))
    });
    window.defer(cx, move |window, cx| window.focus(&f, cx));
}

fn render(card: &UpdateCard, logo: Option<crate::LogoSource>, notes: Option<Entity<TextViewState>>, later: &FocusHandle, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let ui = lumi_theme::ui_font_size(cx).as_f32();
    let (primary, primary_fg) = (theme.primary, theme.primary_foreground);
    // 머리 그라데이션: 주색 → 조금 어두운 주색(대각선)
    let darker = Hsla { l: (primary.l * 0.78).max(0.0), ..primary };
    let white = primary_fg;
    let logo_box = div()
        .flex_none()
        .size(px(layout::scale(ui, LOGO)))
        .rounded(px(layout::scale(ui, 14.)))
        .bg(white.opacity(0.95))
        .shadow_md()
        .flex()
        .items_center()
        .justify_center()
        .child(match logo {
            Some(crate::LogoSource::Image { large, .. }) => img(large).size(px(layout::scale(ui, LOGO - 12.))).into_any_element(),
            Some(crate::LogoSource::Icon(icon)) => gpui_kit::component::Icon::new(icon)
                .with_size(gpui_kit::component::Size::Size(px(layout::scale(ui, 30.))))
                .text_color(primary)
                .into_any_element(),
            None => gpui_kit::component::Icon::new(gpui_kit::assets::IconName::Download)
                .with_size(gpui_kit::component::Size::Size(px(layout::scale(ui, 30.))))
                .text_color(primary)
                .into_any_element(),
        });
    let pill = |text: String, strong: bool| {
        div()
            .px(px(layout::scale(ui, 10.)))
            .py(px(layout::scale(ui, 2.)))
            .rounded_full()
            .text_small()
            .font_weight(FontWeight::SEMIBOLD)
            .when(strong, |d| d.bg(white).text_color(primary))
            .when(!strong, |d| d.bg(white.opacity(0.22)).text_color(white))
            .child(text)
    };
    let header = v_flex()
        .id("update-card-head")
        .debug_selector(|| "update-card-head".to_string())
        .w_full()
        .items_center()
        .gap(px(layout::scale(ui, 10.)))
        .pt(px(layout::scale(ui, 24.)))
        .pb(px(layout::scale(ui, 20.)))
        .rounded_t(theme.radius_lg)
        .bg(linear_gradient(135., linear_color_stop(primary, 0.), linear_color_stop(darker, 1.)))
        .child(logo_box)
        .child(div().text_color(white).text_lg().font_weight(FontWeight::BOLD).child(t!("shell.update_card.title")))
        .child(
            h_flex()
                .id("update-version")
                .debug_selector(|| "update-version".to_string())
                .gap(px(layout::scale(ui, 8.)))
                .items_center()
                .child(pill(format!("v{}", card.current), false))
                .child(div().text_color(white).text_small().child("→"))
                .child(pill(format!("v{}", card.new), true)),
        );
    let muted = theme.muted_foreground;
    let mut body = v_flex().px(px(layout::scale(ui, 18.))).pt(px(layout::scale(ui, 14.))).pb(px(layout::scale(ui, 12.))).gap(px(layout::scale(ui, 8.)));
    for (i, (line, warn)) in card.notes_above.iter().enumerate() {
        body = body.child(
            div()
                .id(SharedString::from(format!("update-card-note-{i}")))
                .text_small()
                .text_color(if *warn { theme.warning } else { muted })
                .child(line.clone()),
        );
    }
    if let Some(notes) = notes {
        body = body.child(div().text_small().text_color(muted).child(t!("shell.update_card.notes"))).child(
            div()
                .id("update-notes-box")
                .debug_selector(|| "update-notes-box".to_string())
                .max_h(px(layout::scale(ui, 190.)))
                .overflow_y_scrollbar()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.muted.opacity(0.35))
                .px(px(layout::scale(ui, 12.)))
                .py(px(layout::scale(ui, 8.)))
                .child(TextView::new(&notes).scrollable(false).selectable(true).on_link_click(|_, _, _, _| {})),
        );
    }
    if let Some(act) = card.full_notes.clone() {
        let label = t!("shell.update_card.full_notes");
        body = body.child(
            h_flex().child(
                Button::new("update-notes")
                    .debug_selector(|| "update-notes".to_string())
                    .link()
                    .small()
                    .label(label)
                    .on_click(move |_, window, cx| act(window, cx)),
            ),
        );
    }
    // 같은 크기 세 단추: [업데이트](주) [보류] [건너뛰기]
    let pid = card.primary_id;
    let update = {
        let b = Button::new(card.primary_id).debug_selector(move || card_id(pid)).primary().w_full().label(t!("shell.update_card.update"));
        match card.update.clone() {
            Some(act) => b.on_click(move |_, window, cx| {
                window.close_dialog(cx);
                act(window, cx);
            }),
            None => b.disabled(true),
        }
    };
    let hold = Button::new("update-later")
        .debug_selector(|| "update-later".to_string())
        .outline()
        .w_full()
        .label(t!("shell.update_card.later"))
        .tooltip(t!("shell.update_card.later_tip"))
        .on_click(|_, window, cx| window.close_dialog(cx));
    let skip = {
        let b = Button::new("update-skip").debug_selector(|| "update-skip".to_string()).outline().w_full().label(t!("shell.update_card.skip"));
        match card.skip.clone() {
            Some(act) => b.tooltip(t!("shell.update_card.skip_tip")).on_click(move |_, window, cx| {
                window.close_dialog(cx);
                act(window, cx);
            }),
            None => b.disabled(true).tooltip(t!("shell.update_card.skipped_tip")),
        }
    };
    let cell = |b: Button| div().flex_1().min_w_0().child(b);
    let foot = h_flex()
        .id("update-buttons")
        .debug_selector(|| "update-buttons".to_string())
        .w_full()
        .mt(px(layout::scale(ui, 6.)))
        .gap(px(layout::scale(ui, 8.)))
        .child(cell(update))
        .child(cell(hold))
        .child(cell(skip));
    v_flex()
        .id("update-card")
        .debug_selector(|| "update-card".to_string())
        // 처음 초점은 카드 자체: Enter 로 어떤 단추도 눌리지 않는다(Esc = 최소화)
        .track_focus(later)
        .w_full()
        .text_ui()
        .child(header)
        .child(body.child(foot))
        .into_any_element()
}

fn card_id(id: &'static str) -> String {
    id.to_string()
}
