//! 바깥 도구 최신 판 묻기(`lumi_update::plugin::fetch_latest`) — 가짜 GitHub API(127.0.0.1). 실제 api.github.com 은 부르지 않는다.

use std::io::{Read, Write};
use std::net::TcpListener;

use lumi_update::AppIdentity;
use lumi_update::plugin::{self, LatestError, PluginSpec};

fn serve_once(status: u16, extra: &'static str, body: String) -> (String, std::sync::mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        if let Some(Ok(mut s)) = listener.incoming().next() {
            let mut buf = vec![0u8; 8192];
            let n = s.read(&mut buf).unwrap_or(0);
            let _ = tx.send(String::from_utf8_lossy(&buf[..n]).to_string());
            let _ = s.write_all(format!("HTTP/1.1 {status} X\r\ncontent-length: {}\r\n{extra}connection: close\r\n\r\n{body}", body.len()).as_bytes());
        }
    });
    (addr, rx)
}

fn spec() -> PluginSpec {
    PluginSpec { repo: "jgm/pandoc".into(), tag_prefix: String::new(), asset_name: "pandoc-{v}-windows-x86_64.zip".into() }
}

#[tokio::test]
async fn latest_is_read_from_the_api_with_user_agent_and_no_credentials() {
    let body = serde_json::json!({"tag_name": "3.12", "assets": [{"name": "pandoc-3.12-windows-x86_64.zip",
        "browser_download_url": "https://github.com/jgm/pandoc/releases/download/3.12/pandoc-3.12-windows-x86_64.zip",
        "digest": format!("sha256:{}", "c".repeat(64))}]})
    .to_string();
    let (addr, rx) = serve_once(200, "", body);
    let r = plugin::fetch_latest(&format!("http://{addr}"), &spec(), AppIdentity::SQLSTUDIO, "1.2.3").await.unwrap();
    assert_eq!(r.version, "3.12");
    assert_eq!(r.sha256, "c".repeat(64));
    let head = rx.recv().unwrap().to_ascii_lowercase();
    assert!(head.starts_with("get /repos/jgm/pandoc/releases/latest "), "{head}");
    assert!(head.contains("user-agent: sqlstudio/1.2.3"), "{head}");
    assert!(!head.contains("authorization"), "{head}");
}

#[tokio::test]
async fn errors_and_rate_limits_are_reported_not_installed() {
    let (addr, _) = serve_once(403, "x-ratelimit-remaining: 0\r\nx-ratelimit-reset: 99\r\n", "{}".into());
    assert!(matches!(plugin::fetch_latest(&format!("http://{addr}"), &spec(), AppIdentity::SQLSTUDIO, "1").await, Err(LatestError::Failed(_))));
    let (addr, _) = serve_once(200, "", serde_json::json!({"tag_name": "3.12", "assets": []}).to_string());
    assert_eq!(plugin::fetch_latest(&format!("http://{addr}"), &spec(), AppIdentity::SQLSTUDIO, "1").await, Err(LatestError::NoAsset("3.12".into())));
    // 저장소 이름이 owner/repo 꼴이 아니면 묻지도 않는다
    let bad = PluginSpec { repo: "../etc".into(), ..spec() };
    assert!(matches!(plugin::fetch_latest("http://127.0.0.1:9", &bad, AppIdentity::SQLSTUDIO, "1").await, Err(LatestError::Failed(_))));
}
