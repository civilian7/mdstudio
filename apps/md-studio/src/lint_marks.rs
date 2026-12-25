//! 편집기 린트 표시: 마크다운 문제(자동 교정 대상 `md_studio_editing::autofix` + 보고만 하는 `md_studio_structure::lint`)를
//! 편집기 진단으로 건다 — 물결 밑줄(심각도 색)·거터 심각도 표식·스크롤바 눈금·마우스 카드(메시지 · 출처 · 규칙)는 포크 편집기가
//! 그린다(`EditorState::set_diagnostic_marks`, `Lsp::diagnostic_card`). 편집하면 포크가 진단 자리를 따라 옮기고, 글이 바뀐 뒤
//! 쉼(작은 글 150 ms, 256 KB 이상 300 ms, 4 MB 이상 500 ms) 뒤 배경에서 다시 검사해 바꾼다(한 편집기에 한 번에 하나).
//!
//! 예전(2026-11-07 전)에는 이 검사 결과가 목차 창 「문제」 쪽 목록에만 갔고 편집기 진단에는 연결돼 있지 않아 편집기에 아무
//! 표시가 없었다. 설정 `[editor] lint`(설정 > 편집기 > 마크다운 린트, 기본 켬)를 끄면 진단을 모두 지운다.
//!
//! 문제 도구 창([`crate::problems_panel`])은 지금 편집기의 진단을 그대로 읽는다(진실은 편집기 하나).

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::highlighter::{Diagnostic, DiagnosticSeverity};
use gpui_kit::component::input::{DiagnosticCardOptions, EditorState, Position, Rope, RopeExt as _};
use gpui_kit::*;
use lumi_i18n::t;

/// 이 앱 린트 진단의 출처 표(다른 출처 진단은 건드리지 않는다).
pub(crate) const LINT_SOURCE: &str = "md-lint";

const DEBOUNCE: Duration = Duration::from_millis(150);
const DEBOUNCE_BIG: Duration = Duration::from_millis(300);
const DEBOUNCE_HUGE: Duration = Duration::from_millis(500);
const BIG: usize = 256 * 1024;

/// 한 문서에 거는 문제 수의 상한. 깨진 링크가 십만 개가 넘는 문서(41 MB 사전: 153,513건)에서는 문제를 모두 걸면 글자마다
/// 편집기가 진단 전체를 옮기느라 화면 스레드가 80 ms 씩 멈췄다(2026-11-12 측정, 릴리스). 넘으면 심한 것부터(오류 → 경고 → 정보),
/// 같은 심각도 안에서는 문서 앞에서부터 이만큼만 건다 — 고치면 다음 검사 때 뒤의 것이 올라온다.
pub(crate) const MAX_ISSUES: usize = 5_000;
const HUGE: usize = 4 << 20;
/// 이 크기 이상인 글은 검사하지 않는다 — 100 MB 문서에서 한 번에 약 2초 코어 하나와 글 전체 사본·줄 목록·제목 목록으로 300 MB 넘게 일시로
/// 쓰고, 상한(5천 건)에 걸려 보이는 것도 일부뿐이다(2026-11-18). 큰 파일 모드: 줄 바꿈·제목 경로·접기도 같은 크기에서 뺀다.
pub(crate) const LINT_MAX_BYTES: usize = 32 << 20;

/// 린트 결과를 편집기에 건 횟수(문제 창이 다시 셀지 정한다).
#[derive(Default)]
pub(crate) struct LintGen(pub u64);

impl Global for LintGen {}

pub(crate) fn lint_gen(cx: &App) -> u64 {
    cx.try_global::<LintGen>().map_or(0, |g| g.0)
}

/// 검사한 문제 하나(배경에서 만든다 — 문구는 화면 스레드에서).
#[derive(Clone, Debug)]
pub(crate) struct Issue {
    pub rule: &'static str,
    pub severity: DiagnosticSeverity,
    pub start: Position,
    pub end: Position,
}

/// 규칙의 심각도. 고칠 수 있는 공백·모양 규칙은 정보, 읽는 사람에게 보이는 결함은 경고, 깨진 링크·파일은 오류.
pub(crate) fn severity_of(rule: &str) -> DiagnosticSeverity {
    match rule {
        "MD057" | "MD011" => DiagnosticSeverity::Error,
        "MD001" | "MD018" | "MD024" | "MD025" | "MD040" | "MD042" | "MD045" => DiagnosticSeverity::Warning,
        _ => DiagnosticSeverity::Info,
    }
}

/// 자동 교정(F7) 대상 규칙인가(`md_studio_editing::autofix::RULES` — MCP·스크립트 자동 수정과 같은 목록).
pub(crate) fn is_fixable(source: Option<&str>, code: Option<&str>) -> bool {
    source == Some(LINT_SOURCE) && code.is_some_and(|c| md_studio_editing::autofix::RULES.contains(&c))
}

/// F7 은 하지 않지만 문제 하나는 고치는 규칙(`lint_fixes` 빠른 수정): 제목 단계(MD001)·두 번째 H1(MD025)은 문서 구조를
/// 바꾸고, 빈 링크 해제(MD042)·파일 이름 대체 텍스트(MD045)는 글쓴이가 채울 자리를 메운다 — 사람이 골라 하나씩.
const LINE_ONLY: [&str; 4] = ["MD001", "MD025", "MD042", "MD045"];

/// 그 줄 하나를 고칠 수 있는 규칙인가(문제 창 「선택 교정」·렌치·빠른 수정): 자동 교정(F7) 규칙 + [`LINE_ONLY`].
/// MD024(중복 제목)는 고칠 길이 없고, MD057(깨진 링크)은 고르는 빠른 수정 목록으로 간다.
pub(crate) fn is_line_fixable(source: Option<&str>, code: Option<&str>) -> bool {
    is_fixable(source, code) || (source == Some(LINT_SOURCE) && code.is_some_and(|c| LINE_ONLY.contains(&c)))
}

/// 그 줄에서 밑줄 그을 바이트 범위(줄 안): 끝 공백(MD009)·첫 탭(MD010)·첫 맨 URL(MD034)·그 밖은 앞뒤 공백 뺀 글(빈 줄이면 줄 처음 0폭).
fn span_in_line(rule: &str, line: &str) -> Range<usize> {
    let trimmed_end = line.trim_end().len();
    match rule {
        "MD009" if trimmed_end < line.len() => trimmed_end..line.len(),
        "MD010" => line.find('\t').map_or(0..line.len(), |p| p..p + 1),
        "MD034" => md_studio_editing::autofix::bare_urls(line).into_iter().next().unwrap_or(0..line.len()),
        _ => {
            let start = line.len() - line.trim_start().len();
            if start >= trimmed_end { 0..0 } else { start..trimmed_end }
        }
    }
}

/// 글 전체를 검사한다(배경 스레드). `lint`가 꺼져 있으면 빈 목록.
pub(crate) fn compute(rope: &Rope, lint: bool, dir: Option<&std::path::Path>) -> Vec<Issue> {
    if !lint || rope.len() >= LINT_MAX_BYTES {
        return Vec::new();
    }
    let text = rope.to_string();
    let lines = md_studio_document::scan::split_lines(&text);
    let mut found: Vec<(&'static str, usize)> = md_studio_editing::autofix::detect(&lines).into_iter().map(|i| (i.rule, i.line)).collect();
    // 같은 파일을 여러 번 가리키는 문서가 많다 — 파일이 있는지는 한 번의 검사 안에서 경로마다 한 번만 묻는다
    let seen: RefCell<std::collections::HashMap<std::path::PathBuf, bool>> = Default::default();
    let exists = |p: &std::path::Path| {
        if let Some(known) = seen.borrow().get(p) {
            return *known;
        }
        let found = p.exists();
        seen.borrow_mut().insert(p.to_path_buf(), found);
        found
    };
    found.extend(md_studio_structure::lint::report_with_files(&text, dir, exists).into_iter().map(|r| (r.rule, r.line)));
    found.sort_by_key(|f| f.1);
    // 같은 줄의 같은 규칙은 한 건(한 줄에 깨진 링크가 여럿이어도 문제 목록에 한 번 — 같은 자리 둘은 고를 수도 없다)
    found.dedup();
    // 상한: 심한 것부터, 같은 심각도는 앞에서부터([`MAX_ISSUES`]) — 고른 뒤 다시 줄 순으로
    if found.len() > MAX_ISSUES {
        let rank = |rule: &str| gpui_kit::component::input::severity_rank(severity_of(rule));
        found.sort_by(|a, b| rank(b.0).cmp(&rank(a.0)).then(a.1.cmp(&b.1)));
        found.truncate(MAX_ISSUES);
        found.sort_by_key(|f| f.1);
    }
    found
        .into_iter()
        .filter(|(_, line)| *line < rope.lines_len())
        .map(|(rule, line)| {
            let start_off = rope.line_start_offset(line);
            let body = lines.get(line).copied().unwrap_or("");
            let span = span_in_line(rule, body);
            let end_cap = rope.line_end_offset(line);
            let (a, b) = ((start_off + span.start).min(end_cap), (start_off + span.end).min(end_cap));
            Issue { rule, severity: severity_of(rule), start: rope.offset_to_position(a), end: rope.offset_to_position(b) }
        })
        .collect()
}

/// 편집기 진단 중 우리 출처 것만 `new`로 바꾼다(다른 출처는 남긴다). 시작 위치 순.
fn replace_diagnostics(state: &mut EditorState, new: Vec<Diagnostic>, cx: &mut Context<EditorState>) {
    let rope = state.text().clone();
    let Some(set) = state.diagnostics_mut() else { return };
    let mut all: Vec<Diagnostic> = set.iter().filter(|e| e.source.as_deref() != Some(LINT_SOURCE)).map(|e| e.diagnostic.clone()).chain(new).collect();
    all.sort_by_key(|d| rope.position_to_offset(&d.range.start));
    set.reset(&rope);
    set.extend(all);
    cx.notify();
}

/// 검사 결과를 편집기에 건다(문구는 규칙마다 한 번만 찾는다).
pub(crate) fn apply(editor: &Entity<EditorState>, issues: Vec<Issue>, cx: &mut App) {
    let mut messages: std::collections::HashMap<&'static str, SharedString> = Default::default();
    let diags: Vec<Diagnostic> = issues
        .into_iter()
        .map(|i| {
            let msg = messages.entry(i.rule).or_insert_with(|| t!(&format!("lint.{}", i.rule)).into()).clone();
            Diagnostic::new(i.start..i.end, msg).with_severity(i.severity).with_code(i.rule).with_source(LINT_SOURCE)
        })
        .collect();
    editor.update(cx, |s, cx| replace_diagnostics(s, diags, cx));
    let g = lint_gen(cx) + 1;
    cx.set_global(LintGen(g));
}

/// 진단 카드 옵션: 출처·규칙 줄(`마크다운 검사 · MD009 · 자동 교정 가능`), 빠른 수정 링크(코드 동작 공급자
/// [`crate::lint_fixes::MdLintFixes`]가 낸 것), "문제 보기"(문제 창에서 그 문제를 고른다).
fn card_options() -> DiagnosticCardOptions {
    DiagnosticCardOptions {
        describe: Some(Rc::new(|d: &Diagnostic| {
            if d.source.as_deref() != Some(LINT_SOURCE) {
                return None;
            }
            let code = d.code.as_deref().unwrap_or("");
            let mut s = format!("{} · {code}", t!("problems.source"));
            if is_fixable(d.source.as_deref(), Some(code)) {
                s.push_str(&format!(" · {}", t!("problems.fixable")));
            }
            Some(s.into())
        })),
        view_problem: Some((
            t!("problems.view").into(),
            None,
            Rc::new(|e: &gpui_kit::component::highlighter::DiagnosticEntry, _: &mut Window, cx: &mut App| {
                crate::problems_panel::view_problem(e.range.start, cx);
            }),
        )),
        quick_fix_label: Some(t!("problems.quick-fix").into()),
        merge_hover: true,
        on_tick_reveal: Some(Rc::new(|e: &gpui_kit::component::highlighter::DiagnosticEntry, _: &mut Window, cx: &mut App| {
            crate::problems_panel::select_problem(e.range.start, false, cx);
        })),
    }
}

/// 한 편집기의 검사 상태.
#[derive(Default)]
struct State {
    /// 마지막으로 검사를 건 글 판(같으면 다시 검사하지 않는다).
    seen: Option<u64>,
    /// 걸린 검사(새로 걸면 버린다 — 한 번에 하나).
    task: Option<Task<()>>,
}

/// 모든 편집기의 상태(약한 손잡이 → 상태). 설정을 바꾸면 모두 다시 검사한다.
#[derive(Default)]
struct Registry(Vec<(WeakEntity<EditorState>, Rc<RefCell<State>>, DirFn)>);

/// 문서 폴더를 묻는 함수(탭 경로가 바뀔 수 있어 검사 때마다 묻는다).
pub(crate) type DirFn = Rc<dyn Fn(&App) -> Option<std::path::PathBuf>>;

impl Global for Registry {}

/// 편집기에 린트 표시를 단다(편집기를 만들 때 한 번). `dir` = 문서 폴더(깨진 파일 검사 MD057, 탭이 바뀌면 다시 묻는다).
pub(crate) fn attach(editor: &Entity<EditorState>, dir: impl Fn(&App) -> Option<std::path::PathBuf> + 'static, cx: &mut App) {
    editor.update(cx, |s, cx| {
        s.set_diagnostic_marks(true, cx);
        s.lsp_mut().diagnostic_card = card_options();
    });
    let state = Rc::new(RefCell::new(State::default()));
    let dir: DirFn = Rc::new(dir);
    // 빠른 수정(진단 카드 링크·Ctrl+. 메뉴): 같은 문서 폴더 함수로 깨진 링크를 다시 판정한다
    let fixes = Rc::new(crate::lint_fixes::MdLintFixes { dir: dir.clone() });
    editor.update(cx, |s, _| s.lsp_mut().code_action_providers.push(fixes));
    cx.default_global::<Registry>().0.retain(|(e, _, _)| e.upgrade().is_some());
    cx.default_global::<Registry>().0.push((editor.downgrade(), state.clone(), dir.clone()));
    {
        let (state, dir) = (state.clone(), dir.clone());
        cx.observe(editor, move |ed, cx| schedule(&ed, &state, &dir, false, cx)).detach();
    }
    schedule(editor, &state, &dir, false, cx);
}

/// 글 판이 바뀌었으면(또는 `force`) 검사를 건다.
fn schedule(editor: &Entity<EditorState>, state: &Rc<RefCell<State>>, dir: &DirFn, force: bool, cx: &mut App) {
    let rev = editor.read(cx).text_revision();
    let first = {
        let s = state.borrow();
        if !force && s.seen == Some(rev) {
            return;
        }
        s.seen.is_none()
    };
    let len = editor.read(cx).text().len();
    // 처음 검사·설정 바꿈은 바로, 고치는 중은 쉼 뒤에(입력이 이어지면 앞 검사를 버린다)
    let delay = if first && len >= HUGE && !force {
        // 큰 글을 막 연 때는 줄 나눔·접기 계산이 겹치는 때라 잠시 미룬다 — 겹치면 글 전체 복사본이 한꺼번에 여럿 떠서 메모리 꼭짓점이 커진다
        Duration::from_millis(2500)
    } else if first || force {
        Duration::ZERO
    } else if len >= HUGE {
        DEBOUNCE_HUGE
    } else if len >= BIG {
        DEBOUNCE_BIG
    } else {
        DEBOUNCE
    };
    let weak = editor.downgrade();
    let dir = dir.clone();
    let task = cx.spawn(async move |cx| {
        if !delay.is_zero() {
            cx.background_executor().timer(delay).await;
        }
        let Some((rope, rev, lint, dir)) = cx
            .update(|cx| {
                let ed = weak.upgrade()?;
                let s = ed.read(cx);
                Some((s.text().clone(), s.text_revision(), crate::manage::editor_prefs::lint_on(cx), dir(cx)))
            })
        else {
            return;
        };
        let issues = cx.background_spawn(async move { compute(&rope, lint, dir.as_deref()) }).await;
        let _ = cx.update(|cx| {
            let Some(ed) = weak.upgrade() else { return };
            // 그 사이 글이 또 바뀌었으면 버린다(다음 검사가 이미 걸려 있다)
            if ed.read(cx).text_revision() == rev {
                apply(&ed, issues, cx);
            }
        });
    });
    let mut s = state.borrow_mut();
    s.seen = Some(rev);
    s.task = Some(task);
}

/// 설정(마크다운 린트 켜기/끄기)을 바꾼 뒤: 열린 편집기를 모두 바로 다시 검사한다.
pub(crate) fn relint_all(cx: &mut App) {
    type Entry = (Entity<EditorState>, Rc<RefCell<State>>, DirFn);
    let entries: Vec<Entry> = cx
        .try_global::<Registry>()
        .map(|r| r.0.iter().filter_map(|(e, s, d)| Some((e.upgrade()?, s.clone(), d.clone()))).collect())
        .unwrap_or_default();
    for (ed, st, dir) in entries {
        schedule(&ed, &st, &dir, true, cx);
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn spans_point_at_the_problem() {
        assert_eq!(span_in_line("MD009", "abc  "), 3..5);
        assert_eq!(span_in_line("MD010", "a\tb"), 1..2);
        assert_eq!(span_in_line("MD022", "  ## 제목 "), 2..11);
        assert_eq!(span_in_line("MD012", ""), 0..0);
        assert_eq!(span_in_line("MD034", "주소 https://a.com."), "주소 ".len().."주소 https://a.com".len());
    }

    #[test]
    fn fixable_lists_follow_autofix() {
        let src = Some(LINT_SOURCE);
        for r in ["MD022", "MD026", "MD034", "MD047", "MD009"] {
            assert!(is_fixable(src, Some(r)), "{r}");
        }
        for r in ["MD001", "MD025", "MD042", "MD045"] {
            assert!(!is_fixable(src, Some(r)) && is_line_fixable(src, Some(r)), "{r}");
        }
        for r in ["MD024", "MD057"] {
            assert!(!is_line_fixable(src, Some(r)), "{r}");
        }
        assert!(!is_fixable(Some("other"), Some("MD009")));
    }

    #[test]
    fn compute_finds_rules_with_positions() {
        let rope = Rope::from("# A\n#B\n\n\n\nx   \n");
        let issues = compute(&rope, true, None);
        let rules: Vec<(&str, u32)> = issues.iter().map(|i| (i.rule, i.start.line)).collect();
        assert!(rules.contains(&("MD018", 1)), "{rules:?}");
        assert!(rules.contains(&("MD009", 5)), "{rules:?}");
        assert!(compute(&rope, false, None).is_empty(), "꺼져 있으면 없다");
        let md009 = issues.iter().find(|i| i.rule == "MD009").unwrap();
        assert_eq!((md009.start.character, md009.end.character), (1, 4), "끝 공백 세 칸(두 칸은 줄바꿈 문법이라 규칙 밖)");
    }
}
