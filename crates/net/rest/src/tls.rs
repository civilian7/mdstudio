//! TLS 공용 조각: 이 크레이트의 모든 TLS(목적지·`https://` 프록시)가 같은 구성(rustls ring 공급자 + OS 인증서 검증기)을 쓴다.
//!
//! `https://` 프록시(프록시 서버 자체와 TLS 로 통신, docs/24 '사내 프록시' > 'https:// 프록시'):
//! - reqwest 경로([`crate::RestClient`]·[`crate::configure_reqwest`])는 reqwest(rustls)가 프록시 URL 스킴이 `https`면
//!   프록시에 TLS 로 붙는다(reqwest 0.13 `connect_via_proxy`·hyper-rustls — 같은 `ClientConfig`, ALPN 만 뺀 사본).
//! - 통합 인증 중계기의 업스트림 연결(`relay/upstream.rs`)과 SSH 터널 첫 홉([`crate::connect_tcp`])은 이 모듈의 [`connect`]로
//!   TCP 위에 TLS 를 얹은 [`ProxyIo`]에서 CONNECT·SSPI 핸드셰이크를 한다(NTLM 은 연결 단위 — 같은 TLS 연결에서).
//! - 프록시 서버 인증서는 OS 인증서 저장소로 검증한다(회사 루트 CA 가 OS 에 있으면 통과). **검증을 끄는 길은 없다** —
//!   이름이 안 맞는 프록시는 오류 글로 안내만 한다. 시험만 `#[cfg(test)]` 추가 신뢰 루트를 넣는다([`set_test_roots`]).
//! - 실패는 [`ProxyTlsProblem`]으로 나눈다(인증서를 못 믿음·이름 불일치·프록시가 TLS 를 안 함·`http://`로 적었는데 TLS 만 받음).

use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use rustls::client::danger::ServerCertVerifier;
use rustls::pki_types::ServerName;
use rustls::{CertificateError, ClientConfig};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;

/// `https://` 프록시 TLS 실패의 종류(글에는 프록시 `host:port`만, 계정·토큰 없음).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProxyTlsProblem {
    /// 프록시 서버 인증서를 믿을 수 없다(회사 루트 CA 가 OS 인증서 저장소에 없음·자체 서명·만료).
    Untrusted,
    /// 프록시 인증서의 이름이 적은 프록시 호스트와 다르다.
    NameMismatch,
    /// `https://`로 적었는데 프록시가 TLS 를 하지 않는다(평문 HTTP 프록시) — `http://`로 바꿔 볼 것.
    NotTls,
    /// `http://`로 적었는데 프록시가 TLS 로만 답한다 — `https://`로 바꿔 볼 것.
    ExpectsTls,
    /// 그 밖 TLS 오류(프로토콜 판·암호 묶음 등).
    Other,
}

impl ProxyTlsProblem {
    /// 짧은 영어 안내(오류 글 앞부분).
    pub fn hint(self) -> &'static str {
        match self {
            Self::Untrusted => "the proxy's TLS certificate is not trusted (install the company root certificate in the OS certificate store, or ask IT)",
            Self::NameMismatch => "the proxy's TLS certificate does not match the proxy host name (write the host name the certificate was issued for)",
            Self::NotTls => "the proxy did not answer TLS - it may be a plain HTTP proxy: try http:// instead of https://",
            Self::ExpectsTls => "the proxy answered with TLS - it may be an HTTPS proxy: try https:// instead of http://",
            Self::Other => "TLS handshake with the proxy failed",
        }
    }
}

#[cfg(test)]
static TEST_ROOTS: std::sync::Mutex<Option<Arc<rustls::RootCertStore>>> = std::sync::Mutex::new(None);

/// 시험 전용: OS 인증서 저장소 대신 이 루트들을 믿는다(`None` = 원래대로). 운영 빌드에는 없다.
#[cfg(test)]
pub(crate) fn set_test_roots(roots: Option<Vec<rustls::pki_types::CertificateDer<'static>>>) {
    let store = roots.map(|certs| {
        let mut s = rustls::RootCertStore::empty();
        for c in certs {
            s.add(c).expect("test root");
        }
        Arc::new(s)
    });
    *TEST_ROOTS.lock().unwrap_or_else(|e| e.into_inner()) = store;
}

/// 인증서 검증기(OS 인증서 저장소). 검증을 끄는 선택은 없다.
pub(crate) fn verifier(provider: &Arc<rustls::crypto::CryptoProvider>) -> Result<Arc<dyn ServerCertVerifier>, String> {
    #[cfg(test)]
    if let Some(roots) = TEST_ROOTS.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return rustls::client::WebPkiServerVerifier::builder_with_provider(roots, provider.clone())
            .build()
            .map(|v| v as Arc<dyn ServerCertVerifier>)
            .map_err(|e| e.to_string());
    }
    rustls_platform_verifier::Verifier::new(provider.clone()).map(|v| Arc::new(v) as Arc<dyn ServerCertVerifier>).map_err(|e| e.to_string())
}

/// 이 크레이트의 TLS 구성(ring + OS 검증기, ALPN 없음 — 프록시와는 HTTP/1.1).
pub(crate) fn client_config() -> Result<ClientConfig, String> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let v = verifier(&provider)?;
    Ok(ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(v)
        .with_no_client_auth())
}

/// 프록시와의 연결: 평문 TCP 또는 TCP 위 TLS(`https://` 프록시).
pub(crate) enum ProxyIo {
    Plain(TcpStream),
    Tls(Box<tokio_rustls::client::TlsStream<TcpStream>>),
}

impl std::fmt::Debug for ProxyIo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Plain(_) => "ProxyIo::Plain",
            Self::Tls(_) => "ProxyIo::Tls",
        })
    }
}

impl ProxyIo {
    pub(crate) fn set_nodelay(&self, on: bool) {
        let tcp = match self {
            Self::Plain(s) => s,
            Self::Tls(t) => t.get_ref().0,
        };
        let _ = tcp.set_nodelay(on);
    }

    /// 프록시와 TLS 인가.
    pub(crate) fn is_tls(&self) -> bool {
        matches!(self, Self::Tls(_))
    }
}

impl AsyncRead for ProxyIo {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_read(cx, buf),
            Self::Tls(s) => Pin::new(s.as_mut()).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for ProxyIo {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_write(cx, buf),
            Self::Tls(s) => Pin::new(s.as_mut()).poll_write(cx, buf),
        }
    }
    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_flush(cx),
            Self::Tls(s) => Pin::new(s.as_mut()).poll_flush(cx),
        }
    }
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_shutdown(cx),
            Self::Tls(s) => Pin::new(s.as_mut()).poll_shutdown(cx),
        }
    }
}

/// TLS 핸드셰이크 실패 → 종류·짧은 까닭(비밀 없음).
pub(crate) fn classify(e: &io::Error) -> (ProxyTlsProblem, String) {
    let detail = e.to_string();
    if let Some(r) = e.get_ref().and_then(|x| x.downcast_ref::<rustls::Error>()) {
        return (classify_rustls(r), r.to_string());
    }
    // 핸드셰이크 중에 프록시가 닫았다(평문 프록시가 ClientHello 를 받고 닫을 때가 흔하다)
    if matches!(e.kind(), io::ErrorKind::UnexpectedEof | io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted) {
        return (ProxyTlsProblem::NotTls, detail);
    }
    (ProxyTlsProblem::Other, detail)
}

fn classify_rustls(e: &rustls::Error) -> ProxyTlsProblem {
    use rustls::Error as E;
    match e {
        E::InvalidCertificate(CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. }) => ProxyTlsProblem::NameMismatch,
        E::InvalidCertificate(_) => ProxyTlsProblem::Untrusted,
        // 'HTTP/1.1 400 …' 같은 평문 답이 TLS 레코드로 읽혔다
        E::InvalidMessage(_) => ProxyTlsProblem::NotTls,
        _ => ProxyTlsProblem::Other,
    }
}

/// `http://`로 보냈는데 받은 바이트가 TLS 레코드 머리(경고 0x15·핸드셰이크 0x16, 판 0x03)인가.
pub(crate) fn looks_like_tls(b: &[u8]) -> bool {
    b.len() >= 2 && matches!(b[0], 0x15 | 0x16) && b[1] == 0x03
}

/// TCP 위에 TLS(서버 이름 = 프록시 호스트, IP 면 IP 로 검증).
pub(crate) async fn connect(tcp: TcpStream, host: &str) -> Result<ProxyIo, (ProxyTlsProblem, String)> {
    let cfg = client_config().map_err(|e| (ProxyTlsProblem::Other, e))?;
    let name = ServerName::try_from(host.trim_start_matches('[').trim_end_matches(']').to_string())
        .map_err(|_| (ProxyTlsProblem::Other, format!("'{host}' is not a valid TLS server name")))?;
    let tls = tokio_rustls::TlsConnector::from(Arc::new(cfg)).connect(name, tcp).await.map_err(|e| classify(&e))?;
    Ok(ProxyIo::Tls(Box::new(tls)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_rustls_errors() {
        let io_err = |e: rustls::Error| io::Error::new(io::ErrorKind::InvalidData, e);
        assert_eq!(classify(&io_err(rustls::Error::InvalidCertificate(CertificateError::UnknownIssuer))).0, ProxyTlsProblem::Untrusted);
        assert_eq!(classify(&io_err(rustls::Error::InvalidCertificate(CertificateError::NotValidForName))).0, ProxyTlsProblem::NameMismatch);
        assert_eq!(classify(&io_err(rustls::Error::InvalidMessage(rustls::InvalidMessage::InvalidContentType))).0, ProxyTlsProblem::NotTls);
        assert_eq!(classify(&io::Error::from(io::ErrorKind::UnexpectedEof)).0, ProxyTlsProblem::NotTls);
        assert!(looks_like_tls(&[0x15, 0x03, 0x03, 0x00, 0x02]) && looks_like_tls(&[0x16, 0x03, 0x01]));
        assert!(!looks_like_tls(b"HTTP/1.1 200 OK"));
    }
}
