//! 업데이트 스테이징(docs/50 3절): zip 내려받기(해시 계산), zip-slip·크기·항목 수 검사 뒤 풀기, 배치·PE 머리 검사.
//! **받은 어떤 코드도 실행하지 않는다.**

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use lumi_rest::{ClientOptions, Request, RestClient, Url};
use sha2::{Digest, Sha256};

use crate::{UpdateError, map_error};

/// 한도.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// zip 크기(바이트).
    pub max_zip: u64,
    /// 푼 크기 합(바이트).
    pub max_total: u64,
    /// 항목 수.
    pub max_entries: usize,
    /// 내려받기 전체 시간.
    pub download_timeout: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self { max_zip: 400 * 1024 * 1024, max_total: 1536 * 1024 * 1024, max_entries: 20_000, download_timeout: Duration::from_secs(30 * 60) }
    }
}

/// 스테이징 실패 이유.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StageError {
    Io(String),
    /// 내려받은 파일 해시가 다르다.
    Hash { expected: String, actual: String },
    /// zip 을 읽을 수 없다.
    Zip(String),
    /// 위험한 항목 이름(zip-slip 등).
    UnsafePath(String),
    TooLarge,
    TooManyEntries,
    /// 배치가 기대와 다르다.
    Layout(String),
    /// 새 실행 파일이 이 플랫폼 PE 가 아니다.
    NotExecutable(String),
    Cancelled,
    /// 내려받기 실패.
    Download(UpdateError),
}

impl std::fmt::Display for StageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StageError::Io(s) => write!(f, "file error: {s}"),
            StageError::Hash { expected, actual } => write!(f, "SHA-256 mismatch (expected {expected}, got {actual})"),
            StageError::Zip(s) => write!(f, "bad zip: {s}"),
            StageError::UnsafePath(s) => write!(f, "unsafe path in zip: {s}"),
            StageError::TooLarge => write!(f, "the package is too large"),
            StageError::TooManyEntries => write!(f, "the package has too many entries"),
            StageError::Layout(s) => write!(f, "unexpected package layout: {s}"),
            StageError::NotExecutable(s) => write!(f, "not a valid executable: {s}"),
            StageError::Cancelled => write!(f, "cancelled"),
            StageError::Download(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for StageError {}

fn io_err(e: io::Error) -> StageError {
    StageError::Io(e.to_string())
}

/// 파일 SHA-256(소문자 16진).
pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// zip 을 `dest`에 내려받으며 SHA-256 을 센다(`<dest>.part`에 쓰고 끝나면 이름 바꾸기). 진행 `(받은, 전체?)`.
/// 주소와 모든 리다이렉트는 `hosts` 안이어야 한다(NetGuard). 돌려주는 값 = 받은 파일의 SHA-256.
pub async fn download(
    url: &str,
    dest: &Path,
    hosts: &[String],
    app_version: &str,
    limits: Limits,
    cancel: Arc<AtomicBool>,
    progress: impl FnMut(u64, Option<u64>),
) -> Result<String, StageError> {
    download_for(crate::AppIdentity::SQLSTUDIO, url, dest, hosts, app_version, limits, cancel, progress).await
}

/// [`download`]와 같되 User-Agent 의 앱 이름을 정한다.
#[allow(clippy::too_many_arguments)]
pub async fn download_for(
    app: crate::AppIdentity,
    url: &str,
    dest: &Path,
    hosts: &[String],
    app_version: &str,
    limits: Limits,
    cancel: Arc<AtomicBool>,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<String, StageError> {
    if !crate::github::asset_url_allowed(url, hosts) {
        return Err(StageError::Download(UpdateError::Refused("asset host is not allowed".into())));
    }
    let parsed = Url::parse(url).map_err(|e| StageError::Download(UpdateError::BadUrl(e.to_string())))?;
    let guard = crate::github::guard_for(hosts).map_err(StageError::Download)?;
    let client = RestClient::new(guard, &ClientOptions { user_agent: app.user_agent(app_version), max_redirects: 5, ..ClientOptions::default() })
        .map_err(|e| StageError::Download(map_error(e)))?;
    if let Some(dir) = dest.parent() {
        fs::create_dir_all(dir).map_err(io_err)?;
    }
    let part = dest.with_extension("part");
    let mut file = File::create(&part).map_err(io_err)?;
    let mut hasher = Sha256::new();
    let mut got: u64 = 0;
    let mut write_err: Option<io::Error> = None;
    let result = client
        .download(
            Request {
                method: "GET".into(),
                url: parsed,
                headers: vec![("Accept".into(), "application/octet-stream".into())],
                body: None,
                timeout: Some(limits.download_timeout),
                max_bytes: usize::try_from(limits.max_zip).unwrap_or(usize::MAX),
            },
            |total, chunk| {
                if cancel.load(Ordering::Relaxed) {
                    return Err("cancelled".into());
                }
                if let Err(e) = file.write_all(chunk) {
                    let msg = e.to_string();
                    write_err = Some(e);
                    return Err(msg);
                }
                hasher.update(chunk);
                got += chunk.len() as u64;
                progress(got, total);
                Ok(())
            },
        )
        .await;
    let fail = |e: StageError| {
        let _ = fs::remove_file(&part);
        Err(e)
    };
    let resp = match result {
        Ok(r) => r,
        Err(_) if cancel.load(Ordering::Relaxed) => return fail(StageError::Cancelled),
        Err(e) => {
            if let Some(w) = write_err {
                return fail(io_err(w));
            }
            let mapped = map_error(e);
            return fail(if mapped == UpdateError::TooLarge { StageError::TooLarge } else { StageError::Download(mapped) });
        }
    };
    if resp.status != 200 {
        return fail(StageError::Download(UpdateError::Status(resp.status)));
    }
    if let Err(e) = file.flush().and_then(|()| file.sync_all()) {
        return fail(io_err(e));
    }
    drop(file);
    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&part, dest).map_err(io_err)?;
    Ok(hex(&hasher.finalize()))
}

/// 받은 해시와 기대 해시 비교(다르면 파일을 지운다).
pub fn verify_hash(path: &Path, actual: &str, expected: &str) -> Result<(), StageError> {
    if actual.eq_ignore_ascii_case(expected.trim()) {
        Ok(())
    } else {
        let _ = fs::remove_file(path);
        Err(StageError::Hash { expected: expected.trim().to_ascii_lowercase(), actual: actual.to_string() })
    }
}

const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6",
    "lpt7", "lpt8", "lpt9",
];

/// zip 항목 이름 → 안전한 경로 조각들. `\`는 `/`로 본다.
pub fn safe_components(name: &str) -> Result<Vec<String>, StageError> {
    let bad = || StageError::UnsafePath(name.chars().take(200).collect());
    if name.is_empty() || name.contains('\0') || name.chars().any(|c| c.is_control()) {
        return Err(bad());
    }
    let norm = name.replace('\\', "/");
    if norm.starts_with('/') || norm.contains(':') {
        return Err(bad());
    }
    let mut out = Vec::new();
    for part in norm.split('/') {
        if part.is_empty() {
            continue;
        }
        if part == "." || part == ".." || part.ends_with('.') || part.ends_with(' ') {
            return Err(bad());
        }
        let stem = part.split('.').next().unwrap_or("").to_ascii_lowercase();
        if RESERVED.contains(&stem.as_str()) {
            return Err(bad());
        }
        out.push(part.to_string());
    }
    if out.is_empty() {
        return Err(bad());
    }
    Ok(out)
}

/// 실행 파일 확장자(배치 검사).
const EXEC_EXT: [&str; 11] = ["exe", "dll", "com", "bat", "cmd", "ps1", "vbs", "js", "msi", "scr", "sys"];
/// 설치 폴더 맨 위에 남은 옛 이름 실행 파일을 지운다(새 판이 시작할 때). 업데이트는 새·바뀐 파일만 놓고, 그것을 수행하는 보조
/// 실행은 **옛 판**이라 폐기를 모른다. 대신하는 파일이 옆에 있을 때만 지운다(개발 target 폴더의 cargo 이름, 옛 판만 있는 폴더는
/// 그대로). 잡혀 있어 못 지운 것은 다음 시작에 다시 한다. 돌려주는 값 = 지운 수.
pub fn remove_retired(app: crate::AppIdentity, install_dir: &Path) -> usize {
    if !install_dir.join(app.main_exe()).is_file() {
        return 0;
    }
    app.retired_executables
        .iter()
        .filter(|(old, new)| {
            let old = install_dir.join(old);
            install_dir.join(new).is_file() && old.is_file() && fs::remove_file(old).is_ok()
        })
        .count()
}

/// 주 실행 파일 이름(이 플랫폼).
pub fn main_exe_name() -> &'static str {
    if cfg!(windows) { "SQLStudio.exe" } else { "SQLStudio" }
}

/// zip 을 `dest`에 푼다(맨 위 폴더 하나는 벗긴다). 돌려주는 값 = 푼 파일의 상대 경로(`/` 구분).
pub fn extract(zip_path: &Path, dest: &Path, limits: Limits, cancel: &AtomicBool) -> Result<Vec<String>, StageError> {
    let meta = fs::metadata(zip_path).map_err(io_err)?;
    if meta.len() > limits.max_zip {
        return Err(StageError::TooLarge);
    }
    let file = File::open(zip_path).map_err(io_err)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| StageError::Zip(e.to_string()))?;
    if archive.len() > limits.max_entries {
        return Err(StageError::TooManyEntries);
    }
    // 1단계: 이름·종류·선언 크기 검사(아무것도 쓰기 전에)
    let mut entries: Vec<(usize, Vec<String>, bool)> = Vec::new();
    let mut declared: u64 = 0;
    for i in 0..archive.len() {
        let e = archive.by_index_raw(i).map_err(|e| StageError::Zip(e.to_string()))?;
        if e.is_symlink() {
            return Err(StageError::UnsafePath(e.name().chars().take(200).collect()));
        }
        let comps = safe_components(e.name())?;
        declared = declared.saturating_add(e.size());
        if declared > limits.max_total {
            return Err(StageError::TooLarge);
        }
        entries.push((i, comps, e.is_dir()));
    }
    // 맨 위 폴더 하나 벗기기: 모든 항목이 같은 첫 조각 아래에 있고 그 조각이 폴더일 때
    let strip = match entries.first() {
        Some((_, c, _)) if !c.is_empty() => {
            let first = c[0].clone();
            let all_under = entries.iter().all(|(_, c, dir)| c[0].eq_ignore_ascii_case(&first) && (c.len() > 1 || *dir));
            all_under.then_some(first)
        }
        _ => None,
    };
    fs::create_dir_all(dest).map_err(io_err)?;
    let mut written: u64 = 0;
    let mut files = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (i, comps, is_dir) in entries {
        if cancel.load(Ordering::Relaxed) {
            return Err(StageError::Cancelled);
        }
        let comps: Vec<String> = if strip.is_some() { comps[1..].to_vec() } else { comps };
        if comps.is_empty() {
            continue;
        }
        let rel = comps.join("/");
        let target = comps.iter().fold(dest.to_path_buf(), |p, c| p.join(c));
        if is_dir {
            fs::create_dir_all(&target).map_err(io_err)?;
            continue;
        }
        if !seen.insert(rel.to_ascii_lowercase()) {
            return Err(StageError::UnsafePath(format!("duplicate entry {rel}")));
        }
        if let Some(dir) = target.parent() {
            fs::create_dir_all(dir).map_err(io_err)?;
        }
        let mut e = archive.by_index(i).map_err(|e| StageError::Zip(e.to_string()))?;
        let mut out = File::create(&target).map_err(io_err)?;
        let mut buf = vec![0u8; 128 * 1024];
        loop {
            let n = e.read(&mut buf).map_err(|e| StageError::Zip(e.to_string()))?;
            if n == 0 {
                break;
            }
            written += n as u64;
            if written > limits.max_total {
                return Err(StageError::TooLarge);
            }
            out.write_all(&buf[..n]).map_err(io_err)?;
        }
        files.push(rel);
    }
    files.sort();
    Ok(files)
}

/// 푼 파일 배치 검사: 주 실행 파일이 맨 위에 있고, 실행 파일 확장자는 맨 위 알려진 이름만.
pub fn check_layout(files: &[String]) -> Result<(), StageError> {
    check_layout_for(crate::AppIdentity::SQLSTUDIO, files)
}

/// [`check_layout`]와 같되 앱(주 실행 파일·허용 실행 파일)을 정한다.
pub fn check_layout_for(app: crate::AppIdentity, files: &[String]) -> Result<(), StageError> {
    let main = app.main_exe();
    let known_main = format!("{}.exe", app.name);
    if !files.iter().any(|f| *f == main) {
        return Err(StageError::Layout(format!("{main} is missing")));
    }
    for f in files {
        let ext = f.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        if EXEC_EXT.contains(&ext.as_str()) && *f != known_main && !app.allows(f) {
            return Err(StageError::Layout(format!("unexpected executable {f}")));
        }
    }
    Ok(())
}

/// PE 머리의 기계 종류(`MZ` → `PE\0\0` → Machine). PE 가 아니면 `None`.
pub fn pe_machine(head: &[u8]) -> Option<u16> {
    if head.len() < 0x40 || &head[..2] != b"MZ" {
        return None;
    }
    let off = u32::from_le_bytes(head[0x3c..0x40].try_into().ok()?) as usize;
    let sig = head.get(off..off + 6)?;
    if &sig[..4] != b"PE\0\0" {
        return None;
    }
    Some(u16::from_le_bytes([sig[4], sig[5]]))
}

/// 이 빌드의 PE 기계 종류.
pub fn current_machine() -> Option<u16> {
    if cfg!(target_arch = "x86_64") {
        Some(0x8664)
    } else if cfg!(target_arch = "aarch64") {
        Some(0xAA64)
    } else if cfg!(target_arch = "x86") {
        Some(0x014c)
    } else {
        None
    }
}

/// 새 주 실행 파일이 이 플랫폼 PE 인가(Windows 만, 실행하지 않고 머리만 읽는다).
pub fn check_executable(path: &Path) -> Result<(), StageError> {
    if !cfg!(windows) {
        return Ok(());
    }
    let mut head = vec![0u8; 4096];
    let mut f = File::open(path).map_err(io_err)?;
    let n = f.read(&mut head).map_err(io_err)?;
    head.truncate(n);
    match (pe_machine(&head), current_machine()) {
        (Some(m), Some(want)) if m == want => Ok(()),
        (Some(m), _) => Err(StageError::NotExecutable(format!("machine 0x{m:04x}"))),
        (None, _) => Err(StageError::NotExecutable("no PE header".into())),
    }
}

/// 폴더에 파일을 쓸 수 있는가(임시 파일을 만들고 지운다).
pub fn dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".lumi-update-probe-{}", std::process::id()));
    let ok = File::create(&probe).and_then(|mut f| f.write_all(b"x")).is_ok();
    let _ = fs::remove_file(&probe);
    ok && !probe.exists()
}

/// 받은 zip 을 검사해 `payload`에 푼다(해시 → 풀기 → 배치 → PE). 돌려주는 값 = 파일 목록.
pub fn unpack_verified(zip_path: &Path, payload: &Path, expected_sha256: &str, limits: Limits, cancel: &AtomicBool) -> Result<Vec<String>, StageError> {
    unpack_verified_for(crate::AppIdentity::SQLSTUDIO, zip_path, payload, expected_sha256, limits, cancel)
}

/// [`unpack_verified`]와 같되 앱(배치 검사·주 실행 파일)을 정한다.
pub fn unpack_verified_for(app: crate::AppIdentity, zip_path: &Path, payload: &Path, expected_sha256: &str, limits: Limits, cancel: &AtomicBool) -> Result<Vec<String>, StageError> {
    let actual = sha256_file(zip_path).map_err(io_err)?;
    verify_hash(zip_path, &actual, expected_sha256)?;
    if payload.exists() {
        fs::remove_dir_all(payload).map_err(io_err)?;
    }
    let files = match extract(zip_path, payload, limits, cancel) {
        Ok(f) => f,
        Err(e) => {
            let _ = fs::remove_dir_all(payload);
            return Err(e);
        }
    };
    let checked = check_layout_for(app, &files).and_then(|()| check_executable(&payload.join(app.main_exe())));
    if let Err(e) = checked {
        let _ = fs::remove_dir_all(payload);
        return Err(e);
    }
    Ok(files)
}

/// `update/` 아래 낡은 판 폴더를 지운다(`keep` 이름은 남긴다). 지운 수.
pub fn clean_old(update_root: &Path, keep: Option<&str>) -> usize {
    let Ok(rd) = fs::read_dir(update_root) else { return 0 };
    let mut n = 0;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if Some(name.as_str()) == keep || !e.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        if crate::parse_version(&name).is_ok() && fs::remove_dir_all(e.path()).is_ok() {
            n += 1;
        }
    }
    n
}

/// 데이터 폴더 아래 스테이징 폴더 `update/<판>`.
pub fn stage_dir(data_dir: &Path, version: &str) -> PathBuf {
    data_dir.join("update").join(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_checked_for_zip_slip() {
        assert_eq!(safe_components("SQLStudio/resources/x.db").unwrap(), ["SQLStudio", "resources", "x.db"]);
        assert_eq!(safe_components("a\\b.txt").unwrap(), ["a", "b.txt"]);
        for bad in ["../x", "a/../../x", "/etc/passwd", "C:/x", "C:x", "a/b.txt:ads", "\\\\server\\s", "a/./b", "", "a/CON", "a/nul.txt", "a/b.", "a/b ", "a\u{1}b"] {
            assert!(safe_components(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn layout_requires_main_exe_and_known_executables() {
        let main = main_exe_name().to_string();
        assert!(check_layout(&[main.clone(), "resources/a.db".into(), "SQLStudio.Script.exe".into()]).is_ok());
        assert!(check_layout(&["resources/a.db".into()]).is_err());
        assert!(check_layout(&[main.clone(), "evil.exe".into()]).is_err());
        assert!(check_layout(&[main.clone(), "resources/x.dll".into()]).is_err());
        assert!(check_layout(&[main, "resources/SQLStudio.Script.exe".into()]).is_err(), "알려진 이름도 맨 위에만");
    }

    #[test]
    fn old_names_and_dlls_are_not_in_a_new_layout() {
        let check = |f: &str| check_layout(&[main_exe_name().to_string(), f.to_string()]);
        assert!(check("SQLStudio.MCP.exe").is_ok());
        for bad in ["lumi-script.exe", "lumi-mcp-bridge.exe", "dwrite.dll"] {
            assert!(check(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn scripts_are_allowed_only_directly_in_the_script_dir() {
        let app = crate::AppIdentity::new("App", &["App.MCP.exe"]).with_script_dir("resources/plugins");
        let check = |f: &str| check_layout_for(app, &[app.main_exe(), f.to_string()]);
        assert!(check("resources/plugins/link-check.js").is_ok());
        for bad in [
            "resources/plugins/.js",
            "resources/plugins/sub/x.js",
            "resources/plugins/x.exe",
            "resources/plugins/x.dll",
            "resources/plugins/x.JS",
            "resources/plugins-evil/x.js",
            "resources/pluginsx.js",
            "resources/x.js",
            "Resources/Plugins/x.js",
            "x.js",
        ] {
            assert!(check(bad).is_err(), "{bad}");
        }
        assert!(check_layout(&[main_exe_name().to_string(), "resources/plugins/x.js".into()]).is_err(), "SQLStudio 에는 그 자리가 없다");
    }

    #[test]
    fn retired_executables_go_only_next_to_their_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let app = crate::AppIdentity::SQLSTUDIO;
        let put = |name: &str| fs::write(dir.path().join(name), b"x").unwrap();
        let has = |name: &str| dir.path().join(name).exists();
        put("lumi-script.exe");
        put("lumi-script-task.exe");
        put("lumi-mcp-bridge.exe");
        put("my-tool.exe");
        assert_eq!(remove_retired(app, dir.path()), 0, "SQLStudio 폴더가 아니다");
        put(&app.main_exe());
        assert_eq!(remove_retired(app, dir.path()), 0, "새 이름이 없으면 그대로(개발 폴더·옛 판)");
        put("SQLStudio.Script.exe");
        assert_eq!(remove_retired(app, dir.path()), 2);
        assert!(!has("lumi-script.exe") && !has("lumi-script-task.exe") && has("lumi-mcp-bridge.exe"));
        put("SQLStudio.MCP.exe");
        assert_eq!(remove_retired(app, dir.path()), 1);
        assert!(has("my-tool.exe") && has("SQLStudio.Script.exe") && has("SQLStudio.MCP.exe"));
    }

    #[test]
    fn pe_header_machine_is_read() {
        let mut b = vec![0u8; 0x100];
        b[..2].copy_from_slice(b"MZ");
        b[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        b[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
        assert_eq!(pe_machine(&b), Some(0x8664));
        assert_eq!(pe_machine(b"not an exe at all, definitely not a portable executable header"), None);
        b[0x80] = b'X';
        assert_eq!(pe_machine(&b), None);
    }
}
