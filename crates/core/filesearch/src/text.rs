//! 파일 글 해석(UTF-8·BOM UTF-8/16·CP949)과 미리 보기 줄 만들기.

use std::borrow::Cow;
use std::ops::Range;

use crate::{PREVIEW_CHARS, PREVIEW_LEAD};

/// 파일을 읽은 인코딩.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextEncoding {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    /// BOM 없는 UTF-8 이 아닌 글(한국어 Windows 기본 코드 페이지 949로 해석).
    Cp949,
}

impl TextEncoding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf8Bom => "UTF-8 BOM",
            Self::Utf16Le => "UTF-16LE",
            Self::Utf16Be => "UTF-16BE",
            Self::Cp949 => "CP949",
        }
    }
}

/// 이진 판단에 보는 머리 크기.
const SNIFF: usize = 8 * 1024;

/// 바이트를 글로. 이진(머리에 NUL)이면 `None`.
pub fn decode(bytes: &[u8]) -> Option<(Cow<'_, str>, TextEncoding)> {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return Some((String::from_utf8_lossy(rest), TextEncoding::Utf8Bom));
    }
    let utf16 = if bytes.starts_with(&[0xFF, 0xFE]) {
        Some((encoding_rs::UTF_16LE, TextEncoding::Utf16Le))
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        Some((encoding_rs::UTF_16BE, TextEncoding::Utf16Be))
    } else {
        None
    };
    if let Some((enc, label)) = utf16 {
        let (text, _) = enc.decode_without_bom_handling(&bytes[2..]);
        if text.chars().take(SNIFF).any(|c| c == '\0') {
            return None;
        }
        return Some((text, label));
    }
    if bytes[..bytes.len().min(SNIFF)].contains(&0) {
        return None;
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => Some((Cow::Borrowed(s), TextEncoding::Utf8)),
        Err(_) => {
            let (text, _) = encoding_rs::EUC_KR.decode_without_bom_handling(bytes);
            Some((text, TextEncoding::Cp949))
        }
    }
}

/// 미리 보기: 긴 줄은 첫 일치 앞 [`PREVIEW_LEAD`]자부터 [`PREVIEW_CHARS`]자. 줄 앞 공백은 지우고(자르지 않았을 때),
/// 탭·제어 문자는 공백으로 바꾼다(바이트 길이 그대로라 범위가 어긋나지 않는다). 돌려주는 범위는 미리 보기 기준.
pub fn preview(line: &str, ranges: &[Range<usize>]) -> (String, Vec<Range<usize>>, bool, bool) {
    let first = ranges.first().map_or(0, |r| r.start);
    let total = line.chars().count();
    let (mut start, end, cut_start, cut_end) = if total <= PREVIEW_CHARS {
        (0, line.len(), false, false)
    } else {
        let first_char = line[..first].chars().count();
        let from = first_char.saturating_sub(PREVIEW_LEAD).min(total - PREVIEW_CHARS);
        let start = line.char_indices().nth(from).map_or(line.len(), |(i, _)| i);
        let end = line.char_indices().nth(from + PREVIEW_CHARS).map_or(line.len(), |(i, _)| i);
        (start, end, from > 0, end < line.len())
    };
    if !cut_start {
        // 줄 앞 공백은 보이지 않게(첫 일치 앞까지만)
        let lead = line[..end].len() - line[..end].trim_start().len();
        start = lead.min(first);
    }
    let text: String = line[start..end].chars().map(|c| if c.is_ascii_control() { ' ' } else { c }).collect();
    let shifted = ranges
        .iter()
        .filter_map(|r| {
            let a = r.start.max(start);
            let b = r.end.min(end);
            (a < b).then(|| (a - start)..(b - start))
        })
        .collect();
    (text, shifted, cut_start, cut_end)
}

#[cfg(test)]
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;

    #[test]
    fn decodes_bom_and_cp949() {
        assert_eq!(decode(b"abc").unwrap(), (Cow::Borrowed("abc"), TextEncoding::Utf8));
        assert_eq!(decode(b"\xEF\xBB\xBFab").unwrap().1, TextEncoding::Utf8Bom);
        let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("한글".encode_utf16().flat_map(|u| u.to_le_bytes())).collect();
        assert_eq!(decode(&utf16).unwrap(), (Cow::Owned("한글".to_string()), TextEncoding::Utf16Le));
        let (cp, _, _) = encoding_rs::EUC_KR.encode("가나다");
        assert_eq!(decode(&cp).unwrap(), (Cow::Owned("가나다".to_string()), TextEncoding::Cp949));
        assert!(decode(b"ab\0cd").is_none(), "NUL = 이진");
    }

    #[test]
    fn preview_cuts_long_lines_around_the_match() {
        let (t, r, a, b) = preview("    select 1", &[11..12]);
        assert_eq!((t.as_str(), r, a, b), ("select 1", vec![7..8], false, false));
        let long = format!("{}needle{}", "가".repeat(300), "x".repeat(300));
        let at = "가".repeat(300).len();
        let (t, r, a, b) = preview(&long, &[at..at + 6]);
        assert!(a && b);
        assert_eq!(t.chars().count(), PREVIEW_CHARS);
        assert_eq!(&t[r[0].clone()], "needle");
        let (t, _, _, _) = preview("a\tb", &[0..1]);
        assert_eq!(t, "a b");
    }
}
