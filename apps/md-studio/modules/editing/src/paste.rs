//! 「코드에서 붙여넣기」: 클립보드 글을 울타리 코드 블록으로. 원본 `TMdDocTab.PasteAsCode`.

use crate::codelang::{FENCE_PLAIN, guess_code_language};

/// 넣을 글. 클립보드가 비었으면(끝의 빈 줄을 떼고) `None`.
///
/// - 끝의 빈 줄·공백만 뗀다(앞쪽 들여쓰기는 코드의 일부).
/// - 언어는 확실할 때만, 아니면 `text`.
/// - 앞뒤로 빈 줄을 둔다: 울타리가 앞 문단에 붙으면 그 문단의 일부로 읽힌다. 캐럿이 줄 한복판이면 줄바꿈을 하나 더.
/// - 줄 끝은 `\n` 하나로 맞춘다(CR 만 쓰는 클립보드도 한 줄로 뭉치지 않게).
/// - (원본에 없던 보강) 본문에 백틱 줄이 있으면 그보다 긴 울타리를 쓴다 — 붙인 코드가 블록을 일찍 닫지 않게.
pub fn code_block(clip: &str, caret_at_line_start: bool) -> Option<String> {
    let body = md_studio_document::normalize_to_lf(clip.trim_end_matches(['\r', '\n', '\t', ' ']));
    if body.is_empty() {
        return None;
    }
    let lang = match guess_code_language(&body) {
        "" => FENCE_PLAIN,
        l => l,
    };
    let longest = body.lines().map(|l| l.trim_start().chars().take_while(|&c| c == '`').count()).max().unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    let prefix = if caret_at_line_start { "\n" } else { "\n\n" };
    Some(format!("{prefix}{fence}{lang}\n{body}\n{fence}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fenced_with_guessed_language() {
        assert_eq!(code_block("SELECT 1 FROM t\r\n\r\n", true).as_deref(), Some("\n```sql\nSELECT 1 FROM t\n```\n"));
        assert_eq!(code_block("  x = 1", false).as_deref(), Some("\n\n```text\n  x = 1\n```\n"));
        assert_eq!(code_block(" \r\n", true), None);
        assert_eq!(code_block("a\r\n```\nb", true).as_deref(), Some("\n````text\na\n```\nb\n````\n"));
    }
}
