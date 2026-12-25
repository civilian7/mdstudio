//! 서식 고르기 대화상자(원본 `TfrmNumber.Execute`): 왼쪽 서식 목록, 오른쪽 미리보기.
//! ↑↓로 고르고 Enter(또는 확인)로 적용한다. 목록이 처음 초점이다.

use std::rc::Rc;

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{DialogWidth, button_row, cancel_button, form_dialog, row_gap};

type Preview = Rc<dyn Fn(usize) -> Vec<String>>;
type OnPick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

pub(super) struct Picker {
    labels: Vec<String>,
    selected: usize,
    preview: Preview,
    focus: FocusHandle,
    /// 서식 목록 스크롤(↑↓로 고른 줄이 보이게).
    scroll: ScrollHandle,
}

impl Picker {
    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let n = self.labels.len() as isize;
        self.selected = (self.selected as isize + delta).clamp(0, n - 1) as usize;
        self.scroll.scroll_to_item(self.selected);
        cx.notify();
    }
}

impl Render for Picker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (hover, border, muted, mono) = (theme.list_hover, theme.border, theme.muted_foreground, theme.mono_font_family.clone());
        // 목록 줄 = 공용 줄 높이·선택 바탕(초점은 이 목록에)
        let (row_h, sel_bg) = (lumi_theme::layout::row_h(cx), lumi_shell::chrome::selection_bg(true, cx));
        let rows = self.labels.iter().enumerate().map(|(i, label)| {
            div()
                .id(("md-style", i))
                .flex_none()
                .h(row_h)
                .flex()
                .items_center()
                .px_2()
                .cursor_pointer()
                .when(i == self.selected, |d| d.bg(sel_bg))
                .when(i != self.selected, |d| d.hover(move |s| s.bg(hover)))
                .child(label.clone())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected = i;
                    cx.notify();
                }))
        });
        let lines = (self.preview)(self.selected);
        let more = lines.len().saturating_sub(14);
        h_flex()
            .id("md-style-picker")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| match ev.keystroke.key.as_str() {
                "up" => this.step(-1, cx),
                "down" => this.step(1, cx),
                _ => {}
            }))
            .gap_2()
            .h(px(260.))
            // 서식이 많으면 목록만 스크롤(스크롤바 — 다른 목록과 같다)
            .child(
                div()
                    .id("md-style-list")
                    .relative()
                    .w(px(180.))
                    .h_full()
                    .flex_none()
                    .border_1()
                    .border_color(border)
                    .child(v_flex().id("md-style-rows").size_full().overflow_y_scroll().track_scroll(&self.scroll).children(rows))
                    .vertical_scrollbar(&self.scroll),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .p_2()
                    .border_1()
                    .border_color(border)
                    .overflow_hidden()
                    .font_family(mono)
                    .children(lines.into_iter().take(14).map(|l| div().whitespace_nowrap().child(l)))
                    .when(more > 0, |v| v.child(div().text_color(muted).child(t!("picker.more", count = more)))),
            )
    }
}

use gpui_kit::prelude::FluentBuilder as _;

/// 연다. `labels`는 서식 이름, `preview(i)`는 그 서식의 미리보기 줄, `on_pick(i)`는 확인 때.
pub(super) fn open(
    title: impl Fn() -> String + 'static,
    labels: Vec<String>,
    initial: usize,
    preview: impl Fn(usize) -> Vec<String> + 'static,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let focus = cx.focus_handle();
    let picker = cx.new(|_| Picker { labels, selected: initial, preview: Rc::new(preview), focus: focus.clone(), scroll: ScrollHandle::new() });
    let on_pick: OnPick = Rc::new(on_pick);
    let target = picker.downgrade();
    let form = form_dialog("HelpEditor", move || title().into()).width(DialogWidth::L).initial_focus(focus).on_submit(move |window, cx| {
        if let Some(p) = target.upgrade() {
            let i = p.read(cx).selected;
            let f = on_pick.clone();
            window.defer(cx, move |window, cx| f(i, window, cx));
        }
        true
    });
    let submit = form.submitter();
    form.open(window, cx, move |d, _, cx| {
        d.child(
            v_flex()
                .gap(row_gap(cx))
                .child(picker.clone())
                .child(button_row(cx).ok(submit.button("md-style-ok", t!("common.ok"))).cancel(cancel_button("md-style-cancel"))),
        )
    });
}
