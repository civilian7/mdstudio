//! 설치된 CLI 찾기. 실행하는 것은 `<exe> --version`과 도움말(`--help`, Codex 는 `exec --help`)뿐이다
//! (로그인·설치·업데이트 명령은 부르지 않는다). 둘 다 시간 제한이 있고 빈 임시 폴더에서 돈다(앱 환경 변수는 뺀다).
//! 도움말은 버전마다 다른 옵션을 고르는 데만 쓰고, 어떤 옵션이 없다고 막지 않는다(사용자 결정 2026-10-28).
//!
//! 찾는 차례: 검색 경로(PATH + 흔한 설치 폴더)를 앞에서부터, 폴더마다 Windows 는 `.exe` → `.cmd` → `.bat`
//! (`.ps1`만 있는 것은 뺀다: 실행 정책·창 문제), Unix 는 실행 권한이 있는 파일. 검색 경로는 인자로 받는다(시험 주입).
//! `which` 크레이트가 잠금에 있지만 PATHEXT 차례(.COM;.EXE;.BAT;.CMD)를 따르고 확장자를 고를 수 없어 std 로 작게 둔다.

use std::ffi::{OsStr, OsString};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::{CliDialect, CliPlan, plan_from_help, process};

/// `--version`·도움말이 실행되지 않은 까닭.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Broken {
    /// 시간 안에 끝나지 않았다.
    Timeout,
    /// 띄우지 못했다(오류 글).
    Spawn(String),
    /// 0 이 아닌 종료 코드.
    Exit(Option<i32>),
}

/// 감지 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliStatus {
    /// 찾지 못했다.
    Missing,
    /// 찾았으나 실행되지 않는다.
    Broken { path: PathBuf, reason: Broken },
    /// 쓸 수 있다.
    Ready { path: PathBuf, version: Option<String>, plan: CliPlan },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detection {
    pub dialect: CliDialect,
    pub status: CliStatus,
}

impl Detection {
    pub fn ready(&self) -> Option<(&Path, &CliPlan)> {
        match &self.status {
            CliStatus::Ready { path, plan, .. } => Some((path.as_path(), plan)),
            _ => None,
        }
    }

    pub fn path(&self) -> Option<&Path> {
        match &self.status {
            CliStatus::Missing => None,
            CliStatus::Broken { path, .. } | CliStatus::Ready { path, .. } => Some(path),
        }
    }

    /// 확인하지 못한 결과(시간 초과): `--version` 이 끝나지 않았거나, 실행은 되지만 도움말을 받지 못했다.
    /// 틀린 단정("실행 안 됨"·"옵션 없음") 대신 "확인하지 못함 — [다시 감지]"로 안내한다.
    pub fn unchecked(&self) -> bool {
        match &self.status {
            CliStatus::Broken { reason: Broken::Timeout, .. } => true,
            CliStatus::Ready { plan, .. } => !plan.help_read,
            _ => false,
        }
    }

    pub fn version(&self) -> Option<&str> {
        match &self.status {
            CliStatus::Ready { version, .. } => version.as_deref(),
            _ => None,
        }
    }
}

/// 검색 경로: PATH 다음 흔한 설치 폴더(있는 것만, 중복 없이).
pub fn search_dirs(path_var: Option<&OsStr>, home: Option<&Path>, appdata: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = path_var.map(|p| std::env::split_paths(p).filter(|d| !d.as_os_str().is_empty()).collect()).unwrap_or_default();
    if let Some(h) = home {
        dirs.push(h.join(".local").join("bin"));
        dirs.push(h.join(".claude").join("local"));
        dirs.push(h.join(".npm-global").join("bin"));
        // Codex 앱·데몬이 관리하는 설치(PATH 에 없음): ~/.codex/packages/*/releases/*/bin, 높은 판 먼저
        dirs.extend(codex_package_dirs(h));
    }
    if let Some(a) = appdata {
        dirs.push(a.join("npm"));
    }
    if cfg!(unix) {
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
    }
    let mut seen = Vec::new();
    dirs.retain(|d| {
        let key = d.to_string_lossy().to_lowercase();
        if seen.contains(&key) {
            false
        } else {
            seen.push(key);
            true
        }
    });
    dirs
}

/// Codex 앱이 관리하는 실행 파일 폴더 `~/.codex/packages/<꾸러미>/releases/<판>/bin`(있는 것만, 높은 판 먼저).
/// **`~/.codex` 아래에서는 이 경로의 폴더 이름만 열거한다** — `auth.json`·`config.toml`·`sessions` 등 다른 파일·폴더는
/// 열지도 나열하지도 않는다(`packages` 폴더 하나만 들어간다).
pub fn codex_package_dirs(home: &Path) -> Vec<PathBuf> {
    let subdirs = |p: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(p)
            .map(|rd| rd.filter_map(Result::ok).filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect())
            .unwrap_or_default()
    };
    let mut found: Vec<(Vec<u64>, PathBuf)> = Vec::new();
    for package in subdirs(&home.join(".codex").join("packages")) {
        for release in subdirs(&package.join("releases")) {
            let bin = release.join("bin");
            if bin.is_dir() {
                let name = release.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                found.push((version_key(&name), bin));
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().map(|(_, p)| p).collect()
}

/// `0.165.0-x86_64-…` → `[0, 165, 0]`(앞의 숫자·점 부분).
fn version_key(name: &str) -> Vec<u64> {
    name.split(|c: char| !(c.is_ascii_digit() || c == '.')).next().unwrap_or("").split('.').filter_map(|p| p.parse().ok()).collect()
}

/// 이 프로세스의 환경으로 만든 검색 경로.
pub fn default_search_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from);
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    search_dirs(std::env::var_os("PATH").as_deref(), home.as_deref(), appdata.as_deref())
}

/// 실행 파일 찾기.
pub fn find_program(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    for dir in dirs {
        if cfg!(windows) {
            for ext in ["exe", "cmd", "bat"] {
                let p = dir.join(format!("{name}.{ext}"));
                if p.is_file() {
                    return Some(p);
                }
            }
        } else {
            let p = dir.join(name);
            if is_executable(&p) {
                return Some(p);
            }
        }
    }
    None
}

#[cfg(unix)]
fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(p: &Path) -> bool {
    p.is_file()
}

/// 글에서 첫 판 번호(`2.1.312`, `0.48.0`).
pub fn parse_version(text: &str) -> Option<String> {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .find(|w| w.contains('.') && w.split('.').all(|p| !p.is_empty()) && w.split('.').count() >= 2)
        .map(str::to_string)
}

/// 출력 상한(도움말).
const MAX_CAPTURE: usize = 256 * 1024;

/// 프로세스가 끝난 뒤 출력 읽기를 더 기다리는 최소 시간(바쁜 PC 에서 읽기 스레드가 늦게 돈다 — 예전 500ms 로는 끝난 프로세스의
/// 출력을 놓쳐 빈 판 번호·빈 도움말이 되었다, docs/90 10.2).
const DRAIN_GRACE: Duration = Duration::from_secs(2);

/// 실행 결과(종료 코드와 상관없이 받은 출력).
struct Ran {
    text: String,
    success: bool,
    code: Option<i32>,
}

/// 짧게 실행해 표준 출력 + 표준 오류를 받는다(시간 제한, 넘으면 트리째 끝냄). 프로세스가 끝났는데 출력 읽기가
/// 끝나지 않고 받은 것도 없으면(부하로 읽기 스레드가 늦음) `Timeout` — 빈 출력으로 단정하지 않는다.
fn run(program: &Path, args: &[&str], timeout: Duration) -> Result<Ran, Broken> {
    use std::sync::{Arc, Mutex};
    let dir = tempfile::Builder::new().prefix("lumi-ai-cli-").tempdir().map_err(|e| Broken::Spawn(e.to_string()))?;
    let args: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut child = process::command(program, &args, dir.path(), false).spawn().map_err(|e| Broken::Spawn(e.to_string()))?;
    #[cfg(windows)]
    let raw = {
        use std::os::windows::io::AsRawHandle as _;
        Some(child.as_raw_handle())
    };
    #[cfg(not(windows))]
    let raw = None;
    let mut guard = process::TreeGuard::adopt(raw, Some(child.id()));
    // 읽기는 스레드에서, 조각마다 공유 버퍼에 쌓는다(자손이 파이프를 쥐고 있어도 받은 데까지는 쓸 수 있게).
    let bufs: Vec<Arc<Mutex<Vec<u8>>>> = (0..2).map(|_| Arc::new(Mutex::new(Vec::new()))).collect();
    let (tx, rx) = mpsc::channel::<()>();
    let mut readers = 0;
    let pipes = [child.stdout.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>)];
    for (pipe, buf) in pipes.into_iter().zip(bufs.iter().cloned()) {
        let Some(mut pipe) = pipe else { continue };
        readers += 1;
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 8192];
            loop {
                match pipe.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let mut b = buf.lock().unwrap_or_else(|e| e.into_inner());
                        let room = MAX_CAPTURE.saturating_sub(b.len());
                        b.extend_from_slice(&chunk[..n.min(room)]);
                    }
                }
            }
            let _ = tx.send(());
        });
    }
    drop(tx);
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if Instant::now() >= deadline => {
                guard.kill();
                let _ = child.kill();
                return Err(Broken::Timeout);
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => {
                guard.kill();
                return Err(Broken::Spawn(e.to_string()));
            }
        }
    };
    guard.finished();
    // 끝난 프로세스의 출력은 파이프에 있다 — 읽기 스레드가 다 받을 때까지(제한 안, 적어도 DRAIN_GRACE) 기다린다
    let drain_until = deadline.max(Instant::now() + DRAIN_GRACE);
    let mut done = 0;
    while done < readers {
        let left = drain_until.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(()) => done += 1,
            Err(_) => break,
        }
    }
    let mut out = Vec::new();
    for b in &bufs {
        out.extend(b.lock().unwrap_or_else(|e| e.into_inner()).iter());
    }
    if done < readers && out.is_empty() {
        return Err(Broken::Timeout);
    }
    Ok(Ran { text: String::from_utf8_lossy(&out).into_owned(), success: status.success(), code: status.code() })
}

/// [`run`] + 0 이 아닌 종료 코드는 오류.
pub(crate) fn capture(program: &Path, args: &[&str], timeout: Duration) -> Result<String, Broken> {
    let r = run(program, args, timeout)?;
    if !r.success {
        return Err(Broken::Exit(r.code));
    }
    Ok(r.text)
}

/// 다시 확인할 때의 시간 제한: 첫 제한의 3배(최대 30초, 첫 제한보다 짧지 않게).
pub fn retry_timeout(first: Duration) -> Duration {
    (first * 3).min(Duration::from_secs(30)).max(first)
}

/// 시간 초과면 더 긴 제한으로 한 번 다시(백신 검사·콜드 스타트 — npm 으로 깐 CLI 는 node 기동이 느리다).
fn capture_retrying(program: &Path, args: &[&str], timeout: Duration) -> Result<String, Broken> {
    match capture(program, args, timeout) {
        Err(Broken::Timeout) => {
            log::info!("AI CLI 확인 시간 초과({}ms) — 더 긴 제한으로 다시", timeout.as_millis());
            capture(program, args, retry_timeout(timeout))
        }
        other => other,
    }
}

/// 도움말 읽기: 종료 코드와 상관없이 출력을 쓴다. 시간 초과·빈 출력이면 더 긴 제한으로 한 번 다시. 그래도 못 읽으면 빈 글
/// (계획의 `help_read` 가 거짓 — "옵션 없음"이 아니라 "확인하지 못함").
fn read_help(program: &Path, args: &[&str], timeout: Duration) -> String {
    let once = |t: Duration| match run(program, args, t) {
        Ok(r) => Some(r.text),
        Err(Broken::Timeout) => None,
        Err(_) => Some(String::new()),
    };
    match once(timeout) {
        Some(text) if super::help_read(&text) => text,
        Some(_) | None => {
            log::info!("AI CLI 도움말을 받지 못함 — 더 긴 제한으로 다시");
            once(retry_timeout(timeout)).unwrap_or_default()
        }
    }
}

/// CLI 하나를 감지한다(막는 함수: UI 스레드 밖에서 부른다). `timeout`은 `--version`·도움말 각각의 첫 제한이다.
/// 시간 초과면 [`retry_timeout`]으로 한 번 다시 확인한다 — 그래도 안 되면 `--version` 은 `Broken::Timeout`
/// ("확인하지 못함"), 도움말은 `CliPlan::help_read == false`(옵션을 단정하지 않음). 이런 결과는 [`Detection::unchecked`].
pub fn detect(dialect: CliDialect, dirs: &[PathBuf], timeout: Duration) -> Detection {
    let status = match find_program(dialect.program(), dirs) {
        None => CliStatus::Missing,
        Some(path) => match capture_retrying(&path, &["--version"], timeout) {
            Err(reason) => CliStatus::Broken { path, reason },
            Ok(v) => {
                let version = parse_version(&v);
                // 도움말은 버전에 따라 다른 옵션(출력 형식·모델 …)을 고르는 데만 쓴다. 못 읽어도 막지 않는다(최소 꼴).
                let help = read_help(&path, dialect.help_args(), timeout + timeout / 2);
                CliStatus::Ready { path, version, plan: plan_from_help(dialect, &help) }
            }
        },
    };
    Detection { dialect, status }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_read() {
        assert_eq!(parse_version("2.1.312 (Claude Code)").as_deref(), Some("2.1.312"));
        assert_eq!(parse_version("codex-cli 0.48.0\n").as_deref(), Some("0.48.0"));
        assert_eq!(parse_version("no version"), None);
    }

    #[test]
    fn search_dirs_add_common_places_without_duplicates() {
        let home = Path::new("/h");
        let path = std::env::join_paths([PathBuf::from("/a"), home.join(".local").join("bin")]).unwrap();
        let d = search_dirs(Some(&path), Some(home), Some(Path::new("/ad")));
        assert_eq!(d[0], PathBuf::from("/a"));
        assert!(d.contains(&home.join(".claude").join("local")) && d.contains(&PathBuf::from("/ad").join("npm")));
        assert_eq!(d.iter().filter(|p| **p == home.join(".local").join("bin")).count(), 1);
        // 비밀이 든 CLI 설정 폴더(~/.codex, ~/.claude 바로 아래)는 후보가 아니다(실행 파일 자리만 본다)
        assert!(d.iter().all(|p| !p.starts_with(home.join(".codex")) && *p != home.join(".claude")), "{d:?}");
    }

    #[test]
    fn finds_by_extension_order() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let dirs = vec![a.path().to_path_buf(), b.path().to_path_buf()];
        assert_eq!(find_program("claude", &dirs), None);
        if cfg!(windows) {
            std::fs::write(a.path().join("claude.ps1"), "").unwrap();
            assert_eq!(find_program("claude", &dirs), None, ".ps1 만 있으면 없음");
            std::fs::write(a.path().join("claude.cmd"), "").unwrap();
            std::fs::write(a.path().join("claude.exe"), "").unwrap();
            assert_eq!(find_program("claude", &dirs), Some(a.path().join("claude.exe")));
            std::fs::write(b.path().join("codex.bat"), "").unwrap();
            assert_eq!(find_program("codex", &dirs), Some(b.path().join("codex.bat")));
        }
    }
}
