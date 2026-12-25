//! 파일 탐색기 패널(VS Code 탐색기처럼): 가상 트리·다중 선택·한 번 눌러 열기·←/→/Home/End/PgUp/PgDn·복사/잘라내기/붙여넣기·
//! 끌어 옮기기·휴지통·변경 감시·현재 문서 자동 찾기. SQLStudio 파일 탐색기와 MDStudio 탐색기가 같이 쓴다.
//!
//! 구조: 모델은 `lumi-filetree`(툴킷 독립), 화면은 [`FileExplorer`], 명령은 [`actions`], 앱 차이(파일 여는 규칙·열린 탭 따라가기·
//! 설정 저장·대화상자·줄 꾸밈)는 [`ExplorerHost`] 하나로 뺐다. 앱은 `register`(명령)·`register_handlers`·[`register_catalogs`]를
//! 시작할 때 한 번 부르고 `FileExplorer::new`로 패널을 만든다.

pub mod actions;
mod host;
mod file_icon;
pub use file_icon::default_file_icon;
mod panel;
#[cfg(test)]
mod tests;

pub use actions::{
    Copy, CopyPath, CopyRelativePath, CollapseAll, Cut, ExpandAll, Delete, NewFile, NewFolder, Open, OpenFolder, Paste, Refresh, RemoveRoot, Rename, Reveal, ToggleHidden,
    Registration, add_root_checked, delete_selected, move_items, open_folder_dialog, paste_here, register, register_handlers,
};
pub use host::{Badge, Decoration, ExplorerHost, PathBarState, Popups, Section, Target, TrashDone, WindowTask};
pub use lumi_filetree::ops;

/// 파일·폴더를 OS 휴지통으로. 맥은 `NSFileManager trashItemAtURL`(trash 크레이트 기본인 Finder 원격 조종은 「Finder 제어」
/// 권한을 묻고 소리를 내며, 그 권한이 없는 문맥 — SSH·권한 거절 — 에서는 멈추거나 실패한다). 그 밖 OS 는 trash 기본.
pub fn move_to_trash(path: &std::path::Path) -> Result<(), trash::Error> {
    #[allow(unused_mut)]
    let mut ctx = trash::TrashContext::default();
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos as _};
        ctx.set_delete_method(DeleteMethod::NsFileManager);
    }
    ctx.delete(path)
}
pub use lumi_filetree::{Row, RowKind};
pub use panel::{DraggedFiles, FileExplorer, FileExplorerHandle, WATCH_LIMIT};

/// 패널 문구 카탈로그.
pub const CATALOGS: &[(&str, &str, &str)] = &[
    ("ko", "file-explorer.ftl", include_str!("../locales/ko/file-explorer.ftl")),
    ("en", "file-explorer.ftl", include_str!("../locales/en/file-explorer.ftl")),
];

/// 「내 컴퓨터」 구역의 루트: 바탕 화면(있으면 맨 앞 — 2026-11-13 사용자: 바탕 화면에 폴더·파일을 두는 사람이 많다) + 드라이브
/// 루트(`C:\`, `D:\` …). Windows 가 아니면 바탕 화면 + `/`.
pub fn computer_roots() -> Vec<std::path::PathBuf> {
    let mut roots: Vec<std::path::PathBuf> = desktop_dir().into_iter().collect();
    #[cfg(windows)]
    roots.extend(('A'..='Z').map(|c| std::path::PathBuf::from(format!("{c}:\\"))).filter(|p| p.exists()));
    #[cfg(not(windows))]
    roots.push(std::path::PathBuf::from("/"));
    roots
}

/// 바탕 화면 폴더. 사용자 폴더의 `Desktop` 이 먼저이고, 없으면(OneDrive 가 바탕 화면을 옮긴 경우) OneDrive 아래의 것을 찾는다.
/// 환경 변수와 폴더 있음만 본다(새 의존성 없이) — 못 찾으면 `None`(구역에 넣지 않는다).
pub fn desktop_dir() -> Option<std::path::PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
    let home = var(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    let mut bases: Vec<std::path::PathBuf> = home.into_iter().collect();
    if cfg!(windows) {
        bases.extend(["OneDrive", "OneDriveConsumer", "OneDriveCommercial"].into_iter().filter_map(var));
    }
    desktop_under(&bases)
}

/// `bases` 차례로 그 아래의 바탕 화면 폴더(`Desktop`, 한글 Windows 의 OneDrive 는 `바탕 화면`)를 찾는다.
fn desktop_under(bases: &[std::path::PathBuf]) -> Option<std::path::PathBuf> {
    bases.iter().flat_map(|b| ["Desktop", "바탕 화면"].map(|n| b.join(n))).find(|p| p.is_dir())
}

#[cfg(test)]
mod desktop_tests {
    use super::desktop_under;

    #[test]
    fn desktop_is_found_under_the_first_base_that_has_one() {
        let d = tempfile::tempdir().unwrap();
        let (home, cloud) = (d.path().join("home"), d.path().join("cloud"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(cloud.join("바탕 화면")).unwrap();
        // 사용자 폴더에 없으면 OneDrive 쪽
        assert_eq!(desktop_under(&[home.clone(), cloud.clone()]), Some(cloud.join("바탕 화면")));
        // 사용자 폴더의 것이 먼저
        std::fs::create_dir_all(home.join("Desktop")).unwrap();
        assert_eq!(desktop_under(&[home.clone(), cloud]), Some(home.join("Desktop")));
        assert_eq!(desktop_under(&[d.path().join("none")]), None);
    }
}

/// 패널 문구를 넣는다.
pub fn register_catalogs(i18n: &lumi_i18n::I18n) -> Result<(), lumi_i18n::Error> {
    for (locale, name, text) in CATALOGS {
        i18n.add_ftl(locale, name, text)?;
    }
    Ok(())
}
