//! MDStudio: Markdown 편집기. Delphi 원본은 `E:\Works\PROJECTS\LumiMarkdownEditor`(LumiMD, ADR 0004).
//!
//! 원본과 달리 미리보기는 웹뷰(TipTap)가 아니라 포크 `TextView`(네이티브)이고, 편집은 소스 편집기 하나뿐이다
//! (원본도 2026-09-11 「미리보기를 렌더 전용 뷰어로 교체」로 같은 구조를 택했다).
//! 셸(메뉴·도구 모음·활동 바·설정·테마)은 SQLStudio 와 같은 `lumi-shell` 이다.

// 콘솔 창 없이 실행한다(릴리스, SQLStudio 와 같다). 디버그 빌드는 로그를 보려고 콘솔을 둔다. 콘솔이 없어도 되는가(2026-11-15 확인):
// `--dump-ui` 의 `println!`·시작 실패 `eprintln!` 은 출력 자리가 없으면 조용히 버려지고(경로 지정 `> 파일`·파이프는 그대로 받는다),
// 단일 실행·`--mcp`·`--uri`·`--apply-update` 는 표준 입출력을 쓰지 않는다. 자식 프로세스(Pandoc·reg·AI CLI)는 모두 CREATE_NO_WINDOW.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_icon;
mod app_version;
mod area;
mod code_colors;
mod dll_search;
mod doc_kind;
// 편집기 본문 펜스 코드 색(문법 없는 언어, docs/59)
mod fence_colors;
mod edit_cmds;
mod editor_ops;
mod editor_menu;
mod editor_region_menu;
mod editor_spot_menu;
mod editing;
mod editor_toolbar;
mod editor_toolbar_window;
mod startup_trace;
mod explorer;
mod export;
mod structure;
mod editor_split;
mod big_doc;
mod box_draw;
mod box_lines;
mod font_install;
mod bundle_save;
mod cmd_gaps;
// 앱 안 업데이트는 패키지 밖 실행에서만(스토어 판은 끈다 — `package::updater_enabled`, docs/93 M11)
mod update_install;
mod bookmark_store;
mod recovery;
mod bands;
mod hangul_fix;
mod view_mode;
mod ext;
mod features;
mod compose_cmd;
mod context_bar;
mod find_panel;
mod find_replace;
mod format_cmds;
mod insert;
mod manage;
mod name_dialog;
mod doc_link;
mod nav_links;
mod safe_open;
mod package;
mod whats_new;
mod outline;
mod outline_menu;
mod lint_fixes;
mod lint_marks;
mod problems_panel;
mod preview;
mod preview_bar;
mod preview_ext;
mod preview_more;
mod preview_table;
mod preview_syntax;
mod look_prefs;
// 실시간 미리보기(편집기만 보기, 2026-11-08 부활)
mod live_blocks;
mod live_boxes;
mod live_preview;
mod live_window;
mod source_colors;
mod manual_inventory;
mod folder_popup;
mod font_picker;
mod doc_window;
mod image_drop;
mod hwp_import;
mod media_prefs;
mod start_mode;
mod external_tools;
mod programs;
mod file_assoc;
mod prefs;
mod status_extra;
mod tab;
mod tab_flags;
mod tab_files;
mod tab_menu;
mod single_app;
mod templates_ui;
/// 템플릿·스니펫의 사용자 정의 토큰 값 입력 창(2026-11-20).
mod template_values;
// 아래 도크 「터미널」(SQLStudio 와 같은 내장 터미널, 공용 lumi-terminal-view)
mod terminal;
mod welcome;
// 홈 탭(2026-11-14, SQLStudio 시작 탭처럼)
mod home;
mod menu_layout;
mod menu_ctx;
// 6차 A: 설정 「네트워크」·진단(미니덤프)·확대·나누기 손잡이, MCP 연결 칸
mod system_prefs;
mod mcp_connect;
// 설치 폴더 resources\ 자료의 경로(글꼴·문구·설명서·라이선스·강조 정의 — 실행 파일에 넣지 않는다, docs/94 12.7)
mod resources;

use std::path::PathBuf;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::*;
use lumi_settings::{Location, SettingsStore};
use lumi_shell::actions::menus;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError, ShellConfig, WorkbenchParts, register_standard};

pub(crate) use prefs::Prefs;

pub(crate) const APP_NAME: &str = "MDStudio";

gpui_kit::actions!(
    md_studio,
    [
        /// 새 문서 탭.
        NewDocument,
        /// 파일 열기.
        OpenDocument,
        /// 저장.
        SaveDocument,
        /// 다른 이름으로 저장.
        SaveDocumentAs,
        /// 지금 탭 닫기.
        CloseDocument,
        /// 미리보기 켜기/끄기.
        TogglePreview,
    ]
);

/// 명령 등록.
fn build_registry() -> Result<ActionRegistry, RegistryError> {
    let mut reg = ActionRegistry::new();
    register_standard(&mut reg)?;
    let has_doc = |cx: &App| area::has_docs(cx);
    reg.register(
        ActionSpec::new("file.new", NewDocument).icon(Lucide::FilePlus).toolbar("file", 100).key("secondary-n").menu(menus::FILE, 100),
    )?;
    reg.register(
        ActionSpec::new("file.open", OpenDocument).icon(Lucide::FolderOpen).toolbar("file", 110).key("secondary-o").menu(menus::FILE, 200),
    )?;
    reg.register(
        ActionSpec::new("file.save", SaveDocument)
            .icon(Lucide::Save)
            .toolbar("file", 120)
            .key("secondary-s")
            .menu(menus::FILE, 300)
            .enabled_when(has_doc),
    )?;
    reg.register(
        ActionSpec::new("file.save_as", SaveDocumentAs)
            .icon(Lucide::SavePen)
            .key("secondary-shift-s")
            .menu(menus::FILE, 310)
            .enabled_when(has_doc),
    )?;
    reg.register(
        // 홈 탭이 앞이면 홈을 닫는다(`area::register_handlers`)
        ActionSpec::new("file.close", CloseDocument)
            .key("ctrl-f4")
            .key("secondary-w")
            .menu(menus::FILE, 400)
            .enabled_when(|cx| area::has_docs(cx) || area::docs_state(cx).home_active),
    )?;
    // F9: 보기 형태를 차례로 넘긴다(편집기 → 편집기+미리보기 → 미리보기). 단추·메뉴는 view_mode.rs 의 세 명령
    reg.register(ActionSpec::new("view.preview", TogglePreview).key("f9"))?;
    view_mode::register(&mut reg)?;
    // 보기 > 홈(Alt+Home)
    home::register(&mut reg)?;
    lumi_shell::register_tool_panel(&mut reg, "view.toggle_outline", outline::OUTLINE_TAB, Some("f8"), 100)?;
    // 아래 도구 창 「문제」(Ctrl+Alt+P)
    problems_panel::register(&mut reg)?;
    // 아래 도구 창 「터미널」(Ctrl+`, 새 터미널 Ctrl+Shift+`)
    terminal::register(&mut reg)?;
    edit_cmds::register(&mut reg)?;
    format_cmds::register(&mut reg)?;
    features::register(&mut reg)?;
    // 탐색기는 맨 뒤: 그 문맥 키(F2 이름 바꾸기·Delete·Enter)가 문맥 없는 같은 키(F2 다음 북마크)와 같은 깊이로 맞서면
    // GPUI 는 나중에 등록한 것을 고른다(UI 시험 keymap::no_hidden_conflicts_at_real_focus_targets)
    // 공용 목록 키(↑↓ PgUp/PgDn Home/End ←→ Enter Delete Ctrl+C Esc): 탐색기가 쓴다
    lumi_shell::list_keys::register(&mut reg)?;
    explorer::register(&mut reg)?;
    // 메뉴 자리 정리(셸 항목 접근 키 겹침 풀기, 설정 → 도구)
    menu_layout::apply(&mut reg)?;
    // 서식·삽입·표·미리보기 같은 마크다운 전용 명령은 마크다운 문서에서만 켠다(.txt·코드 탭에서는 흐림 — `doc_kind.rs`)
    doc_kind::gate_markdown_commands(&mut reg)?;
    editor_toolbar::register_plain_icons(&mut reg)?;
    Ok(reg)
}

/// 앱 문구 카탈로그(셸 문구는 `lumi_shell::init`이 싣는다). 앱 문구는 설치 폴더 `resources\i18n\<언어>\*.ftl` 에서 읽는다 —
/// 폴더가 없으면 키가 그대로 보이고(재설치 안내는 `resources::notify_missing`), 문법이 틀린 파일은 그 파일만 건너뛴다(로그).
fn load_catalogs() -> Result<(), String> {
    let i18n = lumi_i18n::global();
    for (locale, name, text) in app_catalogs() {
        if let Err(e) = i18n.add_ftl(locale, name, text) {
            log::error!("문구 파일 {locale}/{name} 을 싣지 못했다: {e}");
            resources::report_missing(&format!("resources\\i18n\\{locale}\\{name}"));
        }
    }
    // 탐색기 패널 문구(lumi-file-explorer, SQLStudio 와 공용)
    lumi_file_explorer::register_catalogs(i18n).map_err(|e| e.to_string())?;
    lumi_report_list::register_catalogs(i18n).map_err(|e| e.to_string())?;
    // AI 공용 화면 문구(lumi-ai-ui, SQLStudio 와 공용)
    lumi_ai_ui::register_catalogs(i18n).map_err(|e| e.to_string())?;
    Ok(())
}

/// 앱 문구 카탈로그 모두: (언어, 파일 이름, 내용) — 설치 폴더 `resources\i18n\<언어>\*.ftl`(언어·파일 이름 차례).
/// 한 번 읽어 기억한다. 새 언어는 그 언어 폴더를 더하면 된다(공용 크레이트 문구도 같은 키로 덮어쓸 수 있다).
pub(crate) fn app_catalogs() -> Vec<(&'static str, &'static str, &'static str)> {
    static ALL: std::sync::OnceLock<Vec<(&'static str, &'static str, &'static str)>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| read_catalogs(resources::dir(resources::Kind::I18n).as_deref())).clone()
}

/// `dir\<언어>\*.ftl` 를 읽는다. 폴더가 없거나 읽지 못한 파일은 [`resources::report_missing`] 하고 뺀다.
pub(crate) fn read_catalogs(dir: Option<&std::path::Path>) -> Vec<(&'static str, &'static str, &'static str)> {
    fn leak(s: String) -> &'static str {
        Box::leak(s.into_boxed_str())
    }
    let Some(dir) = dir else {
        resources::report_missing("resources\\i18n");
        return Vec::new();
    };
    let sorted = |d: &std::path::Path| -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v
    };
    let mut out = Vec::new();
    for lang in sorted(dir).into_iter().filter(|p| p.is_dir()) {
        let locale = leak(lang.file_name().unwrap_or_default().to_string_lossy().into_owned());
        for file in sorted(&lang).into_iter().filter(|p| p.extension().is_some_and(|x| x == "ftl")) {
            match std::fs::read_to_string(&file) {
                // 출처 이름 `md-<파일>.ftl`: 같은 이름으로 다시 넣으면 카탈로그가 그대로다(lumi_i18n add_ftl)
                Ok(text) => out.push((locale, leak(format!("md-{}", file.file_name().unwrap_or_default().to_string_lossy())), leak(text))),
                Err(e) => {
                    log::error!("문구 파일 {} 을 읽지 못했다: {e}", file.display());
                    resources::report_missing(&format!("resources\\i18n\\{locale}\\{}", file.file_name().unwrap_or_default().to_string_lossy()));
                }
            }
        }
    }
    if out.is_empty() {
        resources::report_missing("resources\\i18n");
    }
    out
}

pub(crate) fn with_window(cx: &mut App, f: impl FnOnce(&mut Window, &mut App) + 'static) {
    // **주 창**에서 돈다. 예전에는 지금 앞에 있는 창을 골라서, 미러 미리 보기 창이 앞일 때 새 문서·열기를 하면 그 창의 `Window` 로
    // 편집기를 만들었다(입력·초점이 그 창에 묶인 편집기가 주 창에 그려진다 — 2026-11-11 검토). 주 창이 아직 없을 때만 앞 창.
    let Some(handle) = lumi_shell::main_window(cx).or_else(|| cx.active_window()).or_else(|| cx.windows().first().cloned()) else {
        return;
    };
    cx.defer(move |cx| {
        let _ = handle.update(cx, |_, window, cx| f(window, cx));
    });
}

/// 앱을 띄울 재료. 시험(`ui_tests`)은 격리 설정 폴더로 만든다.
pub(crate) struct Boot {
    registry: ActionRegistry,
    store: SettingsStore<Prefs>,
    /// 명령줄로 받은 파일(시험은 빈 목록).
    paths: Vec<PathBuf>,
    /// `--clean`: 세션을 되살리지 않는다.
    clean_start: bool,
    /// `lumimd:` 주소의 줄(0 = 없음).
    uri_line: u32,
    /// 시작 모드(`--mcp`·`--restart-after`·`--uri`, 6차 B).
    flags: start_mode::StartFlags,
}

/// 데이터 폴더(세션·북마크·묶음 사본·단일 실행 잠금). `MDSTUDIO_DATA_DIR` 이 있으면 그 폴더, 빈 값이면 없음(저장 끔).
/// 시험이 사람의 `%LOCALAPPDATA%\MDStudio` 를 건드리지 않게 하는 한 곳.
pub(crate) fn data_dir() -> Option<PathBuf> {
    // UI 시험: 시험마다(스레드마다) 따로 — 병렬 시험이 세션 파일을 서로 덮지 않게
    #[cfg(test)]
    if let Some(d) = ui_tests::thread_data_dir() {
        return Some(d);
    }
    match std::env::var_os("MDSTUDIO_DATA_DIR") {
        Some(v) if v.is_empty() => None,
        Some(v) => Some(PathBuf::from(v)),
        None => lumi_settings::paths::data_dir(APP_NAME),
    }
}

/// 로그·크래시 보고서·미니덤프 폴더도 `MDSTUDIO_DATA_DIR` 를 따른다(격리 실행이 사람의 `%LOCALAPPDATA%\MDStudio\data\logs` 에
/// 로그를 덧붙이거나 크래시 보고서를 남겨 다음 실행에 「미니덤프 보관」 대화상자가 뜨던 것, 2026-11-19).
/// 폴더를 주면 그 아래 `logs`, 빈 값(저장 끔)이면 임시 폴더 아래 `MDStudio-isolated\logs`, 없으면 `None`(기본 위치).
fn isolated_log_dir(data_dir_env: Option<std::ffi::OsString>) -> Option<PathBuf> {
    match data_dir_env {
        Some(v) if v.is_empty() => Some(std::env::temp_dir().join("MDStudio-isolated").join("logs")),
        Some(v) => Some(PathBuf::from(v).join("logs")),
        None => None,
    }
}

#[cfg(test)]
mod catalog_tests {
    use super::read_catalogs;

    /// 앱 문구는 설치 폴더 `resources\i18n\<언어>\*.ftl` 에서 읽는다(시험은 저장소 원본). 폴더가 없으면 빈 목록 + 재설치 보고,
    /// 새 언어 폴더는 그대로 더해진다(다국어 추가).
    #[test]
    fn catalogs_come_from_resources_and_unreadable_ones_are_skipped() {
        let all = super::app_catalogs();
        assert!(all.iter().any(|(l, n, _)| *l == "ko" && *n == "md-main.ftl") && all.iter().any(|(l, n, _)| *l == "en" && *n == "md-main.ftl"));
        assert_eq!(all.iter().filter(|(l, _, _)| *l == "ko").count(), all.iter().filter(|(l, _, _)| *l == "en").count());
        assert!(read_catalogs(None).is_empty());
        assert!(crate::resources::missing().iter().any(|m| m == "resources\\i18n"));
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("ja")).unwrap();
        std::fs::write(dir.path().join("ja").join("main.ftl"), "app-title = エムディー\n").unwrap();
        std::fs::write(dir.path().join("ja").join("notes.txt"), "x").unwrap();
        assert_eq!(read_catalogs(Some(dir.path())), vec![("ja", "md-main.ftl", "app-title = エムディー\n")]);
    }
}

#[cfg(test)]
mod isolated_log_dir_tests {
    use super::isolated_log_dir;
    use std::path::PathBuf;

    #[test]
    fn log_dir_follows_the_data_dir_env() {
        assert_eq!(isolated_log_dir(None), None);
        assert_eq!(isolated_log_dir(Some("D:\\tmp\\data".into())), Some(PathBuf::from("D:\\tmp\\data").join("logs")));
        let empty = isolated_log_dir(Some("".into())).unwrap();
        assert!(empty.starts_with(std::env::temp_dir()) && empty.ends_with("logs"), "{empty:?}");
    }
}

/// `gpui_kit::init` 다음에 부른다: 셸·처리기를 만들고 주 창을 연다.
pub(crate) fn launch(cx: &mut App, boot: Boot) -> Result<AnyWindowHandle, String> {
    let Boot { registry, store, paths, clean_start, uri_line, flags } = boot;
    cx.set_global(flags);
    // 코드 블록: tree-sitter 문법이 없는 언어는 델파이 강조 정의(lumi-highlight)로 — 첫 창 그리기 전에. 정의는 설치 폴더
    // resources\highlight(없으면 그 언어들은 강조 없이, 재설치 안내는 resources.rs)
    lumi_highlight::set_defs_dir(resources::dir(resources::Kind::Highlight));
    code_colors::install();
    // 큰 마크다운 문서는 화면 둘레 구간만 구문 해석한다(첫 편집기가 만들어지기 전에 건다)
    big_doc::install();
    // 표·코드 블록의 사용자 단추(복사·정렬 등)는 그 블록 위에 마우스가 있을 때만 보인다
    cx.set_global(gpui_kit::component::text::ActionsOnHover);
    // 알림 창은 겹쳐 쌓지 않고 하나씩 떨어뜨려 놓는다(운영체제 알림처럼 — 2026-11-11 사용자 결정, 이 앱만)
    gpui_kit::component::notification::set_toasts_expanded(cx, true);
    // 버전은 실행 파일의 버전 정보에서 읽는다(`app_version.rs`)
    let mut config = ShellConfig::new(APP_NAME, app_version::app_version());
    // 캡션바(제목 표시줄) 칩·정보 창의 로고: exe 아이콘과 같은 그림(`app_icon.rs`)
    config.logo = Some(app_icon::logo());
    // 활동 바: 새 문서·열기·저장 같은 빠른 동작이 맨 위, 도구 창 단추가 그 아래(2026-11-08)
    config.activity_quick_first = true;
    // 확대·축소는 문서(편집기·미리보기) 글꼴에만 — 메뉴·탭 같은 앱 화면은 그대로(2026-11-08)
    config.zoom_editor_only = true;
    // 꺼진 명령은 단축키로도 실행되지 않는다(메뉴에서 흐린 것이 키로는 돌던 문제 — 2026-11-11)
    config.guard_disabled_actions = true;
    // 프로그램 정보: 저작권 줄과 홈페이지 링크(2026-11-07)
    config.copyright = Some("© 1999 - 2026 by Fullbit Computing".into());
    // 프로그램 정보 창의 링크: 홈페이지 | 이용약관 | 오픈소스 라이선스(뒤 둘은 별도 HTML 을 연다, 2026-11-13 사용자)
    config.about_links = vec!["help.homepage".into(), "help.privacy".into(), "help.terms".into(), "help.licenses".into()];
    // 첫 출시는 한국어만(Store 정책 10.7): 제목 표시줄 언어 버튼을 감춘다(명령 자리는 menu_layout.rs). 다시 열려면 이 줄을 지운다
    config.language_switch = false;
    // 프로그램 정보 창 아래의 버전 히스토리(파일로 준다, 2026-11-13 사용자 — `manage::licenses::history_text`)
    lumi_shell::about::set_history(cx, manage::licenses::history_text());
    // 번들 글꼴 D2Coding(OFL): 한글이 영문 칸의 정확히 두 배라 괘선 표·트리의 세로줄이 맞는다. 테마가 글꼴을 고르기(shell init)
    // 전에 싣는다(font_install.rs)
    font_install::load_bundled(cx);
    lumi_shell::init(cx, config, registry, Box::new(store)).map_err(|e| format!("shell init failed / 셸 초기화 실패: {e}"))?;
    startup_trace::mark("lumi_shell::init");
    // 한국어가 아닌 화면은 고정폭 글꼴을 OS 기본 계열로(font_install.rs)
    font_install::watch_locale_font(cx);
    area::register_handlers(cx);
    format_cmds::register_handlers(cx);
    features::register_handlers(cx);
    // 프록시를 걸고, 주 창이 뜨면 지난 비정상 종료를 알린다(6차 A)
    system_prefs::register_handlers(cx);
    edit_cmds::register_handlers(cx);
    explorer::register_handlers(cx);
    // 목록(탐색기)에서 Esc: 지금 문서 편집기로 초점을 돌려준다
    lumi_shell::list_keys::set_escape_target(cx, |window, cx| {
        if let Some(tab) = area::AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab()) {
            tab.update(cx, |t, cx| t.focus(window, cx));
        }
    });
    bands::register_handlers(cx);
    view_mode::register_handlers(cx);
    terminal::register_handlers(cx);
    home::register_handlers(cx);
    startup_trace::mark("handlers registered");
    let opened = lumi_shell::open_main_window(cx, |window, cx| {
        startup_trace::mark("main window build start");
        let area = cx.new(|cx| area::DocArea::new(window, cx));
        cx.set_global(area::AreaHandle(area.clone()));
        // 플러그인 묶음(.lumiplugin — 파일 연결로 두 번 클릭)은 문서가 아니다: 평소처럼 시작한 뒤 설치 확인 상자를 띄운다
        let (packages, first) = ext::plugin_package::split_packages(paths.clone());
        let handle = area.clone();
        window.defer(cx, move |window, cx| {
            startup_trace::mark("restore start");
            // 인수로 받은 가져오기 형식(HWP·Word·PDF …)은 탭 영역을 놓은 뒤 같은 폴더의 .md 로 바꿔 연다(파일 > 열기와 같은 규칙)
            let mut others = Vec::new();
            handle.update(cx, |a, cx| {
                // 지난 실행이 끝내지 못하고 남긴 글(종료·크래시)을 되살린다 — `recovery.rs`. 열기 줄이 다 빈 뒤에 부른다(docs/94 M2):
                // 읽기가 늦은 문서의 탭이 아직 없을 때 되살리면 그 사본이 「제목 없음」 새 문서로 열린다
                fn recover(a: &mut area::DocArea, clean_start: bool, window: &mut Window, cx: &mut Context<area::DocArea>) -> usize {
                    let recovered = if clean_start { 0 } else { recovery::restore(a, window, cx) };
                    if recovered > 0 {
                        gpui_kit::component::WindowExt::push_notification(
                            window,
                            gpui_kit::component::notification::Notification::warning(lumi_i18n::t!("files.recovered", count = recovered as i64)),
                            cx,
                        );
                    }
                    recovered
                }
                if first.is_empty() {
                    let after = move |a: &mut area::DocArea, restored: bool, window: &mut Window, cx: &mut Context<area::DocArea>| {
                        let recovered = recover(a, clean_start, window, cx);
                        // 홈 탭(`[home] open_at_start`, 기본 켬): 되살린 문서가 있으면 그 문서가 앞이고 홈은 뒤에 둔다. 없으면 빈 새 문서
                        // 대신 홈을 연다. 끄면 예전처럼 빈 새 문서 하나
                        let opened = restored || recovered > 0;
                        if lumi_shell::app_prefs::<Prefs>(cx).is_none_or(|p| p.home.open_at_start) {
                            a.show_home(!opened, window, cx);
                        } else if !opened {
                            a.add_new(window, cx);
                        }
                    };
                    // 세션 복원은 늘 켠다(2026-11-06 사용자 결정, 설정 칸 없음). `--clean` 만 건너뛴다. 세션 파일 읽기와 늦은 열기가
                    // 끝난 뒤에 이어 간다(보통은 곧바로)
                    if clean_start {
                        after(a, false, window, cx);
                    } else {
                        area::restore_session_then(a, Box::new(after), window, cx);
                    }
                } else {
                    let (docs, rest) = hwp_import::split_documents(first);
                    others = rest;
                    let has_docs = !docs.is_empty();
                    if has_docs {
                        a.open_paths(docs, window, cx);
                    }
                    // 파일을 받아 시작해도(탐색기에서 두 번 클릭 — 가장 흔한 시작) 지난 실행이 남긴 글은 되살린다. 전에는 인수가
                    // 없을 때만 되살려서, 이 길로 시작하면 복구 사본이 안 보이다가 정상 종료 때 지워졌다(2026-11-13 재검토)
                    a.when_opened(
                        Box::new(move |a, window, cx| {
                            if has_docs && uri_line > 0 {
                                a.jump_to_line(uri_line as usize, window, cx);
                            }
                            recover(a, clean_start, window, cx);
                        }),
                        window,
                        cx,
                    );
                }
            });
            if !others.is_empty() {
                hwp_import::open_files(others, true, window, cx);
            }
            ext::plugin_package::install_all(packages, window, cx);
            // 설치 폴더 resources\ 의 자료가 빠졌으면 「다시 설치하세요」 한 번(resources.rs)
            resources::notify_missing(window, cx);
            startup_trace::mark("restore end");
            // 측정용: 기동 때 보기 형태를 정해 본다(MDSTUDIO_TRACE_VIEW=editor|split|preview, 추적이 켜졌을 때만)
            if std::env::var_os("MDSTUDIO_STARTUP_TRACE").is_some() {
                match std::env::var("MDSTUDIO_TRACE_VIEW").as_deref() {
                    Ok("editor") => view_mode::set(view_mode::ViewMode::Editor, cx),
                    Ok("split") => view_mode::set(view_mode::ViewMode::Split, cx),
                    Ok("preview") => view_mode::set(view_mode::ViewMode::Preview, cx),
                    _ => {}
                }
            }
            // 측정용: 편집기 굴리기·타자(MDSTUDIO_TRACE_EDITOR, 추적이 켜졌을 때만)
            startup_trace::drive_editor(window, cx);
            startup_trace::drive_preview(window, cx);
            startup_trace::drive_commands(window, cx);
        });
        // 종료 전: 저장하지 않은 문서가 있으면 묻는다
        lumi_shell::set_quit_guard(cx, |window, cx| {
            let allowed = area::quit_guard(window, cx);
            // 끝내기를 바꿔 끼웠으면(시험) 셸의 실제 종료(`quit_now` → `App::quit`) 대신 그것을 부른다
            if allowed && let Some(area::QuitHook(f)) = cx.try_global::<area::QuitHook>().cloned() {
                f(cx);
                return false;
            }
            allowed
        });
        // 바깥 변경 감시·자동 저장·세션 저장(묶음 C)
        area::start_ticker(window, cx);
        // 시스템에 D2Coding 이 없으면 설치할지 묻는다(배경에서, font_install.rs) — 패키지(스토어) 판은 묻지 않는다
        // (`package::desktop_integration`, `font_install::allowed` 도 한 번 더 본다)
        if package::desktop_integration() {
            font_install::check_at_start(cx);
        }
        let explorer_panel = explorer::create(&area, window, cx);
        startup_trace::mark("explorer panel");
        let outline_panel = cx.new(|cx| outline::OutlinePanel::new(area.clone(), window, cx));
        let (problems_panel, problems_badge) = problems_panel::create(&area, window, cx);
        #[cfg(test)]
        ui_tests::remember_outline(&outline_panel, cx);
        startup_trace::mark("panels built");
        WorkbenchParts {
            center: area.clone().into(),
            left: Some(lumi_shell::ToolWindow::tabbed(vec![
                lumi_shell::ToolTab::new(explorer::EXPLORER_TAB, "tool.explorer", explorer_panel).icon(Lucide::FolderTree),
                lumi_shell::ToolTab::new(outline::OUTLINE_TAB, "tool.outline", outline_panel).icon(Lucide::ListTree),
            ])),
            right: crate::ext::right_panel(window, cx),
            // 아래 도크: 찾기(묶음 C)·문제·터미널·점검 결과·메시지
            bottom: Some(lumi_shell::ToolWindow::tabbed(vec![
                lumi_shell::ToolTab::new(find_panel::FIND_TAB, "tool.find", {
                    let p = cx.new(|cx| find_panel::FindPanel::new(window, cx));
                    cx.set_global(find_panel::FindHandle(p.downgrade()));
                    p
                })
                .icon(Lucide::FileSearch),
                lumi_shell::ToolTab::new(problems_panel::PROBLEMS_TAB, "tool.problems", problems_panel).icon(Lucide::CircleAlert).badge(problems_badge),
                lumi_shell::ToolTab::new(terminal::TERMINAL_TAB, "tool.terminal", terminal::create(cx)).icon(Lucide::Terminal),
                // 점검 결과(점검형 플러그인의 발견 사항 — 플러그인 이름으로 묶음, `findings_panel.rs`)
                {
                    let (panel, badge) = ext::findings_panel::create(window, cx);
                    lumi_shell::ToolTab::new(ext::findings_panel::TAB, "tool.findings", panel).icon(Lucide::ListChecks).badge(badge)
                },
                // 메시지(로그 — 플러그인 실행·시험·호스트 API, `messages_panel.rs`)
                lumi_shell::ToolTab::new(ext::messages_panel::TAB, "tool.messages", cx.new(|cx| ext::messages_panel::MessagesPanel::new(cx))).icon(Lucide::ScrollText),
            ])),
            status: Some(editing::status::view(area.clone(), cx)),
            title_status: None,
            toolbar_widgets: Vec::new(),
        }
    });
    // 설치된 AI CLI 찾기(실행 파일 자리만)·키 상태 읽기를 배경에서 — 고른 제공자가 없으면 찾은 CLI 를 AI 채팅에 연결한다
    if opened.is_ok() {
        ext::ai_providers::startup_scan(cx);
    }
    opened.map_err(|e| e.to_string())
}

/// markdown-rs 가 panic 해도 파싱 길(`md_studio_preview::safe`, 포크 `lumi_safe_parse`)이 받아 실패로 바꾼다. 그 panic 은 크래시가
/// 아니므로 panic 훅(크래시 보고서·오류 로그)을 건너뛴다 — 안 그러면 그 글을 고칠 때마다 보고서가 쌓인다.
pub(crate) fn quiet_contained_parser_panics() {
    let inner = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if md_studio_preview::safe::contained_panic() || gpui_kit::base::text::markdown_parse_contained() {
            return;
        }
        inner(info);
    }));
}

fn main() {
    // 무엇보다 먼저: 이후 DLL 동적 로딩은 System32 에서만(현재 폴더·PATH·앱 폴더의 가짜 DLL 차단, docs/93)
    dll_search::harden();
    // 예전 판이 `setx` 로 둔 MCP 토큰 환경 변수를 자식(터미널·CLI·외부 도구)이 물려받지 않게 — 스레드를 띄우기 전에(docs/93)
    mcp_connect::scrub_inherited_token_env();
    startup_trace::begin();
    // 설명서 대조 자료(`--dump-ui <폴더>`, 6차 B): 창 없이 메뉴·명령·단축키·설정 칸을 쓰고 끝낸다
    if let Some(code) = manual_inventory::run_if_requested() {
        std::process::exit(code);
    }
    // 업데이트 적용 보조 모드(`--apply-update <plan.json>`, 묶음 L): 지금 판의 사본으로 띄워져 덮어쓰고 끝낸다(패키지 밖 실행만 —
    // 패키지 판은 이 인자를 보지 않는다, `package::updater_enabled`)
    if package::updater_enabled()
        && let Some(code) = update_install::run_apply_mode_if_requested()
    {
        std::process::exit(code);
    }
    // 미니덤프 감시 모드로 띄워졌으면 감시만 하고 끝낸다(`lumi_diag::minidump`, 창·설정·로그 없음, 6차 A)
    if let Some(code) = lumi_diag::minidump::run_monitor_if_requested() {
        std::process::exit(code);
    }
    // 번들 글꼴(resources\fonts, 8.5MB)을 배경에서 미리 읽는다 — 명령 등록·설정 적재와 겹쳐 시작이 늦어지지 않게(font_install.rs)
    font_install::prefetch();
    // 화면 문구 파일(resources\i18n, 62개)도 배경에서 미리 읽는다 — `load_catalogs` 의 `app_catalogs()` 가 같은 OnceLock 을 기다린다
    let _ = std::thread::Builder::new().name("catalog-prefetch".into()).spawn(|| {
        app_catalogs();
    });
    startup_trace::mark("before diag init");
    let mut diag_opts = lumi_diag::Options::new(APP_NAME).app_version(env!("CARGO_PKG_VERSION"));
    if let Some(dir) = isolated_log_dir(std::env::var_os("MDSTUDIO_DATA_DIR")) {
        diag_opts = diag_opts.log_dir(dir);
    }
    let _diag = lumi_diag::init(media_prefs::diag_options(diag_opts)).ok();
    if let Some(g) = &_diag {
        system_prefs::set_diag_dirs(g.log_dir(), &g.crash_dir());
    }
    // 맨 앞의 DLL 검색 강화(`dll_search::harden`)가 실패했으면 로거가 생긴 지금 남긴다(docs/93 재점검 10)
    dll_search::log_failures();
    quiet_contained_parser_panics();
    startup_trace::mark("diag init");
    let registry = match build_registry() {
        Ok(r) => r,
        Err(e) => {
            package::show_startup_failure(&format!("command registration failed / 명령 등록 실패: {e}"));
            std::process::exit(1);
        }
    };
    startup_trace::mark("build_registry");
    let (store, report) = SettingsStore::<Prefs>::open(Location::Auto);
    startup_trace::mark("settings loaded");
    if report.has_problems() {
        log::warn!("설정 적재 문제: {report:?}");
    }
    if let Err(e) = load_catalogs() {
        package::show_startup_failure(&format!("text catalog error / 문구 카탈로그 오류: {e}"));
        std::process::exit(1);
    }
    startup_trace::mark("catalogs loaded");
    // 설치 폴더 resources\ 의 자료 폴더가 다 있는지(없으면 주 창이 뜬 뒤 재설치 안내 — resources.rs)
    resources::check_at_start();
    // 명령줄: 파일·시작 모드(--clean)·lumimd: 주소(--uri, 묶음 K start_mode)
    let launch_args = start_mode::launch(&store.get().files.roots);
    // 다시 시작: 앞 프로세스가 잠금·설정 파일을 놓을 때까지 기다린다(6차 B)
    if launch_args.restart {
        start_mode::wait_predecessor(launch_args.restart_pid);
    }
    let window_override = launch_args.window;
    let flags = start_mode::StartFlags { mcp: launch_args.mcp, restart: launch_args.restart, uri: launch_args.uri };
    // 단일 실행(묶음 C): 이미 떠 있으면 파일(+ --mcp 표지)을 넘기고 끝낸다
    let incoming = single_app::claim(&start_mode::hand_off_lines(&launch_args), store.get().workspace.single_instance);
    // 비정상 종료 미니덤프 감시(`[crash] minidumps`, 로컬만): 둘째 실행이 넘기고 끝난 뒤에만 띄운다
    system_prefs::start_monitor(&store.get().system.crash);
    let (paths, clean_start, uri_line) = (launch_args.paths, launch_args.clean, launch_args.line);
    startup_trace::mark("single instance + minidump monitor");
    let boot = Boot { registry, store, paths, clean_start, uri_line, flags };
    gpui_kit::application().with_assets(app_icon::AppIconAssets(gpui_kit::assets::AllAssets)).run(move |cx| {
        startup_trace::mark("GPUI app run");
        gpui_kit::init(cx);
        startup_trace::mark("gpui_kit::init");
        // `--size`·`--pos`·`--monitor`: 주 창을 열기 전에(이번 실행만, 설정에 적지 않는다)
        lumi_shell::set_window_override(cx, window_override);
        if let Err(e) = launch(cx, boot) {
            package::show_startup_failure(&e.to_string());
            cx.quit();
            return;
        }
        crate::startup_trace::mark("launch returned (window open)");
        crate::startup_trace::watch_stalls(cx);
        single_app::listen(incoming, cx);
        cx.activate(true);
    });
}

#[cfg(test)]
mod ui_tests;
