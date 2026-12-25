//! 경로 → 강조 길(tree-sitter 문법 / `lumi-highlight` 강조 정의 / 안 칠함). 앱의 문서 종류(MDStudio `DocKind` 등)와 떼어 둔다 —
//! 앱은 이 표 위에 「어떤 파일을 열지·마크다운인지」만 얹는다.

use std::path::Path;

use gpui_kit::component::highlighter::LanguageRegistry;

/// 파일을 칠하는 길.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// 포크 tree-sitter 강조기(편집기 언어 이름) — 앱에 그 문법이 들어 있다.
    TreeSitter(&'static str),
    /// `lumi-highlight` 강조 정의(정의 이름) — [`crate::attach_whole`]·[`crate::attach_folds`] 로 칠하고 접는다.
    Definition(&'static str),
    /// 칠하지 않는다.
    Plain,
}

/// 확장자(소문자, 점 없음) → 포크 tree-sitter 언어 이름. 앱에 그 문법이 들어 있는지는 따로 묻는다([`route`]).
pub fn tree_sitter_language(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "js" | "mjs" | "cjs" | "jsx" => "javascript",
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "tsx",
        "json" | "jsonc" | "jsonl" => "json",
        "rs" => "rust",
        "py" | "pyw" => "python",
        "sh" | "bash" | "zsh" => "bash",
        // SCSS·LESS: tree-sitter CSS 가 강조 정의 CSS 보다 낫다(중첩 규칙·`@include` — 정의는 `//` 주석을 키워드, 속성을 문자열로 칠했다,
        // 2026-11-12 전수 점검). 한계: `//` 줄 주석·`$변수` 는 보통 글
        "css" | "scss" | "less" => "css",
        // Vue·Svelte 단일 파일 컴포넌트: HTML 문법(`<script>`·`<style>` 주입까지)으로 — 전에는 강조 없이 열렸다(2026-11-12 전수 점검)
        "html" | "htm" | "xhtml" | "vue" | "svelte" => "html",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        "go" => "go",
        "java" => "java",
        "lua" => "lua",
        "zig" => "zig",
        "diff" | "patch" => "diff",
        _ => return None,
    })
}

/// 강조 정의 이름: tree-sitter 문법은 없지만 강조 정의(`lumi-highlight`, 델파이 편집기 정의 125종)가 아는 파일
/// — 델파이(`.pas`·`.dpr`·`.dpk`·`.dfm`), C·C++·C#, SQL, XML, 배치 파일 … [`crate::attach_whole`] 이 문서 전체를 칠한다.
pub fn definition_for_path(path: &Path) -> Option<&'static str> {
    let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    // 환경 변수 파일(`.env`·`.env.local`·`prod.env`): `키=값`·`#` 주석 — INI 정의로(전에는 강조 없음, 2026-11-12 전수 점검)
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
    if name == ".env" || name.starts_with(".env.") || ext.as_deref() == Some("env") {
        return lumi_highlight::resolve("ini");
    }
    match ext.as_deref() {
        // 델파이 프로젝트 파일은 XML 이다
        Some("dproj" | "groupproj" | "deployproj") => lumi_highlight::resolve("xml"),
        // 델파이 포함 파일
        Some("inc") => lumi_highlight::resolve("pascal"),
        // 헤더는 C++ 로 본다(2026-11-12 사용자 결정): C 헤더도 C++ 정의로 문제없이 칠해지고, C 정의로는 C++ 헤더의 `class`·
        // `template`·`namespace` 가 칠해지지 않는다
        Some("h") => lumi_highlight::resolve("cpp"),
        _ => lumi_highlight::resolve_path(&path.to_string_lossy()),
    }
}

/// 범용 판단: 앱에 문법이 있는 tree-sitter 언어 → 강조 정의 → 안 칠함. 문법을 빼고 빌드한 앱에서는 그 확장자도 강조 정의가
/// 알면 정의로 칠한다. (MDStudio 는 자기 문서 종류 표로 따로 판단한다 — 마크다운·일반 텍스트 구분이 앞선다.)
pub fn route(path: &Path) -> Route {
    let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    if let Some(lang) = ext.as_deref().and_then(tree_sitter_language)
        && LanguageRegistry::singleton().language(lang).is_some()
    {
        return Route::TreeSitter(lang);
    }
    match definition_for_path(path) {
        Some(name) => Route::Definition(name),
        None => Route::Plain,
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn definitions_for_paths() {
        for (name, lang) in [
            ("U.pas", "Object Pascal"),
            ("P.dpr", "Object Pascal"),
            ("P.dpk", "Object Pascal"),
            ("F.dfm", "Delphi Form Module"),
            ("P.dproj", "XML"),
        ] {
            assert_eq!(definition_for_path(Path::new(name)), Some(lang), "{name}");
        }
        assert_eq!(definition_for_path(Path::new("a.inc")), lumi_highlight::resolve("pascal"));
        assert_eq!(definition_for_path(Path::new("a.h")), lumi_highlight::resolve("cpp"));
        assert_eq!(definition_for_path(Path::new(".env.local")), lumi_highlight::resolve("ini"));
        assert_eq!(definition_for_path(Path::new("a.png")), None);
    }

    #[test]
    fn route_prefers_a_compiled_grammar() {
        assert_eq!(tree_sitter_language("scss"), Some("css"));
        assert_eq!(tree_sitter_language("pas"), None);
        // 워크스페이스 공통 문법(JavaScript)은 늘 들어 있다
        assert_eq!(route(Path::new("a.js")), Route::TreeSitter("javascript"));
        assert_eq!(route(Path::new("U.pas")), Route::Definition("Object Pascal"));
        assert_eq!(route(Path::new("a.png")), Route::Plain);
    }
}
