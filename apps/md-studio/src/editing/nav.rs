//! 줄로 이동·마지막 편집 자리로·다음/이전 제목·코드에서 붙여넣기. 원본 `TMdEditActions.GotoLine`·`GoToLastEdit`,
//! `TSCMarkdownSourceEditor.GoToHeading`, `TMdDocTab.PasteAsCode`. 키는 원본 `LumiMD.Shortcuts` 표.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::input::{Input, InputState, RopeExt as _};
use gpui_kit::component::{Sizable as _, v_flex};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::actions::menus;
use lumi_shell::dialog_kit::{DialogWidth, button_row, cancel_button, form_dialog, hint_text, row_gap};
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_editing::{nav, paste};

use super::{GO_MENU, Kind, caret_line, notify, with_editor};

gpui_kit::actions!(md_nav, [GotoLine, GoToLastEdit, HeadingNext, HeadingPrev, PasteAsCode]);

pub(super) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.register(ActionSpec::new("go.line", GotoLine).icon(Lucide::ArrowRight).key("secondary-g").menu(GO_MENU, 100).enabled_when(crate::menu_ctx::source))?;
    reg.register(
        ActionSpec::new("go.last_edit", GoToLastEdit).icon(Lucide::Clock).key("secondary-shift-q").menu(GO_MENU, 110).enabled_when(crate::menu_ctx::source),
    )?;
    reg.register(ActionSpec::new("go.heading_next", HeadingNext).icon(Lucide::ChevronDown).key("alt-pagedown").menu(GO_MENU, 200).enabled_when(crate::menu_ctx::source))?;
    reg.register(ActionSpec::new("go.heading_prev", HeadingPrev).icon(Lucide::ChevronUp).key("alt-pageup").menu(GO_MENU, 210).enabled_when(crate::menu_ctx::source))?;
    reg.register(
        ActionSpec::new("edit.show_completions", gpui_kit::component::input::ShowCompletions)
            .icon(Lucide::TextCursorInput)
            .key("ctrl-space")
            .enabled_when(crate::menu_ctx::write),
    )?;
    reg.register(
        ActionSpec::new("edit.paste_as_code", PasteAsCode).icon(Lucide::SquareCode).key("secondary-shift-v").menu(menus::EDIT, 55).enabled_when(crate::menu_ctx::write),
    )?;
    Ok(())
}

pub(super) fn register_handlers(cx: &mut App) {
    // 메뉴·팔레트에서 고르면 편집기에 초점이 없다: 초점을 주고 연다(편집기에 초점이 있으면 편집기가 직접 처리한다)
    cx.on_action(|_: &gpui_kit::component::input::ShowCompletions, cx| {
        with_editor(cx, |e, w, cx| {
            e.update(cx, |s, cx| {
                s.focus(w, cx);
                s.show_completions(w, cx);
            })
        })
    });
    cx.on_action(|_: &GotoLine, cx| with_editor(cx, open_goto_dialog));
    cx.on_action(|_: &GoToLastEdit, cx| {
        with_editor(cx, |editor, window, cx| match super::last_edit_of(&editor, cx) {
            Some(at) => editor.update(cx, |e, cx| {
                let at = at.min(e.text().len());
                let line = e.text().offset_to_point(at).row;
                e.go_to_line(line, window, cx);
                e.set_selected_range(at..at, cx);
                e.focus(window, cx);
            }),
            None => notify(Kind::Info, t!("nav.no_edit_location"), window, cx),
        })
    });
    cx.on_action(|_: &HeadingNext, cx| with_editor(cx, |e, w, cx| step_heading(e, true, w, cx)));
    cx.on_action(|_: &HeadingPrev, cx| with_editor(cx, |e, w, cx| step_heading(e, false, w, cx)));
    cx.on_action(|_: &PasteAsCode, cx| {
        let clip = cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
        with_editor(cx, move |editor, window, cx| {
            let at_line_start = {
                let s = editor.read(cx);
                let at = s.selected_range().start;
                let line = s.text().offset_to_point(at).row;
                s.text().line_start_offset(line) == at
            };
            match paste::code_block(&clip, at_line_start) {
                Some(block) => editor.update(cx, |e, cx| {
                    e.replace(block, window, cx);
                    e.focus(window, cx);
                }),
                None => notify(Kind::Info, t!("nav.clipboard_empty"), window, cx),
            }
        });
    });
}

/// 다음/이전 제목으로(못 가면 조용히 — 원본과 같다).
fn step_heading(editor: Entity<gpui_kit::component::input::EditorState>, next: bool, window: &mut Window, cx: &mut App) {
    let text = editor.read(cx).text().to_string();
    let caret = caret_line(&editor, cx);
    if let Some(line) = nav::heading_target(&text, caret, next) {
        editor.update(cx, |e, cx| {
            e.go_to_line(line, window, cx);
            e.focus(window, cx);
        });
    }
}

/// 줄로 이동: **지금 줄을 채워** 연다(대개 지금 자리에서 얼마쯤 떨어진 곳으로 간다), 전체 줄 수를 함께 적는다.
/// 숫자가 아니면 조용히 닫는다(원본), 줄 수보다 크면 마지막 줄로.
fn open_goto_dialog(editor: Entity<gpui_kit::component::input::EditorState>, window: &mut Window, cx: &mut App) {
    let max = editor.read(cx).text().lines_len();
    if max == 0 {
        return;
    }
    let current = caret_line(&editor, cx) + 1;
    let input = cx.new(|cx| InputState::new(window, cx).default_value(current.to_string()));
    let len = current.to_string().len();
    input.update(cx, |s, cx| s.set_selected_range(0..len, cx));
    let (value, target) = (input.clone(), editor.downgrade());
    let form = form_dialog("HelpEditor", || t!("nav.goto.title").into())
        .width(DialogWidth::Xs)
        .initial_focus(input.focus_handle(cx))
        .on_submit(move |window, cx| {
            let text = value.read(cx).value().to_string();
            if let (Some(line), Some(editor)) = (nav::parse_goto_line(&text, max), target.upgrade()) {
                editor.update(cx, |e, cx| {
                    e.go_to_line(line, window, cx);
                    e.focus(window, cx);
                });
            }
            true
        });
    let submit = form.submitter();
    form.open(window, cx, move |d, _, cx| {
        d.child(
            v_flex()
                .gap(row_gap(cx))
                .child(hint_text(t!("nav.goto.prompt", max = max), cx))
                .child(Input::new(&input).small())
                .child(button_row(cx).ok(submit.button("md-goto-ok", t!("common.ok"))).cancel(cancel_button("md-goto-cancel"))),
        )
    });
}
