//! 문서 탭 영역: 탭 줄 + 선택한 문서. 열기·저장·닫기·종료 확인. 원본 `LumiMD.MainForm`(탭 관리 부분).

use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::{WindowExt as _, button::ButtonVariant, notification::Notification, v_flex};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::choice::{Choice, open_choice};
use lumi_shell::doc_tabs::{DocTab, DocTabBar};
use md_studio_document::{Document, Error};

use crate::prefs::Prefs;
use crate::tab::{MdTab, TabEvent};
use crate::{CloseDocument, NewDocument, OpenDocument, SaveDocument, SaveDocumentAs};

mod files;
// 편집 그룹(묶음 J)
pub(crate) mod groups;
// 메뉴 판정용 전역 사본(재진입 패닉 막기)
mod menu_state;
pub use menu_state::{DocsState, WINDOW_DOC_SLOTS, docs_state};
#[cfg(test)]
pub use files::restore_session;
pub(crate) use files::ordered_write;
pub use files::{CloseWhich, restore_session_then, save_session_now, start_ticker};

/// 지금 탭이 플러그인 코드 탭인가 — 메뉴 판정용 사본([`DocsState`])에서 읽는다(탭을 읽지 않는다: 갱신 중에 읽으면 패닉).
pub(crate) fn active_is_plugin(cx: &App) -> bool {
    cx.try_global::<DocsState>().is_some_and(|d| d.active_plugin)
}

pub struct DocArea {
    tabs: Vec<Entity<MdTab>>,
    selected: usize,
    show_preview: bool,
    _subs: Vec<Subscription>,
    /// 편집 그룹(묶음 J, `groups.rs`).
    groups: groups::Groups,
    /// 오래 걸리는 열기(원본 `BusyForm` 「문서를 여는 중…」): 읽기가 [`BUSY_AFTER`] 안에 안 끝난 문서와 그 뒤에 열 것들.
    opening: Option<PendingOpen>,
    /// 마지막으로 보던 **문서** 탭(플러그인 코드 탭이 아닌 것) — 코드 탭에서 「지금 문서에 실행」·「지금 문서 가져오기」가 가리키는 문서.
    last_doc: Option<WeakEntity<MdTab>>,
    /// 홈 탭(`crate::home`, 열려 있으면). 문서 목록(`tabs`)에는 들지 않고 첫 편집 그룹 탭 줄 맨 앞에 그린다.
    home: Option<Entity<crate::home::HomeView>>,
    /// 홈 탭이 그 그룹의 앞 탭이다(그 그룹의 문서를 고르면 꺼진다).
    home_front: bool,
    /// 플러그인 이벤트 `document.opened` 를 내지 않을 열기(세션 복원·스크립트·MCP 가 연 파일 — `scripts_host::suppressed` 동안 들어온
    /// 경로). 읽기가 늦어 열기가 뒤로 밀려도 그 경로로 가린다. 오래된 것은 앞에서 버린다(64개).
    quiet_opens: Vec<PathBuf>,
    /// 열기 줄이 다 비면(늦은 열기까지 끝나면) 차례로 부를 것들 — 세션 복원의 탭 상태 반영·복구 사본 되살리기([`Self::when_opened`]).
    after_open: VecDeque<AfterOpen>,
    /// 세션 복원이 아직 끝나지 않았다(세션 파일 읽기·늦은 열기 대기). 이 동안에는 세션 파일을 쓰지 않는다 — 반쯤 열린 탭 목록이
    /// 지난 세션을 덮으면 그때 끝난 실행은 나머지 탭을 잃는다.
    restoring: usize,
}

/// 열기 줄이 빈 뒤에 부를 것.
pub type AfterOpen = Box<dyn FnOnce(&mut DocArea, &mut Window, &mut Context<DocArea>)>;

/// 열 문서 하나(줄을 선 것). 읽기는 차례가 오기 전에 미리 시작해 둘 수 있다([`OPEN_AHEAD`]).
struct Queued {
    /// 사용자가 가리킨 경로(폴더 묶음 안 본문은 묶음 경로로 바꾼 것).
    asked: PathBuf,
    rx: Option<std::sync::mpsc::Receiver<ReadMsg>>,
}

/// 읽기가 늦어 뒤로 미룬 열기.
struct PendingOpen {
    /// 보일 파일 이름.
    name: String,
    /// 기다리는 문서(취소하면 「조용한 열기」 표시도 지운다).
    asked: PathBuf,
    /// 다 읽은 뒤 이어서 열 것들(차례 유지).
    rest: VecDeque<Queued>,
    task: Task<()>,
}

/// 「여는 중」 표식을 보이기 전 기다림. 원본 `BUSY_SHOW_TICKS`(3) × `BUSY_TICK_MS`(110) ≈ 0.33초 —
/// 짧은 문서는 그 전에 끝나 표식이 번쩍이지 않고, 그 안에 끝나면 열기가 예전처럼 곧바로(동기) 끝난다.
#[cfg_attr(test, allow(dead_code))]
const BUSY_AFTER: std::time::Duration = std::time::Duration::from_millis(330);

/// 다 읽은 문서(또는 오류)를 받는 간격.
const BUSY_POLL: std::time::Duration = std::time::Duration::from_millis(50);

/// 늦은 열기를 그만두는 기한(2026-11-15 검토 8): 읽기 스레드가 이만큼 답이 없으면 그 파일만 포기하고 알린 뒤 줄을 선 다음 문서로
/// 넘어간다. 끝나지 않는 열기(끊긴 네트워크 드라이브·멎은 장치)는 「여는 중」 띠의 × 를 누르기 전까지 뒤의 열기와 세션 쓰기·복구
/// 사본 되살리기를 붙잡았다. 큰 파일(읽기 스레드가 크다고 알려 온 것 — [`OPEN_ASYNC_BYTES`] 이상)은 느린 디스크에서 오래 걸릴 수
/// 있어 넉넉히 둔다.
const OPEN_GIVE_UP: std::time::Duration = std::time::Duration::from_secs(120);
const OPEN_GIVE_UP_BIG: std::time::Duration = std::time::Duration::from_secs(900);

/// 이 크기 이상인 파일은 [`BUSY_AFTER`] 만큼 기다리지 않고 바로 「여는 중」으로 연다(읽기·해독이 길어 UI 가 멎지 않게).
const OPEN_ASYNC_BYTES: u64 = 4 << 20;

/// 차례가 오기 전에 미리 읽어 둘 문서 수(여러 파일 열기·세션 복원): 읽기가 나란히 돌아, 느린 디스크에서도 UI 스레드가 기다리는
/// 시간이 「파일 수 × 문턱」이 아니라 한 번의 문턱에 가깝다. 수를 묶어 두는 까닭 — 파일 수백 개를 한 번에 열 때 스레드가 그만큼 뜨지 않게.
const OPEN_AHEAD: usize = 4;

/// 읽은 문서와 그 자리.
struct Opened {
    doc: Document,
    /// 본문 파일(묶음이면 묶음 안·작업 사본의 본문).
    path: PathBuf,
    bundle: Option<crate::tab_files::BundleOrigin>,
    /// 사용자 경로(묶음이면 묶음 경로)를 풀어 낸 실제 경로 — 「같은 파일 두 탭」 판정용(읽기 스레드가 푼다: UI 스레드는 디스크를 묻지 않는다).
    canon: Option<PathBuf>,
}

/// 열지 못한 까닭(문구는 UI 스레드에서 만든다).
enum OpenError {
    /// 묶음을 풀지 못했다.
    Bundle(String),
    /// 본문을 읽지 못했다.
    Doc(PathBuf, Error),
}

type ReadResult = Result<Opened, OpenError>;

/// 읽기 스레드가 보내는 것.
enum ReadMsg {
    /// 큰 파일이다 — 기다리지 말고 「여는 중」으로(크기는 읽기 스레드가 본다: UI 스레드는 디스크를 묻지 않는다).
    Big,
    Done(Box<ReadResult>),
}

#[cfg(test)]
thread_local! {
    /// 시험: 이 시험 스레드가 여는 문서의 읽기를 이만큼 늦춘다(밀리초, 0 = 그대로). 스레드마다라 병렬 시험끼리 섞이지 않는다.
    pub(crate) static READ_DELAY_FOR_TEST: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// 시험: 「여는 중」 문턱(밀리초). 기본은 10초 — 병렬 시험 부하로 읽기 스레드가 늦게 돌아도 다른 시험의 동기 열기가 흔들리지 않게.
    pub(crate) static BUSY_AFTER_FOR_TEST: std::cell::Cell<u64> = const { std::cell::Cell::new(10_000) };
}

#[cfg(test)]
thread_local! {
    /// 시험: 늦은 열기를 그만두는 기한(밀리초). `None` 이면 [`OPEN_GIVE_UP`]·[`OPEN_GIVE_UP_BIG`].
    pub(crate) static OPEN_GIVE_UP_FOR_TEST: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// 늦은 열기를 그만두는 기한: (보통 파일, 큰 파일).
fn open_give_up() -> (std::time::Duration, std::time::Duration) {
    #[cfg(test)]
    if let Some(ms) = OPEN_GIVE_UP_FOR_TEST.with(std::cell::Cell::get) {
        let d = std::time::Duration::from_millis(ms);
        return (d, d);
    }
    (OPEN_GIVE_UP, OPEN_GIVE_UP_BIG)
}

#[cfg(test)]
thread_local! {
    /// 시험: 이 시험 스레드가 여는 문서의 크기 상한(바이트). `None` 이면 `md_studio_document::MAX_OPEN_BYTES`.
    pub(crate) static MAX_OPEN_FOR_TEST: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// 열 수 있는 가장 큰 파일(읽기 스레드에 넘긴다).
fn max_open_bytes() -> u64 {
    #[cfg(test)]
    if let Some(n) = MAX_OPEN_FOR_TEST.with(std::cell::Cell::get) {
        return n;
    }
    md_studio_document::MAX_OPEN_BYTES
}

fn busy_after() -> std::time::Duration {
    #[cfg(test)]
    let d = std::time::Duration::from_millis(BUSY_AFTER_FOR_TEST.with(std::cell::Cell::get));
    #[cfg(not(test))]
    let d = BUSY_AFTER;
    d
}

/// 묶음 풀기(텍스트팩이면 압축 풀기까지)·크기 보기·파일 읽기·해독을 배경 스레드에서(네트워크 드라이브·큰 파일에서 UI 를 붙잡지 않게).
///
/// 텍스트팩을 풀 작업 폴더만 UI 스레드에서 만들어 넘긴다(앱 데이터 폴더의 빈 폴더 하나 — 시험에서는 데이터 폴더가 스레드마다다).
/// 받는 쪽이 사라졌으면(열기 취소) 결과는 버려지고, 풀어 둔 작업 폴더도 함께 지워진다.
fn spawn_read(asked: PathBuf, opts: md_studio_document::Options) -> std::sync::mpsc::Receiver<ReadMsg> {
    let (tx, rx) = std::sync::mpsc::channel();
    #[cfg(test)]
    let delay = READ_DELAY_FOR_TEST.with(std::cell::Cell::get);
    let work = (md_studio_files::bundle::kind_of(&asked) == md_studio_files::bundle::Kind::Pack).then(crate::tab_files::new_work_dir).flatten();
    let max = max_open_bytes();
    std::thread::spawn(move || {
        #[cfg(test)]
        if delay > 0 {
            std::thread::sleep(std::time::Duration::from_millis(delay));
        }
        let big = |p: &std::path::Path| std::fs::metadata(p).is_ok_and(|m| m.len() >= OPEN_ASYNC_BYTES);
        // 큰 텍스트팩은 풀기부터 길다
        if work.is_some() && big(&asked) {
            let _ = tx.send(ReadMsg::Big);
        }
        let read = match crate::tab_files::resolve_in(&asked, work) {
            Err(e) => Err(OpenError::Bundle(e.to_string())),
            Ok((path, bundle)) => {
                if big(&path) {
                    let _ = tx.send(ReadMsg::Big);
                }
                match Document::open_capped(&path, &opts, max) {
                    Ok(doc) => {
                        let canon = std::fs::canonicalize(bundle.as_ref().map_or(path.as_path(), |b| b.bundle.as_path())).ok();
                        Ok(Opened { doc, path, bundle, canon })
                    }
                    Err(e) => Err(OpenError::Doc(path, e)),
                }
            }
        };
        let _ = tx.send(ReadMsg::Done(Box::new(read)));
    });
    rx
}

/// 전역 손잡이(명령 처리기가 탭 영역을 찾는다).
pub struct AreaHandle(pub Entity<DocArea>);
impl Global for AreaHandle {}

/// 열린 문서가 있는가(영역을 읽지 않는다).
///
/// 메뉴의 `enabled_when` 은 탭 영역을 갱신하는 도중에도 불리므로 영역 엔터티를 읽으면 "already being updated" 패닉이 난다 —
/// 그래서 그릴 때 떠 두는 사본 하나([`DocsState`])만 읽는다. 예전에는 같은 사실을 전역 셋(`HasDocs`·`ActiveIsPlugin`·`DocsState`)에
/// 따로 적었다(2026-11-11 구조 정리로 합쳤다).
///
/// 홈 탭이 지금 탭이면 문서 명령이 일할 탭이 없으므로 `false`다.
pub fn has_docs(cx: &App) -> bool {
    cx.try_global::<DocsState>().is_some_and(|d| d.count > 0 && !d.home_active)
}

impl AreaHandle {
    pub fn get(cx: &App) -> Option<Entity<DocArea>> {
        cx.try_global::<AreaHandle>().map(|h| h.0.clone())
    }
}

fn prefs(cx: &App) -> Prefs {
    lumi_shell::app_prefs::<Prefs>(cx).cloned().unwrap_or_default()
}

fn notify_error(window: &mut Window, cx: &mut App, message: String) {
    window.push_notification(Notification::error(message), cx);
}

fn error_text(path: &std::path::Path, e: &Error) -> String {
    let path = path.display().to_string();
    match e {
        Error::Damaged => t!("doc.error.damaged", path = path),
        Error::NoPath => t!("doc.error.no_path"),
        // 열 수 있는 크기를 넘었다(`md_studio_document::MAX_OPEN_BYTES`)
        Error::Io(io) if io.kind() == std::io::ErrorKind::FileTooLarge => t!("files.open.too_large", path = path, max = (max_open_bytes() >> 20) as i64),
        Error::Io(io) => t!("doc.error.io", path = path, message = io.to_string()),
    }
}

fn open_error_text(asked: &std::path::Path, e: &OpenError) -> String {
    match e {
        OpenError::Bundle(message) => t!("bundle.error", path = asked.display().to_string(), message = message.clone()),
        OpenError::Doc(path, e) => error_text(path, e),
    }
}

impl DocArea {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let show_preview = prefs(cx).view.preview;
        Self {
            tabs: Vec::new(),
            selected: 0,
            show_preview,
            _subs: Vec::new(),
            groups: Default::default(),
            opening: None,
            last_doc: None,
            home: None,
            home_front: false,
            quiet_opens: Vec::new(),
            after_open: VecDeque::new(),
            restoring: 0,
        }
    }

    /// 홈 탭이 열려 있다.
    pub fn home_open(&self) -> bool {
        self.home.is_some()
    }

    /// 홈 탭이 지금 탭이다(입력을 받는 그룹의 앞 탭) — 이때 문서 명령의 「지금 탭」은 없다.
    pub fn home_active(&self) -> bool {
        self.home.is_some() && self.home_front && self.groups_active() == self.home_gid()
    }

    /// 홈 탭 본문(시험).
    #[cfg(test)]
    pub fn home_view(&self) -> Option<Entity<crate::home::HomeView>> {
        self.home.clone()
    }

    /// 홈 탭을 연다(하나만 — 이미 있으면 그것). `activate` 면 앞 탭으로 고르고 초점을 준다(아니면 뒤에 둔다).
    pub fn show_home(&mut self, activate: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.home.is_none() {
            self.home = Some(cx.new(crate::home::HomeView::new));
        }
        if activate {
            self.home_front = true;
            self.set_groups_active(self.home_gid());
            if let Some(h) = self.home.clone() {
                crate::home::focus_home(&h, window, cx);
            }
        }
        cx.notify();
    }

    /// 홈 탭을 닫는다. 홈이 지금 탭이었으면 그 그룹에서 보던 문서로(문서가 없으면 빈 안내판).
    pub fn close_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let was_active = self.home_active();
        if self.home.take().is_none() {
            return;
        }
        self.home_front = false;
        if was_active && let Some(ix) = self.home_group_front_doc().or_else(|| (!self.tabs.is_empty()).then(|| self.selected.min(self.tabs.len() - 1))) {
            self.select(ix, window, cx);
        }
        cx.notify();
    }

    /// 지금 탭(없으면 `None`).
    /// 플러그인이 일할 문서: 지금 탭이 문서면 그것, 플러그인 코드 탭이면 마지막으로 보던 문서(없으면 문서 탭 가운데 첫째).
    pub fn document_tab(&self, cx: &App) -> Option<Entity<MdTab>> {
        let active = self.active_tab();
        if active.as_ref().is_some_and(|t| !t.read(cx).is_plugin()) {
            return active;
        }
        self.last_doc
            .as_ref()
            .and_then(|w| w.upgrade())
            .filter(|t| self.tabs.contains(t))
            .or_else(|| self.tabs.iter().find(|t| !t.read(cx).is_plugin()).cloned())
    }

    pub fn active_tab(&self) -> Option<Entity<MdTab>> {
        self.active()
    }

    /// 열린 탭 모두(스크립트·MCP 문서 목록).
    pub fn tabs(&self) -> &[Entity<MdTab>] {
        &self.tabs
    }

    fn active(&self) -> Option<Entity<MdTab>> {
        if self.home_active() {
            return None;
        }
        self.tabs.get(self.selected).cloned()
    }

    fn push(&mut self, tab: Entity<MdTab>, window: &mut Window, cx: &mut Context<Self>) {
        // 탭의 제목·수정 표식이 바뀌면 탭 줄을 다시 그린다
        let sub = cx.subscribe(&tab, |_, _, _: &TabEvent, cx| cx.notify());
        self._subs.push(sub);
        self.group_adopt(&tab);
        self.tabs.push(tab);
        self.select(self.tabs.len() - 1, window, cx);
    }

    pub fn select(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix < self.tabs.len() {
            // 홈 탭과 같은 그룹의 문서를 고르면 홈은 뒤로 간다
            if self.home.is_some() && self.in_home_group(ix) {
                self.home_front = false;
            }
            self.selected = ix;
            self.group_note_select(ix, cx);
            self.tabs[ix].update(cx, |t, cx| {
                if let Some(caret) = t.files.pending_caret.take() {
                    t.set_caret(caret, window, cx);
                }
                t.focus(window, cx)
            });
            self.after_select(window, cx);
            cx.notify();
        }
    }

    pub fn add_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let p = prefs(cx);
        let (preview, wrap, tab_w) = (self.show_preview, p.view.soft_wrap, p.document.tab_width);
        let tab = cx.new(|cx| MdTab::new_empty(preview, wrap, tab_w, window, cx));
        self.push(tab, window, cx);
    }

    /// 파일들을 연다(이미 열린 것은 그 탭으로). 읽지 못한 파일은 알림으로 알린다.
    ///
    /// 읽기는 배경 스레드에서 하고 [`BUSY_AFTER`] 만큼 기다린다. 그 안에 끝나면 예전처럼 곧바로 탭이 생기고(부르는 쪽이
    /// 바로 그 탭을 쓸 수 있다), 넘으면 탭 영역 위에 「문서를 여는 중…」을 띄우고 다 읽은 뒤 탭을 연다(원본 `BusyForm`).
    /// 뒤의 경로들은 차례를 지켜 그 다음에 연다. 미룬 열기가 있는 동안 들어온 열기도 그 뒤에 줄을 선다.
    ///
    /// 2026-11-15(docs/94): 묶음 풀기·크기 보기까지 읽기 스레드가 한다(M4·M5 — UI 스레드는 디스크를 묻지 않는다). 줄 앞쪽 몇 개는
    /// 미리 읽기 시작하고(속도 3, [`OPEN_AHEAD`]), 늦은 열기는 띠의 × 로 그만둘 수 있다(M7, [`Self::cancel_opening`]). 너무 큰 파일은
    /// 읽지 않고 알린다(M6, `md_studio_document::MAX_OPEN_BYTES`). 탭이 다 생긴 뒤에 할 일은 [`Self::when_opened`] 로 건다.
    pub fn open_paths(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        // 플러그인이 연 파일·복원은 「열었다」 이벤트를 내지 않는다(이벤트 고리)
        if crate::ext::scripts_host::suppressed(cx) {
            self.quiet_opens.extend(paths.iter().map(|p| md_studio_files::bundle::folder_bundle_of(p).unwrap_or_else(|| p.clone())));
            let n = self.quiet_opens.len();
            if n > 64 {
                self.quiet_opens.drain(..n - 64);
            }
        }
        // 플러그인 묶음(.lumiplugin)은 문서가 아니다 — 설치 확인으로(끌어 놓기·탐색기·열기 대화상자 어디서 와도)
        let (packages, paths): (Vec<PathBuf>, Vec<PathBuf>) = paths.into_iter().partition(|p| crate::ext::plugin_package::is_package(p));
        for pkg in packages {
            window.defer(cx, move |window, cx| crate::ext::plugin_package::install_from(pkg, window, cx));
        }
        if paths.is_empty() {
            return;
        }
        // 묶음 문서(TextBundle·TextPack)는 본문 파일로 푼다(묶음 C). 열기 창은 폴더를 못 골라 `x.textbundle/text.md` 를 고른다 — 묶음으로 본다
        let queue = paths.into_iter().map(|p| Queued { asked: md_studio_files::bundle::folder_bundle_of(&p).unwrap_or(p), rx: None });
        if let Some(p) = self.opening.as_mut() {
            p.rest.extend(queue);
            return;
        }
        self.pump_opens(queue.collect(), window, cx);
    }

    /// 그 경로(사용자에게 보이는 경로)를 연 탭. 경로 견주기는 대소문자를 가리지 않는다(Windows) — `C:\\Notes\\a.md` 와
    /// `c:\\notes\\A.md` 가 탭 둘로 열리던 것.
    fn tab_of_user_path(&self, asked: &std::path::Path, cx: &App) -> Option<usize> {
        self.tabs.iter().position(|t| t.read(cx).user_path().is_some_and(|p| crate::bundle_save::same_path(&p, asked)))
    }

    /// 줄 앞쪽 몇 개의 읽기를 미리 시작한다(이미 열린 문서는 읽지 않는다).
    fn read_ahead(&self, queue: &mut VecDeque<Queued>, cx: &App) {
        let opts = prefs(cx).document.options();
        for q in queue.iter_mut().take(OPEN_AHEAD) {
            if q.rx.is_none() && self.tab_of_user_path(&q.asked, cx).is_none() {
                q.rx = Some(spawn_read(q.asked.clone(), opts));
            }
        }
    }

    /// 줄을 선 문서를 차례로 연다. 읽기가 늦는 문서를 만나면 「여는 중」으로 넘기고 돌아온다(나머지는 그 뒤에 이어진다).
    /// 줄이 다 비면 기다리던 뒷일([`Self::when_opened`])을 부른다.
    fn pump_opens(&mut self, mut queue: VecDeque<Queued>, window: &mut Window, cx: &mut Context<Self>) {
        loop {
            self.read_ahead(&mut queue, cx);
            let Some(q) = queue.pop_front() else { break };
            if let Some(ix) = self.tab_of_user_path(&q.asked, cx) {
                self.select(ix, window, cx);
                continue;
            }
            let rx = match q.rx {
                Some(rx) => rx,
                None => spawn_read(q.asked.clone(), prefs(cx).document.options()),
            };
            // 큰 파일은 읽기 스레드가 먼저 알려 온다 — 기다리지 않고 바로 「여는 중」으로(읽기·해독 동안 UI 가 멎지 않게)
            let deadline = std::time::Instant::now() + busy_after();
            let read = loop {
                match rx.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now())) {
                    Ok(ReadMsg::Done(r)) => break Ok(*r),
                    Ok(ReadMsg::Big) => break Err(true),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break Err(false),
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break Ok(Err(read_thread_gone(&q.asked))),
                }
            };
            match read {
                Ok(read) => self.finish_open(read, &q.asked, window, cx),
                Err(big) => {
                    self.wait_for_read(rx, q.asked, queue, big, window, cx);
                    return;
                }
            }
        }
        self.opens_settled(window, cx);
    }

    /// 열기 줄이 빈 뒤에 `f` 를 부른다: 늦은 열기가 없으면 지금, 있으면 다 열린(또는 취소된) 뒤에. 세션 복원이 탭 상태(고정·캐럿·
    /// 그룹 배치)를 입히고 복구 사본을 되살리는 일은 탭이 다 생긴 뒤여야 한다(docs/94 M2 — 전에는 열기가 늦으면 복구 사본이
    /// 「제목 없음」 새 문서로 열리고 탭 상태가 빠졌다).
    pub fn when_opened(&mut self, f: AfterOpen, window: &mut Window, cx: &mut Context<Self>) {
        if self.opening.is_none() && self.after_open.is_empty() {
            f(self, window, cx);
        } else {
            self.after_open.push_back(f);
        }
    }

    fn opens_settled(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        while self.opening.is_none() {
            let Some(f) = self.after_open.pop_front() else { break };
            f(self, window, cx);
        }
    }

    /// 세션 복원이 아직 끝나지 않았다(이 동안은 세션 파일을 쓰지 않는다).
    pub(crate) fn restore_pending(&self) -> bool {
        self.restoring > 0
    }

    /// 읽은 문서로 탭을 만든다(오류면 알림).
    fn finish_open(&mut self, read: ReadResult, asked: &std::path::Path, window: &mut Window, cx: &mut Context<Self>) {
        crate::startup_trace::mark(&format!("file read done, building tab: {}", asked.display()));
        let quiet = match self.quiet_opens.iter().position(|q| crate::bundle_save::same_path(q, asked)) {
            Some(i) => {
                self.quiet_opens.remove(i);
                true
            }
            None => false,
        };
        match read {
            Ok(Opened { doc, path, bundle, canon }) => {
                // 같은 본문 파일을 다른 길로 이미 열었다 — 그 탭으로(읽은 것은 버린다). 표기만 다른 같은 파일(매핑 드라이브·짧은 이름·
                // 정션 — 텍스트팩은 본문이 탭마다 다른 작업 사본이라 묶음 경로로 본다)은 읽기 스레드가 풀어 둔 실제 경로로 견준다
                let existing = self.tabs.iter().position(|t| {
                    let t = t.read(cx);
                    t.path().is_some_and(|p| crate::bundle_save::same_path(p, &path))
                        || canon.as_ref().is_some_and(|c| t.files.canon.as_ref().is_some_and(|(of, real)| real == c && t.user_path().as_deref() == Some(of.as_path())))
                });
                if let Some(ix) = existing {
                    self.select(ix, window, cx);
                    return;
                }
                let p = prefs(cx);
                let (preview, wrap, tab_width) = (self.show_preview, p.view.soft_wrap, p.document.options().tab_width);
                let name = asked.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if let Some(from) = doc.converted_from() {
                    window.push_notification(Notification::info(t!("doc.converted", from = from)), cx);
                }
                // 손상 문서(읽지 못한 바이트)는 읽기 전용으로 연다 — 원본에는 저장할 수 없고 다른 이름으로만 저장된다(docs/94 H2)
                if doc.read_damaged() {
                    window.push_notification(Notification::warning(t!("files.damaged.opened", name = name.clone())), cx);
                } else if doc.mixed_eol() {
                    // 섞인 줄 끝은 저장하면 많은 쪽으로 통일된다(docs/94 L6)
                    let eol = if doc.used_crlf() { "CRLF" } else { "LF" };
                    window.push_notification(Notification::info(t!("files.open.mixed_eol", name = name, eol = eol)), cx);
                }
                let tab = cx.new(|cx| MdTab::from_document(doc, preview, wrap, tab_width, window, cx));
                tab.update(cx, |t, cx| {
                    t.files.bundle = bundle;
                    t.files.canon = canon.and_then(|c| t.user_path().map(|of| (of, c)));
                    t.sync_damage_lock(cx);
                });
                // 「문서를 미리보기로 열기」(원본 `startInPreview`): 연 파일은 미리보기만 보인다(보기 > 미리보기만으로 되돌린다)
                if p.view.start_in_preview {
                    crate::cmd_gaps::set_preview_only(tab.entity_id(), true, cx);
                }
                crate::startup_trace::mark("tab built (editor+preview)");
                self.push(tab.clone(), window, cx);
                crate::startup_trace::mark("tab pushed");
                // 저장할 때 적어 둔 캐럿 자리로(원본 `TryCaretPlace` → `RestoreCaret`)
                if let Some((line, column)) = md_studio_files::carets::find(&prefs(cx).files.caret_places, &asked.display().to_string()) {
                    tab.update(cx, |t, cx| {
                        let at = md_studio_files::carets::offset_of(&t.text_lf(cx), line, column);
                        t.set_caret(at, window, cx);
                    });
                }
                remember_recent(asked, cx);
                // 플러그인 이벤트 `document.opened`(처리가 끝난 뒤 — 플러그인 코드 탭이면 `doc_tabs` 에 없어 내지 않는다)
                if !quiet {
                    let id = tab.entity_id();
                    cx.defer(move |cx| crate::ext::scripts_host::document_opened(id, cx));
                }
            }
            Err(e) => notify_error(window, cx, open_error_text(asked, &e)),
        }
    }

    /// 늦은 읽기: 표식을 띄우고 다 읽기를 기다린다. 다 읽으면 표식을 내리고 탭을 연 뒤 남은 줄을 이어 연다. 기한([`open_give_up`])이
    /// 지나도록 답이 없으면 그 파일만 포기하고 알린 뒤 남은 줄로 넘어간다. `big`: 읽기 스레드가 큰 파일이라고 이미 알려 왔다.
    #[allow(clippy::too_many_arguments)]
    fn wait_for_read(&mut self, rx: std::sync::mpsc::Receiver<ReadMsg>, asked: PathBuf, rest: VecDeque<Queued>, big: bool, window: &mut Window, cx: &mut Context<Self>) {
        let name = asked.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| asked.display().to_string());
        let path = asked.clone();
        let shown = name.clone();
        let task = cx.spawn_in(window, async move |this, cx| {
            let started = std::time::Instant::now();
            let (small, large) = open_give_up();
            let mut big = big;
            let read = loop {
                cx.background_executor().timer(BUSY_POLL).await;
                match rx.try_recv() {
                    Ok(ReadMsg::Done(r)) => break Some(*r),
                    Ok(ReadMsg::Big) => big = true,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        if started.elapsed() >= if big { large } else { small } {
                            break None;
                        }
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => break Some(Err(read_thread_gone(&asked))),
                }
            };
            let _ = this.update_in(cx, move |a, window, cx| {
                let rest = match a.opening.take() {
                    Some(p) => {
                        // 도는 중인 자기 자신 — 버리지(취소) 말고 떼어 낸다
                        p.task.detach();
                        p.rest
                    }
                    None => VecDeque::new(),
                };
                match read {
                    Some(read) => a.finish_open(read, &asked, window, cx),
                    // 기한이 지났다: 이 파일만 포기한다(읽기 스레드의 결과는 받는 쪽이 사라져 버려진다 — 취소와 같다)
                    None => {
                        a.quiet_opens.retain(|q| !crate::bundle_save::same_path(q, &asked));
                        window.push_notification(Notification::warning(t!("files.open.timeout", name = shown)), cx);
                    }
                }
                cx.notify();
                a.pump_opens(rest, window, cx);
            });
        });
        self.opening = Some(PendingOpen { name, asked: path, rest, task });
        cx.notify();
    }

    /// 늦은 열기를 그만둔다(docs/94 M7): 「여는 중」 띠의 취소. 읽기 스레드는 끝까지 돌지만 결과는 버려지고(받는 쪽이 사라진다),
    /// 줄을 서 있던 다음 문서로 넘어간다. 전에는 끊긴 네트워크 드라이브의 파일 하나가 그 뒤의 모든 열기를 붙잡았다.
    pub fn cancel_opening(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.opening.take() else { return };
        let PendingOpen { asked, rest, task, .. } = p;
        drop(task);
        self.quiet_opens.retain(|q| !crate::bundle_save::same_path(q, &asked));
        cx.notify();
        self.pump_opens(rest, window, cx);
    }

    /// 늦은 열기가 진행 중인가(MCP `open_document` 가 탭을 기다린다).
    pub fn is_opening(&self) -> bool {
        self.opening.is_some()
    }

    /// 「여는 중」 표식이 떠 있으면 그 파일 이름(시험).
    #[cfg(test)]
    pub fn opening_name(&self) -> Option<&str> {
        self.opening.as_ref().map(|p| p.name.as_str())
    }

    /// 탭 영역 맨 위 한 줄 「문서를 여는 중… 이름」(원본 `BusyForm`: 글 한 줄과 도는 표식뿐, 로고·판번호 없음).
    /// 떠 있는 창 대신 안쪽 띠 — 둥근 모서리·틈 없이 아래 1px 선(UI 원칙).
    fn render_opening(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, spinner::Spinner};
        let p = self.opening.as_ref()?;
        // 취소(× — 줄을 선 다음 문서로 넘어간다)
        let cancel = lumi_shell::chrome::icon_chip("md-opening-cancel", gpui_kit::assets::IconName::X, lumi_theme::layout::IconSize::Small, cx)
            .debug_selector(|| "md-opening-cancel".into())
            .tooltip(t!("files.open.cancel"))
            .on_click(cx.listener(|a, _, window, cx| a.cancel_opening(window, cx)));
        let theme = cx.theme();
        Some(
            h_flex()
                .id("md-opening")
                .debug_selector(|| "md-opening".into())
                .flex_none()
                .w_full()
                .h(lumi_theme::layout::footer_h(cx))
                .px(lumi_theme::layout::pad_x(cx))
                .gap(lumi_theme::layout::gap_sm(cx))
                .items_center()
                .bg(theme.muted)
                .border_b_1()
                .border_color(theme.border)
                .text_color(theme.muted_foreground)
                .child(Spinner::new().xsmall())
                .child(div().flex_1().min_w_0().truncate().child(t!("doc.opening", name = p.name.clone())))
                .child(cancel)
                .into_any_element(),
        )
    }

    /// 지금 탭을 저장한다. 경로가 없거나 `as_new`면 저장 대화상자를 연다. 끝나면 `done(성공 여부)`.
    pub fn save_active(&mut self, as_new: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.active() else { return };
        self.save_tab(tab, as_new, None, |_, _, _| {}, window, cx);
    }

    /// 지금 탭을 묶음(`ext` = `textbundle`·`textpack`)으로 다른 이름 저장한다(파일 > TextBundle로 저장...).
    pub fn save_active_with_ext(&mut self, ext: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.active() else { return };
        self.save_tab(tab, true, Some(ext), |_, _, _| {}, window, cx);
    }

    /// [`Self::save_active`] + 끝나면 `done(성공 여부)` — 「URL 에서 열기」의 그림 내려받기가 저장 뒤에 이어 간다.
    pub fn save_active_then(&mut self, as_new: bool, done: impl Fn(bool, &mut Window, &mut App) + 'static, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.active() else { return };
        self.save_tab(tab, as_new, None, done, window, cx);
    }

    /// `ext`: 저장 창이 권할 묶음 확장자(이름만 적거나 `.md` 가 붙어 오면 이것으로 바꾼다).
    fn save_tab(
        &mut self,
        tab: Entity<MdTab>,
        as_new: bool,
        ext: Option<&'static str>,
        done: impl Fn(bool, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.save_tab_shared(tab, as_new, ext, Rc::new(done), false, window, cx);
    }

    /// [`Self::save_tab`] 의 몸. `done` 은 물음 상자의 단추들이 나눠 쥔다. `damage_ok`: 손상 문서의 다른 이름 저장을 이미 확인받았다.
    #[allow(clippy::too_many_arguments)]
    fn save_tab_shared(
        &mut self,
        tab: Entity<MdTab>,
        as_new: bool,
        ext: Option<&'static str>,
        done: SaveTabDone,
        damage_ok: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let opts = prefs(cx).document.options();
        let current = tab.read(cx).path().map(PathBuf::from);
        // 배경 저장이 도는 동안 고른 「다른 이름으로 저장」도 거절하지 않는다(2026-11-15 검토 7 — 전에는 자동 저장과 겹치면 「저장하는
        // 중」 알림으로 실패했다). 저장 창은 그대로 띄우고, 고른 뒤에도 도는 중이면 배경 길에 줄을 세운다(그 저장이 끝난 뒤 이어서)
        if let (false, Some(path)) = (as_new, current.clone()) {
            // 큰 문서(또는 이미 배경에서 쓰는 중인 문서)는 배경에서 쓴다(tab/save_bg.rs) — 도는 중이면 그 저장 뒤에 이어진다.
            // 바깥 변경 확인은 도는 중이 아닐 때만(도는 동안은 자기 쓰기가 디스크 표식을 바꾼다)
            let saving = tab.read(cx).is_saving();
            // 바깥에서 바뀐 파일은 덮기 전에 묻는다(다시 불러오기 / 그대로 두기 — 그대로 두면 다음 저장이 덮는다). 감시 틱(1.5초)이
            // 아직 못 본 변경이나 배경 탭에서 미뤄 둔 물음이 있을 때 Ctrl+S 가 조용히 덮어썼다(2026-11-11 검토). 텍스트팩은 `.textpack` 도 본다.
            // 저장 길에서는 바깥 변경 정책(`ask`·`reload`·`ignore`)과 무관하게 **늘 묻는다**(docs/94 M3): 정책은 감시가 본 변경을 어떻게
            // 할지이고, 여기는 사용자가 저장을 눌렀다 — `reload` 는 저장하려던 편집을 버렸고 `ignore` 는 알림 없이 저장도 하지 않았다.
            let outside = !saving && {
                let t = tab.read(cx);
                t.outside_exists() && (t.files.external_pending || t.outside_changed())
            };
            if outside {
                ask_save_conflict(&tab, done, window, cx);
                return;
            }
            if saving || tab.read(cx).wants_background_save(cx) {
                let weak = tab.downgrade();
                let finish: crate::tab::SaveDone = Box::new(move |result, window, cx| match result {
                    Ok(()) => {
                        if let Some(tab) = weak.upgrade() {
                            remember_caret(&tab, cx);
                        }
                        done(true, window, cx);
                    }
                    Err(e) => {
                        notify_error(window, cx, error_text(&path, &e));
                        done(false, window, cx);
                    }
                });
                tab.update(cx, |t, cx| t.save_in_background(&opts, false, finish, window, cx));
                return;
            }
            let result = tab.update(cx, |t, cx| t.save(&opts, cx));
            match result {
                Ok(()) => {
                    remember_caret(&tab, cx);
                    done(true, window, cx)
                }
                Err(e) => {
                    notify_error(window, cx, error_text(&path, &e));
                    done(false, window, cx);
                }
            }
            return;
        }
        // 손상 문서를 다른 이름으로: 읽지 못한 바이트가 대체 문자로 굳는다는 것을 저장 창 전에 한 번 알리고 확인받는다(docs/94 H2)
        if !damage_ok && tab.read(cx).document().read_damaged() {
            ask_damaged_save_as(&tab, ext, done, window, cx);
            return;
        }
        // 저장 대화상자(묶음 문서는 작업 사본이 아니라 묶음 옆에서 연다). 설명서 [해 보기]로 새 문서를 저장하면 연습 폴더에서(docs/100)
        let tutorial_dir = crate::ext::tutorials::take_save_dir(cx);
        let dir = tab
            .read(cx)
            .user_path()
            .as_deref()
            .and_then(|p| p.parent())
            .map(PathBuf::from)
            .or(tutorial_dir)
            .or_else(|| prefs(cx).files.last_dir.clone().map(PathBuf::from))
            .or_else(|| crate::media_prefs::docs_folder(cx))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let name = match ext {
            Some(ext) => crate::bundle_save::suggested_name(tab.read(cx), ext),
            None => {
                let name = tab.read(cx).title();
                if name.contains('.') { name } else { format!("{name}.md") }
            }
        };
        let rx = cx.prompt_for_new_path(&dir, Some(&name));
        let tab = tab.downgrade();
        cx.spawn_in(window, async move |_, cx| {
            let chosen = rx.await.ok().and_then(|r| r.ok()).flatten();
            let _ = cx.update(|window, cx| {
                let Some(path) = chosen else {
                    done(false, window, cx);
                    return;
                };
                let asked = path.clone();
                let path = match ext {
                    Some(ext) => crate::bundle_save::with_bundle_ext(path, ext),
                    None => path,
                };
                // 확장자를 붙여 이름이 달라졌는데 그 이름의 묶음이 이미 있다: 저장 창은 적어 준 이름으로만 덮어쓰기를 물었으므로
                // 이 묶음을 바꾼다고 확인받은 적이 없다 — 덮지 않고 알린다(전에는 묻지 않고 옛 묶음을 지우고 바꿨다, 2026-11-13 재검토)
                if path != asked && path.exists() {
                    notify_error(window, cx, t!("bundle-save-exists", path = path.display().to_string()));
                    done(false, window, cx);
                    return;
                }
                let Some(tab) = tab.upgrade() else { return };
                // 큰 문서(또는 그림이 큰 묶음)는 배경에서 짓고 쓴다(tab/save_bg.rs) — 경로·제목·표식은 끝난 뒤 한 번에 바뀌고, 실패하면 그대로.
                // 배경 저장이 도는 중이면(자동 저장·저장 창이 떠 있는 사이 시작된 저장) 그 길에 줄을 선다 — 끝난 뒤 이어서 쓴다
                if tab.read(cx).is_saving() || tab.read(cx).wants_background_save_as(cx) {
                    let weak = tab.downgrade();
                    let target = path.clone();
                    let finish: crate::tab::SaveDone = Box::new(move |result, window, cx| match result {
                        Ok(()) => {
                            remember_recent(&target, cx);
                            if let Some(tab) = weak.upgrade() {
                                remember_caret(&tab, cx);
                            }
                            done(true, window, cx);
                        }
                        Err(e) => {
                            notify_error(window, cx, error_text(&target, &e));
                            done(false, window, cx);
                        }
                    });
                    tab.update(cx, |t, cx| t.save_as_in_background(&path, &opts, finish, window, cx));
                    return;
                }
                let result = tab.update(cx, |t, cx| t.save_as(&path, &opts, cx));
                match result {
                    Ok(()) => {
                        remember_recent(&path, cx);
                        remember_caret(&tab, cx);
                        done(true, window, cx);
                    }
                    Err(e) => {
                        notify_error(window, cx, error_text(&path, &e));
                        done(false, window, cx);
                    }
                }
            });
        })
        .detach();
    }

    /// 탭을 닫는다. 수정된 문서면 저장 여부를 먼저 묻는다.
    pub fn close_tab(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(ix).cloned() else { return };
        if !tab.read(cx).is_dirty() {
            self.remove(&tab, window, cx);
            return;
        }
        let name = tab.read(cx).title();
        let (save_tab, discard_tab) = (tab.downgrade(), tab.downgrade());
        open_choice(
            "HelpFiles",
            || t!("doc.save_prompt.title"),
            move || t!("doc.save_prompt.one", name = name.clone()),
            None,
            vec![
                Choice::new(
                    || t!("doc.save_prompt.save"),
                    ButtonVariant::Primary,
                    move |window, cx| {
                        let Some(tab) = save_tab.upgrade() else { return };
                        if let Some(area) = AreaHandle::get(cx) {
                            let tab2 = tab.clone();
                            area.update(cx, |a, cx| {
                                let area = cx.entity().downgrade();
                                a.save_tab(
                                    tab,
                                    false,
                                    None,
                                    move |ok, window, cx| {
                                        // 경로가 있는 문서는 `save_tab` 안에서 바로 불린다(영역을 빌린 채) — 미뤄야 이중 빌림 패닉이 없다
                                        if ok && let Some(area) = area.upgrade() {
                                            let tab = tab2.clone();
                                            window.defer(cx, move |window, cx| area.update(cx, |a, cx| a.remove(&tab, window, cx)));
                                        }
                                    },
                                    window,
                                    cx,
                                );
                            });
                        }
                    },
                ),
                Choice::new(
                    || t!("doc.save_prompt.discard"),
                    ButtonVariant::Danger,
                    move |window, cx| {
                        let Some(tab) = discard_tab.upgrade() else { return };
                        if let Some(area) = AreaHandle::get(cx) {
                            area.update(cx, |a, cx| a.remove(&tab, window, cx));
                        }
                    },
                )
                // 「저장할까요?」를 이미 묻는 상자 — 한 번 누르면 바로 닫는다(카운트다운 없음, Enter 는 여전히 「저장」)
                .no_countdown(),
                Choice::cancel(),
            ],
            0,
            window,
            cx,
        );
    }

    fn remove(&mut self, tab: &Entity<MdTab>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.tabs.iter().position(|t| t == tab) else { return };
        // 플러그인 이벤트 `document.closed`: 파일이 있는 문서 탭만(플러그인 코드 탭·새 문서 제외, 스크립트·MCP 가 닫은 것 제외)
        let closed = {
            let t = tab.read(cx);
            (!t.is_plugin() && !crate::ext::scripts_host::suppressed(cx)).then(|| t.path().map(|p| (p.display().to_string(), t.title()))).flatten()
        };
        if let Some((path, title)) = closed {
            cx.defer(move |cx| crate::ext::scripts_host::document_closed(path, title, cx));
        }
        // 홈 탭이 앞이면 그대로 두고(문서를 고르지 않는다) 고른 차례만 맞춘다
        let home_on = self.home_active();
        let was = if home_on { self.tabs.get(self.selected).cloned() } else { self.active() };
        self.tabs.remove(ix);
        // 텍스트팩 작업 사본은 닫을 때 놓는다(남은 붙잡이가 없으면 배경에서 폴더를 지운다 — tab_files::WorkDir)
        if let Some(bundle) = tab.update(cx, |t, _| t.files.bundle.take()) {
            cx.background_spawn(async move { drop(bundle) }).detach();
        }
        let in_group = self.group_after_remove(tab, ix, was);
        if self.tabs.is_empty() {
            self.selected = 0;
            // 모든 탭을 닫았다: 홈 탭으로(이미 열려 있으면 그 탭을 앞으로)
            self.show_home(true, window, cx);
            cx.notify();
        } else if home_on {
            self.selected = in_group.unwrap_or(0).min(self.tabs.len() - 1);
            cx.notify();
        } else {
            let next = in_group.unwrap_or(if self.selected > ix || self.selected >= self.tabs.len() { self.selected.saturating_sub(1) } else { self.selected });
            self.select(next.min(self.tabs.len() - 1), window, cx);
        }
    }

    /// 지금 탭의 소스 편집기에 서식을 적용한다.
    pub fn apply_format(&mut self, format: md_studio_document::format::Format, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.active() {
            tab.update(cx, |t, cx| t.apply_format(format, window, cx));
        }
    }

    /// 지금 탭의 본문(목차가 읽는다).
    pub fn active_text(&self, cx: &App) -> Option<String> {
        self.active().map(|t| t.read(cx).text_lf(cx))
    }

    /// 지금 탭의 편집기를 그 줄(0부터)로 옮긴다.
    pub fn jump_to_line(&mut self, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.active() {
            tab.update(cx, |t, cx| t.go_to_line(line, window, cx));
        }
    }

    /// 찾기(바꾸기) 패널을 연다.
    pub fn open_search(&mut self, replace: bool, cx: &mut Context<Self>) {
        if let Some(tab) = self.active() {
            tab.update(cx, |t, cx| t.open_search(replace, cx));
        }
    }

    /// 다음/이전 찾기: 찾을 말이 없으면 패널을 연다, 못 찾으면 알린다.
    pub fn find_step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.active() else { return };
        let missed = tab.update(cx, |t, cx| t.find_step(forward, cx));
        if let Some(query) = missed {
            window.push_notification(Notification::info(crate::edit_cmds::not_found(&query)), cx);
        }
    }

    /// 나란히 미리보기를 켜거나 끈다(모든 탭).
    pub fn set_preview(&mut self, show: bool, cx: &mut Context<Self>) {
        if self.show_preview != show {
            self.toggle_preview(cx);
        }
    }

    pub fn toggle_preview(&mut self, cx: &mut Context<Self>) {
        self.show_preview = !self.show_preview;
        let show = self.show_preview;
        for t in &self.tabs {
            t.update(cx, |t, cx| t.set_show_preview(show, cx));
        }
        lumi_shell::update_app_prefs::<Prefs>(cx, move |p| p.view.preview = show);
        // 실시간 미리보기는 편집기만 보기일 때만(나란히 미리보기를 켜고 끌 때 다시 판정, 미룬다)
        cx.defer(|cx| crate::live_preview::refresh_all_for_mode(cx));
        cx.notify();
    }

    fn dirty_names(&self, cx: &App) -> Vec<String> {
        self.tabs.iter().filter(|t| t.read(cx).is_dirty()).map(|t| t.read(cx).title()).collect()
    }
}

/// 저장이 끝나면(성공 여부) 부를 것 — 물음 상자의 단추들이 나눠 쥔다.
type SaveTabDone = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// 읽기 스레드가 결과 없이 끝났다(패닉).
fn read_thread_gone(asked: &std::path::Path) -> OpenError {
    OpenError::Doc(asked.to_path_buf(), Error::Io(std::io::Error::other("read thread")))
}

/// 저장하려는 파일이 바깥에서 바뀌었다: 덮어쓰기 / 다시 불러오기 / 취소(docs/94 M3). 바깥 변경 정책과 무관하게 묻는다.
/// 「덮어쓰기」는 표식을 옮기고 저장을 이어 간다(끝나면 `done`), 「다시 불러오기」는 편집을 버리고 디스크 글을 읽는다(`done(false)`),
/// 취소(Esc)는 아무것도 하지 않는다(`done` 을 부르지 않는다 — 닫기 확인에서 왔으면 탭은 열린 채다).
///
/// 물은 디스크 표식을 탭에 적어 둔다(`TabFiles::asked`): 취소한 뒤 감시가 같은 표식을 정책대로 처리하거나(`reload` = 편집을 버리고
/// 다시 읽기, `ignore` = 표식을 옮겨 다음 저장이 묻지 않고 덮기) 또 묻지(`ask`) 않게. 디스크가 또 바뀌면 감시가 다시 판정하고,
/// 다음 저장은 여기로 와서 다시 묻는다.
fn ask_save_conflict(tab: &Entity<MdTab>, done: SaveTabDone, window: &mut Window, cx: &mut App) {
    tab.update(cx, |t, _| {
        t.files.external_pending = false;
        t.files.asked = Some(t.outside_stamp());
    });
    let name = tab.read(cx).title();
    let (over_tab, reload_tab) = (tab.downgrade(), tab.downgrade());
    let (over_done, reload_done) = (done.clone(), done);
    open_choice(
        "HelpFiles",
        || t!("files.watch.changed_title"),
        move || t!("files.save_conflict.message", name = name.clone()),
        None,
        vec![
            Choice::new(
                || t!("files.save_conflict.overwrite"),
                ButtonVariant::Primary,
                move |window, cx| {
                    let (Some(tab), Some(area)) = (over_tab.upgrade(), AreaHandle::get(cx)) else { return };
                    // 표식을 지금 디스크 것으로 옮긴다 → 이어지는 저장이 묻지 않고 덮는다
                    tab.update(cx, |t, _| {
                        t.restamp_outside();
                        t.files.external_pending = false;
                    });
                    let done = over_done.clone();
                    area.update(cx, |a, cx| a.save_tab_shared(tab, false, None, done, false, window, cx));
                },
            ),
            Choice::new(
                || t!("files.save_conflict.reload"),
                ButtonVariant::Secondary,
                move |window, cx| {
                    let opts = prefs(cx).document.options();
                    if let Some(t) = reload_tab.upgrade()
                        && let Err(e) = t.update(cx, |t, cx| t.reload_from_disk(&opts, window, cx))
                    {
                        let path = t.read(cx).user_path().unwrap_or_default();
                        notify_error(window, cx, error_text(&path, &e));
                    }
                    reload_done(false, window, cx);
                },
            )
            .tooltip(|| t!("files.save_conflict.reload_tip")),
            Choice::cancel(),
        ],
        0,
        window,
        cx,
    );
}

/// 손상 문서의 「다른 이름으로 저장」 확인(docs/94 H2): 계속하면 저장 창으로 간다. 원본 경로를 고르면 그때 거절된다(`plan_save`).
fn ask_damaged_save_as(tab: &Entity<MdTab>, ext: Option<&'static str>, done: SaveTabDone, window: &mut Window, cx: &mut App) {
    let name = tab.read(cx).title();
    let weak = tab.downgrade();
    open_choice(
        "HelpFiles",
        || t!("files.damaged.save_as_title"),
        move || t!("files.damaged.save_as_confirm", name = name.clone()),
        None,
        vec![
            Choice::new(
                || t!("files.damaged.save_as_go"),
                ButtonVariant::Primary,
                move |window, cx| {
                    let (Some(tab), Some(area)) = (weak.upgrade(), AreaHandle::get(cx)) else { return };
                    let done = done.clone();
                    area.update(cx, |a, cx| a.save_tab_shared(tab, true, ext, done, true, window, cx));
                },
            ),
            Choice::cancel(),
        ],
        0,
        window,
        cx,
    );
}

/// 최근 파일에 올린다(맨 앞, 중복 제거, 20개까지).
/// 저장한 탭의 캐럿 자리를 적는다(원본 `DocumentSaved` → `RememberCaret`). 묶음 문서는 묶음 경로로.
fn remember_caret(tab: &Entity<MdTab>, cx: &mut App) {
    let t = tab.read(cx);
    let Some(path) = t.user_path().map(|p| p.display().to_string()) else { return };
    let (line, column) = md_studio_files::carets::line_column(&t.text_lf(cx), t.caret(cx));
    lumi_shell::update_app_prefs::<Prefs>(cx, move |p| md_studio_files::carets::remember(&mut p.files.caret_places, &path, line, column));
}

fn remember_recent(path: &std::path::Path, cx: &mut App) {
    let s = path.display().to_string();
    let dir = path.parent().map(|d| d.display().to_string());
    lumi_shell::update_app_prefs::<Prefs>(cx, move |p| {
        p.files.recent.retain(|r| !r.eq_ignore_ascii_case(&s));
        p.files.recent.insert(0, s.clone());
        p.files.recent.truncate(20);
        p.files.last_dir = dir.clone();
    });
    // 최근 파일 메뉴 이름을 다시(탭 영역을 고치는 중일 수 있어 미룬다 — 메뉴 흐림 판정이 탭 영역을 읽는다)
    cx.defer(lumi_shell::refresh_menus);
}

/// 종료 가드: 저장하지 않은 문서가 있으면 묻는다. 허락하면 `true`.
/// 끝내기를 허락했을 때 실제 종료 대신 부를 것(앱 전역 — 시험만 건다). 없으면 셸이 설정을 저장하고 `App::quit` 한다.
#[derive(Clone)]
pub(crate) struct QuitHook(pub std::rc::Rc<dyn Fn(&mut App)>);
impl Global for QuitHook {}

pub fn quit_guard(window: &mut Window, cx: &mut App) -> bool {
    let Some(area) = AreaHandle::get(cx) else { return true };
    let names = area.read(cx).dirty_names(cx);
    if names.is_empty() {
        // 세션 복원이 끝나지 않았으면(늦은 열기) 세션을 쓰지 않는다 — 지난 세션 파일이 그대로 남아 다음 시작이 다시 연다
        save_session_now(cx);
        // 북마크도 여기서 맞춰 쓴다(주기 쓰기는 2초 뒤 배경에서 — 토글하고 곧바로 끝내면 사라졌다)
        crate::bookmark_store::flush_now(cx);
        // 정상 종료: 복구 사본은 필요 없다(남은 문서는 모두 저장했거나 사용자가 버렸다)
        crate::recovery::clear(cx);
        return true;
    }
    // 저장하지 않은 문서가 있으면 첫 수정 탭으로 가서 그 탭의 닫기 확인을 띄운다(차례로 닫으며 종료하도록 사용자가 다시 종료)
    let first = area.read(cx).tabs.iter().position(|t| t.read(cx).is_dirty());
    if let Some(ix) = first {
        area.update(cx, |a, cx| {
            a.select(ix, window, cx);
            a.close_tab(ix, window, cx);
        });
    }
    false
}

pub fn register_handlers(cx: &mut App) {
    fn with_area(cx: &mut App, f: impl FnOnce(&mut DocArea, &mut Window, &mut Context<DocArea>) + 'static) {
        let Some(area) = AreaHandle::get(cx) else { return };
        crate::with_window(cx, move |window, cx| {
            area.update(cx, |a, cx| f(a, window, cx));
        });
    }
    cx.on_action(|_: &NewDocument, cx| with_area(cx, |a, w, cx| a.add_new(w, cx)));
    cx.on_action(|_: &SaveDocument, cx| with_area(cx, |a, w, cx| a.save_active(false, w, cx)));
    cx.on_action(|_: &SaveDocumentAs, cx| with_area(cx, |a, w, cx| a.save_active(true, w, cx)));
    // 홈 탭이 지금 탭이면 홈을 닫는다(Ctrl+W·Ctrl+F4)
    cx.on_action(|_: &CloseDocument, cx| {
        with_area(cx, |a, w, cx| if a.home_active() { a.close_home(w, cx) } else { a.close_tab(a.selected, w, cx) })
    });
    // 열기: 마크다운과 가져올 수 있는 문서(HWP·Word·PDF …)를 함께 고른다(2026-11-06 열기·가져오기 통합, hwp_import.rs)
    cx.on_action(|_: &OpenDocument, cx| crate::hwp_import::pick_and_open(cx));
}

impl DocArea {
    /// 바깥(OS 탐색기)에서 끌어다 놓은 파일·폴더를 연다: 마크다운·묶음은 탭으로, 폴더는 탐색기 뿌리로, 가져올 수 있는 문서(HWP·Word·PDF …)는
    /// 파일 > 열기와 같은 규칙으로 바꿔 연다.
    pub(crate) fn drop_external(&mut self, paths: &ExternalPaths, window: &mut Window, cx: &mut Context<Self>) {
        self.drop_paths(paths.paths(), window, cx);
    }

    /// 놓은 경로들을 연다(OS 탐색기 `ExternalPaths`·앱 탐색기 패널 `DraggedFiles` 공용).
    pub(crate) fn drop_paths(&mut self, dropped: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        let bundle = |p: &PathBuf| md_studio_files::bundle::kind_of(p) != md_studio_files::bundle::Kind::None;
        // 바로 여는 것: 마크다운·묶음, 그리고 텍스트·소스코드(`doc_kind.rs`)
        // 플러그인 묶음(.lumiplugin)도 여기로 — `open_paths` 가 설치 확인으로 보낸다
        let direct = |p: &PathBuf| {
            crate::explorer::is_markdown(p) || bundle(p) || (p.is_file() && (crate::doc_kind::openable(p).is_some() || crate::ext::plugin_package::is_package(p)))
        };
        let docs: Vec<PathBuf> = dropped.iter().filter(|p| direct(p)).cloned().collect();
        // 그냥 폴더는 탐색기에 연다
        for dir in dropped.iter().filter(|p| p.is_dir() && !bundle(p)) {
            crate::explorer::add_folder(dir.clone(), cx);
        }
        self.open_paths(docs, window, cx);
        // 그 밖의 파일(탭 영역을 놓은 뒤)
        let rest: Vec<PathBuf> = dropped.iter().filter(|p| p.is_file() && !direct(p)).cloned().collect();
        if !rest.is_empty() {
            window.defer(cx, move |window, cx| crate::hwp_import::open_files(rest, false, window, cx));
        }
    }
}

impl Render for DocArea {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        crate::startup_trace::mark_once(&FIRST, "DocArea first render");
        // 미리보기가 보이는지 가리는 이 창의 그리기 차례(preview.rs)
        crate::preview::mark_frame(window);
        // 메뉴 판정용 사본(문서 유무·지금 탭의 종류와 상태)을 한 번에 낸다 — 바뀌었으면 메뉴를 다시 만든다
        self.publish_docs_state(cx);
        // 마지막으로 보던 문서(플러그인 코드 탭 제외)를 기억한다
        if let Some(t) = self.active_tab().filter(|t| !t.read(cx).is_plugin()) {
            self.last_doc = Some(t.downgrade());
        }
        // 문서가 있으면 편집 그룹이 탭 줄·본문을 그린다(그룹 하나여도 — 탭을 본문 가장자리로 끌어 나누기)
        self.publish_groups(cx);
        let opening = self.render_opening(cx);
        // 홈 탭만 열려 있어도 편집 그룹이 그린다(첫 그룹 탭 줄 맨 앞 = 홈)
        if !self.tabs.is_empty() || self.home.is_some() {
            let groups = self.render_groups(cx);
            // 문서가 열려 있어도 영역 어디에 놓든 열린다(그림 파일은 편집기가 먼저 받아 글에 넣는다, 편집기 on_drop 이 전파를 멈춤)
            return v_flex()
                .size_full()
                .on_drop(cx.listener(|a: &mut Self, paths: &ExternalPaths, window, cx| a.drop_external(paths, window, cx)))
                .on_drop(cx.listener(|a: &mut Self, d: &lumi_file_explorer::DraggedFiles, window, cx| a.drop_paths(d.items(), window, cx)))
                .children(opening)
                .child(div().flex_1().min_h_0().w_full().child(groups))
                .into_any_element();
        }
        let weak = cx.entity().downgrade();
        let tabs: Vec<DocTab> = self
            .tabs
            .iter()
            .map(|t| {
                let t = t.read(cx);
                let mut tab = DocTab::new(md_studio_document::elide_middle(&t.tab_label(cx), 28))
                    .closable(true)
                    .modified(t.is_dirty())
                    .pinned(t.files.pinned);
                if let Some(p) = t.path() {
                    tab = tab.tooltip(p.display().to_string());
                }
                tab
            })
            .collect();
        let (sel, close) = (weak.clone(), weak.clone());
        let bar = DocTabBar::new("md-tabs")
            .tabs(tabs)
            .selected(self.selected)
            .on_select(move |ix, window, cx| {
                let _ = sel.update(cx, |a, cx| a.select(ix, window, cx));
            })
            .on_close(move |ix, window, cx| {
                let _ = close.update(cx, |a, cx| a.close_tab(ix, window, cx));
            })
            .context_menu(crate::tab_menu::fill);
        let body = div().id("md-area-body").flex_1().min_h_0().w_full().children(self.active());
        // 문서가 없으면 안내판(묶음 C, 원본 WelcomeBoard)
        let body = if self.tabs.is_empty() { body.child(crate::welcome::view(cx)) } else { body };
        // 끌어다 놓은 문서·폴더를 연다 — 문서가 열려 있어도 영역 어디에 놓든 된다(그림 파일은 편집기가 먼저 받아 글에 넣는다)
        v_flex().size_full().on_drop(cx.listener(|a: &mut Self, paths: &ExternalPaths, window, cx| a.drop_external(paths, window, cx))).on_drop(cx.listener(|a: &mut Self, d: &lumi_file_explorer::DraggedFiles, window, cx| a.drop_paths(d.items(), window, cx))).child(bar).children(opening).child(body).into_any_element()
    }
}
