//! 내장 정의 125개 전부: 읽기·예제 강조·스키마 덮기, 별칭 표.

use std::collections::BTreeSet;

use lumi_highlight::{Json, TokenKind};

fn source_json(name: &str) -> Json {
    let bytes = lumi_highlight::builtin_source(name).expect("내장 정의");
    lumi_highlight::parse_json(&lumi_highlight::decode(&bytes)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[test]
fn all_125_definitions_load_and_highlight_their_samples() {
    let names: Vec<&str> = lumi_highlight::builtin_names().collect();
    assert_eq!(names.len(), 125, "델파이 TextEditor 정의 125개");
    for name in names {
        let def = lumi_highlight::definition(name).unwrap_or_else(|| panic!("{name}: 읽기 실패"));
        let sample = def.sample().to_owned();
        assert!(!sample.is_empty(), "{name}: 예제 없음");
        let spans = def.highlight(&sample);
        // 범위는 차례대로·겹치지 않고·글자 경계
        let mut last = 0;
        for (r, k) in &spans {
            assert!(r.start >= last && r.start < r.end && r.end <= sample.len(), "{name}: 범위 {r:?}");
            assert!(sample.is_char_boundary(r.start) && sample.is_char_boundary(r.end), "{name}");
            assert_ne!(*k, TokenKind::Plain);
            last = r.end;
        }
        if def.has_rules() {
            assert!(!spans.is_empty(), "{name}: 예제에 색이 하나도 없다");
        }
    }
}

#[test]
fn only_text_simple_has_no_rules() {
    let without: Vec<&str> = lumi_highlight::builtin_names()
        .filter(|n| !lumi_highlight::definition(n).unwrap().has_rules())
        .collect();
    assert_eq!(without, ["Text Simple"]);
}

/// 엔진이 읽는 키와 일부러 읽지 않는 키(접기·짝 맞춤·완성 등 강조 밖, 델파이 임포터도 읽지 않는
/// 속성)를 합친 목록. 125개 파일에 이 밖의 키가 나오면 실패한다 — 새 키를 놓치지 않게.
#[test]
fn schema_keys_are_all_known() {
    // 강조 밖(접기·짝 맞춤·완성·완성 그림): 엔진이 읽지 않는다
    const TOP: &[&str] =
        &["Highlighter", "CodeFolding", "MatchingPair", "CompletionProposal", "HighlightLine", "KeywordImages"];
    const HIGHLIGHTER: &[&str] =
        &["Sample", "MainRules", "Editor", "ExcludedWordBreakCharacters", "MultiHighlighter", "DeferIncludes", "YAML"];
    const RANGE: &[&str] = &[
        "Name", "Type", "Attributes", "TokenRange", "Properties", "SubRules", "AllowedCharacters", "Delimiters",
        "CaseSensitive", "File", "IncludeRange", "ElementPrefix", "Comment",
    ];
    const PROPS: &[&str] = &[
        "CloseOnAnyTerm", "CloseOnEndOfLine", "CloseOnTerm", "CloseParent", "CloseRequired", "HereDocument",
        "OpenBeginningOfLine", "OpenEndOfLine", "SkipWhitespace", "SkipWhitespaceOnce", "UseDelimitersForText",
        "AlternativeClose",
        // 델파이 임포터도 읽지 않는다(데이터에만 있음)
        "NestedComments", "HighlightMethodCalls",
    ];
    const TOKEN_RANGE: &[&str] = &["Open", "Close", "OpenBreakType", "CloseBreakType"];
    const ATTRS: &[&str] = &["Element", "EscapeChar", "ParentBackground", "ParentForeground"];
    const SUB: &[&str] = &["Range", "KeyList", "Set"];
    const KEYLIST: &[&str] = &["Type", "Words", "Attributes", "Name", "CaseSensitive", "Comment"];
    const SET: &[&str] = &["Type", "Symbols", "Attributes"];

    fn check(obj: &Json, allowed: &[&str], what: &str, file: &str, bad: &mut BTreeSet<String>) {
        for (k, _) in obj.entries() {
            if !allowed.contains(&k.as_str()) {
                bad.insert(format!("{file}: {what}.{k}"));
            }
        }
    }
    fn walk(r: &Json, file: &str, bad: &mut BTreeSet<String>) {
        check(r, RANGE, "Range", file, bad);
        check(r.at("Properties"), PROPS, "Properties", file, bad);
        check(r.at("TokenRange"), TOKEN_RANGE, "TokenRange", file, bad);
        check(r.at("Attributes"), ATTRS, "Attributes", file, bad);
        let sub = r.at("SubRules");
        check(sub, SUB, "SubRules", file, bad);
        for x in sub.at("Range").items() {
            walk(x, file, bad);
        }
        for x in sub.at("KeyList").items() {
            check(x, KEYLIST, "KeyList", file, bad);
            check(x.at("Attributes"), ATTRS, "Attributes", file, bad);
        }
        for x in sub.at("Set").items() {
            check(x, SET, "Set", file, bad);
            check(x.at("Attributes"), ATTRS, "Attributes", file, bad);
        }
    }

    let mut bad = BTreeSet::new();
    let mut elements = BTreeSet::new();
    for name in lumi_highlight::builtin_names() {
        let doc = source_json(name);
        check(&doc, TOP, "", name, &mut bad);
        check(doc.at("Highlighter"), HIGHLIGHTER, "Highlighter", name, &mut bad);
        let main = doc.at("Highlighter").at("MainRules");
        walk(main, name, &mut bad);
        collect_elements(main, &mut elements);
    }
    assert!(bad.is_empty(), "모르는 키: {bad:#?}");
    // 모든 요소 이름이 종류로 풀린다(접두어 `code…` 포함), `Editor` 만 보통 글
    for e in elements {
        let k = TokenKind::from_element(&e);
        assert!(k != TokenKind::Plain || e.ends_with("Editor"), "모르는 요소 {e}");
    }
}

fn collect_elements(r: &Json, out: &mut BTreeSet<String>) {
    let mut add = |a: &Json| {
        let e = a.at("Element").text();
        if !e.is_empty() {
            out.insert(e);
        }
    };
    add(r.at("Attributes"));
    let sub = r.at("SubRules");
    for x in sub.at("KeyList").items().iter().chain(sub.at("Set").items()) {
        add(x.at("Attributes"));
    }
    for x in sub.at("Range").items() {
        collect_elements(x, out);
    }
}

#[test]
fn every_definition_is_reachable_by_a_name() {
    for name in lumi_highlight::builtin_names() {
        assert_eq!(lumi_highlight::resolve(name), Some(name), "정의 이름 그대로");
        assert_eq!(lumi_highlight::resolve(&name.to_uppercase()), Some(name));
    }
}

#[test]
fn fence_aliases() {
    let cases = [
        ("py", "Python"),
        ("python3", "Python"),
        ("js", "JavaScript"),
        ("c#", "C#"),
        ("cs", "C#"),
        ("cpp", "C++"),
        ("c++", "C++"),
        ("sh", "Bash"),
        ("shell", "Bash"),
        ("yml", "YAML"),
        ("ps1", "PowerShell"),
        ("pwsh", "PowerShell"),
        ("rs", "Rust"),
        ("golang", "Go"),
        ("ts", "TypeScript"),
        ("tsx", "TypeScript"),
        ("pas", "Object Pascal"),
        ("delphi", "Object Pascal"),
        ("dfm", "Delphi Form Module"),
        ("html", "HTML with Scripts"),
        ("sql", "SQL - Standard"),
        ("postgresql", "SQL - PostgreSQL"),
        ("tsql", "SQL - Transact"),
        ("plsql", "SQL - Oracle"),
        ("sqlite", "SQL - SQLite"),
        ("mysql", "SQL - MySQL"),
        ("md", "Markdown"),
        ("{.python title=\"x\"}", "Python"),
        ("language-rust", "Rust"),
        ("sql,ignore", "SQL - Standard"),
        ("Free Pascal", "Free Pascal"),
        (".kt", "Kotlin"),
        ("dockerfile", "Dockerfile"),
        ("bat", "Batch"),
        ("reg", "Registry"),
        ("rtf", "Rich Text Format"),
    ];
    for (lang, want) in cases {
        assert_eq!(lumi_highlight::resolve(lang), Some(want), "{lang}");
    }
    assert_eq!(lumi_highlight::resolve("no-such-language"), None);
    assert_eq!(lumi_highlight::resolve(""), None);
    assert_eq!(lumi_highlight::resolve_path("src/main.rs"), Some("Rust"));
    assert_eq!(lumi_highlight::resolve_path("C:\\x\\Unit1.PAS"), Some("Object Pascal"));
    assert_eq!(lumi_highlight::resolve_path("Dockerfile"), Some("Dockerfile"));
    assert_eq!(lumi_highlight::resolve_path("CMakeLists.txt"), Some("CMake"));
}

/// Markdown.json 이 쓰던 펜스 별칭(```` ```csharp ```` 등 99개)이 모두 같은 정의로 풀린다.
#[test]
fn markdown_definition_fence_aliases_resolve_the_same() {
    let doc = source_json("Markdown");
    let mut pairs = Vec::new();
    fn walk(r: &Json, out: &mut Vec<(String, String)>) {
        for x in r.at("SubRules").at("Range").items() {
            let open = x.at("TokenRange").at("Open").text();
            if let Some(file) = x.at("SubRules").at("Range").items().iter().map(|y| y.at("File").text()).find(|f| !f.is_empty())
                && let Some(lang) = open.strip_prefix("```")
            {
                out.push((lang.to_owned(), file));
            }
            walk(x, out);
        }
    }
    walk(doc.at("Highlighter").at("MainRules"), &mut pairs);
    assert!(pairs.len() >= 90, "{}", pairs.len());
    for (lang, file) in pairs {
        assert_eq!(lumi_highlight::resolve(&lang), Some(file.as_str()), "```{lang}");
    }
}

#[test]
fn definitions_are_read_from_the_defs_folder() {
    // 디버그 빌드(시험)는 폴더를 주지 않으면 이 크레이트의 defs/ — 앱은 설치 폴더 resources\highlight 를 준다
    assert!(lumi_highlight::defs_dir().is_some_and(|d| d.ends_with("defs")));
    assert_eq!(lumi_highlight::builtin_names().count(), 125);
    assert!(lumi_highlight::defs_size() > 1_500_000);
}

#[test]
fn custom_definition_from_bytes() {
    let json = br#"{"Highlighter":{"MainRules":{"Attributes":{"Element":"Editor"},
        "SubRules":{"KeyList":[{"Type":"ReservedWord","Words":["foo"],"Attributes":{"Element":"ReservedWord"}}]}}}}"#;
    let def = lumi_highlight::Definition::from_bytes("Mine", json).unwrap();
    assert_eq!(def.highlight("x foo FOO bar"), vec![(2..5, TokenKind::ReservedWord), (6..9, TokenKind::ReservedWord)]);
    assert!(lumi_highlight::Definition::from_bytes("Bad", b"{").is_err());
    assert!(matches!(
        lumi_highlight::Definition::from_bytes("NoRules", b"{}"),
        Err(lumi_highlight::LoadError::NoRules)
    ));
}
