//! 웹 페이지 → 본문 마크다운(「URL 로 열기」) — 원본 `LumiMD.WebArticle`.
//!
//! 원본은 Readability 식 점수를 직접 매겼다(메뉴·바닥글을 버리고 `article`/`main` 을 먼저, 없으면 문단 점수).
//! 여기는 Mozilla Readability 이식 크레이트 `dom_smoothie` 가 같은 일을 하고, 고른 본문 HTML 을 [`crate::html2md`]
//! 로 옮긴다. **순수 함수**다 — 네트워크는 앱이 `lumi-rest`(사설 IP 차단 NetGuard)로 받아 바이트만 넘긴다.

use dom_smoothie::{Config, Readability};

/// 추려 낸 기사.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebArticle {
    pub title: String,
    pub byline: Option<String>,
    /// 새 문서에 넣을 마크다운(제목 줄·원문 주소 줄 포함).
    pub markdown: String,
}

/// 받은 바이트를 글로 — `Content-Type` 의 charset → `<meta charset>` → UTF-8(BOM 포함) 차례.
pub fn decode(bytes: &[u8], content_type: Option<&str>) -> String {
    let from_header = content_type.and_then(charset_of);
    let from_meta = || {
        let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]).to_ascii_lowercase();
        let at = head.find("charset=")?;
        let rest = head[at + 8..].trim_start_matches(['"', '\'']);
        let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).unwrap_or(rest.len());
        Some(rest[..end].to_string())
    };
    let label = from_header.or_else(from_meta).unwrap_or_else(|| "utf-8".into());
    let enc = encoding_rs::Encoding::for_label(label.as_bytes()).unwrap_or(encoding_rs::UTF_8);
    let (text, _, _) = enc.decode(bytes);
    text.into_owned()
}

fn charset_of(content_type: &str) -> Option<String> {
    let lower = content_type.to_ascii_lowercase();
    let at = lower.find("charset=")?;
    Some(lower[at + 8..].trim_matches(['"', '\'', ' ']).split(';').next()?.trim().to_string())
}

/// 사용자가 준 주소에서 허용할 호스트 목록(`lumi-rest` NetGuard 항목). 그 호스트와, 흔한 리다이렉트(`a.com` ↔
/// `www.a.com`·`m.a.com`)를 위해 등록 도메인과 그 하위(`*.a.com`)까지. 2단 공개 접미사(`co.kr` 등)는 한 칸 더 본다.
/// `http://` 주소면 항목도 `http://` 로 적는다(그래야 평문이 허용된다). 주소가 틀리면 빈 목록.
/// ★ 문서·클립보드·AI 가 준 주소이므로 이 목록은 **`lumi_rest::NetGuard::parse_public`** 으로 읽는다 — `parse` 로 읽으면
/// IP 를 그대로 적은 항목(`http://127.0.0.1`)이 명시 허용이 되어 사설·루프백 주소에 닿는다(docs/93 M4).
pub fn allowed_hosts(url: &str) -> Vec<String> {
    let lower = url.trim().to_ascii_lowercase();
    let (scheme, rest) = if let Some(r) = lower.strip_prefix("https://") {
        ("", r)
    } else if let Some(r) = lower.strip_prefix("http://") {
        ("http://", r)
    } else {
        return Vec::new();
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') || authority.is_empty() {
        return Vec::new();
    }
    let host = authority.split(':').next().unwrap_or("").trim_end_matches('.');
    if host.is_empty() {
        return Vec::new();
    }
    let mut out = vec![format!("{scheme}{authority}")];
    let labels: Vec<&str> = host.split('.').collect();
    let is_ip = host.parse::<std::net::IpAddr>().is_ok();
    if !is_ip && labels.len() >= 2 {
        let two = labels[labels.len() - 2..].join(".");
        let second_level = ["co", "or", "go", "ac", "ne", "re", "pe", "com", "org", "net"];
        let base = if labels.len() >= 3 && second_level.contains(&labels[labels.len() - 2]) && labels[labels.len() - 1].len() == 2 {
            labels[labels.len() - 3..].join(".")
        } else {
            two
        };
        if base != host {
            out.push(format!("{scheme}{base}"));
        }
        out.push(format!("{scheme}*.{base}"));
    }
    out
}

/// 본문을 추린다. 본문을 찾지 못하면 `None`.
pub fn extract(html: &str, url: &str) -> Option<WebArticle> {
    let doc_url = (url.starts_with("http://") || url.starts_with("https://")).then_some(url);
    let mut r = Readability::new(html, doc_url, Some(Config::default())).ok()?;
    let article = r.parse().ok()?;
    let body = crate::html2md::html_to_markdown(&article.content);
    if body.trim().is_empty() {
        return None;
    }
    let title = article.title.trim().to_string();
    let mut md = String::new();
    if !title.is_empty() {
        md.push_str("# ");
        md.push_str(&title);
        md.push_str("\n\n");
    }
    if !url.is_empty() {
        md.push_str(&format!("> 원문: <{url}>\n\n"));
    }
    md.push_str(&body);
    md.push('\n');
    Some(WebArticle { title, byline: article.byline.filter(|b| !b.trim().is_empty()), markdown: md })
}

/// 깃허브·깃랩 **페이지** 주소를 원문 주소로(원본 `MdRawUrl`). 브라우저에서 복사한 `github.com/…/blob/…` 은 마크다운이 아니라
/// 거대한 HTML 페이지다. 아는 꼴만 바꾸고 모르는 주소는 (앞뒤 공백만 떼고) 그대로. 질의·닻은 원문 주소에서 뜻이 없어 뗀다.
/// - `github.com/소유자/저장소/blob/가지/경로…` → `raw.githubusercontent.com/소유자/저장소/가지/경로…`
/// - `…gitlab.com/…/-/blob/…` → `…/-/raw/…`(그룹이 겹칠 수 있어 자리를 세지 않고 표식을 찾는다)
pub fn raw_url(url: &str) -> String {
    let t = url.trim();
    let low = t.to_ascii_lowercase();
    let Some(tail) = ["https://", "http://"].iter().find(|p| low.starts_with(*p)).map(|p| &t[p.len()..]) else { return t.to_string() };
    let Some(at) = tail.find('/').filter(|&a| a > 0) else { return t.to_string() };
    let host = tail[..at].to_ascii_lowercase();
    let mut rest = &tail[at + 1..];
    if rest.is_empty() {
        return t.to_string();
    }
    if let Some(cut) = rest.find(['?', '#']) {
        rest = &rest[..cut];
    }
    let mut seg: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
    if host == "github.com" && seg.len() >= 5 && seg[2].eq_ignore_ascii_case("blob") {
        let mut out = format!("https://raw.githubusercontent.com/{}/{}", seg[0], seg[1]);
        for s in &seg[3..] {
            out.push('/');
            out.push_str(s);
        }
        return out;
    }
    if host.ends_with("gitlab.com") && seg.len() >= 3 {
        for i in 0..seg.len() - 2 {
            if seg[i] == "-" && seg[i + 1].eq_ignore_ascii_case("blob") {
                seg[i + 1] = "raw";
                return format!("https://{host}/{}", seg.join("/"));
            }
        }
    }
    t.to_string()
}

/// 클립보드 글이 웹 주소 **한 줄**이면 그것(원본 `ClipboardUrl` — 여러 줄·공백이 든 글은 받지 않는다).
pub fn clipboard_url(text: &str) -> Option<String> {
    let t = text.trim();
    let low = t.to_ascii_lowercase();
    ((low.starts_with("http://") || low.starts_with("https://")) && !t.contains(['\r', '\n', ' ', '\t'])).then(|| t.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn raw_and_clipboard_urls() {
        use super::{clipboard_url, raw_url};
        assert_eq!(raw_url(" https://github.com/o/r/blob/main/docs/a.md?plain=1#L3 "), "https://raw.githubusercontent.com/o/r/main/docs/a.md");
        assert_eq!(raw_url("https://gitlab.com/g/sub/p/-/blob/main/a.md"), "https://gitlab.com/g/sub/p/-/raw/main/a.md");
        assert_eq!(raw_url("https://github.com/o/r"), "https://github.com/o/r");
        assert_eq!(raw_url("https://example.com/a?b#c"), "https://example.com/a?b#c");
        assert_eq!(clipboard_url(" https://a.b/c \n"), Some("https://a.b/c".into()));
        assert_eq!(clipboard_url("보세요 https://a.b"), None);
        assert_eq!(clipboard_url("https://a.b\nhttps://c.d"), None);
        assert_eq!(clipboard_url("file:///c:/x"), None);
    }

    use super::*;

    #[test]
    fn allowed_hosts_cover_common_redirects() {
        assert_eq!(allowed_hosts("https://www.example.com/a?b"), vec!["www.example.com", "example.com", "*.example.com"]);
        assert_eq!(allowed_hosts("https://example.com"), vec!["example.com", "*.example.com"]);
        assert_eq!(allowed_hosts("http://blog.naver.co.kr/x"), vec!["http://blog.naver.co.kr", "http://naver.co.kr", "http://*.naver.co.kr"]);
        assert_eq!(allowed_hosts("https://1.2.3.4:8443/x"), vec!["1.2.3.4:8443"]);
        assert!(allowed_hosts("ftp://a.b").is_empty());
        assert!(allowed_hosts("https://user@a.b").is_empty());
        // NetGuard 가 받아들이는 꼴이어야 한다(호스트·접미사 규칙은 lumi-rest 쪽 시험)
    }

    #[test]
    fn decodes_by_header_then_meta() {
        let (euc, _, _) = encoding_rs::EUC_KR.encode("<p>한글</p>");
        assert!(decode(&euc, Some("text/html; charset=EUC-KR")).contains("한글"));
        let mut meta = b"<meta charset=\"euc-kr\">".to_vec();
        meta.extend_from_slice(&euc);
        assert!(decode(&meta, None).contains("한글"));
        assert!(decode("<p>한글</p>".as_bytes(), None).contains("한글"));
    }

    #[test]
    fn keeps_the_article_and_drops_navigation() {
        let para = "이 문단은 본문입니다. 충분히 길어야 점수가 오릅니다, 쉼표도 있고, 문장도 여럿입니다. ".repeat(6);
        let html = format!(
            "<html><head><title>기사 제목</title></head><body>\
             <nav><ul><li><a href=\"/a\">메뉴하나</a></li><li><a href=\"/b\">메뉴둘</a></li></ul></nav>\
             <article><h1>기사 제목</h1><p>{para}</p><p>{para}</p><p><b>강조</b> 끝.</p></article>\
             <footer>저작권 바닥글</footer></body></html>"
        );
        let a = extract(&html, "https://example.com/post").expect("본문");
        assert_eq!(a.title, "기사 제목");
        assert!(a.markdown.starts_with("# 기사 제목"), "{}", a.markdown);
        assert!(a.markdown.contains("<https://example.com/post>"));
        assert!(a.markdown.contains("이 문단은 본문입니다"));
        assert!(a.markdown.contains("**강조**"));
        assert!(!a.markdown.contains("메뉴하나"), "{}", a.markdown);
        assert!(!a.markdown.contains("저작권 바닥글"), "{}", a.markdown);
    }
}
