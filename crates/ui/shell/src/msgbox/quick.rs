//! 함수형 메시지 상자(2026-11-14 사용자 "메세지 박스는 함수형으로 showMessage(...) 이렇게 쓸 수 있도록 하자").
//!
//! 한 줄로 부른다. 제목·글은 그냥 문자열(이미 번역한 글)이고, F1 문맥은 [`DEFAULT_HELP`]다(다른 문맥이 필요하면
//! [`super::MsgBox`]·[`super::task`]를 직접 쓴다). 대화상자는 닫히기를 기다리지 않는다(GPUI 는 비동기) — 답이 필요하면
//! [`ask_message`]·[`confirm_message`]의 콜백으로 받는다.
//!
//! ```ignore
//! use lumi_shell::msgbox::quick::*;
//! show_info("저장", "저장했습니다.", window, cx);
//! show_error_detail("열기 실패", "파일을 열 수 없습니다.", io_error.to_string(), window, cx);
//! confirm_message("삭제", "이 항목을 지울까요?", |window, cx| delete(window, cx), window, cx);
//! ask_message(MsgKind::Question, "저장", "변경 내용을 저장할까요?", Buttons::YesNoCancel,
//!     |id, window, cx| if id == "yes" { save(window, cx) }, window, cx);
//! ```

use gpui_kit::{App, Window};

use super::{Buttons, MsgBox, MsgKind, YES};

/// 함수형 메시지 상자의 F1 문맥.
pub const DEFAULT_HELP: &str = "HelpMessage";

fn build(kind: MsgKind, title: String, text: String) -> MsgBox {
    MsgBox::new(DEFAULT_HELP, kind, move || title.clone(), move || text.clone())
}

/// 종류를 정해 [확인] 하나짜리 메시지 상자를 연다.
pub fn show_message(kind: MsgKind, title: impl Into<String>, text: impl Into<String>, window: &mut Window, cx: &mut App) {
    build(kind, title.into(), text.into()).open(window, cx);
}

/// 알림.
pub fn show_info(title: impl Into<String>, text: impl Into<String>, window: &mut Window, cx: &mut App) {
    show_message(MsgKind::Info, title, text, window, cx);
}

/// 경고.
pub fn show_warning(title: impl Into<String>, text: impl Into<String>, window: &mut Window, cx: &mut App) {
    show_message(MsgKind::Warning, title, text, window, cx);
}

/// 오류.
pub fn show_error(title: impl Into<String>, text: impl Into<String>, window: &mut Window, cx: &mut App) {
    show_message(MsgKind::Error, title, text, window, cx);
}

/// 성공.
pub fn show_success(title: impl Into<String>, text: impl Into<String>, window: &mut Window, cx: &mut App) {
    show_message(MsgKind::Success, title, text, window, cx);
}

/// 오류 + 「자세히 보기」(스택·SQL·시스템 오류 문구 등을 접어 둔다. [복사] 칩이 붙는다).
pub fn show_error_detail(
    title: impl Into<String>,
    text: impl Into<String>,
    detail: impl Into<String>,
    window: &mut Window,
    cx: &mut App,
) {
    let detail = detail.into();
    build(MsgKind::Error, title.into(), text.into()).expanded(move || detail.clone()).open(window, cx);
}

/// 단추를 고르게 한다. 단추를 누르면(Esc 포함) 그 단추 ID(`ok`·`cancel`·`yes`·`no`·`retry`)로 `on_result`가 불린다.
pub fn ask_message(
    kind: MsgKind,
    title: impl Into<String>,
    text: impl Into<String>,
    buttons: Buttons,
    on_result: impl Fn(&str, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    build(kind, title.into(), text.into()).buttons(buttons).on_result(on_result).open(window, cx);
}

/// [예] [아니요] 확인. 「예」일 때만 `on_yes`가 불린다.
pub fn confirm_message(
    title: impl Into<String>,
    text: impl Into<String>,
    on_yes: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    ask_message(MsgKind::Question, title, text, Buttons::YesNo, move |id, window, cx| {
        if id == YES {
            on_yes(window, cx);
        }
    }, window, cx);
}
