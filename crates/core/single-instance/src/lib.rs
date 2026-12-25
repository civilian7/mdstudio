//! 단일 실행(하나만 띄우고 다음 실행은 기존 창에 파일을 넘긴다). 툴킷 독립, 단위 시험.
//!
//! SQLStudio·MDStudio 가 함께 쓴다(2026-11-11 — 예전에는 앱마다 한 벌씩 있었고 통신 형식도 달랐다. 로컬 포트와 토큰을 다루는
//! 코드라 한쪽에서 고친 것이 다른 쪽에 빠지면 안 된다). 쓸지 말지(환경 변수·설정)는 앱이 정한다.
//!
//! - **잠금**: 데이터 폴더의 `instance.lock`을 `File::try_lock`(OS 잠금, 프로세스가 죽으면 자동으로 풀린다)으로 잡은 쪽이 주 실행이다.
//!   잡지 못하면(`WouldBlock`) 보조 실행이다. 같은 데이터 폴더(= 같은 사용자 설정)마다 하나라 다른 사용자·다른 데이터 폴더와는
//!   부딪히지 않는다.
//! - **전달 통로**: 주 실행이 `127.0.0.1:0`에 귀를 열고 `instance.json`(포트·임의 토큰, 사용자 데이터 폴더 안, Unix 는 0600)에 적는다.
//!   보조 실행은 그 파일을 읽어 접속하고 한 줄 JSON `{"v":1,"token":…,"paths":[…]}`만 보낸다. 토큰이 틀리거나 한 줄이 64 KiB 를
//!   넘거나 2초 안에 못 읽으면 끊는다. **메시지는 경로 목록뿐이고 명령 실행은 없다**(받은 경로는 주 실행이 다시 검사한다).
//! - 이름 붙은 파이프(Windows)와 달리 OS 마다 같은 코드이고 ACL 코드를 쓰지 않는다. 다른 사용자가 같은 PC 에서 포트에 접속해도
//!   토큰 파일을 읽지 못해 거절된다(위험 모델은 docs/24 '파일 연결과 파일 열기').
//! - 전달이 안 되면(주 실행이 막 시작해 아직 파일이 없고 재시도 후에도 못 붙음 등) 조용히 보통 실행으로 계속한다.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// 한 줄 메시지 상한.
pub const MAX_LINE: usize = 64 * 1024;
/// 한 번에 받는 경로 수 상한(경로 검사는 받는 앱이 따로 한다).
pub const MAX_PATHS: usize = 64;
/// 읽기·쓰기 제한 시간.
pub const IO_TIMEOUT: Duration = Duration::from_secs(2);

/// 동시에 받는 접속 수 상한.
const MAX_CONCURRENT: usize = 8;
/// 접속 하나가 한 줄을 다 보내는 데 쓸 수 있는 전체 시간(읽기마다의 [`IO_TIMEOUT`] 과 별개 — 조금씩 흘려 붙잡기 방지).
const RECEIVE_DEADLINE: Duration = Duration::from_secs(5);
const LOCK_FILE: &str = "instance.lock";
const INFO_FILE: &str = "instance.json";

#[derive(Serialize, Deserialize)]
struct Info {
    v: u32,
    pid: u32,
    port: u16,
    token: String,
}

#[derive(Serialize, Deserialize)]
struct Message {
    v: u32,
    token: String,
    paths: Vec<String>,
}

/// 이 프로세스의 역할.
pub enum Role {
    /// 주 실행: 잠금을 쥐고 있다. [`Primary::listen`]으로 다른 실행이 보낸 경로를 받는다.
    Primary(Primary),
    /// 기존 실행에 넘겼다 — 이 프로세스는 끝낸다.
    Forwarded,
    /// 단일 실행을 쓸 수 없다(폴더 없음·잠금 오류·전달 실패) — 보통 실행.
    Standalone,
}

/// 주 실행. 살아 있는 동안 잠금을 쥔다.
pub struct Primary {
    _lock: File,
    listener: Option<(TcpListener, String)>,
}

/// 주 실행인지, 기존 실행에 `paths`를 넘겼는지 가른다. `dir`은 사용자 데이터 폴더.
pub fn acquire(dir: &Path, paths: &[String]) -> Role {
    if std::fs::create_dir_all(dir).is_err() {
        return Role::Standalone;
    }
    let lock = match OpenOptions::new().create(true).truncate(false).read(true).write(true).open(dir.join(LOCK_FILE)) {
        Ok(f) => f,
        Err(e) => {
            log::warn!("단일 실행 잠금 파일을 열지 못함: {e}");
            return Role::Standalone;
        }
    };
    match lock.try_lock() {
        Ok(()) => {
            let listener = match publish(dir) {
                Ok(l) => Some(l),
                Err(e) => {
                    log::warn!("단일 실행 전달 통로를 열지 못함(보조 실행은 그냥 새로 뜬다): {e}");
                    None
                }
            };
            Role::Primary(Primary { _lock: lock, listener })
        }
        Err(TryLockError::WouldBlock) => {
            if forward(dir, paths) {
                Role::Forwarded
            } else {
                log::warn!("실행 중인 앱에 넘기지 못해 새로 뜬다");
                Role::Standalone
            }
        }
        Err(TryLockError::Error(e)) => {
            log::warn!("단일 실행 잠금 오류: {e}");
            Role::Standalone
        }
    }
}

impl Primary {
    /// 받는 쪽을 시작한다: 경로 목록이 올 때마다 `on_paths`가 (다른 스레드에서) 불린다.
    pub fn listen(&mut self, on_paths: impl Fn(Vec<String>) + Send + 'static) {
        let Some((listener, token)) = self.listener.take() else { return };
        // 받은 경로는 한 스레드에서 차례로 넘긴다(`on_paths` 는 `Sync` 가 아니어도 된다)
        let (tx, rx) = std::sync::mpsc::channel::<Vec<String>>();
        std::thread::Builder::new()
            .name("lumi-instance-deliver".into())
            .spawn(move || {
                for paths in rx {
                    on_paths(paths);
                }
            })
            .ok();
        let token = std::sync::Arc::new(token);
        std::thread::Builder::new()
            .name("lumi-instance".into())
            .spawn(move || {
                // 접속마다 따로 받는다 — 같은 PC 의 다른 프로세스가 1바이트씩 흘리며 접속을 붙잡아도 둘째 실행의 넘기기가
                // 막히지 않게(docs/93). 동시 접속은 상한까지만 받고 넘치면 끊는다.
                let busy = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
                for conn in listener.incoming() {
                    let Ok(stream) = conn else { continue };
                    if busy.fetch_add(1, std::sync::atomic::Ordering::SeqCst) >= MAX_CONCURRENT {
                        busy.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                        drop(stream);
                        continue;
                    }
                    let (busy2, token, tx) = (busy.clone(), token.clone(), tx.clone());
                    let spawned = std::thread::Builder::new().name("lumi-instance-conn".into()).spawn(move || {
                        if let Some(paths) = receive(stream, &token) {
                            let _ = tx.send(paths);
                        }
                        busy2.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                    });
                    if spawned.is_err() {
                        busy.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                    }
                }
            })
            .ok();
    }
}

fn random_token() -> String {
    use std::hash::{BuildHasher as _, Hasher as _, RandomState};
    let mut out = String::with_capacity(32);
    for i in 0..2u64 {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(i);
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        h.write_u32(std::process::id());
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out
}

/// 귀를 열고 정보 파일을 쓴다.
fn publish(dir: &Path) -> std::io::Result<(TcpListener, String)> {
    let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?;
    let token = random_token();
    let info = Info { v: 1, pid: std::process::id(), port: listener.local_addr()?.port(), token: token.clone() };
    let path = dir.join(INFO_FILE);
    let tmp = dir.join(format!("{INFO_FILE}.{}.tmp", std::process::id()));
    let text = serde_json::to_string(&info).map_err(std::io::Error::other)?;
    {
        let mut opts = OpenOptions::new();
        opts.create(true).truncate(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all().ok();
    }
    // 잠금을 쥔 쪽만 쓰므로 덮어써도 된다(Windows 의 rename 은 대상이 있으면 실패하니 먼저 지운다)
    let _ = std::fs::remove_file(&path);
    std::fs::rename(&tmp, &path)?;
    Ok((listener, token))
}

fn read_info(dir: Option<&Path>) -> Option<Info> {
    let text = std::fs::read_to_string(dir?.join(INFO_FILE)).ok()?;
    serde_json::from_str::<Info>(&text).ok().filter(|i| i.v == 1)
}

/// 토큰을 상수 시간으로 견준다.
fn token_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// 전체 기한이 지나면 읽기를 끊는 감싸개.
struct Deadline<'a> {
    inner: &'a TcpStream,
    until: std::time::Instant,
}

impl std::io::Read for Deadline<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = self.until.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        self.inner.set_read_timeout(Some(left.min(IO_TIMEOUT)))?;
        self.inner.read(buf)
    }
}

/// 한 접속을 받는다. 검증을 통과한 경로 목록(최대 [`MAX_PATHS`])만 돌려준다.
fn receive(stream: TcpStream, token: &str) -> Option<Vec<String>> {
    stream.set_read_timeout(Some(IO_TIMEOUT)).ok()?;
    stream.set_write_timeout(Some(IO_TIMEOUT)).ok()?;
    let mut line = String::new();
    // 상한 + 1 바이트까지만, 전체 기한 안에서만 읽는다(줄 끝이 없으면 거절)
    let mut reader = BufReader::new(Deadline { inner: &stream, until: std::time::Instant::now() + RECEIVE_DEADLINE }.take(MAX_LINE as u64 + 1));
    reader.read_line(&mut line).ok()?;
    if line.len() > MAX_LINE || !line.ends_with('\n') {
        return None;
    }
    let msg: Message = serde_json::from_str(line.trim_end()).ok()?;
    if msg.v != 1 || !token_eq(&msg.token, token) {
        return None;
    }
    let paths: Vec<String> = msg.paths.into_iter().filter(|p| !p.is_empty() && p.len() <= 4096).take(MAX_PATHS).collect();
    let mut w = &stream;
    let _ = w.write_all(b"ok\n");
    Some(paths)
}

/// 기존 실행에 경로를 넘긴다. 성공하면 `true`.
fn forward(dir: &Path, paths: &[String]) -> bool {
    // 주 실행이 막 시작해 정보 파일이 아직 없을 수 있다
    for attempt in 0..20 {
        if let Some(info) = read_info(Some(dir)) {
            if send(&info, paths) {
                return true;
            }
        }
        if attempt < 19 {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    false
}

fn send(info: &Info, paths: &[String]) -> bool {
    allow_foreground();
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, info.port));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(500)) else { return false };
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    let msg = Message { v: 1, token: info.token.clone(), paths: paths.iter().take(MAX_PATHS).cloned().collect() };
    let Ok(mut text) = serde_json::to_string(&msg) else { return false };
    text.push('\n');
    if text.len() > MAX_LINE || stream.write_all(text.as_bytes()).is_err() {
        return false;
    }
    let mut ack = String::new();
    BufReader::new(&stream).read_line(&mut ack).is_ok() && ack.trim() == "ok"
}

/// Windows: 이 프로세스가 가진 포그라운드 권한을 다른 프로세스(기존 창)에 넘긴다(`AllowSetForegroundWindow(ASFW_ANY)`).
/// 이것이 없으면 기존 창이 앞으로 나오지 못하고 작업 표시줄만 깜빡인다.
#[cfg(windows)]
fn allow_foreground() {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn AllowSetForegroundWindow(process_id: u32) -> i32;
    }
    // SAFETY: 정수 하나를 받는 Win32 호출이고 포인터를 다루지 않는다(ASFW_ANY = u32::MAX).
    unsafe {
        AllowSetForegroundWindow(u32::MAX);
    }
}

#[cfg(not(windows))]
fn allow_foreground() {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn first_process_is_primary_and_the_second_forwards_paths() {
        let d = tempfile::tempdir().unwrap();
        let Role::Primary(mut primary) = acquire(d.path(), &[]) else { panic!("첫 실행은 주 실행") };
        let (tx, rx) = mpsc::channel::<Vec<String>>();
        primary.listen(move |p| {
            let _ = tx.send(p);
        });
        let second = acquire(d.path(), &["C:\\a.sql".to_string(), "b.db".to_string()]);
        assert!(matches!(second, Role::Forwarded), "두 번째 실행은 넘기고 끝");
        let got = rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(got, ["C:\\a.sql", "b.db"]);
        // 경로 없이 다시 실행해도 넘긴다(창을 앞으로)
        assert!(matches!(acquire(d.path(), &[]), Role::Forwarded));
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn lock_is_released_when_the_primary_goes_away() {
        let d = tempfile::tempdir().unwrap();
        let first = acquire(d.path(), &[]);
        assert!(matches!(first, Role::Primary(_)));
        drop(first);
        assert!(matches!(acquire(d.path(), &[]), Role::Primary(_)), "죽은 주 실행의 잠금은 풀린다");
    }

    fn connect_raw(dir: &Path) -> (TcpStream, String) {
        let info = read_info(Some(dir)).unwrap();
        (TcpStream::connect((Ipv4Addr::LOCALHOST, info.port)).unwrap(), info.token)
    }

    #[test]
    fn wrong_token_oversized_and_garbage_messages_are_dropped() {
        let d = tempfile::tempdir().unwrap();
        let Role::Primary(mut primary) = acquire(d.path(), &[]) else { panic!() };
        let (tx, rx) = mpsc::channel::<Vec<String>>();
        primary.listen(move |p| {
            let _ = tx.send(p);
        });
        // 틀린 토큰
        let (mut s, token) = connect_raw(d.path());
        s.write_all(b"{\"v\":1,\"token\":\"nope\",\"paths\":[\"x.sql\"]}\n").unwrap();
        let mut ack = String::new();
        let _ = BufReader::new(&s).read_line(&mut ack);
        assert!(ack.is_empty(), "거절은 답이 없다");
        // 쓰레기
        let (mut s, _) = connect_raw(d.path());
        s.write_all(b"not json\n").unwrap();
        // 너무 긴 줄
        let (mut s2, _) = connect_raw(d.path());
        let big = format!("{{\"v\":1,\"token\":\"{token}\",\"paths\":[\"{}\"]}}\n", "a".repeat(MAX_LINE));
        let _ = s2.write_all(big.as_bytes());
        // 줄 끝 없는 메시지(시간 초과로 끊김)는 기다리지 않고 바로 아래 올바른 메시지로 확인한다
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "나쁜 메시지는 아무것도 전달하지 않는다");
        // 올바른 메시지는 통과(경로 수·길이 상한도 건다)
        let (mut s3, _) = connect_raw(d.path());
        let paths: Vec<String> = (0..MAX_PATHS + 5).map(|i| format!("f{i}.sql")).chain(["".to_string(), "x".repeat(5000)]).collect();
        let text = serde_json::to_string(&Message { v: 1, token, paths }).unwrap();
        s3.write_all(format!("{text}\n").as_bytes()).unwrap();
        let got = rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(got.len(), MAX_PATHS);
        assert!(got.iter().all(|p| !p.is_empty() && p.len() <= 4096));
    }

    /// 조금씩 흘려 붙잡는 접속이 있어도 둘째 실행의 넘기기는 바로 된다(docs/93).
    #[test]
    fn a_stalled_connection_does_not_block_forwarding() {
        let d = tempfile::tempdir().unwrap();
        let Role::Primary(mut primary) = acquire(d.path(), &[]) else { panic!() };
        let (tx, rx) = mpsc::channel::<Vec<String>>();
        primary.listen(move |p| {
            let _ = tx.send(p);
        });
        let (mut stall, _) = connect_raw(d.path());
        stall.write_all(b"{").unwrap();
        let started = std::time::Instant::now();
        assert!(matches!(acquire(d.path(), &["a.md".to_string()]), Role::Forwarded));
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), ["a.md"]);
        assert!(started.elapsed() < Duration::from_secs(2), "붙잡힌 접속 뒤에 줄 서지 않는다");
        drop(stall);
    }

    #[test]
    fn token_compare_is_exact() {
        assert!(token_eq("abc", "abc"));
        assert!(!token_eq("abc", "abd") && !token_eq("abc", "ab") && !token_eq("", "a"));
        assert_ne!(random_token(), random_token());
        assert_eq!(random_token().len(), 32);
    }
}
