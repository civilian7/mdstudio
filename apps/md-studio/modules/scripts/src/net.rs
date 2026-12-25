//! 확장의 네트워크(`fetch`)·비밀(`sc.secrets.get`)·URL 풀기. 원본 `LumiMD.Plugins`의 망 울타리 규칙:
//!
//! - **매니페스트 `network`가 정한 곳으로만** 나간다(`lumi-rest` [`NetGuard`]: HTTPS 기본, 평문은 `http://`로 적은 항목·`*`만,
//!   DNS 결과까지 루프백·사설·링크 로컬 차단, 리다이렉트 걸음마다 다시 검사). `"*"` = 어느 공개 사이트든(그 확장은 비밀을 못 가진다).
//! - 호스트가 바뀌는 리다이렉트에서는 인증 머리(Authorization·Cookie)를 떼어 낸다 — reqwest 0.13 `remove_sensitive_headers`(소스 확인).
//! - 비밀 값은 앱이 OS 키 저장소에서 꺼내 실행 전에 넘긴다([`NetOptions::secrets`]). 매니페스트에 선언한 이름만 돌려주고, 출력·오류
//!   글에서는 `[secret:이름]`으로 가린다.
//! - 동기 호출: 요청은 이 모듈의 tokio 런타임에서 돌고 스크립트 스레드는 [`RunControl::wait`]로 취소·벽시계를 본다. 멈추면 요청을
//!   버려(abort) 소켓을 닫는다. 실행 하나의 요청 수 한도·본문 한도가 있다.

use std::cell::RefCell;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use lumi_rest::{ClientOptions, HostRule, NetGuard, Request, RestClient, RestError, Url};
use lumi_script::{RunControl, WaitError};
use serde_json::{Value, json};

use crate::Manifest;

/// 실행 하나의 망·비밀 설정(앱이 채운다).
#[derive(Clone, Debug, Default)]
pub struct NetOptions {
    /// (비밀 이름, 값) — 매니페스트에 선언했고 사용자가 넣어 둔 것만.
    pub secrets: Vec<(String, String)>,
    /// 요청 수 한도(0 = 기본 1,000).
    pub max_requests: usize,
    /// **시험 전용**: URL 앞부분 바꾸기(`https://api.github.com` → `http://127.0.0.1:포트`). 허용 검사는 원래 URL 로 하고,
    /// 바꾼 곳으로 보낸다. 앱은 쓰지 않는다.
    #[doc(hidden)]
    pub rewrite: Vec<(String, String)>,
    /// 이 확장이 `calls` 로 부를 수 있는 다른 확장들(앱이 켜져 있고 실행을 허락한 것만 채운다). 한 단계만 — 부른 쪽 안에서
    /// 다시 다른 확장을 부르지 못한다(부를 때 비운다).
    pub peers: Vec<Peer>,
}

/// `calls` 로 부를 다른 확장 하나(폴더·매니페스트·그 확장의 망·비밀 설정).
#[derive(Clone, Debug)]
pub struct Peer {
    pub dir: std::path::PathBuf,
    pub manifest: Manifest,
    pub net: NetOptions,
    /// 그 확장 **자신의** 저장소 사본(앱이 채운다 — 없으면 빈 저장소). 불린 확장은 부른 쪽 저장소를 보지 못하고, 불린 동안 고친
    /// 저장소는 버린다(2026-11-15 보안 점검 M6 — 예전에는 부른 쪽 저장소를 그대로 읽고 고쳤다).
    pub storage: Option<serde_json::Map<String, serde_json::Value>>,
}

/// 부른 쪽이 `calls` 로 빌려 쓰게 되는 접속할 곳: 부를 확장들(`peers` 가운데 `calls` 에 적힌 id)의 `network` 합집합(겹치면 한 번).
/// 실행 확인 상자가 부른 쪽 권한과 **함께** 보인다 — 부른 쪽 머리 주석에 `@network` 가 없어도 불린 쪽이 접속할 수 있다.
pub fn borrowed_network(caller: &Manifest, peers: &[Manifest]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for call in &caller.calls {
        let Some((id, _)) = call.split_once('.') else { continue };
        let Some(p) = peers.iter().find(|p| p.id == crate::id_key(id) && p.id != caller.id) else { continue };
        for h in &p.network {
            if !out.iter().any(|x| x.eq_ignore_ascii_case(h)) {
                out.push(h.clone());
            }
        }
    }
    out
}

/// 한 실행에서 동시에 기다리는 요청 수 한도(`Promise.all` 로 여럿 보낼 때).
pub const MAX_PARALLEL: usize = 16;

/// 보낸 뒤 아직 받지 않은 요청.
struct Pending {
    rx: std::sync::mpsc::Receiver<Result<lumi_rest::Response, RestError>>,
    abort: tokio::task::AbortHandle,
    deadline: Instant,
    timeout: Duration,
    /// 응답에 보일 원래 URL(시험 바꾸기였을 때).
    url: Url,
}

/// 응답 본문 기본 한도.
pub const MAX_BODY: usize = 20 * 1024 * 1024;
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_TIMEOUT: Duration = Duration::from_secs(300);

fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("md-script-net").enable_all().build().expect("tokio runtime")
    })
}

/// 매니페스트 `network`의 허용 목록. 비면 `None`(망 없음).
pub fn guard_for(manifest: &Manifest) -> Result<Option<NetGuard>, String> {
    if manifest.network.is_empty() {
        return Ok(None);
    }
    let mut rules = Vec::new();
    for h in &manifest.network {
        if h.trim() == "*" {
            rules.push(HostRule::any_public());
        } else {
            rules.push(HostRule::parse(h, false)?);
        }
    }
    Ok(Some(NetGuard::new(rules)))
}

/// 사람이 읽는 접속할 곳(정보·확인 창).
pub fn network_display(manifest: &Manifest) -> Vec<String> {
    manifest
        .network
        .iter()
        .map(|h| if h.trim() == "*" { "*".to_string() } else { HostRule::parse(h, false).map(|r| r.display()).unwrap_or_else(|_| h.clone()) })
        .collect()
}

/// 실행 하나의 망 상태(스크립트 스레드에만 산다).
pub(crate) struct Net {
    guard: Option<NetGuard>,
    opts: NetOptions,
    client: RefCell<Option<Arc<RestClient>>>,
    test_client: RefCell<Option<Arc<RestClient>>>,
    count: RefCell<usize>,
    pending: RefCell<std::collections::HashMap<u64, Pending>>,
    next_id: RefCell<u64>,
}

impl Net {
    pub(crate) fn new(manifest: &Manifest, opts: NetOptions) -> Self {
        Self {
            guard: guard_for(manifest).ok().flatten(),
            opts,
            client: RefCell::new(None),
            test_client: RefCell::new(None),
            count: RefCell::new(0),
            pending: RefCell::new(std::collections::HashMap::new()),
            next_id: RefCell::new(0),
        }
    }

    /// 비밀 값을 출력에서 가린다.
    pub(crate) fn scrub(&self, text: &str) -> String {
        let mut out = text.to_string();
        for (name, value) in &self.opts.secrets {
            if value.len() >= 4 {
                out = out.replace(value.as_str(), &format!("[secret:{name}]"));
            }
        }
        out
    }

    pub(crate) fn secret(&self, manifest: &Manifest, name: &str) -> Result<String, String> {
        let Some(spec) = manifest.secrets.iter().find(|s| s.name == name) else {
            return Err(format!("SC_E_DENIED: secret '{name}' is not declared in manifest.json (secrets)"));
        };
        match self.opts.secrets.iter().find(|(n, _)| n == name) {
            Some((_, v)) if !v.is_empty() => Ok(v.clone()),
            _ => {
                let title = if spec.title.trim().is_empty() { spec.name.clone() } else { spec.title.clone() };
                Err(format!("SC_E_SECRET: set 「{title}」 in the script window (Secrets...)"))
            }
        }
    }

    fn client(&self, test: bool, guard: NetGuard) -> Result<Arc<RestClient>, RestError> {
        let slot = if test { &self.test_client } else { &self.client };
        if let Some(c) = slot.borrow().as_ref() {
            return Ok(c.clone());
        }
        let _enter = runtime().enter();
        let c = Arc::new(RestClient::new(guard, &ClientOptions { user_agent: concat!("MDStudio/", env!("CARGO_PKG_VERSION")).into(), ..Default::default() })?);
        *slot.borrow_mut() = Some(c.clone());
        Ok(c)
    }

    /// `fetch` 하나(보내고 기다리기). 돌려주는 JSON: 성공 `{status, statusText, url, headers, body, bodyBase64}`, 실패
    /// `{error:{name, message}}`. 멈춤(취소·한도)만 `Err` — 엔진이 실행을 끊는다.
    pub(crate) fn fetch(&self, req: &Value, control: &RunControl) -> Result<Value, WaitError> {
        let started = self.fetch_start(req);
        match started.get("id").and_then(Value::as_u64) {
            Some(id) => self.fetch_wait(id, control),
            None => Ok(started),
        }
    }

    /// 요청을 보내기만 한다(기다리지 않음): `{id}` 또는 `{error}`. JS `fetch` 가 보낸 뒤 한 번 양보하고 [`Net::fetch_wait`]로
    /// 받으므로 `Promise.all([fetch(a), fetch(b)])` 는 둘을 함께 보낸다.
    pub(crate) fn fetch_start(&self, req: &Value) -> Value {
        let fail = |name: &str, message: String| json!({ "error": { "name": name, "message": self.scrub(&message) } });
        if self.pending.borrow().len() >= MAX_PARALLEL {
            return fail("NetworkError", format!("too many requests at once (limit {MAX_PARALLEL})"));
        }
        let Some(guard) = &self.guard else {
            return fail("NetworkError", "SC_E_DENIED: this script has no network access (manifest.json network is empty)".into());
        };
        {
            let mut n = self.count.borrow_mut();
            let max = if self.opts.max_requests == 0 { 1000 } else { self.opts.max_requests };
            if *n >= max {
                return fail("NetworkError", format!("too many requests in one run (limit {max})"));
            }
            *n += 1;
        }
        let raw = req.get("url").and_then(Value::as_str).unwrap_or("");
        let url = match Url::parse(raw) {
            Ok(u) => u,
            Err(e) => return fail("TypeError", format!("fetch: invalid URL '{raw}': {e}")),
        };
        if let Err(r) = guard.check_url(&url) {
            return fail("NetworkError", format!("SC_E_DENIED: {r}"));
        }
        // 시험 전용 바꾸기
        let rewritten = self.opts.rewrite.iter().find(|(from, _)| url.as_str().starts_with(from.as_str())).map(|(from, to)| format!("{to}{}", &url.as_str()[from.len()..]));
        let (target, client) = match rewritten {
            Some(t) => {
                let tu = match Url::parse(&t) {
                    Ok(u) => u,
                    Err(e) => return fail("TypeError", e.to_string()),
                };
                let host = format!("{}:{}", tu.host_str().unwrap_or(""), tu.port_or_known_default().unwrap_or(80));
                let none: [String; 0] = [];
                let g = NetGuard::parse(&none, &[format!("http://{host}")]).unwrap_or_default();
                (tu, self.client(true, g))
            }
            None => (url.clone(), self.client(false, guard.clone())),
        };
        let client = match client {
            Ok(c) => c,
            Err(e) => return fail("NetworkError", e.to_string()),
        };
        let method = req.get("method").and_then(Value::as_str).unwrap_or("GET").to_ascii_uppercase();
        let headers: Vec<(String, String)> = req
            .get("headers")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|p| Some((p.get(0)?.as_str()?.to_string(), p.get(1)?.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        let body = req.get("body").and_then(Value::as_str).map(|s| s.as_bytes().to_vec());
        let timeout = req.get("timeout_ms").and_then(Value::as_f64).filter(|t| *t > 0.0).map(|t| Duration::from_millis(t as u64)).unwrap_or(DEFAULT_TIMEOUT).min(MAX_TIMEOUT);
        let request = Request { method, url: target, headers, body, timeout: Some(timeout), max_bytes: MAX_BODY };
        let (tx, rx) = std::sync::mpsc::channel();
        let task = runtime().spawn(async move {
            let _ = tx.send(client.send(request).await);
        });
        let abort = task.abort_handle();
        let deadline = Instant::now() + timeout + Duration::from_secs(2);
        let id = {
            let mut n = self.next_id.borrow_mut();
            *n += 1;
            *n
        };
        self.pending.borrow_mut().insert(id, Pending { rx, abort, deadline, timeout, url });
        json!({ "id": id })
    }

    /// 보낸 요청 하나를 받는다. 이미 받았거나 모르는 번호면 오류 JSON.
    pub(crate) fn fetch_wait(&self, id: u64, control: &RunControl) -> Result<Value, WaitError> {
        let fail = |name: &str, message: String| Ok(json!({ "error": { "name": name, "message": self.scrub(&message) } }));
        let Some(Pending { rx, abort, deadline, timeout, url }) = self.pending.borrow_mut().remove(&id) else {
            return fail("TypeError", format!("fetch: unknown request {id}"));
        };
        let r = control.wait(
            Some(deadline),
            |max| match rx.recv_timeout(max) {
                Ok(v) => Some(v),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Some(Err(RestError::Other("the request task ended".into()))),
            },
            || abort.abort(),
        );
        let resp = match r {
            Ok(Ok(resp)) => resp,
            Ok(Err(RestError::Timeout)) | Err(WaitError::Deadline) => return fail("TimeoutError", format!("fetch: timed out after {} ms", timeout.as_millis())),
            Ok(Err(RestError::Refused(r))) => return fail("NetworkError", format!("SC_E_DENIED: {r}")),
            Ok(Err(e)) => return fail("TypeError", format!("fetch failed: {e}")),
            Err(e @ WaitError::Stopped(_)) => return Err(e),
        };
        let ct = resp.header("content-type").unwrap_or("").to_string();
        let text = decode(&resp.body, &ct);
        // 시험 바꾸기였으면 응답 URL 은 원래 URL 기준으로 보인다
        let shown = if self.opts.rewrite.is_empty() { resp.url.to_string() } else { url.to_string() };
        Ok(json!({
            "status": resp.status,
            "statusText": resp.reason,
            "url": shown,
            "headers": resp.headers.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
            "body": text,
            "bodyBase64": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &resp.body),
        }))
    }
}

/// 본문 글: `charset=`을 보고(없으면 UTF-8, BOM 우선) 바꾼다.
fn decode(body: &[u8], content_type: &str) -> String {
    let label = content_type.split(';').filter_map(|p| p.trim().strip_prefix("charset=")).next().map(|s| s.trim_matches('"').to_string());
    let enc = label.and_then(|l| encoding_rs::Encoding::for_label(l.as_bytes())).unwrap_or(encoding_rs::UTF_8);
    let (text, _, _) = enc.decode(body);
    text.into_owned()
}

/// `new URL(input, base)` 의 부분들(JSON). 틀리면 `Err`(TypeError 글).
pub(crate) fn url_parts(input: &str, base: Option<&str>) -> Result<Value, String> {
    let u = match base {
        Some(b) => Url::parse(b).and_then(|b| b.join(input)).map_err(|e| format!("Invalid URL: '{input}' ({e})"))?,
        None => Url::parse(input).map_err(|e| format!("Invalid URL: '{input}' ({e})"))?,
    };
    let host = match (u.host_str(), u.port()) {
        (Some(h), Some(p)) => format!("{h}:{p}"),
        (Some(h), None) => h.to_string(),
        _ => String::new(),
    };
    Ok(json!({
        "href": u.as_str(),
        "protocol": format!("{}:", u.scheme()),
        "username": u.username(),
        "password": u.password().unwrap_or(""),
        "host": host,
        "hostname": u.host_str().unwrap_or(""),
        "port": u.port().map(|p| p.to_string()).unwrap_or_default(),
        "pathname": u.path(),
        "search": u.query().map(|q| format!("?{q}")).unwrap_or_default(),
        "hash": u.fragment().map(|f| format!("#{f}")).unwrap_or_default(),
        "origin": u.origin().ascii_serialization(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_and_guards() {
        let p = url_parts("/b?x=1#h", Some("https://ex.com:8443/a/c")).unwrap();
        assert_eq!(p["href"], json!("https://ex.com:8443/b?x=1#h"));
        assert_eq!(p["host"], json!("ex.com:8443"));
        assert_eq!(p["search"], json!("?x=1"));
        assert!(url_parts("nope", None).is_err());
        let m = Manifest::parse(r#"{"id":"a","network":["api.github.com"]}"#).unwrap();
        let g = guard_for(&m).unwrap().unwrap();
        assert!(g.check_url(&Url::parse("https://api.github.com/x").unwrap()).is_ok());
        assert!(g.check_url(&Url::parse("https://evil.com/x").unwrap()).is_err());
        assert!(Manifest::parse(r#"{"id":"a","network":["*"],"secrets":[{"name":"t"}]}"#).is_err());
        assert!(Manifest::parse(r#"{"id":"a","network":["*.com"]}"#).is_err());
        let any = Manifest::parse(r#"{"id":"a","network":["*"]}"#).unwrap();
        assert_eq!(network_display(&any), vec!["*".to_string()]);
        assert_eq!(decode("가".as_bytes(), "text/plain; charset=utf-8"), "가");
        let (euc, _, _) = encoding_rs::EUC_KR.encode("한글");
        assert_eq!(decode(&euc, "text/html; charset=euc-kr"), "한글");
    }
}
