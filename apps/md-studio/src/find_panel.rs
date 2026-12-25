//! 아래 도크 「찾기」 도구 창: 폴더 안 내용 찾기·파일 이름 찾기·문서 안 찾기 결과 목록.
//! 원본 `LumiMD.BottomDock`·`FindInFilesFrame`·`FindFileFrame`·`FindInDocFrame`·`FindResultList`·`SearchQuery`.
//!
//! **SQLStudio 파일 찾기(docs/24 '파일 찾기')와 같은 구성·동작**(2026-11-04 사용자 "파일/내용 검색을 SQLStudio 와 동일하게"):
//!
//! | 부분 | 내용 |
//! |---|---|
//! | 엔진 | `lumi-filesearch`(ripgrep 라이브러리 + `ignore`). 별도 스레드에서 돌고 60 ms마다 받은 묶음을 붙인다(UI 가 멈추지 않는다) |
//! | 머리 줄 | 찾을 글(↑↓ = 최근 찾은 글) · 최근 ▾ · [이름 \| 내용 \| 이 문서] · 대소문자 · 정규식 · 낱말 · 여러 줄 · 시작/중지 · 바꾸기 |
//! | 둘째 줄 | 범위 ▾(탐색기 폴더 / 지금 문서 폴더 / 폴더 고르기...) · 포함 · 제외 · 숨김 · .gitignore |
//! | 한도 | 결과 파일 5,000·일치 20,000(엔진 기본, 보면서 센다) — 닿으면 '상한 도달'. 시작 번호로 취소(중지 단추·새 찾기) |
//! | 색인 | 설정 `[find] everything = auto`면 이름 찾기에 Everything 색인(실행 중일 때만, 결과는 훑기와 같은 규칙으로 다시 거름) |
//! | 기억 | 옵션·범위·포함/제외 글·최근 찾은 글 10개 = 데이터 폴더 `find_files.json`(공용 규칙 `lumi_filesearch::shown`) |
//! | 열기 | 내용 일치 = 문서 탭을 그 줄로 열고 일치를 고름, 이름 결과 = Markdown 은 탭·폴더는 탐색기·그 밖은 OS 에서 보기 |
//!
//! MDStudio 에만 있는 것(원본 LumiMD 기능)은 그대로 둔다: 검색어 연산자(묶음 J, `md_studio_nav::query`: `path:`·`file:`·`line:(a b)`·
//! `-낱말`), 결과 정렬(찾은 차례·경로·일치 수)·파일 머리 접기, 결과 바꾸기(미리 보기 → 탭마다 편집 한 번, 저장은 사람이), 이 문서 안 찾기.

mod memo;
mod rows;
use rows::{FindRows, columns_for};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Selectable as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_report_list::{Cell, Column, ReportDelegate, ReportEvent, ReportList, RowKey, RowKind};
use lumi_filesearch::shown::{self, RecentCursor};
use lumi_filesearch::{Event, Fallback, Generations, IndexUsed, Limits, Mode, NameIndex, Options, Progress, QueryError, Request, Stop};
use lumi_i18n::t;
use lumi_shell::chrome::{self, Bar, EmptyState};
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout::IconSize;
use md_studio_nav::query::{self, Query};
use md_studio_nav::replace::{Matcher, SearchMode};
use serde::{Deserialize, Serialize};

use crate::area::AreaHandle;

pub(crate) const FIND_TAB: &str = "find";
/// 도구 창 키: SQLStudio 와 같이 Windows·Linux·macOS 모두 Ctrl+Shift+F(VS Code·DataGrip 의 "파일에서 찾기" 자리).
pub(crate) const KEY: &str = "ctrl-shift-f";
/// 찾을 글 칸의 ↑↓ = 최근 찾은 글(입력란 기본 위·아래보다 먼저 받는 더 깊은 문맥).
const QUERY_CONTEXT: &str = "MdFindQuery";
/// 받은 사건을 붙이는 간격.
const POLL: Duration = Duration::from_millis(60);

gpui_kit::actions!(md_find, [FindInFiles, FindInDocument, FindQueryOlder, FindQueryNewer]);

/// 찾는 곳.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum Kind {
    #[default]
    Content,
    Names,
    Document,
}

/// 찾을 폴더 범위.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Scope {
    /// 탐색기에 열어 둔 폴더들(없으면 지금 문서 폴더).
    #[default]
    Explorer,
    /// 지금 문서가 든 폴더.
    DocFolder,
    /// 고른 폴더.
    Folder(PathBuf),
}

/// 결과 정렬.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SortBy {
    /// 엔진이 찾은 차례.
    Found,
    Path,
    /// 일치가 많은 파일 먼저.
    Count,
}

/// 찾기 상태.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum RunState {
    #[default]
    Idle,
    Running,
    Done(Stop),
    /// 시작하지 못함(문구).
    Failed(String),
}

/// 남기는 것(데이터 폴더 `find_files.json`). 비밀이 아니다(찾을 글·glob·폴더 경로). 깨진 파일·모르는 값은 기본값.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
struct FindMemo {
    kind: Kind,
    scope: Scope,
    case_sensitive: bool,
    regex: bool,
    /// 이 문서 안 찾기의 와일드카드(`*`·`?`, 원본 `msmWildcard`). 정규식과 서로 배타.
    wildcard: bool,
    whole_word: bool,
    multiline: bool,
    hidden: bool,
    gitignore: bool,
    include: String,
    exclude: String,
    recent: Vec<String>,
}

impl Default for FindMemo {
    fn default() -> Self {
        Self {
            kind: Kind::Content,
            scope: Scope::Explorer,
            case_sensitive: false,
            regex: false,
            wildcard: false,
            whole_word: false,
            multiline: false,
            hidden: false,
            gitignore: true,
            include: "*.md;*.markdown;*.txt".into(),
            exclude: String::new(),
            recent: Vec::new(),
        }
    }
}

fn memo_path() -> Option<PathBuf> {
    crate::data_dir().map(|d| d.join("find_files.json"))
}

fn load_memo(path: &Path) -> FindMemo {
    let mut m: FindMemo = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    shown::clean_recent(&mut m.recent);
    m
}

fn save_memo(path: &Path, m: &FindMemo) {
    let write = || -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let body = serde_json::to_string_pretty(m).unwrap_or_default();
        lumi_atomic::atomic_write(path, body.as_bytes()).map_err(std::io::Error::other)
    };
    if let Err(e) = write() {
        log::warn!("찾기 옵션 저장 실패({}): {e}", path.display());
    }
}

/// 결과 줄 하나.
#[derive(Clone, Debug)]
pub(crate) struct LineRow {
    pub line: usize,
    /// 줄 안 첫 일치 범위(바이트, 열 때 고른다).
    pub range: Option<Range<usize>>,
    /// 보일 글(잘린 앞뒤 `…`, 여러 줄 일치면 걸친 줄 수).
    pub preview: String,
    /// 칠할 범위(보일 글 기준).
    pub hl: Option<Range<usize>>,
}

/// 파일 하나의 결과(이름 찾기면 줄 없음).
#[derive(Clone, Debug)]
pub(crate) struct FileGroup {
    pub path: PathBuf,
    pub label: String,
    pub lines: Vec<LineRow>,
    /// 이름 결과(폴더면 `true`).
    name: Option<bool>,
    collapsed: bool,
    found: usize,
}

/// 보이는 줄(접기·정렬을 반영해 편 것).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    File(usize),
    Line(usize, usize),
}

pub struct FindPanel {
    query: Entity<InputState>,
    include: Entity<InputState>,
    exclude: Entity<InputState>,
    replace: Entity<InputState>,
    kind: Kind,
    scope: Scope,
    case: bool,
    word: bool,
    regex: bool,
    wildcard: bool,
    multiline: bool,
    hidden: bool,
    gitignore: bool,
    show_replace: bool,
    sort: SortBy,
    limits: Limits,
    groups: Vec<FileGroup>,
    rows: Vec<Row>,
    /// 지금 결과를 낸 검색어(바꾸기가 같은 조건으로 다시 맞춘다).
    ran: Option<Query>,
    state: RunState,
    progress: Progress,
    /// 거르기 뒤 수가 엔진 수와 다를 때(연산자) 보일 (파일, 일치).
    filtered: Option<(usize, usize)>,
    /// 마지막 이름 찾기가 무엇을 썼나(Everything 색인·훑기).
    index: IndexUsed,
    /// Everything 손잡이(`None` = 실제 Everything).
    everything: Option<lumi_everything::Client>,
    gens: Generations,
    task: Option<Task<()>>,
    /// 결과 목록(공용 목록 컨트롤: 파일 머리 = 묶음 머리 행, 줄 = 보통 행). 행은 [`FindRows`]가 이 창에서 읽는다.
    list: Entity<ReportList>,
    memo: FindMemo,
    memo_path: Option<PathBuf>,
    cursor: RecentCursor,
    lang: lumi_i18n::LanguageWatch,
    _subs: Vec<Subscription>,
}

pub struct FindHandle(pub WeakEntity<FindPanel>);
impl Global for FindHandle {}

fn find_panel(cx: &App) -> Option<Entity<FindPanel>> {
    cx.try_global::<FindHandle>().and_then(|h| h.0.upgrade())
}

/// 하단 찾기 패널의 찾을 글과 대소문자 구분 여부 — F3(다음·이전 찾기)이 같은 글을 쓰게 한다.
/// 편집기 찾기는 일반 글만 알므로 정규식·와일드카드가 켜져 있으면 연동하지 않는다.
pub(crate) fn shared_query(cx: &App) -> Option<(String, bool)> {
    let p = find_panel(cx)?;
    let p = p.read(cx);
    let q = p.query.read(cx).value().to_string();
    (!q.is_empty() && !p.regex && !p.wildcard).then_some((q, p.case))
}

/// 지금 문서가 든 폴더.
fn doc_folder(cx: &App) -> Option<PathBuf> {
    AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab()).and_then(|t| t.read(cx).path().and_then(Path::parent).map(Path::to_path_buf))
}

/// 범위의 폴더들. 탐색기 폴더가 없으면 지금 문서 폴더.
fn scope_roots(scope: &Scope, cx: &App) -> Vec<PathBuf> {
    match scope {
        Scope::Explorer => {
            let (roots, _) = crate::explorer::state(cx);
            let roots: Vec<PathBuf> = roots.into_iter().map(PathBuf::from).filter(|p| p.is_dir()).collect();
            if roots.is_empty() { doc_folder(cx).into_iter().collect() } else { roots }
        }
        Scope::DocFolder => doc_folder(cx).into_iter().collect(),
        Scope::Folder(p) => vec![p.clone()],
    }
}

fn rel_label(path: &Path, roots: &[PathBuf]) -> String {
    for r in roots {
        if let Ok(rel) = path.strip_prefix(r) {
            return rel.display().to_string();
        }
    }
    path.display().to_string()
}

/// 시작하지 못한 까닭 문구.
fn error_text(e: &QueryError) -> String {
    match e {
        QueryError::Empty => t!("findx.error.empty"),
        QueryError::BadRegex(m) => t!("findx.error.regex", message = m.lines().last().unwrap_or("").trim().to_string()),
        QueryError::BadGlob(g) => t!("findx.error.glob", glob = g.clone()),
        QueryError::NoRoots => t!("find.no_roots"),
        QueryError::NotDir(p) => t!("findx.error.not_dir", path = p.display().to_string()),
        QueryError::Blocked(p) => t!("findx.error.blocked", path = p.display().to_string()),
        QueryError::Io(m) => m.clone(),
    }
}

impl FindPanel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let memo_path = memo_path();
        let memo = memo_path.as_deref().map(load_memo).unwrap_or_default();
        let query = lumi_shell::search_input_state(t!("find.query"), window, cx);
        let (inc, exc) = (memo.include.clone(), memo.exclude.clone());
        let include = cx.new(|cx| InputState::new(window, cx).placeholder(t!("find.include")).default_value(inc));
        let exclude = cx.new(|cx| InputState::new(window, cx).placeholder(t!("findx.exclude")).default_value(exc));
        let replace = cx.new(|cx| InputState::new(window, cx).placeholder(t!("nav.find.replace_with")));
        let mut subs = Vec::new();
        for input in [&query, &include, &exclude] {
            subs.push(cx.subscribe_in(input, window, |this: &mut Self, _, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.run(window, cx);
                }
            }));
        }
        // 고른 최근 글을 손으로 고치면 그 글이 새 '쓰던 글'이 된다
        subs.push(cx.subscribe(&query, |this: &mut Self, input, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                let v = input.read(cx).value().to_string();
                this.cursor.edited(&this.memo.recent, &v);
                cx.notify(); // 최근 글 목록이 입력에 따라 거른다
            }
        }));
        // 찾을 글 칸에 초점이 있는 동안만 최근 찾은 글 목록을 연다
        let fh = query.read(cx).focus_handle(cx);
        subs.push(cx.on_focus_in(&fh, window, |_, _, cx| cx.notify()));
        subs.push(cx.on_focus_out(&fh, window, |_, _, _, cx| cx.notify()));
        let scope = match &memo.scope {
            Scope::Folder(p) if !p.is_dir() => Scope::Explorer,
            s => s.clone(),
        };
        let weak = cx.weak_entity();
        let menu_panel = weak.clone();
        let kind = memo.kind;
        let list = cx.new(|cx| {
            ReportList::new("md-find-row", FindRows(weak), columns_for(kind), cx).key_context("MdFindResults").context_menu(move |menu, row, _, cx| {
                // 문맥 메뉴: 열기 | 경로 복사 · 파일 탐색기에서 보기(SQLStudio 찾기 결과 메뉴와 같은 항목)
                // 끝에는 늘 「모두 접기 · 모두 펴기」(파일 묶음이 있을 때 — 도구 줄 단추 대신, 모든 화면 같은 방식)
                let folds = |menu: gpui_kit::component::menu::PopupMenu| {
                    if !menu_panel.upgrade().is_some_and(|p| p.read(cx).has_file_groups()) {
                        return menu;
                    }
                    let (f1, f2) = (menu_panel.clone(), menu_panel.clone());
                    menu.separator()
                        .item(PopupMenuItem::new(t!("nav.find.collapse_all")).on_click(move |_, _, cx| {
                            let _ = f1.update(cx, |this, cx| this.collapse_all(true, cx));
                        }))
                        .item(PopupMenuItem::new(t!("nav.find.expand_all")).on_click(move |_, _, cx| {
                            let _ = f2.update(cx, |this, cx| this.collapse_all(false, cx));
                        }))
                };
                let Some(ix) = row else { return folds(menu) };
                let path = menu_panel.upgrade().and_then(|p| p.read(cx).row_path(ix));
                let w1 = menu_panel.clone();
                let menu = menu.item(PopupMenuItem::new(t!("findx.menu.open")).on_click(move |_, window, cx| {
                    let _ = w1.update(cx, |this, cx| this.open_row(ix, window, cx));
                }))
                // 경로가 없는 줄(저장 안 한 문서 등)에는 경로 항목을 숨긴다(해당 없음)
                .when_some(path, |m, p| {
                    let p2 = p.clone();
                    m.separator()
                        .item(PopupMenuItem::new(t!("findx.menu.copy_path")).on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(p2.display().to_string()));
                        }))
                        .item(PopupMenuItem::new(t!("findx.menu.reveal")).on_click(move |_, _, cx| cx.reveal_path(&p)))
                });
                folds(menu)
            })
        });
        // 한 번 누르기·Enter·두 번 누르기·Space = 그 결과 열기, 접기 표시·←/→ = 파일 머리 접기
        subs.push(cx.subscribe_in(&list, window, |this: &mut Self, _, ev: &ReportEvent, window, cx| match ev {
            ReportEvent::Clicked { row, .. } | ReportEvent::Activated { row, .. } | ReportEvent::Preview { row, .. } => this.open_row(*row, window, cx),
            ReportEvent::GroupToggled { row, .. } => {
                if let Some(Row::File(g)) = this.rows.get(*row).copied() {
                    this.toggle_group(g, cx);
                }
            }
            _ => {}
        }));
        Self {
            query,
            include,
            exclude,
            replace,
            kind: memo.kind,
            scope,
            case: memo.case_sensitive,
            word: memo.whole_word,
            // 둘이 함께 켜진 깨진 기억이면 정규식이 이긴다(서로 배타)
            regex: memo.regex,
            wildcard: memo.wildcard && !memo.regex,
            multiline: memo.multiline,
            hidden: memo.hidden,
            gitignore: memo.gitignore,
            show_replace: false,
            sort: SortBy::Found,
            limits: Limits::default(),
            groups: Vec::new(),
            rows: Vec::new(),
            ran: None,
            state: RunState::Idle,
            progress: Progress::default(),
            filtered: None,
            index: IndexUsed::Walk,
            everything: None,
            gens: Generations::new(),
            task: None,
            list,
            memo,
            memo_path,
            cursor: RecentCursor::default(),
            lang: lumi_i18n::LanguageWatch::new(),
            _subs: subs,
        }
    }

    // ── 시험용 ──

    #[cfg(test)]
    pub(crate) fn run_for_test(&mut self, text: &str, names: bool, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.kind = if names { Kind::Names } else { Kind::Content };
        self.scope = Scope::Folder(folder);
        let text = text.to_string();
        self.query.update(cx, |s, cx| s.set_value(text, window, cx));
        self.run(window, cx);
    }

    #[cfg(test)]
    pub(crate) fn state_for_test(&self) -> (RunState, usize, Vec<String>, Vec<String>) {
        (self.state.clone(), self.rows.len(), self.groups.iter().map(|g| g.label.clone()).collect(), self.memo.recent.clone())
    }

    #[cfg(test)]
    pub(crate) fn step_recent_for_test(&mut self, older: bool, window: &mut Window, cx: &mut Context<Self>) -> (bool, String) {
        let moved = self.step_recent(older, window, cx);
        (moved, self.query.read(cx).value().to_string())
    }

    #[cfg(test)]
    pub(crate) fn stop_for_test(&mut self, cx: &mut Context<Self>) {
        self.stop(cx);
    }

    /// 이 문서 안 찾기를 읽는 법을 정해 돌린다(`wildcard`·`regex` 둘 다 거짓 = 그대로).
    #[cfg(test)]
    pub(crate) fn run_document_for_test(&mut self, text: &str, wildcard: bool, regex: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.kind = Kind::Document;
        (self.wildcard, self.regex, self.case, self.word) = (wildcard, regex, false, false);
        let text = text.to_string();
        self.query.update(cx, |s, cx| s.set_value(text, window, cx));
        self.run(window, cx);
    }

    /// 결과 줄 (줄 번호, 첫 일치 글) 목록.
    #[cfg(test)]
    pub(crate) fn document_hits_for_test(&self, text: &str) -> Vec<(usize, String)> {
        self.groups.iter().flat_map(|g| g.lines.iter()).map(|l| (l.line, l.range.clone().and_then(|r| text.lines().nth(l.line).and_then(|t| t.get(r))).unwrap_or("").to_string())).collect()
    }

    #[cfg(test)]
    pub(crate) fn replace_one_for_test(&mut self, with: &str, window: &mut Window, cx: &mut Context<Self>) -> usize {
        let with = with.to_string();
        self.replace.update(cx, |s, cx| s.set_value(with, window, cx));
        self.replace_one(window, cx)
    }

    /// 정규식·와일드카드 단추를 누른 것처럼(서로 배타 규칙 시험용).
    #[cfg(test)]
    pub(crate) fn mode_flags_for_test(&self) -> (bool, bool) {
        (self.wildcard, self.regex)
    }
}

/// 폴더 고르기 대화상자 → 범위를 그 폴더로.
fn pick_folder(panel: WeakEntity<FindPanel>, cx: &mut App) {
    let rx = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(t!("findx.scope.pick").into()) });
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = rx.await
            && let Some(p) = paths.into_iter().next()
        {
            let _ = panel.update(cx, |this, cx| this.set_scope(Scope::Folder(p), cx));
        }
    })
    .detach();
}

impl Render for FindPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.lang.changed() {
            let (q, i, e, r) = (t!("find.query"), t!("find.include"), t!("findx.exclude"), t!("nav.find.replace_with"));
            self.query.update(cx, |s, cx| s.set_placeholder(q, window, cx));
            self.include.update(cx, |s, cx| s.set_placeholder(i, window, cx));
            self.exclude.update(cx, |s, cx| s.set_placeholder(e, window, cx));
            self.replace.update(cx, |s, cx| s.set_placeholder(r, window, cx));
        }
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, theme.danger);
        let weak = cx.weak_entity();
        let running = self.is_running();
        let kind = self.kind;
        let kind_button = |id: &'static str, label: String, k: Kind, cx: &mut Context<Self>| {
            chrome::chip(id)
                .label(label)
                .selected(kind == k)
                .build(cx)
                .debug_selector(move || id.into())
                .on_click(cx.listener(move |this, _, window, cx| this.set_kind(k, window, cx)))
        };
        let head = chrome::panel_toolbar(Bar::Side, cx)
            .debug_selector(|| "md-find-toolbar".into())
            .child(if running {
                chrome::icon_button("md-find-stop", Lucide::CircleStop, IconSize::Medium, cx)
                    .debug_selector(|| "md-find-stop".into())
                    .tooltip(t!("findx.stop"))
                    .on_click(cx.listener(|this, _, _, cx| this.stop(cx)))
            } else {
                // 찾기 ↔ 바꾸기는 한 쌍의 토글: 바꾸기 모드에서 누르면 찾기 모드로 돌아오고, 찾기 모드에서 누르면 찾는다
                chrome::icon_button("md-find-go", Lucide::Search, IconSize::Medium, cx)
                    .debug_selector(|| "md-find-go".into())
                    .selected(!self.show_replace || kind == Kind::Names)
                    .tooltip(t!("find.go"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.show_replace && this.kind != Kind::Names {
                            this.show_replace = false;
                            cx.notify();
                        } else {
                            this.run(window, cx);
                        }
                    }))
            })
            .when(kind != Kind::Names, |b| {
                b.child(
                    chrome::icon_button("md-find-replace-toggle", Lucide::Replace, IconSize::Medium, cx)
                        .selected(self.show_replace)
                        .tooltip(t!("nav.find.replace_toggle"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_replace = true;
                            cx.notify();
                        })),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .key_context(QUERY_CONTEXT)
                    .on_action(cx.listener(|this, _: &FindQueryOlder, window, cx| {
                        if !this.step_recent(true, window, cx) {
                            cx.propagate();
                        }
                    }))
                    .on_action(cx.listener(|this, _: &FindQueryNewer, window, cx| {
                        if !this.step_recent(false, window, cx) {
                            cx.propagate();
                        }
                    }))
                    .child(lumi_shell::SearchInput::new("md-find-query", &self.query).on_search({
                        let weak = weak.clone();
                        move |window, cx| {
                            let _ = weak.update(cx, |this, cx| this.run(window, cx));
                        }
                    })),
            )
            .when(self.show_replace && kind != Kind::Names, |b| {
                b.child(div().flex_1().min_w_0().child(Input::new(&self.replace).small()))
                    // 이 문서 안 찾기: 하나 바꾸기(원본 `FReplaceOne`). 모두 바꾸기는 미리 보기 → 적용.
                    .when(kind == Kind::Document, |b| {
                        b.child(
                            chrome::chip("md-find-replace-one")
                                .debug_selector("md-find-replace-one")
                                .label(t!("nav.find.replace_one"))
                                .build(cx)
                                .tooltip(t!("nav.find.replace_one_tip"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.replace_one(window, cx);
                                })),
                        )
                    })
                    .child(
                        chrome::chip("md-find-replace-preview")
                            .label(t!("nav.find.replace_preview"))
                            .build(cx)
                            .on_click(cx.listener(|this, _, window, cx| this.preview_replace(window, cx))),
                    )
            })
            .child(kind_button("md-find-names", t!("find.scope.names"), Kind::Names, cx))
            .child(kind_button("md-find-content", t!("find.scope.content"), Kind::Content, cx))
            .child(kind_button("md-find-document", t!("find.scope.document"), Kind::Document, cx))
            .child(chrome::toolbar_separator(Bar::Side, cx))
            .child(self.toggle("md-find-case", Lucide::CaseSensitive, self.case, t!("find.opt.case"), cx, |s| s.case = !s.case))
            // 정규식·와일드카드는 서로 배타(원본 FindInDocFrame `ModeChanged`): 하나를 켜면 다른 하나를 끈다.
            // 와일드카드는 이 문서 안 찾기에만(원본도 문서 안 찾기 판에만 있었다).
            .child(self.toggle("md-find-regex", Lucide::Regex, self.regex, t!("find.opt.regex"), cx, |s| {
                s.regex = !s.regex;
                if s.regex {
                    s.wildcard = false;
                }
            }))
            .when(kind == Kind::Document, |b| {
                b.child(self.toggle("md-find-wildcard", Lucide::Asterisk, self.wildcard, t!("find.opt.wildcard"), cx, |s| {
                    s.wildcard = !s.wildcard;
                    if s.wildcard {
                        s.regex = false;
                    }
                }))
            })
            .child(self.toggle("md-find-word", Lucide::WholeWord, self.word, t!("find.opt.word"), cx, |s| s.word = !s.word))
            .child(
                self.toggle("md-find-multiline", Lucide::TextWrap, self.multiline && self.regex, t!("findx.multiline"), cx, |s| s.multiline = !s.multiline)
                    .disabled(!self.regex || kind != Kind::Content),
            )
            .child(chrome::toolbar_separator(Bar::Side, cx))
;
        // 둘째 줄: 범위 · 포함 · 제외 · 숨김 · .gitignore(이 문서 안 찾기에는 없음)
        let filters = (kind != Kind::Document).then(|| {
            let mut scopes: Vec<(String, Scope)> = vec![(t!("findx.scope.explorer"), Scope::Explorer), (t!("findx.scope.doc_folder"), Scope::DocFolder)];
            if let Scope::Folder(p) = &self.scope {
                scopes.push((p.display().to_string(), self.scope.clone()));
            }
            let current = self.scope.clone();
            let scope_button = chrome::chip("md-find-scope")
                .debug_selector("md-find-scope")
                .icon(Lucide::FolderSearch)
                .label(self.scope_label())
                .dropdown(true)
                .build(cx)
                .tooltip(t!("findx.scope"))
                .dropdown_menu({
                    let weak = weak.clone();
                    move |mut m, _, _| {
                        for (label, scope) in &scopes {
                            let (weak, scope) = (weak.clone(), scope.clone());
                            m = m.item(PopupMenuItem::new(label.clone()).checked(scope == current).on_click(move |_, _, cx| {
                                let _ = weak.update(cx, |this, cx| this.set_scope(scope.clone(), cx));
                            }));
                        }
                        let weak = weak.clone();
                        m.separator().item(PopupMenuItem::new(t!("findx.scope.pick")).on_click(move |_, _, cx| pick_folder(weak.clone(), cx)))
                    }
                });
            chrome::panel_toolbar(Bar::Side, cx)
                .debug_selector(|| "md-find-filters".into())
                .child(scope_button)
                .child(div().flex_1().min_w_0().child(Input::new(&self.include).small()))
                .child(div().flex_1().min_w_0().child(Input::new(&self.exclude).small()))
                .child(self.toggle("md-find-hidden", if self.hidden { Lucide::Eye } else { Lucide::EyeOff }, self.hidden, t!("findx.hidden"), cx, |s| {
                    s.hidden = !s.hidden
                }))
                .child(self.toggle("md-find-gitignore", Lucide::GitBranch, self.gitignore, t!("findx.gitignore"), cx, |s| s.gitignore = !s.gitignore))
        });
        let count = self.rows.len();
        let body = if count == 0 {
            let (title, icon) = match &self.state {
                RunState::Running => (t!("find.searching"), Lucide::Search),
                RunState::Done(_) => (t!("findx.no_results"), Lucide::SearchX),
                RunState::Failed(_) => (t!("findx.failed"), Lucide::TriangleAlert),
                RunState::Idle => (t!("findx.empty_title"), Lucide::FolderSearch),
            };
            EmptyState::new(title).icon(icon).debug_selector("md-find-empty").into_any_element()
        } else {
            // 이름 찾기 ↔ 내용·문서 찾기는 열이 다르다(이름 | 폴더 / 줄 | 내용)
            let want = columns_for(self.kind);
            if self.list.read(cx).columns().first().map(|c| &c.id) != want.first().map(|c| &c.id) {
                self.list.update(cx, |l, cx| l.set_columns(want, cx));
            }
            div().relative().size_full().child(self.list.clone()).into_any_element()
        };
        let status = self.status_text();
        let failed = matches!(self.state, RunState::Failed(_));
        let has_files = self.groups.iter().any(|g| g.name.is_none() && !g.lines.is_empty());
        let sort_label = t!(match self.sort {
            SortBy::Found => "nav.find.sort.found",
            SortBy::Path => "nav.find.sort.path",
            SortBy::Count => "nav.find.sort.count",
        });
        let footer = (!status.is_empty() || has_files).then(|| {
            chrome::panel_toolbar(Bar::Footer, cx)
                .debug_selector(|| "md-find-status".into())
                .child(
                    div()
                        .id("md-find-status-text")
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_small()
                        .text_color(if failed { danger } else { muted })
                        .when(self.index.used_everything(), |d| {
                            d.tooltip(|window, cx| gpui_kit::component::tooltip::Tooltip::new(t!("findx.status.index_tip")).build(window, cx))
                        })
                        .child(status),
                )
                // 찾는 동안 상태 줄에서도 바로 중지(결과가 아주 많을 때 눈에 띄게) — Esc 도 같다
                .when(running, |r| {
                    r.child(
                        chrome::chip("md-find-stop-chip")
                            .debug_selector("md-find-stop-chip")
                            .icon(Lucide::CircleStop)
                            .label(t!("findx.stop"))
                            .build(cx)
                            .tooltip(t!("findx.stop_tip"))
                            .on_click(cx.listener(|this, _, _, cx| this.stop(cx))),
                    )
                })
                .when(has_files, |r| {
                    r.child(chrome::chip("md-find-sort").label(sort_label).build(cx).tooltip(t!("nav.find.sort.tip")).on_click(cx.listener(|this, _, _, cx| this.cycle_sort(cx))))
                })
        });
        // 찾을 글 칸의 최근 찾은 글(히스토리): 초점이 있고 입력과 다른 항목이 있을 때 칸 아래에 연다
        let typed = self.query.read(cx).value().to_string();
        let focused = self.query.read(cx).focus_handle(cx).is_focused(window);
        let suggestions: Vec<String> = if focused {
            let low = typed.to_lowercase();
            self.memo.recent.iter().filter(|q| **q != typed && q.to_lowercase().contains(&low)).take(8).cloned().collect()
        } else {
            Vec::new()
        };
        let history = (!suggestions.is_empty()).then(|| {
            let tokens = &cx.theme().tokens;
            let (bg, border, hover) = (tokens.popover, cx.theme().border, cx.theme().list_hover);
            let weak = weak.clone();
            v_flex()
                .id("md-find-history")
                .debug_selector(|| "md-find-history".into())
                .occlude()
                .absolute()
                .top(lumi_theme::layout::bar_h(cx))
                .left(lumi_theme::layout::pad_x(cx))
                .right(lumi_theme::layout::pad_x(cx))
                .bg(bg)
                .border_1()
                .border_color(border)
                .rounded(cx.theme().radius)
                .py_1()
                .children(suggestions.into_iter().enumerate().map(|(i, q)| {
                    let weak = weak.clone();
                    let pick = q.clone();
                    let label: String = if q.chars().count() > 80 { q.chars().take(80).chain(['…']).collect() } else { q };
                    div()
                        .id(("md-find-history-item", i))
                        .px_2()
                        .h(lumi_theme::layout::row_h(cx))
                        .flex()
                        .items_center()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ui()
                        .hover(move |d| d.bg(hover))
                        .cursor_pointer()
                        // 눌렀을 때 바로 적용(떼기까지 기다리면 그 사이 칸이 초점을 잃어 목록이 사라진다)
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            let _ = weak.update(cx, |this, cx| this.use_recent(&pick, window, cx));
                        })
                        .child(label)
                }))
        });
        v_flex()
            .relative()
            .size_full()
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key == "escape" && this.is_running() {
                    this.stop(cx);
                    cx.stop_propagation();
                }
            }))
            .child(head)
            .children(filters)
            .child(div().flex_1().min_h_0().child(body))
            .children(footer)
            .children(history)
    }
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    lumi_shell::register_tool_panel(reg, "view.toggle_find", FIND_TAB, None, 300)?;
    reg.register(ActionSpec::new("edit.find_in_files", FindInFiles).icon(Lucide::FileSearch).key(KEY).menu(lumi_shell::actions::menus::EDIT, 900))?;
    reg.register(ActionSpec::new("edit.find_in_document", FindInDocument).key("secondary-alt-f").menu(lumi_shell::actions::menus::EDIT, 910))?;
    // 찾을 글 칸 ↑↓ = 최근 찾은 글(문맥 전용, 팔레트 숨김). 키는 단축키 설정에서 바꿀 수 있다.
    reg.register(ActionSpec::new("find.query_older", FindQueryOlder).key_in("up", "MdFindQuery > Input").hidden_in_palette())?;
    reg.register(ActionSpec::new("find.query_newer", FindQueryNewer).key_in("down", "MdFindQuery > Input").hidden_in_palette())?;
    Ok(())
}

/// 지금 편집기에서 고른 글(한 줄, `lumi_filesearch::shown::prefill_from_selection` 규칙).
fn selected_text(cx: &App) -> Option<String> {
    let tab = AreaHandle::get(cx)?.read(cx).active_tab()?;
    let editor = tab.read(cx).editor().read(cx);
    let r = editor.selected_range();
    let v = editor.value();
    shown::prefill_from_selection(v.as_str(), &[r])
}

pub(crate) fn register_handlers(cx: &mut App) {
    fn open(kind: Kind, cx: &mut App) {
        let text = selected_text(cx);
        lumi_shell::show_tool(cx, FIND_TAB);
        if let Some(p) = find_panel(cx) {
            crate::with_window(cx, move |window, cx| p.update(cx, |p, cx| p.prime(kind, text, window, cx)));
        }
    }
    cx.on_action(|_: &FindInFiles, cx| open(Kind::Content, cx));
    cx.on_action(|_: &FindInDocument, cx| open(Kind::Document, cx));
}

/// 파일 이름 찾기(원본 `mdcFindFile`, 묶음 L `go.find_file`): 찾기 도크를 「이름」 쪽으로 연다.
pub(crate) fn open_file_names(cx: &mut App) {
    let text = selected_text(cx);
    lumi_shell::show_tool(cx, FIND_TAB);
    if let Some(p) = find_panel(cx) {
        crate::with_window(cx, move |window, cx| p.update(cx, |p, cx| p.prime(Kind::Names, text, window, cx)));
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn memo_round_trip_and_broken_file() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("sub").join("find_files.json");
        assert_eq!(load_memo(&p), FindMemo::default());
        let mut m = FindMemo { kind: Kind::Names, scope: Scope::Folder(PathBuf::from("C:/문서")), regex: true, gitignore: false, ..Default::default() };
        shown::push_recent(&mut m.recent, "제목");
        save_memo(&p, &m);
        assert_eq!(load_memo(&p), m);
        std::fs::write(&p, "{깨짐").unwrap();
        assert_eq!(load_memo(&p), FindMemo::default());
        std::fs::write(&p, r#"{"regex":true,"future":1,"recent":["a","a",""]}"#).unwrap();
        let m = load_memo(&p);
        assert!(m.regex && m.gitignore && m.kind == Kind::Content);
        assert_eq!(m.recent, ["a"]);
        assert_eq!(m.include, "*.md;*.markdown;*.txt", "빠진 칸은 기본값");
    }

    #[test]
    fn every_find_text_has_both_languages() {
        let ko = include_str!("../resources/i18n/ko/findx.ftl");
        let en = include_str!("../resources/i18n/en/findx.ftl");
        let keys = |s: &str| s.lines().filter_map(|l| l.split_once(" = ").map(|(k, _)| k.trim().to_string())).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(keys(ko), keys(en));
    }
}
