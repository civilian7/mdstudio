//! 도움말 > 오픈소스 라이선스...(원본 `LumiMD.AboutForm` 의 오픈소스 고지 + 설치본 `licenses\` 폴더).
//! 설계는 SQLStudio `help/licenses`(바이너리 크레이트라 가져다 쓸 수 없어 간추려 다시 씀): 묶음 셋 —
//! **앱 구성 요소**([`APP_COMPONENTS`], 저장소 고지 파일 전문), **포함 자료**(`resources/licenses/content-notices.txt` 지금 언어 절),
//! **서드파티 크레이트**(`tools/licenses/crate-list.py --app md-studio` 가 만든 `crates.tsv`·`crate-texts.tsv`·`license-texts.txt`,
//! 실행 파일에 링크되는 크레이트 전체, 전문은 패키지에 든 파일 그대로 또는 `standard:` 표준 문구).
//! 화면은 앱 안의 창이 아니라 **HTML 문서**다(2026-11-13 사용자): 도움말 > 프로그램 정보의 「오픈소스 라이선스」 링크가 문서를
//! 데이터 폴더 `legal/` 에 만들어 기본 브라우저로 연다([`open`]). 「이용약관」도 같은 방식([`open_terms`], 설치본의 HTML 파일).
//! 의존성이 바뀌면 스크립트를 다시 돌려 커밋한다.

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;
use lumi_i18n::t;

/// 라이선스 목록·전문 파일(설치 폴더 `resources\licenses` — 실행 파일에 넣지 않는다, 1.67MB, 2026-11-20 docs/94 12.7).
/// 문서를 열 때마다 읽는다(드물게 쓰고 크므로 기억하지 않는다).
pub(crate) struct Data {
    /// `crates.tsv`: 이름·판·SPDX·저장소·….
    pub crates: String,
    /// `crate-texts.tsv`: 이름·판·저자·파일=글 번호.
    pub crate_texts: String,
    /// `license-texts.txt`: 글 번호마다 한 번만 담은 전문(0x1e 로 나눔).
    pub license_texts: String,
    /// `content-notices.txt`: 포함 자료 고지(언어 절).
    pub content_notices: String,
}

/// 파일 이름(`resources\licenses\…`).
pub(crate) const DATA_FILES: [&str; 4] = ["crates.tsv", "crate-texts.tsv", "license-texts.txt", "content-notices.txt"];

/// `dir` 에서 읽는다. 하나라도 없으면 그 파일 이름으로 오류(재설치 안내에 쓴다).
pub(crate) fn load(dir: Option<&std::path::Path>) -> Result<Data, String> {
    let dir = dir.ok_or_else(|| "resources\\licenses".to_string())?;
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).map_err(|e| {
        log::error!("라이선스 파일 {} 을 읽지 못했다: {e}", dir.join(name).display());
        format!("resources\\licenses\\{name}")
    });
    Ok(Data { crates: read(DATA_FILES[0])?, crate_texts: read(DATA_FILES[1])?, license_texts: read(DATA_FILES[2])?, content_notices: read(DATA_FILES[3])? })
}

/// 설치 폴더의 라이선스 자료.
pub(crate) fn installed() -> Result<Data, String> {
    load(crate::resources::dir(crate::resources::Kind::Licenses).as_deref())
}

/// 앱 구성 요소(크레이트 목록에 안 나오는 것: 포크·가져온 코드·아이콘·테마).
pub(crate) struct AppComponent {
    pub name: &'static str,
    pub license: &'static str,
    pub note: &'static str,
    pub text: Option<&'static str>,
}

pub(crate) const APP_COMPONENTS: &[AppComponent] = &[
    AppComponent { name: "GPUI (Zed)", license: "Apache-2.0", note: "forks/gpui", text: Some(include_str!("../../../../forks/gpui/gpui-pre/LICENSE-APACHE")) },
    AppComponent { name: "gpui-component", license: "Apache-2.0", note: "forks/gpui-component", text: Some(include_str!("../../../../forks/gpui-component/LICENSE-APACHE")) },
    AppComponent { name: "Lucide icons", license: "ISC", note: "forks/gpui-component/crates/assets", text: Some(include_str!("../../../../forks/gpui-component/crates/assets/LICENSE-LUCIDE")) },
    AppComponent { name: "JetBrains Islands theme", license: "Apache-2.0", note: "intellij-community · crates/ui/theme", text: Some(include_str!("../../../../crates/ui/theme/NOTICE")) },
    AppComponent {
        name: "D2Coding font",
        license: "OFL-1.1",
        note: "NAVER Corporation · apps/md-studio/assets/fonts",
        text: Some(include_str!("../../assets/fonts/D2Coding-OFL.txt")),
    },
    AppComponent {
        name: "lumi-everything (from delphilite/EverythingSDK)",
        license: "MPL-2.0",
        note: "Copyright (c) 1998-2024 Super Studio (Lsuper) · crates/core/everything/src/ipc.rs, win.rs",
        text: Some(include_str!("../../../../crates/core/everything/NOTICE")),
    },
    AppComponent {
        name: "markdown-it-emoji (emoji names)",
        license: "MIT",
        note: "Copyright (c) 2014 Vitaly Puzrin · modules/preview/data/emoji.tsv",
        text: Some(include_str!("../../modules/preview/data/LICENSE-markdown-it-emoji")),
    },
    AppComponent { name: "craft-settings, craft-atomic, gridcraft-numfmt", license: "MIT OR Apache-2.0", note: "crates/core/settings · crates/core/atomic · crates/core/numfmt", text: None },
];

/// 목록 한 줄.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub group: Group,
    pub name: String,
    pub version: String,
    pub license: String,
    pub url: String,
    pub authors: String,
    /// (파일 이름, 전문). 비면 「전문 없음」.
    pub texts: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    App,
    Content,
    Crate,
}

/// 전문 표: 글 번호 → 글.
fn texts_by_id(license_texts: &str) -> Vec<&str> {
    license_texts.split('\x1e').filter(|b| !b.is_empty()).map(|b| b.split_once('\n').map_or("", |(_, t)| t)).collect()
}

/// 고지 파일에서 한 언어 절. 없는 언어는 `ko`.
pub(crate) fn content_notice(text: &str, lang: &str) -> String {
    let section = |l: &str| {
        let head = format!("[{l}]");
        let mut lines = text.lines().skip_while(|x| x.trim() != head);
        lines.next()?;
        let body: Vec<&str> = lines.take_while(|x| !(x.starts_with('[') && x.trim_end().ends_with(']'))).collect();
        Some(body.join("\n").trim().to_string())
    };
    section(lang).or_else(|| section("ko")).unwrap_or_default()
}

/// 모든 줄(앱 구성 요소 → 포함 자료 → 크레이트 이름 순).
pub(crate) fn entries(lang: &str, data: &Data) -> Vec<Entry> {
    let mut out: Vec<Entry> = APP_COMPONENTS
        .iter()
        .map(|c| Entry {
            group: Group::App,
            name: c.name.into(),
            version: String::new(),
            license: c.license.into(),
            url: c.note.into(),
            authors: String::new(),
            texts: c.text.map(|t| vec![(String::new(), t.to_string())]).unwrap_or_default(),
        })
        .collect();
    out.push(Entry {
        group: Group::Content,
        name: "MDStudio".into(),
        version: String::new(),
        license: String::new(),
        url: String::new(),
        authors: String::new(),
        texts: vec![(String::new(), content_notice(&data.content_notices, lang))],
    });
    let blobs = texts_by_id(&data.license_texts);
    let map: std::collections::HashMap<(&str, &str), (&str, &str)> = data
        .crate_texts
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.len() >= 4).then(|| ((f[0], f[1]), (f[2], f[3])))
        })
        .collect();
    for l in data.crates.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 5 {
            continue;
        }
        let (authors, refs) = map.get(&(f[0], f[1])).copied().unwrap_or(("", ""));
        let texts = refs
            .split(';')
            .filter_map(|r| r.rsplit_once('='))
            .filter_map(|(name, n)| n.parse::<usize>().ok().and_then(|i| blobs.get(i)).map(|t| (name.to_string(), t.to_string())))
            .collect();
        out.push(Entry {
            group: Group::Crate,
            name: f[0].into(),
            version: f[1].into(),
            license: f[2].into(),
            url: f[3].into(),
            authors: authors.into(),
            texts,
        });
    }
    out
}

/// HTML 로 쓸 글(`&`·`<`·`>`·`"`).
fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// 오픈소스 라이선스 문서(HTML 한 파일): 묶음(앱 구성 요소 → 포함 자료 → 서드파티 크레이트)마다 항목의 이름·판·라이선스 식·
/// 저장소·저자와 전문. 맨 위에 항목으로 가는 목록을 둔다(브라우저의 찾기로 찾는다).
pub(crate) fn html(lang: &str, data: &Data) -> String {
    let all = entries(lang, data);
    let title = t!("mdlic.title");
    let mut out = String::with_capacity(1 << 20);
    out.push_str("<!doctype html>\n<html lang=\"");
    out.push_str(&esc(lang));
    out.push_str("\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>");
    out.push_str(&esc(&format!("{title} — MDStudio")));
    out.push_str("</title>\n<style>\n");
    out.push_str(
        "body{font-family:system-ui,'Malgun Gothic',sans-serif;font-size:14px;line-height:1.6;max-width:960px;margin:0 auto;padding:24px 16px;color:#1f2328;background:#fff}\n\
         h1{font-size:22px}h2{font-size:17px;margin-top:32px;border-bottom:1px solid #d0d7de;padding-bottom:4px}h3{font-size:15px;margin:24px 0 4px}\n\
         .meta{color:#57606a;font-size:13px}pre{background:#f6f8fa;border:1px solid #d0d7de;padding:12px;white-space:pre-wrap;word-break:break-word;font-size:12px}\n\
         ul.toc{columns:3;padding-left:18px;font-size:13px}a{color:#0969da;text-decoration:none}a:hover{text-decoration:underline}\n\
         @media (prefers-color-scheme:dark){body{color:#e6edf3;background:#0d1117}h2{border-color:#30363d}.meta{color:#8b949e}pre{background:#161b22;border-color:#30363d}a{color:#58a6ff}}\n",
    );
    out.push_str("</style>\n</head>\n<body>\n<h1>");
    out.push_str(&esc(&title));
    out.push_str("</h1>\n<p class=\"meta\">MDStudio ");
    out.push_str(&esc(env!("CARGO_PKG_VERSION")));
    out.push_str("</p>\n");
    let group_title = |g: Group| match g {
        Group::App => t!("mdlic.group.app"),
        Group::Content => t!("mdlic.group.content"),
        Group::Crate => t!("mdlic.group.crates"),
    };
    // 목록
    let mut last = None;
    for (i, e) in all.iter().enumerate() {
        if last != Some(e.group) {
            if last.is_some() {
                out.push_str("</ul>\n");
            }
            last = Some(e.group);
            out.push_str(&format!("<h2>{}</h2>\n<ul class=\"toc\">\n", esc(&group_title(e.group))));
        }
        out.push_str(&format!("<li><a href=\"#e{i}\">{}</a></li>\n", esc(&e.name)));
    }
    if last.is_some() {
        out.push_str("</ul>\n");
    }
    // 항목
    for (i, e) in all.iter().enumerate() {
        let head = if e.version.is_empty() { e.name.clone() } else { format!("{} {}", e.name, e.version) };
        out.push_str(&format!("<h3 id=\"e{i}\">{}</h3>\n", esc(&head)));
        let meta: Vec<String> = [&e.license, &e.url, &e.authors].into_iter().filter(|s| !s.is_empty()).map(|s| esc(s)).collect();
        if !meta.is_empty() {
            out.push_str(&format!("<p class=\"meta\">{}</p>\n", meta.join(" · ")));
        }
        for (name, text) in &e.texts {
            let label = match name.strip_prefix("standard:") {
                Some(spdx) => t!("mdlic.standard", spdx = spdx.to_string()),
                None => name.clone(),
            };
            if !label.is_empty() {
                out.push_str(&format!("<p class=\"meta\">{}</p>\n", esc(&label)));
            }
            out.push_str(&format!("<pre>{}</pre>\n", esc(text)));
        }
    }
    out.push_str("</body>\n</html>\n");
    out
}

/// 그 언어의 문서를 데이터 폴더 `legal/` 에 쓰고 경로를 돌려준다(열 때마다 다시 쓴다 — 판이 바뀌면 내용도 바뀐다).
fn write_html(lang: &str, data: &Data) -> std::io::Result<std::path::PathBuf> {
    let dir = crate::data_dir().ok_or_else(|| std::io::Error::other("no data folder"))?.join("legal");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("open-source-licenses-{lang}.html"));
    lumi_atomic::atomic_write(&path, html(lang, data).as_bytes())?;
    Ok(path)
}

/// 설치 자료가 없을 때: 재설치 안내(그 자리에서 — 시작 때 알림과 따로, 사용자가 연 것에 대한 답).
fn notify_reinstall(what: &str, window: &mut Window, cx: &mut App) {
    crate::resources::report_missing(what);
    window.push_notification(Notification::error(crate::resources::message(&[what.to_string()])), cx);
}

/// 오픈소스 라이선스: 문서(HTML)를 만들어 기본 브라우저로 연다(2026-11-13 사용자: 앱 안의 창 대신 별도 HTML).
/// 설치 폴더의 라이선스 자료가 없으면 재설치 안내.
pub(crate) fn open(window: &mut Window, cx: &mut App) {
    let lang = if lumi_i18n::global().locale() == "en" { "en" } else { "ko" };
    let data = match installed() {
        Ok(d) => d,
        Err(what) => return notify_reinstall(&what, window, cx),
    };
    match write_html(lang, &data) {
        Ok(path) => crate::export::open_with_system(&path, cx),
        Err(e) => window.push_notification(Notification::error(t!("mdlic.open_failed", message = e.to_string())), cx),
    }
}

/// 언어 파일: `<dir>\<접두>-<언어>.<확장자>`, 없으면 `-ko`.
fn lang_file(dir: Option<std::path::PathBuf>, stem: &str, ext: &str) -> Option<std::path::PathBuf> {
    let lang = if lumi_i18n::global().locale() == "en" { "en" } else { "ko" };
    let d = dir?;
    [d.join(format!("{stem}-{lang}.{ext}")), d.join(format!("{stem}-ko.{ext}"))].into_iter().find(|p| p.is_file())
}

/// 이용약관 문서(HTML)의 경로: 설치 폴더 `resources\legal\terms-<언어>.html`(없으면 `terms-ko.html`). 없으면 `None`
/// (내장 대체본 없음 — 재설치 안내). 문서는 `resources/legal/terms-{ko,en}.html`(표준 구성의 초안 — 시행일은 비어 있다).
pub(crate) fn terms_path() -> Option<std::path::PathBuf> {
    lang_file(crate::resources::dir(crate::resources::Kind::Legal), "terms", "html")
}

/// 버전 히스토리 글: 설치 폴더 `resources\history\history-<언어>.md`(없으면 `history-ko.md`). 없으면 빈 글(정보 창에 히스토리 칸이
/// 비고, 재설치 안내는 시작 때 한 번). 프로그램 정보 창 아래에 보인다(`lumi_shell::about::set_history`). 형식: `## 버전` 머리 + `- 항목` 줄.
pub(crate) fn history_text() -> String {
    match lang_file(crate::resources::dir(crate::resources::Kind::History), "history", "md").map(std::fs::read_to_string) {
        Some(Ok(text)) => text,
        _ => {
            crate::resources::report_missing("resources\\history");
            String::new()
        }
    }
}

/// 이용약관을 기본 브라우저로 연다. 없으면 재설치 안내.
pub(crate) fn open_terms(cx: &mut App) {
    match terms_path() {
        Some(path) => crate::export::open_with_system(&path, cx),
        None => crate::with_window(cx, |window, cx| notify_reinstall("resources\\legal", window, cx)),
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn files_parse_and_every_crate_has_a_text() {
        let data = installed().expect("시험은 저장소 resources/licenses");
        let all = entries("ko", &data);
        let crates: Vec<&Entry> = all.iter().filter(|e| e.group == Group::Crate).collect();
        assert!(crates.len() > 100, "crates.tsv 를 다시 만드세요: python tools/licenses/crate-list.py --app md-studio");
        assert!(crates.iter().all(|e| !e.license.is_empty()));
        let without: Vec<&str> = crates.iter().filter(|e| e.texts.is_empty()).map(|e| e.name.as_str()).collect();
        assert!(without.is_empty(), "전문 없는 크레이트: {without:?}");
        for must in ["markdown", "krilla", "rquickjs"] {
            assert!(crates.iter().any(|e| e.name == must), "{must}");
        }
        assert!(content_notice(&data.content_notices, "fr").contains("기호 표"));
        // HTML 문서: 모든 항목이 들어 있고 글은 이스케이프된다
        let doc = html("ko", &data);
        assert!(doc.starts_with("<!doctype html>") && doc.contains("<h3 id=\"e0\">") && doc.contains("krilla"));
        assert_eq!(doc.matches("<h3 id=").count(), all.len());
        assert_eq!(esc("a<b>&\"c\""), "a&lt;b&gt;&amp;&quot;c&quot;");
    }

    /// 설치 폴더에 라이선스 자료가 없으면 그 파일 이름으로 오류(재설치 안내) — 내장 대체본은 없다. 약관·히스토리도 설치 폴더에서만.
    #[test]
    fn missing_install_files_name_what_to_reinstall() {
        assert_eq!(load(None).err().as_deref(), Some("resources\\licenses"));
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("crates.tsv"), "a\t1\tMIT\tx\ty\n").unwrap();
        assert_eq!(load(Some(dir.path())).err().as_deref(), Some("resources\\licenses\\crate-texts.tsv"));
        assert!(terms_path().is_some_and(|p| p.ends_with("terms-ko.html")), "시험은 저장소 resources/legal");
        assert!(!history_text().is_empty());
        crate::resources::set_root_for_test(Some(None));
        assert!(terms_path().is_none());
        assert!(history_text().is_empty());
        crate::resources::set_root_for_test(None);
    }
}
