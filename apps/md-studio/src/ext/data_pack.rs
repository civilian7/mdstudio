//! 자료 묶음(`.lumiplugin` 의 `kind = "pack"`, docs/71 11.10절) — 앱 쪽: 설치 확인 · 설치 기록 · 묶음 단위 삭제 · 내보내기 · 기본 묶음 ·
//! 「자료 묶음 만들기」. 규칙(배치·검사·풀기·기록·지우기)은 툴킷 독립 `md_studio_scripts::pack`.
//!
//! - **풀리는 자리**(앱이 이미 읽는 곳 — 설치하면 바로 보인다): 템플릿·스니펫 = 서식 고르는 창·서식 관리 창의 「내 것」 뿌리
//!   (`template_manager::user_dir` = `<설정 폴더>/templates|snippets`), 키맵 프리셋 = `<설정 폴더>/keymaps/<id>.toml`(키맵 프리셋 창이 앱에 든
//!   넷 뒤에 읽는다), 교정표 = `<설정 폴더>/corrections/*.csv`(기본 플러그인 「자주 틀리는 표현」이 `lumimd.corrections.get` 으로).
//! - **설치 기록** = `<설정 폴더>/packs.json`(묶음마다 풀어 놓은 파일과 지문) → 매니저 「자료 묶음」 구역 · 묶음 단위 삭제(고친 파일은 묻는다).
//! - **설치 확인**(TaskDialog): 종류별 개수·이름·들어갈 곳, 같은 이름(내용이 다른 것)이 있으면 라디오 [덮어쓰기 / 건너뛰기](처음은 건너뛰기 —
//!   내 파일을 지키는 쪽), 형식이 맞지 않아 건너뛸 항목과 까닭, 「자세히 보기」에 파일 목록·앞부분. 실행 코드가 없어 **실행 허락은 없다**.
//! - **기본 자료 묶음**: 실행 파일 옆 `resources/packs/<언어>/<id>/`(개발 중에는 소스 폴더). 처음부터 풀어 두지 않는다 — 매니저에 「설치 안 됨」
//!   으로 보이고 [설치]로 같은 확인을 거쳐 풀린다.

use std::path::{Path, PathBuf};

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_script::Level;
use lumi_shell::keymap::preset::KeymapPreset;
use lumi_shell::msgbox::{self, Buttons, MsgButton, MsgKind, MsgRadio, Role, TaskDialog, TaskResult};
use md_studio_scripts::pack::{self, Dirs, ItemKind, OnConflict, Pack, Record, Records};

use crate::ext::scripts_ui;

/// **자료 묶음 기능 깃발**(2026-11-14 사용자 결정: 혼자 쓰는 사용자에게 효용이 작고 개념만 늘어 화면에서 숨긴다 — docs/71 11.10절 끝).
/// `false`면 매니저의 「자료 묶음」 구역·줄·도구 줄·문맥 메뉴·「자료 묶음 만들기」가 모두 없고, `.lumiplugin` 의 `kind = "pack"` 은
/// 설치하지 않고 안내만 한다. 코드는 그대로 두었다 — 팀 공유가 필요해지면 `true` 로(기본 묶음 5개 내용은 이미 앱 기본 자료로 들어갔으니
/// 다시 켜기 전에 `resources/packs/` 를 새 내용으로 고른다). 이미 설치한 묶음이 풀어 둔 파일은 건드리지 않는다.
pub(crate) const ENABLED: bool = false;

#[cfg(test)]
thread_local! {
    static FORCE_ON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// 자료 묶음 기능이 켜져 있나(시험은 스레드마다 [`enable_for_test`] 로 켠다).
pub(crate) fn enabled() -> bool {
    #[cfg(test)]
    if FORCE_ON.with(|f| f.get()) {
        return true;
    }
    ENABLED
}

/// 시험: 이 스레드에서만 깃발을 켠다(깃발을 켠 경로의 시험용).
#[cfg(test)]
pub(crate) fn enable_for_test() {
    FORCE_ON.with(|f| f.set(true));
}

/// 묶음이 어디서 왔나.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Source {
    /// 앱과 함께 오는 기본 묶음.
    Bundled,
    /// `.lumiplugin` 파일.
    File(PathBuf),
}

impl Source {
    fn label(&self) -> String {
        match self {
            Source::Bundled => "bundled".into(),
            Source::File(p) => p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        }
    }
}

/// 키맵 TOML 검사(셸 프리셋 형식): (id, 이름). 명령 ID·키는 프리셋 창의 미리 보기가 따로 검사한다.
pub(crate) fn keymap_check(text: &str) -> Result<(String, String), String> {
    let p: KeymapPreset = toml_edit::de::from_str(text).map_err(|e| format!("TOML: {}", e.to_string().lines().next().unwrap_or_default()))?;
    if p.preset.id.trim().is_empty() {
        return Err("[preset] id is missing".into());
    }
    if p.bindings.is_empty() {
        return Err("[bindings] is empty".into());
    }
    Ok((p.preset.id, p.preset.title))
}

/// 종류별 설치 폴더(앱이 이미 읽는 자리).
pub(crate) fn dirs(cx: &App) -> Dirs {
    let mut d = Dirs::under(&crate::ext::ext_prefs::config_dir(cx));
    use md_studio_manage::templates::Kind;
    if let Some(t) = crate::manage::template_manager::user_dir(Kind::Document, cx) {
        d.templates = t;
    }
    if let Some(s) = crate::manage::template_manager::user_dir(Kind::Snippet, cx) {
        d.snippets = s;
    }
    d
}

fn records_path(cx: &App) -> PathBuf {
    crate::ext::ext_prefs::config_dir(cx).join("packs.json")
}

/// 설치 기록.
pub(crate) fn records(cx: &App) -> Records {
    Records::load(&records_path(cx))
}

/// 기본 묶음 뿌리(언어 폴더까지): 실행 파일 옆 `resources/packs/<언어>`(디버그 빌드는 소스 폴더도 — `resources::dir`). 언어 폴더가 없으면 `ko`.
fn bundled_root() -> Option<PathBuf> {
    let lang = lumi_i18n::global().locale();
    crate::resources::dir(crate::resources::Kind::Packs).and_then(|r| md_studio_files::templates::lang_dir(&r, &lang))
}

/// 기본 묶음(폴더 이름 차례). 읽지 못한 것은 로그만.
pub(crate) fn bundled() -> Vec<Pack> {
    let Some(root) = bundled_root() else { return Vec::new() };
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join(pack::FOLDER_META).is_file()).collect();
    dirs.sort();
    dirs.into_iter().filter_map(|d| pack::from_folder(&d, keymap_check).map_err(|e| log::warn!("기본 자료 묶음 {} 읽기 실패: {e}", d.display())).ok()).collect()
}

/// 매니저 「자료 묶음」 구역의 한 줄: 설치한 것(기록) 또는 아직 설치하지 않은 기본 묶음.
#[derive(Clone, Debug)]
pub(crate) struct PackRow {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub record: Option<Record>,
    /// 같은 id 의 기본 묶음(설치하지 않았거나, 설치한 것이 기본 묶음이면).
    pub bundled: Option<Pack>,
}

/// 매니저 줄: 설치한 묶음(이름 차례) → 설치하지 않은 기본 묶음.
pub(crate) fn rows(cx: &App) -> Vec<PackRow> {
    if !enabled() {
        return Vec::new();
    }
    let recs = records(cx);
    let shipped = bundled();
    let mut out: Vec<PackRow> = recs
        .packs
        .iter()
        .map(|r| PackRow {
            id: r.id.clone(),
            name: r.name.clone(),
            version: r.version.clone(),
            description: r.description.clone(),
            record: Some(r.clone()),
            bundled: shipped.iter().find(|p| p.meta.id.eq_ignore_ascii_case(&r.id)).cloned(),
        })
        .collect();
    for p in shipped {
        if recs.get(&p.meta.id).is_none() {
            out.push(PackRow { id: p.meta.id.clone(), name: p.meta.name.clone(), version: p.meta.version.clone(), description: p.meta.description.clone(), record: None, bundled: Some(p) });
        }
    }
    out
}

// ── 설치 확인 ─────────────────────────────────────────────────────────────

fn kind_label_key(k: ItemKind) -> &'static str {
    match k {
        ItemKind::Template => "pack.k_template",
        ItemKind::Snippet => "pack.k_snippet",
        ItemKind::Keymap => "pack.k_keymap",
        ItemKind::Corrections => "pack.k_corrections",
    }
}

fn kind_key(k: ItemKind) -> &'static str {
    match k {
        ItemKind::Template => "pack.kind_template",
        ItemKind::Snippet => "pack.kind_snippet",
        ItemKind::Keymap => "pack.kind_keymap",
        ItemKind::Corrections => "pack.kind_corrections",
    }
}

/// 이름 목록(앞 6개 + …).
fn names(list: Vec<String>) -> String {
    names_up_to(list, 6)
}

/// 이름 목록(앞 `limit`개 + …).
fn names_up_to(list: Vec<String>, limit: usize) -> String {
    let mut s = list.iter().take(limit).cloned().collect::<Vec<_>>().join(", ");
    if list.len() > limit {
        s.push_str(", …");
    }
    s
}

/// 종류별 줄(「템플릿 3개: …」, 이름은 앞 6개까지).
pub(crate) fn kind_lines(items: &[(ItemKind, String)]) -> Vec<String> {
    kind_lines_up_to(items, 6)
}

/// 종류별 줄, 이름은 앞 `limit`개까지.
fn kind_lines_up_to(items: &[(ItemKind, String)], limit: usize) -> Vec<String> {
    ItemKind::ALL
        .into_iter()
        .filter_map(|k| {
            let list: Vec<String> = items.iter().filter(|(x, _)| *x == k).map(|(_, n)| n.clone()).collect();
            (!list.is_empty()).then(|| t!(kind_key(k), count = list.len() as i64, names = names_up_to(list, limit)))
        })
        .collect()
}

/// 확인 상자에 보일 사실들(그리기와 시험이 같이 쓴다).
#[derive(Clone, Debug, Default)]
pub(crate) struct PackFacts {
    pub instruction: String,
    pub content: String,
    /// 「자세히 보기」: 파일마다 들어갈 곳과 앞부분.
    pub details: String,
    /// 같은 이름(내용 다름)이 있는 항목 수 — 있으면 라디오.
    pub conflicts: usize,
    #[cfg_attr(not(test), allow(dead_code))]
    pub skipped: usize,
    /// 같은 묶음의 앞 판.
    pub replaces: Option<String>,
}

pub(crate) fn facts(p: &Pack, dirs: &Dirs, recs: &Records) -> PackFacts {
    let m = &p.meta;
    let version = if m.version.trim().is_empty() { "—".to_string() } else { m.version.clone() };
    let instruction = t!("pack.ask", name = m.name.clone(), version = version);
    let mut lines = Vec::new();
    if !m.description.trim().is_empty() {
        lines.push(m.description.trim().to_string());
    }
    if !m.author.trim().is_empty() {
        lines.push(format!("{}: {}", t!("plugpkg.author"), m.author));
    }
    lines.extend(kind_lines(&p.items.iter().map(|i| (i.kind, i.name.clone())).collect::<Vec<_>>()));
    let replaces = recs.get(&m.id).map(|r| if r.version.is_empty() { "—".to_string() } else { r.version.clone() });
    if let Some(old) = &replaces {
        lines.push(t!("pack.replaces", old = old.clone()));
    }
    // 같은 묶음이 풀어 둔 그대로의 파일은 겹침이 아니다(다시 설치 — `pack::install` 과 같은 규칙)
    let prev = recs.get(&m.id);
    let modified = prev.map(|r| pack::plan_remove(r, dirs).modified).unwrap_or_default();
    let own = |i: &pack::Item| prev.is_some_and(|r| r.files.iter().any(|f| f.kind == i.kind && f.rel == i.rel)) && !modified.contains(&dirs.target(i.kind, &i.rel));
    let clash: Vec<String> = pack::conflicts(p, dirs).into_iter().map(|n| &p.items[n]).filter(|i| !own(i)).map(|i| i.name.clone()).collect();
    if !clash.is_empty() {
        lines.push(t!("pack.conflicts", count = clash.len() as i64, names = names(clash.clone())));
    }
    if !p.skipped.is_empty() {
        lines.push(t!("pack.skipped", count = p.skipped.len() as i64));
        for s in p.skipped.iter().take(8) {
            lines.push(format!("  · {} — {}", s.path, s.reason));
        }
    }
    // 자세히 보기: 항목을 한 줄씩(종류 · 이름). 파일 경로·본문 앞부분은 보이지 않는다 — 너무 복잡하다(2026-11-14 사용자)
    let mut details = Vec::new();
    for i in &p.items {
        let flag = if clash.contains(&i.name) { format!("  ({})", t!("pack.detail_exists")) } else { String::new() };
        details.push(format!("{} · {}{}", t!(kind_label_key(i.kind)), i.name, flag));
    }
    PackFacts { instruction, content: lines.join("\n"), details: details.join("\n").trim_end().to_string(), conflicts: clash.len(), skipped: p.skipped.len(), replaces }
}

/// 설치 확인 상자 → [설치]면 풀고 기록한다.
pub(crate) fn confirm(source: Source, p: Pack, window: &mut Window, cx: &mut App) {
    let d = dirs(cx);
    let f = facts(&p, &d, &records(cx));
    if p.items.is_empty() {
        let detail = f.content.clone();
        msgbox::quick::show_error_detail(t!("pack.install_title"), t!("pack.nothing", name = p.meta.name.clone()), detail, window, cx);
        return;
    }
    let (instruction, content, details) = (f.instruction.clone(), f.content.clone(), f.details.clone());
    let label = if f.replaces.is_some() { "pack.reinstall_btn" } else { "pack.install_btn" };
    let mut dialog = TaskDialog::task("HelpScripts", || t!("pack.install_title"))
        .icon(MsgKind::Question)
        .instruction(move || instruction.clone())
        .content(move || content.clone())
        .expanded(move || details.clone())
        .detail(|| t!("pack.footer"))
        .buttons(Buttons::Custom(vec![MsgButton::new("install", move || t!(label), Role::Primary).selector("pack-install"), MsgButton::standard(msgbox::CANCEL, Role::Cancel)]))
        .default_button("install");
    if f.conflicts > 0 {
        dialog = dialog.radios(vec![MsgRadio::new("skip", || t!("pack.radio_skip")), MsgRadio::new("overwrite", || t!("pack.radio_overwrite"))], Some("skip"));
    }
    dialog
        .on_task_result(move |r: &TaskResult, window, cx| {
            if r.button.as_ref() == "install" {
                let policy = if r.radio.as_deref() == Some("overwrite") { OnConflict::Overwrite } else { OnConflict::Skip };
                install_now(&source, &p, policy, window, cx);
            }
        })
        .open(window, cx);
}

/// 확인 뒤 설치: 풀고 기록하고 매니저에서 고른다.
pub(crate) fn install_now(source: &Source, p: &Pack, policy: OnConflict, window: &mut Window, cx: &mut App) -> Option<Record> {
    let d = dirs(cx);
    let mut recs = records(cx);
    let when = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
    let result = pack::install(p, &d, policy, recs.get(&p.meta.id), &source.label(), &when).and_then(|rec| {
        recs.put(rec.clone());
        recs.save(&records_path(cx)).map(|_| rec)
    });
    match result {
        Ok(rec) => {
            let n = rec.files.len() as i64;
            let from = match source {
                Source::Bundled => t!("pack.bundled"),
                Source::File(f) => f.display().to_string(),
            };
            scripts_ui::log(cx, Level::Info, t!("pack.installed_log", name = rec.name.clone(), from = from, count = n));
            window.push_notification(Notification::success(t!("pack.installed", name = rec.name.clone(), count = n)), cx);
            crate::ext::plugin_manager::show_pack(&rec.id, cx);
            Some(rec)
        }
        Err(e) => {
            msgbox::quick::show_error(t!("pack.install_title"), t!("pack.install_error", error = e), window, cx);
            None
        }
    }
}

// ── 삭제 ──────────────────────────────────────────────────────────────────

/// 묶음 단위 삭제(확인을 받는다). 고친 파일이 있으면 [모두 지우기 / 고친 파일은 남기기 / 취소].
pub(crate) fn remove(id: &str, window: &mut Window, cx: &mut App) {
    let Some(rec) = records(cx).get(id).cloned() else { return };
    let plan = pack::plan_remove(&rec, &dirs(cx));
    let name = rec.name.clone();
    if plan.modified.is_empty() {
        let (n, id) = ((plan.unchanged.len()) as i64, rec.id.clone());
        lumi_shell::confirm::open_destructive(
            "HelpScripts",
            window,
            cx,
            move |alert, _, _| alert.title(t!("pack.remove_title")).description(t!("pack.remove_body", name = name.clone(), count = n)),
            || t!("pack.remove_ok").into(),
            move |window, cx| {
                remove_now(&id, false, window, cx);
            },
        );
        return;
    }
    let (count, id, list) = (plan.modified.len() as i64, rec.id.clone(), plan.modified.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n"));
    TaskDialog::task("HelpScripts", || t!("pack.remove_title"))
        .icon(MsgKind::Warning)
        .instruction(move || t!("pack.remove_modified", name = name.clone(), count = count))
        .expanded(move || list.clone())
        .buttons(Buttons::Custom(vec![
            MsgButton::new("keep", || t!("pack.remove_keep"), Role::Primary).selector("pack-remove-keep"),
            MsgButton::new("all", || t!("pack.remove_all"), Role::Danger).selector("pack-remove-all"),
            MsgButton::standard(msgbox::CANCEL, Role::Cancel),
        ]))
        .default_button("keep")
        .on_task_result(move |r: &TaskResult, window, cx| match r.button.as_ref() {
            "keep" => {
                remove_now(&id, false, window, cx);
            }
            "all" => {
                remove_now(&id, true, window, cx);
            }
            _ => {}
        })
        .open(window, cx);
}

/// 확인 뒤 지운다: 그 묶음이 풀어 놓은 파일(`with_modified` = 고친 것도) + 기록. 지운 파일 수.
pub(crate) fn remove_now(id: &str, with_modified: bool, window: &mut Window, cx: &mut App) -> usize {
    let mut recs = records(cx);
    let Some(rec) = recs.get(id).cloned() else { return 0 };
    let d = dirs(cx);
    let n = pack::remove(&pack::plan_remove(&rec, &d), &d, with_modified);
    recs.drop_id(id);
    if let Err(e) = recs.save(&records_path(cx)) {
        scripts_ui::log(cx, Level::Error, e);
    }
    window.push_notification(Notification::success(t!("pack.removed", name = rec.name.clone(), count = n as i64)), cx);
    crate::ext::plugin_manager::show_pack("", cx);
    n
}

// ── 내보내기 · 내용 보기 ───────────────────────────────────────────────────

/// 내보낼 묶음: 설치한 것은 지금 파일 내용으로 다시 묶고(고친 것 그대로), 설치하지 않은 기본 묶음은 그대로.
pub(crate) fn pack_of(row: &PackRow, cx: &App) -> Result<Pack, String> {
    match (&row.record, &row.bundled) {
        (Some(rec), _) => pack::from_record(rec, &dirs(cx), keymap_check),
        (None, Some(p)) => Ok(p.clone()),
        _ => Err("nothing to export".into()),
    }
}

/// 저장 창 → `.lumiplugin`.
pub(crate) fn export_with_dialog(p: Pack, window: &mut Window, cx: &mut App) {
    let start = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).map(|h| h.join("Documents")).filter(|d| d.is_dir()).unwrap_or_else(|| scripts_ui::folder(cx));
    let name = format!("{}-{}.{}", p.meta.id, if p.meta.version.trim().is_empty() { "1.0.0" } else { p.meta.version.trim() }, md_studio_scripts::package::EXT);
    let rx = cx.prompt_for_new_path(&start, Some(&name));
    window
        .spawn(cx, async move |cx| {
            let Some(mut out) = rx.await.ok().and_then(|r| r.ok()).flatten() else { return };
            if !crate::ext::plugin_package::is_package(&out) {
                out.set_extension(md_studio_scripts::package::EXT);
            }
            let _ = cx.update(|window, cx| export_to(&p, &out, window, cx));
        })
        .detach();
}

/// 묶어서 쓴다(알림·메시지 창에 결과).
pub(crate) fn export_to(p: &Pack, out: &Path, window: &mut Window, cx: &mut App) -> bool {
    match pack::write(p, out) {
        Ok(meta) => {
            scripts_ui::log(cx, Level::Info, t!("plugpkg.exported_log", name = meta.name.clone(), path = out.display().to_string(), sha = meta.sha256[..16].to_string()));
            window.push_notification(Notification::success(t!("plugpkg.exported", name = meta.name, path = out.display().to_string())), cx);
            true
        }
        Err(e) => {
            msgbox::quick::show_error(t!("pack.export_title"), t!("plugpkg.export_error", error = e), window, cx);
            false
        }
    }
}

/// 「내용 보기」: 종류별로 이름을 모두 보인다(경로·자세히 보기 없음 — 단순하게).
pub(crate) fn show_contents(row: PackRow, window: &mut Window, cx: &mut App) {
    let summary = row_kind_lines_all(&row).join("
");
    let name = row.name.clone();
    TaskDialog::task("HelpScripts", || t!("pack.contents_title"))
        .icon(MsgKind::Info)
        .instruction(move || name.clone())
        .content(move || summary.clone())
        .buttons(Buttons::Custom(vec![MsgButton::standard(msgbox::CLOSE, Role::Cancel)]))
        .open(window, cx);
}

/// 줄의 종류별 요약(설치 기록이면 기록의 파일, 아니면 기본 묶음의 항목).
pub(crate) fn row_kind_lines(row: &PackRow) -> Vec<String> {
    kind_lines_up_to(&row_items(row), 6)
}

/// 같은 요약, 이름을 모두.
pub(crate) fn row_kind_lines_all(row: &PackRow) -> Vec<String> {
    kind_lines_up_to(&row_items(row), usize::MAX)
}

fn row_items(row: &PackRow) -> Vec<(ItemKind, String)> {
    let items: Vec<(ItemKind, String)> = match (&row.record, &row.bundled) {
        (Some(rec), _) => rec.files.iter().map(|f| (f.kind, Path::new(&f.rel).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default())).collect(),
        (None, Some(p)) => p.items.iter().map(|i| (i.kind, i.name.clone())).collect(),
        _ => Vec::new(),
    };
    items
}

/// 정보 칸 마크다운: 설명 → 담긴 것 → 출처·설치 때.
pub(crate) fn info_markdown(row: &PackRow) -> String {
    let mut out = Vec::new();
    let title = if row.version.is_empty() { format!("## {}", row.name) } else { format!("## {} `{}`", row.name, row.version) };
    out.push(title);
    if !row.description.trim().is_empty() {
        out.push(row.description.trim().to_string());
    }
    let lines = row_kind_lines(row);
    if !lines.is_empty() {
        out.push(format!("### {}\n\n{}", t!("pack.md_contents"), lines.iter().map(|l| format!("- {l}")).collect::<Vec<_>>().join("\n")));
    }
    match &row.record {
        Some(rec) => {
            let src = if rec.source == "bundled" { t!("pack.md_source_bundled") } else { t!("pack.md_source_file", file = rec.source.clone()) };
            out.push(format!("> {src}  \n> {}", t!("pack.md_installed", when = rec.installed.clone())));
            if let Some(b) = &row.bundled
                && md_studio_scripts::package::compare_versions(&b.meta.version, &rec.version) == std::cmp::Ordering::Greater
            {
                out.push(format!("> {}", t!("pack.md_update", version = b.meta.version.clone())));
            }
        }
        None => out.push(format!("> {}", t!("pack.md_not_installed"))),
    }
    out.push(format!("> {}", t!("pack.footer")));
    out.join("\n\n")
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use md_studio_scripts::pack::{self, ItemKind};

    use super::keymap_check;

    fn lang_packs(lang: &str) -> Vec<pack::Pack> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/packs").join(lang);
        let mut dirs: Vec<_> = std::fs::read_dir(&root).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        dirs.sort();
        dirs.iter().map(|d| pack::from_folder(d, keymap_check).unwrap_or_else(|e| panic!("{}: {e}", d.display()))).collect()
    }

    /// 기본 자료 묶음(ko·en): 모두 검사를 지나고(건너뛸 항목 없음), 두 언어의 id·판·종류별 개수가 같다. 묶음 파일로 써도 다시 읽힌다.
    #[test]
    fn bundled_packs_are_valid_and_match_between_languages() {
        let (ko, en) = (lang_packs("ko"), lang_packs("en"));
        assert!(ko.len() >= 3 && ko.len() <= 6, "기본 묶음 {}", ko.len());
        for p in ko.iter().chain(&en) {
            assert!(p.skipped.is_empty(), "{}: {:?}", p.meta.id, p.skipped);
            assert!(!p.meta.name.is_empty() && !p.meta.description.is_empty() && p.meta.version == "1.0.0", "{}", p.meta.id);
        }
        let shape = |v: &[pack::Pack]| v.iter().map(|p| (p.meta.id.clone(), p.counts())).collect::<Vec<_>>();
        assert_eq!(shape(&ko), shape(&en), "ko/en 묶음 모양");
        let dir = tempfile::tempdir().unwrap();
        for p in &ko {
            let out = dir.path().join(format!("{}.lumiplugin", p.meta.id));
            pack::write(p, &out).unwrap();
            match md_studio_scripts::package::open(&out, keymap_check).unwrap() {
                md_studio_scripts::package::Opened::Pack(back) => assert_eq!(back.items, p.items),
                _ => panic!("{}", p.meta.id),
            }
        }
        // 모든 종류가 기본 묶음 어딘가에 있다(종류마다 실제로 쓰이는 본보기)
        for k in ItemKind::ALL.into_iter().filter(|k| *k != ItemKind::Keymap) {
            // (VS Code 키맵은 앱 기본 프리셋으로 옮겨 가서 기본 묶음에는 키맵이 없다)
            assert!(ko.iter().any(|p| p.items.iter().any(|i| i.kind == k)), "{k:?}");
        }
    }

    /// 묶음 모듈이 아는 앱 키맵 id = 앱에 든 배치 파일.
    #[test]
    fn builtin_keymap_ids_follow_the_preset_files() {
        let ids: Vec<&str> = crate::manage::keymap_presets::PRESET_FILES.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, pack::BUILTIN_KEYMAPS);
        // 「기본」은 이름표뿐(바인딩은 실행 때 만든다) — 나머지 넷은 묶음 검사도 지난다
        for (id, text) in crate::manage::keymap_presets::PRESET_FILES.iter().skip(1) {
            assert_eq!(keymap_check(text).unwrap().0, *id);
        }
        assert!(keymap_check("[preset]\nid = \"x\"\n").unwrap_err().contains("bindings"));
        assert!(keymap_check("[bindings\n").unwrap_err().starts_with("TOML"));
    }
}
