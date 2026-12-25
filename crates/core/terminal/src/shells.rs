//! 설치된 셸 찾기. 자동(`auto`) 순서: Windows = PowerShell 7(`pwsh`) → Windows PowerShell → cmd,
//! Unix = `$SHELL` → bash/zsh/sh. (Windows PowerShell 5.1 은 콘솔 코드 페이지 때문에 이모지를 못 내보내
//! 7 을 먼저 쓴다 — docs/39 1.2)

use std::path::{Path, PathBuf};

/// 감지된 셸 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellInfo {
    /// 설정 값(`[terminal] shell`): `pwsh`·`powershell`·`cmd`·`bash`…
    pub id: String,
    /// 화면 이름.
    pub name: String,
    /// 실행 파일 전체 경로.
    pub program: PathBuf,
    /// 기본 인자.
    pub args: Vec<String>,
}

/// 이 PC에서 쓸 수 있는 셸(자동 순서대로).
pub fn detect() -> Vec<ShellInfo> {
    detect_with(&Probe::real())
}

/// 설정 값을 셸로 푼다: `auto`/빈 값 = 첫 감지 셸, 감지된 id, 아니면 실행 파일 경로(존재해야 한다).
pub fn resolve(setting: &str) -> Result<ShellInfo, String> {
    resolve_with(setting, &Probe::real())
}

/// 파일 시스템·환경 조회(시험에서 바꿔 끼운다).
pub struct Probe {
    pub exists: Box<dyn Fn(&Path) -> bool + Send + Sync>,
    pub env: Box<dyn Fn(&str) -> Option<String> + Send + Sync>,
    pub path_dirs: Vec<PathBuf>,
}

impl Probe {
    pub fn real() -> Self {
        let path_dirs = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
        Self {
            exists: Box::new(|p| p.is_file()),
            env: Box::new(|k| std::env::var(k).ok().filter(|v| !v.is_empty())),
            path_dirs,
        }
    }

    #[cfg(windows)]
    fn which(&self, names: &[&str]) -> Option<PathBuf> {
        for dir in &self.path_dirs {
            for n in names {
                let p = dir.join(n);
                if (self.exists)(&p) {
                    return Some(p);
                }
            }
        }
        None
    }
}

pub fn detect_with(probe: &Probe) -> Vec<ShellInfo> {
    let mut out = Vec::new();
    #[cfg(windows)]
    {
        let sys_root = (probe.env)("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        // PowerShell 7: PATH 또는 설치 위치
        let mut pwsh = probe.which(&["pwsh.exe"]);
        if pwsh.is_none() {
            for var in ["ProgramFiles", "ProgramW6432"] {
                if let Some(pf) = (probe.env)(var) {
                    let p = PathBuf::from(pf).join("PowerShell").join("7").join("pwsh.exe");
                    if (probe.exists)(&p) {
                        pwsh = Some(p);
                        break;
                    }
                }
            }
        }
        if let Some(p) = pwsh {
            out.push(ShellInfo { id: "pwsh".into(), name: "PowerShell 7".into(), program: p, args: vec!["-NoLogo".into()] });
        }
        let ps5 = PathBuf::from(&sys_root).join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe");
        if (probe.exists)(&ps5) {
            out.push(ShellInfo { id: "powershell".into(), name: "Windows PowerShell".into(), program: ps5, args: vec!["-NoLogo".into()] });
        }
        let cmd = (probe.env)("COMSPEC")
            .map(PathBuf::from)
            .filter(|p| (probe.exists)(p))
            .unwrap_or_else(|| PathBuf::from(&sys_root).join("System32").join("cmd.exe"));
        if (probe.exists)(&cmd) {
            out.push(ShellInfo { id: "cmd".into(), name: "cmd".into(), program: cmd, args: vec![] });
        }
        // Git Bash 는 자동 순서에 넣지 않고 id 로만 고를 수 있게 한다(맨 뒤)
        if let Some(pf) = (probe.env)("ProgramFiles") {
            let p = PathBuf::from(pf).join("Git").join("bin").join("bash.exe");
            if (probe.exists)(&p) {
                out.push(ShellInfo { id: "gitbash".into(), name: "Git Bash".into(), program: p, args: vec!["--login".into(), "-i".into()] });
            }
        }
    }
    #[cfg(not(windows))]
    {
        let mut seen = std::collections::HashSet::new();
        let mut push = |out: &mut Vec<ShellInfo>, p: PathBuf| {
            if (probe.exists)(&p) && seen.insert(p.clone()) {
                let id = p.file_stem().and_then(|s| s.to_str()).unwrap_or("sh").to_string();
                out.push(ShellInfo { name: id.clone(), id, program: p, args: vec![] });
            }
        };
        if let Some(s) = (probe.env)("SHELL") {
            push(&mut out, PathBuf::from(s));
        }
        for p in ["/bin/bash", "/bin/zsh", "/usr/bin/bash", "/usr/bin/zsh", "/bin/sh"] {
            push(&mut out, PathBuf::from(p));
        }
    }
    let _ = probe;
    out
}

pub fn resolve_with(setting: &str, probe: &Probe) -> Result<ShellInfo, String> {
    let shells = detect_with(probe);
    let s = setting.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("auto") {
        // 자동 순서에는 Git Bash 를 넣지 않는다
        return shells
            .into_iter()
            .find(|i| i.id != "gitbash")
            .ok_or_else(|| "사용할 수 있는 셸을 찾지 못했다".to_string());
    }
    if let Some(found) = shells.iter().find(|i| i.id.eq_ignore_ascii_case(s)) {
        return Ok(found.clone());
    }
    let p = PathBuf::from(s);
    if (probe.exists)(&p) {
        let id = p.file_stem().and_then(|x| x.to_str()).unwrap_or("shell").to_string();
        return Ok(ShellInfo { name: id.clone(), id, program: p, args: vec![] });
    }
    Err(format!("셸을 찾지 못했다: {s}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probe(files: &[&str], env: &[(&str, &str)]) -> Probe {
        let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
        let env: Vec<(String, String)> = env.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        Probe {
            exists: Box::new(move |p| files.iter().any(|f| f == p)),
            env: Box::new(move |k| env.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone())),
            path_dirs: vec![],
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_order_is_pwsh_then_windows_powershell_then_cmd() {
        let pr = probe(
            &[
                r"C:\Program Files\PowerShell\7\pwsh.exe",
                r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
                r"C:\Windows\System32\cmd.exe",
            ],
            &[("SystemRoot", r"C:\Windows"), ("ProgramFiles", r"C:\Program Files")],
        );
        let ids: Vec<_> = detect_with(&pr).into_iter().map(|s| s.id).collect();
        assert_eq!(ids, ["pwsh", "powershell", "cmd"]);
        assert_eq!(resolve_with("auto", &pr).unwrap().id, "pwsh");
        assert_eq!(resolve_with("", &pr).unwrap().id, "pwsh");
        assert_eq!(resolve_with("CMD", &pr).unwrap().id, "cmd");
    }

    #[cfg(windows)]
    #[test]
    fn windows_without_pwsh_falls_back() {
        let pr = probe(
            &[r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe", r"C:\Windows\System32\cmd.exe"],
            &[("SystemRoot", r"C:\Windows")],
        );
        assert_eq!(resolve_with("auto", &pr).unwrap().id, "powershell");
    }

    #[test]
    fn unknown_setting_is_an_error_and_a_path_is_accepted() {
        let pr = probe(&["/opt/mysh"], &[]);
        assert!(resolve_with("nope", &pr).is_err());
        assert_eq!(resolve_with("/opt/mysh", &pr).unwrap().program, PathBuf::from("/opt/mysh"));
    }
}
