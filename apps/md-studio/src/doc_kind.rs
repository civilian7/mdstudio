//! 문서 종류(2026-11-11 사용자 결정): MDStudio 는 마크다운 편집기다. `.txt` 와 소스코드·설정 파일은 **함께 있는 파일을 열어 고칠 수
//! 있는 손님**으로만 받는다 — 구문 색·찾기·바꾸기·저장까지. 자동 완성·검사·실행·디버깅은 하지 않는다(코드 편집기와 겨루지
//! 않는다). 미리보기·목차·서식/삽입/표 명령은 마크다운 문서에서만 켜진다([`MD_ONLY`], `menu_ctx::md`).
//!
//! 플러그인 파일(`.js`·`.json`, 플러그인 폴더 안)은 따로다 — 같은 코드 편집기에 실행 도구 줄과 JS 편집 보조가 붙는다(`plugin_bench.rs`).

use std::path::Path;

use lumi_shell::{ActionRegistry, RegistryError};

/// 탭이 연 파일의 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DocKind {
    /// 마크다운 문서(새 문서·묶음 문서 포함) — 모든 기능.
    Markdown,
    /// 일반 텍스트(`.txt`·`.log` …) — 꾸밈 없는 편집기.
    Text,
    /// 소스코드·설정 파일 — 구문 색(포크 강조기의 언어 이름).
    Code(&'static str),
}

impl DocKind {
    pub(crate) fn is_markdown(self) -> bool {
        self == DocKind::Markdown
    }

    /// 편집기 언어 이름(일반 텍스트는 강조 없음).
    pub(crate) fn language(self) -> &'static str {
        match self {
            DocKind::Markdown => "markdown",
            DocKind::Text => "text",
            DocKind::Code(lang) => lang,
        }
    }
}

/// 확장자(소문자) → 종류. 모르는 확장자는 `None`(열지 않는다 — 이진 파일일 수 있다). 코드 탭 언어(tree-sitter)는 공용 표
/// `lumi_code_highlight::tree_sitter_language` 를 따른다(그 언어 문법은 `Cargo.toml` 의 `gpui-kit` 기능으로 모두 넣었다).
fn kind_of_ext(ext: &str) -> Option<DocKind> {
    Some(match ext {
        "md" | "markdown" | "mkd" | "mdown" | "textpack" | "textbundle" => DocKind::Markdown,
        "txt" | "text" | "log" | "csv" | "tsv" | "ini" | "cfg" | "conf" | "env" | "properties" | "gitignore" | "gitattributes" | "editorconfig" => DocKind::Text,
        // 문법이 앱에 없는 언어: 텍스트 탭 + 강조 정의([`fallback_language`])로 칠한다. 정의도 없는 `.proto`·`.graphql` 은 강조 없이
        // (그래도 열어 고칠 수는 있다 — `code_audit::UNCOLORED`)
        "c" | "h" | "cpp" | "hpp" | "cc" | "cs" | "kt" | "swift" | "rb" | "php" | "sql" | "xml" | "svg" | "pas" | "dpr" | "dfm" | "bat" | "cmd" | "ps1" | "psm1" | "gradle" | "tex" | "r" | "pl"
        | "dart" | "ex" | "exs" | "hs" | "scala" | "proto" | "graphql" | "cmake" | "mk" => DocKind::Text,
        _ => return lumi_code_highlight::tree_sitter_language(ext).map(DocKind::Code),
    })
}

/// 일반 텍스트 탭의 대체 강조 언어: tree-sitter 문법은 없지만 강조 정의(`lumi-highlight`, 델파이 편집기 정의 125종)가 아는 파일
/// — 델파이(`.pas`·`.dpr`·`.dpk`·`.dfm`), C·C++·C#, SQL, XML, 배치 파일 … `fence_colors::attach_whole` 이 문서 전체를 칠한다.
/// 판단은 공용 `lumi_code_highlight::definition_for_path`(`.env`·델파이 프로젝트·`.inc`·`.h` 예외 포함).
pub(crate) fn fallback_language(path: &Path) -> Option<&'static str> {
    lumi_code_highlight::definition_for_path(path)
}

/// 확장자 없이 이름으로 아는 텍스트 파일.
fn kind_of_name(name: &str) -> Option<DocKind> {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "makefile" | "dockerfile" | "license" | "licence" | "notice" | "authors" | "changelog" | "readme" | "copying" | ".gitignore" | ".gitattributes" | ".editorconfig" | ".env" => Some(DocKind::Text),
        _ => None,
    }
}

/// 이 경로를 탭으로 열 수 있으면 그 종류.
pub(crate) fn openable(path: &Path) -> Option<DocKind> {
    let name = path.file_name()?.to_str()?;
    let known = match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => kind_of_ext(&ext.to_ascii_lowercase()).or_else(|| kind_of_name(name)),
        None => kind_of_name(name),
    };
    // 표에 없어도 강조 정의가 아는 파일(델파이 `.dpk`·`.dproj` …)은 텍스트로 연다
    known.or_else(|| fallback_language(path).map(|_| DocKind::Text))
}

/// 탭의 종류: 경로가 없으면(새 문서) 마크다운, 모르는 확장자는 일반 텍스트(명령줄·끌어 놓기로 이미 연 파일).
pub(crate) fn of(path: Option<&Path>) -> DocKind {
    match path {
        None => DocKind::Markdown,
        Some(p) => openable(p).unwrap_or(DocKind::Text),
    }
}

/// 마크다운 문서에서만 켜지는 명령(등록돼 있는 것만 건다): 서식·삽입·표 묶음과 아래 목록.
const MD_ONLY_PREFIXES: &[&str] = &["format.", "insert.", "table."];
const MD_ONLY: &[&str] = &[
    "edit.extract_note",
    "edit.paste_as_code",
    "edit.insert_snippet_file",
    "editor.line_comment",
    "go.heading_next",
    "go.heading_prev",
    "tools.autofix",
    "tools.number_headings",
    "file.export",
    "file.save_as_textbundle",
    "view.mode_editor",
    "view.mode_preview",
    "view.mode_split",
    "view.preview",
    "view.live_preview",
    "view.heading_path",
    "view.syntax_highlight",
    "view.fold_level_1",
    "view.fold_level_2",
    "view.fold_level_3",
    "view.fold_level_4",
    "view.fold_level_5",
    "view.fold_level_6",
];

/// 모든 명령 등록이 끝난 뒤: 마크다운 전용 명령에 「지금 탭이 마크다운 문서(또는 문서 없음 판정은 원래 조건)」를 더 건다.
/// 흐려진 명령은 단축키로도 돌지 않는다(`ShellConfig::guard_disabled_actions`).
pub(crate) fn gate_markdown_commands(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    let ids: Vec<String> = reg
        .ids()
        .map(|id| id.to_string())
        .filter(|id| MD_ONLY.contains(&id.as_str()) || MD_ONLY_PREFIXES.iter().any(|p| id.starts_with(p)))
        .collect();
    for id in ids {
        reg.and_enabled_when(&id, crate::menu_ctx::md)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn kinds_by_extension_and_name() {
        assert_eq!(of(None), DocKind::Markdown);
        assert_eq!(openable(Path::new("a/README.md")), Some(DocKind::Markdown));
        assert_eq!(openable(Path::new("메모.TXT")), Some(DocKind::Text));
        assert_eq!(openable(Path::new("x.rs")), Some(DocKind::Code("rust")));
        assert_eq!(openable(Path::new("package.json")), Some(DocKind::Code("json")));
        assert_eq!(openable(Path::new("Makefile")), Some(DocKind::Text));
        // 델파이 파일: 텍스트 탭 + 대체 강조
        for (name, lang) in [("U.pas", "Object Pascal"), ("P.dpr", "Object Pascal"), ("P.dpk", "Object Pascal"), ("F.dfm", "Delphi Form Module"), ("P.dproj", "XML")] {
            assert_eq!(openable(Path::new(name)), Some(DocKind::Text), "{name}");
            assert_eq!(fallback_language(Path::new(name)), Some(lang), "{name}");
        }
        assert_eq!(openable(Path::new(".gitignore")), Some(DocKind::Text));
        // 이진·모르는 파일은 탐색기에서 열지 않는다
        assert_eq!(openable(Path::new("a.png")), None);
        assert_eq!(openable(Path::new("a.exe")), None);
        // 이미 연 모르는 파일은 일반 텍스트로
        assert_eq!(of(Some(Path::new("a.unknown"))), DocKind::Text);
        assert!(!DocKind::Text.is_markdown() && DocKind::Markdown.is_markdown());
    }
}
