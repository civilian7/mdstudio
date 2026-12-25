//! lumiStudio 진단 계층: 로깅, 패닉 훅, 크래시 보고서, 프로세스 밖 미니덤프([`minidump`], 로컬만).
//!
//! GPUI 등 UI 툴킷에 의존하지 않는다. 앱은 `main` 첫머리에서 [`init`]을 호출하고
//! 반환된 [`Guard`]를 `main`이 끝날 때까지 들고 있는다.
//!
//! ```no_run
//! let _diag = lumi_diag::init(lumi_diag::Options::new("sql-studio").app_version("0.1.0"))
//!     .expect("진단 초기화");
//! tracing::info!("시작");
//! ```

mod crash;
pub mod crash_files;
mod logging;
pub mod minidump;
mod options;
pub mod recent;
mod scrub;

pub use crash::{CrashReport, PanicCallback, install_panic_hook};
pub use recent::recent_problems;
pub use scrub::{MASK, USER_MASK, scrub, scrub_with};
pub use logging::{Guard, init};
pub use options::{Error, Options, default_log_dir};
