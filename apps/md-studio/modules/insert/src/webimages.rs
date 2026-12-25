//! 본문 속 **웹 그림**(http·https)을 찾고 바꾸는 순수 규칙. 원본 `LumiMD.WebImages`(사례 뭉치 `webimages.json`).
//!
//! 원본 규칙:
//! - **찾기와 바꾸기가 같은 훑개**를 쓴다(목록에는 있는데 못 바꾼 주소가 생기지 않게).
//! - 그림 표기 `![…](주소)`·`![…](<주소>)`·HTML `<img src="주소">`. 한 줄에서는 꺾쇠 판 → 맨 판 → HTML 차례.
//! - 울타리 코드 블록·인라인 코드 안은 보지 않는다(예시이지 그림이 아니다). 닫는 울타리는 같은 글자로 같거나 더 길게.
//! - 맨 판의 주소 안 괄호는 한 겹만 받는다(위키백과 `A_(1).png`).
//! - HTML 주소는 실체(`&amp;`)를 풀어 넘긴다 — 내려받을 주소는 풀린 쪽.
//! - 받은 바이트는 **머리(매직)로** 그림인지 가른다 — 응답 형식만 믿지 않는다(로그인·오류 HTML 이 200 으로 온다).

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

/// 한 번에 받는 그림 수 상한(원본 `MD_WEB_IMAGE_MAX_COUNT`).
pub const MAX_COUNT: usize = 100;
/// 그림 하나 상한(MB).
pub const MAX_MB: usize = 20;
/// 한 번에 받는 합계 상한(MB).
pub const TOTAL_MB: usize = 200;

static ANGLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)!\[[^\]]*\]\(\s*<(https?://[^<>\r\n]+)>").unwrap());
static BARE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)!\[[^\]]*\]\(\s*(https?://(?:[^\s()<>]|\([^\s()<>]*\))+)").unwrap());
static HTML: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)<img\b[^>]*?\bsrc\s*=\s*(?:"(https?://[^"'\s]+)"|'(https?://[^"'\s]+)')"#).unwrap());
static ANY_ANGLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)!\[[^\]]*\]\(\s*<([^<>\r\n]+)>").unwrap());
static ANY_BARE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)!\[[^\]]*\]\(\s*((?:[^\s()<>]|\([^\s()<>]*\))+)").unwrap());
static ANY_HTML: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)<img\b[^>]*?\bsrc\s*=\s*(?:"([^"'\r\n]+)"|'([^"'\r\n]+)')"#).unwrap());

/// 인라인 코드를 같은 바이트 수의 공백으로 가린다(자리는 그대로). 짝 없는 백틱 묶음은 코드가 아니다.
fn mask_code_spans(line: &str) -> String {
    let b = line.as_bytes();
    let mut out = b.to_vec();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'`' {
            i += 1;
            continue;
        }
        let run = b[i..].iter().take_while(|&&c| c == b'`').count();
        let mut k = i + run;
        let mut close = None;
        while k < b.len() {
            if b[k] != b'`' {
                k += 1;
                continue;
            }
            let other = b[k..].iter().take_while(|&&c| c == b'`').count();
            if other == run {
                close = Some(k);
                break;
            }
            k += other;
        }
        let Some(c) = close else {
            i += run;
            continue;
        };
        for x in &mut out[i..c + run] {
            *x = b' ';
        }
        i = c + run;
    }
    // 가린 자리는 모두 ASCII 공백이고, 남은 바이트는 원래 UTF-8 이라 깨지지 않는다
    String::from_utf8(out).unwrap_or_else(|_| line.to_string())
}

/// 간단한 HTML 실체 풀기(`&amp;` `&lt;` `&gt;` `&quot;` `&#39;` `&#NN;` `&#xNN;`).
pub fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(p) = rest.find('&') {
        out.push_str(&rest[..p]);
        let tail = &rest[p..];
        // 바이트 수로 자르면 한글 글자 가운데를 끊어 panic 한다 — `;` 를 찾은 뒤 거리만 본다
        let Some(semi) = tail.find(';').filter(|&i| i <= 12) else {
            out.push('&');
            rest = &tail[1..];
            continue;
        };
        let name = &tail[1..semi];
        let ch = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if name.starts_with("#x") || name.starts_with("#X") => u32::from_str_radix(&name[2..], 16).ok().and_then(char::from_u32),
            _ if name.starts_with('#') => name[1..].parse::<u32>().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &tail[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn rewrite_line(line: &str, re: &Regex, decode: bool, resolve: &mut dyn FnMut(&str) -> Option<String>) -> String {
    let masked = mask_code_spans(line);
    let mut out = String::with_capacity(line.len());
    let mut at = 0;
    for caps in re.captures_iter(&masked) {
        let Some(g) = caps.get(1).or_else(|| caps.get(2)) else { continue };
        // 가린 줄에서 찾았으니 글자는 원래 줄에서 읽는다 — 자리는 같다
        let raw = &line[g.start()..g.end()];
        let url = if decode { decode_entities(raw) } else { raw.to_string() };
        let Some(new) = resolve(&url).filter(|n| !n.is_empty()) else { continue };
        out.push_str(&line[at..g.start()]);
        out.push_str(&new);
        at = g.end();
    }
    out.push_str(&line[at..]);
    out
}

/// 울타리 줄이면 그 글자와 길이(들여쓰기 세 칸까지).
fn fence_run(line: &str) -> Option<(u8, usize)> {
    let b = line.as_bytes();
    let indent = b.iter().take(4).take_while(|&&c| c == b' ').count();
    if indent > 3 {
        return None;
    }
    let c = *b.get(indent)?;
    if c != b'`' && c != b'~' {
        return None;
    }
    let run = b[indent..].iter().take_while(|&&x| x == c).count();
    (run >= 3).then_some((c, run))
}

fn rewrite_images(md: &str, pats: [&Regex; 3], resolve: &mut dyn FnMut(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(md.len());
    let mut fence: Option<(u8, usize)> = None;
    for piece in md.split_inclusive('\n') {
        let body_end = piece.len() - piece.ends_with('\n') as usize;
        let body_end = body_end - (piece[..body_end].ends_with('\r') as usize);
        let (line, tail) = piece.split_at(body_end);
        let run = fence_run(line);
        if let Some((fc, fl)) = fence {
            // 닫는 울타리는 같은 글자로 같거나 더 길게(안에 짧은 울타리를 적은 예시가 흔하다)
            if let Some((c, n)) = run
                && c == fc
                && n >= fl
                && line.trim().len() == n
            {
                fence = None;
            }
            out.push_str(line);
        } else if run.is_some() {
            fence = run;
            out.push_str(line);
        } else {
            let a = rewrite_line(line, pats[0], false, resolve);
            let b = rewrite_line(&a, pats[1], false, resolve);
            out.push_str(&rewrite_line(&b, pats[2], true, resolve));
        }
        out.push_str(tail);
    }
    out
}

/// 본문의 웹 그림 주소를 `resolve`가 준 값으로 바꾼다(`None`·빈 값이면 그대로).
pub fn rewrite_remote(md: &str, mut resolve: impl FnMut(&str) -> Option<String>) -> String {
    rewrite_images(md, [&ANGLE, &BARE, &HTML], &mut resolve)
}

/// 그림 주소를 웹·로컬 가리지 않고 바꾼다(같은 훑개).
pub fn rewrite_any(md: &str, mut resolve: impl FnMut(&str) -> Option<String>) -> String {
    rewrite_images(md, [&ANY_ANGLE, &ANY_BARE, &ANY_HTML], &mut resolve)
}

/// 본문의 웹 그림 주소를 차례대로, 겹치지 않게 모은다.
pub fn list_remote(md: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut list = Vec::new();
    rewrite_remote(md, |u| {
        if seen.insert(u.to_string()) {
            list.push(u.to_string());
        }
        None
    });
    list
}

/// 받은 바이트가 그림이면 확장자(`.png` …), 아니면 빈 문자열. `content_type`은 SVG·BMP 를 가를 때만 본다.
pub fn image_extension(content_type: &str, bytes: &[u8]) -> &'static str {
    if bytes.len() < 4 {
        return "";
    }
    let ct = content_type.to_ascii_lowercase();
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return ".png";
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return ".jpg";
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return ".gif";
    }
    if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        return ".webp";
    }
    if bytes.get(4..12) == Some(b"ftypavif") {
        return ".avif";
    }
    // BM 두 글자는 우연히도 맞는다 — 응답 형식이 그림이라고 할 때만
    if bytes.starts_with(b"BM") && ct.starts_with("image/") {
        return ".bmp";
    }
    if bytes.starts_with(&[0, 0, 1, 0]) {
        return ".ico";
    }
    // SVG 는 글자 — 머리 1KB 를 바이트 그대로 글자로(UTF-8 로 풀지 않는다)
    let head: String = bytes[..bytes.len().min(1024)].iter().map(|&b| (b as char).to_ascii_lowercase()).collect();
    let lead = head.trim_start_matches(['\u{ef}', '\u{bb}', '\u{bf}', ' ', '\t', '\r', '\n']);
    if head.contains("<svg") && (ct.contains("svg") || lead.starts_with("<?xml") || lead.starts_with("<svg")) {
        return ".svg";
    }
    ""
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entities_and_mask() {
        assert_eq!(decode_entities("a&amp;b&#39;&#x41;&zz;"), "a&b'A&zz;");
        let src = "x `![a](http://h/a.png)` y";
        assert_eq!(mask_code_spans(src), format!("x {} y", " ".repeat(src.len() - 4)));
        assert_eq!(mask_code_spans("`` a ` b"), "`` a ` b", "짝 없는 묶음은 그대로");
    }

    /// `&` 뒤 12바이트가 한글 글자 가운데에서 끝나도 panic 하지 않는다(docs/94 안정성 H1).
    #[test]
    fn entities_survive_hangul_after_ampersand() {
        // `&` 뒤 열한 바이트 + 3바이트 한글 → 12바이트째가 글자 가운데
        for pad in 0..16 {
            let s = format!("http://h/a.png?q={}&{}한글그림&amp;끝", "가".repeat(3), "x".repeat(pad));
            let want = s.replace("&amp;", "&");
            assert_eq!(decode_entities(&s), want, "pad {pad}");
        }
        assert_eq!(decode_entities("&한글한글한글;"), "&한글한글한글;", "모르는 이름은 그대로");
        assert_eq!(decode_entities("a&가"), "a&가");
        // 세미콜론이 멀면(12바이트 넘게) 실체가 아니다
        assert_eq!(decode_entities("&ampxxxxxxxxxxxx;"), "&ampxxxxxxxxxxxx;");
        // HTML 그림 주소로 들어와도 같다
        let found = list_remote(r#"<img src="https://h/그림&한글이름입니다.png?a=1&amp;b=2">"#);
        assert_eq!(found, vec!["https://h/그림&한글이름입니다.png?a=1&b=2".to_string()]);
    }
}
