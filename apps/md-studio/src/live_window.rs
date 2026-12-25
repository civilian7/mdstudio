//! 실시간 미리보기의 **구간 파싱**(꾸밈 `live_preview.rs`·위젯 `live_blocks.rs` 가 함께 쓴다).
//!
//! 예전에는 글이 바뀔 때마다 문서 전체를 파싱해(5 MB 에서 디버그 수 초) 512 KiB 넘는 문서는 껐다. 이제:
//! - 글 한 판마다 **자를 자리 표**(`md_studio_preview::segment::SegmentIndex`, 울타리·수식·HTML·앞맺음·빈 줄)를 한 번 만들고,
//! - 화면에 보이는 줄 위아래 [`margin_for`] 줄(화면 두 개 분량, 상한 있음)을 그 표의 안전한 경계로 넓힌 **구간만** 파싱한다.
//!   구간 결과는 그 줄들에 대해 전체 파싱과 같다(`segment` 시험).
//! - 둘 다 **배경 스레드**에서 한다(UI 스레드는 결과를 다는 일만). 글 판이 그새 바뀌었으면 결과를 버린다.
//! - 같은 글 판에서 스크롤로 구간이 바뀌면 앞 구간 결과를 보이는 줄 둘레 [`KEEP_LINES`] 안에서 남겨 둔다(돌아와도 깜빡이지 않게).
//!   글이 바뀌면 남긴 것도 버린다(위치가 어긋나지 않게 — 그 사이에는 포크가 편집을 따라 옮긴 예전 꾸밈이 보인다).
//! - 보이는 줄은 포크 `set_visible_range_listener`(스크롤 막대 끌기·창 크기까지)로 알고, 글 변경은 편집기 알림으로 안다.
//!   구간이 보이는 줄을 넉넉히 덮고 있으면(위아래 반 화면) 다시 계산하지 않는다.
//! - (2026-11-08 부활) **편집기만 보기일 때만** 켠다: 편집기를 가진 탭이 나란히·미리보기만 보기면 [`Status::Off`](꾸밈·위젯을 지우고
//!   설정은 그대로 — 편집기만 보기로 돌아오면 다시 건다).

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::base::input::RopeExt as _;
use gpui_kit::component::input::EditorState;
use gpui_kit::*;
use md_studio_preview::segment::{LiveScan, Segment, SegmentIndex, scan_segment};

/// 글이 바뀐 뒤 쉬는 시간(타자 중에는 계산하지 않는다).
const EDIT_DEBOUNCE: Duration = Duration::from_millis(120);
/// 스크롤로 구간을 벗어났을 때 기다리는 시간(스크롤 중에도 이 간격으로 따라간다).
const SCROLL_DELAY: Duration = Duration::from_millis(60);
/// 앞 구간 결과를 남겨 두는 범위(보이는 줄 위아래 줄 수).
pub(crate) const KEEP_LINES: usize = 600;
/// 이보다 큰 문서는 실시간 미리보기를 하지 않는다(안전 상한 — 구간 파싱이라 문서 크기와 계산 시간은 거의 무관하다).
pub(crate) const MAX_DOC_BYTES: usize = 64 * 1024 * 1024;
/// 레이아웃 전(보이는 줄을 모를 때) 캐럿 위아래로 볼 줄 수.
const FALLBACK_LINES: usize = 60;

/// 보이는 줄 수에 따라 위아래로 더 파싱할 줄 수(화면 두 개 분량, 40~400줄).
pub(crate) fn margin_for(visible: usize) -> usize {
    (visible * 2).clamp(40, 400)
}

/// 한 번 계산한 결과(글 판 하나·구간 하나 + 같은 판의 앞 구간에서 남긴 것).
pub(crate) struct WindowScan {
    /// 편집기 글 번호(`text_revision`).
    pub rev: u64,
    /// 이번에 파싱한 구간(덮는지 판정용).
    pub seg: Segment,
    pub scan: LiveScan,
    /// 문서 전체의 각주 번호(원본 `MdLiveFootnoteNumbers` — 참조 `[^이름]` 을 위첨자 번호로 보인다, 2026-11-08).
    pub notes: Arc<Footnotes>,
    /// 결과마다 오르는 번호(꾸밈·위젯 쪽 "같으면 건너뛰기" 키).
    pub generation: u64,
}

/// 계산한 문서 판(같은 판이면 다시 만들지 않는다).
struct Doc {
    rev: u64,
    text: Arc<String>,
    index: Arc<SegmentIndex>,
}

/// 각주 번호표(이름 소문자 → 번호).
pub(crate) type Footnotes = HashMap<String, u32>;

struct Entry {
    /// 이 편집기를 가진 탭(보기 형태·기록 비교 판정). 없으면(미러 창 등) 늘 꺼짐.
    owner: Option<EntityId>,
    /// 보이는 줄 알림을 걸어 두었는가(기록 비교가 가져가면 거짓 — 다시 켤 때 다시 단다).
    listening: bool,
    doc: Option<Doc>,
    scan: Option<Rc<WindowScan>>,
    /// 기다리는 타이머(글 변경은 미루고, 스크롤은 걸려 있으면 그대로 둔다).
    timer: Option<Task<()>>,
    /// 배경 계산 중(글 판). 끝나면 다시 본다.
    running: Option<u64>,
    /// 마지막으로 센 각주 번호(글 판). 꾸밈 계산을 막지 않게 따로 센다 — 새 판을 세는 동안은 앞 판 번호를 쓴다.
    notes: Option<(u64, Arc<Footnotes>)>,
    /// 각주를 세는 중인 글 판.
    notes_running: Option<u64>,
    _sub: Subscription,
    _release: Subscription,
}

#[derive(Default)]
struct Windows {
    entries: HashMap<EntityId, Entry>,
    generation: u64,
}

impl Global for Windows {}

/// 지금 상태.
pub(crate) enum Status {
    /// 꺼졌거나(설정·편집기만 보기가 아님) 문서가 너무 크다 — 꾸밈·위젯을 지운다.
    Off,
    /// 지금 글 판의 결과가 아직 없다 — 있는 것을 그대로 둔다(포크가 편집을 따라 옮긴다).
    Pending,
    Ready(Rc<WindowScan>),
}

/// 이 편집기에 실시간 미리보기가 켜져 있는가: 설정이 켜졌고, 편집기를 가진 탭이 편집기만 보기다(나란히·미리보기만은 끔).
pub(crate) fn on_for(id: EntityId, cx: &App) -> bool {
    if !crate::live_preview::enabled(cx) {
        return false;
    }
    let Some(owner) = cx.try_global::<Windows>().and_then(|w| w.entries.get(&id)).and_then(|e| e.owner) else { return false };
    crate::live_preview::editor_mode_for(owner, cx)
}

/// 보이는 줄 알림을 단다(이미 달았으면 아무 일 없음).
fn listen(editor: &Entity<EditorState>, cx: &mut App) {
    let id = editor.entity_id();
    let Some(en) = cx.default_global::<Windows>().entries.get_mut(&id) else { return };
    if en.listening {
        return;
    }
    en.listening = true;
    let weak = editor.downgrade();
    editor.update(cx, |s, _| {
        s.set_visible_range_listener(Some(Rc::new(move |range: Range<usize>, cx: &mut App| on_visible(&weak, range, cx))));
    });
}

/// 새 편집기에 단다(`live_preview::attach`·`live_blocks::attach` 가 부른다, 두 번째부터는 아무 일 없음). `owner` = 편집기를 가진 탭.
pub(crate) fn attach(editor: &Entity<EditorState>, owner: Option<EntityId>, cx: &mut App) {
    let id = editor.entity_id();
    if cx.try_global::<Windows>().is_some_and(|w| w.entries.contains_key(&id)) {
        return;
    }
    let weak = editor.downgrade();
    let sub = cx.observe(editor, {
        let weak = weak.clone();
        move |e, cx| {
            // 글이 바뀌었을 때만(캐럿·스크롤 알림은 보이는 줄 알림이 맡는다)
            let rev = e.read(cx).text_revision();
            let stale = cx.try_global::<Windows>().and_then(|w| w.entries.get(&e.entity_id())).is_some_and(|en| en.scan.as_ref().is_none_or(|s| s.rev != rev));
            if stale {
                schedule(&weak, EDIT_DEBOUNCE, true, cx);
            }
        }
    });
    let release = cx.observe_release(editor, move |_, cx| {
        if cx.try_global::<Windows>().is_some_and(|w| w.entries.contains_key(&id)) {
            cx.default_global::<Windows>().entries.remove(&id);
        }
    });
    cx.default_global::<Windows>().entries.insert(id, Entry { owner, listening: false, doc: None, scan: None, timer: None, running: None, notes: None, notes_running: None, _sub: sub, _release: release });
    // 보이는 줄 알림은 켜질 때 단다(꺼진 동안 스크롤마다 부르지 않게)
    if on_for(id, cx) {
        listen(editor, cx);
    }
}

/// 지금 결과(없거나 낡았으면 계산을 걸어 둔다).
pub(crate) fn status(editor: &Entity<EditorState>, cx: &mut App) -> Status {
    let id = editor.entity_id();
    if !on_for(id, cx) {
        drop_data(id, cx);
        return Status::Off;
    }
    listen(editor, cx);
    let (rev, len) = {
        let s = editor.read(cx);
        (s.text_revision(), s.text().len())
    };
    if len > MAX_DOC_BYTES {
        drop_data(editor.entity_id(), cx);
        return Status::Off;
    }
    let scan = cx.try_global::<Windows>().and_then(|w| w.entries.get(&editor.entity_id())).and_then(|e| e.scan.clone());
    match scan {
        Some(s) if s.rev == rev => Status::Ready(s),
        _ => {
            schedule(&editor.downgrade(), EDIT_DEBOUNCE, false, cx);
            Status::Pending
        }
    }
}

/// 꺼질 때 남긴 글 사본·결과를 버린다(메모리).
fn drop_data(id: EntityId, cx: &mut App) {
    if let Some(e) = cx.try_global::<Windows>().and_then(|w| w.entries.get(&id)) {
        if e.doc.is_none() && e.scan.is_none() {
            return;
        }
    } else {
        return;
    }
    if let Some(e) = cx.default_global::<Windows>().entries.get_mut(&id) {
        e.doc = None;
        e.scan = None;
    }
}

/// 보이는 줄이 바뀌었다(포크 알림): 구간이 넉넉히 덮고 있지 않으면 곧 다시 계산한다.
fn on_visible(editor: &WeakEntity<EditorState>, visible: Range<usize>, cx: &mut App) {
    let Some(e) = editor.upgrade() else { return };
    if !on_for(e.entity_id(), cx) {
        return;
    }
    let rev = e.read(cx).text_revision();
    let covered = cx
        .try_global::<Windows>()
        .and_then(|w| w.entries.get(&e.entity_id()))
        .and_then(|en| en.scan.clone())
        .is_some_and(|s| s.rev == rev && covers(&s.seg, &visible, e.read(cx).text().lines_len()));
    if !covered {
        schedule(editor, SCROLL_DELAY, false, cx);
    }
}

/// 구간이 보이는 줄을 위아래 반 화면 넉넉히 덮는가(문서 처음·끝은 넉넉함이 필요 없다).
pub(crate) fn covers(seg: &Segment, visible: &Range<usize>, line_count: usize) -> bool {
    let room = (visible.len() / 2).max(1);
    let top = if seg.start_line == 0 { 0 } else { seg.start_line + room };
    let bottom = if seg.end_line >= line_count { line_count } else { seg.end_line.saturating_sub(room) };
    visible.start >= top && visible.end <= bottom.max(top)
}

/// 계산을 건다. `reset` 이면 걸린 타이머를 새로 미루고(글 변경), 아니면 걸려 있는 것을 그대로 둔다(스크롤 — 계속 굴려도 따라간다).
fn schedule(editor: &WeakEntity<EditorState>, delay: Duration, reset: bool, cx: &mut App) {
    let Some(e) = editor.upgrade() else { return };
    let id = e.entity_id();
    let Some(entry) = cx.try_global::<Windows>().and_then(|w| w.entries.get(&id)) else { return };
    if entry.timer.is_some() && !reset {
        return;
    }
    let weak = editor.clone();
    let task = cx.spawn(async move |cx| {
        cx.background_executor().timer(delay).await;
        let _ = cx.update(|cx| {
            if let Some(en) = cx.default_global::<Windows>().entries.get_mut(&id) {
                en.timer = None;
            }
            run(&weak, cx);
        });
    });
    if let Some(en) = cx.default_global::<Windows>().entries.get_mut(&id) {
        en.timer = Some(task);
    }
}

/// 보이는 줄(레이아웃 전이면 캐럿 둘레).
fn visible_lines(e: &Entity<EditorState>, cx: &App) -> Range<usize> {
    let s = e.read(cx);
    s.visible_row_range().filter(|r| !r.is_empty()).unwrap_or_else(|| {
        let line = s.text().offset_to_point(s.cursor()).row;
        line.saturating_sub(FALLBACK_LINES)..line + FALLBACK_LINES
    })
}

/// 배경에서 계산한다(이미 덮고 있거나 계산 중이면 건너뛴다).
fn run(editor: &WeakEntity<EditorState>, cx: &mut App) {
    let Some(e) = editor.upgrade() else { return };
    if !on_for(e.entity_id(), cx) || e.read(cx).text().len() > MAX_DOC_BYTES {
        return;
    }
    let id = e.entity_id();
    let rev = e.read(cx).text_revision();
    let visible = visible_lines(&e, cx);
    let line_count = e.read(cx).text().lines_len();
    let Some(entry) = cx.try_global::<Windows>().and_then(|w| w.entries.get(&id)) else { return };
    if entry.running.is_some() {
        // 끝나면 다시 본다
        return;
    }
    if entry.scan.as_ref().is_some_and(|s| s.rev == rev && covers(&s.seg, &visible, line_count)) {
        return;
    }
    let doc = entry.doc.as_ref().filter(|d| d.rev == rev).map(|d| (d.text.clone(), d.index.clone()));
    let rope = e.read(cx).text().clone();
    let margin = margin_for(visible.len());
    if let Some(en) = cx.default_global::<Windows>().entries.get_mut(&id) {
        en.running = Some(rev);
    }
    crate::startup_trace::mark("live preview: scan start");
    let weak = editor.clone();
    cx.spawn(async move |cx| {
        let (doc, seg, scan) = cx
            .background_spawn(async move {
                let (text, index) = doc.unwrap_or_else(|| {
                    let text = Arc::new(rope.to_string());
                    let index = Arc::new(SegmentIndex::new(&text));
                    (text, index)
                });
                let seg = index.segment_for(visible, margin);
                let scan = scan_segment(&text, &index, &seg);
                (Doc { rev, text, index }, seg, scan)
            })
            .await;
        let _ = cx.update(|cx| finish(&weak, doc, seg, scan, cx));
    })
    .detach();
}

/// 각주 번호를 배경에서 센다(꾸밈 계산과 따로 — 큰 문서의 첫 꾸밈을 늦추지 않는다). 다 세면 같은 글 판의 결과에 번호를 넣고
/// 표기 칸만 다시 건다. 그새 글이 바뀌었으면 지금 판을 다시 센다.
fn spawn_notes(editor: &WeakEntity<EditorState>, rev: u64, text: Arc<String>, cx: &mut App) {
    let weak = editor.clone();
    cx.spawn(async move |cx| {
        let notes = cx.background_spawn(async move { Arc::new(md_studio_preview::livemark::footnote_numbers(&text)) }).await;
        let _ = cx.update(|cx| {
            let Some(e) = weak.upgrade() else { return };
            let id = e.entity_id();
            let now = e.read(cx).text_revision();
            let windows = cx.default_global::<Windows>();
            windows.generation += 1;
            let generation = windows.generation;
            let Some(en) = windows.entries.get_mut(&id) else { return };
            en.notes_running = None;
            let changed = en.notes.as_ref().is_none_or(|(_, n)| **n != *notes);
            en.notes = Some((rev, notes.clone()));
            let mut again = None;
            let mut redraw = false;
            if now != rev {
                // 낡은 판 — 지금 판 글이 있으면 그것을 다시 센다
                again = en.doc.as_ref().filter(|d| d.rev == now).map(|d| d.text.clone());
                if again.is_some() {
                    en.notes_running = Some(now);
                }
            } else if changed && let Some(scan) = en.scan.as_ref().filter(|s| s.rev == rev) {
                en.scan = Some(Rc::new(WindowScan { rev, seg: scan.seg.clone(), scan: scan.scan.clone(), notes, generation }));
                redraw = true;
            }
            if redraw {
                crate::live_preview::on_scan(&weak, cx);
            }
            if let Some(text) = again {
                spawn_notes(&weak, now, text, cx);
            }
        });
    })
    .detach();
}

/// 배경 계산이 끝났다: 글 판이 같으면 결과를 달고(앞 구간 것을 남겨 합침) 꾸밈·위젯을 다시 그린다.
fn finish(editor: &WeakEntity<EditorState>, doc: Doc, seg: Segment, mut scan: LiveScan, cx: &mut App) {
    let rev = doc.rev;
    let Some(e) = editor.upgrade() else { return };
    let id = e.entity_id();
    let prev = {
        let Some(en) = cx.default_global::<Windows>().entries.get_mut(&id) else { return };
        en.running = None;
        en.scan.clone()
    };
    if e.read(cx).text_revision() != rev || !on_for(id, cx) {
        // 그새 글이 바뀌었다(또는 꺼졌다): 버리고 다시 본다
        schedule(editor, EDIT_DEBOUNCE, true, cx);
        return;
    }
    let visible = visible_lines(&e, cx);
    if let Some(prev) = prev.filter(|p| p.rev == rev) {
        let keep_lines = visible.start.saturating_sub(KEEP_LINES)..visible.end + KEEP_LINES;
        let keep_bytes = doc.index.byte_range(keep_lines.clone());
        scan.merge_outside(&prev.scan, &seg, keep_bytes, keep_lines);
    }
    let windows = cx.default_global::<Windows>();
    windows.generation += 1;
    let generation = windows.generation;
    let mut count_notes = None;
    if let Some(en) = windows.entries.get_mut(&id) {
        let notes = en.notes.as_ref().map(|(_, n)| n.clone()).unwrap_or_default();
        if en.notes.as_ref().is_none_or(|(r, _)| *r != rev) && en.notes_running.is_none() {
            en.notes_running = Some(rev);
            count_notes = Some(doc.text.clone());
        }
        en.doc = Some(doc);
        en.scan = Some(Rc::new(WindowScan { rev, seg, scan, notes, generation }));
    }
    if let Some(text) = count_notes {
        spawn_notes(editor, rev, text, cx);
    }
    crate::startup_trace::mark("live preview: scan applied");
    crate::live_preview::on_scan(editor, cx);
    crate::live_blocks::on_scan(editor, cx);
    // 그새 화면이 더 움직였으면 이어서
    let line_count = e.read(cx).text().lines_len();
    if !covers(&seg, &visible_lines(&e, cx), line_count) {
        schedule(editor, SCROLL_DELAY, false, cx);
    }
}
