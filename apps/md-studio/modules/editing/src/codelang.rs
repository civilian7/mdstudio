//! 코드가 무슨 언어인지 어림한다. 원본 `LumiMD.CodeLang.MdGuessCodeLanguage`.
//!
//! **모르면 모른다고 답하는 것이 전부다.** 울타리에 틀린 언어를 적으면 엉뚱한 낱말이 키워드 색으로 칠해져 강조가 없는
//! 것보다 나쁘다. 그 언어에만 있는 표식이 있을 때만 이름을 내고, 점수를 매기지 않는다.

/// 모를 때 울타리에 적는 이름(강조를 걸지 않으므로 지금과 똑같이 보인다).
pub const FENCE_PLAIN: &str = "text";

fn has_word(text: &str, word: &str) -> bool {
    let is_id = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut from = 0;
    while let Some(pos) = text[from..].find(word) {
        let at = from + pos;
        let before = text[..at].chars().next_back().is_none_or(|c| !is_id(c));
        let after = text[at + word.len()..].chars().next().is_none_or(|c| !is_id(c));
        if before && after {
            return true;
        }
        from = at + word.len().max(1);
    }
    false
}

/// 언어 이름(모르면 빈 글).
pub fn guess_code_language(text: &str) -> &'static str {
    let t = crate::lines::trim(text);
    if t.is_empty() {
        return "";
    }
    let lower = t.to_lowercase();
    let w = |s: &str| has_word(&lower, s);
    // 셔뱅 — 어림이 아니라 선언이다
    if lower.starts_with("#!") {
        let first = lower.lines().next().unwrap_or("");
        if first.contains("python") {
            return "python";
        }
        if first.contains("bash") || first.contains("/sh") || first.contains("zsh") {
            return "bash";
        }
        if first.contains("node") {
            return "javascript";
        }
        if first.contains("ruby") {
            return "ruby";
        }
        if first.contains("perl") {
            return "perl";
        }
    }
    if lower.starts_with("<?php") {
        return "php";
    }
    if lower.starts_with("<?xml") {
        return "xml";
    }
    if lower.starts_with("<!doctype html") || lower.starts_with("<html") {
        return "html";
    }
    if (lower.starts_with("unit ") || lower.starts_with("program ") || lower.starts_with("library "))
        && (w("interface") || w("implementation") || w("begin") || w("uses"))
    {
        return "pascal";
    }
    if (w("procedure") || w("function")) && w("begin") && w("end") && t.contains(":=") {
        return "pascal";
    }
    if t.contains("#include <") || t.contains("#include \"") {
        if t.contains("std::") || w("class") || w("namespace") || t.contains("template<") || t.contains("template <") {
            return "cpp";
        }
        return "c";
    }
    if t.contains("std::") {
        return "cpp";
    }
    if t.contains("using System") || (w("namespace") && t.contains("public class")) {
        return "csharp";
    }
    if t.contains("import java.") || t.contains("import javax.") || t.contains("public static void main(String") {
        return "java";
    }
    if w("package") && w("func") && (t.contains(":=") || t.contains("func ")) && (t.contains("package main") || t.contains("func main()")) {
        return "go";
    }
    if t.contains("fn main()") || t.contains("let mut ") || t.contains("println!") {
        return "rust";
    }
    if (t.contains("def ") && t.contains(':')) && (w("self") || t.contains("import ") || t.contains("print(")) {
        return "python";
    }
    if t.contains("from ") && t.contains(" import ") {
        return "python";
    }
    if t.contains("$PSVersionTable") || t.contains("Write-Host") || t.contains("Write-Output") || t.contains("Get-ChildItem") {
        return "powershell";
    }
    if w("select") && w("from") {
        return "sql";
    }
    if w("create") && (w("table") || w("index")) {
        return "sql";
    }
    if ((t.starts_with('{') && t.ends_with('}')) || (t.starts_with('[') && t.ends_with(']'))) && t.contains("\":") {
        return "json";
    }
    if t.contains("@media ") || t.contains("!important") {
        return "css";
    }
    if (t.contains("interface ") || t.contains("type ")) && (t.contains(": string") || t.contains(": number") || t.contains(": boolean")) {
        return "typescript";
    }
    if t.contains("console.log(") || t.contains("document.querySelector") {
        return "javascript";
    }
    ""
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decisive_markers_only() {
        assert_eq!(guess_code_language("#!/usr/bin/env python3\nprint(1)"), "python");
        assert_eq!(guess_code_language("#include <vector>\nstd::vector<int> v;"), "cpp");
        assert_eq!(guess_code_language("#include <stdio.h>\nint main(){}"), "c");
        assert_eq!(guess_code_language("fn main() {\n}"), "rust");
        assert_eq!(guess_code_language("SELECT a FROM t"), "sql");
        assert_eq!(guess_code_language("{\"a\": 1}"), "json");
        assert_eq!(guess_code_language("unit Foo;\ninterface\nimplementation\nend."), "pascal");
        assert_eq!(guess_code_language("console.log(1)"), "javascript");
        // 다른 낱말의 일부는 표식이 아니다(selection 의 select)
        assert_eq!(guess_code_language("selection fromage"), "");
        assert_eq!(guess_code_language("그냥 글"), "");
    }
}
