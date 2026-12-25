//! lumiStudio REST 클라이언트(docs/13)의 첫 조각. 툴킷 독립.
//!
//! 지금 있는 것: 허용 목록을 지키는 [`RestClient`](reqwest 0.13 + rustls ring·OS 인증서 검증기, lumi-ai 와 같은 구성),
//! [`NetGuard`](호스트 허용 목록·HTTPS 기본·SSRF 주소 차단, DNS 결과까지 검사), 리다이렉트 걸음마다 검사,
//! 응답 본문 크기 한도, 프로세스 전체 동시 요청 한도([`MAX_CONCURRENT`]). 미래를 버리면 요청이 끊긴다(소켓 닫힘).
//! 프록시([`set_process_proxy`], `proxy.rs`): 켜도 SSRF 검사가 빠지지 않게 보내기 전 사전 DNS 검사·리다이렉트 직접 따라가기.
//! Windows PAC·자동 감지는 WinHTTP 로 해석만(`winhttp.rs`), 다른 reqwest 클라이언트에 같은 프록시 걸기([`configure_reqwest`]),
//! 자식 프로세스용 환경 변수([`proxy_env_for`]), 연결 시험·진단([`probe`]).
//! 사내 프록시 Windows 통합 인증(NTLM·Kerberos): 앱 안 로컬 인증 중계기([`set_integrated_auth`], `relay/` — 127.0.0.1 리스너가
//! SSPI 로 407 핸드셰이크를 대신, 모든 소비자가 같이 쓴다).
//! HTTP 가 아닌 TCP(SSH 터널 첫 홉): [`connect_tcp`]가 같은 프록시 정책으로 `CONNECT host:port` 터널을 연다(`tcp.rs`, 협상 코드는 중계기와 같다).
//! 아직 없는 것(docs/13 3절): 인증 갱신·재시도 계층·압축·스트리밍·JSON → Dataset. 재시도는 호출자(스크립트 서비스)가 한다.

mod client;
mod diagnose;
mod guard;
mod proxy;
mod relay;
mod socks5;
mod tcp;
mod tls;
#[cfg(test)]
mod tls_tests;
#[cfg(windows)]
mod winhttp;

pub use client::{ClientOptions, MAX_CONCURRENT, Request, Response, RestClient, RestError};
pub use diagnose::{ProbeOutcome, ProbeReport, probe};
pub use guard::{AddrClass, HostRule, NetGuard, Refusal, classify};
pub use proxy::{
    PROXY_AUTH_REQUIRED, ProxyEnv, ProxyMode, ProxySettings, RouteInfo, RouteSource, configure_reqwest, describe_route, describe_route_async,
    parse_address as parse_proxy_address, parse_pac_url, prepare_route, process_proxy, proxy_env_for, set_process_proxy,
};
pub use relay::{
    PROXY_INTEGRATED_FAILED, PROXY_INTEGRATED_UNSUPPORTED, integrated_auth, integrated_auth_supported, proxy_auth_error_text, set_integrated_auth,
};
pub use socks5::{Socks5Error, connect_socks5, parse_socks5_address, socks5_reply_text};
pub use tcp::{ProxiedStream, TcpProxyError, TcpRoute, connect_tcp, tcp_route};
pub use tls::ProxyTlsProblem;
pub use url::{Host, Url};
