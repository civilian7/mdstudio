//! HTML 표 찾기·못 연 까닭(원본 `EditActions` HTML 표 열기). 편집 창은 파이프 표와 같은 그리드 창(`table_grid`).
//!
//! - 캐럿이 `<table>` … `</table>` 안이면 표 편집이 HTML 표 창으로 연다.
//! - 못 읽는 표(중첩·caption·tfoot·여러 tbody …)는 **까닭을 말하고 문서를 건드리지 않는다**.

use gpui_kit::*;
use lumi_i18n::t;
use md_studio_insert::lines::LineIndex;
use md_studio_insert::table_html::{self, ParseError};

pub(super) fn reason(e: &ParseError) -> String {
    match e {
        ParseError::Nested => t!("mdmedia.thtml.nested"),
        ParseError::Caption => t!("mdmedia.thtml.caption"),
        ParseError::Tfoot => t!("mdmedia.thtml.tfoot"),
        ParseError::MultipleTbody => t!("mdmedia.thtml.multi_tbody"),
        ParseError::CellOutsideRow => t!("mdmedia.thtml.outside_row"),
        ParseError::Unclosed(tag) => t!("mdmedia.thtml.unclosed", tag = tag.clone()),
        ParseError::SpanTooLarge(n) => t!("mdmedia.thtml.span_large", max = *n as i64),
        ParseError::GridTooLarge(n) => t!("mdmedia.thtml.grid_large", max = *n as i64),
        ParseError::NoRows => t!("mdmedia.thtml.no_rows"),
    }
}

/// 캐럿이 HTML 표 안이면 그 (범위, 원문).
pub(super) fn html_table_at_caret(cx: &App) -> Option<(std::ops::Range<usize>, String)> {
    let (text, sel) = super::text_and_sel(cx)?;
    let idx = LineIndex::new(&text);
    let lines = idx.lines(&text);
    let (first, last) = table_html::find_at(&lines, idx.line_of(sel.start))?;
    let range = idx.line_start(first)..idx.line_end(&text, last);
    Some((range.clone(), text[range].to_string()))
}
