//! 링크·그림 고치기 창(원본 `LumiMD.LinkForm`·`EditImageAtCaret`)과 깨진 로컬 링크·그림 검사.
//!
//! - 캐럿이 `[글](주소 "제목")`·`![대체](주소 "제목")` 위면 그것을 칸 셋으로 고친다. 아니면 새 링크(고른 글이 글자 칸).
//! - **주소가 비면 적용하지 않는다**(`[글]()`은 링크로 그려지지 않는다).
//! - 검사는 문서 폴더 기준 로컬 대상만(바깥 주소는 보지 않는다 — 네트워크 없음). 줄을 누르면 그 줄로 간다.

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    h_flex,
    input::{Input, InputState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth, LabelWidth};
use md_studio_insert::links::{self, InlineLink};

struct LinkForm {
    text: Entity<InputState>,
    url: Entity<InputState>,
    title: Entity<InputState>,
    image: bool,
    error: Option<String>,
}

pub(super) fn open_at_caret(window: &mut Window, cx: &mut App) {
    let Some((doc, sel)) = super::text_and_sel(cx) else { return };
    let existing = links::inline_at(&doc, sel.start);
    let link = existing.clone().unwrap_or_else(|| InlineLink { text: doc[sel.clone()].replace('\n', " "), range: sel.clone(), ..Default::default() });
    open(link, existing.is_some(), window, cx);
}

/// 링크(또는 그림) 하나를 고치는 창을 연다. `editing`이면 그 범위를 갈아 끼운다.
pub(super) fn open(link: InlineLink, editing: bool, window: &mut Window, cx: &mut App) {
    let mk = |v: &str, window: &mut Window, cx: &mut App| {
        let v = v.to_string();
        cx.new(|cx| InputState::new(window, cx).default_value(v))
    };
    let (text, url, title) = (mk(&link.text, window, cx), mk(&link.url, window, cx), mk(&link.title, window, cx));
    let image = link.image;
    let view = cx.new(|_| LinkForm { text, url: url.clone(), title, image, error: None });
    let first = url.read(cx).focus_handle(cx);
    let weak = view.downgrade();
    let range = link.range.clone();
    let title_key = match (image, editing) {
        (true, _) => "ins.link.image_title",
        (false, true) => "ins.link.edit_title",
        (false, false) => "ins.link.new_title",
    };
    let form = dialog_kit::form_dialog("HelpInsertLink", move || t!(title_key).into())
        .width(DialogWidth::M)
        .initial_focus(first)
        .on_submit(move |window, cx| {
            let Some(v) = weak.upgrade() else { return true };
            let out = v.read(cx).link(cx);
            if out.url.trim().is_empty() {
                v.update(cx, |v, cx| {
                    v.error = Some(t!("ins.link.url_required"));
                    cx.notify();
                });
                return false;
            }
            let md = InlineLink { image, ..out }.markdown();
            super::replace(range.clone(), md, None, window, cx);
            true
        });
    let submit = form.submitter();
    form.open(window, cx, move |d, _, cx| {
        d.child(
            v_flex().gap(dialog_kit::row_gap(cx)).child(view.clone()).child(
                dialog_kit::button_row(cx).ok(submit.button("md-link-ok", t!("common.ok")).debug_selector(|| "md-link-ok".into())).cancel(dialog_kit::cancel_button("md-link-cancel")),
            ),
        )
    });
}

impl LinkForm {
    fn link(&self, cx: &App) -> InlineLink {
        InlineLink {
            image: self.image,
            text: self.text.read(cx).value().to_string(),
            url: self.url.read(cx).value().trim().to_string(),
            title: self.title.read(cx).value().to_string(),
            range: 0..0,
        }
    }
}

impl Render for LinkForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = if self.image { t!("ins.link.alt") } else { t!("ins.link.text") };
        v_flex()
            .gap(dialog_kit::row_gap(cx))
            .child(dialog_kit::field_row(label, LabelWidth::Short, Input::new(&self.text).small(), cx))
            .child(dialog_kit::field_row(t!("ins.link.url"), LabelWidth::Short, Input::new(&self.url).small(), cx))
            .child(dialog_kit::field_row(t!("ins.link.desc"), LabelWidth::Short, Input::new(&self.title).small(), cx))
            .child(dialog_kit::hint_text(t!("ins.link.url_hint"), cx))
            .when_some(self.error.clone(), |d, e| d.child(dialog_kit::error_text(e, cx)))
    }
}

// ───────────────────────── 깨진 링크 검사 ─────────────────────────

pub(super) fn check_links(window: &mut Window, cx: &mut App) {
    let Some(path) = super::doc_path(cx) else {
        super::info(window, cx, t!("ins.check.save_first"));
        return;
    };
    let Some((doc, _)) = super::text_and_sel(cx) else { return };
    let dir = path.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    let broken = links::broken_refs(&doc, &dir, |p| p.exists());
    if broken.is_empty() {
        super::success(window, cx, t!("ins.check.none"));
        return;
    }
    let count = broken.len();
    let list = cx.new(|cx| BrokenList { rows: broken, selected: 0, focus: cx.focus_handle(), scroll: ScrollHandle::new() });
    // Enter(주 동작) = 고른 줄로 간다 — 창이 닫힌 뒤에 편집기로 초점을 옮긴다
    let target = list.downgrade();
    let form = dialog_kit::form_dialog("HelpInsertLink", || t!("ins.check.title").into())
        .width(DialogWidth::L)
        .outside_closes(true)
        .initial_focus(list.read(cx).focus.clone())
        .on_submit(move |window, cx| {
            if let Some(line) = target.upgrade().and_then(|l| l.read(cx).selected_line()) {
                window.defer(cx, move |window, cx| go_to_line(line, window, cx));
            }
            true
        });
    form.open(window, cx, move |d, _, cx| {
        d.child(
            v_flex()
                .gap(dialog_kit::row_gap(cx))
                .child(dialog_kit::hint_text(t!("ins.check.found", count = count), cx))
                .child(list.clone())
                // 단독 [닫기]는 취소 자리(다른 대화상자의 [닫기]와 같은 자리·길)
                .child(dialog_kit::button_row(cx).cancel(dialog_kit::close_button("md-broken-close"))),
        )
    });
}

/// 깨진 링크·그림 목록: 방향키(↑↓·Home·End·PageUp·PageDown)로 줄을 고르고 Enter 로 그 줄로 간다(누르면 바로 간다).
struct BrokenList {
    rows: Vec<links::Broken>,
    selected: usize,
    focus: FocusHandle,
    scroll: ScrollHandle,
}

impl BrokenList {
    /// 고른 줄의 문서 줄 번호(0부터).
    fn selected_line(&self) -> Option<usize> {
        self.rows.get(self.selected).map(|b| b.line)
    }

    fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.selected = ix.min(self.rows.len().saturating_sub(1));
        self.scroll.scroll_to_item(self.selected);
        cx.notify();
    }

    /// 키 하나를 처리한다. 목록이 쓴 키면 `true`.
    fn key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        const PAGE: usize = 10;
        let last = self.rows.len().saturating_sub(1);
        let next = match key {
            "up" => self.selected.saturating_sub(1),
            "down" => (self.selected + 1).min(last),
            "pageup" => self.selected.saturating_sub(PAGE),
            "pagedown" => (self.selected + PAGE).min(last),
            "home" => 0,
            "end" => last,
            _ => return false,
        };
        self.select(next, cx);
        true
    }
}

impl Render for BrokenList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let focused = self.focus.is_focused(window);
        let rows = self.rows.iter().enumerate().map(|(i, b)| {
            let line = b.line;
            let kind = if b.image { t!("ins.check.image") } else { t!("ins.check.file") };
            let selected = i == self.selected;
            h_flex()
                .id(("md-broken-row", i))
                .flex_none()
                .gap_2()
                .px_2()
                .py_1()
                .cursor_pointer()
                .when_some(lumi_shell::chrome::row_bg(selected, focused, cx), |d, bg| d.bg(bg))
                .when(!selected, |d| d.hover(|s| s.bg(theme.list_hover)))
                .child(div().w(px(70.)).flex_none().text_color(theme.muted_foreground).child(t!("ins.check.line", line = line + 1)))
                .child(div().w(px(50.)).flex_none().text_color(theme.muted_foreground).child(kind))
                .child(div().flex_1().min_w_0().truncate().child(b.target.clone()))
                .on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    go_to_line(line, window, cx);
                })
        });
        div()
            .id("md-broken")
            .debug_selector(|| "md-broken".into())
            .relative()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                if this.key(ev.keystroke.key.as_str(), cx) {
                    cx.stop_propagation();
                }
            }))
            .child(v_flex().id("md-broken-rows").max_h(px(360.)).overflow_y_scroll().track_scroll(&self.scroll).children(rows.collect::<Vec<_>>()))
            .vertical_scrollbar(&self.scroll)
    }
}

fn go_to_line(line: usize, window: &mut Window, cx: &mut App) {
    if let Some(ed) = super::editor(cx) {
        ed.update(cx, |e, cx| {
            e.go_to_line(line, window, cx);
            e.focus(window, cx);
        });
    }
}

use gpui_kit::component::WindowExt as _;
