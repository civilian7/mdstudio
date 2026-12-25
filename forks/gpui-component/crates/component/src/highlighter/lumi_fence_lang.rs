// lumiStudio: 새 파일 (2026-11-03) — Markdown 코드 블록 info string → 문법 이름(별칭·대소문자), SQLStudio `.md` 편집기 코드 블록 색
//! lumiStudio: the language name a captured `@injection.language` (a Markdown
//! fence info string such as `SQL`, `{.pgsql}`, `tsql`) asks for.
//!
//! The result is looked up in the [`LanguageRegistry`](super::LanguageRegistry)
//! as usual, so a name whose grammar is not compiled in still gives no layer
//! (the block keeps the host color). Only exact dialects map: `ts` is not
//! JavaScript and `html` is not XML.

use gpui::SharedString;

/// SQL dialect names written after a fence; all use the one `sql` grammar.
const SQL_ALIASES: &[&str] = &[
    "sql", "postgres", "postgresql", "pgsql", "psql", "plpgsql", "mysql", "mariadb", "tsql",
    "t-sql", "mssql", "sqlserver", "plsql", "pl/sql", "oracle", "sqlite", "sqlite3", "duckdb",
    "ddl", "dml",
];

/// The canonical grammar name for a fence info word, or the word itself
/// (lowercased) when it has no alias.
pub(crate) fn fence_language(raw: &str) -> Option<SharedString> {
    // Pandoc / kramdown attribute forms `{.sql}`, `{.sql title="x"}`, `.sql`;
    // a word with options after it (`sql,ignore`, `sql{1-3}`).
    let word = raw.trim().trim_start_matches('{').trim_start_matches('.');
    let word = word
        .split(|c: char| c.is_whitespace() || matches!(c, '{' | '}' | ',' | ';'))
        .next()
        .unwrap_or("");
    if word.is_empty() {
        return None;
    }
    let lower = word.to_ascii_lowercase();
    let name = if SQL_ALIASES.contains(&lower.as_str()) {
        "sql"
    } else {
        match lower.as_str() {
            "javascript" | "js" | "jsx" | "mjs" | "cjs" | "node" => "javascript",
            "json" | "jsonc" | "jsonl" | "ndjson" | "geojson" => "json",
            "xml" | "xsd" | "xsl" | "xslt" | "svg" | "mybatis" => "xml",
            "c" | "h" | "proc" | "pc" => "c",
            "markdown" | "md" => "markdown",
            "sh" | "shell" | "bash" | "zsh" | "console" | "shell-session" => "bash",
            "yml" | "yaml" => "yaml",
            "py" | "python" | "python3" => "python",
            "rs" | "rust" => "rust",
            "toml" => "toml",
            "css" => "css",
            "html" | "htm" => "html",
            "text" | "txt" | "plain" | "plaintext" => "text",
            _ => return Some(lower.into()),
        }
    };
    Some(name.into())
}

// Tests: `tests/lumi_md_fence.rs` (the library unit tests of this crate do
// not build, see `forks/CHANGES.md`).
