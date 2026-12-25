//! 지우기 범위(원본 `mdcDelete` — 편집 메뉴 「삭제」, 키는 편집기 Delete 그대로).
//! 고른 글이 있으면 그것, 없으면 캐럿 뒤 한 글자(자소가 아니라 글자 단위 — 조합된 한글은 한 글자). 끝이면 `None`.

/// 지울 바이트 범위.
pub fn delete_range(text: &str, sel: std::ops::Range<usize>) -> Option<std::ops::Range<usize>> {
    let end = sel.end.min(text.len());
    let start = sel.start.min(end);
    if start < end {
        return Some(start..end);
    }
    let c = text[start..].chars().next()?;
    Some(start..start + c.len_utf8())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_or_next_char() {
        assert_eq!(delete_range("abc", 1..2), Some(1..2));
        assert_eq!(delete_range("가나", 0..0), Some(0..3));
        assert_eq!(delete_range("ab", 2..2), None);
    }
}
