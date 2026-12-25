//! Windows 자동 프록시 구성(PAC 스크립트·WPAD 자동 감지)을 **해석만** WinHTTP 에 맡긴다. 실제 전송은 reqwest 가 한다.
//!
//! - [`ie_config`]: 이 사용자의 「프록시 설정」(자동 감지 켬·자동 구성 스크립트 주소·고정 프록시·우회 목록)을 읽는다
//!   (`WinHttpGetIEProxyConfigForCurrentUser`).
//! - [`AutoProxy::proxy_for`]: URL 하나에 쓸 프록시를 묻는다(`WinHttpGetProxyForUrl`). WinHTTP 가 PAC 를 내려받아
//!   (필요하면 이 사용자의 Windows 자격으로 — 사내 PAC 서버가 통합 인증을 요구하는 경우) 실행하고 결과만 돌려준다.
//!
//! 이 모듈이 이 크레이트의 `unsafe`를 모두 가둔다. 핸들은 [`Session`]이 닫고, WinHTTP 가 준 글은 읽은 즉시 `GlobalFree`로 돌려준다.
//! 프록시 서버의 통합 인증(NTLM·Kerberos 협상)은 여기서 하지 않는다 — 앱 안 인증 중계기(`relay/`, SSPI)가 한다(docs/24 '사내 프록시').

use windows_sys::Win32::Foundation::{GetLastError, GlobalFree};
use windows_sys::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_AUTO_DETECT_TYPE_DHCP, WINHTTP_AUTO_DETECT_TYPE_DNS_A, WINHTTP_AUTOPROXY_AUTO_DETECT,
    WINHTTP_AUTOPROXY_CONFIG_URL, WINHTTP_AUTOPROXY_OPTIONS, WINHTTP_CURRENT_USER_IE_PROXY_CONFIG, WINHTTP_PROXY_INFO, WinHttpCloseHandle,
    WinHttpGetIEProxyConfigForCurrentUser, WinHttpGetProxyForUrl, WinHttpOpen, WinHttpSetTimeouts,
};

/// 사용자 「프록시 설정」.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct IeConfig {
    pub auto_detect: bool,
    pub pac_url: Option<String>,
    pub proxy: Option<String>,
    pub bypass: Option<String>,
}

/// WinHTTP 가 준 글(`PWSTR`)을 읽고 돌려준다.
///
/// # Safety
/// `p`는 null 이거나 WinHTTP 가 `GlobalAlloc`으로 준, NUL 로 끝나는 UTF-16 글이어야 한다. 부른 뒤 `p`를 다시 쓰지 않는다.
unsafe fn take_wide(p: *mut u16) -> Option<String> {
    if p.is_null() {
        return None;
    }
    let mut n = 0usize;
    // SAFETY: NUL 로 끝나는 글(호출자 약속) — NUL 앞까지만 읽는다
    while unsafe { *p.add(n) } != 0 {
        n += 1;
    }
    // SAFETY: 위에서 센 길이만큼 읽을 수 있다
    let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) });
    // SAFETY: WinHTTP 가 준 메모리는 GlobalFree 로 돌려준다(문서)
    unsafe { GlobalFree(p.cast()) };
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 이 사용자의 「프록시 설정」. 읽지 못하면 `None`.
pub(crate) fn ie_config() -> Option<IeConfig> {
    let mut c = WINHTTP_CURRENT_USER_IE_PROXY_CONFIG::default();
    // SAFETY: 구조체 하나를 채워 주는 함수. 실패하면 아무것도 할당하지 않는다
    if unsafe { WinHttpGetIEProxyConfigForCurrentUser(&mut c) } == 0 {
        return None;
    }
    // SAFETY: 성공했으면 세 글은 null 이거나 GlobalAlloc 한 글이다(문서) — 한 번씩만 돌려준다
    let (pac_url, proxy, bypass) = unsafe { (take_wide(c.lpszAutoConfigUrl), take_wide(c.lpszProxy), take_wide(c.lpszProxyBypass)) };
    Some(IeConfig { auto_detect: c.fAutoDetect != 0, pac_url, proxy, bypass })
}

/// WinHTTP 세션 핸들(해석 전용, 연결은 하지 않는다).
struct Session(*mut core::ffi::c_void);

// SAFETY: WinHTTP 세션 핸들은 스레드 사이에서 써도 된다(WinHttpGetProxyForUrl 은 여러 스레드에서 같은 세션으로 부를 수 있다).
// 그래도 이 모듈은 부를 때 Mutex 로 한 번에 하나만 쓴다(`AutoProxy`).
unsafe impl Send for Session {}
unsafe impl Sync for Session {}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: WinHttpOpen 이 준 핸들, 한 번만 닫는다
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// URL 별 프록시 해석기(자동 감지·PAC 주소).
pub(crate) struct AutoProxy {
    session: std::sync::Mutex<Session>,
    auto_detect: bool,
    pac_url: Option<Vec<u16>>,
}

/// 해석 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PacAnswer {
    /// `DIRECT`.
    Direct,
    /// 프록시 목록 글(`host:port;host2:port` 또는 `http=…;https=…`).
    Proxies(String),
}

impl AutoProxy {
    /// `auto_detect`(WPAD: DHCP·DNS) 또는 `pac_url` 중 하나는 있어야 한다. 시간 한도는 이름 풀기·연결·주고받기 각각 `timeout_ms`.
    pub(crate) fn new(auto_detect: bool, pac_url: Option<&str>, timeout_ms: i32) -> Option<Self> {
        if !auto_detect && pac_url.is_none() {
            return None;
        }
        let agent = wide("lumiStudio-proxy-resolver");
        // SAFETY: 글은 NUL 로 끝나고 부르는 동안 살아 있다. 프록시 없음 세션(해석만 한다)
        let h = unsafe { WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_NO_PROXY, std::ptr::null(), std::ptr::null(), 0) };
        if h.is_null() {
            return None;
        }
        // SAFETY: 방금 연 세션 핸들
        unsafe { WinHttpSetTimeouts(h, timeout_ms, timeout_ms, timeout_ms, timeout_ms) };
        Some(Self { session: std::sync::Mutex::new(Session(h)), auto_detect, pac_url: pac_url.map(wide) })
    }

    /// `url`에 쓸 프록시. PAC 주소가 있으면 먼저, 없거나 실패하면 자동 감지. 둘 다 실패하면 WinHTTP 오류 번호.
    pub(crate) fn proxy_for(&self, url: &str) -> Result<PacAnswer, u32> {
        let mut last = 0u32;
        if let Some(pac) = &self.pac_url {
            match self.ask(url, WINHTTP_AUTOPROXY_CONFIG_URL, 0, pac.as_ptr()) {
                Ok(a) => return Ok(a),
                Err(e) => last = e,
            }
        }
        if self.auto_detect {
            match self.ask(url, WINHTTP_AUTOPROXY_AUTO_DETECT, WINHTTP_AUTO_DETECT_TYPE_DHCP | WINHTTP_AUTO_DETECT_TYPE_DNS_A, std::ptr::null()) {
                Ok(a) => return Ok(a),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    fn ask(&self, url: &str, flags: u32, detect: u32, pac: *const u16) -> Result<PacAnswer, u32> {
        let session = self.session.lock().map_err(|_| 0u32)?;
        let u = wide(url);
        let mut opts = WINHTTP_AUTOPROXY_OPTIONS {
            dwFlags: flags,
            dwAutoDetectFlags: detect,
            lpszAutoConfigUrl: pac,
            // PAC 를 내려받는 서버가 Windows 통합 인증을 요구하면 이 사용자의 자격으로 답한다(문서 권장: 먼저 끄고 시도하라고 하나
            // 사내 PAC 서버는 흔히 인증을 요구한다 — 실패한 뒤 다시 묻는 대신 처음부터 켠다)
            fAutoLogonIfChallenged: 1,
            ..Default::default()
        };
        let mut info = WINHTTP_PROXY_INFO::default();
        // SAFETY: 세션 핸들은 살아 있고(Mutex 로 잡음), URL·PAC 글은 NUL 로 끝나며 부르는 동안 살아 있다
        let ok = unsafe { WinHttpGetProxyForUrl(session.0, u.as_ptr(), &mut opts, &mut info) };
        if ok == 0 {
            // SAFETY: 실패 직후 같은 스레드에서 읽는다
            return Err(unsafe { GetLastError() });
        }
        // SAFETY: 성공했으면 두 글은 null 이거나 GlobalAlloc 한 글이다 — 한 번씩만 돌려준다
        let (proxy, _bypass) = unsafe { (take_wide(info.lpszProxy), take_wide(info.lpszProxyBypass)) };
        Ok(match (info.dwAccessType, proxy) {
            (WINHTTP_ACCESS_TYPE_NO_PROXY, _) | (_, None) => PacAnswer::Direct,
            (_, Some(p)) => PacAnswer::Proxies(p),
        })
    }
}

/// WinHTTP 오류 번호 → 짧은 영어 이름(진단 글용).
pub(crate) fn error_name(code: u32) -> String {
    match code {
        12180 => "automatic proxy detection found no configuration (WPAD)".into(),
        12167 => "the proxy auto-configuration script could not be downloaded".into(),
        12166 => "the proxy auto-configuration script has an error".into(),
        12002 => "timed out while resolving the proxy".into(),
        12005 | 12006 => "the proxy auto-configuration address is invalid".into(),
        other => format!("WinHTTP error {other}"),
    }
}
