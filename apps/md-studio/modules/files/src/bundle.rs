//! TextBundle(`.textbundle` 폴더)·TextPack(`.textpack` zip) — 문서와 그림을 한 덩어리로 주고받는 공개 형식
//! (<https://textbundle.org/spec/>). 원본 `LumiMD.TextBundle`. 묶음 안은 `info.json` · `text.*` · `assets/` 셋이다.
//!
//! 원본 규칙:
//! - 화면을 모른다 — 풀기·묶기·info.json 만 다룬다. 어느 작업 폴더를 쓰는지는 부르는 쪽(문서 탭)이 쥔다.
//! - **zip 은 바깥에서 온 데이터다** — 항목 이름(`..`·절대 경로·드라이브·콜론)과 크기를 믿지 않는다.
//! - 텍스트팩 안에서 묶음을 감싼 폴더(`이름.textbundle/`)가 있으면 기억했다가 **같은 모양으로 다시 묶는다**.
//! - info.json 은 **남의 키를 지우지 않는다**(규격: 덮어쓰는 앱은 다른 앱의 데이터를 지우면 안 된다) — 판·형식·만든 앱만 채운다.
//! - 묶음 판정은 확장자로만(디스크를 보지 않는다). 본문 파일은 `text.*`(새로 만들면 `text.md`).

use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value};

pub const TEXTPACK_EXT: &str = "textpack";
pub const TEXTBUNDLE_EXT: &str = "textbundle";
pub const ASSETS: &str = "assets";
pub const INFO: &str = "info.json";
pub const TEXT: &str = "text.md";
pub const MARKDOWN_UTI: &str = "net.daringfireball.markdown";
pub const CREATOR_ID: &str = "kr.co.fullbit.lumimd";
pub const VERSION: u64 = 2;
/// 풀 때 전체 크기 상한(zip 폭탄 막기).
pub const MAX_UNPACKED: u64 = 512 * 1024 * 1024;
/// 항목 수 상한.
pub const MAX_ENTRIES: usize = 10_000;

/// 묶음 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    None,
    Pack,
    Folder,
}

/// 확장자로 가른다.
pub fn kind_of(path: &Path) -> Kind {
    match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some(TEXTPACK_EXT) => Kind::Pack,
        Some(TEXTBUNDLE_EXT) => Kind::Folder,
        _ => Kind::None,
    }
}

/// 연 묶음의 자리.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// info.json·text.*·assets 가 놓인 폴더.
    pub root: PathBuf,
    /// 본문 파일.
    pub text_file: PathBuf,
    /// 텍스트팩 안에서 묶음을 감싼 폴더 이름(없으면 빈 글).
    pub inner: String,
}

/// 묶음 오류.
#[derive(Debug)]
pub enum BundleError {
    Io(std::io::Error),
    Zip(String),
    /// 항목 이름이 폴더를 벗어난다.
    Unsafe(String),
    TooLarge,
    /// 본문(text.*)이 없다.
    NoText,
    /// 바꿔 끼울 자리에 묶음이 아닌 폴더가 있다.
    NotBundle,
}

impl std::fmt::Display for BundleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Zip(e) => write!(f, "zip: {e}"),
            Self::Unsafe(n) => write!(f, "unsafe entry: {n}"),
            Self::TooLarge => f.write_str("too large"),
            Self::NoText => f.write_str("no text file"),
            Self::NotBundle => f.write_str("not a TextBundle folder"),
        }
    }
}

impl From<std::io::Error> for BundleError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// zip 항목 이름이 풀 폴더 **안**에 머무는 모양인가.
pub fn is_safe_entry(name: &str) -> bool {
    if name.is_empty() || name.starts_with(['/', '\\']) || name.contains(':') || name.contains('\0') {
        return false;
    }
    !name.split(['/', '\\']).any(|p| p == ".." || bad_windows_part(p))
}

/// Windows 가 만들 수 없거나 다른 것으로 바꿔 받는 이름 조각: 장치 이름(`CON`·`NUL`·`COM1`…, 확장자가 붙어도 — `nul.txt`),
/// 끝이 점·공백인 이름(`a.txt.`·`a `, Windows 가 끝을 떼어 다른 파일을 가리킨다). 빈 조각(`a//b`)·`.` 은 그대로 둔다.
fn bad_windows_part(part: &str) -> bool {
    if part.is_empty() || part == "." {
        return false;
    }
    if part.ends_with(['.', ' ']) {
        return true;
    }
    let stem = part.split('.').next().unwrap_or("").trim_end_matches(' ').to_ascii_uppercase();
    match stem.as_str() {
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" => true,
        s if s.starts_with("COM") || s.starts_with("LPT") => {
            let mut tail = s[3..].chars();
            matches!((tail.next(), tail.next()), (Some('0'..='9' | '¹' | '²' | '³'), None))
        }
        _ => false,
    }
}

/// 뿌리의 본문 파일(text.*). `text.md` 를 먼저, 없으면 `text.` 로 시작하는 첫 파일.
pub fn find_text_file(root: &Path) -> Option<PathBuf> {
    let md = root.join(TEXT);
    if md.is_file() {
        return Some(md);
    }
    let mut found: Vec<PathBuf> = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.file_stem().is_some_and(|s| s.eq_ignore_ascii_case("text")))
        .collect();
    found.sort();
    found.into_iter().next()
}

/// 문서로 열 수 있게 디스크에 있는가: 파일, 또는 폴더인 `.textbundle`(원본 `MdDocPathExists` — 세션 복원·최근 파일·명령줄이 거른다).
pub fn doc_exists(path: &Path) -> bool {
    path.is_file() || (kind_of(path) == Kind::Folder && path.is_dir())
}

/// 폴더 묶음의 자리.
pub fn open_folder(folder: &Path) -> Result<Layout, BundleError> {
    let text_file = find_text_file(folder).ok_or(BundleError::NoText)?;
    Ok(Layout { root: folder.to_path_buf(), text_file, inner: String::new() })
}

/// 이 파일이 폴더 묶음 안의 본문이면 그 묶음 폴더(열기 창은 폴더를 고를 수 없어 `text.md` 를 고른다).
pub fn folder_bundle_of(path: &Path) -> Option<PathBuf> {
    let parent = path.parent()?;
    let is_text = path.file_stem().is_some_and(|s| s.eq_ignore_ascii_case("text"));
    (is_text && kind_of(parent) == Kind::Folder).then(|| parent.to_path_buf())
}

/// info.json 을 갱신한 글(남의 키는 그대로, 원본 `MdBundleInfoJson`).
/// - 더 높은 판은 낮추지 않는다(모르는 판이면 아는 키만 채운다).
/// - 만든 앱(`creatorIdentifier`)은 처음 만든 쪽이다 — 남이 만든 묶음을 고쳐 저장했다고 우리 이름으로 바꾸지 않는다.
pub fn info_json(existing: &str) -> String {
    let mut obj: Map<String, Value> = serde_json::from_str::<Value>(existing).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
    if obj.get("version").and_then(Value::as_u64).is_none_or(|v| v < VERSION) {
        obj.insert("version".into(), Value::from(VERSION));
    }
    if obj.get("type").and_then(Value::as_str).is_none_or(str::is_empty) {
        obj.insert("type".into(), Value::from(MARKDOWN_UTI));
    }
    obj.entry("transient").or_insert(Value::Bool(false));
    if obj.get("creatorIdentifier").and_then(Value::as_str).is_none_or(str::is_empty) {
        obj.insert("creatorIdentifier".into(), Value::from(CREATOR_ID));
    }
    serde_json::to_string_pretty(&Value::Object(obj)).unwrap_or_default()
}

/// 이 폴더가 묶음으로 보이는가(info.json 이나 본문 `text.*` 가 있다). 저장이 바꿔 끼울 폴더를 가릴 때 쓴다.
pub fn looks_like_bundle(folder: &Path) -> bool {
    folder.join(INFO).is_file() || find_text_file(folder).is_some()
}

/// `dest` 옆 겹치지 않는 임시 이름(`이름.~태그xxxxxxxx`). 폴더 묶음은 여기서 다 지은 뒤 바꿔 끼운다.
pub fn sibling_temp(dest: &Path, tag: &str) -> PathBuf {
    let base = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0) as u64 ^ u64::from(std::process::id());
    (0u64..)
        .map(|i| dest.with_file_name(format!("{base}.~{tag}{:08x}", (seed.wrapping_add(i.wrapping_mul(0x9E37_79B9))) & 0xFFFF_FFFF)))
        .find(|p| !p.exists())
        .unwrap_or_else(|| dest.with_file_name(format!("{base}.~{tag}")))
}

/// 다 지은 폴더 `staged` 를 `dest` 로 바꿔 끼운다(원본 `SaveBundle` 폴더 갈래). 옛 `dest` 는 옆으로 비켰다가
/// 끼우면 지우고, 끼우지 못하면 되돌린다. 묶음이 아닌 폴더는 덮지 않는다(엉뚱한 폴더를 지우지 않게).
pub fn install_folder(staged: &Path, dest: &Path) -> Result<(), BundleError> {
    let mut old = None;
    if dest.exists() {
        if dest.is_dir() && !looks_like_bundle(dest) {
            return Err(BundleError::NotBundle);
        }
        let aside = sibling_temp(dest, "old");
        std::fs::rename(dest, &aside)?;
        old = Some(aside);
    }
    if let Err(e) = std::fs::rename(staged, dest) {
        if let Some(o) = &old {
            let _ = std::fs::rename(o, dest);
        }
        return Err(e.into());
    }
    if let Some(o) = old {
        let _ = if o.is_dir() { std::fs::remove_dir_all(&o) } else { std::fs::remove_file(&o) };
    }
    Ok(())
}

/// 뿌리의 info.json 을 갱신해 쓴다.
pub fn write_info(root: &Path) -> std::io::Result<()> {
    let p = root.join(INFO);
    let old = std::fs::read_to_string(&p).unwrap_or_default();
    lumi_atomic::atomic_write(&p, info_json(&old).as_bytes())
}

/// 텍스트팩을 `dest` 에 풀고 묶음의 자리를 돌려준다.
pub fn extract_pack(pack: &Path, dest: &Path) -> Result<Layout, BundleError> {
    let file = std::fs::File::open(pack)?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| BundleError::Zip(e.to_string()))?;
    if zip.len() > MAX_ENTRIES {
        return Err(BundleError::TooLarge);
    }
    std::fs::create_dir_all(dest)?;
    // 묶음이 인터넷에서 왔다는 표시(MOTW)를 푼 파일마다 물려준다(탐색기 「압축 풀기」와 같게, docs/93)
    let zone = zone_identifier(pack);
    let mut total: u64 = 0;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| BundleError::Zip(e.to_string()))?;
        let name = entry.name().to_string();
        if !is_safe_entry(&name) {
            return Err(BundleError::Unsafe(name));
        }
        // 심볼릭 링크 항목은 풀지 않는다(풀 폴더 밖을 가리킬 수 있다)
        if entry.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
            return Err(BundleError::Unsafe(name));
        }
        let rel: PathBuf = Path::new(&name.replace('\\', "/")).components().filter(|c| matches!(c, Component::Normal(_))).collect();
        let out = dest.join(&rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        // 선언된 크기를 믿지 않고 읽으며 센다
        let mut buf = Vec::new();
        let limit = MAX_UNPACKED.saturating_sub(total) + 1;
        (&mut entry).take(limit).read_to_end(&mut buf)?;
        total += buf.len() as u64;
        if total > MAX_UNPACKED {
            return Err(BundleError::TooLarge);
        }
        std::fs::write(&out, &buf)?;
        if let Some(z) = &zone {
            mark_zone(&out, z);
        }
    }
    // 뿌리: 본문이 바로 있거나, 감싼 폴더(이름.textbundle) 하나 안에 있다
    if let Some(text_file) = find_text_file(dest) {
        return Ok(Layout { root: dest.to_path_buf(), text_file, inner: String::new() });
    }
    // macOS 압축기가 덧붙이는 `__MACOSX/` 는 묶음이 아니다
    let mut subs: Vec<PathBuf> = std::fs::read_dir(dest)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p.file_name().is_none_or(|n| n != "__MACOSX"))
        .collect();
    subs.sort();
    for s in subs {
        if let Some(text_file) = find_text_file(&s) {
            let inner = s.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            return Ok(Layout { root: s, text_file, inner });
        }
    }
    Err(BundleError::NoText)
}

/// `Zone.Identifier` 내용의 상한. 실제는 수백 바이트(`[ZoneTransfer]`·`ZoneId=3`·`ReferrerUrl`·`HostUrl`)다.
#[cfg(windows)]
const MAX_ZONE_BYTES: u64 = 64 * 1024;

/// 원본 묶음 파일의 `:Zone.Identifier` 대체 데이터 스트림(Windows 「웹의 표시」) 내용. 없거나(로컬에서 만든 묶음·
/// ADS 를 모르는 FAT·exFAT·네트워크 볼륨) 너무 크면 `None` — 그때는 아무것도 붙이지 않는다.
/// 다른 OS 는 늘 `None`(macOS `com.apple.quarantine` 확장 속성은 범위 밖 — 붙이려면 `xattr` 로 따로).
#[cfg(windows)]
pub fn zone_identifier(path: &Path) -> Option<Vec<u8>> {
    let file = std::fs::File::open(zone_stream(path)).ok()?;
    let mut buf = Vec::new();
    file.take(MAX_ZONE_BYTES + 1).read_to_end(&mut buf).ok()?;
    (!buf.is_empty() && buf.len() as u64 <= MAX_ZONE_BYTES).then_some(buf)
}

#[cfg(not(windows))]
pub fn zone_identifier(_path: &Path) -> Option<Vec<u8>> {
    None
}

/// 푼 파일에 같은 `:Zone.Identifier` 를 붙인다. 실패(ADS 를 모르는 볼륨 등)는 풀기를 막지 않는다 — 표시는 덤이고,
/// 실행 계열 파일은 OS 열기 관문(`safe_open`)이 따로 막는다.
#[cfg(windows)]
fn mark_zone(file: &Path, zone: &[u8]) {
    let _ = std::fs::write(zone_stream(file), zone);
}

#[cfg(not(windows))]
fn mark_zone(_file: &Path, _zone: &[u8]) {}

/// `경로:Zone.Identifier` — 파일 이름 뒤에 스트림 이름을 붙인다(`\\?\` 긴 경로에서도 같다).
#[cfg(windows)]
fn zone_stream(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(":Zone.Identifier");
    PathBuf::from(s)
}

/// 뿌리 폴더를 zip 바이트로 묶는다. `inner` 가 있으면 항목을 그 폴더로 감싼다.
pub fn pack_bytes(root: &Path, inner: &str) -> Result<Vec<u8>, BundleError> {
    let mut out = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut out);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut stack = vec![root.to_path_buf()];
        let mut files: Vec<PathBuf> = Vec::new();
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d)?.flatten() {
                let p = e.path();
                // 링크는 따라가지 않는다(묶음 밖 파일을 싣거나 고리를 돌지 않게)
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_symlink() {
                    continue;
                }
                if ft.is_dir() {
                    stack.push(p);
                } else {
                    files.push(p);
                }
            }
        }
        files.sort();
        for f in files {
            let rel = f.strip_prefix(root).unwrap_or(&f).components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
            let name = if inner.is_empty() { rel } else { format!("{inner}/{rel}") };
            zip.start_file(name, opts).map_err(|e| BundleError::Zip(e.to_string()))?;
            zip.write_all(&std::fs::read(&f)?)?;
        }
        zip.finish().map_err(|e| BundleError::Zip(e.to_string()))?;
    }
    Ok(out.into_inner())
}

/// 뿌리를 묶어 텍스트팩 파일로 원자적으로 쓴다(info.json 을 먼저 갱신).
pub fn save_pack(layout: &Layout, pack: &Path) -> Result<(), BundleError> {
    write_info(&layout.root)?;
    let bytes = pack_bytes(&layout.root, &layout.inner)?;
    lumi_atomic::atomic_write(pack, &bytes)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_and_safe_names() {
        assert_eq!(kind_of(Path::new("a.TextPack")), Kind::Pack);
        assert_eq!(kind_of(Path::new("a.textbundle")), Kind::Folder);
        assert_eq!(kind_of(Path::new("a.md")), Kind::None);
        assert!(is_safe_entry("x.textbundle/assets/a.png"));
        for bad in ["../a", "/etc/x", "C:\\x", "a/../../b", "a\\..\\b", ""] {
            assert!(!is_safe_entry(bad), "{bad}");
        }
        // Windows 장치 이름(확장자 붙은 것 포함)·끝 점·끝 공백
        for bad in ["CON", "assets/nul.png", "x.textbundle/AUX.txt", "prn", "com1.md", "LPT9", "assets/Com3.x.y", "conin$", "assets/a.png.", "assets/a.png ", "dir./a.png", "NUL .txt"] {
            assert!(!is_safe_entry(bad), "{bad}");
        }
        for ok in ["assets/", "x.textbundle/assets/console.png", "comma.md", "com10.md", "lpt.md", "assets/con-1.png", "./a.png", "nulla.txt"] {
            assert!(is_safe_entry(ok), "{ok}");
        }
        assert_eq!(folder_bundle_of(Path::new("d/x.textbundle/text.md")), Some(PathBuf::from("d/x.textbundle")));
        assert_eq!(folder_bundle_of(Path::new("d/x/text.md")), None);
    }

    #[test]
    fn info_keeps_foreign_keys() {
        let s = info_json(r#"{"version":1,"com.other.app":{"x":1},"type":"custom.uti"}"#);
        let v: Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["version"], 2);
        assert_eq!(v["com.other.app"]["x"], 1, "남의 키를 지우지 않는다");
        assert_eq!(v["type"], "custom.uti", "있는 형식은 그대로");
        assert_eq!(v["creatorIdentifier"], CREATOR_ID);
        let fresh: Value = serde_json::from_str(&info_json("not json")).unwrap();
        assert_eq!(fresh["type"], MARKDOWN_UTI);
        assert_eq!(fresh["version"], 2);
        assert_eq!(fresh["transient"], false);
        // 남이 만든 묶음: 만든 앱·더 높은 판·transient 는 그대로
        let other: Value = serde_json::from_str(&info_json(r#"{"version":3,"creatorIdentifier":"net.shinyfrog.bear","transient":true,"net.shinyfrog.bear":{"k":"v"}}"#)).unwrap();
        assert_eq!(other["version"], 3, "높은 판은 낮추지 않는다");
        assert_eq!(other["creatorIdentifier"], "net.shinyfrog.bear", "만든 앱은 그대로");
        assert_eq!(other["transient"], true);
        assert_eq!(other["net.shinyfrog.bear"]["k"], "v");
    }

    #[test]
    fn folder_save_keeps_info_and_assets() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("a.textbundle");
        std::fs::create_dir_all(root.join(ASSETS)).unwrap();
        std::fs::write(root.join(TEXT), "x").unwrap();
        std::fs::write(root.join(ASSETS).join("p.png"), [9u8]).unwrap();
        std::fs::write(root.join(INFO), r#"{"version":2,"creatorIdentifier":"other","x-extra":[1,2]}"#).unwrap();
        write_info(&root).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(root.join(INFO)).unwrap()).unwrap();
        assert_eq!(v["x-extra"][1], 2);
        assert_eq!(v["creatorIdentifier"], "other");
        assert_eq!(std::fs::read(root.join(ASSETS).join("p.png")).unwrap(), [9]);
    }

    #[test]
    fn install_folder_swaps_and_refuses_plain_folders() {
        let t = tempfile::tempdir().unwrap();
        let dest = t.path().join("b.textbundle");
        // 처음: 없는 자리에 끼운다
        let s1 = sibling_temp(&dest, "new");
        std::fs::create_dir_all(&s1).unwrap();
        std::fs::write(s1.join(TEXT), "one").unwrap();
        install_folder(&s1, &dest).unwrap();
        assert_eq!(std::fs::read_to_string(dest.join(TEXT)).unwrap(), "one");
        // 다시: 옛 묶음을 바꿔 끼우고 옆 사본은 남기지 않는다
        let s2 = sibling_temp(&dest, "new");
        std::fs::create_dir_all(&s2).unwrap();
        std::fs::write(s2.join(TEXT), "two").unwrap();
        install_folder(&s2, &dest).unwrap();
        assert_eq!(std::fs::read_to_string(dest.join(TEXT)).unwrap(), "two");
        let left: Vec<_> = std::fs::read_dir(t.path()).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left.len(), 1, "{left:?}");
        // 묶음이 아닌 폴더는 덮지 않는다
        let plain = t.path().join("c.textbundle");
        std::fs::create_dir_all(&plain).unwrap();
        std::fs::write(plain.join("내 파일.docx"), "keep").unwrap();
        let s3 = sibling_temp(&plain, "new");
        std::fs::create_dir_all(&s3).unwrap();
        assert!(matches!(install_folder(&s3, &plain), Err(BundleError::NotBundle)));
        assert!(plain.join("내 파일.docx").is_file());
    }

    #[test]
    fn pack_with_content_at_root_and_macos_junk() {
        let t = tempfile::tempdir().unwrap();
        let pack = t.path().join("x.textpack");
        {
            let f = std::fs::File::create(&pack).unwrap();
            let mut z = zip::ZipWriter::new(f);
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("__MACOSX/n.textbundle/._text.md", o).unwrap();
            z.write_all(b"junk").unwrap();
            z.start_file("n.textbundle/text.markdown", o).unwrap();
            z.write_all(b"# n").unwrap();
            z.start_file("n.textbundle/assets/i.png", o).unwrap();
            z.write_all(b"i").unwrap();
            z.finish().unwrap();
        }
        let l = extract_pack(&pack, &t.path().join("w")).unwrap();
        assert_eq!(l.inner, "n.textbundle");
        assert_eq!(l.text_file.file_name().unwrap(), "text.markdown", "text.* 다른 확장자도 본문");
        assert!(l.root.join("assets/i.png").is_file());
    }

    /// 원본 묶음의 `:Zone.Identifier` 를 푼 파일마다 그대로 붙인다(없으면 붙이지 않는다). Windows 의 ADS 가 필요하다.
    #[cfg(windows)]
    #[test]
    fn extracted_files_inherit_mark_of_the_web() {
        let t = tempfile::tempdir().unwrap();
        let make = |pack: &Path| {
            let f = std::fs::File::create(pack).unwrap();
            let mut z = zip::ZipWriter::new(f);
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("n.textbundle/text.md", o).unwrap();
            z.write_all(b"# n").unwrap();
            z.start_file("n.textbundle/assets/run.bat", o).unwrap();
            z.write_all(b"echo x").unwrap();
            z.finish().unwrap();
        };
        let zone = b"[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://example.com/x.textpack\r\n";
        let pack = t.path().join("web.textpack");
        make(&pack);
        let ads = |p: &Path| PathBuf::from(format!("{}:Zone.Identifier", p.display()));
        if std::fs::write(ads(&pack), zone).is_err() {
            eprintln!("이 볼륨은 ADS 를 지원하지 않아 건너뜀");
            return;
        }
        assert_eq!(zone_identifier(&pack).as_deref(), Some(&zone[..]));
        let l = extract_pack(&pack, &t.path().join("w")).unwrap();
        for f in [l.text_file.clone(), l.root.join("assets/run.bat")] {
            assert_eq!(std::fs::read(ads(&f)).unwrap(), zone, "{}", f.display());
        }
        // 표시 없는 묶음은 아무것도 붙이지 않는다
        let local = t.path().join("local.textpack");
        make(&local);
        assert_eq!(zone_identifier(&local), None);
        let l = extract_pack(&local, &t.path().join("w2")).unwrap();
        assert!(std::fs::metadata(ads(&l.text_file)).is_err());
    }

    #[test]
    fn symlink_entries_are_rejected() {
        let t = tempfile::tempdir().unwrap();
        let pack = t.path().join("l.textpack");
        {
            let f = std::fs::File::create(&pack).unwrap();
            let mut z = zip::ZipWriter::new(f);
            z.add_symlink("assets/link.png", "../../../etc/passwd", zip::write::SimpleFileOptions::default()).unwrap();
            z.start_file("text.md", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"x").unwrap();
            z.finish().unwrap();
        }
        assert!(matches!(extract_pack(&pack, &t.path().join("w")), Err(BundleError::Unsafe(_))));
    }

    #[test]
    fn pack_round_trip_keeps_inner_folder() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("src");
        std::fs::create_dir_all(src.join(ASSETS)).unwrap();
        std::fs::write(src.join(TEXT), "# 제목\n![](assets/a.png)\n").unwrap();
        std::fs::write(src.join(ASSETS).join("a.png"), [1u8, 2, 3]).unwrap();
        let layout = Layout { root: src.clone(), text_file: src.join(TEXT), inner: "문서.textbundle".into() };
        let pack = t.path().join("문서.textpack");
        save_pack(&layout, &pack).unwrap();
        let back = extract_pack(&pack, &t.path().join("work")).unwrap();
        assert_eq!(back.inner, "문서.textbundle");
        assert_eq!(std::fs::read_to_string(&back.text_file).unwrap(), "# 제목\n![](assets/a.png)\n");
        assert_eq!(std::fs::read(back.root.join(ASSETS).join("a.png")).unwrap(), [1, 2, 3]);
        assert!(back.root.join(INFO).is_file());
        // 감싸지 않은 묶음
        let flat = t.path().join("flat.textpack");
        save_pack(&Layout { inner: String::new(), ..layout }, &flat).unwrap();
        let b2 = extract_pack(&flat, &t.path().join("work2")).unwrap();
        assert!(b2.inner.is_empty());
        assert_eq!(open_folder(&b2.root).unwrap().text_file, b2.text_file);
    }

    #[test]
    fn unsafe_zip_is_rejected() {
        let t = tempfile::tempdir().unwrap();
        let pack = t.path().join("bad.textpack");
        {
            let f = std::fs::File::create(&pack).unwrap();
            let mut z = zip::ZipWriter::new(f);
            z.start_file("../evil.md", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"x").unwrap();
            z.finish().unwrap();
        }
        assert!(matches!(extract_pack(&pack, &t.path().join("w")), Err(BundleError::Unsafe(_))));
        assert!(!t.path().join("evil.md").exists());
        // 본문 없는 묶음
        let empty = t.path().join("empty.textpack");
        {
            let f = std::fs::File::create(&empty).unwrap();
            let mut z = zip::ZipWriter::new(f);
            z.start_file("info.json", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"{}").unwrap();
            z.finish().unwrap();
        }
        assert!(matches!(extract_pack(&empty, &t.path().join("w2")), Err(BundleError::NoText)));
    }
}
