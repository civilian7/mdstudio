// lumiStudio: 새 파일 (2026-11-08) — 파싱한 mdast 를 앱이 그리기 전에 다시 쓰는 고리(MDStudio 미리보기 확장 문법, docs/80)
//!
//! markdown-rs 에는 확장 문법(형광펜 `==`·첨자 `~x~` `^x^`·밑줄 `++`·옵시디언 주석 `%%`·태그 등)이 없어 그것들은 `Node::Text`
//! 로 온다. 앱이 [`MarkdownExtensions::mdast_transform`] 으로 함수를 걸면 파싱 직후(어느 플러그인보다 먼저) 문서 나무 전체를
//! 받아 노드를 나누고 바꿀 수 있다. 바꾼 노드도 위치(`position`)를 지켜야 원문 자리 짝(선택·두 번 누르기)이 맞는다.
//! 파서 설정이라 다시 파싱 판정(`has_same_parser_configuration`)에 개수가 들어간다 — 함수 내용이 바뀌면 `parser_revision` 을 바꾼다.

use std::sync::Arc;

use markdown::mdast::Node;

use super::MarkdownExtensions;

/// mdast 다시 쓰기 함수: `(문서 나무, 파싱한 글)`. 위치는 그 글 기준 바이트다.
pub type MdastTransformFn = dyn Fn(&mut Node, &str) + Send + Sync;

impl MarkdownExtensions {
    /// 파싱 직후 mdast 를 다시 쓰는 함수를 건다(건 차례대로 부른다).
    pub fn mdast_transform<F>(mut self, transform: F) -> Self
    where
        F: Fn(&mut Node, &str) + Send + Sync + 'static,
    {
        self.mdast_transforms.push(Arc::new(transform));
        self
    }

    pub(crate) fn apply_mdast_transforms(&self, root: &mut Node, source: &str) {
        for transform in &self.mdast_transforms {
            transform(root, source);
        }
    }
}

#[cfg(test)]
mod tests {
    use markdown::mdast::{Node, Text};

    use crate::text::MarkdownExtensions;
    use crate::text::format::markdown::parse;
    use crate::text::node::NodeContext;

    fn text_of(source: &str, extensions: MarkdownExtensions) -> String {
        let mut cx = NodeContext { markdown_extensions: extensions.into(), ..Default::default() };
        parse(source, &mut cx).unwrap().text()
    }

    /// 단일 물결 `~x~` 는 취소선이 아니다(원본 markdown-it 은 아래첨자, GFM 은 `~~` 만 취소선) — 글자 그대로 와야 앱이 아래첨자로
    /// 바꿀 수 있다. 두 물결은 여전히 취소선이다.
    #[test]
    fn single_tilde_is_not_strikethrough() {
        let mut cx = NodeContext::default();
        let document = parse("H~2~O and ~~gone~~", &mut cx).unwrap();
        assert_eq!(document.text(), "H~2~O and gone\n");
    }

    /// 건 함수가 파싱 직후 나무를 받아 고친 결과가 그려진다.
    #[test]
    fn transform_rewrites_the_tree() {
        let extensions = MarkdownExtensions::default().mdast_transform(|root, source| {
            fn walk(node: &mut Node, source: &str) {
                if let Node::Text(Text { value, .. }) = node {
                    *value = value.replace("cat", "dog");
                }
                if let Some(children) = node.children_mut() {
                    for child in children {
                        walk(child, source);
                    }
                }
            }
            assert!(source.starts_with("a cat"));
            walk(root, source);
        });
        assert_eq!(text_of("a cat **cat**", extensions), "a dog dog\n");
    }

    /// 함수 개수는 파서 설정이다(같은 개수·같은 판이면 다시 파싱하지 않아도 된다).
    #[test]
    fn transform_count_is_parser_configuration() {
        let a = MarkdownExtensions::default();
        let b = MarkdownExtensions::default().mdast_transform(|_, _| {});
        assert!(!a.has_same_parser_configuration(&b));
        assert!(b.has_same_parser_configuration(&b.clone()));
    }
}
