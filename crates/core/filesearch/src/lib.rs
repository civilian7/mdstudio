//! 파일 찾기 엔진: **이름 찾기**(폴더를 훑으며 이름 비교)와 **내용 찾기**(파일 안 글, 줄 단위). 툴킷 독립(docs/24 '파일 찾기').
//!
//! | 부분 | 내용 |
//! |---|---|
//! | 순회 | `ignore`(ripgrep 의 순회기): `.gitignore`·`.ignore` 존중(옵션), 숨김, 포함/제외 glob, 링크는 따라가지 않는다(고리·바깥 탈출 없음) |
//! | 이름 | 부분 일치(대소문자 무시 기본)·마스크 `*.sql;*.js`(`globset`)·정규식·낱말 단위([`query`]) |
//! | 내용 | `grep-searcher`·`grep-regex`(ripgrep 라이브러리): 줄 번호·일치 범위. 파일은 UTF-8·BOM UTF-16·CP949 로 읽고([`text`]) 이진 파일은 건너뛴다 |
//! | 한도 | 결과 파일 N·일치 M(기본 5,000 / 20,000), 파일당 크기(기본 16 MiB). **보면서 센다** — 목록을 먼저 다 만들지 않으므로 한도에 닿으면 바로 멈춘다 |
//! | 취소 | 시작 번호([`Generations`]): 새로 시작하거나 취소하면 번호가 올라가고, 돌던 작업은 다음 항목·다음 일치에서 멈춘다. 옛 번호 사건은 부르는 쪽이 버린다 |
//! | 색인 | 옵션으로 voidtools Everything 색인([`index`], `lumi-everything` IPC)을 쓴다 — 이름 찾기는 결과를, 내용 찾기는 **후보 파일 목록**을 받아 훑기와 같은 규칙으로 다시 거르고, 못 쓰거나 의심스러우면(제외 규칙 등) 훑는다 |
//! | 안전 | 읽기 전용. 막을 경로(`Request::blocked`, 앱은 [`blocked_paths`] — 시스템·자격 증명 폴더·파일, [`sensitive`]) 아래는 들어가지 않고 보이지도 않는다 |
//!
//! 사건은 묶음으로 보낸다(일치 64개 또는 50 ms마다, 진행은 100 ms마다) — UI 는 받은 묶음을 그대로 붙인다.

mod content;
pub mod index;
pub mod query;
pub mod replace;
/// 들어가지 않을 경로 목록(시스템·자격 증명) — 찾기와 스크립트 파일 권한(`lumi_script_db::Guard`) 공용.
pub mod sensitive;
/// 결과를 보일 때 쓰는 순수 규칙(미리 보기 글·칠할 범위·상대 폴더·최근 찾은 글) — SQLStudio·MDStudio 찾기 도구 창 공용.
pub mod shown;
mod text;
mod walk;


use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

pub use index::{Fallback, IndexUsed, NameIndex};
pub use query::QueryError;
pub use sensitive::{SensitivePaths, blocked_paths};
pub use text::TextEncoding;

/// 결과 파일 수 기본 한도(이름 찾기 = 결과 항목 수).
pub const DEFAULT_MAX_FILES: usize = 5_000;
/// 내용 찾기 일치 수 기본 한도.
pub const DEFAULT_MAX_MATCHES: usize = 20_000;
/// 내용 찾기에서 읽는 파일 크기 기본 한도(넘으면 건너뜀).
pub const DEFAULT_MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
/// 미리 보기 글 길이(글자). 긴 줄은 첫 일치 둘레만 남기고 앞뒤를 자른다.
pub const PREVIEW_CHARS: usize = 200;
/// 첫 일치 앞에 남기는 글자 수(긴 줄).
pub const PREVIEW_LEAD: usize = 40;
/// 한 줄에서 세는 일치 수 상한(병적인 줄 막기).
pub const MAX_RANGES_PER_LINE: usize = 1_000;

/// 찾는 방식.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// 파일·폴더 이름.
    #[default]
    Name,
    /// 파일 안 글(줄 단위).
    Content,
}

/// 찾기 옵션.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// 대소문자 구분(기본 끔).
    pub case_sensitive: bool,
    /// 찾을 글을 정규식으로(기본 끔 = 글자 그대로).
    pub regex: bool,
    /// 낱말 단위(앞뒤가 낱말 글자가 아님).
    pub whole_word: bool,
    /// 줄을 넘는 정규식(`regex`일 때만): 파일 글 전체에 맞추고(`\n`·`\s`가 줄 바꿈에 맞음, `^`·`$`는 줄마다, `.`은 줄 바꿈 제외),
    /// 일치는 시작 줄에 보인다(그 줄 안 부분만 칠함). 파일 크기 한도(`max_file_bytes`)는 그대로다.
    pub multiline: bool,
    /// 포함 glob(`;`·`,`로 나눔, 예 `*.sql;*.js`). 비면 모두.
    pub include: String,
    /// 제외 glob(`;`·`,`로 나눔, 예 `node_modules;*.min.js`).
    pub exclude: String,
    /// 숨김 파일·폴더(`.`로 시작·Windows 숨김 속성)도 본다.
    pub hidden: bool,
    /// `.gitignore`·`.ignore`·git 제외 목록을 존중한다(기본 켬). git 저장소가 아니어도 `.gitignore`를 읽는다.
    pub respect_gitignore: bool,
    /// 내용 찾기에서 이보다 큰 파일은 건너뛴다.
    pub max_file_bytes: u64,
    /// 들어가는 깊이 한도.
    pub max_depth: usize,
    /// 순회·비교 스레드 수(0 = 자동: min(코어, 8)). 1 이면 한 스레드(측정·비교용).
    pub threads: usize,
    /// 색인 원천(기본 훑기). [`NameIndex::Everything`]이면 쓸 수 있을 때 Everything 색인을 쓴다 — 이름 찾기는 결과, 내용 찾기는
    /// 후보 파일 목록(docs/44, [`index`]).
    pub name_index: NameIndex,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            case_sensitive: false,
            regex: false,
            whole_word: false,
            multiline: false,
            include: String::new(),
            exclude: String::new(),
            hidden: false,
            respect_gitignore: true,
            max_file_bytes: DEFAULT_MAX_FILE_BYTES,
            max_depth: 64,
            threads: 0,
            name_index: NameIndex::Walk,
        }
    }
}

/// 결과 한도.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// 결과 파일 수(이름 찾기는 결과 항목 수).
    pub max_files: usize,
    /// 일치 수(내용 찾기).
    pub max_matches: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self { max_files: DEFAULT_MAX_FILES, max_matches: DEFAULT_MAX_MATCHES }
    }
}

/// 찾기 요청.
#[derive(Clone, Debug, Default)]
pub struct Request {
    /// 찾을 폴더들(안에 든 폴더가 겹치면 바깥 것만 쓴다).
    pub roots: Vec<PathBuf>,
    /// 찾을 글. 이름 찾기에서 `*`·`?`가 있으면(정규식이 아니면) 마스크로 본다.
    pub query: String,
    pub mode: Mode,
    pub options: Options,
    pub limits: Limits,
    /// 들어가지 않을 경로(그 아래 모두). 실제 경로로 넘긴다. 루트가 이 아래면 거절한다.
    pub blocked: Vec<PathBuf>,
    /// Everything 손잡이(`None` = 기본 — 실제 Everything). 시험이 가짜 Everything 을 넣는다.
    pub everything: Option<lumi_everything::Client>,
}

/// 이름 찾기 결과 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameHit {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub dir: bool,
    /// 이름에서 일치한 범위(바이트). 마스크는 없음.
    pub name_range: Option<Range<usize>>,
}

/// 내용 찾기: 일치한 줄 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineHit {
    /// 줄 번호(1부터).
    pub line: u64,
    /// 첫 일치의 열(1부터, 글자 수).
    pub column: usize,
    /// 미리 보기 글(줄 끝·탭·제어 문자 정리, 긴 줄은 첫 일치 둘레만).
    pub preview: String,
    /// 미리 보기 안 일치 범위(바이트).
    pub ranges: Vec<Range<usize>>,
    /// 원래 줄(해석한 UTF-8 글) 안 일치 범위(바이트) — 편집기에서 고를 때 쓴다.
    pub line_ranges: Vec<Range<usize>>,
    /// 미리 보기 앞이 잘렸다.
    pub cut_start: bool,
    /// 미리 보기 뒤가 잘렸다.
    pub cut_end: bool,
    /// 여러 줄 모드에서 첫 일치가 이 줄을 넘어 끝나면 그 끝 자리(줄 번호, 그 줄 안 바이트). 열 때 시작부터 여기까지 고른다.
    /// `\r\n`까지 맞춘 일치는 다음 줄 0 바이트다.
    pub first_end: Option<(u64, usize)>,
}

/// 내용 찾기: 일치가 있는 파일 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileHit {
    pub path: PathBuf,
    pub encoding: TextEncoding,
    pub lines: Vec<LineHit>,
}

impl FileHit {
    /// 이 파일의 일치 수.
    pub fn match_count(&self) -> usize {
        self.lines.iter().map(|l| l.line_ranges.len()).sum()
    }
}

/// 진행 수.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// 본 항목(파일·폴더) 수.
    pub scanned: u64,
    /// 결과 파일 수(이름 찾기 = 결과 항목 수).
    pub files: usize,
    /// 일치 수(내용 찾기).
    pub matches: usize,
    /// 건너뛴 파일(이진·너무 큼·못 읽음).
    pub skipped: u64,
}

/// 끝난 까닭.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    /// 모두 훑었다.
    Finished,
    /// 취소(또는 새 찾기)로 멈췄다.
    Cancelled,
    /// 결과 한도에 닿았다.
    Limit,
    /// 시작하지 못했다(찾을 글·루트 문제).
    Failed(QueryError),
}

/// 끝 요약.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub progress: Progress,
    pub stop: Stop,
    pub elapsed: Duration,
    /// 무엇을 썼나(훑기·Everything 색인 — 이름 찾기 결과·내용 찾기 후보).
    pub index: IndexUsed,
}

/// 찾기 사건(묶음).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Names(Vec<NameHit>),
    Files(Vec<FileHit>),
    Progress(Progress),
    Done(Summary),
}

/// 시작 번호 계수기(UI 가 하나 가진다). 새 찾기마다 [`Self::next`], 취소는 [`Self::cancel`].
#[derive(Clone, Debug, Default)]
pub struct Generations {
    current: Arc<AtomicU64>,
}

impl Generations {
    pub fn new() -> Self {
        Self::default()
    }

    /// 새 찾기 표: 번호를 올린다(돌던 찾기는 멈춘다).
    pub fn next(&self) -> Ticket {
        let generation = self.current.fetch_add(1, Ordering::SeqCst) + 1;
        Ticket { generation, current: self.current.clone() }
    }

    /// 돌던 찾기를 멈춘다(번호만 올린다).
    pub fn cancel(&self) {
        self.current.fetch_add(1, Ordering::SeqCst);
    }

    pub fn current(&self) -> u64 {
        self.current.load(Ordering::SeqCst)
    }

    /// 이 번호의 사건을 아직 써도 되는가.
    pub fn is_current(&self, generation: u64) -> bool {
        self.current() == generation
    }
}

/// 찾기 하나의 표(번호). 번호가 바뀌면 취소된 것이다.
#[derive(Clone, Debug)]
pub struct Ticket {
    generation: u64,
    current: Arc<AtomicU64>,
}

impl Ticket {
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn is_cancelled(&self) -> bool {
        self.current.load(Ordering::SeqCst) != self.generation
    }
}

/// 결과 경로와 같은 꼴의 실제 경로(링크·대소문자 풀기, Windows `\\?\` 없음). 결과를 루트 기준으로 보일 때 쓴다.
pub fn real_path(path: &Path) -> Option<PathBuf> {
    dunce::canonicalize(path).ok()
}

/// 요청을 미리 검사한다(찾을 글·glob·루트). 시작 전에 오류를 바로 보이려고 쓴다.
pub fn check(req: &Request) -> Result<(), QueryError> {
    query::Prepared::new(req).map(|_| ())
}

/// 별도 스레드에서 찾고 사건을 채널로 보낸다. 요청이 틀리면 스레드를 띄우지 않고 오류를 돌려준다.
pub fn spawn(req: Request, ticket: Ticket) -> Result<std::sync::mpsc::Receiver<Event>, QueryError> {
    let prepared = query::Prepared::new(&req)?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("lumi-filesearch".into())
        .spawn(move || {
            let mut send = |ev: Event| {
                let _ = tx.send(ev);
            };
            run_prepared(&req, prepared, &ticket, &mut send);
        })
        .map_err(|e| QueryError::Io(e.to_string()))?;
    Ok(rx)
}

/// 지금 스레드에서 찾는다(끝나면 `Done`도 `on_event`로 보낸다).
pub fn run(req: &Request, ticket: &Ticket, on_event: &mut dyn FnMut(Event)) -> Summary {
    match query::Prepared::new(req) {
        Ok(p) => run_prepared(req, p, ticket, on_event),
        Err(e) => {
            let s = Summary { progress: Progress::default(), stop: Stop::Failed(e), elapsed: Duration::ZERO, index: IndexUsed::Walk };
            on_event(Event::Done(s.clone()));
            s
        }
    }
}

/// 사건 묶기: 일치는 [`BATCH`]개 또는 [`FLUSH`]마다, 진행은 [`PROGRESS`]마다.
struct Emitter<'a> {
    out: &'a mut dyn FnMut(Event),
    names: Vec<NameHit>,
    files: Vec<FileHit>,
    pending: usize,
    last_flush: Instant,
    last_progress: Instant,
}

const BATCH: usize = 64;
const FLUSH: Duration = Duration::from_millis(50);
const PROGRESS: Duration = Duration::from_millis(100);

impl<'a> Emitter<'a> {
    fn new(out: &'a mut dyn FnMut(Event)) -> Self {
        let now = Instant::now();
        Self { out, names: Vec::new(), files: Vec::new(), pending: 0, last_flush: now, last_progress: now }
    }

    fn name(&mut self, hit: NameHit) {
        self.names.push(hit);
        self.pending += 1;
    }

    fn file(&mut self, hit: FileHit) {
        self.pending += hit.lines.len().max(1);
        self.files.push(hit);
    }

    fn flush(&mut self) {
        if !self.names.is_empty() {
            (self.out)(Event::Names(std::mem::take(&mut self.names)));
        }
        if !self.files.is_empty() {
            (self.out)(Event::Files(std::mem::take(&mut self.files)));
        }
        self.pending = 0;
        self.last_flush = Instant::now();
    }

    fn tick(&mut self, progress: Progress) {
        if self.pending >= BATCH || (self.pending > 0 && self.last_flush.elapsed() >= FLUSH) {
            self.flush();
        }
        if self.last_progress.elapsed() >= PROGRESS {
            self.last_progress = Instant::now();
            (self.out)(Event::Progress(progress));
        }
    }
}

fn run_prepared(req: &Request, prepared: query::Prepared, ticket: &Ticket, on_event: &mut dyn FnMut(Event)) -> Summary {
    let started = Instant::now();
    let mut em = Emitter::new(on_event);
    let mut p = Progress::default();
    let (stop, index) = match (req.mode, req.options.name_index) {
        (Mode::Name, NameIndex::Everything) => index::scan_name(req, &prepared, ticket, &mut em, &mut p),
        (Mode::Content, NameIndex::Everything) => index::scan_content(req, &prepared, ticket, &mut em, &mut p),
        (_, NameIndex::Walk) => (scan(req, &prepared, ticket, &mut em, &mut p), IndexUsed::Walk),
    };
    em.flush();
    let summary = Summary { progress: p, stop, elapsed: started.elapsed(), index };
    (em.out)(Event::Progress(p));
    (em.out)(Event::Done(summary.clone()));
    summary
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string())
}

/// 순회 스레드가 찾은 것(조정 스레드 하나가 받아 세고 묶어 보낸다).
enum Found {
    Name(NameHit),
    File(FileHit),
    Skipped,
}

/// 순회 스레드들이 함께 보는 상태. `files`·`matches`는 **찾은** 수(조정 스레드가 받기 전도 센다)라 실제 결과 수 이상이다 —
/// 이것이 한도에 닿으면 스레드들이 새 항목을 보지 않고 멈춘다(보면서 세기). 정확한 수·한도 판정은 조정 스레드가 한다.
struct Shared {
    scanned: AtomicU64,
    files: AtomicUsize,
    matches: AtomicUsize,
    quit: AtomicBool,
}

impl Shared {
    fn should_stop(&self, req: &Request, ticket: &Ticket) -> bool {
        self.quit.load(Ordering::Relaxed)
            || ticket.is_cancelled()
            || self.files.load(Ordering::Relaxed) >= req.limits.max_files
            || (req.mode == Mode::Content && self.matches.load(Ordering::Relaxed) >= req.limits.max_matches)
    }
}

/// 항목 하나를 본다(순회 스레드). 결과가 있으면 `Some`.
fn visit(
    entry: Result<ignore::DirEntry, ignore::Error>,
    req: &Request,
    prepared: &query::Prepared,
    ticket: &Ticket,
    shared: &Shared,
    searcher: &mut grep_searcher::Searcher,
) -> Option<Found> {
    let entry = match entry {
        Ok(e) => e,
        Err(_) => return Some(Found::Skipped),
    };
    if entry.depth() == 0 {
        return None;
    }
    shared.scanned.fetch_add(1, Ordering::Relaxed);
    let dir = entry.file_type().is_some_and(|t| t.is_dir());
    match req.mode {
        Mode::Name => {
            if dir && !req.options.include.trim().is_empty() {
                return None;
            }
            let name = file_name(entry.path());
            let range = prepared.name.find(&name)?;
            let meta = entry.metadata().ok();
            shared.files.fetch_add(1, Ordering::Relaxed);
            Some(Found::Name(NameHit {
                path: entry.path().to_path_buf(),
                size: if dir { 0 } else { meta.as_ref().map_or(0, |m| m.len()) },
                modified: meta.as_ref().and_then(|m| m.modified().ok()),
                name,
                dir,
                name_range: range,
            }))
        }
        Mode::Content => {
            if !entry.file_type().is_some_and(|t| t.is_file()) {
                return None;
            }
            search_content(entry.path(), req, prepared, ticket, shared, searcher)
        }
    }
}

/// 파일 하나의 내용을 찾는다(훑기·Everything 후보 공용).
fn search_content(
    path: &Path,
    req: &Request,
    prepared: &query::Prepared,
    ticket: &Ticket,
    shared: &Shared,
    searcher: &mut grep_searcher::Searcher,
) -> Option<Found> {
    let matcher = prepared.content.as_ref()?;
    let budget = req.limits.max_matches.saturating_sub(shared.matches.load(Ordering::Relaxed));
    let multiline = req.options.regex && req.options.multiline;
    match content::search_file(path, matcher, searcher, ticket, budget, req.options.max_file_bytes, multiline) {
        content::Outcome::Hit(hit, count) => {
            shared.files.fetch_add(1, Ordering::Relaxed);
            shared.matches.fetch_add(count, Ordering::Relaxed);
            Some(Found::File(hit))
        }
        content::Outcome::NoMatch | content::Outcome::Cancelled => None,
        content::Outcome::Skipped => Some(Found::Skipped),
    }
}

/// 내용 결과를 남은 일치 수에 맞춰 자른다(앞 줄·앞 일치부터 남긴다).
fn truncate_hit(hit: &mut FileHit, keep: usize) {
    let mut left = keep;
    hit.lines.retain_mut(|l| {
        if left == 0 {
            return false;
        }
        if l.line_ranges.len() > left {
            l.line_ranges.truncate(left);
            l.ranges.truncate(left);
        }
        left -= l.line_ranges.len();
        true
    });
}

/// 루트들을 여러 스레드로 훑고(`ignore` 병렬 순회, 스레드마다 비교), 이 스레드가 받은 것을 세고 묶어 보낸다. 한도는 받은 차례로
/// 정확히 자른다(넘는 일치는 버림). 결과 차례는 스레드 사정에 따른다 — 부르는 쪽이 경로로 맞춘다.
fn scan(req: &Request, prepared: &query::Prepared, ticket: &Ticket, em: &mut Emitter, p: &mut Progress) -> Stop {
    scan_sources(req, prepared, &prepared.roots, &[], ticket, em, p)
}

/// [`scan`]의 일반형: 먼저 `files`(Everything 이 준 내용 찾기 후보, 이미 훑기 규칙으로 거른 것)를 여러 스레드로 비교하고,
/// 이어서 `roots`를 훑는다. 세기·한도·묶기는 같다. `p.scanned`는 이미 센 수에 더한다.
fn scan_sources(
    req: &Request,
    prepared: &query::Prepared,
    roots: &[query::Root],
    files: &[PathBuf],
    ticket: &Ticket,
    em: &mut Emitter,
    p: &mut Progress,
) -> Stop {
    let base_scanned = p.scanned;
    let shared = Shared { scanned: AtomicU64::new(0), files: AtomicUsize::new(0), matches: AtomicUsize::new(0), quit: AtomicBool::new(false) };
    let (tx, rx) = std::sync::mpsc::channel::<Found>();
    let mut stop = Stop::Finished;
    std::thread::scope(|s| {
        let shared = &shared;
        s.spawn(move || {
            if !files.is_empty() {
                let next = AtomicUsize::new(0);
                std::thread::scope(|w| {
                    for _ in 0..walk::threads(&req.options).min(files.len()) {
                        let (tx, next) = (tx.clone(), &next);
                        w.spawn(move || {
                            let mut searcher = content::searcher();
                            while !shared.should_stop(req, ticket) {
                                let Some(path) = files.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
                                if let Some(found) = search_content(path, req, prepared, ticket, shared, &mut searcher) {
                                    let _ = tx.send(found);
                                }
                            }
                        });
                    }
                });
            }
            for root in roots {
                if shared.should_stop(req, ticket) {
                    break;
                }
                walk::parallel(&root.path, &req.options, &prepared.blocked, root.overrides.clone()).run(|| {
                    let tx = tx.clone();
                    let mut searcher = content::searcher();
                    Box::new(move |entry| {
                        if shared.should_stop(req, ticket) {
                            return ignore::WalkState::Quit;
                        }
                        if let Some(found) = visit(entry, req, prepared, ticket, shared, &mut searcher) {
                            let _ = tx.send(found);
                        }
                        ignore::WalkState::Continue
                    })
                });
            }
            drop(tx);
        });
        loop {
            let got = rx.recv_timeout(FLUSH);
            if stop == Stop::Finished && ticket.is_cancelled() {
                stop = Stop::Cancelled;
                shared.quit.store(true, Ordering::Relaxed);
            }
            match got {
                Ok(found) if stop == Stop::Finished => match found {
                    Found::Skipped => p.skipped += 1,
                    Found::Name(hit) => {
                        em.name(hit);
                        p.files += 1;
                        if p.files >= req.limits.max_files {
                            stop = Stop::Limit;
                        }
                    }
                    Found::File(mut hit) => {
                        let left = req.limits.max_matches - p.matches;
                        let count = hit.match_count();
                        if count >= left {
                            truncate_hit(&mut hit, left);
                            stop = Stop::Limit;
                        }
                        p.matches += count.min(left);
                        p.files += 1;
                        em.file(hit);
                        if p.files >= req.limits.max_files {
                            stop = Stop::Limit;
                        }
                    }
                },
                // 멈춘 뒤 도착한 것은 버린다
                Ok(_) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
            if stop != Stop::Finished {
                shared.quit.store(true, Ordering::Relaxed);
            }
            p.scanned = base_scanned + shared.scanned.load(Ordering::Relaxed);
            em.tick(*p);
        }
    });
    p.scanned = base_scanned + shared.scanned.load(Ordering::Relaxed);
    stop
}
