//! 줄·제목 이동. 원본 `TMdEditActions.GotoLine`, `TSCMarkdownSourceEditor.GoToHeading`.

use md_studio_document::scan::headings;

/// 「줄로 이동」 입력: 1부터의 줄 번호. 숫자가 아니거나 0 이하면 `None` — 원본은 그때 **조용히 물러난다**
/// (오타에 오류 창을 띄우면 다시 부르는 것보다 치우는 것이 번거롭다). 줄 수보다 크면 마지막 줄로 접는다.
/// 돌려주는 값은 0부터의 줄.
pub fn parse_goto_line(input: &str, line_count: usize) -> Option<usize> {
    let n: i64 = input.trim().parse().ok()?;
    if n <= 0 || line_count == 0 {
        return None;
    }
    Some((n as usize).min(line_count) - 1)
}

/// 다음/이전 제목 줄(0부터). 다음은 캐럿 줄보다 **아래**의 첫 제목, 이전은 캐럿 줄보다 **위**의 마지막 제목이다 —
/// 캐럿이 앉은 제목 줄 자신은 「이전」이 아니다(그리로 가면 글쇠가 안 먹은 것처럼 보인다). 끝에서 돌지 않는다.
pub fn heading_target(text: &str, caret_line: usize, next: bool) -> Option<usize> {
    let heads = headings(text);
    if next {
        heads.iter().find(|h| h.line > caret_line).map(|h| h.line)
    } else {
        heads.iter().rev().find(|h| h.line < caret_line).map(|h| h.line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goto_line_input() {
        assert_eq!(parse_goto_line(" 3 ", 10), Some(2));
        assert_eq!(parse_goto_line("99", 10), Some(9));
        assert_eq!(parse_goto_line("0", 10), None);
        assert_eq!(parse_goto_line("-2", 10), None);
        assert_eq!(parse_goto_line("abc", 10), None);
        assert_eq!(parse_goto_line("1", 0), None);
    }

    #[test]
    fn heading_steps_skip_own_line_and_code() {
        let t = "# A\ntext\n```\n# code\n```\n## B\nx";
        assert_eq!(heading_target(t, 0, true), Some(5));
        assert_eq!(heading_target(t, 5, true), None);
        assert_eq!(heading_target(t, 5, false), Some(0));
        assert_eq!(heading_target(t, 0, false), None);
        assert_eq!(heading_target(t, 3, false), Some(0));
    }
}
