//! Windows SSPI(보안 지원 공급자 인터페이스)로 프록시 통합 인증(Negotiate·NTLM) 토큰을 만든다.
//!
//! **이 파일이 인증 중계기의 `unsafe`를 모두 가둔다.** 까닭: SSPI 는 C 함수(`secur32.dll`)라 핸들·버퍼를 손으로 다뤄야 한다.
//! - 자격 핸들([`SecHandle`])은 `AcquireCredentialsHandleW`가 주고 [`Drop`]에서 `FreeCredentialsHandle`로 돌려준다.
//! - 보안 문맥 핸들은 첫 `InitializeSecurityContextW`가 주고 [`Drop`]에서 `DeleteSecurityContext`로 지운다.
//! - 출력 토큰은 `ISC_REQ_ALLOCATE_MEMORY`로 SSPI 가 할당하고, 우리가 복사한 즉시 `FreeContextBuffer`로 돌려준다.
//! - 입력 토큰은 우리 `Vec`을 빌려 줄 뿐이다(SSPI 는 부르는 동안만 읽는다).
//!
//! 자격은 **지금 로그인한 Windows 사용자**(`pszPrincipal`·`pAuthData` = null)다. 계정·암호는 이 프로세스가 보지도 다루지도 않는다.
//! 토큰·자격 값은 로그·오류 글에 넣지 않는다(오류는 HRESULT 번호와 이름만).

use windows_sys::Win32::Foundation::{SEC_E_OK, SEC_I_COMPLETE_AND_CONTINUE, SEC_I_COMPLETE_NEEDED, SEC_I_CONTINUE_NEEDED};
use windows_sys::Win32::Security::Authentication::Identity::{
    AcquireCredentialsHandleW, CompleteAuthToken, DeleteSecurityContext, FreeContextBuffer, FreeCredentialsHandle, ISC_REQ_ALLOCATE_MEMORY,
    ISC_REQ_CONNECTION, InitializeSecurityContextW, SECBUFFER_TOKEN, SECBUFFER_VERSION, SECPKG_CRED_OUTBOUND, SECURITY_NATIVE_DREP, SecBuffer,
    SecBufferDesc,
};
use windows_sys::Win32::Security::Credentials::SecHandle;

/// SSPI 패키지.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Package {
    /// SPNEGO: Kerberos 를 먼저, 못 얻으면 NTLM 으로 스스로 내려간다.
    Negotiate,
    /// NTLM 만.
    Ntlm,
}

impl Package {
    fn wide_name(self) -> Vec<u16> {
        wide(match self {
            Package::Negotiate => "Negotiate",
            Package::Ntlm => "NTLM",
        })
    }
}

/// 한 걸음 결과.
#[derive(Debug)]
pub(crate) enum Step {
    /// 이 토큰을 보내고 서버의 다음 도전을 기다린다.
    Continue(Vec<u8>),
    /// 문맥이 섰다. 보낼 마지막 토큰이 있으면 보낸다(NTLM 셋째 메시지 등).
    Done(Option<Vec<u8>>),
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// HRESULT 를 글로(값만 — 토큰 내용 없음).
pub(crate) fn status_name(code: i32) -> String {
    let name = match code as u32 {
        0x8009_030C => "SEC_E_LOGON_DENIED",
        0x8009_0311 => "SEC_E_NO_AUTHENTICATING_AUTHORITY",
        0x8009_0308 => "SEC_E_INVALID_TOKEN",
        0x8009_0305 => "SEC_E_SECPKG_NOT_FOUND",
        0x8009_030E => "SEC_E_NO_CREDENTIALS",
        0x8009_0303 => "SEC_E_TARGET_UNKNOWN",
        0x8009_0322 => "SEC_E_WRONG_PRINCIPAL",
        0x8009_0301 => "SEC_E_INVALID_HANDLE",
        0x8009_0300 => "SEC_E_INSUFFICIENT_MEMORY",
        0x8009_0302 => "SEC_E_UNSUPPORTED_FUNCTION",
        0x8009_0304 => "SEC_E_INTERNAL_ERROR",
        0x8009_0318 => "SEC_E_INCOMPLETE_MESSAGE",
        _ => "",
    };
    if name.is_empty() { format!("0x{:08X}", code as u32) } else { format!("{name} (0x{:08X})", code as u32) }
}

/// 출력 버퍼(SSPI 가 할당)를 복사하고 돌려준다.
///
/// # Safety
/// `buf.pvBuffer`는 null 이거나 SSPI 가 `ISC_REQ_ALLOCATE_MEMORY`/`ASC_REQ_ALLOCATE_MEMORY`로 할당한, `cbBuffer` 바이트를 읽을 수
/// 있는 메모리여야 한다. 부른 뒤 다시 쓰지 않는다.
unsafe fn take_output(buf: &SecBuffer) -> Vec<u8> {
    if buf.pvBuffer.is_null() {
        return Vec::new();
    }
    // SAFETY: 호출자 약속(SSPI 가 cbBuffer 바이트를 줬다)
    let out = unsafe { std::slice::from_raw_parts(buf.pvBuffer as *const u8, buf.cbBuffer as usize) }.to_vec();
    // SAFETY: SSPI 가 할당한 버퍼는 FreeContextBuffer 로 돌려준다(문서), 한 번만
    unsafe { FreeContextBuffer(buf.pvBuffer) };
    out
}

/// 지금 Windows 사용자 자격으로 나가는(클라이언트) 보안 문맥 하나 = 프록시 연결 하나의 핸드셰이크.
pub(crate) struct ClientAuth {
    cred: SecHandle,
    ctx: Option<SecHandle>,
    /// `HTTP/<프록시 호스트>`(NUL 끝 UTF-16).
    spn: Vec<u16>,
    done: bool,
}

// SAFETY: SSPI 핸들은 스레드에 묶이지 않는 값(정수 둘)이다. 동시에 두 스레드가 쓰지 않게 `&mut self`로만 다룬다.
unsafe impl Send for ClientAuth {}

impl ClientAuth {
    /// `spn` 예: `HTTP/proxy.corp.example`.
    pub(crate) fn new(package: Package, spn: &str) -> Result<Self, String> {
        let pkg = package.wide_name();
        let mut cred = SecHandle::default();
        let mut expiry = 0i64;
        // SAFETY: 이름·패키지는 NUL 끝 글, 나머지 포인터는 null(지금 로그인한 사용자 자격). cred·expiry 는 쓸 수 있는 칸
        let r = unsafe {
            AcquireCredentialsHandleW(
                std::ptr::null(),
                pkg.as_ptr(),
                SECPKG_CRED_OUTBOUND,
                std::ptr::null(),
                std::ptr::null(),
                None,
                std::ptr::null(),
                &mut cred,
                &mut expiry,
            )
        };
        if r != SEC_E_OK {
            return Err(format!("AcquireCredentialsHandle: {}", status_name(r)));
        }
        Ok(Self { cred, ctx: None, spn: wide(spn), done: false })
    }

    /// 서버 도전(`input`, 첫 걸음은 `None`)을 받아 다음 토큰을 만든다.
    pub(crate) fn step(&mut self, input: Option<&[u8]>) -> Result<Step, String> {
        if self.done {
            return Err("the security context is already complete".into());
        }
        let mut in_bytes = input.map(<[u8]>::to_vec).unwrap_or_default();
        let mut in_buf = SecBuffer { cbBuffer: in_bytes.len() as u32, BufferType: SECBUFFER_TOKEN, pvBuffer: in_bytes.as_mut_ptr().cast() };
        let in_desc = SecBufferDesc { ulVersion: SECBUFFER_VERSION, cBuffers: 1, pBuffers: &mut in_buf };
        let mut out_buf = SecBuffer { cbBuffer: 0, BufferType: SECBUFFER_TOKEN, pvBuffer: std::ptr::null_mut() };
        let mut out_desc = SecBufferDesc { ulVersion: SECBUFFER_VERSION, cBuffers: 1, pBuffers: &mut out_buf };
        let mut new_ctx = SecHandle::default();
        let mut attrs = 0u32;
        let mut expiry = 0i64;
        let old = self.ctx;
        // SAFETY: cred 는 살아 있는 자격 핸들, ctx 는 null(첫 걸음) 또는 앞 걸음이 준 문맥. 입력 버퍼는 이 함수 동안 살아 있는
        // in_bytes 를 가리킨다(첫 걸음은 null 입력 설명자). 출력은 SSPI 가 할당 → take_output 이 돌려준다
        let r = unsafe {
            InitializeSecurityContextW(
                &self.cred,
                old.as_ref().map_or(std::ptr::null(), |c| c as *const SecHandle),
                self.spn.as_ptr(),
                ISC_REQ_ALLOCATE_MEMORY | ISC_REQ_CONNECTION,
                0,
                SECURITY_NATIVE_DREP,
                if input.is_some() { &in_desc } else { std::ptr::null() },
                0,
                &mut new_ctx,
                &mut out_desc,
                &mut attrs,
                &mut expiry,
            )
        };
        // 첫 걸음이 문맥을 만들었으면(성공이든 아니든 핸들이 채워졌으면) 지울 수 있게 기억한다
        if old.is_none() && (new_ctx.dwLower != 0 || new_ctx.dwUpper != 0) {
            self.ctx = Some(new_ctx);
        }
        // SAFETY: 성공·실패와 관계없이 SSPI 가 할당한 출력이 있으면 돌려준다(없으면 null)
        let token = unsafe { take_output(&out_buf) };
        match r {
            SEC_E_OK => {
                self.done = true;
                Ok(Step::Done((!token.is_empty()).then_some(token)))
            }
            SEC_I_CONTINUE_NEEDED => Ok(Step::Continue(token)),
            SEC_I_COMPLETE_NEEDED | SEC_I_COMPLETE_AND_CONTINUE => {
                if let Some(ctx) = &self.ctx {
                    let mut tb = SecBuffer { cbBuffer: token.len() as u32, BufferType: SECBUFFER_TOKEN, pvBuffer: token.as_ptr() as *mut _ };
                    let td = SecBufferDesc { ulVersion: SECBUFFER_VERSION, cBuffers: 1, pBuffers: &mut tb };
                    // SAFETY: 살아 있는 문맥과, 이 함수 동안 살아 있는 token 을 가리키는 설명자
                    let c = unsafe { CompleteAuthToken(ctx, &td) };
                    if c != SEC_E_OK {
                        return Err(format!("CompleteAuthToken: {}", status_name(c)));
                    }
                }
                if r == SEC_I_COMPLETE_NEEDED {
                    self.done = true;
                    Ok(Step::Done((!token.is_empty()).then_some(token)))
                } else {
                    Ok(Step::Continue(token))
                }
            }
            e => Err(format!("InitializeSecurityContext: {}", status_name(e))),
        }
    }
}

impl Drop for ClientAuth {
    fn drop(&mut self) {
        // SAFETY: 우리가 받은 핸들을 한 번씩만 돌려준다
        unsafe {
            if let Some(ctx) = self.ctx.take() {
                DeleteSecurityContext(&ctx);
            }
            FreeCredentialsHandle(&self.cred);
        }
    }
}

/// 시험용 받는 쪽(가짜 통합 인증 프록시): `AcceptSecurityContext`로 클라이언트 토큰을 실제로 검증한다.
/// 같은 PC·같은 사용자의 루프백 NTLM 은 도메인 없이 된다.
#[cfg(test)]
pub(crate) mod server {
    use windows_sys::Win32::Foundation::{SEC_E_OK, SEC_I_CONTINUE_NEEDED};
    use windows_sys::Win32::Security::Authentication::Identity::{
        ASC_REQ_ALLOCATE_MEMORY, ASC_REQ_CONNECTION, AcceptSecurityContext, AcquireCredentialsHandleW, DeleteSecurityContext, FreeContextBuffer,
        FreeCredentialsHandle, QueryContextAttributesW, SECBUFFER_TOKEN, SECBUFFER_VERSION, SECPKG_ATTR_NAMES, SECPKG_CRED_INBOUND,
        SECURITY_NATIVE_DREP, SecBuffer, SecBufferDesc, SecPkgContext_NamesW,
    };
    use windows_sys::Win32::Security::Credentials::SecHandle;

    use super::{Package, Step, status_name, take_output};

    pub(crate) struct ServerAuth {
        cred: SecHandle,
        ctx: Option<SecHandle>,
    }

    // SAFETY: ClientAuth 와 같다
    unsafe impl Send for ServerAuth {}

    impl ServerAuth {
        pub(crate) fn new(package: Package) -> Result<Self, String> {
            let pkg = package.wide_name();
            let mut cred = SecHandle::default();
            let mut expiry = 0i64;
            // SAFETY: ClientAuth::new 와 같은 꼴(받는 쪽 자격)
            let r = unsafe {
                AcquireCredentialsHandleW(
                    std::ptr::null(),
                    pkg.as_ptr(),
                    SECPKG_CRED_INBOUND,
                    std::ptr::null(),
                    std::ptr::null(),
                    None,
                    std::ptr::null(),
                    &mut cred,
                    &mut expiry,
                )
            };
            if r != SEC_E_OK {
                return Err(format!("AcquireCredentialsHandle(inbound): {}", status_name(r)));
            }
            Ok(Self { cred, ctx: None })
        }

        /// 클라이언트 토큰 하나를 받아 도전(계속) 또는 완료.
        pub(crate) fn step(&mut self, input: &[u8]) -> Result<Step, String> {
            let mut in_bytes = input.to_vec();
            let mut in_buf = SecBuffer { cbBuffer: in_bytes.len() as u32, BufferType: SECBUFFER_TOKEN, pvBuffer: in_bytes.as_mut_ptr().cast() };
            let in_desc = SecBufferDesc { ulVersion: SECBUFFER_VERSION, cBuffers: 1, pBuffers: &mut in_buf };
            let mut out_buf = SecBuffer { cbBuffer: 0, BufferType: SECBUFFER_TOKEN, pvBuffer: std::ptr::null_mut() };
            let mut out_desc = SecBufferDesc { ulVersion: SECBUFFER_VERSION, cBuffers: 1, pBuffers: &mut out_buf };
            let mut new_ctx = SecHandle::default();
            let (mut attrs, mut expiry) = (0u32, 0i64);
            let old = self.ctx;
            // SAFETY: ClientAuth::step 과 같은 규칙
            let r = unsafe {
                AcceptSecurityContext(
                    &self.cred,
                    old.as_ref().map_or(std::ptr::null(), |c| c as *const SecHandle),
                    &in_desc,
                    ASC_REQ_ALLOCATE_MEMORY | ASC_REQ_CONNECTION,
                    SECURITY_NATIVE_DREP,
                    &mut new_ctx,
                    &mut out_desc,
                    &mut attrs,
                    &mut expiry,
                )
            };
            if old.is_none() && (new_ctx.dwLower != 0 || new_ctx.dwUpper != 0) {
                self.ctx = Some(new_ctx);
            }
            // SAFETY: SSPI 가 할당한 출력
            let token = unsafe { take_output(&out_buf) };
            match r {
                SEC_E_OK => Ok(Step::Done((!token.is_empty()).then_some(token))),
                SEC_I_CONTINUE_NEEDED => Ok(Step::Continue(token)),
                e => Err(status_name(e)),
            }
        }

        /// 인증된 사용자 이름(완료 뒤).
        pub(crate) fn user_name(&self) -> Option<String> {
            let ctx = self.ctx.as_ref()?;
            let mut names = SecPkgContext_NamesW::default();
            // SAFETY: 살아 있는 문맥, names 는 쓸 수 있는 칸. 돌려받은 글은 FreeContextBuffer 로 돌려준다
            let r = unsafe { QueryContextAttributesW(ctx, SECPKG_ATTR_NAMES, (&mut names as *mut SecPkgContext_NamesW).cast()) };
            if r != SEC_E_OK || names.sUserName.is_null() {
                return None;
            }
            let mut n = 0usize;
            // SAFETY: NUL 끝 UTF-16(문서)
            while unsafe { *names.sUserName.add(n) } != 0 {
                n += 1;
            }
            // SAFETY: 위에서 센 길이
            let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(names.sUserName, n) });
            // SAFETY: SSPI 가 준 글
            unsafe { FreeContextBuffer(names.sUserName.cast()) };
            Some(s)
        }
    }

    impl Drop for ServerAuth {
        fn drop(&mut self) {
            // SAFETY: 우리가 받은 핸들을 한 번씩만
            unsafe {
                if let Some(ctx) = self.ctx.take() {
                    DeleteSecurityContext(&ctx);
                }
                FreeCredentialsHandle(&self.cred);
            }
        }
    }
}
