//! 응답 Markdown 에서 울타리 코드 블록을 뽑는다(`markdown` 크레이트의 mdast, 포크 TextView 와 같은 파서).
//! 잘린 응답(닫는 울타리 없음)도 끝까지를 코드로 본다.

use markdown::mdast::Node;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeBlock {
    pub lang: Option<String>,
    pub code: String,
}

impl CodeBlock {
    /// SQL 로 볼 블록인가(언어가 없거나 SQL 계열). MongoDB 명령 문서 블록(```mongodb, docs/59)도 질의 블록으로 본다
    /// (콘솔에 넣기·실행·답 검사가 같은 길).
    pub fn is_sql(&self) -> bool {
        match self.lang.as_deref().map(str::to_ascii_lowercase) {
            None => true,
            Some(l) => matches!(
                l.as_str(),
                "sql" | "pgsql" | "postgresql" | "postgres" | "mysql" | "sqlite" | "tsql" | "plpgsql" | "mssql" | "mongodb" | "mongo" | ""
            ),
        }
    }
}

/// 모든 코드 블록(나온 순서).
pub fn code_blocks(markdown_text: &str) -> Vec<CodeBlock> {
    let Ok(root) = markdown::to_mdast(markdown_text, &markdown::ParseOptions::gfm()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    walk(&root, &mut out);
    out
}

fn walk(node: &Node, out: &mut Vec<CodeBlock>) {
    if let Node::Code(c) = node {
        out.push(CodeBlock { lang: c.lang.clone().filter(|l| !l.is_empty()), code: c.value.clone() });
    }
    if let Some(children) = node.children() {
        for ch in children {
            walk(ch, out);
        }
    }
}

/// 첫 SQL 블록.
pub fn first_sql(markdown_text: &str) -> Option<String> {
    code_blocks(markdown_text).into_iter().find(CodeBlock::is_sql).map(|b| b.code)
}

/// 비지 않은 SQL 블록들(나온 순서, 같은 글은 한 번, 최대 `max`개).
pub fn sql_blocks(markdown_text: &str, max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for b in code_blocks(markdown_text).into_iter().filter(CodeBlock::is_sql) {
        if out.len() >= max {
            break;
        }
        if !b.code.trim().is_empty() && !out.iter().any(|o| o.trim() == b.code.trim()) {
            out.push(b.code);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_blocks_including_unterminated() {
        let md = "설명\n\n```sql\nSELECT 1;\n```\n\n> 인용\n\n```python\nprint(1)\n```\n\n```sql\nSELECT 2";
        let blocks = code_blocks(md);
        assert_eq!(blocks.len(), 3, "{blocks:?}");
        assert_eq!(blocks[0].code, "SELECT 1;");
        assert!(!blocks[1].is_sql());
        assert_eq!(blocks[2].code, "SELECT 2");
        assert_eq!(first_sql(md).as_deref(), Some("SELECT 1;"));
        assert_eq!(first_sql("no code"), None);
        assert_eq!(sql_blocks(md, 4), vec!["SELECT 1;".to_string(), "SELECT 2".to_string()]);
        assert_eq!(sql_blocks("```sql\nSELECT 1\n```\n```sql\n SELECT 1\n```\n```\n\n```", 4).len(), 1);
        assert_eq!(sql_blocks(md, 1).len(), 1);
    }
}
