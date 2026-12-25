// lumiStudio: 새 파일 (2026-11-02) — MyBatis 매퍼 XML 안 SQL 주입 시험(SQLStudio 파일 형식별 편집기)
//! lumiStudio: SQL colors inside MyBatis mapper statements.
//!
//! `languages/xml/injections.scm` parses the text of each `<select>` /
//! `<insert>` / `<update>` / `<delete>` / `<sql>` / `<selectKey>` directly under
//! a `<mapper>` root as one SQL tree. Tags keep the XML colors, `#{x}` keeps the
//! statement whole, and non-mapper XML is left alone.

#![cfg(all(feature = "tree-sitter-xml", feature = "tree-sitter-sql"))]

use gpui::{HighlightStyle, Hsla, hsla};
use gpui_component::highlighter::SyntaxHighlighter;
use ropey::Rope;
use tree_sitter::{InputEdit, Point};

struct Names;

const NAMES: &[&str] = &[
    "keyword",
    "string",
    "number",
    "comment",
    "tag",
    "property",
    "punctuation",
    "text",
    "constant",
    "type",
    "operator",
    "attribute",
    "embedded",
    "boolean",
    "link_uri",
    "variable",
    "function",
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

type Styles = Vec<(std::ops::Range<usize>, HighlightStyle)>;

fn styles_of(source: &str) -> Styles {
    let rope = Rope::from_str(source);
    let mut h = SyntaxHighlighter::new("xml");
    assert!(h.update(None, &rope, None));
    h.styles(&(0..rope.len()), &Names)
}

fn name_at(styles: &Styles, offset: usize) -> Option<&'static str> {
    let (_, style) = styles.iter().find(|(r, _)| r.start <= offset && offset < r.end)?;
    let color = style.color?;
    NAMES.iter().copied().find(|n| color_of(n) == color)
}

fn name_of(source: &str, styles: &Styles, needle: &str, nth: usize) -> Option<&'static str> {
    let at = source
        .match_indices(needle)
        .nth(nth)
        .unwrap_or_else(|| panic!("{needle:?} #{nth} not in source"))
        .0;
    name_at(styles, at)
}

/// The name the SQL grammar alone (the console) gives the first `needle` of `sql`.
fn console_name(sql: &str, needle: &str) -> Option<&'static str> {
    let rope = Rope::from_str(sql);
    let mut h = SyntaxHighlighter::new("sql");
    assert!(h.update(None, &rope, None));
    let st = h.styles(&(0..rope.len()), &Names);
    name_of(sql, &st, needle, 0)
}

const MAPPER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE mapper PUBLIC "-//mybatis.org//DTD Mapper 3.0//EN" "http://mybatis.org/dtd/mybatis-3-mapper.dtd">
<!-- select 주석 -->
<mapper namespace="com.example.UserMapper">
  <resultMap id="user" type="User"><result column="id" property="id"/></resultMap>
  <select id="find" resultType="User">
    SELECT id, name
    FROM users
    WHERE status = 'paid' AND id = #{id, jdbcType=NUMERIC}
    <if test="name != null">
      AND name LIKE #{name}
    </if>
    ORDER BY ${col} DESC
  </select>
  <update id="touch"><![CDATA[ UPDATE users SET seen = 1 WHERE age < 20 ]]></update>
  <insert id="add">
    <selectKey keyProperty="id" order="BEFORE">SELECT nextval FROM dual</selectKey>
    INSERT INTO users (id) VALUES (#{id})
  </insert>
  <delete id="drop">DELETE FROM users WHERE age &lt; 3</delete>
</mapper>
"#;

#[test]
fn mapper_statement_keywords_get_sql_colors() {
    let s = styles_of(MAPPER);
    // DESC is `@attribute` in the SQL grammar (console too)
    assert_eq!(name_of(MAPPER, &s, "DESC", 0), Some("attribute"));
    for kw in ["SELECT", "FROM", "WHERE", "ORDER", "UPDATE", "SET", "INSERT", "INTO", "VALUES", "DELETE"] {
        assert_eq!(name_of(MAPPER, &s, kw, 0), Some("keyword"), "{kw}");
    }
    assert_eq!(name_of(MAPPER, &s, "'paid'", 0), Some("string"));
    // `<if>` body is part of the same statement
    assert_eq!(name_of(MAPPER, &s, "AND name", 0), Some("keyword"));
    assert_eq!(name_of(MAPPER, &s, "LIKE", 0), Some("keyword"));
    // CDATA body is SQL, the CDATA markers stay XML punctuation
    // (the SQL grammar colors number literals `@string`, as in the console)
    assert_eq!(name_of(MAPPER, &s, "20", 0), console_name("UPDATE users SET seen = 1 WHERE age < 20", "20"));
    assert_ne!(name_of(MAPPER, &s, "20", 0), Some("text"));
    assert_eq!(name_of(MAPPER, &s, "<![CDATA[", 0), Some("punctuation"));
    // selectKey is its own statement
    assert_eq!(name_of(MAPPER, &s, "SELECT nextval", 0), Some("keyword"));
    assert_eq!(name_of(MAPPER, &s, "FROM dual", 0), Some("keyword"));
}

#[test]
fn tags_attributes_comments_keep_xml_colors() {
    let s = styles_of(MAPPER);
    assert_eq!(name_of(MAPPER, &s, "select id=", 0), Some("tag"));
    assert_eq!(name_of(MAPPER, &s, "if test", 0), Some("tag"));
    assert_eq!(name_of(MAPPER, &s, "test=", 0), Some("property"));
    assert_eq!(name_of(MAPPER, &s, "name != null\"", 0), Some("string"));
    assert_eq!(name_of(MAPPER, &s, "select 주석", 0), Some("comment"));
    assert_eq!(name_of(MAPPER, &s, "mapper namespace", 0), Some("tag"));
    // resultMap is not a statement: its tags stay XML
    assert_eq!(name_of(MAPPER, &s, "resultMap id", 0), Some("tag"));
    // the entity keeps the XML constant color, `&` included
    let lt = MAPPER.find("&lt;").unwrap();
    assert_eq!(name_at(&s, lt), Some("constant"));
    assert_eq!(name_at(&s, lt + 1), Some("constant"));
}

#[test]
fn placeholders_keep_the_statement_whole() {
    let s = styles_of(MAPPER);
    // after `#{id, jdbcType=…}` the SQL goes on in the same statement
    assert_eq!(name_of(MAPPER, &s, "AND id", 0), Some("keyword"));
    // `${col}` is read as a value, then DESC keeps its SQL color
    assert_eq!(name_of(MAPPER, &s, "DESC", 0), Some("attribute"));
    // the brace wrappers are not SQL (plain text, no SQL operator color)
    assert_eq!(name_of(MAPPER, &s, "#{id,", 0), None);
    assert_eq!(name_of(MAPPER, &s, "${col}", 0), None);
    // the `jdbcType=NUMERIC` part is not SQL
    assert_ne!(name_of(MAPPER, &s, "NUMERIC", 0), Some("type"));
    assert_ne!(name_of(MAPPER, &s, "NUMERIC", 0), Some("keyword"));
}

#[test]
fn non_mapper_xml_is_not_sql() {
    let src = "<root>\n  <select id=\"a\">SELECT x FROM t</select>\n</root>\n";
    let s = styles_of(src);
    assert_eq!(name_of(src, &s, "SELECT x", 0), None);
    assert_eq!(name_of(src, &s, "FROM", 0), None);
    // a nested <mapper> is not the root
    let src = "<config><mapper><select>SELECT 1</select></mapper></config>";
    let s = styles_of(src);
    assert_eq!(name_of(src, &s, "SELECT 1", 0), None);
    // prefixed names are not MyBatis statements
    let src = "<mapper><x:select>SELECT 1</x:select></mapper>";
    let s = styles_of(src);
    assert_eq!(name_of(src, &s, "SELECT 1", 0), None);
}

#[test]
fn korean_text_and_edits_match_a_fresh_parse() {
    let src = "<mapper>\n  <select id=\"한글\">\n    /* 사용자 */ SELECT name FROM t WHERE a = #{v} /* 값 */\n  </select>\n</mapper>\n";
    let s = styles_of(src);
    assert_eq!(name_of(src, &s, "SELECT", 0), Some("keyword"));
    assert_eq!(name_of(src, &s, "/* 사용자 */", 0), Some("comment"));
    assert_eq!(name_of(src, &s, "WHERE", 0), Some("keyword"));

    // type " AND b = 1" at the end of the statement; incremental == fresh
    let at = src.find("#{v}").unwrap() + "#{v}".len();
    let insert = " AND b = 1";
    let new = format!("{}{}{}", &src[..at], insert, &src[at..]);
    let old_rope = Rope::from_str(src);
    let new_rope = Rope::from_str(&new);
    let mut h = SyntaxHighlighter::new("xml");
    assert!(h.update(None, &old_rope, None));
    let point_at = |text: &str, offset: usize| {
        let before = &text[..offset];
        let row = before.matches('\n').count();
        let column = before.len() - before.rfind('\n').map(|i| i + 1).unwrap_or(0);
        Point::new(row, column)
    };
    let edit = InputEdit {
        start_byte: at,
        old_end_byte: at,
        new_end_byte: at + insert.len(),
        start_position: point_at(src, at),
        old_end_position: point_at(src, at),
        new_end_position: point_at(&new, at + insert.len()),
    };
    h.update(Some(edit), &new_rope, None);
    let incremental = h.styles(&(0..new_rope.len()), &Names);
    assert_eq!(incremental, styles_of(&new));
    assert_eq!(name_of(&new, &incremental, "AND b", 0), Some("keyword"));
}

fn point_in(text: &str, offset: usize) -> Point {
    let before = &text[..offset];
    let row = before.matches('\n').count();
    let column = before.len() - before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    Point::new(row, column)
}

/// Real mappers outside the repository (`D:\temp\dao\mapper-*.xml`, read only;
/// skipped when the folder is missing). Every file highlights without panic,
/// the SQL keywords of its statements get the keyword color, and the timing of
/// the biggest files is printed with the injection (`<mapper`) and without it
/// (the root renamed to `<mappex`, same length).
///
/// `cargo test -p gpui-component --features tree-sitter-xml,tree-sitter-sql --test lumi_xml_sql -- --ignored --nocapture`
#[test]
#[ignore]
fn real_mappers_and_timing() {
    use std::time::{Duration, Instant};
    let dir = std::path::Path::new(r"D:\temp\dao");
    let Ok(entries) = std::fs::read_dir(dir) else {
        println!("SKIP: {} not found", dir.display());
        return;
    };
    let mut files: Vec<_> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            name.starts_with("mapper-") && name.ends_with(".xml")
        })
        .collect();
    files.sort();
    let mut keyword_hits = 0usize;
    for path in &files {
        let src = std::fs::read_to_string(path).unwrap();
        let s = styles_of(&src);
        // SELECT / FROM in statements → keyword
        for kw in ["SELECT", "FROM", "select", "from"] {
            for (at, _) in src.match_indices(kw) {
                if name_at(&s, at) == Some("keyword") {
                    keyword_hits += 1;
                    break;
                }
            }
        }
    }
    println!("files {}, files×keyword hits {keyword_hits}", files.len());
    assert!(keyword_hits >= files.len(), "every mapper has SQL keywords colored");

    for name in ["mapper-AcaMccsRcptPrinDAO.xml", "mapper-AcaCdapCsapDAO.xml"] {
        let Ok(original) = std::fs::read_to_string(dir.join(name)) else {
            continue;
        };
        for (label, src) in [
            ("with SQL", original.clone()),
            ("without (root renamed)", original.replacen("<mapper", "<mappex", 1).replacen("</mapper>", "</mappex>", 1)),
        ] {
            let rope = Rope::from_str(&src);
            let mut h = SyntaxHighlighter::new("xml");
            let t = Instant::now();
            assert!(h.update(None, &rope, None));
            let first = t.elapsed();
            let at = src.find("FROM").or_else(|| src.find("from")).unwrap_or(src.len() / 2);
            let win = at.saturating_sub(3000)..(at + 3000).min(src.len());
            let t = Instant::now();
            let _ = h.styles(&win, &Names);
            let styles = t.elapsed();
            // type 20 chars inside a statement
            let mut text = src.clone();
            let mut pos = at;
            let mut total = Duration::ZERO;
            for _ in 0..20 {
                let new = format!("{}x{}", &text[..pos], &text[pos..]);
                let edit = InputEdit {
                    start_byte: pos,
                    old_end_byte: pos,
                    new_end_byte: pos + 1,
                    start_position: point_in(&text, pos),
                    old_end_position: point_in(&text, pos),
                    new_end_position: point_in(&new, pos + 1),
                };
                text = new;
                pos += 1;
                let rope = Rope::from_str(&text);
                let t = Instant::now();
                assert!(h.update(Some(edit), &rope, None));
                let _ = h.styles(&(pos.saturating_sub(3000)..(pos + 3000).min(text.len())), &Names);
                total += t.elapsed();
            }
            println!(
                "{name} ({} KB) {label}: first parse {first:?}, styles(window) {styles:?}, type 1 char avg {:?}",
                src.len() / 1024,
                total / 20
            );
        }
    }
}
