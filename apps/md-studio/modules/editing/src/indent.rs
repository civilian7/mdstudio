//! 들여쓰기·내어쓰기(Ctrl+] / Ctrl+[)를 마크다운 줄 종류에 맞게(2026-11-12 사용자: 마크다운에서 줄 앞 공백은 목록 밖에서는
//! 뜻이 없거나 해롭다 — 보통 문단은 4칸이면 코드 블록이 된다).
//!
//! | 줄 | 들여쓰기 | 내어쓰기 |
//! |---|---|---|
//! | `#` 제목 | 제목 수준 내리기(`#` 하나 더) | 제목 수준 올리기 |
//! | 목록 항목·그 항목에 딸린 줄 | 한 단계 안으로(공백 `unit` 칸) | 한 단계 밖으로 |
//! | 코드 블록(울타리) 안 | 공백 `unit` 칸 | 공백 `unit` 칸까지 빼기 |
//! | 그 밖(문단·표·빈 줄 …) | 아무것도 안 함 | 아무것도 안 함 |
//!
//! 고른 글이 없고 캐럿이 제목 줄이면 **그 절의 하위 제목도 함께** 바꾼다(목차 창의 「제목 수준 올리기/내리기」와 같다).
//! 고른 글이 있으면 걸친 줄마다 위 규칙을 따로 적용한다. 제목 수준이 1~6 을 벗어나는 줄이 하나라도 있으면 제목은 아무것도
//! 바꾸지 않는다(절의 모양이 틀어지지 않게).

use std::ops::Range;

use crate::lines::{FenceStep, fence_steps};

/// `#` 제목 줄의 (앞 공백 수, 단계). 아니면 `None`.
pub(crate) fn atx(line: &str) -> Option<(usize, usize)> {
    let line = line.strip_suffix('\r').unwrap_or(line);
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = &line[indent..];
    let level = rest.len() - rest.trim_start_matches('#').len();
    let after = &rest[level..];
    ((1..=6).contains(&level) && (after.is_empty() || after.starts_with([' ', '\t']))).then_some((indent, level))
}

/// 줄 앞 공백의 바이트 수와 칸 수(탭은 한 칸으로 센다 — 내어쓰기는 탭 하나를 한 단계로 뺀다).
fn lead(line: &str) -> usize {
    line.len() - line.trim_start_matches([' ', '\t']).len()
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

/// 목록 항목의 머리(`-`·`*`·`+`·`1.`·`1)` 뒤에 공백 또는 줄 끝)로 시작하는가.
fn is_list_item(line: &str) -> bool {
    let t = line.trim_start_matches([' ', '\t']);
    let t = t.strip_suffix('\r').unwrap_or(t);
    let rest = if let Some(r) = t.strip_prefix(['-', '*', '+']) {
        r
    } else {
        let digits = t.len() - t.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits == 0 || digits > 9 {
            return false;
        }
        match t[digits..].strip_prefix(['.', ')']) {
            Some(r) => r,
            None => return false,
        }
    };
    rest.is_empty() || rest.starts_with([' ', '\t'])
}

/// 목록 항목이거나 목록 항목에 딸린 줄(위로 올라가며 자기보다 덜 들여 쓴 첫 줄이 목록 항목)인가.
fn in_list(lines: &[&str], at: usize) -> bool {
    if is_list_item(lines[at]) {
        return true;
    }
    let mine = lead(lines[at]);
    if mine == 0 || is_blank(lines[at]) {
        return false;
    }
    let mut want = mine;
    for i in (0..at).rev() {
        let l = lines[i];
        if is_blank(l) {
            continue;
        }
        let w = lead(l);
        if w < want {
            if is_list_item(l) {
                return true;
            }
            if w == 0 {
                return false;
            }
            want = w;
        }
    }
    false
}

/// 공백 `unit` 칸을 넣거나(`outdent` 아님) 앞 공백을 `unit` 칸까지(탭이면 탭 하나) 빼는 편집. 뺄 것이 없으면 `None`.
fn shift_spaces(line: &str, start: usize, unit: usize, outdent: bool) -> Option<(Range<usize>, String)> {
    if !outdent {
        return Some((start..start, " ".repeat(unit)));
    }
    let n = if line.starts_with('\t') { 1 } else { line.bytes().take(unit).take_while(|&b| b == b' ').count() };
    (n > 0).then(|| (start..start + n, String::new()))
}

/// Tab·Shift+Tab 이 할 일.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabAction {
    /// 이 편집을 넣는다(제목 수준·목록 단계).
    Edits(Vec<(Range<usize>, String)>),
    /// 아무것도 하지 않는다(보통 문단·표 — 공백을 넣으면 뜻이 없거나 코드 블록이 된다).
    Swallow,
    /// 편집기의 보통 Tab 에 맡긴다(코드 블록 안, 빈 줄의 캐럿).
    Fallback,
}

/// 마크다운 문서에서 Tab(`outdent` = false)·Shift+Tab 을 줄 종류에 맞게([`indent_edits`]와 같은 규칙).
/// 걸친 줄이 모두 코드 블록 안이거나 캐럿만 있는 빈 줄이면 편집기에 맡긴다.
pub fn tab_action(text: &str, sel: Range<usize>, unit: usize, outdent: bool) -> TabAction {
    let (s, e) = (sel.start.min(sel.end).min(text.len()), sel.start.max(sel.end).min(text.len()));
    let lines: Vec<&str> = text.split('\n').collect();
    let mut starts = Vec::with_capacity(lines.len());
    let mut at = 0;
    for l in &lines {
        starts.push(at);
        at += l.len() + 1;
    }
    let line_of = |off: usize| starts.partition_point(|&st| st <= off).saturating_sub(1);
    let first = line_of(s);
    let mut last = line_of(e);
    if e > s && last > first && starts[last] == e {
        last -= 1;
    }
    if s == e && is_blank(lines[first]) {
        return TabAction::Fallback;
    }
    let steps = fence_steps(&lines);
    let code = |i: usize| steps[i].0 != FenceStep::None || steps[i].1;
    if (first..=last).filter(|&i| !is_blank(lines[i])).all(code) {
        return TabAction::Fallback;
    }
    let edits = indent_edits(text, sel, unit, outdent, true);
    if edits.is_empty() { TabAction::Swallow } else { TabAction::Edits(edits) }
}

/// 들여쓰기(`outdent` = false)·내어쓰기 편집. `sel` = 고른 범위(바이트, 비면 캐럿), `unit` = 한 단계 공백 수.
/// `markdown` 이 거짓(소스코드 탭)이면 걸친 줄 모두 공백 들여쓰기. 바꿀 것이 없으면 빈 벡터.
pub fn indent_edits(text: &str, sel: Range<usize>, unit: usize, outdent: bool, markdown: bool) -> Vec<(Range<usize>, String)> {
    let unit = unit.clamp(1, 8);
    let (s, e) = (sel.start.min(sel.end).min(text.len()), sel.start.max(sel.end).min(text.len()));
    let lines: Vec<&str> = text.split('\n').collect();
    let mut starts = Vec::with_capacity(lines.len());
    let mut at = 0;
    for l in &lines {
        starts.push(at);
        at += l.len() + 1;
    }
    let line_of = |off: usize| starts.partition_point(|&st| st <= off).saturating_sub(1);
    let first = line_of(s);
    let mut last = line_of(e);
    // 고른 범위가 줄 처음에서 끝나면 그 줄은 걸치지 않은 것으로 본다
    if e > s && last > first && starts[last] == e {
        last -= 1;
    }
    let caret_only = s == e;
    if !markdown {
        return (first..=last).filter(|&i| !is_blank(lines[i])).filter_map(|i| shift_spaces(lines[i], starts[i], unit, outdent)).collect();
    }
    let steps = fence_steps(&lines);
    let code = |i: usize| steps[i].0 != FenceStep::None || steps[i].1;
    // 제목: 캐럿만 있으면 그 절의 하위 제목까지
    let mut heads: Vec<usize> = (first..=last).filter(|&i| !code(i) && atx(lines[i]).is_some()).collect();
    if caret_only && let Some(&h) = heads.first() {
        let level = atx(lines[h]).map_or(0, |a| a.1);
        for i in h + 1..lines.len() {
            if code(i) {
                continue;
            }
            match atx(lines[i]) {
                Some((_, l)) if l <= level => break,
                Some(_) => heads.push(i),
                None => {}
            }
        }
    }
    let delta: i32 = if outdent { -1 } else { 1 };
    let heads_ok = heads.iter().all(|&i| atx(lines[i]).is_some_and(|(_, l)| (1..=6).contains(&(l as i32 + delta))));
    let mut edits = Vec::new();
    let mut touched = vec![false; 0];
    touched.resize(lines.len(), false);
    if heads_ok {
        for &i in &heads {
            let (indent, _) = atx(lines[i]).expect("제목 줄");
            let at = starts[i] + indent;
            edits.push(if outdent { (at..at + 1, String::new()) } else { (at..at, "#".to_string()) });
            touched[i] = true;
        }
    }
    for i in first..=last {
        if touched[i] || is_blank(lines[i]) || (!code(i) && atx(lines[i]).is_some()) {
            continue;
        }
        if (code(i) || in_list(&lines, i))
            && let Some(edit) = shift_spaces(lines[i], starts[i], unit, outdent)
        {
            edits.push(edit);
        }
    }
    edits.sort_by_key(|(r, _)| r.start);
    edits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edits::apply;

    fn run(text: &str, needle: &str, outdent: bool) -> String {
        let at = text.find(needle).unwrap();
        apply(text, &indent_edits(text, at..at, 2, outdent, true))
    }

    #[test]
    fn heading_shifts_its_section() {
        let t = "# 가\n\n## 나\n\n### 다\n\n## 라\n\n# 마\n";
        assert_eq!(run(t, "## 나", false), "# 가\n\n### 나\n\n#### 다\n\n## 라\n\n# 마\n");
        assert_eq!(run(t, "## 나", true), "# 가\n\n# 나\n\n## 다\n\n## 라\n\n# 마\n");
        // 1 단계는 더 올릴 수 없다 — 아무것도 바꾸지 않는다
        assert_eq!(run(t, "# 가", true), t);
        // 6 단계를 넘는 하위가 있으면 절 전체를 그대로 둔다
        let deep = "##### 가\n###### 나\n";
        assert_eq!(run(deep, "##### 가", false), deep);
    }

    #[test]
    fn list_items_and_their_lines_move_one_step() {
        let t = "- 가\n- 나\n  딸린 줄\n1. 다\n";
        assert_eq!(run(t, "- 나", false), "- 가\n  - 나\n  딸린 줄\n1. 다\n");
        assert_eq!(run(t, "딸린", false), "- 가\n- 나\n    딸린 줄\n1. 다\n");
        assert_eq!(run(t, "딸린", true), "- 가\n- 나\n딸린 줄\n1. 다\n");
        assert_eq!(run(t, "1. 다", false), "- 가\n- 나\n  딸린 줄\n  1. 다\n");
        // 고른 줄들: 걸친 목록 줄 모두
        let all = indent_edits(t, 0..t.find("1.").unwrap(), 2, false, true);
        assert_eq!(apply(t, &all), "  - 가\n  - 나\n    딸린 줄\n1. 다\n");
    }

    #[test]
    fn paragraphs_do_nothing_and_code_shifts_spaces() {
        let t = "보통 문단\n\n| a | b |\n\n```rust\nfn x() {}\n```\n";
        assert_eq!(run(t, "보통", false), t);
        assert_eq!(run(t, "| a", false), t);
        assert_eq!(run(t, "fn x", false), "보통 문단\n\n| a | b |\n\n```rust\n  fn x() {}\n```\n");
        // 울타리 안의 `#` 줄은 제목이 아니다
        let c = "```\n# 주석\n```\n";
        assert_eq!(run(c, "# 주석", false), "```\n  # 주석\n```\n");
        assert_eq!(run("    x\n", "x", true), "    x\n");
    }

    #[test]
    fn tab_key_follows_the_same_rules() {
        let t = "# 가\n\n문단\n\n- 목록\n\n```\ncode\n```\n";
        let at = |n: &str| t.find(n).unwrap();
        assert!(matches!(tab_action(t, at("# 가")..at("# 가"), 2, false), TabAction::Edits(_)));
        assert_eq!(tab_action(t, at("문단")..at("문단"), 2, false), TabAction::Swallow);
        assert!(matches!(tab_action(t, at("- 목록")..at("- 목록"), 2, false), TabAction::Edits(_)));
        assert_eq!(tab_action(t, at("code")..at("code"), 2, false), TabAction::Fallback);
        // 빈 줄의 캐럿은 편집기에 맡긴다
        let blank = t.find("

").unwrap() + 1;
        assert_eq!(tab_action(t, blank..blank, 2, false), TabAction::Fallback);
        // 1 단계 제목의 Shift+Tab 은 아무것도 안 한다
        assert_eq!(tab_action(t, 0..0, 2, true), TabAction::Swallow);
    }

    #[test]
    fn source_tabs_shift_every_line() {
        let t = "a\n\tb\n\nc\n";
        assert_eq!(apply(t, &indent_edits(t, 0..t.len(), 4, false, false)), "    a\n    \tb\n\n    c\n");
        assert_eq!(apply(t, &indent_edits(t, 0..t.len(), 4, true, false)), "a\nb\n\nc\n");
        // CRLF
        let w = "# 가\r\n- 나\r\n";
        assert_eq!(apply(w, &indent_edits(w, 0..0, 2, false, true)), "## 가\r\n- 나\r\n");
    }
}
