//! 실시간 미리보기 모드(묶음 N, 원본 `LumiMD.LivePreview`·`mdcToggleLivePreview`): 보기 > 편집기 표시 > 실시간 미리보기.
//!
//! 원본은 소스 편집기 안에서 표기를 **감추고** 표·수식을 그 자리에 그렸다. 포크 편집기에는 글자를 감추거나 줄 높이를
//! 바꾸는 층이 없어(감추면 캐럿·선택·줄 배치가 원문과 어긋나 포크 배치 엔진을 고쳐야 한다) 최소 변경으로 되는 데까지만 한다:
//! 캐럿이 없는 줄의 표기 글자(`**`·`#`·`` ` ``·`[`·`](주소)`·`>`)는 흐리게, 굵게·기울임·취소선·코드·제목·링크 글은 그 모양으로
//! (포크 `TextDecoration` = 글자 그대로 색·굵기만). 표·수식·그림을 소스 안에 그리지는 않는다.
//! 5-B: **표기 감추기**(2026-11-08부터 실시간 미리보기를 켜면 늘)는
//! 표기 글자를 포크 `set_concealed_ranges`(표시만 폭 0, 기록·값 그대로)로 감춘다. 캐럿·선택이 닿은 줄은 포크가 같은
//! 프레임에 드러내므로 캐럿이 감춘 글자 안에 놓이지 않는다. 줄 높이·표/수식 덧그리기는 여전히 없다.
//! 범위 계산은 `md_studio_preview::livemark`(툴킷 독립, 시험 있음).
//! (2026-11-06) **드러내기 단위**: 표기마다 드러내기 그룹(그 꾸밈 전체·줄 머리 표기는 줄·울타리는 블록 전체)을 붙여 포크
//! `ConcealReveal::Groups` 로 건다 — 캐럿·선택이 그 그룹(양 끝 포함)에 닿을 때만 드러난다(원본 `MdLiveReveal`). 같은 줄의 다른
//! 굵게는 감춘 채이고, 꾸밈(굵게·제목 색 …)은 캐럿 줄에도 남는다. 읽기 전용 문서는 드러내지 않는다(포크가 판정).
//! (3단계) 글머리 목록 표지는 깊이별 •◦▪, 할 일 상자 `- [ ]`·`- [x]` 는 ☐/☑ 칸으로 그린다(포크 `InlineBox`, 그룹 = 줄 — 캐럿이 그
//! 줄에 오면 원문). 상자를 누르면 원문 `[ ]`↔`[x]` 한 글자만 고친다(실행 취소 한 번, 캐럿은 그대로, 읽기 전용이면 알림만 —
//! 포크 `inline_box_click.rs`). 칸 목록은 문장 속 수식과 나눠 쓴다(`live_boxes.rs`).
//! (4단계, 포크 수정 없음) 인용 `>`(+ 빈칸)는 두 칸 폭의 3px 세로 막대 칸(원본 `QUOTE_GAP`·`QUOTE_BAR_WIDTH_96` — 원본은 줄 뒤 층에
//! 그렸지만 포크에 그 층이 없어 칸으로), 인용 블록 전체는 옅은 바탕(포크 `RangeDecorationStyle::FillFullWidth`). 알림 블록
//! (`> [!NOTE|TIP|IMPORTANT|WARNING|CAUTION]`, `callout.rs` 규칙)은 원본 색(#2563eb …)의 8% 바탕·같은 색 막대, 표지 `[!TIP]` 자리에
//! 그 색 종류 이름(「도움말」 — 미리보기와 같은 문구). 수평선 `---` 은 위젯 쪽(`live_blocks.rs`)이 덮어 1px 선으로 그린다.
//! (2026-11-19) 목록·할 일·번호·인용·정의 목록 줄이 소프트 줄 바꿈으로 접히면 이어지는 행은 줄 머리 표지 뒤 글 시작 x 에서 시작하고
//! (포크 `set_wrap_hang_indents`, [`hang_indents`], 켜져 있을 때만) 인용은 그 자리에 막대를 잇는다(포크
//! `RangeDecorationStyle::ContinuationStrip`, [`quote_strips`]) — 예전엔 막대 칸이 첫 행에만 있어 띠가 끊겼고, 목록 이어지는 행은 표지 아래였다.
//! (2026-11-08) **원본과 같이 스위치 하나**: 예전 하위 설정(표기 감추기 `live_preview_hide`·드러내기 방식 `live_preview_reveal`·
//! 소스 안 위젯 `live_preview_blocks`)은 원본에 없어 없앴다 — 옛 설정 파일에 꺼짐·줄 단위로 저장된 값 때문에 실시간 미리보기를
//! 켜도 표기가 보이고 표가 원문으로 남았다(사용자 보고). 이제 켜면 늘 표기 감추기 + 그룹 단위 드러내기(원본 `crHost`) + 위젯이다.
//! 꾸밈(굵게·제목 색 …)은 캐럿 줄에도 남는다(원본 `HandleLineSpans` 는 캐럿과 무관하게 `PlanOf` 꾸밈을 건다).
//! (6단계) **코드 블록 상자**: 울타리 코드 블록 전체에 바탕([`code_bg`], `FillFullWidth`), 여는 울타리는 글자만 감추고 언어 이름은
//! 흐린 꼬리표(원본 `mlkFence`). 여는 줄의 언어 꼬리표 + [복사] 단추 덮개는 위젯 쪽(`live_blocks.rs`). 둥근 모서리·위아래 틈·
//! 안쪽 여백(원본 `PaintCodeBox`·`CODE_BOX_PAD_96`)은 포크에 줄 뒤 덧그리기 층이 없어 하지 않았다.
//! 구간 파싱: 화면에 보이는 줄 둘레만 배경에서 파싱한 결과(`live_window.rs`)를 쓴다 — 문서 크기 상한(예전 512 KiB)이 없다
//! (안전 상한 `live_window::MAX_DOC_BYTES`).
//! (2026-11-06 사용자 결정으로 지웠다가 **2026-11-08 되살림**) **편집기만 보기일 때만** 켠다 — 나란히·미리보기만 보기에서는 그리지
//! 않고(설정은 그대로), 편집기만 보기로 돌아오면 다시 건다([`editor_mode_for`]). 켜고 끄기는 원본처럼 **상태 표시줄** 칸(눈 아이콘 +
//! 「실시간 미리보기」 툴팁, 꺼지면 보조색, 편집기만 보기가 아니면 숨김 — 원본 `FLivePreviewPanel`, [`status_chip`])·보기 > 편집기 표시 > 실시간 미리보기·설정.

use std::collections::HashMap;
use std::time::Duration;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{EditorState, TextDecoration, TextDecorationCollection};
use gpui_kit::*;
use std::ops::Range;

use gpui_kit::base::input::ConcealReveal;
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::base::input::{InlineBox, InlineBoxClick};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Icon, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use lumi_i18n::t;
use gpui_kit::component::input::{RangeDecoration, RangeDecorationCollection, RangeDecorationStyle};
use md_studio_preview::callout::{self, CalloutKind};
use md_studio_preview::livemark::{Conceal, ConcealKind, Mark};

use crate::live_boxes::{Part, SYNTAX_BIT};

use crate::live_window::Status;

const DEBOUNCE: Duration = Duration::from_millis(120);

struct Slot {
    editor: WeakEntity<EditorState>,
    collection: TextDecorationCollection,
    /// 인용·알림 블록 바탕(4단계).
    areas: RangeDecorationCollection,
    /// (2026-11-19) 접힌 이어지는 행의 인용 막대(`areas` 다음에 만든 모음이라 바탕 위에 칠한다).
    strips: RangeDecorationCollection,
    /// (구간 결과 번호, 감추기) — 같으면 다시 계산하지 않는다(캐럿과 무관 — 드러내기는 포크가 그 프레임에 정한다).
    last: Option<(u64, bool)>,
    /// 꾸밈·감추기·칸을 하나도 걸지 않은 상태(꺼진 동안 편집기 알림마다 타이머·지우기를 되풀이하지 않게 — 큰 문서 비용).
    clean: bool,
    pending: Option<Task<()>>,
    /// 마지막으로 건 꾸밈(시험이 겹친 꾸밈을 합쳐 본다).
    #[cfg(test)]
    applied: Vec<TextDecoration>,
    _sub: Subscription,
    _release: Subscription,
}

#[derive(Default)]
struct Slots(HashMap<EntityId, Slot>);

impl Global for Slots {}

/// 설정이 켜져 있는가(보기 형태와 무관 — 실제로 그리는지는 [`editor_mode_for`] 도 본다).
pub(crate) fn enabled(cx: &App) -> bool {
    crate::manage::editor_prefs::current(cx).live_preview
}

/// 이 탭이 편집기만 보기인가(나란히 미리보기·미리보기만이 아님). 판정은 설정 사본과 탭 깃발만 읽는다(엔터티를 읽지 않는다).
pub(crate) fn editor_mode_for(tab: EntityId, cx: &App) -> bool {
    !crate::cmd_gaps::preview_only(tab, cx) && !lumi_shell::app_prefs::<crate::prefs::Prefs>(cx).is_some_and(|p| p.view.preview)
}

/// 지금 탭에서 켜고 끌 수 있는가(편집기만 보기 — 메뉴·상태 표시줄 칸).
pub(crate) fn toggle_available(cx: &App) -> bool {
    crate::view_mode::editor_only(cx)
}

/// 코드 블록 바탕색(바탕 꾸밈과 여는 줄 덮개가 같은 색).
pub(crate) fn code_bg(cx: &App) -> Hsla {
    block_tint(0.7, 1.0, cx)
}

/// (2026-11-19) 인라인 코드 바탕: 다크는 예전 그대로 `muted`, 라이트는 미리보기 인라인 코드·코드 블록 바탕과 같은 테마 `accent`
/// (라이트 `muted` 는 편집기 바탕과 같은 흰색이라 보이지 않았다).
pub(crate) fn inline_code_bg(cx: &App) -> Hsla {
    block_tint(1.0, 1.0, cx)
}

/// 인용 블록 바탕색(보통 인용 — 알림은 그 색).
pub(crate) fn quote_bg(cx: &App) -> Hsla {
    block_tint(0.45, 0.65, cx)
}

/// (2026-11-19) 코드·인용 바탕: 다크 테마는 예전 그대로 `muted`(편집기 바탕보다 밝은 면) × `dark`, 라이트 테마는 미리보기 코드 블록
/// 바탕(포크 `TextViewStyle::code_background` = 테마 `accent` — 반투명 검정)× `light`. 라이트 테마의 `muted` 는 편집기 바탕과 같은
/// 흰색이라 바탕이 보이지 않았다(docs/99 곁가지 관찰, 실측 255,255,255).
fn block_tint(dark: f32, light: f32, cx: &App) -> Hsla {
    let theme = cx.theme();
    if theme.is_dark() {
        theme.muted.opacity(dark)
    } else {
        theme.accent.opacity(light)
    }
}

/// 포크 드러내기 모드 — 원본 `ConcealReveal := crHost` + `MdLiveReveal`: 캐럿·선택이 닿은 표기(꾸밈 하나)만 원문, 줄 머리 표기
/// (제목 `#`·목록·인용·할 일)는 캐럿 줄이면, 울타리는 블록 안이면 원문(그룹 = 줄·블록). (2026-11-08: 「줄 단위」 설정과 표기 감추기·
/// 위젯 끄기 설정은 원본에 없어 없앴다 — 옛 설정 파일에 꺼짐으로 남은 값 때문에 표기가 보이고 표가 원문으로 남았다.)
fn reveal_mode(_: &App) -> ConcealReveal {
    ConcealReveal::Groups
}

/// 감추기 범위와 드러내기 그룹(캐럿·선택이 그룹에 닿으면 포크가 그 프레임에 드러낸다).
fn conceal_ranges(conceals: &[Conceal]) -> Vec<(Range<usize>, Range<usize>)> {
    conceals.iter().filter(|c| c.kind == ConcealKind::Hide).map(|c| (c.range.clone(), c.group.clone())).collect()
}

fn set_conceal(editor: &Entity<EditorState>, ranges: Vec<(Range<usize>, Range<usize>)>, cx: &mut App) {
    editor.update(cx, |s, cx| s.set_concealed_ranges_grouped(ranges, cx));
}

/// 새 편집기에 단다(`tab.rs make_editor` 에서 한 번). `owner` = 편집기를 가진 탭(보기 형태 판정).
pub(crate) fn attach(editor: &Entity<EditorState>, owner: Option<EntityId>, cx: &mut App) {
    let id = editor.entity_id();
    if cx.try_global::<Slots>().is_some_and(|s| s.0.contains_key(&id)) {
        return;
    }
    let mode = reveal_mode(cx);
    let collection = editor.update(cx, |s, cx| {
        // 드러내기는 설정대로(줄 = 액티브 라인 / 표기 = 그룹) — 읽기 전용 문서는 어느 쪽이든 드러내지 않는다
        s.set_conceal_reveal(mode, cx);
        (
            s.create_decorations_collection(Vec::new(), cx),
            s.create_range_decorations_collection(Vec::new(), cx),
            s.create_range_decorations_collection(Vec::new(), cx),
        )
    });
    let (collection, areas, strips) = collection;
    let weak = editor.downgrade();
    let sub = cx.observe(editor, move |_, cx| schedule(weak.clone(), cx));
    let release = cx.observe_release(editor, move |_, cx| {
        if let Some(s) = cx.try_global::<Slots>() {
            if s.0.contains_key(&id) {
                cx.default_global::<Slots>().0.remove(&id);
            }
        }
    });
    let slot = Slot {
        editor: editor.downgrade(),
        collection,
        areas,
        strips,
        last: None,
        clean: true,
        pending: None,
        #[cfg(test)]
        applied: Vec::new(),
        _sub: sub,
        _release: release,
    };
    cx.default_global::<Slots>().0.insert(id, slot);
    crate::live_window::attach(editor, owner, cx);
    schedule(editor.downgrade(), cx);
}

/// 꾸밈·감추기·표기 칸을 모두 지운다(다음에 켜질 때 다시 계산하게 기억도 비운다).
fn clear(e: &Entity<EditorState>, cx: &mut App) {
    let id = e.entity_id();
    let Some(slot) = cx.default_global::<Slots>().0.get_mut(&id) else { return };
    slot.last = None;
    if std::mem::replace(&mut slot.clean, true) {
        return;
    }
    let c = slot.collection.clone();
    let areas = slot.areas.clone();
    let strips = slot.strips.clone();
    c.clear(cx);
    areas.clear(cx);
    strips.clear(cx);
    e.update(cx, |s, cx| s.set_wrap_hang_indents(Vec::new(), cx));
    if !e.read(cx).concealed_ranges().is_empty() {
        set_conceal(e, Vec::new(), cx);
    }
    crate::live_boxes::set(e, Part::Syntax, Vec::new(), cx);
}

/// 구간 결과가 새로 나왔다(`live_window`): 바로 다시 꾸민다.
pub(crate) fn on_scan(editor: &WeakEntity<EditorState>, cx: &mut App) {
    refresh(editor, cx);
}

fn schedule(editor: WeakEntity<EditorState>, cx: &mut App) {
    let Some(e) = editor.upgrade() else { return };
    let id = e.entity_id();
    // 꺼져 있고 지울 것도 없으면 아무 일 없음(편집기 알림 — 글자·캐럿·스크롤 — 마다 타이머를 걸지 않는다)
    if !crate::live_window::on_for(id, cx) && cx.try_global::<Slots>().and_then(|s| s.0.get(&id)).is_some_and(|s| s.clean) {
        return;
    }
    let task = cx.spawn(async move |cx| {
        cx.background_executor().timer(DEBOUNCE).await;
        let _ = cx.update(|cx| refresh(&editor, cx));
    });
    if let Some(slot) = cx.default_global::<Slots>().0.get_mut(&id) {
        slot.pending = Some(task);
    }
}

/// 편집기 하나를 다시 꾸민다(꺼져 있으면 지운다).
fn refresh(editor: &WeakEntity<EditorState>, cx: &mut App) {
    let Some(e) = editor.upgrade() else { return };
    let id = e.entity_id();
    let ws = match crate::live_window::status(&e, cx) {
        Status::Ready(ws) => ws,
        // 지금 글 판의 결과를 기다리는 중: 있는 꾸밈을 그대로 둔다(포크가 편집을 따라 옮긴다)
        Status::Pending => return,
        // 꺼지면 늘 비운다(비어 있으면 바뀐 것이 없어 다시 그리지 않는다)
        Status::Off => {
            clear(&e, cx);
            return;
        }
    };
    let hide = true;
    // 드러내기 방식은 그 프레임에 포크가 정한다 — 모드만 맞춰 둔다(같으면 아무 일 없음)
    let mode = reveal_mode(cx);
    if e.read(cx).conceal_reveal() != mode {
        e.update(cx, |s, cx| s.set_conceal_reveal(mode, cx));
    }
    let key = (ws.generation, hide);
    let Some(slot) = cx.default_global::<Slots>().0.get_mut(&id) else { return };
    if slot.last == Some(key) {
        return;
    }
    slot.last = Some(key);
    slot.clean = false;
    let collection = slot.collection.clone();
    let areas = slot.areas.clone();
    let strip_collection = slot.strips.clone();
    // 감추기는 모든 표기(그룹에 캐럿·선택이 닿으면 포크가 그 프레임에 드러낸다), 꾸밈은 캐럿 줄에도 건다
    let all = &ws.scan.marks;
    let conceal = if hide { conceal_ranges(&ws.scan.conceals) } else { Vec::new() };
    set_conceal(&e, conceal, cx);
    let boxes = if hide { syntax_boxes(&e, &ws.scan.conceals, &ws.notes, cx) } else { Vec::new() };
    crate::live_boxes::set(&e, Part::Syntax, boxes, cx);
    // 인용·알림 블록 바탕(감추기와 무관하게 — 블록이 한 덩어리로 보이게)
    let quote_bg = quote_bg(cx);
    let area_decos: Vec<RangeDecoration> = ws
        .scan
        .conceals
        .iter()
        .filter_map(|c| match c.kind {
            ConcealKind::QuoteArea(alert) => Some(
                RangeDecoration::new(c.range.clone())
                    .with_style(RangeDecorationStyle::FillFullWidth)
                    .with_color(alert.map_or(quote_bg, |k| alert_color(k).opacity(callout::BG_TINT))),
            ),
            ConcealKind::CodeArea => Some(RangeDecoration::new(c.range.clone()).with_style(RangeDecorationStyle::FillFullWidth).with_color(code_bg(cx))),
            _ => None,
        })
        .collect();
    areas.set(area_decos, cx);
    // (2026-11-19) 목록·인용·정의 줄의 접힌 이어지는 행은 글 시작 x 에서([`hang_indents`], 포크 `set_wrap_hang_indents`)
    let hangs = hang_indents(&e, &ws, cx);
    e.update(cx, |s, cx| s.set_wrap_hang_indents(hangs, cx));
    // (2026-11-19) 인용 표지마다(겹친 인용은 깊이별) 그 줄이 소프트 줄 바꿈으로 접힌 이어지는 행에도 막대 — 첫 행 막대 칸과 같은 x·색
    strip_collection.set(quote_strips(&e, &ws.scan.conceals, cx), cx);
    let theme = cx.theme();
    let muted = theme.muted_foreground.opacity(0.55);
    let muted_fg = theme.muted_foreground;
    let (link, accent, code_bg) = (theme.link, theme.primary, inline_code_bg(cx));
    let highlight = Hsla::from(rgb(0xFFE066)).opacity(0.55);
    let decorations: Vec<TextDecoration> = all
        .iter()
        .map(|(range, mark)| {
            let (range, mark) = (range.clone(), *mark);
            let style = match mark {
                // 구문 강조 색이 글자색을 이겨도 흐려 보이게 fade 도 건다
                Mark::Syntax => HighlightStyle { color: Some(muted), fade_out: Some(0.55), ..Default::default() },
                Mark::Strong => HighlightStyle { font_weight: Some(FontWeight::SEMIBOLD), ..Default::default() },
                Mark::Emphasis => HighlightStyle { font_style: Some(FontStyle::Italic), ..Default::default() },
                Mark::Strike => HighlightStyle { strikethrough: Some(StrikethroughStyle { thickness: px(1.), color: None }), ..Default::default() },
                Mark::Code => HighlightStyle { background_color: Some(code_bg), ..Default::default() },
                // 사용자 제목 색(9차 G)이 있으면 그 색 — 이 꾸밈이 먼저 만들어져 사용자 색 꾸밈을 이기므로 여기서도 고른다
                Mark::Heading(level) => HighlightStyle {
                    font_weight: Some(FontWeight::SEMIBOLD),
                    color: Some(crate::source_colors::heading_color(level, cx).unwrap_or(accent)),
                    ..Default::default()
                },
                // 언어 이름 꼬리표 — 본문보다 엷게(원본 `mlkFence` = 줄 번호 색)
                Mark::FenceInfo => HighlightStyle { color: Some(muted_fg), ..Default::default() },
                // 형광 `==글==`: 노랑을 바탕 쪽으로 당긴 색(원본 `HIGHLIGHT_YELLOW` #FFE066 · `HIGHLIGHT_TINT` 0.55)
                Mark::Highlight => HighlightStyle { background_color: Some(highlight), ..Default::default() },
                // (2026-11-10) 미리보기 확장 문법과 같은 모양: 밑줄 · 태그 칩(둥근 바탕 대신 바탕색 + 흐린 글자) · 주석(흐리게) · 상자 제목
                Mark::Underline => HighlightStyle { underline: Some(UnderlineStyle { thickness: px(1.), color: None, wavy: false }), ..Default::default() },
                Mark::Tag => HighlightStyle { background_color: Some(muted_fg.opacity(0.16)), color: Some(muted_fg), ..Default::default() },
                Mark::Comment => HighlightStyle { color: Some(muted), fade_out: Some(0.55), font_style: Some(FontStyle::Italic), ..Default::default() },
                Mark::BoxTitle => HighlightStyle { font_weight: Some(FontWeight::SEMIBOLD), ..Default::default() },
                Mark::Link => HighlightStyle {
                    color: Some(link),
                    underline: Some(UnderlineStyle { thickness: px(1.), color: Some(link), wavy: false }),
                    ..Default::default()
                },
            };
            TextDecoration::new(range, style)
        })
        .collect();
    #[cfg(test)]
    if let Some(slot) = cx.default_global::<Slots>().0.get_mut(&id) {
        slot.applied = decorations.clone();
    }
    collection.set(decorations, cx);
}

/// 시험용: 인용·알림 바탕 범위(4단계).
#[cfg(test)]
pub(crate) fn area_ranges(editor: &Entity<EditorState>, cx: &App) -> Vec<Range<usize>> {
    cx.try_global::<Slots>().and_then(|s| s.0.get(&editor.entity_id())).map(|s| s.areas.get_ranges(cx)).unwrap_or_default()
}

/// 시험용: `offset` 바이트에 걸린 꾸밈을 건 차례대로 합친 모양(없으면 `None`).
#[cfg(test)]
pub(crate) fn decoration_at(editor: &Entity<EditorState>, offset: usize, cx: &App) -> Option<HighlightStyle> {
    let slot = cx.try_global::<Slots>()?.0.get(&editor.entity_id())?;
    let mut out: Option<HighlightStyle> = None;
    for d in slot.applied.iter().filter(|d| d.range.start <= offset && offset < d.range.end) {
        out = Some(match out {
            Some(o) => o.highlight(d.style),
            None => d.style,
        });
    }
    out
}

/// 표기 그림 칸 종류 번호(`live_boxes::SYNTAX_BIT` 와 합쳐 칸 표지가 된다).
const BOX_BULLET: u64 = 1; // + 깊이 0..=2 (•◦▪)
const BOX_TASK_OPEN: u64 = 10;
const BOX_TASK_DONE: u64 = 11;
const BOX_QUOTE: u64 = 20; // + 알림 번호(0 = 보통 인용, 1..=5)
const BOX_ALERT: u64 = 30; // + 알림 번호(1..=5)
const BOX_FOOTNOTE: u64 = 1000; // + 각주 번호(1..)
/// 글이 든 칸(첨자·이모지): `TEXT_BIT | 종류 << 32 | 글 번호`. 글은 [`BoxTexts`] 에 모아 둔다(칸은 표지만 갖는다).
const TEXT_BIT: u64 = 1 << 62;
const TEXT_SUB: u64 = 0;
const TEXT_SUP: u64 = 1;
const TEXT_EMOJI: u64 = 2;

/// 칸에 그릴 글 모음(같은 글은 한 번만 — 문서에 나온 첨자·이모지 종류 수만큼만 자란다).
#[derive(Default)]
struct BoxTexts {
    list: Vec<SharedString>,
    index: HashMap<String, u32>,
}

impl Global for BoxTexts {}

fn box_text_id(kind: u64, text: &str, cx: &mut App) -> u64 {
    let t = cx.default_global::<BoxTexts>();
    let n = match t.index.get(text) {
        Some(n) => *n,
        None => {
            let n = t.list.len() as u32;
            t.list.push(SharedString::from(text.to_string()));
            t.index.insert(text.to_string(), n);
            n
        }
    };
    SYNTAX_BIT | TEXT_BIT | (kind << 32) | u64::from(n)
}

/// 알림 종류 번호(1부터, `CalloutKind::ALL` 차례) ↔ 종류.
fn alert_index(kind: CalloutKind) -> u64 {
    CalloutKind::ALL.iter().position(|k| *k == kind).map_or(1, |i| i as u64 + 1)
}

fn alert_of(index: u64) -> Option<CalloutKind> {
    CalloutKind::ALL.get(index.checked_sub(1)? as usize).copied()
}

/// 원본 `ALERT_COLORS`.
fn alert_color(kind: CalloutKind) -> Hsla {
    rgb(kind.rgb()).into()
}

/// 글 칸 수(한글·전각 2칸).
fn cells(s: &str) -> usize {
    s.chars().map(|c| if (c as u32) >= 0x1100 && !c.is_ascii() { 2 } else { 1 }).sum()
}
/// 원본 `BULLET_GLYPHS`.
const BULLET_GLYPHS: [&str; 3] = ["•", "◦", "▪"];

/// 글머리 목록 표지·할 일 상자를 그림 칸으로(폭: 표지 = 한 칸, 상자 = 두 칸 — 원본은 다섯 글자 `- [ ]` 를 상자 한 글자로 바꿨다).
fn syntax_boxes(editor: &Entity<EditorState>, conceals: &[Conceal], notes: &crate::live_window::Footnotes, cx: &mut App) -> Vec<InlineBox> {
    let cell = editor.read(cx).text_geometry().map_or(px(8.), |g| g.cell_width);
    let text = editor.read(cx).text().clone();
    conceals
        .iter()
        .filter_map(|c| {
            let b = match c.kind {
                ConcealKind::Hide => return None,
                ConcealKind::Bullet(depth) => InlineBox::new(c.range.clone(), cell, SYNTAX_BIT | (BOX_BULLET + u64::from((depth.max(1) - 1) % 3))),
                ConcealKind::Task(done) => {
                    InlineBox::new(c.range.clone(), cell * 2., SYNTAX_BIT | if done { BOX_TASK_DONE } else { BOX_TASK_OPEN }).with_click()
                }
                // 원본 `QUOTE_GAP`(빈칸 두 개) 폭의 막대 칸
                ConcealKind::Quote(alert) => InlineBox::new(c.range.clone(), cell * 2., SYNTAX_BIT | (BOX_QUOTE + alert.map_or(0, alert_index))),
                // 종류 이름 + 뒤에 글이 있으면 한 칸 띄움(원본은 빈칸 두 개를 붙였다)
                ConcealKind::AlertTitle(kind) => {
                    let label = t!(kind.label_key());
                    let gap = usize::from(c.range.end < c.group.end);
                    InlineBox::new(c.range.clone(), cell * (cells(&label) + gap) as f32, SYNTAX_BIT | (BOX_ALERT + alert_index(kind)))
                }
                ConcealKind::QuoteArea(_) | ConcealKind::CodeArea => return None,
                // 첨자 `~글~`·`^글^` → 작은 글 칸(폭 = 안쪽 글 칸 수 × 0.75), 이모지 `:이름:` → 이모지 칸(두 칸)
                ConcealKind::Sub | ConcealKind::Sup => {
                    if c.range.end > text.len() {
                        return None;
                    }
                    let src = text.slice(c.range.clone()).to_string();
                    let inner = md_studio_preview::livemark::script_text(&src)?;
                    let id = box_text_id(if c.kind == ConcealKind::Sub { TEXT_SUB } else { TEXT_SUP }, inner, cx);
                    InlineBox::new(c.range.clone(), cell * (cells(inner) as f32 * 0.75).max(0.75), id)
                }
                ConcealKind::Emoji => {
                    if c.range.end > text.len() {
                        return None;
                    }
                    let emoji = md_studio_preview::livemark::emoji_of(&text.slice(c.range.clone()).to_string())?;
                    InlineBox::new(c.range.clone(), cell * 2., box_text_id(TEXT_EMOJI, emoji, cx))
                }
                // 각주 `[^이름]`·`[^이름]:` → 위첨자 번호(원본 `MdLiveSuperscript`, 링크 색). 번호가 없으면 원문 그대로
                ConcealKind::Footnote => {
                    if c.range.end > text.len() {
                        return None;
                    }
                    let src = text.slice(c.range.clone()).to_string();
                    let n = md_studio_preview::livemark::footnote_label(&src).and_then(|l| notes.get(&l.to_lowercase()).copied())?;
                    let sup = md_studio_preview::footnote::superscript(n);
                    InlineBox::new(c.range.clone(), cell * sup.chars().count() as f32, SYNTAX_BIT | (BOX_FOOTNOTE + u64::from(n)))
                }

            };
            Some(b.with_reveal(c.group.clone()))
        })
        .collect()
}

/// (2026-11-19) 구간 줄마다 이어지는 행 들여쓰기(포크 `set_wrap_hang_indents`, 줄 처음..글 시작): 목록 표지·할 일 상자·번호·인용 `>`·
/// 정의 `: ` 까지([`md_studio_preview::livemark::hang_prefix`]). 접힌 목록 항목의 이어지는 행이 표지 아래가 아니라 글 시작 x 에서
/// 시작한다(바뀐 표지 •·☐ 칸 폭은 포크가 첫 행 x 로 잰다). 울타리 코드 블록 안 줄은 건너뛴다. 보이는 구간의 줄만이라 수는 화면 줄 수에 비례한다.
fn hang_indents(editor: &Entity<EditorState>, ws: &crate::live_window::WindowScan, cx: &App) -> Vec<Range<usize>> {
    use gpui_kit::base::input::RopeExt as _;
    let text = editor.read(cx).text().clone();
    let end = ws.seg.end_byte.min(text.len());
    let start = ws.seg.start_byte.min(end);
    let codes: Vec<Range<usize>> =
        ws.scan.conceals.iter().filter(|c| c.kind == ConcealKind::CodeArea).map(|c| c.range.clone()).collect();
    let (first, last) = (text.offset_to_point(start).row, text.offset_to_point(end).row);
    let mut after_text = first > 0 && !text.slice_line(first - 1).to_string().trim().is_empty();
    let mut out = Vec::new();
    for row in first..=last.min(text.lines_len().saturating_sub(1)) {
        let line = text.slice_line(row).to_string();
        let ls = text.line_start_offset(row);
        let n = match codes.iter().find(|r| r.start < ls + line.len() && ls < r.end) {
            None => md_studio_preview::livemark::hang_prefix(&line, after_text),
            // 인용 안 코드 블록(여는 울타리 앞에 `>`)이면 줄 머리 `>` 까지만 — 코드 글 속 `-`·`1.` 은 표지가 아니다
            Some(r) => {
                let open = text.line_start_offset(text.offset_to_point(r.start).row);
                if text.slice(open..r.start).to_string().contains('>') {
                    line.bytes().take_while(|c| matches!(c, b' ' | b'\t' | b'>')).count()
                } else {
                    0
                }
            }
        };
        if n > 0 {
            out.push(ls..ls + n);
        }
        after_text = !line.trim().is_empty();
    }
    out
}

/// (2026-11-19) 인용 표지(`>` + 빈칸)마다 그 줄의 접힌 이어지는 행에 세로 막대(포크 `ContinuationStrip`). 첫 행은 막대 칸
/// ([`syntax_box_el`] `BOX_QUOTE`)이 그리므로 이어지는 행만 — x 는 칸 가운데(칸 폭 두 칸, 막대 3px)라 첫 행 막대와 한 줄로 이어진다.
/// 캐럿이 와서 표지가 드러나도 이어지는 행은 표지 폭만큼 들여써져 있어([`hang_indents`] — `- > 인용` 은 `- > ` 전체) 막대가 글자와
/// 겹치지 않는다(포크가 들여쓰기 안에서만 칠한다). 보이는 구간의 표지만이라 수는 화면 줄 수에 비례한다.
fn quote_strips(editor: &Entity<EditorState>, conceals: &[Conceal], cx: &App) -> Vec<RangeDecoration> {
    let cell = editor.read(cx).text_geometry().map_or(px(8.), |g| g.cell_width);
    let muted = cx.theme().muted_foreground;
    let bar = px(callout::BAR_WIDTH);
    conceals
        .iter()
        .filter_map(|c| match c.kind {
            ConcealKind::Quote(alert) => Some(
                RangeDecoration::new(c.range.clone())
                    .with_style(RangeDecorationStyle::ContinuationStrip { dx: cell - bar / 2., width: bar })
                    .with_color(alert.map_or(muted, alert_color)),
            ),
            _ => None,
        })
        .collect()
}

/// 표기 그림 칸 하나(`live_boxes.rs` 가 표기 칸 표지면 부른다).
pub(crate) fn syntax_box_el(b: &InlineBox, size: Size<Pixels>, _: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let theme = cx.theme();
    let code = b.id & !SYNTAX_BIT;
    if code & TEXT_BIT != 0 {
        let label = cx.try_global::<BoxTexts>().and_then(|t| t.list.get((code & 0xFFFF_FFFF) as usize).cloned())?;
        let kind = (code & !TEXT_BIT) >> 32;
        let h = f32::from(size.height);
        let el = match kind {
            TEXT_EMOJI => div().size_full().flex().items_center().justify_center().debug_selector(|| "md-live-emoji".to_string()).child(label),
            // 작은 글을 위(위첨자)·아래(아래첨자)에 붙인다
            _ => div()
                .size_full()
                .flex()
                .justify_center()
                .when(kind == TEXT_SUP, |d| d.items_start())
                .when(kind == TEXT_SUB, |d| d.items_end())
                .debug_selector(move || if kind == TEXT_SUP { "md-live-sup".to_string() } else { "md-live-sub".to_string() })
                .text_size(px(h * 0.5))
                .line_height(px(h * 0.62))
                .whitespace_nowrap()
                .child(label),
        };
        return Some(el.into_any_element());
    }
    let el = match code {
        BOX_FOOTNOTE.. => div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .debug_selector(|| "md-live-footnote".to_string())
            .text_color(theme.link)
            .whitespace_nowrap()
            .child(md_studio_preview::footnote::superscript((code - BOX_FOOTNOTE) as u32)),
        BOX_QUOTE..=25 => {
            let color = alert_of(code - BOX_QUOTE).map_or(theme.muted_foreground, alert_color);
            div()
                .size_full()
                .flex()
                .justify_center()
                .child(div().debug_selector(|| "md-live-quote-bar".to_string()).w(px(callout::BAR_WIDTH)).h_full().bg(color))
        }
        31..=35 => {
            let kind = alert_of(code - BOX_ALERT)?;
            div()
                .size_full()
                .flex()
                .items_center()
                .debug_selector(|| "md-live-alert-title".to_string())
                .text_color(alert_color(kind))
                .font_weight(FontWeight::SEMIBOLD)
                .whitespace_nowrap()
                .child(t!(kind.label_key()))
        }
        BOX_TASK_OPEN | BOX_TASK_DONE => {
            let done = code == BOX_TASK_DONE;
            let side = (f32::from(size.height) * 0.62).min(f32::from(size.width) - 2.0).max(6.0);
            div().size_full().flex().items_center().justify_center().child(
                div()
                    .debug_selector(move || if done { "md-live-task-done".to_string() } else { "md-live-task-open".to_string() })
                    .size(px(side))
                    .rounded(theme.radius * 0.5)
                    .border_1()
                    .border_color(if done { theme.primary } else { theme.muted_foreground })
                    .when(done, |d| d.bg(theme.primary))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(done, |d| d.child(Icon::new(Lucide::Check).size(px(side - 2.0)).text_color(theme.primary_foreground))),
            )
        }
        _ => {
            let glyph = BULLET_GLYPHS[((code.saturating_sub(BOX_BULLET)) % 3) as usize];
            div().size_full().flex().items_center().justify_center().text_color(theme.muted_foreground).child(glyph)
        }
    };
    Some(el.into_any_element())
}

/// 할 일 상자 누르기(포크 `inline_box_click.rs`): 원문 `[ ]`↔`[x]` 한 글자(실행 취소 한 번, 캐럿 그대로). 읽기 전용이면 알림만.
pub(crate) fn on_box_click(editor: &WeakEntity<EditorState>, click: &InlineBoxClick, window: &mut Window, cx: &mut App) {
    let code = click.id & !SYNTAX_BIT;
    if code != BOX_TASK_OPEN && code != BOX_TASK_DONE {
        return;
    }
    let Some(e) = editor.upgrade() else { return };
    let tab = crate::area::AreaHandle::get(cx).and_then(|a| a.read(cx).tabs().iter().find(|t| t.read(cx).editor() == &e || t.read(cx).primary_editor() == &e).cloned());
    if tab.is_some_and(|t| crate::tab_flags::is_read_only(&t, cx)) {
        window.push_notification(Notification::warning(t!("doc.read_only_refused")), cx);
        return;
    }
    let done = code == BOX_TASK_DONE;
    let text = e.read(cx).text().to_string();
    // 원문이 그새 바뀌어 상자 상태가 다르면 고치지 않는다(`task::toggle_edit` 가 확인)
    let Some((range, new)) = md_studio_preview::task::toggle_edit(&text, click.range.start, done) else { return };
    e.update(cx, |s, cx| s.apply_edits(vec![(range, new.to_string())], window, cx));
    // 편집이 칸에 닿아 포크가 칸을 버린다 — 다시 훑기 전까지 원문이 비치지 않게 같은 자리에 뒤집은 칸을 바로 건다
    let mut boxes = crate::live_boxes::get(&e, Part::Syntax, cx);
    for b in boxes.iter_mut().filter(|b| b.range == click.range) {
        b.id = SYNTAX_BIT | if done { BOX_TASK_OPEN } else { BOX_TASK_DONE };
    }
    crate::live_boxes::set(&e, Part::Syntax, boxes, cx);
}

/// 열린 편집기 모두 다시(설정·명령이 바꾼 뒤).
pub(crate) fn refresh_all(cx: &mut App) {
    let editors: Vec<WeakEntity<EditorState>> = cx.try_global::<Slots>().map(|s| s.0.values().map(|v| v.editor.clone()).collect()).unwrap_or_default();
    for e in editors {
        if let Some(id) = e.upgrade().map(|e| e.entity_id()) {
            if let Some(slot) = cx.default_global::<Slots>().0.get_mut(&id) {
                slot.last = None;
            }
        }
        refresh(&e, cx);
    }
}

gpui_kit::actions!(md_live_preview, [ToggleLivePreview]);

/// 보기 > 편집기 표시 자리(원본 `AddCommandItem(LEditorDisplay, mdcToggleLivePreview)`) — 자리 정리는 `menu_layout.rs`.
pub(crate) const MENU: &str = "view/display";

pub(crate) fn register(reg: &mut lumi_shell::ActionRegistry) -> Result<(), lumi_shell::RegistryError> {
    // 켜고 끄기는 편집기만 보기에서만(나란히·미리보기만에서는 그리지 않으므로 흐림 — 설정 값은 그대로 남는다)
    reg.register(
        lumi_shell::ActionSpec::new("view.live_preview", ToggleLivePreview)
            .icon(gpui_kit::assets::IconName::Eye)
            .menu(MENU, 125)
            .enabled_when(toggle_available)
            .checked(enabled),
    )?;
    Ok(())
}

/// 보기 형태가 바뀌었다(`view_mode`·`cmd_gaps::set_preview_only`·`area.toggle_preview`): 열린 편집기 모두 다시 판정해 걸거나 걷는다.
pub(crate) fn refresh_all_for_mode(cx: &mut App) {
    refresh_all(cx);
    crate::live_blocks::refresh_all(cx);
    lumi_shell::refresh_menus(cx);
}

/// 상태 표시줄 칸(원본 `FLivePreviewPanel`: 글은 늘 「실시간 미리보기」, 켜짐은 눈 아이콘·꺼짐은 눈 감은 아이콘 + 흐림, 누르면 켜고 끈다).
/// 편집기만 보기가 아니면 칸을 숨긴다(해당 없는 칸은 흐리게 두지 않는다 — 다른 상태 표시줄 칸과 같은 규칙).
pub(crate) fn status_chip(cx: &App) -> Option<AnyElement> {
    if !toggle_available(cx) {
        return None;
    }
    let theme = cx.theme();
    let on = enabled(cx);
    Some(
        lumi_shell::chrome::chip("md-status-live")
            .icon(if on { Lucide::Eye } else { Lucide::EyeOff })
            .icon_color(if on { theme.foreground } else { theme.muted_foreground })
            .debug_selector("md-status-live")
            .build(cx)
            .flex_none()
            .tooltip(t!("mdlive.status.tip"))
            .on_click(move |_, _, cx| {
                if toggle_available(cx) {
                    let _ = lumi_shell::dispatch(cx, "view.live_preview");
                }
            })
            .into_any_element(),
    )
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &ToggleLivePreview, cx| {
        // 편집기만 보기가 아니면 바꾸지 않는다(메뉴는 흐리지만 단축키·명령 팔레트·스크립트로도 올 수 있다)
        if !toggle_available(cx) {
            return;
        }
        crate::manage::editor_prefs::update(cx, |e| e.live_preview = !e.live_preview);
        refresh_all(cx);
        // 소스 안 위젯(7차 D)은 실시간 미리보기가 켜져 있을 때만
        crate::live_blocks::refresh_all(cx);
        lumi_shell::refresh_menus(cx);
        cx.refresh_windows();
    });
}
