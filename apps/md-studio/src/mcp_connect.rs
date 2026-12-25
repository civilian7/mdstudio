//! 설정 「MCP」 쪽의 연결 칸(6차 A, 원본 `LumiMD.Settings.Ui` 「AI 연결(MCP)」): 토큰 보기/숨기기·새로 만들기, Claude Desktop 에 등록
//! (설정 파일에 직접 — 먼저 묻고 원래 파일을 `.bak` 으로 남긴다), 연결할 앱 명령·조각(Claude Code·Gemini CLI·Codex·VS Code·Cursor) 복사.
//! 조각 모양은 툴킷 독립 `md_studio_mcp::connect`.
//!
//! 토큰은 일부만 보인다(앞 4 + 가림 + 뒤 4 — MCP 쪽을 처음 그릴 때 키 저장소를 한 번 읽는다, 그리기마다 읽지 않는다). [보기]를 누르면
//! 이 대화상자가 닫힐 때까지 전체를 기억(전역 값, 저장 안 함). 앱마다 한 줄 [복사] [등록](2026-11-13 사용자): Claude Desktop 은 설정
//! 파일에, Claude Code 는 `claude mcp add` 실행으로, Codex 는 `~/.codex/config.toml` 로 등록한다(모두 먼저 묻는다). 세 앱 모두 stdio 다리가
//! 키 저장소에서 토큰을 읽는다 — 토큰을 파일·환경 변수에 두지 않는다(docs/93 「토큰 평문」, 예전 판이 `setx` 로 둔 값은 Codex 등록 때 지운다).
//! 주요 에이전트 넷(Claude Desktop·Claude Code·Codex·Gemini CLI, 2026-11-20 사용자 「주요 3대 에이전트 지원」)은 줄마다 [복사]가 있다
//! — Gemini CLI 는 [복사](`~/.gemini/settings.json` 조각)만, 자동 등록은 없다(공식 문서 대조는 `md_studio_mcp::connect` 머리).
//!
//! **옛 등록 자동 갱신**([`upgrade_old_registrations`], docs/93 4단계 후속): 4단계 이전 판이 이 앱으로 등록한 항목(다리 `--token-env`,
//! Codex `url` + `bearer_token_env_var`)은 다리의 서버 확인(`--verify-server`)·키 저장소만(`--keyring-only`)을 쓰지 않는다. 앱이 시작할 때
//! 배경에서 그런 항목**만** 찾아 새 꼴로 바꾼다 — 이름이 `mdstudio` 이고, 명령이 이 앱 옆의 다리이며(Codex 는 루프백 `/mcp` 주소),
//! 인자가 옛 판이 쓴 그대로인 것. 사용자가 손댄 항목(인자·키가 하나라도 다름)·다른 서버는 건드리지 않는다. JSON 은 글을 직접 고쳐
//! (인자 두 개·명령 하나만 바꿈) 원래 서식을 지키고, TOML 은 `toml_edit` 로 그 표만 고친다. 원자적 쓰기, 백업 없음. 실패는 로그만.
//!
//! **다리 이름 바꿈**(2026-11-20, `lumi-mcp-bridge.exe` → `MDStudio.MCP.exe`, `package::bridge_file_name`): 같은 폴더의 옛 이름
//! (`package::legacy_bridge_file_name`)을 부르는 항목도 이 앱의 다리로 알아본다 — 인자가 옛 꼴이든 지금 꼴이든 명령을 새 경로로 바꾼다
//! (이름을 바꾸면 옛 파일은 배포 폴더에 없다). 다른 폴더의 다리·사용자가 손댄 항목은 그대로.
//!
//! **[등록]과 옛 등록 자동 갱신은 패키지 밖 실행에서만**(2026-11-15 docs/94 4.1절, 2026-11-22 실행 때 판단 —
//! [`crate::package::desktop_integration`]): MSIX 패키지로 실행 중이면(Microsoft Store 판) 다른 앱의 설정 파일을 고치지 않는다 — 다리
//! 경로가 패키지 경로라 판마다 바뀌고, 실제 클라이언트로 확인한 적이 없으며, 첫 출시라 갱신할 옛 판도 없다. 토큰 보기·새로 만들기와
//! 앱마다 설정 조각 [복사]는 늘 있다([`register_buttons`] 한 곳이 가르고, 처리기들도 한 번 더 본다).

use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, WindowExt as _,
    button::Button,
    h_flex,
    notification::Notification,
    v_flex,
};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, LabelWidth};
use md_studio_mcp::connect;

use crate::ext::ext_prefs::ext;
use crate::ext::mcp_ui::{TOKEN_ACCOUNT, token};

/// 보기를 눌러 읽어 둔 토큰(대화상자를 다시 열면 숨김으로 — [`forget`]).
#[derive(Default)]
struct Shown(Option<String>);
impl Global for Shown {}

/// 일부만 보인 토큰 글(설정 창을 여는 동안 기억). `loaded` = 키 저장소를 이미 읽어 봤다.
#[derive(Default)]
struct Peek {
    loaded: bool,
    text: Option<String>,
}
impl Global for Peek {}

/// 대화상자를 열 때 부른다: 보인 토큰을 잊는다.
pub(crate) fn forget(cx: &mut App) {
    cx.set_global(Shown(None));
    cx.set_global(Peek::default());
}

fn shown(cx: &App) -> Option<String> {
    cx.try_global::<Shown>().and_then(|s| s.0.clone())
}

#[cfg(test)]
pub(crate) fn shown_for_test(cx: &App) -> Option<String> {
    shown(cx)
}

fn url(cx: &App) -> String {
    format!("http://127.0.0.1:{}{}", ext(cx).mcp.port, md_studio_mcp::PATH)
}

/// 다리 실행 파일(이 실행 파일 옆, 패키지 판은 실행 별칭 — `package::bridge_path`).
fn bridge_path() -> std::path::PathBuf {
    crate::package::bridge_path()
}

fn notify(window: &mut Window, cx: &mut App, n: Notification) {
    window.push_notification(n, cx);
}

/// 앱 하나의 조각: 모두 다리를 부른다(토큰 없음 — 다리가 키 저장소에서 읽는다).
fn snippet(app: usize, cx: &App) -> String {
    let (b, u, s) = (bridge_path().display().to_string(), url(cx), crate::ext::secrets::service());
    match app {
        0 => connect::claude_code_command(&b, &u, &s, TOKEN_ACCOUNT),
        1 => connect::gemini_json(&b, &u, &s, TOKEN_ACCOUNT),
        2 => connect::codex_toml(&b, &u, &s, TOKEN_ACCOUNT),
        3 => connect::vscode_json(&b, &u, &s, TOKEN_ACCOUNT),
        _ => connect::cursor_json(&b, &u, &s, TOKEN_ACCOUNT),
    }
}

fn copy(app: usize, window: &mut Window, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(snippet(app, cx)));
    notify(window, cx, Notification::info(t!("mdsys.mcp.copied")));
}

fn regenerate(window: &mut Window, cx: &mut App) {
    lumi_shell::confirm::open_destructive(
        "HelpMcp",
        window,
        cx,
        |alert, _, _| alert.title(t!("mdsys.mcp.regen_title")).description(t!("mdsys.mcp.regen_confirm")),
        || t!("mdsys.mcp.regen_ok").into(),
        |window, cx| {
            let t = md_studio_mcp::new_token();
            match crate::ext::secrets::set(TOKEN_ACCOUNT, &t) {
                Ok(()) => {
                    cx.set_global(Peek { loaded: true, text: Some(masked(&t)) });
                    if shown(cx).is_some() {
                        cx.set_global(Shown(Some(t)));
                    }
                    // 켜져 있는 서버는 새 토큰으로 다시 연다
                    if crate::ext::mcp_ui::is_on(cx) {
                        crate::ext::mcp_ui::restart(cx);
                    }
                    notify(window, cx, Notification::success(t!("mdsys.mcp.regen_done")));
                }
                Err(e) => notify(window, cx, Notification::error(t!("mdsys.mcp.token_failed", error = e))),
            }
            window.refresh();
        },
    );
}

/// Claude Desktop 설정 파일에 등록(먼저 묻는다). 다리가 없으면 거절.
fn register_claude_desktop(window: &mut Window, cx: &mut App) {
    if !crate::package::desktop_integration() {
        return;
    }
    let bridge = bridge_path();
    if !bridge.is_file() {
        notify(window, cx, Notification::error(t!("mdsys.mcp.no_bridge", path = bridge.display().to_string())));
        return;
    }
    let env = |k: &str| std::env::var(k).ok();
    let Some(path) = connect::claude_desktop_config_path(&env) else {
        notify(window, cx, Notification::error(t!("mdsys.mcp.claude_desktop_failed", error = "no config folder")));
        return;
    };
    let u = url(cx);
    let shown_path = path.display().to_string();
    lumi_shell::confirm::open_destructive(
        "HelpMcp",
        window,
        cx,
        move |alert, _, _| alert.title(t!("mdsys.mcp.claude_desktop")).description(format!("{}\n\n{}", t!("mdsys.mcp.claude_desktop_confirm"), shown_path)),
        || t!("mdsys.mcp.claude_desktop_ok").into(),
        move |window, cx| {
            let r = write_claude_desktop(&path, &bridge.display().to_string(), &u);
            match r {
                Ok(()) => notify(window, cx, Notification::success(t!("mdsys.mcp.claude_desktop_done", path = path.display().to_string()))),
                Err(e) => notify(window, cx, Notification::error(t!("mdsys.mcp.claude_desktop_failed", error = e))),
            }
        },
    );
}

fn write_claude_desktop(path: &std::path::Path, bridge: &str, url: &str) -> Result<(), String> {
    let existing = match std::fs::read_to_string(path) {
        Ok(s) => Some(s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.to_string()),
    };
    let text = connect::merge_claude_desktop(existing.as_deref(), bridge, url, &crate::ext::secrets::service(), TOKEN_ACCOUNT)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    if existing.is_some() {
        let mut bak = path.as_os_str().to_owned();
        bak.push(".bak");
        std::fs::copy(path, std::path::PathBuf::from(bak)).map_err(|e| e.to_string())?;
    }
    lumi_atomic::atomic_write(path, text.as_bytes()).map_err(|e| e.to_string())
}

/// 토큰의 일부만 보인 글(앞 4 + 가림 + 뒤 4) — 다른 앱들의 키 표시와 같은 꼴. 짧으면 모두 가린다.
pub(crate) fn masked(token: &str) -> String {
    let chars: Vec<char> = token.chars().collect();
    if chars.len() < 12 {
        return "••••••••••••••••".into();
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}••••••••{tail}")
}

/// 설정 창이 MCP 쪽을 처음 그릴 때 한 번: 토큰이 이미 있으면 일부만 보인 글을 기억한다(없으면 만들지 않는다 — 가린 점만 보인다).
/// 시험에서는 키 저장소를 읽지 않는다.
pub(crate) fn load_peek(cx: &mut App) {
    if cx.try_global::<Peek>().is_some_and(|p| p.loaded) || cfg!(test) {
        return;
    }
    let text = crate::ext::secrets::get(TOKEN_ACCOUNT).ok().flatten().filter(|t| t.len() >= 32).map(|t| masked(&t));
    cx.set_global(Peek { loaded: true, text });
}

/// 실행 파일 찾기(PATH): Windows 는 `.exe`·`.cmd`·`.bat` 차례.
fn find_program(name: &str) -> Option<std::path::PathBuf> {
    let exts: &[&str] = if cfg!(windows) { &[".exe", ".cmd", ".bat"] } else { &[""] };
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).flat_map(|d| exts.iter().map(move |e| d.join(format!("{name}{e}")))).find(|p| p.is_file())
}

/// 창 없는 자식 프로세스(Windows 에서 콘솔 창이 번쩍이지 않게).
fn quiet(mut cmd: std::process::Command) -> std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.stdin(std::process::Stdio::null());
    cmd
}

/// Claude Code 에 등록: `claude mcp add --scope user mdstudio -- <다리> …`(먼저 묻는다). 이미 있으면 지우고 다시 넣는다.
/// 셸을 거치지 않고 인수 배열로 부른다.
fn register_claude_code(window: &mut Window, cx: &mut App) {
    if !crate::package::desktop_integration() {
        return;
    }
    let bridge = bridge_path();
    if !bridge.is_file() {
        notify(window, cx, Notification::error(t!("mdsys.mcp.no_bridge", path = bridge.display().to_string())));
        return;
    }
    let Some(claude) = find_program("claude") else {
        notify(window, cx, Notification::warning(t!("mdsys.mcp.cc_missing")));
        return;
    };
    let u = url(cx);
    lumi_shell::confirm::open_destructive(
        "HelpMcp",
        window,
        cx,
        |alert, _, _| alert.title(t!("mdsys.mcp.app_claude_code")).description(t!("mdsys.mcp.cc_confirm")),
        || t!("mdsys.mcp.register").into(),
        move |window, cx| {
            let (claude, bridge, u) = (claude.clone(), bridge.clone(), u.clone());
            let service = crate::ext::secrets::service();
            let task = cx.background_spawn(async move { claude_code_add(&claude, &bridge, &u, &service) });
            window
                .spawn(cx, async move |cx| {
                    let r = task.await;
                    let _ = cx.update(|window, cx| match r {
                        Ok(()) => notify(window, cx, Notification::success(t!("mdsys.mcp.cc_done"))),
                        Err(e) => notify(window, cx, Notification::error(t!("mdsys.mcp.cc_failed", error = e))),
                    });
                })
                .detach();
        },
    );
}

/// `claude <인수…>` 한 번(셸 없이 인수 배열로, 창 없이). 실패면 표준 오류(없으면 표준 출력) 앞 300자.
fn claude_run(claude: &std::path::Path, args: &[String]) -> Result<(), String> {
    match quiet(std::process::Command::new(claude)).args(args).output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(String::from_utf8_lossy(if o.stderr.is_empty() { &o.stdout } else { &o.stderr }).trim().chars().take(300).collect::<String>()),
        Err(e) => Err(e.to_string()),
    }
}

/// `claude mcp add --scope user mdstudio -- <다리> <다리 인자…>` 의 인수.
fn claude_add_args(bridge: &std::path::Path, bridge_args: Vec<String>) -> Vec<String> {
    let mut args: Vec<String> = ["mcp", "add", "--scope", "user", connect::SERVER_NAME, "--"].iter().map(|s| s.to_string()).collect();
    args.push(bridge.display().to_string());
    args.extend(bridge_args);
    args
}

/// 4단계 이전 판이 쓴 다리 인자([`legacy_bridge_url`] 이 알아보는 꼴 그대로) — 시험이 옛 항목을 만드는 데 쓴다.
#[cfg(test)]
fn legacy_bridge_args(url: &str, service: &str) -> Vec<String> {
    ["--url", url, "--keyring-service", service, "--keyring-account", TOKEN_ACCOUNT, "--token-env", connect::TOKEN_ENV].iter().map(|s| s.to_string()).collect()
}

/// Claude Code 등록 바꾸기: `claude mcp remove` 뒤 `claude mcp add …`(같은 이름이 있으면 `add` 가 거절하므로 먼저 지운다).
/// `run` = `claude` 를 인수 배열로 부르는 길(시험이 바꿔 끼운다). `restore` = 지우기 전 항목의 (다리 명령, 인자)(아는 경우 — 옛 등록
/// 자동 갱신. 다리 이름을 바꾸기 전 항목이면 옛 경로 그대로 되돌린다).
///
/// `add` 가 실패하면 등록이 **사라진 채** 남았다(docs/93 재점검 6: 지우기는 됐는데 넣기가 실패 — CLI 판이 바뀌어 인수를 거절하거나
/// 설정 파일이 잠긴 경우). `restore` 가 있으면 그 인자로 되돌려 넣기를 시도하고, 두 실패 모두 로그에 남긴다. 결과는 늘 처음 실패(오류).
fn claude_code_replace(
    run: &dyn Fn(&[String]) -> Result<(), String>,
    bridge: &std::path::Path,
    url: &str,
    service: &str,
    restore: Option<(String, Vec<String>)>,
) -> Result<(), String> {
    // 있던 등록은 지운다(없어서 실패해도 된다)
    let remove: Vec<String> = ["mcp", "remove", "--scope", "user", connect::SERVER_NAME].iter().map(|s| s.to_string()).collect();
    let _ = run(&remove);
    let Err(e) = run(&claude_add_args(bridge, connect::bridge_args(url, service, TOKEN_ACCOUNT))) else { return Ok(()) };
    let Some((old_command, old_args)) = restore else {
        log::warn!("Claude Code MCP 등록 실패(있던 등록은 지워졌다): {e}");
        return Err(e);
    };
    match run(&claude_add_args(std::path::Path::new(&old_command), old_args)) {
        Ok(()) => {
            log::warn!("Claude Code MCP 새 등록 실패 — 옛 등록을 되돌려 넣었다: {e}");
            Err(format!("{e} (the previous registration was restored)"))
        }
        Err(e2) => {
            log::error!("Claude Code MCP 새 등록 실패({e}), 옛 등록 되돌리기도 실패({e2}) — 등록이 사라졌다. 설정 > MCP 에서 다시 등록해야 한다");
            Err(format!("{e}; restoring the previous registration also failed ({e2}) — register again in Settings > MCP"))
        }
    }
}

/// `claude mcp remove` + `claude mcp add --scope user mdstudio -- <다리> …`(셸 없이 인수 배열로, 창 없이). 배경 스레드에서 부른다.
/// 수동 [등록]: 있던 항목이 무엇이었는지 모르므로 되돌리지 않는다(실패는 알림과 로그로).
fn claude_code_add(claude: &std::path::Path, bridge: &std::path::Path, url: &str, service: &str) -> Result<(), String> {
    claude_code_replace(&|args| claude_run(claude, args), bridge, url, service, None)
}

/// Codex 설정 글에 `[mcp_servers.mdstudio]`(stdio 다리 — `command`·`args`)를 넣는다(다른 설정은 그대로, 예전 `url`·
/// `bearer_token_env_var` 항목은 통째로 바뀐다). 깨진 TOML 이면 오류(사람의 파일을 덮지 않는다).
pub(crate) fn merge_codex(existing: Option<&str>, bridge: &str, url: &str, service: &str) -> Result<String, String> {
    let mut doc: toml_edit::DocumentMut =
        existing.unwrap_or("").trim_start_matches('\u{feff}').parse().map_err(|e: toml_edit::TomlError| format!("the file is not valid TOML ({e})"))?;
    let servers = doc.entry("mcp_servers").or_insert(toml_edit::Item::Table(toml_edit::Table::new()));
    let servers = servers.as_table_mut().ok_or("mcp_servers is not a table")?;
    servers.set_implicit(true);
    let mut entry = toml_edit::Table::new();
    entry["command"] = toml_edit::value(bridge);
    let mut args = toml_edit::Array::new();
    for a in connect::bridge_args(url, service, TOKEN_ACCOUNT) {
        args.push(a);
    }
    entry["args"] = toml_edit::value(args);
    servers.insert(connect::SERVER_NAME, toml_edit::Item::Table(entry));
    Ok(doc.to_string())
}

/// Codex 설정 파일(`~/.codex/config.toml`).
fn codex_config_path() -> Option<std::path::PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).filter(|h| !h.is_empty())?;
    Some(std::path::PathBuf::from(home).join(".codex").join("config.toml"))
}

/// 시작할 때(다른 스레드를 띄우기 전, `main` 첫머리): 예전 판이 `setx` 로 둔 MCP 토큰 환경 변수를 **이 프로세스 환경에서** 지운다 —
/// 내장 터미널·AI CLI·외부 도구 같은 자식 프로세스가 토큰을 물려받지 않게(docs/93 「토큰 평문」). 사용자 레지스트리 값은 그대로다
/// (Codex 등록 때 [`remove_legacy_token_env`] 가 지운다).
pub(crate) fn scrub_inherited_token_env() {
    if std::env::var_os(connect::TOKEN_ENV).is_some() {
        // SAFETY: `main` 첫머리에서 다른 스레드를 띄우기 전에 한 번 부른다 — 환경을 함께 읽는 스레드가 없다.
        unsafe { std::env::remove_var(connect::TOKEN_ENV) };
    }
}

/// 예전 판이 `setx` 로 둔 사용자 환경 변수(토큰 평문, `HKCU\Environment`)를 지운다. 없으면 아무 일도 없다. Windows 만.
fn remove_legacy_token_env() {
    if !cfg!(windows) {
        return;
    }
    let _ = quiet(std::process::Command::new("reg")).args(["delete", r"HKCU\Environment", "/v", connect::TOKEN_ENV, "/f"]).output();
}

/// Codex 에 등록: 설정 파일에 다리 서버를 넣는다(원래 파일은 `.bak`). 토큰은 다리가 키 저장소에서 읽는다 — 환경 변수에 두지 않고,
/// 예전 판이 둔 값은 지운다. 먼저 묻는다.
fn register_codex(window: &mut Window, cx: &mut App) {
    if !crate::package::desktop_integration() {
        return;
    }
    let bridge = bridge_path();
    if !bridge.is_file() {
        notify(window, cx, Notification::error(t!("mdsys.mcp.no_bridge", path = bridge.display().to_string())));
        return;
    }
    let Some(path) = codex_config_path() else {
        notify(window, cx, Notification::error(t!("mdsys.mcp.codex_failed", error = "no home folder")));
        return;
    };
    let u = url(cx);
    let shown_path = path.display().to_string();
    lumi_shell::confirm::open_destructive(
        "HelpMcp",
        window,
        cx,
        move |alert, _, _| alert.title(t!("mdsys.mcp.app_codex")).description(format!("{}\n\n{}", t!("mdsys.mcp.codex_confirm", env = connect::TOKEN_ENV), shown_path)),
        || t!("mdsys.mcp.register").into(),
        move |window, cx| {
            let r = (|| {
                let existing = match std::fs::read_to_string(&path) {
                    Ok(s) => Some(s),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                    Err(e) => return Err(e.to_string()),
                };
                let text = merge_codex(existing.as_deref(), &bridge.display().to_string(), &u, &crate::ext::secrets::service())?;
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                if existing.is_some() {
                    let mut bak = path.as_os_str().to_owned();
                    bak.push(".bak");
                    std::fs::copy(&path, std::path::PathBuf::from(bak)).map_err(|e| e.to_string())?;
                }
                lumi_atomic::atomic_write(&path, text.as_bytes()).map_err(|e| e.to_string())?;
                remove_legacy_token_env();
                Ok(())
            })();
            match r {
                Ok(()) => notify(window, cx, Notification::success(t!("mdsys.mcp.codex_done", path = path.display().to_string()))),
                Err(e) => notify(window, cx, Notification::error(t!("mdsys.mcp.codex_failed", error = e))),
            }
        },
    );
}

/// Claude Desktop 설정 조각을 클립보드에.
fn copy_claude_desktop(window: &mut Window, cx: &mut App) {
    let text = md_studio_mcp::claude_desktop_snippet(&bridge_path().display().to_string(), &url(cx), &crate::ext::secrets::service(), TOKEN_ACCOUNT);
    cx.write_to_clipboard(ClipboardItem::new_string(text));
    notify(window, cx, Notification::info(t!("mdsys.mcp.copied")));
}

// ───────────────────────────── 옛 등록 자동 갱신 ─────────────────────────────

/// 같은 실행 파일인가(Windows 는 대소문자·`/`·`\` 무시).
fn same_program(a: &str, b: &std::path::Path) -> bool {
    let b = b.display().to_string();
    if cfg!(windows) { a.replace('/', "\\").eq_ignore_ascii_case(&b.replace('/', "\\")) } else { std::path::Path::new(a) == std::path::Path::new(&b) }
}

/// 이 앱 MCP 서버 주소 꼴인가(`http://127.0.0.1:<포트>/mcp`). `localhost` 꼴은 우리 것으로 보지 않는다 — 이 앱은 늘 `127.0.0.1` 로
/// 적었고, 다리는 이제 `localhost` 를 받지 않는다(docs/93 재점검 4: `::1` 로 풀리면 다른 프로세스 자리다). 그런 항목은 건드리지 않는다.
fn our_url(u: &str) -> bool {
    let Some(rest) = u.strip_prefix("http://127.0.0.1:") else { return false };
    rest.strip_suffix(md_studio_mcp::PATH).is_some_and(|port| !port.is_empty() && port.len() <= 5 && port.bytes().all(|b| b.is_ascii_digit()))
}

/// 이 앱 옆의 다리인가: 지금 다리 경로, 또는 같은 폴더의 옛 이름(`lumi-mcp-bridge.exe` — `MDStudio.MCP.exe` 로 바꾸기
/// 전 판이 등록한 것).
fn our_bridge(a: &str, bridge: &std::path::Path) -> bool {
    same_program(a, bridge) || same_program(a, &bridge.with_file_name(crate::package::legacy_bridge_file_name()))
}

/// 지금 판이 쓰는 다리 인자([`connect::bridge_args`]) 그대로인가 → 그 주소. 옛 이름 다리를 부르는 항목만 이 꼴로 알아본다.
fn current_bridge_url(args: &[&str], service: &str) -> Option<String> {
    match args {
        ["--url", url, "--keyring-service", s, "--keyring-account", a, "--keyring-only", "--verify-server"]
            if our_url(url) && *s == service && *a == TOKEN_ACCOUNT =>
        {
            Some(url.to_string())
        }
        _ => None,
    }
}

/// 자동으로 고칠 옛 등록 하나: 그 주소와 지금 들어 있는 명령·인자(Claude Code 되돌려 넣기에 쓴다).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OldEntry {
    pub url: String,
    pub command: String,
    pub args: Vec<String>,
}

/// 명령·인자가 고칠 옛 등록인가 → 그 주소. ① 이 앱의 다리(새·옛 이름)에 옛 인자, 또는 ② 옛 이름 다리에 지금 인자.
fn old_bridge_url(command: &str, args: &[&str], bridge: &std::path::Path, service: &str) -> Option<String> {
    if !our_bridge(command, bridge) {
        return None;
    }
    legacy_bridge_url(args, service).or_else(|| if same_program(command, bridge) { None } else { current_bridge_url(args, service) })
}

/// 4단계 이전 판이 쓴 다리 인자 그대로인가 → 그 주소. `--url <우리 주소> --keyring-service <서비스> --keyring-account mcp-token --token-env MDSTUDIO_MCP_TOKEN`.
fn legacy_bridge_url(args: &[&str], service: &str) -> Option<String> {
    match args {
        ["--url", url, "--keyring-service", s, "--keyring-account", a, "--token-env", env]
            if our_url(url) && *s == service && *a == TOKEN_ACCOUNT && *env == connect::TOKEN_ENV =>
        {
            Some(url.to_string())
        }
        _ => None,
    }
}

/// JSON `mcpServers.mdstudio` 가 옛 판이 쓴 다리 항목인가. 키는 `command`·`args`(Claude Code 가 붙이는 `type: "stdio"`·빈 `env`
/// 는 괜찮다)만, 명령·인자는 [`old_bridge_url`].
fn legacy_json_entry(root: &serde_json::Value, bridge: &std::path::Path, service: &str) -> Option<OldEntry> {
    let entry = root.get("mcpServers")?.get(connect::SERVER_NAME)?.as_object()?;
    let keys_ok = entry.iter().all(|(k, v)| match k.as_str() {
        "command" | "args" => true,
        "type" => v.as_str() == Some("stdio"),
        "env" => v.as_object().is_some_and(|m| m.is_empty()),
        _ => false,
    });
    if !keys_ok {
        return None;
    }
    let command = entry.get("command")?.as_str()?;
    let args: Vec<&str> = entry.get("args")?.as_array()?.iter().map(|v| v.as_str()).collect::<Option<_>>()?;
    let url = old_bridge_url(command, &args, bridge, service)?;
    Some(OldEntry { url, command: command.to_string(), args: args.iter().map(|a| a.to_string()).collect() })
}

/// 갱신 결과.
#[derive(Debug, PartialEq)]
pub(crate) enum Upgrade {
    /// 옛 항목이 없다(없음·이미 새 꼴·사용자가 바꾼 항목).
    None,
    /// 새 글.
    Text(String),
}

/// JSON 설정 글(Claude Desktop `claude_desktop_config.json`)의 옛 `mcpServers.mdstudio` 를 새 꼴로. 글을 직접 고친다 — 인자
/// `"--token-env", "MDSTUDIO_MCP_TOKEN"` 두 개를 `"--keyring-only", "--verify-server"` 로(사이 공백·줄 바꿈·들여쓰기·키 차례·BOM 그대로),
/// 명령이 옛 이름 다리면 그 JSON 문자열을 새 다리 경로로. 바꿀 글이 꼭 한 번씩 있어야 하고, 고친 글을 다시 읽어 그 항목의 명령·인자만
/// 바뀌었는지 확인한다(아니면 오류 — 쓰지 않는다).
pub(crate) fn upgrade_json(text: &str, bridge: &std::path::Path, service: &str) -> Result<Upgrade, String> {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let root: serde_json::Value = serde_json::from_str(body).map_err(|e| format!("not valid JSON ({e})"))?;
    let Some(old) = legacy_json_entry(&root, bridge, service) else { return Ok(Upgrade::None) };
    let old_args: Vec<&str> = old.args.iter().map(String::as_str).collect();
    let mut new_text = text.to_string();
    if legacy_bridge_url(&old_args, service).is_some() {
        // `"--token-env"` <공백> `,` <공백> `"MDSTUDIO_MCP_TOKEN"` 자리(JSON 문자열 안의 따옴표는 이스케이프돼 이 꼴과 겹치지 않는다)
        let head = "\"--token-env\"";
        let tail = format!("\"{}\"", connect::TOKEN_ENV);
        let mut hits = Vec::new();
        for (at, _) in new_text.match_indices(head) {
            let after = &new_text[at + head.len()..];
            let gap1 = after.len() - after.trim_start().len();
            let Some(rest) = after[gap1..].strip_prefix(',') else { continue };
            let gap2 = rest.len() - rest.trim_start().len();
            if rest[gap2..].starts_with(&tail) {
                let sep = after[..gap1 + 1 + gap2].to_string();
                hits.push((at, head.len() + sep.len() + tail.len(), sep));
            }
        }
        let [(at, len, sep)] = hits.as_slice() else { return Err(format!("the old arguments appear {} times; left as is", hits.len())) };
        new_text = format!("{}\"--keyring-only\"{sep}\"--verify-server\"{}", &new_text[..*at], &new_text[at + len..]);
    }
    // 옛 이름 다리 → 새 경로(그 명령 JSON 문자열이 글에 꼭 한 번 — 이 앱이 쓴 꼴 그대로일 때만)
    let renamed = !same_program(&old.command, bridge);
    let command = if renamed { bridge.display().to_string() } else { old.command.clone() };
    if renamed {
        let from = serde_json::to_string(&old.command).map_err(|e| e.to_string())?;
        let to = serde_json::to_string(&command).map_err(|e| e.to_string())?;
        let n = new_text.matches(&from).count();
        if n != 1 {
            return Err(format!("the old bridge path appears {n} times; left as is"));
        }
        new_text = new_text.replacen(&from, &to, 1);
    }
    // 확인: 그 항목 명령·인자만 새 꼴이 됐다
    let mut expected = root;
    expected["mcpServers"][connect::SERVER_NAME]["args"] = serde_json::json!(connect::bridge_args(&old.url, service, TOKEN_ACCOUNT));
    expected["mcpServers"][connect::SERVER_NAME]["command"] = serde_json::json!(command);
    let got: serde_json::Value =
        serde_json::from_str(new_text.strip_prefix('\u{feff}').unwrap_or(&new_text)).map_err(|e| format!("the edit broke the JSON ({e})"))?;
    if got != expected {
        return Err("the edit changed more than the entry's command and arguments; left as is".into());
    }
    Ok(Upgrade::Text(new_text))
}

/// Codex `config.toml` 의 옛 `[mcp_servers.mdstudio]`(`url` = 이 앱 주소, `bearer_token_env_var = "MDSTUDIO_MCP_TOKEN"` 두 키만, 또는
/// `command`·`args` 두 키만이고 [`old_bridge_url`] 이 알아보는 옛 이름 다리)를 지금 다리 항목(`command`·`args`)으로. 그 표 안만 고치고
/// 나머지 글·주석·차례는 그대로(`toml_edit`).
pub(crate) fn upgrade_codex(text: &str, bridge: &std::path::Path, service: &str) -> Result<Upgrade, String> {
    let (bom, body) = match text.strip_prefix('\u{feff}') {
        Some(b) => ("\u{feff}", b),
        None => ("", text),
    };
    let mut doc: toml_edit::DocumentMut = body.parse().map_err(|e: toml_edit::TomlError| format!("not valid TOML ({e})"))?;
    let Some(entry) =
        doc.get_mut("mcp_servers").and_then(|t| t.as_table_mut()).and_then(|t| t.get_mut(connect::SERVER_NAME)).and_then(|e| e.as_table_mut())
    else {
        return Ok(Upgrade::None);
    };
    let keys = entry.iter().count();
    // 다리 항목(옛 이름): 명령·인자만 바꾼다
    if let Some(command) = entry.get("command").and_then(|v| v.as_str()) {
        let args: Option<Vec<&str>> = entry.get("args").and_then(|v| v.as_array()).and_then(|a| a.iter().map(|v| v.as_str()).collect());
        let Some(url) = args.filter(|_| keys == 2).and_then(|args| old_bridge_url(command, &args, bridge, service)) else { return Ok(Upgrade::None) };
        entry["command"] = toml_edit::value(bridge.display().to_string());
        let mut new_args = toml_edit::Array::new();
        for a in connect::bridge_args(&url, service, TOKEN_ACCOUNT) {
            new_args.push(a);
        }
        entry["args"] = toml_edit::value(new_args);
        return Ok(Upgrade::Text(format!("{bom}{doc}")));
    }
    let url = entry.get("url").and_then(|v| v.as_str()).map(str::to_string);
    let env = entry.get("bearer_token_env_var").and_then(|v| v.as_str()).map(str::to_string);
    let (Some(url), Some(env)) = (url, env) else { return Ok(Upgrade::None) };
    if keys != 2 || !our_url(&url) || env != connect::TOKEN_ENV {
        return Ok(Upgrade::None);
    }
    entry.remove("url");
    entry.remove("bearer_token_env_var");
    entry["command"] = toml_edit::value(bridge.display().to_string());
    let mut args = toml_edit::Array::new();
    for a in connect::bridge_args(&url, service, TOKEN_ACCOUNT) {
        args.push(a);
    }
    entry["args"] = toml_edit::value(args);
    Ok(Upgrade::Text(format!("{bom}{doc}")))
}

/// Claude Code 사용자 설정(`~/.claude.json`)에 옛 `mcpServers.mdstudio`(사용자 범위)가 있으면 그 항목. 이 파일은 Claude Code 가 늘
/// 고쳐 쓰므로 직접 쓰지 않고 `claude mcp remove/add` 로 바꾼다(수동 [등록]과 같은 길).
pub(crate) fn claude_code_legacy_entry(text: &str, bridge: &std::path::Path, service: &str) -> Option<OldEntry> {
    let root: serde_json::Value = serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(text)).ok()?;
    legacy_json_entry(&root, bridge, service)
}

/// 고칠 설정 파일 자리(시험은 임시 폴더를 준다).
pub(crate) struct RegistrationFiles {
    pub claude_desktop: Option<std::path::PathBuf>,
    pub codex: Option<std::path::PathBuf>,
    pub claude_code: Option<std::path::PathBuf>,
}

impl RegistrationFiles {
    fn from_env() -> Self {
        let env = |k: &str| std::env::var(k).ok();
        let claude_code = std::env::var_os("CLAUDE_CONFIG_DIR")
            .filter(|d| !d.is_empty())
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).filter(|h| !h.is_empty()).map(std::path::PathBuf::from))
            .map(|d| d.join(".claude.json"));
        Self { claude_desktop: connect::claude_desktop_config_path(&env), codex: codex_config_path(), claude_code }
    }
}

/// 파일 하나: 읽어서 고칠 것이 있으면 원자적으로 쓴다(백업 없음). 바꿨으면 참. 없는 파일은 거짓.
fn upgrade_file(path: &std::path::Path, f: impl Fn(&str) -> Result<Upgrade, String>) -> Result<bool, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.to_string()),
    };
    match f(&text)? {
        Upgrade::None => Ok(false),
        Upgrade::Text(new) => lumi_atomic::atomic_write(path, new.as_bytes()).map(|()| true).map_err(|e| e.to_string()),
    }
}

/// 옛 등록을 찾아 바꾼다(배경 스레드). 바꾼 곳 이름들. `claude_code` = Claude Code 다시 등록(옛 항목 → 결과).
pub(crate) fn upgrade_registrations(
    files: &RegistrationFiles,
    bridge: &std::path::Path,
    service: &str,
    claude_code: &dyn Fn(&OldEntry) -> Result<(), String>,
) -> Vec<&'static str> {
    let mut done = Vec::new();
    if let Some(p) = &files.claude_desktop {
        match upgrade_file(p, |t| upgrade_json(t, bridge, service)) {
            Ok(true) => done.push("Claude Desktop"),
            Ok(false) => {}
            Err(e) => log::warn!("옛 MCP 등록 갱신 실패(Claude Desktop, {}): {e}", p.display()),
        }
    }
    if let Some(p) = &files.codex {
        match upgrade_file(p, |t| upgrade_codex(t, bridge, service)) {
            Ok(true) => done.push("Codex"),
            Ok(false) => {}
            Err(e) => log::warn!("옛 MCP 등록 갱신 실패(Codex, {}): {e}", p.display()),
        }
    }
    if let Some(p) = &files.claude_code
        && let Some(old) = std::fs::read_to_string(p).ok().and_then(|t| claude_code_legacy_entry(&t, bridge, service))
    {
        match claude_code(&old) {
            Ok(()) => done.push("Claude Code"),
            Err(e) => log::warn!("옛 MCP 등록 갱신 실패(Claude Code): {e}"),
        }
    }
    done
}

/// 앱 시작 때 한 번(`mcp_ui::register_handlers`): 옛 등록을 배경에서 조용히 새 꼴로 바꾼다. 다리가 이 실행 파일 옆에 없으면(개발 빌드
/// 등) 하지 않는다 — 새 인자를 아는 다리를 가리킬 때만 바꾼다. 시험·디버그·격리 실행에서는 돌지 않는다(사용자 설정 파일을 건드리지 않게,
/// `package::dev_or_isolated_run`).
pub(crate) fn upgrade_old_registrations(cx: &mut App) {
    if cfg!(test) || crate::package::dev_or_isolated_run() || !crate::package::desktop_integration() {
        return;
    }
    let bridge = bridge_path();
    if !bridge.is_file() {
        return;
    }
    let service = crate::ext::secrets::service();
    cx.background_spawn(async move {
        let files = RegistrationFiles::from_env();
        let claude_code = |old: &OldEntry| {
            let claude = find_program("claude").ok_or("claude is not on PATH")?;
            // 새 등록이 실패하면 지운 옛 항목(명령·인자를 안다 — 옛 꼴 그대로일 때만 여기 온다)을 되돌려 넣는다(docs/93 재점검 6)
            claude_code_replace(&|args| claude_run(&claude, args), &bridge, &old.url, &service, Some((old.command.clone(), old.args.clone())))
        };
        let done = upgrade_registrations(&files, &bridge, &service, &claude_code);
        if !done.is_empty() {
            log::info!("옛 MCP 등록을 새 꼴(다리 --keyring-only --verify-server)로 바꿈: {}", done.join(", "));
            // 옛 Codex 등록이 읽던 평문 토큰 환경 변수는 더 쓰지 않는다(Codex [등록]과 같은 규칙)
            if done.contains(&"Codex") {
                remove_legacy_token_env();
            }
        }
    })
    .detach();
}

/// [등록] 버튼 하나: (시험 선택자, 처리기).
type RegisterButton = (&'static str, fn(&mut Window, &mut App));

/// 앱마다의 [등록] 버튼(Claude Desktop · Claude Code · Codex · Gemini CLI 차례). 패키지(스토어) 판은 없다 — [복사]만 남는다
/// ([`crate::package::desktop_integration`]). Gemini CLI 는 어느 판에도 [등록]이 없다(설정 조각 [복사]만).
fn register_buttons() -> [Option<RegisterButton>; 4] {
    if !crate::package::desktop_integration() {
        return [None; 4];
    }
    [
        Some(("mdsys-mcp-claude-desktop", register_claude_desktop)),
        Some(("mdsys-mcp-register-0", register_claude_code)),
        Some(("mdsys-mcp-register-2", register_codex)),
        None,
    ]
}

/// 설정 「MCP」 쪽 아래 「연결」 칸들. 상태 없는 그리기(보인 토큰만 전역).
///
/// ```text
/// 토큰          abcd••••••••wxyz
///                                  [보기] [새로 만들기]      ← 아랫줄 오른쪽
/// AI 앱 연결    Claude Desktop     [복사] [등록]             ← 앱마다 한 줄([등록]은 패키지 밖 실행만)
///               Claude Code        [복사] [등록]
///               Codex              [복사] [등록]
///               Gemini CLI         [복사]
/// ```
pub(crate) fn rows(cx: &App) -> Div {
    let tok = shown(cx);
    let peek = cx.try_global::<Peek>().and_then(|p| p.text.clone());
    let tok_text = tok.clone().or(peek).unwrap_or_else(|| "••••••••••••••••".into());
    let mono = cx.theme().mono_font_family.clone();
    let small = |id: &'static str, label: String| Button::new(id).debug_selector(move || id.to_string()).small().outline().label(label);
    let token_buttons = h_flex()
        .w_full()
        .justify_end()
        .gap_2()
        .child(small("mdsys-mcp-token-show", if tok.is_some() { t!("mdsys.mcp.token_hide") } else { t!("mdsys.mcp.token_show") }).on_click(|_, window, cx| {
            if shown(cx).is_some() {
                cx.set_global(Shown(None));
            } else {
                match token() {
                    Ok(t) => {
                        cx.set_global(Peek { loaded: true, text: Some(masked(&t)) });
                        cx.set_global(Shown(Some(t)));
                    }
                    Err(e) => window.push_notification(Notification::error(t!("mdsys.mcp.token_failed", error = e)), cx),
                }
            }
            window.refresh();
        }))
        .child(small("mdsys-mcp-token-new", t!("mdsys.mcp.token_new")).on_click(|_, window, cx| regenerate(window, cx)));
    // 앱 한 줄: 이름(라벨 자리) · 오른쪽 끝에 [복사] [등록]([등록]은 패키지 밖 실행만 — [`register_buttons`])
    let app_row = |name: String, copy_id: &'static str, on_copy: fn(&mut Window, &mut App), register: Option<RegisterButton>| {
        dialog_kit::field_row(
            name,
            LabelWidth::Long,
            h_flex()
                .w_full()
                .justify_end()
                .gap_2()
                .child(small(copy_id, t!("mdsys.mcp.copy")).on_click(move |_, window, cx| on_copy(window, cx)))
                .children(register.map(|(reg_id, on_register)| small(reg_id, t!("mdsys.mcp.register")).on_click(move |_, window, cx| on_register(window, cx)))),
            cx,
        )
    };
    // 「AI 앱 연결」은 따로 묶음(2026-11-13 사용자: 토큰 줄과 한 묶음이라 어수선했다)
    let register = register_buttons();
    let apps = v_flex()
        .w_full()
        .gap(dialog_kit::row_gap(cx))
        .child(dialog_kit::group(t!("mdsys.mcp.apps"), cx))
        .child(app_row(t!("mdsys.mcp.app_desktop"), "mdsys-mcp-copy-desktop", copy_claude_desktop, register[0]))
        .child(app_row(t!("mdsys.mcp.app_claude_code"), "mdsys-mcp-copy-0", |w, cx| copy(0, w, cx), register[1]))
        .child(app_row(t!("mdsys.mcp.app_codex"), "mdsys-mcp-copy-2", |w, cx| copy(2, w, cx), register[2]))
        .child(app_row(t!("mdsys.mcp.app_gemini"), "mdsys-mcp-copy-1", |w, cx| copy(1, w, cx), register[3]));
    v_flex()
        .gap(dialog_kit::row_gap(cx))
        .child(dialog_kit::group(t!("mdsys.mcp.section"), cx))
        .child(dialog_kit::field_row(
            t!("mdsys.mcp.token"),
            LabelWidth::Long,
            div().w_full().min_w_0().overflow_hidden().font_family(mono).text_ellipsis().child(tok_text),
            cx,
        ))
        .child(token_buttons)
        .child(apps)
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn token_shows_only_its_ends() {
        assert_eq!(masked("abcdefghijklmnopqrstuvwxyz0123456789"), "abcd••••••••6789");
        assert_eq!(masked("short"), "••••••••••••••••");
    }

    /// docs/93 「토큰 평문」: 물려받은 옛 토큰 환경 변수는 시작할 때 이 프로세스에서 지워진다(자식이 물려받지 않는다).
    #[test]
    fn inherited_token_env_is_removed_from_this_process() {
        // SAFETY: 이 시험만 쓰는 이름이다(다른 시험은 이 변수를 읽지 않는다).
        unsafe { std::env::set_var(connect::TOKEN_ENV, "secret-from-setx") };
        scrub_inherited_token_env();
        assert!(std::env::var_os(connect::TOKEN_ENV).is_none());
        scrub_inherited_token_env();
    }

    #[test]
    fn codex_config_gets_the_server_and_keeps_the_rest() {
        let url = "http://127.0.0.1:7710/mcp";
        let bridge = r"C:\Program Files\MDStudio\MDStudio.MCP.exe";
        let fresh = merge_codex(None, bridge, url, "MDStudio").unwrap();
        let doc: toml_edit::DocumentMut = fresh.parse().unwrap();
        let entry = &doc["mcp_servers"]["mdstudio"];
        assert_eq!(entry["command"].as_str(), Some(bridge), "{fresh}");
        let args: Vec<&str> = entry["args"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
        assert_eq!(args, connect::bridge_args(url, "MDStudio", TOKEN_ACCOUNT).iter().map(String::as_str).collect::<Vec<_>>());
        // 토큰·환경 변수 이름이 설정 파일에 없다(docs/93 「토큰 평문」)
        assert!(!fresh.contains("bearer_token_env_var") && !fresh.contains(connect::TOKEN_ENV), "{fresh}");
        let old = "model = \"gpt\"\n\n[mcp_servers.other]\nurl = \"http://x\"\n\n[mcp_servers.mdstudio]\nurl = \"http://old\"\nbearer_token_env_var = \"MDSTUDIO_MCP_TOKEN\"\n";
        let merged = merge_codex(Some(old), bridge, url, "MDStudio").unwrap();
        assert!(merged.contains("model = \"gpt\"") && merged.contains("[mcp_servers.other]") && !merged.contains("http://old") && !merged.contains("bearer_token_env_var"), "{merged}");
        assert_eq!(merged.matches("[mcp_servers.mdstudio]").count(), 1);
        assert!(merge_codex(Some("not = [toml"), bridge, url, "MDStudio").is_err());
    }

    const OLD_ARGS: &str = r#"["--url", "http://127.0.0.1:7710/mcp", "--keyring-service", "MDStudio", "--keyring-account", "mcp-token", "--token-env", "MDSTUDIO_MCP_TOKEN"]"#;
    const OLD_PAIR: &str = r#""--token-env", "MDSTUDIO_MCP_TOKEN""#;
    const NEW_PAIR: &str = r#""--keyring-only", "--verify-server""#;

    fn bridge() -> std::path::PathBuf {
        std::path::PathBuf::from(if cfg!(windows) { r"C:\Program Files\MDStudio\MDStudio.MCP.exe" } else { "/opt/mdstudio/MDStudio.MCP" })
    }

    /// 이름을 바꾸기 전 판의 다리(같은 폴더의 옛 이름).
    fn old_name_bridge() -> std::path::PathBuf {
        bridge().with_file_name(crate::package::legacy_bridge_file_name())
    }

    fn json_str(s: &str) -> String {
        serde_json::to_string(s).unwrap()
    }

    /// docs/93 4단계 후속: 옛 판이 쓴 Claude Desktop 항목만 새 꼴로 — 서식(들여쓰기·키 차례·BOM)·다른 서버는 그대로.
    #[test]
    fn old_claude_desktop_entry_is_upgraded_in_place() {
        let b = bridge();
        let cmd = json_str(&b.display().to_string());
        let old = format!(
            "\u{feff}{{\n    \"theme\": \"dark\",\n    \"mcpServers\": {{\n        \"zeta\": {{ \"command\": \"x\", \"args\": [\"--token-env\", \"OTHER\"] }},\n        \"mdstudio\": {{\n            \"command\": {cmd},\n            \"args\": {OLD_ARGS}\n        }}\n    }}\n}}\n"
        );
        let Upgrade::Text(new) = upgrade_json(&old, &b, "MDStudio").unwrap() else { panic!("바꿔야 한다") };
        // 바뀐 것은 인자 두 개뿐(글 그대로 비교)
        assert_eq!(new, old.replace(OLD_PAIR, NEW_PAIR));
        assert!(new.starts_with('\u{feff}') && new.contains(r#""--token-env", "OTHER""#));
        let v: serde_json::Value = serde_json::from_str(new.trim_start_matches('\u{feff}')).unwrap();
        let args: Vec<String> = serde_json::from_value(v["mcpServers"]["mdstudio"]["args"].clone()).unwrap();
        assert_eq!(args, connect::bridge_args("http://127.0.0.1:7710/mcp", "MDStudio", TOKEN_ACCOUNT));
        // 이미 새 꼴이면 그대로
        assert_eq!(upgrade_json(&new, &b, "MDStudio").unwrap(), Upgrade::None);
        // 줄 바꿈으로 나뉜 배열도(사이 공백 그대로)
        let multi = old.replace(OLD_PAIR, "\"--token-env\",\n                \"MDSTUDIO_MCP_TOKEN\"");
        let Upgrade::Text(m) = upgrade_json(&multi, &b, "MDStudio").unwrap() else { panic!() };
        assert!(m.contains("\"--keyring-only\",\n                \"--verify-server\""), "{m}");
    }

    /// 사용자가 손댄 항목·다른 다리·다른 서비스·다른 주소·우리 것이 아닌 항목은 건드리지 않는다. 깨진 파일은 오류(쓰지 않음).
    #[test]
    fn touched_or_foreign_entries_are_left_alone() {
        let b = bridge();
        let cmd = json_str(&b.display().to_string());
        let entry = |command: &str, args: &str, extra: &str| format!(r#"{{"mcpServers":{{"mdstudio":{{"command":{command},"args":{args}{extra}}}}}}}"#);
        let cases = [
            entry(&json_str("C:/other/lumi-mcp-bridge.exe"), OLD_ARGS, ""),
            entry(&cmd, &OLD_ARGS.replace("MDStudio", "Other"), ""),
            entry(&cmd, &OLD_ARGS.replace("127.0.0.1:7710", "10.0.0.5:7710"), ""),
            entry(&cmd, &OLD_ARGS.replace(OLD_PAIR, &format!("{OLD_PAIR}, \"--extra\"")), ""),
            entry(&cmd, OLD_ARGS, r#","env":{"A":"1"}"#),
            entry(&cmd, OLD_ARGS, r#","disabled":true"#),
            format!(r#"{{"mcpServers":{{"other":{{"command":{cmd},"args":{OLD_ARGS}}}}}}}"#),
            "{}".to_string(),
        ];
        for c in &cases {
            assert_eq!(upgrade_json(c, &b, "MDStudio").unwrap(), Upgrade::None, "{c}");
        }
        assert!(upgrade_json("{ broken", &b, "MDStudio").is_err());
        // 같은 인자 짝이 다른 항목에도 있으면(모호) 고치지 않는다
        let twice = format!(r#"{{"mcpServers":{{"mdstudio":{{"command":{cmd},"args":{OLD_ARGS}}},"copy":{{"command":"y","args":{OLD_ARGS}}}}}}}"#);
        assert!(upgrade_json(&twice, &b, "MDStudio").is_err());
        // Claude Code 꼴(type·빈 env)은 우리 것으로 본다
        let cc = entry(&cmd, OLD_ARGS, r#","type":"stdio","env":{}"#);
        assert_eq!(claude_code_legacy_entry(&cc, &b, "MDStudio").map(|o| o.url).as_deref(), Some("http://127.0.0.1:7710/mcp"));
        assert_eq!(claude_code_legacy_entry(&entry(&cmd, OLD_ARGS, r#","type":"http""#), &b, "MDStudio"), None);
        // 다른 폴더의 옛 이름 다리·새 이름 다리에 지금 인자(이미 새 꼴)는 그대로
        let new_args = serde_json::to_string(&connect::bridge_args("http://127.0.0.1:7710/mcp", "MDStudio", TOKEN_ACCOUNT)).unwrap();
        assert_eq!(upgrade_json(&entry(&json_str("C:/other/lumi-mcp-bridge.exe"), &new_args, ""), &b, "MDStudio").unwrap(), Upgrade::None);
        assert_eq!(upgrade_json(&entry(&cmd, &new_args, ""), &b, "MDStudio").unwrap(), Upgrade::None);
        // 옛 이름 다리라도 사용자가 손댄 항목(키 더함)은 그대로
        let old_cmd = json_str(&old_name_bridge().display().to_string());
        assert_eq!(upgrade_json(&entry(&old_cmd, &new_args, r#","env":{"A":"1"}"#), &b, "MDStudio").unwrap(), Upgrade::None);
    }

    #[test]
    fn old_codex_entry_becomes_a_bridge_entry() {
        let b = bridge();
        let old = "# 내 설정\nmodel = \"gpt\"\n\n[mcp_servers.other]\nurl = \"http://x\"\n\n[mcp_servers.mdstudio]\nurl = \"http://127.0.0.1:7711/mcp\"\nbearer_token_env_var = \"MDSTUDIO_MCP_TOKEN\"\n\n[profiles.a]\nmodel = \"o\"\n";
        let Upgrade::Text(new) = upgrade_codex(old, &b, "MDStudio").unwrap() else { panic!("바꿔야 한다") };
        assert!(new.starts_with("# 내 설정\nmodel = \"gpt\"\n\n[mcp_servers.other]\nurl = \"http://x\"\n\n[mcp_servers.mdstudio]\n"), "{new}");
        assert!(new.ends_with("[profiles.a]\nmodel = \"o\"\n"), "{new}");
        let doc: toml_edit::DocumentMut = new.parse().unwrap();
        let e = &doc["mcp_servers"]["mdstudio"];
        assert_eq!(e["command"].as_str(), Some(b.display().to_string().as_str()));
        let args: Vec<&str> = e["args"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
        assert_eq!(args, connect::bridge_args("http://127.0.0.1:7711/mcp", "MDStudio", TOKEN_ACCOUNT).iter().map(String::as_str).collect::<Vec<_>>());
        assert!(e.get("url").is_none() && !new.contains("bearer_token_env_var"));
        assert_eq!(upgrade_codex(&new, &b, "MDStudio").unwrap(), Upgrade::None, "다시 돌려도 그대로");
        // 손댄 항목(키 더함·다른 변수·다른 주소)은 그대로
        for touched in [
            old.replace("bearer_token_env_var = \"MDSTUDIO_MCP_TOKEN\"\n", "bearer_token_env_var = \"MDSTUDIO_MCP_TOKEN\"\nenabled = false\n"),
            old.replace("\"MDSTUDIO_MCP_TOKEN\"", "\"MY_TOKEN\""),
            old.replace("http://127.0.0.1:7711/mcp", "http://example.com:7711/mcp"),
        ] {
            assert_eq!(upgrade_codex(&touched, &b, "MDStudio").unwrap(), Upgrade::None, "{touched}");
        }
        assert!(upgrade_codex("not = [toml", &b, "MDStudio").is_err());
    }

    /// docs/93 재점검 6: Claude Code 옛 등록 갱신은 `remove` 뒤 `add` — `add` 가 실패하면 등록이 사라진 채 남았다. 옛 인자를 알면
    /// 그것으로 되돌려 넣는다(되돌린 인자는 옛 꼴 그대로 — 다음 시작 때 다시 갱신 대상으로 잡힌다). 되돌리기까지 실패하면 그 사실이
    /// 오류에 담긴다. 수동 등록(`restore` 없음)은 되돌리지 않는다. 성공하면 `remove`·`add` 두 번만 부른다.
    #[test]
    fn claude_code_upgrade_restores_the_old_entry_when_add_fails() {
        let b = bridge();
        let url = "http://127.0.0.1:7710/mcp";
        let old = legacy_bridge_args(url, "MDStudio");
        let old_ref: Vec<&str> = old.iter().map(String::as_str).collect();
        assert_eq!(legacy_bridge_url(&old_ref, "MDStudio").as_deref(), Some(url), "되돌리는 인자는 옛 꼴로 다시 알아본다");
        let calls = std::cell::RefCell::new(Vec::<Vec<String>>::new());
        // `fail` 번째 `add` 까지 실패(0 = 모두 성공)
        let runner = |fail: usize| {
            let calls = &calls;
            move |args: &[String]| -> Result<(), String> {
                calls.borrow_mut().push(args.to_vec());
                let adds = calls.borrow().iter().filter(|a| a[1] == "add").count();
                if args[1] == "add" && adds <= fail { Err(format!("add failed #{adds}")) } else { Ok(()) }
            }
        };
        let is_new = |a: &Vec<String>| a[1] == "add" && a.iter().any(|x| x == "--verify-server") && !a.iter().any(|x| x == "--token-env");
        let old_cmd = old_name_bridge().display().to_string();
        let restore = Some((old_cmd.clone(), old.clone()));
        // 되돌릴 때는 지우기 전 명령(옛 이름 다리) 그대로
        let is_old = |a: &Vec<String>| a[1] == "add" && a.ends_with(&old) && a[6] == old_cmd;
        // ① 성공: remove → add(새 꼴)
        assert_eq!(claude_code_replace(&runner(0), &b, url, "MDStudio", restore.clone()), Ok(()));
        let got = calls.take();
        assert!(got.len() == 2 && got[0][1] == "remove" && is_new(&got[1]), "{got:?}");
        // ② 새 등록 실패 → 옛 인자로 되돌려 넣는다(결과는 오류, 되돌렸다고 적는다)
        let e = claude_code_replace(&runner(1), &b, url, "MDStudio", restore.clone()).unwrap_err();
        assert!(e.contains("add failed #1") && e.contains("restored"), "{e}");
        let got = calls.take();
        assert!(got.len() == 3 && got[0][1] == "remove" && is_new(&got[1]) && is_old(&got[2]), "{got:?}");
        // ③ 되돌리기도 실패 → 두 실패가 모두 오류에 담긴다
        let e = claude_code_replace(&runner(2), &b, url, "MDStudio", restore.clone()).unwrap_err();
        assert!(e.contains("add failed #1") && e.contains("add failed #2") && e.contains("register again"), "{e}");
        assert_eq!(calls.take().len(), 3);
        // ④ 수동 등록(옛 항목을 모른다): 되돌리지 않는다
        let e = claude_code_replace(&runner(1), &b, url, "MDStudio", None).unwrap_err();
        assert_eq!(e, "add failed #1");
        assert_eq!(calls.take().len(), 2);
        // `localhost` 꼴은 우리 주소로 보지 않는다(다리가 받지 않는다 — 재점검 4)
        assert!(our_url("http://127.0.0.1:7710/mcp") && !our_url("http://localhost:7710/mcp"));
    }

    /// 임시 폴더의 가짜 설정 파일로 끝까지: 옛 항목만 바뀌고, 없는 파일·새 꼴은 그대로, Claude Code 는 CLI 갈래를 부른다.
    #[test]
    fn upgrade_registrations_rewrites_only_old_files() {
        let dir = tempfile::tempdir().unwrap();
        let b = bridge();
        let cmd = json_str(&b.display().to_string());
        let desktop = dir.path().join("claude_desktop_config.json");
        std::fs::write(&desktop, format!("{{\n  \"mcpServers\": {{\n    \"mdstudio\": {{\n      \"command\": {cmd},\n      \"args\": {OLD_ARGS}\n    }}\n  }}\n}}")).unwrap();
        let codex = dir.path().join("config.toml");
        std::fs::write(&codex, "[mcp_servers.mdstudio]\nurl = \"http://127.0.0.1:7710/mcp\"\nbearer_token_env_var = \"MDSTUDIO_MCP_TOKEN\"\n").unwrap();
        let cc = dir.path().join(".claude.json");
        std::fs::write(&cc, format!(r#"{{"numStartups":3,"mcpServers":{{"mdstudio":{{"type":"stdio","command":{cmd},"args":{OLD_ARGS},"env":{{}}}}}}}}"#)).unwrap();
        let cc_before = std::fs::read_to_string(&cc).unwrap();
        let files = RegistrationFiles { claude_desktop: Some(desktop.clone()), codex: Some(codex.clone()), claude_code: Some(cc.clone()) };
        let called = std::cell::RefCell::new(Vec::new());
        let run = |old: &OldEntry| {
            called.borrow_mut().push(old.url.clone());
            Ok(())
        };
        let done = upgrade_registrations(&files, &b, "MDStudio", &run);
        assert_eq!(done, vec!["Claude Desktop", "Codex", "Claude Code"]);
        assert_eq!(*called.borrow(), vec!["http://127.0.0.1:7710/mcp".to_string()]);
        let d = std::fs::read_to_string(&desktop).unwrap();
        assert!(d.contains("--verify-server") && d.contains("--keyring-only") && !d.contains("--token-env") && d.starts_with("{\n  \"mcpServers\""), "{d}");
        assert!(std::fs::read_to_string(&codex).unwrap().contains("--verify-server"));
        assert_eq!(std::fs::read_to_string(&cc).unwrap(), cc_before, "Claude Code 설정 파일은 직접 쓰지 않는다");
        assert!(!dir.path().join("claude_desktop_config.json.bak").exists(), "백업 없음");
        // 두 번째: 바꿀 것 없음(Claude Code 는 CLI 가 고친 뒤라고 치고 새 파일로)
        std::fs::write(&cc, "{}").unwrap();
        called.borrow_mut().clear();
        assert!(upgrade_registrations(&files, &b, "MDStudio", &run).is_empty());
        assert!(called.borrow().is_empty());
        // 없는 파일은 조용히 넘어간다
        let none = RegistrationFiles { claude_desktop: Some(dir.path().join("x.json")), codex: Some(dir.path().join("y.toml")), claude_code: Some(dir.path().join("z.json")) };
        assert!(upgrade_registrations(&none, &b, "MDStudio", &run).is_empty());
    }

    /// 다리 이름 바꿈(`lumi-mcp-bridge.exe` → `MDStudio.MCP.exe`): 같은 폴더의 옛 이름을 부르는 항목은 이 앱 것으로 알아보고 명령을 새
    /// 경로로 바꾼다 — 인자가 지금 꼴이면 명령만, 옛 꼴이면 명령·인자 둘 다. 서식(들여쓰기·BOM·다른 서버)은 그대로.
    #[test]
    fn old_bridge_name_entries_get_the_new_path() {
        let b = bridge();
        let (new_cmd, old_cmd) = (json_str(&b.display().to_string()), json_str(&old_name_bridge().display().to_string()));
        let url = "http://127.0.0.1:7710/mcp";
        let new_args = serde_json::to_string(&connect::bridge_args(url, "MDStudio", TOKEN_ACCOUNT)).unwrap();
        // ① JSON — 지금 인자 + 옛 이름: 명령 글만 바뀐다
        let cur = format!("\u{feff}{{\n  \"mcpServers\": {{\n    \"zeta\": {{ \"command\": \"x\" }},\n    \"mdstudio\": {{\n      \"command\": {old_cmd},\n      \"args\": {new_args}\n    }}\n  }}\n}}\n");
        let Upgrade::Text(t) = upgrade_json(&cur, &b, "MDStudio").unwrap() else { panic!("바꿔야 한다") };
        assert_eq!(t, cur.replace(&old_cmd, &new_cmd));
        assert_eq!(upgrade_json(&t, &b, "MDStudio").unwrap(), Upgrade::None, "다시 돌려도 그대로");
        // ② JSON — 옛 인자 + 옛 이름: 명령·인자 둘 다
        let both = cur.replace(&new_args, OLD_ARGS);
        let Upgrade::Text(t) = upgrade_json(&both, &b, "MDStudio").unwrap() else { panic!("바꿔야 한다") };
        assert_eq!(t, both.replace(&old_cmd, &new_cmd).replace(OLD_PAIR, NEW_PAIR));
        // 옛 경로 글이 두 번 있으면(다른 서버도 같은 다리) 고치지 않는다
        let twice = cur.replace("{ \"command\": \"x\" }", &format!("{{ \"command\": {old_cmd} }}"));
        assert!(upgrade_json(&twice, &b, "MDStudio").is_err());
        // ③ Claude Code 꼴도 알아본다(되돌릴 명령은 옛 경로)
        let cc = format!(r#"{{"mcpServers":{{"mdstudio":{{"type":"stdio","command":{old_cmd},"args":{new_args},"env":{{}}}}}}}}"#);
        let old = claude_code_legacy_entry(&cc, &b, "MDStudio").expect("옛 이름 항목");
        assert_eq!((old.url.as_str(), old.command.clone()), (url, old_name_bridge().display().to_string()));
        assert_eq!(old.args, connect::bridge_args(url, "MDStudio", TOKEN_ACCOUNT));
        // ④ Codex — 다리 항목(옛 이름)은 명령을 새 경로로, 표 밖은 그대로
        let codex = format!(
            "model = \"gpt\"\n\n[mcp_servers.mdstudio]\ncommand = {}\nargs = {}\n\n[profiles.a]\nmodel = \"o\"\n",
            toml_edit::value(old_name_bridge().display().to_string()),
            toml_edit::value(connect::bridge_args(url, "MDStudio", TOKEN_ACCOUNT).into_iter().collect::<toml_edit::Array>())
        );
        let Upgrade::Text(t) = upgrade_codex(&codex, &b, "MDStudio").unwrap() else { panic!("바꿔야 한다: {codex}") };
        let doc: toml_edit::DocumentMut = t.parse().unwrap();
        assert_eq!(doc["mcp_servers"]["mdstudio"]["command"].as_str(), Some(b.display().to_string().as_str()));
        assert!(t.starts_with("model = \"gpt\"\n") && t.ends_with("[profiles.a]\nmodel = \"o\"\n"), "{t}");
        assert_eq!(upgrade_codex(&t, &b, "MDStudio").unwrap(), Upgrade::None, "다시 돌려도 그대로");
        // 다른 폴더·키 더함은 그대로
        let other = codex.replace(
            &toml_edit::value(old_name_bridge().display().to_string()).to_string(),
            &toml_edit::value("C:/other/lumi-mcp-bridge.exe").to_string(),
        );
        assert_ne!(other, codex);
        assert_eq!(upgrade_codex(&other, &b, "MDStudio").unwrap(), Upgrade::None);
        assert_eq!(upgrade_codex(&codex.replace("\n\n[profiles", "\nenabled = false\n\n[profiles"), &b, "MDStudio").unwrap(), Upgrade::None);
    }
}
