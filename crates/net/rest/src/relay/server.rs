//! 중계기 리스너(127.0.0.1 전용): 우리 클라이언트의 요청을 받아 정해진 사내 프록시 하나(업스트림)로 보낸다.
//!
//! 받는 것: `CONNECT host:port`(터널) 또는 절대 URI 평문 HTTP 요청(`GET http://… HTTP/1.1`). 요청 하나에 연결 하나(keep-alive 없음).
//! 접근 통제: 루프백 상대만, 머리 `Proxy-Authorization: Basic lumi:<비밀>`(상수 시간 비교) — 없거나 틀리면 407.
//! 한도: 머리 64 KiB, 평문 본문 32 MiB(chunked 요청 본문은 받지 않음), 동시 연결 64, 머리·업스트림 협상 시간 제한.
//! 업스트림 인증 실패는 [`super::record_failure`]로 남기고(오류 글 고르기용) 클라이언트에는 407/502 와 짧은 글(비밀 없음).

use std::sync::Arc;
use std::time::Duration;

use tokio::io::AsyncWriteExt as _;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;

use super::http::{Conn, Head, HeadError, response_framing};
use super::upstream::{self, Failure, Upstream};

/// 동시 연결 한도(리스너 하나).
pub(crate) const MAX_CONNECTIONS: usize = 64;
/// 평문 요청 본문 한도.
pub(crate) const MAX_BODY: u64 = 32 * 1024 * 1024;
const HEAD_TIMEOUT: Duration = Duration::from_secs(30);
const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(60);

pub(crate) struct Shared {
    pub upstream: Upstream,
    /// `Basic <base64(lumi:비밀)>` 전체 값.
    pub expected: String,
    pub integrated: bool,
    pub limit: Semaphore,
}

pub(crate) async fn serve(listener: TcpListener, shared: Arc<Shared>) {
    loop {
        let (sock, peer) = match listener.accept().await {
            Ok(v) => v,
            Err(e) => {
                log::debug!("중계기 accept 오류: {e}");
                tokio::time::sleep(Duration::from_millis(50)).await;
                continue;
            }
        };
        if !peer.ip().is_loopback() {
            continue;
        }
        let shared = shared.clone();
        tokio::spawn(async move {
            let Ok(_permit) = shared.limit.try_acquire() else {
                let mut sock = sock;
                let _ = reply(&mut sock, 503, "Service Unavailable", "too many relay connections").await;
                return;
            };
            handle(sock, &shared).await;
        });
    }
}

/// 상수 시간 비교(길이가 달라도 끝까지 본다).
pub(crate) fn same(a: &[u8], b: &[u8]) -> bool {
    let mut diff: usize = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        diff |= usize::from(a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0xFF));
    }
    diff == 0
}

async fn reply(s: &mut TcpStream, status: u16, reason: &str, text: &str) -> std::io::Result<()> {
    let extra = if status == 407 { "Proxy-Authenticate: Basic realm=\"lumi-relay\"\r\n" } else { "" };
    let msg = format!(
        "HTTP/1.1 {status} {reason}\r\n{extra}Content-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    );
    s.write_all(msg.as_bytes()).await?;
    s.shutdown().await
}

async fn fail(s: &mut TcpStream, f: &Failure, up: &Upstream) {
    super::record_failure(f, up);
    let (status, reason) = match f {
        Failure::AuthRequired { .. } | Failure::BasicRejected | Failure::IntegratedRejected { .. } | Failure::IntegratedUnavailable { .. } => {
            (407, "Proxy Authentication Required")
        }
        Failure::Timeout => (504, "Gateway Timeout"),
        Failure::Unreachable(_) | Failure::BadAnswer(_) | Failure::Tls { .. } => (502, "Bad Gateway"),
    };
    let _ = reply(s, status, reason, &super::failure_text(f)).await;
}

/// 클라이언트에 보내면 안 되는 머리(홉 단위·우리 중계기 계정).
const HOP: [&str; 5] = ["proxy-authorization", "proxy-connection", "connection", "keep-alive", "proxy-authenticate"];

async fn handle(sock: TcpStream, shared: &Shared) {
    let _ = sock.set_nodelay(true);
    let mut client = Conn::new(sock);
    let head = match tokio::time::timeout(HEAD_TIMEOUT, client.read_head()).await {
        Err(_) => return,
        Ok(Err(HeadError::TooLarge)) => {
            let _ = reply(&mut client.s, 431, "Request Header Fields Too Large", "request headers too large").await;
            return;
        }
        Ok(Err(HeadError::Bad)) => {
            let _ = reply(&mut client.s, 400, "Bad Request", "bad request").await;
            return;
        }
        Ok(Err(_)) => return,
        Ok(Ok(h)) => h,
    };
    let given = head.get("proxy-authorization").unwrap_or("");
    if !same(given.as_bytes(), shared.expected.as_bytes()) {
        let _ = reply(&mut client.s, 407, "Proxy Authentication Required", "relay authentication required").await;
        return;
    }
    let mut parts = head.first.split_whitespace();
    let (Some(method), Some(target), Some(version)) = (parts.next(), parts.next(), parts.next()) else {
        let _ = reply(&mut client.s, 400, "Bad Request", "bad request line").await;
        return;
    };
    if !version.starts_with("HTTP/1.") || parts.next().is_some() {
        let _ = reply(&mut client.s, 400, "Bad Request", "bad request line").await;
        return;
    }
    if method.eq_ignore_ascii_case("CONNECT") {
        tunnel(client, target.to_string(), shared).await;
    } else {
        plain(client, head.clone(), method.to_string(), target.to_string(), shared).await;
    }
}

fn valid_authority(t: &str) -> bool {
    let Some((h, p)) = t.rsplit_once(':') else { return false };
    !h.is_empty()
        && p.parse::<u16>().is_ok_and(|p| p != 0)
        && t.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_:[]%".contains(&b))
}

async fn tunnel(mut client: Conn<TcpStream>, target: String, shared: &Shared) {
    if !valid_authority(&target) {
        let _ = reply(&mut client.s, 400, "Bad Request", "bad CONNECT target").await;
        return;
    }
    let t = target.clone();
    let make = move |auth: Option<&str>| upstream::connect_head(&t, auth);
    match upstream::exchange(&shared.upstream, shared.integrated, &make, &[], true, UPSTREAM_TIMEOUT).await {
        Err(f) => fail(&mut client.s, &f, &shared.upstream).await,
        Ok((mut up, h, used)) => {
            let status = h.status().unwrap_or(502);
            if !(200..300).contains(&status) {
                let _ = reply(&mut client.s, status, "Proxy Error", &format!("the proxy answered HTTP {status}")).await;
                return;
            }
            super::record_success(used);
            if client.s.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n").await.is_err() {
                return;
            }
            // 머리 뒤에 이미 받은 바이트를 먼저 건넨다
            if !up.buf.is_empty() && client.s.write_all(&std::mem::take(&mut up.buf)).await.is_err() {
                return;
            }
            if !client.buf.is_empty() && up.s.write_all(&std::mem::take(&mut client.buf)).await.is_err() {
                return;
            }
            let _ = tokio::io::copy_bidirectional(&mut client.s, &mut up.s).await;
        }
    }
}

async fn plain(mut client: Conn<TcpStream>, head: Head, method: String, target: String, shared: &Shared) {
    let Ok(u) = url::Url::parse(&target) else {
        let _ = reply(&mut client.s, 400, "Bad Request", "absolute http:// URI required").await;
        return;
    };
    if u.scheme() != "http" {
        let _ = reply(&mut client.s, 400, "Bad Request", "absolute http:// URI required").await;
        return;
    }
    if head.get_all("transfer-encoding").next().is_some() {
        let _ = reply(&mut client.s, 411, "Length Required", "chunked request bodies are not relayed").await;
        return;
    }
    let len = match head.get("content-length").map(|v| v.trim().parse::<u64>()) {
        None => 0,
        Some(Ok(n)) => n,
        Some(Err(_)) => {
            let _ = reply(&mut client.s, 400, "Bad Request", "bad Content-Length").await;
            return;
        }
    };
    if len > MAX_BODY {
        let _ = reply(&mut client.s, 413, "Content Too Large", "request body too large for the relay").await;
        return;
    }
    let mut body = Vec::with_capacity(len as usize);
    if tokio::time::timeout(UPSTREAM_TIMEOUT, client.body(super::http::Framing::Length(len), Some(&mut body))).await.map_or(true, |r| r.is_err()) {
        return;
    }
    let headers: Vec<(String, String)> = head.headers.iter().filter(|(k, _)| !HOP.iter().any(|h| k.eq_ignore_ascii_case(h))).cloned().collect();
    let first = head.first.clone();
    let make = move |auth: Option<&str>| {
        let mut h = Head { first: first.clone(), headers: headers.clone() };
        h.headers.push(("Proxy-Connection".into(), "Keep-Alive".into()));
        if let Some(a) = auth {
            h.headers.push(("Proxy-Authorization".into(), a.to_string()));
        }
        h.to_bytes()
    };
    match upstream::exchange(&shared.upstream, shared.integrated, &make, &body, false, UPSTREAM_TIMEOUT).await {
        Err(f) => fail(&mut client.s, &f, &shared.upstream).await,
        Ok((mut up, h, used)) => {
            super::record_success(used);
            let framing = response_framing(&h, method.eq_ignore_ascii_case("HEAD"), false);
            let mut out = Head { first: h.first.clone(), headers: h.headers.iter().filter(|(k, _)| !HOP.iter().any(|x| k.eq_ignore_ascii_case(x))).cloned().collect() };
            out.headers.push(("Connection".into(), "close".into()));
            if client.s.write_all(&out.to_bytes()).await.is_err() {
                return;
            }
            let _ = up.body(framing, Some(&mut client.s)).await;
            let _ = client.s.shutdown().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_time_compare_and_authorities() {
        assert!(same(b"Basic abc", b"Basic abc"));
        assert!(!same(b"Basic abc", b"Basic abd"));
        assert!(!same(b"Basic ab", b"Basic abc"));
        assert!(!same(b"", b"x"));
        assert!(valid_authority("api.example.com:443"));
        assert!(valid_authority("[::1]:443"));
        for bad in ["api.example.com", "a b:443", "x:0", ":443", "h:443\r\nX: y"] {
            assert!(!valid_authority(bad), "{bad}");
        }
    }
}
