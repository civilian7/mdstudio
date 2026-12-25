//! 앱 버전: **실행 파일의 버전 정보**(Windows 버전 리소스의 `ProductVersion` — `build.rs` 가 `Cargo.toml` 의 `version` 으로 넣는다)를
//! 읽어 보인다(2026-11-11 사용자 결정 — Delphi 앱의 `GetFileVersionInfo` 와 같은 길). 버전 정보가 없는 실행 파일(시험 실행 파일·다른 OS)은
//! 빌드할 때의 `CARGO_PKG_VERSION`.

/// 화면에 보일 버전(제목 표시줄 칩·정보 창).
pub(crate) fn app_version() -> String {
    from_exe().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string())
}

#[cfg(not(windows))]
fn from_exe() -> Option<String> {
    None
}

#[cfg(windows)]
fn from_exe() -> Option<String> {
    use std::os::windows::ffi::OsStrExt as _;
    use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    let exe = std::env::current_exe().ok()?;
    let path: Vec<u16> = exe.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: `path` 는 NUL 로 끝나는 UTF-16 이고, 버퍼는 API 가 알려 준 크기만큼 잡는다. `VerQueryValueW` 가 돌려준 포인터는
    // `data` 안을 가리키며 `data` 가 살아 있는 동안만 읽는다.
    unsafe {
        let mut handle = 0u32;
        let size = GetFileVersionInfoSizeW(path.as_ptr(), &mut handle);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(path.as_ptr(), 0, size, data.as_mut_ptr().cast()) == 0 {
            return None;
        }
        // 언어·코드 페이지 표에서 첫 항목의 `ProductVersion`
        let key = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let (mut ptr, mut len) = (std::ptr::null_mut::<core::ffi::c_void>(), 0u32);
        let block = if VerQueryValueW(data.as_ptr().cast(), key(r"\VarFileInfo\Translation").as_ptr(), &mut ptr, &mut len) != 0 && len >= 4 {
            let t = std::slice::from_raw_parts(ptr.cast::<u16>(), 2);
            format!("{:04x}{:04x}", t[0], t[1])
        } else {
            "040904b0".to_string()
        };
        let name = key(&format!(r"\StringFileInfo\{block}\ProductVersion"));
        if VerQueryValueW(data.as_ptr().cast(), name.as_ptr(), &mut ptr, &mut len) == 0 || len == 0 {
            return None;
        }
        let text = std::slice::from_raw_parts(ptr.cast::<u16>(), len as usize);
        Some(String::from_utf16_lossy(text).trim_end_matches('\0').to_string())
    }
}

#[cfg(test)]
mod tests {
    /// 버전 정보가 없는 실행 파일(시험 실행 파일)에서는 빌드할 때의 버전.
    #[test]
    fn falls_back_to_the_package_version() {
        assert_eq!(super::app_version(), env!("CARGO_PKG_VERSION"));
    }
}
