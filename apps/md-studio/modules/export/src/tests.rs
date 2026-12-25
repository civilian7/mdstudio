//! html·inline 시험(원본 규칙과 맞춘다).

use crate::html::{HtmlOptions, body_html, file_html};
use crate::inline::{CODE_MAX_CHARS, caption_text, code_chunks, inline_html};

#[test]
fn file_html_wraps_with_style_and_title() {
    let r = file_html("---\ntitle: 앞맺음 제목\n---\n# 본문 제목\n\n글", &HtmlOptions::default());
    assert!(r.html.starts_with("<!doctype html>"));
    assert!(r.html.contains("<title>앞맺음 제목</title>"));
    assert!(r.html.contains("<style>"));
    assert!(r.html.contains("<h1>본문 제목</h1>"));
    // 앞맺음은 본문에 나오지 않는다
    assert!(!r.html.contains("title: 앞맺음"));
}

#[test]
fn gfm_rules_like_the_preview() {
    let b = body_html("| a | b |\n|---|--:|\n| 1 | 2 |\n\n~~지움~~ - [x] 끝\n\n- [ ] 할 일\n\n$x^2$");
    assert!(b.contains("<table>") && b.contains("align=\"right\""), "{b}");
    assert!(b.contains("<del>지움</del>"), "{b}");
    assert!(b.contains("type=\"checkbox\""), "{b}");
    assert!(b.contains("math-inline"), "{b}");
}

#[test]
fn dangerous_html_is_filtered() {
    let b = body_html("<script>alert(1)</script>\n\n[x](javascript:alert(1))\n\n<kbd>Ctrl</kbd>");
    assert!(!b.contains("<script>"), "{b}");
    assert!(!b.contains("javascript:"), "{b}");
    assert!(b.contains("<kbd>Ctrl</kbd>"), "{b}");
}

#[test]
fn local_images_are_embedded_and_outside_ones_are_not() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("img")).unwrap();
    std::fs::write(dir.path().join("img").join("a b.png"), b"\x89PNG\r\n\x1a\nfake").unwrap();
    let md = "![가](img/a%20b.png) ![나](../up.png) ![다](https://x/y.png) ![라](none.png)";
    let r = file_html(md, &HtmlOptions { doc_dir: Some(dir.path().to_path_buf()), embed_images: true, ..Default::default() });
    assert_eq!(r.embedded, 1, "{}", r.html);
    assert!(r.html.contains("src=\"data:image/png;base64,"));
    assert!(r.html.contains("../up.png") && r.html.contains("https://x/y.png"));
    assert_eq!(r.missing, 1); // none.png
}

#[test]
fn inline_headings_are_sized_paragraphs_with_full_run_styles() {
    let r = inline_html("# 제목\n\n본문 **굵게** 보통");
    assert!(!r.html.contains("<h1"), "{}", r.html);
    assert!(r.html.contains("font-size:24px;font-weight:bold"), "{}", r.html);
    assert!(r.html.contains("se-fs-fs24"));
    // 보통 런도 기본값을 다 적는다(앞 런 서식 물려받기 방지)
    assert!(r.html.contains("font-size:15px;font-weight:normal;font-style:normal;text-decoration:none;\"> 보통"), "{}", r.html);
    assert!(r.html.contains("<b>굵게</b>"), "{}", r.html);
}

#[test]
fn inline_images_become_captions_and_are_counted() {
    let r = inline_html("![고양이](a.png)\n\n문장 속 ![](dir/b.jpg?x=1) 그림");
    assert_eq!(r.image_count, 2);
    assert!(r.html.contains("그림 #1. 고양이"));
    assert!(r.html.contains("그림 #2. b.jpg"));
    assert!(!r.html.contains("<img"));
    assert_eq!(caption_text("", "", 3), "그림 #3.");
}

#[test]
fn inline_lists_are_flattened_with_marks_and_indent() {
    let r = inline_html("- 하나\n  - 안\n1. 첫\n2. 둘\n\n- [x] 됨");
    assert!(r.html.contains("• "), "{}", r.html);
    assert!(r.html.contains("margin:2px 0 2px 22px"), "{}", r.html);
    assert!(r.html.contains("◦ "), "{}", r.html);
    assert!(r.html.contains("2. "), "{}", r.html);
    assert!(r.html.contains("☑ "), "{}", r.html);
    assert!(!r.html.contains("<ul") && !r.html.contains("<li"));
}

#[test]
fn inline_code_blocks_split_on_line_boundaries() {
    let line = "x".repeat(100);
    let code = std::iter::repeat_n(line.as_str(), 100).collect::<Vec<_>>().join("\n");
    let chunks = code_chunks(&code);
    assert!(chunks.len() >= 3);
    for c in &chunks {
        assert!(c.iter().map(|l| l.chars().count() + 1).sum::<usize>() <= CODE_MAX_CHARS);
        assert!(c.iter().all(|l| l.len() == 100), "줄 가운데를 자르지 않는다");
    }
    let r = inline_html("```\n  들여\n\n끝\n```");
    assert!(r.html.contains("\u{a0}\u{a0}들여"));
    assert!(r.html.contains("<br>"));
    assert!(!r.html.contains("<pre"));
}

#[test]
fn inline_links_tables_and_math() {
    let r = inline_html("[링크](https://a.b) $x$\n\n| A |\n|:-:|\n| 1 |\n\n---\n\n> 인용");
    assert!(r.html.contains("<a href=\"https://a.b\"><span"), "{}", r.html);
    assert!(r.html.contains("color:#1a6fc4"));
    assert!(r.html.contains("$x$"));
    assert!(r.html.contains("<th style=\"border:1px solid #c8c8c8;padding:6px 10px;background-color:#f2f2f2;text-align:left;text-align:center;\">"), "{}", r.html);
    assert!(r.html.contains("<hr style="));
    assert!(r.html.contains("<blockquote style=\"margin:8px 0;\">"));
}

#[test]
fn base_name_swaps_extension() {
    assert_eq!(crate::base_name("메모.md", "pdf", "문서"), "메모.pdf");
    assert_eq!(crate::base_name("", "html", "문서"), "문서.html");
    assert_eq!(crate::base_name(".hidden", "html", "문서"), ".hidden.html");
}

/// 내보낸 HTML 의 언어(2026-11-15): 문서 앞맺음 `lang:` → 넘겨받은 화면 언어 → `ko`. 영어면 `<html lang="en">`·영어 알림 머리.
#[test]
fn file_html_language_follows_front_matter_then_ui_language() {
    let md = "> [!NOTE]\n> 본문\n";
    let ko = file_html(md, &HtmlOptions::default()).html;
    assert!(ko.contains("<html lang=\"ko\">") && ko.contains("참고"), "{ko}");
    let en = file_html(md, &HtmlOptions { lang: "en".into(), ..Default::default() }).html;
    assert!(en.contains("<html lang=\"en\">") && en.contains("Note") && !en.contains("참고"), "{en}");
    // 앞맺음 `lang:` 이 화면 언어를 이긴다(따옴표·지역 꼬리표도), 이상한 값은 버린다
    let front = file_html(&format!("---\ntitle: T\nlang: \"en-US\"\n---\n{md}"), &HtmlOptions { lang: "ko".into(), ..Default::default() }).html;
    assert!(front.contains("<html lang=\"en-US\">") && front.contains("Note"), "{front}");
    assert_eq!(crate::html::document_lang("---\nlang: ko\n---\n글"), Some("ko".to_string()));
    assert_eq!(crate::html::document_lang("---\nlang: \"><script>\n---\n글"), None);
    assert_eq!(crate::html::document_lang("---\ntitle: x\n---\nlang: en\n"), None, "앞맺음 밖의 줄은 보지 않는다");
    assert_eq!(crate::html::document_lang("lang: en\n"), None);
}
