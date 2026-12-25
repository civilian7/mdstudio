// lumiStudio: 수정함 (2026-11-19) — 미리보기 탭 위치 시험 모듈(lumi_tab_stops_tests.rs)
// lumiStudio: 수정함 (2026-11-03) — 할 일 상자 누르기 모듈(lumi_task_toggle.rs)
// lumiStudio: 수정함 (2026-11-03) — 위키링크 표시 모듈(lumi_wiki_links.rs)
// lumiStudio: 수정함 (2026-11-05) — markdown panic 가두기 모듈(lumi_safe_parse.rs)
// lumiStudio: 수정함 (2026-11-15) — 파싱 전 깊이 검사 내보내기(markdown_too_deep, docs/93 M1)
// lumiStudio: 수정함 (2026-11-06) — 블록 「모두 재기」 시간 예산 모듈(lumi_measure_budget.rs)
// lumiStudio: 수정함 (2026-11-08) — mdast 다시 쓰기·형광펜 글자색 모듈(lumi_mdast_transform.rs·lumi_mark_contrast.rs)
// lumiStudio: 수정함 (2026-11-08) — 괘선 표 코드 블록 줄 높이 모듈(lumi_box_text.rs)
// lumiStudio: 수정함 (2026-11-08) — 원본 미리보기 표 규칙 `TableLook` 내보내기(node.rs 자식 lumi_table_look.rs)
mod document;
mod format;
mod inline;
mod inline_element;
mod inline_flow;
mod inline_object;
#[cfg(test)]
mod inline_virtual_tests;
// lumiStudio (2026-11-19): 미리보기 탭 위치 시험
#[cfg(test)]
mod lumi_tab_stops_tests;
#[cfg(test)]
mod lumi_kinsoku_tests;
mod markdown_ext;
mod lumi_task_toggle;
pub use lumi_task_toggle::TaskToggleFn;
mod lumi_wiki_links;
mod lumi_link_hover;
pub use lumi_link_hover::{HoveredLink, hovered_link};
mod lumi_measure_budget;
mod lumi_mdast_transform;
pub use lumi_mdast_transform::MdastTransformFn;
mod lumi_mark_contrast;
mod lumi_box_text;
pub(crate) mod lumi_safe_parse;
pub use lumi_safe_parse::{markdown_parse_contained, markdown_too_deep};
pub use lumi_wiki_links::{WIKI_SCHEME, wiki_spans};
mod node;
mod range_highlight;
pub(crate) mod selection;
mod selection_adapter;
mod state;
mod stream_fade;
mod style;
mod text_view;
mod utils;

use gpui::{App, ElementId, IntoElement, RenderOnce, SharedString, Window};
pub use inline_element::*;
pub use markdown_ext::*;
pub use node::{ActionsOnHover, CodeBlock, TableData, TableLook};
pub use range_highlight::{RangeHighlight, RangeHighlightError, RenderedText};
pub use state::*;
pub use stream_fade::TextViewMotion;
pub use style::*;
pub use text_view::*;

pub(crate) fn init(cx: &mut App) {
    state::init(cx);
}

/// Create a new markdown text view with code location as id.
#[track_caller]
pub fn markdown(source: impl Into<SharedString>) -> TextView {
    let id: ElementId = ElementId::CodeLocation(*std::panic::Location::caller());
    TextView::markdown(id, source)
}

/// Create a new html text view with code location as id.
#[track_caller]
pub fn html(source: impl Into<SharedString>) -> TextView {
    let id: ElementId = ElementId::CodeLocation(*std::panic::Location::caller());
    TextView::html(id, source)
}

#[derive(IntoElement, Clone)]
pub enum Text {
    String(SharedString),
    TextView(Box<TextView>),
}

impl From<SharedString> for Text {
    fn from(s: SharedString) -> Self {
        Self::String(s)
    }
}

impl From<&str> for Text {
    fn from(s: &str) -> Self {
        Self::String(SharedString::from(s.to_string()))
    }
}

impl From<String> for Text {
    fn from(s: String) -> Self {
        Self::String(s.into())
    }
}

impl From<TextView> for Text {
    fn from(e: TextView) -> Self {
        Self::TextView(Box::new(e))
    }
}

impl Text {
    /// Set the style for [`TextView`].
    ///
    /// Do nothing if this is `String`.
    pub fn style(self, style: TextViewStyle) -> Self {
        match self {
            Self::String(s) => Self::String(s),
            Self::TextView(e) => Self::TextView(Box::new(e.style(style))),
        }
    }

    /// Get the text content.
    #[doc(hidden)]
    pub fn get_text(&self, cx: &App) -> SharedString {
        match self {
            Self::String(s) => s.clone(),
            Self::TextView(view) => {
                if let Some(state) = &view.state {
                    state.read(cx).source()
                } else {
                    SharedString::default()
                }
            }
        }
    }
}

impl RenderOnce for Text {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        match self {
            Self::String(s) => s.into_any_element(),
            Self::TextView(e) => e.into_any_element(),
        }
    }
}
