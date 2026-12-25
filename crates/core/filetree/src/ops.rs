//! 파일 일(새 파일·새 폴더·이름 바꾸기·옮기기·복사·지우기): 이름 검사와 "이미 있음" 검사를 한 곳에서 한다. 툴킷 독립.
//!
//! SQLStudio 워크스페이스와 파일 탐색기 패널(`lumi-file-explorer`)·MDStudio 탐색기가 같이 쓴다. 디스크를 고치는 것이 먼저이고
//! (실패하면 부르는 쪽이 트리를 건드리지 않는다), 이미 있는 것은 덮어쓰지 않는다.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

/// 파일 일 실패.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpError {
    /// 쓸 수 없는 이름(빈 값, `\ / : * ? " < > |`, 제어 문자, `.`·`..`, 끝 공백·점, Windows 예약어).
    InvalidName,
    /// 같은 이름이 이미 있다.
    Exists(PathBuf),
    /// 폴더를 자기 안으로 옮기거나 복사하려 했다.
    IntoItself,
    /// 이미 그 폴더에 있다.
    SameFolder,
    Io(String),
}

impl fmt::Display for OpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpError::InvalidName => f.write_str("invalid name"),
            OpError::Exists(p) => write!(f, "already exists: {}", p.display()),
            OpError::IntoItself => f.write_str("cannot move a folder into itself"),
            OpError::SameFolder => f.write_str("already in that folder"),
            OpError::Io(e) => f.write_str(e),
        }
    }
}

impl From<io::Error> for OpError {
    fn from(e: io::Error) -> Self {
        OpError::Io(e.to_string())
    }
}

/// Windows 가 장치 이름으로 쓰는 예약어.
pub const RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3",
    "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];
/// 이름에 못 쓰는 글자.
pub const INVALID_CHARS: &str = "<>:\"/\\|?*";

/// 새 파일·폴더·바꿀 이름 검사(경로 조각 하나여야 한다).
pub fn validate_name(name: &str) -> Result<(), OpError> {
    let n = name.trim();
    let stem = n.split('.').next().unwrap_or(n);
    let bad = n.is_empty()
        || n == "."
        || n == ".."
        || n != name
        || n.ends_with('.')
        || n.chars().any(|c| (c as u32) < 32 || INVALID_CHARS.contains(c))
        || RESERVED_NAMES.iter().any(|r| r.eq_ignore_ascii_case(stem));
    if bad { Err(OpError::InvalidName) } else { Ok(()) }
}

/// 폴더 안 항목 수(지우기 확인 문구).
pub fn count_entries(dir: &Path) -> usize {
    let mut n = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            n += 1;
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                stack.push(e.path());
            }
        }
    }
    n
}

fn target_in(dir: &Path, name: &str) -> Result<PathBuf, OpError> {
    validate_name(name)?;
    let p = dir.join(name);
    if p.exists() {
        return Err(OpError::Exists(p));
    }
    Ok(p)
}

/// 빈 파일을 만든다(`contents`가 있으면 그 내용).
pub fn create_file(dir: &Path, name: &str, contents: &[u8]) -> Result<PathBuf, OpError> {
    let p = target_in(dir, name)?;
    std::fs::create_dir_all(dir)?;
    // 사이에 생긴 같은 이름을 덮지 않는다
    use std::io::Write as _;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&p).map_err(|e| {
        if e.kind() == io::ErrorKind::AlreadyExists { OpError::Exists(p.clone()) } else { e.into() }
    })?;
    f.write_all(contents)?;
    Ok(p)
}

pub fn create_folder(dir: &Path, name: &str) -> Result<PathBuf, OpError> {
    let p = target_in(dir, name)?;
    std::fs::create_dir_all(&p)?;
    Ok(p)
}

/// 같은 폴더 안에서 이름을 바꾼다. 대소문자만 바꾸는 것은 된다.
pub fn rename(path: &Path, new_name: &str) -> Result<PathBuf, OpError> {
    validate_name(new_name)?;
    let parent = path.parent().ok_or(OpError::InvalidName)?;
    let to = parent.join(new_name);
    let same_entry = path.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(new_name));
    if to.exists() && !same_entry {
        return Err(OpError::Exists(to));
    }
    std::fs::rename(path, &to)?;
    Ok(to)
}

/// 파일 또는 폴더(안의 것까지)를 지운다. 확인은 부르는 쪽이 한다.
pub fn delete(path: &Path) -> Result<(), OpError> {
    if path.is_dir() {
        std::fs::remove_dir_all(path)?;
    } else {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

/// `src`(파일·폴더)를 `target_dir` 안으로 옮긴다(끌어 놓기·붙여넣기).
pub fn move_into(src: &Path, target_dir: &Path) -> Result<PathBuf, OpError> {
    if src.parent() == Some(target_dir) {
        return Err(OpError::SameFolder);
    }
    if src.is_dir() && target_dir.starts_with(src) {
        return Err(OpError::IntoItself);
    }
    let name = src.file_name().ok_or(OpError::InvalidName)?;
    let to = target_dir.join(name);
    if to.exists() {
        return Err(OpError::Exists(to));
    }
    match std::fs::rename(src, &to) {
        Ok(()) => Ok(to),
        // 다른 드라이브(볼륨)로는 이름 바꾸기가 안 된다: 복사한 뒤 원본을 지운다(복사 중 실패하면 만든 것을 지우고 원본은 그대로)
        Err(e) if cross_device(&e) => {
            if let Err(e) = copy_recursive(src, &to) {
                let _ = if to.is_dir() { std::fs::remove_dir_all(&to) } else { std::fs::remove_file(&to) };
                return Err(e.into());
            }
            if src.is_dir() { std::fs::remove_dir_all(src)? } else { std::fs::remove_file(src)? }
            Ok(to)
        }
        Err(e) => Err(e.into()),
    }
}

/// 다른 장치로 옮기려 한 오류(`ErrorKind::CrossesDevices`, Windows `ERROR_NOT_SAME_DEVICE` 17, Unix `EXDEV` 18).
fn cross_device(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::CrossesDevices || matches!(e.raw_os_error(), Some(17) if cfg!(windows)) || matches!(e.raw_os_error(), Some(18) if cfg!(unix))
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

/// `src`(파일·폴더째)를 `target_dir` 안으로 복사한다. 같은 이름이 있으면 `이름 (2)`로 새로 만든다(덮어쓰지 않는다).
/// 링크는 따라가지 않고 건너뛴다. 폴더를 자기 안으로 복사하려 하면 [`OpError::IntoItself`].
pub fn copy_into(src: &Path, target_dir: &Path) -> Result<PathBuf, OpError> {
    if src.is_dir() && target_dir.starts_with(src) {
        return Err(OpError::IntoItself);
    }
    let name = src.file_name().ok_or(OpError::InvalidName)?.to_string_lossy().into_owned();
    let to = target_dir.join(unique_child(target_dir, &name));
    copy_recursive(src, &to)?;
    Ok(to)
}

fn copy_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    let meta = src.symlink_metadata()?;
    if meta.file_type().is_symlink() {
        return Ok(());
    }
    if meta.is_dir() {
        std::fs::create_dir(dst)?;
        for entry in std::fs::read_dir(src)? {
            let entry = entry?;
            copy_recursive(&entry.path(), &dst.join(entry.file_name()))?;
        }
    } else {
        std::fs::copy(src, dst)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_names() {
        assert!(validate_name("보고서.sql").is_ok());
        for bad in ["", " a", "a ", "a.", "..", "a/b", "a\\b", "a:b", "NUL", "nul.txt", "x?"] {
            assert_eq!(validate_name(bad), Err(OpError::InvalidName), "{bad:?}");
        }
    }

    #[test]
    fn file_operations_check_names_and_collisions() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        let f = create_file(root, "a.sql", b"SELECT 1;").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "SELECT 1;");
        assert!(matches!(create_file(root, "a.sql", b""), Err(OpError::Exists(_))));
        assert_eq!(create_file(root, "a/b.sql", b""), Err(OpError::InvalidName));
        let sub = create_folder(root, "sub").unwrap();
        assert!(matches!(create_folder(root, "sub"), Err(OpError::Exists(_))));
        std::fs::write(root.join("b.sql"), "").unwrap();
        assert!(matches!(rename(&f, "b.sql"), Err(OpError::Exists(_))));
        let f = rename(&f, "A.sql").unwrap();
        assert!(f.ends_with("A.sql"));
        assert_eq!(move_into(&f, root), Err(OpError::SameFolder));
        assert_eq!(move_into(&sub, &sub.join("x")), Err(OpError::IntoItself));
        let moved = move_into(&f, &sub).unwrap();
        assert!(moved.is_file() && !f.exists());
        std::fs::write(root.join("A.sql"), "").unwrap();
        assert!(matches!(move_into(&root.join("A.sql"), &sub), Err(OpError::Exists(_))));
        assert_eq!(count_entries(root), 4, "sub, sub/A.sql, b.sql, A.sql");
        delete(&sub).unwrap();
        assert!(!sub.exists());
    }

    #[test]
    fn copy_into_keeps_both_and_never_goes_into_itself() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        std::fs::create_dir_all(root.join("dir/inner")).unwrap();
        std::fs::write(root.join("dir/inner/x.md"), "x").unwrap();
        std::fs::write(root.join("a.md"), "a").unwrap();
        // 같은 폴더에 복사하면 `a (2).md`
        let c = copy_into(&root.join("a.md"), root).unwrap();
        assert_eq!(c.file_name().unwrap(), "a (2).md");
        assert_eq!(std::fs::read_to_string(&c).unwrap(), "a");
        let c3 = copy_into(&root.join("a.md"), root).unwrap();
        assert_eq!(c3.file_name().unwrap(), "a (3).md");
        // 폴더째
        let sub = create_folder(root, "dst").unwrap();
        let d2 = copy_into(&root.join("dir"), &sub).unwrap();
        assert_eq!(std::fs::read_to_string(d2.join("inner/x.md")).unwrap(), "x");
        assert!(root.join("dir/inner/x.md").exists(), "원본은 그대로");
        // 자기 안으로는 안 된다
        assert_eq!(copy_into(&root.join("dir"), &root.join("dir/inner")), Err(OpError::IntoItself));
    }
}
