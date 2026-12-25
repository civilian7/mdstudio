//! 플러그인 묶음 `.lumiplugin` 내보내기·설치(docs/71 11.7절). 규칙·풀기 안전은 툴킷 독립 `md_studio_scripts::package`.
//!
//! - **내보내기**: 매니저 도구 줄·줄 우클릭 메뉴 [내보내기...] → 저장 창(기본 이름 `<id>-<판>.lumiplugin`).
//! - **설치**: 매니저 위 도구 줄 [설치...]·명령 팔레트 「플러그인 설치」(`plugin.install`) → 열기 창, 또는 `.lumiplugin` 을 앱 창·탐색기에서
//!   열기(끌어 놓기·더블클릭 — `DocArea::open_paths` 가 문서 대신 이리로 보낸다). OS 파일 연결(설정 > 문서 > 파일 연결의
//!   `.lumiplugin` 체크, 2026-11-14)로 두 번 클릭하면 시작 인자·둘째 실행 경로에서 [`split_packages`] 가 갈라 같은 확인으로 보낸다.
//! - **설치 전 확인**(TaskDialog, [`confirm`]): 이름·판·만든 이·요구 권한·접속할 곳·이벤트 선언, 같은 id 가 있으면 판 견주기(올림·같음·내림),
//!   기본 플러그인을 가리게 되면 그 안내, 「자세히 보기」에 코드 앞부분. 기본 단추는 [취소]가 아니라 [설치] — 다만 이벤트·앱 명령·파일 쓰기를
//!   가진 묶음은 [취소]가 기본(묻지 않고 도는 플러그인을 Enter 한 번에 들이지 않게).
//! - **신뢰는 주지 않는다**: 설치한 플러그인은 처음 실행할 때 늘 하던 실행 확인을 받는다(덮어쓰면 지문이 바뀌어 다시 묻는다).

use std::path::{Path, PathBuf};

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_script::Level;
use lumi_shell::msgbox::{self, Buttons, MsgButton, MsgKind, Role, TaskDialog, TaskResult};
use md_studio_scripts::package::{self, Package};

use crate::ext::scripts_ui;

/// `.lumiplugin` 파일인가.
pub(crate) fn is_package(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(package::EXT))
}

/// (플러그인 묶음 파일, 나머지). 시작 인자·둘째 실행이 넘긴 경로(파일 연결로 `.lumiplugin` 을 두 번 클릭)를 문서보다 먼저 가른다.
pub(crate) fn split_packages(paths: Vec<PathBuf>) -> (Vec<PathBuf>, Vec<PathBuf>) {
    paths.into_iter().partition(|p| is_package(p) && p.is_file())
}

/// 묶음마다 설치 확인 상자를 띄운다(차례대로 — 확인 없이 설치하지 않고, 실행 허락도 주지 않는다).
pub(crate) fn install_all(packages: Vec<PathBuf>, window: &mut Window, cx: &mut App) {
    for pkg in packages {
        window.defer(cx, move |window, cx| install_from(pkg, window, cx));
    }
}

/// 내보낼 때 쓸 기본 파일 이름(`<id>-<판>.lumiplugin`).
pub(crate) fn default_name(m: &md_studio_scripts::Manifest) -> String {
    if m.version.trim().is_empty() { format!("{}.{}", m.id, package::EXT) } else { format!("{}-{}.{}", m.id, m.version.trim(), package::EXT) }
}

/// [내보내기...]: 저장 창 → 묶는다.
pub(crate) fn export_with_dialog(dir: PathBuf, window: &mut Window, cx: &mut App) {
    let manifest = match md_studio_scripts::load_manifest(&dir) {
        Ok(m) => m,
        Err(e) => {
            msgbox::quick::show_error(t!("plugpkg.export_title"), t!("plugpkg.export_error", error = e), window, cx);
            return;
        }
    };
    let start = dirs_home().unwrap_or_else(|| scripts_ui::folder(cx));
    let rx = cx.prompt_for_new_path(&start, Some(&default_name(&manifest)));
    window
        .spawn(cx, async move |cx| {
            let Some(mut out) = rx.await.ok().and_then(|r| r.ok()).flatten() else { return };
            if !is_package(&out) {
                out.set_extension(package::EXT);
            }
            let _ = cx.update(|window, cx| export_to(&dir, &out, window, cx));
        })
        .detach();
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).map(|h| h.join("Documents")).filter(|d| d.is_dir())
}

/// 묶어서 `out` 에 쓴다(알림·메시지 창에 결과).
pub(crate) fn export_to(dir: &Path, out: &Path, window: &mut Window, cx: &mut App) -> bool {
    match package::export(dir, out) {
        Ok(meta) => {
            scripts_ui::log(cx, Level::Info, t!("plugpkg.exported_log", name = meta.name.clone(), path = out.display().to_string(), sha = meta.sha256[..16].to_string()));
            window.push_notification(Notification::success(t!("plugpkg.exported", name = meta.name, path = out.display().to_string())), cx);
            true
        }
        Err(e) => {
            msgbox::quick::show_error(t!("plugpkg.export_title"), t!("plugpkg.export_error", error = e), window, cx);
            false
        }
    }
}

/// [설치...]: 열기 창 → [`install_from`].
pub(crate) fn pick_and_install(window: &mut Window, cx: &mut App) {
    let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(t!("plugpkg.pick").into()) });
    window
        .spawn(cx, async move |cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(p) = paths.into_iter().next()
            {
                let _ = cx.update(|window, cx| install_from(p, window, cx));
            }
        })
        .detach();
}

/// 묶음을 읽어 검사하고 설치 확인을 띄운다(읽지 못하면 오류 상자 — 무엇이 문제인지 자세히 보기에). 자료 묶음(`kind = "pack"`)은
/// 자료 묶음 확인(`data_pack::confirm`)으로 — 같은 `.lumiplugin`, 같은 진입(설치 버튼·끌어 놓기·파일 연결).
pub(crate) fn install_from(path: PathBuf, window: &mut Window, cx: &mut App) {
    match package::open(&path, crate::ext::data_pack::keymap_check) {
        Ok(package::Opened::Plugin(pkg)) => confirm(path, pkg, window, cx),
        Ok(package::Opened::Pack(_)) if !crate::ext::data_pack::enabled() => {
            // 자료 묶음은 이 판에서 숨겼다(2026-11-14) — 풀지 않고 안내만
            msgbox::quick::show_error(t!("plugpkg.install_title"), t!("pack.disabled", name = file_name(&path)), window, cx);
        }
        Ok(package::Opened::Pack(p)) => crate::ext::data_pack::confirm(crate::ext::data_pack::Source::File(path), p, window, cx),
        Err(e) => {
            scripts_ui::log(cx, Level::Error, t!("plugpkg.bad_log", path = path.display().to_string(), error = e.clone()));
            msgbox::quick::show_error_detail(t!("plugpkg.install_title"), t!("plugpkg.bad", name = file_name(&path)), e, window, cx);
        }
    }
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// 확인 상자에 보일 사실들(그리기와 시험이 같이 쓴다).
#[derive(Clone, Debug, Default)]
pub(crate) struct InstallFacts {
    pub instruction: String,
    pub content: String,
    /// 묻지 않고 돌거나 파일·앱을 고치는 묶음 — 기본 단추를 [취소]로.
    pub risky: bool,
    /// 같은 id 가 이미 내 플러그인에 있다.
    pub replaces: bool,
}

/// 확인 상자 글: 지시문(이름·판), 본문(만든 이 · 할 수 있는 일 · 접속할 곳 · 자동 실행 · 바꾸는 것).
pub(crate) fn facts(pkg: &Package, mine: &Path, builtin_ids: &[String]) -> InstallFacts {
    let m = &pkg.manifest;
    let version = if m.version.trim().is_empty() { "—".to_string() } else { m.version.clone() };
    let instruction = t!("plugpkg.ask", name = m.display_name().to_string(), version = version.clone());
    let mut lines = Vec::new();
    if !m.author.trim().is_empty() {
        lines.push(format!("{}: {}", t!("plugpkg.author"), m.author));
    }
    lines.push(format!("{}: {}", t!("plugpkg.id"), m.id));
    let can: Vec<String> = scripts_ui::perm_badges(m).into_iter().map(|(t, _)| t).collect();
    lines.push(format!("{}: {}", t!("plug.can"), if can.is_empty() { t!("scripts.no_perms") } else { can.join(", ") }));
    if !m.network.is_empty() {
        lines.push(format!("{}: {}", t!("scriptmgr.network"), scripts_ui::network_text(m)));
    }
    if !m.secrets.is_empty() {
        lines.push(format!("{}: {}", t!("scriptmgr.secrets"), m.secrets.iter().map(|s| if s.title.is_empty() { s.name.clone() } else { s.title.clone() }).collect::<Vec<_>>().join(", ")));
    }
    if !m.calls.is_empty() {
        lines.push(format!("{}: {}", t!("scriptmgr.calls"), m.calls.join(", ")));
        lines.push(t!("scriptmgr.calls_scope"));
    }
    if !m.events.is_empty() {
        lines.push(t!("scripthost.trust_events", events = m.events.iter().map(|h| h.on.clone()).collect::<Vec<_>>().join(", ")));
    }
    let installed = package::target_of(pkg, mine).ok().and_then(|(_, old)| old);
    let replaces = installed.is_some();
    if let Some(old) = &installed {
        let key = match package::compare_versions(&m.version, &old.version) {
            std::cmp::Ordering::Greater => "plugpkg.upgrade",
            std::cmp::Ordering::Equal => "plugpkg.same",
            std::cmp::Ordering::Less => "plugpkg.downgrade",
        };
        lines.push(t!(key, old = if old.version.is_empty() { "—".to_string() } else { old.version.clone() }));
    } else if builtin_ids.iter().any(|b| b.eq_ignore_ascii_case(&m.id)) {
        lines.push(t!("plugpkg.shadows"));
    }
    // 문서 저장(작업 폴더에 새 파일)·다른 플러그인 부르기(그 플러그인의 접속 권한을 빌린다)도 위험 쪽(2026-11-15 보안 점검 H3·M6)
    let risky = !m.events.is_empty()
        || m.allows("app.commands")
        || m.allows("workspace.write")
        || m.allows("document.write")
        || !m.calls.is_empty()
        || m.network_any()
        || !m.secrets.is_empty();
    InstallFacts { instruction, content: lines.join("\n"), risky, replaces }
}

/// 「자세히 보기」에 보일 코드(앞 80줄).
fn code_preview(pkg: &Package) -> String {
    let text = pkg.entry_text().replace("\r\n", "\n");
    let mut out: String = text.lines().take(80).collect::<Vec<_>>().join("\n");
    if text.lines().count() > 80 {
        out.push_str("\n…");
    }
    out
}

/// 설치 확인 상자 → [설치]면 설치하고 매니저에서 고른다.
fn confirm(path: PathBuf, pkg: Package, window: &mut Window, cx: &mut App) {
    let mine = scripts_ui::folder(cx);
    let builtin: Vec<String> = scripts_ui::discover_raw(cx).into_iter().filter(|e| e.builtin).filter_map(|e| e.found.manifest.ok().map(|m| m.id)).collect();
    let f = facts(&pkg, &mine, &builtin);
    let code = code_preview(&pkg);
    let (instruction, content) = (f.instruction.clone(), f.content.clone());
    let install_label = if f.replaces { "plugpkg.replace_btn" } else { "plugpkg.install_btn" };
    let dialog = TaskDialog::task("HelpScripts", || t!("plugpkg.install_title"))
        .icon(if f.risky { MsgKind::Warning } else { MsgKind::Question })
        .instruction(move || instruction.clone())
        .content(move || content.clone())
        .expanded(move || code.clone())
        .detail(|| t!("plugpkg.footer"))
        .buttons(Buttons::Custom(vec![
            MsgButton::new("install", move || t!(install_label), Role::Primary).selector("plugpkg-install"),
            MsgButton::standard(msgbox::CANCEL, Role::Cancel),
        ]))
        .default_button(if f.risky { msgbox::CANCEL } else { "install" })
        .on_task_result(move |r: &TaskResult, window, cx| {
            if r.button.as_ref() == "install" {
                install_now(&path, &pkg, window, cx);
            }
        });
    dialog.open(window, cx);
}

/// 확인 뒤 설치(실행 허락은 주지 않는다). 설치한 자리.
pub(crate) fn install_now(path: &Path, pkg: &Package, window: &mut Window, cx: &mut App) -> Option<PathBuf> {
    let mine = scripts_ui::folder(cx);
    match package::install(pkg, &mine) {
        Ok(at) => {
            let name = pkg.manifest.display_name().to_string();
            scripts_ui::log(cx, Level::Info, t!("plugpkg.installed_log", name = name.clone(), from = path.display().to_string(), to = at.display().to_string()));
            window.push_notification(Notification::success(t!("plugpkg.installed", name = name)), cx);
            crate::ext::scripts_slots::refresh(cx);
            crate::ext::plugin_manager::show(Some(&at), cx);
            Some(at)
        }
        Err(e) => {
            msgbox::quick::show_error(t!("plugpkg.install_title"), t!("plugpkg.install_error", error = e), window, cx);
            None
        }
    }
}

// ── 선언 파일(sc.d.ts) ───────────────────────────────────────────────────

/// `sc` API 의 TypeScript 선언(`resources/plugins-ref/sc.d.ts` — 표 `scref.toml`·기능 이름 `OPS` 와 시험으로 맞춘다).
pub(crate) const DTS: &str = include_str!("../../resources/plugins-ref/sc.d.ts");

/// 내 플러그인 폴더의 `_types/sc.d.ts`(`_` 로 시작하는 폴더는 목록에 들지 않는다). 다르면 새로 쓴다 — 바깥 편집기(VS Code 등)가
/// 플러그인 파일 머리의 `/// <reference path="./_types/sc.d.ts" />` 로 완성·검사에 쓴다.
pub(crate) fn write_dts(cx: &App) -> Option<PathBuf> {
    let path = scripts_ui::folder(cx).join("_types").join("sc.d.ts");
    if std::fs::read_to_string(&path).ok().as_deref() != Some(DTS) {
        std::fs::create_dir_all(path.parent()?).ok()?;
        lumi_atomic::atomic_write(&path, DTS.as_bytes()).ok()?;
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::DTS;

    /// 선언 파일이 기능 이름 표(`OPS`)·API 표(`scref.toml`)와 어긋나지 않는다: 모든 기능 이름이 `ScOp` 에, 표의 `sc.*` 항목과
    /// `sc.<묶음>.<함수>` 가 선언에 있다.
    #[test]
    fn dts_covers_every_op_and_api_entry() {
        for op in md_studio_scripts::OPS {
            assert!(DTS.contains(&format!("'{op}'")), "sc.d.ts 에 기능 이름 '{op}' 이 없다");
        }
        let table = include_str!("../../resources/plugins-ref/scref.toml");
        let api: Vec<String> = table.lines().filter_map(|l| l.trim().strip_prefix("name = \"").and_then(|r| r.strip_suffix('"')).map(str::to_string)).collect();
        assert!(api.len() > 20, "표 항목 {}", api.len());
        for name in api {
            // `sc.operation` → `operation(`, `storage.get` → `interface ScStorage` 안의 `get(`
            let (owner, member) = name.rsplit_once('.').unwrap_or(("", name.as_str()));
            let member = member.trim();
            if member.contains(' ') || owner.is_empty() && matches!(member, "sc" | "fetch") {
                continue;
            }
            assert!(DTS.contains(&format!("{member}(")) || DTS.contains(&format!("{member}:")) || DTS.contains(&format!("readonly {member}")), "sc.d.ts 에 {name} 이 없다");
        }
        // 권한 이름도 선언에(`@permissions` 완성용 형)
        for p in md_studio_scripts::PERMISSIONS {
            assert!(DTS.contains(&format!("'{p}'")), "권한 '{p}'");
        }
        for e in md_studio_scripts::EVENTS {
            assert!(DTS.contains(&format!("'{e}'")), "이벤트 '{e}'");
        }
    }

    /// 내보내기 이름.
    #[test]
    fn default_export_name_has_id_and_version() {
        let m = md_studio_scripts::Manifest { id: "word-goal".into(), version: "1.2.0".into(), ..Default::default() };
        assert_eq!(super::default_name(&m), "word-goal-1.2.0.lumiplugin");
        assert!(super::is_package(std::path::Path::new("C:/x/A.LumiPlugin")));
    }
}
