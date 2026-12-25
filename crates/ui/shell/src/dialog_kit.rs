//! 대화상자 공용 틀(docs/32-ux-audit-dialogs.md 9절 '표준안', 8절 묶음 A).
//!
//! 대화상자마다 따로 정하던 폭·라벨 열·설명 글·경로칸·섹션 제목·Enter/바깥 누르기/초점/F1 을 한 곳에서 정한다.
//! 치수는 [`lumi_theme::layout::scale`](UI 글꼴 비례 = 확대·축소를 따름)로 만든다.
//!
//! - **폭** [`DialogWidth`] 6종: XS 440(칸 하나·비밀) · S 520(짧은 확인) · M 600(보통 양식) · L 680(큰 양식·목록·문장 미리 보기)
//!   · XL 760(SQL 미리 보기·체크 목록) · XXL 900(표·매핑). 옛 17종은 [`DialogWidth::nearest`].
//! - **라벨 열** [`LabelWidth`]: 짧은 라벨 100 · 긴 라벨 140. [`field_row`]·[`field_row_top`](여러 줄 칸).
//! - **설명 글** 한 모양 [`hint_text`](작은 글씨 muted), 경고 [`warn_text`], 오류 [`error_text`]. 대화상자마다 최대 한 줄.
//! - **섹션 제목** [`section`](위 1px 선 + [`chrome::section_title`]).
//! - **경로칸** [`path_field`](입력란 + "찾아보기...", 키 `common.browse`).
//! - **입력 양식** [`form_dialog`]: F1 문맥(필수) · 제목(빌더 안에서 번역) · 폭 · **Enter = 주 동작**(`on_submit`, `false`면 닫지 않음)
//!   · **바깥 누르기로 닫지 않음** · 첫 칸 초점 · Esc = 취소. 주 단추는 [`FormSubmit::button`]으로 Enter 와 같은 길을 탄다.
//!
//! ```ignore
//! use lumi_shell::dialog_kit::{self, DialogWidth, LabelWidth};
//! let form = dialog_kit::form_dialog("HelpWorkspace", || t!("workspace.new_file.title").into())
//!     .width(DialogWidth::Xs)
//!     .initial_focus(name.focus_handle(cx))
//!     .on_submit(move |window, cx| view.update(cx, |v, cx| v.save(window, cx)));   // true = 닫기
//! let submit = form.submitter();
//! form.open(window, cx, move |d, _, cx| {
//!     d.child(
//!         v_flex().gap(dialog_kit::row_gap(cx))
//!             .child(dialog_kit::field_row(t!("workspace.name"), LabelWidth::Short, Input::new(&name).small(), cx))
//!             .child(dialog_kit::button_row(cx).ok(submit.button("ws-ok", t!("common.save"))).cancel(dialog_kit::cancel_button("ws-cancel"))),
//!     )
//! });
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    dialog::{Cancel, Confirm, Dialog},
    h_flex,
    input::{Input, InputState},
};
use gpui_kit::*;
use gpui_kit::prelude::FluentBuilder as _;
use lumi_i18n::t;
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout;

use crate::chrome::{self, Line};

// ── 폭 ───────────────────────────────────────────────────────────────────────

/// 대화상자 폭 6종(UI 13px 기준 값, 글꼴 비례).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DialogWidth {
    /// 440: 칸 하나·비밀번호·이름
    Xs,
    /// 520: 짧은 확인·질문(경고 대화상자 420 도 여기로)
    S,
    /// 600: 보통 입력 양식
    M,
    /// 680: 큰 양식·목록·문장 미리 보기
    L,
    /// 760: SQL 미리 보기·체크 목록
    Xl,
    /// 900: 표·열 매핑
    Xxl,
}

impl DialogWidth {
    pub const ALL: [DialogWidth; 6] = [Self::Xs, Self::S, Self::M, Self::L, Self::Xl, Self::Xxl];

    /// UI 13px 일 때의 폭.
    pub const fn base(self) -> f32 {
        match self {
            Self::Xs => 440.,
            Self::S => 520.,
            Self::M => 600.,
            Self::L => 680.,
            Self::Xl => 760.,
            Self::Xxl => 900.,
        }
    }

    /// 지금 UI 글꼴에서의 폭(정수 px).
    pub fn px(self, cx: &App) -> Pixels {
        px(layout::scale(lumi_theme::ui_font_size(cx).as_f32(), self.base()))
    }

    /// 옛 폭(420~900, 17종)을 6종으로 옮길 때의 출발점: 가장 가까운 폭(같으면 넓은 쪽).
    /// 입력이 많으면 한 단계 넓게 고른다(docs/32 대화상자 9절 표).
    pub fn nearest(old: f32) -> Self {
        let mut best = Self::Xs;
        for w in Self::ALL {
            if (w.base() - old).abs() <= (best.base() - old).abs() {
                best = w;
            }
        }
        best
    }
}

/// 라벨 열 너비 2종(UI 13px 기준, 글꼴 비례).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelWidth {
    /// 100: 짧은 라벨(파일·대상·이름)
    Short,
    /// 140: 긴 라벨(설정·MCP·AI 같은 긴 낱말)
    Long,
}

impl LabelWidth {
    pub const fn base(self) -> f32 {
        match self {
            Self::Short => 100.,
            Self::Long => 140.,
        }
    }

    pub fn px(self, cx: &App) -> Pixels {
        px(layout::scale(lumi_theme::ui_font_size(cx).as_f32(), self.base()))
    }
}

// ── 간격 ─────────────────────────────────────────────────────────────────────

/// 줄 사이 간격(8).
pub fn row_gap(cx: &App) -> Pixels {
    layout::gap_md(cx)
}

/// 묶음 사이 간격(12).
pub fn group_gap(cx: &App) -> Pixels {
    px(layout::scale(lumi_theme::ui_font_size(cx).as_f32(), 12.))
}

/// 라벨–칸 간격(12).
pub fn label_gap(cx: &App) -> Pixels {
    group_gap(cx)
}

// ── 줄 ───────────────────────────────────────────────────────────────────────

fn label_cell(label: impl Into<SharedString>, width: LabelWidth, cx: &App) -> Div {
    div().w(width.px(cx)).flex_none().text_ui().child(label.into())
}

/// 라벨 + 칸 한 줄(라벨 왼쪽, 세로 가운데). 칸은 남은 폭을 채운다.
pub fn field_row(label: impl Into<SharedString>, width: LabelWidth, control: impl IntoElement, cx: &App) -> Div {
    h_flex()
        .w_full()
        .gap(label_gap(cx))
        .items_center()
        .child(label_cell(label, width, cx))
        .child(div().flex_1().min_w_0().child(control))
}

/// [`field_row`]의 여러 줄 칸 꼴(라벨을 위에 맞춘다).
pub fn field_row_top(label: impl Into<SharedString>, width: LabelWidth, control: impl IntoElement, cx: &App) -> Div {
    h_flex()
        .w_full()
        .gap(label_gap(cx))
        .items_start()
        .child(label_cell(label, width, cx))
        .child(div().flex_1().min_w_0().child(control))
}

/// 설명 글 한 모양: 작은 글씨 · 보조색. 대화상자마다 최대 한 줄(docs/32 대화상자 9절 '설명 문장').
pub fn hint_text(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_small().text_color(cx.theme().muted_foreground).child(text.into())
}

/// 경고 글(UI 글씨 · 경고색): 되돌릴 수 없는 결과·보안.
pub fn warn_text(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_ui().text_color(cx.theme().warning).child(text.into())
}

/// 오류 글(UI 글씨 · 위험색): 칸 바로 아래나 단추 줄 바로 위 한 곳.
pub fn error_text(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_ui().text_color(cx.theme().danger).child(text.into())
}

/// 섹션 제목: 위 1px 안쪽 선 + 작은 글씨 SEMIBOLD 보조색([`chrome::section_title`]).
///
/// **맨 위(첫) 구역에는 쓰지 않는다** — 위에 구분할 것이 없으니 선을 그리지 않는 [`section_first`]를 쓴다.
pub fn section(title: impl Into<SharedString>, cx: &App) -> Div {
    section_first(title, cx).pt(row_gap(cx)).border_t_1().border_color(chrome::line_color(Line::Inner, cx))
}

/// 맨 위 구역 제목: [`section`]과 같되 위 선이 없다(선은 구역을 **나누는** 것이라 처음에는 그리지 않는다).
/// 위 여백도 두지 않는다(대화상자·패널 안쪽 여백이 이미 있다).
pub fn section_first(title: impl Into<SharedString>, cx: &App) -> Div {
    div().w_full().child(chrome::section_title(title, cx))
}

/// 묶음 안쪽 들여쓰기(설정 패널의 그룹 항목이 그룹 이름보다 이만큼 안쪽이다).
pub fn group_indent(cx: &App) -> Pixels {
    group_gap(cx)
}

/// 그룹 머리 줄(설정 패널): `그룹명 ········(점선)` 한 줄. 항목은 이 머리보다 [`group_indent`]만큼 들여 쓴다 — 머리가 왼쪽으로
/// 그만큼 나와 있고(음수 여백), 패널 틀([`crate::settings_dialog::SettingsFrame::grouped`])이 항목 쪽 왼쪽 여백을 늘린다.
/// 틀이 `grouped`가 아니면 쓰지 않는다. 맨 위 그룹은 [`group_first`].
pub fn group(title: impl Into<SharedString>, cx: &App) -> Div {
    group_first(title, cx).pt(row_gap(cx))
}

/// 맨 위 그룹 머리 줄(위 여백 없음).
pub fn group_first(title: impl Into<SharedString>, cx: &App) -> Div {
    h_flex()
        .items_center()
        .gap(layout::gap_md(cx))
        .ml(-group_indent(cx))
        .child(chrome::section_title(title, cx))
        .child(div().flex_1().min_w_0().h(layout::LINE).border_t_1().border_dashed().border_color(chrome::line_color(Line::Inner, cx)))
}

/// 경로칸: ``[입력란 ……][찾아보기...]``. 입력란 Enter 는 대화상자 주 동작으로 간다(경로를 읽어야 하면 `on_submit`에서).
pub fn path_field(
    input: &Entity<InputState>,
    browse_id: impl Into<ElementId>,
    on_browse: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    h_flex()
        .w_full()
        .gap(layout::gap_md(cx))
        .items_center()
        .child(div().flex_1().min_w_0().child(Input::new(input).small()))
        .child(Button::new(browse_id).small().outline().label(t!("common.browse")).on_click(on_browse))
}

/// 단추 줄(footer): **한국어 Windows 관례 — 긍정 → 부정, 왼쪽 → 오른쪽**(2026-10-25 사용자 결정, Microsoft 한국어
/// 가이드). 묶음은 오른쪽 정렬이고 그 안의 순서는 늘 `[주 동작] [다른 동작…] [취소·닫기]`다(예: [확인] [취소],
/// [예] [아니오], [저장] [저장 안 함] [취소]). 호출 순서와 상관없이 역할([`ButtonRow::ok`]·[`ButtonRow::other`]·
/// [`ButtonRow::cancel`])로 자리를 정한다.
///
/// 모든 단추는 같은 높이([`layout::dialog_button_h`])와 같은 폭(최소 [`layout::dialog_button_w`], 더 긴 문구가 있으면
/// 그 묶음 안에서 가장 긴 것)이다. 보조 단추(연결 시험·복사 등)는 [`button_row_with_left`]의 왼쪽에 두며 크기를 맞추지 않는다.
pub fn button_row(cx: &App) -> ButtonRow {
    // 푸터 영역: 단추 줄 위에 점선 수평선(2026-11-07 사용자 결정)
    let mut row = ButtonRow::new(cx).pt(row_gap(cx));
    row.dashed = true;
    row
}

/// 왼쪽 끝에 보조 단추(들)를 두는 단추 줄. 오른쪽 묶음은 [`ButtonRow::ok`]·[`ButtonRow::cancel`]로 넣는다.
pub fn button_row_with_left(left: impl IntoElement, cx: &App) -> ButtonRow {
    let mut row = button_row(cx);
    row.left.push(left.into_any_element());
    row
}

/// 경고 대화상자(`AlertDialog::footer`)용 단추 줄: 위 여백 없이 가운데 정렬(포크 경고 대화상자 모양), 순서·크기 규칙은 같다.
pub fn alert_button_row(cx: &App) -> ButtonRow {
    // 2026-10-26 결정: 경고 대화상자도 오른쪽 정렬(일반 대화상자와 같다).
    ButtonRow::new(cx)
}

/// 경고 대화상자의 표준 [주 동작] [취소] 꼬리(`AlertDialog::footer`에 넣는다). 누르면 대화상자의 `on_ok`·`on_cancel`로 간다
/// (포크 기본 꼬리와 같은 길: `Confirm`·`Cancel` 액션). 포크 기본 꼬리 대신 이것을 써야 단추 크기 규칙을 따른다.
pub fn alert_footer(
    ok: impl Into<SharedString>,
    ok_variant: ButtonVariant,
    cancel: impl Into<SharedString>,
    cx: &App,
) -> ButtonRow {
    alert_button_row(cx)
        .ok(Button::new("ok").label(ok).with_variant(ok_variant).on_click(|_, window, cx| {
            window.dispatch_action(Box::new(Confirm { secondary: false }), cx)
        }))
        .cancel(Button::new("cancel").outline().label(cancel).on_click(|_, window, cx| window.dispatch_action(Box::new(Cancel), cx)))
}

/// 대화상자 단추 줄. [`button_row`]·[`button_row_with_left`]·[`alert_button_row`]로 만든다.
///
/// `.child(..)`로 넣은 것은 [`ButtonRow::other`]처럼 가운데 자리(주 동작과 취소 사이)에 넣은 차례대로 놓인다.
#[derive(IntoElement)]
pub struct ButtonRow {
    style: StyleRefinement,
    left: Vec<AnyElement>,
    ok: Vec<AnyElement>,
    other: Vec<AnyElement>,
    cancel: Vec<AnyElement>,
    center: bool,
    /// 위에 점선 수평선을 그린다(푸터 구분).
    dashed: bool,
    gap: Pixels,
    button_h: Pixels,
    button_w: Pixels,
    /// 주 동작 단추의 테두리 색(테마 강조색).
    accent: Hsla,
}

impl ButtonRow {
    fn new(cx: &App) -> Self {
        Self {
            accent: cx.theme().primary,
            style: StyleRefinement::default(),
            left: Vec::new(),
            ok: Vec::new(),
            other: Vec::new(),
            cancel: Vec::new(),
            center: false,
            dashed: false,
            gap: layout::gap_md(cx),
            button_h: layout::dialog_button_h(cx),
            button_w: layout::dialog_button_w(cx),
        }
    }

    fn sized(&self, b: Button) -> AnyElement {
        b.h(self.button_h).min_w(self.button_w).into_any_element()
    }

    /// 대화상자 단추는 색으로 채우지 않는다(2026-11-12 사용자: 「버튼의 배경색을 화려하게 쓰면 안 된다, 표준 방식을 따른다」).
    /// 부르는 쪽이 `.primary()`·`.danger()` 로 넘겨도 여기서 보통 단추(외곽선)로 돌린다 — 앱마다 고치지 않고 한 곳에서.
    fn plain(b: Button) -> Button {
        b.with_variant(ButtonVariant::Default).outline()
    }

    /// 왼쪽 끝(보조 단추·안내 글). 크기를 맞추지 않는다.
    pub fn left(mut self, e: impl IntoElement) -> Self {
        self.left.push(e.into_any_element());
        self
    }

    /// 주 동작(확인·저장·실행·삭제 …): 묶음 맨 왼쪽.
    pub fn ok(mut self, b: Button) -> Self {
        // 주 동작: 같은 보통 단추에 강조색 테두리만(Windows 의 기본 단추 표시와 같은 방식)
        let e = self.sized(Self::plain(b).border_color(self.accent));
        self.ok.push(e);
        self
    }

    /// 주 동작과 취소 사이(예: '저장 안 함', '덮어쓰기'). 넣은 차례대로.
    pub fn other(mut self, b: Button) -> Self {
        let e = self.sized(Self::plain(b));
        self.other.push(e);
        self
    }

    /// 취소·닫기·아니오: 묶음 맨 오른쪽.
    pub fn cancel(mut self, b: Button) -> Self {
        let e = self.sized(Self::plain(b));
        self.cancel.push(e);
        self
    }

    /// 조건이 맞을 때만 [`Self::ok`].
    pub fn ok_if(self, yes: bool, b: impl FnOnce() -> Button) -> Self {
        if yes { self.ok(b()) } else { self }
    }

    /// 조건이 맞을 때만 [`Self::other`].
    pub fn other_if(self, yes: bool, b: impl FnOnce() -> Button) -> Self {
        if yes { self.other(b()) } else { self }
    }

    /// 조건이 맞을 때만 [`Self::cancel`].
    pub fn cancel_if(self, yes: bool, b: impl FnOnce() -> Button) -> Self {
        if yes { self.cancel(b()) } else { self }
    }

    /// 오른쪽 묶음의 단추 수(시험용).
    pub fn button_count(&self) -> usize {
        self.ok.len() + self.other.len() + self.cancel.len()
    }
}

impl ParentElement for ButtonRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.other.extend(elements);
    }
}

impl Styled for ButtonRow {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ButtonRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let n = self.ok.len() + self.other.len() + self.cancel.len();
        let has_left = !self.left.is_empty();
        // 같은 폭: `minmax(min-content, 1fr)` 열 n 개 — 묶음이 내용 폭으로 줄 때 1fr 은 가장 넓은 단추에 맞춰진다.
        let group = div()
            .flex_none()
            .grid()
            .grid_cols_min_content(n.max(1) as u16)
            .gap(self.gap)
            .children(self.ok)
            .children(self.other)
            .children(self.cancel);
        let mut row = h_flex().w_full().gap(self.gap).items_center();
        if self.dashed {
            // 점선은 옅게(2026-11-07 사용자: 너무 진함) — 테두리 색의 절반 농도
            row = row.border_t(px(0.5)).border_dashed().border_color(cx.theme().border.opacity(0.5));
        }
        row = if self.center && !has_left { row.justify_center() } else { row.justify_end() };
        let mut row = row.children(self.left).when(has_left, |r| r.child(div().flex_1())).when(n > 0, |r| r.child(group));
        gpui_kit::Refineable::refine(row.style(), &self.style);
        row
    }
}

/// 표준 [취소] 단추(outline). 누르면 대화상자의 취소(Esc 와 같음, `on_cancel`)로 간다. [`ButtonRow::cancel`]에 넣는다.
pub fn cancel_button(id: impl Into<ElementId>) -> Button {
    Button::new(id).outline().label(t!("common.cancel")).on_click(|_, window, cx| window.dispatch_action(Box::new(Cancel), cx))
}

/// 표준 [닫기] 단추(outline, 취소와 같은 길). [`ButtonRow::cancel`]에 넣는다.
pub fn close_button(id: impl Into<ElementId>) -> Button {
    Button::new(id).outline().label(t!("common.close")).on_click(|_, window, cx| window.dispatch_action(Box::new(Cancel), cx))
}

// ── 입력 양식 ────────────────────────────────────────────────────────────────

type Submit = Rc<dyn Fn(&mut Window, &mut App) -> bool>;
type Act = Rc<dyn Fn(&mut Window, &mut App)>;
type Text = Rc<dyn Fn() -> SharedString>;

/// 주 동작 손잡이. Enter(`on_ok`)와 주 단추가 같은 처리기를 부른다.
#[derive(Clone, Default)]
pub struct FormSubmit(Rc<RefCell<Option<Submit>>>);

impl FormSubmit {
    /// 주 동작을 실행한다. `true`(성공)면 대화상자를 닫는다. 처리기가 없으면 닫는다.
    pub fn run(&self, window: &mut Window, cx: &mut App) {
        if self.call(window, cx) {
            window.close_dialog(cx);
        }
    }

    fn call(&self, window: &mut Window, cx: &mut App) -> bool {
        let f = self.0.borrow().clone();
        f.is_none_or(|f| f(window, cx))
    }

    /// 주 단추(primary). 누르기 = Enter 와 같은 주 동작.
    pub fn button(&self, id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
        let s = self.clone();
        Button::new(id).primary().label(label).on_click(move |_, window, cx| s.run(window, cx))
    }

    /// 위험한 주 단추(danger, 권한을 주거나 되돌릴 수 없는 동작). 이런 대화상자는 [`FormDialog::enter_submits`]를 끈다.
    pub fn danger_button(&self, id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
        let s = self.clone();
        Button::new(id).danger().label(label).on_click(move |_, window, cx| s.run(window, cx))
    }
}

/// 입력 양식 대화상자 빌더. [`form_dialog`]로 만든다.
pub struct FormDialog {
    help: &'static str,
    title: Text,
    width: DialogWidth,
    submit: FormSubmit,
    cancel: Option<Act>,
    /// 취소를 막는 검사(`false` = 닫지 않음).
    guard: Option<Submit>,
    focus: Option<FocusHandle>,
    outside_closes: bool,
    enter_submits: bool,
}

/// F1 문맥 이름 검사: `Help` 로 시작하는 문맥만(앱 `help::DIALOG_PAGES` 표가 쪽을 고른다).
pub fn check_help_context(help: &str) {
    assert!(
        help.len() > 4 && help.starts_with("Help") && help[4..].chars().all(|c| c.is_ascii_alphanumeric()),
        "대화상자 F1 문맥은 Help<이름> 이어야 한다: {help:?}"
    );
}

/// 입력 양식 대화상자. **F1 문맥(`Help…`)은 필수**이고, 제목은 그릴 때마다 `title()`로 번역한다(열린 채 언어를 바꾸면 따라온다).
///
/// 기본값: 폭 M, Enter = 주 동작(`on_submit`), 바깥 누르기로 닫지 않음, Esc = 취소, × 단추 있음.
pub fn form_dialog(help: &'static str, title: impl Fn() -> SharedString + 'static) -> FormDialog {
    check_help_context(help);
    FormDialog {
        help,
        title: Rc::new(title),
        width: DialogWidth::M,
        submit: FormSubmit::default(),
        cancel: None,
        guard: None,
        focus: None,
        outside_closes: false,
        enter_submits: true,
    }
}

impl FormDialog {
    pub fn width(mut self, width: DialogWidth) -> Self {
        self.width = width;
        self
    }

    /// 주 동작(Enter·주 단추). `true` = 닫기, `false` = 그대로 둔다(검증 실패 — 오류는 대화상자 안에 보인다).
    pub fn on_submit(self, f: impl Fn(&mut Window, &mut App) -> bool + 'static) -> Self {
        *self.submit.0.borrow_mut() = Some(Rc::new(f));
        self
    }

    /// 취소(Esc·취소 단추·×)로 닫힐 때.
    pub fn on_cancel(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.cancel = Some(Rc::new(f));
        self
    }

    /// 취소(Esc·취소 단추·×) 전에 묻는다: `false`면 닫지 않는다(고친 것을 버릴지 확인을 띄우는 창). 확인 뒤 닫을 때는
    /// `window.close_dialog`를 부른다(이 검사를 거치지 않는다).
    pub fn cancel_guard(mut self, f: impl Fn(&mut Window, &mut App) -> bool + 'static) -> Self {
        self.guard = Some(Rc::new(f));
        self
    }

    /// 연 바로 뒤 초점을 줄 곳(보통 첫 입력란: `state.focus_handle(cx)`). 없으면 대화상자 자체.
    pub fn initial_focus(mut self, handle: FocusHandle) -> Self {
        self.focus = Some(handle);
        self
    }

    /// 바깥을 눌러 닫을 수 있는가(정보·목록형만 `true`). 기본 `false`.
    pub fn outside_closes(mut self, yes: bool) -> Self {
        self.outside_closes = yes;
        self
    }

    /// Enter 가 주 동작을 실행하는가. 기본 `true`. 권한·위험 대화상자는 `false`(Enter 무시, 단추로만).
    pub fn enter_submits(mut self, yes: bool) -> Self {
        self.enter_submits = yes;
        self
    }

    /// 주 동작 손잡이(주 단추를 만들 때).
    pub fn submitter(&self) -> FormSubmit {
        self.submit.clone()
    }

    /// 연다. `content`는 그릴 때마다 불린다(본문·단추를 넣는다. 제목·폭·문맥은 이미 들어 있다).
    pub fn open(self, window: &mut Window, cx: &mut App, content: impl Fn(Dialog, &mut Window, &mut App) -> Dialog + 'static) {
        let FormDialog { help, title, width, submit, cancel, guard, focus, outside_closes, enter_submits } = self;
        window.open_dialog(cx, move |d, window, cx| {
            let (s, c, g) = (submit.clone(), cancel.clone(), guard.clone());
            let d = d
                .key_context(help)
                .w(width.px(cx))
                // 단추 줄 아래 여백을 줄인다(기본 16px + 포커스 링 여유 3px가 너무 넓었다, 2026-11-07)
                .pb(px(4.))
                .title(title())
                .overlay_closable(outside_closes)
                .on_ok(move |_, window, cx| enter_submits && s.call(window, cx))
                .on_cancel(move |_, window, cx| {
                    if g.as_ref().is_some_and(|g| !g(window, cx)) {
                        return false;
                    }
                    if let Some(c) = &c {
                        c(window, cx);
                    }
                    true
                });
            content(d, window, cx)
        });
        if let Some(h) = focus {
            h.focus(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DialogWidth, LabelWidth, check_help_context};

    /// 표준 폭 6종(docs/32 대화상자 9절)과 옛 폭 옮기기 표.
    #[test]
    fn 폭은_여섯_가지이고_옛_폭은_가까운_쪽으로_옮긴다() {
        let bases: Vec<f32> = DialogWidth::ALL.iter().map(|w| w.base()).collect();
        assert_eq!(bases, [440., 520., 600., 680., 760., 900.]);
        for (old, want) in [
            (420., DialogWidth::Xs),
            (448., DialogWidth::Xs),
            (480., DialogWidth::S),
            (560., DialogWidth::M),
            (580., DialogWidth::M),
            (620., DialogWidth::M),
            (640., DialogWidth::L),
            (720., DialogWidth::Xl),
            (820., DialogWidth::Xl),
            (880., DialogWidth::Xxl),
        ] {
            assert_eq!(DialogWidth::nearest(old), want, "{old}");
        }
        assert_eq!((LabelWidth::Short.base(), LabelWidth::Long.base()), (100., 140.));
    }

    #[test]
    fn f1_문맥은_help_이름이다() {
        check_help_context("HelpWorkspace");
        for bad in ["", "Help", "Workspace", "Help Workspace", "help_x"] {
            assert!(std::panic::catch_unwind(|| check_help_context(bad)).is_err(), "{bad:?}");
        }
    }
}
