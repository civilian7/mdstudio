//! 글 위치와 묶음 편집. 원본 `LumiMD.AiEdit`(MdAiPlanReplace·MdAiPlanEdits·MdCpToUtf16Col …)을 바이트 기준으로 다시 썼다.
//!
//! 위치 표기 셋:
//! - **바이트**(Rust 글, 편집기 `apply_edits`).
//! - **UTF-16 오프셋**(JS `String` — 스크립트 `node.position.offset`, `text.slice`).
//! - **줄·칸** [`LineCol`]: 줄 1부터, 칸 = **코드 포인트** 1부터(원본 도구 표기. 줄 끝 바로 뒤 = 길이+1).
//!
//! 여러 편집은 늘 **한 번에** 적용한다(편집기 되돌리기 한 걸음): 겹치면 거절, 문서 밖이면 거절.

use std::ops::Range;

/// 편집 거절 까닭.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditError {
    /// 찾을 글이 비었다.
    EmptyOld,
    /// 찾지 못했다.
    NotFound,
    /// 여러 곳에 있다(개수). 모두 바꾸려면 `all`.
    Ambiguous(usize),
    /// 범위가 문서 밖이거나 글자 한가운데다.
    BadRange,
    /// 두 편집이 겹친다.
    Overlap,
    /// 편집이 없다.
    NoEdits,
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::EmptyOld => write!(f, "old text is empty"),
            EditError::NotFound => write!(f, "old text not found"),
            EditError::Ambiguous(n) => write!(f, "old text found {n} times; pass all=true or give more context"),
            EditError::BadRange => write!(f, "range is outside the document"),
            EditError::Overlap => write!(f, "edits overlap"),
            EditError::NoEdits => write!(f, "no edits"),
        }
    }
}

/// 줄(1부터)·칸(코드 포인트 1부터).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineCol {
    pub line: usize,
    pub column: usize,
}

/// 바이트 → UTF-16 오프셋(글자 한가운데면 그 글자 앞).
pub fn byte_to_utf16(text: &str, byte: usize) -> usize {
    let mut b = byte.min(text.len());
    while !text.is_char_boundary(b) {
        b -= 1;
    }
    text[..b].encode_utf16().count()
}

/// UTF-16 오프셋 → 바이트. 서로게이트 한가운데·문서 밖이면 `None`.
pub fn utf16_to_byte(text: &str, u16_off: usize) -> Option<usize> {
    let mut n = 0usize;
    for (i, c) in text.char_indices() {
        if n == u16_off {
            return Some(i);
        }
        n += c.len_utf16();
        if n > u16_off {
            return None;
        }
    }
    (n == u16_off).then_some(text.len())
}

/// 바이트 → 줄·칸.
pub fn byte_to_linecol(text: &str, byte: usize) -> LineCol {
    let mut b = byte.min(text.len());
    while !text.is_char_boundary(b) {
        b -= 1;
    }
    let before = &text[..b];
    let line = before.matches('\n').count() + 1;
    let start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    LineCol { line, column: text[start..b].chars().count() + 1 }
}

/// 줄·칸 → 바이트. 줄이 문서 밖이거나 칸이 `1..=코드 포인트 수+1` 밖이면 `None`(원본 `MdCpRangeValid`: 변환 **전에** 거절).
pub fn linecol_to_byte(text: &str, at: LineCol) -> Option<usize> {
    if at.line == 0 || at.column == 0 {
        return None;
    }
    let mut start = 0usize;
    for _ in 1..at.line {
        start += text[start..].find('\n')? + 1;
    }
    let end = text[start..].find('\n').map(|i| start + i).unwrap_or(text.len());
    let line = &text[start..end];
    let n = line.chars().count();
    if at.column > n + 1 {
        return None;
    }
    Some(start + line.char_indices().nth(at.column - 1).map(|(i, _)| i).unwrap_or(line.len()))
}

/// 여러 편집을 한 번에 적용한 글. 범위는 지금 글의 바이트.
pub fn apply_edits(text: &str, edits: &[(Range<usize>, String)]) -> Result<String, EditError> {
    if edits.is_empty() {
        return Err(EditError::NoEdits);
    }
    let mut sorted: Vec<&(Range<usize>, String)> = edits.iter().collect();
    sorted.sort_by_key(|(r, _)| (r.start, r.end));
    for (r, _) in &sorted {
        if r.start > r.end || r.end > text.len() || !text.is_char_boundary(r.start) || !text.is_char_boundary(r.end) {
            return Err(EditError::BadRange);
        }
    }
    for w in sorted.windows(2) {
        // 같은 자리에 넣기 둘(빈 범위)도 차례가 모호하니 겹침으로 본다
        if w[1].0.start < w[0].0.end || (w[0].0 == w[1].0 && w[0].0.is_empty()) {
            return Err(EditError::Overlap);
        }
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (r, t) in sorted {
        out.push_str(&text[at..r.start]);
        out.push_str(t);
        at = r.end;
    }
    out.push_str(&text[at..]);
    Ok(out)
}

/// 두 글 사이의 가장 작은 편집 하나(같은 앞·뒤를 뺀 가운데). 같으면 `None`.
/// 스크립트가 바꾼 글을 편집기에 한 번(되돌리기 한 걸음)으로 넣을 때 쓴다.
pub fn minimal_edit(old: &str, new: &str) -> Option<(Range<usize>, String)> {
    if old == new {
        return None;
    }
    let mut p = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
    while !old.is_char_boundary(p) || !new.is_char_boundary(p) {
        p -= 1;
    }
    let max_s = old.len().min(new.len()) - p;
    let mut s = old.bytes().rev().zip(new.bytes().rev()).take(max_s).take_while(|(a, b)| a == b).count();
    while !old.is_char_boundary(old.len() - s) || !new.is_char_boundary(new.len() - s) {
        s -= 1;
    }
    Some((p..old.len() - s, new[p..new.len() - s].to_string()))
}

/// `old` 를 `new` 로 바꾸는 편집들(원본 `MdAiPlanReplace`). 대소문자 구분·글자 그대로, 줄 끝은 LF 로 맞춰 견준다.
/// `all` 이 거짓이면 정확히 한 곳일 때만.
pub fn plan_replace(text: &str, old: &str, new: &str, all: bool) -> Result<Vec<(Range<usize>, String)>, EditError> {
    let old = old.replace("\r\n", "\n");
    if old.is_empty() {
        return Err(EditError::EmptyOld);
    }
    let hits: Vec<usize> = text.match_indices(old.as_str()).map(|(i, _)| i).collect();
    match hits.len() {
        0 => Err(EditError::NotFound),
        n if n > 1 && !all => Err(EditError::Ambiguous(n)),
        _ => Ok(hits.into_iter().map(|i| (i..i + old.len(), new.replace("\r\n", "\n"))).collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_round_trip_with_surrogates() {
        let t = "a한😀b";
        assert_eq!(byte_to_utf16(t, 0), 0);
        assert_eq!(byte_to_utf16(t, 1), 1);
        assert_eq!(byte_to_utf16(t, 4), 2);
        assert_eq!(byte_to_utf16(t, 8), 4, "😀 는 UTF-16 둘");
        assert_eq!(byte_to_utf16(t, 9), 5);
        assert_eq!(utf16_to_byte(t, 2), Some(4));
        assert_eq!(utf16_to_byte(t, 3), None, "서로게이트 한가운데");
        assert_eq!(utf16_to_byte(t, 5), Some(9));
        assert_eq!(utf16_to_byte(t, 6), None);
        assert_eq!(byte_to_utf16(t, 2), 1, "글자 한가운데 바이트는 그 글자 앞");
    }

    #[test]
    fn linecol_uses_code_points_and_rejects_outside() {
        let t = "가나\n😀x\n";
        assert_eq!(byte_to_linecol(t, 0), LineCol { line: 1, column: 1 });
        assert_eq!(byte_to_linecol(t, 6), LineCol { line: 1, column: 3 });
        assert_eq!(byte_to_linecol(t, 11), LineCol { line: 2, column: 2 });
        assert_eq!(linecol_to_byte(t, LineCol { line: 2, column: 2 }), Some(11));
        assert_eq!(linecol_to_byte(t, LineCol { line: 2, column: 3 }), Some(12), "줄 끝 바로 뒤");
        assert_eq!(linecol_to_byte(t, LineCol { line: 2, column: 4 }), None);
        assert_eq!(linecol_to_byte(t, LineCol { line: 3, column: 1 }), Some(t.len()));
        assert_eq!(linecol_to_byte(t, LineCol { line: 4, column: 1 }), None);
        assert_eq!(linecol_to_byte(t, LineCol { line: 0, column: 1 }), None);
    }

    #[test]
    fn edits_apply_together_and_reject_overlap() {
        let t = "abc def ghi";
        assert_eq!(apply_edits(t, &[(8..11, "GHI".into()), (0..3, "ABC".into())]).unwrap(), "ABC def GHI");
        assert_eq!(apply_edits(t, &[(0..5, "x".into()), (4..6, "y".into())]), Err(EditError::Overlap));
        assert_eq!(apply_edits(t, &[(3..3, "x".into()), (3..3, "y".into())]), Err(EditError::Overlap));
        assert_eq!(apply_edits(t, &[(0..99, "x".into())]), Err(EditError::BadRange));
        assert_eq!(apply_edits("한", &[(1..3, "x".into())]), Err(EditError::BadRange));
        assert_eq!(apply_edits(t, &[]), Err(EditError::NoEdits));
    }

    #[test]
    fn minimal_edit_keeps_common_ends_on_char_boundaries() {
        assert_eq!(minimal_edit("abc", "abc"), None);
        assert_eq!(minimal_edit("hello world", "hello there world"), Some((6..6, "there ".into())));
        // 한글: 앞 바이트가 같은 다른 글자(가 EA B0 80, 각 EA B0 81)
        let (r, t) = minimal_edit("가나", "각나").unwrap();
        assert_eq!((r, t.as_str()), (0..3, "각"));
        let old = "x가y";
        let new = "x각y";
        let (r, t) = minimal_edit(old, new).unwrap();
        assert_eq!(apply_edits(old, &[(r, t)]).unwrap(), new);
        let (r, t) = minimal_edit("aaa", "aa").unwrap();
        assert_eq!(apply_edits("aaa", &[(r, t)]).unwrap(), "aa");
    }

    #[test]
    fn replace_plan_needs_unique_unless_all() {
        let t = "용어 A, 용어 B";
        assert_eq!(plan_replace(t, "", "x", false), Err(EditError::EmptyOld));
        assert_eq!(plan_replace(t, "없음", "x", false), Err(EditError::NotFound));
        assert_eq!(plan_replace(t, "용어", "낱말", false), Err(EditError::Ambiguous(2)));
        let e = plan_replace(t, "용어", "낱말", true).unwrap();
        assert_eq!(apply_edits(t, &e).unwrap(), "낱말 A, 낱말 B");
        let e = plan_replace(t, "용어 B", "끝", false).unwrap();
        assert_eq!(apply_edits(t, &e).unwrap(), "용어 A, 끝");
        assert_eq!(plan_replace("a\nb", "a\r\nb", "c", false).unwrap().len(), 1, "CRLF 로 줘도 LF 로 견준다");
    }
}
