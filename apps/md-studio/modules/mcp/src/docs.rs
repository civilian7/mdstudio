//! 도구가 쓰는 순수 규칙: 찾기, 제목 앵커(slug), 링크 검사, 절 끝 자리.

use std::path::Path;

use md_studio_ai::textpos;
use serde_json::{Value, json};

/// GitHub 꼴 제목 앵커: 소문자, 글자·숫자·`-`·`_` 만 남기고 공백은 `-`.
pub fn slug(title: &str) -> String {
    title
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { Some(c) } else if c.is_whitespace() { Some('-') } else { None })
        .collect()
}

/// 찾기: 글자 그대로(대소문자 `case`), 줄 번호(1부터)·칸(코드 포인트 1부터)·그 줄 글(200자까지). 최대 `limit` 건.
pub fn search(text: &str, query: &str, case: bool, limit: usize) -> Vec<Value> {
    if query.is_empty() {
        return Vec::new();
    }
    let (hay, needle) = if case { (text.to_string(), query.to_string()) } else { (text.to_lowercase(), query.to_lowercase()) };
    // 소문자로 바꾸면 바이트 길이가 바뀌는 글자가 있으면 원문 자리와 어긋난다 → 그때는 대소문자 구분으로
    let (hay, needle) = if hay.len() == text.len() { (hay, needle) } else { (text.to_string(), query.to_string()) };
    let mut out = Vec::new();
    for (at, _) in hay.match_indices(needle.as_str()) {
        let lc = textpos::byte_to_linecol(text, at);
        let line_text = text.lines().nth(lc.line - 1).unwrap_or("");
        out.push(json!({ "line": lc.line, "column": lc.column, "text": line_text.chars().take(200).collect::<String>() }));
        if out.len() >= limit {
            break;
        }
    }
    out
}

/// 링크·그림 검사(네트워크 없음): `#앵커` 는 제목에 있는지, 상대 경로는 문서 폴더 기준 파일이 있는지. `http(s)`·`mailto` 는 세기만.
pub fn check_links(text: &str, doc_path: Option<&Path>) -> Result<Value, String> {
    let nodes = md_studio_scripts::ast::nodes(text, &["link".into(), "image".into(), "definition".into()])?;
    let slugs: Vec<String> = md_studio_scripts::ast::outline(text)?.iter().filter_map(|h| h["title"].as_str().map(slug)).collect();
    let dir = doc_path.and_then(Path::parent);
    let (mut problems, mut external, mut checked) = (Vec::new(), 0usize, 0usize);
    for n in nodes {
        let url = n["url"].as_str().unwrap_or("").trim().to_string();
        let line = n["position"]["start"]["line"].as_u64().unwrap_or(0);
        let lower = url.to_ascii_lowercase();
        if url.is_empty() {
            problems.push(json!({ "line": line, "url": url, "reason": "empty url" }));
        } else if let Some(anchor) = url.strip_prefix('#') {
            checked += 1;
            if !slugs.iter().any(|s| s == &slug(&percent_decode(anchor))) {
                problems.push(json!({ "line": line, "url": url, "reason": "no heading with this anchor" }));
            }
        } else if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:") || lower.contains("://") {
            external += 1;
        } else {
            checked += 1;
            let rel = percent_decode(url.split(['#', '?']).next().unwrap_or(""));
            // 절대 경로·드라이브·UNC(`\\\\서버\\공유`)는 디스크를 보지 않는다: 허락 없이 도는 읽기 도구가 문서 속 링크만으로 바깥 서버에
            // 접속하게 된다(SMB 인증이 새어 나간다). 문서 폴더 아래의 상대 경로만 확인한다
            let p = std::path::Path::new(&rel);
            if p.is_absolute() || p.has_root() || rel.starts_with("\\\\") || rel.starts_with("//") || rel.as_bytes().get(1) == Some(&b':') {
                checked -= 1;
                external += 1;
                continue;
            }
            match dir {
                None => problems.push(json!({ "line": line, "url": url, "reason": "document is not saved; relative path cannot be checked" })),
                Some(d) => {
                    if !d.join(&rel).exists() {
                        problems.push(json!({ "line": line, "url": url, "reason": "file not found" }));
                    }
                }
            }
        }
    }
    Ok(json!({ "checked": checked, "external_not_checked": external, "problems": problems }))
}

/// `%20` 꼴 풀기(틀린 꼴은 그대로).
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && s.is_char_boundary(i + 3)
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

/// 제목 `heading`(대소문자 무시, 앞뒤 공백 무시) 절의 끝 바이트(다음 같은·높은 제목 앞, 없으면 문서 끝). 못 찾으면 `None`.
pub fn section_end(text: &str, heading: &str) -> Option<usize> {
    let hs = md_studio_scripts::ast::outline(text).ok()?;
    let want = heading.trim().to_lowercase();
    let ix = hs.iter().position(|h| h["title"].as_str().is_some_and(|t| t.trim().to_lowercase() == want))?;
    let level = hs[ix]["level"].as_u64()?;
    let next = hs[ix + 1..].iter().find(|h| h["level"].as_u64().is_some_and(|l| l <= level));
    match next.and_then(|h| h["line"].as_u64()) {
        Some(line) => textpos::linecol_to_byte(text, textpos::LineCol { line: line as usize, column: 1 }),
        None => Some(text.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_and_search() {
        assert_eq!(slug("빠른 시작!"), "빠른-시작");
        assert_eq!(slug("API v2.0 (Beta)"), "api-v20-beta");
        let t = "첫 줄 Alpha\n둘째 alpha 줄\n";
        let r = search(t, "alpha", false, 10);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0]["line"], 1);
        assert_eq!(r[0]["column"], 5);
        assert_eq!(search(t, "alpha", true, 10).len(), 1);
        assert_eq!(search(t, "alpha", false, 1).len(), 1);
        assert!(search(t, "", false, 10).is_empty());
    }

    #[test]
    fn links_are_checked_without_network() {
        let dir = std::env::temp_dir().join(format!("mdmcp-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("img")).unwrap();
        std::fs::write(dir.join("img").join("a b.png"), b"x").unwrap();
        let doc = dir.join("doc.md");
        let text = "# 빠른 시작\n\n[ok](#빠른-시작) [bad](#없음) ![i](img/a%20b.png) ![x](img/none.png) [w](https://example.com)\n";
        let r = check_links(text, Some(&doc)).unwrap();
        assert_eq!(r["external_not_checked"], 1);
        assert_eq!(r["checked"], 4);
        let p = r["problems"].as_array().unwrap();
        assert_eq!(p.len(), 2, "{p:?}");
        assert!(p.iter().any(|x| x["url"] == "#없음") && p.iter().any(|x| x["url"] == "img/none.png"));
        let unsaved = check_links("![x](a.png)", None).unwrap();
        assert_eq!(unsaved["problems"].as_array().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn section_end_stops_at_same_or_higher_heading() {
        let t = "# A\n가\n## B\n나\n### C\n다\n## D\n라\n";
        assert_eq!(section_end(t, "b"), Some(t.find("## D").unwrap()));
        assert_eq!(section_end(t, "D"), Some(t.len()));
        assert_eq!(section_end(t, "A"), Some(t.len()));
        assert_eq!(section_end(t, "없음"), None);
    }
}
