// lumiStudio: 새 파일 (2026-11-03) — Markdown 코드 블록 언어별 색 시험(SQLStudio `.md` 편집기, docs/24 'JSON·Markdown 글 문서')
//! lumiStudio: fenced code blocks in Markdown take the colors of the language
//! named in the info string (`languages/markdown/injections.scm` +
//! `lumi_fence_lang` aliases). Unknown or missing names keep the block's
//! single color, the Markdown around the blocks is unchanged, and edits keep
//! matching a fresh parse.

#![cfg(all(
    feature = "tree-sitter-markdown",
    feature = "tree-sitter-sql",
    feature = "tree-sitter-javascript"
))]

use std::ops::Range;

use gpui::{HighlightStyle, Hsla, hsla};
use gpui_component::highlighter::SyntaxHighlighter;
use ropey::Rope;
use tree_sitter::{InputEdit, Point};

/// One distinct color per highlight name, so a style tells its name.
struct Names;

const NAMES: &[&str] = &[
    "keyword",
    "string",
    "number",
    "comment",
    "embedded",
    "variable",
    "function",
    "operator",
    "punctuation",
    "property",
    "type",
    "constant",
    "text",
    "title",
    "boolean",
];

fn color_of(name: &str) -> Hsla {
    let ix = NAMES.iter().position(|n| *n == name).expect("known name");
    hsla(ix as f32 / NAMES.len() as f32, 0.5, 0.5, 1.)
}

impl gpui_base::input::HighlightStyleResolver for Names {
    fn style(&self, name: &str) -> Option<HighlightStyle> {
        let base = name.split('.').next().unwrap_or(name);
        NAMES.contains(&base).then(|| HighlightStyle {
            color: Some(color_of(base)),
            ..Default::default()
        })
    }
}

type Styles = Vec<(Range<usize>, HighlightStyle)>;

fn name_at(styles: &Styles, offset: usize) -> Option<&'static str> {
    let (_, style) = styles.iter().find(|(r, _)| r.start <= offset && offset < r.end)?;
    let color = style.color?;
    NAMES.iter().copied().find(|n| color_of(n) == color)
}

fn styles_in(lang: &str, source: &str) -> Styles {
    let rope = Rope::from_str(source);
    let mut h = SyntaxHighlighter::new(lang);
    assert!(h.update(None, &rope, None));
    h.styles(&(0..rope.len()), &Names)
}

fn name_of(source: &str, styles: &Styles, needle: &str, nth: usize) -> Option<&'static str> {
    let at = source
        .match_indices(needle)
        .nth(nth)
        .unwrap_or_else(|| panic!("{needle:?} #{nth} not in source"))
        .0;
    name_at(styles, at)
}

fn fenced(info: &str, code: &str) -> String {
    format!("# Title\n\nText before.\n\n```{info}\n{code}\n```\n\nText after `x`.\n\n## Next\n")
}

#[test]
fn sql_block_gets_sql_colors() {
    let code = "select id, name\nfrom users -- recent\nwhere status = 'paid' and total > 42;";
    let src = fenced("sql", code);
    let st = styles_in("markdown", &src);
    for kw in ["select", "from", "where", "and"] {
        assert_eq!(name_of(&src, &st, kw, 0), Some("keyword"), "{kw}");
    }
    // the same tokens as the SQL console colors them
    let console = styles_in("sql", code);
    for needle in ["users", "-- recent", "'paid'", "42", "=", ">"] {
        assert_eq!(name_of(&src, &st, needle, 0), name_of(code, &console, needle, 0), "{needle}");
    }
    assert_eq!(name_of(&src, &st, "-- recent", 0), Some("comment"));
    assert_eq!(name_of(&src, &st, "'paid'", 0), Some("string"));
    // text the SQL grammar leaves uncaptured is laid on `embedded`, not the block color
    assert_eq!(name_of(code, &console, "id", 0), None);
    assert_eq!(name_of(&src, &st, "id,", 0), Some("embedded"));
}

#[test]
fn json_and_javascript_blocks() {
    let code = "{\"key\": \"v\", \"n\": 1, \"b\": true}";
    let src = fenced("json", code);
    let st = styles_in("markdown", &src);
    let alone = styles_in("json", code);
    for needle in ["\"key\"", "\"v\"", "1", "true"] {
        let got = name_of(&src, &st, needle, 0);
        assert!(got.is_some() && got != Some("text"), "{needle}: {got:?}");
        assert_eq!(got, name_of(code, &alone, needle, 0), "{needle}");
    }
    let src = fenced("JSONC", code);
    let st = styles_in("markdown", &src);
    assert_eq!(name_of(&src, &st, "true", 0), name_of(code, &alone, "true", 0), "JSONC = json");
    for info in ["js", "javascript", "JS"] {
        let src = fenced(info, "const a = db.select('x');");
        let st = styles_in("markdown", &src);
        assert_eq!(name_of(&src, &st, "const", 0), Some("keyword"), "{info}");
    }
}

#[test]
fn aliases_name_the_sql_grammar() {
    for info in [
        "SQL", "pgsql", "PostgreSQL", "mysql", "tsql", "T-SQL", "plsql", "sqlite", "{.sql}", "sql title=\"q\"", "sql,ignore",
    ] {
        let src = fenced(info, "select a from t;");
        let st = styles_in("markdown", &src);
        assert_eq!(name_of(&src, &st, "select", 0), Some("keyword"), "{info}");
        assert_eq!(name_of(&src, &st, "from", 0), Some("keyword"), "{info}");
    }
}

#[test]
fn unknown_or_missing_language_keeps_one_color() {
    for info in ["", "kotlin", "ts", "zzz", "html"] {
        let src = fenced(info, "select a from t where b = 1;");
        let st = styles_in("markdown", &src);
        let start = src.find("select").unwrap();
        let end = src.find(";\n```").unwrap();
        for at in start..end {
            assert_eq!(name_at(&st, at), Some("text"), "{info:?} at {at}");
        }
    }
}

#[test]
fn markdown_around_blocks_is_unchanged() {
    let plain = fenced("zzz", "select a from t;");
    let colored = fenced("sql", "select a from t;");
    let (sp, sc) = (styles_in("markdown", &plain), styles_in("markdown", &colored));
    // headings, fence marks, inline code after the block: same names either way
    for needle in ["# ", "Title", "```", "`x`", "## ", "Next"] {
        let p = name_of(&plain, &sp, needle, 0);
        let c = name_of(&colored, &sc, needle, 0);
        assert_eq!(p, c, "{needle}");
    }
    assert_eq!(name_of(&colored, &sc, "Title", 0), Some("title"));
    assert_eq!(name_of(&colored, &sc, "Next", 0), Some("title"));
    // the closing fence and the text after it are not SQL
    let close = colored.rfind("```").unwrap();
    assert_eq!(name_at(&sc, close), Some("punctuation"));
    assert_ne!(name_of(&colored, &sc, "after", 0), Some("keyword"));
}

fn point_at(text: &str, offset: usize) -> Point {
    let before = &text[..offset];
    let row = before.matches('\n').count();
    let column = offset - before.rfind('\n').map_or(0, |ix| ix + 1);
    Point::new(row, column)
}

fn edit(h: &mut SyntaxHighlighter, source: &mut String, target: &str, replacement: &str) {
    let start = source.find(target).unwrap_or_else(|| panic!("{target:?}"));
    let end = start + target.len();
    let new_source = format!("{}{}{}", &source[..start], replacement, &source[end..]);
    let new_end = start + replacement.len();
    let e = InputEdit {
        start_byte: start,
        old_end_byte: end,
        new_end_byte: new_end,
        start_position: point_at(source, start),
        old_end_position: point_at(source, end),
        new_end_position: point_at(&new_source, new_end),
    };
    *source = new_source;
    assert!(h.update(Some(e), &Rope::from_str(source), None));
}

#[test]
fn edits_match_fresh_parse() {
    let mut source = String::from(
        "# Notes\n\n```sql\nselect x\nfrom t\n```\n\nBody **b**.\n\n```json\n{\"a\": 1}\n```\n",
    );
    let mut h = SyntaxHighlighter::new("markdown");
    assert!(h.update(None, &Rope::from_str(&source), None));
    for (target, replacement) in [
        ("from t", "from t where z = 3"),
        ("```sql", "```kotlin"),
        ("```kotlin", "```PGSQL"),
        ("Body", "Body text\n\n```js\nconst q = 1;\n```\n\nMore"),
        ("{\"a\": 1}", "{\"a\": [1, 2]}"),
        ("# Notes\n\n", ""),
    ] {
        edit(&mut h, &mut source, target, replacement);
        let rope = Rope::from_str(&source);
        let mut fresh = SyntaxHighlighter::new("markdown");
        assert!(fresh.update(None, &rope, None));
        assert_eq!(
            h.styles(&(0..rope.len()), &Names),
            fresh.styles(&(0..rope.len()), &Names),
            "after {target:?} -> {replacement:?}"
        );
    }
    let st = h.styles(&(0..source.len()), &Names);
    assert_eq!(name_of(&source, &st, "where", 0), Some("keyword"));
    assert_eq!(name_of(&source, &st, "const", 0), Some("keyword"));
}

/// [측정] 5,000 lines with 200 fenced blocks: first parse and highlight update
/// per keystroke, with the blocks named `sql` (injected) and `zzz` (plain).
/// `cargo test -p gpui-component --features tree-sitter-sql,tree-sitter-javascript,tree-sitter-markdown
///  --test lumi_md_fence measure -- --ignored --nocapture`
#[test]
#[ignore]
fn measure_typing_in_large_markdown() {
    for info in ["zzz", "sql"] {
        measure_with(info);
    }
}

fn measure_with(info: &str) {
    use std::time::{Duration, Instant};
    let mut src = String::new();
    for i in 0..200 {
        src.push_str(&format!("## Section {i}\n\nSome *text* with `code` and a [link](https://x.y/{i}).\n\n"));
        src.push_str(&format!(
            "```{info}\nselect o.id, o.total, c.name\nfrom orders o\njoin customers c on c.id = o.customer_id\nwhere o.status = 'paid' and o.total > {i}\norder by o.total desc;\n```\n\n"
        ));
        for j in 0..12 {
            src.push_str(&format!("- item {j} of section {i} with **bold** words\n"));
        }
        src.push('\n');
    }
    let lines = src.lines().count();
    let mut h = SyntaxHighlighter::new("markdown");
    let t = Instant::now();
    assert!(h.update(None, &Rope::from_str(&src), None));
    println!("== {info}: lines {lines}, bytes {}, first parse {:?}", src.len(), t.elapsed());
    for (label, needle) in [("in block", "where o.status"), ("in text", "item 5 of section 100")] {
        let mut total = Duration::ZERO;
        let mut styles = Duration::ZERO;
        let mut at = src.find(needle).unwrap() + needle.len();
        for _ in 0..50 {
            let new_src = format!("{}x{}", &src[..at], &src[at..]);
            let e = InputEdit {
                start_byte: at,
                old_end_byte: at,
                new_end_byte: at + 1,
                start_position: point_at(&src, at),
                old_end_position: point_at(&src, at),
                new_end_position: point_at(&new_src, at + 1),
            };
            src = new_src;
            at += 1;
            let rope = Rope::from_str(&src);
            let t = Instant::now();
            assert!(h.update(Some(e), &rope, None));
            total += t.elapsed();
            let line_start = src[..at].rfind('\n').unwrap_or(0);
            let win = line_start.saturating_sub(1500)..(line_start + 1500).min(src.len());
            let t = Instant::now();
            let _ = h.styles(&win, &Names);
            styles += t.elapsed();
        }
        println!("{label}: update avg {:?}, styles(60 lines) avg {:?}", total / 50, styles / 50);
    }
}

/// 미리 보기(`TextView`) 코드 블록도 편집기와 같은 이름 맞추기(2026-11-24): `SQL`·`pgsql`·`{.sql}`은 `sql`과 같은 색, `JS`는 `js`와 같다.
#[test]
fn preview_code_blocks_use_the_same_aliases() {
    let paint = gpui_component::text::component_code_block_highlighter(gpui_component::highlighter::HighlightTheme::default_dark());
    let code = "SELECT id, 'x' FROM t WHERE n = 1 -- c";
    let styles = |lang: &str| paint(&gpui_base::text::CodeBlock::from_code(code, Some(lang.to_string())));
    let sql = styles("sql");
    assert!(sql.len() > 3, "{sql:?}");
    for alias in ["SQL", "pgsql", "{.sql}", "tsql", "PostgreSQL"] {
        assert_eq!(styles(alias), sql, "{alias}");
    }
    let js = |lang: &str| paint(&gpui_base::text::CodeBlock::from_code("const a = 1; // x", Some(lang.to_string())));
    assert!(!js("js").is_empty());
    assert_eq!(js("JS"), js("js"));
    assert_eq!(js("mjs"), js("javascript"));
}

/// 인용(`>`)·목록 안 코드 블록(2026-11-24 확인): 줄 앞 `>`·들여쓰기는 블록 내용의 자식(`block_continuation`)이라 주입 범위에서 빠진다
/// (`injection.include-children` 없음) — 둘째 줄 이후 SQL 낱말도 키워드 색이고 `>`는 SQL 연산자 색이 아니다.
#[test]
fn quoted_and_listed_blocks_skip_the_line_prefixes() {
    let source = "> ```sql
> SELECT a
> FROM t
> WHERE a > 1
> ```

- item

  ```sql
  SELECT b
  FROM u
  ```
";
    let styles = styles_in("markdown", source);
    for (word, nth) in [("SELECT", 0), ("FROM", 0), ("WHERE", 0), ("SELECT", 1), ("FROM", 1)] {
        assert_eq!(name_of(source, &styles, word, nth), Some("keyword"), "{word} #{nth}");
    }
    // 줄 앞 `>`(셋째 줄 `> FROM` 의 것)는 SQL 연산자가 아니고, 식 안 `a > 1`의 `>`는 연산자
    let prefix = source.find("> FROM").unwrap();
    assert_ne!(name_at(&styles, prefix), Some("operator"));
    let op = source.find("a > 1").unwrap() + 2;
    assert_eq!(name_at(&styles, op), Some("operator"));
}
