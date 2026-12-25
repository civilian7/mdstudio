//! 패키지(MSIX) 실행 판별과 그에 딸린 작은 규칙들(Microsoft Store 정책 7.20).
//!
//! - [`is_packaged`]: 패키지 신원을 갖고 실행 중인가(GPUI 포크 `has_package_identity` 와 같은 방식).
//! - [`desktop_integration`]·[`updater_enabled`]: 데스크톱 통합·앱 안 업데이트를 켤 실행인가(패키지 밖이면 켠다). 예전에는 Cargo 기능
//!   `desktop-integration`·`updater` 로 판마다 exe 를 따로 빌드했으나 2026-11-22 사용자 결정으로 실행 때 고른다 — exe 하나로 zip 판과
//!   MSIX 판을 함께 만든다(docs/94 4.1절).
//! - [`bridge_path`]: MCP 다리(`MDStudio.MCP.exe` — cargo 결과 `lumi-mcp-bridge.exe` 를 배포 단계에서 이름 바꿈) 실행 경로의
//!   **유일한 출처**. 패키지로 설치되면 `WindowsApps\<이름>_<판>_…` 의 실제 경로가 판마다 바뀌고 바깥 프로세스가 직접 실행하지 못할
//!   수 있어서, 매니페스트가 선언한 실행 별칭(`%LOCALAPPDATA%\Microsoft\WindowsApps\MDStudio.MCP.exe`)을 돌려준다.
//! - [`startup_failure_text`]·[`show_startup_failure`]: 창이 뜨기 전 치명 오류를 사용자에게 보인다(10.4.1, GUI 서브시스템이라
//!   `eprintln!` 만으로는 아무것도 보이지 않는다).

use std::path::{Path, PathBuf};

/// MSIX 패키지로 실행 중인가. 한 번만 계산한다. Windows 가 아니면 늘 `false`.
pub(crate) fn is_packaged() -> bool {
    static PACKAGED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *PACKAGED.get_or_init(detect)
}

/// 데스크톱 통합을 켤 실행인가 = 패키지(MSIX) 밖. 켜지는 것: 파일 연결(시작 때 묻기·설정 「파일 연결」·명령 `tools.file_assoc`·
/// `lumimd:` 등록 — HKCU 레지스트리), D2Coding 시스템 글꼴 설치 묻기, 설정 > MCP 「AI 앱 연결」 [등록](다른 앱 설정 파일 고치기)·
/// 시작 때 옛 등록 자동 갱신. 패키지 실행(Microsoft Store 판)은 모두 끈다 — 매니페스트·스토어 몫이거나 패키지 밖을 건드리는 일이다
/// (docs/94 4.1절 4~6).
///
/// 시험도 같은 판단이라 기본이 zip 판이다. 스토어 판을 보는 시험은 [`set_desktop_integration_for_test`]`(false)` 로 끈다
/// (시나리오는 머리 `requires = "packaged"`).
pub(crate) fn desktop_integration() -> bool {
    #[cfg(test)]
    if let Some(on) = TEST_OVERRIDE.with(std::cell::Cell::get) {
        return on;
    }
    !is_packaged()
}

/// 앱 안 업데이트(도움말 > 업데이트 확인·시작 확인·설정 「업데이트」·`--apply-update` 보조 모드, docs/93 M11)를 켤 실행인가.
/// [`desktop_integration`] 과 같은 값 — 패키지 판은 스토어가 업데이트한다.
pub(crate) fn updater_enabled() -> bool {
    desktop_integration()
}

/// 개발·격리 실행인가(디버그 빌드, 또는 `MDSTUDIO_CONFIG_DIR`·`MDSTUDIO_DATA_DIR` 지정). 이런 실행은 **시작할 때 스스로**
/// 사용자의 실제 설정(다른 앱 설정 파일·레지스트리)에 손대거나 묻지 않는다 — `font_install::allowed` 와 같은 규칙.
/// 사용자가 누르는 [등록]·[적용]은 막지 않는다.
pub(crate) fn dev_or_isolated_run() -> bool {
    cfg!(debug_assertions) || std::env::var_os("MDSTUDIO_CONFIG_DIR").is_some() || std::env::var_os("MDSTUDIO_DATA_DIR").is_some()
}

#[cfg(test)]
thread_local! {
    static TEST_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// 시험용: 이 스레드에서 [`desktop_integration`]·[`updater_enabled`] 값을 바꾼다(`true` = 패키지 밖 zip 판, `false` = 스토어
/// 판). 돌려받은 값이 사라지면 원래대로. 앱을 띄우기(`start`) **전에** 부른다 — 명령 등록이 그때 값을 본다. GPUI 시험은 한 스레드에서 돌아 다른
/// 시험과 섞이지 않는다.
#[cfg(test)]
#[must_use]
pub(crate) fn set_desktop_integration_for_test(on: bool) -> TestOverride {
    TestOverride(TEST_OVERRIDE.with(|c| c.replace(Some(on))))
}

#[cfg(test)]
pub(crate) struct TestOverride(Option<bool>);

#[cfg(test)]
impl Drop for TestOverride {
    fn drop(&mut self) {
        TEST_OVERRIDE.with(|c| c.set(self.0));
    }
}

#[cfg(windows)]
fn detect() -> bool {
    use windows_sys::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
    use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
    let mut len: u32 = 0;
    // 버퍼 없이 길이만 묻는다: 패키지면 ERROR_INSUFFICIENT_BUFFER, 아니면 APPMODEL_ERROR_NO_PACKAGE
    let r = unsafe { GetCurrentPackageFullName(&mut len, std::ptr::null_mut()) };
    r == ERROR_INSUFFICIENT_BUFFER
}

#[cfg(not(windows))]
fn detect() -> bool {
    false
}

/// 다리 배포 이름(`<앱>.<모듈>`). `tools\build\mdstudio-dist.ps1` 이 cargo 결과
/// `mdstudio-mcp.exe`(공용 크레이트 `crates/net/mcp-bridge` 의 MDStudio 판 바이너리 — 동작은 SQLStudio 의 `lumi-mcp-bridge` 와
/// 같고 아이콘·파일 설명만 MDStudio)를 이 이름으로 바꿔 exe 옆에 둔다.
pub(crate) fn bridge_file_name() -> &'static str {
    if cfg!(windows) { "MDStudio.MCP.exe" } else { "MDStudio.MCP" }
}

/// cargo 가 만드는 다리 이름. 디버그 빌드의 개발 실행·시험만 더 찾는다(`cargo build -p lumi-mcp-bridge`).
pub(crate) fn cargo_bridge_file_name() -> &'static str {
    if cfg!(windows) { "mdstudio-mcp.exe" } else { "mdstudio-mcp" }
}

/// 이름을 바꾸기 전 판이 배포한 다리 이름. 그 판이 남긴 바깥 앱 등록(`mcp_connect` 옛 등록 갱신)을 알아보는 데만 쓴다.
pub(crate) fn legacy_bridge_file_name() -> &'static str {
    if cfg!(windows) { "lumi-mcp-bridge.exe" } else { "lumi-mcp-bridge" }
}

/// 실행 파일 옆에서 찾는 곳(차례대로, 순수 함수). 배포 판은 `MDStudio.MCP.exe` 한 이름뿐. `dev`(디버그 빌드)만 cargo 이름을
/// exe 폴더와 — 시험·예제 exe 가 `deps`·`examples` 안에 있으면 — 그 위 폴더에서 더 본다.
pub(crate) fn bridge_candidates(exe_dir: &Path, dev: bool) -> Vec<PathBuf> {
    let mut out = vec![exe_dir.join(bridge_file_name())];
    if dev {
        out.push(exe_dir.join(cargo_bridge_file_name()));
        if exe_dir.file_name().is_some_and(|n| n == "deps" || n == "examples")
            && let Some(parent) = exe_dir.parent()
        {
            out.push(parent.join(cargo_bridge_file_name()));
        }
    }
    out
}

/// 다리 실행 경로(순수 함수). 패키지이고 `LOCALAPPDATA` 가 있으면 실행 별칭, 아니면 실행 파일 옆([`bridge_candidates`] 가운데
/// `exists` 가 참인 첫 곳, 없으면 배포 이름 — 없다는 안내에 그 경로가 나온다).
pub(crate) fn bridge_path_for(packaged: bool, exe_dir: &Path, local_app_data: Option<&Path>, dev: bool, exists: impl Fn(&Path) -> bool) -> PathBuf {
    match (packaged, local_app_data) {
        (true, Some(lad)) if !lad.as_os_str().is_empty() => lad.join("Microsoft").join("WindowsApps").join(bridge_file_name()),
        _ => {
            let all = bridge_candidates(exe_dir, dev);
            all.iter().find(|p| exists(p)).cloned().unwrap_or_else(|| all[0].clone())
        }
    }
}

/// 이 프로세스의 다리 실행 경로. 실행 파일 위치를 모르면 이름만.
pub(crate) fn bridge_path() -> PathBuf {
    let lad = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    match std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        Some(dir) => bridge_path_for(is_packaged(), &dir, lad.as_deref(), cfg!(debug_assertions), |p| p.is_file()),
        None => bridge_file_name().into(),
    }
}

/// 시작 실패 안내 문구(순수 함수): 요구 사항 + 실제 이유를 한국어·영어 두 줄로. `korean_first` 면 한국어가 먼저.
pub(crate) fn startup_failure_text(reason: &str, korean_first: bool) -> String {
    let ko = format!(
        "MDStudio 를 시작하지 못했습니다.\nWindows 10 버전 1809 이상(64비트)과 DirectX 10.1 이상을 지원하는 그래픽 드라이버가 필요합니다.\n오류: {reason}"
    );
    let en = format!(
        "MDStudio could not start.\nRequires Windows 10 version 1809 or later (64-bit) and a graphics driver that supports DirectX 10.1.\nError: {reason}"
    );
    if korean_first { format!("{ko}\n\n{en}") } else { format!("{en}\n\n{ko}") }
}

#[cfg(windows)]
fn ui_is_korean() -> bool {
    // LANG_KOREAN = 0x12(언어 ID 의 아래 10비트)
    (unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3ff) == 0x12
}

/// 창이 뜨기 전 치명 오류를 사용자에게 보인다. Windows(시험 빌드 제외)는 메시지 상자, 그 밖은 `eprintln!`.
/// 호출한 쪽이 이어서 종료한다.
pub(crate) fn show_startup_failure(reason: &str) {
    #[cfg(all(windows, not(test)))]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
        let (title, text) = (wide("MDStudio"), wide(&startup_failure_text(reason, ui_is_korean())));
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR) };
    }
    eprintln!("MDStudio: {reason}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_path_unpackaged_is_next_to_exe() {
        let p = bridge_path_for(false, Path::new("C:/app"), Some(Path::new("C:/Users/x/AppData/Local")), false, |_| true);
        assert_eq!(p, Path::new("C:/app").join(bridge_file_name()));
        if cfg!(windows) {
            assert_eq!(bridge_file_name(), "MDStudio.MCP.exe");
        }
    }

    #[test]
    fn bridge_path_packaged_uses_execution_alias() {
        let p = bridge_path_for(true, Path::new("C:/app"), Some(Path::new("C:/Users/x/AppData/Local")), false, |_| false);
        assert_eq!(p, Path::new("C:/Users/x/AppData/Local").join("Microsoft").join("WindowsApps").join(bridge_file_name()));
    }

    #[test]
    fn bridge_path_packaged_without_local_app_data_falls_back() {
        assert_eq!(bridge_path_for(true, Path::new("C:/app"), None, false, |_| false), Path::new("C:/app").join(bridge_file_name()));
        assert_eq!(bridge_path_for(true, Path::new("C:/app"), Some(Path::new("")), false, |_| false), Path::new("C:/app").join(bridge_file_name()));
    }

    /// 릴리스는 exe 옆 배포 이름 하나만. 디버그만 cargo 이름을 exe 폴더·(`deps`·`examples` 안이면) 그 위에서 더 본다.
    #[test]
    fn bridge_candidates_release_has_one_name_debug_adds_cargo_name() {
        let release = bridge_candidates(Path::new("C:/t/debug/deps"), false);
        assert_eq!(release, vec![Path::new("C:/t/debug/deps").join(bridge_file_name())]);
        let dev = bridge_candidates(Path::new("C:/t/debug/deps"), true);
        assert_eq!(
            dev,
            vec![
                Path::new("C:/t/debug/deps").join(bridge_file_name()),
                Path::new("C:/t/debug/deps").join(cargo_bridge_file_name()),
                Path::new("C:/t/debug").join(cargo_bridge_file_name()),
            ]
        );
        assert_eq!(bridge_candidates(Path::new("C:/t/debug"), true).len(), 2);
        // 있는 첫 곳, 없으면 배포 이름
        let cargo = Path::new("C:/t/debug").join(cargo_bridge_file_name());
        assert_eq!(bridge_path_for(false, Path::new("C:/t/debug/deps"), None, true, |p| p == cargo), cargo);
        assert_eq!(bridge_path_for(false, Path::new("C:/t/debug/deps"), None, false, |p| p == cargo), Path::new("C:/t/debug/deps").join(bridge_file_name()));
        assert_eq!(bridge_path_for(false, Path::new("C:/t/debug/deps"), None, true, |_| false), Path::new("C:/t/debug/deps").join(bridge_file_name()));
    }

    #[test]
    fn startup_failure_text_has_both_languages_and_reason() {
        let ko = startup_failure_text("device lost", true);
        let en = startup_failure_text("device lost", false);
        for t in [&ko, &en] {
            assert!(t.contains("Windows 10 버전 1809 이상(64비트)과 DirectX 10.1 이상을 지원하는 그래픽 드라이버가 필요합니다."));
            assert!(t.contains("Requires Windows 10 version 1809 or later (64-bit) and a graphics driver that supports DirectX 10.1."));
            assert!(t.contains("device lost"));
        }
        assert!(ko.find("시작하지 못했습니다").unwrap() < ko.find("could not start").unwrap());
        assert!(en.find("could not start").unwrap() < en.find("시작하지 못했습니다").unwrap());
    }

    #[test]
    fn not_packaged_in_tests() {
        assert!(!is_packaged());
    }

    /// 패키지 밖(시험)은 켜짐, 덮어쓰기는 이 스레드에서만·돌려받은 값이 사라질 때까지.
    #[test]
    fn desktop_integration_follows_package_and_test_override() {
        assert!(desktop_integration() && updater_enabled());
        {
            let _store = set_desktop_integration_for_test(false);
            assert!(!desktop_integration() && !updater_enabled());
            std::thread::spawn(|| assert!(desktop_integration(), "다른 스레드는 기본값")).join().unwrap();
            {
                let _zip = set_desktop_integration_for_test(true);
                assert!(desktop_integration());
            }
            assert!(!desktop_integration());
        }
        assert!(desktop_integration());
    }
}
