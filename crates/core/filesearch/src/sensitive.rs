//! 들어가지 않을 경로 목록(시스템 폴더·자격 증명 폴더·자격 증명 파일). 파일 찾기([`crate::Request::blocked`])와
//! 스크립트 파일 권한(`lumi_script_db::Guard`)이 같은 목록을 쓴다 — 목록은 여기 한 곳.
//!
//! 실제 경로(`std::fs::canonicalize`)로 바꿔 둔다: 정션·8.3 이름·대소문자로 돌아 들어오지 못하게. 없는 경로는 빠진다.

use std::path::{Path, PathBuf};

/// 막을 경로 셋.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SensitivePaths {
    /// OS·프로그램 폴더(Windows `SystemRoot`·`Program Files`·`ProgramData` …, 유닉스 `/etc`·`/usr` …).
    pub system: Vec<PathBuf>,
    /// 자격 증명·브라우저 프로필 폴더(홈 아래 `.ssh`·`.aws`·`AppData\…\Credentials` …).
    pub secret_dirs: Vec<PathBuf>,
    /// 자격 증명 파일(`.git-credentials`·`.netrc`·`.pgpass` …).
    pub secret_files: Vec<PathBuf>,
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// 홈 폴더(`USERPROFILE`/`HOME`).
pub fn home_dir() -> Option<PathBuf> {
    env_path(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
}

impl SensitivePaths {
    /// 목록을 만든다(`home` = 비면 [`home_dir`]). 실제 경로로 바꾼 것만 남긴다.
    pub fn new(home: Option<&Path>) -> Self {
        let home = home.map(Path::to_path_buf).or_else(home_dir);
        let mut system: Vec<PathBuf> = Vec::new();
        if cfg!(windows) {
            for v in ["SystemRoot", "windir", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData", "CommonProgramFiles"] {
                system.extend(env_path(v));
            }
        } else {
            // /var·/private 전체는 막지 않는다(macOS 임시 폴더가 /private/var/folders)
            for d in [
                "/etc", "/usr", "/bin", "/sbin", "/lib", "/lib64", "/boot", "/proc", "/sys", "/dev", "/root", "/var/lib", "/var/log", "/var/run",
                "/System", "/Library", "/private/etc", "/private/var/db", "/Applications",
            ] {
                system.push(PathBuf::from(d));
            }
        }
        let mut secret_dirs: Vec<PathBuf> = Vec::new();
        let mut secret_files: Vec<PathBuf> = Vec::new();
        if let Some(h) = &home {
            for d in [
                ".ssh", ".aws", ".azure", ".gnupg", ".kube", ".docker", ".config/gcloud", ".config/gh", ".local/share/keyrings", ".password-store",
                ".mozilla", ".config/google-chrome", ".config/chromium", "Library/Keychains", "Library/Cookies",
                "AppData/Roaming/Microsoft/Credentials", "AppData/Local/Microsoft/Credentials", "AppData/Roaming/Microsoft/Protect",
                "AppData/Roaming/Microsoft/Crypto", "AppData/Roaming/Microsoft/SystemCertificates", "AppData/Local/Microsoft/Vault",
                "AppData/Local/Google/Chrome/User Data", "AppData/Local/Microsoft/Edge/User Data", "AppData/Roaming/Mozilla/Firefox/Profiles",
            ] {
                secret_dirs.push(h.join(d));
            }
            for f in [".git-credentials", ".netrc", "_netrc", ".pgpass", ".my.cnf", ".npmrc", ".pypirc", ".bash_history", ".zsh_history"] {
                secret_files.push(h.join(f));
            }
        }
        if cfg!(windows)
            && let Some(app) = env_path("APPDATA")
        {
            secret_files.push(app.join("postgresql").join("pgpass.conf"));
        }
        let c = |v: Vec<PathBuf>| v.iter().filter_map(|p| std::fs::canonicalize(p).ok()).collect::<Vec<_>>();
        Self { system: c(system), secret_dirs: c(secret_dirs), secret_files: c(secret_files) }
    }

    /// 셋을 한 목록으로([`crate::Request::blocked`]에 넘길 꼴).
    pub fn all(&self) -> Vec<PathBuf> {
        self.system.iter().chain(&self.secret_dirs).chain(&self.secret_files).cloned().collect()
    }
}

/// 파일 찾기가 들어가지 않을 경로(시스템·자격 증명 폴더·파일, 실제 경로). SQLStudio·MDStudio 찾기 도구 창이 쓴다.
pub fn blocked_paths() -> Vec<PathBuf> {
    SensitivePaths::new(None).all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_files_under_the_given_home() {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join(".ssh")).unwrap();
        std::fs::write(home.path().join(".netrc"), "x").unwrap();
        let s = SensitivePaths::new(Some(home.path()));
        let real = std::fs::canonicalize(home.path()).unwrap();
        assert_eq!(s.secret_dirs, vec![real.join(".ssh")]);
        assert!(s.secret_files.contains(&real.join(".netrc")));
        assert!(!s.all().is_empty());
        if cfg!(windows) {
            assert!(!s.system.is_empty(), "SystemRoot and Program Files exist on Windows");
        }
    }
}
