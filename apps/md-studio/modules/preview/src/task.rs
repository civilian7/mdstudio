//! 할 일 상자 토글: 목록 항목의 원문 시작 자리 → `[ ]` ↔ `[x]` 를 바꾸는 편집 하나.
//!
//! 원본 웹 미리보기는 상자를 누르면 그 항목의 원문 줄을 고쳤다(웹 페이지 → 셸 메시지).
//! 여기서는 미리보기(포크 TextView)가 항목의 원문 시작 바이트를 넘겨 준다.

use std::ops::Range;

/// `item_start` 에서 시작하는 목록 항목의 상자를 뒤집는 편집 `(범위, 새 글)`. 상자가 없으면 `None`.
/// `checked` 는 미리보기가 본 지금 상태다 — 원문이 그새 바뀌어 다르면 `None`(엉뚱한 토글을 하지 않는다).
pub fn toggle_edit(text: &str, item_start: usize, checked: bool) -> Option<(Range<usize>, &'static str)> {
    let rest = text.get(item_start..)?;
    let line = rest.split('\n').next().unwrap_or(rest);
    let b = line.as_bytes();
    let mut i = 0;
    while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
        i += 1;
    }
    // 표지: - * + 또는 숫자 + . )
    match b.get(i)? {
        b'-' | b'*' | b'+' => i += 1,
        c if c.is_ascii_digit() => {
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if !matches!(b.get(i)?, b'.' | b')') {
                return None;
            }
            i += 1;
        }
        _ => return None,
    }
    let spaces = i;
    while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
        i += 1;
    }
    if i == spaces || b.get(i)? != &b'[' || b.get(i + 2)? != &b']' {
        return None;
    }
    let now = match b[i + 1] {
        b' ' => false,
        b'x' | b'X' => true,
        _ => return None,
    };
    if now != checked {
        return None;
    }
    let at = item_start + i + 1;
    Some((at..at + 1, if checked { " " } else { "x" }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(text: &str, start: usize, checked: bool) -> Option<String> {
        let (r, s) = toggle_edit(text, start, checked)?;
        let mut t = text.to_string();
        t.replace_range(r, s);
        Some(t)
    }

    #[test]
    fn toggles_both_ways() {
        assert_eq!(apply("- [ ] 할 일\n", 0, false).unwrap(), "- [x] 할 일\n");
        assert_eq!(apply("* [X] done", 0, true).unwrap(), "* [ ] done");
        let t = "1. 첫째\n2) [ ] 둘째\n";
        let start = t.find("2)").unwrap();
        assert_eq!(apply(t, start, false).unwrap(), "1. 첫째\n2) [x] 둘째\n");
    }

    #[test]
    fn nested_items_use_their_own_start() {
        let t = "- [x] 위\n  - [ ] 아래\n";
        let start = t.find("- [ ] 아래").unwrap();
        assert_eq!(apply(t, start, false).unwrap(), "- [x] 위\n  - [x] 아래\n");
    }

    #[test]
    fn refuses_stale_or_non_task() {
        assert!(toggle_edit("- [x] a", 0, false).is_none(), "미리보기와 원문 상태가 다르면 하지 않는다");
        assert!(toggle_edit("- 그냥 항목", 0, false).is_none());
        assert!(toggle_edit("-[ ] 빈칸 없음", 0, false).is_none());
        assert!(toggle_edit("- [?] 모름", 0, false).is_none());
        assert!(toggle_edit("abc", 99, false).is_none());
    }
}
