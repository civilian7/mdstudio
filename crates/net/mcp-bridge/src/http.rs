//! 루프백 평문 HTTP/1.1 클라이언트(hyper 만, docs/31 3.4).
//!
//! `reqwest`는 작업 공간 기능 합침으로 TLS(rustls·ring·aws-lc)를 통째로 끌고 온다. 다리는 `http://127.0.0.1:<포트>`에만 붙으므로
//! TCP 연결 + HTTP/1.1 이면 된다: 프록시·리디렉션·DNS 가 없다(토큰이 다른 곳으로 갈 길이 없다).

use std::net::SocketAddr;

use http_body_util::{BodyExt as _, Full};
use hyper::body::{Bytes, Incoming};
use hyper::client::conn::http1::SendRequest;
use hyper::{Method, Response};

/// 연결 하나.
pub struct Conn {
    sender: SendRequest<Full<Bytes>>,
    authority: String,
}

impl Conn {
    /// `authority` 는 `127.0.0.1:<포트>`(`target_authority` 가 만든 글)만 온다. 이름 풀이는 하지 않는다.
    pub async fn open(authority: &str) -> Result<Self, String> {
        let addr: SocketAddr = authority.parse().map_err(|_| format!("bad address {authority}"))?;
        let stream = tokio::net::TcpStream::connect(addr).await.map_err(|e| e.to_string())?;
        let _ = stream.set_nodelay(true);
        let (sender, conn) = hyper::client::conn::http1::handshake(hyper_util::rt::TokioIo::new(stream)).await.map_err(|e| e.to_string())?;
        tokio::spawn(conn);
        Ok(Self { sender, authority: authority.to_owned() })
    }

    /// 다음 요청을 받을 수 있는가(서버가 앞 응답 뒤 연결을 닫았으면 거짓).
    pub async fn is_open(&mut self) -> bool {
        self.sender.ready().await.is_ok() && !self.sender.is_closed()
    }

    pub async fn send(&mut self, method: Method, path: &str, headers: &[(&str, &str)], body: String) -> Result<Response<Incoming>, String> {
        let mut req = hyper::Request::builder().method(method).uri(path).header("Host", &self.authority);
        for (name, value) in headers {
            req = req.header(*name, *value);
        }
        let req = req.body(Full::new(Bytes::from(body))).map_err(|e| e.to_string())?;
        self.sender.ready().await.map_err(|e| e.to_string())?;
        self.sender.send_request(req).await.map_err(|e| e.to_string())
    }
}

/// 응답 몸통 전체를 글로.
pub async fn text(resp: Response<Incoming>) -> Result<String, String> {
    let bytes = resp.into_body().collect().await.map_err(|e| e.to_string())?.to_bytes();
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// 다음 자료 조각(끝이면 `None`).
pub async fn chunk(body: &mut Incoming) -> Result<Option<Bytes>, String> {
    while let Some(frame) = body.frame().await {
        if let Ok(data) = frame.map_err(|e| e.to_string())?.into_data() {
            return Ok(Some(data));
        }
    }
    Ok(None)
}

/// MCP 주소의 요청 경로(origin-form). 주소는 `target_authority` 를 지난 것이다. 조각(`#…`)은 보내지 않는다.
pub fn path_of(url: &str) -> String {
    let rest = url.strip_prefix("http://").unwrap_or(url);
    let rest = rest.split('#').next().unwrap_or_default();
    match rest.find(['/', '?']) {
        Some(i) if rest.as_bytes()[i] == b'?' => format!("/{}", &rest[i..]),
        Some(i) => rest[i..].to_owned(),
        None => "/".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn request_path_is_origin_form() {
        for (url, want) in [
            ("http://127.0.0.1:7700/mcp", "/mcp"),
            ("http://127.0.0.1:7700", "/"),
            ("http://127.0.0.1:7700/", "/"),
            ("http://127.0.0.1:7700?x=1", "/?x=1"),
            ("http://127.0.0.1:7700/mcp?x=1#y", "/mcp?x=1"),
            ("http://127.0.0.1:7700#y", "/"),
        ] {
            assert_eq!(super::path_of(url), want, "{url}");
        }
    }
}
