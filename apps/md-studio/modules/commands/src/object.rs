//! 커서 자리 개체(원본 `TMdEditActions.EditObjectAtCaret`, Ctrl+Enter 「개체 편집」).
//!
//! ★차례가 곧 규칙이다: 표 → HTML 표 → 수식 → 그림 → 링크(목차는 2026-11-12 목차 삽입 기능과 함께 뺐다). 수식을 그림보다 먼저 보는 까닭은 수식 안에 대괄호가 흔해서다.
//! HTML 표를 그림·링크보다 먼저 보는 까닭은 칸 속에 `<img>`·링크가 흔해서다(뒤로 미루면 표를 고치려다 그림 창이 열린다).
//! 아무것도 아니면 `None` — 원본처럼 부르는 쪽이 링크 창(새 링크 넣기)으로 간다.

use md_studio_insert::{links, math, table};

/// 커서 자리의 개체.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectAt {
    Table,
    /// `<table>…</table>` 블록(HTML 표 편집 창 — 병합·열 폭).
    HtmlTable,
    Math,
    Image,
    Link,
}

/// 캐럿(바이트)의 개체.
pub fn object_at(text: &str, caret: usize) -> Option<ObjectAt> {
    let caret = caret.min(text.len());
    let lines: Vec<&str> = text.split('\n').collect();
    let line = text[..caret].bytes().filter(|&b| b == b'\n').count();
    if table::find_block(&lines, line).is_some() {
        return Some(ObjectAt::Table);
    }
    if md_studio_insert::table_html::find_at(&lines, line).is_some() {
        return Some(ObjectAt::HtmlTable);
    }
    if math::math_at(text, caret).is_some() {
        return Some(ObjectAt::Math);
    }
    match links::inline_at(text, caret) {
        Some(l) if l.image => Some(ObjectAt::Image),
        Some(_) => Some(ObjectAt::Link),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t: &str, needle: &str) -> Option<ObjectAt> {
        object_at(t, t.find(needle).unwrap())
    }

    #[test]
    fn order_is_the_rule() {
        let t = "| a | b |\n|---|---|\n| 1 | 2 |\n\n수식 $a[1]$ 끝\n\n![그림](p.png) [링크](u)\n\n그냥 글\n";
        assert_eq!(at(t, "| 1"), Some(ObjectAt::Table));
        assert_eq!(at(t, "a[1]"), Some(ObjectAt::Math));
        assert_eq!(at(t, "그림"), Some(ObjectAt::Image));
        assert_eq!(at(t, "링크"), Some(ObjectAt::Link));
        assert_eq!(at(t, "그냥"), None);
    }

    #[test]
    fn html_table_comes_before_its_images_and_links() {
        let t = "앞

<table>
<tr><td>![그림](a.png) [링크](u) $x$</td></tr>
</table>

뒤 ![그림](b.png)
";
        assert_eq!(at(t, "그림](a"), Some(ObjectAt::HtmlTable));
        assert_eq!(at(t, "링크"), Some(ObjectAt::HtmlTable));
        assert_eq!(at(t, "그림](b"), Some(ObjectAt::Image));
        assert_eq!(at(t, "앞"), None);
    }
}
