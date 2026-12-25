//! 설명서 「따라하기」 연습 파일(docs/100 4.1절).
//!
//! - **원본**: 설치 폴더 `resources\tutorials\<편>\<언어>\`(디버그 빌드는 저장소 원본 — `resources::Kind::Tutorials`). 읽기 전용이라
//!   그 자리에서 열지 않는다. 언어 폴더가 없으면 `ko`. 없으면 재설치 안내(내장 대체본 없음).
//! - **사본**: 사용자 문서 폴더 아래 `MDStudio 따라하기\<편>\`(영어 화면은 `MDStudio Tutorials\<편>\` — 폴더 이름은 문구 `tutorial-folder`).
//!   시험·격리 실행은 문서 폴더를 바꿔 끼운다([`documents_root`]: 시험은 하네스 작업 폴더, 실행은 `MDSTUDIO_DOCUMENTS_DIR`).
//! - **이미 사본이 있으면** 묻는다(플러그인 예제 문서 [다시 받기]와 같은 규칙, `ext::plugin_samples`): [예] 처음 상태로 다시 받기(묶음에 든
//!   파일만 덮고 사용자가 더한 파일은 둔다), [아니요] 지금 있는 것을 그대로 열기, [취소]/Esc 아무것도 안 함.
//! - 복사가 끝나면 사본 폴더의 첫 `.md`(이름순)를 연다.
//! - 들어오는 길: 설명서 본문 링크 `mdstudio-tutorial:<편>`(F1 창이 이 스킴만 넘긴다 — `lumi_shell::help_window::register_link_scheme`).
//!   **등록된 편 이름([`TUTORIALS`])만** 받는다. 링크 글을 경로·명령으로 해석하지 않는다(docs/93 — 설명서 글이 파일 시스템·명령을 부르지 못하게).
//!
//! **[해 보기]**(docs/100 4.3절): 단계 줄 끝 링크 `mdstudio-tutorial:<편>/<k>` — 그 편 쪽의 k번째 굵은 메뉴 경로를 실행한다.
//! - 링크는 편 이름과 번호만 담는다(명령 ID 없음). 앱이 **지금 언어의 그 쪽 본문**에서 k번째 메뉴 경로를 읽고, 메뉴 표(명령 표 + 메뉴 이름,
//!   `manual_inventory` 와 같은 길)로 명령 ID 를 푼다 — 근거는 쪽의 메뉴 경로 하나. 따라하기 쪽(`NN-tut-*`)이 아니거나 범위 밖 번호는 무시.
//! - 실행할 수 있는 명령: MCP `run_command` 허용 목록(`mcp_tools_app::mcp_command_allowed` — 앱 밖에 영향이 없는 편집·서식·보기)과
//!   파일을 쓰는 따라하기 명령 [`TRY_WRITERS`](저장·내보내기·그림 넣기)뿐. 쓰는 명령은 지금 문서가 **연습 폴더 안**일 때만 하고 대화상자를
//!   거친다(저장은 [확인]을 묻고, 경로 없는 새 문서의 저장은 저장 창이 연습 폴더에서 열린다). 밖이면 실행하지 않고 알림만.
//!   저장만은 내 템플릿 폴더 안 문서도 묻고 한다(08 편). 창만 여는 [`TRY_DIALOGS`](열기 창·템플릿 창)는 그 편의 연습 파일을 받았을 때만 연다.
//! - 보여 주기: 주 창을 앞으로 가져와 실행하고, 실행한 메뉴 경로를 알림으로 보인다(메뉴 막대를 펼쳐 강조하지 않는 까닭은 docs/100 11절).

use std::path::{Path, PathBuf};

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::msgbox::{self, Buttons, MsgKind};

/// 설명서 링크 스킴(`[연습 파일 열기](mdstudio-tutorial:05-tut-report)`).
pub(crate) const SCHEME: &str = "mdstudio-tutorial:";

/// 연습 파일이 있는 편(설명서 쪽 파일 이름에서 `.md` 를 뗀 것). 이 목록 밖의 이름은 링크로 와도 무시한다.
/// 04-tut-first 는 빈 문서에서 시작하므로 연습 파일이 없다. 07-tut-import 는 가져올 한글·Word 문서뿐이라 열 `.md` 가 없다([`show`]).
/// 45-tut-agents(AI 에이전트(Claude·Codex·Gemini CLI)로 MDStudio 조작하기 — 2026-11-20 45-tut-claude 에서 이름 바꿈)는 「AI와 확장」 부에 둔다(04~09 「따라하기」 부가 차서 — docs/100 11.3절).
pub(crate) const TUTORIALS: &[&str] = &["05-tut-report", "06-tut-export", "07-tut-import", "08-tut-template", "09-tut-recover", "45-tut-agents"];

/// 링크 글(스킴 뒤)이 등록된 편이면 그 이름.
pub(crate) fn known(name: &str) -> Option<&'static str> {
    TUTORIALS.iter().copied().find(|t| *t == name)
}

/// 원본 폴더(언어 폴더까지): `resources\tutorials\<편>\<언어>`(없으면 `ko`).
pub(crate) fn source_dir(id: &str, lang: &str) -> Option<PathBuf> {
    let root = crate::resources::dir(crate::resources::Kind::Tutorials)?.join(id);
    md_studio_files::templates::lang_dir(&root, lang)
}

/// 사본을 둘 문서 폴더. 시험은 하네스 작업 폴더(실제 문서 폴더를 건드리지 않는다), 실행은 `MDSTUDIO_DOCUMENTS_DIR`(격리 실행·화면 확인용)
/// → OS 의 문서 폴더.
pub(crate) fn documents_root() -> Option<PathBuf> {
    #[cfg(test)]
    {
        crate::ui_tests::thread_data_dir().and_then(|d| d.parent().map(|p| p.join("work")))
    }
    #[cfg(not(test))]
    {
        match std::env::var_os("MDSTUDIO_DOCUMENTS_DIR") {
            Some(v) if !v.is_empty() => Some(PathBuf::from(v)),
            _ => dirs::document_dir(),
        }
    }
}

/// 사본 폴더: `<문서 폴더>\<tutorial-folder 문구>\<편>`.
pub(crate) fn dest_dir(docs: &Path, id: &str) -> PathBuf {
    docs.join(t!("tutorial.folder")).join(id)
}

/// 폴더 바로 아래 첫 `.md`(이름순) — 연습의 시작 문서.
pub(crate) fn first_doc(dir: &Path) -> Option<PathBuf> {
    let mut docs: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "md")).collect();
    docs.sort();
    docs.into_iter().next()
}

/// 설명서 링크(`mdstudio-tutorial:` 뒤 글)로 들어온다. 등록된 편이 아니면 아무것도 하지 않는다. 주 창을 앞으로 가져와 연다.
/// `<편>/<k>` 꼴은 [해 보기]([`try_from_link`]).
pub(crate) fn open_from_link(name: &str, cx: &mut App) {
    if name.contains('/') {
        try_from_link(name, cx);
        return;
    }
    let Some(id) = known(name) else {
        log::warn!("tutorial link ignored: not a registered tutorial ({name:?})");
        return;
    };
    crate::with_window(cx, move |window, cx| {
        window.activate_window();
        open(id, window, cx);
    });
}

/// [연습 파일 열기]: 사본이 없으면 복사해 열고, 있으면 다시 받을지 묻는다.
pub(crate) fn open(id: &'static str, window: &mut Window, cx: &mut App) {
    let lang = lumi_i18n::global().locale();
    let Some(src) = source_dir(id, &lang) else {
        crate::resources::report_missing("resources\\tutorials");
        msgbox::quick::show_warning(t!("tutorial.title"), t!("tutorial.missing"), window, cx);
        return;
    };
    let Some(docs) = documents_root() else {
        msgbox::quick::show_warning(t!("tutorial.title"), t!("tutorial.no_documents"), window, cx);
        return;
    };
    let dest = dest_dir(&docs, id);
    if !dest.is_dir() {
        copy_and_open(&src, &dest, window, cx);
        return;
    }
    msgbox::quick::ask_message(
        MsgKind::Question,
        t!("tutorial.title"),
        t!("tutorial.exists", path = dest.display().to_string()),
        Buttons::YesNoCancel,
        move |id, window, cx| match id {
            msgbox::YES => copy_and_open(&src, &dest, window, cx),
            msgbox::NO => show(&dest, window, cx),
            _ => {}
        },
        window,
        cx,
    );
}

fn copy_and_open(src: &Path, dest: &Path, window: &mut Window, cx: &mut App) {
    match md_studio_scripts::samples::copy_tree(src, dest) {
        Ok(_) => show(dest, window, cx),
        Err(e) => msgbox::quick::show_error(t!("tutorial.title"), t!("tutorial.copy_failed", error = e.to_string()), window, cx),
    }
}

/// 사본 폴더의 시작 문서를 연다. 열 `.md` 가 없는 편(07 — 가져올 문서뿐)은 복사한 폴더를 알림으로 알린다(열기 창에서 그 폴더로 간다).
fn show(dest: &Path, window: &mut Window, cx: &mut App) {
    let Some(doc) = first_doc(dest) else {
        window.push_notification(Notification::info(t!("tutorial.copied", path = dest.display().to_string())), cx);
        return;
    };
    if let Some(area) = crate::area::AreaHandle::get(cx) {
        area.update(cx, |a, cx| a.open_paths(vec![doc], window, cx));
    }
}

// ───────────────────────────── [해 보기] ─────────────────────────────

/// [해 보기]가 실행할 수 있는 파일 쓰는 명령(MCP 허용 목록 밖). 연습 폴더 안 문서에서만, 대화상자를 거쳐 실행한다.
/// 저장(`file.save`)만은 내 템플릿 폴더 안 문서도 된다(08 편 — 템플릿을 편집기에서 고쳐 저장한다, 저장 전에 묻는다).
pub(crate) const TRY_WRITERS: &[&str] = &["file.save", "file.export", "insert.image"];

/// [해 보기]가 실행할 수 있는 「창만 여는」 명령(MCP 허용 목록 밖): 열기 창(07 — 가져오기), 템플릿 창(08). 명령 자체는 아무것도 쓰지
/// 않고, 쓰는 일(가져온 문서를 원본 옆 `.md` 로, 내 템플릿 파일)은 사용자가 그 창에서 파일·항목을 고르고 확인해야 일어난다 — 대상이
/// 지금 문서가 아니므로 연습 폴더 안 문서 조건 대신 **그 편의 연습 파일을 받았을 때만**(`<연습 폴더>\<편>` 이 있을 때) 연다.
/// 설정 창(`app.settings`, 45 — MCP 켜기·연결 설정 복사)도 같다: 창을 열 뿐이고 바꾸는 일은 사용자가 그 창에서 고르고 [확인]한다.
pub(crate) const TRY_DIALOGS: &[&str] = &["file.open", "file.new_from_template", "app.settings"];

/// 따라하기 쪽인가(`NN-tut-…md` — 「따라하기」 부의 04~09 와, 다른 부에 놓인 따라하기 45-tut-agents).
pub(crate) fn is_tutorial_page(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() > 7 && b[0].is_ascii_digit() && b[1].is_ascii_digit() && name[2..].starts_with("-tut-") && name.ends_with(".md")
}

/// 인라인 코드(`` `…` ``)를 지운 줄(닫히지 않은 백틱은 그대로).
fn strip_code(raw: &str) -> String {
    let mut out = String::new();
    let mut rest = raw;
    while let Some(i) = rest.find('`') {
        let run = rest[i..].bytes().take_while(|&c| c == b'`').count();
        let fence = &rest[i..i + run];
        match rest[i + run..].find(fence) {
            Some(j) => {
                out.push_str(&rest[..i]);
                rest = &rest[i + run + j + run..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// 쪽 본문의 굵은 메뉴 경로(`**서식 > 표...**` 의 `서식 > 표...`), 차례대로. 코드 울타리·인라인 코드 안은 뺀다
/// (설명서 메뉴 경로 시험 `ui_tests::manual_text::path_refs` 와 같은 규칙 — 시험이 둘을 맞대 본다).
pub(crate) fn menu_paths(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut fence: Option<&str> = None;
    for raw in text.lines() {
        let t = raw.trim_start();
        let mark = if t.starts_with("```") {
            Some("```")
        } else if t.starts_with("~~~") {
            Some("~~~")
        } else {
            None
        };
        match (fence, mark) {
            (None, Some(m)) => {
                fence = Some(m);
                continue;
            }
            (Some(open), Some(m)) if open == m => {
                fence = None;
                continue;
            }
            (Some(_), _) => continue,
            _ => {}
        }
        let clean = strip_code(raw);
        let mut rest = raw;
        while let Some(a) = rest.find("**") {
            let after = &rest[a + 2..];
            let Some(b) = after.find("**") else { break };
            let s = &after[..b];
            if s.contains(" > ") && !s.contains('`') && clean.contains(&format!("**{s}**")) {
                out.push(s.to_string());
            }
            rest = &after[b + 2..];
        }
    }
    out
}

/// 메뉴 경로를 비교용으로 다듬는다(조각마다 접근 키 `&`, 끝 `...`·`…`·`▸`).
pub(crate) fn norm_menu_path(p: &str) -> String {
    p.split(" > ")
        .map(|s| {
            let mut s = s.replace('&', "");
            loop {
                let t = s.trim().trim_end_matches('▸').trim_end_matches("...").trim_end_matches('…').trim().to_string();
                if t == s {
                    return s;
                }
                s = t;
            }
        })
        .collect::<Vec<_>>()
        .join(" > ")
}

/// 풀린 [해 보기] 한 단계.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TryStep {
    /// 편(쪽 이름에서 `.md` 뗀 것).
    pub page: String,
    /// 쪽에 적힌 메뉴 경로 그대로(알림에 보인다).
    pub path: String,
    pub id: String,
}

/// [해 보기]로 실행할 수 있는 명령인가: MCP 허용 목록(앱 밖에 영향 없음) 또는 [`TRY_WRITERS`]·[`TRY_DIALOGS`].
pub(crate) fn try_allowed(id: &str) -> bool {
    crate::ext::mcp_tools_app::mcp_command_allowed(id) || TRY_WRITERS.contains(&id) || TRY_DIALOGS.contains(&id)
}

/// 링크 글 `<편>/<k>` → 그 쪽의 k번째 메뉴 경로와 명령. `pages` 는 지금 언어의 설명서 쪽, `command` 는 메뉴 경로 → 명령 ID.
/// 오류 글은 로그용(영어).
pub(crate) fn resolve_try(rest: &str, pages: &[(&str, &str)], command: impl Fn(&str) -> Option<String>) -> Result<TryStep, String> {
    let (page, num) = rest.split_once('/').ok_or("no step number")?;
    if page.is_empty() || !page.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-') {
        return Err("bad tutorial name".into());
    }
    let k: usize = num.parse().map_err(|_| "bad step number")?;
    if k == 0 || num.len() > 3 || k.to_string() != num {
        return Err("bad step number".into());
    }
    let name = format!("{page}.md");
    if !is_tutorial_page(&name) {
        return Err("not a tutorial page".into());
    }
    let text = pages.iter().find(|(n, _)| *n == name).map(|(_, t)| *t).ok_or("no such tutorial page")?;
    let path = menu_paths(text).into_iter().nth(k - 1).ok_or("step number out of range")?;
    let id = command(&path).ok_or_else(|| format!("menu path not found: {path}"))?;
    if !try_allowed(&id) {
        return Err(format!("command not runnable from a tutorial: {id}"));
    }
    Ok(TryStep { page: page.to_string(), path, id })
}

/// 지금 메뉴(명령 표 + 지금 언어의 메뉴 이름)에서 메뉴 경로 → 명령 ID(`--dump-ui` 인벤토리와 같은 길).
fn command_for(path: &str, cx: &App) -> Option<String> {
    let reg = cx.try_global::<lumi_shell::ActionRegistry>()?;
    let tr = lumi_i18n::global();
    let inv = crate::manual_inventory::build(reg, tr, &tr.locale(), &[], &serde_json::Value::Null);
    let want = norm_menu_path(path);
    inv.menus.into_iter().find(|m| norm_menu_path(&format!("{} > {}", m.menu, m.caption)) == want).map(|m| m.id)
}

/// 연습 폴더 뿌리: `<문서 폴더>\<tutorial-folder 문구>`.
pub(crate) fn practice_root() -> Option<PathBuf> {
    documents_root().map(|d| d.join(t!("tutorial.folder")))
}

/// `path` 가 `root` 안인가(둘 다 실제 경로로 풀어 비교 — 없으면 아니다).
fn inside(path: &Path, root: &Path) -> bool {
    match (std::fs::canonicalize(path), std::fs::canonicalize(root)) {
        (Ok(p), Ok(r)) => p.starts_with(&r) && p != r,
        _ => false,
    }
}

/// 경로 없는 새 문서를 [해 보기]로 저장할 때 저장 창이 열릴 폴더(한 번 쓰고 지운다 — `area` 저장 창).
#[derive(Default)]
struct NextSaveDir(Option<PathBuf>);
impl Global for NextSaveDir {}

/// 저장 창 시작 폴더 힌트를 꺼낸다(없으면 `None`).
pub(crate) fn take_save_dir(cx: &mut App) -> Option<PathBuf> {
    if cx.has_global::<NextSaveDir>() { cx.global_mut::<NextSaveDir>().0.take() } else { None }
}

/// [해 보기] 링크(`<편>/<k>`): 풀리지 않으면 아무것도 하지 않는다. 주 창을 앞으로 가져와 실행한다.
pub(crate) fn try_from_link(rest: &str, cx: &mut App) {
    let step = match resolve_try(rest, crate::ext::help::pages(), |p| command_for(p, cx)) {
        Ok(s) => s,
        Err(e) => {
            log::warn!("tutorial try-it link ignored: {e} ({rest:?})");
            return;
        }
    };
    crate::with_window(cx, move |window, cx| {
        window.activate_window();
        run_step(step, window, cx);
    });
}

fn run_step(step: TryStep, window: &mut Window, cx: &mut App) {
    // 지난 [해 보기]가 남긴 저장 창 힌트는 버린다(이번 단계가 다시 정한다)
    take_save_dir(cx);
    let Some(reg) = cx.try_global::<lumi_shell::ActionRegistry>() else { return };
    let Some(spec) = reg.get(&step.id) else {
        log::warn!("tutorial try-it: unknown command {}", step.id);
        return;
    };
    let action = spec.action().boxed_clone();
    if !spec.is_enabled(cx) {
        window.push_notification(Notification::warning(t!("tutorial.try.disabled", path = shown_path(&step.path))), cx);
        return;
    }
    if TRY_DIALOGS.contains(&step.id.as_str()) {
        // 창만 여는 명령: 그 편의 연습 파일을 받았을 때만(쓰는 일은 사용자가 그 창에서 고르고 확인한다)
        if !practice_root().is_some_and(|r| r.join(&step.page).is_dir()) {
            window.push_notification(Notification::warning(t!("tutorial.try.no_practice", path = shown_path(&step.path))), cx);
            return;
        }
    } else if TRY_WRITERS.contains(&step.id.as_str()) {
        let tab = crate::area::AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab());
        let path = tab.as_ref().and_then(|t| t.read(cx).path().map(Path::to_path_buf));
        let root = practice_root();
        // 내 템플릿 폴더 안 문서의 저장(08 편): 연습 폴더 안과 같이 묻고 저장한다
        let template_dir = crate::manage::template_manager::user_dir(md_studio_manage::templates::Kind::Document, cx);
        if step.id == "file.save"
            && let (Some(p), Some(dir)) = (&path, &template_dir)
            && inside(p, dir)
        {
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            ask_then_dispatch(step.path.clone(), action, t!("tutorial.try.save_template", name = name), window, cx);
            return;
        }
        match (&tab, path, &root) {
            // 경로 없는 새 문서의 저장(04 편): 저장 창이 그 편의 연습 폴더에서 열린다 — 어디에 둘지는 사용자가 저장 창에서 정한다
            (Some(_), None, Some(root)) if step.id == "file.save" => {
                let dir = root.join(&step.page);
                if std::fs::create_dir_all(&dir).is_ok() {
                    cx.set_global(NextSaveDir(Some(dir)));
                }
            }
            (Some(_), Some(p), Some(root)) if inside(&p, root) => {
                // 저장은 대화상자 없이 쓰므로 한 번 묻는다(MCP save_document 처럼). 내보내기·그림 넣기는 제 창을 거친다
                if step.id == "file.save" {
                    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    ask_then_dispatch(step.path.clone(), action, t!("tutorial.try.save", name = name), window, cx);
                    return;
                }
            }
            _ => {
                let folder = root.map(|r| r.display().to_string()).unwrap_or_default();
                window.push_notification(Notification::warning(t!("tutorial.try.outside", path = shown_path(&step.path), folder = folder)), cx);
                return;
            }
        }
    }
    dispatch(&step.path, action, window, cx);
}

/// 대화상자 없이 쓰는 명령(저장)은 [확인]/[취소]로 한 번 묻고 실행한다(MCP `save_document` 의 확인과 같은 자리).
fn ask_then_dispatch(path: String, action: Box<dyn Action>, question: String, window: &mut Window, cx: &mut App) {
    msgbox::quick::ask_message(
        MsgKind::Question,
        t!("tutorial.try.title"),
        question,
        Buttons::OkCancel,
        move |id, window, cx| {
            if id == msgbox::OK {
                dispatch(&path, action.boxed_clone(), window, cx);
            }
        },
        window,
        cx,
    );
}

/// 메뉴에서 고른 것과 같이 실행하고 메뉴 경로를 알린다.
fn dispatch(path: &str, action: Box<dyn Action>, window: &mut Window, cx: &mut App) {
    window.dispatch_action(action, cx);
    window.push_notification(Notification::info(t!("tutorial.try.done", path = shown_path(path))), cx);
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    /// 등록된 편마다 ko·en 원본이 있고, 언어 폴더마다 시작 문서(첫 `.md`)가 있다(07 은 가져올 `.hwpx`·`.docx` 만 — 열 문서가 없다).
    /// 원본 폴더에 등록 안 된 편이 남지 않는다.
    #[test]
    fn every_registered_tutorial_has_practice_files_in_both_languages() {
        let root = crate::resources::Kind::Tutorials.source();
        for id in TUTORIALS {
            for lang in ["ko", "en"] {
                let dir = root.join(id).join(lang);
                if *id == "07-tut-import" {
                    let mut exts: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().filter_map(|e| e.path().extension().map(|x| x.to_string_lossy().to_string())).collect();
                    exts.sort();
                    assert_eq!(exts, ["docx", "hwpx"], "{}: 가져올 문서 둘만", dir.display());
                    assert!(first_doc(&dir).is_none(), "{}: 미리 만든 .md 가 없다(가져오기가 만든다)", dir.display());
                    continue;
                }
                assert!(first_doc(&dir).is_some(), "{}: 시작 문서", dir.display());
            }
            assert!(source_dir(id, "fr").is_some() && source_dir(id, "fr") == source_dir(id, "ko"), "모르는 언어는 ko");
        }
        let on_disk: Vec<String> = std::fs::read_dir(&root).unwrap().flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().to_string()).collect();
        for name in on_disk {
            assert!(known(&name).is_some(), "등록되지 않은 연습 폴더: {name}");
        }
        // 설명서 쪽 파일도 있다
        for id in TUTORIALS {
            assert!(crate::ext::help::pages_for("ko").iter().any(|(n, _)| *n == format!("{id}.md")), "{id}.md 쪽");
        }
    }

    /// 07 편 연습 파일(한글 `.hwpx`·Word `.docx`)을 가져온 결과가 실행마다 같고, 설명서가 적은 모양(개요 스타일 제목 → `#`·`##`,
    /// 한글 문서의 `•` 글머리 문단, Word 목록 → `- `, 바꿀 단어 세 곳)이다 — 짝 시나리오 `tut-07-import` 가 기대는 사실(docs/100 11.2).
    #[test]
    fn import_practice_files_convert_the_same_way_every_time() {
        let root = crate::resources::Kind::Tutorials.source().join("07-tut-import");
        for (lang, stem, title, bullet, word) in [("ko", "받은 보고", "# 주간 업무 보고\n", "• 고객 어플리케이션", "어플리케이션"), ("en", "Received report", "# Weekly status report\n", "• Improved", "web site")] {
            for ext in ["hwpx", "docx"] {
                let bytes = std::fs::read(root.join(lang).join(format!("{stem}.{ext}"))).unwrap();
                let a = md_studio_export::doc_import::to_markdown(&bytes, None, "x").unwrap().1.markdown;
                let b = md_studio_export::doc_import::to_markdown(&bytes, None, "x").unwrap().1.markdown;
                assert_eq!(a, b, "{lang} {ext}: 가져온 결과가 실행마다 같다");
                assert!(a.starts_with(title) && a.matches(word).count() == 3, "{lang} {ext}: 제목·바꿀 단어 세 곳 — {a}");
                if ext == "hwpx" {
                    assert!(a.contains(bullet) && !a.contains("\n- "), "{lang} hwpx: 글머리 기호는 `•` 문단 — {a}");
                } else {
                    assert!(a.contains(&bullet.replace('•', "-")) && !a.contains('•'), "{lang} docx: 목록 — {a}");
                }
            }
        }
    }

    /// 링크 이름은 등록된 편만 — 경로·상대 경로·다른 스킴 글은 받지 않는다.
    #[test]
    fn only_registered_names_are_accepted() {
        assert_eq!(known("05-tut-report"), Some("05-tut-report"));
        for bad in ["", "..", "../05-tut-report", "05-tut-report/../..", "C:\\Windows", "04-tut-first", "05-TUT-REPORT", "05-tut-report "] {
            assert_eq!(known(bad), None, "{bad:?}");
        }
    }

    /// [해 보기] 링크 풀기: 따라하기 쪽 이름 + 1부터의 번호만, 쪽의 k번째 굵은 메뉴 경로(코드 안은 빼고) → 명령, 실행할 수 있는 명령만.
    #[test]
    fn try_links_resolve_only_steps_of_tutorial_pages() {
        let text = "1. **서식 > 표...** 클릭 [해 보기](mdstudio-tutorial:05-tut-x/1)\n`**파일 > 닫기**`\n```\n**도구 > 설정**\n```\n2. **파일 > 저장**(Ctrl+S) [해 보기](mdstudio-tutorial:05-tut-x/2)\n3. **도구 > 설정...**\n";
        assert_eq!(menu_paths(text), vec!["서식 > 표...", "파일 > 저장", "도구 > 설정..."]);
        let pages = [("05-tut-x.md", text), ("03-layout.md", text)];
        let cmd = |p: &str| match norm_menu_path(p).as_str() {
            "서식 > 표" => Some("insert.table".to_string()),
            "파일 > 저장" => Some("file.save".to_string()),
            "도구 > 설정" => Some("app.settings".to_string()),
            _ => None,
        };
        let ok = resolve_try("05-tut-x/1", &pages, cmd).unwrap();
        assert_eq!((ok.page.as_str(), ok.path.as_str(), ok.id.as_str()), ("05-tut-x", "서식 > 표...", "insert.table"));
        assert_eq!(resolve_try("05-tut-x/2", &pages, cmd).unwrap().id, "file.save");
        // 창만 여는 명령(설정 창 — TRY_DIALOGS)은 풀린다. 그 밖의 명령(도구 > MCP 서버 — 서버를 켜고 끔)은 쪽에 있어도 거절
        assert_eq!(resolve_try("05-tut-x/3", &pages, cmd).unwrap().id, "app.settings");
        let other = [("05-tut-x.md", "1. **도구 > MCP 서버**
")];
        assert!(resolve_try("05-tut-x/1", &other, |_| Some("tools.mcp_toggle".to_string())).is_err());
        for bad in ["05-tut-x", "05-tut-x/", "05-tut-x/0", "05-tut-x/4", "05-tut-x/01", "05-tut-x/+1", "05-tut-x/1/1", "03-layout/1", "06-tut-y/1", "../05-tut-x/1", "05-TUT-X/1"] {
            assert!(resolve_try(bad, &pages, cmd).is_err(), "{bad:?}");
        }
        assert!(TRY_WRITERS.iter().all(|w| !crate::ext::mcp_tools_app::mcp_command_allowed(w)), "쓰는 명령은 MCP 허용 목록 밖");
        assert!(TRY_DIALOGS.iter().all(|w| !crate::ext::mcp_tools_app::mcp_command_allowed(w) && !TRY_WRITERS.contains(w)), "창만 여는 명령은 MCP 허용 목록·TRY_WRITERS 밖");
    }

    /// 시험의 문서 폴더는 하네스 작업 폴더 — 실제 문서 폴더가 아니다(시험 스레드 밖이면 `None`).
    #[test]
    fn tests_never_use_the_real_documents_folder() {
        assert_eq!(documents_root(), None);
    }
}

/// 알림에 보일 메뉴 경로: 쪽에 적힌 대로 두되 끝의 `...`(대화상자를 여는 메뉴 표시)는 뗀다 — 「서식 > 표…」가 아니라 「서식 > 표」.
fn shown_path(path: &str) -> String {
    path.trim_end().trim_end_matches(['.', '…']).trim_end().to_string()
}
