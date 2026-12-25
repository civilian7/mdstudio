//! CLI 전송 고지: CLI 로 처음 보낼 때 "어디로 가는지" 알린다(보안 격리가 아니라 알림).
//! 기본 초점 [취소], Enter 로 보내지 않는다. '다시 묻지 않기'(기본 켬)의 저장 방식은 앱이 정한다.

use std::rc::Rc;

use gpui_kit::{App, Window};
use lumi_ai::preset::AiPreset;
use lumi_i18n::t;

use crate::card::{self, Card, CardItem, CheckSpec};

/// 전송 고지를 연다.
/// - `help`: F1 도움말 문맥, `what`: 앱이 정한 "보내는 내용" 설명 한 단락(이미 번역된 글).
/// - `on_send(remember, …)`: [보내기]를 눌렀을 때. `remember`는 '다시 묻지 않기' 체크 값 — 켜면 설정에 기억하고,
///   끄면 이번 실행 동안만이다(앱이 처리한다).
pub fn ask(preset: AiPreset, help: &'static str, what: String, window: &mut Window, cx: &mut App, on_send: impl Fn(bool, &mut Window, &mut App) + 'static) {
    let program = preset.cli_program().unwrap_or("");
    let vendor = preset.vendor();
    let body_text = t!("aiui.consent.body", program = program, vendor = vendor);
    let on_send = Rc::new(on_send);
    let card = Card::new(help, || t!("aiui.consent.title"), "ai-cli-consent-send", t!("aiui.consent.send"), move |v, window, cx| on_send(v[0], window, cx))
        .cancel_id("ai-cli-consent-cancel")
        .checks(vec![CheckSpec { id: "ai-cli-consent-remember", label: t!("aiui.consent.remember"), initial: true }])
        .body(move |_, _| vec![CardItem::Text(body_text.clone()), CardItem::Hint(what.clone()), CardItem::Check(0)]);
    card::ask(card, window, cx);
}
