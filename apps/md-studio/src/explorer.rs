//! 탐색기 도구 창: 폴더를 열어 파일 트리를 보고, 두 번 누르거나 Enter 로 문서를 연다(폴더는 한 번에 펼침/접힘).
//! 원본 `LumiMD.ExplorerFrame`·`ExplorerTree`·`ExplorerFolderPopup`. 화면·키·파일 일은 공용 크레이트 `lumi-file-explorer`
//! (SQLStudio 파일 탐색기와 같이 쓴다)이고, 이 파일은 MDStudio 쪽 차이([`MdExplorerHost`])만 가진다.
//!
//! 트리는 **두 구역**이다(윈도 탐색기의 빠른 액세스처럼, 공용 패널의 구역 모드): 맨 위 「작업 영역」(열거나 더한 폴더가 고정된다,
//! VS Code 의 작업 영역 폴더) · 그 아래 「내 컴퓨터」(드라이브, 펼칠 때 읽는다). 구역 접힘은 `[workspace] collapsed_sections`.
//!
//! 윈도식 이동은 그대로 쓴다: 경로 막대는 고른 줄의 폴더(없으면 첫 작업 영역 폴더) 경로이고, 조각을 누르면 그 폴더를 **드러내
//! 고른다**(작업 영역을 바꾸지 않는다). ↑(Alt+↑)은 보이는 폴더가 작업 영역 폴더면 그 폴더를 부모로 **바꾸고**(윈도 탐색기 ↑),
//! 그 밖이면 부모 폴더를 고르며, 드라이브 위는 「내 컴퓨터」 구역이다.
//!
//! 원본 규칙(이름 규칙은 공용 `lumi_filetree::ops`):
//! - 마크다운이 아닌 파일은 흐리게 그리고 열지 않는다.
//! - 새 파일·새 폴더는 **고른 폴더**에 만든다(파일을 골랐으면 그 파일이 든 폴더). 새 파일은 BOM 없는 빈 파일.
//! - **디스크를 고치는 것이 먼저**다 — 실패하면 트리를 건드리지 않는다.
//! - 지우기는 **휴지통**(되돌릴 길이 남는다). 열린 문서를 지우면 수정하지 않은 탭은 닫는다(수정한 탭은 남긴다 —
//!   바깥 변경 감시가 「디스크에서 사라졌습니다」를 알린다).
//! - 뿌리(작업 영역 폴더)는 이름 바꾸기·지우기·옮기기를 하지 않는다. 「작업 영역에서 닫기」로 뺀다(디스크는 그대로).
//! - 이름을 바꾸거나 옮기면 그 아래 열린 탭 경로·최근 파일이 따라간다.
//! - 펼친 폴더는 설정(`[workspace] expanded`)에 남겼다가 다음에 되살린다(원본 CaptureExpanded/RestoreExpanded).
//! - 지금 문서가 바뀌면 탐색기에서 그 파일을 찾아 펼쳐 고른다(VS Code 자동 찾기, 작업 영역 폴더 안 문서만).

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use lumi_file_explorer::{ExplorerHost, Popups, Section, WindowTask};
use lumi_filetree::ops;
use lumi_i18n::t;
use lumi_shell::actions::menus;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_files::names;

use crate::area::AreaHandle;
use crate::prefs::Prefs;

pub(crate) const EXPLORER_TAB: &str = "explorer";
/// 문맥 메뉴 묶음(루트·폴더·파일 줄).
const POPUPS: Popups = Popups { root: "md_explorer/root", folder: "md_explorer/folder", file: "md_explorer/file" };
/// 키 문맥.
const CONTEXT: &str = "MdExplorer";
/// 구역 접힘 설정 값.
const SECTION_WORKSPACE: &str = "workspace";
const SECTION_COMPUTER: &str = "computer";

/// 탐색기 패널(공용).
pub type ExplorerPanel = lumi_file_explorer::FileExplorer;
/// 패널 손잡이(전역).
pub use lumi_file_explorer::FileExplorerHandle as ExplorerHandle;

gpui_kit::actions!(
    md_explorer,
    [
        /// 뿌리 폴더 고르기 팝업(원본 ExplorerFolderPopup, 6차 B).
        PickRoot,
        /// 상위 폴더로(윈도 탐색기 ↑: 작업 영역 폴더면 그 부모로 바꾸고, 그 밖이면 부모 폴더를 고른다).
        GoUp,
        /// 작업 영역 폴더를 위로.
        MoveRootUp,
        /// 작업 영역 폴더를 아래로.
        MoveRootDown,
        /// 고른 폴더를 작업 영역에 더한다(내 컴퓨터 구역에서 고정).
        PinFolder,
    ]
);

/// 문서로 열 수 있는 확장자(원본 `MD_FILE_EXT` 계열).
pub fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "md" | "markdown" | "mkd" | "mdown" | "txt" | "textpack" | "textbundle"))
}

/// 묶음 문서(`.textbundle` 폴더·`.textpack` 파일).
fn is_bundle_name(name: &str) -> bool {
    md_studio_files::bundle::kind_of(Path::new(name)) != md_studio_files::bundle::Kind::None
}

/// MDStudio 쪽 차이.
pub struct MdExplorerHost;

impl ExplorerHost for MdExplorerHost {
    fn key_context(&self) -> &'static str {
        CONTEXT
    }

    fn help_context(&self) -> &'static str {
        "HelpFiles"
    }

    fn popups(&self) -> Popups {
        POPUPS
    }

    fn with_window(&self, cx: &mut App, f: WindowTask) {
        crate::with_window(cx, move |window, cx| f(window, cx));
    }

    /// 새 파일·폴더 입력란의 처음 이름: 겹치지 않는 `새 파일.md` · `새 폴더`.
    fn suggest_name(&self, dir: &Path, folder: bool) -> String {
        let base = if folder { t!("explorer.new_folder_name") } else { format!("{}.md", t!("explorer.new_file_name")) };
        ops::unique_child(dir, &base)
    }

    /// 확장자가 없으면 `.md`(원본: 문서 탐색기는 마크다운이 기본).
    fn normalize_file_name(&self, name: String) -> String {
        names::with_md_ext(&name)
    }

    fn open(&self, path: &Path, cx: &mut App) {
        // 마크다운이 아니어도 텍스트·소스코드는 연다(`doc_kind.rs`). 모르는 파일(이진일 수 있다)은 열지 않는다
        // 플러그인 묶음(.lumiplugin)은 `open_paths` 가 설치 확인으로 보낸다
        if crate::doc_kind::openable(path).is_none() && !crate::ext::plugin_package::is_package(path) {
            return;
        }
        let path = path.to_path_buf();
        if let Some(area) = AreaHandle::get(cx) {
            crate::with_window(cx, move |window, cx| {
                area.update(cx, |a, cx| a.open_paths(vec![path], window, cx));
            });
        }
    }

    /// 새 파일·새 폴더는 도구 줄 단추가 아니라 문맥 메뉴에서만(실수로 만들기 쉽다 — 2026-11-07 사용자 결정).
    fn toolbar_new_buttons(&self) -> bool {
        false
    }

    /// `.textbundle` 폴더는 펼치지 않고 문서로 연다.
    fn is_document_dir(&self, path: &Path) -> bool {
        md_studio_files::bundle::kind_of(path) == md_studio_files::bundle::Kind::Folder
    }

    fn is_dim(&self, name: &str, dir: bool) -> bool {
        !dir && crate::doc_kind::openable(Path::new(name)).is_none()
    }

    fn icon(&self, name: &str, dir: bool, expanded: bool, cx: &App) -> (Lucide, Hsla) {
        let icon = match (dir, expanded) {
            (true, true) => Lucide::FolderOpen,
            (true, false) => Lucide::Folder,
            (false, _) if is_bundle_name(name) => Lucide::Package,
            // 확장자별 아이콘(공용 기본 표 — 마크다운·텍스트·소스코드·그림 … 모르는 것은 빈 종이)
            _ => lumi_file_explorer::default_file_icon(name),
        };
        (icon, cx.theme().muted_foreground)
    }

    // 줄 꾸밈·머리 칩(Git 상태)은 2026-11-13 Git 기능과 함께 없앴다(사용자 결정) — 공용 탐색기 기본값(꾸밈 없음)을 쓴다.

    fn save_roots(&self, roots: &[PathBuf], cx: &mut App) {
        let roots: Vec<String> = roots.iter().map(|r| r.display().to_string()).collect();
        lumi_shell::update_app_prefs::<Prefs>(cx, move |p| {
            // 새로 더한 폴더는 홈 탭 「최근 폴더」 맨 앞으로(뺀 폴더는 기록에 남는다)
            for added in crate::home::model::added_folders(&p.files.roots, &roots) {
                md_studio_files::recent::push(&mut p.files.recent_folders, &added);
            }
            p.files.roots = roots.clone();
        });
    }

    fn save_expanded(&self, dirs: &[PathBuf], cx: &mut App) {
        let now: Vec<String> = dirs.iter().map(|p| p.display().to_string()).collect();
        lumi_shell::update_app_prefs::<Prefs>(cx, move |p| p.workspace.expanded = now.clone());
    }

    fn save_show_hidden(&self, on: bool, cx: &mut App) {
        lumi_shell::update_app_prefs::<Prefs>(cx, move |p| p.workspace.show_hidden = on);
    }

    /// 「작업 영역 + 내 컴퓨터」 두 구역.
    fn sections(&self) -> bool {
        true
    }

    fn initial_sections(&self, cx: &App) -> (bool, bool) {
        let collapsed = lumi_shell::app_prefs::<Prefs>(cx).map(|p| p.workspace.collapsed_sections.clone()).unwrap_or_default();
        let open = |key: &str| !collapsed.iter().any(|c| c == key);
        (open(SECTION_WORKSPACE), open(SECTION_COMPUTER))
    }

    fn save_sections(&self, workspace: bool, computer: bool, cx: &mut App) {
        let mut collapsed = Vec::new();
        if !workspace {
            collapsed.push(SECTION_WORKSPACE.to_string());
        }
        if !computer {
            collapsed.push(SECTION_COMPUTER.to_string());
        }
        lumi_shell::update_app_prefs::<Prefs>(cx, move |p| p.workspace.collapsed_sections = collapsed.clone());
    }

    /// 작업 영역에 폴더 더하기(구역 머리 줄 `+`·빈 작업 영역 안내): 앱 안 폴더 고르기 팝업(원본 ExplorerFolderPopup).
    fn open_folder(&self, cx: &mut App) {
        let current = panel(cx).and_then(|p| p.read(cx).roots().first().cloned());
        crate::with_window(cx, move |window, cx| {
            crate::folder_popup::open(current.clone(), add_folder, window, cx);
        });
    }

    /// 이름을 바꾸거나 옮기면 그 아래 열린 탭 경로·최근 파일이 따라간다.
    fn moved(&self, old: &Path, new: &Path, cx: &mut App) {
        let (o, n) = (old.to_path_buf(), new.to_path_buf());
        crate::with_window(cx, move |window, cx| {
            if let Some(area) = AreaHandle::get(cx) {
                let (o2, n2) = (o.clone(), n.clone());
                area.update(cx, |a, cx| a.follow_move(&o2, &n2, window, cx));
            }
            lumi_shell::update_app_prefs::<Prefs>(cx, move |p| {
                for r in p.files.recent.iter_mut() {
                    if let Some(m) = names::remap(Path::new(r), &o, &n) {
                        *r = m.display().to_string();
                    }
                }
            });
        });
    }

    /// 휴지통으로 보낸 뒤: 수정하지 않은 탭은 닫는다.
    fn trashed(&self, path: &Path, cx: &mut App) {
        let path = path.to_path_buf();
        crate::with_window(cx, move |window, cx| {
            if let Some(area) = AreaHandle::get(cx) {
                area.update(cx, |a, cx| a.close_clean_under(&path, window, cx));
            }
        });
    }
}

pub(crate) fn panel(cx: &App) -> Option<Entity<ExplorerPanel>> {
    cx.try_global::<ExplorerHandle>().and_then(|h| h.0.upgrade())
}

/// 패널을 만든다(저장된 뿌리·펼침·숨김·구역 설정). 지금 문서가 바뀌면 탐색기가 따라간다.
pub(crate) fn create(area: &Entity<crate::area::DocArea>, window: &mut Window, cx: &mut App) -> Entity<ExplorerPanel> {
    let prefs = lumi_shell::app_prefs::<Prefs>(cx).cloned().unwrap_or_default();
    // 옛 「내 컴퓨터」 모드가 드라이브 전부를 루트로 저장해 두었다 — 드라이브는 내 컴퓨터 구역의 몫이라 작업 영역 폴더로 읽지 않는다
    let roots: Vec<PathBuf> = prefs.files.roots.iter().map(PathBuf::from).filter(|r| r.parent().is_some()).collect();
    let expanded: Vec<PathBuf> = prefs.workspace.expanded.iter().map(PathBuf::from).collect();
    let panel = cx.new(|cx| ExplorerPanel::new(Rc::new(MdExplorerHost), roots, expanded, prefs.workspace.show_hidden, window, cx));
    let weak = panel.downgrade();
    cx.observe(area, move |area, cx| {
        let path = area.read(cx).active_tab().and_then(|t| t.read(cx).path().map(Path::to_path_buf));
        let _ = weak.update(cx, |p, cx| p.reveal_document(path, cx));
    })
    .detach();
    panel
}

/// 탐색기 상태(작업 영역 폴더·펼친 폴더) — 세션·작업 영역이 담는다.
/// 탐색기에서 고른 파일들(폴더·루트 줄은 뺀다).
pub(crate) fn selected_files(cx: &App) -> Vec<PathBuf> {
    panel(cx).map(|p| p.read(cx).selected_targets().into_iter().filter(|t| !t.dir && !t.root).map(|t| t.path).collect()).unwrap_or_default()
}

pub(crate) fn state(cx: &App) -> (Vec<String>, Vec<String>) {
    match panel(cx) {
        Some(p) => {
            let p = p.read(cx);
            (
                p.roots().iter().map(|r| r.display().to_string()).collect(),
                p.expanded_non_root().iter().map(|e| e.display().to_string()).collect(),
            )
        }
        None => (Vec::new(), Vec::new()),
    }
}

/// 경로 막대·↑ 이 보는 폴더: 고른 폴더, 파일이면 그 폴더, 작업 영역 머리 줄·고른 것 없음이면 첫 작업 영역 폴더.
/// 「내 컴퓨터」 머리 줄이면 없다.
fn shown_folder(active: Option<(&Path, bool)>, section: Option<Section>, roots: &[PathBuf]) -> Option<PathBuf> {
    match (active, section) {
        (_, Some(Section::Computer)) => None,
        (Some((p, true)), _) => Some(p.to_path_buf()),
        (Some((p, false)), _) => p.parent().map(Path::to_path_buf),
        (None, _) => roots.first().cloned(),
    }
}

/// ↑ 이 할 일.
#[derive(Debug, PartialEq, Eq)]
enum Up {
    /// 작업 영역 폴더를 그 부모로 바꾼다(윈도 탐색기 ↑).
    Replace(PathBuf, PathBuf),
    /// 부모 폴더를 드러내 고른다.
    Reveal(PathBuf),
    /// 드라이브 위 = 「내 컴퓨터」 구역.
    ThisPc,
}

fn up_of(shown: &Path, pinned: bool) -> Option<Up> {
    match (shown.parent(), pinned) {
        (Some(parent), true) => Some(Up::Replace(shown.to_path_buf(), parent.to_path_buf())),
        (Some(parent), false) => Some(Up::Reveal(parent.to_path_buf())),
        (None, _) if cfg!(windows) => Some(Up::ThisPc),
        (None, _) => None,
    }
}

/// 지금 ↑ 이 할 일(없으면 흐림).
fn go_up_target(cx: &App) -> Option<Up> {
    let p = panel(cx)?;
    let p = p.read(cx);
    let target = p.target();
    let roots = p.roots();
    let shown = shown_folder(target.as_ref().map(|t| (t.path.as_path(), t.dir)), p.active_section(), &roots)?;
    up_of(&shown, p.is_pinned(&shown))
}

fn go_up(cx: &mut App) {
    match go_up_target(cx) {
        Some(Up::Replace(root, parent)) => replace_root(Some(root), parent, cx),
        Some(Up::Reveal(parent)) => reveal_folder(parent, cx),
        Some(Up::ThisPc) => show_this_pc(cx),
        None => {}
    }
}

/// 폴더를 드러내 고르고 펼친다(경로 막대 조각·드라이브 단추 — 작업 영역은 바꾸지 않는다).
pub(crate) fn reveal_folder(path: PathBuf, cx: &mut App) {
    let Some(p) = panel(cx) else { return };
    p.update(cx, |p, cx| {
        p.reveal(&path, cx);
        p.expand_dir(&path, cx);
    });
    lumi_shell::show_tool(cx, EXPLORER_TAB);
}


/// 「내 컴퓨터」로: 내 컴퓨터 구역을 펼치고 그 머리 줄을 골라 보인다(드라이브마다 한 줄, 펼치면 그 드라이브).
pub(crate) fn show_this_pc(cx: &mut App) {
    let Some(p) = panel(cx) else { return };
    p.update(cx, |p, cx| p.show_section(Section::Computer, cx));
    lumi_shell::show_tool(cx, EXPLORER_TAB);
}

/// 작업 영역 폴더 `old` 를 `new` 로 바꾼다(차례 그대로, `old` 가 없으면 더한다).
pub(crate) fn replace_root(old: Option<PathBuf>, new: PathBuf, cx: &mut App) {
    let Some(p) = panel(cx) else { return };
    p.update(cx, |p, cx| {
        let mut roots = p.roots();
        match old.as_ref().and_then(|o| roots.iter().position(|r| r == o)) {
            Some(i) if !roots.contains(&new) => roots[i] = new.clone(),
            Some(i) => {
                roots.remove(i);
            }
            None if !roots.contains(&new) => roots.push(new.clone()),
            None => {}
        }
        p.set_roots(roots, &[], cx);
        p.select_paths(vec![new.clone()], cx);
    });
    lumi_shell::show_tool(cx, EXPLORER_TAB);
}

/// 폴더를 작업 영역에 더하고(고정) 보인다.
pub(crate) fn add_folder(path: PathBuf, cx: &mut App) {
    if panel(cx).is_some() {
        lumi_file_explorer::add_root_checked(path, cx);
        lumi_shell::show_tool(cx, EXPLORER_TAB);
    }
}

/// 고른 줄이 작업 영역 폴더면 그 경로.
fn pinned_target(cx: &App) -> Option<PathBuf> {
    let p = panel(cx)?;
    let p = p.read(cx);
    p.target().map(|t| t.path).filter(|t| p.is_pinned(t))
}

fn can_move_root(up: bool, cx: &App) -> bool {
    pinned_target(cx).is_some_and(|t| panel(cx).is_some_and(|p| p.read(cx).can_move_root(&t, up)))
}

/// 고른 폴더를 작업 영역에 더할 수 있는가(폴더이고 아직 고정하지 않았다).
fn can_pin(cx: &App) -> bool {
    panel(cx).is_some_and(|p| {
        let p = p.read(cx);
        p.has_sections() && p.target().is_some_and(|t| t.dir && !p.is_pinned(&t.path))
    })
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    let has_panel = |cx: &App| panel(cx).is_some();
    lumi_shell::register_tool_panel(reg, "view.toggle_explorer", EXPLORER_TAB, Some("secondary-shift-e"), 90)?;
    // 폴더 열기는 탐색기 루트 줄 문맥 메뉴에 둔다(파일 메뉴에서는 2026-11-06 뺌, 공용 `explorer.open_folder` 대신)
    reg.register(
        ActionSpec::new("file.open_folder", lumi_file_explorer::OpenFolder).icon(Lucide::FolderPlus).popup(POPUPS.root, 150),
    )?;
    lumi_file_explorer::register(
        reg,
        &lumi_file_explorer::Registration {
            prefix: "explorer",
            context: CONTEXT,
            popups: POPUPS,
            menus: &[("refresh", menus::VIEW, 300), ("toggle_hidden", menus::VIEW, 310)],
            skip: &["open_folder"],
        },
    )?;
    // 팝업은 지금 할 수 있는 일만(2026-11-07): 펼친 폴더가 없으면 「폴더 모두 접기」는 감춘다. 붙여넣기는 클립보드가 비면 흐림(자리 고정).
    reg.set_popup_visible_when("explorer.collapse_all", |cx| panel(cx).is_some_and(|p| p.read(cx).any_expanded()))?;
    reg.set_popup_visible_when("explorer.expand_all", |cx| panel(cx).is_some_and(|p| !p.read(cx).any_expanded()))?;
    // 작업 영역 폴더 차례(「작업 영역에서 닫기」와 같은 묶음)
    reg.register(
        ActionSpec::new("explorer.move_root_up", MoveRootUp).icon(Lucide::ArrowUp).hidden_in_palette().popup(POPUPS.root, 510).enabled_when(|cx| can_move_root(true, cx)),
    )?;
    reg.register(
        ActionSpec::new("explorer.move_root_down", MoveRootDown)
            .icon(Lucide::ArrowDown)
            .hidden_in_palette()
            .popup(POPUPS.root, 520)
            .enabled_when(|cx| can_move_root(false, cx)),
    )?;
    // 마크다운 문서를 지금 문서의 연결 문서(앞맺음 `links:`)로 등록 — 열기(100) 바로 아래 같은 묶음
    reg.register(ActionSpec::new("explorer.link_document", crate::doc_link::LinkDocument).icon(Lucide::Link).hidden_in_palette().popup(POPUPS.file, 110).enabled_when(crate::doc_link::can_link))?;
    // 내 컴퓨터 구역의 폴더를 작업 영역에 고정
    reg.register(ActionSpec::new("explorer.pin_folder", PinFolder).icon(Lucide::Pin).hidden_in_palette().popup(POPUPS.folder, 330).enabled_when(can_pin))?;
    // 상위 폴더로(Alt+↑, 탐색기 초점일 때)
    reg.register(ActionSpec::new("explorer.go_up", GoUp).icon(Lucide::ArrowUp).key_in("alt-up", CONTEXT).popup(POPUPS.root, 880).enabled_when(|cx| go_up_target(cx).is_some()))?;
    reg.register(ActionSpec::new("explorer.pick_root", PickRoot).icon(Lucide::FolderTree).popup(POPUPS.root, 890).enabled_when(has_panel))?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    lumi_file_explorer::register_handlers(cx);
    // 파일 > 폴더 열기(docs/79 D3)는 탐색기가 닫혀 있어도 닿는다: 더한 폴더가 보이게 탐색기를 연다(폴더 고르기는 위 공용 처리기)
    cx.on_action(|_: &lumi_file_explorer::OpenFolder, cx| lumi_shell::show_tool(cx, EXPLORER_TAB));
    cx.on_action(|_: &GoUp, cx| go_up(cx));
    cx.on_action(|_: &crate::doc_link::LinkDocument, cx| crate::with_window(cx, crate::doc_link::link_selected));
    cx.on_action(|_: &MoveRootUp, cx| move_root(true, cx));
    cx.on_action(|_: &MoveRootDown, cx| move_root(false, cx));
    cx.on_action(|_: &PinFolder, cx| {
        let target = panel(cx).and_then(|p| p.read(cx).target()).filter(|t| t.dir).map(|t| t.path);
        if let Some(path) = target {
            add_folder(path, cx);
        }
    });
    // 뿌리 폴더 고르기(원본 `MdPickFolderPopup`): 고른 작업 영역 폴더(없으면 첫 폴더)의 부모에서 열고, 고르면 그 폴더를 바꾼다
    cx.on_action(|_: &PickRoot, cx| {
        let Some(p) = panel(cx) else { return };
        let (current, replace) = {
            let sel = pinned_target(cx);
            let first = p.read(cx).roots().first().cloned();
            (sel.clone().or(first.clone()), sel.or(first))
        };
        crate::with_window(cx, move |window, cx| {
            let replace = replace.clone();
            crate::folder_popup::open(current.clone(), move |path, cx| replace_root(replace.clone(), path, cx), window, cx);
        });
    });
}

fn move_root(up: bool, cx: &mut App) {
    let (Some(p), Some(t)) = (panel(cx), pinned_target(cx)) else { return };
    p.update(cx, |p, cx| p.move_root(&t, up, cx));
}
