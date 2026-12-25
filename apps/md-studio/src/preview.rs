//! 미리보기: 포크 `TextView`(웹뷰 없음)로 Markdown 을 읽기 전용으로 그린다. 글이 바뀌면 [`DEBOUNCE`] 뒤 다시 그린다.
//!
//! 링크 규칙: `http(s)` 만 바깥 브라우저, `#제목` 은 미리보기 안, 그 밖은 열지 않는다.
//! 그림은 문서 폴더 안 로컬 파일만(네트워크 없음, 폴더 밖 `..` 금지).
//!
//! 묶음 F(미리보기 엔진): 수식·다이어그램·알림·각주·앞맺음·할 일 상자는 [`crate::preview_ext`] 확장이 그린다.
//! 자리 맞추기(원본 `LumiMD.PreviewSync`): 편집기의 맨 윗줄이 바뀌면 미리보기를 그 줄의 블록으로 굴린다(한 방향,
//! 원본과 같음). 미리보기에서 두 번 누르면 그 자리의 원문 줄로 편집기 캐럿을 옮긴다.

mod links;
pub(crate) use links::*;
mod scroll;
mod find;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use lumi_theme::TextRoleExt as _;
use gpui_kit::component::input::{EditorState, InputEvent, InputState};
use gpui_kit::component::text::{RangeHighlight, TextView, TextViewState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use md_studio_preview::blocks::{self, BlockMap};
use md_studio_preview::segment::SegmentIndex;
use md_studio_preview::view_window::{self, ViewPlan};

/// 입력이 멈추고 다시 그리기까지.
pub const DEBOUNCE: Duration = Duration::from_millis(250);

/// 블록 높이 「모두 재기」 한 프레임 예산(나머지는 다음 프레임에 이어 잰다 — 포크 `TextViewState::set_measure_budget`).
pub(crate) const MEASURE_BUDGET: Duration = Duration::from_millis(8);

/// 편집기 맨 윗줄을 지켜보는 간격(원본 PreviewSync 의 시계).
const SYNC_TICK: Duration = Duration::from_millis(120);
/// 보이지 않는 미리 보기의 틱(보이게 되기만 기다린다).
const SYNC_TICK_HIDDEN: Duration = Duration::from_millis(600);
/// 통째로 그리는 문서도 이 줄 수 이상이면 문서 줄 기준 스크롤바를 쓴다.
const BAR_MIN_LINES: usize = 300;
/// 구간 보기(큰 문서)의 맞추기 간격.
const SYNC_TICK_WINDOW: Duration = Duration::from_millis(40);

thread_local! {
    /// 창마다 문서 영역이 그려진 횟수(창 그리기마다 하나 — 그 창의 `DocArea` 가 그릴 때 올린다). 미리보기가 **자기 창의** 마지막
    /// 그리기 차례에 함께 그려졌으면 보이는 것이다(편집기만 보기·배경 탭의 미리보기는 그려지지 않는다). 시각이 아니라 차례라서 한동안
    /// 그리기가 없어도 그대로다. 문서 영역이 없는 창(미러 창 등)은 차례가 오르지 않으므로 그 창의 미리보기는 늘 보이는 것으로 본다.
    static FRAMES: std::cell::RefCell<std::collections::HashMap<WindowId, u64>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// 이 창의 문서 영역이 그려진다(`DocArea::render`).
pub(crate) fn mark_frame(window: &Window) {
    let id = window.window_handle().window_id();
    FRAMES.with(|f| {
        let mut f = f.borrow_mut();
        let n = f.entry(id).or_insert(0);
        *n = n.wrapping_add(1);
    });
}

/// 그 창의 그리기 차례(문서 영역이 없는 창은 0).
fn frame_of(id: WindowId) -> u64 {
    FRAMES.with(|f| f.borrow().get(&id).copied().unwrap_or(0))
}

/// 링크를 누르면 할 일.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkAction {
    External(String),
    Anchor(String),
    Blocked,
}

/// 미리보기에 보낼 글: ```` ```content ```` 울타리를 마크다운으로 열고(원본 `MdUnwrapContentFences`), 확장 문법의 블록 갈래
/// (`:::` 상자 → `lumi-box` 울타리, `%%` 여러 줄 주석 → 공백, `md_studio_preview::syntax_ext::prepare_blocks`)를 다듬는다.
/// 줄 수가 같으므로 블록 지도·줄 동기화는 원문 줄 번호 그대로 맞는다(바이트 자리는 [`Preview::doc_offset`] 이 원문으로 옮긴다).
/// 홀로 선 `\r`(옛 맥 줄 끝)은 공백 한 바이트로 바꾼다(`md_studio_preview::safe::lone_cr_to_space` — 편집기는 `\n` 만 줄로 센다.
/// 그대로 두면 포크 TextView 가 줄로 읽어 블록 줄 번호가 어긋나고 구간 보기가 통째 파싱이 됐다, docs/93 재점검 2).
pub(crate) fn prepared(text: &str) -> std::borrow::Cow<'_, str> {
    use std::borrow::Cow;
    let text = match md_studio_preview::safe::lone_cr_to_space(text) {
        Cow::Borrowed(t) => t,
        Cow::Owned(t) => return Cow::Owned(prepared(&t).into_owned()),
    };
    match md_studio_structure::fences::unwrap_content_fences(text) {
        Cow::Borrowed(s) => md_studio_preview::syntax_ext::prepare_blocks(s),
        Cow::Owned(s) => match md_studio_preview::syntax_ext::prepare_blocks(&s) {
            Cow::Borrowed(_) => Cow::Owned(s),
            Cow::Owned(t) => Cow::Owned(t),
        },
    }
}

/// 큰 문서의 구간 보기(`md_studio_preview::view_window`): 지금 글·자를 자리 표·지금 미리보기에 넣은 구간.
struct WinView {
    /// 미리보기용으로 연 글 전체(`prepared`).
    doc: Arc<String>,
    index: Arc<SegmentIndex>,
    plan: ViewPlan,
}

// 읽는 동안 키보드로 굴리기(미리보기만 보기·나란히 보기에서 미리보기를 누르면 초점이 온다).
gpui_kit::actions!(md_preview, [LineUp, LineDown, PageUp, PageDown, ToTop, ToBottom]);

const KEY_CONTEXT: &str = "MdPreview";

/// 미리보기 키 묶음(창 문맥 `MdPreview` 에만).
pub(crate) fn register_handlers(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", LineUp, Some(KEY_CONTEXT)),
        KeyBinding::new("down", LineDown, Some(KEY_CONTEXT)),
        KeyBinding::new("pageup", PageUp, Some(KEY_CONTEXT)),
        KeyBinding::new("pagedown", PageDown, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-space", PageUp, Some(KEY_CONTEXT)),
        KeyBinding::new("space", PageDown, Some(KEY_CONTEXT)),
        KeyBinding::new("home", ToTop, Some(KEY_CONTEXT)),
        KeyBinding::new("end", ToBottom, Some(KEY_CONTEXT)),
    ]);
}

pub struct Preview {
    focus: FocusHandle,
    doc: Entity<TextViewState>,
    editor: WeakEntity<EditorState>,
    dir: Option<PathBuf>,
    /// 지금 보이는 원문. 큰 글의 사본을 UI 스레드에서 여러 번 만들지 않도록 나눠 쓴다(`Arc`).
    shown: Arc<String>,
    /// 작은 문서에서 미리보기에 넣은 다듬은 글(`prepared` 가 원문과 다를 때만 — 자리를 원문으로 옮길 때 쓴다).
    ready: Option<Arc<String>>,
    /// 마지막으로 본 편집기 글 번호(캐럿·스크롤 알림에는 다시 만들지 않는다).
    seen_rev: u64,
    side: Option<Task<()>>,
    pending: Option<Task<()>>,
    /// 확장이 함께 쓰는 상태(그림 캐시·각주 번호).
    ext: Arc<crate::preview_ext::Ctx>,
    /// 맨 위 블록 지도(자리 맞추기·각주 찾기).
    blocks: BlockMap,
    /// 마지막으로 맞춘 편집기 맨 윗줄.
    synced_line: Option<usize>,
    /// 마우스가 미리보기 위에 있다(미리보기 → 편집기 맞추기는 사람이 미리보기를 굴릴 때만).
    hovered: bool,
    /// 마지막으로 본 미리보기 맨 위 블록.
    preview_top: Option<usize>,
    /// 우리가 미리보기를 굴린 뒤 잠깐은 미리보기 쪽 움직임을 사람 것으로 보지 않는다.
    quiet_until: Option<std::time::Instant>,
    /// 구간 보기에서 키보드로 굴렸다: 마우스가 위에 없어도 사람 손 굴리기로 보고 편집기·구간을 따라오게 한다(미리보기만 보기에서
    /// End 로 먼 빈 칸까지 가면 그 둘레로 구간을 다시 만들지 않아 빈 화면이 남던 것).
    key_scrolled: bool,
    /// 미리보기만 보기에서 휠로 굴렸다: 맞춘 줄이 비워져도(블록 지도를 다 만든 직후 등) 숨은 편집기의 옛 줄로 되돌리지 않는다.
    wheel_scrolled: bool,
    /// 이 미리보기를 가진 탭(미리보기만 보기 깃발을 본다 — 편집기가 숨으면 편집기 맨 윗줄은 숨기 전 그대로 멈춰 있다).
    owner_tab: Option<EntityId>,
    /// 큰 문서면 구간 보기(작은 문서는 `None` — 예전처럼 통째로).
    win: Option<WinView>,
    /// 구간 보기를 만드는 배경 작업(새 것이 오면 앞 것은 버린다).
    win_job: Option<Task<()>>,
    win_gen: u64,
    /// 구간을 바꾼 뒤 미리보기를 이 문서 줄로 굴린다(파싱 결과가 들어오면).
    pending_line: Option<usize>,
    /// 빈 칸 높이 어림(문서 한 줄 = px) — 그려 본 구간으로 고친다.
    px_per_line: f32,
    /// 한 줄 높이 어림을 한 번 맞췄다(구간을 다시 만들 때마다 고치면 빈 칸 높이가 바뀌어 스크롤바 썸네일이 흔들린다).
    ppl_fixed: bool,
    /// 우리가 편집기를 굴려 둔 자리(스크롤 y). 편집기가 그대로면 맨 윗줄이 줄 × 줄 높이 어림과 달라도(감긴 줄) 다시 맞추지 않는다.
    editor_set_y: Option<f32>,
    /// 구간 보기의 스크롤바 손잡이(문서 줄 번호 기준, preview_bar.rs).
    bar: crate::preview_bar::LineBar,
    /// 미리보기 안 찾기(미리보기만 보기에서 편집기가 없을 때 — 찾기 줄·강조·다음/이전).
    find: Option<FindState>,
    /// 마지막으로 그려진 (창, 그 창의 문서 영역 그리기 차례)(보이는가 — 큰 글은 숨은 동안 다시 만들지 않는다, [`Self::visible`]).
    last_render: Option<(WindowId, u64)>,
    /// 숨은 동안 글이 바뀌었다(보이게 되면 한 번 다시 만든다).
    stale: bool,
    /// 큰 글 각주 번호: 구간 결과 기억·지금 작업의 그만두기 깃발.
    notes_cache: Arc<std::sync::Mutex<md_studio_preview::footnote::SegCache>>,
    notes_cancel: Arc<std::sync::atomic::AtomicBool>,
    _sync: Task<()>,
    _sub: Subscription,
    _doc_sub: Subscription,
    /// 마우스가 올라간 링크 주소(이 미리보기 위에 있을 때만) — 아래 왼쪽에 띄운다.
    link_url: Option<SharedString>,
    _link_sub: Subscription,
}

/// 키보드 굴리기 단위.
enum KeyStep {
    Lines(i32),
    /// 쪽: 1 = 아래, -1 = 위.
    Page(i32),
    Top,
    Bottom,
}

/// 위·아래 키 한 번에 굴리는 높이(약 두 줄).
const KEY_LINE_PX: f32 = 40.;

/// 미리보기 안 찾기 상태.
struct FindState {
    input: Entity<InputState>,
    query: String,
    /// 그려진 글(rendered_text) 안 찾은 자리.
    matches: Vec<std::ops::Range<usize>>,
    current: usize,
    _sub: Subscription,
}

/// 미리보기 모양(소스 편집기 색·표 모양)을 TextView 에 입힌다. 바깥 문서와 알림·details·각주·`:::` 상자 안 중첩 TextView 가 같이 쓴다
/// (중첩이 빠지면 안쪽 표가 칸을 가득 채우고 칸 여백도 포크 기본 12px 이 됐다, docs/98 6.3).
pub(crate) fn apply_look(view: TextView, cx: &App) -> TextView {
    let look = crate::look_prefs::preview(cx);
    // 표 열 폭·칸 접기(원본 `LumiMD.LiveTable` 의 맞추기·접기 규칙은 포크 표 그리기가 같은 규칙으로 한다 — 여기는 고르기만)
    // 소스 편집기 사용자 색(설정 「구문 색」)을 미리보기에도(원본 `ApplyViewerSyntaxColors` — 「소스에디터와 미리보기의 색을 맞춰야
    // 한다」, docs/80 P1): 제목 1~6·링크 글자색, 코드 블록·인라인 코드 바탕. 비운 칸·구문 강조 끔이면 테마 색 그대로.
    let colors = crate::source_colors::for_preview(cx);
    // 탭은 다음 탭 위치까지(편집기와 같은 간격 — 설정 「탭 폭」, 원문 탭은 그대로: 포크 gpui lumi_tab_stops.rs, docs/99 「탭 폭」)
    let tab_width = lumi_shell::app_prefs::<crate::Prefs>(cx).map_or(4, |p| p.document.tab_width).max(1);
    let view = view.lumi_text_colors(colors.text).tab_size(tab_width);
    let mut style: Option<gpui_kit::component::text::TextViewStyle> = None;
    if let Some(bg) = colors.code_block {
        style = Some(style.unwrap_or_default().code_block(StyleRefinement::default().bg(bg)));
    }
    if let Some(bg) = colors.inline_code {
        style = Some(style.unwrap_or_default().inline_code(HighlightStyle { background_color: Some(bg), ..Default::default() }));
    }
    // 표 모양은 원본 미리보기(sc-mdview `.md-view table`, docs/80 9절): 내용 폭·넓으면 가로로 굴림(잘라 내지 않음)·머리글 한 줄·
    // 빈 머리글 행 빼기(포크 `TableLook`), 칸 여백 4px 8px, 머리글 = 글자색 6% 음영 + 굵게(600), 표 바탕 = 문서 바탕.
    let (scroll, nowrap, word_floor) = look.table_layout();
    let view = {
        let mut table = StyleRefinement::default().bg(gpui::transparent_black());
        if scroll {
            table.overflow.x = Some(Overflow::Scroll);
        }
        let mut cell = StyleRefinement::default().px(px(8.)).py(px(4.));
        if nowrap {
            cell.text.white_space = Some(WhiteSpace::Nowrap);
        }
        let head = StyleRefinement::default().bg(cx.theme().foreground.opacity(0.06)).font_weight(gpui::FontWeight::BOLD);
        style = Some(style.unwrap_or_default().table(table).table_head(head).table_cell(cell));
        view.lumi_table_look(gpui_kit::component::text::TableLook { word_floor, ..gpui_kit::component::text::TableLook::ORIGINAL })
    };
    match style {
        Some(s) => view.style(s),
        None => view,
    }
}

/// 찾은 자리 상한(강조를 칠하는 비용).
const FIND_LIMIT: usize = 2_000;

impl Preview {
    pub fn new(editor: &Entity<EditorState>, dir: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        // 큰 글은 처음 보일 때 만든다(편집기만 보기·배경 탭으로 연 큰 문서에 미리보기 일을 하지 않게)
        let big = editor.read(cx).text().len() >= view_window::MIN_BYTES;
        let text = if big { String::new() } else { editor.read(cx).value().to_string() };
        // 글은 아래 `show` 가 넣는다(큰 문서는 구간만 — 통째로 넣으면 배경 파싱만 수 초)
        let doc = cx.new(|cx| {
            let mut s = TextViewState::markdown("", cx);
            // 블록 높이 재기를 프레임마다 나눠 한다(블록 2천 개 문서를 보이거나 다시 파싱할 때 한 프레임에 1~2.5 초 멈추던 것)
            // (측정 비교용: 추적의 `MDSTUDIO_TRACE_NOBUDGET` 이면 예전처럼 한 프레임에 모두)
            if std::env::var_os("MDSTUDIO_TRACE_NOBUDGET").is_none() {
                s.set_measure_budget(Some(MEASURE_BUDGET));
            }
            s
        });
        let ext = crate::preview_ext::Ctx::new(cx.entity().downgrade(), doc.downgrade(), dir.clone());
        // `set_value` 는 Change 를 내지 않으므로 observe 로 받는다
        let sub = cx.observe(editor, |this: &mut Self, _, cx| this.schedule(cx));
        // 파싱 결과가 들어오면: 구간을 바꾼 뒤 기다리던 자리로 굴린다. 측정(추적이 켜졌을 때만 적힌다): 블록 수가 바뀐 때
        let mut last_count = usize::MAX;
        let doc_sub = cx.observe(&doc, move |this: &mut Self, doc, cx| {
            let n = doc.read(cx).list_state().item_count();
            if n != last_count {
                last_count = n;
                crate::startup_trace::mark(&format!("preview: view blocks {n}"));
            }
            this.scroll_pending(cx);
        });
        let sync = cx.spawn(async move |this, cx| {
            loop {
                // 구간 보기는 스크롤바를 끌어 빈 칸에 닿았을 때 빨리 따라가도록 더 자주 본다
                // 보이지 않는 미리 보기(다른 탭·미리 보기 끔)는 맞출 것이 없다 — 느리게 돌며 보이게 되기만 기다린다(탭이 많으면
                // 탭마다 0.12초 타이머가 UI 스레드를 계속 깨웠다, 2026-11-11 검토)
                let tick = this
                    .update(cx, |p, _| {
                        if !p.visible() {
                            SYNC_TICK_HIDDEN
                        } else if p.win.is_some() {
                            SYNC_TICK_WINDOW
                        } else {
                            SYNC_TICK
                        }
                    })
                    .unwrap_or(SYNC_TICK);
                cx.background_executor().timer(tick).await;
                if this.update(cx, |p, cx| p.sync_scroll(cx)).is_err() {
                    break;
                }
            }
        });
        let mut this = Self {
            focus: cx.focus_handle(),
            doc,
            editor: editor.downgrade(),
            dir,
            shown: Default::default(),
            ready: None,
            seen_rev: editor.read(cx).text_revision(),
            pending: None,
            side: None,
            ext,
            blocks: BlockMap::default(),
            synced_line: None,
            hovered: false,
            preview_top: None,
            quiet_until: None,
            wheel_scrolled: false,
            key_scrolled: false,
            owner_tab: None,
            win: None,
            win_job: None,
            win_gen: 0,
            pending_line: None,
            px_per_line: view_window::DEFAULT_PX_PER_LINE,
            ppl_fixed: false,
            editor_set_y: None,
            bar: Default::default(),
            find: None,
            last_render: None,
            stale: big,
            notes_cache: Default::default(),
            notes_cancel: Default::default(),
            _sync: sync,
            _sub: sub,
            _doc_sub: doc_sub,
            link_url: None,
            // 포크 `Inline` 이 링크 안팎이 바뀔 때 전역을 갱신한다. 다른 창·다른 미리보기 위의 링크는 `hovered` 로 거른다.
            _link_sub: cx.observe_global::<gpui_kit::component::text::HoveredLink>(|this: &mut Self, cx| {
                let url = gpui_kit::component::text::hovered_link(cx).filter(|_| this.hovered);
                if this.link_url != url {
                    this.link_url = url;
                    cx.notify();
                }
            }),
        };
        if !big {
            this.show(Arc::new(text), false, cx);
        }
        this
    }

    /// 탭 안 미리보기(새 창 미러가 아니다): 그 탭이 미리보기만 보기인지 본다.
    pub(crate) fn owned_by(mut self, tab: EntityId) -> Self {
        self.owner_tab = Some(tab);
        self
    }

    /// 글을 미리보기에 넣는다. 작은 문서는 통째로(예전 그대로), 큰 문서([`view_window::MIN_BYTES`] 이상)는 편집기 맨 윗줄 둘레
    /// 구간만 + 먼 곳은 어림 높이 빈 칸으로(자를 자리 표·구간은 배경에서). `force` 면 같은 글이라도 다시 파싱한다(그림·설정).
    fn show(&mut self, text: Arc<String>, force: bool, cx: &mut Context<Self>) {
        let started = std::time::Instant::now();
        self.synced_line = None;
        // 약어 정의(docs/80 P1)는 문서 전체 원문에서 — 다듬은 글에서는 정의 줄이 공백이고, 큰 문서 구간에는 정의가 없을 수 있다.
        // `*[` 가 없으면 훑지 않는다(memchr 한 번).
        self.ext.set_abbrs_from(&text);
        if !view_window::wants_window(&text) {
            let ready = prepared(&text).into_owned();
            self.ready = (ready != *text).then(|| Arc::new(ready.clone()));
            self.shown = text;
            self.win = None;
            self.ppl_fixed = false;
            self.win_job = None;
            self.pending_line = None;
            if force {
                self.doc.update(cx, |d, cx| d.set_text("", cx));
            }
            self.doc.update(cx, |d, cx| d.set_text(&ready, cx));
            self.rebuild_side(ready, cx);
        } else {
            // 문서 전체 블록 지도는 만들지 않는다(구간 보기는 항목 표를 따로 가진다). 각주 번호만 문서 전체로 — 각주가 있을 때만
            // 큰 글을 미리보기용으로 여는 일(`prepared`)·자를 자리 표는 배경에서(UI 스레드는 사본 하나만)
            self.blocks = BlockMap::default();
            self.ready = None;
            let raw = text.clone();
            self.shown = text;
            self.rebuild_footnotes(raw.clone(), cx);
            let line = self.pending_line.or_else(|| self.editor_top(cx)).unwrap_or(0);
            self.rebuild_window(raw, None, line, force, cx);
        }
        crate::startup_trace::mark(&format!("preview show (UI) {:.1} ms", started.elapsed().as_secs_f64() * 1000.0));
        cx.notify();
    }

    /// 블록 지도·각주 표는 글 전체를 한 번 파싱해야 해서 큰 문서에서는 몇 초가 걸린다 → 배경 스레드에서 만들고, 다 되면 바꾼다
    /// (그 사이 블록 수가 안 맞으면 스크롤 동기화는 멈춰 있다). 새 글이 오면 앞 작업은 버린다.
    fn rebuild_side(&mut self, ready: String, cx: &mut Context<Self>) {
        self.side = Some(cx.spawn(async move |this, cx| {
            let built = cx.background_executor().spawn(async move { md_studio_preview::build_side(&ready) }).await;
            crate::startup_trace::mark("preview block/footnote background build done");
            let _ = this.update(cx, |this, cx| {
                *this.ext.footnotes.write().unwrap_or_else(|e| e.into_inner()) = built.0;
                this.blocks = built.1;
                this.synced_line = None;
                cx.notify();
            });
        }));
    }

    /// 큰 문서의 각주 번호(문서 전체 차례): 각주 모양이 있을 때만 배경에서. 통째 파싱(8.8 MB 약 8초, 29 MB 100초 — 선형보다
    /// 느리다) 대신 안전한 시작 줄로 자른 구간 중 각주 모양이 있는 것만 파싱해 합친다(`Footnotes::build_segmented`, 결과는 같다 —
    /// 시험). 구간 결과는 판 사이에 기억해 고친 구간만 다시 파싱하고, 새 글이 오면 앞 작업은 그만둔다(깃발).
    fn rebuild_footnotes(&mut self, raw: Arc<String>, cx: &mut Context<Self>) {
        use std::sync::atomic::{AtomicBool, Ordering};
        self.notes_cancel.store(true, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        self.notes_cancel = cancel.clone();
        let cache = self.notes_cache.clone();
        self.side = Some(cx.spawn(async move |this, cx| {
            let notes = cx
                .background_executor()
                .spawn(async move {
                    if !raw.contains("[^") {
                        return Some(Default::default());
                    }
                    let ready = prepared(&raw);
                    let index = SegmentIndex::new(&ready);
                    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
                    md_studio_preview::footnote::Footnotes::build_segmented(&ready, &index, md_studio_preview::footnote::SEGMENT_BYTES, &mut cache, &cancel)
                })
                .await;
            // 그만둔 작업(새 글이 왔다)은 결과가 없다
            let Some(notes) = notes else { return };
            let _ = this.update(cx, |this, cx| {
                *this.ext.footnotes.write().unwrap_or_else(|e| e.into_inner()) = notes;
                this.doc.update(cx, |d, cx| d.invalidate_inline_layout(cx));
            });
        }));
    }

    /// 구간 보기를 문서 줄 `line` 둘레로 (다시) 만든다: 자를 자리 표(없으면)·구간 글을 배경에서, 다 되면 미리보기에 넣고 그 줄로 굴린다.
    /// `index` 가 없으면 `doc` 은 편집기 원문이다(배경에서 `prepared` 로 열고 표를 만든다), 있으면 이미 연 글과 그 표.
    fn rebuild_window(&mut self, doc: Arc<String>, index: Option<Arc<SegmentIndex>>, line: usize, force: bool, cx: &mut Context<Self>) {
        self.measure_px_per_line(cx);
        self.win_gen += 1;
        let job = self.win_gen;
        let rows = self.editor_rows(cx);
        let ppl = self.px_per_line;
        self.pending_line = Some(line);
        self.win_job = Some(cx.spawn(async move |this, cx| {
            let started = std::time::Instant::now();
            let (doc, index, plan) = cx
                .background_executor()
                .spawn(async move {
                    let (doc, index) = match index {
                        Some(i) => (doc, i),
                        None => {
                            // 다듬을 것이 없으면(대부분) 원문을 그대로 함께 쓴다 — 전에는 늘 사본을 만들어 100 MB 문서에서 100 MB 를 더 쥐었다
                            let ready = match prepared(&doc) {
                                std::borrow::Cow::Borrowed(_) => doc.clone(),
                                std::borrow::Cow::Owned(s) => Arc::new(s),
                            };
                            let i = Arc::new(SegmentIndex::new(&ready));
                            (ready, i)
                        }
                    };
                    let plan = view_window::plan_around(&doc, &index, line, rows, ppl);
                    (doc, index, plan)
                })
                .await;
            crate::startup_trace::mark(&format!(
                "preview window: lines {}..{} of {}, view {} KB, background {:.1} ms",
                plan.seg.start_line,
                plan.seg.end_line,
                plan.doc_lines,
                plan.text.len() / 1024,
                started.elapsed().as_secs_f64() * 1000.0
            ));
            let _ = this.update(cx, |this, cx| {
                if this.win_gen != job {
                    return;
                }
                this.win_job = None;
                if force {
                    this.doc.update(cx, |d, cx| d.set_text("", cx));
                }
                this.doc.update(cx, |d, cx| d.set_text(&plan.text, cx));
                this.win = Some(WinView { doc, index, plan });
                this.preview_top = None;
                this.scroll_pending(cx);
                cx.notify();
            });
        }));
    }

    /// 그려 본 구간의 높이로 빈 칸 어림 높이(한 줄 = px)를 고친다(모든 블록을 재는 목록일 때만 — 블록 5,000 개 미만).
    fn measure_px_per_line(&mut self, cx: &App) {
        if self.ppl_fixed {
            return;
        }
        let Some(w) = &self.win else { return };
        let list = self.doc.read(cx).list_state();
        if list.item_count() != w.plan.blocks.len() || list.item_count() == 0 || list.item_count() >= 5_000 {
            return;
        }
        let total = list.max_offset_for_scrollbar().y + list.viewport_bounds().size.height;
        let far = w.plan.seg.start_line + w.plan.doc_lines.saturating_sub(w.plan.seg.end_line);
        if let Some(v) = w.plan.measured_px_per_line(f32::from(total) - far as f32 * w.plan.px_per_line) {
            self.px_per_line = v;
            self.ppl_fixed = true;
        }
    }

    /// 구간을 바꾼 뒤 기다리던 줄로 미리보기를 굴린다(새 구간 글이 파싱되어 항목 수가 맞을 때).
    fn scroll_pending(&mut self, cx: &mut Context<Self>) {
        let Some(line) = self.pending_line else { return };
        if self.win_job.is_some() {
            return;
        }
        let count = self.doc.read(cx).list_state().item_count();
        let Some((ix, frac)) = self.win.as_ref().filter(|w| count == w.plan.blocks.len() && count > 0).and_then(|w| w.plan.blocks.block_for_line(line)) else {
            return;
        };
        self.pending_line = None;
        self.quiet_until = Some(std::time::Instant::now() + std::time::Duration::from_millis(400));
        self.preview_top = None;
        self.scroll_to_block(ix, if line == 0 { 0.0 } else { frac }, cx);
    }

    /// 미리보기 항목 ↔ 문서 줄 표(구간 보기면 그 구간의 표, 아니면 문서 전체 블록 지도).
    fn item_map(&self) -> &BlockMap {
        match &self.win {
            Some(w) => &w.plan.blocks,
            None => &self.blocks,
        }
    }

    /// 미리보기 글 자리 → 원문 자리(구간 보기면 구간 안만). 다듬은 글(`prepared` — `:::` 상자 울타리 등)은 줄 수가 같으므로
    /// 같은 줄·같은 칸으로 원문에 옮긴다(`syntax_ext::map_offset`).
    fn doc_offset(&self, view: usize) -> Option<usize> {
        let (at, ready) = match &self.win {
            Some(w) => (w.plan.doc_offset(view)?, Some(&w.doc)),
            None => (view, self.ready.as_ref()),
        };
        Some(match ready {
            Some(r) => md_studio_preview::syntax_ext::map_offset(r, &self.shown, at),
            None => at,
        })
    }

    /// 편집기 맨 윗줄.
    fn editor_top(&self, cx: &App) -> Option<usize> {
        let editor = self.editor.upgrade()?;
        let e = editor.read(cx);
        let scroll = e.scroll_offset().y;
        let lh = e.line_height().unwrap_or(px(16.));
        let tops = e.visible_line_tops();
        tops.iter().find(|(_, y)| *y + scroll > -lh * 0.5).or(tops.first()).map(|(l, _)| *l)
    }

    /// 편집기에 보이는 줄 수(구간 크기를 정할 때).
    fn editor_rows(&self, cx: &App) -> usize {
        self.editor.upgrade().map(|e| e.read(cx).visible_line_tops().len()).filter(|&n| n > 0).unwrap_or(60)
    }

    /// 문서 줄 `line` 을 미리보기 맨 위로(구간 밖이면 그 둘레로 구간을 다시 만든 뒤).
    fn show_line(&mut self, line: usize, cx: &mut Context<Self>) {
        match &self.win {
            Some(w) if !w.plan.covers(line, view_window::SLACK_LINES) => {
                let (doc, index) = (w.doc.clone(), w.index.clone());
                self.rebuild_window(doc, Some(index), line, false, cx);
            }
            _ => {
                if let Some((ix, frac)) = self.item_map().block_for_line(line) {
                    self.scroll_to_block(ix, frac, cx);
                }
            }
        }
    }

    /// 구간 보기: 미리보기에 넣은 구간(시험).
    #[cfg(test)]
    pub(crate) fn window_for_test(&self) -> Option<&ViewPlan> {
        self.win.as_ref().filter(|_| self.win_job.is_none()).map(|w| &w.plan)
    }

    /// 미리보기 내용 전체 높이(목록 총 높이, 시험) — 줄바꿈이 달라지면 변한다.
    #[cfg(test)]
    pub(crate) fn content_height_for_test(&self, cx: &App) -> f32 {
        let l = self.doc.read(cx).list_state().clone();
        f32::from(l.max_offset_for_scrollbar().y + l.viewport_bounds().size.height)
    }

    /// 미리보기가 그린 글(시험).
    #[cfg(test)]
    pub(crate) fn rendered_for_test(&self, cx: &App) -> String {
        self.doc.read(cx).rendered_text().as_str().to_string()
    }

    /// 미리보기 글 상태(시험 — 범위 강조로 글자 자리 재기·고른 글 읽기).
    #[cfg(test)]
    pub(crate) fn doc_for_test(&self) -> Entity<TextViewState> {
        self.doc.clone()
    }

    /// 미리보기 맨 위 항목(시험).
    #[cfg(test)]
    pub(crate) fn top_item_for_test(&self, cx: &App) -> usize {
        self.doc.read(cx).list_state().logical_scroll_top().item_ix
    }

    /// 미리보기 목록을 항목 `ix` 의 `frac` 자리로 굴린다(시험: 스크롤바 끌기 흉내 — 마우스가 미리보기 위에 있지 않다).
    #[cfg(test)]
    pub(crate) fn scroll_list_for_test(&mut self, ix: usize, frac: f32, cx: &mut Context<Self>) {
        self.scroll_to_block(ix, frac, cx);
    }

    /// 스크롤바 막대 측정(시험): (썸네일 위치 0..=1, 끌고 있다, 지금 맨 위 줄, 줄 수).
    #[cfg(test)]
    pub(crate) fn bar_for_test(&self) -> (f32, bool, f32, usize) {
        self.bar.probe()
    }

    /// 굴리기 기다림이 없다(시험).
    #[cfg(test)]
    pub(crate) fn settled_for_test(&self, cx: &App) -> bool {
        self.pending_line.is_none() && self.win_job.is_none() && self.win.as_ref().is_some_and(|w| w.plan.blocks.len() == self.doc.read(cx).list_state().item_count())
    }

    /// 측정(`startup_trace::drive_preview`): 미리보기가 지금 글을 다 그릴 준비가 됐는가(기다리는 다시 만들기·구간 작업·굴리기 없음,
    /// 블록이 있다)와 블록 수·구간(줄).
    pub(crate) fn trace_state(&self, cx: &App) -> (bool, usize, Option<(usize, usize)>) {
        let count = self.doc.read(cx).list_state().item_count();
        let win_ok = self.win.as_ref().is_none_or(|w| w.plan.blocks.len() == count);
        let ready = count > 0 && !self.stale && self.pending.is_none() && self.win_job.is_none() && self.pending_line.is_none() && win_ok;
        (ready, count, self.win.as_ref().map(|w| (w.plan.seg.start_line, w.plan.seg.end_line)))
    }

    /// 측정: 키보드 굴리기(0 = 쪽 아래, 1 = 끝, 2 = 처음).
    pub(crate) fn trace_key(&mut self, what: u8, cx: &mut Context<Self>) {
        self.key_scroll(
            match what {
                0 => KeyStep::Page(1),
                1 => KeyStep::Bottom,
                _ => KeyStep::Top,
            },
            cx,
        );
    }

    /// 저장 위치가 바뀌면 그림 기준 폴더도 바뀐다.
    pub fn set_dir(&mut self, dir: Option<PathBuf>, cx: &mut Context<Self>) {
        if self.dir != dir {
            self.dir = dir.clone();
            *self.ext.dir.write().unwrap_or_else(|e| e.into_inner()) = dir;
            // 같은 글이라도 그림을 다시 읽게 한다
            let text = std::mem::take(&mut self.shown);
            self.show(text, true, cx);
        }
    }

    /// 미리보기가 지금 보이는 원문(시험이 「미리보기가 따라왔다」를 기다린다).
    #[cfg(test)]
    pub(crate) fn shown_for_test(&self) -> &str {
        &self.shown
    }

    /// 블록 높이 재기 시간 예산(시험).
    #[cfg(test)]
    pub(crate) fn measure_budget_for_test(&self, cx: &App) -> Option<Duration> {
        self.doc.read(cx).measure_budget()
    }

    /// 지금 약어 정의(시험, docs/80 P1).
    #[cfg(test)]
    pub(crate) fn abbrs_for_test(&self) -> Arc<md_studio_preview::syntax_ext::Abbrs> {
        self.ext.abbrs()
    }

    /// 미리보기 블록 수(시험).
    #[cfg(test)]
    pub(crate) fn block_count_for_test(&self, cx: &App) -> usize {
        self.doc.read(cx).list_state().item_count()
    }

    /// 같은 글을 다시 파싱해 그린다(미리보기 설정·끌어온 파일이 바뀐 뒤, 묶음 N).
    pub(crate) fn reload(&mut self, cx: &mut Context<Self>) {
        let text = std::mem::take(&mut self.shown);
        self.show(text, true, cx);
    }

    fn schedule(&mut self, cx: &mut Context<Self>) {
        // 글이 그대로면(캐럿 이동·스크롤) 다시 만들 것이 없다
        if let Some(e) = self.editor.upgrade() {
            let rev = e.read(cx).text_revision();
            if rev == self.seen_rev {
                return;
            }
            self.seen_rev = rev;
        }
        self.pending = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            let _ = this.update(cx, |this, cx| this.refresh(cx));
        }));
    }

    /// 자기 창의 마지막 그리기 차례에 함께 그려졌다(= 화면에 보인다). 숨은 미리보기(편집기만 보기·배경 탭)는 그려지지 않는다.
    /// 다른 창(미러 창)의 그리기는 이 미리보기를 숨은 것으로 만들지 않는다.
    fn visible(&self) -> bool {
        self.last_render.is_some_and(|(w, f)| frame_of(w) == f)
    }

    /// 숨어 있다: 다시 만들기·자리 맞추기를 미룬다(보이게 되면 그릴 때 한 번). 큰 글만 미루던 것을 작은 글에도 —
    /// 편집기만 보기·배경 탭에서도 256KB 미만 문서는 쉼마다 통째로 파싱했다(64KiB 38~108ms, 250KiB 246~298ms, docs/94 속도 8).
    /// 숨은 미리보기의 블록 지도·각주 번호를 읽는 곳은 없다(맞추기 틱도 숨으면 쉰다, 표·할 일 도구는 미리보기 화면에서만 부른다).
    fn idle_hidden(&self) -> bool {
        !self.visible()
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.pending = None;
        if self.idle_hidden() {
            self.stale = true;
            return;
        }
        let Some(editor) = self.editor.upgrade() else { return };
        if editor.read(cx).text().len() >= view_window::MIN_BYTES {
            // 큰 글: 글로 펴기(수십 MB 사본)와 「같은 글인가」 견줌을 배경에서 — 예전에는 UI 스레드에서 사본 둘 + 견줌 하나로
            // 쉼마다 화면이 멈췄다(41 MB 에서 121 ms, 2026-11-12 측정). 그 사이 `pending` 이 차 있어 「준비됨」이 아니다.
            let (rope, old) = (editor.read(cx).text().clone(), self.shown.clone());
            self.pending = Some(cx.spawn(async move |this, cx| {
                let text = cx
                    .background_executor()
                    .spawn(async move {
                        let text = rope.to_string();
                        (text != *old).then(|| Arc::new(text))
                    })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.pending = None;
                    if let Some(text) = text {
                        this.show(text, false, cx);
                    }
                    cx.notify();
                });
            }));
            return;
        }
        let text = editor.read(cx).value().to_string();
        if text == *self.shown {
            return;
        }
        // 블록이 바뀌었으니 다음 틱에 다시 맞춘다(`show` 가 지운다)
        self.show(Arc::new(text), false, cx);
    }

    /// 링크를 누름: `#앵커` 는 미리보기 안, 문서·위키링크·그림은 편집기 Ctrl+클릭과 같은 길(묶음 N), 바깥은 웹·메일만.
    pub(crate) fn follow_link(&mut self, href: &str, window: &mut Window, cx: &mut Context<Self>) {
        use md_studio_nav::resolve::Clicked;
        match md_studio_preview::links::classify(href) {
            Some(Clicked::Anchor(a)) => self.scroll_to_anchor(&a, cx),
            Some(Clicked::Url(u)) => {
                if matches!(link_action(&u), LinkAction::External(_)) || u.to_ascii_lowercase().starts_with("mailto:") {
                    // 관문: 따옴표·제어 문자·공백 든 주소는 OS 로 넘기지 않는다(docs/93 재점검 5)
                    crate::safe_open::open_url(&u, cx);
                }
            }
            Some(c) => {
                let dir = self.dir.clone();
                window.defer(cx, move |window, cx| crate::nav_links::follow_in(c, dir, window, cx));
            }
            None => window.push_notification(Notification::info(lumi_i18n::t!("nav-link-blocked", url = href.to_string())), cx),
        }
    }

    fn scroll_to_anchor(&mut self, a: &str, cx: &mut Context<Self>) {
        // 속성으로 아이디를 단 제목 `## 제목 {#아이디}`(markdown-it-attrs) — 그 제목 줄로
        let decoded = md_studio_insert::links::percent_decode(a);
        if let Some(line) = md_studio_preview::syntax_ext::heading_id_line(&self.shown, &decoded) {
            self.show_line(line, cx);
            return;
        }
        let words = anchor_words(a);
        let rendered = self.doc.read(cx).rendered_text();
        let lower = rendered.as_str().to_lowercase();
        let at = if lower.len() == rendered.as_str().len() { lower.find(&words) } else { rendered.as_str().find(a) };
        if let Some(start) = at {
            let end = start + words.len().min(rendered.as_str().len() - start);
            self.doc.update(cx, |d, cx| {
                let _ = d.reveal_range(start..end, cx);
            });
        } else if let Some(line) = self.win.as_ref().and_then(|w| heading_line(&w.doc, &words)) {
            // 구간 보기: 구간 밖 제목은 원문에서 찾아 그 둘레로
            self.show_line(line, cx);
        }
    }

    /// 표 아래 도구 「정렬」: 원문 표의 본문 행을 열로 정렬(실행 취소 한 번, 묶음 N).
    pub(crate) fn sort_table(&mut self, start: usize, col: usize, desc: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor.upgrade() else { return };
        let text = editor.read(cx).value().to_string();
        if text != *self.shown {
            return window.push_notification(Notification::info(lumi_i18n::t!("prv.table.stale")), cx);
        }
        let Some(start) = self.doc_offset(start) else { return };
        match md_studio_preview::livetable::sort_edit(&text, start, col, desc) {
            Some((range, new)) => editor.update(cx, |e, cx| crate::tab_flags::guarded_edits(e, vec![(range, new)], window, cx)),
            None => window.push_notification(Notification::info(lumi_i18n::t!("prv.table.already")), cx),
        }
    }

    /// 표 아래 도구 「편집」: 캐럿을 그 표로 옮기고 표 편집 창(묶음 N).
    pub(crate) fn edit_table(&mut self, start: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor.upgrade() else { return };
        if editor.read(cx).value().as_ref() != self.shown.as_str() {
            return window.push_notification(Notification::info(lumi_i18n::t!("prv.table.stale")), cx);
        }
        let Some(start) = self.doc_offset(start) else { return };
        editor.update(cx, |e, cx| {
            e.set_selected_range(start..start, cx);
            e.focus(window, cx);
        });
        window.dispatch_action(Box::new(crate::insert::EditTable), cx);
    }

    /// 미리보기에서 글을 골라 두었다(복사 메뉴의 켜짐).
    pub(crate) fn has_selection(&self, cx: &App) -> bool {
        self.doc.read(cx).selected_source_range().is_some_and(|r| !r.is_empty())
    }

    /// 키보드 굴리기를 받도록 미리보기에 초점을 준다(미리보기만 보기로 바꿀 때).
    /// 시험용: 미리보기 맨 위 블록 번호와 그 안 자리.
    #[cfg(test)]
    pub(crate) fn scroll_top_for_test(&self, cx: &App) -> (usize, f32) {
        let l = self.doc.read(cx).list_state();
        let o = l.logical_scroll_top();
        (o.item_ix, o.offset_in_item.as_f32())
    }

    pub(crate) fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// 미리보기에서 고른 자리의 원문 줄로 편집기 캐럿을 옮긴다(원본 `PullPlace`).
    pub(crate) fn reveal_in_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(range) = self.doc.read(cx).selected_source_range() else { return };
        let Some(editor) = self.editor.upgrade() else { return };
        let Some(at) = self.doc_offset(range.start) else { return };
        let line = blocks::line_of_offset(&self.shown, at);
        editor.update(cx, |e, cx| {
            e.go_to_line(line, window, cx);
            e.focus(window, cx);
        });
    }

    /// 할 일 상자를 눌렀다: 원문 `[ ]`↔`[x]`(실행 취소 한 번).
    pub(crate) fn toggle_task(&mut self, item_start: usize, checked: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor.upgrade() else { return };
        let text = editor.read(cx).value().to_string();
        let Some(item_start) = self.doc_offset(item_start) else { return };
        match md_studio_preview::task::toggle_edit(&text, item_start, checked) {
            Some((range, new)) => editor.update(cx, |e, cx| crate::tab_flags::guarded_edits(e, vec![(range, new.to_string())], window, cx)),
            None => window.push_notification(Notification::info(lumi_i18n::t!("prv.task.stale")), cx),
        }
    }

    /// 각주 참조를 눌렀다: 그 정의 블록으로 굴린다.
    pub(crate) fn jump_to_footnote(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let target = id.to_lowercase();
        // 구간 보기: 원문에서 정의 줄을 찾아 그 둘레로
        if let Some(w) = &self.win {
            match footnote_line(&w.doc, &target) {
                Some(line) => self.show_line(line, cx),
                None => window.push_notification(Notification::info(lumi_i18n::t!("prv.footnote.missing", name = id.to_string())), cx),
            }
            return;
        }
        let found = self.blocks.blocks().iter().rposition(|b| {
            let src = self.shown.get(b.start..b.end).unwrap_or("");
            src.strip_prefix("[^").and_then(|r| r.split_once("]:")).is_some_and(|(name, _)| name.to_lowercase() == target)
        });
        match found {
            Some(ix) => self.scroll_to_block(ix, 0.0, cx),
            None => window.push_notification(Notification::info(lumi_i18n::t!("prv.footnote.missing", name = id.to_string())), cx),
        }
    }
}

/// 원문에서 `#제목` 앵커 낱말(`anchor_words`)에 맞는 ATX 제목 줄.
fn heading_line(doc: &str, words: &str) -> Option<usize> {
    let want = words.split_whitespace().collect::<Vec<_>>().join(" ");
    doc.split('\n').position(|l| {
        let t = l.trim_start_matches(' ');
        if !t.starts_with('#') {
            return false;
        }
        let h = t.trim_start_matches('#').trim().trim_end_matches('#').trim().to_lowercase().replace(['-', '_'], " ");
        h.split_whitespace().collect::<Vec<_>>().join(" ") == want
    })
}

/// 원문에서 각주 정의 `[^이름]:` 줄(이름은 소문자로 견준다, 마지막 것 — 문서 전체 블록 지도와 같은 규칙).
fn footnote_line(doc: &str, id_lower: &str) -> Option<usize> {
    let head = format!("[^{id_lower}]:");
    doc.split('\n').enumerate().filter(|(_, l)| l.trim_start_matches(' ').to_lowercase().starts_with(&head)).map(|(i, _)| i).last()
}

impl Render for Preview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wid = window.window_handle().window_id();
        self.last_render = Some((wid, frame_of(wid)));
        // 숨은 동안 바뀐 글: 보이게 된 지금 한 번 다시 만든다(그리기가 끝난 뒤)
        if std::mem::take(&mut self.stale) {
            self.pending = Some(cx.spawn(async move |this, cx| {
                let _ = this.update(cx, |this, cx| this.refresh(cx));
            }));
        }
        // 스크롤바 손잡이에 지금 자리(문서 줄 기준)를 알린다 — 구간 보기(큰 문서)는 늘, 통째로 그리는 문서도 줄이 많으면(블록 높이를 차츰 재서
        // 목록 막대의 썸네일이 끄는 동안과 놓은 뒤 달라지던 것을 피한다)
        let use_bar = {
            let list = self.doc.read(cx).list_state();
            let count = list.item_count();
            let (map_len, doc_lines) = match &self.win {
                Some(w) => (w.plan.blocks.len(), w.plan.doc_lines),
                None => (self.blocks.len(), self.shown.lines().count().max(1)),
            };
            let on = self.win.is_some() || (count > 0 && count == map_len && doc_lines >= BAR_MIN_LINES);
            if on {
                let top = (count > 0 && count == map_len)
                    .then(|| {
                        let off = list.logical_scroll_top();
                        let frac = list.bounds_for_item(off.item_ix).map(|b| (off.offset_in_item / b.size.height.max(px(1.))).clamp(0., 1.)).unwrap_or(0.);
                        self.item_map().line_for_block(off.item_ix.min(count - 1), frac)
                    })
                    .flatten()
                    .map(|l| l as f32);
                self.bar.set_geometry(doc_lines, self.px_per_line, top, list.viewport_bounds());
                self.bar.release_hold_if_settled(self.win_job.is_none() && self.pending_line.is_none() && top.is_some());
            }
            on
        };        let weak = cx.entity().downgrade();
        let dbl = weak.clone();
        let dir = self.dir.clone();
        let view = TextView::new(&self.doc)
            .scrollable(true)
            .selectable(true)
            .markdown_extensions(crate::preview_ext::extensions(&self.ext))
            .code_block_actions(|code, _, cx| {
                let text = code.code();
                let id = text.as_ptr() as usize ^ text.len();
                crate::preview_ext::code_copy_button(text, id, cx)
            })
            .image_source(move |uri| image_source(uri.as_ref(), dir.as_deref()))
            .on_link_click(move |url, _, window, cx| {
                let url = url.to_string();
                let weak = weak.clone();
                window.defer(cx, move |window, cx| {
                    let _ = weak.update(cx, |v, cx| v.follow_link(&url, window, cx));
                });
            });
        // 구간 보기: 막대는 목록 높이가 아니라 문서 줄 번호로(구간을 바꿔도 썸네일이 흔들리지 않고 끄는 동안 내용이 따라온다)
        let view = if use_bar { view.scrollbar_handle(std::rc::Rc::new(self.bar.clone())) } else { view };
        // 묶음 N: 표 아래 도구(정렬·복사·편집), 본문 최대 폭
        let look = crate::look_prefs::preview(cx);
        let view = if look.table_tools {
            let ctx = self.ext.clone();
            view.table_actions(move |table, _, cx| crate::preview_more::table_tools(&ctx, table, cx))
        } else {
            view
        };
        let view = apply_look(view, cx);
        let max_width = look.max_width;
        div()
            .id("md-preview")
            .debug_selector(|| "md-preview".to_string())
            // 본문 글꼴·크기는 소스 편집기와 같다(원본 `setTypography`: 사용자 결정 2026-11-09, docs/80 D9). 문서 확대
            // (상태 표시줄 슬라이더·Ctrl+=/-)는 편집기 크기에 이미 들어 있어 따로 곱하지 않는다. 제목·코드 크기는 이 본문 크기의 비율.
            .font_family(lumi_theme::mono_font_family(cx))
            .text_size(lumi_theme::mono_font_size(cx))
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .px_3()
            .py_2()
            .bg(cx.theme().background)
            .on_action(cx.listener(|p, _: &LineUp, _, cx| p.key_scroll(KeyStep::Lines(-1), cx)))
            .on_action(cx.listener(|p, _: &LineDown, _, cx| p.key_scroll(KeyStep::Lines(1), cx)))
            .on_action(cx.listener(|p, _: &PageUp, _, cx| p.key_scroll(KeyStep::Page(-1), cx)))
            .on_action(cx.listener(|p, _: &PageDown, _, cx| p.key_scroll(KeyStep::Page(1), cx)))
            .on_action(cx.listener(|p, _: &ToTop, _, cx| p.key_scroll(KeyStep::Top, cx)))
            .on_action(cx.listener(|p, _: &ToBottom, _, cx| p.key_scroll(KeyStep::Bottom, cx)))
            // 누르면 미리보기가 초점을 받아 키로 굴릴 수 있다(링크·선택은 그대로 동작)
            .on_mouse_down(MouseButton::Left, cx.listener(|p, _, window, cx| p.focus.focus(window, cx)))
            .on_hover(cx.listener(|p, on: &bool, _, _| p.hovered = *on))
            .on_scroll_wheel(cx.listener(|p, _, _, _| p.wheel_scrolled = true))
            // 두 번 누르기 → 그 자리 원문으로(TextView 가 낱말을 고른 뒤에 읽도록 미룬다)
            .capture_any_mouse_up(move |ev: &MouseUpEvent, window, cx| {
                if ev.button == MouseButton::Left && ev.click_count == 2 {
                    let dbl = dbl.clone();
                    window.defer(cx, move |window, cx| {
                        let _ = dbl.update(cx, |p, cx| p.reveal_in_editor(window, cx));
                    });
                }
            })
            .child(
                gpui_kit::component::v_flex()
                    .size_full()
                    .child(div().flex_1().min_h_0().child(if max_width == 0 { view.into_any_element() } else { div().size_full().max_w(px(max_width as f32)).mx_auto().child(view).into_any_element() })),
            )
            // 링크 위에 머무르면 주소를 아래 왼쪽에(원본 `linkHover`)
            .when_some(self.link_url.clone(), |d, url| {
                d.child(
                    div()
                        .debug_selector(|| "md-preview-link-url".to_string())
                        .absolute()
                        .left_0()
                        .bottom_0()
                        .max_w_full()
                        .px_2()
                        .py_0p5()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .bg(cx.theme().background)
                        .border_t_1()
                        .border_r_1()
                        .border_color(cx.theme().border)
                        .child(url),
                )
            })
            // 문맥 메뉴(원본 BuildViewerPopup — 읽는 동안 할 수 있는 일만, src/editor_menu.rs)
            .context_menu(crate::editor_menu::fill_preview)
    }
}

#[cfg(test)]
mod tests {
    // gpui_kit::* 의 `test` 매크로 대신 표준 #[test] 를 쓴다.
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn links_only_open_http_and_anchors() {
        assert_eq!(link_action("https://a.b/c"), LinkAction::External("https://a.b/c".into()));
        assert_eq!(link_action("#제목-1"), LinkAction::Anchor("제목-1".into()));
        assert_eq!(link_action("file:///c:/x"), LinkAction::Blocked);
        assert_eq!(link_action("javascript:alert(1)"), LinkAction::Blocked);
        assert_eq!(link_action("https://a b"), LinkAction::Blocked);
    }

    /// 10차: `.svg` 는 바깥 `href` 를 비운 글로(원본 LiveSvg), 루트가 없으면 막은 그림, 다른 그림은 경로 그대로.
    #[test]
    fn svg_files_are_sanitized_before_rendering() {
        let d = tempfile::tempdir().unwrap();
        let svg = d.path().join("a.svg");
        std::fs::write(&svg, r##"<svg width="20" height="10"><image href="C:\secret.png"/><use href="#x"/></svg>"##).unwrap();
        match path_source(&svg) {
            ImageSource::Image(i) => {
                let t = String::from_utf8(i.bytes().to_vec()).unwrap();
                assert_eq!(t, r##"<svg width="20" height="10"><image href=""/><use href="#x"/></svg>"##);
            }
            _ => panic!("SVG 는 고친 글로"),
        }
        // 고치면 다시 읽는다(캐시 열쇠 = 고친 시각·크기)
        std::fs::write(&svg, "not an svg at all").unwrap();
        assert!(is_broken_placeholder(&path_source(&svg)));
        let png = d.path().join("b.PNG");
        assert!(matches!(path_source(&png), ImageSource::Resource(Resource::Path(_))));
    }

    /// 막은 그림(원격·폴더 밖·저장 안 한 문서)과 없는 파일은 빈 칸이 아니라 깨진 그림 자리표, 있는 파일은 그대로.
    #[test]
    fn missing_and_blocked_images_show_a_placeholder() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("ok.png"), b"x").unwrap();
        let dir = Some(d.path());
        assert!(is_broken_placeholder(&image_source("nope.png", dir)), "없는 파일");
        assert!(is_broken_placeholder(&image_source("https://x/a.png", dir)), "원격");
        assert!(is_broken_placeholder(&image_source("../a.png", dir)), "폴더 밖");
        assert!(is_broken_placeholder(&image_source("ok.png", None)), "저장 안 한 문서");
        assert!(matches!(image_source("ok.png", dir), ImageSource::Resource(Resource::Path(_))));
    }

    #[test]
    fn images_stay_inside_the_document_folder() {
        let dir = Path::new("C:/docs");
        assert!(image_path("img/a.png", Some(dir)).is_some());
        assert!(image_path("./a.png", Some(dir)).is_some());
        assert!(image_path("../a.png", Some(dir)).is_none());
        assert!(image_path("a/../../b.png", Some(dir)).is_none());
        assert!(image_path("https://x/a.png", Some(dir)).is_none());
        assert!(image_path("C:/x.png", Some(dir)).is_none());
        assert!(image_path("a.png", None).is_none());
    }

    #[test]
    fn content_fences_render_as_markdown_with_same_lines() {
        let src = "```content\n# 제목\n\n본문\n```";
        let out = prepared(src);
        assert_eq!(out.matches('\n').count(), src.matches('\n').count());
        // 울타리가 풀려 코드 블록 하나가 제목·문단 두 블록이 된다
        assert_eq!(BlockMap::build(src).len(), 1);
        assert_eq!(BlockMap::build(&out).len(), 2);
    }
}
