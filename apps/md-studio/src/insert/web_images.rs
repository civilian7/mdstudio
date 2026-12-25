//! 웹 그림 내려받기(원본 `LumiMD.WebImages` + `DocumentService.DownloadWebImages`·`DownloadImages`·`FinishDownloadInTab`).
//!
//! - 삽입 > 웹 그림 내려받기: 본문의 웹 그림(코드 밖 `![…](http…)`·`<img src>`)을 문서 옆 `<문서>.assets/`에 받고
//!   링크를 상대 경로로 바꾼다. 설정 `[image] paste_download`를 켜면 Ctrl+V 로 붙인 글의 웹 그림만 곧바로 받는다.
//! - 원본 규칙: 그림이 아닌 응답(로그인·오류 HTML 200)은 **바이트 머리로** 버린다. 하나가 실패해도 나머지는 계속.
//!   100개·그림 하나 20 MB·합계 200 MB 상한(2026-11-13: 넘은 그림은 실패와 따로 「건너뛰었습니다」 경고로 수를 알린다 —
//!   개수 초과분·한 장 초과·합계 초과. 합계는 받기 전에 남은 몫만큼만 받는다). 받는 동안 사용자가 고쳤을 수 있어 **지금의 원문**에서 주소 글자로 찾아 바꾼다
//!   (실행 취소 한 번). 저장하지 않은 문서는 그림 둘 자리가 없어 먼저 저장하라고 알린다.
//! - 네트워크는 사용자가 명령을 내렸거나(또는 설정을 켜고 붙였을) 때만 쓴다. `lumi-rest` NetGuard 가 그림 주소의 그 호스트
//!   (+등록 도메인)만 허용하고, DNS 결과까지 사설·루프백을 막는다. 다른 호스트로 넘기는 리다이렉트는 실패로 남는다(웹 주소 그대로).

use std::collections::HashMap;

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use lumi_i18n::t;
use md_studio_insert::{image, webimages};

/// 받은 그림 하나.
struct Fetched {
    url: String,
    result: Result<(Vec<u8>, &'static str), Miss>,
}

/// 받지 못한 까닭.
#[derive(Debug, PartialEq, Eq)]
enum Miss {
    /// 상한(한 장·합계)을 넘어 건너뛰었다 — 사용자에게 수를 알린다.
    Limit,
    Failed(String),
}

/// 합계 상한(바이트). 받은 그림이 이를 넘게 하면 그 그림은 버리고 건너뜀으로 센다.
const TOTAL_BYTES: usize = webimages::TOTAL_MB << 20;

/// 합계 상한 판정: 지금까지 `total` 바이트를 받았을 때 `len` 바이트 그림을 더 받을 수 있나.
fn fits_total(total: usize, len: usize) -> bool {
    total.saturating_add(len) <= TOTAL_BYTES
}

/// 개수 상한으로 자르고 잘린 수를 돌려준다.
fn cap_count(urls: &mut Vec<String>) -> usize {
    let cut = urls.len().saturating_sub(webimages::MAX_COUNT);
    urls.truncate(webimages::MAX_COUNT);
    cut
}

/// 상한 때문에 건너뛴 그림 알림 글(없으면 `None`).
fn limit_note(skipped: usize) -> Option<String> {
    (skipped > 0).then(|| {
        t!(
            "mdmedia.web.limit_skipped",
            count = skipped as i64,
            max = webimages::MAX_COUNT as i64,
            image_mb = webimages::MAX_MB as i64,
            total_mb = webimages::TOTAL_MB as i64
        )
    })
}

/// 블로킹 받기(전용 스레드). 실패는 그림마다 까닭으로.
fn download_all(urls: Vec<String>) -> Vec<Fetched> {
    let mut hosts: Vec<String> = urls.iter().flat_map(|u| md_studio_export::article::allowed_hosts(u)).collect();
    hosts.sort();
    hosts.dedup();
    let fail_all = |e: String| urls.iter().map(|u| Fetched { url: u.clone(), result: Err(Miss::Failed(e.clone())) }).collect::<Vec<_>>();
    // 문서에서 온 주소 — IP 를 그대로 적었어도 공개 주소만(docs/93 M4)
    let guard = match lumi_rest::NetGuard::parse_public(&hosts) {
        Ok(g) => g,
        Err(e) => return fail_all(e.to_string()),
    };
    let client = match lumi_rest::RestClient::new(
        guard,
        &lumi_rest::ClientOptions { user_agent: concat!("MDStudio/", env!("CARGO_PKG_VERSION")).into(), ..lumi_rest::ClientOptions::default() },
    ) {
        Ok(c) => c,
        Err(e) => return fail_all(e.to_string()),
    };
    let rt = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(rt) => rt,
        Err(e) => return fail_all(e.to_string()),
    };
    let mut total = 0usize;
    urls.iter()
        .map(|u| {
            let result = (|| {
                // 합계 상한이 찼으면 받지 않는다(건너뜀)
                if !fits_total(total, 1) {
                    return Err(Miss::Limit);
                }
                // 꺾쇠 표기는 공백을 품을 수 있다 — 보내기 전에 감싼다
                let parsed = lumi_rest::Url::parse(&u.replace(' ', "%20")).map_err(|e| Miss::Failed(e.to_string()))?;
                let resp = rt
                    .block_on(client.send(lumi_rest::Request {
                        method: "GET".into(),
                        url: parsed,
                        headers: vec![("accept".into(), "image/*,*/*;q=0.5".into())],
                        body: None,
                        timeout: Some(std::time::Duration::from_secs(20)),
                        // 한 장 상한과 남은 합계 중 작은 쪽까지만 받는다(넘으면 연결을 끊는다)
                        max_bytes: (webimages::MAX_MB << 20).min(TOTAL_BYTES - total),
                    }))
                    .map_err(|e| match e {
                        lumi_rest::RestError::TooLarge(_) => Miss::Limit,
                        e => Miss::Failed(e.to_string()),
                    })?;
                if !(200..300).contains(&resp.status) {
                    return Err(Miss::Failed(format!("HTTP {}", resp.status)));
                }
                let ct = resp.header("content-type").unwrap_or("").to_string();
                let ext = webimages::image_extension(&ct, &resp.body);
                if ext.is_empty() {
                    return Err(Miss::Failed(format!("not an image (Content-Type: {ct})")));
                }
                if !fits_total(total, resp.body.len()) {
                    return Err(Miss::Limit);
                }
                total += resp.body.len();
                Ok((resp.body, ext))
            })();
            Fetched { url: u.clone(), result }
        })
        .collect()
}

/// 본문의 웹 그림을 받는다. `only`가 있으면 그 주소들만(지금 본문에 남은 것만) — 붙여넣기가 부를 때(조용히).
pub(super) fn download(only: Option<Vec<String>>, window: &mut Window, cx: &mut App) {
    let Some((text, _)) = super::text_and_sel(cx) else { return };
    let quiet = only.is_some();
    let mut urls = webimages::list_remote(&text);
    if let Some(only) = &only {
        urls.retain(|u| only.contains(u));
    }
    if urls.is_empty() {
        if !quiet {
            super::info(window, cx, t!("mdmedia.web.nothing"));
        }
        return;
    }
    let Some(doc) = super::doc_path(cx) else {
        super::info(window, cx, t!("mdmedia.web.save_first"));
        return;
    };
    let total = urls.len();
    // 개수 상한을 넘은 주소는 받지 않고 건너뜀으로 센다(웹 주소 그대로)
    let over_count = cap_count(&mut urls);
    let Some(editor) = super::editor(cx) else { return };
    let (prefix, alt_default) = crate::media_prefs::image_defaults(cx);
    super::info(window, cx, t!("mdmedia.web.downloading", count = urls.len() as i64));
    let task = cx.background_spawn(async move {
        let handle = std::thread::spawn(move || download_all(urls));
        handle.join().unwrap_or_default()
    });
    window
        .spawn(cx, async move |cx| {
            let fetched = task.await;
            let _ = cx.update(|window, cx| {
                // 기다리는 사이 탭이 닫혔거나 다른 문서가 됐으면 버린다
                let same = super::doc_path(cx).is_some_and(|p| p == doc) && super::editor(cx).is_some_and(|e| e == editor);
                if !same {
                    return;
                }
                let mut map: HashMap<String, String> = HashMap::new();
                let mut limited = over_count;
                for f in fetched {
                    match f.result {
                        Ok((bytes, ext)) => match image::save_bytes_with(Some(&doc), &format!("image{ext}"), &bytes, "", &alt_default, &prefix) {
                            Ok(d) => {
                                map.insert(f.url, d.relative);
                            }
                            Err(e) => log::warn!("웹 그림을 파일로 저장하지 못했습니다: {} ({})", f.url, super::image_ui::drop_error(&e)),
                        },
                        Err(Miss::Limit) => {
                            limited += 1;
                            log::info!("웹 그림이 상한을 넘어 건너뛰었습니다: {}", f.url);
                        }
                        Err(Miss::Failed(e)) => log::warn!("웹 그림을 내려받지 못했습니다: {} ({e})", f.url),
                    }
                }
                // 상한 때문에 건너뛴 그림은 몇 장인지 따로 알린다(실패와 구분)
                if let Some(msg) = limit_note(limited) {
                    window.push_notification(gpui_kit::component::notification::Notification::warning(msg), cx);
                }
                let folder = image::folder_for(&doc).and_then(|f| f.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_default();
                if map.is_empty() {
                    super::error(window, cx, t!("mdmedia.web.none_saved", total = total as i64));
                    return;
                }
                // 지금의 원문에서 바꾼다(받는 동안 고쳤을 수 있다) — 바뀐 구간 하나로 실행 취소 한 번
                let now = editor.read(cx).value().to_string();
                let new = webimages::rewrite_remote(&now, |u| map.get(u).cloned());
                if new != now {
                    let pre = now.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
                    let mut pre = pre;
                    while !now.is_char_boundary(pre) || !new.is_char_boundary(pre) {
                        pre -= 1;
                    }
                    let suf = now[pre..].bytes().rev().zip(new[pre..].bytes().rev()).take_while(|(a, b)| a == b).count();
                    let (mut a_end, mut b_end) = (now.len() - suf, new.len() - suf);
                    while !now.is_char_boundary(a_end) || !new.is_char_boundary(b_end) {
                        a_end += 1;
                        b_end += 1;
                    }
                    let sel = editor.read(cx).selected_range();
                    editor.update(cx, |e, cx| {
                        crate::tab_flags::guarded_edits(e, vec![(pre..a_end, new[pre..b_end].to_string())], window, cx);
                        // 캐럿은 바뀐 구간 앞이면 그대로(뒤면 길이만큼 옮긴다)
                        let shift = |x: usize| if x <= pre { x } else { (x as isize + b_end as isize - a_end as isize).max(pre as isize) as usize };
                        e.set_selected_range(shift(sel.start)..shift(sel.end), cx);
                    });
                }
                if map.len() == total {
                    super::success(window, cx, t!("mdmedia.web.saved", count = map.len() as i64, folder = folder));
                } else {
                    window.push_notification(
                        gpui_kit::component::notification::Notification::warning(t!(
                            "mdmedia.web.partial",
                            total = total as i64,
                            count = map.len() as i64,
                            folder = folder
                        )),
                        cx,
                    );
                }
            });
        })
        .detach();
}

/// 붙여넣기(Ctrl+V)할 글에 웹 그림이 있고 설정이 켜져 있으면, 편집기가 붙인 뒤 그 주소들만 받는다.
pub(super) fn after_paste(text: &str, cx: &mut App) {
    if !crate::media_prefs::current(cx).image.paste_download {
        return;
    }
    let urls = webimages::list_remote(text);
    if urls.is_empty() {
        return;
    }
    // 편집기가 붙인 다음에 본다
    super::with_window(cx, move |window, cx| download(Some(urls), window, cx));
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn count_limit_cuts_and_reports_the_rest() {
        // 정상: 상한 이하면 그대로, 건너뛴 것 없음
        let mut urls: Vec<String> = (0..webimages::MAX_COUNT).map(|i| format!("https://a.example/{i}.png")).collect();
        assert_eq!(cap_count(&mut urls), 0);
        assert_eq!(urls.len(), webimages::MAX_COUNT);
        // 초과: 상한 + 7 → 7 건너뜀
        let mut urls: Vec<String> = (0..webimages::MAX_COUNT + 7).map(|i| format!("https://a.example/{i}.png")).collect();
        assert_eq!(cap_count(&mut urls), 7);
        assert_eq!(urls.len(), webimages::MAX_COUNT);
        assert!(limit_note(7).is_some() && limit_note(0).is_none());
    }

    #[test]
    fn total_limit_boundary() {
        assert!(fits_total(0, TOTAL_BYTES));
        assert!(!fits_total(0, TOTAL_BYTES + 1));
        assert!(fits_total(TOTAL_BYTES - 5, 5));
        assert!(!fits_total(TOTAL_BYTES - 5, 6));
        // 꽉 찼으면 1 바이트도 받지 않는다
        assert!(!fits_total(TOTAL_BYTES, 1));
    }
}
