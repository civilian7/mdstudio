use std::backtrace::Backtrace;
use std::fmt::Write as _;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// 패닉 보고서를 쓴 뒤 호출되는 콜백 형식.
pub type PanicCallback = Arc<dyn Fn(&CrashReport) + Send + Sync>;

/// 기록된 패닉 한 건.
#[derive(Debug, Clone)]
pub struct CrashReport {
    /// 보고서 파일 경로(쓰기에 실패하면 `None`).
    pub path: Option<PathBuf>,
    /// 패닉 스레드 이름.
    pub thread: String,
    /// 패닉 메시지(`scrub` 적용 후).
    pub message: String,
    /// `파일:줄:열`.
    pub location: String,
    /// 보고서 전문.
    pub text: String,
}

/// 패닉 훅을 설치한다. 이전 훅(기본 훅 등)은 보고서를 쓴 뒤 이어서 호출한다.
///
/// 보고서는 `crash_dir/crash-<날짜시각>-<pid>.txt`에 쓰고 `error` 수준으로 로그를 남긴 뒤
/// `callback`을 부른다. 훅 안에서 다시 패닉하지 않도록 파일 입출력 실패는 무시한다.
pub fn install_panic_hook(
    crash_dir: PathBuf,
    app_name: &str,
    app_version: &str,
    callback: Option<PanicCallback>,
) {
    let previous = std::panic::take_hook();
    let app_name = app_name.to_string();
    let app_version = app_version.to_string();
    std::panic::set_hook(Box::new(move |info| {
        let report = write_report(&crash_dir, &app_name, &app_version, info);
        tracing::error!(
            thread = %report.thread,
            location = %report.location,
            report = ?report.path,
            "패닉: {}",
            report.message
        );
        if let Some(cb) = &callback {
            cb(&report);
        }
        previous(info);
    }));
}

fn payload_message(info: &PanicHookInfo<'_>) -> String {
    let p = info.payload();
    if let Some(s) = p.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = p.downcast_ref::<String>() {
        s.clone()
    } else {
        "(문자열이 아닌 패닉 값)".to_string()
    }
}

fn write_report(dir: &Path, app: &str, version: &str, info: &PanicHookInfo<'_>) -> CrashReport {
    let thread = std::thread::current().name().unwrap_or("<이름 없음>").to_string();
    let message = crate::scrub(&payload_message(info));
    let location = info
        .location()
        .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
        .unwrap_or_else(|| "<알 수 없음>".into());
    let now = chrono::Local::now();
    let backtrace = crate::scrub(&Backtrace::force_capture().to_string());

    let mut text = String::new();
    let _ = writeln!(text, "앱: {app} {version}");
    let _ = writeln!(text, "시각: {}", now.to_rfc3339());
    let _ = writeln!(text, "OS: {} {}", std::env::consts::OS, std::env::consts::ARCH);
    let _ = writeln!(text, "프로세스: {}", std::process::id());
    let _ = writeln!(text, "스레드: {thread}");
    let _ = writeln!(text, "위치: {location}");
    let _ = writeln!(text, "메시지: {message}");
    let _ = writeln!(text, "\n--- 백트레이스 ---\n{backtrace}");

    let name = format!("crash-{}-{}.txt", now.format("%Y%m%d-%H%M%S%.3f"), std::process::id());
    let path = dir.join(name);
    let path = (std::fs::create_dir_all(dir).is_ok() && std::fs::write(&path, &text).is_ok()).then_some(path);
    CrashReport { path, thread, message, location, text }
}
