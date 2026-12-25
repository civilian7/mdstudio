//! 글꼴 고르기 창(설정 > 편집기 > UI 글꼴·편집기 글꼴 칸 옆 [글꼴 선택...], 2026-11-08).
//!
//! 설정 대화상자 위에 뜨는 작은 모달 대화상자(`dialog_kit::form_dialog`, F1 = 설정 쪽 도움말)다. 팝오버가 아니라 대화상자로
//! 한 까닭: 찾기 칸·목록·체크 상자·[선택][취소]가 한 묶음이고, Enter·Esc·F1 이 설정 대화상자와 같은 규칙을 따라야 한다
//! (팝오버 안 입력란은 Esc 가 바깥 설정 대화상자까지 닫을 수 있다).
//!
//! - 위: 찾기 칸(이름 부분 일치, 대소문자 무시 — 한글 이름도 그대로). ↓·Enter 는 목록으로(공용 `list.*` 키).
//! - 가운데: 설치 글꼴 목록(가상화 `uniform_list`). 줄마다 **그 글꼴로 그린 이름**, 지금 쓰는 글꼴에 체크.
//!   맨 위는 「기본 글꼴」(빈 값). 한 번 누르기 = 고르기, 두 번 누르기·Enter = 선택하고 닫기. ↑↓·PgUp/Dn·Home/End.
//! - 편집기 글꼴 창에만 「고정폭 글꼴만 보기」(기본 켬): 판정은 `lumi_theme::font_check`(ASCII 글자 폭이 모두 같은가),
//!   처음 열 때 배경에서 묶음마다 판정해 캐시를 채우고, 판정이 끝난 글꼴부터 목록에 나타난다.
//! - 아래: [선택][취소](한국식 긍정 → 부정). Esc = 취소(찾기 칸에 글이 있으면 먼저 지운다).

use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    checkbox::Checkbox,
    h_flex,
    input::{InputEvent, InputState},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::chrome::{self, EmptyState};
use lumi_shell::dialog_kit::{self, DialogWidth};
use lumi_shell::list_keys as lk;
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout::{self, IconSize};

/// 목록에 보이는 줄 수(목록 높이 = 줄 높이 × 이 수).
const VISIBLE_ROWS: f32 = 12.0;

/// 어느 칸의 글꼴을 고르나.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FontKind {
    Ui,
    Editor,
}

type OnPick = Rc<dyn Fn(String, &mut Window, &mut App)>;

/// 글꼴 고르기 창의 본문.
pub(crate) struct FontPicker {
    kind: FontKind,
    /// 「고정폭 글꼴만 보기」(편집기 창만 씀).
    mono_only: bool,
    /// 설치 글꼴 이름(정렬·중복 제거).
    names: Arc<Vec<String>>,
    /// 보이는 줄: `None` = 기본 글꼴, `Some(i)` = `names[i]`.
    visible: Vec<Option<usize>>,
    /// 고른 줄의 값(빈 글 = 기본 글꼴).
    selected: Option<String>,
    /// 지금 칸에 든 값(체크 표시).
    current: String,
    /// 마지막으로 거를 때 판정이 끝나 있던 글꼴 수(늘면 다시 거른다).
    known_at_filter: usize,
    search: Entity<InputState>,
    list_focus: FocusHandle,
    scroll: UniformListScrollHandle,
    submit: dialog_kit::FormSubmit,
    _subs: Vec<Subscription>,
}

/// 글꼴 고르기 창을 연다. `current` = 지금 칸 값. 고르면 `on_pick(이름)`(빈 이름 = 기본 글꼴).
pub(crate) fn open(kind: FontKind, current: String, window: &mut Window, cx: &mut App, on_pick: impl Fn(String, &mut Window, &mut App) + 'static) {
    let on_pick: OnPick = Rc::new(on_pick);
    let picker = cx.new(|cx| FontPicker::new(kind, current, window, cx));
    #[cfg(test)]
    cx.set_global(FontPickerHandle(picker.downgrade()));
    let focus = picker.read(cx).search.read(cx).focus_handle(cx);
    let weak = picker.downgrade();
    let form = dialog_kit::form_dialog("HelpSettings", move || match kind {
        FontKind::Ui => t!("mdset.fontpick.title_ui").into(),
        FontKind::Editor => t!("mdset.fontpick.title_editor").into(),
    })
    .width(DialogWidth::S)
    .initial_focus(focus)
    .on_submit(move |window, cx| {
        // 고른 줄이 없으면 열어 둔다(찾기 결과가 비었을 때 Enter)
        let Some(name) = weak.upgrade().and_then(|p| p.read(cx).selected.clone()) else { return false };
        on_pick(name, window, cx);
        true
    });
    let submit = form.submitter();
    picker.update(cx, |p, _| p.submit = submit.clone());
    form.open(window, cx, move |d, _, cx| {
        d.child(
            v_flex().gap(dialog_kit::row_gap(cx)).child(picker.clone()).child(
                dialog_kit::button_row(cx)
                    .ok(submit.button("mdset-fontpick-ok", t!("common.ok")))
                    .cancel(dialog_kit::cancel_button("mdset-fontpick-cancel")),
            ),
        )
    });
}

impl FontPicker {
    fn new(kind: FontKind, current: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let installed = cx.text_system().all_font_names();
        #[cfg(test)]
        let installed = cx.try_global::<TestFontNames>().map(|t| t.0.clone()).unwrap_or(installed);
        let names = Arc::new(lumi_theme::font_choices(installed));
        let search = lumi_shell::search_input_state(t!("mdset.fontpick.search"), window, cx);
        // 언어를 바꾸면 안내 글도 다시 건다(만들 때 한 번 넣은 글)
        lumi_shell::relocalize::track_placeholder(&search, "mdset.fontpick.search", window, cx);
        let subs = vec![cx.subscribe(&search, |this: &mut Self, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                this.refilter(cx);
                this.scroll.scroll_to_item(0, ScrollStrategy::Top);
            }
        })];
        let current = current.trim().to_string();
        let selected = Some(names.iter().find(|n| n.eq_ignore_ascii_case(&current)).cloned().unwrap_or_default());
        let mut this = Self {
            kind,
            mono_only: kind == FontKind::Editor,
            names,
            visible: Vec::new(),
            selected,
            current,
            known_at_filter: 0,
            search,
            list_focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::default(),
            submit: dialog_kit::FormSubmit::default(),
            _subs: subs,
        };
        if kind == FontKind::Editor {
            this.start_scan(cx);
        }
        this.refilter(cx);
        if let Some(ix) = this.selected_ix() {
            this.scroll.scroll_to_item(ix, ScrollStrategy::Center);
        }
        this
    }

    /// 아직 판정하지 않은 글꼴의 고정폭 판정을 배경에서 시작한다(묶음마다 창을 다시 그려 목록이 채워진다).
    fn start_scan(&self, cx: &mut Context<Self>) {
        lumi_theme::scan_monospace(cx, self.names.to_vec(), |cx| cx.refresh_windows());
    }

    /// 판정이 끝난 글꼴 수.
    fn known_count(&self, cx: &App) -> usize {
        self.names.iter().filter(|n| lumi_theme::cached_monospace(cx, n).is_some()).count()
    }

    /// 찾기 글·고정폭 거르기로 보이는 줄을 다시 만든다. 고른 줄이 사라지면 첫 줄을 고른다.
    fn refilter(&mut self, cx: &mut Context<Self>) {
        let q = self.search.read(cx).value().trim().to_lowercase();
        let hit = |s: &str| q.is_empty() || s.to_lowercase().contains(&q);
        let mut visible = Vec::new();
        if hit(&t!("mdset.fontpick.default")) {
            visible.push(None);
        }
        for (i, n) in self.names.iter().enumerate() {
            if hit(n) && (!self.mono_only || lumi_theme::cached_monospace(cx, n) == Some(true)) {
                visible.push(Some(i));
            }
        }
        self.visible = visible;
        self.known_at_filter = self.known_count(cx);
        if self.selected_ix().is_none() {
            self.selected = self.visible.first().map(|r| self.value_of(*r));
        }
        cx.notify();
    }

    fn value_of(&self, row: Option<usize>) -> String {
        row.map(|i| self.names[i].clone()).unwrap_or_default()
    }

    fn selected_ix(&self) -> Option<usize> {
        let sel = self.selected.as_ref()?;
        self.visible.iter().position(|r| &self.value_of(*r) == sel)
    }

    fn select_ix(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(r) = self.visible.get(ix).copied() {
            self.selected = Some(self.value_of(r));
            self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        if let Some(ix) = lk::step_index(self.selected_ix(), self.visible.len(), delta) {
            self.select_ix(ix, cx);
        }
    }

    fn page_rows(&self, cx: &App) -> isize {
        let viewport = self.scroll.0.borrow().base_handle.bounds().size.height;
        lk::page_step(viewport, layout::control_row_h(cx)) as isize
    }

    fn set_mono_only(&mut self, on: bool, cx: &mut Context<Self>) {
        self.mono_only = on;
        if on {
            self.start_scan(cx);
        }
        self.refilter(cx);
    }

    /// 목록 초점에서 친 글자는 찾기 칸으로 보낸다(설정 > 단축키 목록과 같다).
    fn on_list_key_down(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let m = &e.keystroke.modifiers;
        if m.control || m.alt || m.platform || m.function {
            return;
        }
        let Some(ch) = e.keystroke.key_char.as_deref() else { return };
        if ch.is_empty() || ch.chars().any(|c| c.is_control() || c.is_whitespace()) {
            return;
        }
        let text = format!("{}{ch}", self.search.read(cx).value());
        self.search.update(cx, |s, cx| {
            s.set_value(text, window, cx);
            s.focus(window, cx);
        });
        self.refilter(cx);
        cx.stop_propagation();
    }

    fn list_actions<E: InteractiveElement>(&self, el: E, cx: &mut Context<Self>) -> E {
        el.on_action(cx.listener(|this, _: &lk::SelectPrev, _, cx| this.move_selection(-1, cx)))
            .on_action(cx.listener(|this, _: &lk::SelectNext, window, cx| {
                // 찾기 칸 ↓ = 목록으로
                if lk::from_search(&this.search.read(cx).focus_handle(cx), window) {
                    this.list_focus.focus(window, cx);
                    if this.selected_ix().is_some() {
                        return cx.notify();
                    }
                }
                this.move_selection(1, cx)
            }))
            .on_action(cx.listener(|this, _: &lk::PageUp, _, cx| {
                let p = this.page_rows(cx);
                this.move_selection(-p, cx)
            }))
            .on_action(cx.listener(|this, _: &lk::PageDown, _, cx| {
                let p = this.page_rows(cx);
                this.move_selection(p, cx)
            }))
            .on_action(cx.listener(|this, _: &lk::SelectFirst, _, cx| this.move_selection(isize::MIN / 2, cx)))
            .on_action(cx.listener(|this, _: &lk::SelectLast, _, cx| this.move_selection(isize::MAX / 2, cx)))
            // Enter(찾기 칸·목록 모두) = 고른 글꼴로 선택하고 닫기. 고른 줄이 없으면 그대로.
            .on_action(cx.listener(|this, _: &lk::Activate, window, cx| {
                if this.selected_ix().is_some() {
                    let s = this.submit.clone();
                    window.defer(cx, move |window, cx| s.run(window, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &lk::Copy, _, cx| {
                if let Some(s) = this.selected.clone().filter(|s| !s.is_empty()) {
                    cx.write_to_clipboard(ClipboardItem::new_string(s));
                }
            }))
            .on_action(cx.listener(|this, _: &lk::FocusSearch, window, cx| this.search.update(cx, |s, cx| s.focus(window, cx))))
            // Esc: 찾기 칸에 글이 있으면 입력란이 지운다(넘김). 아니면 고르기 창만 닫는다(설정 대화상자는 그대로).
            .on_action(cx.listener(|this, _: &lk::Cancel, window, cx| {
                if lk::from_search(&this.search.read(cx).focus_handle(cx), window) && !this.search.read(cx).value().is_empty() {
                    return cx.propagate();
                }
                window.dispatch_action(Box::new(gpui_kit::component::dialog::Cancel), cx);
            }))
    }

    fn render_rows(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme();
        let (fg, accent, hover) = (theme.foreground, theme.primary, theme.list_hover);
        let row_h = layout::control_row_h(cx);
        let focused = self.list_focus.is_focused(window);
        let sel = self.selected_ix();
        let mark_w = lk::col_w(20., cx);
        let ui_font = cx.theme().font_family.clone();
        range
            .filter_map(|ix| {
                let row = *self.visible.get(ix)?;
                let value = self.value_of(row);
                let is_current = value.eq_ignore_ascii_case(&self.current);
                let selected = sel == Some(ix);
                let (label, family): (SharedString, SharedString) = match row {
                    None => (t!("mdset.fontpick.default").into(), ui_font.clone()),
                    Some(i) => (self.names[i].clone().into(), self.names[i].clone().into()),
                };
                Some(
                    h_flex()
                        .id(("mdset-fontpick-row", ix))
                        .debug_selector(move || format!("mdset-fontpick-row-{ix}"))
                        .w_full()
                        .min_w_0()
                        .h(row_h)
                        .px(layout::row_pad_x(cx))
                        .gap(layout::gap_md(cx))
                        .items_center()
                        .when_some(chrome::row_bg(selected, focused, cx), |el, bg| el.bg(bg))
                        .when(!selected, |el| el.hover(move |s| s.bg(hover)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                                this.list_focus.focus(window, cx);
                                this.select_ix(ix, cx);
                                if ev.click_count == 2 {
                                    let s = this.submit.clone();
                                    window.defer(cx, move |window, cx| s.run(window, cx));
                                }
                            }),
                        )
                        .child(
                            div()
                                .w(mark_w)
                                .flex_none()
                                .flex()
                                .justify_center()
                                .when(is_current, |el| el.child(chrome::icon(Lucide::Check, IconSize::Small, cx).text_color(accent))),
                        )
                        // 미리 보기: 이름을 그 글꼴로(글자 크기는 UI 크기)
                        .child(div().flex_1().min_w_0().truncate().text_ui().text_color(fg).font_family(family).child(label))
                        .into_any_element(),
                )
            })
            .collect()
    }

    /// 시험용: 보이는 줄의 값(기본 글꼴 = 빈 글).
    #[cfg(test)]
    pub(crate) fn visible_values(&self) -> Vec<String> {
        self.visible.iter().map(|r| self.value_of(*r)).collect()
    }

    #[cfg(test)]
    pub(crate) fn selected_value(&self) -> Option<String> {
        self.selected.clone()
    }

    #[cfg(test)]
    pub(crate) fn kind(&self) -> FontKind {
        self.kind
    }

    /// 시험용: 이 창이 보는 설치 글꼴 수.
    #[cfg(test)]
    pub(crate) fn font_count(&self) -> usize {
        self.names.len()
    }
}

/// 시험용: 설치 글꼴 목록 대신 쓸 이름(시험 플랫폼에는 글꼴이 없다).
#[cfg(test)]
pub(crate) struct TestFontNames(pub Vec<String>);
#[cfg(test)]
impl Global for TestFontNames {}

/// 시험용: 지금 열린 글꼴 고르기 창.
#[cfg(test)]
pub(crate) struct FontPickerHandle(pub WeakEntity<FontPicker>);
#[cfg(test)]
impl Global for FontPickerHandle {}

impl Render for FontPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 배경 판정이 진행되면(창을 다시 그리면) 새로 판정된 글꼴을 목록에 넣는다
        if self.mono_only && self.known_count(cx) != self.known_at_filter {
            self.refilter(cx);
        }
        let border = cx.theme().border;
        let scanning = self.mono_only && lumi_theme::font_check::monospace_scan_running(cx);
        let mono_row = (self.kind == FontKind::Editor).then(|| {
            h_flex()
                .w_full()
                .min_w_0()
                .gap(layout::gap_md(cx))
                .items_center()
                .child(
                    div().debug_selector(|| "mdset-fontpick-mono".into()).child(
                        Checkbox::new("mdset-fontpick-mono")
                            .small()
                            .label(t!("mdset.fontpick.mono_only"))
                            .checked(self.mono_only)
                            .on_click(cx.listener(|this, on: &bool, _, cx| this.set_mono_only(*on, cx))),
                    ),
                )
                .when(scanning, |el| {
                    let (done, total) = (self.known_count(cx), self.names.len());
                    el.child(dialog_kit::hint_text(t!("mdset.fontpick.scanning", done = done as i64, total = total as i64), cx))
                })
        });
        let count = self.visible.len();
        let list_h = layout::control_row_h(cx) * VISIBLE_ROWS;
        let body = if count == 0 {
            div()
                .size_full()
                .child(EmptyState::new(t!("mdset.fontpick.empty")).icon(Lucide::SearchX).debug_selector("mdset-fontpick-empty"))
                .into_any_element()
        } else {
            div()
                .id("mdset-fontpick-wrap")
                .relative()
                .size_full()
                .child(uniform_list("mdset-fontpick-rows", count, cx.processor(Self::render_rows)).track_scroll(&self.scroll).size_full())
                .vertical_scrollbar(&self.scroll)
                .into_any_element()
        };
        let list = v_flex()
            .id("mdset-fontpick-list")
            .debug_selector(|| "mdset-fontpick-list".into())
            .key_context(format!("MdFontPick {}", lk::LIST_CONTEXT).as_str())
            .track_focus(&self.list_focus)
            .on_key_down(cx.listener(Self::on_list_key_down))
            .w_full()
            .min_w_0()
            .h(list_h)
            .border_1()
            .border_color(border)
            .child(body);
        let _ = window;
        let root = v_flex()
            .w_full()
            .min_w_0()
            .gap(dialog_kit::row_gap(cx))
            .child(lumi_shell::SearchInput::new("mdset-fontpick-search", &self.search).drives_list())
            .children(mono_row)
            .child(list);
        self.list_actions(root, cx)
    }
}
