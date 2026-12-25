// lumiStudio: 새 파일 (2026-11-03) — 위키링크 `[[문서#제목|별칭]]` 를 링크 표시로(MDStudio 미리보기 묶음 N)
//!
//! CommonMark 에는 위키링크가 없어 `[[…]]` 는 그냥 글(`Node::Text`)로 온다. 앱이
//! [`MarkdownExtensions::wiki_links`] 를 켜면 글 노드 안의 `[[…]]` 범위에 링크 표시(`LinkMark`)만 단다.
//! **글자는 바꾸지 않는다** — 원문 자리 짝(선택·두 번 누르기·할 일 상자)이 그대로이고, 줄 배치도 글과 같다
//! (인라인 개체로 바꾸면 줄바꿈 안 되는 한 덩이가 된다). 링크 주소는 `lumi-wiki:<대상>`(별칭 앞까지)이고,
//! 누르면 보통 링크처럼 `on_link_click` 이 받는다. 해석·열기는 앱 몫이다.

use std::ops::Range;

use super::MarkdownExtensions;
use super::node::{LinkMark, TextMark};

/// 위키링크 링크 주소 앞머리.
pub const WIKI_SCHEME: &str = "lumi-wiki:";

impl MarkdownExtensions {
    /// 글 노드 안 `[[…]]` 에 링크 표시를 단다(파서 설정이라 다시 파싱 판정에 들어간다).
    pub fn wiki_links(mut self) -> Self {
        self.wiki_links = true;
        self
    }
}

/// 글 안 위키링크 범위와 대상(별칭·앞뒤 공백 뗀 것). 빈 대상·줄을 넘는 것·`]]` 없는 것은 뺀다.
pub fn wiki_spans(text: &str) -> Vec<(Range<usize>, String)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(rel) = text[from..].find("[[") {
        let start = from + rel;
        let body_start = start + 2;
        let Some(close) = text[body_start..].find("]]") else { break };
        let body = &text[body_start..body_start + close];
        let end = body_start + close + 2;
        if body.contains('\n') || body.contains("[[") {
            from = body_start;
            continue;
        }
        let target = body.split('|').next().unwrap_or("").trim();
        if !target.is_empty() {
            out.push((start..end, target.to_string()));
        }
        from = end;
    }
    out
}

/// 글 노드 하나의 링크 표시.
pub(crate) fn wiki_marks(text: &str) -> Vec<(Range<usize>, TextMark)> {
    wiki_spans(text)
        .into_iter()
        .map(|(range, target)| {
            let link = LinkMark { url: format!("{WIKI_SCHEME}{target}").into(), ..Default::default() };
            (range, TextMark { link: Some(link), ..Default::default() })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans() {
        let t = "가 [[회의록#안건|별칭]] 나 [[ 빈 ]] [[]] [[a\nb]] [[끝";
        let s = wiki_spans(t);
        assert_eq!(s.len(), 2);
        assert_eq!(&t[s[0].0.clone()], "[[회의록#안건|별칭]]");
        assert_eq!(s[0].1, "회의록#안건");
        assert_eq!(s[1].1, "빈");
        assert!(wiki_marks("그냥 글").is_empty());
    }
}
