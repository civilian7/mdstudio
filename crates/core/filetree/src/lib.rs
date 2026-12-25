//! 파일 트리 모델(SQLStudio 파일 탐색기·MDStudio 탐색기 공용)(툴킷 독립, 단위 시험). docs/24 '파일 탐색기'.
//!
//! - 폴더는 **펼칠 때 한 폴더씩** 읽는다([`read_dir_limited`]: 폴더 먼저·이름순(대소문자 무시), 숨김 거르기, 폴더당 [`DIR_LIMIT`]개,
//!   넘치면 `+N`). 읽은 전체는 [`LOAD_LIMIT`]을 넘기지 않고, 깊이는 [`MAX_DEPTH`]까지만 펼친다.
//! - 심볼릭 링크 폴더는 링크 표시를 달고, 펼치기 전에 [`link_loops`]로 고리(조상으로 되돌아가는 링크)를 가려 막는다.
//! - [`FilesModel::rows`]가 보이는 줄을 만든다(루트 → 펼친 폴더의 하위, 읽는 중·오류·`+N` 줄). 거르기 글이 있으면 읽은 폴더 안에서
//!   이름에 글이 든 항목과 그 조상만 보인다(읽지 않은 폴더는 훑지 않는다).

pub mod ops;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// 폴더 하나에서 보이는 항목 수 한도(넘으면 `+N`).
pub const DIR_LIMIT: usize = 5_000;
/// 정렬하려고 한 폴더에서 읽는 최대 개수(넘으면 나머지는 세지 않고 `+`).
pub const READ_CAP: usize = 50_000;
/// 읽어 둔 항목 총 한도(넘으면 더 펼치지 않는다).
pub const LOAD_LIMIT: usize = 100_000;
/// 펼칠 수 있는 최대 깊이(루트 = 0).
pub const MAX_DEPTH: usize = 40;

/// 폴더 안 항목 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub dir: bool,
    /// 심볼릭 링크(또는 정션)다.
    pub link: bool,
    pub hidden: bool,
}

/// 폴더 읽기 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DirState {
    Loading,
    Loaded { entries: Vec<Entry>, more: usize },
    Failed(String),
}

/// 줄 종류.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// 파일·폴더·루트.
    Entry,
    /// 폴더를 읽는 중(부모 폴더 아래 표시 줄).
    Loading,
    /// 읽기 실패(까닭).
    Failed(String),
    /// 한도를 넘어 안 보이는 항목 수.
    More(usize),
}

/// 보이는 줄.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// `Entry`면 그 항목, 그 밖은 부모 폴더.
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub dir: bool,
    pub link: bool,
    pub hidden: bool,
    pub expanded: bool,
    pub root: bool,
    pub kind: RowKind,
}

impl Row {
    /// 고를 수 있는 줄(항목)인가.
    pub fn selectable(&self) -> bool {
        self.kind == RowKind::Entry
    }
}

fn sort_key(e: &Entry) -> (bool, String, String) {
    (!e.dir, e.name.to_lowercase(), e.name.clone())
}

#[cfg(windows)]
fn os_hidden(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    meta.file_attributes() & 0x2 != 0 // FILE_ATTRIBUTE_HIDDEN
}

#[cfg(not(windows))]
fn os_hidden(_: &std::fs::Metadata) -> bool {
    false
}

/// 폴더를 읽는다(숨김 포함, 거르기는 모델이). 정렬 뒤 `limit`개까지, 나머지 개수를 함께 돌려준다.
pub fn read_dir_limited(dir: &Path, limit: usize) -> Result<(Vec<Entry>, usize), String> {
    let rd = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
    let mut out: Vec<Entry> = Vec::new();
    let mut capped = false;
    for e in rd {
        let Ok(e) = e else { continue };
        if out.len() >= READ_CAP {
            capped = true;
            break;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let path = e.path();
        let Ok(ft) = e.file_type() else { continue };
        let link = ft.is_symlink();
        let meta = if link { std::fs::metadata(&path).ok() } else { e.metadata().ok() };
        let dir = meta.as_ref().map(std::fs::Metadata::is_dir).unwrap_or(false);
        let hidden = name.starts_with('.') || meta.as_ref().is_some_and(os_hidden);
        out.push(Entry { name, path, dir, link, hidden });
    }
    out.sort_by_key(sort_key);
    let more = out.len().saturating_sub(limit) + usize::from(capped);
    out.truncate(limit);
    Ok((out, more))
}

/// 심볼릭 링크 폴더 `path`가 조상으로 되돌아가는 고리인가(펼치면 끝없이 이어진다). 풀 수 없으면 고리로 본다.
pub fn link_loops(path: &Path) -> bool {
    let Ok(target) = std::fs::canonicalize(path) else { return true };
    path.ancestors().skip(1).any(|a| std::fs::canonicalize(a).is_ok_and(|c| c.starts_with(&target)))
}

/// 파일 탐색기 모델.
#[derive(Debug, Default)]
pub struct FilesModel {
    roots: Vec<PathBuf>,
    dirs: HashMap<PathBuf, DirState>,
    expanded: BTreeSet<PathBuf>,
    /// 다시 읽어야 하지만 읽는 동안 옛 목록을 그대로 보이는 폴더(선택·스크롤이 흔들리지 않게).
    stale: BTreeSet<PathBuf>,
    /// 지금 읽고 있는 폴더.
    inflight: BTreeSet<PathBuf>,
    show_hidden: bool,
    filter: String,
}

impl FilesModel {
    pub fn new(roots: Vec<PathBuf>, show_hidden: bool) -> Self {
        let mut m = Self { show_hidden, ..Self::default() };
        for r in roots {
            m.add_root(r);
        }
        m
    }

    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    /// 루트를 더한다(이미 있거나 어떤 루트의 안쪽이면 더하지 않는다). 더했으면 `true`.
    pub fn add_root(&mut self, path: PathBuf) -> bool {
        if self.roots.iter().any(|r| same(r, &path)) {
            return false;
        }
        self.roots.push(path.clone());
        self.expanded.insert(path);
        true
    }

    /// 루트를 뺀다(그 아래 펼침·읽은 것도 버린다).
    pub fn remove_root(&mut self, path: &Path) -> bool {
        let before = self.roots.len();
        self.roots.retain(|r| !same(r, path));
        if self.roots.len() == before {
            return false;
        }
        self.expanded.retain(|p| !p.starts_with(path));
        self.dirs.retain(|p, _| !p.starts_with(path));
        self.stale.retain(|p| !p.starts_with(path));
        self.inflight.retain(|p| !p.starts_with(path));
        true
    }

    pub fn is_root(&self, path: &Path) -> bool {
        self.roots.iter().any(|r| same(r, path))
    }

    /// 지금 보이는 루트 뒤에 오는 첫 루트 기준 부모 루트(`path`가 속한 루트).
    pub fn root_of(&self, path: &Path) -> Option<&PathBuf> {
        self.roots.iter().filter(|r| path.starts_with(r)).max_by_key(|r| r.components().count())
    }

    pub fn show_hidden(&self) -> bool {
        self.show_hidden
    }

    pub fn set_show_hidden(&mut self, on: bool) {
        self.show_hidden = on;
    }

    pub fn filter(&self) -> &str {
        &self.filter
    }

    pub fn set_filter(&mut self, text: &str) {
        self.filter = text.trim().to_string();
    }

    pub fn is_expanded(&self, path: &Path) -> bool {
        self.expanded.contains(path)
    }

    /// 읽은 항목 총수.
    pub fn loaded_count(&self) -> usize {
        self.dirs.values().map(|d| if let DirState::Loaded { entries, .. } = d { entries.len() } else { 0 }).sum()
    }

    /// 읽어야 하는가(읽은 적 없거나 낡았고, 읽는 중이 아니다).
    pub fn needs_load(&self, path: &Path) -> bool {
        (!self.dirs.contains_key(path) || self.stale.contains(path)) && !self.inflight.contains(path)
    }

    /// 읽기를 시작했다고 적는다. 처음 읽는 폴더는 "읽는 중" 줄을 보인다(옛 목록이 있으면 그대로 둔다).
    pub fn mark_loading(&mut self, path: &Path) {
        self.inflight.insert(path.to_path_buf());
        self.dirs.entry(path.to_path_buf()).or_insert(DirState::Loading);
    }

    /// 읽은 결과를 받아 둘 수 있는가(그 사이 접히거나 루트가 빠졌으면 버린다). 못 받으면 읽는 중 표시를 거둔다.
    pub fn accepts(&mut self, path: &Path) -> bool {
        let ok = self.inflight.remove(path) && self.expanded.contains(path);
        if !ok && matches!(self.dirs.get(path), Some(DirState::Loading)) {
            self.dirs.remove(path);
        }
        ok
    }

    pub fn set_dir(&mut self, path: &Path, state: DirState) {
        self.inflight.remove(path);
        self.stale.remove(path);
        self.dirs.insert(path.to_path_buf(), state);
    }

    pub fn dir_state(&self, path: &Path) -> Option<&DirState> {
        self.dirs.get(path)
    }

    /// 다시 읽게 한다(펼침은 그대로). 읽은 목록이 있으면 새 결과가 올 때까지 그대로 보인다.
    pub fn invalidate(&mut self, path: &Path) {
        match self.dirs.get(path) {
            Some(DirState::Loaded { .. }) => {
                self.stale.insert(path.to_path_buf());
            }
            Some(DirState::Loading) => {}
            _ => {
                self.dirs.remove(path);
            }
        }
    }

    pub fn invalidate_all(&mut self) {
        let all: Vec<PathBuf> = self.dirs.keys().cloned().collect();
        for p in all {
            self.invalidate(&p);
        }
    }

    /// 지금 펼쳐져 있고 읽어야 하는 폴더들.
    pub fn pending_loads(&self) -> Vec<PathBuf> {
        self.expanded.iter().filter(|p| self.needs_load(p)).cloned().collect()
    }

    pub fn expanded_dirs(&self) -> impl Iterator<Item = &PathBuf> {
        self.expanded.iter()
    }

    /// 폴더 펼치기. 깊이·총량 한도를 넘거나 링크 고리면 `Err(까닭 키)`.
    pub fn expand(&mut self, path: &Path, link: bool) -> Result<(), &'static str> {
        if self.expanded.contains(path) {
            return Ok(());
        }
        let depth = self.root_of(path).map(|r| path.components().count().saturating_sub(r.components().count())).unwrap_or(0);
        if depth > MAX_DEPTH {
            return Err("files.error.too_deep");
        }
        if self.loaded_count() >= LOAD_LIMIT {
            return Err("files.error.too_many");
        }
        if link && link_loops(path) {
            return Err("files.error.link_loop");
        }
        self.expanded.insert(path.to_path_buf());
        Ok(())
    }

    pub fn collapse(&mut self, path: &Path) {
        // 루트는 접을 수 있다(보이는 것은 그대로 두고 하위만 숨김)
        self.expanded.remove(path);
    }

    fn passes_hidden(&self, e: &Entry) -> bool {
        self.show_hidden || !e.hidden
    }

    /// 거르기: 이 폴더 아래(읽은 범위)에 글이 든 이름이 있는가.
    fn dir_has_match(&self, dir: &Path, needle: &str, memo: &mut HashMap<PathBuf, bool>) -> bool {
        if let Some(v) = memo.get(dir) {
            return *v;
        }
        let hit = match self.dirs.get(dir) {
            Some(DirState::Loaded { entries, .. }) => entries.iter().filter(|e| self.passes_hidden(e)).any(|e| {
                e.name.to_lowercase().contains(needle) || (e.dir && self.dir_has_match(&e.path, needle, memo))
            }),
            _ => false,
        };
        memo.insert(dir.to_path_buf(), hit);
        hit
    }

    /// 보이는 줄.
    pub fn rows(&self) -> Vec<Row> {
        let needle = self.filter.to_lowercase();
        let filtering = !needle.is_empty();
        let mut memo = HashMap::new();
        let mut out = Vec::new();
        for root in &self.roots {
            let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty()).unwrap_or_else(|| root.display().to_string());
            let root_match = filtering && name.to_lowercase().contains(&needle);
            if filtering && !root_match && !self.dir_has_match(root, &needle, &mut memo) {
                continue;
            }
            let expanded = if filtering { true } else { self.expanded.contains(root) };
            out.push(Row {
                path: root.clone(),
                name,
                depth: 0,
                dir: true,
                link: false,
                hidden: false,
                expanded,
                root: true,
                kind: RowKind::Entry,
            });
            if expanded {
                self.push_children(root, 1, &needle, &mut memo, &mut out);
            }
        }
        out
    }

    fn push_children(&self, dir: &Path, depth: usize, needle: &str, memo: &mut HashMap<PathBuf, bool>, out: &mut Vec<Row>) {
        let filtering = !needle.is_empty();
        let note = |kind: RowKind| Row {
            path: dir.to_path_buf(),
            name: String::new(),
            depth,
            dir: false,
            link: false,
            hidden: false,
            expanded: false,
            root: false,
            kind,
        };
        match self.dirs.get(dir) {
            None | Some(DirState::Loading) => {
                if !filtering {
                    out.push(note(RowKind::Loading));
                }
            }
            Some(DirState::Failed(e)) => out.push(note(RowKind::Failed(e.clone()))),
            Some(DirState::Loaded { entries, more }) => {
                for e in entries.iter().filter(|e| self.passes_hidden(e)) {
                    let name_hit = filtering && e.name.to_lowercase().contains(needle);
                    let below = filtering && e.dir && self.dir_has_match(&e.path, needle, memo);
                    if filtering && !name_hit && !below {
                        continue;
                    }
                    let expanded = e.dir && if filtering { below } else { self.expanded.contains(&e.path) };
                    out.push(Row {
                        path: e.path.clone(),
                        name: e.name.clone(),
                        depth,
                        dir: e.dir,
                        link: e.link,
                        hidden: e.hidden,
                        expanded,
                        root: false,
                        kind: RowKind::Entry,
                    });
                    if expanded {
                        self.push_children(&e.path, depth + 1, needle, memo, out);
                    }
                }
                if *more > 0 && !filtering {
                    out.push(note(RowKind::More(*more)));
                }
            }
        }
    }
}

fn same(a: &Path, b: &Path) -> bool {
    if cfg!(windows) { a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()) } else { a == b }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> (tempfile::TempDir, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("proj");
        for p in ["src/a.sql", "src/Zeta.js", "src/sub/deep.txt", "docs/readme.md", ".git/config", "b.db", "A.txt"] {
            let f = root.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, b"x").unwrap();
        }
        (d, root)
    }

    fn names(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|r| match &r.kind {
                RowKind::Entry => format!("{}{}{}", "  ".repeat(r.depth), r.name, if r.dir { "/" } else { "" }),
                RowKind::Loading => format!("{}…", "  ".repeat(r.depth)),
                RowKind::Failed(_) => format!("{}!", "  ".repeat(r.depth)),
                RowKind::More(n) => format!("{}+{n}", "  ".repeat(r.depth)),
            })
            .collect()
    }

    fn load(m: &mut FilesModel, dir: &Path) {
        let (entries, more) = read_dir_limited(dir, DIR_LIMIT).unwrap();
        m.set_dir(dir, DirState::Loaded { entries, more });
    }

    #[test]
    fn folders_first_sorted_ignoring_case_and_hidden_filtered() {
        let (_d, root) = tree();
        let mut m = FilesModel::new(vec![root.clone()], false);
        assert_eq!(names(&m.rows()), ["proj/", "  …"], "읽기 전에는 읽는 중 줄");
        assert!(m.needs_load(&root));
        m.mark_loading(&root);
        assert!(!m.needs_load(&root), "읽는 중에는 다시 시작하지 않는다");
        load(&mut m, &root);
        assert_eq!(names(&m.rows()), ["proj/", "  docs/", "  src/", "  A.txt", "  b.db"], ".git 숨김");
        m.set_show_hidden(true);
        assert_eq!(names(&m.rows()), ["proj/", "  .git/", "  docs/", "  src/", "  A.txt", "  b.db"]);
    }

    #[test]
    fn invalidate_keeps_the_old_list_until_the_new_one_arrives() {
        let (_d, root) = tree();
        let mut m = FilesModel::new(vec![root.clone()], false);
        load(&mut m, &root);
        let before = names(&m.rows());
        m.invalidate(&root);
        assert_eq!(names(&m.rows()), before, "다시 읽는 동안에도 옛 목록");
        assert!(m.needs_load(&root));
        m.mark_loading(&root);
        assert!(!m.needs_load(&root) && names(&m.rows()) == before);
        // 그 사이 접히면 결과를 받지 않는다
        m.collapse(&root);
        assert!(!m.accepts(&root));
        m.expand(&root, false).unwrap();
        m.mark_loading(&root);
        assert!(m.accepts(&root));
    }

    #[test]
    fn expand_collapse_and_nested_rows() {
        let (_d, root) = tree();
        let mut m = FilesModel::new(vec![root.clone()], false);
        load(&mut m, &root);
        let src = root.join("src");
        m.expand(&src, false).unwrap();
        assert!(m.needs_load(&src));
        load(&mut m, &src);
        assert_eq!(names(&m.rows())[..6], ["proj/", "  docs/", "  src/", "    sub/", "    a.sql", "    Zeta.js"]);
        m.collapse(&src);
        assert!(!names(&m.rows()).iter().any(|n| n.contains("a.sql")));
        // 루트를 접으면 하위가 사라지고 루트 줄만 남는다
        m.collapse(&root);
        assert_eq!(names(&m.rows()), ["proj/"]);
    }

    #[test]
    fn filter_keeps_matches_and_their_ancestors_among_loaded_folders() {
        let (_d, root) = tree();
        let mut m = FilesModel::new(vec![root.clone()], false);
        load(&mut m, &root);
        m.expand(&root.join("src"), false).unwrap();
        load(&mut m, &root.join("src"));
        m.set_filter("zeta");
        assert_eq!(names(&m.rows()), ["proj/", "  src/", "    Zeta.js"]);
        m.set_filter("nothing-here");
        assert!(m.rows().is_empty(), "맞는 것이 없으면 루트도 숨김");
        m.set_filter("PROJ");
        assert_eq!(names(&m.rows()), ["proj/"], "루트 이름이 맞으면 루트만(하위는 이름이 맞는 것만)");
    }

    #[test]
    fn roots_add_remove_and_dedupe() {
        let (_d, root) = tree();
        let mut m = FilesModel::new(Vec::new(), false);
        assert!(m.add_root(root.clone()));
        assert!(!m.add_root(root.clone()));
        assert!(m.is_root(&root) && m.root_of(&root.join("src/a.sql")) == Some(&root));
        load(&mut m, &root);
        assert!(m.remove_root(&root));
        assert!(m.rows().is_empty() && m.dir_state(&root).is_none());
        assert!(!m.remove_root(&root));
    }

    #[test]
    fn limits_report_the_rest_and_depth_is_capped() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..25 {
            std::fs::write(d.path().join(format!("f{i:02}.txt")), b"x").unwrap();
        }
        let (entries, more) = read_dir_limited(d.path(), 10).unwrap();
        assert_eq!((entries.len(), more), (10, 15));
        let mut m = FilesModel::new(vec![d.path().to_path_buf()], false);
        m.set_dir(d.path(), DirState::Loaded { entries, more });
        let rows = names(&m.rows());
        assert_eq!(rows.last().unwrap(), "  +15");
        // 깊이 한도
        let mut deep = d.path().to_path_buf();
        for _ in 0..(MAX_DEPTH + 2) {
            deep.push("d");
        }
        assert_eq!(m.expand(&deep, false), Err("files.error.too_deep"));
        // 읽기 실패 줄
        let missing = d.path().join("none");
        assert!(read_dir_limited(&missing, 10).is_err());
        m.set_dir(d.path(), DirState::Failed("denied".into()));
        let root_label = format!("{}/", d.path().file_name().unwrap().to_string_lossy());
        assert_eq!(names(&m.rows()), [root_label, "  !".to_string()]);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_loops_are_detected() {
        let (_d, root) = tree();
        let link = root.join("src/back");
        std::os::unix::fs::symlink(&root, &link).unwrap();
        assert!(link_loops(&link));
        let ok = root.join("docs/ptr");
        std::os::unix::fs::symlink(root.join("src"), &ok).unwrap();
        assert!(!link_loops(&ok));
    }
}
