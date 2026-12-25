//! 떠 있는 문맥 툴바가 무엇을 띄울지(원본 `LumiMD.ContextBars`의 판정 부분).
//!
//! 원본 규칙:
//! - 셋(선택 서식·표 도구·수식)은 따로다. 캐럿은 표 안이거나 수식 안이거나 둘 중 하나라 자리를 다투지 않는다.
//! - 표 안에서 글을 고르면 표가 먼저다(표 도구는 표 머리 위, 선택 서식은 고른 글 위 — MDStudio 는 하나만 띄운다).
//! - 선택 서식은 **고른 글에 곧바로 거는** 다섯(굵게·기울임·취소선·코드·링크)뿐, 여러 줄 선택에는 띄우지 않는다
//!   (원본은 띄웠지만 서식이 줄마다 깨지기 쉬워 MDStudio 에서 뺐다).
//! - 그림·링크 위 캐럿(선택 없음)이면 그 개체 단추(MDStudio 에서 더함 — 원본 개체 편집 Ctrl+Enter 와 같은 대상).

use std::ops::Range;

use md_studio_insert::{links, math, table};

/// 띄울 툴바.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bar {
    /// 표: 표 블록 범위(머리 줄 위에 띄운다).
    Table(Range<usize>),
    /// 수식 범위.
    Math(Range<usize>),
    /// 그림(`![…](…)`).
    Image(Range<usize>),
    /// 링크(`[…](…)`).
    Link(Range<usize>),
    /// 고른 글(한 줄 안).
    Selection(Range<usize>),
}

impl Bar {
    pub fn range(&self) -> Range<usize> {
        match self {
            Bar::Table(r) | Bar::Math(r) | Bar::Image(r) | Bar::Link(r) | Bar::Selection(r) => r.clone(),
        }
    }

    /// 범위를 `by` 만큼 뒤로 옮긴다(글의 한 구간만 보고 판정한 결과를 문서 자리로).
    pub fn shifted(self, by: usize) -> Bar {
        let s = |r: Range<usize>| r.start + by..r.end + by;
        match self {
            Bar::Table(r) => Bar::Table(s(r)),
            Bar::Math(r) => Bar::Math(s(r)),
            Bar::Image(r) => Bar::Image(s(r)),
            Bar::Link(r) => Bar::Link(s(r)),
            Bar::Selection(r) => Bar::Selection(s(r)),
        }
    }
}

/// 지금 캐럿·선택에 맞는 툴바(없으면 `None`).
pub fn bar_at(text: &str, selection: Range<usize>) -> Option<Bar> {
    let caret = selection.end.min(text.len());
    if !text.is_char_boundary(caret) {
        return None;
    }
    if let Some(t) = table::table_at(text, caret) {
        return Some(Bar::Table(t.range));
    }
    if let Some(m) = math::math_at(text, caret) {
        return Some(Bar::Math(m.range));
    }
    if selection.start < selection.end {
        let s = selection.start.min(text.len());
        let picked = text.get(s..caret)?;
        // 여러 줄 블록 선택에도 띄운다(2026-11-07: 원본은 한 줄만이었으나 블록에서도 서식 단추가 필요)
        if picked.trim().is_empty() {
            return None;
        }
        return Some(Bar::Selection(s..caret));
    }
    let l = links::inline_at(text, caret)?;
    Some(if l.image { Bar::Image(l.range) } else { Bar::Link(l.range) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_by_priority() {
        let t = "글 **굵게** 끝\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n$x^2$ 와 ![그림](a.png) [링크](b.md)\n둘째 줄";
        assert!(matches!(bar_at(t, 0..3), Some(Bar::Selection(_))));
        let cell = t.find("| 1").unwrap() + 2;
        assert!(matches!(bar_at(t, cell..cell), Some(Bar::Table(_))));
        assert!(matches!(bar_at(t, cell - 1..cell), Some(Bar::Table(_))));
        let m = t.find("x^2").unwrap();
        assert!(matches!(bar_at(t, m..m), Some(Bar::Math(_))));
        let i = t.find("그림").unwrap();
        assert!(matches!(bar_at(t, i..i), Some(Bar::Image(_))));
        let l = t.find("링크").unwrap();
        assert!(matches!(bar_at(t, l..l), Some(Bar::Link(_))));
        // 여러 줄 선택도 띄움, 빈칸만 선택·그냥 캐럿은 안 띄움
        let nl = t.find("둘째").unwrap();
        assert!(matches!(bar_at(t, 0..nl), Some(Bar::Selection(_))));
        assert_eq!(bar_at(t, 1..2), None);
        assert_eq!(bar_at(t, 0..0), None);
    }
}
