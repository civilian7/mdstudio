//! `https://` 프록시(프록시와 TLS) 시험: 127.0.0.1 가짜 TLS 프록시. 바깥 네트워크는 쓰지 않는다.
//!
//! 인증서·키는 `tests/fixtures/tls-test-only/`(시험 전용 — 비밀 아님, 운영 코드는 읽지 않는다)를 `include_bytes!`로 넣고,
//! 시험 CA 는 `#[cfg(test)]` 신뢰 루트([`crate::tls::set_test_roots`])로만 믿는다(운영 코드에 검증 끄기 길 없음).
//!
//! 덮는 것: ① reqwest 경로(`RestClient`)가 `https://` 프록시에 TLS 로 붙어 CONNECT(+그 안 목적지 TLS)·평문 절대 URI 요청
//! ② `connect_tcp`(SSH 첫 홉)가 TLS 프록시 위 CONNECT 로 붙고 SSH 인사말 바이트를 지키며, 그 위에서 russh 가 키 교환·인증까지
//! ③ 실패 구분: 인증서를 못 믿음·이름 불일치·평문 프록시에 https://·TLS 프록시에 http:// ④ 오류 글에 비밀 없음.
//! 통합 인증(SSPI NTLM 3회전)이 TLS 위에서 서는 시험은 `relay/tests.rs`(Windows).

use std::sync::{Arc, Mutex, Once};
use std::time::Duration;

use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;

use crate::relay::Conn;
use crate::tls::ProxyTlsProblem;
use crate::{ClientOptions, NetGuard, ProbeOutcome, ProxyMode, ProxySettings, Request, RestClient, TcpProxyError, Url};

macro_rules! fixture {
    ($name:literal) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tls-test-only/", $name)).as_slice()
    };
}

pub(crate) fn certs(pem: &[u8]) -> Vec<CertificateDer<'static>> {
    CertificateDer::pem_slice_iter(pem).collect::<Result<Vec<_>, _>>().expect("test cert")
}

/// 시험 CA 를 신뢰 루트로(한 번, 되돌리지 않는다 — 이 크레이트의 다른 단위 시험은 실제 공개 인증서를 쓰지 않는다).
pub(crate) fn trust_test_ca() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| crate::tls::set_test_roots(Some(certs(fixture!("ca.crt")))));
}

/// 시험 전용 인증서로 TLS 받는 쪽. `which`: `proxy`(SAN localhost·127.0.0.1)·`wrong-name`·`untrusted`·`target`(SAN 93.184.216.34).
pub(crate) fn acceptor(which: &str) -> TlsAcceptor {
    let (crt, key) = match which {
        "proxy" => (fixture!("proxy.crt"), fixture!("proxy.key")),
        "wrong-name" => (fixture!("wrong-name.crt"), fixture!("wrong-name.key")),
        "untrusted" => (fixture!("untrusted.crt"), fixture!("untrusted.key")),
        "target" => (fixture!("target.crt"), fixture!("target.key")),
        other => panic!("{other}"),
    };
    let key = PrivateKeyDer::from_pem_slice(key).expect("test key");
    let cfg = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(certs(crt), key)
        .unwrap();
    TlsAcceptor::from(Arc::new(cfg))
}

#[derive(Default, Debug)]
pub(crate) struct Seen {
    /// 받은 요청 첫 줄(TLS 안에서).
    pub lines: Vec<String>,
    /// 받는 쪽 TLS 핸드셰이크 실패 글.
    pub tls_errors: Vec<String>,
    pub connections: usize,
}

/// 가짜 프록시. `tls` = 받는 쪽 인증서(`None` = 평문 HTTP 프록시). `forward` = CONNECT 를 이 주소로 중계(없으면 받은 대상 그대로).
/// CONNECT `93.184.216.34:443` = 목적지 흉내(200 뒤 같은 스트림에서 목적지 TLS 를 받고 HTTP 로 답함), 평문 절대 URI 요청 = 직접 답함.
pub(crate) async fn fake_proxy(tls: Option<&str>, forward: Option<std::net::SocketAddr>) -> (u16, Arc<Mutex<Seen>>) {
    let acc = tls.map(acceptor);
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let s2 = seen.clone();
    tokio::spawn(async move {
        loop {
            let Ok((sock, _)) = l.accept().await else { return };
            s2.lock().unwrap().connections += 1;
            let (seen, acc) = (s2.clone(), acc.clone());
            tokio::spawn(async move {
                match acc {
                    None => proxy_conn(sock, seen, forward).await,
                    Some(a) => match a.accept(sock).await {
                        Ok(t) => proxy_conn(t, seen, forward).await,
                        Err(e) => seen.lock().unwrap().tls_errors.push(e.to_string()),
                    },
                }
            });
        }
    });
    (port, seen)
}

async fn proxy_conn<S: AsyncRead + AsyncWrite + Unpin + Send>(s: S, seen: Arc<Mutex<Seen>>, forward: Option<std::net::SocketAddr>) {
    let mut c = Conn::new(s);
    let Ok(head) = c.read_head().await else { return };
    seen.lock().unwrap().lines.push(head.first.clone());
    let target = head.first.split_whitespace().nth(1).unwrap_or("").to_string();
    if !head.first.starts_with("CONNECT ") {
        let body = format!("plain via tls proxy: {target}");
        let msg = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        let _ = c.s.write_all(msg.as_bytes()).await;
        let _ = c.s.shutdown().await;
        return;
    }
    if target == "93.184.216.34:443" {
        let _ = c.s.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n").await;
        let Ok(t) = acceptor("target").accept(c.s).await else { return };
        let mut d = Conn::new(t);
        let Ok(h) = d.read_head().await else { return };
        let body = format!("tls via tls proxy: {}", h.first);
        let msg = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        let _ = d.s.write_all(msg.as_bytes()).await;
        let _ = d.s.shutdown().await;
        return;
    }
    let to = match forward {
        Some(a) => a.to_string(),
        None => target.clone(),
    };
    let Ok(mut t) = TcpStream::connect(to.as_str()).await else {
        let _ = c.s.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n").await;
        return;
    };
    // 목적지가 먼저 보낸 바이트(SSH 인사말)를 프록시가 200 머리와 한 번에 보내는 경우를 흉내
    let mut first = vec![0u8; 256];
    let n = tokio::time::timeout(Duration::from_millis(500), t.read(&mut first)).await.ok().and_then(Result::ok).unwrap_or(0);
    let mut msg = b"HTTP/1.1 200 Connection established\r\n\r\n".to_vec();
    msg.extend_from_slice(&first[..n]);
    if c.s.write_all(&msg).await.is_err() {
        return;
    }
    if !c.buf.is_empty() {
        let _ = t.write_all(&std::mem::take(&mut c.buf)).await;
    }
    let _ = tokio::io::copy_bidirectional(&mut c.s, &mut t).await;
}

/// 평문 HTTP 만 하는 프록시가 TLS ClientHello 를 받으면 하는 일 흉내: 몇 바이트 읽고 400 으로 답하고 닫는다.
async fn plain_only_proxy() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            tokio::spawn(async move {
                let mut b = [0u8; 512];
                let _ = s.read(&mut b).await;
                let _ = s.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
                let _ = s.shutdown().await;
            });
        }
    });
    port
}

fn manual(address: String) -> ProxySettings {
    ProxySettings { mode: ProxyMode::Manual, address, ..Default::default() }
}

fn get(url: &str) -> Request {
    Request { method: "GET".into(), url: Url::parse(url).unwrap(), headers: vec![], body: None, timeout: Some(Duration::from_secs(20)), max_bytes: 1 << 16 }
}

fn client(settings: ProxySettings, rule: &str) -> RestClient {
    let guard = NetGuard::parse(&[rule], &[] as &[&str]).unwrap();
    RestClient::new(guard, &ClientOptions { proxy: Some(settings), ..Default::default() }).unwrap()
}

/// ① reqwest 경로: `https://` 프록시에 TLS 로 붙어 CONNECT(그 안에서 목적지 TLS)·평문 절대 URI 요청, 연결 시험 통과.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[allow(clippy::await_holding_lock, reason = "프로세스 전역 통합 인증 설정 차례를 지키는 잠금")]
async fn reqwest_goes_through_an_https_proxy() {
    let _g = crate::proxy::PROCESS_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    crate::set_integrated_auth(false);
    trust_test_ca();
    let (port, seen) = fake_proxy(Some("proxy"), None).await;
    let settings = manual(format!("https://127.0.0.1:{port}"));
    let c = client(settings.clone(), "https://93.184.216.34");
    let r = c.send(get("https://93.184.216.34/secure?q=1")).await.unwrap();
    assert_eq!(String::from_utf8_lossy(&r.body), "tls via tls proxy: GET /secure?q=1 HTTP/1.1");
    let c = client(settings.clone(), "http://93.184.216.34");
    let r = c.send(get("http://93.184.216.34/plain")).await.unwrap();
    assert_eq!(String::from_utf8_lossy(&r.body), "plain via tls proxy: http://93.184.216.34/plain");
    {
        let s = seen.lock().unwrap();
        assert!(s.lines.iter().any(|l| l == "CONNECT 93.184.216.34:443 HTTP/1.1"), "{s:?}");
        assert!(s.lines.iter().any(|l| l == "GET http://93.184.216.34/plain HTTP/1.1"), "{s:?}");
        assert!(s.tls_errors.is_empty(), "{s:?}");
    }
    // 연결 시험: CONNECT 단계(이 크레이트의 TLS)와 HEAD 단계(reqwest) 모두 TLS 프록시로
    let r = crate::probe(&settings, &Url::parse("https://93.184.216.34/").unwrap(), Duration::from_secs(20)).await;
    assert_eq!(r.outcome, ProbeOutcome::Ok { status: 200 }, "{r:?}");
    assert_eq!(r.route.proxy.as_deref(), Some(format!("https://127.0.0.1:{port}").as_str()), "the route shows the https:// scheme");
}

/// russh 시험 서버: 비밀번호 `pw` 만 받는다.
#[derive(Clone)]
struct SshSrv;

impl russh::server::Handler for SshSrv {
    type Error = russh::Error;
    async fn auth_password(&mut self, _user: &str, password: &str) -> Result<russh::server::Auth, Self::Error> {
        Ok(if password == "pw" { russh::server::Auth::Accept } else { russh::server::Auth::reject() })
    }
}

async fn ssh_server() -> std::net::SocketAddr {
    use russh::keys::PrivateKey;
    use russh::keys::ssh_key::private::Ed25519Keypair;
    let key = PrivateKey::from(Ed25519Keypair::from_seed(&[7; 32]));
    let config = Arc::new(russh::server::Config {
        methods: russh::MethodSet::from(&[russh::MethodKind::Password][..]),
        auth_rejection_time: Duration::from_millis(5),
        auth_rejection_time_initial: Some(Duration::ZERO),
        keys: vec![key],
        ..Default::default()
    });
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((sock, _)) = l.accept().await {
            let cfg = config.clone();
            tokio::spawn(async move {
                if let Ok(s) = russh::server::run_stream(cfg, sock, SshSrv).await {
                    let _ = s.await;
                }
            });
        }
    });
    addr
}

struct SshClient;

impl russh::client::Handler for SshClient {
    type Error = russh::Error;
    async fn check_server_key(&mut self, _: &russh::keys::PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

/// ② SSH 첫 홉: TLS 프록시 위 CONNECT — 인사말 바이트 보존, 그 위에서 russh 키 교환·비밀번호 인증.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[allow(clippy::await_holding_lock, reason = "프로세스 전역 프록시 설정 차례를 지키는 잠금")]
async fn ssh_runs_over_a_connect_tunnel_inside_tls() {
    let _g = crate::proxy::PROCESS_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    crate::set_integrated_auth(false);
    trust_test_ca();
    let ssh = ssh_server().await;
    let (port, seen) = fake_proxy(Some("proxy"), Some(ssh)).await;
    crate::set_process_proxy(Some(manual(format!("https://127.0.0.1:{port}"))));
    let label = format!("https://127.0.0.1:{port}");
    let route = crate::tcp_route("bastion.corp.invalid", 22).await.unwrap();
    assert_eq!(route.proxy.as_deref(), Some(label.as_str()), "{route:?}");
    let (stream, via) = crate::connect_tcp("bastion.corp.invalid", 22, Duration::from_secs(10)).await.unwrap().expect("via the proxy");
    assert_eq!(via, label);
    assert!(stream.is_tls());
    // 프록시가 200 머리와 함께 보낸 SSH 인사말이 남아 있어야 russh 가 키 교환을 한다
    let cfg = Arc::new(russh::client::Config::default());
    let mut h = tokio::time::timeout(Duration::from_secs(15), russh::client::connect_stream(cfg, stream, SshClient))
        .await
        .expect("in time")
        .expect("ssh handshake");
    let auth = h.authenticate_password("kim", "pw").await.unwrap();
    assert!(matches!(auth, russh::client::AuthResult::Success), "{auth:?}");
    let _ = h.disconnect(russh::Disconnect::ByApplication, "", "").await;
    assert_eq!(seen.lock().unwrap().lines, vec!["CONNECT bastion.corp.invalid:22 HTTP/1.1".to_string()]);
    crate::set_process_proxy(None);
}

/// ③④ 실패 구분(인증서를 못 믿음·이름 불일치·평문 프록시에 https://·TLS 프록시에 http://)과 비밀 없는 글.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[allow(clippy::await_holding_lock, reason = "프로세스 전역 프록시 설정 차례를 지키는 잠금")]
async fn tls_failures_are_told_apart() {
    let _g = crate::proxy::PROCESS_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    crate::set_integrated_auth(false);
    trust_test_ca();
    let (untrusted, _) = fake_proxy(Some("untrusted"), None).await;
    let (wrong, _) = fake_proxy(Some("wrong-name"), None).await;
    let (tls_only, _) = fake_proxy(Some("proxy"), None).await;
    let plain = plain_only_proxy().await;
    let cases = [
        (format!("https://127.0.0.1:{untrusted}"), ProxyTlsProblem::Untrusted),
        (format!("https://127.0.0.1:{wrong}"), ProxyTlsProblem::NameMismatch),
        (format!("https://127.0.0.1:{plain}"), ProxyTlsProblem::NotTls),
        (format!("http://127.0.0.1:{tls_only}"), ProxyTlsProblem::ExpectsTls),
    ];
    for (address, want) in cases {
        let s = ProxySettings { user: "kim".into(), password: "s3cret".into(), ..manual(address.clone()) };
        crate::set_process_proxy(Some(s.clone()));
        let e = crate::connect_tcp("bastion.corp.invalid", 22, Duration::from_secs(10)).await.unwrap_err();
        let text = e.to_string();
        assert!(matches!(&e, TcpProxyError::Tls { problem, .. } if *problem == want), "{address}: {e:?}");
        assert!(!text.contains("s3cret") && !text.contains("kim") && !text.contains("a2lt"), "{text}");
        assert!(text.contains(address.trim_start_matches("http://")), "the proxy host:port is shown: {text}");
        let r = crate::probe(&s, &Url::parse("https://93.184.216.34/").unwrap(), Duration::from_secs(10)).await;
        assert!(matches!(&r.outcome, ProbeOutcome::ProxyTls { problem, .. } if *problem == want), "{address}: {r:?}");
        let dbg = format!("{r:?}");
        assert!(!dbg.contains("s3cret") && !dbg.contains("a2ltOnMzY3JldA"), "{dbg}");
    }
    // 안내 글이 맞는 방향을 가리킨다
    assert!(ProxyTlsProblem::NotTls.hint().contains("http://") && ProxyTlsProblem::ExpectsTls.hint().contains("https://"));
    crate::set_process_proxy(None);
}

