//! 「자료 묶음 만들기」 대화상자(docs/71 11.10절): 내 템플릿·스니펫·키맵 프리셋·교정표 가운데 체크한 것을 묶어 `.lumiplugin` 으로 쓴다.
//! 매니저 「자료 묶음」 구역 머리 줄·묶음 줄의 우클릭 메뉴와 묶음 도구 줄이 연다.
//!
//! - 칸(새 플러그인 양식 `plugin_new.rs` 의 입력 규칙): 이름(필수) · ID(이름에서 제안, 직접 고치면 제안을 멈춘다 — 비우면 다시 제안,
//!   영문 소문자·숫자·`-`) · 한 줄 설명 · 버전(기본 1.0.0, 숫자와 점) · 만든 사람(설정 `[scripts] author` 를 같이 쓴다).
//! - 항목: 내 것 뿌리의 파일만(배포본 템플릿·스니펫은 앱과 함께 오므로 묶지 않는다). 종류별 머리 + 체크 상자, 형식이 맞지 않는 파일은
//!   체크할 수 없고 까닭을 옆에 보인다. 목록은 높이 상한 + 스크롤바.
//! - [만들기...]는 검사를 지나야 눌린다 — 못 지나면 까닭 한 줄. 누르면 대화상자를 닫고 저장 창(기본 이름 `<id>-<판>.lumiplugin`).

use std::path::{Path, PathBuf};

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth, FormSubmit, LabelWidth};
use lumi_theme::TextRoleExt as _;
use md_studio_scripts::newplugin;
use md_studio_scripts::pack::{self, ItemKind, NewPack};

use crate::ext::data_pack;
use crate::ext::ext_prefs::{ext, update_ext};

/// 고를 수 있는 내 항목 하나.
#[derive(Clone, Debug)]
pub(crate) struct Candidate {
    pub kind: ItemKind,
    /// 종류 폴더 안 경로(`/`).
    pub rel: String,
    pub path: PathBuf,
    /// 보이는 이름.
    pub name: String,
    /// 묶을 수 없는 까닭(형식).
    pub problem: Option<String>,
}

/// 내 것 뿌리의 항목들(종류 → 경로 차례). 템플릿·스니펫은 뿌리와 한 겹 분류 폴더의 `.md`, 키맵은 `*.toml`, 교정표는 `*.csv`.
pub(crate) fn candidates(dirs: &pack::Dirs) -> Vec<Candidate> {
    let mut out = Vec::new();
    for kind in ItemKind::ALL {
        let root = dirs.of(kind);
        let mut files: Vec<(String, PathBuf)> = Vec::new();
        let want = |p: &Path| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case(kind.ext()));
        for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
            let p = e.path();
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with('.') {
                continue;
            }
            if p.is_dir() && matches!(kind, ItemKind::Template | ItemKind::Snippet) {
                for f in std::fs::read_dir(&p).into_iter().flatten().flatten() {
                    let fp = f.path();
                    if want(&fp) {
                        files.push((format!("{n}/{}", f.file_name().to_string_lossy()), fp));
                    }
                }
            } else if want(&p) {
                files.push((n, p));
            }
        }
        files.sort();
        for (rel, path) in files {
            let (name, problem) = match pack::item_from_file(kind, &rel, &path, data_pack::keymap_check) {
                Ok(i) => (i.name, None),
                Err(e) => (Path::new(&rel).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), Some(e)),
            };
            out.push(Candidate { kind, rel, path, name, problem });
        }
    }
    out
}

pub(crate) struct NewPackForm {
    name: Entity<InputState>,
    id: Entity<InputState>,
    summary: Entity<InputState>,
    version: Entity<InputState>,
    author: Entity<InputState>,
    items: Vec<Candidate>,
    checked: Vec<bool>,
    id_edited: bool,
    submit: FormSubmit,
    failed: Option<String>,
    list_scroll: ScrollHandle,
    _subs: Vec<Subscription>,
}

/// 연다.
pub(crate) fn open(window: &mut Window, cx: &mut App) {
    let dialog = dialog_kit::form_dialog("HelpScripts", || t!("pack.new_title").into()).width(DialogWidth::M);
    let submit = dialog.submitter();
    let form = cx.new(|cx| NewPackForm::new(submit, window, cx));
    #[cfg(test)]
    cx.set_global(Probe(form.downgrade()));
    let weak = form.downgrade();
    let first = form.read(cx).name.read(cx).focus_handle(cx);
    dialog
        .initial_focus(first)
        .on_submit(move |window, cx| weak.update(cx, |f, cx| f.create(window, cx)).unwrap_or(true))
        .open(window, cx, move |d, _, _| d.child(form.clone()));
}

impl NewPackForm {
    fn new(submit: FormSubmit, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let line = |v: String, ph: String, window: &mut Window, cx: &mut Context<Self>| cx.new(|cx| InputState::new(window, cx).placeholder(ph).default_value(v));
        let name = line(String::new(), t!("pack.f_name_ph"), window, cx);
        let id = line(String::new(), t!("plugnew.id_ph"), window, cx);
        let summary = line(String::new(), t!("pack.f_desc_ph"), window, cx);
        let version = line("1.0.0".into(), "1.0.0".into(), window, cx);
        let author = line(ext(cx).scripts.author, String::new(), window, cx);
        let mut subs = vec![
            cx.subscribe_in(&name, window, |this: &mut Self, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::Change) {
                    if !this.id_edited {
                        let s = newplugin::suggest_id(&this.name.read(cx).value());
                        this.id.update(cx, |st, cx| st.set_value(s, window, cx));
                    }
                    this.failed = None;
                    cx.notify();
                }
            }),
            cx.subscribe_in(&id, window, |this: &mut Self, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.id_edited = !this.id.read(cx).value().is_empty();
                    this.failed = None;
                    cx.notify();
                }
            }),
        ];
        for input in [&summary, &version, &author] {
            subs.push(cx.subscribe_in(input, window, |this: &mut Self, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.failed = None;
                    cx.notify();
                }
            }));
        }
        let items = candidates(&data_pack::dirs(cx));
        let checked = vec![false; items.len()];
        Self { name, id, summary, version, author, items, checked, id_edited: false, submit, failed: None, list_scroll: ScrollHandle::new(), _subs: subs }
    }

    fn text(e: &Entity<InputState>, cx: &App) -> String {
        e.read(cx).value().trim().to_string()
    }

    fn value(&self, cx: &App) -> NewPack {
        NewPack { id: Self::text(&self.id, cx), name: Self::text(&self.name, cx), version: Self::text(&self.version, cx), author: Self::text(&self.author, cx), description: Self::text(&self.summary, cx) }
    }

    /// 첫 문제: (까닭, 오류인가 — 아직 비었을 때는 안내 글).
    fn problem(&self, cx: &App) -> Option<(String, bool)> {
        let v = self.value(cx);
        if v.name.is_empty() {
            return Some((t!("pack.f_need_name"), false));
        }
        match newplugin::id_shape(&v.id) {
            Err(newplugin::IdProblem::Empty) => return Some((t!("plugnew.id_empty"), true)),
            Err(newplugin::IdProblem::TooLong) => return Some((t!("plugnew.id_long"), true)),
            Err(newplugin::IdProblem::Reserved) => return Some((t!("plugnew.id_reserved", id = v.id.clone()), true)),
            Err(_) => return Some((t!("plugnew.id_chars"), true)),
            Ok(()) => {}
        }
        if !newplugin::version_ok(&v.version) {
            return Some((t!("plugnew.version_bad"), true));
        }
        if !self.checked.iter().any(|c| *c) {
            return Some((t!("pack.f_need_item"), false));
        }
        self.failed.clone().map(|f| (f, true))
    }

    fn ready(&self, cx: &App) -> bool {
        self.problem(cx).is_none()
    }

    /// 체크한 것으로 묶음을 만든다.
    fn build(&self, cx: &App) -> Result<pack::Pack, String> {
        let mut items = Vec::new();
        for (c, _) in self.items.iter().zip(&self.checked).filter(|(_, on)| **on) {
            items.push(pack::item_from_file(c.kind, &c.rel, &c.path, data_pack::keymap_check).map_err(|e| format!("{}: {e}", c.rel))?);
        }
        pack::build(&self.value(cx), items, data_pack::keymap_check)
    }

    /// [만들기...]·Enter: 묶어 보고(검사) 닫은 뒤 저장 창.
    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.failed = None;
        if !self.ready(cx) {
            cx.notify();
            return false;
        }
        match self.build(cx) {
            Ok(p) => {
                let author = Self::text(&self.author, cx);
                if ext(cx).scripts.author != author {
                    update_ext(cx, move |e| e.scripts.author = author.clone());
                }
                window.defer(cx, move |window, cx| data_pack::export_with_dialog(p, window, cx));
                true
            }
            Err(e) => {
                self.failed = Some(t!("plugnew.invalid", error = e));
                cx.notify();
                false
            }
        }
    }
}

fn kind_title(k: ItemKind) -> String {
    t!(match k {
        ItemKind::Template => "pack.k_template",
        ItemKind::Snippet => "pack.k_snippet",
        ItemKind::Keymap => "pack.k_keymap",
        ItemKind::Corrections => "pack.k_corrections",
    })
}

impl Render for NewPackForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let w = LabelWidth::Short;
        let gap = dialog_kit::row_gap(cx);
        let problem = self.problem(cx);
        let ready = problem.is_none();
        let muted = cx.theme().muted_foreground;

        // 항목 목록: 종류 머리 + 체크 상자(형식이 맞지 않으면 끄고 까닭)
        let mut list = v_flex().gap(lumi_theme::layout::gap_xs(cx));
        if self.items.is_empty() {
            list = list.child(dialog_kit::hint_text(t!("pack.f_none"), cx));
        }
        let mut last: Option<ItemKind> = None;
        for (i, c) in self.items.iter().enumerate() {
            if last != Some(c.kind) {
                last = Some(c.kind);
                list = list.child(div().pt(lumi_theme::layout::gap_sm(cx)).text_ui().font_weight(FontWeight::SEMIBOLD).child(kind_title(c.kind)));
            }
            let label = if c.rel.contains('/') { format!("{} · {}", c.rel.split('/').next().unwrap_or_default(), c.name) } else { c.name.clone() };
            list = list.child(
                h_flex()
                    .gap(lumi_theme::layout::gap_md(cx))
                    .child(Checkbox::new(("packnew-item", i)).small().label(label).checked(self.checked[i]).disabled(c.problem.is_some()).on_click(cx.listener(move |v, on: &bool, _, cx| {
                        v.checked[i] = *on;
                        v.failed = None;
                        cx.notify();
                    })))
                    .when_some(c.problem.clone(), |r, why| r.child(div().min_w_0().truncate().text_small().text_color(muted).child(t!("pack.f_bad", reason = why)))),
            );
        }
        let count = self.checked.iter().filter(|c| **c).count();
        let row_h = lumi_theme::layout::row_h(cx);
        let items = div()
            .id("packnew-items")
            .debug_selector(|| "packnew-items".into())
            .w_full()
            .max_h(row_h * 12.)
            .overflow_y_scroll()
            .track_scroll(&self.list_scroll)
            .vertical_scrollbar(&self.list_scroll)
            .child(list);
        let fields = v_flex()
            .gap(gap)
            .child(dialog_kit::field_row(t!("plugnew.name"), w, Input::new(&self.name).small(), cx))
            .child(dialog_kit::field_row(t!("plugnew.id"), w, Input::new(&self.id).small(), cx))
            .child(dialog_kit::field_row(t!("plugnew.summary"), w, Input::new(&self.summary).small(), cx))
            .child(
                h_flex()
                    .w_full()
                    .gap(dialog_kit::group_gap(cx))
                    .child(div().flex_1().min_w_0().child(dialog_kit::field_row(t!("plugnew.version"), w, Input::new(&self.version).small(), cx)))
                    .child(div().flex_1().min_w_0().child(dialog_kit::field_row(t!("plugnew.author"), w, Input::new(&self.author).small(), cx))),
            )
            .child(dialog_kit::section(t!("pack.sec_items"), cx))
            .child(items)
            .child(dialog_kit::hint_text(t!("pack.f_selected", count = count as i64), cx));
        let _ = window;
        v_flex()
            .id("packnew")
            .debug_selector(|| "packnew".into())
            .gap(gap)
            .child(fields)
            .when_some(problem, |d, (why, error)| d.child(if error { dialog_kit::error_text(why, cx) } else { dialog_kit::hint_text(why, cx) }.debug_selector(|| "packnew-why".into())))
            .child(dialog_kit::button_row(cx).ok(self.submit.button("packnew-ok", t!("pack.f_create")).disabled(!ready)).cancel(dialog_kit::cancel_button("packnew-cancel")))
    }
}

#[cfg(test)]
struct Probe(WeakEntity<NewPackForm>);
#[cfg(test)]
impl Global for Probe {}

#[cfg(test)]
pub(crate) fn form_for_test(cx: &App) -> Option<Entity<NewPackForm>> {
    cx.try_global::<Probe>().and_then(|p| p.0.upgrade())
}

#[cfg(test)]
impl NewPackForm {
    /// (항목 (종류 폴더/경로, 까닭 있나), [만들기]가 눌리나, 까닭).
    pub(crate) fn state_for_test(&self, cx: &App) -> (Vec<(String, bool)>, bool, Option<String>) {
        (self.items.iter().map(|c| (format!("{}/{}", c.kind.folder(), c.rel), c.problem.is_some())).collect(), self.ready(cx), self.problem(cx).map(|p| p.0))
    }

    pub(crate) fn check_for_test(&mut self, i: usize, on: bool, cx: &mut Context<Self>) {
        self.checked[i] = on;
        cx.notify();
    }

    pub(crate) fn input_for_test(&self, which: &str) -> Entity<InputState> {
        match which {
            "name" => &self.name,
            "id" => &self.id,
            "version" => &self.version,
            _ => &self.summary,
        }
        .clone()
    }

    pub(crate) fn build_for_test(&self, cx: &App) -> Result<pack::Pack, String> {
        self.build(cx)
    }
}
