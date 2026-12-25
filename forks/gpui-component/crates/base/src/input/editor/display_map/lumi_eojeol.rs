//! lumiStudio: 새 파일 (2026-12-09) — 편집기 소프트 줄바꿈의 한글 어절 단위(한글 워드프로세서 「한글 단위: 어절」, CSS `word-break: keep-all`).
//!
//! 편집기는 Unicode 줄바꿈 기회(UAX #14, `unicode_linebreak`)로 끊는데, UAX #14 는 한글 음절 사이를 모두 기회로 본다. 띄어쓰기가 아닌
//! 앞 글자와 한글이 맞닿은 자리(어절 안)는 기회에서 뺀다 — 한 어절이 줄보다 길면 부르는 쪽이 원래처럼 글자 단위로 자른다.
//! GPUI 쪽 같은 규칙은 gpui `text_system/lumi_kinsoku.rs`(미리보기·표).

/// 한글(완성형 음절·자모·호환 자모·반각 자모).
fn is_hangul(c: char) -> bool {
    matches!(
        c,
        '\u{1100}'..='\u{11FF}'
            | '\u{3130}'..='\u{318F}'
            | '\u{A960}'..='\u{A97F}'
            | '\u{AC00}'..='\u{D7AF}'
            | '\u{D7B0}'..='\u{D7FF}'
            | '\u{FFA0}'..='\u{FFDC}'
    )
}

/// 바이트 자리 `ix` 의 줄바꿈 기회가 한글 어절 안이 아닌가.
pub(super) fn keeps_eojeol(text: &str, ix: usize) -> bool {
    let (Some(prev), Some(next)) = (text[..ix].chars().next_back(), text[ix..].chars().next()) else {
        return true;
    };
    prev.is_whitespace() || !(is_hangul(prev) || is_hangul(next))
}

#[cfg(test)]
mod tests {
    use super::keeps_eojeol;

    fn opportunities(text: &str) -> Vec<&str> {
        unicode_linebreak::linebreaks(text)
            .map(|(ix, _)| ix)
            .filter(|&ix| ix < text.len() && keeps_eojeol(text, ix))
            .map(|ix| &text[ix..])
            .collect()
    }

    #[test]
    fn hangul_breaks_only_after_spaces() {
        let text = "씀 (RFID.exe, 독립 실행 파일) dproj가 이미 Win32 기준";
        for rest in opportunities(text) {
            let before = &text[..text.len() - rest.len()];
            assert!(before.ends_with(' '), "어절 안에서 끊김: {before:?} | {rest:?}");
        }
    }

    #[test]
    fn non_hangul_opportunities_stay() {
        // 한자·가나는 글자 사이, 영문은 띄어쓰기·하이픈 뒤 — 그대로다
        assert!(opportunities("漢字漢字").len() >= 3);
        assert!(opportunities("a-b c").len() >= 2);
    }
}
