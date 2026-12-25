//! GitHub 릴리스 조회(docs/50 2절): 공개 저장소의 `releases/latest`(또는 목록)를 읽고 이 플랫폼의 포터블 zip·
//! `SHA256SUMS`·`SHA256SUMS.sig`를 고른다. 토큰·인증 헤더는 보내지 않는다(공개 저장소만).

use std::time::Duration;

use lumi_rest::{ClientOptions, NetGuard, Request, RestClient, Url};
use semver::Version;
use serde_json::Value;

use crate::sign::{PublicKey, SignError};
use crate::sums::{find_sum, parse_sums, verify_sums_sig};
use crate::{Signed, UpdateError, map_error, parse_version};

/// 앱 기본 공개 릴리스 저장소.
pub const DEFAULT_REPO: &str = "civilian7/SQLStudio-releases";
/// GitHub API 주소.
pub const API_BASE: &str = "https://api.github.com";
/// 자산(과 그 리다이렉트)에 허용하는 호스트.
pub const ASSET_HOSTS: [&str; 3] = ["github.com", "objects.githubusercontent.com", "*.githubusercontent.com"];
/// API 응답 한도.
pub const API_MAX_BYTES: usize = 1024 * 1024;
/// `SHA256SUMS` 한도.
pub const SUMS_MAX_BYTES: usize = 64 * 1024;
/// `SHA256SUMS.sig` 한도.
pub const SIG_MAX_BYTES: usize = 16 * 1024;
/// beta 채널 목록 크기.
pub const LIST_PER_PAGE: u32 = 30;
/// 노트 글자 한도.
pub const NOTES_MAX_CHARS: usize = 20_000;

/// 릴리스 자산 하나.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    /// `browser_download_url`(https 만 남긴다).
    pub url: String,
    pub size: u64,
    /// GitHub `digest`(`sha256:<hex>`)의 16진(소문자). 없을 수 있다.
    pub digest: Option<String>,
}

/// 읽은 릴리스(draft 는 만들지 않는다).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub tag: String,
    pub version: Version,
    pub name: Option<String>,
    /// 본문 Markdown(원문 그대로 — 보일 때는 [`sanitize_notes`]).
    pub body: String,
    /// 릴리스 페이지(https://github.com/… 만).
    pub html_url: Option<String>,
    /// 게시일(`YYYY-MM-DD`).
    pub published: Option<String>,
    pub prerelease: bool,
    pub assets: Vec<Asset>,
}

/// `owner/repo` 검사(`^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$`, `.`·`..` 거부).
pub fn validate_repo(text: &str) -> Result<(String, String), UpdateError> {
    let t = text.trim();
    let (owner, repo) = t.split_once('/').ok_or(UpdateError::BadRepo)?;
    let ok = |s: &str| !s.is_empty() && s.len() <= 100 && s != "." && s != ".." && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'));
    if ok(owner) && ok(repo) { Ok((owner.to_string(), repo.to_string())) } else { Err(UpdateError::BadRepo) }
}

/// https 주소만(시험용 루프백 평문은 남긴다 — 실제로 받을지는 자산 허용 호스트 [`asset_url_allowed`]가 정한다).
fn https_url(v: Option<&str>) -> Option<String> {
    let u = v?.trim();
    let parsed = Url::parse(u).ok()?;
    let host = parsed.host_str()?;
    let entry = match parsed.port() {
        Some(p) => format!("{host}:{p}"),
        None => host.to_string(),
    };
    (parsed.scheme() == "https" || (parsed.scheme() == "http" && crate::is_loopback_entry(&entry))).then(|| u.to_string())
}

fn release_page(v: Option<&str>) -> Option<String> {
    let u = Url::parse(v?.trim()).ok()?;
    (u.scheme() == "https" && u.host_str()?.eq_ignore_ascii_case("github.com")).then(|| u.to_string())
}

fn digest_hex(v: Option<&str>) -> Option<String> {
    let d = v?.trim();
    let hex = d.strip_prefix("sha256:")?;
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then(|| hex.to_ascii_lowercase())
}

/// 릴리스 객체 하나를 읽는다. draft·semver 가 아닌 태그는 `None`.
pub fn parse_release(v: &Value) -> Option<Release> {
    if v.get("draft").and_then(Value::as_bool).unwrap_or(false) {
        return None;
    }
    let tag = v.get("tag_name")?.as_str()?.trim().to_string();
    let version = parse_version(&tag).ok()?;
    let assets = v
        .get("assets")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    Some(Asset {
                        name: x.get("name")?.as_str()?.trim().to_string(),
                        url: https_url(x.get("browser_download_url").and_then(Value::as_str))?,
                        size: x.get("size").and_then(Value::as_u64).unwrap_or(0),
                        digest: digest_hex(x.get("digest").and_then(Value::as_str)),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let published = v.get("published_at").and_then(Value::as_str).map(|s| s.chars().take(10).collect::<String>()).filter(|s| !s.is_empty());
    Some(Release {
        tag,
        version,
        name: v.get("name").and_then(Value::as_str).map(|s| s.trim().chars().take(200).collect::<String>()).filter(|s| !s.is_empty()),
        body: v.get("body").and_then(Value::as_str).unwrap_or("").chars().take(NOTES_MAX_CHARS * 2).collect(),
        html_url: release_page(v.get("html_url").and_then(Value::as_str)),
        published,
        prerelease: v.get("prerelease").and_then(Value::as_bool).unwrap_or(false),
        assets,
    })
}

/// `releases/latest` 응답.
pub fn parse_latest(bytes: &[u8]) -> Result<Release, UpdateError> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| UpdateError::BadManifest(e.to_string()))?;
    parse_release(&v).ok_or(UpdateError::NoRelease)
}

/// `releases` 목록 응답(draft·태그 없는 항목은 뺀다).
pub fn parse_list(bytes: &[u8]) -> Result<Vec<Release>, UpdateError> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| UpdateError::BadManifest(e.to_string()))?;
    let arr = v.as_array().ok_or_else(|| UpdateError::BadManifest("expected a JSON array".into()))?;
    Ok(arr.iter().filter_map(parse_release).collect())
}

/// 채널에 맞는 가장 높은 판. stable 은 prerelease 를 뺀다.
pub fn choose(releases: Vec<Release>, beta: bool) -> Option<Release> {
    releases.into_iter().filter(|r| beta || (!r.prerelease && r.version.pre.is_empty())).max_by(|a, b| a.version.cmp(&b.version))
}

/// 고른 자산.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picked {
    pub zip: Asset,
    pub sums: Option<Asset>,
    pub sig: Option<Asset>,
}

/// 이 플랫폼의 포터블 zip(`SQLStudio-<판>-<플랫폼>.zip`, `-setup` 제외)과 해시·서명 자산. zip 이 없으면 `None`.
pub fn pick_assets(release: &Release, platform: &str) -> Option<Picked> {
    pick_assets_for(release, platform, crate::AppIdentity::SQLSTUDIO.name)
}

/// [`pick_assets`]와 같되 앞붙이(앱 이름)를 정한다: **정확히** `<앱>-<태그 판>-<플랫폼>.zip` 하나만(대소문자 무시).
///
/// 예전에는 이름이 없으면 같은 앱·플랫폼의 다른 zip(첫 후보)으로 물러섰다 — 릴리스에 옛 판 zip 이 섞여 있으면 그 판이 「새 판」으로
/// 깔렸다(다운그레이드, docs/93 M11). 이제 태그 판과 이름이 다르면 자동 업데이트 대상이 없다(릴리스 페이지만).
pub fn pick_assets_for(release: &Release, platform: &str, app: &str) -> Option<Picked> {
    let want = format!("{}-{}-{}.zip", app, release.version, platform).to_ascii_lowercase();
    let zip = release.assets.iter().find(|a| a.name.to_ascii_lowercase() == want)?;
    let by_name = |n: &str| release.assets.iter().find(|a| a.name.eq_ignore_ascii_case(n)).cloned();
    let sums = by_name("SHA256SUMS").or_else(|| by_name(&format!("{}.sha256", zip.name)));
    Some(Picked { zip: zip.clone(), sums, sig: by_name("SHA256SUMS.sig") })
}

fn host_matches(host: &str, pattern: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    match pattern.strip_prefix("*.") {
        Some(sfx) => host.len() > sfx.len() + 1 && host.ends_with(&format!(".{sfx}")),
        None => {
            let (p_host, _) = split_host_port(pattern);
            host == p_host.to_ascii_lowercase()
        }
    }
}

fn split_host_port(entry: &str) -> (&str, Option<u16>) {
    match entry.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') => (h, p.parse().ok()),
        _ => (entry, None),
    }
}

/// 자산 주소가 허용 호스트인가: https(시험용 루프백 항목만 평문)이고 호스트가 목록에 있다.
pub fn asset_url_allowed(url: &str, hosts: &[String]) -> bool {
    let Ok(u) = Url::parse(url) else { return false };
    if !u.username().is_empty() || u.password().is_some() {
        return false;
    }
    let Some(host) = u.host_str() else { return false };
    let port = u.port_or_known_default();
    hosts.iter().any(|h| {
        let (_, want_port) = split_host_port(h);
        let loop_entry = crate::is_loopback_entry(h);
        let scheme_ok = u.scheme() == "https" || (u.scheme() == "http" && loop_entry);
        scheme_ok && host_matches(host, h) && want_port.is_none_or(|p| Some(p) == port)
    })
}

/// 릴리스 노트를 보이기 안전한 Markdown 으로: 그림·HTML 태그 제거, 링크는 글만, 참조 링크 정의 줄 제거, 길이 제한.
pub fn sanitize_notes(md: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut in_fence = false;
    for line in md.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if in_fence {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        // 참조 링크 정의 `[x]: url`
        if trimmed.starts_with('[') && trimmed.contains("]:") && trimmed.find("]:").is_some_and(|i| !trimmed[..i].contains(']')) {
            continue;
        }
        out.push_str(&clean_inline(line));
        out.push('\n');
    }
    let mut s: String = out.trim_end().to_string();
    if s.chars().count() > max_chars {
        s = s.chars().take(max_chars).collect();
        s.push_str("\n\n…");
    }
    s
}

/// 한 줄: `![alt](u)`→alt, `[t](u)`/`[t][r]`→t, `<…>` 태그·자동 링크 꺾쇠 제거, 맨 URL 은 `https://`를 지워 자동 링크를 막는다.
fn clean_inline(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // 그림·링크
        let img = c == '!' && chars.get(i + 1) == Some(&'[');
        if c == '[' || img {
            let start = if img { i + 2 } else { i + 1 };
            if let Some(close) = (start..chars.len()).find(|&j| chars[j] == ']') {
                let text: String = chars[start..close].iter().collect();
                let next = chars.get(close + 1).copied();
                let end = match next {
                    Some('(') => (close + 2..chars.len()).find(|&j| chars[j] == ')'),
                    Some('[') => (close + 2..chars.len()).find(|&j| chars[j] == ']'),
                    _ => None,
                };
                if let Some(end) = end {
                    out.push_str(&clean_inline(&text));
                    i = end + 1;
                    continue;
                }
            }
        }
        // HTML 태그·자동 링크 `<…>`
        if c == '<'
            && let Some(close) = (i + 1..chars.len()).find(|&j| chars[j] == '>')
        {
            let inner: String = chars[i + 1..close].iter().collect();
            let first = inner.chars().next();
            if first.is_some_and(|f| f.is_ascii_alphabetic() || f == '/' || f == '!') {
                // 자동 링크는 글(스킴 지움)로, 그 밖 태그는 지운다
                if inner.contains("://") && !inner.contains(' ') {
                    out.push_str(&defang(&inner));
                }
                i = close + 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    defang(&out)
}

/// 맨 URL 이 자동 링크가 되지 않게 스킴을 지운다(`https://x` → `x`).
fn defang(s: &str) -> String {
    s.replace("https://", "").replace("http://", "").replace("www.", "www\u{2060}.")
}

/// 조회 옵션.
#[derive(Debug, Clone)]
pub struct GithubOptions {
    /// `owner/repo`.
    pub repo: String,
    pub beta: bool,
    /// 고정 공개 키(여러 개). 있으면 `SHA256SUMS.sig` 필수.
    pub public_key: Option<String>,
    /// 플랫폼 꼬리표(보통 [`crate::current_platform`]).
    pub platform: String,
    /// API 주소(시험만 바꾼다).
    pub api_base: String,
    /// 자산 허용 호스트(시험만 바꾼다).
    pub asset_hosts: Vec<String>,
    /// 업데이트하는 앱(자산 이름·User-Agent). 기본 SQLStudio.
    pub app: crate::AppIdentity,
}

impl GithubOptions {
    pub fn new(repo: &str, beta: bool, public_key: Option<String>) -> Self {
        Self {
            repo: repo.trim().to_string(),
            beta,
            public_key,
            platform: crate::current_platform().to_string(),
            api_base: API_BASE.to_string(),
            asset_hosts: ASSET_HOSTS.iter().map(|s| s.to_string()).collect(),
            app: crate::AppIdentity::SQLSTUDIO,
        }
    }
}

/// 조회 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GithubFetched {
    pub release: Release,
    /// 이 플랫폼 zip(없으면 자동 업데이트 불가 — 릴리스 페이지만).
    pub zip: Option<Asset>,
    /// `SHA256SUMS`의 zip 해시(없으면 자동 업데이트 불가).
    pub sha256: Option<String>,
    /// `SHA256SUMS` 서명 상태(공개 키가 없으면 `NotChecked`).
    pub signed: Signed,
}

impl GithubFetched {
    /// 내려받아 덮어쓸 수 있는가(zip 과 해시가 다 있다).
    pub fn installable(&self) -> bool {
        self.zip.is_some() && self.sha256.is_some()
    }
}

/// `api_base`·자산 호스트로 허용 목록을 만든다(루프백 항목은 시험용으로 사설 주소 허용).
pub(crate) fn guard_for(entries: &[String]) -> Result<NetGuard, UpdateError> {
    let internal: Vec<String> = entries.iter().filter(|e| crate::is_loopback_entry(e)).cloned().collect();
    NetGuard::parse::<String>(entries, &internal).map_err(UpdateError::BadUrl)
}

fn api_entry(api_base: &str) -> Result<(Url, String), UpdateError> {
    let u = Url::parse(api_base.trim()).map_err(|e| UpdateError::BadUrl(e.to_string()))?;
    let host = u.host_str().ok_or_else(|| UpdateError::BadUrl("no host".into()))?.to_string();
    let entry = match u.port() {
        Some(p) => format!("{host}:{p}"),
        None => host,
    };
    if u.scheme() != "https" && !(u.scheme() == "http" && crate::is_loopback_entry(&entry)) {
        return Err(UpdateError::Insecure);
    }
    Ok((u, entry))
}

/// 속도 제한 응답인가(403/429 + 남은 횟수 0, 또는 429). 재설정 시각(Unix 초)을 함께.
pub fn rate_limited(status: u16, remaining: Option<&str>, reset: Option<&str>) -> Option<Option<i64>> {
    let exhausted = remaining.is_some_and(|r| r.trim() == "0");
    if status == 429 || (status == 403 && exhausted) { Some(reset.and_then(|r| r.trim().parse().ok())) } else { None }
}

const API_TIMEOUT: Duration = crate::TIMEOUT;

/// 최신 릴리스를 읽고, 자산을 고르고, `SHA256SUMS`(와 서명)를 받아 검증한다.
pub async fn check(opts: &GithubOptions, app_version: &str) -> Result<GithubFetched, UpdateError> {
    let (owner, repo) = validate_repo(&opts.repo)?;
    let keys = match opts.public_key.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
        Some(k) => PublicKey::parse_list(k).map_err(|e| UpdateError::BadSignature(format!("public key: {e}")))?,
        None => Vec::new(),
    };
    let (base, entry) = api_entry(&opts.api_base)?;
    let api = RestClient::new(guard_for(&[entry])?, &ClientOptions { user_agent: opts.app.user_agent(app_version), max_redirects: 3, ..ClientOptions::default() }).map_err(map_error)?;
    let path = if opts.beta { format!("repos/{owner}/{repo}/releases?per_page={LIST_PER_PAGE}") } else { format!("repos/{owner}/{repo}/releases/latest") };
    let url = base.join(&format!("{}/{path}", base.path().trim_end_matches('/'))).map_err(|e| UpdateError::BadUrl(e.to_string()))?;
    let resp = api
        .send(Request {
            method: "GET".into(),
            url,
            headers: vec![("Accept".into(), "application/vnd.github+json".into()), ("X-GitHub-Api-Version".into(), "2022-11-28".into())],
            body: None,
            timeout: Some(API_TIMEOUT),
            max_bytes: API_MAX_BYTES,
        })
        .await
        .map_err(map_error)?;
    if let Some(reset) = rate_limited(resp.status, resp.header("x-ratelimit-remaining"), resp.header("x-ratelimit-reset")) {
        return Err(UpdateError::RateLimited(reset));
    }
    if resp.status == 404 {
        return Err(UpdateError::NoRelease);
    }
    if resp.status != 200 {
        return Err(UpdateError::Status(resp.status));
    }
    let release = if opts.beta { choose(parse_list(&resp.body)?, true).ok_or(UpdateError::NoRelease)? } else { parse_latest(&resp.body)? };
    // 지금 판보다 높지 않은 릴리스는 내려받아 바꾸지 않는다(다운그레이드·같은 판 다시 깔기 막기, docs/93 M11) — 알리기만
    if let Ok(cur) = parse_version(app_version)
        && release.version <= cur
    {
        return Ok(GithubFetched { release, zip: None, sha256: None, signed: Signed::NotChecked });
    }
    let picked = pick_assets_for(&release, &opts.platform, opts.app.name);
    let Some(picked) = picked else {
        if !keys.is_empty() {
            // 고정 키가 있으면 서명된 해시 없이는 이 릴리스를 믿지 않는다
            return Err(UpdateError::Unsigned);
        }
        return Ok(GithubFetched { release, zip: None, sha256: None, signed: Signed::NotChecked });
    };
    let small = RestClient::new(guard_for(&opts.asset_hosts)?, &ClientOptions { user_agent: opts.app.user_agent(app_version), max_redirects: 5, ..ClientOptions::default() }).map_err(map_error)?;
    let get_small = |a: &Asset, max: usize| {
        let small = &small;
        let url = a.url.clone();
        let hosts = opts.asset_hosts.clone();
        async move {
            if !asset_url_allowed(&url, &hosts) {
                return Err(UpdateError::Refused(format!("asset host is not allowed: {}", Url::parse(&url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default())));
            }
            let url = Url::parse(&url).map_err(|e| UpdateError::BadUrl(e.to_string()))?;
            let r = small
                .send(Request { method: "GET".into(), url, headers: vec![("Accept".into(), "application/octet-stream".into())], body: None, timeout: Some(API_TIMEOUT), max_bytes: max })
                .await
                .map_err(map_error)?;
            if r.status != 200 {
                return Err(UpdateError::Status(r.status));
            }
            Ok(r.body)
        }
    };
    let Some(sums_asset) = picked.sums.clone() else {
        if !keys.is_empty() {
            return Err(UpdateError::Unsigned);
        }
        return Ok(GithubFetched { release, zip: Some(picked.zip), sha256: None, signed: Signed::NotChecked });
    };
    let sums_bytes = get_small(&sums_asset, SUMS_MAX_BYTES).await?;
    let signed = if keys.is_empty() {
        Signed::NotChecked
    } else {
        let Some(sig_asset) = picked.sig.clone() else { return Err(UpdateError::Unsigned) };
        let sig_bytes = get_small(&sig_asset, SIG_MAX_BYTES).await?;
        let sig_text = String::from_utf8(sig_bytes).map_err(|_| UpdateError::BadSignature("the signature file is not UTF-8".into()))?;
        let k = verify_sums_sig(&sums_bytes, &sig_text, &keys).map_err(|e| match e {
            SignError::Missing => UpdateError::Unsigned,
            other => UpdateError::BadSignature(other.to_string()),
        })?;
        Signed::Verified(k.key_id())
    };
    let text = String::from_utf8(sums_bytes).map_err(|_| UpdateError::BadSums("SHA256SUMS is not UTF-8".into()))?;
    let sums = parse_sums(&text).map_err(UpdateError::BadSums)?;
    let sha = find_sum(&sums, &picked.zip.name).map(str::to_string);
    let Some(sha) = sha else {
        return Err(UpdateError::BadSums(format!("no entry for {}", picked.zip.name)));
    };
    if let Some(d) = &picked.zip.digest
        && d != &sha
    {
        return Err(UpdateError::BadSums("the GitHub digest differs from SHA256SUMS".into()));
    }
    Ok(GithubFetched { release, zip: Some(picked.zip), sha256: Some(sha), signed })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(tag: &str, pre: bool, draft: bool) -> Value {
        serde_json::json!({"tag_name": tag, "prerelease": pre, "draft": draft, "html_url": format!("https://github.com/o/r/releases/tag/{tag}"),
            "published_at": "2026-11-02T10:00:00Z", "body": "notes", "assets": []})
    }

    #[test]
    fn repo_names_are_validated() {
        assert_eq!(validate_repo(" civilian7/SQLStudio-releases ").unwrap(), ("civilian7".into(), "SQLStudio-releases".into()));
        for bad in ["", "a", "a/", "/b", "a/b/c", "a b/c", "../x", "a/..", "a/.", "a/b?x", "a/b#", "ä/b"] {
            assert_eq!(validate_repo(bad), Err(UpdateError::BadRepo), "{bad}");
        }
    }

    #[test]
    fn releases_parse_skip_drafts_and_bad_tags_and_pick_by_channel() {
        let r = parse_release(&rel("v1.2.0", false, false)).unwrap();
        assert_eq!((r.version.to_string(), r.published.as_deref(), r.html_url.is_some()), ("1.2.0".into(), Some("2026-11-02"), true));
        assert!(parse_release(&rel("v1.3.0", false, true)).is_none(), "draft 제외");
        assert!(parse_release(&rel("nightly", false, false)).is_none(), "semver 가 아닌 태그 제외");
        let mut odd = rel("1.0.0", false, false);
        odd["html_url"] = serde_json::json!("https://evil.test/x");
        assert_eq!(parse_release(&odd).unwrap().html_url, None, "릴리스 페이지는 github.com 만");
        let list = serde_json::json!([rel("v1.2.0", false, false), rel("v1.10.0-beta.1", true, false), rel("v1.9.0", false, false), rel("v2.0.0", false, true)]);
        let all = parse_list(list.to_string().as_bytes()).unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(choose(all.clone(), false).unwrap().version.to_string(), "1.9.0", "stable 은 prerelease 를 빼고 숫자 비교");
        assert_eq!(choose(all, true).unwrap().version.to_string(), "1.10.0-beta.1");
        assert!(matches!(parse_latest(b"[]"), Err(UpdateError::NoRelease)));
        assert!(matches!(parse_list(b"{}"), Err(UpdateError::BadManifest(_))));
    }

    fn asset(name: &str) -> Value {
        serde_json::json!({"name": name, "size": 10, "browser_download_url": format!("https://github.com/o/r/releases/download/v1.2.0/{name}")})
    }

    #[test]
    fn assets_are_picked_by_name_rule_and_digest_is_read() {
        let mut v = rel("v1.2.0", false, false);
        let mut zip = asset("SQLStudio-1.2.0-win-x64.zip");
        zip["digest"] = serde_json::json!(format!("sha256:{}", "AB".repeat(32)));
        v["assets"] = serde_json::json!([
            asset("SQLStudio-1.2.0-win-x64-setup.exe"),
            asset("SQLStudio-1.2.0-win-x64-setup.zip"),
            asset("SQLStudio-1.2.0-mac-arm64.zip"),
            asset("SQLStudio-1.1.0-win-x64.zip"),
            zip,
            asset("SHA256SUMS"),
            asset("SHA256SUMS.sig"),
            {"name": "x.zip", "browser_download_url": "http://github.com/x.zip"},
        ]);
        let r = parse_release(&v).unwrap();
        assert_eq!(r.assets.len(), 7, "평문 주소 자산은 버린다");
        let p = pick_assets(&r, "win-x64").unwrap();
        assert_eq!(p.zip.name, "SQLStudio-1.2.0-win-x64.zip", "판이 같은 것을 먼저");
        assert_eq!(p.zip.digest.as_deref(), Some("ab".repeat(32).as_str()));
        assert_eq!(p.sums.unwrap().name, "SHA256SUMS");
        assert!(p.sig.is_some());
        assert_eq!(pick_assets(&r, "linux-x64"), None);
        assert_eq!(pick_assets(&r, "mac-arm64").unwrap().zip.name, "SQLStudio-1.2.0-mac-arm64.zip");
        // 태그 판과 이름이 같은 zip 이 없으면 다른 판 zip 으로 물러서지 않는다(다운그레이드 막기, docs/93 M11)
        let mut old_only = rel("v1.2.0", false, false);
        old_only["assets"] = serde_json::json!([asset("SQLStudio-1.1.0-win-x64.zip"), asset("SQLStudio-1.2.0-beta-win-x64.zip"), asset("SHA256SUMS")]);
        assert_eq!(pick_assets(&parse_release(&old_only).unwrap(), "win-x64"), None);
        // 해시 파일 대신 <zip>.sha256
        let mut w = rel("v1.2.0", false, false);
        w["assets"] = serde_json::json!([asset("SQLStudio-1.2.0-win-x64.zip"), asset("SQLStudio-1.2.0-win-x64.zip.sha256")]);
        assert_eq!(pick_assets(&parse_release(&w).unwrap(), "win-x64").unwrap().sums.unwrap().name, "SQLStudio-1.2.0-win-x64.zip.sha256");
    }

    #[test]
    fn asset_hosts_are_limited_to_github() {
        let hosts: Vec<String> = ASSET_HOSTS.iter().map(|s| s.to_string()).collect();
        for ok in [
            "https://github.com/o/r/releases/download/v1/a.zip",
            "https://objects.githubusercontent.com/github-production-release-asset/1",
            "https://release-assets.githubusercontent.com/x",
        ] {
            assert!(asset_url_allowed(ok, &hosts), "{ok}");
        }
        for bad in [
            "http://github.com/a.zip",
            "https://evil.com/a.zip",
            "https://github.com.evil.com/a.zip",
            "https://githubusercontent.com/a",
            "https://user@github.com/a.zip",
            "https://xgithub.com/a",
            "ftp://github.com/a",
        ] {
            assert!(!asset_url_allowed(bad, &hosts), "{bad}");
        }
        // 시험용 루프백 항목만 평문 허용
        let local = vec!["127.0.0.1:8080".to_string()];
        assert!(asset_url_allowed("http://127.0.0.1:8080/a", &local));
        assert!(!asset_url_allowed("http://127.0.0.1:9090/a", &local));
    }

    #[test]
    fn rate_limit_is_detected() {
        assert_eq!(rate_limited(403, Some("0"), Some("1800000000")), Some(Some(1_800_000_000)));
        assert_eq!(rate_limited(429, None, None), Some(None));
        assert_eq!(rate_limited(403, Some("12"), None), None, "남은 횟수가 있으면 다른 403");
        assert_eq!(rate_limited(200, Some("0"), None), None);
    }

    #[test]
    fn notes_are_sanitized() {
        let md = "# 1.2.0\n![shot](https://evil.test/x.png) 그림\n- [링크](https://evil.test) 와 <https://evil.test/a>\n<img src=\"https://t.test/p.png\"> <b>굵게</b>\n[ref]: https://evil.test\nhttps://plain.test/x\n```\n<keep> [a](b)\n```";
        let s = sanitize_notes(md, 1000);
        assert!(!s.contains("evil.test/x.png") && !s.contains("<img") && !s.contains("](http") && !s.contains("<b>"), "{s}");
        assert!(s.contains("shot 그림") && s.contains("- 링크 와 evil.test/a") && s.contains("굵게"), "{s}");
        assert!(!s.contains("[ref]:"), "{s}");
        assert!(!s.contains("https://"), "맨 URL 도 자동 링크가 안 되게: {s}");
        assert!(s.contains("<keep> [a](b)"), "코드 블록은 그대로: {s}");
        assert!(sanitize_notes(&"가".repeat(50), 10).ends_with('…'));
    }
}
