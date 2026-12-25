//! 되돌릴 수 없는 작업의 확인 대화상자(docs/32-ux-audit-behavior.md 3.2 '확인 표준', 구현 상태 'P1 안전').
//!
//! 규칙: **Enter 로 파괴하지 않는다.**
//!
//! - 단추 순서는 한국식 [파괴] [취소](긍정 → 부정, 왼쪽 → 오른쪽)이고 기본 초점은 오른쪽 [취소] 단추다. Enter 는 초점이 있는 단추를 누른 것과 같다: 처음엔 취소(닫기)다.
//! - 파괴 단추(빨강)는 마우스로 누르거나, Tab 으로 초점을 옮긴 뒤 Enter·Space 로만 실행한다.
//! - Esc 는 늘 취소다.
//! - **2단계 확인(2026-11-07)**: 파괴 단추를 누르면(마우스·Tab → Enter·Space) 바로 실행하지 않고 무장한다 — 단추 글이
//!   `삭제 (5)` → … → `(1)`로 1초마다 줄고, 그 사이 다시 누르면 실행, 0 이 되면 풀린다(실행 안 함). 초는 설정
//!   `[confirm] danger_countdown_secs`(기본 5, 0 = 끔, [`crate::msgbox::danger_countdown_secs`]).
//!
//! 포크 대화상자는 `Dialog` 문맥에서 Enter 를 `Confirm` 액션에 묶는다(`gpui-base` `dialog.rs`). 키 바인딩이 초점 단추의
//! Enter 누르기보다 먼저 이기므로, `on_ok`가 "지금 초점이 파괴 단추인가"를 보고 실행·취소를 고른다([`DangerKeys`]).
//! 단추 초점 핸들은 포크 `Button::with_focus_handle`(lumiStudio 수정)로 넘긴다.
//!
//! 쓰는 법: 경고 대화상자 꼴이면 [`open_destructive`], 직접 그린 대화상자면 [`DangerKeys`]로 단추에 초점을 달고
//! `on_ok`에서 [`DangerKeys::enter_runs_danger`]를 본다. 새 코드는 [`crate::msgbox::confirm_destructive`]를 쓴다(같은 규칙).
//!
//! 모양은 표준 메시지 상자(`msgbox.rs`, 2026-11-07)를 따른다: 경고 아이콘 + 보통 글자색 본문 + 단추 띠([`crate::msgbox::alert_chrome`]·
//! [`crate::msgbox::band`]). 호출처(`content`·`ok`·`on_confirm`)는 그대로다.
//!
//! 폭(2026-11-14): `content`가 설명을 **글**로 넘기면(`description(String)` 등) 표준 메시지 상자와 같은 규칙으로 내용에 맞춘다
//! (최소 340 ~ 최대 560, 포크 `AlertDialog::description_text`). 요소를 넘기면 예전 448 그대로.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::{AlertDialog, Cancel, Confirm},
};
use gpui_kit::*;
use lumi_i18n::t;

/// 취소·파괴 두 단추의 초점 핸들과 "마우스·Space 로 파괴 단추를 눌렀다" 표시.
#[derive(Clone)]
pub struct DangerKeys {
    pub cancel: FocusHandle,
    pub danger: FocusHandle,
    armed: Rc<Cell<bool>>,
    /// 파괴 단추 2단계 확인(카운트다운, `msgbox::DangerArm`). [`open_destructive`]가 쓴다. 직접 그린 대화상자는
    /// `enter_runs_danger`만 보므로 카운트다운이 걸리지 않는다(예전 그대로).
    pub countdown: crate::msgbox::DangerArm,
}

impl DangerKeys {
    pub fn new(cx: &mut App) -> Self {
        Self { cancel: cx.focus_handle(), danger: cx.focus_handle(), armed: Rc::default(), countdown: Default::default() }
    }

    /// 기본 초점을 취소 단추에 둔다(대화상자를 연 바로 뒤에 부른다).
    pub fn focus_cancel(&self, window: &mut Window, cx: &mut App) {
        self.cancel.focus(window, cx);
    }

    /// 확인(`Confirm`, Enter 또는 파괴 단추 누르기)이 파괴를 실행해야 하는가: 파괴 단추를 눌렀거나 그 단추에 초점이 있다.
    /// 아니면 취소로 다룬다(취소 단추 초점에서 Enter).
    pub fn enter_runs_danger(&self, window: &Window) -> bool {
        self.armed.replace(false) || self.danger.is_focused(window)
    }

    /// 파괴 단추를 눌렀다(마우스·Space). 대화상자에 `Confirm`을 보낸다(그 대화상자의 `on_ok`가 실행한다).
    pub fn press_danger(&self, window: &mut Window, cx: &mut App) {
        self.armed.set(true);
        self.danger.dispatch_action(&Confirm { secondary: false }, window, cx);
    }

    /// 취소 단추를 눌렀다. 대화상자에 `Cancel`을 보낸다.
    pub fn press_cancel(&self, window: &mut Window, cx: &mut App) {
        self.cancel.dispatch_action(&Cancel, window, cx);
    }

    /// 표준 [취소] 단추(초점 핸들을 단다). `id`는 시험 선택자로도 쓴다(`debug_bounds`).
    pub fn cancel_button(&self, id: &'static str, label: impl Into<SharedString>) -> Button {
        let keys = self.clone();
        Button::new(id).debug_selector(move || id.to_string()).label(label).with_focus_handle(&self.cancel).on_click(move |_, window, cx| keys.press_cancel(window, cx))
    }

    /// 표준 파괴 단추(빨강, 초점 핸들을 단다). 카운트다운 무장 중이면 `삭제 (5)`·툴팁 "다시 누르면 실행합니다".
    pub fn danger_button(&self, id: &'static str, label: impl Into<SharedString>) -> Button {
        let keys = self.clone();
        let label: SharedString = label.into();
        let b = Button::new(id).debug_selector(move || id.to_string()).danger().with_focus_handle(&self.danger).on_click(move |_, window, cx| keys.press_danger(window, cx));
        match self.countdown.left() {
            Some(n) => b.label(crate::msgbox::countdown_label(&label, n)).tooltip(t!("msgbox.countdown_tip")),
            None => b.label(label),
        }
    }
}

type Text = Rc<dyn Fn() -> SharedString>;
type Act = Rc<dyn Fn(&mut Window, &mut App)>;

/// 경고 대화상자 꼴 파괴 확인.
///
/// - `content`: 제목·설명 등(그릴 때마다 불린다 — 열린 채 언어를 바꾸면 따라온다). 단추는 넣지 않는다.
/// - `ok`: 예전 파괴 단추 이름(동작 이름). **이제 화면에 쓰지 않는다** — 단추는 표준 이름 [예] [아니요]다(2026-11-13 사용자:
///   대화상자 버튼은 확인/취소/예/아니요). 무엇을 하는지는 제목·본문이 말한다. 부르는 쪽을 깨지 않으려고 인자는 남긴다.
/// - `on_confirm`: 파괴 실행. 대화상자는 그 뒤 닫힌다.
/// - `on_cancel`: 취소(Esc·취소 단추·취소 초점에서 Enter)로 닫힐 때.
/// - `help`: F1 문맥(`Help<이름>`, 대화상자 키 문맥 — 앱이 F1 쪽을 고른다). `Help`로 시작하지 않으면 패닉.
pub fn open_destructive(
    help: &'static str,
    window: &mut Window,
    cx: &mut App,
    content: impl Fn(AlertDialog, &mut Window, &mut App) -> AlertDialog + 'static,
    ok: impl Fn() -> SharedString + 'static,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
) -> DangerKeys {
    open_destructive_with_cancel(help, window, cx, content, ok, on_confirm, |_, _| {})
}

/// [`open_destructive`]에 취소 처리기를 더한 것.
pub fn open_destructive_with_cancel(
    help: &'static str,
    window: &mut Window,
    cx: &mut App,
    content: impl Fn(AlertDialog, &mut Window, &mut App) -> AlertDialog + 'static,
    ok: impl Fn() -> SharedString + 'static,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
    on_cancel: impl Fn(&mut Window, &mut App) + 'static,
) -> DangerKeys {
    assert!(help.starts_with("Help") && help.len() > 4, "F1 문맥은 Help<이름>: {help}");
    let keys = DangerKeys::new(cx);
    let ok: Text = Rc::new(ok);
    let on_confirm: Act = Rc::new(on_confirm);
    let on_cancel: Act = Rc::new(on_cancel);
    let k = keys.clone();
    window.open_alert_dialog(cx, move |alert, window, cx| {
        let (k1, k2, confirm, cancel1, cancel2) = (k.clone(), k.clone(), on_confirm.clone(), on_cancel.clone(), on_cancel.clone());
        // 표준 메시지 상자 모양(경고 아이콘·보통 글자 본문·단추 띠, `msgbox.rs`). 동작은 그대로다.
        let alert = crate::msgbox::alert_chrome(alert.key_context(help), crate::msgbox::MsgKind::Warning, cx);
        let alert = content(alert, window, cx);
        // 폭은 내용에 맞춘다(표준 메시지 상자와 같은 규칙, 2026-11-14): 설명을 글로 넘긴 경우만 잴 수 있다 — 요소면 예전 448
        let fit = alert.description_text().map(|text| crate::msgbox::fit_message_width(crate::msgbox::MsgKind::Warning, text, 2, window, cx));
        let alert = match fit {
            Some(w) => alert.width(w),
            None => alert,
        };
        alert
            // 한국식 순서 [예] [아니요](긍정 → 부정). 초점은 처음에 [아니요](오른쪽)에 있고 Enter 는 초점 단추다.
            .footer(crate::msgbox::band(
                crate::dialog_kit::alert_button_row(cx)
                    .ok({
                        let _ = ok();
                        let b = k.danger_button("destructive-ok", t!("common.yes"));
                        // 무장 중: 위험 색을 더 진하게
                        if k.countdown.left().is_some() { b.bg(cx.theme().danger_active).border_color(cx.theme().danger_active) } else { b }
                    })
                    .cancel(k.cancel_button("destructive-cancel", t!("common.no"))),
                cx,
            ))
            .on_ok(move |_, window, cx| {
                if k1.enter_runs_danger(window) {
                    // 2단계 확인: 첫 누르기는 무장만(대화상자는 열린 채), 무장 중 다시 누르면 실행
                    if !k1.countdown.press(window, cx) {
                        return false;
                    }
                    confirm(window, cx);
                } else {
                    k1.countdown.disarm();
                    cancel1(window, cx);
                }
                true
            })
            .on_cancel(move |_, window, cx| {
                k2.countdown.disarm();
                cancel2(window, cx);
                true
            })
    });
    keys.focus_cancel(window, cx);
    keys
}
