//! 링크 따라가기: 소스 편집기에서 Ctrl+클릭(또는 이동 > 링크 따라가기)으로 위키링크·상대 링크·`#앵커`·바깥 주소를 연다.
//! 원본 `LumiMD.LinkScan`(캐럿의 링크)·`LumiMD.LinkResolve`(대상 찾기 — 규칙은 `md_studio_nav::resolve`).
//!
//! - Ctrl 을 누른 채 링크 위에 올리면 링크 전체에 밑줄(포크 편집기의 정의 공급자), 누르면 따라간다.
//! - 위키·`.md` 링크: 문서 옆 → 탐색기 뿌리 상대 → 뿌리 아래 이름 뒤지기(느린 것은 바깥 스레드). 찾으면 탭으로 열고
//!   `#제목`·`#^블록` 이 있으면 그 줄로. 못 찾으면 「만들까요?」(문서 옆에 `# 이름` 한 줄로 만든 뒤 연다).
//! - `#앵커`·`[[#절]]` 은 지금 문서 안 그 제목 줄로. 바깥 주소(`https:` 등)는 브라우저로.
//! - 문서가 아닌 로컬 파일(그림 등)은 문서 폴더·뿌리 아래일 때만 OS 기본 앱으로 연다(`safe_open` — 실행 파일은 폴더에서 보이기만).

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::ButtonVariant;
use gpui_kit::component::input::{DefinitionProvider, EditorState, Rope};
use gpui_kit::component::notification::Notification;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::choice::{Choice, open_choice};
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_nav::resolve::{self, Clicked};

use crate::area::AreaHandle;

/// 정의 주소 스킴(편집기 → 앱의 `show_document` 가 받는다).
const SCHEME: &str = "lumi-md";

gpui_kit::actions!(md_nav_links, [FollowLink]);

/// 소스 편집기에 링크 공급자를 단다(다른 공급자가 있으면 두고 손대지 않는다).
pub(crate) fn attach(editor: &Entity<EditorState>, cx: &mut App) {
    editor.update(cx, |s, _| {
        let lsp = s.lsp_mut();
        if lsp.definition_provider.is_none() {
            lsp.definition_provider = Some(Rc::new(MdLinks));
        }
        if lsp.show_document.is_none() {
            lsp.show_document = Some(Rc::new(|params: &lsp_types::ShowDocumentParams, window: &mut Window, cx: &mut App| {
                let Some(clicked) = decode(params.uri.as_str()) else { return false };
                // 편집기 갱신 중이라 탭 영역을 바로 빌리지 않는다
                window.defer(cx, move |window, cx| follow(clicked, window, cx));
                true
            }));
        }
    });
}

fn pct(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn encode(c: &Clicked) -> String {
    let (k, v) = match c {
        Clicked::Doc { target, wiki: true } => ("wiki", target.as_str()),
        Clicked::Doc { target, wiki: false } => ("doc", target.as_str()),
        Clicked::Url(u) => ("url", u.as_str()),
        Clicked::Anchor(a) => ("anchor", a.as_str()),
        Clicked::File(f) => ("file", f.as_str()),
    };
    format!("{SCHEME}://link/{k}?{}", pct(v))
}

fn decode(uri: &str) -> Option<Clicked> {
    let rest = uri.strip_prefix(&format!("{SCHEME}://link/"))?;
    let (k, v) = rest.split_once('?').unwrap_or((rest, ""));
    let v = md_studio_insert::links::percent_decode(v);
    Some(match k {
        "wiki" => Clicked::Doc { target: v, wiki: true },
        "doc" => Clicked::Doc { target: v, wiki: false },
        "url" => Clicked::Url(v),
        "anchor" => Clicked::Anchor(v),
        "file" => Clicked::File(v),
        _ => return None,
    })
}

fn position(rope: &Rope, offset: usize) -> lsp_types::Position {
    use gpui_kit::component::input::RopeExt as _;
    rope.offset_to_position(offset)
}

struct MdLinks;

impl DefinitionProvider for MdLinks {
    fn definitions(&self, text: &Rope, offset: usize, _: &mut Window, _: &mut App) -> Task<anyhow::Result<Vec<lsp_types::LocationLink>>> {
        let s = text.to_string();
        let (Some(clicked), Some(range)) = (resolve::link_at(&s, offset), resolve::link_range_at(&s, offset)) else {
            return Task::ready(Ok(Vec::new()));
        };
        let origin = lsp_types::Range { start: position(text, range.start), end: position(text, range.end) };
        let Ok(uri) = encode(&clicked).parse() else { return Task::ready(Ok(Vec::new())) };
        Task::ready(Ok(vec![lsp_types::LocationLink { origin_selection_range: Some(origin), target_uri: uri, target_range: origin, target_selection_range: origin }]))
    }
}

fn note(window: &mut Window, cx: &mut App, msg: String) {
    window.push_notification(Notification::info(msg), cx);
}

/// 지금 문서 폴더와 탐색기 뿌리(관문 `safe_open` 과 같은 규칙).
fn context_for(doc: Option<PathBuf>, cx: &App) -> (Option<PathBuf>, Option<PathBuf>) {
    crate::safe_open::context(doc, cx)
}

/// 캐럿 아래 링크를 따라간다(명령).
fn follow_at_caret(window: &mut Window, cx: &mut App) {
    let Some(editor) = crate::editing::active_editor(cx) else { return };
    let (text, caret) = {
        let e = editor.read(cx);
        (e.value().to_string(), e.cursor())
    };
    match resolve::link_at(&text, caret) {
        Some(c) => follow(c, window, cx),
        None => note(window, cx, t!("nav-link-none")),
    }
}

/// 링크를 따라간다.
pub(crate) fn follow(clicked: Clicked, window: &mut Window, cx: &mut App) {
    follow_in(clicked, None, window, cx);
}

/// 링크를 따라간다 — `doc_dir` 를 주면 그 문서 폴더 기준(묶음 N: 미리보기 안 링크 누르기).
pub(crate) fn follow_in(clicked: Clicked, doc_dir: Option<PathBuf>, window: &mut Window, cx: &mut App) {
    match clicked {
        Clicked::Url(u) => {
            // 바깥 주소는 웹·메일만(스크립트·파일 스킴은 열지 않는다), 따옴표·제어 문자·공백 든 주소도 거절 — 관문 하나(`safe_open::open_url`)
            if !crate::safe_open::open_url(&u, cx) {
                note(window, cx, t!("nav-link-blocked", url = u));
            }
        }
        Clicked::Anchor(a) => goto_anchor(&a, window, cx),
        Clicked::File(f) => {
            let (doc, root) = context_for(doc_dir, cx);
            let Some(base) = doc.as_ref() else { return note(window, cx, t!("nav-link-unsaved")) };
            // 뿌리 있는 이름·UNC·장치 경로는 디스크에 묻지도 않는다(docs/93 H1·H2)
            if md_studio_insert::path_guard::is_rooted(&f) || md_studio_insert::path_guard::is_network_or_device(&f) {
                return note(window, cx, t!("nav-link-outside", name = f));
            }
            // `.`·`..` 를 먼저 풀어 그 경로로 판정한다(`evil.bat/x/..` 는 이름이 없어 판정을 빠져나갔다 — 거절)
            let Some(p) = md_studio_nav::os_open::normalize(&base.join(&f)) else { return note(window, cx, t!("nav-link-outside", name = f)) };
            let allowed = resolve::is_under(&p, base) || root.as_ref().is_some_and(|r| resolve::is_under(&p, r));
            if !allowed {
                return note(window, cx, t!("nav-link-outside", name = f));
            }
            if crate::explorer::is_markdown(&p) {
                // 링크·정션을 거친 문서는 존재 검사 전에 거절(정션이 공유 폴더를 가리키면 그 자체로 SMB 접속)
                if crate::safe_open::touchable(&p, Some(base.as_path()), cx).is_none() {
                    return note(window, cx, t!("nav-link-outside", name = f));
                }
                if !md_studio_files::bundle::doc_exists(&p) {
                    return note(window, cx, t!("nav-link-missing", name = f));
                }
                open_doc(p, String::new(), window, cx);
            } else {
                // 문서가 아닌 파일: 허용 목록 형식만 열고 나머지는 폴더에서 보이기(관문 하나)
                crate::safe_open::open_local(&p, Some(base.clone()), window, cx);
            }
        }
        Clicked::Doc { target, wiki } => {
            let (doc, root) = context_for(doc_dir, cx);
            let fast = resolve::resolve(&target, doc.as_deref(), root.as_deref(), false);
            if fast.file.is_none() && !fast.missing {
                // 이름 없는 `[[#절]]`
                return goto_anchor(&fast.anchor, window, cx);
            }
            if let Some(p) = fast.file {
                return open_doc(p, fast.anchor, window, cx);
            }
            // 느린 이름 뒤지기는 바깥 스레드에서
            let doc_for_create = doc.clone();
            let task = cx.background_spawn(async move { resolve::resolve(&target, doc.as_deref(), root.as_deref(), true) });
            window
                .spawn(cx, async move |cx| {
                    let found = task.await;
                    let _ = cx.update(|window, cx| match found.file {
                        Some(p) => open_doc(p, found.anchor, window, cx),
                        None => offer_create(found.wanted, wiki, doc_for_create.clone(), window, cx),
                    });
                })
                .detach();
        }
    }
}

/// 지금 문서 안 앵커 줄로.
fn goto_anchor(anchor: &str, window: &mut Window, cx: &mut App) {
    let Some(area) = AreaHandle::get(cx) else { return };
    let text = area.read(cx).active_text(cx).unwrap_or_default();
    match resolve::anchor_line(&text, anchor) {
        Some(line) => area.update(cx, |a, cx| a.jump_to_line(line, window, cx)),
        // 블록과 제목을 갈라 알린다(원본 `GoToAnchorInActiveTab`)
        None => match md_studio_nav::blockref::block_anchor(anchor) {
            Some(id) => note(window, cx, t!("nav-link-no_block", id = id.to_string())),
            None => note(window, cx, t!("nav-link-no_anchor", anchor = anchor.to_string())),
        },
    }
}

/// 문서를 탭으로 열고 앵커가 있으면 그 줄로.
fn open_doc(path: PathBuf, anchor: String, window: &mut Window, cx: &mut App) {
    let Some(area) = AreaHandle::get(cx) else { return };
    area.update(cx, |a, cx| a.open_paths(vec![path], window, cx));
    if !anchor.is_empty() {
        goto_anchor(&anchor, window, cx);
    }
}

/// 못 찾은 위키링크: 문서 옆에 새 문서를 만들까 묻는다(원본은 알리기만 — 만들기 제안은 MDStudio 에서 더함).
fn offer_create(name: String, wiki: bool, doc: Option<PathBuf>, window: &mut Window, cx: &mut App) {
    let (doc, _) = context_for(doc, cx);
    let target = doc.as_deref().and_then(|d| resolve::create_path(&name, d));
    let Some(target) = target.filter(|_| wiki) else {
        return note(window, cx, t!("nav-link-missing", name = name));
    };
    let shown = target.display().to_string();
    let n2 = name.clone();
    open_choice(
        "HelpFiles",
        || t!("nav-link-create_title"),
        move || t!("nav-link-create_body", name = n2.clone(), path = shown.clone()),
        None,
        vec![
            Choice::new(
                || t!("common.ok"),
                ButtonVariant::Primary,
                move |window, cx| {
                    if target.exists() {
                        return open_doc(target.clone(), String::new(), window, cx);
                    }
                    let title = name.rsplit(['/', '\\']).next().unwrap_or(&name).to_string();
                    let made = target.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| {
                        // 이미 있으면 덮지 않는다(그 사이에 생겼을 수 있다)
                        std::fs::OpenOptions::new().write(true).create_new(true).open(&target).and_then(|mut f| {
                            use std::io::Write as _;
                            f.write_all(format!("# {title}\n").as_bytes())
                        })
                    });
                    match made {
                        Ok(()) => open_doc(target.clone(), String::new(), window, cx),
                        Err(e) => window.push_notification(Notification::error(t!("nav-link-create_failed", message = e.to_string())), cx),
                    }
                },
            ),
            Choice::cancel(),
        ],
        0,
        window,
        cx,
    );
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.register(ActionSpec::new("go.follow_link", FollowLink).icon(Lucide::ExternalLink).menu("go", 500).enabled_when(crate::menu_ctx::on_link))?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &FollowLink, cx| crate::with_window(cx, follow_at_caret));
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn uri_round_trip() {
        for c in [
            Clicked::Doc { target: "회의 록#안건".into(), wiki: true },
            Clicked::Doc { target: "a b.md".into(), wiki: false },
            Clicked::Url("https://a.com/?q=1&b=2".into()),
            Clicked::Anchor("시작".into()),
            Clicked::File("그림 1.png".into()),
        ] {
            let u = encode(&c);
            assert!(u.parse::<lsp_types::Uri>().is_ok(), "{u}");
            assert_eq!(decode(&u), Some(c));
        }
    }
}
