//! 사내 프록시(업스트림)와의 주고받기: 요청(CONNECT 또는 평문 HTTP)을 보내고 407 이면 인증을 협상한다.
//!
//! - NTLM·Negotiate 는 **연결 단위** 인증이다. 도전(407 + 토큰) → 답 → 성공이 **같은 TCP 연결**에서 이어져야 하므로
//!   한 연결 위에서 요청을 다시 보내며 토큰만 바꾼다(첫 407 뒤 프록시가 연결을 닫으면 새 연결에서 첫 토큰부터).
//! - 방식 고르기: 설정에 계정이 있고 프록시가 Basic 을 받으면 Basic(사람이 정한 뜻), 아니면 Negotiate(있으면)·NTLM 을 SSPI 로.
//! - 되풀이 금지: Basic 은 한 번, 통합 인증은 핸드셰이크 한 번(서버가 마지막 토큰 뒤에도 407 이면 거절로 본다).
//!   한 요청의 주고받기는 최대 [`MAX_ROUNDS`]번.
//! - 토큰·계정·`Proxy-Authorization` 값은 오류 글에 넣지 않는다.
//! - `https://` 프록시면 TCP 연결 위에 TLS(프록시 호스트 이름 검증, OS 인증서 저장소)를 얹고 그 위에서 같은 일을 한다
//!   (`crate::tls`). NTLM 핸드셰이크도 같은 TLS 연결 위에서 이어진다.

use std::time::{Duration, Instant};

use base64::Engine as _;
use tokio::io::AsyncWriteExt as _;
use tokio::net::TcpStream;
use url::Url;

use super::http::{Conn, Head, HeadError, challenges, response_framing};
use super::sspi::{ClientAuth, Package, Step};
use crate::tls::{ProxyIo, ProxyTlsProblem};

const MAX_ROUNDS: usize = 6;

/// 쓴 인증.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AuthUsed {
    None,
    Basic,
    /// `Negotiate` 또는 `NTLM`.
    Integrated(&'static str),
}

/// 실패(글에 비밀 없음).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    /// 프록시에 연결하지 못했다.
    Unreachable(String),
    Timeout,
    /// HTTP 프록시 답이 아니거나 중간에 닫혔다.
    BadAnswer(String),
    /// 407 인데 쓸 수 있는 방식이 없다(Basic 인데 계정 없음 등). `schemes` = 프록시가 말한 방식.
    AuthRequired { schemes: Vec<String> },
    /// Basic 계정을 보냈는데 407.
    BasicRejected,
    /// 통합 인증을 했는데 거절(마지막 토큰 뒤 407, 또는 SSPI 오류).
    IntegratedRejected { scheme: &'static str, detail: String },
    /// 프록시가 통합 인증만 받는데 꺼져 있거나 이 OS 에서 못 한다.
    IntegratedUnavailable { schemes: Vec<String> },
    /// `https://` 프록시와 TLS 를 맺지 못했다, 또는 `http://`로 적었는데 프록시가 TLS 로 답했다. `detail`에 비밀 없음.
    Tls { problem: ProxyTlsProblem, detail: String },
}

/// 업스트림 하나(사내 프록시, `http://host:port` 또는 `https://host:port`, 계정이 있으면 주소에).
#[derive(Clone)]
pub(crate) struct Upstream {
    pub host: String,
    pub port: u16,
    /// `https://` 프록시(프록시와 TLS).
    pub tls: bool,
    basic: Option<String>,
}

impl std::fmt::Debug for Upstream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Upstream({}{}:{}{})",
            if self.tls { "https://" } else { "" },
            self.host,
            self.port,
            if self.basic.is_some() { ", basic" } else { "" }
        )
    }
}

impl Upstream {
    /// `http://`·`https://` 프록시 주소. 포트가 없으면 스킴 기본(80·443).
    pub(crate) fn from_url(u: &Url) -> Option<Self> {
        let tls = match u.scheme() {
            "http" => false,
            "https" => true,
            _ => return None,
        };
        let host = u.host_str()?.trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
        let port = u.port_or_known_default().unwrap_or(if tls { 443 } else { 8080 });
        let basic = (!u.username().is_empty()).then(|| {
            let user = super::url_decode(u.username());
            let pw = super::url_decode(u.password().unwrap_or(""));
            base64::engine::general_purpose::STANDARD.encode(format!("{user}:{pw}"))
        });
        Some(Self { host, port, tls, basic })
    }

    /// 나눔 열쇠(같은 프록시·같은 계정이면 같은 중계 리스너).
    pub(crate) fn key(&self) -> String {
        // 계정은 열쇠에 값 대신 짧은 지문으로(메모리 안 열쇠라도 글로 늘어놓지 않는다)
        let tag = self.basic.as_deref().map(|b| {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            b.hash(&mut h);
            h.finish()
        });
        format!("{}{}:{}#{:?}", if self.tls { "tls:" } else { "" }, self.host, self.port, tag)
    }

    fn spn(&self) -> String {
        format!("HTTP/{}", self.host)
    }

    fn is_ip(&self) -> bool {
        self.host.parse::<std::net::IpAddr>().is_ok()
    }

    /// 업스트림 이름(진단용, `host:port`).
    pub(crate) fn display(&self) -> String {
        if self.host.contains(':') { format!("[{}]:{}", self.host, self.port) } else { format!("{}:{}", self.host, self.port) }
    }

    async fn connect(&self, deadline: Instant) -> Result<Conn<ProxyIo>, Failure> {
        let left = deadline.saturating_duration_since(Instant::now());
        let s = match tokio::time::timeout(left, TcpStream::connect((self.host.as_str(), self.port))).await {
            Err(_) => return Err(Failure::Timeout),
            Ok(Err(e)) => return Err(Failure::Unreachable(format!("{}: {e}", self.display()))),
            Ok(Ok(s)) => s,
        };
        let _ = s.set_nodelay(true);
        if !self.tls {
            return Ok(Conn::new(ProxyIo::Plain(s)));
        }
        let left = deadline.saturating_duration_since(Instant::now());
        match tokio::time::timeout(left, crate::tls::connect(s, &self.host)).await {
            Err(_) => Err(Failure::Timeout),
            Ok(Err((problem, detail))) => {
                log::info!("프록시 {} 와 TLS 실패({problem:?}): {detail}", self.display());
                Err(Failure::Tls { problem, detail })
            }
            Ok(Ok(io)) => Ok(Conn::new(io)),
        }
    }

    /// `http://` 프록시가 TLS 레코드로 답했는가(받은 바이트) → `https://`로 바꿔 보라는 실패.
    fn tls_hint(&self, c: &Conn<ProxyIo>) -> Option<Failure> {
        (!self.tls && crate::tls::looks_like_tls(&c.buf))
            .then(|| Failure::Tls { problem: ProxyTlsProblem::ExpectsTls, detail: format!("{} sent TLS bytes to a plain HTTP request", self.display()) })
    }
}

/// 업스트림에 요청 하나를 보내 407 이 아닌 답 머리까지 받는다(필요하면 인증 협상).
/// `head(auth)`가 보낼 머리(끝 빈 줄 포함)를 만든다 — `auth`는 `Proxy-Authorization` 값(`Basic …`/`NTLM …`).
/// `body`는 그 뒤에 붙는다(평문 HTTP 요청 본문). 받은 답의 본문은 돌려준 `Conn`에 남아 있다.
pub(crate) async fn exchange(
    up: &Upstream,
    integrated: bool,
    head: &(dyn Fn(Option<&str>) -> Vec<u8> + Sync),
    body: &[u8],
    connect: bool,
    timeout: Duration,
) -> Result<(Conn<ProxyIo>, Head, AuthUsed), Failure> {
    let deadline = Instant::now() + timeout;
    let mut conn: Option<Conn<ProxyIo>> = None;
    let mut auth: Option<String> = None;
    let mut used = AuthUsed::None;
    let mut ctx: Option<(ClientAuth, &'static str)> = None;
    let mut sent_basic = false;
    for _ in 0..MAX_ROUNDS {
        let mut c = match conn.take() {
            Some(c) => c,
            None => up.connect(deadline).await?,
        };
        let mut bytes = head(auth.as_deref());
        bytes.extend_from_slice(body);
        let left = deadline.saturating_duration_since(Instant::now());
        let sent = tokio::time::timeout(left, c.s.write_all(&bytes)).await;
        drop(bytes);
        match sent {
            Err(_) => return Err(Failure::Timeout),
            Ok(Err(e)) => return Err(Failure::BadAnswer(e.to_string())),
            Ok(Ok(())) => {}
        }
        let left = deadline.saturating_duration_since(Instant::now());
        let h = match tokio::time::timeout(left, c.read_head()).await {
            Err(_) => return Err(up.tls_hint(&c).unwrap_or(Failure::Timeout)),
            Ok(Err(HeadError::Closed)) => return Err(Failure::BadAnswer(format!("{} closed the connection", up.display()))),
            Ok(Err(HeadError::TooLarge)) => return Err(Failure::BadAnswer("the proxy response headers are too long".into())),
            Ok(Err(HeadError::Bad)) => return Err(up.tls_hint(&c).unwrap_or_else(|| Failure::BadAnswer("not an HTTP proxy answer".into()))),
            Ok(Err(HeadError::Io(e))) => return Err(up.tls_hint(&c).unwrap_or_else(|| Failure::BadAnswer(e.to_string()))),
            Ok(Ok(h)) => h,
        };
        let Some(status) = h.status() else { return Err(Failure::BadAnswer("not an HTTP proxy answer".into())) };
        if status != 407 {
            return Ok((c, h, used));
        }
        let offered = challenges(&h);
        let schemes: Vec<String> = offered.iter().map(|(s, _)| s.clone()).collect();
        let has = |name: &str| offered.iter().any(|(s, _)| s.eq_ignore_ascii_case(name));
        // 407 본문 버리기(같은 연결을 이어 쓰려면 본문을 다 읽어야 한다)
        let framing = response_framing(&h, false, connect);
        let reusable = !h.closes() && framing != super::http::Framing::UntilClose;
        let drained = if reusable { c.body::<tokio::io::Sink>(framing, None).await.is_ok() } else { false };
        let keep = reusable && drained;

        if let Some((mut cx, scheme)) = ctx.take() {
            // 핸드셰이크 중: 그 방식의 도전 토큰이 와야 한다(맨 방식 이름만 오면 = 거절)
            let token = offered.iter().find(|(s, _)| s.eq_ignore_ascii_case(scheme)).and_then(|(_, t)| t.clone());
            let Some(token) = token else {
                return Err(Failure::IntegratedRejected { scheme, detail: "the proxy rejected the Windows account (HTTP 407 after the handshake)".into() });
            };
            let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(token.trim()) else {
                return Err(Failure::IntegratedRejected { scheme, detail: "the proxy sent a malformed challenge".into() });
            };
            if !keep {
                return Err(Failure::IntegratedRejected { scheme, detail: "the proxy closed the connection during the handshake (connection-based authentication needs one connection)".into() });
            }
            let (back, r) = step_blocking(cx, Some(raw)).await;
            cx = back;
            match r {
                Ok(Step::Continue(t)) | Ok(Step::Done(Some(t))) => {
                    auth = Some(format!("{scheme} {}", base64::engine::general_purpose::STANDARD.encode(t)));
                    ctx = Some((cx, scheme));
                }
                Ok(Step::Done(None)) => {
                    return Err(Failure::IntegratedRejected { scheme, detail: "the proxy asked again after the handshake finished".into() });
                }
                Err(e) => return Err(Failure::IntegratedRejected { scheme, detail: e }),
            }
            conn = Some(c);
            continue;
        }
        if sent_basic {
            return Err(Failure::BasicRejected);
        }
        if let Some(b) = &up.basic
            && has("basic")
        {
            sent_basic = true;
            used = AuthUsed::Basic;
            auth = Some(format!("Basic {b}"));
            conn = keep.then_some(c);
            continue;
        }
        let pick = if has("negotiate") && !(up.is_ip() && has("ntlm")) {
            Some((Package::Negotiate, "Negotiate"))
        } else if has("ntlm") {
            Some((Package::Ntlm, "NTLM"))
        } else {
            None
        };
        let Some((package, scheme)) = pick else {
            return Err(Failure::AuthRequired { schemes });
        };
        if !integrated || !cfg!(windows) {
            // Basic 도 받으면 계정 문제로(계정을 넣으면 된다), 통합 인증만이면 통합 인증 문제로
            return Err(if has("basic") { Failure::AuthRequired { schemes } } else { Failure::IntegratedUnavailable { schemes } });
        }
        let spn = up.spn();
        let cx = match tokio::task::spawn_blocking(move || ClientAuth::new(package, &spn)).await {
            Ok(Ok(cx)) => cx,
            Ok(Err(e)) => return Err(Failure::IntegratedRejected { scheme, detail: e }),
            Err(e) => return Err(Failure::IntegratedRejected { scheme, detail: e.to_string() }),
        };
        let (cx, r) = step_blocking(cx, None).await;
        match r {
            Ok(Step::Continue(t)) | Ok(Step::Done(Some(t))) => {
                auth = Some(format!("{scheme} {}", base64::engine::general_purpose::STANDARD.encode(t)));
                used = AuthUsed::Integrated(scheme);
                ctx = Some((cx, scheme));
            }
            Ok(Step::Done(None)) => return Err(Failure::IntegratedRejected { scheme, detail: "no token".into() }),
            Err(e) => return Err(Failure::IntegratedRejected { scheme, detail: e }),
        }
        // 첫 407 뒤라면 새 연결이어도 된다(핸드셰이크는 다음 연결에서 시작)
        conn = keep.then_some(c);
    }
    match ctx {
        Some((_, scheme)) => Err(Failure::IntegratedRejected { scheme, detail: "too many authentication rounds".into() }),
        None => Err(Failure::BadAnswer("too many authentication rounds".into())),
    }
}

/// SSPI 한 걸음을 막는 스레드에서(Kerberos 는 KDC 를 부를 수 있다).
async fn step_blocking(mut cx: ClientAuth, input: Option<Vec<u8>>) -> (ClientAuth, Result<Step, String>) {
    match tokio::task::spawn_blocking(move || {
        let r = cx.step(input.as_deref());
        (cx, r)
    })
    .await
    {
        Ok(v) => v,
        Err(e) => panic!("SSPI step task failed: {e}"),
    }
}

/// CONNECT 머리.
pub(crate) fn connect_head(target: &str, auth: Option<&str>) -> Vec<u8> {
    let mut s = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\nProxy-Connection: Keep-Alive\r\n");
    if let Some(a) = auth {
        s.push_str("Proxy-Authorization: ");
        s.push_str(a);
        s.push_str("\r\n");
    }
    s.push_str("\r\n");
    s.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_hides_account() {
        let u = Upstream::from_url(&Url::parse("http://kim:s3cret@proxy.corp:3128/").unwrap()).unwrap();
        assert!(!u.key().contains("s3cret") && !u.key().contains("kim"));
        assert!(!format!("{u:?}").contains("s3cret"));
        assert_eq!(u.spn(), "HTTP/proxy.corp");
        let tls = Upstream::from_url(&Url::parse("https://proxy.corp/").unwrap()).unwrap();
        assert!(tls.tls && tls.port == 443, "https:// proxy = TLS, default port 443");
        assert_ne!(tls.key(), Upstream::from_url(&Url::parse("http://proxy.corp:443/").unwrap()).unwrap().key());
        assert!(Upstream::from_url(&Url::parse("socks5://proxy.corp:1080/").unwrap()).is_none());
    }
}
