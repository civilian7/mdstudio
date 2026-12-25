// lumiStudio: 수정함 (2026-11-19) — 편집기 이모지 표현 판정·글꼴 공개(`needs_emoji_font`·`EMOJI_FONT_FAMILY`)
// lumiStudio: 수정함 (2026-11-04) — 글 영역 기하 공개(`TextGeometry`)
// lumiStudio: 수정함 (2026-10-26) — 구역 지시어 꼴·짝 공개(`RegionMarkers`, `region_pairs`)
// lumiStudio: 수정함 (2026-11-03) — 고정 스크롤 공개(`StickyRange`·`StickyProvider`·`StickyStats`)
// lumiStudio: 수정함 (2026-11-03) — 편집기 매크로 입력 글 관찰 공개(`TextInputObserver`)
// lumiStudio: 수정함 (2026-10-22) — 진단 카드 옵션·편집 따라가기 공개
mod clear_button;
mod content_type;
mod input;
mod token;
pub use gpui_base::input::{
    ActivateToken, InlineToken, InlineTokenClickEvent, InlineTokenContext, InlineTokenError,
    InlineTokenHoverEvent, InlineTokenSpan, InputContent,
};
pub use token::InputToken;
pub mod language_config;
mod number_input;
mod otp_input;
mod overlay;
pub(crate) mod popovers;
mod search;
mod syntax_context;

pub(crate) use clear_button::*;
pub use content_type::*;
#[cfg(not(feature = "tree-sitter"))]
pub struct Tree;
/// The shared editing engine. Internal to the framework: components reach it
/// through the concrete state of their control, never across the public API.
pub(crate) use gpui_base::input::InputBaseState;
pub use gpui_base::input::{
    Backspace, BufferPoint, CodeActionItem, CodeActionProvider, CompletionMenuOptions,
    CompletionProvider, Copy, Cut, DefinitionProvider, Delete, DeleteToBeginningOfLine,
    DeleteToEndOfLine, DeleteToNextWordEnd, DeleteToPreviousWordStart, DisplayMap, DisplayPoint,
    DocumentColorProvider, DocumentRangeSemanticTokensProvider, EditorState, Enter, Escape,
    FoldRange, GoToDefinition, HighlightStyleResolver, HoverPopoverState, HoverProvider, Indent,
    IndentInline, InputEdit, InputEvent, InputHighlighter, InputHighlighterFactory, InputState,
    Lsp, MaskPattern, MoveDown, MoveEnd, MoveHome, MoveLeft, MovePageDown, MovePageUp, MoveRight,
    MoveToEnd, MoveToEndOfLine, MoveToNextWord, MoveToPreviousWord, MoveToStart, MoveToStartOfLine,
    MoveUp, Outdent, OutdentInline, Paste, Point, PrepaintCaretGeometry, RangeDecoration,
    RangeDecorationCollection, RangeDecorationStyle, Redo, Replace, Rope, RopeExt, RopeLines,
    Search, SelectAll, SelectToEnd, SelectToEndOfLine, SelectToNextWordEnd,
    SelectToPreviousWordStart, SelectToStart, SelectToStartOfLine, Selection, ShowCharacterPalette,
    ShowCompletions, ShowDocumentHandler, TabSize, TextDecoration, TextDecorationCollection,
    TextareaState, ToggleCodeActions, Undo, WrappingIndent,
};
pub use gpui_base::input::{EditorMode, InputMode, InputModeKind, TextareaMode};
// lumiStudio: 구역(영역) 지시어 꼴·짝(SQL `-- region`·JS `// #region`·Delphi `{$REGION}`)
pub use gpui_base::input::{RegionMarkers, RegionPair, region_pairs};
// lumiStudio: 들여쓰기 안내선 모양(실선·점선 …, 앱 전체)
pub use gpui_base::input::{IndentGuideStyle, indent_guide_style, set_indent_guide_style};
// lumiStudio: 수정함 (2026-10-27) — 연동 편집(`LinkedEdit`, `LinkProvider`) 공개
pub use gpui_base::input::{LinkProvider, LinkedEdit};
// lumiStudio: 수정함 (2026-11-03) — 편집기 매크로 입력 글 관찰(`TextInputObserver`) 공개
pub use gpui_base::input::TextInputObserver;
// lumiStudio: 수정함 (2026-11-03) — 고정 스크롤(`StickyRange`, `StickyProvider`, `StickyStats`) 공개
pub use gpui_base::input::{STICKY_MAX_LINES, StickyProvider, StickyRange, StickyStats};
// lumiStudio: 수정함 (2026-11-04) — 글 영역 기하(`TextGeometry`, 앱 눈금자) 공개
pub use gpui_base::input::TextGeometry;
// lumiStudio: 수정함 (2026-11-19) — 편집기 이모지 표현 판정·글꼴(`needs_emoji_font`·`EMOJI_FONT_FAMILY`) 공개
pub use gpui_base::input::{EMOJI_FONT_FAMILY, needs_emoji_font};
// lumiStudio: 진단 카드 옵션·편집 따라가기
pub use gpui_base::input::{
    DiagnosticCardHandler, DiagnosticCardOptions, DiagnosticDescribe, adjust_diagnostics_for_edit, severity_rank,
};
#[doc(hidden)]
mod editor;
mod group;
mod state;
mod textarea;
pub use editor::Editor;
pub use gpui_base::input::{
    AutoClosingPair, BracketPair, IndentationRules, LanguageProvider, SyntaxContext,
    SyntaxContextProvider, set_language_config, set_language_provider,
};
pub use group::*;
pub use input::*;
pub use lsp_types::Position;
pub use number_input::{NumberInput, NumberInputEvent, NumberStep, StepAction};
pub use otp_input::*;
pub use state::AnyInputState;
pub use textarea::Textarea;

pub(crate) fn init(cx: &mut gpui::App) {
    language_config::init(cx);
}
