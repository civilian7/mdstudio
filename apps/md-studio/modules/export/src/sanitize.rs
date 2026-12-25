//! 내보내는 HTML 의 허용 목록 정화(docs/93 M2 — 저장형 XSS).
//!
//! 문서의 원시 HTML 은 살리되(`allow_dangerous_html`) 그 결과를 ammonia(MIT OR Apache-2.0)로 거른다:
//! - 허용한 태그·속성만 남긴다 — `on*` 처리기 속성은 없어진다. `script`·`style`·`iframe`·`object`·`embed`·`noscript`·
//!   `template` 는 내용까지 지우고, `form`·`meta`·`base`·`link`·`svg`·`math` 등 목록 밖 태그는 태그를 지운다.
//! - 주소(`href`·`src`…)는 `http`·`https`·`mailto`·상대 주소·`#` 만. `data:` 는 `<img src>` 의 래스터 그림
//!   (`png`·`jpeg`·`gif`·`webp`·`bmp`·`avif`)만 — `data:image/svg+xml`·`data:text/html` 은 지운다. 판정은 제어 글자·공백을 지우고
//!   `\`→`/` 한 값으로 한다(`/&#10;/host`·`da&#10;ta:` 우회, 재점검 2026-11-15).
//! - `style` 은 허용한 속성·값만(`position`·`url(…)`·`expression` 따위는 지운다, [`clean_style`]).
//!
//! 앱이 직접 만드는 것(수식 SVG·다이어그램 PNG·내장 그림)은 정화 **뒤에** 붙인다(`html::file_html`).

use std::collections::HashSet;

const URL_SCHEMES: [&str; 4] = ["http", "https", "mailto", "data"];

/// 래스터 그림 `data:` 주소인가.
fn is_raster_data(url: &str) -> bool {
    let l = url.trim_start().to_ascii_lowercase();
    let Some(rest) = l.strip_prefix("data:image/") else { return false };
    ["png", "jpeg", "jpg", "gif", "webp", "bmp", "avif"].iter().any(|t| {
        rest.strip_prefix(t).is_some_and(|r| r.starts_with(';') || r.starts_with(','))
    })
}

/// 판정용 주소: 제어 글자·공백을 모두 지우고 `\` 를 `/` 로. 브라우저(WHATWG URL)는 탭·CR·LF 를 어디서든 지우고 앞뒤 제어
/// 글자·공백을 떼며 특수 스킴에서 `\` 를 `/` 로 읽는다 — `/&#10;/host`·`da&#9;ta:`·`\/host` 가 그 값에서는 `//host`·`data:` 다.
/// 브라우저보다 더 지우는 쪽(가운데 공백까지)이라 놓치지 않는다.
fn judged(url: &str) -> String {
    url.chars().filter(|c| !c.is_control() && !c.is_whitespace()).map(|c| if c == '\\' { '/' } else { c }).collect()
}

/// 내보낼 주소 값: 브라우저가 읽는 꼴 그대로 — 앞뒤 C0 제어 글자·공백을 떼고 탭·CR·LF 를 지운다(판정한 값과 브라우저가 볼
/// 값을 맞춘다). 가운데 공백은 둔다(`내 그림.png`).
fn browser_url(url: &str) -> String {
    url.trim_matches(|c: char| c <= ' ').chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect()
}

/// 문서에서 온 링크·그림 주소가 내보내도 되는가: `http`·`https`·`mailto`·상대 주소·`#`·(그림이면) 래스터 `data:`.
pub fn safe_url(url: &str, image: bool) -> bool {
    // 주소 안 제어 글자·공백으로 스킴·`//` 를 숨기는 꼴(`java\tscript:`·`/\n/host`)도 지운 값으로 본다
    let cleaned = judged(url);
    // `//호스트`·`\\호스트`: 파일로 연 HTML 에서는 `file://호스트`(SMB) 가 된다
    if is_network_relative(&cleaned) {
        return false;
    }
    let Some(colon) = cleaned.find(':') else { return true };
    let head = &cleaned[..colon];
    // `:` 앞에 `/`·`?`·`#` 가 있으면 스킴이 아니라 상대 주소
    if head.contains(['/', '?', '#']) {
        return true;
    }
    match head.to_ascii_lowercase().as_str() {
        "http" | "https" | "mailto" => true,
        "data" => image && is_raster_data(&cleaned),
        _ => false,
    }
}

/// `//`·`\\`·`/\`·`\/` 로 시작(스킴 없는 네트워크 주소). 사이에 낀 제어 글자·공백도 지우고 본다.
fn is_network_relative(url: &str) -> bool {
    judged(url).starts_with("//")
}

/// 문서 HTML 의 `style` 속성에서 남길 속성(글자 모양·색·여백·테두리·정렬). `position`·`top`·`z-index`·`background`(그림 주소를
/// 담는다)·`content`·`behavior` 따위는 빠진다 — 내보낸 HTML 위를 덮는 상자·외부 그림 요청(`url(//host)` → SMB)을 막는다.
const STYLE_PROPS: &[&str] = &[
    "color", "background-color", "font-weight", "font-style", "font-size", "font-family", "font-variant", "text-decoration",
    "text-decoration-line", "text-decoration-color", "text-decoration-style", "text-align", "text-indent", "text-transform",
    "vertical-align", "line-height", "letter-spacing", "word-spacing", "white-space", "word-break", "width", "height",
    "max-width", "max-height", "min-width", "min-height", "margin", "margin-top", "margin-right", "margin-bottom", "margin-left",
    "padding", "padding-top", "padding-right", "padding-bottom", "padding-left", "border", "border-top", "border-right",
    "border-bottom", "border-left", "border-color", "border-style", "border-width", "border-radius", "border-collapse",
    "border-spacing", "list-style-type", "display", "float", "clear", "opacity",
];

/// `style` 값 정화: 허용한 속성만, 값에 함수 호출·이스케이프·주석·`@`·꺾쇠가 없는 선언만 남긴다(`rgb(…)` 같은 색 함수는 허용).
/// 남은 것이 없으면 `None`(속성을 지운다).
fn clean_style(value: &str) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    for decl in value.split(';') {
        let Some((prop, val)) = decl.split_once(':') else { continue };
        let prop = prop.trim().to_ascii_lowercase();
        let val = val.trim();
        if !STYLE_PROPS.contains(&prop.as_str()) || val.is_empty() {
            continue;
        }
        let lower = val.to_ascii_lowercase();
        let bad_char = val.chars().any(|c| c.is_control() || matches!(c, '\\' | '<' | '>' | '@' | '{' | '}' | '`'));
        let quotes_open = val.matches('"').count() % 2 == 1 || val.matches('\'').count() % 2 == 1;
        // 함수는 색 함수만(url(·image(·expression(·var(·attr(·env( 는 막는다)
        let funcs_ok = lower.match_indices('(').all(|(i, _)| {
            let name = lower[..i].rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).next().unwrap_or("");
            matches!(name, "rgb" | "rgba" | "hsl" | "hsla" | "calc")
        });
        if bad_char || quotes_open || !funcs_ok || lower.contains("/*") || lower.contains("expression") {
            continue;
        }
        out.push(format!("{prop}:{val}"));
    }
    (!out.is_empty()).then(|| out.join(";"))
}

fn builder() -> ammonia::Builder<'static> {
    let mut b = ammonia::Builder::default();
    b.add_tags(["section", "input", "tfoot", "font"])
        .add_clean_content_tags(["iframe", "object", "embed", "noscript", "template", "frameset", "noembed"])
        .add_generic_attributes(["class", "id", "style", "align", "dir"])
        .generic_attribute_prefixes(HashSet::from(["data-", "aria-"]))
        .add_tag_attributes("a", ["name"])
        .add_tag_attributes("img", ["title", "loading"])
        .add_tag_attributes("details", ["open"])
        .add_tag_attributes("input", ["checked"])
        .add_tag_attributes("font", ["color", "size", "face"])
        .add_tag_attribute_values("input", "type", ["checkbox"])
        .set_tag_attribute_value("input", "disabled", "")
        .url_schemes(HashSet::from(URL_SCHEMES))
        .link_rel(None)
        .strip_comments(false)
        .attribute_filter(|element, attribute, value| {
            // `data-*`·`aria-*` 는 이름으로만 허용되므로 값이 주소처럼 쓰여도 그대로(브라우저가 주소로 읽지 않는다)
            let url_attr = matches!(attribute, "href" | "src" | "cite" | "action" | "formaction" | "poster" | "background" | "longdesc" | "usemap");
            if url_attr {
                // 판정은 제어 글자·공백을 지우고 `\`→`/` 한 값으로(`/&#10;/host`·`da&#10;ta:` 우회), 출력은 브라우저가 읽을 꼴로
                let j = judged(value);
                if j.starts_with("//") {
                    return None;
                }
                if j.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("data:")) {
                    return (element == "img" && attribute == "src" && is_raster_data(&j)).then(|| browser_url(value).into());
                }
                return Some(browser_url(value).into());
            }
            if attribute == "style" {
                return clean_style(value).map(Into::into);
            }
            Some(value.into())
        });
    b
}

/// 문서 HTML 조각을 정화한다.
pub fn clean(html: &str) -> String {
    thread_local! {
        static B: ammonia::Builder<'static> = builder();
    }
    B.with(|b| b.clean(html).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_handlers_and_dangerous_tags() {
        let h = clean(
            "<p onclick=\"x()\">a<img src=\"a.png\" onerror=\"alert(1)\"></p><script>alert(1)</script>\
             <iframe src=\"https://e\">t</iframe><object data=\"x\"></object><embed src=\"x\"><form action=\"/x\"><b>f</b></form>\
             <meta http-equiv=\"refresh\" content=\"0\"><base href=\"https://e/\"><svg onload=\"alert(1)\"><circle/></svg>\
             <style>body{}</style><details open class=\"c\"><summary>s</summary></details>",
        );
        for bad in ["onclick", "onerror", "<script", "alert", "<iframe", "<object", "<embed", "<form", "<meta", "<base", "<svg", "onload", "<style"] {
            assert!(!h.to_ascii_lowercase().contains(bad), "{bad} in {h}");
        }
        assert!(h.contains("<img src=\"a.png\">"), "{h}");
        assert!(h.contains("<b>f</b>"));
        assert!(h.contains("<details open=\"\" class=\"c\">"), "{h}");
    }

    #[test]
    fn urls_are_limited() {
        let h = clean(
            "<a href=\"javascript:alert(1)\">1</a><a href=\"JaVaScRiPt:x\">2</a><a href=\"vbscript:x\">3</a>\
             <a href=\"https://ok\">4</a><a href=\"mailto:a@b\">5</a><a href=\"#f\">6</a><a href=\"../d.md\">7</a>\
             <a href=\"data:text/html,x\">8</a><img src=\"data:image/svg+xml;base64,AA\"><img src=\"data:image/png;base64,AA\">\
             <a href=\"file:///c:/x\">9</a><img src=\"//host/a.png\"><a href=\"\\\\host\\s\">10</a><img src=\"http://ok/a.png\">",
        );
        assert!(!h.contains("javascript") && !h.to_ascii_lowercase().contains("javascript") && !h.contains("vbscript"), "{h}");
        assert!(!h.contains("data:text") && !h.contains("svg+xml") && !h.contains("file:") && !h.contains("host"), "{h}");
        for ok in ["href=\"https://ok\"", "href=\"mailto:a@b\"", "href=\"#f\"", "href=\"../d.md\"", "src=\"data:image/png;base64,AA\"", "src=\"http://ok/a.png\""] {
            assert!(h.contains(ok), "{ok} missing in {h}");
        }
    }

    #[test]
    fn keeps_markdown_output() {
        let src = "<h1>t</h1><ul><li><input type=\"checkbox\" disabled=\"\" checked=\"\"> a</li></ul>\
                   <table><thead><tr><th align=\"left\">a</th></tr></thead></table>\
                   <pre><code class=\"language-mermaid\">a --&gt; b</code></pre><code class=\"language-math math-inline\">x</code>\
                   <sup><a href=\"#user-content-fn-1\" id=\"user-content-fnref-1\" data-footnote-ref=\"\" aria-describedby=\"footnote-label\">1</a></sup>\
                   <abbr title=\"t\">A</abbr><mark>m</mark><span style=\"color:red\">r</span>";
        let h = clean(src);
        for ok in [
            "<input type=\"checkbox\" checked=\"\" disabled=\"\">",
            "<th align=\"left\">",
            "<pre><code class=\"language-mermaid\">a --&gt; b</code></pre>",
            "class=\"language-math math-inline\"",
            "data-footnote-ref=\"\"",
            "aria-describedby=\"footnote-label\"",
            "<abbr title=\"t\">",
            "<mark>m</mark>",
            "style=\"color:red\"",
        ] {
            assert!(h.contains(ok), "{ok} missing in {h}");
        }
        // 확인란 밖 input 은 종류가 지워진다
        assert!(!clean("<input type=\"text\" value=\"v\">").contains("text"));
    }

    /// 내보내기 길 전체: HTML 파일·본문 조각(MCP get_preview_html)·붙여넣기용 인라인 HTML.
    #[test]
    fn export_paths_are_clean() {
        let md = "<img src=x onerror=alert(1)>\n\n<p onmouseover=\"alert(2)\">p</p>\n\n[a](javascript:alert(3)) [b](<java\tscript:x>)\n\n\
                  <a href=\"javascript:alert(4)\">c</a> <iframe src=\"https://e\"></iframe>\n\n$x^2$\n";
        let body = crate::html::body_html(md);
        let file = crate::html::file_html(md, &Default::default()).html;
        let inline = crate::inline::inline_html(md).html;
        for h in [&body, &file, &inline] {
            let l = h.to_ascii_lowercase();
            for bad in ["onerror", "onmouseover", "javascript", "alert(", "<iframe"] {
                assert!(!l.contains(bad), "{bad} in {h}");
            }
        }
        assert!(file.contains("<svg"), "수식 굽기는 정화 뒤라 남는다");
        assert!(body.contains(">p</p>"));
    }

    /// 재점검(2026-11-15): 주소 안 줄바꿈·탭으로 `//`·`data:` 를 숨기는 꼴, style 의 외부 주소·덮어쓰기.
    #[test]
    fn hidden_network_and_data_urls_and_styles() {
        let h = clean(
            "<img src=\"/&#10;/attacker/share/a.png\"><img src=\"/&#9;/attacker/b.png\"><a href=\"\\&#13;\\attacker\\s\">1</a>\
             <img src=\"&#10; //attacker/c.png\"><img src=\"da&#10;ta:image/svg+xml;base64,AA\"><img src=\"DA&#9;TA:text/html,x\">\
             <img src=\"da&#10;ta:image/png;base64,AA\"><img src=\"a&#10;b.png\"><img src=\"내 그림.png\">\
             <span style=\"color:red;background:url(//attacker/x.png)\">s</span>\
             <div style=\"position:fixed;top:0;left:0;width:100%;height:100%\">d</div>\
             <span style=\"color:expression(alert(1))\">e</span><span style=\"color:u\\72l(//x)\">f</span>\
             <span style=\"font-family:'Malgun Gothic', sans-serif; color: rgb(1, 2, 3); width:calc(100% - var(--x))\">g</span>\
             <span style=\"background-color:#ff0;behavior:url(x.htc)\">h</span><span style=\"position:absolute\">i</span>",
        );
        assert!(!h.contains("attacker"), "{h}");
        assert!(!h.contains("svg+xml") && !h.contains("text/html") && !h.to_ascii_lowercase().contains("da\nta"), "{h}");
        assert!(h.contains("src=\"data:image/png;base64,AA\""), "래스터 data: 는 브라우저가 읽을 꼴로 남는다: {h}");
        assert!(h.contains("src=\"ab.png\""), "{h}");
        assert!(h.contains("src=\"내 그림.png\""), "{h}");
        let l = h.to_ascii_lowercase();
        for bad in ["position", "url(", "expression", "behavior", "\\72", "var("] {
            assert!(!l.contains(bad), "{bad} in {h}");
        }
        for ok in ["<span style=\"color:red\">s</span>", "<div style=\"width:100%;height:100%\">d</div>", "<span>e</span>", "style=\"font-family:'Malgun Gothic', sans-serif;color:rgb(1, 2, 3)\"", "style=\"background-color:#ff0\"", "<span>i</span>"] {
            assert!(h.contains(ok), "{ok} missing in {h}");
        }
        // 마크다운 링크·그림 길(인라인 HTML 복사)도 같은 판정
        for bad in ["/\n/attacker", "\\\t\\attacker", " \u{0}//x", "da\nta:image/svg+xml,x"] {
            assert!(!safe_url(bad, true), "{bad:?}");
        }
    }

    #[test]
    fn safe_url_rules() {
        for ok in ["https://a", "HTTP://a", "mailto:x@y", "#a", "a/b.md", "../x.png", "/abs", "?q=1", "a.md#x:y"] {
            assert!(safe_url(ok, false), "{ok}");
        }
        for bad in ["javascript:x", " JavaScript:x", "java\tscript:x", "vbscript:x", "file:///c:/x", "data:text/html,x", "ms-settings:", "\\\\host\\s", "//host/s", "/\\host"] {
            assert!(!safe_url(bad, false), "{bad}");
        }
        assert!(safe_url("data:image/png;base64,AA", true));
        assert!(!safe_url("data:image/png;base64,AA", false));
        assert!(!safe_url("data:image/svg+xml,<svg/>", true));
    }
}
