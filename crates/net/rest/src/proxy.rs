//! 프록시(원본 LumiMD 설정 「네트워크 > 프록시」: Windows 설정 따르기·사용 안 함·직접 지정, 우회 목록, 계정).
//!
//! **프록시를 켜도 SSRF 주소 검사가 빠지지 않게** 하는 설계:
//! - 프록시를 거치면 대상 이름은 프록시가 푼다(우리 리졸버가 불리지 않는다). 그래서 프록시로 보낼 요청은 보내기 **전에**
//!   이 PC 에서 이름을 풀어 모든 주소를 [`NetGuard::check_resolved`](crate::NetGuard::check_resolved)로 본다
//!   ([`RestClient`](crate::RestClient) 의 사전 검사). 하나라도 막히면 보내지 않고, 이 PC 에서 이름을 못 풀면
//!   [`Refusal::ProxyLookup`](crate::Refusal::ProxyLookup)으로 거절한다(프록시만 아는 이름은 검사할 수 없으므로).
//! - 리다이렉트도 걸음마다 같은 사전 검사를 하려고, 프록시가 켜진 클라이언트는 reqwest 의 자동 리다이렉트를 멈추고
//!   직접 따라간다(허용 목록 검사 + 사전 검사).
//! - 프록시 주소 자체는 사람이 정한 것이라 리졸버가 그 이름에 한해 루프백·사설 주소를 허락한다(링크 로컬·금지 주소는 여전히 거절).
//! - 루프백(`localhost`·`127.0.0.0/8`·`::1`)은 늘 프록시 없이 간다.
//!
//! 남는 틈(정직하게): 이 PC 의 DNS 답과 프록시의 DNS 답이 다를 수 있다(사내 분할 DNS·검사와 연결 사이의 리바인딩). 이 틈은
//! 프록시를 쓰는 한 클라이언트 쪽에서 닫을 수 없다 — 프록시가 사설 대상을 막는 것이 마지막 방어다.
//! 「Windows 설정 따르기」는 레지스트리의 고정 프록시(`ProxyServer`·`ProxyOverride`)와 환경 변수를 읽는다(hyper-util
//! `Matcher::from_system`). Windows 에서 「자동으로 설정 검색」(WPAD)이나 「설치 스크립트 사용」(PAC)이 켜져 있으면 URL 마다
//! WinHTTP 로 프록시를 **해석만** 하고(`winhttp.rs`, 결과 5분 캐시·실패하면 5분 동안 고정 프록시로 대신) 전송은 reqwest 가 한다.
//! PAC 주소를 직접 적는 [`ProxyMode::Pac`]도 같은 길이다. PAC 가 고른 프록시 이름도 리졸버가 사설 주소를 허락한다.
//! 프록시 서버의 Windows 통합 인증(NTLM·Kerberos 협상)은 reqwest 가 못 한다 — 그래서 [`crate::set_integrated_auth`]가 켜져 있으면
//! (Windows) [`ProxyPlan::route`]가 사내 프록시 대신 앱 안 로컬 인증 중계기(`relay/`) 주소를 돌려주고, 중계기가 SSPI 로 협상한다.
//! 꺼져 있으면 407 을 받을 때 [`PROXY_AUTH_REQUIRED`] 글로 알린다. 계정이 필요하면 계정·암호를 넣는다(Basic 인증, 어느 방식이든
//! 고른 프록시에 붙는다 — 중계기를 거치면 중계기가 붙인다).
//!
//! `https://` 프록시(프록시 서버 자체와 TLS): 주소에 `https://`를 적거나(포트 생략 = 443), OS 환경 변수 `HTTPS_PROXY=https://…`,
//! 레지스트리 체계별 값 `https=https://h:p`, PAC 지시어 `HTTPS h:p`가 고르면 그 스킴을 끝까지 보존한다. reqwest 가 프록시에
//! TLS 로 붙고(같은 rustls 구성·OS 인증서 검증기), 중계기·SSH 첫 홉은 `crate::tls`로 붙는다. 스킴 없는 `host:port`는 예전처럼 `http://`.
//! 프록시 이름에 한해 사설 주소를 허락하는 리졸버 규칙도 그대로다.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

use url::{Host, Url};

/// 프록시 방식.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProxyMode {
    /// 프록시 없이(예전 동작, 기본).
    #[default]
    Direct,
    /// OS 설정(Windows 레지스트리·macOS 시스템 설정·환경 변수)을 따른다.
    System,
    /// 직접 지정한 주소.
    Manual,
    /// 자동 구성 스크립트(PAC) 주소를 직접 지정(`address` = PAC 주소, `http(s)://…/proxy.pac`). Windows 만(WinHTTP 해석).
    Pac,
}

/// 프록시 설정. 암호는 호출자가 OS 키 저장소에서 읽어 넣는다(파일에 두지 않는다).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ProxySettings {
    pub mode: ProxyMode,
    /// `host:port`·`http://host:port`(평문 HTTP 프록시) 또는 `https://host[:port]`(프록시와 TLS, 포트 생략 = 443)(「직접 지정」).
    pub address: String,
    /// 우회 목록(`;`·`,`로 나눔): `<local>`(점 없는 이름), `*.company.com`, `10.*`, `intranet`, IP·`10.0.0.0/8`.
    pub bypass: String,
    /// 계정(비면 인증 없음).
    pub user: String,
    pub password: String,
}

impl std::fmt::Debug for ProxySettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProxySettings")
            .field("mode", &self.mode)
            .field("address", &self.address)
            .field("bypass", &self.bypass)
            .field("user", &self.user)
            .field("password", &if self.password.is_empty() { "" } else { "***" })
            .finish()
    }
}

/// 프로세스 설정 + 처음 쓸 때 한 번 만드는 길(PAC 해석기 세션·캐시를 클라이언트마다 새로 만들지 않게).
struct Process {
    settings: ProxySettings,
    plan: OnceLock<Result<Option<Arc<ProxyPlan>>, String>>,
}

static PROCESS: RwLock<Option<Arc<Process>>> = RwLock::new(None);

/// 프로세스 전역 프록시·통합 인증을 바꾸는 단위 시험끼리 차례를 지킨다.
#[cfg(test)]
pub(crate) static PROCESS_TEST_LOCK: Mutex<()> = Mutex::new(());

/// 이 프로세스의 프록시를 정한다(앱이 시작할 때·설정이 바뀔 때). 이 뒤에 만드는 [`RestClient`](crate::RestClient)와
/// [`configure_reqwest`]로 만든 클라이언트부터 따른다. 부르지 않으면 프록시 없음(예전 동작).
pub fn set_process_proxy(settings: Option<ProxySettings>) {
    if let Ok(mut g) = PROCESS.write() {
        *g = settings.map(|settings| Arc::new(Process { settings, plan: OnceLock::new() }));
    }
    // 예전 업스트림의 중계기 리스너는 닫는다(필요하면 다음 요청이 새로 연다). 바로 닫지 않고 잠시 뒤에 —
    // 바꾸기 직전에 중계기 주소를 받아 아직 연결하지 않은 요청(진행 중인 연결 시험 등)이 닫힌 포트에 막히지 않게.
    crate::relay::retire();
}

/// 지금 프로세스 프록시.
pub fn process_proxy() -> Option<ProxySettings> {
    PROCESS.read().ok().and_then(|g| g.as_ref().map(|p| p.settings.clone()))
}

/// 프로세스 길(정하지 않았으면 `None`, 프록시 없음이면 `Some(Ok(None))`).
pub(crate) fn process_plan() -> Option<Result<Option<Arc<ProxyPlan>>, String>> {
    let p = PROCESS.read().ok().and_then(|g| g.clone())?;
    Some(p.plan.get_or_init(|| ProxyPlan::from_settings(&p.settings)).clone())
}

/// 프록시 서버가 HTTP 407 로 인증을 요구했다는 오류 글(앞부분은 [`RestError::is_proxy_auth`](crate::RestError::is_proxy_auth)가 알아본다).
/// (통합 인증이 꺼져 있거나 프록시가 계정(Basic)을 요구할 때. 통합 인증이 거절되면 [`crate::PROXY_INTEGRATED_FAILED`].)
pub const PROXY_AUTH_REQUIRED: &str = "the proxy requires authentication (HTTP 407). Windows integrated authentication (NTLM/Kerberos) is off or unavailable: turn it on in the network settings (Windows), set a Basic account, or ask IT to exempt this program";

/// 다른 HTTP 클라이언트(reqwest 를 직접 쓰는 `lumi-ai` 등)에 프로세스 프록시를 건다.
/// - 정하지 않았으면(`set_process_proxy`를 부르지 않음) 그대로 둔다(reqwest 기본 = 환경 변수·OS 설정).
/// - 「사용 안 함」이면 프록시 없이, 그 밖이면 [`ProxyPlan`]으로 URL 마다 고른다(루프백은 늘 바로).
/// - 「직접 지정」 주소가 틀리면 프록시 없이(로그 한 줄).
///
/// 이 클라이언트에는 허용 목록·SSRF 검사가 없다(사용자가 정한 주소로만 보내는 클라이언트용).
/// PAC 를 쓰면 보내기 전에 [`prepare_route`]를 불러 해석을 미리 해 두면 연결 중 막히지 않는다.
pub fn configure_reqwest(builder: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    match process_plan() {
        None => builder,
        Some(Ok(None)) => builder.no_proxy(),
        Some(Ok(Some(plan))) => builder.proxy(reqwest::Proxy::custom(move |u| plan.route(u))),
        Some(Err(e)) => {
            log::warn!("프록시 설정이 틀려 프록시 없이 보낸다: {e}");
            builder.no_proxy()
        }
    }
}

/// 프로세스 프록시가 PAC(자동 구성)이면 `url`의 프록시를 다른 스레드에서 미리 해석해 둔다(해석은 몇 초 걸릴 수 있다).
/// PAC 가 아니면 아무것도 하지 않는다.
pub async fn prepare_route(url: &Url) {
    if let Some(Ok(Some(plan))) = process_plan() {
        plan.prepare(url).await;
    }
}

/// 진단용: 이 URL 은 어디로 가는가(계정·암호는 넣지 않는다).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteInfo {
    /// 프록시 `host:port`(없으면 바로). `https://` 프록시(프록시와 TLS)는 `https://host:port`.
    pub proxy: Option<String>,
    pub source: RouteSource,
    /// PAC·자동 감지가 실패해 고정 설정(또는 바로)으로 대신했을 때 그 까닭.
    pub note: Option<String>,
}

/// 길을 정한 것.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteSource {
    /// 프록시 없음 설정, 루프백, 우회 목록.
    Direct,
    Manual,
    /// OS 고정 프록시(레지스트리·환경 변수).
    System,
    /// 자동 구성 스크립트(PAC)·자동 감지(WPAD).
    Pac,
}

/// `settings`로 `url`이 어디로 가는지(PAC 해석은 이 스레드에서 막고 한다 — 비동기 문맥이면 [`describe_route_async`]).
pub fn describe_route(settings: &ProxySettings, url: &Url) -> Result<RouteInfo, String> {
    match ProxyPlan::from_settings(settings)? {
        None => Ok(RouteInfo { proxy: None, source: RouteSource::Direct, note: None }),
        Some(plan) => Ok(plan.describe(url)),
    }
}

/// [`describe_route`]를 막지 않고.
pub async fn describe_route_async(settings: &ProxySettings, url: &Url) -> Result<RouteInfo, String> {
    let (s, u) = (settings.clone(), url.clone());
    tokio::task::spawn_blocking(move || describe_route(&s, &u)).await.map_err(|e| e.to_string())?
}

/// AI CLI 같은 자식 프로세스에 넘길 프록시 환경 변수.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ProxyEnv {
    /// `HTTPS_PROXY`·`HTTP_PROXY`·`NO_PROXY`(소문자 이름도 함께). 비면 넣을 것이 없다.
    /// 통합 인증 중계기를 거치면 값이 `http://lumi:<중계기 비밀>@127.0.0.1:<포트>`다(로컬 중계기 전용 비밀 — 사내 계정이 아니다).
    pub vars: Vec<(String, String)>,
    /// 프록시에 계정·암호가 있어 넣지 않았다(환경 변수는 다른 프로세스가 볼 수 있다).
    pub withheld_credentials: bool,
}

impl std::fmt::Debug for ProxyEnv {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // 중계기 비밀이 든 값은 가린다
        let vars: Vec<(String, String)> =
            self.vars.iter().map(|(k, v)| (k.clone(), if v.contains('@') { "http://***@127.0.0.1".to_string() } else { v.clone() })).collect();
        f.debug_struct("ProxyEnv").field("vars", &vars).field("withheld_credentials", &self.withheld_credentials).finish()
    }
}

/// 프로세스 프록시로 `url`(자식이 주로 부를 곳)을 보낼 때의 환경 변수. 정하지 않았거나 바로 가면 빈 값.
/// 계정이 있으면 **넣지 않고** `withheld_credentials`만 켠다. 통합 인증(중계기)이 켜져 있으면 사내 프록시 대신 중계기 주소를 넣는다.
pub fn proxy_env_for(url: &Url) -> ProxyEnv {
    let Some(Ok(Some(plan))) = process_plan() else { return ProxyEnv::default() };
    if plan.auth.is_some() {
        return ProxyEnv { vars: Vec::new(), withheld_credentials: true };
    }
    let Some(proxy) = plan.upstream_route(url) else { return ProxyEnv::default() };
    if !proxy.username().is_empty() || proxy.password().is_some() {
        return ProxyEnv { vars: Vec::new(), withheld_credentials: true };
    }
    let p = match crate::relay::local_proxy_for(&proxy) {
        Some((_, env)) => env,
        None => format!("{}://{}", proxy.scheme(), host_port(&proxy)),
    };
    let mut no = vec!["localhost".to_string(), "127.0.0.1".to_string(), "::1".to_string()];
    if let PlanKind::Manual { bypass, .. } = &plan.kind {
        no.extend(bypass.iter().filter_map(Bypass::no_proxy_entry));
    }
    let no = no.join(",");
    let mut vars = Vec::new();
    for (k, v) in [("HTTPS_PROXY", &p), ("HTTP_PROXY", &p), ("NO_PROXY", &no)] {
        vars.push((k.to_string(), v.clone()));
        vars.push((k.to_ascii_lowercase(), v.clone()));
    }
    ProxyEnv { vars, withheld_credentials: false }
}

fn host_port(u: &Url) -> String {
    match (u.host_str(), u.port_or_known_default()) {
        (Some(h), Some(p)) => format!("{h}:{p}"),
        (Some(h), None) => h.to_string(),
        _ => String::new(),
    }
}

/// 진단·오류 글의 프록시 표시: `http://` 프록시는 `host:port`(예전과 같음), `https://` 프록시는 `https://host:port`.
/// 계정·암호는 넣지 않는다.
pub(crate) fn proxy_label(u: &Url) -> String {
    if u.scheme() == "https" { format!("https://{}", host_port(u)) } else { host_port(u) }
}

/// 「직접 지정」 주소를 읽는다(검사용 — 설정 칸 오류 글). 스킴 없는 `host:port`는 `http://`(포트 생략 = 80),
/// `https://host[:port]`는 TLS 로 붙는 프록시(포트 생략 = 443 — Chrome·curl 과 같은 기본). 그 밖 스킴은 거절.
pub fn parse_address(address: &str) -> Result<Url, String> {
    let a = address.trim();
    if a.is_empty() {
        return Err("empty proxy address".into());
    }
    let with_scheme = if a.contains("://") { a.to_string() } else { format!("http://{a}") };
    let url = Url::parse(&with_scheme).map_err(|e| format!("'{a}': {e}"))?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err(format!("'{a}': only http:// or https:// proxies"));
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err(format!("'{a}': no host"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(format!("'{a}': put the account in the account fields, not in the address"));
    }
    if url.path() != "/" || url.query().is_some() {
        return Err(format!("'{a}': write host:port only"));
    }
    Ok(url)
}

/// 우회 목록 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Bypass {
    /// `<local>`: 점 없는 이름.
    Local,
    /// 글자 맞추기(`*` = 아무 글, 대소문자 무시).
    Glob(String),
    /// `10.0.0.0/8`.
    Net(std::net::IpAddr, u8),
}

impl Bypass {
    /// `NO_PROXY` 꼴(curl·Go·Node 가 읽는 꼴). 옮길 수 없는 것(`<local>`, `10.*` 같은 가운데·끝 `*`)은 `None`.
    fn no_proxy_entry(&self) -> Option<String> {
        match self {
            Bypass::Local => None,
            Bypass::Glob(g) => {
                if let Some(d) = g.strip_prefix("*.") {
                    (!d.contains('*')).then(|| format!(".{d}"))
                } else {
                    (!g.contains('*')).then(|| g.clone())
                }
            }
            Bypass::Net(ip, bits) => Some(format!("{ip}/{bits}")),
        }
    }
}

fn parse_bypass(list: &str) -> Vec<Bypass> {
    list.split([';', ',', ' ', '\n', '\r', '\t'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            if s.eq_ignore_ascii_case("<local>") {
                return Bypass::Local;
            }
            if let Some((ip, bits)) = s.split_once('/')
                && let (Ok(ip), Ok(bits)) = (ip.parse::<std::net::IpAddr>(), bits.parse::<u8>())
            {
                return Bypass::Net(ip, bits);
            }
            // `.company.com` = 그 도메인과 하위(NO_PROXY 꼴)
            let s = s.to_ascii_lowercase();
            if let Some(rest) = s.strip_prefix('.') { Bypass::Glob(format!("*{rest}")) } else { Bypass::Glob(s) }
        })
        .collect()
}

fn glob(pat: &str, text: &str) -> bool {
    // 작은 `*` 맞추기(되돌림, 목록이 짧다)
    let (p, t) = (pat.as_bytes(), text.as_bytes());
    let (mut pi, mut ti, mut star, mut mark) = (0usize, 0usize, None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && p[pi] == b'*' {
            star = Some(pi);
            pi += 1;
            mark = ti;
        } else if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}

fn in_net(ip: std::net::IpAddr, net: std::net::IpAddr, bits: u8) -> bool {
    match (ip, net) {
        (std::net::IpAddr::V4(a), std::net::IpAddr::V4(n)) if bits <= 32 => {
            let m = if bits == 0 { 0 } else { u32::MAX << (32 - bits) };
            (u32::from(a) & m) == (u32::from(n) & m)
        }
        (std::net::IpAddr::V6(a), std::net::IpAddr::V6(n)) if bits <= 128 => {
            let m = if bits == 0 { 0 } else { u128::MAX << (128 - bits) };
            (u128::from(a) & m) == (u128::from(n) & m)
        }
        _ => false,
    }
}

fn bypassed(list: &[Bypass], host: &str) -> bool {
    let host = host.trim_end_matches('.').trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
    let ip = host.parse::<std::net::IpAddr>().ok();
    list.iter().any(|b| match b {
        Bypass::Local => ip.is_none() && !host.contains('.'),
        Bypass::Glob(g) => glob(g, &host) || g.strip_prefix("*.").is_some_and(|d| d == host),
        Bypass::Net(n, bits) => ip.is_some_and(|i| in_net(i, *n, *bits)),
    })
}

fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(d)) => d.eq_ignore_ascii_case("localhost") || d.to_ascii_lowercase().ends_with(".localhost"),
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => true,
    }
}

/// 클라이언트를 만들 때 굳힌 프록시 길.
pub(crate) struct ProxyPlan {
    kind: PlanKind,
    /// 프록시 서버 이름(리졸버가 이 이름에 한해 사설 주소를 허락). PAC 가 돌려준 이름은 [`PacPlan::seen`]에 더해진다.
    proxy_hosts: Vec<String>,
    /// 계정(「직접 지정」 외에도: OS 설정·PAC 가 고른 프록시에 Basic 계정을 붙인다 — 주소에 계정이 없을 때만).
    auth: Option<(String, String)>,
}

enum PlanKind {
    Manual { proxy: Url, bypass: Vec<Bypass> },
    System(Box<hyper_util::client::proxy::matcher::Matcher>),
    /// PAC·자동 감지(Windows WinHTTP 해석). 해석이 실패하면 `fallback`(OS 고정 프록시) 또는 바로.
    #[cfg_attr(not(windows), allow(dead_code))]
    Pac(Box<PacPlan>),
}

/// PAC 결과 캐시 수명.
const PAC_TTL: Duration = Duration::from_secs(300);
/// 자동 감지가 실패하면 이만큼 다시 묻지 않는다(WPAD 를 찾지 못하는 네트워크에서 요청마다 몇 초씩 막히지 않게).
const PAC_FAIL_TTL: Duration = Duration::from_secs(300);

pub(crate) struct PacPlan {
    #[cfg(windows)]
    resolver: crate::winhttp::AutoProxy,
    fallback: Option<hyper_util::client::proxy::matcher::Matcher>,
    /// `scheme://host:port` → (만든 때, 결과).
    cache: Mutex<HashMap<String, (Instant, PacOutcome)>>,
    failed_until: Mutex<Option<(Instant, String)>>,
    /// PAC 가 돌려준 프록시 이름(리졸버가 사설 주소를 허락).
    seen: Mutex<Vec<String>>,
}

#[derive(Clone, Debug)]
struct PacOutcome {
    proxy: Option<Url>,
    source: RouteSource,
    note: Option<String>,
}

impl PacPlan {
    fn key(url: &Url) -> String {
        format!("{}://{}:{}", url.scheme(), url.host_str().unwrap_or(""), url.port_or_known_default().unwrap_or(0))
    }

    /// 해석(막는다). 캐시가 있으면 그것.
    fn resolve(&self, url: &Url) -> PacOutcome {
        let key = Self::key(url);
        if let Ok(c) = self.cache.lock()
            && let Some((at, o)) = c.get(&key)
            && at.elapsed() < PAC_TTL
        {
            return o.clone();
        }
        let o = self.resolve_now(url);
        if let Some(p) = &o.proxy
            && let Some(h) = p.host_str()
            && let Ok(mut seen) = self.seen.lock()
        {
            let h = h.trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
            if !seen.contains(&h) {
                seen.push(h);
            }
        }
        if let Ok(mut c) = self.cache.lock() {
            if c.len() > 512 {
                c.clear();
            }
            c.insert(key, (Instant::now(), o.clone()));
        }
        o
    }

    fn fallback(&self, url: &Url, note: Option<String>) -> PacOutcome {
        let proxy = self.fallback.as_ref().and_then(|m| matcher_route(m, url));
        let source = if proxy.is_some() { RouteSource::System } else { RouteSource::Direct };
        PacOutcome { proxy, source, note }
    }

    #[cfg(not(windows))]
    fn resolve_now(&self, url: &Url) -> PacOutcome {
        self.fallback(url, Some("automatic proxy configuration (PAC) is supported only on Windows".into()))
    }

    #[cfg(windows)]
    fn resolve_now(&self, url: &Url) -> PacOutcome {
        if let Ok(f) = self.failed_until.lock()
            && let Some((until, why)) = f.as_ref()
            && Instant::now() < *until
        {
            return self.fallback(url, Some(why.clone()));
        }
        // PAC 에는 경로·쿼리를 넘기지 않는다(비밀이 들 수 있다 — 브라우저도 https 는 경로를 떼어 넘긴다)
        let probe = format!("{}://{}/", url.scheme(), url.host_str().map(|h| match url.port() {
            Some(p) => format!("{h}:{p}"),
            None => h.to_string(),
        }).unwrap_or_default());
        match self.resolver.proxy_for(&probe) {
            Ok(crate::winhttp::PacAnswer::Direct) => PacOutcome { proxy: None, source: RouteSource::Pac, note: None },
            Ok(crate::winhttp::PacAnswer::Proxies(list)) => match pick_pac_proxy(&list, url.scheme()) {
                Some(p) => PacOutcome { proxy: Some(p), source: RouteSource::Pac, note: None },
                None => PacOutcome { proxy: None, source: RouteSource::Pac, note: Some(format!("unusable proxy list from the script: {list}")) },
            },
            Err(code) => {
                let why = crate::winhttp::error_name(code);
                if let Ok(mut f) = self.failed_until.lock() {
                    *f = Some((Instant::now() + PAC_FAIL_TTL, why.clone()));
                }
                log::info!("PAC 해석 실패({why}) — 고정 프록시 설정으로 대신한다");
                self.fallback(url, Some(why))
            }
        }
    }
}

/// PAC·WinHTTP 목록 한 칸 → 프록시 주소 글(`http://`·`https://` 스킴을 붙인 꼴), 못 쓰면 `None`.
/// - PAC 지시어: `PROXY h:p`·`HTTP h:p` = 평문 HTTP 프록시, `HTTPS h:p` = **TLS 로 붙는 프록시**(Chrome·Firefox 와 같은 뜻),
///   `SOCKS…`·`DIRECT` = 쓰지 않음(목록의 다음 칸으로).
/// - WinHTTP 꼴: `h:p`(= http), `http://h:p`, `https://h:p`(그대로 — 스킴 보존).
fn pac_entry(e: &str) -> Option<String> {
    let mut it = e.split_whitespace();
    let first = it.next()?;
    let (kind, addr) = match it.next() {
        Some(addr) => (first.to_ascii_uppercase(), addr),
        None => (String::new(), first),
    };
    let addr = addr.trim();
    match kind.as_str() {
        "" => {
            if addr.eq_ignore_ascii_case("DIRECT") {
                return None;
            }
            let lower = addr.to_ascii_lowercase();
            if lower.starts_with("http://") || lower.starts_with("https://") {
                Some(addr.to_string())
            } else if addr.contains("://") {
                None // socks5:// 등
            } else {
                Some(format!("http://{addr}"))
            }
        }
        "PROXY" | "HTTP" => Some(format!("http://{}", addr.trim_start_matches("http://"))),
        "HTTPS" => Some(format!("https://{}", addr.trim_start_matches("https://"))),
        _ => None,
    }
}

/// WinHTTP·PAC 가 돌려준 프록시 목록에서 쓸 첫 프록시. `http=a:80;https=b:443` 꼴(**목적지** 체계별)이면 그 체계 것을 먼저,
/// `socks=`·`SOCKS`·`DIRECT`는 건너뛴다. 프록시 자체의 스킴(`HTTPS h:p`·`https://h:p` = TLS 로 붙는 프록시)은 보존한다.
pub(crate) fn pick_pac_proxy(list: &str, scheme: &str) -> Option<Url> {
    // 칸 = `;`(또는 줄)로 나눈 것. 한 칸 안의 `PROXY h:p` 처럼 지시어 + 주소는 함께, 지시어 없는 공백 목록(`a:80 b:80`)은 나눈다
    let mut entries: Vec<(Option<String>, String)> = Vec::new();
    for part in list.split([';', '\r', '\n']).map(str::trim).filter(|s| !s.is_empty()) {
        let words: Vec<&str> = part.split_whitespace().collect();
        let mut i = 0;
        while i < words.len() {
            let w = words[i];
            let is_kind = ["PROXY", "HTTP", "HTTPS", "SOCKS", "SOCKS4", "SOCKS5"].iter().any(|k| w.eq_ignore_ascii_case(k));
            let (text, step) = if is_kind && i + 1 < words.len() { (format!("{w} {}", words[i + 1]), 2) } else { (w.to_string(), 1) };
            i += step;
            // `https=b:443`(목적지 체계 고르기)은 지시어가 아니다
            match text.split_once('=').filter(|(k, _)| !k.contains(' ') && !k.contains(':')) {
                Some((k, v)) => entries.push((Some(k.to_ascii_lowercase()), v.to_string())),
                None => entries.push((None, text)),
            }
        }
    }
    let typed = |want: &str| entries.iter().filter(|(k, _)| k.as_deref() == Some(want)).find_map(|(_, v)| pac_entry(v));
    let plain = || entries.iter().filter(|(k, _)| k.is_none()).find_map(|(_, v)| pac_entry(v));
    let pick = typed(scheme).or_else(plain).or_else(|| if scheme == "https" { typed("http") } else { None })?;
    parse_address(&pick).ok()
}

fn matcher_route(m: &hyper_util::client::proxy::matcher::Matcher, url: &Url) -> Option<Url> {
    let uri = url.as_str().parse::<http::Uri>().ok()?;
    let i = m.intercept(&uri)?;
    let mut u = Url::parse(&i.uri().to_string()).ok()?;
    if let Some((user, pw)) = i.raw_auth() {
        let _ = u.set_username(user);
        let _ = u.set_password(Some(pw));
    }
    Some(u)
}

/// OS 고정 프록시(환경 변수 > OS 설정). hyper-util `Matcher::from_system`은 Windows 레지스트리 `ProxyServer`가
/// 체계별 꼴(`http=a:80;https=b:443`)이면 통째로 주소로 읽다 실패해 프록시 없음이 된다 — 그 꼴은 여기서 직접 읽는다
/// ([`per_scheme_matcher`]). 환경 변수(`HTTPS_PROXY=https://…` 포함)는 스킴째 hyper-util 이 읽는다.
fn system_matcher() -> hyper_util::client::proxy::matcher::Matcher {
    #[cfg(windows)]
    {
        let env_set = ["HTTP_PROXY", "http_proxy", "HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"]
            .iter()
            .any(|k| std::env::var_os(k).is_some_and(|v| !v.is_empty()));
        if !env_set
            && let Some(ie) = crate::winhttp::ie_config()
            && let Some(p) = ie.proxy.as_deref()
            && p.contains('=')
            && let Some(m) = per_scheme_matcher(p, ie.bypass.as_deref())
        {
            return m;
        }
    }
    hyper_util::client::proxy::matcher::Matcher::from_system()
}

/// 체계별 프록시 목록(`http=a:80;https=b:443`, Windows `ProxyServer` 꼴) → 맞힘기. 키는 **목적지** 체계다:
/// `https=b:443`은 https 목적지에 평문 HTTP 프록시 b 를 쓴다는 뜻(Windows 관례), 값에 `https://`가 있어야 TLS 로 붙는 프록시다.
/// 쓸 칸이 하나도 없으면 `None`.
pub(crate) fn per_scheme_matcher(list: &str, bypass: Option<&str>) -> Option<hyper_util::client::proxy::matcher::Matcher> {
    let mut http = None;
    let mut https = None;
    for part in list.split([';', ' ', '\t', '\r', '\n']).map(str::trim).filter(|s| !s.is_empty()) {
        let Some((k, v)) = part.split_once('=') else { continue };
        let v = v.trim();
        let lower = v.to_ascii_lowercase();
        let addr = if lower.starts_with("http://") || lower.starts_with("https://") {
            v.to_string()
        } else if v.contains("://") {
            continue; // socks 등
        } else {
            format!("http://{v}")
        };
        if parse_address(&addr).is_err() {
            continue;
        }
        match k.trim().to_ascii_lowercase().as_str() {
            "http" if http.is_none() => http = Some(addr),
            "https" if https.is_none() => https = Some(addr),
            _ => {}
        }
    }
    if http.is_none() && https.is_none() {
        return None;
    }
    let mut b = hyper_util::client::proxy::matcher::Matcher::builder();
    if let Some(h) = http {
        b = b.http(h);
    }
    if let Some(s) = https {
        b = b.https(s);
    }
    if let Some(no) = bypass {
        b = b.no(no_proxy_from_override(no));
    }
    Some(b.build())
}

/// Windows `ProxyOverride`(`<local>;*.corp;10.*`) → `NO_PROXY` 꼴(`.corp,10.0.0.0/8`). `<local>`은 옮길 수 없어 뺀다.
fn no_proxy_from_override(v: &str) -> String {
    v.split(';')
        .map(str::trim)
        .filter(|e| !e.is_empty() && !e.eq_ignore_ascii_case("<local>"))
        .map(|e| {
            // 10.* · 192.168.* → CIDR
            let parts: Vec<&str> = e.split('.').collect();
            if parts.len() <= 4 && parts.last() == Some(&"*") && parts[..parts.len() - 1].iter().all(|p| p.parse::<u8>().is_ok()) {
                let n = parts.len() - 1;
                let mut oct: Vec<&str> = parts[..n].to_vec();
                while oct.len() < 4 {
                    oct.push("0");
                }
                return format!("{}/{}", oct.join("."), n * 8);
            }
            e.strip_prefix('*').map(str::to_string).unwrap_or_else(|| e.to_string())
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// OS 고정 프록시 이름들(맞힘 시험 주소 둘로 알아낸다).
fn matcher_hosts(m: &hyper_util::client::proxy::matcher::Matcher) -> Vec<String> {
    let mut hosts = Vec::new();
    for probe in ["http://example.com/", "https://example.com/"] {
        if let Ok(uri) = probe.parse::<http::Uri>()
            && let Some(i) = m.intercept(&uri)
            && let Some(h) = i.uri().host()
        {
            let h = h.trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
            if !hosts.contains(&h) {
                hosts.push(h);
            }
        }
    }
    hosts
}

impl ProxyPlan {
    /// 설정 → 길. 프록시 없음이면 `None`(예전과 같다). 「직접 지정」 주소가 틀리면 오류.
    pub(crate) fn from_settings(s: &ProxySettings) -> Result<Option<Arc<Self>>, String> {
        let auth = (!s.user.trim().is_empty()).then(|| (s.user.trim().to_string(), s.password.clone()));
        match s.mode {
            ProxyMode::Direct => Ok(None),
            ProxyMode::Manual => {
                let proxy = parse_address(&s.address)?;
                let host = proxy.host_str().unwrap_or("").trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
                Ok(Some(Arc::new(Self { kind: PlanKind::Manual { proxy, bypass: parse_bypass(&s.bypass) }, proxy_hosts: vec![host], auth })))
            }
            ProxyMode::Pac => {
                let pac = parse_pac_url(&s.address)?;
                Self::pac(false, Some(pac.as_str()), auth)
            }
            ProxyMode::System => {
                #[cfg(windows)]
                if let Some(ie) = crate::winhttp::ie_config()
                    && (ie.auto_detect || ie.pac_url.is_some())
                {
                    return Self::pac(ie.auto_detect, ie.pac_url.as_deref(), auth);
                }
                let m = system_matcher();
                let hosts = matcher_hosts(&m);
                if hosts.is_empty() {
                    // OS 에 고정 프록시가 없다(꺼짐) → 프록시 없이
                    return Ok(None);
                }
                Ok(Some(Arc::new(Self { kind: PlanKind::System(Box::new(m)), proxy_hosts: hosts, auth })))
            }
        }
    }

    #[cfg(windows)]
    fn pac(auto_detect: bool, pac_url: Option<&str>, auth: Option<(String, String)>) -> Result<Option<Arc<Self>>, String> {
        let resolver = crate::winhttp::AutoProxy::new(auto_detect, pac_url, 5_000).ok_or_else(|| "WinHTTP could not start the proxy resolver".to_string())?;
        let fallback = system_matcher();
        let proxy_hosts = matcher_hosts(&fallback);
        let plan = PacPlan {
            resolver,
            fallback: Some(fallback),
            cache: Mutex::new(HashMap::new()),
            failed_until: Mutex::new(None),
            seen: Mutex::new(Vec::new()),
        };
        Ok(Some(Arc::new(Self { kind: PlanKind::Pac(Box::new(plan)), proxy_hosts, auth })))
    }

    #[cfg(not(windows))]
    fn pac(_auto_detect: bool, _pac_url: Option<&str>, _auth: Option<(String, String)>) -> Result<Option<Arc<Self>>, String> {
        Err("automatic proxy configuration (PAC) is supported only on Windows".into())
    }

    /// 이 이름이 프록시 서버인가(리졸버가 사설 주소를 허락).
    pub(crate) fn is_proxy_host(&self, host: &str) -> bool {
        let host = host.trim_end_matches('.');
        if self.proxy_hosts.iter().any(|h| h.eq_ignore_ascii_case(host)) {
            return true;
        }
        match &self.kind {
            PlanKind::Pac(p) => p.seen.lock().is_ok_and(|s| s.iter().any(|h| h.eq_ignore_ascii_case(host))),
            _ => false,
        }
    }

    /// PAC 면 다른 스레드에서 해석해 캐시에 둔다(이후 [`route`](Self::route)는 막히지 않는다).
    pub(crate) async fn prepare(self: &Arc<Self>, url: &Url) {
        if matches!(self.kind, PlanKind::Pac(_)) && !is_loopback(url) {
            let (plan, url) = (self.clone(), url.clone());
            let _ = tokio::task::spawn_blocking(move || plan.route(&url)).await;
        }
    }

    fn with_auth(&self, mut u: Url) -> Url {
        if let Some((user, pw)) = &self.auth
            && u.username().is_empty()
        {
            let _ = u.set_username(user);
            let _ = u.set_password(Some(pw));
        }
        u
    }

    /// 이 URL 을 보낼 프록시(없으면 바로). 통합 인증(중계기)이 켜져 있으면 사내 프록시 대신 중계기 주소(`127.0.0.1`).
    /// PAC 는 캐시가 없으면 이 스레드에서 해석한다(막힘 — 미리 [`prepare`](Self::prepare)).
    pub(crate) fn route(&self, url: &Url) -> Option<Url> {
        let up = self.upstream_route(url)?;
        Some(crate::relay::local_proxy_for(&up).map_or(up, |(relay, _)| relay))
    }

    /// 설정이 고른 사내 프록시 그대로(중계기 없이, 계정 포함).
    pub(crate) fn upstream_route(&self, url: &Url) -> Option<Url> {
        if is_loopback(url) {
            return None;
        }
        let u = match &self.kind {
            PlanKind::Manual { proxy, bypass } => (!bypassed(bypass, url.host_str().unwrap_or(""))).then(|| proxy.clone()),
            PlanKind::System(m) => matcher_route(m, url),
            PlanKind::Pac(p) => p.resolve(url).proxy,
        }?;
        Some(self.with_auth(u))
    }

    /// 진단용 길(계정 없이).
    pub(crate) fn describe(&self, url: &Url) -> RouteInfo {
        if is_loopback(url) {
            return RouteInfo { proxy: None, source: RouteSource::Direct, note: None };
        }
        let (proxy, source, note) = match &self.kind {
            PlanKind::Manual { proxy, bypass } => {
                if bypassed(bypass, url.host_str().unwrap_or("")) {
                    (None, RouteSource::Direct, None)
                } else {
                    (Some(proxy.clone()), RouteSource::Manual, None)
                }
            }
            PlanKind::System(m) => {
                let p = matcher_route(m, url);
                let s = if p.is_some() { RouteSource::System } else { RouteSource::Direct };
                (p, s, None)
            }
            PlanKind::Pac(p) => {
                let o = p.resolve(url);
                (o.proxy, o.source, o.note)
            }
        };
        RouteInfo { proxy: proxy.as_ref().map(proxy_label), source, note }
    }
}

/// 「자동 구성 스크립트」 주소 검사.
pub fn parse_pac_url(address: &str) -> Result<Url, String> {
    let a = address.trim();
    if a.is_empty() {
        return Err("empty auto-configuration script address".into());
    }
    let url = Url::parse(a).map_err(|e| format!("'{a}': {e}"))?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err(format!("'{a}': only http:// or https:// script addresses"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(format!("'{a}': do not put an account in the script address"));
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bypass_list_rules() {
        let b = parse_bypass("<local>; *.company.com, 10.*; 192.168.0.0/16 .corp.example intranet");
        assert!(bypassed(&b, "printer"), "<local> = no dot");
        assert!(!bypassed(&b, "example.com"));
        assert!(bypassed(&b, "wiki.company.com"));
        assert!(bypassed(&b, "company.com"), "*.x also matches the apex (Windows ProxyOverride)");
        assert!(bypassed(&b, "10.1.2.3"));
        assert!(bypassed(&b, "192.168.5.6"));
        assert!(!bypassed(&b, "192.169.0.1"));
        assert!(bypassed(&b, "a.corp.example"));
        assert!(bypassed(&b, "INTRANET"));
        assert!(!bypassed(&b, "intranet.example.com"));
    }

    #[test]
    fn manual_plan_routes_and_keeps_loopback_direct() {
        let s = ProxySettings { mode: ProxyMode::Manual, address: "proxy.corp:8080".into(), bypass: "*.corp".into(), ..Default::default() };
        let p = ProxyPlan::from_settings(&s).unwrap().unwrap();
        assert_eq!(p.proxy_hosts, vec!["proxy.corp".to_string()]);
        let u = |s: &str| Url::parse(s).unwrap();
        assert_eq!(p.route(&u("https://api.example.com/x")).unwrap().as_str(), "http://proxy.corp:8080/");
        assert!(p.route(&u("http://127.0.0.1:9000/")).is_none());
        assert!(p.route(&u("http://localhost/")).is_none());
        assert!(p.route(&u("https://wiki.corp/")).is_none());
        // 계정은 프록시 주소에만 붙는다
        let s = ProxySettings { user: "kim".into(), password: "p@ss".into(), ..s };
        let p = ProxyPlan::from_settings(&s).unwrap().unwrap();
        let r = p.route(&u("https://api.example.com/")).unwrap();
        assert_eq!((r.username(), r.password()), ("kim", Some("p%40ss")));
        assert!(!format!("{s:?}").contains("p@ss"), "Debug hides the password");
    }

    #[test]
    fn address_checks() {
        assert!(parse_address("proxy:3128").is_ok());
        assert!(parse_address("http://proxy:3128/").is_ok());
        // https:// 프록시: 스킴 보존, 포트 생략 = 443
        let u = parse_address("https://proxy.corp").unwrap();
        assert_eq!((u.scheme(), u.port_or_known_default()), ("https", Some(443)));
        assert_eq!(proxy_label(&u), "https://proxy.corp:443");
        assert_eq!(parse_address("HTTPS://proxy.corp:8443").unwrap().as_str(), "https://proxy.corp:8443/");
        assert_eq!(parse_address("proxy.corp").unwrap().port_or_known_default(), Some(80), "no scheme = http");
        for bad in ["", "socks5://p:1080", "ftp://p:21", "http://u:p@proxy:1", "https://u:p@proxy", "proxy:1/path", "http://", "https://"] {
            assert!(parse_address(bad).is_err(), "{bad}");
        }
        assert!(ProxyPlan::from_settings(&ProxySettings::default()).unwrap().is_none(), "Direct = no plan");
        assert!(parse_pac_url("http://wpad.corp/proxy.pac").is_ok());
        for bad in ["", "proxy.pac", "ftp://x/p.pac", "file:///c:/p.pac", "http://u:p@wpad/p.pac"] {
            assert!(parse_pac_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn pac_proxy_lists() {
        let p = |l: &str, s: &str| pick_pac_proxy(l, s).map(|u| host_port(&u));
        assert_eq!(p("proxy1:8080;proxy2:8080", "https"), Some("proxy1:8080".into()));
        assert_eq!(p("http=h:80;https=s:443", "https"), Some("s:443".into()));
        assert_eq!(p("http=h:80;https=s:443", "http"), Some("h:80".into()));
        assert_eq!(p("http=h:80", "https"), Some("h:80".into()));
        assert_eq!(p("socks=s:1080", "https"), None);
        assert_eq!(p("", "https"), None);
        // PAC 지시어: PROXY = 평문, HTTPS = TLS 로 붙는 프록시(스킴 보존), SOCKS·DIRECT 건너뜀
        let full = |l: &str, s: &str| pick_pac_proxy(l, s).map(|u| u.to_string());
        assert_eq!(full("PROXY proxy1:8080; PROXY proxy2:8080", "https"), Some("http://proxy1:8080/".into()));
        assert_eq!(full("HTTPS proxy.corp:443", "https"), Some("https://proxy.corp/".into()));
        assert_eq!(full("HTTPS secure.corp:8443; PROXY plain.corp:3128", "http"), Some("https://secure.corp:8443/".into()));
        assert_eq!(full("SOCKS s:1080; HTTPS h:443; DIRECT", "https"), Some("https://h/".into()));
        assert_eq!(full("DIRECT", "https"), None);
        assert_eq!(full("https://tls.corp:8443", "https"), Some("https://tls.corp:8443/".into()), "WinHTTP scheme://host form");
        assert_eq!(full("http=a:80;https=https://tls.corp:8443", "https"), Some("https://tls.corp:8443/".into()));
        assert_eq!(full("http=a:80;https=https://tls.corp:8443", "http"), Some("http://a/".into()));
        assert_eq!(full("a:80 b:80", "https"), Some("http://a/".into()), "space-separated list");
    }

    #[test]
    fn per_scheme_registry_lists() {
        let m = per_scheme_matcher("http=plain.corp:3128;https=https://tls.corp:8443", Some("<local>;*.inside;10.*")).unwrap();
        let r = |u: &str| matcher_route(&m, &Url::parse(u).unwrap()).map(|x| x.to_string());
        assert_eq!(r("https://api.example.com/"), Some("https://tls.corp:8443/".into()));
        assert_eq!(r("http://api.example.com/"), Some("http://plain.corp:3128/".into()));
        assert_eq!(r("https://wiki.inside/"), None, "bypass list");
        assert_eq!(r("https://10.1.2.3/"), None, "10.* → 10.0.0.0/8");
        // Windows 관례: 값에 스킴이 없으면 평문 HTTP 프록시(키는 목적지 체계)
        let m = per_scheme_matcher("https=proxy.corp:443", None).unwrap();
        assert_eq!(matcher_route(&m, &Url::parse("https://x.example/").unwrap()).map(|u| u.scheme().to_string()).as_deref(), Some("http"));
        assert!(matcher_route(&m, &Url::parse("http://x.example/").unwrap()).is_none());
        assert!(per_scheme_matcher("socks=s:1080", None).is_none());
        assert_eq!(no_proxy_from_override("<local>;*.corp;10.*;192.168.*;intranet"), ".corp,10.0.0.0/8,192.168.0.0/16,intranet");
    }

    #[test]
    fn env_for_children_and_no_proxy_entries() {
        let _g = PROCESS_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let b = parse_bypass("<local>;*.corp.com;10.*;intranet;192.168.0.0/16");
        let e: Vec<String> = b.iter().filter_map(Bypass::no_proxy_entry).collect();
        assert_eq!(e, vec![".corp.com".to_string(), "intranet".into(), "192.168.0.0/16".into()]);
        let api = Url::parse("https://api.anthropic.com/").unwrap();
        set_process_proxy(Some(ProxySettings { mode: ProxyMode::Manual, address: "p.corp:3128".into(), bypass: "*.corp.com".into(), ..Default::default() }));
        let env = proxy_env_for(&api);
        assert!(!env.withheld_credentials);
        let get = |k: &str| env.vars.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        assert_eq!(get("HTTPS_PROXY").as_deref(), Some("http://p.corp:3128"));
        assert_eq!(get("https_proxy").as_deref(), Some("http://p.corp:3128"));
        assert_eq!(get("NO_PROXY").as_deref(), Some("localhost,127.0.0.1,::1,.corp.com"));
        // 계정이 있으면 아무것도 넣지 않는다(암호가 환경 변수에 드러나므로)
        set_process_proxy(Some(ProxySettings {
            mode: ProxyMode::Manual,
            address: "p.corp:3128".into(),
            user: "kim".into(),
            password: "s3cret".into(),
            ..Default::default()
        }));
        let env = proxy_env_for(&api);
        assert!(env.withheld_credentials && env.vars.is_empty());
        assert!(!format!("{env:?}").contains("s3cret"));
        // 계정 없는 https:// 프록시는 스킴째 넘긴다(통합 인증이 꺼졌을 때 — 켜지면 중계기의 평문 루프백 주소)
        crate::relay::set_integrated_auth(false);
        set_process_proxy(Some(ProxySettings { mode: ProxyMode::Manual, address: "https://tls.corp:8443".into(), ..Default::default() }));
        let env = proxy_env_for(&api);
        let get = |k: &str| env.vars.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        assert_eq!(get("HTTPS_PROXY").as_deref(), Some("https://tls.corp:8443"));
        // 바로 가면 비어 있다
        set_process_proxy(Some(ProxySettings::default()));
        assert_eq!(proxy_env_for(&api), ProxyEnv::default());
        set_process_proxy(None);
        assert_eq!(proxy_env_for(&api), ProxyEnv::default());
    }

    #[test]
    fn describe_hides_credentials() {
        let s = ProxySettings { mode: ProxyMode::Manual, address: "p.corp:3128".into(), user: "kim".into(), password: "pw".into(), bypass: "*.in".into() };
        let r = describe_route(&s, &Url::parse("https://x.example/").unwrap()).unwrap();
        assert_eq!((r.proxy.as_deref(), r.source), (Some("p.corp:3128"), RouteSource::Manual));
        let r = describe_route(&s, &Url::parse("https://a.in/").unwrap()).unwrap();
        assert_eq!((r.proxy, r.source), (None, RouteSource::Direct));
    }
}
