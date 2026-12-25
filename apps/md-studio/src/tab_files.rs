//! 탭 하나의 파일 쪽 상태와 동작(묶음 C): 바깥 변경 깃발·고정·다시 불러오기·캐럿 저장/복원·경로 따라가기.

use std::path::{Path, PathBuf};

use md_studio_files::{bundle, names};

use gpui_kit::*;
use md_studio_document::{DiskStamp, Document, Options};

use crate::tab::{MdTab, TabEvent};

/// 탭에 붙는 파일 상태.
#[derive(Default, Clone, Debug)]
pub struct TabFiles {
    /// 배경에 있는 동안 바깥에서 바뀌었다 — 이 탭으로 옮겨 오면 묻는다(원본 `ExternalPending`).
    pub external_pending: bool,
    /// 고정 탭(여러 탭 닫기에서 빠진다).
    pub pinned: bool,
    /// TextBundle·TextPack 문서면 그 묶음(원본 `LumiMD.TextBundle`).
    pub bundle: Option<BundleOrigin>,
    /// 세션 복원 때 보이지 않는 탭의 캐럿: 편집기 배치(줄 끊기)를 건드리지 않으려고 이 탭이 보일 때까지 미룬다.
    pub pending_caret: Option<usize>,
    /// 목차 도구 창에서 접어 둔 제목(제목 정체성 키, `md_studio_structure::outline::heading_keys`)과 묶음(`#group:headings|images|tables`,
    /// `Group::key`). 세션에 실린다.
    pub outline_folds: std::collections::BTreeSet<String>,
    /// `outline_folds`를 고칠 때마다 1씩 — 목차가 보이는 줄을 다시 셀지 정한다.
    pub outline_folds_rev: u64,
    /// 손상 문서(읽지 못한 바이트)라서 이 탭을 읽기 전용으로 걸어 두었다(docs/94 H2) — 다른 이름으로 저장하거나 다시 읽어 손상이
    /// 풀리면 같이 푼다. 사용자가 보기 > 읽기 전용으로 건 것과 구분한다.
    pub damaged_lock: bool,
    /// 자동 저장 실패를 이미 알렸다(docs/94 L5) — 자동 저장이 다시 성공할 때까지 같은 알림을 되풀이하지 않는다.
    pub autosave_warned: bool,
    /// 저장 충돌 상자(「덮어쓰기 / 다시 불러오기 / 취소」)에서 이미 물은 디스크 표식(2026-11-15 검토 3). 취소하면 남는다 — 감시는
    /// 디스크가 이 표식 그대로인 동안 수정된 이 탭을 정책대로 처리하지도 다시 묻지도 않는다(전에는 취소 1.5초 뒤에 `reload` 정책이
    /// 편집을 버리고, `ignore` 가 표식을 옮겨 다음 저장이 묻지 않고 덮었다). 디스크가 또 바뀌면 다시 판정하고, 다음 저장은 다시 묻는다.
    pub asked: Option<AskedStamp>,
    /// 연 때 읽기 스레드가 풀어 둔 실제 경로: (그때의 사용자 경로, 그 실제 경로). 「같은 파일 두 탭」 판정이 쓴다 — 표기만 다른
    /// 같은 파일(매핑 드라이브·짧은 이름·정션)을 탭 둘로 열지 않게. 사용자 경로가 그때와 다르면(다른 이름 저장·옮기기) 쓰지 않는다.
    pub canon: Option<(PathBuf, PathBuf)>,
}

/// 바깥 파일의 표식 한 벌: 본문 파일, 텍스트팩이면 `.textpack` 파일도.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AskedStamp {
    pub text: DiskStamp,
    pub pack: Option<DiskStamp>,
}

/// 묶음 문서의 출처.
#[derive(Clone, Debug)]
pub struct BundleOrigin {
    /// 사용자가 연 묶음(`.textbundle` 폴더 또는 `.textpack` 파일).
    pub bundle: PathBuf,
    pub layout: bundle::Layout,
    /// 텍스트팩이면 `layout.root` 는 앱 작업 폴더의 풀어 둔 사본이다(저장하면 다시 묶는다).
    pub pack: bool,
    /// 텍스트팩을 풀어 둔 문서별 작업 폴더. 마지막 사본이 없어지면(탭을 닫으면) 지운다.
    /// 읽지 않고 쥐고만 있는다: 마지막 사본이 떨어질 때(Drop) 작업 폴더를 지운다.
    #[allow(dead_code)]
    pub work: Option<std::sync::Arc<WorkDir>>,
    /// 텍스트팩 파일의 표식(마지막으로 풀거나 다시 묶은 때). 본문은 작업 사본이라 문서 표식으로는 바깥에서 바뀐 `.textpack` 을 못 본다 —
    /// 감시가 이것을 따로 견준다(2026-11-13, 바깥 변경을 모른 채 다시 묶어 덮어쓰던 위험). 폴더 묶음은 본문 파일이 묶음 안이라 문서 표식으로 충분하다.
    pub pack_stamp: DiskStamp,
}

impl BundleOrigin {
    /// 텍스트팩이 마지막으로 맞춘 뒤 바깥에서 바뀌었나(폴더 묶음은 늘 `false`).
    pub(crate) fn pack_changed(&self) -> bool {
        self.pack && DiskStamp::of(&self.bundle) != self.pack_stamp
    }
}

/// 문서별 텍스트팩 작업 폴더(데이터 폴더 `textpack/<…>`). 놓이면 폴더를 지운다 — 작업 폴더 뿌리 아래만.
#[derive(Debug)]
pub struct WorkDir(PathBuf);

impl WorkDir {
    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    /// 시험용(앱 작업 폴더 뿌리 밖이면 놓여도 지우지 않는다).
    #[cfg(test)]
    pub(crate) fn for_test(dir: PathBuf) -> Self {
        Self(dir)
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        remove_work(&self.0);
    }
}

/// 작업 폴더를 지운다(앱 작업 폴더 뿌리 아래가 아니면 손대지 않는다).
fn remove_work(dir: &Path) {
    let Some(root) = work_root() else { return };
    if dir.starts_with(&root) && dir != root && dir.is_dir() {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// 열 경로를 푼다: 묶음이면 본문 파일과 출처, 아니면 그대로. **어느 스레드에서나** 부른다(열기는 읽기 스레드에서 — docs/94 M5:
/// 텍스트팩 압축 풀기가 UI 스레드를 붙잡았다). `work` 는 텍스트팩을 풀 새 작업 폴더로, 부르는 쪽이 UI 스레드에서 만들어 넘긴다
/// ([`new_work_dir`] — 작업 폴더 뿌리를 정하는 데이터 폴더가 시험에서는 스레드마다다). 텍스트팩이 아니면 쓰지 않는다(놓이며 지워진다).
pub(crate) fn resolve_in(path: &Path, work: Option<WorkDir>) -> Result<(PathBuf, Option<BundleOrigin>), bundle::BundleError> {
    let path = bundle::folder_bundle_of(path).unwrap_or_else(|| path.to_path_buf());
    match bundle::kind_of(&path) {
        bundle::Kind::None => Ok((path.clone(), None)),
        bundle::Kind::Folder => {
            let layout = bundle::open_folder(&path)?;
            Ok((layout.text_file.clone(), Some(BundleOrigin { bundle: path.clone(), layout, pack: false, work: None, pack_stamp: DiskStamp::default() })))
        }
        bundle::Kind::Pack => {
            let origin = extract_origin(&path, work.ok_or(bundle::BundleError::NoText)?)?;
            Ok((origin.layout.text_file.clone(), Some(origin)))
        }
    }
}

/// 텍스트팩을 새 작업 폴더(`work`)에 풀어 출처를 만든다. 표식은 **풀기 전에** 뜬다 — 푸는 사이에 바뀌면 다음 감시가 본다.
fn extract_origin(pack: &Path, work: WorkDir) -> Result<BundleOrigin, bundle::BundleError> {
    let stamp = DiskStamp::of(pack);
    // 풀다 실패하면 `work` 가 놓이며 반쯤 푼 폴더도 지운다
    let layout = bundle::extract_pack(pack, work.path())?;
    Ok(BundleOrigin { bundle: pack.to_path_buf(), layout, pack: true, work: Some(std::sync::Arc::new(work)), pack_stamp: stamp })
}

/// 저장한 본문을 묶음에 돌려놓는다(폴더 묶음은 info.json 만, 텍스트팩은 다시 묶는다). 텍스트팩이면 다시 묶은 뒤의 표식을 돌려준다
/// (배경 저장도 쓴다 — 어느 스레드에서나).
pub(crate) fn store_bundle(b: &BundleOrigin) -> Result<DiskStamp, String> {
    if b.pack {
        bundle::save_pack(&b.layout, &b.bundle).map_err(|e| e.to_string())?;
        Ok(DiskStamp::of(&b.bundle))
    } else {
        bundle::write_info(&b.layout.root).map_err(|e| e.to_string())?;
        Ok(DiskStamp::default())
    }
}

/// 폴더 아래 파일 크기의 합이 `limit` 이상인가(2026-11-13, 그림이 큰 텍스트팩의 다시 묶기를 배경으로 보내는 문턱). UI 스레드에서 불러도
/// 짧게 끝나도록 상한을 둔다: 합이 `limit` 에 닿는 순간 멈추고, 항목이 [`FOLDER_SCAN_MAX_ENTRIES`] 를 넘으면 큰 것으로 친다(그만큼
/// 많으면 다시 묶기도 오래 걸린다). 대상은 앱 데이터 폴더의 로컬 작업 사본이고, Windows 는 폴더를 읽을 때 크기가 함께 와서 파일마다
/// 따로 묻지 않는다. 바로가기(심볼릭 링크)는 따라가지 않는다.
pub(crate) fn folder_at_least(dir: &Path, limit: u64) -> bool {
    let mut sum = 0u64;
    let mut seen = 0usize;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            seen += 1;
            if seen > FOLDER_SCAN_MAX_ENTRIES {
                return true;
            }
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(e.path());
            } else if ft.is_file() {
                sum = sum.saturating_add(e.metadata().map_or(0, |m| m.len()));
                if sum >= limit {
                    return true;
                }
            }
        }
    }
    false
}

/// [`folder_at_least`] 가 훑는 항목 수 상한.
pub(crate) const FOLDER_SCAN_MAX_ENTRIES: usize = 2048;

/// 새 문서별 작업 폴더(놓이면 지워진다).
pub(crate) fn new_work_dir() -> Option<WorkDir> {
    work_dir().map(WorkDir)
}

/// 마지막 쓰기가 `days` 일보다 오래된 텍스트팩 작업 폴더를 지운다(앱 데이터 폴더 아래만). 지운 수.
pub(crate) fn sweep_stale_work(days: u64) -> usize {
    let Some(root) = work_root() else { return 0 };
    let limit = std::time::Duration::from_secs(days * 86_400);
    let mut n = 0;
    for e in std::fs::read_dir(&root).into_iter().flatten().flatten() {
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > limit);
        if old && e.path().is_dir() && std::fs::remove_dir_all(e.path()).is_ok() {
            n += 1;
        }
    }
    n
}

/// 텍스트팩 작업 폴더의 뿌리(데이터 폴더 `textpack`).
fn work_root() -> Option<PathBuf> {
    crate::data_dir().map(|d| d.join("textpack"))
}

/// 텍스트팩을 풀 새 작업 폴더(데이터 폴더 `textpack/<시각-번호>`). 같은 시각에 둘을 만들어도 겹치지 않는다.
fn work_dir() -> Option<PathBuf> {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = work_root()?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = root.join(format!("{stamp:x}-{}-{seq}", std::process::id()));
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

impl MdTab {
    /// 디스크에서 다시 읽어 편집기 글을 갈아 끼운다(실행 취소로 되돌릴 수 있다). 캐럿은 같은 자리(글 끝을 넘지 않게).
    ///
    /// 텍스트팩은 `.textpack` 을 새 작업 폴더에 다시 풀어 그 본문을 읽는다(그림도 새로 — 옛 작업 폴더는 배경에서 지운다).
    pub(crate) fn reload_from_disk(&mut self, opts: &Options, window: &mut Window, cx: &mut Context<Self>) -> Result<(), md_studio_document::Error> {
        let caret = self.caret(cx);
        match self.files.bundle.as_ref().filter(|b| b.pack).map(|b| b.bundle.clone()) {
            Some(pack) => {
                let io = |e: String| md_studio_document::Error::Io(std::io::Error::other(e));
                let work = new_work_dir().ok_or_else(|| io("work folder".into()))?;
                let origin = extract_origin(&pack, work).map_err(|e| io(e.to_string()))?;
                let doc = Document::open(&origin.layout.text_file, opts)?;
                *self.document_mut() = doc;
                if let Some(old) = self.files.bundle.replace(origin) {
                    cx.background_spawn(async move { drop(old) }).detach();
                }
                // 그림 기준 폴더가 새 작업 폴더로
                self.sync_dir(cx);
            }
            None => self.document_mut().reload(opts)?,
        }
        // 다시 읽었으니 「묶음 다시 묶기 실패」 표시도 내린다(디스크와 같아졌다)
        self.clear_bundle_stale();
        // 다시 읽은 파일이 손상인가에 따라 읽기 전용을 걸거나 푼다
        self.sync_damage_lock(cx);
        let text = self.document().text().to_string();
        let editor = self.editor().clone();
        editor.update(cx, |e, cx| {
            e.replace_all(text.clone(), window, cx);
            let c = floor_char(&text, caret.min(text.len()));
            e.set_selected_range(c..c, cx);
        });
        self.files.external_pending = false;
        self.files.asked = None;
        cx.emit(TabEvent::Changed);
        cx.notify();
        Ok(())
    }

    /// 캐럿(바이트, LF 글 기준).
    pub(crate) fn caret(&self, cx: &App) -> usize {
        self.editor().read(cx).cursor()
    }

    /// 캐럿을 옮기고 보이게 한다.
    pub(crate) fn set_caret(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text_lf(cx);
        let c = floor_char(&text, offset.min(text.len()));
        let line = text[..c].matches('\n').count();
        let editor = self.editor().clone();
        editor.update(cx, |e, cx| {
            e.go_to_line(line, window, cx);
            e.set_selected_range(c..c, cx);
        });
    }

    /// 그 줄(0부터)로 가서 줄 안 바이트 범위를 고른다(줄 밖이면 줄 끝까지로 줄인다).
    pub(crate) fn select_line_range(&mut self, line: usize, range: Option<std::ops::Range<usize>>, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text_lf(cx);
        let start = text.split('\n').take(line).map(|l| l.len() + 1).sum::<usize>().min(text.len());
        let end_of_line = text[start..].find('\n').map_or(text.len(), |i| start + i);
        let editor = self.editor().clone();
        editor.update(cx, |e, cx| {
            e.go_to_line(line, window, cx);
            if let Some(r) = range {
                let a = floor_char(&text, (start + r.start).min(end_of_line));
                let b = floor_char(&text, (start + r.end).min(end_of_line));
                e.set_selected_range(a..b, cx);
            }
            e.focus(window, cx);
        });
    }

    /// 묶음 문서면 저장한 본문을 묶음에 돌려놓는다(폴더 묶음은 info.json 만, 텍스트팩은 다시 묶고 표식을 옮긴다).
    pub(crate) fn save_bundle(&mut self) -> Result<(), md_studio_document::Error> {
        let Some(b) = &mut self.files.bundle else { return Ok(()) };
        let stamp = store_bundle(b).map_err(|e| md_studio_document::Error::Io(std::io::Error::other(e)))?;
        if b.pack {
            b.pack_stamp = stamp;
        }
        Ok(())
    }

    /// 바깥에서 바뀌었나: 본문 파일, 텍스트팩이면 `.textpack` 파일도(감시·저장 전 확인이 쓴다).
    pub(crate) fn outside_changed(&self) -> bool {
        self.document().disk_changed() || self.files.bundle.as_ref().is_some_and(BundleOrigin::pack_changed)
    }

    /// 바깥 파일이 있는가: 본문 파일, 텍스트팩이면 `.textpack` 도(작업 사본만 남고 묶음이 지워졌으면 「사라졌다」).
    pub(crate) fn outside_exists(&self) -> bool {
        self.path().is_some_and(Path::exists) && self.files.bundle.as_ref().filter(|b| b.pack).is_none_or(|b| b.bundle.exists())
    }

    /// 지금 디스크의 표식(본문 파일, 텍스트팩이면 그 파일도). 디스크를 묻는다.
    pub(crate) fn outside_stamp(&self) -> AskedStamp {
        AskedStamp {
            text: self.document().stamp_path().map(DiskStamp::of).unwrap_or_default(),
            pack: self.files.bundle.as_ref().filter(|b| b.pack).map(|b| DiskStamp::of(&b.bundle)),
        }
    }

    /// 표식만 다시 뜬다(본문은 그대로) — 「그대로 둔다」·「사라졌다」 뒤에 같은 물음이 되풀이되지 않게. 텍스트팩 표식도.
    pub(crate) fn restamp_outside(&mut self) {
        self.files.asked = None;
        self.document_mut().restamp();
        if let Some(b) = self.files.bundle.as_mut().filter(|b| b.pack) {
            b.pack_stamp = DiskStamp::of(&b.bundle);
        }
    }

    /// 사용자에게 보일 경로(묶음이면 묶음 경로).
    pub(crate) fn user_path(&self) -> Option<PathBuf> {
        match &self.files.bundle {
            Some(b) => Some(b.bundle.clone()),
            None => self.path().map(Path::to_path_buf),
        }
    }

    /// `old` 가 `new` 로 옮겨졌다(탐색기의 이름 바꾸기·옮기기): 이 탭의 경로가 그 아래면 따라간다. 따라갔나.
    ///
    /// 묶음 문서는 묶음 경로도 맞춘다(docs/94 M1) — 전에는 본문 파일 경로만 따라가서, 폴더 묶음은 탭 제목·사용자 경로가 옛 이름으로
    /// 남고 info.json 을 옛 폴더에 쓰려다 저장마다 오류가 났고, 텍스트팩은 아무것도 따라가지 않아 다음 저장이 옛 이름으로 파일을
    /// 다시 만들었다.
    /// - 폴더 묶음(`.textbundle`): 묶음 경로·뿌리·본문 파일·문서 경로가 함께 옮겨진다.
    /// - 텍스트팩(`.textpack`): 묶음 경로와 그 표식만(본문·뿌리는 앱 작업 폴더의 사본이라 그대로다).
    ///
    /// 배경 저장이 도는 동안은 **미룬다**(2026-11-15 검토 1): 그 쓰기는 시작 때의 경로로 나가고 끝날 때 그 경로·표식을 문서에
    /// 되돌려 놓는다 — 여기서 먼저 옮기면 저장이 옛 이름으로 나가 파일이 되살아나고, 새 이름 파일은 「바깥 변경」으로 읽혀 깨끗한
    /// 탭이 묻지 않고 다시 읽혔다(마지막 편집이 사라졌다). 저장이 끝나면 `finish_background` 가 쓴 파일을 새 이름으로 옮기고 따라간다.
    pub(crate) fn follow_move(&mut self, old: &Path, new: &Path, cx: &mut Context<Self>) -> bool {
        if self.is_saving() {
            let hit = self.moved_by(old, new);
            if hit {
                self.pending_moves.push((old.to_path_buf(), new.to_path_buf()));
            }
            return hit;
        }
        self.apply_move(old, new, cx)
    }

    /// 이 탭의 경로(묶음·본문 파일)가 `old` → `new` 로 옮겨지는가(미뤄 둔 옮기기를 먼저 입힌 경로로 본다).
    fn moved_by(&self, old: &Path, new: &Path) -> bool {
        let under = |p: &Path| {
            let now = crate::tab::remap_chain(p, &self.pending_moves);
            names::remap(now.as_deref().unwrap_or(p), old, new).is_some()
        };
        self.files.bundle.as_ref().is_some_and(|b| under(&b.bundle) || (!b.pack && (under(&b.layout.root) || under(&b.layout.text_file)))) || self.path().is_some_and(under)
    }

    /// [`Self::follow_move`] 의 몸: 지금 경로를 옮긴다.
    pub(crate) fn apply_move(&mut self, old: &Path, new: &Path, cx: &mut Context<Self>) -> bool {
        let mut hit = false;
        if let Some(b) = self.files.bundle.as_mut() {
            if let Some(m) = names::remap(&b.bundle, old, new) {
                b.bundle = m;
                if b.pack {
                    // 옮긴 파일의 표식으로(옮기기는 내용을 바꾸지 않는다 — 다른 드라이브로 옮기면 시각이 달라질 수 있다)
                    b.pack_stamp = DiskStamp::of(&b.bundle);
                }
                hit = true;
            }
            if !b.pack {
                if let Some(m) = names::remap(&b.layout.root, old, new) {
                    b.layout.root = m;
                    hit = true;
                }
                if let Some(m) = names::remap(&b.layout.text_file, old, new) {
                    b.layout.text_file = m;
                    hit = true;
                }
            }
        }
        if let Some(m) = self.path().and_then(|p| names::remap(p, old, new)) {
            self.document_mut().renamed(&m);
            hit = true;
        }
        if hit {
            // 미리보기의 그림 기준 폴더·탭 제목
            self.sync_dir(cx);
        }
        hit
    }

    /// 손상 문서(읽지 못한 바이트가 있는 문서)면 탭을 읽기 전용으로 걸고, 손상이 풀렸으면(다른 이름으로 저장·다시 읽기) 우리가 건
    /// 읽기 전용을 푼다(docs/94 H2). 사용자가 직접 건 읽기 전용은 건드리지 않는다.
    pub(crate) fn sync_damage_lock(&mut self, cx: &mut Context<Self>) {
        let damaged = self.document().read_damaged();
        if damaged == self.files.damaged_lock {
            return;
        }
        let id = cx.entity_id();
        let flags = crate::tab_flags::flags(cx);
        if damaged {
            // 이미 읽기 전용이면(사용자가 걸었다) 우리 것으로 치지 않는다
            if !flags.read_only.insert(id) {
                return;
            }
        } else {
            flags.read_only.remove(&id);
        }
        self.files.damaged_lock = damaged;
        for e in self.panes() {
            e.update(cx, |e, cx| e.set_readonly(damaged, cx));
        }
        // 메뉴의 「읽기 전용」 체크(탭 영역을 고치는 중일 수 있어 미룬다)
        cx.defer(lumi_shell::refresh_menus);
        cx.notify();
    }
}

/// 글자 경계로 내린다.
fn floor_char(s: &str, mut i: usize) -> usize {
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn folder_at_least_sums_nested_files_and_stops_early() {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join("assets/깊은")).unwrap();
        std::fs::write(t.path().join("text.md"), [0u8; 100]).unwrap();
        std::fs::write(t.path().join("assets/a.png"), [0u8; 300]).unwrap();
        std::fs::write(t.path().join("assets/깊은/b.png"), [0u8; 600]).unwrap();
        assert!(folder_at_least(t.path(), 1000), "그림까지 합친다(100 + 300 + 600)");
        assert!(!folder_at_least(t.path(), 1001));
        assert!(!folder_at_least(&t.path().join("없음"), 1), "없는 폴더는 작다");
    }

    /// 열 경로 풀기는 읽기 스레드에서 돈다(docs/94 M5): 보통 파일은 그대로, 텍스트팩은 받은 작업 폴더에 풀고, 작업 폴더가 없으면 오류.
    #[test]
    fn resolve_in_runs_off_thread_with_a_given_work_dir() {
        let t = tempfile::tempdir().unwrap();
        let md = t.path().join("a.md");
        std::fs::write(&md, "x").unwrap();
        let (p, b) = resolve_in(&md, None).unwrap();
        assert!(p == md && b.is_none());
        // 텍스트팩: 폴더 묶음을 지어 묶는다
        let root = t.path().join("src.textbundle");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("text.md"), "# 묶음\n").unwrap();
        bundle::write_info(&root).unwrap();
        let layout = bundle::Layout { root: root.clone(), text_file: root.join("text.md"), inner: "src.textbundle".into() };
        let pack = t.path().join("문서.textpack");
        bundle::save_pack(&layout, &pack).unwrap();
        assert!(resolve_in(&pack, None).is_err(), "작업 폴더 없이는 풀지 않는다");
        let work = t.path().join("work");
        std::fs::create_dir_all(&work).unwrap();
        let (pack2, work2) = (pack.clone(), WorkDir::for_test(work.clone()));
        let (p, b) = std::thread::spawn(move || resolve_in(&pack2, Some(work2))).join().unwrap().unwrap();
        let b = b.expect("묶음 출처");
        assert!(b.pack && b.bundle == pack && p.starts_with(&work), "받은 작업 폴더에 풀었다");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "# 묶음\n");
        assert_eq!(b.pack_stamp, DiskStamp::of(&pack));
    }

    #[test]
    fn folder_at_least_counts_many_entries_as_big() {
        let t = tempfile::tempdir().unwrap();
        for i in 0..=FOLDER_SCAN_MAX_ENTRIES {
            std::fs::write(t.path().join(format!("{i}.txt")), b"").unwrap();
        }
        assert!(folder_at_least(t.path(), u64::MAX), "상한을 넘으면 더 세지 않고 크다고 본다");
    }
}
