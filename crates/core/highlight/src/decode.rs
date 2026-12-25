//! 정의 파일 바이트 → 글. UTF-8 BOM → UTF-8 → CP949(오류 없을 때만) → windows-1252.
//!
//! 델파이 로더는 BOM 없는 파일을 시스템 ANSI 코드 페이지(한국어 Windows 는 CP949)로 읽는다.
//! `Command File.json` 은 Latin-1 바이트(`filecloseäll`)라 CP949 로 읽으면 깨진 글이 되므로,
//! CP949 에 오류가 있으면 windows-1252 로 읽는다(늘 성공).

/// 바이트를 글로.
pub fn decode(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        return String::from_utf8_lossy(rest).into_owned();
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_owned();
    }
    let (text, _, had_errors) = encoding_rs::EUC_KR.decode(bytes);
    if !had_errors {
        return text.into_owned();
    }
    encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn order() {
        assert_eq!(super::decode(b"\xEF\xBB\xBFab"), "ab");
        assert_eq!(super::decode("가".as_bytes()), "가");
        assert_eq!(super::decode(b"\xB0\xA1"), "가");
        assert_eq!(super::decode(b"close\xE4ll"), "closeäll");
    }
}
