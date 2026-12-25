// lumiStudio: 새 파일 (2026-10-28) — 스크립트 안 SQL 주입 시험(SQLStudio, docs/27 24절)
//! lumiStudio: SQL injected into SQLStudio DB scripts (JavaScript).
//!
//! `languages/javascript/injections.scm` marks the first argument of
//! `*.select` / `*.execute` / … and the `sql` tag as SQL. These tests check the
//! injected tokens get SQL colors, `${…}` stays JavaScript, other calls are left
//! alone, and edits keep matching a fresh parse.

#![cfg(all(feature = "tree-sitter-javascript", feature = "tree-sitter-sql"))]

use gpui::{HighlightStyle, Hsla, hsla};
use gpui_component::highlighter::SyntaxHighlighter;
use ropey::Rope;
use tree_sitter::{InputEdit, Point};

/// A resolver with one distinct color per name, so a style tells its name.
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

/// The highlight name whose color covers byte `offset`, if any.
fn name_at(styles: &[(std::ops::Range<usize>, HighlightStyle)], offset: usize) -> Option<&'static str> {
    let (_, style) = styles.iter().find(|(r, _)| r.start <= offset && offset < r.end)?;
    let color = style.color?;
    NAMES.iter().copied().find(|n| color_of(n) == color)
}

fn styles_of(source: &str) -> Vec<(std::ops::Range<usize>, HighlightStyle)> {
    let rope = Rope::from_str(source);
    let mut h = SyntaxHighlighter::new("javascript");
    assert!(h.update(None, &rope, None));
    h.styles(&(0..rope.len()), &Names)
}

/// Name at the `nth` (0-based) occurrence of `needle`.
fn name_of(source: &str, styles: &[(std::ops::Range<usize>, HighlightStyle)], needle: &str, nth: usize) -> Option<&'static str> {
    let at = source
        .match_indices(needle)
        .nth(nth)
        .unwrap_or_else(|| panic!("{needle:?} #{nth} not in source"))
        .0;
    name_at(styles, at)
}

/// Name the SQL grammar alone (the console) gives the `nth` `needle` of `sql`.
fn console_name(sql: &str, needle: &str, nth: usize) -> Option<&'static str> {
    let st = {
        let rope = Rope::from_str(sql);
        let mut h = SyntaxHighlighter::new("sql");
        assert!(h.update(None, &rope, None));
        h.styles(&(0..rope.len()), &Names)
    };
    name_of(sql, &st, needle, nth)
}

#[test]
fn template_sql_tokens_get_sql_colors() {
    let sql = "
  select id, name
  from users -- recent
  where status = 'paid' and total > 42
";
    let src = format!("const r = db.select(`{sql}`);
");
    let st = styles_of(&src);
    // the JS member `.select` is #0, the SQL keyword #1
    assert_eq!(name_of(&src, &st, "select", 1), Some("keyword"));
    for kw in ["from", "where", "and"] {
        assert_eq!(name_of(&src, &st, kw, 0), Some("keyword"), "{kw}");
    }
    // every SQL token as the console colors it
    for needle in ["select", "users", "-- recent", "'paid'", "42", "=", ">"] {
        let nth_js = if needle == "select" { 1 } else { 0 };
        assert_eq!(name_of(&src, &st, needle, nth_js), console_name(sql, needle, 0), "{needle}");
    }
    assert_eq!(name_of(&src, &st, "-- recent", 0), Some("comment"));
    assert_eq!(name_of(&src, &st, "'paid'", 0), Some("string"));
    // Uncaptured SQL text (column names) is laid on `embedded`, not the JS string color
    assert_eq!(console_name(sql, "id", 0), None);
    assert_eq!(name_of(&src, &st, "id", 0), Some("embedded"));
    // Backticks remain the JS string, host JS outside is untouched
    assert_eq!(name_of(&src, &st, "`", 0), Some("string"));
    assert_eq!(name_of(&src, &st, "const", 0), Some("keyword"));
    assert_eq!(name_of(&src, &st, "select", 0), Some("function"));
}

#[test]
fn quoted_string_and_every_sql_method() {
    for method in [
        "select", "selectOne", "selectValue", "execute", "run", "query", "cursor", "each", "exportQuery",
    ] {
        let src = format!("db.{method}('delete from t where id = 7', 1);
");
        let st = styles_of(&src);
        assert_eq!(name_of(&src, &st, "delete", 0), Some("keyword"), "{method}");
        assert_eq!(name_of(&src, &st, "where", 0), Some("keyword"), "{method}");
        assert_eq!(name_of(&src, &st, "=", 0), Some("operator"), "{method}");
    }
    // Double quotes too
    let src = "conn.execute(\"update t set a = 1\");
";
    let st = styles_of(src);
    assert_eq!(name_of(src, &st, "update", 0), Some("keyword"));
    assert_eq!(name_of(src, &st, "set", 0), Some("keyword"));
}

#[test]
fn substitutions_stay_javascript() {
    let src = "db.select(`select * from t where id = ${ctx.id + 1} and kind = 'x' order by a`);
";
    let st = styles_of(src);
    assert_eq!(name_of(src, &st, "where", 0), Some("keyword"));
    // after the substitution the SQL goes on (the `$` placeholder keeps the statement whole)
    for kw in ["and", "order", "by"] {
        assert_eq!(name_of(src, &st, kw, 0), Some("keyword"), "{kw}");
    }
    assert_eq!(name_of(src, &st, "'x'", 0), Some("string"));
    // `${` / `}` are JS punctuation, `1` is a JS number, `+` not an SQL operator layer
    assert_eq!(name_of(src, &st, "${", 0), Some("punctuation"));
    assert_eq!(name_of(src, &st, "}", 0), Some("punctuation"));
    assert_eq!(name_of(src, &st, "1}", 0), Some("number"));
    assert_ne!(name_of(src, &st, "ctx", 0), Some("type"));
    // A substitution in table / column position
    let src = "db.select(`select ${cols} from ${tbl} where a = 1 and b = 2`);
";
    let st = styles_of(src);
    for (kw, nth) in [("select", 1), ("from", 0), ("where", 0), ("and", 0)] {
        assert_eq!(name_of(src, &st, kw, nth), Some("keyword"), "{kw}");
    }
    assert_ne!(name_of(src, &st, "tbl", 0), Some("type"), "JS inside ${{}}, not an SQL table");
}

#[test]
fn sql_tag_template() {
    let src = "const q = sql`select a from b where c = ${v} order by a`;
";
    let st = styles_of(src);
    for kw in ["select", "from", "where", "order"] {
        assert_eq!(name_of(src, &st, kw, 0), Some("keyword"), "{kw}");
    }
}

#[test]
fn non_sql_calls_stay_plain_strings() {
    for src in [
        "console.log(`select * from t`);\n",
        "log('select * from t');\n",
        // Not the first argument
        "db.select(1, 'select * from t');\n",
        // A method with another name
        "db.table('select');\n",
        "fs.readText(`select from`);\n",
    ] {
        let st = styles_of(src);
        let at = src.match_indices("select").last().unwrap().0;
        assert_eq!(name_at(&st, at), Some("string"), "{src}");
    }
}

fn point_at(text: &str, offset: usize) -> Point {
    let before = &text[..offset];
    let row = before.matches('\n').count();
    let column = offset - before.rfind('\n').map_or(0, |ix| ix + 1);
    Point::new(row, column)
}

#[test]
fn edits_match_fresh_parse() {
    let mut source = String::from(
        "// title: t\nconst a = db.select(`\n  select x\n  from t\n`);\nconst b = db.execute('update t set y = 2');\nconsole.log(`select`);\n",
    );
    let mut h = SyntaxHighlighter::new("javascript");
    assert!(h.update(None, &Rope::from_str(&source), None));
    for (target, replacement) in [
        ("from t", "from t where z = 3"),
        ("// title: t\n", ""),
        ("db.execute", "db.log"),
        ("console.log", "db.query"),
        ("  select x", "  select x, ${n}, 'q'"),
    ] {
        let start = source.find(target).unwrap();
        let end = start + target.len();
        let new_source = format!("{}{}{}", &source[..start], replacement, &source[end..]);
        let new_end = start + replacement.len();
        let edit = InputEdit {
            start_byte: start,
            old_end_byte: end,
            new_end_byte: new_end,
            start_position: point_at(&source, start),
            old_end_position: point_at(&source, end),
            new_end_position: point_at(&new_source, new_end),
        };
        source = new_source;
        let rope = Rope::from_str(&source);
        assert!(h.update(Some(edit), &rope, None));
        let mut fresh = SyntaxHighlighter::new("javascript");
        assert!(fresh.update(None, &rope, None));
        assert_eq!(
            h.styles(&(0..rope.len()), &Names),
            fresh.styles(&(0..rope.len()), &Names),
            "after {target:?} -> {replacement:?}"
        );
    }
    let st = h.styles(&(0..source.len()), &Names);
    // `db.log(...)` is no longer SQL, `db.query(`select`)` now is
    assert_eq!(name_of(&source, &st, "update", 0), Some("string"));
    assert_eq!(name_of(&source, &st, "where", 0), Some("keyword"));
    let last_select = source.rfind("select").unwrap();
    assert_eq!(name_at(&st, last_select), Some("keyword"));
}

/// [측정] 5,000 lines with 100 SQL templates: highlight update per keystroke.
/// `cargo test -p gpui-component --features tree-sitter-sql,tree-sitter-javascript
///  --test lumi_js_sql measure -- --ignored --nocapture`
#[test]
#[ignore]
fn measure_typing_in_large_script() {
    for call in ["db.select", "db.selectX"] {
        measure_with(call);
    }
}

fn measure_with(call: &str) {
    use std::time::Instant;
    println!("== {call}");
    let mut src = String::new();
    for i in 0..100 {
        src.push_str(&format!(
            "const r{i} = {call}(`\n  select o.id, o.total, c.name\n  from orders o\n  join customers c on c.id = o.customer_id\n  where o.status = 'paid' and o.total > {i}\n  order by o.total desc\n`);\n"
        ));
        for j in 0..43 {
            src.push_str(&format!("let v{i}_{j} = r{i}.rowCount + {j}; // note\n"));
        }
    }
    let lines = src.lines().count();
    let mut h = SyntaxHighlighter::new("javascript");
    let t = Instant::now();
    assert!(h.update(None, &Rope::from_str(&src), None));
    println!("lines {lines}, first parse {:?}", t.elapsed());

    // Type 50 chars: half in the middle of a SQL template, half in plain JS.
    for (label, needle) in [("in SQL", "where o.status"), ("in JS", "let v50_10 =")] {
        let mut total = std::time::Duration::ZERO;
        let mut styles = std::time::Duration::ZERO;
        let mut at = src.find(needle).unwrap() + needle.len();
        for _ in 0..50 {
            let new_src = format!("{}x{}", &src[..at], &src[at..]);
            let edit = InputEdit {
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
            assert!(h.update(Some(edit), &rope, None));
            total += t.elapsed();
            // visible window: ~60 lines around the caret
            let line_start = src[..at].rfind('\n').unwrap_or(0);
            let win = line_start.saturating_sub(1500)..(line_start + 1500).min(src.len());
            let t = Instant::now();
            let _ = h.styles(&win, &Names);
            styles += t.elapsed();
        }
        println!("{label}: update avg {:?}, styles(60 lines) avg {:?}", total / 50, styles / 50);
    }
}


/// `/* sql */` right before a template or string marks it as SQL anywhere (a variable, an argument).
/// Other comments, other words, a comment that is not right before it, and a variable merely named
/// `sql` stay plain strings.
#[test]
fn sql_marker_comment() {
    for src in [
        "const q = /* sql */ `select a from t where b = ${v} order by a`;\n",
        "const q = /*SQL*/ 'select a from t where b = 1 order by a';\n",
        "run(1, /* sql */ \"select a from t where b = 1 order by a\");\n",
        "const qs = [/* sql */ `select a from t where b = 1 order by a`];\n",
    ] {
        let st = styles_of(src);
        for kw in ["select", "from", "where", "order"] {
            assert_eq!(name_of(src, &st, kw, 0), Some("keyword"), "{kw} in {src}");
        }
        assert_eq!(name_of(src, &st, "a from", 0), Some("embedded"), "{src}");
    }
    for src in [
        "const q = /* note */ `select a from t`;\n",
        "const q = /* sql query */ `select a from t`;\n",
        "const q = /** sql */ `select a from t`;\n",
        "const sql = `select a from t`;\n",
        "const fooSql = 'select a from t';\n",
        "/* sql */ const q = 1; const r = `select a from t`;\n",
    ] {
        let st = styles_of(src);
        let at = src.match_indices("select").last().unwrap().0;
        assert_eq!(name_at(&st, at), Some("string"), "{src}");
    }
}
