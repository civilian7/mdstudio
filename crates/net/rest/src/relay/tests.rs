//! 중계기 시험(Windows): **진짜 SSPI 서버 쪽**(`AcceptSecurityContext`)으로 NTLM/Negotiate 를 검증하는 가짜 사내 프록시를 띄우고,
//! 중계기 ↔ 가짜 프록시 사이에서 실제 다회전 핸드셰이크(첫 요청 407 → 협상 토큰 → 도전 → 인증 토큰 → 200)가 서는지 본다.
//! 같은 PC·같은 사용자의 루프백 NTLM 은 도메인 없이 된다. Kerberos 는 도메인(KDC)이 있어야 해 여기서 시험하지 못한다.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};

use super::http::{Conn, Head};
use super::sspi::server::ServerAuth;
use super::sspi::{Package, Step};
use super::upstream::Upstream;

const SECRET: &str = "test-relay-secret-0123456789";

fn relay_auth() -> String {
    format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("lumi:{SECRET}")))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// 인증 없음.
    Open,
    /// 통합 인증(SSPI 서버로 검증). `Package` = 도전에 쓰는 방식 이름(NTLM/Negotiate).
    Integrated(Package),
    /// 늘 407(자격 거절 흉내: 토큰을 받아도 맨 `NTLM`으로 다시 요구).
    RejectAlways,
}

#[derive(Default, Debug)]
struct Seen {
    /// 받은 요청 첫 줄.
    lines: Vec<String>,
    /// 받은 통합 인증 토큰 수.
    tokens: usize,
    /// 407 보낸 수.
    challenges: usize,
    /// 검증된 Windows 사용자 이름.
    users: Vec<String>,
    /// 받은 머리에 중계기 비밀·`lumi:`가 있었나(있으면 안 된다).
    leaked: bool,
    /// 연결 수.
    connections: usize,
}

fn scheme_name(p: Package) -> &'static str {
    match p {
        Package::Negotiate => "Negotiate",
        Package::Ntlm => "NTLM",
    }
}

/// 가짜 사내 프록시. 연결마다 SSPI 서버 문맥 하나(NTLM 은 연결 단위).
async fn fake_proxy(mode: Mode) -> (u16, Arc<Mutex<Seen>>) {
    fake_proxy_with(mode, None).await
}

/// `tls` = `https://` 프록시 흉내(시험 전용 인증서로 TLS 를 받고 그 안에서 같은 일을 한다 — NTLM 도 같은 TLS 연결 위에서).
async fn fake_proxy_with(mode: Mode, tls: Option<tokio_rustls::TlsAcceptor>) -> (u16, Arc<Mutex<Seen>>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let s2 = seen.clone();
    tokio::spawn(async move {
        loop {
            let Ok((sock, _)) = l.accept().await else { return };
            s2.lock().unwrap().connections += 1;
            let (seen, tls) = (s2.clone(), tls.clone());
            tokio::spawn(async move {
                match tls {
                    None => proxy_conn(sock, mode, seen).await,
                    Some(a) => {
                        if let Ok(t) = a.accept(sock).await {
                            proxy_conn(t, mode, seen).await;
                        }
                    }
                }
            });
        }
    });
    (port, seen)
}

async fn proxy_conn<S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send>(sock: S, mode: Mode, seen: Arc<Mutex<Seen>>) {
    let mut c = Conn::new(sock);
    let mut server: Option<ServerAuth> = None;
    let authed = matches!(mode, Mode::Open);
    loop {
        let Ok(head) = c.read_head().await else { return };
        {
            let mut s = seen.lock().unwrap();
            s.lines.push(head.first.clone());
            let raw = String::from_utf8_lossy(&head.to_bytes()).to_string();
            let relay_b64 = base64::engine::general_purpose::STANDARD.encode(format!("lumi:{SECRET}"));
            if raw.contains(SECRET) || raw.contains(&relay_b64) {
                s.leaked = true;
            }
        }
        // 요청 본문 읽기(평문 POST)
        let len = head.get("content-length").and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let mut body = Vec::new();
        if c.body(super::http::Framing::Length(len), Some(&mut body)).await.is_err() {
            return;
        }
        if !authed {
            let scheme = match mode {
                Mode::Integrated(p) => scheme_name(p),
                _ => "NTLM",
            };
            let token = head
                .get("proxy-authorization")
                .and_then(|v| v.split_once(' '))
                .filter(|(s, _)| s.eq_ignore_ascii_case(scheme))
                .and_then(|(_, t)| base64::engine::general_purpose::STANDARD.decode(t.trim()).ok());
            match (mode, token) {
                (Mode::RejectAlways, t) => {
                    {
                        let mut s = seen.lock().unwrap();
                        s.challenges += 1;
                        if t.is_some() {
                            s.tokens += 1;
                        }
                    }
                    let _ = c.s.write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: NTLM\r\nContent-Length: 0\r\n\r\n").await;
                    continue;
                }
                (Mode::Integrated(p), None) => {
                    server = None;
                    seen.lock().unwrap().challenges += 1;
                    let msg = format!("HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: {}\r\nContent-Length: 6\r\n\r\ndenied", scheme_name(p));
                    // 본문이 있는 407(중계기가 본문을 다 읽고 같은 연결을 이어 써야 한다)
                    let _ = c.s.write_all(msg.as_bytes()).await;
                    continue;
                }
                (Mode::Integrated(p), Some(tok)) => {
                    seen.lock().unwrap().tokens += 1;
                    if server.is_none() {
                        server = Some(ServerAuth::new(p).expect("SSPI 서버 자격"));
                    }
                    let r = server.as_mut().unwrap().step(&tok);
                    match r {
                        Ok(Step::Continue(t)) => {
                            seen.lock().unwrap().challenges += 1;
                            let msg = format!(
                                "HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: {} {}\r\nContent-Length: 0\r\n\r\n",
                                scheme_name(p),
                                base64::engine::general_purpose::STANDARD.encode(t)
                            );
                            let _ = c.s.write_all(msg.as_bytes()).await;
                            continue;
                        }
                        Ok(Step::Done(_)) => {
                            if let Some(u) = server.as_ref().unwrap().user_name() {
                                seen.lock().unwrap().users.push(u);
                            }
                        }
                        Err(e) => {
                            eprintln!("가짜 프록시 SSPI 거절: {e}");
                            let _ = c.s.write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: NTLM\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
                            return;
                        }
                    }
                }
                (Mode::Open, _) => unreachable!(),
            }
        }
        // 인증됨: 일을 한다
        let target = head.first.split_whitespace().nth(1).unwrap_or("").to_string();
        if head.first.starts_with("CONNECT ") {
            if target.ends_with(":443") {
                // 바깥 주소로는 나가지 않는다: 터널을 연 척하고 닫는다(클라이언트 TLS 는 실패 — CONNECT 가 닿았는지만 본다)
                let _ = c.s.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n").await;
                return;
            }
            let Ok(mut t) = TcpStream::connect(target.as_str()).await else {
                let _ = c.s.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n").await;
                return;
            };
            let _ = c.s.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n").await;
            if !c.buf.is_empty() {
                let _ = t.write_all(&std::mem::take(&mut c.buf)).await;
            }
            let _ = tokio::io::copy_bidirectional(&mut c.s, &mut t).await;
            return;
        }
        // 평문: 프록시가 직접 답한다(받은 경로·본문 길이를 되돌림)
        let reply = format!("proxied {target} body={}", body.len());
        let msg = format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{reply}", reply.len());
        let _ = c.s.write_all(msg.as_bytes()).await;
        return;
    }
}

async fn echo_server() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            tokio::spawn(async move {
                let mut b = [0u8; 4096];
                loop {
                    match s.read(&mut b).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => {
                            if s.write_all(&b[..n]).await.is_err() {
                                return;
                            }
                        }
                    }
                }
            });
        }
    });
    port
}

/// 시험용 중계기 리스너(프로세스 전역 등록부를 거치지 않는다 — 병렬 시험이 서로 닫지 않게).
fn relay_to(upstream_port: u16) -> u16 {
    let up = Upstream::from_url(&url::Url::parse(&format!("http://127.0.0.1:{upstream_port}/")).unwrap()).unwrap();
    let (port, _abort) = super::open_listener(&tokio::runtime::Handle::current(), up, SECRET, true).unwrap();
    port
}

async fn send(port: u16, req: &[u8]) -> (Conn<TcpStream>, Head) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    s.write_all(req).await.unwrap();
    let mut c = Conn::new(s);
    let h = tokio::time::timeout(Duration::from_secs(30), c.read_head()).await.expect("시간 안에 답").expect("답 머리");
    (c, h)
}

fn connect_req(target: &str, auth: Option<&str>) -> Vec<u8> {
    super::upstream::connect_head(target, auth)
}

async fn tunnel_roundtrip(mode: Mode) -> Arc<Mutex<Seen>> {
    let echo = echo_server().await;
    let (proxy, seen) = fake_proxy(mode).await;
    let relay = relay_to(proxy);
    let target = format!("127.0.0.1:{echo}");
    let (mut c, h) = send(relay, &connect_req(&target, Some(&relay_auth()))).await;
    assert_eq!(h.status(), Some(200), "{h:?} / {:?}", seen.lock().unwrap());
    c.s.write_all(b"hello through the tunnel").await.unwrap();
    let mut got = vec![0u8; 24];
    tokio::time::timeout(Duration::from_secs(10), c.s.read_exact(&mut got)).await.unwrap().unwrap();
    assert_eq!(&got, b"hello through the tunnel");
    seen
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_ntlm_three_leg_handshake_through_the_relay() {
    let seen = tunnel_roundtrip(Mode::Integrated(Package::Ntlm)).await;
    let s = seen.lock().unwrap();
    // 첫 요청(인증 없음) → 407, 협상 토큰(type 1) → 407 + 도전(type 2), 인증 토큰(type 3) → 200
    assert_eq!(s.tokens, 2, "{s:?}");
    assert_eq!(s.challenges, 2, "{s:?}");
    assert_eq!(s.connections, 1, "NTLM is connection-based: one upstream connection ({s:?})");
    assert_eq!(s.users.len(), 1, "SSPI server verified a Windows user ({s:?})");
    assert!(!s.users[0].is_empty());
    assert!(!s.leaked, "the relay secret never reaches the upstream proxy");
}

/// `https://` 프록시: 중계기 → 업스트림 구간이 TLS(프록시 호스트 이름 검증) — 그 **같은 TLS 연결** 위에서 NTLM 3회전 핸드셰이크.
/// 우리 클라이언트 → 중계기 구간은 평문 루프백 그대로.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_ntlm_three_leg_handshake_over_tls_to_an_https_proxy() {
    crate::tls_tests::trust_test_ca();
    let echo = echo_server().await;
    let (proxy, seen) = fake_proxy_with(Mode::Integrated(Package::Ntlm), Some(crate::tls_tests::acceptor("proxy"))).await;
    let up = Upstream::from_url(&url::Url::parse(&format!("https://127.0.0.1:{proxy}/")).unwrap()).unwrap();
    assert!(up.tls);
    let (relay, _abort) = super::open_listener(&tokio::runtime::Handle::current(), up, SECRET, true).unwrap();
    let target = format!("127.0.0.1:{echo}");
    let (mut c, h) = send(relay, &connect_req(&target, Some(&relay_auth()))).await;
    assert_eq!(h.status(), Some(200), "{h:?} / {:?}", seen.lock().unwrap());
    c.s.write_all(b"hello through the tunnel").await.unwrap();
    let mut got = vec![0u8; 24];
    tokio::time::timeout(Duration::from_secs(10), c.s.read_exact(&mut got)).await.unwrap().unwrap();
    assert_eq!(&got, b"hello through the tunnel");
    let s = seen.lock().unwrap();
    assert_eq!((s.tokens, s.challenges), (2, 2), "{s:?}");
    assert_eq!(s.connections, 1, "NTLM over one TLS connection ({s:?})");
    assert_eq!(s.users.len(), 1, "SSPI server verified a Windows user over TLS ({s:?})");
    assert!(!s.leaked);
}

/// TLS 프록시 + 통합 인증 + 프로세스 설정: `RestClient`는 평문 루프백 중계기를 쓰고 중계기가 TLS 로 업스트림에(평문 HTTP 요청도).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[allow(clippy::await_holding_lock, reason = "시험끼리 프로세스 전역 설정 차례를 지키는 잠금")]
async fn process_clients_reach_an_https_proxy_through_the_relay() {
    let _g = crate::proxy::PROCESS_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    crate::tls_tests::trust_test_ca();
    let (proxy, seen) = fake_proxy_with(Mode::Integrated(Package::Ntlm), Some(crate::tls_tests::acceptor("proxy"))).await;
    super::set_integrated_auth(true);
    crate::set_process_proxy(Some(crate::ProxySettings { mode: crate::ProxyMode::Manual, address: format!("https://127.0.0.1:{proxy}"), ..Default::default() }));
    let guard = crate::NetGuard::parse(&["http://93.184.216.34"], &[] as &[&str]).unwrap();
    let client = crate::RestClient::new(guard, &crate::ClientOptions::default()).unwrap();
    let r = client
        .send(crate::Request { method: "GET".into(), url: url::Url::parse("http://93.184.216.34/ok").unwrap(), headers: vec![], body: None, timeout: Some(Duration::from_secs(30)), max_bytes: 4096 })
        .await
        .unwrap();
    assert_eq!((r.status, String::from_utf8_lossy(&r.body).to_string()), (200, "proxied http://93.184.216.34/ok body=0".to_string()));
    // CLI 환경 변수는 평문 루프백 중계기 주소(중계기가 업스트림 TLS 를 맡는다)
    let env = crate::proxy_env_for(&url::Url::parse("https://api.anthropic.com/").unwrap());
    let https = env.vars.iter().find(|(k, _)| k == "HTTPS_PROXY").map(|(_, v)| v.clone()).unwrap();
    assert!(https.starts_with("http://lumi:") && https.contains("@127.0.0.1:"), "relay address");
    {
        let s = seen.lock().unwrap();
        assert_eq!(s.users.len(), 1, "{s:?}");
        assert!(!s.leaked);
    }
    super::set_integrated_auth(false);
    crate::set_process_proxy(None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_negotiate_falls_back_to_ntlm_through_the_relay() {
    // 도메인이 없어 Kerberos 는 못 얻는다 → Negotiate 패키지가 NTLM 으로 내려간다(SPNEGO 로 감싼 NTLM)
    let seen = tunnel_roundtrip(Mode::Integrated(Package::Negotiate)).await;
    let s = seen.lock().unwrap();
    assert!(s.tokens >= 2 && s.users.len() == 1 && !s.leaked, "{s:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn relay_requires_its_secret() {
    let (proxy, seen) = fake_proxy(Mode::Open).await;
    let relay = relay_to(proxy);
    for auth in [None, Some("Basic bHVtaTp3cm9uZw==".to_string())] {
        let (mut c, h) = send(relay, &connect_req("127.0.0.1:9", auth.as_deref())).await;
        assert_eq!(h.status(), Some(407));
        assert!(h.get("proxy-authenticate").unwrap().contains("lumi-relay"));
        let mut body = Vec::new();
        let _ = c.body(super::http::Framing::UntilClose, Some(&mut body)).await;
        assert!(!String::from_utf8_lossy(&body).contains(SECRET));
    }
    assert!(seen.lock().unwrap().lines.is_empty(), "nothing reached the upstream proxy");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn open_upstream_passes_without_negotiation() {
    let seen = tunnel_roundtrip(Mode::Open).await;
    let s = seen.lock().unwrap();
    assert_eq!((s.lines.len(), s.tokens, s.challenges), (1, 0, 0), "{s:?}");
    assert!(!s.leaked);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn repeated_407_stops_with_a_clear_error() {
    let (proxy, seen) = fake_proxy(Mode::RejectAlways).await;
    let relay = relay_to(proxy);
    let (mut c, h) = send(relay, &connect_req("127.0.0.1:9", Some(&relay_auth()))).await;
    assert_eq!(h.status(), Some(407));
    let mut body = Vec::new();
    let _ = c.body(super::http::Framing::UntilClose, Some(&mut body)).await;
    let text = String::from_utf8_lossy(&body).to_string();
    assert!(text.starts_with(super::PROXY_INTEGRATED_FAILED), "{text}");
    assert!(!text.contains(SECRET));
    let s = seen.lock().unwrap();
    // 첫 요청 + 협상 토큰 한 번 — 그 뒤 맨 `NTLM` 이 다시 오면 거절로 보고 멈춘다(되풀이 없음)
    assert!(s.challenges <= 2 && s.tokens <= 1, "{s:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn plain_http_request_is_relayed_with_body() {
    let (proxy, seen) = fake_proxy(Mode::Integrated(Package::Ntlm)).await;
    let relay = relay_to(proxy);
    let body = b"{\"q\":1}";
    let req = format!(
        "POST http://93.184.216.34/v1/x?a=1 HTTP/1.1\r\nHost: 93.184.216.34\r\nProxy-Authorization: {}\r\nProxy-Connection: keep-alive\r\nContent-Length: {}\r\n\r\n",
        relay_auth(),
        body.len()
    );
    let mut bytes = req.into_bytes();
    bytes.extend_from_slice(body);
    let (mut c, h) = send(relay, &bytes).await;
    assert_eq!(h.status(), Some(200));
    assert_eq!(h.get("connection"), Some("close"));
    let mut out = Vec::new();
    c.body(super::http::response_framing(&h, false, false), Some(&mut out)).await.unwrap();
    assert_eq!(String::from_utf8_lossy(&out), "proxied http://93.184.216.34/v1/x?a=1 body=7");
    let s = seen.lock().unwrap();
    assert_eq!((s.tokens, s.users.len(), s.connections), (2, 1, 1), "{s:?}");
    assert!(!s.leaked);
    assert!(s.lines.iter().all(|l| l == "POST http://93.184.216.34/v1/x?a=1 HTTP/1.1"), "{s:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn oversized_headers_are_rejected() {
    let (proxy, seen) = fake_proxy(Mode::Open).await;
    let relay = relay_to(proxy);
    let mut req = format!("CONNECT 127.0.0.1:9 HTTP/1.1\r\nProxy-Authorization: {}\r\n", relay_auth()).into_bytes();
    let filler = format!("X-Fill: {}\r\n", "a".repeat(1000));
    while req.len() < super::http::MAX_HEAD + 2000 {
        req.extend_from_slice(filler.as_bytes());
    }
    req.extend_from_slice(b"\r\n");
    let mut s = TcpStream::connect(("127.0.0.1", relay)).await.unwrap();
    let _ = s.write_all(&req).await;
    let mut c = Conn::new(s);
    let h = tokio::time::timeout(Duration::from_secs(10), c.read_head()).await.unwrap().unwrap();
    assert_eq!(h.status(), Some(431));
    assert!(seen.lock().unwrap().lines.is_empty());
}

/// 끝에서 끝: 프로세스 설정(직접 지정 → 가짜 통합 인증 프록시) + 통합 인증 켬 → `RestClient`·`configure_reqwest`(lumi-ai 길)이
/// 중계기를 거쳐 통과, CLI 환경 변수는 중계기 주소(Debug 에는 비밀 없음), 거절 프록시는 통합 인증 실패 글.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[allow(clippy::await_holding_lock, reason = "시험끼리 프로세스 전역 설정 차례를 지키는 잠금 — 이 시험 future 는 다른 스레드로 옮겨지지 않는다")]
async fn process_clients_go_through_the_relay() {
    let _g = crate::proxy::PROCESS_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (proxy, seen) = fake_proxy(Mode::Integrated(Package::Ntlm)).await;
    super::set_integrated_auth(true);
    crate::set_process_proxy(Some(crate::ProxySettings { mode: crate::ProxyMode::Manual, address: format!("127.0.0.1:{proxy}"), ..Default::default() }));

    let guard = crate::NetGuard::parse(&["http://93.184.216.34"], &[] as &[&str]).unwrap();
    let client = crate::RestClient::new(guard, &crate::ClientOptions::default()).unwrap();
    let r = client
        .send(crate::Request { method: "GET".into(), url: url::Url::parse("http://93.184.216.34/ok").unwrap(), headers: vec![], body: None, timeout: Some(Duration::from_secs(30)), max_bytes: 4096 })
        .await
        .unwrap();
    assert_eq!((r.status, String::from_utf8_lossy(&r.body).to_string()), (200, "proxied http://93.184.216.34/ok body=0".to_string()));

    let http = crate::configure_reqwest(reqwest::Client::builder()).build().unwrap();
    let r = http.get("http://93.184.216.34/ai").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 200);
    {
        let s = seen.lock().unwrap();
        assert!(s.users.len() >= 2 && !s.leaked, "{s:?}");
    }
    // HTTPS: reqwest(hyper-util 터널)가 중계기에 CONNECT + 중계기 계정을 보내고, 중계기가 통합 인증으로 사내 프록시에 CONNECT
    let _ = http.get("https://93.184.216.34/").timeout(Duration::from_secs(20)).send().await;
    {
        let s = seen.lock().unwrap();
        assert!(s.lines.iter().any(|l| l == "CONNECT 93.184.216.34:443 HTTP/1.1"), "{s:?}");
        assert!(s.users.len() >= 3 && !s.leaked, "{s:?}");
    }

    let env = crate::proxy_env_for(&url::Url::parse("https://api.anthropic.com/").unwrap());
    let https = env.vars.iter().find(|(k, _)| k == "HTTPS_PROXY").map(|(_, v)| v.clone()).unwrap();
    assert!(https.starts_with("http://lumi:") && https.contains("@127.0.0.1:"), "relay address, not the corporate proxy");
    assert!(!https.contains(&format!(":{proxy}")));
    let dbg = format!("{env:?}");
    assert!(!dbg.contains(&https[12..20]), "Debug hides the relay secret");

    // 늘 거절하는 프록시 → 통합 인증 실패 글(재시도 대상 아님)
    let (bad, _) = fake_proxy(Mode::RejectAlways).await;
    crate::set_process_proxy(Some(crate::ProxySettings { mode: crate::ProxyMode::Manual, address: format!("127.0.0.1:{bad}"), ..Default::default() }));
    let guard = crate::NetGuard::parse(&["http://93.184.216.34"], &[] as &[&str]).unwrap();
    let client = crate::RestClient::new(guard, &crate::ClientOptions::default()).unwrap();
    let e = client
        .send(crate::Request { method: "GET".into(), url: url::Url::parse("http://93.184.216.34/ok").unwrap(), headers: vec![], body: None, timeout: Some(Duration::from_secs(30)), max_bytes: 4096 })
        .await
        .unwrap_err();
    assert!(e.is_proxy_auth() && !e.is_transient(), "{e:?}");
    assert!(e.to_string().contains("NTLM/Kerberos") && e.to_string().contains(crate::PROXY_INTEGRATED_FAILED), "{e}");

    // 연결 시험: 통합 인증 프록시 → 통과(방식 표시), 거절 프록시 → 실패 분류
    let s = crate::ProxySettings { mode: crate::ProxyMode::Manual, address: format!("127.0.0.1:{proxy}"), ..Default::default() };
    let r = crate::probe(&s, &url::Url::parse("http://93.184.216.34/p").unwrap(), Duration::from_secs(20)).await;
    assert!(matches!(r.outcome, crate::ProbeOutcome::Ok { status: 200 }), "{r:?}");
    let s = crate::ProxySettings { mode: crate::ProxyMode::Manual, address: format!("127.0.0.1:{bad}"), ..Default::default() };
    let r = crate::probe(&s, &url::Url::parse("https://93.184.216.34/").unwrap(), Duration::from_secs(20)).await;
    assert!(matches!(&r.outcome, crate::ProbeOutcome::ProxyAuthIntegratedFailed { scheme, .. } if scheme == "NTLM"), "{r:?}");

    super::set_integrated_auth(false);
    crate::set_process_proxy(None);
}

/// 프로세스 프록시를 바꿔도(`set_process_proxy`) 그 직전에 중계기 주소를 받아 아직 연결하지 않은 요청은 그 중계기로 간다.
/// 예전에는 바꾸는 즉시 모든 리스너를 닫아, 진행 중인 연결 시험이 같은 프로세스의 다른 설정 변경(시험 프로세스에서는 다른
/// 앱의 시작) 때문에 '연결 거부'로 실패했다(sql-studio `ui_tests::network` 흔들림).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[allow(clippy::await_holding_lock, reason = "시험끼리 프로세스 전역 설정 차례를 지키는 잠금 — 이 시험 future 는 다른 스레드로 옮겨지지 않는다")]
async fn relay_routed_before_a_settings_change_still_connects() {
    let _g = crate::proxy::PROCESS_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let echo = echo_server().await;
    let (proxy, seen) = fake_proxy(Mode::Open).await;
    super::set_integrated_auth(true);
    let upstream = url::Url::parse(&format!("http://127.0.0.1:{proxy}/")).unwrap();
    let (relay, _) = super::local_proxy_for(&upstream).expect("중계기 주소");
    let (port, secret) = (relay.port().unwrap(), relay.password().unwrap().to_string());
    // 길을 고른 뒤 연결하기 전에 다른 설정이 걸린다
    crate::set_process_proxy(Some(crate::ProxySettings { mode: crate::ProxyMode::Direct, ..Default::default() }));
    let auth = format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("lumi:{secret}")));
    let (_c, h) = send(port, &connect_req(&format!("127.0.0.1:{echo}"), Some(&auth))).await;
    assert_eq!(h.status(), Some(200), "{h:?} / {:?}", seen.lock().unwrap());
    // 새 요청은 새 리스너를 쓴다(옛 리스너는 잠시 뒤 닫힌다)
    let (again, _) = super::local_proxy_for(&upstream).expect("중계기 주소");
    assert_ne!(again.port(), Some(port));
    super::set_integrated_auth(false);
    crate::set_process_proxy(None);
}

/// 연결 시험 CONNECT 단계에서 통합 인증으로 통과하면 그 방식을 보고한다(HEAD 단계는 TLS 대상이 없어 실패해도 된다 — 분류만 본다).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn probe_connect_reports_integrated_scheme() {
    let echo = echo_server().await;
    let (proxy, seen) = fake_proxy(Mode::Integrated(Package::Ntlm)).await;
    let up = url::Url::parse(&format!("http://127.0.0.1:{proxy}/")).unwrap();
    // 전역 설정과 무관하게: exchange 를 통합 인증 켬으로 직접
    let u = Upstream::from_url(&up).unwrap();
    let d = format!("127.0.0.1:{echo}");
    let make = move |a: Option<&str>| super::upstream::connect_head(&d, a);
    let (_c, h, used) = super::upstream::exchange(&u, true, &make, &[], true, Duration::from_secs(20)).await.unwrap();
    assert_eq!((h.status(), used), (Some(200), super::AuthUsed::Integrated("NTLM")));
    // 꺼져 있으면 협상하지 않고 통합 인증만이라는 실패
    let d = format!("127.0.0.1:{echo}");
    let make = move |a: Option<&str>| super::upstream::connect_head(&d, a);
    let Err(e) = super::upstream::exchange(&u, false, &make, &[], true, Duration::from_secs(20)).await else { panic!("must fail") };
    assert!(matches!(&e, super::Failure::IntegratedUnavailable { schemes } if schemes == &["NTLM".to_string()]), "{e:?}");
    assert_eq!(seen.lock().unwrap().users.len(), 1);
}
