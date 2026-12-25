//! 가짜 로컬 서버(127.0.0.1)로 업데이트 확인 한 번: 새 버전·잘못된 JSON·상태 오류·크기 초과·평문 거부·보내는 요청.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use lumi_update::{UpdateError, compare, fetch, Verdict};

/// 한 번 응답하는 서버. `(주소, 받은 요청 머리)`.
fn serve(status: &'static str, body: Vec<u8>) -> (String, Arc<Mutex<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/manifest.json", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(String::new()));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            *s2.lock().unwrap() = String::from_utf8_lossy(&buf[..n]).to_string();
            let head = format!("HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    (url, seen)
}

#[tokio::test(flavor = "multi_thread")]
async fn newer_version_is_read_and_only_app_and_version_are_sent() {
    let (url, seen) = serve("200 OK", br#"{"version":"9.9.9","released":"2026-11-02","download_url":"https://x.test/d"}"#.to_vec());
    let m = fetch(&url, "0.1.0").await.unwrap();
    assert!(matches!(compare("0.1.0", m, None).unwrap(), Verdict::Newer(_)));
    let req = seen.lock().unwrap().to_lowercase();
    assert!(req.starts_with("get /manifest.json"), "{req}");
    assert!(req.contains("user-agent: sqlstudio/0.1.0"), "{req}");
    for banned in ["cookie", "authorization", "referer", "x-"] {
        assert!(!req.contains(banned), "{banned} 헤더를 보내면 안 된다: {req}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn same_version_is_up_to_date_and_skipped_is_remembered() {
    let (url, _) = serve("200 OK", br#"{"version":"0.1.0"}"#.to_vec());
    let m = fetch(&url, "0.1.0").await.unwrap();
    assert!(matches!(compare("0.1.0", m, None).unwrap(), Verdict::UpToDate(_)));
    let (url, _) = serve("200 OK", br#"{"version":"0.2.0"}"#.to_vec());
    let m = fetch(&url, "0.1.0").await.unwrap();
    assert!(matches!(compare("0.1.0", m, Some("0.2.0")).unwrap(), Verdict::Skipped(_)));
}

#[tokio::test(flavor = "multi_thread")]
async fn bad_json_bad_status_and_oversize_are_errors() {
    let (url, _) = serve("200 OK", b"<html>not json</html>".to_vec());
    assert!(matches!(fetch(&url, "0.1.0").await, Err(UpdateError::BadManifest(_))));
    let (url, _) = serve("404 Not Found", b"{}".to_vec());
    assert_eq!(fetch(&url, "0.1.0").await, Err(UpdateError::Status(404)));
    let (url, _) = serve("200 OK", vec![b' '; lumi_update::MAX_BYTES + 10]);
    assert_eq!(fetch(&url, "0.1.0").await, Err(UpdateError::TooLarge));
}

#[tokio::test(flavor = "multi_thread")]
async fn plain_http_outside_loopback_and_odd_urls_are_refused_without_network() {
    assert_eq!(fetch("http://example.com/m.json", "0.1.0").await, Err(UpdateError::Insecure));
    assert_eq!(fetch("", "0.1.0").await, Err(UpdateError::NotConfigured));
    assert!(matches!(fetch("ftp://example.com/m.json", "0.1.0").await, Err(UpdateError::BadUrl(_))));
    assert!(matches!(fetch("not a url", "0.1.0").await, Err(UpdateError::BadUrl(_))));
}

#[tokio::test(flavor = "multi_thread")]
async fn private_and_userinfo_addresses_are_refused_without_network() {
    // 사설 주소로 풀리는 호스트(동적 DNS 포함)와 같은 규칙: IP 를 직접 적어도 거부, 예외 없음
    for u in ["https://10.0.0.5/m.json", "https://192.168.1.2:8443/m.json", "https://169.254.169.254/latest"] {
        assert!(matches!(fetch(u, "0.1.0").await, Err(UpdateError::Refused(_))), "{u}");
    }
    assert!(matches!(fetch("https://u:p@example.com/m.json", "0.1.0").await, Err(UpdateError::BadUrl(_))));
}

#[tokio::test(flavor = "multi_thread")]
async fn redirect_to_another_host_is_refused() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/m.json", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        if let Ok((mut s, _)) = listener.accept() {
            let mut buf = [0u8; 2048];
            let _ = s.read(&mut buf);
            let _ = s.write_all(b"HTTP/1.1 302 Found\r\nlocation: http://localhost:1/other.json\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
        }
    });
    assert!(matches!(fetch(&url, "0.1.0").await, Err(UpdateError::Refused(_))), "다른 호스트로의 리다이렉트는 거부");
}
