//! 그림을 문서 옆 `<문서이름>.assets/`에 파일로 떨구고 본문에 넣을 마크다운을 만든다. 원본 `LumiMD.ImagePaste`.
//!
//! 원본 규칙:
//! - 폴더는 문서 옆 `<문서이름>.assets`(가져오기가 푸는 자리와 같다). 저장 안 한 문서는 폴더가 없다 → 먼저 저장.
//! - 파일 이름은 원본 이름이 아니라 **`<문서이름>_0001.png`**(어느 문서 그림인지 이름이 말한다).
//!   문서 이름으로 이름을 못 지으면 설정의 앞머리(원본 `ImageNamePrefix`, 비면 `image`).
//!   번호는 폴더의 **가장 큰 번호 다음**(빈 번호를 메우지 않는다 — 옛 사본이 엉뚱한 그림을 가리키지 않게).
//! - **이미 있는 파일을 덮지 않는다**: 있는지 묻고 쓰는 대신 새로 만들기(`create_new`)로 시도하고, 있으면 다음 번호.
//!   반쯤 쓴 파일은 지운다.
//! - 원본 바이트는 다시 인코딩하지 않는다(무손실). 대체 텍스트는 원본 이름(사용자가 적은 것이 이긴다), `[`·`]`·줄바꿈 정리, 비지 않는다.
//! - 링크 경로는 `/` 구분, 공백·`"#%<>?()`·제어 문자는 퍼센트 인코딩. 한글은 그대로.

use std::io::Write as _;
use std::path::{Path, PathBuf};

/// 이름 앞머리 기본값(문서 이름이 비었을 때).
pub const PREFIX_DEFAULT: &str = "image";
const ASSETS_SUFFIX: &str = ".assets";
const MAX_NAME_LENGTH: usize = 60;
const MAX_NAME_SUFFIX: u32 = 999;

/// 떨군 그림 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drop {
    pub alt: String,
    pub full_path: PathBuf,
    /// 본문에 적을 상대 경로(인코딩됨, `/` 구분).
    pub relative: String,
}

impl Drop {
    /// `![대체](경로)`.
    pub fn markdown(&self) -> String {
        format!("![{}]({})", self.alt, self.relative)
    }
}

/// 저장 실패 사유.
#[derive(Debug)]
pub enum DropError {
    /// 문서를 아직 저장하지 않아 폴더가 정해지지 않았다.
    SaveFirst,
    Empty,
    Folder(PathBuf, std::io::Error),
    Create(PathBuf),
}

/// 이 문서의 그림 폴더(만들지는 않는다). 묶음(TextBundle) 본문이면 규격대로 묶음의 `assets/`
/// (원본 `MdBundleAssetsFolder`: 본문 이름이 `text.*` 이고 옆에 `info.json` 이 있을 때).
pub fn folder_for(doc: &Path) -> Option<PathBuf> {
    let stem = doc.file_stem()?.to_string_lossy().to_string();
    let parent = doc.parent()?;
    if stem.eq_ignore_ascii_case("text") && parent.join("info.json").is_file() {
        return Some(parent.join("assets"));
    }
    Some(parent.join(format!("{stem}{ASSETS_SUFFIX}")))
}

/// 파일 이름에 쓸 수 없거나 뜻이 달라지는 글자를 `-`로(한글·공백은 그대로). 비면 [`PREFIX_DEFAULT`].
pub fn sanitize_name_part(v: &str) -> String {
    sanitize_name_part_or(v, PREFIX_DEFAULT)
}

/// [`sanitize_name_part`]와 같되 비면 `fallback`(설정의 「그림 이름 접두어」, 원본 `PasteNamePrefix` — 그것도 비면 `image`).
pub fn sanitize_name_part_or(v: &str, fallback: &str) -> String {
    let s = clean_name_part(v);
    if !s.is_empty() {
        return s;
    }
    let f = clean_name_part(fallback);
    if f.is_empty() { PREFIX_DEFAULT.to_string() } else { f }
}

fn clean_name_part(v: &str) -> String {
    const UNSAFE: &str = "\"#%&()*/:<>?[]\\|'`{}^\t";
    let mut s: String = v.chars().map(|c| if c < ' ' || UNSAFE.contains(c) { '-' } else { c }).collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    let mut s = s.trim_matches(['-', '.', ' ']).to_string();
    if s.chars().count() > MAX_NAME_LENGTH {
        s = s.chars().take(MAX_NAME_LENGTH).collect::<String>().trim_end_matches(['-', '.', ' ']).to_string();
    }
    s
}

/// 대체 텍스트에서 구문을 깨는 글자를 뺀다. 비면 `fallback`.
pub fn sanitize_alt(v: &str, fallback: &str) -> String {
    let s = v.replace('[', "(").replace(']', ")").replace(['\r', '\n'], " ");
    let s = s.trim();
    if s.is_empty() { fallback.to_string() } else { s.to_string() }
}

/// 링크 목적지 경로 인코딩(원본 `MdEncodeLinkPath`).
pub fn encode_link_path(path: &str) -> String {
    const UNSAFE: &str = " \"#%<>?()";
    let mut out = String::with_capacity(path.len());
    for c in path.chars() {
        if (c < ' ' || UNSAFE.contains(c)) && c.is_ascii() {
            out.push_str(&format!("%{:02X}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

/// 폴더에서 `<base>_<숫자>.*` 중 가장 큰 번호(없으면 0).
pub fn last_image_number(folder: &Path, base: &str) -> u32 {
    let prefix = format!("{base}_");
    let Ok(rd) = std::fs::read_dir(folder) else { return 0 };
    rd.filter_map(Result::ok)
        .filter_map(|e| {
            let p = e.path();
            let stem = p.file_stem()?.to_string_lossy().to_string();
            let digits = stem.strip_prefix(&prefix)?;
            (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())).then(|| digits.parse::<u32>().ok()).flatten()
        })
        .max()
        .unwrap_or(0)
}

fn create_new(path: &Path, data: &[u8]) -> bool {
    let Ok(mut f) = std::fs::OpenOptions::new().write(true).create_new(true).open(path) else { return false };
    if f.write_all(data).and_then(|_| f.sync_all()).is_ok() {
        return true;
    }
    drop(f);
    let _ = std::fs::remove_file(path);
    false
}

/// 바이트를 그림 폴더에 새 번호 파일로 떨군다. `source_name`은 확장자·대체 텍스트의 출처, `alt`가 있으면 그것이 이긴다.
pub fn save_bytes(doc: Option<&Path>, source_name: &str, data: &[u8], alt: &str, alt_fallback: &str) -> Result<Drop, DropError> {
    save_bytes_with(doc, source_name, data, alt, alt_fallback, PREFIX_DEFAULT)
}

/// [`save_bytes`]에 이름 앞머리(문서 이름으로 파일 이름을 못 지을 때 쓰는 값)를 더한 것.
pub fn save_bytes_with(doc: Option<&Path>, source_name: &str, data: &[u8], alt: &str, alt_fallback: &str, prefix: &str) -> Result<Drop, DropError> {
    let ext = Path::new(source_name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "png".into());
    let alt = if alt.trim().is_empty() {
        let src_stem = Path::new(source_name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        if src_stem.is_empty() { String::new() } else { sanitize_name_part(&src_stem) }
    } else {
        alt.trim().to_string()
    };
    save_with(doc, &ext, data, &sanitize_alt(&alt, alt_fallback), prefix)
}

/// 클립보드 그림(원본 이름 없음): 대체 텍스트는 `alt_fallback`(설정 기본값).
pub fn save_clipboard(doc: Option<&Path>, ext: &str, data: &[u8], alt_fallback: &str) -> Result<Drop, DropError> {
    save_clipboard_with(doc, ext, data, alt_fallback, PREFIX_DEFAULT)
}

/// [`save_clipboard`]에 이름 앞머리를 더한 것.
pub fn save_clipboard_with(doc: Option<&Path>, ext: &str, data: &[u8], alt_fallback: &str, prefix: &str) -> Result<Drop, DropError> {
    save_with(doc, ext, data, &sanitize_alt("", alt_fallback), prefix)
}

fn save_with(doc: Option<&Path>, ext: &str, data: &[u8], alt: &str, prefix: &str) -> Result<Drop, DropError> {
    let doc = doc.ok_or(DropError::SaveFirst)?;
    if data.is_empty() {
        return Err(DropError::Empty);
    }
    let folder = folder_for(doc).ok_or(DropError::SaveFirst)?;
    std::fs::create_dir_all(&folder).map_err(|e| DropError::Folder(folder.clone(), e))?;
    let doc_stem = doc.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let base = sanitize_name_part_or(&doc_stem, prefix);
    let next = last_image_number(&folder, &base) + 1;
    let path = (next..=next + MAX_NAME_SUFFIX)
        .map(|i| folder.join(format!("{base}_{i:04}.{ext}")))
        .find(|p| create_new(p, data))
        .ok_or_else(|| DropError::Create(folder.clone()))?;
    let file = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let folder_name = folder.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    Ok(Drop { alt: alt.to_string(), relative: encode_link_path(&format!("{folder_name}/{file}")), full_path: path })
}

/// 그림 확장자인가(원본 `MdIsImageTarget`).
pub fn is_image_name(name: &str) -> bool {
    const EXT: [&str; 9] = ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "avif", "ico"];
    Path::new(name.trim()).extension().is_some_and(|e| EXT.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// 문서 폴더 기준 상대 경로(`/` 구분, 인코딩). 같은 드라이브가 아니면 `None`.
pub fn relative_link(doc_dir: &Path, target: &Path) -> Option<String> {
    let a: Vec<_> = doc_dir.components().collect();
    let b: Vec<_> = target.components().collect();
    let eq = |x: &std::path::Component, y: &std::path::Component| x.as_os_str().to_string_lossy().eq_ignore_ascii_case(&y.as_os_str().to_string_lossy());
    if a.first().zip(b.first()).is_none_or(|(x, y)| !eq(x, y)) {
        return None;
    }
    let common = a.iter().zip(&b).take_while(|(x, y)| eq(x, y)).count();
    let mut parts: Vec<String> = std::iter::repeat_n("..".to_string(), a.len() - common).collect();
    parts.extend(b[common..].iter().map(|c| c.as_os_str().to_string_lossy().to_string()));
    Some(encode_link_path(&parts.join("/")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_paths() {
        assert_eq!(sanitize_name_part("내 메모?#1"), "내 메모-1");
        assert_eq!(sanitize_name_part("..//"), "image");
        assert_eq!(sanitize_alt("a[b]\nc", "그림"), "a(b) c");
        assert_eq!(sanitize_alt("  ", "그림"), "그림");
        assert_eq!(encode_link_path("내 메모.assets/a (1).png"), "내%20메모.assets/a%20%281%29.png");
        assert!(is_image_name("A.PNG") && !is_image_name("a.md"));
        assert_eq!(folder_for(Path::new("C:/d/note.md")), Some(PathBuf::from("C:/d/note.assets")));
    }

    #[test]
    fn bundle_text_drops_into_assets() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("b.textbundle");
        std::fs::create_dir_all(&root).unwrap();
        // info.json 이 없으면 보통 문서처럼
        assert_eq!(folder_for(&root.join("text.md")), Some(root.join("text.assets")));
        std::fs::write(root.join("info.json"), "{}").unwrap();
        assert_eq!(folder_for(&root.join("text.md")), Some(root.join("assets")));
        let d = save_clipboard(Some(&root.join("text.md")), "png", &[1, 2], "그림").unwrap();
        assert!(d.relative.starts_with("assets/"), "{}", d.relative);
        assert!(d.full_path.starts_with(root.join("assets")));
    }

    #[test]
    fn numbered_files_never_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let doc = dir.path().join("내 메모.md");
        let a = save_bytes(Some(&doc), "shot.png", b"x", "", "그림").unwrap();
        assert_eq!(a.relative, "내%20메모.assets/내%20메모_0001.png");
        assert_eq!(a.alt, "shot");
        assert_eq!(a.markdown(), "![shot](내%20메모.assets/내%20메모_0001.png)");
        // 빈 번호를 메우지 않는다: 1 을 지워도 다음은 2
        let b = save_bytes(Some(&doc), "x.JPG", b"y", "사진", "그림").unwrap();
        assert!(b.full_path.ends_with("내 메모_0002.jpg"));
        std::fs::remove_file(&a.full_path).unwrap();
        let c = save_bytes(Some(&doc), "", b"z", "", "그림").unwrap();
        assert!(c.full_path.ends_with("내 메모_0003.png"));
        assert_eq!(c.alt, "그림");
        assert!(matches!(save_bytes(None, "a.png", b"x", "", "그림"), Err(DropError::SaveFirst)));
        let d = save_clipboard(Some(&doc), "png", b"p", "그림").unwrap();
        assert_eq!(d.alt, "그림");
        assert!(d.full_path.ends_with("내 메모_0004.png"));
        assert!(matches!(save_bytes(Some(&doc), "a.png", b"", "", "그림"), Err(DropError::Empty)));
    }

    #[test]
    fn relative_links() {
        assert_eq!(relative_link(Path::new("C:/a/b"), Path::new("C:/a/c/d e.png")), Some("../c/d%20e.png".into()));
        assert_eq!(relative_link(Path::new("C:/a"), Path::new("D:/x.png")), None);
    }
}
