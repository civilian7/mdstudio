//! 「URL 에서 열기」 — 웹 페이지를 받아 본문만 추려 새 문서로(원본 `mdcOpenUrl` + `LumiMD.WebArticle`).
//!
//! - 네트워크는 사용자가 [열기]를 누른 그때만 쓴다. `lumi-rest`(rustls·OS 인증서)가 받고, NetGuard 가 그 호스트만
//!   허용하며 **사설·루프백·링크 로컬 주소는 막는다**(DNS 결과까지, IP 를 그대로 적은 주소·IPv6 안의 IPv4 도 —
//!   `NetGuard::parse_public`, docs/93 M4). 응답은 8 MB·30초 상한.
//! - 마크다운 원문(.md·.txt 등 `text/plain`·`text/markdown`)이면 그대로, HTML 이면 본문을 추려 마크다운으로.
//! - 본문을 못 찾으면 그 까닭을 알리고 문서를 만들지 않는다.
//! - 창(원본 `LumiMD.UrlForm`): 주소 칸 + **전에 연 주소 목록**(8개, 친 글로 거름, 누르면 칸에), 클립보드에 주소 한 줄이 있으면
//!   그것이 처음 값(원본 사용자 지시 2026-09-26 — 지난번 주소보다 앞선다), [기록 지우기](먼저 묻고, 창을 취소로 닫아도 지운 채).
//! - 깃허브·깃랩 페이지 주소는 원문 주소로 고쳐 받는다(`article::raw_url`). 기록은 **받기 전에** 남긴다 — 오타로 실패한 긴 주소를
//!   다시 통째로 치지 않게(원본 `ImportUrl`). MCP `open_url` 도 같은 길.

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    h_flex,
    input::{Input, InputEvent, InputState},
    notification::Notification,
    v_flex,
    WindowExt as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth, LabelWidth};

use crate::area::AreaHandle;

const MAX_BYTES: usize = 8 * 1024 * 1024;

struct UrlForm {
    url: Entity<InputState>,
    error: Option<String>,
    /// 전에 연 주소(창을 열 때의 사본 — 지우면 비운다).
    history: Vec<String>,
    /// 「그림도 내려받기」(원본 `urlIncludeImages` — 처음 값은 지난번, [열기]를 누르면 기억).
    with_images: bool,
    _sub: Subscription,
}

fn recent_urls(cx: &App) -> Vec<String> {
    lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.files.recent_urls.clone()).unwrap_or_default()
}

/// 받기 전에 원문 주소로 고치고 기록에 남긴다(원본 `ImportUrl` 앞부분).
fn remember(url: &str, cx: &mut App) -> String {
    let raw = md_studio_export::article::raw_url(url);
    if recent_urls(cx).first() != Some(&raw) {
        let r = raw.clone();
        lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| {
            md_studio_files::recent::push_url(&mut p.files.recent_urls, &r);
        });
    }
    raw
}

impl UrlForm {
    fn clear_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let weak = cx.entity().downgrade();
        lumi_shell::confirm::open_destructive(
            "HelpOpenUrl",
            window,
            cx,
            |alert, _, _| alert.title(t!("export.url.title")).description(t!("export.url.clear_confirm")),
            || t!("export.url.clear").into(),
            move |_, cx| {
                lumi_shell::update_app_prefs::<crate::Prefs>(cx, |p| p.files.recent_urls.clear());
                let _ = weak.update(cx, |v, cx| {
                    v.history.clear();
                    cx.notify();
                });
            },
        );
    }
}

impl Render for UrlForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let typed = self.url.read(cx).value().to_string();
        let shown: Vec<String> =
            md_studio_files::recent::filter_urls(&self.history, &typed).into_iter().filter(|u| *u != typed.trim()).map(str::to_string).collect();
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        v_flex()
            .gap(dialog_kit::row_gap(cx))
            .child(dialog_kit::field_row(t!("export.url.label"), LabelWidth::Short, Input::new(&self.url).small(), cx))
            .when(!self.history.is_empty(), |d| {
                d.child(
                    v_flex()
                        .id("md-url-history")
                        .max_h(px(180.0))
                        .overflow_y_scrollbar()
                        .border_1()
                        .border_color(border)
                        .children(shown.into_iter().enumerate().map(|(i, u)| {
                            let input = self.url.clone();
                            let label = md_studio_files::recent::elide_middle(&u, 90);
                            div()
                                .id(("md-url-recent", i))
                                .px_2()
                                .py_0p5()
                                .cursor_pointer()
                                .hover(|s| s.bg(cx.theme().list_hover))
                                .child(label)
                                .on_click(move |_, window, cx| {
                                    let u = u.clone();
                                    input.update(cx, |s, cx| {
                                        s.set_value(u, window, cx);
                                        s.focus(window, cx);
                                    });
                                })
                        }))
                        .child(h_flex().justify_end().px_1().py_0p5().text_color(muted).child(
                            lumi_shell::chrome::chip("md-url-clear").label(t!("export.url.clear")).build(cx).on_click(cx.listener(|v, _, window, cx| v.clear_history(window, cx))),
                        )),
                )
            })
            .child(dialog_kit::hint_text(t!("export.url.hint"), cx))
            .child(
                div().debug_selector(|| "md-url-images".into()).child(gpui_kit::component::checkbox::Checkbox::new("md-url-images")
                    .small()
                    .label(t!("mdp15.url.images"))
                    .tooltip(t!("mdp15.url.images_hint"))
                    .checked(self.with_images)
                    .on_click(cx.listener(|v, on: &bool, _, cx| {
                        v.with_images = *on;
                        cx.notify();
                    }))),
            )
            .when_some(self.error.clone(), |d, e| d.child(dialog_kit::error_text(e, cx)))
    }
}

pub(super) fn open_dialog(window: &mut Window, cx: &mut App) {
    // 클립보드의 주소 한 줄이 처음 값(원본: 지난번 주소보다 앞선다), 없으면 빈 칸 — 목록에서 미리 고르지 않는다
    let first_value = cx.read_from_clipboard().and_then(|c| c.text()).and_then(|t| md_studio_export::article::clipboard_url(&t)).unwrap_or_default();
    let url = cx.new(|cx| InputState::new(window, cx).placeholder("https://").default_value(first_value));
    let history = recent_urls(cx);
    let view = cx.new(|cx| {
        let sub = cx.subscribe(&url, |_: &mut UrlForm, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        });
        let with_images = lumi_shell::app_prefs::<crate::Prefs>(cx).is_some_and(|p| p.files.url_include_images);
        UrlForm { url: url.clone(), error: None, history, with_images, _sub: sub }
    });
    #[cfg(test)]
    URL_FORM.with(|f| *f.borrow_mut() = Some(view.downgrade()));
    let first = url.read(cx).focus_handle(cx).clone();
    let weak = view.downgrade();
    let form = dialog_kit::form_dialog("HelpOpenUrl", || t!("export.url.title").into())
        .width(DialogWidth::M)
        .initial_focus(first)
        .on_submit(move |window, cx| {
            let Some(v) = weak.upgrade() else { return true };
            let typed = v.read(cx).url.read(cx).value().trim().to_string();
            if md_studio_export::article::allowed_hosts(&typed).is_empty() {
                v.update(cx, |v, cx| {
                    v.error = Some(t!("export.url.bad"));
                    cx.notify();
                });
                return false;
            }
            let raw = remember(&typed, cx);
            let hosts = md_studio_export::article::allowed_hosts(&raw);
            if hosts.is_empty() {
                v.update(cx, |v, cx| {
                    v.error = Some(t!("export.url.bad"));
                    cx.notify();
                });
                return false;
            }
            // 다음에 창을 열 때 같은 상태로 — [열기]를 눌렀을 때만 기억한다(원본 OpenUrlDocument)
            let with_images = v.read(cx).with_images;
            lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| p.files.url_include_images = with_images);
            start_fetch(raw, hosts, with_images, window, cx);
            true
        });
    let submit = form.submitter();
    form.open(window, cx, move |d, _, cx| {
        d.child(
            v_flex().gap(dialog_kit::row_gap(cx)).child(view.clone()).child(
                dialog_kit::button_row(cx)
                    .ok(submit.button("md-url-ok", t!("common.ok")))
                    .cancel(dialog_kit::cancel_button("md-url-cancel")),
            ),
        )
    });
}

#[cfg(test)]
thread_local! {
    static URL_FORM: std::cell::RefCell<Option<WeakEntity<UrlForm>>> = const { std::cell::RefCell::new(None) };
}

/// 마지막으로 연 「URL 에서 열기」 창의 「그림도 내려받기」 값(UI 시험).
#[cfg(test)]
pub(crate) fn url_form_images_for_test(cx: &App) -> Option<bool> {
    URL_FORM.with(|f| f.borrow().as_ref().and_then(|w| w.upgrade()).map(|v| v.read(cx).with_images))
}

/// 받은 응답.
struct Fetched {
    body: Vec<u8>,
    content_type: Option<String>,
    final_url: String,
}

/// 블로킹 받기(전용 스레드의 tokio 런타임).
fn fetch_blocking(url: String, hosts: Vec<String>) -> Result<Fetched, String> {
    // 클립보드·MCP 가 준 주소일 수 있다 — IP 를 그대로 적었어도 공개 주소만(머리말, docs/93 M4)
    let guard = lumi_rest::NetGuard::parse_public(&hosts).map_err(|e| e.to_string())?;
    let client = lumi_rest::RestClient::new(
        guard,
        &lumi_rest::ClientOptions { user_agent: concat!("MDStudio/", env!("CARGO_PKG_VERSION")).into(), ..lumi_rest::ClientOptions::default() },
    )
    .map_err(|e| e.to_string())?;
    let parsed = lumi_rest::Url::parse(&url).map_err(|e| e.to_string())?;
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    let resp = rt
        .block_on(client.send(lumi_rest::Request {
            method: "GET".into(),
            url: parsed,
            headers: vec![("accept".into(), "text/html,text/markdown,text/plain;q=0.9,*/*;q=0.5".into())],
            body: None,
            timeout: Some(std::time::Duration::from_secs(30)),
            max_bytes: MAX_BYTES,
        }))
        .map_err(|e| e.to_string())?;
    if !(200..300).contains(&resp.status) {
        return Err(t!("export.url.status", status = resp.status as i64));
    }
    Ok(Fetched { content_type: resp.header("content-type").map(str::to_string), final_url: resp.url.to_string(), body: resp.body })
}

/// 받은 것 → (제목, 마크다운).
fn to_markdown(f: &Fetched) -> Result<(String, String), String> {
    let ct = f.content_type.as_deref().unwrap_or("").to_ascii_lowercase();
    let text = md_studio_export::article::decode(&f.body, f.content_type.as_deref());
    let is_md = ct.starts_with("text/markdown") || ct.starts_with("text/plain") || [".md", ".markdown", ".txt"].iter().any(|e| f.final_url.to_ascii_lowercase().split(['?', '#']).next().unwrap_or("").ends_with(e));
    if is_md {
        return Ok((url_file_title(&f.final_url), md_studio_document::normalize_to_lf(&text)));
    }
    match md_studio_export::contained(|| md_studio_export::article::extract(&text, &f.final_url))? {
        Some(a) => Ok((a.title, a.markdown)),
        None => Err(t!("export.url.no_article")),
    }
}

fn start_fetch(url: String, hosts: Vec<String>, with_images: bool, window: &mut Window, cx: &mut App) {
    window.push_notification(Notification::info(t!("export.url.loading", url = url.clone())), cx);
    let task = cx.background_spawn(async move {
        let handle = std::thread::spawn(move || fetch_blocking(url, hosts).and_then(|f| to_markdown(&f)));
        handle.join().unwrap_or_else(|_| Err("panic".into()))
    });
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            let _ = cx.update(|window, cx| match result {
                Ok((title, md)) => {
                    new_document(&title, &md, window, cx);
                    if with_images {
                        save_then_download_images(&md, window, cx);
                    }
                }
                Err(e) => window.push_notification(Notification::error(t!("export.url.failed", message = e)), cx),
            });
        })
        .detach();
}

/// MCP `open_url`(묶음 L): 주소 검사 → 받기 → 새 문서. 끝나면 `done`(제목 또는 오류).
pub(crate) fn fetch_to_document(url: String, window: &mut Window, cx: &mut App, done: Box<dyn FnOnce(Result<String, String>, &mut App)>) {
    if md_studio_export::article::allowed_hosts(&url).is_empty() {
        done(Err(t!("export.url.bad")), cx);
        return;
    }
    let url = remember(&url, cx);
    let hosts = md_studio_export::article::allowed_hosts(&url);
    let task = cx.background_spawn(async move {
        let handle = std::thread::spawn(move || fetch_blocking(url, hosts).and_then(|f| to_markdown(&f)));
        handle.join().unwrap_or_else(|_| Err("panic".into()))
    });
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            let _ = cx.update(|window, cx| match result {
                Ok((title, md)) => {
                    new_document(&title, &md, window, cx);
                    done(Ok(title), cx);
                }
                Err(e) => done(Err(e), cx),
            });
        })
        .detach();
}

/// 「그림도 내려받기」(원본 `OpenWebWithImages`): 웹 그림이 있으면 저장 위치를 먼저 묻고(그림 둘 자리) 저장한 뒤 문서 옆
/// `<문서>.assets/`에 받는다(삽입 > 웹 그림 내려받기와 같은 길). 그림이 없으면 묻지 않고 그대로 둔다. 저장을 취소하면 그림 없이 둔다.
pub(crate) fn save_then_download_images(md: &str, window: &mut Window, cx: &mut App) {
    if md_studio_insert::webimages::list_remote(md).is_empty() {
        window.push_notification(Notification::info(t!("mdp15.url.no_images")), cx);
        return;
    }
    let Some(area) = AreaHandle::get(cx) else { return };
    area.update(cx, |a, cx| {
        a.save_active_then(
            true,
            |ok, window, cx| {
                if ok {
                    window.dispatch_action(Box::new(crate::insert::DownloadWebImages), cx);
                } else {
                    window.push_notification(Notification::info(t!("mdp15.url.images_skipped")), cx);
                }
            },
            window,
            cx,
        )
    });
}

/// 새 탭을 열어 글을 넣는다(저장하지 않은 문서, 제목은 기사 제목).
pub(crate) fn new_document(title: &str, md: &str, window: &mut Window, cx: &mut App) {
    let Some(area) = AreaHandle::get(cx) else { return };
    area.update(cx, |a, cx| a.add_new(window, cx));
    let Some(tab) = area.read(cx).active_tab() else { return };
    let name = sanitize_name(title);
    let md = md.to_string();
    tab.update(cx, |t, cx| {
        if !name.is_empty() {
            t.document_mut().set_suggested_name(format!("{name}.md"));
        }
        t.editor().clone().update(cx, |e, cx| e.set_value(md, window, cx));
        cx.notify();
    });
}

/// 받은 마크다운 파일 URL → 문서 이름: 마지막 경로 조각의 `%XX`를 풀고(`My%20Notes.md` → `My Notes`, 2026-11-25 사용자 보고
/// "웹에서 불러온 문서명에 %20 이 그대로") 마크다운·텍스트 확장자를 뗀다(뒤에서 `.md`를 다시 붙여 `x.md.md`가 되던 것).
fn url_file_title(url: &str) -> String {
    let last = url.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("");
    let name = md_studio_insert::links::percent_decode(last);
    let lower = name.to_ascii_lowercase();
    match [".markdown", ".md", ".txt"].iter().find(|e| lower.ends_with(*e)) {
        Some(e) if name.len() > e.len() => name[..name.len() - e.len()].to_string(),
        _ => name,
    }
}

/// 파일 이름으로 못 쓰는 글자를 뺀다(60자까지).
fn sanitize_name(title: &str) -> String {
    let s: String = title.chars().filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control()).take(60).collect();
    s.trim().trim_end_matches('.').to_string()
}

#[cfg(test)]
mod url_title_tests {
    use super::url_file_title;

    #[test]
    fn decodes_percent_escapes_and_drops_the_extension() {
        assert_eq!(url_file_title("https://x.org/docs/My%20Notes.md"), "My Notes");
        assert_eq!(url_file_title("https://x.org/%ED%95%9C%EA%B8%80%20%EB%AC%B8%EC%84%9C.markdown?raw=1#top"), "한글 문서");
        assert_eq!(url_file_title("https://x.org/a/README.MD"), "README");
        assert_eq!(url_file_title("https://x.org/notes.txt"), "notes");
        assert_eq!(url_file_title("https://x.org/plain"), "plain");
        assert_eq!(url_file_title("https://x.org/100%25.md"), "100%");
        assert_eq!(url_file_title("https://x.org/.md"), ".md");
    }
}
