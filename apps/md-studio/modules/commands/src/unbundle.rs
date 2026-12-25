//! 묶음 풀기(원본 `TMdDocumentService.UnpackActiveBundle` → `TMdDocument.WriteUnbundled` → `MdCollectBundleImages`).
//!
//! 텍스트 묶음(.textbundle/.textpack)의 본문을 보통 `.md` 하나로 꺼낸다. 그림은 붙여넣기·가져오기와 같은 자리
//! (`<이름>.assets/`)로 복사하고 본문 링크를 그쪽으로 바꾼다.
//! - ★묶음 **안**의 그림만 옮긴다 — 본문이 가리키는 바깥 파일은 끌어오지 않는다(`restrict`).
//! - 스킴이 붙은 주소(웹·data:·file:)는 그대로 둔다. 같은 파일은 한 번만 복사한다.
//! - 한 장을 못 옮겨도 나머지는 옮긴다 — 그 링크는 원래 자리를 그대로 가리킨다.
//! - 이름이 겹치면 `이름 (2).png`처럼 비운 이름을 찾는다.
//! - 다루는 꼴: `![대체](주소 "제목")`·`![대체](<주소>)`·`<img src="주소">`(울타리·인라인 코드 밖).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use md_studio_insert::image::encode_link_path;
use md_studio_insert::links::{blank_code, file_target};
use regex::Regex;

static MD_IMAGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"!\[(?:\\.|[^\]\\\n])*\]\(\s*(?:<([^>\n]*)>|([^\s)]+))"#).unwrap_or_else(|_| unreachable!()));
static HTML_IMG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)<img\b[^>]*?\bsrc\s*=\s*(?:"([^"\n]*)"|'([^'\n]*)')"#).unwrap_or_else(|_| unreachable!()));

/// 본문의 그림 주소 자리(바이트 범위)를 차례대로. 울타리·인라인 코드 안은 뺀다.
pub fn image_urls(text: &str) -> Vec<std::ops::Range<usize>> {
    let blanked = blank_code(text);
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    for re in [&*MD_IMAGE, &*HTML_IMG] {
        for c in re.captures_iter(&blanked) {
            if let Some(m) = c.get(1).or_else(|| c.get(2)) {
                out.push(m.range());
            }
        }
    }
    out.sort_by_key(|r| r.start);
    out
}

fn unique_name(folder: &Path, name: &str) -> String {
    if !folder.join(name).exists() {
        return name.to_string();
    }
    let p = Path::new(name);
    let stem = p.file_stem().map_or_else(|| name.to_string(), |s| s.to_string_lossy().into_owned());
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..).map(|n| format!("{stem} ({n}){ext}")).find(|n| !folder.join(n).exists()).unwrap_or_else(|| name.to_string())
}

fn is_under(path: &Path, root: &Path) -> bool {
    let (Ok(p), Ok(r)) = (path.canonicalize(), root.canonicalize()) else { return false };
    p.starts_with(&r) && p != r
}

/// 풀린 결과.
#[derive(Debug, Default)]
pub struct Unbundled {
    /// 링크를 바꾼 본문.
    pub text: String,
    /// 복사한 그림 수.
    pub copied: usize,
    /// 옮기지 못한 그림(경로, 까닭).
    pub failed: Vec<(PathBuf, String)>,
}

/// 묶음 본문 `text`(묶음 뿌리 `root` 기준)를 `dest_md` 옆으로 풀 본문으로 바꾸고 그림을 복사한다.
/// `.md` 파일 자체는 부르는 쪽이 문서 저장 규칙(BOM·줄 끝)으로 쓴다.
pub fn unbundle(text: &str, root: &Path, dest_md: &Path) -> Unbundled {
    let name = dest_md.file_stem().map_or_else(|| "document".to_string(), |s| s.to_string_lossy().into_owned());
    let assets_name = format!("{name}.assets");
    let folder = dest_md.parent().unwrap_or(Path::new(".")).join(&assets_name);
    collect_images(text, Some(root), &folder, &format!("{assets_name}/"), true)
}

/// 본문이 가리키는 로컬 그림을 `folder` 로 복사하고 링크를 `link_prefix + 이름` 으로 바꾼다(원본 `MdCollectBundleImages`).
/// 상대 경로는 `source_base` 기준(없으면 상대 경로는 건너뛴다). `restrict` 면 `source_base` **안**의 그림만 옮긴다
/// — 받은 묶음의 본문이 가리키는 바깥 파일을 새 묶음·꺼낸 문서에 실어 내보내지 않게. 웹 주소·`data:`·`file:` 은 그대로.
pub fn collect_images(text: &str, source_base: Option<&Path>, folder: &Path, link_prefix: &str, restrict: bool) -> Unbundled {
    let mut done: HashMap<PathBuf, String> = HashMap::new();
    let mut result = Unbundled::default();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for r in image_urls(text) {
        let url = &text[r.clone()];
        let Some(target) = file_target(url) else { continue };
        let target = PathBuf::from(target.replace('/', std::path::MAIN_SEPARATOR_STR));
        let full = if target.is_absolute() {
            target
        } else {
            let Some(base) = source_base else { continue };
            base.join(target)
        };
        if !full.is_file() || (restrict && !source_base.is_some_and(|b| is_under(&full, b))) {
            continue;
        }
        let key = full.canonicalize().unwrap_or_else(|_| full.clone());
        let link = if let Some(l) = done.get(&key) {
            l.clone()
        } else {
            let file_name = full.file_name().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            let copied = std::fs::create_dir_all(&folder).and_then(|_| {
                let n = unique_name(&folder, &file_name);
                std::fs::copy(&full, folder.join(&n)).map(|_| n)
            });
            match copied {
                Ok(n) => {
                    let l = encode_link_path(&format!("{link_prefix}{n}"));
                    result.copied += 1;
                    done.insert(key, l.clone());
                    l
                }
                Err(e) => {
                    result.failed.push((full, e.to_string()));
                    continue;
                }
            }
        };
        out.push_str(&text[last..r.start]);
        out.push_str(&link);
        last = r.end;
    }
    out.push_str(&text[last..]);
    result.text = out;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_inside_images_once_and_rewrites() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("a.textbundle");
        std::fs::create_dir_all(root.join("assets")).unwrap();
        std::fs::write(root.join("assets/p q.png"), b"png").unwrap();
        std::fs::write(tmp.path().join("outside.png"), b"x").unwrap();
        let text = "![a](assets/p%20q.png)\n<img src=\"assets/p q.png\">\n![o](../outside.png)\n![w](https://x/y.png)\n`![c](assets/p q.png)`\n";
        let dest = tmp.path().join("out").join("문서.md");
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        let u = unbundle(text, &root, &dest);
        assert_eq!(u.copied, 1);
        assert!(dest.parent().unwrap().join("문서.assets/p q.png").is_file());
        assert!(u.text.starts_with("![a](문서.assets/p%20q.png)\n<img src=\"문서.assets/p%20q.png\">\n![o](../outside.png)\n![w](https://x/y.png)"), "{}", u.text);
        assert!(u.text.ends_with("`![c](assets/p q.png)`\n"));
    }

    #[test]
    fn collect_into_bundle_assets_rewrites_local_links_only() {
        let tmp = tempfile::tempdir().unwrap();
        let doc_dir = tmp.path().join("docs");
        std::fs::create_dir_all(doc_dir.join("문서.assets")).unwrap();
        std::fs::write(doc_dir.join("문서.assets/a.png"), b"a").unwrap();
        let elsewhere = tmp.path().join("pics");
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::write(elsewhere.join("a.png"), b"other").unwrap();
        let abs = elsewhere.join("a.png").display().to_string().replace('\\', "/");
        let text = format!("![x](문서.assets/a.png)\n![y](<{abs}>)\n![z](문서.assets/a.png \"t\")\n![w](https://e.com/w.png)\n![d](data:image/png;base64,AA)\n![m](missing.png)\n");
        let dest = tmp.path().join("b.textbundle/assets");
        let u = collect_images(&text, Some(&doc_dir), &dest, "assets/", false);
        assert_eq!(u.copied, 2, "같은 그림은 한 번, 이름이 겹치면 새 이름");
        assert_eq!(std::fs::read(dest.join("a.png")).unwrap(), b"a");
        assert_eq!(std::fs::read(dest.join("a (2).png")).unwrap(), b"other");
        assert!(u.text.starts_with("![x](assets/a.png)\n![y](<assets/a%20%282%29.png>)\n![z](assets/a.png \"t\")\n"), "{}", u.text);
        assert!(u.text.contains("![w](https://e.com/w.png)") && u.text.contains("data:image/png") && u.text.contains("![m](missing.png)"));
        // 새 문서(경로 없음): 상대 경로는 건드리지 않는다
        let u2 = collect_images("![x](문서.assets/a.png)", None, &tmp.path().join("c/assets"), "assets/", false);
        assert_eq!((u2.copied, u2.text.as_str()), (0, "![x](문서.assets/a.png)"));
    }

    #[test]
    fn unique_names_do_not_overwrite() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("a.png"), b"").unwrap();
        assert_eq!(unique_name(tmp.path(), "a.png"), "a (2).png");
        assert_eq!(unique_name(tmp.path(), "b.png"), "b.png");
    }
}
