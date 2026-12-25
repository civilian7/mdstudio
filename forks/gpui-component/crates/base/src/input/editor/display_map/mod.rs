// lumiStudio: 수정함 (2026-10-15) — `region` 모듈 추가
// lumiStudio: 수정함 (2026-12-09) — 한글 어절 단위 줄바꿈 모듈(`lumi_eojeol`)
// lumiStudio: 수정함 (2026-10-26) — 영역 지시어 꼴(`RegionMarkers`)·짝(`region_pairs`) 공개
// lumiStudio: 수정함 (2026-11-19) — 탭 칸 모듈(`tab_stops`)
// lumiStudio: 수정함 (2026-11-19) — 이모지 표현 칸 모듈(`emoji_runs`)
/// Display mapping system for Editor/Input.
///
/// This module implements a layered display mapping architecture:
/// - **WrapMap**: Handles soft-wrapping (buffer → wrap rows)
/// - **FoldMap**: Handles folding (wrap rows → display rows)
/// - **DisplayMap**: Public facade for Editor/Input
///
/// The goal is to provide a clean, unified API where Editor only needs to know
/// about `BufferPoint ↔ DisplayPoint` mapping, without worrying about internal wrap/fold complexity.
mod display_map;
mod inline_line;
pub(crate) use inline_line::{InlineFragment, InputLine};
mod fold_map;
mod folding;
// lumiStudio: 영역 지시어(`{$REGION}`) 접기 (새 파일)
mod region;
pub use region::{
    Region, RegionDirective, RegionMarkers, RegionPair, parse_comment_region,
    parse_region_directive, parse_region_line, region_pairs, scan_regions, scan_regions_with,
};
// lumiStudio: 탭 하나 = 다음 탭 위치까지 폭 (새 파일)
pub(crate) mod tab_stops;
// lumiStudio: 이모지 표현 자소(VS16·ZWJ·키캡)를 이모지 글꼴로 따로 (새 파일)
pub(crate) mod emoji_runs;
pub use emoji_runs::{EMOJI_FONT_FAMILY, needs_emoji_font};
mod lumi_eojeol;
mod text_wrapper;
mod wrap_map;

// Re-export public API
pub use self::display_map::{DisplayMap, WrappingIndent};
pub(crate) use self::text_wrapper::LineLayout;

// Re-export FoldRange and extract_fold_ranges
pub use folding::FoldRange;

/// Position in the buffer (logical text).
///
/// - `line`: 0-based logical line number (split by `\n`)
/// - `col`: 0-based column offset (byte offset)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BufferPoint {
    pub line: usize,
    pub col: usize,
}

impl BufferPoint {
    pub fn new(line: usize, col: usize) -> Self {
        Self { line, col }
    }
}

/// Position after soft-wrapping but before folding (internal).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct WrapPoint {
    pub row: usize,
    pub col: usize,
}

impl WrapPoint {
    pub(super) fn new(row: usize, col: usize) -> Self {
        Self { row, col }
    }
}

/// Final display position (after soft-wrapping and folding).
///
/// - `row`: 0-based display row (final visible row)
/// - `col`: 0-based display column
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DisplayPoint {
    pub row: usize,
    pub col: usize,
}

impl DisplayPoint {
    pub fn new(row: usize, col: usize) -> Self {
        Self { row, col }
    }
}
