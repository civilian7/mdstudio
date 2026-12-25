//! 파일로 저장하는 HTML — 원본 「HTML 로 내보내기」: **다른 파일 없이 열리는 HTML 파일 하나**(스타일·그림을 안에 담는다).
//!
//! 본문은 markdown-rs(`to_html_with_options`, 미리보기와 같은 파서·구문 설정)가 만든다. 원본은 웹 페이지가 그린
//! 결과(markdown-it)를 받아 `<style>`(`FILE_CSS`)을 씌웠다 — 스타일 표는 원본 `exportHtml.ts` `FILE_CSS` 그대로다.
//!
//! - 원시 HTML 은 살리되 GFM 태그 거르기(`<script>`·`<style>`·`<iframe>` 등 9종 무력화)를 켠다. `javascript:` 같은
//!   위험한 주소는 markdown-rs 가 지운다(`allow_dangerous_protocol = false`). 그 결과를 다시 허용 목록으로 거른다
//!   (`crate::sanitize` — `on*` 속성·위험 태그·`http`/`https`/`mailto`/상대/`#`/래스터 `data:` 밖 주소 제거, docs/93 M2).
//! - 문서 폴더 안 로컬 그림은 `data:` 주소로 담는다(파일 하나로 열리게). 폴더 밖·네트워크 그림은 그대로 둔다.
//! - 수식(9차 G): 기본은 RaTeX 로 조판한 **인라인 SVG**(`crate::math_bake`, 원본 `MdBakeHtmlMath`). 설정이 원문 TeX 면
//!   `<code class="language-math">` 안에 원문이 남는다(조판하지 못한 수식도).

use std::path::Path;

use base64::Engine as _;
use markdown::{CompileOptions, Options};

use crate::ast;

/// 원본 `exportHtml.ts` `FILE_CSS`(다이어그램·하이라이트 갈래 제외) + 수식 원문 모양.
pub const FILE_CSS: &str = "\
body{margin:0 auto;padding:2em 1em;max-width:46em;\
font-family:'맑은 고딕','Malgun Gothic',system-ui,sans-serif;line-height:1.7;color:#1f1f1f;}\n\
img{max-width:100%;height:auto;}\n\
svg{max-width:100%;height:auto;}\n\
h1{font-size:2em;} h2{font-size:1.5em;} h3{font-size:1.25em;} h4{font-size:1.1em;}\n\
ul,ol{margin:6px 0;padding-left:22px;} li{margin:2px 0;}\n\
li>input[type=checkbox]{margin-right:6px;}\n\
blockquote{margin:8px 0;padding:2px 0 2px 14px;border-left:3px solid #c8c8c8;color:#555;}\n\
code{font-family:Consolas,'D2Coding ligature','D2Coding',monospace;background:#f2f2f2;padding:1px 4px;border-radius:3px;}\n\
pre{background:#f7f7f7;padding:10px 12px;overflow-x:auto;}\n\
pre code{background:none;padding:0;}\n\
table{border-collapse:collapse;margin:10px 0;}\n\
th,td{border:1px solid #c8c8c8;padding:6px 10px;}\n\
th{background:#f2f2f2;text-align:left;}\n\
hr{border:none;border-top:1px solid #c8c8c8;margin:16px 0;}\n\
a{color:#1a6fc4;}\n\
code.math-inline,code.math-display{background:none;font-style:italic;}\n\
div.math-display{margin:10px 0;text-align:center;overflow-x:auto;}\n";

/// HTML 내보내기 설정.
#[derive(Clone, Debug, Default)]
pub struct HtmlOptions {
    /// `<title>` — 비면 문서 제목(앞맺음 `title:` → 첫 제목).
    pub title: String,
    /// `<html lang>`·상자 기본 제목의 언어 — 앱은 화면 언어(`ko`·`en`)를 넘긴다. 문서 앞맺음에 `lang:` 이 있으면 그쪽이 이기고, 둘 다
    /// 비면 `ko`([`document_lang`]).
    pub lang: String,
    /// 상대 경로 그림을 찾을 문서 폴더(저장하지 않은 문서면 `None` — 그림을 담지 못한다).
    pub doc_dir: Option<std::path::PathBuf>,
    /// 로컬 그림을 `data:` 로 담는다.
    pub embed_images: bool,
    /// 수식을 SVG 로 구울지 원문으로 둘지(9차 G).
    pub math: crate::math_bake::MathMode,
}

/// 내보낸 결과와 알릴 거리.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HtmlResult {
    pub html: String,
    /// `data:` 로 담은 그림 수.
    pub embedded: usize,
    /// 담지 못한 로컬 그림(없거나 너무 크거나 형식을 모름) 수. 네트워크 그림은 세지 않는다.
    pub missing: usize,
    /// 그림으로 구운 수식·조판하지 못해 원문으로 둔 수식 수.
    pub math: crate::math_bake::BakeCount,
}

/// 한 그림의 상한 — 넘으면 담지 않고 원래 주소를 둔다(파일 하나가 수백 MB 가 되지 않게).
pub const MAX_EMBED_BYTES: u64 = 20 * 1024 * 1024;

fn compile_options() -> Options {
    let mut parse = ast::parse_options();
    // `~x~` 는 아래첨자(`html_ext`) — 취소선은 `~~` 만(미리보기와 같다)
    parse.gfm_strikethrough_single_tilde = false;
    Options {
        parse,
        compile: CompileOptions {
            allow_dangerous_html: true,
            allow_dangerous_protocol: false,
            gfm_tagfilter: true,
            ..CompileOptions::gfm()
        },
    }
}

/// 본문 HTML 조각(껍데기 없이).
pub fn body_html(md: &str) -> String {
    body_html_lang(md, true)
}

/// 본문 HTML 조각 — 확장 문법(`:::` 상자·알림·형광펜·첨자·이모지·약어·태그, `html_ext`)을 입힌다. `ko` = 상자 기본 제목을 한국어로.
pub fn body_html_lang(md: &str, ko: bool) -> String {
    let prepared = crate::html_ext::prepare(md, ko);
    match md_studio_preview::safe::to_html(&prepared, &compile_options()) {
        // 문서의 원시 HTML 이 섞인 결과 — 허용 목록으로 거른다(docs/93 M2). 수식·다이어그램·그림 굽기는 이 뒤에.
        Some(h) => crate::sanitize::clean(&crate::html_ext::finish(&h, &crate::html_ext::abbr_defs(md), ko)),
        None => format!("<pre>{}</pre>", ast::escape_html(md)),
    }
}

/// 문서 앞맺음(YAML)의 `lang:` 값(따옴표 벗김) — 언어 꼬리표 꼴(`ko`·`en-US`)일 때만. 없거나 이상한 값이면 `None`.
pub fn document_lang(md: &str) -> Option<String> {
    let rest = md.trim_start_matches('\u{feff}').strip_prefix("---")?;
    let rest = rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix('\n'))?;
    for line in rest.lines() {
        let line = line.trim_end();
        if line == "---" || line == "..." {
            break;
        }
        if let Some(v) = line.strip_prefix("lang:") {
            let v = v.trim().trim_matches(['"', '\'']).trim();
            let ok = !v.is_empty()
                && v.len() <= 35
                && v.starts_with(|c: char| c.is_ascii_alphabetic())
                && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
            return ok.then(|| v.to_string());
        }
    }
    None
}

/// 파일 하나로 열리는 온전한 HTML 문서.
pub fn file_html(md: &str, opts: &HtmlOptions) -> HtmlResult {
    // 언어: 문서 앞맺음 `lang:` → 넘겨받은 값(화면 언어) → `ko`. 영어 화면에서 내보내면 `<html lang="en">`·영어 상자 제목이 나온다
    let front = document_lang(md);
    let lang = front.as_deref().unwrap_or(if opts.lang.trim().is_empty() { "ko" } else { opts.lang.trim() });
    let (mut body, math) = crate::math_bake::bake_html(&body_html_lang(md, lang.starts_with("ko")), opts.math);
    body = mark_box_blocks(&bake_diagrams(&body));
    let (mut embedded, mut missing) = (0, 0);
    if opts.embed_images {
        (body, embedded, missing) = embed_images(&body, opts.doc_dir.as_deref());
    }
    let title = if opts.title.trim().is_empty() {
        ast::document_title(&ast::parse(md), "")
    } else {
        opts.title.trim().to_string()
    };
    let html = format!(
        "<!doctype html>\n<html lang=\"{lang}\">\n<head>\n<meta charset=\"UTF-8\">\n\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n\
<title>{title}</title>\n<style>{FILE_CSS}{ext_css}</style>\n</head>\n<body>\n{body}\n</body>\n</html>\n",
        lang = ast::escape_html(lang),
        title = ast::escape_html(&title),
        ext_css = crate::html_ext::ext_css(),
    );
    HtmlResult { html, embedded, missing, math }

}

/// 괘선 문자(U+2500~U+257F)가 든 코드 블록에 `class="boxtext"` 를 단다 — 줄 높이를 글꼴의 타고난 높이로 두어 세로선이 줄 사이에서
/// 이어지게 하고, 한글이 두 칸인 D2Coding 을 먼저 쓰게 한다(`html_ext::ext_css`, 2026-11-10).
pub fn mark_box_blocks(html: &str) -> String {
    const OPEN: &str = "<pre><code";
    const CLOSE: &str = "</code></pre>";
    if !html.contains(OPEN) || !html.chars().any(|c| ('\u{2500}'..='\u{257F}').contains(&c)) {
        return html.to_string();
    }
    let mut out = String::with_capacity(html.len() + 64);
    let mut rest = html;
    while let Some(a) = rest.find(OPEN) {
        let end = rest[a..].find(CLOSE).map_or(rest.len(), |e| a + e + CLOSE.len());
        out.push_str(&rest[..a]);
        if rest[a..end].chars().any(|c| ('\u{2500}'..='\u{257F}').contains(&c)) {
            out.push_str("<pre class=\"boxtext\">");
            out.push_str(&rest[a + "<pre>".len()..end]);
        } else {
            out.push_str(&rest[a..end]);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// 다이어그램 코드 블록(`<pre><code class="language-mermaid">` · dot·graphviz·gv)을 구운 그림(`data:` PNG)으로 바꾼다(2026-11-10 —
/// 파일로 내보낸 HTML 은 스크립트가 없어 원문만 보였다). 굽지 못한 블록은 그대로 둔다.
pub fn bake_diagrams(html: &str) -> String {
    use base64::Engine as _;
    const OPEN: &str = "<pre><code class=\"language-";
    if !html.contains(OPEN) {
        return html.to_string();
    }
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(a) = rest.find(OPEN) {
        let after = &rest[a + OPEN.len()..];
        let baked = (|| {
            let q = after.find('"')?;
            let kind = md_studio_render::diagram_kind(&after[..q])?;
            let body_at = after[q..].find('>')? + q + 1;
            let end = after[body_at..].find("</code></pre>")? + body_at;
            let source = after[body_at..end].replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
            let pic = md_studio_render::diagram_png(kind, &source, &md_studio_render::DiagramOptions::default()).ok()?;
            let img = format!(
                "<p class=\"diagram\"><img alt=\"diagram\" width=\"{:.0}\" height=\"{:.0}\" style=\"max-width:100%;height:auto\" src=\"data:image/png;base64,{}\"></p>",
                pic.width,
                pic.height,
                base64::engine::general_purpose::STANDARD.encode(&pic.png)
            );
            Some((img, end + "</code></pre>".len()))
        })();
        match baked {
            Some((img, used)) => {
                out.push_str(&rest[..a]);
                out.push_str(&img);
                rest = &after[used..];
            }
            None => {
                out.push_str(&rest[..a + OPEN.len()]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// `<img … src="…">` 의 로컬 주소를 `data:` 로 바꾼다. 원시 HTML 의 `<img>` 도 같은 규칙.
/// 돌려주는 것: (새 HTML, 담은 수, 못 담은 로컬 그림 수).
pub fn embed_images(html: &str, dir: Option<&Path>) -> (String, usize, usize) {
    let mut out = String::with_capacity(html.len());
    let (mut embedded, mut missing) = (0, 0);
    let mut rest = html;
    while let Some(at) = find_ci(rest, "<img") {
        let (head, tail) = rest.split_at(at);
        out.push_str(head);
        let end = tail.find('>').map(|e| e + 1).unwrap_or(tail.len());
        let tag = &tail[..end];
        out.push_str(&rewrite_img_tag(tag, dir, &mut embedded, &mut missing));
        rest = &tail[end..];
    }
    out.push_str(rest);
    (out, embedded, missing)
}

fn find_ci(hay: &str, needle: &str) -> Option<usize> {
    let lower = hay.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find(needle) {
        let at = from + i;
        // `<imgx` 같은 다른 태그가 아니라 `<img` 뒤에 공백·`/`·`>` 가 와야 한다
        match lower.as_bytes().get(at + needle.len()) {
            Some(b' ' | b'\t' | b'\n' | b'\r' | b'/' | b'>') => return Some(at),
            _ => from = at + needle.len(),
        }
    }
    None
}

fn rewrite_img_tag(tag: &str, dir: Option<&Path>, embedded: &mut usize, missing: &mut usize) -> String {
    let lower = tag.to_ascii_lowercase();
    let Some(src_at) = lower.find("src=") else { return tag.to_string() };
    let value_start = src_at + 4;
    let bytes = tag.as_bytes();
    let (vs, ve) = match bytes.get(value_start) {
        Some(q @ (b'"' | b'\'')) => {
            let close = tag[value_start + 1..].find(*q as char).map(|i| value_start + 1 + i).unwrap_or(tag.len());
            (value_start + 1, close)
        }
        _ => {
            let close = tag[value_start..].find([' ', '>', '/']).map(|i| value_start + i).unwrap_or(tag.len());
            (value_start, close)
        }
    };
    let url = decode_entities(&tag[vs..ve]);
    if url.starts_with("data:") || url.contains("://") {
        return tag.to_string();
    }
    let Some(path) = ast::local_image_path(&url, dir) else {
        if dir.is_none() && !url.is_empty() {
            *missing += 1;
        }
        return tag.to_string();
    };
    let data = match (ast::image_mime(&path), std::fs::metadata(&path)) {
        (Some(mime), Ok(meta)) if meta.is_file() && meta.len() <= MAX_EMBED_BYTES => {
            std::fs::read(&path).ok().map(|b| format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(b)))
        }
        _ => None,
    };
    match data {
        Some(uri) => {
            *embedded += 1;
            // 따옴표 없던 값도 그대로 잇는다: base64·data: 주소에는 공백·`>` 가 없다
            format!("{}{}{}", &tag[..vs], uri, &tag[ve..])
        }
        None => {
            *missing += 1;
            tag.to_string()
        }
    }
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">")
}
