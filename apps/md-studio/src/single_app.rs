//! 단일 실행 연결(원본 `LumiMD.SingleInstance`): 잠금·통신은 공용 크레이트 `lumi-single-instance`(SQLStudio 와 함께 쓴다),
//! 여기는 앱 쪽 시작·받기.
//!
//! - 설정 `[workspace] single_instance`(기본 켬). **디버그 빌드는 기본으로 쓰지 않는다**(개발 중 여러 창을 띄우므로) —
//!   환경 변수 `MDSTUDIO_SINGLE_INSTANCE` 로 켜고 `MDSTUDIO_NO_SINGLE_INSTANCE` 로 끈다(SQLStudio 와 같은 규칙).
//! - 둘째 실행은 파일 경로를 첫째에게 넘기고 곧바로 끝난다. 받는 쪽은 경로를 다시 검사한다(마크다운 파일만 연다).
//!   `.lumiplugin`(파일 연결로 두 번 클릭)은 문서로 열지 않고 설치 확인 상자로 보낸다([`receive`]).
//! - 넘기지 못하면(첫째가 응답 없음) 따로 뜬다 — 로그만 남긴다(원본은 사용자에게 물었다: 아직 옮기지 않음).

use std::path::PathBuf;

use futures::StreamExt as _;
use gpui_kit::*;
use lumi_single_instance::{Role, acquire};

/// 경로 대신 넘기는 표지: 「AI 다리가 띄웠다 — 이번 실행 동안 MCP 서버를 켜 달라」(원본 `MD_COPYDATA_OPEN_MCP`).
/// `?` 는 Windows 파일 이름에 쓸 수 없고 받는 쪽은 실제 파일만 열므로 경로와 섞이지 않는다.
pub const MCP_MARK: &str = "?mcp";

/// 단일 실행을 쓸 것인가.
pub fn wanted(pref: bool) -> bool {
    if std::env::var_os("MDSTUDIO_NO_SINGLE_INSTANCE").is_some() {
        return false;
    }
    if std::env::var_os("MDSTUDIO_SINGLE_INSTANCE").is_some() {
        return true;
    }
    pref && !cfg!(debug_assertions)
}

/// 앱이 쥐는 받는 쪽.
pub struct Incoming(futures::channel::mpsc::UnboundedReceiver<Vec<PathBuf>>);

/// 첫째가 되려 한다. 둘째면 경로를 넘기고 프로세스를 끝낸다.
pub fn claim(paths: &[PathBuf], pref: bool) -> Option<Incoming> {
    if !wanted(pref) {
        return None;
    }
    let dir = crate::data_dir()?;
    let args: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    match acquire(&dir, &args) {
        Role::Primary(mut p) => {
            let (tx, rx) = futures::channel::mpsc::unbounded();
            p.listen(move |paths| {
                let _ = tx.unbounded_send(paths.into_iter().map(PathBuf::from).collect());
            });
            // 잠금은 프로세스가 끝날 때까지 쥔다
            std::mem::forget(p);
            Some(Incoming(rx))
        }
        Role::Forwarded => std::process::exit(0),
        // 넘기지 못했다(까닭은 공용 크레이트가 로그에 남긴다) — 따로 뜬다
        Role::Standalone => None,
    }
}

/// 받은 경로를 연다(앱이 뜬 뒤).
pub fn listen(incoming: Option<Incoming>, cx: &mut App) {
    let Some(Incoming(mut rx)) = incoming else { return };
    cx.spawn(async move |cx| {
        while let Some(paths) = rx.next().await {
            cx.update(|cx| receive(paths, cx));
        }
    })
    .detach();
}

/// 둘째 실행이 넘긴 줄 하나를 처리한다(시험이 직접 부른다).
pub(crate) fn receive(paths: Vec<PathBuf>, cx: &mut App) {
    // `--mcp` 둘째가 넘긴 표지: 다리가 기다리는 서버를 이쪽이 켠다(설정은 그대로, 6차 B)
    if paths.iter().any(|p| p.as_os_str() == MCP_MARK) {
        crate::ext::mcp_ui::start_for_bridge(cx);
    }
    // 플러그인 묶음(.lumiplugin — 파일 연결로 두 번 클릭)은 문서가 아니다: 설치 확인 상자로(확인 없이 설치하지 않는다)
    let (packages, paths) = crate::ext::plugin_package::split_packages(paths);
    // 마크다운은 바로, 가져올 수 있는 문서(HWP·Word·PDF …)는 같은 폴더의 .md 로 바꿔 연다(파일 > 열기와 같은 규칙)
    let paths: Vec<PathBuf> = paths.into_iter().filter(|p| md_studio_files::bundle::doc_exists(p)).collect();
    if crate::area::AreaHandle::get(cx).is_some() && !paths.is_empty() {
        crate::with_window(cx, move |window, cx| crate::hwp_import::open_files(paths, false, window, cx));
    }
    if !packages.is_empty() {
        crate::with_window(cx, move |window, cx| crate::ext::plugin_package::install_all(packages, window, cx));
    }
    // 첫째 창을 앞으로. `cx.activate`(앱 단위)는 Windows 포크에서 아무것도 하지 않는다(platform.rs `activate` 빈 함수) — 2026-11-26
    // 사용자 보고 "떠 있을 때 탐색기에서 연결 파일을 누르면 앱이 활성화되지 않는다". 주 창을 직접 앞으로 올린다(최소화면 복원,
    // 둘째 실행이 `AllowSetForegroundWindow`로 넘긴 포그라운드 권한을 쓴다). macOS 는 앱 단위 활성화도 그대로 둔다.
    cx.activate(true);
    crate::with_window(cx, |window, _| window.activate_window());
}
