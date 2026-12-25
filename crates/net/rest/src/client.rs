//! reqwest 클라이언트(허용 목록·SSRF 리졸버·리다이렉트 검사·응답 크기 한도).

use std::net::SocketAddr;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use tokio::sync::Semaphore;
use url::Url;

use crate::guard::{NetGuard, Refusal};
use crate::proxy::{ProxyPlan, ProxySettings};

/// 클라이언트 설정.
#[derive(Clone, Debug)]
pub struct ClientOptions {
    pub connect_timeout: Duration,
    pub user_agent: String,
    /// 따라갈 리다이렉트 수(걸음마다 허용 목록 검사).
    pub max_redirects: usize,
    /// 프록시. `None` = 프로세스 설정([`crate::set_process_proxy`], 정하지 않았으면 프록시 없음).
    pub proxy: Option<ProxySettings>,
}

impl Default for ClientOptions {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(15),
            user_agent: concat!("lumiStudio/", env!("CARGO_PKG_VERSION")).into(),
            max_redirects: 5,
            proxy: None,
        }
    }
}

/// 요청 하나.
#[derive(Clone, Debug)]
pub struct Request {
    /// `GET`, `POST` …(대문자).
    pub method: String,
    pub url: Url,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    /// 연결부터 본문 끝까지.
    pub timeout: Option<Duration>,
    /// 응답 본문 한도(바이트). 넘으면 연결을 끊고 [`RestError::TooLarge`].
    pub max_bytes: usize,
}

/// 응답(본문까지 읽은 것).
#[derive(Clone, Debug)]
pub struct Response {
    pub status: u16,
    pub reason: String,
    /// 이름은 소문자, 받은 순서.
    pub headers: Vec<(String, String)>,
    /// 마지막 URL(리다이렉트 뒤).
    pub url: Url,
    pub body: Vec<u8>,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

/// 오류 분류(docs/13 `RestError`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RestError {
    /// 허용 목록·SSRF 검사가 막았다(요청을 보내지 않았거나 리다이렉트를 멈췄다).
    Refused(Refusal),
    /// 메서드·헤더·본문이 잘못됐다.
    InvalidRequest(String),
    Timeout,
    Connect(String),
    Tls(String),
    /// 응답 본문이 한도를 넘었다.
    TooLarge(usize),
    /// 그 밖(본문 읽기 중 끊김 등).
    Other(String),
}

impl std::fmt::Display for RestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RestError::Refused(r) => write!(f, "{r}"),
            RestError::InvalidRequest(s) => write!(f, "invalid request: {s}"),
            RestError::Timeout => write!(f, "timed out"),
            RestError::Connect(s) => write!(f, "connection failed: {s}"),
            RestError::Tls(s) => write!(f, "TLS error: {s}"),
            RestError::TooLarge(n) => write!(f, "the response body exceeds {n} bytes"),
            RestError::Other(s) => write!(f, "{s}"),
        }
    }
}

impl std::error::Error for RestError {}

impl RestError {
    /// 다시 해 볼 만한 오류(연결·시간 초과). 허용 목록·크기·요청 오류는 아니다.
    pub fn is_transient(&self) -> bool {
        !self.is_proxy_auth() && matches!(self, RestError::Timeout | RestError::Connect(_) | RestError::Other(_))
    }

    /// 프록시가 HTTP 407 로 인증을 요구했거나 통합 인증이 거절됐다([`crate::PROXY_AUTH_REQUIRED`]·[`crate::PROXY_INTEGRATED_FAILED`]·
    /// [`crate::PROXY_INTEGRATED_UNSUPPORTED`]). 다시 해도 소용없다.
    pub fn is_proxy_auth(&self) -> bool {
        matches!(self, RestError::Connect(s)
            if s.starts_with(crate::proxy::PROXY_AUTH_REQUIRED)
                || s.starts_with(crate::relay::PROXY_INTEGRATED_FAILED)
                || s.starts_with(crate::relay::PROXY_INTEGRATED_UNSUPPORTED))
    }
}

/// 프로세스 전체 동시 요청 한도(스크립트 여러 개가 함께 돌아도).
pub const MAX_CONCURRENT: usize = 8;

fn global_limit() -> &'static Semaphore {
    static LIMIT: OnceLock<Semaphore> = OnceLock::new();
    LIMIT.get_or_init(|| Semaphore::new(MAX_CONCURRENT))
}

/// 사람이 손대면 안 되는 헤더(요청 밀반입·연결 상태).
const FORBIDDEN_HEADERS: [&str; 9] =
    ["host", "content-length", "transfer-encoding", "connection", "upgrade", "te", "trailer", "keep-alive", "proxy-authorization"];

/// 허용 목록을 지키는 REST 클라이언트. 연결 풀을 쓰므로 실행 하나에 하나를 만들어 돌려 쓴다.
pub struct RestClient {
    http: reqwest::Client,
    guard: Arc<NetGuard>,
    /// 프록시 길(없으면 예전처럼 바로 — 리다이렉트도 reqwest 가 따라간다).
    proxy: Option<Arc<ProxyPlan>>,
    max_redirects: usize,
}

impl RestClient {
    pub fn new(guard: NetGuard, opts: &ClientOptions) -> Result<Self, RestError> {
        let guard = Arc::new(guard);
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        // OS 인증서 저장소 검증기. 목적지와 `https://` 프록시(reqwest 가 프록시에 TLS 로 붙을 때) 모두 이 구성을 쓴다
        let verifier = crate::tls::verifier(&provider).map_err(RestError::Tls)?;
        let tls = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| RestError::Tls(e.to_string()))?
            .dangerous()
            .with_custom_certificate_verifier(verifier)
            .with_no_client_auth();
        // 명시한 설정이 먼저, 없으면 프로세스 설정(한 번 만든 길을 같이 쓴다 — PAC 캐시), 그것도 없으면 프록시 없음
        let proxy = match &opts.proxy {
            Some(s) => ProxyPlan::from_settings(s).map_err(RestError::InvalidRequest)?,
            None => crate::proxy::process_plan().transpose().map_err(RestError::InvalidRequest)?.flatten(),
        };
        let redirect_guard = guard.clone();
        let max = opts.max_redirects;
        let redirect = if proxy.is_some() {
            // 프록시로 가는 걸음은 보내기 전 사전 검사(DNS)가 필요해 직접 따라간다(`exchange`)
            reqwest::redirect::Policy::none()
        } else {
            reqwest::redirect::Policy::custom(move |attempt| {
                if attempt.previous().len() > max {
                    return attempt.error(Refusal::TooManyRedirects(max));
                }
                match redirect_guard.check_url(attempt.url()) {
                    Ok(()) => attempt.follow(),
                    Err(r) => attempt.error(r),
                }
            })
        };
        let mut builder = reqwest::Client::builder()
            .tls_backend_preconfigured(tls)
            .connect_timeout(opts.connect_timeout)
            .user_agent(opts.user_agent.clone())
            .redirect(redirect)
            .referer(false)
            .dns_resolver(Arc::new(GuardResolver {
                guard: guard.clone(),
                proxy: proxy.clone(),
            }));
        builder = match &proxy {
            // 프록시를 거치면 대상 이름을 프록시가 푼다 — 그래서 보내기 전에 이 PC 에서 풀어 검사한다(`preflight`)
            Some(plan) => {
                let plan = plan.clone();
                builder.proxy(reqwest::Proxy::custom(move |u| plan.route(u)))
            }
            None => builder.no_proxy(),
        };
        let http = builder.build().map_err(|e| RestError::Other(chain(&e)))?;
        Ok(Self { http, guard, proxy, max_redirects: opts.max_redirects })
    }

    pub fn guard(&self) -> &NetGuard {
        &self.guard
    }

    /// 이 URL 이 프록시로 가는가.
    pub fn proxied(&self, url: &Url) -> bool {
        self.proxy.as_ref().is_some_and(|p| p.route(url).is_some())
    }

    /// 프록시로 보낼 요청의 사전 검사: 이 PC 에서 이름을 풀어 모든 주소를 허용 목록 규칙으로 본다(프록시가 이름을 풀므로
    /// 리졸버 검사가 불리지 않는다). 하나라도 막히면 거절, 못 풀면 [`Refusal::ProxyLookup`].
    async fn preflight(&self, url: &Url) -> Result<(), RestError> {
        let Some(url::Host::Domain(d)) = url.host() else { return Ok(()) };
        let name = d.trim_end_matches('.').to_string();
        let port = url.port_or_known_default().unwrap_or(443);
        let lookup = || RestError::Refused(Refusal::ProxyLookup { host: name.clone() });
        let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), port)).await.map_err(|_| lookup())?.collect();
        if found.is_empty() {
            return Err(lookup());
        }
        for a in found {
            self.guard.check_resolved(&name, a.ip()).map_err(RestError::Refused)?;
        }
        Ok(())
    }

    /// 요청을 보내 응답 머리까지 받는다. 프록시가 켜졌으면 리다이렉트를 걸음마다 검사하며 직접 따라간다.
    async fn exchange(&self, req: &Request, with_body: bool) -> Result<reqwest::Response, RestError> {
        let mut method = reqwest::Method::from_bytes(req.method.as_bytes()).map_err(|_| RestError::InvalidRequest(format!("method {}", req.method)))?;
        let mut headers = Vec::with_capacity(req.headers.len());
        for (k, v) in &req.headers {
            let lower = k.to_ascii_lowercase();
            if FORBIDDEN_HEADERS.contains(&lower.as_str()) {
                return Err(RestError::InvalidRequest(format!("header '{k}' cannot be set")));
            }
            let name = reqwest::header::HeaderName::from_bytes(k.as_bytes()).map_err(|_| RestError::InvalidRequest(format!("header name '{k}'")))?;
            let value = reqwest::header::HeaderValue::from_str(v).map_err(|_| RestError::InvalidRequest(format!("header '{k}' has an invalid value")))?;
            headers.push((name, value));
        }
        let mut url = req.url.clone();
        let mut body = if with_body { req.body.clone() } else { None };
        let deadline = req.timeout.map(|t| std::time::Instant::now() + t);
        let mut hops = 0usize;
        loop {
            self.guard.check_url(&url).map_err(RestError::Refused)?;
            if let Some(plan) = &self.proxy {
                // PAC 면 해석을 다른 스레드에서 미리(연결 중 막히지 않게)
                plan.prepare(&url).await;
            }
            if self.proxied(&url) {
                self.preflight(&url).await?;
            }
            let mut b = self.http.request(method.clone(), url.clone());
            for (k, v) in &headers {
                b = b.header(k.clone(), v.clone());
            }
            if let Some(d) = deadline {
                let left = d.saturating_duration_since(std::time::Instant::now());
                if left.is_zero() {
                    return Err(RestError::Timeout);
                }
                b = b.timeout(left);
            }
            if let Some(body) = body.clone() {
                b = b.body(body);
            }
            let resp = b.send().await.map_err(map_error)?;
            // 평문 HTTP 를 프록시로 보내면 407 은 응답으로 온다(HTTPS 는 CONNECT 에서 오류로 — `map_error`)
            if resp.status().as_u16() == 407 && self.proxied(&url) {
                return Err(RestError::Connect(crate::relay::proxy_auth_error_text()));
            }
            if self.proxy.is_none() || !resp.status().is_redirection() {
                return Ok(resp);
            }
            let Some(next) = resp.headers().get(reqwest::header::LOCATION).and_then(|v| v.to_str().ok()).and_then(|l| url.join(l).ok()) else {
                return Ok(resp);
            };
            hops += 1;
            if hops > self.max_redirects {
                return Err(RestError::Refused(Refusal::TooManyRedirects(self.max_redirects)));
            }
            let status = resp.status().as_u16();
            if status == 303 || ((status == 301 || status == 302) && method == reqwest::Method::POST) {
                if method != reqwest::Method::HEAD {
                    method = reqwest::Method::GET;
                }
                body = None;
            }
            // 다른 곳으로 가면 자격 증명 머리를 떼어 낸다(reqwest 자동 리다이렉트와 같은 규칙)
            if next.origin() != url.origin() {
                headers.retain(|(k, _)| !matches!(k.as_str(), "authorization" | "cookie" | "www-authenticate"));
            }
            url = next;
        }
    }

    /// 보내고 본문까지 읽는다. 이 미래를 버리면(취소) 연결을 닫는다.
    pub async fn send(&self, req: Request) -> Result<Response, RestError> {
        let _permit = global_limit().acquire().await.map_err(|e| RestError::Other(e.to_string()))?;
        let mut resp = self.exchange(&req, true).await?;
        if resp.content_length().is_some_and(|n| n > req.max_bytes as u64) {
            return Err(RestError::TooLarge(req.max_bytes));
        }
        let status = resp.status();
        let headers = resp
            .headers()
            .iter()
            .map(|(k, v)| (k.as_str().to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned()))
            .collect();
        let url = resp.url().clone();
        let mut body = Vec::new();
        while let Some(chunk) = resp.chunk().await.map_err(map_error)? {
            if body.len() + chunk.len() > req.max_bytes {
                return Err(RestError::TooLarge(req.max_bytes));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Response { status: status.as_u16(), reason: status.canonical_reason().unwrap_or("").to_string(), headers, url, body })
    }

    /// 보내고 본문을 조각마다 `sink(전체 길이(알면), 조각)`에 넘긴다(큰 파일 내려받기: 본문을 메모리에 모으지 않는다).
    /// 상태가 2xx 가 아니면 본문을 읽지 않고 돌려준다. 한도(`max_bytes`)는 받은 바이트로 센다(Content-Length 를 믿지 않음).
    /// `sink`가 `Err`를 내면 연결을 끊고 [`RestError::Other`]. 돌려주는 [`Response::body`]는 비어 있다.
    pub async fn download(&self, req: Request, sink: impl FnMut(Option<u64>, &[u8]) -> Result<(), String>) -> Result<Response, RestError> {
        self.download_with_head(req, |_| Ok(()), sink).await
    }

    /// [`download`](Self::download)와 같되, 2xx 응답이면 본문을 읽기 **전에** 머리(`head`, 본문 빈 [`Response`])를 넘긴다
    /// (이어받기: 받는 중에 끊겨도 ETag·전체 크기를 남겨 두려고). `head`가 `Err`를 내면 본문을 읽지 않고 [`RestError::Other`].
    pub async fn download_with_head(
        &self,
        req: Request,
        head: impl FnOnce(&Response) -> Result<(), String>,
        mut sink: impl FnMut(Option<u64>, &[u8]) -> Result<(), String>,
    ) -> Result<Response, RestError> {
        let _permit = global_limit().acquire().await.map_err(|e| RestError::Other(e.to_string()))?;
        let mut resp = self.exchange(&req, false).await?;
        let status = resp.status();
        let headers = resp
            .headers()
            .iter()
            .map(|(k, v)| (k.as_str().to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned()))
            .collect();
        let url = resp.url().clone();
        let out = Response { status: status.as_u16(), reason: status.canonical_reason().unwrap_or("").to_string(), headers, url, body: Vec::new() };
        if !status.is_success() {
            return Ok(out);
        }
        let total = resp.content_length();
        if total.is_some_and(|n| n > req.max_bytes as u64) {
            return Err(RestError::TooLarge(req.max_bytes));
        }
        head(&out).map_err(RestError::Other)?;
        let mut got = 0usize;
        while let Some(chunk) = resp.chunk().await.map_err(map_error)? {
            got += chunk.len();
            if got > req.max_bytes {
                return Err(RestError::TooLarge(req.max_bytes));
            }
            sink(total, &chunk).map_err(RestError::Other)?;
        }
        Ok(out)
    }
}

/// 리졸버: DNS 결과에서 이 이름에 허용된 주소만 남긴다(연결은 남긴 주소로만 간다).
struct GuardResolver {
    guard: Arc<NetGuard>,
    /// 프록시 길: 그 프록시 서버 이름(사람·PAC 가 정한 것)은 루프백·사설 주소 허락, 링크 로컬·금지 주소는 거절.
    proxy: Option<Arc<ProxyPlan>>,
}

impl Resolve for GuardResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let guard = self.guard.clone();
        let host = name.as_str().to_string();
        let is_proxy = self.proxy.as_ref().is_some_and(|p| p.is_proxy_host(&host));
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), 0)).await?.collect();
            let mut refused = None;
            let ok: Vec<SocketAddr> = found
                .into_iter()
                .filter(|a| match proxy_or_guard(is_proxy, &guard, &host, a.ip()) {
                    Ok(()) => true,
                    Err(r) => {
                        refused = Some(r);
                        false
                    }
                })
                .collect();
            if ok.is_empty() {
                let e: Box<dyn std::error::Error + Send + Sync> = match refused {
                    Some(r) => Box::new(r),
                    None => format!("'{host}' has no address").into(),
                };
                return Err(e);
            }
            Ok(Box::new(ok.into_iter()) as Addrs)
        })
    }
}

/// 프록시 서버 이름이면 주소 종류만(루프백·사설·공개 허락), 아니면 허용 목록 검사.
fn proxy_or_guard(is_proxy: bool, guard: &NetGuard, host: &str, ip: std::net::IpAddr) -> Result<(), Refusal> {
    if !is_proxy {
        return guard.check_resolved(host, ip);
    }
    match crate::guard::classify(ip) {
        crate::guard::AddrClass::Public | crate::guard::AddrClass::Loopback | crate::guard::AddrClass::Private => Ok(()),
        class => Err(Refusal::InternalAddress { host: host.to_string(), ip, class }),
    }
}

fn find_refusal(e: &(dyn std::error::Error + 'static)) -> Option<Refusal> {
    let mut cur: Option<&(dyn std::error::Error + 'static)> = Some(e);
    while let Some(x) = cur {
        if let Some(r) = x.downcast_ref::<Refusal>() {
            return Some(r.clone());
        }
        cur = x.source();
    }
    None
}

fn has_tls_error(e: &(dyn std::error::Error + 'static)) -> bool {
    let mut cur: Option<&(dyn std::error::Error + 'static)> = Some(e);
    while let Some(x) = cur {
        if x.downcast_ref::<rustls::Error>().is_some() {
            return true;
        }
        cur = x.source();
    }
    false
}

/// 오류 사슬 글(URL 은 넣지 않는다: 쿼리에 비밀이 있을 수 있다).
fn chain(e: &(dyn std::error::Error + 'static)) -> String {
    let mut parts = vec![e.to_string()];
    let mut cur = e.source();
    while let Some(x) = cur {
        let s = x.to_string();
        if !parts.iter().any(|p| p.contains(&s)) {
            parts.push(s);
        }
        cur = x.source();
    }
    parts.join(": ")
}

fn map_error(e: reqwest::Error) -> RestError {
    let e = e.without_url();
    if let Some(r) = find_refusal(&e) {
        return RestError::Refused(r);
    }
    if e.is_timeout() {
        return RestError::Timeout;
    }
    if has_tls_error(&e) {
        return RestError::Tls(chain(&e));
    }
    let text = chain(&e);
    if text.contains("proxy authorization required") {
        // hyper-util 터널(CONNECT)이 407 을 받았다(중계기를 거쳤으면 중계기가 남긴 까닭으로 글을 고른다)
        return RestError::Connect(crate::relay::proxy_auth_error_text());
    }
    if e.is_connect() {
        return RestError::Connect(chain(&e));
    }
    RestError::Other(chain(&e))
}
