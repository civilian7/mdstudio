//! 탐색기에서 마크다운 문서를 우클릭 → 「링크로 등록」: 지금 문서의 앞맺음 `links:` 에 그 문서를 연결 문서로 더한다
//! (목차의 「연결된 문서」, `md_studio_structure::frontmatter::add_link`).
//!
//! - 더하는 곳은 지금 열어 둔(활성) 문서. 저장하지 않은 문서는 상대 경로를 정할 수 없어 거절한다.
//! - 대상은 지금 문서 폴더 기준 상대 경로(`/` 구분, `../` 포함)로 적는다. 다른 드라이브는 상대 경로가 없어 건너뛴다.
//! - 여러 문서를 골라 한 번에 등록할 수 있다. 이미 있는 연결과 문서 자신은 건너뛴다. 편집은 한 번(되돌리기 한 걸음)이다.

use std::path::{Component, Path, PathBuf};

use gpui_kit::component::notification::Notification;
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use lumi_i18n::t;

use crate::area::AreaHandle;

gpui_kit::actions!(md_doc_link, [LinkDocument]);

/// 탐색기에서 고른 마크다운 문서들(폴더·그 밖 파일은 뺀다).
pub(crate) fn selected_markdown(cx: &App) -> Vec<PathBuf> {
    crate::explorer::selected_files(cx).into_iter().filter(|p| crate::explorer::is_markdown(p)).collect()
}

/// 지금 문서가 있고 탐색기에서 마크다운 문서를 골랐는가(메뉴 판정).
pub(crate) fn can_link(cx: &App) -> bool {
    // 판정은 탭 영역 엔터티를 읽지 않는다(영역을 갱신하는 중에 메뉴를 세울 수 있다 — `ui_tests::reentry`)
    crate::area::has_docs(cx) && !selected_markdown(cx).is_empty()
}

/// `base`(문서 폴더) 기준 `target` 의 상대 경로(`/` 구분). 같은 드라이브가 아니면 `None`.
pub(crate) fn relative_link(base: &Path, target: &Path) -> Option<String> {
    let eq = |a: &Component, b: &Component| if cfg!(windows) { a.as_os_str().eq_ignore_ascii_case(b.as_os_str()) } else { a == b };
    let b: Vec<Component> = base.components().collect();
    let t: Vec<Component> = target.components().collect();
    let common = b.iter().zip(&t).take_while(|(x, y)| eq(x, y)).count();
    if common == 0 {
        return None;
    }
    let mut parts: Vec<String> = vec!["..".to_string(); b.len() - common];
    for c in &t[common..] {
        match c {
            Component::Normal(n) => parts.push(n.to_string_lossy().into_owned()),
            _ => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn notify(window: &mut Window, cx: &mut App, n: Notification) {
    window.push_notification(n, cx);
}

/// 고른 문서들을 지금 문서의 연결로 등록한다.
pub(crate) fn link_selected(window: &mut Window, cx: &mut App) {
    let files = selected_markdown(cx);
    let Some(tab) = AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab()) else { return };
    if files.is_empty() {
        return;
    }
    if crate::tab_flags::is_read_only(&tab, cx) {
        notify(window, cx, Notification::warning(t!("nav-doclink-readonly")));
        return;
    }
    let Some(doc) = tab.read(cx).path().map(Path::to_path_buf) else {
        notify(window, cx, Notification::warning(t!("nav-doclink-unsaved")));
        return;
    };
    let base = doc.parent().map(Path::to_path_buf).unwrap_or_default();
    let Some(old) = crate::editor_ops::text(cx) else { return };
    let mut cur = old.clone();
    let (mut added, mut existing, mut skipped_self) = (0usize, 0usize, 0usize);
    for f in &files {
        if f == &doc {
            skipped_self += 1;
            continue;
        }
        let Some(rel) = relative_link(&base, f) else {
            let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            notify(window, cx, Notification::warning(t!("nav-doclink-other_drive", name = name)));
            continue;
        };
        match md_studio_structure::frontmatter::add_link(&cur, &rel) {
            Some(e) => {
                cur.replace_range(e.range, &e.text);
                added += 1;
            }
            None => existing += 1,
        }
    }
    if added > 0 {
        // 바뀐 곳만 한 번에(앞·뒤 같은 글은 두고) — 되돌리기 한 걸음, 캐럿·스크롤은 그대로
        let pre = old.bytes().zip(cur.bytes()).take_while(|(a, b)| a == b).count();
        let pre = (0..=pre).rev().find(|&i| old.is_char_boundary(i) && cur.is_char_boundary(i)).unwrap_or(0);
        let suf = old.as_bytes()[pre..].iter().rev().zip(cur.as_bytes()[pre..].iter().rev()).take_while(|(a, b)| a == b).count();
        let suf = (0..=suf).rev().find(|&k| old.is_char_boundary(old.len() - k) && cur.is_char_boundary(cur.len() - k)).unwrap_or(0);
        let range = pre..old.len() - suf;
        let text = cur[pre..cur.len() - suf].to_string();
        crate::editor_ops::replace_range(range, &text, None, window, cx);
        let name = doc.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        notify(window, cx, Notification::success(t!("nav-doclink-added", n = added as i64, doc = name)));
    } else if existing > 0 {
        notify(window, cx, Notification::info(t!("nav-doclink-exists")));
    } else if skipped_self > 0 {
        notify(window, cx, Notification::info(t!("nav-doclink-self")));
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn relative_paths_use_slashes_and_climb_out() {
        let base = Path::new(if cfg!(windows) { r"C:\docs\a" } else { "/docs/a" });
        let p = |s: &str| PathBuf::from(if cfg!(windows) { format!(r"C:\{}", s.replace('/', "\\")) } else { format!("/{s}") });
        assert_eq!(relative_link(base, &p("docs/a/b.md")).as_deref(), Some("b.md"));
        assert_eq!(relative_link(base, &p("docs/a/sub/c d.md")).as_deref(), Some("sub/c d.md"));
        assert_eq!(relative_link(base, &p("docs/x.md")).as_deref(), Some("../x.md"));
        assert_eq!(relative_link(base, &p("other/y.md")).as_deref(), Some("../../other/y.md"));
        assert_eq!(relative_link(base, base), None, "같은 경로는 문서가 아니다");
        if cfg!(windows) {
            assert_eq!(relative_link(base, Path::new(r"D:\docs\a\b.md")), None, "다른 드라이브");
            assert_eq!(relative_link(base, Path::new(r"c:\DOCS\a\B.md")).as_deref(), Some("B.md"), "대소문자 무시");
        }
    }
}
