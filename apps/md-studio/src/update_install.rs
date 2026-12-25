//! 업데이트 내려받기·검증·적용(묶음 L, 원본 `LumiMD.Updater`의 내려받아 바꾸기). SQLStudio `src/update/install.rs`(docs/50)와 같은
//! `lumi-update` 길을 앱 이름 `MDStudio`로 쓴다(`AppIdentity`).
//!
//! - **서명 필수**: `[update] public_key`가 있고 `SHA256SUMS.sig`가 그 키로 검증된 릴리스만 내려받아 바꾼다.
//!   키가 없거나 검증하지 못하면 [릴리스 페이지 열기]만 보인다(서명 없는 판을 묻고 까는 길은 두지 않는다).
//! - 차례: 받기(`<설정 폴더>/update/<판>/download`) → 해시 → 풀기·배치·PE 검사(`payload`) → 계획(`plan.json`) →
//!   [지금 다시 시작]이면 기존 종료 흐름(저장 확인)을 지나 끝날 때 보조 실행(지금 실행 파일 사본 `--apply-update`)을 띄운다.
//! - 디버그 빌드는 설치 폴더를 바꾸지 않는다(`MDSTUDIO_UPDATE_DEV=1`이면 허용).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui_kit::component::button::Button;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{WindowExt as _, v_flex};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit;
use lumi_update::apply;
use lumi_update::install::Progress;
use lumi_update::github::GithubFetched;
use lumi_update::stage::{self, StageError};
use lumi_update::{AppIdentity, Signed};

/// 이 앱의 업데이트 이름표(자산 `MDStudio-<판>-<플랫폼>.zip`, 실행 파일 `MDStudio.exe`). 배포 폴더(`tools/build/mdstudio-dist.ps1`)에
/// 든 실행 확장자 파일은 MCP 다리와 기본 플러그인 `.js` 뿐이다 — 늘면 여기에 더한다(아래 시험이 실제 자료·zip 으로 본다).
pub(crate) const APP: AppIdentity = AppIdentity::new(crate::APP_NAME, &["MDStudio.MCP.exe"]).with_script_dir("resources/plugins");
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq, Eq)]
enum Phase {
    Idle,
    Working { verifying: bool, got: u64, total: Option<u64>, version: String },
    Ready { plan: PathBuf, version: String },
}

struct Install {
    phase: Phase,
    cancel: Arc<AtomicBool>,
    quit_hook: bool,
    /// 받는 릴리스의 내역(Markdown) — 준비되면 파일로 남겨 다음 시작이 연다(원본 `ShowUpdateNotes`).
    notes: String,
}

impl Default for Install {
    fn default() -> Self {
        Self { phase: Phase::Idle, cancel: Arc::new(AtomicBool::new(false)), quit_hook: false, notes: String::new() }
    }
}

/// 업데이트 내역 파일(다음 시작이 연다). 판마다 하나.
fn notes_file(root: &std::path::Path, version: &str) -> PathBuf {
    root.join(format!("release-notes-{version}.md"))
}

/// 업데이트를 적용하러 끝낼 차례(준비됨): 새 판 번호·내역을 남긴다(원본 `updateNotesVersion` — 다시 뜬 뒤 내역을 연다).
pub(crate) fn remember_notes(root: &std::path::Path, version: &str, notes: &str, cx: &mut App) {
    let body = format!("# {}\n\n{}\n", t!("mdp15.notes.title", version = version.to_string()), notes.trim());
    if let Err(e) = std::fs::create_dir_all(root).and_then(|_| std::fs::write(notes_file(root, version), body)) {
        log::warn!("업데이트 내역 파일을 쓰지 못했다: {e}");
    }
    let v = version.to_string();
    lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| p.ext.update.notes_version = v.clone());
}

/// 적용을 거두면 예약도 거둔다(원본: 닫기를 취소하면 `UpdateNotesVersion := ''`).
fn forget_notes(cx: &mut App) {
    lumi_shell::update_app_prefs::<crate::Prefs>(cx, |p| p.ext.update.notes_version.clear());
}

/// 시작할 때: 남긴 판 이상으로 떴으면 내역 파일을 읽기 전용 탭으로 열고 예약을 지운다. 아직 그 판이 아니면(적용 실패 등) 남겨 둔다.
/// 연 내역 파일 경로를 돌려준다(시험).
pub(crate) fn show_notes_if_updated(running: &str, root: &std::path::Path, cx: &mut App) -> Option<PathBuf> {
    let pending = crate::ext::ext_prefs::ext(cx).update.notes_version.trim().to_string();
    if pending.is_empty() || crate::ext::update_ui::is_newer(running, &pending, "") {
        return None;
    }
    forget_notes(cx);
    let file = notes_file(root, &pending);
    if !file.is_file() {
        log::info!("업데이트 내역 파일이 없다: {}", file.display());
        return None;
    }
    let open = file.clone();
    crate::with_window(cx, move |window, cx| {
        let Some(area) = crate::area::AreaHandle::get(cx) else { return };
        area.update(cx, |a, cx| a.open_paths(vec![open], window, cx));
        crate::cmd_gaps::make_active_read_only(cx);
    });
    Some(file)
}

impl Global for Install {}

fn install(cx: &mut App) -> &mut Install {
    if cx.try_global::<Install>().is_none() {
        cx.set_global(Install::default());
    }
    cx.global_mut::<Install>()
}

fn phase(cx: &App) -> Phase {
    cx.try_global::<Install>().map_or(Phase::Idle, |i| i.phase.clone())
}

/// 앱을 띄우기 전에: `--apply-update <plan>`이면 적용만 하고 끝낼 종료 코드.
pub(crate) fn run_apply_mode_if_requested() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let plan = apply::requested(&args)?;
    Some(apply::run(&plan))
}

/// 설치 폴더(쓸 수 있을 때만). 디버그 빌드·다른 OS 는 `None`.
fn install_dir() -> Option<PathBuf> {
    let dev = !cfg!(debug_assertions) || std::env::var("MDSTUDIO_UPDATE_DEV").is_ok_and(|v| v.trim() == "1");
    if !cfg!(windows) || !dev {
        return None;
    }
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    (dir.join(APP.main_exe()).is_file() && stage::dir_writable(&dir)).then_some(dir)
}

fn update_root(cx: &App) -> PathBuf {
    crate::ext::ext_prefs::config_dir(cx).join("update")
}

/// 이 릴리스를 이 자리에서 바꿀 수 있는가(서명 검증 + zip·해시 + 쓸 수 있는 설치 폴더).
pub(crate) fn can_install(g: &GithubFetched) -> bool {
    matches!(g.signed, Signed::Verified(_)) && g.installable() && install_dir().is_some()
}

/// 시작할 때: 지난 적용 결과 알림, 남은 옛 파일·낡은 스테이징 정리.
pub(crate) fn on_start(cx: &mut App) {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let msg = match apply::previous_result(&args) {
        Some(Ok(from)) => Some(Notification::success(t!("updl-applied", from = from, to = VERSION))),
        Some(Err(code)) => Some(Notification::warning(t!("updl-apply_failed", code = code))),
        None => None,
    };
    if let Some(n) = msg {
        crate::with_window(cx, move |window, cx| window.push_notification(n, cx));
    }
    let root = update_root(cx);
    show_notes_if_updated(VERSION, &root, cx);
    let dir = install_dir();
    std::thread::spawn(move || {
        if let Some(dir) = dir {
            apply::cleanup_leftovers(&root.join("pending-cleanup.json"), &dir);
        }
        stage::clean_old(&root, None);
    });
}

/// 내려받기·검증·풀기를 시작한다(백그라운드) — 진행 대화상자를 연다.
pub(crate) fn start(g: GithubFetched, window: &mut Window, cx: &mut App) {
    if !matches!(g.signed, Signed::Verified(_)) {
        // 서명 필수: 부르는 쪽이 이미 막지만 한 번 더
        window.push_notification(Notification::warning(t!("updl-unsigned")), cx);
        return;
    }
    let Some(dir) = install_dir() else {
        window.push_notification(Notification::warning(t!("updl-not_writable")), cx);
        return;
    };
    let (Some(zip), Some(sha)) = (g.zip.clone(), g.sha256.clone()) else { return };
    if matches!(phase(cx), Phase::Working { .. }) {
        open_progress(window, cx);
        return;
    }
    let root = update_root(cx);
    let version = g.release.version.to_string();
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let i = install(cx);
        i.cancel = cancel.clone();
        i.notes = lumi_update::github::sanitize_notes(&g.release.body, lumi_update::github::NOTES_MAX_CHARS);
        i.phase = Phase::Working { verifying: false, got: 0, total: Some(zip.size).filter(|n| *n > 0), version: version.clone() };
    }
    open_progress(window, cx);
    let hosts: Vec<String> = lumi_update::github::ASSET_HOSTS.iter().map(|s| s.to_string()).collect();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Progress>();
    let req = lumi_update::install::Request {
        app: APP,
        from_version: VERSION.to_string(),
        to_version: version,
        zip_name: zip.name.clone(),
        zip_url: zip.url.clone(),
        sha256: sha,
        hosts,
        install_dir: dir,
        update_root: root,
    };
    // 받기·해시·풀기·배치 검사·계획 — 차례는 공용 `lumi_update::install::prepare`
    let job = crate::ext::ai_ui::runtime().spawn(lumi_update::install::prepare(req, cancel, move |p| {
        let _ = tx.send(p);
    }));
    cx.spawn(async move |cx| {
        while let Some(p) = rx.recv().await {
            cx.update(|cx| {
                if let Phase::Working { verifying, got, total, .. } = &mut install(cx).phase {
                    match p {
                        Progress::Verify => *verifying = true,
                        Progress::Bytes(n, t) => {
                            *got = n;
                            if t.is_some() {
                                *total = t;
                            }
                        }
                    }
                }
                cx.refresh_windows();
            });
        }
        let result = job.await.unwrap_or_else(|e| Err(StageError::Io(e.to_string())));
        cx.update(|cx| finished(result, cx));
    })
    .detach();
}

fn finished(result: Result<PathBuf, StageError>, cx: &mut App) {
    let Phase::Working { version, .. } = phase(cx) else { return };
    match result {
        Ok(plan) => {
            let notes = std::mem::take(&mut install(cx).notes);
            remember_notes(&update_root(cx), &version, &notes, cx);
            install(cx).phase = Phase::Ready { plan, version };
            if !install(cx).quit_hook {
                install(cx).quit_hook = true;
                cx.on_app_quit(|cx| {
                    launch_on_quit(cx);
                    async {}
                })
                .detach();
            }
            crate::with_window(cx, |window, cx| {
                window.close_dialog(cx);
                open_ready(window, cx);
            });
        }
        Err(StageError::Cancelled) => install(cx).phase = Phase::Idle,
        Err(e) => {
            log::warn!("업데이트 준비 실패: {e}");
            install(cx).phase = Phase::Idle;
            let msg = error_text(&e);
            crate::with_window(cx, move |window, cx| {
                window.close_dialog(cx);
                window.push_notification(Notification::error(t!("updl-failed", reason = msg)), cx);
            });
        }
    }
    cx.refresh_windows();
}

fn error_text(e: &StageError) -> String {
    match e {
        StageError::Hash { .. } => t!("updl-err_hash"),
        StageError::Zip(_) | StageError::Layout(_) | StageError::NotExecutable(_) | StageError::UnsafePath(_) => t!("updl-err_package"),
        StageError::TooLarge | StageError::TooManyEntries => t!("updl-err_too_large"),
        StageError::Cancelled => t!("updl-cancelled"),
        StageError::Io(m) => m.clone(),
        StageError::Download(u) => u.to_string(),
    }
}

fn cancel(cx: &mut App) {
    let root = update_root(cx);
    let i = install(cx);
    if let Phase::Working { version, .. } = &i.phase {
        i.cancel.store(true, Ordering::Relaxed);
        lumi_update::install::discard_cancelled(&root, version);
        i.phase = Phase::Idle;
    }
}

fn discard(cx: &mut App) {
    let i = install(cx);
    if let Phase::Ready { plan, .. } = &i.phase {
        if let Some(dir) = plan.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
        i.phase = Phase::Idle;
        forget_notes(cx);
    }
}

/// 앱이 끝날 때: 준비된 적용이 있으면 보조 실행을 띄운다.
fn launch_on_quit(cx: &mut App) {
    let Phase::Ready { plan, .. } = phase(cx) else { return };
    lumi_update::install::launch_helper(APP, &plan);
}

fn size_text(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
}

fn open_progress(window: &mut Window, cx: &mut App) {
    let dialog = dialog_kit::form_dialog("HelpUpdate", || t!("update-title").into())
        .width(dialog_kit::DialogWidth::S)
        .enter_submits(false)
        .on_cancel(|_, cx| cancel(cx));
    dialog.open(window, cx, move |d, _, cx| {
        let text = match phase(cx) {
            Phase::Working { verifying: true, .. } => t!("updl-verifying"),
            Phase::Working { got, total: Some(t), version, .. } if t > 0 => {
                t!("updl-downloading", version = version, percent = (got * 100 / t).min(100) as i64, size = size_text(t))
            }
            Phase::Working { got, version, .. } => t!("updl-downloading_unknown", version = version, size = size_text(got)),
            Phase::Ready { .. } => t!("updl-ready_short"),
            Phase::Idle => t!("updl-cancelled"),
        };
        d.child(
            v_flex().gap(dialog_kit::row_gap(cx)).child(div().id("md-update-progress").child(text)).child(dialog_kit::button_row(cx).cancel(
                Button::new("md-update-cancel").label(t!("updl-cancel")).on_click(|_, window, cx| {
                    cancel(cx);
                    window.close_dialog(cx);
                }),
            )),
        )
    });
}

/// 준비됨: [지금 다시 시작] [적용 취소] [종료할 때 적용](처음 초점).
fn open_ready(window: &mut Window, cx: &mut App) {
    let later = cx.focus_handle();
    let dialog = dialog_kit::form_dialog("HelpUpdate", || t!("update-title").into())
        .width(dialog_kit::DialogWidth::M)
        .enter_submits(false)
        .initial_focus(later.clone());
    dialog.open(window, cx, move |d, _, cx| {
        let version = match phase(cx) {
            Phase::Ready { version, .. } => version,
            _ => String::new(),
        };
        d.child(
            v_flex()
                .gap(dialog_kit::row_gap(cx))
                .child(t!("updl-ready", version = version))
                .child(dialog_kit::hint_text(t!("updl-ready_hint"), cx))
                .child(
                    dialog_kit::button_row(cx)
                        .ok(Button::new("md-update-restart").label(t!("updl-restart")).on_click(|_, window, cx| {
                            window.close_dialog(cx);
                            // 기존 종료 흐름(저장 확인)을 그대로 지난다. 취소하면 예약은 남는다
                            lumi_shell::request_quit(cx);
                        }))
                        .other(Button::new("md-update-discard").label(t!("updl-discard")).on_click(|_, window, cx| {
                            discard(cx);
                            window.close_dialog(cx);
                        }))
                        .cancel(Button::new("md-update-later").with_focus_handle(&later).label(t!("updl-at_exit")).on_click(|_, window, cx| window.close_dialog(cx))),
                ),
        )
    });
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn app_identity_matches_the_binary_name() {
        // Cargo.toml [[bin]] name = "MDStudio" — 릴리스 자산·배치 검사가 같은 이름을 쓴다
        assert_eq!(APP.name, "MDStudio");
        assert_eq!(APP.main_exe(), format!("MDStudio{}", std::env::consts::EXE_SUFFIX));
        assert!(stage::check_layout_for(APP, &[APP.main_exe()]).is_ok());
        assert!(stage::check_layout_for(APP, &[APP.main_exe(), "SQLStudio.exe".into()]).is_err());
        assert!(stage::check_layout_for(APP, &[APP.main_exe(), "MDStudio.Render.dll".into()]).is_err(), "정적 링크 — DLL 없음(docs/94 12.13)");
    }

    /// 배포되는 자료(저장소 `resources` 전부)와 MCP 다리가 우리 배치 검사를 지난다 — 자기 zip 을 거절하던 결함의 재발 방지.
    #[test]
    fn shipped_files_pass_our_own_layout_check() {
        fn walk(root: &std::path::Path, dir: &std::path::Path, out: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    walk(root, &p, out);
                } else {
                    let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                    out.push(format!("resources/{rel}"));
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources");
        let mut files = vec![APP.main_exe(), "MDStudio.MCP.exe".to_string()];
        walk(&root, &root, &mut files);
        assert!(files.iter().filter(|f| f.starts_with("resources/plugins/") && f.ends_with(".js")).count() > 10, "기본 플러그인");
        stage::check_layout_for(APP, &files).unwrap();
    }

    /// 만든 zip 을 업데이트가 실제로 받아들이는가(자산 이름 → 풀기·검사 → 적용, 새 판은 띄우지 않는다):
    /// `MDSTUDIO_RELEASE_ZIP=<zip> cargo test -p md-studio release_zip -- --ignored`. 실행 파일은 돌리지 않는다.
    #[test]
    #[ignore = "릴리스 zip 경로가 있어야 한다(MDSTUDIO_RELEASE_ZIP)"]
    fn release_zip_is_accepted_and_applies() {
        let zip = PathBuf::from(std::env::var_os("MDSTUDIO_RELEASE_ZIP").expect("MDSTUDIO_RELEASE_ZIP"));
        let name = format!("MDStudio-{VERSION}-{}.zip", lumi_update::current_platform());
        assert_eq!(zip.file_name().unwrap().to_string_lossy(), name, "업데이트가 찾는 자산 이름");

        let tmp = tempfile::tempdir().unwrap();
        let stage_dir = tmp.path().join("update").join(VERSION);
        let (payload, installed) = (stage_dir.join("payload"), tmp.path().join("installed"));
        let sha = stage::sha256_file(&zip).unwrap();
        let files = stage::unpack_verified_for(APP, &zip, &payload, &sha, stage::Limits::default(), &AtomicBool::new(false)).unwrap();
        for must in ["MDStudio.MCP.exe", "LICENSES/THIRD-PARTY-LICENSES.txt", "LICENSES/MPL-2.0-source/lumi-everything/ipc.rs", "LICENSES/MPL-2.0-source/lumi-everything/win.rs"] {
            assert!(files.iter().any(|f| f == must), "{must}");
        }
        assert!(!files.iter().any(|f| f.ends_with(".dll")), "정적 링크");

        // 옛 판 자리: 주 실행 파일 + 낡은 자료 하나
        std::fs::create_dir_all(installed.join("resources")).unwrap();
        std::fs::write(installed.join(APP.main_exe()), b"old").unwrap();
        let helper = stage_dir.join("MDStudio-updater.exe");
        std::fs::copy(installed.join(APP.main_exe()), &helper).unwrap();
        let root = tmp.path().join("update");
        let plan = apply::Plan {
            plan_version: apply::PLAN_VERSION,
            pid: 0,
            install_dir: installed.clone(),
            payload_dir: payload.clone(),
            sha256: apply::hash_files(&payload, &files).unwrap(),
            files: files.clone(),
            exe: APP.main_exe(),
            from_version: "0.0.1".into(),
            to_version: VERSION.into(),
            log: root.join("apply.log"),
            cleanup_list: root.join("pending-cleanup.json"),
        };
        let plan_path = stage_dir.join(apply::PLAN_FILE);
        std::fs::write(&plan_path, serde_json::to_vec(&plan).unwrap()).unwrap();
        let hooks = apply::Hooks {
            wait_exit: &|_, _| true,
            launch: &|_, _| Ok(()),
            opts: apply::ApplyOptions::default(),
            wait_timeout: std::time::Duration::from_secs(1),
        };
        assert_eq!(apply::run_checked(&plan_path, &helper, &hooks), apply::Outcome::Applied);
        for f in &files {
            assert_eq!(stage::sha256_file(&installed.join(f)).unwrap(), plan.sha256[f], "{f}");
        }
    }
}
