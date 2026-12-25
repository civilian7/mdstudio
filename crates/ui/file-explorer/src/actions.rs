//! 탐색기 명령: 레지스트리 등록([`register`])과 처리기([`register_handlers`]) · 파일 일(새로 만들기·이름 바꾸기·휴지통·복사·잘라내기·
//! 붙여넣기·끌어 옮기기). 대상은 전역 [`FileExplorerHandle`]의 패널이고, 앱 차이는 [`ExplorerHost`]를 지난다.
//!
//! **디스크가 먼저**다: 실패하면 트리를 건드리지 않고 문구만 알린다. 지우기는 늘 확인하고 OS 휴지통으로 보낸다(영구 삭제 없음).

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::*;
use lumi_filetree::ops::{self, OpError};
use lumi_i18n::t;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};

use crate::host::{ExplorerHost, Popups, Target};
use crate::panel::{FileExplorer, FileExplorerHandle};

gpui_kit::actions!(
    lumi_file_explorer,
    [
        /// 고른 파일 열기.
        Open,
        /// 폴더에 새 파일.
        NewFile,
        /// 폴더에 새 폴더.
        NewFolder,
        /// 이름 바꾸기(F2).
        Rename,
        /// 휴지통으로(Delete).
        Delete,
        /// 파일·폴더 복사(붙여넣기 대기, Ctrl+C).
        Copy,
        /// 파일·폴더 잘라내기(붙여넣기 대기, Ctrl+X).
        Cut,
        /// 복사·잘라낸 항목을 고른 폴더에 붙여넣기(Ctrl+V).
        Paste,
        /// 전체 경로 복사.
        CopyPath,
        /// 루트 기준 상대 경로 복사.
        CopyRelativePath,
        /// OS 파일 탐색기에서 보기.
        Reveal,
        /// 다시 읽기.
        Refresh,
        /// 펼친 폴더를 모두 접기.
        CollapseAll,
        ExpandAll,
        /// 숨김 파일 보이기/숨기기.
        ToggleHidden,
        /// 폴더 열기(루트 더하기).
        OpenFolder,
        /// 루트를 목록에서 뺀다.
        RemoveRoot,
    ]
);

/// 등록 설정(앱마다 ID 앞붙이·키 문맥·문맥 메뉴 묶음이 다르다).
pub struct Registration {
    /// 명령 ID 앞붙이: `{prefix}.rename` …(문구 키는 앱 카탈로그의 `action-{prefix}-rename`).
    pub prefix: &'static str,
    /// 패널 키 문맥([`ExplorerHost::key_context`]와 같다).
    pub context: &'static str,
    pub popups: Popups,
    /// 메뉴 막대에도 둘 명령: (이름, 메뉴 경로, 순서).
    pub menus: &'static [(&'static str, &'static str, u32)],
    /// 앱이 직접 등록하는 명령 이름(여기서는 건너뛴다. 예: `open`).
    pub skip: &'static [&'static str],
}

fn panel(cx: &App) -> Option<Entity<FileExplorer>> {
    cx.try_global::<FileExplorerHandle>().and_then(|h| h.0.upgrade())
}

fn host(cx: &App) -> Option<Rc<dyn ExplorerHost>> {
    panel(cx).map(|p| p.read(cx).host())
}

fn target(cx: &App) -> Option<Target> {
    panel(cx)?.read(cx).target()
}

fn with_panel(cx: &mut App, f: impl FnOnce(&mut FileExplorer, &mut Context<FileExplorer>)) {
    if let Some(p) = panel(cx) {
        p.update(cx, |p, cx| f(p, cx));
    }
}

/// 알림(경고 또는 오류).
pub(crate) fn notify(host: &Rc<dyn ExplorerHost>, warning: bool, msg: String, cx: &mut App) {
    host.notify(warning, msg, cx);
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

pub(crate) fn error_text(e: &OpError) -> String {
    match e {
        OpError::InvalidName => t!("fx-error-invalid_name"),
        OpError::Exists(p) => t!("fx-error-exists", name = file_name(p)),
        OpError::IntoItself => t!("fx-error-into_itself"),
        OpError::SameFolder => t!("fx-error-same_folder"),
        OpError::Io(e) => t!("fx-error-io", error = e.clone()),
    }
}

// ── 등록 ──

fn on_item(cx: &App) -> bool {
    target(cx).is_some()
}
fn on_dir(cx: &App) -> bool {
    target(cx).is_some_and(|t| t.dir)
}
fn on_file(cx: &App) -> bool {
    target(cx).is_some_and(|t| !t.dir)
}
fn on_non_root(cx: &App) -> bool {
    target(cx).is_some_and(|t| !t.root)
}
fn on_root(cx: &App) -> bool {
    target(cx).is_some_and(|t| t.root)
}
fn can_paste(cx: &App) -> bool {
    panel(cx).is_some_and(|p| p.read(cx).has_clip() && p.read(cx).target_dir().is_some())
}
fn has_panel(cx: &App) -> bool {
    panel(cx).is_some()
}

/// 명령을 레지스트리에 등록한다(앱이 `build_registry`에서 한 번 부른다).
///
/// 문맥 메뉴 묶음(순서의 백의 자리가 구분선 묶음): 새로 만들기·열기(100) | 잘라내기·복사·붙여넣기(200) | 경로·보기(300) |
/// 새로 고침·접기·숨김(400) | 이름 바꾸기·루트 빼기(500) | 지우기(900).
pub fn register(reg: &mut ActionRegistry, r: &Registration) -> Result<(), RegistryError> {
    let id = |name: &str| format!("{}.{name}", r.prefix);
    let ctx = r.context;
    let p = r.popups;
    let menus_for = |name: &str| r.menus.iter().filter(move |m| m.0 == name).map(|m| (m.1, m.2)).collect::<Vec<_>>();
    let mut add = |name: &str, action: Box<dyn Action>, icon: Lucide, hidden: bool, build: &dyn Fn(ActionSpec) -> ActionSpec| -> Result<(), RegistryError> {
        if r.skip.iter().any(|s| *s == name) {
            return Ok(());
        }
        let mut spec = ActionSpec::boxed(id(name), action).icon(icon);
        if hidden {
            spec = spec.hidden_in_palette();
        }
        for (path, order) in menus_for(name) {
            spec = spec.menu(path, order);
        }
        reg.register(build(spec))
    };
    add("open", Box::new(Open), Lucide::FileText, true, &|s| s.popup(p.file, 100).enabled_when(on_file))?;
    add("new_file", Box::new(NewFile), Lucide::FilePlus, true, &|s| s.popup(p.root, 100).popup(p.folder, 100).enabled_when(on_dir))?;
    add("new_folder", Box::new(NewFolder), Lucide::FolderPlus, true, &|s| s.popup(p.root, 110).popup(p.folder, 110).enabled_when(on_dir))?;
    add("open_folder", Box::new(OpenFolder), Lucide::FolderOpen, false, &|s| s.popup(p.root, 150))?;
    add("cut", Box::new(Cut), Lucide::Scissors, true, &|s| {
        s.key_in("secondary-x", ctx).popup(p.folder, 200).popup(p.file, 200).enabled_when(on_non_root)
    })?;
    add("copy", Box::new(Copy), Lucide::Copy, true, &|s| s.popup(p.folder, 210).popup(p.file, 210).enabled_when(on_non_root))?;
    add("paste", Box::new(Paste), Lucide::ClipboardPaste, true, &|s| {
        s.key_in("secondary-v", ctx).popup(p.root, 200).popup(p.folder, 220).popup(p.file, 220).enabled_when(can_paste)
    })?;
    add("copy_path", Box::new(CopyPath), Lucide::ClipboardCopy, true, &|s| {
        s.key_in("shift-alt-c", ctx).popup(p.root, 300).popup(p.folder, 300).popup(p.file, 300).enabled_when(on_item)
    })?;
    add("copy_relative_path", Box::new(CopyRelativePath), Lucide::ClipboardCopy, true, &|s| {
        s.popup(p.folder, 310).popup(p.file, 310).enabled_when(on_non_root)
    })?;
    add("reveal", Box::new(Reveal), Lucide::FolderOpen, true, &|s| {
        s.key_in("shift-alt-r", ctx).popup(p.root, 320).popup(p.folder, 320).popup(p.file, 320).enabled_when(on_item)
    })?;
    add("refresh", Box::new(Refresh), Lucide::RefreshCw, false, &|s| s.popup(p.root, 400).popup(p.folder, 400).enabled_when(has_panel))?;
    // 접기/펼치기는 도구 줄 단추가 아니라 오른쪽 누르기 메뉴(어느 줄에서든 — 2026-11-11, 모든 화면 같은 방식)
    add("collapse_all", Box::new(CollapseAll), Lucide::ChevronsDownUp, false, &|s| {
        s.popup(p.root, 420).popup(p.folder, 420).popup(p.file, 420).enabled_when(has_panel)
    })?;
    add("expand_all", Box::new(ExpandAll), Lucide::ChevronsUpDown, false, &|s| {
        s.popup(p.root, 430).popup(p.folder, 430).popup(p.file, 430).enabled_when(has_panel)
    })?;
    add("toggle_hidden", Box::new(ToggleHidden), Lucide::Eye, false, &|s| {
        s.popup(p.root, 410).checked(|cx| panel(cx).is_some_and(|p| p.read(cx).show_hidden()))
    })?;
    add("rename", Box::new(Rename), Lucide::FilePen, true, &|s| s.key_in("f2", ctx).popup(p.folder, 500).popup(p.file, 500).enabled_when(on_non_root))?;
    add("remove_root", Box::new(RemoveRoot), Lucide::X, true, &|s| s.popup(p.root, 500).enabled_when(on_root))?;
    // 파괴 항목은 문맥 메뉴 마지막 묶음
    add("delete", Box::new(Delete), Lucide::Trash, true, &|s| s.popup(p.folder, 900).popup(p.file, 900).enabled_when(on_non_root))?;
    Ok(())
}

/// 전역 처리기(앱이 시작할 때 한 번).
pub fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &Open, cx| {
        if let (Some(t), Some(h)) = (target(cx), host(cx)) {
            h.open(&t.path, cx);
        }
    });
    cx.on_action(|_: &NewFile, cx| new_entry(true, cx));
    cx.on_action(|_: &NewFolder, cx| new_entry(false, cx));
    cx.on_action(|_: &Rename, cx| rename_active(cx));
    cx.on_action(|_: &Delete, cx| {
        if let Some(p) = panel(cx) {
            let targets = p.read(cx).selected_targets();
            delete_selected(targets, cx);
        }
    });
    cx.on_action(|_: &Copy, cx| set_clip(false, cx));
    cx.on_action(|_: &Cut, cx| set_clip(true, cx));
    cx.on_action(|_: &Paste, cx| paste_here(cx));
    cx.on_action(|_: &CopyPath, cx| copy_paths(false, cx));
    cx.on_action(|_: &CopyRelativePath, cx| copy_paths(true, cx));
    cx.on_action(|_: &Reveal, cx| {
        if let (Some(t), Some(h)) = (target(cx), host(cx)) {
            h.reveal_in_os(&t.path, cx);
        }
    });
    cx.on_action(|_: &Refresh, cx| {
        let dir = panel(cx).and_then(|p| p.read(cx).target()).filter(|t| t.dir).map(|t| t.path);
        with_panel(cx, |p, cx| p.refresh(dir.as_deref(), cx));
    });
    cx.on_action(|_: &CollapseAll, cx| with_panel(cx, |p, cx| p.collapse_all(cx)));
    cx.on_action(|_: &ExpandAll, cx| with_panel(cx, |p, cx| p.expand_folders(cx)));
    cx.on_action(|_: &ToggleHidden, cx| {
        with_panel(cx, |p, cx| p.toggle_hidden(cx));
        if let Some(h) = host(cx) {
            h.menus_changed(cx);
        }
    });
    cx.on_action(|_: &OpenFolder, cx| open_folder_dialog(cx));
    cx.on_action(|_: &RemoveRoot, cx| {
        if let Some(t) = target(cx).filter(|t| t.root) {
            with_panel(cx, |p, cx| p.remove_root(&t.path, cx));
        }
    });
}

// ── 루트 ──

/// 폴더 고르기 대화상자 → 루트 더하기.
pub fn open_folder_dialog(cx: &mut App) {
    let rx = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(t!("fx-open_folder").into()) });
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = rx.await
            && let Some(p) = paths.into_iter().next()
        {
            cx.update(|cx| add_root_checked(p, cx));
        }
    })
    .detach();
}

/// 루트로 더한다. 앱이 민감하다고 보는 폴더(시스템·자격 증명)는 한 번 확인한다.
pub fn add_root_checked(path: PathBuf, cx: &mut App) {
    let Some(h) = host(cx) else { return };
    if !path.is_dir() {
        notify(&h, true, t!("fx-error-not_dir", name = file_name(&path)), cx);
        return;
    }
    if !h.root_needs_confirm(&path) {
        with_panel(cx, |p, cx| p.add_root(path, cx));
        return;
    }
    let help = h.help_context();
    h.with_window(
        cx,
        Box::new(move |window, cx| {
            let shown = path.clone();
            lumi_shell::confirm::open_destructive(
                help,
                window,
                cx,
                move |alert, _, _| alert.title(t!("fx-sensitive-title")).description(t!("fx-sensitive-message", name = shown.display().to_string())),
                || t!("fx-sensitive-ok").into(),
                {
                    let path = path.clone();
                    move |_, cx| with_panel(cx, |p, cx| p.add_root(path.clone(), cx))
                },
            );
        }),
    );
}

// ── 파일 일 ──

/// 폴더를 다시 읽은 뒤(조금 뒤) 항목을 드러낸다.
fn reveal_later(path: PathBuf, cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(std::time::Duration::from_millis(150)).await;
        cx.update(|cx| with_panel(cx, |p, cx| p.reveal(&path, cx)));
    })
    .detach();
}

/// 새 파일·새 폴더: 트리 안에서 이름을 입력받아 만든 뒤 드러낸다(파일은 연다).
fn new_entry(file: bool, cx: &mut App) {
    let Some(h) = host(cx) else { return };
    let Some(dir) = panel(cx).and_then(|p| p.read(cx).target_dir()) else {
        return;
    };
    h.with_window(
        cx,
        Box::new(move |window, cx| {
            if let Some(p) = panel(cx) {
                p.update(cx, |p, cx| p.start_new(&dir, file, window, cx));
            }
        }),
    );
}

/// 이름 바꾸기(루트는 하지 않는다): 트리의 그 줄이 입력란이 된다.
fn rename_active(cx: &mut App) {
    let Some(h) = host(cx) else { return };
    let Some(t) = target(cx).filter(|t| !t.root) else { return };
    if h.blocks_move(&t.path, cx) {
        notify(&h, true, t!("fx-error-open_in_tab", name = file_name(&t.path)), cx);
        return;
    }
    let path = t.path.clone();
    h.with_window(
        cx,
        Box::new(move |window, cx| {
            if let Some(p) = panel(cx) {
                p.update(cx, |p, cx| p.start_rename(&path, window, cx));
            }
        }),
    );
}

/// 고른 항목을 휴지통으로(루트는 뺀다). 늘 확인하고, 영구 삭제는 하지 않는다.
pub fn delete_selected(targets: Vec<Target>, cx: &mut App) {
    let Some(h) = host(cx) else { return };
    let items: Vec<PathBuf> = targets.into_iter().filter(|t| !t.root).map(|t| t.path).collect();
    if items.is_empty() {
        return;
    }
    let help = h.help_context();
    h.with_window(
        cx,
        Box::new(move |window, cx| {
            let shown = items.clone();
            lumi_shell::confirm::open_destructive(
                help,
                window,
                cx,
                move |alert, _, _| {
                    let message = if shown.len() == 1 {
                        let p = &shown[0];
                        if p.is_dir() {
                            t!("fx-delete-folder", name = file_name(p), count = ops::count_entries(p) as i64)
                        } else {
                            t!("fx-delete-file", name = file_name(p))
                        }
                    } else {
                        t!("fx-delete-many", count = shown.len() as i64)
                    };
                    alert.title(t!("fx-delete-title")).description(message)
                },
                || t!("fx-delete-ok").into(),
                {
                    let items = items.clone();
                    move |_, cx| trash_items(items.clone(), cx)
                },
            );
        }),
    );
}

fn trash_items(items: Vec<PathBuf>, cx: &mut App) {
    let Some(h) = host(cx) else { return };
    let parents: Vec<PathBuf> = items.iter().filter_map(|p| p.parent().map(Path::to_path_buf)).collect();
    let sent = items.clone();
    let h2 = h.clone();
    h.trash(
        items,
        cx,
        Box::new(move |failures, cx| {
            if let Some((p, reason)) = failures.first() {
                log::warn!("휴지통으로 옮기지 못함({}): {reason}", p.display());
                notify(&h2, false, t!("fx-delete-failed", name = file_name(p), reason = reason.clone()), cx);
            }
            for p in sent.iter().filter(|p| !failures.iter().any(|(f, _)| f == *p)) {
                h2.trashed(p, cx);
            }
            with_panel(cx, |panel, cx| {
                for d in &parents {
                    panel.refresh(Some(d), cx);
                }
            });
        }),
    );
}

/// 고른 항목을 복사/잘라내기 대기로 둔다.
pub(crate) fn set_clip(cut: bool, cx: &mut App) {
    let Some(p) = panel(cx) else { return };
    p.update(cx, |p, cx| {
        let items: Vec<PathBuf> = p.selected_targets().into_iter().filter(|t| !t.root).map(|t| t.path).collect();
        if !items.is_empty() {
            p.clip = Some((items, cut));
            cx.notify();
        }
    });
    if let Some(h) = host(cx) {
        h.menus_changed(cx);
    }
}

/// 붙여넣기: 잘라낸 것은 옮기고, 복사한 것은 같은 이름이 있으면 `이름 (2)` 로 복제한다.
pub fn paste_here(cx: &mut App) {
    let Some(h) = host(cx) else { return };
    let Some((items, cut)) = panel(cx).and_then(|p| p.read(cx).clip()) else { return };
    let Some(dir) = panel(cx).and_then(|p| p.read(cx).target_dir()) else { return };
    let mut first_error: Option<String> = None;
    let mut last = None;
    let mut dirty: Vec<PathBuf> = vec![dir.clone()];
    for src in &items {
        if !src.exists() {
            first_error.get_or_insert_with(|| t!("fx-error-gone", name = file_name(src)));
            continue;
        }
        if cut && h.blocks_move(src, cx) {
            first_error.get_or_insert_with(|| t!("fx-error-open_in_tab", name = file_name(src)));
            continue;
        }
        let done = if cut { ops::move_into(src, &dir) } else { ops::copy_into(src, &dir) };
        match done {
            Ok(to) => {
                if cut {
                    h.moved(src, &to, cx);
                    if let Some(parent) = src.parent() {
                        dirty.push(parent.to_path_buf());
                    }
                }
                last = Some(to);
            }
            // 같은 폴더로 잘라 붙이면 그대로다
            Err(OpError::SameFolder) => {}
            Err(e) => {
                first_error.get_or_insert_with(|| error_text(&e));
            }
        }
    }
    if let Some(e) = first_error {
        notify(&h, true, e, cx);
    }
    with_panel(cx, |panel, cx| {
        if cut {
            panel.clip = None;
        }
        for d in &dirty {
            panel.refresh(Some(d), cx);
        }
    });
    h.menus_changed(cx);
    if let Some(m) = last {
        reveal_later(m, cx);
    }
}

/// 경로 복사(`relative`면 루트 기준, 루트는 제외). 여러 개면 줄마다 하나.
fn copy_paths(relative: bool, cx: &mut App) {
    let Some(p) = panel(cx) else { return };
    // 상대 경로는 그 항목이 속한 루트(구역 모드면 드라이브도) 기준
    let lines: Vec<String> = {
        let p = p.read(cx);
        p.selected_targets()
            .iter()
            .filter_map(|t| {
                if !relative {
                    return Some(t.path.display().to_string());
                }
                let root = p.root_for(&t.path)?;
                let rel = t.path.strip_prefix(&root).ok()?;
                (!rel.as_os_str().is_empty()).then(|| rel.display().to_string())
            })
            .collect()
    };
    if !lines.is_empty() {
        cx.write_to_clipboard(ClipboardItem::new_string(lines.join("\n")));
    }
}

/// 끌어 놓기 옮기기: 놓는 곳과 옮길 항목이 모두 열린 루트 안이면(다른 루트끼리도, 2026-11-24 — 잘라 붙이기와 같은 규칙) 옮긴다.
/// 열려 있어 따라갈 수 없는 파일은 건너뛴다. 다른 드라이브면 복사한 뒤 원본을 지운다(`ops::move_into`).
pub fn move_items(items: &[PathBuf], target_dir: &Path, cx: &mut App) {
    let (Some(p), Some(h)) = (panel(cx), host(cx)) else { return };
    let (target_root, roots_ok): (Option<PathBuf>, Vec<bool>) = {
        let p = p.read(cx);
        let tr = p.root_for(target_dir);
        (tr.clone(), items.iter().map(|i| p.root_for(i).is_some()).collect())
    };
    let mut first_error: Option<String> = None;
    let mut last = None;
    let mut dirty: Vec<PathBuf> = vec![target_dir.to_path_buf()];
    for (item, in_root) in items.iter().zip(roots_ok) {
        if target_root.is_none() || !in_root {
            first_error.get_or_insert_with(|| t!("fx-error-other_root", name = file_name(item)));
            continue;
        }
        if h.blocks_move(item, cx) {
            first_error.get_or_insert_with(|| t!("fx-error-open_in_tab", name = file_name(item)));
            continue;
        }
        match ops::move_into(item, target_dir) {
            Ok(moved) => {
                h.moved(item, &moved, cx);
                if let Some(parent) = item.parent() {
                    dirty.push(parent.to_path_buf());
                }
                last = Some(moved);
            }
            Err(OpError::SameFolder) => {}
            Err(e) => {
                first_error.get_or_insert_with(|| error_text(&e));
            }
        }
    }
    if let Some(e) = first_error {
        notify(&h, true, e, cx);
    }
    with_panel(cx, |panel, cx| {
        for d in &dirty {
            panel.refresh(Some(d), cx);
        }
    });
    if let Some(m) = last {
        reveal_later(m, cx);
    }
}
