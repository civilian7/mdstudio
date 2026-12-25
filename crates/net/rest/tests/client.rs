//! 가짜 서버(127.0.0.1, std TcpListener)로 RestClient 시험: 성공, 크기 한도(길이 머리·청크), 리다이렉트 검사(링크 로컬·
//! 다른 포트), 시간 초과, 미래를 버리면 소켓이 닫히는지. 바깥 네트워크는 쓰지 않는다.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lumi_rest::{ClientOptions, NetGuard, Refusal, Request, RestClient, RestError, Url};

struct Server {
    port: u16,
    closed: Arc<Mutex<Vec<String>>>,
}

fn serve() -> Server {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let closed = Arc::new(Mutex::new(Vec::new()));
    let c = closed.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let c = c.clone();
            std::thread::spawn(move || handle(s, c));
        }
    });
    Server { port, closed }
}

fn handle(mut s: TcpStream, closed: Arc<Mutex<Vec<String>>>) {
    let mut r = BufReader::new(s.try_clone().unwrap());
    let mut line = String::new();
    if r.read_line(&mut line).is_err() {
        return;
    }
    let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
            break;
        }
    }
    let reply = |s: &mut TcpStream, status: &str, extra: &str, body: &[u8]| {
        let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n", body.len());
        let _ = s.write_all(head.as_bytes());
        let _ = s.write_all(body);
    };
    match path.as_str() {
        "/ok" => reply(&mut s, "200 OK", "Content-Type: application/json\r\n", br#"{"a":1}"#),
        "/big" => reply(&mut s, "200 OK", "", &vec![b'x'; 5000]),
        "/chunked" => {
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n");
            for _ in 0..10 {
                let _ = s.write_all(b"3e8\r\n");
                let _ = s.write_all(&[b'y'; 1000]);
                let _ = s.write_all(b"\r\n");
            }
            let _ = s.write_all(b"0\r\n\r\n");
        }
        "/meta" => reply(&mut s, "302 Found", "Location: http://169.254.169.254/latest/meta-data/\r\n", b""),
        p if p.starts_with("/to/") => {
            let loc = &p[4..];
            reply(&mut s, "302 Found", &format!("Location: http://127.0.0.1:{loc}/ok\r\n"), b"")
        }
        "/hang" => {
            // 답하지 않고 클라이언트가 끊을 때까지 기다린다
            s.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
            let started = Instant::now();
            let mut buf = [0u8; 16];
            while started.elapsed() < Duration::from_secs(10) {
                match r.get_mut().read(&mut buf) {
                    Ok(0) => {
                        closed.lock().unwrap().push(path.clone());
                        return;
                    }
                    Ok(_) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {}
                    Err(_) => {
                        closed.lock().unwrap().push(path.clone());
                        return;
                    }
                }
            }
        }
        _ => reply(&mut s, "404 Not Found", "", b"no"),
    }
}

fn client(port: u16) -> RestClient {
    let guard = NetGuard::parse(&[format!("127.0.0.1:{port}")], &[]).unwrap();
    RestClient::new(guard, &ClientOptions::default()).unwrap()
}

fn get(port: u16, path: &str, max: usize, timeout: Option<Duration>) -> Request {
    Request {
        method: "GET".into(),
        url: Url::parse(&format!("http://127.0.0.1:{port}{path}")).unwrap(),
        headers: vec![("Accept".into(), "application/json".into())],
        body: None,
        timeout,
        max_bytes: max,
    }
}

#[tokio::test]
async fn ok_size_limits_and_redirect_checks() {
    let srv = serve();
    let other = serve();
    let c = client(srv.port);
    let r = c.send(get(srv.port, "/ok", 1000, None)).await.unwrap();
    assert_eq!((r.status, r.body.as_slice(), r.header("content-type")), (200, &br#"{"a":1}"#[..], Some("application/json")));
    assert_eq!(c.send(get(srv.port, "/nope", 1000, None)).await.unwrap().status, 404);

    assert_eq!(c.send(get(srv.port, "/big", 1000, None)).await.unwrap_err(), RestError::TooLarge(1000));
    assert_eq!(c.send(get(srv.port, "/chunked", 4000, None)).await.unwrap_err(), RestError::TooLarge(4000));
    assert_eq!(c.send(get(srv.port, "/chunked", 20_000, None)).await.unwrap().body.len(), 10_000);

    // 리다이렉트가 메타데이터 주소·허용 안 된 포트로 가면 멈춘다
    let e = c.send(get(srv.port, "/meta", 1000, None)).await.unwrap_err();
    assert!(matches!(e, RestError::Refused(Refusal::HostNotAllowed { .. })), "{e:?}");
    let e = c.send(get(srv.port, &format!("/to/{}", other.port), 1000, None)).await.unwrap_err();
    assert!(matches!(e, RestError::Refused(Refusal::HostNotAllowed { .. })), "{e:?}");
    // 허용하면 따라간다
    let both = NetGuard::parse(&[format!("127.0.0.1:{}", srv.port), format!("127.0.0.1:{}", other.port)], &[]).unwrap();
    let c2 = RestClient::new(both, &ClientOptions::default()).unwrap();
    let r = c2.send(get(srv.port, &format!("/to/{}", other.port), 1000, None)).await.unwrap();
    assert_eq!((r.status, r.url.port()), (200, Some(other.port)));

    // 허용 목록 밖은 보내지도 않는다
    let e = c.send(get(other.port, "/ok", 1000, None)).await.unwrap_err();
    assert!(matches!(e, RestError::Refused(_)));
    let mut forbidden = get(srv.port, "/ok", 1000, None);
    forbidden.headers.push(("Transfer-Encoding".into(), "chunked".into()));
    assert!(matches!(c.send(forbidden).await, Err(RestError::InvalidRequest(_))));
}

#[tokio::test]
async fn timeout_and_dropping_the_future_closes_the_socket() {
    let srv = serve();
    let c = client(srv.port);
    let t = Instant::now();
    assert_eq!(c.send(get(srv.port, "/hang", 1000, Some(Duration::from_millis(300)))).await.unwrap_err(), RestError::Timeout);
    assert!(t.elapsed() < Duration::from_secs(3));
    // 취소 = 미래 버리기
    let fut = c.send(get(srv.port, "/hang", 1000, None));
    assert!(tokio::time::timeout(Duration::from_millis(200), fut).await.is_err());
    let t = Instant::now();
    while srv.closed.lock().unwrap().len() < 2 && t.elapsed() < Duration::from_secs(3) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(srv.closed.lock().unwrap().len(), 2, "server should see both connections closed");
}
