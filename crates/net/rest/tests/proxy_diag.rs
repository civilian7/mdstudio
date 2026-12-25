//! 사내 프록시 보강(docs/24 '사내 프록시'): 407 문구·연결 시험 분류·PAC(Windows WinHTTP 실제 해석).
//! 바깥 네트워크는 쓰지 않는다: 가짜 프록시·가짜 PAC 서버는 127.0.0.1, 대상은 공개 IP 그대로(사전 DNS 불필요).

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lumi_rest::{ClientOptions, NetGuard, ProbeOutcome, ProxyMode, ProxySettings, Request, RestClient, RouteSource, Url};

/// 가짜 프록시가 답하는 방식.
#[derive(Clone, Copy)]
enum Mode {
    /// 평문 GET 은 200, CONNECT 는 200 뒤 닫음.
    Open,
    /// 407 + `Proxy-Authenticate: Basic`. 계정이 오면 통과.
    Basic,
    /// 407 + `Negotiate`·`NTLM`만(통합 인증).
    Integrated,
}

fn fake_proxy(mode: Mode) -> (u16, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let seen = s2.clone();
            std::thread::spawn(move || handle(s, mode, seen));
        }
    });
    (port, seen)
}

fn handle(mut s: TcpStream, mode: Mode, seen: Arc<Mutex<Vec<String>>>) {
    let mut r = BufReader::new(s.try_clone().unwrap());
    let mut line = String::new();
    if r.read_line(&mut line).is_err() {
        return;
    }
    let mut auth = false;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
            break;
        }
        if h.to_ascii_lowercase().starts_with("proxy-authorization:") {
            auth = true;
        }
    }
    seen.lock().unwrap().push(line.trim().to_string());
    let need = match mode {
        Mode::Open => None,
        Mode::Basic if auth => None,
        Mode::Basic => Some("Proxy-Authenticate: Basic realm=\"corp\"\r\n"),
        Mode::Integrated => Some("Proxy-Authenticate: Negotiate\r\nProxy-Authenticate: NTLM\r\n"),
    };
    if let Some(h) = need {
        let _ = s.write_all(format!("HTTP/1.1 407 Proxy Authentication Required\r\n{h}Content-Length: 0\r\nConnection: close\r\n\r\n").as_bytes());
        return;
    }
    if line.starts_with("CONNECT") {
        // 터널은 열어 주고 곧 닫는다(TLS 는 실패 — 이 시험은 프록시 단계만 본다)
        let _ = s.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n");
        return;
    }
    let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
}

fn settings(port: u16, user: &str) -> ProxySettings {
    ProxySettings {
        mode: ProxyMode::Manual,
        address: format!("127.0.0.1:{port}"),
        user: user.into(),
        password: if user.is_empty() { String::new() } else { "s3cret".into() },
        ..Default::default()
    }
}

fn url(s: &str) -> Url {
    Url::parse(s).unwrap()
}

const T: Duration = Duration::from_secs(10);

#[tokio::test]
async fn http_407_becomes_a_clear_error() {
    let (port, _) = fake_proxy(Mode::Integrated);
    let guard = NetGuard::parse(&["http://93.184.216.34"], &[] as &[&str]).unwrap();
    let c = RestClient::new(guard, &ClientOptions { proxy: Some(settings(port, "")), ..Default::default() }).unwrap();
    let req = Request { method: "GET".into(), url: url("http://93.184.216.34/x"), headers: vec![], body: None, timeout: Some(T), max_bytes: 1024 };
    let e = c.send(req).await.unwrap_err();
    assert!(e.is_proxy_auth(), "{e:?}");
    assert!(!e.is_transient(), "retrying cannot help");
    let text = e.to_string();
    assert!(text.contains("407") && text.contains("NTLM/Kerberos"), "{text}");
}

#[tokio::test]
async fn https_connect_407_becomes_a_clear_error() {
    let (port, _) = fake_proxy(Mode::Basic);
    let guard = NetGuard::parse(&["https://93.184.216.34"], &[] as &[&str]).unwrap();
    let c = RestClient::new(guard, &ClientOptions { proxy: Some(settings(port, "")), ..Default::default() }).unwrap();
    let req = Request { method: "GET".into(), url: url("https://93.184.216.34/x"), headers: vec![], body: None, timeout: Some(T), max_bytes: 1024 };
    let e = c.send(req).await.unwrap_err();
    assert!(e.is_proxy_auth(), "{e:?}");
}

#[tokio::test]
async fn probe_classifies_proxy_answers() {
    // 통과(평문)
    let (port, seen) = fake_proxy(Mode::Open);
    let r = lumi_rest::probe(&settings(port, ""), &url("http://93.184.216.34/ok"), T).await;
    assert_eq!(r.outcome, ProbeOutcome::Ok { status: 200 }, "{r:?}");
    assert_eq!((r.route.proxy.clone(), r.route.source), (Some(format!("127.0.0.1:{port}")), RouteSource::Manual));
    assert!(seen.lock().unwrap().iter().any(|l| l.starts_with("HEAD http://93.184.216.34/ok")));

    // Basic 을 요구하는데 계정 없음 / 계정을 보내면 CONNECT 통과(그 뒤 TLS 는 가짜라 실패 — 인증 단계는 넘었다)
    let (port, _) = fake_proxy(Mode::Basic);
    let r = lumi_rest::probe(&settings(port, ""), &url("https://93.184.216.34/"), T).await;
    assert_eq!(r.outcome, ProbeOutcome::ProxyAuthRequired, "{r:?}");
    let r = lumi_rest::probe(&settings(port, "kim"), &url("https://93.184.216.34/"), T).await;
    assert!(!matches!(r.outcome, ProbeOutcome::ProxyAuthRequired | ProbeOutcome::ProxyAuthRejected), "{r:?}");
    assert!(!format!("{r:?}").contains("s3cret"), "no secret in the report");

    // 통합 인증만(계정이 있어도)
    let (port, _) = fake_proxy(Mode::Integrated);
    for user in ["", "kim"] {
        let r = lumi_rest::probe(&settings(port, user), &url("https://93.184.216.34/"), T).await;
        assert!(matches!(&r.outcome, ProbeOutcome::ProxyAuthIntegrated { schemes } if schemes == &["Negotiate".to_string(), "NTLM".into()]), "{r:?}");
    }

    // 프록시에 닿지 못함(닫힌 포트)
    let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let r = lumi_rest::probe(&settings(closed, ""), &url("https://93.184.216.34/"), T).await;
    assert!(matches!(r.outcome, ProbeOutcome::ProxyUnreachable(_)), "{r:?}");
}

/// Windows: 가짜 PAC 서버의 스크립트를 WinHTTP 가 실제로 내려받아 해석하고, 전송은 reqwest 가 가짜 프록시로.
#[cfg(windows)]
#[tokio::test]
async fn pac_script_is_resolved_by_winhttp() {
    let (proxy_port, seen) = fake_proxy(Mode::Open);
    let script = format!(
        "function FindProxyForURL(url, host) {{ if (host == \"93.184.216.34\") return \"PROXY 127.0.0.1:{proxy_port}\"; return \"DIRECT\"; }}"
    );
    let pac = TcpListener::bind("127.0.0.1:0").unwrap();
    let pac_port = pac.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut s in pac.incoming().flatten() {
            let mut r = BufReader::new(s.try_clone().unwrap());
            loop {
                let mut h = String::new();
                if r.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                    break;
                }
            }
            let _ = s.write_all(
                format!("HTTP/1.1 200 OK\r\nContent-Type: application/x-ns-proxy-autoconfig\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{script}", script.len())
                    .as_bytes(),
            );
        }
    });
    let s = ProxySettings { mode: ProxyMode::Pac, address: format!("http://127.0.0.1:{pac_port}/proxy.pac"), ..Default::default() };
    let r = lumi_rest::describe_route_async(&s, &url("http://93.184.216.34/ok")).await.unwrap();
    assert_eq!((r.proxy.as_deref(), r.source), (Some(format!("127.0.0.1:{proxy_port}").as_str()), RouteSource::Pac), "{r:?}");
    let r = lumi_rest::describe_route_async(&s, &url("http://93.184.216.35/")).await.unwrap();
    assert_eq!((r.proxy, r.source), (None, RouteSource::Pac), "DIRECT from the script");
    // 실제 요청도 PAC 가 고른 프록시로(연결 중 막히지 않게 미리 해석)
    let guard = NetGuard::parse(&["http://93.184.216.34"], &[] as &[&str]).unwrap();
    let c = RestClient::new(guard, &ClientOptions { proxy: Some(s.clone()), ..Default::default() }).unwrap();
    let req = Request { method: "GET".into(), url: url("http://93.184.216.34/ok"), headers: vec![], body: None, timeout: Some(T), max_bytes: 1024 };
    let resp = c.send(req).await.unwrap();
    assert_eq!(resp.status, 200);
    assert!(seen.lock().unwrap().iter().any(|l| l.starts_with("GET http://93.184.216.34/ok")));
    // 스크립트를 못 받으면(닫힌 포트) 까닭을 남기고 바로
    let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let bad = ProxySettings { mode: ProxyMode::Pac, address: format!("http://127.0.0.1:{closed}/proxy.pac"), ..Default::default() };
    let r = lumi_rest::describe_route_async(&bad, &url("http://93.184.216.34/")).await.unwrap();
    assert!(r.note.is_some(), "{r:?}");
}
