//! 마크다운 린트 빠른 수정(포크 코드 동작 공급자): 진단 카드의 링크와 편집기 Ctrl+. 메뉴, 문제 창 「빠른 수정...」이
//! 같은 공급자([`MdLintFixes`])를 쓴다. SQLStudio `SqlLintFixes`와 같은 방식이다.
//!
//! 낸 수정(결정적인 것만, 바꾸기 한 번 = 실행 취소 한 번):
//! - MD057(가리키는 파일이 없음): 그 줄의 깨진 인라인 링크 `[글](대상)` → `글`(링크 풀기), 깨진 그림 `![대체](대상)` → 지움
//!   (그림 표식 지우기). 판정은 린트와 같은 함수(`md_studio_insert::links::broken_in_line`). 둘 이상이면 「모두 풀기」도.
//! - 자동 교정 규칙(`autofix::RULES`: MD009·010·011·012·018·019·022·023·026·034·040·047): 「이 줄 교정」 — 그 줄(MD012 는 그
//!   빈 줄 덩어리, MD040 은 그 울타리, MD022 는 둘레 몇 줄)만 `autofix`에 넘겨 F7 과 같은 규칙·같은 결과로 고친다.
//!   그리고 「문서 전체 자동 교정(F7)」.
//! - F7 이 하지 않는 규칙([`structure_fixes`]): MD001 제목 단계를 앞 제목 + 1 로, MD025 두 번째 H1 을 H2 로, MD042 빈 링크
//!   해제(글만 남김), MD045 파일 이름을 대체 텍스트로. MD024(중복 제목)는 고칠 길이 없다(어느 쪽을 바꿀지 글쓴이가 정한다).
//!
//! 큰 문서: 공급자는 진단이 걸린 줄 둘레만 읽는다(문서 전체를 글로 꺼내지 않는다 — MD040 은 울타리 끝까지).
//! 마크다운 린트에는 규칙 끄기 주석 문법이 없어 「이 줄에서 끄기」는 없다.

use std::ops::Range;
use std::path::Path;

use anyhow::Result;
use gpui_kit::component::input::{CodeActionProvider, EditorState, Rope, RopeExt as _};
use gpui_kit::{App, Entity, SharedString, Task, Window};
use lumi_i18n::t;
use md_studio_editing::autofix::{Issue, RULES, auto_fix_with_newline, heading_blank_sides};
use md_studio_editing::edits::{edits_from_lines, line_spans};

use crate::lint_marks::{DirFn, LINT_SOURCE, is_fixable};

/// 문서 전체 자동 교정 명령(F7).
const AUTOFIX_COMMAND: &str = "tools.autofix";

/// 빠른 수정 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Fix {
    pub title: String,
    /// 지금 글 기준 바이트 범위 → 새 글(정렬·겹치지 않음). 명령 수정이면 비어 있다.
    pub edits: Vec<(Range<usize>, String)>,
    /// 적용 뒤 캐럿(바이트).
    pub caret: Option<usize>,
    /// 편집 대신 부를 명령 ID.
    pub command: Option<&'static str>,
    pub preferred: bool,
}

/// 줄 `row`의 글(줄바꿈·끝 `\r` 없이)과 시작 바이트.
fn line_at(rope: &Rope, row: usize) -> (usize, String) {
    let start = rope.line_start_offset(row);
    let mut s = rope.slice_line(row).to_string();
    if s.ends_with('\r') {
        s.pop();
    }
    (start, s)
}

/// 자동 교정의 빈 줄 판정(코드 값이 공백 이하인 글자만 — `autofix`의 `trim`과 같다).
fn is_blank(s: &str) -> bool {
    s.chars().all(|c| c <= ' ')
}

/// 글의 줄 끝(첫 줄을 따른다 — `edits::newline_of`와 같은 판정을 줄 하나로).
fn newline_of(rope: &Rope) -> &'static str {
    if rope.lines_len() > 1 && rope.slice_line(0).to_string().ends_with('\r') { "\r\n" } else { "\n" }
}

/// 줄 `line`의 규칙 `rule` 하나만 F7 과 같은 규칙으로 고친 편집(문서 기준). 고칠 것이 없으면 `None`.
pub(crate) fn line_fix(rope: &Rope, rule: &str, line: usize) -> Option<Vec<(Range<usize>, String)>> {
    if rule == "MD022" {
        return heading_blank_lines_fix(rope, line);
    }
    let rule: &'static str = RULES.iter().find(|r| **r == rule)?;
    let n = rope.lines_len();
    if line >= n || (rule == "MD047" && line + 1 != n) {
        return None;
    }
    let (from, to) = match rule {
        // 그 빈 줄 덩어리 + 뒤 한 줄(지운 줄이 조각의 마지막 줄이 되지 않게 — 문서 끝이면 그대로)
        "MD012" => {
            let blank = |r: usize| is_blank(&line_at(rope, r).1);
            if !blank(line) {
                return None;
            }
            let mut from = line;
            while from > 0 && blank(from - 1) {
                from -= 1;
            }
            let mut to = line;
            while to + 1 < n && blank(to + 1) {
                to += 1;
            }
            (from, (to + 1).min(n - 1))
        }
        // 여는 울타리부터 닫는 줄까지(언어 어림에 본문이 든다 — `fix_fence_language`와 같은 끝 판정)
        "MD040" => {
            let open = line_at(rope, line).1;
            let b = open.trim_matches(|c: char| c <= ' ');
            let marker = if b.starts_with("```") {
                "```"
            } else if b.starts_with("~~~") {
                "~~~"
            } else {
                return None;
            };
            let close = (line + 1..n).find(|&r| line_at(rope, r).1.trim_start_matches([' ', '\t']).starts_with(marker));
            (line, close.unwrap_or(n - 1))
        }
        _ => (line, line),
    };
    let base = rope.line_start_offset(from);
    let mut end = rope.line_end_offset(to);
    let mut slice = rope.slice(base..end).to_string();
    if slice.ends_with('\r') {
        slice.pop();
        end -= 1;
    }
    debug_assert_eq!(base + slice.len(), end);
    let lines: Vec<&str> = line_spans(&slice).into_iter().map(|(r, _)| &slice[r]).collect();
    let result = auto_fix_with_newline(&lines, &[Issue { rule, line: line - from }], newline_of(rope));
    if result.report.fixed == 0 {
        return None;
    }
    let edits: Vec<_> = edits_from_lines(&slice, &result.lines).into_iter().map(|(r, s)| (base + r.start..base + r.end, s)).collect();
    (!edits.is_empty()).then_some(edits)
}

/// 제목 줄 `line` 위·아래에 빈 줄이 없으면 넣는 편집(MD022). 판정은 F7 과 같은 `autofix::heading_blank_sides`를 그 둘레
/// 몇 줄에만 돌린다(큰 문서를 글로 꺼내지 않게). 넣을 것이 없으면 `None`.
fn heading_blank_lines_fix(rope: &Rope, line: usize) -> Option<Vec<(Range<usize>, String)>> {
    let n = rope.lines_len();
    if line >= n {
        return None;
    }
    // 줄 끝은 그 줄의 것을 따른다
    let nl = if rope.slice_line(line).to_string().ends_with('\r') { "\r\n" } else { "\n" };
    // 앞맺음 끝(그 다음 줄이 본문 첫 줄): 문서가 `---` 로 시작할 때만 닫는 줄을 찾는다
    let body_from = if line > 0 && line_at(rope, 0).1.trim_end() == "---" {
        (1..line).find(|&r| matches!(line_at(rope, r).1.trim_end(), "---" | "...")).map_or(0, |r| r + 1)
    } else {
        0
    };
    let from = line.saturating_sub(1);
    let to = (line + 2).min(n - 1);
    let window: Vec<String> = (from..=to).map(|r| line_at(rope, r).1).collect();
    let refs: Vec<&str> = window.iter().map(String::as_str).collect();
    let (before, after) = heading_blank_sides(&refs, line - from, body_from.checked_sub(from).unwrap_or(usize::MAX));
    let mut edits = Vec::new();
    if before {
        let start = rope.line_start_offset(line);
        edits.push((start..start, nl.to_string()));
    }
    if let Some(last) = after {
        let at = rope.line_start_offset(from + last + 1);
        edits.push((at..at, nl.to_string()));
    }
    (!edits.is_empty()).then_some(edits)
}

/// F7 이 하지 않는 규칙의 문제 하나 수정(MD001 제목 단계·MD025 두 번째 H1·MD042 빈 링크·MD045 대체 텍스트). 판정은
/// `md_studio_structure::lint`의 같은 함수. 제목은 규칙 번호를 담는다(문제 창 「선택 수정」이 규칙으로 고른다).
pub(crate) fn structure_fixes(rope: &Rope, rule: &str, line: usize) -> Vec<Fix> {
    use md_studio_structure::lint::{empty_links, md001_target_level, missing_alts, set_atx_level};
    let n = rope.lines_len();
    if line >= n {
        return Vec::new();
    }
    let (start, text) = line_at(rope, line);
    let one = |title: String, edits: Vec<(Range<usize>, String)>| {
        let caret = edits.first().map(|(r, s)| r.start + s.len());
        vec![Fix { title, edits, caret, command: None, preferred: true }]
    };
    let rule_s = rule.to_string();
    match rule {
        "MD001" => {
            // 그 줄까지의 제목으로 앞 제목 단계를 안다(린트와 같은 `headings`)
            let prefix = rope.slice(0..rope.line_end_offset(line)).to_string();
            let Some(level) = md001_target_level(&prefix, line) else { return Vec::new() };
            let Some(new) = set_atx_level(&text, level) else { return Vec::new() };
            one(t!("problems.fix-heading-level", level = level, rule = rule_s), vec![(start..start + text.len(), new)])
        }
        "MD025" => {
            if let Some(new) = set_atx_level(&text, 2) {
                return one(t!("problems.fix-heading-level", level = 2, rule = rule_s), vec![(start..start + text.len(), new)]);
            }
            // 밑줄식 H1: 밑줄 `===` → `---`
            if line + 1 < n {
                let (ustart, under) = line_at(rope, line + 1);
                if md_studio_document::scan::setext_underline(&under) == Some(1) {
                    return one(t!("problems.fix-heading-level", level = 2, rule = rule_s), vec![(ustart..ustart + under.len(), under.replace('=', "-"))]);
                }
            }
            Vec::new()
        }
        "MD042" => {
            let edits: Vec<_> = empty_links(&text).into_iter().map(|(all, inner)| (start + all.start..start + all.end, text[inner].to_string())).collect();
            if edits.is_empty() { Vec::new() } else { one(t!("problems.fix-unlink-empty", rule = rule_s), edits) }
        }
        "MD045" => {
            let edits: Vec<_> = missing_alts(&text).into_iter().filter(|(_, alt)| !alt.is_empty()).map(|(r, alt)| (start + r.start..start + r.end, alt)).collect();
            if edits.is_empty() { Vec::new() } else { one(t!("problems.fix-alt-from-file", rule = rule_s), edits) }
        }
        _ => Vec::new(),
    }
}

/// 줄 `line`의 깨진 링크·그림 빠른 수정(MD057). `dir` = 문서 폴더.
pub(crate) fn broken_link_fixes(rope: &Rope, line: usize, dir: &Path, exists: impl Fn(&Path) -> bool) -> Vec<Fix> {
    if line >= rope.lines_len() {
        return Vec::new();
    }
    let (start, text) = line_at(rope, line);
    let spans = md_studio_insert::links::broken_in_line(&text, dir, exists);
    let edit_of = |s: &md_studio_insert::links::BrokenSpan| {
        let new = if s.image { String::new() } else { text[s.text.clone()].to_string() };
        (start + s.range.start..start + s.range.end, new)
    };
    let mut out: Vec<Fix> = spans
        .iter()
        .map(|s| {
            let edit = edit_of(s);
            let title = if s.image {
                t!("problems.fix-drop-image", target = s.target.clone())
            } else {
                t!("problems.fix-unlink", target = s.target.clone())
            };
            Fix { title, caret: Some(edit.0.start + edit.1.len()), edits: vec![edit], command: None, preferred: true }
        })
        .collect();
    if spans.len() > 1 {
        let edits: Vec<_> = spans.iter().map(edit_of).collect();
        let caret = edits.first().map(|(r, s)| r.start + s.len());
        out.push(Fix { title: t!("problems.fix-unlink-all", count = spans.len()), edits, caret, command: None, preferred: false });
    }
    out
}

/// 범위와 겹치는 우리 린트 진단의 빠른 수정들(같은 수정은 한 번). `diags` = (규칙, 진단 바이트 범위).
pub(crate) fn fixes_for(
    rope: &Rope,
    diags: &[(String, Range<usize>)],
    range: Range<usize>,
    dir: Option<&Path>,
    exists: impl Fn(&Path) -> bool + Copy,
) -> Vec<Fix> {
    let mut seen: Vec<(String, usize)> = Vec::new();
    let mut out: Vec<Fix> = Vec::new();
    let mut any_fixable = false;
    for (code, r) in diags {
        if r.start > range.end || range.start > r.end {
            continue;
        }
        let line = rope.offset_to_position(r.start.min(rope.len())).line as usize;
        if seen.contains(&(code.clone(), line)) {
            continue;
        }
        seen.push((code.clone(), line));
        let mut found = Vec::new();
        if code == "MD057" {
            if let Some(dir) = dir {
                found = broken_link_fixes(rope, line, dir, exists);
            }
        } else if matches!(code.as_str(), "MD001" | "MD025" | "MD042" | "MD045") {
            // 문제 하나만 고친다(F7 대상이 아니라 「문서 전체 수정」 항목은 붙이지 않는다)
            found = structure_fixes(rope, code, line);
        } else if is_fixable(Some(LINT_SOURCE), Some(code)) {
            any_fixable = true;
            if let Some(edits) = line_fix(rope, code, line) {
                let caret = edits.first().map(|(r, s)| r.start + s.len());
                found.push(Fix { title: t!("problems.fix-line", rule = code.clone()), edits, caret, command: None, preferred: true });
            }
        }
        for f in found {
            if !out.iter().any(|o| o.edits == f.edits && o.command == f.command) {
                out.push(f);
            }
        }
    }
    if any_fixable {
        out.push(Fix { title: t!("problems.fix-document"), edits: Vec::new(), caret: None, command: Some(AUTOFIX_COMMAND), preferred: false });
    }
    out
}

/// 편집기의 우리 린트 진단(규칙, 바이트 범위).
///
/// `range` 가 걸친 줄들의 진단만 모은다(린트 진단은 한 줄 안에 있다): 예전에는 캐럿이 움직일 때마다(코드 동작 조회) 진단 전체를
/// 사본으로 모아, 진단 수천 개인 큰 글에서 글자마다 그만큼 일했다(2026-11-12).
fn lint_diagnostics(state: &EditorState, range: &Range<usize>) -> Vec<(String, Range<usize>)> {
    let Some(set) = state.diagnostics() else { return Vec::new() };
    let rope = state.text();
    let len = rope.len();
    let first = rope.offset_to_position(range.start.min(len)).line as usize;
    let last = rope.offset_to_position(range.end.min(len)).line as usize;
    let lines = rope.line_start_offset(first)..rope.line_end_offset(last) + 1;
    set.range(lines)
        .filter(|e| e.source.as_deref() == Some(LINT_SOURCE))
        .filter_map(|e| Some((e.code.as_ref()?.to_string(), e.range.clone())))
        .collect()
}

/// 편집기의 그 범위 빠른 수정(시험·문제 창).
pub(crate) fn fixes_in_editor(state: &EditorState, range: Range<usize>, dir: Option<&Path>) -> Vec<Fix> {
    fixes_for(state.text(), &lint_diagnostics(state, &range), range, dir, |p: &Path| p.exists())
}

/// 그 줄의 빠른 수정 하나(본문·거터 문맥 메뉴 「이 문제 교정」): 글을 고치는 수정 중 권하는 것을 먼저, 없으면 `None`.
/// 「문서 전체 자동 교정」 같은 명령 수정은 고르지 않는다(줄 하나만 고친다).
pub(crate) fn line_quick_fix(state: &EditorState, line: usize, dir: Option<&Path>) -> Option<Fix> {
    let rope = state.text();
    if line >= rope.lines_len() {
        return None;
    }
    let start = rope.line_start_offset(line);
    let end = rope.line_end_offset(line);
    let fixes: Vec<Fix> = fixes_in_editor(state, start..end, dir).into_iter().filter(|f| f.command.is_none() && !f.edits.is_empty()).collect();
    fixes.iter().find(|f| f.preferred).or(fixes.first()).cloned()
}

/// [`Fix`] 를 지금 글에 넣는다(편집 자리의 원래 글은 지금 글에서 뜬다 — 부르는 쪽이 글 판을 확인한다).
pub(crate) fn apply_fix_now(state: &mut EditorState, fix: &Fix, window: &mut Window, cx: &mut gpui_kit::Context<EditorState>) -> bool {
    let len = state.text().len();
    if fix.edits.iter().any(|(r, _)| r.start > r.end || r.end > len) {
        return false;
    }
    let edits = fix.edits.iter().map(|(r, new)| (r.clone(), state.text().slice(r.clone()).to_string(), new.clone())).collect();
    apply_fix(state, edits, fix.caret, window, cx)
}

/// 빠른 수정을 편집기에 넣는다(바꾸기 한 번 = 실행 취소 한 번). 그 사이 글이 바뀌어 편집 자리의 원래 글이 다르면 넣지 않는다.
pub(crate) fn apply_fix(state: &mut EditorState, edits: Vec<(Range<usize>, String, String)>, caret: Option<usize>, window: &mut Window, cx: &mut gpui_kit::Context<EditorState>) -> bool {
    let len = state.text().len();
    let fresh = edits.iter().all(|(r, old, _)| r.start <= r.end && r.end <= len && state.text().slice(r.clone()) == old.as_str());
    if !fresh || edits.is_empty() {
        return false;
    }
    crate::tab_flags::guarded_edits(state, edits.into_iter().map(|(r, _, new)| (r, new)).collect(), window, cx);
    if let Some(c) = caret {
        let c = c.min(state.text().len());
        state.set_selected_range(c..c, cx);
    }
    true
}

/// 마크다운 린트 빠른 수정 공급자.
pub(crate) struct MdLintFixes {
    pub dir: DirFn,
}

impl CodeActionProvider for MdLintFixes {
    fn id(&self) -> SharedString {
        "md-lint-fixes".into()
    }

    fn code_actions(&self, state: Entity<EditorState>, range: Range<usize>, _window: &mut Window, cx: &mut App) -> Task<Result<Vec<lsp_types::CodeAction>>> {
        let dir = (self.dir)(cx);
        let s = state.read(cx);
        let fixes = fixes_in_editor(s, range, dir.as_deref());
        Task::ready(Ok(fixes.into_iter().map(|f| code_action_of(s.text(), f)).collect()))
    }

    fn perform_code_action(
        &self,
        state: Entity<EditorState>,
        action: lsp_types::CodeAction,
        _push_to_history: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Task<Result<()>> {
        let Some(data) = action.data else { return Task::ready(Ok(())) };
        // 편집기 갱신 중에 불린다(카드 링크·코드 동작 메뉴): 미뤄서 넣는다.
        if let Some(cmd) = data.get("command").and_then(|c| c.as_str()).map(str::to_string) {
            window.defer(cx, move |_, cx| {
                let _ = lumi_shell::dispatch(cx, &cmd);
            });
            return Task::ready(Ok(()));
        }
        let Some((edits, caret)) = fix_from_data(&data) else { return Task::ready(Ok(())) };
        window.defer(cx, move |window, cx| {
            state.update(cx, |s, cx| {
                apply_fix(s, edits, caret, window, cx);
            });
        });
        Task::ready(Ok(()))
    }
}

/// 빠른 수정 → 포크 코드 동작. 편집마다 원래 글을 함께 담는다(적용 때 그 사이 바뀌었는지 본다).
fn code_action_of(text: &Rope, f: Fix) -> lsp_types::CodeAction {
    let data = match f.command {
        Some(cmd) => serde_json::json!({ "command": cmd }),
        None => serde_json::json!({
            "edits": f.edits.iter().map(|(r, s)| serde_json::json!([r.start, r.end, text.slice(r.clone()).to_string(), s])).collect::<Vec<_>>(),
            "caret": f.caret,
        }),
    };
    lsp_types::CodeAction {
        title: f.title,
        kind: Some(lsp_types::CodeActionKind::QUICKFIX),
        is_preferred: Some(f.preferred),
        data: Some(data),
        ..Default::default()
    }
}

/// 코드 동작 `data` → (편집(범위, 원래 글, 새 글), 캐럿).
type FixData = (Vec<(Range<usize>, String, String)>, Option<usize>);

fn fix_from_data(v: &serde_json::Value) -> Option<FixData> {
    let edits = v
        .get("edits")?
        .as_array()?
        .iter()
        .map(|e| {
            let a = e.as_array()?;
            let start = usize::try_from(a.first()?.as_u64()?).ok()?;
            let end = usize::try_from(a.get(1)?.as_u64()?).ok()?;
            Some((start..end, a.get(2)?.as_str()?.to_string(), a.get(3)?.as_str()?.to_string()))
        })
        .collect::<Option<Vec<_>>>()?;
    let caret = v.get("caret").and_then(|c| c.as_u64()).and_then(|c| usize::try_from(c).ok());
    Some((edits, caret))
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;
    use md_studio_editing::autofix::detect;
    use md_studio_editing::edits::apply;

    fn apply_all(text: &str, edits: &[(Range<usize>, String)]) -> String {
        apply(text, edits)
    }

    /// 한 규칙·한 줄 교정 = 문서 전체 F7 에서 그 문제 하나만 넘긴 결과.
    fn same_as_f7(text: &str) {
        let rope = Rope::from(text);
        let lines: Vec<&str> = line_spans(text).into_iter().map(|(r, _)| &text[r]).collect();
        for issue in detect(&lines) {
            let whole = auto_fix_with_newline(&lines, std::slice::from_ref(&issue), md_studio_editing::edits::newline_of(text));
            let want = apply(text, &edits_from_lines(text, &whole.lines));
            let got = line_fix(&rope, issue.rule, issue.line).map_or_else(|| text.to_string(), |e| apply_all(text, &e));
            assert_eq!(got, want, "{} 줄 {}", issue.rule, issue.line);
        }
    }

    #[test]
    fn line_fix_matches_whole_document_f7() {
        same_as_f7("#제목\n##   둘\n  ### 셋\n공백 \n a\tb\n(글)[주소]\n\n\n\n\n끝\n```\nSELECT a FROM t\n```\n");
        same_as_f7("a\r\n\r\n\r\n\r\n\r\nb  \r\n#c\r\n");
        same_as_f7("x\n\n\n\n");
        same_as_f7("```\nfn main() {}\n");
        // 2026-11-25 에 F7 로 옮긴 규칙들(MD022·026·034·047)
        same_as_f7("---\nt: a\n---\n#소개.\n본문 https://a.com 끝\n## 둘:\n제목\n===\n뒤 (https://b.com/x_(y)).");
        same_as_f7("앞\r\n## 제목.\r\n주소 https://a.com\r\n끝");
        same_as_f7("   ");
    }

    #[test]
    fn bare_url_and_final_newline_line_fixes() {
        let fix = |text: &str, rule: &str, line: usize| line_fix(&Rope::from(text), rule, line).map(|e| apply_all(text, &e));
        assert_eq!(fix("가 https://a.com, 나 https://b.com.\n", "MD034", 0).as_deref(), Some("가 <https://a.com>, 나 <https://b.com>.\n"));
        assert_eq!(fix("a\r\nb", "MD047", 1).as_deref(), Some("a\r\nb\r\n"));
        // 끝 줄이 아니면 MD047 은 없다
        assert_eq!(fix("a\nb", "MD047", 0), None);
        assert_eq!(fix("# 제목!\n", "MD026", 0).as_deref(), Some("# 제목\n"));
    }

    #[test]
    fn structure_rules_get_single_fixes() {
        let run = |text: &str, rule: &str, line: usize| {
            let f = structure_fixes(&Rope::from(text), rule, line);
            assert!(f.len() <= 1, "{f:?}");
            f.first().map(|f| {
                // 제목 문구(규칙 번호를 담는다)는 UI 시험 `quick_fix::structure_quick_fixes_change_one_problem`이 본다
                assert!(f.preferred && f.command.is_none(), "{f:?}");
                apply_all(text, &f.edits)
            })
        };
        assert_eq!(run("# 가\n\n#### 라\n", "MD001", 2).as_deref(), Some("# 가\n\n## 라\n"));
        assert_eq!(run("# 가\n\n# 나\n", "MD025", 2).as_deref(), Some("# 가\n\n## 나\n"));
        assert_eq!(run("# 가\n\n나\n===\n", "MD025", 2).as_deref(), Some("# 가\n\n나\n---\n"));
        assert_eq!(run("앞 [글]() 뒤 [샵](#)\n", "MD042", 0).as_deref(), Some("앞 글 뒤 샵\n"));
        assert_eq!(run("![](img/사진.png) ![ ](b.jpg \"t\")\n", "MD045", 0).as_deref(), Some("![사진](img/사진.png) ![b](b.jpg \"t\")\n"));
        assert_eq!(run("![](data:image/png;base64,xx)\n", "MD045", 0), None);
        assert_eq!(run("# 가\n\n# 나\n", "MD024", 2), None);
        // 고친 뒤에는 그 규칙이 다시 걸리지 않는다
        for (text, rule, line) in [("# 가\n\n#### 라\n", "MD001", 2), ("# 가\n\n# 나\n", "MD025", 2), ("[글]()\n", "MD042", 0), ("![](a.png)\n", "MD045", 0)] {
            let out = run(text, rule, line).unwrap();
            assert!(!md_studio_structure::lint::report(&out).iter().any(|r| r.rule == rule), "{rule}: {out}");
        }
    }

    #[test]
    fn heading_blank_lines_are_inserted() {
        let fix = |text: &str, line: usize| line_fix(&Rope::from(text), "MD022", line).map(|e| apply_all(text, &e));
        assert_eq!(fix("앞\n## 제목\n뒤\n", 1).as_deref(), Some("앞\n\n## 제목\n\n뒤\n"));
        assert_eq!(fix("# 제목\n뒤\n", 0).as_deref(), Some("# 제목\n\n뒤\n"));
        assert_eq!(fix("앞\r\n## 제목\r\n\r\n뒤\r\n", 1).as_deref(), Some("앞\r\n\r\n## 제목\r\n\r\n뒤\r\n"));
        // 밑줄식 제목은 밑줄 다음에
        assert_eq!(fix("앞\n\n제목\n===\n뒤\n", 2).as_deref(), Some("앞\n\n제목\n===\n\n뒤\n"));
        // 앞맺음 바로 다음 제목의 위쪽은 그대로
        assert_eq!(fix("---\ntitle: a\n---\n# 제목\n뒤\n", 3).as_deref(), Some("---\ntitle: a\n---\n# 제목\n\n뒤\n"));
        assert_eq!(fix("앞\n\n## 제목\n\n뒤\n", 2), None);
    }

    #[test]
    fn line_fix_touches_only_that_line() {
        let text = "a \nb \nc";
        let e = line_fix(&Rope::from(text), "MD009", 1).unwrap();
        assert_eq!(apply_all(text, &e), "a \nb\nc");
    }

    #[test]
    fn broken_links_unlink_or_drop() {
        let text = "앞\n[글](없음.md) ![대체](x.png) [w](https://a)\n";
        let rope = Rope::from(text);
        let f = broken_link_fixes(&rope, 1, Path::new("C:/doc"), |_| false);
        assert_eq!(f.len(), 3, "{f:?}");
        assert_eq!(apply_all(text, &f[0].edits), "앞\n글 ![대체](x.png) [w](https://a)\n");
        assert_eq!(apply_all(text, &f[1].edits), "앞\n[글](없음.md)  [w](https://a)\n");
        assert_eq!(apply_all(text, &f[2].edits), "앞\n글  [w](https://a)\n");
        assert_eq!(f[0].caret, Some(text.find('[').unwrap() + "글".len()));
    }
}
