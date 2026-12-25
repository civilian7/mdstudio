//! lumiStudio (2026-11-12): 언어별 강조 쿼리 **앞에** 붙이는 규칙 — 같은 뜻의 토큰이 언어마다 같은 캡처 이름(= 같은 테마 색)을
//! 받게 한다. 강조기(`match_styles`)는 같은 노드에 걸린 캡처 중 먼저 온 것을 쓰므로 앞에 붙인 규칙이 원래 규칙을 이긴다.
//!
//! - 문서 주석(`/** … */`·`///`) → `comment.doc`: Rust 만 문서 주석 색이고 JS·TS·Java·C·C++·Kotlin·Zig 은 보통 주석 색이었다.
//! - Python 독스트링(모듈·클래스·함수 본문 첫 문자열) → `comment.doc`(IntelliJ 와 같은 문서 주석 색, 예전에는 문자열 색).
//! - SQL(tree-sitter-sequel) 숫자 리터럴 → `number`(원래 쿼리는 Lua 패턴 `%d` 라 맞지 않아 문자열 색이었다).
//! - TOML 키 → `property`(JSON·YAML 키와 같은 색, 예전에는 `type` = 보통 글자색).
//! - Java·C·C++ 기본형(`void`·`int`·`boolean` …) → `keyword`(C#·델파이 강조 정의의 `int`·`Integer` 처럼, 예전에는 `type`).
//! - (2026-11-12 전수 점검) JSX 태그 이름(소문자 `div`) → `tag`(HTML 태그와 같은 색)·JSX 속성 → `attribute`(HTML 속성과 같은 색).
//!   JS 쿼리에 JSX 규칙이 없어 태그가 보통 글이었다(업스트림 `tree-sitter-javascript` 의 `highlights-jsx.scm` 과 같은 규칙).
//! - (2026-11-12) TSX: 업스트림 TSX 쿼리(`tree_sitter_typescript::HIGHLIGHTS_QUERY`)는 TS 전용 덧붙임이라 문자열·주석·숫자가 칠해지지
//!   않는다 — 포크의 TypeScript 쿼리 전체와 JSX 규칙을 앞에 붙인다(TSX 문법은 TS 문법 + JSX 노드).
//! - (2026-11-12) Python 모듈 독스트링 앞에 주석(`#!/usr/bin/env python`·인코딩 줄)이 있어도 독스트링.
//!
//! 쿼리는 언어 기능이 켜져 있을 때만 쓰인다(꺼진 언어의 노드 이름으로 컴파일하지 않는다).

/// 블록 문서 주석(`/**` 로 열고 `/**/` 는 아님) 또는 줄 문서 주석(`///`, `////` 는 아님).
macro_rules! c_like_doc {
    () => {
        r#"((comment) @comment.doc (#match? @comment.doc "^(///([^/]|$)|/\\*\\*([^/]|$))"))
"#
    };
}
const C_LIKE_DOC: &str = c_like_doc!();

/// JSX 태그·속성(JS·TSX 공통).
macro_rules! jsx_rules {
    () => {
        r#"(jsx_opening_element (identifier) @tag (#match? @tag "^[a-z][^.]*$"))
(jsx_closing_element (identifier) @tag (#match? @tag "^[a-z][^.]*$"))
(jsx_self_closing_element (identifier) @tag (#match? @tag "^[a-z][^.]*$"))
(jsx_attribute (property_identifier) @attribute)
"#
    };
}

/// `language`(포크 언어 이름)의 쿼리 앞에 붙일 규칙. 없으면 빈 글.
pub(super) fn prefix(language: &str) -> &'static str {
    match language {
        "typescript" => C_LIKE_DOC,
        "javascript" => concat!(c_like_doc!(), jsx_rules!()),
        // TSX 문법에는 TS 쿼리 전체가 필요하다(업스트림 TSX 쿼리는 TS 덧붙임뿐) — 포크의 TS 쿼리를 앞에 통째로
        "tsx" => concat!(c_like_doc!(), jsx_rules!(), include_str!("languages/typescript/highlights.scm"), "\n"),
        "c" | "cpp" => r#"((comment) @comment.doc (#match? @comment.doc "^(///([^/]|$)|/\\*\\*([^/]|$))"))
(primitive_type) @keyword
"#,
        "zig" => r#"((comment) @comment.doc (#match? @comment.doc "^//[/!]([^/]|$)"))
"#,
        "java" => r#"((block_comment) @comment.doc (#match? @comment.doc "^/\\*\\*([^/]|$)"))
[(void_type) (integral_type) (floating_point_type) (boolean_type)] @keyword
"#,
        "kotlin" => r#"((multiline_comment) @comment.doc (#match? @comment.doc "^/\\*\\*([^/]|$)"))
"#,
        "python" => r#"(module . (expression_statement (string) @comment.doc))
(module . (comment) . (expression_statement (string) @comment.doc))
(module . (comment) . (comment) . (expression_statement (string) @comment.doc))
(class_definition body: (block . (expression_statement (string) @comment.doc)))
(function_definition body: (block . (expression_statement (string) @comment.doc)))
"#,
        // tree-sitter-sequel 은 숫자를 Lua 패턴(`%d`)으로 골라 Rust 정규식에서는 맞지 않는다 — 숫자 리터럴도 문자열 색이었다
        "sql" => r#"((literal) @number (#match? @number "^[-+]?([0-9]+(\\.[0-9]*)?|\\.[0-9]+)([eE][-+]?[0-9]+)?$"))
"#,
        "toml" =>r#"(bare_key) @property
(quoted_key) @property
"#,
        _ => "",
    }
}
