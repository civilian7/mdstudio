//! 플러그인 예제 문서 묶음(2026-11-14, docs/71 11.11절) — 기본 플러그인 33개를 직접 시험해 볼 수 있게 일부러 어지럽힌 문서들.
//!
//! - **원본**: 실행 파일 옆 `resources/plugin-samples/<언어>/`(개발 중에는 소스 폴더). 읽기 전용으로 둔다. 언어 폴더가 없으면 `ko`.
//! - **사본**: `<설정 폴더>/plugin-samples/<언어>/` — 사용자가 마음껏 어지럽히는 곳. 매니저 위 도구 줄 [예제 문서]를 누르면 복사한다.
//! - **이미 사본이 있으면** 덮어쓰지 않고 묻는다: [예] 처음 상태로 다시 받기(묶음에 든 파일만 덮고 사용자가 더한 파일은 둔다),
//!   [아니요] 지금 있는 것을 그대로 열기, [취소]/Esc 아무것도 안 함.
//! - 복사가 끝나면 사본 폴더를 탐색기 작업 영역에 더하고 `README.md`(플러그인별로 어느 문서에서 무엇을 해 볼지 표)를 연다.

use std::path::{Path, PathBuf};

use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::msgbox::{self, Buttons, MsgKind};

/// 사본의 안내 문서 이름.
pub(crate) const README: &str = "README.md";

/// 원본 뿌리(언어 폴더까지): 실행 파일 옆 `resources/plugin-samples/<언어>`(디버그 빌드는 소스 폴더도 — `resources::dir`). 언어 폴더가 없으면 `ko`.
pub(crate) fn source_root() -> Option<PathBuf> {
    let lang = lumi_i18n::global().locale();
    crate::resources::dir(crate::resources::Kind::PluginSamples).and_then(|r| md_studio_files::templates::lang_dir(&r, &lang))
}

/// 사본 폴더: `<설정 폴더>/plugin-samples/<원본 언어 폴더 이름>`.
pub(crate) fn dest_for(src: &Path, cx: &App) -> PathBuf {
    let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "ko".into());
    crate::ext::ext_prefs::config_dir(cx).join("plugin-samples").join(name)
}

/// 매니저의 [예제 문서]: 사본이 없으면 복사해 열고, 있으면 [다시 받기] 확인을 거친다.
pub(crate) fn open(window: &mut Window, cx: &mut App) {
    let Some(src) = source_root() else {
        msgbox::quick::show_warning(t!("plugsamples.exists_title"), t!("plugsamples.missing"), window, cx);
        return;
    };
    let dest = dest_for(&src, cx);
    if !dest.join(README).is_file() {
        copy_and_open(&src, &dest, window, cx);
        return;
    }
    msgbox::quick::ask_message(
        MsgKind::Question,
        t!("plugsamples.exists_title"),
        t!("plugsamples.exists_text"),
        Buttons::YesNoCancel,
        move |id, window, cx| match id {
            msgbox::YES => copy_and_open(&src, &dest, window, cx),
            msgbox::NO => show(&dest, window, cx),
            _ => {}
        },
        window,
        cx,
    );
}

fn copy_and_open(src: &Path, dest: &Path, window: &mut Window, cx: &mut App) {
    match md_studio_scripts::samples::copy_tree(src, dest) {
        Ok(_) => show(dest, window, cx),
        Err(e) => msgbox::quick::show_error(t!("plugsamples.exists_title"), t!("plugsamples.copy_failed", error = e.to_string()), window, cx),
    }
}

/// 사본 폴더를 탐색기에 더하고 README 를 연다.
fn show(dest: &Path, window: &mut Window, cx: &mut App) {
    crate::explorer::add_folder(dest.to_path_buf(), cx);
    if let Some(area) = crate::area::AreaHandle::get(cx) {
        let readme = dest.join(README);
        area.update(cx, |a, cx| a.open_paths(vec![readme], window, cx));
    }
}
