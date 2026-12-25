//! 소스 편집기 사용자 색 자리(9차 G, 원본 `LumiMD.SourceConfig` `MdApplySourceSyntaxColors`·`MdApplySourceHeadings`).
//!
//! 원본은 제목 수준마다 색 여섯(`HeadingColor[1..6]`, 줄 전체 `HighlightLine`)과 구문 일곱(`MD_SYNTAX`: 코드 블록·인라인 코드 바탕,
//! 링크·인용·취소선·굵게·기울임 글자색)을 사용자 색으로 칠했다. 여기는 그 **자리**만 찾는다 — 미리보기와 같은 파서·옵션이라 코드 블록 안
//! `#`·`**` 는 잡지 않는다. 색은 앱(`src/source_colors.rs`)이 설정에서 골라 편집기 꾸밈으로 얹는다(테마 토큰 위에 덮어쓰기).

use std::ops::Range;

use markdown::mdast::Node;

/// 색을 입히는 구성(원본 `TMdSyntaxKind` + 제목 수준).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColorTarget {
    /// 제목(수준 1~6) — 줄 전체.
    Heading(u8),
    /// 울타리·들여 쓴 코드 블록(바탕).
    CodeBlock,
    /// 인라인 코드(바탕).
    InlineCode,
    /// 링크 글과 주소(원본은 `Value`·`WebLink` 두 요소를 한 설정으로).
    Link,
    /// 인용 블록.
    Quote,
    Strike,
    Bold,
    Italic,
}

/// 문서의 색 자리(원문 바이트 범위). 바깥 구성이 먼저, 안쪽이 뒤 — 뒤가 이긴다(인용 안 링크는 링크 색).
pub fn color_spans(text: &str) -> Vec<(Range<usize>, ColorTarget)> {
    let Some(root) = crate::safe::parse(text) else { return Vec::new() };
    let mut out = Vec::new();
    walk(&root, text, &mut out);
    out
}

fn walk(n: &Node, text: &str, out: &mut Vec<(Range<usize>, ColorTarget)>) {
    let target = match n {
        Node::Heading(h) => Some(ColorTarget::Heading(h.depth.clamp(1, 6))),
        Node::Code(_) => Some(ColorTarget::CodeBlock),
        Node::InlineCode(_) => Some(ColorTarget::InlineCode),
        Node::Link(_) | Node::LinkReference(_) => Some(ColorTarget::Link),
        Node::Blockquote(_) => Some(ColorTarget::Quote),
        Node::Delete(_) => Some(ColorTarget::Strike),
        Node::Strong(_) => Some(ColorTarget::Bold),
        Node::Emphasis(_) => Some(ColorTarget::Italic),
        _ => None,
    };
    if let (Some(t), Some(p)) = (target, n.position()) {
        let r = p.start.offset.min(text.len())..p.end.offset.min(text.len());
        if !r.is_empty() {
            out.push((r, t));
        }
    }
    // 코드 안에는 다른 구성이 없다
    if matches!(n, Node::Code(_) | Node::InlineCode(_)) {
        return;
    }
    if let Some(ch) = n.children() {
        for c in ch {
            walk(c, text, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_headings_by_level_and_inline_kinds() {
        let src = "# 하나\n\n### 셋 **굵게**\n\n> 인용 [링크](https://a.b)\n\n*기울임* ~~취소~~ `코드`\n\n```\n# 코드 안\n```\n";
        let got: Vec<(&str, ColorTarget)> = color_spans(src).into_iter().map(|(r, t)| (&src[r], t)).collect();
        assert_eq!(
            got,
            vec![
                ("# 하나", ColorTarget::Heading(1)),
                ("### 셋 **굵게**", ColorTarget::Heading(3)),
                ("**굵게**", ColorTarget::Bold),
                ("> 인용 [링크](https://a.b)", ColorTarget::Quote),
                ("[링크](https://a.b)", ColorTarget::Link),
                ("*기울임*", ColorTarget::Italic),
                ("~~취소~~", ColorTarget::Strike),
                ("`코드`", ColorTarget::InlineCode),
                ("```\n# 코드 안\n```", ColorTarget::CodeBlock),
            ]
        );
    }
}
