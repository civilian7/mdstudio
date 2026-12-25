//! 편집기 글자 꾸밈으로 칠하기(docs/59 10·11절) — 마크다운 소스의 울타리 코드 블록, 또는 코드 편집기 문서 전체를 미리보기와
//! 같은 `lumi-highlight` 로 칠한다.
//!
//! - 편집기 마크다운 문법은 울타리 언어를 tree-sitter 주입으로 칠한다(`lumi_fence_lang` → `LanguageRegistry`). 그래서
//!   문법이 들어 있는 언어만 색이 난다. 여기서는 **문법이 없는 언어의 블록만** 칠한다
//!   (`highlighter::fence_has_grammar` — 포크 주입과 같은 별칭 표·같은 등록부) → 같은 블록을 두 번 칠하지 않는다.
//! - 칠하기 = 포크 편집기 글자 꾸밈(`TextDecorationCollection`, 앱 꾸밈은 구문 색을 이기고 진단 밑줄에 진다). 색은
//!   미리보기와 같은 `TokenKind → 테마 이름 → HighlightTheme` 매핑([`crate::spans`]), 글자색·굵기·기울임만 쓴다
//!   (바탕은 안 씀 — 선택·찾기·현재 줄 바탕과 겹치지 않게).
//! - 비용: 글 판마다 울타리 훑기 한 번(줄 단위, O(글), 배경), 칠하기는 **보이는 줄 ± 여유([`MARGIN`])에 걸친 블록만**. 블록 강조
//!   결과는 (언어, 코드) 해시로 기억해 블록 밖 편집·스크롤·테마 전환에는 엔진을 다시 돌리지 않는다. 글이 바뀌면 쉼
//!   (`DEBOUNCE`) 뒤 다시 건다 — 그 사이 꾸밈은 포크가 편집에 맞춰 옮긴다. 스크롤로 보이는 줄이 칠한 창의 안쪽을 벗어나면
//!   다음 그리기 뒤(`SCROLL_CHECK`) 창을 옮긴다.
//! - 켜짐 여부(설정·보기 형태)는 앱이 [`HighlightHost`]로 정한다. 앱 정책이 바뀌면 [`refresh_all`]을 부른다.

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::highlighter::{HighlightTheme, fence_has_grammar};
use gpui_kit::component::input::{EditorState, TextDecoration, TextDecorationCollection};
use gpui_kit::*;

use crate::fences::{Fence, SpanCache, fence_spans, fences};

/// 앱 정책 — 이 편집기를 지금 칠해도 되는가. 걸지 않으면([`set_host`]) 늘 칠한다.
pub trait HighlightHost: 'static {
    /// `owner` = [`attach`] 에 넘긴 소유자(탭 등, 없으면 `None`). 설정에서 구문 강조를 껐거나, 그 소유자가 편집기를 보이지 않는
    /// 형태(미리보기만 보기 …)면 `false` — 꾸밈을 걷는다.
    fn enabled(&self, owner: Option<EntityId>, cx: &App) -> bool;
}

/// 앱 정책을 건다(프로세스에 하나, 다시 걸면 바꾼다). 바꾼 정책은 다음 [`refresh_all`] 부터 적용된다.
pub fn set_host(host: impl HighlightHost, cx: &mut App) {
    cx.default_global::<Slots>().host = Some(Rc::new(host));
}

/// 정책이 걸려 있는가.
pub fn has_host(cx: &App) -> bool {
    cx.try_global::<Slots>().is_some_and(|s| s.host.is_some())
}

/// 테마 이름 → 꾸밈(글자색·굵기·기울임만, 바탕·밑줄은 쓰지 않는다).
fn styled(spans: Vec<(Range<usize>, &'static str)>, theme: &HighlightTheme) -> Vec<TextDecoration> {
    spans
        .into_iter()
        .filter_map(|(range, name)| {
            let s = theme.style(name)?;
            let style = HighlightStyle { color: s.color, font_weight: s.font_weight, font_style: s.font_style, ..Default::default() };
            (style != HighlightStyle::default()).then(|| TextDecoration::new(range, style))
        })
        .collect()
}

// ───────────────────────── 편집기에 칠하기 ─────────────────────────

/// 글이 바뀐 뒤 쉼.
const DEBOUNCE: Duration = Duration::from_millis(150);
/// 스크롤·알림 뒤 다음 그리기를 기다리는 시간(보이는 줄은 그린 뒤에야 바뀐다).
const SCROLL_CHECK: Duration = Duration::from_millis(30);
/// 보이는 줄 위아래로 더 칠하는 줄 수. 보이는 줄이 칠한 창 안쪽 `MARGIN / 2` 를 벗어나면 창을 옮긴다.
pub const MARGIN: usize = 300;
/// 이보다 큰 글은 칠하지 않는다(글 판마다 통째로 복사·훑기).
const MAX_DOC_BYTES: usize = 8 << 20;

#[derive(Clone, PartialEq)]
struct Painted {
    revision: u64,
    theme: u64,
    window: Range<usize>,
}

struct Slot {
    editor: WeakEntity<EditorState>,
    /// 이 편집기를 가진 소유자(탭 등 — [`HighlightHost::enabled`] 에 넘긴다). 없으면 `None`.
    owner: Option<EntityId>,
    collection: TextDecorationCollection,
    /// 문서 전체가 한 언어인 코드 탭([`attach_whole`]): 울타리를 찾지 않고 문서 전체를 이 언어의 블록 하나로 본다.
    whole: Option<String>,
    /// 훑은 글 판, 그 울타리, 그 판의 글(울타리가 있을 때만 — 칠할 때 블록 글을 여기서 자른다. 스크롤로 창을 옮길 때 글 전체를
    /// 다시 복사하지 않는다).
    scanned: Option<(u64, Arc<Vec<Fence>>, Arc<String>)>,
    /// 배경에서 훑는 일(한 번에 하나 — 끝나면 지금 판을 다시 본다).
    scan_task: Option<Task<()>>,
    painted: Option<Painted>,
    cache: SpanCache,
    /// 마지막으로 건 꾸밈(시험이 색을 본다).
    last_set: Vec<TextDecoration>,
    edit_task: Option<Task<()>>,
    scroll_task: Option<Task<()>>,
    _sub: Subscription,
    _release: Subscription,
}

#[derive(Default)]
struct Slots {
    map: HashMap<EntityId, Slot>,
    /// 테마가 바뀔 때마다 오른다.
    theme_gen: u64,
    watching: bool,
    /// 앱 정책([`set_host`]).
    host: Option<Rc<dyn HighlightHost>>,
}

impl Global for Slots {}

fn enabled(owner: Option<EntityId>, cx: &App) -> bool {
    let host = cx.try_global::<Slots>().and_then(|s| s.host.clone());
    host.is_none_or(|h| h.enabled(owner, cx))
}

/// 코드 탭 편집기에 단다: 문서 전체를 `lang`(강조 정의 이름·별칭·확장자 — `lumi_highlight::resolve`)으로 칠한다.
/// tree-sitter 문법이 앱에 없는 언어(델파이 `.pas`·`.dfm`, C#, SQL, XML …)의 구문 색이다. 울타리 코드 블록과 같은 길(보이는 줄
/// 둘레만 꾸밈으로 걸고, 글이 바뀌면 쉼 뒤에 다시)이라 [`crate::MAX_BLOCK_BYTES`] 를 넘는 파일은 칠하지 않는다.
pub fn attach_whole(editor: &Entity<EditorState>, lang: &str, cx: &mut App) {
    attach(editor, None, cx);
    if let Some(slot) = cx.default_global::<Slots>().map.get_mut(&editor.entity_id()) {
        slot.whole = Some(lang.to_string());
        // 붙일 때 이미 시작한 훑기(울타리 찾기)는 버린다 — 끝나면 빈 결과로 이 판을 「훑음」으로 적어 다시 훑지 않게 된다
        slot.scan_task = None;
        slot.scanned = None;
        slot.painted = None;
    }
    refresh(&editor.downgrade(), cx);
}

/// 문서 전체를 블록 하나로(줄마다 줄 번호와 바이트 범위 — 줄 끝 `\r` 은 뺀다).
fn whole_fence(text: &str, lang: &str) -> Vec<Fence> {
    let mut lines = Vec::new();
    let mut at = 0;
    for (no, line) in text.split('\n').enumerate() {
        let end = at + line.len();
        lines.push((no, at..end - usize::from(line.ends_with('\r'))));
        at = end + 1;
    }
    vec![Fence { info: lang.to_string(), lines }]
}

/// 마크다운 소스 편집기에 단다: 문법이 없는 언어의 울타리 코드 블록을 칠한다. `owner` = 그 편집기를 가진 탭 등(정책 판단용).
/// 같은 편집기에 두 번 달면 두 번째는 아무것도 하지 않는다. 편집기가 사라지면 저절로 떨어진다.
pub fn attach(editor: &Entity<EditorState>, owner: Option<EntityId>, cx: &mut App) {
    let id = editor.entity_id();
    if cx.try_global::<Slots>().is_some_and(|s| s.map.contains_key(&id)) {
        return;
    }
    if !cx.default_global::<Slots>().watching {
        cx.default_global::<Slots>().watching = true;
        cx.observe_global::<gpui_kit::component::Theme>(|cx| {
            cx.default_global::<Slots>().theme_gen += 1;
            refresh_all(cx);
        })
        .detach();
    }
    let collection = editor.update(cx, |s, cx| s.create_decorations_collection(Vec::new(), cx));
    let weak = editor.downgrade();
    let sub = cx.observe(editor, move |_, cx| on_notify(weak.clone(), cx));
    let release = cx.observe_release(editor, move |_, cx| {
        if cx.try_global::<Slots>().is_some_and(|s| s.map.contains_key(&id)) {
            cx.default_global::<Slots>().map.remove(&id);
        }
    });
    let slot = Slot {
        editor: editor.downgrade(),
        owner,
        collection,
        whole: None,
        scanned: None,
        scan_task: None,
        painted: None,
        cache: HashMap::new(),
        last_set: Vec::new(),
        edit_task: None,
        scroll_task: None,
        _sub: sub,
        _release: release,
    };
    cx.default_global::<Slots>().map.insert(id, slot);
    refresh(&editor.downgrade(), cx);
}

/// 편집기 알림: 글이 바뀌었으면 쉼 뒤에, 아니면(캐럿·스크롤) 다음 그리기 뒤 보이는 줄만 본다.
fn on_notify(editor: WeakEntity<EditorState>, cx: &mut App) {
    let Some(e) = editor.upgrade() else { return };
    let id = e.entity_id();
    let rev = e.read(cx).text_revision();
    let Some(slot) = cx.try_global::<Slots>().and_then(|s| s.map.get(&id)) else { return };
    let changed = slot.scanned.as_ref().is_none_or(|(r, _, _)| *r != rev);
    let scroll_pending = slot.scroll_task.is_some();
    if changed {
        let weak = editor.clone();
        let task = cx.spawn(async move |cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            let _ = cx.update(|cx| refresh(&weak, cx));
        });
        if let Some(slot) = cx.default_global::<Slots>().map.get_mut(&id) {
            slot.edit_task = Some(task);
        }
    } else if !scroll_pending {
        let weak = editor.clone();
        let task = cx.spawn(async move |cx| {
            cx.background_executor().timer(SCROLL_CHECK).await;
            let _ = cx.update(|cx| {
                if let Some(e) = weak.upgrade()
                    && let Some(slot) = cx.default_global::<Slots>().map.get_mut(&e.entity_id())
                    && let Some(running) = slot.scroll_task.take()
                {
                    // 도는 중인 자기 자신 — 버리지(취소) 말고 떼어 낸다
                    running.detach();
                }
                refresh(&weak, cx);
            });
        });
        if let Some(slot) = cx.default_global::<Slots>().map.get_mut(&id) {
            slot.scroll_task = Some(task);
        }
    }
}

/// 지금 상태에 맞게 다시 건다(바뀐 것이 없으면 아무것도 안 한다).
fn refresh(editor: &WeakEntity<EditorState>, cx: &mut App) {
    let Some(e) = editor.upgrade() else { return };
    let id = e.entity_id();
    let Some(owner) = cx.try_global::<Slots>().and_then(|s| s.map.get(&id)).map(|s| s.owner) else { return };
    if !enabled(owner, cx) {
        let slot = cx.default_global::<Slots>().map.get_mut(&id).unwrap();
        if slot.painted.take().is_some() || !slot.last_set.is_empty() {
            slot.last_set.clear();
            let c = slot.collection.clone();
            c.clear(cx);
        }
        return;
    }
    let rev = e.read(cx).text_revision();
    let theme_gen = cx.default_global::<Slots>().theme_gen;
    // 보이는 줄(첫 그리기 전이면 맨 위)
    let tops = e.read(cx).visible_line_tops();
    let laid_out = !tops.is_empty();
    let (first, last) = match (tops.first(), tops.last()) {
        (Some(a), Some(b)) => (a.0, b.0),
        _ => (0, 0),
    };
    let slot = cx.default_global::<Slots>().map.get_mut(&id).unwrap();
    // 그린 적 없는 편집기(뒤쪽 탭)는 처음 창(맨 위)을 그대로 둔다 — 다시 걸면 알림 → 다시 확인이 끝없이 돈다.
    // 보이게 되면 캐럿 깜빡임·스크롤 알림이 다시 확인을 부른다.
    if let Some(p) = &slot.painted
        && p.revision == rev
        && p.theme == theme_gen
        && (!laid_out
            || (first >= p.window.start + if p.window.start == 0 { 0 } else { MARGIN / 2 } && last + MARGIN / 2 <= p.window.end))
    {
        return;
    }
    // 훑기(글 판마다 한 번, 배경에서). 이 판을 아직 훑지 않았으면 지금 꾸밈(포크가 편집에 맞춰 옮긴 것)을 두고 훑은 뒤 다시 온다
    let (fences, text) = match &slot.scanned {
        Some((r, f, t)) if *r == rev => (f.clone(), t.clone()),
        _ => {
            schedule_scan(&e, cx);
            return;
        }
    };
    let window = first.saturating_sub(MARGIN)..last + MARGIN + 1;
    let theme = cx.theme().highlight_theme.clone();
    let slot = cx.default_global::<Slots>().map.get_mut(&id).unwrap();
    // 문서 전체 방식(코드 탭)은 편집기 언어가 「강조 없음」이라 문법 유무와 상관없이 정의로 칠한다(두 번 칠할 일이 없다)
    let no_grammar = |_: &str| false;
    let has_grammar: &dyn Fn(&str) -> bool = if slot.whole.is_some() { &no_grammar } else { &fence_has_grammar };
    let spans = fence_spans(text.as_str(), &fences, window.clone(), has_grammar, &mut slot.cache);
    let list = styled(spans, &theme);
    slot.painted = Some(Painted { revision: rev, theme: theme_gen, window });
    // 같은 목록이어도 다시 건다: 쉼 동안 편집기가 옮긴(또는 지운) 범위를 새로 맞춘다
    slot.last_set = list.clone();
    let c = slot.collection.clone();
    c.set(list, cx);
}

/// 이 편집기의 지금 글을 배경에서 훑는다(이미 훑는 중이면 그대로 — 끝나면 [`refresh`]가 판을 다시 보고 필요하면 또 부른다).
fn schedule_scan(e: &Entity<EditorState>, cx: &mut App) {
    let id = e.entity_id();
    if cx.try_global::<Slots>().and_then(|s| s.map.get(&id)).is_none_or(|s| s.scan_task.is_some()) {
        return;
    }
    // 글 사본은 Rope 복제(복사 없음) — 글로 펴기·훑기는 배경에서
    let (rev, rope) = (e.read(cx).text_revision(), e.read(cx).text().clone());
    let whole = cx.try_global::<Slots>().and_then(|s| s.map.get(&id)).and_then(|s| s.whole.clone());
    let weak = e.downgrade();
    let task = cx.spawn(async move |cx| {
        let (list, text) = cx
            .background_spawn(async move {
                if rope.len() > MAX_DOC_BYTES {
                    return (Vec::new(), String::new());
                }
                let text = rope.to_string();
                let list = match &whole {
                    Some(lang) => whole_fence(&text, lang),
                    None => fences(&text),
                };
                // 울타리가 없으면 글을 들고 있을 까닭이 없다
                let text = if list.is_empty() { String::new() } else { text };
                (list, text)
            })
            .await;
        cx.update(|cx| {
            if let Some(slot) = cx.default_global::<Slots>().map.get_mut(&id) {
                slot.scanned = Some((rev, Arc::new(list), Arc::new(text)));
                if let Some(t) = slot.scan_task.take() {
                    // 도는 중인 자기 자신 — 버리지(취소) 말고 떼어 낸다
                    t.detach();
                }
            }
            refresh(&weak, cx);
        });
    });
    if let Some(slot) = cx.default_global::<Slots>().map.get_mut(&id) {
        slot.scan_task = Some(task);
    }
}

/// 단 편집기 모두 다시(앱 정책이 바뀐 뒤 — 구문 강조 토글·보기 형태. 테마 전환은 저절로 따른다).
pub fn refresh_all(cx: &mut App) {
    let editors: Vec<WeakEntity<EditorState>> =
        cx.try_global::<Slots>().map(|s| s.map.values().map(|v| v.editor.clone()).collect()).unwrap_or_default();
    for e in editors {
        if let Some(id) = e.upgrade().map(|e| e.entity_id())
            && let Some(slot) = cx.default_global::<Slots>().map.get_mut(&id)
        {
            slot.painted = None;
        }
        refresh(&e, cx);
    }
}

/// 시험: 마지막으로 건 꾸밈(범위는 걸 때 기준)과 편집기가 지금 따라 옮긴 범위.
#[doc(hidden)]
pub fn painted_for_test(editor: &Entity<EditorState>, cx: &App) -> (Vec<TextDecoration>, Vec<Range<usize>>) {
    cx.try_global::<Slots>()
        .and_then(|s| s.map.get(&editor.entity_id()))
        .map(|s| (s.last_set.clone(), s.collection.get_ranges(cx)))
        .unwrap_or_default()
}

/// 시험: 이 편집기만 처음부터 다시(훑기 + 창 칠하기, 강조 기억은 둔다) — 쉼 뒤 한 번의 비용을 잰다. 훑기는 (배경 일 대신) 여기서
/// 바로 한다.
#[doc(hidden)]
pub fn rescan_for_test(editor: &Entity<EditorState>, cx: &mut App) {
    let rev = editor.read(cx).text_revision();
    let text = editor.read(cx).text().to_string();
    let list = fences(&text);
    if let Some(slot) = cx.default_global::<Slots>().map.get_mut(&editor.entity_id()) {
        slot.scanned = Some((rev, Arc::new(list), Arc::new(text)));
        slot.painted = None;
    }
    refresh(&editor.downgrade(), cx);
}

thread_local! {
    /// UI 스레드에서 글 전체를 복사한 횟수(시험).
    static UI_COPIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// 시험: UI 스레드에서 글 전체를 복사한 횟수.
#[doc(hidden)]
pub fn ui_copies_for_test() -> usize {
    UI_COPIES.with(|c| c.get())
}

/// 시험: 칠한 줄 창.
#[doc(hidden)]
pub fn window_for_test(editor: &Entity<EditorState>, cx: &App) -> Option<Range<usize>> {
    cx.try_global::<Slots>().and_then(|s| s.map.get(&editor.entity_id())).and_then(|s| s.painted.as_ref().map(|p| p.window.clone()))
}
