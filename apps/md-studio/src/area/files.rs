//! 탭 영역의 파일 쪽 일(묶음 C): 바깥 변경 감시(원본 `LumiMD.FileWatch`)·자동 저장·세션 저장/복원·
//! 옮긴 경로 따라가기·여러 탭 닫기·모두 저장·고정.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui_kit::component::button::ButtonVariant;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::choice::{Choice, open_choice};
use md_studio_document::DiskStamp;
use md_studio_files::external::{Decision, decide};
use md_studio_files::names;
use md_studio_files::session::{self, Snapshot, TabState};

use super::{AfterOpen, AreaHandle, DocArea, prefs};
use crate::tab::MdTab;

/// 세션 복원이 끝나면 부를 것(되살린 탭이 있었나).
pub type AfterRestore = Box<dyn FnOnce(&mut DocArea, bool, &mut Window, &mut Context<DocArea>)>;

/// 같은 파일을 배경 스레드에서 주기적으로 쓸 때의 차례 지킴(docs/94 속도 9·11 — 세션·북마크 파일). 쓰기를 UI 스레드에서 빼면
/// 늦게 끝난 옛 쓰기가 새 것을 덮을 수 있다: 쓸 때마다 번호를 받고([`next`]), 그 파일에 더 새 번호가 이미 쓰였으면 건너뛴다.
/// 종료 때의 동기 쓰기도 같은 문을 거친다(그 뒤에 끝난 배경 쓰기가 덮지 않게).
pub(crate) mod ordered_write {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{LazyLock, Mutex};

    static WRITTEN: LazyLock<Mutex<HashMap<PathBuf, u64>>> = LazyLock::new(Default::default);
    static SEQ: AtomicU64 = AtomicU64::new(0);

    /// 쓰기 번호(요청한 차례 — UI 스레드에서 받는다).
    pub(crate) fn next() -> u64 {
        SEQ.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// `path` 에 `write` 를 돌린다 — 더 새 번호가 이미 쓰였으면 돌리지 않는다(`Ok(false)`). 어느 스레드에서나.
    pub(crate) fn run(path: &Path, seq: u64, write: impl FnOnce() -> std::io::Result<()>) -> std::io::Result<bool> {
        let mut written = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
        if written.get(path).is_some_and(|last| seq < *last) {
            return Ok(false);
        }
        write()?;
        written.insert(path.to_path_buf(), seq);
        Ok(true)
    }
}

fn next_session_seq() -> u64 {
    ordered_write::next()
}

/// 세션을 쓴다 — 더 새 것이 이미 쓰였으면 건너뛴다. 어느 스레드에서나.
fn write_session(path: &Path, snap: &Snapshot, seq: u64) {
    if let Err(e) = ordered_write::run(path, seq, || session::save_session(path, snap)) {
        log::warn!("세션 저장 실패: {e}");
    }
}

#[cfg(test)]
mod ordered_write_tests {
    use core::prelude::v1::test;

    use super::ordered_write;

    /// 늦게 끝난 옛 쓰기는 새 것을 덮지 않는다. 파일마다 따로 센다.
    #[test]
    fn stale_writes_are_skipped_per_file() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (t.path().join("a.json"), t.path().join("b.json"));
        let (old, new) = (ordered_write::next(), ordered_write::next());
        assert!(ordered_write::run(&a, new, || std::fs::write(&a, "new")).unwrap());
        assert!(!ordered_write::run(&a, old, || std::fs::write(&a, "old")).unwrap(), "옛 번호는 쓰지 않는다");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "new");
        assert!(ordered_write::run(&b, old, || std::fs::write(&b, "old")).unwrap(), "다른 파일은 따로");
        // 실패한 쓰기는 번호를 올리지 않는다
        let c = t.path().join("c.json");
        assert!(ordered_write::run(&c, new, || Err(std::io::Error::other("x"))).is_err());
        assert!(ordered_write::run(&c, old, || std::fs::write(&c, "old")).unwrap());
    }
}

/// 표식을 다시 보는 간격(원본 1.5초).
const TICK: Duration = Duration::from_millis(1500);

/// 여러 탭 닫기의 범위.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseWhich {
    Others,
    Right,
    All,
    Saved,
}

/// 감시 타이머(앱이 쥔다).
struct Ticker(#[allow(dead_code)] Task<()>);
impl Global for Ticker {}

/// 세션 파일 경로(데이터 폴더).
pub fn session_path() -> Option<PathBuf> {
    crate::data_dir().map(|d| d.join(session::SESSION_FILE))
}

fn info(window: &mut Window, cx: &mut App, msg: String) {
    window.push_notification(Notification::info(msg), cx);
}

fn warn(window: &mut Window, cx: &mut App, msg: String) {
    window.push_notification(Notification::warning(msg), cx);
}

impl DocArea {
    /// 열린 탭들(앞에서부터).
    pub fn tab_entities(&self) -> &[Entity<MdTab>] {
        &self.tabs
    }

    pub fn selected_index(&self) -> usize {
        self.selected
    }

    /// `old` 가 `new` 로 옮겨졌다: 그 아래 열린 탭의 경로가 따라간다(묶음 문서는 묶음 경로도 — `MdTab::follow_move`).
    pub fn follow_move(&mut self, old: &Path, new: &Path, _window: &mut Window, cx: &mut Context<Self>) {
        for t in self.tabs.clone() {
            t.update(cx, |t, cx| t.follow_move(old, new, cx));
        }
        cx.notify();
    }

    /// `path`(와 그 아래)를 지웠다: 수정하지 않은 탭은 닫는다. 수정한 탭은 남긴다(감시가 「사라졌다」를 알린다).
    pub fn close_clean_under(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let doomed: Vec<Entity<MdTab>> = self
            .tabs
            .iter()
            .filter(|t| {
                let t = t.read(cx);
                !t.is_dirty() && t.path().is_some_and(|p| names::is_under(p, path))
            })
            .cloned()
            .collect();
        for t in doomed {
            self.remove(&t, window, cx);
        }
    }

    /// 탭을 고른 뒤: 배경에서 바뀐 문서면 지금 묻는다(원본 `CheckActiveTab`).
    pub(super) fn after_select(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(t) = self.active().filter(|t| t.read(cx).files.external_pending) {
            let t = t.clone();
            cx.defer_in(window, move |_, window, cx| handle_external(&t, true, window, cx));
        }
    }

    /// 열린 상태 한 벌(세션·작업 영역).
    pub fn snapshot(&self, cx: &App) -> Snapshot {
        let view = if self.show_preview { "split" } else { "source" };
        let tabs = self
            .tabs
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                let tab = t.read(cx);
                let path = tab.user_path()?.display().to_string();
                Some(TabState {
                    path,
                    caret: tab.caret(cx),
                    view: view.into(),
                    active: i == self.selected,
                    pinned: tab.files.pinned,
                    outline_folds: tab.files.outline_folds.iter().cloned().collect(),
                })
            })
            .collect();
        let (explorer_folders, expanded) = crate::explorer::state(cx);
        Snapshot { tabs, explorer_folders, expanded, layout: self.layout_json(cx) }
    }

    /// 한 벌을 연다(이미 열린 탭은 그대로 두고 더한다). 캐럿·고정·고른 탭을 되살린다.
    ///
    /// 탭을 한 줄로 열고(읽기는 몇 개씩 나란히 — `OPEN_AHEAD`), 탭 상태는 **줄이 다 빈 뒤에** 입힌다(docs/94 M2·속도 3). 전에는 탭마다
    /// 열고 곧바로 상태를 입혀서, 읽기가 늦은 문서부터는 탭이 아직 없어 고정·캐럿·그룹 배치가 통째로 빠졌다.
    pub fn restore(&mut self, snap: &Snapshot, window: &mut Window, cx: &mut Context<Self>) {
        // 복원은 사용자가 연 것이 아니다 — 플러그인 이벤트 `document.opened` 를 내지 않는다
        crate::ext::scripts_host::suppress_begin(cx);
        self.open_paths(snap.tabs.iter().map(|t| PathBuf::from(&t.path)).collect(), window, cx);
        crate::ext::scripts_host::suppress_end(cx);
        let snap = snap.clone();
        self.restoring += 1;
        let after: AfterOpen = Box::new(move |a, window, cx| {
            a.restore_tab_states(&snap, window, cx);
            a.restoring -= 1;
        });
        self.when_opened(after, window, cx);
    }

    /// 열린 탭에 세션의 탭 상태(고정·목차 접기·캐럿)를 입히고, 고른 탭과 편집 그룹 배치를 되살린다.
    fn restore_tab_states(&mut self, snap: &Snapshot, window: &mut Window, cx: &mut Context<Self>) {
        let mut active = None;
        for st in &snap.tabs {
            let path = PathBuf::from(&st.path);
            // 읽지 못했거나 열기를 취소한 문서는 탭이 없다
            let Some(t) = self.tabs.iter().find(|t| t.read(cx).user_path().is_some_and(|p| crate::bundle_save::same_path(&p, &path))).cloned() else { continue };
            let (caret, pinned, active_tab) = (st.caret, st.pinned, st.active);
            let folds = st.outline_folds.clone();
            t.update(cx, |t, cx| {
                t.files.pinned = pinned;
                // 목차에서 접어 둔 제목(제목 정체성 키라 줄 번호가 바뀌어도 맞는다)
                if !folds.is_empty() {
                    t.files.outline_folds = folds.into_iter().collect();
                    t.files.outline_folds_rev += 1;
                }
                // 보이지 않는 탭은 캐럿 이동(= 줄 끊기·배치 계산)을 미룬다. 큰 문서를 탭마다 미리 배치하면 기동이 몇 초씩 막힌다
                if active_tab {
                    t.set_caret(caret, window, cx);
                } else {
                    t.files.pending_caret = Some(caret);
                }
            });
            if st.active {
                active = self.tabs.iter().position(|x| *x == t);
            }
        }
        if let Some(ix) = active {
            self.select(ix, window, cx);
        }
        // 편집 그룹 배치(묶음 J) — 탭을 다 연 뒤 그룹에 나눠 담는다
        if !snap.layout.is_empty() {
            self.apply_layout(&snap.layout, window, cx);
        }
    }

    /// 여러 탭을 닫는다. 고정 탭은 빼고, 수정하지 않은 것은 바로 닫는다. 수정한 탭이 남으면 첫 탭의 저장 확인을 띄운다.
    pub fn close_many(&mut self, which: CloseWhich, window: &mut Window, cx: &mut Context<Self>) {
        // 홈 탭이 앞이면 고른 문서가 없다(「다른 탭」·「오른쪽 탭」 = 홈 말고 모두)
        let cur = (!self.home_active()).then_some(self.selected);
        let picked: Vec<Entity<MdTab>> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(i, t)| {
                let t = t.read(cx);
                !t.files.pinned
                    && match which {
                        CloseWhich::Others => Some(*i) != cur,
                        CloseWhich::Right => cur.is_none_or(|c| *i > c),
                        CloseWhich::All => true,
                        CloseWhich::Saved => !t.is_dirty(),
                    }
            })
            .map(|(_, t)| t.clone())
            .collect();
        let mut dirty = Vec::new();
        for t in picked {
            if t.read(cx).is_dirty() {
                dirty.push(t);
            } else {
                self.remove(&t, window, cx);
            }
        }
        if let Some(first) = dirty.first()
            && let Some(ix) = self.tabs.iter().position(|t| t == first)
        {
            if dirty.len() > 1 {
                info(window, cx, t!("tabs.close.dirty_left", count = dirty.len()));
            }
            self.select(ix, window, cx);
            self.close_tab(ix, window, cx);
        }
    }

    /// 경로가 있는 수정된 문서를 모두 저장한다. 새 문서(경로 없음)는 건너뛰고 수를 알린다.
    pub fn save_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let opts = prefs(cx).document.options();
        let mut untitled = 0;
        let mut outside = 0;
        for t in self.tabs.clone() {
            if !t.read(cx).is_dirty() {
                continue;
            }
            let Some(path) = t.read(cx).path().map(Path::to_path_buf) else {
                untitled += 1;
                continue;
            };
            let saving = t.read(cx).is_saving();
            // 바깥에서 바뀐 파일은 덮지 않는다 — 그 탭을 고르면(또는 그 탭에서 저장하면) 묻는다(배경 저장 중이면 표식은 자기 쓰기 것)
            if !saving && t.read(cx).outside_exists() && (t.read(cx).files.external_pending || t.read(cx).outside_changed()) {
                t.update(cx, |t, _| t.files.external_pending = true);
                outside += 1;
                continue;
            }
            // 큰 문서는 배경에서(도는 중이면 그 뒤에 이어서) — 실패는 끝날 때 알린다
            if saving || t.read(cx).wants_background_save(cx) {
                t.update(cx, |t, cx| t.save_in_background(&opts, false, error_only(path), window, cx));
                continue;
            }
            if let Err(e) = t.update(cx, |t, cx| t.save(&opts, cx)) {
                window.push_notification(Notification::error(super::error_text(&path, &e)), cx);
            }
        }
        if untitled > 0 {
            info(window, cx, t!("tabs.save_all.untitled", count = untitled));
        }
        if outside > 0 {
            warn(window, cx, t!("tabs.save_all.outside", count = outside));
        }
        cx.notify();
    }

    /// 파일을 열고 그 줄(0부터)로 가서 그 줄 안 바이트 범위를 고른다(찾기 결과).
    pub fn open_at(&mut self, path: &Path, line: usize, range: Option<std::ops::Range<usize>>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_paths(vec![path.to_path_buf()], window, cx);
        if self.active().and_then(|t| t.read(cx).path().map(Path::to_path_buf)).as_deref() == Some(path) {
            self.select_in_active(line, range, window, cx);
        }
    }

    /// 지금 탭에서 그 줄로 가서 그 줄 안 범위를 고른다.
    pub fn select_in_active(&mut self, line: usize, range: Option<std::ops::Range<usize>>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self.active() else { return };
        t.update(cx, |t, cx| t.select_line_range(line, range, window, cx));
    }

    /// 새 문서 탭을 그 글로 연다(서식). 제안 이름·캐럿을 둔다. 저장하지 않은 새 문서다.
    pub fn new_from_text(&mut self, text: String, name: String, caret: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.add_new(window, cx);
        let Some(t) = self.active() else { return };
        t.update(cx, |t, cx| {
            t.document_mut().set_suggested_name(name);
            let editor = t.editor().clone();
            let len = text.len();
            editor.update(cx, |e, cx| e.replace_all(text, window, cx));
            t.set_caret(caret.unwrap_or(0).min(len), window, cx);
        });
        cx.notify();
    }

    /// 지금 탭의 커서(고른 글)에 끼운다(조각). `caret` 은 끼운 글 안 자리.
    pub fn insert_at_cursor(&mut self, text: String, caret: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self.active() else { return };
        let editor = t.read(cx).editor().clone();
        editor.update(cx, |e, cx| {
            let sel = e.selected_range();
            let at = sel.start + caret.unwrap_or(text.len()).min(text.len());
            crate::tab_flags::guarded_edits(e, vec![(sel, text)], window, cx);
            e.set_selected_range(at..at, cx);
            e.focus(window, cx);
        });
    }

    pub fn toggle_pin(&mut self, cx: &mut Context<Self>) {
        if let Some(t) = self.active() {
            t.update(cx, |t, _| t.files.pinned = !t.files.pinned);
            cx.notify();
        }
    }

    /// 탭 줄의 핀 단추: `ix` 번째 문서 탭의 고정을 푼다(탭을 고르지 않는다).
    pub fn unpin(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(t) = self.tabs.get(ix) {
            t.update(cx, |t, _| t.files.pinned = false);
            cx.notify();
        }
    }

    /// 자동 저장: 경로가 있고 수정된 문서(바깥 변경을 묻는 중인 탭·손상 문서는 빼고). 실패는 탭마다 한 번 알린다.
    ///
    /// 문서 크기와 무관하게 **배경 저장 길**로 쓴다(docs/94 M4 — 전에는 2 MiB 미만이면 UI 스레드에서 fsync 까지 했다: 끊긴 네트워크
    /// 드라이브에서 자동 저장 때마다 창이 멎었다). 바깥 변경 여부도 감시가 배경에서 막 읽은 표식(`seen`)으로 본다(없으면 지금 읽는다).
    /// 플러그인 코드 탭만 예전 동기 길이다(저장 뒤 제목·매니페스트 다시 읽기가 그 길에 붙어 있고, 로컬의 작은 파일이다).
    pub(crate) fn autosave(&mut self, seen: &dyn Fn(&Path) -> Option<DiskStamp>, window: &mut Window, cx: &mut Context<Self>) {
        let opts = prefs(cx).document.options();
        for t in self.tabs.clone() {
            let (dirty, path, pending, damaged, saving) = {
                let t = t.read(cx);
                (t.is_dirty(), t.path().map(Path::to_path_buf), t.files.external_pending, t.document().read_damaged(), t.is_saving())
            };
            // 배경 저장이 도는 탭은 건너뛴다(다음 차례에 본다)
            let Some(path) = path.filter(|_| dirty && !pending && !damaged && !saving) else { continue };
            // 바깥에서 바뀐 파일은 덮지 않는다 — 감시가 먼저 처리한다(텍스트팩은 `.textpack` 도)
            let changed = {
                let r = t.read(cx);
                let text = match r.document().stamp_path().and_then(seen) {
                    Some(s) => r.document().stamp_differs(&s),
                    None => r.document().disk_changed(),
                };
                let pack = r.files.bundle.as_ref().filter(|b| b.pack).is_some_and(|b| match seen(&b.bundle) {
                    Some(s) => s != b.pack_stamp,
                    None => b.pack_changed(),
                });
                text || pack
            };
            if changed {
                continue;
            }
            if t.read(cx).is_plugin() {
                // 자동 저장은 스크립트 저장 이벤트를 내지 않는다(입력 중에 글이 바뀌지 않게)
                let result = crate::ext::scripts_host::suppress(cx, |cx| t.update(cx, |t, cx| t.save(&opts, cx)));
                autosave_result(&t, &path, result, window, cx);
                continue;
            }
            // 배경에서 조용히(문서 저장 이벤트 없음)
            let (weak, path) = (t.downgrade(), path);
            let done: crate::tab::SaveDone = Box::new(move |result, window, cx| {
                if let Some(t) = weak.upgrade() {
                    autosave_result(&t, &path, result, window, cx);
                }
            });
            t.update(cx, |t, cx| t.save_in_background(&opts, true, done, window, cx));
        }
    }
}

/// 자동 저장 한 번의 결과: 실패는 그 탭에서 **한 번만** 알린다(docs/94 L5 — 전에는 읽기 전용 파일·끊긴 드라이브에서 자동 저장
/// 주기마다 같은 오류 알림이 쌓였다). 다시 성공하면 풀려, 그 뒤의 실패는 다시 알린다. 손으로 한 저장의 실패는 늘 알린다(다른 길).
fn autosave_result(tab: &Entity<MdTab>, path: &Path, result: Result<(), md_studio_document::Error>, window: &mut Window, cx: &mut App) {
    match result {
        Ok(()) => tab.update(cx, |t, _| t.files.autosave_warned = false),
        Err(e) => {
            let first = tab.update(cx, |t, _| !std::mem::replace(&mut t.files.autosave_warned, true));
            if first {
                window.push_notification(Notification::error(super::error_text(path, &e)), cx);
            } else {
                log::warn!("자동 저장 실패(이미 알림): {}: {e}", path.display());
            }
        }
    }
}

/// 배경 저장이 끝났을 때 실패만 알린다(모두 저장·자동 저장).
fn error_only(path: PathBuf) -> crate::tab::SaveDone {
    Box::new(move |result, window, cx| {
        if let Err(e) = result {
            window.push_notification(Notification::error(super::error_text(&path, &e)), cx);
        }
    })
}

/// 바깥에서 바뀐 것이 보인 탭 하나를 처리한다(원본 `HandleExternalChange`). 텍스트팩은 `.textpack` 파일의 변경도 같은 규칙이다.
pub(super) fn handle_external(tab: &Entity<MdTab>, active: bool, window: &mut Window, cx: &mut App) {
    let p = prefs(cx);
    let opts = p.document.options();
    // 배경 저장이 도는 동안은 판정하지 않는다(디스크 표식은 자기 쓰기 것이다) — 끝난 뒤 다음 틱이 본다
    if tab.read(cx).is_saving() {
        return;
    }
    let (exists, dirty, name) = {
        let t = tab.read(cx);
        (t.outside_exists(), t.is_dirty(), t.title())
    };
    match decide(exists, dirty, p.workspace.external_change, active) {
        Decision::Missing => {
            tab.update(cx, |t, _| {
                t.restamp_outside();
                t.files.external_pending = false;
            });
            if active {
                warn(window, cx, t!("files.watch.missing", name = name));
            }
        }
        Decision::Reload | Decision::ReloadDiscarding => {
            let discarding = dirty;
            match tab.update(cx, |t, cx| t.reload_from_disk(&opts, window, cx)) {
                Ok(()) if active && discarding => warn(window, cx, t!("files.watch.reloaded_discarded", name = name)),
                Ok(()) if active => info(window, cx, t!("files.watch.reloaded", name = name)),
                Ok(()) => {}
                // 다시 읽지 못하면(잠김 등) 다음 틱에 다시 본다 — 본문은 그대로
                Err(e) => log::warn!("다시 불러오기 실패: {e}"),
            }
        }
        Decision::Keep => tab.update(cx, |t, _| {
            t.restamp_outside();
            t.files.external_pending = false;
        }),
        Decision::Defer => tab.update(cx, |t, _| t.files.external_pending = true),
        Decision::Ask => {
            tab.update(cx, |t, _| t.files.external_pending = false);
            let (reload_tab, keep_tab) = (tab.downgrade(), tab.downgrade());
            let (n1, n2) = (name.clone(), name.clone());
            open_choice(
                "HelpFiles",
                || t!("files.watch.changed_title"),
                move || t!("files.watch.confirm", name = n1.clone()),
                None,
                vec![
                    Choice::new(
                        || t!("common.yes"),
                        ButtonVariant::Primary,
                        move |window, cx| {
                            let opts = prefs(cx).document.options();
                            if let Some(t) = reload_tab.upgrade() {
                                let _ = t.update(cx, |t, cx| t.reload_from_disk(&opts, window, cx));
                            }
                        },
                    ),
                    Choice::new(
                        || t!("common.no"),
                        ButtonVariant::Secondary,
                        move |window, cx| {
                            if let Some(t) = keep_tab.upgrade() {
                                t.update(cx, |t, _| t.restamp_outside());
                            }
                            warn(window, cx, t!("files.watch.kept", name = n2.clone()));
                        },
                    ),
                ],
                0,
                window,
                cx,
            );
        }
    }
}

/// 바깥 변경 감시·자동 저장·세션 저장 시계를 건다(창이 생긴 뒤 한 번).
pub fn start_ticker(window: &mut Window, cx: &mut App) {
    // 오래된 텍스트팩 작업 폴더 치우기(원본 `SweepStale`, 7일)
    cx.background_spawn(async { crate::tab_files::sweep_stale_work(7) }).detach();
    let Some(area) = AreaHandle::get(cx) else { return };
    let weak = area.downgrade();
    let task = window.spawn(cx, async move |cx| {
        let mut last_autosave = Instant::now();
        let mut last_session = String::new();
        loop {
            cx.background_executor().timer(TICK).await;
            let Some(area) = weak.upgrade() else { break };
            // 표식은 바깥 스레드에서 읽는다(네트워크 드라이브가 느려도 창이 멈추지 않게). 텍스트팩은 `.textpack` 파일도
            let Ok(paths) = cx.update(|_, cx| {
                let mut v = Vec::new();
                for t in &area.read(cx).tabs {
                    let t = t.read(cx);
                    v.extend(t.document().stamp_path().map(Path::to_path_buf));
                    v.extend(t.files.bundle.as_ref().filter(|b| b.pack).map(|b| b.bundle.clone()));
                }
                v
            }) else {
                break;
            };
            let stamps: Vec<(PathBuf, DiskStamp)> =
                cx.background_spawn(async move { paths.into_iter().map(|p| { let s = DiskStamp::of(&p); (p, s) }).collect() }).await;
            let ok = cx.update(|window, cx| {
                // 저장하지 않은 글의 복구 사본(종료·크래시 대비)은 모달 창이 떠 있어도 적는다(docs/94 L2 — 글을 읽기만 한다. 전에는
                // 대화상자를 띄워 둔 채 자리를 비우면 그동안의 글이 사본에 없었다)
                crate::recovery::tick(&area, cx);
                // 모달 창이 떠 있는 동안에는 보지 않는다(편집 창이 잡아 둔 줄 범위가 어긋난다) — 다음 틱이 이어서 잡는다
                if window.has_active_dialog(cx) {
                    return;
                }
                let active = area.read(cx).active();
                for t in area.read(cx).tabs.clone() {
                    let changed = {
                        let r = t.read(cx);
                        let doc = r.document();
                        let seen = |p: &Path| stamps.iter().find(|(q, _)| q == p).map(|(_, s)| *s);
                        if r.files.external_pending || r.is_saving() {
                            // 깃발이 선 배경 탭은 고를 때 묻는다. 배경 저장 중인 탭은 자기 쓰기로 표식이 바뀌는 중이다
                            false
                        } else {
                            let stamp = doc.stamp_path().and_then(seen);
                            // 한 번 더 지금 읽어 확인한다 — 읽은 뒤에 우리가 저장했으면 그 표식은 낡았다
                            let text = stamp.is_some_and(|s| doc.stamp_differs(&s)) && doc.disk_changed();
                            // 텍스트팩: 앱 밖에서 `.textpack` 을 바꿨다(본문은 작업 사본이라 위에서 못 본다)
                            let pack_seen = r.files.bundle.as_ref().filter(|b| b.pack).and_then(|b| seen(&b.bundle));
                            let pack = r.files.bundle.as_ref().filter(|b| b.pack).is_some_and(|b| pack_seen.is_some_and(|s| s != b.pack_stamp) && b.pack_changed());
                            // 저장 충돌 상자에서 취소한 바로 그 표식이면 건드리지 않는다(정책대로 다시 읽거나 표식을 옮기거나 또 묻지
                            // 않는다 — 다음 저장이 다시 묻는다). 수정된 탭일 때만: 편집을 되돌려 깨끗해졌으면 평소처럼 조용히 다시 읽는다
                            let asked = r.is_dirty() && r.files.asked.is_some_and(|a| stamp == Some(a.text) && pack_seen == a.pack);
                            (text || pack) && !asked
                        }
                    };
                    if changed {
                        handle_external(&t, active.as_ref() == Some(&t), window, cx);
                        if window.has_active_dialog(cx) {
                            return;
                        }
                    }
                }
                let secs = prefs(cx).workspace.autosave_secs;
                if secs > 0 && last_autosave.elapsed() >= Duration::from_secs(u64::from(secs)) {
                    last_autosave = Instant::now();
                    let seen = |p: &Path| stamps.iter().find(|(q, _)| q == p).map(|(_, s)| *s);
                    area.update(cx, |a, cx| a.autosave(&seen, window, cx));
                }
                // 세션은 바뀐 때만 쓴다 — 복원이 끝나지 않은 동안(늦은 열기)은 쓰지 않는다(반쯤 열린 탭 목록이 지난 세션을 덮는다).
                // 쓰기(임시 파일 → fsync → 이름 바꾸기)는 배경 스레드에서(docs/94 속도 9 — 느린 디스크에서 1.5초마다 창이 멎는다)
                if area.read(cx).restore_pending() {
                    return;
                }
                let snap = area.read(cx).snapshot(cx);
                let json = serde_json::to_string(&snap).unwrap_or_default();
                if json != last_session {
                    last_session = json;
                    if let Some(p) = session_path() {
                        let seq = next_session_seq();
                        cx.background_spawn(async move { write_session(&p, &snap, seq) }).detach();
                    }
                }
            });
            if ok.is_err() {
                break;
            }
        }
    });
    cx.set_global(Ticker(task));
}

/// 지금 세션을 바로 쓴다(종료할 때 — 프로세스가 곧 끝나므로 여기서는 기다린다). 세션 복원이 끝나지 않았으면 쓰지 않는다
/// (지난 세션 파일이 그대로 남아 다음 시작이 다시 연다).
pub fn save_session_now(cx: &App) {
    let Some(area) = AreaHandle::get(cx) else { return };
    if area.read(cx).restore_pending() {
        return;
    }
    let snap = area.read(cx).snapshot(cx);
    if let Some(p) = session_path() {
        write_session(&p, &snap, next_session_seq());
    }
}

/// 시작할 때 지난 세션을 되살린다(늘 켬 — 2026-11-06 사용자 결정으로 설정 칸을 없앴다. 건너뛰기는 `--clean` 뿐). 다 되살린 뒤
/// (늦은 열기까지 끝난 뒤) `then(영역, 되살린 탭이 있었나)` 를 부른다 — 복구 사본 되살리기·홈 탭 열기가 거기서 이어진다.
///
/// 세션 파일 읽기와 「그 파일이 아직 있나」 확인은 배경 스레드에서 한다(docs/94 M4 — 끊긴 네트워크 드라이브의 탭이 세션에 있으면
/// 시작할 때 창이 멎었다). 문서 열기와 같은 문턱만큼 기다려, 보통은 예전처럼 곧바로 끝난다.
pub fn restore_session_then(area: &mut DocArea, then: AfterRestore, window: &mut Window, cx: &mut Context<DocArea>) {
    let Some(p) = session_path() else {
        then(area, false, window, cx);
        return;
    };
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut snap = session::load_session(&p);
        snap.retain_existing();
        let _ = tx.send(snap);
    });
    // 읽는 동안에도 세션 파일을 덮지 않는다
    area.restoring += 1;
    match rx.recv_timeout(super::busy_after()) {
        Ok(snap) => area.restore_loaded(snap, then, window, cx),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => area.restore_loaded(Snapshot::default(), then, window, cx),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            cx.spawn_in(window, async move |this, cx| {
                let snap = loop {
                    cx.background_executor().timer(super::BUSY_POLL).await;
                    match rx.try_recv() {
                        Ok(snap) => break snap,
                        Err(std::sync::mpsc::TryRecvError::Empty) => continue,
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => break Snapshot::default(),
                    }
                };
                let _ = this.update_in(cx, move |a, window, cx| a.restore_loaded(snap, then, window, cx));
            })
            .detach();
        }
    }
}

impl DocArea {
    /// 읽어 온 세션을 연다([`restore_session_then`]).
    fn restore_loaded(&mut self, snap: Snapshot, then: AfterRestore, window: &mut Window, cx: &mut Context<Self>) {
        self.restoring = self.restoring.saturating_sub(1);
        if snap.tabs.is_empty() {
            then(self, false, window, cx);
            return;
        }
        self.restore(&snap, window, cx);
        self.when_opened(Box::new(move |a, window, cx| then(a, true, window, cx)), window, cx);
    }
}

/// [`restore_session_then`] 의 시험용 꼴: 곧바로 끝난 복원의 결과(열 것이 없으면 `false`).
#[cfg(test)]
pub fn restore_session(area: &mut DocArea, window: &mut Window, cx: &mut Context<DocArea>) -> bool {
    let got = std::rc::Rc::new(std::cell::Cell::new(false));
    let set = got.clone();
    restore_session_then(area, Box::new(move |_, ok, _, _| set.set(ok)), window, cx);
    got.get()
}
