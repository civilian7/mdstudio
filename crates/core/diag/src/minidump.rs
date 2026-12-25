//! 프로세스 밖 미니덤프(docs/16 4절): `crash-handler`가 접근 위반·스택 넘침·abort 같은 **패닉 훅이 못 잡는** 비정상 종료를
//! 감지하고, 같은 실행 파일을 감시 모드로 띄운 감시 프로세스(`minidumper` 서버)가 미니덤프를 쓴다. 크래시 난 프로세스
//! 안에서 덤프를 쓰지 않으므로 안전하다.
//!
//! - **로컬만**: 덤프는 크래시 폴더(`<로그 폴더>/crashes/minidump-<시각>-<pid>.dmp`)에만 남고 어디로도 보내지 않는다.
//!   곁에 가린 요약(`.txt`: 앱·판·OS·시각, [`crate::scrub`])을 둔다. 덤프 자체는 메모리 사본이라 가릴 수 없다(쿼리 결과
//!   등 메모리 내용이 들어갈 수 있다) — 앱이 동의를 묻는 까닭.
//! - **담기는 메모리**(2026-11-15 소스 확인, minidumper 0.11 / minidump-writer 0.13): 덤프 종류를 고르는 설정이 없다.
//!   Windows 는 `MiniDumpWriteDump(.., MiniDumpNormal)` — 스레드 문맥·**스레드 스택**·모듈 목록·예외 정보만, 힙 없음.
//!   macOS 는 스레드 스택·모듈. Linux 는 스레드 스택(가리기 `sanitize_stack` 꺼짐)·명령 위치 근처 메모리·/proc 정보에 더해
//!   **명령줄·환경 변수**를 넣는다 → 쓴 뒤 [`crash_files::scrub_dump_streams`]로 그 두 스트림을 0 으로 덮는다. 스택에는
//!   문서 글 조각이 남을 수 있다(스택 버퍼) — 더 줄이려면 minidumper 를 포크해야 해서 하지 않았다.
//! - **보관**: 최근 `keep`개 + [`crash_files::MAX_DUMP_AGE`](30일). 감시를 켤 때와 덤프를 쓴 뒤 지킨다.
//! - 감시 프로세스는 주 프로세스가 끊기면(정상 종료 포함) 스스로 끝난다. 처음 연결이 오지 않으면 [`CONNECT_TIMEOUT`] 뒤 끝난다.
//! - 앱 `main` 첫머리에서 [`run_monitor_if_requested`]를 부른다(감시 모드면 감시를 돌고 종료 코드를 돌려준다).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::crash_files;

/// 감시 모드 인자: `<exe> --lumi-crash-monitor <소켓> <덤프 폴더> <보관 수> <앱> <판> <주 pid>`.
pub const MONITOR_ARG: &str = "--lumi-crash-monitor";
/// 감시 프로세스가 첫 연결을 기다리는 시간.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// 주 프로세스가 감시 프로세스 소켓에 붙기를 기다리는 시간.
const ATTACH_TIMEOUT: Duration = Duration::from_secs(10);

/// 감시 시작 오류.
#[derive(Debug, thiserror::Error)]
pub enum MonitorError {
    #[error("감시 프로세스를 띄우지 못했다: {0}")]
    Spawn(std::io::Error),
    #[error("감시 프로세스에 연결하지 못했다: {0}")]
    Connect(String),
    #[error("크래시 처리기를 걸지 못했다: {0}")]
    Attach(String),
}

/// 미니덤프 감시 설정.
#[derive(Debug, Clone)]
pub struct MonitorOptions {
    /// 감시 모드로 띄울 실행 파일(보통 `std::env::current_exe()`).
    pub exe: PathBuf,
    /// 덤프를 둘 폴더(크래시 폴더).
    pub dump_dir: PathBuf,
    /// 남길 덤프 수(넘으면 오래된 것부터 지운다).
    pub keep: usize,
    pub app_name: String,
    pub app_version: String,
}

/// 걸린 감시. 버리면 크래시 처리기를 떼고 감시 프로세스가 연결 끊김으로 끝난다.
pub struct CrashMonitor {
    _handler: crash_handler::CrashHandler,
    child: std::process::Child,
}

impl CrashMonitor {
    /// 감시 프로세스 pid(시험용).
    pub fn monitor_pid(&self) -> u32 {
        self.child.id()
    }
}

/// 소켓 경로: 임시 폴더의 짧은 이름(유닉스 소켓 경로 길이 제한 108).
/// Linux 는 사용자 전용 `$XDG_RUNTIME_DIR` 를 먼저 쓴다 — 모두가 쓰는 `/tmp` 에서는 다른 사용자가 이름을 선점할 수 있다(docs/93).
fn socket_path() -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    let name = format!("lumi-crash-{}-{nanos:x}.sock", std::process::id());
    #[cfg(target_os = "linux")]
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|d| d.is_absolute() && d.is_dir()) {
        let p = dir.join(&name);
        if p.as_os_str().len() < 100 {
            return p;
        }
    }
    std::env::temp_dir().join(name)
}

/// 감시 프로세스를 띄우고 크래시 처리기를 건다(연결될 때까지 최대 10초 기다린다 — 주 스레드가 아니라 [`start_in_background`]로).
pub fn start(opts: &MonitorOptions) -> Result<CrashMonitor, MonitorError> {
    let socket = socket_path();
    let mut cmd = std::process::Command::new(&opts.exe);
    cmd.arg(MONITOR_ARG)
        .arg(&socket)
        .arg(&opts.dump_dir)
        .arg(opts.keep.max(1).to_string())
        .arg(&opts.app_name)
        .arg(&opts.app_version)
        .arg(std::process::id().to_string())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        // CREATE_NO_WINDOW: 콘솔 앱으로 빌드된 시험 실행 파일도 창을 띄우지 않는다
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(MonitorError::Spawn)?;
    let started = Instant::now();
    let client = loop {
        match minidumper::Client::with_name(minidumper::SocketName::Path(&socket)) {
            Ok(c) => break c,
            Err(e) => {
                if started.elapsed() > ATTACH_TIMEOUT || child.try_wait().ok().flatten().is_some() {
                    let _ = child.kill();
                    return Err(MonitorError::Connect(e.to_string()));
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    };
    // SAFETY: 처리기 안에서는 이미 연결된 소켓으로 덤프 요청만 보낸다(할당·잠금 없는 경로, minidumper 예제와 같다).
    #[allow(unsafe_code)]
    let handler = crash_handler::CrashHandler::attach(unsafe {
        crash_handler::make_crash_event(move |ctx: &crash_handler::CrashContext| {
            crash_handler::CrashEventResult::Handled(client.request_dump(ctx).is_ok())
        })
    })
    .map_err(|e| {
        let _ = child.kill();
        MonitorError::Attach(e.to_string())
    })?;
    // 리눅스: 감시 프로세스만 이 프로세스를 들여다볼 수 있게(Yama ptrace_scope)
    #[cfg(any(target_os = "linux", target_os = "android"))]
    handler.set_ptracer(Some(child.id()));
    Ok(CrashMonitor { _handler: handler, child })
}

/// 백그라운드 스레드에서 감시를 시작해 프로세스 끝까지 둔다(시작 지연 없음). 실패는 로그 경고만.
/// 시작 전에 크래시 폴더의 오래된 덤프(보관 수·[`crash_files::MAX_DUMP_AGE`] 밖)를 지운다 — 새 크래시가 없어도 기간이 지켜지게.
pub fn start_in_background(opts: MonitorOptions) {
    let _ = std::thread::Builder::new().name("lumi-crash-monitor".into()).spawn(move || match {
        crash_files::prune_dumps(&opts.dump_dir, opts.keep);
        start(&opts)
    } {
        Ok(m) => {
            tracing::info!(pid = m.monitor_pid(), dir = %opts.dump_dir.display(), "미니덤프 감시 시작");
            // 프로세스 끝까지 걸어 둔다(떼면 감시가 끝난다)
            std::mem::forget(m);
        }
        Err(e) => tracing::warn!("미니덤프 감시를 시작하지 못했다: {e}"),
    });
}

/// 인자가 감시 모드면 감시를 돌고 종료 코드를, 아니면 `None`.
pub fn run_monitor_if_requested() -> Option<i32> {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let at = args.iter().position(|a| a == MONITOR_ARG)?;
    let rest = &args[at + 1..];
    if rest.len() < 6 {
        return Some(2);
    }
    let s = |i: usize| rest[i].to_string_lossy().into_owned();
    let socket = PathBuf::from(&rest[0]);
    let dump_dir = PathBuf::from(&rest[1]);
    let keep = s(2).parse().unwrap_or(10);
    let note = NoteInfo { app: s(3), version: s(4), pid: s(5) };
    Some(match run_monitor(&socket, &dump_dir, keep, note) {
        Ok(()) => 0,
        Err(_) => 1,
    })
}

struct NoteInfo {
    app: String,
    version: String,
    pid: String,
}

struct Handler {
    dump_dir: PathBuf,
    keep: usize,
    note: NoteInfo,
    connected: Arc<AtomicBool>,
}

impl minidumper::ServerHandler for Handler {
    fn create_minidump_file(&self) -> Result<(std::fs::File, PathBuf), std::io::Error> {
        std::fs::create_dir_all(&self.dump_dir)?;
        let now = chrono::Local::now();
        let path = self.dump_dir.join(format!("minidump-{}-{}.dmp", now.format("%Y%m%d-%H%M%S%.3f"), self.note.pid));
        Ok((std::fs::File::create(&path)?, path))
    }

    fn on_minidump_created(&self, result: Result<minidumper::MinidumpBinary, minidumper::Error>) -> minidumper::LoopAction {
        if let Ok(mut bin) = result {
            use std::io::Write as _;
            let _ = bin.file.flush();
            if let Err(e) = crash_files::scrub_dump_streams(&bin.path) {
                tracing::warn!("미니덤프 민감 스트림을 지우지 못했다: {e}");
            }
            let text = format!(
                "앱: {} {}\n시각: {}\nOS: {} {}\n프로세스: {}\n미니덤프: {}\n\n이 파일과 덤프는 이 PC에만 있다(보내지 않음). 덤프에는 실행 중 메모리 내용이 들어갈 수 있다.\n",
                self.note.app,
                self.note.version,
                chrono::Local::now().to_rfc3339(),
                std::env::consts::OS,
                std::env::consts::ARCH,
                self.note.pid,
                bin.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            );
            let _ = std::fs::write(crash_files::dump_note(&bin.path), crate::scrub(&text));
            crash_files::prune_dumps(&self.dump_dir, self.keep);
        }
        // 주 프로세스는 곧 끝난다
        minidumper::LoopAction::Exit
    }

    fn on_message(&self, _kind: u32, _buffer: Vec<u8>) {}

    fn on_client_connected(&self, _num_clients: usize) -> minidumper::LoopAction {
        self.connected.store(true, Ordering::SeqCst);
        minidumper::LoopAction::Continue
    }

    fn on_client_disconnected(&self, num_clients: usize) -> minidumper::LoopAction {
        if num_clients == 0 { minidumper::LoopAction::Exit } else { minidumper::LoopAction::Continue }
    }
}

fn run_monitor(socket: &Path, dump_dir: &Path, keep: usize, note: NoteInfo) -> Result<(), minidumper::Error> {
    let mut server = minidumper::Server::with_name(minidumper::SocketName::Path(socket))?;
    let connected = Arc::new(AtomicBool::new(false));
    let shutdown = Arc::new(AtomicBool::new(false));
    // 첫 연결이 오지 않으면 끝낸다(주 프로세스가 붙기 전에 죽은 경우)
    {
        let (connected, shutdown) = (connected.clone(), shutdown.clone());
        std::thread::spawn(move || {
            std::thread::sleep(CONNECT_TIMEOUT);
            if !connected.load(Ordering::SeqCst) {
                shutdown.store(true, Ordering::SeqCst);
            }
        });
    }
    let handler = Handler { dump_dir: dump_dir.to_path_buf(), keep, note, connected };
    let r = server.run(Box::new(handler), &shutdown, None);
    let _ = std::fs::remove_file(socket);
    r
}
