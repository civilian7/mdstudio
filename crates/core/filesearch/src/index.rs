//! 파일 찾기를 **Everything 색인**으로(docs/44-everything-ipc.md, docs/24 '파일 찾기').
//!
//! 옵션 [`NameIndex::Everything`](설정 `[files] everything = auto`)이면:
//!
//! - **이름 찾기**: 루트마다 Everything 에 이름 낱말로 묻고, 받은 경로를 **훑기와 같은 규칙으로 다시 거른다**([`Rules`]).
//! - **내용 찾기**: 루트마다 Everything 에서 **후보 파일 목록**(루트 아래 파일 + 포함 glob 이 단순 마스크면 그 마스크)만 받고,
//!   같은 규칙으로 거른 뒤 늘 하던 대로 디스크에서 읽어 비교한다(인코딩·이진 판정·크기 한도 그대로). 폴더를 훑지 않는 만큼 빠르다.
//!
//! [`Rules`]는 `ignore` 순회기의 판정을 그대로 옮긴 것이다: 루트 안·깊이 한도·막은 경로(`Request::blocked`)·`.git` 폴더·링크(조상이
//! 링크·접합점이면 훑기는 들어가지 않는다)·포함/제외 glob(맞으면 다른 규칙보다 먼저 — 포함 glob 에 맞는 파일은 무시·숨김 규칙을 건너뛴다)·
//! `.ignore` → `.gitignore` → `.git/info/exclude` → git 전역 제외(조상 폴더마다 깊은 것 먼저, 루트 위 폴더 포함)·숨김(점 이름·숨김 특성)을
//! 조상 폴더마다, 그리고 항목에. 지금 디스크에 있는가(색인이 낡았을 수 있다)도 본다. 크기·수정 시각은 디스크에서 다시 읽는다.
//!
//! **결과가 훑기보다 적어지면 안 된다** — 그래서 의심스러우면 훑는다(실패가 아니라 물러서기, 까닭은 [`IndexUsed`]):
//! Everything 꺼짐·색인 올리는 중·질의로 옮길 수 없는 글(이름 찾기)·루트가 색인에 없음·질의 실패, 그리고 **Everything 색인 설정**
//! (`Everything.ini`, [`lumi_everything::Settings`])에 이 루트의 결과를 줄일 수 있는 규칙이 있을 때([`settings_risk`]:
//! 숨김·시스템 제외, 제외 파일·'이것만 포함', 루트와 겹치거나 와일드카드인 제외 폴더, 모르는 제외 열쇠).
//! 내용 찾기는 더 엄격하다: 설정 파일을 읽지 못하면 훑고, 루트가 **바뀜을 지켜보는 NTFS 볼륨**(USN 저널)이어야 한다
//! (폴더 색인은 정해진 때에만 다시 읽어 낡는다). 후보가 [`MAX_CANDIDATES`]를 넘어도 그 루트는 훑는다.
//!
//! 남는 한계(문서 docs/44 4절): Everything 은 바뀜을 보통 1초 안에 반영한다 — 방금 만든 파일은 아직 없을 수 있다.
//! 설정을 바꾼 직후 Everything 이 아직 파일에 쓰지 않았으면 바뀐 제외 규칙을 모른다. 그래서 상태 줄에 '색인: Everything'을 보인다.
//!
//! 한 루트의 Everything 결과는 다 받은 뒤에 내보내므로, 중간에 실패해도 그 루트를 훑어 다시 찾을 때 겹치지 않는다.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf, Prefix};

use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use lumi_everything::{Client, Error as EvError, Fields, Item, Query, Settings, Sort, Status, quote};

use crate::query::{Prepared, Root, is_mask, is_under, split_globs};
use crate::{Emitter, NameHit, Options, Progress, Request, Stop, Ticket};

/// 파일 찾기 색인 원천(설정 `[files] everything`). 이름 찾기와 내용 찾기(후보 좁히기)에 함께 쓴다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NameIndex {
    /// 늘 폴더를 훑는다.
    #[default]
    Walk,
    /// Everything 이 돌고 색인이 올라와 있으면 그것을 쓰고, 아니면 훑는다(auto).
    Everything,
}

/// Everything 을 쓰지 못하고 훑은 까닭.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fallback {
    /// 이 OS 에서는 쓸 수 없다(Windows 전용).
    Unsupported,
    /// Everything 이 돌고 있지 않다.
    NotRunning,
    /// 색인을 올리는 중이다.
    Loading,
    /// 찾을 글을 Everything 질의로 옮길 수 없다(정규식, `"`·`[`·`{` 등이 든 글, 빈 글).
    Query,
    /// 루트가 Everything 색인에 없다(내용 찾기: 바뀜을 지켜보는 NTFS 볼륨이 아니다).
    NotIndexed,
    /// 질의가 실패했다(시간 초과·거절·응답 오류).
    Failed,
    /// Everything 색인 설정 파일을 찾거나 읽지 못했다(내용 찾기 — 제외 규칙을 모른다).
    Settings,
    /// Everything 색인 설정에 이 루트의 결과를 줄일 수 있는 제외 규칙이 있다.
    Excluded,
    /// 후보 파일이 너무 많다(내용 찾기, [`MAX_CANDIDATES`]).
    Large,
}

/// 이번 찾기에서 무엇을 썼나.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IndexUsed {
    /// 훑기만(Everything 을 쓰라는 옵션이 없었다).
    #[default]
    Walk,
    /// 모든 루트를 Everything 으로.
    Everything,
    /// 일부 루트는 Everything, 나머지는 훑기(까닭은 처음 물러선 것).
    Mixed(Fallback),
    /// 옵션은 켜졌으나 모두 훑었다.
    Fallback(Fallback),
}

impl IndexUsed {
    /// Everything 색인을 조금이라도 썼는가.
    pub fn used_everything(&self) -> bool {
        matches!(self, Self::Everything | Self::Mixed(_))
    }
}

/// 한 번에 받는 결과 수.
const PAGE: u32 = 1_000;
/// 이름 찾기: 루트 하나에서 Everything 이 내준 후보를 이만큼 넘게 거르면 멈춘다(결과 한도처럼 '상한 도달').
/// 내용 찾기: 루트 하나의 후보가 이보다 많으면 그 루트는 훑는다.
pub const MAX_CANDIDATES: u64 = 200_000;

/// 이름 찾기 글 → Everything 질의 낱말(넉넉한 후보: 결과는 이름 비교기로 다시 거른다). 옮길 수 없으면 `None`.
pub fn everything_term(query: &str, opt: &Options) -> Option<String> {
    if opt.regex {
        return None;
    }
    let q = query.trim();
    if q.is_empty() {
        return None;
    }
    if is_mask(q, opt) {
        return masks_term(&split_globs(q));
    }
    quote(q)
}

/// 이름 마스크 목록 → `"*.sql"` / `<"*.sql"|"*.js">`. Everything 와일드카드는 `*`·`?`만이라 글자 묶음·고르기·경로가 든 것은 `None`.
fn masks_term(globs: &[String]) -> Option<String> {
    if globs.is_empty() || globs.iter().any(|g| g.contains(['"', '<', '>', '|', '[', ']', '{', '}', '/', '\\', '!'])) {
        return None;
    }
    let parts: Vec<String> = globs.iter().filter_map(|g| quote(g)).collect();
    Some(if parts.len() == 1 { parts.into_iter().next()? } else { format!("<{}>", parts.join("|")) })
}

/// 내용 찾기 후보 질의: 루트 아래 파일(`file:`) + 포함 glob 이 모두 단순 이름 마스크면 그 마스크(넉넉하게 — 결과는 glob 으로 다시 거른다).
pub fn content_term(opt: &Options) -> String {
    match masks_term(&split_globs(&opt.include)) {
        Some(m) => format!("file: {m}"),
        None => "file:".to_string(),
    }
}

/// 루트 폴더 글(Everything 질의에서 그 폴더 아래로 좁힌다 — 끝 `\`).
fn root_term(root: &Path) -> Option<String> {
    let mut s = root.display().to_string();
    if !s.ends_with(['\\', '/']) {
        s.push(std::path::MAIN_SEPARATOR);
    }
    quote(&s)
}

/// 경로의 드라이브 글자(`C:\…`). UNC·다른 OS 는 `None`.
fn drive_of(path: &Path) -> Option<char> {
    match path.components().next() {
        Some(Component::Prefix(p)) => match p.kind() {
            Prefix::Disk(b) | Prefix::VerbatimDisk(b) => Some((b as char).to_ascii_uppercase()),
            _ => None,
        },
        _ => None,
    }
}

/// Everything 색인 설정이 `root` 아래 결과를 줄일 수 있는가(그러면 Everything 을 쓰지 않는다). 넉넉하게 의심한다:
/// 숨김·시스템 제외(포함 glob·`.gitignore` 의 `!` 규칙이 숨김 파일을 살릴 수 있다), 제외 파일·'이것만 포함'(파일·폴더·볼륨),
/// 모르는 `exclude_*` 열쇠, 와일드카드·상대 경로 제외 폴더, 루트와 겹치는(루트 안이거나 루트를 품는) 제외 폴더.
pub fn settings_risk(s: &Settings, root: &Path) -> bool {
    if s.exclude_hidden || s.exclude_system {
        return true;
    }
    if !s.exclude_files.is_empty() || !s.include_only_files.is_empty() || !s.include_only_folders.is_empty() || !s.unknown_filters.is_empty() {
        return true;
    }
    if s.exclude_folders.iter().any(|f| {
        let p = Path::new(f.trim_end_matches(['\\', '/']));
        f.contains(['*', '?']) || !p.is_absolute() || is_under(p, root) || is_under(root, p)
    }) {
        return true;
    }
    drive_of(root).and_then(|d| s.ntfs_volume(d)).is_some_and(|v| !v.include_only.is_empty())
}

/// 내용 찾기: 루트가 바뀜을 지켜보는 NTFS 볼륨 전체 색인 안인가(설정 + Everything 에 물음).
fn live_volume(client: &Client, s: &Settings, root: &Path) -> bool {
    let Some(d) = drive_of(root) else { return false };
    s.ntfs_volume(d).is_some_and(|v| v.include && v.monitor && v.include_only.is_empty()) && client.is_drive_indexed(d) == Some(true)
}

/// 루트가 색인에 있는가: 드라이브 루트는 NTFS 색인 여부, 그 밖은 `parent:"부모" wfn:"이름"`으로 그 폴더 자체를 찾는다.
fn covered(client: &Client, root: &Path, ticket: &Ticket) -> Result<bool, EvError> {
    let (Some(parent), Some(name)) = (root.parent(), root.file_name()) else {
        let drive = root.to_string_lossy().chars().next().filter(|c| c.is_ascii_alphabetic());
        return Ok(drive.and_then(|d| client.is_drive_indexed(d)).unwrap_or(false));
    };
    let (Some(p), Some(n)) = (quote(&parent.display().to_string()), quote(&name.to_string_lossy())) else { return Ok(false) };
    let q = Query { text: format!("parent:{p} wfn:{n}"), max_results: Some(8), fields: Fields { size: false, modified: false, attributes: false }, ..Query::default() };
    let r = client.search(&q, &|| ticket.is_cancelled())?;
    Ok(r.items.iter().any(|i| i.is_folder && is_under(&i.path, root) && is_under(root, &i.path)))
}

/// 대소문자 무시(Windows)로 `root` 를 떼어 낸 나머지 이름 조각들. 루트 밖이면 `None`.
fn rel_components(path: &Path, root: &Path) -> Option<Vec<OsString>> {
    if !is_under(path, root) {
        return None;
    }
    let skip = root.components().count();
    Some(path.components().skip(skip).map(|c| c.as_os_str().to_os_string()).collect())
}

fn has_hidden_attr(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x2 != 0
    }
    #[cfg(not(windows))]
    {
        let _ = meta;
        false
    }
}

/// 폴더 하나의 무시 규칙 파일들.
struct DirRules {
    ignore: Option<Gitignore>,
    git: Option<Gitignore>,
    exclude: Option<Gitignore>,
}

fn load_rules(dir: &Path, file: &Path) -> Option<Gitignore> {
    if !file.is_file() {
        return None;
    }
    let mut b = GitignoreBuilder::new(dir);
    let _ = b.add(file);
    b.build().ok().filter(|g| !g.is_empty())
}

fn matched(gi: &Option<Gitignore>, path: &Path, is_dir: bool) -> Match<()> {
    gi.as_ref().map_or(Match::None, |g| g.matched(path, is_dir).map(|_| ()))
}

/// Everything 결과를 훑기(`ignore` 순회기) 규칙으로 거르는 것(루트 하나). 판정 차례는 `ignore` 0.4 `Ignore::matched`·`matched_ignore`와
/// 순회기의 `filter_entry`(막은 경로·`.git` 폴더)를 따른다.
pub(crate) struct Rules<'a> {
    root: &'a Root,
    opt: &'a Options,
    blocked: &'a [PathBuf],
    /// 폴더까지 훑기가 들어가는가(조상 포함).
    reach: HashMap<PathBuf, bool>,
    dirs: HashMap<PathBuf, DirRules>,
    global: Option<Option<Gitignore>>,
}

impl<'a> Rules<'a> {
    pub(crate) fn new(root: &'a Root, opt: &'a Options, blocked: &'a [PathBuf]) -> Self {
        Self { root, opt, blocked, reach: HashMap::new(), dirs: HashMap::new(), global: None }
    }

    fn dir_rules(&mut self, dir: &Path) -> &DirRules {
        self.dirs.entry(dir.to_path_buf()).or_insert_with(|| {
            let git_dir = dir.join(".git");
            DirRules {
                ignore: load_rules(dir, &dir.join(".ignore")),
                git: load_rules(dir, &dir.join(".gitignore")),
                exclude: if git_dir.is_dir() { load_rules(dir, &git_dir.join("info").join("exclude")) } else { None },
            }
        })
    }

    /// `.ignore` → `.gitignore` → `.git/info/exclude` → 전역 제외(각각 깊은 폴더부터 처음 맞는 것).
    fn ignore_match(&mut self, path: &Path, is_dir: bool) -> Match<()> {
        if !self.opt.respect_gitignore {
            return Match::None;
        }
        let (mut mi, mut mg, mut mx) = (Match::None, Match::None, Match::None);
        let mut dir = path.parent();
        while let Some(d) = dir {
            let r = self.dir_rules(d);
            if mi.is_none() {
                mi = matched(&r.ignore, path, is_dir);
            }
            if mg.is_none() {
                mg = matched(&r.git, path, is_dir);
            }
            if mx.is_none() {
                mx = matched(&r.exclude, path, is_dir);
            }
            dir = d.parent();
        }
        let global = self.global.get_or_insert_with(|| {
            let cwd = std::env::current_dir().ok()?;
            let (gi, _err) = GitignoreBuilder::new(cwd).build_global();
            (!gi.is_empty()).then_some(gi)
        });
        let mglobal = matched(global, path, is_dir);
        mi.or(mg).or(mx).or(mglobal)
    }

    /// 항목 하나를 훑기가 내보내는가(조상은 따로 [`Self::reaches`]).
    fn decide(&mut self, path: &Path, is_dir: bool, hidden_attr: bool) -> bool {
        let ov = self.root.overrides.matched(path, is_dir);
        if ov.is_ignore() {
            return false;
        }
        if ov.is_whitelist() {
            return true;
        }
        match self.ignore_match(path, is_dir) {
            Match::Ignore(_) => false,
            Match::Whitelist(_) => true,
            Match::None => {
                let dot = path.file_name().is_some_and(|n| n.as_encoded_bytes().starts_with(b"."));
                self.opt.hidden || !(dot || hidden_attr)
            }
        }
    }

    /// 훑기가 이 폴더(루트 아래)까지 들어가는가: 조상이 모두 들어갈 수 있고, 링크가 아닌 폴더이고, `.git`·막은 경로가 아니고, 규칙이 막지 않는다.
    fn reaches(&mut self, dir: &Path) -> bool {
        if dir == self.root.path.as_path() {
            return true;
        }
        if let Some(&ok) = self.reach.get(dir) {
            return ok;
        }
        let ok = match dir.parent() {
            Some(parent) if is_under(parent, &self.root.path) => {
                self.reaches(parent)
                    && dir.file_name().is_some_and(|n| n != ".git")
                    && !self.blocked.iter().any(|b| is_under(dir, b))
                    && match std::fs::symlink_metadata(dir) {
                        Ok(m) if m.is_dir() => self.decide(dir, true, has_hidden_attr(&m)),
                        _ => false,
                    }
            }
            _ => false,
        };
        self.reach.insert(dir.to_path_buf(), ok);
        ok
    }

    /// Everything 결과 하나 → 훑기가 내보낼 (경로, 디스크 메타). 아니면 `None`.
    pub(crate) fn check(&mut self, item: &Item) -> Option<(PathBuf, std::fs::Metadata)> {
        let comps = rel_components(&item.path, &self.root.path)?;
        if comps.is_empty() || comps.len() > self.opt.max_depth {
            return None;
        }
        let mut path = self.root.path.clone();
        for c in &comps {
            path.push(c);
        }
        if self.blocked.iter().any(|b| is_under(&path, b)) {
            return None;
        }
        if !self.reaches(path.parent()?) {
            return None;
        }
        let meta = std::fs::symlink_metadata(&path).ok()?;
        let is_dir = meta.is_dir();
        if is_dir && path.file_name().is_some_and(|n| n == ".git") {
            return None;
        }
        self.decide(&path, is_dir, has_hidden_attr(&meta)).then_some((path, meta))
    }
}

/// 루트 하나를 Everything 으로 받아 거른 것(다 받은 뒤 내보낸다).
struct RootScan<T> {
    hits: Vec<T>,
    candidates: u64,
    /// 이름: 결과 한도·후보 상한에 닿음. 내용: 후보가 너무 많음(이 루트는 훑기).
    limit: bool,
}

/// `"루트\" 낱말`을 쪽으로 받아 `keep`으로 거른다. `room`개를 모으거나(이름) 후보 상한에 닿으면 `limit`.
#[allow(clippy::too_many_arguments)]
fn query_root<T>(
    client: &Client,
    root: &Root,
    term: &str,
    req: &Request,
    prepared: &Prepared,
    ticket: &Ticket,
    room: usize,
    content: bool,
    keep: &mut dyn FnMut(&mut Rules, &Item) -> Option<T>,
) -> Result<RootScan<T>, EvError> {
    let Some(rt) = root_term(&root.path) else { return Err(EvError::BadReply("루트 경로에 따옴표".into())) };
    let text = format!("{rt} {term}");
    let mut rules = Rules::new(root, &req.options, &prepared.blocked);
    let mut out = RootScan { hits: Vec::new(), candidates: 0, limit: false };
    let mut offset = 0u32;
    loop {
        let q = Query {
            text: text.clone(),
            match_case: req.options.case_sensitive && !content,
            sort: Sort::NameAsc,
            offset,
            max_results: Some(PAGE),
            fields: Fields { size: false, modified: false, attributes: false },
            ..Query::default()
        };
        let r = client.search(&q, &|| ticket.is_cancelled())?;
        if content && u64::from(r.total) > MAX_CANDIDATES {
            out.limit = true;
            return Ok(out);
        }
        let got = r.items.len() as u32;
        for item in &r.items {
            out.candidates += 1;
            if let Some(hit) = keep(&mut rules, item) {
                out.hits.push(hit);
                if out.hits.len() >= room {
                    out.limit = true;
                    return Ok(out);
                }
            }
        }
        if ticket.is_cancelled() {
            return Err(EvError::Cancelled);
        }
        if got < PAGE || offset.saturating_add(got) >= r.total {
            return Ok(out);
        }
        if out.candidates >= MAX_CANDIDATES {
            out.limit = true;
            return Ok(out);
        }
        offset += got;
    }
}

/// Everything 상태가 준비가 아니면 그 까닭.
fn not_ready(client: &Client) -> Option<Fallback> {
    match client.status() {
        Status::Ready(_) => None,
        Status::Loading(_) => Some(Fallback::Loading),
        Status::NotRunning => Some(Fallback::NotRunning),
        Status::Unsupported => Some(Fallback::Unsupported),
    }
}

fn summarize(used: bool, walked: bool, first: Option<Fallback>) -> IndexUsed {
    let why = first.unwrap_or(Fallback::Failed);
    match (used, walked) {
        (true, false) => IndexUsed::Everything,
        (true, true) => IndexUsed::Mixed(why),
        (false, _) => IndexUsed::Fallback(why),
    }
}

/// 이름 찾기를 Everything(되는 루트) + 훑기(나머지)로. 돌려준 `Stop`은 [`crate::scan`]과 같은 뜻.
pub(crate) fn scan_name(req: &Request, prepared: &Prepared, ticket: &Ticket, em: &mut Emitter, p: &mut Progress) -> (Stop, IndexUsed) {
    let walk_all = |em: &mut Emitter, p: &mut Progress, why: Fallback| (crate::scan(req, prepared, ticket, em, p), IndexUsed::Fallback(why));
    let Some(term) = everything_term(&req.query, &req.options) else { return walk_all(em, p, Fallback::Query) };
    let client = req.everything.clone().unwrap_or_default();
    if let Some(why) = not_ready(&client) {
        return walk_all(em, p, why);
    }
    // 이름 찾기는 설정 파일을 못 읽어도 쓴다(옵션을 켠 사용자가 고른 근사, docs/44) — 읽었으면 제외 규칙이 겹치는 루트는 훑는다
    let settings = client.settings();
    let mut walk: Vec<Root> = Vec::new();
    let mut first_fallback: Option<Fallback> = None;
    let mut used = false;
    for root in &prepared.roots {
        if ticket.is_cancelled() {
            return (Stop::Cancelled, IndexUsed::Everything);
        }
        if settings.as_ref().is_some_and(|s| settings_risk(s, &root.path)) {
            first_fallback.get_or_insert(Fallback::Excluded);
            walk.push(root.clone());
            continue;
        }
        match covered(&client, &root.path, ticket) {
            Ok(true) => {}
            Ok(false) => {
                first_fallback.get_or_insert(Fallback::NotIndexed);
                walk.push(root.clone());
                continue;
            }
            Err(EvError::Cancelled) => return (Stop::Cancelled, IndexUsed::Everything),
            Err(e) => {
                log::warn!("Everything 루트 확인 실패({}): {e}", root.path.display());
                first_fallback.get_or_insert(Fallback::Failed);
                walk.push(root.clone());
                continue;
            }
        }
        let room = req.limits.max_files.saturating_sub(p.files);
        let include_set = !req.options.include.trim().is_empty();
        let mut keep = |rules: &mut Rules, item: &Item| {
            let (path, meta) = rules.check(item)?;
            let is_dir = meta.is_dir();
            if is_dir && include_set {
                return None;
            }
            let name = path.file_name()?.to_string_lossy().into_owned();
            let range = prepared.name.find(&name)?;
            Some(NameHit { size: if is_dir { 0 } else { meta.len() }, modified: meta.modified().ok(), path, name, dir: is_dir, name_range: range })
        };
        match query_root(&client, root, &term, req, prepared, ticket, room, false, &mut keep) {
            Ok(scan) => {
                used = true;
                p.scanned += scan.candidates;
                for hit in scan.hits {
                    em.name(hit);
                    p.files += 1;
                }
                em.tick(*p);
                if scan.limit || p.files >= req.limits.max_files {
                    return (Stop::Limit, summarize(true, !walk.is_empty(), first_fallback.or(Some(Fallback::NotIndexed))));
                }
            }
            Err(EvError::Cancelled) => return (Stop::Cancelled, IndexUsed::Everything),
            Err(e) => {
                log::warn!("Everything 찾기 실패({}): {e}", root.path.display());
                first_fallback.get_or_insert(Fallback::Failed);
                walk.push(root.clone());
            }
        }
    }
    let index = summarize(used, !walk.is_empty(), first_fallback);
    if walk.is_empty() {
        return (Stop::Finished, index);
    }
    (crate::scan_sources(req, prepared, &walk, &[], ticket, em, p), index)
}

/// 내용 찾기: 되는 루트는 Everything 에서 후보 파일을 받아 거르고, 나머지 루트는 훑는다. 비교는 모두 [`crate::scan_sources`]가 한다.
pub(crate) fn scan_content(req: &Request, prepared: &Prepared, ticket: &Ticket, em: &mut Emitter, p: &mut Progress) -> (Stop, IndexUsed) {
    let walk_all = |em: &mut Emitter, p: &mut Progress, why: Fallback| (crate::scan(req, prepared, ticket, em, p), IndexUsed::Fallback(why));
    let client = req.everything.clone().unwrap_or_default();
    if let Some(why) = not_ready(&client) {
        return walk_all(em, p, why);
    }
    // 내용 찾기는 제외 규칙을 모르면 쓰지 않는다(결과가 훑기보다 적어지면 안 된다)
    let Some(settings) = client.settings() else { return walk_all(em, p, Fallback::Settings) };
    let term = content_term(&req.options);
    let mut walk: Vec<Root> = Vec::new();
    let mut files: Vec<PathBuf> = Vec::new();
    let mut first_fallback: Option<Fallback> = None;
    let mut used = false;
    for root in &prepared.roots {
        if ticket.is_cancelled() {
            return (Stop::Cancelled, IndexUsed::Everything);
        }
        let skip = if settings_risk(&settings, &root.path) {
            Some(Fallback::Excluded)
        } else if !live_volume(&client, &settings, &root.path) {
            Some(Fallback::NotIndexed)
        } else {
            None
        };
        if let Some(why) = skip {
            first_fallback.get_or_insert(why);
            walk.push(root.clone());
            continue;
        }
        let mut keep = |rules: &mut Rules, item: &Item| rules.check(item).filter(|(_, m)| m.is_file()).map(|(path, _)| path);
        match query_root(&client, root, &term, req, prepared, ticket, usize::MAX, true, &mut keep) {
            Ok(scan) if scan.limit => {
                first_fallback.get_or_insert(Fallback::Large);
                walk.push(root.clone());
            }
            Ok(scan) => {
                used = true;
                p.scanned += scan.candidates;
                files.extend(scan.hits);
            }
            Err(EvError::Cancelled) => return (Stop::Cancelled, IndexUsed::Everything),
            Err(e) => {
                log::warn!("Everything 후보 찾기 실패({}): {e}", root.path.display());
                first_fallback.get_or_insert(Fallback::Failed);
                walk.push(root.clone());
            }
        }
    }
    let index = summarize(used, !walk.is_empty(), first_fallback);
    (crate::scan_sources(req, prepared, &walk, &files, ticket, em, p), index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terms_quote_plain_text_and_or_masks_and_refuse_the_rest() {
        let o = Options::default();
        assert_eq!(everything_term(" 주문 ", &o).as_deref(), Some("\"주문\""));
        assert_eq!(everything_term("*.sql", &o).as_deref(), Some("\"*.sql\""));
        assert_eq!(everything_term("*.sql;*.js", &o).as_deref(), Some("<\"*.sql\"|\"*.js\">"));
        assert_eq!(everything_term("a\"b", &o), None);
        assert_eq!(everything_term("*.{sql,js}", &o), None);
        assert_eq!(everything_term("[ab]*", &o), None);
        assert_eq!(everything_term("", &o), None);
        assert_eq!(everything_term("a.*", &Options { regex: true, ..o.clone() }), None);
        assert_eq!(root_term(Path::new("C:\\w")).as_deref(), Some(format!("\"C:\\w{}\"", std::path::MAIN_SEPARATOR).as_str()));
    }

    #[test]
    fn content_term_narrows_only_by_plain_name_masks() {
        let with = |inc: &str| content_term(&Options { include: inc.into(), ..Options::default() });
        assert_eq!(with(""), "file:");
        assert_eq!(with("*.sql"), "file: \"*.sql\"");
        assert_eq!(with("*.sql; *.js"), "file: <\"*.sql\"|\"*.js\">");
        // 경로·글자 묶음·고르기가 든 glob 은 옮기지 않는다(모든 파일을 받아 glob 으로 거른다)
        assert_eq!(with("src/*.sql"), "file:");
        assert_eq!(with("**\\*.sql"), "file:");
        assert_eq!(with("*.{sql,js}"), "file:");
        assert_eq!(with("*.[ch]"), "file:");
    }

    #[cfg(windows)]
    #[test]
    fn settings_risk_is_conservative() {
        let root = Path::new("C:\\work\\proj");
        let base = Settings {
            ntfs_volumes: vec![lumi_everything::NtfsVolume { path: "C:".into(), include: true, monitor: true, include_only: String::new() }],
            ..Settings::default()
        };
        assert!(!settings_risk(&base, root));
        let with = |f: &dyn Fn(&mut Settings)| {
            let mut s = base.clone();
            f(&mut s);
            settings_risk(&s, root)
        };
        assert!(with(&|s| s.exclude_hidden = true));
        assert!(with(&|s| s.exclude_system = true));
        assert!(with(&|s| s.exclude_files = vec!["*.tmp".into()]));
        assert!(with(&|s| s.include_only_files = vec!["*.sql".into()]));
        assert!(with(&|s| s.include_only_folders = vec!["C:\\x".into()]));
        assert!(with(&|s| s.unknown_filters = vec!["exclude_os".into()]));
        assert!(with(&|s| s.exclude_folders = vec!["C:\\WORK\\proj\\node_modules".into()]), "루트 안(대소문자 무시)");
        assert!(with(&|s| s.exclude_folders = vec!["C:\\work\\".into()]), "루트를 품음");
        assert!(with(&|s| s.exclude_folders = vec!["*\\node_modules".into()]), "와일드카드");
        assert!(with(&|s| s.exclude_folders = vec!["node_modules".into()]), "상대 경로");
        assert!(with(&|s| s.ntfs_volumes[0].include_only = "C:\\other".into()));
        assert!(!with(&|s| s.exclude_folders = vec!["C:\\Windows".into(), "D:\\work\\proj".into(), "C:\\work\\project2".into()]), "겹치지 않는 폴더");
        assert_eq!(drive_of(root), Some('C'));
        assert_eq!(drive_of(Path::new("\\\\srv\\share\\x")), None);
    }
}
