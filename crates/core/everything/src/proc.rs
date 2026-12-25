//! 돌고 있는 Everything 프로세스의 실행 파일 경로(설정 파일을 찾으려고, `settings.rs`). Windows 전용.
//! 우리 코드(MIT OR Apache-2.0) — MPL 파일(`win.rs`)과 섞지 않으려고 창 찾기 몇 줄을 따로 둔다.

use std::path::PathBuf;

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};

/// 클래스 이름들 중 처음 찾은 알림 창의 (클래스, 실행 파일 경로).
pub(crate) fn owner_exe(classes: &[String]) -> Option<(String, PathBuf)> {
    classes.iter().find_map(|c| {
        let w: Vec<u16> = c.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: 끝이 NUL 인 UTF-16 글, 창 이름은 null(아무것이나).
        let hwnd = unsafe { FindWindowW(w.as_ptr(), std::ptr::null()) };
        if hwnd.is_null() {
            return None;
        }
        let mut pid = 0u32;
        // SAFETY: 창 손잡이는 방금 찾은 것(사라졌으면 0 을 돌려줄 뿐), pid 는 지역 변수.
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == 0 {
            return None;
        }
        // SAFETY: 읽기 전용 권한으로 연다. 실패하면 null.
        let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if h.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 32_768];
        let mut len = buf.len() as u32;
        // SAFETY: buf 는 len 글자, 손잡이는 위에서 연 것.
        let ok = unsafe { QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) } != 0;
        // SAFETY: 위에서 연 손잡이를 한 번 닫는다.
        unsafe { CloseHandle(h) };
        ok.then(|| (c.clone(), PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]))))
    })
}
