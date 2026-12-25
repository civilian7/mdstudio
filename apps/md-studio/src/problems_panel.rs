//! 문제 도구 창(아래 도구 창의 「문제」 탭)과 탭 배지 — SQLStudio 문제 탭(`apps/sql-studio/src/problems/`)과 같은 짜임.
//!
//! - 지금 문서 편집기의 린트 진단([`crate::lint_marks`]가 건다)을 세로 목록으로: 심각도 아이콘 · 메시지 · 자동 교정 가능 표시
//!   (렌치) · 규칙 · `줄 3, 열 5`. 진실은 편집기 진단 하나 — 편집하면 포크가 자리를 옮기고, 다시 검사하면 목록도 다시 센다.
//! - 도구 줄: 심각도 거르기(오류·경고·정보, 개수) · [자동 교정](= 도구 > 자동 교정 F7 명령).
//! - 누르기 = 그 자리로 캐럿(초점은 목록), 두 번 누르기·Enter = 그 자리로 가며 편집기 초점 + 진단 카드. 공용 목록 키(`list.*`):
//!   ↑↓·PgUp/Dn·Home/End, Space 미리 보기, Ctrl+C 메시지 복사, Esc 편집기로. 오른쪽 누르기 메뉴에 같은 명령.
//! - 탭 이름 뒤 개수 배지(오류가 있으면 오류 색, 경고만이면 경고 색).
//!
//! 열린 문서가 여럿이어도 **지금 문서**의 문제만 보인다(탭을 바꾸면 따라 바뀐다).

use std::collections::BTreeSet;
use std::ops::Range;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::highlighter::DiagnosticSeverity;
use gpui_kit::component::input::{EditorState, InputEvent, InputState, RopeExt as _};
use gpui_kit::component::v_flex;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_report_list::{Cell, Column, ReportDelegate, ReportEvent, ReportList, RowKey};
use lumi_shell::chrome::{self, Bar, EmptyState, Tone};
use lumi_shell::list_keys as lk;
use lumi_theme::layout::IconSize;

use crate::area::DocArea;
use crate::lint_marks::{LINT_SOURCE, is_line_fixable, lint_gen};

gpui_kit::actions!(md_problems, [QuickFix, FixOne]);

/// 아래 도구 창 「문제」 탭 ID.
pub(crate) const PROBLEMS_TAB: &str = "problems";

/// 문제 하나(편집기 진단 하나).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Problem {
    pub severity: DiagnosticSeverity,
    pub rule: String,
    pub message: String,
    pub fixable: bool,
    /// 편집기 글 안 바이트 범위(마지막으로 센 때).
    pub range: Range<usize>,
    /// 0부터.
    pub line: usize,
    /// 0부터(글자).
    pub column: usize,
}

/// 심각도 거르기 묶음(힌트는 정보로 센다).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Level {
    Error,
    Warning,
    Info,
}

pub(crate) fn level_of(s: DiagnosticSeverity) -> Level {
    match s {
        DiagnosticSeverity::Error => Level::Error,
        DiagnosticSeverity::Warning => Level::Warning,
        DiagnosticSeverity::Info | DiagnosticSeverity::Hint => Level::Info,
    }
}

fn level_severity(l: Level) -> DiagnosticSeverity {
    match l {
        Level::Error => DiagnosticSeverity::Error,
        Level::Warning => DiagnosticSeverity::Warning,
        Level::Info => DiagnosticSeverity::Info,
    }
}

fn counts(all: &[Problem]) -> (usize, usize, usize) {
    all.iter().fold((0, 0, 0), |(e, w, i), p| match level_of(p.severity) {
        Level::Error => (e + 1, w, i),
        Level::Warning => (e, w + 1, i),
        Level::Info => (e, w, i + 1),
    })
}

/// 편집기 진단 → 문제 목록(우리 출처만, 위치 순).
pub(crate) fn collect(editor: &EditorState) -> Vec<Problem> {
    let Some(set) = editor.diagnostics() else { return Vec::new() };
    let mut out: Vec<Problem> = set
        .iter()
        .filter(|e| e.source.as_deref() == Some(LINT_SOURCE))
        .map(|e| Problem {
            severity: e.severity,
            rule: e.code.as_ref().map(|c| c.to_string()).unwrap_or_default(),
            message: e.message.to_string(),
            fixable: is_line_fixable(e.source.as_deref(), e.code.as_deref()),
            range: e.range.clone(),
            line: e.diagnostic.range.start.line as usize,
            column: e.diagnostic.range.start.character as usize,
        })
        .collect();
    out.sort_by_key(|p| (p.range.start, gpui_kit::component::input::severity_rank(p.severity)));
    out
}

/// 지금 문서의 문제(문제 창과 배지가 함께 본다). 지금 편집기를 지켜보다가 린트 결과가 바뀐 때(`LintGen`)만 다시 센다.
pub(crate) struct ProblemsModel {
    area: Entity<DocArea>,
    watched: Option<(EntityId, Subscription)>,
    key: Option<(EntityId, u64)>,
    problems: Vec<Problem>,
    editor: Option<WeakEntity<EditorState>>,
    _sub: Subscription,
}

impl ProblemsModel {
    pub(crate) fn new(area: Entity<DocArea>, cx: &mut Context<Self>) -> Self {
        let sub = cx.observe(&area, |this, _, cx| this.sync(cx));
        let mut m = Self { area, watched: None, key: None, problems: Vec::new(), editor: None, _sub: sub };
        m.sync(cx);
        m
    }

    pub(crate) fn problems(&self) -> &[Problem] {
        &self.problems
    }

    fn active_editor(&self, cx: &App) -> Option<Entity<EditorState>> {
        let tab = self.area.read(cx).active_tab()?;
        Some(tab.read(cx).editor().clone())
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor(cx) else {
            self.watched = None;
            self.editor = None;
            if self.key.take().is_some() || !self.problems.is_empty() {
                self.problems.clear();
                cx.notify();
            }
            return;
        };
        let id = editor.entity_id();
        if self.watched.as_ref().is_none_or(|(w, _)| *w != id) {
            let sub = cx.observe(&editor, |this, _, cx| this.sync(cx));
            self.watched = Some((id, sub));
            self.editor = Some(editor.downgrade());
        }
        let key = (id, lint_gen(cx));
        if self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        let fresh = collect(editor.read(cx));
        if fresh != self.problems {
            self.problems = fresh;
            cx.notify();
        }
    }
}

/// 문제 창 손잡이(진단 카드의 「문제 보기」·스크롤바 눈금이 고르게 한다).
pub(crate) struct ProblemsHandle(pub WeakEntity<ProblemsPanel>);

impl Global for ProblemsHandle {}

fn panel(cx: &App) -> Option<Entity<ProblemsPanel>> {
    cx.try_global::<ProblemsHandle>().and_then(|h| h.0.upgrade())
}

/// 진단 카드 「문제 보기」: 문제 창을 열고 그 문제를 고른다.
pub(crate) fn view_problem(offset: usize, cx: &mut App) {
    lumi_shell::show_tool(cx, PROBLEMS_TAB);
    select_problem(offset, true, cx);
}

/// 그 자리(바이트) 문제를 문제 창에서 고른다(거르기로 숨었으면 다시 보인다). `focus` = 목록에 초점.
pub(crate) fn select_problem(offset: usize, focus: bool, cx: &mut App) {
    let Some(p) = panel(cx) else { return };
    // 카드 처리기는 편집기를 갱신하는 도중일 수 있다 — 다음 차례에
    cx.defer(move |cx| {
        p.update(cx, |p, cx| p.select_offset(offset, cx));
        if focus {
            crate::with_window(cx, move |window, cx| {
                if let Some(p) = panel(cx) {
                    let f = p.read(cx).focus.clone();
                    window.focus(&f, cx);
                }
            });
        }
    });
}

pub(crate) struct ProblemsPanel {
    model: Entity<ProblemsModel>,
    /// 보이는 문제(`model.problems` 차례).
    rows: Vec<usize>,
    hidden: BTreeSet<Level>,
    /// 고른 문제(바이트 자리, 규칙).
    selected: Option<(usize, String)>,
    /// 목록의 초점(공용 목록 컨트롤 [`ReportList`]).
    focus: FocusHandle,
    list: Entity<ReportList>,
    /// 머리글로 고른 정렬(열 ID, 오름차순). 없으면 위치 차례.
    sort: Option<(SharedString, bool)>,
    /// 찾기 칸과 그 낱말(소문자, 메시지·규칙·위치에서 모두 든 문제만 보인다).
    query: Entity<InputState>,
    words: Vec<String>,
    _subs: Vec<Subscription>,
}

impl ProblemsPanel {
    pub(crate) fn new(model: Entity<ProblemsModel>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = lumi_shell::search_input_state(t!("problems.search"), window, cx);
        // 언어를 바꾸면 안내 글도 다시 건다(만들 때 한 번 넣은 글)
        lumi_shell::relocalize::track_placeholder(&query, "problems.search", window, cx);
        let weak = cx.weak_entity();
        let menu_panel = weak.clone();
        let list = cx.new(|cx| {
            ReportList::new("md-problem-row", ProblemRows(weak), columns(), cx).row_numbers(true).key_context("MdProblemsList").context_menu(move |menu, row, _, cx| {
                let Some(p) = menu_panel.upgrade() else { return menu };
                let (focus, can_fix) = {
                    let p = p.read(cx);
                    (p.focus.clone(), row.and_then(|r| p.problem_at(r, cx)).is_some_and(|x| x.fixable || x.rule == "MD057"))
                };
                let no_item = row.is_none();
                menu.action_context(focus)
                    .menu_with_disabled(t!("problems.menu-go"), Box::new(lk::Activate), no_item)
                    .menu_with_disabled(t!("problems.menu-preview"), Box::new(lk::Preview), no_item)
                    .separator()
                    .menu_with_disabled(t!("problems.menu-fix-one"), Box::new(FixOne), !can_fix)
                    .menu_with_disabled(t!("problems.menu-quick-fix"), Box::new(QuickFix), !can_fix)
                    .separator()
                    .menu_with_disabled(t!("problems.menu-copy"), Box::new(lk::Copy), no_item)
            })
        });
        let focus = list.read(cx).focus_handle(cx);
        let subs = vec![
            cx.subscribe_in(&list, window, Self::on_list_event),
            cx.observe(&model, |_, _, cx| cx.notify()),
            cx.subscribe(&query, |this: &mut Self, q, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.words = md_studio_structure::outline_ops::query_words(&q.read(cx).value());
                    cx.notify();
                }
            }),
        ];
        Self { model, rows: Vec::new(), hidden: BTreeSet::new(), selected: None, focus, list, sort: None, query, words: Vec::new(), _subs: subs }
    }

    /// 보이는 차례 `row`의 문제.
    fn problem_at(&self, row: usize, cx: &App) -> Option<Problem> {
        self.model.read(cx).problems().get(*self.rows.get(row)?).cloned()
    }

    /// 목록 사건: 고르기 → 고른 문제, 누르기·Space = 그 자리로(초점은 목록), 두 번 누르기·Enter = 편집기로, 머리글 = 정렬.
    fn on_list_event(&mut self, _: &Entity<ReportList>, ev: &ReportEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            ReportEvent::SelectionChanged { row, .. } => {
                self.selected = row.and_then(|r| self.problem_at(r, cx)).map(|p| (p.range.start, p.rule));
                cx.notify();
            }
            ReportEvent::Clicked { .. } | ReportEvent::Preview { .. } => self.open_selected(false, window, cx),
            ReportEvent::Activated { .. } => self.open_selected(true, window, cx),
            ReportEvent::SortRequested { column, ascending } => {
                self.sort = Some((column.clone(), *ascending));
                cx.notify();
            }
            _ => {}
        }
    }

    fn build_rows(&self, cx: &App) -> Vec<usize> {
        let all = self.model.read(cx).problems();
        let mut rows = (0..all.len())
            .filter(|&i| !self.hidden.contains(&level_of(all[i].severity)))
            .filter(|&i| {
                if self.words.is_empty() {
                    return true;
                }
                let p = &all[i];
                let hay = format!("{} {} {}", p.message, p.rule, p.line + 1).to_lowercase();
                self.words.iter().all(|w| hay.contains(w.as_str()))
            })
            .collect::<Vec<_>>();
        sort_rows(&mut rows, self.sort.as_ref(), all);
        rows
    }

    /// 보이는 문제(시험).
    #[cfg(test)]
    pub(crate) fn visible(&self, cx: &App) -> Vec<Problem> {
        let all = self.model.read(cx).problems();
        self.build_rows(cx).into_iter().map(|i| all[i].clone()).collect()
    }

    /// 찾기 칸에 글을 넣는다(시험).
    #[cfg(test)]
    pub(crate) fn set_query_for_test(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.query.update(cx, |q, cx| q.set_value(text, window, cx));
        // 프로그램이 넣은 값은 Change 사건이 없다 — 사용자가 친 것과 같게 낱말도 바로 센다
        self.words = md_studio_structure::outline_ops::query_words(text);
        cx.notify();
    }

    /// 시험: 목록의 `row` 번째 문제를 고른다(줄을 누른 것과 같은 상태).
    #[cfg(test)]
    pub(crate) fn select_for_test(&mut self, row: usize, cx: &mut Context<Self>) {
        if let Some(p) = self.problem_at(row, cx) {
            self.selected = Some((p.range.start, p.rule.clone()));
            cx.notify();
        }
    }

    /// 고른 문제의 규칙(시험).
    #[cfg(test)]
    pub(crate) fn selected_rule(&self) -> Option<String> {
        self.selected.as_ref().map(|s| s.1.clone())
    }

    fn selected_ix(&self, cx: &App) -> Option<usize> {
        let (at, rule) = self.selected.as_ref()?;
        let all = self.model.read(cx).problems();
        self.rows.iter().position(|&i| all[i].range.start == *at && all[i].rule == *rule)
    }

    fn select_offset(&mut self, offset: usize, cx: &mut Context<Self>) {
        let found = self.model.read(cx).problems().iter().find(|p| p.range.start == offset).cloned();
        let Some(p) = found else { return };
        self.hidden.remove(&level_of(p.severity));
        self.rows = self.build_rows(cx);
        self.selected = Some((p.range.start, p.rule));
        let ix = self.selected_ix(cx);
        self.list.update(cx, |l, cx| l.select_index(ix, cx));
        cx.notify();
    }

    /// 심각도 하나를 보이거나 숨긴다.
    pub(crate) fn toggle_level(&mut self, level: Level, cx: &mut Context<Self>) {
        if !self.hidden.remove(&level) {
            self.hidden.insert(level);
        }
        cx.notify();
    }

    /// 고른 문제로 간다(`focus_editor`면 편집기 초점 + 진단 카드, 아니면 캐럿만 옮기고 초점은 목록).
    pub(crate) fn open_selected(&mut self, focus_editor: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.selected_ix(cx) else { return };
        let p = self.model.read(cx).problems()[self.rows[ix]].clone();
        let Some(editor) = self.model.read(cx).active_editor(cx) else { return };
        editor.update(cx, |s, cx| {
            let off = p.range.start.min(s.text().len());
            if focus_editor {
                s.reveal_diagnostic(off, window, cx);
                s.focus(window, cx);
            } else {
                let pos = s.text().offset_to_position(off);
                s.unfold_at(pos, cx);
                s.set_cursor_position(pos, window, cx);
                let end = p.range.end.min(s.text().len());
                if off < end {
                    s.set_selected_range(off..end, cx);
                }
            }
        });
        if !focus_editor {
            self.focus.focus(window, cx);
        }
    }

    /// 고른 문제로 가서(편집기 초점) 편집기 코드 동작 메뉴(Ctrl+.)를 연다 — 카드의 빠른 수정과 같은 공급자.
    /// 단건 교정(2026-11-12 사용자 요청): 고른 문제 **하나만** 바로 고친다 — 자동 교정 규칙이면 그 줄의 그 규칙만(편집 한 번,
    /// 실행 취소 한 번, 빠른 수정의 「이 줄 교정」과 같은 편집). 고르는 것이 필요한 문제(깨진 링크 MD057: 링크 제거 / 그림 제거)는
    /// 빠른 수정 목록을 연다.
    fn fix_one(&mut self, _: &FixOne, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.selected_ix(cx) else { return };
        let p = self.model.read(cx).problems()[self.rows[ix]].clone();
        if !p.fixable {
            if p.rule == "MD057" {
                self.quick_fix(&QuickFix, window, cx);
            }
            return;
        }
        let Some(editor) = self.model.read(cx).active_editor(cx) else { return };
        editor.update(cx, |s, cx| {
            let fix = crate::lint_fixes::fixes_in_editor(s, p.range.clone(), None).into_iter().find(|f| f.command.is_none() && f.preferred && f.title.contains(p.rule.as_str()));
            let Some(fix) = fix else { return };
            let edits = fix.edits.into_iter().map(|(r, new)| (r.clone(), s.text().slice(r).to_string(), new)).collect();
            crate::lint_fixes::apply_fix(s, edits, fix.caret, window, cx);
        });
    }

    /// 줄 번호(목록 차례)의 문제를 고르고 단건 교정(줄의 렌치를 눌렀다).
    fn fix_row(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.problem_at(row, cx) else { return };
        self.selected = Some((p.range.start, p.rule.clone()));
        self.fix_one(&FixOne, window, cx);
        cx.notify();
    }

    /// 고른 문제를 단건 교정할 수 있는가(도구 줄 버튼의 켜짐).
    fn can_fix_one(&self, cx: &App) -> bool {
        self.selected_ix(cx).is_some_and(|ix| {
            let p = &self.model.read(cx).problems()[self.rows[ix]];
            p.fixable || p.rule == "MD057"
        })
    }

    fn quick_fix(&mut self, _: &QuickFix, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.selected_ix(cx) else { return };
        let p = self.model.read(cx).problems()[self.rows[ix]].clone();
        let Some(editor) = self.model.read(cx).active_editor(cx) else { return };
        editor.update(cx, |s, cx| {
            let len = s.text().len();
            let off = p.range.start.min(len);
            let pos = s.text().offset_to_position(off);
            s.unfold_at(pos, cx);
            s.focus(window, cx);
            // 캐럿은 밑줄 안쪽: 코드 동작은 캐럿이 진단 범위에 걸칠 때 그 진단의 수정을 낸다
            let at = (off + 1).min(p.range.end.max(off)).min(len);
            s.set_selected_range(at..at, cx);
        });
        // 초점이 편집기로 옮겨진 다음 차례에 편집기 문맥으로 보낸다(Ctrl+. 과 같은 액션)
        let focus = editor.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| focus.dispatch_action(&gpui_kit::component::input::ToggleCodeActions, window, cx));
    }

}

impl Focusable for ProblemsPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ProblemsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.rows = self.build_rows(cx);
        if self.selected.is_some() && self.selected_ix(cx).is_none() {
            self.selected = None;
        }
        // 목록 커서를 고른 문제에 맞춘다(거르기·정렬·다시 센 뒤 자리가 바뀐다)
        let want = self.selected_ix(cx);
        if self.list.read(cx).cursor() != want {
            self.list.update(cx, |l, cx| l.select_index(want, cx));
        }
        let all = self.model.read(cx).problems().to_vec();
        let has_doc = self.model.read(cx).active_editor(cx).is_some();
        let lint_on = crate::manage::editor_prefs::lint_on(cx);
        let (errors, warnings, infos) = counts(&all);
        let filter = |id: &'static str, level: Level, count: usize, tip: String, cx: &mut Context<Self>| {
            let sev = level_severity(level);
            chrome::chip(id)
                .selected(!self.hidden.contains(&level))
                .icon(chrome::severity_icon_name(sev))
                .icon_color(chrome::severity_color(sev, cx))
                .label(count.to_string())
                .debug_selector(id)
                .build(cx)
                .tooltip(tip)
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_level(level, cx)))
        };
        let toolbar = chrome::panel_toolbar(Bar::Side, cx)
            .debug_selector(|| "md-problems-toolbar".into())
            .child(filter("md-problems-errors", Level::Error, errors, t!("problems.filter-errors"), cx))
            .child(filter("md-problems-warnings", Level::Warning, warnings, t!("problems.filter-warnings"), cx))
            .child(filter("md-problems-infos", Level::Info, infos, t!("problems.filter-infos"), cx))
            .child(div().flex_1().min_w_0().child(lumi_shell::SearchInput::new("md-problems-search", &self.query).drives_list()))
            // 단건 교정: 고른 문제 하나만(고를 것이 없으면 흐림)
            .child({
                let can = self.can_fix_one(cx);
                chrome::chip("md-problems-fix-one")
                    .outline()
                    .icon(Lucide::Wrench)
                    .label(t!("problems.fix-one"))
                    .debug_selector("md-problems-fix-one")
                    .build(cx)
                    .disabled(!can)
                    .tooltip(t!("problems.fix-one-tip"))
                    .on_click(cx.listener(|this, _, window, cx| this.fix_one(&FixOne, window, cx)))
            })
            .child(chrome::command_button("tools.autofix").label(t!("problems.fix-all")).id("md-problems-fix"));
        let count = self.rows.len();
        let body = if count == 0 {
            let empty = if !has_doc {
                EmptyState::new(t!("problems.no-doc")).icon(Lucide::FileText)
            } else if !lint_on {
                // 린트가 꺼져 있어 편집기·목록에 아무것도 없다 — 켜는 곳을 알린다
                EmptyState::new(t!("problems.lint-off")).icon(Lucide::CircleOff).hint(t!("problems.lint-off-hint"))
            } else if all.is_empty() {
                EmptyState::new(t!("problems.empty")).icon(Lucide::CircleCheck)
            } else {
                EmptyState::new(t!("problems.all-filtered")).icon(Lucide::ListFilter).action(
                    chrome::chip("md-problems-clear-filters").outline().label(t!("problems.clear-filters")).debug_selector("md-problems-clear-filters").build(cx).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.hidden.clear();
                            this.words.clear();
                            this.query.update(cx, |q, cx| q.set_value("", window, cx));
                            cx.notify();
                        }),
                    ),
                )
            };
            div().flex_1().min_h_0().child(empty.debug_selector("md-problems-empty")).into_any_element()
        } else {
            div().id("md-problem-list").relative().flex_1().min_h_0().child(self.list.clone()).into_any_element()
        };
        let root = v_flex()
            .id("md-problems")
            .key_context("MdProblems")
            .size_full()
            .on_action(cx.listener(Self::quick_fix))
            .on_action(cx.listener(Self::fix_one))
            // 찾기 칸 Esc(글이 없을 때) = 편집기로. 목록 안 Esc 는 목록이 받는다
            .on_action(|_: &lk::Cancel, window, cx| lk::leave_list(window, cx))
            .child(toolbar)
            // 문제가 상한(`lint_marks::MAX_ISSUES`)에 닿았다: 더 있을 수 있음을 알린다(심한 것부터, 고치면 뒤의 것이 올라온다)
            .when(all.len() >= crate::lint_marks::MAX_ISSUES, |d| {
                d.child(
                    div()
                        .debug_selector(|| "md-problems-capped".to_string())
                        .flex_none()
                        .px(lumi_theme::layout::pad_x(cx))
                        .py_1()
                        .text_color(cx.theme().muted_foreground)
                        .text_size(lumi_theme::small_font_size(cx))
                        .child(t!("problems.capped", count = crate::lint_marks::MAX_ISSUES.to_string())),
                )
            })
            .child(body);
        // 찾기 칸 ↑↓·Enter 는 목록으로
        lumi_report_list::forward_search_keys(root, &self.list)
    }
}

/// 문제 목록 열: 심각도 · 메시지 · 자동 교정 표시 · 규칙 · 위치. 메시지 밖은 고정 폭(행마다 같은 자리).
fn columns() -> Vec<Column> {
    vec![
        Column::new("sev", t!("problems.col-severity")).fixed(28.0).resizable(false).sortable(true),
        Column::new("message", t!("problems.col-message")).fraction(1.0).min_width(120.0).sortable(true),
        Column::new("fix", t!("problems.col-fix")).fixed(28.0).resizable(false),
        Column::new("rule", t!("problems.col-rule")).fixed(80.0).sortable(true),
        Column::new("pos", t!("problems.col-position")).fixed(110.0).sortable(true),
    ]
}

/// 머리글 정렬(같으면 위치 차례 — 안정 정렬).
fn sort_rows(rows: &mut [usize], sort: Option<&(SharedString, bool)>, all: &[Problem]) {
    let Some((col, asc)) = sort else { return };
    let rank = |p: &Problem| gpui_kit::component::input::severity_rank(p.severity);
    match col.as_ref() {
        "sev" => rows.sort_by_key(|&i| rank(&all[i])),
        "message" => rows.sort_by_cached_key(|&i| all[i].message.to_lowercase()),
        "rule" => rows.sort_by(|&a, &b| all[a].rule.cmp(&all[b].rule)),
        "pos" => rows.sort_by_key(|&i| (all[i].line, all[i].column)),
        _ => return,
    }
    if !asc {
        rows.reverse();
    }
}

/// 문제 창이 목록에 행을 알려 준다(행을 복사하지 않고 그릴 때 묻는다).
struct ProblemRows(WeakEntity<ProblemsPanel>);

impl ProblemRows {
    fn at(&self, row: usize, cx: &App) -> Option<Problem> {
        self.0.upgrade()?.read(cx).problem_at(row, cx)
    }
}

impl ReportDelegate for ProblemRows {
    fn row_count(&self, cx: &App) -> usize {
        self.0.upgrade().map_or(0, |p| p.read(cx).rows.len())
    }
    fn row_key(&self, row: usize, cx: &App) -> RowKey {
        self.at(row, cx).map(|p| format!("{}:{}", p.range.start, p.rule).into()).unwrap_or_default()
    }
    fn cell(&self, row: usize, column: &Column, cx: &App) -> Cell {
        let Some(p) = self.at(row, cx) else { return Cell::empty() };
        match column.id.as_ref() {
            "sev" => Cell::empty().icon(chrome::severity_icon_name(p.severity)).icon_color(chrome::severity_color(p.severity, cx)),
            "message" => Cell::text(p.message),
            "fix" if p.fixable => Cell::element(
                {
                    // 렌치를 누르면 그 문제 하나만 고친다(단건 교정)
                    let panel = self.0.clone();
                    div()
                        .id(("md-problem-fix", row))
                        .cursor_pointer()
                        .text_color(gpui_kit::component::ActiveTheme::theme(cx).muted_foreground)
                        .child(chrome::icon(Lucide::Wrench, IconSize::Small, cx))
                        .tooltip(|window, cx| gpui_kit::component::tooltip::Tooltip::new(t!("problems.fix-one-tip")).build(window, cx))
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            if let Some(p) = panel.upgrade() {
                                p.update(cx, |p, cx| p.fix_row(row, window, cx));
                            }
                        })
                },
                "",
            ),
            "fix" => Cell::empty(),
            "rule" => Cell::text(p.rule).muted(),
            _ => Cell::text(t!("problems.position", line = p.line + 1, column = p.column + 1)).muted(),
        }
    }
    fn search_text(&self, row: usize, _: &[Column], cx: &App) -> SharedString {
        self.at(row, cx).map(|p| p.message.into()).unwrap_or_default()
    }
    fn copy_text(&self, row: usize, _: &[Column], cx: &App) -> String {
        self.at(row, cx).map(|p| format!("{} ({})", p.message, p.rule)).unwrap_or_default()
    }
}

/// 탭 이름 뒤 개수 배지(문제가 없으면 아무것도 안 그린다).
pub(crate) struct ProblemsBadge {
    model: Entity<ProblemsModel>,
    _sub: Subscription,
}

impl ProblemsBadge {
    pub(crate) fn new(model: Entity<ProblemsModel>, cx: &mut Context<Self>) -> Self {
        let sub = cx.observe(&model, |_, _, cx| cx.notify());
        Self { model, _sub: sub }
    }
}

impl Render for ProblemsBadge {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (e, w, i) = counts(self.model.read(cx).problems());
        let total = e + w + i;
        if total == 0 {
            return div().into_any_element();
        }
        let tone = if e > 0 {
            Tone::Error
        } else if w > 0 {
            Tone::Warning
        } else {
            Tone::Neutral
        };
        chrome::count_badge(total.to_string(), tone, cx).debug_selector(|| "md-problems-badge".into()).into_any_element()
    }
}

/// 문제 창을 만든다(아래 도크 탭과 배지).
pub(crate) fn create(area: &Entity<DocArea>, window: &mut Window, cx: &mut App) -> (Entity<ProblemsPanel>, Entity<ProblemsBadge>) {
    let model = cx.new(|cx| ProblemsModel::new(area.clone(), cx));
    let panel = cx.new(|cx| ProblemsPanel::new(model.clone(), window, cx));
    cx.set_global(ProblemsHandle(panel.downgrade()));
    let badge = cx.new(|cx| ProblemsBadge::new(model, cx));
    (panel, badge)
}

/// 도구 창 명령(보기 > 도구 창 > 문제, Ctrl+Alt+P).
pub(crate) fn register(reg: &mut lumi_shell::ActionRegistry) -> Result<(), lumi_shell::RegistryError> {
    lumi_shell::register_tool_panel(reg, "view.toggle_problems", PROBLEMS_TAB, Some("secondary-alt-p"), 305)
}

/// 다음/이전 문제(이동 > 다음 문제 Ctrl+F8 / 이전 문제 Ctrl+Shift+F8): 지금 편집기 린트 진단이 있으면 그 자리로 가며 진단 카드를
/// 띄우고 `true`. 진단이 없으면(린트 꺼짐·아직 검사 전) `false` — 부르는 쪽이 줄 단위로 찾는다.
pub(crate) fn step_diagnostic(forward: bool, cx: &mut App) -> bool {
    let Some(editor) = crate::editor_ops::active_editor(cx) else { return false };
    let (offsets, caret) = {
        let s = editor.read(cx);
        let Some(set) = s.diagnostics() else { return false };
        let mut v: Vec<usize> = set.iter().filter(|e| e.source.as_deref() == Some(LINT_SOURCE)).map(|e| e.range.start).collect();
        v.sort_unstable();
        v.dedup();
        (v, s.cursor())
    };
    if offsets.is_empty() {
        return false;
    }
    let target = if forward {
        offsets.iter().copied().find(|&o| o > caret).unwrap_or(offsets[0])
    } else {
        offsets.iter().rev().copied().find(|&o| o < caret).unwrap_or(*offsets.last().unwrap_or(&0))
    };
    crate::with_window(cx, move |window, cx| {
        editor.update(cx, |s, cx| {
            s.reveal_diagnostic(target, window, cx);
            s.focus(window, cx);
        });
        select_problem(target, false, cx);
    });
    true
}
