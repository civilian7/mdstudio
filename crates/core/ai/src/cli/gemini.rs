//! Google Gemini CLI(`gemini`, npm `@google/gemini-cli`) 호출 규칙. 공통 틀(감지·자식 프로세스·출력 상한·취소)은 [`super`].
//!
//! **이 PC 에서 확인한 것(gemini-cli 0.68.0, 2026-11-13 — `--help`·`mcp --help`·실행 결과와 설치된 번들 소스)**:
//! - 비대화식: `-p/--prompt <글>`을 주면 머리 없는(headless) 모드다. 표준 입력이 있으면 `<표준 입력>\n\n<-p 글>`로 합친다
//!   (`-p ""`면 표준 입력 그대로). 프롬프트는 늘 표준 입력으로 보내고 명령줄에는 넣지 않는다(다른 CLI 와 같다).
//! - 출력: `-o/--output-format text|json|stream-json`. stream-json 은 줄마다 `init`(`model`) · `message`(`role` user/assistant,
//!   assistant 는 `delta: true` 조각) · `tool_use` · `tool_result` · `error`(`severity`) · `result`(`status` success/error,
//!   `error`, `stats.input_tokens`·`output_tokens`·`cached`·`models`). 도구 호출 앞뒤의 글이 이어 붙어 오므로 도구 호출 뒤에는
//!   단락을 나눈다. 로그인·키가 없으면 `result` 없이 표준 오류에 글을 쓰고 **종료 코드 41**(FatalAuthenticationError).
//! - 작업 폴더 신뢰: 머리 없는 모드는 신뢰하지 않은 폴더에서 멈춘다 → `--skip-trust`(도움말에 있을 때) + 환경 변수
//!   `GEMINI_CLI_TRUST_WORKSPACE=true`. 신뢰하지 않은 폴더에서는 stdio MCP 서버도 꺼진다(`gemini mcp list`로 확인).
//! - MCP: 명령줄로 서버를 붙이는 옵션이 없다(`gemini mcp add`는 설정 파일을 고친다). 대신 **작업 공간 설정**
//!   `<작업 폴더>/.gemini/settings.json`의 `mcpServers`를 읽는다 — 이 호출의 빈 임시 작업 폴더에만 쓰므로 사용자의
//!   `~/.gemini/settings.json`은 그대로다(`gemini mcp list`로 서버가 뜨는 것을 확인).
//! - MCP 서버 환경 변수: Gemini 는 stdio MCP 서버에 넘기는 환경에서 이름에 TOKEN·KEY·SECRET·AUTH … 가 든 변수를 지운다
//!   (그래서 `SQLSTUDIO_AGENT_TOKEN`은 다리에 닿지 않는다 — 실행으로 확인). `GEMINI_CLI_`로 시작하는 이름은 지우지 않으므로
//!   토큰을 [`GEMINI_TOKEN_ENV`]로 CLI 에 넘기고, 서버 설정 `env`에서 `$GEMINI_CLI_…`를 다리의 [`super::AGENT_TOKEN_ENV`]로
//!   펼친다(실행으로 확인). 설정 파일에는 토큰 값이 없다.
//! - 도구 승인: 머리 없는 모드의 정책 기본값은 '묻기 → 거절'이다(번들 소스 `nonInteractive ? DENY`). 서버 설정 `trust: true`면
//!   그 서버 도구만 묻지 않는다(`gemini mcp add --trust` 설명: "bypass all tool call confirmation prompts"). 앱의 에이전트
//!   서버는 세션 토큰 범위로 앱이 고른 도구만 내놓고(쓰기는 앱이 확인한다), 이 서버를 믿지 않으면 읽기 도구도 막히므로
//!   **Gemini 에서는 늘 `trust: true`** 다. `--approval-mode yolo`(CLI 자기 도구까지 모두 허용)는 쓰지 않는다.
//! - 모델: `-m/--model`. effort 옵션은 없다. 시스템 글 파일 옵션도 없어 시스템 글은 표준 입력 앞 `<system>`에 넣는다.
//!
//! **공식 문서 대조(2026-11-20)**: <https://geminicli.com/docs/cli/headless/> — `-p/--prompt` 머리 없는 모드, `--output-format
//! json|stream-json`, stream-json 사건 `init`·`message`·`tool_use`·`tool_result`·`error`·`result` 는 위와 같다. 문서의 종료 코드는
//! 0·1(일반·API)·42(입력 오류)·53(턴 한도)이고 41 은 적혀 있지 않다(위 41 은 실행으로 본 값 — 0 이 아니면 어느 코드든 종료 오류로
//! 다룬다). <https://geminicli.com/docs/tools/mcp-server/> — `mcpServers.<이름>` `command·args·env·cwd·timeout·trust`, `trust` 는 확인을
//! 모두 건너뛴다. <https://geminicli.com/docs/cli/trusted-folders/> — 신뢰하지 않은 폴더에서는 MCP 서버가 연결되지 않는다,
//! `--skip-trust`·`GEMINI_CLI_TRUST_WORKSPACE=true` 는 그 세션만 신뢰. 같은 문서들 머리: 무료·Google One 사용자는 2026-06-18 부터
//! Gemini CLI 대신 Antigravity CLI 를 쓴다고 알린다 — 이 모듈은 `gemini` 실행 파일만 안다(Antigravity CLI 는 확인하지 않았다).
//!
//! **확인하지 못한 것**: 실제 답·도구 호출 출력(이 PC 는 로그인·키가 없어 모델 호출 전에 끝난다), 프롬프트 안 `@경로`가
//! 파일 읽기로 해석될 때의 동작(머리 없는 모드도 `@` 명령을 처리한다), macOS·Linux.

use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

use super::{AGENT_TOKEN_ENV, AgentMcp, AgentProfile, CliDialect, CliPlan, OutputMode, bridge_args, has_flag};

/// 에이전트 세션 토큰을 Gemini CLI 에 넘기는 환경 변수(`GEMINI_CLI_` 앞붙이는 Gemini 의 MCP 환경 거르기를 지난다).
pub const GEMINI_TOKEN_ENV: &str = "GEMINI_CLI_LUMI_AGENT_TOKEN";
/// 머리 없는 모드에서 작업 폴더를 믿게 하는 환경 변수(`--skip-trust`가 하는 일과 같다).
pub const TRUST_ENV: &str = "GEMINI_CLI_TRUST_WORKSPACE";

/// 도움말 → 호출 계획. 늘 `-p ""`(머리 없는 모드, 프롬프트는 표준 입력). 출력 형식·`--skip-trust`·`--model`은 도움말에
/// 있을 때만. 도움말을 못 읽었으면 `-p ""` 글 출력.
pub(super) fn plan(help: &str) -> CliPlan {
    let mut fixed = vec!["-p".to_string(), String::new()];
    let format = has_flag(help, "--output-format") || has_flag(help, "-o");
    let output = if format && help.contains("stream-json") {
        fixed.extend(["--output-format".into(), "stream-json".into()]);
        OutputMode::GeminiStreamJson
    } else {
        OutputMode::Text
    };
    if has_flag(help, "--skip-trust") {
        fixed.push("--skip-trust".into());
    }
    CliPlan {
        dialect: CliDialect::Gemini,
        output,
        fixed,
        system_file: false,
        last_message_file: false,
        model: has_flag(help, "--model"),
        efforts: Vec::new(),
        // MCP 는 작업 공간 설정 파일로 붙인다(옵션이 아니다). MCP 를 아는 판인지 도움말의 MCP 관련 줄로 본다.
        mcp: has_flag(help, "--allowed-mcp-server-names") || help.contains("gemini mcp"),
        // 승인은 작업 공간 설정의 `trust: true`로 한다
        allowed_tools: false,
        // 자기 도구를 끄는 명령줄 옵션은 확인하지 못했다(잠근 모드 없음, docs/93 M10)
        tools_flag: false,
        disallowed_tools: false,
        strict_mcp_config: false,
        help_read: super::help_read(help),
    }
}

/// 작업 공간 설정(`.gemini/settings.json`) 내용: 앱의 MCP 서버(stdio 다리) 하나. 토큰 값은 없다 — 다리의 토큰 변수는
/// CLI 에 넘긴 [`GEMINI_TOKEN_ENV`]에서 펼친다. `trust: true`는 이 서버 도구만 묻지 않게 한다(모듈 머리 '도구 승인').
pub fn workspace_settings(agent: &AgentMcp, profile: &AgentProfile) -> String {
    let mut servers = serde_json::Map::new();
    servers.insert(
        profile.server_name.clone(),
        serde_json::json!({
            "command": agent.bridge.display().to_string(),
            "args": bridge_args(agent),
            "env": { AGENT_TOKEN_ENV: format!("${GEMINI_TOKEN_ENV}") },
            "trust": true,
        }),
    );
    serde_json::to_string_pretty(&serde_json::json!({ "mcpServers": servers })).unwrap_or_default()
}

/// `work/.gemini/settings.json`을 쓴다(작업 폴더는 이 호출의 빈 임시 폴더).
pub fn write_workspace_settings(work: &Path, agent: &AgentMcp, profile: &AgentProfile) -> std::io::Result<()> {
    let dir = work.join(".gemini");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("settings.json"), workspace_settings(agent, profile))
}

/// 자식 환경: 작업 폴더 신뢰, 에이전트면 토큰([`GEMINI_TOKEN_ENV`]). 에이전트가 아니면 부모 환경에서 물려받은 같은 이름은 지운다.
pub(super) fn apply_env(cmd: &mut Command, agent: Option<&AgentMcp>) {
    cmd.env(TRUST_ENV, "true");
    match agent {
        Some(a) => {
            cmd.env(GEMINI_TOKEN_ENV, a.token.expose());
        }
        None => {
            cmd.env_remove(GEMINI_TOKEN_ENV);
        }
    }
}

/// 시험·진단용: 계획의 인수(프롬프트 없음). [`CliPlan::args`]와 같다.
pub fn args(plan: &CliPlan, model: Option<&str>) -> Vec<OsString> {
    plan.args(model, None, None, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// gemini-cli 0.68.0 `gemini --help`에서 옮긴 줄(옵션 판정용 일부).
    pub(crate) const GEMINI_HELP: &str = "Usage: gemini [options] [command]\n\
Gemini CLI - Defaults to interactive mode. Use -p/--prompt for non-interactive (headless) mode.\n\
Commands:\n\
  gemini mcp                   Manage MCP servers\n\
Options:\n\
  -m, --model                     Model  [string]\n\
  -p, --prompt                    Run in non-interactive (headless) mode with the given prompt. Appended to input on stdin (if any).  [string]\n\
      --skip-trust                Trust the current workspace for this session.  [boolean] [default: false]\n\
  -y, --yolo                      Automatically accept all actions  [boolean] [default: false]\n\
      --approval-mode             Set the approval mode: default (prompt for approval), auto_edit (auto-approve edit tools), yolo (auto-approve all tools), plan (read-only mode)  [string] [choices: \"default\", \"auto_edit\", \"yolo\", \"plan\"]\n\
      --allowed-mcp-server-names  Allowed MCP server names  [array]\n\
  -o, --output-format             The format of the CLI output.  [string] [choices: \"text\", \"json\", \"stream-json\"]\n";

    fn strs(a: &[OsString]) -> Vec<String> {
        a.iter().map(|x| x.to_string_lossy().into_owned()).collect()
    }

    fn agent() -> AgentMcp {
        AgentMcp {
            bridge: PathBuf::from(r#"C:\Program Files\M"D\lumi-mcp-bridge.exe"#),
            url: "http://127.0.0.1:7701/mcp".into(),
            token: crate::config::ApiKey::new("tok-SECRET-456"),
            allow_rows: false,
        }
    }

    #[test]
    fn headless_with_stdin_prompt_and_no_isolation_flags() {
        let plan = super::super::plan_from_help(CliDialect::Gemini, GEMINI_HELP);
        assert_eq!(plan.output, OutputMode::GeminiStreamJson);
        assert!(plan.mcp && plan.model && !plan.system_file && plan.efforts.is_empty());
        let a = strs(&plan.args(Some("gemini-2.5-flash"), Some("high"), Some(Path::new("sys.txt")), Some(Path::new("last.txt"))));
        assert_eq!(&a[..2], ["-p", ""], "늘 -p \"\"(프롬프트는 표준 입력): {a:?}");
        assert!(a.windows(2).any(|w| w == ["--output-format", "stream-json"]) && a.contains(&"--skip-trust".to_string()));
        assert!(a.windows(2).any(|w| w == ["--model", "gemini-2.5-flash"]));
        // 확인되지 않은 옵션·CLI 전체를 푸는 옵션은 넣지 않는다
        for f in ["--effort", "--system-prompt-file", "--output-last-message", "--yolo", "-y", "--approval-mode", "--sandbox", "-", "--allowed-mcp-server-names"] {
            assert!(!a.contains(&f.to_string()), "{f}: {a:?}");
        }
        // 이상한 모델 이름은 넘기지 않는다
        assert!(!strs(&args(&plan, Some("--yolo"))).iter().any(|x| x == "--model" || x == "--yolo"));
        // 도움말이 없어도 -p "" 로 부른다(글 출력, MCP 없음)
        let bare = super::super::plan_from_help(CliDialect::Gemini, "");
        assert_eq!((strs(&args(&bare, Some("m"))), bare.output, bare.mcp), (vec!["-p".to_string(), String::new()], OutputMode::Text, false));
        assert!(bare.add_mcp(&mut Vec::new(), &agent(), Path::new("x")).is_err());
    }

    /// 작업 공간 설정: 앱 서버 하나, 다리 인수, `trust`, 토큰은 값이 아니라 `$GEMINI_CLI_…` 펼침. MCP 는 인수를 더하지 않는다.
    #[test]
    fn workspace_settings_carry_no_token_and_trust_only_our_server() {
        let a = agent();
        let prof = AgentProfile { server_name: "mdstudio".into(), tools_note: None, approve_tools: false };
        let text = workspace_settings(&a, &prof);
        assert!(!text.contains("SECRET"), "{text}");
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let s = &v["mcpServers"]["mdstudio"];
        assert_eq!(s["command"], r#"C:\Program Files\M"D\lumi-mcp-bridge.exe"#);
        assert_eq!(s["trust"], true);
        assert_eq!(s["env"][AGENT_TOKEN_ENV], format!("${GEMINI_TOKEN_ENV}"));
        let args: Vec<&str> = s["args"].as_array().unwrap().iter().filter_map(|x| x.as_str()).collect();
        assert_eq!(args, ["--url", "http://127.0.0.1:7701/mcp", "--token-env", AGENT_TOKEN_ENV, "--no-keyring", "--verify-server"]);
        assert_eq!(v["mcpServers"].as_object().unwrap().len(), 1);
        assert!(GEMINI_TOKEN_ENV.starts_with("GEMINI_CLI_"), "Gemini 의 MCP 환경 거르기를 지나는 이름");
        // add_mcp 는 인수를 바꾸지 않는다
        let plan = super::super::plan_from_help(CliDialect::Gemini, GEMINI_HELP);
        let mut args = plan.args(None, None, None, None);
        let before = args.clone();
        plan.add_mcp_with(&mut args, &a, Path::new("unused"), &prof).unwrap();
        assert_eq!(args, before);
        // 파일로 쓰기
        let dir = tempfile::tempdir().unwrap();
        write_workspace_settings(dir.path(), &a, &prof).unwrap();
        assert_eq!(std::fs::read_to_string(dir.path().join(".gemini").join("settings.json")).unwrap(), text);
    }
}
