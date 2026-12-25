//! 템플릿으로 새 문서 창 = 고르기 + 관리 한 창(2026-11-14 사용자 결정: 「템플릿으로 새 문서」와 「템플릿 매니저」를 하나로).
//! 규칙은 `md_studio_manage::templates`.
//!
//! - 생김새: 위 도구 줄(템플릿|스니펫 갈래 · 새 그룹 · 새 템플릿 · 내 것으로 복제 · 편집기에서 열기 · 이름 바꾸기 · 삭제/숨기기 ·
//!   다시 보이기 · 내 폴더 열기) + 찾기 칸, 왼쪽 나무(뿌리 둘: 배포본·내 것 → 그룹 → 템플릿), 오른쪽 내용 미리 보기(고정폭, 앞 200줄),
//!   아래 [만들기]·[취소]. 항목 오른쪽 단추 메뉴 = 같은 동작.
//! - 여는 길: `file.new_from_template`(템플릿) · `edit.insert_snippet_file`(스니펫, 단추는 [삽입]) · 옛 `file.manage_templates`
//!   (메뉴에는 없다, 팔레트·키맵 하위 호환) — 모두 같은 창.
//! - 할 수 있는 것만 단추를 켠다(원본 `ShowInfo`). 고치는 것은 「편집기에서 열기」(창 안 편집기 없음). 배포본은 「내 것으로 복제」 뒤 고친다.
//! - 배포본 템플릿 「삭제」 = 숨기기(내 것 뿌리 `.hidden`), 숨긴 배포본은 나무에 흐리게 보이고 「다시 보이기」로 되돌린다. 숨긴 것은 만들 수 없다.
//! - 새 템플릿·복제는 목록에 고른 채로 둔다(창을 닫지 않는다). 내 것 지우기는 되돌릴 수 없어 늘 묻는다(그룹은 안의 것까지).

use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, WindowExt as _,
    button::Button,
    h_flex,
    notification::Notification,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth, FormSubmit};
use md_studio_files::templates::{self as ft, Template};
use md_studio_manage::templates::{self as tm, Kind, Node, NodeKind, OpError, Root};

/// 배포본 뿌리(언어 폴더까지). `templates_ui` 와 같은 자리.
fn shipped_dir(kind: Kind) -> Option<PathBuf> {
    let lang = lumi_i18n::global().locale();
    let name = root_name(kind);
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("data").join(name)));
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources").join(name);
    [exe, Some(dev)].into_iter().flatten().find_map(|root| ft::lang_dir(&root, &lang))
}

fn root_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Document => "templates",
        Kind::Snippet => "snippets",
    }
}

fn files_kind(kind: Kind) -> ft::Kind {
    match kind {
        Kind::Document => ft::Kind::Document,
        Kind::Snippet => ft::Kind::Snippet,
    }
}

/// 내 것 뿌리(설정 폴더 아래).
pub(crate) fn user_dir(kind: Kind, cx: &App) -> Option<PathBuf> {
    lumi_shell::prefs_path(cx).and_then(|p| p.parent().map(|d| d.join(root_name(kind))))
}

/// 숨긴 배포본 열쇠(만들 템플릿을 고르는 목록이 뺀다).
pub(crate) fn hidden(kind: Kind, cx: &App) -> Vec<String> {
    user_dir(kind, cx).map(|d| tm::hidden_keys(&d)).unwrap_or_default()
}

fn roots(kind: Kind, cx: &App) -> Vec<Root> {
    let mut v = Vec::new();
    if let Some(p) = shipped_dir(kind) {
        v.push(Root { kind, shipped: true, path: p });
    }
    if let Some(p) = user_dir(kind, cx) {
        v.push(Root { kind, shipped: false, path: p });
    }
    v
}

fn root_title(r: &Root) -> String {
    match (r.kind, r.shipped) {
        (Kind::Document, true) => t!("mdman.tpl.root_doc_shipped"),
        (Kind::Document, false) => t!("mdman.tpl.root_doc_mine"),
        (Kind::Snippet, true) => t!("mdman.tpl.root_snip_shipped"),
        (Kind::Snippet, false) => t!("mdman.tpl.root_snip_mine"),
    }
}

fn op_error(e: OpError) -> String {
    match e {
        OpError::BadName => t!("mdman.tpl.bad_name"),
        OpError::Exists(p) => t!("mdman.tpl.exists", path = p.display().to_string()),
        OpError::ShippedReadOnly => t!("mdman.tpl.shipped_readonly"),
        OpError::ShippedGroup => t!("mdman.tpl.shipped_group"),
        OpError::Io(m) => m,
    }
}

pub(crate) struct TemplateManager {
    kind: Kind,
    /// 창 제목이 읽는 갈래(제목 함수는 정적이라 따로 나눠 가진다).
    shared_kind: Rc<Cell<Kind>>,
    roots: Vec<Root>,
    nodes: Vec<Node>,
    /// 고르는 목록에 나오는 템플릿(숨긴 배포본 제외) — 경로로 찾는다.
    tpls: HashMap<PathBuf, Template>,
    selected: usize,
    /// 접은 뿌리·그룹(경로).
    collapsed: Vec<PathBuf>,
    list_focus: FocusHandle,
    scroll: ScrollHandle,
    /// 미리보기 칸 스크롤(가로·세로 — 줄을 접지 않는다).
    preview_scroll: ScrollHandle,
    filter: Entity<InputState>,
    submit: FormSubmit,
    _sub: Subscription,
}

/// 창을 연다. `kind` = 어느 갈래로 시작할지(새 문서 = 템플릿, 스니펫 삽입 = 스니펫).
pub(crate) fn open(kind: Kind, window: &mut Window, cx: &mut App) {
    let filter = lumi_shell::search_input_state(t!("templates.filter"), window, cx);
    // 언어를 바꾸면 안내 글도 다시 건다(만들 때 한 번 넣은 글)
    lumi_shell::relocalize::track_placeholder(&filter, "templates.filter", window, cx);
    let shared = Rc::new(Cell::new(kind));
    let view = cx.new(|cx| TemplateManager::new(kind, shared.clone(), filter.clone(), window, cx));
    #[cfg(test)]
    tests_support::LAST.with(|l| *l.borrow_mut() = Some(view.downgrade()));
    let weak = view.downgrade();
    let title_kind = shared.clone();
    let form = dialog_kit::form_dialog("HelpTemplates", move || if title_kind.get() == Kind::Document { t!("templates.title_doc") } else { t!("templates.title_snippet") }.into())
        .width(DialogWidth::Xl)
        .initial_focus(filter.focus_handle(cx))
        // Enter 는 아래 나무·찾기 칸이 직접 처리한다(그룹이면 접기·펴기)
        .enter_submits(false)
        .on_submit(move |window, cx| {
            let pick = weak.update(cx, |v, cx| v.pick(cx)).ok().flatten();
            let Some((k, tpl)) = pick else { return false };
            // 닫은 뒤 탭을 만든다(대화상자가 초점을 되돌려도 새 탭이 이기게)
            window.defer(cx, move |window, cx| crate::templates_ui::apply(files_kind(k), &tpl, window, cx));
            true
        });
    let submit = form.submitter();
    view.update(cx, |v, _| v.submit = submit);
    form.open(window, cx, move |d, _, _| d.child(view.clone()));
}

impl TemplateManager {
    fn new(kind: Kind, shared_kind: Rc<Cell<Kind>>, filter: Entity<InputState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let sub = cx.subscribe_in(&filter, window, |this: &mut Self, _, ev: &InputEvent, window, cx| match ev {
            InputEvent::Change => this.refilter(cx),
            InputEvent::PressEnter { .. } => this.go(window, cx),
            _ => {}
        });
        let mut this = Self {
            kind,
            shared_kind,
            roots: Vec::new(),
            nodes: Vec::new(),
            tpls: HashMap::new(),
            selected: 0,
            collapsed: Vec::new(),
            list_focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            preview_scroll: ScrollHandle::new(),
            filter,
            submit: FormSubmit::default(),
            _sub: sub,
        };
        this.reload_kind(cx);
        this.select_first_file();
        this
    }

    fn query(&self, cx: &App) -> String {
        self.filter.read(cx).value().trim().to_lowercase()
    }

    /// 갈래를 바꾸거나 처음 열 때: 뿌리부터 다시 잡는다.
    fn reload_kind(&mut self, cx: &App) {
        self.roots = roots(self.kind, cx);
        self.selected = 0;
        self.reload(None, cx);
    }

    fn reload(&mut self, select: Option<PathBuf>, cx: &App) {
        let keep = select.or_else(|| self.nodes.get(self.selected).map(|n| n.path.clone()));
        self.nodes = tm::build_tree(&self.roots);
        self.selected = keep.and_then(|p| self.nodes.iter().position(|n| n.path == p)).unwrap_or(0);
        self.tpls = crate::templates_ui::load(files_kind(self.kind), cx).into_iter().map(|t| (t.path.clone(), t)).collect();
    }

    fn select_first_file(&mut self) {
        let vis = self.visible_with("");
        if let Some(i) = vis.into_iter().find(|i| self.nodes[*i].kind == NodeKind::File) {
            self.selected = i;
        }
    }

    fn refilter(&mut self, cx: &mut Context<Self>) {
        let q = self.query(cx);
        let vis = self.visible_with(&q);
        if !vis.contains(&self.selected) {
            if let Some(i) = vis.into_iter().find(|i| self.nodes[*i].kind == NodeKind::File) {
                self.selected = i;
            }
        }
        cx.notify();
    }

    fn set_kind(&mut self, kind: Kind, cx: &mut Context<Self>) {
        if self.kind == kind {
            return;
        }
        self.kind = kind;
        self.shared_kind.set(kind);
        self.collapsed.clear();
        self.reload_kind(cx);
        self.select_first_file();
        cx.notify();
    }

    /// 만들기(삽입)에 쓸 템플릿: 고른 것이 템플릿 파일이고 숨기지 않았을 때.
    fn pick(&self, _cx: &App) -> Option<(Kind, Template)> {
        let n = self.current().filter(|n| n.kind == NodeKind::File)?;
        self.tpls.get(&n.path).cloned().map(|t| (self.kind, t))
    }

    /// [만들기]: 주 동작을 닫는 쪽 처리기로 보낸다(지금 이 창을 갱신하는 중일 수 있어 한 박자 뒤에).
    fn go(&self, window: &mut Window, cx: &mut Context<Self>) {
        let submit = self.submit.clone();
        window.defer(cx, move |window, cx| submit.run(window, cx));
    }

    fn can_create(&self) -> bool {
        self.current().is_some_and(|n| n.kind == NodeKind::File && self.tpls.contains_key(&n.path))
    }

    /// 보이는 줄(접은 마디의 자식은 뺀다). 찾는 말이 있으면 맞는 템플릿 파일만.
    fn visible_with(&self, q: &str) -> Vec<usize> {
        if !q.is_empty() {
            let words: Vec<&str> = q.split_whitespace().collect();
            return self
                .nodes
                .iter()
                .enumerate()
                .filter(|(_, n)| {
                    if n.kind != NodeKind::File {
                        return false;
                    }
                    let dir = n.path.parent().and_then(|d| d.file_name()).map(|d| d.to_string_lossy().to_lowercase()).unwrap_or_default();
                    let sum = self.tpls.get(&n.path).map(|t| format!("{} {}", t.summary, t.keywords).to_lowercase()).unwrap_or_default();
                    let hay = format!("{} {} {}", n.name.to_lowercase(), dir, sum);
                    words.iter().all(|w| hay.contains(w))
                })
                .map(|(i, _)| i)
                .collect();
        }
        let mut out = Vec::new();
        let mut skip_depth: Option<usize> = None;
        for (i, n) in self.nodes.iter().enumerate() {
            if let Some(d) = skip_depth {
                if n.depth > d && n.kind != NodeKind::Root {
                    continue;
                }
                skip_depth = None;
            }
            out.push(i);
            if n.kind != NodeKind::File && self.collapsed.contains(&n.path) {
                skip_depth = Some(n.depth);
            }
        }
        out
    }

    fn current(&self) -> Option<&Node> {
        self.nodes.get(self.selected)
    }

    fn root_of(&self) -> Option<&Root> {
        self.current().and_then(|n| self.roots.get(n.root))
    }

    /// 고른 것이 숨긴 배포본 템플릿인가.
    fn is_hidden(&self, n: &Node) -> bool {
        let Some(r) = self.roots.get(n.root) else { return false };
        if !r.shipped || n.kind != NodeKind::File {
            return false;
        }
        let mine = self.roots.iter().find(|o| o.kind == r.kind && !o.shipped);
        mine.is_some_and(|m| tm::hidden_keys(&m.path).contains(&tm::relative_key(&r.path, &n.path)))
    }

    /// 새로 만들 자리: 배포본이면 같은 갈래의 내 것으로 돌린다. 파일을 골랐으면 그 파일이 든 폴더.
    fn target_dir(&self, folder_only: bool) -> Option<PathBuf> {
        let Some(n) = self.current() else {
            return self.roots.iter().find(|o| !o.shipped).map(|o| o.path.clone());
        };
        let r = self.roots.get(n.root)?;
        if r.shipped {
            return self.roots.iter().find(|o| o.kind == r.kind && !o.shipped).map(|o| o.path.clone());
        }
        Some(match n.kind {
            NodeKind::Root => r.path.clone(),
            NodeKind::Folder if folder_only => r.path.clone(),
            NodeKind::Folder => n.path.clone(),
            NodeKind::File if folder_only => r.path.clone(),
            NodeKind::File => n.path.parent().map(PathBuf::from).unwrap_or_else(|| r.path.clone()),
        })
    }

    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let q = self.query(cx);
        let vis = self.visible_with(&q);
        let now = vis.iter().position(|i| *i == self.selected).unwrap_or(0) as isize;
        let ix = (now + delta).clamp(0, vis.len().saturating_sub(1) as isize) as usize;
        if let Some(i) = vis.get(ix) {
            self.selected = *i;
            self.scroll.scroll_to_item(ix);
        }
        cx.notify();
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        let Some(n) = self.current() else { return };
        if n.kind == NodeKind::File {
            return;
        }
        let p = n.path.clone();
        if let Some(i) = self.collapsed.iter().position(|c| *c == p) {
            self.collapsed.remove(i);
        } else {
            self.collapsed.push(p);
        }
        cx.notify();
    }

    /// 모두 접기·펼치기(오른쪽 단추 메뉴).
    fn collapse_all(&mut self, collapse: bool, cx: &mut Context<Self>) {
        self.collapsed = if collapse { self.nodes.iter().filter(|n| n.kind != NodeKind::File).map(|n| n.path.clone()).collect() } else { Vec::new() };
        if collapse {
            // 접으면 고른 줄이 숨는다 — 그 뿌리로 옮긴다
            if let Some(n) = self.current().cloned() {
                if let Some(i) = self.nodes.iter().position(|m| m.kind == NodeKind::Root && m.root == n.root) {
                    self.selected = i;
                }
            }
        }
        cx.notify();
    }

    fn open_in_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 배포본은 고치지 않는다(「내 것으로 복제」 뒤 고친다)
        let Some(n) = self.current().filter(|n| n.kind == NodeKind::File && !self.root_of().is_some_and(|r| r.shipped)) else { return };
        let p = n.path.clone();
        window.close_dialog(cx);
        if let Some(area) = crate::area::AreaHandle::get(cx) {
            area.update(cx, |a, cx| a.open_paths(vec![p], window, cx));
        }
    }

    /// 내 템플릿 폴더 열기(처음 열 때 만든다 — 쓰지 않는 빈 폴더를 미리 두지 않는다).
    fn open_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dir) = user_dir(self.kind, cx) else { return };
        if let Err(e) = std::fs::create_dir_all(&dir) {
            window.push_notification(Notification::error(t!("explorer.error.io", name = dir.display().to_string(), message = e.to_string())), cx);
            return;
        }
        cx.open_with_system(&dir);
    }

    /// 일을 마친 뒤: 목록을 다시 읽고 그 파일을 고른다(창은 그대로 둔다).
    fn after_op(&mut self, r: Result<PathBuf, OpError>, cx: &mut Context<Self>) -> Result<(), String> {
        match r {
            Ok(p) => {
                self.reload(Some(p), cx);
                cx.notify();
                Ok(())
            }
            Err(e) => Err(op_error(e)),
        }
    }

    fn new_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dir) = self.target_dir(true) else { return };
        let weak = cx.weak_entity();
        crate::name_dialog::open(
            || t!("mdman.tpl.new_group").into(),
            String::new(),
            false,
            Rc::new(move |name, _window, cx| {
                let r = tm::new_group(&dir, &name);
                weak.update(cx, |m, cx| m.after_op(r, cx)).unwrap_or(Ok(()))
            }),
            window,
            cx,
        );
    }

    fn new_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dir) = self.target_dir(false) else { return };
        let weak = cx.weak_entity();
        crate::name_dialog::open(
            || t!("mdman.tpl.new_template").into(),
            String::new(),
            false,
            Rc::new(move |name, _window, cx| {
                let r = tm::new_template(&dir, &name);
                weak.update(cx, |m, cx| m.after_op(r, cx)).unwrap_or(Ok(()))
            }),
            window,
            cx,
        );
    }

    fn copy_to_mine(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(n), Some(r)) = (self.current().cloned(), self.root_of().cloned()) else { return };
        let Some(mine) = self.roots.iter().find(|o| o.kind == r.kind && !o.shipped).cloned() else { return };
        let res = tm::copy_to_mine(&r.path, &mine.path, &n.path);
        if let Err(e) = self.after_op(res, cx) {
            window.push_notification(Notification::error(e), cx);
        }
    }

    fn rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(n) = self.current().cloned() else { return };
        let is_folder = n.kind == NodeKind::Folder;
        let weak = cx.weak_entity();
        crate::name_dialog::open(
            || t!("mdman.tpl.rename").into(),
            n.name.clone(),
            false,
            Rc::new(move |name, _window, cx| {
                let r = tm::rename(&n.path, &name, is_folder);
                weak.update(cx, |m, cx| m.after_op(r, cx)).unwrap_or(Ok(()))
            }),
            window,
            cx,
        );
    }

    /// 줄 문맥 메뉴의 「삭제」 자리 글: 배포본은 지우지 않고 숨기므로 「숨기기」(동작·확인 상자와 같은 말).
    fn delete_label(&self, n: &Node) -> SharedString {
        if self.roots.get(n.root).is_some_and(|r| r.shipped) { t!("mdman.tpl.hide").into() } else { t!("mdman.tpl.delete_short").into() }
    }

    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(n), Some(r)) = (self.current().cloned(), self.root_of().cloned()) else { return };
        let weak = cx.weak_entity();
        if r.shipped {
            // 배포본 = 숨기기(그룹은 숨길 수 없다 — 단추가 꺼져 있다)
            let Some(mine) = self.roots.iter().find(|o| o.kind == r.kind && !o.shipped).cloned() else { return };
            let key = tm::relative_key(&r.path, &n.path);
            let name = n.name.clone();
            lumi_shell::confirm::open_destructive(
                "HelpTemplates",
                window,
                cx,
                move |a, _, _| a.title(t!("mdman.tpl.hide_title")).description(t!("mdman.tpl.hide_confirm", name = name.clone())),
                || t!("mdman.tpl.hide").into(),
                move |window, cx| {
                    let res = tm::set_hidden(&mine.path, &key, true);
                    let _ = weak.update(cx, |m, cx| {
                        match res {
                            Ok(()) => m.reload(None, cx),
                            Err(e) => window.push_notification(Notification::error(e.to_string()), cx),
                        }
                        cx.notify();
                    });
                },
            );
            return;
        }
        let is_folder = n.kind == NodeKind::Folder;
        let key = if is_folder { "mdman.tpl.delete_group_confirm" } else { "mdman.tpl.delete_confirm" };
        let name = n.name.clone();
        lumi_shell::confirm::open_destructive(
            "HelpTemplates",
            window,
            cx,
            move |a, _, _| a.title(t!("mdman.tpl.delete_title")).description(t!(key, name = name.clone())),
            || t!("mdman.delete").into(),
            move |window, cx| {
                let res = tm::delete(&n.path, is_folder);
                let _ = weak.update(cx, |m, cx| {
                    match res {
                        Ok(()) => m.reload(None, cx),
                        Err(e) => window.push_notification(Notification::error(op_error(e)), cx),
                    }
                    cx.notify();
                });
            },
        );
    }

    fn unhide(&mut self, cx: &mut Context<Self>) {
        let (Some(n), Some(r)) = (self.current().cloned(), self.root_of().cloned()) else { return };
        if let Some(mine) = self.roots.iter().find(|o| o.kind == r.kind && !o.shipped) {
            let _ = tm::set_hidden(&mine.path, &tm::relative_key(&r.path, &n.path), false);
        }
        self.reload(None, cx);
        cx.notify();
    }

    fn on_key_down(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let m = &e.keystroke.modifiers;
        if m.control || m.alt || m.platform || m.shift {
            return;
        }
        match e.keystroke.key.as_str() {
            "up" => self.step(-1, cx),
            "down" => self.step(1, cx),
            "left" | "right" => self.toggle(cx),
            "enter" => {
                if self.current().is_some_and(|n| n.kind == NodeKind::File) {
                    self.go(window, cx)
                } else {
                    self.toggle(cx)
                }
            }
            "f2" => {
                if tm::buttons(self.current(), &self.roots).rename {
                    self.rename(window, cx)
                }
            }
            "delete" => {
                if tm::buttons(self.current(), &self.roots).delete {
                    self.delete(window, cx)
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

fn tool(
    id: &'static str,
    icon: Lucide,
    tip: &'static str,
    enabled: bool,
    f: impl Fn(&mut TemplateManager, &mut Window, &mut Context<TemplateManager>) + 'static,
    cx: &mut Context<TemplateManager>,
) -> Button {
    // 도구 줄 아이콘 단추 = 공용 아이콘 칩(매크로 관리 대화상자의 도구 칩과 같은 높이)
    lumi_shell::chrome::icon_chip(id, icon, lumi_theme::layout::IconSize::Medium, cx).debug_selector(move || id.to_string()).disabled(!enabled).tooltip(t!(tip)).on_click(cx.listener(move |m, _, window, cx| f(m, window, cx)))
}

impl Render for TemplateManager {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let row_h = lumi_theme::layout::row_h(cx);
        let small = lumi_theme::small_font_size(cx);
        let list_h = (window.viewport_size().height * 0.5).max(row_h * 10.);
        let mut b = tm::buttons(self.current(), &self.roots);
        b.open &= !self.root_of().is_some_and(|r| r.shipped);
        let hidden_now = self.current().is_some_and(|n| self.is_hidden(n));
        let can_create = self.can_create();
        let query = self.query(cx);
        let filtering = !query.is_empty();
        let weak = cx.weak_entity();

        let kind_chip = |id: &'static str, kind: Kind, label: String, cx: &mut Context<Self>| {
            lumi_shell::chrome::chip(id).label(label).selected(self.kind == kind).build(cx).on_click(cx.listener(move |m, _, _, cx| m.set_kind(kind, cx)))
        };
        let bar = h_flex()
            .gap_1()
            .items_center()
            .child(kind_chip("md-tpl-kind-doc", Kind::Document, t!("mdman.tpl.kind_doc"), cx))
            .child(kind_chip("md-tpl-kind-snip", Kind::Snippet, t!("mdman.tpl.kind_snip"), cx))
            .child(lumi_shell::chrome::toolbar_separator(lumi_shell::chrome::Bar::Subbar, cx))
            .child(tool("mdman-tpl-group", Lucide::FolderPlus, "mdman.tpl.new_group", true, |m, w, cx| m.new_group(w, cx), cx))
            .child(tool("mdman-tpl-new", Lucide::FilePlus, "mdman.tpl.new_template", true, |m, w, cx| m.new_template(w, cx), cx))
            .child(tool("mdman-tpl-copy", Lucide::Copy, "mdman.tpl.copy", b.copy, |m, w, cx| m.copy_to_mine(w, cx), cx))
            .child(lumi_shell::chrome::toolbar_separator(lumi_shell::chrome::Bar::Subbar, cx))
            .child(tool("mdman-tpl-open", Lucide::SquarePen, "mdman.tpl.open", b.open, |m, w, cx| m.open_in_editor(w, cx), cx))
            .child(tool("mdman-tpl-rename", Lucide::Pencil, "mdman.tpl.rename", b.rename, |m, w, cx| m.rename(w, cx), cx))
            .child(tool("mdman-tpl-delete", Lucide::Trash, "mdman.tpl.delete", b.delete && !hidden_now, |m, w, cx| m.delete(w, cx), cx))
            .child(tool("mdman-tpl-unhide", Lucide::Eye, "mdman.tpl.unhide", hidden_now, |m, _, cx| m.unhide(cx), cx))
            .child(lumi_shell::chrome::toolbar_separator(lumi_shell::chrome::Bar::Subbar, cx))
            .child(tool("mdman-tpl-folder", Lucide::FolderOpen, "mdman.tpl.open_folder", true, |m, w, cx| m.open_folder(w, cx), cx));

        let vis = self.visible_with(&query);
        let rows: Vec<AnyElement> = vis
            .iter()
            .enumerate()
            .map(|(row, &i)| {
                let n = &self.nodes[i];
                let on = i == self.selected;
                let collapsed = self.collapsed.contains(&n.path);
                let (icon, label) = match n.kind {
                    NodeKind::Root => (if collapsed { Lucide::ChevronRight } else { Lucide::ChevronDown }, root_title(&self.roots[n.root])),
                    NodeKind::Folder => (if collapsed { Lucide::Folder } else { Lucide::FolderOpen }, n.name.clone()),
                    NodeKind::File => (Lucide::FileText, n.name.clone()),
                };
                let dim = self.is_hidden(n);
                let depth = if filtering { 0 } else { n.depth };
                let summary = if n.kind == NodeKind::File { self.tpls.get(&n.path).map(|t| t.summary.clone()).filter(|s| !s.is_empty()) } else { None };
                // 이 줄의 단추 메뉴: 줄이 가진 규칙으로 켠다(고른 줄과 같은 동작)
                let mut nb = tm::buttons(Some(n), &self.roots);
                nb.open &= !self.roots.get(n.root).is_some_and(|r| r.shipped);
                let creatable = n.kind == NodeKind::File && self.tpls.contains_key(&n.path);
                let (is_file, is_root) = (n.kind == NodeKind::File, n.kind == NodeKind::Root);
                let w = weak.clone();
                let create_label = if self.kind == Kind::Document { t!("mdman.tpl.create") } else { t!("mdman.tpl.insert") };
                let delete_label = self.delete_label(n);
                h_flex()
                    .id(("mdman-tpl-row", row))
                    .w_full()
                    .h(row_h)
                    .pl(px(8.) + row_h * 0.8 * depth as f32)
                    .pr_2()
                    .gap_1()
                    .items_center()
                    .when(on, |d| d.bg(theme.list_active))
                    .when(!on, |d| d.hover(|s| s.bg(theme.list_hover)))
                    .when(dim, |d| d.text_color(theme.muted_foreground))
                    .when(is_root, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .child(lumi_shell::chrome::icon(icon, lumi_theme::layout::IconSize::Small, cx))
                    .child(div().flex_none().max_w_3_4().truncate().child(if dim { format!("{label} ({})", t!("mdman.tpl.hidden_mark")) } else { label }))
                    .child(div().flex_1().min_w_0().truncate().text_size(small).text_color(theme.muted_foreground).child(summary.unwrap_or_default()))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |m, ev: &MouseDownEvent, window, cx| {
                            m.list_focus.focus(window, cx);
                            m.selected = i;
                            cx.notify();
                            if ev.click_count == 2 {
                                if m.nodes[i].kind == NodeKind::File {
                                    m.go(window, cx)
                                } else {
                                    m.toggle(cx)
                                }
                            }
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |m, _, window, cx| {
                            m.list_focus.focus(window, cx);
                            m.selected = i;
                            cx.notify();
                        }),
                    )
                    .context_menu(move |menu, _, _| {
                        let act = |w: &WeakEntity<Self>, f: fn(&mut Self, &mut Window, &mut Context<Self>)| {
                            let w = w.clone();
                            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                                let _ = w.update(cx, |m, cx| {
                                    m.selected = i;
                                    f(m, window, cx)
                                });
                            }
                        };
                        let (a1, a2, a3, a4, a5, a6, a7, a8) = (act(&w, |m, w, cx| m.go(w, cx)), act(&w, Self::open_in_editor), act(&w, Self::new_group), act(&w, Self::new_template), act(&w, Self::copy_to_mine), act(&w, Self::rename), act(&w, Self::delete), act(&w, |m, _, cx| m.unhide(cx)));
                        let (w1, w2) = (w.clone(), w.clone());
                        menu.when(is_file, |m| m.item(PopupMenuItem::new(create_label.clone()).disabled(!creatable).on_click(a1)).separator())
                            .item(PopupMenuItem::new(t!("mdman.tpl.new_group")).on_click(a3))
                            .item(PopupMenuItem::new(t!("mdman.tpl.new_template")).on_click(a4))
                            .item(PopupMenuItem::new(t!("mdman.tpl.copy_short")).disabled(!nb.copy).on_click(a5))
                            .separator()
                            .item(PopupMenuItem::new(t!("mdman.tpl.open_short")).disabled(!nb.open).on_click(a2))
                            .item(PopupMenuItem::new(t!("mdman.tpl.rename_short")).disabled(!nb.rename).on_click(a6))
                            .item(PopupMenuItem::new(delete_label.clone()).disabled(!nb.delete || dim).on_click(a7))
                            .when(dim, |m| m.item(PopupMenuItem::new(t!("mdman.tpl.unhide_short")).on_click(a8)))
                            .separator()
                            .item(PopupMenuItem::new(t!("plugmgr.collapse_all")).on_click(move |_, _, cx| {
                                let _ = w1.update(cx, |m, cx| m.collapse_all(true, cx));
                            }))
                            .item(PopupMenuItem::new(t!("plugmgr.expand_all")).on_click(move |_, _, cx| {
                                let _ = w2.update(cx, |m, cx| m.collapse_all(false, cx));
                            }))
                    })
                    .into_any_element()
            })
            .collect();

        // 오른쪽 미리 보기(원본 `SnippetForm`: 고정폭 — 조각은 표·다이어그램이라 비례 글꼴이면 칸이 어긋나 보인다, 앞 200줄). 머리 주석은 뺀다
        let preview = self.current().filter(|n| n.kind == NodeKind::File).map(|n| tm::preview(&n.path)).unwrap_or_default();
        let preview = ft::parse_meta(&preview).body;
        let create_label = if self.kind == Kind::Document { t!("mdman.tpl.create") } else { t!("mdman.tpl.insert") };
        let empty = rows.is_empty();
        v_flex()
            .gap(dialog_kit::row_gap(cx))
            .child(bar)
            .child(lumi_shell::SearchInput::new("md-tpl-filter", &self.filter))
            .child(
                h_flex()
                    .gap(dialog_kit::row_gap(cx))
                    .items_start()
                    .child(
                        div()
                            .id("mdman-tpl-tree")
                            .track_focus(&self.list_focus)
                            .on_key_down(cx.listener(Self::on_key_down))
                            .w(lumi_theme::ui_font_size(cx) * 22.)
                            .flex_none()
                            .h(list_h)
                            .border_1()
                            .border_color(theme.border)
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .vertical_scrollbar(&self.scroll)
                            .when(empty, |d| d.p_2().text_color(theme.muted_foreground).child(t!("templates.empty")))
                            .children(rows),
                    )
                    .child(
                        div()
                            .id("mdman-tpl-preview")
                            .flex_1()
                            .min_w_0()
                            .h(list_h)
                            .p_2()
                            .border_1()
                            .border_color(theme.border)
                            .overflow_scroll()
                            .track_scroll(&self.preview_scroll)
                            .scrollbar(&self.preview_scroll, gpui_kit::component::scroll::ScrollbarAxis::Both)
                            .font_family(theme.mono_font_family.clone())
                            .whitespace_nowrap()
                            .children(preview.lines().map(|l| div().child(l.to_string())).collect::<Vec<_>>()),
                    ),
            )
            .child(
                dialog_kit::button_row(cx)
                    .ok(self.submit.button("mdman-tpl-create", create_label).debug_selector(|| "mdman-tpl-create".into()).disabled(!can_create))
                    .cancel(dialog_kit::cancel_button("mdman-tpl-cancel")),
            )
    }
}

/// UI 시험이 창 안을 들여다보고 일을 시키는 길(쓰는 창과 같은 메서드를 부른다).
#[cfg(test)]
pub(crate) mod tests_support {
    use super::*;
    use std::cell::RefCell;

    thread_local! {
        pub(super) static LAST: RefCell<Option<WeakEntity<TemplateManager>>> = const { RefCell::new(None) };
    }

    pub(crate) fn view() -> Option<Entity<TemplateManager>> {
        LAST.with(|l| l.borrow().as_ref().and_then(|w| w.upgrade()))
    }

    /// 보이는 줄: (이름, 뿌리 차례, 마디 종류, 고른 줄인가).
    pub(crate) type Row = (String, bool, NodeKind, bool);

    impl TemplateManager {
        pub(crate) fn kind_for_test(&self) -> Kind {
            self.kind
        }
        pub(crate) fn rows_for_test(&self, cx: &App) -> Vec<Row> {
            let q = self.query(cx);
            self.visible_with(&q).into_iter().map(|i| (self.nodes[i].name.clone(), self.roots[self.nodes[i].root].shipped, self.nodes[i].kind, i == self.selected)).collect()
        }
        pub(crate) fn select_for_test(&mut self, name: &str, shipped: bool) -> bool {
            let pos = self.nodes.iter().position(|n| n.name == name && n.kind != NodeKind::Root && self.roots[n.root].shipped == shipped);
            if let Some(p) = pos {
                self.selected = p;
            }
            pos.is_some()
        }
        /// (만들기, 편집, 복제, 이름 바꾸기, 삭제·숨기기, 다시 보이기) 가 켜졌나.
        pub(crate) fn flags_for_test(&self) -> [bool; 6] {
            let mut b = tm::buttons(self.current(), &self.roots);
            b.open &= !self.root_of().is_some_and(|r| r.shipped);
            let hidden = self.current().is_some_and(|n| self.is_hidden(n));
            [self.can_create(), b.open, b.copy, b.rename, b.delete && !hidden, hidden]
        }
        pub(crate) fn new_template_for_test(&mut self, name: &str, cx: &mut Context<Self>) -> Result<(), String> {
            let dir = self.target_dir(false).ok_or("no target")?;
            let r = tm::new_template(&dir, name);
            self.after_op(r, cx)
        }
        pub(crate) fn rename_for_test(&mut self, name: &str, cx: &mut Context<Self>) -> Result<(), String> {
            let n = self.current().cloned().ok_or("none")?;
            let r = tm::rename(&n.path, name, n.kind == NodeKind::Folder);
            self.after_op(r, cx)
        }
        pub(crate) fn copy_for_test(&mut self, window: &mut Window, cx: &mut Context<Self>) {
            self.copy_to_mine(window, cx)
        }
        /// 고른 줄 문맥 메뉴의 「삭제」 자리 글.
        pub(crate) fn delete_label_for_test(&self) -> String {
            self.current().map(|n| self.delete_label(n).to_string()).unwrap_or_default()
        }
        pub(crate) fn delete_for_test(&mut self, window: &mut Window, cx: &mut Context<Self>) {
            self.delete(window, cx)
        }
        /// 확인 상자를 통과한 뒤의 삭제와 같은 처리(확인 상자는 카운트다운이라 시험이 누르기 어렵다).
        pub(crate) fn delete_confirmed_for_test(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
            let n = self.current().cloned().ok_or("none")?;
            tm::delete(&n.path, n.kind == NodeKind::Folder).map_err(op_error)?;
            self.reload(None, cx);
            cx.notify();
            Ok(())
        }
        pub(crate) fn set_kind_for_test(&mut self, kind: Kind, cx: &mut Context<Self>) {
            self.set_kind(kind, cx)
        }
        pub(crate) fn filter_for_test(&self) -> Entity<InputState> {
            self.filter.clone()
        }
    }
}
