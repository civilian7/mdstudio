//! lumiStudio 추가 파일 (2026-11-06): 대화상자 캡션바(실제 창 제목 표시줄 모양).
//!
//! 사용자 요청 "앱에서 사용하는 다이얼로그는 실제 창처럼 — 캡션바 색, 닫기 버튼 등". 대화상자 맨 위에 창 제목 표시줄과 같은
//! 줄을 둔다:
//!
//! - 높이 = 메인 창 제목 표시줄([`TITLE_BAR_HEIGHT`], 아래 1px 선 포함), 바탕 = 테마 `title_bar`(메인 창 제목 표시줄·도구 모음과
//!   같은 색), 아래 선 = `title_bar_border` 한 변(테두리라 배율 1.25·1.5 에서도 두꺼워지지 않는다).
//! - 제목 = UI 글꼴 굵게(`text_ui` + semibold), 왼쪽 정렬, 넘치면 말줄임. 창이 비활성이면 바탕을 앱 바탕 쪽으로 섞고 글자를
//!   보조색으로 흐린다 — 메인 창 제목 표시줄(`lumi_shell` workbench, 섞는 비율 0.7)과 같은 규칙.
//! - 줄 전체(빈 곳 포함)가 끌기 시작 영역이다(`drag.rs`). 두 번 누르기는 아무 일도 하지 않는다(최대화 없음).
//! - 닫기 단추([`CaptionClose`])는 Windows 캡션 단추 모양: 폭 [`CAPTION_CLOSE_WIDTH`]·높이 = 캡션, 평소 투명, 마우스 올림 =
//!   `danger` 바탕 + `danger_foreground` 아이콘, 눌림 = `danger_active`. 오른쪽 위 모서리는 대화상자 둥근 모서리를 따라 둥글다.
//!   단추는 `Dialog` 표면의 **마지막 자식**(절대 위치)이라 Tab 순서는 예전처럼 맨 끝이고, 그 위를 누르면 끌기가 시작되지 않는다
//!   (`occlude`). 접근성 이름 = "닫기"(`Dialog.close`).
//! - macOS 신호등(왼쪽 원 단추)은 하지 않는다.

use gpui::{
    AnyElement, App, Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement,
    Pixels, RenderOnce, StatefulInteractiveElement as _, Styled, Window, div,
    prelude::FluentBuilder as _, px, relative, rems,
};
use gpui_base::TestSupportExt as _;
use rust_i18n::t;

use crate::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, TITLE_BAR_HEIGHT,
    TextRoleExt as _,
    lumi_text::UI_TEXT_REMS,
    styled::{FocusLine, focus_style},
};

/// 캡션 닫기 단추 폭: 캡션 높이 × 1.35 반올림(34 → 46, Windows 캡션 단추 폭에 맞춘 비율).
pub const CAPTION_CLOSE_WIDTH: Pixels = px(46.);

/// 창이 비활성일 때 캡션 바탕을 앱 바탕 쪽으로 섞는 비율(메인 창 제목 표시줄과 같은 값).
const INACTIVE_CAPTION_MIX: f32 = 0.7;

/// 캡션 좌우 여백: UI 글꼴 × 8/13(13px 일 때 8, `lumi_theme::layout::pad_x`와 같은 규칙, rem 단위라 확대·축소를 따른다).
fn caption_pad_x() -> gpui::Rems {
    rems(UI_TEXT_REMS * 8. / 13.)
}

/// 캡션 바탕·글자 색(창 활성 여부에 따라).
pub(crate) fn caption_colors(window: &Window, cx: &App) -> (Hsla, Hsla) {
    let theme = cx.theme();
    if window.is_window_active() {
        (theme.title_bar, theme.foreground)
    } else {
        (
            theme.title_bar.blend(theme.background.opacity(INACTIVE_CAPTION_MIX)),
            theme.muted_foreground,
        )
    }
}

/// 대화상자 캡션바(제목 줄). 표면의 첫 자식으로 가장자리까지 꽉 찬다.
#[derive(IntoElement)]
pub(crate) struct DialogCaption {
    layer_ix: usize,
    title: Option<AnyElement>,
    /// 표면 안쪽 모서리 반지름(표면 반지름 − 테두리).
    radius: Pixels,
    /// 오른쪽에 닫기 단추 자리를 비워 둘지(제목이 단추 밑으로 들어가지 않게).
    reserve_close: bool,
}

impl DialogCaption {
    pub(crate) fn new(layer_ix: usize, title: Option<AnyElement>, radius: Pixels, reserve_close: bool) -> Self {
        Self { layer_ix, title, radius, reserve_close }
    }
}

impl RenderOnce for DialogCaption {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (bg, fg) = caption_colors(window, cx);
        let layer_ix = self.layer_ix;
        div()
            .id("dialog-caption")
            .test_support()
            .debug_selector(move || format!("dialog-caption-{layer_ix}"))
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .w_full()
            .h(TITLE_BAR_HEIGHT)
            .pl(caption_pad_x())
            .pr(if self.reserve_close { CAPTION_CLOSE_WIDTH } else { px(0.) })
            .bg(bg)
            .border_b_1()
            .border_color(cx.theme().title_bar_border)
            .rounded_tl(self.radius)
            .rounded_tr(self.radius)
            .text_color(fg)
            .cursor_move()
            // 줄 어디를 눌러도(제목 글자·빈 곳) 대화상자를 끈다. 닫기 단추는 위에 덮여(occlude) 여기로 오지 않는다.
            .on_mouse_down(MouseButton::Left, |event, window, cx| super::begin_title_drag(event, window, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_ui()
                    .font_semibold()
                    .line_height(relative(1.25))
                    .debug_selector(move || format!("dialog-caption-title-{layer_ix}"))
                    .children(self.title),
            )
    }
}

/// 캡션 닫기 단추(×). 누르면 `Cancel`을 보낸다(`gpui_base::DialogClose`, Esc 와 같은 길).
#[derive(IntoElement)]
pub(crate) struct CaptionClose {
    layer_ix: usize,
    /// 표면 안쪽 오른쪽 위 모서리 반지름.
    radius: Pixels,
}

impl CaptionClose {
    pub(crate) fn new(layer_ix: usize, radius: Pixels) -> Self {
        Self { layer_ix, radius }
    }
}

impl RenderOnce for CaptionClose {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = window
            .use_keyed_state("dialog-caption-close", cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let focused = focus.is_focused(window);
        let (_, fg) = caption_colors(window, cx);
        let theme = cx.theme();
        let (hover_bg, active_bg, hover_fg) = (theme.danger, theme.danger_active, theme.danger_foreground);
        let layer_ix = self.layer_ix;
        let radius = self.radius;
        let label = t!("Dialog.close").to_string();
        let window_ref: &Window = window;
        let cx_ref: &App = cx;
        div()
            .id("dialog-caption-close-host")
            .absolute()
            .top_0()
            .right_0()
            // 캡션의 끌기 처리기가 이 자리를 받지 않게(누르면 끌기가 아니라 닫기)
            .occlude()
            .child(gpui_base::DialogClose::new().trigger(move |button| {
                button
                    .track_focus(&focus)
                    .accessibility_label(label)
                    .debug_selector(move || format!("dialog-close-{layer_ix}"))
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(CAPTION_CLOSE_WIDTH)
                    .h(TITLE_BAR_HEIGHT)
                    .rounded_tr(radius)
                    .text_color(fg)
                    .cursor_default()
                    .hover(move |style| style.bg(hover_bg).text_color(hover_fg))
                    .active(move |style| style.bg(active_bg).text_color(hover_fg))
                    .child(Icon::new(IconName::WindowClose).small())
                    .when(focused, |this| focus_style(this, FocusLine::Edge, window_ref, cx_ref))
            }))
    }
}
