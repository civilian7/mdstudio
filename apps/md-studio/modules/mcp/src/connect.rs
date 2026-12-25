//! AI 앱 연결 조각(원본 `LumiMD.Settings.Ui` 「AI 연결(MCP)」의 연결할 앱 명령·토큰·Claude 등록). 순수 함수 — 앱이 경로를 넣는다.
//!
//! **모든 앱이 stdio 다리(`lumi-mcp-bridge`)를 부르고 다리가 OS 키 저장소에서 토큰을 읽는다**(docs/93 「토큰 평문」): 조각·설정 파일·
//! 환경 변수 어디에도 토큰 값이 없다(토큰을 새로 만들어도 다시 등록할 필요가 없다). 예전에는 Codex·Cursor 가 HTTP 로 붙어 토큰을 사용자
//! 환경 변수(`setx` — 레지스트리 평문)에서 읽었고, Gemini·VS Code 조각은 머리에 토큰 원문을 담았다.
//!
//! 다리 인수: `--keyring-only`(환경 변수를 보지 않는다 — 예전에 남은 [`TOKEN_ENV`] 값이 있어도 쓰지 않는다), `--verify-server`(토큰을
//! 보내기 전에 서버가 같은 토큰을 아는지 HMAC 으로 확인 — 포트를 먼저 차지한 프로세스에 토큰을 보내지 않는다, docs/93 M9).
//!
//! 각 앱의 등록 꼴은 앱 문서·`--help` 를 따른 것이다(Codex `codex mcp add <NAME> -- <COMMAND>...`(codex-cli 0.167.2 `--help`)와
//! `[mcp_servers.<이름>] command·args`, Claude `claude mcp add --scope user <이름> -- <명령>`, Gemini·Cursor `mcpServers.<이름>.command·
//! args`, VS Code `servers.<이름>.type = "stdio"` — 실제 앱으로 모두 등록해 본 것은 아니다).
//!
//! **세 에이전트 공식 문서 대조(2026-11-20, 근거 `resources/help/facts/45-tut-agents.toml`)** — 설정 > MCP 「AI 앱 연결」의 [복사]:
//! - Claude Desktop — <https://modelcontextprotocol.io/docs/develop/connect-local-servers>: `claude_desktop_config.json` 의
//!   `mcpServers.<이름>.command·args`. 같다.
//! - Claude Code — <https://code.claude.com/docs/en/mcp>: `claude mcp add [options] <name> -- <command> [args...]`(옵션은 이름 앞,
//!   `--` 뒤는 그대로 서버에), `--scope local|project|user`(user = 모든 프로젝트). 같다.
//! - Codex — <https://learn.chatgpt.com/docs/extend/mcp?surface=cli>·<https://learn.chatgpt.com/docs/config-file/config-reference.md>:
//!   `~/.codex/config.toml`(Windows `%USERPROFILE%\.codex`) `[mcp_servers.<이름>] command·args`. 승인 모드
//!   (`default_tools_approval_mode`)는 넣지 않는다 — Codex 의 기본 동작 그대로.
//! - Gemini CLI — <https://geminicli.com/docs/tools/mcp-server/>: `~/.gemini/settings.json` `mcpServers.<이름>.command·args`.
//!   **`trust` 는 넣지 않는다**(`true` 면 그 서버의 도구 호출 확인을 모두 건너뛴다 — CLI 쪽 확인을 끄지 않는다. 앱의 확인 창은 따로 있다).
//!
//! 셸에 붙여 넣는 명령(Claude Code·Codex)의 경로는 공백·역슬래시가 있으면 큰따옴표로 감싼다 — PowerShell·cmd·Git Bash 모두
//! 큰따옴표 안의 `\` 를 그대로 넘긴다(따옴표 없는 `C:\Users\…` 는 Git Bash 에서 역슬래시가 사라진다).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// 서버 이름(앱 설정의 항목 이름).
pub const SERVER_NAME: &str = "mdstudio";

/// 예전 판이 토큰을 두던 사용자 환경 변수(원본 `SCMcpTokenEnvName('mdstudio')`). **이제 쓰지 않는다** — 남은 값을 지우고(Codex 등록),
/// 터미널 자식 프로세스에 넘기지 않는 데만 이름을 쓴다.
pub const TOKEN_ENV: &str = "MDSTUDIO_MCP_TOKEN";

/// 다리 인자(모든 조각이 같다). 토큰 값은 없다.
pub fn bridge_args(url: &str, service: &str, account: &str) -> Vec<String> {
    ["--url", url, "--keyring-service", service, "--keyring-account", account, "--keyring-only", "--verify-server"].iter().map(|s| s.to_string()).collect()
}

fn quote(s: &str) -> String {
    if s.is_empty() || s.contains([' ', '"', '\'', '\t', '\\']) { format!("\"{}\"", s.replace('"', "\\\"")) } else { s.to_string() }
}

/// 다리를 부르는 stdio 서버 항목(`command`·`args`).
fn stdio_entry(bridge_exe: &str, url: &str, service: &str, account: &str) -> Value {
    json!({ "command": bridge_exe, "args": bridge_args(url, service, account) })
}

/// Claude Code: `claude mcp add --scope user mdstudio -- <다리> --url …`(토큰 없음).
pub fn claude_code_command(bridge_exe: &str, url: &str, service: &str, account: &str) -> String {
    let mut parts = vec!["claude".to_string(), "mcp".into(), "add".into(), "--scope".into(), "user".into(), SERVER_NAME.into(), "--".into(), quote(bridge_exe)];
    parts.extend(bridge_args(url, service, account).iter().map(|a| quote(a)));
    parts.join(" ")
}

/// Gemini CLI `~/.gemini/settings.json` 조각(`mcpServers`, stdio 다리, `trust` 없음). `gemini mcp add` 는 명령 뒤의 `--…` 인수를
/// 제 옵션으로 읽을 수 있고(yargs — 공식 예도 서버 인수 앞에 `--` 를 둔다) 기본 범위가 프로젝트라 설정 조각으로 준다.
pub fn gemini_json(bridge_exe: &str, url: &str, service: &str, account: &str) -> String {
    let v = json!({ "mcpServers": { SERVER_NAME: stdio_entry(bridge_exe, url, service, account) } });
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

/// Codex `~/.codex/config.toml` 조각(stdio 다리). 같은 뜻의 명령은 [`codex_command`].
pub fn codex_toml(bridge_exe: &str, url: &str, service: &str, account: &str) -> String {
    let list = bridge_args(url, service, account).iter().map(|a| toml_str(a)).collect::<Vec<_>>().join(", ");
    format!("[mcp_servers.{SERVER_NAME}]\ncommand = {}\nargs = [{list}]\n", toml_str(bridge_exe))
}

/// Codex 등록 명령: `codex mcp add mdstudio -- <다리> …`(`codex mcp add --help`: `<NAME> (--url <URL> | -- <COMMAND>...)`).
pub fn codex_command(bridge_exe: &str, url: &str, service: &str, account: &str) -> String {
    let mut parts = vec!["codex".to_string(), "mcp".into(), "add".into(), SERVER_NAME.into(), "--".into(), quote(bridge_exe)];
    parts.extend(bridge_args(url, service, account).iter().map(|a| quote(a)));
    parts.join(" ")
}

/// TOML 기본 문자열(`"…"`, 역슬래시·따옴표·제어 문자 이스케이프).
pub fn toml_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c if (c as u32) < 0x20 || c == '\u{7f}' => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// VS Code `mcp.json` 조각(stdio 다리).
pub fn vscode_json(bridge_exe: &str, url: &str, service: &str, account: &str) -> String {
    let mut entry = stdio_entry(bridge_exe, url, service, account);
    entry["type"] = json!("stdio");
    let v = json!({ "servers": { SERVER_NAME: entry } });
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

/// Cursor `.cursor/mcp.json` 조각(stdio 다리).
pub fn cursor_json(bridge_exe: &str, url: &str, service: &str, account: &str) -> String {
    let v = json!({ "mcpServers": { SERVER_NAME: stdio_entry(bridge_exe, url, service, account) } });
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

/// Claude Desktop 설정 파일 자리. `env` = 환경 변수 읽기(시험 주입).
pub fn claude_desktop_config_path(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let file = "claude_desktop_config.json";
    if cfg!(windows) {
        return env("APPDATA").filter(|s| !s.is_empty()).map(|a| Path::new(&a).join("Claude").join(file));
    }
    let home = env("HOME").filter(|s| !s.is_empty())?;
    if cfg!(target_os = "macos") {
        Some(Path::new(&home).join("Library/Application Support/Claude").join(file))
    } else {
        let base = env("XDG_CONFIG_HOME").filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| Path::new(&home).join(".config"));
        Some(base.join("Claude").join(file))
    }
}

/// Claude Desktop 설정 글에 `mcpServers.mdstudio` 를 넣는다(다른 항목·다른 설정은 그대로). 글이 없으면 새로.
/// 맨 위가 객체가 아니거나 JSON 이 깨졌으면 오류(사람의 파일을 덮지 않는다).
pub fn merge_claude_desktop(existing: Option<&str>, bridge_exe: &str, url: &str, service: &str, account: &str) -> Result<String, String> {
    let mut root: Value = match existing.map(str::trim).filter(|s| !s.is_empty()) {
        Some(text) => serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("the file is not valid JSON ({e})"))?,
        None => json!({}),
    };
    let obj = root.as_object_mut().ok_or("the file's top level is not a JSON object")?;
    let servers = obj.entry("mcpServers").or_insert_with(|| json!({}));
    let servers = servers.as_object_mut().ok_or("mcpServers is not a JSON object")?;
    servers.insert(SERVER_NAME.into(), stdio_entry(bridge_exe, url, service, account));
    serde_json::to_string_pretty(&root).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "http://127.0.0.1:7710/mcp";
    const B: &str = "C:/Program Files/MDStudio/lumi-mcp-bridge.exe";

    /// docs/93 「토큰 평문」: 어느 조각에도 토큰·`Authorization`·환경 변수 보간이 없고, 모두 다리(키 저장소만·서버 확인)를 부른다.
    #[test]
    fn no_snippet_carries_the_token() {
        let cc = claude_code_command(B, URL, "MDStudio", "mcp-token");
        assert!(cc.starts_with("claude mcp add --scope user mdstudio -- \"C:/Program Files/MDStudio/lumi-mcp-bridge.exe\" --url"), "{cc}");
        let all = [
            cc,
            gemini_json(B, URL, "MDStudio", "mcp-token"),
            codex_toml(B, URL, "MDStudio", "mcp-token"),
            codex_command(B, URL, "MDStudio", "mcp-token"),
            vscode_json(B, URL, "MDStudio", "mcp-token"),
            cursor_json(B, URL, "MDStudio", "mcp-token"),
            merge_claude_desktop(None, B, URL, "MDStudio", "mcp-token").unwrap(),
        ];
        for s in &all {
            let low = s.to_lowercase();
            assert!(!low.contains("bearer") && !low.contains("authorization") && !s.contains("${env:") && !s.contains(TOKEN_ENV), "{s}");
            assert!(s.contains("lumi-mcp-bridge.exe") && s.contains("--keyring-only") && s.contains("--verify-server"), "{s}");
        }
        let codex = codex_toml(B, URL, "MDStudio", "mcp-token");
        assert!(codex.starts_with("[mcp_servers.mdstudio]\ncommand = \"C:/Program Files/MDStudio/lumi-mcp-bridge.exe\"\nargs = [\"--url\", \"http://127.0.0.1:7710/mcp\""), "{codex}");
        assert!(!codex.contains("url = ") && !codex.contains("bearer_token_env_var"), "{codex}");
        assert!(codex_command(B, URL, "S", "a").starts_with("codex mcp add mdstudio -- "));
        let v: Value = serde_json::from_str(&vscode_json(B, URL, "S", "a")).unwrap();
        assert_eq!(v["servers"]["mdstudio"]["type"], "stdio");
        assert_eq!(v["servers"]["mdstudio"]["command"], B);
        let v: Value = serde_json::from_str(&cursor_json(B, URL, "S", "a")).unwrap();
        assert_eq!(v["mcpServers"]["mdstudio"]["args"][0], "--url");
        let v: Value = serde_json::from_str(&gemini_json(B, URL, "S", "a")).unwrap();
        assert_eq!(v["mcpServers"]["mdstudio"]["command"], B);
        assert_eq!(toml_str("a\\b\"c"), r#""a\\b\"c""#);
    }

    /// 패키지 판의 다리(실행 별칭 `…\WindowsApps\MDStudio.MCP.exe`): 명령에서는 공백이 없어도 큰따옴표(Git Bash 에서 `\` 가 사라지지
    /// 않게), JSON·TOML 은 이스케이프. Gemini 조각에 `trust`, Codex 조각에 승인 모드가 없다(바깥 앱의 확인을 끄지 않는다).
    #[test]
    fn windows_alias_path_and_no_confirmation_bypass() {
        let alias = r"C:\Users\u\AppData\Local\Microsoft\WindowsApps\MDStudio.MCP.exe";
        for cmd in [claude_code_command(alias, URL, "S", "a"), codex_command(alias, URL, "S", "a")] {
            assert!(cmd.contains(&format!(" -- \"{alias}\" --url {URL} ")), "{cmd}");
        }
        assert!(claude_code_command("/opt/m/MDStudio.MCP", URL, "S", "a").contains(" -- /opt/m/MDStudio.MCP --url "));
        let v: Value = serde_json::from_str(&gemini_json(alias, URL, "S", "a")).unwrap();
        assert_eq!(v["mcpServers"]["mdstudio"]["command"], alias);
        let mut keys: Vec<&String> = v["mcpServers"]["mdstudio"].as_object().unwrap().keys().collect();
        keys.sort();
        assert_eq!(keys, ["args", "command"], "Gemini 조각은 command·args 뿐(trust 없음)");
        let toml = codex_toml(alias, URL, "S", "a");
        assert!(toml.contains(&format!("command = {}\n", toml_str(alias))) && toml.contains(r#"command = "C:\\Users\\u\\"#), "{toml}");
        assert_eq!(toml.lines().count(), 3, "표 머리·command·args 뿐: {toml}");
    }

    #[test]
    fn claude_desktop_merge_keeps_other_settings() {
        let before = r#"{"theme":"dark","mcpServers":{"other":{"command":"x"}}}"#;
        let after = merge_claude_desktop(Some(before), "C:/b.exe", URL, "MDStudio", "mcp-token").unwrap();
        let v: Value = serde_json::from_str(&after).unwrap();
        assert_eq!(v["theme"], "dark");
        assert_eq!(v["mcpServers"]["other"]["command"], "x");
        assert_eq!(v["mcpServers"]["mdstudio"]["command"], "C:/b.exe");
        assert!(!after.to_lowercase().contains("bearer"));
        // 새 파일, BOM, 깨진 파일
        assert!(merge_claude_desktop(None, "b", URL, "s", "a").unwrap().contains("mdstudio"));
        assert!(merge_claude_desktop(Some("\u{feff}{}"), "b", URL, "s", "a").is_ok());
        assert!(merge_claude_desktop(Some("{ broken"), "b", URL, "s", "a").is_err());
        assert!(merge_claude_desktop(Some("[1]"), "b", URL, "s", "a").is_err());
    }

    #[test]
    fn config_path_per_os() {
        let env = |k: &str| match k {
            "APPDATA" => Some("C:/Users/u/AppData/Roaming".to_string()),
            "HOME" => Some("/home/u".to_string()),
            _ => None,
        };
        let p = claude_desktop_config_path(&env).unwrap();
        assert!(p.ends_with("claude_desktop_config.json"));
        assert!(p.to_string_lossy().contains("Claude"));
    }
}
