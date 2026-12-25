//! HTTP 가 아닌 TCP 연결(SSH 터널 첫 홉 등)을 **같은 프록시 정책**으로 보낸다(docs/43 10.7 'SSH 프록시 경유').
//!
//! - 길은 [`crate::set_process_proxy`]로 정한 프로세스 정책 그대로다(시스템·PAC·직접 지정·우회 목록·루프백은 늘 바로).
//!   목적지 `host:port`를 `https://host:port/`로 보고 고른다(CONNECT 터널을 쓰는 HTTPS 와 같은 규칙 — PAC 에도 이 꼴만 넘긴다).
//! - 프록시가 골라지면 그 프록시에 `CONNECT host:port`를 보내고 2xx 면 그 TCP 연결을 그대로 돌려준다. 407 이면
//!   통합 인증 중계기와 **같은 협상 코드**(`relay::upstream::exchange`: 설정 계정이면 Basic, 아니면 SSPI Negotiate/NTLM)를
//!   이 프로세스 안에서 바로 쓴다 — 로컬 중계기 리스너를 한 번 더 거치지 않는다(같은 신원·같은 되풀이 금지 규칙).
//! - 목적지 이름은 **프록시가** 푼다(이 PC 에서 풀지 않는다). SSRF 검사([`crate::NetGuard`])는 하지 않는다 —
//!   사용자가 데이터 소스 대화상자에 적은 주소용이다(스크립트·AI 가 만든 요청에는 쓰지 않는다).
//! - 오류·로그에는 프록시 `host:port`만 넣는다(계정·암호·`Proxy-Authorization` 값 없음).
//! - `https://` 프록시는 TCP 위에 TLS(프록시 호스트 이름 검증, OS 인증서 저장소)를 얹고 그 안에서 CONNECT 한다
//!   (`crate::tls`). 돌려주는 스트림은 그 TLS 연결이다(그 안이 SSH). TLS 실패는 [`TcpProxyError::Tls`].
//! - `http://`·`https://` 밖의 프록시(OS 환경 변수의 `socks5://` 등)는 [`TcpProxyError::Unsupported`].

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use url::Url;

use crate::proxy::RouteSource;
use crate::relay::{self, Failure, Upstream};
use crate::tls::{ProxyIo, ProxyTlsProblem};

/// 프록시 CONNECT 로 얻은 스트림(평문 TCP 또는 `https://` 프록시면 TLS). 프록시가 2xx 머리 뒤에 이미 보낸 바이트
/// (예: SSH 서버 인사말)를 먼저 읽게 한다.
pub struct ProxiedStream {
    s: ProxyIo,
    pre: Vec<u8>,
    off: usize,
}

impl ProxiedStream {
    /// 프록시와의 구간이 TLS(`https://` 프록시)인가.
    pub fn is_tls(&self) -> bool {
        self.s.is_tls()
    }
}

impl std::fmt::Debug for ProxiedStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProxiedStream").field("tls", &self.s.is_tls()).field("buffered", &(self.pre.len() - self.off)).finish()
    }
}

impl AsyncRead for ProxiedStream {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let me = self.get_mut();
        if me.off < me.pre.len() {
            let n = (me.pre.len() - me.off).min(buf.remaining());
            buf.put_slice(&me.pre[me.off..me.off + n]);
            me.off += n;
            if me.off == me.pre.len() {
                me.pre = Vec::new();
                me.off = 0;
            }
            return Poll::Ready(Ok(()));
        }
        Pin::new(&mut me.s).poll_read(cx, buf)
    }
}

impl AsyncWrite for ProxiedStream {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().s).poll_write(cx, buf)
    }
    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().s).poll_flush(cx)
    }
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().s).poll_shutdown(cx)
    }
}

/// TCP 목적지 하나의 길(진단·연결 시험 표시용, 계정 없음).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TcpRoute {
    /// 프록시 `host:port`(없으면 바로).
    pub proxy: Option<String>,
    pub source: RouteSource,
    /// 통합 인증(중계기 협상)이 켜져 있고 이 OS 에서 되는가.
    pub integrated: bool,
}

/// 프록시를 거친 TCP 연결 실패. 글에 계정·암호·토큰은 없다(`proxy` = `host:port`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TcpProxyError {
    /// 프록시 설정이 틀렸다(직접 지정 주소 등).
    Config(String),
    /// 프록시에 연결하지 못했다(이름·TCP), 또는 HTTP 프록시 답이 아니다.
    Unreachable { proxy: String, detail: String },
    Timeout { proxy: String },
    /// HTTP 407 — 인증 실패(통합 인증 거절 포함). `text` = [`crate::proxy_auth_error_text`] 꼴 글.
    Auth { proxy: String, text: String },
    /// 프록시가 이 목적지의 CONNECT 를 거절했다(403·405 등). 사내 프록시는 흔히 443 외 포트를 막는다.
    Refused { proxy: String, status: u16 },
    /// `https://` 프록시와 TLS 를 맺지 못했다(인증서·이름·평문 프록시), 또는 `http://`로 적었는데 프록시가 TLS 로 답했다.
    Tls { proxy: String, problem: ProxyTlsProblem, detail: String },
    /// `socks5://` 등 이 길로 못 가는 프록시.
    Unsupported { proxy: String, detail: String },
}

impl TcpProxyError {
    /// 프록시 `host:port`(설정 오류면 `None`).
    pub fn proxy(&self) -> Option<&str> {
        match self {
            Self::Config(_) => None,
            Self::Unreachable { proxy, .. }
            | Self::Timeout { proxy }
            | Self::Auth { proxy, .. }
            | Self::Refused { proxy, .. }
            | Self::Tls { proxy, .. }
            | Self::Unsupported { proxy, .. } => Some(proxy),
        }
    }
}

impl std::fmt::Display for TcpProxyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Config(e) => write!(f, "the proxy settings are invalid: {e}"),
            Self::Unreachable { proxy, detail } => write!(f, "could not connect to the proxy {proxy}: {detail}"),
            Self::Timeout { proxy } => write!(f, "the proxy {proxy} did not answer in time"),
            Self::Auth { proxy, text } => write!(f, "{text} [{proxy}]"),
            Self::Refused { proxy, status } => write!(f, "the proxy {proxy} refused the CONNECT tunnel (HTTP {status})"),
            Self::Tls { proxy, problem, detail } => write!(f, "{} [{proxy}] ({detail})", problem.hint()),
            Self::Unsupported { proxy, detail } => write!(f, "{detail} [{proxy}]"),
        }
    }
}

impl std::error::Error for TcpProxyError {}

/// `host:port` → 프록시 정책을 물을 URL(`https://host:port/`). IPv6 는 대괄호.
fn dest_url(host: &str, port: u16) -> Option<Url> {
    let h = host.trim().trim_start_matches('[').trim_end_matches(']');
    if h.is_empty() {
        return None;
    }
    let h = if h.contains(':') { format!("[{h}]") } else { h.to_string() };
    Url::parse(&format!("https://{h}:{port}/")).ok()
}

/// CONNECT 대상 글(`host:port`, IPv6 는 대괄호).
fn connect_target(host: &str, port: u16) -> String {
    let h = host.trim().trim_start_matches('[').trim_end_matches(']');
    if h.contains(':') { format!("[{h}]:{port}") } else { format!("{h}:{port}") }
}

fn host_port(u: &Url) -> String {
    crate::proxy::proxy_label(u)
}

/// 프로세스 정책이 이 목적지에 고른 사내 프록시(계정 포함, 중계기 없이). 막는다(PAC 해석) — 비동기는 [`tcp_route`].
fn upstream_for(host: &str, port: u16) -> Result<Option<Url>, TcpProxyError> {
    let Some(url) = dest_url(host, port) else { return Ok(None) };
    match crate::proxy::process_plan() {
        None | Some(Ok(None)) => Ok(None),
        Some(Err(e)) => Err(TcpProxyError::Config(e)),
        Some(Ok(Some(plan))) => Ok(plan.upstream_route(&url)),
    }
}

/// 프로세스 프록시 정책으로 `host:port`(TCP)가 어디로 가는지(계정 없음). PAC 해석은 다른 스레드에서.
pub async fn tcp_route(host: &str, port: u16) -> Result<TcpRoute, TcpProxyError> {
    let (h, url) = (host.to_string(), dest_url(host, port));
    let source = match (&url, crate::proxy::process_plan()) {
        (Some(u), Some(Ok(Some(plan)))) => {
            let (plan, u) = (plan.clone(), u.clone());
            tokio::task::spawn_blocking(move || plan.describe(&u)).await.map(|r| r.source).unwrap_or(RouteSource::Direct)
        }
        _ => RouteSource::Direct,
    };
    let up = tokio::task::spawn_blocking(move || upstream_for(&h, port)).await.map_err(|e| TcpProxyError::Config(e.to_string()))??;
    Ok(TcpRoute {
        proxy: up.as_ref().map(host_port),
        source: if up.is_some() { source } else { RouteSource::Direct },
        integrated: relay::active(),
    })
}

/// 프로세스 프록시 정책을 따라 `host:port`에 TCP 로 붙는다.
/// - 정책이 바로(정하지 않음·사용 안 함·우회 목록·루프백·PAC `DIRECT`)면 `Ok(None)` — 부른 쪽이 늘 하던 대로 직접 연결한다.
/// - 프록시면 `CONNECT host:port`를 보내 터널을 연다: `Ok(Some((스트림, 프록시 host:port)))`.
///
/// `timeout`은 프록시 연결 + 인증 협상 + CONNECT 답 전체.
pub async fn connect_tcp(host: &str, port: u16, timeout: Duration) -> Result<Option<(ProxiedStream, String)>, TcpProxyError> {
    let h = host.to_string();
    let up = tokio::task::spawn_blocking(move || upstream_for(&h, port)).await.map_err(|e| TcpProxyError::Config(e.to_string()))??;
    let Some(up_url) = up else { return Ok(None) };
    let shown = host_port(&up_url);
    let Some(up) = Upstream::from_url(&up_url) else {
        return Err(TcpProxyError::Unsupported { proxy: shown, detail: "only http:// or https:// proxies can carry a CONNECT tunnel here".into() });
    };
    let target = connect_target(host, port);
    let make = {
        let t = target.clone();
        move |auth: Option<&str>| relay::connect_head(&t, auth)
    };
    match relay::exchange(&up, relay::active(), &make, &[], true, timeout).await {
        Ok((conn, head, used)) => {
            let status = head.status().unwrap_or(0);
            if !(200..300).contains(&status) {
                log::info!("프록시 {shown} 가 CONNECT {target} 를 거절함(HTTP {status})");
                return Err(TcpProxyError::Refused { proxy: shown, status });
            }
            relay::record_success(used);
            log::info!("프록시 {shown} 를 거쳐 {target} 에 연결함");
            let relay::Conn { s, buf: pre } = conn;
            s.set_nodelay(true);
            Ok(Some((ProxiedStream { s, pre, off: 0 }, shown)))
        }
        Err(f) => Err(map_failure(&f, &up, shown)),
    }
}

fn map_failure(f: &Failure, up: &Upstream, proxy: String) -> TcpProxyError {
    match f {
        Failure::Timeout => TcpProxyError::Timeout { proxy },
        Failure::Unreachable(e) | Failure::BadAnswer(e) => TcpProxyError::Unreachable { proxy, detail: e.clone() },
        Failure::Tls { problem, detail } => TcpProxyError::Tls { proxy, problem: *problem, detail: detail.clone() },
        Failure::IntegratedRejected { .. } | Failure::IntegratedUnavailable { .. } => {
            relay::record_failure(f, up);
            TcpProxyError::Auth { proxy, text: crate::relay::proxy_auth_error_text() }
        }
        Failure::AuthRequired { .. } | Failure::BasicRejected => {
            relay::record_failure(f, up);
            TcpProxyError::Auth { proxy, text: format!("{}: {}", crate::proxy::PROXY_AUTH_REQUIRED, relay::failure_text(f)) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destination_urls_and_targets() {
        assert_eq!(dest_url("bastion.corp", 22).unwrap().as_str(), "https://bastion.corp:22/");
        assert_eq!(dest_url("::1", 22).unwrap().host_str(), Some("[::1]"));
        assert!(dest_url(" ", 22).is_none());
        assert_eq!(connect_target("bastion.corp", 22), "bastion.corp:22");
        assert_eq!(connect_target("[2001:db8::1]", 2222), "[2001:db8::1]:2222");
    }

    #[test]
    fn errors_show_proxy_host_only() {
        let e = TcpProxyError::Refused { proxy: "proxy.corp:3128".into(), status: 403 };
        assert!(e.to_string().contains("HTTP 403") && e.to_string().contains("proxy.corp:3128"));
        assert_eq!(e.proxy(), Some("proxy.corp:3128"));
    }
}
