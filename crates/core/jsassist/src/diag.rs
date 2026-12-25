//! 구문 진단(docs/27 9.4): 실제 엔진(QuickJS) 컴파일 결과가 정답이고, tree-sitter 오류 노드(ERROR·MISSING)로 위치를
//! 보강하고 더 많은 오류를 보인다.
//!
//! - 엔진이 받은 글(컴파일 성공)에는 구문 오류를 내지 않는다(tree-sitter 문법이 엔진보다 늦거나 다르면 거짓 오류가 된다).
//! - 엔진 오류는 그 문구 그대로 낸다. 같은 줄에 tree-sitter 오류가 있으면 그 범위를 쓴다(엔진 열은 토큰 하나를 가리킨다).
//! - 엔진은 첫 오류에서 멈추므로 그 **뒤**에 있는 tree-sitter 오류만 더한다(앞의 것은 엔진이 문제없이 읽은 자리다).

use std::ops::Range;

use tree_sitter::Node;

use crate::lint::{Diagnostic, Severity, codes};
use crate::syntax::{self, node_text};

/// 엔진 첫 오류(줄·열은 1부터).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineError {
    pub message: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

/// tree-sitter 오류 노드들(위치 순). ERROR 는 그 안 첫 토큰, MISSING 은 그 자리 한 글자.
pub fn tree_errors(text: &str) -> Vec<Diagnostic> {
    let Some(tree) = syntax::parse(text) else { return Vec::new() };
    let mut out = Vec::new();
    collect(tree.root_node(), text, &mut out, 0);
    out.sort_by_key(|d| d.range.start);
    out.dedup_by_key(|d| d.range.start);
    out
}

fn first_leaf(node: Node) -> Node {
    let mut n = node;
    while let Some(c) = n.child(0) {
        n = c;
    }
    n
}

fn one_char(text: &str, at: usize) -> Range<usize> {
    let at = at.min(text.len());
    match text[at..].chars().next() {
        Some(c) if c != '\n' && c != '\r' => at..at + c.len_utf8(),
        _ => {
            // 줄 끝·글 끝: 앞 글자
            let prev = text[..at].trim_end_matches(['\n', '\r']).chars().next_back().map_or(0, char::len_utf8);
            let end = text[..at].trim_end_matches(['\n', '\r']).len();
            end - prev..end
        }
    }
}

fn collect(node: Node, text: &str, out: &mut Vec<Diagnostic>, depth: usize) {
    if depth > 1500 || out.len() >= 100 {
        return;
    }
    if node.is_missing() {
        let what = node.kind().to_string();
        let shown = if what.chars().all(|c| c.is_alphanumeric() || c == '_') && what.len() > 1 { what.replace('_', " ") } else { what };
        out.push(
            Diagnostic::new(one_char(text, node.start_byte()), Severity::Error, codes::SYNTAX, format!("'{shown}'이(가) 빠졌습니다"))
                .variant("syntax.missing")
                .arg("token", shown),
        );
        return;
    }
    if node.is_error() {
        let leaf = first_leaf(node);
        let range = if leaf.byte_range().is_empty() { one_char(text, leaf.start_byte()) } else { leaf.byte_range() };
        let token: String = node_text(leaf, text).chars().take(20).collect();
        out.push(
            Diagnostic::new(range, Severity::Error, codes::SYNTAX, format!("구문 오류: 여기에 '{token}'이(가) 올 수 없습니다"))
                .variant("syntax.unexpected")
                .arg("token", token),
        );
        return;
    }
    if !node.has_error() {
        return;
    }
    let mut c = node.walk();
    let children: Vec<Node> = node.children(&mut c).collect();
    for ch in children {
        collect(ch, text, out, depth + 1);
    }
}

/// 줄(0부터)·열(0부터, 글자)을 바이트 자리로.
fn offset_of(text: &str, line: usize, col: usize) -> usize {
    let start = text.split_inclusive('\n').take(line).map(str::len).sum::<usize>().min(text.len());
    let line_text = text[start..].split('\n').next().unwrap_or_default();
    start + line_text.char_indices().nth(col).map_or(line_text.len(), |(i, _)| i)
}

fn line_of(text: &str, at: usize) -> usize {
    text[..at.min(text.len())].matches('\n').count()
}

/// 구문 진단: 엔진 오류(없으면 빈 목록) + 그 뒤 tree-sitter 오류.
pub fn syntax_diagnostics(text: &str, engine: Option<&EngineError>) -> Vec<Diagnostic> {
    let Some(e) = engine else { return Vec::new() };
    let line = e.line.unwrap_or(1).saturating_sub(1) as usize;
    let col = e.column.unwrap_or(1).saturating_sub(1) as usize;
    let at = offset_of(text, line, col);
    let tree = tree_errors(text);
    // 같은 줄 tree-sitter 오류(엔진 자리에 가장 가까운 것)
    let same = tree.iter().enumerate().filter(|(_, d)| line_of(text, d.range.start) == line).min_by_key(|(_, d)| d.range.start.abs_diff(at)).map(|(i, _)| i);
    let range = match same {
        Some(i) => tree[i].range.clone(),
        None => syntax::word_at(text, at).filter(|r| r.start <= at).unwrap_or_else(|| one_char(text, at)),
    };
    let mut out = vec![Diagnostic::new(range.clone(), Severity::Error, codes::SYNTAX, e.message.clone()).variant("syntax.engine")];
    out.extend(tree.into_iter().enumerate().filter(|(i, d)| Some(*i) != same && d.range.start >= range.end).map(|(_, d)| d));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eng(line: u32, column: u32) -> EngineError {
        EngineError { message: "SyntaxError: unexpected token".into(), line: Some(line), column: Some(column) }
    }

    #[test]
    fn engine_ok_means_no_syntax_errors() {
        assert!(syntax_diagnostics("const a = 1", None).is_empty());
    }

    #[test]
    fn engine_message_with_tree_range_and_more_errors_after() {
        let text = "let x = ;\nconst a = 1\nconst b = ;\nlet c = 2\nlet d = ;\n";
        let tree = tree_errors(text);
        assert_eq!(tree.len(), 3, "{tree:#?}");
        let d = syntax_diagnostics(text, Some(&eng(3, 11)));
        assert_eq!(d[0].message, "SyntaxError: unexpected token");
        // 엔진 자리 = 같은 줄 tree-sitter 범위, 앞 줄 오류는 빼고 뒤 것만
        assert_eq!(d[0].range, tree[1].range);
        assert_eq!(d.len(), 2, "{d:#?}");
        // 엔진 오류 앞 tree-sitter 오류는 빼고, 뒤 것만
        assert!(d[1..].iter().all(|x| x.range.start >= d[0].range.end), "{d:#?}");
        assert!(d.iter().all(|x| x.code == codes::SYNTAX && x.severity == Severity::Error));
    }

    #[test]
    fn missing_and_unexpected_messages() {
        let d = tree_errors("if (a) { b");
        assert!(d.iter().any(|x| x.message_id == "syntax.missing" && x.args[0].1 == "}"), "{d:#?}");
        let d = tree_errors("foo(1, 2\n");
        assert_eq!(d[0].message_id, "syntax.unexpected");
        let d = tree_errors("const = 5");
        assert!(!d.is_empty());
        // 끝자리 MISSING 도 한 글자 범위
        assert!(d.iter().all(|x| !x.range.is_empty()), "{d:#?}");
    }
}
