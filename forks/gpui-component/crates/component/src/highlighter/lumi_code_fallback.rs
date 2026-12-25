// lumiStudio: 새 파일 (2026-11-07) — 코드 블록 대체 강조기(tree-sitter 문법이 없는 언어를 앱이 칠한다), 편집기 펜스 문법 유무 `fence_has_grammar`
// lumiStudio: 수정함 (2026-11-28) — 비교 보기 조각용 `code_fallback_names`(문법이 없는 언어만, 이름 그대로)
//! lumiStudio: a process-wide fallback for fenced code blocks whose language
//! has no tree-sitter grammar compiled in.
//!
//! The app installs a function that returns `(byte range, highlight name)`
//! pairs for a block (`lumi-highlight`, the Delphi TextEditor rule engine, in
//! MDStudio). The names are the same ones tree-sitter captures use
//! (`keyword`, `string`, `comment` …), so the fallback paints with the very
//! [`HighlightTheme`] colors a tree-sitter block of the same theme would.
//!
//! The component code-block highlighter asks this only when the
//! [`LanguageRegistry`](super::LanguageRegistry) has no grammar for the
//! block's language, so compiled-in grammars keep priority. Install it before
//! the first window draws: code blocks cache their highlights per highlighter
//! and are not repainted when a fallback appears later.

use std::ops::Range;
use std::sync::{Arc, RwLock};

use gpui::HighlightStyle;

use super::HighlightTheme;

/// `(language, code) -> spans`: byte ranges into `code` with a highlight name.
/// `None` means "language unknown" (the block stays plain).
pub type CodeBlockFallbackFn =
    dyn Fn(&str, &str) -> Option<Vec<(Range<usize>, &'static str)>> + Send + Sync;

static FALLBACK: RwLock<Option<Arc<CodeBlockFallbackFn>>> = RwLock::new(None);

/// Installs (or with `None` removes) the code block fallback for the process.
pub fn set_code_block_fallback(fallback: Option<Arc<CodeBlockFallbackFn>>) {
    if let Ok(mut slot) = FALLBACK.write() {
        *slot = fallback;
    }
}

/// Whether a fallback is installed.
pub fn has_code_block_fallback() -> bool {
    FALLBACK.read().is_ok_and(|slot| slot.is_some())
}

/// lumiStudio (2026-11-07): whether a Markdown fence with this info string
/// gets a tree-sitter injection layer in the editor — the same alias table
/// (`lumi_fence_lang`) and [`LanguageRegistry`](super::LanguageRegistry)
/// lookup the markdown injection uses. The app paints only fences for which
/// this is `false`, so a block is never colored twice.
pub fn fence_has_grammar(info: &str) -> bool {
    #[cfg(feature = "tree-sitter")]
    {
        super::lumi_fence_lang::fence_language(info)
            .is_some_and(|name| super::LanguageRegistry::singleton().language(&name).is_some())
    }
    #[cfg(not(feature = "tree-sitter"))]
    {
        let _ = info;
        false
    }
}

/// lumiStudio (2026-11-28): the fallback's raw `(range, highlight name)`
/// spans for `lang`/`code`, for a language that has no tree-sitter grammar
/// compiled in — the diff view's syntax pass asks this per hunk so a Pascal or
/// `.dfm` hunk is colored like a code block of that language. `None` when the
/// language has a grammar, no fallback is installed, or it does not know it.
pub fn code_fallback_names(lang: &str, code: &str) -> Option<Vec<(Range<usize>, &'static str)>> {
    #[cfg(feature = "tree-sitter")]
    if super::LanguageRegistry::singleton().language(lang).is_some() {
        return None;
    }
    let fallback = FALLBACK.read().ok()?.clone()?;
    Some(
        fallback(lang, code)?
            .into_iter()
            .filter(|(range, _)| range.start < range.end && range.end <= code.len())
            .collect(),
    )
}

/// The fallback's spans for `lang`/`code`, styled with `theme`. Names the
/// theme has no style for are dropped. `None` when no fallback is installed
/// or it does not know the language.
pub fn code_block_fallback_styles(
    lang: &str,
    code: &str,
    theme: &HighlightTheme,
) -> Option<Vec<(Range<usize>, HighlightStyle)>> {
    let fallback = FALLBACK.read().ok()?.clone()?;
    let spans = fallback(lang, code)?;
    Some(
        spans
            .into_iter()
            .filter(|(range, _)| range.start < range.end && range.end <= code.len())
            .filter_map(|(range, name)| theme.style(name).map(|style| (range, style)))
            .collect(),
    )
}
