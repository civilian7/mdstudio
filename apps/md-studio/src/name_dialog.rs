//! 이름(글) 하나를 묻는 대화상자: 새 파일·새 폴더·이름 바꾸기·작업 영역 저장이 같이 쓴다(SQLStudio `open_name_dialog` 와 같은 꼴).
//! **Enter = 확인**(대화상자 `on_ok`), 실패하면 까닭을 대화상자 안에 보이고 닫지 않는다. 바깥 누르기로 닫지 않는다.

use std::rc::Rc;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Sizable as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;

/// 확인 처리기: 다듬은 이름을 받아 일을 한다. `Err(까닭)`이면 대화상자 안에 보이고 닫지 않는다.
pub(crate) type OnName = Rc<dyn Fn(String, &mut Window, &mut App) -> Result<(), String>>;

pub(crate) struct NameDialog {
    input: Entity<InputState>,
    error: Option<String>,
    on_ok: OnName,
    _sub: Subscription,
}

/// 연다. `select_stem`이면 처음 값에서 확장자 앞까지만 고른다(이름 바꾸기).
pub(crate) fn open(
    title: impl Fn() -> SharedString + 'static,
    initial: String,
    select_stem: bool,
    on_ok: OnName,
    window: &mut Window,
    cx: &mut App,
) {
    let stem_end = if select_stem { initial.rfind('.').filter(|i| *i > 0).unwrap_or(initial.len()) } else { initial.len() };
    let input = cx.new(|cx| InputState::new(window, cx).default_value(initial));
    input.update(cx, |s, cx| s.set_selected_range(0..stem_end, cx));
    let dialog = cx.new(|cx| {
        let sub = cx.subscribe_in(&input, window, |this: &mut NameDialog, _, ev: &InputEvent, _, cx| {
            if let InputEvent::Change = ev
                && this.error.take().is_some()
            {
                cx.notify();
            }
        });
        NameDialog { input: input.clone(), error: None, on_ok, _sub: sub }
    });
    let target = dialog.downgrade();
    let form = lumi_shell::dialog_kit::form_dialog("HelpFiles", title)
        .width(lumi_shell::dialog_kit::DialogWidth::Xs)
        .initial_focus(input.focus_handle(cx))
        .on_submit(move |window, cx| target.update(cx, |d, cx| d.try_submit(window, cx)).unwrap_or(true));
    let submit = form.submitter();
    form.open(window, cx, move |d, _, cx| {
        d.child(
            v_flex()
                .gap(lumi_shell::dialog_kit::row_gap(cx))
                .child(dialog.clone())
                .child(
                    lumi_shell::dialog_kit::button_row(cx)
                        .ok(submit.button("md-name-ok", t!("common.ok")).debug_selector(|| "md-name-ok".into()))
                        .cancel(lumi_shell::dialog_kit::cancel_button("md-name-cancel")),
                ),
        )
    });
}

impl NameDialog {
    fn try_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let name = self.input.read(cx).value().trim().to_string();
        let on_ok = self.on_ok.clone();
        match on_ok(name, window, cx) {
            Ok(()) => true,
            Err(e) => {
                self.error = Some(e);
                cx.notify();
                false
            }
        }
    }
}

impl Render for NameDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(lumi_shell::dialog_kit::row_gap(cx))
            .child(Input::new(&self.input).small())
            .when_some(self.error.clone(), |this, e| this.child(lumi_shell::dialog_kit::error_text(e, cx)))
    }
}
