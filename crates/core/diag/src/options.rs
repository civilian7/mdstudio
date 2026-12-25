use std::path::PathBuf;
use std::sync::Arc;

use crate::crash::{CrashReport, PanicCallback};

/// 진단 초기화 오류.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// 플랫폼 데이터 폴더를 알 수 없다(홈 폴더 없음). `Options::log_dir`로 직접 지정한다.
    #[error("로그 폴더를 정할 수 없다")]
    NoLogDir,
    /// 폴더 생성 또는 파일 입출력 실패.
    #[error("입출력 오류: {0}")]
    Io(#[from] std::io::Error),
    /// 로그 파일 appender 생성 실패.
    #[error("로그 파일 설정 오류: {0}")]
    Appender(#[from] tracing_appender::rolling::InitError),
    /// 전역 구독자가 이미 설치되어 있다(`init`을 두 번 불렀거나 다른 로거가 있다).
    #[error("전역 로거가 이미 설치되어 있다: {0}")]
    AlreadyInstalled(String),
    /// 필터 문자열 오류.
    #[error("로그 필터 오류: {0}")]
    Filter(#[from] tracing_subscriber::filter::ParseError),
}

/// [`crate::init`] 설정.
#[derive(Clone)]
pub struct Options {
    pub(crate) app_name: String,
    pub(crate) app_version: String,
    pub(crate) log_dir: Option<PathBuf>,
    pub(crate) level: String,
    pub(crate) retention_days: usize,
    pub(crate) stderr: bool,
    pub(crate) panic_hook: bool,
    pub(crate) on_panic: Option<PanicCallback>,
}

impl Options {
    /// 앱 이름으로 기본 설정을 만든다. 이름은 폴더와 파일 이름에 쓰인다.
    pub fn new(app_name: impl Into<String>) -> Self {
        Self {
            app_name: app_name.into(),
            app_version: "unknown".into(),
            log_dir: None,
            // `odbc_api`는 드라이버 진단 글(사용자 이름이 든 "Login failed for user …" 등)을 경고로 남긴다: 오류만 (docs/35)
            // `russh`는 debug·trace 에 SSH 식별 글·패킷 정보를 남긴다: 경고 이상만 (docs/43 5.1)
            level: "info,odbc_api=error,russh=warn".into(),
            retention_days: 30,
            stderr: cfg!(debug_assertions),
            panic_hook: true,
            on_panic: None,
        }
    }

    /// 크래시 보고서에 적을 앱 버전.
    pub fn app_version(mut self, v: impl Into<String>) -> Self {
        self.app_version = v.into();
        self
    }

    /// 로그 폴더를 직접 정한다. 생략하면 [`default_log_dir`].
    pub fn log_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.log_dir = Some(dir.into());
        self
    }

    /// 기본 필터(`info`, `warn,lumi_db=debug` 등). 환경 변수 `RUST_LOG`가 있으면 그것이 이긴다.
    pub fn level(mut self, filter: impl Into<String>) -> Self {
        self.level = filter.into();
        self
    }

    /// 로그 파일 보관 일수(기본 30). 오래된 파일은 회전 때 지워진다.
    pub fn retention_days(mut self, days: usize) -> Self {
        self.retention_days = days.max(1);
        self
    }

    /// 표준 오류 출력 여부. 기본은 디버그 빌드에서만 켠다.
    pub fn stderr(mut self, on: bool) -> Self {
        self.stderr = on;
        self
    }

    /// 패닉 훅 설치 여부(기본 켬).
    pub fn panic_hook(mut self, on: bool) -> Self {
        self.panic_hook = on;
        self
    }

    /// 패닉 보고서를 쓴 뒤 호출할 콜백(오류 대화상자 등). 패닉 스레드에서 실행된다.
    pub fn on_panic(mut self, f: impl Fn(&CrashReport) + Send + Sync + 'static) -> Self {
        self.on_panic = Some(Arc::new(f));
        self
    }
}

/// 앱의 기본 로그 폴더: 플랫폼 로컬 데이터 폴더 아래 `<앱>/logs`.
///
/// - Windows: `%LOCALAPPDATA%\<앱>\data\logs`
/// - macOS: `~/Library/Application Support/<앱>/logs`
/// - Linux: `~/.local/share/<앱>/logs` (`XDG_DATA_HOME` 우선)
pub fn default_log_dir(app_name: &str) -> Option<PathBuf> {
    let dirs = directories::ProjectDirs::from("", "", app_name)?;
    Some(dirs.data_local_dir().join("logs"))
}
