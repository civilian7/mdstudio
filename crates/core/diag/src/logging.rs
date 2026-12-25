use std::path::{Path, PathBuf};

use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{Builder, Rotation};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, fmt};

use crate::options::{Error, Options, default_log_dir};

/// 진단 수명 보관자. 버리면 대기 중인 로그를 파일에 비운다. `main` 끝까지 들고 있는다.
pub struct Guard {
    _worker: WorkerGuard,
    log_dir: PathBuf,
}

impl Guard {
    /// 로그가 쓰이는 폴더.
    pub fn log_dir(&self) -> &Path {
        &self.log_dir
    }

    /// 크래시 보고서 폴더(`<log_dir>/crashes`).
    pub fn crash_dir(&self) -> PathBuf {
        self.log_dir.join("crashes")
    }
}

/// 로깅과 패닉 훅을 설치한다. 프로세스에서 한 번만 부른다.
///
/// - 일자별 회전 파일 `<앱>.<날짜>.log`, 보관 일수 초과분 삭제
/// - `log` 크레이트 출력(GPUI 등)을 같은 곳으로 연결
/// - 필터: `RUST_LOG`가 있으면 그것, 없으면 `Options::level`
pub fn init(opts: Options) -> Result<Guard, Error> {
    let log_dir = match &opts.log_dir {
        Some(d) => d.clone(),
        None => default_log_dir(&opts.app_name).ok_or(Error::NoLogDir)?,
    };
    std::fs::create_dir_all(log_dir.join("crashes"))?;

    let appender = Builder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix(&opts.app_name)
        .filename_suffix("log")
        .max_log_files(opts.retention_days)
        .build(&log_dir)?;
    let (writer, worker) = tracing_appender::non_blocking(appender);

    let filter = match std::env::var("RUST_LOG") {
        Ok(v) if !v.trim().is_empty() => EnvFilter::try_new(v)?,
        _ => EnvFilter::try_new(&opts.level)?,
    };

    let file_layer = fmt::layer().with_writer(writer).with_ansi(false);
    let stderr_layer = opts.stderr.then(|| fmt::layer().with_writer(std::io::stderr));

    // try_init 은 tracing-log 기능으로 log -> tracing 연결(LogTracer)도 설치한다.
    tracing_subscriber::registry()
        .with(filter)
        .with(file_layer)
        .with(stderr_layer)
        .try_init()
        .map_err(|e| Error::AlreadyInstalled(e.to_string()))?;

    if opts.panic_hook {
        crate::crash::install_panic_hook(
            log_dir.join("crashes"),
            &opts.app_name,
            &opts.app_version,
            opts.on_panic.clone(),
        );
    }
    tracing::info!(app = %opts.app_name, version = %opts.app_version, dir = %log_dir.display(), "진단 시작");
    Ok(Guard { _worker: worker, log_dir })
}
