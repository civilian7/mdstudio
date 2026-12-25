//! 이어받기 내려받기(`lumi_update::resume`) 통합 시험: 가짜 서버(127.0.0.1, 시험에서만 허용).
//! 끊긴 전송 → `.part`·`.meta` 남김 → `Range`·`If-Range`로 이어 받기 → 해시 일치, 파일이 바뀌면(ETag 다름) 200 으로 처음부터,
//! 이미 다 받은 `.part`(416), 취소 뒤 남김, 허용 밖 호스트 거절.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use lumi_update::resume::{self, PartMeta};
use lumi_update::stage::{Limits, StageError};
use lumi_update::{AppIdentity, UpdateError};

fn sha_hex(b: &[u8]) -> String {
    lumi_update::stage::sha256_file(&{
        let d = tempfile::tempdir().unwrap().keep();
        let p = d.join("x");
        std::fs::write(&p, b).unwrap();
        p
    })
    .unwrap()
}

/// 서버 동작.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// 첫 요청은 반만 보내고 끊는다, Range 요청은 206.
    CutThenRange,
    /// Range 를 무시하고 늘 200 전체.
    IgnoreRange,
    /// If-Range 가 지금 ETag 와 다르면 200 전체(파일이 바뀐 서버).
    Changed,
    /// Range 요청에 416.
    Always416,
}

fn serve(body: Vec<u8>, etag: &'static str, mode: Mode) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        let mut n_req = 0;
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut buf = vec![0u8; 8192];
            let n = stream.read(&mut buf).unwrap_or(0);
            let head = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
            s2.lock().unwrap().push(head.clone());
            n_req += 1;
            let range = head.lines().find_map(|l| l.strip_prefix("range: bytes=")).and_then(|r| r.trim().trim_end_matches('-').parse::<usize>().ok());
            let if_range = head.lines().find_map(|l| l.strip_prefix("if-range: ")).map(|s| s.trim().to_string());
            let full = |stream: &mut std::net::TcpStream, cut: bool| {
                let h = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\netag: {etag}\r\nconnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(h.as_bytes());
                let end = if cut { body.len() / 2 } else { body.len() };
                let _ = stream.write_all(&body[..end]);
            };
            match (mode, range) {
                (Mode::CutThenRange, None) if n_req == 1 => full(&mut stream, true),
                (Mode::IgnoreRange, _) | (_, None) => full(&mut stream, false),
                (Mode::Changed, Some(_)) if if_range.as_deref() != Some(etag) => full(&mut stream, false),
                (Mode::Always416, Some(_)) => {
                    let _ = stream.write_all(format!("HTTP/1.1 416 X\r\ncontent-range: bytes */{}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n", body.len()).as_bytes());
                }
                (_, Some(start)) => {
                    let rest = &body[start.min(body.len())..];
                    let h = format!(
                        "HTTP/1.1 206 Partial\r\ncontent-range: bytes {start}-{}/{}\r\ncontent-length: {}\r\netag: {etag}\r\nconnection: close\r\n\r\n",
                        body.len() - 1,
                        body.len(),
                        rest.len()
                    );
                    let _ = stream.write_all(h.as_bytes());
                    let _ = stream.write_all(rest);
                }
            }
        }
    });
    (addr, seen)
}

fn payload() -> Vec<u8> {
    (0..300_000u32).flat_map(|i| (i.wrapping_mul(2654435761)).to_le_bytes()).collect()
}

async fn get(addr: &str, dest: &std::path::Path, cancel: bool) -> Result<String, StageError> {
    let url = format!("http://{addr}/pkg.zip");
    resume::download_resumable_for(AppIdentity::SQLSTUDIO, &url, dest, &[addr.to_string()], "0.1.0", Limits::default(), Arc::new(AtomicBool::new(cancel)), |_, _| {}).await
}

#[tokio::test]
async fn a_cut_download_resumes_with_range_and_if_range() {
    let body = payload();
    let (addr, seen) = serve(body.clone(), "\"v1\"", Mode::CutThenRange);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("pkg.zip");
    // 첫 번째: 반에서 끊김 → 실패, 앞부분·meta 는 남는다
    let r = get(&addr, &dest, false).await;
    assert!(r.is_err(), "{r:?}");
    let have = std::fs::metadata(resume::part_path(&dest)).unwrap().len();
    assert!(have > 0 && have < body.len() as u64, "{have}");
    let meta: PartMeta = serde_json::from_slice(&std::fs::read(resume::meta_path(&dest)).unwrap()).unwrap();
    assert_eq!(meta.etag, "\"v1\"");
    assert_eq!(meta.total, body.len() as u64);
    assert_eq!(resume::resumable_bytes(&dest, &format!("http://{addr}/pkg.zip")), have);
    // 두 번째: 이어 받기
    let mut last = 0;
    let url = format!("http://{addr}/pkg.zip");
    let h = resume::download_resumable_for(AppIdentity::SQLSTUDIO, &url, &dest, &[addr.clone()], "0.1.0", Limits::default(), Arc::new(AtomicBool::new(false)), |g, _| last = g)
        .await
        .unwrap();
    assert_eq!(h, sha_hex(&body));
    assert_eq!(std::fs::read(&dest).unwrap(), body);
    assert_eq!(last, body.len() as u64, "진행은 앞부분 포함");
    assert!(!resume::part_path(&dest).exists() && !resume::meta_path(&dest).exists());
    let heads = seen.lock().unwrap().clone();
    assert!(heads[1].contains(&format!("range: bytes={have}-")), "{}", heads[1]);
    assert!(heads[1].contains("if-range: \"v1\""), "{}", heads[1]);
}

#[tokio::test]
async fn a_changed_file_or_ignored_range_restarts_from_zero() {
    for mode in [Mode::Changed, Mode::IgnoreRange] {
        let body = payload();
        let (addr, _) = serve(body.clone(), "\"v2\"", mode);
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("pkg.zip");
        // 옛 판의 앞부분(다른 글)과 옛 ETag
        std::fs::write(resume::part_path(&dest), vec![0xAAu8; 1000]).unwrap();
        let m = PartMeta { url: format!("http://{addr}/pkg.zip"), etag: "\"v1\"".into(), last_modified: String::new(), total: body.len() as u64 };
        std::fs::write(resume::meta_path(&dest), serde_json::to_vec(&m).unwrap()).unwrap();
        let h = get(&addr, &dest, false).await.unwrap();
        assert_eq!(h, sha_hex(&body));
        assert_eq!(std::fs::read(&dest).unwrap(), body);
    }
}

#[tokio::test]
async fn a_complete_part_with_416_is_done_and_a_wrong_one_restarts() {
    let body = payload();
    let (addr, _) = serve(body.clone(), "\"v1\"", Mode::Always416);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("pkg.zip");
    std::fs::write(resume::part_path(&dest), &body).unwrap();
    let m = PartMeta { url: format!("http://{addr}/pkg.zip"), etag: "\"v1\"".into(), last_modified: String::new(), total: body.len() as u64 };
    std::fs::write(resume::meta_path(&dest), serde_json::to_vec(&m).unwrap()).unwrap();
    assert_eq!(get(&addr, &dest, false).await.unwrap(), sha_hex(&body));
    // 크기가 다른 앞부분 + 416 → 버리고 처음부터(Range 없는 요청은 200)
    let dest2 = dir.path().join("pkg2.zip");
    std::fs::write(resume::part_path(&dest2), &body[..10]).unwrap();
    std::fs::write(resume::meta_path(&dest2), serde_json::to_vec(&PartMeta { total: 999, ..m.clone() }).unwrap()).unwrap();
    assert_eq!(get(&addr, &dest2, false).await.unwrap(), sha_hex(&body));
}

#[tokio::test]
async fn cancel_keeps_the_part_and_bad_hosts_or_no_validator_are_handled() {
    let body = payload();
    let (addr, _) = serve(body.clone(), "\"v1\"", Mode::IgnoreRange);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("pkg.zip");
    let r = get(&addr, &dest, true).await;
    assert_eq!(r, Err(StageError::Cancelled));
    assert!(resume::meta_path(&dest).exists(), "취소해도 meta 를 남긴다");
    // 허용 밖 호스트
    let r = resume::download_resumable_for(AppIdentity::SQLSTUDIO, "https://evil.test/x.zip", &dest, &[addr.clone()], "0.1.0", Limits::default(), Arc::new(AtomicBool::new(false)), |_, _| {}).await;
    assert!(matches!(r, Err(StageError::Download(UpdateError::Refused(_)))), "{r:?}");
    // 검증자 없는 meta → 이어 받지 않는다(Range 를 보내지 않음)
    let m = PartMeta { url: format!("http://{addr}/pkg.zip"), etag: "W/\"weak\"".into(), last_modified: String::new(), total: 0 };
    std::fs::write(resume::meta_path(&dest), serde_json::to_vec(&m).unwrap()).unwrap();
    std::fs::write(resume::part_path(&dest), b"junk").unwrap();
    assert_eq!(resume::resumable_bytes(&dest, &m.url), 0);
    assert_eq!(get(&addr, &dest, false).await.unwrap(), sha_hex(&body));
}
