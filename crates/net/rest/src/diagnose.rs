//! 프록시 연결 시험(설정 화면 [연결 시험]): 시험 주소로 실제 요청을 보내고 실패를 원인별로 나눈다.
//!
//! 1. 길: 이 주소가 어디로 가는가(바로·직접 지정·OS 고정 프록시·PAC — [`RouteInfo`]).
//! 2. HTTPS 를 프록시로 보내면 먼저 프록시에 `CONNECT`를 직접 보내 본다: 프록시에 닿는가, 407 이면 어떤 인증 방식을 요구하는가
//!    (`Proxy-Authenticate`: Basic 이 있으면 계정 문제, Negotiate·NTLM 이면 통합 인증 — 켜져 있으면(Windows) 중계기와 같은 코드로
//!    실제 SSPI 핸드셰이크까지 해서 통과·거절을 가린다).
//!    `https://` 프록시면 같은 길에서 먼저 프록시와 TLS 를 맺는다 — 실패는 [`ProbeOutcome::ProxyTls`](인증서를 못 믿음·이름 불일치·
//!    평문 프록시). `http://`로 적었는데 프록시가 TLS 로 답해도 같은 결과(`https://`로 바꿔 보라는 안내).
//! 3. 그다음 [`RestClient`]로 `HEAD`(허용 목록 = 그 주소 하나, 통합 인증이면 중계기를 거친다) — TLS 검사 장비(회사 루트 인증서)·이름 풀이를 가린다.
//!
//! 결과 글에는 계정·암호·`Authorization`을 넣지 않는다(프록시 주소는 `host:port`만).

use std::time::{Duration, Instant};

use url::Url;

use crate::client::{ClientOptions, Request, RestClient, RestError};
use crate::guard::{NetGuard, Refusal};
use crate::proxy::{ProxyPlan, ProxySettings, RouteInfo, RouteSource};

/// 결과 분류.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProbeOutcome {
    /// 응답을 받았다(상태 번호는 무엇이든 — 닿았다는 뜻).
    Ok { status: u16 },
    /// 응답을 받았다 — 프록시를 Windows 통합 인증(`scheme` = `Negotiate`/`NTLM`)으로 통과했다.
    OkIntegrated { status: u16, scheme: String },
    /// 프록시 서버에 연결하지 못했다(주소·포트·방화벽, 이름 풀이 포함).
    ProxyUnreachable(String),
    /// 프록시가 Basic 인증을 요구하는데 계정이 없다.
    ProxyAuthRequired,
    /// 계정을 보냈는데 407 — 계정·암호가 틀렸다(Basic 을 받는 프록시).
    ProxyAuthRejected,
    /// 프록시가 Windows 통합 인증(Negotiate·NTLM·Kerberos)만 받는데 통합 인증이 꺼져 있다. `schemes` = 프록시가 말한 방식.
    ProxyAuthIntegrated { schemes: Vec<String> },
    /// 통합 인증을 했는데 프록시가 거절했다(지금 Windows 계정이 프록시 권한이 없거나 SPN 문제). `detail`에 비밀 없음.
    ProxyAuthIntegratedFailed { scheme: String, detail: String },
    /// 프록시가 통합 인증만 받는데 이 PC 는 Windows 가 아니다.
    ProxyAuthIntegratedUnsupported { schemes: Vec<String> },
    /// 프록시가 연결을 거절했다(403 등 — 사내 정책).
    ProxyRefused { status: u16 },
    /// `https://` 프록시와 TLS 를 맺지 못했다(프록시 인증서를 못 믿음·이름 불일치·평문 프록시), 또는 `http://`로 적었는데
    /// 프록시가 TLS 로 답했다. `detail`에 비밀 없음(프록시 `host:port`와 TLS 까닭만).
    ProxyTls { problem: crate::tls::ProxyTlsProblem, detail: String },
    /// 서버 인증서를 믿을 수 없다(사내 TLS 검사 장비의 회사 루트 인증서가 OS 에 없을 때가 흔하다).
    TlsUntrusted(String),
    /// 그 밖 TLS 오류.
    Tls(String),
    /// 이름을 풀지 못했다.
    Dns(String),
    /// 허용 목록·주소 검사가 막았다(사설 주소 등).
    Refused(String),
    Timeout,
    /// 그 밖.
    Failed(String),
}

/// 연결 시험 보고.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbeReport {
    pub route: RouteInfo,
    pub outcome: ProbeOutcome,
    pub elapsed: Duration,
}

/// `url`(https 권장)로 시험한다. 실제 요청을 하나 보낸다(본문 없음, 응답 본문 64 KB 까지).
pub async fn probe(settings: &ProxySettings, url: &Url, timeout: Duration) -> ProbeReport {
    let started = Instant::now();
    let done = |route: RouteInfo, outcome: ProbeOutcome| ProbeReport { route, outcome, elapsed: started.elapsed() };
    let direct = RouteInfo { proxy: None, source: RouteSource::Direct, note: None };
    let plan = match ProxyPlan::from_settings(settings) {
        Ok(p) => p,
        Err(e) => return done(direct, ProbeOutcome::Failed(e)),
    };
    let route = match &plan {
        None => direct,
        Some(p) => {
            let (p, u) = (p.clone(), url.clone());
            match tokio::task::spawn_blocking(move || p.describe(&u)).await {
                Ok(r) => r,
                Err(e) => return done(direct, ProbeOutcome::Failed(e.to_string())),
            }
        }
    };
    // HTTPS 를 프록시로: 먼저 CONNECT 를 직접(어떤 인증을 요구하는지 보려고 — 중계기 아니라 사내 프록시에)
    let mut integrated = None;
    if url.scheme() == "https"
        && let Some(proxy) = plan.as_ref().and_then(|p| p.upstream_route(url))
    {
        match connect_probe(&proxy, url, timeout).await {
            Ok(s) => integrated = s,
            Err(o) => return done(route, o),
        }
    }
    let rule = match (url.host_str(), url.port()) {
        (Some(h), Some(p)) => format!("{}://{h}:{p}", url.scheme()),
        (Some(h), None) => format!("{}://{h}", url.scheme()),
        _ => return done(route, ProbeOutcome::Failed("the test address has no host".into())),
    };
    let guard = match NetGuard::parse(&[rule], &[] as &[String]) {
        Ok(g) => g,
        Err(e) => return done(route, ProbeOutcome::Failed(e)),
    };
    let client = match RestClient::new(guard, &ClientOptions { proxy: Some(settings.clone()), connect_timeout: timeout, ..Default::default() }) {
        Ok(c) => c,
        Err(e) => return done(route, classify(e)),
    };
    let req = Request { method: "HEAD".into(), url: url.clone(), headers: vec![], body: None, timeout: Some(timeout), max_bytes: 64 * 1024 };
    let outcome = match client.send(req).await {
        Ok(r) => match integrated {
            Some(s) => ProbeOutcome::OkIntegrated { status: r.status, scheme: s.to_string() },
            None => ProbeOutcome::Ok { status: r.status },
        },
        Err(e) => classify(e),
    };
    done(route, outcome)
}

fn classify(e: RestError) -> ProbeOutcome {
    if e.is_proxy_auth() {
        return match &e {
            RestError::Connect(s) if s.starts_with(crate::relay::PROXY_INTEGRATED_FAILED) => {
                ProbeOutcome::ProxyAuthIntegratedFailed { scheme: String::new(), detail: String::new() }
            }
            RestError::Connect(s) if s.starts_with(crate::relay::PROXY_INTEGRATED_UNSUPPORTED) => ProbeOutcome::ProxyAuthIntegratedUnsupported { schemes: vec![] },
            _ => ProbeOutcome::ProxyAuthRequired,
        };
    }
    match e {
        RestError::Timeout => ProbeOutcome::Timeout,
        RestError::Tls(s) => {
            let l = s.to_ascii_lowercase();
            if l.contains("unknownissuer") || l.contains("unknown issuer") || l.contains("not trusted") || l.contains("untrusted") || l.contains("invalid peer certificate")
            {
                ProbeOutcome::TlsUntrusted(s)
            } else {
                ProbeOutcome::Tls(s)
            }
        }
        RestError::Refused(Refusal::ProxyLookup { host }) => ProbeOutcome::Dns(host),
        RestError::Refused(r) => ProbeOutcome::Refused(r.to_string()),
        RestError::Connect(s) => {
            let l = s.to_ascii_lowercase();
            if l.contains("dns") || l.contains("lookup") || l.contains("no such host") || l.contains("not known") || l.contains("has no address") {
                ProbeOutcome::Dns(s)
            } else {
                ProbeOutcome::Failed(s)
            }
        }
        other => ProbeOutcome::Failed(other.to_string()),
    }
}

/// 프록시에 `CONNECT host:port`를 보내 본다(중계기와 같은 코드 — 407 이면 Basic·통합 인증 협상까지).
/// 2xx 면 `Ok(쓴 통합 인증 방식)`(다음 단계로), 그 밖은 결과.
async fn connect_probe(proxy: &Url, target: &Url, timeout: Duration) -> Result<Option<&'static str>, ProbeOutcome> {
    let Some(host) = proxy.host_str().map(|h| h.trim_start_matches('[').trim_end_matches(']').to_string()) else { return Ok(None) };
    let port = proxy.port_or_known_default().unwrap_or(8080);
    if proxy.scheme() != "http" && proxy.scheme() != "https" {
        return Ok(None);
    }
    let dest = format!("{}:{}", target.host_str().unwrap_or(""), target.port_or_known_default().unwrap_or(443));
    use crate::relay::{AuthUsed, Failure};
    match crate::relay::probe_connect(proxy, &dest, timeout).await {
        Ok((200..=299, AuthUsed::Integrated(s))) => Ok(Some(s)),
        Ok((200..=299, _)) => Ok(None),
        Ok((code, _)) => Err(ProbeOutcome::ProxyRefused { status: code }),
        Err(Failure::Unreachable(e)) => Err(ProbeOutcome::ProxyUnreachable(e)),
        Err(Failure::Tls { problem, detail }) => Err(ProbeOutcome::ProxyTls { problem, detail: format!("{}: {detail}", crate::proxy::proxy_label(proxy)) }),
        Err(Failure::Timeout) => Err(ProbeOutcome::Timeout),
        Err(Failure::BadAnswer(e)) => Err(ProbeOutcome::ProxyUnreachable(format!("{host}:{port}: {e}"))),
        Err(Failure::AuthRequired { .. }) => Err(ProbeOutcome::ProxyAuthRequired),
        Err(Failure::BasicRejected) => Err(ProbeOutcome::ProxyAuthRejected),
        Err(Failure::IntegratedRejected { scheme, detail }) => Err(ProbeOutcome::ProxyAuthIntegratedFailed { scheme: scheme.to_string(), detail }),
        Err(Failure::IntegratedUnavailable { schemes }) => Err(if crate::relay::integrated_auth() && !crate::relay::integrated_auth_supported() {
            ProbeOutcome::ProxyAuthIntegratedUnsupported { schemes }
        } else {
            ProbeOutcome::ProxyAuthIntegrated { schemes }
        }),
    }
}
