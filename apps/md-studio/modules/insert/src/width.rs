//! 고정폭 화면의 칸 수와 탭 펴기. 원본 `TextEditor.BoxTable`의 `SCDisplayWidth`·`SCExpandTabs`.
//!
//! ★`unicode-width`를 쓰지 않는 까닭: 원본은 **이미 쓰이는 자**로 문서를 맞춰 왔다. 원문자(①)·
//! 박스 문자(─│)는 한 칸, 한글·한자·전각·그림문자 일부는 두 칸 — 이 자를 바꾸면 그 자로 맞춰 둔 문서가 함께 틀어진다.

/// 코드포인트 하나가 두 칸인가(East Asian Wide·Fullwidth 의 원본 표).
pub fn is_wide(c: char) -> bool {
    let c = c as u32;
    matches!(c,
        0x1100..=0x115F
        | 0x2E80..=0x303E
        | 0x3041..=0x33FF
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xA000..=0xA4CF
        | 0xA960..=0xA97F
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE10..=0xFE19
        | 0xFE30..=0xFE6F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x1F300..=0x1F64F
        | 0x1F900..=0x1F9FF
        | 0x20000..=0x3FFFD)
}

/// 글자 하나의 칸 수.
pub fn char_width(c: char) -> usize {
    if is_wide(c) { 2 } else { 1 }
}

/// 글이 고정폭 화면에서 차지하는 칸 수(한글 두 칸).
pub fn display_width(s: &str) -> usize {
    s.chars().map(char_width).sum()
}

/// 탭을 탭 자리(칸 단위)까지의 공백으로 편다. `tab_width`가 0 이면 그대로.
pub fn expand_tabs(s: &str, tab_width: usize) -> String {
    if tab_width == 0 || !s.contains('\t') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 8);
    let mut col = 0;
    for c in s.chars() {
        if c == '\t' {
            let stop = (col / tab_width + 1) * tab_width;
            out.extend(std::iter::repeat_n(' ', stop - col));
            col = stop;
        } else {
            out.push(c);
            col += char_width(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths() {
        assert_eq!(display_width("가a"), 3);
        assert_eq!(display_width("─│┌"), 3);
        assert_eq!(display_width("①"), 1);
        assert_eq!(expand_tabs("가\tb", 4), "가  b");
        assert_eq!(expand_tabs("\tx", 4), "    x");
    }
}
