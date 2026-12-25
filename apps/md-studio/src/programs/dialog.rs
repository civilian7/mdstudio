//! 「외부 프로그램」 설정 창(도구 > 외부 프로그램 > 외부 프로그램 설정..., Delphi 「Tool Properties」 에 해당).
//!
//! 왼쪽 목록(자리 번호·이름·그 자리 명령의 단축키, 스크롤바) + [추가] [삭제] [위로] [아래로], 오른쪽에 고른 항목의 칸:
//! 이름 · 프로그램(찾아보기) · 인자([매크로 ▾] 로 넣기) · 작업 폴더([매크로 ▾]) · 출력 · 실행 전에 현재 문서 저장.
//! 고치는 것은 사본이고 **[저장]·Enter 에서만** 설정에 쓴다([취소]·Esc 는 버린다). [저장] 은 모든 항목을 검사한다(실행 파일 꼴·
//! 모르는 매크로·따옴표) — 틀린 항목이 있으면 그 항목을 고르고 오류를 보이며 닫지 않는다.
//! 저장할 때 지문: 이 창에서 새로 만들었거나 바꾼 항목만 확인한 것으로 적는다. 설정 파일에서 들어와 확인받지 않은 항목은 그대로
//! 두어 처음 실행할 때 묻는다(창에 보였다는 것만으로 확인으로 치지 않는다).

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    button::Button,
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu as _, PopupMenuItem},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::*;
use gpui_kit::prelude::FluentBuilder as _;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth, LabelWidth};
use lumi_theme::layout;

use super::{MAX_PROGRAMS, Output, Program, command_id, fingerprint, macros};

/// 칸.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Field {
    Name,
    Path,
    Args,
    Folder,
}

pub(crate) struct ProgramsDialog {
    /// 열 때의 목록(지문 판정용).
    original: Vec<Program>,
    items: Vec<Program>,
    sel: Option<usize>,
    name: Entity<InputState>,
    path: Entity<InputState>,
    args: Entity<InputState>,
    folder: Entity<InputState>,
    error: Option<String>,
    /// 칸을 채우는 동안(Change 사건을 사본에 되쓰지 않는다).
    loading: bool,
    scroll: ScrollHandle,
    _subs: Vec<Subscription>,
}

impl ProgramsDialog {
    fn new(items: Vec<Program>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mk = |ph: Option<String>, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| {
                let s = InputState::new(window, cx);
                match ph {
                    Some(p) => s.placeholder(p),
                    None => s,
                }
            })
        };
        let name = mk(None, window, cx);
        let path = mk(None, window, cx);
        let args = mk(Some(t!("programs.args_placeholder")), window, cx);
        let folder = mk(Some(t!("programs.folder_placeholder")), window, cx);
        let mut subs = Vec::new();
        for (field, input) in [(Field::Name, &name), (Field::Path, &path), (Field::Args, &args), (Field::Folder, &folder)] {
            subs.push(cx.subscribe(input, move |this: &mut Self, input, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) && !this.loading {
                    let text = input.read(cx).value().to_string();
                    this.apply(field, text);
                    cx.notify();
                }
            }));
        }
        let mut d = ProgramsDialog {
            original: items.clone(),
            items,
            sel: None,
            name,
            path,
            args,
            folder,
            error: None,
            loading: false,
            scroll: ScrollHandle::new(),
            _subs: subs,
        };
        if !d.items.is_empty() {
            d.select(0, window, cx);
        }
        d
    }

    fn apply(&mut self, field: Field, text: String) {
        let Some(it) = self.sel.and_then(|i| self.items.get_mut(i)) else { return };
        match field {
            Field::Name => it.name = text,
            Field::Path => it.path = text,
            Field::Args => it.args = text,
            Field::Folder => it.folder = text,
        }
        self.error = None;
    }

    fn input(&self, field: Field) -> &Entity<InputState> {
        match field {
            Field::Name => &self.name,
            Field::Path => &self.path,
            Field::Args => &self.args,
            Field::Folder => &self.folder,
        }
    }

    /// 칸에 글을 넣고 사본에도 쓴다(`set_value` 는 Change 사건을 내지 않는다).
    fn set_field(&mut self, field: Field, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.input(field).clone().update(cx, |s, cx| s.set_value(text.clone(), window, cx));
        self.apply(field, text);
        cx.notify();
    }

    fn select(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(it) = self.items.get(ix).cloned() else { return };
        self.sel = Some(ix);
        self.loading = true;
        for (input, value) in [(&self.name, it.name), (&self.path, it.path), (&self.args, it.args), (&self.folder, it.folder)] {
            input.update(cx, |s, cx| s.set_value(value, window, cx));
        }
        self.loading = false;
        self.scroll.scroll_to_item(ix);
        cx.notify();
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.items.len() >= MAX_PROGRAMS {
            self.error = Some(t!("programs.err.full", count = MAX_PROGRAMS.to_string()));
            cx.notify();
            return;
        }
        self.items.push(Program { name: t!("programs.new_name"), ..Default::default() });
        let ix = self.items.len() - 1;
        self.select(ix, window, cx);
        self.name.update(cx, |s, cx| s.focus(window, cx));
    }

    fn remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.sel else { return };
        self.items.remove(ix);
        self.sel = None;
        self.error = None;
        if self.items.is_empty() {
            self.loading = true;
            for input in [&self.name, &self.path, &self.args, &self.folder] {
                input.update(cx, |s, cx| s.set_value("", window, cx));
            }
            self.loading = false;
        } else {
            self.select(ix.min(self.items.len() - 1), window, cx);
        }
        cx.notify();
    }

    fn move_by(&mut self, dir: isize, cx: &mut Context<Self>) -> bool {
        let Some(ix) = self.sel else { return false };
        let to = ix as isize + dir;
        if to < 0 || to as usize >= self.items.len() {
            return false;
        }
        self.items.swap(ix, to as usize);
        self.sel = Some(to as usize);
        self.scroll.scroll_to_item(to as usize);
        cx.notify();
        true
    }

    fn set_output(&mut self, o: Output, cx: &mut Context<Self>) {
        if let Some(it) = self.sel.and_then(|i| self.items.get_mut(i)) {
            it.set_output(o);
        }
        cx.notify();
    }

    fn set_save_first(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Some(it) = self.sel.and_then(|i| self.items.get_mut(i)) {
            it.save_first = on;
        }
        cx.notify();
    }

    /// 매크로를 칸 끝에 넣는다(인자 칸은 빈칸으로 띄운다).
    fn insert_macro(&mut self, field: Field, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.input(field).clone();
        let v = input.read(cx).value().to_string();
        let sep = if field == Field::Args && !v.is_empty() && !v.ends_with(' ') { " " } else { "" };
        self.set_field(field, format!("{v}{sep}$({name})"), window, cx);
        input.update(cx, |s, cx| s.focus(window, cx));
    }

    /// 모든 항목을 검사한다. 틀린 첫 항목 번호와 문구.
    fn validate(&self) -> Result<(), (usize, String)> {
        for (i, it) in self.items.iter().enumerate() {
            macros::check_program_text(&it.path).map_err(|e| (i, e.text(it.path.trim())))?;
            macros::check_template(&it.args, true).map_err(|e| (i, e.text()))?;
            macros::check_template(&it.folder, false).map_err(|e| (i, e.text()))?;
        }
        Ok(())
    }

    /// 저장할 목록(지문을 정한다): 열 때 확인받지 않았던 것과 같은 내용이면 그대로 확인받지 않은 채, 나머지는 확인한 것으로.
    fn to_save(&self) -> Vec<Program> {
        self.items
            .iter()
            .map(|it| {
                let mut it = it.clone();
                it.path = it.path.trim().trim_matches('"').to_string();
                let fp = fingerprint(&it);
                let untouched_unapproved = self.original.iter().any(|o| fingerprint(o) == fp && !o.is_approved());
                it.approved = if untouched_unapproved { String::new() } else { fp };
                it
            })
            .collect()
    }

    /// [저장]: 검사 → 설정에 쓴다. `true` = 닫기.
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Err((ix, msg)) = self.validate() {
            self.select(ix, window, cx);
            self.error = Some(msg);
            cx.notify();
            return false;
        }
        let items = self.to_save();
        super::save_programs(items, cx);
        true
    }

    fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(t!("programs.pick_program").into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(p) = paths.into_iter().next() else { return };
            let _ = this.update_in(cx, |v, window, cx| v.set_program_path(&p, window, cx));
        })
        .detach();
    }

    /// 고른 실행 파일을 칸에 넣는다. 이름을 아직 바꾸지 않았으면 실행 파일 이름으로.
    fn set_program_path(&mut self, p: &std::path::Path, window: &mut Window, cx: &mut Context<Self>) {
        if self.sel.is_none() {
            self.add(window, cx);
        }
        let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        if self.sel.and_then(|i| self.items.get(i)).is_some_and(|it| it.name == t!("programs.new_name") || it.name.trim().is_empty()) {
            self.set_field(Field::Name, stem, window, cx);
        }
        self.set_field(Field::Path, p.display().to_string(), window, cx);
    }

    fn row(&self, ix: usize, it: &Program, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let selected = self.sel == Some(ix);
        let key = lumi_shell::keymap::current_keystrokes(cx, &command_id(ix)).first().map(|k| lumi_shell::keymap::display(k)).unwrap_or_default();
        h_flex()
            .id(("md-programs-row", ix))
            .debug_selector(move || format!("md-programs-row-{ix}"))
            .w_full()
            .h(layout::row_h(cx))
            .px(layout::row_pad_x(cx))
            .gap(layout::gap_md(cx))
            .items_center()
            .when(selected, |d| d.bg(theme.list_active).text_color(theme.foreground))
            .when(!selected, |d| d.hover(|s| s.bg(theme.list_hover)))
            .child(div().flex_none().w(px(18.)).text_color(theme.muted_foreground).child(format!("{}", ix + 1)))
            .child(div().flex_1().min_w_0().truncate().child(it.shown_name()))
            .when(!key.is_empty(), |d| d.child(div().flex_none().text_xs().text_color(theme.muted_foreground).child(key)))
            .on_click(cx.listener(move |v, _, window, cx| v.select(ix, window, cx)))
            .into_any_element()
    }

    fn macro_menu(&self, id: &'static str, field: Field, cx: &mut Context<Self>) -> impl IntoElement {
        let weak = cx.entity().downgrade();
        Button::new(id).small().outline().label(t!("programs.macro")).dropdown_caret(true).dropdown_menu(move |mut m, _, _| {
            for (name, key) in macros::MACROS {
                let weak = weak.clone();
                m = m.item(PopupMenuItem::new(format!("$({name})   {}", t!(key))).on_click(move |_, window, cx| {
                    let _ = weak.update(cx, |v, cx| v.insert_macro(field, name, window, cx));
                }));
            }
            m
        })
    }
}

impl Render for ProgramsDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let rows: Vec<AnyElement> = self.items.clone().iter().enumerate().map(|(i, it)| self.row(i, it, cx)).collect();
        let empty = rows.is_empty();
        let has_sel = self.sel.is_some();
        let (can_up, can_down) = (self.sel.is_some_and(|i| i > 0), self.sel.is_some_and(|i| i + 1 < self.items.len()));
        let list = v_flex()
            .w(px(230.))
            .flex_none()
            .gap(layout::gap_md(cx))
            .child(
                div()
                    .relative()
                    .h(layout::row_h(cx) * 11.)
                    .w_full()
                    .border_1()
                    .border_color(theme.border)
                    .child(
                        v_flex()
                            .id("md-programs-list")
                            .debug_selector(|| "md-programs-list".to_string())
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .children(rows)
                            .when(empty, |d| d.child(div().p(layout::row_pad_x(cx)).child(dialog_kit::hint_text(t!("programs.empty"), cx)))),
                    )
                    .vertical_scrollbar(&self.scroll),
            )
            .child(
                h_flex()
                    .gap(layout::gap_sm(cx))
                    .flex_wrap()
                    .child(Button::new("md-programs-add").debug_selector(|| "md-programs-add".to_string()).small().outline().label(t!("programs.add")).on_click(cx.listener(|v, _, window, cx| v.add(window, cx))))
                    .child(
                        Button::new("md-programs-remove")
                            .debug_selector(|| "md-programs-remove".to_string())
                            .small()
                            .outline()
                            .label(t!("programs.remove"))
                            .disabled(!has_sel)
                            .on_click(cx.listener(|v, _, window, cx| v.remove(window, cx))),
                    )
                    .child(Button::new("md-programs-up").small().outline().label(t!("programs.up")).disabled(!can_up).on_click(cx.listener(|v, _, _, cx| {
                        v.move_by(-1, cx);
                    })))
                    .child(Button::new("md-programs-down").small().outline().label(t!("programs.down")).disabled(!can_down).on_click(cx.listener(|v, _, _, cx| {
                        v.move_by(1, cx);
                    }))),
            );
        let cur = self.sel.and_then(|i| self.items.get(i)).cloned();
        let lw = LabelWidth::Short;
        let form = match cur {
            None => v_flex().flex_1().min_w_0().child(dialog_kit::hint_text(t!("programs.pick_hint"), cx)),
            Some(it) => {
                let weak = cx.entity().downgrade();
                let weak2 = weak.clone();
                let browse = cx.listener(|v, _: &ClickEvent, window, cx| v.browse(window, cx));
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(dialog_kit::row_gap(cx))
                    .child(dialog_kit::field_row(t!("programs.field.name"), lw, Input::new(&self.name).small(), cx))
                    .child(dialog_kit::field_row(t!("programs.field.program"), lw, dialog_kit::path_field(&self.path, "md-programs-browse", browse, cx), cx))
                    .child(dialog_kit::field_row(
                        t!("programs.field.args"),
                        lw,
                        h_flex().w_full().gap(layout::gap_md(cx)).child(div().flex_1().min_w_0().child(Input::new(&self.args).small())).child(self.macro_menu("md-programs-args-macro", Field::Args, cx)),
                        cx,
                    ))
                    .child(dialog_kit::field_row(
                        t!("programs.field.folder"),
                        lw,
                        h_flex().w_full().gap(layout::gap_md(cx)).child(div().flex_1().min_w_0().child(Input::new(&self.folder).small())).child(self.macro_menu("md-programs-folder-macro", Field::Folder, cx)),
                        cx,
                    ))
                    .child(dialog_kit::field_row(
                        t!("programs.field.output"),
                        lw,
                        crate::ext::settings_ui::pick_dropdown(
                            "md-programs-output",
                            it.output(),
                            Output::ALL.into_iter().map(|o| (o, o.label().into())).collect(),
                            move |o, _, cx| {
                                let _ = weak.update(cx, |v, cx| v.set_output(o, cx));
                            },
                            cx,
                        ),
                        cx,
                    ))
                    .child(dialog_kit::field_row(
                        "",
                        lw,
                        Checkbox::new("md-programs-save-first").small().label(t!("programs.field.save_first")).checked(it.save_first).on_click(move |on: &bool, _, cx| {
                            let on = *on;
                            let _ = weak2.update(cx, |v, cx| v.set_save_first(on, cx));
                        }),
                        cx,
                    ))
                    .when(it.output() != Output::None, |d| {
                        d.child(dialog_kit::field_row("", lw, dialog_kit::hint_text(t!("programs.output_hint", seconds = super::runner::TIMEOUT.as_secs().to_string()), cx), cx))
                    })
            }
        };
        v_flex()
            .id("md-programs-dialog")
            .debug_selector(|| "md-programs-dialog".to_string())
            .w_full()
            .gap(dialog_kit::row_gap(cx))
            .child(h_flex().w_full().items_start().gap(dialog_kit::group_gap(cx)).child(list).child(form))
            .child(dialog_kit::hint_text(t!("programs.hint"), cx))
            .when_some(self.error.clone(), |d, e| d.child(dialog_kit::error_text(e, cx)))
    }
}

/// 열린 창(시험이 고른다).
#[cfg(test)]
#[derive(Default)]
pub(crate) struct OpenDialog(pub Option<WeakEntity<ProgramsDialog>>);
#[cfg(test)]
impl Global for OpenDialog {}

/// 설정 창을 연다.
pub(crate) fn open(window: &mut Window, cx: &mut App) {
    let items = super::programs(cx);
    let view = cx.new(|cx| ProgramsDialog::new(items, window, cx));
    #[cfg(test)]
    cx.set_global(OpenDialog(Some(view.downgrade())));
    let target = view.downgrade();
    let form = dialog_kit::form_dialog("HelpPrograms", || t!("programs.title").into()).width(DialogWidth::Xl).on_submit(move |window, cx| {
        target.upgrade().is_none_or(|v| v.update(cx, |v, cx| v.save(window, cx)))
    });
    let submit = form.submitter();
    form.open(window, cx, move |d, _, cx| {
        d.child(
            v_flex()
                .gap(dialog_kit::row_gap(cx))
                .child(view.clone())
                .child(dialog_kit::button_row(cx).ok(submit.button("md-programs-save", t!("common.save"))).cancel(dialog_kit::cancel_button("md-programs-cancel"))),
        )
    });
}

/// 시험: 열린 창에서 한다(항목 추가·칸 채우기·순서·삭제·저장).
#[cfg(test)]
pub(crate) mod test_api {
    use super::*;

    pub(crate) fn view(cx: &App) -> Option<Entity<ProgramsDialog>> {
        cx.try_global::<OpenDialog>().and_then(|o| o.0.as_ref()).and_then(WeakEntity::upgrade)
    }

    /// 새 항목을 더하고 칸을 채운다(칸은 입력란에 적는 것과 같은 길 — Change 사건).
    pub(crate) fn add(name: &str, path: &str, args: &str, folder: &str, output: Output, window: &mut Window, cx: &mut App) {
        let Some(v) = view(cx) else { return };
        v.update(cx, |d, cx| {
            d.add(window, cx);
            for (field, text) in [(Field::Name, name), (Field::Path, path), (Field::Args, args), (Field::Folder, folder)] {
                d.set_field(field, text.to_string(), window, cx);
            }
            d.set_output(output, cx);
        });
    }

    pub(crate) fn select(ix: usize, window: &mut Window, cx: &mut App) {
        if let Some(v) = view(cx) {
            v.update(cx, |d, cx| d.select(ix, window, cx));
        }
    }

    pub(crate) fn move_by(dir: isize, cx: &mut App) -> bool {
        view(cx).is_some_and(|v| v.update(cx, |d, cx| d.move_by(dir, cx)))
    }

    pub(crate) fn remove(window: &mut Window, cx: &mut App) {
        if let Some(v) = view(cx) {
            v.update(cx, |d, cx| d.remove(window, cx));
        }
    }

    pub(crate) fn insert_macro(args: bool, name: &str, window: &mut Window, cx: &mut App) {
        if let Some(v) = view(cx) {
            v.update(cx, |d, cx| d.insert_macro(if args { Field::Args } else { Field::Folder }, name, window, cx));
        }
    }

    /// 지금 사본의 (이름, 인자) 차례.
    pub(crate) fn rows(cx: &App) -> Vec<(String, String)> {
        view(cx).map(|v| v.read(cx).items.iter().map(|it| (it.name.clone(), it.args.clone())).collect()).unwrap_or_default()
    }

    pub(crate) fn error(cx: &App) -> Option<String> {
        view(cx).and_then(|v| v.read(cx).error.clone())
    }
}
