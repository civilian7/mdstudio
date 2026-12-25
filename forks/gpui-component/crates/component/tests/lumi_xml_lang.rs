// lumiStudio: 새 파일 (2026-11-02) — XML·DTD 언어 강조 시험(SQLStudio 파일 형식별 편집기)
//! lumiStudio: XML and DTD highlighting (`tree-sitter-xml` feature).
//!
//! Checks the bundled `languages/xml/highlights.scm` compiles and colors the
//! parts users look at: tag names, attribute names and values, comments, CDATA
//! and the XML declaration. Korean text must not break byte ranges.

#![cfg(feature = "tree-sitter-xml")]

use gpui::{HighlightStyle, Hsla, hsla};
use gpui_component::highlighter::SyntaxHighlighter;
use ropey::Rope;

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

fn styles_of(lang: &str, source: &str) -> Vec<(std::ops::Range<usize>, HighlightStyle)> {
    let rope = Rope::from_str(source);
    let mut h = SyntaxHighlighter::new(lang);
    assert!(h.update(None, &rope, None));
    h.styles(&(0..rope.len()), &Names)
}

fn name_at(styles: &[(std::ops::Range<usize>, HighlightStyle)], offset: usize) -> Option<&'static str> {
    let (_, style) = styles.iter().find(|(r, _)| r.start <= offset && offset < r.end)?;
    let color = style.color?;
    NAMES.iter().copied().find(|n| color_of(n) == color)
}

fn at(src: &str, needle: &str) -> usize {
    src.find(needle).unwrap_or_else(|| panic!("{needle:?} not in source"))
}

const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!-- 매퍼 주석 -->
<mapper namespace="com.example.UserMapper">
  <select id="find" resultType="User"><![CDATA[ SELECT * FROM t WHERE a < 1 ]]></select>
  <note lang='ko'>한글 &amp; 글</note>
</mapper>
"#;

#[test]
fn xml_tags_attributes_comments_cdata_are_colored() {
    let s = styles_of("xml", SAMPLE);
    assert_eq!(name_at(&s, at(SAMPLE, "xml version")), Some("keyword"));
    assert_eq!(name_at(&s, at(SAMPLE, "version")), Some("property"));
    assert_eq!(name_at(&s, at(SAMPLE, "매퍼 주석")), Some("comment"));
    assert_eq!(name_at(&s, at(SAMPLE, "mapper namespace")), Some("tag"));
    assert_eq!(name_at(&s, at(SAMPLE, "namespace")), Some("property"));
    assert_eq!(name_at(&s, at(SAMPLE, "com.example")), Some("string"));
    assert_eq!(name_at(&s, at(SAMPLE, "resultType")), Some("property"));
    // 매퍼 문장 CDATA 안은 SQL 색(lumi_xml_sql.rs), 그 밖 CDATA 는 글자 색
    assert_eq!(name_at(&s, at(SAMPLE, "SELECT *")), Some("keyword"), "mapper CDATA body is SQL");
    let plain = "<doc><![CDATA[ SELECT 1 ]]></doc>";
    let p = styles_of("xml", plain);
    assert_eq!(name_at(&p, at(plain, "SELECT")), Some("text"), "CDATA body");
    assert_eq!(name_at(&s, at(SAMPLE, "<![CDATA[")), Some("punctuation"), "CDATA start");
    assert_eq!(name_at(&s, at(SAMPLE, "ko'")), Some("string"));
    assert_eq!(name_at(&s, at(SAMPLE, "&amp;")), Some("constant"));
    // 닫는 태그 이름
    let close = SAMPLE.rfind("</mapper>").unwrap() + 2;
    assert_eq!(name_at(&s, close), Some("tag"));
    // 글자 내용은 칠하지 않는다(글자색 그대로)
    assert_eq!(name_at(&s, at(SAMPLE, "한글")), None);
}

#[test]
fn broken_xml_still_colors_the_good_part() {
    let src = "<a x=\"1\">\n  <b>\n</a>\n";
    let s = styles_of("xml", src);
    assert_eq!(name_at(&s, at(src, "a x")), Some("tag"));
    assert_eq!(name_at(&s, at(src, "x=")), Some("property"));
}

#[test]
fn dtd_highlights_compile_and_color_keywords() {
    let src = "<!ELEMENT note (to,from)>\n<!ATTLIST note id CDATA #REQUIRED>\n";
    let s = styles_of("dtd", src);
    assert_eq!(name_at(&s, at(src, "ELEMENT")), Some("keyword"));
    assert_eq!(name_at(&s, at(src, "ATTLIST")), Some("keyword"));
}

#[test]
fn empty_and_plain_text_are_fine() {
    assert!(styles_of("xml", "").iter().all(|(_, s)| s.color.is_none()));
    let _ = styles_of("xml", "그냥 글");
}
