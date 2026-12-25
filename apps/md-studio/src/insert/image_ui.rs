//! 그림 넣기·붙여넣기(원본 `InsertImageFile`·`ImagePaste`·`ImageForm` 일부).
//!
//! - 파일 고르기 → 대체 텍스트 창 → 문서 옆 `<문서이름>.assets/<문서이름>_0001.확장자`로 **복사**(원본 바이트 그대로) → `![대체](경로)`.
//! - 클립보드: 글이 있으면 그림으로 다루지 않는다(엑셀 셀·워드 조각은 글과 그림을 같이 싣는다). 그림만 있으면 PNG 로 떨군다
//!   (포크 GPUI 가 DIB 를 PNG 로 바꿔 준다).
//! - 저장 안 한 문서는 폴더가 없다 → 먼저 저장하라고 알린다(원본과 같다).
//! - 캐럿이 이미 그림 위면 「그림 삽입」은 그 그림을 고친다(대체·주소·제목).

use std::path::PathBuf;

use gpui_kit::*;
use lumi_i18n::t;
use md_studio_insert::{image, links};

pub(super) fn drop_error(e: &image::DropError) -> String {
    match e {
        image::DropError::SaveFirst => t!("ins.image.save_first"),
        image::DropError::Empty => t!("ins.image.empty"),
        image::DropError::Folder(p, err) => t!("ins.image.folder_failed", path = p.display().to_string(), message = err.to_string()),
        image::DropError::Create(p) => t!("ins.image.create_failed", path = p.display().to_string()),
    }
}

/// 떨군 결과를 캐럿 자리에 `![…](…)`로 넣는다.
fn insert_drop(result: Result<image::Drop, image::DropError>, window: &mut Window, cx: &mut App) {
    match result {
        Ok(d) => {
            let Some((_, sel)) = super::text_and_sel(cx) else { return };
            super::replace(sel, d.markdown(), None, window, cx);
            super::success(window, cx, t!("ins.image.inserted", path = d.relative.clone()));
        }
        Err(e) => super::error(window, cx, drop_error(&e)),
    }
}

/// 클립보드에 그림만 있으면 붙여넣는다(맡았으면 `true`).
pub(super) fn paste_clipboard(window: &mut Window, cx: &mut App) -> bool {
    let Some(item) = cx.read_from_clipboard() else { return false };
    if item.text().is_some_and(|t| !t.trim().is_empty()) {
        return false;
    }
    let Some(img) = item.entries().iter().find_map(|e| match e {
        ClipboardEntry::Image(i) => Some(i.clone()),
        _ => None,
    }) else {
        return false;
    };
    let ext = match img.format {
        ImageFormat::Jpeg => "jpg",
        ImageFormat::Gif => "gif",
        ImageFormat::Webp => "webp",
        ImageFormat::Svg => "svg",
        ImageFormat::Bmp => "bmp",
        _ => "png",
    };
    // 클립보드 그림은 원본 이름이 없다 — 대체 텍스트는 기본값으로 떨어진다
    let doc = super::doc_path(cx);
    let (prefix, alt_default) = crate::media_prefs::image_defaults(cx);
    insert_drop(image::save_clipboard_with(doc.as_deref(), ext, &img.bytes, &alt_default, &prefix), window, cx);
    true
}

/// 캐럿의 그림 주소 → 문서 폴더 기준 로컬 파일(있을 때만). **뿌리 있는 경로(드라이브·`/`·UNC·장치)는 디스크에 묻지 않는다** —
/// `![x](\\서버\share\a.png)` 위에서 Ctrl+Enter(개체 편집)·그림 삽입을 하면 존재 검사만으로 SMB 접속(NTLM 누출)이 일어났다
/// (docs/93 재점검 3). 깨진 링크 검사(`links::broken_matches`)와 같은 규칙: 문서 폴더 기준 상대 경로만 본다. 그 밖은 링크 창으로 간다.
fn local_image(url: &str, doc: Option<&std::path::Path>, is_file: impl Fn(&std::path::Path) -> bool) -> Option<PathBuf> {
    use md_studio_insert::path_guard;
    let rel = links::file_target(url)?;
    if path_guard::is_rooted(&rel) || path_guard::is_network_or_device(&rel) {
        return None;
    }
    let full = doc?.parent()?.join(&rel);
    is_file(&full).then_some(full)
}

/// 그림 삽입: 캐럿이 로컬 그림 위면 그 그림으로 그림 넣기 창을 열고(원본 `EditImageAtCaret`), 웹 그림이면 링크 창,
/// 아니면 빈 그림 넣기 창(원본 `MdPickImage('')`).
pub(super) fn insert_file(window: &mut Window, cx: &mut App) {
    let doc = super::doc_path(cx);
    if let Some((text, sel)) = super::text_and_sel(cx)
        && let Some(l) = links::inline_at(&text, sel.start).filter(|l| l.image)
    {
        let url = l.url.trim_start_matches('<').trim_end_matches('>').to_string();
        let local = local_image(&url, doc.as_deref(), |p| p.is_file());
        match local {
            Some(full) => edit_existing(l, full, window, cx),
            _ => super::link_ui::open(l, true, window, cx),
        }
        return;
    }
    if doc.is_none() {
        super::info(window, cx, t!("ins.image.save_first"));
        return;
    }
    super::image_form::open(
        None,
        String::new(),
        |p, window, cx| {
            let doc = super::doc_path(cx);
            insert_drop(save_picked(doc.as_deref(), &p, cx), window, cx);
        },
        window,
        cx,
    );
}

/// 그림 넣기 창 결과를 그림 폴더에 떨군다(설정의 이름 앞머리·대체 텍스트 기본값).
pub(super) fn save_picked(doc: Option<&std::path::Path>, p: &super::image_form::Picked, cx: &App) -> Result<image::Drop, image::DropError> {
    let (prefix, alt_default) = crate::media_prefs::image_defaults(cx);
    image::save_bytes_with(doc, &p.source_name, &p.bytes, &p.alt, &alt_default, &prefix)
}

/// 넣어 둔 그림을 다시 연다. 같은 바이트면 대체 텍스트만 고치고(사본을 만들지 않는다), 다르면 새 파일로 넣는다.
fn edit_existing(l: links::InlineLink, full: PathBuf, window: &mut Window, cx: &mut App) {
    let before = std::fs::read(&full).ok();
    let range = l.range.clone();
    super::image_form::open(
        Some(full),
        l.text.clone(),
        move |p, window, cx| {
            if before.as_deref() == Some(p.bytes.as_slice()) {
                let mut link = l.clone();
                link.text = image::sanitize_alt(&p.alt, &crate::media_prefs::image_defaults(cx).1);
                super::replace(range.clone(), link.markdown(), None, window, cx);
                return;
            }
            let doc = super::doc_path(cx);
            match save_picked(doc.as_deref(), &p, cx) {
                Ok(d) => {
                    super::replace(range.clone(), d.markdown(), None, window, cx);
                    super::success(window, cx, t!("ins.image.inserted", path = d.relative.clone()));
                }
                Err(e) => super::error(window, cx, drop_error(&e)),
            }
        },
        window,
        cx,
    );
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::path::Path;

    /// 뿌리 있는·UNC·장치 경로는 디스크 확인을 **부르지도** 않는다(존재 검사 = SMB 접속). 상대 경로만 문서 폴더 기준으로 본다.
    #[test]
    fn rooted_image_targets_never_touch_the_disk() {
        let doc = Path::new(r"C:\docs\a.md");
        let asked = Cell::new(0);
        let probe = |_: &Path| {
            asked.set(asked.get() + 1);
            true
        };
        for url in [
            r"\\attacker\share\a.png",
            "//attacker/share/a.png",
            "%5C%5Cattacker%5Cshare%5Ca.png",
            r"\\?\UNC\attacker\share\a.png",
            r"\\.\pipe\x",
            r"/\attacker\share\a.png",
            r"C:\pics\a.png",
            "C:/pics/a.png",
            "/pics/a.png",
            r"\pics\a.png",
            "https://example.com/a.png",
        ] {
            assert_eq!(super::local_image(url, Some(doc), probe), None, "{url}");
        }
        assert_eq!(asked.get(), 0, "디스크에 묻지 않는다");
        assert_eq!(super::local_image("img/a.png", Some(doc), probe), Some(doc.parent().unwrap().join("img/a.png")));
        assert_eq!(asked.get(), 1);
        // 저장 안 한 문서는 기준 폴더가 없다
        assert_eq!(super::local_image("img/a.png", None, probe), None);
    }
}
