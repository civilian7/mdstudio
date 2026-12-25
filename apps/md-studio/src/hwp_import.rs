//! 아래한글 문서 가져오기(원본 `DocumentService.ImportToMarkdown` 의 `mivHwpDoc` 갈래 + `LumiMD.HwpDoc.MdHwpDocImport`).
//!
//! 파일 > 아래한글 문서 가져오기...: `.hwpx`를 고르면 **저장할 `.md` 자리를 먼저 묻고**(들여온 것은 새 파일 — 원본 규칙)
//! 그림은 그 옆 `<이름>.assets/`에 푼 뒤 그 문서를 연다. 변환은 백그라운드(큰 파일에서 UI 가 멈추지 않게).
//!
//! - 6차 B: 원본 kordoc(Node 도구) 갈래의 입력을 **Node 없이** 읽는다(`md_studio_export::doc_import`): `.hwp`(HWP 5 바이너리 —
//!   글·개요 제목·표, 그림 없음), `.docx`(제목·목록·강조·링크·표·그림), `.xlsx`·`.xls`·`.ods`(시트마다 표). 갈래는 **내용으로**
//!   가린다(이름만 바꾼 파일이 흔하다). rhwp 는 여전히 링크하지 않는다(의존 약 200개 — 글·표는 `cfb`+`flate2` 로 충분).
//! - (7차 C) PDF 도 읽는다(`md_studio_export::pdf_import`: pdf-extract 로 글자 위치 → kordoc 줄·문단·제목 규칙). 스캔본은 알림.
//! - **열기 암호**(원본 `PasswordForm` → kordoc `password`): PDF(10차)·HWP 5·HWPX(11차 감사, `md_studio_export::doc_crypt` — kordoc 과 같은
//!   알고리즘)는 암호를 물어 다시 한다(틀리면 「맞지 않습니다」와 함께 다시 묻기, 취소 = 열지 않음, 암호는 메모리에서만). 배포용 문서와
//!   암호 DOCX·엑셀(OLE `EncryptedPackage`)은 거절한다 — 원본 kordoc 도 풀지 않았다.
//! - (13차) HWP 3.0(한글 97, OLE 아님)도 읽는다(`md_studio_export::hwp3_import`, kordoc `src/hwp3` 명세) — 열기 암호(DES)도 같은 흐름으로 묻는다.
//! - 열린 탭이 같은 `.md`를 쥐고 있으면 거절(원본 `RefuseOpenTarget`).
//! - (2026-11-06 열기·가져오기 통합) 파일 > 열기(Ctrl+O)가 마크다운과 가져올 수 있는 문서를 함께 고르게 한다([`open_files`]).
//!   가져오기 형식은 **같은 폴더**에 `이름.md`(있으면 `이름 (2).md` …, 덮어쓰지 않음)로 바꿔 연다 — 저장 위치를 묻지 않는다.
//!   그 폴더에 쓸 수 없으면 예전처럼 저장 위치를 묻는다. 여러 파일은 한 개씩 차례로(암호 묻기가 겹치지 않게), 알림은 처음·끝 한 줄씩과
//!   실패한 파일만. 끌어 놓기·명령줄 인수·둘째 실행이 넘긴 파일도 같은 길을 탄다. 「문서 가져오기...」 명령은 메뉴 막대에서 뺐다(명령 팔레트에 남음).
//! - (2026-11-13) 그림 상한(`md_studio_export::import_limits` — 2,000장·하나 100 MB·합계 1 GB, 압축 해제도 상한에서 끊음): 넘은 그림은
//!   건너뛰고 가져오기는 계속한다. 건너뛴 수는 파일마다 경고 알림 한 줄([`skipped_note`]). Pandoc 갈래는 Pandoc 이 직접 풀어 상한 밖이다.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::actions::menus;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_export::doc_import::{self, DocError, DocKind};

use crate::area::AreaHandle;

gpui_kit::actions!(md_hwp, [ImportHwp]);

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.register(ActionSpec::new("file.import_hwp", ImportHwp).icon(Lucide::FileInput).menu(menus::FILE, 215))?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &ImportHwp, cx| crate::with_window(cx, pick_source));
}

fn notify(window: &mut Window, cx: &mut App, n: Notification) {
    window.push_notification(n, cx);
}

/// 마크다운으로 바로 여는 확장자(`explorer::is_markdown` 과 같은 목록).
pub(crate) const MARKDOWN_EXTS: &[&str] = &["md", "markdown", "mkd", "mdown", "txt", "textpack"];
/// 앱 변환기가 읽는 문서 확장자(갈래는 내용으로 가린다 — 확장자는 대화상자 필터에만 쓴다).
pub(crate) const IMPORT_EXTS: &[&str] = &["hwpx", "hwp", "docx", "xlsx", "xls", "ods", "pdf"];

/// 파일 > 열기 대화상자 필터: 지원하는 모든 문서 / 마크다운 문서 / 가져올 수 있는 문서 / 모든 파일. `pandoc` 이면 Pandoc 이 읽는 확장자도.
/// 단 `.html`·`.tex`·`.rtf` 처럼 열기가 원문 그대로 여는 형식([`is_document`])은 「가져올 수 있는 문서」에 두지 않는다 — 열기는
/// 그것을 가져오지 않는다(가져오기는 파일 > 가져오기). 「지원하는 모든 문서」에는 남긴다.
pub(crate) fn open_filters(pandoc: bool) -> Vec<FileTypeFilter> {
    let mut imports: Vec<&str> = IMPORT_EXTS.to_vec();
    let mut opened_as_is: Vec<&str> = Vec::new();
    if pandoc {
        for (e, _) in md_studio_export::pandoc::IMPORTS.iter() {
            if imports.contains(e) || opened_as_is.contains(e) {
                continue;
            }
            if is_document(Path::new(&format!("a.{e}"))) {
                opened_as_is.push(e);
            } else {
                imports.push(e);
            }
        }
    }
    let all: Vec<&str> = MARKDOWN_EXTS.iter().chain(imports.iter()).chain(opened_as_is.iter()).copied().collect();
    let filter = |name: String, exts: &[&str]| FileTypeFilter { name: name.into(), extensions: exts.iter().map(|e| (*e).into()).collect() };
    vec![
        filter(t!("doc.open_filter.all"), &all),
        filter(t!("doc.open_filter.markdown"), MARKDOWN_EXTS),
        filter(t!("doc.open_filter.import"), &imports),
        filter(t!("ins.image.filter_all"), &[]),
    ]
}

/// 파일 > 열기(Ctrl+O): 마크다운과 가져올 수 있는 문서를 함께 여러 개 고른다.
pub(crate) fn pick_and_open(cx: &mut App) {
    let filters = open_filters(crate::export::pandoc_in(cx).is_some());
    let rx = cx.prompt_for_paths_filtered(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some(t!("doc.open_prompt").into()) }, filters);
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = rx.await {
            cx.update(|cx| crate::with_window(cx, move |window, cx| open_files(paths, true, window, cx)));
        }
    })
    .detach();
}

/// 바로 여는 문서인가(마크다운·글 파일·텍스트번들/팩).
pub(crate) fn is_document(p: &Path) -> bool {
    // 텍스트·소스코드도 바꾸지 않고 그대로 연다(`doc_kind.rs`)
    crate::explorer::is_markdown(p) || md_studio_files::bundle::kind_of(p) != md_studio_files::bundle::Kind::None || crate::doc_kind::openable(p).is_some()
}

/// (바로 여는 것 — 폴더·마크다운·묶음, 그 밖의 파일). 명령줄 인수처럼 탭 영역을 쥔 채 앞엣것만 열 때.
pub(crate) fn split_documents(paths: Vec<PathBuf>) -> (Vec<PathBuf>, Vec<PathBuf>) {
    paths.into_iter().partition(|p| !p.is_file() || is_document(p))
}

/// 고른 파일 한 개의 갈래.
enum Class {
    /// 그대로 연다(마크다운·글 파일).
    Open,
    /// 앱 변환기로 들여온다(내용으로 가린 갈래).
    App(Vec<u8>),
    /// Pandoc 으로 들여온다.
    Pandoc(PathBuf),
    /// Pandoc 이 있어야 읽는 이진 문서(EPUB·ODT …)인데 Pandoc 이 없다.
    NeedPandoc,
    ReadFailed(String),
}

/// 내용 머리로 앱 변환기가 읽을 만한지 먼저 본다(큰 글 파일을 통째로 읽지 않게): PDF·zip(HWPX·DOCX·XLSX·ODS)·OLE(HWP 5·XLS)·HWP 3.0.
fn maybe_doc_head(head: &[u8]) -> bool {
    head.starts_with(b"%PDF-") || head.starts_with(b"PK") || md_studio_export::hwpx_import::is_legacy_hwp(head) || md_studio_export::hwp3_import::is_hwp3(head)
}

fn classify(p: &Path, pandoc: Option<&PathBuf>) -> Class {
    use std::io::Read as _;
    if !p.is_file() || is_document(p) {
        return Class::Open;
    }
    let mut head = Vec::with_capacity(32);
    if let Err(e) = std::fs::File::open(p).and_then(|f| f.take(32).read_to_end(&mut head)) {
        return Class::ReadFailed(e.to_string());
    }
    if maybe_doc_head(&head) {
        match std::fs::read(p) {
            Ok(bytes) if doc_import::sniff(&bytes) != DocKind::Unknown => return Class::App(bytes),
            Ok(_) => {}
            Err(e) => return Class::ReadFailed(e.to_string()),
        }
    }
    if md_studio_export::pandoc::reader_for(p).is_some() {
        return match pandoc {
            Some(exe) => Class::Pandoc(exe.clone()),
            None if head.starts_with(b"PK") => Class::NeedPandoc,
            None => Class::Open,
        };
    }
    Class::Open
}

/// 들여올 파일 하나.
struct Job {
    src: PathBuf,
    how: How,
}

enum How {
    App(Vec<u8>),
    Pandoc(PathBuf),
}

/// 파일들을 연다(파일 > 열기·끌어 놓기·명령줄 인수·둘째 실행). 마크다운은 탭으로 바로, 가져오기 형식은 같은 폴더의 `.md` 로 바꿔 연다.
/// `text_fallback` = 가져올 수 없는 그 밖의 파일도 글로 연다(열기 대화상자·명령줄). 끌어 놓기·둘째 실행은 `false`(예전처럼 건너뜀).
/// 탭 영역을 빌린 채 부르면 안 된다(열 때 탭 영역을 고친다).
pub(crate) fn open_files(paths: Vec<PathBuf>, text_fallback: bool, window: &mut Window, cx: &mut App) {
    let pandoc = crate::export::pandoc_in(cx);
    let mut open = Vec::new();
    let mut jobs = Vec::new();
    for p in paths {
        match classify(&p, pandoc.as_ref()) {
            Class::Open => {
                if text_fallback || !p.is_file() || is_document(&p) {
                    open.push(p);
                }
            }
            Class::App(bytes) => jobs.push(Job { src: p, how: How::App(bytes) }),
            Class::Pandoc(exe) => jobs.push(Job { src: p, how: How::Pandoc(exe) }),
            Class::NeedPandoc => notify(window, cx, Notification::error(t!("docimp.need_pandoc"))),
            Class::ReadFailed(e) => notify(window, cx, Notification::error(t!("mdmedia.hwp.read_failed", message = e))),
        }
    }
    if !open.is_empty()
        && let Some(area) = AreaHandle::get(cx)
    {
        area.update(cx, |a, cx| a.open_paths(open, window, cx));
    }
    run_jobs(jobs, window, cx);
}

/// 여러 파일을 한 개씩 차례로 들여오는 묶음(알림은 처음·끝 한 줄, 실패한 파일만 따로).
struct Batch {
    jobs: RefCell<VecDeque<Job>>,
    total: usize,
    ok: Cell<usize>,
}

/// 들여오기 하나가 끝났을 때(`true` = 열었다). 묶음 안에서만 쓴다 — 없으면 예전처럼 한 파일 알림.
type Done = Rc<dyn Fn(bool, &mut Window, &mut App)>;

fn run_jobs(jobs: Vec<Job>, window: &mut Window, cx: &mut App) {
    match jobs.len() {
        0 => {}
        1 => {
            if let Some(job) = jobs.into_iter().next() {
                start_job(job, None, window, cx);
            }
        }
        n => {
            notify(window, cx, Notification::info(t!("mdmedia.hwp.batch_converting", count = n as i64)));
            let batch = Rc::new(Batch { jobs: RefCell::new(jobs.into()), total: n, ok: Cell::new(0) });
            run_next(batch, window, cx);
        }
    }
}

fn run_next(batch: Rc<Batch>, window: &mut Window, cx: &mut App) {
    let next = batch.jobs.borrow_mut().pop_front();
    let Some(job) = next else {
        let (ok, total) = (batch.ok.get(), batch.total);
        let n = if ok == total {
            Notification::success(t!("mdmedia.hwp.batch_done", count = ok as i64))
        } else {
            Notification::warning(t!("mdmedia.hwp.batch_partial", ok = ok as i64, skipped = (total - ok) as i64))
        };
        return notify(window, cx, n);
    };
    let b = batch.clone();
    let done: Done = Rc::new(move |ok, window, cx| {
        if ok {
            b.ok.set(b.ok.get() + 1);
        }
        let b = b.clone();
        // 끝난 쪽의 알림·탭 열기가 다 끝난 뒤 다음 파일로(되부름이 깊어지지 않게)
        window.defer(cx, move |window, cx| run_next(b, window, cx));
    });
    start_job(job, Some(done), window, cx);
}

/// 들여올 자리로 정했으나 아직 쓰지 않은 `.md`(같은 이름을 두 번 고르지 않게).
static RESERVED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// `dir` 안에서 빈 이름 `stem.md` → `stem (2).md` → … 를 고른다: `.md` 도 `<이름>.assets` 폴더도 없고 `taken` 이 아닌 첫 이름.
/// 있는 파일은 절대 덮어쓰지 않는다(같은 폴더에 바로 들여오기, 2026-11-06).
pub(crate) fn free_target(dir: &Path, stem: &str, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let mut n = 1usize;
    loop {
        let name = if n == 1 { stem.to_string() } else { format!("{stem} ({n})") };
        let md = dir.join(format!("{name}.md"));
        if !md.exists() && !dir.join(format!("{name}.assets")).exists() && !taken(&md) {
            return md;
        }
        n += 1;
    }
}

fn reserve_target(dir: &Path, stem: &str) -> PathBuf {
    let mut r = RESERVED.lock().unwrap_or_else(|e| e.into_inner());
    let t = free_target(dir, stem, |p| r.iter().any(|x| x == p));
    r.push(t.clone());
    t
}

fn release(target: &Path) {
    RESERVED.lock().unwrap_or_else(|e| e.into_inner()).retain(|x| x != target);
}

/// 그 폴더에 새 파일을 만들 수 있는가(시험 파일을 만들어 보고 바로 지운다).
pub(crate) fn dir_writable(dir: &Path) -> bool {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let probe = dir.join(format!(".mdstudio-write-test-{}-{nanos}", std::process::id()));
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(f) => {
            drop(f);
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn start_job(job: Job, done: Option<Done>, window: &mut Window, cx: &mut App) {
    let dir = job.src.parent().map(PathBuf::from).unwrap_or_default();
    let stem = job.src.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "document".into());
    if dir_writable(&dir) {
        let target = reserve_target(&dir, &stem);
        return run_job(job, target, done, window, cx);
    }
    // 쓸 수 없는 폴더(읽기 전용 매체 등): 예전처럼 저장할 자리를 묻는다
    let rx = cx.prompt_for_new_path(&dir, Some(&format!("{stem}.md")));
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        let target = match rx.await {
            Ok(Ok(Some(t))) => Some(t),
            _ => None,
        };
        let _ = handle.update(cx, move |_, window, cx| match target {
            Some(t) => run_job(job, t, done, window, cx),
            None => finish(&done, false, window, cx),
        });
    })
    .detach();
}

fn run_job(job: Job, target: PathBuf, done: Option<Done>, window: &mut Window, cx: &mut App) {
    match job.how {
        How::App(bytes) => convert_in(bytes, target, String::new(), done, window, cx),
        How::Pandoc(exe) => pandoc_in(exe, job.src, target, done, window, cx),
    }
}

fn pick_source(window: &mut Window, cx: &mut App) {
    let mut filters = vec![FileTypeFilter { name: t!("mdmedia.hwp.filter").into(), extensions: ["hwpx", "hwp", "docx", "xlsx", "xls", "ods", "pdf"].into_iter().map(Into::into).collect() }];
    // 8차 F: Pandoc 이 있으면 그 갈래(원본 IMPORTS 22개)도 — 없으면 내놓지 않는다(원본과 같다)
    if crate::export::pandoc().is_some() {
        filters.push(FileTypeFilter {
            name: t!("docimp.pandoc_filter").into(),
            extensions: md_studio_export::pandoc::IMPORTS.iter().filter(|(e, _)| *e != "docx").map(|(e, _)| (*e).into()).collect(),
        });
    }
    filters.push(FileTypeFilter { name: t!("ins.image.filter_all").into(), extensions: Vec::new() });
    let rx = cx.prompt_for_paths_filtered(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None }, filters);
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(paths))) = rx.await else { return };
        let Some(src) = paths.into_iter().next() else { return };
        let _ = handle.update(cx, |_, window, cx| start(src, window, cx));
    })
    .detach();
}

/// 파일을 들여온다(파일 열기·끌어 놓기에서도 부를 수 있다).
pub(crate) fn start(src: PathBuf, window: &mut Window, cx: &mut App) {
    let bytes = match std::fs::read(&src) {
        Ok(b) => b,
        Err(e) => return notify(window, cx, Notification::error(t!("mdmedia.hwp.read_failed", message = e.to_string()))),
    };
    // 앱 변환기가 모르는 갈래는 Pandoc 으로(8차 F, 원본 DocumentService 「아래한글과 Pandoc 이 한 길」)
    let pandoc = match doc_import::sniff(&bytes) {
        DocKind::Unknown => match (md_studio_export::pandoc::reader_for(&src), crate::export::pandoc()) {
            (Some(_), Some(exe)) => Some(exe),
            (Some(_), None) => return notify(window, cx, Notification::error(t!("docimp.need_pandoc"))),
            _ => return notify(window, cx, Notification::error(t!("docimp.unknown"))),
        },
        _ => None,
    };
    // 저장 위치를 먼저 묻는다 — 들여온 것은 새 파일
    let dir = src.parent().map(PathBuf::from).unwrap_or_default();
    let name = format!("{}.md", src.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "document".into()));
    let rx = cx.prompt_for_new_path(&dir, Some(&name));
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(target))) = rx.await else { return };
        let _ = handle.update(cx, |_, window, cx| match pandoc {
            Some(exe) => convert_pandoc(exe, src, target, window, cx),
            None => convert(bytes, target, String::new(), window, cx),
        });
    })
    .detach();
}

/// 들여오기 실패 까닭 — 암호 PDF 는 암호를 물어 다시 한다(10차, 원본 `MdKordocImport` `ALocked`).
enum Fail {
    Locked,
    Other(String),
}

pub(crate) fn convert(bytes: Vec<u8>, target: PathBuf, password: String, window: &mut Window, cx: &mut App) {
    convert_in(bytes, target, password, None, window, cx)
}

/// 실패 알림(묶음이면 어느 파일인지 함께).
fn fail_note(target: &Path, message: String, batch: bool) -> Notification {
    if batch {
        let name = target.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        Notification::error(t!("mdmedia.hwp.failed_file", name = name, message = message))
    } else {
        Notification::error(t!("mdmedia.hwp.failed", message = message))
    }
}

/// 그림 상한(`md_studio_export::import_limits`)을 넘어 건너뛴 그림 알림 글. 건너뛴 것이 없으면 `None`.
pub(crate) fn skipped_note(target: &Path, skipped: usize) -> Option<String> {
    use md_studio_export::import_limits::{MAX_IMAGE_BYTES, MAX_IMAGES, MAX_TOTAL_BYTES};
    (skipped > 0).then(|| {
        let name = target.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        t!(
            "mdmedia.hwp.images_skipped",
            name = name,
            count = skipped as i64,
            max = MAX_IMAGES as i64,
            image_mb = (MAX_IMAGE_BYTES >> 20) as i64,
            total_mb = (MAX_TOTAL_BYTES >> 20) as i64
        )
    })
}

fn finish(done: &Option<Done>, ok: bool, window: &mut Window, cx: &mut App) {
    if let Some(d) = done {
        d(ok, window, cx);
    }
}

fn convert_in(bytes: Vec<u8>, target: PathBuf, password: String, done: Option<Done>, window: &mut Window, cx: &mut App) {
    let open = AreaHandle::get(cx).is_some_and(|a| a.read(cx).tabs().iter().any(|t| t.read(cx).path().is_some_and(|p| p == target)));
    if open {
        release(&target);
        notify(window, cx, Notification::warning(t!("mdmedia.hwp.tab_open", name = target.display().to_string())));
        return finish(&done, false, window, cx);
    }
    let name = target.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let assets = target.with_file_name(format!("{name}.assets"));
    let prefix = format!("{name}.assets/");
    let batch = done.is_some();
    if !batch {
        notify(window, cx, Notification::info(t!("mdmedia.hwp.converting")));
    }
    let out = target.clone();
    // 암호를 물어 다시 해 볼 갈래: 원본 kordoc 이 암호를 받던 PDF·HWP 5·HWP 3.0(13차)·HWPX(DOCX·엑셀 암호는 원본도 풀지 않았다)
    let askable = matches!(doc_import::sniff(&bytes), DocKind::Pdf | DocKind::Hwp | DocKind::Hwp3 | DocKind::Hwpx);
    let retry_bytes = askable.then(|| bytes.clone());
    let had_password = !password.is_empty();
    let task = cx.background_spawn(async move {
        // 파서(와 그 아래 zip·cfb·시트 크레이트)가 깨진 파일에서 패닉해도 앱이 죽지 않게 가둔다 — 전에는 PDF 만 가뒀다
        let parsed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| doc_import::to_markdown_with_password(&bytes, Some(&assets), &prefix, &password)))
            .unwrap_or_else(|_| Err(DocError::Open("the file could not be read (parser failure)".into())));
        let (_, r) = parsed.map_err(|e| match e {
            DocError::Locked if askable => Fail::Locked,
            DocError::Locked => Fail::Other(t!("docimp.locked")),
            DocError::Distribution => Fail::Other(t!("docimp.distribution")),
            DocError::TooLarge => Fail::Other(t!("docimp.too_large")),
            DocError::NoText => Fail::Other(t!("docimp.no_text")),
            e => Fail::Other(e.to_string()),
        })?;
        lumi_atomic::atomic_write(&out, r.markdown.as_bytes()).map_err(|e| Fail::Other(e.to_string()))?;
        Ok::<(usize, usize), Fail>((r.images, r.skipped_images))
    });
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            let _ = cx.update(|window, cx| match result {
                Ok((images, skipped)) => {
                    release(&target);
                    if let Some(area) = AreaHandle::get(cx) {
                        area.update(cx, |a, cx| a.open_paths(vec![target.clone()], window, cx));
                    }
                    if !batch {
                        let msg = if images > 0 {
                            t!("mdmedia.hwp.done_images", count = images as i64, folder = format!("{name}.assets"))
                        } else {
                            t!("mdmedia.hwp.done")
                        };
                        notify(window, cx, Notification::success(msg));
                    }
                    // 그림 상한을 넘어 건너뛴 그림 — 묶음이어도 파일마다 알린다
                    if let Some(msg) = skipped_note(&target, skipped) {
                        notify(window, cx, Notification::warning(msg));
                    }
                    finish(&done, true, window, cx);
                }
                Err(Fail::Locked) => match retry_bytes {
                    // 자리는 암호를 다시 묻는 동안에도 쥐고 있는다(취소하면 놓는다)
                    Some(b) => ask_password(b, target.clone(), had_password, done.clone(), window, cx),
                    None => {
                        release(&target);
                        notify(window, cx, fail_note(&target, t!("docimp.locked"), batch));
                        finish(&done, false, window, cx);
                    }
                },
                Err(Fail::Other(e)) => {
                    release(&target);
                    notify(window, cx, fail_note(&target, e, batch));
                    finish(&done, false, window, cx);
                }
            });
        })
        .detach();
}

/// 시험이 암호 묻기 창의 입력란을 잡는다.
#[cfg(test)]
pub(crate) struct PasswordInput(pub Entity<gpui_kit::component::input::InputState>, pub std::rc::Rc<dyn Fn(&mut Window, &mut App) -> bool>);
#[cfg(test)]
impl Global for PasswordInput {}

/// 암호 문서(PDF·HWP 5·HWP 3.0·HWPX): 열기 암호를 묻고 같은 파일로 다시 들여온다. 틀렸으면 그 사실을 알리고 다시 묻는다. 암호는 메모리에서만 쓴다.
fn ask_password(bytes: Vec<u8>, target: PathBuf, wrong: bool, done: Option<Done>, window: &mut Window, cx: &mut App) {
    use gpui_kit::component::Sizable as _;
    use gpui_kit::component::input::{Input, InputState};
    use lumi_shell::dialog_kit::{self, DialogWidth, LabelWidth};
    let input = cx.new(|cx| InputState::new(window, cx).masked(true));
    let first = input.read(cx).focus_handle(cx);
    let go = {
        let (input, target, done) = (input.clone(), target.clone(), done.clone());
        std::rc::Rc::new(move |window: &mut Window, cx: &mut App| {
            let pw = input.read(cx).value().to_string();
            if pw.is_empty() {
                return false;
            }
            convert_in(bytes.clone(), target.clone(), pw, done.clone(), window, cx);
            true
        })
    };
    #[cfg(test)]
    cx.set_global(PasswordInput(input.clone(), go.clone()));
    let submit_go = go.clone();
    // 취소 = 이 파일은 열지 않는다(묶음이면 다음 파일로)
    let form = dialog_kit::form_dialog("HelpExport", || t!("docimp.pw.title").into())
        .width(DialogWidth::S)
        .initial_focus(first)
        .on_submit(move |window, cx| submit_go(window, cx))
        .on_cancel(move |window, cx| {
            release(&target);
            finish(&done, false, window, cx);
        });
    let submit = form.submitter();
    form.open(window, cx, move |d, _, cx| {
        let mut body = gpui_kit::component::v_flex().gap(dialog_kit::row_gap(cx)).child(dialog_kit::hint_text(t!("docimp.pw.body"), cx));
        if wrong {
            body = body.child(dialog_kit::error_text(t!("docimp.pw.wrong"), cx));
        }
        d.child(
            body.child(dialog_kit::field_row(t!("docimp.pw.label"), LabelWidth::Short, Input::new(&input).small(), cx))
                .child(dialog_kit::button_row(cx).ok(submit.button("docimp-pw-open", t!("common.ok"))).cancel(dialog_kit::cancel_button("docimp-pw-cancel"))),
        )
    });
}

/// Pandoc 들여오기(8차 F): `pandoc -f <갈래> -t gfm+tex_math_dollars --wrap=none --extract-media <이름>.assets`. 그림 수는 폴더 파일 수.
fn convert_pandoc(exe: PathBuf, src: PathBuf, target: PathBuf, window: &mut Window, cx: &mut App) {
    pandoc_in(exe, src, target, None, window, cx)
}

fn pandoc_in(exe: PathBuf, src: PathBuf, target: PathBuf, done: Option<Done>, window: &mut Window, cx: &mut App) {
    let open = AreaHandle::get(cx).is_some_and(|a| a.read(cx).tabs().iter().any(|t| t.read(cx).path().is_some_and(|p| p == target)));
    if open {
        release(&target);
        notify(window, cx, Notification::warning(t!("mdmedia.hwp.tab_open", name = target.display().to_string())));
        return finish(&done, false, window, cx);
    }
    let name = target.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let media = format!("{name}.assets");
    let batch = done.is_some();
    if !batch {
        notify(window, cx, Notification::info(t!("mdmedia.hwp.converting")));
    }
    let out = target.clone();
    let media_dir = target.with_file_name(&media);
    let task = cx.background_spawn(async move {
        md_studio_export::pandoc::import(&exe, &src, &out, Some(&media)).map_err(|e| t!("docimp.pandoc_failed", message = crate::export::pandoc_error(&e)))?;
        Ok::<usize, String>(walk_count(&media_dir))
    });
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            let _ = cx.update(|window, cx| {
                release(&target);
                match result {
                    Ok(images) => {
                        if let Some(area) = AreaHandle::get(cx) {
                            area.update(cx, |a, cx| a.open_paths(vec![target.clone()], window, cx));
                        }
                        if !batch {
                            let msg = if images > 0 { t!("mdmedia.hwp.done_images", count = images as i64, folder = format!("{name}.assets")) } else { t!("mdmedia.hwp.done") };
                            notify(window, cx, Notification::success(msg));
                        }
                        finish(&done, true, window, cx);
                    }
                    Err(e) => {
                        notify(window, cx, fail_note(&target, e, batch));
                        finish(&done, false, window, cx);
                    }
                }
            });
        })
        .detach();
}

fn walk_count(dir: &std::path::Path) -> usize {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    rd.flatten().map(|e| if e.path().is_dir() { walk_count(&e.path()) } else { 1 }).sum()
}
