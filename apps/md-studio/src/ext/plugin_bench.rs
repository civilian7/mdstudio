//! 플러그인 코드 탭의 도구 줄(2026-11-11, 사용자 결정): 플러그인의 `.js`·`.json` 파일은 **본 창의 문서 탭**으로 열린다
//! (`tab.rs` — 편집기는 JS 모드 + 자동 완성, 전체 폭). 편집기 위에 이 도구 줄이 놓인다(마크다운 편집 도구 모음 자리).
//!
//! - [저장] [실행|중지] [플러그인 정보] (동작 ▾) — [플러그인 정보]는 머리 주석을 양식으로 고치는 창(`plugin_header.rs`). 마크다운 편집 도구 모음과 같은 틀과 단추 모양(아이콘 명령 단추)
//! - **실행**(F5): 탭을 저장하고 **마지막으로 보던 문서**(플러그인 탭이 아닌 것 — `DocArea::document_tab`)에 실행한다. 결과는 바로
//!   문서에 들어간다 — 잘못되면 그 문서에서 실행 취소 한 번으로 되돌린다. `console.*`·오류는 아래 도구 창의 「메시지」 탭에 쌓인다.
//!   (따로 두었던 「플러그인 시험」 칸과 넣기 전 미리 보기 창은 없앴다.)
//! - 폴더 플러그인의 다른 파일(`lib/*.js` …)은 매니저의 [폴더 열기]로 찾아 탐색기에서 연다(도구 줄의 [파일 ▾]은 뺐다).
//! - 편집 보조는 `plugin_assist.rs`. 저장은 문서 탭의 저장 그대로(Ctrl+S) — 실행을 허락해 둔 내 플러그인이면 새 내용으로 허락을
//!   이어 간다(`MdTab::save`).

use std::path::{Path, PathBuf};

use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{WindowExt as _, h_flex, notification::Notification};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_script::Level;
use lumi_shell::chrome;
use md_studio_scripts::{self as scripts, Found, Manifest, Trust};

use crate::ext::ext_prefs::{ext, update_ext};
use crate::ext::scripts_ui::{self, Entry};
use crate::tab::MdTab;

/// 코드 탭 하나의 플러그인 문맥(도구 줄이 쓴다).
pub(crate) struct PluginBench {
    dir: PathBuf,
    builtin: bool,
    /// 이 문맥이 놓인 문서 탭(실행 전에 저장한다).
    tab: WeakEntity<MdTab>,
    /// 실행할 동작(비면 첫 동작).
    op: Option<String>,
    /// 도구 줄이 쓰는 매니페스트 사본. 만들 때와 탭을 저장할 때만 디스크에서 다시 읽는다(`reload`) — 도구 줄은 글자 하나마다
    /// 다시 그려지므로 그때마다 파일을 읽고 머리 주석을 해석하면 안 된다(2026-11-11 검토).
    manifest: Option<Manifest>,
}

pub(crate) fn manifest_of(dir: &Path) -> Result<Manifest, String> {
    scripts::load_manifest(dir)
}

/// `path` 가 플러그인의 `.js`·`.json` 파일이면 그 플러그인(내 플러그인 폴더·기본 플러그인 폴더 바로 아래의 폴더, 또는 파일 하나짜리면
/// 그 파일 자체 — `md_studio_scripts::is_single`).
pub(crate) fn plugin_dir_of(path: &Path, cx: &App) -> Option<PathBuf> {
    let ext_ok = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("js") || e.eq_ignore_ascii_case("json"));
    if !ext_ok {
        return None;
    }
    let roots = [Some(scripts_ui::folder(cx)), scripts_ui::builtin_folder()];
    for root in roots.into_iter().flatten() {
        // 파일 하나짜리: 플러그인 폴더 바로 아래의 `.js`
        if path.parent() == Some(root.as_path()) && scripts::is_single(path) && !path.file_name().is_some_and(|n| n.to_string_lossy().starts_with(['_', '.'])) {
            return Some(path.to_path_buf());
        }
        if let Ok(rest) = path.strip_prefix(&root)
            && let Some(first) = rest.components().next()
            && rest.components().count() >= 2
        {
            let dir = root.join(first.as_os_str());
            if scripts::is_plugin_dir(&dir) {
                return Some(dir);
            }
        }
    }
    None
}

/// 편집기 언어.
pub(crate) fn language_of(path: &Path) -> &'static str {
    if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("json")) { "json" } else { "javascript" }
}

/// 탭 제목: `플러그인 이름 · 파일`.
pub(crate) fn tab_title(dir: &Path, path: &Path) -> String {
    let name = manifest_of(dir).map(|m| m.display_name().to_string()).unwrap_or_else(|_| dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    // 파일 하나짜리는 이름만(파일이 곧 플러그인)
    if scripts::is_single(dir) {
        return name;
    }
    let file = path.strip_prefix(dir).unwrap_or(path).to_string_lossy().replace('\\', "/");
    format!("{name} · {file}")
}

/// 그 플러그인의 시작 파일을 문서 탭으로 연다(매니저의 [코드 편집...]).
pub(crate) fn open_code(dir: &Path, window: &mut Window, cx: &mut App) {
    let path = if scripts::is_single(dir) {
        dir.to_path_buf()
    } else {
        let entry = manifest_of(dir).map(|m| m.entry).unwrap_or_else(|_| "main.js".into());
        let path = dir.join(&entry);
        // 시작 파일이 없으면(옛 꼴의 깨진 매니페스트) 매니페스트를 연다
        if path.is_file() { path } else { dir.join("manifest.json") }
    };
    if let Some(area) = crate::area::AreaHandle::get(cx) {
        // 플러그인 코드 탭은 문서가 아니다 — 「열었다」 이벤트를 내지 않는다
        crate::ext::scripts_host::suppress(cx, |cx| area.update(cx, |a, cx| a.open_paths(vec![path], window, cx)));
    }
}

/// 그 플러그인이 실행을 허락받았나(기본 플러그인 또는 지문이 맞는 내 플러그인).
pub(crate) fn is_trusted(dir: &Path, cx: &App) -> bool {
    if scripts_ui::builtin_folder().is_some_and(|b| dir.starts_with(b)) {
        return true;
    }
    let Ok(m) = manifest_of(dir) else { return false };
    scripts::fingerprint(dir).map(|sha| scripts::trust_state(&ext(cx).scripts.trusted, &m.id, &sha) == Trust::Trusted).unwrap_or(false)
}

/// 지금 내용으로 실행을 허락한다.
pub(crate) fn trust_now(dir: &Path, cx: &mut App) {
    if let Ok(m) = manifest_of(dir)
        && let Ok(sha) = scripts::fingerprint(dir)
    {
        let id = m.id.clone();
        update_ext(cx, move |e| scripts::trust(&mut e.scripts.trusted, &id, &sha));
    }
}

impl PluginBench {
    pub(crate) fn new(dir: PathBuf, tab: WeakEntity<MdTab>, _window: &mut Window, _cx: &mut Context<Self>) -> Self {
        let builtin = scripts_ui::builtin_folder().is_some_and(|b| dir.starts_with(b));
        let manifest = manifest_of(&dir).ok();
        PluginBench { dir, builtin, tab, op: None, manifest }
    }

    /// 매니페스트를 디스크에서 다시 읽는다(탭을 저장한 뒤).
    pub(crate) fn reload(&mut self, cx: &mut Context<Self>) {
        self.manifest = manifest_of(&self.dir).ok();
        cx.notify();
    }

    /// 실행할 동작 이름.
    fn op_name(&self, m: &Manifest) -> Option<String> {
        self.op.clone().filter(|o| m.operations.iter().any(|x| &x.name == o)).or_else(|| m.operations.first().map(|o| o.name.clone()))
    }

    /// 실행(F5): 탭을 저장하고 마지막으로 보던 문서에 실행한다(결과는 바로 들어간다 — 되돌리기는 실행 취소).
    /// 실행 확인·비밀값·입력 창은 평소대로. 탭 갱신 중에 불려도 되게 미룬다.
    pub(crate) fn run(&mut self, cx: &mut Context<Self>) {
        let (tab, dir, builtin, op) = (self.tab.clone(), self.dir.clone(), self.builtin, self.op.clone());
        cx.defer(move |cx| {
            if let Some(t) = tab.upgrade().filter(|t| t.read(cx).is_dirty()) {
                let opts = lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.document.options()).unwrap_or_default();
                if let Err(e) = t.update(cx, |t, cx| t.save(&opts, cx)) {
                    scripts_ui::log(cx, Level::Error, t!("scriptmgr.save_error", error = format!("{e:?}")));
                    return;
                }
            }
            crate::with_window(cx, move |window, cx| {
                let manifest = match manifest_of(&dir) {
                    Ok(m) => m,
                    Err(e) => {
                        scripts_ui::log(cx, Level::Error, t!("plug.broken", error = e));
                        return;
                    }
                };
                let op = op.filter(|o| manifest.operations.iter().any(|x| &x.name == o)).or_else(|| manifest.operations.first().map(|o| o.name.clone()));
                let Some(op) = op else {
                    window.push_notification(Notification::warning(t!("scriptmgr.no_ops")), cx);
                    return;
                };
                if crate::area::AreaHandle::get(cx).and_then(|a| a.read(cx).document_tab(cx)).is_none() {
                    window.push_notification(Notification::info(t!("plugedit.need_doc")), cx);
                    return;
                }
                let entry = Entry { found: Found { dir: dir.clone(), manifest: Ok(manifest.clone()) }, builtin, shadows: false };
                scripts_ui::request_run(entry, manifest, op, window, cx);
            });
        });
    }
}

/// 코드 탭의 도구 줄(편집기 위): [저장] [실행|중지] (동작 ▾). 마크다운 편집 도구 모음과 같은 틀·같은 단추(`chrome::panel_toolbar` +
/// 명령 단추 — 아이콘, 툴팁에 이름과 단축키)라 탭을 옮겨도 모양이 같다(2026-11-11 사용자 결정 — 글자 칩·[파일 ▾]은 뺐다).
pub(crate) fn toolbar(bench: &Entity<PluginBench>, cx: &App) -> AnyElement {
    use lumi_shell::chrome::{Bar, command_button};
    let b = bench.read(cx);
    let busy = scripts_ui::running(cx);
    let manifest = b.manifest.clone();
    let gap = lumi_theme::layout::gap_xs(cx);
    // 동작이 여럿이면 실행할 동작을 고른다
    let ops: Vec<(String, String)> = manifest.as_ref().map(|m| m.operations.iter().map(|o| (o.name.clone(), m.op_title(&o.name))).collect()).unwrap_or_default();
    let op_now = manifest.as_ref().and_then(|m| b.op_name(m)).unwrap_or_default();
    let op_title = ops.iter().find(|o| o.0 == op_now).map(|o| o.1.clone()).unwrap_or_default();
    let op_pick = (ops.len() > 1).then(|| {
        let (ops, weak) = (ops.clone(), bench.downgrade());
        chrome::chip("plugbar-op").label(op_title).dropdown(true).build(cx).tooltip(t!("plugedit.op_tip")).dropdown_menu(move |mut menu, _, _| {
            for (name, title) in ops.clone() {
                let w = weak.clone();
                menu = menu.item(PopupMenuItem::new(title).on_click(move |_, _, cx| {
                    let name = name.clone();
                    let _ = w.update(cx, |v, cx| {
                        v.op = Some(name);
                        cx.notify();
                    });
                }));
            }
            menu
        })
    });
    chrome::panel_toolbar(Bar::Side, cx)
        .debug_selector(|| "plugbar".into())
        .child(
            h_flex()
                .flex_none()
                .gap(gap)
                .items_center()
                .child(command_button("file.save").id("plugbar-save"))
                .child(chrome::toolbar_separator(Bar::Side, cx))
                .child(if busy { command_button("tools.script_stop").id("plugbar-stop") } else { command_button("plugin.run").id("plugbar-run") })
                .child(chrome::toolbar_separator(Bar::Side, cx))
                .child(command_button("plugin.info").id("plugbar-info"))
                .children(op_pick),
        )
        .into_any_element()
}
