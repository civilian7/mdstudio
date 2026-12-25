// lumiStudio: 새 파일 (2026-11-02) — Pro*C `EXEC SQL … ;` 안 SQL 주입 시험(SQLStudio Pro*C 글 문서)
//! lumiStudio: SQL colors inside Oracle Pro*C embedded statements.
//!
//! `languages/c/injections.scm` + `injection.exec-sql` parse every
//! `EXEC SQL … ;` body as its own SQL tree. C code keeps the C colors,
//! comments / strings / preprocessor lines with `EXEC SQL` are not SQL, and a
//! plain C file has no SQL layer.

#![cfg(all(feature = "tree-sitter-c", feature = "tree-sitter-sql"))]

use gpui::{HighlightStyle, Hsla, hsla};
use gpui_component::highlighter::SyntaxHighlighter;
use ropey::Rope;
use tree_sitter::{InputEdit, Point};

struct Names;

const NAMES: &[&str] = &[
    "keyword", "string", "number", "comment", "type", "function", "property", "punctuation", "constant", "operator", "attribute",
    "embedded", "variable", "label", "delimiter",
];

fn color_of(name: &str) -> Hsla {
    let ix = NAMES.iter().position(|n| *n == name).expect("known name");
    hsla(ix as f32 / NAMES.len() as f32, 0.5, 0.5, 1.)
}

impl gpui_base::input::HighlightStyleResolver for Names {
    fn style(&self, name: &str) -> Option<HighlightStyle> {
        let base = name.split('.').next().unwrap_or(name);
        NAMES.contains(&base).then(|| HighlightStyle { color: Some(color_of(base)), ..Default::default() })
    }
}

type Styles = Vec<(std::ops::Range<usize>, HighlightStyle)>;

fn styles_of(source: &str) -> Styles {
    let rope = Rope::from_str(source);
    let mut h = SyntaxHighlighter::new("c");
    assert!(h.update(None, &rope, None));
    h.styles(&(0..rope.len()), &Names)
}

fn name_at(styles: &Styles, offset: usize) -> Option<&'static str> {
    let (_, style) = styles.iter().find(|(r, _)| r.start <= offset && offset < r.end)?;
    let color = style.color?;
    NAMES.iter().copied().find(|n| color_of(n) == color)
}

fn name_of(source: &str, styles: &Styles, needle: &str, nth: usize) -> Option<&'static str> {
    let at = source.match_indices(needle).nth(nth).unwrap_or_else(|| panic!("{needle:?} #{nth} not in source")).0;
    name_at(styles, at)
}

const PROC: &str = r#"#include <stdio.h>
/* EXEC SQL DELETE FROM gone; 주석 */
#define Q "EXEC SQL DROP TABLE gone2;"

EXEC SQL INCLUDE sqlca;

int get_emp(int no)
{
    char *s = "select from where";
    EXEC SQL SELECT ename, sal
               INTO :ename, :sal:sal_ind
               FROM emp
              WHERE empno = :empno AND job = 'CLERK';
    EXEC SQL declare c1 cursor for
        select empno from emp where deptno = :dno;
    EXEC SQL EXECUTE
      BEGIN
        UPDATE emp SET sal = sal + 1 WHERE empno = :empno;
      END;
    END-EXEC;
    return 0;
}
"#;

#[test]
fn exec_sql_bodies_get_sql_colors() {
    let s = styles_of(PROC);
    for kw in ["SELECT", "INTO", "FROM", "WHERE", "UPDATE", "SET"] {
        assert_eq!(name_of(PROC, &s, kw, if kw == "FROM" || kw == "WHERE" { 1 } else { 0 }), Some("keyword"), "{kw}");
    }
    assert_eq!(name_of(PROC, &s, "'CLERK'", 0), Some("string"));
    // cursor: the query after `FOR` is SQL
    assert_eq!(name_of(PROC, &s, "select empno", 0), Some("keyword"));
    // PL/SQL block: the UPDATE inside is SQL too
    assert_eq!(name_of(PROC, &s, "UPDATE emp", 0), Some("keyword"));
}

#[test]
fn c_code_comments_strings_stay_c() {
    let s = styles_of(PROC);
    assert_eq!(name_of(PROC, &s, "return", 0), Some("keyword"));
    // 기본형은 keyword(2026-11-12 `lumi_highlight_extra` — C#·델파이 강조와 같은 색, 예전에는 type)
    assert_eq!(name_of(PROC, &s, "int get_emp", 0), Some("keyword"));
    assert_eq!(name_of(PROC, &s, "get_emp", 0), Some("function"));
    // `EXEC SQL` inside a comment / string / #define is not SQL
    assert_eq!(name_of(PROC, &s, "DELETE FROM gone", 0), Some("comment"));
    assert_ne!(name_of(PROC, &s, "DROP TABLE gone2", 0), Some("keyword"));
    assert_eq!(name_of(PROC, &s, "select from where", 0), Some("string"));
}

#[test]
fn plain_c_has_no_sql_layer() {
    let src = "int main(void) { int select = 1; return select; }\n";
    let s = styles_of(src);
    assert_ne!(name_of(src, &s, "select", 0), Some("keyword"));
}

#[test]
fn edit_keeps_layers_in_step() {
    let mut source = PROC.to_string();
    let rope0 = Rope::from_str(&source);
    let mut h = SyntaxHighlighter::new("c");
    assert!(h.update(None, &rope0, None));
    // type a column into the SELECT
    let at = source.find("ename, sal").unwrap();
    source.insert_str(at, "job, ");
    let rope1 = Rope::from_str(&source);
    let pos = |o: usize| {
        let before = &source[..o];
        Point::new(before.matches('\n').count(), o - before.rfind('\n').map_or(0, |i| i + 1))
    };
    let edit = InputEdit {
        start_byte: at,
        old_end_byte: at,
        new_end_byte: at + 5,
        start_position: pos(at),
        old_end_position: pos(at),
        new_end_position: pos(at + 5),
    };
    assert!(h.update(Some(edit), &rope1, None));
    let edited = h.styles(&(0..rope1.len()), &Names);
    let fresh = styles_of(&source);
    for kw in ["SELECT", "INTO", "UPDATE emp"] {
        assert_eq!(name_of(&source, &edited, kw, 0), name_of(&source, &fresh, kw, 0), "{kw}");
        assert_eq!(name_of(&source, &edited, kw, 0), Some("keyword"), "{kw}");
    }
}

/// 실제 Pro*C 샘플(사용자 PC `D:\temp\*.pc`, 저장소 밖, CP949 — 시험은 UTF-8 로 바꿔 읽는다). 없으면 SKIP.
#[test]
#[ignore]
fn real_proc_files_and_timing() {
    let Ok(rd) = std::fs::read_dir(r"D:\temp") else {
        eprintln!("SKIP: D:\\temp 없음");
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("pc") {
            continue;
        }
        let bytes = std::fs::read(&p).unwrap();
        let text = match String::from_utf8(bytes.clone()) {
            Ok(t) => t,
            Err(_) => bytes.iter().map(|&b| if b < 0x80 { b as char } else { ' ' }).collect(),
        };
        let start = std::time::Instant::now();
        let s = styles_of(&text);
        // EXEC SQL 마다 뒤 400바이트 안 첫 DML 낱말(select·insert·update·delete)이 keyword 색인가
        let lower = text.to_ascii_lowercase();
        let (mut dml, mut colored) = (0, 0);
        for (i, _) in lower.match_indices("exec sql") {
            let rest = &lower[i + 8..];
            let window = &rest[..rest.find(';').unwrap_or(rest.len()).min(400)];
            let hit = ["select", "insert", "update", "delete"].iter().filter_map(|w| window.find(w)).min();
            if let Some(off) = hit {
                dml += 1;
                if name_at(&s, i + 8 + off) == Some("keyword") {
                    colored += 1;
                }
            }
        }
        eprintln!("{}: {:?}, EXEC SQL {}개 중 DML {}개, 그중 keyword 색 {}", p.display(), start.elapsed(), lower.matches("exec sql").count(), dml, colored);
        assert_eq!(dml, colored, "{}", p.display());
    }
}
