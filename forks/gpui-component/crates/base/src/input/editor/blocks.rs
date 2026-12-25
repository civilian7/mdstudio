// lumiStudio: 새 파일 (2026-11-04) — 편집기 블록(blocks): 원문 줄 위 덧그림·줄 아래 빈 칸 (MDStudio 실시간 미리보기 표·수식·그림·제목)
// lumiStudio: 수정함 (2026-11-10) — 좁은 줄(`set_tight_lines`: 글자 크기는 그대로, 행 높이만 줄인다 — 괘선 줄, row_heights.rs)
// lumiStudio: 수정함 (2026-11-04, MDStudio 8차 E) — 줄마다 다른 높이(`text_scale` 글자 배율·`extra_below` 반 줄 단위 빈 칸, row_heights.rs)
// lumiStudio: 수정함 (2026-11-04, MDStudio 9차 H) — 블록을 바꾸면 배율 줄 소프트 줄 바꿈을 다시(`sync_line_scales`)
// lumiStudio: 수정함 (2026-11-06) — 덮은 블록 드러내기가 드러내기 그룹 모드의 읽기 전용 규칙을 따름(`block_reveal_lines`, conceal_reveal.rs)
// lumiStudio: 수정함 (2026-11-06, 실시간 미리보기 코드 블록 상자) — `EditorBlock::reveal_lines`(덮는 줄보다 넓은 드러내기 줄, 편집을 따라감)
// lumiStudio: 수정함 (2026-11-12) — `EditorBlock::pinned`(선택이 닿아도 덮개를 드러내지 않는다 — 실시간 미리보기 다이어그램·블록 수식은 「코드 편집」 상태에서만 원문)
// lumiStudio: 수정함 (2026-11-19) — `EditorBlock::with_total_height`(블록 전체 높이 — 덮는 원문 줄이 접혀도 빈 칸을 그만큼 줄인다, row_heights.rs `block_extra_below`)
//! 편집기 블록.
//!
//! - 앱이 줄 묶음마다 블록을 둔다([`EditorBlock`]: 덮는 줄 `lines`, 그 아래 빈 칸 줄 수 `rows_below`, 덮을지 `cover`).
//!   블록은 **문서가 아니다**: 기록·값·저장·복사·찾기는 원문 그대로다.
//! - **줄 아래 빈 칸**(`rows_below`)은 코드 렌즈 줄과 같은 방식이다: 편집기 한 줄(`line_height`) 높이의 시각 행을 마지막
//!   덮는 줄 아래(= 다음 줄 위)에 끼운다. 세로 좌표에만 "시각 행 = 표시 행 + 그 앞 끼운 행 수" 한 겹이 더해지고, 표시 행
//!   API·캐럿 이동·접기·열 블록·여러 캐럿·찾기·실행 취소는 블록을 모른다(docs/37 3절과 같은 전제). 그래서 줄 높이는
//!   **한 줄 단위**로만 커진다(제목 줄 높이 키우기 = 제목 줄 + 빈 칸 한 줄).
//! - **덧그림**(`cover`): 선택(여러 캐럿 각각·열 블록 각 행·여러 줄 선택·IME 조합)이 덮는 줄에 닿지 않으면, 앱 그리기
//!   ([`BlockRenderer`])가 덮는 줄과 빈 칸 전체(`cover_height + rows_below 줄`) 위에 불투명 바탕으로 그린다 — 원문 글자는
//!   가려진다. 닿으면(같은 프레임에) 원문이 보이고 그리기는 빈 칸에만 불린다(`revealed = true`). 캐럿이 덮인 글 위에
//!   놓이는 일이 없다(표기 감추기 `conceal.rs`와 같은 규칙). 단 `pinned` 블록은 선택이 닿아도 덮은 채다(드러낼 때는 앱이
//!   `pinned` 를 끈다 — 캐럿을 덮인 줄 밖에 두는 것도 앱 몫).
//! - 덧그림 위 누르기는 편집기에 가지 않고(`block_mouse_except_scroll`, 휠은 편집기로) 누른 줄 처음에 캐럿을 둔다 →
//!   그 줄이 드러난다. 빈 칸 누르기는 마지막 덮는 줄 끝.
//! - 블록은 편집을 따라간다: 첫 줄·마지막 줄을 북마크 규칙으로 옮긴다(줄 안 편집은 그대로 남아 빈 칸이 사라지지 않는다 —
//!   타자 중 화면이 튀지 않게). 첫·마지막 줄이 통째로 지워지면 블록도 사라진다. 앱이 다시 계산해 바꿀 때까지 남는다.
//! - 덮는 줄 가운데 하나라도 접혀 숨으면 블록도 숨는다.
//! - 블록이 하나도 없으면 이 층은 읽기 한 번뿐이다(코드 렌즈만 쓰는 편집기의 세로 좌표는 예전 경로 그대로).

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Hsla, InteractiveElement as _, IntoElement as _, MouseButton, ParentElement as _,
    Pixels, SharedString, Styled as _, Window, div, point, px, size,
};
use ropey::Rope;

use super::{EditorMode, InputBaseState, LineBookmark, RopeExt as _, adjust_bookmarks_for_edit};

/// 블록 하나. `lines`(0부터, 끝 제외)는 덮는 줄 — 비어 있으면 버린다. `id`는 앱 몫(그리기가 받는다).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EditorBlock {
    pub lines: Range<usize>,
    /// 마지막 덮는 줄 아래에 끼우는 빈 칸 줄 수(한 줄 = 편집기 줄 높이).
    pub rows_below: usize,
    /// 선택이 닿지 않으면 덮는 줄 위에 그린다(거짓이면 빈 칸에만 그린다).
    pub cover: bool,
    pub id: u64,
    /// lumiStudio 8차 E: 덮는 줄의 글자 배율(천분율, 1000 = 1배). 1배가 아니면 그 줄을 이 배율 글꼴로 배치하고 줄(행)
    /// 높이도 이 배율만큼 커진다 — 캐럿이 그 줄에 있어도 캐럿 x·선택·IME 자리가 큰 글씨와 맞는다(row_heights.rs).
    pub text_scale_milli: u32,
    /// lumiStudio 8차 E: `rows_below` 뒤에 더하는 빈 칸(천분율 줄 단위 — 반 줄 = 500). 화소 높이 = 줄 높이 × 이 값 / 1000.
    pub extra_below_milli: u32,
    /// lumiStudio: 이 줄들(0부터, 끝 제외)에 선택이 닿아도 덮개를 드러낸다(`lines` 에 더해 — 코드 블록 머리 줄 덮개가 블록 안
    /// 캐럿에 드러나게). `None` 이면 `lines` 만. 편집을 따라간다.
    pub reveal_lines: Option<Range<usize>>,
    /// lumiStudio (2026-11-12): 선택이 닿아도 덮개를 드러내지 않는다(`cover` 인 블록만 뜻이 있다 — 그리기는 늘
    /// `revealed = false`). 언제 드러낼지는 앱이 이 값을 바꿔 정한다(MDStudio 다이어그램·블록 수식의 「코드 편집」 상태).
    pub pinned: bool,
    /// lumiStudio (2026-11-19): 덮는 줄 + 빈 칸 전체 높이(천분율 줄 단위, 0 = 쓰지 않음 — `extra_below_milli` 를 그대로 쓴다).
    /// 정하면 빈 칸 = 이 높이 − 덮는 줄의 실제 표시 높이(소프트 줄 바꿈 행·글자 배율 포함) − `rows_below`(0 아래로는 안 감)라
    /// 원문 줄이 좁은 창에서 여러 행으로 접혀도 블록 높이가 그대로다([`Self::with_total_height`], row_heights.rs).
    pub total_milli: u32,
}

impl EditorBlock {
    pub fn new(lines: Range<usize>, rows_below: usize, cover: bool, id: u64) -> Self {
        Self {
            lines,
            rows_below,
            cover,
            id,
            text_scale_milli: 1000,
            extra_below_milli: 0,
            reveal_lines: None,
            pinned: false,
            total_milli: 0,
        }
    }

    /// lumiStudio (2026-11-19): 덮는 줄과 빈 칸을 합친 블록 전체 높이(줄 단위, 0~400 줄로 자른다 — [`Self::total_milli`]).
    /// 덮는 줄이 이보다 높으면(원문이 많이 접힘) 빈 칸 없이 덮는 줄 높이다.
    pub fn with_total_height(mut self, lines: f32) -> Self {
        self.total_milli = (lines.clamp(0., 400.) * 1000.).round() as u32;
        self
    }

    /// 블록 전체 높이(줄 단위, [`Self::with_total_height`]). 정하지 않았으면 `None`.
    pub fn total_height(&self) -> Option<f32> {
        (self.total_milli != 0).then(|| self.total_milli as f32 / 1000.)
    }

    /// lumiStudio (2026-11-12): 선택이 닿아도 드러내지 않는다([`Self::pinned`]).
    pub fn with_pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    /// lumiStudio: 덮개를 드러내는 줄을 넓힌다([`Self::reveal_lines`]).
    pub fn with_reveal_lines(mut self, lines: Range<usize>) -> Self {
        self.reveal_lines = (lines.start < lines.end).then_some(lines);
        self
    }

    /// lumiStudio 8차 E: 덮는 줄의 글자 배율(0.5~4 로 자른다).
    pub fn with_text_scale(mut self, scale: f32) -> Self {
        self.text_scale_milli = (scale.clamp(0.5, 4.0) * 1000.).round() as u32;
        self
    }

    /// lumiStudio 8차 E: `rows_below` 뒤에 더하는 빈 칸(줄 단위, 소수 가능 — 0~200 줄로 자른다).
    pub fn with_extra_below(mut self, lines: f32) -> Self {
        self.extra_below_milli = (lines.clamp(0., 200.) * 1000.).round() as u32;
        self
    }

    /// 덮는 줄의 글자 배율.
    pub fn text_scale(&self) -> f32 {
        if self.text_scale_milli == 0 { 1. } else { self.text_scale_milli as f32 / 1000. }
    }

    /// `rows_below` 뒤에 더하는 빈 칸(줄 단위).
    pub fn extra_below(&self) -> f32 {
        self.extra_below_milli as f32 / 1000.
    }

    /// 화소 누적 높이 표가 필요한가(1배 글씨·소수 빈 칸 없음이면 예전 한 줄 단위 경로).
    pub(crate) fn has_fractional_height(&self) -> bool {
        (self.text_scale_milli != 1000 && self.text_scale_milli != 0) || self.extra_below_milli != 0 || self.total_milli != 0
    }
}

/// 그리기에 넘기는 자리.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockContext {
    /// 선택이 덮는 줄에 닿아 원문이 보인다(그릴 곳 = 빈 칸만). `cover`가 거짓인 블록은 늘 참.
    pub revealed: bool,
    /// 그릴 곳 크기(글 영역 너비 × 높이).
    pub size: gpui::Size<Pixels>,
    /// 덮는 줄 높이(소프트 줄 바꿈 행 포함). 드러났으면 0.
    pub cover_height: Pixels,
    pub line_height: Pixels,
    /// 편집기 글자 크기.
    pub text_size: Pixels,
}

/// 블록 그리기(앱 테마로 만든 요소). `None`이면 그 블록은 이번에 그리지 않는다(덮지 않고 원문이 보인다).
pub type BlockRenderer = Rc<dyn Fn(&EditorBlock, &BlockContext, &mut Window, &mut App) -> Option<AnyElement>>;

/// 끼운 행 표: 표시 행 `anchors[k]` 바로 위에 `counts[k]` 줄(코드 렌즈 줄 + 블록 빈 칸).
#[derive(Debug, Default, PartialEq)]
pub(crate) struct RowGaps {
    anchors: Vec<usize>,
    counts: Vec<usize>,
    /// `cum[k]` = `counts[..k]`의 합(길이 = anchors + 1).
    cum: Vec<usize>,
}

impl RowGaps {
    /// (닻 표시 행, 줄 수) 모음(순서·겹침 무관)으로 만든다. 같은 닻은 더한다.
    pub(crate) fn new(mut items: Vec<(usize, usize)>) -> Self {
        items.retain(|(_, n)| *n > 0);
        items.sort_unstable_by_key(|(a, _)| *a);
        let mut anchors: Vec<usize> = Vec::with_capacity(items.len());
        let mut counts: Vec<usize> = Vec::with_capacity(items.len());
        for (a, n) in items {
            if anchors.last() == Some(&a) {
                *counts.last_mut().unwrap() += n;
            } else {
                anchors.push(a);
                counts.push(n);
            }
        }
        let mut cum = Vec::with_capacity(counts.len() + 1);
        cum.push(0);
        for n in &counts {
            cum.push(cum.last().unwrap() + n);
        }
        Self { anchors, counts, cum }
    }

    pub(crate) fn total(&self) -> usize {
        *self.cum.last().unwrap_or(&0)
    }

    /// 표시 행 `row`의 시각 행: 그 행 이하 닻의 줄 수만큼 내려간다.
    pub(crate) fn visual_of(&self, row: usize) -> usize {
        row + self.cum[self.anchors.partition_point(|&a| a <= row)]
    }

    /// 시각 행 → `Ok(표시 행)` 또는 `Err(닻 표시 행)`(끼운 줄).
    pub(crate) fn resolve(&self, visual: usize) -> Result<usize, usize> {
        // 닻 k 의 첫 끼운 행 = anchors[k] + cum[k] (오름차순).
        let (mut lo, mut hi) = (0, self.anchors.len());
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.anchors[mid] + self.cum[mid] <= visual {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        match lo.checked_sub(1) {
            Some(k) if visual < self.anchors[k] + self.cum[k] + self.counts[k] => Err(self.anchors[k]),
            Some(k) => Ok(visual - self.cum[k + 1]),
            None => Ok(visual),
        }
    }

    /// 표시 행 `row` 바로 위에 끼운 줄 수.
    pub(crate) fn count_at(&self, row: usize) -> usize {
        self.anchors.binary_search(&row).map_or(0, |k| self.counts[k])
    }
}

/// 편집기의 블록 모음(표시 지도가 갖는다 — 세로 좌표가 블록을 알아야 해서).
#[derive(Default)]
pub(crate) struct Blocks {
    /// 첫 줄 순서.
    items: Vec<EditorBlock>,
    renderer: Option<BlockRenderer>,
    /// 블록이 바뀔 때마다 오른다(끼운 행 표 기억을 무른다).
    rev: Cell<u64>,
    /// ((투영 판, 블록 판, 렌즈 판), 끼운 행 표).
    gaps: RefCell<Option<((u64, u64, u64), Rc<RowGaps>)>>,
    /// lumiStudio 8차 E: ((투영 판, 블록 판), 소수 높이 표 — row_heights.rs).
    pub(crate) fracs: RefCell<Option<((u64, u64), Rc<super::row_heights::FracRows>)>>,
    /// lumiStudio: 좁은 줄(버퍼 줄 범위 → 행 높이 배율 < 1, 첫 줄 순서·겹치지 않음). 글자 크기는 그대로다(row_heights.rs).
    pub(crate) tight: Vec<(Range<usize>, f32)>,
}

impl std::fmt::Debug for Blocks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Blocks").field("items", &self.items).finish()
    }
}

impl Blocks {
    pub(crate) fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub(crate) fn items(&self) -> &[EditorBlock] {
        &self.items
    }

    /// lumiStudio 8차 E: 블록 판(소수 높이 표 기억 열쇠).
    pub(crate) fn rev(&self) -> u64 {
        self.rev.get()
    }

    fn bump(&self) {
        self.rev.set(self.rev.get().wrapping_add(1));
        self.gaps.borrow_mut().take();
        self.fracs.borrow_mut().take();
    }

    /// 편집 하나를 반영한다(첫·마지막 줄을 북마크 규칙으로 옮긴다).
    pub(crate) fn adjust_for_edit(&mut self, old_text: &Rope, range: &Range<usize>, new_text: &str) {
        if self.items.is_empty() {
            return;
        }
        self.items = adjust_blocks_for_edit(&self.items, old_text, range, new_text);
        self.bump();
    }
}

/// 덮는 줄이 비었거나 앞 블록과 겹치는 블록을 버리고 첫 줄 순서로 놓는다.
pub fn normalize_blocks(mut blocks: Vec<EditorBlock>) -> Vec<EditorBlock> {
    blocks.retain(|b| b.lines.start < b.lines.end);
    blocks.sort_by_key(|b| (b.lines.start, b.lines.end));
    let mut out: Vec<EditorBlock> = Vec::with_capacity(blocks.len());
    for b in blocks {
        if out.last().is_some_and(|last| b.lines.start < last.lines.end) {
            continue;
        }
        out.push(b);
    }
    out
}

/// 편집 하나 뒤의 블록.
pub fn adjust_blocks_for_edit(items: &[EditorBlock], old_text: &Rope, range: &Range<usize>, new_text: &str) -> Vec<EditorBlock> {
    let moved = items
        .iter()
        .filter_map(|b| {
            let marks = [LineBookmark::new(b.lines.start), LineBookmark::new(b.lines.end - 1)];
            let first = adjust_bookmarks_for_edit(&marks[..1], old_text, range, new_text);
            let last = adjust_bookmarks_for_edit(&marks[1..], old_text, range, new_text);
            let (s, e) = (first.first()?.line, last.first()?.line);
            // 드러내기 줄도 같은 규칙으로(첫·끝 줄이 지워지면 덮는 줄만)
            let reveal_lines = b.reveal_lines.as_ref().and_then(|r| {
                let m = [LineBookmark::new(r.start), LineBookmark::new(r.end - 1)];
                let a = adjust_bookmarks_for_edit(&m[..1], old_text, range, new_text).first()?.line;
                let z = adjust_bookmarks_for_edit(&m[1..], old_text, range, new_text).first()?.line;
                (a <= z).then(|| a..z + 1)
            });
            (s <= e).then(|| EditorBlock { lines: s..e + 1, reveal_lines, ..b.clone() })
        })
        .collect();
    normalize_blocks(moved)
}

impl super::DisplayMap {
    /// lumiStudio: 블록이 있는가(없으면 세로 좌표는 렌즈만 보는 예전 경로).
    pub(crate) fn has_blocks(&self) -> bool {
        !self.blocks.is_empty()
    }

    /// lumiStudio: 블록이 보이는가(덮는 줄이 하나도 숨지 않았다).
    pub(crate) fn block_visible(&self, b: &EditorBlock) -> bool {
        b.lines.end <= self.buffer_line_count() && b.lines.clone().all(|l| !self.is_buffer_line_hidden(l))
    }

    /// lumiStudio: 끼운 행 표(렌즈 줄 + 블록 빈 칸). 판이 같으면 기억한 값.
    pub(crate) fn row_gaps(&self) -> Rc<RowGaps> {
        let key = (self.projection_rev(), self.blocks.rev.get(), self.code_lenses.rev());
        if let Some((k, gaps)) = self.blocks.gaps.borrow().as_ref()
            && *k == key
        {
            return gaps.clone();
        }
        let mut items: Vec<(usize, usize)> = self.code_lens_anchor_rows().iter().map(|&a| (a, 1)).collect();
        for b in &self.blocks.items {
            if b.rows_below == 0 || !self.block_visible(b) {
                continue;
            }
            if let Some(r) = self.buffer_line_to_display_row_range(b.lines.end - 1) {
                items.push((r.end, b.rows_below));
            }
        }
        let gaps = Rc::new(RowGaps::new(items));
        *self.blocks.gaps.borrow_mut() = Some((key, gaps.clone()));
        gaps
    }

    /// lumiStudio: 이 버퍼 줄 첫 행 바로 위에 끼운 줄 수(렌즈 줄 + 앞 블록 빈 칸).
    pub fn gap_rows_above_line(&self, line: usize) -> usize {
        if !self.has_blocks() {
            return usize::from(self.has_visible_code_lens(line));
        }
        match self.buffer_line_to_display_row_range(line) {
            Some(r) => self.row_gaps().count_at(r.start),
            None => 0,
        }
    }
}

/// 블록 하나를 그릴 자리(prepaint 가 모은다).
pub(crate) struct BlockPlacement {
    pub(crate) block: EditorBlock,
    /// 편집기 원점(스크롤 반영)에서 그릴 곳 위쪽까지.
    pub(crate) top: Pixels,
    pub(crate) context: BlockContext,
}

/// 보이는 블록의 자리(글 영역 기준 y, 스크롤 반영 전). `viewport` = 보이는 y 범위(같은 기준).
/// `shift_after` = (이 줄보다 아래 블록은, 이만큼 민다 — 캐럿 줄 뒤 유령 줄).
pub(crate) fn block_placements<M: super::InputModeKind>(
    state: &InputBaseState<M>,
    visible_lines: &Range<usize>,
    viewport: Range<Pixels>,
    line_height: Pixels,
    text_size: Pixels,
    width: Pixels,
    shift_after: Option<(usize, Pixels)>,
) -> Vec<BlockPlacement> {
    let dm = &state.display_map;
    if dm.blocks.is_empty() || dm.blocks.renderer.is_none() {
        return Vec::new();
    }
    let items = dm.blocks.items();
    // 보이는 줄 위에서 끝나는 블록(빈 칸이 보이는 줄 위에 있다)도 고른다.
    let first = items.partition_point(|b| b.lines.end < visible_lines.start);
    // lumiStudio: 드러내기 그룹 모드의 읽기 전용 편집기는 덮은 블록도 드러내지 않는다(conceal_reveal.rs)
    let touched = if items[first..].iter().any(|b| b.cover) { state.block_reveal_lines() } else { Vec::new() };
    let mut out = Vec::new();
    for b in items[first..].iter().take_while(|b| b.lines.start < visible_lines.end.max(visible_lines.start + 1)) {
        if !dm.block_visible(b) {
            continue;
        }
        let (Some(first_r), Some(last_r)) =
            (dm.buffer_line_to_display_row_range(b.lines.start), dm.buffer_line_to_display_row_range(b.lines.end - 1))
        else {
            continue;
        };
        // lumiStudio 8차 E: 화소 누적 높이(글자 배율·소수 빈 칸, row_heights.rs).
        let last_row = last_r.end.saturating_sub(1);
        let cover_top = dm.y_for_display_row(first_r.start, line_height);
        let cover_bottom = dm.y_for_display_row(last_row, line_height) + line_height * dm.row_height_units(last_row);
        let below = line_height * (b.rows_below as f32 + dm.block_extra_below(b));
        // lumiStudio (2026-11-12): 붙박은 덮개(`pinned`)는 선택이 닿아도 덮은 채
        let revealed = !b.cover
            || (!b.pinned && (lines_touch(&touched, &b.lines) || b.reveal_lines.as_ref().is_some_and(|r| lines_touch(&touched, r))));

        let (mut top, height) =
            if revealed { (cover_bottom, below) } else { (cover_top, cover_bottom - cover_top + below) };
        if height <= px(0.) {
            continue;
        }
        if let Some((line, dy)) = shift_after
            && b.lines.start > line
        {
            top += dy;
        }
        if top + height <= viewport.start || top >= viewport.end {
            continue;
        }
        let context = BlockContext {
            revealed,
            size: size(width.max(px(1.)), height),
            cover_height: if revealed { px(0.) } else { cover_bottom - cover_top },
            line_height,
            text_size,
        };
        out.push(BlockPlacement { block: b.clone(), top, context });
    }
    out
}

fn lines_touch(touched: &[(usize, usize)], lines: &Range<usize>) -> bool {
    touched.iter().any(|&(a, b)| a < lines.end && lines.start <= b)
}

/// 블록 요소를 만들어 prepaint 한다(`element.rs`가 paint 한다). `text_left` = 글 영역 왼쪽(가로 스크롤 없음),
/// `origin_y` = 편집기 원점 y(세로 스크롤 반영).
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_blocks<M: super::InputModeKind>(
    renderer: BlockRenderer,
    placements: Vec<BlockPlacement>,
    text_left: Pixels,
    origin_y: Pixels,
    background: Hsla,
    state: gpui::Entity<InputBaseState<M>>,
    window: &mut Window,
    cx: &mut App,
) -> (Vec<AnyElement>, Vec<Bounds<Pixels>>) {
    let mut out = Vec::with_capacity(placements.len());
    let mut rects = Vec::with_capacity(placements.len());
    for p in placements {
        let Some(inner) = renderer(&p.block, &p.context, window, cx) else { continue };
        let block = p.block.clone();
        let ctx = p.context;
        let id = block.id;
        let start = block.lines.start;
        let origin = point(text_left, origin_y + p.top);
        let mut el = div()
            .id(SharedString::from(format!("lumi-editor-block-{start}")))
            .debug_selector(move || format!("lumi-editor-block-{id}"))
            .w(ctx.size.width)
            .h(ctx.size.height)
            .overflow_hidden()
            .bg(background)
            // 블록 위 누르기는 편집기에 가지 않는다 — 누른 줄로 캐럿을 옮겨 드러낸다. 휠은 편집기로.
            .block_mouse_except_scroll()
            .on_mouse_move({
                let state = state.clone();
                move |_, _, cx| state.update(cx, |s, cx| s.lens_hovered(cx))
            })
            .on_mouse_down(MouseButton::Left, {
                let state = state.clone();
                move |ev, window, cx| {
                    cx.stop_propagation();
                    let dy = ev.position.y - origin.y;
                    let state = state.clone();
                    let block = block.clone();
                    // 다른 처리기(그리기 안 단추 등)가 먼저 받았으면 여기 오지 않는다. 끝난 뒤 옮긴다.
                    window.defer(cx, move |window, cx| {
                        state.update(cx, |s, cx| s.reveal_block_at(&block, &ctx, dy, window, cx));
                    });
                }
            })
            .child(inner)
            .into_any_element();
        el.prepaint_as_root(origin, ctx.size.into(), window, cx);
        rects.push(Bounds::new(origin, ctx.size));
        out.push(el);
    }
    (out, rects)
}

/// 블록 요소 모음(prepaint 결과): 요소, 화면 사각형(호버 카드 막기), (표지, 위쪽 y, 드러났는가)(시험).
pub(crate) type PreparedBlocks = (Vec<AnyElement>, Vec<Bounds<Pixels>>, Vec<(u64, Pixels, bool)>);

/// `element.rs` prepaint 에서 부른다: 보이는 블록을 골라 요소를 만든다. `bounds` = 스크롤 반영 글 상자,
/// `input_bounds` = 보이는 칸, `text_left` = 글 영역 왼쪽(가로 스크롤 없음), `width` = 글 영역 너비,
/// `ghost` = (캐럿 줄, 유령 줄 높이).
#[allow(clippy::too_many_arguments)]
pub(crate) fn prepaint_blocks<M: super::InputModeKind>(
    state: &gpui::Entity<InputBaseState<M>>,
    visible_lines: &Range<usize>,
    bounds: &Bounds<Pixels>,
    input_bounds: &Bounds<Pixels>,
    text_left: Pixels,
    width: Pixels,
    line_height: Pixels,
    text_size: Pixels,
    ghost: Option<(usize, Pixels)>,
    window: &mut Window,
    cx: &mut App,
) -> PreparedBlocks {
    let (renderer, placements, background) = {
        let s = state.read(cx);
        let Some(renderer) = s.block_renderer() else { return Default::default() };
        let viewport = (input_bounds.top() - bounds.origin.y)..(input_bounds.bottom() - bounds.origin.y);
        let placements = block_placements(s, visible_lines, viewport, line_height, text_size, width, ghost);
        (renderer, placements, s.editor_style.background)
    };
    if placements.is_empty() {
        return Default::default();
    }
    let painted = placements.iter().map(|p| (p.block.id, p.top, p.context.revealed)).collect();
    let (elements, rects) = layout_blocks(renderer, placements, text_left, bounds.origin.y, background, state.clone(), window, cx);
    (elements, rects, painted)
}

impl<M: super::InputModeKind> InputBaseState<M> {
    /// lumiStudio: 블록 그리기 처리기(블록 층 전체를 켜고 끈다: `None`이면 블록도 그리지 않는다 — 빈 칸은 남는다).
    pub(crate) fn block_renderer(&self) -> Option<BlockRenderer> {
        self.display_map.blocks.renderer.clone()
    }

    /// 블록 위 누르기: 덮은 줄이면 누른 줄 처음, 빈 칸이면 마지막 덮는 줄 끝에 캐럿.
    pub(crate) fn reveal_block_at(&mut self, block: &EditorBlock, ctx: &BlockContext, dy: Pixels, window: &mut Window, cx: &mut Context<Self>) {
        let line = if dy < ctx.cover_height {
            // 소프트 줄 바꿈이면 줄마다 행이 여럿이다: 덮는 줄을 차례로 행 수만큼 센다.
            // lumiStudio 8차 E: 글자 배율이 걸린 줄은 행이 그만큼 높다.
            let mut row = (dy / (ctx.line_height * block.text_scale())).floor().max(0.) as usize;
            let mut target = block.lines.end - 1;
            for l in block.lines.clone() {
                let n = self.display_map.visible_wrap_row_count_for_buffer_line(l).max(1);
                if row < n {
                    target = l;
                    break;
                }
                row -= n;
            }
            Some(target)
        } else {
            None
        };
        let offset = match line {
            Some(l) => self.text.line_start_offset(l.min(self.text.lines_len().saturating_sub(1))),
            None => {
                let l = (block.lines.end - 1).min(self.text.lines_len().saturating_sub(1));
                self.text.line_start_offset(l) + self.text.slice_line(l).len()
            }
        };
        self.set_selected_range(offset..offset, cx);
        self.focus(window, cx);
        cx.notify();
    }
}

impl InputBaseState<EditorMode> {
    /// lumiStudio: 블록을 바꾼다(덮는 줄이 비었거나 앞 블록과 겹치면 버리고 첫 줄 순서로). 첫 보이는 줄 위 끼운 행
    /// 수가 바뀌면 글이 튀지 않게 스크롤을 그만큼 보정한다(코드 렌즈와 같은 규칙).
    pub fn set_blocks(&mut self, blocks: Vec<EditorBlock>, cx: &mut Context<Self>) {
        let blocks = normalize_blocks(blocks);
        if blocks == self.display_map.blocks.items {
            return;
        }
        let anchor = self.last_layout.as_ref().and_then(|l| l.visible_buffer_lines.first().copied());
        // lumiStudio 8차 E: 소수 높이까지 센 세로 위치로 보정한다(row_heights.rs).
        let y_units = |dm: &super::DisplayMap, line: usize| dm.y_units_for_display_row(dm.buffer_line_to_display_row(line));
        let before = anchor.map(|line| y_units(&self.display_map, line));
        self.display_map.blocks.items = blocks;
        self.display_map.blocks.bump();
        // lumiStudio 9차 H: 배율이 달라진 줄은 `너비 ÷ 배율`로 다시 끊는다(row_heights.rs)
        self.display_map.sync_line_scales(cx);
        if let (Some(line), Some(before), Some(layout)) = (anchor, before, self.last_layout.as_ref()) {
            let after = y_units(&self.display_map, line);
            let offset = self.scroll_handle.offset();
            if after != before && offset.y < px(0.) {
                let delta = layout.line_height * (after - before);
                self.scroll_handle.set_offset(point(offset.x, (offset.y - delta).min(px(0.))));
            }
        }
        cx.notify();
    }

    /// lumiStudio: 좁은 줄을 바꾼다 — 그 버퍼 줄들의 행 높이만 `줄 높이 × 배율`(0.5~1)로 줄인다(글자 크기·줄 바꿈은 그대로).
    /// 괘선 문자는 글꼴의 타고난 줄 높이를 꽉 채우게 그려져 있어, 줄 간격이 그보다 크면 세로선이 줄마다 끊긴다. 범위는 첫 줄
    /// 순서로 맞추고 겹치는 것·빈 것·배율 1 이상은 버린다. 블록이 글자 배율을 건 줄은 블록이 이긴다. 편집을 따라 옮기지
    /// 않으므로 글이 바뀌면 부르는 쪽이 다시 건다. 보이는 첫 줄이 튀지 않게 스크롤을 보정한다(`set_blocks` 와 같은 규칙).
    pub fn set_tight_lines(&mut self, lines: Vec<(Range<usize>, f32)>, cx: &mut Context<Self>) {
        let lines = super::row_heights::normalize_tight(lines);
        if lines == self.display_map.blocks.tight {
            return;
        }
        let anchor = self.last_layout.as_ref().and_then(|l| l.visible_buffer_lines.first().copied());
        let y_units = |dm: &super::DisplayMap, line: usize| dm.y_units_for_display_row(dm.buffer_line_to_display_row(line));
        let before = anchor.map(|line| y_units(&self.display_map, line));
        self.display_map.blocks.tight = lines;
        self.display_map.blocks.bump();
        if let (Some(line), Some(before), Some(layout)) = (anchor, before, self.last_layout.as_ref()) {
            let after = y_units(&self.display_map, line);
            let offset = self.scroll_handle.offset();
            if after != before && offset.y < px(0.) {
                let delta = layout.line_height * (after - before);
                self.scroll_handle.set_offset(point(offset.x, (offset.y - delta).min(px(0.))));
            }
        }
        cx.notify();
    }

    /// lumiStudio: 지금 좁은 줄.
    pub fn tight_lines(&self) -> &[(Range<usize>, f32)] {
        &self.display_map.blocks.tight
    }

    /// lumiStudio: 블록 그리기 처리기를 걸었는가.
    pub fn has_block_renderer(&self) -> bool {
        self.display_map.blocks.renderer.is_some()
    }

    /// lumiStudio: 지금 블록(편집을 따라 옮겨진 줄).
    pub fn blocks(&self) -> &[EditorBlock] {
        self.display_map.blocks.items()
    }

    /// lumiStudio: 블록 그리기 처리기를 건다(`None`이면 끄고 블록도 비운다).
    pub fn set_block_renderer(&mut self, renderer: Option<BlockRenderer>, cx: &mut Context<Self>) {
        let off = renderer.is_none();
        self.display_map.blocks.renderer = renderer;
        if off {
            self.set_blocks(Vec::new(), cx);
        }
        cx.notify();
    }

    /// lumiStudio: 마지막 그리기에서 그린 블록(블록 표지, 편집기 원점 기준 위쪽 y — 스크롤 반영 전, 드러났는가). 시험용.
    pub fn visible_blocks(&self) -> Vec<(u64, Pixels, bool)> {
        self.painted_blocks.clone()
    }
}

#[cfg(test)]
#[path = "blocks_tests.rs"]
mod ui_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_gaps_merge_lens_and_blocks() {
        // 닻 0(렌즈 1), 3(블록 2 + 렌즈 1), 5(블록 1): 끼운 행 = 시각 0 / 4,5,6 / 9
        let g = RowGaps::new(vec![(3, 2), (0, 1), (5, 1), (3, 1), (7, 0)]);
        assert_eq!(g.total(), 5);
        assert_eq!(g.visual_of(0), 1);
        assert_eq!(g.visual_of(2), 3);
        assert_eq!(g.visual_of(3), 7);
        assert_eq!(g.visual_of(4), 8);
        assert_eq!(g.visual_of(5), 10);
        let resolved: Vec<_> = (0..12).map(|v| g.resolve(v)).collect();
        assert_eq!(
            resolved,
            [Err(0), Ok(0), Ok(1), Ok(2), Err(3), Err(3), Err(3), Ok(3), Ok(4), Err(5), Ok(5), Ok(6)]
        );
        for d in 0..20 {
            assert_eq!(g.resolve(g.visual_of(d)), Ok(d));
        }
        assert_eq!(g.count_at(3), 3);
        assert_eq!(g.count_at(4), 0);
        let empty = RowGaps::new(Vec::new());
        assert_eq!((empty.visual_of(7), empty.resolve(7), empty.total()), (7, Ok(7), 0));
    }

    #[test]
    fn rows_match_code_lens_rows() {
        // 렌즈만이면 code_lens::rows 와 같다.
        let a = [0usize, 3, 4];
        let g = RowGaps::new(a.iter().map(|&r| (r, 1)).collect());
        for d in 0..12 {
            assert_eq!(g.visual_of(d), super::super::code_lens::rows::visual_of(&a, d));
        }
        for v in 0..14 {
            assert_eq!(g.resolve(v), super::super::code_lens::rows::resolve(&a, v));
        }
    }

    #[test]
    fn blocks_follow_edits() {
        let text = Rope::from("# 제목\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n끝\n");
        let items = vec![EditorBlock::new(0..1, 1, true, 1), EditorBlock::new(2..5, 0, true, 2)];
        // 앞에 줄 하나: 둘 다 밀린다
        let out = adjust_blocks_for_edit(&items, &text, &(0..0), "앞\n");
        assert_eq!(out.iter().map(|b| b.lines.clone()).collect::<Vec<_>>(), [1..2, 3..6]);
        // 표 안 칸 고치기: 그대로
        let at = text.line_start_offset(4) + 2;
        let out = adjust_blocks_for_edit(&items, &text, &(at..at + 1), "10");
        assert_eq!(out, items);
        // 표 가운데 줄에 줄 더하기: 표가 한 줄 늘어난다
        let at = text.line_start_offset(4);
        let out = adjust_blocks_for_edit(&items, &text, &(at..at), "| 0 | 0 |\n");
        assert_eq!(out[1].lines, 2..6);
        // 제목 줄을 통째로 지우면 그 블록은 사라진다
        let out = adjust_blocks_for_edit(&items, &text, &(0..text.line_start_offset(1)), "");
        assert_eq!(out.iter().map(|b| (b.id, b.lines.clone())).collect::<Vec<_>>(), [(2, 1..4)]);
        // 겹침·빈 블록은 버린다
        let n = normalize_blocks(vec![
            EditorBlock::new(3..5, 0, true, 1),
            EditorBlock::new(4..6, 0, true, 2),
            EditorBlock::new(7..7, 1, true, 3),
            EditorBlock::new(0..1, 1, false, 4),
        ]);
        assert_eq!(n.iter().map(|b| b.id).collect::<Vec<_>>(), [4, 1]);
    }
}
