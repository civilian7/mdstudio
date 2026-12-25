//! 파일 탐색기 패널 화면(VS Code 탐색기처럼): 도구 줄(새 파일·새 폴더·새로 고침·모두 접기·숨김·폴더 열기) · 거르기 칸 ·
//! 가상 목록(`uniform_list`, 줄 높이 고정). 모델은 `lumi-filetree`, 앱 차이는 [`ExplorerHost`].
//!
//! 키는 공용 목록 명령(`lumi_shell::list_keys`: ↑↓ PgUp/PgDn Home/End ←→ Enter Delete Ctrl+C Ctrl+A Esc)이고 문맥 메뉴에 키캡이 보인다.
//! Ctrl+X·Ctrl+V·Shift+Alt+R·Shift+Alt+C·F2 는 [`crate::actions`]의 명령이다. 폴더는 펼칠 때 한 폴더씩 백그라운드로 읽고, 펼친 폴더만
//! `notify`로 감시한다(비재귀, [`WATCH_LIMIT`]개까지, 알림은 300ms 디바운스 뒤 그 폴더만 다시 읽는다).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{
    ActiveTheme as _, h_flex, input::{Escape, Input, InputEvent, InputState}, menu::ContextMenuExt as _, scroll::ScrollableElement as _, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_filetree::{DIR_LIMIT, DirState, FilesModel, Row, RowKind, read_dir_limited};
use lumi_i18n::t;
use lumi_shell::chrome::{self, Bar, EmptyState};
use lumi_shell::list_keys as lk;
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout::{self, IconSize};

use crate::actions as act;
use crate::host::{Decoration, ExplorerHost, PathBarState, Section, Target};
use lumi_filetree::ops;

/// 감시하는 폴더 수 한도(넘으면 그 폴더는 새로 고침으로).
pub const WATCH_LIMIT: usize = 256;

// ── 구역 모드의 가짜 줄(머리 줄): `RowKind::Loading` + 파일 시스템에 없는 경로로 나타낸다 ──
// 빈 작업 영역은 따로 줄을 두지 않는다 — 머리 줄 오른쪽 [+]가 폴더 열기다(2026-11-20 사용자 지시, [폴더 열기] 칩 없앰).
const HEAD_WORKSPACE: &str = "\u{1}lumi-explorer/section/workspace";
const HEAD_COMPUTER: &str = "\u{1}lumi-explorer/section/computer";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pseudo {
    Head(Section),
}

fn pseudo_of(p: &Path) -> Option<Pseudo> {
    let s = p.as_os_str();
    if s == HEAD_WORKSPACE {
        Some(Pseudo::Head(Section::Workspace))
    } else if s == HEAD_COMPUTER {
        Some(Pseudo::Head(Section::Computer))
    } else {
        None
    }
}

fn head_path(s: Section) -> PathBuf {
    PathBuf::from(match s {
        Section::Workspace => HEAD_WORKSPACE,
        Section::Computer => HEAD_COMPUTER,
    })
}

/// 줄이 구역 머리 줄이면 그 구역.
fn head_of(r: &Row) -> Option<Section> {
    match (r.kind == RowKind::Loading).then(|| pseudo_of(&r.path)).flatten() {
        Some(Pseudo::Head(s)) => Some(s),
        _ => None,
    }
}

/// 키·누르기로 고를 수 있는 줄(항목 또는 구역 머리 줄).
fn navigable(r: &Row) -> bool {
    r.selectable() || head_of(r).is_some()
}

fn same(a: &Path, b: &Path) -> bool {
    if cfg!(windows) { a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()) } else { a == b }
}
/// 감시 알림을 모아 다시 읽는 간격.
const DEBOUNCE: Duration = Duration::from_millis(300);

/// 패널 손잡이(명령이 대상을 찾는다).
pub struct FileExplorerHandle(pub WeakEntity<FileExplorer>);

impl Global for FileExplorerHandle {}

/// 끌어서 옮길 항목들. 앱이 문서 영역에 놓은 것을 받아 열 수 있게 공개한다(`DraggedFiles::items`).
#[derive(Clone)]
pub struct DraggedFiles {
    items: Vec<PathBuf>,
}

impl DraggedFiles {
    /// 끌고 온 파일·폴더 경로.
    pub fn items(&self) -> &[PathBuf] {
        &self.items
    }
}

struct DragPreview(String);

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().px_2().py_0p5().text_ui().bg(cx.theme().popover).border_1().border_color(cx.theme().border).child(self.0.clone())
    }
}

/// 트리 안에서 하는 이름 입력.
enum EditKind {
    /// 이 항목의 이름 바꾸기.
    Rename(PathBuf),
    /// 이 폴더 안에 새 파일.
    NewFile(PathBuf),
    /// 이 폴더 안에 새 폴더.
    NewFolder(PathBuf),
}

struct Edit {
    kind: EditKind,
    input: Entity<InputState>,
    /// 마지막 확정 시도가 실패한 까닭(입력란 아래에 보인다).
    error: Option<String>,
    /// 오류가 난 때의 입력(같은 글로 Change 가 다시 오면 오류를 지우지 않는다).
    error_for: String,
    /// 입력란이 포커스를 한 번이라도 받았는가.
    focused: bool,
    _subs: Vec<Subscription>,
}

pub struct FileExplorer {
    host: Rc<dyn ExplorerHost>,
    pub(crate) model: FilesModel,
    rows: Vec<Row>,
    /// 고른 항목(고른 차례). 활성 줄 = `active`.
    selected: Vec<PathBuf>,
    active: Option<PathBuf>,
    anchor: Option<PathBuf>,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
    filter: Entity<InputState>,
    filter_task: Option<Task<()>>,
    ahead: lk::TypeAhead,
    watcher: Option<notify::RecommendedWatcher>,
    watched: HashSet<PathBuf>,
    events: futures::channel::mpsc::UnboundedSender<PathBuf>,
    _watch_task: Task<()>,
    lang: lumi_i18n::LanguageWatch,
    /// 복사·잘라낸 항목(두 번째 값이 참이면 잘라내기).
    pub(crate) clip: Option<(Vec<PathBuf>, bool)>,
    /// 마지막으로 설정에 남긴 펼침.
    saved_expanded: Vec<PathBuf>,
    /// 머리 줄 접기/펼치기 토글이 마지막으로 접은 폴더(다음에 펼칠 때 되살린다).
    collapsed_before: Vec<PathBuf>,
    /// 아직 안 읽은 폴더 아래라 못 찾은 경우, 읽고 나서 스크롤할 항목.
    pending_reveal: Option<PathBuf>,
    /// 마지막으로 따라간 지금 문서.
    revealed_doc: Option<PathBuf>,
    /// 이름 입력 중(없으면 `None`).
    edit: Option<Edit>,
    /// 새 항목 입력 줄이 `rows` 안 어디에 끼어 있는가.
    edit_row: Option<usize>,
    /// 구역 모드(호스트 `sections`): 작업 영역(고정한 폴더) + 내 컴퓨터(드라이브). 끄면 모델 루트를 그대로 나열한다.
    sections: bool,
    /// 작업 영역 폴더(고정한 차례). 구역 모드에서만 쓴다(드라이브와 함께 모델 루트가 된다).
    pinned: Vec<PathBuf>,
    /// 내 컴퓨터 구역의 루트(드라이브). 처음엔 접혀 있고 펼칠 때 읽는다.
    drives: Vec<PathBuf>,
    /// 구역 펼침: (작업 영역, 내 컴퓨터).
    open_sections: (bool, bool),
    _subs: Vec<Subscription>,
}

/// 들여쓰기 한 단계의 폭(px). 예전에는 아이콘 + 틈 + 2(약 20px)라 깊은 폴더에서 왼쪽이 크게 비었다(8단계 = 160px —
/// 2026-11-11 사용자 지적). VS Code 기본은 8px.
const INDENT_UNIT: f32 = 12.0;

impl FileExplorer {
    /// `expanded`는 지난번에 펼친 폴더(루트 아래·있는 폴더만 되살린다). 루트는 처음부터 펼친다.
    pub fn new(
        host: Rc<dyn ExplorerHost>,
        roots: Vec<PathBuf>,
        expanded: Vec<PathBuf>,
        show_hidden: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter = lumi_shell::search_input_state(t!("fx-filter"), window, cx);
        // 언어를 바꾸면(`lumi_shell::set_language` → relocalize) 필터 안내 글과 지역화한 줄 이름(구역 머리 「작업 영역」·「내 컴퓨터」,
        // 바탕 화면 루트)을 다시 건다 — 줄 이름은 줄을 만들 때 한 번 번역해 두기 때문이다
        let me = cx.weak_entity();
        let alive = me.clone();
        let filter_weak = filter.downgrade();
        lumi_shell::relocalize::on_language_change(
            window,
            cx,
            move |_| alive.upgrade().is_some(),
            move |window, cx| {
                if let Some(f) = filter_weak.upgrade() {
                    let ph = t!("fx-filter");
                    f.update(cx, |s, cx| s.set_placeholder(ph, window, cx));
                }
                let _ = me.update(cx, |this, cx| {
                    this.relabel_rows();
                    cx.notify();
                });
            },
        );
        let sub = cx.subscribe(&filter, |this, input, ev: &InputEvent, cx| {
            // 포커스를 얻으면 필터가 줄 전체로 넓어지고(단추는 숨김) 잃으면 되돌아온다
            if matches!(ev, InputEvent::Focus | InputEvent::Blur) {
                cx.notify();
            }
            if matches!(ev, InputEvent::Change) {
                let text = input.read(cx).value().to_string();
                this.filter_task = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_millis(150)).await;
                    let _ = this.update(cx, |this, cx| {
                        this.model.set_filter(&text);
                        this.rebuild(cx);
                    });
                }));
            }
        });
        let (events, mut rx) = futures::channel::mpsc::unbounded::<PathBuf>();
        let watch_task = cx.spawn(async move |this, cx| {
            use futures::StreamExt as _;
            while let Some(first) = rx.next().await {
                cx.background_executor().timer(DEBOUNCE).await;
                let mut dirs = HashSet::from([first]);
                while let Ok(d) = rx.try_recv() {
                    dirs.insert(d);
                }
                if this.update(cx, |this, cx| this.reload_dirs(dirs.into_iter().collect(), cx)).is_err() {
                    break;
                }
            }
        });
        let mut model = FilesModel::new(roots.clone(), show_hidden);
        for r in &roots {
            let _ = model.expand(r, false);
        }
        // 구역 모드: 작업 영역 폴더 뒤에 드라이브를 (접힌) 루트로 더한다
        let sections = host.sections();
        let pinned = if sections { model.roots().to_vec() } else { Vec::new() };
        let drives = if sections { host.computer_roots() } else { Vec::new() };
        for d in &drives {
            if model.add_root(d.clone()) {
                model.collapse(d);
            }
        }
        let open_sections = if sections { host.initial_sections(cx) } else { (true, true) };
        for e in expanded {
            if e.is_dir() && model.root_of(&e).is_some() {
                let _ = model.expand(&e, false);
            }
        }
        let mut this = Self {
            host,
            model,
            rows: Vec::new(),
            selected: Vec::new(),
            active: None,
            anchor: None,
            scroll: UniformListScrollHandle::default(),
            focus: cx.focus_handle(),
            filter,
            filter_task: None,
            ahead: lk::TypeAhead::default(),
            watcher: None,
            watched: HashSet::new(),
            events,
            _watch_task: watch_task,
            lang: lumi_i18n::LanguageWatch::new(),
            clip: None,
            saved_expanded: Vec::new(),
            collapsed_before: Vec::new(),
            pending_reveal: None,
            revealed_doc: None,
            edit: None,
            edit_row: None,
            sections,
            pinned,
            drives,
            open_sections,
            _subs: vec![sub],
        };
        this.saved_expanded = this.expanded_non_root();
        cx.set_global(FileExplorerHandle(cx.entity().downgrade()));
        this.rebuild(cx);
        this
    }

    pub fn host(&self) -> Rc<dyn ExplorerHost> {
        self.host.clone()
    }

    /// 앱이 건 구독(전역 관찰 등)을 패널 수명에 묶는다 — 패널이 사라지면 함께 풀린다(`detach()`로 쌓이지 않게).
    pub fn keep_subscription(&mut self, sub: Subscription) {
        self._subs.push(sub);
    }

    // ── 대상 ──

    fn row_of(&self, path: &Path) -> Option<&Row> {
        self.rows.iter().find(|r| r.selectable() && r.path == path)
    }

    fn ix_of(&self, path: &Path) -> Option<usize> {
        self.rows.iter().position(|r| navigable(r) && r.path == path)
    }

    /// 지금 고른 줄이 구역 머리 줄이면 그 구역.
    pub fn active_section(&self) -> Option<Section> {
        match self.active.as_deref().and_then(pseudo_of) {
            Some(Pseudo::Head(s)) => Some(s),
            _ => None,
        }
    }

    /// 줄이 구역 머리 줄이면 그 구역(시험).
    pub fn section_of_row(row: &Row) -> Option<Section> {
        head_of(row)
    }

    /// 구역 모드인가.
    pub fn has_sections(&self) -> bool {
        self.sections
    }

    /// 내 컴퓨터 구역의 루트(드라이브).
    pub fn drives(&self) -> &[PathBuf] {
        &self.drives
    }

    /// 작업 영역 폴더(구역 모드) 또는 루트(그 밖)인가.
    pub fn is_pinned(&self, path: &Path) -> bool {
        if self.sections { self.pinned.iter().any(|r| same(r, path)) } else { self.model.is_root(path) }
    }

    pub fn section_open(&self, s: Section) -> bool {
        match s {
            Section::Workspace => self.open_sections.0,
            Section::Computer => self.open_sections.1,
        }
    }

    /// 구역을 펼치거나 접는다(설정에 남긴다).
    pub fn set_section_open(&mut self, s: Section, open: bool, cx: &mut Context<Self>) {
        if self.section_open(s) != open {
            match s {
                Section::Workspace => self.open_sections.0 = open,
                Section::Computer => self.open_sections.1 = open,
            }
            let (w, c) = self.open_sections;
            self.host.save_sections(w, c, cx);
        }
        self.rebuild(cx);
    }

    pub fn toggle_section(&mut self, s: Section, cx: &mut Context<Self>) {
        let open = !self.section_open(s);
        self.set_section_open(s, open, cx);
    }

    /// 구역을 펼치고 머리 줄을 골라 보인다(「내 컴퓨터」로 가기).
    pub fn show_section(&mut self, s: Section, cx: &mut Context<Self>) {
        if !self.sections {
            return;
        }
        let head = head_path(s);
        self.active = Some(head.clone());
        self.anchor = self.active.clone();
        self.selected = vec![head.clone()];
        self.pending_reveal = Some(head);
        self.set_section_open(s, true, cx);
    }

    /// 폴더를 펼친다(이미 펼쳐져 있으면 그대로).
    pub fn expand_dir(&mut self, path: &Path, cx: &mut Context<Self>) {
        if !self.model.is_expanded(path) && path.is_dir() {
            let _ = self.model.expand(path, false);
            self.rebuild(cx);
        }
    }

    /// 드라이브 목록을 다시 본다(USB 를 꽂거나 뺐을 때). 작업 영역 폴더는 그대로.
    pub fn refresh_drives(&mut self, cx: &mut Context<Self>) {
        if !self.sections {
            return;
        }
        let now = self.host.computer_roots();
        for gone in self.drives.iter().filter(|d| !now.iter().any(|n| same(n, d))).cloned().collect::<Vec<_>>() {
            if !self.is_pinned(&gone) {
                self.model.remove_root(&gone);
            }
        }
        for d in &now {
            if self.model.add_root(d.clone()) {
                self.model.collapse(d);
            }
        }
        self.drives = now;
        self.refresh(None, cx);
    }

    /// 작업 영역 폴더를 위·아래로 옮길 수 있는가.
    pub fn can_move_root(&self, path: &Path, up: bool) -> bool {
        if !self.sections {
            return false;
        }
        match self.pinned.iter().position(|r| same(r, path)) {
            Some(i) => if up { i > 0 } else { i + 1 < self.pinned.len() },
            None => false,
        }
    }

    /// 작업 영역 폴더 차례를 한 칸 옮긴다.
    pub fn move_root(&mut self, path: &Path, up: bool, cx: &mut Context<Self>) {
        if !self.can_move_root(path, up) {
            return;
        }
        let Some(i) = self.pinned.iter().position(|r| same(r, path)) else { return };
        let j = if up { i - 1 } else { i + 1 };
        self.pinned.swap(i, j);
        self.save_roots(cx);
        self.rebuild(cx);
    }

    fn save_roots(&self, cx: &mut Context<Self>) {
        let roots = self.roots();
        self.host.save_roots(&roots, cx);
    }

    /// 호스트가 문서로 다루는 폴더(`is_document_dir`)는 파일 줄로 바꾸고 그 아래 줄은 뺀다(루트는 그대로).
    fn document_dirs_as_files(&self, rows: Vec<Row>) -> Vec<Row> {
        let mut out = Vec::with_capacity(rows.len());
        let mut skip_below: Option<usize> = None;
        for mut r in rows {
            if let Some(d) = skip_below {
                if r.depth > d {
                    continue;
                }
                skip_below = None;
            }
            if r.dir && !r.root && r.kind == RowKind::Entry && self.host.is_document_dir(&r.path) {
                r.dir = false;
                r.expanded = false;
                skip_below = Some(r.depth);
            }
            out.push(r);
        }
        out
    }

    /// 지역화한 줄 이름(구역 머리 줄·바탕 화면 루트)을 지금 언어로 다시 붙인다 — 줄은 만들 때 이름을 번역해 두므로 언어를 바꾸면
    /// 다시 만든다(폴더를 다시 읽지 않는다).
    pub fn relabel_rows(&mut self) {
        self.rows = self.build_rows();
        self.insert_edit_row();
    }

    /// 구역 모드의 보이는 줄: 작업 영역 머리 줄 · 고정한 폴더(차례대로) · 내 컴퓨터 머리 줄 · 드라이브.
    fn build_rows(&self) -> Vec<Row> {
        let all = self.document_dirs_as_files(self.model.rows());
        if !self.sections {
            return all;
        }
        let filtering = !self.model.filter().is_empty();
        // 루트마다 묶는다(모델 줄은 루트 줄 다음에 그 아래 줄들이 온다)
        let mut groups: Vec<(PathBuf, Vec<Row>)> = Vec::new();
        for r in all {
            if r.depth == 0 && r.root && r.kind == RowKind::Entry {
                groups.push((r.path.clone(), vec![r]));
            } else if let Some(g) = groups.last_mut() {
                g.1.push(r);
            }
        }
        let mut take = |p: &Path| groups.iter().position(|g| same(&g.0, p)).map(|i| groups.remove(i).1);
        let ws: Vec<Row> = self.pinned.iter().filter_map(|p| take(p)).flatten().collect();
        let desktop = crate::desktop_dir();
        let mut pc: Vec<Row> = self.drives.iter().filter(|d| !self.is_pinned(d)).filter_map(|d| take(d)).flatten().collect();
        if let Some(dd) = &desktop {
            // 바탕 화면 루트 줄은 실제 폴더 이름(Desktop) 대신 지역화한 이름으로 보인다
            if let Some(r) = pc.iter_mut().find(|r| r.depth == 0 && r.root && same(&r.path, dd)) {
                r.name = t!("fx-desktop").to_string();
            }
        }
        let mut out = Vec::new();
        if filtering && ws.is_empty() && pc.is_empty() {
            return out;
        }
        let pseudo = |path: PathBuf, name: String, dir: bool, expanded: bool| Row {
            path,
            name,
            depth: 0,
            dir,
            link: false,
            hidden: false,
            expanded,
            root: false,
            kind: RowKind::Loading,
        };
        if !filtering || !ws.is_empty() {
            let open = self.open_sections.0 || filtering;
            out.push(pseudo(head_path(Section::Workspace), t!("fx-section-workspace"), true, open));
            if open {
                out.extend(ws);
            }
        }
        if !self.drives.is_empty() && (!filtering || !pc.is_empty()) {
            let open = self.open_sections.1 || filtering;
            let name = if cfg!(windows) { t!("fx-section-computer") } else { t!("fx-section-computer_other") };
            out.push(pseudo(head_path(Section::Computer), name, true, open));
            if open {
                out.extend(pc);
            }
        }
        out
    }

    /// 활성 줄 요약.
    pub fn target(&self) -> Option<Target> {
        let p = self.active.as_ref()?;
        let r = self.row_of(p)?;
        Some(Target { path: r.path.clone(), dir: r.dir, root: r.root })
    }

    /// 고른 항목들(루트 제외 여부는 부르는 쪽이 정한다).
    pub fn selected_targets(&self) -> Vec<Target> {
        let mut v: Vec<Target> = self
            .selected
            .iter()
            .filter_map(|p| self.row_of(p))
            .map(|r| Target { path: r.path.clone(), dir: r.dir, root: r.root })
            .collect();
        if v.is_empty()
            && let Some(t) = self.target()
        {
            v.push(t);
        }
        v
    }

    /// 새 항목·붙여넣기를 넣을 폴더: 고른 폴더, 파일이면 그 폴더, 없으면 첫 루트.
    pub fn target_dir(&self) -> Option<PathBuf> {
        if self.active_section() == Some(Section::Computer) {
            return None;
        }
        match self.target() {
            Some(t) if t.dir => Some(t.path),
            Some(t) => t.path.parent().map(Path::to_path_buf),
            None => self.roots().first().cloned(),
        }
    }

    /// 루트 목록(구역 모드면 작업 영역 폴더만 — 드라이브는 빠진다).
    pub fn roots(&self) -> Vec<PathBuf> {
        if self.sections { self.pinned.clone() } else { self.model.roots().to_vec() }
    }

    /// `path`가 속한 루트.
    pub fn root_for(&self, path: &Path) -> Option<PathBuf> {
        self.model.root_of(path).cloned()
    }

    pub fn show_hidden(&self) -> bool {
        self.model.show_hidden()
    }

    /// 복사·잘라낸 항목이 있는가(붙여넣기 가능).
    pub fn has_clip(&self) -> bool {
        self.clip.as_ref().is_some_and(|(v, _)| !v.is_empty())
    }

    pub fn clip(&self) -> Option<(Vec<PathBuf>, bool)> {
        self.clip.clone()
    }

    pub fn scroll_offset_for_test(&self) -> f32 {
        self.scroll.0.borrow().base_handle.offset().y.as_f32()
    }

    pub fn rows_for_test(&self) -> &[Row] {
        &self.rows
    }

    /// 필터 칸 안내 글(시험).
    pub fn filter_placeholder_for_test(&self, cx: &App) -> String {
        self.filter.read(cx).presentation().placeholder().to_string()
    }

    pub fn watched_for_test(&self) -> usize {
        self.watched.len()
    }

    /// 필터 입력칸의 글과 초점 여부(시험).
    pub fn filter_input_for_test(&self, window: &Window, cx: &App) -> (String, bool) {
        (self.filter.read(cx).value().to_string(), self.filter.read(cx).focus_handle(cx).is_focused(window))
    }

    /// 지금 필터 글(시험).
    pub fn filter_for_test(&self) -> String {
        self.model.filter().to_string()
    }

    pub fn set_filter_for_test(&mut self, text: &str, cx: &mut Context<Self>) {
        self.model.set_filter(text);
        self.rebuild(cx);
    }

    /// 고른 항목들을 직접 정한다(시험·앱 명령).
    pub fn select_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.active = paths.last().cloned();
        self.anchor = self.active.clone();
        self.selected = paths;
        cx.notify();
    }

    pub fn selected_paths(&self) -> &[PathBuf] {
        &self.selected
    }

    pub fn is_expanded(&self, path: &Path) -> bool {
        self.model.is_expanded(path)
    }

    /// 안 보이는 항목 `path`를 드러낸다: 부모 폴더를 펼치고 읽은 뒤 고르고 스크롤한다.
    pub fn reveal(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Some(root) = self.model.root_of(path).cloned() else { return };
        // 구역 모드: 그 루트가 든 구역을 펼친다
        if self.sections {
            let s = if self.is_pinned(&root) { Section::Workspace } else { Section::Computer };
            if !self.section_open(s) {
                match s {
                    Section::Workspace => self.open_sections.0 = true,
                    Section::Computer => self.open_sections.1 = true,
                }
                let (w, c) = self.open_sections;
                self.host.save_sections(w, c, cx);
            }
        }
        let mut chain: Vec<PathBuf> = path.ancestors().skip(1).take_while(|a| a.starts_with(&root)).map(Path::to_path_buf).collect();
        chain.reverse();
        for d in chain {
            if !self.model.is_expanded(&d) {
                let _ = self.model.expand(&d, false);
            }
        }
        self.active = Some(path.to_path_buf());
        self.selected = vec![path.to_path_buf()];
        self.anchor = self.active.clone();
        self.pending_reveal = Some(path.to_path_buf());
        self.rebuild(cx);
    }

    /// 지금 문서가 바뀌었다(VS Code 의 자동 찾기): 이 탐색기의 폴더 안이면 펼쳐서 고르고 스크롤한다. 같은 문서면 아무 일도 없다.
    pub fn reveal_document(&mut self, path: Option<PathBuf>, cx: &mut Context<Self>) {
        if path == self.revealed_doc {
            return;
        }
        self.revealed_doc = path.clone();
        if let Some(p) = path {
            // 구역 모드는 작업 영역 폴더 안 문서만 따라간다(VS Code) — 드라이브 트리를 저절로 펼치지 않는다
            if self.sections && !self.model.root_of(&p).is_some_and(|r| self.is_pinned(r)) {
                return;
            }
            self.reveal(&p, cx);
        }
    }

    // ── 모델 고치기 ──

    pub fn add_root(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.sections {
            // 작업 영역에 고정한다(드라이브와 같은 폴더여도 고정 — 모델 루트는 하나)
            if !self.is_pinned(&path) {
                self.model.add_root(path.clone());
                self.pinned.push(path.clone());
                self.save_roots(cx);
            }
            let _ = self.model.expand(&path, false);
            if !self.open_sections.0 {
                self.open_sections.0 = true;
                let (w, c) = self.open_sections;
                self.host.save_sections(w, c, cx);
            }
            self.active = Some(path.clone());
            self.anchor = self.active.clone();
            self.selected = vec![path.clone()];
            self.pending_reveal = Some(path);
            self.rebuild(cx);
            return;
        }
        if self.model.add_root(path.clone()) {
            let _ = self.model.expand(&path, false);
            self.save_roots(cx);
            self.active = Some(path.clone());
            self.selected = vec![path];
            self.rebuild(cx);
        }
    }

    /// 루트를 목록에서 뺀다(디스크는 그대로). 구역 모드면 작업 영역에서만 빼고, 드라이브는 빼지 않는다.
    pub fn remove_root(&mut self, path: &Path, cx: &mut Context<Self>) {
        if self.sections {
            let Some(i) = self.pinned.iter().position(|r| same(r, path)) else { return };
            let p = self.pinned.remove(i);
            if self.drives.iter().any(|d| same(d, &p)) {
                // 드라이브를 고정했던 것: 내 컴퓨터 구역에 접힌 채 남는다
                self.model.collapse(&p);
            } else {
                self.model.remove_root(&p);
            }
            self.save_roots(cx);
            self.rebuild(cx);
            return;
        }
        if self.model.remove_root(path) {
            self.save_roots(cx);
            self.selected.retain(|p| !p.starts_with(path));
            if self.active.as_ref().is_some_and(|a| a.starts_with(path)) {
                self.active = None;
            }
            self.rebuild(cx);
        }
    }

    /// 루트 하나를 다른 폴더로 바꾼다(자리 유지). 없는 루트면 더한다.
    pub fn replace_root(&mut self, old: Option<&Path>, new: PathBuf, cx: &mut Context<Self>) {
        let mut roots = self.roots();
        match old.and_then(|o| roots.iter().position(|r| r == o)) {
            Some(i) => {
                roots[i] = new;
            }
            None => roots.push(new),
        }
        roots.dedup();
        self.set_roots(roots, &[], cx);
    }

    /// 루트 목록을 통째로 바꾼다(펼침은 `expanded` 중 새 루트 아래 것만 되살린다).
    pub fn set_roots(&mut self, roots: Vec<PathBuf>, expanded: &[PathBuf], cx: &mut Context<Self>) {
        if self.sections {
            // 작업 영역 폴더만 바꾼다(드라이브·드라이브 아래 펼침은 그대로)
            let mut new: Vec<PathBuf> = Vec::new();
            for r in roots.into_iter().filter(|r| r.is_dir()) {
                if !new.iter().any(|n| same(n, &r)) {
                    new.push(r);
                }
            }
            for old in std::mem::take(&mut self.pinned) {
                if new.iter().any(|n| same(n, &old)) {
                    continue;
                }
                if self.drives.iter().any(|d| same(d, &old)) {
                    self.model.collapse(&old);
                } else {
                    self.model.remove_root(&old);
                }
            }
            for n in &new {
                self.model.add_root(n.clone());
                let _ = self.model.expand(n, false);
            }
            for e in expanded {
                if e.is_dir() && self.model.root_of(e).is_some() {
                    let _ = self.model.expand(e, false);
                }
            }
            self.pinned = new;
            self.selected.clear();
            self.active = None;
            self.save_roots(cx);
            self.rebuild(cx);
            return;
        }
        let hidden = self.model.show_hidden();
        let roots: Vec<PathBuf> = roots.into_iter().filter(|r| r.is_dir()).collect();
        let mut model = FilesModel::new(roots.clone(), hidden);
        for r in &roots {
            let _ = model.expand(r, false);
        }
        for e in expanded {
            if e.is_dir() && model.root_of(e).is_some() {
                let _ = model.expand(e, false);
            }
        }
        self.model = model;
        self.selected.clear();
        self.active = None;
        self.save_roots(cx);
        self.rebuild(cx);
    }

    /// 펼친 폴더(루트 제외 — 구역 모드면 작업 영역 폴더만 빼고 펼친 드라이브는 넣는다).
    pub fn expanded_non_root(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = self.model.expanded_dirs().filter(|p| !self.is_pinned(p)).cloned().collect();
        v.sort();
        v
    }

    pub fn toggle_hidden(&mut self, cx: &mut Context<Self>) {
        let on = !self.model.show_hidden();
        self.model.set_show_hidden(on);
        self.host.save_show_hidden(on, cx);
        self.rebuild(cx);
    }

    /// 다시 읽기: `dir`이 있으면 그 폴더만, 없으면 모두.
    pub fn refresh(&mut self, dir: Option<&Path>, cx: &mut Context<Self>) {
        match dir {
            Some(d) => self.model.invalidate(d),
            None => self.model.invalidate_all(),
        }
        self.rebuild(cx);
    }

    /// 접기/펼치기 토글: 펼친 폴더가 있으면 모두 접고, 없으면 펼친다([`Self::expand_folders`]).
    pub fn toggle_collapse(&mut self, cx: &mut Context<Self>) {
        if self.expanded_non_root().is_empty() { self.expand_folders(cx) } else { self.collapse_all(cx) }
    }

    /// 문맥 메뉴 「폴더 펼치기」: 방금 「모두 접기」로 접은 폴더를 되살린다. 기억이 없으면 루트 바로 아래 폴더를 펼친다
    /// (깊은 폴더를 통째로 펼치지 않는다 — 큰 폴더에서 멎지 않게).
    pub fn expand_folders(&mut self, cx: &mut Context<Self>) {
        let mut targets = std::mem::take(&mut self.collapsed_before);
        if targets.is_empty() {
            targets = self.rows.iter().filter(|r| r.selectable() && r.dir && !r.root && r.depth <= 1).map(|r| r.path.clone()).collect();
        }
        for d in targets {
            if !self.model.is_expanded(&d) {
                let _ = self.model.expand(&d, false);
            }
        }
        self.rebuild(cx);
    }

    /// 목록을 스크롤할 수 있는 범위(가로·세로). 가로가 0 보다 크면 보이는 폭보다 긴 줄이 있다.
    pub fn max_scroll(&self) -> Point<Pixels> {
        self.scroll.0.borrow().base_handle.max_offset()
    }

    /// 펼친 폴더가 하나라도 있는가(접기/펼치기 단추 모양을 정한다).
    pub fn any_expanded(&self) -> bool {
        self.model.expanded_dirs().any(|p| !self.is_pinned(p))
    }

    /// 펼친 폴더를 모두 접는다(루트는 펼친 채). 접은 목록을 기억해 「폴더 펼치기」가 되살린다.
    pub fn collapse_all(&mut self, cx: &mut Context<Self>) {
        let open = self.expanded_non_root();
        if !open.is_empty() {
            self.collapsed_before = open.clone();
        }
        for d in open {
            self.model.collapse(&d);
        }
        self.rebuild(cx);
    }

    fn reload_dirs(&mut self, dirs: Vec<PathBuf>, cx: &mut Context<Self>) {
        for d in dirs {
            if self.model.is_expanded(&d) {
                self.model.invalidate(&d);
            }
        }
        self.rebuild(cx);
    }

    /// 줄을 다시 만들고, 읽어야 하는 폴더를 읽기 시작하고, 감시를 맞춘다.
    pub fn rebuild(&mut self, cx: &mut Context<Self>) {
        for dir in self.model.pending_loads() {
            self.load_dir(dir, cx);
        }
        self.rows = self.build_rows();
        self.insert_edit_row();
        // 사라진 항목은 선택에서 뺀다
        // (찾는 중인 항목은 아직 안 읽은 폴더 아래일 수 있어 남겨 둔다)
        let present: HashSet<&Path> = self.rows.iter().filter(|r| navigable(r)).map(|r| r.path.as_path()).collect();
        let pending = self.pending_reveal.clone();
        self.selected.retain(|p| present.contains(p.as_path()) || pending.as_deref() == Some(p.as_path()));
        if self.active.as_ref().is_some_and(|a| !present.contains(a.as_path()) && pending.as_deref() != Some(a.as_path())) {
            self.active = self.selected.last().cloned();
        }
        if let Some(target) = self.pending_reveal.clone()
            && let Some(ix) = self.ix_of(&target)
        {
            self.pending_reveal = None;
            self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
        }
        self.sync_watches();
        let now = self.expanded_non_root();
        if now != self.saved_expanded {
            self.saved_expanded = now.clone();
            self.host.save_expanded(&now, cx);
        }
        let roots = self.roots();
        self.host.clone().rebuilt(&roots, cx);
        cx.notify();
    }

    fn load_dir(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        self.model.mark_loading(&dir);
        let target = dir.clone();
        cx.spawn(async move |this, cx| {
            let d = target.clone();
            let result = cx.background_spawn(async move { read_dir_limited(&d, DIR_LIMIT) }).await;
            let _ = this.update(cx, |this, cx| {
                // 그 사이 접히거나 루트가 빠졌으면 결과를 쓰지 않는다
                if !this.model.accepts(&target) {
                    return;
                }
                let state = match result {
                    Ok((entries, more)) => DirState::Loaded { entries, more },
                    Err(e) => DirState::Failed(e),
                };
                this.model.set_dir(&target, state);
                this.rebuild(cx);
            });
        })
        .detach();
    }

    /// 펼친 폴더를 감시한다(비재귀). 접힌 폴더는 감시를 푼다.
    fn sync_watches(&mut self) {
        use notify::Watcher as _;
        if !self.host.watch_changes() {
            return;
        }
        let want: HashSet<PathBuf> = self.model.expanded_dirs().filter(|p| p.is_dir()).take(WATCH_LIMIT).cloned().collect();
        if want.is_empty() {
            self.watcher = None;
            self.watched.clear();
            return;
        }
        if self.watcher.is_none() {
            let tx = self.events.clone();
            let handler = move |res: notify::Result<notify::Event>| {
                let Ok(ev) = res else { return };
                if matches!(ev.kind, notify::EventKind::Access(_)) {
                    return;
                }
                for p in &ev.paths {
                    if let Some(parent) = p.parent() {
                        let _ = tx.unbounded_send(parent.to_path_buf());
                    }
                    // 폴더 자체가 바뀐 알림은 자기 목록도 다시
                    let _ = tx.unbounded_send(p.clone());
                }
            };
            match notify::recommended_watcher(handler) {
                Ok(w) => self.watcher = Some(w),
                Err(e) => {
                    log::warn!("파일 탐색기 감시를 시작하지 못함: {e}");
                    return;
                }
            }
        }
        let Some(w) = self.watcher.as_mut() else { return };
        for gone in self.watched.difference(&want).cloned().collect::<Vec<_>>() {
            let _ = w.unwatch(&gone);
            self.watched.remove(&gone);
        }
        for add in want.difference(&self.watched).cloned().collect::<Vec<_>>() {
            match w.watch(&add, notify::RecursiveMode::NonRecursive) {
                Ok(()) => {
                    self.watched.insert(add);
                }
                Err(e) => log::warn!("폴더 감시 실패({}): {e}", add.display()),
            }
        }
    }

    // ── 트리 안 이름 입력(VS Code 방식) ──

    /// 이름을 입력 중인가.
    pub fn is_editing(&self) -> bool {
        self.edit.is_some()
    }

    /// 입력란의 지금 글(시험·앱).
    pub fn edit_text(&self, cx: &App) -> Option<String> {
        self.edit.as_ref().map(|e| e.input.read(cx).value().to_string())
    }

    /// 입력란에 글을 넣는다(시험).
    pub fn set_edit_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(e) = &self.edit {
            e.input.update(cx, |s, cx| s.set_value(text.to_string(), window, cx));
        }
    }

    /// 입력 중인 오류 문구(시험·앱).
    pub fn edit_error(&self) -> Option<&str> {
        self.edit.as_ref().and_then(|e| e.error.as_deref())
    }

    /// 새 항목 입력 줄을 `rows`에 끼운다(폴더 안 첫 자리).
    fn insert_edit_row(&mut self) {
        self.edit_row = None;
        let Some(Edit { kind: EditKind::NewFile(dir) | EditKind::NewFolder(dir), .. }) = &self.edit else { return };
        let Some(at) = self.rows.iter().position(|r| r.selectable() && r.path == *dir && r.expanded) else { return };
        let depth = self.rows[at].depth + 1;
        let row = Row {
            path: dir.clone(),
            name: String::new(),
            depth,
            dir: false,
            link: false,
            hidden: false,
            expanded: false,
            root: false,
            kind: RowKind::Loading,
        };
        self.rows.insert(at + 1, row);
        self.edit_row = Some(at + 1);
    }

    fn begin_edit(&mut self, kind: EditKind, initial: String, select_stem: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.edit = None;
        let stem_end = if select_stem { initial.rfind('.').filter(|i| *i > 0).unwrap_or(initial.len()) } else { initial.len() };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(initial));
        input.update(cx, |s, cx| s.set_selected_range(0..stem_end, cx));
        let sub = cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, window, cx| match ev {
            InputEvent::Change => {
                let now = this.edit.as_ref().map(|e| e.input.read(cx).value().to_string());
                if let (Some(e), Some(now)) = (this.edit.as_mut(), now)
                    && e.error.is_some()
                    && now != e.error_for
                {
                    e.error = None;
                    cx.notify();
                }
            }
            InputEvent::PressEnter { .. } => this.commit_edit(false, window, cx),
            // 포커스가 나가면(다른 곳을 누름) 확정한다(VS Code). 실패하면 취소.
            // (한 번 포커스를 받은 뒤에만: 만들자마자 도는 일에 휘말려 저절로 만들어지면 안 된다)
            InputEvent::Blur => {
                if this.edit.as_ref().is_some_and(|e| e.focused) {
                    this.commit_edit(true, window, cx);
                }
            }
            InputEvent::Focus => {
                if let Some(e) = this.edit.as_mut() {
                    e.focused = true;
                }
            }
        });
        self.edit = Some(Edit { kind, input: input.clone(), error: None, error_for: String::new(), focused: false, _subs: vec![sub] });
        self.rebuild(cx);
        let ix = self.edit_row.or_else(|| match &self.edit {
            Some(Edit { kind: EditKind::Rename(p), .. }) => self.ix_of(p),
            _ => None,
        });
        if let Some(ix) = ix {
            self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
        }
        input.update(cx, |s, cx| s.focus(window, cx));
    }

    /// 이 폴더 안에 새 파일·새 폴더를 입력받는다(폴더를 펼친다).
    pub fn start_new(&mut self, dir: &Path, file: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.model.is_expanded(dir)
            && let Err(key) = self.model.expand(dir, false)
        {
            act::notify(&self.host, true, t!(key), cx);
            return;
        }
        let initial = self.host.suggest_name(dir, !file);
        let kind = if file { EditKind::NewFile(dir.to_path_buf()) } else { EditKind::NewFolder(dir.to_path_buf()) };
        self.begin_edit(kind, initial, file, window, cx);
    }

    /// 이 항목의 이름을 그 자리에서 입력받는다(루트는 하지 않는다).
    pub fn start_rename(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some(r) = self.row_of(path).filter(|r| !r.root).cloned() else { return };
        self.begin_edit(EditKind::Rename(path.to_path_buf()), r.name.clone(), !r.dir, window, cx);
    }

    /// 입력을 접는다(`refocus`면 목록으로 초점을 돌린다).
    fn end_edit(&mut self, refocus: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.edit.take().is_none() {
            return;
        }
        self.rebuild(cx);
        if refocus {
            self.focus.focus(window, cx);
        }
    }

    /// 입력을 취소한다.
    pub fn cancel_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.end_edit(true, window, cx);
    }

    /// 입력을 확정한다. 실패하면 입력란에 까닭을 보이고 그대로 둔다(포커스가 나가서 불린 것이면 취소).
    pub fn commit_edit(&mut self, from_blur: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.edit.as_ref() else { return };
        let name = edit.input.read(cx).value().trim().to_string();
        let host = self.host.clone();
        let result: Result<(PathBuf, Option<PathBuf>, bool), String> = match &edit.kind {
            EditKind::Rename(path) => {
                let old_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if name == old_name {
                    self.end_edit(!from_blur, window, cx);
                    return;
                }
                ops::rename(path, &name).map(|p| (p, Some(path.clone()), false)).map_err(|e| act::error_text(&e))
            }
            EditKind::NewFile(dir) => {
                let name = host.normalize_file_name(name);
                ops::create_file(dir, &name, b"").map(|p| (p, None, true)).map_err(|e| act::error_text(&e))
            }
            EditKind::NewFolder(dir) => ops::create_folder(dir, &name).map(|p| (p, None, false)).map_err(|e| act::error_text(&e)),
        };
        match result {
            Ok((created, renamed_from, open)) => {
                let parent = created.parent().map(Path::to_path_buf);
                self.edit = None;
                if let Some(old) = renamed_from {
                    host.moved(&old, &created, cx);
                }
                self.refresh(parent.as_deref(), cx);
                self.reveal(&created, cx);
                if !from_blur {
                    self.focus.focus(window, cx);
                }
                if open {
                    host.open(&created, cx);
                }
            }
            Err(msg) => {
                if from_blur {
                    self.end_edit(false, window, cx);
                } else if let Some(e) = self.edit.as_mut() {
                    e.error_for = e.input.read(cx).value().to_string();
                    e.error = Some(msg);
                    cx.notify();
                }
            }
        }
    }

    /// 입력 줄 하나를 그린다(이름 바꾸기는 그 줄 자리에, 새 항목은 끼운 줄에).
    fn render_edit_row(&self, ix: usize, depth: usize, dir: bool, expanded: bool, cx: &mut Context<Self>) -> AnyElement {
        let Some(e) = self.edit.as_ref() else { return div().into_any_element() };
        let l = layout::Layout::of(cx);
        let unit = INDENT_UNIT;
        let indent = px(l.pad_x + unit * depth as f32);
        let name = e.input.read(cx).value().to_string();
        let (icon, tone) = self.host.icon(&name, dir, expanded, cx);
        let danger = cx.theme().danger;
        let (bg, fg) = {
            let t = cx.theme();
            (t.popover, t.popover_foreground)
        };
        let error = e.error.clone();
        let has_error = error.is_some();
        let (input_bg, focus) = {
            let t = cx.theme();
            (t.background, t.ring)
        };
        h_flex()
            .id(("file-edit-row", ix))
            .relative()
            .h(px(l.row_h))
            .w_full()
            .items_center()
            .gap(px(l.gap_sm))
            .pl(indent)
            .pr(px(l.row_pad_x))
            .child(div().w(px(l.icon_small)).flex_none())
            .child(chrome::icon(icon, IconSize::Medium, cx).text_color(tone))
            // 줄 높이에 맞추려고 입력란 자체의 겉모양(크기·테두리)은 끄고 줄이 직접 테두리를 그린다(오류면 위험색)
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .h(px(l.row_h - 2.0))
                    .items_center()
                    .px(px(l.gap_sm))
                    .bg(input_bg)
                    .border_1()
                    .border_color(if has_error { danger } else { focus })
                    .debug_selector(|| "file-edit-input".into())
                    .child(Input::new(&e.input).appearance(false).bordered(false)),
            )
            .when_some(error, move |el, msg| {
                el.child(deferred(
                    div()
                        .absolute()
                        .top(px(l.row_h))
                        .left(indent)
                        .max_w(px(l.row_h * 14.))
                        .px_2()
                        .py_1()
                        .bg(bg)
                        .text_color(fg)
                        .border_1()
                        .border_color(danger.opacity(0.9))
                        .text_small()
                        .debug_selector(|| "file-edit-error".into())
                        .child(msg),
                ))
            })
            .into_any_element()
    }

    /// 구역 머리 줄(접기/펼치기·개수·`+`).
    fn render_pseudo(&self, ix: usize, ps: Pseudo, row: &Row, focused: bool, cx: &mut Context<Self>) -> AnyElement {
        let l = layout::Layout::of(cx);
        let (muted, hover) = (cx.theme().muted_foreground, cx.theme().list_hover);
        let Pseudo::Head(s) = ps;
        let key = match s {
            Section::Workspace => "workspace",
            Section::Computer => "computer",
        };
        let selected = self.selected.contains(&row.path);
        let open = row.expanded;
        let count = self.pinned.len();
        let entity = cx.weak_entity();
        let menu_host = self.host.clone();
        h_flex()
            .id(("file-section", ix))
            .h(px(l.row_h))
            .w_full()
            .items_center()
            .gap(px(l.gap_sm))
            .pl(px(l.pad_x))
            .pr(px(l.row_pad_x))
            .debug_selector(move || format!("files-section-{key}"))
            .when_some(chrome::row_bg(selected, focused, cx), |el, bg| el.bg(bg))
            .when(!selected, |el| el.hover(move |st| st.bg(hover)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    this.focus.focus(window, cx);
                    this.set_single(ix);
                    this.toggle_section(s, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    this.focus.focus(window, cx);
                    this.set_single(ix);
                    cx.notify();
                }),
            )
            .child(chrome::icon(if open { Lucide::ChevronDown } else { Lucide::ChevronRight }, IconSize::Small, cx).text_color(muted))
            .child(chrome::section_title(row.name.clone(), cx).flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap())
            .when(s == Section::Workspace && count > 0, |el| {
                el.child(chrome::count_badge(count.to_string(), chrome::Tone::Neutral, cx).debug_selector(|| "files-section-count".into()))
            })
            // [+] = 폴더 열기(작업 영역이 비었을 때도 — 따로 [폴더 열기] 칩은 두지 않는다, 2026-11-20 사용자 지시)
            .when(s == Section::Workspace, |el| {
                let host = self.host.clone();
                el.child(
                    div()
                        .flex_none()
                        .debug_selector(|| "files-section-add".into())
                        // 머리 줄 누르기(접기/펼치기)로 번지지 않게
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            chrome::icon_button("files-section-add", Lucide::Plus, IconSize::Small, cx)
                                .tooltip(t!("fx-section-add"))
                                .on_click(move |_, _, cx| host.open_folder(cx)),
                        ),
                )
            })
            .context_menu(move |menu, _, _| {
                use gpui_kit::component::menu::PopupMenuItem;
                match s {
                    Section::Workspace => {
                        let host = menu_host.clone();
                        menu.item(PopupMenuItem::new(t!("fx-section-add")).icon(Lucide::FolderPlus).on_click(move |_, _, cx| host.open_folder(cx)))
                    }
                    Section::Computer => {
                        let entity = entity.clone();
                        menu.item(PopupMenuItem::new(t!("fx-refresh")).icon(Lucide::RefreshCw).on_click(move |_, _, cx| {
                            let _ = entity.update(cx, |p, cx| p.refresh_drives(cx));
                        }))
                    }
                }
            })
            .into_any_element()
    }

    // ── 선택·이동 ──

    fn selectable_ixs(&self) -> Vec<usize> {
        self.rows.iter().enumerate().filter(|(_, r)| navigable(r)).map(|(i, _)| i).collect()
    }

    fn set_single(&mut self, ix: usize) {
        if let Some(r) = self.rows.get(ix).filter(|r| navigable(r)) {
            self.active = Some(r.path.clone());
            self.anchor = self.active.clone();
            self.selected = vec![r.path.clone()];
        }
    }

    fn extend_to(&mut self, ix: usize) {
        let Some(r) = self.rows.get(ix).filter(|r| navigable(r)) else { return };
        let anchor_ix = self.anchor.as_ref().and_then(|a| self.ix_of(a)).unwrap_or(ix);
        let (lo, hi) = (anchor_ix.min(ix), anchor_ix.max(ix));
        self.selected = self.rows[lo..=hi].iter().filter(|r| navigable(r)).map(|r| r.path.clone()).collect();
        self.active = Some(r.path.clone());
    }

    fn move_selection(&mut self, delta: isize, extend: bool, cx: &mut Context<Self>) {
        let ixs = self.selectable_ixs();
        if ixs.is_empty() {
            return;
        }
        let cur = self.active.as_ref().and_then(|a| self.ix_of(a)).and_then(|i| ixs.iter().position(|x| *x == i));
        let Some(k) = lk::step_index(cur, ixs.len(), delta) else { return };
        let ix = ixs[k];
        if extend {
            self.extend_to(ix);
        } else {
            self.set_single(ix);
        }
        self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// Home·End: 첫·마지막 줄(고른 줄이 없어도 그대로 그 끝으로).
    fn select_edge(&mut self, first: bool, cx: &mut Context<Self>) {
        let ixs = self.selectable_ixs();
        let Some(&ix) = (if first { ixs.first() } else { ixs.last() }) else { return };
        self.set_single(ix);
        self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn click(&mut self, ix: usize, mods: &Modifiers, cx: &mut Context<Self>) {
        let Some(r) = self.rows.get(ix).filter(|r| navigable(r)).cloned() else { return };
        if mods.shift {
            self.extend_to(ix);
        } else if mods.secondary() {
            if let Some(pos) = self.selected.iter().position(|p| *p == r.path) {
                self.selected.remove(pos);
                self.active = self.selected.last().cloned();
            } else {
                self.selected.push(r.path.clone());
                self.active = Some(r.path.clone());
                self.anchor = self.active.clone();
            }
        } else {
            self.set_single(ix);
        }
        cx.notify();
    }

    /// 폴더 펼치기/접기(선택은 그대로).
    pub fn toggle_dir(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Some(r) = self.row_of(path).cloned() else { return };
        if !r.dir {
            return;
        }
        if r.expanded && !self.model.filter().is_empty() {
            return;
        }
        if self.model.is_expanded(path) {
            self.model.collapse(path);
        } else if let Err(key) = self.model.expand(path, r.link) {
            act::notify(&self.host, true, t!(key), cx);
            return;
        }
        self.rebuild(cx);
    }

    fn set_expanded(&mut self, path: &Path, open: bool, cx: &mut Context<Self>) {
        if self.model.is_expanded(path) != open {
            self.toggle_dir(path, cx);
        }
    }

    /// Enter·누르기: 폴더는 펼침/접힘, 파일은 열기.
    pub fn activate(&mut self, path: &Path, cx: &mut Context<Self>) {
        // 구역 머리 줄은 접힘/펼침
        if let Some(Pseudo::Head(s)) = pseudo_of(path) {
            self.toggle_section(s, cx);
            return;
        }
        let Some(r) = self.row_of(path).cloned() else { return };
        if r.dir {
            self.toggle_dir(path, cx);
        } else {
            self.host.clone().open(&r.path, cx);
        }
    }

    pub fn collapse_key(&mut self, cx: &mut Context<Self>) {
        let Some(p) = self.active.clone() else { return };
        // 구역 머리 줄: ← = 접기
        if let Some(Pseudo::Head(s)) = pseudo_of(&p) {
            if self.section_open(s) {
                self.set_section_open(s, false, cx);
            }
            return;
        }
        let Some(r) = self.row_of(&p).cloned() else { return };
        if r.dir && self.model.is_expanded(&p) && self.model.filter().is_empty() {
            self.set_expanded(&p, false, cx);
        } else if self.sections && r.root && r.depth == 0 {
            // 구역 모드의 루트(작업 영역 폴더·드라이브)에서 ← = 그 구역 머리 줄로
            let s = if self.is_pinned(&p) { Section::Workspace } else { Section::Computer };
            if let Some(ix) = self.ix_of(&head_path(s)) {
                self.set_single(ix);
                self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
                cx.notify();
            }
        } else if let Some(parent) = p.parent().and_then(|pp| self.row_of(pp)).map(|r| r.path.clone())
            && let Some(ix) = self.ix_of(&parent)
        {
            self.set_single(ix);
            self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    pub fn expand_key(&mut self, cx: &mut Context<Self>) {
        let Some(p) = self.active.clone() else { return };
        // 구역 머리 줄: → = 펼치기, 이미 펼쳐져 있으면 첫 줄로
        if let Some(Pseudo::Head(s)) = pseudo_of(&p) {
            if !self.section_open(s) {
                self.set_section_open(s, true, cx);
            } else if let Some(ix) = self.ix_of(&p)
                && self.rows.get(ix + 1).is_some_and(|c| c.selectable())
            {
                self.set_single(ix + 1);
                self.scroll.scroll_to_item(ix + 1, ScrollStrategy::Nearest);
                cx.notify();
            }
            return;
        }
        let Some(r) = self.row_of(&p).cloned() else { return };
        if !r.dir {
            return;
        }
        if !self.model.is_expanded(&p) {
            self.set_expanded(&p, true, cx);
        } else if let Some(ix) = self.ix_of(&p)
            && self.rows.get(ix + 1).is_some_and(|c| c.selectable() && c.depth > r.depth)
        {
            // 이미 펼쳐져 있으면 첫 자식으로
            self.set_single(ix + 1);
            self.scroll.scroll_to_item(ix + 1, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    fn page(&self, cx: &App) -> isize {
        let viewport = self.scroll.0.borrow().base_handle.bounds().size.height;
        lk::page_step(viewport, layout::row_h(cx)) as isize
    }

    fn type_ahead(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.edit.is_some() {
            return;
        }
        let ixs = self.selectable_ixs();
        let cur = self.active.as_ref().and_then(|a| self.ix_of(a)).and_then(|i| ixs.iter().position(|x| *x == i));
        let rows = self.rows.clone();
        let n = ixs.len();
        let label = move |k: usize| rows[ixs[k]].name.clone();
        if let Some(hit) = lk::type_ahead(&mut self.ahead, ev, n, cur, label)
            && let Some(k) = hit
        {
            let ix = self.selectable_ixs()[k];
            self.set_single(ix);
            self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn focus_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filter.update(cx, |s, cx| s.focus(window, cx));
    }

    fn list_actions(&self, el: Div, cx: &mut Context<Self>) -> Div {
        if self.edit.is_some() {
            // 이름을 입력하는 동안은 목록 키를 쓰지 않는다(Esc 만 입력 취소)
            // 입력란의 Esc 는 처리하지 못하면(지울 것이 없으면) 같은 `Escape` 동작이 위로 올라온다
            return el
                .on_action(cx.listener(|this, _: &Escape, window, cx| this.cancel_edit(window, cx)))
                .on_action(cx.listener(|this, _: &lk::Cancel, window, cx| this.cancel_edit(window, cx)));
        }
        el.on_action(cx.listener(|this, _: &lk::SelectPrev, _, cx| this.move_selection(-1, false, cx)))
            .on_action(cx.listener(|this, _: &lk::SelectNext, _, cx| this.move_selection(1, false, cx)))
            .on_action(cx.listener(|this, _: &lk::ExtendPrev, _, cx| this.move_selection(-1, true, cx)))
            .on_action(cx.listener(|this, _: &lk::ExtendNext, _, cx| this.move_selection(1, true, cx)))
            .on_action(cx.listener(|this, _: &lk::PageUp, _, cx| {
                let p = this.page(cx);
                this.move_selection(-p, false, cx)
            }))
            .on_action(cx.listener(|this, _: &lk::PageDown, _, cx| {
                let p = this.page(cx);
                this.move_selection(p, false, cx)
            }))
            .on_action(cx.listener(|this, _: &lk::SelectFirst, _, cx| this.select_edge(true, cx)))
            .on_action(cx.listener(|this, _: &lk::SelectLast, _, cx| this.select_edge(false, cx)))
            .on_action(cx.listener(|this, _: &lk::SelectAll, _, cx| {
                this.selected = this.rows.iter().filter(|r| r.selectable()).map(|r| r.path.clone()).collect();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &lk::Activate, _, cx| {
                if let Some(p) = this.active.clone() {
                    this.activate(&p, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &lk::Preview, _, cx| {
                // Space: 폴더는 펼침/접힘, 파일은 열지 않는다(미리 볼 것이 없다)
                if let Some(s) = this.active_section() {
                    this.toggle_section(s, cx);
                } else if let Some(p) = this.active.clone()
                    && this.row_of(&p).is_some_and(|r| r.dir)
                {
                    this.toggle_dir(&p, cx);
                }
            }))
            .on_action(cx.listener(|_, _: &lk::Delete, window, cx| window.dispatch_action(act::Delete.boxed_clone(), cx)))
            // Ctrl+C = 파일 복사(붙여넣기 대기, VS Code). 경로 복사는 Shift+Alt+C
            .on_action(cx.listener(|_, _: &lk::Copy, window, cx| window.dispatch_action(act::Copy.boxed_clone(), cx)))
            .on_action(cx.listener(|this, _: &lk::Collapse, _, cx| this.collapse_key(cx)))
            .on_action(cx.listener(|this, _: &lk::Expand, _, cx| this.expand_key(cx)))
            .on_action(cx.listener(|this, _: &lk::FocusSearch, window, cx| this.focus_filter(window, cx)))
            .on_action(cx.listener(|this, _: &lk::Cancel, window, cx| {
                if !this.ahead.prefix().is_empty() {
                    this.ahead.reset();
                } else if this.selected.len() > 1 {
                    if let Some(a) = this.active.clone() {
                        this.selected = vec![a];
                        cx.notify();
                    }
                } else {
                    lk::leave_list(window, cx);
                }
            }))
    }

    fn render_rows(&mut self, range: std::ops::Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme();
        let (muted, fg, hover, danger) = (theme.muted_foreground, theme.foreground, theme.list_hover, theme.danger);
        let selection_bg = theme.list_active;
        let l = layout::Layout::of(cx);
        let focused = self.focus.contains_focused(window, cx);
        let unit = INDENT_UNIT;
        let filtering = !self.model.filter().is_empty();
        let needle = self.model.filter().to_lowercase();
        let host = self.host.clone();
        let popups = host.popups();
        let single_open = host.single_click_opens();
        let cut: HashSet<&PathBuf> = match &self.clip {
            Some((items, true)) => items.iter().collect(),
            _ => HashSet::new(),
        };
        // 구역 모드: 항목은 구역 머리 줄보다 한 칸 들여 쓴다
        let shift = usize::from(self.sections);
        let mut out = Vec::new();
        for ix in range {
            let Some(row) = self.rows.get(ix).cloned() else { continue };
            if self.edit_row == Some(ix) {
                out.push(self.render_edit_row(ix, row.depth + shift, false, false, cx));
                continue;
            }
            if let Some(Edit { kind: EditKind::Rename(p), .. }) = &self.edit
                && row.kind == RowKind::Entry
                && *p == row.path
            {
                out.push(self.render_edit_row(ix, row.depth + shift, row.dir, row.expanded, cx));
                continue;
            }
            if row.kind == RowKind::Loading
                && let Some(ps) = pseudo_of(&row.path)
            {
                out.push(self.render_pseudo(ix, ps, &row, focused, cx));
                continue;
            }
            let indent = px(l.pad_x + unit * (row.depth + shift) as f32);
            let base = h_flex().id(("file-row", ix)).h(px(l.row_h)).w_full().items_center().gap(px(l.gap_sm)).pl(indent).pr(px(l.row_pad_x)).text_ui();
            if row.kind != RowKind::Entry {
                let (text, color) = match &row.kind {
                    RowKind::Loading => (t!("fx-loading"), muted),
                    RowKind::Failed(e) => (t!("fx-failed", error = e.clone()), danger),
                    RowKind::More(n) => (t!("fx-more", count = *n as i64), muted),
                    RowKind::Entry => unreachable!(),
                };
                out.push(base.pl(indent + px(l.icon_small + l.gap_sm)).text_color(color).child(text).into_any_element());
                continue;
            }
            let selected = self.selected.contains(&row.path);
            let (icon, tone) = host.icon(&row.name, row.dir, row.expanded, cx);
            let path = row.path.clone();
            let is_dir = row.dir;
            // 구역 모드의 드라이브(작업 영역 폴더가 아닌 루트)는 폴더 메뉴
            let pinned_root = row.root && self.is_pinned(&row.path);
            let popup = if pinned_root { popups.root } else if row.dir { popups.folder } else { popups.file };
            let bold_root = self.sections && pinned_root;
            let deco: Decoration = host.decorate(&row.path, row.dir, cx);
            let faded = cut.contains(&row.path) || host.is_dim(&row.name, row.dir);
            let name_color = match deco.name_color {
                Some(c) => c,
                None if faded || row.hidden => muted,
                None => fg,
            };
            // 이름이 잘려 보이면 마우스를 올렸을 때 전체 이름(작업 영역 폴더는 아래에서 전체 경로)
            let name_probe = lumi_shell::trunc_tip::LabelProbe::new();
            let mut el = base
                .debug_selector({
                    let name = row.name.clone();
                    move || format!("file-row-{name}")
                })
                .when_some(chrome::row_bg(selected, focused, cx), |el, bg| el.bg(bg))
                .when(!selected, |el| el.hover(move |s| s.bg(hover)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener({
                        let path = path.clone();
                        move |this, ev: &MouseDownEvent, window, cx| {
                            this.focus.focus(window, cx);
                            this.click(ix, &ev.modifiers, cx);
                            // 한 번 누르기: 폴더는 펼침/접힘. 파일은 VS Code 처럼 한 번에 열거나(앱이 정한다) 두 번 눌러 연다
                            let plain = !ev.modifiers.shift && !ev.modifiers.secondary();
                            if plain {
                                if is_dir {
                                    if ev.click_count == 1 {
                                        this.toggle_dir(&path, cx);
                                    }
                                } else if (single_open && ev.click_count == 1) || (!single_open && ev.click_count == 2) {
                                    this.activate(&path, cx);
                                }
                            }
                        }
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener({
                        let path = path.clone();
                        move |this, _: &MouseDownEvent, window, cx| {
                            this.focus.focus(window, cx);
                            if !this.selected.contains(&path) {
                                this.click(ix, &Modifiers::default(), cx);
                            } else {
                                this.active = Some(path.clone());
                            }
                        }
                    }),
                )
                .child(if is_dir {
                    chrome::icon(if row.expanded { Lucide::ChevronDown } else { Lucide::ChevronRight }, IconSize::Small, cx).text_color(muted).into_any_element()
                } else {
                    div().w(px(l.icon_small)).flex_none().into_any_element()
                })
                .child(chrome::icon(icon, IconSize::Medium, cx).text_color(tone))
                .child({
                    // 이름은 줄이지 않는다(제 폭 그대로): 목록이 가장 긴 줄만큼 넓어지고 가로 스크롤로 본다
                    let label = div()
                        .relative()
                        .flex_none()
                        .whitespace_nowrap()
                        .text_color(name_color)
                        .when(selected || bold_root, |l| l.font_weight(FontWeight::SEMIBOLD))
                        .child(name_probe.element());
                    if filtering && let Some(at) = row.name.to_lowercase().find(&needle) {
                        let end = at + needle.len();
                        if row.name.is_char_boundary(at) && row.name.is_char_boundary(end) {
                            let (a, b, c) = (row.name[..at].to_string(), row.name[at..end].to_string(), row.name[end..].to_string());
                            label.child(h_flex().child(a).child(div().bg(selection_bg).font_weight(FontWeight::SEMIBOLD).child(b)).child(c))
                        } else {
                            label.child(row.name.clone())
                        }
                    } else {
                        label.child(row.name.clone())
                    }
                })
                // 남는 폭은 빈 칸이 차지한다(뒤의 배지·표시는 오른쪽 끝)
                .child(div().flex_1())
                .when(row.link, |el| el.child(chrome::icon(Lucide::Link, IconSize::Small, cx).text_color(muted)))
                .when_some(deco.badge.clone().filter(|_| !row.dir), |el, b| {
                    let tip = b.tooltip.clone();
                    el.child(
                        div()
                            .id(SharedString::from(format!("file-git-{ix}")))
                            .debug_selector({
                                let name = row.name.clone();
                                move || format!("file-git-{name}")
                            })
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(b.color)
                            .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
                            .child(b.letter),
                    )
                })
                .when(row.dir && deco.dirty, |el| {
                    el.child(chrome::status_dot(chrome::Tone::Warning, cx).debug_selector({
                        let name = row.name.clone();
                        move || format!("file-git-dirty-{name}")
                    }))
                });
            // 작업 영역 폴더: 툴팁에 전체 경로
            if bold_root {
                let full = row.path.display().to_string();
                el = el.tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(full.clone()).build(window, cx));
            } else {
                el = el.tooltip_when(name_probe.tooltip(row.name.clone()));
            }
            // 끌어서 옮기기(루트는 끌 수 없다). 폴더(와 루트)는 놓을 곳
            if !row.root {
                let items: Vec<PathBuf> = if selected {
                    self.selected.iter().filter(|p| self.model.root_of(p).is_some_and(|r| *r != **p)).cloned().collect()
                } else {
                    vec![path.clone()]
                };
                let label = if items.len() > 1 { t!("fx-drag_many", count = items.len() as i64) } else { row.name.clone() };
                el = el.on_drag(DraggedFiles { items }, move |_, _, _, cx| {
                    let text = label.clone();
                    cx.new(|_| DragPreview(text))
                });
            }
            if is_dir {
                let target = path.clone();
                let drop_bg = selection_bg.opacity(0.6);
                el = el.drag_over::<DraggedFiles>(move |s, _, _, _| s.bg(drop_bg)).on_drop(cx.listener(move |_, d: &DraggedFiles, _, cx| {
                    let items: Vec<PathBuf> = d.items.iter().filter(|p| **p != target).cloned().collect();
                    act::move_items(&items, &target, cx);
                }));
            }
            let entity = cx.weak_entity();
            out.push(
                el.context_menu(move |menu, window, cx| {
                    if let Some(e) = entity.upgrade() {
                        e.update(cx, |_, cx| lumi_shell::refresh_menus(cx));
                    }
                    lumi_shell::fill_popup_menu_in(menu, popup, window, cx)
                })
                .into_any_element(),
            );
        }
        out
    }
}

impl Focusable for FileExplorer {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for FileExplorer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.lang.changed() {
            // 문구 키(플레이스홀더)는 입력 상태가 들고 있다 — 언어가 바뀌면 다시 건다
            let ph = t!("fx-filter");
            self.filter.update(cx, |s, cx| s.set_placeholder(ph, window, cx));
            self.relabel_rows();
        }
        let count = self.rows.len();
        // 필터에 초점이 있으면 넓힌다(단추 줄을 접고 입력란이 줄 전체를 쓴다)
        let filter_open = self.filter.read(cx).focus_handle(cx).is_focused(window);
        let roots = self.roots();
        let chip_root = self.active.as_ref().and_then(|a| self.model.root_of(a).cloned()).or_else(|| roots.first().cloned());
        let host = self.host.clone();
        let extra = host.header_extra(chip_root.as_deref(), cx);
        let active = self.target();
        let path_bar = host.path_bar(
            PathBarState { root: chip_root.as_deref(), roots: &roots, active: active.as_ref(), section: self.active_section(), sections: self.sections },
            cx,
        );
        let new_buttons = host.toolbar_new_buttons();
        let button = |id: &'static str, icon: Lucide, tip: String, action: Box<dyn Action>, cx: &App| {
            chrome::icon_button(id, icon, IconSize::Medium, cx).tooltip(tip).on_click(move |_, window, cx| {
                window.dispatch_action(action.boxed_clone(), cx);
            })
        };
        let toolbar = chrome::panel_toolbar(Bar::Side, cx)
            .debug_selector(|| "files-toolbar".into())
            // 필터는 왼쪽(남는 폭 전부), 단추는 오른쪽 — 필터에 초점이 있으면 단추를 접고 필터가 줄 전체를 쓴다
            .children(extra)
            .child(div().flex_1().min_w_0().child(lumi_shell::SearchInput::new("files-search", &self.filter).drives_list()))
            .when(!filter_open, |bar| {
                bar.when(new_buttons, |bar| {
                    bar.child(button("files-new-file", Lucide::FilePlus, t!("fx-new_file"), Box::new(act::NewFile), cx))
                        .child(button("files-new-folder", Lucide::FolderPlus, t!("fx-new_folder"), Box::new(act::NewFolder), cx))
                })
            });
        let body = if count == 0 {
            if !self.model.filter().is_empty() {
                EmptyState::new(t!("fx-no_match")).icon(Lucide::SearchX).debug_selector("files-empty").into_any_element()
            } else {
                EmptyState::new(t!("fx-empty_title"))
                    .icon(Lucide::FolderTree)
                    .hint(t!("fx-empty_hint"))
                    .action(
                        chrome::chip("files-empty-open").outline().label(t!("fx-open_folder")).debug_selector("files-empty-open").build(cx).on_click(
                            |_, window, cx| {
                                window.dispatch_action(act::OpenFolder.boxed_clone(), cx);
                            },
                        ),
                    )
                    .debug_selector("files-empty")
                    .into_any_element()
            }
        } else {
            // 가로 스크롤: 목록 폭 = 가장 긴 줄(들여쓰기 + 이름)의 폭. 깊은 폴더의 긴 이름도 잘리지 않는다
            let widest = self
                .rows
                .iter()
                .enumerate()
                .max_by_key(|(_, r)| {
                    // 폭 어림: 들여쓰기 + 글자(한글·한자 등 넓은 글자는 두 칸)
                    let chars: usize = r.name.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum();
                    (r.depth as f32 * INDENT_UNIT) as usize + chars * 7
                })
                .map(|(ix, _)| ix);
            uniform_list("files-rows", count, cx.processor(Self::render_rows))
                .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
                .with_width_from_item(widest)
                .track_scroll(&self.scroll)
                .size_full()
                .into_any_element()
        };
        // 끌어 놓는 중 목록 위·아래 가장자리에서 자동 스크롤(공용 `reorder::auto_scroll`)
        let base = self.scroll.0.borrow().base_handle.clone();
        let list = lumi_shell::reorder::auto_scroll::<DraggedFiles, _>(
            div().id("files-list").debug_selector(|| "files-list".into()).flex_1().min_h_0().child(body).vertical_scrollbar(&self.scroll).horizontal_scrollbar(&self.scroll),
            &base,
            true,
            layout::row_h(cx),
        );
        let root = v_flex()
            .key_context(format!("{} {}", host.key_context(), lk::LIST_CONTEXT).as_str())
            .track_focus(&self.focus)
            .size_full()
            // 필터 칸에 초점이 있으면 바로 찾기를 하지 않는다(글자가 트리에 먹혀 필터에 안 들어가던 결함)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if !this.filter.read(cx).focus_handle(cx).is_focused(window) {
                    this.type_ahead(ev, cx);
                }
            }))
            .child(toolbar)
            .children(path_bar)
            .child(list);
        self.list_actions(root, cx)
    }
}
