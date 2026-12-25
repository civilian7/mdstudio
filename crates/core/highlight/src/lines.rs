//! 줄 강조(`HighlightLine`): 정규식에 걸린 줄 전체를 한 색으로 — 델파이 `TTextEditorHighlightLine`.
//!
//! 쓰는 정의: `Makefile`(대상 줄 `^\w\S*:` → MethodName, `^\.\w\S*:` → Method),
//! `Log file`(`error` 줄 = 빨강 바탕·흰 글, `warning` 줄 = 노랑 바탕·검정 글).
//! 규칙(`TextEditor.HighlightLine.pas`·`TextEditor.pas` 그리기): 차례대로 처음 걸린 항목 하나,
//! 대소문자는 늘 무시(기본 옵션), 200자 넘는 줄은 보지 않는다, 걸린 줄은 토큰 색을 버리고
//! 그 색 하나(요소 항목은 그 요소의 색).

use crate::json::Json;
use crate::kind::TokenKind;

/// `TTextEditorHighlightLine.MaxLineLength` 기본값.
pub(crate) const MAX_LINE_CHARS: usize = 200;

/// 줄 강조 항목 하나.
#[derive(Clone)]
pub(crate) struct LineItem {
    pub(crate) re: regex::Regex,
    /// `Element` 가 있으면 그 요소(델파이는 Method·MethodName 만 읽는다 — 여기서는 아는 요소 모두).
    pub(crate) kind: Option<TokenKind>,
    pub(crate) foreground: Option<[u8; 3]>,
    pub(crate) background: Option<[u8; 3]>,
}

/// `HighlightLine.Items` 를 읽는다. 못 알아듣는 패턴은 버린다(델파이도 그 항목을 꺼 둔다).
pub(crate) fn read(doc: &Json) -> Vec<LineItem> {
    doc.at("HighlightLine")
        .at("Items")
        .items()
        .iter()
        .filter_map(|item| {
            let pattern = item.at("Pattern").text();
            if pattern.is_empty() {
                return None;
            }
            let re = regex::RegexBuilder::new(&pattern)
                .case_insensitive(true)
                .multi_line(item.at("Multiline").truthy())
                .build()
                .ok()?;
            let element = item.at("Element").text();
            let kind = (!element.is_empty()).then(|| TokenKind::from_element(&element)).filter(|k| *k != TokenKind::Plain);
            Some(LineItem {
                re,
                kind,
                foreground: color(&item.at("ForegroundColor").text()),
                background: color(&item.at("BackgroundColor").text()),
            })
        })
        .collect()
}

/// 이 줄에 걸린 첫 항목.
pub(crate) fn find<'a>(items: &'a [LineItem], line: &str) -> Option<&'a LineItem> {
    if items.is_empty() || line.chars().count() > MAX_LINE_CHARS {
        return None;
    }
    items.iter().find(|i| i.re.is_match(line))
}

/// 델파이 색 글(`clRed`, `$00BBGGRR`, `#RRGGBB`) → RGB. 모르면(`clNone` 포함) `None`.
fn color(text: &str) -> Option<[u8; 3]> {
    const VCL: &[(&str, [u8; 3])] = &[
        ("clblack", [0, 0, 0]),
        ("clmaroon", [128, 0, 0]),
        ("clgreen", [0, 128, 0]),
        ("clolive", [128, 128, 0]),
        ("clnavy", [0, 0, 128]),
        ("clpurple", [128, 0, 128]),
        ("clteal", [0, 128, 128]),
        ("clgray", [128, 128, 128]),
        ("clsilver", [192, 192, 192]),
        ("clred", [255, 0, 0]),
        ("cllime", [0, 255, 0]),
        ("clyellow", [255, 255, 0]),
        ("clblue", [0, 0, 255]),
        ("clfuchsia", [255, 0, 255]),
        ("claqua", [0, 255, 255]),
        ("clwhite", [255, 255, 255]),
    ];
    let t = text.trim();
    if let Some((_, rgb)) = VCL.iter().find(|(n, _)| t.eq_ignore_ascii_case(n)) {
        return Some(*rgb);
    }
    if let Some(hex) = t.strip_prefix('#').filter(|h| h.len() == 6) {
        let v = u32::from_str_radix(hex, 16).ok()?;
        return Some([(v >> 16) as u8, (v >> 8) as u8, v as u8]);
    }
    if let Some(hex) = t.strip_prefix('$') {
        // TColor: $00BBGGRR
        let v = u32::from_str_radix(hex, 16).ok()?;
        return Some([v as u8, (v >> 8) as u8, (v >> 16) as u8]);
    }
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn colors() {
        assert_eq!(super::color("clRed"), Some([255, 0, 0]));
        assert_eq!(super::color("#102030"), Some([16, 32, 48]));
        assert_eq!(super::color("$00302010"), Some([16, 32, 48]));
        assert_eq!(super::color("clNone"), None);
    }
}
