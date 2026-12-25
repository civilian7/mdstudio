//! 미리 보기의 링크 동작과 그림 경로·그림 원본(캐시).
//! `preview.rs` 에서 떼어 냈다(2026-11-11 구조 정리).

use super::*;

pub fn link_action(href: &str) -> LinkAction {
    let h = href.trim();
    if let Some(a) = h.strip_prefix('#') {
        return LinkAction::Anchor(a.to_string());
    }
    let lower = h.to_ascii_lowercase();
    if (lower.starts_with("https://") || lower.starts_with("http://")) && !h.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return LinkAction::External(h.to_string());
    }
    LinkAction::Blocked
}

/// 그림 주소 → 읽어도 되는 로컬 파일(문서 폴더 안). 폴더가 없으면(저장 안 한 문서) 늘 `None`.
pub fn image_path(url: &str, dir: Option<&Path>) -> Option<PathBuf> {
    let dir = dir?;
    let u = url.trim();
    if u.is_empty() || u.contains(':') || u.starts_with('/') || u.starts_with('\\') {
        return None;
    }
    let u = u.split(['?', '#']).next().unwrap_or(u);
    let rel = Path::new(u);
    let mut depth = 0i32;
    for c in rel.components() {
        match c {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
            }
            Component::Prefix(_) | Component::RootDir => return None,
        }
    }
    Some(dir.join(rel))
}

/// `#제목` 조각 → 미리보기 글에서 찾을 낱말(GitHub 꼴 `a-b` → `a b`, 소문자).
pub fn anchor_words(anchor: &str) -> String {
    anchor.replace(['-', '_'], " ").trim().to_lowercase()
}

/// 미리보기 그림 주소 → 그림 원본(문서 폴더 밖·원격은 막은 그림).
pub(crate) fn image_source(uri: &str, dir: Option<&Path>) -> ImageSource {
    match image_path(uri, dir) {
        // 링크·정션을 먼저 거른다 — `is_file()` 은 링크를 따라가므로 공유 폴더를 가리키는 정션이면 그 자체로 SMB 접속이 난다
        // 없는 파일은 gpui 가 아무것도 그리지 않는다 → 깨진 그림 자리표
        Some(p) if !through_link(&p, dir) && p.is_file() => path_source(&p),
        _ => broken_image(),
    }
}

/// 문서 폴더 아래 경로 `p` 의 마디 가운데 심볼릭 링크·정션(재분석 지점)이 있는가. 문서 폴더 자체는 보지 않는다(사용자가 고른 곳).
/// `symlink_metadata` 는 링크를 따라가지 않는다(std 는 Windows 정션도 링크로 본다). 문서 폴더 밖이면 `true`(거절).
pub(crate) fn through_link(p: &Path, dir: Option<&Path>) -> bool {
    let Some(dir) = dir else { return true };
    let Ok(rel) = p.strip_prefix(dir) else { return true };
    let mut cur = dir.to_path_buf();
    for c in rel.components() {
        match c {
            Component::Normal(n) => cur.push(n),
            Component::CurDir => continue,
            Component::ParentDir => {
                cur.pop();
                continue;
            }
            _ => return true,
        }
        match std::fs::symlink_metadata(&cur) {
            Ok(m) if m.file_type().is_symlink() => return true,
            Ok(_) => {}
            // 없는 마디 — 더 볼 것이 없다(뒤의 `is_file` 이 거짓)
            Err(_) => return false,
        }
    }
    false
}

/// 깨진 그림 자리표(그림 틀 + 사선). 막은 그림(원격·폴더 밖)·없는 파일·읽지 못한 SVG 가 같이 쓴다.
/// 등록한 자산이 아닌 `Resource::Embedded` 는 읽기에 실패해 빈 칸이 되므로 SVG 를 직접 쥐고 있는다.
pub(super) fn broken_image() -> ImageSource {
    static PLACEHOLDER: std::sync::OnceLock<Arc<Image>> = std::sync::OnceLock::new();
    const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="36" viewBox="0 0 48 36" fill="none" stroke="#9aa0a6" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="42" height="30" rx="3"/><path d="M3 24l11-9 9 7 6-5 16 12"/><circle cx="33" cy="12" r="3"/><path d="M8 30L40 6" stroke="#d9534f"/></svg>"##;
    ImageSource::Image(PLACEHOLDER.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Svg, SVG.as_bytes().to_vec()))).clone())
}

#[cfg(all(test, windows))]
mod link_tests {
    use super::through_link;

    /// 문서 폴더 안 정션을 거친 그림은 거절한다(정션이 공유 폴더를 가리키면 그림 읽기만으로 SMB 접속, docs/93).
    #[test]
    fn image_through_junction_is_refused() {
        let doc = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("a.png"), b"x").unwrap();
        std::fs::create_dir(doc.path().join("real")).unwrap();
        std::fs::write(doc.path().join("real").join("a.png"), b"x").unwrap();
        let j = doc.path().join("j");
        // 정션은 관리자 권한 없이 만들 수 있다
        let ok = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&j)
            .arg(outside.path())
            .output()
            .is_ok_and(|o| o.status.success());
        assert!(ok, "정션을 만들지 못함");
        assert!(through_link(&j.join("a.png"), Some(doc.path())));
        assert!(!through_link(&doc.path().join("real").join("a.png"), Some(doc.path())));
        assert!(!through_link(&doc.path().join("없음.png"), Some(doc.path())));
        // 문서 폴더 밖·폴더 없음은 거절
        assert!(through_link(&outside.path().join("a.png"), Some(doc.path())));
        assert!(through_link(&doc.path().join("real").join("a.png"), None));
        std::fs::remove_dir(&j).ok();
    }
}

#[cfg(test)]
pub(crate) fn is_broken_placeholder(s: &ImageSource) -> bool {
    matches!(s, ImageSource::Image(i) if i.format() == ImageFormat::Svg && i.bytes().starts_with(b"<svg") && i.bytes().windows(7).any(|w| w == b"#d9534f"))
}

/// 로컬 그림 파일 → 그림 원본. `.svg` 는 바깥 참조(`href`)를 비운 글로 넘긴다(10차, 원본 `LumiMD.LiveSvg`) — GPUI 의 usvg 는
/// `<image href="경로">` 를 디스크에서 읽으므로 남이 준 SVG 가 문서 밖 파일을 열지 못하게. 8MB 넘거나 루트 `<svg>` 가 없으면 막은 그림.
/// 미리보기·슬라이드가 같이 쓴다. 읽은 결과는 (경로, 고친 시각, 크기)로 64개까지 기억한다.
pub(crate) fn path_source(p: &Path) -> ImageSource {
    if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
        return ImageSource::Resource(Resource::Path(Arc::from(p)));
    }
    type Key = (PathBuf, Option<std::time::SystemTime>, u64);
    static CACHE: std::sync::Mutex<Vec<(Key, Option<Arc<Image>>)>> = std::sync::Mutex::new(Vec::new());
    let meta = std::fs::metadata(p).ok();
    let key: Key = (p.to_path_buf(), meta.as_ref().and_then(|m| m.modified().ok()), meta.as_ref().map_or(0, |m| m.len()));
    let hit = CACHE.lock().ok().and_then(|c| c.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()));
    let img = match hit {
        Some(v) => v,
        None => {
            let v = meta
                .filter(|m| m.len() <= md_studio_preview::livesvg::SVG_MAX_BYTES)
                .and_then(|_| std::fs::read(p).ok())
                .and_then(|b| md_studio_preview::livesvg::sanitize_file(&b))
                .map(|t| Arc::new(Image::from_bytes(ImageFormat::Svg, t.into_bytes())));
            if let Ok(mut c) = CACHE.lock() {
                c.retain(|(k, _)| k.0 != key.0);
                if c.len() >= 64 {
                    c.remove(0);
                }
                c.push((key, v.clone()));
            }
            v
        }
    };
    match img {
        Some(i) => ImageSource::Image(i),
        None => broken_image(),
    }
}
