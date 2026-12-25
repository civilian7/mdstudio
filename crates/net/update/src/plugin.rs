//! 바깥 도구(플러그인)의 최신 릴리스 묻기 — 원본 LumiMD `MdPluginLatest`·`MdCompareVersions`.
//!
//! - `https://api.github.com/repos/<repo>/releases/latest` 를 한 번 GET(인증 없음, `User-Agent` 는 앱 이름/판).
//! - **받을 파일이 있는 릴리스만** 인정한다(태그만 달리고 이 플랫폼 파일이 아직 없는 릴리스는 [`LatestError::NoAsset`]).
//! - 자산에 SHA-256 `digest` 가 없으면 [`LatestError::NoHash`] — 확인할 수 없는 판을 「새 판」으로 알리지 않는다.
//! - 받을 주소는 **그 저장소의 릴리스 자리**(`https://github.com/<repo>/releases/download/`)여야 한다([`LatestError::BadUrl`]).
//! - 태그는 semver 가 아니어도 된다(Pandoc `3.11`) — 판 비교는 [`compare_versions`](숫자 마디마다).
//! - 이 모듈은 **아무것도 내려받거나 실행하지 않는다.** 받기는 부르는 쪽이 [`crate::resume`]로, 받은 뒤 이 digest 로 맞춰 본다.

use std::cmp::Ordering;
use std::time::Duration;

use lumi_rest::{ClientOptions, Request, RestClient, Url};
use serde_json::Value;

use crate::{AppIdentity, UpdateError, map_error};

/// 묻는 도구.
#[derive(Debug, Clone)]
pub struct PluginSpec {
    /// `owner/repo`.
    pub repo: String,
    /// 태그 앞붙이(예: `v`). 판 = 태그 − 앞붙이.
    pub tag_prefix: String,
    /// 판 → 받을 자산 이름(예: `pandoc-{판}-windows-x86_64.zip`). `{v}` 자리에 판을 넣는다.
    pub asset_name: String,
}

impl PluginSpec {
    pub fn asset_for(&self, version: &str) -> String {
        self.asset_name.replace("{v}", version)
    }
}

/// 찾은 판.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginRelease {
    pub version: String,
    pub url: String,
    /// 소문자 16진 64자.
    pub sha256: String,
}

/// 못 찾은 까닭.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LatestError {
    /// 네트워크·응답·태그 오류(원본 `SMdPluginsLatestFailed`).
    Failed(String),
    /// 그 판에 받을 파일이 없다.
    NoAsset(String),
    /// 받을 주소가 그 저장소의 릴리스 자리가 아니다.
    BadUrl,
    /// 그 판의 파일에 SHA-256 digest 가 없다.
    NoHash(String),
}

impl std::fmt::Display for LatestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LatestError::Failed(s) => write!(f, "could not check the latest release: {s}"),
            LatestError::NoAsset(v) => write!(f, "release {v} has no file for this platform yet"),
            LatestError::BadUrl => write!(f, "the download address is not the repository's release location"),
            LatestError::NoHash(v) => write!(f, "release {v} has no SHA-256 digest"),
        }
    }
}

impl std::error::Error for LatestError {}

/// 글 안에서 처음 나오는 판 번호(`3.11`·`4.15.6`, 원본 `FirstVersion`). 없으면 빈 글.
pub fn first_version(text: &str) -> String {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let start = i;
            let mut end = i;
            let mut dots = 0;
            let mut j = i;
            loop {
                while j < b.len() && b[j].is_ascii_digit() {
                    j += 1;
                }
                end = end.max(j);
                if j + 1 < b.len() && b[j] == b'.' && b[j + 1].is_ascii_digit() {
                    dots += 1;
                    j += 1;
                    continue;
                }
                break;
            }
            if dots > 0 {
                return text[start..end].to_string();
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    String::new()
}

/// 판 둘을 숫자 마디로 견준다(`3.11` > `3.9`, 빠진 마디는 0 — 원본 `MdCompareVersions`).
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let pa: Vec<u64> = first_version(a).split('.').filter(|s| !s.is_empty()).map(|s| s.parse().unwrap_or(0)).collect();
    let pb: Vec<u64> = first_version(b).split('.').filter(|s| !s.is_empty()).map(|s| s.parse().unwrap_or(0)).collect();
    for i in 0..pa.len().max(pb.len()) {
        let (x, y) = (pa.get(i).copied().unwrap_or(0), pb.get(i).copied().unwrap_or(0));
        if x != y {
            return x.cmp(&y);
        }
    }
    Ordering::Equal
}

/// `releases/latest` 응답 글을 읽는다(순수 함수 — 시험·부르는 쪽 공용).
pub fn parse_latest(bytes: &[u8], spec: &PluginSpec) -> Result<PluginRelease, LatestError> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| LatestError::Failed(e.to_string()))?;
    let tag = v.get("tag_name").and_then(Value::as_str).unwrap_or("").trim();
    // `get`: 여러 바이트 문자 가운데를 자르면 패닉이므로 경계가 아니면 앞붙이가 아닌 것으로 본다
    let version = match tag.get(..spec.tag_prefix.len()) {
        Some(head) if !spec.tag_prefix.is_empty() && head.eq_ignore_ascii_case(&spec.tag_prefix) => &tag[spec.tag_prefix.len()..],
        _ => tag,
    };
    if first_version(version).is_empty() {
        return Err(LatestError::Failed(format!("tag '{tag}' has no version number")));
    }
    let want = spec.asset_for(version);
    let asset = v.get("assets").and_then(Value::as_array).and_then(|a| a.iter().find(|x| x.get("name").and_then(Value::as_str).is_some_and(|n| n.eq_ignore_ascii_case(&want))));
    let Some(asset) = asset else { return Err(LatestError::NoAsset(version.to_string())) };
    let url = asset.get("browser_download_url").and_then(Value::as_str).unwrap_or("").trim().to_string();
    if url.is_empty() {
        return Err(LatestError::NoAsset(version.to_string()));
    }
    let prefix = format!("https://github.com/{}/releases/download/", spec.repo);
    if !(url.len() > prefix.len() && url.get(..prefix.len()).is_some_and(|h| h.eq_ignore_ascii_case(&prefix))) || Url::parse(&url).is_err() || url.contains("/../") {
        return Err(LatestError::BadUrl);
    }
    let digest = asset.get("digest").and_then(Value::as_str).unwrap_or("").trim();
    let hex = digest.strip_prefix("sha256:").unwrap_or("");
    if !(hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())) {
        return Err(LatestError::NoHash(version.to_string()));
    }
    Ok(PluginRelease { version: version.to_string(), url, sha256: hex.to_ascii_lowercase() })
}

const TIMEOUT: Duration = Duration::from_secs(20);

/// 최신 릴리스를 묻는다. `api_base`는 보통 [`crate::github::API_BASE`](시험만 루프백).
pub async fn fetch_latest(api_base: &str, spec: &PluginSpec, app: AppIdentity, app_version: &str) -> Result<PluginRelease, LatestError> {
    let fail = |e: UpdateError| LatestError::Failed(e.to_string());
    let (owner, repo) = crate::github::validate_repo(&spec.repo).map_err(fail)?;
    let base = Url::parse(api_base.trim()).map_err(|e| LatestError::Failed(e.to_string()))?;
    let host = base.host_str().ok_or_else(|| LatestError::Failed("no host".into()))?.to_string();
    let entry = match base.port() {
        Some(p) => format!("{host}:{p}"),
        None => host,
    };
    let api = RestClient::new(crate::github::guard_for(&[entry]).map_err(fail)?, &ClientOptions { user_agent: app.user_agent(app_version), max_redirects: 3, ..ClientOptions::default() })
        .map_err(|e| fail(map_error(e)))?;
    let url = base.join(&format!("{}/repos/{owner}/{repo}/releases/latest", base.path().trim_end_matches('/'))).map_err(|e| LatestError::Failed(e.to_string()))?;
    let resp = api
        .send(Request {
            method: "GET".into(),
            url,
            headers: vec![("Accept".into(), "application/vnd.github+json".into()), ("X-GitHub-Api-Version".into(), "2022-11-28".into())],
            body: None,
            timeout: Some(TIMEOUT),
            max_bytes: crate::github::API_MAX_BYTES,
        })
        .await
        .map_err(|e| fail(map_error(e)))?;
    if let Some(reset) = crate::github::rate_limited(resp.status, resp.header("x-ratelimit-remaining"), resp.header("x-ratelimit-reset")) {
        return Err(fail(UpdateError::RateLimited(reset)));
    }
    if resp.status != 200 {
        return Err(fail(UpdateError::Status(resp.status)));
    }
    parse_latest(&resp.body, spec)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> PluginSpec {
        PluginSpec { repo: "jgm/pandoc".into(), tag_prefix: String::new(), asset_name: "pandoc-{v}-windows-x86_64.zip".into() }
    }

    fn rel(tag: &str, url: &str, digest: Option<&str>) -> Vec<u8> {
        let mut a = serde_json::json!({"name": format!("pandoc-{tag}-windows-x86_64.zip"), "browser_download_url": url});
        if let Some(d) = digest {
            a["digest"] = d.into();
        }
        serde_json::to_vec(&serde_json::json!({"tag_name": tag, "assets": [a]})).unwrap()
    }

    #[test]
    fn versions_compare_by_number() {
        assert_eq!(compare_versions("3.11", "3.9"), Ordering::Greater);
        assert_eq!(compare_versions("pandoc 3.11", "3.11.0"), Ordering::Equal);
        assert_eq!(compare_versions("4.15.6", "4.16"), Ordering::Less);
        assert_eq!(first_version("pandoc.exe 3.11 (built)"), "3.11");
        assert_eq!(first_version("v2"), "");
    }

    #[test]
    fn latest_requires_asset_repo_url_and_digest() {
        let d = format!("sha256:{}", "Ab".repeat(32));
        let ok = rel("3.12", "https://github.com/jgm/pandoc/releases/download/3.12/pandoc-3.12-windows-x86_64.zip", Some(&d));
        let r = parse_latest(&ok, &spec()).unwrap();
        assert_eq!(r.version, "3.12");
        assert_eq!(r.sha256, "ab".repeat(32));
        assert_eq!(parse_latest(&rel("3.12", "https://evil.test/p.zip", Some(&d)), &spec()), Err(LatestError::BadUrl));
        assert_eq!(parse_latest(&rel("3.12", "https://github.com/other/pandoc/releases/download/3.12/x.zip", Some(&d)), &spec()), Err(LatestError::BadUrl));
        assert_eq!(
            parse_latest(&rel("3.12", "https://github.com/jgm/pandoc/releases/download/3.12/p.zip", None), &spec()),
            Err(LatestError::NoHash("3.12".into()))
        );
        let no_asset = serde_json::to_vec(&serde_json::json!({"tag_name": "3.13", "assets": []})).unwrap();
        assert_eq!(parse_latest(&no_asset, &spec()), Err(LatestError::NoAsset("3.13".into())));
        let bad_tag = serde_json::to_vec(&serde_json::json!({"tag_name": "nightly", "assets": []})).unwrap();
        assert!(matches!(parse_latest(&bad_tag, &spec()), Err(LatestError::Failed(_))));
        let pre = PluginSpec { tag_prefix: "v".into(), ..spec() };
        let v = rel("v3.12", "https://github.com/jgm/pandoc/releases/download/v3.12/pandoc-3.12-windows-x86_64.zip", Some(&d));
        // 앞붙이를 벗긴 판으로 자산 이름을 찾는다
        let v = String::from_utf8(v).unwrap().replace("pandoc-v3.12-", "pandoc-3.12-");
        assert_eq!(parse_latest(v.as_bytes(), &pre).unwrap().version, "3.12");
    }

    #[test]
    fn korean_tag_and_url_do_not_panic() {
        let d = format!("sha256:{}", "ab".repeat(32));
        // 앞붙이 길이 자리가 문자 가운데인 태그: 앞붙이가 아닌 것으로 본다
        let pre = PluginSpec { tag_prefix: "v".into(), ..spec() };
        let body = serde_json::to_vec(&serde_json::json!({"tag_name": "한3.12", "assets": []})).unwrap();
        assert_eq!(parse_latest(&body, &pre), Err(LatestError::NoAsset("한3.12".into())));
        // 저장소 릴리스 자리 길이 자리가 문자 가운데인 주소
        let prefix = "https://github.com/jgm/pandoc/releases/download/";
        let url = format!("{}한/pandoc-3.12-windows-x86_64.zip", &prefix[..prefix.len() - 1]);
        assert_eq!(parse_latest(&rel("3.12", &url, Some(&d)), &spec()), Err(LatestError::BadUrl));
    }
}
