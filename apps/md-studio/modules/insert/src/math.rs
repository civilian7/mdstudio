//! 캐럿의 수식(`$…$`·`$$ … $$`) 찾기와 수식 마크다운 만들기. 원본 `LumiMD.CaretContext`(`MdFindInlineMath`·`MdIsMathFence`)·
//! `TMdDocTab.MathContextAtCaret`·`LumiMD.MathForm`(`MdEditMath`의 결과 모양).
//!
//! 규칙(원본):
//! - 인라인: 여는 `$` 바로 다음이 공백이면 수식이 아니고, 닫는 `$` 바로 앞이 공백이어도 아니다. 빈 `$$`도 아니다. `\$`는 글자.
//! - 블록: 줄이 `$$`뿐인 울타리. 캐럿 줄에서 위로 여는 것(60줄 안), 아래로 닫는 것(60줄 안). **닫는 것이 없으면 수식이 아니다**
//!   (아래의 `$$`가 다음 수식의 여는 줄일 수 있다).
//! - 결과: 인라인 `$식$`, 블록 `$$\n식\n$$`. 빈 식이면 수식이 아니다.

use crate::lines::LineIndex;

const WINDOW: usize = 60;

/// 캐럿의 수식.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MathAt {
    pub block: bool,
    pub latex: String,
    /// 바꿀 원문 바이트 범위(인라인은 `$`~`$`, 블록은 여는 줄 처음~닫는 줄 끝).
    pub range: std::ops::Range<usize>,
}

/// 한 줄에서 캐럿(바이트)을 품은 인라인 수식의 `$` 두 자리(바이트).
pub fn find_inline(line: &str, caret: usize) -> Option<(usize, usize)> {
    let b = line.as_bytes();
    let mut open: Option<usize> = None;
    let mut escaped = false;
    for i in 0..b.len() {
        if escaped {
            escaped = false;
            continue;
        }
        if b[i] == b'\\' {
            escaped = true;
            continue;
        }
        if b[i] != b'$' {
            continue;
        }
        match open {
            None => {
                if i + 1 < b.len() && b[i + 1] != b' ' && b[i + 1] != b'\t' {
                    open = Some(i);
                }
            }
            Some(o) => {
                if i > o + 1 && b[i - 1] != b' ' && b[i - 1] != b'\t' && caret >= o && caret <= i + 1 {
                    return Some((o, i));
                }
                open = None;
            }
        }
    }
    None
}

/// 줄이 블록 수식 울타리(`$$`뿐)인가.
pub fn is_math_fence(line: &str) -> bool {
    line.trim() == "$$"
}

/// 캐럿(바이트)의 수식.
pub fn math_at(text: &str, caret: usize) -> Option<MathAt> {
    let idx = LineIndex::new(text);
    let lines = idx.lines(text);
    let cl = idx.line_of(caret);
    let ls = idx.line_start(cl);
    if let Some((o, c)) = find_inline(lines[cl], caret.saturating_sub(ls)) {
        let latex = lines[cl][o + 1..c].trim().to_string();
        return (!latex.is_empty()).then_some(MathAt { block: false, latex, range: ls + o..ls + c + 1 });
    }
    let first = (cl.saturating_sub(WINDOW)..=cl).rev().find(|&i| is_math_fence(lines[i]))?;
    let last = ((first + 1).max(cl)..=(cl + WINDOW).min(lines.len() - 1)).find(|&i| is_math_fence(lines[i]))?;
    let latex = lines[first + 1..last].join("\n").trim().to_string();
    (!latex.is_empty()).then_some(MathAt { block: true, latex, range: idx.line_start(first)..idx.line_end(text, last) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_rules() {
        assert_eq!(find_inline("a $x^2$ b", 3), Some((2, 6)));
        assert_eq!(find_inline("a $ x$ b", 3), None);
        assert_eq!(find_inline("a $x $ b", 3), None);
        assert_eq!(find_inline("가격 \\$5 와 $y$", 16), Some((15, 17)));
        assert_eq!(find_inline("$x$ 밖", 6), None);
    }

    #[test]
    fn block_and_inline_at_caret() {
        let t = "앞 $a+b$ 뒤\n\n$$\n\\frac{1}{2}\n$$\n";
        let m = math_at(t, t.find("a+b").unwrap()).unwrap();
        assert_eq!((m.block, m.latex.as_str(), &t[m.range.clone()]), (false, "a+b", "$a+b$"));
        let m = math_at(t, t.find("frac").unwrap()).unwrap();
        assert!(m.block);
        assert_eq!(m.latex, "\\frac{1}{2}");
        assert_eq!(&t[m.range.clone()], "$$\n\\frac{1}{2}\n$$");
        // 닫는 울타리가 없으면 아니다
        assert!(math_at("$$\nx\n", 3).is_none());
    }
}
