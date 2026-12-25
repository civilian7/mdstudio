//! 「점검 결과」 도구 창(아래 도크 탭, 2026-11-14 사용자: 「플러그인을 실행하면 결과가 로그창에만 보이니 효용이 없다」).
//!
//! 점검형 플러그인이 `sc.findings.add` 로 낸 발견 사항을 **플러그인 이름으로 묶어** 보인다. 「문제」 탭은 지금 문서 편집기의 린트
//! 진단 하나를 그대로 비추는 창이라(탭을 바꾸면 따라 바뀐다) 여러 파일에 걸친 플러그인 결과를 섞지 않고 같은 모양의 탭을 따로 둔다.
//!
//! - 묶음 머리 행: 플러그인 이름 · 문제 수 · 실행 시각(누르면 접기/펴기). 그 아래 행: 심각도 아이콘 · 메시지 · 파일 · `줄 3, 열 5`.
//! - 다시 실행하면 **그 플러그인 묶음만** 바뀐다(문제가 없으면 묶음이 사라진다). 새 묶음이 맨 위.
//! - 누르기·Space = 그 파일·줄로 가고 초점은 목록, 두 번 누르기·Enter = 그 자리로 가며 편집기 초점. 열린 탭(저장하지 않은 문서 포함)은
//!   그 탭으로, 닫힌 파일은 열고, 문서가 아닌 파일(그림 등)은 탐색기(파일 관리자)에서 보인다.
//! - 공용 목록 키(`list.*`): ↑↓·PgUp/Dn·Home/End, Ctrl+C 복사. 오른쪽 누르기 메뉴: 이동 · 복사 · 이 묶음 지우기 · 모두 지우기.
//! - 탭 이름 뒤 개수 배지. 기록은 앱을 끄면 사라진다.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::highlighter::DiagnosticSeverity;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, v_flex};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_report_list::{Cell, Column, ReportDelegate, ReportEvent, ReportList, RowKey, RowKind};
use lumi_shell::chrome::{self, Bar, EmptyState, Tone};
use lumi_shell::list_keys as lk;
use lumi_theme::TextRoleExt as _;

use crate::area::AreaHandle;
use crate::tab::MdTab;

gpui_kit::actions!(md_findings, [RemoveGroup, ClearFindings]);

/// 아래 도크 탭 ID.
pub(crate) const TAB: &str = "plugin-findings";

/// 발견 사항 하나(화면 쪽 — 문서 번호를 탭으로 바꿔 둔 것).
#[derive(Clone)]
pub(crate) struct Item {
    pub severity: DiagnosticSeverity,
    pub message: String,
    pub path: Option<PathBuf>,
    /// 파일 칸에 보일 이름(파일 이름 또는 탭 제목).
    pub label: String,
    /// 1부터.
    pub line: Option<usize>,
    /// 1부터(코드 포인트).
    pub column: Option<usize>,
    /// 실행 때 열려 있던(또는 실행이 연) 탭 — 저장하지 않은 문서도 찾아간다.
    pub tab: Option<WeakEntity<MdTab>>,
}

/// 플러그인 하나의 묶음.
#[derive(Clone)]
pub(crate) struct Group {
    /// 플러그인 id(소문자) — 다시 실행하면 이것으로 바꾼다.
    pub id: String,
    pub name: String,
    /// 실행 시각(`HH:MM:SS`).
    pub time: String,
    pub items: Vec<Item>,
    /// 한도를 넘어 버린 수.
    pub dropped: usize,
}

/// 모든 묶음(새것이 앞).
#[derive(Default)]
pub(crate) struct Findings(Vec<Group>);
impl Global for Findings {}

pub(crate) fn severity_of(s: &str) -> DiagnosticSeverity {
    match s {
        "error" => DiagnosticSeverity::Error,
        "info" => DiagnosticSeverity::Info,
        _ => DiagnosticSeverity::Warning,
    }
}

/// 그 플러그인의 묶음을 바꾼다(발견 사항이 없으면 지운다). 바뀐 뒤 묶음의 항목 수.
pub(crate) fn replace_group(group: Group, cx: &mut App) -> usize {
    let n = group.items.len();
    let g = cx.default_global::<Findings>();
    g.0.retain(|x| !x.id.eq_ignore_ascii_case(&group.id));
    if n > 0 {
        g.0.insert(0, group);
    }
    n
}

/// 묶음들(시험).
#[cfg(test)]
pub(crate) fn groups(cx: &App) -> Vec<Group> {
    cx.try_global::<Findings>().map(|f| f.0.clone()).unwrap_or_default()
}

fn total(cx: &App) -> usize {
    cx.try_global::<Findings>().map_or(0, |f| f.0.iter().map(|g| g.items.len()).sum())
}

fn remove_group(id: &str, cx: &mut App) {
    cx.default_global::<Findings>().0.retain(|g| !g.id.eq_ignore_ascii_case(id));
}

fn clear_all(cx: &mut App) {
    cx.set_global(Findings::default());
}

/// 그 발견 사항의 자리로 간다(열린 탭이면 그 탭, 아니면 파일을 연다 — 문서가 아니면 파일 관리자에서 보인다). `focus_editor` 가
/// 아니면 편집기로 초점을 옮기지 않는다(부르는 쪽이 목록에 돌려놓는다).
pub(crate) fn go_to(item: &Item, window: &mut Window, cx: &mut App) {
    let Some(area) = AreaHandle::get(cx) else { return };
    let same = |t: &Entity<MdTab>, p: &Path, cx: &App| t.read(cx).path().is_some_and(|q| crate::bundle_save::same_path(q, p));
    let mut tab = item.tab.as_ref().and_then(WeakEntity::upgrade).filter(|t| area.read(cx).tabs().contains(t));
    if tab.is_none()
        && let Some(p) = &item.path
    {
        tab = area.read(cx).tabs().iter().find(|t| same(t, p, cx)).cloned();
        // 플러그인이 준 경로: UNC·장치·상대 경로는 디스크에 묻지도 않는다(존재 검사만으로 SMB 접속, docs/93 —
        // 플러그인 `check_document_path` 와 같은 규칙). 열린 탭과 같은 경로면 위에서 이미 찾았다.
        if tab.is_none() && !plugin_path_ok(p) {
            return;
        }
        if tab.is_none() {
            if crate::doc_kind::openable(p).is_none() || !p.is_file() {
                if p.exists() {
                    cx.reveal_path(p);
                }
                return;
            }
            area.update(cx, |a, cx| a.open_paths(vec![p.clone()], window, cx));
            tab = area.read(cx).tabs().iter().find(|t| same(t, p, cx)).cloned();
        }
    }
    let Some(tab) = tab else { return };
    if let Some(ix) = area.read(cx).tabs().iter().position(|t| *t == tab)
        && area.read(cx).active_tab().as_ref() != Some(&tab)
    {
        area.update(cx, |a, cx| a.select(ix, window, cx));
    }
    let Some(line) = item.line else { return };
    let text = tab.read(cx).text_lf(cx);
    let line0 = line - 1;
    let line_text = text.split('\n').nth(line0).unwrap_or("");
    let col = item.column.unwrap_or(1).saturating_sub(1);
    let byte = line_text.char_indices().nth(col).map_or(line_text.len(), |(b, _)| b);
    tab.update(cx, |t, cx| t.select_line_range(line0, Some(byte..byte), window, cx));
}

/// 발견 사항 경로를 디스크에 물어도 되는가: 로컬 절대 경로만(UNC `\\서버\…`·`//서버/…`·장치 `\\?\…`·`\??\…`·상대 경로 거절).
fn plugin_path_ok(p: &Path) -> bool {
    !md_studio_insert::path_guard::is_network_or_device_path(p) && p.is_absolute()
}

/// 목록 행: 묶음 머리 또는 (묶음, 항목).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Group(usize),
    Item(usize, usize),
}

pub(crate) struct FindingsPanel {
    rows: Vec<Row>,
    /// 접은 묶음(플러그인 id).
    collapsed: BTreeSet<String>,
    focus: FocusHandle,
    list: Entity<ReportList>,
    _subs: Vec<Subscription>,
}

impl FindingsPanel {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let weak = cx.weak_entity();
        let menu_panel = weak.clone();
        let list = cx.new(|cx| {
            ReportList::new("md-finding-row", FindingRows(weak), columns(), cx).key_context("MdFindingsList").context_menu(move |menu, row, _, cx| {
                let Some(p) = menu_panel.upgrade() else { return menu };
                let (focus, item, group) = {
                    let p = p.read(cx);
                    let r = row.and_then(|r| p.rows.get(r).copied());
                    (p.focus.clone(), matches!(r, Some(Row::Item(..))), r.is_some())
                };
                menu.action_context(focus)
                    .menu_with_disabled(t!("findings.menu-go"), Box::new(lk::Activate), !item)
                    .menu_with_disabled(t!("findings.menu-copy"), Box::new(lk::Copy), row.is_none())
                    .separator()
                    .menu_with_disabled(t!("findings.menu-remove-group"), Box::new(RemoveGroup), !group)
                    .menu(t!("findings.menu-clear"), Box::new(ClearFindings))
            })
        });
        let focus = list.read(cx).focus_handle(cx);
        let subs = vec![
            cx.subscribe_in(&list, window, Self::on_list_event),
            cx.observe_global::<Findings>(|this, cx| {
                this.rows = this.build_rows(cx);
                this.list.update(cx, |l, cx| l.refresh(cx));
                cx.notify();
            }),
        ];
        let mut p = Self { rows: Vec::new(), collapsed: BTreeSet::new(), focus, list, _subs: subs };
        p.rows = p.build_rows(cx);
        p
    }

    fn build_rows(&self, cx: &App) -> Vec<Row> {
        let mut rows = Vec::new();
        for (gi, g) in groups_ref(cx).iter().enumerate() {
            rows.push(Row::Group(gi));
            if !self.collapsed.contains(&g.id) {
                rows.extend((0..g.items.len()).map(|ii| Row::Item(gi, ii)));
            }
        }
        rows
    }

    fn item_at(&self, row: usize, cx: &App) -> Option<Item> {
        match self.rows.get(row)? {
            Row::Item(g, i) => groups_ref(cx).get(*g)?.items.get(*i).cloned(),
            Row::Group(_) => None,
        }
    }

    fn group_id_at(&self, row: usize, cx: &App) -> Option<String> {
        let (Row::Group(g) | Row::Item(g, _)) = *self.rows.get(row)?;
        groups_ref(cx).get(g).map(|g| g.id.clone())
    }

    fn on_list_event(&mut self, _: &Entity<ReportList>, ev: &ReportEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            ReportEvent::Clicked { row, .. } | ReportEvent::Preview { row, .. } => self.open_row(*row, false, window, cx),
            ReportEvent::Activated { row, .. } => self.open_row(*row, true, window, cx),
            ReportEvent::GroupToggled { row, .. } => {
                if let Some(id) = self.group_id_at(*row, cx) {
                    if !self.collapsed.remove(&id) {
                        self.collapsed.insert(id);
                    }
                    self.rows = self.build_rows(cx);
                    self.list.update(cx, |l, cx| l.refresh(cx));
                    cx.notify();
                }
            }
            _ => {}
        }
    }

    /// 그 행의 자리로(`focus_editor` 가 아니면 초점은 목록에 남긴다).
    pub(crate) fn open_row(&mut self, row: usize, focus_editor: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.item_at(row, cx) else { return };
        go_to(&item, window, cx);
        if !focus_editor {
            self.focus.focus(window, cx);
        }
    }

    fn remove_selected_group(&mut self, _: &RemoveGroup, _: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.list.read(cx).cursor().and_then(|r| self.group_id_at(r, cx)) else { return };
        remove_group(&id, cx);
    }

    /// 시험: 보이는 행(묶음 머리는 `None`, 항목은 메시지).
    #[cfg(test)]
    pub(crate) fn rows_for_test(&self, cx: &App) -> Vec<Option<String>> {
        (0..self.rows.len()).map(|r| self.item_at(r, cx).map(|i| i.message)).collect()
    }
}

fn groups_ref(cx: &App) -> &[Group] {
    cx.try_global::<Findings>().map_or(&[], |f| f.0.as_slice())
}

impl Focusable for FindingsPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for FindingsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let count = total(cx);
        let groups = groups_ref(cx).len();
        let bar = chrome::panel_toolbar(Bar::Side, cx)
            .debug_selector(|| "md-findings-toolbar".into())
            .child(div().text_small().text_color(theme.muted_foreground).child(t!("findings.count", count = count as i64, groups = groups as i64)))
            .child(div().flex_1())
            .child(
                chrome::chip("md-findings-clear")
                    .icon(Lucide::Trash)
                    .label(t!("findings.clear"))
                    .debug_selector("md-findings-clear")
                    .build(cx)
                    .disabled(groups == 0)
                    .on_click(|_, _, cx| clear_all(cx)),
            );
        let body = if groups == 0 {
            div()
                .flex_1()
                .min_h_0()
                .child(EmptyState::new(t!("findings.empty")).icon(Lucide::ListChecks).hint(t!("findings.empty-hint")).debug_selector("md-findings-empty"))
                .into_any_element()
        } else {
            div().id("md-finding-list").relative().flex_1().min_h_0().child(self.list.clone()).into_any_element()
        };
        let root = v_flex()
            .id("md-findings")
            .debug_selector(|| "md-findings".into())
            .key_context("MdFindings")
            .size_full()
            .bg(theme.background)
            .on_action(cx.listener(Self::remove_selected_group))
            .on_action(|_: &ClearFindings, _, cx| clear_all(cx))
            .on_action(|_: &lk::Cancel, window, cx| lk::leave_list(window, cx))
            .child(bar)
            .child(body);
        lumi_report_list::forward_search_keys(root, &self.list)
    }
}

/// 열: 심각도 · 메시지 · 파일 · 위치.
fn columns() -> Vec<Column> {
    vec![
        Column::new("sev", t!("findings.col-severity")).fixed(28.0).resizable(false),
        Column::new("message", t!("findings.col-message")).fraction(1.0).min_width(160.0),
        Column::new("file", t!("findings.col-file")).fixed(180.0),
        Column::new("pos", t!("findings.col-position")).fixed(110.0),
    ]
}

struct FindingRows(WeakEntity<FindingsPanel>);

impl FindingRows {
    fn row(&self, row: usize, cx: &App) -> Option<Row> {
        self.0.upgrade()?.read(cx).rows.get(row).copied()
    }
}

impl ReportDelegate for FindingRows {
    fn row_count(&self, cx: &App) -> usize {
        self.0.upgrade().map_or(0, |p| p.read(cx).rows.len())
    }
    fn row_key(&self, row: usize, cx: &App) -> RowKey {
        let gs = groups_ref(cx);
        match self.row(row, cx) {
            Some(Row::Group(g)) => gs.get(g).map(|g| format!("g:{}", g.id).into()).unwrap_or_default(),
            Some(Row::Item(g, i)) => gs.get(g).map(|g| format!("i:{}:{i}", g.id).into()).unwrap_or_default(),
            None => RowKey::default(),
        }
    }
    fn row_kind(&self, row: usize, cx: &App) -> RowKind {
        match (self.row(row, cx), self.0.upgrade()) {
            (Some(Row::Group(g)), Some(p)) => {
                let collapsed = groups_ref(cx).get(g).is_some_and(|g| p.read(cx).collapsed.contains(&g.id));
                RowKind::Group { collapsed }
            }
            _ => RowKind::Item,
        }
    }
    fn has_groups(&self, _: &App) -> bool {
        true
    }
    fn group_cell(&self, row: usize, cx: &App) -> Cell {
        let Some(Row::Group(g)) = self.row(row, cx) else { return Cell::empty() };
        let Some(g) = groups_ref(cx).get(g) else { return Cell::empty() };
        let mut text = t!("findings.group", name = g.name.clone(), count = g.items.len() as i64, time = g.time.clone());
        if g.dropped > 0 {
            text = format!("{text} {}", t!("findings.dropped", count = g.dropped as i64));
        }
        Cell::text(text)
    }
    fn row_indent(&self, row: usize, cx: &App) -> usize {
        usize::from(matches!(self.row(row, cx), Some(Row::Item(..))))
    }
    fn cell(&self, row: usize, column: &Column, cx: &App) -> Cell {
        let Some(Row::Item(g, i)) = self.row(row, cx) else { return Cell::empty() };
        let Some(it) = groups_ref(cx).get(g).and_then(|g| g.items.get(i)) else { return Cell::empty() };
        match column.id.as_ref() {
            "sev" => Cell::empty().icon(chrome::severity_icon_name(it.severity)).icon_color(chrome::severity_color(it.severity, cx)),
            "message" => Cell::text(it.message.clone()),
            "file" => Cell::text(it.label.clone()).muted(),
            _ => match (it.line, it.column) {
                (Some(l), Some(c)) => Cell::text(t!("findings.position", line = l as i64, column = c as i64)).muted(),
                (Some(l), None) => Cell::text(t!("findings.line", line = l as i64)).muted(),
                _ => Cell::empty(),
            },
        }
    }
    fn search_text(&self, row: usize, columns: &[Column], cx: &App) -> SharedString {
        match self.row(row, cx) {
            Some(Row::Group(_)) => self.group_cell(row, cx).text,
            _ => columns.iter().find(|c| c.id.as_ref() == "message").map(|c| self.cell(row, c, cx).text).unwrap_or_default(),
        }
    }
    fn copy_text(&self, row: usize, _: &[Column], cx: &App) -> String {
        let Some(Row::Item(g, i)) = self.row(row, cx) else { return self.group_cell(row, cx).text.to_string() };
        let Some(it) = groups_ref(cx).get(g).and_then(|g| g.items.get(i)) else { return String::new() };
        let place = match (&it.path, it.line) {
            (Some(p), Some(l)) => format!("{}:{l}", p.display()),
            (Some(p), None) => p.display().to_string(),
            (None, Some(l)) => format!("{}:{l}", it.label),
            (None, None) => it.label.clone(),
        };
        if place.is_empty() { it.message.clone() } else { format!("{place}  {}", it.message) }
    }
}

/// 탭 이름 뒤 개수 배지(없으면 그리지 않는다).
pub(crate) struct FindingsBadge {
    _sub: Subscription,
}

impl FindingsBadge {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        Self { _sub: cx.observe_global::<Findings>(|_, cx| cx.notify()) }
    }
}

impl Render for FindingsBadge {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let gs = groups_ref(cx);
        let n: usize = gs.iter().map(|g| g.items.len()).sum();
        if n == 0 {
            return div().into_any_element();
        }
        let tone = if gs.iter().flat_map(|g| &g.items).any(|i| i.severity == DiagnosticSeverity::Error) {
            Tone::Error
        } else if gs.iter().flat_map(|g| &g.items).any(|i| i.severity == DiagnosticSeverity::Warning) {
            Tone::Warning
        } else {
            Tone::Neutral
        };
        chrome::count_badge(n.to_string(), tone, cx).debug_selector(|| "md-findings-badge".into()).into_any_element()
    }
}

/// 점검 결과 탭과 배지를 만든다(`main.rs` 의 아래 도크).
pub(crate) fn create(window: &mut Window, cx: &mut App) -> (Entity<FindingsPanel>, Entity<FindingsBadge>) {
    let panel = cx.new(|cx| FindingsPanel::new(window, cx));
    cx.set_global(FindingsHandle(panel.downgrade()));
    let badge = cx.new(FindingsBadge::new);
    (panel, badge)
}

/// 점검 결과 창 손잡이(시험).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct FindingsHandle(pub WeakEntity<FindingsPanel>);
impl Global for FindingsHandle {}

/// 시험: 점검 결과 창.
#[cfg(test)]
pub(crate) fn panel_for_test(cx: &App) -> Option<Entity<FindingsPanel>> {
    cx.try_global::<FindingsHandle>().and_then(|h| h.0.upgrade())
}

#[cfg(test)]
mod tests {
    use super::plugin_path_ok;
    use std::path::Path;

    #[test]
    fn plugin_paths_must_be_local_and_absolute() {
        for bad in [r"\\host\share\a.md", "//host/share/a.md", r"\\?\C:\a.md", r"\\.\C:\a.md", r"\??\C:\a.md", "a.md", "../a.md"] {
            assert!(!plugin_path_ok(Path::new(bad)), "{bad}");
        }
        #[cfg(windows)]
        assert!(plugin_path_ok(Path::new(r"C:\docs\a.md")));
        #[cfg(not(windows))]
        assert!(plugin_path_ok(Path::new("/docs/a.md")));
    }
}
