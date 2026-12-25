//! Windows 클립보드 「HTML Format」(CF_HTML) 글 짓기·읽기 — 원본 `LumiMD.ClipboardHtml`.
//!
//! - 머리말에 **바이트** 오프셋 넷(StartHTML·EndHTML·StartFragment·EndFragment)을 적는다. 숫자를 적으면 머리말
//!   길이가 변하므로 자리를 **고정 폭 10자리**로 먼저 잡는다(마이크로소프트 문서 방식).
//! - UTF-8 이다 — 오프셋은 글자가 아니라 바이트다. 한글이 섞이면 세 배 어긋난다(원본 함정).
//! - 읽을 때는 **바이트 배열에서 자른 뒤** UTF-8 로 푼다. 조각 표시가 없으면 StartHTML~EndHTML, 그것도 없으면 통째.

const HEADER_TEMPLATE: &str = "Version:0.9\r\nStartHTML:{SH}\r\nEndHTML:{EH}\r\nStartFragment:{SF}\r\nEndFragment:{EF}\r\n";
const START_MARK: &str = "<!--StartFragment-->";
const END_MARK: &str = "<!--EndFragment-->";

fn pad10(n: usize) -> String {
    format!("{n:010}")
}

/// 본문 조각 HTML → CF_HTML 바이트(UTF-8, 끝에 NUL 없음 — 넣는 쪽이 붙인다).
pub fn build(fragment: &str) -> Vec<u8> {
    let placeholder = HEADER_TEMPLATE.replace("{SH}", &pad10(0)).replace("{EH}", &pad10(0)).replace("{SF}", &pad10(0)).replace("{EF}", &pad10(0));
    let prefix = format!("<html>\r\n<head><meta charset=\"utf-8\"></head>\r\n<body>\r\n{START_MARK}");
    let suffix = format!("{END_MARK}\r\n</body>\r\n</html>");
    let start_html = placeholder.len();
    let start_fragment = start_html + prefix.len();
    let end_fragment = start_fragment + fragment.len();
    let end_html = end_fragment + suffix.len();
    let header = HEADER_TEMPLATE
        .replace("{SH}", &pad10(start_html))
        .replace("{EH}", &pad10(end_html))
        .replace("{SF}", &pad10(start_fragment))
        .replace("{EF}", &pad10(end_fragment));
    debug_assert_eq!(header.len(), start_html);
    let mut out = Vec::with_capacity(end_html);
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(prefix.as_bytes());
    out.extend_from_slice(fragment.as_bytes());
    out.extend_from_slice(suffix.as_bytes());
    out
}

fn header_value(head: &str, key: &str) -> Option<String> {
    head.lines().find_map(|l| l.strip_prefix(key).map(|v| v.trim().to_string()))
}

fn header_offset(head: &str, key: &str) -> Option<usize> {
    header_value(head, key)?.parse::<i64>().ok().filter(|v| *v >= 0).map(|v| v as usize)
}

/// 읽은 CF_HTML.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parsed {
    /// 조각 HTML.
    pub fragment: String,
    /// 머리말의 `SourceURL`(복사한 페이지 주소). 없으면 빈 글.
    pub source_url: String,
}

/// CF_HTML 바이트 → 조각과 원래 주소. 끝의 NUL 은 무시한다.
pub fn parse(bytes: &[u8]) -> Parsed {
    let bytes = match bytes.iter().position(|b| *b == 0) {
        Some(n) => &bytes[..n],
        None => bytes,
    };
    // 머리말은 첫 `<` 앞에서 끝난다 — 본문 속의 같은 글자는 보지 않는다
    let head_end = bytes.iter().position(|b| *b == b'<').unwrap_or(bytes.len());
    let head = String::from_utf8_lossy(&bytes[..head_end]).into_owned();
    let source_url = header_value(&head, "SourceURL:").unwrap_or_default();
    let slice = |a: Option<usize>, b: Option<usize>| match (a, b) {
        (Some(a), Some(b)) if a <= b && b <= bytes.len() => Some(&bytes[a..b]),
        _ => None,
    };
    let frag = slice(header_offset(&head, "StartFragment:"), header_offset(&head, "EndFragment:"))
        .or_else(|| slice(header_offset(&head, "StartHTML:"), header_offset(&head, "EndHTML:")))
        .unwrap_or(&bytes[head_end..]);
    let mut fragment = String::from_utf8_lossy(frag).into_owned();
    // 오프셋이 표시 밖을 가리키는 프로그램이 있다 — 표시가 남아 있으면 그 사이만
    if let (Some(a), Some(b)) = (fragment.find(START_MARK), fragment.find(END_MARK))
        && a < b
    {
        fragment = fragment[a + START_MARK.len()..b].to_string();
    }
    Parsed { fragment, source_url }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_are_bytes_and_round_trip() {
        let frag = "<p>한글 <b>굵게</b></p>";
        let bytes = build(frag);
        let text = String::from_utf8(bytes.clone()).unwrap();
        let off = |k: &str| header_offset(&text, k).unwrap();
        assert_eq!(&bytes[off("StartFragment:")..off("EndFragment:")], frag.as_bytes());
        assert_eq!(off("EndHTML:"), bytes.len());
        assert!(text[off("StartHTML:")..].starts_with("<html>"));
        assert_eq!(parse(&bytes).fragment, frag);
    }

    #[test]
    fn reads_source_url_and_falls_back_without_fragment_marks() {
        let raw = b"Version:0.9\r\nSourceURL:https://ex.com/a\r\n<html><body><i>x</i></body></html>\0junk";
        let p = parse(raw);
        assert_eq!(p.source_url, "https://ex.com/a");
        assert_eq!(p.fragment, "<html><body><i>x</i></body></html>");
    }
}
