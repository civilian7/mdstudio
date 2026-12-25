//! CLI 제공자 시험: 가짜 CLI(`lumi_ai::cli::fake`)로 감지·호출 규칙을 본다. 실제 `claude`·`codex`와 클라우드는 부르지 않는다.
//! 사용자 결정(2026-10-28 '안전호출 필요 없음'): 도구 끄기·격리 옵션은 넣지 않는다. Claude 는 늘 `-p`, Codex 는 `exec`.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use lumi_ai::cli::fake::{FakeCli, read_log, stream_answer, write_fake};
use lumi_ai::cli::{AgentMcp, Broken, CliDialect, CliOptions, CliProvider, CliStatus, detect};
use lumi_ai::{AiError, CancellationToken, Message, Request, SqlChecker, StreamEvent, converse_checked, stream};

/// Claude Code 2.1.312 `claude --help`의 옵션 줄(일부).
const HELP: &str = "Usage: claude [options] [command] [prompt]\n\
  --bare  ... Explicitly provide context via: --system-prompt[-file],\n\
  --effort <level>                      Effort level (low, medium, high, xhigh, max)\n\
  --include-partial-messages            Include partial message chunks\n\
  --model <model>                       Model for the current session.\n\
  --output-format <format>              \"text\" (default), \"json\", or \"stream-json\"\n\
  -p, --print                           Print response and exit\n\
  --tools <tools...>                    Use \"\" to disable all tools\n\
  --verbose                             Override verbose mode setting\n";

/// codex-cli 0.165.0 `codex exec --help`의 옵션 줄(일부).
const CODEX_HELP: &str = "Usage: codex exec [OPTIONS] [PROMPT]\n\
          If not provided as an argument (or if `-` is used), instructions are read from stdin.\n\
  -m, --model <MODEL>\n\
  -p, --profile <CONFIG_PROFILE_V2>\n\
  -s, --sandbox <SANDBOX_MODE>  [possible values: read-only, workspace-write, danger-full-access]\n\
      --skip-git-repo-check\n\
      --color <COLOR>  [possible values: always, never, auto]\n\
  -o, --output-last-message <FILE>\n";

const MARK: &str = "QUESTION-MARKER-7f3a";

fn fake(dir: &Path, f: FakeCli) -> PathBuf {
    write_fake(dir, CliDialect::Claude, &f).unwrap();
    dir.to_path_buf()
}

fn ready_provider(dialect: CliDialect, dir: &Path, model: &str, timeout: Duration) -> CliProvider {
    let d = detect(dialect, &[dir.to_path_buf()], Duration::from_secs(10));
    let CliStatus::Ready { path, plan, .. } = d.status else { panic!("{:?}", d.status) };
    CliProvider::new(CliOptions { program: path, plan, model: model.into(), effort: Some("low".into()), timeout, scrub: None, agent: None })
}

const AGENT_TOKEN: &str = "a9e1c0ffee5eed5a9e1c0ffee5eed5a9e1c0ffee5eed5a9e1c0ffee5eed5a9e1";

fn agent_provider(dialect: CliDialect, dir: &Path) -> CliProvider {
    let d = detect(dialect, &[dir.to_path_buf()], Duration::from_secs(10));
    let CliStatus::Ready { path, plan, .. } = d.status else { panic!("{:?}", d.status) };
    assert!(plan.mcp, "도움말에 MCP 옵션");
    let agent = AgentMcp {
        bridge: PathBuf::from(r"C:\Program Files\SQLStudio\lumi-mcp-bridge.exe"),
        url: "http://127.0.0.1:51234/mcp".into(),
        token: lumi_ai::ApiKey::new(AGENT_TOKEN),
        allow_rows: true,
    };
    assert!(!format!("{agent:?}").contains(AGENT_TOKEN), "Debug 는 토큰을 가린다");
    CliProvider::new(CliOptions {
        program: path,
        plan,
        model: String::new(),
        effort: None,
        timeout: Duration::from_secs(60),
        scrub: None,
        agent: Some(agent),
    })
}

/// docs/93 M10: 잠근 에이전트 모드(`with_agent_lockdown`, MDStudio) — 실제 호출 인수에 `--strict-mcp-config`·`--tools ""` 가
/// MCP 설정 뒤에 붙는다(토큰은 여전히 인수에 없다). 잠그지 않은 호출(SQLStudio 기본)은 위 시험대로 붙지 않는다.
#[tokio::test(flavor = "multi_thread")]
async fn locked_agent_mode_turns_off_claude_own_tools() {
    let dir = tempfile::tempdir().unwrap();
    let help = format!("{HELP}  --mcp-config <configs...>             Load MCP servers from JSON files or strings\n  --strict-mcp-config  Only use MCP servers from --mcp-config\n");
    fake(dir.path(), FakeCli { version: Some("2.1.325".into()), help, output: stream_answer("claude-sonnet-5-5", "ok"), ..Default::default() });
    let p = agent_provider(CliDialect::Claude, dir.path()).with_agent_lockdown(true);
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let r = stream(&p, &req(MARK), &CancellationToken::new(), &tx).await.unwrap();
    assert_eq!(r.message.text(), "ok");
    let args = read_log(dir.path(), "args.txt");
    let at = |f: &str| args.find(f).unwrap_or_else(|| panic!("{f}: {args}"));
    assert!(at("--mcp-config") < at("--strict-mcp-config") && at("--strict-mcp-config") < at("--tools"), "{args}");
    assert!(args.contains("--tools \"\""), "내장 도구를 모두 끈다: {args}");
    assert!(!args.contains(AGENT_TOKEN), "{args}");
}

/// 에이전트 모드(docs/42 A2): MCP 설정은 임시 폴더의 파일(Claude `--mcp-config`)·`-c` 덮어쓰기(Codex)로 이 호출에만 붙고,
/// 세션 토큰은 **환경 변수로만** 간다(명령줄·설정 파일·표준 입력에 없음). 다리는 `--no-keyring`. 임시 폴더는 끝나면 지운다.
/// CLI 를 가두는 옵션(`--strict-mcp-config`·도구 끄기·권한 모드)은 넣지 않는다.
#[tokio::test(flavor = "multi_thread")]
async fn agent_mode_injects_mcp_config_without_token_in_args() {
    let dir = tempfile::tempdir().unwrap();
    let help = format!("{HELP}  --mcp-config <configs...>             Load MCP servers from JSON files or strings\n  --strict-mcp-config  Only use MCP servers from --mcp-config\n");
    fake(dir.path(), FakeCli { version: Some("2.1.312".into()), help, output: stream_answer("claude-sonnet-5-5", "ok"), ..Default::default() });
    let p = agent_provider(CliDialect::Claude, dir.path());
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let r = stream(&p, &req(MARK), &CancellationToken::new(), &tx).await.unwrap();
    assert_eq!(r.message.text(), "ok");

    let args = read_log(dir.path(), "args.txt");
    let calls = read_log(dir.path(), "calls.txt");
    assert!(args.contains("--mcp-config") && args.contains("mcp.json"), "{args}");
    for f in ["--strict-mcp-config", "--tools", "--permission-mode", "--allowedTools"] {
        assert!(!args.contains(f), "CLI 를 가두지 않는다(D0·D4): {f}: {args}");
    }
    assert!(!args.contains(AGENT_TOKEN) && !calls.contains(AGENT_TOKEN), "인수에 토큰 없음: {args}");
    let config = read_log(dir.path(), "mcp.json");
    let v: serde_json::Value = serde_json::from_str(&config).unwrap();
    let server = &v["mcpServers"]["sqlstudio"];
    assert_eq!(server["type"], "stdio");
    assert!(server["command"].as_str().unwrap().ends_with("lumi-mcp-bridge.exe"));
    let bargs: Vec<&str> = server["args"].as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
    assert_eq!(bargs, ["--url", "http://127.0.0.1:51234/mcp", "--token-env", "SQLSTUDIO_AGENT_TOKEN", "--no-keyring", "--verify-server"]);
    assert!(!config.contains(AGENT_TOKEN), "설정 파일에 토큰 없음");
    let stdin = read_log(dir.path(), "stdin.txt");
    assert!(!stdin.contains(AGENT_TOKEN));
    // 토큰은 자식 환경 변수로(앱 변수 SQLSTUDIO_* 를 걸러도 이것만은 넣는다)
    let env = read_log(dir.path(), "env.txt");
    assert!(env.contains(&format!("SQLSTUDIO_AGENT_TOKEN={AGENT_TOKEN}")), "환경 변수로 전달");
    let cwd = read_log(dir.path(), "cwd.txt").trim().to_string();
    assert!(!Path::new(&cwd).exists(), "임시 폴더(설정 파일 포함)는 끝나면 지운다: {cwd}");
    let parent = Path::new(&cwd).parent().unwrap().to_path_buf();
    assert!(!parent.join("mcp.json").exists());

    // MCP 옵션을 알리지 않는 판이면 분명한 오류(에이전트 모드 불가)
    let old = tempfile::tempdir().unwrap();
    fake(old.path(), FakeCli { version: Some("1.0.0".into()), help: HELP.into(), output: stream_answer("m", "x"), ..Default::default() });
    let d = detect(CliDialect::Claude, &[old.path().to_path_buf()], Duration::from_secs(10));
    let CliStatus::Ready { path, plan, .. } = d.status else { panic!() };
    assert!(!plan.mcp);
    let p = CliProvider::new(CliOptions {
        program: path,
        plan,
        model: String::new(),
        effort: None,
        timeout: Duration::from_secs(30),
        scrub: None,
        agent: Some(AgentMcp { bridge: "b".into(), url: "u".into(), token: lumi_ai::ApiKey::new(AGENT_TOKEN), allow_rows: true }),
    });
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let e = stream(&p, &req(MARK), &CancellationToken::new(), &tx).await.unwrap_err();
    assert!(matches!(&e, AiError::Config(m) if m.contains("MCP") && !m.contains(AGENT_TOKEN)), "{e:?}");
    assert!(read_log(old.path(), "args.txt").is_empty(), "부르지 않았다");
}

/// Codex 에이전트 모드: `exec -c mcp_servers.sqlstudio.*=…` (이 호출에만, 설정 파일 불변), 토큰은 환경 변수.
#[tokio::test(flavor = "multi_thread")]
async fn codex_agent_mode_uses_config_overrides() {
    let dir = tempfile::tempdir().unwrap();
    let help = format!("{CODEX_HELP}  -c, --config <key=value>\n");
    write_fake(
        dir.path(),
        CliDialect::Codex,
        &FakeCli { version: Some("codex-cli 0.165.0".into()), help, last_message: "ok".into(), ..Default::default() },
    )
    .unwrap();
    let p = agent_provider(CliDialect::Codex, dir.path());
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let r = stream(&p, &req(MARK), &CancellationToken::new(), &tx).await.unwrap();
    assert_eq!(r.message.text().trim(), "ok");
    let args = read_log(dir.path(), "args.txt");
    assert!(args.trim_start().starts_with("exec -c "), "{args}");
    assert!(args.contains("mcp_servers.sqlstudio.command=") && args.contains("mcp_servers.sqlstudio.env_vars="), "{args}");
    assert!(args.contains("SQLSTUDIO_AGENT_TOKEN") && args.contains("--no-keyring"), "{args}");
    assert!(!args.contains(AGENT_TOKEN), "인수에 토큰 없음: {args}");
    assert!(!args.split_whitespace().any(|w| w == "--sandbox" || w == "-s" || w.starts_with("--dangerously")));
    assert!(args.trim_end().ends_with(" -"), "프롬프트는 표준 입력: {args}");
    let env = read_log(dir.path(), "env.txt");
    assert!(env.contains(&format!("SQLSTUDIO_AGENT_TOKEN={AGENT_TOKEN}")));
}

/// gemini-cli 0.68.0 `gemini --help`의 옵션 줄(일부).
const GEMINI_HELP: &str = "Usage: gemini [options] [command]\n\
Commands:\n\
  gemini mcp                   Manage MCP servers\n\
Options:\n\
  -m, --model                     Model  [string]\n\
  -p, --prompt                    Run in non-interactive (headless) mode with the given prompt.  [string]\n\
      --skip-trust                Trust the current workspace for this session.  [boolean] [default: false]\n\
  -y, --yolo                      Automatically accept all actions  [boolean]\n\
      --allowed-mcp-server-names  Allowed MCP server names  [array]\n\
  -o, --output-format             The format of the CLI output.  [string] [choices: \"text\", \"json\", \"stream-json\"]\n";

/// Gemini CLI: 감지(`--version`·`--help`) → `-p "" --output-format stream-json --skip-trust`, 프롬프트·시스템 글은 표준 입력,
/// 답은 stream-json 조각. 작업 폴더 신뢰 변수, Google 인증 변수는 넘기고 앱 변수는 거른다.
#[tokio::test(flavor = "multi_thread")]
async fn gemini_headless_call() {
    let dir = tempfile::tempdir().unwrap();
    write_fake(
        dir.path(),
        CliDialect::Gemini,
        &FakeCli { version: Some("0.68.0".into()), help: GEMINI_HELP.into(), output: lumi_ai::cli::fake::gemini_stream_answer("gemini-2.5-pro", "안녕하세요 OK"), ..Default::default() },
    )
    .unwrap();
    let d = detect(CliDialect::Gemini, &[dir.path().to_path_buf()], Duration::from_secs(10));
    assert_eq!(d.version(), Some("0.68.0"));
    let p = ready_provider(CliDialect::Gemini, dir.path(), "gemini-2.5-pro", Duration::from_secs(60));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let r = stream(&p, &req(MARK), &CancellationToken::new(), &tx).await.unwrap();
    assert_eq!(r.message.text(), "안녕하세요 OK");
    assert_eq!(r.model.as_deref(), Some("gemini-2.5-pro"));
    assert_eq!((r.usage.input_tokens, r.usage.output_tokens), (12, 5));
    drop(tx);
    let mut deltas = 0;
    while let Some(ev) = rx.recv().await {
        deltas += matches!(ev, StreamEvent::TextDelta(_)) as usize;
    }
    assert!(deltas >= 2, "조각으로 온다: {deltas}");
    let args = read_log(dir.path(), "args.txt");
    assert!(args.trim_start().starts_with("-p \"\" "), "{args}");
    assert!(args.contains("--output-format stream-json") && args.contains("--skip-trust") && args.contains("--model gemini-2.5-pro"), "{args}");
    for f in ["--yolo", "-y", "--approval-mode", "--allowed-mcp-server-names", "--effort"] {
        assert!(!args.split_whitespace().any(|w| w == f), "{f}: {args}");
    }
    assert!(!args.contains(MARK), "프롬프트는 명령줄에 없다");
    let stdin = read_log(dir.path(), "stdin.txt");
    assert!(stdin.contains(MARK) && stdin.contains("<system>") && stdin.contains("SYSTEM-PROMPT"), "{stdin}");
    let env = read_log(dir.path(), "env.txt");
    assert!(env.contains("GEMINI_CLI_TRUST_WORKSPACE=true"), "작업 폴더 신뢰");
    assert!(!env.contains("GEMINI_CLI_LUMI_AGENT_TOKEN="), "에이전트가 아니면 토큰 변수 없음");
    assert!(read_log(dir.path(), "gemini-settings.json").is_empty(), "에이전트가 아니면 작업 공간 설정을 만들지 않는다");
}

/// Gemini 에이전트 모드: 작업 폴더의 `.gemini/settings.json`(이 호출에만)에 앱 MCP 서버 하나(`trust`), 토큰은 환경 변수
/// `GEMINI_CLI_LUMI_AGENT_TOKEN`으로만 가고 설정에는 `$` 펼침만 있다. 인수·표준 입력에 토큰 없음, 임시 폴더는 지운다.
#[tokio::test(flavor = "multi_thread")]
async fn gemini_agent_mode_uses_workspace_settings() {
    let dir = tempfile::tempdir().unwrap();
    write_fake(
        dir.path(),
        CliDialect::Gemini,
        &FakeCli { version: Some("0.68.0".into()), help: GEMINI_HELP.into(), output: lumi_ai::cli::fake::gemini_stream_answer("m", "ok"), ..Default::default() },
    )
    .unwrap();
    let p = agent_provider(CliDialect::Gemini, dir.path());
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let r = stream(&p, &req(MARK), &CancellationToken::new(), &tx).await.unwrap();
    assert_eq!(r.message.text(), "ok");
    let args = read_log(dir.path(), "args.txt");
    let calls = read_log(dir.path(), "calls.txt");
    assert!(!args.contains(AGENT_TOKEN) && !calls.contains(AGENT_TOKEN), "{args}");
    assert!(!args.contains("--mcp-config") && !args.contains("mcp_servers"), "{args}");
    let settings = read_log(dir.path(), "gemini-settings.json");
    assert!(!settings.contains(AGENT_TOKEN), "설정 파일에 토큰 없음");
    let v: serde_json::Value = serde_json::from_str(&settings).unwrap_or_else(|e| panic!("{e}: {settings}"));
    let server = &v["mcpServers"]["sqlstudio"];
    assert_eq!(server["trust"], true);
    assert_eq!(server["env"]["SQLSTUDIO_AGENT_TOKEN"], "$GEMINI_CLI_LUMI_AGENT_TOKEN");
    assert!(server["command"].as_str().unwrap().ends_with("lumi-mcp-bridge.exe"));
    let env = read_log(dir.path(), "env.txt");
    assert!(env.contains(&format!("GEMINI_CLI_LUMI_AGENT_TOKEN={AGENT_TOKEN}")), "토큰은 환경 변수로");
    assert!(!read_log(dir.path(), "stdin.txt").contains(AGENT_TOKEN));
    let cwd = read_log(dir.path(), "cwd.txt").trim().to_string();
    assert!(!Path::new(&cwd).exists(), "임시 폴더(작업 공간 설정 포함)는 끝나면 지운다: {cwd}");
}

/// Gemini 로그인·키 없음(종료 41, result 없음) → 인증 오류(종류 `authentication_error`).
#[tokio::test(flavor = "multi_thread")]
async fn gemini_without_key_is_an_auth_error() {
    let dir = tempfile::tempdir().unwrap();
    write_fake(dir.path(), CliDialect::Gemini, &FakeCli { version: Some("0.68.0".into()), help: GEMINI_HELP.into(), exit_code: 41, ..Default::default() }).unwrap();
    let p = ready_provider(CliDialect::Gemini, dir.path(), "", Duration::from_secs(60));
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let e = stream(&p, &req(MARK), &CancellationToken::new(), &tx).await.unwrap_err();
    assert!(matches!(&e, AiError::Stream { kind, .. } if kind == "authentication_error"), "{e:?}");
}

fn req(text: &str) -> Request {
    Request { system: "SYSTEM-PROMPT schema t(a)".into(), messages: vec![Message::user(text)], ..Default::default() }
}

#[test]
fn detection_states() {
    let empty = tempfile::tempdir().unwrap();
    let d = detect(CliDialect::Claude, &[empty.path().to_path_buf()], Duration::from_secs(5));
    assert_eq!(d.status, CliStatus::Missing);

    let ok = tempfile::tempdir().unwrap();
    fake(ok.path(), FakeCli { version: Some("2.1.312 (Claude Code)".into()), help: HELP.into(), ..Default::default() });
    let d = detect(CliDialect::Claude, &[empty.path().to_path_buf(), ok.path().to_path_buf()], Duration::from_secs(10));
    assert!(d.ready().is_some(), "{:?}", d.status);
    assert_eq!(d.version(), Some("2.1.312"));

    // 옵션이 적은(옛) 도움말도 막지 않는다
    let old = tempfile::tempdir().unwrap();
    fake(old.path(), FakeCli { version: Some("1.0.0".into()), help: "  -p, --print\n".into(), ..Default::default() });
    assert!(detect(CliDialect::Claude, &[old.path().to_path_buf()], Duration::from_secs(10)).ready().is_some());

    // --version 이 실패 → 찾았으나 실행 안 됨
    let bad = tempfile::tempdir().unwrap();
    fake(bad.path(), FakeCli { version: None, help: HELP.into(), ..Default::default() });
    let d = detect(CliDialect::Claude, &[bad.path().to_path_buf()], Duration::from_secs(10));
    assert!(matches!(d.status, CliStatus::Broken { reason: Broken::Exit(_), .. }), "{:?}", d.status);

    // 시간 초과(3초 제한 흉내로 0.5초)
    let slow = tempfile::tempdir().unwrap();
    fake(slow.path(), FakeCli { version: Some("1.0".into()), version_delay_secs: 5, help: HELP.into(), ..Default::default() });
    let started = Instant::now();
    let d = detect(CliDialect::Claude, &[slow.path().to_path_buf()], Duration::from_millis(500));
    assert!(matches!(d.status, CliStatus::Broken { reason: Broken::Timeout, .. }), "{:?}", d.status);
    assert!(d.unchecked(), "시간 초과는 '실행 안 됨'이 아니라 '확인하지 못함'");
    // 첫 제한 0.5초 + 다시 확인 1.5초(3배)
    assert!(started.elapsed() < Duration::from_secs(4), "{:?}", started.elapsed());

    // Codex: 감지는 `--version`·`exec --help`, -p(= --profile) 없음
    let cx = tempfile::tempdir().unwrap();
    write_fake(cx.path(), CliDialect::Codex, &FakeCli { version: Some("codex-cli 0.165.0".into()), help: CODEX_HELP.into(), ..Default::default() }).unwrap();
    let d = detect(CliDialect::Codex, &[cx.path().to_path_buf()], Duration::from_secs(10));
    assert!(d.ready().is_some(), "{:?}", d.status);
    assert_eq!(d.version(), Some("0.165.0"));
    let calls = read_log(cx.path(), "calls.txt");
    assert!(calls.lines().any(|l| l.trim() == "exec --help"), "{calls}");
    assert!(!calls.split_whitespace().any(|a| a == "-p" || a == "--profile"), "{calls}");

    // 미설치(검색 경로에 codex 없음) → 없음
    let d = detect(CliDialect::Codex, &[ok.path().to_path_buf()], Duration::from_secs(5));
    assert_eq!(d.status, CliStatus::Missing);
}

/// 느린 CLI(백신 검사·콜드 스타트 흉내): 첫 확인이 시간 제한을 넘기면 결과를 굳히지 않고 더 긴 제한으로 한 번 다시 확인한다.
/// 두 번째에 받으면 판 번호·MCP 옵션이 그대로 잡히고, 끝내 도움말을 못 받으면 "옵션 없음"이 아니라 "확인하지 못함"(다시 감지 안내).
#[test]
fn slow_probes_are_retried_not_frozen() {
    let help = format!("{HELP}  --mcp-config <configs...>  Load MCP servers\n");
    // --version 이 처음 한 번만 느림(2초) — 첫 제한 0.8초는 넘고, 다시 확인(2.4초)에서 빠르게 받는다
    let v = tempfile::tempdir().unwrap();
    fake(v.path(), FakeCli { version: Some("2.1.323 (Claude Code)".into()), version_delay_secs: 2, slow_once: true, help: help.clone(), ..Default::default() });
    let d = detect(CliDialect::Claude, &[v.path().to_path_buf()], Duration::from_millis(800));
    assert_eq!(d.version(), Some("2.1.323"), "{:?}", d.status);
    assert!(d.ready().is_some_and(|(_, p)| p.mcp && p.help_read) && !d.unchecked(), "{:?}", d.status);
    assert_eq!(read_log(v.path(), "calls.txt").lines().filter(|l| l.trim() == "--version").count(), 2, "한 번 다시");

    // 도움말이 처음 한 번만 느림 → 다시 확인에서 MCP 옵션을 읽는다(빈 도움말 → 최소 계획으로 굳지 않는다)
    let h = tempfile::tempdir().unwrap();
    fake(h.path(), FakeCli { version: Some("2.1.323".into()), help_delay_secs: 2, slow_once: true, help: help.clone(), ..Default::default() });
    let d = detect(CliDialect::Claude, &[h.path().to_path_buf()], Duration::from_millis(800));
    let (_, plan) = d.ready().expect("설치됨");
    assert!(plan.mcp && plan.help_read && !d.unchecked(), "{plan:?}");

    // 도움말이 늘 느림 → 설치됨(챗은 최소 꼴로 쓸 수 있다) + 확인하지 못함. 에이전트 모드 오류는 "옵션 없음"이라고 단정하지 않는다
    let s = tempfile::tempdir().unwrap();
    fake(s.path(), FakeCli { version: Some("2.1.323".into()), help_delay_secs: 5, help: help.clone(), output: stream_answer("m", "x"), ..Default::default() });
    let started = Instant::now();
    let d = detect(CliDialect::Claude, &[s.path().to_path_buf()], Duration::from_millis(400));
    assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
    let (_, plan) = d.ready().expect("판 번호는 받았다 — 설치됨");
    assert!(!plan.help_read && !plan.mcp && d.unchecked(), "{plan:?}");
    let mut args = Vec::new();
    let agent = AgentMcp { bridge: "b".into(), url: "u".into(), token: lumi_ai::ApiKey::new(AGENT_TOKEN), allow_rows: true };
    let e = plan.add_mcp(&mut args, &agent, Path::new("mcp.json")).unwrap_err();
    assert!(matches!(&e, AiError::Config(m) if m.contains("확인하지 못했다") && !m.contains("알리지 않는다")), "{e:?}");

    // 다시 감지 제한: 3배, 30초 상한
    assert_eq!(lumi_ai::cli::retry_timeout(Duration::from_secs(3)), Duration::from_secs(9));
    assert_eq!(lumi_ai::cli::retry_timeout(Duration::from_secs(20)), Duration::from_secs(30));
}

/// Codex 앱이 관리하는 설치(`~/.codex/packages/*/releases/*/bin`, PATH 에 없음)를 찾고 높은 판을 고른다.
/// `~/.codex`의 다른 파일·폴더(auth.json·sessions …)는 후보가 아니다.
#[test]
fn codex_package_install_is_found_without_path() {
    let home = tempfile::tempdir().unwrap();
    let codex = home.path().join(".codex");
    std::fs::create_dir_all(codex.join("sessions")).unwrap();
    std::fs::write(codex.join("auth.json"), "{}").unwrap();
    for ver in ["1.0.0-test", "9.9.9-test", "10.0.1-x86_64-pc-windows-msvc"] {
        let bin = codex.join("packages").join("daemon").join("releases").join(ver).join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        write_fake(&bin, CliDialect::Codex, &FakeCli { version: Some(format!("codex-cli {ver}")), help: CODEX_HELP.into(), ..Default::default() }).unwrap();
    }
    // bin 없는 판 폴더는 무시
    std::fs::create_dir_all(codex.join("packages").join("daemon").join("releases").join("99.0.0")).unwrap();
    let dirs = lumi_ai::cli::search_dirs(None, Some(home.path()), None);
    let cand: Vec<&PathBuf> = dirs.iter().filter(|d| d.starts_with(&codex)).collect();
    assert_eq!(cand.len(), 3, "{cand:?}");
    assert!(cand.iter().all(|d| d.ends_with("bin") && d.starts_with(codex.join("packages"))), "실행 파일 폴더만: {cand:?}");
    assert!(cand[0].to_string_lossy().contains("10.0.1"), "높은 판 먼저: {cand:?}");
    let d = detect(CliDialect::Codex, &dirs, Duration::from_secs(10));
    assert_eq!(d.version(), Some("10.0.1"));
    assert!(d.ready().is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_call_uses_p_stdin_and_temp_folder() {
    let dir = tempfile::tempdir().unwrap();
    let answer = "```sql\nSELECT a FROM t\n```";
    fake(dir.path(), FakeCli { version: Some("2.1.312".into()), help: HELP.into(), output: stream_answer("claude-sonnet-5-5", answer), ..Default::default() });
    // 앱 변수는 자식에게 가지 않고, CLI 자기 변수는 간다
    // SAFETY: 이 시험 파일의 다른 시험은 이 이름들을 읽거나 쓰지 않는다.
    unsafe {
        std::env::set_var("SQLSTUDIO_TEST_SECRET", "s3cr3t");
        std::env::set_var("CLAUDE_TEST_PASSTHROUGH", "yes1");
    }
    let p = ready_provider(CliDialect::Claude, dir.path(), "sonnet", Duration::from_secs(60));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let r = stream(&p, &req(MARK), &CancellationToken::new(), &tx).await.unwrap();
    assert_eq!(r.message.text(), answer);
    assert_eq!(r.model.as_deref(), Some("claude-sonnet-5-5"));
    let mut chunks = Vec::new();
    while let Ok(ev) = rx.try_recv() {
        if let StreamEvent::TextDelta(t) = ev {
            chunks.push(t);
        }
    }
    assert_eq!(chunks.len(), 2, "조각 둘: {chunks:?}");

    let args = read_log(dir.path(), "args.txt");
    assert!(args.trim_start().starts_with("-p "), "Claude 는 늘 -p(비대화식): {args}");
    for f in ["--output-format stream-json", "--model sonnet", "--effort low", "--system-prompt-file"] {
        assert!(args.contains(f), "{f}: {args}");
    }
    // 사용자 결정: 도구 끄기·격리 옵션 없음
    for f in ["--tools", "--strict-mcp-config", "--safe-mode", "--permission-mode"] {
        assert!(!args.contains(f), "{f}: {args}");
    }
    for call in read_log(dir.path(), "calls.txt").lines() {
        let c = call.trim();
        assert!(c == "--version" || c == "--help" || c.starts_with("-p "), "대화형으로 부른 적 없다: {c}");
    }
    assert!(!args.contains(MARK) && !args.contains("SYSTEM-PROMPT"), "프롬프트는 명령줄에 없다: {args}");
    assert!(read_log(dir.path(), "stdin.txt").contains(MARK), "프롬프트는 표준 입력으로");
    let cwd = read_log(dir.path(), "cwd.txt").trim().to_string();
    assert!(cwd.contains("lumi-ai-cli-") && cwd.ends_with("work"), "{cwd}");
    assert!(!Path::new(&cwd).exists(), "임시 폴더는 끝나면 지운다: {cwd}");
    let env = read_log(dir.path(), "env.txt");
    assert!(!env.contains("SQLSTUDIO_TEST_SECRET") && !env.contains("s3cr3t"), "{env}");
    assert!(env.contains("CLAUDE_TEST_PASSTHROUGH"), "CLI 자기 변수는 넘긴다: {env}");
}

/// Codex: `codex exec … -`(표준 입력), 답은 `--output-last-message` 파일, `-p`(= --profile) 없음.
#[tokio::test(flavor = "multi_thread")]
async fn codex_call_uses_exec_and_last_message_file() {
    let dir = tempfile::tempdir().unwrap();
    write_fake(
        dir.path(),
        CliDialect::Codex,
        &FakeCli {
            version: Some("codex-cli 0.165.0".into()),
            help: CODEX_HELP.into(),
            output: vec!["progress line".into()],
            last_message: "```sql\nSELECT 2\n```".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let p = ready_provider(CliDialect::Codex, dir.path(), "gpt-5", Duration::from_secs(60));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let r = stream(&p, &req(MARK), &CancellationToken::new(), &tx).await.unwrap();
    assert_eq!(r.message.text().trim(), "```sql\nSELECT 2\n```");
    let mut text = String::new();
    while let Ok(ev) = rx.try_recv() {
        if let StreamEvent::TextDelta(t) = ev {
            text.push_str(&t);
        }
    }
    assert!(text.contains("SELECT 2") && !text.contains("progress line"), "{text}");
    let args = read_log(dir.path(), "args.txt");
    let words: Vec<&str> = args.split_whitespace().collect();
    assert_eq!(words.first(), Some(&"exec"), "{args}");
    assert_eq!(words.last(), Some(&"-"), "프롬프트는 표준 입력: {args}");
    assert!(!words.iter().any(|w| *w == "-p" || *w == "--profile" || *w == "--sandbox" || w.starts_with("--dangerously")), "{args}");
    assert!(args.contains("--skip-git-repo-check") && args.contains("--model gpt-5") && !args.contains(MARK), "{args}");
    assert!(read_log(dir.path(), "stdin.txt").contains(MARK));
}

#[tokio::test(flavor = "multi_thread")]
async fn timeout_and_cancel_kill_the_process() {
    for cancel_it in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        fake(dir.path(), FakeCli { version: Some("2.1".into()), help: HELP.into(), output: stream_answer("m", "late"), delay_secs: 3, ..Default::default() });
        let p = ready_provider(CliDialect::Claude, dir.path(), "", Duration::from_millis(if cancel_it { 30_000 } else { 700 }));
        let cancel = CancellationToken::new();
        if cancel_it {
            let c = cancel.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(500)).await;
                c.cancel();
            });
        }
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let started = Instant::now();
        let r = stream(&p, &req("q"), &cancel, &tx).await;
        assert!(started.elapsed() < Duration::from_secs(3), "{:?}", started.elapsed());
        if cancel_it {
            assert!(matches!(r, Err(AiError::Cancelled)), "{r:?}");
        } else {
            assert!(matches!(r, Err(AiError::Timeout(_))), "{r:?}");
        }
        tokio::time::sleep(Duration::from_secs(4)).await;
        assert!(read_log(dir.path(), "done.txt").is_empty(), "끝난 뒤 자식이 남지 않는다(cancel={cancel_it})");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn failures_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    fake(dir.path(), FakeCli { version: Some("2.1".into()), help: HELP.into(), output: vec!["boom".into()], exit_code: 3, ..Default::default() });
    let p = ready_provider(CliDialect::Claude, dir.path(), "", Duration::from_secs(60));
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let r = stream(&p, &req("q"), &CancellationToken::new(), &tx).await;
    assert!(matches!(r, Err(AiError::Stream { ref kind, ref message }) if kind == "cli_exit" && message.contains("exit 3")), "{r:?}");

    let dir = tempfile::tempdir().unwrap();
    let login = serde_json::json!({"type":"result","subtype":"success","is_error":true,"result":"Not logged in · Please run /login"}).to_string();
    fake(dir.path(), FakeCli { version: Some("2.1".into()), help: HELP.into(), output: vec![login], exit_code: 1, ..Default::default() });
    let p = ready_provider(CliDialect::Claude, dir.path(), "", Duration::from_secs(60));
    let r = stream(&p, &req("q"), &CancellationToken::new(), &tx).await;
    assert!(matches!(r, Err(AiError::Stream { ref kind, .. }) if kind == "authentication_error"), "{r:?}");
}

struct FailOnce(std::sync::atomic::AtomicBool);

#[async_trait::async_trait]
impl SqlChecker for FailOnce {
    async fn check(&self, _sql: &str) -> Option<String> {
        (!self.0.swap(true, std::sync::atomic::Ordering::SeqCst)).then(|| "no such column: b".to_string())
    }
}

/// 답 SQL 검사가 실패하면 CLI 를 한 번 더 부르고, 두 번째 입력에 앞 답과 검사 오류가 들어간다(스키마 도구 없음).
#[tokio::test(flavor = "multi_thread")]
async fn checked_conversation_asks_again() {
    let dir = tempfile::tempdir().unwrap();
    fake(dir.path(), FakeCli { version: Some("2.1".into()), help: HELP.into(), output: stream_answer("m", "```sql\nSELECT b FROM t\n```"), ..Default::default() });
    let p = ready_provider(CliDialect::Claude, dir.path(), "", Duration::from_secs(60));
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let checker = FailOnce(Default::default());
    let conv = converse_checked(&p, req("make sql"), None, Some(&checker), 4, &CancellationToken::new(), &tx).await.unwrap();
    assert_eq!(conv.tool_calls, 0);
    let stdin = read_log(dir.path(), "stdin.txt");
    assert!(stdin.contains("### Assistant") && stdin.contains("no such column: b") && stdin.contains("make sql"), "{stdin}");
}
