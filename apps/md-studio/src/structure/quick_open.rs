//! 이동 > 문서로 이동(Ctrl+T): 탐색기 뿌리 아래 문서를 이름 일부로 찾아 연다. 원본 `TfrmMain.ShowGotoDocument` +
//! `LumiMD.QuickPick`(빠른 선택 창) + `LumiMD.LinkIndex`(`MdListDocs`).
//!
//! 원본 규칙:
//! - 열려 있는 문서(지금 탭 빼고)가 먼저, 표시 「열려 있음」 — 탭 사이를 오가는 일이 새로 여는 일보다 잦다. 같은 파일은 한 번.
//! - 이름 = 확장자 뺀 파일 이름, 둘째 줄 = 뿌리 기준 상대 경로(함께 거름, 점수 1/4).
//! - 글자 칸에서 손을 떼지 않는다: ↑↓·PageUp/PageDown·Enter·Esc 를 글자 칸이 받는다. 목록이 비면 「맞는 항목이 없습니다」.
//! - 고를 문서가 하나도 없으면 창을 띄우지 않고 까닭을 알린다.
//!
//! 뿌리: 탐색기에 연 폴더들(없으면 지금 문서의 폴더).

use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{DialogWidth, button_row, cancel_button, form_dialog, row_gap};
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_structure::pick::{filter, list_docs};

use crate::area::AreaHandle;
use lumi_theme::TextRoleExt as _;

gpui_kit::actions!(md_structure_go, [GotoDocument]);

pub(super) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.register(ActionSpec::new("go.document", GotoDocument).icon(Lucide::FileSearch).key("secondary-t").menu(crate::editing::GO_MENU, 90))?;
    Ok(())
}

pub(super) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &GotoDocument, cx| crate::with_window(cx, show));
}

struct Item {
    caption: String,
    detail: String,
    open: bool,
    path: PathBuf,
}

/// 고를 항목들(열린 문서 먼저, 그다음 뿌리 아래 문서).
fn collect(cx: &App) -> Vec<Item> {
    let mut roots: Vec<PathBuf> = cx
        .try_global::<crate::explorer::ExplorerHandle>()
        .and_then(|h| h.0.upgrade())
        .map(|p| p.read(cx).roots())
        .unwrap_or_default();
    let active = crate::editor_ops::path(cx);
    if roots.is_empty() {
        if let Some(dir) = active.as_deref().and_then(Path::parent) {
            roots.push(dir.to_path_buf());
        }
    }
    let rel = |p: &Path| -> String {
        roots
            .iter()
            .find_map(|r| p.strip_prefix(r).ok())
            .map_or_else(|| p.to_string_lossy().into_owned(), |r| r.to_string_lossy().into_owned())
    };
    let mut out: Vec<Item> = Vec::new();
    let add = |p: PathBuf, open: bool, out: &mut Vec<Item>| {
        if out.iter().any(|i| same_path(&i.path, &p)) {
            return;
        }
        let caption = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        out.push(Item { caption, detail: rel(&p), open, path: p });
    };
    if let Some(area) = AreaHandle::get(cx) {
        for tab in area.read(cx).tabs() {
            if let Some(p) = tab.read(cx).user_path()
                && active.as_deref().is_none_or(|a| !same_path(a, &p))
            {
                add(p, true, &mut out);
            }
        }
    }
    for r in &roots {
        for p in list_docs(r) {
            if active.as_deref().is_none_or(|a| !same_path(a, &p)) {
                add(p, false, &mut out);
            }
        }
    }
    out
}

fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) { a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()) } else { a == b }
}

struct QuickOpen {
    items: Vec<Item>,
    keys: Vec<(String, String)>,
    shown: Vec<usize>,
    selected: usize,
    input: Entity<InputState>,
    scroll: UniformListScrollHandle,
    /// 두 번 누르기 = 주 동작(대화상자를 연 뒤 채운다).
    submit: lumi_shell::dialog_kit::FormSubmit,
    _sub: Subscription,
}

impl QuickOpen {
    fn apply_filter(&mut self, cx: &mut Context<Self>) {
        let q = self.input.read(cx).value().to_string();
        self.shown = filter(&q, &self.keys);
        self.selected = 0;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.shown.is_empty() {
            return;
        }
        let n = self.shown.len() as isize;
        self.selected = (self.selected as isize + delta).clamp(0, n - 1) as usize;
        self.scroll.scroll_to_item(self.selected, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn chosen(&self) -> Option<PathBuf> {
        self.shown.get(self.selected).map(|&i| self.items[i].path.clone())
    }
}

impl Render for QuickOpen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (hover, muted, border) = (theme.list_hover, theme.muted_foreground, theme.border);
        // 고른 줄 = 공용 선택 바탕(초점은 늘 이 대화상자 안)
        let sel_bg = lumi_shell::chrome::selection_bg(true, cx);
        let this = cx.entity().downgrade();
        let submit = self.submit.clone();
        let shown = self.shown.clone();
        let selected = self.selected;
        let rows: Vec<(String, String, bool)> = shown.iter().map(|&i| (self.items[i].caption.clone(), self.items[i].detail.clone(), self.items[i].open)).collect();
        let list = uniform_list("md-quickopen-list", rows.len(), move |range, _, _| {
            range
                .map(|ix| {
                    let (caption, detail, open) = rows[ix].clone();
                    let this = this.clone();
                    let submit = submit.clone();
                    v_flex()
                        .id(("md-qo", ix))
                        .px_2()
                        .py_0p5()
                        .cursor_pointer()
                        .when(ix == selected, |d| d.bg(sel_bg))
                        .when(ix != selected, |d| d.hover(move |s| s.bg(hover)))
                        .child(div().truncate().child(caption))
                        .child(
                            div()
                                .truncate()
                                .text_small()
                                .text_color(muted)
                                .child(if open { format!("{} · {}", t!("quickopen.open-mark"), detail) } else { detail }),
                        )
                        .on_click(move |ev: &ClickEvent, window, cx| {
                            let _ = this.update(cx, |q, cx| {
                                q.selected = ix;
                                cx.notify();
                            });
                            if ev.click_count() >= 2 {
                                submit.run(window, cx);
                            }
                        })
                })
                .collect()
        })
        .track_scroll(&self.scroll)
        .h(px(320.));
        v_flex()
            .gap_1()
            .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                let d = match ev.keystroke.key.as_str() {
                    "up" => -1,
                    "down" => 1,
                    "pageup" => -10,
                    "pagedown" => 10,
                    _ => return,
                };
                this.step(d, cx);
                cx.stop_propagation();
            }))
            .child(lumi_shell::SearchInput::new("md-quickopen-search", &self.input))
            .child(
                // 목록에는 스크롤바(다른 목록과 같다), 빈 결과는 공용 빈 상태
                div()
                    .id("md-quickopen-box")
                    .relative()
                    .border_1()
                    .border_color(border)
                    .when(self.shown.is_empty(), |d| {
                        d.h(px(320.)).child(lumi_shell::chrome::EmptyState::new(t!("quickopen.none")).icon(Lucide::SearchX))
                    })
                    .when(!self.shown.is_empty(), |d| d.child(list).vertical_scrollbar(&self.scroll)),
            )
    }
}

fn show(window: &mut Window, cx: &mut App) {
    let items = collect(cx);
    if items.is_empty() {
        window.push_notification(Notification::info(t!("quickopen.empty")), cx);
        return;
    }
    let keys: Vec<(String, String)> = items.iter().map(|i| (i.caption.clone(), i.detail.clone())).collect();
    let input = cx.new(|cx| InputState::new(window, cx).placeholder(t!("quickopen.placeholder")));
    // 언어를 바꾸면 안내 글도 다시 건다(만들 때 한 번 넣은 글)
    lumi_shell::relocalize::track_placeholder(&input, "quickopen.placeholder", window, cx);
    let shown = filter("", &keys);
    let picker = cx.new(|cx| {
        let sub = cx.subscribe(&input, |this: &mut QuickOpen, _, ev: &InputEvent, cx| {
            if let InputEvent::Change = ev {
                this.apply_filter(cx);
            }
        });
        QuickOpen { items, keys, shown, selected: 0, input: input.clone(), scroll: UniformListScrollHandle::new(), submit: Default::default(), _sub: sub }
    });
    let target = picker.downgrade();
    let form = form_dialog("HelpFiles", || t!("quickopen.title").into())
        .width(DialogWidth::L)
        .initial_focus(input.focus_handle(cx))
        .on_submit(move |window, cx| {
            let Some(path) = target.upgrade().and_then(|p| p.read(cx).chosen()) else { return false };
            window.defer(cx, move |window, cx| {
                if let Some(area) = AreaHandle::get(cx) {
                    area.update(cx, |a, cx| a.open_paths(vec![path], window, cx));
                }
            });
            true
        });
    let submit = form.submitter();
    picker.update(cx, |p, _| p.submit = submit.clone());
    form.open(window, cx, move |d, _, cx| {
        d.child(
            v_flex()
                .gap(row_gap(cx))
                .child(picker.clone())
                .child(button_row(cx).ok(submit.button("md-qo-ok", t!("common.ok"))).cancel(cancel_button("md-qo-cancel"))),
        )
    });
}
