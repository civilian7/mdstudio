//! lumiStudio: HTML 블록 안 `<sub>`/`<sup>` 를 인라인 플러그인에 넘긴다(2026-11-19, MDStudio 미리보기 docs/98 #27).
//!
//! 원본 `html.rs` 는 두 태그를 모르는 인라인 태그로 보고 글자만 이어 붙여 `H2O`·`9m2` 처럼 보통 글자로 나왔다. 기준선을 옮겨
//! 그리는 꾸밈은 글 꾸밈(`TextMark`)에 없으므로, 태그 이름(`sub`·`sup`)을 이름으로 단 `MdxJsxTextElement`(자식 = 글 하나)를
//! 만들어 마크다운 인라인과 같은 플러그인 경로(`MarkdownExtensions::parse_inline`)에 묻는다. 맡는 플러그인이 없거나 글이 비면
//! `None` — 호출하는 쪽이 예전처럼 글자로 잇는다. 원문 위치는 없다(HTML 블록 안 글은 원래 원문 자리 짝이 없다).

use std::rc::Rc;

use markdown::mdast::{self, MdxJsxTextElement, Node as MdNode};
use markup5ever_rcdom::{Node, NodeData};

use crate::text::markdown_ext::{MarkdownExtensions, MarkdownParseContext};
use crate::text::node::InlineNode;

/// `node`(이름 `tag` 인 `sub`/`sup` 요소)를 플러그인이 그리는 인라인 노드로. 안쪽 태그는 글만 모은다(공백은 한 칸으로).
pub(super) fn script_node(
    node: &Rc<Node>,
    tag: &str,
    extensions: &MarkdownExtensions,
) -> Option<InlineNode> {
    let mut text = String::new();
    collect_text(node, &mut text);
    let text = collapse_spaces(&text);
    if text.trim().is_empty() {
        return None;
    }
    let element = MdNode::MdxJsxTextElement(MdxJsxTextElement {
        children: vec![MdNode::Text(mdast::Text {
            value: text,
            position: None,
        })],
        position: None,
        name: Some(tag.to_string()),
        attributes: Vec::new(),
    });
    let custom = extensions.parse_inline(&element, &MarkdownParseContext::new("", 0))?;
    Some(InlineNode::custom(custom))
}

fn collect_text(node: &Rc<Node>, out: &mut String) {
    for child in node.children.borrow().iter() {
        match &child.data {
            NodeData::Text { contents } => out.push_str(&contents.borrow()),
            NodeData::Element { .. } => collect_text(child, out),
            _ => {}
        }
    }
}

/// HTML 처럼 공백 묶음(줄바꿈 포함)을 한 칸으로.
fn collapse_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if c.is_whitespace() && c != '\u{a0}' {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::text::format::html::parse;
    use crate::text::markdown_ext::{MarkdownNode, TestInlinePlugin};
    use crate::text::node::{BlockNode, NodeContext, Paragraph};
    use crate::text::MarkdownExtensions;
    use markdown::mdast::Node;

    fn script_plugin() -> MarkdownExtensions {
        MarkdownExtensions::default().plugin(TestInlinePlugin::new("script").parse_with(|node, _| {
            let Node::MdxJsxTextElement(e) = node else {
                return None;
            };
            let name = e.name.as_deref()?;
            if name != "sub" && name != "sup" {
                return None;
            }
            let Some(Node::Text(t)) = e.children.first() else {
                return None;
            };
            Some(MarkdownNode::new("script", name.to_string()).text(t.value.clone()))
        }))
    }

    fn paragraphs(block: &BlockNode, out: &mut Vec<Paragraph>) {
        match block {
            BlockNode::Paragraph(p) => out.push(p.clone()),
            BlockNode::Root { children, .. } => children.iter().for_each(|c| paragraphs(c, out)),
            BlockNode::Table(table) => table
                .children
                .iter()
                .flat_map(|row| row.children.iter())
                .for_each(|cell| out.push(cell.children.clone())),
            _ => {}
        }
    }

    /// (custom 이름 데이터 또는 "text", 글) 차례.
    fn runs(source: &str, extensions: MarkdownExtensions) -> Vec<(String, String)> {
        let mut cx = NodeContext {
            markdown_extensions: extensions.into(),
            ..Default::default()
        };
        let doc = parse(source, &mut cx).unwrap();
        let mut ps = vec![];
        doc.blocks.iter().for_each(|b| paragraphs(b, &mut ps));
        ps.iter()
            .flat_map(|p| p.children.iter())
            .map(|n| match &n.custom {
                Some(c) => (c.data::<String>().cloned().unwrap_or_default(), c.as_text().to_string()),
                None => ("text".to_string(), n.text.to_string()),
            })
            .collect()
    }

    #[test]
    fn sub_and_sup_in_html_go_to_the_inline_plugin() {
        let got = runs("<p>H<sub>2</sub>O 9m<SUP class=\"x\">2</SUP></p>", script_plugin());
        assert!(got.contains(&("sub".to_string(), "2".to_string())), "{got:?}");
        assert!(got.contains(&("sup".to_string(), "2".to_string())), "{got:?}");
        assert!(got.iter().any(|(k, t)| k == "text" && t.contains('H')), "{got:?}");
    }

    #[test]
    fn sub_and_sup_in_html_table_cells_and_inside_bold() {
        let got = runs(
            "<table><tr><td>x<sup>2</sup></td><td><b>CO<sub>2</sub></b></td></tr></table>",
            script_plugin(),
        );
        let customs: Vec<_> = got.iter().filter(|(k, _)| k != "text").cloned().collect();
        assert_eq!(
            customs,
            vec![("sup".to_string(), "2".to_string()), ("sub".to_string(), "2".to_string())],
            "{got:?}"
        );
    }

    #[test]
    fn nested_and_unclaimed_scripts_fall_back_to_text() {
        // 중첩: 바깥 하나로, 글은 안쪽까지 모은다
        let got = runs("<p>a<sup>b<sub>c</sub></sup></p>", script_plugin());
        assert!(got.contains(&("sup".to_string(), "bc".to_string())), "{got:?}");
        // 플러그인이 없으면 예전처럼 글자
        let got = runs("<p>H<sub>2</sub>O</p>", MarkdownExtensions::default());
        let text: String = got.iter().map(|(_, t)| t.as_str()).collect();
        assert_eq!(text, "H2O");
        assert!(got.iter().all(|(k, _)| k == "text"));
        // 빈 첨자는 넘기지 않는다
        let got = runs("<p>a<sup> </sup>b</p>", script_plugin());
        assert!(got.iter().all(|(k, _)| k == "text"), "{got:?}");
    }
}
