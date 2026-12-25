//! 서식 관리 규칙(원본 `LumiMD.TemplateManagerForm` + `LumiMD.Templates` 의 숨김 목록).
//!
//! 원본 규칙:
//! - 뿌리가 넷: 서식·조각 × **배포본**(프로그램 것, 읽기 전용) · **내 것**(사용자 것). 같은 상대 경로면 내 것이 이긴다
//!   (목록 쪽 규칙은 `md_studio_files::templates`).
//! - 고치는 것은 「편집기에서 열기」 — 창 안에 편집기를 두지 않는다. 배포본은 먼저 「내 것으로 복사」한 뒤 복사본을 고친다.
//! - 배포본은 지우지 않고 **숨긴다**: 내 것 뿌리의 `.hidden`(한 줄에 열쇠 하나, 뿌리 기준 상대 경로 소문자 `분류/파일.md`).
//!   못 읽으면 아무것도 숨기지 않는다. 숨긴 것이 하나도 없으면 파일을 남기지 않는다. 배포본 **그룹**은 숨길 수 없다.
//! - 그룹 = 폴더(한 겹). 새 그룹·새 서식을 배포본에서 누르면 같은 갈래의 내 것에 만든다.
//! - 새 서식은 빈 파일이 아니라 `# {{커서}}` 한 줄(BOM 없이)로 만들고 바로 연다. 같은 이름이 있으면 거절.
//! - 지우기는 되돌릴 수 없고(휴지통 아님) 그룹은 안의 것까지 지운다 — 늘 묻는다(묻기는 화면 몫).
//! - 미리 보기는 앞 200줄 + `…`.

use std::path::{Path, PathBuf};

/// 숨김 목록 파일 이름(내 것 뿌리 안).
pub const HIDDEN_FILE: &str = ".hidden";
/// 미리 보기 줄 수.
pub const PREVIEW_LINES: usize = 200;

/// 서식 갈래.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Document,
    Snippet,
}

/// 뿌리 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Root {
    pub kind: Kind,
    pub shipped: bool,
    pub path: PathBuf,
}

/// 나무 마디 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    Root,
    Folder,
    File,
}

/// 나무 마디(평평한 목록, `depth` 로 들여쓴다).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub kind: NodeKind,
    /// 뿌리 차례(`roots` 의 자리).
    pub root: usize,
    pub depth: usize,
    /// 보일 이름(파일은 확장자 없이).
    pub name: String,
    pub path: PathBuf,
}

fn is_md(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("md"))
}

fn sorted_entries(dir: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            dirs.push(p);
        } else if p.is_file() && is_md(&p) {
            files.push(p);
        }
    }
    let key = |p: &PathBuf| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    files.sort_by_key(key);
    dirs.sort_by_key(key);
    (files, dirs)
}

fn stem(p: &Path) -> String {
    p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// 나무를 세운다: 뿌리마다 [뿌리] → 뿌리 바로 아래 서식 → 그룹 → 그룹 안 서식. 숨긴 배포본은 빼지 **않는다**
/// (원본도 관리 창에서는 파일 그대로 보인다 — 숨김은 고르는 창의 일). `hidden_marks` 로 숨김 여부를 따로 묻는다.
pub fn build_tree(roots: &[Root]) -> Vec<Node> {
    let mut out = Vec::new();
    for (ri, r) in roots.iter().enumerate() {
        out.push(Node { kind: NodeKind::Root, root: ri, depth: 0, name: String::new(), path: r.path.clone() });
        if !r.path.is_dir() {
            continue;
        }
        let (files, dirs) = sorted_entries(&r.path);
        for f in files {
            out.push(Node { kind: NodeKind::File, root: ri, depth: 1, name: stem(&f), path: f });
        }
        for d in dirs {
            let name = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            out.push(Node { kind: NodeKind::Folder, root: ri, depth: 1, name, path: d.clone() });
            let (files, _) = sorted_entries(&d);
            for f in files {
                out.push(Node { kind: NodeKind::File, root: ri, depth: 2, name: stem(&f), path: f });
            }
        }
    }
    out
}

/// 뿌리 기준 상대 열쇠(`분류/파일.md` 또는 `파일.md`, 소문자 `/`) — 숨김 목록의 열쇠와 같은 꼴.
pub fn relative_key(root: &Path, path: &Path) -> String {
    let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let key = match path.parent() {
        Some(dir) if dir != root => format!("{}/{}", dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), file),
        _ => file,
    };
    key.to_lowercase()
}

/// 숨김 열쇠들(내 것 뿌리의 `.hidden`). 없거나 못 읽으면 빈 목록.
pub fn hidden_keys(user_root: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(user_root.join(HIDDEN_FILE)) else { return Vec::new() };
    text.lines().map(|l| l.trim().to_lowercase()).filter(|l| !l.is_empty()).collect()
}

/// 숨기기·드러내기. 숨긴 것이 하나도 없으면 파일을 지운다.
pub fn set_hidden(user_root: &Path, key: &str, hide: bool) -> std::io::Result<()> {
    let want = key.trim().to_lowercase();
    if want.is_empty() {
        return Ok(());
    }
    let mut keep: Vec<String> = hidden_keys(user_root).into_iter().filter(|k| *k != want).collect();
    if hide {
        keep.push(want);
    }
    let file = user_root.join(HIDDEN_FILE);
    if keep.is_empty() {
        if file.exists() {
            std::fs::remove_file(&file)?;
        }
        return Ok(());
    }
    std::fs::create_dir_all(user_root)?;
    std::fs::write(&file, keep.join("\n") + "\n")
}

/// 관리 작업 실패.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpError {
    /// 이름이 비었거나 쓸 수 없는 글자(경로 구분자·`..`·Windows 금지 글자).
    BadName,
    /// 같은 이름이 이미 있다.
    Exists(PathBuf),
    /// 배포본은 고칠 수 없다.
    ShippedReadOnly,
    /// 배포본 그룹은 숨길 수 없다.
    ShippedGroup,
    Io(String),
}

impl From<std::io::Error> for OpError {
    fn from(e: std::io::Error) -> Self {
        OpError::Io(e.to_string())
    }
}

/// 새 이름 검사: 비지 않고, 경로를 품지 않는다.
pub fn valid_name(name: &str) -> Option<String> {
    let n = name.trim();
    let bad = n.is_empty()
        || n == "."
        || n == ".."
        || n.chars().any(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control())
        || n.ends_with('.');
    (!bad).then(|| n.to_string())
}

/// 새 그룹(폴더)을 `root` 안에 만든다.
pub fn new_group(root: &Path, name: &str) -> Result<PathBuf, OpError> {
    let n = valid_name(name).ok_or(OpError::BadName)?;
    let dir = root.join(n);
    if dir.exists() {
        return Err(OpError::Exists(dir));
    }
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// 새 서식을 `dir` 안에 만든다(`# {{커서}}` 한 줄, BOM 없이). 확장자는 붙인다.
pub fn new_template(dir: &Path, name: &str) -> Result<PathBuf, OpError> {
    let n = valid_name(name).ok_or(OpError::BadName)?;
    let n = n.strip_suffix(".md").unwrap_or(&n).to_string();
    let file = dir.join(format!("{n}.md"));
    if file.exists() {
        return Err(OpError::Exists(file));
    }
    std::fs::create_dir_all(dir)?;
    std::fs::write(&file, "# {{커서}}\n")?;
    Ok(file)
}

/// 배포본 서식을 내 것으로 복사한다(같은 상대 경로). 이미 있으면 거절.
pub fn copy_to_mine(shipped_root: &Path, mine_root: &Path, file: &Path) -> Result<PathBuf, OpError> {
    let key_parts: Vec<String> = {
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match file.parent() {
            Some(d) if d != shipped_root => vec![d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), name],
            _ => vec![name],
        }
    };
    let target = key_parts.iter().fold(mine_root.to_path_buf(), |p, s| p.join(s));
    if target.exists() {
        return Err(OpError::Exists(target));
    }
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::copy(file, &target)?;
    Ok(target)
}

/// 이름 바꾸기(내 것만 — 배포본 판정은 부른 쪽). 서식은 `.md` 를 붙인다.
pub fn rename(path: &Path, new_name: &str, is_folder: bool) -> Result<PathBuf, OpError> {
    let n = valid_name(new_name).ok_or(OpError::BadName)?;
    let parent = path.parent().ok_or(OpError::BadName)?;
    let target = if is_folder { parent.join(&n) } else { parent.join(format!("{}.md", n.strip_suffix(".md").unwrap_or(&n))) };
    if target == path {
        return Ok(target);
    }
    // 대소문자만 바꾸는 것은 허용(Windows 는 같은 파일로 본다)
    let case_only = target.to_string_lossy().to_lowercase() == path.to_string_lossy().to_lowercase();
    if target.exists() && !case_only {
        return Err(OpError::Exists(target));
    }
    std::fs::rename(path, &target)?;
    Ok(target)
}

/// 지우기(내 것만). 그룹은 안의 것까지.
pub fn delete(path: &Path, is_folder: bool) -> Result<(), OpError> {
    if is_folder { std::fs::remove_dir_all(path)? } else { std::fs::remove_file(path)? }
    Ok(())
}

/// 미리 보기 글(앞 200줄, 넘으면 `…`). 못 읽으면 빈 글.
pub fn preview(path: &Path) -> String {
    let Ok(bytes) = std::fs::read(path) else { return String::new() };
    let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let lines: Vec<&str> = text.split('\n').collect();
    if lines.len() > PREVIEW_LINES {
        let mut v = lines[..PREVIEW_LINES].to_vec();
        v.push("…");
        v.join("\n")
    } else {
        text.to_string()
    }
}

/// 단추 켜기 규칙(원본 `ShowInfo`: 할 수 있는 것만 켠다).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Buttons {
    pub open: bool,
    pub copy: bool,
    pub rename: bool,
    pub delete: bool,
}

pub fn buttons(node: Option<&Node>, roots: &[Root]) -> Buttons {
    let Some(n) = node else { return Buttons::default() };
    let shipped = roots.get(n.root).is_some_and(|r| r.shipped);
    let is_file = n.kind == NodeKind::File;
    let not_root = n.kind != NodeKind::Root;
    Buttons { open: is_file, copy: is_file && shipped, rename: not_root && !shipped, delete: not_root && (!shipped || is_file) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_list_round_trip() {
        let t = tempfile::tempdir().unwrap();
        let u = t.path().join("mine");
        assert!(hidden_keys(&u).is_empty());
        set_hidden(&u, "개발/PR.md", true).unwrap();
        set_hidden(&u, "A.md", true).unwrap();
        set_hidden(&u, "a.md", true).unwrap();
        assert_eq!(hidden_keys(&u), ["개발/pr.md", "a.md"], "소문자·겹치지 않음");
        set_hidden(&u, "개발/pr.md", false).unwrap();
        set_hidden(&u, "a.md", false).unwrap();
        assert!(!u.join(HIDDEN_FILE).exists(), "숨긴 것이 없으면 파일을 남기지 않는다");
    }

    #[test]
    fn tree_ops_and_buttons() {
        let t = tempfile::tempdir().unwrap();
        let ship = t.path().join("ship");
        let mine = t.path().join("mine");
        std::fs::create_dir_all(ship.join("개발")).unwrap();
        std::fs::write(ship.join("개발/PR.md"), "pr").unwrap();
        std::fs::write(ship.join("빈.md"), "").unwrap();
        std::fs::write(ship.join("note.txt"), "").unwrap();
        let roots = vec![Root { kind: Kind::Document, shipped: true, path: ship.clone() }, Root { kind: Kind::Document, shipped: false, path: mine.clone() }];
        let tree = build_tree(&roots);
        let names: Vec<(NodeKind, &str, usize)> = tree.iter().map(|n| (n.kind, n.name.as_str(), n.depth)).collect();
        assert_eq!(
            names,
            [(NodeKind::Root, "", 0), (NodeKind::File, "빈", 1), (NodeKind::Folder, "개발", 1), (NodeKind::File, "PR", 2), (NodeKind::Root, "", 0)]
        );
        assert_eq!(relative_key(&ship, &ship.join("개발/PR.md")), "개발/pr.md");
        assert_eq!(relative_key(&ship, &ship.join("빈.md")), "빈.md");
        // 배포본 파일: 열기·복사·지우기(=숨기기)만, 이름 바꾸기 없음. 배포본 그룹: 아무것도.
        assert_eq!(buttons(Some(&tree[3]), &roots), Buttons { open: true, copy: true, rename: false, delete: true });
        assert_eq!(buttons(Some(&tree[2]), &roots), Buttons::default());
        assert_eq!(buttons(Some(&tree[0]), &roots), Buttons::default());

        let copied = copy_to_mine(&ship, &mine, &ship.join("개발/PR.md")).unwrap();
        assert_eq!(copied, mine.join("개발").join("PR.md"));
        assert_eq!(copy_to_mine(&ship, &mine, &ship.join("개발/PR.md")), Err(OpError::Exists(copied.clone())));
        let g = new_group(&mine, "회의").unwrap();
        assert!(matches!(new_group(&mine, "회의"), Err(OpError::Exists(_))));
        assert_eq!(new_group(&mine, "a/b"), Err(OpError::BadName));
        let f = new_template(&g, "주간").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "# {{커서}}\n");
        assert!(matches!(new_template(&g, "주간.md"), Err(OpError::Exists(_))));
        let r = rename(&f, "월간", false).unwrap();
        assert_eq!(r, g.join("월간.md"));
        let rg = rename(&g, "모임", true).unwrap();
        assert!(rg.join("월간.md").exists());
        delete(&rg, true).unwrap();
        assert!(!rg.exists());
        let mine_tree = build_tree(&roots[1..]);
        assert_eq!(buttons(Some(&mine_tree[1]), &roots[1..]), Buttons { open: false, copy: false, rename: true, delete: true }, "내 것 그룹");
    }

    #[test]
    fn preview_cuts_at_200_lines() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("x.md");
        let text: String = (0..250).map(|i| format!("{i}\r\n")).collect();
        std::fs::write(&p, format!("\u{feff}{text}")).unwrap();
        let v = preview(&p);
        assert!(v.starts_with("0\n1\n") && v.ends_with("199\n…"));
        assert_eq!(preview(&t.path().join("없음.md")), "");
        assert!(valid_name(" con.").is_none() && valid_name("..").is_none() && valid_name("보고서").is_some());
    }

    /// 이름 규칙 가장자리: 앞뒤 공백은 떼고, 경로·Windows 금지 글자·끝 점·제어 문자는 거절. 서식 이름의 `.md` 는 한 번만.
    #[test]
    fn names_are_trimmed_and_paths_rejected() {
        assert_eq!(valid_name("  회의록  ").as_deref(), Some("회의록"));
        for bad in ["", "   ", ".", "..", "a/b", "a\\b", "c:", "x*y", "q?", "\"t\"", "<a>", "a|b", "끝.", "탭\u{7}"] {
            assert!(valid_name(bad).is_none(), "{bad:?} 는 거절");
        }
        let t = tempfile::tempdir().unwrap();
        let f = new_template(t.path(), "보고서.md").unwrap();
        assert_eq!(f, t.path().join("보고서.md"), "확장자를 두 번 붙이지 않는다");
        assert_eq!(new_template(t.path(), "a/b"), Err(OpError::BadName));
        // 대소문자만 바꾸는 이름 바꾸기는 허용(같은 이름 있음 오류가 아니다)
        let g = t.path().join("Plan.md");
        std::fs::write(&g, "x").unwrap();
        assert_eq!(rename(&g, "plan", false).unwrap(), t.path().join("plan.md"));
        assert_eq!(rename(&t.path().join("plan.md"), "보고서", false), Err(OpError::Exists(t.path().join("보고서.md"))));
    }

    /// 열쇠는 뿌리 기준 한 겹(`그룹/파일.md`)·소문자. 아무것도 고르지 않으면 단추는 모두 꺼진다. 없는 뿌리는 뿌리 마디만.
    #[test]
    fn keys_buttons_and_missing_roots() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        assert_eq!(relative_key(root, &root.join("개발").join("PR 서식.MD")), "개발/pr 서식.md");
        assert_eq!(buttons(None, &[]), Buttons::default());
        let roots = vec![Root { kind: Kind::Snippet, shipped: false, path: root.join("없음") }];
        let tree = build_tree(&roots);
        assert_eq!(tree.len(), 1);
        assert_eq!(tree[0].kind, NodeKind::Root);
        // 숨김 목록의 빈 줄·공백은 무시
        std::fs::write(root.join(HIDDEN_FILE), "\n  A.md  \n\n").unwrap();
        assert_eq!(hidden_keys(root), ["a.md"]);
        set_hidden(root, "  ", true).unwrap();
        assert_eq!(hidden_keys(root), ["a.md"], "빈 열쇠는 무시");
    }
}

