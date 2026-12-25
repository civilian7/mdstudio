//! 서식 있는 HTML → 마크다운(「HTML 붙여넣기」) — 원본 `LumiMD.HtmlToMarkdown`(+`Plugin.Html2Md`·`HtmlScan`).
//!
//! 원본은 훑개를 직접 만들었지만 여기는 turndown 계열 크레이트 `htmd`(html5ever DOM)에 맡기고, 원본 규칙 중
//! htmd 에 없는 것만 처리기로 더한다:
//! - 취소선 `<s>`·`<del>`·`<strike>` → `~~…~~`(물결 하나는 대부분의 렌더러에서 취소선이 아니다 — 원본 주석).
//! - 워드·스마트에디터가 내는 `<span style="font-weight:bold">` 같은 **style 서식**을 `**`·`*`·`~~` 로.
//!   속이 빈 span 은 표시를 남기지 않는다(원본 `TMdStyleMark` 함정: 빈 `****` 가 뒤 글까지 굵게 만든다).
//! - 체크 상자 `<input type=checkbox>` → `[x] `/`[ ] `.
//! - 뜻이 없는 것(`script`·`style`·`head` …)은 속까지 버린다. 모르는 태그는 속을 살린다(htmd 기본).
//! - 결과는 **우리 미리보기가 읽는 모양**: ATX 제목, `-` 목록, 울타리 코드, 빈 줄 둘까지.

use htmd::options::{BrStyle, BulletListMarker, CodeBlockStyle, HeadingStyle, HrStyle, Options};
use htmd::{Element, HtmlToMarkdown};

fn attr<'a>(el: &'a Element, name: &str) -> Option<&'a str> {
    el.attrs.iter().find(|a| a.name.local.as_ref().eq_ignore_ascii_case(name)).map(|a| a.value.as_ref())
}

/// `style` 속성이 뜻하는 서식 표시(여는 쪽, 닫는 쪽은 뒤집어 쓴다).
pub fn style_marks(style: &str) -> String {
    let s = style.to_ascii_lowercase().replace(' ', "");
    let mut marks = String::new();
    let bold = s.contains("font-weight:bold")
        || s.contains("font-weight:bolder")
        || ["600", "700", "800", "900"].iter().any(|w| s.contains(&format!("font-weight:{w}")));
    if bold {
        marks.push_str("**");
    }
    if s.contains("font-style:italic") || s.contains("font-style:oblique") {
        marks.push('*');
    }
    if s.contains("line-through") {
        marks.push_str("~~");
    }
    marks
}

/// 앞뒤 공백은 표시 밖으로 꺼낸다(`** 굵게 **` 는 강조가 아니다).
fn wrap_marks(content: &str, open: &str) -> String {
    if open.is_empty() {
        return content.to_string();
    }
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return content.to_string();
    }
    let lead = &content[..content.len() - content.trim_start().len()];
    let tail = &content[content.trim_end().len()..];
    let close: String = open.chars().rev().collect();
    format!("{lead}{open}{trimmed}{close}{tail}")
}

fn converter() -> HtmlToMarkdown {
    HtmlToMarkdown::builder()
        .options(Options {
            heading_style: HeadingStyle::Atx,
            hr_style: HrStyle::Dashes,
            br_style: BrStyle::Backslash,
            code_block_style: CodeBlockStyle::Fenced,
            bullet_list_marker: BulletListMarker::Dash,
            ul_bullet_spacing: 1,
            ol_number_spacing: 1,
            ..Options::default()
        })
        .skip_tags(vec!["script", "style", "noscript", "head", "title", "meta", "link", "template", "iframe", "object", "button", "select", "textarea"])
        .add_handler(vec!["s", "del", "strike"], |h: &dyn htmd::element_handler::Handlers, el: Element| {
            let inner = h.walk_children(el.node).content;
            Some(wrap_marks(&inner, "~~").into())
        })
        .add_handler(vec!["span", "font"], |h: &dyn htmd::element_handler::Handlers, el: Element| {
            let marks = attr(&el, "style").map(style_marks).unwrap_or_default();
            if marks.is_empty() {
                // 기본 span 처리(수식 span 등)로 넘긴다
                return h.fallback(el);
            }
            let inner = h.walk_children(el.node).content;
            Some(wrap_marks(&inner, &marks).into())
        })
        .add_handler(vec!["input"], |_: &dyn htmd::element_handler::Handlers, el: Element| {
            let is_box = attr(&el, "type").is_some_and(|t| t.eq_ignore_ascii_case("checkbox"));
            if !is_box {
                return Some(String::new().into());
            }
            let checked = attr(&el, "checked").is_some();
            Some((if checked { "[x] " } else { "[ ] " }).to_string().into())
        })
        .build()
}

/// HTML 조각 → 마크다운. 옮길 것이 없으면 빈 글.
pub fn html_to_markdown(html: &str) -> String {
    let md = converter().convert(html).unwrap_or_default();
    tidy(&md)
}

/// 빈 줄은 둘까지, 줄 끝 공백(줄바꿈 표시가 아닌 것) 정리, 앞뒤 빈 줄 제거.
fn tidy(md: &str) -> String {
    let mut out = String::with_capacity(md.len());
    let mut blank = 0;
    for line in md.lines() {
        let l = line.trim_end_matches(['\t']);
        if l.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
            out.push('\n');
            continue;
        }
        blank = 0;
        out.push_str(l);
        out.push('\n');
    }
    out.trim_matches('\n').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_blocks() {
        let md = html_to_markdown("<h2>제목</h2><p>본문 <b>굵게</b> <i>기울임</i> <a href=\"https://a.b\">링크</a></p><ul><li>하나</li><li>둘</li></ul>");
        assert!(md.contains("## 제목"), "{md}");
        assert!(md.contains("**굵게**"), "{md}");
        assert!(md.contains("*기울임*") || md.contains("_기울임_"), "{md}");
        assert!(md.contains("[링크](https://a.b)"), "{md}");
        assert!(md.contains("- 하나"), "{md}");
    }

    #[test]
    fn strike_and_style_spans() {
        let md = html_to_markdown("<p><del>지움</del> <span style=\"font-weight: 700\">굵게 </span>다음</p>");
        assert!(md.contains("~~지움~~"), "{md}");
        assert!(md.contains("**굵게** 다음"), "{md}");
    }

    #[test]
    fn empty_style_span_leaves_no_marks() {
        let md = html_to_markdown("<p>앞<span style=\"font-weight:bold\"></span>뒤</p>");
        assert!(!md.contains("**"), "{md}");
    }

    #[test]
    fn scripts_are_dropped_and_code_is_fenced() {
        let md = html_to_markdown("<script>alert(1)</script><pre><code>let a = 1;\nlet b = 2;</code></pre>");
        assert!(!md.contains("alert"), "{md}");
        assert!(md.contains("```") && md.contains("let b = 2;"), "{md}");
    }

    #[test]
    fn tables_and_checkboxes() {
        let md = html_to_markdown("<table><tr><th>A</th><th>B</th></tr><tr><td>1</td><td>2</td></tr></table><ul><li><input type=checkbox checked>끝</li></ul>");
        assert!(md.contains("| A") && md.contains("| 1"), "{md}");
        assert!(md.contains("[x] 끝"), "{md}");
    }
}
