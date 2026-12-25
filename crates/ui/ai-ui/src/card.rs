//! 확인 카드 틀. 전송 고지·에이전트 권한 카드처럼 "무엇이 어디로 가는지 보여 주고 사용자가 시작을 눌러야 진행"하는 대화상자.
//!
//! 공용 규칙(앱이 바꿀 수 없다):
//! - 처음 초점은 [취소], Enter 로 시작하지 않는다(시작은 마우스·Tab → Enter·Space).
//! - 바깥 누르기로 닫지 않는다(`dialog_kit::form_dialog`).
//! - 시작하면 `on_start`가 확인란 값과 함께 한 번 불린다. 자동 진행 경로는 없다.
//!
//! 앱이 넘기는 것: 제목, 확인란 목록, 본문(확인란 상태에 따라 다시 만든다), [시작] 글·활성 조건, 시작 처리.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::{Disableable as _, Sizable as _, checkbox::Checkbox, v_flex};
use gpui_kit::*;
use lumi_shell::dialog_kit::{self, DialogWidth};
use lumi_theme::TextRoleExt as _;

/// 카드 본문 한 줄.
#[derive(Clone, Debug)]
pub enum CardItem {
    /// 일반 글(이미 번역된 글).
    Text(String),
    /// 흐린 안내.
    Hint(String),
    /// 주의(노랑).
    Warn(String),
    /// 경고(빨강).
    Error(String),
    /// 확인란 `checks[i]` 를 이 자리에 둔다.
    Check(usize),
}

/// 확인란 하나.
#[derive(Clone)]
pub struct CheckSpec {
    pub id: &'static str,
    pub label: String,
    pub initial: bool,
}

type BodyFn = Rc<dyn Fn(&[bool], &App) -> Vec<CardItem>>;
type EnabledFn = Rc<dyn Fn(&[bool], &App) -> bool>;
type StartFn = Rc<dyn Fn(&[bool], &mut Window, &mut App)>;

/// 카드 정의.
pub struct Card {
    /// F1 도움말 문맥 이름(`Help…`).
    pub help: &'static str,
    pub title: Rc<dyn Fn() -> String>,
    pub checks: Vec<CheckSpec>,
    pub body: BodyFn,
    pub start_id: &'static str,
    pub start_label: String,
    pub cancel_id: &'static str,
    /// [시작]을 눌러도 되는가(예: 범위에 문서가 하나도 없으면 아니다).
    pub start_enabled: EnabledFn,
    pub on_start: StartFn,
}

impl Card {
    pub fn new(
        help: &'static str,
        title: impl Fn() -> String + 'static,
        start_id: &'static str,
        start_label: String,
        on_start: impl Fn(&[bool], &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            help,
            title: Rc::new(title),
            checks: Vec::new(),
            body: Rc::new(|_, _| Vec::new()),
            start_id,
            start_label,
            cancel_id: "ai-card-cancel",
            start_enabled: Rc::new(|_, _| true),
            on_start: Rc::new(on_start),
        }
    }

    pub fn checks(mut self, checks: Vec<CheckSpec>) -> Self {
        self.checks = checks;
        self
    }

    pub fn body(mut self, body: impl Fn(&[bool], &App) -> Vec<CardItem> + 'static) -> Self {
        self.body = Rc::new(body);
        self
    }

    pub fn cancel_id(mut self, id: &'static str) -> Self {
        self.cancel_id = id;
        self
    }

    pub fn start_enabled(mut self, f: impl Fn(&[bool], &App) -> bool + 'static) -> Self {
        self.start_enabled = Rc::new(f);
        self
    }
}

/// 카드를 연다.
pub fn ask(card: Card, window: &mut Window, cx: &mut App) {
    let Card { help, title, checks, body, start_id, start_label, cancel_id, start_enabled, on_start } = card;
    let states: Rc<Vec<Cell<bool>>> = Rc::new(checks.iter().map(|c| Cell::new(c.initial)).collect());
    let cancel_focus = cx.focus_handle();
    let submit_states = states.clone();
    let form = dialog_kit::form_dialog(help, move || title().into())
        .width(DialogWidth::M)
        .enter_submits(false)
        .initial_focus(cancel_focus.clone())
        .on_submit(move |window, cx| {
            let values: Vec<bool> = submit_states.iter().map(Cell::get).collect();
            // 대화상자를 닫은 뒤 처리한다(처리 안에서 다른 대화상자·창 갱신을 해도 안전하다)
            let on_start = on_start.clone();
            window.defer(cx, move |window, cx| on_start(&values, window, cx));
            true
        });
    let submit = form.submitter();
    form.open(window, cx, move |d, _, cx| {
        let values: Vec<bool> = states.iter().map(Cell::get).collect();
        let mut col = v_flex().gap(dialog_kit::row_gap(cx)).text_ui();
        for item in body(&values, cx) {
            col = match item {
                CardItem::Text(s) => col.child(div().whitespace_normal().child(s)),
                CardItem::Hint(s) => col.child(dialog_kit::hint_text(s, cx)),
                CardItem::Warn(s) => col.child(dialog_kit::warn_text(s, cx)),
                CardItem::Error(s) => col.child(dialog_kit::error_text(s, cx)),
                CardItem::Check(i) => {
                    let spec = checks[i].clone();
                    let states = states.clone();
                    col.child(Checkbox::new(spec.id).small().label(spec.label).checked(values[i]).on_click(move |on: &bool, window, _| {
                        states[i].set(*on);
                        window.refresh();
                    }))
                }
            };
        }
        let enabled = start_enabled(&values, cx);
        d.child(
            col.child(
                dialog_kit::button_row(cx)
                    .ok(submit.button(start_id, start_label.clone()).disabled(!enabled).debug_selector(move || start_id.into()))
                    .cancel(dialog_kit::cancel_button(cancel_id).debug_selector(move || cancel_id.into()).with_focus_handle(&cancel_focus)),
            ),
        )
    });
}
