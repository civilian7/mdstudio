//! 고르기 대화상자(공용): 글 + 오른쪽 아래 단추들. 단추는 한국식 긍정 → 부정 순서로 넘긴다(예: [저장] [저장 안 함] [취소]).
//! [`Choice::cancel`]은 늘 맨 오른쪽이다. SQLStudio `files/prompt.rs` 에서 옮겨 왔다(앱마다 복사하지 않으려고).
//!
//! 규칙(docs/32-ux-audit-dialogs.md 11.1): Enter = 초점이 있는 단추(처음엔 `default` 번호의 단추), 바깥 누르기로 닫지 않는다.
//! 제목·본문·단추 문구는 그릴 때마다 번역한다.
//!
//! 2026-11-07: 표준 메시지 상자([`crate::msgbox`]) 위의 얇은 래퍼가 됐다 — 질문 아이콘·단추 띠·Esc = 취소(없으면 맨 오른쪽 단추)·
//! ←/→·접근 키가 함께 온다. 호출처와 단추 선택자(`file-prompt-<번호>`)는 그대로다.

use std::rc::Rc;

use gpui_kit::component::button::ButtonVariant;
use gpui_kit::*;
use lumi_i18n::t;

use crate::msgbox::{Buttons, MsgBox, MsgButton, MsgKind, Role};

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;
type Text = Rc<dyn Fn() -> String>;

/// 단추 하나(넘긴 차례대로 왼쪽부터 놓인다. 취소는 맨 오른쪽).
pub struct Choice {
    label: Text,
    tooltip: Option<Text>,
    variant: ButtonVariant,
    on_click: Option<Handler>,
    countdown: bool,
}

impl Choice {
    /// `label`은 그릴 때마다 불린다(빌더 안 번역).
    pub fn new(label: impl Fn() -> String + 'static, variant: ButtonVariant, on_click: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        Self { label: Rc::new(label), tooltip: None, variant, on_click: Some(Rc::new(on_click)), countdown: true }
    }

    /// 대화상자만 닫는다(취소).
    pub fn cancel() -> Self {
        Self { label: Rc::new(|| t!("common.cancel")), tooltip: None, variant: ButtonVariant::Secondary, on_click: None, countdown: true }
    }

    /// 단추 툴팁(그 단추를 누르면 무슨 일이 생기는지).
    pub fn tooltip(mut self, text: impl Fn() -> String + 'static) -> Self {
        self.tooltip = Some(Rc::new(text));
        self
    }

    /// 위험 단추(`ButtonVariant::Danger`)를 **한 번 눌러 바로** 실행한다(카운트다운 「(4)」·무장 없이 — [`MsgButton::no_countdown`]).
    /// 위험 역할은 그대로라 기본 단추·Enter 로는 실행되지 않고 접근 키도 없다. 이미 무엇을 할지 묻는 상자의 대안 단추에 쓴다
    /// (예: 저장 확인의 「저장 안 함」 — 2026-11-14 사용자 결정 「저장할까요?를 묻는 상자이니 한 번에」).
    pub fn no_countdown(mut self) -> Self {
        self.countdown = false;
        self
    }

    fn into_button(self, ix: usize) -> MsgButton {
        let role = match (&self.on_click, self.variant) {
            (None, _) => Role::Cancel,
            (Some(_), ButtonVariant::Primary) => Role::Primary,
            (Some(_), ButtonVariant::Danger) => Role::Danger,
            (Some(_), _) => Role::Neutral,
        };
        let label = self.label.clone();
        // UI 시험이 단추를 찾는 자리(`file-prompt-0` = 넘긴 첫 단추 = 왼쪽 첫 단추).
        let mut b = MsgButton::new(format!("choice-{ix}"), move || label(), role).selector(format!("file-prompt-{ix}"));
        if let Some(h) = self.on_click {
            b = b.on_click(move |window, cx| h(window, cx));
        }
        if let Some(tip) = self.tooltip {
            b = b.tooltip(move || tip());
        }
        if !self.countdown {
            b = b.no_countdown();
        }
        b
    }
}

/// 고르기 대화상자를 연다. 단추를 누르면 대화상자를 닫고 그 일을 한다.
///
/// - `help`: F1 문맥(`Help…`). `title`·`message`·`detail`은 그릴 때마다 불린다.
/// - `default`: Enter 와 처음 초점이 가는 단추 번호(위험 단추면 위험하지 않은 첫 단추로 — [`crate::msgbox::default_index`]).
#[allow(clippy::too_many_arguments)]
pub fn open_choice(
    help: &'static str,
    title: impl Fn() -> String + 'static,
    message: impl Fn() -> String + 'static,
    detail: Option<Text>,
    choices: Vec<Choice>,
    default: usize,
    window: &mut Window,
    cx: &mut App,
) {
    let buttons: Vec<MsgButton> = choices.into_iter().enumerate().map(|(ix, c)| c.into_button(ix)).collect();
    let default_id = buttons.get(default).map(|b| SharedString::from(b.id().to_string()));
    let mut b = MsgBox::new(help, MsgKind::Question, title, message).detail_rc(detail).buttons(Buttons::Custom(buttons));
    if let Some(id) = default_id {
        b = b.default_button(id);
    }
    b.open(window, cx);
}
