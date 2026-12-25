//! 토큰 근사. 정확한 값은 응답의 `usage`로만 안다(제공자마다 토크나이저가 다르다).
//! 미리 보기·예산 자르기에만 쓰는 어림셈이다: ASCII 는 약 4글자에 1토큰, 한글·한자 등은 글자마다 약 1토큰.

/// `text`의 토큰 수 어림.
pub fn estimate_tokens(text: &str) -> usize {
    let mut ascii = 0usize;
    let mut other = 0usize;
    for c in text.chars() {
        if c.is_ascii() {
            ascii += 1;
        } else {
            other += 1;
        }
    }
    ascii.div_ceil(4) + other
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimates_are_monotonic_and_count_hangul() {
        assert_eq!(estimate_tokens(""), 0);
        assert_eq!(estimate_tokens("abcd"), 1);
        assert_eq!(estimate_tokens("abcde"), 2);
        assert_eq!(estimate_tokens("주문 목록"), 4 + 1);
        assert!(estimate_tokens("SELECT * FROM orders") < estimate_tokens("SELECT * FROM orders WHERE id = 1"));
    }
}
