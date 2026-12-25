//! 캐럿 줄의 제목 경로(원본 보기 띠 「제목 경로」, `mdcToggleHeadingPath`): `장 › 절 › 항`.
//! 캐럿 줄 위(그 줄 포함)의 제목을 단계 쌓기로 모은다 — 같거나 얕은 단계가 오면 그 아래를 버린다.

/// 캐럿 줄(0부터)의 제목 경로.
pub fn heading_path(text: &str, line: usize) -> Vec<String> {
    let mut stack: Vec<(usize, String)> = Vec::new();
    for h in md_studio_document::scan::headings(text) {
        if h.line > line {
            break;
        }
        while stack.last().is_some_and(|(lv, _)| *lv >= h.level) {
            stack.pop();
        }
        stack.push((h.level, h.title));
    }
    stack.into_iter().map(|(_, t)| t).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacks_by_level() {
        let t = "# A\n## B\ntext\n### C\n## D\nx\n";
        assert_eq!(heading_path(t, 2), ["A", "B"]);
        assert_eq!(heading_path(t, 3), ["A", "B", "C"]);
        assert_eq!(heading_path(t, 5), ["A", "D"]);
        assert!(heading_path("plain\n", 0).is_empty());
    }

    #[test]
    fn ignores_fenced_hashes() {
        assert_eq!(heading_path("# A\n```\n# not\n```\nx\n", 4), ["A"]);
    }
}
