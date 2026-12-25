//! 목차 도구 창(제목·그림·표 묶음 트리). 원본 `LumiMD.OutlinePanel`·`OutlinePanes`·`OutlineController`·`DocOutline`.
//! 규칙은 툴킷 독립 `md_studio_structure`(목차 줄·절 옮기기·찾기).
//!
//! - 목차: 최상위 묶음 세 개 `목차`(제목 계층) · `그림`(문서 순서, `그림 #N`) · `표`(문서 순서, `표 N` + 첫 머리글 칸)
//!   (2026-11-07 — 원본 2026-09-16 은 표·그림을 제목 밑에 섞었다). 비어 있는 묶음은 머리 줄도 없다. 묶음 머리 줄은 ▸/▾ 로
//!   접고(누르기·Enter·Space 도 접기/펼치기) 접힘은 같은 집합에 `#group:…` 키로 기억한다. 항목을 누르면 그 줄로.
//!   **목차 묶음의 제목을 끌어 다른 제목 위에 놓으면 그 절(하위 절 함께)을 그 앞으로 옮긴다**(원본 `OnReorder` → `ReorderSections`,
//!   실행 취소 한 번). 그림·표 항목은 끌지 않고, 놓을 자리도 목차 묶음 안(제목 줄, 끝 = 다음 묶음 머리 줄 위)뿐이다.
//!   목차가 글보다 늦으면(옛 줄 번호) 옮기지 않고 알린다 — 짝 없는 절이 조용히 사라지는 것을 막는 원본 규칙.
//!   **연결된 문서**(2026-11-12)도 끌어 순서를 바꾼다: 연결 줄 하나(`  - a.md`·`links: a.md`)를 다른 연결 줄 앞(맨 끝 빈 자리면 마지막
//!   연결 뒤)으로 옮기는 편집 한 번(`md_studio_structure::frontmatter::move_link_line`, 실행 취소 한 번). 연결이 여럿인 줄(`[a, b]`)은
//!   끌 수 없고, 꼴이 같은 줄(블록 항목끼리·키 줄끼리)에만 놓을 자리 표시가 나온다. 원본 Delphi 에는 연결 문서가 없다.
//!   **접기**: 하위 제목이 있는 제목·묶음 머리 줄 앞 ▸/▾ 로 접고 편다. 접힘은 탭마다 제목 정체성 키로 기억하고(`TabFiles::outline_folds`,
//!   세션에 실린다) 보이는 줄은 이미 훑은 줄에서 거르기만 한다(글을 다시 훑지 않는다). 캐럿이 다른 제목으로 옮겨 간 순간에만
//!   그 제목을 품은 접힌 제목을 편다 — 사용자가 방금 접은 제목 안에서 움직이는 동안은 펴지 않는다. 접힌 묶음은 펴지 않는다.
//!   강조: 캐럿 절의 제목 하나 + 캐럿 줄의 그림(첫 것) + 캐럿 줄을 품은 표 — 동시에 셋까지. 모두 접기(하위 제목 +
//!   그림·표 묶음, 목차 묶음은 펴 둔다)/펼치기는 오른쪽 누르기 메뉴에 있다.
//!   목록 키(`list.*`): ↑↓·PgUp/Dn·Home/End 고르기, Enter 가기(편집기로), Space 가 보기, ← 접기(접혔거나 하위 없으면 부모로),
//!   → 펼치기(펼쳤으면 첫 하위로), 타자 찾기, Esc 편집기로.
//! - 머리 줄(2026-11-07): [목차 찾기] 칸(공용 `SearchInput`, 목록 키). 모두 접기/펼치기는 오른쪽 누르기 메뉴(2026-11-11). 찾기는 제목·그림 이름·표 첫 머리글
//!   칸에서 낱말을 모두 품은 줄과 그 조상만 보이고(접힘은 무시, 접힘 집합은 그대로 — 지우면 원래대로), 찾은 글을 굵게 칠한다.
//!   큰 목차(3,000줄 넘음)는 쉼 120 ms 뒤 배경에서 거른다(`md_studio_structure::outline_ops::search`). 찾는 중에는 끌기·▸/▾ 가 없다.
//! - 오른쪽 누르기: 줄 종류에 맞는 메뉴([`crate::outline_menu`] — 제목·그림·표·묶음 머리 줄 네 묶음).
//!
//! (2026-11-07) 예전 세 쪽 [목차 | 속성 | 문제] 가운데 「속성」(앞맺음 편집)은 뺐고 — 사람이 직접 적는 편이 빠르다 —
//! 「문제」는 아래 도구 창의 「문제」 탭([`crate::problems_panel`])으로 옮겼다. 그래서 쪽 탭 줄이 없다.
//!
//! 글은 지금 탭 편집기의 글(LF)이라 줄 번호가 편집기와 같다. 같은 글이면 다시 훑지 않는다.

mod menu;
mod header;
mod keys;
use std::sync::Arc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, scroll::ScrollableElement as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::chrome;
use lumi_shell::list_keys as lk;
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout::{self, IconSize};
use md_studio_structure::frontmatter::{LinkLine, front_links, movable_link_lines, move_link_line};
use md_studio_structure::outline_ops::{Found, match_ranges, query_words, search};
use md_studio_structure::outline::{
    Group, Row, RowKind, current_figure, current_heading, current_table, drag_order, folded_flags, grouped_outline_rows, has_children, heading_ancestors,
    heading_keys, parent_heading, reorder_sections, reveal, visible_rows,
};

use crate::area::DocArea;

pub(crate) const OUTLINE_TAB: &str = "outline";

/// 이 크기 이상인 글은 같은 편집기에서 고칠 때 쉼 뒤에 다시 훑는다(목차 45 ms·린트 60 ms 남짓 — 8.8 MB 릴리스 측정).
const SCAN_SYNC_BYTES: usize = 256 * 1024;
/// 큰 글의 다시 훑기 전 쉼.
const SCAN_DELAY: std::time::Duration = std::time::Duration::from_millis(300);
/// 아주 큰 글(4 MB 이상)의 쉼.
const SCAN_DELAY_HUGE: std::time::Duration = std::time::Duration::from_millis(500);

/// 글 전체를 훑은 결과.
#[derive(Clone)]
struct Scanned {
    rows: Vec<Row>,
    /// 줄마다 접힘 키(제목만)와 접을 것이 있는가(`rows`와 같은 길이).
    keys: Vec<Option<String>>,
    kids: Vec<bool>,
    /// 줄마다 끌어 옮길 수 있는 연결 줄의 꼴(연결 줄이 아니거나 연결이 여럿인 줄은 `None`, `rows`와 같은 길이).
    link_forms: Vec<Option<LinkLine>>,
}

fn scan(text: &str) -> Scanned {
    let rows = grouped_outline_rows(text);
    let (keys, kids) = (heading_keys(&rows), has_children(&rows));
    let movable = if rows.iter().any(|r| r.kind == RowKind::Link) { movable_link_lines(text) } else { Vec::new() };
    let link_forms = rows
        .iter()
        .map(|r| if r.kind == RowKind::Link { movable.iter().find(|(l, _)| *l == r.line).map(|(_, f)| *f) } else { None })
        .collect();
    Scanned { rows, keys, kids, link_forms }
}

/// 이보다 줄이 많은 목차는 찾기를 쉼 뒤 배경에서 한다.
const SEARCH_SYNC_ROWS: usize = 3000;
const SEARCH_DELAY: std::time::Duration = std::time::Duration::from_millis(120);

/// 지금 찾기 상태.
#[derive(Default)]
struct SearchState {
    /// 찾을 낱말(소문자). 비면 찾지 않는다.
    words: Vec<String>,
    /// 마지막 결과와 그 (줄 판, 낱말).
    found: Option<(u64, Vec<String>, Found)>,
    /// 줄마다 화면 글(소문자)과 그 줄 판 — 찾을 때만 만든다.
    labels: Option<(u64, Arc<Vec<Row>>, Arc<Vec<String>>)>,
    /// 배경에서 거르는 일(새로 걸면 버린다).
    task: Option<Task<()>>,
}

/// 목차 창 손잡이(문맥 메뉴 명령이 쓴다).
pub(crate) struct OutlineHandle(pub WeakEntity<OutlinePanel>);

impl Global for OutlineHandle {}

/// 끌고 있는 목차 줄(차례).
#[derive(Clone)]
struct DraggedRow(usize);

/// 끌고 있는 연결된 문서 줄(차례, 줄 꼴 — 같은 꼴의 줄에만 놓는다).
#[derive(Clone)]
struct DraggedLink {
    row: usize,
    form: LinkLine,
}

struct DragGhost(String, Lucide);

impl Render for DragGhost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        chrome::tab_drag_ghost(Some(self.1.clone().into()), self.0.clone(), cx)
    }
}

pub struct OutlinePanel {
    area: Entity<DocArea>,
    /// 지금 보여 주는 결과가 어느 편집기·글 판의 것인지(같으면 다시 훑지 않는다).
    shown: Option<(EntityId, u64)>,
    /// 배경에서 훑는 중인 (편집기, 글 판)과 그 일. 한 번에 하나만 — 대상 편집기가 바뀌면 버린다.
    pending: Option<(EntityId, u64)>,
    scan_task: Option<Task<()>>,
    /// 큰 글을 고치는 중: 쉼이 끝나면 훑는다(그 편집기, 쉼). 대상 편집기가 바뀌면 버린다.
    wait: Option<(EntityId, Task<()>)>,
    /// 편집기별로 마지막에 훑은 결과(탭을 되돌아오면 바로 보여 준다). 편집기가 사라지면 그 항목도 지운다(`cache_watch`).
    cache: std::collections::HashMap<EntityId, (u64, Scanned)>,
    /// 캐시에 든 편집기마다 해제 감시.
    cache_watch: std::collections::HashMap<EntityId, Subscription>,
    rows: Vec<Row>,
    keys: Vec<Option<String>>,
    kids: Vec<bool>,
    /// 줄마다 끌 수 있는 연결 줄의 꼴([`Scanned::link_forms`]).
    link_forms: Vec<Option<LinkLine>>,
    /// `rows`가 바뀔 때마다 1씩(보이는 줄을 다시 셀지 정한다).
    rows_gen: u64,
    /// 줄마다 접혔는가와 보이는 줄(`rows` 차례). 접힘·줄이 바뀐 때만 다시 센다(O(n) 거르기).
    folded: Vec<bool>,
    visible: Vec<usize>,
    /// `visible`을 센 (탭, `rows_gen`, 접힘 판).
    vis_for: Option<(EntityId, u64, u64)>,
    /// 캐럿이 든 절 제목의 키와 그 탭. 키가 바뀐 순간에만 접힌 조상을 편다(같은 탭 안에서만 — 탭을 옮겨 오면 펴지 않는다).
    current: Option<(EntityId, Option<String>)>,
    /// 캐럿 줄의 그림·표(갈래, 번호). 바뀐 순간 그 항목이 보이게 굴린다(묶음은 펴지 않는다).
    current_mark: Option<(RowKind, usize)>,
    /// 사용자가 직접 접은 제목 키: 캐럿이 그 안의 제목들을 오가는 동안은 자동으로 펴지 않는다(밖으로 나가면 지운다).
    user_folded: Option<String>,
    /// 다음 그리기에서 강조 줄이 보이게 굴린다.
    scroll_pending: bool,
    /// 키보드로 고른 줄(`rows` 차례).
    selected: Option<usize>,
    focus: FocusHandle,
    ahead: lk::TypeAhead,
    /// [목차 찾기] 칸.
    query: Entity<InputState>,
    search: SearchState,
    /// 오른쪽 누르기가 줄 위였는가(목록 바탕의 처리기가 메뉴 대상을 지우지 않게).
    menu_hit: bool,
    _sub: Subscription,
    _query_sub: Subscription,
    /// 지켜보는 편집기(캐럿을 따라 지금 절을 칠한다 — 원본 `SyncSourceOutline`).
    watched: Option<(EntityId, Subscription)>,
    /// 캐럿 줄(0부터).
    caret_line: usize,
    /// 목차 목록(보이는 줄만 그리는 목록)의 스크롤.
    list_scroll: UniformListScrollHandle,
}

#[cfg(test)]
thread_local! {
    /// (줄 이름표를 만든 횟수, 끝 놓을 자리를 셈한 횟수) — 시험.
    static COUNTS: std::cell::RefCell<(usize, usize)> = const { std::cell::RefCell::new((0, 0)) };
}

/// (줄 이름표를 만든 횟수, 끝 놓을 자리를 셈한 횟수) — 시험.
#[cfg(test)]
pub(crate) fn counts_for_test() -> (usize, usize) {
    COUNTS.with(|c| *c.borrow())
}

impl OutlinePanel {
    /// 목록 키 하나를 타자 찾기에 넣는다(UI 시험).
    #[cfg(test)]
    pub(crate) fn type_ahead_for_test(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        self.type_ahead(ev, cx);
    }

    /// 편집기별 목차 캐시 항목 수(UI 시험).
    #[cfg(test)]
    pub(crate) fn cache_len_for_test(&self) -> usize {
        self.cache.len()
    }

    /// 지금 목차 줄(UI 시험).
    #[cfg(test)]
    pub(crate) fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// 보이는 줄의 제목·이름(UI 시험, 마지막 그리기 기준). 묶음 머리 줄은 `@headings`·`@images`·`@tables`.
    #[cfg(test)]
    pub(crate) fn visible_titles(&self) -> Vec<String> {
        self.visible
            .iter()
            .map(|&i| match self.rows[i].kind {
                RowKind::Group(g) => g.key().replace("#group:", "@"),
                _ => self.rows[i].text.clone(),
            })
            .collect()
    }

    /// 보이는 줄의 화면 글 전부(UI 시험 — 묶음 머리 줄은 「이름 (개수)」).
    #[cfg(test)]
    pub(crate) fn label_texts_for_test(&self) -> Vec<String> {
        self.visible.iter().map(|&i| Self::row_label(&self.rows[i])).collect()
    }

    /// 글이 `text` 인 연결·항목 줄의 번호(UI 시험, 그린 줄 선택자 `md-outline-row-<번호>`).
    #[cfg(test)]
    pub(crate) fn row_index_of_for_test(&self, text: &str) -> Option<usize> {
        self.visible.iter().copied().find(|&i| self.rows[i].text == text)
    }

    /// 보이는 줄의 화면 글(UI 시험).
    #[cfg(test)]
    pub(crate) fn visible_labels(&self) -> Vec<String> {
        self.visible.iter().map(|&i| Self::row_label(&self.rows[i])).collect()
    }

    /// 강조한 줄의 화면 글(UI 시험, 목록에 초점이 없다고 보고).
    #[cfg(test)]
    pub(crate) fn highlighted_labels(&self) -> Vec<String> {
        self.highlights(false).into_iter().map(|i| Self::row_label(&self.rows[i])).collect()
    }

    /// 목록 초점(UI 시험).
    #[cfg(test)]
    pub(crate) fn focus_for_test(&self) -> &FocusHandle {
        &self.focus
    }

    /// 키보드로 고른 줄의 글(UI 시험).
    #[cfg(test)]
    pub(crate) fn selected_title(&self) -> Option<String> {
        self.selected.map(|i| self.rows[i].text.clone())
    }

    /// 모두 접기/펼치기 + 보이는 줄 다시 세기(측정 시험).
    #[cfg(test)]
    pub(crate) fn toggle_all_for_test(&mut self, cx: &mut Context<Self>) -> usize {
        let fold = self.any_expanded(cx);
        self.fold_everything(fold, cx);
        self.sync_visible(cx);
        self.visible.len()
    }

    pub fn new(area: Entity<DocArea>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // 탭이 바뀌거나 글이 바뀌면 영역이 다시 그려진다(notify) — 같이 다시 읽는다
        let sub = cx.observe(&area, |_, _, cx| cx.notify());
        let query = lumi_shell::search_input_state(t!("outline.search"), window, cx);
        // 언어를 바꾸면 안내 글도 다시 건다(만들 때 한 번 넣은 글)
        lumi_shell::relocalize::track_placeholder(&query, "outline.search", window, cx);
        let query_sub = cx.subscribe(&query, |this: &mut Self, q, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                let text = q.read(cx).value().to_string();
                this.set_query(&text, cx);
            }
        });
        let me = cx.entity().downgrade();
        cx.set_global(OutlineHandle(me));
        Self {
            area,
            shown: None,
            pending: None,
            scan_task: None,
            wait: None,
            cache: Default::default(),
            cache_watch: Default::default(),
            rows: Vec::new(),
            keys: Vec::new(),
            kids: Vec::new(),
            link_forms: Vec::new(),
            rows_gen: 0,
            folded: Vec::new(),
            visible: Vec::new(),
            vis_for: None,
            current: None,
            current_mark: None,
            user_folded: None,
            scroll_pending: false,
            selected: None,
            focus: cx.focus_handle(),
            ahead: lk::TypeAhead::default(),
            query,
            search: SearchState::default(),
            menu_hit: false,
            _sub: sub,
            _query_sub: query_sub,
            watched: None,
            caret_line: 0,
            list_scroll: UniformListScrollHandle::new(),
        }
    }

    /// 지금 편집기를 지켜본다(탭·칸이 바뀌면 바꿔 단다).
    fn watch(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = crate::editor_ops::active_editor(cx) else {
            self.watched = None;
            return;
        };
        if self.watched.as_ref().is_some_and(|(id, _)| *id == editor.entity_id()) {
            return;
        }
        let sub = cx.observe(&editor, |this: &mut Self, e, cx| {
            let line = { let s = e.read(cx); gpui_kit::component::input::RopeExt::offset_to_point(s.text(), s.cursor()).row };
            if line != this.caret_line {
                this.caret_line = line;
                this.sync_current(cx);
                cx.notify();
            }
        });
        self.watched = Some((editor.entity_id(), sub));
    }

    /// 지금 편집기의 목차·속성·문제를 맞춘다. 글 전체를 훑는 일은 배경에서 하고(큰 문서에서 탭을 바꿀 때 화면이 멎지 않게),
    /// 끝나기 전에는 이전 결과(같은 편집기에서 한 번 훑은 것이 있으면 그것)를 그대로 보여 준다.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = crate::editor_ops::active_editor(cx) else {
            if !self.rows.is_empty() {
                self.clear_rows();
            }
            self.shown = None;
            return;
        };
        let key = (editor.entity_id(), editor.read(cx).text_revision());
        if self.shown == Some(key) || self.pending == Some(key) {
            return;
        }
        // 대상 편집기가 바뀌었으면(탭·칸 전환) 이전 편집기의 훑기·쉼은 버린다 — 끝나기를 기다리면 그동안 이전 탭 목차가 남는다
        if self.pending.is_some_and(|(id, _)| id != key.0) {
            self.pending = None;
            self.scan_task = None;
        }
        if self.wait.as_ref().is_some_and(|(id, _)| *id != key.0) {
            self.wait = None;
        }
        // 한 번에 하나만 훑는다: 훑는 중이면 끝날 때 다시 부른다(늦은 결과는 보관만 — 아래). 큰 글을 같은 편집기에서 고치는 중이면
        // 쉼 뒤에 훑는다(글자마다 글 전체를 훑지 않게) — 처음 보는 편집기·작은 글은 바로
        if self.pending.is_some() || self.wait.is_some() {
            return;
        }
        let same_editor = self.shown.is_some_and(|(id, _)| id == key.0);
        if same_editor && editor.read(cx).text().len() >= SCAN_SYNC_BYTES {
            let huge = editor.read(cx).text().len() >= 4 << 20;
            let delay = if huge { SCAN_DELAY_HUGE } else { SCAN_DELAY };
            let (weak, mut rev) = (editor.downgrade(), key.1);
            let task = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(delay).await;
                // 아주 큰 글: 입력이 멎을 때까지 더 기다린다. 예전에는 쉼이 처음 고친 때부터만 쟀고(다시 재지 않음) 훑기가 끝나면
                // 곧 또 훑어, 타자 내내 배경 코어 하나가 쉬지 않았다(41 MB 에서 한 번 2.4초 — 디버그, 2026-11-12 측정).
                while huge {
                    let Some(now) = cx.update(|cx| weak.upgrade().map(|e| e.read(cx).text_revision())) else { break };
                    if now == rev {
                        break;
                    }
                    rev = now;
                    cx.background_executor().timer(delay).await;
                }
                let _ = this.update(cx, |this, cx| {
                    if let Some((_, t)) = this.wait.take() {
                        // 도는 중인 자기 자신 — 버리지(취소) 말고 떼어 낸다
                        t.detach();
                    }
                    this.scan_now(cx);
                });
            });
            self.wait = Some((key.0, task));
            return;
        }
        self.scan_now(cx);
    }

    /// 지금 편집기 글을 (캐시에 없으면) 배경에서 훑는다.
    fn scan_now(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = crate::editor_ops::active_editor(cx) else { return };
        let key = (editor.entity_id(), editor.read(cx).text_revision());
        if self.shown == Some(key) || self.pending.is_some() {
            return;
        }
        // 이 편집기를 같은 판으로 이미 훑었으면 바로 쓴다
        if let Some((rev, scanned)) = self.cache.get(&key.0).filter(|(rev, _)| *rev == key.1).cloned() {
            let _ = rev;
            self.apply(scanned, cx);
            self.shown = Some(key);
            return;
        }
        // 다른 편집기의 결과를 남겨 두면 헷갈리므로 편집기가 바뀐 때는 비운다(같은 편집기에서 글만 바뀐 때는 이전 결과를 둔다)
        if self.shown.map(|(id, _)| id) != Some(key.0) {
            self.clear_rows();
        }
        self.pending = Some(key);
        // 편집기가 사라지면(탭·나누기 칸·창을 닫음) 그 캐시 항목도 지운다
        if !self.cache_watch.contains_key(&key.0) {
            let id = key.0;
            let watch = cx.observe_release(&editor, move |this: &mut Self, _, _| {
                this.cache.remove(&id);
                this.cache_watch.remove(&id);
            });
            self.cache_watch.insert(id, watch);
        }
        // 글 사본은 Rope 복제(복사 없음) — 글로 펴는 일도 배경에서
        let rope = editor.read(cx).text().clone();
        self.scan_task = Some(cx.spawn(async move |this, cx| {
            let scanned = cx.background_spawn(async move { scan(&rope.to_string()) }).await;
            let _ = this.update(cx, |this, cx| {
                if this.pending != Some(key) {
                    // 버린 일(대상 편집기가 바뀜)
                    return;
                }
                this.pending = None;
                if let Some(t) = this.scan_task.take() {
                    // 도는 중인 자기 자신 — 버리지(취소) 말고 떼어 낸다
                    t.detach();
                }
                // 그 사이 편집기가 사라졌으면 보관하지 않는다
                if this.cache_watch.contains_key(&key.0) {
                    this.cache.insert(key.0, (key.1, scanned.clone()));
                }
                // 그 사이 다른 편집기로 넘어갔으면 결과만 보관한다. 같은 편집기에서 글이 더 바뀌었으면 이 결과(보이던 것보다 새것)를
                // 보이고 판은 이 결과의 판으로 적는다 — 다음 그리기가 새 판을 다시 훑는다(입력이 이어져도 목차가 멈춰 있지 않게)
                let now = crate::editor_ops::active_editor(cx).map(|e| e.entity_id());
                if now == Some(key.0) {
                    this.apply(scanned, cx);
                    this.shown = Some(key);
                }
                cx.notify();
            });
        }));
    }

    fn apply(&mut self, scanned: Scanned, cx: &mut Context<Self>) {
        self.rows = scanned.rows;
        self.keys = scanned.keys;
        self.kids = scanned.kids;
        self.link_forms = scanned.link_forms;
        self.rows_gen += 1;
        self.sync_current(cx);
        self.refilter(cx);
    }

    fn clear_rows(&mut self) {
        self.rows.clear();
        self.keys.clear();
        self.kids.clear();
        self.link_forms.clear();
        self.rows_gen += 1;
        self.search.found = None;
    }

    /// 지금 탭.
    fn active_tab(&self, cx: &App) -> Option<Entity<crate::tab::MdTab>> {
        // 마크다운 문서만(코드·텍스트 탭에서는 비어 있다 — `# 주석` 줄이 제목으로 잡히지 않게)
        self.area.read(cx).active_tab().filter(|t| t.read(cx).is_markdown())
    }

    /// 지금 탭의 접힘을 고친다(`f`가 참을 돌려주면 판을 올린다 — 다음 그리기가 보이는 줄을 다시 센다).
    fn update_folds(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&[Row], &[Option<String>], &[bool], &mut std::collections::BTreeSet<String>) -> bool) {
        let Some(tab) = self.active_tab(cx) else { return };
        let (rows, keys, kids) = (&self.rows, &self.keys, &self.kids);
        tab.update(cx, |t, _| {
            if f(rows, keys, kids, &mut t.files.outline_folds) {
                t.files.outline_folds_rev += 1;
            }
        });
        cx.notify();
    }

    /// 접힘을 반영한 보이는 줄을 맞춘다(탭·줄·접힘이 그대로면 아무것도 안 한다).
    fn sync_visible(&mut self, cx: &App) {
        let Some(tab) = self.active_tab(cx) else {
            self.folded = vec![false; self.rows.len()];
            self.visible = (0..self.rows.len()).collect();
            self.vis_for = None;
            return;
        };
        // 찾는 중: 찾은 줄과 그 조상(접힘 무시 — 접힘 집합은 그대로라 지우면 돌아온다). 결과가 아직 없으면 이전 보이는 줄 그대로
        if self.searching() {
            if let Some((g, _, f)) = &self.search.found
                && *g == self.rows_gen
            {
                self.folded = vec![false; self.rows.len()];
                self.visible = f.visible.clone();
                self.vis_for = None;
            }
            return;
        }
        let files = &tab.read(cx).files;
        let key = (tab.entity_id(), self.rows_gen, files.outline_folds_rev);
        if self.vis_for == Some(key) && self.folded.len() == self.rows.len() {
            return;
        }
        self.folded = folded_flags(&self.keys, &self.kids, &files.outline_folds);
        self.visible = visible_rows(&self.rows, &self.folded);
        self.vis_for = Some(key);
    }

    /// 캐럿이 든 절의 제목이 바뀐 순간: 그 제목을 품은 접힌 제목을 편다(사용자가 방금 접은 제목 안이면 두고, 탭을 옮겨 온 때는
    /// 펴지 않는다 — 기억해 둔 접힘이 탭을 오갈 때마다 풀리지 않게). 강조 줄이 보이게 굴린다.
    fn sync_current(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab(cx).map(|t| t.entity_id()) else { return };
        let mark = self.current_mark_row().map(|i| (self.rows[i].kind, self.rows[i].number));
        if mark != self.current_mark {
            self.current_mark = mark;
            self.scroll_pending = true;
        }
        let cur = current_heading(&self.rows, self.caret_line);
        let key = cur.and_then(|i| self.keys.get(i).cloned().flatten());
        let same_tab = self.current.as_ref().is_some_and(|(t, _)| *t == tab);
        if same_tab && self.current.as_ref().is_some_and(|(_, k)| *k == key) {
            return;
        }
        self.current = Some((tab, key));
        self.scroll_pending = true;
        let Some(i) = cur else { return };
        if !same_tab {
            self.user_folded = None;
            return;
        }
        if let Some(u) = self.user_folded.clone() {
            let inside = heading_ancestors(&self.rows, i).iter().any(|&a| self.keys.get(a).and_then(Option::as_deref) == Some(u.as_str()));
            if inside {
                return;
            }
            self.user_folded = None;
        }
        self.update_folds(cx, |rows, keys, _, folds| reveal(rows, keys, folds, i));
    }

    /// `i`번째 제목을 접거나 편다(사용자 동작).
    fn set_folded(&mut self, i: usize, fold: bool, cx: &mut Context<Self>) {
        let Some(key) = self.keys.get(i).cloned().flatten() else { return };
        if !self.kids.get(i).copied().unwrap_or(false) {
            return;
        }
        self.user_folded = fold.then(|| key.clone());
        self.update_folds(cx, move |_, _, _, folds| if fold { folds.insert(key) } else { folds.remove(&key) });
    }

    /// 문맥 메뉴 「모두 접기 / 모두 펼치기」. 찾는 중에는 접힘을 건드리지 않는다(찾기 결과는 접힘과 따로 보인다).
    pub(crate) fn fold_everything(&mut self, fold: bool, cx: &mut Context<Self>) {
        if self.searching() {
            return;
        }
        self.user_folded = None;
        self.update_folds(cx, move |_, keys, kids, folds| {
            if fold {
                md_studio_structure::outline::fold_all(keys, kids, folds);
            } else {
                for k in keys.iter().flatten() {
                    folds.remove(k);
                }
            }
            true
        });
    }

    /// 펼친(접을 것이 있는데 안 접힌) 제목·그림/표 묶음이 있는가.
    #[cfg(test)]
    fn any_expanded(&self, cx: &App) -> bool {
        let Some(tab) = self.active_tab(cx) else { return false };
        md_studio_structure::outline::any_expanded(&self.keys, &self.kids, &tab.read(cx).files.outline_folds)
    }

    /// 캐럿 줄의 그림(그 줄 첫 것) 또는 표.
    fn current_mark_row(&self) -> Option<usize> {
        current_figure(&self.rows, self.caret_line).or_else(|| current_table(&self.rows, self.caret_line))
    }

    /// 강조할 줄들: 목록에 초점이 있고 고른 줄이 있으면 그 줄 하나, 아니면 캐럿 절의 제목 + 캐럿 줄의 그림 + 캐럿 줄을 품은 표
    /// (각각 접혀 숨었으면 보이는 가장 가까운 조상 — 접힌 묶음이면 그 묶음 머리 줄).
    fn highlights(&self, focused: bool) -> Vec<usize> {
        if focused && let Some(s) = self.selected {
            return vec![self.nearest_visible(s)];
        }
        let mut out: Vec<usize> = Vec::with_capacity(3);
        let found = [
            current_heading(&self.rows, self.caret_line),
            current_figure(&self.rows, self.caret_line),
            current_table(&self.rows, self.caret_line),
        ];
        for i in found.into_iter().flatten().map(|i| self.nearest_visible(i)) {
            if !out.contains(&i) {
                out.push(i);
            }
        }
        out
    }

    /// 보이게 굴릴 줄: 고른 줄, 아니면 캐럿 줄의 그림·표, 아니면 캐럿 절의 제목.
    fn scroll_target(&self, focused: bool) -> Option<usize> {
        if focused && let Some(s) = self.selected {
            return Some(self.nearest_visible(s));
        }
        self.current_mark_row().or_else(|| current_heading(&self.rows, self.caret_line)).map(|i| self.nearest_visible(i))
    }

    /// 제목 끌기의 「끝」 자리: 목차 묶음 바로 뒤 묶음 머리 줄(없으면 맨 끝 빈 자리 `rows.len()`). 목차 묶음이 없으면 `None`.
    fn end_drop_target(&self) -> Option<usize> {
        #[cfg(test)]
        COUNTS.with(|c| c.borrow_mut().1 += 1);
        if !matches!(self.rows.first().map(|r| r.kind), Some(RowKind::Group(Group::Headings))) {
            return None;
        }
        Some(self.rows.iter().skip(1).position(|r| matches!(r.kind, RowKind::Group(_))).map_or(self.rows.len(), |p| p + 1))
    }

    /// `i`가 접혀 숨었으면 보이는 가장 바깥의 접힌 조상(그 줄이 `i`를 숨긴다).
    fn nearest_visible(&self, i: usize) -> usize {
        if self.visible.binary_search(&i).is_ok() {
            return i;
        }
        heading_ancestors(&self.rows, i).into_iter().rev().find(|a| self.folded.get(*a).copied().unwrap_or(false)).unwrap_or(i)
    }

    /// 연결된 문서를 연다: 위키링크와 같은 규칙(문서 옆 → 탐색기 뿌리 → 이름 뒤지기, `#제목` 앵커, 없으면 「만들까요?」).
    /// 목차를 갱신하는 중에 탭을 바꾸지 않도록 그리기가 끝난 뒤에 한다.
    fn open_linked(target: String, window: &mut Window, cx: &mut App) {
        window.defer(cx, move |window, cx| {
            crate::nav_links::follow(md_studio_nav::resolve::Clicked::Doc { target, wiki: false }, window, cx);
        });
    }

    /// 목차 줄의 원문 줄로 간다 — 보이는 줄이 지금 편집기의 것일 때만(탭을 막 옮겨 이전 탭 목차가 남아 있으면 그 줄 번호로 다른
    /// 문서의 캐럿을 옮기지 않는다).
    fn jump(&self, line: usize, window: &mut Window, cx: &mut App) {
        let now = crate::editor_ops::active_editor(cx).map(|e| e.entity_id());
        if now.is_none() || self.shown.map(|(id, _)| id) != now {
            return;
        }
        let _ = self.area.update(cx, |a, cx| a.jump_to_line(line, window, cx));
    }

    fn row_label(row: &Row) -> String {
        #[cfg(test)]
        COUNTS.with(|c| c.borrow_mut().0 += 1);
        match row.kind {
            RowKind::Heading(_) => {
                if row.text.is_empty() {
                    "—".into()
                } else {
                    row.text.clone()
                }
            }
            RowKind::Table if row.text.is_empty() => t!("outline.table", n = row.number),
            RowKind::Table => t!("outline.table-named", n = row.number, name = row.text.clone()),
            RowKind::Figure if row.text.is_empty() => t!("outline.figure", n = row.number),
            RowKind::Figure => t!("outline.figure-named", n = row.number, name = row.text.clone()),
            // 연결된 문서: 앞맺음 `links:` 에 적은 대상 그대로
            RowKind::Link => row.text.clone(),
            RowKind::Group(g) => {
                let name = match g {
                    Group::Headings => t!("outline.group-headings"),
                    Group::Figures => t!("outline.group-figures"),
                    Group::Tables => t!("outline.group-tables"),
                    Group::Links => t!("outline.group-links"),
                };
                t!("outline.group-count", name = name, n = row.number)
            }
        }
    }

    /// 목차 쪽. 줄은 보이는 것만 그린다(`uniform_list` — 큰 문서는 제목이 수천 개라 통째로 그리면 그리기마다 수백 ms 였다).
    /// 접힌 제목의 하위는 [`Self::visible`]에서 이미 빠져 있다.
    fn render_outline(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.sync_visible(cx);
        let bar = self.toolbar(cx);
        if self.rows.is_empty() {
            return v_flex().size_full().child(bar).child(chrome::EmptyState::new(t!("outline.empty")).icon(Lucide::ListTree)).into_any_element();
        }
        if self.searching() && self.search.found.as_ref().is_some_and(|(g, _, f)| *g == self.rows_gen && f.visible.is_empty()) {
            return v_flex()
                .size_full()
                .child(bar)
                .child(chrome::EmptyState::new(t!("outline.no-match")).icon(Lucide::SearchX).debug_selector("md-outline-no-match"))
                .into_any_element();
        }
        if self.selected.is_some_and(|s| s >= self.rows.len()) {
            self.selected = None;
        }
        if self.scroll_pending {
            self.scroll_pending = false;
            let focused = self.focus.contains_focused(window, cx);
            if let Some(pos) = self.scroll_target(focused).and_then(|h| self.visible.binary_search(&h).ok()) {
                self.list_scroll.scroll_to_item(pos, ScrollStrategy::Nearest);
            }
        }
        // 맨 끝 한 줄 더: 빈 자리(여기 놓으면 문서 끝으로)
        let count = self.visible.len() + 1;
        let list = div()
            .id("md-outline-list")
            .key_context(format!("MdOutline {}", lk::LIST_CONTEXT).as_str())
            .track_focus(&self.focus)
            .role(Role::Tree)
            .aria_label(SharedString::from(t!("outline.list")))
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.type_ahead(ev, cx)))
            // 목록 어디를 눌러도 목록에 초점(빈 자리·▸/▾ 는 그대로 남고, 줄 누르기는 가기가 편집기로 옮긴다)
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.focus.focus(window, cx)))
            // 오른쪽 누르기: 줄이면 그 줄의 처리기가 메뉴 대상을 먼저 적는다(안쪽 먼저) — 빈 자리면 지운다
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, window, cx| {
                    this.focus.focus(window, cx);
                    if !std::mem::take(&mut this.menu_hit) {
                        crate::outline_menu::clear_target(cx);
                    }
                }),
            )
            .child(
                uniform_list(
                    "md-outline-rows",
                    count,
                    cx.processor(|this, range: std::ops::Range<usize>, window, cx| {
                        let focused = this.focus.contains_focused(window, cx);
                        let hl = this.highlights(focused);
                        // 제목 끌기의 끝 자리(목차 묶음 바로 뒤 묶음 머리 줄, 없으면 맨 끝 빈 자리) — 줄마다 다시 세지 않는다
                        let end_drop = this.end_drop_target();
                        range.map(|ix| this.outline_row(ix, &hl, focused, end_drop, cx)).collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.list_scroll)
                .size_full(),
            )
            .vertical_scrollbar(&self.list_scroll)
            .context_menu(|menu, window, cx| match crate::outline_menu::target_group(cx) {
                Some(group) => lumi_shell::fill_popup_menu_in(menu, group, window, cx),
                None => menu,
            });
        let root = v_flex().size_full().child(bar).child(list);
        Self::list_actions(root, cx).into_any_element()
    }

    /// 목차의 보이는 `ix`번째 줄(`ix == visible.len()` 이면 맨 끝 빈 자리). `hl` = 강조할 줄들(`rows` 차례), `end_drop` =
    /// [`Self::end_drop_target`](그리기마다 한 번 센다).
    fn outline_row(&self, ix: usize, hl: &[usize], focused: bool, end_drop: Option<usize>, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (fg, muted, hover, drop_bg, drop_line) = (theme.foreground, theme.muted_foreground, theme.list_hover, theme.list_active, theme.primary);
        let row_h = layout::row_h(cx);
        let this = cx.entity().downgrade();
        let Some(&i) = self.visible.get(ix) else {
            let end = self.rows.len();
            // 연결된 문서는 맨 아래 묶음 — 마지막 연결 줄(보일 때만)이 끌 수 있는 꼴이면 여기 놓으면 그 뒤로
            let last_link = end
                .checked_sub(1)
                .filter(|&l| self.rows[l].kind == RowKind::Link && self.visible.last() == Some(&l) && !self.searching())
                .and_then(|l| self.link_forms.get(l).copied().flatten().map(|f| (l, f)));
            let this_link = this.clone();
            return div()
                .id("outline-end")
                .debug_selector(|| "md-outline-end".into())
                .h(row_h)
                .w_full()
                .when(end_drop == Some(end), |d| {
                    d.drag_over::<DraggedRow>(move |s, _, _, _| s.bg(drop_bg).border_t_2().border_color(drop_line)).on_drop(move |d: &DraggedRow, window, cx| {
                        let from = d.0;
                        let _ = this.update(cx, |p, cx| p.reorder(from, end, window, cx));
                    })
                })
                .when_some(last_link, |d, (last, form)| {
                    d.drag_over::<DraggedLink>(move |s, d, _, _| if d.form == form && d.row != last { s.bg(drop_bg).border_t_2().border_color(drop_line) } else { s })
                        .on_drop(move |d: &DraggedLink, window, cx| {
                            if d.form == form {
                                let from = d.row;
                                let _ = this_link.update(cx, |p, cx| p.move_link(from, last, true, window, cx));
                            }
                        })
                })
                .into_any_element();
        };
        let r = &self.rows[i];
        let line = r.line;
        // 연결된 문서 줄: 누르면 그 문서를 연다(없으면 위키링크처럼 「만들까요?」)
        let link_target = (r.kind == RowKind::Link).then(|| r.text.clone());
        // 끌어 옮길 수 있는 연결 줄의 꼴(연결이 여럿인 줄은 없음 — 끌지도, 그 위에 놓지도 못한다)
        let link_form = self.link_forms.get(i).copied().flatten();
        let icon = match r.kind {
            RowKind::Heading(1) => Lucide::Heading1,
            RowKind::Heading(2) => Lucide::Heading2,
            RowKind::Heading(3) => Lucide::Heading3,
            RowKind::Heading(4) => Lucide::Heading4,
            RowKind::Heading(5) => Lucide::Heading5,
            RowKind::Heading(_) => Lucide::Heading6,
            RowKind::Table => Lucide::Table,
            RowKind::Figure => Lucide::Image,
            RowKind::Group(Group::Headings) => Lucide::ListTree,
            RowKind::Group(Group::Figures) => Lucide::Images,
            RowKind::Group(Group::Tables) => Lucide::Table,
            RowKind::Link => Lucide::FileText,
            RowKind::Group(Group::Links) => Lucide::Link,
        };
        let label = Self::row_label(r);
        let heading = matches!(r.kind, RowKind::Heading(_));
        let group = matches!(r.kind, RowKind::Group(_));
        // 놓을 자리: 목차 묶음의 제목 줄과 끝 자리(목차 묶음 바로 뒤 묶음 머리 줄)만
        let drop_here = heading || (group && end_drop == Some(i));
        let searching = self.searching();
        // 찾는 중에는 접기 화살표를 두지 않는다(보이는 줄은 찾은 줄과 조상 — 접어도 바뀌지 않는다)
        let kid = self.kids.get(i).copied().unwrap_or(false) && !searching;
        let folded = self.folded.get(i).copied().unwrap_or(false);
        // 이름이 잘려 보이면 마우스를 올렸을 때 전체 이름(재기는 툴팁이 뜰 때 한 번 — 굴릴 때는 폭만 적는다)
        let label: SharedString = label.into();
        let probe = lumi_shell::trunc_tip::LabelProbe::new();
        let label_el: AnyElement = match self.search.found.as_ref().filter(|(g, _, _)| searching && *g == self.rows_gen) {
            Some((_, words, f)) if f.matched.get(i).copied().unwrap_or(false) => {
                let style = HighlightStyle { font_weight: Some(FontWeight::SEMIBOLD), color: Some(drop_line), ..Default::default() };
                let ranges: Vec<_> = match_ranges(&label, words).into_iter().map(|r| (r, style)).collect();
                div().relative().truncate().child(probe.element()).child(StyledText::new(label.clone()).with_highlights(ranges)).into_any_element()
            }
            _ => div().relative().truncate().child(probe.element()).child(label.clone()).into_any_element(),
        };
        // 들여쓰기 한 단 = 화살표 칸 폭(작은 아이콘). 화살표가 없는 줄도 같은 폭의 빈 칸을 둔다
        let slot = IconSize::Small.px(cx);
        let chevron = div()
            .id(("outline-fold", i))
            .debug_selector(move || format!("md-outline-fold-{i}"))
            .flex_none()
            .size(slot)
            .flex()
            .items_center()
            .justify_center()
            .when(kid, |d| {
                let this = this.clone();
                d.cursor_pointer()
                    .role(Role::Button)
                    .aria_label(SharedString::from(if folded { t!("outline.expand") } else { t!("outline.collapse") }))
                    .child(chrome::icon(if folded { Lucide::ChevronRight } else { Lucide::ChevronDown }, IconSize::Small, cx).text_color(muted))
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        let _ = this.update(cx, |p, cx| {
                            p.focus.focus(window, cx);
                            p.selected = Some(i);
                            p.set_folded(i, !folded, cx);
                        });
                    })
            });
        let this_click = this.clone();
        let this_drop = this.clone();
        let this_menu = this.clone();
        let mut el = div()
            .id(("outline-row", i))
            .debug_selector(move || format!("md-outline-row-{i}"))
            .role(Role::TreeItem)
            .aria_label(SharedString::from(label.clone()))
            .aria_level(r.depth + 1)
            .aria_selected(hl.contains(&i))
            .when(kid, |d| d.aria_expanded(!folded))
            .h(row_h)
            .w_full()
            .flex()
            .items_center()
            .gap_1()
            .pl(layout::gap_icon(cx) + slot * r.depth as f32)
            .pr_2()
            .cursor_pointer()
            .text_color(if heading || group { fg } else { muted })
            .when(r.kind == RowKind::Heading(1) || group || hl.contains(&i), |d| d.font_weight(FontWeight::SEMIBOLD))
            .text_ui()
            // 선택 줄 바탕은 탐색기와 같은 공용 규칙(초점이 없으면 흐린 선택색), 고르지 않은 줄만 마우스 올림 바탕
            .when_some(chrome::row_bg(hl.contains(&i), focused, cx), |d, bg| d.bg(bg))
            .when(!hl.contains(&i), move |d| d.hover(move |s| s.bg(hover)))
            .child(chevron)
            .child(chrome::icon(icon, IconSize::Small, cx).text_color(muted))
            .child(label_el)
            .tooltip_when(probe.tooltip(label.clone()))
            // 오른쪽 누르기: 그 줄을 고르고 그 줄 종류의 문맥 메뉴 대상을 적는다(메뉴는 목록의 context_menu 가 연다)
            .on_mouse_down(MouseButton::Right, move |_, _, cx| {
                let _ = this_menu.update(cx, |p, cx| {
                    p.selected = Some(i);
                    p.menu_hit = true;
                    let target = p.menu_target(i, cx);
                    crate::outline_menu::set_target(target, cx);
                    cx.notify();
                });
            })
            // 누르면 그 줄로 가고 초점은 편집기로(예전 그대로). 목록에 초점을 두려면 ▸/▾ 나 목록 빈 자리를 누른다.
            // 묶음 머리 줄은 누르면 접고 편다(초점은 목록에)
            .on_click(move |_, window, cx| {
                let _ = this_click.update(cx, |p, cx| {
                    p.selected = Some(i);
                    if group {
                        p.focus.focus(window, cx);
                        p.set_folded(i, !folded, cx);
                    } else if let Some(target) = link_target.clone() {
                        Self::open_linked(target, window, cx);
                    } else {
                        p.jump(line, window, cx);
                    }
                });
            })
            // 놓을 자리 표시: 그 줄 위의 선(= 그 줄 앞에 놓는다. 접힌 제목 위면 그 절 앞 — 안으로 넣지 않는다)
            .when(drop_here && !searching, |d| {
                d.drag_over::<DraggedRow>(move |s, _, _, _| s.bg(drop_bg).border_t_2().border_color(drop_line)).on_drop(move |d: &DraggedRow, window, cx| {
                    let from = d.0;
                    let _ = this_drop.update(cx, |p, cx| p.reorder(from, i, window, cx));
                })
            });
        if heading && !searching {
            let label = label.clone();
            el = el.on_drag(DraggedRow(i), move |_, _, _, cx| {
                let text = label.to_string();
                cx.new(|_| DragGhost(text, Lucide::Heading))
            });
        }
        // 연결된 문서: 같은 꼴의 연결 줄 위에 놓으면 그 줄 앞으로(놓을 자리 표시는 같은 꼴일 때만)
        if let Some(form) = link_form.filter(|_| !searching) {
            let this_link = this.clone();
            el = el
                .drag_over::<DraggedLink>(move |s, d, _, _| if d.form == form && d.row != i { s.bg(drop_bg).border_t_2().border_color(drop_line) } else { s })
                .on_drop(move |d: &DraggedLink, window, cx| {
                    if d.form == form {
                        let from = d.row;
                        let _ = this_link.update(cx, |p, cx| p.move_link(from, i, false, window, cx));
                    }
                })
                .on_drag(DraggedLink { row: i, form }, move |_, _, _, cx| {
                    let text = label.to_string();
                    cx.new(|_| DragGhost(text, Lucide::FileText))
                });
        }
        el.into_any_element()
    }

    /// 목차가 글보다 늦어 옮기지 않았다고 알리고 다시 훑게 한다.
    fn stale(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.push_notification(Notification::info(t!("outline.reorder-stale")), cx);
        self.shown = None;
        self.cache.clear();
        cx.notify();
    }

    /// 연결된 문서 `from`번째 줄을 `to`번째 줄의 앞(`after` 면 뒤)으로 옮긴다(둘 다 `rows` 차례) — 원문의 연결 줄을 옮기는 편집 한 번.
    /// 목차가 글보다 늦으면(두 줄의 연결이 원문의 그 줄에 없으면) 옮기지 않고 알린다. 읽기 전용 탭은 `replace_range` 가 거절한다.
    fn move_link(&mut self, from: usize, to: usize, after: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(a), Some(b)) = (self.rows.get(from).cloned(), self.rows.get(to).cloned()) else { return };
        let Some(text) = crate::editor_ops::text(cx) else { return };
        let links = front_links(&text);
        let fresh = |r: &Row| r.kind == RowKind::Link && links.iter().any(|(l, t)| *l == r.line && *t == r.text);
        if !fresh(&a) || !fresh(&b) {
            self.stale(window, cx);
            return;
        }
        let Some((edit, at)) = move_link_line(&text, a.line, b.line, after) else { return };
        // 캐럿은 옮긴 줄 맨 앞(넣은 글 안 자리)
        let first = text[..edit.range.start].matches('\n').count();
        let caret = line_offset(&edit.text, at - first);
        if crate::editor_ops::replace_range(edit.range, &edit.text, Some(caret), window, cx) {
            self.selected = None;
        }
    }

    /// 목차 `from`번째 제목 무리를 `to`번째 줄 앞으로 옮긴다(둘 다 `rows` 차례 — 접혀 숨은 하위도 무리에 든다).
    fn reorder(&mut self, from: usize, to: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(order) = drag_order(&self.rows, from, to) else { return };
        let Some(text) = crate::editor_ops::text(cx) else { return };
        let moved = self.rows[from].line;
        let Some(r) = reorder_sections(&text, &order, moved) else {
            self.stale(window, cx);
            return;
        };
        let start = line_offset(&text, r.from_line);
        if crate::editor_ops::replace_range(start..text.len(), &r.lines.join("\n"), Some(0), window, cx) {
            self.selected = None;
            let _ = self.area.update(cx, |a, cx| a.jump_to_line(r.moved_at, window, cx));
        }
    }

}

/// 줄(0부터) 시작 바이트. 줄 수를 넘으면 글 끝.
pub(crate) fn line_offset(text: &str, line: usize) -> usize {
    if line == 0 {
        return 0;
    }
    text.match_indices('\n').nth(line - 1).map_or(text.len(), |(i, _)| i + 1)
}

impl Render for OutlinePanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.watch(cx);
        self.refresh(cx);
        let body = self.render_outline(window, cx);
        div().id("md-outline").size_full().child(body)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn line_offsets() {
        let t = "가\nb\n\nd";
        assert_eq!(super::line_offset(t, 0), 0);
        assert_eq!(super::line_offset(t, 1), 4);
        assert_eq!(super::line_offset(t, 3), 7);
        assert_eq!(super::line_offset(t, 9), t.len());
    }
}
