//! 대표 언어 골든: 정해 둔 글 조각이 기대한 종류로 칠해지는가.

use lumi_highlight::TokenKind::{self, *};

/// `code` 를 `lang` 으로 강조해 `(글, 종류)` 목록으로.
fn tokens(lang: &str, code: &str) -> Vec<(std::string::String, TokenKind)> {
    lumi_highlight::highlight(lang, code)
        .unwrap_or_else(|| panic!("{lang}: 정의 없음"))
        .into_iter()
        .map(|(r, k)| (code[r].to_owned(), k))
        .collect()
}

/// `want` 의 (글, 종류) 가 모두 결과에 있다(차례대로).
#[track_caller]
fn expect(lang: &str, code: &str, want: &[(&str, TokenKind)]) {
    let got = tokens(lang, code);
    let mut it = got.iter();
    for (text, kind) in want {
        assert!(
            it.any(|(t, k)| t == text && k == kind),
            "{lang}: {text:?} 가 {kind:?} 로 (차례대로) 칠해져야 한다\n결과: {got:?}"
        );
    }
}

/// 이 글은 어느 종류로도 칠해지지 않는다.
#[track_caller]
fn plain(lang: &str, code: &str, text: &str) {
    let got = tokens(lang, code);
    assert!(!got.iter().any(|(t, _)| t.contains(text)), "{lang}: {text:?} 는 보통 글\n결과: {got:?}");
}

#[test]
fn python() {
    let code = "def greet(name):\n    \"\"\"doc\nstring\"\"\"\n    return 'hi' + name  # comment\nx = 0x1F + 42\n";
    expect(
        "python",
        code,
        &[
            ("def", ReservedWord),
            // `def` 가 연 Method 범위: 앞 공백까지 MethodName(델파이와 같음)
            (" greet", MethodName),
            ("\"\"\"doc", Comment),
            ("string\"\"\"", Comment),
            ("return", ReservedWord),
            ("'hi'", String),
            ("+", Symbol),
            ("# comment", Comment),
            ("42", Number),
        ],
    );
    plain("python", code, "name)");
}

#[test]
fn rust() {
    let code = "/// doc\nfn main() {\n    let s = \"a\\\"b\"; // c\n    /* multi\n line */ let n = 10;\n}\n";
    expect(
        "rust",
        code,
        &[("/// doc", Comment), ("fn", ReservedWord), ("let", ReservedWord), ("\"a", String), ("\\\"", Character), ("b\"", String), ("// c", Comment), ("/* multi", Comment), (" line */", Comment), ("10", Number)],
    );
}

#[test]
fn go() {
    let code = "package main\n\nimport \"fmt\"\n\nfunc main() {\n\tfmt.Println(`raw`) // hi\n}\n";
    expect("go", code, &[("package", ReservedWord), ("import", ReservedWord), ("\"fmt\"", String), ("func", ReservedWord), ("// hi", Comment)]);
    // 델파이 Go 정의에는 백틱 문자열 규칙이 없다(정의 그대로)
    plain("go", code, "`raw`");
}

#[test]
fn csharp() {
    let code = "using System;\n// line\npublic class A { public int X = 5; string s = @\"v\"; }\n";
    expect("cs", code, &[("using", ReservedWord), ("// line", Comment), ("public", ReservedWord), ("class", ReservedWord), ("5", Number)]);
}

#[test]
fn sql_dialects() {
    let code = "SELECT id, 'x' FROM t -- c\nWHERE n = 1;\n/* block */\n";
    for lang in ["sql", "postgresql", "mysql", "tsql", "plsql", "sqlite"] {
        expect(lang, code, &[("SELECT", ReservedWord), ("'x'", String), ("FROM", ReservedWord), ("-- c", Comment), ("WHERE", ReservedWord), ("/* block */", Comment)]);
    }
    // 대소문자 무시 범위
    expect("sql", "select 1 from dual", &[("select", ReservedWord), ("from", ReservedWord)]);
}

#[test]
fn yaml_collects_keys_from_the_text() {
    let code = "name: lumi\nlist:\n  - item # c\nquoted: \"a: b\"\n";
    expect("yaml", code, &[("name:", ReservedWord), ("list:", ReservedWord), ("# c", Comment), ("quoted:", ReservedWord)]);
    let got = tokens("yaml", code);
    assert!(got.iter().any(|(t, k)| t == "\"a: b\"" && *k == String), "{got:?}");
    assert!(!got.iter().any(|(t, _)| t == "a:"), "따옴표 안 키는 모으지 않는다: {got:?}");
}

#[test]
fn bash() {
    let code = "#!/bin/bash\nif [ -f x ]; then\n  echo \"hi $USER\" # c\nfi\n";
    expect("sh", code, &[("if", ReservedWord), ("then", ReservedWord), ("echo", Method), ("# c", Comment), ("fi", ReservedWord)]);
}

#[test]
fn powershell() {
    let code = "# c\nfunction Get-X { param($a) Write-Host \"v\" }\n<# block\n#>\n";
    expect("ps1", code, &[("# c", Comment), ("function", ReservedWord), ("\"v\"", String), ("<# block", Comment), ("#>", Comment)]);
}

#[test]
fn pascal() {
    let code = "unit U;\n{ comment }\nprocedure P;\nbegin\n  // line\n  S := 'it''s' + #13;\n  X := $FF;\nend;\n";
    expect(
        "pascal",
        code,
        // `procedure` 는 키워드(정의의 `Method` 낱말 목록이 키워드뿐이면 `ReservedWord` — 이름과 다른 색), 이름은 MethodName
        &[("unit", ReservedWord), ("{ comment }", Comment), ("procedure", ReservedWord), (" P", MethodName), ("begin", ReservedWord), ("// line", Comment), ("end", ReservedWord)],
    );
    let got = tokens("pascal", code);
    assert!(got.iter().any(|(t, k)| t.contains("$FF") && *k == HexNumber), "{got:?}");
}

#[test]
fn markdown() {
    let code = "# Title\n\nSome **bold** text and `code`.\n";
    let got = tokens("md", code);
    assert!(!got.is_empty(), "{got:?}");
    assert!(got.iter().any(|(t, _)| t.contains("Title")), "{got:?}");
}

#[test]
fn html_with_scripts_embeds_javascript_and_css() {
    let code = "<html>\n<!-- c -->\n<script>\nvar x = \"s\"; // js\n</script>\n<style>\nbody { color: red; }\n</style>\n</html>\n";
    let got = tokens("html", code);
    assert!(got.iter().any(|(t, k)| t == "<!-- c -->" && *k == Comment), "{got:?}");
    assert!(got.iter().any(|(t, k)| t == "var" && *k == ReservedWord), "JS 낱말: {got:?}");
    assert!(got.iter().any(|(t, k)| t == "// js" && *k == Comment), "JS 주석: {got:?}");
}

#[test]
fn multiline_state_carries_and_crlf() {
    let code = "/* a\r\nb */ int x;\r\n";
    expect("c", code, &[("/* a", Comment), ("b */", Comment), ("int", ReservedWord)]);
    // 한글이 섞여도 바이트 경계를 지킨다
    let code = "// 한글 주석\nint 변수 = 1; /* 끝 */\n";
    expect("c", code, &[("// 한글 주석", Comment), ("int", ReservedWord), ("1", Number), ("/* 끝 */", Comment)]);
}

#[test]
fn limit_stops_after_a_line() {
    let def = lumi_highlight::definition("C").unwrap();
    let code = "int a;\nint b;\nint c;\n";
    let all = def.highlight(code);
    let first = def.highlight_limited(code, 3);
    assert!(first.len() < all.len());
    assert!(first.iter().all(|(r, _)| r.end <= 6));
}

#[test]
fn highlight_line_makefile_targets_and_log_levels() {
    // Makefile: `대상:` 줄 전체가 MethodName, `.PHONY:` 같은 특수 대상은 Method(정규식 차례대로 처음 것)
    let code = "all: build\n.PHONY: all\n\tgcc -o x x.c # c\n";
    let got = tokens("makefile", code);
    assert!(got.iter().any(|(t, k)| t == "all: build" && *k == MethodName), "{got:?}");
    assert!(got.iter().any(|(t, k)| t == ".PHONY: all" && *k == Method), "{got:?}");
    // 로그: error·warning 줄은 색 항목(빨강/노랑 바탕) — 종류는 그대로, 줄 표시로 준다
    let def = lumi_highlight::definition("Log file").unwrap();
    let log = "2022-01-06 08:32:34 OK fine\n2022-01-06 08:32:48 ERROR boom\nWarning: low\n";
    let marks = def.line_marks(log);
    assert_eq!(marks.iter().map(|m| m.line).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(marks[0].background, Some([255, 0, 0]));
    assert_eq!(marks[1].background, Some([255, 255, 0]));
    assert_eq!(&log[marks[0].range.clone()], "2022-01-06 08:32:48 ERROR boom");
    assert!(marks.iter().all(|m| m.kind.is_none()));
    assert!(lumi_highlight::definition("C").unwrap().line_marks(log).is_empty());
}
