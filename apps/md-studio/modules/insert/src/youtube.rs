//! 유튜브 주소를 붙여넣으면 **썸네일을 건 링크**로 바꾼다. 원본 `LumiMD.Plugin.Youtube`.
//!
//! 원본 규칙:
//! - 새 문법을 만들지 않는다: `[![유튜브 영상](https://img.youtube.com/vi/<ID>/hqdefault.jpg)](https://youtu.be/<ID>)` —
//!   깃허브·옵시디언 어디서나 그림과 링크로 보인다.
//! - **망 접속을 하지 않는다**(제목을 묻지 않는다) — 대체 글은 고정.
//! - 주소 **하나만**(공백·줄바꿈이 섞이면 아님), 호스트가 유튜브여야 한다(`youtube`가 글 속에 있는 것만으로는 안 됨).
//!   `youtu.be/ID` · `watch?v=ID` · `/shorts/ID` · `/embed/ID` · `/live/ID` · `/v/ID`, 앞에 `www.`·`m.`·`music.`.
//!   `?si=`·`&t=` 꼬리는 무시. 번호는 11자(영숫자·`_`·`-`).
//! - `hqdefault`를 쓴다(`maxresdefault`는 없는 영상이 있어 깨진 그림이 된다).

const ID_LEN: usize = 11;

fn id_at(url: &str, from: usize) -> Option<String> {
    let s = url.get(from..)?;
    let id: String = s.chars().take(ID_LEN).collect();
    (id.chars().count() == ID_LEN && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')).then_some(id)
}

/// 유튜브 주소에서 영상 번호를 뗀다. 아니면 `None`.
pub fn video_id(url: &str) -> Option<String> {
    let url = url.trim();
    if url.is_empty() || url.contains([' ', '\n', '\r', '\t']) {
        return None;
    }
    let lower = url.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return None;
    }
    let rest_at = lower.find("//")? + 2;
    let rest = &lower[rest_at..];
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let mut host = &rest[..host_end];
    for p in ["www.", "m.", "music."] {
        if let Some(h) = host.strip_prefix(p) {
            host = h;
            break;
        }
    }
    if host == "youtu.be" {
        return id_at(url, rest_at + host_end + 1);
    }
    if host != "youtube.com" && host != "youtube-nocookie.com" {
        return None;
    }
    if let Some(v) = lower.find("v=")
        && let Some(id) = id_at(url, v + 2)
    {
        return Some(id);
    }
    for key in ["/shorts/", "/embed/", "/live/", "/v/"] {
        if let Some(at) = lower.find(key)
            && let Some(id) = id_at(url, at + key.len())
        {
            return Some(id);
        }
    }
    None
}

/// 썸네일 링크 마크다운(대체 글은 부르는 쪽 언어).
pub fn thumbnail_link(id: &str, alt: &str) -> String {
    format!("[![{alt}](https://img.youtube.com/vi/{id}/hqdefault.jpg)](https://youtu.be/{id})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids() {
        let id = Some("dQw4w9WgXcQ".to_string());
        assert_eq!(video_id("https://youtu.be/dQw4w9WgXcQ?si=abc"), id);
        assert_eq!(video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=10"), id);
        assert_eq!(video_id("https://m.youtube.com/shorts/dQw4w9WgXcQ"), id);
        assert_eq!(video_id("https://music.youtube.com/watch?v=dQw4w9WgXcQ"), id);
        assert_eq!(video_id("https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ"), id);
        assert_eq!(video_id("https://example.com/youtube.com/watch?v=dQw4w9WgXcQ"), None, "호스트가 아님");
        assert_eq!(video_id("보세요 https://youtu.be/dQw4w9WgXcQ"), None, "주소 하나만");
        assert_eq!(video_id("https://youtu.be/short"), None);
        assert_eq!(
            thumbnail_link("dQw4w9WgXcQ", "유튜브 영상"),
            "[![유튜브 영상](https://img.youtube.com/vi/dQw4w9WgXcQ/hqdefault.jpg)](https://youtu.be/dQw4w9WgXcQ)"
        );
    }
}
