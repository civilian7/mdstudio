//! 대화 카드 틀: 질문(오른쪽 말풍선)·답(선 테두리 전폭 카드)의 겉틀(docs/77 9절).
//!
//! 두 앱이 똑같이 두 벌 갖던 **헤더 줄(왼쪽 종류 + 작은 보조 글, 오른쪽 아이콘 단추 묶음)·카드 껍데기·본문 코드 블록 모양·진행/오류/메타 한 줄**을 한 곳에 둔다.
//! 어떤 단추를 둘지(콘솔에 넣기·실행·문서에 적용·지식 팩 저장 …)와 카드 아래 한 줄·검토 상자 같은 앱 고유 요소는 앱이 요소로 넘긴다.
//!
//! 보안: 이 틀에는 실행 경로가 없다. 단추의 동작은 앱이 클로저로 넘기고, 사용자가 누를 때만 불린다(자동 실행 없음).

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::text::{TextView, TextViewState, TextViewStyle};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_shell::chrome;
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout::{self, IconSize};

/// 헤더 아이콘 단추(툴팁 = 설명, 시험용 ID = 요소 ID).
pub fn icon_button(id: String, icon: Lucide, tip: String, cx: &App) -> Button {
    let selector = id.clone();
    chrome::icon_button(SharedString::from(id), icon, IconSize::Medium, cx).debug_selector(move || selector.clone()).tooltip(tip)
}

/// 헤더 줄: 왼쪽 종류(+ 작은 글씨 보조), 오른쪽 단추 묶음. 좁아도 한 줄(왼쪽이 줄어든다).
pub fn card_header(id: String, label: String, sub: Option<String>, buttons: Vec<AnyElement>, cx: &App) -> impl IntoElement {
    let selector = id.clone();
    let gap = layout::gap_sm(cx);
    h_flex()
        .id(SharedString::from(id))
        .debug_selector(move || selector.clone())
        .flex_none()
        .w_full()
        .h(layout::footer_h(cx))
        .items_center()
        .gap(gap)
        .pl(layout::pad_x(cx))
        .pr(gap)
        .border_b_1()
        .border_color(chrome::line_color(chrome::Line::Inner, cx))
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .items_baseline()
                .gap(gap)
                .text_size(lumi_theme::small_font_size(cx))
                .text_color(cx.theme().muted_foreground)
                .child(div().flex_none().whitespace_nowrap().font_weight(FontWeight::SEMIBOLD).child(label))
                .when_some(sub, |b, s| b.child(div().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(s))),
        )
        .child(h_flex().flex_none().items_center().gap(layout::gap_xs(cx)).children(buttons))
}

/// 카드 본문(마크다운): 코드 블록은 모서리를 둥글리지 않고(UI 원칙), 길면 블록 안에서 굴린다.
/// `code_top_pad` = 코드 블록 위 여백(블록 위에 복사 단추가 떠 있을 때 첫 줄을 가리지 않게).
pub fn body_view(view: &Entity<TextViewState>, code_top_pad: Option<Pixels>, cx: &App) -> TextView {
    let mut code_block = StyleRefinement::default().rounded_none().max_h(layout::row_h(cx) * 14.);
    if let Some(pad) = code_top_pad {
        code_block = code_block.pt(pad);
    }
    code_block.overflow.y = Some(gpui::Overflow::Scroll);
    TextView::new(view).style(TextViewStyle::default().code_block(code_block)).selectable(true)
}

/// 작은 보조 글 한 줄(넘치면 말줄임, 전체는 툴팁).
pub fn meta_line(id: String, text: String, tip: String, color: Hsla) -> Stateful<Div> {
    let selector = id.clone();
    div()
        .id(SharedString::from(id))
        .debug_selector(move || selector.clone())
        .max_w_full()
        .overflow_hidden()
        .text_ellipsis()
        .whitespace_nowrap()
        .text_small()
        .text_color(color)
        .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
        .child(text)
}

/// 질문 말풍선 바탕: 주색을 옅게(다크·라이트 모두 바탕 위에서 글자 대비가 바뀌지 않을 만큼).
pub fn user_bubble_bg(cx: &App) -> Hsla {
    cx.theme().primary.opacity(0.12)
}

/// 질문 카드 값.
pub struct UserCard {
    /// 카드 전체 `debug_selector` ID(예: `ai-user-3`)·헤더 ID.
    pub id: String,
    pub head_id: String,
    pub title: String,
    pub sub: Option<String>,
    pub buttons: Vec<AnyElement>,
    /// 본문 맨 위 작은 줄(예: 함께 보낸 고른 블록 표시). 없으면 `None`.
    pub top_note: Option<AnyElement>,
    pub body: AnyElement,
    /// 카드 아래 오른쪽 한 줄(시각·보낸 컨텍스트 …).
    pub foot: AnyElement,
}

/// 질문 카드: 오른쪽 말풍선(연한 주색 바탕, 모서리 없음). 짧은 글이어도 왼쪽 여백만 남기고 전체 너비를 쓴다.
pub fn user_card(card: UserCard, cx: &App) -> AnyElement {
    let gap = layout::gap_sm(cx);
    let id = card.id.clone();
    v_flex()
        .w_full()
        .items_end()
        .gap(gap)
        .child(h_flex().w_full().pl(layout::row_h(cx) * 2.).child(
            v_flex()
                .debug_selector(move || id.clone())
                .w_full()
                .min_w_0()
                .bg(user_bubble_bg(cx))
                .child(card_header(card.head_id, card.title, card.sub, card.buttons, cx))
                .child(v_flex().w_full().min_w_0().px(layout::pad_x(cx)).py(gap).children(card.top_note).child(card.body)),
        ))
        .child(card.foot)
        .into_any_element()
}

/// 답 카드 값.
pub struct AnswerCard {
    /// 카드 전체 `debug_selector` ID(예: `ai-answer-3`)·헤더 ID.
    pub id: String,
    pub head_id: String,
    pub label: String,
    /// 헤더 보조 글(예: 모델 이름).
    pub sub: Option<String>,
    pub buttons: Vec<AnyElement>,
    pub body: AnyElement,
    /// 본문 아래, 테두리 안쪽에 붙는 앱 고유 요소(예: 검토할 점 상자).
    pub inside: Option<AnyElement>,
    /// 테두리 밖 아래 줄들(진행 줄·오류·메타 …, 위에서 아래 순서).
    pub below: Vec<AnyElement>,
}

/// 답 카드: 선 테두리 전폭 카드(헤더 + 본문 + 앱 고유 안쪽 요소) + 아래 줄들.
pub fn answer_card(card: AnswerCard, cx: &App) -> AnyElement {
    let gap = layout::gap_sm(cx);
    let id = card.id.clone();
    v_flex()
        .w_full()
        .gap(gap)
        .debug_selector(move || id.clone())
        .child(
            v_flex()
                .w_full()
                .min_w_0()
                .border_1()
                .border_color(chrome::line_color(chrome::Line::Inner, cx))
                .child(card_header(card.head_id, card.label, card.sub, card.buttons, cx))
                .child(div().w_full().min_w_0().px(layout::pad_x(cx)).py(gap).child(card.body))
                .children(card.inside),
        )
        .children(card.below)
        .into_any_element()
}

/// 진행 줄: 스피너 + 글(답이 오는 동안 카드 아래).
pub fn progress_line(text: String, cx: &App) -> AnyElement {
    h_flex()
        .gap(layout::gap_sm(cx))
        .text_size(lumi_theme::small_font_size(cx))
        .text_color(cx.theme().muted_foreground)
        .child(Spinner::new().xsmall())
        .child(text)
        .into_any_element()
}

/// 오류 줄(위험 색).
pub fn error_line(text: String, cx: &App) -> AnyElement {
    div().text_size(lumi_theme::ui_font_size(cx)).text_color(cx.theme().danger).child(text).into_any_element()
}
