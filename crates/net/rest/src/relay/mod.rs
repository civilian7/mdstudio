//! 사내 프록시 Windows 통합 인증(NTLM·Kerberos, "자동 통과")을 위한 **앱 안 로컬 인증 중계기**(docs/24 '사내 프록시' > '통합 인증(중계기)').
//!
//! reqwest·hyper-util 은 프록시 인증을 Basic 만 한다(다회전 협상을 못 한다). 그래서 이 크레이트의 모든 소비자(업데이트·스크립트 REST·
//! `lumi-ai`·AI CLI 자식 프로세스)는 사내 프록시 대신 `127.0.0.1:<임시 포트>`의 이 중계기를 **인증 없는 평범한 프록시**처럼 쓰고,
//! 중계기가 사내 프록시로 나가는 연결에서 SSPI(`Negotiate`, NTLM 폴백)로 407 핸드셰이크를 대신한다(`upstream.rs`).
//! 계정·암호는 프로세스 밖으로 나가지 않는다 — SSPI 가 지금 로그인한 Windows 사용자의 로그온 토큰을 쓴다.
//!
//! 접근 통제:
//! 1. 루프백(`127.0.0.1`)에만 묶고 루프백 상대만 받는다.
//! 2. 프로세스마다 난수 비밀(256비트, ring CSPRNG)을 만들어 중계기가 `Proxy-Authorization: Basic lumi:<비밀>`을 요구한다(상수 시간 비교).
//!    같은 PC 의 다른 사용자·프로세스가 이 사용자의 Windows 신원으로 프록시를 쓰지 못하게. 이 비밀은 **로컬 중계기 전용**이다 —
//!    사내 계정·암호가 아니어서 AI CLI 자식 환경(`HTTPS_PROXY=http://lumi:<비밀>@127.0.0.1:<포트>`)에 넣어도 된다.
//! 3. 업스트림은 설정이 고른 사내 프록시 하나(리스너마다 고정, [`crate::proxy`]의 `ProxyPlan::route`가 URL 마다 고른 것)로만 나간다.
//!    임의 목적지로 직접 나가는 길은 없다(직접 갈 곳은 처음부터 중계기를 타지 않는다).
//! 4. 비밀·토큰·`Proxy-Authorization` 값은 로그·오류·진단에 넣지 않는다.
//! 5. 머리 64 KiB·평문 본문 32 MiB·동시 연결 64·시간 제한.
//!
//! SSRF 사전 검사(`RestClient`의 보내기 전 DNS 검사)는 그대로다 — 중계기는 그 **뒤**에 있다.
//! 업스트림이 `https://` 프록시면 업스트림 연결만 TLS(프록시 호스트 이름 검증, OS 인증서 저장소)다. 리스너는 평문 루프백 그대로.
//!
//! Windows 가 아니면 중계기를 켜지 않는다([`integrated_auth_supported`] = false): 프록시를 바로 쓰고, 407 + 통합 인증만이면
//! [`PROXY_INTEGRATED_UNSUPPORTED`] 글로 알린다.

mod http;
mod server;
mod upstream;

#[cfg(windows)]
mod sspi;

/// Windows 가 아니면 SSPI 가 없다 — 같은 이름의 빈 껍데기(늘 실패).
#[cfg(not(windows))]
mod sspi {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum Package {
        Negotiate,
        Ntlm,
    }
    #[derive(Debug)]
    pub(crate) enum Step {
        Continue(Vec<u8>),
        Done(Option<Vec<u8>>),
    }
    pub(crate) struct ClientAuth;
    impl ClientAuth {
        pub(crate) fn new(_: Package, _: &str) -> Result<Self, String> {
            let _ = (Package::Negotiate, Package::Ntlm);
            Err("Windows integrated authentication is available only on Windows".into())
        }
        pub(crate) fn step(&mut self, _: Option<&[u8]>) -> Result<Step, String> {
            let _ = (Step::Continue(Vec::new()), Step::Done(None));
            Err("Windows integrated authentication is available only on Windows".into())
        }
    }
}

#[cfg(all(test, windows))]
mod tests;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use url::Url;

pub(crate) use http::Conn;
pub(crate) use upstream::{AuthUsed, Failure, Upstream, connect_head, exchange};

/// 통합 인증으로 프록시가 계정을 거절했다(앞부분은 [`crate::RestError::is_proxy_auth`]가 알아본다).
pub const PROXY_INTEGRATED_FAILED: &str = "the proxy rejected Windows integrated authentication (NTLM/Kerberos) for the current Windows account (HTTP 407): the account may not be allowed to use the proxy, or the proxy service name (SPN) is wrong - ask IT";
/// 프록시가 통합 인증만 받는데 이 OS 에서는 못 한다.
pub const PROXY_INTEGRATED_UNSUPPORTED: &str = "the proxy accepts only Windows integrated authentication (NTLM/Kerberos), which works only on Windows: set a Basic account if the proxy accepts one, or ask IT to exempt this program";

static INTEGRATED: AtomicBool = AtomicBool::new(false);

/// 사내 프록시 Windows 통합 인증(중계기)을 켜고 끈다(앱이 시작할 때·설정이 바뀔 때). 기본은 꺼짐(라이브러리) — 앱이 정한다.
/// Windows 가 아니면 켜도 효과가 없다([`integrated_auth_supported`]).
pub fn set_integrated_auth(on: bool) {
    let was = INTEGRATED.swap(on, Ordering::SeqCst);
    if was != on {
        reset();
    }
}

/// 통합 인증이 켜져 있는가(설정 값 — 이 OS 에서 되는지는 [`integrated_auth_supported`]).
pub fn integrated_auth() -> bool {
    INTEGRATED.load(Ordering::SeqCst)
}

/// 이 OS 에서 통합 인증(SSPI)을 할 수 있는가.
pub const fn integrated_auth_supported() -> bool {
    cfg!(windows)
}

/// 통합 인증 협상을 할 것인가(켜져 있고 이 OS 에서 된다). TCP 프록시 연결(`crate::tcp`)도 같은 값을 쓴다.
pub(crate) fn active() -> bool {
    integrated_auth_supported() && integrated_auth()
}

struct Registry {
    handle: tokio::runtime::Handle,
    secret: String,
    listeners: HashMap<String, (u16, tokio::task::AbortHandle)>,
}

static REGISTRY: Mutex<Option<Registry>> = Mutex::new(None);

/// 중계기 비밀(32바이트, CSPRNG → 16진).
fn new_secret() -> Option<String> {
    let mut b = [0u8; 32];
    rustls::crypto::ring::default_provider().secure_random.fill(&mut b).ok()?;
    Some(b.iter().map(|x| format!("{x:02x}")).collect())
}

fn start_runtime() -> Result<tokio::runtime::Handle, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("lumi-proxy-relay".into())
        .spawn(move || match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(rt) => {
                let _ = tx.send(Ok(rt.handle().clone()));
                rt.block_on(std::future::pending::<()>());
            }
            Err(e) => {
                let _ = tx.send(Err(e.to_string()));
            }
        })
        .map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?
}

/// 업스트림 하나에 리스너를 연다. (포트, 중단 손잡이).
fn open_listener(handle: &tokio::runtime::Handle, up: Upstream, secret: &str, integrated: bool) -> Result<(u16, tokio::task::AbortHandle), String> {
    let l = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
    l.set_nonblocking(true).map_err(|e| e.to_string())?;
    let port = l.local_addr().map_err(|e| e.to_string())?.port();
    let expected = format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("lumi:{secret}")));
    let shared = Arc::new(server::Shared { upstream: up, expected, integrated, limit: tokio::sync::Semaphore::new(server::MAX_CONNECTIONS) });
    let task = handle.spawn(async move {
        match tokio::net::TcpListener::from_std(l) {
            Ok(l) => server::serve(l, shared).await,
            Err(e) => log::warn!("중계기 리스너를 열지 못함: {e}"),
        }
    });
    Ok((port, task.abort_handle()))
}

/// 프로세스 프록시가 바뀐 뒤에도 옛 중계기 리스너를 잠시 열어 두는 시간. 바꾸기 직전에 길을 고른 요청
/// ([`local_proxy_for`]가 준 주소로 아직 연결하지 않은 요청 — 예: 진행 중인 연결 시험)이 닫힌 포트에 막히지 않게 한다.
const RETIRE_GRACE: Duration = Duration::from_secs(10);

/// 중계기 리스너를 모두 닫는다(통합 인증을 켜고 끌 때 — 끄면 바로 막아야 한다). 이미 이어진 터널은 끝까지 간다.
pub(crate) fn reset() {
    reset_with(None);
}

/// 프로세스 프록시가 바뀔 때: 새 요청은 새 리스너를 쓰고, 옛 리스너는 [`RETIRE_GRACE`] 뒤에 닫는다.
pub(crate) fn retire() {
    reset_with(Some(RETIRE_GRACE));
}

fn reset_with(grace: Option<Duration>) {
    if let Ok(mut g) = REGISTRY.lock()
        && let Some(r) = g.as_mut()
    {
        for (_, (_, a)) in r.listeners.drain() {
            match grace {
                None => a.abort(),
                Some(d) => {
                    r.handle.spawn(async move {
                        tokio::time::sleep(d).await;
                        a.abort();
                    });
                }
            }
        }
    }
    if let Ok(mut f) = LAST.lock() {
        *f = None;
    }
}

/// 사내 프록시 `upstream`(계정이 있으면 주소에) 대신 쓸 중계기 주소. 통합 인증이 꺼졌거나 이 OS 에서 못 하거나
/// 업스트림이 `http://`·`https://` 프록시가 아니면 `None` = 그대로 쓴다. `https://` 프록시면 중계기가 업스트림과
/// TLS 를 맺는다 — 우리 클라이언트는 늘 평문 루프백(`127.0.0.1`)만 본다.
/// 돌려주는 값: (reqwest 용 주소 `http://lumi:<비밀>@127.0.0.1:<포트>/`, 환경 변수 값 `http://lumi:<비밀>@127.0.0.1:<포트>`).
pub(crate) fn local_proxy_for(upstream: &Url) -> Option<(Url, String)> {
    if !active() {
        return None;
    }
    let up = Upstream::from_url(upstream)?;
    let key = up.key();
    let mut g = REGISTRY.lock().ok()?;
    if g.is_none() {
        let handle = match start_runtime() {
            Ok(h) => h,
            Err(e) => {
                log::warn!("통합 인증 중계기를 시작하지 못함(프록시를 바로 쓴다): {e}");
                return None;
            }
        };
        let secret = new_secret()?;
        *g = Some(Registry { handle, secret, listeners: HashMap::new() });
    }
    let r = g.as_mut()?;
    let port = match r.listeners.get(&key) {
        Some((p, _)) => *p,
        None => match open_listener(&r.handle, up.clone(), &r.secret, true) {
            Ok((p, a)) => {
                log::info!("통합 인증 중계기: 127.0.0.1:{p} → {}", up.display());
                r.listeners.insert(key, (p, a));
                p
            }
            Err(e) => {
                log::warn!("통합 인증 중계기 리스너를 열지 못함(프록시를 바로 쓴다): {e}");
                return None;
            }
        },
    };
    let env = format!("http://lumi:{}@127.0.0.1:{port}", r.secret);
    let url = Url::parse(&format!("{env}/")).ok()?;
    Some((url, env))
}

// ── 오류 글 고르기(최근 실패) ──

static LAST: Mutex<Option<(Instant, Failure)>> = Mutex::new(None);
const RECENT: Duration = Duration::from_secs(60);

pub(crate) fn record_failure(f: &Failure, up: &Upstream) {
    log::info!("중계기 → {}: {}", up.display(), failure_text(f));
    if let Ok(mut g) = LAST.lock() {
        *g = Some((Instant::now(), f.clone()));
    }
}

pub(crate) fn record_success(used: AuthUsed) {
    if let AuthUsed::Integrated(s) = used {
        log::debug!("중계기: 통합 인증({s}) 통과");
    }
}

/// 실패를 짧은 글로(비밀 없음).
pub(crate) fn failure_text(f: &Failure) -> String {
    match f {
        Failure::Unreachable(e) => format!("could not connect to the proxy: {e}"),
        Failure::Timeout => "the proxy did not answer in time".into(),
        Failure::BadAnswer(e) => format!("unexpected proxy answer: {e}"),
        Failure::AuthRequired { schemes } => format!("the proxy requires an account ({})", schemes.join(", ")),
        Failure::BasicRejected => "the proxy rejected the configured account".into(),
        Failure::IntegratedRejected { scheme, detail } => format!("{PROXY_INTEGRATED_FAILED} [{scheme}: {detail}]"),
        Failure::IntegratedUnavailable { .. } if !integrated_auth_supported() => PROXY_INTEGRATED_UNSUPPORTED.into(),
        Failure::IntegratedUnavailable { schemes } => format!("the proxy accepts only Windows integrated authentication ({})", schemes.join(", ")),
        Failure::Tls { problem, detail } => format!("{} ({detail})", problem.hint()),
    }
}

/// 407 을 받았을 때 보일 오류 글: 중계기가 최근에 통합 인증을 거절당했으면 그 글, 아니면 [`crate::PROXY_AUTH_REQUIRED`].
/// 앞부분은 늘 [`crate::RestError::is_proxy_auth`]가 알아보는 상수다.
pub fn proxy_auth_error_text() -> String {
    let recent = LAST.lock().ok().and_then(|g| g.clone()).filter(|(at, _)| at.elapsed() < RECENT).map(|(_, f)| f);
    match recent {
        Some(Failure::IntegratedRejected { scheme, detail }) => format!("{PROXY_INTEGRATED_FAILED} [{scheme}: {detail}]"),
        Some(Failure::IntegratedUnavailable { .. }) if !integrated_auth_supported() => PROXY_INTEGRATED_UNSUPPORTED.into(),
        _ => crate::proxy::PROXY_AUTH_REQUIRED.into(),
    }
}

/// 연결 시험용: 업스트림에 `CONNECT dest`를 보내고 인증까지(중계기와 같은 코드) — 터널은 바로 닫는다.
pub(crate) async fn probe_connect(upstream: &Url, dest: &str, timeout: Duration) -> Result<(u16, AuthUsed), Failure> {
    let Some(up) = Upstream::from_url(upstream) else {
        return Err(Failure::BadAnswer("only http:// or https:// proxies can be tested here".into()));
    };
    let d = dest.to_string();
    let make = move |auth: Option<&str>| upstream::connect_head(&d, auth);
    let (_conn, head, used) = upstream::exchange(&up, active(), &make, &[], true, timeout).await?;
    Ok((head.status().unwrap_or(0), used))
}

/// `%xx` 풀기(url 이 계정 칸에 넣은 글).
pub(crate) fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
