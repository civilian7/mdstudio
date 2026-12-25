//! SOCKS5 클라이언트(RFC 1928, 계정 인증 RFC 1929) — SSH 터널 첫 홉을 터널별 SOCKS5 프록시로 보낸다(docs/43 10.8, 2026-11-24).
//!
//! - 대상 이름은 **프록시가** 푼다(주소 종류 `DOMAINNAME` — `socks5h`와 같다). 이 PC 에서 이름을 풀지 않는다. IP 글이면 그 꼴로.
//! - 인증: 계정이 있으면 `[없음, 계정/암호]`를, 없으면 `[없음]`만 내민다. 서버가 고른 방식만 따른다.
//! - 오류·로그에는 프록시 `host:port`만 넣는다(계정·암호 없음).
//! - 앱 프록시 정책(`set_process_proxy`)과 상관없다 — HTTP(AI·REST)는 SOCKS 를 쓰지 않는다.

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// SOCKS5 연결 실패(글에 계정·암호 없음).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Socks5Error {
    /// 프록시 주소가 `host:port` 꼴이 아니다.
    Config(String),
    /// 프록시에 닿지 못했다(이름 풀기·TCP).
    Unreachable { proxy: String, detail: String },
    Timeout { proxy: String },
    /// 서버가 우리가 내민 인증 방식을 모두 거절(`0xFF`) — 계정이 필요하거나 GSSAPI 만 받는다.
    AuthRequired { proxy: String },
    /// 계정·암호가 틀렸다.
    AuthRejected { proxy: String },
    /// CONNECT 거절(RFC 1928 응답 코드).
    Refused { proxy: String, code: u8 },
    /// SOCKS5 가 아닌 응답 등.
    Protocol { proxy: String, detail: String },
}

impl Socks5Error {
    pub fn proxy(&self) -> &str {
        match self {
            Self::Config(_) => "-",
            Self::Unreachable { proxy, .. }
            | Self::Timeout { proxy }
            | Self::AuthRequired { proxy }
            | Self::AuthRejected { proxy }
            | Self::Refused { proxy, .. }
            | Self::Protocol { proxy, .. } => proxy,
        }
    }
}

/// RFC 1928 응답 코드의 뜻.
pub fn socks5_reply_text(code: u8) -> &'static str {
    match code {
        1 => "general SOCKS server failure",
        2 => "connection not allowed by ruleset",
        3 => "network unreachable",
        4 => "host unreachable",
        5 => "connection refused",
        6 => "TTL expired",
        7 => "command not supported",
        8 => "address type not supported",
        _ => "unknown reply",
    }
}

impl std::fmt::Display for Socks5Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Config(e) => write!(f, "SOCKS5 proxy address: {e}"),
            Self::Unreachable { proxy, detail } => write!(f, "cannot reach SOCKS5 proxy {proxy}: {detail}"),
            Self::Timeout { proxy } => write!(f, "SOCKS5 proxy {proxy} did not answer in time"),
            Self::AuthRequired { proxy } => write!(f, "SOCKS5 proxy {proxy} requires authentication"),
            Self::AuthRejected { proxy } => write!(f, "SOCKS5 proxy {proxy} rejected the user name or password"),
            Self::Refused { proxy, code } => write!(f, "SOCKS5 proxy {proxy} refused the connection ({})", socks5_reply_text(*code)),
            Self::Protocol { proxy, detail } => write!(f, "SOCKS5 proxy {proxy}: {detail}"),
        }
    }
}

impl std::error::Error for Socks5Error {}

/// `host:port`(IPv6 는 `[…]:port`) → (host, port). 스킴 `socks5://`·`socks5h://`는 떼어도 된다.
pub fn parse_socks5_address(text: &str) -> Result<(String, u16), Socks5Error> {
    let t = text.trim();
    let t = t.strip_prefix("socks5h://").or_else(|| t.strip_prefix("socks5://")).unwrap_or(t).trim_end_matches('/');
    let bad = || Socks5Error::Config(format!("'{t}' is not host:port"));
    let (host, port) = if let Some(rest) = t.strip_prefix('[') {
        let (h, p) = rest.split_once("]:").ok_or_else(bad)?;
        (h.to_string(), p)
    } else {
        let (h, p) = t.rsplit_once(':').ok_or_else(bad)?;
        if h.contains(':') {
            return Err(bad());
        }
        (h.to_string(), p)
    };
    let port: u16 = port.parse().ok().filter(|p| *p != 0).ok_or_else(bad)?;
    if host.is_empty() || host.contains(['@', '/', ' ']) {
        return Err(bad());
    }
    Ok((host, port))
}

/// SOCKS5 프록시(`proxy` = `host:port`)를 거쳐 `host:port`에 TCP 로 붙는다. `auth` = (계정, 암호). `timeout`은 전체.
pub async fn connect_socks5(proxy: &str, host: &str, port: u16, auth: Option<(&str, &str)>, timeout: Duration) -> Result<TcpStream, Socks5Error> {
    let (ph, pp) = parse_socks5_address(proxy)?;
    let shown = if ph.contains(':') { format!("[{ph}]:{pp}") } else { format!("{ph}:{pp}") };
    let label = shown.clone();
    match tokio::time::timeout(timeout, handshake(ph, pp, shown, host, port, auth)).await {
        Err(_) => Err(Socks5Error::Timeout { proxy: label }),
        Ok(r) => r,
    }
}

async fn handshake(ph: String, pp: u16, proxy: String, host: &str, port: u16, auth: Option<(&str, &str)>) -> Result<TcpStream, Socks5Error> {
    let unreach = |e: std::io::Error| Socks5Error::Unreachable { proxy: proxy.clone(), detail: e.to_string() };
    let proto = |d: &str| Socks5Error::Protocol { proxy: proxy.clone(), detail: d.to_string() };
    let mut s = TcpStream::connect((ph.as_str(), pp)).await.map_err(unreach)?;
    let _ = s.set_nodelay(true);
    // 인사: 방식 목록
    let methods: &[u8] = if auth.is_some() { &[0x00, 0x02] } else { &[0x00] };
    let mut hello = vec![0x05, methods.len() as u8];
    hello.extend_from_slice(methods);
    s.write_all(&hello).await.map_err(unreach)?;
    let mut pick = [0u8; 2];
    s.read_exact(&mut pick).await.map_err(|_| proto("closed during greeting (not a SOCKS5 proxy?)"))?;
    if pick[0] != 0x05 {
        return Err(proto("not a SOCKS5 proxy"));
    }
    match pick[1] {
        0x00 => {}
        0x02 => {
            let Some((user, pass)) = auth else { return Err(Socks5Error::AuthRequired { proxy }) };
            if user.len() > 255 || pass.len() > 255 {
                return Err(Socks5Error::Config("user name or password is longer than 255 bytes".into()));
            }
            let mut m = vec![0x01, user.len() as u8];
            m.extend_from_slice(user.as_bytes());
            m.push(pass.len() as u8);
            m.extend_from_slice(pass.as_bytes());
            s.write_all(&m).await.map_err(unreach)?;
            let mut r = [0u8; 2];
            s.read_exact(&mut r).await.map_err(|_| proto("closed during authentication"))?;
            if r[1] != 0x00 {
                return Err(Socks5Error::AuthRejected { proxy });
            }
        }
        _ => return Err(Socks5Error::AuthRequired { proxy }),
    }
    // CONNECT: IP 글이면 그 꼴, 아니면 이름(프록시가 푼다)
    let h = host.trim().trim_start_matches('[').trim_end_matches(']');
    let mut req = vec![0x05, 0x01, 0x00];
    match h.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(a)) => {
            req.push(0x01);
            req.extend_from_slice(&a.octets());
        }
        Ok(std::net::IpAddr::V6(a)) => {
            req.push(0x04);
            req.extend_from_slice(&a.octets());
        }
        Err(_) => {
            if h.is_empty() || h.len() > 255 {
                return Err(Socks5Error::Config(format!("target host '{h}'")));
            }
            req.push(0x03);
            req.push(h.len() as u8);
            req.extend_from_slice(h.as_bytes());
        }
    }
    req.extend_from_slice(&port.to_be_bytes());
    s.write_all(&req).await.map_err(unreach)?;
    let mut head = [0u8; 4];
    s.read_exact(&mut head).await.map_err(|_| proto("closed before the CONNECT reply"))?;
    if head[0] != 0x05 {
        return Err(proto("bad CONNECT reply"));
    }
    if head[1] != 0x00 {
        log::info!("SOCKS5 프록시 {proxy} 가 {h}:{port} 연결을 거절함({})", socks5_reply_text(head[1]));
        return Err(Socks5Error::Refused { proxy, code: head[1] });
    }
    // 묶인 주소(BND.ADDR·BND.PORT)는 읽고 버린다
    let skip = match head[3] {
        0x01 => 4,
        0x04 => 16,
        0x03 => {
            let mut n = [0u8; 1];
            s.read_exact(&mut n).await.map_err(|_| proto("short CONNECT reply"))?;
            n[0] as usize
        }
        _ => return Err(proto("bad address type in CONNECT reply")),
    };
    let mut rest = vec![0u8; skip + 2];
    s.read_exact(&mut rest).await.map_err(|_| proto("short CONNECT reply"))?;
    log::info!("SOCKS5 프록시 {proxy} 를 거쳐 {h}:{port} 에 연결함");
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    /// 가짜 SOCKS5 서버 하나(연결 하나): 인증 방식·계정을 확인하고, 받은 CONNECT 대상을 돌려준 뒤 `reply` 코드로 답한다.
    /// 성공이면 받은 바이트를 그대로 되돌린다(에코).
    async fn fake(need_auth: Option<(&'static str, &'static str)>, reply: u8) -> (String, tokio::task::JoinHandle<Option<(u8, Vec<u8>, u16)>>) {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let h = tokio::spawn(async move {
            let (mut s, _) = l.accept().await.ok()?;
            let mut v = [0u8; 2];
            s.read_exact(&mut v).await.ok()?;
            let mut m = vec![0u8; v[1] as usize];
            s.read_exact(&mut m).await.ok()?;
            match need_auth {
                None => s.write_all(&[5, 0]).await.ok()?,
                Some((u, p)) => {
                    if !m.contains(&2) {
                        s.write_all(&[5, 0xFF]).await.ok()?;
                        return None;
                    }
                    s.write_all(&[5, 2]).await.ok()?;
                    let mut b = [0u8; 2];
                    s.read_exact(&mut b).await.ok()?;
                    let mut user = vec![0u8; b[1] as usize];
                    s.read_exact(&mut user).await.ok()?;
                    let mut pl = [0u8; 1];
                    s.read_exact(&mut pl).await.ok()?;
                    let mut pass = vec![0u8; pl[0] as usize];
                    s.read_exact(&mut pass).await.ok()?;
                    let ok = user == u.as_bytes() && pass == p.as_bytes();
                    s.write_all(&[1, if ok { 0 } else { 1 }]).await.ok()?;
                    if !ok {
                        return None;
                    }
                }
            }
            let mut head = [0u8; 4];
            s.read_exact(&mut head).await.ok()?;
            let addr = match head[3] {
                1 => {
                    let mut a = vec![0u8; 4];
                    s.read_exact(&mut a).await.ok()?;
                    a
                }
                4 => {
                    let mut a = vec![0u8; 16];
                    s.read_exact(&mut a).await.ok()?;
                    a
                }
                _ => {
                    let mut n = [0u8; 1];
                    s.read_exact(&mut n).await.ok()?;
                    let mut a = vec![0u8; n[0] as usize];
                    s.read_exact(&mut a).await.ok()?;
                    a
                }
            };
            let mut p = [0u8; 2];
            s.read_exact(&mut p).await.ok()?;
            // 묶인 주소는 이름 꼴로(읽는 쪽이 건너뛰는지 본다)
            let mut r = vec![5, reply, 0, 3, 4];
            r.extend_from_slice(b"bind");
            r.extend_from_slice(&[0, 80]);
            s.write_all(&r).await.ok()?;
            if reply == 0 {
                let mut buf = [0u8; 5];
                if s.read_exact(&mut buf).await.is_ok() {
                    let _ = s.write_all(&buf).await;
                }
            }
            Some((head[3], addr, u16::from_be_bytes(p)))
        });
        (addr, h)
    }

    #[tokio::test]
    async fn connects_by_name_without_auth_and_echoes() {
        let (proxy, h) = fake(None, 0).await;
        let mut s = connect_socks5(&format!("socks5://{proxy}"), "bastion.corp.invalid", 22, None, Duration::from_secs(5)).await.unwrap();
        s.write_all(b"hello").await.unwrap();
        let mut b = [0u8; 5];
        s.read_exact(&mut b).await.unwrap();
        assert_eq!(&b, b"hello");
        let (kind, addr, port) = h.await.unwrap().unwrap();
        assert_eq!((kind, addr.as_slice(), port), (3, b"bastion.corp.invalid".as_slice(), 22), "이름은 프록시가 푼다");
    }

    #[tokio::test]
    async fn user_password_and_ip_targets() {
        let (proxy, h) = fake(Some(("alice", "s3cret")), 0).await;
        connect_socks5(&proxy, "10.0.0.5", 2222, Some(("alice", "s3cret")), Duration::from_secs(5)).await.unwrap();
        let (kind, addr, port) = h.await.unwrap().unwrap();
        assert_eq!((kind, addr, port), (1, vec![10, 0, 0, 5], 2222));
        let (proxy, h) = fake(None, 0).await;
        connect_socks5(&proxy, "[2001:db8::1]", 22, None, Duration::from_secs(5)).await.unwrap();
        assert_eq!(h.await.unwrap().unwrap().0, 4);
    }

    #[tokio::test]
    async fn auth_and_refusal_errors_hide_secrets() {
        let (proxy, _h) = fake(Some(("alice", "s3cret")), 0).await;
        let e = connect_socks5(&proxy, "h", 22, Some(("alice", "wrong-pw")), Duration::from_secs(5)).await.unwrap_err();
        assert!(matches!(e, Socks5Error::AuthRejected { .. }), "{e:?}");
        assert!(!e.to_string().contains("wrong-pw") && !format!("{e:?}").contains("alice"), "{e}");
        let (proxy, _h) = fake(Some(("alice", "s3cret")), 0).await;
        let e = connect_socks5(&proxy, "h", 22, None, Duration::from_secs(5)).await.unwrap_err();
        assert!(matches!(e, Socks5Error::AuthRequired { .. }), "{e:?}");
        let (proxy, _h) = fake(None, 5).await;
        let e = connect_socks5(&proxy, "h", 22, None, Duration::from_secs(5)).await.unwrap_err();
        assert_eq!(e, Socks5Error::Refused { proxy: proxy.clone(), code: 5 });
        assert!(e.to_string().contains("connection refused"));
    }

    #[tokio::test]
    async fn timeout_and_unreachable() {
        // 받기만 하고 답하지 않는 서버
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let _keep = tokio::spawn(async move {
            let (_s, _) = l.accept().await.unwrap();
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        let e = connect_socks5(&addr, "h", 22, None, Duration::from_millis(300)).await.unwrap_err();
        assert!(matches!(e, Socks5Error::Timeout { .. }), "{e:?}");
        // 닫힌 포트
        let free = TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().to_string();
        // (Windows 는 닫힌 포트 거절까지 SYN 을 몇 번 다시 보내 2초쯤 걸린다)
        let e = connect_socks5(&free, "h", 22, None, Duration::from_secs(10)).await.unwrap_err();
        assert!(matches!(e, Socks5Error::Unreachable { .. }), "{e:?}");
    }

    #[test]
    fn addresses() {
        assert_eq!(parse_socks5_address("socks5://proxy.corp:1080").unwrap(), ("proxy.corp".into(), 1080));
        assert_eq!(parse_socks5_address("127.0.0.1:9050/").unwrap(), ("127.0.0.1".into(), 9050));
        assert_eq!(parse_socks5_address("[::1]:1080").unwrap(), ("::1".into(), 1080));
        for bad in ["", "proxy", "proxy:0", "proxy:x", "u:p@proxy:1080", "::1:1080", "socks5://"] {
            assert!(parse_socks5_address(bad).is_err(), "{bad}");
        }
    }
}
