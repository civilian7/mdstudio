//! 문장 속 `$…$` 이 수식인가.
//!
//! markdown-rs 의 `math_text` 는 `$5 그리고 $10` 의 `$5 그리고 $` 도 수식으로 낸다. 원본 미리보기
//! (markdown-it 수식 규칙)와 Pandoc `tex_math_dollars` 는 다음일 때만 수식으로 본다:
//! 여는 `$` 바로 뒤가 빈칸이 아니고, 닫는 `$` 바로 앞이 빈칸이 아니며, 닫는 `$` 바로 뒤가 숫자가 아니다.
//! `$$…$$`(문장 속 블록 꼴)은 늘 수식이다.

/// `source` = 구분자까지 든 원문(`$x^2$`), `after` = 닫는 구분자 바로 뒤 글자.
/// 수식이면 알맹이를 돌려준다.
pub fn math_body(source: &str, after: Option<char>) -> Option<&str> {
    if let Some(inner) = source.strip_prefix("$$").and_then(|s| s.strip_suffix("$$")) {
        return (!inner.trim().is_empty()).then_some(inner.trim());
    }
    let inner = source.strip_prefix('$')?.strip_suffix('$')?;
    let first = inner.chars().next()?;
    let last = inner.chars().last()?;
    if first.is_whitespace() || last.is_whitespace() {
        return None;
    }
    if after.is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pandoc_dollar_rules() {
        assert_eq!(math_body("$x^2$", None), Some("x^2"));
        assert_eq!(math_body("$x$", Some('.')), Some("x"));
        assert_eq!(math_body("$5 그리고 $", Some('1')), None, "닫는 $ 앞이 빈칸");
        assert_eq!(math_body("$ a$", None), None);
        assert_eq!(math_body("$a$", Some('3')), None, "닫는 $ 뒤가 숫자");
        assert_eq!(math_body("$$ \\sum x $$", None), Some("\\sum x"));
        assert_eq!(math_body("$$", None), None);
        assert_eq!(math_body("x", None), None);
    }
}
