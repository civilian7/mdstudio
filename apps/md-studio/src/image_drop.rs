//! 그림 끌어 놓기(원본 `ImageForm`·`ImagePaste` 의 끌어 놓기 몫): 탐색기·파일 관리자에서 그림 파일을 편집기에 놓으면
//! 「그림 삽입」과 같이 문서 옆 `<문서>.assets/` 로 **복사**하고 캐럿 자리에 `![…](…)` 를 넣는다(대체 텍스트 = 파일 이름).
//! 그림이 아닌 파일은 맡지 않는다(탭 영역의 문서 열기로 간다). 저장 안 한 문서는 폴더가 없어 거절한다(원본과 같다).
//! (2026-11-13) 한 번에 놓는 그림도 가져오기와 같은 상한(`md_studio_export::import_limits` — 2,000장·한 장 100 MB·합계 1 GB)을 쓴다.
//! 넘는 그림은 읽지 않고 건너뛰며 나머지는 넣고, 몇 장 건너뛰었는지 경고 알림 한 줄로 알린다.

use std::path::PathBuf;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::EditorState;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;
use lumi_i18n::t;
use md_studio_export::import_limits::{ImageBudget, Limits};
use md_studio_insert::image;

/// 그림으로 다루는 확장자(그림 삽입 대화상자와 같은 목록).
const IMAGE_EXTS: [&str; 7] = ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp"];

pub(crate) fn is_image(p: &std::path::Path) -> bool {
    p.extension().is_some_and(|e| IMAGE_EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// 놓은 그림 파일들(파일 크기와 함께) 중 그림 상한(`md_studio_export::import_limits` — 개수·한 장·합계) 안에 드는 것만 차례대로 고른다.
/// 크기는 읽기 전에 파일 크기로 본다(수 GB 파일을 메모리에 올리지 않게). 넘는 것은 건너뛰고 `budget` 이 센다.
pub(crate) fn within_limits<'a>(files: impl IntoIterator<Item = (&'a PathBuf, u64)>, budget: &mut ImageBudget) -> Vec<&'a PathBuf> {
    // 빈 파일(크기 0)은 상한과 무관하게 넘긴다 — 저장할 때 「비어 있음」으로 알린다(예전과 같다)
    files.into_iter().filter(|(_, len)| *len == 0 || budget.admit(*len)).map(|(p, _)| p).collect()
}

/// 상한 안의 파일 하나를 읽는다 — 놓은 뒤 커졌어도 한 장 상한 + 1 에서 끊는다(넘으면 `Ok(None)`).
fn read_capped(path: &std::path::Path, image_bytes: u64) -> std::io::Result<Option<Vec<u8>>> {
    use std::io::Read as _;
    let mut v = Vec::new();
    std::fs::File::open(path)?.take(image_bytes + 1).read_to_end(&mut v)?;
    Ok((v.len() as u64 <= image_bytes).then_some(v))
}

/// 건너뛴 그림 알림 글(없으면 `None`).
pub(crate) fn skipped_note(skipped: usize, limits: Limits) -> Option<String> {
    (skipped > 0).then(|| {
        t!(
            "ins.image.limit_skipped",
            count = skipped as i64,
            max = limits.count as i64,
            image_mb = (limits.image_bytes >> 20) as i64,
            total_mb = (limits.total_bytes >> 20) as i64
        )
    })
}

/// 놓은 파일 중 그림만 넣는다. 그림이 하나도 없으면 `false`(부르는 쪽이 다른 처리로 넘긴다).
pub(crate) fn drop_images(editor: &Entity<EditorState>, doc: Option<PathBuf>, paths: &[PathBuf], window: &mut Window, cx: &mut App) -> bool {
    let images: Vec<&PathBuf> = paths.iter().filter(|p| p.is_file() && is_image(p)).collect();
    if images.is_empty() {
        return false;
    }
    // 그림 상한(2026-11-13): 넘는 그림은 건너뛰고 나머지는 넣는다 — 몇 장 건너뛰었는지 알린다
    let mut budget = ImageBudget::new();
    let limits = budget.limits();
    let images = within_limits(images.into_iter().map(|p| (p, std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))), &mut budget);
    let mut skipped = budget.skipped();
    let mut parts = Vec::new();
    for path in images {
        let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let bytes = match read_capped(path, limits.image_bytes) {
            Ok(Some(b)) => Ok(b),
            Ok(None) => {
                skipped += 1;
                continue;
            }
            Err(e) => Err(e),
        };
        let result = bytes
            .map_err(|e| t!("ins.image.read_failed", path = path.display().to_string(), message = e.to_string()))
            .and_then(|bytes| {
                image::save_bytes(doc.as_deref(), &name, &bytes, "", &t!("ins.image.alt_default")).map_err(|e| match e {
                    image::DropError::SaveFirst => t!("ins.image.save_first"),
                    image::DropError::Empty => t!("ins.image.empty"),
                    image::DropError::Folder(p, err) => t!("ins.image.folder_failed", path = p.display().to_string(), message = err.to_string()),
                    image::DropError::Create(p) => t!("ins.image.create_failed", path = p.display().to_string()),
                })
            });
        match result {
            Ok(d) => parts.push(d.markdown()),
            Err(msg) => {
                window.push_notification(Notification::warning(msg), cx);
                break;
            }
        }
    }
    if let Some(msg) = skipped_note(skipped, limits) {
        window.push_notification(Notification::warning(msg), cx);
    }
    if !parts.is_empty() {
        let joined = parts.join("\n");
        editor.update(cx, |e, cx| {
            let sel = e.selected_range();
            crate::tab_flags::guarded_edits(e, vec![(sel, joined)], window, cx);
            e.focus(window, cx);
        });
    }
    true
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn image_extensions() {
        assert!(is_image(std::path::Path::new("a/b.PNG")));
        assert!(is_image(std::path::Path::new("x.jpeg")));
        assert!(!is_image(std::path::Path::new("x.md")));
        assert!(!is_image(std::path::Path::new("noext")));
    }

    /// 그림 상한: 경계(한 장 상한과 같은 크기)는 받고, 넘는 것·개수·합계를 넘는 것은 건너뛴 수로 센다. 빈 파일은 상한과 무관.
    #[test]
    fn dropped_images_over_the_limits_are_skipped_and_counted() {
        let l = Limits { count: 3, image_bytes: 10, total_bytes: 25 };
        let p: Vec<PathBuf> = (0..6).map(|i| PathBuf::from(format!("{i}.png"))).collect();
        let mut b = ImageBudget::with_limits(l);
        // 10(경계) · 11(한 장 초과) · 10 · 0(빈 파일) · 6(합계 초과: 남은 5) · 5(합계 경계, 셋째 — 개수 경계)
        let got = within_limits([(&p[0], 10), (&p[1], 11), (&p[2], 10), (&p[3], 0), (&p[4], 6), (&p[5], 5)], &mut b);
        assert_eq!(got, vec![&p[0], &p[2], &p[3], &p[5]]);
        assert_eq!((b.admitted(), b.skipped()), (3, 2));
        // 개수가 찼으면 작은 그림도 건너뛴다
        let more = PathBuf::from("x.png");
        assert!(within_limits([(&more, 1)], &mut b).is_empty());
        assert_eq!(b.skipped(), 3);
    }

    /// 정상: 상한 안의 그림은 모두 받고 알림이 없다.
    #[test]
    fn normal_drop_is_untouched() {
        let p: Vec<PathBuf> = (0..5).map(|i| PathBuf::from(format!("{i}.jpg"))).collect();
        let mut b = ImageBudget::new();
        let got = within_limits(p.iter().map(|x| (x, 3 << 20)), &mut b);
        assert_eq!(got.len(), 5);
        assert_eq!(b.skipped(), 0);
        assert_eq!(skipped_note(0, b.limits()), None);
    }

    #[test]
    fn read_capped_stops_past_the_image_limit() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("a.png");
        std::fs::write(&f, [1u8; 10]).unwrap();
        assert_eq!(read_capped(&f, 10).unwrap(), Some(vec![1u8; 10]));
        assert_eq!(read_capped(&f, 9).unwrap(), None);
    }

    #[test]
    fn skipped_note_only_when_something_was_skipped() {
        let l = Limits { count: 2000, image_bytes: 100 << 20, total_bytes: 1 << 30 };
        assert!(skipped_note(7, l).is_some());
        assert!(skipped_note(0, l).is_none());
    }
}
