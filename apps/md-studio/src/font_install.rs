//! 번들 글꼴 D2Coding(OFL-1.1)과 시스템 설치(2026-11-10 사용자 지시: 시스템에 없으면 앱 시작 때 확인하고 자동 설치).
//!
//! 앱 화면은 실행 파일에 든 글꼴을 직접 싣는다([`load_bundled`]) — 설치와 무관하게 편집기·미리보기의 고정폭 글꼴이 D2Coding 이다
//! (한글이 영문 칸의 정확히 두 배라 괘선 표·트리의 세로줄이 맞는다). 그런데 **이 프로그램 밖**에서는 그 글꼴이 없으면 줄이
//! 어긋난다: PDF 내보내기(시스템 글꼴에서 고정폭을 찾는다), 내보낸 HTML·Word·한글 문서를 여는 다른 프로그램, 같은 `.md` 를 여는
//! 다른 편집기. 그래서 시작할 때 시스템에 D2Coding 이 있는지 보고, 없으면 **설치할지 물은 뒤**([`ask`] — [설치]·[나중에]·[다시 묻지
//! 않음]) 지금 사용자 몫으로 설치한다(관리자 권한 없음):
//!
//! | OS | 파일 | 등록 |
//! |---|---|---|
//! | Windows | `%LOCALAPPDATA%\Microsoft\Windows\Fonts\D2Coding-*.ttf` | `HKCU\Software\Microsoft\Windows NT\CurrentVersion\Fonts` + 열린 프로그램에 알림(`WM_FONTCHANGE`) |
//! | macOS | `~/Library/Fonts/D2Coding-*.ttf` | 폴더에 두면 된다 |
//! | Linux | `~/.local/share/fonts/D2Coding-*.ttf` | 폴더에 두면 된다(fontconfig 가 다음 조회 때 읽는다) |
//!
//! 한국어 화면일 때만 한다(다른 언어는 설치하지 않는다). 확인·복사는 배경 스레드에서 한다(시작을 늦추지 않는다). 설치했으면 알림 한 번. [다시 묻지 않음] = 설정 파일
//! `[files] font_install_off = true`. 시험·화면 확인 실행(`MDSTUDIO_CONFIG_DIR`·`MDSTUDIO_DATA_DIR` 지정)과 디버그 빌드는
//! 설치하지 않는다 — 개발 PC 의 글꼴 폴더를 건드리지 않는다(`MDSTUDIO_FONT_INSTALL=1` 이면 한다).
//!
//! **시스템 설치(묻기·복사·등록)는 패키지 밖 실행에서만**(2026-11-15 docs/94 4.1절, 2026-11-22 실행 때 판단 —
//! [`crate::package::desktop_integration`]): MSIX 패키지로 실행 중이면(Microsoft Store 판) 패키지 밖 글꼴 폴더·레지스트리를 건드리지
//! 않는다 — 번들 글꼴 싣기([`load_bundled`])와 화면 언어별 고정폭 글꼴([`watch_locale_font`])만 남는다. zip 판·디버그 실행은 켠다.

use std::path::{Path, PathBuf};

use gpui_kit::App;
use gpui_kit::component::button::Button;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{WindowExt as _, v_flex};
use gpui_kit::{AppContext as _, ParentElement as _, Styled as _, Window};
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth};

/// 번들 글꼴 파일 이름 — 설치 폴더 `resources\fonts`(원본은 SQLStudio 와 같은 `apps/sql-studio/assets/fonts`). 실행 파일에는 넣지 않는다
/// (8.46MB, 2026-11-20 docs/94 12.7 — 예전에는 `include_bytes!`).
pub(crate) const FILE_NAMES: [&str; 2] = ["D2Coding-Regular.ttf", "D2Coding-Bold.ttf"];

/// 글꼴 이름(등록 이름·찾기).
const FAMILY: &str = "D2Coding";

/// 읽은 번들 글꼴(이름, 바이트). 한 번 읽어 프로그램이 끝날 때까지 둔다 — 화면(`add_fonts`)과 PDF 내보내기가 같은 바이트를 쓴다.
static BUNDLED: std::sync::OnceLock<Vec<(&'static str, &'static [u8])>> = std::sync::OnceLock::new();
/// 시작 때 미리 읽는 스레드([`prefetch`]).
static PREFETCH: std::sync::Mutex<Option<std::thread::JoinHandle<Vec<(&'static str, &'static [u8])>>>> = std::sync::Mutex::new(None);

/// `dir` 에서 글꼴 파일을 읽는다. 없거나 읽지 못한 파일은 [`crate::resources::report_missing`] 하고 뺀다(시스템 고정폭 글꼴로 대신).
pub(crate) fn read_fonts(dir: Option<&std::path::Path>) -> Vec<(&'static str, &'static [u8])> {
    let Some(dir) = dir else {
        crate::resources::report_missing("resources\\fonts");
        return Vec::new();
    };
    FILE_NAMES
        .iter()
        .filter_map(|name| match map_file(&dir.join(name)) {
            Ok(bytes) => Some((*name, bytes)),
            Err(e) => {
                log::warn!("글꼴 {} 을 읽지 못했다: {e}", dir.join(name).display());
                crate::resources::report_missing(&format!("resources\\fonts\\{name}"));
                None
            }
        })
        .collect()
}

/// 파일을 프로그램이 끝날 때까지 쓸 바이트로(GPUI 글꼴·PDF — 예전에 실행 파일 이미지에 있던 것과 같은 수명).
/// Windows 는 읽기 전용 메모리 매핑(실행 파일 이미지처럼 쓰는 쪽만 읽힌다): 힙에 8.5MB 를 읽어 넘기면 DirectWrite `AddFontFile` 이
/// 약 4ms 더 걸렸다(릴리스 격리 실행 측정, docs/94 12.7). 매핑은 내리지 않는다.
#[cfg(windows)]
fn map_file(path: &std::path::Path) -> std::io::Result<&'static [u8]> {
    use std::os::windows::ffi::OsStrExt as _;
    use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, GetFileSizeEx, OPEN_EXISTING};
    use windows_sys::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_READ, MapViewOfFile, PAGE_READONLY};
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: NUL 로 끝나는 경로를 넘기고, 돌려받은 핸들은 이 함수에서 닫는다. 보기(view)는 닫지 않고 'static 으로 둔다 —
    // 파일은 매핑이 살아 있는 동안 지워지지 않는다(공유 모드에 쓰기·지우기 없음).
    unsafe {
        let file = CreateFileW(wide.as_ptr(), GENERIC_READ, FILE_SHARE_READ, std::ptr::null(), OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, std::ptr::null_mut());
        if file == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error());
        }
        let mut size = 0i64;
        if GetFileSizeEx(file, &mut size) == 0 || size <= 0 {
            let e = std::io::Error::last_os_error();
            CloseHandle(file);
            return Err(if size == 0 { std::io::Error::new(std::io::ErrorKind::InvalidData, "empty file") } else { e });
        }
        let mapping = CreateFileMappingW(file, std::ptr::null(), PAGE_READONLY, 0, 0, std::ptr::null());
        CloseHandle(file);
        if mapping.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        let view = MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0);
        CloseHandle(mapping);
        if view.Value.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        Ok(std::slice::from_raw_parts(view.Value as *const u8, size as usize))
    }
}

#[cfg(not(windows))]
fn map_file(path: &std::path::Path) -> std::io::Result<&'static [u8]> {
    std::fs::read(path).map(|b| &*Box::leak(b.into_boxed_slice()))
}

/// 시작 맨 앞에서: 배경 스레드로 글꼴 파일을 미리 읽는다(설정·명령 등록과 겹쳐 시작 시간이 늘지 않게). [`bundled`] 가 받아 간다.
pub(crate) fn prefetch() {
    let handle = std::thread::Builder::new().name("font-prefetch".into()).spawn(|| read_fonts(crate::resources::dir(crate::resources::Kind::Fonts).as_deref()));
    if let Ok(h) = handle {
        *PREFETCH.lock().unwrap_or_else(|e| e.into_inner()) = Some(h);
    }
}

/// 번들 글꼴(이름, 바이트). 미리 읽기가 있으면 그것을 기다리고, 없으면 지금 읽는다. 없으면 빈 목록.
pub(crate) fn bundled() -> &'static [(&'static str, &'static [u8])] {
    BUNDLED.get_or_init(|| {
        let pending = PREFETCH.lock().unwrap_or_else(|e| e.into_inner()).take();
        match pending.and_then(|h| h.join().ok()) {
            Some(v) => v,
            None => read_fonts(crate::resources::dir(crate::resources::Kind::Fonts).as_deref()),
        }
    })
}

/// 번들 글꼴 바이트만(PDF 내보내기 — `FontSet::system_with`).
pub(crate) fn bundled_bytes() -> Vec<&'static [u8]> {
    bundled().iter().map(|(_, b)| *b).collect()
}

/// 앱 글 시스템에 번들 글꼴을 싣는다(테마가 글꼴을 고르기 전에 — `launch`). 없으면 싣지 않는다 — 테마가 설치된 고정폭 글꼴 후보
/// (Cascadia Mono → Consolas …)를 고른다.
pub(crate) fn load_bundled(cx: &App) {
    let fonts = bundled();
    crate::startup_trace::mark("fonts loaded");
    if fonts.is_empty() {
        return;
    }
    if let Err(e) = cx.text_system().add_fonts(fonts.iter().map(|(_, b)| std::borrow::Cow::Borrowed(*b)).collect()) {
        log::warn!("D2Coding 글꼴을 싣지 못했다: {e}");
    }
}

/// 한국어가 아닌 화면의 고정폭 글꼴 후보(2026-11-10 사용자: 영문 판은 D2Coding 대신 더 흔한 글꼴). OS 에 들어 있는 것만 —
/// Windows 11 의 Cascadia Mono → Consolas, macOS Menlo, Linux DejaVu Sans Mono. 번들·설치는 하지 않는다.
const LATIN_MONO: [&str; 4] = ["Cascadia Mono", "Consolas", "Menlo", "DejaVu Sans Mono"];

/// 화면 언어에 맞는 고정폭 글꼴을 건다: 한국어 = 테마 기본(D2Coding), 그 밖 = [`LATIN_MONO`] 중 설치된 첫 글꼴. 사용자가
/// 설정에서 편집기 글꼴을 골랐으면 손대지 않는다. 테마·언어·설정이 바뀔 때마다 다시 본다(같으면 아무 일 없음).
pub(crate) fn watch_locale_font(cx: &mut App) {
    apply_locale_font(cx);
    cx.observe_global::<gpui_kit::component::Theme>(apply_locale_font).detach();
}

fn apply_locale_font(cx: &mut App) {
    let a = lumi_shell::shell_prefs(cx).appearance.clone();
    let korean = lumi_i18n::global().locale().to_ascii_lowercase().starts_with("ko");
    if !a.editor_font_family.trim().is_empty() || korean {
        // 한국어로 돌아왔으면(또는 사용자가 글꼴을 골랐으면) 우리가 건 글꼴을 거둔다 — 설정의 글꼴(없으면 테마 기본)로
        if cx.has_global::<LatinApplied>() {
            cx.remove_global::<LatinApplied>();
            lumi_theme::set_font_families(cx, Some(&a.ui_font_family), Some(&a.editor_font_family));
        }
        return;
    }
    let current = lumi_theme::mono_font_family(cx);
    // 지금 글꼴이 번들 D2Coding(테마 기본)일 때만 바꾼다 — 이미 바꿨으면 그대로(테마 알림이 돌지 않게)
    if !current.as_ref().eq_ignore_ascii_case(FAMILY) {
        return;
    }
    let Some(want) = LATIN_MONO.iter().find(|f| lumi_theme::is_installed_font(cx, f)) else { return };
    cx.set_global(LatinApplied);
    lumi_theme::set_font_families(cx, Some(&a.ui_font_family), Some(want));
}

/// 언어 때문에 고정폭 글꼴을 바꿔 걸었다(한국어로 돌아오면 거둔다).
struct LatinApplied;
impl gpui_kit::Global for LatinApplied {}

/// 설치 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// 이미 있다.
    Present,
    /// 방금 설치했다(파일을 둔 폴더).
    Installed(PathBuf),
}

/// 지금 사용자 글꼴 폴더.
fn user_font_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Microsoft").join("Windows").join("Fonts"))
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|d| PathBuf::from(d).join("Library").join("Fonts"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|d| PathBuf::from(d).join(".local").join("share")))
            .map(|d| d.join("fonts"))
    }
}

/// 글꼴 폴더들 안에 D2Coding 파일이 있는가(이름으로 — 대소문자 무시, `.ttf`·`.ttc`·`.otf`).
fn file_in(dirs: &[PathBuf]) -> bool {
    dirs.iter().any(|d| {
        std::fs::read_dir(d).is_ok_and(|it| {
            it.flatten().any(|e| {
                let n = e.file_name().to_string_lossy().to_ascii_lowercase();
                n.starts_with("d2coding") && [".ttf", ".ttc", ".otf"].iter().any(|x| n.ends_with(x))
            })
        })
    })
}

/// `reg query` 출력에 D2Coding 등록이 있는가(값 이름 `D2Coding (TrueType)` 등).
pub(crate) fn registry_lists_font(output: &str) -> bool {
    output.lines().any(|l| l.trim_start().to_ascii_lowercase().starts_with("d2coding"))
}

#[cfg(windows)]
const FONTS_KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Fonts";

#[cfg(windows)]
fn reg(args: &[&str]) -> Option<String> {
    use std::os::windows::process::CommandExt as _;
    // 콘솔 창이 번쩍이지 않게(CREATE_NO_WINDOW)
    let out = std::process::Command::new("reg").args(args).creation_flags(0x0800_0000).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// 시스템(모든 사용자·지금 사용자)에 D2Coding 이 설치돼 있는가.
pub(crate) fn installed() -> bool {
    let mut dirs: Vec<PathBuf> = user_font_dir().into_iter().collect();
    #[cfg(windows)]
    {
        for root in ["HKCU", "HKLM"] {
            if reg(&["query", &format!(r"{root}\{FONTS_KEY}")]).is_some_and(|o| registry_lists_font(&o)) {
                return true;
            }
        }
        if let Some(w) = std::env::var_os("WINDIR") {
            dirs.push(PathBuf::from(w).join("Fonts"));
        }
    }
    #[cfg(target_os = "macos")]
    dirs.extend([PathBuf::from("/Library/Fonts"), PathBuf::from("/System/Library/Fonts")]);
    #[cfg(all(unix, not(target_os = "macos")))]
    dirs.extend([PathBuf::from("/usr/share/fonts"), PathBuf::from("/usr/local/share/fonts")]);
    file_in(&dirs)
}

/// 글꼴 파일을 `dir` 에 둔다(같은 크기 파일이 있으면 그대로). 돌려주는 값 = 둔 파일 경로들.
pub(crate) fn copy_files(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let mut out = Vec::new();
    let fonts = bundled();
    if fonts.len() != FILE_NAMES.len() {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "resources\\fonts"));
    }
    for (name, bytes) in fonts {
        let path = dir.join(name);
        if std::fs::metadata(&path).map(|m| m.len()).ok() != Some(bytes.len() as u64) {
            // 쓰다 만 파일이 글꼴로 읽히지 않게 임시 이름으로 쓰고 바꾼다
            let tmp = dir.join(format!("{name}.part"));
            std::fs::write(&tmp, bytes)?;
            std::fs::rename(&tmp, &path)?;
        }
        out.push(path);
    }
    Ok(out)
}

/// 지금 사용자 몫으로 설치한다(이미 있으면 아무 일 없음).
pub(crate) fn ensure_installed() -> Result<Outcome, String> {
    if installed() {
        return Ok(Outcome::Present);
    }
    let dir = user_font_dir().ok_or("no user font folder")?;
    let files = copy_files(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    #[cfg(windows)]
    {
        for (path, label) in files.iter().zip([format!("{FAMILY} (TrueType)"), format!("{FAMILY} Bold (TrueType)")]) {
            let p = path.to_string_lossy().into_owned();
            reg(&["add", &format!(r"HKCU\{FONTS_KEY}"), "/v", &label, "/t", "REG_SZ", "/d", &p, "/f"]).ok_or("registry write failed")?;
            announce(path);
        }
        broadcast();
    }
    #[cfg(not(windows))]
    let _ = files;
    Ok(Outcome::Installed(dir))
}

/// 이 세션에 글꼴을 싣는다(다른 프로그램이 다시 시작하지 않아도 보게).
#[cfg(windows)]
fn announce(path: &Path) {
    use std::os::windows::ffi::OsStrExt as _;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: NUL 로 끝나는 넓은 글자 경로를 넘긴다(호출 동안 살아 있다).
    unsafe {
        windows_sys::Win32::Graphics::Gdi::AddFontResourceW(wide.as_ptr());
    }
}

/// 열린 프로그램들에 글꼴 목록이 바뀌었다고 알린다(기다리지 않는다).
#[cfg(windows)]
fn broadcast() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, SendNotifyMessageW, WM_FONTCHANGE};
    // SAFETY: 매개변수 없는 알림 메시지를 모든 최상위 창에 부친다.
    unsafe {
        SendNotifyMessageW(HWND_BROADCAST, WM_FONTCHANGE, 0, 0);
    }
}

/// 이 실행에서 설치를 해도 되는가: 패키지(스토어) 판이 아니고(환경 변수로도 켜지 않는다), 설정으로 끄지 않았고, 시험·화면 확인
/// 실행이나 디버그 빌드가 아니다.
fn allowed(off: bool) -> bool {
    if off || !crate::package::desktop_integration() {
        return false;
    }
    if std::env::var("MDSTUDIO_FONT_INSTALL").is_ok_and(|v| matches!(v.trim(), "1" | "ask")) {
        return true;
    }
    !cfg!(debug_assertions) && !cfg!(test) && std::env::var_os("MDSTUDIO_CONFIG_DIR").is_none() && std::env::var_os("MDSTUDIO_DATA_DIR").is_none()
}

/// 시작할 때 한 번: 배경에서 시스템에 글꼴이 있는지 보고, 없으면 **설치할지 묻는다**(2026-11-10 사용자: 설치는 사용자 확인을
/// 거친 뒤에). 다른 대화상자(파일 연결 묻기 등)가 떠 있으면 닫힐 때까지 기다린다.
pub(crate) fn check_at_start(cx: &mut App) {
    let off = lumi_shell::app_prefs::<crate::Prefs>(cx).is_some_and(|p| p.files.font_install_off);
    // 한국어 화면일 때만: D2Coding 은 한글 폭(영문의 두 배)을 맞추려는 글꼴이다. 다른 언어 사용자에게는 묻지 않는다
    // (2026-11-10 사용자: 영문 판은 더 흔한 글꼴 — 권고는 Cascadia Mono → Consolas, 따로 설치하지 않음)
    if !allowed(off) || !lumi_i18n::global().locale().to_ascii_lowercase().starts_with("ko") {
        return;
    }
    cx.spawn(async move |cx| {
        // 화면 확인용: `MDSTUDIO_FONT_INSTALL=ask` 면 이미 설치돼 있어도 묻는 창을 띄운다
        let force = std::env::var("MDSTUDIO_FONT_INSTALL").is_ok_and(|v| v.trim() == "ask");
        if cx.background_spawn(async { installed() }).await && !force {
            return;
        }
        // 다른 대화상자가 닫힐 때까지(최대 5분) 기다렸다가 묻는다
        for _ in 0..150 {
            let asked = cx.update(|cx| {
                let Some(handle) = cx.active_window().or_else(|| cx.windows().first().cloned()) else { return true };
                handle
                    .update(cx, |_, window, cx| {
                        if window.has_active_dialog(cx) {
                            return false;
                        }
                        ask(window, cx);
                        true
                    })
                    .unwrap_or(true)
            });
            if asked {
                return;
            }
            cx.background_executor().timer(std::time::Duration::from_secs(2)).await;
        }
    })
    .detach();
}

/// 설치할지 묻는 창: [설치] · [나중에](처음 초점, 다음 시작 때 다시 묻는다) · [다시 묻지 않음](설정에 적는다).
pub(crate) fn ask(window: &mut Window, cx: &mut App) {
    let no_focus = cx.focus_handle();
    let form = dialog_kit::form_dialog("HelpSettings", || t!("font.ask.title").into()).width(DialogWidth::M).enter_submits(false).initial_focus(no_focus.clone());
    form.open(window, cx, move |d, _, cx| {
        d.child(
            v_flex()
                .gap(dialog_kit::row_gap(cx))
                .child(dialog_kit::group(t!("font.ask.instruction", family = FAMILY.to_string()), cx))
                .child(dialog_kit::hint_text(t!("font.ask.body"), cx))
                .child(lumi_shell::chrome::chip("font-ask-never").label(t!("font.ask.never")).build(cx).on_click(|_, window, cx| {
                    lumi_shell::update_app_prefs::<crate::Prefs>(cx, |p| p.files.font_install_off = true);
                    window.close_dialog(cx);
                }))
                .child(
                    dialog_kit::button_row(cx)
                        .ok(Button::new("font-ask-yes").label(t!("common.yes")).on_click(|_, window, cx| {
                            window.close_dialog(cx);
                            install_now(cx);
                        }))
                        .cancel(Button::new("font-ask-later").outline().label(t!("common.no")).with_focus_handle(&no_focus).on_click(|_, window, cx| {
                            window.close_dialog(cx);
                        })),
                ),
        )
    });
}

/// 배경에서 설치하고 결과를 알린다.
fn install_now(cx: &mut App) {
    cx.spawn(async move |cx| {
        let result = cx.background_spawn(async { ensure_installed() }).await;
        cx.update(|cx| {
            crate::with_window(cx, move |window, cx| {
                let n = match &result {
                    Ok(Outcome::Installed(dir)) => {
                        log::info!("D2Coding 글꼴을 설치했다: {}", dir.display());
                        Notification::info(t!("font.installed", family = FAMILY.to_string()))
                    }
                    Ok(Outcome::Present) => Notification::info(t!("font.installed", family = FAMILY.to_string())),
                    Err(e) => {
                        log::warn!("D2Coding 글꼴을 설치하지 못했다: {e}");
                        Notification::warning(t!("font.install_failed", message = e.clone()))
                    }
                };
                window.push_notification(n, cx);
            });
        });
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_output_and_folder_scan() {
        let out = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows NT\\CurrentVersion\\Fonts\r\n    Arial (TrueType)    REG_SZ    arial.ttf\r\n    D2Coding (TrueType)    REG_SZ    C:\\x\\D2Coding-Regular.ttf\r\n";
        assert!(registry_lists_font(out));
        assert!(!registry_lists_font("    Arial (TrueType)    REG_SZ    arial.ttf\r\n    MyD2Coding    REG_SZ    x"));
        let dir = tempfile::tempdir().unwrap();
        assert!(!file_in(&[dir.path().to_path_buf(), dir.path().join("없는 폴더")]));
        // 두 파일을 두고, 다시 불러도 그대로(같은 크기면 다시 쓰지 않는다)
        let files = copy_files(dir.path()).unwrap();
        assert_eq!(files.len(), 2);
        assert!(files.iter().zip(bundled()).all(|(p, (name, bytes))| p.ends_with(name) && std::fs::metadata(p).unwrap().len() == bytes.len() as u64));
        let stamp = std::fs::metadata(&files[0]).unwrap().modified().unwrap();
        copy_files(dir.path()).unwrap();
        assert_eq!(std::fs::metadata(&files[0]).unwrap().modified().unwrap(), stamp);
        assert!(file_in(&[dir.path().to_path_buf()]));
        assert!(!dir.path().join("D2Coding-Regular.ttf.part").exists());
    }

    #[test]
    fn tests_and_opted_out_runs_never_install() {
        assert!(!allowed(true));
        assert!(!allowed(false), "시험 실행은 설치하지 않는다");
    }
}

#[cfg(test)]
mod resource_tests {
    use super::*;

    /// 글꼴은 설치 폴더 `resources\fonts` 에서 읽는다(시험·디버그는 저장소 원본). 없으면 빈 목록 + 재설치 보고 — 죽지 않는다.
    #[test]
    fn fonts_come_from_resources_and_missing_is_not_fatal() {
        let fonts = read_fonts(crate::resources::dir(crate::resources::Kind::Fonts).as_deref());
        assert_eq!(fonts.iter().map(|(n, _)| *n).collect::<Vec<_>>(), FILE_NAMES.to_vec());
        assert!(fonts.iter().all(|(_, b)| b.len() > 1_000_000 && b.starts_with(&[0, 1, 0, 0])), "TrueType 머리");
        assert!(read_fonts(None).is_empty());
        let empty = tempfile::tempdir().unwrap();
        assert!(read_fonts(Some(empty.path())).is_empty());
        assert!(crate::resources::missing().iter().any(|m| m.ends_with("D2Coding-Regular.ttf")));
    }
}
