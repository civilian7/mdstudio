//! 메뉴 판정용 전역 사본(`has_docs`의 넓힌 꼴). 메뉴의 `enabled_when`·`checked`·`dynamic_label` 은 메뉴를 다시 만들 때마다
//! 불리고, 그 시점이 탭 영역·탭·편집기를 갱신하는 도중일 수 있다 — 그때 그 엔터티를 `read`하면 GPUI 가
//! "already being updated" 로 패닉한다(UI 시험 `reentry`). 그래서 판정은 이 사본만 읽는다.
//!
//! 탭 영역이 그릴 때마다 다시 떠서, 바뀌었으면 전역에 두고 메뉴를 (미뤄서) 다시 만든다.

use gpui_kit::*;

use super::DocArea;

/// 탭 영역의 메뉴 판정용 상태.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct DocsState {
    /// 열린 탭 수.
    pub count: usize,
    /// 고른 탭 차례.
    pub selected: usize,
    /// 지금 탭.
    pub active: Option<EntityId>,
    /// 지금 탭에 파일 경로가 있다.
    pub active_path: bool,
    /// 지금 탭이 묶음 문서(.textbundle/.textpack)다.
    pub active_bundle: bool,
    /// 지금 탭이 고정 탭이다.
    pub active_pinned: bool,
    /// 지금 탭(일하던 칸)에 고른 글이 있다(그린 때 기준).
    pub active_selection: bool,
    /// 수정된 탭이 하나라도 있다.
    pub any_dirty: bool,
    /// 창 메뉴 열린 문서 목록(탭 차례, 처음 [`WINDOW_DOC_SLOTS`]개, 수정됐으면 `*`).
    pub titles: Vec<String>,
    /// 지금 탭의 편집기가 나뉘어 있다(나누기 해제).
    pub active_split: bool,
    /// 지금 탭 캐럿 자리의 개체(표·HTML 표·링크·수식) — 메뉴 흐림용(`crate::menu_ctx`).
    pub caret: crate::menu_ctx::CaretFlags,
    /// 지금 탭(주 칸)에 실행 취소·다시 실행 기록이 있다.
    pub can_undo: bool,
    pub can_redo: bool,
    /// 지금 탭(일하던 칸)의 북마크: 비트 n = 번호 n(1~9), 비트 0 = 하나라도 있다.
    pub bookmarks: u16,
    /// 여러 탭 닫기가 닫을 탭이 있다(고정 탭은 빠진다 — `close_many`): 다른 탭·오른쪽 탭·저장한 탭·모두.
    pub closable: [bool; 4],
    /// 지금 탭이 플러그인 코드 탭이다(`plugin.run`·`plugin.info` 의 켜짐 판정).
    pub active_plugin: bool,
    /// 지금 탭이 마크다운 문서다(서식·삽입·표·미리보기 명령의 켜짐 판정 — `doc_kind.rs`).
    pub active_markdown: bool,
    /// 지금 탭에 찾을 글이 있다(다음·이전 찾기), 고친 적이 있다(마지막 편집 위치로), 제목 줄이 있다(다음·이전 제목),
    /// 수정됐다(저장) — 2026-11-13 사용자: 해당 없는 명령이 켜져 있었다.
    pub searching: bool,
    pub last_edit: bool,
    pub headings: bool,
    pub active_dirty: bool,
    /// 홈 탭이 열려 있다 / 지금 탭이다(이때 `active` 는 없다 — 문서 명령은 흐림, 닫기는 홈을 닫는다).
    pub home_open: bool,
    pub home_active: bool,
}

/// 창 메뉴 끝 열린 문서 칸 수(원본 `FWindowSlots: array[0..9]`).
pub const WINDOW_DOC_SLOTS: usize = 10;

impl Global for DocsState {}

/// 지금 사본(없으면 빈 상태).
pub fn docs_state(cx: &App) -> DocsState {
    cx.try_global::<DocsState>().cloned().unwrap_or_default()
}

impl DocArea {
    /// 사본을 뜬다(탭 영역이 그릴 때 — 이때 탭·편집기는 빌려 있지 않다).
    pub(super) fn docs_state_now(&self, cx: &App) -> DocsState {
        let home_active = self.home_active();
        let active_tab = self.active();
        let active = active_tab.as_ref();
        // 홈이 앞이면 고른 문서가 없다: 여러 탭 닫기는 「홈 말고 모두」(홈은 맨 앞이라 오른쪽 = 모두)
        let cur = (!home_active).then_some(self.selected);
        let (active_path, active_bundle, active_pinned, active_selection) = active.map_or((false, false, false, false), |t| {
            let t = t.read(cx);
            let sel = t.editor().read(cx).selected_range();
            (t.path().is_some(), t.files.bundle.is_some(), t.files.pinned, sel.start < sel.end)
        });
        let editing = active.map(|t| crate::menu_ctx::editor_state_of(t, cx)).unwrap_or_default();
        let mut closable = [false; 4];
        for (i, t) in self.tabs.iter().enumerate() {
            let t = t.read(cx);
            if t.files.pinned {
                continue;
            }
            closable[0] |= Some(i) != cur;
            closable[1] |= cur.is_none_or(|c| i > c);
            closable[2] |= !t.is_dirty();
            closable[3] = true;
        }
        DocsState {
            count: self.tabs.len(),
            selected: self.selected,
            active: active.map(|t| t.entity_id()),
            active_path,
            active_bundle,
            active_pinned,
            active_selection,
            any_dirty: self.tabs.iter().any(|t| t.read(cx).is_dirty()),
            titles: self
                .tabs
                .iter()
                .take(WINDOW_DOC_SLOTS)
                .map(|t| {
                    let t = t.read(cx);
                    // 탭 줄과 같은 이름(문서 제목이 있으면 제목, 없으면 파일 이름 — 2026-11-12 사용자 「창 메뉴도 통일」)
                    let name = t.tab_label(cx);
                    if t.is_dirty() { format!("{name} *") } else { name }
                })
                .collect(),
            active_split: editing.split,
            caret: editing.caret,
            can_undo: editing.can_undo,
            can_redo: editing.can_redo,
            bookmarks: editing.bookmarks,
            closable,
            active_plugin: active.is_some_and(|t| t.read(cx).is_plugin()),
            active_markdown: active.is_some_and(|t| t.read(cx).is_markdown()),
            searching: editing.searching,
            last_edit: editing.last_edit,
            headings: editing.headings,
            active_dirty: editing.dirty,
            home_open: self.home_open(),
            home_active,
        }
    }

    /// 바뀌었으면 전역에 두고 메뉴를 다시 만든다(미뤄서). 바뀌었는지를 돌려준다.
    pub(super) fn publish_docs_state(&self, cx: &mut App) -> bool {
        let now = self.docs_state_now(cx);
        if cx.try_global::<DocsState>() == Some(&now) {
            return false;
        }
        let doc_active = now.count > 0 && !now.home_active;
        cx.set_global(now);
        cx.defer(lumi_shell::refresh_menus);
        cx.defer(move |cx| follow_bottom_dock(doc_active, 0, cx));
        true
    }
}

/// 문서 없이 홈만 있거나 탭이 하나도 없으면 아래 도크(찾기·문제·터미널·메시지)를 접어 두고, 문서가 열리면 되돌린다
/// (2026-11-14 사용자). **「문서가 있다/없다」가 바뀔 때만** 움직인다 — 그 사이 사용자가 도크를 열고 닫은 것은 건드리지 않는다.
/// 접은 것이 우리 때문일 때만 되돌린다. 지난 그리기의 사본은 늦을 수 있어(앱 시작 때 확인) 열고 닫기는 실행 시점의 실제
/// 상태를 보는 `set_tool_window_open` 으로 한다.
#[derive(Default)]
struct DockFollow {
    /// 마지막으로 맞춘 「문서 있음」. 처음(None)은 바뀐 것으로 친다.
    last: Option<bool>,
    /// 접은 것이 우리 때문인가.
    hidden_by_us: bool,
}
impl Global for DockFollow {}

fn follow_bottom_dock(doc_active: bool, tries: u32, cx: &mut App) {
    let snap = lumi_shell::dock::snapshot(cx);
    // 앱을 막 띄운 때는 아직 작업 영역 도크가 없을 수 있다 — 생길 때까지 0.1초 간격으로 다시 본다(최대 5초)
    // 주 창이 아직 등록되지 않았으면 열고 닫기 명령이 버려진다 — 그것도 기다린다(2026-11-14 실제 화면 확인에서 발견)
    if !snap.dock_has_panels(lumi_shell::ToolSide::Bottom) || !lumi_shell::workbench_ready(cx) {
        if tries < 50 {
            cx.spawn(async move |cx| {
                cx.background_executor().timer(std::time::Duration::from_millis(100)).await;
                let _ = cx.update(|cx| follow_bottom_dock(doc_active, tries + 1, cx));
            })
            .detach();
        }
        return;
    }
    // 그 사이 상태가 바뀌었으면 지금 상태를 따른다
    let doc_active = cx.try_global::<DocsState>().map_or(doc_active, |d| d.count > 0 && !d.home_active);
    let st = cx.default_global::<DockFollow>();
    if st.last == Some(doc_active) {
        return;
    }
    st.last = Some(doc_active);
    if !doc_active {
        let open = snap.dock_open(lumi_shell::ToolSide::Bottom);
        st.hidden_by_us = open;
        if open {
            lumi_shell::set_tool_window_open(cx, lumi_shell::ToolSide::Bottom, false);
        }
    } else if std::mem::take(&mut st.hidden_by_us) {
        lumi_shell::set_tool_window_open(cx, lumi_shell::ToolSide::Bottom, true);
    }
}
