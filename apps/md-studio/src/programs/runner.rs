//! 외부 프로그램 실행기(툴킷 독립): **셸 없이 인자 배열**로 띄운다.
//!
//! - 출력을 받지 않으면 띄우고 끝(콘솔 프로그램은 제 콘솔 창을 갖는다 — Delphi 「Tools」 와 같다).
//! - 출력을 받으면: 표준 입력은 비우고, 콘솔 창 없이(`CREATE_NO_WINDOW`), 표준 출력·오류를 따로 받는다. 시간 한도([`TIMEOUT`])를
//!   넘기거나 취소하면 프로세스를 끝낸다. 받는 양은 흐름마다 [`MAX_OUTPUT`] 까지(넘으면 마지막 줄바꿈에서 자르고 표시한다).
//!   글자는 `md_studio_document::decode_bytes` 로 푼다(BOM → UTF-8 → CP949 — 한국어 Windows 콘솔 프로그램의 OEM 출력).
//! - 프로세스가 끝난 뒤에도 손자 프로세스가 출력 관을 쥐고 있으면 읽기를 2초만 기다리고 그만둔다(앱이 멈추지 않게).

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// 출력 받기 시간 한도.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(120);
/// 흐름(표준 출력·오류)마다 받는 양 한도.
pub(crate) const MAX_OUTPUT: usize = 1 << 20;

/// 출력을 받은 실행 결과.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Captured {
    pub stdout: String,
    pub stderr: String,
    /// 한도를 넘어 자른 흐름이 있다.
    pub truncated: bool,
    /// 종료 코드(끝내 버렸으면 `None`).
    pub code: Option<i32>,
    pub timed_out: bool,
    pub cancelled: bool,
}

fn base_command(program: &Path, args: &[String], dir: &Path) -> Command {
    let mut c = Command::new(program);
    c.args(args).current_dir(dir);
    c
}

/// 출력을 받지 않고 띄운다.
pub(crate) fn spawn_detached(program: &Path, args: &[String], dir: &Path) -> std::io::Result<()> {
    let child = base_command(program, args, dir).spawn()?;
    // macOS·Linux: 끝난 자식을 거두지 않으면 앱이 끝날 때까지 좀비로 남는다 — 기다리는 스레드 하나(Windows 는 핸들만 닫으면 된다)
    #[cfg(unix)]
    {
        let mut child = child;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
    #[cfg(not(unix))]
    drop(child);
    Ok(())
}

/// 바이트를 한도에서 자른다(마지막 줄바꿈까지 — 여러 바이트 글자를 가르지 않게). 잘랐으면 `true`.
fn clip(buf: &mut Vec<u8>, max: usize) -> bool {
    if buf.len() <= max {
        return false;
    }
    buf.truncate(max);
    if let Some(nl) = buf.iter().rposition(|&b| b == b'\n') {
        buf.truncate(nl + 1);
    }
    true
}

/// 받은 바이트를 글로(BOM → UTF-8 → CP949). 줄 끝은 LF 로.
pub(crate) fn decode(bytes: &[u8]) -> String {
    md_studio_document::decode_bytes(bytes).text.replace("\r\n", "\n")
}

/// 흐름 하나를 끝까지(한도 + 1 바이트까지만 담고 나머지는 읽어 버린다 — 관이 막혀 프로그램이 멈추지 않게).
fn drain(mut r: impl std::io::Read, max: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    loop {
        match r.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if out.len() <= max {
                    let room = max + 1 - out.len();
                    out.extend_from_slice(&chunk[..n.min(room)]);
                }
            }
        }
    }
    out
}

/// 띄우고 끝날 때까지 출력을 받는다(배경 스레드에서 부른다). `cancel` 이 서면 끝낸다.
pub(crate) fn run_captured(program: &Path, args: &[String], dir: &Path, timeout: Duration, max: usize, cancel: Arc<AtomicBool>) -> std::io::Result<Captured> {
    let mut c = base_command(program, args, dir);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = c.spawn()?;
    let (tx, rx) = std::sync::mpsc::channel::<(bool, Vec<u8>)>();
    if let Some(out) = child.stdout.take() {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send((true, drain(out, max)));
        });
    }
    if let Some(err) = child.stderr.take() {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send((false, drain(err, max)));
        });
    }
    drop(tx);
    let start = Instant::now();
    let mut result = Captured::default();
    loop {
        if let Some(status) = child.try_wait()? {
            result.code = status.code();
            break;
        }
        if cancel.load(Ordering::SeqCst) || start.elapsed() >= timeout {
            result.cancelled = cancel.load(Ordering::SeqCst);
            result.timed_out = !result.cancelled;
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    // 읽기 스레드: 프로세스가 끝났으니 곧 EOF — 손자가 관을 쥐고 있으면 2초만 기다린다
    let deadline = Instant::now() + Duration::from_secs(2);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(left) {
            Ok((true, b)) => out = b,
            Ok((false, b)) => err = b,
            Err(_) => break,
        }
    }
    result.truncated = clip(&mut out, max) | clip(&mut err, max);
    result.stdout = decode(&out);
    result.stderr = decode(&err);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_cuts_at_the_last_newline() {
        let mut b = b"line1\nline2\nline3".to_vec();
        assert!(!clip(&mut b.clone(), 100));
        assert!(clip(&mut b, 14));
        assert_eq!(b, b"line1\nline2\n");
        // 줄바꿈이 없으면 한도에서 그대로
        let mut b = b"abcdef".to_vec();
        assert!(clip(&mut b, 3));
        assert_eq!(b, b"abc");
    }

    #[test]
    fn decode_reads_utf8_and_cp949() {
        assert_eq!(decode("한글\r\nok".as_bytes()), "한글\nok");
        // CP949 「한글」
        assert_eq!(decode(b"\xC7\xD1\xB1\xDB\r\n"), "한글\n");
    }

    /// 시스템의 안전한 읽기 전용 프로그램(`where.exe` — 파일을 찾아 경로만 출력한다)으로 출력 받기·종료 코드를 확인한다.
    #[test]
    #[cfg(windows)]
    fn captures_output_of_a_system_program_without_a_shell() {
        let sys = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let exe = Path::new(&sys).join("System32").join("where.exe");
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a b & c.txt"), "x").unwrap();
        // 인자 하나에 빈칸·& 가 있어도 그대로 한 인자(셸이 없으므로 & 가 명령이 되지 않는다)
        let r = run_captured(&exe, &["/R".into(), dir.path().display().to_string(), "a b & c.txt".into()], dir.path(), TIMEOUT, MAX_OUTPUT, Arc::default()).unwrap();
        assert_eq!(r.code, Some(0), "{r:?}");
        assert!(r.stdout.contains("a b & c.txt"), "{r:?}");
        assert!(!r.timed_out && !r.cancelled && !r.truncated);
        // 없는 이름: 종료 코드 1, 오류 흐름에 글
        let r = run_captured(&exe, &["/R".into(), dir.path().display().to_string(), "none-such.txt".into()], dir.path(), TIMEOUT, MAX_OUTPUT, Arc::default()).unwrap();
        assert_eq!(r.code, Some(1), "{r:?}");
        assert!(r.stdout.is_empty());
        // 한도: 아주 작은 한도면 잘린다
        for i in 0..50 {
            std::fs::write(dir.path().join(format!("f{i:02}.txt")), "x").unwrap();
        }
        let r = run_captured(&exe, &["/R".into(), dir.path().display().to_string(), "*.txt".into()], dir.path(), TIMEOUT, 200, Arc::default()).unwrap();
        assert!(r.truncated && r.stdout.len() <= 200, "{}", r.stdout.len());
        assert!(r.stdout.ends_with('\n'), "줄바꿈에서 자른다");
    }

    /// macOS·Linux: `#!` 스크립트는 셸 문자가 든 인자를 **그대로** `$1` 로 받는다(배치 파일과 달리 명령 줄을 다시 해석하지 않는다 —
    /// 그래서 `.sh`·`.command` 는 실행 권한만 있으면 받는다). 시간 한도도 같은 실행기로.
    #[test]
    #[cfg(unix)]
    fn scripts_receive_arguments_verbatim_and_time_out() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("echo-arg.command");
        std::fs::write(&script, "#!/bin/sh\nprintf '[%s]\\n' \"$@\"\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let tricky = "a b; touch PWNED $(touch PWNED2) `touch PWNED3` & | > x \"q\" '".to_string();
        let r = run_captured(&script, &[tricky.clone(), "-x".into()], dir.path(), TIMEOUT, MAX_OUTPUT, Arc::default()).unwrap();
        assert_eq!(r.code, Some(0), "{r:?}");
        assert_eq!(r.stdout, format!("[{tricky}]\n[-x]\n"));
        for f in ["PWNED", "PWNED2", "PWNED3", "x"] {
            assert!(!dir.path().join(f).exists(), "인자가 명령으로 돌았다: {f}");
        }
        // 시간 한도: 끝내 버린다
        let sleeper = dir.path().join("sleep.sh");
        std::fs::write(&sleeper, "#!/bin/sh\nsleep 30\n").unwrap();
        std::fs::set_permissions(&sleeper, std::fs::Permissions::from_mode(0o755)).unwrap();
        let t = Instant::now();
        let r = run_captured(&sleeper, &[], dir.path(), Duration::from_millis(400), MAX_OUTPUT, Arc::default()).unwrap();
        assert!(r.timed_out && r.code.is_none(), "{r:?}");
        assert!(t.elapsed() < Duration::from_secs(10));
    }

    /// 시간 한도·취소: 오래 도는 시스템 프로그램(`ping -n 30 127.0.0.1` — 자기 PC 에만 보낸다)을 끝낸다.
    #[test]
    #[cfg(windows)]
    fn timeout_and_cancel_end_the_process() {
        let sys = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let exe = Path::new(&sys).join("System32").join("PING.EXE");
        let dir = tempfile::tempdir().unwrap();
        let args: Vec<String> = ["-n", "30", "127.0.0.1"].map(String::from).to_vec();
        let t = Instant::now();
        let r = run_captured(&exe, &args, dir.path(), Duration::from_millis(500), MAX_OUTPUT, Arc::default()).unwrap();
        assert!(r.timed_out && r.code.is_none(), "{r:?}");
        assert!(t.elapsed() < Duration::from_secs(10));
        let cancel = Arc::new(AtomicBool::new(false));
        let c2 = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            c2.store(true, Ordering::SeqCst);
        });
        let r = run_captured(&exe, &args, dir.path(), TIMEOUT, MAX_OUTPUT, cancel).unwrap();
        assert!(r.cancelled && !r.timed_out, "{r:?}");
    }
}
