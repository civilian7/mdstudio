//! 키 저장소에서 토큰 읽기(읽기만).
//!
//! Windows 는 `CredReadW`를 바로 부른다. `keyring` 4 의 Windows 저장소는 쓰지 않는 검색 기능 때문에 정규식 엔진(약 1 MiB)을 링크한다.
//! 형식은 앱이 쓰는 `keyring`(windows-native-keyring-store 1.1 기본)과 같다: 일반 자격 증명, 대상 이름 `<계정>.<서비스>`,
//! 값 = UTF-16LE(아래 시험이 `keyring` 으로 쓰고 이것으로 읽는다). 다른 OS 는 `keyring` 그대로.

#[cfg(windows)]
pub fn read(service: &str, account: &str) -> Result<String, String> {
    use windows_sys::Win32::Foundation::{ERROR_NOT_FOUND, GetLastError};
    use windows_sys::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CREDENTIALW, CredFree, CredReadW};

    if service.contains('\0') || account.contains('\0') {
        return Err("bad credential name".into());
    }
    let target: Vec<u16> = format!("{account}.{service}").encode_utf16().chain([0]).collect();
    let mut cred: *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: target 은 NUL 로 끝나고 cred 는 받을 자리다. 성공했을 때만 읽고 한 번 푼다.
    unsafe {
        if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut cred) == 0 {
            return Err(match GetLastError() {
                ERROR_NOT_FOUND => "no matching entry found in the credential store".into(),
                code => format!("CredReadW failed ({code})"),
            });
        }
        let (blob, len) = ((*cred).CredentialBlob, (*cred).CredentialBlobSize as usize);
        let out = if blob.is_null() || len == 0 {
            Ok(String::new())
        } else {
            let bytes = std::slice::from_raw_parts_mut(blob, len);
            let out = decode(bytes);
            for b in bytes {
                std::ptr::write_volatile(b, 0);
            }
            out
        };
        CredFree(cred.cast_const().cast());
        out
    }
}

#[cfg(windows)]
fn decode(bytes: &[u8]) -> Result<String, String> {
    let bad = || "the stored value is not UTF-16 text".to_string();
    if !bytes.len().is_multiple_of(2) {
        return Err(bad());
    }
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16(&units).map_err(|_| bad())
}

#[cfg(not(windows))]
pub fn read(service: &str, account: &str) -> Result<String, String> {
    keyring::Entry::new(service, account).and_then(|e| e.get_password()).map_err(|e| e.to_string())
}

#[cfg(all(test, windows))]
mod tests {
    /// 시험용 항목을 만들고 끝나면(실패해도) 지운다. 실제 서비스 이름(`SQLStudio`·`MDStudio`)은 쓰지 않는다.
    struct Temp(keyring::Entry);

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = self.0.delete_credential();
        }
    }

    #[test]
    fn reads_what_keyring_writes() {
        let service = format!("lumi-mcp-bridge-test.{}", std::process::id());
        for (account, value) in [("mcp-token", "lmcp_0123456789abcdef"), ("한글 계정", "값 🔑 끝")] {
            let entry = Temp(keyring::Entry::new(&service, account).unwrap());
            entry.0.set_password(value).unwrap();
            assert_eq!(super::read(&service, account).unwrap(), value);
        }
        assert!(super::read(&service, "mcp-token").is_err(), "지운 뒤에는 없다");
        assert!(super::decode(&[1, 2, 3]).is_err());
    }
}
