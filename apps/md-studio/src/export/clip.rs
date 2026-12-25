//! 클립보드 「HTML Format」 넣기·꺼내기(원본 `LumiMD.ClipboardHtml`). GPUI 클립보드는 글·그림만 다뤄서 Windows 는
//! Win32 로 직접 한다. 바이트 짓기·읽기 규칙은 `md_studio_export::cf_html`(시험 있음).
//!
//! - 넣을 때 **글자 판(CF_UNICODETEXT)도 함께** 넣는다 — 받는 쪽이 HTML 을 모르면 그쪽으로 떨어진다.
//! - 다른 프로그램이 클립보드를 잠깐 쥐고 있을 수 있어 여는 것을 몇 번 다시 해 본다.
//! - Windows 밖은 아직 없다(`Err`/`None` — 부르는 쪽이 글자로 물러선다).

#[cfg(windows)]
mod imp {
    use std::ptr::null_mut;

    use windows_sys::Win32::Foundation::{GetLastError, GlobalFree};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};

    const CF_UNICODETEXT: u32 = 13;

    fn html_format() -> u32 {
        let name: Vec<u16> = "HTML Format\0".encode_utf16().collect();
        // SAFETY: 끝에 NUL 이 있는 UTF-16 글.
        unsafe { RegisterClipboardFormatW(name.as_ptr()) }
    }

    /// 클립보드를 연다(다른 프로그램이 쥐고 있으면 잠깐씩 기다려 다시).
    fn open() -> Result<(), String> {
        for _ in 0..10 {
            // SAFETY: 소유 창 없이 연다(이 스레드가 닫는다).
            if unsafe { OpenClipboard(null_mut()) } != 0 {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        // SAFETY: 인자 없음.
        Err(format!("OpenClipboard {}", unsafe { GetLastError() }))
    }

    /// 바이트를 전역 메모리에 담아 그 형식으로 넣는다. 성공하면 메모리는 클립보드 것이다.
    unsafe fn put(format: u32, bytes: &[u8]) -> Result<(), String> {
        // SAFETY: 크기만큼 잡고 잠근 뒤 복사, 실패하면 풀어 준다.
        unsafe {
            let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            if h.is_null() {
                return Err(format!("GlobalAlloc {}", GetLastError()));
            }
            let p = GlobalLock(h) as *mut u8;
            if p.is_null() {
                GlobalFree(h);
                return Err(format!("GlobalLock {}", GetLastError()));
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
            GlobalUnlock(h);
            if SetClipboardData(format, h).is_null() {
                let e = GetLastError();
                GlobalFree(h);
                return Err(format!("SetClipboardData {e}"));
            }
        }
        Ok(())
    }

    pub fn set_html(cf_html: &[u8], plain: &str) -> Result<(), String> {
        let fmt = html_format();
        if fmt == 0 {
            return Err("RegisterClipboardFormat".into());
        }
        let mut html = cf_html.to_vec();
        html.push(0);
        let mut text: Vec<u8> = plain.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_le_bytes).collect();
        text.shrink_to_fit();
        open()?;
        // SAFETY: 열었으니 비우고 넣은 뒤 반드시 닫는다.
        let result = unsafe {
            if EmptyClipboard() == 0 {
                Err(format!("EmptyClipboard {}", GetLastError()))
            } else {
                put(fmt, &html).and_then(|_| put(CF_UNICODETEXT, &text))
            }
        };
        // SAFETY: 위에서 열었다.
        unsafe { CloseClipboard() };
        result
    }

}

#[cfg(windows)]
pub(crate) use imp::set_html;

#[cfg(not(windows))]
pub(crate) fn set_html(_cf_html: &[u8], _plain: &str) -> Result<(), String> {
    Err("HTML clipboard is Windows only".into())
}

