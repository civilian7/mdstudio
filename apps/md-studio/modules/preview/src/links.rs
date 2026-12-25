//! 미리보기 안 링크 누르기 갈래(묶음 N, 원본 `LinkScan` 의 미리보기 쪽).
//!
//! 편집기 Ctrl+클릭(`md_studio_nav::resolve::Clicked`)과 같은 갈래로 나눈다. 위키링크는 포크가 `lumi-wiki:<대상>` 주소로 준다.

use md_studio_nav::resolve::Clicked;

/// 포크 위키링크 주소 앞머리(`gpui_kit` 의 `WIKI_SCHEME` 과 같은 글자).
pub const WIKI_SCHEME: &str = "lumi-wiki:";

fn is_image(name: &str) -> bool {
    let n = name.split(['#', '?']).next().unwrap_or(name).to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp", ".svg", ".ico", ".avif"].iter().any(|e| n.ends_with(e))
}

fn is_doc(name: &str) -> bool {
    let n = name.split(['#', '?']).next().unwrap_or(name).to_ascii_lowercase();
    n.ends_with(".md") || n.ends_with(".markdown") || n.ends_with(".txt")
}

/// 퍼센트 인코딩(`%20` 등) 풀기 — 링크 주소에 적힌 한글·공백. 깨진 꼴이면 그대로.
pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() && s.is_char_boundary(i + 1) && s.is_char_boundary(i + 3) {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

/// 미리보기 링크 주소 → 할 일. `None` 이면 열지 않는다(스크립트·파일 스킴 등).
pub fn classify(href: &str) -> Option<Clicked> {
    let h = href.trim();
    if h.is_empty() || h.chars().any(char::is_control) {
        return None;
    }
    if let Some(target) = h.strip_prefix(WIKI_SCHEME) {
        let t = target.trim();
        if t.is_empty() {
            return None;
        }
        if let Some(a) = t.strip_prefix('#') {
            return Some(Clicked::Anchor(a.to_string()));
        }
        return Some(if is_image(t) { Clicked::File(t.to_string()) } else { Clicked::Doc { target: t.to_string(), wiki: true } });
    }
    if let Some(a) = h.strip_prefix('#') {
        return Some(Clicked::Anchor(percent_decode(a)));
    }
    let lower = h.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:") {
        return (!h.chars().any(char::is_whitespace)).then(|| Clicked::Url(h.to_string()));
    }
    // 그 밖 스킴(`file:`·`javascript:` 등)은 열지 않는다. 윈도 드라이브(`C:`)도 상대 경로가 아니다.
    if let Some((scheme, _)) = h.split_once(':') {
        if !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
            return None;
        }
    }
    let path = percent_decode(h);
    Some(if is_doc(&path) { Clicked::Doc { target: path, wiki: false } } else { Clicked::File(path) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds() {
        assert_eq!(classify("lumi-wiki:회의록#안건"), Some(Clicked::Doc { target: "회의록#안건".into(), wiki: true }));
        assert_eq!(classify("lumi-wiki:#절"), Some(Clicked::Anchor("절".into())));
        assert_eq!(classify("lumi-wiki:그림.png"), Some(Clicked::File("그림.png".into())));
        assert_eq!(classify("다른%20문서.md#제목"), Some(Clicked::Doc { target: "다른 문서.md#제목".into(), wiki: false }));
        assert_eq!(classify("sub/a.pdf"), Some(Clicked::File("sub/a.pdf".into())));
        assert_eq!(classify("https://a.b"), Some(Clicked::Url("https://a.b".into())));
        assert_eq!(classify("#%EC%A0%9C%EB%AA%A9"), Some(Clicked::Anchor("제목".into())));
        assert_eq!(classify("javascript:alert(1)"), None);
        assert_eq!(classify("file:///c:/x"), None);
        assert_eq!(classify("C:/x.md"), None);
    }
}
