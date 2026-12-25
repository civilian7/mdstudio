//! 플러그인 매니저(2026-11-11, 사용자 결정): 만들기 · 지우기 · 고치기 · (앞으로) 밖에서 가져오기 · 실행을 한곳에서.
//! **오른쪽 도구 창의 탭**이다([AI 채팅 | 플러그인] — 다른 도크로 끌어 옮길 수 있다). 왼쪽 활동 바의 플러그인 단추가 이 탭을 보인다.
//! (같은 날 설정 대화상자의 한 쪽 → 독립 대화상자 → 도구 창으로 바뀌었다 — 띄워 둔 채 문서·코드 탭에서 일하는 쪽이 편했다.)
//!
//! 배치(사용자가 그린 대로, 위에서 아래로):
//! ```text
//!   항목 a            ← 그룹이 없는 플러그인: 그룹 머리 없이 맨 위에
//! ▾ 그룹 1            ← 그룹 = 매니페스트 `group`(파일 하나짜리는 머리 주석 `@group`)·설정 `[scripts] groups`. 접을 수 있다
//!     항목 1
//!     항목 2
//! ▸ 그룹 2
//! ───────────────────
//! [▶ 실행] 편집 · 복사 · 비밀값 · 폴더 · 삭제          (위 도구 줄: 찾기 칸 · 새로 만들기 · AI 로 만들기 · 내 플러그인 폴더 열기)
//! ───────────────────
//! 고른 플러그인의 정보(마크다운: 설명 · 할 수 있는 일 · 실행하는 법 · 최근 실행) [`info_markdown`]
//! (설명은 플러그인 파일 머리의 문서 주석 `@description` — 따로 설명 파일을 두지 않는다)
//! ```
//!
//! - **목록은 하나다**(2026-11-13 사용자 결정): 기본 플러그인(앱과 함께 오는 것)과 내 플러그인을 화면에서 나누지 않는다 — 자동 그룹
//!   머리(「기본」/「내 플러그인」)는 없고, 모든 줄에 같은 동작이 있다. 저장 위치만 다르다(`scripts_ui::visible`):
//!   - 기본 플러그인 [편집]·이름 바꾸기 = 같은 id 의 사본을 내 플러그인 폴더에 만들어 그것을 고친다(`scripts_ui::override_copy`).
//!     사본이 원본을 가린다(목록·팔레트·AI 에는 사본만). 사본은 내 플러그인과 같다 — 처음 실행할 때 확인.
//!   - 삭제: 기본 플러그인 = 설정 `[scripts] hidden` 에 적어 숨긴다(파일은 그대로) · 기본 플러그인을 가리던 사본 = 사본을 휴지통으로,
//!     원본이 다시 보인다 · 그 밖의 내 플러그인 = 휴지통으로(비밀값도 지운다). 확인 문구가 셋으로 나뉜다([`delete_body_key`]).
//!   - 숨긴 기본 플러그인은 목록 우클릭 메뉴 끝의 「숨긴 기본 플러그인 다시 보이기」로 되살린다(숨긴 것이 없으면 그 항목은 없다).
//!   - 위 도구 줄 끝은 「내 플러그인 폴더 열기」 버튼이다(항목이 하나뿐이던 ⋯ 메뉴를 없앴다, 2026-11-13 사용자).
//! - **트리에서 관리한다**(오른쪽 누르기): 플러그인 줄 = 실행 · 편집 · 이름 바꾸기 · 복사 · 그룹 옮기기 ▸(있는 그룹들 · 새 그룹... · 그룹에서 빼기) ·
//!   폴더 열기 · 삭제, 그룹 줄 = 그룹 이름 바꾸기 · 그룹 풀기. 모두 접기·모두 펼치기는 같은 메뉴 끝에.
//!   그룹·이름은 플러그인 파일 머리 주석의 `@group`·`@name` 을 고쳐 적는다(`md_studio_scripts::set_header_tag`). 기본 플러그인의 그룹만은
//!   파일을 고치지 않고 설정(`[scripts] groups`)에 적는다(사본을 만들면 사본의 `@group` 으로 옮긴다).
//! - 목록 키(`list.*`, 다른 도구 창과 같다): ↑↓·PgUp/Dn·Home/End 고르기, Enter 실행, ← 그룹 접기, → 펴기, Esc 편집기로.
//!   찾기 칸(공용 `SearchInput`)에서 ↓·Enter 는 목록으로.
//! - 플러그인은 등록하지 않는다 — **플러그인 폴더(기본 + 내 플러그인)를 읽은 것이 곧 목록**이다. 폴더에 넣으면 나타나고 지우면 사라진다
//!   (2초마다 폴더를 견주어 다시 읽는다).
//! - 코드는 여기서 고치지 않는다 — [편집]이 시작 파일을 **문서 탭**(코드 탭 + 시험 칸, `plugin_bench.rs`)으로 연다.
//! - 말은 쉬운 말로: 「할 수 있는 일」, 「처음 실행할 때 확인을 받습니다」.
//! - **자료 묶음 구역**(2026-11-14, docs/71 11.10절): 목록 맨 끝의 「자료 묶음」 그룹 — 설치한 묶음과 아직 설치하지 않은 기본 묶음
//!   (`data_pack::rows`). 줄 앞 칸의 묶음 아이콘으로 플러그인 줄(빈 칸)과 구분한다. 묶음을 고르면 아래가 묶음 도구 줄([설치]·내용 보기·
//!   내보내기·자료 묶음 만들기·삭제)과 묶음 정보로 바뀐다. 우클릭: 내용 보기 · 설치 · 내보내기 · 삭제 · 자료 묶음 만들기.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, WindowExt as _, h_flex, notification::Notification, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::chrome::{self, Bar, EmptyState};
use lumi_shell::dialog_kit;
use lumi_shell::list_keys as lk;
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout::{self, IconSize};
use md_studio_scripts::{self as scripts, Manifest, Trust};

use crate::ext::data_pack::{self, PackRow};
use crate::ext::ext_prefs::{ext, update_ext};
use crate::ext::scripts_slots;
use crate::ext::scripts_ui::{self, Entry};

pub(crate) struct PluginManager {
    entries: Vec<Entry>,
    /// 고른 플러그인(폴더).
    selected: Option<PathBuf>,
    /// 접어 둔 그룹 이름.
    collapsed: BTreeSet<String>,
    /// 위 도구 줄의 찾기 칸(이름·id·설명·그룹).
    search: Entity<InputState>,
    /// 고른 플러그인의 실행 허락 상태. 열쇠 = (폴더, 정보 파일 수정 시각, 허락 기록 수) — 그대로면 지문을 다시 계산하지 않는다
    /// (줄에 마우스를 올리기만 해도 다시 그려진다).
    trust_cache: std::cell::RefCell<Option<(PathBuf, Option<std::time::SystemTime>, usize, Option<Trust>)>>,
    /// 목록 초점(목록 키 `list.*`).
    focus: FocusHandle,
    /// 목록 스크롤(키로 고른 줄이 보이게).
    list_scroll: ScrollHandle,
    /// 목록(트리)과 내용 사이 스플리터의 상태(끌어 맞춘 높이 — 세션 동안 기억).
    split: Entity<gpui_kit::component::resizable::ResizableState>,
    /// 자료 묶음 구역의 줄들(설치한 것 → 설치하지 않은 기본 묶음).
    packs: Vec<PackRow>,
    /// 고른 자료 묶음 id(고르면 `selected` 는 비운다 — 둘 중 하나만).
    pack_sel: Option<String>,
    /// 자료 묶음 구역을 접었나(플러그인 그룹의 `collapsed` 와 따로).
    packs_folded: bool,
    _subs: Vec<Subscription>,
}

/// 목록에 보이는 줄 하나(그리기·목록 키가 같은 차례를 쓴다).
enum Shown {
    /// 그룹 머리 줄(그룹 번호, 이름, 줄 번호들).
    Group(usize, String, Vec<usize>),
    /// 플러그인 줄(`entries` 번호, 그룹 아래 줄인가 — 그룹 없는 줄은 머리 없이 맨 위에).
    Plugin(usize, bool),
    /// 자료 묶음 그룹 머리(보이는 묶음 줄 번호들).
    PackGroup(Vec<usize>),
    /// 자료 묶음 줄(`packs` 번호).
    Pack(usize),
}

/// 목록 키로 고르는 줄.
#[derive(Clone, Debug, PartialEq)]
enum Sel {
    Plugin(PathBuf),
    Pack(String),
}

/// 오른쪽 도크 탭 ID.
pub(crate) const TAB: &str = "plugins";

/// 매니저 패널.
struct Handle(WeakEntity<PluginManager>);
impl Global for Handle {}

/// 매니저에서 한 일이 실패했다고 주 창 알림으로 알린다(메시지 창 기록만으로는 눈에 띄지 않는다 — 2026-11-15).
/// 창을 받지 않는 길([복사]·그룹 옮기기·[편집] 사본 만들기)에서 쓴다.
fn notify_failure(text: String, cx: &mut App) {
    crate::with_window(cx, move |window, cx| window.push_notification(Notification::warning(text), cx));
}

fn current(cx: &App) -> Option<Entity<PluginManager>> {
    cx.try_global::<Handle>().and_then(|o| o.0.upgrade())
}

/// 매니저 탭을 보인다(목록을 다시 읽는다). `select` = 고를 플러그인 폴더.
pub(crate) fn show(select: Option<&Path>, cx: &mut App) {
    // 바깥 편집기용 선언 파일(내 플러그인 폴더가 바뀌었을 수 있다 — 같으면 쓰지 않는다)
    let _ = crate::ext::plugin_package::write_dts(cx);
    let select = select.map(Path::to_path_buf);
    if let Some(v) = current(cx) {
        v.update(cx, |v, cx| {
            v.reload(cx);
            if let Some(dir) = select {
                v.show(dir, cx);
            }
        });
    }
    lumi_shell::show_tool(cx, TAB);
}

/// 자료 묶음을 설치·삭제한 뒤: 목록을 다시 읽고 그 묶음(`id`, 빈 글이면 고르지 않음)을 고른다.
pub(crate) fn show_pack(id: &str, cx: &mut App) {
    let id = id.to_string();
    if let Some(v) = current(cx) {
        v.update(cx, |v, cx| {
            v.reload(cx);
            if !id.is_empty() {
                v.pick_pack(id, cx);
            }
        });
    }
    lumi_shell::show_tool(cx, TAB);
}

/// 목록 줄 앞 아이콘(2026-11-14 사용자 「항목에 아이콘 붙이기」): 기본 플러그인은 ID별로, 그 밖(내 플러그인)은 그룹별 대표 아이콘으로,
/// 그룹도 모르면 퍼즐. 새 기본 플러그인을 넣으면 여기 표에도 한 줄 더한다(시험 `every_bundled_plugin_has_an_icon`).
pub(crate) fn plugin_icon(id: &str, group: &str) -> Lucide {
    match id {
        "blog-front-matter" => Lucide::NotebookPen,
        "cjk-spacing" => Lucide::Languages,
        "csv-table" => Lucide::Table2,
        "daily-note" => Lucide::CalendarDays,
        "doc-links-check" => Lucide::Unlink,
        "doc-stats" => Lucide::ChartColumn,
        "filename-check" => Lucide::FileCheck,
        "folder-stats" => Lucide::FolderSearch,
        "footnote-tidy" => Lucide::TextQuote,
        "front-matter-batch" => Lucide::Files,
        "heading-shift" => Lucide::Heading,
        "image-check" => Lucide::ImageOff,
        "insert-toc" => Lucide::ListTree,
        "ko-typos" => Lucide::SpellCheck,
        "link-check" => Lucide::ExternalLink,
        "link-style" => Lucide::Link,
        "list-table" => Lucide::Rows3,
        "md-to-text" => Lucide::RemoveFormatting,
        "meeting-note" => Lucide::Users,
        "punctuation-tidy" => Lucide::Quote,
        "readme-skeleton" => Lucide::BookText,
        "renumber-lists" => Lucide::ListOrdered,
        "sort-lines" => Lucide::ArrowUpDown,
        "strip-html" => Lucide::Code,
        "structure-check" => Lucide::ListChecks,
        "table-align" => Lucide::Table,
        "table-csv" => Lucide::FileSpreadsheet,
        "table-sum" => Lucide::Sigma,
        "task-collector" => Lucide::ClipboardList,
        "tidy-whitespace" => Lucide::Eraser,
        "web-clip" => Lucide::Globe,
        "weekly-report" => Lucide::Newspaper,
        "word-goal" => Lucide::Target,
        // 그룹 대표 아이콘: `groups.txt` 의 차례(정리·서식, 구조, 변환, 점검, 만들기, 통계·모으기, 일괄, 예제)와 같은 순서
        _ => match builtin_groups().iter().position(|g| *g == group) {
            Some(0) => Lucide::WandSparkles,
            Some(1) => Lucide::ListTree,
            Some(2) => Lucide::Replace,
            Some(3) => Lucide::ScanSearch,
            Some(4) => Lucide::FilePlus,
            Some(5) => Lucide::ChartColumn,
            Some(6) => Lucide::Files,
            Some(7) => Lucide::Sparkles,
            _ => Lucide::Puzzle,
        },
    }
}

/// 그 플러그인의 그룹 이름: (기본 플러그인이면 설정에 적어 둔 바꿈 →) 매니페스트 `group`. 없으면 빈 글 — 그룹 머리 없이 맨 위에 둔다.
pub(crate) fn group_of(e: &Entry, cx: &App) -> String {
    let moved = e.found.manifest.as_ref().ok().filter(|_| e.builtin).and_then(|m| {
        let key = format!("{}|", m.id.to_lowercase());
        ext(cx).scripts.groups.iter().find_map(|g| g.strip_prefix(key.as_str()).map(str::to_string))
    });
    let group = moved.unwrap_or_else(|| e.found.manifest.as_ref().map(|m| m.group.trim().to_string()).unwrap_or_default());
    group.chars().take(24).collect()
}

/// 삭제 확인 본문 문구 키: 기본 플러그인 = 숨기기, 기본 플러그인을 가리던 사본 = 사본을 지우고 원본으로, 그 밖 = 휴지통으로.
pub(crate) fn delete_body_key(e: &Entry) -> &'static str {
    if e.builtin {
        "plugmgr.hide_body"
    } else if e.shadows {
        "plugmgr.revert_body"
    } else {
        "scriptmgr.delete_body"
    }
}

/// 기본 플러그인 그룹을 보일 차례(2026-11-14 — 기본 플러그인 30여 개를 쓰임새로 묶었다). `resources/plugins-ref/groups.txt` 한 줄에 하나,
/// **마지막 줄(예제)은 맨 끝**(실제 도구와 섞이지 않게). 이 밖의 그룹은 그 사이에 처음 나온 차례로.
pub(crate) fn builtin_groups() -> Vec<&'static str> {
    group_lines().map(|(k, _)| k).collect()
}

/// `groups.txt` 줄들: (그룹 열쇠 = 머리 주석 `@group` 의 한국어 글, 영어 화면 이름).
fn group_lines() -> impl Iterator<Item = (&'static str, &'static str)> {
    include_str!("../../resources/plugins-ref/groups.txt")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.split_once('|').map_or((l, ""), |(k, en)| (k.trim(), en.trim())))
}

/// 그룹 머리·메뉴에 보일 이름. 기본 그룹은 화면 언어로(영어면 `groups.txt` 의 둘째 칸), 그 밖(사용자가 지은 그룹)은 그대로.
/// 열쇠(저장값·`@group`)는 바꾸지 않는다 — 보이는 글만.
pub(crate) fn group_label(key: &str) -> String {
    if md_studio_scripts::ui_language() != "ko"
        && let Some((_, en)) = group_lines().find(|(k, en)| *k == key && !en.is_empty())
    {
        return en.to_string();
    }
    key.to_string()
}

/// 그룹 차례 열쇠: 내 플러그인이 든 그룹이 먼저(0), 다음은 기본 그룹 차례, 모르는 그룹은 그 뒤, 마지막 기본 그룹(예제)은 맨 끝.
fn group_rank(name: &str, has_mine: bool) -> usize {
    if has_mine {
        return 0;
    }
    let order = builtin_groups();
    match order.iter().position(|g| *g == name) {
        Some(i) if i + 1 == order.len() => 1000,
        Some(i) => 1 + i,
        None => 100,
    }
}

/// 그룹(빈 이름 = 그룹 없음)들을 보일 차례로: 그룹 없는 줄이 맨 위, 나머지는 처음 나온 차례.
fn ungrouped_first(mut groups: Vec<(String, Vec<usize>)>) -> Vec<(String, Vec<usize>)> {
    if let Some(ix) = groups.iter().position(|(g, _)| g.is_empty()) {
        let none = groups.remove(ix);
        groups.insert(0, none);
    }
    groups
}

impl PluginManager {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.set_global(Handle(cx.weak_entity()));
        let entries = scripts_ui::discover_all(cx);
        let search = lumi_shell::search_input_state(t!("plugmgr.search"), window, cx);
        // 언어를 바꾸면 안내 글도 다시 건다(만들 때 한 번 넣은 글)
        lumi_shell::relocalize::track_placeholder(&search, "plugmgr.search", window, cx);
        let subs = vec![
            cx.observe_global::<scripts_ui::LastRuns>(|_, cx| cx.notify()),
            cx.subscribe(&search, |_, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        // 폴더가 곧 목록이다: 바뀌면(바깥에서 넣음·지움·저장) 다시 읽는다 — 2초마다 폴더 이름과 매니페스트 시각만 견준다
        cx.spawn(async move |this, cx| {
            let mut last = None;
            loop {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                let Ok(sig) = this.update(cx, |_, cx| scripts_ui::folder_signature(cx)) else { break };
                if last.is_some() && last.as_ref() != Some(&sig) && this.update(cx, |v, cx| v.reload(cx)).is_err() {
                    break;
                }
                last = Some(sig);
            }
        })
        .detach();
        let selected = entries.first().map(|e| e.found.dir.clone());
        // 바깥 편집기용 선언 파일(내 플러그인 폴더 `_types/sc.d.ts`)
        let _ = crate::ext::plugin_package::write_dts(cx);
        // 처음에는 기본 플러그인만 든 그룹을 접어 둔다(30여 개가 한꺼번에 펼쳐지지 않게 — 그룹 이름과 개수만 보인다). 찾기 중에는 모두 펼친다
        let collapsed = Self::builtin_only_groups(&entries, cx);
        // 자료 묶음 구역도 설치한 것이 없으면 접어 둔다(기본 묶음 이름만 들어 있다)
        let packs = data_pack::rows(cx);
        let packs_folded = packs.iter().all(|p| p.record.is_none());
        PluginManager {
            entries,
            selected,
            collapsed,
            search,
            trust_cache: Default::default(),
            focus: cx.focus_handle(),
            list_scroll: ScrollHandle::new(),
            split: cx.new(|_| gpui_kit::component::resizable::ResizableState::default()),
            packs,
            pack_sel: None,
            packs_folded,
            _subs: subs,
        }
    }

    /// 기본 플러그인만 든 그룹 이름들(처음 접어 둘 것).
    fn builtin_only_groups(entries: &[Entry], cx: &App) -> BTreeSet<String> {
        let mut mine = BTreeSet::new();
        let mut all = BTreeSet::new();
        for e in entries {
            let g = group_of(e, cx);
            if g.is_empty() {
                continue;
            }
            if !e.builtin {
                mine.insert(g.clone());
            }
            all.insert(g);
        }
        all.difference(&mine).cloned().collect()
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.entries = scripts_ui::discover_all(cx);
        self.packs = data_pack::rows(cx);
        scripts_slots::refresh(cx);
        if self.pack_sel.as_ref().is_some_and(|id| !self.packs.iter().any(|p| &p.id == id)) {
            self.pack_sel = None;
        }
        // 고른 것이 없어졌으면 첫 줄(묶음을 고른 동안은 비워 둔다)
        if self.pack_sel.is_none() && self.selected.as_ref().is_none_or(|d| !self.entries.iter().any(|e| &e.found.dir == d)) {
            self.selected = self.entries.first().map(|e| e.found.dir.clone());
        }
        cx.notify();
    }

    /// 그 폴더의 플러그인을 고른다(접힌 그룹이면 편다).
    fn show(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        if let Some(e) = self.entries.iter().find(|e| e.found.dir == dir) {
            self.collapsed.remove(&group_of(e, cx));
        }
        self.selected = Some(dir);
        self.pack_sel = None;
        cx.notify();
    }

    /// 자료 묶음을 고른다(구역을 편다).
    fn pick_pack(&mut self, id: String, cx: &mut Context<Self>) {
        self.packs_folded = false;
        self.selected = None;
        self.pack_sel = Some(id);
        cx.notify();
    }

    fn pack(&self) -> Option<&PackRow> {
        let id = self.pack_sel.as_ref()?;
        self.packs.iter().find(|p| &p.id == id)
    }

    /// 찾기 칸에 맞는 자료 묶음 줄 번호들(이름·id·설명).
    fn shown_packs(&self, cx: &App) -> Vec<usize> {
        let q = self.search.read(cx).value().trim().to_lowercase();
        (0..self.packs.len())
            .filter(|i| {
                let p = &self.packs[*i];
                let hay = format!("{} {} {}", p.name, p.id, p.description).to_lowercase();
                q.split_whitespace().all(|w| hay.contains(w))
            })
            .collect()
    }

    fn entry(&self) -> Option<&Entry> {
        let dir = self.selected.as_ref()?;
        self.entries.iter().find(|e| &e.found.dir == dir)
    }

    /// 그룹과 그 안의 줄 번호들: 그룹 없는 줄(빈 이름)이 맨 위, 그다음은 처음 나온 차례(내 플러그인 폴더의 것을 먼저 센다).
    fn groups(&self, cx: &App) -> Vec<(String, Vec<usize>)> {
        // 찾기 칸에 맞는 것만(이름·id·설명·그룹)
        let q = self.search.read(cx).value().trim().to_lowercase();
        let hit = |e: &Entry, group: &str| {
            if q.is_empty() {
                return true;
            }
            let hay = match &e.found.manifest {
                Ok(m) => format!("{} {} {} {} {} {group} {}", m.display_name(), m.base_name(), m.id, m.shown_description(), m.description, group_label(group)).to_lowercase(),
                Err(_) => e.found.dir.display().to_string().to_lowercase(),
            };
            q.split_whitespace().all(|w| hay.contains(w))
        };
        let mut out: Vec<(String, Vec<usize>)> = Vec::new();
        let mut order: Vec<usize> = (0..self.entries.len()).collect();
        order.sort_by_key(|i| self.entries[*i].builtin);
        for i in order {
            let g = group_of(&self.entries[i], cx);
            if !hit(&self.entries[i], &g) {
                continue;
            }
            match out.iter_mut().find(|(name, _)| *name == g) {
                Some((_, rows)) => rows.push(i),
                None => out.push((g, vec![i])),
            }
        }
        // 기본 그룹은 정해 둔 차례로(내 플러그인이 든 그룹은 앞에, 「예제」는 맨 끝) — 같은 열쇠끼리는 처음 나온 차례
        out.sort_by_key(|(g, rows)| group_rank(g, rows.iter().any(|i| !self.entries[*i].builtin)));
        ungrouped_first(out)
    }

    /// 이름 있는 그룹들(그룹 머리 줄이 있는 것 — 접기·시험).
    fn named_groups(&self, cx: &App) -> Vec<(String, Vec<usize>)> {
        self.groups(cx).into_iter().filter(|(g, _)| !g.is_empty()).collect()
    }

    /// 모든 그룹 이름(찾기 칸과 무관하게 — 「그룹 옮기기 ▸」 목록).
    fn all_groups(&self, cx: &App) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut order: Vec<usize> = (0..self.entries.len()).collect();
        order.sort_by_key(|i| self.entries[*i].builtin);
        for i in order {
            let g = group_of(&self.entries[i], cx);
            if !g.is_empty() && !out.contains(&g) {
                out.push(g);
            }
        }
        out
    }

    fn toggle_group(&mut self, group: String, cx: &mut Context<Self>) {
        if !self.collapsed.remove(&group) {
            self.collapsed.insert(group);
        }
        cx.notify();
    }

    /// 모두 접기(`true`)·모두 펼치기.
    fn collapse_all(&mut self, collapse: bool, cx: &mut Context<Self>) {
        self.collapsed = if collapse { self.named_groups(cx).into_iter().map(|g| g.0).collect() } else { BTreeSet::new() };
        self.packs_folded = collapse;
        cx.notify();
    }

    /// 플러그인 하나의 머리 주석 꼬리표를 고쳐 적는다(내 플러그인). 실행을 허락해 둔 것이면 새 내용으로 허락을 이어 간다.
    fn write_tag(e: &Entry, tag: &str, value: &str, cx: &mut App) -> Result<(), String> {
        let file = scripts::header_file(&e.found.dir).ok_or_else(|| t!("plugmgr.no_header"))?;
        let trusted = crate::ext::plugin_bench::is_trusted(&e.found.dir, cx);
        let text = std::fs::read_to_string(&file).map_err(|err| err.to_string())?;
        lumi_atomic::atomic_write(&file, scripts::set_header_tag(&text, tag, value).as_bytes()).map_err(|err| err.to_string())?;
        if trusted {
            crate::ext::plugin_bench::trust_now(&e.found.dir, cx);
        }
        Ok(())
    }

    /// 플러그인(줄 번호들)을 그룹 `group` 으로 옮긴다(빈 글 = 그룹에서 빼기). 내 플러그인은 머리 주석 `@group`, 기본 플러그인은 설정에.
    fn move_to_group(&mut self, rows: Vec<usize>, group: String, cx: &mut Context<Self>) {
        let group = group.trim().chars().take(24).collect::<String>();
        let mut failed = None;
        for i in rows {
            let Some(e) = self.entries.get(i).cloned() else { continue };
            let Ok(m) = &e.found.manifest else { continue };
            if e.builtin {
                let (key, id, g) = (format!("{}|", m.id.to_lowercase()), m.id.to_lowercase(), group.clone());
                // 원래 그룹으로 돌아가면 바꿈을 지운다
                let original = m.group.trim() == g;
                update_ext(cx, move |p| {
                    p.scripts.groups.retain(|x| !x.starts_with(key.as_str()));
                    if !original {
                        p.scripts.groups.push(format!("{id}|{g}"));
                    }
                });
            } else if let Err(err) = Self::write_tag(&e, "group", &group, cx) {
                failed = Some(err);
            }
        }
        if let Some(err) = failed {
            // 메시지 창 기록만으로는 보이지 않는다 — 알림으로도 알린다(2026-11-15)
            scripts_ui::log(cx, lumi_script::Level::Error, err.clone());
            notify_failure(t!("scriptmgr.save_error", error = err), cx);
        }
        self.collapsed.remove(&group);
        self.reload(cx);
    }

    /// 새 그룹 이름을 묻고 그 플러그인들을 옮긴다(`title` = 창 제목 문구 키, `initial` = 처음 글).
    fn ask_group(&mut self, rows: Vec<usize>, title: &'static str, initial: String, window: &mut Window, cx: &mut Context<Self>) {
        let weak = cx.weak_entity();
        crate::name_dialog::open(
            move || t!(title).into(),
            initial,
            false,
            std::rc::Rc::new(move |name: String, _: &mut Window, cx: &mut App| {
                if name.trim().is_empty() {
                    return Err(t!("plugmgr.group_empty"));
                }
                let rows = rows.clone();
                let _ = weak.update(cx, |v, cx| v.move_to_group(rows, name, cx));
                Ok(())
            }),
            window,
            cx,
        );
    }

    /// 플러그인의 이름을 바꾼다(머리 주석 `@name`). 기본 플러그인은 같은 id 의 사본을 만들어 사본의 이름을 고친다.
    fn ask_rename(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = self.entries.get(i).cloned() else { return };
        let Ok(m) = &e.found.manifest else { return };
        let weak = cx.weak_entity();
        crate::name_dialog::open(
            || t!("plugmgr.rename_title").into(),
            m.display_name().to_string(),
            false,
            std::rc::Rc::new(move |name: String, _: &mut Window, cx: &mut App| {
                if name.trim().is_empty() {
                    return Err(t!("plugmgr.name_empty"));
                }
                let target = Self::writable(&e, cx)?;
                // 지금 화면 언어의 이름이 따로 있으면(`@name:en`) 그것을 고친다 — 보이는 이름이 바뀌어야 한다
                let lang = md_studio_scripts::ui_language();
                let tag = match target.found.manifest.as_ref().ok().and_then(|m| m.local_in(&lang)) {
                    Some(l) if !l.name.trim().is_empty() => format!("name:{lang}"),
                    _ => "name".to_string(),
                };
                Self::write_tag(&target, &tag, &name, cx)?;
                let dir = target.found.dir.clone();
                let _ = weak.update(cx, |v, cx| {
                    v.reload(cx);
                    v.show(dir, cx);
                });
                Ok(())
            }),
            window,
            cx,
        );
    }

    /// 고쳐 쓸 플러그인: 내 플러그인은 그대로, 기본 플러그인은 같은 id 의 사본을 만들어 그것(`scripts_ui::override_copy`).
    fn writable(e: &Entry, cx: &mut App) -> Result<Entry, String> {
        if !e.builtin {
            return Ok(e.clone());
        }
        let dir = scripts_ui::override_copy(e, cx)?;
        let manifest = scripts::load_manifest(&dir);
        Ok(Entry { found: scripts::Found { dir, manifest }, builtin: false, shadows: true })
    }

    /// [편집]: 시작 파일을 코드 탭으로 연다. 기본 플러그인은 먼저 같은 id 의 사본을 내 플러그인 폴더에 만들고 그 사본을 연다.
    fn edit_entry(&mut self, e: &Entry, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dir) = self.edit_target(e, cx) else { return };
        crate::ext::plugin_bench::open_code(&dir, window, cx);
    }

    /// [편집]이 열 폴더(사본을 만들었으면 목록을 다시 읽고 사본을 고른다).
    fn edit_target(&mut self, e: &Entry, cx: &mut Context<Self>) -> Option<PathBuf> {
        if !e.builtin {
            return Some(e.found.dir.clone());
        }
        // 사본을 만들지 못하면(쓰기 권한·디스크) 아무 일도 없던 것처럼 보이지 않게 알린다(2026-11-15)
        let dir = match Self::writable(e, cx) {
            Ok(copy) => copy.found.dir,
            Err(err) => {
                notify_failure(t!("scriptmgr.copy_error", error = err), cx);
                return None;
            }
        };
        self.reload(cx);
        self.show(dir.clone(), cx);
        Some(dir)
    }

    /// 플러그인 줄(`i`)의 문맥 메뉴: 실행 · 편집 | 이름 바꾸기 · 복사 · 그룹 옮기기 ▸ | 폴더 열기 · 삭제.
    /// 문맥 메뉴 끝의 「모두 접기 · 모두 펼치기」(트리의 접기/펼치기는 도구 줄 단추가 아니라 오른쪽 누르기 — 모든 화면 같은 방식).
    /// 그 뒤에 「숨긴 기본 플러그인 다시 보이기」 — 숨긴 것이 있을 때만(없으면 항목을 숨긴다). 폴더를 읽으므로 메뉴를 열 때만 센다.
    fn fold_items(menu: PopupMenu, weak: WeakEntity<Self>, cx: &App) -> PopupMenu {
        let any_hidden = scripts_ui::hidden_count(cx) > 0;
        let (w1, w2, w3) = (weak.clone(), weak.clone(), weak);
        menu.separator()
            .item(PopupMenuItem::new(t!("plugmgr.collapse_all")).on_click(move |_, _, cx| {
                let _ = w1.update(cx, |v, cx| v.collapse_all(true, cx));
            }))
            .item(PopupMenuItem::new(t!("plugmgr.expand_all")).on_click(move |_, _, cx| {
                let _ = w2.update(cx, |v, cx| v.collapse_all(false, cx));
            }))
            .when(any_hidden, |m| {
                m.separator().item(PopupMenuItem::new(t!("plugmgr.unhide")).on_click(move |_, _, cx| {
                    let _ = w3.update(cx, |v, cx| v.unhide(cx));
                }))
            })
    }

    fn row_menu(menu: PopupMenu, e: Entry, i: usize, weak: WeakEntity<Self>, groups: Vec<String>, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
        let ok = e.found.manifest.is_ok();
        let dir = e.found.dir.clone();
        let (w_run, w_ren, w_copy, w_del, w_grp, w_code) = (weak.clone(), weak.clone(), weak.clone(), weak.clone(), weak.clone(), weak.clone());
        let e_code = e.clone();
        let d_export = dir.clone();
        let d_folder = if scripts::is_single(&dir) { dir.parent().map(Path::to_path_buf).unwrap_or(dir.clone()) } else { dir.clone() };
        let pick = move |w: &WeakEntity<Self>, cx: &mut App| {
            let d = dir.clone();
            let _ = w.update(cx, |v, cx| v.show(d, cx));
        };
        let (p1, p2, p3, p4) = (pick.clone(), pick.clone(), pick.clone(), pick.clone());
        menu.item(PopupMenuItem::new(t!("scriptmgr.run")).disabled(!ok).on_click(move |_, window, cx| {
            p1(&w_run, cx);
            let _ = w_run.update(cx, |v, cx| v.run(None, window, cx));
        }))
        .item(PopupMenuItem::new(t!("plugmgr.code_edit")).on_click(move |_, window, cx| {
            let e = e_code.clone();
            let _ = w_code.update(cx, |v, cx| v.edit_entry(&e, window, cx));
        }))
        .separator()
        // 해당 없는 항목은 숨긴다(읽지 못한 플러그인은 이름을 바꿀 수 없다)
        .when(ok, |m| {
            m.item(PopupMenuItem::new(t!("plugmgr.rename")).on_click(move |_, window, cx| {
                p2(&w_ren, cx);
                let _ = w_ren.update(cx, |v, cx| v.ask_rename(i, window, cx));
            }))
        })
        .item(PopupMenuItem::new(t!("plug.copy_menu")).disabled(!ok).on_click(move |_, _, cx| {
            p3(&w_copy, cx);
            let _ = w_copy.update(cx, |v, cx| v.copy(cx));
        }))
        .item(PopupMenuItem::new(t!("plugpkg.export_menu")).disabled(!ok).on_click(move |_, window, cx| {
            crate::ext::plugin_package::export_with_dialog(d_export.clone(), window, cx);
        }))
        .submenu(t!("plugmgr.move_group"), window, cx, move |mut sub, _, _| {
            for g in groups.clone() {
                let w = w_grp.clone();
                sub = sub.item(PopupMenuItem::new(group_label(&g)).on_click(move |_, _, cx| {
                    let g = g.clone();
                    let _ = w.update(cx, |v, cx| v.move_to_group(vec![i], g, cx));
                }));
            }
            let (w_new, w_out) = (w_grp.clone(), w_grp.clone());
            sub.separator()
                .item(PopupMenuItem::new(t!("plugmgr.new_group")).on_click(move |_, window, cx| {
                    let _ = w_new.update(cx, |v, cx| v.ask_group(vec![i], "plugmgr.new_group_title", String::new(), window, cx));
                }))
                .item(PopupMenuItem::new(t!("plugmgr.leave_group")).on_click(move |_, _, cx| {
                    let _ = w_out.update(cx, |v, cx| v.move_to_group(vec![i], String::new(), cx));
                }))
        })
        .separator()
        .item(PopupMenuItem::new(t!("scripts.open_folder")).on_click(move |_, _, cx| cx.open_with_system(&d_folder)))
        .item(PopupMenuItem::new(t!("scriptmgr.delete")).on_click(move |_, window, cx| {
            p4(&w_del, cx);
            let _ = w_del.update(cx, |v, cx| v.delete(window, cx));
        }))
    }

    /// 고른 플러그인을 지금 문서에 실행한다(결과는 「최근 실행」에).
    fn run(&mut self, op: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.entry().cloned() else { return };
        // 읽지 못한 플러그인(깨진 머리 주석)은 실행할 수 없다 — 이유를 알린다(2026-11-15, 전에는 눌러도 아무 일이 없었다)
        let m = match entry.found.manifest.clone() {
            Ok(m) => m,
            Err(err) => {
                window.push_notification(Notification::warning(t!("plug.broken", error = err)), cx);
                return;
            }
        };
        let Some(op) = op.or_else(|| m.operations.first().map(|o| o.name.clone())) else {
            window.push_notification(Notification::warning(t!("scriptmgr.no_ops")), cx);
            return;
        };
        if !crate::area::has_docs(cx) {
            window.push_notification(Notification::info(t!("script.slot.need_doc")), cx);
            return;
        }
        scripts_ui::request_run(entry, m, op, window, cx);
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        let Some(e) = self.entry().cloned() else { return };
        match scripts_ui::copy_to_mine(&e.found.dir, cx) {
            Ok(dir) => {
                self.entries = scripts_ui::discover_all(cx);
                self.show(dir, cx);
            }
            // 실패는 메시지 창 기록(`copy_to_mine`)에 더해 알림으로(2026-11-15, 전에는 [복사]를 눌러도 아무 일이 없었다)
            Err(err) => notify_failure(t!("scriptmgr.copy_error", error = err), cx),
        }
        cx.notify();
    }

    /// 삭제(확인을 받는다). 무엇을 하는지는 경우마다 다르다([`delete_body_key`]).
    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = self.entry().cloned() else { return };
        let name = e.found.manifest.as_ref().map(|m| m.display_name().to_string()).unwrap_or_else(|_| e.found.dir.display().to_string());
        let body = delete_body_key(&e);
        let weak = cx.weak_entity();
        lumi_shell::confirm::open_destructive(
            "HelpScripts",
            window,
            cx,
            move |alert, _, _| alert.title(t!("scriptmgr.delete_title")).description(t!(body, name = name.clone())),
            || t!("scriptmgr.delete_ok").into(),
            move |_, cx| {
                let _ = weak.update(cx, |v, cx| v.delete_now(&e, cx));
            },
        );
    }

    /// 우클릭 메뉴 > 숨긴 기본 플러그인 다시 보이기.
    fn unhide(&mut self, cx: &mut Context<Self>) {
        scripts_ui::unhide_builtins(cx);
        self.reload(cx);
    }

    /// 확인 뒤의 삭제:기본 플러그인은 숨기고, 내 플러그인(사본 포함)은 휴지통으로. 사본을 지우면 원본이 다시 보이고 골라진다.
    fn delete_now(&mut self, e: &Entry, cx: &mut Context<Self>) {
        let id = e.found.manifest.as_ref().ok().map(|m| m.id.clone());
        if e.builtin {
            if let Some(id) = &id {
                scripts_ui::hide_builtin(id, cx);
            }
        } else {
            scripts_ui::delete_plugin(e, cx);
        }
        self.selected = None;
        self.reload(cx);
        // 사본을 지웠으면 다시 보이는 원본을 고른다
        if e.shadows
            && let Some(dir) = self.entries.iter().find(|x| x.builtin && x.found.manifest.as_ref().ok().map(|m| &m.id) == id.as_ref()).map(|x| x.found.dir.clone())
        {
            self.show(dir, cx);
        }
    }

    /// 그룹 머리 줄: ▾/▸ 이름 (개수).
    fn render_group(&self, k: usize, name: &str, rows: &[usize], cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let row_h = layout::row_h(cx);
        let open = !self.collapsed.contains(name);
        let group = name.to_string();
        let count = rows.len();
        let (weak, rows, g_ren) = (cx.weak_entity(), rows.to_vec(), name.to_string());
        h_flex()
            .id(("plugmgr-group", k))
            // 목차·탐색기 트리와 같은 줄: 높이 row_h, UI 글씨·보통 굵기(탐색기 폴더 줄과 같다), 화살표 칸 = 작은 아이콘 폭
            .h(row_h)
            .pl(layout::gap_icon(cx))
            .pr_2()
            .gap_1()
            .items_center()
            .text_ui()
            .cursor_pointer()
            .hover(|d| d.bg(theme.list_hover))
            .child(chrome::icon(if open { Lucide::ChevronDown } else { Lucide::ChevronRight }, IconSize::Small, cx).text_color(theme.muted_foreground))
            .child(div().flex_1().min_w_0().truncate().child(group_label(name)))
            .child(div().flex_none().text_small().text_color(theme.muted_foreground).child(count.to_string()))
            .on_click(cx.listener(move |v, _, _, cx| v.toggle_group(group.clone(), cx)))
            // 그룹 관리: 이름 바꾸기(그 그룹의 플러그인을 모두 새 이름의 그룹으로) · 그룹 풀기(모두 그룹에서 뺀다)
            .context_menu(move |menu, _, cx| {
                let (w1, w2, r1, r2, g) = (weak.clone(), weak.clone(), rows.clone(), rows.clone(), g_ren.clone());
                let menu = menu.item(PopupMenuItem::new(t!("plugmgr.rename_group")).on_click(move |_, window, cx| {
                    let (rows, g) = (r1.clone(), g.clone());
                    let _ = w1.update(cx, |v, cx| v.ask_group(rows, "plugmgr.rename_group_title", g, window, cx));
                }))
                .item(PopupMenuItem::new(t!("plugmgr.dissolve_group")).on_click(move |_, _, cx| {
                    let rows = r2.clone();
                    let _ = w2.update(cx, |v, cx| v.move_to_group(rows, String::new(), cx));
                }));
                Self::fold_items(menu, weak.clone(), cx)
            })
            .into_any_element()
    }

    /// 플러그인 한 줄: 이름. 그룹 아래 줄(`nested`)은 한 단 들여 쓰고, 그룹 없는 줄은 그룹 이름과 같은 자리에서 시작한다.
    /// 켜기·끄기 스위치는 두지 않는다(2026-11-11 사용자 결정 — 폴더에 있으면 쓰는 것).
    fn render_row(&self, i: usize, nested: bool, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let e = &self.entries[i];
        let dir = e.found.dir.clone();
        let active = self.selected.as_ref() == Some(&dir);
        let row_h = layout::row_h(cx);
        // 들여쓰기 한 단 = 화살표 칸 폭(목차와 같다)
        let slot = IconSize::Small.px(cx);
        let focused = self.focus.is_focused(window);
        let (label, id) = match &e.found.manifest {
            Ok(m) => (m.display_name().to_string(), Some(m.id.clone())),
            Err(_) => (format!("⚠ {}", dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()), None),
        };
        let off = id.as_ref().is_some_and(|id| scripts_ui::is_disabled(id, cx));
        let broken = e.found.manifest.is_err();
        let row_icon = if broken { Lucide::TriangleAlert } else { plugin_icon(id.as_deref().unwrap_or_default(), &group_of(e, cx)) };
        let sel = id.unwrap_or_default();
        // 줄 오른쪽의 [삭제](모든 줄 — 기본 플러그인은 숨기기). 마우스를 올리거나 고른 줄에 보인다
        let d2 = dir.clone();
        let trash = div().flex_none().when(!active, |d| d.invisible().group_hover("plugmgr-row", |d| d.visible())).child(
            chrome::icon_button(("plugmgr-row-del", i), Lucide::Trash, IconSize::Small, cx).tooltip(t!("scriptmgr.delete")).on_click(cx.listener(move |v, _, window, cx| {
                cx.stop_propagation();
                v.show(d2.clone(), cx);
                v.delete(window, cx);
            })),
        );
        h_flex()
            .id(("plugmgr-row", i))
            .group("plugmgr-row")
            .debug_selector(move || format!("plugmgr-row-{sel}"))
            .h(row_h)
            .pl(if nested { layout::gap_icon(cx) + slot } else { layout::gap_icon(cx) })
            .pr_2()
            .gap_1()
            .items_center()
            .text_ui()
            .cursor_pointer()
            .when_some(chrome::row_bg(active, focused, cx), |d, bg| d.bg(bg))
            .when(!active, |d| d.hover(|d| d.bg(theme.list_hover)))
            .child(div().flex_none().size(slot))
            .child(chrome::icon(row_icon, IconSize::Small, cx).flex_none().text_color(if off || broken { theme.muted_foreground } else { theme.foreground }))
            .child(div().flex_1().min_w_0().truncate().when(off, |d| d.text_color(theme.muted_foreground)).when(active, |d| d.font_weight(FontWeight::SEMIBOLD)).child(label))
            .child(trash)
            .on_click(cx.listener(move |v, _, window, cx| {
                v.focus.focus(window, cx);
                v.show(dir.clone(), cx);
            }))
            .context_menu({
                let weak = cx.weak_entity();
                move |menu, window, cx| {
                    let Some(v) = weak.upgrade() else { return menu };
                    let (entry, groups) = {
                        let v = v.read(cx);
                        (v.entries.get(i).cloned(), v.all_groups(cx))
                    };
                    match entry {
                        Some(e) => Self::fold_items(Self::row_menu(menu, e, i, weak.clone(), groups, window, cx), weak.clone(), cx),
                        None => menu,
                    }
                }
            })
            .into_any_element()
    }

    /// 자료 묶음 그룹 머리 줄: ▾/▸ 자료 묶음 (개수). 우클릭 = 자료 묶음 만들기... + 접기·펼치기.
    fn render_pack_group(&self, count: usize, searching: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let open = searching || !self.packs_folded;
        let weak = cx.weak_entity();
        h_flex()
            .id("plugmgr-packs")
            .debug_selector(|| "plugmgr-packs".into())
            .h(layout::row_h(cx))
            .pl(layout::gap_icon(cx))
            .pr_2()
            .gap_1()
            .items_center()
            .text_ui()
            .cursor_pointer()
            .hover(|d| d.bg(theme.list_hover))
            .child(chrome::icon(if open { Lucide::ChevronDown } else { Lucide::ChevronRight }, IconSize::Small, cx).text_color(theme.muted_foreground))
            .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(t!("pack.group")))
            .child(div().flex_none().text_small().text_color(theme.muted_foreground).child(count.to_string()))
            .on_click(cx.listener(|v, _, _, cx| {
                v.packs_folded = !v.packs_folded;
                cx.notify();
            }))
            .context_menu(move |menu, _, cx| {
                let menu = menu.item(PopupMenuItem::new(t!("pack.new")).on_click(|_, window, cx| crate::ext::data_pack_new::open(window, cx)));
                Self::fold_items(menu, weak.clone(), cx)
            })
            .into_any_element()
    }

    /// 자료 묶음 한 줄: [묶음 아이콘] 이름 (설치 안 됨). 그룹 아래 줄처럼 한 단 들여 쓴다.
    fn render_pack_row(&self, i: usize, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let row = &self.packs[i];
        let id = row.id.clone();
        let active = self.pack_sel.as_ref() == Some(&id);
        let slot = IconSize::Small.px(cx);
        let focused = self.focus.is_focused(window);
        let installed = row.record.is_some();
        let sel = id.clone();
        h_flex()
            .id(("plugmgr-pack", i))
            .debug_selector(move || format!("plugmgr-pack-{sel}"))
            .h(layout::row_h(cx))
            .pl(layout::gap_icon(cx) + slot)
            .pr_2()
            .gap_1()
            .items_center()
            .text_ui()
            .cursor_pointer()
            .when_some(chrome::row_bg(active, focused, cx), |d, bg| d.bg(bg))
            .when(!active, |d| d.hover(|d| d.bg(theme.list_hover)))
            .child(div().flex_none().size(slot).child(chrome::icon(Lucide::Package, IconSize::Small, cx).text_color(theme.muted_foreground)))
            .child(div().flex_1().min_w_0().truncate().when(!installed, |d| d.text_color(theme.muted_foreground)).child(row.name.clone()))
            .when(!installed, |d| d.child(div().flex_none().text_small().text_color(theme.muted_foreground).child(t!("pack.not_installed"))))
            .on_click(cx.listener(move |v, _, window, cx| {
                v.focus.focus(window, cx);
                v.pick_pack(id.clone(), cx);
            }))
            .context_menu({
                let weak = cx.weak_entity();
                move |menu, _, cx| {
                    let Some(v) = weak.upgrade() else { return menu };
                    let Some(row) = v.read(cx).packs.get(i).cloned() else { return menu };
                    Self::fold_items(Self::pack_menu(menu, row), weak.clone(), cx)
                }
            })
            .into_any_element()
    }

    /// 자료 묶음 줄 메뉴: 내용 보기 · 설치(또는 다시 설치) · 내보내기... | 삭제 | 자료 묶음 만들기...
    fn pack_menu(menu: PopupMenu, row: PackRow) -> PopupMenu {
        let (r1, r2, r3) = (row.clone(), row.clone(), row.clone());
        let installed = row.record.is_some();
        let can_install = row.bundled.is_some();
        let id = row.id.clone();
        menu.item(PopupMenuItem::new(t!("pack.contents")).on_click(move |_, window, cx| data_pack::show_contents(r1.clone(), window, cx)))
            .when(can_install, |m| {
                m.item(PopupMenuItem::new(t!(if installed { "pack.reinstall_btn" } else { "pack.install_btn" })).on_click(move |_, window, cx| Self::install_bundled(&r2, window, cx)))
            })
            .item(PopupMenuItem::new(t!("plugpkg.export_menu")).on_click(move |_, window, cx| Self::export_pack(&r3, window, cx)))
            .when(installed, |m| {
                m.separator().item(PopupMenuItem::new(t!("scriptmgr.delete")).on_click(move |_, window, cx| data_pack::remove(&id, window, cx)))
            })
            .separator()
            .item(PopupMenuItem::new(t!("pack.new")).on_click(|_, window, cx| crate::ext::data_pack_new::open(window, cx)))
    }

    fn install_bundled(row: &PackRow, window: &mut Window, cx: &mut App) {
        if let Some(p) = row.bundled.clone() {
            data_pack::confirm(data_pack::Source::Bundled, p, window, cx);
        }
    }

    fn export_pack(row: &PackRow, window: &mut Window, cx: &mut App) {
        match data_pack::pack_of(row, cx) {
            Ok(p) => data_pack::export_with_dialog(p, window, cx),
            Err(e) => lumi_shell::msgbox::quick::show_error(t!("pack.export_title"), t!("plugpkg.export_error", error = e), window, cx),
        }
    }

    /// 묶음 도구 줄: [설치](설치하지 않은 기본 묶음) · 내용 보기 · 내보내기 · 자료 묶음 만들기 · 삭제(설치한 것).
    fn render_pack_toolbar(&self, row: &PackRow, cx: &mut Context<Self>) -> AnyElement {
        let icon = |id: &'static str, icon: Lucide, tip: String, cx: &App| chrome::icon_button(id, icon, IconSize::Medium, cx).tooltip(tip);
        let installed = row.record.is_some();
        let (r1, r2, r3) = (row.clone(), row.clone(), row.clone());
        let id = row.id.clone();
        chrome::panel_toolbar(Bar::Side, cx)
            .id("plugmgr-pack-toolbar")
            .when(row.bundled.is_some(), |d| {
                let chip = chrome::chip("plugmgr-pack-install").icon(Lucide::Download).label(t!(if installed { "pack.reinstall_btn" } else { "pack.install_btn" }));
                let chip = if installed { chip.outline() } else { chip.primary() };
                d.child(chip.build(cx).on_click(move |_, window, cx| Self::install_bundled(&r1, window, cx)))
            })
            .child(icon("plugmgr-pack-contents", Lucide::Eye, t!("pack.contents"), cx).on_click(move |_, window, cx| data_pack::show_contents(r2.clone(), window, cx)))
            .child(icon("plugmgr-pack-export", Lucide::FileArchive, t!("plugpkg.export_menu"), cx).on_click(move |_, window, cx| Self::export_pack(&r3, window, cx)))
            .child(icon("plugmgr-pack-new", Lucide::PackagePlus, t!("pack.new"), cx).on_click(|_, window, cx| crate::ext::data_pack_new::open(window, cx)))
            .when(installed, |d| d.child(icon("plugmgr-pack-delete", Lucide::Trash, t!("scriptmgr.delete"), cx).on_click(move |_, window, cx| data_pack::remove(&id, window, cx))))
            .into_any_element()
    }

    /// 고른 묶음의 정보(마크다운).
    fn render_pack_info(&self, row: &PackRow) -> AnyElement {
        let view_id = SharedString::from(format!("plugmgr-pack-md-{}", row.id));
        div().id("plugmgr-pack-info").size_full().overflow_y_scrollbar().px_3().py_2().child(TextView::markdown(view_id, data_pack::info_markdown(row)).selectable(true)).into_any_element()
    }

    /// 도구 줄: [▶ 실행] 다른 동작 · 편집 · 복사 · 비밀값 · 폴더 · 삭제
    fn render_toolbar(&self, busy: bool, cx: &mut Context<Self>) -> AnyElement {
        let entry = self.entry().cloned();
        let manifest = entry.as_ref().and_then(|e| e.found.manifest.as_ref().ok()).cloned();
        let dir = entry.as_ref().map(|e| e.found.dir.clone());
        let off = manifest.as_ref().is_some_and(|m| scripts_ui::is_disabled(&m.id, cx));
        let run: AnyElement = if busy {
            chrome::chip("plugmgr-stop").icon(Lucide::CircleStop).label(t!("scriptmgr.stop")).outline().build(cx).on_click(|_, _, cx| scripts_ui::stop(cx)).into_any_element()
        } else {
            chrome::chip("plugmgr-run")
                .primary()
                .icon(Lucide::Play)
                .label(t!("scriptmgr.run"))
                .build(cx)
                .tooltip(t!("plugmgr.run_tip"))
                .disabled(off || manifest.is_none())
                .on_click(cx.listener(|v, _, window, cx| v.run(None, window, cx)))
                .into_any_element()
        };
        let more_ops: Vec<(String, String)> =
            manifest.as_ref().map(|m| m.operations.iter().skip(1).map(|o| (o.name.clone(), if o.title.is_empty() { o.name.clone() } else { o.title.clone() })).collect()).unwrap_or_default();
        let weak = cx.weak_entity();
        let icon = |id: &'static str, icon: Lucide, tip: String, cx: &App| chrome::icon_button(id, icon, IconSize::Medium, cx).tooltip(tip);
        let has_secrets = manifest.as_ref().is_some_and(|m| !m.secrets.is_empty());
        // 폴더 열기: 파일 하나짜리는 그 파일이 든 폴더
        let d_folder = dir.clone().map(|d| if scripts::is_single(&d) { d.parent().map(Path::to_path_buf).unwrap_or(d) } else { d }).unwrap_or_else(|| scripts_ui::folder(cx));
        let e_code = entry.clone();
        chrome::panel_toolbar(Bar::Side, cx)
            .id("plugmgr-toolbar")
            .child(run)
            .when(!more_ops.is_empty(), |d| {
                let w = weak.clone();
                d.child(chrome::chip("plugmgr-ops").label(t!("plugmgr.other_ops")).dropdown(true).build(cx).disabled(off || busy).dropdown_menu(move |mut menu, _, _| {
                    for (op, title) in more_ops.clone() {
                        let w = w.clone();
                        menu = menu.item(PopupMenuItem::new(title).on_click(move |_, window, cx| {
                            let op = op.clone();
                            let _ = w.update(cx, |v, cx| v.run(Some(op), window, cx));
                        }));
                    }
                    menu
                }))
            })
            .child(
                // 기본 플러그인은 같은 id 의 사본을 만들어 그것을 연다
                icon("plugmgr-code", Lucide::Pencil, t!("plugmgr.code_edit"), cx).disabled(e_code.is_none()).on_click(cx.listener(move |v, _, window, cx| {
                    if let Some(e) = &e_code {
                        v.edit_entry(e, window, cx);
                    }
                })),
            )
            .when(manifest.is_some(), |d| d.child(icon("plugmgr-copy", Lucide::Copy, t!("plug.copy_menu"), cx).on_click(cx.listener(|v, _, _, cx| v.copy(cx)))))
            .when_some(dir.clone().filter(|_| manifest.is_some()), |d, dir| {
                d.child(icon("plugmgr-export", Lucide::FileArchive, t!("plugpkg.export_menu"), cx).on_click(move |_, window, cx| {
                    crate::ext::plugin_package::export_with_dialog(dir.clone(), window, cx);
                }))
            })
            .when(has_secrets, |d| {
                let m = manifest.clone();
                d.child(icon("plugmgr-secrets", Lucide::KeyRound, t!("scriptmgr.secrets_btn"), cx).on_click(move |_, window, cx| {
                    if let Some(m) = m.clone() {
                        scripts_ui::open_secrets(m, None, window, cx);
                    }
                }))
            })
            .child(icon("plugmgr-folder", Lucide::FolderOpen, t!("scripts.open_folder"), cx).disabled(dir.is_none()).on_click(move |_, _, cx| cx.open_with_system(&d_folder)))
            .when(entry.is_some(), |d| d.child(icon("plugmgr-delete", Lucide::Trash, t!("scriptmgr.delete"), cx).on_click(cx.listener(|v, _, window, cx| v.delete(window, cx)))))
            .into_any_element()
    }

    /// 위 도구 줄: [찾기 칸] · 새로 만들기 · AI 로 만들기 · 내 플러그인 폴더 열기
    fn render_top(&self, cx: &mut Context<Self>) -> AnyElement {
        let icon = |id: &'static str, icon: Lucide, tip: String, cx: &App| chrome::icon_button(id, icon, IconSize::Medium, cx).tooltip(tip);
        let my_folder = scripts_ui::folder(cx);
        // 내 플러그인 폴더 열기(항목 하나뿐이던 ⋯ 메뉴 대신 바로 여는 버튼, 2026-11-13 사용자)
        let my_folder_btn = icon("plugmgr-my-folder", Lucide::FolderTree, t!("plugmgr.my_folder"), cx).on_click(move |_, _, cx| {
            let _ = std::fs::create_dir_all(&my_folder);
            cx.open_with_system(&my_folder);
        });
        chrome::panel_toolbar(Bar::Side, cx)
            .id("plugmgr-top")
            .child(div().flex_1().min_w_0().child(lumi_shell::SearchInput::new("plugmgr-search", &self.search).drives_list()))
            .child(icon("plugmgr-new", Lucide::Plus, t!("plug.new_tip"), cx).on_click(|_, window, cx| scripts_ui::new_plugin(window, cx)))
            .child(icon("plugmgr-ai", Lucide::Sparkles, t!("plug.ai_new_tip"), cx).on_click(|_, window, cx| {
                // AI 채팅(같은 도구 창의 옆 탭)에서 만든다
                window.dispatch_action(Box::new(scripts_slots::AiNewScript), cx);
            }))
            // .lumiplugin 설치(열기 창 — 끌어 놓기·탐색기에서 열기도 같은 확인으로 간다)
            .child(icon("plugmgr-install", Lucide::Download, t!("plugpkg.install_tip"), cx).on_click(|_, window, cx| crate::ext::plugin_package::pick_and_install(window, cx)))
            // 예제 문서(기본 플러그인을 시험해 볼 어지럽힌 문서 묶음 — 사본을 설정 폴더에 풀고 탐색기에 연다)
            .child(icon("plugmgr-samples", Lucide::FileText, t!("plugsamples.tip"), cx).debug_selector(|| "plugmgr-samples".to_string()).on_click(|_, window, cx| crate::ext::plugin_samples::open(window, cx)))
            .child(my_folder_btn)
            .into_any_element()
    }

    /// 실행 허락 상태(캐시 — `trust_cache`).
    fn trust_of(&self, dir: &Path, id: &str, cx: &App) -> Option<Trust> {
        let stamp = scripts::header_file(dir).or_else(|| Some(dir.join("manifest.json"))).and_then(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok());
        let trusted = ext(cx).scripts.trusted;
        let key = (dir.to_path_buf(), stamp, trusted.len());
        if let Some((d, s, n, t)) = self.trust_cache.borrow().as_ref()
            && (d, s, n) == (&key.0, &key.1, &key.2)
        {
            return *t;
        }
        let t = scripts::fingerprint(dir).map(|sha| scripts::trust_state(&trusted, id, &sha)).ok();
        *self.trust_cache.borrow_mut() = Some((key.0, key.1, key.2, t));
        t
    }

    /// 고른 플러그인의 정보(마크다운).
    fn render_info(&self, e: &Entry, m: &Manifest, cx: &mut Context<Self>) -> AnyElement {
        let builtin = e.builtin;
        let dir = e.found.dir.clone();
        let ask = (!builtin)
            .then(|| self.trust_of(&dir, &m.id, cx))
            .flatten()
            .and_then(|t| match t {
                Trust::Trusted => None,
                Trust::Changed => Some(t!("plug.ask_changed")),
                _ => Some(t!("plug.ask_first")),
            });
        let slot = scripts_slots::slot_of(&m.id, cx);
        let facts = InfoFacts {
            description: m.shown_description().to_string(),
            can: scripts_ui::perm_badges(m).into_iter().map(|(text, tone)| (text, matches!(tone, chrome::Tone::Warning))).collect(),
            network: (!m.network.is_empty()).then(|| scripts_ui::network_text(m)),
            name: m.display_name().to_string(),
            key: scripts_ui::key_hint(&m.id, cx),
            slot: slot.map(|i| i + 1),
            off: scripts_ui::is_disabled(&m.id, cx),
            ask,
            last: scripts_ui::last_run(&m.id, cx),
        };
        let title = if m.version.is_empty() { format!("## {}", facts.name) } else { format!("## {} `{}`", facts.name, m.version) };
        let md = format!("{title}\n\n{}", info_markdown(&facts));
        // 플러그인마다 다른 뷰 상태(고른 것을 바꾸면 스크롤·선택이 새로)
        let view_id = SharedString::from(format!("plugmgr-md-{}", m.id));
        div().id("plugmgr-info").size_full().overflow_y_scrollbar().px_3().py_2().child(TextView::markdown(view_id, md).selectable(true)).into_any_element()
    }
}

/// 정보 칸에 보일 것들(마크다운으로 엮기 전).
#[derive(Clone, Debug, Default)]
pub(crate) struct InfoFacts {
    pub description: String,
    /// 할 수 있는 일(글, 조심할 것인가).
    pub can: Vec<(String, bool)>,
    /// 접속할 곳(인터넷 접속이 있을 때).
    pub network: Option<String>,
    pub name: String,
    /// 묶은 단축키.
    pub key: Option<String>,
    /// 단축키 칸 번호(1부터).
    pub slot: Option<usize>,
    pub off: bool,
    /// 실행 확인 안내.
    pub ask: Option<String>,
    /// 최근 실행(성공했나, `시각  요약`).
    pub last: Option<(bool, String)>,
}

/// 줄 안 코드로 쓸 글(백틱을 뺀다).
fn code(text: &str) -> String {
    format!("`{}`", text.replace('`', "'"))
}

/// 정보 칸 마크다운: 설명 → 할 수 있는 일 → 실행하는 법 → 최근 실행.
pub(crate) fn info_markdown(f: &InfoFacts) -> String {
    let mut out = String::new();
    let mut para = |text: String| {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(text.trim_end());
    };
    if !f.description.trim().is_empty() {
        para(f.description.trim().to_string());
    }
    if f.off {
        para(format!("> {}", t!("plugmgr.md_off")));
    }
    if !f.can.is_empty() {
        let mut s = format!("### {}\n", t!("plug.can"));
        for (text, warn) in &f.can {
            // 조심할 것(인터넷·비밀값·앱 명령·자동 실행)은 굵게
            s.push_str(&if *warn { format!("\n- **{text}**") } else { format!("\n- {text}") });
        }
        if let Some(net) = &f.network {
            s.push_str(&format!("\n- {}", t!("plugmgr.md_network", hosts = code(net))));
        }
        para(s);
    }
    let mut how = format!("### {}\n", t!("plugmgr.how"));
    how.push_str(&format!("\n- {}", t!("plugmgr.md_how_panel")));
    how.push_str(&format!("\n- {}", t!("plugmgr.md_how_palette", text = code(&t!("script.slot.palette", name = f.name.clone())))));
    match (&f.key, f.slot) {
        (Some(k), _) => how.push_str(&format!("\n- {}", t!("plugmgr.md_how_key", key = code(k)))),
        (None, Some(n)) => how.push_str(&format!("\n- {}", t!("plugmgr.md_how_nokey", slot = n as i64))),
        _ => {}
    }
    para(how);
    if let Some(a) = &f.ask {
        para(format!("> {a}"));
    }
    if let Some((ok, text)) = &f.last {
        let line = if *ok { text.clone() } else { format!("**{}** {text}", t!("plugmgr.md_failed")) };
        para(format!("### {}\n\n{line}", t!("plugmgr.last")));
    }
    out
}

impl Render for PluginManager {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let busy = scripts_ui::running(cx);
        // ── 위: 그룹 ▸ 플러그인, 끝에 자료 묶음 ──
        let shown = self.shown(cx);
        let searching = !self.search.read(cx).value().trim().is_empty();
        // 목록 키(`list.*`)를 받는 목록: 줄을 바로 자식으로 두어 키로 고른 줄을 `scroll_to_item` 으로 보이게 한다
        let list: AnyElement = if shown.is_empty() {
            let empty = if self.entries.is_empty() {
                EmptyState::new(t!("scriptmgr.none")).icon(Lucide::Puzzle)
            } else {
                EmptyState::new(t!("plugmgr.no_match")).icon(Lucide::SearchX)
            };
            div().size_full().py(layout::bar_h(cx)).child(empty).into_any_element()
        } else {
            let rows: Vec<AnyElement> = shown
                .iter()
                .map(|s| match s {
                    Shown::Group(k, name, rows) => self.render_group(*k, name, rows, cx),
                    Shown::Plugin(i, nested) => self.render_row(*i, *nested, window, cx),
                    Shown::PackGroup(rows) => self.render_pack_group(rows.len(), searching, cx),
                    Shown::Pack(i) => self.render_pack_row(*i, window, cx),
                })
                .collect();
            v_flex()
                .id("plugmgr-list")
                .key_context(format!("MdPlugins {}", lk::LIST_CONTEXT).as_str())
                .track_focus(&self.focus)
                .relative()
                .size_full()
                .on_mouse_down(MouseButton::Left, cx.listener(|v, _, window, cx| v.focus.focus(window, cx)))
                // 스플리터가 정한 높이를 채우고 넘치면 스크롤한다
                .child(v_flex().id("plugmgr-rows").size_full().overflow_y_scroll().track_scroll(&self.list_scroll).children(rows))
                .vertical_scrollbar(&self.list_scroll)
                .into_any_element()
        };
        // ── 아래: 고른 플러그인의 정보 ──
        let entry = self.entry().cloned();
        let info: AnyElement = match &entry {
            None => EmptyState::new(t!("plugmgr.pick")).into_any_element(),
            Some(e) => match &e.found.manifest {
                Ok(m) => self.render_info(e, m, cx),
                Err(err) => v_flex()
                    .p_2()
                    .gap_2()
                    .child(dialog_kit::error_text(t!("plug.broken", error = err.clone()), cx))
                    .child(dialog_kit::hint_text(t!("plugmgr.broken_hint"), cx))
                    .into_any_element(),
            },
        };
        // 목록(위)과 내용(아래: 도구 줄 + 정보) 사이는 끌어 맞추는 스플리터(2026-11-13 사용자 — 전에는 목록이 패널 높이의 40%까지만
        // 자랐다). 구분선은 스플리터가 긋는다. 위·가운데 도구 줄은 아래 선을 스스로 긋는다
        use gpui_kit::component::resizable::{resizable_panel, v_resizable};
        let lower = match self.pack().cloned() {
            Some(row) => v_flex().size_full().child(self.render_pack_toolbar(&row, cx)).child(div().flex_1().min_h_0().w_full().child(self.render_pack_info(&row))),
            None => v_flex().size_full().child(self.render_toolbar(busy, cx)).child(div().flex_1().min_h_0().w_full().child(info)),
        };
        let body = v_resizable("plugmgr-split")
            .with_state(&self.split)
            .with_handle_appearance(chrome::split_line_appearance(Axis::Vertical))
            .child(resizable_panel().size(px(240.)).size_range(px(80.)..gpui_kit::Pixels::MAX).child(list))
            .child(resizable_panel().size_range(px(120.)..gpui_kit::Pixels::MAX).child(lower));
        let root = v_flex()
            .id("plugmgr")
            .key_context("MdPlugins")
            // .lumiplugin 을 끌어 놓으면 설치 확인(다른 파일은 무시)
            .on_drop(cx.listener(|_, paths: &ExternalPaths, window, cx| {
                for p in paths.paths().iter().filter(|p| crate::ext::plugin_package::is_package(p)).cloned() {
                    window.defer(cx, move |window, cx| crate::ext::plugin_package::install_from(p, window, cx));
                }
            }))
            .size_full()
            .bg(theme.background)
            .child(self.render_top(cx))
            .child(div().flex_1().min_h_0().w_full().child(body));
        Self::list_actions(root, cx)
    }
}

// ── 목록 키(공용 `list.*` — 목차·문제 창과 같은 뜻) ──────────────────────────
impl PluginManager {
    /// 보이는 줄들(그룹 없는 플러그인 → 그룹 머리 줄 + 펼친 그룹의 플러그인, 찾는 중에는 접힘 무시).
    fn shown(&self, cx: &App) -> Vec<Shown> {
        let searching = !self.search.read(cx).value().trim().is_empty();
        let mut out = Vec::new();
        for (k, (name, rows)) in self.groups(cx).into_iter().enumerate() {
            // 그룹 없는 줄: 머리 줄 없이(접을 수 없다)
            if name.is_empty() {
                out.extend(rows.into_iter().map(|i| Shown::Plugin(i, false)));
                continue;
            }
            let open = searching || !self.collapsed.contains(&name);
            let kids = if open { rows.clone() } else { Vec::new() };
            out.push(Shown::Group(k, name, rows));
            out.extend(kids.into_iter().map(|i| Shown::Plugin(i, true)));
        }
        // 자료 묶음 구역(맨 끝 — 찾는 중에는 맞는 것만, 접힘 무시)
        let packs = self.shown_packs(cx);
        if !packs.is_empty() {
            let open = searching || !self.packs_folded;
            out.push(Shown::PackGroup(packs.clone()));
            if open {
                out.extend(packs.into_iter().map(Shown::Pack));
            }
        }
        out
    }

    /// 고를 수 있는 보이는 줄들(플러그인·자료 묶음, 보이는 차례)과 각 줄의 목록 안 자리.
    fn selectables(&self, cx: &App) -> Vec<(Sel, usize)> {
        self.shown(cx)
            .iter()
            .enumerate()
            .filter_map(|(pos, s)| match s {
                Shown::Plugin(i, _) => Some((Sel::Plugin(self.entries[*i].found.dir.clone()), pos)),
                Shown::Pack(i) => Some((Sel::Pack(self.packs[*i].id.clone()), pos)),
                _ => None,
            })
            .collect()
    }

    fn current_sel(&self) -> Option<Sel> {
        self.pack_sel.clone().map(Sel::Pack).or_else(|| self.selected.clone().map(Sel::Plugin))
    }

    fn set_sel(&mut self, s: Sel) {
        match s {
            Sel::Plugin(d) => {
                self.selected = Some(d);
                self.pack_sel = None;
            }
            Sel::Pack(id) => {
                self.pack_sel = Some(id);
                self.selected = None;
            }
        }
    }

    fn from_search(&self, window: &Window, cx: &App) -> bool {
        lk::from_search(&self.search.read(cx).focus_handle(cx), window)
    }

    /// 고른 플러그인을 `delta` 만큼 옮긴다(보이는 플러그인 줄 사이에서). 고른 줄이 보이게 굴린다.
    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let rows = self.selectables(cx);
        let now = self.current_sel();
        let cur = now.as_ref().and_then(|s| rows.iter().position(|(x, _)| x == s));
        if let Some(p) = lk::step_index(cur, rows.len(), delta) {
            let (sel, pos) = rows[p].clone();
            self.set_sel(sel);
            self.list_scroll.scroll_to_item(pos);
            cx.notify();
        }
    }

    fn page(&self, cx: &App) -> isize {
        lk::page_step(self.list_scroll.bounds().size.height, layout::row_h(cx)) as isize
    }

    /// 찾기 칸 → 목록: 목록에 초점, 고른 줄이 안 보이면 보이는 첫 플러그인.
    fn enter_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        let rows = self.selectables(cx);
        let now = self.current_sel();
        if !now.as_ref().is_some_and(|s| rows.iter().any(|(x, _)| x == s))
            && let Some((sel, pos)) = rows.first().cloned()
        {
            self.set_sel(sel);
            self.list_scroll.scroll_to_item(pos);
        }
        cx.notify();
    }

    /// ← / → : 고른 플러그인의 그룹을 접거나 편다.
    fn fold_selected(&mut self, collapse: bool, cx: &mut Context<Self>) {
        if self.pack_sel.is_some() {
            self.packs_folded = collapse;
            if collapse {
                self.pack_sel = None;
            }
            cx.notify();
            return;
        }
        let Some(e) = self.entry().cloned() else { return };
        let group = group_of(&e, cx);
        if group.is_empty() || collapse == self.collapsed.contains(&group) {
            return;
        }
        self.toggle_group(group, cx);
    }

    fn list_actions<E: InteractiveElement>(el: E, cx: &mut Context<Self>) -> E {
        el.on_action(cx.listener(|v, _: &lk::SelectPrev, window, cx| {
            if v.from_search(window, cx) {
                return;
            }
            v.move_selection(-1, cx)
        }))
        .on_action(cx.listener(|v, _: &lk::SelectNext, window, cx| {
            if v.from_search(window, cx) {
                return v.enter_list(window, cx);
            }
            v.move_selection(1, cx)
        }))
        .on_action(cx.listener(|v, _: &lk::PageUp, _, cx| {
            let p = v.page(cx);
            v.move_selection(-p, cx)
        }))
        .on_action(cx.listener(|v, _: &lk::PageDown, _, cx| {
            let p = v.page(cx);
            v.move_selection(p, cx)
        }))
        .on_action(cx.listener(|v, _: &lk::SelectFirst, _, cx| v.move_selection(isize::MIN / 2, cx)))
        .on_action(cx.listener(|v, _: &lk::SelectLast, _, cx| v.move_selection(isize::MAX / 2, cx)))
        // Enter = 고른 플러그인 실행(도구 줄 [실행]과 같다)
        .on_action(cx.listener(|v, _: &lk::Activate, window, cx| {
            if v.from_search(window, cx) {
                return v.enter_list(window, cx);
            }
            // 묶음 줄: 설치하지 않은 기본 묶음은 [설치](확인 상자), 설치한 것은 내용 보기
            if let Some(row) = v.pack().cloned() {
                return if row.record.is_none() { Self::install_bundled(&row, window, cx) } else { data_pack::show_contents(row, window, cx) };
            }
            v.run(None, window, cx)
        }))
        .on_action(cx.listener(|v, _: &lk::Collapse, _, cx| v.fold_selected(true, cx)))
        .on_action(cx.listener(|v, _: &lk::Expand, _, cx| v.fold_selected(false, cx)))
        .on_action(cx.listener(|v, _: &lk::Cancel, window, cx| {
            // 찾기 칸에 글이 있으면 칸이 지운다(Esc 지우기), 아니면 편집기로
            if v.from_search(window, cx) && !v.search.read(cx).value().is_empty() {
                cx.propagate();
            } else {
                lk::leave_list(window, cx);
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::{InfoFacts, info_markdown};

    #[test]
    fn info_is_written_as_markdown() {
        let md = info_markdown(&InfoFacts {
            description: "선택한 줄을 정렬합니다.".into(),
            can: vec![("read".into(), false), ("net".into(), true)],
            network: Some("api.example.com".into()),
            name: "N".into(),
            key: None,
            slot: Some(3),
            off: false,
            ask: Some("ask".into()),
            last: Some((false, "10:21  boom".into())),
        });
        assert!(md.starts_with("선택한 줄을 정렬합니다.\n\n### "), "{md}");
        // (단위 시험에는 문구 카탈로그가 없어 문구 자리에 키가 나온다 — 틀만 본다)
        assert!(md.contains("\n- read\n- **net**\n- "), "조심할 것은 굵게, 접속할 곳 줄: {md}");
        assert_eq!(md.matches("\n### ").count(), 3, "할 수 있는 일 · 실행하는 법 · 최근 실행: {md}");
        assert!(md.contains("\n\n> ask"), "{md}");
        assert!(md.ends_with("10:21  boom"), "{md}");
        // 권한이 없고 꺼진 플러그인
        let md = info_markdown(&InfoFacts { name: "N".into(), off: true, ..Default::default() });
        assert!(md.starts_with("> ") && md.matches("\n### ").count() == 1, "{md}");
    }
}

#[cfg(test)]
pub(crate) fn panel_for_test(cx: &App) -> Option<Entity<PluginManager>> {
    current(cx)
}

#[cfg(test)]
impl PluginManager {
    /// (고른 플러그인 id, 내 플러그인 id 들, 기본 플러그인 수, 그룹 머리 이름들).
    pub(crate) fn test_state(&self, cx: &App) -> (Option<String>, Vec<String>, usize, Vec<String>) {
        let id = self.entry().and_then(|e| e.found.manifest.as_ref().ok().map(|m| m.id.clone()));
        let mine = self.entries.iter().filter(|e| !e.builtin).filter_map(|e| e.found.manifest.as_ref().ok().map(|m| m.id.clone())).collect();
        (id, mine, self.entries.iter().filter(|e| e.builtin).count(), self.named_groups(cx).into_iter().map(|g| g.0).collect())
    }

    /// 화면 언어를 따르는 글(시험): (찾기 칸 안내 글, 그룹 머리 이름들, 기본 플러그인 이름들).
    pub(crate) fn labels_for_test(&self, cx: &App) -> (String, Vec<String>, Vec<String>) {
        (
            self.search.read(cx).presentation().placeholder().to_string(),
            self.named_groups(cx).into_iter().map(|g| group_label(&g.0)).collect(),
            self.entries.iter().filter(|e| e.builtin).filter_map(|e| e.found.manifest.as_ref().ok().map(|m| m.display_name().to_string())).collect(),
        )
    }

    /// 보이는 줄들: (그룹 머리 줄이면 `Some(이름)`, 플러그인 줄이면 (id, 그룹 아래인가, 기본 플러그인 폴더의 것인가, 폴더)).
    #[allow(clippy::type_complexity)]
    pub(crate) fn shown_for_test(&self, cx: &App) -> Vec<Result<String, (String, bool, bool, PathBuf)>> {
        self.shown(cx)
            .into_iter()
            .filter_map(|s| match s {
                Shown::Group(_, name, _) => Some(Ok(name)),
                Shown::Plugin(i, nested) => {
                    let e = &self.entries[i];
                    Some(Err((e.found.manifest.as_ref().map(|m| m.id.clone()).unwrap_or_default(), nested, e.builtin, e.found.dir.clone())))
                }
                Shown::PackGroup(_) | Shown::Pack(_) => None,
            })
            .collect()
    }

    /// 자료 묶음 구역: (머리 줄이 보이나, 보이는 묶음 줄 (id, 설치했나), 고른 묶음).
    pub(crate) fn packs_for_test(&self, cx: &App) -> (bool, Vec<(String, bool)>, Option<String>) {
        let shown = self.shown(cx);
        let head = shown.iter().any(|s| matches!(s, Shown::PackGroup(_)));
        let rows = shown.iter().filter_map(|s| if let Shown::Pack(i) = s { Some((self.packs[*i].id.clone(), self.packs[*i].record.is_some())) } else { None }).collect();
        (head, rows, self.pack_sel.clone())
    }

    pub(crate) fn pick_pack_for_test(&mut self, id: &str, cx: &mut Context<Self>) {
        self.pick_pack(id.to_string(), cx);
    }

    pub(crate) fn move_for_keys_test(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.move_selection(delta, cx);
    }

    /// [편집]이 열 폴더(기본 플러그인이면 사본을 만든다 — 코드 탭은 열지 않는다).
    pub(crate) fn edit_for_test(&mut self, id: &str, cx: &mut Context<Self>) -> Option<PathBuf> {
        let e = self.entries.iter().find(|e| e.found.manifest.as_ref().is_ok_and(|m| m.id == id)).cloned()?;
        self.edit_target(&e, cx)
    }

    /// 삭제 확인을 건너뛰고 지운다. 확인 본문 문구 키를 돌려준다.
    pub(crate) fn delete_for_test(&mut self, id: &str, cx: &mut Context<Self>) -> Option<&'static str> {
        let e = self.entries.iter().find(|e| e.found.manifest.as_ref().is_ok_and(|m| m.id == id)).cloned()?;
        let key = delete_body_key(&e);
        self.delete_now(&e, cx);
        Some(key)
    }

    pub(crate) fn unhide_for_test(&mut self, cx: &mut Context<Self>) {
        self.unhide(cx);
    }

    pub(crate) fn pick_for_test(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(dir) = self.entries.iter().find(|e| e.found.manifest.as_ref().is_ok_and(|m| m.id == id)).map(|e| e.found.dir.clone()) {
            self.show(dir, cx);
        }
    }

    pub(crate) fn copy_for_test(&mut self, cx: &mut Context<Self>) {
        self.copy(cx);
    }

    pub(crate) fn run_for_test(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run(None, window, cx);
    }

    /// 그 플러그인을 그룹으로 옮긴다(시험).
    pub(crate) fn move_for_test(&mut self, id: &str, group: &str, cx: &mut Context<Self>) {
        if let Some(i) = self.entries.iter().position(|e| e.found.manifest.as_ref().is_ok_and(|m| m.id == id)) {
            self.move_to_group(vec![i], group.to_string(), cx);
        }
    }

    /// 그룹의 플러그인을 모두 다른 그룹으로(이름 바꾸기 — 빈 글이면 그룹 풀기).
    pub(crate) fn rename_group_for_test(&mut self, group: &str, new: &str, cx: &mut Context<Self>) {
        let rows = self.groups(cx).into_iter().find(|g| g.0 == group).map(|g| g.1).unwrap_or_default();
        self.move_to_group(rows, new.to_string(), cx);
    }

    pub(crate) fn search_for_test(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |s, cx| s.set_value(text.to_string(), window, cx));
        cx.notify();
    }

    pub(crate) fn collapse_all_for_test(&mut self, collapse: bool, cx: &mut Context<Self>) -> usize {
        self.collapse_all(collapse, cx);
        self.collapsed.len()
    }

    pub(crate) fn toggle_group_for_test(&mut self, group: &str, cx: &mut Context<Self>) -> bool {
        self.toggle_group(group.to_string(), cx);
        self.collapsed.contains(group)
    }
}

#[cfg(test)]
mod icon_tests {
    use super::{Lucide, plugin_icon};

    /// 기본 플러그인은 모두 자기 아이콘이 있다(그룹 대표 아이콘이나 퍼즐로 떨어지지 않는다).
    #[test]
    fn every_bundled_plugin_has_an_icon() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/plugins");
        let mut n = 0;
        for f in std::fs::read_dir(dir).unwrap().flatten() {
            let p = f.path();
            if p.extension().is_some_and(|e| e == "js") {
                let id = p.file_stem().unwrap().to_string_lossy().to_string();
                assert_ne!(plugin_icon(&id, ""), Lucide::Puzzle, "{id}: 아이콘 표에 없다");
                n += 1;
            }
        }
        assert!(n >= 30, "기본 플러그인 {n}개");
    }
}
