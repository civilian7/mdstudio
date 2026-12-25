//! 묶음 문서로 저장·내보내기(원본 `TMdDocument.SaveAs`·`SaveBundle`·`WriteUnbundled`, `TMdDocumentService.SaveDocumentAs`).
//!
//! - 「다른 이름으로 저장」의 대상 확장자가 `.textbundle`·`.textpack` 이면 새 묶음을 짓는다: 본문이 가리키는 로컬 그림을
//!   묶음의 `assets/` 로 복사하고 링크를 `assets/이름` 으로 고친다. 웹 주소·`data:` 는 그대로. 원래 파일·그림은 건드리지 않는다.
//! - ★받은 묶음에서 다시 지을 때는 그 묶음 **안**의 그림만 옮긴다(남의 본문이 가리키는 바깥 파일을 실어 내보내지 않게).
//! - 묶음 → 보통 파일: 그림을 `이름.assets/` 로 꺼내고 링크를 고친다. 그 뒤로 이 문서는 묶음이 아니다.
//! - 폴더 묶음은 옆 임시 폴더에 다 지은 뒤 바꿔 끼우고, 텍스트팩은 문서별 작업 폴더에 지은 뒤 zip 을 한 번에 갈아 끼운다
//!   — 도중에 실패해도 반쯤 지은 묶음이 제 이름으로 남지 않는다. 묶음이 아닌 폴더는 덮지 않는다.
//! - 「TextPack으로 내보내기」는 사본만 만든다(지금 문서·경로는 그대로).
//! - 큰 문서(또는 그림이 큰 묶음)는 같은 갈래를 배경에서 밟는다(`tab/save_bg.rs` 의 `save_as_in_background`, 2026-11-13) —
//!   [`build`] 와 `unbundle` 은 어느 스레드에서나 불러도 된다. 여기 [`MdTab::save_as_routed`] 는 작은 문서의 동기 길이다.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::actions::menus;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_commands::unbundle;
use md_studio_document::{Error, Options};
use md_studio_files::bundle::{self, BundleError, Kind, Layout};
use md_studio_files::names;

use crate::area::AreaHandle;
use crate::tab::MdTab;
use crate::tab_files::{BundleOrigin, WorkDir};

gpui_kit::actions!(md_bundle, [SaveAsTextBundle]);

/// 새로 지은 묶음.
pub(crate) struct Built {
    pub layout: Layout,
    /// 그림 링크를 고친 본문.
    pub text: String,
    /// 복사한 그림 수.
    pub copied: usize,
    /// 텍스트팩이면 풀어 둔 작업 폴더(놓이면 지워진다).
    pub work: Option<WorkDir>,
}

/// `target`(`.textbundle` 폴더 또는 `.textpack` 파일)에 새 묶음을 짓는다. `encode` 는 본문 → 디스크 바이트(문서의 BOM·줄 끝 규칙),
/// `source_base` 는 상대 그림 경로의 기준 폴더, `restrict` 면 그 폴더 안의 그림만 옮긴다.
pub(crate) fn build(
    target: &Path,
    text: &str,
    source_base: Option<&Path>,
    restrict: bool,
    encode: &dyn Fn(&str) -> Vec<u8>,
    new_work: &dyn Fn() -> Option<WorkDir>,
) -> Result<Built, BundleError> {
    let stem = target.file_stem().map_or_else(|| "document".to_string(), |s| s.to_string_lossy().into_owned());
    match bundle::kind_of(target) {
        Kind::None => Err(BundleError::NotBundle),
        Kind::Pack => {
            let work = new_work().ok_or_else(|| BundleError::Io(std::io::Error::other("work folder")))?;
            let inner = format!("{stem}.{}", bundle::TEXTBUNDLE_EXT);
            let root = work.path().join(&inner);
            // 실패하면 `work` 가 놓이며 작업 폴더도 지워진다
            let (layout, text, copied) = fill(&root, inner, text, source_base, restrict, encode)?;
            bundle::save_pack(&layout, target)?;
            Ok(Built { layout, text, copied, work: Some(work) })
        }
        Kind::Folder => {
            if target.is_dir() && !bundle::looks_like_bundle(target) {
                return Err(BundleError::NotBundle);
            }
            let staged = bundle::sibling_temp(target, "new");
            let done = fill(&staged, String::new(), text, source_base, restrict, encode).and_then(|r| bundle::install_folder(&staged, target).map(|_| r));
            let (_, text, copied) = match done {
                Ok(r) => r,
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&staged);
                    return Err(e);
                }
            };
            let layout = Layout { root: target.to_path_buf(), text_file: target.join(bundle::TEXT), inner: String::new() };
            Ok(Built { layout, text, copied, work: None })
        }
    }
}

/// 뿌리 폴더에 그림·본문·info.json 을 채운다.
fn fill(
    root: &Path,
    inner: String,
    text: &str,
    source_base: Option<&Path>,
    restrict: bool,
    encode: &dyn Fn(&str) -> Vec<u8>,
) -> Result<(Layout, String, usize), BundleError> {
    std::fs::create_dir_all(root)?;
    let c = unbundle::collect_images(text, source_base, &root.join(bundle::ASSETS), &format!("{}/", bundle::ASSETS), restrict);
    for (p, e) in &c.failed {
        log::warn!("묶음 그림 복사 실패: {} ({e})", p.display());
    }
    let text_file = root.join(bundle::TEXT);
    std::fs::write(&text_file, encode(&c.text))?;
    bundle::write_info(root)?;
    Ok((Layout { root: root.to_path_buf(), text_file, inner }, c.text, c.copied))
}

fn io_err(e: impl std::fmt::Display) -> Error {
    Error::Io(std::io::Error::other(e.to_string()))
}

/// 같은 경로인가(Windows 는 대소문자를 가리지 않는다).
pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| {
        let s = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()).display().to_string();
        if cfg!(windows) { s.to_lowercase() } else { s }
    };
    n(a) == n(b)
}

/// 같은 파일(폴더)을 가리키는가: [`same_path`] 이거나, 둘 다 있으면 풀어 낸 실제 경로가 같다 — 매핑 드라이브·8.3 짧은 이름·subst·
/// 심볼릭 링크·정션처럼 표기만 다른 같은 것(문서 모듈 `same_target` 과 같은 규칙, 2026-11-15 검토 2). 디스크를 묻는다 — 사용자가
/// 고른 저장·내보내기 길에서만 쓴다(탭마다 훑는 열기 길은 읽기 스레드가 풀어 둔 실제 경로를 견준다, `area.rs`).
pub(crate) fn same_file(a: &Path, b: &Path) -> bool {
    same_path(a, b) || matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y)
}

/// `path` 가 `dir` 이거나 그 아래인가: 글자로(Windows 는 대소문자를 가리지 않는다), 또는 둘 다 있으면 풀어 낸 실제 경로로.
/// 전에는 `Path::starts_with` 글자 비교뿐이라 대소문자·표기만 다른 같은 폴더를 놓쳤다.
pub(crate) fn is_inside(path: &Path, dir: &Path) -> bool {
    let abs = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    names::is_under(&abs(path), &abs(dir)) || matches!((std::fs::canonicalize(path), std::fs::canonicalize(dir)), (Ok(p), Ok(d)) if p.starts_with(&d))
}

/// 시험: `link` 를 `real` 폴더의 다른 표기로 만든다(Windows 정션 — 관리자 권한이 필요 없다, 유닉스 심볼릭 링크). 못 만들면 `false`.
#[cfg(test)]
pub(crate) fn alias_dir_for_test(real: &Path, link: &Path) -> bool {
    #[cfg(windows)]
    let made = std::process::Command::new("cmd").arg("/C").arg("mklink").arg("/J").arg(link).arg(real).output().is_ok_and(|o| o.status.success());
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(real, link).is_ok();
    made && link.is_dir()
}

/// 글자 경계로 내린다.
fn floor_char(s: &str, mut i: usize) -> usize {
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

impl MdTab {
    /// 그림 기준 폴더와 「안의 그림만」 여부: 묶음이면 그 뿌리(안의 그림만), 아니면 문서 폴더.
    pub(crate) fn image_source(&self) -> (Option<PathBuf>, bool) {
        match &self.files.bundle {
            Some(b) => (Some(b.layout.root.clone()), true),
            None => (self.path().and_then(Path::parent).map(Path::to_path_buf), false),
        }
    }

    /// 본문 → 이 문서의 디스크 바이트(BOM·줄 끝).
    fn encode_fn<'a>(&'a self, opts: &'a Options) -> impl Fn(&str) -> Vec<u8> + 'a {
        move |t: &str| {
            let (s, bom, _) = self.document().disk_text(t, opts);
            let mut out = Vec::with_capacity(s.len() + 3);
            if bom {
                out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            }
            out.extend_from_slice(s.as_bytes());
            out
        }
    }

    /// 「다른 이름으로 저장」의 쓰기(문서 모델은 이미 편집기 글과 맞춰져 있다). 그림 링크를 고쳤으면 고친 본문을 돌려준다.
    pub(crate) fn save_as_routed(&mut self, target: &Path, opts: &Options) -> Result<Option<String>, Error> {
        let kind = bundle::kind_of(target);
        let from = self.files.bundle.clone();
        // 같은 묶음에 그대로 — 링크는 이미 묶음 안을 가리킨다. 표기만 다른 같은 묶음(매핑 드라이브·짧은 이름·정션)도 여기로 와야
        // 한다: 손상 문서면 아래 `save` 가 원본 덮어쓰기를 거절한다(전에는 새 묶음 갈래로 빠져 손상 본문으로 원본을 덮었다)
        if let Some(b) = &from
            && kind != Kind::None
            && same_file(&b.bundle, target)
        {
            self.document_mut().save(opts)?;
            self.save_bundle()?;
            return Ok(None);
        }
        if kind == Kind::None {
            let Some(b) = from else {
                self.document_mut().save_as(target, opts)?;
                return Ok(None);
            };
            // 묶음 → 보통 파일: 그림을 「이름.assets」 로 꺼낸다. 손상 문서도 다른 경로로는 저장된다(원본 경로면 `save_as` 가 거절한다)
            let old = self.document().text().to_string();
            let u = unbundle::unbundle(&old, &b.layout.root, target);
            self.document_mut().set_text(u.text.clone());
            if let Err(e) = self.document_mut().save_as(target, opts) {
                self.document_mut().set_text(old);
                return Err(e);
            }
            // 묶음을 놓는다(텍스트팩 작업 폴더는 마지막 사본이 놓일 때 지워진다)
            self.files.bundle = None;
            return Ok((u.text != old).then_some(u.text));
        }
        // 새 묶음. 손상 문서도 지을 수 있다(원본은 그대로) — 다만 원본 본문 파일을 품은 묶음 자리에 짓는 것은 막는다
        if self.document().read_damaged() && self.path().is_some_and(|p| is_inside(p, target)) {
            return Err(Error::Damaged);
        }
        let old = self.document().text().to_string();
        let (base, restrict) = self.image_source();
        let built = {
            let encode = self.encode_fn(opts);
            build(target, &old, base.as_deref(), restrict, &encode, &crate::tab_files::new_work_dir).map_err(io_err)?
        };
        self.document_mut().set_text(built.text.clone());
        // 방금 쓴 본문 파일로 문서를 옮긴다(같은 바이트를 한 번 더 쓰며 경로·기준값·표식을 맞춘다)
        self.document_mut().save_as(&built.layout.text_file, opts)?;
        let rewritten = (built.text != old).then(|| built.text.clone());
        // 텍스트팩 표식은 방금 묶은 파일로(바깥 변경 감시의 기준)
        let pack = kind == Kind::Pack;
        let pack_stamp = if pack { md_studio_document::DiskStamp::of(target) } else { Default::default() };
        self.files.bundle = Some(BundleOrigin { bundle: target.to_path_buf(), layout: built.layout, pack, work: built.work.map(Arc::new), pack_stamp });
        Ok(rewritten)
    }

    /// 저장이 고친 본문을 편집기에 싣는다(창이 필요해 미룬다). 캐럿은 같은 자리(글 끝을 넘지 않게).
    pub(crate) fn load_rewritten(&mut self, text: String, cx: &mut Context<Self>) {
        let editor = self.editor().clone();
        crate::with_window(cx, move |window, cx| {
            editor.update(cx, |e, cx| {
                let caret = e.cursor();
                e.replace_all(text.clone(), window, cx);
                let c = floor_char(&text, caret.min(text.len()));
                e.set_selected_range(c..c, cx);
            });
        });
    }

    /// 지금 글을 텍스트팩 사본으로 내보낸다(문서는 그대로). 옮긴 그림 수.
    pub(crate) fn export_bundle_copy(&self, target: &Path, opts: &Options, cx: &App) -> Result<usize, BundleError> {
        let text = self.text_lf(cx);
        let (base, restrict) = self.image_source();
        let encode = self.encode_fn(opts);
        // 지은 작업 폴더는 여기서 놓여 지워진다
        build(target, &text, base.as_deref(), restrict, &encode, &crate::tab_files::new_work_dir).map(|b| b.copied)
    }
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    let has_doc = |cx: &App| crate::area::has_docs(cx);
    reg.register(ActionSpec::new("file.save_as_textbundle", SaveAsTextBundle).icon(Lucide::Package).menu(menus::FILE, 315).enabled_when(has_doc))?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &SaveAsTextBundle, cx| {
        crate::with_window(cx, |window, cx| {
            if let Some(area) = AreaHandle::get(cx) {
                area.update(cx, |a, cx| a.save_active_with_ext(bundle::TEXTBUNDLE_EXT, window, cx));
            }
        })
    });
}

/// 내보낼 텍스트팩 이름: 묶음이면 그 이름, 아니면 문서 이름(새 문서는 제목).
pub(crate) fn suggested_name(tab: &MdTab, ext: &str) -> String {
    let base = tab.user_path().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned())).unwrap_or_else(|| {
        let t = tab.title();
        Path::new(&t).file_stem().map_or(t.clone(), |s| s.to_string_lossy().into_owned())
    });
    format!("{base}.{ext}")
}

/// 저장 창이 돌려준 경로에 묶음 확장자가 없으면(이름만 적거나 `.md` 가 붙어 오면) 붙인다(원본 `SaveDocumentAs`).
pub(crate) fn with_bundle_ext(path: PathBuf, ext: &str) -> PathBuf {
    if bundle::kind_of(&path) != Kind::None {
        return path;
    }
    let plain = path.extension().is_none_or(|e| e.eq_ignore_ascii_case("md"));
    if plain { path.with_extension(ext) } else { path }
}

/// 내보내기 창의 「TextPack」: 지금 탭의 사본을 `dest` 에 짓는다(지금 문서·경로는 그대로). 끝나면 알린다.
pub(crate) fn export_textpack_to(dest: PathBuf, window: &mut Window, cx: &mut App) {
    let Some(tab) = AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab()) else { return };
    let dest = if bundle::kind_of(&dest) == Kind::Pack { dest } else { dest.with_extension(bundle::TEXTPACK_EXT) };
    let opts = lumi_shell::app_prefs::<crate::prefs::Prefs>(cx).map(|p| p.document.options()).unwrap_or_default();
    // 지금 연 묶음 자신을 사본으로 덮으면 그 탭의 묶음과 갈린다
    let open = tab.read(cx).user_path().is_some_and(|p| same_file(&p, &dest))
        || AreaHandle::get(cx).is_some_and(|a| a.read(cx).tabs().iter().any(|t| t.read(cx).user_path().is_some_and(|p| same_file(&p, &dest))));
    let note = if open {
        Notification::warning(t!("bundle-export-open_target", path = dest.display().to_string()))
    } else {
        match tab.read(cx).export_bundle_copy(&dest, &opts, cx) {
            Ok(n) => Notification::success(t!("bundle-export-done", path = dest.display().to_string(), count = n)),
            Err(e) => Notification::error(t!("bundle-export-failed", message = e.to_string())),
        }
    };
    window.push_notification(note, cx);
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;
    use std::io::Read as _;

    use super::*;

    fn plain(t: &str) -> Vec<u8> {
        t.as_bytes().to_vec()
    }

    fn work_in(dir: &Path) -> impl Fn() -> Option<WorkDir> + '_ {
        move || {
            let p = dir.join(format!("w{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            std::fs::create_dir_all(&p).ok()?;
            Some(WorkDir::for_test(p))
        }
    }

    fn doc_with_image(dir: &Path) -> (PathBuf, String) {
        std::fs::create_dir_all(dir.join("노트.assets")).unwrap();
        std::fs::write(dir.join("노트.assets/그림 1.png"), [7u8, 7]).unwrap();
        (dir.to_path_buf(), "# 노트\n\n![그림](노트.assets/그림%201.png)\n![웹](https://example.com/a.png)\n".to_string())
    }

    #[test]
    fn folder_bundle_from_plain_doc_copies_images_and_rewrites_links() {
        let t = tempfile::tempdir().unwrap();
        let (base, text) = doc_with_image(t.path());
        let target = t.path().join("노트.textbundle");
        let b = build(&target, &text, Some(&base), false, &plain, &work_in(t.path())).unwrap();
        assert_eq!(b.copied, 1);
        assert!(b.work.is_none());
        assert_eq!(b.layout.root, target);
        assert!(b.text.contains("![그림](assets/그림%201.png)") && b.text.contains("https://example.com/a.png"), "{}", b.text);
        assert_eq!(std::fs::read(target.join("assets/그림 1.png")).unwrap(), [7, 7]);
        assert_eq!(std::fs::read_to_string(target.join("text.md")).unwrap(), b.text);
        let info: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(target.join("info.json")).unwrap()).unwrap();
        assert_eq!(info["version"], 2);
        assert_eq!(info["type"], bundle::MARKDOWN_UTI);
        assert!(t.path().join("노트.assets/그림 1.png").is_file(), "원래 그림은 그대로");
        // 옆 임시 폴더는 남지 않는다
        let left: Vec<String> = std::fs::read_dir(t.path()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert!(!left.iter().any(|n| n.contains(".~")), "{left:?}");
        // 다시 열면 같은 본문
        let l = bundle::open_folder(&target).unwrap();
        assert_eq!(std::fs::read_to_string(l.text_file).unwrap(), b.text);
    }

    #[test]
    fn textpack_round_trip_and_work_dir_cleanup() {
        let t = tempfile::tempdir().unwrap();
        let (base, text) = doc_with_image(t.path());
        let target = t.path().join("out.textpack");
        let work_root = t.path().join("work");
        let b = build(&target, &text, Some(&base), false, &plain, &work_in(&work_root)).unwrap();
        let work = b.work.as_ref().unwrap().path().to_path_buf();
        assert!(work.is_dir());
        drop(b);
        // 시험 작업 폴더는 앱 작업 폴더 뿌리 밖이라 지우지 않는다 — 대신 zip 을 확인한다
        let mut z = zip::ZipArchive::new(std::fs::File::open(&target).unwrap()).unwrap();
        let names: Vec<String> = (0..z.len()).map(|i| z.by_index(i).unwrap().name().to_string()).collect();
        assert!(names.contains(&"out.textbundle/text.md".to_string()) && names.contains(&"out.textbundle/info.json".to_string()), "{names:?}");
        assert!(names.contains(&"out.textbundle/assets/그림 1.png".to_string()), "{names:?}");
        let mut s = String::new();
        z.by_name("out.textbundle/text.md").unwrap().read_to_string(&mut s).unwrap();
        assert!(s.contains("assets/그림%201.png"));
        // 풀면 같은 모양
        let l = bundle::extract_pack(&target, &t.path().join("again")).unwrap();
        assert_eq!(l.inner, "out.textbundle");
        assert_eq!(std::fs::read(l.root.join("assets/그림 1.png")).unwrap(), [7, 7]);
    }

    #[test]
    fn rebuilding_from_a_bundle_takes_only_inside_images() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("받은.textbundle");
        std::fs::create_dir_all(src.join("assets")).unwrap();
        std::fs::write(src.join("assets/in.png"), b"in").unwrap();
        std::fs::write(t.path().join("secret.png"), b"s").unwrap();
        let text = "![a](assets/in.png)\n![b](../secret.png)\n";
        let target = t.path().join("다시.textbundle");
        let b = build(&target, text, Some(&src), true, &plain, &work_in(t.path())).unwrap();
        assert_eq!(b.copied, 1);
        assert!(b.text.contains("![b](../secret.png)"), "바깥 그림은 옮기지 않는다: {}", b.text);
        assert!(!target.join("assets/secret.png").exists());
    }

    #[test]
    fn plain_folder_is_not_overwritten() {
        let t = tempfile::tempdir().unwrap();
        let target = t.path().join("내 자료.textbundle");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("중요.xlsx"), b"keep").unwrap();
        assert!(matches!(build(&target, "x", None, false, &plain, &work_in(t.path())), Err(BundleError::NotBundle)));
        assert!(target.join("중요.xlsx").is_file());
    }

    /// 검토 2: 같은 파일·「아래」 판정은 표기만 다른 경로(대소문자, 정션·심볼릭 링크 너머)도 같은 것으로 본다. 없는 경로는 글자 비교만.
    #[test]
    fn alias_spellings_are_the_same_file_and_inside() {
        let t = tempfile::tempdir().unwrap();
        let real = t.path().join("real");
        let bundle = real.join("x.textbundle");
        std::fs::create_dir_all(&bundle).unwrap();
        std::fs::write(bundle.join("text.md"), "x").unwrap();
        assert!(is_inside(&bundle.join("text.md"), &bundle) && is_inside(&bundle, &bundle));
        assert!(!is_inside(&real.join("x.textbundle2").join("text.md"), &bundle), "이름 앞부분만 같은 형제는 아니다");
        assert!(!is_inside(&real.join("other.md"), &bundle));
        if cfg!(windows) {
            // 전에는 `Path::starts_with` 글자 비교라 대소문자만 달라도 놓쳤다
            assert!(is_inside(&real.join("X.TEXTBUNDLE").join("TEXT.MD"), &bundle));
            assert!(same_file(&real.join("X.TEXTBUNDLE"), &bundle));
        }
        // 없는 경로: 글자 비교만
        assert!(same_file(&real.join("없음.textpack"), &real.join("없음.textpack")));
        assert!(!same_file(&real.join("없음.textpack"), &real.join("다른.textpack")));
        let link = t.path().join("alias");
        if !alias_dir_for_test(&real, &link) {
            eprintln!("폴더 별칭(정션·심볼릭 링크)을 만들 수 없어 그 부분은 건너뜀");
            return;
        }
        let via = link.join("x.textbundle");
        assert!(!same_path(&via, &bundle), "글자로는 다른 경로");
        assert!(same_file(&via, &bundle), "실제로는 같은 묶음");
        assert!(is_inside(&bundle.join("text.md"), &via), "원본 본문이 그 묶음 안이다");
        assert!(!same_file(&link.join("없음.textbundle"), &bundle));
    }

    #[test]
    fn bundle_extension_is_added_when_missing() {
        assert_eq!(with_bundle_ext(PathBuf::from("d/a"), "textpack"), PathBuf::from("d/a.textpack"));
        assert_eq!(with_bundle_ext(PathBuf::from("d/a.md"), "textbundle"), PathBuf::from("d/a.textbundle"));
        assert_eq!(with_bundle_ext(PathBuf::from("d/a.textpack"), "textbundle"), PathBuf::from("d/a.textpack"));
        assert_eq!(with_bundle_ext(PathBuf::from("d/a.txt"), "textpack"), PathBuf::from("d/a.txt"));
    }
}
