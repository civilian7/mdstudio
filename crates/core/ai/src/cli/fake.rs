//! 시험용 가짜 CLI(`claude`·`codex` 대용 스크립트). 실제 CLI·클라우드를 부르지 않고 감지·호출 규칙을 시험한다.
//! Windows 는 `.cmd`, Unix 는 `sh` 스크립트. 본 호출이면 인수·작업 폴더·환경 변수·표준 입력을 `log` 폴더에 적고
//! `out.txt`를 표준 출력으로 낸다. `--mcp-config <파일>`을 받으면 그 파일을 `log/mcp.json`으로 베낀다(에이전트 모드 시험).
//! 기록·파일 베끼기는 지연(`delay_secs`) **전에** 끝낸다 — 시험이 CLI 가 도는 동안 기록을 읽고 MCP 서버를 두드릴 수 있게. 지연은 루프백 `ping`(Windows)·`sleep`(Unix)으로 흉내 낸다(외부 네트워크 없음).

use std::path::{Path, PathBuf};

use super::CliDialect;

/// 가짜 동작.
#[derive(Debug, Clone, Default)]
pub struct FakeCli {
    /// `--version` 출력. `None`이면 종료 코드 1.
    pub version: Option<String>,
    /// `--version` 전에 기다릴 초(시간 초과 시험).
    pub version_delay_secs: u32,
    /// 도움말 글(`--help`, `exec --help`).
    pub help: String,
    /// 도움말 전에 기다릴 초(부하·콜드 스타트 흉내).
    pub help_delay_secs: u32,
    /// 참이면 `version_delay_secs`·`help_delay_secs` 를 **처음 한 번만** 기다린다(두 번째 확인은 빠름 — 감지 다시 시도 시험).
    pub slow_once: bool,
    /// 본 호출 출력(줄마다).
    pub output: Vec<String>,
    /// 본 호출 전에 기다릴 초(취소·시간 초과 시험).
    pub delay_secs: u32,
    /// 본 호출 종료 코드.
    pub exit_code: i32,
    /// `--output-last-message <파일>`을 받으면 그 파일에 쓸 글(Codex).
    pub last_message: String,
}

/// `dir` 안에 실행 파일을 만들고, 기록 폴더(`dir/log`)를 만든다. 실행 파일 경로를 돌려준다.
pub fn write_fake(dir: &Path, dialect: CliDialect, fake: &FakeCli) -> std::io::Result<PathBuf> {
    let log = dir.join("log");
    std::fs::create_dir_all(&log)?;
    std::fs::write(log.join("help.txt"), &fake.help)?;
    std::fs::write(log.join("out.txt"), fake.output.iter().map(|l| format!("{l}\n")).collect::<String>())?;
    std::fs::write(log.join("version.txt"), fake.version.clone().unwrap_or_default())?;
    std::fs::write(log.join("last.txt"), &fake.last_message)?;
    let name = dialect.program();
    // 본 호출의 첫 인수: Claude 는 늘 `-p`, Codex 는 `exec`. 아니면 종료 코드 9(대화형으로 부르면 시험이 실패하게).
    let first = match dialect {
        CliDialect::Claude | CliDialect::Gemini => "-p",
        CliDialect::Codex => "exec",
    };
    #[cfg(windows)]
    {
        let l = log.display().to_string();
        let wait = |s: u32| if s == 0 { String::new() } else { format!("ping -n {} 127.0.0.1 > nul\r\n", s + 1) };
        // `slow_once`: 표시 파일이 있으면(두 번째부터) 기다리지 않는다
        let probe_wait = |kind: &str, s: u32| {
            if s == 0 || !fake.slow_once {
                wait(s)
            } else {
                format!("if exist \"{l}\\slow-{kind}.done\" goto {kind}_go\r\necho x> \"{l}\\slow-{kind}.done\"\r\n{}:{kind}_go\r\n", wait(s))
            }
        };
        let version = if fake.version.is_some() { format!("type \"{l}\\version.txt\"\r\nexit /b 0\r\n") } else { "exit /b 1\r\n".into() };
        let script = format!(
            "@echo off\r\nsetlocal\r\necho %* >> \"{l}\\calls.txt\"\r\nif \"%~1\"==\"--version\" goto version\r\nif \"%~1\"==\"--help\" goto help\r\nif \"%~1\"==\"exec\" if \"%~2\"==\"--help\" goto help\r\n\
             if not \"%~1\"==\"{first}\" exit /b 9\r\necho %* > \"{l}\\args.txt\"\r\ncd > \"{l}\\cwd.txt\"\r\nset > \"{l}\\env.txt\"\r\nfindstr \"^\" > \"{l}\\stdin.txt\"\r\n\
             if exist \".gemini\\settings.json\" copy /y \".gemini\\settings.json\" \"{l}\\gemini-settings.json\" > nul\r\n\
             :scan\r\nif \"%~1\"==\"\" goto scanned\r\nif \"%~1\"==\"--output-last-message\" copy /y \"{l}\\last.txt\" \"%~2\" > nul\r\nif \"%~1\"==\"--mcp-config\" copy /y \"%~2\" \"{l}\\mcp.json\" > nul\r\nshift\r\ngoto scan\r\n:scanned\r\n{}\
             type \"{l}\\out.txt\"\r\necho done > \"{l}\\done.txt\"\r\nexit /b {}\r\n:version\r\n{}{version}:help\r\n{}type \"{l}\\help.txt\"\r\nexit /b 0\r\n",
            wait(fake.delay_secs),
            fake.exit_code,
            probe_wait("version", fake.version_delay_secs),
            probe_wait("help", fake.help_delay_secs),
        );
        let path = dir.join(format!("{name}.cmd"));
        std::fs::write(&path, script)?;
        Ok(path)
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let l = log.display().to_string();
        let wait = |s: u32| if s == 0 { String::new() } else { format!("sleep {s}\n") };
        let probe_wait = |kind: &str, s: u32| {
            if s == 0 || !fake.slow_once {
                wait(s)
            } else {
                format!("if [ ! -f '{l}/slow-{kind}.done' ]; then touch '{l}/slow-{kind}.done'; sleep {s}; fi\n")
            }
        };
        let version = if fake.version.is_some() { format!("cat '{l}/version.txt'; exit 0") } else { "exit 1".into() };
        let script = format!(
            "#!/bin/sh\necho \"$@\" >> '{l}/calls.txt'\nif [ \"$1\" = \"--version\" ]; then\n{}{version}\nfi\n\
             if [ \"$1\" = \"--help\" ] || {{ [ \"$1\" = \"exec\" ] && [ \"$2\" = \"--help\" ]; }}; then\n{}cat '{l}/help.txt'; exit 0; fi\n\
             [ \"$1\" = \"{first}\" ] || exit 9\necho \"$@\" > '{l}/args.txt'\npwd > '{l}/cwd.txt'\nenv > '{l}/env.txt'\ncat > '{l}/stdin.txt'\n\
             if [ -f .gemini/settings.json ]; then cp .gemini/settings.json '{l}/gemini-settings.json'; fi\n\
             while [ $# -gt 0 ]; do if [ \"$1\" = \"--output-last-message\" ]; then cp '{l}/last.txt' \"$2\"; fi; if [ \"$1\" = \"--mcp-config\" ]; then cp \"$2\" '{l}/mcp.json'; fi; shift; done\n{}cat '{l}/out.txt'\necho done > '{l}/done.txt'\nexit {}\n",
            probe_wait("version", fake.version_delay_secs),
            probe_wait("help", fake.help_delay_secs),
            wait(fake.delay_secs),
            fake.exit_code,
        );
        let path = dir.join(name);
        std::fs::write(&path, script)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
        Ok(path)
    }
}

/// 기록 파일 읽기(없으면 빈 글).
pub fn read_log(dir: &Path, file: &str) -> String {
    // cmd 는 콘솔 코드 페이지(예: CP949)로 쓰므로 UTF-8 이 아닐 수 있다
    std::fs::read(dir.join("log").join(file)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// Gemini CLI `stream-json` 꼴 정상 응답 줄(init · 사용자 글 되풀이 · 글 조각 둘 · 결과).
pub fn gemini_stream_answer(model: &str, text: &str) -> Vec<String> {
    let mid = text.char_indices().nth(text.chars().count() / 2).map_or(text.len(), |(i, _)| i);
    let delta = |t: &str| serde_json::json!({"type":"message","timestamp":"t","role":"assistant","content":t,"delta":true}).to_string();
    vec![
        serde_json::json!({"type":"init","timestamp":"t","session_id":"s","model":model}).to_string(),
        serde_json::json!({"type":"message","timestamp":"t","role":"user","content":"(prompt)"}).to_string(),
        delta(&text[..mid]),
        delta(&text[mid..]),
        serde_json::json!({"type":"result","timestamp":"t","status":"success",
            "stats":{"total_tokens":17,"input_tokens":12,"output_tokens":5,"cached":0,"input":12,"duration_ms":10,"tool_calls":0,"models":{model:{}}}}).to_string(),
    ]
}

/// `stream-json` 꼴 정상 응답 줄(글 조각 둘 + 결과).
pub fn stream_answer(model: &str, text: &str) -> Vec<String> {
    let mid = text.char_indices().nth(text.chars().count() / 2).map_or(text.len(), |(i, _)| i);
    let delta = |t: &str| serde_json::json!({"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":t}}}).to_string();
    vec![
        serde_json::json!({"type":"system","subtype":"init","model":model,"tools":[]}).to_string(),
        delta(&text[..mid]),
        delta(&text[mid..]),
        serde_json::json!({"type":"result","subtype":"success","is_error":false,"result":text,"stop_reason":"end_turn",
            "usage":{"input_tokens":12,"output_tokens":5}}).to_string(),
    ]
}
