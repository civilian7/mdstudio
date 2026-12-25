//! 중계기가 쓰는 작은 HTTP/1.1 조각: 머리 읽기(크기 한도), 본문 틀(Content-Length·chunked·닫힐 때까지) 따라 옮기기·버리기.
//! 범위는 프록시 중계에 필요한 만큼이다(파이프라이닝·keep-alive 재사용 없음 — 요청 하나에 연결 하나).

use std::io;

use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};

/// 머리 한도(요청·응답).
pub(crate) const MAX_HEAD: usize = 64 * 1024;

/// 읽은 머리.
#[derive(Clone, Debug)]
pub(crate) struct Head {
    /// 첫 줄(`CONNECT h:443 HTTP/1.1`, `HTTP/1.1 407 …`).
    pub first: String,
    pub headers: Vec<(String, String)>,
}

impl Head {
    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    pub(crate) fn get_all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.headers.iter().filter(move |(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    /// 응답 상태 번호.
    pub(crate) fn status(&self) -> Option<u16> {
        let mut it = self.first.split_whitespace();
        let v = it.next()?;
        if !v.starts_with("HTTP/") {
            return None;
        }
        it.next()?.parse().ok()
    }

    /// 응답의 HTTP 판이 1.0 인가.
    fn is_http10(&self) -> bool {
        self.first.starts_with("HTTP/1.0")
    }

    /// 이 응답 뒤에 연결을 닫는가(`Connection`/`Proxy-Connection: close`, 또는 1.0 에 keep-alive 없음).
    pub(crate) fn closes(&self) -> bool {
        let tokens = |n: &str| self.get_all(n).flat_map(|v| v.split(',')).map(|t| t.trim().to_ascii_lowercase()).collect::<Vec<_>>();
        let mut t = tokens("connection");
        t.extend(tokens("proxy-connection"));
        if t.iter().any(|x| x == "close") {
            return true;
        }
        self.is_http10() && !t.iter().any(|x| x == "keep-alive")
    }

    /// 머리를 바이트로(끝 빈 줄 포함).
    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        let mut s = String::with_capacity(256);
        s.push_str(&self.first);
        s.push_str("\r\n");
        for (k, v) in &self.headers {
            s.push_str(k);
            s.push_str(": ");
            s.push_str(v);
            s.push_str("\r\n");
        }
        s.push_str("\r\n");
        s.into_bytes()
    }
}

/// 머리 읽기 실패.
#[derive(Debug)]
pub(crate) enum HeadError {
    /// 머리 전에 닫혔다.
    Closed,
    TooLarge,
    Bad,
    Io(io::Error),
}

/// 본문 틀.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Framing {
    None,
    Length(u64),
    Chunked,
    /// 연결이 닫힐 때까지.
    UntilClose,
}

/// 응답 본문 틀(RFC 9112 6.3). `head_request` = 요청이 HEAD 였다.
pub(crate) fn response_framing(head: &Head, head_request: bool, connect: bool) -> Framing {
    let status = head.status().unwrap_or(0);
    if head_request || (100..200).contains(&status) || status == 204 || status == 304 || (connect && (200..300).contains(&status)) {
        return Framing::None;
    }
    if head.get_all("transfer-encoding").any(|v| v.to_ascii_lowercase().contains("chunked")) {
        return Framing::Chunked;
    }
    match head.get("content-length").map(|v| v.trim().parse::<u64>()) {
        Some(Ok(n)) => Framing::Length(n),
        Some(Err(_)) => Framing::UntilClose,
        None => Framing::UntilClose,
    }
}

/// 받은 바이트를 쌓아 두며 읽는 연결(머리 뒤에 이미 받은 바이트가 `buf`에 남는다).
pub(crate) struct Conn<S> {
    pub s: S,
    pub buf: Vec<u8>,
}

impl<S: AsyncRead + AsyncWrite + Unpin> Conn<S> {
    pub(crate) fn new(s: S) -> Self {
        Self { s, buf: Vec::new() }
    }

    async fn fill(&mut self) -> io::Result<usize> {
        let mut chunk = [0u8; 16 * 1024];
        let n = self.s.read(&mut chunk).await?;
        self.buf.extend_from_slice(&chunk[..n]);
        Ok(n)
    }

    /// 머리 하나(빈 줄까지). 남은 바이트는 `buf`에 둔다.
    pub(crate) async fn read_head(&mut self) -> Result<Head, HeadError> {
        loop {
            if let Some(end) = self.buf.windows(4).position(|w| w == b"\r\n\r\n") {
                if end + 4 > MAX_HEAD {
                    return Err(HeadError::TooLarge);
                }
                let raw: Vec<u8> = self.buf.drain(..end + 4).collect();
                return parse_head(&raw[..end]).ok_or(HeadError::Bad);
            }
            if self.buf.len() > MAX_HEAD {
                return Err(HeadError::TooLarge);
            }
            match self.fill().await {
                Ok(0) => return Err(if self.buf.is_empty() { HeadError::Closed } else { HeadError::Bad }),
                Ok(_) => {}
                Err(e) => return Err(HeadError::Io(e)),
            }
        }
    }

    /// 정확히 `n` 바이트를 `sink`로(없으면 버림).
    async fn take<W: AsyncWrite + Unpin>(&mut self, mut n: u64, sink: &mut Option<&mut W>) -> io::Result<()> {
        while n > 0 {
            if self.buf.is_empty() && self.fill().await? == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            let k = (self.buf.len() as u64).min(n) as usize;
            if let Some(w) = sink.as_mut() {
                w.write_all(&self.buf[..k]).await?;
            }
            self.buf.drain(..k);
            n -= k as u64;
        }
        Ok(())
    }

    /// CRLF 로 끝나는 줄(끝 포함)을 `sink`로 옮기고 줄 글(CRLF 없이)을 돌려준다.
    async fn line<W: AsyncWrite + Unpin>(&mut self, sink: &mut Option<&mut W>) -> io::Result<Vec<u8>> {
        loop {
            if let Some(i) = self.buf.windows(2).position(|w| w == b"\r\n") {
                let raw: Vec<u8> = self.buf.drain(..i + 2).collect();
                if let Some(w) = sink.as_mut() {
                    w.write_all(&raw).await?;
                }
                return Ok(raw[..i].to_vec());
            }
            if self.buf.len() > 8 * 1024 {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "chunk line too long"));
            }
            if self.fill().await? == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
        }
    }

    /// 본문을 틀대로 `sink`로 옮긴다(`None`이면 버린다).
    pub(crate) async fn body<W: AsyncWrite + Unpin>(&mut self, framing: Framing, mut sink: Option<&mut W>) -> io::Result<()> {
        match framing {
            Framing::None => Ok(()),
            Framing::Length(n) => self.take(n, &mut sink).await,
            Framing::Chunked => loop {
                let line = self.line(&mut sink).await?;
                let text = String::from_utf8_lossy(&line);
                let size = u64::from_str_radix(text.split(';').next().unwrap_or("").trim(), 16)
                    .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "bad chunk size"))?;
                if size == 0 {
                    // 꼬리 머리들 + 빈 줄
                    loop {
                        if self.line(&mut sink).await?.is_empty() {
                            return Ok(());
                        }
                    }
                }
                self.take(size, &mut sink).await?;
                let end = self.line(&mut sink).await?;
                if !end.is_empty() {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "bad chunk end"));
                }
            },
            Framing::UntilClose => {
                loop {
                    if !self.buf.is_empty() {
                        if let Some(w) = sink.as_mut() {
                            w.write_all(&self.buf).await?;
                        }
                        self.buf.clear();
                    }
                    if self.fill().await? == 0 {
                        return Ok(());
                    }
                }
            }
        }
    }
}

fn parse_head(raw: &[u8]) -> Option<Head> {
    let text = std::str::from_utf8(raw).ok()?;
    let mut lines = text.split("\r\n");
    let first = lines.next()?.trim().to_string();
    if first.is_empty() {
        return None;
    }
    let mut headers = Vec::new();
    for l in lines {
        if l.starts_with(' ') || l.starts_with('\t') {
            // 접힌 머리(obs-fold)는 받지 않는다(요청 밀반입 예방)
            return None;
        }
        let (k, v) = l.split_once(':')?;
        let k = k.trim();
        if k.is_empty() || k.contains(' ') {
            return None;
        }
        headers.push((k.to_string(), v.trim().to_string()));
    }
    Some(Head { first, headers })
}

/// `Proxy-Authenticate` 머리들 → (방식, 토큰(있으면)). 한 머리에 쉼표로 여러 방식이 있어도 나눈다
/// (Basic `realm="a, b"` 같은 따옴표 안 쉼표는 그 방식의 일부로 둔다).
pub(crate) fn challenges(head: &Head) -> Vec<(String, Option<String>)> {
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    for v in head.get_all("proxy-authenticate") {
        for part in split_challenges(v) {
            let mut it = part.split_whitespace();
            let Some(scheme) = it.next() else { continue };
            let rest = it.next().map(str::to_string);
            // 토큰은 `=`가 없거나 base64 끝 `=`만(Basic 의 realm="…" 은 토큰이 아니다)
            let token = rest.filter(|r| !r.trim_end_matches('=').contains('='));
            if !out.iter().any(|(s, t)| s.eq_ignore_ascii_case(scheme) && t == &token) {
                out.push((scheme.to_string(), token));
            }
        }
    }
    out
}

fn split_challenges(v: &str) -> Vec<String> {
    // 쉼표로 나누되 `방식 이름` 꼴(공백 없는 낱말 하나로 시작하고 `=`가 그 낱말에 없음)에서만 새 방식을 시작
    let mut parts: Vec<String> = Vec::new();
    let mut in_quote = false;
    let mut cur = String::new();
    for c in v.chars() {
        match c {
            '"' => {
                in_quote = !in_quote;
                cur.push(c);
            }
            ',' if !in_quote => {
                parts.push(std::mem::take(&mut cur));
            }
            _ => cur.push(c),
        }
    }
    parts.push(cur);
    let mut out: Vec<String> = Vec::new();
    for p in parts {
        let t = p.trim();
        if t.is_empty() {
            continue;
        }
        let first = t.split_whitespace().next().unwrap_or("");
        let is_new = !first.contains('=') || out.is_empty();
        if is_new {
            out.push(t.to_string());
        } else if let Some(last) = out.last_mut() {
            last.push_str(", ");
            last.push_str(t);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head(s: &str) -> Head {
        parse_head(s.as_bytes()).unwrap()
    }

    #[test]
    fn challenge_lists() {
        let h = head("HTTP/1.1 407 x\r\nProxy-Authenticate: Negotiate\r\nProxy-Authenticate: NTLM\r\nProxy-Authenticate: Basic realm=\"corp, main\"");
        let c = challenges(&h);
        let names: Vec<&str> = c.iter().map(|(s, _)| s.as_str()).collect();
        assert_eq!(names, ["Negotiate", "NTLM", "Basic"]);
        assert!(c.iter().all(|(_, t)| t.is_none()));
        let h = head("HTTP/1.1 407 x\r\nProxy-Authenticate: NTLM TlRMTVNTUAACAAAA==, Basic realm=x");
        let c = challenges(&h);
        assert_eq!(c[0], ("NTLM".into(), Some("TlRMTVNTUAACAAAA==".into())));
        assert_eq!(c[1].0, "Basic");
    }

    #[test]
    fn closing_and_framing() {
        assert!(head("HTTP/1.1 407 x\r\nConnection: close").closes());
        assert!(head("HTTP/1.0 407 x").closes());
        assert!(!head("HTTP/1.0 407 x\r\nProxy-Connection: Keep-Alive").closes());
        assert!(!head("HTTP/1.1 407 x").closes());
        assert_eq!(response_framing(&head("HTTP/1.1 200 x\r\nContent-Length: 5"), false, false), Framing::Length(5));
        assert_eq!(response_framing(&head("HTTP/1.1 200 x\r\nContent-Length: 5"), true, false), Framing::None);
        assert_eq!(response_framing(&head("HTTP/1.1 200 x\r\nTransfer-Encoding: chunked"), false, false), Framing::Chunked);
        assert_eq!(response_framing(&head("HTTP/1.1 200 x"), false, true), Framing::None);
        assert_eq!(response_framing(&head("HTTP/1.1 200 x"), false, false), Framing::UntilClose);
        assert!(parse_head(b"GET / HTTP/1.1\r\n folded: x").is_none());
    }

    #[tokio::test]
    async fn chunked_body_is_copied_exactly() {
        let (a, mut b) = tokio::io::duplex(4096);
        b.write_all(b"4\r\nabcd\r\n0\r\n\r\nNEXT").await.unwrap();
        drop(b);
        let mut c = Conn::new(a);
        let mut out = Vec::new();
        c.body(Framing::Chunked, Some(&mut out)).await.unwrap();
        assert_eq!(out, b"4\r\nabcd\r\n0\r\n\r\n");
        assert_eq!(c.buf, b"NEXT");
    }
}
