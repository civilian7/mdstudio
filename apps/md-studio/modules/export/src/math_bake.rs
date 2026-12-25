//! 내보내기에서 수식을 그림으로 굽기(9차 G, 원본 `LumiMD.MathImage` `MdBakeHtmlMath`·`MdRenderMathPng`).
//!
//! 원본은 HTML·PDF 내보내기에서 수식을 웹뷰(KaTeX)가 그린 모양으로 냈고, 웹뷰를 거치지 않는 내보내기(아래한글)는 수식을 미리 그림으로
//! 구웠다. MDStudio 는 웹뷰가 없으므로 같은 RaTeX 조판(`md_studio_render`)으로 굽는다:
//! - **HTML**: `<code class="language-math …">` 를 **인라인 SVG**(글리프가 경로라 글꼴 없이 어디서나 같은 모양)로 바꾼다. 문장 속 수식은
//!   베이스라인에 맞추고(`vertical-align`), 블록 수식은 가운데 블록. 원문 TeX 는 `aria-label`·`<title>` 에 남는다(복사·화면 읽기).
//! - **PDF**: `pdf.rs` 가 같은 조판을 벡터 경로로 그린다.
//! - 설정 [`MathMode::Tex`](원본에 없던 선택)면 예전처럼 원문 TeX 를 글로 둔다. 조판하지 못한 수식(모르는 명령 등)도 원문 그대로 —
//!   원본처럼 오류가 박힌 그림을 내보내지 않는다.

use crate::ast;

/// 내보내기에서 수식을 어떻게 낼지(`[export] math`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MathMode {
    /// RaTeX 로 조판한 그림(HTML 은 SVG, PDF 는 벡터 경로). 원본이 낸 모양에 가깝다 — 기본.
    #[default]
    Image,
    /// 원문 TeX 글(`$…$` 알맹이).
    Tex,
}

/// 구운 결과 셈.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BakeCount {
    pub baked: usize,
    pub failed: usize,
}

/// HTML 본문 글자 크기(px, 브라우저 기본)와 글자색(`FILE_CSS` body color).
const HTML_FONT_PX: f32 = 16.0;
const HTML_COLOR: [u8; 3] = [0x1f, 0x1f, 0x1f];

fn decode(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
}

/// 수식 하나 → 인라인 SVG 요소(실패하면 `None`).
pub fn math_svg_element(tex: &str, display: bool) -> Option<String> {
    let opts = md_studio_render::MathOptions { font_px: HTML_FONT_PX, display, color: HTML_COLOR, scale: 1.0 };
    let (svg, w, h, baseline) = md_studio_render::math_svg(tex, &opts).ok()?;
    let at = svg.find("<svg")? + 4;
    let label = ast::escape_html(tex.trim());
    // 베이스라인을 글줄에 맞춘다: 그림 아래 끝이 베이스라인보다 (높이 − 베이스라인)만큼 아래
    let style = if display { "display:block;margin:0 auto;max-width:100%;height:auto".to_string() } else { format!("vertical-align:{:.2}px", -(h - baseline)) };
    let head = format!(" role=\"img\" aria-label=\"{label}\" style=\"{style}\" width=\"{w:.2}\" height=\"{h:.2}\"");
    // 기존 width/height 속성이 있으면 그대로 두면 두 번 나온다 — 처음 태그 안에서 지운다
    let tag_end = svg[at..].find('>')? + at;
    let mut tag = svg[at..tag_end].to_string();
    for attr in ["width", "height"] {
        if let Some(i) = find_attr(&tag, attr) {
            let rest = &tag[i..];
            let q = rest.find('"')?;
            let close = rest[q + 1..].find('"')? + q + 2;
            tag.replace_range(i..i + close, "");
        }
    }
    Some(format!("<svg{head}{tag}><title>{label}</title>{}", &svg[tag_end + 1..]))
}

fn find_attr(tag: &str, name: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(i) = tag[from..].find(name) {
        let at = from + i;
        let before = tag[..at].chars().last();
        if before.is_some_and(char::is_whitespace) && tag[at + name.len()..].trim_start().starts_with('=') {
            return Some(at);
        }
        from = at + name.len();
    }
    None
}

/// markdown-rs 가 낸 수식 요소를 SVG 로 바꾼다. `mode` 가 TeX 면 그대로.
pub fn bake_html(html: &str, mode: MathMode) -> (String, BakeCount) {
    let mut count = BakeCount::default();
    if mode == MathMode::Tex {
        return (html.to_string(), count);
    }
    let html = replace_math(html, "<pre><code class=\"language-math math-display\">", "</code></pre>", true, &mut count);
    let html = replace_math(&html, "<code class=\"language-math math-inline\">", "</code>", false, &mut count);
    (html, count)
}

fn replace_math(html: &str, open: &str, close: &str, display: bool, count: &mut BakeCount) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find(open) {
        out.push_str(&rest[..i]);
        let body_start = i + open.len();
        let Some(end) = rest[body_start..].find(close) else {
            out.push_str(&rest[i..]);
            return out;
        };
        let tex = decode(&rest[body_start..body_start + end]);
        let whole = &rest[i..body_start + end + close.len()];
        match math_svg_element(&tex, display) {
            Some(svg) => {
                count.baked += 1;
                if display {
                    out.push_str(&format!("<div class=\"math-display\">{svg}</div>"));
                } else {
                    out.push_str(&format!("<span class=\"math-inline\">{svg}</span>"));
                }
            }
            None => {
                count.failed += 1;
                out.push_str(whole);
            }
        }
        rest = &rest[body_start + end + close.len()..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bakes_inline_and_display_math_to_svg() {
        let md = "글 $a^2 < b$ 끝\n\n$$\n\\frac{1}{x}\n$$\n\n틀린 $\\frac{$ 그대로\n";
        let html = crate::html::body_html(md);
        assert!(html.contains("language-math math-inline") && html.contains("language-math math-display"), "{html}");
        let (out, n) = bake_html(&html, MathMode::Image);
        assert_eq!(n, BakeCount { baked: 2, failed: 1 }, "{out}");
        assert!(out.contains("<span class=\"math-inline\"><svg role=\"img\" aria-label=\"a^2 &lt; b\""), "{out}");
        assert!(out.contains("<div class=\"math-display\"><svg"), "{out}");
        assert!(out.contains("vertical-align:-"), "문장 속은 베이스라인");
        assert!(out.contains("language-math math-inline\">\\frac{</code>"), "못 구운 것은 원문");
        // svg 태그마다 width/height 는 한 번씩
        for tag in out.split("<svg").skip(1) {
            let head = &tag[..tag.find('>').unwrap()];
            assert_eq!(head.matches(" width=").count(), 1, "{head}");
            assert_eq!(head.matches(" height=").count(), 1, "{head}");
        }
        let (tex, n) = bake_html(&html, MathMode::Tex);
        assert_eq!((tex, n), (html, BakeCount::default()));
    }
}
