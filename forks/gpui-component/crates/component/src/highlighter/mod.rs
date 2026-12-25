// lumiStudio: 수정함 (2026-11-02) — Pro*C `EXEC SQL` 구간 모듈(lumi_exec_sql) 등록
// lumiStudio: 수정함 (2026-11-03) — Markdown 코드 블록 언어 별칭 모듈(lumi_fence_lang) 등록(2026-11-24 pub(crate) — 미리 보기 TextView 도 씀)
// lumiStudio: 수정함 (2026-11-07) — 코드 블록 대체 강조기 모듈(lumi_code_fallback) 등록
// lumiStudio: 수정함 (2026-11-12) — 언어별 쿼리 앞 규칙 모듈(lumi_highlight_extra) 등록
// lumiStudio: 수정함 (2026-11-12) — 큰 문서의 창 방식 해석 모듈(lumi_big_doc) 등록
mod language_name;
// lumiStudio: tree-sitter 문법이 없는 코드 블록 언어를 앱이 칠한다(`set_code_block_fallback`)
mod lumi_code_fallback;
pub use lumi_code_fallback::*;
pub use gpui_base::input::{
    Diagnostic, DiagnosticEntry, DiagnosticRelatedInformation, DiagnosticSet, DiagnosticSeverity,
    DiagnosticSummary, DiagnosticTag, RelatedInformation,
};
pub(crate) use language_name::language_name;

mod diagnostic_styles;
pub(crate) use diagnostic_styles::*;

#[cfg(feature = "tree-sitter")]
mod input_adapter;
#[cfg(feature = "tree-sitter")]
pub(crate) use input_adapter::input_highlighter_factory;

#[cfg(not(feature = "tree-sitter"))]
pub(crate) fn input_highlighter_factory() -> gpui_base::input::InputHighlighterFactory {
    std::rc::Rc::new(|_| None)
}

// Native implementation with full tree-sitter support
#[cfg(feature = "tree-sitter")]
mod highlighter;
#[cfg(feature = "tree-sitter")]
mod languages;
// lumiStudio: Pro*C `EXEC SQL … ;` 구간(`injection.exec-sql`)
#[cfg(feature = "tree-sitter")]
mod lumi_exec_sql;
// lumiStudio: Markdown 코드 블록 info string 별칭(`injection.language` 캡처)
#[cfg(feature = "tree-sitter")]
pub(crate) mod lumi_fence_lang;
// lumiStudio: 같은 뜻의 토큰을 언어마다 같은 캡처 이름으로(문서 주석·독스트링·TOML 키·Java 기본형)
#[cfg(feature = "tree-sitter")]
mod lumi_highlight_extra;
#[cfg(feature = "tree-sitter")]
mod registry;
// lumiStudio: 큰 문서는 화면 둘레 구간만 해석한다(앱이 경계·접기 범위를 준다, `set_big_doc_support`)
#[cfg(feature = "tree-sitter")]
mod lumi_big_doc;
#[cfg(feature = "tree-sitter")]
pub use lumi_big_doc::{BIG_DOC_MIN_BYTES, BigDocFoldsFn, BigDocSupport, BigDocWindowFn, set_big_doc_support};

#[cfg(feature = "tree-sitter")]
pub(crate) use highlighter::parse_input_bytes;
#[cfg(feature = "tree-sitter")]
pub use highlighter::*;
#[cfg(feature = "tree-sitter")]
pub use languages::*;
#[cfg(feature = "tree-sitter")]
pub use registry::*;

// WASM stub implementation (no tree-sitter support or disabled)
#[cfg(not(feature = "tree-sitter"))]
mod wasm_stub;
#[cfg(not(feature = "tree-sitter"))]
pub use wasm_stub::*;
