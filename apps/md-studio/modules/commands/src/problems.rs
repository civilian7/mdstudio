//! 문제 줄과 다음/이전 문제(원본 `MakeProblemNavProc` → `TMdDocTab.GoToNextIssue`).
//! 문제는 목차 판 「문제」 탭과 같은 것: 고칠 수 있는 규칙(`autofix::detect`) + 보고만 하는 규칙(`lint::report`).
//! 끝에서 돌아 처음으로 간다. 없으면 `None` — 부르는 쪽이 「문제가 없습니다」를 말한다(조용하면 키가 안 먹은 줄 안다).

/// 문제가 있는 줄(0부터, 차례·중복 없음).
pub fn problem_lines(text: &str) -> Vec<usize> {
    let lines = md_studio_document::scan::split_lines(text);
    let mut out: Vec<usize> = md_studio_editing::autofix::detect(&lines).into_iter().map(|i| i.line).collect();
    out.extend(md_studio_structure_lint(text));
    out.sort_unstable();
    out.dedup();
    out
}

fn md_studio_structure_lint(text: &str) -> Vec<usize> {
    md_studio_structure::lint::report(text).into_iter().map(|r| r.line).collect()
}

/// 캐럿 줄에서 다음(`forward`)·이전 문제 줄. 끝에서 돈다.
pub fn next_line(lines: &[usize], caret: usize, forward: bool) -> Option<usize> {
    if forward {
        lines.iter().copied().find(|&l| l > caret).or_else(|| lines.first().copied())
    } else {
        lines.iter().rev().copied().find(|&l| l < caret).or_else(|| lines.last().copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_both_ways() {
        let l = [2, 5, 9];
        assert_eq!(next_line(&l, 5, true), Some(9));
        assert_eq!(next_line(&l, 9, true), Some(2));
        assert_eq!(next_line(&l, 5, false), Some(2));
        assert_eq!(next_line(&l, 1, false), Some(9));
        assert_eq!(next_line(&[], 1, true), None);
    }

    #[test]
    fn finds_lint_problems() {
        // H1 → H3 건너뛰기(MD001)와 파일 끝 줄바꿈 없음(MD047)
        let lines = problem_lines("# a\n\n### b\n\ntext");
        assert!(lines.contains(&2), "{lines:?}");
        assert!(!lines.is_empty());
    }
}
