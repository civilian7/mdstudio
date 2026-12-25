//! 로컬 파일을 OS 기본 앱으로 여는 관문 하나(docs/93 H1·H2). 문서 링크 따라가기·본문 그림 메뉴·목차 그림 열기가 함께 쓴다.
//!
//! 차례(docs/93 1단계 재점검):
//! 1. 어휘 정규화(`os_open::normalize`) — 판정도 OS 에 넘기는 것도 정규화한 경로(`evil.bat/x/..` 는 거절).
//! 2. `os_open::decide`(디스크를 보지 않는다): UNC·장치 경로, 문서 폴더·탐색기 뿌리 밖 → 열지 않고 알린다.
//! 3. 기준 폴더 아래 마디에 심볼릭 링크·정션이 있으면 거절(`preview::through_link`) — 디스크를 보기 **전에**
//!    (`is_file()`·`canonicalize` 는 링크를 따라가므로 UNC 를 가리키는 정션이면 그 자체로 SMB 접속).
//! 4. 실제 경로(`canonicalize`: 8.3 짧은 이름 → 긴 이름, 끝 점 정리)가 기준 폴더 아래인지 다시 보고, 그 이름으로 판정한다.
//! 5. 폴더는 열지 않고 보이기만, 허용 목록 형식(그림·PDF·문서·미디어)만 OS 기본 앱으로, 나머지는 폴더에서 보이며 알린다.

use std::path::{Path, PathBuf};

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;
use lumi_i18n::t;
use md_studio_nav::os_open::{self, OsOpen};
use md_studio_nav::resolve;

use crate::area::AreaHandle;

/// 문서·네트워크에서 온 주소를 OS(브라우저·메일 앱)로 넘겨도 되는가 — 되면 앞뒤 공백을 뗀 주소. 웹(`http`·`https`)·메일(`mailto`)만,
/// 제어 문자·`"`·공백이 든 주소는 거절한다: Windows 에서는 `ShellExecuteW("open", 주소)` 로 넘어가므로 따옴표·줄바꿈·공백이 뜻을
/// 바꾸지 못하게 한다. 포크 TextView 의 `default_openable_url` 과 같은 규칙에 공백 거절을 더했다(공백은 `%20` 으로 적는다).
/// 앱에서 문서·네트워크에서 온 주소를 여는 곳은 모두 [`open_url`] 만 쓴다(docs/93 재점검 5).
pub(crate) fn openable_url(url: &str) -> Option<&str> {
    let url = url.trim();
    if url.chars().any(|c| c.is_control() || c == '"' || c.is_whitespace()) {
        return None;
    }
    let (scheme, rest) = url.split_once(':')?;
    let ok = match scheme.to_ascii_lowercase().as_str() {
        "http" | "https" => rest.starts_with("//") && rest.len() > 2,
        "mailto" => !rest.is_empty(),
        _ => false,
    };
    ok.then_some(url)
}

/// [`openable_url`] 을 통과한 주소만 OS 로 연다. 열었으면 `true`(거절이면 부르는 쪽이 알린다).
pub(crate) fn open_url(url: &str, cx: &mut App) -> bool {
    match openable_url(url) {
        Some(u) => {
            cx.open_url(u);
            true
        }
        None => false,
    }
}

/// 스토어 앱의 「다운로드 및 업데이트」 화면 주소. **고정 상수만** 연다 — `openable_url` 의 허용 목록(http·https·mailto)에 이 스킴을 더하지 않는다
/// (사용자·문서가 준 주소가 `ms-windows-store:` 로 OS 에 넘어가지 못하게). 스토어 판의 「업데이트 확인(Microsoft Store)」 전용.
pub(crate) const STORE_UPDATES_URL: &str = "ms-windows-store://downloadsandupdates";

/// 스토어의 「다운로드 및 업데이트」 화면을 연다(스토어 판이 스스로 업데이트를 내려받지 않고 스토어에 맡긴다 — docs/96·정책 10.2).
pub(crate) fn open_store_updates(cx: &mut App) {
    cx.open_url(STORE_UPDATES_URL);
}

/// 문서 폴더와 탐색기 뿌리(문서를 품은 뿌리, 없으면 첫 뿌리). `doc` 를 주면 그 폴더(미리보기가 제 문서 폴더를 준다),
/// 없으면 지금 탭 문서의 폴더.
pub(crate) fn context(doc: Option<PathBuf>, cx: &App) -> (Option<PathBuf>, Option<PathBuf>) {
    let doc = doc.or_else(|| AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab()).and_then(|t| t.read(cx).path().and_then(Path::parent).map(Path::to_path_buf)));
    let roots: Vec<PathBuf> = crate::explorer::state(cx).0.into_iter().map(PathBuf::from).filter(|p| p.is_dir()).collect();
    let root = doc.as_ref().and_then(|d| roots.iter().find(|r| resolve::is_under(d, r) || d == *r).cloned()).or_else(|| roots.first().cloned());
    (doc, root)
}

/// 파일 관리자에서 보이기를 바꿔 끼운다(앱 전역 — 시험 플랫폼은 `reveal_path` 가 없다). 없으면 `App::reveal_path`.
#[derive(Clone)]
pub(crate) struct SystemRevealer(pub std::rc::Rc<dyn Fn(&Path, &mut App)>);
impl Global for SystemRevealer {}

fn reveal(path: &Path, cx: &mut App) {
    match cx.try_global::<SystemRevealer>().cloned() {
        Some(SystemRevealer(f)) => f(path, cx),
        None => cx.reveal_path(path),
    }
}

/// 관문의 디스크 전 단계: 정규화 → 자리 판정 → 링크·정션 검사. 통과하면 (정규화한 경로, 그 경로를 품은 기준 폴더).
/// 디스크는 기준 폴더 아래 마디의 `symlink_metadata` 만 본다(링크를 따라가지 않는다).
fn admit(path: &Path, doc: Option<&Path>, root: Option<&Path>) -> Option<(PathBuf, PathBuf)> {
    let p = os_open::normalize(path)?;
    if os_open::decide(&p, doc, root) == OsOpen::Refuse {
        return None;
    }
    // 품은 기준 폴더(문서 폴더가 먼저) — 그 아래 마디에 링크·정션이 하나라도 있으면 거절
    let base = [doc, root].into_iter().flatten().find(|b| resolve::is_under(&p, b))?;
    let base = os_open::normalize(base).unwrap_or_else(|| base.to_path_buf());
    if crate::preview::through_link(&p, Some(&base)) {
        return None;
    }
    Some((p, base))
}

/// 실제 경로를 얻지 못한 까닭.
#[derive(Debug, PartialEq, Eq)]
enum NoRealPath {
    /// 디스크에 없다(`canonicalize` 실패).
    Missing,
    /// 있지만 실제 자리가 네트워크·장치 경로다 — 매핑된 네트워크 드라이브(`Z:\…` → `\\?\UNC\서버\…`).
    Network,
}

/// `canonicalize` 가 돌려준 경로를 보통 경로로: Windows 의 `\\?\C:\…` 는 `C:\…` 로 되돌리고, `\\?\UNC\…` 등 그 밖(네트워크·장치)은 `None`.
fn plain_real(c: PathBuf) -> Option<PathBuf> {
    let s = c.to_string_lossy();
    let c = match s.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        Some(_) => return None,
        None => c,
    };
    (!md_studio_insert::path_guard::is_network_or_device_path(&c)).then_some(c)
}

/// 실제 경로(`canonicalize`). 없는 파일과 네트워크 위치를 가른다 — 매핑된 네트워크 드라이브의 문서에서 연결 파일을 누르면 예전에는
/// 「찾지 못했습니다」가 나왔다(파일은 있는데). 열지 않는 것은 그대로이고 알림만 사실대로(docs/93 재점검 9).
fn real_path(p: &Path) -> Result<PathBuf, NoRealPath> {
    let c = std::fs::canonicalize(p).map_err(|_| NoRealPath::Missing)?;
    plain_real(c).ok_or(NoRealPath::Network)
}

/// 이 경로를 디스크에 물어도 되는가(OS 열기·보이기 대상인가). 되면 정규화한 경로 — 바깥·UNC·장치 경로·링크를 거친 경로면 `None`.
pub(crate) fn touchable(path: &Path, doc_dir: Option<&Path>, cx: &App) -> Option<PathBuf> {
    let (doc, root) = context(doc_dir.map(Path::to_path_buf), cx);
    admit(path, doc.as_deref(), root.as_deref()).map(|(p, _)| p)
}

/// 관문의 최종 판정(디스크를 본다 — [`admit`] 를 통과한 로컬 경로만).
#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    /// 바깥·UNC·링크·풀 수 없는 경로.
    Refuse,
    Missing,
    /// 폴더 — 열지 않고 보이기만.
    Folder(PathBuf),
    /// 허용 목록 밖 형식 — 폴더에서 보이기.
    Reveal(PathBuf),
    /// OS 기본 앱으로 연다(실제 경로).
    Open(PathBuf),
}

fn judge(path: &Path, doc: Option<&Path>, root: Option<&Path>) -> Verdict {
    let Some((p, base)) = admit(path, doc, root) else { return Verdict::Refuse };
    // 실제 경로: 8.3 짧은 이름(`REPORT~1.SET`)·끝 점이 풀린 이름으로 판정한다. 링크는 위에서 걸렀으므로 기준 폴더 밖으로 나가지 않아야 한다
    let real = match real_path(&p) {
        Ok(real) => real,
        Err(NoRealPath::Missing) => return Verdict::Missing,
        // 매핑된 네트워크 드라이브: 「없음」이 아니라 「네트워크 위치라 열지 않음」(문구 `nav-link-outside`)
        Err(NoRealPath::Network) => return Verdict::Refuse,
    };
    let Ok(real_base) = real_path(&base) else { return Verdict::Refuse };
    if !resolve::is_under(&real, &real_base) {
        return Verdict::Refuse;
    }
    if real.is_dir() {
        return Verdict::Folder(real);
    }
    // macOS Finder 가상본(alias)은 이름이 `pic.png` 여도 LaunchServices 가 가리키는 것(앱일 수도)을 연다 — 보통 파일이라 링크 검사·
    // `canonicalize` 를 지나므로 따로 본다(docs/93 「macOS」)
    if md_studio_insert::path_guard::is_os_openable(&real) && !is_finder_alias(&real) { Verdict::Open(real) } else { Verdict::Reveal(real) }
}

/// macOS Finder 가상본(alias) 파일인가: `com.apple.FinderInfo` 확장 속성의 Finder 플래그(8번째 바이트부터 big-endian u16)에
/// `kIsAlias`(0x8000)가 있다. 이 플래그가 있으면 확장자와 상관없이 형식이 `com.apple.alias-file` 이 된다(맥에서 확인, 2026-11-26).
/// 속성을 읽지 못하면 가상본이 아닌 것으로 본다(보통 파일은 속성이 없다).
#[cfg(target_os = "macos")]
fn is_finder_alias(path: &Path) -> bool {
    use std::ffi::{CString, c_char, c_int, c_void};
    use std::os::unix::ffi::OsStrExt as _;
    unsafe extern "C" {
        fn getxattr(path: *const c_char, name: *const c_char, value: *mut c_void, size: usize, position: u32, options: c_int) -> isize;
    }
    const XATTR_NOFOLLOW: c_int = 0x0001;
    let Ok(p) = CString::new(path.as_os_str().as_bytes()) else { return false };
    let mut info = [0u8; 32];
    // SAFETY: NUL 로 끝나는 경로·이름, 버퍼 크기를 그대로 넘긴다.
    let n = unsafe { getxattr(p.as_ptr(), c"com.apple.FinderInfo".as_ptr(), info.as_mut_ptr().cast(), info.len(), 0, XATTR_NOFOLLOW) };
    n >= 10 && info[8] & 0x80 != 0
}

#[cfg(not(target_os = "macos"))]
fn is_finder_alias(_path: &Path) -> bool {
    false
}

/// 로컬 파일을 OS 기본 앱으로 연다(관문을 거친다). `doc_dir` 가 없으면 지금 탭 문서의 폴더 기준.
pub(crate) fn open_local(path: &Path, doc_dir: Option<PathBuf>, window: &mut Window, cx: &mut App) {
    let (doc, root) = context(doc_dir, cx);
    let name_of = |p: &Path| p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned());
    let name = name_of(path);
    match judge(path, doc.as_deref(), root.as_deref()) {
        Verdict::Refuse => window.push_notification(Notification::warning(t!("nav-link-outside", name = name)), cx),
        Verdict::Missing => window.push_notification(Notification::info(t!("nav-link-missing", name = name)), cx),
        Verdict::Folder(real) => {
            reveal(&real, cx);
            window.push_notification(Notification::info(t!("nav-link-folder", name = name_of(&real))), cx);
        }
        Verdict::Reveal(real) => {
            reveal(&real, cx);
            window.push_notification(Notification::warning(t!("nav-link-risky", name = name_of(&real))), cx);
        }
        Verdict::Open(real) => crate::export::open_with_system(&real, cx),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    #[test]
    fn store_updates_scheme_is_a_fixed_constant_and_never_generally_openable() {
        assert_eq!(super::STORE_UPDATES_URL, "ms-windows-store://downloadsandupdates");
        assert!(super::openable_url(super::STORE_UPDATES_URL).is_none(), "스토어 스킴은 일반 관문 허용 목록에 없다(문서·사용자가 준 주소로는 못 연다)");
        assert!(super::openable_url("ms-windows-store://pdp/?productid=x").is_none());
    }

    /// 재점검 9: 실제 경로가 네트워크 위치(매핑된 드라이브 → `\\?\UNC\…`)면 「없음」이 아니라 「네트워크」로 가른다 — 관문은 거절
    /// (문구 「문서 폴더 밖이나 네트워크 경로의 파일은 열지 않습니다」)로 답한다. 없는 파일은 그대로 「찾지 못했습니다」.
    #[test]
    #[cfg(windows)]
    fn mapped_network_targets_are_refused_not_reported_missing() {
        use super::{NoRealPath, Verdict, judge, plain_real, real_path};
        use std::path::PathBuf;
        assert_eq!(plain_real(PathBuf::from(r"\\?\C:\docs\a.png")), Some(PathBuf::from(r"C:\docs\a.png")));
        assert_eq!(plain_real(PathBuf::from(r"C:\docs\a.png")), Some(PathBuf::from(r"C:\docs\a.png")));
        for net in [r"\\?\UNC\server\share\docs\a.png", r"\\server\share\a.png", r"\\?\Volume{0a0a0a0a-0000-0000-0000-000000000000}\a.png", r"\\.\pipe\x"] {
            assert_eq!(plain_real(PathBuf::from(net)), None, "{net}");
        }
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.png");
        std::fs::write(&file, [1u8]).unwrap();
        assert!(real_path(&file).is_ok());
        assert_eq!(real_path(&dir.path().join("none.png")), Err(NoRealPath::Missing));
        // 관문 판정: 있는 파일은 열고, 없는 파일은 「없음」
        assert!(matches!(judge(&file, Some(dir.path()), None), Verdict::Open(_)));
        assert_eq!(judge(&dir.path().join("none.png"), Some(dir.path()), None), Verdict::Missing);
    }

    /// macOS 에서 실행·설치로 이어지는 형식(앱·스크립트·설치 묶음·디스크 이미지·인터넷 위치·자동화)은 어느 OS 에서든 열지 않는다 —
    /// 파일은 폴더에서 보이기, 묶음 폴더(`.app`·`.workflow`·`.pkg` 묶음)는 폴더로 보이기만(Finder 에서 고르기만 하고 띄우지 않는다).
    #[test]
    fn mac_launchable_types_are_revealed_not_opened() {
        use super::{Verdict, judge};
        let dir = tempfile::tempdir().unwrap();
        let w = dir.path();
        let files = [
            "run.command", "a.tool", "s.terminal", "x.scpt", "x.scptd.zip", "x.applescript", "i.pkg", "i.mpkg", "d.dmg", "w.webloc", "w.inetloc", "w.fileloc",
            "j.jar", "p.mobileconfig", "s.shortcut", "run.sh", "z.zsh", "f.fish", "noext",
        ];
        for f in files {
            std::fs::write(w.join(f), b"#!/bin/sh\n").unwrap();
            let v = judge(&w.join(f), Some(w), None);
            assert!(matches!(v, Verdict::Reveal(_)), "{f}: {v:?}");
        }
        for d in ["Calc.app", "Flow.workflow", "Setup.pkg", "Pane.prefPane", "Shot.saver", "Lib.bundle"] {
            std::fs::create_dir_all(w.join(d).join("Contents")).unwrap();
            let v = judge(&w.join(d), Some(w), None);
            assert!(matches!(v, Verdict::Folder(_)), "{d}: {v:?}");
            // 묶음 안의 실행 파일(확장자 없음)도 열지 않는다
            std::fs::write(w.join(d).join("Contents").join("run"), b"x").unwrap();
            assert!(matches!(judge(&w.join(d).join("Contents").join("run"), Some(w), None), Verdict::Reveal(_)), "{d}");
        }
        std::fs::write(w.join("pic.png"), [1u8]).unwrap();
        assert!(matches!(judge(&w.join("pic.png"), Some(w), None), Verdict::Open(_)));
    }

    /// macOS Finder 가상본(alias)은 이름이 `pic.png` 여도 열지 않는다(LaunchServices 가 가리키는 앱을 띄운다) — 폴더에서 보이기만.
    /// 가상본은 보통 파일 + `com.apple.FinderInfo` 의 `kIsAlias` 플래그다(그 플래그를 `xattr` 로 붙여 만든다, 아무것도 실행하지 않는다).
    #[test]
    #[cfg(target_os = "macos")]
    fn finder_aliases_with_harmless_names_are_not_opened() {
        use super::{Verdict, is_finder_alias, judge};
        let dir = tempfile::tempdir().unwrap();
        let w = dir.path();
        let alias = w.join("pic.png");
        std::fs::write(&alias, b"book\0\0\0\0mark\0\0\0\0").unwrap();
        let plain = w.join("plain.png");
        std::fs::write(&plain, [1u8]).unwrap();
        // Finder 정보 32바이트: 종류·만든이 4+4, Finder 플래그 0x8000(kIsAlias)
        let info = format!("666170614d414353{}{}", "8000", "0".repeat(44));
        assert_eq!(info.len(), 64);
        let ok = std::process::Command::new("/usr/bin/xattr").args(["-wx", "com.apple.FinderInfo", &info]).arg(&alias).status().is_ok_and(|s| s.success());
        assert!(ok, "xattr");
        assert!(is_finder_alias(&alias));
        assert!(!is_finder_alias(&plain));
        assert!(matches!(judge(&alias, Some(w), None), Verdict::Reveal(_)), "가상본은 열지 않는다");
        assert!(matches!(judge(&plain, Some(w), None), Verdict::Open(_)));
    }

    /// 주소 관문: 웹·메일만, 따옴표·제어 문자·공백 든 주소는 거절(ShellExecute 인자 주입 막기). 판정한 값은 앞뒤 공백을 뗀 것.
    #[test]
    fn openable_url_rejects_quotes_controls_and_spaces() {
        use super::openable_url as ok;
        assert_eq!(ok("https://example.com/a?b=1#c"), Some("https://example.com/a?b=1#c"));
        assert_eq!(ok("  HTTP://example.com \n"), Some("HTTP://example.com"));
        assert_eq!(ok("mailto:a@b.c?subject=x%20y"), Some("mailto:a@b.c?subject=x%20y"));
        for bad in [
            "https://example.com/\" & calc.exe",
            "https://example.com/\"",
            "https://example.com/a b",
            "https://example.com/a\tb",
            "https://example.com/a\r\nb",
            "https://example.com/a\u{0}b",
            "https://example.com/a\u{3000}b",
            "mailto:a@b.c?subject=hello world",
            "http:",
            "http://",
            "https:/example.com",
            "mailto:",
            "file:///C:/Windows/System32/calc.exe",
            "javascript:alert(1)",
            "ms-msdt:/id",
            "search-ms:query=x",
            r"C:\Windows\calc.exe",
            r"\\host\share",
            "example.com",
            "",
        ] {
            assert_eq!(ok(bad), None, "{bad:?}");
        }
    }

    /// gpui SVG 렌더러(포크 `svg_renderer.rs`)는 `<image href>` 의 파일 경로를 읽지 않고 data: 만 푼다(docs/93 H4) —
    /// TextView 의 `data:image/svg+xml` 그림이 디스크·UNC 를 읽지 못하게.
    #[test]
    fn svg_image_href_reads_data_urls_but_not_files() {
        use gpui_kit::SvgRenderer;
        let red = r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="red"/></svg>"#;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("red.svg");
        std::fs::write(&file, red).unwrap();
        let alpha = |href: &str| -> u32 {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="8" height="8"><image width="8" height="8" xlink:href="{href}"/></svg>"#
            );
            let r = SvgRenderer::new(Arc::new(()));
            let img = r.render_single_frame(svg.as_bytes(), 1.0).unwrap();
            img.as_bytes(0).unwrap().chunks_exact(4).map(|p| p[3] as u32).sum()
        };
        let path = file.to_string_lossy().replace('\\', "/");
        assert_eq!(alpha(&path), 0, "파일 경로 href 는 읽지 않는다");
        use base64::Engine as _;
        let data = format!("data:image/svg+xml;base64,{}", base64::engine::general_purpose::STANDARD.encode(red));
        assert!(alpha(&data) > 0, "data: 그림은 그대로 그린다");
    }
}
