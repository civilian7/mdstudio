// lumiStudio: 수정함 (2026-10-22) — 진단 카드가 바탕·테두리 색을 안 써서 dead_code 허용
use gpui::{App, Hsla};
use gpui_base::input::DiagnosticSeverity;

use crate::ActiveTheme as _;

#[allow(dead_code)] // lumiStudio: 진단 카드는 중립 색을 쓴다
pub(crate) fn diagnostic_background(severity: DiagnosticSeverity, cx: &App) -> Hsla {
    let status = &cx.theme().highlight_theme.style.status;
    match severity {
        DiagnosticSeverity::Error => status.error_background(cx),
        DiagnosticSeverity::Warning => status.warning_background(cx),
        DiagnosticSeverity::Info => status.info_background(cx),
        DiagnosticSeverity::Hint => status.hint_background(cx),
    }
}

pub(crate) fn diagnostic_foreground(severity: DiagnosticSeverity, cx: &App) -> Hsla {
    let status = &cx.theme().highlight_theme.style.status;
    match severity {
        DiagnosticSeverity::Error => status.error(cx),
        DiagnosticSeverity::Warning => status.warning(cx),
        DiagnosticSeverity::Info => status.info(cx),
        DiagnosticSeverity::Hint => status.hint(cx),
    }
}

#[allow(dead_code)] // lumiStudio: 진단 카드는 중립 색을 쓴다
pub(crate) fn diagnostic_border(severity: DiagnosticSeverity, cx: &App) -> Hsla {
    let status = &cx.theme().highlight_theme.style.status;
    match severity {
        DiagnosticSeverity::Error => status.error_border(cx),
        DiagnosticSeverity::Warning => status.warning_border(cx),
        DiagnosticSeverity::Info => status.info_border(cx),
        DiagnosticSeverity::Hint => status.hint_border(cx),
    }
}
