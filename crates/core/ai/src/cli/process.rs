//! CLI 자식 프로세스: 앱 변수를 뺀 환경 변수, 빈 작업 폴더, 창 없음, 취소·시간 초과 때 프로세스 트리째 끝내기.
//!
//! - Windows: Job 객체(`KILL_ON_JOB_CLOSE`). 지킴이가 사라지면(취소로 future 가 버려져도) OS 가 자식과 그 자손을 끝낸다.
//!   lumi-terminal `job.rs`와 같은 방식이다(그 모듈은 비공개이고 lumi-ai 가 터미널 엔진에 기대지 않게 작게 따로 둔다).
//! - Unix: 새 프로세스 그룹(`process_group(0)`)으로 띄우고 `killpg(SIGKILL)`.

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::{Command, Stdio};

/// CLI 자기 인증·설정 변수 앞붙이(이름이 비밀처럼 보여도 넘긴다: 사용자 결정 2026-10-28, CLI 를 있는 그대로 쓴다).
const CLI_OWN: [&str; 4] = ["ANTHROPIC_", "CLAUDE_", "OPENAI_", "CODEX_"];

/// 넘기지 않을 이름: 앱 변수(`SQLSTUDIO_*`·`LUMI_*`)와 CLI 와 무관한 비밀 같은 이름(`*KEY*`·`*TOKEN*`·`*SECRET*` …).
/// `own`은 그 CLI 의 자기 인증 변수 앞붙이(기본 넷에 더해 — [`super::CliDialect::own_env_prefixes`]).
fn dropped(upper: &str, own: &[&str]) -> bool {
    if upper.starts_with("SQLSTUDIO_") || upper.starts_with("LUMI_") {
        return true;
    }
    if CLI_OWN.iter().chain(own).any(|p| upper.starts_with(p)) {
        return false;
    }
    ["KEY", "TOKEN", "SECRET", "PASSWORD", "PASSWD", "CREDENTIAL"].iter().any(|w| upper.contains(w))
}

/// 자식에게 넘길 환경 변수: 이 프로세스 환경에서 [`dropped`]만 뺀 것.
pub fn filtered_env(vars: impl IntoIterator<Item = (OsString, OsString)>) -> Vec<(OsString, OsString)> {
    filtered_env_with(vars, &[])
}

/// [`filtered_env`] + 그 CLI 의 자기 인증 변수 앞붙이(`own`)도 넘긴다.
pub fn filtered_env_with(vars: impl IntoIterator<Item = (OsString, OsString)>, own: &[&str]) -> Vec<(OsString, OsString)> {
    vars.into_iter().filter(|(k, _)| !dropped(&k.to_string_lossy().to_ascii_uppercase(), own)).collect()
}

/// 실행 준비: 환경 비우고 [`filtered_env`]만, 작업 폴더, 표준 입출력 파이프, 창 없음, 새 프로세스 그룹(Unix).
pub fn command(program: &Path, args: &[OsString], cwd: &Path, stdin: bool) -> Command {
    command_with(program, args, cwd, stdin, &[])
}

/// [`command`] + 그 CLI 의 자기 인증 변수([`super::CliDialect::own_env_prefixes`])를 넘긴다.
pub fn command_for(dialect: super::CliDialect, program: &Path, args: &[OsString], cwd: &Path, stdin: bool) -> Command {
    command_with(program, args, cwd, stdin, dialect.own_env_prefixes())
}

fn command_with(program: &Path, args: &[OsString], cwd: &Path, stdin: bool, own: &[&str]) -> Command {
    let mut c = Command::new(program);
    c.args(args.iter().map(OsString::as_os_str).collect::<Vec<&OsStr>>());
    c.env_clear();
    c.envs(filtered_env_with(std::env::vars_os(), own));
    c.current_dir(cwd);
    c.stdin(if stdin { Stdio::piped() } else { Stdio::null() });
    c.stdout(Stdio::piped());
    c.stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        c.process_group(0);
    }
    c
}

/// 앱이 정한 사내 프록시(`lumi_rest::set_process_proxy`)를 자식 환경 변수 `HTTPS_PROXY`·`HTTP_PROXY`·`NO_PROXY`(소문자도)로
/// 넣는다(`api_url`로 해석 — PAC 면 그 주소의 답). 프록시를 정하지 않았거나 그 주소가 바로 가면 손대지 않는다(물려받은 환경 그대로).
/// 프록시에 계정·암호가 있으면 **넣지 않고** `true`(호출자가 알린다): 환경 변수는 같은 사용자의 다른 프로세스가 읽을 수 있다.
/// Windows 통합 인증(중계기)이 켜져 있으면 사내 프록시 대신 앱 안 중계기 주소(`http://lumi:<중계기 비밀>@127.0.0.1:<포트>`)를 넣는다 —
/// 이 비밀은 로컬 중계기 전용이고 사내 계정·암호가 아니다(자식은 계정 없이 중계기를 거쳐 통합 인증으로 나간다).
pub fn apply_proxy_env(cmd: &mut Command, api_url: &str) -> bool {
    let Ok(url) = lumi_rest::Url::parse(api_url) else { return false };
    let env = lumi_rest::proxy_env_for(&url);
    for (k, v) in &env.vars {
        cmd.env(k, v);
    }
    env.withheld_credentials
}

/// 자식 프로세스 트리 지킴이. [`TreeGuard::kill`] 또는 떨어뜨리면(끝나지 않았으면) 트리째 끝낸다.
pub struct TreeGuard {
    #[cfg(windows)]
    job: Option<win::Job>,
    #[cfg(unix)]
    pgid: Option<i32>,
    done: bool,
}

impl TreeGuard {
    /// 방금 띄운 프로세스를 맡는다. `raw`는 Windows 프로세스 핸들, `pid`는 Unix 프로세스 ID.
    #[allow(unused_variables)]
    pub fn adopt(raw: Option<*mut std::ffi::c_void>, pid: Option<u32>) -> Self {
        #[cfg(windows)]
        {
            let job = win::Job::new().filter(|j| raw.is_some_and(|h| j.assign(h)));
            Self { job, done: false }
        }
        #[cfg(unix)]
        {
            Self { pgid: pid.map(|p| p as i32), done: false }
        }
        #[cfg(not(any(windows, unix)))]
        {
            Self { done: false }
        }
    }

    /// 정상으로 끝났다(떨어뜨려도 죽이지 않는다). Windows Job 은 그래도 닫히며 남은 자손을 끝낸다.
    pub fn finished(&mut self) {
        self.done = true;
    }

    /// 트리째 끝낸다.
    pub fn kill(&mut self) {
        #[cfg(windows)]
        if let Some(j) = &self.job {
            j.kill();
        }
        #[cfg(unix)]
        if let Some(pgid) = self.pgid.filter(|p| *p > 0) {
            // SAFETY: 우리가 만든 프로세스 그룹에 신호만 보낸다.
            unsafe {
                libc::killpg(pgid, libc::SIGKILL);
            }
        }
        self.done = true;
    }
}

impl Drop for TreeGuard {
    fn drop(&mut self) {
        if !self.done {
            self.kill();
        }
    }
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
    };

    /// 닫으면 안의 프로세스를 모두 끝내는 Job.
    pub struct Job(OwnedHandle);

    impl Job {
        pub fn new() -> Option<Self> {
            // SAFETY: 기본 보안 속성·이름 없음. 성공하면 우리가 소유한 핸들이다.
            let raw = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if raw.is_null() {
                return None;
            }
            // SAFETY: 방금 만든 핸들.
            let owned = unsafe { OwnedHandle::from_raw_handle(raw as _) };
            // SAFETY: 0 으로 채운 구조체에 플래그 하나만 켠다.
            let ok = unsafe {
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                SetInformationJobObject(
                    owned.as_raw_handle() as _,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const c_void,
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            (ok != 0).then_some(Self(owned))
        }

        pub fn assign(&self, process: *mut c_void) -> bool {
            // SAFETY: 두 핸들 모두 이 호출 동안 유효하다(호출자가 보장).
            unsafe { AssignProcessToJobObject(self.0.as_raw_handle() as _, process as _) != 0 }
        }

        pub fn kill(&self) {
            // SAFETY: 유효한 Job 핸들.
            unsafe { TerminateJobObject(self.0.as_raw_handle() as _, 1) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_drops_app_vars_and_unrelated_secrets() {
        let vars = [
            ("PATH", "p"),
            ("Path", "p2"),
            ("USERPROFILE", "u"),
            ("HTTPS_PROXY", "x"),
            ("ANTHROPIC_API_KEY", "k"),
            ("OPENAI_API_KEY", "k"),
            ("SQLSTUDIO_SINGLE_INSTANCE", "1"),
            ("GITHUB_TOKEN", "t"),
            ("MY_SECRET", "s"),
            ("RANDOM_VAR", "r"),
        ]
        .map(|(k, v)| (OsString::from(k), OsString::from(v)));
        let kept: Vec<String> = filtered_env(vars).into_iter().map(|(k, _)| k.to_string_lossy().into_owned()).collect();
        // CLI 자기 인증 변수는 넘기고, 앱 변수·무관한 비밀 같은 이름은 뺀다
        assert_eq!(kept, ["PATH", "Path", "USERPROFILE", "HTTPS_PROXY", "ANTHROPIC_API_KEY", "OPENAI_API_KEY", "RANDOM_VAR"]);
    }

    /// Gemini CLI 는 자기 인증 변수(`GEMINI_API_KEY`·`GOOGLE_*`)를 받는다. Claude·Codex 쪽 거르기는 그대로다.
    #[test]
    fn gemini_gets_its_own_auth_vars_only() {
        let vars = || {
            [("GEMINI_API_KEY", "k"), ("GOOGLE_API_KEY", "k"), ("GOOGLE_APPLICATION_CREDENTIALS", "p"), ("SQLSTUDIO_AGENT_TOKEN", "t"), ("LUMI_X", "1"), ("GITHUB_TOKEN", "t")]
                .map(|(k, v)| (OsString::from(k), OsString::from(v)))
        };
        let names = |v: Vec<(OsString, OsString)>| v.into_iter().map(|(k, _)| k.to_string_lossy().into_owned()).collect::<Vec<_>>();
        assert_eq!(names(filtered_env_with(vars(), super::super::CliDialect::Gemini.own_env_prefixes())), ["GEMINI_API_KEY", "GOOGLE_API_KEY", "GOOGLE_APPLICATION_CREDENTIALS"]);
        assert!(names(filtered_env(vars())).is_empty(), "Claude·Codex 에는 Google 키를 넘기지 않는다");
    }
}
