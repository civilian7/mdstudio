//! 프록시(가짜 HTTP 프록시, 127.0.0.1): 프록시로 가는 길·계정 머리·리다이렉트를 걸음마다 직접 검사(허용 목록·사전 DNS)·
//! 이 PC 에서 못 푸는 이름은 보내지 않음·루프백은 늘 바로. 바깥 네트워크는 쓰지 않는다(대상은 공개 IP 그대로 적어
//! 사전 DNS 가 필요 없게 하고, 가짜 프록시가 대신 답한다).

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use lumi_rest::{ClientOptions, NetGuard, ProxyMode, ProxySettings, Refusal, Request, RestClient, RestError, Url};

#[derive(Default)]
struct Seen {
    /// 요청 줄(프록시는 절대 URI 를 받는다).
    lines: Vec<String>,
    auth: Vec<Option<String>>,
}

fn fake_proxy() -> (u16, Arc<Mutex<Seen>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let seen = s2.clone();
            std::thread::spawn(move || handle(s, seen));
        }
    });
    (port, seen)
}

fn handle(mut s: TcpStream, seen: Arc<Mutex<Seen>>) {
    let mut r = BufReader::new(s.try_clone().unwrap());
    let mut line = String::new();
    if r.read_line(&mut line).is_err() {
        return;
    }
    let mut auth = None;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
            break;
        }
        if let Some(v) = h.strip_prefix("Proxy-Authorization: ").or_else(|| h.strip_prefix("proxy-authorization: ")) {
            auth = Some(v.trim().to_string());
        }
    }
    let uri = line.split_whitespace().nth(1).unwrap_or("").to_string();
    {
        let mut g = seen.lock().unwrap();
        g.lines.push(line.trim().to_string());
        g.auth.push(auth);
    }
    let reply = |s: &mut TcpStream, status: &str, extra: &str, body: &[u8]| {
        let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n", body.len());
        let _ = s.write_all(head.as_bytes());
        let _ = s.write_all(body);
    };
    let path = uri.splitn(4, '/').nth(3).map(|p| format!("/{p}")).unwrap_or_default();
    match path.as_str() {
        "/ok" => reply(&mut s, "200 OK", "", format!("via {uri}").as_bytes()),
        "/to-private" => reply(&mut s, "302 Found", "Location: http://10.0.0.1/ok\r\n", b""),
        "/to-unresolvable" => reply(&mut s, "302 Found", "Location: http://nothing.invalid/ok\r\n", b""),
        "/to-allowed" => reply(&mut s, "302 Found", "Location: http://93.184.216.35/ok\r\n", b""),
        _ => reply(&mut s, "404 Not Found", "", b"no"),
    }
}

fn client(port: u16, user: &str) -> RestClient {
    let guard = NetGuard::parse(&["http://93.184.216.34", "http://93.184.216.35", "http://nothing.invalid", "localhost"], &[] as &[&str]).unwrap();
    let proxy = ProxySettings { mode: ProxyMode::Manual, address: format!("127.0.0.1:{port}"), user: user.into(), password: if user.is_empty() { String::new() } else { "s3cret".into() }, ..Default::default() };
    RestClient::new(guard, &ClientOptions { proxy: Some(proxy), ..Default::default() }).unwrap()
}

fn get(url: &str) -> Request {
    Request { method: "GET".into(), url: Url::parse(url).unwrap(), headers: vec![], body: None, timeout: Some(std::time::Duration::from_secs(10)), max_bytes: 1 << 20 }
}

#[tokio::test]
async fn goes_through_the_proxy_with_basic_auth() {
    let (port, seen) = fake_proxy();
    let c = client(port, "kim");
    assert!(c.proxied(&Url::parse("http://93.184.216.34/ok").unwrap()));
    assert!(!c.proxied(&Url::parse("http://localhost:1/").unwrap()), "loopback never goes through the proxy");
    let r = c.send(get("http://93.184.216.34/ok")).await.unwrap();
    assert_eq!(r.status, 200);
    assert_eq!(String::from_utf8_lossy(&r.body), "via http://93.184.216.34/ok");
    let g = seen.lock().unwrap();
    assert_eq!(g.lines, vec!["GET http://93.184.216.34/ok HTTP/1.1".to_string()]);
    // kim:s3cret
    assert_eq!(g.auth[0].as_deref(), Some("Basic a2ltOnMzY3JldA=="));
}

#[tokio::test]
async fn redirects_are_checked_at_every_hop() {
    let (port, seen) = fake_proxy();
    let c = client(port, "");
    // 허용된 곳으로는 따라간다(두 걸음 모두 프록시로)
    let r = c.send(get("http://93.184.216.34/to-allowed")).await.unwrap();
    assert_eq!(String::from_utf8_lossy(&r.body), "via http://93.184.216.35/ok");
    // 허용 목록 밖(사설 IP)은 다음 걸음을 보내지 않는다
    let e = c.send(get("http://93.184.216.34/to-private")).await.unwrap_err();
    assert!(matches!(e, RestError::Refused(Refusal::HostNotAllowed { .. })), "{e:?}");
    // 이 PC 에서 못 푸는 이름은 프록시로도 보내지 않는다(주소 검사를 할 수 없으므로)
    let e = c.send(get("http://93.184.216.34/to-unresolvable")).await.unwrap_err();
    assert!(matches!(e, RestError::Refused(Refusal::ProxyLookup { .. })), "{e:?}");
    let sent: Vec<String> = seen.lock().unwrap().lines.clone();
    assert!(!sent.iter().any(|l| l.contains("10.0.0.1") || l.contains("nothing.invalid")), "{sent:?}");
}

#[tokio::test]
async fn unresolvable_names_are_never_sent() {
    let (port, seen) = fake_proxy();
    let c = client(port, "");
    let e = c.send(get("http://nothing.invalid/ok")).await.unwrap_err();
    assert!(matches!(e, RestError::Refused(Refusal::ProxyLookup { .. })), "{e:?}");
    assert!(seen.lock().unwrap().lines.is_empty());
}

#[tokio::test]
async fn process_proxy_is_used_only_when_set() {
    // 정하지 않으면 프록시 없음(예전 동작)
    lumi_rest::set_process_proxy(None);
    let guard = NetGuard::parse(&["http://93.184.216.34"], &[] as &[&str]).unwrap();
    let c = RestClient::new(guard.clone(), &ClientOptions::default()).unwrap();
    assert!(!c.proxied(&Url::parse("http://93.184.216.34/").unwrap()));
    // 명시한 Direct 는 프로세스 설정보다 앞선다
    let c = RestClient::new(guard, &ClientOptions { proxy: Some(ProxySettings::default()), ..Default::default() }).unwrap();
    assert!(!c.proxied(&Url::parse("http://93.184.216.34/").unwrap()));
}
