//! 파일·폴더 이름 규칙: 새로 만들기·이름 바꾸기·옮기기 검사, 새 이름 짓기, 경로 따라가기.
//! 원본 `LumiMD.ExplorerTree`(만들기·이름 고치기·옮기기)와 `LumiMD.NoteCompose`(`MdSafeFileStem`).
//!
//! 원본에서 가져온 규칙:
//! - 구분자(`\`·`/`)가 든 이름은 「다른 폴더로 옮기겠다」는 뜻이라 결과가 엉뚱하다 — 만들기·이름 바꾸기 모두 거절.
//! - 이미 있는 이름은 거절. 단 **대소문자만 바꾸는 것은 막지 않는다**(NTFS 는 대소문자를 가리지 않아 「있다」로 보인다).
//! - 뿌리 자체는 고치지 못한다(트리가 서 있을 자리가 사라진다) — 부르는 쪽이 막는다.
//! - 폴더를 옮기면 그 **아래 전부**가 함께 움직인다 — 열린 탭 경로는 [`remap`]으로 따라간다.
//! - 윈도우는 확장자가 붙어도(`CON.md`) 장치로 연다 — 점 앞만 본다.

use std::path::{Component, Path, PathBuf};

/// 이름 검사 실패 까닭.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameError {
    /// 비었다(공백뿐 포함).
    Empty,
    /// `\`·`/` 가 들었다.
    Separator,
    /// 윈도우가 받지 않는 글자(`: * ? " < > |`·제어 문자)가 들었다.
    BadChar,
    /// 장치 이름(`CON`·`NUL`·`COM1` …).
    Reserved,
    /// 끝이 마침표·공백이다(윈도우가 조용히 떼어 다른 이름이 된다).
    TrailingDot,
    /// `.`·`..`
    Dots,
    /// 같은 폴더에 이미 있다.
    Exists,
    /// 폴더를 자기 자신이나 그 아래로 옮기려 했다.
    IntoItself,
}

impl NameError {
    /// 문구 키 꼬리(`files-name-<꼬리>`).
    pub fn key(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Separator => "separator",
            Self::BadChar => "bad_char",
            Self::Reserved => "reserved",
            Self::TrailingDot => "trailing_dot",
            Self::Dots => "dots",
            Self::Exists => "exists",
            Self::IntoItself => "into_itself",
        }
    }
}

const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2",
    "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// 장치 이름인가(점 앞만, 대소문자 무시).
pub fn is_reserved(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or("").trim_end();
    RESERVED.iter().any(|r| r.eq_ignore_ascii_case(base))
}

/// 파일·폴더 이름 하나로 쓸 수 있는가(디스크는 보지 않는다).
pub fn check_name(name: &str) -> Result<(), NameError> {
    if name.trim().is_empty() {
        return Err(NameError::Empty);
    }
    if name == "." || name == ".." {
        return Err(NameError::Dots);
    }
    if name.contains(['\\', '/']) {
        return Err(NameError::Separator);
    }
    if name.chars().any(|c| (c as u32) < 32 || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|')) {
        return Err(NameError::BadChar);
    }
    if name.ends_with(['.', ' ']) {
        return Err(NameError::TrailingDot);
    }
    if is_reserved(name) {
        return Err(NameError::Reserved);
    }
    Ok(())
}

/// 같은 이름인가(윈도우·macOS 는 대소문자 무시, 그 밖은 그대로).
pub fn same_name(a: &str, b: &str) -> bool {
    if cfg!(any(windows, target_os = "macos")) { a.to_lowercase() == b.to_lowercase() } else { a == b }
}

/// `dir` 아래에 `name` 을 새로 만들 수 있는가(이름 규칙 + 이미 있나).
pub fn check_new(dir: &Path, name: &str) -> Result<PathBuf, NameError> {
    check_name(name)?;
    let target = dir.join(name);
    if target.symlink_metadata().is_ok() {
        return Err(NameError::Exists);
    }
    Ok(target)
}

/// `path` 의 이름을 `new_name` 으로 바꿀 수 있는가. 같은 이름(대소문자만 다름 포함)은 허락한다.
/// 돌려주는 값: 새 경로. 아무것도 바뀌지 않으면 `Ok(None)`.
pub fn check_rename(path: &Path, new_name: &str) -> Result<Option<PathBuf>, NameError> {
    check_name(new_name)?;
    let old_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if old_name == new_name {
        return Ok(None);
    }
    let target = path.with_file_name(new_name);
    // 대소문자만 다르면 디스크에서 「있다」로 보이는 것은 자기 자신이다
    if !same_name(&old_name, new_name) && target.symlink_metadata().is_ok() {
        return Err(NameError::Exists);
    }
    Ok(Some(target))
}

/// `src` 를 폴더 `dest_dir` 안으로 옮긴 경로. 그대로면(이미 그 폴더) `Ok(None)`.
pub fn check_move(src: &Path, dest_dir: &Path) -> Result<Option<PathBuf>, NameError> {
    if is_under(dest_dir, src) {
        return Err(NameError::IntoItself);
    }
    let Some(name) = src.file_name() else { return Err(NameError::Empty) };
    if src.parent() == Some(dest_dir) {
        return Ok(None);
    }
    let target = dest_dir.join(name);
    if target.symlink_metadata().is_ok() {
        return Err(NameError::Exists);
    }
    Ok(Some(target))
}

/// `path` 가 `prefix` 와 같거나 그 아래인가(마디 단위, 윈도우는 대소문자 무시).
pub fn is_under(path: &Path, prefix: &Path) -> bool {
    let mut p = path.components().filter(|c| !matches!(c, Component::CurDir));
    for want in prefix.components().filter(|c| !matches!(c, Component::CurDir)) {
        match p.next() {
            Some(got) if same_name(&got.as_os_str().to_string_lossy(), &want.as_os_str().to_string_lossy()) => {}
            _ => return false,
        }
    }
    true
}

/// `old` 가 `new` 로 옮겨졌을 때 `path` 의 새 경로(`path` 가 `old` 거나 그 아래일 때만).
pub fn remap(path: &Path, old: &Path, new: &Path) -> Option<PathBuf> {
    if !is_under(path, old) {
        return None;
    }
    let skip = old.components().count();
    let mut out = new.to_path_buf();
    for c in path.components().skip(skip) {
        out.push(c.as_os_str());
    }
    Some(out)
}

/// 새로 만들 이름: `base` 가 없으면 그대로, 있으면 `base (2)`, `base (3)` … (확장자 앞에 붙인다).
pub fn unique_child(dir: &Path, base: &str) -> String {
    if dir.join(base).symlink_metadata().is_err() {
        return base.to_string();
    }
    let (stem, ext) = match base.rfind('.') {
        Some(i) if i > 0 => (&base[..i], &base[i..]),
        _ => (base, ""),
    };
    (2..10_000).map(|n| format!("{stem} ({n}){ext}")).find(|c| dir.join(c).symlink_metadata().is_err()).unwrap_or_else(|| base.to_string())
}

/// 새 파일 이름에 확장자가 없으면 `.md` 를 붙인다(원본: 문서 탐색기는 마크다운이 기본).
pub fn with_md_ext(name: &str) -> String {
    let has_ext = name.rfind('.').is_some_and(|i| i > 0 && i + 1 < name.len());
    if has_ext { name.to_string() } else { format!("{name}.md") }
}

/// 글을 파일 이름(확장자 앞)으로 쓸 수 있게 거른다(원본 `MdSafeFileStem`).
///
/// 윈도우가 받지 않는 글자·제어 문자와 위키링크를 끊는 글자(`# ^ [ ]`)를 빈칸으로 바꾸고 빈칸을 하나로 줄인다.
/// 앞뒤의 빈칸·마침표를 걷고 80글자로 자른다. 장치 이름이면 뒤에 `_` 를 붙인다. 남는 것이 없으면 빈 글.
pub fn safe_file_stem(text: &str) -> String {
    let mapped: String = text
        .chars()
        .map(|c| if (c as u32) < 32 || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '#' | '^' | '[' | ']') { ' ' } else { c })
        .collect();
    let squeezed = mapped.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = squeezed.trim_matches(|c: char| c == ' ' || c == '.');
    let mut out: String = trimmed.chars().take(80).collect();
    out = out.trim_end_matches([' ', '.']).to_string();
    if !out.is_empty() && is_reserved(&out) {
        out.push('_');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_reject_separators_bad_chars_reserved_and_trailing_dots() {
        assert_eq!(check_name("a/b"), Err(NameError::Separator));
        assert_eq!(check_name("a\\b"), Err(NameError::Separator));
        assert_eq!(check_name("a?b"), Err(NameError::BadChar));
        assert_eq!(check_name("CON.md"), Err(NameError::Reserved));
        assert_eq!(check_name("com1"), Err(NameError::Reserved));
        assert_eq!(check_name("a."), Err(NameError::TrailingDot));
        assert_eq!(check_name("  "), Err(NameError::Empty));
        assert_eq!(check_name(".."), Err(NameError::Dots));
        assert!(check_name("메모 1.md").is_ok());
        assert!(check_name("CONTEXT.md").is_ok());
    }

    #[test]
    fn create_rename_move_against_disk() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        std::fs::write(d.join("a.md"), "").unwrap();
        std::fs::create_dir(d.join("sub")).unwrap();
        assert_eq!(check_new(d, "a.md"), Err(NameError::Exists));
        assert_eq!(check_new(d, "b.md").unwrap(), d.join("b.md"));
        // 같은 이름 = 할 일 없음, 다른 이름이 이미 있으면 거절
        assert_eq!(check_rename(&d.join("a.md"), "a.md"), Ok(None));
        assert_eq!(check_rename(&d.join("a.md"), "sub"), Err(NameError::Exists));
        assert_eq!(check_rename(&d.join("a.md"), "c.md").unwrap(), Some(d.join("c.md")));
        if cfg!(windows) {
            // 대소문자만 바꾸기는 허락
            assert_eq!(check_rename(&d.join("a.md"), "A.md").unwrap(), Some(d.join("A.md")));
        }
        // 폴더를 자기 아래로 옮기기 거절, 같은 폴더면 할 일 없음
        assert_eq!(check_move(&d.join("sub"), &d.join("sub").join("x")), Err(NameError::IntoItself));
        assert_eq!(check_move(&d.join("sub"), &d.join("sub")), Err(NameError::IntoItself));
        assert_eq!(check_move(&d.join("a.md"), d), Ok(None));
        assert_eq!(check_move(&d.join("a.md"), &d.join("sub")).unwrap(), Some(d.join("sub").join("a.md")));
    }

    #[test]
    fn remap_follows_folder_moves_by_component() {
        let old = Path::new("/w/notes");
        let new = Path::new("/w/archive/notes");
        assert_eq!(remap(Path::new("/w/notes/a/b.md"), old, new), Some(PathBuf::from("/w/archive/notes/a/b.md")));
        assert_eq!(remap(Path::new("/w/notes"), old, new), Some(PathBuf::from("/w/archive/notes")));
        // 이름이 앞부분만 같은 형제는 아니다
        assert_eq!(remap(Path::new("/w/notes2/a.md"), old, new), None);
    }

    #[test]
    fn unique_child_counts_before_extension() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        assert_eq!(unique_child(d, "새 문서.md"), "새 문서.md");
        std::fs::write(d.join("새 문서.md"), "").unwrap();
        assert_eq!(unique_child(d, "새 문서.md"), "새 문서 (2).md");
        std::fs::write(d.join("새 문서 (2).md"), "").unwrap();
        assert_eq!(unique_child(d, "새 문서.md"), "새 문서 (3).md");
        std::fs::create_dir(d.join("새 폴더")).unwrap();
        assert_eq!(unique_child(d, "새 폴더"), "새 폴더 (2)");
        assert_eq!(with_md_ext("메모"), "메모.md");
        assert_eq!(with_md_ext("메모.txt"), "메모.txt");
        assert_eq!(with_md_ext(".hidden"), ".hidden.md");
    }

    #[test]
    fn safe_stem_matches_original_rules() {
        assert_eq!(safe_file_stem("# 회의: 결과 [초안]"), "회의 결과 초안");
        assert_eq!(safe_file_stem("..  점 . "), "점");
        assert_eq!(safe_file_stem("CON"), "CON_");
        assert_eq!(safe_file_stem("***"), "");
        assert_eq!(safe_file_stem(&"가".repeat(100)).chars().count(), 80);
    }
}
