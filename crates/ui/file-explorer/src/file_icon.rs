//! 확장자별 파일 아이콘의 기본 표(앱이 제 표를 갖지 않을 때 쓴다 — [`crate::ExplorerHost::icon`] 에서 부른다).
//! 색은 앱이 정한다(보통 흐린 글자색). 모르는 확장자는 빈 종이.

use gpui_kit::assets::IconName as Lucide;

/// 파일 이름 → 아이콘.
pub fn default_file_icon(name: &str) -> Lucide {
    let lower = name.to_ascii_lowercase();
    let ext = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    match ext {
        // 글
        "md" | "markdown" | "mkd" | "mdown" | "txt" | "text" | "rtf" | "log" => Lucide::FileText,
        // 문서(가져오기 대상)
        "pdf" | "doc" | "docx" | "hwp" | "hwpx" | "odt" | "epub" => Lucide::FileType,
        "xls" | "xlsx" | "ods" | "csv" | "tsv" => Lucide::FileSpreadsheet,
        // 소스코드
        "rs" | "py" | "pyw" | "js" | "mjs" | "cjs" | "jsx" | "ts" | "tsx" | "java" | "kt" | "go" | "c" | "h" | "cpp" | "hpp" | "cc" | "cs" | "swift" | "rb" | "php" | "lua" | "zig" | "dart" | "scala" | "pas" | "dpr" | "dpk"
        | "inc" | "sql" | "r" | "pl" | "ex" | "exs" | "hs" | "vue" | "svelte" => Lucide::FileCode,
        // 마크업·스타일
        "html" | "htm" | "xhtml" | "xml" | "svg" | "css" | "scss" | "less" | "xsl" | "xslt" | "dfm" | "fmx" | "lfm" => Lucide::FileCodeCorner,
        // 데이터·설정
        "json" | "jsonc" | "jsonl" => Lucide::FileBraces,
        "yaml" | "yml" | "toml" | "ini" | "cfg" | "conf" | "env" | "properties" | "editorconfig" | "gitignore" | "gitattributes" | "dproj" | "groupproj" | "csproj" | "sln" | "gradle" | "lock" => Lucide::FileCog,
        // 셸·배치
        "sh" | "bash" | "zsh" | "bat" | "cmd" | "ps1" | "psm1" => Lucide::FileTerminal,
        "diff" | "patch" => Lucide::FileDiff,
        // 그림·소리·영상
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "ico" | "tif" | "tiff" | "avif" => Lucide::FileImage,
        "mp3" | "wav" | "flac" | "ogg" | "m4a" => Lucide::FileMusic,
        "mp4" | "mov" | "avi" | "mkv" | "webm" => Lucide::FilePlay,
        // 묶음·실행 파일
        "zip" | "7z" | "rar" | "tar" | "gz" | "bz2" | "xz" | "textpack" => Lucide::FileArchive,
        "exe" | "dll" | "so" | "dylib" | "bin" | "msi" | "bpl" | "dcu" | "res" | "obj" | "o" | "a" | "lib" | "pdb" => Lucide::FileDigit,
        "db" | "sqlite" | "sqlite3" | "mdb" | "duckdb" => Lucide::Database,
        "pem" | "key" | "crt" | "cer" | "pfx" | "p12" => Lucide::FileKey,
        _ => match lower.as_str() {
            "makefile" | "dockerfile" => Lucide::FileCog,
            "license" | "licence" | "notice" | "readme" | "authors" | "changelog" | "copying" => Lucide::FileText,
            _ => Lucide::File,
        },
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn icons_by_extension() {
        assert!(matches!(default_file_icon("글.md"), Lucide::FileText));
        assert!(matches!(default_file_icon("LumiMD.Account.pas"), Lucide::FileCode));
        assert!(matches!(default_file_icon("LumiMD.AboutForm.DFM"), Lucide::FileCodeCorner));
        assert!(matches!(default_file_icon("app.dproj"), Lucide::FileCog));
        assert!(matches!(default_file_icon("package.json"), Lucide::FileBraces));
        assert!(matches!(default_file_icon("a.png"), Lucide::FileImage));
        assert!(matches!(default_file_icon("Makefile"), Lucide::FileCog));
        assert!(matches!(default_file_icon("모름.xyz"), Lucide::File));
    }
}
