//! 미리보기 코드 블록 구문 색 — tree-sitter 문법이 없는 언어는 `lumi-highlight`(델파이 TextEditor
//! 강조 정의 125종)로 칠한다(docs/59). 연결 코드는 공용 크레이트 `lumi-code-highlight`(docs/59 11절)에 있고, 여기에는
//! MDStudio 가 고른 문법 묶음(`Cargo.toml` 의 `gpui-kit` 기능 — 워크스페이스 공통 + MDStudio 18종)에 기대는 시험만 남았다.

/// 문법 없는 언어의 대체 강조기. 창 없이 강조기를 쓰는 시험도 이것 하나를 부른다.
pub(crate) use lumi_code_highlight::install;

/// 코드 탭 구문 강조 전수 점검·재발 방지 시험(시험 전용).
#[cfg(test)]
#[path = "code_audit.rs"]
mod audit;

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use gpui_kit::component::highlighter::{LanguageRegistry, code_block_fallback_styles};

    fn color_of(theme: &gpui_kit::component::highlighter::HighlightTheme, name: &str) -> Option<gpui_kit::Hsla> {
        theme.style(name).and_then(|s| s.color)
    }

    #[test]
    fn fallback_paints_languages_without_a_grammar_with_theme_colors() {
        super::install();
        for mode in lumi_theme::Mode::ALL {
            let theme = lumi_theme::highlight_theme(mode).unwrap();
            // C# 는 tree-sitter 문법이 없다(MDStudio Cargo.toml 이 뺐다)
            assert!(LanguageRegistry::singleton().language("csharp").is_none());
            let code = "// note\npublic class A { string s = \"x\"; int n = 5; }\n";
            let styles = code_block_fallback_styles("csharp", code, &theme).expect("C# 대체 강조");
            let at = |text: &str| {
                let start = code.find(text).unwrap();
                styles
                    .iter()
                    .find(|(r, _)| r.start <= start && start + text.len() <= r.end)
                    .and_then(|(_, s)| s.color)
            };
            assert_eq!(at("// note"), color_of(&theme, "comment"), "{mode:?}");
            assert_eq!(at("public"), color_of(&theme, "keyword"), "{mode:?}");
            assert_eq!(at("\"x\""), color_of(&theme, "string"), "{mode:?}");
            assert_eq!(at("5"), color_of(&theme, "number"), "{mode:?}");
            assert!(at("A {").is_none(), "식별자는 보통 글");
        }
    }

    /// MDStudio 가 켠 문법 18종이 모두 링크됐고 강조 쿼리가 그 문법으로 컴파일된다(깨진 쿼리는 색이 하나도 없다).
    #[test]
    fn every_static_grammar_is_linked_and_paints() {
        use gpui_kit::component::highlighter::SyntaxHighlighter;
        super::install();
        let theme = lumi_theme::highlight_theme(lumi_theme::Mode::ALL[0]).unwrap();
        for (lang, code) in [
            ("bash", "# c\necho \"hi\"\n"),
            ("c", "// c\nint main(void) { return 0; }\n"),
            ("css", "/* c */\na { color: red; }\n"),
            ("diff", "--- a\n+++ b\n@@ -1 +1 @@\n-x\n+y\n"),
            ("go", "// c\npackage main\nfunc f() int { return 1 }\n"),
            ("html", "<!-- c -->\n<p class=\"a\">x</p>\n"),
            ("java", "// c\nclass A { int n = 1; }\n"),
            ("lua", "-- c\nlocal x = 1\n"),
            ("python", "# c\ndef f():\n    return 1\n"),
            ("rust", "// c\nfn f() -> u8 { 1 }\n"),
            ("sql", "-- c\nSELECT 1 FROM t;\n"),
            ("toml", "# c\na = \"b\"\n"),
            ("tsx", "// c\nconst a = <p>x</p>;\n"),
            ("typescript", "// c\nconst a: number = 1;\n"),
            ("xml", "<!-- c -->\n<a b=\"1\">x</a>\n"),
            ("dtd", "<!ELEMENT a (#PCDATA)>\n"),
            ("yaml", "# c\na: \"b\"\n"),
            ("zig", "// c\nconst x = 1;\n"),
        ] {
            assert!(LanguageRegistry::singleton().language(lang).is_some_and(|c| c.has_grammar()), "{lang}: 문법이 링크되지 않았다");
            let rope = gpui_kit::component::input::Rope::from(code);
            let mut h = SyntaxHighlighter::new(lang);
            h.update(None, &rope, None);
            assert!(h.styles(&(0..code.len()), &*theme).iter().any(|(_, s)| s.color.is_some()), "{lang}: 색이 없다");
        }
    }

    /// 코드 탭(`doc_kind.rs`)의 Rust 문서 주석(`//!`·`///`)은 테마의 문서 주석 색을 받는다 — 보통 주석 색으로 떨어지지 않는다.
    #[test]
    fn rust_doc_comments_get_the_doc_comment_color() {
        super::install();
        use gpui_kit::component::highlighter::SyntaxHighlighter;
        let code = "//! 모듈 문서
/// 항목 문서
// 보통 주석
fn a() {}
";
        let rope = gpui_kit::component::input::Rope::from(code);
        let mut h = SyntaxHighlighter::new("rust");
        h.update(None, &rope, None);
        for mode in lumi_theme::Mode::ALL {
            let theme = lumi_theme::highlight_theme(mode).unwrap();
            let want = lumi_theme::tokens(mode).syntax.doc_comment.color;
            let styles = h.styles(&(0..code.len()), &*theme);
            let at = |text: &str| {
                let start = code.find(text).unwrap();
                styles.iter().find(|(r, _)| r.start <= start && start < r.end).and_then(|(_, s)| s.color)
            };
            assert_eq!(at("//! 모듈"), Some(want.into()), "{mode:?} //!");
            assert_eq!(at("/// 항목"), Some(want.into()), "{mode:?} ///");
            assert_eq!(at("// 보통"), color_of(&theme, "comment"), "{mode:?} //");
        }
    }

    #[test]
    fn every_builtin_definition_reaches_the_preview() {
        super::install();
        let theme = lumi_theme::highlight_theme(lumi_theme::Mode::Dark).unwrap();
        for name in lumi_highlight::builtin_names() {
            let def = lumi_highlight::definition(name).unwrap();
            let styles = code_block_fallback_styles(name, def.sample(), &theme).expect(name);
            if def.has_rules() {
                assert!(!styles.is_empty(), "{name}: 예제에 색이 없다");
            }
        }
        assert!(code_block_fallback_styles("no-such-language", "x", &theme).is_none());
    }

    /// `needle` 첫 글자의 색 — 앱에 문법이 있는 언어는 포크 강조기(코드 탭·울타리 블록), 없는 언어는 강조 정의(대체 강조기).
    fn color_at(lang: &str, code: &str, needle: &str, theme: &gpui_kit::component::highlighter::HighlightTheme) -> Option<gpui_kit::Hsla> {
        use gpui_kit::component::highlighter::SyntaxHighlighter;
        let start = code.find(needle).unwrap_or_else(|| panic!("{lang}: {needle:?}"));
        let styles = if LanguageRegistry::singleton().language(lang).is_some() {
            let rope = gpui_kit::component::input::Rope::from(code);
            let mut h = SyntaxHighlighter::new(lang);
            h.update(None, &rope, None);
            h.styles(&(0..code.len()), theme)
        } else {
            code_block_fallback_styles(lang, code, theme).unwrap_or_else(|| panic!("{lang}: 강조 정의 없음"))
        };
        styles.iter().find(|(r, _)| r.start <= start && start < r.end).and_then(|(_, s)| s.color)
    }

    /// 같은 뜻의 토큰은 언어·강조 길(포크 tree-sitter / 강조 정의)과 상관없이 같은 테마 색이다(2026-11-12 사용자 지적 「언어별로 주석의
    /// 색이 모두 다르다」). (언어, 코드, [(글, 테마 이름)]).
    #[test]
    fn same_meaning_gets_the_same_color_in_every_language() {
        super::install();
        let cases: &[(&str, &str, &[(&str, &str)])] = &[
            ("rust", "// c\n/// d\nfn main() { let s = \"x\"; let n = 5; }\n", &[("// c", "comment"), ("/// d", "comment.doc"), ("fn", "keyword"), ("\"x\"", "string"), ("5", "number")]),
            ("javascript", "// c\n/** d */\nfunction f() { const s = \"x\"; return 5; }\n", &[("// c", "comment"), ("/** d", "comment.doc"), ("function", "keyword"), ("\"x\"", "string"), ("5", "number")]),
            ("typescript", "// c\n/** d */\nfunction f(): number { return 5; }\n", &[("// c", "comment"), ("/** d", "comment.doc"), ("function", "keyword"), ("5", "number")]),
            ("python", "# c\ndef f():\n    \"\"\"d\"\"\"\n    return \"x\" + 5\n", &[("# c", "comment"), ("\"\"\"d", "comment.doc"), ("def", "keyword"), ("\"x\"", "string"), ("5", "number")]),
            ("java", "// c\n/** d */\nclass A { void f() { String s = \"x\"; int n = 5; } }\n", &[("// c", "comment"), ("/** d", "comment.doc"), ("class", "keyword"), ("void", "keyword"), ("\"x\"", "string"), ("5", "number")]),
            ("go", "// c\nfunc main() { s := \"x\"; n := 5 }\n", &[("// c", "comment"), ("func", "keyword"), ("\"x\"", "string"), ("5", "number")]),
            ("lua", "-- c\nlocal s = \"x\"\nreturn 5\n", &[("-- c", "comment"), ("local", "keyword"), ("\"x\"", "string"), ("5", "number")]),
            ("zig", "// c\n/// d\nconst s = \"x\";\n", &[("// c", "comment"), ("/// d", "comment.doc"), ("const", "keyword"), ("\"x\"", "string")]),
            ("bash", "# c\nif [ 5 ]; then echo \"x\"; fi\n", &[("# c", "comment"), ("if", "keyword"), ("\"x\"", "string")]),
            ("html", "<!-- c -->\n<div class=\"x\">t</div>\n", &[("<!-- c", "comment"), ("div", "keyword"), ("x\">", "string")]),
            ("css", "/* c */\n.a { width: 5px; }\n", &[("/* c", "comment"), ("5", "number")]),
            ("yaml", "# c\na: \"x\"\nn: 5\n", &[("# c", "comment"), ("a:", "property"), ("\"x\"", "string"), ("5", "number")]),
            ("toml", "# c\na = \"x\"\nn = 5\n", &[("# c", "comment"), ("a =", "property"), ("\"x\"", "string"), ("5", "number")]),
            ("json", "{\"a\": \"x\", \"n\": 5}\n", &[("\"a\"", "property"), ("\"x\"", "string"), ("5", "number")]),
            // 문법 없는 언어(강조 정의)
            ("pascal", "// c\n/// d\n{ b }\nprocedure P;\nbegin\n  S := 'x' + 5;\nend;\n", &[("// c", "comment"), ("/// d", "comment.doc"), ("{ b }", "comment"), ("procedure", "keyword"), ("begin", "keyword"), ("'x'", "string"), ("5", "number")]),
            ("c", "// c\n/** d */\nint main(void) { return 5; }\n", &[("// c", "comment"), ("/** d", "comment.doc"), ("int", "keyword"), ("return", "keyword"), ("5", "number")]),
            ("csharp", "// c\n/// d\npublic class A { string s = \"x\"; int n = 5; }\n", &[("// c", "comment"), ("/// d", "comment.doc"), ("public", "keyword"), ("\"x\"", "string"), ("5", "number")]),
            ("sql", "-- c\n/* b */\nselect 'x', 5 from t where a = 1 and b <> 2;\n", &[("-- c", "comment"), ("/* b", "comment"), ("select", "keyword"), ("and", "keyword"), ("'x'", "string"), ("5", "number"), ("<>", "operator")]),
            ("xml", "<!-- c -->\n<a b=\"x\">t</a>\n", &[("<!-- c", "comment"), ("a b", "keyword"), ("x\">", "string")]),
            ("bat", "REM c\n:: d\nset A=1\n", &[("REM c", "comment"), (":: d", "comment"), ("set", "keyword"), ("1", "number")]),
        ];
        for mode in lumi_theme::Mode::ALL {
            let theme = lumi_theme::highlight_theme(mode).unwrap();
            for (lang, code, want) in cases {
                for (needle, name) in *want {
                    assert_eq!(color_at(lang, code, needle, &theme), color_of(&theme, name), "{mode:?} {lang}: {needle:?} → {name}");
                }
            }
        }
    }

    /// 델파이·C#·VB 의 XML 문서 주석(`/// <summary>글</summary>`): 태그·속성 이름·값은 본문과 다른 색, 본문은 문서 주석 색 그대로
    /// (2026-11-12 사용자 요청 「삼중 주석 내의 하이라이터 개선」). 태그 = HTML·XML 태그와 같은 `tag`(키워드 색), 속성 = `attribute`, 값 = `string`.
    #[test]
    fn xml_doc_comment_tags_get_their_own_colors() {
        super::install();
        let cases = [
            ("pascal", "    /// <summary>같은 줄의 연락처 메일 주소. 비면 놓지 않는다.</summary>\n    /// <param name=\"A\">값 a < b</param>\nprocedure P(A: string);\n"),
            ("csharp", "/// <summary>같은 줄의 연락처 메일 주소. 비면 놓지 않는다.</summary>\n/// <param name=\"A\">값 a < b</param>\nvoid P(string A) {}\n"),
            ("vb", "''' <summary>같은 줄의 연락처 메일 주소. 비면 놓지 않는다.</summary>\n''' <param name=\"A\">값 a < b</param>\nSub P(A As String)\n"),
        ];
        for mode in lumi_theme::Mode::ALL {
            let theme = lumi_theme::highlight_theme(mode).unwrap();
            let syntax = lumi_theme::tokens(mode).syntax;
            // 주석 계열 색만 쓴다(주석이 코드보다 화려하면 안 된다): 본문·값 = 문서 주석 색, 태그·속성 이름 = 보통 주석 색
            let (doc, tag, attr, value) = (
                Some(syntax.doc_comment.color.into()),
                Some(syntax.comment.color.into()),
                Some(syntax.comment.color.into()),
                Some(syntax.doc_comment.color.into()),
            );
            for loud in [syntax.keyword.color, syntax.string.color, syntax.attribute.color] {
                assert_ne!(tag, Some(loud.into()), "{mode:?}: 태그에 코드 색을 쓰지 않는다");
            }
            for (lang, code) in cases {
                let at = |needle: &str| color_at(lang, code, needle, &theme);
                assert_eq!(at("같은 줄"), doc, "{mode:?} {lang}: 본문");
                assert_eq!(at("값 a"), doc, "{mode:?} {lang}: 본문");
                assert_eq!(at("< b"), doc, "{mode:?} {lang}: 본문의 꺾쇠");
                assert_eq!(at("<summary>"), tag, "{mode:?} {lang}: <");
                assert_eq!(at("summary>같은"), tag, "{mode:?} {lang}: 태그 이름");
                assert_eq!(at("</summary>"), tag, "{mode:?} {lang}: 닫는 태그");
                assert_eq!(at("name="), attr, "{mode:?} {lang}: 속성 이름");
                assert_eq!(at("\"A\""), value, "{mode:?} {lang}: 속성 값");
            }
        }
    }

    /// 델파이: `procedure`·`function` 키워드와 그 이름·호출은 다른 색(2026-11-12 사용자 지적 「키워드와 함수명의 색이 같다」).
    #[test]
    fn delphi_keywords_and_function_names_differ() {
        super::install();
        let code = "procedure TFoo.Run(const A: string);\nbegin\n  WriteLn(A);\nend;\nfunction Get: Integer;\nconstructor TFoo.Create;\n";
        for mode in lumi_theme::Mode::ALL {
            let theme = lumi_theme::highlight_theme(mode).unwrap();
            let (keyword, function) = (color_of(&theme, "keyword"), color_of(&theme, "function"));
            assert_ne!(keyword, function, "{mode:?}: 테마의 두 색");
            for kw in ["procedure", "function", "constructor", "begin", "const"] {
                assert_eq!(color_at("pascal", code, kw, &theme), keyword, "{mode:?} {kw}");
            }
            for name in ["TFoo.Run", "WriteLn", "Get", "TFoo.Create"] {
                assert_eq!(color_at("pascal", code, name, &theme), function, "{mode:?} {name}");
            }
            // 매개변수·변수는 보통 글
            assert_eq!(color_at("pascal", code, "A);", &theme), None, "{mode:?}");
        }
    }
}
