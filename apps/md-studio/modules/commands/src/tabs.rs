//! 탭 돌기(원본 `mdcNextDocument`·`mdcPrevDocument`, Ctrl+Tab / Ctrl+Shift+Tab). 끝에서 돈다.

/// `n`개 탭에서 `ix` 다음(`forward`)·이전 탭 번호. 탭이 없으면 `None`.
pub fn cycle(ix: usize, n: usize, forward: bool) -> Option<usize> {
    if n == 0 {
        return None;
    }
    let ix = ix.min(n - 1);
    Some(if forward { (ix + 1) % n } else { (ix + n - 1) % n })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps() {
        assert_eq!(cycle(2, 3, true), Some(0));
        assert_eq!(cycle(0, 3, false), Some(2));
        assert_eq!(cycle(0, 1, true), Some(0));
        assert_eq!(cycle(0, 0, true), None);
    }
}
