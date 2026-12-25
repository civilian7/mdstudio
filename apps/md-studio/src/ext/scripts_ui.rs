//! 플러그인(JS 확장, 원본 `LumiMD.Plugins`·`ScriptManagerForm`)의 **실행 흐름**: 찾기 → 실행 허락 → 비밀값 → 입력 창 → 실행 → 결과 반영.
//! 규칙은 툴킷 독립 `md_studio_scripts`. 화면은 둘로 나뉜다(2026-11-11 재설계 — 예전 오른쪽 도구 창 하나에 목록·편집·출력이 다 있어
//! 난해했다): **플러그인 매니저**(`plugin_manager.rs`: 오른쪽 도구 창 — 목록·켜기·만들기·지우기·실행)와 문서 탭의 **코드 탭**(`tab.rs` + `plugin_bench.rs`: 코드·시험·출력).
//!
//! - **기본 플러그인**(함께 오는 것 = 실행 파일 옆 `resources/plugins`)은 검수된 것으로 보아 묻지 않고 돈다. 업데이트 때 폴더째
//!   바뀌므로 그 파일은 고치거나 지우지 않는다.
//! - **내 플러그인**(`<설정 폴더>/plugins`·설정 `[scripts] folder`)은 처음 실행하거나 파일이 바뀌면 **실행 확인**(이름·할 수 있는 일·접속할 곳·
//!   비밀값, 처음 초점 [취소], Enter 로 허락 안 됨). 코드 창에서 저장한 것은 바뀐 것으로 치지 않는다.
//! - 화면에서는 둘을 나누지 않는다(2026-11-13 사용자 결정, [`visible`]): 기본 플러그인을 고치면 같은 id 의 사본이 내 플러그인 폴더에
//!   생겨 원본을 가리고, 기본 플러그인을 지우면 설정 `[scripts] hidden` 에 적어 숨긴다.
//! - 비밀값은 OS 키 저장소(`MDStudio` / `script:<id>:<이름>`)에만 둔다. 비어 있으면 실행 전에 비밀값 창을 먼저 연다.
//! - 동작에 필수 칸이 있으면 입력 창을 자동으로 짓는다(`md_studio_scripts::form`).
//! - 실행은 열린 문서들의 사본으로 한다. 끝나면 바뀐 문서마다 **한 번의 편집**(Ctrl+Z 한 번), `document.new` 는 새 탭, `document.open` 은
//!   그 파일을 탭으로, `document.save` 는 글을 넣은 뒤 저장. 실패·중지면 문서는 그대로다. 실행 중 사용자가 고친 문서에는 넣지 않는다.
//! - **켜기·끄기**: 끈 플러그인(설정 `[scripts] disabled`)은 실행·AI 에이전트·다른 확장의 `calls`·이벤트 어디서도 돌지 않는다.
//! - 확장끼리 부르기(`calls`): 매니페스트 `calls` 에 적은 `<id>.<동작>` 만, 켜져 있고 실행을 허락한 확장만 넘긴다. 한 단계만.
//! - 바로 실행은 명령 팔레트·단축키 칸(`scripts_slots`), AI 로 만들기는 AI 채팅 `/script`(`scripts_author`), 앱 연결은 `scripts_host`.
//! - 실행 결과는 **바로 문서에 넣는다**. 넣기 전 「바뀔 내용 미리 보기」 창은 없앴다(2026-11-11 사용자 결정 — 잘못되면 실행 취소
//!   한 번으로 되돌린다: 바뀐 문서마다 편집 한 번이다). 매니페스트 `preview`·설정 `[scripts] preview_changes` 는 읽기만 하고 쓰지 않는다.
//! - 결과는 종류마다 알맞은 곳에(2026-11-14, 「결과 보이기」 절): 고침 → 알림 + [되돌리기], 점검(`sc.findings`) → 「점검 결과」 탭
//!   (`findings_panel.rs`), 보고서(`document.new`) → 제목 붙은 새 탭. 메시지 창에는 기록 한 줄만.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Sizable as _, WindowExt as _, button::Button, notification::Notification, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_script::Level;
use lumi_shell::chrome;
use lumi_shell::dialog_kit::{self, DialogWidth, LabelWidth};
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_scripts::{self as scripts, DocOrigin, DocSnapshot, Found, Manifest, NetOptions, Session, Trust, form};

use crate::area::AreaHandle;
use crate::ext::ext_prefs::{ext, update_ext};
use crate::ext::scripts_slots;

gpui_kit::actions!(md_scripts, [OpenScripts, StopScript, RunSelected, SaveFile, EditHeader, InstallPackage]);

/// 실행 중인 플러그인(하나만).
struct ScriptRun {
    control: lumi_script::RunControl,
}
impl Global for ScriptRun {}

/// 메시지 기록(아래 도구 창의 「메시지」 탭 `messages_panel.rs` 이 보인다, 앞의 500줄).
#[derive(Default)]
pub(crate) struct ScriptLog(Vec<(String, Level, String)>);
impl Global for ScriptLog {}

/// 메시지 줄들(시각·수준·글, 오래된 것부터).
pub(crate) fn log_lines(cx: &App) -> Vec<(String, Level, String)> {
    cx.try_global::<ScriptLog>().map(|l| l.0.clone()).unwrap_or_default()
}

/// 메시지를 모두 지운다.
pub(crate) fn clear_log(cx: &mut App) {
    cx.set_global(ScriptLog::default());
}

const LOG_MAX: usize = 500;

pub(crate) fn log(cx: &mut App, level: Level, text: impl Into<String>) {
    let time = chrono::Local::now().format("%H:%M:%S").to_string();
    let text = text.into();
    let g = cx.default_global::<ScriptLog>();
    for line in text.lines() {
        g.0.push((time.clone(), level, line.chars().take(400).collect()));
    }
    let n = g.0.len();
    if n > LOG_MAX {
        g.0.drain(..n - LOG_MAX);
    }
    // 오류는 놓치지 않게 메시지 창을 앞으로 보인다
    if matches!(level, Level::Error) {
        lumi_shell::show_tool(cx, crate::ext::messages_panel::TAB);
    }
}

/// 내가 넣은 스크립트 폴더.
pub(crate) fn folder(cx: &App) -> PathBuf {
    let f = ext(cx).scripts.folder;
    if f.trim().is_empty() { crate::ext::ext_prefs::config_dir(cx).join("plugins") } else { PathBuf::from(f) }
}

/// 플러그인 저장소 폴더(`sc.storage` — `<설정 폴더>/plugin-data/<id>.json`).
pub(crate) fn storage_dir(cx: &App) -> PathBuf {
    crate::ext::ext_prefs::config_dir(cx).join("plugin-data")
}

/// `workspace.*`·`document.open/save` 가 하위 폴더까지 닿을 뿌리: 탐색기의 작업 폴더(겹치면 바깥 것 하나).
/// 작업 폴더 밖 열린 문서의 폴더는 여기 넣지 않는다 — 그 폴더의 파일 + 문서가 가리키는 경로만 닿도록 모듈이 실행 전 문서 글로 범위를
/// 만든다(`Session::doc_scopes`, 2026-11-15 보안 점검 M5 후속: 다운로드 폴더의 문서 하나로 다운로드 폴더 하위 전체가 열리지 않게).
/// 드라이브 뿌리·홈 폴더·홈의 윗 폴더는 **겹침을 가리기 전에** 뺀다(뺀 뒤에 가리면 `C:\` 하나가 작업 폴더 `C:\proj` 를 가려 둘 다
/// 잃는다). 모듈도 같은 검사를 한 번 더 한다(`workspace::usable_root`).
fn workspace_roots(cx: &App) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = cx
        .try_global::<crate::explorer::ExplorerHandle>()
        .and_then(|e| e.0.upgrade())
        .map(|p| p.read(cx).roots().to_vec())
        .unwrap_or_default();
    let home = scripts::workspace::home_dir();
    roots.retain(|r| scripts::workspace::usable_root(r, home.as_deref()));
    let mut out: Vec<PathBuf> = Vec::new();
    for r in roots {
        if !out.iter().any(|o| r.starts_with(o)) {
            out.retain(|o| !o.starts_with(&r));
            out.push(r);
        }
    }
    out
}

/// 확장 길이 접두사(verbatim `\\?\`)를 뗀 드라이브 경로(UNC 꼴은 그대로).
fn plain_path(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy().to_string();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => p,
    }
}

/// 함께 오는 스크립트 폴더(배포본 `<exe>/resources/plugins`, 개발 중에는 소스 폴더).
pub(crate) fn builtin_folder() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(dir) = TEST_BUILTIN.with(|t| t.borrow().clone()) {
        return Some(dir);
    }
    // 소스 폴더는 **디버그 빌드에서만** 쓴다 — 기본 플러그인은 묻지 않고 실행되므로, 배포본이 빌드한 PC 의 경로를 믿으면 안 된다
    // (경로 규칙은 한 곳 `resources::dir`)
    crate::resources::dir(crate::resources::Kind::Plugins)
}

#[cfg(test)]
thread_local! {
    /// 시험: 기본 플러그인 폴더를 이 스레드에서만 임시 폴더로 바꾼다(예제 파일 이름·개수에 기대지 않게).
    static TEST_BUILTIN: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// 시험: 이 스레드의 기본 플러그인 폴더를 바꾼다(`None` = 원래대로).
#[cfg(test)]
pub(crate) fn set_builtin_folder_for_test(dir: Option<PathBuf>) {
    TEST_BUILTIN.with(|t| *t.borrow_mut() = dir);
}

/// 목록 한 줄.
#[derive(Clone)]
pub(crate) struct Entry {
    pub found: Found,
    /// 기본 플러그인 폴더의 것(검수된 것 — 묻지 않고 돈다, 파일은 고치거나 지우지 않는다).
    pub builtin: bool,
    /// 같은 id 의 기본 플러그인을 가리는 내 플러그인(기본 플러그인을 [편집]·이름 바꾸기 해서 만든 사본). 지우면 원본이 다시 보인다.
    pub shadows: bool,
}

impl Entry {
    fn id(&self) -> Option<&str> {
        self.found.manifest.as_ref().ok().map(|m| m.id.as_str())
    }
}

/// 두 폴더를 읽은 그대로(가린 것·숨긴 것 포함 — 새 id 를 고를 때 겹치지 않게).
pub(crate) fn discover_raw(cx: &App) -> Vec<Entry> {
    let mut out: Vec<Entry> =
        builtin_folder().map(|d| scripts::discover(&d)).unwrap_or_default().into_iter().map(|found| Entry { found, builtin: true, shadows: false }).collect();
    out.extend(scripts::discover(&folder(cx)).into_iter().map(|found| Entry { found, builtin: false, shadows: false }));
    out
}

/// 보이는 플러그인(매니저 목록·팔레트 칸·이벤트·AI 가 모두 이것을 쓴다): [`visible`].
pub(crate) fn discover_all(cx: &App) -> Vec<Entry> {
    visible(discover_raw(cx), &ext(cx).scripts.hidden)
}

/// 목록 규칙(2026-11-13 사용자 결정 — 화면에서는 기본/내 플러그인을 나누지 않는다):
/// - 같은 id 의 내 플러그인이 있으면 기본 플러그인은 빠진다(**사본이 원본을 가린다**). 그 내 플러그인은 `shadows`.
/// - 숨긴 기본 플러그인(설정 `[scripts] hidden`, 대소문자 무시)은 빠진다. 사본이 있으면 사본은 그대로 보인다.
pub(crate) fn visible(all: Vec<Entry>, hidden: &[String]) -> Vec<Entry> {
    let mine: Vec<String> = all.iter().filter(|e| !e.builtin).filter_map(|e| e.id().map(scripts::id_key)).collect();
    let builtin: Vec<String> = all.iter().filter(|e| e.builtin).filter_map(|e| e.id().map(scripts::id_key)).collect();
    all.into_iter()
        .filter_map(|mut e| {
            let id = e.id().map(scripts::id_key);
            if e.builtin {
                let gone = id.as_ref().is_some_and(|id| mine.contains(id) || hidden.iter().any(|h| scripts::id_key(h) == **id));
                return (!gone).then_some(e);
            }
            e.shadows = id.is_some_and(|id| builtin.contains(&id));
            Some(e)
        })
        .collect()
}

/// 숨긴 기본 플러그인 수(지금 기본 플러그인 폴더에 있고 사본이 가리지 않는 것만 — ⋯ 메뉴 「다시 보이기」를 보일지).
pub(crate) fn hidden_count(cx: &App) -> usize {
    let hidden = ext(cx).scripts.hidden;
    let raw = discover_raw(cx);
    let mine: Vec<String> = raw.iter().filter(|e| !e.builtin).filter_map(|e| e.id().map(scripts::id_key)).collect();
    raw.iter().filter(|e| e.builtin).filter_map(|e| e.id().map(scripts::id_key)).filter(|id| !mine.contains(id) && hidden.iter().any(|h| scripts::id_key(h) == **id)).count()
}

/// 기본 플러그인을 숨긴다(「삭제」 — 파일은 그대로).
pub(crate) fn hide_builtin(id: &str, cx: &mut App) {
    let id = scripts::id_key(id);
    let key = id.clone();
    update_ext(cx, move |e| {
        if !e.scripts.hidden.iter().any(|h| scripts::id_key(h) == key) {
            e.scripts.hidden.push(key.clone());
        }
    });
    log(cx, Level::Info, t!("plugmgr.hidden_log", id = id));
    scripts_slots::refresh(cx);
}

/// 숨긴 기본 플러그인을 모두 다시 보인다(지금 기본 플러그인 폴더에 있는 것만 지운다 — 모르는 id 는 그대로 둔다).
pub(crate) fn unhide_builtins(cx: &mut App) {
    let present: Vec<String> = discover_raw(cx).iter().filter(|e| e.builtin).filter_map(|e| e.id().map(scripts::id_key)).collect();
    update_ext(cx, move |e| e.scripts.hidden.retain(|h| !present.contains(&scripts::id_key(h))));
    scripts_slots::refresh(cx);
}

pub(crate) fn running(cx: &App) -> bool {
    cx.try_global::<ScriptRun>().is_some()
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    // 플러그인 매니저 열기: 메뉴에는 두지 않고 **왼쪽 활동 바 단추**(`ext::register`)·명령 팔레트로(2026-11-11 사용자 결정 — 「플러그인」 메뉴 제거)
    reg.register(ActionSpec::new("tools.scripts", OpenScripts).icon(gpui_kit::assets::IconName::SquareTerminal))?;
    // 코드 탭 도구 줄의 [실행](F5): 지금 탭이 플러그인 코드 탭일 때 — 탭이 `RunSelected` 를 받아 실행한다(`tab.rs`)
    reg.register(
        ActionSpec::new("plugin.run", RunSelected)
            .icon(gpui_kit::assets::IconName::Play)
            .hidden_in_palette()
            .enabled_when(|cx| !running(cx) && crate::area::active_is_plugin(cx)),
    )?;
    // 코드 탭 도구 줄의 [플러그인 정보]: 머리 주석(이름·그룹·권한 …)을 양식으로 고친다(`plugin_header.rs`)
    reg.register(ActionSpec::new("plugin.info", EditHeader).icon(gpui_kit::assets::IconName::ListChecks).hidden_in_palette().enabled_when(crate::area::active_is_plugin))?;
    // 플러그인 묶음(.lumiplugin) 설치: 메뉴에는 두지 않고 매니저 위 도구 줄 [설치...]·명령 팔레트로(플러그인 진입점 규칙과 같다)
    reg.register(ActionSpec::new("plugin.install", InstallPackage).icon(gpui_kit::assets::IconName::Download))?;
    reg.register(ActionSpec::new("tools.script_stop", StopScript).icon(gpui_kit::assets::IconName::CircleStop).enabled_when(running))
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &OpenScripts, cx| crate::with_window(cx, open));
    cx.on_action(|_: &StopScript, cx| stop(cx));
    cx.on_action(|_: &InstallPackage, cx| crate::with_window(cx, crate::ext::plugin_package::pick_and_install));
    // 창 안 단축키(F5 실행, Ctrl+S 저장) — 창 문맥에만
    cx.bind_keys([
        KeyBinding::new("f5", RunSelected, Some("MdScripts")),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-s" } else { "ctrl-s" }, SaveFile, Some("MdScripts")),
    ]);
}


/// 지금 열린 스크립트 도구 창(`tools.scripts` 가 목록을 새로 읽게).

/// 꺼 둔 플러그인인가 — **늘 아니다**. 켜고 끄는 스위치를 없앴으므로(2026-11-11 사용자 결정) 예전에 꺼 둔 목록
/// (`[scripts] disabled`)도 따르지 않는다: 따르면 다시 켤 길이 없는 플러그인이 생긴다. 쓰지 않을 플러그인은 지운다.
pub(crate) fn is_disabled(_id: &str, _cx: &App) -> bool {
    false
}

/// 실행을 허락한 확장인가(함께 오는 것 또는 지문이 맞는 것) — 꺼진 것은 아니다.
pub(crate) fn runnable(e: &Entry, m: &Manifest, cx: &App) -> bool {
    !is_disabled(&m.id, cx)
        && (e.builtin || scripts::fingerprint(&e.found.dir).map(|sha| scripts::trust_state(&ext(cx).scripts.trusted, &m.id, &sha) == Trust::Trusted).unwrap_or(false))
}

/// `calls` 에 적힌 다른 확장들 가운데 실제로 부를 수 있는 것(켜져 있고 실행을 허락한 것, id 마다 하나).
fn callable_peers(manifest: &Manifest, cx: &App) -> Vec<(Entry, Manifest)> {
    let mut out: Vec<(Entry, Manifest)> = Vec::new();
    let all = discover_all(cx);
    for call in &manifest.calls {
        let Some((id, _)) = call.split_once('.') else { continue };
        let id = scripts::id_key(id);
        if id == manifest.id || out.iter().any(|(_, m)| m.id == id) {
            continue;
        }
        let Some((e, m)) = all.iter().find_map(|e| e.found.manifest.as_ref().ok().filter(|m| m.id == id).map(|m| (e, m))) else { continue };
        if runnable(e, m, cx) {
            out.push((e.clone(), m.clone()));
        }
    }
    out
}

/// 부른 쪽이 `calls` 로 빌려 쓰게 되는 접속할 곳(M6): `calls` 에 적힌 확장들의 `network` 합집합. 지금 실행을 허락하지 않은 확장도
/// 넣는다 — 나중에 그 확장을 허락하면 이미 허락한 부른 쪽이 다시 묻지 않고 빌려 쓰게 되므로.
fn borrowed_network(manifest: &Manifest, cx: &App) -> Vec<String> {
    let peers: Vec<Manifest> = discover_all(cx).into_iter().filter_map(|e| e.found.manifest.ok()).collect();
    scripts::net::borrowed_network(manifest, &peers)
}

/// 실행 확인·설치 상자의 「접속할 곳」: 자기 `@network` + `calls` 로 빌리는 곳. 둘 다 없을 때만 「접속하지 않음」.
pub(crate) fn effective_network_text(m: &Manifest, cx: &App) -> String {
    let borrowed = borrowed_network(m, cx);
    if borrowed.is_empty() {
        return network_text(m);
    }
    let via = if borrowed.iter().any(|h| h.trim() == "*") { t!("scriptmgr.net_any") } else { borrowed.join(", ") };
    let via = t!("scriptmgr.net_via_calls", hosts = via);
    if m.network.is_empty() { via } else { format!("{}; {via}", network_text(m)) }
}

/// `calls` 로 부를 다른 확장들(켜져 있고 실행을 허락한 것만, 그 확장의 비밀값을 채워서).
fn peers_for(manifest: &Manifest, cx: &App) -> Vec<scripts::net::Peer> {
    let mut out: Vec<scripts::net::Peer> = Vec::new();
    for (e, m) in callable_peers(manifest, cx) {
        let m = &m;
        let secrets = m
            .secrets
            .iter()
            .filter_map(|s| crate::ext::secrets::get(&m.secret_account(&s.name)).ok().flatten().filter(|v| !v.is_empty()).map(|v| (s.name.clone(), v)))
            .collect();
        // 불린 쪽은 자기 저장소를 본다(부른 쪽 저장소가 아니라 — M6). 불린 동안 고친 것은 남기지 않는다(`run::call_peer`)
        let storage = Some(scripts::storage::load(&storage_dir(cx), &m.id));
        out.push(scripts::net::Peer { dir: e.found.dir.clone(), manifest: m.clone(), net: NetOptions { secrets, ..Default::default() }, storage });
    }
    out
}

/// 플러그인이 볼 수 있는 탭들: 문서 탭만(플러그인 코드 탭은 뺀다 — 플러그인이 다른 플러그인의 코드를 고치면 그 탭에서 저장할 때
/// 실행 허락이 고친 코드로 이어진다, 2026-11-11 검토). 문서 번호는 이 차례 + 1.
pub(crate) fn doc_tabs(cx: &App) -> Vec<Entity<crate::tab::MdTab>> {
    AreaHandle::get(cx).map(|a| a.read(cx).tabs().iter().filter(|t| !t.read(cx).is_plugin()).cloned().collect()).unwrap_or_default()
}

/// 플러그인이 열거나 저장할 수 없는 곳: MCP 와 같은 목록(앱 설정·데이터·플러그인 폴더 …) + 사용자 프로필의 프로그램 설정 폴더.
fn blocked_paths(cx: &App) -> Vec<PathBuf> {
    let mut v = crate::ext::mcp_tools_more::guard(cx).blocked().to_vec();
    v.extend(["APPDATA", "PROGRAMDATA"].iter().filter_map(|k| std::env::var_os(k)).map(PathBuf::from));
    // 로컬 프로그램 데이터는 임시 폴더(`Temp`)만 빼고 막는다 — 임시 폴더의 문서는 다른 프로그램이 연 파일일 수 있다
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let temp = std::fs::canonicalize(std::env::temp_dir()).ok();
        for d in std::fs::read_dir(&local).into_iter().flatten().flatten().map(|e| e.path()) {
            let real = std::fs::canonicalize(&d).unwrap_or(d);
            if temp.as_ref().is_none_or(|t| !t.starts_with(&real)) {
                v.push(real);
            }
        }
    }
    v.push(folder(cx));
    v.extend(builtin_folder());
    // 실제 경로로 바꿔 넘긴다(모듈은 글자로만 견준다)
    v.into_iter().map(|p| std::fs::canonicalize(&p).unwrap_or(p)).collect()
}

/// 열린 문서 사본(번호 = 문서 탭 차례 + 1).
fn snapshot(cx: &App) -> (Session, Vec<Entity<crate::tab::MdTab>>) {
    let Some(area) = AreaHandle::get(cx) else { return (Session::default(), Vec::new()) };
    let a = area.read(cx);
    let tabs: Vec<_> = doc_tabs(cx);
    // 지금 문서: 플러그인 코드 탭에서 실행하면 마지막으로 보던 문서
    let active = a.document_tab(cx);
    let mut s = Session { blocked: blocked_paths(cx), ..Default::default() };
    for (i, t) in tabs.iter().enumerate() {
        let tab = t.read(cx);
        let e = tab.editor().read(cx);
        let id = i as i64 + 1;
        if active.as_ref() == Some(t) {
            s.active = Some(id);
        }
        s.docs.push(DocSnapshot::tab(id, tab.title(), tab.path().map(|p| p.display().to_string()), e.value().to_string(), e.selected_range()));
    }
    (s, tabs)
}

// ───────────────────────────── 관리 화면으로 가는 길 ─────────────────────────────

/// 플러그인 > 플러그인 매니저...: 오른쪽 도구 창의 매니저 탭을 보인다.
fn open(_window: &mut Window, cx: &mut App) {
    crate::ext::plugin_manager::show(None, cx);
}

/// 실행 중인 것을 멈춘다.
pub(crate) fn stop(cx: &mut App) {
    if let Some(r) = cx.try_global::<ScriptRun>() {
        r.control.cancel();
    }
}

/// 목록 변화 감지용: 플러그인마다 (경로, 정보가 든 파일의 수정 시각). 주기적으로 불린다 — 파일을 읽거나 해석하지 않는다.
pub(crate) fn folder_signature(cx: &App) -> Vec<(PathBuf, Option<std::time::SystemTime>)> {
    let mut v = builtin_folder().map(|b| scripts::stamps(&b)).unwrap_or_default();
    v.extend(scripts::stamps(&folder(cx)));
    v
}

/// 그 폴더의 플러그인을 실행해도 된다고 적는다(사용자가 이 앱에서 만들었거나, 검수된 기본 플러그인을 복사한 것).
pub(crate) fn trust_dir(dir: &Path, cx: &mut App) {
    if let Ok(m) = scripts::load_manifest(dir)
        && let Ok(sha) = scripts::fingerprint(dir)
    {
        let id = m.id.clone();
        update_ext(cx, move |e| scripts::trust(&mut e.scripts.trusted, &id, &sha));
    }
}

/// 새 플러그인(매니저의 [+]·명령 팔레트): 이름·ID·그룹·시작 틀·권한 … 을 받는 「새 플러그인」 대화상자(`plugin_new.rs`).
/// 만들면 매니저에서 고르고 시작 파일을 코드 탭으로 연다.
pub(crate) fn new_plugin(window: &mut Window, cx: &mut App) {
    crate::ext::plugin_new::open(window, cx);
}

/// 플러그인의 복사본(새 id, 이름 뒤에 꼬리)을 내 플러그인 폴더에 만든다(매니저의 [복사]). 원본이 실행을 허락받은 것(검수된 기본
/// 플러그인 또는 허락해 둔 내 플러그인)이면 복사본도 허락해 둔다. 만든 폴더.
pub(crate) fn copy_to_mine(source: &Path, cx: &mut App) -> Result<PathBuf, String> {
    let taken: Vec<String> = discover_raw(cx).iter().filter_map(|e| e.found.manifest.as_ref().ok().map(|m| m.id.clone())).collect();
    let trusted = crate::ext::plugin_bench::is_trusted(source, cx);
    let root = folder(cx);
    let made = std::fs::create_dir_all(&root).map_err(|e| e.to_string()).and_then(|_| scripts::author::copy_script(source, &root, &taken, &t!("scriptmgr.copy_suffix")));
    match &made {
        Ok(dir) => {
            if trusted {
                trust_dir(dir, cx);
            }
            log(cx, Level::Info, t!("scriptmgr.copied", path = dir.display().to_string()));
            scripts_slots::refresh(cx);
        }
        Err(err) => log(cx, Level::Error, t!("scriptmgr.copy_error", error = err.clone())),
    }
    made
}

/// 기본 플러그인을 고쳐 쓰는 사본을 내 플러그인 폴더에 만든다(매니저의 [편집]·이름 바꾸기 — 같은 id 라 사본이 원본을 가린다,
/// 단축키 칸·비밀값도 그대로 이어진다). 설정에 적어 둔 그룹 바꿈은 사본의 `@group` 으로 옮긴다. 실행 허락은 주지 않는다
/// (내 플러그인과 같다 — 처음 실행할 때 확인). 만든 폴더(파일 하나짜리면 그 파일).
pub(crate) fn override_copy(entry: &Entry, cx: &mut App) -> Result<PathBuf, String> {
    let made = scripts::author::copy_override(&entry.found.dir, &folder(cx));
    match &made {
        Ok(dir) => {
            let id = entry.id().map(scripts::id_key).unwrap_or_default();
            let key = format!("{id}|");
            let moved = ext(cx).scripts.groups.iter().find_map(|g| g.strip_prefix(key.as_str()).map(str::to_string));
            if let (Some(g), Some(file)) = (moved, scripts::header_file(dir))
                && let Ok(text) = std::fs::read_to_string(&file)
            {
                let _ = lumi_atomic::atomic_write(&file, scripts::set_header_tag(&text, "group", &g).as_bytes());
            }
            log(cx, Level::Info, t!("scriptmgr.copied", path = dir.display().to_string()));
            scripts_slots::refresh(cx);
        }
        Err(err) => log(cx, Level::Error, t!("scriptmgr.copy_error", error = err.clone())),
    }
    made
}

/// 내 플러그인을 휴지통으로 보낸다(넣어 둔 비밀값도 지운다 — 기본 플러그인을 가리던 사본이면 원본이 같은 비밀값을 쓰므로 남기고,
/// 원본이 다시 보이게 숨김도 푼다). 기본 플러그인은 지우지 않는다([`hide_builtin`]). 확인은 부르는 쪽이 한다.
pub(crate) fn delete_plugin(entry: &Entry, cx: &mut App) {
    if entry.builtin {
        return;
    }
    if let Ok(m) = &entry.found.manifest {
        // 저장소(`sc.storage`)도 지운다 — 기본 플러그인을 가리던 사본은 원본이 같은 저장소를 쓰므로 남긴다
        if !entry.shadows {
            scripts::storage::remove(&storage_dir(cx), &m.id);
        }
        if entry.shadows {
            let id = m.id.clone();
            update_ext(cx, move |e| e.scripts.hidden.retain(|h| scripts::id_key(h) != id));
        } else {
            for s in &m.secrets {
                let _ = crate::ext::secrets::set(&m.secret_account(&s.name), "");
            }
        }
    }
    match lumi_file_explorer::move_to_trash(&entry.found.dir) {
        Ok(()) => log(cx, Level::Info, t!("scriptmgr.deleted", path = entry.found.dir.display().to_string())),
        Err(err) => log(cx, Level::Error, t!("scriptmgr.delete_error", error = err.to_string())),
    }
    scripts_slots::refresh(cx);
}

/// AI 가 만든 플러그인을 저장한 뒤: 관리자를 열어 그것을 고른다.
pub(crate) fn show_and_select(dir: &Path, cx: &mut App) {
    let dir = dir.to_path_buf();
    crate::ext::plugin_manager::show(Some(&dir), cx);
}

/// 실행 하나의 끝(플러그인 id → 성공했나·한 줄 요약). 설정 쪽 목록이 「최근 실행」으로 보인다.
#[derive(Default)]
pub(crate) struct LastRuns(pub std::collections::HashMap<String, (bool, String)>);
impl Global for LastRuns {}

fn note_run(id: &str, ok: bool, text: String, cx: &mut App) {
    let time = chrono::Local::now().format("%H:%M").to_string();
    cx.default_global::<LastRuns>().0.insert(scripts::id_key(id), (ok, format!("{time}  {text}")));
}

/// 그 플러그인의 최근 실행(성공했나, `시각  요약`).
pub(crate) fn last_run(id: &str, cx: &App) -> Option<(bool, String)> {
    cx.try_global::<LastRuns>()?.0.get(&scripts::id_key(id)).cloned()
}

// ───────────────────────────── 실행 흐름 ─────────────────────────────

/// 실행 요청: 신뢰 → 비밀값 → 입력 창 → 시작.
pub(crate) fn request_run(entry: Entry, manifest: Manifest, op: String, window: &mut Window, cx: &mut App) {
    if running(cx) {
        window.push_notification(Notification::warning(t!("scripts.busy")), cx);
        return;
    }
    // 같은 id 를 쓰는 다른 플러그인이 있으면 실행하지 않는다: 비밀값과 실행 허락이 id 에 묶여 있어, 남의 id 를 적은 플러그인이
    // 그 플러그인의 비밀값을 받게 된다(2026-11-11 검토). 기본 플러그인은 그대로 돈다(겹친 쪽이 막힌다). 기본 플러그인과 같은 id 의
    // 내 플러그인은 원본을 가리는 사본이라(`visible`) 겹친 것으로 치지 않는다 — 그 사본도 처음 실행 때 확인을 받는다.
    if !entry.builtin {
        let clash = discover_all(cx).into_iter().find(|e| e.found.dir != entry.found.dir && e.found.manifest.as_ref().is_ok_and(|m| m.id == manifest.id));
        if let Some(other) = clash {
            let msg = t!("scripts.id_clash", id = manifest.id.clone(), other = other.found.dir.display().to_string());
            log(cx, Level::Error, msg.clone());
            window.push_notification(Notification::error(msg), cx);
            return;
        }
    }
    if entry.builtin {
        prepare(entry.found.dir, manifest, op, window, cx);
        return;
    }
    let sha = match scripts::fingerprint(&entry.found.dir) {
        Ok(s) => s,
        Err(e) => {
            window.push_notification(Notification::error(t!("scripts.read_error", error = e)), cx);
            return;
        }
    };
    let state = scripts::trust_state(&ext(cx).scripts.trusted, &manifest.id, &sha);
    if state == Trust::Trusted {
        prepare(entry.found.dir, manifest, op, window, cx);
    } else {
        confirm_trust(entry.found.dir, manifest, op, sha, state, window, cx);
    }
}

pub(crate) fn network_text(m: &Manifest) -> String {
    if m.network.is_empty() {
        t!("scriptmgr.net_none")
    } else if m.network_any() {
        t!("scriptmgr.net_any")
    } else {
        md_studio_scripts::net::network_display(m).join(", ")
    }
}

fn secrets_text(m: &Manifest) -> String {
    if m.secrets.is_empty() {
        return t!("scripts.no_perms");
    }
    m.secrets
        .iter()
        .map(|s| {
            let has = crate::ext::secrets::get(&m.secret_account(&s.name)).ok().flatten().is_some_and(|v| !v.is_empty());
            let title = if s.title.is_empty() { s.name.clone() } else { s.title.clone() };
            format!("{title} ({})", if has { t!("scriptmgr.secret_set") } else { t!("scriptmgr.secret_missing") })
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// 실행 확인(처음·바뀜). 허락하면 지문을 기억하고 이어 간다.
fn confirm_trust(dir: PathBuf, manifest: Manifest, op: String, sha: String, state: Trust, window: &mut Window, cx: &mut App) {
    let name = manifest.display_name().to_string();
    let perms = if manifest.permissions.is_empty() { t!("scripts.no_perms") } else { manifest.permissions.join(", ") };
    let body = format!(
        "{}\n\n{}: {}\n{}: {}\n{}: {}\n{}: {}\n{}: {}…",
        if state == Trust::Changed { t!("scripts.trust.changed", name = name.clone()) } else { t!("scripts.trust.new", name = name.clone()) },
        t!("scripts.trust.folder"),
        dir.display(),
        t!("scripts.trust.perms"),
        perms,
        t!("scriptmgr.network"),
        effective_network_text(&manifest, cx),
        t!("scriptmgr.secrets"),
        secrets_text(&manifest),
        t!("scripts.trust.sha"),
        &sha[..16]
    );
    // 불린 쪽은 이 확장 권한과의 교집합으로 돈다(`scripts::run::narrowed_for_call`) — 위 권한이 곧 빌릴 수 있는 범위
    let body = if manifest.calls.is_empty() {
        body
    } else {
        format!("{body}\n{}: {}\n{}", t!("scriptmgr.calls"), manifest.calls.join(", "), t!("scriptmgr.calls_scope"))
    };
    let body = if manifest.allows("app.commands") { format!("{body}\n{}", t!("scripthost.trust_commands")) } else { body };
    let body = if manifest.allows("workspace.write") { format!("{body}\n{}", t!("plug.trust_ws_write")) } else { body };
    let body = if manifest.events.is_empty() {
        body
    } else {
        format!("{body}\n{}", t!("scripthost.trust_events", events = manifest.events.iter().map(|h| h.on.clone()).collect::<Vec<_>>().join(", ")))
    };
    // 모든 사이트 경고: 자기 것이든 `calls` 로 빌리는 것이든(M6)
    let any = manifest.network_any() || borrowed_network(&manifest, cx).iter().any(|h| h.trim() == "*");
    let (d2, m2, op2, sha2) = (dir.clone(), manifest.clone(), op.clone(), sha.clone());
    let form = dialog_kit::form_dialog("HelpScripts", || t!("scripts.trust.title").into()).width(DialogWidth::M).enter_submits(false).on_submit(move |window, cx| {
        let (id, s) = (m2.id.clone(), sha2.clone());
        update_ext(cx, move |e| scripts::trust(&mut e.scripts.trusted, &id, &s));
        let (d, m, o) = (d2.clone(), m2.clone(), op2.clone());
        window.defer(cx, move |window, cx| prepare(d, m, o, window, cx));
        true
    });
    let submit = form.submitter();
    let cancel_focus = cx.focus_handle();
    let focus = cancel_focus.clone();
    let form = form.initial_focus(focus);
    form.open(window, cx, move |d, _, cx| {
        d.child(
            v_flex()
                .gap(dialog_kit::row_gap(cx))
                .child(div().whitespace_normal().child(body.clone()))
                .when(any, |d| d.child(dialog_kit::warn_text(t!("scriptmgr.net_any_warn"), cx)))
                .child(dialog_kit::warn_text(t!("scripts.trust.warn"), cx))
                .child(
                    dialog_kit::button_row(cx)
                        .ok(submit.danger_button("scripts-trust-ok", t!("common.ok")))
                        .cancel(dialog_kit::cancel_button("scripts-trust-cancel").with_focus_handle(&cancel_focus)),
                ),
        )
    });
}

/// 비밀값을 모으고(없으면 비밀값 창), 입력 창이 필요하면 띄운 뒤 시작한다.
fn prepare(dir: PathBuf, manifest: Manifest, op: String, window: &mut Window, cx: &mut App) {
    let mut secrets = Vec::new();
    for s in &manifest.secrets {
        match crate::ext::secrets::get(&manifest.secret_account(&s.name)) {
            Ok(Some(v)) if !v.is_empty() => secrets.push((s.name.clone(), v)),
            _ => {
                log(cx, Level::Warn, t!("scriptmgr.secret_needed", name = if s.title.is_empty() { s.name.clone() } else { s.title.clone() }));
                let (d, m, o) = (dir.clone(), manifest.clone(), op.clone());
                open_secrets(manifest.clone(), Some(Rc::new(move |window, cx| prepare(d.clone(), m.clone(), o.clone(), window, cx))), window, cx);
                return;
            }
        }
    }
    let net = NetOptions { secrets, ..Default::default() };
    if form::needs_form(&manifest, &op) {
        open_args_form(dir, manifest, op, net, window, cx);
    } else {
        start(dir, manifest, op, serde_json::json!({}), net, None, window, cx);
    }
}

pub(crate) type Then = Rc<dyn Fn(&mut Window, &mut App)>;

/// 비밀값 창: 선언한 비밀마다 가린 입력란. 빈 값으로 저장하면 지운다. `then` 이 있으면 저장 뒤 이어 간다(실행).
pub(crate) fn open_secrets(manifest: Manifest, then: Option<Then>, window: &mut Window, cx: &mut App) {
    if manifest.secrets.is_empty() {
        window.push_notification(Notification::info(t!("scriptmgr.no_secrets")), cx);
        return;
    }
    let inputs: Vec<(String, String, Entity<InputState>)> = manifest
        .secrets
        .iter()
        .map(|s| {
            let title = if s.title.is_empty() { s.name.clone() } else { s.title.clone() };
            let has = crate::ext::secrets::get(&manifest.secret_account(&s.name)).ok().flatten().is_some_and(|v| !v.is_empty());
            let ph = if has { t!("scriptmgr.secret_keep") } else { String::new() };
            (s.name.clone(), title, cx.new(|cx| InputState::new(window, cx).masked(true).placeholder(ph)))
        })
        .collect();
    let first = inputs.first().map(|i| i.2.read(cx).focus_handle(cx));
    let m2 = manifest.clone();
    let ins = inputs.clone();
    let form = dialog_kit::form_dialog("HelpScripts", || t!("scriptmgr.secrets_title").into()).width(DialogWidth::S).on_submit(move |window, cx| {
        for (name, _, input) in &ins {
            let value = input.read(cx).value().to_string();
            // 빈 칸은 그대로 둔다(지우기는 '지우기' 단추). 값이 있으면 저장
            if !value.is_empty()
                && let Err(e) = crate::ext::secrets::set(&m2.secret_account(name), &value)
            {
                window.push_notification(Notification::error(t!("scriptmgr.secret_error", error = e)), cx);
                return false;
            }
        }
        log(cx, Level::Info, t!("scriptmgr.secret_saved", name = m2.display_name().to_string()));
        if let Some(t) = then.clone() {
            window.defer(cx, move |window, cx| t(window, cx));
        }
        true
    });
    let submit = form.submitter();
    let form = if let Some(f) = first { form.initial_focus(f) } else { form };
    let m3 = manifest;
    form.open(window, cx, move |d, _, cx| {
        let m4 = m3.clone();
        d.child(
            v_flex()
                .gap(dialog_kit::row_gap(cx))
                .child(dialog_kit::hint_text(t!("scriptmgr.secrets_hint"), cx))
                .children(inputs.iter().map(|(_, title, input)| dialog_kit::field_row(title.clone(), LabelWidth::Long, Input::new(input).small(), cx)))
                .child(
                    dialog_kit::button_row_with_left(
                        Button::new("sm-secret-clear").small().outline().label(t!("scriptmgr.secret_clear")).on_click(move |_, window, cx| {
                            for s in &m4.secrets {
                                let _ = crate::ext::secrets::set(&m4.secret_account(&s.name), "");
                            }
                            log(cx, Level::Info, t!("scriptmgr.secret_cleared", name = m4.display_name().to_string()));
                            window.close_dialog(cx);
                        }),
                        cx,
                    )
                    .ok(submit.button("sm-secret-ok", t!("common.ok")))
                    .cancel(dialog_kit::cancel_button("sm-secret-cancel")),
                ),
        )
    });
}

/// 입력 창(매니페스트 `input`).
fn open_args_form(dir: PathBuf, manifest: Manifest, op: String, net: NetOptions, window: &mut Window, cx: &mut App) {
    let fields = form::fields(&manifest, &op);
    let inputs: Vec<Entity<InputState>> = fields
        .iter()
        .map(|f| {
            let ph = match &f.kind {
                form::FieldKind::Choice(o) => o.join(" | "),
                form::FieldKind::Bool => "true | false".into(),
                form::FieldKind::List => t!("scriptmgr.list_hint"),
                _ => f.description.clone(),
            };
            let init = f.initial.clone();
            cx.new(|cx| InputState::new(window, cx).placeholder(ph).default_value(init))
        })
        .collect();
    let error: Entity<Option<String>> = cx.new(|_| None);
    let first = inputs.first().map(|i| i.read(cx).focus_handle(cx));
    // 화면 언어의 동작 제목(`@title:en`, 없으면 그 언어 이름)
    let title = manifest.op_title(&op);
    let (f2, i2, e2) = (fields.clone(), inputs.clone(), error.clone());
    let form = dialog_kit::form_dialog("HelpScripts", move || title.clone().into()).width(DialogWidth::M).on_submit(move |window, cx| {
        let texts: Vec<String> = i2.iter().map(|i| i.read(cx).value().to_string()).collect();
        match form::build_args(&f2, &texts) {
            Ok(args) => {
                let (d, m, o, n) = (dir.clone(), manifest.clone(), op.clone(), net.clone());
                window.defer(cx, move |window, cx| start(d, m, o, args, n, None, window, cx));
                true
            }
            Err((field, why)) => {
                e2.update(cx, |e, cx| {
                    *e = Some(t!("scriptmgr.arg_error", field = field, error = why));
                    cx.notify();
                });
                false
            }
        }
    });
    let submit = form.submitter();
    let form = if let Some(f) = first { form.initial_focus(f) } else { form };
    form.open(window, cx, move |d, _, cx| {
        let err = error.read(cx).clone();
        d.child(
            v_flex()
                .gap(dialog_kit::row_gap(cx))
                .children(fields.iter().zip(&inputs).map(|(f, input)| {
                    let label = if f.required { format!("{} *", f.title) } else { f.title.clone() };
                    dialog_kit::field_row(label, LabelWidth::Long, Input::new(input).small(), cx)
                }))
                .when_some(err, |d, e| d.child(dialog_kit::error_text(e, cx)))
                .child(dialog_kit::button_row(cx).ok(submit.button("sm-args-ok", t!("common.ok"))).cancel(dialog_kit::cancel_button("sm-args-cancel"))),
        )
    });
}

/// 끝났을 때 결과를 받을 곳(MCP `invoke_extension`).
pub(crate) type OnDone = Box<dyn FnOnce(Result<serde_json::Value, String>, &mut App)>;

/// AI 에이전트(MCP `invoke_extension`)의 확장 실행(원본 `McpToolsExt`). 이름은 `<id>.<동작>`. 규칙:
/// 부를 수 있는 동작만(`Manifest::mcp_callable`), 내가 넣은 스크립트는 이미 실행을 허락한 것만(창을 띄우지 않는다),
/// 비밀값이 비어 있으면 묻지 않고 「넣으십시오」로 거절(에이전트가 사용자에게 그대로 전하게). 호출 확인은 MCP 쪽이 이미 했다.
pub(crate) fn invoke_for_agent(name: &str, args: serde_json::Value, done: OnDone, window: &mut Window, cx: &mut App) {
    let Some((id, op)) = name.rsplit_once('.') else {
        done(Err(format!("'{name}': use <script id>.<operation> from list_extensions")), cx);
        return;
    };
    let entry = discover_all(cx).into_iter().find(|e| e.found.manifest.as_ref().is_ok_and(|m| m.id == scripts::id_key(id)));
    let Some(entry) = entry else {
        done(Err(format!("no script '{id}' (see list_extensions)")), cx);
        return;
    };
    let Ok(manifest) = entry.found.manifest.clone() else { return };
    if is_disabled(&manifest.id, cx) {
        done(Err(format!("'{id}' is turned off in MDStudio (Plugins tool window)")), cx);
        return;
    }
    if !manifest.mcp_callable(op) {
        done(Err(format!("'{name}' cannot be called by AI agents; ask the user to run it from the Plugins tool window")), cx);
        return;
    }
    if !entry.builtin {
        let ok = scripts::fingerprint(&entry.found.dir).map(|sha| scripts::trust_state(&ext(cx).scripts.trusted, &manifest.id, &sha) == Trust::Trusted).unwrap_or(false);
        if !ok {
            done(Err(format!("the user has not allowed '{id}' yet (or it changed); ask the user to run it once from the Plugins tool window")), cx);
            return;
        }
    }
    let mut secrets = Vec::new();
    for s in &manifest.secrets {
        match crate::ext::secrets::get(&manifest.secret_account(&s.name)) {
            Ok(Some(v)) if !v.is_empty() => secrets.push((s.name.clone(), v)),
            _ => {
                let title = if s.title.is_empty() { s.name.clone() } else { s.title.clone() };
                done(Err(format!("플러그인 도구 창에서 그 플러그인을 고르고 도구 줄의 비밀값... 단추(열쇠 아이콘)를 열어 「{title}」을(를) 넣으십시오.")), cx);
                return;
            }
        }
    }
    if running(cx) {
        done(Err("another script is running in MDStudio".into()), cx);
        return;
    }
    start(entry.found.dir, manifest, op.to_string(), args, NetOptions { secrets, ..Default::default() }, Some(done), window, cx);
}

/// 실행을 시작하고 끝나면 결과를 넣는다.
#[allow(clippy::too_many_arguments)]
fn start(dir: PathBuf, manifest: Manifest, op: String, args: serde_json::Value, net: NetOptions, on_done: Option<OnDone>, window: &mut Window, cx: &mut App) {
    start_with(dir, manifest, op, args, net, on_done, false, window, cx);
}

/// 이벤트가 부른 실행(`scripts_host::pump`): 미리 보기·시작/끝 알림 없이(출력 판에는 적는다, 실패는 알린다).
pub(crate) fn start_quiet(dir: PathBuf, manifest: Manifest, op: String, args: serde_json::Value, net: NetOptions, window: &mut Window, cx: &mut App) {
    start_with(dir, manifest, op, args, net, None, true, window, cx);
}

/// 실행 하나의 이름표.
#[derive(Clone)]
struct RunMeta {
    id: String,
    name: String,
    /// 이벤트가 부른 실행.
    quiet: bool,
    /// 시작 시각(끝 줄의 걸린 시간).
    started: std::time::Instant,
}

#[allow(clippy::too_many_arguments)]
fn start_with(
    dir: PathBuf,
    manifest: Manifest,
    op: String,
    args: serde_json::Value,
    net: NetOptions,
    on_done: Option<OnDone>,
    quiet: bool,
    window: &mut Window,
    cx: &mut App,
) {
    if running(cx) {
        window.push_notification(Notification::warning(t!("scripts.busy")), cx);
        if let Some(d) = on_done {
            d(Err("another script is running".into()), cx);
        }
        return;
    }
    if is_disabled(&manifest.id, cx) {
        window.push_notification(Notification::warning(t!("scriptmgr.is_disabled", name = manifest.display_name().to_string())), cx);
        if let Some(d) = on_done {
            d(Err("the script is turned off".into()), cx);
        }
        return;
    }
    let mut net = net;
    if net.peers.is_empty() && !manifest.calls.is_empty() {
        net.peers = peers_for(&manifest, cx);
    }
    let (mut session, tabs) = snapshot(cx);
    // 호스트 API: 앱 구성 사본(읽거나 명령을 실행할 스크립트만)
    if manifest.wants_app() {
        session.app = crate::ext::scripts_host::describe(cx);
    }
    // 화면 언어(만드는 글을 앱 언어로), 저장소 사본(끝나면 바뀐 것만 쓴다), 작업 폴더 뿌리(파일 권한이 있을 때만)
    session.locale = lumi_i18n::global().locale().to_string();
    session.storage = Some(scripts::storage::load(&storage_dir(cx), &manifest.id));
    // 자료 묶음으로 설치한 교정표(`lumimd.corrections.get` — 읽기만, 작은 표 몇 개)
    session.corrections = scripts::pack::load_corrections(&crate::ext::data_pack::dirs(cx).corrections);
    // 템플릿·스니펫(`template.*`·`snippet.insert` 권한이 있는 플러그인만 — 폴더 경로와 사용자 정보 공유 설정, 목록은 쓸 때 읽는다)
    if manifest.wants_templates() {
        session.library = Some(crate::templates_ui::plugin_library(cx));
    }
    // 뿌리는 늘 채운다: `document.open`·`document.save {path}` 도 이 안만 연다(H3). `workspace.*` 는 권한 범주가 따로 막는다.
    // 작업 폴더 밖 문서 폴더 범위는 모듈이 스크립트 스레드에서 실행 전 문서 글로 만든다(`Session::scope_open_documents`)
    session.roots = workspace_roots(cx);
    let before: Vec<String> = session.docs.iter().map(|d| d.text.clone()).collect();
    let limits = lumi_script::Limits { cpu: Duration::from_secs(60), wall: Duration::from_secs(600), ..Default::default() };
    let mut run = scripts::start(&dir, &manifest, &op, args, session, limits, net);
    cx.set_global(ScriptRun { control: run.control().clone() });
    lumi_shell::refresh_menus(cx);
    let name = manifest.display_name().to_string();
    let meta = RunMeta { id: manifest.id.clone(), name: name.clone(), quiet, started: std::time::Instant::now() };
    log(cx, Level::Info, t!("scriptmgr.run_line", name = name.clone(), op = op.clone()));
    let handle = window.window_handle();
    // 「실행 중…」 알림은 실행이 RUNNING_TOAST_DELAY 보다 오래 걸릴 때만 띄우고, 끝나면(성공·실패·중지) 바로 닫는다(2026-11-14)
    let finished = std::rc::Rc::new(std::cell::Cell::new(false));
    if !quiet {
        let flag = finished.clone();
        let text = t!("scripts.started", name = name.clone());
        cx.spawn(async move |cx| {
            cx.background_executor().timer(RUNNING_TOAST_DELAY).await;
            if flag.get() {
                return;
            }
            let _ = handle.update(cx, |_, window, cx| {
                if flag.get() {
                    return;
                }
                cx.set_global(RunningShown(true));
                window.push_notification(Notification::info(text).id::<RunningToast>().autohide(false), cx);
            });
        })
        .detach();
    }
    cx.spawn(async move |cx| {
        let mut shown = 0;
        let done = loop {
            // 실행 중에도 출력 판에 흘려 보낸다
            let new = run.log_from(shown);
            if !new.is_empty() {
                shown += new.len();
                let _ = cx.update(|cx| {
                    for (level, text) in new {
                        log(cx, level, text);
                    }
                });
            }
            if let Some(r) = run.try_finish() {
                break r;
            }
            cx.background_executor().timer(Duration::from_millis(40)).await;
        };
        let rest = run.log_from(shown);
        let _ = cx.update(|cx| {
            for (level, text) in rest {
                log(cx, level, text);
            }
            cx.remove_global::<ScriptRun>();
            lumi_shell::refresh_menus(cx);
        });
        finished.set(true);
        let _ = handle.update(cx, move |_, window, cx| {
            if cx.has_global::<RunningShown>() {
                window.remove_notification::<RunningToast>(cx);
                cx.remove_global::<RunningShown>();
            }
            let reply = done.as_ref().map(|o| o.reply()).map_err(|e| e.message.clone());
            finish(&meta, done, &before, &tabs, window, cx);
            if let Some(d) = on_done {
                d(reply, cx);
            }
        });
        // 줄 선 이벤트 실행이 있으면 이어서
        let _ = cx.update(|cx| crate::ext::scripts_host::pump(cx));
    })
    .detach();
}

fn finish(
    meta: &RunMeta,
    done: Result<scripts::RunOutcome, lumi_script::ScriptError>,
    before: &[String],
    tabs: &[Entity<crate::tab::MdTab>],
    window: &mut Window,
    cx: &mut App,
) {
    let name = meta.name.as_str();
    let out = match done {
        Ok(o) => o,
        Err(e) => {
            let where_ = e.location().map(|l| format!(" ({l})")).unwrap_or_default();
            let msg = format!("{}{where_}", e.message);
            log(cx, Level::Error, t!("scripts.failed", name = name.to_string(), error = msg.clone()));
            note_run(&meta.id, false, msg.clone(), cx);
            window.push_notification(Notification::error(t!("scripts.failed", name = name.to_string(), error = msg)), cx);
            return;
        }
    };
    // 바로 넣는다(문서마다 편집 한 번 — 실행 취소 한 번으로 되돌린다)
    apply_outcome(meta, out, before, tabs, window, cx);
}

/// 실행 결과를 문서에 넣는다(문서마다 한 번의 편집, 새 탭·연 파일·저장 요청).
fn apply_outcome(meta: &RunMeta, out: scripts::RunOutcome, before: &[String], tabs: &[Entity<crate::tab::MdTab>], window: &mut Window, cx: &mut App) {
    let name = meta.name.as_str();
    let mut skipped = 0;
    let mut changed = 0;
    let mut opened_new = 0;
    // 되돌리기([되돌리기] 버튼): 고친 탭마다 (탭, 넣기 전 글, 넣은 글)
    let mut undo: Vec<(WeakEntity<crate::tab::MdTab>, String, String)> = Vec::new();
    // 문서 번호 → 탭(실행 뒤 새로 연 탭 포함)
    let mut by_id: Vec<(i64, Entity<crate::tab::MdTab>)> = Vec::new();
    for d in &out.session.docs {
        match &d.origin {
            DocOrigin::Tab => {
                let ix = (d.id - 1) as usize;
                let (Some(old), Some(tab)) = (before.get(ix), tabs.get(ix)) else { continue };
                // 실행하는 동안 닫은 탭에는 넣지도 저장하지도 않는다
                if !AreaHandle::get(cx).is_some_and(|a| a.read(cx).tabs().contains(tab)) {
                    if d.text != *old {
                        skipped += 1;
                    }
                    continue;
                }
                by_id.push((d.id, tab.clone()));
                let Some((range, text)) = md_studio_ai::textpos::minimal_edit(old, &d.text) else { continue };
                let editor = tab.read(cx).editor().clone();
                if editor.read(cx).value().to_string() != *old {
                    skipped += 1;
                    continue;
                }
                // 스니펫(`snippet.insert`)의 `{{커서}}` 자리 — 그 뒤에 플러그인이 글을 또 고쳤으면 힌트가 없다
                let caret = d.caret_hint();
                editor.update(cx, |e, cx| {
                    e.apply_edits(vec![(range, text)], window, cx);
                    if let Some(c) = caret.filter(|&c| c <= e.value().len()) {
                        e.set_selected_range(c..c, cx);
                    }
                });
                undo.push((tab.downgrade(), old.clone(), d.text.clone()));
                changed += 1;
            }
            DocOrigin::New => {
                if let Some(area) = AreaHandle::get(cx) {
                    area.update(cx, |a, cx| a.add_new(window, cx));
                    // 캐럿: 템플릿(`template.new`)의 `{{커서}}` 자리, 없으면 끝
                    let len = d.text.len();
                    crate::editor_ops::replace_range(0..0, &d.text, Some(d.caret_hint().unwrap_or(len)), window, cx);
                    if let Some(t) = area.read(cx).active_tab() {
                        // 제목(플러그인이 준 것 — 보고서는 「플러그인 이름 — 대상」): 저장하지 않은 탭의 이름·저장 창 제안 이름
                        let title = d.title.trim().to_string();
                        if !title.is_empty() {
                            t.update(cx, |t, cx| {
                                t.document_mut().set_suggested_name(title);
                                cx.notify();
                            });
                        }
                        by_id.push((d.id, t));
                        opened_new += 1;
                    }
                }
            }
            DocOrigin::Opened(path) => {
                let Some(area) = AreaHandle::get(cx) else { continue };
                // 실제 경로(확장 길이 접두사 없이 — 붙은 채 열면 탭 경로·최근 문서가 verbatim 꼴이 되고 같은 파일로 알아보지 못한다)
                let full = std::fs::canonicalize(path).map(plain_path).unwrap_or_else(|_| PathBuf::from(path));
                // 스크립트가 연 파일은 「열었다」 이벤트를 내지 않는다(이벤트 스크립트가 연 문서가 다시 이벤트를 내는 고리)
                crate::ext::scripts_host::suppress(cx, |cx| area.update(cx, |a, cx| a.open_paths(vec![full.clone()], window, cx)));
                // 연 탭은 **경로로** 찾는다. 큰 파일·느린 읽기·읽기 오류면 탭이 아직 없다 — 그때 「지금 탭」을 그 문서로 치면
                // 보던 문서에 결과가 들어가고 저장까지 된다(2026-11-11 검토). 없으면 건너뛰고 알린다.
                let same = |p: Option<&Path>| p.is_some_and(|p| p == full || std::fs::canonicalize(p).is_ok_and(|c| c == full));
                let tab = area.read(cx).tabs().iter().find(|t| same(t.read(cx).user_path().as_deref()) || same(t.read(cx).path())).cloned();
                // 플러그인이 읽은 그대로의 글(UTF-8 로 읽음) — 이것과 같으면 플러그인은 그 문서를 고치지 않았다
                let base = scripts::ops::read_document_text(&full).ok();
                let touched = base.as_ref().is_none_or(|b| *b != d.text);
                let Some(tab) = tab else {
                    if touched {
                        skipped += 1;
                        log(cx, Level::Warn, t!("scripts.open_pending", path = path.clone()));
                    }
                    continue;
                };
                by_id.push((d.id, tab.clone()));
                if !touched {
                    continue;
                }
                let editor = tab.read(cx).editor().clone();
                let now = editor.read(cx).value().to_string();
                // 앱이 푼 글이 플러그인이 읽은 글과 다르면(다른 인코딩·그 사이 바뀜) 넣지 않는다 — 넣으면 글자가 깨진다
                if base.as_ref() != Some(&now) {
                    skipped += 1;
                    log(cx, Level::Warn, t!("scripts.open_differs", path = path.clone()));
                    continue;
                }
                if let Some((range, text)) = md_studio_ai::textpos::minimal_edit(&now, &d.text) {
                    editor.update(cx, |e, cx| e.apply_edits(vec![(range, text)], window, cx));
                    undo.push((tab.downgrade(), now.clone(), d.text.clone()));
                    changed += 1;
                }
            }
        }
    }
    // document.save: 글을 넣은 뒤 저장
    let opts = lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.document.options()).unwrap_or_default();
    for s in &out.session.saves {
        let Some((_, tab)) = by_id.iter().find(|(id, _)| *id == s.doc) else { continue };
        // 스크립트가 한 저장은 저장 이벤트를 내지 않는다(저장이 저장을 부르지 않게)
        let r = crate::ext::scripts_host::suppress(cx, |cx| match &s.path {
            Some(p) => tab.update(cx, |t, cx| t.save_as(Path::new(p), &opts, cx)),
            None => tab.update(cx, |t, cx| t.save(&opts, cx)),
        });
        match r {
            Ok(()) => log(cx, Level::Info, t!("scriptmgr.saved_doc", path = s.path.clone().unwrap_or_else(|| tab.read(cx).title()))),
            Err(e) => log(cx, Level::Error, t!("scriptmgr.save_error", error = format!("{e:?}"))),
        }
    }
    // 저장소(`sc.storage`): 성공한 실행이 고친 것만 쓴다
    if out.session.storage_changed
        && let Some(map) = &out.session.storage
        && let Err(e) = scripts::storage::save(&storage_dir(cx), &meta.id, map)
    {
        log(cx, Level::Error, t!("plug.storage_error", name = name.to_string(), error = e));
    }
    // 작업 폴더 파일 쓰기(`workspace.write`)
    let (written, refused) = apply_writes(name, &out.session.writes, window, cx);
    skipped += refused;
    changed += written;
    // 발견 사항(점검형): 「점검 결과」 탭의 이 플러그인 묶음을 바꾼다
    let found = out.session.findings_reported.then(|| publish_findings(meta, &out.session, &by_id, cx));
    let outcome = Outcome {
        edited_docs: changed,
        spots: out.changed_spots(),
        found,
        dropped: out.session.findings_dropped,
        opened: opened_new,
        other: !out.session.notices.is_empty()
            || out.session.status.is_some()
            || !out.session.commands.is_empty()
            || !out.session.saves.is_empty()
            || out.session.docs.iter().any(|d| matches!(d.origin, DocOrigin::Opened(_))),
    };
    let summary = outcome.summary();
    // 메시지 창에는 기록 한 줄만(돌려준 값 JSON 은 찍지 않는다 — 결과는 문서·점검 결과 탭·새 탭에 있다)
    let secs = format!("{:.1}", meta.started.elapsed().as_secs_f64());
    log(cx, Level::Info, t!("scripts.done_log", name = name.to_string(), secs = secs, summary = summary.clone().unwrap_or_else(|| t!("scripts.nothing"))));
    note_run(&meta.id, true, summary.clone().unwrap_or_else(|| t!("scripts.nothing")), cx);
    if found.is_some_and(|n| n > 0) && !meta.quiet {
        lumi_shell::show_tool(cx, crate::ext::findings_panel::TAB);
    }
    // 되돌릴 거리(탭 편집)가 있으면 기억해 둔다 — 알림의 [되돌리기]가 쓴다
    let can_undo = !undo.is_empty();
    cx.set_global(LastEdit { name: name.to_string(), edits: undo });
    if !meta.quiet {
        // 알림 한 줄: 플러그인 자신의 알림(`sc.notify`)·상태 칸만 낸 실행이면 겹쳐 띄우지 않는다
        if let Some(text) = outcome.toast(name) {
            let n = if outcome.found.is_some_and(|n| n > 0) { Notification::warning(text.clone()) } else { Notification::success(text.clone()) };
            let n = n.id1::<ResultToast>(SharedString::from(meta.id.clone()));
            let n = if can_undo {
                n.action(|_, _, cx| {
                    Button::new("md-plugin-undo").label(t!("scripts.undo")).outline().small().on_click(cx.listener(|this, _, window, cx| {
                        this.dismiss(window, cx);
                        window.defer(cx, undo_last);
                    }))
                })
                // 버튼이 있는 알림은 자동 닫힘(5초)을 끄고 UNDO_TOAST_SECS 뒤에 직접 닫는다(Ctrl+Z 로도 같은 편집이 한 번에 되돌려진다)
                .autohide(false)
            } else {
                n
            };
            cx.set_global(LastToast(text));
            window.push_notification(n, cx);
            if can_undo {
                let generation = cx.try_global::<UndoToastGen>().map_or(0, |g| g.0) + 1;
                cx.set_global(UndoToastGen(generation));
                let key = SharedString::from(meta.id.clone());
                let handle = window.window_handle();
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(Duration::from_secs(UNDO_TOAST_SECS)).await;
                    let _ = handle.update(cx, |_, window, cx| {
                        if cx.try_global::<UndoToastGen>().is_some_and(|g| g.0 == generation) {
                            window.remove_notification1::<ResultToast>(key, cx);
                        }
                    });
                })
                .detach();
            }
        }
    }
    if skipped > 0 {
        window.push_notification(Notification::warning(t!("scripts.skipped", count = skipped as i64)), cx);
    }
    // 호스트 API 요청: 명령 실행 → 상태 칸 → 알림
    crate::ext::scripts_host::apply_requests(&meta.id, name, &out.session, meta.quiet, window, cx);
}

// ───────────────────────────── 결과 보이기(2026-11-14) ─────────────────────────────
//
// 결과의 종류마다 알맞은 곳에 보인다(사용자: 「결과가 로그창에만 보이니 효용이 없다」):
// - 문서를 고친 실행 → 문서에 넣고(편집 한 번) 알림 「표 정렬: 3곳을 고쳤습니다」 + [되돌리기]. 바뀐 것이 없으면 「바꿀 곳이 없습니다」.
// - 점검형(`sc.findings.add`) → 아래 도크 「점검 결과」 탭에 플러그인 이름으로 묶어서, 알림 「그림 점검: 문제 4개」.
// - 보고서·새 문서(`document.new`) → 새 탭(제목 = 플러그인이 준 것), 알림 「결과를 새 탭으로 열었습니다」.
// - 메시지 창에는 기록 한 줄(이름·걸린 시간·요약)과 `console.*` 만.

/// 결과 알림의 종류(같은 플러그인을 다시 실행하면 앞의 알림을 바꾼다).
struct ResultToast;

/// 「실행 중…」 알림의 종류(끝나면 닫는다).
struct RunningToast;

/// 「실행 중…」 알림을 띄워 둔 동안만 있다(시험이 본다).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct RunningShown(pub bool);
impl Global for RunningShown {}

/// 이보다 오래 걸리는 실행만 「실행 중…」 알림을 띄운다.
pub(crate) const RUNNING_TOAST_DELAY: Duration = Duration::from_millis(600);
/// 일반 알림이 떠 있는 시간(gpui-component 알림의 기본 자동 닫힘).
#[cfg(test)]
pub(crate) const TOAST_SECS: u64 = 5;
/// [되돌리기]가 붙은 알림이 떠 있는 시간 — 눌러 볼 틈을 준다.
pub(crate) const UNDO_TOAST_SECS: u64 = 12;

/// 가장 나중에 띄운 [되돌리기] 알림의 번호(옛 알림의 닫기 타이머가 새 알림을 닫지 않게).
#[derive(Default)]
struct UndoToastGen(u64);
impl Global for UndoToastGen {}

/// 마지막 실행이 고친 탭들(알림의 [되돌리기]).
#[derive(Default)]
pub(crate) struct LastEdit {
    name: String,
    edits: Vec<(WeakEntity<crate::tab::MdTab>, String, String)>,
}
impl Global for LastEdit {}

/// 마지막 결과 알림 글(시험).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct LastToast(pub String);
impl Global for LastToast {}

/// 시험: 마지막 결과 알림 글.
#[cfg(test)]
pub(crate) fn last_toast(cx: &App) -> Option<String> {
    cx.try_global::<LastToast>().map(|t| t.0.clone())
}

/// 한 실행의 결과 요약.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Outcome {
    /// 고친 문서 수(탭 편집 + 작업 폴더 파일 쓰기).
    pub edited_docs: usize,
    /// 플러그인이 알린 고친 곳 수(`changed`).
    pub spots: Option<u64>,
    /// 점검했나(`Some`) — 발견 사항 수.
    pub found: Option<usize>,
    /// 한도를 넘어 버린 발견 사항 수.
    pub dropped: usize,
    /// 새로 연 탭 수(`document.new`).
    pub opened: usize,
    /// 그 밖의 일을 했나(알림·상태 칸·앱 명령·저장·파일 열기) — 했으면 「바꿀 곳이 없습니다」를 띄우지 않는다.
    pub other: bool,
}

impl Outcome {
    fn parts(&self) -> Vec<String> {
        let mut v = Vec::new();
        if self.edited_docs > 0 {
            v.push(match self.spots {
                Some(n) => t!("scripts.fixed_spots", count = n as i64),
                None if self.edited_docs == 1 => t!("scripts.fixed_doc"),
                None => t!("scripts.fixed_docs", count = self.edited_docs as i64),
            });
        }
        match self.found {
            Some(0) => v.push(t!("scripts.found_none")),
            Some(n) => v.push(t!("scripts.found", count = (n + self.dropped) as i64)),
            None => {}
        }
        match self.opened {
            0 => {}
            1 => v.push(t!("scripts.opened_one")),
            n => v.push(t!("scripts.opened_many", count = n as i64)),
        }
        v
    }

    /// 메시지 창·최근 실행에 적을 요약(한 일이 없으면 `None`).
    pub(crate) fn summary(&self) -> Option<String> {
        let p = self.parts();
        (!p.is_empty()).then(|| p.join(" · "))
    }

    /// 알림 글. 고치지도·점검하지도·열지도 않았고 다른 일(알림·상태 칸 …)도 없으면 「바꿀 곳이 없습니다」, 다른 일만 했으면 `None`.
    pub(crate) fn toast(&self, name: &str) -> Option<String> {
        match self.summary() {
            Some(s) => Some(t!("scripts.result", name = name.to_string(), summary = s)),
            None if !self.other => Some(t!("scripts.result", name = name.to_string(), summary = t!("scripts.nothing"))),
            None => None,
        }
    }
}

/// 발견 사항을 「점검 결과」 탭의 그 플러그인 묶음으로 넣는다(문서 번호 → 탭). 항목 수.
fn publish_findings(meta: &RunMeta, s: &Session, by_id: &[(i64, Entity<crate::tab::MdTab>)], cx: &mut App) -> usize {
    use crate::ext::findings_panel::{Group, Item, replace_group, severity_of};
    let items: Vec<Item> = s
        .findings
        .iter()
        .map(|f| {
            let tab = f.doc.and_then(|id| by_id.iter().find(|(d, _)| *d == id).map(|(_, t)| t.clone()));
            let path = f.path.as_ref().map(|p| plain_path(PathBuf::from(p)));
            let label = match (&path, &tab) {
                (Some(p), _) => p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.display().to_string()),
                (None, Some(t)) => t.read(cx).title(),
                (None, None) => String::new(),
            };
            Item { severity: severity_of(&f.severity), message: f.message.clone(), path, label, line: f.line, column: f.column, tab: tab.map(|t| t.downgrade()) }
        })
        .collect();
    let time = chrono::Local::now().format("%H:%M:%S").to_string();
    replace_group(Group { id: scripts::id_key(&meta.id), name: meta.name.clone(), time, items, dropped: s.findings_dropped }, cx)
}

/// 마지막 실행이 고친 탭들을 되돌린다(알림의 [되돌리기]). 그 뒤 사용자가 고친 탭은 건드리지 않고 알린다. 되돌린 것도 편집 한 번이라
/// 실행 취소(Ctrl+Z)로 다시 넣을 수 있다.
pub(crate) fn undo_last(window: &mut Window, cx: &mut App) {
    let Some(last) = cx.try_global::<LastEdit>().map(|l| (l.name.clone(), l.edits.clone())) else { return };
    let (name, edits) = last;
    if edits.is_empty() {
        return;
    }
    cx.set_global(LastEdit::default());
    let (mut done, mut stale) = (0, 0);
    for (tab, before, after) in edits {
        let Some(tab) = tab.upgrade().filter(|t| AreaHandle::get(cx).is_some_and(|a| a.read(cx).tabs().contains(t))) else {
            stale += 1;
            continue;
        };
        let editor = tab.read(cx).editor().clone();
        if editor.read(cx).value().to_string() != after {
            stale += 1;
            continue;
        }
        if let Some((range, text)) = md_studio_ai::textpos::minimal_edit(&after, &before) {
            editor.update(cx, |e, cx| e.apply_edits(vec![(range, text)], window, cx));
        }
        done += 1;
    }
    if done > 0 {
        log(cx, Level::Info, t!("scripts.undone", name = name.clone()));
        window.push_notification(Notification::info(t!("scripts.undone", name = name.clone())), cx);
    }
    if stale > 0 {
        log(cx, Level::Warn, t!("scripts.undo_stale", name = name.clone(), count = stale as i64));
        window.push_notification(Notification::warning(t!("scripts.undo_stale", name = name, count = stale as i64)), cx);
    }
}

/// `workspace.write` 요청을 반영한다: 탭으로 열려 있는 파일은 편집기에 한 번의 편집으로 넣고 저장(그 사이 고쳤으면 건너뜀),
/// 열려 있지 않은 파일은 디스크에 쓴다(`md_studio_scripts::workspace::apply_write` — 읽은 뒤 바뀌었으면 쓰지 않는다). (쓴 수, 건너뛴 수).
fn apply_writes(name: &str, writes: &[scripts::FileWrite], window: &mut Window, cx: &mut App) -> (usize, usize) {
    let (mut written, mut refused) = (0, 0);
    let opts = lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.document.options()).unwrap_or_default();
    for w in writes {
        let shown = w.path.display().to_string();
        // 같은 파일이면 표기가 달라도 그 탭(작업 폴더 목록은 실제 경로 — 맥 `/var` → `/private/var` 처럼 탭 경로와 표기가 다를 수 있다)
        let tab = AreaHandle::get(cx).and_then(|a| {
            a.read(cx).tabs().iter().find(|t| t.read(cx).path().is_some_and(|p| crate::bundle_save::same_file(p, &w.path))).cloned()
        });
        let r: Result<bool, String> = match tab {
            Some(tab) => {
                let editor = tab.read(cx).editor().clone();
                let now = editor.read(cx).value().to_string();
                if tab.read(cx).is_dirty() || scripts::workspace::digest(&now.replace("\r\n", "\n")) != w.base {
                    Err(t!("plug.write_open_changed", path = shown.clone()))
                } else if let Some((range, text)) = md_studio_ai::textpos::minimal_edit(&now, &w.text) {
                    editor.update(cx, |e, cx| e.apply_edits(vec![(range, text)], window, cx));
                    crate::ext::scripts_host::suppress(cx, |cx| tab.update(cx, |t, cx| t.save(&opts, cx))).map(|_| true).map_err(|e| format!("{e:?}"))
                } else {
                    Ok(false)
                }
            }
            None => scripts::workspace::apply_write(w),
        };
        match r {
            Ok(true) => {
                written += 1;
                log(cx, Level::Info, t!("plug.file_written", name = name.to_string(), path = shown));
            }
            Ok(false) => {}
            Err(e) => {
                refused += 1;
                log(cx, Level::Warn, t!("plug.file_skipped", name = name.to_string(), error = e));
            }
        }
    }
    (written, refused)
}

// ───────────────────────────── 그리기 ─────────────────────────────

/// 권한 배지: 읽기·고치기·문서 만들기는 보통, 네트워크·비밀값·다른 확장 부르기는 경고 색.
pub(crate) fn perm_badges(m: &Manifest) -> Vec<(String, chrome::Tone)> {
    use chrome::Tone;
    let mut v: Vec<(String, Tone)> = Vec::new();
    let has = |p: &str| m.permissions.iter().any(|x| x == p || p.starts_with(&format!("{x}.")));
    if has("text.read") {
        v.push((t!("scriptmgr.perm_read"), Tone::Neutral));
    }
    if has("text.write") {
        v.push((t!("scriptmgr.perm_write"), Tone::Neutral));
    }
    // 문서 파일 열기·저장은 작업 폴더의 다른 파일에 닿는다 — 경고 색(2026-11-15 보안 점검 H3)
    if has("document.read") {
        v.push((t!("scriptmgr.perm_doc_open"), Tone::Warning));
    }
    if has("document.write") {
        v.push((t!("scriptmgr.perm_docs"), Tone::Warning));
    }
    if !m.network.is_empty() {
        v.push((t!("scriptmgr.perm_net"), Tone::Warning));
    }
    if !m.secrets.is_empty() {
        v.push((t!("scriptmgr.perm_secret"), Tone::Warning));
    }
    if !m.calls.is_empty() {
        v.push((t!("scriptmgr.perm_calls"), Tone::Warning));
    }
    if has("app.read") {
        v.push((t!("scripthost.perm_app"), Tone::Neutral));
    }
    if has("app.commands") {
        v.push((t!("scripthost.perm_commands"), Tone::Warning));
    }
    if has("ui.status") {
        v.push((t!("scripthost.perm_status"), Tone::Neutral));
    }
    if has("storage") {
        v.push((t!("plug.perm_storage"), Tone::Neutral));
    }
    if has("workspace.read") {
        v.push((t!("plug.perm_ws_read"), Tone::Neutral));
    }
    if has("workspace.write") {
        v.push((t!("plug.perm_ws_write"), Tone::Warning));
    }
    if !m.events.is_empty() {
        v.push((t!("scripthost.perm_events"), Tone::Warning));
    }
    v
}

/// 시험: 출력 판 줄들.
#[cfg(test)]
pub(crate) fn log_for_test(cx: &App) -> Vec<String> {
    cx.try_global::<ScriptLog>().map(|l| l.0.iter().map(|(_, _, t)| t.clone()).collect()).unwrap_or_default()
}

/// 시험: 실행 확인·입력 창 없이 바로 실행한다(폴더의 스크립트 하나).
#[cfg(test)]
pub(crate) fn run_for_test(dir: &Path, op: &str, args: serde_json::Value, window: &mut Window, cx: &mut App) {
    let manifest = scripts::load_manifest(dir).unwrap();
    start(dir.to_path_buf(), manifest, op.to_string(), args, NetOptions::default(), None, window, cx);
}

/// 이 플러그인을 부르는 키(칸 명령에 묶인 키, 없으면 `None`).
pub(crate) fn key_hint(id: &str, cx: &App) -> Option<String> {
    let slot = scripts_slots::slot_of(id, cx)?;
    let keys = lumi_shell::keymap::current_keystrokes(cx, &format!("script.run_{slot}"));
    keys.first().map(|k| lumi_shell::keymap::display(k))
}


#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::{Entry, visible};
    use md_studio_scripts::{Found, Manifest};

    fn entry(id: &str, builtin: bool) -> Entry {
        let manifest = Ok(Manifest { id: id.into(), ..Default::default() });
        Entry { found: Found { dir: format!("{}/{id}.js", if builtin { "b" } else { "m" }).into(), manifest }, builtin, shadows: false }
    }

    fn ids(v: &[Entry]) -> Vec<(String, bool, bool)> {
        v.iter().map(|e| (e.found.manifest.as_ref().unwrap().id.clone(), e.builtin, e.shadows)).collect()
    }

    /// 사본이 원본을 가리고(대소문자 무시), 숨긴 기본 플러그인은 빠진다. 숨겨도 사본은 보인다.
    #[test]
    fn copies_hide_originals_and_hidden_builtins_drop_out() {
        let all = vec![entry("a", true), entry("b", true), entry("c", true), entry("A", false), entry("d", false)];
        let v = visible(all.clone(), &[]);
        assert_eq!(ids(&v), vec![("b".into(), true, false), ("c".into(), true, false), ("A".into(), false, true), ("d".into(), false, false)]);
        let v = visible(all, &["B".into(), "a".into(), "zzz".into()]);
        assert_eq!(ids(&v), vec![("c".into(), true, false), ("A".into(), false, true), ("d".into(), false, false)]);
    }
}
