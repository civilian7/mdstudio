//! 공용 화면 부품(2026-10-25 UX 점검 묶음 A, docs/32-ux-audit-visual.md 7·8절, '확정 API' 표).
//!
//! 패널 도구 모음·구분선·명령 단추·닫기 칸·빈 상태·배지·심각도·선택 줄 색을 한 곳에서 만든다. 높이·아이콘·간격은
//! [`lumi_theme::layout`](UI 글꼴 비례 = 확대·축소를 따름)에서 온다. 앱 패널은 직접 `px(..)`를 쓰지 않고 이것을 쓴다.
//!
//! ```ignore
//! use lumi_shell::chrome::{self, Bar, Line};
//! chrome::panel_toolbar(Bar::Subbar, cx)
//!     .child(chrome::command_button("console.run"))
//!     .child(chrome::toolbar_separator(Bar::Subbar, cx))
//!     .child(chrome::command_button("console.cancel").icon(Lucide::CircleStop));
//! chrome::EmptyState::new(t!("output.empty")).icon(Lucide::Inbox).hint(t!("output.empty.hint"));
//! ```

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::highlighter::DiagnosticSeverity;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _, Size,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout::{self, IconSize, RADIUS_MINI};

use crate::registry::{ActionRegistry, Translate};

pub use lumi_theme::hsla;

// ── 선 ───────────────────────────────────────────────────────────────────────

/// 1px 선의 종류. 색은 두 가지뿐이다(S1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// 패널 **안**: 머리 줄·도구 모음 아래, 도구 모음 세로 구분, 행 구분(`cx.theme().border` = `border.control`, 강한 선).
    Inner,
    /// 패널 **사이** 분할선(`semantic.border.panel`, 약한 선). 셸 분할선과 같다.
    Between,
}

/// 선 색.
pub fn line_color(line: Line, cx: &App) -> Hsla {
    match line {
        Line::Inner => cx.theme().border,
        Line::Between => hsla(lumi_theme::tokens(crate::current_theme(cx)).semantic.border.panel),
    }
}

/// 가로 1px 선(폭 전체).
///
/// 배경 1px 막대가 아니라 **테두리 한 변**으로 그린다: GPUI 는 사각형의 위·아래 끝을 따로 기기 px 로 반올림해서
/// 1.25·1.5배에서 1px 막대가 2 기기 px 로 그려질 수 있지만, 테두리 두께는 선 두께 규칙(1px → 기기 1px, 1.75배 이상 2px)으로
/// 맞춘다(docs/24 '구분선 규칙', 시험 `ui_tests/hairlines.rs`).
pub fn panel_divider(line: Line, cx: &App) -> Div {
    div().flex_none().w_full().h(layout::LINE).border_t_1().border_color(line_color(line, cx))
}

/// 세로 1px 선(높이 전체). [`panel_divider`]와 같은 까닭으로 왼쪽 테두리 한 변으로 그린다.
pub fn vline(line: Line, cx: &App) -> Div {
    div().flex_none().h_full().w(layout::LINE).border_l_1().border_color(line_color(line, cx))
}

// ── 도구 모음 ────────────────────────────────────────────────────────────────

/// 도구 모음 단계. 높이는 [`Bar::height`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bar {
    /// 32: 주 도구 모음, 도구 창 머리 줄, 편집기·스크립트·도움말·디자이너 머리 줄.
    Bar,
    /// 28: 문서 영역 안 하위 도구 모음(결과·차트·계획·ERD·디자이너 구역 탭·값 보기), 레퍼런스 상세 머리 줄.
    Subbar,
    /// 32(= `bar_h`): 사이드바(왼쪽·오른쪽·아래 도구 창)의 **탭 줄 바로 아래 도구 줄**(찾기 칸·단추 줄) — 탐색기·출력·문제·
    /// 히스토리·북마크·AI·SQL/JS 레퍼런스·MCP·사용처. 위 탭 줄과 같은 높이라 어울리고, 작은 찾기 칸(22.3) 위·아래에
    /// 포커스 링 여유(`FOCUS_RING_ROOM` 3 이상)가 남는다(2026-10-26 사용자 "사이드바의 툴바 높이가 조금 낮음").
    Side,
    /// 24: 결과 푸터(문서 영역 안, 위 선).
    Footer,
    /// 28(= `subbar_h`): 상태 표시줄. 창 전체를 가로지르는 바라 푸터(24)보다 크게 둔다 — 칩 단추(xsmall 20)가 위·아래 4px
    /// 여유로 앉고 12px 글자가 빠듯하지 않다(2026-10-27 사용자 "다른 줄에 비해 낮다").
    Status,
}

impl Bar {
    pub fn height(self, cx: &App) -> Pixels {
        match self {
            Bar::Bar | Bar::Side => layout::bar_h(cx),
            Bar::Subbar => layout::subbar_h(cx),
            Bar::Footer => layout::footer_h(cx),
            Bar::Status => layout::status_h(cx),
        }
    }
}

/// 패널 도구 모음 줄: 높이 고정, 좌우 `pad_x`, 항목 사이 `gap_sm`, 가운데 정렬, 아래 1px 안쪽 선
/// (푸터는 위 선). 아이콘 단추끼리 더 붙이려면 그 묶음을 `h_flex().gap(layout::gap_xs(cx))`로 감싼다.
pub fn panel_toolbar(bar: Bar, cx: &App) -> Div {
    let line = line_color(Line::Inner, cx);
    h_flex()
        .flex_none()
        .w_full()
        .h(bar.height(cx))
        .px(layout::pad_x(cx))
        .gap(layout::gap_sm(cx))
        .items_center()
        .overflow_hidden()
        .border_color(line)
        .map(|d| if matches!(bar, Bar::Footer | Bar::Status) { d.border_t_1() } else { d.border_b_1() })
}

/// 도구 모음 세로 구분선: 1px × 막대 높이의 50%, 안쪽 선 색, 좌우 `gap_sm`.
pub fn toolbar_separator(bar: Bar, cx: &App) -> Div {
    div()
        .flex_none()
        .w(layout::LINE)
        .h(layout::sep_len(bar.height(cx)))
        .mx(layout::gap_sm(cx))
        .border_l_1()
        .border_color(line_color(Line::Inner, cx))
}

/// **주 도구 모음** 세로 구분선: 1px × 줄 높이(`toolbar_h`)의 50%, 안쪽 선 색, 좌우 `toolbar_sep_x`(8 — 묶음이 읽히게
/// 다른 줄의 `gap_sm` 4 보다 넓다, 2026-11-06).
pub fn main_toolbar_separator(cx: &App) -> Div {
    div()
        .flex_none()
        .w(layout::LINE)
        .h(layout::sep_len(layout::toolbar_h(cx)))
        .mx(layout::toolbar_sep_x(cx))
        .border_l_1()
        .border_color(line_color(Line::Inner, cx))
}

/// 상태 표시줄 칩 묶음 사이 세로 구분선: 1px × 상태 표시줄 높이의 50%, 안쪽 선 색, 좌우 `gap_sm`.
pub fn status_separator(cx: &App) -> Div {
    toolbar_separator(Bar::Status, cx)
}

// ── 아이콘·단추 ──────────────────────────────────────────────────────────────

/// 크기 역할을 정한 아이콘.
pub fn icon(name: impl Into<Icon>, size: IconSize, cx: &App) -> Icon {
    name.into().with_size(size.size(cx))
}

/// 아이콘만 있는 단추의 크기: 포크 `Button`은 `Size::Size(s)`면 아이콘을 `s × 0.75`로 그리고(그 밖의 크기는
/// 단추 크기 = 아이콘 크기로 덮어쓴다 — I1), 단추는 `s` 정사각형이다. 그래서 아이콘을 `size`로 그리려면 단추를
/// `size / 0.75`로 둔다(16 → 21.3, 14 → 18.7, 12 → 16). 시험이 포크의 0.75 규칙을 확인한다.
pub fn icon_button_size(size: IconSize, cx: &App) -> Size {
    Size::Size(size.px(cx) / ICON_IN_BUTTON)
}

/// 주 도구 모음 아이콘 단추 크기: 아이콘 `toolbar_icon`(18) → 단추 24 정사각(같은 0.75 규칙).
pub fn toolbar_button_size(cx: &App) -> Size {
    Size::Size(layout::toolbar_icon(cx) / ICON_IN_BUTTON)
}

/// 포크 `Button`의 아이콘 / 단추 비율(`button.rs` render: `Size::Size(v) => Size::Size(v * 0.75)`).
pub const ICON_IN_BUTTON: f32 = 0.75;

/// 아이콘만 있는 고스트 단추(아이콘을 `size`로 그린다). 툴팁·클릭은 부르는 쪽이 붙인다.
///
/// 도구 줄 아이콘(`Medium` 14)은 칩 높이 정사각([`icon_chip`], 20)이라 옆 칩과 높이가 같다(docs/24 '칩 규격').
/// 줄 안 보조(`Small` 12)는 16 정사각(목록 행 22 안), 주 도구 모음(`Large` 16)은 21.3 정사각 그대로.
pub fn icon_button(id: impl Into<ElementId>, name: impl Into<Icon>, size: IconSize, cx: &App) -> Button {
    match size {
        IconSize::Medium => icon_chip(id, name, size, cx),
        _ => Button::new(id).icon(name.into()).with_size(icon_button_size(size, cx)).ghost(),
    }
}

/// 등록된 명령의 툴팁 재료: (제목, 액션). 툴팁은 "제목 + 단축키 키캡"으로 보인다(주 도구 모음과 같은 규칙).
/// 단축키는 그리는 때의 키맵에서 찾으므로 단축키 설정(도구 > 단축키)을 바꿔도 따라간다.
pub fn command_tooltip(reg: &ActionRegistry, id: &str, tr: &dyn Translate) -> Option<(String, Box<dyn Action>)> {
    let spec = reg.get(id)?;
    Some((tooltip_text(&reg.title(id, tr)), spec.action().boxed_clone()))
}

/// 툴팁 글: 명령 제목 끝의 말줄임표(`...`·`…`)를 뗀다 — 툴바 툴팁은 말줄임표를 쓰지 않는다(2026-11-07 사용자 결정, 메뉴 항목은 그대로).
pub fn tooltip_text(title: &str) -> String {
    title.trim_end().trim_end_matches(['…', '.']).trim_end().to_string()
}

/// 레지스트리 명령 단추([`command_button`]). 아이콘(없으면 레지스트리 아이콘)·제목·단축키 툴팁·흐림·체크를
/// 레지스트리에서 가져온다. 누르면 그 명령을 보낸다.
#[derive(IntoElement)]
pub struct CommandButton {
    id: SharedString,
    icon: Option<Icon>,
    size: IconSize,
    label: Option<SharedString>,
    element_id: Option<SharedString>,
    selected: Option<bool>,
    disabled: bool,
    /// 주 도구 모음 크기(아이콘 `toolbar_icon` 18, 단추 24).
    main: bool,
}

/// 등록된 명령 `id`를 부르는 단추(기본: 아이콘 `Medium` 14px, 고스트). 패널 도구 모음 단추는 이것을 쓴다.
pub fn command_button(id: impl Into<SharedString>) -> CommandButton {
    CommandButton { id: id.into(), icon: None, size: IconSize::Medium, label: None, element_id: None, selected: None, disabled: false, main: false }
}

impl CommandButton {
    /// 레지스트리 아이콘 대신 이 아이콘.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// 아이콘 크기 역할(주 도구 모음 = `Large`).
    pub fn icon_size(mut self, size: IconSize) -> Self {
        self.size = size;
        self
    }

    /// 주 도구 모음 크기: 아이콘 `layout::toolbar_icon`(18), 단추 [`toolbar_button_size`](24). 활동 바 칸(40)과 어울리게
    /// 패널 단추(14·20)·옛 주 도구 모음(16·21.3)보다 크다(2026-11-06).
    pub fn main_toolbar(mut self) -> Self {
        self.main = true;
        self.size = IconSize::Large;
        self
    }

    /// 아이콘 옆 글자(작은 단추 모양이 된다).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// 요소 ID·시험용 선택자(기본 `lumi-cmd-<명령 ID>`). 같은 명령 단추가 한 화면에 둘이면 다르게 준다.
    pub fn id(mut self, id: impl Into<SharedString>) -> Self {
        self.element_id = Some(id.into());
        self
    }

    /// 체크 상태를 직접 준다(기본은 레지스트리 `checked`).
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// 레지스트리 `enabled_when`과 함께 흐리게 할 조건(그 화면만 아는 상태: 이 결과 탭이 제출 중 등).
    /// 둘 중 하나라도 흐림이면 흐리다.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for CommandButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let element_id = self.element_id.unwrap_or_else(|| format!("lumi-cmd-{}", self.id).into());
        let selector = element_id.to_string();
        let reg = ActionRegistry::global(cx);
        let Some(spec) = reg.get(&self.id) else {
            debug_assert!(false, "등록되지 않은 명령: {}", self.id);
            return chip(ElementId::Name(element_id)).label(self.id.clone()).build(cx).disabled(true);
        };
        let title = reg.title(&self.id, lumi_i18n::global());
        let icon = self.icon.or_else(|| spec.icon_name().cloned().map(Icon::new));
        let enabled = spec.is_enabled(cx) && !self.disabled;
        let checked = self.selected.unwrap_or_else(|| spec.is_checked(cx));
        let action = spec.action().boxed_clone();
        let tip = spec.action().boxed_clone();
        let id = ElementId::Name(element_id);
        let b = match (icon, self.label) {
            // 주 도구 모음(Large 16)은 예전 크기 그대로, 패널 도구 모음 아이콘 단추는 칩 높이 정사각
            (Some(i), None) if self.main => {
                let i = i.with_size(layout::toolbar_icon(cx));
                Button::new(id).debug_selector(move || selector.clone()).ghost().icon(i).with_size(toolbar_button_size(cx))
            }
            (Some(i), None) if self.size == IconSize::Large => {
                Button::new(id).debug_selector(move || selector.clone()).ghost().icon(i).with_size(icon_button_size(self.size, cx))
            }
            (Some(i), None) => icon_chip(id, i, self.size, cx).debug_selector(move || selector.clone()),
            (Some(i), Some(l)) => chip(id).icon(i).label(l).debug_selector(selector).build(cx),
            (None, Some(l)) => chip(id).label(l).debug_selector(selector).build(cx),
            (None, None) => chip(id).label(title.clone()).debug_selector(selector).build(cx),
        };
        b.when(checked, |b| chip_selected_style(b, cx))
            .when(!enabled, |b| b.disabled(true))
            .tooltip_with_action(tooltip_text(&title), tip.as_ref(), None)
            .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
    }
}

// ── 세그먼트(붙은 칸 묶음) ────────────────────────────────────────────────────
//
// "하나만 고르는" 명령 묶음(보기 형태: 편집기 | 나란히 | 미리보기)을 한 컨트롤로(2026-11-06 사용자 "어느 것이 선택인지 모호").
//
// | 항목 | 값(UI 13px) |
// |---|---|
// | 바깥 | 1px 안쪽 선 테두리, 테마 control 반지름 하나, 안쪽 여백 1, 칸 사이 선 없음 |
// | 칸 | 주 도구 모음 단추 크기(아이콘 18 · 칸 24), 아이콘·툴팁(제목 + 단축키)·누르기·흐림은 각 명령 것 |
// | 고른 칸 | `semantic.selection.active` 바탕 + `text.primary` 아이콘(대비 시험 `contrast_pairs`), 바깥 반지름 − 2 |
// | 나머지 칸 | 투명 바탕 + `text.muted` 아이콘, 마우스 올림은 고스트 단추 바탕 |
// | 접근성 | 칸마다 접근성 이름 = 명령 제목, 눌림 상태(`toggled`) = 고름, Tab 으로 칸마다 초점, Enter/Space 로 누름 |

/// 등록된 명령들의 세그먼트([`command_segments`]). 고름 = 각 명령의 `checked`.
#[derive(IntoElement)]
pub struct CommandSegments {
    id: SharedString,
    members: Vec<SharedString>,
}

/// `members` 명령들을 붙은 칸 묶음으로 그린다. 요소 선택자는 바깥 `id`, 칸은 `{id}-{명령 ID}`.
pub fn command_segments(id: impl Into<SharedString>, members: &[SharedString]) -> CommandSegments {
    CommandSegments { id: id.into(), members: members.to_vec() }
}

/// 세그먼트 색: (고른 칸 바탕, 고른 칸 아이콘, 나머지 칸 아이콘).
pub fn segment_colors(cx: &App) -> (Hsla, Hsla, Hsla) {
    let t = lumi_theme::tokens(crate::current_theme(cx));
    (hsla(t.semantic.selection.active), hsla(t.semantic.text.primary), hsla(t.semantic.text.muted))
}

impl RenderOnce for CommandSegments {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let reg = ActionRegistry::global(cx);
        let tr = lumi_i18n::global();
        let (sel_bg, sel_fg, fg) = segment_colors(cx);
        let outer = cx.theme().radius;
        let inner = (outer - layout::LINE * 2.).max(Pixels::ZERO);
        let size = toolbar_button_size(cx);
        let icon_px = layout::toolbar_icon(cx);
        let group = self.id.clone();
        let cells: Vec<AnyElement> = self
            .members
            .iter()
            .filter_map(|m| {
                let spec = reg.get(m)?;
                let title = reg.title(m, tr);
                let on = spec.is_checked(cx);
                let enabled = spec.is_enabled(cx);
                let action = spec.action().boxed_clone();
                let sel = format!("{group}-{m}");
                let icon_name = spec.icon_name().cloned().unwrap_or(Lucide::Circle);
                let b = Button::new(ElementId::Name(sel.clone().into()))
                    .ghost()
                    .icon(Icon::new(icon_name).with_size(icon_px))
                    .with_size(size)
                    .rounded(inner)
                    .text_color(if on { sel_fg } else { fg })
                    .accessibility_label(title.clone())
                    .toggled(on)
                    .tooltip_with_action(tooltip_text(&title), spec.action(), None)
                    .when(!enabled, |b| b.disabled(true))
                    .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx));
                Some(
                    div()
                        .flex_none()
                        .rounded(inner)
                        .when(on, |d| d.bg(sel_bg))
                        .debug_selector(move || sel.clone())
                        .child(b)
                        .into_any_element(),
                )
            })
            .collect();
        let selector = self.id.to_string();
        h_flex()
            .id(ElementId::Name(self.id))
            .debug_selector(move || selector.clone())
            .flex_none()
            .items_center()
            .p(layout::LINE)
            .rounded(outer)
            .border_1()
            .border_color(line_color(Line::Inner, cx))
            .children(cells)
    }
}

/// 닫기 칸(×): 칸 `close_box`(16), 아이콘 `Close` `Small`(12), 반지름 [`RADIUS_MINI`], 보조색, 호버 바탕.
/// 누르기·보임 규칙(비활성 탭은 호버 때만 등)은 부르는 쪽이 붙인다. 마우스 누름은 부모로 올라가지 않는다.
pub fn close_button(id: impl Into<ElementId>, cx: &App) -> Stateful<Div> {
    let (muted, fg, hover) = (cx.theme().muted_foreground, cx.theme().foreground, cx.theme().list_hover);
    div()
        .id(id)
        .flex_none()
        .size(layout::close_box(cx))
        .flex()
        .items_center()
        .justify_center()
        .rounded(RADIUS_MINI)
        .cursor_pointer()
        .text_color(muted)
        .hover(move |s| s.bg(hover).text_color(fg))
        .child(icon(IconName::Close, IconSize::Small, cx))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

// ── 칩 ───────────────────────────────────────────────────────────────────────
//
// 작은 글자 단추(상태 표시줄 칩·패널 머리 거르기 칩·드롭다운 칩·알약 단추·아이콘 칩)의 **규격 하나**(2026-10-30 사용자
// "칩 스타일의 버튼들도 모두 크기를 맞춰야 함", docs/24 '칩 규격').
//
// | 항목 | 값(UI 13px) |
// |---|---|
// | 높이 | `layout::chip_h` 20(아이콘 칩은 20 정사각) |
// | 좌우 여백 | `layout::chip_pad_x` 6 |
// | 글자 | 작은 글씨 12, 보통 굵기(켜짐·선택은 색·바탕으로만) |
// | 아이콘 · 아이콘+글자 · 펼침 표시 | `IconSize::Small` 12 · `gap_sm` 4 · 오른쪽 `ChevronDown` 12 |
// | 반지름 | 테마 control 반지름(`cx.theme().radius`, 컨트롤이므로) |
// | 기본 | 고스트(바탕 없음, 마우스를 올리면 `list_hover`) |
// | 켜짐(토글·고른 거르기) | 포크 고스트 선택 바탕(`secondary_active`) — 아이콘 토글·명령 단추 체크와 같은 모양(켜짐 표시를 하나로) |
// | 주 동작 변형 | 주색 바탕(`Primary`), 같은 높이 |
// | 테두리 변형 | 1px `theme().input` 테두리, 같은 높이(서비스 창 알약 단추 등) |
// | 배지(비대화형) | [`badge`]/[`count_badge`]: 높이 `layout::badge_h` 16, 반지름 [`RADIUS_MINI`] |

/// 칩 모양 변형.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChipKind {
    /// 바탕 없음, 마우스를 올리면 바탕(기본).
    #[default]
    Ghost,
    /// 1px 테두리(알약 단추).
    Outline,
    /// 주 동작(주색 바탕). 칩 줄 안의 주 단추(붙여넣기 포맷 안내 [포맷], AI [보내기], 디자이너 [실행] 등)를 같은 높이로.
    Primary,
}

/// 칩 만들기([`chip`]). [`Chip::build`]가 포크 `Button`을 돌려주므로 `on_click`·`tooltip`·`dropdown_menu`·`disabled`는
/// 그 위에 그대로 붙인다.
pub struct Chip {
    id: ElementId,
    label: Option<SharedString>,
    icon: Option<Icon>,
    icon_color: Option<Hsla>,
    kind: ChipKind,
    selected: bool,
    dropdown: bool,
    color: Option<Hsla>,
    selector: Option<String>,
    children: Vec<AnyElement>,
}

/// 칩 하나. 예: `chrome::chip("output-source").label(name).dropdown(true).build(cx).dropdown_menu(..)`.
pub fn chip(id: impl Into<ElementId>) -> Chip {
    Chip {
        id: id.into(),
        label: None,
        icon: None,
        icon_color: None,
        kind: ChipKind::Ghost,
        selected: false,
        dropdown: false,
        color: None,
        selector: None,
        children: Vec::new(),
    }
}

impl gpui_kit::prelude::FluentBuilder for Chip {}

impl Chip {
    /// 글자(작은 글씨 12). 접근성 이름도 이 글자다.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// 글자 앞 아이콘(12).
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// 아이콘만의 색(심각도 등).
    pub fn icon_color(mut self, color: Hsla) -> Self {
        self.icon_color = Some(color);
        self
    }

    /// 모양 변형.
    pub fn kind(mut self, kind: ChipKind) -> Self {
        self.kind = kind;
        self
    }

    /// 테두리 칩(알약 단추).
    pub fn outline(self) -> Self {
        self.kind(ChipKind::Outline)
    }

    /// 주 동작 칩(주색 바탕).
    pub fn primary(self) -> Self {
        self.kind(ChipKind::Primary)
    }

    /// 켜짐(토글 켜짐·고른 거르기): 고스트 선택 바탕(아이콘 토글과 같은 모양).
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// 오른쪽 펼침 표시(드롭다운 칩).
    pub fn dropdown(mut self, dropdown: bool) -> Self {
        self.dropdown = dropdown;
        self
    }

    /// 글자색(상태 색 등). 켜짐 색보다 앞서지 않는다.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// 위험 동작 글자색.
    pub fn danger(self, cx: &App) -> Self {
        self.color(cx.theme().danger)
    }

    /// 글자 뒤에 덧붙일 내용(상태 점·로고 등).
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_any_element());
        self
    }

    /// 시험용 선택자. 글자에는 `<선택자>-label`이 붙는다(글자 크기를 줄 높이로 재는 시험용).
    pub fn debug_selector(mut self, selector: impl Into<String>) -> Self {
        self.selector = Some(selector.into());
        self
    }

    /// 포크 `Button`으로 만든다(높이·여백·글자·반지름·색이 규격대로).
    pub fn build(self, cx: &App) -> Button {
        let small = IconSize::Small;
        // 아이콘만 있는 칩은 칩 높이 정사각
        let icon_only = self.label.is_none() && self.children.is_empty() && !self.dropdown && self.icon.is_some();
        let label_sel = self.selector.as_ref().map(|s| format!("{s}-label"));
        let content = h_flex()
            .gap(layout::gap_sm(cx))
            .items_center()
            .text_small()
            .when_some(self.icon, |d, i| {
                let i = icon(i, small, cx);
                d.child(match self.icon_color {
                    Some(c) => i.text_color(c),
                    None => i,
                })
            })
            .when_some(self.label.clone(), |d, l| {
                d.child(
                    div()
                        .whitespace_nowrap()
                        // 글자 그림이 상자 안에서 아래로 앉는 것을 바로잡는다(layout::text_lift)
                        .relative()
                        .top(-layout::text_lift(cx))
                        .when_some(label_sel, |d, s| d.debug_selector(move || s.clone()))
                        .child(l),
                )
            })
            .children(self.children)
            .when(self.dropdown, |d| {
                let chevron = icon(IconName::ChevronDown, small, cx);
                d.child(if self.kind == ChipKind::Primary { chevron } else { chevron.text_color(cx.theme().muted_foreground) })
            });
        let b = Button::new(self.id)
            .map(|b| b.ghost())
            // 주 동작 칩: 원색으로 채우지 않고 주색을 옅게 깐 바탕 + 주색 테두리·글자(대비 4.5:1 이상 유지)
            .when(self.kind == ChipKind::Primary, |b| {
                let t = cx.theme();
                b.bg(t.primary.opacity(0.14))
                    .border_1()
                    .border_color(t.primary.opacity(0.45))
                    .text_color(t.primary.blend(t.foreground.opacity(0.4)))
            })
            .xsmall()
            .h(layout::chip_h(cx))
            .map(|b| if icon_only { b.w(layout::chip_h(cx)).px_0() } else { b.px(layout::chip_pad_x(cx)) })
            .when_some(self.label, |b, l| b.accessibility_label(l))
            .when_some(self.selector, |b, s| b.debug_selector(move || s.clone()))
            .when(self.kind == ChipKind::Outline, |b| b.border_1().border_color(cx.theme().input))
            .when_some(self.color, |b, c| b.text_color(c))
            .child(content);
        if self.selected { chip_selected_style(b, cx) } else { b }
    }
}

/// 켜진 칩 모양(고스트 선택 바탕). [`Chip::selected`]와 같고, 이미 만든 단추에 건다.
pub fn chip_selected_style(b: Button, _cx: &App) -> Button {
    b.selected(true)
}

/// 아이콘만 있는 칩: 칩 높이 정사각(20), 아이콘 `size`(패널 도구 모음 `Medium` 14, 줄 안 보조 `Small` 12), 고스트.
/// 툴팁(접근성 이름 대신)·클릭은 부르는 쪽이 붙인다.
pub fn icon_chip(id: impl Into<ElementId>, name: impl Into<Icon>, size: IconSize, cx: &App) -> Button {
    let side = layout::chip_h(cx);
    Button::new(id).ghost().xsmall().size(side).p_0().child(icon(name, size, cx))
}

/// 확대·축소되는 캔버스(쿼리 빌더 표 상자 등) 안의 아이콘 칩: [`icon_chip`]과 같은 고스트 정사각이되 한 변 `side`와 아이콘을
/// 부르는 쪽이 배율을 곱해 준다.
pub fn zoomed_icon_chip(id: impl Into<ElementId>, icon: Icon, side: Pixels) -> Button {
    Button::new(id).ghost().xsmall().size(side).p_0().child(icon)
}

// ── 탭 줄 ────────────────────────────────────────────────────────────────────
//
// 문서 탭 줄(가운데)·도구 창 탭 줄(왼쪽·오른쪽·아래)·탭이 하나뿐인 패널 머리 줄이 **한 규격**이다(2026-10-26 사용자
// "좌우 사이드바와 가운데 워크스페이스의 탭 높이와 모양을 맞추자", docs/24 '탭 줄 규격').
//
// | 항목 | 값(UI 13px) |
// |---|---|
// | 줄 높이 | `bar_h` 32(아래 1px 선 포함) — 주 도구 모음·편집기 머리 줄과 같은 단계 |
// | 줄 바탕 / 아래 선 | `component.tab.bg`(= 패널 바탕) / `component.tab.under_border`(= 패널 사이 선) |
// | 줄 좌우 여백 | `gap_sm` 4 → 탭 글자가 `gap_sm + pad_x` = 12 = 목록 행 `row_pad_x`와 같은 세로줄 |
// | 탭 안쪽 여백 · 탭 사이 | `pad_x` 8 · `gap_sm` 4 |
// | 아이콘 · 아이콘+글자 | `IconSize::Medium` 14 · `gap_icon` 6 |
// | 글자 | UI 13, 보통 굵기, 고른 탭 `tab.fg` · 나머지 `tab.fg_muted` |
// | 고른 탭 | 아래 2px 주색 밑줄(둥근 모서리 없음) |
// | 마우스 올림 | 고르지 않은 탭에 `tab.hover_bg` |
// | 닫기 × | 탭 오른쪽 끝 [`close_button`], 고른 탭은 늘·나머지는 마우스를 올렸을 때 |

/// 탭 줄 색(`component.tab.*` 한 곳): 줄 바탕·마우스 올림·글자·보조 글자·밑줄·아래 선.
#[derive(Clone, Copy, Debug)]
pub struct TabColors {
    pub bg: Hsla,
    pub hover_bg: Hsla,
    pub fg: Hsla,
    pub fg_muted: Hsla,
    pub underline: Hsla,
    pub line: Hsla,
}

/// 지금 테마의 탭 줄 색.
pub fn tab_colors(cx: &App) -> TabColors {
    let t = &lumi_theme::tokens(crate::current_theme(cx)).component.tab;
    TabColors {
        bg: hsla(t.bg),
        hover_bg: hsla(t.hover_bg),
        fg: hsla(t.fg),
        fg_muted: hsla(t.fg_muted),
        underline: cx.theme().primary,
        line: hsla(t.under_border),
    }
}

/// 탭 줄 바탕: 높이 `bar_h`(아래 1px 선 포함), 탭 바탕, 좌우 `gap_sm`, 탭 사이 `gap_sm`, UI 글자.
/// 탭은 [`tab_item`], 나머지(숨기기 단추·`+`)는 부르는 쪽이 붙인다.
pub fn tab_strip(cx: &App) -> Div {
    let c = tab_colors(cx);
    h_flex()
        .flex_none()
        .w_full()
        .h(Bar::Bar.height(cx))
        .px(layout::gap_sm(cx))
        .gap(layout::gap_sm(cx))
        .items_center()
        .overflow_hidden()
        .bg(c.bg)
        .border_b_1()
        .border_color(c.line)
        .text_ui()
}

/// 탭 하나의 겉모양: 줄 높이 전체, 좌우 `pad_x`, 아이콘+글자 `gap_icon`, 글자색, 고른 탭 2px 주색 밑줄,
/// 고르지 않은 탭은 마우스를 올리면 바탕. `hover_group`은 닫기 칸의 "올렸을 때만 보임"에 쓴다.
pub fn tab_item(id: impl Into<ElementId>, active: bool, hover_group: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    let c = tab_colors(cx);
    h_flex()
        .id(id)
        .group(hover_group)
        .flex_none()
        .h_full()
        .overflow_hidden()
        .px(layout::pad_x(cx))
        .gap(layout::gap_icon(cx))
        .items_center()
        .cursor_pointer()
        .text_color(if active { c.fg } else { c.fg_muted })
        // 고른 탭 밑줄 2px(테두리 아래 변만 색이 있다)
        .border_b_2()
        .border_color(if active { c.underline } else { gpui_kit::transparent_black() })
        .when(!active, move |d| d.hover(move |s| s.bg(c.hover_bg).text_color(c.fg)))
}

/// 탭 아이콘(`IconSize::Medium`, 문서 탭 앞 아이콘도 같다).
pub fn tab_icon(name: impl Into<Icon>, cx: &App) -> Icon {
    icon(name, IconSize::Medium, cx)
}

/// 탭 제목 글(남는 폭에서 말줄임).
pub fn tab_title(title: impl Into<SharedString>) -> Div {
    div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_ui().child(title.into())
}

/// 탭을 끄는 동안 마우스 밑 상자(문서 탭·도구 창 탭 공용): 높이 `row_h`, 좌우 `pad_x`, (아이콘) + 이름,
/// 패널 바탕, 1px 주색 테두리, 각진 모서리.
pub fn tab_drag_ghost(icon_name: Option<Icon>, title: impl Into<SharedString>, cx: &App) -> Div {
    h_flex()
        .h(layout::row_h(cx))
        .px(layout::pad_x(cx))
        .gap(layout::gap_icon(cx))
        .items_center()
        .text_ui()
        .whitespace_nowrap()
        .text_color(cx.theme().foreground)
        .bg(tab_colors(cx).bg)
        .border_1()
        .border_color(cx.theme().primary)
        .opacity(0.9)
        .when_some(icon_name, |d, i| d.child(i.with_size(IconSize::Medium.size(cx))))
        .child(title.into())
}

// ── 빈 상태 ──────────────────────────────────────────────────────────────────

/// 빈 상태(U1·F7): 가운데, (아이콘) + 제목(UI 13 보조색) + (안내 12 보조색) + (단추). 모양 하나로 통일한다.
#[derive(IntoElement)]
pub struct EmptyState {
    title: SharedString,
    icon: Option<Icon>,
    hint: Option<SharedString>,
    action: Option<AnyElement>,
    selector: Option<SharedString>,
}

impl EmptyState {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self { title: title.into(), icon: None, hint: None, action: None, selector: None }
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// 아래 단추(주 단추 `small` 권장).
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }

    /// 시험용 선택자.
    pub fn debug_selector(mut self, selector: impl Into<SharedString>) -> Self {
        self.selector = Some(selector.into());
        self
    }
}

/// 빈 상태 줄임 함수: `empty_state(Some(아이콘), 제목, Some(안내))`.
pub fn empty_state(icon: Option<Lucide>, title: impl Into<SharedString>, hint: Option<SharedString>) -> EmptyState {
    let mut e = EmptyState::new(title);
    if let Some(i) = icon {
        e = e.icon(i);
    }
    if let Some(h) = hint {
        e = e.hint(h);
    }
    e
}

impl RenderOnce for EmptyState {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .size_full()
            .p(layout::row_pad_x(cx))
            .gap(layout::gap_sm(cx))
            .items_center()
            .justify_center()
            .text_color(muted)
            .when_some(self.selector, |d, s| d.debug_selector(move || s.to_string()))
            .when_some(self.icon, |d, i| d.child(i.with_size(IconSize::Large.size(cx)).text_color(muted)))
            .child(div().text_ui().text_center().child(self.title))
            .when_some(self.hint, |d, h| d.child(div().text_small().text_center().child(h)))
            .when_some(self.action, |d, a| d.child(div().pt(layout::gap_sm(cx)).child(a)))
    }
}

// ── 배지·상태 점 ─────────────────────────────────────────────────────────────

/// 배지·상태 점의 색조.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Error,
    Warning,
    Info,
    Success,
}

/// (글자, 바탕) 색. 상태색은 옅은 상태 바탕 + 상태 글자(대비 시험 `contrast_pairs`가 4.5 이상을 확인).
pub fn tone_colors(tone: Tone, cx: &App) -> (Hsla, Hsla) {
    let s = &lumi_theme::tokens(crate::current_theme(cx)).semantic;
    match tone {
        Tone::Neutral => (cx.theme().muted_foreground, hsla(s.surface.raised)),
        Tone::Error => (hsla(s.status.error.fg), hsla(s.status.error.bg)),
        Tone::Warning => (hsla(s.status.warning.fg), hsla(s.status.warning.bg)),
        Tone::Info => (hsla(s.status.info.fg), hsla(s.status.info.bg)),
        Tone::Success => (hsla(s.status.success.fg), hsla(s.status.success.bg)),
    }
}

/// 배지(비대화형, 칩 규격의 배지 변형): 높이 `layout::badge_h`(16), 최소 폭 = 높이, 좌우 `gap_sm`, 반지름 [`RADIUS_MINI`],
/// 작은 글씨 12 보통 굵기, 색조 바탕(`Neutral` = 낮은 대비 바탕 + 보조 글자). 목록 행·레퍼런스 줄 높이를 늘리지 않는다.
pub fn badge(text: impl Into<SharedString>, tone: Tone, cx: &App) -> Div {
    let (fg, bg) = tone_colors(tone, cx);
    let h = layout::badge_h(cx);
    div()
        .flex_none()
        .h(h)
        .min_w(h)
        .px(layout::gap_sm(cx))
        .flex()
        .items_center()
        .justify_center()
        .whitespace_nowrap()
        .rounded(RADIUS_MINI)
        .bg(bg)
        .text_color(fg)
        .text_small()
        .child(text.into())
}

/// 개수 배지(U6·F8): [`badge`]에 SEMIBOLD(숫자가 눈에 띄게 — 굵기는 UI 강조 굵기 하나).
pub fn count_badge(text: impl Into<SharedString>, tone: Tone, cx: &App) -> Div {
    badge(text, tone, cx).font_weight(FontWeight::SEMIBOLD)
}

/// 상태 점(실행 중·연결 상태): 지름 `round(UI × 6/13)`(6), 상태 글자색.
pub fn status_dot(tone: Tone, cx: &App) -> Div {
    let d = px(layout::scale(lumi_theme::ui_font_size(cx).as_f32(), 6.0));
    div().flex_none().size(d).rounded_full().bg(tone_colors(tone, cx).0)
}

// ── 심각도 ───────────────────────────────────────────────────────────────────

/// 심각도 아이콘(I5): 오류 `CircleX`, 경고 `TriangleAlert`, 정보 `Info`, 힌트 `Lightbulb`. (`OctagonAlert`는 쓰지 않는다)
pub fn severity_icon_name(s: DiagnosticSeverity) -> Lucide {
    match s {
        DiagnosticSeverity::Error => Lucide::CircleX,
        DiagnosticSeverity::Warning => Lucide::TriangleAlert,
        DiagnosticSeverity::Info => Lucide::Info,
        DiagnosticSeverity::Hint => Lucide::Lightbulb,
    }
}

/// 심각도 색: 편집기 밑줄·거터 표식과 같은 하이라이트 상태 색(라이트 경고 = `editor.warning_marker`).
pub fn severity_color(s: DiagnosticSeverity, cx: &App) -> Hsla {
    let status = &cx.theme().highlight_theme.style.status;
    match s {
        DiagnosticSeverity::Error => status.error(cx),
        DiagnosticSeverity::Warning => status.warning(cx),
        DiagnosticSeverity::Info | DiagnosticSeverity::Hint => status.info(cx),
    }
}

/// 색을 칠한 심각도 아이콘(기본 크기 `Medium` 14).
pub fn severity_icon(s: DiagnosticSeverity, size: IconSize, cx: &App) -> Icon {
    icon(severity_icon_name(s), size, cx).text_color(severity_color(s, cx))
}

// ── 선택 줄 ──────────────────────────────────────────────────────────────────

/// 선택 줄 바탕(S5): 목록에 초점이 있으면 선택색, 없으면 흐린 선택색(`selection.inactive`).
pub fn selection_bg(focused: bool, cx: &App) -> Hsla {
    let t = lumi_theme::tokens(crate::current_theme(cx));
    hsla(if focused { t.component.list.selection_bg } else { t.semantic.selection.inactive })
}

/// 목록 행 바탕: 고른 행만 [`selection_bg`], 나머지는 없음(호버는 부르는 쪽이 `list_hover`).
pub fn row_bg(selected: bool, focused: bool, cx: &App) -> Option<Hsla> {
    selected.then(|| selection_bg(focused, cx))
}

// ── 글자 ─────────────────────────────────────────────────────────────────────

/// 섹션 제목(F5): 작은 글씨 12 · SEMIBOLD · 보조색.
pub fn section_title(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_ui().font_weight(FontWeight::SEMIBOLD).text_color(cx.theme().muted_foreground).child(text.into())
}

#[cfg(test)]
mod tests {
    // `use super::*`는 gpui 의 `test` 매크로까지 가져와 `#[test]`가 그것으로 풀린다
    use super::{DiagnosticSeverity, Lucide, severity_icon_name, tooltip_text};

    /// [`icon_button_size`]가 기대는 포크 규칙(`Size::Size(v)` → 아이콘 `v × 0.75`)이 그대로인지(업스트림 병합 확인용).
    #[test]
    fn 포크_단추의_아이콘_비율이_그대로다() {
        let src = include_str!("../../../../forks/gpui-component/crates/component/src/button/button.rs");
        assert!(src.contains("Size::Size(v) => Size::Size(v * 0.75)"), "포크 Button 아이콘 크기 규칙이 바뀌었다 — ICON_IN_BUTTON 확인");
    }

    #[test]
    fn 툴팁_글은_말줄임표를_뗀다() {
        assert_eq!(tooltip_text("열기..."), "열기");
        assert_eq!(tooltip_text("Open…"), "Open");
        assert_eq!(tooltip_text("저장"), "저장");
        assert_eq!(tooltip_text("확대/축소 ..."), "확대/축소");
    }

    #[test]
    fn 심각도_아이콘은_세_가지로_통일한다() {
        assert!(matches!(severity_icon_name(DiagnosticSeverity::Error), Lucide::CircleX));
        assert!(matches!(severity_icon_name(DiagnosticSeverity::Warning), Lucide::TriangleAlert));
        assert!(matches!(severity_icon_name(DiagnosticSeverity::Info), Lucide::Info));
    }
}

/// Splitter line look shared by every resizable split in an app: an always visible 1px line (theme `border`) that turns
/// `primary` while hovered or dragged - the same as the editor split and docking splitters. `axis` is the group's axis
/// (`Horizontal` = panels side by side, vertical line). A border edge, not a background bar, so it stays one device pixel
/// at 1.25x / 1.5x.
pub fn split_line_appearance(axis: gpui_kit::Axis) -> gpui_kit::base::ResizeHandleRenderer {
    std::rc::Rc::new(move |handle: &gpui_kit::base::ResizeHandleContext, _: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
        let color = if handle.state() != gpui_kit::base::ResizeHandleState::Idle { cx.theme().primary } else { cx.theme().border };
        Some(match axis {
            gpui_kit::Axis::Vertical => gpui_kit::div().flex_none().w_full().h(lumi_theme::layout::LINE).border_t_1().border_color(color).into_any_element(),
            gpui_kit::Axis::Horizontal => gpui_kit::div().flex_none().h_full().w(lumi_theme::layout::LINE).border_l_1().border_color(color).into_any_element(),
        })
    })
}
