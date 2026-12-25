//! 릴리스 zip 을 설치할 준비(앱 공용 — SQLStudio·MDStudio 가 같은 차례를 따로 적어 갖고 있었다, 2026-11-11):
//! 내려받기 → 해시 → 풀기·배치·PE 검사 → 계획 파일. 그리고 앱이 끝날 때 보조 실행 띄우기, 받다 만 것 치우기.
//!
//! **검증 차례가 한 곳에만 있게** 하려는 것이다 — 앱마다 다른 것(서명 정책, 대화상자, 문구, 진행 상태를 어디 두는가)은 앱에 남는다.
//! 스테이징 배치: `<update_root>/<판>/download/<zip>` · `payload/` · `plan.json`, 그리고 `<update_root>/apply.log` ·
//! `pending-cleanup.json`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::AppIdentity;
use crate::apply::{self, Plan};
use crate::stage::{self, Limits, StageError};

/// 준비할 릴리스.
#[derive(Clone, Debug)]
pub struct Request {
    /// 앱 이름표(User-Agent, 배치 검사, 주 실행 파일 이름).
    pub app: AppIdentity,
    /// 지금 도는 판.
    pub from_version: String,
    /// 받을 판.
    pub to_version: String,
    /// zip 자산의 이름·주소.
    pub zip_name: String,
    pub zip_url: String,
    /// 릴리스가 밝힌 zip 의 SHA-256(16진).
    pub sha256: String,
    /// 주소와 모든 리다이렉트가 이 안이어야 한다.
    pub hosts: Vec<String>,
    /// 덮어쓸 설치 폴더.
    pub install_dir: PathBuf,
    /// 스테이징 뿌리(`…/update`).
    pub update_root: PathBuf,
}

/// 진행.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    /// 받은 바이트, 전체(알면). 백분율(전체를 모르면 MB)이 바뀔 때만 온다.
    Bytes(u64, Option<u64>),
    /// 다 받았다 — 검증·풀기로 넘어간다.
    Verify,
}

/// 이 판의 스테이징 폴더.
pub fn stage_dir(update_root: &Path, version: &str) -> PathBuf {
    update_root.join(version)
}

/// 받고 검사하고 풀어 계획 파일을 쓴다. 돌려주는 값 = 계획 파일 경로. 다른 판의 스테이징은 먼저 지운다.
pub async fn prepare(req: Request, cancel: Arc<AtomicBool>, progress: impl Fn(Progress) + Send + 'static) -> Result<PathBuf, StageError> {
    // 지금 판보다 높은 판만(다운그레이드 거절, docs/93 M11). 판 글이 스테이징 폴더 이름이 되므로 semver 로 읽혀야 한다
    match (crate::parse_version(&req.from_version), crate::parse_version(&req.to_version)) {
        (Ok(from), Ok(to)) if to > from => {}
        _ => return Err(StageError::Layout(format!("version {} is not newer than {}", req.to_version, req.from_version))),
    }
    let dir = stage_dir(&req.update_root, &req.to_version);
    let zip_path = dir.join("download").join(&req.zip_name);
    let payload = dir.join("payload");
    let plan_path = dir.join(apply::PLAN_FILE);
    stage::clean_old(&req.update_root, Some(&req.to_version));
    let mut last = u64::MAX;
    let actual = stage::download_for(req.app, &req.zip_url, &zip_path, &req.hosts, &req.from_version, Limits::default(), cancel.clone(), |got, total| {
        let step = total.map_or(got >> 20, |t| got * 100 / t.max(1));
        if step != last {
            last = step;
            progress(Progress::Bytes(got, total));
        }
    })
    .await?;
    progress(Progress::Verify);
    let (app, zp, pl, sha) = (req.app, zip_path.clone(), payload.clone(), req.sha256.clone());
    let (files, sha256) = tokio::task::spawn_blocking(move || {
        stage::verify_hash(&zp, &actual, &sha)?;
        let files = stage::unpack_verified_for(app, &zp, &pl, &sha, Limits::default(), &cancel)?;
        // 파일별 해시(적용 때 다시 잰다)
        let sums = apply::hash_files(&pl, &files).map_err(|e| StageError::Io(e.to_string()))?;
        Ok::<_, StageError>((files, sums))
    })
    .await
    .map_err(|e| StageError::Io(e.to_string()))??;
    let _ = std::fs::remove_file(&zip_path);
    let plan = Plan {
        plan_version: apply::PLAN_VERSION,
        pid: std::process::id(),
        install_dir: req.install_dir,
        payload_dir: payload,
        files,
        exe: req.app.main_exe(),
        from_version: req.from_version,
        to_version: req.to_version,
        log: req.update_root.join("apply.log"),
        cleanup_list: req.update_root.join("pending-cleanup.json"),
        sha256,
    };
    apply::write_plan(&plan_path, &plan).map_err(|e| StageError::Io(e.to_string()))?;
    Ok(plan_path)
}

/// 앱이 끝날 때: 지금 실행 파일의 사본(`<앱>-updater`)을 계획 옆에 두고 `--apply-update <plan>` 으로 띄운다.
pub fn launch_helper(app: AppIdentity, plan: &Path) {
    let Ok(exe) = std::env::current_exe() else { return };
    let Some(dir) = plan.parent() else { return };
    let helper = dir.join(format!("{}-updater{}", app.name, std::env::consts::EXE_SUFFIX));
    match apply::spawn_helper(&exe, &helper, plan) {
        Ok(()) => log::info!("업데이트 적용 보조 실행을 띄웠다: {}", helper.display()),
        Err(e) => log::warn!("업데이트 적용 보조 실행을 띄우지 못했다: {e}"),
    }
}

/// 받다가 그만둔 판의 스테이징을 지운다 — 백그라운드 작업이 멈출 틈을 잠깐 준 뒤.
pub fn discard_cancelled(update_root: &Path, version: &str) {
    let dir = stage_dir(update_root, version);
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(500));
        let _ = std::fs::remove_dir_all(dir);
    });
}
