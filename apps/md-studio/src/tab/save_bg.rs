//! 큰 문서 저장의 배경 처리(2026-11-13, 유상 판매 전 보강 — docs/83 23.5).
//!
//! 예전에는 저장이 UI 스레드에서 글 전체 복사 → 줄 끝 바꾸기 → 원자적 쓰기(fsync) → (텍스트팩이면) 다시 묶기를 했다. 수십 MB
//! 문서는 그동안 창이 멎었다. 이제 큰 문서([`MdTab::wants_background_save`] — 편집기 글이 [`BG_SAVE_MIN_BYTES`] 이상이거나, 텍스트팩의
//! 작업 폴더(그림 포함)가 그만큼 크면)는:
//!
//! 1. UI 스레드: 저장 계획(BOM·줄 끝·손상 검사, `SavePlan`)과 편집기 글 사본(로프 — 복사가 싸다)과 글 판만 잡는다.
//! 2. 배경 스레드: 글 만들기·LF 맞추기·원자적 쓰기·표식 뜨기, 묶음이면 다시 묶기. 묶음 작업 폴더는 사본(Arc)을 쥐고 있어
//!    그사이 탭을 닫아도 지워지지 않는다.
//! 3. UI 스레드: 쓴 글을 기준값으로 옮긴다. 쓰는 동안 더 고쳤으면 수정됨으로 남는다(글 판으로 판정).
//!
//! 「다른 이름으로 저장」·「TextBundle로 저장」도 같은 세 단계다([`MdTab::save_as_in_background`]): 보통 파일 → 보통 파일, 묶음 → 보통
//! 파일(그림을 `이름.assets` 로 꺼내기), 새 묶음 짓기(그림 복사·텍스트팩 묶기)를 배경에서 하고, 문서 경로·묶음 출처·표식·제목은
//! 3단계에서 **한 번에** 바꾼다. 실패하면 아무것도 옮기지 않는다(탭은 원래 경로·제목·수정됨 그대로).
//!
//! 경합 규칙:
//! - 도는 동안 탭은 **수정됨**이다([`MdTab::is_dirty`]) — 닫기·끝내기가 묻고, 거기서 「저장」을 고르면 이 저장이 끝난 뒤 이어진다.
//! - 도는 동안 다시 저장(Ctrl+S·모두 저장·자동 저장)하면 **하나만 기다린다**: 끝난 뒤 아직 수정됨이면 한 번 더 쓴다(다른 이름
//!   저장 뒤면 새 경로에). 두 쓰기가 같은 파일에 동시에 나가지 않는다(동기 [`MdTab::save`] 도 도는 동안은 거절한다).
//! - 도는 동안 바깥 변경 감시는 이 탭을 건너뛴다(자기 쓰기를 바깥 변경으로 읽지 않게).
//! - 도는 동안 고른 「다른 이름으로 저장」은 **줄을 선다**(2026-11-15 검토 7): 도는 저장이 끝난 뒤 그때의 글로 이어서 한다 — 전에는
//!   「저장하는 중」 오류로 거절해서, 사용자가 고른 저장이 자동 저장과 겹쳤다는 이유로 실패했다.
//! - 도는 동안의 **동기 저장**([`MdTab::save`]·[`MdTab::save_as`] — MCP·스크립트)은 지금 경로 저장(자동 저장 등)이 도는 중이면 거절하지
//!   않고 곧바로 쓴다. 문서 상태는 그 동기 저장이 옮기고, 배경 쓰기의 결과는 **반영하지 않는다**(`superseded`). 두 쓰기가 같은 파일에
//!   엇갈려 옛 글이 나중에 놓였을 수 있으므로, 같은 경로였으면 끝난 뒤 지금 글로 한 번 더 쓴다. 다른 이름 저장이 도는 중이면 거절한다.
//! - 도는 동안 탐색기에서 이 문서를 **이름 바꾸기·옮기기** 하면(2026-11-15 검토 1) 경로 따라가기를 끝난 뒤로 미룬다
//!   (`MdTab::follow_move` → `pending_moves`). 쓰기는 시작 때의 경로로 나가므로: 이름을 바꾼 뒤에 쓰기가 나가 옛 이름으로 파일이
//!   되살아났으면 그 파일을 새 이름 위로 옮기고, 폴더가 옮겨져 쓰기가 실패했으면 새 경로에 다시 쓴다. 전에는 옛 이름 파일이
//!   되살아나고, 새 이름 파일이 「바깥 변경」으로 읽혀 마지막 편집이 사라졌다.
//! - 본문 링크를 고치는 다른 이름 저장(묶음 ↔ 보통 파일)은 도는 동안 편집기를 읽기 전용으로 둔다([`MdTab::edit_locked`]) — 고친 본문을
//!   편집기에 실어야 하는데 그사이의 입력과 합칠 방법이 없다. 그래도(스크립트 등으로) 글이 바뀌었으면 그 글을 지우지 않고 수정됨으로 둔다.
//! - 실패하면 기준값을 옮기지 않는다(원래 파일은 원자적 쓰기라 그대로) — 부른 쪽이 오류를 알린다.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::base::input::Rope;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, spinner::Spinner};
use gpui_kit::*;
use md_studio_document::{DiskStamp, Error, Options, SavePlan, Written};
use md_studio_files::bundle::{self, Kind};
use md_studio_files::names;

use super::{MdTab, TabEvent};
use crate::tab_files::{BundleOrigin, WorkDir};

/// 이 크기(편집기 글 바이트, 또는 텍스트팩 작업 폴더 총 바이트) 이상이면 배경에서 저장한다 — 큰 문서 구문 해석 문턱과 같다. 작은 문서는
/// 예전처럼 곧바로(동기) 저장한다.
pub(crate) const BG_SAVE_MIN_BYTES: usize = gpui_kit::component::highlighter::BIG_DOC_MIN_BYTES;

#[cfg(test)]
thread_local! {
    /// 시험: 이 시험 스레드의 배경 저장 문턱(바이트). `None` 이면 [`BG_SAVE_MIN_BYTES`]. 스레드마다라 병렬 시험끼리 섞이지 않는다.
    pub(crate) static BG_SAVE_MIN_FOR_TEST: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

fn min_bytes() -> usize {
    #[cfg(test)]
    if let Some(n) = BG_SAVE_MIN_FOR_TEST.with(std::cell::Cell::get) {
        return n;
    }
    BG_SAVE_MIN_BYTES
}

/// 저장이 끝나면(성공·실패) 부를 것. 탭을 빌리지 않은 채 불린다(영역·탭을 다시 읽어도 된다).
pub(crate) type SaveDone = Box<dyn FnOnce(Result<(), Error>, &mut Window, &mut App)>;

/// 도는 중인 배경 저장.
pub(crate) struct InFlight {
    /// 사본을 뜬 편집기 글 판.
    rev: u64,
    /// 도는 동안 저장을 또 요청했다 — 끝난 뒤 아직 수정됨이면 한 번 더 쓴다.
    again: bool,
    /// 자동 저장·스크립트처럼 문서 저장 이벤트(`document.saved`)를 내지 않는 저장(모두 조용할 때만 조용하다).
    quiet: bool,
    /// 본문 링크를 고치는 저장이라 도는 동안 편집기를 잠근다.
    lock_edit: bool,
    /// 표시할 이름(다른 이름 저장이면 새 이름).
    label: Option<String>,
    /// 「저장하는 중」 표시를 띄운다. 작은 문서의 자동 저장은 띄우지 않는다 — 자동 저장은 이제 크기와 무관하게 배경 길로 가는데
    /// (docs/94 M4), 몇 밀리초짜리 저장마다 표시가 번쩍이면 안 된다.
    badge: bool,
    /// 끝나면 알릴 곳들(차례대로).
    waiters: Vec<SaveDone>,
    /// 지금 경로 저장(`Job::Here`)인가 — 다른 이름 저장이 아니다.
    here: bool,
    /// 도는 동안 동기 저장이 문서 상태(경로·기준값·표식)를 먼저 옮겼다 — 이 쓰기의 결과는 반영하지 않는다.
    superseded: bool,
    /// 이 저장이 끝난 뒤에 할 「다른 이름으로 저장」들(차례대로).
    next_as: Vec<(PathBuf, SaveDone)>,
}

/// 배경에서 할 쓰기 한 번.
enum Job {
    /// 지금 경로에(묶음이면 다시 묶는다).
    Here { plan: SavePlan, bundle: Option<BundleOrigin> },
    /// 다른 이름으로: 보통 파일 → 보통 파일.
    AsPlain { plan: SavePlan },
    /// 다른 이름으로: 묶음 → 보통 파일(그림을 `이름.assets` 로 꺼낸다). `from` 은 끝날 때까지 작업 폴더를 쥔다.
    Unbundle { plan: SavePlan, from: BundleOrigin },
    /// 다른 이름으로: 새 묶음(`.textbundle`·`.textpack`). `plan` 은 부호화 규칙만(경로는 지은 뒤 본문 파일로 옮긴다), `work` 는
    /// 텍스트팩을 지을 새 작업 폴더(UI 스레드에서 만든다 — 작업 폴더 뿌리를 정하는 데이터 폴더가 시험에서는 스레드마다다).
    Build { plan: SavePlan, target: PathBuf, base: Option<PathBuf>, restrict: bool, work: Option<WorkDir> },
}

impl Job {
    /// 본문 링크를 고칠 수 있는 저장인가(도는 동안 편집기를 잠근다).
    fn rewrites(&self) -> bool {
        matches!(self, Job::Unbundle { .. } | Job::Build { .. })
    }
}

/// 배경 쓰기의 결과.
struct Outcome {
    /// 반영할 계획(새 묶음이면 본문 파일 경로로 옮긴 것).
    plan: SavePlan,
    written: Result<Written, Error>,
    /// 묶음 다시 묶기(지금 경로 저장이고 묶음 문서이며 본문 쓰기가 성공했을 때만): 텍스트팩이면 새 표식.
    repack: Option<Result<DiskStamp, String>>,
    /// 묶음 출처 바꾸기(다른 이름 저장): `None` = 그대로, `Some(None)` = 놓는다(이제 보통 파일), `Some(Some(_))` = 새 묶음.
    bundle: Option<Option<BundleOrigin>>,
    /// 쓴 본문이 편집기 글과 다르다(그림 링크를 고쳤다) — 편집기에 싣는다.
    rewritten: bool,
    /// 다시 묶은 텍스트팩 파일(지금 경로 저장의 텍스트팩일 때만) — 도는 동안 이름이 바뀌었으면 새 이름으로 옮길 것.
    pack: Option<PathBuf>,
}

/// `moves`(옛 → 새, 일어난 차례)를 차례로 입힌 경로. 하나도 걸리지 않으면 `None`.
pub(crate) fn remap_chain(path: &Path, moves: &[(PathBuf, PathBuf)]) -> Option<PathBuf> {
    let mut cur: Option<PathBuf> = None;
    for (old, new) in moves {
        if let Some(m) = names::remap(cur.as_deref().unwrap_or(path), old, new) {
            cur = Some(m);
        }
    }
    cur
}

/// 배경 쓰기가 `at` 에 쓴 파일(쓴 직후의 표식 `stamp`)을, 도는 동안 일어난 이름 바꾸기(`moves`)의 새 자리로 옮긴다.
///
/// 이름을 바꾼 **뒤에** 쓰기가 나갔으면 옛 이름으로 파일이 되살아나 있다 — 표식이 우리가 쓴 것 그대로일 때만 우리 파일로 보고
/// 새 이름 위로 옮긴다(새 이름의 파일은 쓰기 전의 옛 글이다). 이름을 바꾸기 **전에** 쓰기가 끝났으면 옛 이름에는 아무것도 없고
/// 새 이름의 파일이 이미 우리가 쓴 글이다 — 할 일이 없다. 돌려주는 값: 옮기지 못해 새 경로에 다시 써야 하나.
fn relocate_written(at: &Path, stamp: &DiskStamp, moves: &[(PathBuf, PathBuf)]) -> bool {
    let Some(to) = remap_chain(at, moves) else { return false };
    if !stamp.exists || DiskStamp::of(at) != *stamp {
        return false;
    }
    match std::fs::rename(at, &to) {
        Ok(()) => false,
        Err(e) => {
            log::warn!("이름을 바꾼 뒤 옛 이름에 쓰인 저장을 새 이름으로 옮기지 못함 {} → {}: {e}", at.display(), to.display());
            // 옛 이름에 되살아난 것은 우리가 방금 만든 파일이다 — 지우고 새 경로에 다시 쓴다
            let _ = std::fs::remove_file(at);
            true
        }
    }
}

/// 도는 중이라 거절한 저장의 오류.
pub(crate) fn busy_error() -> Error {
    Error::Io(std::io::Error::other(lumi_i18n::t!("doc-save-busy")))
}

/// 오류 사본(기다리는 곳마다 하나씩 — `Error` 는 복제되지 않는다).
fn dup(r: &Result<(), Error>) -> Result<(), Error> {
    match r {
        Ok(()) => Ok(()),
        Err(Error::Damaged) => Err(Error::Damaged),
        Err(Error::NoPath) => Err(Error::NoPath),
        Err(Error::Io(e)) => Err(Error::Io(std::io::Error::new(e.kind(), e.to_string()))),
    }
}

fn io_err(e: impl std::fmt::Display) -> Error {
    Error::Io(std::io::Error::other(e.to_string()))
}

/// 배경 스레드의 일: 글을 만들어 쓰고, 묶음이면 다시 묶거나 짓는다.
fn run(job: Job, rope: Rope) -> Outcome {
    let raw = rope.to_string();
    let text = if raw.contains('\r') { md_studio_document::normalize_to_lf(&raw) } else { raw };
    match job {
        Job::Here { plan, bundle } => {
            let written = plan.write(text).map_err(Error::Io);
            let (repack, pack) = match (&written, bundle) {
                (Ok(_), Some(b)) => (Some(crate::tab_files::store_bundle(&b)), b.pack.then(|| b.bundle.clone())),
                _ => (None, None),
            };
            Outcome { plan, written, repack, bundle: None, rewritten: false, pack }
        }
        Job::AsPlain { plan } => {
            let written = plan.write(text).map_err(Error::Io);
            Outcome { plan, written, repack: None, bundle: None, rewritten: false, pack: None }
        }
        Job::Unbundle { plan, from } => {
            let u = md_studio_commands::unbundle::unbundle(&text, &from.layout.root, plan.path());
            for (p, e) in &u.failed {
                log::warn!("묶음 그림 꺼내기 실패: {} ({e})", p.display());
            }
            let rewritten = u.text != text;
            let written = plan.write(u.text).map_err(Error::Io);
            let bundle = written.is_ok().then_some(None);
            // 작업 폴더는 탭이 아직 쥐고 있다 — 여기서 놓아도 지워지지 않는다(반영 때 탭이 놓는다)
            drop(from);
            Outcome { plan, written, repack: None, bundle, rewritten, pack: None }
        }
        Job::Build { plan, target, base, restrict, work } => {
            let work = std::cell::Cell::new(work);
            let new_work = || work.take();
            let encode = |t: &str| plan.encode(t);
            match crate::bundle_save::build(&target, &text, base.as_deref(), restrict, &encode, &new_work) {
                Err(e) => Outcome { plan, written: Err(io_err(e)), repack: None, bundle: None, rewritten: false, pack: None },
                Ok(built) => {
                    // 본문 파일은 `build` 가 같은 부호화로 이미 썼다 — 다시 쓰지 않고 그 경로로 반영한다
                    let body = plan.retarget(&built.layout.text_file);
                    let rewritten = built.text != text;
                    let written = body.already_written(built.text);
                    let pack = bundle::kind_of(&target) == Kind::Pack;
                    let pack_stamp = if pack { DiskStamp::of(&target) } else { DiskStamp::default() };
                    let origin = BundleOrigin { bundle: target, layout: built.layout, pack, work: built.work.map(Arc::new), pack_stamp };
                    Outcome { plan: body, written: Ok(written), repack: None, bundle: Some(Some(origin)), rewritten, pack: None }
                }
            }
        }
    }
}

impl MdTab {
    /// 배경 저장이 도는 중인가.
    pub(crate) fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    /// 본문 링크를 고치는 배경 저장이 도는 중이라 편집기를 잠갔다(그리기·서식 명령이 본다).
    pub(crate) fn edit_locked(&self) -> bool {
        self.saving.as_ref().is_some_and(|f| f.lock_edit)
    }

    /// 배경에서 쓸 만큼 큰가: 편집기 글이 문턱 이상이거나, 묶음의 작업 폴더(그림 포함) 합이 문턱 이상(`any_bundle` 이 아니면 텍스트팩만 —
    /// 폴더 묶음의 지금 경로 저장은 info.json 만 쓰므로 그림 크기와 무관하다). 폴더 합은 상한 있는 빠른 합산(`tab_files::folder_at_least`).
    fn is_big(&self, any_bundle: bool, cx: &App) -> bool {
        let min = min_bytes();
        self.editor.read(cx).text().len() >= min
            || self.files.bundle.as_ref().filter(|b| any_bundle || b.pack).is_some_and(|b| crate::tab_files::folder_at_least(&b.layout.root, min as u64))
    }

    /// 지금 저장을 배경에서 할 문서인가: 경로가 있는 문서이고(플러그인 코드 탭 제외) 크다(글, 또는 텍스트팩이면 그림까지 합친 작업 폴더).
    pub(crate) fn wants_background_save(&self, cx: &App) -> bool {
        self.plugin.is_none() && self.doc.stamp_path().is_some() && self.is_big(false, cx)
    }

    /// 다른 이름 저장을 배경에서 할 문서인가(플러그인 코드 탭 제외 — 작은 파일이고 저장 뒤 허락 잇기·매니페스트 다시 읽기가 붙어 있다).
    /// 묶음 문서면 폴더 묶음도 그림까지 합쳐 본다(그림을 꺼내거나 새 묶음에 복사한다).
    pub(crate) fn wants_background_save_as(&self, cx: &App) -> bool {
        self.plugin.is_none() && self.is_big(true, cx)
    }

    /// 지금 경로에 배경에서 저장한다. 이미 도는 중이면 그 저장이 끝난 뒤 이어서(아직 수정됨이면 한 번 더) — 끝나면 `done`.
    /// `quiet`: 문서 저장 이벤트를 내지 않는다(자동 저장).
    pub(crate) fn save_in_background(&mut self, opts: &Options, quiet: bool, done: SaveDone, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(f) = &mut self.saving {
            f.again = true;
            f.quiet &= quiet;
            f.waiters.push(done);
            return;
        }
        self.start_here(opts, quiet, vec![done], window, cx);
    }

    /// 다른 이름으로 배경에서 저장한다(`bundle_save.rs` 의 `save_as_routed` 와 같은 갈래). 다른 저장이 도는 중이면 **줄을 선다** —
    /// 그 저장이 끝난 뒤 그때의 글로 이어서 한다(자동 저장과 겹쳤다고 사용자가 고른 저장이 실패하지 않게).
    /// 끝나면 문서 경로·묶음·표식·제목이 한 번에 바뀌고 `done(Ok)`, 실패하면 아무것도 바뀌지 않고 `done(Err)`.
    pub(crate) fn save_as_in_background(&mut self, target: &Path, opts: &Options, done: SaveDone, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(f) = &mut self.saving {
            f.next_as.push((target.to_path_buf(), done));
            return;
        }
        match self.save_as_job(target, opts) {
            Ok(job) => {
                let label = target.file_name().map(|n| n.to_string_lossy().into_owned());
                self.launch(job, opts, false, label, vec![done], window, cx);
            }
            Err(e) => Self::fail_later(e, vec![done], window, cx),
        }
    }

    /// 다른 이름 저장의 갈래를 정한다(UI 스레드 — 계획·손상 검사·새 작업 폴더만).
    fn save_as_job(&self, target: &Path, opts: &Options) -> Result<Job, Error> {
        let kind = bundle::kind_of(target);
        let from = self.files.bundle.clone();
        // 같은 묶음에 그대로 — 지금 경로 저장과 같다
        if let Some(b) = &from
            && kind != Kind::None
            && crate::bundle_save::same_file(&b.bundle, target)
        {
            return Ok(Job::Here { plan: self.doc.plan_save_here(opts)?, bundle: from });
        }
        // 손상 문서는 원본 경로일 때만 여기서 거절된다(다른 경로로는 저장된다 — docs/94 H2)
        let plan = self.doc.plan_save(target, opts)?;
        if kind == Kind::None {
            return Ok(match from {
                None => Job::AsPlain { plan },
                Some(from) => Job::Unbundle { plan, from },
            });
        }
        // 손상 문서: 원본 본문 파일을 품은 묶음 자리에는 짓지 않는다(동기 길 `save_as_routed` 와 같은 규칙)
        if self.doc.read_damaged() && self.doc.path().is_some_and(|p| crate::bundle_save::is_inside(p, target)) {
            return Err(Error::Damaged);
        }
        let (base, restrict) = self.image_source();
        let work = if kind == Kind::Pack { Some(crate::tab_files::new_work_dir().ok_or_else(|| io_err("work folder"))?) } else { None };
        Ok(Job::Build { plan, target: target.to_path_buf(), base, restrict, work })
    }

    /// 기다리는 곳에 오류를 알린다 — 탭을 놓은 뒤에.
    fn fail_later(e: Error, waiters: Vec<SaveDone>, window: &mut Window, cx: &mut Context<Self>) {
        let r = Err(e);
        window.defer(cx, move |window, cx| {
            for w in waiters {
                w(dup(&r), window, cx);
            }
        });
    }

    fn start_here(&mut self, opts: &Options, quiet: bool, waiters: Vec<SaveDone>, window: &mut Window, cx: &mut Context<Self>) {
        match self.doc.plan_save_here(opts) {
            Ok(plan) => {
                let bundle = self.files.bundle.clone();
                self.launch(Job::Here { plan, bundle }, opts, quiet, None, waiters, window, cx);
            }
            Err(e) => Self::fail_later(e, waiters, window, cx),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn launch(&mut self, job: Job, opts: &Options, quiet: bool, label: Option<String>, waiters: Vec<SaveDone>, window: &mut Window, cx: &mut Context<Self>) {
        let (rope, rev) = {
            let e = self.editor.read(cx);
            (e.text().clone(), e.text_revision())
        };
        let badge = !quiet || self.is_big(false, cx);
        let here = matches!(job, Job::Here { .. });
        self.saving = Some(InFlight { rev, again: false, quiet, lock_edit: job.rewrites(), label, badge, waiters, here, superseded: false, next_as: Vec::new() });
        cx.emit(TabEvent::Changed);
        cx.notify();
        let opts = *opts;
        let work = cx.background_spawn(async move { run(job, rope) });
        cx.spawn_in(window, async move |this, cx| {
            let outcome = work.await;
            let finished = this.update_in(cx, |t, window, cx| t.finish_background(outcome, &opts, window, cx));
            if let Ok(Some((waiters, result))) = finished {
                let _ = cx.update(|window, cx| {
                    for w in waiters {
                        w(dup(&result), window, cx);
                    }
                });
            }
        })
        .detach();
    }

    /// 도는 배경 저장 위에 동기 저장을 해도 되는가: 지금 경로 저장(자동 저장 등)이고 편집기를 잠근 저장이 아니며, 미뤄 둔 이름
    /// 바꾸기가 없을 때. 배경 저장이 없으면 늘 된다.
    pub(super) fn sync_save_allowed(&self) -> bool {
        self.saving.as_ref().is_none_or(|f| f.here && !f.lock_edit && self.pending_moves.is_empty())
    }

    /// 동기 저장이 문서 상태를 옮겼다: 도는 배경 저장의 결과는 반영하지 않게 표시한다.
    pub(super) fn supersede_background(&mut self) {
        if let Some(f) = &mut self.saving {
            f.superseded = true;
        }
    }

    /// 배경 쓰기가 끝났다: 반영하고(경로·묶음·표식·기준값을 한 번에), 기다리던 저장이 있으면 이어 간다. 이어 가지 않으면 (알릴 곳, 결과).
    fn finish_background(&mut self, outcome: Outcome, opts: &Options, window: &mut Window, cx: &mut Context<Self>) -> Option<(Vec<SaveDone>, Result<(), Error>)> {
        let f = self.saving.take()?;
        let moves = std::mem::take(&mut self.pending_moves);
        let Outcome { plan, written, repack, bundle, rewritten, pack } = outcome;
        // 이 저장이 디스크에 쓴 것들(자리, 쓴 직후의 표식) — 도는 동안 이름이 바뀌었으면 새 자리로 옮긴다
        let mut wrote: Vec<(PathBuf, DiskStamp)> = Vec::new();
        if let Ok(w) = &written {
            wrote.push((plan.path().to_path_buf(), w.stamp));
        }
        if let (Some(p), Some(Ok(stamp))) = (&pack, &repack) {
            wrote.push((p.clone(), *stamp));
        }
        // 그사이 동기 저장이 문서를 같은 파일에 썼다 — 두 쓰기가 엇갈려 옛 글이 나중에 놓였을 수 있다(끝에 한 번 더 쓴다)
        let clobbered = f.superseded && written.is_ok() && self.doc.path().is_some_and(|p| crate::bundle_save::same_path(p, plan.path()));
        let unchanged = self.editor.read(cx).text_revision() == f.rev;
        let mut load = None;
        let result = match written {
            Err(e) => Err(e),
            // 문서 상태는 동기 저장이 이미 옮겼다 — 이 쓰기의 계획·표식으로 되돌리지 않는다
            Ok(_) if f.superseded => Ok(()),
            Ok(w) => {
                if rewritten {
                    if unchanged {
                        load = Some(w.text.clone());
                    } else {
                        log::warn!("다른 이름 저장이 고친 그림 링크를 편집기에 싣지 못했다(쓰는 동안 글이 바뀜) — 편집기 글을 남기고 수정됨으로 둔다");
                    }
                }
                self.doc.finish_save(&plan, w);
                // 고친 본문은 편집기 글과 다르다: 다음 동기 저장이 편집기 글을 다시 맞추게
                self.synced_rev = if rewritten { u64::MAX } else { f.rev };
                if let Some(next) = bundle {
                    if let Some(old) = std::mem::replace(&mut self.files.bundle, next) {
                        // 옛 텍스트팩 작업 폴더는 배경에서 지운다(남은 붙잡이가 없으면)
                        cx.background_spawn(async move { drop(old) }).detach();
                    }
                }
                match repack {
                    // 글은 작업 사본에 썼는데 다시 묶기가 실패: 다음 저장이 성공할 때까지 수정됨(동기 저장과 같은 규칙)
                    Some(Err(msg)) => {
                        self.bundle_stale = true;
                        Err(Error::Io(std::io::Error::other(msg)))
                    }
                    Some(Ok(stamp)) => {
                        self.bundle_stale = false;
                        if let Some(b) = self.files.bundle.as_mut().filter(|b| b.pack) {
                            b.pack_stamp = stamp;
                        }
                        Ok(())
                    }
                    // 보통 파일·폴더 묶음(info.json 은 다시 묶기가 없다)·새로 지은 묶음
                    None => {
                        self.bundle_stale = false;
                        Ok(())
                    }
                }
            }
        };
        // 수정 여부: 쓰는 동안 글이 그대로면 깨끗하다(고친 본문은 곧 편집기에 실린다), 아니면 새 기준값과 다시 견준다.
        // 동기 저장이 앞질렀으면 그 저장이 정한 대로 둔다
        if !f.superseded {
            if result.is_ok() && unchanged {
                self.dirty_check = None;
                self.dirty = false;
            } else {
                self.recheck_dirty(cx);
            }
        }
        if let Some(text) = load {
            self.load_rewritten(text, cx);
        }
        if result.is_ok() && !f.superseded {
            self.after_save(cx);
            if !f.quiet {
                self.note_saved(cx);
            }
        } else {
            cx.emit(TabEvent::Changed);
            cx.notify();
        }
        // 도는 동안 이름이 바뀌었다(탐색기의 이름 바꾸기·옮기기): 옛 이름에 쓰인 것을 새 이름으로 옮기고 이제 경로를 따라간다.
        // 옮기지 못했거나, 폴더째 옮겨져 지금 경로 저장이 실패했으면 새 경로에 다시 쓴다
        let mut again = clobbered || (f.again && result.is_ok() && self.dirty);
        if !moves.is_empty() {
            for (at, stamp) in &wrote {
                again |= relocate_written(at, stamp, &moves);
            }
            again |= result.is_err() && f.here;
            for (old, new) in &moves {
                self.apply_move(old, new, cx);
            }
        }
        // 한 번 더 쓴다 — 도는 동안 또 저장을 요청했고 그사이 더 고쳤거나, 위의 까닭으로(기다리는 곳은 그 저장이 끝날 때 알린다).
        // 다른 이름 저장 뒤면 새 경로에
        let out = if again {
            self.start_here(opts, f.quiet || f.superseded, f.waiters, window, cx);
            if let Some(next) = &mut self.saving {
                next.next_as = f.next_as;
                return None;
            }
            // 계획이 거절됐다(기다리는 곳에는 이미 알렸다) — 줄을 선 다른 이름 저장으로 넘어간다
            None
        } else {
            Some((f.waiters, result))
        };
        self.start_queued_save_as(f.next_as, opts, window, cx);
        out
    }

    /// 줄을 선 「다른 이름으로 저장」을 차례로 시작한다(하나가 돌기 시작하면 나머지는 그 뒤에 선다). 갈래를 못 정한 것은 오류를 알리고 넘어간다.
    fn start_queued_save_as(&mut self, queue: Vec<(PathBuf, SaveDone)>, opts: &Options, window: &mut Window, cx: &mut Context<Self>) {
        let mut queue = queue.into_iter();
        while let Some((target, done)) = queue.next() {
            match self.save_as_job(&target, opts) {
                Ok(job) => {
                    let label = target.file_name().map(|n| n.to_string_lossy().into_owned());
                    self.launch(job, opts, false, label, vec![done], window, cx);
                    if let Some(f) = &mut self.saving {
                        f.next_as = queue.collect();
                    }
                    return;
                }
                Err(e) => Self::fail_later(e, vec![done], window, cx),
            }
        }
    }

    /// 저장 중 표시(배경 저장이 도는 동안만).
    pub(crate) fn render_saving(&self, cx: &App) -> Option<AnyElement> {
        let f = self.saving.as_ref().filter(|f| f.badge || !f.quiet)?;
        let theme = cx.theme();
        let name = f
            .label
            .clone()
            .or_else(|| self.user_path().as_deref().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| self.title());
        Some(
            h_flex()
                .id("md-saving")
                .debug_selector(|| "md-saving".into())
                .absolute()
                .top(lumi_theme::layout::gap_sm(cx))
                .right(lumi_theme::layout::pad_x(cx))
                .h(lumi_theme::layout::chip_h(cx))
                .px(lumi_theme::layout::pad_x(cx))
                .gap(lumi_theme::layout::gap_sm(cx))
                .items_center()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.muted)
                .text_color(theme.muted_foreground)
                .text_size(lumi_theme::small_font_size(cx))
                .child(Spinner::new().xsmall())
                .max_w(relative(0.6))
                .child(div().min_w_0().truncate().child(lumi_i18n::t!("doc-save-in_progress", name = name)))
                .into_any_element(),
        )
    }
}
