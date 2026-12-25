//! 사용자(설정) 폴더 갈래 바꾸기: 설치형 ↔ 포터블(원본 `LumiMD.Paths` `MdSetInstallKind`·`MdCanChangeInstallKind` +
//! `TSCGlobal.TSCPath.SetPortable`·`CopyTreeKeepingTarget`).
//!
//! 판정은 공용 `lumi_settings::paths`(실행 파일 옆 표시 파일이 있으면 포터블). 여기는 **바꾸는** 규칙만.
//! - 표시 파일을 **먼저** 손댄다 — 거기서 실패하면(읽기 전용 매체) 옮기지도 않는다. 뒤집으면 옮겨 놓고 갈래는 그대로인 어정쩡한
//!   상태가 남는다.
//! - 옛 자리 → 새 자리로 베끼되 **새 자리에 이미 있는 파일은 건드리지 않는다**, 옛 자리의 파일은 지우지 않는다.
//! - 바뀐 자리는 **다음에 시작할 때부터** 쓴다 — 도는 중에 갈아 끼우면 읽어 둔 설정을 저장할 때 두 자리가 뒤섞인다.
//! - `Program Files`·`ProgramData` 아래 설치본은 포터블로 갈 수 없다(쓸 수 없는 자리, 원본 `IsSystemLocation`).
//! - 원본과 다른 점: 원본은 「설치형」도 표시 파일(`installed.marker`)로 적었다(기본이 포터블이라). 여기는 기본이 설치형이라
//!   포터블 표시 파일을 지우면 설치형이다. 환경 변수(`MDSTUDIO_CONFIG_DIR`)로 자리를 정한 경우는 바꿀 수 없다.

use std::path::{Path, PathBuf};

/// 갈래를 바꿀 수 없는 까닭.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// 실행 파일이 시스템 자리(`Program Files` 등) 아래.
    SystemInstall,
    /// 환경 변수·명령줄로 자리를 정했다(그 변수 이름).
    Overridden(String),
    /// 실행 파일 자리를 모른다.
    NoExeDir,
}

/// `dir` 이 `root` 아래인가(글자 비교, Windows 는 대소문자 무시, 경계에 구분자).
fn is_under(dir: &Path, root: &Path) -> bool {
    let norm = |p: &Path| {
        let s = p.to_string_lossy().replace('\\', "/");
        let s = s.trim_end_matches('/').to_string();
        if cfg!(windows) { s.to_lowercase() } else { s }
    };
    let (d, r) = (norm(dir), norm(root));
    !r.is_empty() && (d == r || d.starts_with(&format!("{r}/")))
}

/// 시스템 자리인가(원본 `IsSystemLocation` — `ProgramFiles`·`ProgramFiles(x86)`·`ProgramW6432`·`ProgramData`). `env` 는 시험에서 바꿔 끼운다.
pub fn is_system_location(dir: &Path, env: &dyn Fn(&str) -> Option<String>) -> bool {
    ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData"]
        .iter()
        .filter_map(|v| env(v))
        .filter(|v| !v.is_empty())
        .any(|root| is_under(dir, Path::new(&root)))
}

/// `src` 아래를 `dst` 로 베낀다. 이미 있는 파일은 두고(원본 `CopyTreeKeepingTarget`), 링크는 따라가지 않는다. 베낀 파일 수.
pub fn copy_tree_keeping_target(src: &Path, dst: &Path) -> std::io::Result<usize> {
    if !src.is_dir() || is_under(src, dst) && is_under(dst, src) {
        return Ok(0);
    }
    // 새 자리가 옛 자리 안이면(포터블 폴더를 설정 폴더 안에 두는 등) 끝없이 베끼지 않게 막는다
    if is_under(dst, src) {
        return Err(std::io::Error::other("target is inside the source folder"));
    }
    std::fs::create_dir_all(dst)?;
    let mut n = 0;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let kind = e.file_type()?;
        let to = dst.join(e.file_name());
        if kind.is_dir() {
            n += copy_tree_keeping_target(&e.path(), &to)?;
        } else if kind.is_file() && !to.exists() {
            std::fs::copy(e.path(), &to)?;
            n += 1;
        }
    }
    Ok(n)
}

/// 갈래 바꾸기 계획.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Switch {
    /// 포터블로 가는가(아니면 설치형으로).
    pub to_portable: bool,
    /// 지금 설정 폴더.
    pub from: PathBuf,
    /// 다음 시작부터 쓸 설정 폴더.
    pub to: PathBuf,
    /// 쓸(포터블) 또는 지울(설치형) 표시 파일들.
    pub markers: Vec<PathBuf>,
}

/// 계획을 세운다. `portable_now` = 지금 포터블인가, `exe_dir`·`platform_dir`(= 플랫폼 설정 폴더/앱 이름)·표시 파일 이름·포터블 폴더 이름.
pub fn plan(
    portable_now: bool,
    from: &Path,
    exe_dir: Option<&Path>,
    platform_dir: Option<&Path>,
    markers: &[&str],
    portable_dir: &str,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Switch, Blocked> {
    let exe = exe_dir.ok_or(Blocked::NoExeDir)?;
    let to_portable = !portable_now;
    if to_portable && is_system_location(exe, env) {
        return Err(Blocked::SystemInstall);
    }
    let to = if to_portable { exe.join(portable_dir) } else { platform_dir.ok_or(Blocked::NoExeDir)?.to_path_buf() };
    let markers = if to_portable { markers.first().map(|m| exe.join(m)).into_iter().collect() } else { markers.iter().map(|m| exe.join(m)).collect() };
    Ok(Switch { to_portable, from: from.to_path_buf(), to, markers })
}

/// 실행한다: 표시 파일 먼저, 그다음 베끼기. 베낀 파일 수.
pub fn apply(s: &Switch, marker_note: &str) -> std::io::Result<usize> {
    if s.to_portable {
        for m in &s.markers {
            std::fs::write(m, format!("{marker_note}\n"))?;
        }
    } else {
        for m in &s.markers {
            if m.exists() {
                std::fs::remove_file(m)?;
            }
        }
    }
    copy_tree_keeping_target(&s.from, &s.to)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_env(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn system_location_blocks_portable() {
        let env = |v: &str| (v == "ProgramFiles").then(|| "C:\\Program Files".to_string());
        assert!(is_system_location(Path::new("C:/Program Files/MDStudio"), &env));
        assert!(!is_system_location(Path::new("C:/Program Files Extra/MDStudio"), &env));
        assert!(!is_system_location(Path::new("D:/tools/MDStudio"), &env));
        let r = plan(false, Path::new("C:/cfg"), Some(Path::new("C:/Program Files/MDStudio")), Some(Path::new("C:/cfg")), &["portable"], "config", &env);
        assert_eq!(r, Err(Blocked::SystemInstall));
        // 설치형으로 돌아가는 것은 늘 된다
        assert!(plan(true, Path::new("C:/Program Files/MDStudio/config"), Some(Path::new("C:/Program Files/MDStudio")), Some(Path::new("C:/cfg")), &["portable"], "config", &env).is_ok());
    }

    #[test]
    fn switch_both_ways_keeps_existing_files() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("app");
        let platform = tmp.path().join("appdata").join("MDStudio");
        std::fs::create_dir_all(&exe).unwrap();
        std::fs::create_dir_all(platform.join("templates")).unwrap();
        std::fs::write(platform.join("config.toml"), "a = 1").unwrap();
        std::fs::write(platform.join("templates").join("t.md"), "글").unwrap();
        // 포터블로: 표시 파일을 쓰고 설정을 베낀다(옛 자리는 그대로)
        let s = plan(false, &platform, Some(&exe), Some(&platform), &["portable"], "config", &no_env).unwrap();
        assert_eq!(s.to, exe.join("config"));
        std::fs::create_dir_all(exe.join("config")).unwrap();
        std::fs::write(exe.join("config").join("config.toml"), "keep").unwrap();
        assert_eq!(apply(&s, "note").unwrap(), 1);
        assert!(exe.join("portable").is_file());
        assert_eq!(std::fs::read_to_string(exe.join("config").join("config.toml")).unwrap(), "keep");
        assert_eq!(std::fs::read_to_string(exe.join("config").join("templates").join("t.md")).unwrap(), "글");
        assert!(platform.join("config.toml").is_file());
        // 설치형으로: 표시 파일을 지운다
        let back = plan(true, &exe.join("config"), Some(&exe), Some(&platform), &["portable"], "config", &no_env).unwrap();
        apply(&back, "").unwrap();
        assert!(!exe.join("portable").exists());
    }

    #[test]
    fn refuses_copying_into_itself() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("a"), "x").unwrap();
        assert!(copy_tree_keeping_target(tmp.path(), &tmp.path().join("inner")).is_err());
    }
}
