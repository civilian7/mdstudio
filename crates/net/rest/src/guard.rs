//! 네트워크 허용 목록과 SSRF 차단(docs/27 'REST 호출').
//!
//! - 허용 목록에 있는 호스트만 부른다. 항목: `api.example.com`, `*.example.com`(하위 도메인만, 공개 접미사 거부),
//!   `host:8443`(그 포트만), `http://intranet`(평문 허용), IP 그대로(`10.0.0.5`, `[::1]:8080`).
//! - HTTPS 가 기본이다. 평문 `http`는 루프백(`127.0.0.1`·`::1`·`localhost`)과 `http://`로 적은 항목만.
//! - 주소 검사: DNS 결과까지 본다(리졸버가 걸러 연결에 쓰므로 DNS 리바인딩 틈이 없다).
//!   공개 주소는 늘 된다. 루프백·사설(RFC 1918·CGNAT·ULA)은 그 호스트를 **내부로 명시**했을 때만,
//!   링크 로컬(169.254.0.0/16, fe80::/10, 클라우드 메타데이터)은 **IP 그대로 적은 항목**만, 0.0.0.0·멀티캐스트·예약은 늘 거부.
//! - **공개 주소만 항목**([`HostRule::public_only`]·[`NetGuard::parse_public`]): 문서·클립보드·AI 가 준 주소로 만든 규칙.
//!   IP 를 그대로 적었어도, 이름이 `localhost` 여도 공개 주소만 된다(사람이 설정에 적은 항목의 명시 허용과 다르다).

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use url::{Host, Url};

/// 주소 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddrClass {
    Public,
    Loopback,
    /// RFC 1918, CGNAT(100.64/10), 벤치마크(198.18/15), IETF(192.0.0/24), ULA(fc00::/7), site-local.
    Private,
    /// 169.254/16, fe80::/10, AWS IPv6 메타데이터(fd00:ec2::254).
    LinkLocal,
    /// 0.0.0.0/8, 브로드캐스트, 멀티캐스트, 240/4, `::`.
    Forbidden,
}

/// 주소를 나눈다(IPv4 대응·호환 IPv6, NAT64, 6to4, Teredo 는 안의 IPv4 로 본다).
pub fn classify(ip: IpAddr) -> AddrClass {
    match ip {
        IpAddr::V4(v4) => classify_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return classify_v4(v4);
            }
            let s = v6.segments();
            let v4 = |hi: u16, lo: u16| Ipv4Addr::new((hi >> 8) as u8, hi as u8, (lo >> 8) as u8, lo as u8);
            // NAT64 잘 알려진 접두사 64:ff9b::/96
            if s[0] == 0x64 && s[1] == 0xff9b && s[2..6].iter().all(|x| *x == 0) {
                return classify_v4(v4(s[6], s[7]));
            }
            // IPv4 호환(폐지된 ::a.b.c.d — `::7f00:1` 은 127.0.0.1). `::`·`::1` 은 아래에서
            if s[..6].iter().all(|x| *x == 0) && (s[6] != 0 || s[7] > 1) {
                return classify_v4(v4(s[6], s[7]));
            }
            // 6to4 2002:AABB:CCDD::/16 — 안의 IPv4
            if s[0] == 0x2002 {
                return classify_v4(v4(s[1], s[2]));
            }
            // Teredo 2001:0::/32 — 서버 IPv4(32~63비트)와 뒤집어 넣은 클라이언트 IPv4(마지막 32비트) 중 더 막힌 쪽
            if s[0] == 0x2001 && s[1] == 0 {
                return stricter(classify_v4(v4(s[2], s[3])), classify_v4(v4(!s[6], !s[7])));
            }
            if v6.is_unspecified() || v6.is_multicast() {
                AddrClass::Forbidden
            } else if v6.is_loopback() {
                AddrClass::Loopback
            } else if v6 == Ipv6Addr::new(0xfd00, 0xec2, 0, 0, 0, 0, 0, 0x254) || (s[0] & 0xffc0) == 0xfe80 {
                AddrClass::LinkLocal
            } else if (s[0] & 0xfe00) == 0xfc00 || (s[0] & 0xffc0) == 0xfec0 {
                AddrClass::Private
            } else {
                AddrClass::Public
            }
        }
    }
}

/// 둘 중 더 막힌 쪽(금지 > 링크 로컬 > 루프백 > 사설 > 공개).
fn stricter(a: AddrClass, b: AddrClass) -> AddrClass {
    let rank = |c: AddrClass| match c {
        AddrClass::Public => 0,
        AddrClass::Private => 1,
        AddrClass::Loopback => 2,
        AddrClass::LinkLocal => 3,
        AddrClass::Forbidden => 4,
    };
    if rank(a) >= rank(b) { a } else { b }
}

fn classify_v4(ip: Ipv4Addr) -> AddrClass {
    let [a, b, c, _] = ip.octets();
    if a == 0 || ip.is_broadcast() || ip.is_multicast() || a >= 240 {
        AddrClass::Forbidden
    } else if a == 127 {
        AddrClass::Loopback
    } else if a == 169 && b == 254 {
        AddrClass::LinkLocal
    } else if a == 10
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && b == 168)
        || (a == 100 && (64..=127).contains(&b))
        || (a == 198 && (b == 18 || b == 19))
        || (a == 192 && b == 0 && c == 0)
    {
        AddrClass::Private
    } else {
        AddrClass::Public
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Pattern {
    /// 도메인 이름 그대로(소문자, IDN 은 punycode).
    Exact(String),
    /// `*.example.com` → `.example.com`(하위 도메인만).
    Suffix(String),
    Ip(IpAddr),
    /// 어느 공개 호스트든(`*`). [`HostRule::any_public`]으로만 만든다 — `parse("*")`는 여전히 거절(실수로 넓히지 않게).
    AnyPublic,
}

/// 허용 목록 항목 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostRule {
    pattern: Pattern,
    port: Option<u16>,
    plain_http: bool,
    internal: bool,
    /// 공개 주소만(IP 그대로·`localhost` 여도). [`HostRule::public_only`].
    public_only: bool,
}

/// 와일드카드로 쓸 수 없는 흔한 공개 접미사(작은 목록. 2단 접미사는 앞 꼬리표 ≥ 2개로 막는다).
const PUBLIC_SUFFIXES: [&str; 16] = [
    "co.kr", "or.kr", "go.kr", "ac.kr", "ne.kr", "re.kr", "pe.kr", "co.jp", "ne.jp", "or.jp", "co.uk", "org.uk", "com.cn",
    "com.au", "com.br", "github.io",
];

impl HostRule {
    /// 항목을 읽는다. `internal` = 이 호스트의 루프백·사설 주소를 허용(명시 허용).
    pub fn parse(entry: &str, internal: bool) -> Result<Self, String> {
        let raw = entry.trim();
        let bad = |why: &str| format!("'{raw}': {why}");
        let (rest, plain_http) = if let Some(r) = strip_prefix_ci(raw, "https://") {
            (r, false)
        } else if let Some(r) = strip_prefix_ci(raw, "http://") {
            (r, true)
        } else if raw.contains("://") {
            return Err(bad("only http:// or https:// can be written"));
        } else {
            (raw, false)
        };
        let rest = rest.strip_suffix('/').unwrap_or(rest);
        if rest.is_empty() {
            return Err(bad("empty host"));
        }
        if rest.contains(['/', '@', '?', '#', ' ']) {
            return Err(bad("write a host only (no path, user or query)"));
        }
        // 맨 IPv6(괄호 없음)
        if let Ok(ip) = rest.parse::<Ipv6Addr>() {
            return Ok(Self { pattern: Pattern::Ip(IpAddr::V6(ip)), port: None, plain_http, internal, public_only: false });
        }
        let (host, port) = split_port(rest).map_err(|e| bad(&e))?;
        if let Some(suffix) = host.strip_prefix("*.") {
            if suffix.contains('*') {
                return Err(bad("only one leading '*.' is allowed"));
            }
            let parsed = Host::parse(suffix).map_err(|e| bad(&e.to_string()))?;
            let Host::Domain(d) = parsed else { return Err(bad("a wildcard needs a domain name")) };
            let d = d.trim_end_matches('.').to_ascii_lowercase();
            if d.split('.').filter(|l| !l.is_empty()).count() < 2 || PUBLIC_SUFFIXES.contains(&d.as_str()) {
                return Err(bad("the wildcard is too broad (use *.company.com, not *.com or *.co.kr)"));
            }
            return Ok(Self { pattern: Pattern::Suffix(format!(".{d}")), port, plain_http, internal, public_only: false });
        }
        if host.contains('*') {
            return Err(bad("'*' is only allowed as a leading '*.'"));
        }
        let pattern = match Host::parse(host).map_err(|e| bad(&e.to_string()))? {
            Host::Domain(d) => Pattern::Exact(d.trim_end_matches('.').to_ascii_lowercase()),
            Host::Ipv4(ip) => Pattern::Ip(IpAddr::V4(ip)),
            Host::Ipv6(ip) => Pattern::Ip(IpAddr::V6(ip)),
        };
        Ok(Self { pattern, port, plain_http, internal, public_only: false })
    }

    /// 이 항목을 공개 주소만으로 좁힌다 — 문서·클립보드·AI 처럼 사람이 직접 적지 않은 주소로 규칙을 만들 때.
    /// IP 를 그대로 적은 항목도 사설·루프백·링크 로컬이면 거절하고, `localhost` 의 루프백 예외·내부 허용(`internal`)도 끈다.
    pub fn public_only(mut self) -> Self {
        self.public_only = true;
        self.internal = false;
        self
    }

    /// 어느 공개 호스트든 허용하는 항목(MDStudio 확장 매니페스트 `network: ["*"]`). 공개 주소만(루프백·사설·링크 로컬 거절,
    /// DNS 결과도 검사), 평문 http 도 허용(공개 주소 링크 검사 등). 호출하는 쪽이 사람의 허락을 받은 뒤에만 쓴다.
    pub fn any_public() -> Self {
        Self { pattern: Pattern::AnyPublic, port: None, plain_http: true, internal: false, public_only: true }
    }

    fn matches_name(&self, name: &str) -> bool {
        match &self.pattern {
            Pattern::Exact(d) => d == name,
            Pattern::Suffix(s) => name.len() > s.len() && name.ends_with(s.as_str()),
            Pattern::Ip(_) => false,
            Pattern::AnyPublic => !name.is_empty(),
        }
    }

    fn port_ok(&self, port: u16) -> bool {
        self.port.is_none_or(|p| p == port)
    }

    fn is_localhost(&self) -> bool {
        !self.public_only && matches!(&self.pattern, Pattern::Exact(d) if d == "localhost")
    }

    /// 사람이 읽는 꼴(확인 대화상자·감사).
    pub fn display(&self) -> String {
        let host = match &self.pattern {
            Pattern::Exact(d) => d.clone(),
            Pattern::Suffix(s) => format!("*{s}"),
            Pattern::Ip(IpAddr::V6(ip)) => format!("[{ip}]"),
            Pattern::Ip(ip) => ip.to_string(),
            Pattern::AnyPublic => "*".to_string(),
        };
        let mut s = if self.plain_http && self.pattern != Pattern::AnyPublic { format!("http://{host}") } else { host };
        if let Some(p) = self.port {
            s.push_str(&format!(":{p}"));
        }
        if self.internal {
            s.push_str(" (internal)");
        }
        s
    }
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    // `get`: 한글 등 여러 바이트 문자 가운데를 자르면 패닉이므로 경계가 아니면 아닌 것으로 본다
    s.get(..prefix.len()).is_some_and(|h| h.eq_ignore_ascii_case(prefix)).then(|| &s[prefix.len()..])
}

fn split_port(s: &str) -> Result<(&str, Option<u16>), String> {
    if let Some(inner) = s.strip_prefix('[') {
        let end = inner.find(']').ok_or("unclosed '['")?;
        let host = &s[..end + 2];
        let tail = &inner[end + 1..];
        return match tail.strip_prefix(':') {
            Some(p) => Ok((host, Some(p.parse().map_err(|_| "bad port")?))),
            None if tail.is_empty() => Ok((host, None)),
            None => Err("bad text after ']'".into()),
        };
    }
    match s.rsplit_once(':') {
        Some((h, p)) => Ok((h, Some(p.parse().map_err(|_| "bad port")?))),
        None => Ok((s, None)),
    }
}

/// 허용 목록 검사가 거절한 까닭.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// 허용 목록이 비었다(네트워크를 허용하지 않은 실행).
    NoNetwork,
    HostNotAllowed { host: String },
    /// 평문 http 는 루프백과 `http://`로 적은 항목만.
    PlainHttp { host: String },
    Scheme(String),
    /// URL 에 `user:password@`가 있다.
    Credentials,
    /// 이 호스트에 허용하지 않은 주소(내부·링크 로컬·금지).
    InternalAddress { host: String, ip: IpAddr, class: AddrClass },
    TooManyRedirects(usize),
    /// 프록시를 거칠 요청인데 이 PC 에서 이름을 풀지 못했다(대상 주소를 검사할 수 없어 보내지 않는다).
    ProxyLookup { host: String },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::NoNetwork => write!(f, "network access is not allowed in this run"),
            Refusal::HostNotAllowed { host } => write!(f, "host '{host}' is not in the allow list"),
            Refusal::PlainHttp { host } => write!(f, "plain http to '{host}' is not allowed (use https)"),
            Refusal::Scheme(s) => write!(f, "scheme '{s}' is not allowed"),
            Refusal::Credentials => write!(f, "user name or password in the URL is not allowed"),
            Refusal::InternalAddress { host, ip, class } => write!(f, "'{host}' resolves to a {class:?} address {ip}, which is blocked"),
            Refusal::TooManyRedirects(n) => write!(f, "more than {n} redirects"),
            Refusal::ProxyLookup { host } => {
                write!(f, "'{host}' cannot be resolved on this computer, so its address cannot be checked before sending it through the proxy")
            }
        }
    }
}

impl std::error::Error for Refusal {}

/// 허용 목록.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetGuard {
    rules: Vec<HostRule>,
}

impl NetGuard {
    pub fn new(rules: Vec<HostRule>) -> Self {
        Self { rules }
    }

    /// `hosts`(공개 주소만) + `internal`(루프백·사설도 허용) 항목을 읽는다.
    pub fn parse<S: AsRef<str>>(hosts: &[S], internal: &[S]) -> Result<Self, String> {
        let mut rules = Vec::new();
        for h in hosts {
            rules.push(HostRule::parse(h.as_ref(), false)?);
        }
        for h in internal {
            rules.push(HostRule::parse(h.as_ref(), true)?);
        }
        Ok(Self { rules })
    }

    /// 문서·클립보드·AI 가 준 주소의 항목(`hosts`)을 **공개 주소만**([`HostRule::public_only`])으로 읽는다.
    pub fn parse_public<S: AsRef<str>>(hosts: &[S]) -> Result<Self, String> {
        let mut rules = Vec::new();
        for h in hosts {
            rules.push(HostRule::parse(h.as_ref(), false)?.public_only());
        }
        Ok(Self { rules })
    }

    pub fn rules(&self) -> &[HostRule] {
        &self.rules
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// 요청(과 리다이렉트 한 걸음) URL 검사: 스킴·자격 증명·호스트·평문·IP 그대로의 주소 종류.
    pub fn check_url(&self, url: &Url) -> Result<(), Refusal> {
        if self.rules.is_empty() {
            return Err(Refusal::NoNetwork);
        }
        let scheme = url.scheme();
        if scheme != "https" && scheme != "http" {
            return Err(Refusal::Scheme(scheme.to_string()));
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(Refusal::Credentials);
        }
        let port = url.port_or_known_default().unwrap_or(443);
        let host = url.host().ok_or_else(|| Refusal::HostNotAllowed { host: String::new() })?;
        let shown = url.host_str().unwrap_or("").to_string();
        let plain = scheme == "http";
        match host {
            Host::Domain(d) => {
                let name = d.trim_end_matches('.').to_ascii_lowercase();
                let rules: Vec<&HostRule> = self.rules.iter().filter(|r| r.matches_name(&name) && r.port_ok(port)).collect();
                if rules.is_empty() {
                    return Err(Refusal::HostNotAllowed { host: shown });
                }
                if plain && !rules.iter().any(|r| r.plain_http || r.is_localhost()) {
                    return Err(Refusal::PlainHttp { host: shown });
                }
                Ok(())
            }
            Host::Ipv4(_) | Host::Ipv6(_) => {
                let ip = match host {
                    Host::Ipv4(v) => IpAddr::V4(v),
                    Host::Ipv6(v) => IpAddr::V6(v),
                    Host::Domain(_) => unreachable!(),
                };
                let class = classify(ip);
                let rule = self
                    .rules
                    .iter()
                    .find(|r| (r.pattern == Pattern::Ip(ip) || (r.pattern == Pattern::AnyPublic && class == AddrClass::Public)) && r.port_ok(port))
                    .ok_or_else(|| Refusal::HostNotAllowed { host: shown.clone() })?;
                if class == AddrClass::Forbidden || (rule.public_only && class != AddrClass::Public) {
                    return Err(Refusal::InternalAddress { host: shown, ip, class });
                }
                if plain && !rule.plain_http && class != AddrClass::Loopback {
                    return Err(Refusal::PlainHttp { host: shown });
                }
                Ok(())
            }
        }
    }

    /// DNS 결과 주소 하나를 이 이름에 쓸 수 있는가(리졸버가 부른다).
    pub fn check_resolved(&self, name: &str, ip: IpAddr) -> Result<(), Refusal> {
        let name = name.trim_end_matches('.').to_ascii_lowercase();
        let rules: Vec<&HostRule> = self.rules.iter().filter(|r| r.matches_name(&name)).collect();
        if rules.is_empty() {
            return Err(Refusal::HostNotAllowed { host: name });
        }
        let class = classify(ip);
        let ok = match class {
            AddrClass::Public => true,
            // 공개 주소만 항목은 아래 두 갈래에서 `internal`·`is_localhost` 가 꺼져 있다
            AddrClass::Loopback => rules.iter().any(|r| r.internal || r.is_localhost()),
            AddrClass::Private => rules.iter().any(|r| r.internal),
            AddrClass::LinkLocal | AddrClass::Forbidden => false,
        };
        if ok { Ok(()) } else { Err(Refusal::InternalAddress { host: name, ip, class }) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(hosts: &[&str], internal: &[&str]) -> NetGuard {
        NetGuard::parse(hosts, internal).unwrap()
    }

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn korean_entry_does_not_panic() {
        // 스크립트의 `// @allow net 가나다`: 스킴 길이 자리가 문자 가운데여도 패닉하지 않는다
        for s in ["가나다", "가나다라", "가나다라마바", "http:/가나다", "https:/가나다라"] {
            let _ = HostRule::parse(s, false);
            assert_eq!(strip_prefix_ci(s, "https://"), None, "{s}");
            assert_eq!(strip_prefix_ci(s, "http://"), None, "{s}");
        }
        assert_eq!(strip_prefix_ci("HTTPS://예시.한국", "https://"), Some("예시.한국"));
        assert!(HostRule::parse("https://예시.한국", false).is_ok());
    }

    #[test]
    fn classify_addresses() {
        let c = |s: &str| classify(s.parse().unwrap());
        assert_eq!(c("8.8.8.8"), AddrClass::Public);
        assert_eq!(c("127.0.0.1"), AddrClass::Loopback);
        assert_eq!(c("10.1.2.3"), AddrClass::Private);
        assert_eq!(c("172.20.0.1"), AddrClass::Private);
        assert_eq!(c("172.32.0.1"), AddrClass::Public);
        assert_eq!(c("192.168.0.1"), AddrClass::Private);
        assert_eq!(c("100.100.100.200"), AddrClass::Private);
        assert_eq!(c("169.254.169.254"), AddrClass::LinkLocal);
        assert_eq!(c("0.0.0.0"), AddrClass::Forbidden);
        assert_eq!(c("224.0.0.1"), AddrClass::Forbidden);
        assert_eq!(c("::1"), AddrClass::Loopback);
        assert_eq!(c("fe80::1"), AddrClass::LinkLocal);
        assert_eq!(c("fd00:ec2::254"), AddrClass::LinkLocal);
        assert_eq!(c("fd12::1"), AddrClass::Private);
        assert_eq!(c("::ffff:169.254.169.254"), AddrClass::LinkLocal);
        assert_eq!(c("64:ff9b::a9fe:a9fe"), AddrClass::LinkLocal);
        assert_eq!(c("2606:4700::1111"), AddrClass::Public);
    }

    #[test]
    fn any_public_allows_public_only() {
        let g = NetGuard::new(vec![HostRule::any_public()]);
        assert!(g.check_url(&url("https://example.com/a")).is_ok());
        assert!(g.check_url(&url("http://example.com/a")).is_ok());
        assert!(g.check_url(&url("http://8.8.8.8/")).is_ok());
        assert!(g.check_url(&url("http://127.0.0.1/")).is_err());
        assert!(g.check_url(&url("http://192.168.0.1/")).is_err());
        assert!(g.check_url(&url("https://u:p@example.com/")).is_err());
        assert!(g.check_resolved("example.com", "93.184.216.34".parse().unwrap()).is_ok());
        assert!(g.check_resolved("evil.example", "127.0.0.1".parse().unwrap()).is_err());
        assert!(g.check_resolved("evil.example", "10.0.0.1".parse().unwrap()).is_err());
        assert!(g.check_resolved("evil.example", "169.254.169.254".parse().unwrap()).is_err());
        assert_eq!(HostRule::any_public().display(), "*");
    }

    /// docs/93 M4: 문서에서 온 주소의 규칙은 IP 를 그대로 적었어도 공개 주소만.
    #[test]
    fn public_only_rules_refuse_internal_literals() {
        let hosts = ["http://127.0.0.1", "http://10.0.0.5:8080", "http://[::1]", "http://169.254.169.254", "http://localhost", "http://8.8.8.8", "example.com"];
        let pg = NetGuard::parse_public(&hosts).unwrap();
        for bad in [
            "http://127.0.0.1/",
            "http://10.0.0.5:8080/",
            "http://[::1]/",
            "http://169.254.169.254/latest",
        ] {
            assert!(matches!(pg.check_url(&url(bad)), Err(Refusal::InternalAddress { .. })), "{bad}");
        }
        assert_eq!(pg.check_url(&url("http://8.8.8.8/")), Ok(()));
        assert_eq!(pg.check_url(&url("https://example.com/")), Ok(()));
        // 이름 localhost·공개 이름의 내부 DNS 결과도
        assert!(pg.check_resolved("localhost", "127.0.0.1".parse().unwrap()).is_err());
        assert!(pg.check_resolved("example.com", "192.168.0.1".parse().unwrap()).is_err());
        assert_eq!(pg.check_resolved("example.com", "93.184.216.34".parse().unwrap()), Ok(()));
        // IPv6 안에 숨긴 내부 IPv4
        for (bad, class) in [
            ("http://[::7f00:1]/", AddrClass::Loopback),
            ("http://[::ffff:10.0.0.1]/", AddrClass::Private),
            ("http://[2002:c0a8:0101::1]/", AddrClass::Private),
            ("http://[2001:0:4136:e378:8000:63bf:80ff:fffe]/", AddrClass::Loopback),
            ("http://[fd00::1]/", AddrClass::Private),
            ("http://[fe80::1]/", AddrClass::LinkLocal),
        ] {
            let host = url(bad).host_str().unwrap().trim_matches(['[', ']']).to_string();
            let g = NetGuard::parse_public(&[format!("http://[{host}]")]).unwrap();
            assert!(matches!(g.check_url(&url(bad)), Err(Refusal::InternalAddress { class: c, .. }) if c == class), "{bad} {:?}", g.check_url(&url(bad)));
        }
        // 사람이 설정에 적은 항목(명시 허용)은 그대로
        let explicit = g(&["10.0.0.5:8080", "http://127.0.0.1"], &[]);
        assert_eq!(explicit.check_url(&url("https://10.0.0.5:8080/")), Ok(()));
        assert_eq!(explicit.check_url(&url("http://127.0.0.1/")), Ok(()));
    }

    #[test]
    fn embedded_ipv4_in_ipv6_is_classified() {
        let c = |s: &str| classify(s.parse().unwrap());
        assert_eq!(c("::7f00:1"), AddrClass::Loopback);
        assert_eq!(c("::a00:1"), AddrClass::Private);
        assert_eq!(c("::808:808"), AddrClass::Public);
        assert_eq!(c("2002:7f00:1::"), AddrClass::Loopback);
        assert_eq!(c("2002:0808:0808::1"), AddrClass::Public);
        // Teredo: 서버 65.54.227.120, 클라이언트 !(80ff:fffe) = 127.0.0.1
        assert_eq!(c("2001:0:4136:e378:8000:63bf:80ff:fffe"), AddrClass::Loopback);
        assert_eq!(c("2001:0:4136:e378:8000:63bf:3fff:fdd2"), AddrClass::Public);
        assert_eq!(c("::"), AddrClass::Forbidden);
        assert_eq!(c("::1"), AddrClass::Loopback);
    }

    #[test]
    fn rules_parse_and_reject_broad_wildcards() {
        assert!(HostRule::parse("*.example.com", false).is_ok());
        for bad in ["*", "*.com", "*.co.kr", "a.*.com", "ftp://x.com", "x.com/path", "u:p@x.com", "x.com:99999", ""] {
            assert!(HostRule::parse(bad, false).is_err(), "{bad}");
        }
        assert_eq!(HostRule::parse("HTTP://Intra.Local:8080/", false).unwrap().display(), "http://intra.local:8080");
        assert_eq!(HostRule::parse("[::1]:8080", false).unwrap().display(), "[::1]:8080");
        assert_eq!(HostRule::parse("::1", true).unwrap().display(), "[::1] (internal)");
        assert_eq!(HostRule::parse("한국.kr", false).unwrap().display(), "xn--3e0b707e.kr");
    }

    #[test]
    fn urls_against_the_list() {
        let guard = g(&["api.example.com", "*.corp.example", "127.0.0.1", "http://legacy.example:8080", "169.254.169.254", "localhost"], &[]);
        assert_eq!(guard.check_url(&url("https://api.example.com/v1?x=1")), Ok(()));
        assert_eq!(guard.check_url(&url("https://API.Example.com./v1")), Ok(()));
        assert!(matches!(guard.check_url(&url("https://evil.example.com/")), Err(Refusal::HostNotAllowed { .. })));
        assert_eq!(guard.check_url(&url("https://a.b.corp.example/")), Ok(()));
        assert!(guard.check_url(&url("https://corp.example/")).is_err(), "wildcard does not match the apex");
        assert!(matches!(guard.check_url(&url("http://api.example.com/")), Err(Refusal::PlainHttp { .. })));
        assert_eq!(guard.check_url(&url("http://legacy.example:8080/")), Ok(()));
        assert!(guard.check_url(&url("http://legacy.example:9090/")).is_err());
        assert_eq!(guard.check_url(&url("http://127.0.0.1:5000/")), Ok(()));
        assert_eq!(guard.check_url(&url("http://localhost:5000/")), Ok(()));
        assert!(matches!(guard.check_url(&url("http://127.0.0.2/")), Err(Refusal::HostNotAllowed { .. })));
        assert!(matches!(guard.check_url(&url("http://169.254.169.254/latest")), Err(Refusal::PlainHttp { .. })));
        assert_eq!(guard.check_url(&url("https://169.254.169.254/latest")), Ok(()), "IP written as is = explicit");
        assert!(matches!(guard.check_url(&url("https://u:p@api.example.com/")), Err(Refusal::Credentials)));
        assert!(matches!(guard.check_url(&url("file:///etc/passwd")), Err(Refusal::Scheme(_))));
        assert_eq!(NetGuard::default().check_url(&url("https://api.example.com/")), Err(Refusal::NoNetwork));
    }

    #[test]
    fn resolved_addresses() {
        let guard = g(&["api.example.com", "localhost"], &["erp.corp.local"]);
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        assert_eq!(guard.check_resolved("api.example.com", ip("93.184.216.34")), Ok(()));
        // DNS 가 공개 이름에 내부 주소를 주면(리바인딩·SSRF) 막는다
        for bad in ["127.0.0.1", "10.0.0.1", "169.254.169.254", "0.0.0.0", "::1"] {
            assert!(guard.check_resolved("api.example.com", ip(bad)).is_err(), "{bad}");
        }
        assert_eq!(guard.check_resolved("localhost", ip("127.0.0.1")), Ok(()));
        assert!(guard.check_resolved("localhost", ip("10.0.0.1")).is_err());
        assert_eq!(guard.check_resolved("erp.corp.local", ip("10.0.0.1")), Ok(()));
        assert!(guard.check_resolved("erp.corp.local", ip("169.254.169.254")).is_err(), "link-local only as a literal IP");
        assert!(guard.check_resolved("other.example", ip("93.184.216.34")).is_err());
    }
}
