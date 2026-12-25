//! 패널 시험(GPUI 시험 문맥, 머리 없는 창): 왼쪽/오른쪽 이동, 현재 문서 자동 찾기, 복사·잘라내기·붙여넣기, 열기.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui::{App, Entity, Hsla, TestAppContext, VisualTestContext};
use gpui_kit::assets::IconName as Lucide;

use gpui::Focusable as _;

use crate::{ExplorerHost, FileExplorer, Popups, Section, WindowTask};

#[derive(Default)]
struct Log {
    opened: Vec<PathBuf>,
    moved: Vec<(PathBuf, PathBuf)>,
    trashed: Vec<PathBuf>,
    roots: Vec<Vec<PathBuf>>,
    expanded: Vec<Vec<PathBuf>>,
    notices: Vec<String>,
    sections: Vec<(bool, bool)>,
    open_folder: usize,
}

/// `.1`이 있으면 구역 모드(그 경로들이 내 컴퓨터 구역의 드라이브).
struct TestHost(Rc<RefCell<Log>>, Option<Vec<PathBuf>>);

impl ExplorerHost for TestHost {
    fn sections(&self) -> bool {
        self.1.is_some()
    }
    fn computer_roots(&self) -> Vec<PathBuf> {
        self.1.clone().unwrap_or_default()
    }
    fn save_sections(&self, w: bool, c: bool, _: &mut App) {
        self.0.borrow_mut().sections.push((w, c));
    }
    fn open_folder(&self, _: &mut App) {
        self.0.borrow_mut().open_folder += 1;
    }
    fn key_context(&self) -> &'static str {
        "TestFiles"
    }
    fn help_context(&self) -> &'static str {
        "HelpTest"
    }
    fn popups(&self) -> Popups {
        Popups { root: "test/root", folder: "test/folder", file: "test/file" }
    }
    fn with_window(&self, cx: &mut App, f: WindowTask) {
        let Some(handle) = cx.windows().first().cloned() else { return };
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| f(window, cx));
        });
    }
    fn open(&self, path: &Path, _: &mut App) {
        self.0.borrow_mut().opened.push(path.to_path_buf());
    }
    /// `.bundle` 폴더는 문서 하나(MDStudio `.textbundle` 같은).
    fn is_document_dir(&self, path: &Path) -> bool {
        path.extension().is_some_and(|e| e == "bundle")
    }
    fn icon(&self, _: &str, _: bool, _: bool, _: &App) -> (Lucide, Hsla) {
        (Lucide::File, gpui::hsla(0., 0., 0.5, 1.))
    }
    fn save_roots(&self, roots: &[PathBuf], _: &mut App) {
        self.0.borrow_mut().roots.push(roots.to_vec());
    }
    fn save_expanded(&self, dirs: &[PathBuf], _: &mut App) {
        self.0.borrow_mut().expanded.push(dirs.to_vec());
    }
    fn save_show_hidden(&self, _: bool, _: &mut App) {}
    fn watch_changes(&self) -> bool {
        false
    }
    fn menus_changed(&self, _: &mut App) {}
    fn notify(&self, _: bool, msg: String, _: &mut App) {
        self.0.borrow_mut().notices.push(msg);
    }
    fn moved(&self, old: &Path, new: &Path, _: &mut App) {
        self.0.borrow_mut().moved.push((old.to_path_buf(), new.to_path_buf()));
    }
    fn trashed(&self, path: &Path, _: &mut App) {
        self.0.borrow_mut().trashed.push(path.to_path_buf());
    }
}

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    panel: Entity<FileExplorer>,
    cx: VisualTestContext,
    log: Rc<RefCell<Log>>,
}

/// root/{a/{b.md}, c.md, deep/x/y/z.md}
fn open(cx: &mut TestAppContext) -> Fixture {
    open_with(cx, false)
}

/// `sections`면 구역 모드: 작업 영역 = root, 내 컴퓨터 = 가짜 드라이브 `drive/`(root 밖, {d1/{f.md}, g.md}).
fn open_with(cx: &mut TestAppContext, sections: bool) -> Fixture {
    cx.update(|cx| {
        gpui_kit::init(cx);
        lumi_theme::install(cx, lumi_theme::Mode::Light).unwrap();
        cx.set_global(lumi_shell::ActionRegistry::new());
        crate::register_catalogs(lumi_i18n::global()).unwrap();
    });
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().to_path_buf();
    let root = if sections { base.join("work") } else { base.clone() };
    std::fs::create_dir_all(root.join("a")).unwrap();
    std::fs::create_dir_all(root.join("deep/x/y")).unwrap();
    std::fs::write(root.join("a/b.md"), "b").unwrap();
    std::fs::write(root.join("c.md"), "c").unwrap();
    std::fs::write(root.join("deep/x/y/z.md"), "z").unwrap();
    let drives = sections.then(|| {
        let d = base.join("drive");
        std::fs::create_dir_all(d.join("d1")).unwrap();
        std::fs::write(d.join("d1/f.md"), "f").unwrap();
        std::fs::write(d.join("g.md"), "g").unwrap();
        vec![d]
    });
    let log = Rc::new(RefCell::new(Log::default()));
    let host = Rc::new(TestHost(log.clone(), drives));
    let roots = vec![root.clone()];
    let (panel, vcx) = cx.add_window_view(move |window, cx| FileExplorer::new(host, roots, Vec::new(), false, window, cx));
    let mut f = Fixture { _dir: dir, root, panel, cx: vcx.clone(), log };
    f.settle();
    f
}

impl Fixture {
    fn settle(&mut self) {
        for _ in 0..4 {
            self.cx.run_until_parked();
        }
    }

    fn names(&mut self) -> Vec<String> {
        let rows = self.panel.read_with(&self.cx, |p, _| p.rows_for_test().to_vec());
        rows.iter().filter(|r| r.selectable()).map(|r| format!("{}{}", "  ".repeat(r.depth), r.name)).collect()
    }

    fn selected(&mut self) -> Vec<PathBuf> {
        self.panel.read_with(&self.cx, |p, _| p.selected_paths().to_vec())
    }

    fn update(&mut self, f: impl FnOnce(&mut FileExplorer, &mut gpui::Context<FileExplorer>)) {
        self.panel.update(&mut self.cx, f);
        self.settle();
    }
}

#[gpui::test]
fn left_and_right_walk_the_tree(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let a = f.root.join("a");
    f.update(|p, cx| p.select_paths(vec![a.clone()], cx));
    // → 접힌 폴더는 펼친다
    f.update(|p, cx| p.expand_key(cx));
    assert!(f.names().iter().any(|n| n == "    b.md"), "{:?}", f.names());
    assert_eq!(f.selected(), vec![a.clone()]);
    // → 이미 펼쳐져 있으면 첫 자식으로
    f.update(|p, cx| p.expand_key(cx));
    assert_eq!(f.selected(), vec![f.root.join("a/b.md")]);
    // ← 파일에서는 부모 폴더로
    f.update(|p, cx| p.collapse_key(cx));
    assert_eq!(f.selected(), vec![a.clone()]);
    // ← 펼친 폴더는 접는다
    f.update(|p, cx| p.collapse_key(cx));
    assert!(!f.names().iter().any(|n| n.ends_with("b.md")));
}

#[gpui::test]
fn reveal_document_expands_ancestors_selects_and_remembers(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let z = f.root.join("deep/x/y/z.md");
    f.update(|p, cx| p.reveal_document(Some(z.clone()), cx));
    f.settle();
    assert!(f.names().iter().any(|n| n.trim() == "z.md"), "{:?}", f.names());
    assert_eq!(f.selected(), vec![z.clone()]);
    // 펼침이 저장된다(루트는 뺀다)
    let saved = f.log.borrow().expanded.last().cloned().unwrap_or_default();
    assert!(saved.contains(&f.root.join("deep/x")) && !saved.contains(&f.root), "{saved:?}");
    // 같은 문서를 또 알려도 선택을 되돌리지 않는다
    let c = f.root.join("c.md");
    f.update(|p, cx| p.select_paths(vec![c.clone()], cx));
    f.update(|p, cx| p.reveal_document(Some(z.clone()), cx));
    assert_eq!(f.selected(), vec![c], "같은 문서면 아무 일도 없다");
    // 폴더 밖 문서는 무시한다
    f.update(|p, cx| p.reveal_document(Some(PathBuf::from("/elsewhere/q.md")), cx));
}

#[gpui::test]
fn collapse_all_keeps_roots_open(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let z = f.root.join("deep/x/y/z.md");
    f.update(|p, cx| p.reveal_document(Some(z), cx));
    f.update(|p, cx| p.collapse_all(cx));
    let names = f.names();
    assert!(names.iter().any(|n| n.trim() == "deep") && !names.iter().any(|n| n.trim() == "x"), "{names:?}");
}

#[gpui::test]
fn copy_cut_and_paste_through_the_clipboard_state(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let (c, a) = (f.root.join("c.md"), f.root.join("a"));
    // 복사 → 폴더에 붙여넣기: 같은 이름이 없으니 그대로, 원본은 남는다
    f.update(|p, cx| p.select_paths(vec![c.clone()], cx));
    f.cx.update(|_, cx| crate::actions::set_clip(false, cx));
    f.update(|p, cx| p.select_paths(vec![a.clone()], cx));
    f.cx.update(|_, cx| crate::paste_here(cx));
    f.settle();
    assert!(f.root.join("a/c.md").is_file() && c.is_file());
    // 한 번 더 붙여넣으면 `c (2).md`
    f.cx.update(|_, cx| crate::paste_here(cx));
    f.settle();
    assert!(f.root.join("a/c (2).md").is_file());
    // 잘라내기 → 붙여넣기: 옮겨지고 알림(열린 탭 따라가기)이 간다
    let b = f.root.join("a/b.md");
    f.update(|p, cx| p.reveal(&b, cx));
    f.cx.update(|_, cx| crate::actions::set_clip(true, cx));
    let deep = f.root.join("deep");
    f.update(|p, cx| p.select_paths(vec![deep.clone()], cx));
    f.cx.update(|_, cx| crate::paste_here(cx));
    f.settle();
    assert!(f.root.join("deep/b.md").is_file() && !b.exists());
    assert_eq!(f.log.borrow().moved, vec![(b, f.root.join("deep/b.md"))]);
    assert!(!f.panel.read_with(&f.cx, |p, _| p.has_clip()), "잘라낸 것은 한 번만 붙인다");
}

#[gpui::test]
fn folder_cannot_be_pasted_into_itself(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let (deep, y) = (f.root.join("deep"), f.root.join("deep/x/y"));
    f.update(|p, cx| p.select_paths(vec![deep.clone()], cx));
    f.cx.update(|_, cx| crate::actions::set_clip(false, cx));
    f.update(|p, cx| p.reveal(&y, cx));
    f.cx.update(|_, cx| crate::paste_here(cx));
    f.settle();
    assert!(!f.root.join("deep/x/y/deep").exists(), "자기 안으로 복사하지 않는다");
    assert_eq!(f.log.borrow().notices.len(), 1, "까닭을 알린다: {:?}", f.log.borrow().notices);
}

#[gpui::test]
fn activate_opens_files_and_toggles_folders(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let (c, a) = (f.root.join("c.md"), f.root.join("a"));
    f.update(|p, cx| p.activate(&c, cx));
    assert_eq!(f.log.borrow().opened, vec![c]);
    f.update(|p, cx| p.activate(&a, cx));
    assert!(f.names().iter().any(|n| n == "    b.md"), "폴더는 펼쳐진다");
    assert_eq!(f.log.borrow().opened.len(), 1, "폴더는 열지 않는다");
}

/// 호스트가 문서로 보는 폴더는 파일 줄: 펼치지 않고 연다, 안의 파일은 보이지 않는다.
#[gpui::test]
fn document_dirs_open_like_files(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let doc = f.root.join("노트.bundle");
    std::fs::create_dir_all(doc.join("assets")).unwrap();
    std::fs::write(doc.join("text.md"), "t").unwrap();
    f.update(|p, cx| p.refresh(None, cx));
    let names = f.names();
    assert!(names.iter().any(|n| n.trim() == "노트.bundle"), "{names:?}");
    f.update(|p, cx| p.activate(&doc, cx));
    assert_eq!(f.log.borrow().opened, vec![doc.clone()], "폴더 문서는 연다");
    let names = f.names();
    assert!(!names.iter().any(|n| n.trim() == "text.md" || n.trim() == "assets"), "안은 펼치지 않는다: {names:?}");
    let row = f.panel.read_with(&f.cx, |p, _| p.rows_for_test().iter().find(|r| r.path == doc).cloned()).unwrap();
    assert!(!row.dir, "파일 줄");
}

// ── 트리 안 이름 입력(인라인) ──

impl Fixture {
    fn start_rename(&mut self, path: &Path) {
        let p = path.to_path_buf();
        self.panel.update_in(&mut self.cx, |panel, window, cx| panel.start_rename(&p, window, cx));
        self.settle();
    }

    fn start_new(&mut self, dir: &Path, file: bool) {
        let d = dir.to_path_buf();
        self.panel.update_in(&mut self.cx, |panel, window, cx| panel.start_new(&d, file, window, cx));
        self.settle();
    }

    /// 입력란의 글을 모두 지우고 `text`를 친다(실제 키 입력 경로).
    fn type_text(&mut self, text: &str) {
        self.cx.simulate_keystrokes("secondary-a backspace");
        self.cx.simulate_input(text);
        self.settle();
    }

    /// 입력란이 포커스를 잃었을 때의 처리(시험 실행기는 포커스 사건을 내보내지 않아 직접 부른다).
    fn blur_commit(&mut self) {
        self.panel.update_in(&mut self.cx, |panel, window, cx| panel.commit_edit(true, window, cx));
    }

    fn editing(&mut self) -> bool {
        self.panel.read_with(&self.cx, |p, _| p.is_editing())
    }

    fn error(&mut self) -> Option<String> {
        self.panel.read_with(&self.cx, |p, _| p.edit_error().map(str::to_string))
    }
}

#[gpui::test]
fn inline_rename_starts_on_the_row_and_enter_commits(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let c = f.root.join("c.md");
    f.update(|p, cx| p.select_paths(vec![c.clone()], cx));
    f.start_rename(&c);
    assert!(f.editing());
    assert_eq!(f.panel.read_with(&f.cx, |p, cx| p.edit_text(cx)), Some("c.md".to_string()));
    assert!(f.cx.debug_bounds("file-edit-input").is_some(), "그 줄이 입력란으로 바뀐다");
    f.type_text("d.md");
    f.cx.simulate_keystrokes("enter");
    f.settle();
    assert!(!f.editing(), "Enter 로 확정");
    assert!(f.root.join("d.md").exists() && !c.exists());
    assert_eq!(f.log.borrow().moved, vec![(c.clone(), f.root.join("d.md"))], "열린 탭이 따라가게 호스트에 알린다");
    assert!(f.names().iter().any(|n| n.trim() == "d.md"));
}

#[gpui::test]
fn inline_rename_error_stays_and_escape_cancels(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let c = f.root.join("c.md");
    f.update(|p, cx| p.select_paths(vec![c.clone()], cx));
    f.start_rename(&c);
    f.type_text("a"); // 이미 있는 폴더 이름
    f.cx.simulate_keystrokes("enter");
    f.settle();
    assert!(f.editing(), "실패하면 입력란이 남는다");
    assert!(f.error().is_some(), "입력란 아래에 까닭");
    assert!(f.cx.debug_bounds("file-edit-error").is_some());
    assert!(c.exists());
    f.cx.simulate_keystrokes("escape");
    f.settle();
    assert!(!f.editing(), "Esc 는 취소");
    assert!(c.exists());
    assert!(f.log.borrow().moved.is_empty());
}

#[gpui::test]
fn inline_new_file_row_is_first_child_and_opens_the_file(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let root = f.root.clone();
    f.start_new(&root, true);
    assert!(f.editing());
    // 루트 줄 바로 다음에 입력 줄이 끼어 있다
    let kinds: Vec<bool> = f.panel.read_with(&f.cx, |p, _| p.rows_for_test().iter().take(3).map(|r| r.selectable()).collect());
    assert_eq!(kinds, vec![true, false, true], "루트 · 입력 줄 · 첫 자식");
    assert!(f.cx.debug_bounds("file-edit-input").is_some());
    f.type_text("n.md");
    f.cx.simulate_keystrokes("enter");
    f.settle();
    assert!(!f.editing());
    assert!(root.join("n.md").exists());
    assert_eq!(f.log.borrow().opened, vec![root.join("n.md")]);
    assert!(f.names().iter().any(|n| n.trim() == "n.md"));
}

#[gpui::test]
fn inline_new_folder_and_blur_commits_or_drops(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let root = f.root.clone();
    // 포커스가 나가면 확정한다
    f.start_new(&root, false);
    f.type_text("nf");
    f.blur_commit(); // 포커스가 나가면(다른 곳을 누름) 불리는 길
    f.settle();
    assert!(!f.editing());
    assert!(root.join("nf").is_dir(), "포커스 이탈 = 확정");
    // 실패하는 이름이면 포커스가 나갈 때 취소한다
    f.start_new(&root, false);
    f.type_text("a");
    f.blur_commit();
    f.settle();
    assert!(!f.editing(), "실패한 이름은 포커스가 나가면 취소");
}

// ── 구역 모드(작업 영역 + 내 컴퓨터) ──

impl Fixture {
    /// 머리 줄까지 넣은 줄 모양: `[W+]`·`[C-]`(구역·펼침), 항목은 들여쓰기 + 이름.
    fn layout(&mut self) -> Vec<String> {
        let rows = self.panel.read_with(&self.cx, |p, _| p.rows_for_test().to_vec());
        rows.iter()
            .filter_map(|r| {
                if let Some(s) = FileExplorer::section_of_row(r) {
                    let k = if s == Section::Workspace { "W" } else { "C" };
                    return Some(format!("[{k}{}]", if r.expanded { "+" } else { "-" }));
                }
                r.selectable().then(|| format!("{}{}", "  ".repeat(r.depth), r.name))
            })
            .collect()
    }

    fn head(&mut self, s: Section) -> PathBuf {
        let rows = self.panel.read_with(&self.cx, |p, _| p.rows_for_test().to_vec());
        rows.into_iter().find(|r| FileExplorer::section_of_row(r) == Some(s)).expect("머리 줄").path
    }

    fn drive(&mut self) -> PathBuf {
        self.panel.read_with(&self.cx, |p, _| p.drives()[0].clone())
    }
}

#[gpui::test]
fn default_host_has_no_sections(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let rows = f.panel.read_with(&f.cx, |p, _| p.rows_for_test().to_vec());
    assert!(rows.iter().all(|r| FileExplorer::section_of_row(r).is_none()), "기본은 구역 없이 루트만");
    assert!(!f.panel.read_with(&f.cx, |p, _| p.has_sections()));
    assert!(f.cx.debug_bounds("files-section-workspace").is_none());
    assert_eq!(f.panel.read_with(&f.cx, |p, _| p.roots()), vec![f.root.clone()]);
}

#[gpui::test]
fn sections_show_workspace_then_lazy_drives(cx: &mut TestAppContext) {
    let mut f = open_with(cx, true);
    assert_eq!(f.layout(), ["[W+]", "work", "  a", "  deep", "  c.md", "[C+]", "drive"], "드라이브는 접힌 채(아직 읽지 않는다)");
    assert!(f.cx.debug_bounds("files-section-workspace").is_some() && f.cx.debug_bounds("files-section-computer").is_some());
    assert!(f.cx.debug_bounds("files-section-count").is_some(), "작업 영역 폴더 수 배지");
    // 루트 목록·저장은 작업 영역 폴더만(드라이브는 빠진다)
    assert_eq!(f.panel.read_with(&f.cx, |p, _| p.roots()), vec![f.root.clone()]);
    // 드라이브를 펼치면 그때 읽는다
    let drive = f.drive();
    f.update(|p, cx| p.select_paths(vec![drive.clone()], cx));
    f.update(|p, cx| p.expand_key(cx));
    assert_eq!(f.layout()[5..], ["[C+]", "drive", "  d1", "  g.md"]);
    // 펼친 드라이브는 펼침 저장에 들어간다(작업 영역 폴더는 빠진다)
    let saved = f.log.borrow().expanded.last().cloned().unwrap_or_default();
    assert!(saved.contains(&drive) && !saved.contains(&f.root), "{saved:?}");
    // 드라이브는 작업 영역 폴더가 아니다: 대상 요약은 루트지만 고정 아님
    assert!(!f.panel.read_with(&f.cx, |p, _| p.is_pinned(&drive)));
}

#[gpui::test]
fn section_heads_fold_by_keys_and_save(cx: &mut TestAppContext) {
    let mut f = open_with(cx, true);
    // 작업 영역 폴더에서 ← 두 번: 접고, 다음엔 구역 머리 줄로
    let root = f.root.clone();
    f.update(|p, cx| p.select_paths(vec![root.clone()], cx));
    f.update(|p, cx| p.collapse_key(cx));
    f.update(|p, cx| p.collapse_key(cx));
    let ws = f.head(Section::Workspace);
    assert_eq!(f.selected(), vec![ws.clone()], "루트에서 ← = 구역 머리 줄");
    assert_eq!(f.panel.read_with(&f.cx, |p, _| p.active_section()), Some(Section::Workspace));
    // 머리 줄에서 ← = 구역 접기(설정에 남는다), → = 펼치기, 한 번 더 → = 첫 줄로
    f.update(|p, cx| p.collapse_key(cx));
    assert_eq!(f.layout(), ["[W-]", "[C+]", "drive"]);
    assert_eq!(f.log.borrow().sections.last(), Some(&(false, true)));
    f.update(|p, cx| p.expand_key(cx));
    assert_eq!(f.layout()[..2], ["[W+]", "work"]);
    f.update(|p, cx| p.expand_key(cx));
    assert_eq!(f.selected(), vec![root.clone()]);
    // 목록 키(↑ = SelectPrev, Enter = Activate)가 머리 줄도 지난다
    f.panel.update_in(&mut f.cx, |p, window, cx| p.focus_handle(cx).focus(window, cx));
    f.cx.dispatch_action(lumi_shell::list_keys::SelectPrev);
    f.settle();
    assert_eq!(f.selected(), vec![ws.clone()]);
    f.cx.dispatch_action(lumi_shell::list_keys::Activate);
    f.settle();
    assert_eq!(f.layout(), ["[W-]", "[C+]", "drive"], "Enter = 접기/펼치기");
    // 내 컴퓨터 머리 줄을 고르면 새 항목을 넣을 폴더가 없다
    let pc = f.head(Section::Computer);
    f.update(|p, cx| p.select_paths(vec![pc.clone()], cx));
    assert_eq!(f.panel.read_with(&f.cx, |p, _| p.target_dir()), None);
    // 머리 줄을 누르면 접고 펼친다
    let at = f.cx.debug_bounds("files-section-computer").unwrap().center();
    f.cx.simulate_click(at, gpui::Modifiers::none());
    f.settle();
    assert_eq!(f.layout(), ["[W-]", "[C-]"]);
    assert_eq!(f.log.borrow().sections.last(), Some(&(false, false)));
}

#[gpui::test]
fn adding_pins_to_workspace_and_closing_keeps_the_disk(cx: &mut TestAppContext) {
    let mut f = open_with(cx, true);
    let other = f.root.parent().unwrap().join("other");
    std::fs::create_dir_all(other.join("o")).unwrap();
    // 더하면 작업 영역에 고정된다(드라이브 앞)
    f.update(|p, cx| p.add_root(other.clone(), cx));
    assert_eq!(f.panel.read_with(&f.cx, |p, _| p.roots()), vec![f.root.clone(), other.clone()]);
    assert_eq!(f.log.borrow().roots.last(), Some(&vec![f.root.clone(), other.clone()]), "저장도 작업 영역 폴더만");
    assert_eq!(f.selected(), vec![other.clone()]);
    let layout = f.layout();
    let (at_other, at_pc) = (layout.iter().position(|n| n == "other").unwrap(), layout.iter().position(|n| n == "[C+]").unwrap());
    assert!(at_other < at_pc, "{layout:?}");
    // 차례 옮기기
    assert!(!f.panel.read_with(&f.cx, |p, _| p.can_move_root(&other, false)));
    f.update(|p, cx| p.move_root(&other, true, cx));
    assert_eq!(f.panel.read_with(&f.cx, |p, _| p.roots()), vec![other.clone(), f.root.clone()]);
    assert_eq!(f.layout()[1], "other");
    // 작업 영역에서 닫기: 목록에서만 빠지고 디스크는 그대로
    f.update(|p, cx| p.remove_root(&other, cx));
    assert_eq!(f.panel.read_with(&f.cx, |p, _| p.roots()), vec![f.root.clone()]);
    assert!(other.join("o").is_dir());
    // 드라이브는 작업 영역에서 닫기로 빠지지 않는다
    let drive = f.drive();
    f.update(|p, cx| p.remove_root(&drive, cx));
    assert!(f.layout().iter().any(|n| n == "drive"));
    // 모두 닫으면 빈 줄·[폴더 열기] 칩 없이 머리 줄 [+]만(호스트의 폴더 열기, 2026-11-20 사용자 지시)
    let root = f.root.clone();
    f.update(|p, cx| p.remove_root(&root, cx));
    assert_eq!(f.layout(), ["[W+]", "[C+]", "drive"]);
    assert!(f.cx.debug_bounds("files-section-empty-open").is_none(), "[폴더 열기] 칩 없음");
    let at = f.cx.debug_bounds("files-section-add").expect("비었을 때도 머리 줄 [+]").center();
    f.cx.simulate_click(at, gpui::Modifiers::none());
    f.settle();
    assert_eq!(f.log.borrow().open_folder, 1);
}

#[gpui::test]
fn section_add_button_does_not_fold(cx: &mut TestAppContext) {
    let mut f = open_with(cx, true);
    let at = f.cx.debug_bounds("files-section-add").expect("+ 단추").center();
    f.cx.simulate_click(at, gpui::Modifiers::none());
    f.settle();
    assert_eq!(f.log.borrow().open_folder, 1);
    assert_eq!(f.layout()[0], "[W+]", "+ 를 눌러도 구역은 그대로");
}

#[gpui::test]
fn reveal_follows_workspace_documents_and_opens_the_section(cx: &mut TestAppContext) {
    let mut f = open_with(cx, true);
    let drive = f.drive();
    // 작업 영역 밖 문서는 따라가지 않는다(드라이브 트리를 저절로 펼치지 않는다)
    f.update(|p, cx| p.reveal_document(Some(drive.join("g.md")), cx));
    assert!(f.selected().is_empty() && f.layout().last().map(String::as_str) == Some("drive"));
    // 작업 영역 안 문서는 따라간다(접힌 구역도 펼친다)
    let ws = f.head(Section::Workspace);
    f.update(|p, cx| p.select_paths(vec![ws], cx));
    f.update(|p, cx| p.collapse_key(cx));
    let z = f.root.join("deep/x/y/z.md");
    f.update(|p, cx| p.reveal_document(Some(z.clone()), cx));
    assert_eq!(f.selected(), vec![z]);
    assert_eq!(f.layout()[0], "[W+]");
    // 경로로 드러내기(경로 막대 조각)는 드라이브 아래도: 접힌 내 컴퓨터를 펼치고 고른다
    let pc = f.head(Section::Computer);
    f.update(|p, cx| p.select_paths(vec![pc], cx));
    f.update(|p, cx| p.collapse_key(cx));
    let fmd = drive.join("d1/f.md");
    f.update(|p, cx| p.reveal(&fmd, cx));
    assert_eq!(f.selected(), vec![fmd]);
    assert!(f.layout().iter().any(|n| n == "    f.md"), "{:?}", f.layout());
    // 「내 컴퓨터」로 가기: 구역을 펼치고 머리 줄을 고른다
    f.update(|p, cx| p.show_section(Section::Computer, cx));
    assert_eq!(f.panel.read_with(&f.cx, |p, _| p.active_section()), Some(Section::Computer));
}

#[gpui::test]
fn list_keys_are_ignored_while_typing_a_name(cx: &mut TestAppContext) {
    let mut f = open(cx);
    let c = f.root.join("c.md");
    f.update(|p, cx| p.select_paths(vec![c.clone()], cx));
    f.start_rename(&c);
    f.cx.simulate_keystrokes("down down delete");
    f.settle();
    assert!(f.editing());
    assert_eq!(f.selected(), vec![c.clone()], "입력 중 방향키가 선택을 옮기지 않는다");
    assert!(c.exists(), "입력 중 Delete 가 파일을 지우지 않는다");
}

/// 언어를 바꾸면 구역 머리 줄(「작업 영역」·「내 컴퓨터」)과 필터 안내 글이 새 언어로 바뀐다(줄은 만들 때 이름을 번역해 둔다 —
/// 2026-11-14 영어로 바꿔도 한국어로 남던 결함). 언어 전환 경로 = `lumi_shell::set_language` → `relocalize`.
#[gpui::test]
fn section_heads_and_filter_follow_the_language(cx: &mut TestAppContext) {
    let mut f = open_with(cx, true);
    let heads = |f: &mut Fixture| -> Vec<String> {
        let rows = f.panel.read_with(&f.cx, |p, _| p.rows_for_test().to_vec());
        rows.iter().filter(|r| FileExplorer::section_of_row(r).is_some()).map(|r| r.name.clone()).collect()
    };
    lumi_i18n::set_thread_locale(Some("ko"));
    f.update(|p, _| p.relabel_rows());
    let ko = heads(&mut f);
    lumi_i18n::set_thread_locale(Some("en"));
    // 창 밖에서 부른다(창을 빌린 채면 등록된 고리가 그 창을 고치지 못한다)
    assert!(cx.update(lumi_shell::relocalize::relocalize) >= 1);
    f.settle();
    let en = heads(&mut f);
    let ph = f.panel.read_with(&f.cx, |p, cx| p.filter_placeholder_for_test(cx));
    lumi_i18n::set_thread_locale(None);
    assert_eq!(ko[0], "작업 영역");
    assert_eq!(en[0], "Workspace", "{en:?}");
    assert!(en[1] == "This PC" || en[1] == "Computer", "{en:?}");
    assert!(!ph.chars().any(|c| ('가'..='힣').contains(&c)), "필터 안내 글: {ph}");
}
