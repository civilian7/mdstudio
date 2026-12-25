//! 업데이트 확인(docs/41). 툴킷 독립: 매니페스트 해석, 버전 비교, 확인 주기 판단, 읽기 전용 GET 한 번([`fetch`]).
//!
//! 보내는 정보는 없다(User-Agent `SQLStudio/<버전>` 뿐). 매니페스트 소스는 확인만 한다.
//! GitHub 릴리스 소스(docs/50)는 [`github`] 조회 → [`stage`] 내려받기·검사·풀기 → [`apply`] 종료 뒤 적용.

pub mod apply;
pub mod github;
pub mod install;
mod sign;
pub mod plugin;
pub mod resume;
pub mod stage;
pub mod sums;

use std::time::Duration;

use lumi_rest::{ClientOptions, NetGuard, Request, RestClient, RestError, Url};
use semver::Version;
use serde::Deserialize;
use serde_json::Value;

pub use sign::{PublicKey, SignError, canonical_json, verify_value, verify_value_any};

/// 이 클라이언트가 아는 매니페스트 `schema` 판.
pub const SCHEMA: u32 = 1;

/// 매니페스트 본문 한도(바이트).
pub const MAX_BYTES: usize = 1024 * 1024;
/// 요청 전체 제한 시간.
pub const TIMEOUT: Duration = Duration::from_secs(10);

/// 플랫폼별 다운로드 한 건(`downloads[]`). `url`은 https 만.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    pub platform: String,
    pub url: String,
    pub sha256: Option<String>,
    pub size: Option<u64>,
}

/// 읽은 매니페스트.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub version: Version,
    pub channel: Option<String>,
    /// 최상위 `download_url`/`sha256`이 가리키는 플랫폼.
    pub platform: Option<String>,
    /// 플랫폼별 다운로드(https 만 남긴다).
    pub downloads: Vec<Download>,
    pub released: Option<String>,
    /// https 만(아니면 `None`).
    pub notes_url: Option<String>,
    /// https 만(아니면 `None`) — 앱이 시스템 브라우저로 여는 주소.
    pub download_url: Option<String>,
    /// 표시만 한다(검증 없음).
    pub sha256: Option<String>,
    /// 표시만 한다(강제 없음).
    pub min_os: Option<String>,
}

#[derive(Deserialize)]
struct RawDownload {
    platform: String,
    url: String,
    sha256: Option<String>,
    size: Option<u64>,
}

#[derive(Deserialize)]
struct Raw {
    version: String,
    channel: Option<String>,
    platform: Option<String>,
    #[serde(default)]
    downloads: Vec<RawDownload>,
    released: Option<String>,
    notes_url: Option<String>,
    download_url: Option<String>,
    sha256: Option<String>,
    min_os: Option<String>,
}

/// 실패 이유(앱이 문구로 바꾼다).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    /// 주소가 비어 있다.
    NotConfigured,
    /// 주소를 못 읽거나 http/https 가 아니다.
    BadUrl(String),
    /// 평문 http(루프백 제외)다.
    Insecure,
    /// 허용 목록이 막았다(다른 호스트로의 리다이렉트 등).
    Refused(String),
    Timeout,
    Network(String),
    /// 200 이 아닌 상태.
    Status(u16),
    TooLarge,
    /// JSON 이 아니거나 `version`이 없거나 semver 가 아니다.
    BadManifest(String),
    /// 공개 키가 고정돼 있는데 `signature` 가 없다.
    Unsigned,
    /// 서명이 맞지 않는다(변조·다른 키·키 ID 불일치·형식 오류).
    BadSignature(String),
    /// 매니페스트 `schema` 가 이 앱이 아는 판보다 크다.
    UnsupportedSchema(u32),
    /// (GitHub) 릴리스가 없다(404·draft 뿐·채널에 맞는 판 없음).
    NoRelease,
    /// (GitHub) 요청 한도에 걸렸다. 다시 쓸 수 있는 시각(Unix 초)을 알면 함께.
    RateLimited(Option<i64>),
    /// (GitHub) 저장소 이름이 `owner/repo` 꼴이 아니다.
    BadRepo,
    /// (GitHub) `SHA256SUMS` 가 틀리거나 zip 항목이 없거나 GitHub digest 와 다르다.
    BadSums(String),
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UpdateError::NotConfigured => write!(f, "no manifest URL is configured"),
            UpdateError::BadUrl(s) => write!(f, "bad URL: {s}"),
            UpdateError::Insecure => write!(f, "the manifest URL must be https"),
            UpdateError::Refused(s) => write!(f, "refused: {s}"),
            UpdateError::Timeout => write!(f, "timed out"),
            UpdateError::Network(s) => write!(f, "network error: {s}"),
            UpdateError::Status(n) => write!(f, "HTTP status {n}"),
            UpdateError::TooLarge => write!(f, "the manifest is larger than 1 MB"),
            UpdateError::BadManifest(s) => write!(f, "bad manifest: {s}"),
            UpdateError::Unsigned => write!(f, "the manifest is not signed"),
            UpdateError::BadSignature(s) => write!(f, "signature check failed: {s}"),
            UpdateError::UnsupportedSchema(n) => write!(f, "unsupported manifest schema {n}"),
            UpdateError::NoRelease => write!(f, "no release was found"),
            UpdateError::RateLimited(_) => write!(f, "the GitHub API rate limit was reached"),
            UpdateError::BadRepo => write!(f, "the repository must be owner/repo"),
            UpdateError::BadSums(s) => write!(f, "bad SHA256SUMS: {s}"),
        }
    }
}

impl std::error::Error for UpdateError {}

/// `1.2.3`·`v1.2.3` → 버전.
pub fn parse_version(s: &str) -> Result<Version, String> {
    let t = s.trim();
    let t = t.strip_prefix(['v', 'V']).unwrap_or(t);
    Version::parse(t).map_err(|e| format!("'{s}': {e}"))
}

fn https_only(url: Option<String>) -> Option<String> {
    // `get`: 여러 바이트 문자 가운데를 자르면 패닉이므로 경계가 아니면 https 가 아닌 것으로 본다
    url.map(|u| u.trim().to_string()).filter(|u| u.len() >= 9 && u.get(..8).is_some_and(|h| h.eq_ignore_ascii_case("https://")) && Url::parse(u).is_ok())
}

fn clean(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().chars().take(300).collect::<String>()).filter(|v| !v.is_empty())
}

/// 매니페스트 JSON 글을 읽는다(서명은 보지 않는다 — 서명은 [`fetch_with`]가 검증한다).
pub fn parse_manifest(bytes: &[u8]) -> Result<Manifest, UpdateError> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| UpdateError::BadManifest(e.to_string()))?;
    manifest_from_value(&v)
}

/// 값(트리)에서 읽는다. 모르는 필드는 무시, `schema` 가 더 크면 [`UpdateError::UnsupportedSchema`].
pub fn manifest_from_value(v: &Value) -> Result<Manifest, UpdateError> {
    if let Some(n) = v.get("schema").and_then(Value::as_u64)
        && n > u64::from(SCHEMA)
    {
        return Err(UpdateError::UnsupportedSchema(n.min(u64::from(u32::MAX)) as u32));
    }
    let raw: Raw = serde_json::from_value(v.clone()).map_err(|e| UpdateError::BadManifest(e.to_string()))?;
    let version = parse_version(&raw.version).map_err(UpdateError::BadManifest)?;
    let downloads = raw
        .downloads
        .into_iter()
        .filter_map(|d| Some(Download { platform: clean(Some(d.platform))?, url: https_only(Some(d.url))?, sha256: clean(d.sha256), size: d.size }))
        .collect();
    Ok(Manifest {
        version,
        channel: clean(raw.channel),
        platform: clean(raw.platform),
        downloads,
        released: clean(raw.released),
        notes_url: https_only(raw.notes_url),
        download_url: https_only(raw.download_url),
        sha256: clean(raw.sha256),
        min_os: clean(raw.min_os),
    })
}

/// 비교 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// 새 버전이 있다.
    Newer(Manifest),
    /// 새 버전이 있지만 사용자가 건너뛰기로 했다.
    Skipped(Manifest),
    /// 같거나 더 낮다.
    UpToDate(Manifest),
}

/// 현재 버전과 비교한다. `skipped`가 매니페스트 버전과 같으면 [`Verdict::Skipped`].
pub fn compare(current: &str, manifest: Manifest, skipped: Option<&str>) -> Result<Verdict, UpdateError> {
    let cur = parse_version(current).map_err(UpdateError::BadManifest)?;
    if manifest.version <= cur {
        return Ok(Verdict::UpToDate(manifest));
    }
    if skipped.and_then(|s| parse_version(s).ok()).is_some_and(|s| s == manifest.version) {
        return Ok(Verdict::Skipped(manifest));
    }
    Ok(Verdict::Newer(manifest))
}

/// 자동 확인 주기.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AutoCheck {
    #[default]
    Off,
    Daily,
    Weekly,
}

impl AutoCheck {
    /// 이 시각(Unix 초)에 자동 확인을 해야 하는가: 끔이면 아니고, 마지막 확인에서 24시간(주 1회는 7일)이 안 지났으면 아니다.
    /// 시계가 거꾸로 갔으면(마지막이 미래) 한다.
    pub fn due(self, last_check: Option<i64>, now: i64) -> bool {
        let gap = match self {
            AutoCheck::Off => return false,
            AutoCheck::Daily => 24 * 3600,
            AutoCheck::Weekly => 7 * 24 * 3600,
        };
        match last_check {
            None => true,
            Some(t) if t > now => true,
            Some(t) => now - t >= gap,
        }
    }
}

/// 보내는 User-Agent(앱 이름과 버전뿐).
pub fn user_agent(app_version: &str) -> String {
    AppIdentity::SQLSTUDIO.user_agent(app_version)
}

/// 업데이트하는 앱(릴리스 자산 이름·실행 파일·User-Agent). SQLStudio 가 기본이고 다른 앱(MDStudio 등)은 자기 값을 넘긴다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppIdentity {
    /// 앱 이름 = 자산 앞붙이(`<이름>-<판>-<플랫폼>.zip`)·User-Agent·주 실행 파일 이름(확장자 없이).
    pub name: &'static str,
    /// 주 실행 파일 말고 맨 위에 둘 수 있는 실행 파일(확장자 포함, Windows 이름).
    pub extra_executables: &'static [&'static str],
    /// 앱 내장 엔진이 읽는 스크립트 자료 폴더(`/` 구분, 예 `resources/plugins`): **그 폴더 바로 아래의 `.js`만** 배치 검사가 받는다.
    /// 운영체제가 실행하는 확장자는 이 폴더에서도 받지 않는다.
    pub script_dir: Option<&'static str>,
    /// 이름을 바꾸거나 없앤 실행 파일: (옛 이름, 그것을 대신하는 이름). [`stage::remove_retired`]가 지운다.
    pub retired_executables: &'static [(&'static str, &'static str)],
}

impl AppIdentity {
    pub const SQLSTUDIO: AppIdentity = AppIdentity {
        name: "SQLStudio",
        extra_executables: &["SQLStudio.Script.exe", "SQLStudio.MCP.exe"],
        script_dir: None,
        retired_executables: &[
            ("lumi-script.exe", "SQLStudio.Script.exe"),
            ("lumi-script-task.exe", "SQLStudio.Script.exe"),
            ("lumi-mcp-bridge.exe", "SQLStudio.MCP.exe"),
        ],
    };

    /// 보조 실행 파일을 더 두지 않는 앱.
    pub const fn new(name: &'static str, extra_executables: &'static [&'static str]) -> Self {
        Self { name, extra_executables, script_dir: None, retired_executables: &[] }
    }

    /// [`Self::script_dir`] 를 둔다.
    pub const fn with_script_dir(mut self, dir: &'static str) -> Self {
        self.script_dir = Some(dir);
        self
    }

    /// 주 실행 파일 말고 배치에 둘 수 있는 실행 확장자 파일인가. `file` 은 `/` 구분 상대 경로.
    pub(crate) fn allows(&self, file: &str) -> bool {
        self.extra_executables.contains(&file)
            || self
                .script_dir
                .and_then(|dir| file.strip_prefix(dir)?.strip_prefix('/'))
                .and_then(|name| name.strip_suffix(".js"))
                .is_some_and(|stem| !stem.is_empty() && !stem.contains(['/', '\\']))
    }

    /// 보내는 User-Agent.
    pub fn user_agent(&self, app_version: &str) -> String {
        format!("{}/{app_version}", self.name)
    }

    /// 이 플랫폼의 주 실행 파일 이름.
    pub fn main_exe(&self) -> String {
        format!("{}{}", self.name, std::env::consts::EXE_SUFFIX)
    }
}

fn host_entry(url: &Url) -> Result<String, UpdateError> {
    let host = url.host_str().ok_or_else(|| UpdateError::BadUrl("no host".into()))?;
    Ok(match url.port() {
        Some(p) => format!("{host}:{p}"),
        None => host.to_string(),
    })
}

pub(crate) fn map_error(e: RestError) -> UpdateError {
    match e {
        RestError::Refused(r) => UpdateError::Refused(r.to_string()),
        RestError::Timeout => UpdateError::Timeout,
        RestError::TooLarge(_) => UpdateError::TooLarge,
        other => UpdateError::Network(other.to_string()),
    }
}

/// 평문 http 주소가 루프백인가(개발·시험용으로만 평문을 받는다).
fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(lumi_rest::Host::Domain(d)) => d.eq_ignore_ascii_case("localhost"),
        Some(lumi_rest::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(lumi_rest::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

/// 허용 목록 항목(`host` 또는 `host:port`)이 루프백 IP·localhost 인가(시험용 평문·사설 허용).
pub(crate) fn is_loopback_entry(entry: &str) -> bool {
    let host = match entry.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') && p.parse::<u16>().is_ok() => h,
        _ => entry,
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    host.eq_ignore_ascii_case("localhost") || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// 설정 칸 검사: https 주소(개발용으로 루프백만 평문). 틀리면 [`UpdateError::BadUrl`]·[`UpdateError::Insecure`].
pub fn validate_url(url: &str) -> Result<Url, UpdateError> {
    let parsed = Url::parse(url.trim()).map_err(|e| UpdateError::BadUrl(e.to_string()))?;
    if parsed.host_str().is_none_or(str::is_empty) {
        return Err(UpdateError::BadUrl("no host".into()));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(UpdateError::BadUrl("user info in the URL is not allowed".into()));
    }
    // IP 를 직접 적은 주소는 공개 주소만(루프백 평문 개발 주소 제외). 이름은 연결할 때 DNS 결과로 같은 검사를 한다.
    if let Some(ip) = match parsed.host() {
        Some(lumi_rest::Host::Ipv4(v)) => Some(std::net::IpAddr::V4(v)),
        Some(lumi_rest::Host::Ipv6(v)) => Some(std::net::IpAddr::V6(v)),
        _ => None,
    } && lumi_rest::classify(ip) != lumi_rest::AddrClass::Public
        && !(parsed.scheme() == "http" && is_loopback(&parsed))
    {
        return Err(UpdateError::Refused(format!("{ip} is not a public address")));
    }
    match parsed.scheme() {
        "https" => Ok(parsed),
        "http" if is_loopback(&parsed) => Ok(parsed),
        "http" => Err(UpdateError::Insecure),
        _ => Err(UpdateError::BadUrl("only http(s) is supported".into())),
    }
}

/// 지금 실행 중인 플랫폼 이름(서버 `?platform=`·`downloads[].platform`과 같은 꼬리표).
pub fn current_platform() -> &'static str {
    if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        "win-arm64"
    } else if cfg!(target_os = "windows") {
        "win-x64"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "mac-arm64"
    } else if cfg!(target_os = "macos") {
        "mac-x64"
    } else {
        "linux-x64"
    }
}

impl Manifest {
    /// 플랫폼의 다운로드 항목(https 만 남아 있다).
    pub fn download_for(&self, platform: &str) -> Option<&Download> {
        self.downloads.iter().find(|d| d.platform == platform)
    }
}

/// 확인 옵션.
#[derive(Debug, Clone, Default)]
pub struct FetchOptions {
    /// 요청에 `?platform=`으로 붙인다(없으면 안 붙임). 보통 [`current_platform`].
    pub platform: Option<String>,
    /// 요청에 `?channel=`로 붙인다(없으면 안 붙임). `stable`·`beta`.
    pub channel: Option<String>,
    /// 고정한 공개 키(base64 32바이트). **여러 개**는 공백·쉼표·세미콜론으로 구분한다(키 교체 전환: 옛 키와 새 키를 함께 고정).
    /// 있으면 **서명 필수**: 없거나 어느 키로도 안 맞으면 [`UpdateError::Unsigned`]·[`UpdateError::BadSignature`].
    pub public_key: Option<String>,
}

/// 서명 상태.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signed {
    /// 고정 키로 검증했다(키 ID).
    Verified(String),
    /// 공개 키가 없어 검증하지 않았다.
    NotChecked,
}

/// 읽은 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    pub manifest: Manifest,
    pub signed: Signed,
}

fn with_query(url: &Url, platform: Option<&str>, channel: Option<&str>) -> Url {
    let mut out = url.clone();
    let keep: Vec<(String, String)> = url.query_pairs().filter(|(k, _)| k != "platform" && k != "channel").map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
    out.set_query(None);
    if keep.is_empty() && platform.is_none() && channel.is_none() {
        return out;
    }
    let mut q = out.query_pairs_mut();
    for (k, v) in &keep {
        q.append_pair(k, v);
    }
    if let Some(c) = channel {
        q.append_pair("channel", c);
    }
    if let Some(p) = platform {
        q.append_pair("platform", p);
    }
    drop(q);
    out
}

/// 매니페스트를 읽는다(서명·쿼리 없음). 시험·단순 호출용.
pub async fn fetch(url: &str, app_version: &str) -> Result<Manifest, UpdateError> {
    fetch_with(url, app_version, &FetchOptions::default()).await.map(|f| f.manifest)
}

/// 매니페스트를 읽는다: 주소는 https(루프백만 평문), 그 호스트 하나만 허용, 시간 제한 10초, 1 MB.
/// `?channel=`·`?platform=`을 붙이고(옵션), 공개 키가 있으면 서명을 검증한다. 플랫폼 지정 요청이 404 이면 플랫폼 없이 한 번 더 한다.
pub async fn fetch_with(url: &str, app_version: &str, opts: &FetchOptions) -> Result<Fetched, UpdateError> {
    let url = url.trim();
    if url.is_empty() {
        return Err(UpdateError::NotConfigured);
    }
    let keys = match opts.public_key.as_deref() {
        Some(k) => PublicKey::parse_list(k).map_err(|e| UpdateError::BadSignature(format!("public key: {e}")))?,
        None => Vec::new(),
    };
    let parsed = validate_url(url)?;
    let entry = host_entry(&parsed)?;
    // SSRF 규칙 그대로: 호스트가 사설·루프백 주소로 풀리면 거부한다(동적 DNS 가 사설 IP 로 풀릴 수 있다). 예외는 루프백 주소를
    // 직접 적은 개발·시험용 평문 주소뿐이다.
    let internal: Vec<String> = if is_loopback(&parsed) { vec![entry.clone()] } else { Vec::new() };
    let guard = NetGuard::parse::<String>(&[entry], &internal).map_err(UpdateError::BadUrl)?;
    let client = RestClient::new(guard, &ClientOptions { user_agent: user_agent(app_version), max_redirects: 3, ..ClientOptions::default() }).map_err(map_error)?;
    let get = |u: Url| {
        let client = &client;
        async move {
            client
                .send(Request {
                    method: "GET".into(),
                    url: u,
                    headers: vec![("Accept".into(), "application/json".into())],
                    body: None,
                    timeout: Some(TIMEOUT),
                    max_bytes: MAX_BYTES,
                })
                .await
                .map_err(map_error)
        }
    };
    let mut resp = get(with_query(&parsed, opts.platform.as_deref(), opts.channel.as_deref())).await?;
    if resp.status == 404 && opts.platform.is_some() {
        resp = get(with_query(&parsed, None, opts.channel.as_deref())).await?;
    }
    if resp.status != 200 {
        return Err(UpdateError::Status(resp.status));
    }
    let value: Value = serde_json::from_slice(&resp.body).map_err(|e| UpdateError::BadManifest(e.to_string()))?;
    let signed = if keys.is_empty() {
        Signed::NotChecked
    } else {
        let k = verify_value_any(&value, &keys).map_err(|e| match e {
            SignError::Missing => UpdateError::Unsigned,
            other => UpdateError::BadSignature(other.to_string()),
        })?;
        Signed::Verified(k.key_id())
    };
    Ok(Fetched { manifest: manifest_from_value(&value)?, signed })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses_and_keeps_only_https_links() {
        let m = parse_manifest(br#"{"version":"v1.4.0","released":"2026-11-02","notes_url":"https://x.test/n","download_url":"http://x.test/d","sha256":"ab12","min_os":"Windows 10","extra":1}"#).unwrap();
        assert_eq!(m.version, Version::new(1, 4, 0));
        assert_eq!(m.notes_url.as_deref(), Some("https://x.test/n"));
        assert_eq!(m.download_url, None, "평문 링크는 버린다");
        assert_eq!((m.released.as_deref(), m.sha256.as_deref(), m.min_os.as_deref()), (Some("2026-11-02"), Some("ab12"), Some("Windows 10")));
        assert!(matches!(parse_manifest(b"not json"), Err(UpdateError::BadManifest(_))));
        assert!(matches!(parse_manifest(br#"{"released":"x"}"#), Err(UpdateError::BadManifest(_))));
        assert!(matches!(parse_manifest(br#"{"version":"abc"}"#), Err(UpdateError::BadManifest(_))));
        let m = parse_manifest(br#"{"version":"1.0.0","download_url":"javascript:alert(1)","notes_url":"https://"}"#).unwrap();
        assert_eq!((m.download_url, m.notes_url), (None, None));
        // 8바이트 자리가 문자 가운데인 링크도 패닉하지 않고 버린다
        assert_eq!(https_only(Some("https:/한글".into())), None);
        assert_eq!(https_only(Some("한글한글".into())), None);
    }

    #[test]
    fn compare_uses_semver_and_skipped() {
        let mk = |v: &str| parse_manifest(format!(r#"{{"version":"{v}"}}"#).as_bytes()).unwrap();
        assert!(matches!(compare("0.1.0", mk("0.2.0"), None).unwrap(), Verdict::Newer(_)));
        assert!(matches!(compare("0.2.0", mk("0.2.0"), None).unwrap(), Verdict::UpToDate(_)));
        assert!(matches!(compare("1.0.0", mk("0.9.9"), None).unwrap(), Verdict::UpToDate(_)));
        assert!(matches!(compare("0.2.0", mk("0.10.0"), None).unwrap(), Verdict::Newer(_)), "숫자 비교(문자열 아님)");
        assert!(matches!(compare("1.0.0-beta.1", mk("1.0.0"), None).unwrap(), Verdict::Newer(_)));
        assert!(matches!(compare("0.1.0", mk("0.2.0"), Some("0.2.0")).unwrap(), Verdict::Skipped(_)));
        assert!(matches!(compare("0.1.0", mk("0.3.0"), Some("0.2.0")).unwrap(), Verdict::Newer(_)), "더 새 버전은 다시 알린다");
    }

    #[test]
    fn schedule_respects_interval_and_off() {
        let day = 24 * 3600;
        assert!(!AutoCheck::Off.due(None, 1000));
        assert!(AutoCheck::Daily.due(None, 1000));
        assert!(!AutoCheck::Daily.due(Some(1000), 1000 + day - 1), "24시간 이내 중복 안 함");
        assert!(AutoCheck::Daily.due(Some(1000), 1000 + day));
        assert!(!AutoCheck::Weekly.due(Some(1000), 1000 + 6 * day));
        assert!(AutoCheck::Weekly.due(Some(1000), 1000 + 7 * day));
        assert!(AutoCheck::Daily.due(Some(5000), 1000), "시계가 거꾸로 갔으면 한다");
    }

    #[test]
    fn validate_url_rejects_userinfo_hostless_and_plain_http() {
        assert!(validate_url("https://update.example.com/sqlstudio/latest.json").is_ok());
        assert!(matches!(validate_url("https://user:pw@example.com/m.json"), Err(UpdateError::BadUrl(_))));
        assert!(matches!(validate_url("https://user@example.com/m.json"), Err(UpdateError::BadUrl(_))));
        assert!(matches!(validate_url("https://"), Err(UpdateError::BadUrl(_))));
        assert_eq!(validate_url("http://example.com/m.json"), Err(UpdateError::Insecure));
        assert!(matches!(validate_url("file:///etc/passwd"), Err(UpdateError::BadUrl(_))));
    }

    #[test]
    fn user_agent_is_only_app_and_version() {
        assert_eq!(user_agent("0.1.0"), "SQLStudio/0.1.0");
    }
}
