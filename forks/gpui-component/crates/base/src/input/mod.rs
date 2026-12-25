// lumiStudio: 수정함 (2026-11-20) — 코드로 여는 열 블록(`column_block_api` 모듈, `select_column_block`, 새 파일)
// lumiStudio: 수정함 (2026-11-19) — 편집기 이모지 표현 판정·글꼴 공개(`needs_emoji_font`·`EMOJI_FONT_FAMILY`, emoji_runs.rs)
// lumiStudio: 수정함 (2026-11-19) — 이어지는 행 들여쓰기 글자·띠(`continuation_rows` 모듈, 새 파일)
// lumiStudio: 수정함 (2026-11-06) — 편집기 화면 영역 판정(`region_hit` 모듈, `EditorRegion`, 새 파일)
// lumiStudio: 수정함 (2026-11-06) — 거터 색 막대 겹침 모드(`gutter_bars` 모듈, `GutterBar`, 새 파일)
// lumiStudio: 수정함 (2026-11-05) — 보이는 줄 범위 알림(`viewport_watch` 모듈, `VisibleRangeListener`, 새 파일)
// lumiStudio: 수정함 (2026-11-04, MDStudio 8차 E) — 줄마다 다른 높이(`row_heights` 모듈, 새 파일)·줄 안 덧그림 칸 공개(`InlineBox`·`InlineBoxRenderer`)
// lumiStudio: 수정함 (2026-11-04) — 편집기 블록(`blocks` 모듈, `EditorBlock` …)·줄 끝 글(`line_end_text` 모듈, `LineEndText`), 새 파일
// lumiStudio: 수정함 (2026-11-04) — 표기 감추기(`conceal` 모듈, `set_concealed_ranges`, 새 파일)
// lumiStudio: 수정함 (2026-11-06) — 감춘 표기 드러내기 그룹(`conceal_reveal` 모듈, `ConcealReveal`, 새 파일)
// lumiStudio: 수정함 (2026-11-06) — 누를 수 있는 줄 안 칸(`inline_box_click` 모듈, `InlineBoxClick`, 새 파일)
// lumiStudio: 수정함 (2026-10-15) — 영역 지시어 접기 공개(`Region`, `scan_regions` …)
// lumiStudio: 수정함 (2026-10-26) — 영역 지시어 꼴(`RegionMarkers`)·짝(`region_pairs`) 공개
// lumiStudio: 수정함 (2026-10-15) — 줄 북마크(`bookmarks` 모듈, `LineBookmark` …)
// lumiStudio: 수정함 (2026-10-22) — 진단 편집 따라가기·표식(`diagnostic_marks` 모듈)
// lumiStudio: 수정함 (2026-10-23) — 열 블록 선택(`column_select` 모듈, `ColumnSelect*` 액션)
// lumiStudio: 수정함 (2026-10-22) — 고정 진단 카드 자리 고르기(`card_placement` 모듈, 컴포넌트 Popover 가 쓴다)
// lumiStudio: 수정함 (2026-10-24) — 거터 줄 단추(`gutter_actions` 모듈, `GutterAction` …)
// lumiStudio: 수정함 (2026-10-25) — 줄 명령·선택 글 바꾸기·편집 묶음·줄 바꿈 상태(`line_ops` 모듈, 새 파일)
// lumiStudio: 수정함 (2026-10-26) — 초점 잃은 선택 계속 그리기(`inactive_selection` 모듈, 새 파일)
// lumiStudio: 수정함 (2026-10-26) — 코드 렌즈(`code_lens` 모듈, `CodeLens` …, 새 파일)
// lumiStudio: 수정함 (2026-10-25) — 상태 표시줄 캐럿 요약(`caret_status` 모듈, `CaretSummary`, 새 파일)
// lumiStudio: 수정함 (2026-10-27) — 연동 편집(`linked_edit` 모듈, `LinkedEdit`·`LinkProvider`, 새 파일)
// lumiStudio: 수정함 (2026-11-03) — 편집기 매크로 고리(`macro_hooks` 모듈, `TextInputObserver`, 새 파일)
// lumiStudio: 수정함 (2026-10-28) — 구문 색 읽기(`syntax_styles` 모듈, `EditorState::syntax_styles`, 새 파일)
// lumiStudio: 수정함 (2026-10-29) — 거터 북마크 칸 누르기(`bookmark_click` 모듈, `BookmarkGutterClick`, 새 파일)
// lumiStudio: 수정함 (2026-10-30) — 편집기 나누기(`mirror` 모듈, `SplitRole`·`SplitPaneView`, 새 파일)
// lumiStudio: 수정함 (2026-10-31) — 미니맵(`minimap` 모듈, `MinimapStats`, 새 파일)
// lumiStudio: 수정함 (2026-11-07) — 미니맵 닫기 단추(`MinimapCloseHandler`·`MinimapCloseTooltip`, 새 파일 minimap_close.rs)
// lumiStudio: 수정함 (2026-11-03) — 편집기 모양(`lumi_editor_look` 모듈: 오른쪽 안내선·현재 줄 강조·찾은 글 색, 새 파일)
// lumiStudio: 수정함 (2026-11-04) — 글 영역 기하 읽기(`text_geometry` 모듈, `TextGeometry`, 새 파일)
// lumiStudio: 수정함 (2026-11-03) — 고정 스크롤(`sticky_scroll` 모듈, `StickyRange`·`StickyProvider`·`StickyStats`, 새 파일)
//! Text input: the shared editing engine and the three states built on it.
//!
//! Nothing here should be `pub` unless it is reachable from outside the crate.
//! A `pub` on an item behind a private module says something the module path
//! contradicts, and it hides the real API surface from anyone reading it.
#![warn(unreachable_pub)]

use gpui::App;

/// Character used by masked editor modes.
pub(crate) const MASK_CHAR: char = '•';

#[path = "editor/auto_close.rs"]
mod auto_close;
mod base;
// lumiStudio: 줄 북마크 (새 파일)
#[path = "editor/bookmarks.rs"]
mod bookmarks;
// lumiStudio: 거터 북마크 칸 누르기 (새 파일)
#[path = "editor/bookmark_click.rs"]
mod bookmark_click;
// lumiStudio: 들여쓰기 안내선 모양 (새 파일)
#[path = "editor/indent_guide_style.rs"]
mod indent_guide_style;
#[path = "base/blink_cursor.rs"]
pub(crate) mod blink_cursor;
// lumiStudio: 상태 표시줄 캐럿 요약 (새 파일)
#[path = "base/caret_status.rs"]
mod caret_status;
#[path = "base/change.rs"]
mod change;
// lumiStudio: 코드 렌즈 (새 파일)
#[path = "editor/code_lens.rs"]
pub(crate) mod code_lens;
// lumiStudio: 편집기 블록(덧그림·줄 아래 빈 칸) (새 파일)
#[path = "editor/blocks.rs"]
pub(crate) mod blocks;
// lumiStudio: 줄마다 다른 높이(화소 누적 높이 표, MDStudio 8차 E) (새 파일)
#[path = "editor/row_heights.rs"]
pub(crate) mod row_heights;
// lumiStudio: 줄 끝 글 (새 파일)
#[path = "editor/line_end_text.rs"]
pub(crate) mod line_end_text;
#[path = "base/cursor.rs"]
mod cursor;
// lumiStudio: 열 블록 선택 (새 파일)
#[path = "base/column_select.rs"]
mod column_select;
// lumiStudio: 코드로 여는 열 블록 (새 파일)
#[path = "base/column_block_api.rs"]
mod column_block_api;
#[path = "editor/decorations.rs"]
mod decorations;
#[path = "editor/diagnostics.rs"]
mod diagnostics;
// lumiStudio: 진단 편집 따라가기·거터/스크롤바 표식 (새 파일)
#[path = "editor/diagnostic_marks.rs"]
pub(crate) mod diagnostic_marks;
// lumiStudio: 고정 진단 카드 자리 고르기 (새 파일)
#[doc(hidden)]
#[path = "editor/card_placement.rs"]
pub mod card_placement;
#[path = "editor/display_map/mod.rs"]
mod display_map;
// lumiStudio: 거터 줄 단추 (새 파일)
#[path = "editor/gutter_actions.rs"]
pub(crate) mod gutter_actions;
// lumiStudio: 거터 색 막대(겹침 모드, 새 파일)
#[path = "editor/gutter_bars.rs"]
pub(crate) mod gutter_bars;
mod editor;
#[path = "base/element.rs"]
mod element;
#[path = "editor/highlighting.rs"]
mod highlighting;
// lumiStudio: 초점 잃은 선택을 비활성 선택색으로 계속 그리기 (새 파일)
#[path = "base/gutter_style.rs"]
mod gutter_style;
#[path = "base/inactive_selection.rs"]
mod inactive_selection;
#[path = "editor/indent.rs"]
mod indent;
// lumiStudio: 편집기 모양(오른쪽 안내선·현재 줄 강조·찾은 글 색) (새 파일)
#[path = "editor/lumi_editor_look.rs"]
mod lumi_editor_look;
// lumiStudio: 미니맵 (새 파일)
#[path = "editor/minimap.rs"]
mod minimap;
// lumiStudio: 편집기 화면 영역 판정 (새 파일)
#[path = "base/region_hit.rs"]
mod region_hit;
// lumiStudio: 고정 스크롤 (새 파일)
#[path = "editor/sticky_scroll.rs"]
mod sticky_scroll;
#[path = "base/inline_tokens.rs"]
mod inline_tokens;
mod input;
#[path = "base/token_presentation.rs"]
mod token_presentation;
pub use inline_tokens::{InlineToken, InlineTokenError, InlineTokenSpan, InputContent};
pub(crate) use token_presentation::InlineTokenPresentation;
pub use token_presentation::{
    InlineTokenClickEvent, InlineTokenClickListener, InlineTokenContext, InlineTokenHoverEvent,
    InlineTokenHoverListener, InlineTokenRenderer,
};
#[path = "base/kind.rs"]
mod kind;
#[path = "editor/language.rs"]
mod language;
#[path = "editor/language_config.rs"]
pub mod language_config;
#[path = "base/layout.rs"]
mod layout;
// lumiStudio: 줄 명령 (새 파일)
#[path = "base/line_ops.rs"]
mod line_ops;
#[path = "editor/lsp/mod.rs"]
mod lsp;
// lumiStudio: 같은 낱말 여러 캐럿·줄 끝 캐럿 (새 파일)
#[path = "base/multi_caret.rs"]
mod multi_caret;
// lumiStudio: 고른 글 위에서 여는 글자를 치면 감싸기 (새 파일)
#[path = "base/surround.rs"]
mod surround;
// lumiStudio: 연동 편집 (새 파일)
#[path = "base/linked_edit.rs"]
mod linked_edit;
// lumiStudio: 편집기 매크로 녹화·재생 고리 (새 파일)
#[path = "base/macro_hooks.rs"]
mod macro_hooks;
// lumiStudio: 보이는 줄 범위 알림 (새 파일)
#[path = "base/viewport_watch.rs"]
mod viewport_watch;
#[path = "base/mask_pattern.rs"]
mod mask_pattern;
// lumiStudio: 편집기 나누기 — 두 칸 미러링 (새 파일)
#[path = "base/mirror.rs"]
mod mirror;
#[path = "base/mode.rs"]
mod mode;
#[path = "base/movement.rs"]
mod movement;
#[path = "base/native.rs"]
mod native;
#[path = "base/rope_ext.rs"]
mod rope_ext;
#[path = "editor/search.rs"]
mod search;
// lumiStudio: 구문 색 읽기 (새 파일)
#[path = "base/syntax_styles.rs"]
mod syntax_styles;
#[path = "base/selection.rs"]
mod selection;
#[path = "base/state.rs"]
mod state;
mod textarea;
// lumiStudio: 표기 감추기(폭 0 표시 범위) (새 파일)
#[path = "editor/conceal.rs"]
pub(crate) mod conceal;
// lumiStudio: 감춘 표기 드러내기 그룹 (새 파일)
#[path = "editor/conceal_reveal.rs"]
pub(crate) mod conceal_reveal;
// lumiStudio: 누를 수 있는 줄 안 칸 (새 파일)
#[path = "editor/inline_box_click.rs"]
pub(crate) mod inline_box_click;
// lumiStudio: 이어지는 행 들여쓰기 글자·띠 (새 파일)
#[path = "editor/continuation_rows.rs"]
pub(crate) mod continuation_rows;
// lumiStudio: 글 영역 기하 읽기 (새 파일)
#[path = "base/text_geometry.rs"]
mod text_geometry;
#[path = "base/touch.rs"]
mod touch;
#[path = "base/undo_manager.rs"]
mod undo_manager;
// lumiStudio: 실행 취소·다시 실행 기록 유무(앱 메뉴 흐림) (새 파일)
#[path = "base/undo_state.rs"]
mod undo_state;

pub(crate) fn init(cx: &mut App) {
    state::init(cx);
}

pub use crate::number_input::{NumberInputEvent, NumberStep};
pub use base::{InputBase, InputContextMenuCapabilities, InputStyles};
pub use caret_status::{CELL_SCAN_LIMIT, CaretSummary};
// lumiStudio: 글 영역 기하(앱 눈금자)
pub use text_geometry::TextGeometry;
pub use cursor::Selection;
// lumiStudio: 연동 편집
pub use linked_edit::{LinkProvider, LinkedEdit};
// lumiStudio: 편집기 매크로
pub use macro_hooks::TextInputObserver;
pub use viewport_watch::VisibleRangeListener;
// lumiStudio: 미니맵
pub use minimap::{MinimapCloseHandler, MinimapCloseTooltip, MinimapStats};
// lumiStudio: 편집기 화면 영역 판정
pub use region_hit::{EditorRegion, GutterPart, ScrollJump, ScrollbarAxis as EditorScrollbarAxis};
// lumiStudio: 고정 스크롤
pub use sticky_scroll::{STICKY_MAX_LINES, StickyProvider, StickyRange, StickyStats};
// lumiStudio: 편집기 나누기
pub use mirror::{SplitPaneView, SplitRole};
// lumiStudio: 여러 캐럿 명령
pub use multi_caret::{AllOccurrences, NextOccurrence, SELECT_ALL_OCCURRENCES_LIMIT, is_word_char, word_range_at};
// lumiStudio: 열 블록 선택
pub use column_select::{
    ColumnSelectDown, ColumnSelectEnd, ColumnSelectHome, ColumnSelectLeft, ColumnSelectPageDown,
    ColumnSelectPageUp, ColumnSelectRight, ColumnSelectUp,
};
pub use decorations::{
    RangeDecoration, RangeDecorationCollection, RangeDecorationStyle, TextDecoration,
    TextDecorationCollection,
};
pub use diagnostics::{
    Diagnostic, DiagnosticEntry, DiagnosticRelatedInformation, DiagnosticSet, DiagnosticSeverity,
    DiagnosticSummary, DiagnosticTag, RelatedInformation,
};
pub use display_map::{BufferPoint, DisplayMap, DisplayPoint, FoldRange, WrappingIndent};
// lumiStudio: 편집기 이모지 표현 판정·글꼴(emoji_runs.rs — 앱 미리보기와 같은 규칙인지 앱이 확인)
pub use display_map::{EMOJI_FONT_FAMILY, needs_emoji_font};
// lumiStudio: 영역 지시어(`{$REGION}`) 접기
pub use display_map::{
    Region, RegionDirective, RegionMarkers, RegionPair, parse_comment_region,
    parse_region_directive, parse_region_line, region_pairs, scan_regions, scan_regions_with,
};
// lumiStudio: 진단 편집 따라가기
pub use diagnostic_marks::{adjust_diagnostics_for_edit, severity_rank};
// lumiStudio: 줄 북마크
pub use bookmarks::{BookmarkStyle, LineBookmark, adjust_bookmarks_for_edit, next_bookmark_line};
pub use bookmark_click::{BookmarkClickHandler, BookmarkGutterClick};
// lumiStudio: 들여쓰기 안내선 모양
pub use indent_guide_style::{IndentGuideStyle, indent_guide_style, set_indent_guide_style};
// lumiStudio: 코드 렌즈
pub use code_lens::{
    CODE_LENS_DEBOUNCE, CodeLens, CodeLensHandler, CodeLensItem, CodeLensProvider, CodeLensStyle, CodeLensTooltip,
    adjust_code_lenses_for_edit, normalize_code_lenses,
};
// lumiStudio: 편집기 블록·줄 끝 글
pub use blocks::{BlockContext, BlockRenderer, EditorBlock, adjust_blocks_for_edit, normalize_blocks};
pub use conceal::{InlineBox, InlineBoxRenderer};
pub use conceal_reveal::ConcealReveal;
pub use inline_box_click::{InlineBoxClick, InlineBoxClickHandler};
pub use line_end_text::LineEndText;
// lumiStudio: 거터 줄 단추
pub use gutter_actions::{GutterAction, GutterActionHandler, GutterActionTooltip, adjust_gutter_actions_for_edit};
pub use gutter_bars::{GUTTER_BAR_HIT_WIDTH, GUTTER_BAR_WIDTH, GutterBar, GutterBarShape, GutterBarStyle};
pub use editor::{Editor, EditorState};
pub use highlighting::{
    DiagnosticColors, FoldIconRenderer, HighlightStyleResolver, InputEditorStyle, InputHighlighter,
    InputHighlighterFactory, SharedHighlightStyleResolver, SyntaxContext, SyntaxContextProvider,
};
pub use indent::TabSize;
pub use input::{Input, InputState};
pub use kind::{
    EditorExtras, EditorMode, InputExtras, InputMode, InputModeKind, MultiLineMode, TextareaMode,
};
pub(crate) use language::EditorLanguage;
pub use language::{LanguageProvider, set_language_config, set_language_provider};
pub(crate) use language_config::LanguageConfig;
pub use language_config::{AutoClosingPair, BracketPair, IndentationRules};
pub use lsp::{
    CodeActionItem, CodeActionMenuState, CodeActionProvider, CompletionMenuOptions,
    CompletionMenuState, CompletionProvider, DefinitionProvider, DocumentColorProvider,
    DocumentRangeSemanticTokensProvider, HoverPopoverState, HoverProvider, InputOverlayKind, Lsp,
    ShowDocumentHandler,
};
// lumiStudio: 진단 카드 옵션
pub use lsp::{DiagnosticCardHandler, DiagnosticCardOptions, DiagnosticDescribe};
pub use lsp_types::Position;
pub use mask_pattern::MaskPattern;
#[cfg(target_os = "macos")]
#[doc(hidden)]
pub use native::set_text_content_type;
pub use native::{NativeMenu, NativeMenuItem};
pub use rope_ext::{InputEdit, Point, RopeExt, RopeLines};
pub use ropey::Rope;
pub use search::{SearchMatcher, SearchSession};
pub use state::*;
pub use textarea::{Textarea, TextareaState};
