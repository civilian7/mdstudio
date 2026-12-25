//! 복구 사본(2026-11-11, 적대적 검토 뒤): 저장하지 않은 문서의 글을 데이터 폴더 `recovery/` 에 주기적으로 적어 두고, 다음에
//! 시작할 때 남아 있으면 되살린다.
//!
//! 왜: Windows 종료·로그오프(포크 GPUI 는 `WM_QUERYENDSESSION` 을 묻지 않고 받아들인다)·크래시·전원 끊김 때는 종료 가드가 돌지
//! 않는다. 자동 저장은 기본이 꺼짐이고 이름 없는 새 문서는 자동 저장 대상도 아니다 — 그때 쓰던 글이 통째로 사라졌다.
//!
//! - **적기**: 감시 틱(`area/files.rs`, 1.5초)마다 본다(모달 창이 떠 있어도). 수정된 탭의 글 판이 마지막으로 적은 것과 다르고 그 탭을
//!   적은 지 [`WRITE_EVERY`] 가 지났으면 배경 스레드에서 원자적으로 쓴다(`<pid>-<실행 시작 시각>-<탭 번호>.mdr`). 「적었다」는 **쓰기가 성공한 뒤에**
//!   기록한다(2026-11-15, docs/94 L2 — 전에는 쓰기 전에 기록해서, 쓰기가 실패해도 글이 다시 바뀔 때까지 사본이 없었다). 실패하면
//!   [`WRITE_EVERY`] 뒤에 다시 쓴다. 봉인 수단(키)이 없어 못 쓰는 것은 실행 중 한 번 알린다.
//! - **지우기**: 탭이 저장됐거나(수정 표시 없음) 닫혔으면 그 파일을 지운다. 정상 종료(종료 가드 통과)는 **이 실행이 적은 것만**
//!   지운다 — 그때 남은 문서는 모두 저장했거나 사용자가 버린 것이다.
//! - **되살리기**: 시작할 때(세션 복원·인수로 받은 파일을 연 뒤) **끝난 실행이 남긴** 파일을 읽는다. 같은 경로의 탭이 열려 있으면
//!   그 탭의 글을 갈아 끼우고(수정됨으로 보인다 — 디스크 파일은 건드리지 않는다), 아니면 새 문서로 연다. 읽은 파일은 **지우지 않고
//!   이 실행의 사본으로 넘겨받는다**(이름을 이 실행의 것으로 바꾼다 — 2026-11-15 검토 4). 그 탭의 새 사본 쓰기가 성공한 뒤에야,
//!   또는 그 탭을 저장하거나 닫은 뒤에야 지운다. 전에는 되살리자마자 지워서, 문서 내용 때문에 죽는 크래시가 재시작 직후 되풀이되면
//!   (새 사본이 적히기 전에 죽는다) 글이 어디에도 남지 않았다. 봉인 수단을 못 얻은 실행은 새 사본을 못 쓰므로 옛 사본이 그대로 남는다.
//! - **「내 것」 가리기**(2026-11-15 검토 5): 이 실행의 사본은 이름 머리(`<pid>-<실행 시작 시각>-`)로 가린다. 전에는 pid 만 보아서,
//!   죽은 실행과 같은 pid 를 다시 받은 실행이 그 사본을 「내 것」으로 보고 되살리지 않다가 정상 종료 때 지웠다. 옛 이름 형식
//!   (`<pid>-<탭>.mdr`·`.json`)의 사본도 계속 읽는다.
//! - **풀지 못한 사본**(검토 8): 읽지 못한 사본은 손으로 꺼내 볼 수 있게 남기되, [`UNREADABLE_KEEP`] 이 지나면 지운다(전에는 영영 쌓였다).
//! - **실행 가리기**(2026-11-13 재검토): 폴더는 여러 실행이 함께 쓴다(단일 실행을 끄거나 넘기기에 실패하면 둘이 뜬다). 실행마다
//!   `<pid>.lock` 을 OS 잠금으로 쥐고 있고(죽으면 저절로 풀린다), 다른 실행은 잠금이 살아 있는 pid 의 사본을 읽지도 지우지도 않는다.
//!   전에는 정상 종료가 폴더를 통째로 비우고 시작이 남의 사본까지 가져가서, 살아 있는 다른 실행의 사본이 사라졌다.
//! - **봉인**(2026-11-15, docs/93): 사본은 암호문으로만 쓴다(`<pid>-<탭>.mdr`, [`seal`] — Windows DPAPI 사용자 범위,
//!   macOS·Linux 는 OS 키 저장소의 무작위 키 + ChaCha20-Poly1305). 키를 못 얻으면 **쓰지 않는다**(평문 폴백 없음). 옛 판의
//!   평문 `.json` 사본은 읽어서 되살리고 지운다 — 되살린 탭은 수정됨이라 다음 틱이 암호문으로 다시 적는다. 폴더는
//!   데이터 폴더(Windows `%LOCALAPPDATA%` — 상속 ACL 이 본인·SYSTEM·Administrators 뿐) 아래이고, 유닉스는 0700 으로 만든다.

pub(crate) mod seal;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui_kit::*;
use serde::{Deserialize, Serialize};

use crate::area::DocArea;

/// 사본 확장자(봉인된 사본).
const EXT: &str = "mdr";
/// 옛 판(2026-11-15 전)의 평문 사본 확장자 — 읽기·지우기만.
const LEGACY_EXT: &str = "json";

/// 복구 사본 파일인가(봉인·옛 평문).
fn is_copy(f: &Path) -> bool {
    f.extension().is_some_and(|e| e == EXT || e == LEGACY_EXT)
}

/// 복구 폴더를 만든다. 유닉스는 본인만(0700) — Windows 는 데이터 폴더의 상속 ACL(본인·SYSTEM·Administrators)을 따른다.
fn ensure_dir(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
}

/// 사본 하나를 봉인해 원자적으로 쓴다. 봉인 수단이 없거나 봉인에 실패하면 **쓰지 않는다**(평문 폴백 없음). 썼나.
///
/// 큰 복사본을 겹치지 않게(2026-11-18, 100 MB 문서): 글은 로프에서 JSON 으로 바로 흘려 적고(글 전체 문자열을 따로 만들지 않는다),
/// JSON 버퍼는 처음부터 글 크기로 잡고(두 배씩 늘리며 옮기지 않는다), 봉인은 평문을 넘겨받아 암호문이 나오면 바로 놓는다.
fn write_copy(sealer: Option<&seal::Sealer>, file: &Path, path: Option<&str>, title: &str, text: &gpui_kit::component::input::Rope) -> bool {
    let Some(sealer) = sealer else { return false };
    // 줄바꿈·따옴표는 두 바이트로 적힌다 — 그만큼 여유를 둔다(모자라면 늘어날 뿐이다)
    let mut json = Vec::with_capacity(text.len() + text.len() / 8 + 256);
    if serde_json::to_writer(&mut json, &SavedRef { path, title, text: RopeText(text) }).is_err() {
        return false;
    }
    let Some(bytes) = seal::seal_owned(sealer, json) else {
        log::warn!("복구 사본을 봉인하지 못해 쓰지 않음 {}", file.display());
        return false;
    };
    match lumi_atomic::atomic_write(file, &bytes) {
        Ok(()) => true,
        Err(e) => {
            log::warn!("복구 사본을 쓰지 못함 {}: {e}", file.display());
            false
        }
    }
}

/// 사본 하나를 읽는다([`decode`]).
#[cfg(test)]
fn read_copy(sealer: Option<&seal::Sealer>, file: &Path) -> Option<Saved> {
    decode(sealer, &std::fs::read(file).ok()?)
}

/// 읽은 사본 바이트를 푼다(봉인된 것은 풀고, 옛 평문은 그대로). 풀 수 없거나 형식이 다르면 `None`.
fn decode(sealer: Option<&seal::Sealer>, bytes: &[u8]) -> Option<Saved> {
    let plain = seal::open_with(sealer, bytes)?;
    serde_json::from_slice(&plain).ok()
}

/// 같은 탭을 다시 적기까지의 최소 간격.
const WRITE_EVERY: Duration = Duration::from_secs(10);

/// 풀지 못한 사본(키가 바뀐 봉인 사본·깨진 파일)을 남겨 두는 기간. 지나면 되살리기가 지운다.
const UNREADABLE_KEEP: Duration = Duration::from_secs(30 * 86_400);

/// 이 실행의 사본 이름 머리 `<pid>-<실행 시작 시각(나노초, 16진)>-`. pid 는 다시 쓰이므로 시작 시각까지 붙여야 「이 실행이 적은 것」이다.
fn run_prefix() -> &'static str {
    static PREFIX: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    PREFIX.get_or_init(|| {
        let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        format!("{}-{started:x}-", std::process::id())
    })
}

/// 이 실행이 적은(또는 넘겨받은) 사본인가.
fn is_mine(file: &Path) -> bool {
    file.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(run_prefix()))
}

/// 이 실행의 사본 파일 이름.
fn copy_name(tab: u64, ext: &str) -> String {
    format!("{}{tab}.{ext}", run_prefix())
}

/// 마지막으로 쓰인 지 `age` 가 넘은 파일인가(시각을 못 읽으면 아니다 — 지우지 않는 쪽).
fn older_than(file: &Path, age: Duration) -> bool {
    std::fs::metadata(file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d > age)
}

/// 복구 사본 하나.
#[derive(Serialize, Deserialize)]
struct Saved {
    /// 문서 파일(이름 없는 새 문서는 없음).
    path: Option<String>,
    title: String,
    text: String,
}

/// [`Saved`] 의 쓰기 판(같은 JSON — 필드 이름·순서가 같다, 시험이 지킨다): 글을 로프에서 바로 적는다.
#[derive(Serialize)]
struct SavedRef<'a> {
    path: Option<&'a str>,
    title: &'a str,
    text: RopeText<'a>,
}

/// 로프를 JSON 문자열 하나로 적는다(조각마다 이스케이프해 흘려 쓴다 — `collect_str`).
struct RopeText<'a>(&'a gpui_kit::component::input::Rope);

impl Serialize for RopeText<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl std::fmt::Display for RopeText<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.chunks().try_for_each(|chunk| f.write_str(chunk))
    }
}

/// 탭 하나의 사본 상태.
struct Entry {
    /// 디스크에 적힌 글 판(아직 한 번도 못 적었으면 `None`).
    rev: Option<u64>,
    file: PathBuf,
    /// 마지막으로 쓰기를 시작한 때.
    at: Instant,
    /// 배경에서 쓰는 중(끝날 때까지 같은 탭을 또 쓰지 않는다).
    busy: bool,
    /// 이 탭에 되살린 지난 실행의 사본들 — 이 탭의 새 사본이 적히기 전까지 디스크에 남겨 둔다([`adopt`]).
    adopted: Vec<PathBuf>,
    /// 되살린 글을 편집기에 실은 뒤의 글 판. 이 판 이후의 글을 적은 쓰기가 성공해야 `adopted` 를 지운다.
    adopt_rev: u64,
}

/// 이 탭을 지금 적어야 하나: 처음이면 바로, 쓰는 중이면 아니고, 적힌 판과 다르면(또는 지난 쓰기가 실패했으면) 간격이 지난 뒤.
fn due(e: Option<&Entry>, rev: u64, now: Instant) -> bool {
    match e {
        None => true,
        Some(e) if e.busy => false,
        Some(e) => e.rev != Some(rev) && now.duration_since(e.at) >= WRITE_EVERY,
    }
}

/// 배경 쓰기 하나가 끝났다: 성공했을 때만 「적었다」를 기록한다. 돌려주는 값 = 지워야 할 파일:
/// - 그사이 탭이 저장됐거나 닫혀 항목이 사라졌는데 쓰기가 성공했다 — 남기면 다음 시작 때 이미 저장한 문서가 「복구」된다.
/// - 되살린 지난 실행의 사본(`adopted`) — 되살린 글(또는 그 뒤의 글)을 적은 새 사본이 디스크에 놓였으니 이제 필요 없다.
fn settle<K: std::hash::Hash + Eq>(written: &mut HashMap<K, Entry>, id: &K, rev: u64, at: Instant, file: PathBuf, ok: bool) -> Vec<PathBuf> {
    match written.get_mut(id) {
        // 같은 시도일 때만(항목이 지워졌다 다시 생겼으면 그 새 시도의 것이 아니다)
        Some(e) if e.at == at => {
            e.busy = false;
            if ok {
                e.rev = Some(rev);
                if rev >= e.adopt_rev {
                    return std::mem::take(&mut e.adopted);
                }
            }
            Vec::new()
        }
        Some(_) => Vec::new(),
        None if ok => vec![file],
        None => Vec::new(),
    }
}

#[derive(Default)]
struct State {
    /// 탭 → 사본 상태.
    written: HashMap<EntityId, Entry>,
    /// 닫혔나(정상 종료로 폴더를 비웠다). 배경에서 쓰는 쪽과 비우는 쪽이 이 잠금을 함께 잡는다 — 비운 뒤에 늦게 끝난 쓰기가
    /// 파일을 되살리면, 사용자가 버린 문서가 다음 시작 때 돌아온다.
    closed: std::sync::Arc<std::sync::Mutex<bool>>,
    /// 이 실행의 `<pid>.lock`(쥐고 있는 동안 다른 실행이 이 실행의 사본을 건드리지 않는다).
    lock: Option<std::fs::File>,
}
impl Global for State {}

fn lock_path(dir: &Path, pid: u32) -> PathBuf {
    dir.join(format!("{pid}.lock"))
}

/// 사본 파일 이름(`<pid>-<실행 시작 시각>-<탭>.mdr`, 옛 형식 `<pid>-<탭>.mdr`·`.json`)의 pid.
fn pid_of(file: &Path) -> Option<u32> {
    file.file_stem()?.to_str()?.split('-').next()?.parse().ok()
}

/// 그 pid 의 실행이 살아 있나: 잠금 파일을 쥘 수 없으면 살아 있다. 잠금 파일이 없으면(옛 판이 남긴 사본) 끝난 실행으로 본다.
fn owner_alive(dir: &Path, pid: u32) -> bool {
    let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open(lock_path(dir, pid)) else { return false };
    match f.try_lock() {
        Ok(()) => {
            let _ = f.unlock();
            false
        }
        Err(std::fs::TryLockError::WouldBlock) => true,
        // 잠금을 지원하지 않는 파일 시스템: 지우지 않는 쪽이 안전하다
        Err(std::fs::TryLockError::Error(_)) => true,
    }
}

/// 이 실행의 잠금을 쥔다(처음 사본을 적기 전에 한 번).
fn hold_lock(dir: &Path, cx: &mut App) {
    if cx.default_global::<State>().lock.is_some() {
        return;
    }
    ensure_dir(dir);
    let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(lock_path(dir, std::process::id())) else { return };
    if f.try_lock().is_ok() {
        cx.default_global::<State>().lock = Some(f);
    }
}

fn dir() -> Option<PathBuf> {
    crate::data_dir().map(|d| d.join("recovery"))
}

/// 감시 틱에서 부른다: 수정된 탭의 글을 적고, 저장됐거나 닫힌 탭의 사본을 지운다.
pub(crate) fn tick(area: &Entity<DocArea>, cx: &mut App) {
    let Some(dir) = dir() else { return };
    let gate = cx.default_global::<State>().closed.clone();
    // 배경 쓰기가 쓰는 동안 이 자물쇠를 쥐고 있다 — 화면 스레드에서 기다리면 큰 글(100 MB)을 쓰는 5초 내내 창이 멎는다
    // (2026-11-18 측정). 잠겨 있으면 쓰는 중이라는 뜻이고(닫히는 중이면 `clear` 가 쥔다 — 그때는 다음 틱이 닫힘을 본다) 기다리지 않는다
    match gate.try_lock() {
        Ok(c) if *c => return,
        Err(std::sync::TryLockError::WouldBlock) => return,
        _ => {}
    }
    let mut live: Vec<(EntityId, u64, Option<String>, String, Entity<gpui_kit::component::input::EditorState>)> = Vec::new();
    for t in area.read(cx).tabs() {
        let tab = t.read(cx);
        if tab.is_dirty() {
            live.push((t.entity_id(), tab.editor().read(cx).text_revision(), tab.user_path().map(|p| p.display().to_string()), tab.title(), tab.editor().clone()));
        }
    }
    let now = Instant::now();
    // 글은 Rope 복제(복사 없음)로 넘기고 글로 펴기는 배경에서 — 큰 글을 UI 스레드에서 통째로 펴면 적을 때마다 화면이 멈춘다
    // (41 MB 에서 수십 ms, 2026-11-12)
    let mut jobs: Vec<(EntityId, u64, PathBuf, Option<String>, String, gpui_kit::component::input::Rope)> = Vec::new();
    let mut gone: Vec<PathBuf> = Vec::new();
    {
        let texts: Vec<Option<gpui_kit::component::input::Rope>> = live
            .iter()
            .map(|(id, rev, ..)| due(cx.try_global::<State>().and_then(|s| s.written.get(id)), *rev, now).then_some(()))
            .zip(live.iter())
            .map(|(due, (.., editor))| due.map(|()| editor.read(cx).text().clone()))
            .collect();
        let st = cx.default_global::<State>();
        for ((id, rev, path, title, _), text) in live.iter().zip(texts) {
            let Some(text) = text else { continue };
            let file = st.written.get(id).map(|w| w.file.clone()).unwrap_or_else(|| dir.join(copy_name(id.as_u64(), EXT)));
            // 「적었다」(`rev`)는 쓰기가 성공한 뒤에 기록한다 — 여기서는 쓰는 중이라는 것과 시작한 때만
            let e = st.written.entry(*id).or_insert_with(|| Entry { rev: None, file: file.clone(), at: now, busy: true, adopted: Vec::new(), adopt_rev: 0 });
            e.at = now;
            e.busy = true;
            jobs.push((*id, *rev, file, path.clone(), title.clone(), text));
        }
        // 저장됐거나 닫힌 탭
        let keep: Vec<EntityId> = live.iter().map(|l| l.0).collect();
        st.written.retain(|id, e| {
            let on = keep.contains(id);
            if !on {
                gone.push(e.file.clone());
                // 되살린 사본도: 그 문서를 저장했거나 사용자가 버렸다
                gone.append(&mut e.adopted);
            }
            on
        });
    }
    if jobs.is_empty() && gone.is_empty() {
        return;
    }
    if !jobs.is_empty() {
        hold_lock(&dir, cx);
    }
    let work = cx.background_spawn(async move {
        let mut done: Vec<(EntityId, u64, PathBuf, bool)> = Vec::new();
        let mut unsealed = false;
        let Ok(closed) = gate.lock() else { return (done, unsealed) };
        if *closed {
            return (done, unsealed);
        }
        // 봉인 수단(키)이 없으면 사본을 쓰지 않는다 — 처음 한 번 정하고 실행 끝까지 둔다(`seal::sealer`)
        let sealer = if jobs.is_empty() { None } else { seal::sealer() };
        unsealed = !jobs.is_empty() && sealer.is_none();
        if sealer.is_some() {
            ensure_dir(&dir);
        }
        for (id, rev, file, path, title, text) in jobs {
            let ok = sealer.is_some() && write_copy(sealer, &file, path.as_deref(), &title, &text);
            done.push((id, rev, file, ok));
        }
        for file in gone {
            let _ = std::fs::remove_file(file);
        }
        (done, unsealed)
    });
    cx.spawn(async move |cx| {
        let (done, unsealed) = work.await;
        let _ = cx.update(|cx| {
            let mut leftover = Vec::new();
            let st = cx.default_global::<State>();
            for (id, rev, file, ok) in done {
                leftover.extend(settle(&mut st.written, &id, rev, now, file, ok));
            }
            if !leftover.is_empty() {
                cx.background_spawn(async move {
                    for f in leftover {
                        let _ = std::fs::remove_file(f);
                    }
                })
                .detach();
            }
            if unsealed {
                warn_unsealed_once(cx);
            }
        });
    })
    .detach();
}

/// 봉인 수단(키)을 얻지 못해 복구 사본을 쓰지 못한다 — 실행 중 한 번만 알린다(전에는 로그에만 남아, 사용자는 복구 사본이 없다는
/// 것을 크래시 뒤에야 알았다).
fn warn_unsealed_once(cx: &mut App) {
    static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    crate::with_window(cx, |window, cx| {
        use gpui_kit::component::WindowExt as _;
        window.push_notification(gpui_kit::component::notification::Notification::warning(lumi_i18n::t!("files.recovery.unsealed")), cx);
    });
}

/// 정상 종료: **이 실행이 적은** 사본(넘겨받은 것 포함)을 지운다(저장했거나 사용자가 버린 문서들이다). 다른 실행의 것은 그대로
/// 둔다 — pid 만 같은 옛 실행의 사본도(이름 머리로 가린다).
pub(crate) fn clear(cx: &mut App) {
    let st = cx.default_global::<State>();
    // 이름을 바꾸지 못해 옛 이름 그대로 넘겨받은 사본
    let adopted: Vec<PathBuf> = st.written.values().flat_map(|e| e.adopted.iter().cloned()).collect();
    st.written.clear();
    let gate = st.closed.clone();
    let lock = st.lock.take();
    let mut closed = gate.lock().unwrap_or_else(|e| e.into_inner());
    *closed = true;
    if let Some(dir) = dir() {
        for f in std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|f| is_copy(f) && is_mine(f)).chain(adopted) {
            let _ = std::fs::remove_file(f);
        }
        drop(lock);
        let _ = std::fs::remove_file(lock_path(&dir, std::process::id()));
    }
}

/// 그 pid 가 적은 사본들.
fn copies_of(dir: &Path, pid: u32) -> Vec<PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|f| is_copy(f) && pid_of(f) == Some(pid)).collect()
}

/// 되살린 사본 `file` 을 그 탭(`tab`)의 것으로 넘겨받는다: 이름을 이 실행의 것으로 바꾸고(다른 실행이 또 되살리지 않게 — 잠금도
/// 쥔다), 그 탭의 새 사본이 적힐 때까지 남겨 둔다. 다음 틱이 곧바로 새 사본을 적도록 항목을 「아직 못 적음」으로 둔다.
/// `rev` = 되살린 글을 실은 뒤의 편집기 글 판.
fn adopt(dir: &Path, file: &Path, tab: EntityId, rev: u64, cx: &mut App) {
    hold_lock(dir, cx);
    let legacy = file.extension().is_some_and(|e| e == LEGACY_EXT);
    let target = dir.join(copy_name(tab.as_u64(), EXT));
    let renamed = dir.join(copy_name(tab.as_u64(), if legacy { LEGACY_EXT } else { EXT }));
    // 이름을 못 바꾸면 옛 이름 그대로 둔다(새 사본이 적히면 지운다)
    let kept = if std::fs::rename(file, &renamed).is_ok() { renamed } else { file.to_path_buf() };
    let now = Instant::now();
    let e = cx.default_global::<State>().written.entry(tab).or_insert_with(|| Entry { rev: None, file: target, at: now, busy: false, adopted: Vec::new(), adopt_rev: 0 });
    e.rev = None;
    e.adopt_rev = rev;
    if !e.busy {
        // 간격을 기다리지 않고 다음 틱에 적는다(쓰는 중이면 그 쓰기가 끝난 뒤 간격대로 — 시도 표시를 건드리지 않는다)
        e.at = now.checked_sub(WRITE_EVERY).unwrap_or(now);
    }
    // 봉인 사본은 이 탭의 사본 자리로 바로 옮겨졌다(다음 쓰기가 그 위에 덮어쓴다) — 따로 지울 것이 없다
    if kept != e.file && !e.adopted.contains(&kept) {
        e.adopted.push(kept);
    }
}

/// 시작할 때: 지난 실행이 남긴 사본을 되살린다. 되살린 문서 수.
pub(crate) fn restore(area: &mut DocArea, window: &mut Window, cx: &mut Context<DocArea>) -> usize {
    let Some(dir) = dir() else { return 0 };
    // 끝난 실행이 남긴 것만: 이 실행의 것(지금 적고 있다 — 이름 머리로 가린다)과 살아 있는 다른 실행의 것은 건드리지 않는다
    let me = std::process::id();
    let mut alive: HashMap<u32, bool> = HashMap::new();
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|f| is_copy(f) && !is_mine(f))
        .filter(|f| match pid_of(f) {
            // pid 는 같은데 이 실행의 이름 머리가 아니다: 같은 pid 를 썼던 **끝난** 실행의 사본이다(pid 재사용) — 되살린다
            Some(pid) if pid == me => true,
            Some(pid) => !*alive.entry(pid).or_insert_with(|| owner_alive(&dir, pid)),
            // 이름 규칙 밖의 파일: 옛 판이 남긴 것으로 보고 읽는다
            None => true,
        })
        .collect();
    files.sort();
    let mut count = 0;
    for f in &files {
        // 읽지 못한 사본은 바로 지우지 않는다(손으로 꺼내 볼 수 있게 남긴다 — 키를 잠시 못 얻은 봉인 사본도 다음 시작에 다시 본다).
        // 다만 영영 쌓이지 않게, 오래된 것([`UNREADABLE_KEEP`])은 지운다.
        // 봉인 수단은 봉인된 사본이 있을 때만 구한다(옛 평문만 있으면 키 저장소를 건드리지 않는다).
        let Ok(bytes) = std::fs::read(f) else { continue };
        let sealer = if seal::is_sealed(&bytes) { seal::sealer() } else { None };
        let Some(saved) = decode(sealer, &bytes) else {
            if older_than(f, UNREADABLE_KEEP) {
                log::warn!("풀지 못한 오래된 복구 사본을 지움 {}", f.display());
                let _ = std::fs::remove_file(f);
            }
            continue;
        };
        // 같은 파일의 탭이 열려 있으면 그 탭에, 아니면 새 문서로
        let open = saved.path.as_ref().and_then(|p| area.tabs().iter().find(|t| t.read(cx).user_path().is_some_and(|q| q.display().to_string().eq_ignore_ascii_case(p))).cloned());
        let tab = match open {
            Some(t) => t,
            None => {
                area.add_new(window, cx);
                let Some(t) = area.active_tab() else { continue };
                t
            }
        };
        let editor = tab.read(cx).editor().clone();
        if editor.read(cx).value().as_ref() != saved.text {
            editor.update(cx, |e, cx| e.replace_all(saved.text.clone(), window, cx));
        }
        count += 1;
        // 지우지 않고 넘겨받는다: 이 탭의 새 사본이 디스크에 적힌 뒤(또는 저장·닫기 뒤)에 지운다
        let rev = editor.read(cx).text_revision();
        adopt(&dir, f, tab.entity_id(), rev, cx);
    }
    for (pid, on) in alive {
        if !on && copies_of(&dir, pid).is_empty() {
            let _ = std::fs::remove_file(lock_path(&dir, pid));
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    fn write_sample(sealer: Option<&seal::Sealer>, file: &Path) -> bool {
        let s = sample();
        write_copy(sealer, file, s.path.as_deref(), &s.title, &gpui_kit::component::input::Rope::from(s.text.as_str()))
    }

    /// 로프에서 바로 적은 JSON 은 글을 문자열로 편 [`Saved`] 의 JSON 과 바이트까지 같다(이스케이프·한글·제어 문자·큰 글·경로 없음).
    #[test]
    fn rope_json_is_the_same_bytes_as_the_string_json() {
        use gpui_kit::component::input::Rope;
        let big = "줄 \"따옴표\" \\ 역슬래시\t탭\r\n\u{1}\u{7f}\u{2028} 😀 끝\n".repeat(20_000);
        for (path, text) in [(Some("C:/글/메모.md".to_string()), "저장 안 한 글\n".to_string()), (None, String::new()), (Some(String::new()), big)] {
            let rope = Rope::from(text.as_str());
            let streamed = serde_json::to_vec(&SavedRef { path: path.as_deref(), title: "제목 \"1\"", text: RopeText(&rope) }).unwrap();
            let plain = serde_json::to_vec(&Saved { path: path.clone(), title: "제목 \"1\"".into(), text: text.clone() }).unwrap();
            assert!(streamed == plain, "JSON 이 다르다({} 바이트 글)", text.len());
            let back: Saved = serde_json::from_slice(&streamed).unwrap();
            assert!(back.path == path && back.text == text);
        }
    }

    fn sample() -> Saved {
        Saved { path: Some("C:/글/메모.md".into()), title: "메모.md".into(), text: "저장 안 한 비밀 글
".into() }
    }

    /// 쓰기 → 읽기 왕복: 디스크에는 머리 붙은 암호문만 있고 평문은 없다.
    #[test]
    fn write_read_round_trip_is_sealed() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join(format!("1-2.{EXT}"));
        let key = seal::Sealer::aead(&[3u8; 32]).unwrap();
        for s in [Some(&key), seal::sealer()] {
            assert!(write_sample(s, &file), "봉인해 쓴다");
            let raw = std::fs::read(&file).unwrap();
            assert!(seal::is_sealed(&raw));
            assert!(!String::from_utf8_lossy(&raw).contains("비밀") && !raw.windows(4).any(|w| w == b"text"), "평문이 디스크에 없다");
            let back = read_copy(s, &file).expect("되읽기");
            assert_eq!((back.path, back.title, back.text), (sample().path, sample().title, sample().text));
        }
        // 다른 키로는 읽지 못한다(복구 때 건너뛰고 파일은 남긴다)
        assert!(write_sample(Some(&key), &file));
        assert!(read_copy(Some(&seal::Sealer::aead(&[4u8; 32]).unwrap()), &file).is_none());
    }

    /// 키가 없으면 쓰지 않는다(평문 폴백 없음).
    #[test]
    fn no_key_writes_nothing() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join(format!("1-2.{EXT}"));
        assert!(!write_sample(None, &file));
        assert!(!file.exists(), "파일을 만들지 않는다");
    }

    /// 「적었다」는 쓰기가 성공한 뒤에만 기록된다(docs/94 L2): 실패한 쓰기는 간격 뒤에 다시 하고, 쓰는 중에는 또 쓰지 않으며,
    /// 그사이 탭이 사라졌는데 쓰기가 성공했으면 그 파일을 지우게 돌려준다.
    #[test]
    fn written_is_recorded_only_after_a_successful_write() {
        let t0 = Instant::now();
        let later = t0 + WRITE_EVERY;
        let file = PathBuf::from("1-1.mdr");
        let mut map: HashMap<u32, Entry> = HashMap::new();
        assert!(due(None, 7, t0), "처음 보는 탭은 바로 적는다");
        map.insert(1, Entry { rev: None, file: file.clone(), at: t0, busy: true, adopted: Vec::new(), adopt_rev: 0 });
        assert!(!due(map.get(&1), 7, later), "쓰는 중에는 또 쓰지 않는다");
        // 실패: 기록하지 않는다 → 간격이 지나면 같은 글 판이라도 다시 쓴다(전에는 글이 바뀔 때까지 사본이 없었다)
        assert!(settle(&mut map, &1, 7, t0, file.clone(), false).is_empty());
        assert!(map[&1].rev.is_none() && !map[&1].busy);
        assert!(!due(map.get(&1), 7, t0 + WRITE_EVERY / 2), "곧바로 되풀이하지는 않는다");
        assert!(due(map.get(&1), 7, later));
        // 성공: 기록 → 같은 글 판은 다시 쓰지 않고, 글이 바뀌면 간격 뒤에 쓴다
        map.get_mut(&1).unwrap().busy = true;
        assert!(settle(&mut map, &1, 7, t0, file.clone(), true).is_empty());
        assert_eq!(map[&1].rev, Some(7));
        assert!(!due(map.get(&1), 7, later + WRITE_EVERY));
        assert!(due(map.get(&1), 8, later));
        // 다른 시도의 결과는 반영하지 않는다
        assert!(settle(&mut map, &1, 9, later, file.clone(), true).is_empty());
        assert_eq!(map[&1].rev, Some(7));
        // 탭이 저장·닫혀 항목이 없는데 쓰기가 성공했다 → 그 파일을 지운다(실패했으면 지울 것이 없다)
        map.clear();
        assert_eq!(settle(&mut map, &1, 7, t0, file.clone(), true), vec![file.clone()]);
        assert!(settle(&mut map, &1, 7, t0, file, false).is_empty());
    }

    /// 되살린 사본(검토 4)은 그 탭의 새 사본 쓰기가 **성공한 뒤에만** 지울 것으로 나온다: 쓰기가 실패하면(봉인 수단 없음 포함) 남고,
    /// 되살리기 전의 글을 적은 쓰기가 성공해도 남는다.
    #[test]
    fn adopted_copy_is_released_only_after_a_newer_write_succeeds() {
        let t0 = Instant::now();
        let (file, old) = (PathBuf::from("9-a-1.mdr"), PathBuf::from("9-a-1.json"));
        let mut map: HashMap<u32, Entry> = HashMap::new();
        map.insert(1, Entry { rev: None, file: file.clone(), at: t0, busy: true, adopted: vec![old.clone()], adopt_rev: 5 });
        assert!(settle(&mut map, &1, 5, t0, file.clone(), false).is_empty(), "쓰기 실패 — 옛 사본을 남긴다");
        assert_eq!(map[&1].adopted, vec![old.clone()]);
        assert!(due(map.get(&1), 5, t0 + WRITE_EVERY), "다시 쓴다");
        map.get_mut(&1).unwrap().busy = true;
        assert!(settle(&mut map, &1, 4, t0, file.clone(), true).is_empty(), "되살리기 전의 글을 적은 쓰기 — 아직 남긴다");
        assert_eq!(map[&1].adopted, vec![old.clone()]);
        map.get_mut(&1).unwrap().busy = true;
        assert_eq!(settle(&mut map, &1, 6, t0, file, true), vec![old], "새 사본이 놓였다 — 이제 지운다");
        assert!(map[&1].adopted.is_empty());
    }

    /// 「내 것」은 이름 머리(pid + 실행 시작 시각)로 가린다(검토 5): pid 만 같은 옛 형식 사본은 내 것이 아니다. 새 이름에서도 pid 는 읽힌다.
    #[test]
    fn own_copies_are_told_by_run_prefix_not_pid() {
        let me = std::process::id();
        let mine = PathBuf::from(copy_name(42, EXT));
        assert!(is_mine(&mine) && is_copy(&mine));
        assert_eq!(pid_of(&mine), Some(me), "새 이름 형식에서도 pid 를 읽는다(잠금 판정)");
        for old in [format!("{me}-42.{EXT}"), format!("{me}-42.{LEGACY_EXT}"), format!("{me}-ffff-42.{EXT}")] {
            assert!(!is_mine(Path::new(&old)), "{old}: 같은 pid 의 다른(끝난) 실행");
            assert_eq!(pid_of(Path::new(&old)), Some(me));
        }
    }

    /// 풀지 못한 사본은 오래된 것만 지운다(검토 8).
    #[test]
    fn only_old_unreadable_copies_are_stale() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join(format!("1-2.{EXT}"));
        std::fs::write(&file, b"MDSRCV garbage").unwrap();
        assert!(!older_than(&file, UNREADABLE_KEEP), "방금 쓴 것");
        let long_ago = std::time::SystemTime::now() - UNREADABLE_KEEP - Duration::from_secs(3600);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(long_ago).unwrap();
        assert!(older_than(&file, UNREADABLE_KEEP));
        assert!(!older_than(&d.path().join("없음.mdr"), UNREADABLE_KEEP), "없는 파일은 지울 것이 없다");
    }

    /// 옛 판 평문 사본(`.json`, 머리 없음)도 복구 사본으로 보고 키 없이 읽는다.
    #[test]
    fn legacy_plain_copy_is_read() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("5-6.json");
        std::fs::write(&file, serde_json::to_vec(&sample()).unwrap()).unwrap();
        assert!(is_copy(&file) && pid_of(&file) == Some(5));
        assert_eq!(read_copy(None, &file).expect("옛 평문").text, sample().text);
        assert_eq!(copies_of(d.path(), 5), vec![file]);
    }
}
