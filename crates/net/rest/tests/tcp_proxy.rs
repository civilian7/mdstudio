//! `connect_tcp`(HTTP 가 아닌 TCP 를 프로세스 프록시 정책으로, docs/43 10.7): 가짜 CONNECT 프록시(127.0.0.1)로
//! ① 프록시를 실제로 거침(받은 CONNECT 대상 = 원래 `host:port`, 2xx 뒤 서버가 먼저 보낸 바이트도 받음)
//! ② 우회 목록·루프백·사용 안 함이면 프록시를 안 거침 ③ CONNECT 403 → `Refused` ④ 407: Basic 계정·통합 인증 거절
//! ⑤ 오류·Debug 에 계정·암호가 없다.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use lumi_rest::{ProxyMode, ProxySettings, RouteSource, TcpProxyError, connect_tcp, set_integrated_auth, set_process_proxy, tcp_route};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// 프로세스 프록시는 전역이라 차례로.
static LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Clone, Copy)]
enum Mode {
    /// 200 뒤 대상(에코 서버)으로 중계.
    Relay,
    /// 늘 403.
    Deny,
    /// Basic `kim:pw` 요구.
    Basic,
    /// 늘 407 + NTLM(토큰 없음 = 협상 거절).
    Ntlm,
}

struct Fake {
    addr: String,
    seen: Arc<Mutex<Vec<String>>>,
    auths: Arc<Mutex<Vec<String>>>,
}

/// 에코 서버: 받자마자 인사말을 먼저 보내고(SSH 서버처럼) 받은 것을 되돌린다.
async fn echo() -> std::net::SocketAddr {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let a = l.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut s, _)) = l.accept().await {
            tokio::spawn(async move {
                let _ = s.write_all(b"HELLO\n").await;
                let mut b = [0u8; 1024];
                while let Ok(n) = s.read(&mut b).await {
                    if n == 0 || s.write_all(&b[..n]).await.is_err() {
                        break;
                    }
                }
            });
        }
    });
    a
}

async fn read_head(s: &mut TcpStream) -> Option<String> {
    let mut buf = Vec::new();
    let mut b = [0u8; 1];
    while !buf.ends_with(b"\r\n\r\n") {
        if s.read(&mut b).await.ok()? == 0 {
            return None;
        }
        buf.push(b[0]);
    }
    Some(String::from_utf8_lossy(&buf).into_owned())
}

async fn fake_proxy(mode: Mode, echo: std::net::SocketAddr) -> Fake {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap().to_string();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let auths = Arc::new(Mutex::new(Vec::new()));
    let (seen2, auths2) = (seen.clone(), auths.clone());
    tokio::spawn(async move {
        while let Ok((mut s, _)) = l.accept().await {
            let (seen, auths) = (seen2.clone(), auths2.clone());
            tokio::spawn(async move {
                loop {
                    let Some(head) = read_head(&mut s).await else { return };
                    let first = head.lines().next().unwrap_or("").to_string();
                    seen.lock().unwrap().push(first.split_whitespace().nth(1).unwrap_or("").to_string());
                    let auth = head.lines().find_map(|l| l.strip_prefix("Proxy-Authorization: ")).map(str::to_string);
                    if let Some(a) = &auth {
                        auths.lock().unwrap().push(a.clone());
                    }
                    match mode {
                        Mode::Deny => {
                            let _ = s.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
                            return;
                        }
                        Mode::Ntlm => {
                            let _ = s.write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: NTLM\r\nContent-Length: 0\r\n\r\n").await;
                            continue;
                        }
                        Mode::Basic if auth.as_deref() != Some("Basic a2ltOnB3") => {
                            let _ = s.write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"corp\"\r\nContent-Length: 0\r\n\r\n").await;
                            continue;
                        }
                        _ => {}
                    }
                    let Ok(mut up) = TcpStream::connect(echo).await else { return };
                    // 서버 인사말을 200 과 한 번에 붙여 보내 '머리 뒤 남은 바이트' 길을 시험한다
                    let mut hello = [0u8; 6];
                    let _ = up.read_exact(&mut hello).await;
                    let mut msg = b"HTTP/1.1 200 Connection established\r\n\r\n".to_vec();
                    msg.extend_from_slice(&hello);
                    let _ = s.write_all(&msg).await;
                    let _ = tokio::io::copy_bidirectional(&mut s, &mut up).await;
                    return;
                }
            });
        }
    });
    Fake { addr, seen, auths }
}

fn manual(addr: &str, bypass: &str, user: &str, pw: &str) -> ProxySettings {
    ProxySettings { mode: ProxyMode::Manual, address: addr.into(), bypass: bypass.into(), user: user.into(), password: pw.into() }
}

#[tokio::test]
async fn connect_goes_through_the_proxy_and_keeps_early_bytes() {
    let _g = LOCK.lock().await;
    let e = echo().await;
    let p = fake_proxy(Mode::Relay, e).await;
    set_process_proxy(Some(manual(&p.addr, "", "", "")));
    let route = tcp_route("bastion.corp.invalid", 22).await.unwrap();
    assert_eq!((route.proxy.as_deref(), route.source), (Some(p.addr.as_str()), RouteSource::Manual));
    let (mut s, via) = connect_tcp("bastion.corp.invalid", 22, Duration::from_secs(5)).await.unwrap().expect("via proxy");
    assert_eq!(via, p.addr);
    let mut hello = [0u8; 6];
    s.read_exact(&mut hello).await.unwrap();
    assert_eq!(&hello, b"HELLO\n", "bytes the server sent right after 200 are not lost");
    s.write_all(b"ping").await.unwrap();
    let mut back = [0u8; 4];
    s.read_exact(&mut back).await.unwrap();
    assert_eq!(&back, b"ping");
    assert_eq!(*p.seen.lock().unwrap(), vec!["bastion.corp.invalid:22".to_string()], "CONNECT target = the original host, resolved by the proxy");
    set_process_proxy(None);
}

#[tokio::test]
async fn bypass_loopback_and_direct_do_not_touch_the_proxy() {
    let _g = LOCK.lock().await;
    let e = echo().await;
    let p = fake_proxy(Mode::Relay, e).await;
    set_process_proxy(Some(manual(&p.addr, "*.inside.invalid", "", "")));
    assert!(connect_tcp("db.inside.invalid", 22, Duration::from_secs(2)).await.unwrap().is_none(), "bypass list = direct");
    assert!(connect_tcp("127.0.0.1", e.port(), Duration::from_secs(2)).await.unwrap().is_none(), "loopback = direct");
    assert!(connect_tcp("localhost", 22, Duration::from_secs(2)).await.unwrap().is_none());
    assert_eq!(tcp_route("db.inside.invalid", 22).await.unwrap().proxy, None);
    set_process_proxy(Some(ProxySettings::default()));
    assert!(connect_tcp("bastion.corp.invalid", 22, Duration::from_secs(2)).await.unwrap().is_none(), "proxy off = direct");
    set_process_proxy(None);
    assert!(connect_tcp("bastion.corp.invalid", 22, Duration::from_secs(2)).await.unwrap().is_none(), "never set = direct");
    assert!(p.seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn refused_port_and_auth_failures_are_clear_and_hide_secrets() {
    let _g = LOCK.lock().await;
    let e = echo().await;
    // 403 = 이 포트의 CONNECT 거절
    let p = fake_proxy(Mode::Deny, e).await;
    set_process_proxy(Some(manual(&p.addr, "", "", "")));
    let err = connect_tcp("bastion.corp.invalid", 22, Duration::from_secs(5)).await.unwrap_err();
    assert_eq!(err, TcpProxyError::Refused { proxy: p.addr.clone(), status: 403 });

    // Basic: 계정 없음 → Auth, 맞는 계정 → 통과, 틀린 계정 → Auth(글에 암호 없음)
    let p = fake_proxy(Mode::Basic, e).await;
    set_process_proxy(Some(manual(&p.addr, "", "", "")));
    let err = connect_tcp("bastion.corp.invalid", 22, Duration::from_secs(5)).await.unwrap_err();
    assert!(matches!(err, TcpProxyError::Auth { .. }), "{err:?}");
    set_process_proxy(Some(manual(&p.addr, "", "kim", "pw")));
    assert!(connect_tcp("bastion.corp.invalid", 22, Duration::from_secs(5)).await.unwrap().is_some());
    set_process_proxy(Some(manual(&p.addr, "", "kim", "s3cret-pw")));
    let err = connect_tcp("bastion.corp.invalid", 22, Duration::from_secs(5)).await.unwrap_err();
    let text = format!("{err} {err:?}");
    assert!(matches!(err, TcpProxyError::Auth { .. }) && !text.contains("s3cret") && !text.contains("kim:"), "{text}");
    assert!(p.auths.lock().unwrap().iter().all(|a| a.starts_with("Basic ")));

    // 닫힌 프록시 포트 = 연결 못 함
    let closed = { let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); l.local_addr().unwrap().to_string() };
    set_process_proxy(Some(manual(&closed, "", "", "")));
    let err = connect_tcp("bastion.corp.invalid", 22, Duration::from_secs(5)).await.unwrap_err();
    assert!(matches!(err, TcpProxyError::Unreachable { .. }), "{err:?}");
    set_process_proxy(None);
}

#[cfg(windows)]
#[tokio::test]
async fn integrated_auth_handshake_rejected_is_reported() {
    let _g = LOCK.lock().await;
    let e = echo().await;
    let p = fake_proxy(Mode::Ntlm, e).await;
    set_process_proxy(Some(manual(&p.addr, "", "", "")));
    // 꺼져 있으면 협상하지 않는다
    set_integrated_auth(false);
    let err = connect_tcp("bastion.corp.invalid", 22, Duration::from_secs(5)).await.unwrap_err();
    assert!(matches!(&err, TcpProxyError::Auth { .. }), "{err:?}");
    assert!(p.auths.lock().unwrap().is_empty(), "no token sent while integrated auth is off");
    // 켜면 SSPI 로 NTLM 첫 토큰을 보내고, 프록시가 맨 `NTLM`으로 다시 거절하면 통합 인증 실패 글
    set_integrated_auth(true);
    let err = connect_tcp("bastion.corp.invalid", 22, Duration::from_secs(10)).await.unwrap_err();
    match &err {
        TcpProxyError::Auth { text, .. } => assert!(text.starts_with(lumi_rest::PROXY_INTEGRATED_FAILED), "{text}"),
        other => panic!("{other:?}"),
    }
    assert!(p.auths.lock().unwrap().iter().any(|a| a.starts_with("NTLM ")), "SSPI token was sent");
    set_integrated_auth(false);
    set_process_proxy(None);
}
