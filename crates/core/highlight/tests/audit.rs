//! 강조 정의 전수 점검(2026-11-12): 언어별 견본의 토큰 이름을 찍는 점검표(`--ignored --nocapture`)와 고친 결함의 재발 방지 시험.

use lumi_highlight::for_language;

/// `(글, 이름)` — 보통 글은 빠진다.
fn names(lang: &str, code: &str) -> Vec<(String, &'static str)> {
    let def = for_language(lang).unwrap_or_else(|| panic!("{lang}: 정의 없음"));
    def.highlight_names(code, usize::MAX).into_iter().map(|(r, n)| (code[r].to_string(), n)).collect()
}

/// `needle` 첫 글자를 덮는 토큰의 이름(보통 글이면 `None`).
fn name_at(lang: &str, code: &str, needle: &str) -> Option<&'static str> {
    let def = for_language(lang).unwrap();
    let at = code.find(needle).unwrap_or_else(|| panic!("{lang}: {needle:?}"));
    def.highlight_names(code, usize::MAX).into_iter().find(|(r, _)| r.start <= at && at < r.end).map(|(_, n)| n)
}

/// `needle` 전체가 이름 `want` 의 토큰 하나(또는 같은 이름 토큰들)로 덮이는가.
fn covered(lang: &str, code: &str, needle: &str, want: &str) -> bool {
    let def = for_language(lang).unwrap();
    let at = code.find(needle).unwrap_or_else(|| panic!("{lang}: {needle:?}"));
    let spans = def.highlight_names(code, usize::MAX);
    (at..at + needle.len()).all(|i| spans.iter().any(|(r, n)| r.start <= i && i < r.end && *n == want))
}

#[test]
#[ignore]
fn print_numbers() {
    let langs = [
        "c", "cpp", "csharp", "java", "kotlin", "swift", "go", "rust", "python", "ruby", "php", "javascript", "typescript", "dart", "scala",
        "r", "perl", "lua", "pascal", "vb", "sql", "powershell", "bash", "groovy", "zig", "d", "fsharp",
    ];
    let code = "x = 1.5e-3 + 10UL + 0x1F + 1_000 + 2.5f + 3L + 1e10 + .5 + 0b101 + 7u8;\n";
    for lang in langs {
        println!("{lang:12} {:?}", names(lang, code));
    }
}

#[test]
#[ignore]
fn print_call_guesses() {
    let code = "if (a) { while (b) { for (;;) { switch (c) { } } } return (d); sizeof(e); foo(1); }\n";
    for lang in ["c", "cpp", "csharp", "java", "kotlin", "swift", "go", "javascript", "typescript", "dart", "scala", "php", "pascal", "python", "groovy", "d", "zig", "rust"] {
        let calls: Vec<_> = names(lang, code).into_iter().filter(|(_, n)| *n == "function").map(|(t, _)| t).collect();
        println!("{lang:12} {calls:?}");
    }
}

/// 여러 줄 문자열은 둘째 줄부터도 문자열이고, 닫힌 뒤 같은 줄의 코드는 다시 제 색(전에는 둘째 줄 보통 글 + 닫는 따옴표가 새 문자열).
#[test]
fn multi_line_strings_continue_across_lines() {
    let cases: &[(&str, &str, &str, &str)] = &[
        // (언어, 코드, 둘째 줄 글, 닫힌 뒤 키워드)
        ("kotlin", "val s = \"\"\"one\nsecond line\n\"\"\".trimIndent()\nval n = 5\n", "second line", "val n"),
        ("scala", "val s = \"\"\"one\nsecond line\"\"\"\nval n = 5\n", "second line", "val n"),
        ("dart", "var s = '''one\nsecond line''';\nvar n = 5;\n", "second line", "var n"),
        ("groovy", "def s = \"\"\"one\nsecond line\"\"\"\ndef n = 5\n", "second line", "def n"),
        ("csharp", "var s = @\"one\nsecond \"\"q\"\" line\";\nvar n = 5;\n", "second", "var n"),
        ("csharp", "var s = \"\"\"\n    second line\n    \"\"\";\nvar n = 5;\n", "second line", "var n"),
        ("powershell", "$t = @\"\nsecond line\n\"@\nif ($t) { }\n$n = 5\n", "second line", "if ("),
        ("cpp", "auto s = R\"x(one\nsecond )\" line\n)x\";\nint n = 5;\n", "second", "int n"),
    ];
    for (lang, code, inside, after) in cases {
        assert!(covered(lang, code, inside, "string"), "{lang}: {inside:?} 문자열 {:?}", names(lang, code));
        assert_eq!(name_at(lang, code, after), Some("keyword"), "{lang}: {after:?} {:?}", names(lang, code));
        assert_eq!(name_at(lang, code, "5"), Some("number"), "{lang}: 닫힌 뒤 숫자 {:?}", names(lang, code));
    }
    // 같은 줄에서 닫히면 그대로, 보통 문자열은 여러 줄로 잇지 않는다
    let code = "val a = \"\"\"x\"\"\"; val b = \"y\"\nval n = 5\n";
    assert_eq!(name_at("kotlin", code, "val n"), Some("keyword"));
    let code = "var s = \"unterminated\nvar n = 5;\n";
    assert_eq!(name_at("csharp", code, "var n"), Some("keyword"));
}

/// SQL 정의: `AS`·`NULL`·`PRIMARY KEY`·형 이름(`INTEGER`·`VARCHAR`)은 키워드 색(전에는 상수·숫자·함수 색), 대문자 키워드도 같다.
#[test]
fn sql_keywords_types_and_null_are_keywords() {
    let code = "SELECT a AS x FROM t WHERE b IS NOT NULL;\ncreate table x (id INTEGER PRIMARY KEY, v varchar(10) default 'a');\n";
    for lang in ["sql", "tsql", "firebird", "interbase"] {
        for w in ["SELECT", "AS", "FROM", "NULL", "create", "INTEGER", "PRIMARY KEY", "varchar", "default"] {
            assert_eq!(name_at(lang, code, w), Some("keyword"), "{lang}: {w} {:?}", names(lang, code));
        }
    }
}

/// 함수 목록(`Method`)으로 들어 있던 키워드·기본형: Elixir `def`·`do`·`end`, Dart `int`, V 기본형 → 키워드. 함수 목록은 그대로.
#[test]
fn keyword_and_type_lists_filed_as_methods_are_keywords() {
    let ex = "defmodule M do\n  def add(a, b), do: a + b\nend\n";
    for w in ["defmodule", "do\n", "def ", "end"] {
        assert_eq!(name_at("elixir", ex, w), Some("keyword"), "elixir {w:?} {:?}", names("elixir", ex));
    }
    let dart = "int add(int a, double b) => a;\n";
    assert_eq!(name_at("dart", dart, "int add"), Some("keyword"));
    assert_eq!(name_at("dart", dart, "double"), Some("keyword"));
    assert_eq!(name_at("dart", dart, "add"), Some("function"));
    assert_eq!(name_at("v", "fn f(a int) string { return '' }\n", "string"), Some("keyword"));
    assert_eq!(name_at("r", "x <- abs(1)\n", "abs"), Some("function"));
}

/// 호출 어림이 제어문 키워드(`switch (`·`while (`·`sizeof(`·`return (`)를 함수 색으로 칠하지 않는다.
#[test]
fn control_keywords_are_not_call_guesses() {
    let code = "if (a) { while (b) { switch (c) { } } return (d); sizeof(e); foo(1); }\n";
    for lang in ["c", "cpp", "csharp", "java", "kotlin", "swift", "go", "javascript", "typescript", "dart", "scala", "groovy", "d", "zig", "rust", "python", "pascal"] {
        let calls: Vec<_> = names(lang, code).into_iter().filter(|(_, n)| *n == "function").map(|(t, _)| t).collect();
        assert_eq!(calls, ["foo"], "{lang}");
    }
}

/// 대소문자를 가리지 않는 언어의 대문자 키워드.
#[test]
fn case_insensitive_keywords() {
    for (lang, code, words) in [
        ("sql", "SELECT 1 FROM T WHERE A = 1 ORDER BY A DESC;\n", &["SELECT", "FROM", "WHERE", "ORDER", "DESC"][..]),
        ("pascal", "PROCEDURE P;\nBEGIN\n  IF A THEN EXIT;\nEND;\n", &["PROCEDURE", "BEGIN", "IF", "THEN", "END"][..]),
        ("vb", "PUBLIC CLASS A\nEND CLASS\n", &["PUBLIC", "CLASS", "END"][..]),
        ("bat", "@ECHO OFF\nSET A=1\nIF EXIST x GOTO :EOF\n", &["SET", "IF", "EXIST", "GOTO"][..]),
    ] {
        for w in words {
            assert_eq!(name_at(lang, code, w), Some("keyword"), "{lang}: {w}");
        }
    }
}

/// C++: 템플릿 인자·비교의 `<…>` 는 문자열이 아니다(전에는 `std::vector<int>` 의 `int` 가 문자열 색), `#include <…>` 줄은 C 처럼
/// 줄 전체가 지시어.
#[test]
fn cpp_angle_brackets_are_not_strings() {
    let code = "#include <vector> // c\ntemplate <typename T>\nstd::vector<int> v; bool b = a<b;\n";
    assert_eq!(name_at("cpp", code, "typename"), Some("keyword"), "{:?}", names("cpp", code));
    assert_eq!(name_at("cpp", code, "int>"), Some("keyword"));
    assert_eq!(name_at("cpp", code, "b;"), None);
    assert!(covered("cpp", code, "#include <vector>", "preproc"), "{:?}", names("cpp", code));
    assert_eq!(name_at("cpp", code, "// c"), Some("comment"));
    // C 와 같은 모양
    assert!(covered("c", "#include <stdio.h>\n", "#include <stdio.h>", "preproc"));
}

/// PHP: `<?php … ?>` 안의 숫자·함수 호출도 칠한다(전에는 덩이 바탕에 덮여 보통 글).
#[test]
fn php_block_numbers_and_calls() {
    let code = "<?php\n$n = 0x1F + 2.5;\nif ($n > 0) { echo strlen($s); }\n?>\n";
    assert_eq!(name_at("php", code, "0x1F"), Some("number"), "{:?}", names("php", code));
    assert_eq!(name_at("php", code, "2.5"), Some("number"));
    assert_eq!(name_at("php", code, "strlen"), Some("function"));
    assert_eq!(name_at("php", code, "if"), Some("keyword"));
}

/// C 계열 `#if`·`#ifdef`·`#ifndef` … `#endif` 짝도 접는다(전에는 괄호·들여쓰기만 — 헤더 감싸기·조건부 덩이가 안 접혔다).
#[test]
fn c_family_conditional_directives_fold() {
    let header = "#ifndef A_H\n#define A_H\nint f(void);\nint g(void);\n#endif\n";
    for lang in ["c", "cpp"] {
        let folds = for_language(lang).unwrap().fold_lines(header);
        assert!(folds.contains(&(0, 4)), "{lang}: {folds:?}");
    }
    let cs = "class A {\n#if DEBUG\n  int x;\n  int y;\n#endif\n}\n";
    let folds = for_language("csharp").unwrap().fold_lines(cs);
    assert!(folds.contains(&(1, 4)), "C#: {folds:?}");
    // `#` 주석 언어의 주석은 지시어가 아니다
    let py = "# if x\na = 1\nb = 2\nc = 3\n# endif\n";
    assert!(!for_language("python").unwrap().fold_lines(py).contains(&(0, 4)));
}

/// 측정(무시 시험): 편집기 길(`highlight_names` — 숫자 보강·여러 줄 문자열·C++ 보정·호출 어림·문서 주석)과 엔진만(`highlight`)의 차이.
/// `cargo test -p lumi-highlight --release --test audit measure_editor_path -- --ignored --nocapture`
#[test]
#[ignore]
fn measure_editor_path() {
    for lang in ["c", "cpp", "csharp", "kotlin", "pascal", "sql"] {
        let def = for_language(lang).unwrap();
        let unit = def.sample().to_owned() + "\n";
        let mut code = String::new();
        while code.len() < 1 << 20 {
            code.push_str(&unit);
        }
        let t = std::time::Instant::now();
        let a = def.highlight(&code).len();
        let base = t.elapsed();
        let t = std::time::Instant::now();
        let b = def.highlight_names(&code, usize::MAX).len();
        let full = t.elapsed();
        println!("{lang:8} {} KB: 엔진 {base:?} ({a} 토큰) / 편집기 길 {full:?} ({b} 토큰)", code.len() / 1024);
    }
}

/// SQL: 들여쓰지 않은 여러 줄 문장도 문장 첫 줄 ~ `;` 줄로 접힌다(주석·문자열 안 `;` 는 세지 않는다).
#[test]
fn sql_statements_fold() {
    let code = "-- head\nSELECT a,\n  'x;y'\nFROM t\nWHERE a = 1;\nINSERT INTO t VALUES (1);\nUPDATE t\nSET a = 2\nWHERE b = 3;\n";
    let folds = for_language("sql").unwrap().fold_lines(code);
    assert!(folds.contains(&(1, 4)), "{folds:?}");
    assert!(folds.contains(&(6, 8)), "{folds:?}");
    assert!(!folds.iter().any(|f| f.0 == 5), "한 줄 문장은 접지 않는다 {folds:?}");
}
