//! 포맷(Ctrl+Alt+L, docs/27 'JS 편집기 기능' 9.5 평가): `dprint-plugin-typescript`(Rust, MIT) + 안전장치.
//!
//! - 설정: 들여쓰기 2칸, 줄 너비 120, 홑따옴표 선호(`PreferSingle`: 바꾸면 이스케이프가 늘 때는 그대로), 세미콜론 `Prefer`,
//!   `if`/`for` 중괄호·한 줄 본문 위치·`else` 줄 위치는 **있는 그대로**(Maintain), 여러 줄일 때만 끝 쉼표.
//! - 안전장치(SQL 포맷과 같은 생각): 구문 오류가 있는 글은 포맷하지 않는다. 포맷 뒤 토큰 열(tree-sitter 잎, 공백·`;`·`,`
//!   빼고, 문자열은 따옴표·이스케이프를 푼 값, 주석은 공백을 접은 글)이 같지 않으면 거부한다. 두 번 포맷해 같지 않아도 거부한다.
//! - 템플릿 문자열(`` `SQL…` ``) 안은 손대지 않는다(dprint 가 그대로 둔다 — 시험).
//! - 파일 맨 앞 `// dprint-ignore-file`, 문장 앞 `// dprint-ignore`는 dprint 규칙대로 건너뛴다.

use std::path::Path;

use dprint_plugin_typescript::configuration::{
    Configuration, ConfigurationBuilder, NextControlFlowPosition, QuoteStyle, SameOrNextLinePosition, SemiColons, TrailingCommas, UseBraces,
};
use dprint_plugin_typescript::{FormatTextOptions, format_text};
use tree_sitter::Node;

use crate::syntax;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatError {
    /// 구문 오류가 있다(먼저 고친다).
    Syntax,
    /// 포맷터가 글을 읽지 못했다(그 문구).
    Formatter(String),
    /// 토큰이 달라졌거나 두 번 포맷한 결과가 다르다(포맷 거부).
    Unsafe,
}

fn config() -> Configuration {
    ConfigurationBuilder::new()
        .indent_width(2)
        .line_width(120)
        .quote_style(QuoteStyle::PreferSingle)
        .semi_colons(SemiColons::Prefer)
        .use_braces(UseBraces::Maintain)
        .single_body_position(SameOrNextLinePosition::Maintain)
        .next_control_flow_position(NextControlFlowPosition::Maintain)
        .trailing_commas(TrailingCommas::OnlyMultiLine)
        .build()
}

fn run(text: &str, cfg: &Configuration) -> Result<String, FormatError> {
    let opts = FormatTextOptions { path: Path::new("script.js"), extension: None, text: text.to_string(), config: cfg, external_formatter: None };
    match format_text(opts) {
        Ok(Some(t)) => Ok(t),
        Ok(None) => Ok(text.to_string()),
        Err(e) => Err(FormatError::Formatter(e.to_string().lines().next().unwrap_or_default().to_string())),
    }
}

/// 글 전체를 포맷한다(줄 끝은 LF). 이미 포맷돼 있으면 같은 글.
pub fn format(text: &str) -> Result<String, FormatError> {
    let src = text.replace("\r\n", "\n");
    let tree = syntax::parse(&src).ok_or(FormatError::Syntax)?;
    if tree.root_node().has_error() {
        return Err(FormatError::Syntax);
    }
    let cfg = config();
    let out = run(&src, &cfg)?;
    if tokens(&src) != tokens(&out) || run(&out, &cfg)? != out {
        return Err(FormatError::Unsafe);
    }
    Ok(out)
}

/// 비교용 토큰 열.
pub fn tokens(text: &str) -> Vec<String> {
    let Some(tree) = syntax::parse(text) else { return Vec::new() };
    let mut out = Vec::new();
    collect(tree.root_node(), text, &mut out);
    out
}

fn unescape_quotes(s: &str) -> String {
    s.replace("\\'", "'").replace("\\\"", "\"")
}

fn collect(node: Node, text: &str, out: &mut Vec<String>) {
    match node.kind() {
        "string" => {
            let t = syntax::node_text(node, text);
            out.push(format!("str:{}", unescape_quotes(t.get(1..t.len().saturating_sub(1)).unwrap_or_default())));
            return;
        }
        "comment" => {
            let t = syntax::node_text(node, text);
            out.push(format!("comment:{}", t.split_whitespace().collect::<Vec<_>>().join(" ")));
            return;
        }
        "template_string" => {
            // 조각은 그대로, 대입 식 안은 토큰으로
            let mut c = node.walk();
            for ch in node.children(&mut c) {
                if ch.kind() == "template_substitution" {
                    collect(ch, text, out);
                } else {
                    out.push(format!("tpl:{}", syntax::node_text(ch, text)));
                }
            }
            return;
        }
        _ => {}
    }
    if node.child_count() == 0 {
        let t = syntax::node_text(node, text);
        if !matches!(t, ";" | "," | "") {
            out.push(t.to_string());
        }
        return;
    }
    let mut c = node.walk();
    for ch in node.children(&mut c) {
        collect(ch, text, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "// title: 월 매출 보고\n// 작성: 회계팀\n/* 여러 줄\n   주석 */\nconst r = db.select(`SELECT pay_method, SUM(amount) AS total\n  FROM payments   WHERE paid_at >= :from\n  GROUP BY pay_method`, { from: '2026-09-01' })   // 9월부터\nfor (const row of r) { console.log(row.pay_method,row.total) }\nfunction  sum(a,b){return a+b}\nconst obj = {a:1,\n  b: [1,2,3], '한글 키': \"값\", q: \"it's\"}\nif (r.rowCount === 0) { exit(1) } else console.info('행 ' + r.rowCount)\ndb.transaction(tx => {\n    tx.execute(\"UPDATE t SET x = 1 WHERE id = :id\", {id: 3})\n})\nr.saveAsExcel()\n";

    #[test]
    fn formats_keeping_header_comments_templates_and_style() {
        let out = format(SAMPLE).unwrap();
        // 머리 주석·제목·한국어 주석 보존
        assert!(out.starts_with("// title: 월 매출 보고\n// 작성: 회계팀\n/* 여러 줄\n   주석 */\n"), "{out}");
        assert!(out.contains("// 9월부터"), "{out}");
        // 템플릿 SQL 안은 그대로
        assert!(out.contains("`SELECT pay_method, SUM(amount) AS total\n  FROM payments   WHERE paid_at >= :from\n  GROUP BY pay_method`"), "{out}");
        // 홑따옴표 선호(이스케이프가 늘면 그대로), 중괄호 유지, 들여쓰기 2칸
        assert!(out.contains("'한글 키': '값'") && out.contains("q: \"it's\""), "{out}");
        // 한 줄 블록은 한 줄 그대로(dprint 가 유지), 여러 줄 블록은 2칸
        assert!(out.contains("for (const row of r) { console.log(row.pay_method, row.total); }"), "{out}");
        assert!(out.contains("if (r.rowCount === 0) { exit(1); } else console.info('행 ' + r.rowCount);"), "{out}");
        assert!(out.contains("function sum(a, b) {\n  return a + b;\n}"), "{out}");
        assert!(out.contains("  tx.execute('UPDATE t SET x = 1 WHERE id = :id', { id: 3 });"), "{out}");
        // 멱등
        assert_eq!(format(&out).unwrap(), out);
    }

    #[test]
    fn refuses_syntax_errors_and_keeps_crlf_text_as_lf() {
        assert_eq!(format("const a = (1 +"), Err(FormatError::Syntax));
        assert_eq!(format("const a=1\r\n").unwrap(), "const a = 1;\n");
        assert_eq!(format("").unwrap(), "");
    }

    #[test]
    fn token_check_sees_real_changes() {
        assert_eq!(tokens("a('x')"), tokens("a(\"x\");"));
        assert_ne!(tokens("a('x')"), tokens("a('y')"));
        assert_ne!(tokens("// 가\na"), tokens("// 나\na"));
        assert_eq!(tokens("f(a,\n b,)"), tokens("f(a, b)"));
    }

    #[test]
    fn modules_and_ignore_comment() {
        let out = format("import {a} from './util.js'\nexport const b=a( 1 )\n").unwrap();
        assert_eq!(out, "import { a } from './util.js';\nexport const b = a(1);\n");
        let src = "// dprint-ignore-file\nconst   a=1\n";
        assert_eq!(format(src).unwrap(), src);
    }
}
