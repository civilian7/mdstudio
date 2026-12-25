//! 에이전트용 참조 글(원본 `TfrmMain.SendToAgent`). 앱이 번역한 머리·안내 글을 넣고, 여기서는 줄 범위·울타리만 정한다.
//!
//! - 고른 끝이 다음 줄 첫 칸이면 그 줄은 고르지 않은 것이다(줄을 통째로 고른 흔한 모양).
//! - 울타리는 본문에 든 가장 긴 백틱 줄보다 길어야 본문이 울타리를 닫지 않는다(최소 3).

/// 고른 범위(바이트)의 줄 범위 (첫 줄, 끝 줄) — 1부터.
pub fn selection_lines(text: &str, range: std::ops::Range<usize>) -> (usize, usize) {
    let end = range.end.min(text.len());
    let start = range.start.min(end);
    let line_of = |at: usize| text[..at].bytes().filter(|&b| b == b'\n').count();
    let first = line_of(start);
    let mut last = line_of(end);
    let at_line_start = end == 0 || text.as_bytes()[end - 1] == b'\n';
    if at_line_start && last > first {
        last -= 1;
    }
    (first + 1, last + 1)
}

/// 본문을 마크다운 울타리로 감싼다.
pub fn fenced(text: &str) -> String {
    let mut run = 0usize;
    let mut longest = 0usize;
    for c in text.chars() {
        if c == '`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat(3.max(longest + 1));
    format!("{fence}markdown\n{}\n{fence}", text.trim_end_matches(['\n', '\r']))
}

/// 참조 글 전체. `header` = 문서 줄(번역됨), `where_line` = 「고른 곳: a~b행」/「커서: n행」(번역됨), `hint` = 도구 안내.
pub fn reference(header: &str, where_line: &str, hint: &str, selected: Option<&str>) -> String {
    let mut out = format!("{header}\n{where_line}\n{hint}\n");
    if let Some(s) = selected.filter(|s| !s.is_empty()) {
        out.push('\n');
        out.push_str(&fenced(s));
    }
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_line_selection_drops_next_line() {
        let t = "a\nb\nc\n";
        assert_eq!(selection_lines(t, 0..4), (1, 2));
        assert_eq!(selection_lines(t, 2..3), (2, 2));
        assert_eq!(selection_lines(t, 2..2), (2, 2));
    }

    #[test]
    fn fence_outgrows_body_backticks() {
        assert_eq!(fenced("x ```` y\n"), "`````markdown\nx ```` y\n`````");
        assert_eq!(fenced("plain"), "```markdown\nplain\n```");
    }

    #[test]
    fn reference_with_and_without_selection() {
        assert_eq!(reference("H", "W", "T", None), "H\nW\nT");
        assert_eq!(reference("H", "W", "T", Some("a")), "H\nW\nT\n\n```markdown\na\n```");
    }
}
