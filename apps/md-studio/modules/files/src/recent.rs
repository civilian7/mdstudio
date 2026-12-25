//! 최근 파일 목록 규칙(원본 셸 `MRU`).
//!
//! - 맨 앞에 올리고, 같은 경로(윈도우는 대소문자 무시)는 하나만 남긴다. 20개까지.
//! - 메뉴에는 `1  이름  —  폴더` 꼴로 보인다(SQLStudio 와 같은 꼴). 긴 폴더는 가운데를 줄인다.

/// 최근 파일 수 상한.
pub const MAX_RECENT: usize = 20;
/// 메뉴에 보일 수.
pub const MENU_RECENT: usize = 10;

fn same_path(a: &str, b: &str) -> bool {
    if cfg!(windows) { a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase() } else { a == b }
}

/// 목록 맨 앞에 올린다.
pub fn push(list: &mut Vec<String>, path: &str) {
    list.retain(|p| !same_path(p, path));
    list.insert(0, path.to_string());
    list.truncate(MAX_RECENT);
}

/// 목록에서 뺀다(열리지 않는 파일).
pub fn remove(list: &mut Vec<String>, path: &str) {
    list.retain(|p| !same_path(p, path));
}

/// 경로 이름이 바뀌면 따라간다.
pub fn rename(list: &mut [String], old: &str, new: &str) {
    for p in list.iter_mut() {
        if same_path(p, old) {
            *p = new.to_string();
        }
    }
}

/// 가운데를 `…` 로 줄인다(글자 수 기준).
pub fn elide_middle(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max || max < 5 {
        return s.to_string();
    }
    let head = (max - 1) / 2;
    let tail = max - 1 - head;
    let start: String = s.chars().take(head).collect();
    let end: String = s.chars().skip(n - tail).collect();
    format!("{start}…{end}")
}

/// 메뉴 항목 이름: `번호  이름  —  폴더`(번호는 1..9, 0).
pub fn menu_label(index: usize, path: &str) -> String {
    let p = std::path::Path::new(path);
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string());
    let dir = p.parent().map(|d| elide_middle(&d.display().to_string(), 48)).unwrap_or_default();
    let n = (index + 1) % 10;
    if dir.is_empty() { format!("{n}  {name}") } else { format!("{n}  {name}  —  {dir}") }
}

/// 「URL 에서 열기」 기록 개수(원본 `MD_RECENT_MAX`).
pub const MAX_RECENT_URLS: usize = 8;

/// 연 주소를 기록 맨 앞에(원본 `AddRecentUrl`). ★경로와 달리 **다듬지 않는다** — 끝의 `/` 하나·쿼리 하나가 다른 문서일 수 있어
/// 글자 그대로 같은 것만 같다. 이미 맨 앞이면 그대로(`false` = 바뀐 것 없음, 저장하지 않아도 된다).
pub fn push_url(list: &mut Vec<String>, url: &str) -> bool {
    let url = url.trim();
    if url.is_empty() || list.first().is_some_and(|u| u == url) {
        return false;
    }
    list.retain(|u| u != url);
    list.insert(0, url.to_string());
    list.truncate(MAX_RECENT_URLS);
    true
}

/// 기록 중 친 글이 든 것(대소문자 무시, 차례 그대로). 빈 글이면 모두(원본 콤보 `AutoFilter`).
pub fn filter_urls<'a>(list: &'a [String], typed: &str) -> Vec<&'a str> {
    let t = typed.trim().to_lowercase();
    list.iter().map(String::as_str).filter(|u| t.is_empty() || u.to_lowercase().contains(&t)).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn url_history() {
        let mut l = Vec::new();
        assert!(super::push_url(&mut l, "https://a/x"));
        assert!(super::push_url(&mut l, "https://a/x/"));
        // 맨 앞과 같으면 바꾸지 않는다, 뒤에 있던 것은 앞으로
        assert!(!super::push_url(&mut l, "https://a/x/"));
        assert!(super::push_url(&mut l, "https://a/x"));
        assert_eq!(l, vec!["https://a/x", "https://a/x/"]);
        for i in 0..20 {
            super::push_url(&mut l, &format!("https://b/{i}"));
        }
        assert_eq!(l.len(), super::MAX_RECENT_URLS);
        assert_eq!(super::filter_urls(&l, "B/19"), vec!["https://b/19"]);
        assert_eq!(super::filter_urls(&l, "").len(), super::MAX_RECENT_URLS);
    }

    use super::*;

    #[test]
    fn push_dedupes_and_caps() {
        let mut v = Vec::new();
        for i in 0..25 {
            push(&mut v, &format!("C:/d/{i}.md"));
        }
        assert_eq!(v.len(), MAX_RECENT);
        assert_eq!(v[0], "C:/d/24.md");
        push(&mut v, "C:/d/20.md");
        assert_eq!(v[0], "C:/d/20.md");
        assert_eq!(v.iter().filter(|p| p.ends_with("/20.md")).count(), 1);
        rename(&mut v, "C:/d/20.md", "C:/d/x.md");
        assert_eq!(v[0], "C:/d/x.md");
        remove(&mut v, "C:/d/x.md");
        assert_eq!(v.len(), MAX_RECENT - 1);
    }

    #[test]
    fn labels_number_name_and_folder() {
        assert!(menu_label(0, "C:/d/a.md").starts_with("1  a.md  —  C:"));
        assert!(menu_label(9, "C:/d/a.md").starts_with("0  a.md"));
        assert_eq!(elide_middle("abcdefghij", 5), "ab…ij");
    }
}
