//! 작업 폴더 파일 기능(docs/71 11.7절): 폴더 단위 기본 플러그인(폴더 통계·앞맺음 일괄 편집·파일명 점검·안 쓰는 그림)이 쓴다.
//! 탭을 열지 않고 파일을 읽고(`workspace.files`·`workspace.read`·`workspace.exists`), 고칠 파일은 **요청으로 적어 두었다가**
//! 실행이 끝난 뒤 앱이 쓴다(`workspace.write` → [`Session::writes`], 실제 쓰기는 [`apply_write`]).
//!
//! - **닿는 곳**(2026-11-15 보안 점검 M5 후속): 사용자가 연 **작업 폴더**([`Session::roots`] — 탐색기의 작업 폴더)는 하위 폴더 전체.
//!   작업 폴더 밖 **열린 문서의 폴더**([`DocScope`])는 그 폴더의 파일(하위 폴더 제외) + 그 문서가 링크·그림으로 가리키는 경로(문서 폴더
//!   아래인 것만)뿐이다 — 다운로드 폴더의 문서 하나를 열었다고 다운로드 폴더 전체 하위 트리가 열리면 안 된다. 참조 목록은 실행을 시작할 때
//!   그때의 문서 글로 한 번 만든다([`Session::scope_open_documents`] — 실행 중 플러그인이 문서에 링크를 써 넣어 범위를 넓히지 못한다).
//!   막힌 폴더(앱 설정·플러그인 폴더 …, [`Session::blocked`])는 뿌리 안이어도 거절. 심볼릭 링크는 따라가지 않는다(뿌리 밖으로 나가는 길).
//!   드라이브 뿌리·홈 폴더 자체·홈의 윗 폴더는 뿌리로 받지 않고([`usable_root`]), 뿌리 아래의 숨김 폴더·파일(`.` 시작)은 경로를 바로
//!   적어도 거절한다(2026-11-15 보안 점검 M5). 쓰기는 마크다운·텍스트만([`WRITE_EXTS`]).
//! - **읽기**: 문서 확장자([`crate::ops::DOC_EXTS`])만, 파일 하나 [`MAX_READ_BYTES`], 한 실행 합계 [`MAX_READ_TOTAL`].
//! - **쓰기**: 이 실행에서 **읽은 파일만**(읽은 내용의 지문을 함께 적는다 — 그 사이 바뀌었으면 앱이 쓰지 않는다), 한 실행 [`MAX_WRITES`] 개.
//!   원래 파일의 BOM·줄 끝(CRLF)은 지킨다.
//! - 권한 범주: 읽기 `workspace.read`, 쓰기 `workspace.write`(권한 배지·실행 확인에 경고 색).

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{DocOrigin, DocSnapshot, Session};
use crate::ops::{DOC_EXTS, read_document_text};

/// `workspace.files` 가 돌려줄 수 있는 파일 수(기본 [`DEFAULT_FILES`]).
pub const MAX_FILES: usize = 5_000;
pub const DEFAULT_FILES: usize = 2_000;
/// 파일 하나를 읽을 수 있는 크기.
pub const MAX_READ_BYTES: u64 = 4 * 1024 * 1024;
/// 한 실행이 읽을 수 있는 합계.
pub const MAX_READ_TOTAL: u64 = 64 * 1024 * 1024;
/// 한 실행이 적을 수 있는 쓰기 요청 수.
pub const MAX_WRITES: usize = 500;
/// `workspace.exists` 한 번에 물을 수 있는 경로 수.
pub const MAX_EXISTS: usize = 5_000;
/// 폴더를 내려가는 깊이.
const MAX_DEPTH: usize = 12;
/// `workspace.write` 가 쓸 수 있는 확장자.
pub const WRITE_EXTS: [&str; 5] = ["md", "markdown", "mdown", "mkd", "txt"];
/// 내려가지 않는 폴더(빌드 산출물·의존성·버전 관리).
const SKIP_DIRS: [&str; 6] = [".git", "node_modules", "target", ".svn", ".hg", "__pycache__"];

/// 쓰기 요청 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileWrite {
    pub path: PathBuf,
    /// 새 글(LF).
    pub text: String,
    /// 이 실행이 읽은 글(LF)의 지문 — 쓰기 직전 파일의 글이 이것과 다르면 쓰지 않는다.
    pub base: String,
}

/// 글 지문(SHA-256 소문자 16진).
pub fn digest(text: &str) -> String {
    Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// 견주기용 꼴. Windows 는 대소문자를 가리지 않고 `/`·`\` 가 같은 구분자라 소문자 + `\` 로 맞춘다. 그 밖(Linux·macOS)은
/// 그대로 — 대소문자가 다른 폴더는 다른 폴더이고 `\` 는 이름의 한 글자다(`/home/u/notes\x.md` 는 `notes` 안이 아니라 형제 파일).
fn norm(p: &Path) -> String {
    if cfg!(windows) {
        p.to_string_lossy().trim_start_matches(r"\\?\").replace('/', "\\").trim_end_matches('\\').to_lowercase()
    } else {
        let s = p.to_string_lossy();
        let t = s.trim_end_matches('/');
        if t.is_empty() { s.chars().take(1).collect() } else { t.to_string() }
    }
}

/// `path` 가 `root` 이거나 그 안인가. Windows 는 글자 비교([`norm`]), 그 밖은 [`Path::starts_with`](경로 성분 비교).
pub(crate) fn under(path: &Path, root: &Path) -> bool {
    if cfg!(windows) {
        let (p, r) = (norm(path), norm(root));
        p == r || p.strip_prefix(&r).is_some_and(|rest| rest.starts_with('\\'))
    } else {
        path.starts_with(root)
    }
}

/// `root` 아래 `path` 의 상대 성분들(이름). [`under`] 가 참일 때만 부른다.
fn rel_names(path: &Path, root: &Path) -> Vec<String> {
    if cfg!(windows) {
        let (p, r) = (norm(path), norm(root));
        p.get(r.len()..).unwrap_or("").split('\\').filter(|c| !c.is_empty()).map(str::to_string).collect()
    } else {
        path.strip_prefix(root).map(|r| r.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect()).unwrap_or_default()
    }
}

/// 확장 길이 접두사를 뗀 경로(드라이브 경로만 — UNC 꼴은 그대로). 스크립트에 돌려준 경로를 다시 받을 수 있게.
fn plain(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy().to_string();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => p,
    }
}

/// 실제 경로(확장 길이 접두사 없이).
fn canon(p: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(p).ok().map(plain)
}

/// 경로를 실제 경로로(없는 파일은 부모의 실제 경로 + 이름). `..` 가 남으면 거절.
fn real(path: &Path) -> Option<PathBuf> {
    if !path.is_absolute() || path.components().any(|c| matches!(c, Component::ParentDir)) {
        return None;
    }
    if let Some(c) = canon(path) {
        return Some(c);
    }
    // 없는 경로: 실제로 있는 가장 가까운 윗 폴더의 실제 경로 + 나머지 이름(없는 폴더 안의 없는 파일도 작업 폴더 안인지 가릴 수 있다)
    let mut rest: Vec<&std::ffi::OsStr> = Vec::new();
    let mut cur = path;
    loop {
        rest.push(cur.file_name()?);
        cur = cur.parent()?;
        if let Some(base) = canon(cur) {
            return Some(rest.iter().rev().fold(base, |acc, n| acc.join(n)));
        }
    }
}

/// 사용자 홈 폴더(실제 경로).
pub fn home_dir() -> Option<PathBuf> {
    let h = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).filter(|h| !h.is_empty())?;
    let h = PathBuf::from(h);
    Some(canon(&h).unwrap_or(h))
}

/// 플러그인 뿌리로 받을 수 있는 폴더인가(2026-11-15 보안 점검 M5): 드라이브 뿌리(`C:\`·`/`), 홈 폴더 자체, 홈의 윗 폴더
/// (`C:\Users`)는 받지 않는다 — 그런 곳의 문서 하나를 열었다고 플러그인이 홈 전체(`.ssh` …)를 읽게 되면 안 된다.
pub fn usable_root(root: &Path, home: Option<&Path>) -> bool {
    let r = canon(root).unwrap_or_else(|| root.to_path_buf());
    if r.parent().is_none() || norm(&r).len() <= 3 {
        return false;
    }
    !home.is_some_and(|h| under(h, &r))
}

/// 참조를 뽑을 문서 하나의 글 상한(넘으면 그 문서 폴더는 파일만 — 하위 폴더의 참조는 열지 않는다).
const MAX_SCOPE_TEXT: usize = 4 * 1024 * 1024;
/// 한 실행에서 참조를 뽑을 글 합계.
const MAX_SCOPE_TOTAL: usize = 16 * 1024 * 1024;
/// 문서 폴더 하나가 담을 참조 수.
const MAX_SCOPE_REFS: usize = 10_000;

/// 작업 폴더 밖에서 열린 문서의 폴더 하나와, 그 폴더의 문서들이 가리키는 그 폴더 아래 경로들(2026-11-15 보안 점검 M5 후속).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocScope {
    /// 문서 폴더(실제 경로).
    pub dir: PathBuf,
    /// 문서가 가리키는 경로들([`norm`] 꼴 — 문서 폴더의 실제 경로 + 어휘 정규화한 상대 경로).
    refs: HashSet<String>,
}

impl DocScope {
    /// 그 경로(실제 경로)가 이 범위에 드는가: 폴더 자체, 폴더 바로 아래 항목, 문서가 가리키는 경로.
    /// 가리키는 경로는 어휘 정규화한 꼴과 실제 경로가 같아야 한다 — 가는 길에 링크·정션이 있으면 실제 경로가 달라져 빠진다.
    fn admits(&self, full: &Path) -> bool {
        let (d, f) = (norm(&self.dir), norm(full));
        f == d || full.parent().is_some_and(|p| norm(p) == d) || self.refs.contains(&f)
    }
}

/// `%XX` 를 UTF-8 로 푼다(풀 수 없으면 `None`).
fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && let Some(v) = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// 문서 주소 → 문서 폴더 기준 상대 경로(로컬 상대 주소만 — 스킴·`#`·뿌리 있는 경로(`/`·`\`·드라이브·UNC)는 빈 목록).
/// `?`·`#` 뒤는 뗀다. 퍼센트 인코딩을 푼 꼴과 원래 꼴을 함께 돌려준다(이름에 `%` 가 든 파일).
fn local_rel(url: &str) -> Vec<String> {
    let u = url.trim();
    let u = u.strip_prefix('<').and_then(|x| x.strip_suffix('>')).unwrap_or(u);
    if u.is_empty() || u.starts_with(['#', '/', '\\']) {
        return Vec::new();
    }
    // 스킴(`https:`·`file:` …) 또는 드라이브(`C:`) — 둘 다 상대 경로가 아니다
    if let Some(c) = u.find(':')
        && u[..c].chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.'))
    {
        return Vec::new();
    }
    let u = &u[..u.find(['?', '#']).unwrap_or(u.len())];
    if u.is_empty() {
        return Vec::new();
    }
    let mut v = vec![u.to_string()];
    if let Some(d) = percent_decode(u).filter(|d| d != u) {
        v.push(d);
    }
    v
}

/// 문서 폴더(실제 경로) + 상대 경로를 어휘로 합친다(`.` 는 버리고 `..` 는 한 마디 올라간다). 결과가 문서 폴더 아래가 아니면 `None`.
fn join_under(dir: &Path, rel: &str) -> Option<PathBuf> {
    let mut p = dir.to_path_buf();
    for seg in rel.split(['/', '\\']) {
        match seg {
            "" | "." => {}
            ".." => {
                if !p.pop() {
                    return None;
                }
            }
            s => {
                // 마디 안의 콜론(드라이브·스트림), 끝 점·공백(Windows 가 떼어 다른 이름이 된다)은 받지 않는다
                if s.contains(':') || s.ends_with(['.', ' ']) {
                    return None;
                }
                p.push(s);
            }
        }
    }
    (under(&p, dir) && norm(&p) != norm(dir)).then_some(p)
}

/// 실행 전에 열려 있던 문서들 중 작업 폴더(`roots`, 실제 경로) 밖의 것 → 문서 폴더 범위들(같은 폴더는 하나로). 드라이브 뿌리·홈 폴더·
/// 홈의 윗 폴더는 범위로 받지 않는다([`usable_root`]). 참조는 각 문서 글을 [`crate::ast::ref_urls`](플러그인이 `lumimd.ast.get` 으로
/// 보는 것과 같은 마디)로 뽑는다 — 글이 [`MAX_SCOPE_TEXT`] 를 넘거나 합계가 [`MAX_SCOPE_TOTAL`] 을 넘으면 그 문서는 폴더의 파일만.
pub fn doc_scopes(docs: &[DocSnapshot], roots: &[PathBuf]) -> Vec<DocScope> {
    let home = home_dir();
    let mut out: Vec<DocScope> = Vec::new();
    let mut parsed = 0usize;
    for d in docs.iter().filter(|d| d.origin == DocOrigin::Tab) {
        let Some(path) = d.path.as_deref().filter(|p| !p.replace('/', "\\").starts_with("\\\\")) else { continue };
        let Some(parent) = Path::new(path).parent().filter(|p| p.is_absolute()) else { continue };
        let Some(dir) = canon(parent) else { continue };
        if !usable_root(&dir, home.as_deref()) || roots.iter().any(|r| under(&dir, r)) {
            continue;
        }
        let i = match out.iter().position(|s| norm(&s.dir) == norm(&dir)) {
            Some(i) => i,
            None => {
                out.push(DocScope { dir: dir.clone(), refs: HashSet::new() });
                out.len() - 1
            }
        };
        if d.text.len() > MAX_SCOPE_TEXT || parsed + d.text.len() > MAX_SCOPE_TOTAL {
            continue;
        }
        parsed += d.text.len();
        let scope = &mut out[i];
        for url in crate::ast::ref_urls(&d.text) {
            for rel in local_rel(&url) {
                if scope.refs.len() >= MAX_SCOPE_REFS {
                    break;
                }
                if let Some(p) = join_under(&dir, &rel) {
                    scope.refs.insert(norm(&p));
                }
            }
        }
    }
    out
}

/// [`Session::reach`] 가 찾은 자리.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    /// 작업 폴더 안(하위 전체).
    Workspace,
    /// 작업 폴더 밖 문서 폴더 범위(그 폴더의 파일 + 문서가 가리키는 경로).
    DocFolder,
}

impl Session {
    /// 실제로 쓸 뿌리들(실제 경로, [`usable_root`] 를 지난 것만).
    pub(crate) fn usable_roots(&self) -> Vec<PathBuf> {
        let home = home_dir();
        self.roots.iter().map(|r| canon(r).unwrap_or_else(|| r.clone())).filter(|r| usable_root(r, home.as_deref())).collect()
    }

    /// 실행 전 열린 문서들로 문서 폴더 범위를 만든다(이미 만들었으면 그대로 — `@calls` 로 불린 확장은 부른 쪽 것을 이어 쓴다).
    /// [`crate::start`] 가 스크립트를 돌리기 전에 부른다.
    pub fn scope_open_documents(&mut self) {
        if self.doc_scopes.is_none() {
            let roots = self.usable_roots();
            self.doc_scopes = Some(doc_scopes(&self.docs, &roots));
        }
    }

    /// 작업 폴더 밖 문서 폴더 범위들(아직 만들지 않았으면 없음).
    pub(crate) fn scopes(&self) -> &[DocScope] {
        self.doc_scopes.as_deref().unwrap_or(&[])
    }

    /// 그 경로가 닿을 수 있는 곳인가: 작업 폴더 안 또는 문서 폴더 범위 안, 막힌 곳 밖, 뿌리 아래의 숨김 폴더·파일(`.` 으로 시작) 아님.
    /// 실제 경로를 돌려준다. `document.open`·`document.save` 의 경로도 이것으로 본다(`ops.rs`).
    pub(crate) fn reachable(&self, path: &str) -> Result<PathBuf, String> {
        self.reach(path).map(|(p, _)| p)
    }

    /// [`Self::reachable`] + 어디로 닿았나(작업 폴더 / 문서 폴더 범위).
    pub(crate) fn reach(&self, path: &str) -> Result<(PathBuf, Reach), String> {
        let lower = path.replace('/', "\\");
        if lower.starts_with("\\\\") {
            return Err(format!("SC_E_INVALID: '{path}' is a network or device path"));
        }
        if crate::ops::has_stream_colon(path) {
            return Err(format!("SC_E_INVALID: '{path}' names an alternate data stream (':' outside the drive letter)"));
        }
        let full = real(Path::new(path)).ok_or_else(|| format!("SC_E_INVALID: '{path}' must be an absolute local path"))?;
        let roots = self.usable_roots();
        let (base, reach) = match roots.iter().filter(|r| under(&full, r)).max_by_key(|r| norm(r).len()) {
            Some(root) => (root.clone(), Reach::Workspace),
            // 문서 폴더가 겹치면(`C:\a` 와 `C:\a\b` 의 문서) 어느 쪽이든 받아 주는 범위
            None => match self.scopes().iter().filter(|s| under(&full, &s.dir)).find(|s| s.admits(&full)) {
                Some(s) => (s.dir.clone(), Reach::DocFolder),
                None if self.scopes().iter().any(|s| under(&full, &s.dir)) => {
                    return Err(format!(
                        "SC_E_DENIED: '{path}' is in a subfolder of an open document's folder that the document does not link to (outside the workspace folders, only the document's own folder and the paths it links to are reachable)"
                    ));
                }
                None => return Err(format!("SC_E_DENIED: '{path}' is outside the workspace folders and the folders of open documents")),
            },
        };
        if self.blocked.iter().any(|b| under(&full, b)) {
            return Err(format!("SC_E_DENIED: '{path}' is in a protected folder"));
        }
        // 뿌리 아래의 숨김 폴더·파일(`.git`·`.ssh`·`.env` …) — 목록(`workspace.files`)이 건너뛰는 곳을 경로로 바로 적어도 거절
        if rel_names(&full, &base).iter().any(|c| c.starts_with('.')) {
            return Err(format!("SC_E_DENIED: '{path}' is in a hidden folder"));
        }
        Ok((full, reach))
    }
}

fn doc_ext(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| DOC_EXTS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// `deep` 이 거짓이면(작업 폴더 밖 문서 폴더) 하위 폴더로 내려가지 않는다 — 그 폴더의 파일만.
#[allow(clippy::too_many_arguments)]
fn walk(root: &Path, dir: &Path, depth: usize, deep: bool, exts: &[String], out: &mut Vec<Value>, max: usize, truncated: &mut bool) {
    if depth > MAX_DEPTH || *truncated {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut items: Vec<_> = rd.flatten().collect();
    items.sort_by_key(|e| e.file_name());
    for e in items {
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if ft.is_dir() {
            if deep && !SKIP_DIRS.iter().any(|s| s.eq_ignore_ascii_case(&name)) && !name.starts_with('.') {
                walk(root, &p, depth + 1, deep, exts, out, max, truncated);
            }
            continue;
        }
        let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !exts.iter().any(|x| *x == ext) {
            continue;
        }
        if out.len() >= max {
            *truncated = true;
            return;
        }
        let rel = p.strip_prefix(root).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| name.clone());
        let size = e.metadata().map(|m| m.len()).unwrap_or(0);
        out.push(json!({ "path": p.display().to_string(), "rel": rel, "root": root.display().to_string(), "name": name, "size": size }));
    }
}

/// `workspace.files {folder?, exts?, max?}` → `{ roots, files: [{path, rel, root, name, size}], truncated }`.
/// `folder` 를 주면 그 폴더(뿌리 안) 하나, 아니면 뿌리 모두. `exts` 기본은 마크다운(`md`·`markdown`·`mdown`·`mkd`).
/// 작업 폴더는 하위 폴더까지, 작업 폴더 밖 문서 폴더는 그 폴더의 파일만(하위 폴더는 내려가지도, `folder` 로 받지도 않는다).
pub(crate) fn files(s: &Session, args: &Value) -> Result<Value, String> {
    let exts: Vec<String> = match args.get("exts").and_then(Value::as_array) {
        Some(a) => a.iter().filter_map(Value::as_str).map(|x| x.trim_start_matches('.').to_lowercase()).filter(|x| !x.is_empty()).collect(),
        None => ["md", "markdown", "mdown", "mkd"].iter().map(|x| x.to_string()).collect(),
    };
    let max = args.get("max").and_then(Value::as_u64).map_or(DEFAULT_FILES, |m| (m as usize).clamp(1, MAX_FILES));
    // (시작 폴더, 하위까지 내려가나)
    let starts: Vec<(PathBuf, bool)> = match args.get("folder").and_then(Value::as_str).filter(|f| !f.trim().is_empty()) {
        Some(f) => match s.reach(f)? {
            (p, Reach::Workspace) => vec![(p, true)],
            // 문서 폴더 범위: 문서 폴더 자체만 나열한다(문서가 가리키는 하위 폴더도 나열하지 않는다 — 가리킨 경로만 열린다)
            (p, Reach::DocFolder) if s.scopes().iter().any(|sc| norm(&sc.dir) == norm(&p)) => vec![(p, false)],
            (_, Reach::DocFolder) => {
                return Err(format!("SC_E_DENIED: '{f}' is a subfolder of an open document's folder outside the workspace — only that folder's own files can be listed"));
            }
        },
        None => {
            let mut v: Vec<PathBuf> = Vec::new();
            for r in s.usable_roots() {
                // 다른 뿌리 안에 든 뿌리는 한 번만
                if !v.iter().any(|x| under(&r, x)) {
                    v.retain(|x| !under(x, &r));
                    v.push(r);
                }
            }
            let mut v: Vec<(PathBuf, bool)> = v.into_iter().map(|r| (r, true)).collect();
            // 작업 폴더 밖 문서 폴더(만들 때 작업 폴더 안은 이미 뺐다)
            v.extend(s.scopes().iter().map(|sc| (sc.dir.clone(), false)));
            v
        }
    };
    let mut out = Vec::new();
    let mut truncated = false;
    for (root, deep) in &starts {
        if s.blocked.iter().any(|b| under(root, b)) {
            continue;
        }
        walk(root, root, 0, *deep, &exts, &mut out, max, &mut truncated);
    }
    out.retain(|f| !s.blocked.iter().any(|b| f["path"].as_str().is_some_and(|p| under(Path::new(p), b))));
    Ok(json!({ "roots": starts.iter().map(|(p, _)| p.display().to_string()).collect::<Vec<_>>(), "files": out, "truncated": truncated }))
}

/// `workspace.read {path}` → `{ path, text }`(UTF-8, BOM 뗌, 줄 끝 LF).
pub(crate) fn read(s: &mut Session, args: &Value) -> Result<Value, String> {
    let path = args.get("path").and_then(Value::as_str).ok_or("workspace.read: 'path' is required")?;
    let full = s.reachable(path)?;
    if !doc_ext(&full) {
        return Err(format!("SC_E_INVALID: '{path}' is not a document file ({})", DOC_EXTS.join(", ")));
    }
    let size = std::fs::metadata(&full).map_err(|e| format!("SC_E_NOT_FOUND: '{path}': {e}"))?.len();
    if size > MAX_READ_BYTES {
        return Err(format!("SC_E_LIMIT: '{path}' is larger than {} MB", MAX_READ_BYTES / 1024 / 1024));
    }
    if s.read_total + size > MAX_READ_TOTAL {
        return Err(format!("SC_E_LIMIT: a run can read at most {} MB of files", MAX_READ_TOTAL / 1024 / 1024));
    }
    let text = read_document_text(&full).map_err(|e| e.replace("{path}", path))?;
    s.read_total += size;
    s.read_digests.retain(|(p, _)| p != &full);
    s.read_digests.push((full, digest(&text)));
    Ok(json!({ "path": path, "text": text }))
}

/// `workspace.exists {paths}` → `{ exists: [bool | null] }`(닿을 수 없는 곳은 `null`).
pub(crate) fn exists(s: &Session, args: &Value) -> Result<Value, String> {
    let paths = args.get("paths").and_then(Value::as_array).ok_or("workspace.exists: 'paths' must be an array of strings")?;
    if paths.len() > MAX_EXISTS {
        return Err(format!("SC_E_LIMIT: at most {MAX_EXISTS} paths at a time"));
    }
    let out: Vec<Value> = paths
        .iter()
        .map(|p| match p.as_str().map(|p| s.reachable(p)) {
            Some(Ok(full)) => Value::Bool(full.exists()),
            _ => Value::Null,
        })
        .collect();
    Ok(json!({ "exists": out }))
}

/// `workspace.write {path, text}` → 쓰기 요청(끝난 뒤 앱이 쓴다). 이 실행에서 `workspace.read` 로 읽은 파일만.
pub(crate) fn write(s: &mut Session, args: &Value) -> Result<Value, String> {
    let path = args.get("path").and_then(Value::as_str).ok_or("workspace.write: 'path' is required")?;
    let text = args.get("text").and_then(Value::as_str).ok_or("workspace.write: 'text' is required")?.replace("\r\n", "\n");
    let full = s.reachable(path)?;
    // 쓰기는 마크다운·텍스트만(2026-11-15 보안 점검 M5 — 읽을 수 있는 확장자와 같지만 따로 못박아 둔다)
    if !WRITE_EXTS.iter().any(|x| full.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(x))) {
        return Err(format!("SC_E_INVALID: '{path}' — a plugin can write only {} files", WRITE_EXTS.join(", ")));
    }
    let base = s
        .read_digests
        .iter()
        .find(|(p, _)| p == &full)
        .map(|(_, d)| d.clone())
        .ok_or_else(|| format!("SC_E_INVALID: read '{path}' with workspace.read in this run before writing it"))?;
    s.charge(text.len())?;
    if let Some(w) = s.writes.iter_mut().find(|w| w.path == full) {
        w.text = text;
        return Ok(json!({ "queued": s.writes.len() }));
    }
    if s.writes.len() >= MAX_WRITES {
        return Err(format!("SC_E_LIMIT: a run can write at most {MAX_WRITES} files"));
    }
    s.writes.push(FileWrite { path: full, text, base });
    Ok(json!({ "queued": s.writes.len(), "note": "written after the script ends" }))
}

/// 쓰기 요청 하나를 디스크에 쓴다(열린 탭이 없는 파일 — 열린 파일은 앱이 편집기에 넣는다). 지금 파일 글이 읽을 때와 다르면 쓰지 않는다.
/// 원래의 BOM·CRLF 를 지킨다. 바뀐 것이 없으면 `Ok(false)`.
pub fn apply_write(w: &FileWrite) -> Result<bool, String> {
    let bytes = std::fs::read(&w.path).map_err(|e| e.to_string())?;
    let now = read_document_text(&w.path).map_err(|e| e.replace("{path}", &w.path.display().to_string()))?;
    if digest(&now) != w.base {
        return Err(format!("'{}' changed after the plugin read it — not written", w.path.display()));
    }
    if now == w.text {
        return Ok(false);
    }
    let bom = bytes.starts_with(b"\xEF\xBB\xBF");
    let crlf = bytes.windows(2).any(|p| p == b"\r\n");
    let body = if crlf { w.text.replace('\n', "\r\n") } else { w.text.clone() };
    let mut out = Vec::with_capacity(body.len() + 3);
    if bom {
        out.extend_from_slice(b"\xEF\xBB\xBF");
    }
    out.extend_from_slice(body.as_bytes());
    let tmp = w.path.with_extension(format!("{}.lumi-tmp", w.path.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default()));
    std::fs::write(&tmp, &out).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &w.path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Manifest;

    fn setup() -> (tempfile::TempDir, Session) {
        let root = tempfile::tempdir().unwrap();
        let p = root.path();
        std::fs::create_dir_all(p.join("docs/sub")).unwrap();
        std::fs::create_dir_all(p.join("node_modules/x")).unwrap();
        std::fs::create_dir_all(p.join("secret")).unwrap();
        std::fs::write(p.join("docs/a.md"), "\u{feff}# A\r\n본문\r\n").unwrap();
        std::fs::write(p.join("docs/sub/b.md"), "# B\n").unwrap();
        std::fs::write(p.join("docs/img.png"), [0u8; 4]).unwrap();
        std::fs::write(p.join("node_modules/x/c.md"), "x").unwrap();
        std::fs::write(p.join("secret/s.md"), "s").unwrap();
        let s = Session { roots: vec![p.to_path_buf()], blocked: vec![std::fs::canonicalize(p.join("secret")).unwrap()], ..Default::default() };
        (root, s)
    }

    fn m(perms: &str) -> Manifest {
        Manifest::parse(&format!(r#"{{ "id": "ws", "permissions": [{perms}] }}"#)).unwrap()
    }

    #[test]
    fn files_lists_documents_inside_roots_only() {
        let (root, mut s) = setup();
        let none = m("");
        assert!(s.invoke(&none, "workspace.files", &json!({})).unwrap_err().starts_with("SC_E_DENIED"));
        let r = s.invoke(&m(r#""workspace.read""#), "workspace.files", &json!({})).unwrap();
        let rels: Vec<&str> = r["files"].as_array().unwrap().iter().map(|f| f["rel"].as_str().unwrap()).collect();
        assert_eq!(rels, vec!["docs/a.md", "docs/sub/b.md"], "node_modules·막힌 폴더·그림은 빠진다");
        let r = s.invoke(&m(r#""workspace.read""#), "workspace.files", &json!({ "exts": ["png"], "folder": root.path().join("docs").display().to_string() })).unwrap();
        assert_eq!(r["files"][0]["name"], json!("img.png"));
        let r = s.invoke(&m(r#""workspace.read""#), "workspace.files", &json!({ "max": 1 })).unwrap();
        assert_eq!(r["truncated"], json!(true));
        // 뿌리 밖 폴더
        let other = tempfile::tempdir().unwrap();
        assert!(s.invoke(&m(r#""workspace.read""#), "workspace.files", &json!({ "folder": other.path().display().to_string() })).unwrap_err().starts_with("SC_E_DENIED"));
    }

    /// 없는 폴더 안의 없는 파일도 작업 폴더 안이면 「없음」(false), 밖이면 「닿을 수 없음」(null). `..` 는 그대로 거절.
    #[test]
    fn exists_tells_missing_inside_from_outside_even_when_parent_folders_are_missing() {
        let (root, mut s) = setup();
        let rw = m(r#""workspace.read""#);
        let p = root.path();
        let other = tempfile::tempdir().unwrap();
        let ex = s
            .invoke(
                &rw,
                "workspace.exists",
                &json!({ "paths": [
                    p.join("design/spec.md").display().to_string(),
                    p.join("a/b/c/d.md").display().to_string(),
                    p.join("docs/a.md").display().to_string(),
                    other.path().join("design/spec.md").display().to_string(),
                    format!("{}/design/../secret/s.md", p.display()),
                    p.join("secret/none/x.md").display().to_string(),
                ] }),
            )
            .unwrap();
        assert_eq!(ex["exists"], json!([false, false, true, null, null, null]));
    }

    #[test]
    fn read_exists_and_write_round_trip_keeps_bom_and_crlf() {
        let (root, mut s) = setup();
        let rw = m(r#""workspace.read", "workspace.write""#);
        let a = root.path().join("docs/a.md").display().to_string();
        // 읽기 전에는 쓸 수 없다
        assert!(s.invoke(&rw, "workspace.write", &json!({ "path": a, "text": "x" })).unwrap_err().contains("read"));
        let text = s.invoke(&rw, "workspace.read", &json!({ "path": a })).unwrap()["text"].as_str().unwrap().to_string();
        assert_eq!(text, "# A\n본문\n");
        assert!(s.invoke(&rw, "workspace.read", &json!({ "path": root.path().join("docs/img.png").display().to_string() })).unwrap_err().contains("not a document"));
        assert!(s.invoke(&rw, "workspace.read", &json!({ "path": root.path().join("secret/s.md").display().to_string() })).unwrap_err().starts_with("SC_E_DENIED"));
        assert!(s.invoke(&rw, "workspace.read", &json!({ "path": format!("{}/docs/../secret/s.md", root.path().display()) })).is_err(), "`..` 거절");
        let ex = s
            .invoke(&rw, "workspace.exists", &json!({ "paths": [a.clone(), root.path().join("docs/none.png").display().to_string(), "C:\\Windows\\notepad.exe"] }))
            .unwrap();
        assert_eq!(ex["exists"], json!([true, false, null]));
        // 쓰기 권한이 없으면 거절
        assert!(s.invoke(&m(r#""workspace.read""#), "workspace.write", &json!({ "path": a, "text": "x" })).unwrap_err().starts_with("SC_E_DENIED"));
        s.invoke(&rw, "workspace.write", &json!({ "path": a, "text": "# A\n고침\n" })).unwrap();
        assert_eq!(s.writes.len(), 1);
        assert!(apply_write(&s.writes[0]).unwrap());
        assert_eq!(std::fs::read(root.path().join("docs/a.md")).unwrap(), "\u{feff}# A\r\n고침\r\n".as_bytes(), "BOM·CRLF 를 지킨다");
        // 그 사이 바뀐 파일에는 쓰지 않는다
        assert!(apply_write(&s.writes[0]).unwrap_err().contains("changed"));
    }

    /// 안·밖 판정: Windows 는 대소문자·구분자(`/`·`\`)를 가리지 않고, 그 밖은 경로 성분으로 — `\` 는 이름의 글자이고 대소문자만
    /// 다른 형제 폴더는 밖이다. ADS(`a.md:x.md`)는 작업 폴더 안이어도 거절.
    #[test]
    fn inside_test_follows_the_platform_path_rules() {
        if cfg!(windows) {
            assert!(under(Path::new(r"C:\Work\Notes\a.md"), Path::new("c:/work/notes")));
            assert!(under(Path::new(r"\\?\C:\work\notes\a.md"), Path::new(r"C:\work\notes\")));
            assert!(!under(Path::new(r"C:\work\notes2\a.md"), Path::new(r"C:\work\notes")));
            assert_eq!(rel_names(Path::new(r"C:\Work\Notes\.git\x.md"), Path::new(r"c:\work\notes")), vec![".git", "x.md"]);
        } else {
            assert!(under(Path::new("/home/u/notes/a.md"), Path::new("/home/u/notes")));
            assert!(under(Path::new("/home/u/notes"), Path::new("/home/u/notes/")));
            assert!(!under(Path::new("/home/u/notes\\x.md"), Path::new("/home/u/notes")), "형제 파일 `notes\\x.md`");
            assert!(!under(Path::new("/home/u/Notes/x.md"), Path::new("/home/u/notes")), "대소문자만 다른 형제 폴더");
            assert!(!under(Path::new("/home/u/notes2/x.md"), Path::new("/home/u/notes")));
            assert_eq!(rel_names(Path::new("/home/u/notes/.git/x.md"), Path::new("/home/u/notes")), vec![".git", "x.md"]);
        }
        let (root, mut s) = setup();
        let rw = m(r#""workspace.read", "workspace.write""#);
        if cfg!(windows) {
            let ads = format!("{}:x.md", root.path().join("docs/a.md").display());
            assert!(s.invoke(&rw, "workspace.read", &json!({ "path": ads })).unwrap_err().contains("alternate data stream"));
            assert!(s.reachable(&ads).is_err());
        }
        // 정상 경로는 그대로 안이다
        let a = root.path().join("docs/a.md").display().to_string();
        assert!(s.reachable(&a).is_ok());
    }

    /// M5 후속(2026-11-15): 작업 폴더 밖에서 연 문서의 폴더는 그 폴더의 파일 + 문서가 가리키는 경로(폴더 아래)만. 하위 폴더는 나열하지
    /// 않고, 가리키지 않은 하위 파일은 닿을 수 없다(`null`). 범위는 실행 전 글로 정해져 나중에 링크를 써 넣어도 넓어지지 않는다.
    #[test]
    fn document_folder_outside_the_workspace_reaches_its_files_and_linked_paths_only() {
        let tmp = tempfile::tempdir().unwrap();
        let dl = canon(tmp.path()).unwrap().join("Downloads");
        for (rel, body) in [
            ("a.md", "x"),
            ("other.md", "o"),
            ("images/x.png", "p"),
            ("images/unref.png", "p"),
            ("images two/s.png", "p"),
            ("sub/linked.md", "l"),
            ("sub/secret.md", "s"),
            ("deep/d.md", "d"),
            (".hidden/h.png", "h"),
        ] {
            let p = dl.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, body).unwrap();
        }
        let text = "![x](images/x.png) ![m](./images/missing.png) [l](sub/linked.md#top) [up](../outside.md)\n\
                    ![s](images%20two/s.png) ![h](.hidden/h.png) [esc](sub/../sub/linked.md)\n\
                    <img src=\"pics/y.png\">\n\n[r]: refs/z.png\n\n```\n![code](deep/d.md)\n```\n";
        let a = dl.join("a.md");
        let mut s = Session { docs: vec![crate::DocSnapshot::tab(1, "a.md", Some(a.display().to_string()), text, 0..0)], active: Some(1), ..Default::default() };
        // 범위를 만들기 전에는 아무 데도 닿지 않는다
        assert!(s.reachable(&a.display().to_string()).is_err());
        s.scope_open_documents();
        assert_eq!(s.scopes().len(), 1);
        let rw = m(r#""workspace.read", "workspace.write", "document.read""#);
        let p = |rel: &str| dl.join(rel).display().to_string();

        // 나열: 문서 폴더의 파일만(하위 폴더 없음), 하위 폴더를 folder 로 주면 거절
        let r = s.invoke(&rw, "workspace.files", &json!({})).unwrap();
        let rels: Vec<&str> = r["files"].as_array().unwrap().iter().map(|f| f["rel"].as_str().unwrap()).collect();
        assert_eq!(rels, vec!["a.md", "other.md"]);
        assert_eq!(s.invoke(&rw, "workspace.files", &json!({ "folder": p(""), "exts": ["png"] })).unwrap()["files"], json!([]));
        assert!(s.invoke(&rw, "workspace.files", &json!({ "folder": p("images") })).unwrap_err().starts_with("SC_E_DENIED"));
        assert!(s.invoke(&rw, "workspace.files", &json!({ "folder": p("sub") })).unwrap_err().starts_with("SC_E_DENIED"));

        // 있나: 가리킨 경로는 있음/없음, 가리키지 않은 하위 경로·폴더 밖·숨김·코드 안 링크는 닿을 수 없음(null)
        let ex = s
            .invoke(
                &rw,
                "workspace.exists",
                &json!({ "paths": [
                    p("images/x.png"), p("images/missing.png"), p("sub/linked.md"), p("images two/s.png"), p("pics/y.png"), p("refs/z.png"),
                    p("other.md"), p("new.md"), p("images/unref.png"), p("sub/secret.md"), p("deep/d.md"), p(".hidden/h.png"),
                    tmp.path().join("outside.md").display().to_string(),
                ] }),
            )
            .unwrap();
        assert_eq!(ex["exists"], json!([true, false, true, true, false, false, true, false, null, null, null, null, null]));

        // 읽기·열기: 가리킨 하위 문서는 되고 가리키지 않은 것은 거절(이유를 적는다)
        assert_eq!(s.invoke(&rw, "workspace.read", &json!({ "path": p("sub/linked.md") })).unwrap()["text"], json!("l"));
        assert_eq!(s.invoke(&rw, "workspace.read", &json!({ "path": p("other.md") })).unwrap()["text"], json!("o"));
        let e = s.invoke(&rw, "workspace.read", &json!({ "path": p("sub/secret.md") })).unwrap_err();
        assert!(e.starts_with("SC_E_DENIED") && e.contains("does not link"), "{e}");
        assert!(crate::ops::document_open(&mut s, &json!({ "path": p("sub/secret.md") })).unwrap_err().starts_with("SC_E_DENIED"));
        assert!(crate::ops::document_open(&mut s, &json!({ "path": p("sub/linked.md") })).is_ok());
        // `..` 가 든 경로는 늘 거절
        assert!(s.reachable(&format!("{}/sub/../sub/linked.md", dl.display())).is_err());

        // 실행 중에 문서 글을 바꿔도(링크를 써 넣어도) 범위는 그대로
        s.docs[0].text.push_str("\n[leak](sub/secret.md)\n");
        s.scope_open_documents();
        assert!(s.reachable(&p("sub/secret.md")).is_err());

        // 작업 폴더로 열면 하위 전체(문서 폴더 범위는 만들지 않는다)
        let mut w = Session { roots: vec![dl.clone()], docs: s.docs.clone(), ..Default::default() };
        w.scope_open_documents();
        assert!(w.scopes().is_empty());
        assert!(w.reachable(&p("sub/secret.md")).is_ok() && w.reachable(&p("deep/d.md")).is_ok());
    }

    /// 문서가 가리키는 하위 경로라도 가는 길에 정션(링크)이 있으면 닿지 않는다 — 실제 경로가 문서 폴더 밖으로 나간다.
    #[cfg(windows)]
    #[test]
    fn linked_path_through_a_junction_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let base = canon(tmp.path()).unwrap();
        let (dl, far) = (base.join("dl"), base.join("far"));
        std::fs::create_dir_all(&dl).unwrap();
        std::fs::create_dir_all(&far).unwrap();
        std::fs::write(far.join("f.png"), "p").unwrap();
        std::fs::write(dl.join("a.md"), "x").unwrap();
        let ok = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J", &dl.join("lnk").display().to_string(), &far.display().to_string()])
            .output()
            .is_ok_and(|o| o.status.success());
        if !ok {
            eprintln!("정션을 만들 수 없어 건너뜀");
            return;
        }
        let a = dl.join("a.md");
        let mut s = Session { docs: vec![crate::DocSnapshot::tab(1, "a.md", Some(a.display().to_string()), "![f](lnk/f.png)\n", 0..0)], ..Default::default() };
        s.scope_open_documents();
        let ex = s.invoke(&m(r#""workspace.read""#), "workspace.exists", &json!({ "paths": [dl.join("lnk/f.png").display().to_string()] })).unwrap();
        assert_eq!(ex["exists"], json!([null]));
        let _ = std::fs::remove_dir(dl.join("lnk"));
    }

    /// 주소 → 상대 경로: 스킴·드라이브·뿌리 있는 경로·앵커만인 것은 빼고, `?`·`#` 를 떼고, 퍼센트 인코딩을 푼 꼴도 함께.
    #[test]
    fn link_targets_become_relative_paths_under_the_folder() {
        assert_eq!(local_rel("img/a%20b.png?x=1#y"), vec!["img/a%20b.png", "img/a b.png"]);
        assert_eq!(local_rel("<sub/x.md>"), vec!["sub/x.md"]);
        for u in ["https://x.example/a.png", "file:///C:/a.png", "C:\\a.png", "C:/a.png", "/abs.png", "\\\\srv\\s\\a.png", "#top", "", "mailto:a@b"] {
            assert!(local_rel(u).is_empty(), "{u}");
        }
        let dir = std::env::temp_dir();
        let dir = canon(&dir).unwrap();
        assert!(join_under(&dir, "a/../b/c.png").is_some_and(|p| norm(&p) == norm(&dir.join("b").join("c.png"))));
        assert!(join_under(&dir, "../x.png").is_none());
        assert!(join_under(&dir, "a/..").is_none(), "폴더 자체는 참조가 아니다");
        assert!(join_under(&dir, "evil.png./x").is_none() && join_under(&dir, "a:b/x").is_none());
    }

    /// M5(2026-11-15): 드라이브 뿌리·홈 폴더·홈의 윗 폴더는 뿌리가 아니다. 숨김 폴더는 경로를 바로 적어도 거절. 쓰기는 md·txt 만.
    /// 쓴 글 합계 한도(M12).
    #[test]
    fn dangerous_roots_hidden_paths_and_write_exts_are_refused() {
        let home = home_dir().expect("home");
        assert!(!usable_root(&home, Some(&home)), "홈 폴더 자체");
        if let Some(up) = home.parent() {
            assert!(!usable_root(up, Some(&home)), "홈의 윗 폴더");
        }
        let drive: PathBuf = home.ancestors().last().unwrap().to_path_buf();
        assert!(!usable_root(&drive, Some(&home)), "드라이브 뿌리 {drive:?}");
        assert!(usable_root(&home.join("Documents"), Some(&home)), "홈 아래 폴더는 된다");
        // 홈을 뿌리로 넘겨도 쓰지 않는다
        let rw = m(r#""workspace.read", "workspace.write""#);
        let mut s = Session { roots: vec![home.clone()], ..Default::default() };
        let p = home.join("lumi-never-exists-7f3a.md").display().to_string();
        assert!(s.invoke(&rw, "workspace.read", &json!({ "path": p })).unwrap_err().starts_with("SC_E_DENIED"));
        assert_eq!(s.invoke(&rw, "workspace.files", &json!({})).unwrap()["roots"], json!([]));

        let (root, mut s) = setup();
        std::fs::create_dir_all(root.path().join(".hidden")).unwrap();
        std::fs::write(root.path().join(".hidden/h.md"), "h").unwrap();
        std::fs::write(root.path().join("docs/.env.md"), "e").unwrap();
        for p in [root.path().join(".hidden/h.md"), root.path().join("docs/.env.md")] {
            assert!(s.invoke(&rw, "workspace.read", &json!({ "path": p.display().to_string() })).unwrap_err().contains("hidden"), "{p:?}");
        }
        // 쓰기는 md·txt 만(읽기 전이어도 확장자에서 먼저 거절)
        let j = root.path().join("docs/x.json").display().to_string();
        assert!(s.invoke(&rw, "workspace.write", &json!({ "path": j, "text": "{}" })).unwrap_err().contains("only"));
        // 쓴 글 합계 한도
        let a = root.path().join("docs/a.md").display().to_string();
        s.invoke(&rw, "workspace.read", &json!({ "path": a })).unwrap();
        s.written_total = crate::host::MAX_WRITE_TOTAL - 2;
        assert!(s.invoke(&rw, "workspace.write", &json!({ "path": a, "text": "abc" })).unwrap_err().starts_with("SC_E_LIMIT"));
        assert!(s.invoke(&rw, "workspace.write", &json!({ "path": a, "text": "ab" })).is_ok());
    }
}
