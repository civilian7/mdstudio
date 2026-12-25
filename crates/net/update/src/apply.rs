//! 종료 뒤 적용(docs/50 4절). 앱이 끝날 때 **지금 판 실행 파일의 사본**을 `--apply-update <plan.json>`으로 띄우고,
//! 그 사본이 [`run`]을 부른다: 옛 프로세스가 끝나기를 기다림 → 파일마다 `.lumi-old`로 옮기고 새 파일로 바꿈 →
//! 하나라도 실패하면 모두 되돌림 → 새 판(실패면 옛 판)을 다시 띄움. 셸·스크립트는 쓰지 않는다(인수는 배열).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// 계획 파일 판. 2 = 파일별 SHA-256(`sha256`)이 들어간 판(docs/93 M11) — 1 은 더 받지 않는다.
pub const PLAN_VERSION: u32 = 2;
/// 계획 파일 이름(스테이징 `<update_root>/<판>/plan.json`).
pub const PLAN_FILE: &str = "plan.json";
/// 스테이징 뿌리 폴더 이름(`<설정 폴더>/update`).
pub const UPDATE_DIR: &str = "update";
/// 옛 파일 꼬리.
pub const OLD_SUFFIX: &str = ".lumi-old";
/// 새 파일 꼬리(복사 중).
pub const NEW_SUFFIX: &str = ".lumi-new";
/// 보조 모드 인수.
pub const APPLY_ARG: &str = "--apply-update";
/// 성공 뒤 새 판 인수(`--updated-from=<옛 판>`).
pub const UPDATED_ARG: &str = "--updated-from=";
/// 실패 뒤 옛 판 인수(`--update-failed=<까닭>`).
pub const FAILED_ARG: &str = "--update-failed=";

/// 적용 계획(앱이 쓰고 보조 모드가 읽는다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub plan_version: u32,
    /// 끝나기를 기다릴 옛 프로세스.
    pub pid: u32,
    /// 설치 폴더(주 실행 파일이 있는 폴더).
    pub install_dir: PathBuf,
    /// 푼 새 판(스테이징 `payload`).
    pub payload_dir: PathBuf,
    /// 바꿀 파일(상대 경로, `/` 구분).
    pub files: Vec<String>,
    /// 주 실행 파일 이름(다시 띄울 것).
    pub exe: String,
    pub from_version: String,
    pub to_version: String,
    /// 기록 파일.
    pub log: PathBuf,
    /// 못 지운 `.lumi-old` 목록을 적을 파일(다음 시작에 지운다).
    pub cleanup_list: PathBuf,
    /// 파일별 SHA-256(상대 경로 → 소문자 16진). 계획을 쓸 때 `payload` 에서 잰다. 적용 때 검사 단계와 복사한 뒤 두 번 다시 잰다
    /// (스테이징을 쓸 수 있는 다른 프로세스가 검사와 복사 사이에 바꿔치기하는 것 막기).
    #[serde(default)]
    pub sha256: std::collections::BTreeMap<String, String>,
}

/// `payload` 의 파일마다 SHA-256 을 잰다(계획에 넣는다).
pub fn hash_files(payload_dir: &Path, files: &[String]) -> std::io::Result<std::collections::BTreeMap<String, String>> {
    let mut out = std::collections::BTreeMap::new();
    for f in files {
        let p = f.split('/').fold(payload_dir.to_path_buf(), |p, c| p.join(c));
        out.insert(f.clone(), crate::stage::sha256_file(&p)?);
    }
    Ok(out)
}

/// UNC·장치 경로(`\\server\share`, `\\?\UNC\…`, `\\.\…`)인가. 업데이트 계획의 경로는 모두 로컬이어야 한다.
pub fn is_unc(p: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        if let Some(Component::Prefix(pre)) = p.components().next() {
            return matches!(pre.kind(), Prefix::UNC(..) | Prefix::VerbatimUNC(..) | Prefix::DeviceNS(..));
        }
        let s = p.as_os_str().to_string_lossy();
        s.starts_with("\\\\") || s.starts_with("//")
    }
    #[cfg(not(windows))]
    {
        let _ = p;
        false
    }
}

/// 두 경로가 같은 곳인가(있으면 정규화해서 비교, 없으면 글 그대로 — Windows 는 대소문자 무시).
fn same_path(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y || (cfg!(windows) && x.to_string_lossy().eq_ignore_ascii_case(&y.to_string_lossy())),
        _ => a == b || (cfg!(windows) && a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())),
    }
}

/// 같은 폴더의 같은 이름인가(파일이 아직 없어도 된다 — 폴더만 정규화).
fn same_file_in(dir: &Path, name: &str, p: &Path) -> bool {
    p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name)) && p.parent().is_some_and(|d| same_path(d, dir))
}

/// 보조 실행의 자리 검사(docs/93 M11): 보조 실행은 앱이 끝날 때 **지금 실행 파일의 사본**을 계획 옆에 두고 띄운 것이다. 그래서
/// - 계획 파일은 `…/update/<판>/plan.json` 이고 보조 실행 파일과 같은 폴더에 있다(설치 폴더의 실행 파일을 `--apply-update`로 바로
///   부르면 거절 — 남이 만든 계획을 설치된 앱이 대신 적용하는 길을 막는다),
/// - `payload`·기록·정리 목록은 그 스테이징 자리이고,
/// - 설치 폴더의 주 실행 파일은 보조 실행 파일과 **같은 바이트**다(= 사본을 만든 그 실행 파일이 있는 폴더 — 설치 폴더가 지금 실행
///   파일 폴더와 같다는 확인),
/// - 어느 경로도 UNC 가 아니다.
pub fn validate_location(plan_path: &Path, plan: &Plan, helper_exe: &Path) -> Result<(), ApplyError> {
    let bad = |s: &str| Err(ApplyError::BadPlan(s.to_string()));
    for p in [plan_path, &plan.install_dir, &plan.payload_dir, &plan.log, &plan.cleanup_list, helper_exe] {
        if is_unc(p) {
            return bad("network (UNC) paths are not allowed");
        }
        if !p.is_absolute() {
            return bad("paths must be absolute");
        }
    }
    let Some(stage_dir) = plan_path.parent() else { return bad("no stage folder") };
    if !plan_path.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(PLAN_FILE)) {
        return bad("unexpected plan file name");
    }
    let Some(update_root) = stage_dir.parent() else { return bad("no update folder") };
    if !update_root.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(UPDATE_DIR)) {
        return bad("the plan is not under the update folder");
    }
    if !helper_exe.parent().is_some_and(|d| same_path(d, stage_dir)) {
        return bad("the helper must run from the stage folder");
    }
    if !same_path(&plan.payload_dir, &stage_dir.join("payload")) {
        return bad("unexpected payload folder");
    }
    if !same_file_in(update_root, "apply.log", &plan.log) || !same_file_in(update_root, "pending-cleanup.json", &plan.cleanup_list) {
        return bad("unexpected log or cleanup file");
    }
    let installed = crate::stage::sha256_file(&plan.install_dir.join(&plan.exe)).map_err(|e| ApplyError::BadPlan(e.to_string()))?;
    let helper = crate::stage::sha256_file(helper_exe).map_err(|e| ApplyError::BadPlan(e.to_string()))?;
    if installed != helper {
        return bad("the install folder is not the folder of the running executable");
    }
    Ok(())
}

/// 적용 실패 이유(새로 띄운 판에 `--update-failed=<코드>`로 넘긴다).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyError {
    /// 계획 파일이 없거나 틀리다.
    BadPlan(String),
    /// 옛 프로세스가 끝나지 않았다.
    StillRunning,
    /// 파일을 바꾸지 못해 모두 되돌렸다(잠긴 파일 등).
    RolledBack(String),
    /// 되돌리기마저 일부 실패했다(설치가 섞였을 수 있다).
    RollbackFailed(String),
    /// 바꾼 뒤 새 판을 띄우지 못해 모두 되돌렸다.
    LaunchFailed(String),
}

impl ApplyError {
    /// 인수로 넘기는 짧은 코드.
    pub fn code(&self) -> &'static str {
        match self {
            ApplyError::BadPlan(_) => "plan",
            ApplyError::StillRunning => "running",
            ApplyError::RolledBack(_) => "locked",
            ApplyError::RollbackFailed(_) => "rollback",
            ApplyError::LaunchFailed(_) => "launch",
        }
    }
}

impl std::fmt::Display for ApplyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApplyError::BadPlan(s) => write!(f, "bad plan: {s}"),
            ApplyError::StillRunning => write!(f, "the old process did not exit"),
            ApplyError::RolledBack(s) => write!(f, "rolled back: {s}"),
            ApplyError::RollbackFailed(s) => write!(f, "rollback failed: {s}"),
            ApplyError::LaunchFailed(s) => write!(f, "could not start the new version: {s}"),
        }
    }
}

/// 계획을 쓴다(원자적: 임시 파일 → 이름 바꾸기).
pub fn write_plan(path: &Path, plan: &Plan) -> std::io::Result<()> {
    let text = serde_json::to_vec_pretty(plan).map_err(std::io::Error::other)?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}

/// 계획을 읽는다.
pub fn read_plan(path: &Path) -> Result<Plan, ApplyError> {
    let bytes = fs::read(path).map_err(|e| ApplyError::BadPlan(e.to_string()))?;
    serde_json::from_slice(&bytes).map_err(|e| ApplyError::BadPlan(e.to_string()))
}

fn rel_ok(rel: &str) -> bool {
    crate::stage::safe_components(rel).is_ok_and(|c| c.join("/") == rel)
}

/// 계획 검사: 판·설치 폴더의 주 실행 파일·상대 경로·새 파일이 모두 있는가.
pub fn validate(plan: &Plan) -> Result<(), ApplyError> {
    let bad = |s: &str| Err(ApplyError::BadPlan(s.to_string()));
    if plan.plan_version != PLAN_VERSION {
        return bad("unknown plan version");
    }
    if !plan.install_dir.is_absolute() || !plan.payload_dir.is_absolute() {
        return bad("paths must be absolute");
    }
    if is_unc(&plan.install_dir) || is_unc(&plan.payload_dir) {
        return bad("network (UNC) paths are not allowed");
    }
    // 새 판이 지금 판보다 높아야 한다(다운그레이드·같은 판 다시 깔기 거절)
    match (crate::parse_version(&plan.from_version), crate::parse_version(&plan.to_version)) {
        (Ok(from), Ok(to)) if to > from => {}
        _ => return bad("the new version is not newer than the running one"),
    }
    if !rel_ok(&plan.exe) || plan.exe.contains('/') {
        return bad("bad executable name");
    }
    if !plan.install_dir.join(&plan.exe).is_file() {
        return bad("the install folder has no main executable");
    }
    if !plan.files.iter().any(|f| f == &plan.exe) {
        return bad("the new version has no main executable");
    }
    // 새 주 실행 파일이 이 플랫폼 PE 인가(머리만 읽고 실행하지 않는다). 아니면 아무것도 바꾸지 않는다
    if crate::stage::check_executable(&plan.payload_dir.join(&plan.exe)).is_err() {
        return bad("the new main executable is not a valid program for this platform");
    }
    if plan.files.is_empty() || plan.files.len() > 20_000 {
        return bad("bad file list");
    }
    for f in &plan.files {
        if !rel_ok(f) {
            return Err(ApplyError::BadPlan(format!("bad path {f}")));
        }
        if !plan.payload_dir.join(f).is_file() {
            return Err(ApplyError::BadPlan(format!("missing {f}")));
        }
        // 파일별 해시: 계획에 있고, 지금 payload 의 파일과 같다
        let Some(want) = plan.sha256.get(f).filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())) else {
            return Err(ApplyError::BadPlan(format!("no hash for {f}")));
        };
        let src = f.split('/').fold(plan.payload_dir.clone(), |p, c| p.join(c));
        match crate::stage::sha256_file(&src) {
            Ok(h) if h.eq_ignore_ascii_case(want) => {}
            _ => return Err(ApplyError::BadPlan(format!("hash mismatch {f}"))),
        }
    }
    if plan.sha256.len() != plan.files.len() {
        return bad("the hash list does not match the file list");
    }
    Ok(())
}

/// 바꾼 기록 한 건(되돌리기용).
struct Done {
    target: PathBuf,
    /// 옛 파일을 옮긴 곳(없던 파일이면 `None`).
    old: Option<PathBuf>,
}

fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

fn retry<T>(tries: u32, delay: Duration, mut f: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let mut last = None;
    for i in 0..tries.max(1) {
        match f() {
            Ok(v) => return Ok(v),
            Err(e) => {
                last = Some(e);
                if i + 1 < tries {
                    std::thread::sleep(delay);
                }
            }
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("retry")))
}

/// 파일 바꾸기 설정(시험은 짧게).
#[derive(Debug, Clone, Copy)]
pub struct ApplyOptions {
    pub tries: u32,
    pub delay: Duration,
}

impl Default for ApplyOptions {
    fn default() -> Self {
        Self { tries: 20, delay: Duration::from_millis(250) }
    }
}

/// 파일을 바꾼다. 하나라도 실패하면 거꾸로 모두 되돌리고 오류. 성공하면 지우지 못한 `.lumi-old` 목록을 돌려준다.
pub fn apply_files(plan: &Plan, opts: ApplyOptions, log: &mut dyn FnMut(&str)) -> Result<Applied, ApplyError> {
    let mut done: Vec<Done> = Vec::new();
    let mut created_dirs: Vec<PathBuf> = Vec::new();
    let mut failure: Option<String> = None;
    for rel in &plan.files {
        let src = rel.split('/').fold(plan.payload_dir.clone(), |p, c| p.join(c));
        let target = rel.split('/').fold(plan.install_dir.clone(), |p, c| p.join(c));
        if let Some(dir) = target.parent()
            && !dir.exists()
        {
            // 새 폴더(되돌릴 때 비어 있으면 지운다)
            let mut missing = Vec::new();
            let mut d = dir.to_path_buf();
            while !d.exists() && d.starts_with(&plan.install_dir) {
                missing.push(d.clone());
                if !d.pop() {
                    break;
                }
            }
            if let Err(e) = fs::create_dir_all(dir) {
                failure = Some(format!("{rel}: {e}"));
                break;
            }
            created_dirs.extend(missing.into_iter().rev());
        }
        let old = if target.exists() {
            let old = with_suffix(&target, OLD_SUFFIX);
            let _ = fs::remove_file(&old);
            match retry(opts.tries, opts.delay, || fs::rename(&target, &old)) {
                Ok(()) => Some(old),
                Err(e) => {
                    failure = Some(format!("{rel}: {e}"));
                    break;
                }
            }
        } else {
            None
        };
        // 옮긴 순간부터 되돌릴 대상(복사가 실패해도 옛 파일을 제자리로)
        done.push(Done { target: target.clone(), old });
        let new = with_suffix(&target, NEW_SUFFIX);
        // 복사한 사본을 다시 재어 계획의 해시와 같을 때만 제자리에 놓는다(검사~복사 사이 바꿔치기 막기)
        let verify = || -> std::io::Result<()> {
            let want = plan.sha256.get(rel).ok_or_else(|| std::io::Error::other("no hash"))?;
            let got = crate::stage::sha256_file(&new)?;
            if got.eq_ignore_ascii_case(want) { Ok(()) } else { Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "hash mismatch after copy")) }
        };
        let copied = retry(opts.tries, opts.delay, || fs::copy(&src, &new).map(|_| ()))
            .and_then(|()| verify())
            .and_then(|()| retry(opts.tries, opts.delay, || fs::rename(&new, &target)));
        if let Err(e) = copied {
            let _ = fs::remove_file(&new);
            failure = Some(format!("{rel}: {e}"));
            break;
        }
        log(&format!("replaced {rel}"));
    }
    let applied = Applied { done, created_dirs, opts };
    if let Some(why) = failure {
        log(&format!("failed: {why}; rolling back {} file(s)", applied.done.len()));
        return Err(match applied.rollback() {
            Ok(()) => ApplyError::RolledBack(why),
            Err(e) => ApplyError::RollbackFailed(e),
        });
    }
    Ok(applied)
}

/// 바꾼 결과(옛 파일 `.lumi-old`를 아직 지우지 않았다). 새 판을 띄운 뒤 [`Applied::commit`], 못 띄우면 [`Applied::rollback`].
pub struct Applied {
    done: Vec<Done>,
    created_dirs: Vec<PathBuf>,
    opts: ApplyOptions,
}

impl Applied {
    /// 거꾸로 모두 되돌린다(새 파일 지우고 옛 파일을 제이름으로, 새로 만든 빈 폴더 지움).
    pub fn rollback(&self) -> Result<(), String> {
        let opts = self.opts;
        let mut rb_errors = Vec::new();
        for d in self.done.iter().rev() {
            if d.target.exists()
                && let Err(e) = retry(opts.tries, opts.delay, || fs::remove_file(&d.target))
            {
                rb_errors.push(format!("{}: {e}", d.target.display()));
                continue;
            }
            if let Some(old) = &d.old
                && let Err(e) = retry(opts.tries, opts.delay, || fs::rename(old, &d.target))
            {
                rb_errors.push(format!("{}: {e}", d.target.display()));
            }
        }
        for dir in self.created_dirs.iter().rev() {
            let _ = fs::remove_dir(dir);
        }
        if rb_errors.is_empty() { Ok(()) } else { Err(rb_errors.join("; ")) }
    }

    /// 확정: 옛 파일을 지운다(실행 중인 다른 사본 등으로 못 지운 것은 돌려줘 다음 시작에 지운다).
    pub fn commit(self) -> Vec<PathBuf> {
        let mut left = Vec::new();
        for d in &self.done {
            if let Some(old) = &d.old
                && fs::remove_file(old).is_err()
            {
                left.push(old.clone());
            }
        }
        left
    }
}

/// 지우지 못한 옛 파일 목록을 적는다(기존 목록에 덧붙임).
pub fn record_leftovers(list: &Path, left: &[PathBuf]) {
    if left.is_empty() {
        return;
    }
    let mut all: Vec<PathBuf> = fs::read(list).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    all.extend(left.iter().cloned());
    if let Ok(text) = serde_json::to_vec_pretty(&all) {
        let _ = fs::write(list, text);
    }
}

/// 다음 시작에 남은 옛 파일을 지운다: 목록의 항목 중 `install_dir` 안이고 `.lumi-old`로 끝나는 것만. 모두 지우면 목록도 지운다.
pub fn cleanup_leftovers(list: &Path, install_dir: &Path) -> usize {
    let Some(all) = fs::read(list).ok().and_then(|b| serde_json::from_slice::<Vec<PathBuf>>(&b).ok()) else { return 0 };
    let mut keep = Vec::new();
    let mut n = 0;
    for p in all {
        let ours = p.starts_with(install_dir) && p.to_string_lossy().ends_with(OLD_SUFFIX);
        if !ours {
            continue;
        }
        if !p.exists() || fs::remove_file(&p).is_ok() {
            n += 1;
        } else {
            keep.push(p);
        }
    }
    if keep.is_empty() {
        let _ = fs::remove_file(list);
    } else if let Ok(text) = serde_json::to_vec_pretty(&keep) {
        let _ = fs::write(list, text);
    }
    n
}

/// 프로세스가 끝나기를 기다린다(끝났으면 `true`).
#[cfg(windows)]
pub fn wait_for_exit(pid: u32, timeout: Duration) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    // SAFETY: OpenProcess 는 실패하면 null 을 돌려준다(이미 끝난 프로세스). 손잡이는 아래에서 닫는다.
    let h = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if h.is_null() {
        return true;
    }
    let ms = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX);
    // SAFETY: h 는 위에서 연 올바른 손잡이다.
    let r = unsafe { WaitForSingleObject(h, ms) };
    // SAFETY: 같은 손잡이를 한 번 닫는다.
    unsafe { CloseHandle(h) };
    r == WAIT_OBJECT_0
}

/// 프로세스가 끝나기를 기다린다(끝났으면 `true`). Unix 는 `/proc/<pid>`(Linux)로 본다.
#[cfg(not(windows))]
pub fn wait_for_exit(pid: u32, timeout: Duration) -> bool {
    let start = std::time::Instant::now();
    let proc_dir = PathBuf::from(format!("/proc/{pid}"));
    if !Path::new("/proc").exists() {
        std::thread::sleep(Duration::from_secs(2).min(timeout));
        return true;
    }
    while proc_dir.exists() {
        if start.elapsed() >= timeout {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

/// 보조 모드 실행에 쓰는 고리(시험은 바꾼다).
pub struct Hooks<'a> {
    pub wait_exit: &'a dyn Fn(u32, Duration) -> bool,
    pub launch: &'a dyn Fn(&Path, &[String]) -> std::io::Result<()>,
    pub opts: ApplyOptions,
    pub wait_timeout: Duration,
}

/// 실제 고리로 띄우기: 분리된 새 프로세스(셸 없음).
///
/// 띄우기 전에 PE 머리(`MZ`→`PE\0\0`→이 플랫폼 기계 종류)를 검사해 **실행 파일이 아니면 띄우지 않고 오류**를 돌려준다.
/// Windows 에서는 손상된 실행 파일을 `CreateProcess`에 넘기면 "지원되지 않는 16비트 응용 프로그램" 같은 **시스템 오류 창**이
/// 뜨므로, 이 스레드의 오류 모드를 `SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX`로 잠깐 바꿔 창 대신 오류(`ERROR_BAD_EXE_FORMAT`
/// 등)를 받는다. 자식은 `CREATE_DEFAULT_ERROR_MODE`로 기본 오류 모드에서 시작한다(앱의 크래시 처리에 영향 없음).
pub fn launch_detached(exe: &Path, args: &[String]) -> std::io::Result<()> {
    crate::stage::check_executable(exe).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
    let mut cmd = std::process::Command::new(exe);
    cmd.args(args);
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_DEFAULT_ERROR_MODE
        cmd.creation_flags(0x0000_0008 | 0x0000_0200 | 0x0400_0000);
    }
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    let _quiet = QuietErrors::new();
    cmd.spawn().map(|_| ())
}

/// 이 스레드에서 시스템 오류 창(심각한 오류·GP 오류 상자)을 끄고, 놓일 때 원래대로 되돌린다.
struct QuietErrors {
    #[cfg(windows)]
    old: u32,
}

impl QuietErrors {
    fn new() -> Self {
        #[cfg(windows)]
        {
            use windows_sys::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetThreadErrorMode};
            let mut old = 0u32;
            // SAFETY: 이 스레드의 오류 모드만 바꾸고 이전 값을 받는다(Drop 에서 되돌린다).
            unsafe { SetThreadErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX, &mut old) };
            QuietErrors { old }
        }
        #[cfg(not(windows))]
        QuietErrors {}
    }
}

impl Drop for QuietErrors {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            use windows_sys::Win32::System::Diagnostics::Debug::SetThreadErrorMode;
            // SAFETY: new 에서 받은 원래 값으로 되돌린다.
            unsafe { SetThreadErrorMode(self.old, std::ptr::null_mut()) };
        }
    }
}

/// 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// 바꿨고 새 판을 띄웠다.
    Applied,
    /// 실패해 되돌리고 옛 판을 띄웠다(또는 띄우지 않았다 — 옛 판이 아직 떠 있을 때).
    Failed(ApplyError),
}

fn append_log(path: &Path, line: &str) {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "{now} {line}");
    }
}

/// 계획 파일로 적용한다(보조 모드 본체). 고리로 기다리기·띄우기를 바꿀 수 있다.
pub fn run_with(plan_path: &Path, hooks: &Hooks<'_>) -> Outcome {
    let plan = match read_plan(plan_path).and_then(|p| validate(&p).map(|()| p)) {
        Ok(p) => p,
        Err(e) => {
            // 계획을 못 믿으면 아무것도 바꾸지 않는다. 기록 위치도 모르므로 계획 옆에만 남긴다.
            append_log(&plan_path.with_file_name("apply.log"), &format!("plan rejected: {e}"));
            return Outcome::Failed(e);
        }
    };
    let mut log = |s: &str| append_log(&plan.log, s);
    log(&format!("apply {} -> {} in {}", plan.from_version, plan.to_version, plan.install_dir.display()));
    if !(hooks.wait_exit)(plan.pid, hooks.wait_timeout) {
        log("the old process is still running; nothing changed");
        return Outcome::Failed(ApplyError::StillRunning);
    }
    let exe = plan.install_dir.join(&plan.exe);
    match apply_files(&plan, hooks.opts, &mut log) {
        Ok(applied) => match (hooks.launch)(&exe, &[format!("{UPDATED_ARG}{}", plan.from_version)]) {
            Ok(()) => {
                let left = applied.commit();
                record_leftovers(&plan.cleanup_list, &left);
                log(&format!("done; {} old file(s) left for cleanup", left.len()));
                Outcome::Applied
            }
            Err(e) => {
                // 새 판을 띄우지 못하면(실행 파일 형식 오류 등) 모두 되돌리고 옛 판을 띄운다
                log(&format!("launching the new version failed: {e}; rolling back"));
                let err = match applied.rollback() {
                    Ok(()) => ApplyError::LaunchFailed(e.to_string()),
                    Err(rb) => ApplyError::RollbackFailed(rb),
                };
                if let Err(e2) = (hooks.launch)(&exe, &[format!("{FAILED_ARG}{}", err.code())]) {
                    log(&format!("relaunching the old version failed: {e2}"));
                }
                Outcome::Failed(err)
            }
        },
        Err(e) => {
            log(&format!("{e}"));
            if let Err(err) = (hooks.launch)(&exe, &[format!("{FAILED_ARG}{}", e.code())]) {
                log(&format!("relaunch failed: {err}"));
            }
            Outcome::Failed(e)
        }
    }
}

/// [`validate_location`] 을 먼저 지난 뒤 [`run_with`]. 자리가 틀리면 아무것도 바꾸지 않고 아무것도 띄우지 않는다.
pub fn run_checked(plan_path: &Path, helper_exe: &Path, hooks: &Hooks<'_>) -> Outcome {
    let checked = read_plan(plan_path).and_then(|p| validate_location(plan_path, &p, helper_exe));
    if let Err(e) = checked {
        append_log(&plan_path.with_file_name("apply.log"), &format!("plan rejected: {e}"));
        return Outcome::Failed(e);
    }
    run_with(plan_path, hooks)
}

/// 보조 모드: 실제 기다리기·띄우기로 [`run_checked`](보조 실행 파일 = 지금 실행 파일). 종료 코드 0 = 적용, 1 = 실패.
pub fn run(plan_path: &Path) -> i32 {
    let hooks = Hooks { wait_exit: &wait_for_exit, launch: &launch_detached, opts: ApplyOptions::default(), wait_timeout: Duration::from_secs(30) };
    let Ok(me) = std::env::current_exe() else { return 1 };
    match run_checked(plan_path, &me, &hooks) {
        Outcome::Applied => 0,
        Outcome::Failed(_) => 1,
    }
}

/// 명령줄이 **정확히** `[--apply-update, <plan>]`(프로그램 이름 뒤 인수 둘)일 때만 보조 모드(계획 경로). 다른 인수가 섞이면
/// 보조 모드가 아니다(문서 열기 인수 사이에 끼워 넣는 길 막기, docs/93 M11).
pub fn requested(args: &[String]) -> Option<PathBuf> {
    match args {
        [flag, plan] if flag == APPLY_ARG && !plan.starts_with('-') && !plan.is_empty() => Some(PathBuf::from(plan)),
        _ => None,
    }
}

/// 명령줄에서 지난 적용 결과를 읽는다: 성공(옛 판) 또는 실패(코드).
pub fn previous_result(args: &[String]) -> Option<Result<String, String>> {
    for a in args {
        if let Some(v) = a.strip_prefix(UPDATED_ARG) {
            return Some(Ok(v.chars().take(40).collect()));
        }
        if let Some(v) = a.strip_prefix(FAILED_ARG) {
            return Some(Err(v.chars().take(40).collect()));
        }
    }
    None
}

/// 지금 실행 파일을 보조 실행 파일로 복사하고 `--apply-update <plan>`으로 띄운다(앱이 끝나는 길에 부른다).
pub fn spawn_helper(current_exe: &Path, helper: &Path, plan: &Path) -> std::io::Result<()> {
    if helper.exists() {
        let _ = fs::remove_file(helper);
    }
    fs::copy(current_exe, helper)?;
    launch_detached(helper, &[APPLY_ARG.to_string(), plan.display().to_string()])
}
