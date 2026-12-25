//! 고른 글을 새 문서로 떼어 내기(원본 `LumiMD.NoteCompose`): 이름 뽑기·위키링크.
//!
//! 원본 규칙: 이름은 **첫 ATX 제목 줄**(코드 울타리 안의 `#` 줄은 제목이 아니다, `#태그`·`C#` 은 제목·닫는 표시가 아니다),
//! 없으면 첫 글 줄의 앞 40글자(인용 `>`·목록 `- `·`1. ` 표시를 떼고). 그 다음 [`crate::names::safe_file_stem`] 으로 거른다.

use crate::names::safe_file_stem;

/// 첫 줄 이름으로 가져올 글자 수.
pub const TITLE_MAX: usize = 40;

/// ATX 제목 줄이면 제목 글자.
fn heading_text(line: &str) -> Option<String> {
    let indent = line.chars().take_while(|c| *c == ' ').count();
    if indent > 3 {
        return None;
    }
    let rest = &line[indent..];
    let level = rest.chars().take_while(|c| *c == '#').count();
    if level == 0 || level > 6 {
        return None;
    }
    let rest = &rest[level..];
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    let rest = rest.trim();
    let close = rest.trim_end_matches('#');
    if close.is_empty() {
        return Some(String::new());
    }
    // 닫는 `#` 은 앞에 빈칸이 있어야 닫는 표시다(「C#」은 글자다)
    if close.len() < rest.len() && close.ends_with([' ', '\t']) {
        return Some(close.trim().to_string());
    }
    Some(rest.to_string())
}

fn is_fence(line: &str) -> bool {
    let t = line.trim_start();
    line.len() - t.len() <= 3 && (t.starts_with("```") || t.starts_with("~~~"))
}

/// 인용·목록 표시를 떼어 낸다.
fn strip_markers(line: &str) -> String {
    let mut s = line.trim().to_string();
    loop {
        if let Some(r) = s.strip_prefix('>') {
            s = r.trim_start().to_string();
            continue;
        }
        if s.len() >= 2 && s.starts_with(['-', '*', '+']) && s.as_bytes()[1] == b' ' {
            s = s[2..].trim_start().to_string();
            continue;
        }
        let digits = s.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && digits + 1 < s.len() && matches!(s.as_bytes()[digits], b'.' | b')') && s.as_bytes()[digits + 1] == b' ' {
            s = s[digits + 2..].trim_start().to_string();
            continue;
        }
        return s;
    }
}

/// 고른 글에서 새 문서 이름(확장자 앞)을 뽑는다. 뽑을 것이 없으면 빈 글.
pub fn extract_title(selected: &str) -> String {
    let mut in_fence = false;
    let mut first = String::new();
    for line in selected.split(['\n']).map(|l| l.trim_end_matches('\r')) {
        if is_fence(line) {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if let Some(h) = heading_text(line) {
            let stem = safe_file_stem(&h);
            if !stem.is_empty() {
                return stem;
            }
            continue;
        }
        if first.is_empty() && !line.trim().is_empty() {
            first = strip_markers(line);
        }
    }
    let first: String = first.chars().take(TITLE_MAX).collect();
    safe_file_stem(&first)
}

/// 그 이름의 문서로 가는 위키링크.
pub fn wiki_link(stem: &str) -> String {
    format!("[[{stem}]]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading_wins_and_fenced_hash_is_not_a_heading() {
        let text = "```\n# 코드 안\n```\n앞 글\n## 회의 결과 ##\n";
        assert_eq!(extract_title(text), "회의 결과");
        assert_eq!(extract_title("#태그 줄\n본문"), "태그 줄");
        assert_eq!(extract_title("# C#\n"), "C");
    }

    #[test]
    fn falls_back_to_first_line_without_markers() {
        assert_eq!(extract_title("\n> - 1. 첫 할 일: 정리\n둘째"), "첫 할 일 정리");
        let long = "가".repeat(60);
        assert_eq!(extract_title(&long).chars().count(), TITLE_MAX);
        assert_eq!(extract_title("   \n\n"), "");
        assert_eq!(wiki_link("메모"), "[[메모]]");
    }
}
