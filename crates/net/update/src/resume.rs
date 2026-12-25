//! 이어받기 내려받기(원본 SC `TSCHttpClient.DownloadResumable` — LumiMD 플러그인 설치가 쓴다).
//!
//! - 받는 동안은 `<dest>.part`, 곁에 `<dest>.part.meta`(JSON: 주소·ETag·Last-Modified·전체 크기)를 둔다.
//! - **끊기거나 취소되면 `.part`·`.meta`를 지우지 않는다** — 다음 호출이 `Range: bytes=<크기>-` + `If-Range`로 이어 받는다.
//! - 이어 받을 조건: `.part`가 있고, meta 의 주소가 같고, 강한 ETag 또는 Last-Modified 가 있을 때(검증자 없이 이어 붙이면
//!   바뀐 파일의 뒷부분을 섞을 수 있다 — 원본은 검증자 없이도 Range 를 보냈다. 여기는 처음부터 받는다).
//! - 서버가 206 이면 `Content-Range: bytes <크기>-…/<전체>`를 맞춰 보고 덧붙인다. 200 이면(Range 무시·파일 바뀜) `.part`를
//!   비우고 처음부터. 416 이면 `.part`가 이미 전체 크기일 때만 끝난 것으로, 아니면 버리고 처음부터(한 번).
//! - SHA-256 은 이미 받은 앞부분을 다시 읽어 이어 센다. **받은 파일을 믿는 근거는 부르는 쪽의 기대 해시 비교뿐이다**
//!   ([`crate::stage::verify_hash`]) — 이어 붙인 결과가 틀리면 그 비교에서 버려진다.
//! - 끝나면 전체 크기(알면)와 실제 크기를 맞춰 본 뒤 `.part` → `dest` 이름 바꾸기, meta 를 지운다.
//! - 주소와 리다이렉트 허용 호스트·크기 한도·시간 한도는 [`crate::stage::download_for`]와 같다.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lumi_rest::{ClientOptions, Request, Response, RestClient, Url};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::stage::{Limits, StageError};
use crate::{AppIdentity, UpdateError, map_error};

/// `.part.meta` 내용.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartMeta {
    pub url: String,
    #[serde(default)]
    pub etag: String,
    #[serde(default, rename = "lastModified")]
    pub last_modified: String,
    /// 전체 크기(모르면 0).
    #[serde(default, rename = "totalSize")]
    pub total: u64,
}

impl PartMeta {
    /// `If-Range` 값(강한 ETag 우선, 없으면 Last-Modified). 약한 ETag(`W/`)는 If-Range 에 못 쓴다(RFC 9110 13.1.5).
    pub fn validator(&self) -> Option<&str> {
        let e = self.etag.trim();
        if !e.is_empty() && !e.starts_with("W/") {
            return Some(e);
        }
        let l = self.last_modified.trim();
        (!l.is_empty()).then_some(l)
    }
}

/// `<dest>.part`.
pub fn part_path(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

/// `<dest>.part.meta`.
pub fn meta_path(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".part.meta");
    PathBuf::from(s)
}

/// 남은 `.part`·`.meta`를 지운다(사용자가 처음부터 받기로 할 때).
pub fn discard_partial(dest: &Path) {
    let _ = fs::remove_file(part_path(dest));
    let _ = fs::remove_file(meta_path(dest));
}

/// 이어 받을 수 있는 앞부분 크기(없으면 0). 화면에 「이어 받기」를 알릴 때.
pub fn resumable_bytes(dest: &Path, url: &str) -> u64 {
    match read_meta(&meta_path(dest)) {
        Some(m) if m.url == url && m.validator().is_some() => fs::metadata(part_path(dest)).map(|m| m.len()).unwrap_or(0),
        _ => 0,
    }
}

fn read_meta(p: &Path) -> Option<PartMeta> {
    serde_json::from_slice(&fs::read(p).ok()?).ok()
}

fn write_meta(p: &Path, m: &PartMeta) -> io::Result<()> {
    fs::write(p, serde_json::to_vec(m).map_err(io::Error::other)?)
}

/// `bytes 200-1023/2048` → (200, Some(2048)). `*`(모름)은 `None`.
pub fn parse_content_range(v: &str) -> Option<(u64, Option<u64>)> {
    let rest = v.trim().strip_prefix("bytes")?.trim_start();
    let (range, total) = rest.split_once('/')?;
    let (start, _end) = range.trim().split_once('-')?;
    let start = start.trim().parse().ok()?;
    let total = match total.trim() {
        "*" => None,
        t => Some(t.parse().ok()?),
    };
    Some((start, total))
}

fn io_err(e: io::Error) -> StageError {
    StageError::Io(e.to_string())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// 이미 받은 앞부분을 해시에 먹인다.
fn hash_prefix(part: &Path, hasher: &mut Sha256) -> io::Result<u64> {
    let mut f = File::open(part)?;
    let mut buf = vec![0u8; 256 * 1024];
    let mut n_all = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        n_all += n as u64;
    }
    Ok(n_all)
}

/// 한 번의 요청 결과.
enum Round {
    /// 다 받았다(해시).
    Done(String),
    /// 이어 받기가 맞지 않았다 — 버리고 처음부터 한 번 더.
    Restart,
}

/// 이어받기 내려받기. 돌려주는 값 = 받은 파일 전체의 SHA-256(소문자 16진). 진행 `(받은, 전체?)`는 앞부분을 포함한 값.
/// 실패·취소면 `.part`·`.meta`를 남긴다(다음 호출이 이어 받는다). 크기가 맞지 않는 등 망가진 앞부분은 지운다.
#[allow(clippy::too_many_arguments)]
pub async fn download_resumable_for(
    app: AppIdentity,
    url: &str,
    dest: &Path,
    hosts: &[String],
    app_version: &str,
    limits: Limits,
    cancel: Arc<AtomicBool>,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<String, StageError> {
    if !crate::github::asset_url_allowed(url, hosts) {
        return Err(StageError::Download(UpdateError::Refused("asset host is not allowed".into())));
    }
    let parsed = Url::parse(url).map_err(|e| StageError::Download(UpdateError::BadUrl(e.to_string())))?;
    let guard = crate::github::guard_for(hosts).map_err(StageError::Download)?;
    let client = RestClient::new(guard, &ClientOptions { user_agent: app.user_agent(app_version), max_redirects: 5, ..ClientOptions::default() })
        .map_err(|e| StageError::Download(map_error(e)))?;
    if let Some(dir) = dest.parent() {
        fs::create_dir_all(dir).map_err(io_err)?;
    }
    for _ in 0..2 {
        match round(&client, &parsed, url, dest, limits, &cancel, &mut progress).await? {
            Round::Done(h) => return Ok(h),
            Round::Restart => discard_partial(dest),
        }
    }
    Err(StageError::Download(UpdateError::Refused("the server did not honour the resumed range".into())))
}

async fn round(
    client: &RestClient,
    parsed: &Url,
    url: &str,
    dest: &Path,
    limits: Limits,
    cancel: &Arc<AtomicBool>,
    progress: &mut impl FnMut(u64, Option<u64>),
) -> Result<Round, StageError> {
    let part = part_path(dest);
    let meta_p = meta_path(dest);
    let meta = read_meta(&meta_p).filter(|m| m.url == url);
    let have = match (&meta, fs::metadata(&part)) {
        (Some(m), Ok(md)) if m.validator().is_some() && md.is_file() => md.len(),
        _ => {
            discard_partial(dest);
            0
        }
    };
    if have > limits.max_zip {
        discard_partial(dest);
        return Ok(Round::Restart);
    }
    let mut hasher = Sha256::new();
    if have > 0 {
        let n = hash_prefix(&part, &mut hasher).map_err(io_err)?;
        if n != have {
            return Ok(Round::Restart);
        }
    }
    let mut headers = vec![("Accept".to_string(), "application/octet-stream".to_string())];
    if have > 0 {
        headers.push(("Range".into(), format!("bytes={have}-")));
        if let Some(v) = meta.as_ref().and_then(PartMeta::validator) {
            headers.push(("If-Range".into(), v.to_string()));
        }
    }
    let mut file = OpenOptions::new().create(true).write(true).truncate(have == 0).open(&part).map_err(io_err)?;
    file.seek(SeekFrom::Start(have)).map_err(io_err)?;
    // 머리에서 정해진 것: 받은 바이트(앞부분 포함), 전체 크기
    let state = std::cell::Cell::new((have, None::<u64>));
    let mut write_err: Option<io::Error> = None;
    let file_cell = std::cell::RefCell::new(&mut file);
    let hasher_cell = std::cell::RefCell::new(&mut hasher);
    let head = |r: &Response| -> Result<(), String> {
        let total;
        if r.status == 206 {
            let (start, t) = r.header("content-range").and_then(parse_content_range).ok_or("bad Content-Range")?;
            if start != have {
                return Err("range mismatch".into());
            }
            total = t;
            state.set((have, total));
        } else {
            // 200: 처음부터 — 앞부분을 비운다(Range 무시·파일 바뀜)
            if have > 0 {
                let mut f = file_cell.borrow_mut();
                f.set_len(0).map_err(|e| e.to_string())?;
                f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
                **hasher_cell.borrow_mut() = Sha256::new();
            }
            total = r.header("content-length").and_then(|v| v.trim().parse().ok());
            state.set((0, total));
        }
        if total.is_some_and(|t| t > limits.max_zip) {
            return Err("too large".into());
        }
        let m = PartMeta {
            url: url.to_string(),
            etag: r.header("etag").unwrap_or("").to_string(),
            last_modified: r.header("last-modified").unwrap_or("").to_string(),
            total: total.unwrap_or(0),
        };
        write_meta(&meta_p, &m).map_err(|e| e.to_string())
    };
    let max_bytes = usize::try_from(limits.max_zip.saturating_sub(have).max(1)).unwrap_or(usize::MAX);
    let result = client
        .download_with_head(
            Request { method: "GET".into(), url: parsed.clone(), headers, body: None, timeout: Some(limits.download_timeout), max_bytes },
            head,
            |_, chunk| {
                if cancel.load(Ordering::Relaxed) {
                    return Err("cancelled".into());
                }
                let (got, total) = state.get();
                if got + chunk.len() as u64 > limits.max_zip {
                    return Err("too large".into());
                }
                if let Err(e) = file_cell.borrow_mut().write_all(chunk) {
                    let msg = e.to_string();
                    write_err = Some(e);
                    return Err(msg);
                }
                hasher_cell.borrow_mut().update(chunk);
                let got = got + chunk.len() as u64;
                state.set((got, total));
                progress(got, total);
                Ok(())
            },
        )
        .await;
    drop(file_cell);
    drop(hasher_cell);
    let resp = match result {
        Ok(r) => r,
        // 취소·끊김: 앞부분을 남긴다(다음에 이어 받는다)
        Err(_) if cancel.load(Ordering::Relaxed) => {
            let _ = file.flush();
            return Err(StageError::Cancelled);
        }
        Err(e) => {
            let _ = file.flush();
            if let Some(w) = write_err {
                return Err(io_err(w));
            }
            let msg = e.to_string();
            if msg.contains("range mismatch") || msg.contains("bad Content-Range") {
                drop(file);
                return Ok(Round::Restart);
            }
            let mapped = map_error(e);
            if mapped == UpdateError::TooLarge || msg.contains("too large") {
                drop(file);
                discard_partial(dest);
                return Err(StageError::TooLarge);
            }
            return Err(StageError::Download(mapped));
        }
    };
    match resp.status {
        200 | 206 => {}
        416 if have > 0 => {
            // 이미 끝까지 받았나: meta 의 전체 크기와 같을 때만
            drop(file);
            let total = meta.map(|m| m.total).unwrap_or(0);
            if total > 0 && total == have {
                return finish(&part, &meta_p, dest, hex(&hasher.finalize()));
            }
            return Ok(Round::Restart);
        }
        s => {
            // 오류 응답: 앞부분은 그대로 둔다(본문은 쓰지 않았다)
            return Err(StageError::Download(UpdateError::Status(s)));
        }
    }
    file.flush().and_then(|()| file.sync_all()).map_err(io_err)?;
    drop(file);
    let size = fs::metadata(&part).map_err(io_err)?.len();
    let (_, total) = state.get();
    if total.is_some_and(|t| t != size) {
        // 잘린 스트림: 처음부터 다시가 아니라 다음 호출에 이어 받게 남긴다
        return Err(StageError::Download(UpdateError::Refused(format!("incomplete download ({size} of {} bytes)", total.unwrap_or(0)))));
    }
    finish(&part, &meta_p, dest, hex(&hasher.finalize()))
}

fn finish(part: &Path, meta_p: &Path, dest: &Path, hash: String) -> Result<Round, StageError> {
    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(part, dest).map_err(io_err)?;
    let _ = fs::remove_file(meta_p);
    Ok(Round::Done(hash))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_range_and_validator() {
        assert_eq!(parse_content_range("bytes 200-1023/2048"), Some((200, Some(2048))));
        assert_eq!(parse_content_range("bytes 0-9/*"), Some((0, None)));
        assert_eq!(parse_content_range("items 0-9/10"), None);
        let mut m = PartMeta { url: "u".into(), etag: "W/\"x\"".into(), last_modified: String::new(), total: 0 };
        assert_eq!(m.validator(), None);
        m.last_modified = "Wed, 21 Oct 2015 07:28:00 GMT".into();
        assert_eq!(m.validator(), Some("Wed, 21 Oct 2015 07:28:00 GMT"));
        m.etag = "\"abc\"".into();
        assert_eq!(m.validator(), Some("\"abc\""));
        assert_eq!(part_path(Path::new("a/p.zip")), PathBuf::from("a/p.zip.part"));
    }
}
