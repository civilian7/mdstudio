//! 15차: 14차 독립 감사가 남긴 갭 — 빠진 설정 9개(원본 사용처 그대로의 동작), 도구 모음 밴드 12개 켜기/끄기, 원본 키 둘,
//! 시험 없던 명령의 실행 시험, 폼 넷(ImageForm·SnippetForm·UpdateDialog·QuickPick) 열림.

use super::*;
use gpui::{Modifiers, VisualTestContext};

fn prefs_now(cx: &mut TestAppContext) -> crate::Prefs {
    cx.read(|cx| lumi_shell::app_prefs::<crate::Prefs>(cx).cloned().expect("설정"))
}

fn set_prefs(cx: &mut TestAppContext, h: &Harness, f: impl Fn(&mut crate::Prefs) + 'static) {
    cx.update(|cx| lumi_shell::update_app_prefs::<crate::Prefs>(cx, f));
    frame(cx, h);
}

fn caret_line(cx: &mut TestAppContext) -> usize {
    let e = editor(cx);
    cx.read(|cx| {
        let s = e.read(cx);
        let t = s.value().to_string();
        let at = s.selected_range().start.min(t.len());
        t[..at].bytes().filter(|&b| b == b'\n').count()
    })
}

fn clipboard(cx: &mut TestAppContext) -> String {
    cx.read(|cx| cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default())
}

fn checked(cx: &mut TestAppContext, id: &str) -> bool {
    let id = id.to_string();
    cx.read(move |cx| lumi_shell::ActionRegistry::global(cx).get(&id).is_some_and(|s| s.is_checked(cx)))
}

fn shown_on_toolbar(cx: &mut TestAppContext, h: &Harness, id: &str) -> bool {
    frame(cx, h);
    frame(cx, h);
    // 편집기 밴드의 단추는 편집기 위 줄(`editor_toolbar.rs`)에 있다
    let sel: &'static str = Box::leak(format!("md-etb-{id}").into_boxed_str());
    if VisualTestContext::from_window(h.window, cx).debug_bounds(sel).is_some() {
        return true;
    }
    let sel: &'static str = Box::leak(format!("lumi-tb-{id}").into_boxed_str());
    VisualTestContext::from_window(h.window, cx).debug_bounds(sel).is_some()
        || VisualTestContext::from_window(h.window, cx).debug_bounds(Box::leak(format!("lumi-tb-hidden-{id}").into_boxed_str())).is_some()
}

// ───────────────────────── 설정 9개 ─────────────────────────

/// 새 칸의 기본값은 원본과 같고(Pandoc 사용도 원본처럼 끔 — 2026-11-15), 기본이면 설정 파일에 쓰지 않는 칸은 쓰지 않는다. 옛 파일도 읽힌다.
#[test]
fn new_setting_defaults_and_round_trip() {
    let p = crate::Prefs::default();
    assert!(!p.view.start_in_preview, "startInPreview 기본 끔");
    assert!(!p.files.url_include_images, "urlIncludeImages 기본 끔");
    assert!(p.ext.update.notes_version.is_empty(), "updateNotesVersion 기본 빈 값");
    assert!(p.media.diag.log, "diagLog 기본 켬");
    assert_eq!(p.editor.search_current_color, crate::manage::editor_prefs::SearchColor::Theme, "findCurrentColor 기본 = 선택색");
    assert!(!p.media.tools.use_pandoc, "usePandoc 기본 끔(원본과 같다, 2026-11-15 — 실물 확인이 적은 Pandoc 경유 기능은 켠 사람만)");
    let shell: &lumi_shell::ShellPrefs = lumi_shell::HasShellPrefs::shell(&p);
    assert!(shell.window.remember, "rememberWindowPos 기본 켬");
    let text = toml_edit::ser::to_string(&p).unwrap();
    for k in ["url_include_images", "notes_version", "use_pandoc", "remember"] {
        assert!(!text.contains(k), "기본값 {k} 는 쓰지 않는다:\n{text}");
    }
    let old: crate::Prefs = toml_edit::de::from_str("[view]\npreview = true\noutline_problem_tab = false\noutline_heading_tab = false\n[diag]\nlog_level = \"debug\"\n").unwrap();
    assert!(old.media.diag.log && old.view.preview, "옛 파일(칸 없음)은 기본값");
    let mut q = p.clone();
    q.view.start_in_preview = true;
    q.media.diag.log = false;
    q.media.tools.use_pandoc = true;
    q.ext.update.notes_version = "9.9.9".into();
    q.files.url_include_images = true;
    let back: crate::Prefs = toml_edit::de::from_str(&toml_edit::ser::to_string(&q).unwrap()).unwrap();
    assert_eq!(back, q);
    // 기본이 켬이던 때 일부러 끈 설정 파일(`use_pandoc = false`)도 그대로 읽힌다
    let off: crate::Prefs = toml_edit::de::from_str("[tools]
use_pandoc = false
").unwrap();
    assert!(!off.media.tools.use_pandoc);
}

/// 원본 dpr: `DiagLog` 를 끄면 로그 자리를 세우지 않는다 → 여기는 수준 `off`(줄을 쓰지 않음). 켜면 고른 수준.
#[test]
fn diag_log_off_means_level_off() {
    let mut d = crate::media_prefs::DiagPrefs::default();
    assert_eq!(crate::media_prefs::diag_level(&d), "info");
    d.log_level = "debug".into();
    assert_eq!(crate::media_prefs::diag_level(&d), "debug");
    d.log_level = "nonsense".into();
    assert_eq!(crate::media_prefs::diag_level(&d), "info");
    d.log = false;
    assert_eq!(crate::media_prefs::diag_level(&d), "off");
}

/// 지금 일치 색: 테마 기본은 선택색(None), 고른 색은 다른 일치보다 짙다.
#[test]
fn find_current_color_is_stronger_than_other_matches() {
    use crate::manage::editor_prefs::SearchColor;
    assert!(SearchColor::Theme.current_color().is_none());
    for c in SearchColor::ALL.into_iter().skip(1) {
        let (all, cur) = (c.color().unwrap(), c.current_color().unwrap());
        assert!(cur.a > all.a, "{c:?}");
        assert_eq!((cur.h, cur.s, cur.l), (all.h, all.s, all.l));
    }
}

/// 문서를 미리보기로 열기(원본 `StartInPreview`): 켜면 연 파일은 미리보기만, 끄면 예전 그대로.
#[gpui::test]
fn start_in_preview_opens_files_preview_only(cx: &mut TestAppContext) {
    let h = start(cx);
    save_to(cx, &h, "plain.md", "# a\n");
    let t = active_tab(cx);
    assert!(!cx.read(|cx| crate::cmd_gaps::preview_only(t.entity_id(), cx)), "기본은 소스와 함께");
    set_prefs(cx, &h, |p| p.view.start_in_preview = true);
    save_to(cx, &h, "preview.md", "# b\n");
    let t = active_tab(cx);
    assert!(cx.read(|cx| crate::cmd_gaps::preview_only(t.entity_id(), cx)), "켜면 연 문서는 미리보기만");
    assert!(checked(cx, "view.preview_only"), "보기 > 미리보기만 체크");
    run_command(cx, &h, "view.preview_only");
    assert!(!cx.read(|cx| crate::cmd_gaps::preview_only(t.entity_id(), cx)), "미리보기만으로 되돌린다");
}

/// 「URL 에서 열기」 창의 그림 포함(원본 `UrlIncludeImages`): 처음 값은 설정, 받을 그림이 없으면 저장을 묻지 않는다.
#[gpui::test]
fn url_dialog_starts_from_include_images_setting(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "file.open_url");
    assert!(dialog_open(cx, &h));
    assert_eq!(cx.read(|cx| crate::export::web::url_form_images_for_test(cx)), Some(false));
    close_dialog(cx, &h);
    set_prefs(cx, &h, |p| p.files.url_include_images = true);
    run_command(cx, &h, "file.open_url");
    assert_eq!(cx.read(|cx| crate::export::web::url_form_images_for_test(cx)), Some(true), "지난번 값으로 연다");
    // 체크 상자를 누르면 창의 값만 바뀐다(설정은 [열기]를 눌렀을 때만)
    let at = VisualTestContext::from_window(h.window, cx).debug_bounds("md-url-images");
    if let Some(b) = at {
        VisualTestContext::from_window(h.window, cx).simulate_click(b.center(), Modifiers::none());
        frame(cx, &h);
        assert_eq!(cx.read(|cx| crate::export::web::url_form_images_for_test(cx)), Some(false));
        assert!(prefs_now(cx).files.url_include_images, "창을 닫기 전에는 설정이 그대로");
    }
    close_dialog(cx, &h);
    // 그림 없는 글: 저장을 묻지 않고 알리기만(원본 OpenWebWithImages 의 LTotal = 0)
    let n = tab_count(cx);
    cx.update_window(h.window, |_, window, cx| crate::export::web::save_then_download_images("# 그림 없음\n", window, cx)).unwrap();
    frame(cx, &h);
    assert!(!dialog_open(cx, &h));
    assert_eq!(tab_count(cx), n);
}

/// Pandoc 사용 끄기(원본 `UsePandoc`): PATH 에 있어도 없는 것으로 — 내보내기 갈래가 흐려진다. 다시 켜면 예전 그대로.
#[gpui::test]
fn use_pandoc_off_hides_pandoc(cx: &mut TestAppContext) {
    let h = start(cx);
    let enabled = |cx: &mut TestAppContext| cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get("file.export_pandoc").is_some_and(|s| s.is_enabled(cx)));
    // 기본은 끔(2026-11-15): 켜지 않으면 찾지 않는다
    assert!(!crate::external_tools::pandoc_enabled() && crate::export::pandoc().is_none(), "기본 끔");
    cx.update(|cx| crate::external_tools::set_use_pandoc(true, cx));
    let had = cx.read(|_| crate::export::pandoc().is_some());
    cx.update(|cx| crate::external_tools::set_use_pandoc(false, cx));
    frame(cx, &h);
    assert!(!crate::external_tools::pandoc_enabled());
    assert!(crate::export::pandoc().is_none(), "끄면 찾지 않는다");
    assert!(!enabled(cx), "Pandoc 내보내기 흐림");
    assert!(!prefs_now(cx).media.tools.use_pandoc, "설정에 적는다");
    cx.update(|cx| crate::external_tools::set_use_pandoc(true, cx));
    assert_eq!(crate::export::pandoc().is_some(), had, "다시 켜면 예전 그대로");
}

/// 업데이트 내역(원본 `ShowUpdateNotes`): 남긴 판 이상으로 떴으면 내역 파일을 읽기 전용 탭으로 열고 예약을 지운다.
/// 아직 그 판이 아니면(적용 실패) 남긴다. 앱 안 업데이트는 패키지 밖(zip) 판에만 있다 — zip 판으로 돈다.
#[gpui::test]
fn update_notes_open_once_after_the_new_version_starts(cx: &mut TestAppContext) {
    let _zip = crate::package::set_desktop_integration_for_test(true);
    let h = start(cx);
    let root = h.work().join("update");
    cx.update(|cx| crate::update_install::remember_notes(&root, "0.0.1", "- 고친 것 하나", cx));
    assert_eq!(prefs_now(cx).ext.update.notes_version, "0.0.1");
    // 아직 그 판이 아님
    cx.update(|cx| lumi_shell::update_app_prefs::<crate::Prefs>(cx, |p| p.ext.update.notes_version = "999.0.0".into()));
    assert!(cx.update(|cx| crate::update_install::show_notes_if_updated("1.0.0", &root, cx)).is_none());
    assert_eq!(prefs_now(cx).ext.update.notes_version, "999.0.0", "아직 그 판이 아니면 남긴다");
    cx.update(|cx| lumi_shell::update_app_prefs::<crate::Prefs>(cx, |p| p.ext.update.notes_version = "0.0.1".into()));
    let n = tab_count(cx);
    let opened = cx.update(|cx| crate::update_install::show_notes_if_updated("0.0.1", &root, cx));
    frame(cx, &h);
    assert!(opened.is_some());
    assert_eq!(tab_count(cx), n + 1, "내역 탭");
    assert!(text(cx).contains("고친 것 하나"));
    assert!(checked(cx, "view.read_only"), "읽기 전용");
    assert!(prefs_now(cx).ext.update.notes_version.is_empty(), "한 번만 연다");
}

/// 창 위치 기억(원본 `RememberWindowPos`): 설정 「일반 › 시작」 칸이 셸 `[window] remember` 를 바꾼다.
#[gpui::test]
fn remember_window_checkbox_drives_the_shell_setting(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "app.settings");
    assert!(dialog_open(cx, &h));
    frame(cx, &h);
    let at = VisualTestContext::from_window(h.window, cx).debug_bounds("mdset-remember-window");
    assert!(at.is_some(), "일반 쪽에 칸");
    VisualTestContext::from_window(h.window, cx).simulate_click(at.unwrap().center(), Modifiers::none());
    frame(cx, &h);
    assert!(!cx.read(|cx| lumi_shell::shell_prefs(cx).window.remember));
    assert!(VisualTestContext::from_window(h.window, cx).debug_bounds("mdset-start-preview").is_some());
    close_dialog(cx, &h);
}

/// 설정 대화상자 = 공용 틀(`lumi_shell::settings_dialog`): 처음 초점은 왼쪽 범주 목록, ↓ 로 모든 범주를 돌아도
/// 대화상자 크기가 같고, 오른쪽 패널은 가로로 넘치지 않는다(세로로만 스크롤). 마지막 범주는 다음에 열 때 그대로.
#[gpui::test]
fn settings_dialog_uses_the_shared_frame(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "app.settings");
    assert!(dialog_open(cx, &h));
    frame(cx, &h);
    let stack: Vec<String> = cx.update_window(h.window, |_, window, _| window.context_stack()).unwrap().iter().map(|c| format!("{c:?}")).collect();
    assert!(stack.iter().any(|c| c.contains("HelpSettings")) && stack.iter().any(|c| c.contains(lumi_shell::settings_dialog::NAV_CONTEXT)), "{stack:?}");
    let d = cx.read(|cx| cx.global::<crate::ext::settings_ui::SettingsDialogHandle>().0.upgrade().unwrap());
    let size0 = VisualTestContext::from_window(h.window, cx).debug_bounds("dialog-0").unwrap().size;
    let pages = crate::ext::settings_ui::Page::all();
    for (i, page) in pages.iter().enumerate() {
        if i > 0 {
            press(cx, &h, "down");
        }
        frame(cx, &h);
        assert_eq!(cx.read(|cx| d.read(cx).page_for_test()), *page, "↓ {i}번");
        let size = VisualTestContext::from_window(h.window, cx).debug_bounds("dialog-0").unwrap().size;
        assert_eq!(size, size0, "{page:?}: 대화상자 크기 고정");
        let body = cx.read(|cx| d.read(cx).frame.body_bounds()).expect("패널");
        let over = cx
            .update_window(h.window, |_, window, _| {
                let quads: Vec<_> = window.rendered_quads().into_iter().map(|q| (q.bounds, q.content_mask.bounds)).collect();
                lumi_shell::settings_dialog::horizontal_overflow(body, window.scale_factor(), quads)
            })
            .unwrap();
        assert!(over.is_empty(), "{page:?}: 가로로 넘친 칸 {over:?}");
        assert_eq!(cx.read(|cx| d.read(cx).frame.body_scroll().max_offset().x), gpui::px(0.), "{page:?}: 가로 스크롤 없음");
    }
    close_dialog(cx, &h);
    run_command(cx, &h, "app.settings");
    frame(cx, &h);
    let d = cx.read(|cx| cx.global::<crate::ext::settings_ui::SettingsDialogHandle>().0.upgrade().unwrap());
    assert_eq!(cx.read(|cx| d.read(cx).page_for_test()), *pages.last().unwrap(), "마지막 범주로 다시 연다");
    close_dialog(cx, &h);
}

// ───────────────────────── 도구 모음 밴드 ─────────────────────────

/// 원본 `MD_BANDS` 12개 중 보기 > 편집기 도구 모음 ▸ 에는 편집기 밴드 8개만(주 도구 모음 밴드 넷은 쓰지 않는 줄이라 뺌, docs/79 D5).
/// 처음 보임은 원본 그대로. 끄고 켜면 그 밴드 단추가 통째로 빠지고 돌아온다.
#[gpui::test]
fn toolbar_bands_toggle_from_the_view_menu(cx: &mut TestAppContext) {
    let h = start(cx);
    let menus = app_menus(cx);
    let view = menus.iter().find(|(_, items)| items.iter().any(|(n, _)| n.contains("도구 모음") || n.contains("Toolbars"))).expect("보기 메뉴");
    let at = view.1.iter().position(|(n, _)| n.starts_with('[') && (n.contains("편집기 도구 모음") || n.contains("Editor Toolbars"))).expect("편집기 도구 모음 ▸");
    let subs: Vec<&String> = view.1[at + 1..].iter().take_while(|(n, _)| n.starts_with("  ")).map(|(n, _)| n).collect();
    let editor_bands = crate::bands::BANDS.iter().filter(|b| b.editor).count();
    assert_eq!(subs.len(), editor_bands, "편집기 밴드만, 사용자 지정 항목 없음: {subs:?}");
    assert!(subs.iter().all(|s| s.trim() != "---"), "{subs:?}");
    for (band, on) in crate::bands::BANDS.iter().map(|b| (b.name, b.default_visible)) {
        assert_eq!(checked(cx, &crate::bands::band_command(band)), on, "{band} 처음 보임");
    }
    // 위쪽 주 도구 모음은 쓰지 않는다(2026-11-07) — 밴드는 편집기 도구 모음 줄(`md-etb-*`)에 작용한다
    assert!(!shown_on_toolbar(cx, &h, "file.new"), "주 도구 모음은 없다");
    run_command(cx, &h, "view.band_find");
    assert!(checked(cx, "view.band_find"));
    run_command(cx, &h, "view.band_file");
    assert!(!checked(cx, "view.band_file"));
    let g = cx.read(|cx| lumi_shell::shell_prefs(cx).toolbar.groups.clone());
    assert_eq!((g.get("find"), g.get("file")), (Some(&true), Some(&false)), "차이만 저장");
    for id in ["view.band_edit", "view.band_format", "view.band_heading", "view.band_list", "view.band_insert", "view.band_table", "view.band_view", "view.band_tools", "view.band_doc", "view.band_bookmark"] {
        let before = checked(cx, id);
        run_command(cx, &h, id);
        assert_ne!(checked(cx, id), before, "{id}");
        run_command(cx, &h, id);
    }
}

/// 원본 키 둘(Shortcuts.pas:355·523): 편집기에서 Ctrl+Shift+A = 조각 끼우기, Ctrl+, = 설정. 명령 찾기는 세 앱 공통 Ctrl+K(별칭 Ctrl+Shift+P).
#[gpui::test]
fn original_keys_for_snippet_and_settings(cx: &mut TestAppContext) {
    let h = start(cx);
    let keys = |cx: &mut TestAppContext, id: &str| -> Vec<String> {
        let id = id.to_string();
        cx.read(move |cx| lumi_shell::ActionRegistry::global(cx).get(&id).unwrap().keys().iter().filter(|k| k.context.is_none()).map(|k| k.keystrokes.clone()).collect())
    };
    assert_eq!(keys(cx, "app.command_palette"), ["secondary-shift-p", "secondary-k"], "명령 찾기 = 셸 공통 Ctrl+K(사용자 결정 2026-11-06), 별칭 Ctrl+Shift+P");
    assert_eq!(keys(cx, "edit.insert_snippet_file"), ["secondary-shift-a"]);
    assert_eq!(keys(cx, "app.settings"), ["secondary-,", "ctrl-alt-s"]);
    focus_editor(cx, &h);
    let got = press(cx, &h, "secondary-shift-a");
    assert!(got.contains(&action_name("edit.insert_snippet_file")), "{got:?}");
    assert!(dialog_open(cx, &h), "조각 고르기 창(원본 SnippetForm)");
    close_dialog(cx, &h);
    focus_editor(cx, &h);
    let got = press(cx, &h, "secondary-,");
    assert!(got.contains(&action_name("app.settings")), "{got:?}");
    close_dialog(cx, &h);
}

// ───────────────────────── 폼 넷 ─────────────────────────

/// ImageForm(삽입 > 그림, 저장된 문서)·SnippetForm(조각 끼우기)·QuickPick(문서로 가기)·UpdateDialog(새 판 알림)가 열린다.
#[gpui::test]
fn image_snippet_quickpick_and_update_forms_open(cx: &mut TestAppContext) {
    let h = start(cx);
    // 문서로 가기는 지금 문서 밖의 문서를 고른다 — 하나 더 둔다
    std::fs::write(h.work().join("other.md"), "다른 문서\n").unwrap();
    save_to(cx, &h, "img.md", "본문\n");
    focus_editor(cx, &h);
    let opens = |cx: &mut TestAppContext, what: &str| {
        assert!(dialog_open(cx, &h), "{what} 가 대화상자를 연다");
        close_dialog(cx, &h);
        focus_editor(cx, &h);
    };
    run_command(cx, &h, "insert.image");
    opens(cx, "ImageForm(insert.image)");
    run_command(cx, &h, "edit.insert_snippet_file");
    opens(cx, "SnippetForm(edit.insert_snippet_file)");
    run_command(cx, &h, "go.document");
    opens(cx, "QuickPick(go.document)");
    // 새 판 알림 창 자체(시험 진입점으로 연다 — 실제로는 패키지 밖(zip) 판만 띄운다, docs/93 M11)
    cx.update_window(h.window, |_, window, cx| crate::ext::update_ui::show_for_test("99.0.0", "## 새 판\n- 하나", window, cx)).unwrap();
    frame(cx, &h);
    assert!(dialog_open(cx, &h), "UpdateDialog");
    close_dialog(cx, &h);
}

// ───────────────────────── 시험 없던 명령 ─────────────────────────

/// 체크 표시가 있는 보기 명령: 한 번 = 뒤집힘, 두 번 = 제자리.
#[gpui::test]
fn view_toggles_flip_and_restore(cx: &mut TestAppContext) {
    let h = start(cx);
    focus_editor(cx, &h);
    // 실행은 글자 그대로의 ID 로(집계 스크립트가 센다), 판정은 한 곳
    let flipped = |cx: &mut TestAppContext, id: &str, before: bool| {
        assert_ne!(checked(cx, id), before, "{id}: 한 번 누르면 뒤집힌다");
    };
    let restored = |cx: &mut TestAppContext, id: &str, before: bool| {
        assert_eq!(checked(cx, id), before, "{id}: 두 번 누르면 제자리");
    };
    let b = checked(cx, "view.statusbar");
    run_command(cx, &h, "view.statusbar");
    flipped(cx, "view.statusbar", b);
    run_command(cx, &h, "view.statusbar");
    restored(cx, "view.statusbar", b);
    let b = checked(cx, "view.line_numbers");
    run_command(cx, &h, "view.line_numbers");
    flipped(cx, "view.line_numbers", b);
    run_command(cx, &h, "view.line_numbers");
    restored(cx, "view.line_numbers", b);
    let b = checked(cx, "view.heading_path");
    run_command(cx, &h, "view.heading_path");
    flipped(cx, "view.heading_path", b);
    run_command(cx, &h, "view.heading_path");
    restored(cx, "view.heading_path", b);
    let b = checked(cx, "view.folding");
    run_command(cx, &h, "view.folding");
    flipped(cx, "view.folding", b);
    run_command(cx, &h, "view.folding");
    restored(cx, "view.folding", b);
    let b = checked(cx, "view.preview_only");
    run_command(cx, &h, "view.preview_only");
    flipped(cx, "view.preview_only", b);
    run_command(cx, &h, "view.preview_only");
    restored(cx, "view.preview_only", b);
    let b = checked(cx, "tools.box_draw");
    run_command(cx, &h, "tools.box_draw");
    flipped(cx, "tools.box_draw", b);
    run_command(cx, &h, "tools.box_draw");
    restored(cx, "tools.box_draw", b);
    // 도구 창 켜기/끄기(탐색기·찾기): 보임이 뒤집힌다
    let shown = |cx: &mut TestAppContext, tab: &str| cx.read(|cx| lumi_shell::dock::is_shown(cx, tab));
    let e0 = shown(cx, crate::explorer::EXPLORER_TAB);
    run_command(cx, &h, "view.toggle_explorer");
    assert_ne!(shown(cx, crate::explorer::EXPLORER_TAB), e0, "탐색기 켜기/끄기");
    run_command(cx, &h, "view.toggle_explorer");
    let f0 = shown(cx, crate::find_panel::FIND_TAB);
    run_command(cx, &h, "view.toggle_find");
    assert_ne!(shown(cx, crate::find_panel::FIND_TAB), f0, "찾기 창 켜기/끄기");
    run_command(cx, &h, "view.toggle_find");
    focus_editor(cx, &h);
    // 접기 넷: 글을 바꾸지 않는다
    set_text(cx, &h, "# a\nx\n## b\ny\n# c\nz\n", 0..0);
    run_command(cx, &h, "view.fold_current");
    run_command(cx, &h, "view.unfold_current");
    run_command(cx, &h, "view.fold_all");
    run_command(cx, &h, "view.unfold_all");
    assert_eq!(text(cx), "# a\nx\n## b\ny\n# c\nz\n", "접기는 글을 바꾸지 않는다");
    let size = |cx: &mut TestAppContext| cx.read(|cx| { let a = &lumi_shell::shell_prefs(cx).appearance; (a.ui_font_size, a.editor_font_size) });
    let before = size(cx);
    run_command(cx, &h, "view.zoom_out");
    assert!(size(cx) < before || size(cx).1 < before.1 || size(cx).0 < before.0, "축소: {before:?} → {:?}", size(cx));
    run_command(cx, &h, "view.zoom_reset");
}

/// 편집 명령: 모두 고르기·잘라내기·붙여넣기·지우기·다시 실행·코드로 붙여넣기.
#[gpui::test]
fn edit_clipboard_commands_run(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "abc def", 0..0);
    focus_editor(cx, &h);
    run_command(cx, &h, "edit.select_all");
    let e = editor(cx);
    assert_eq!(cx.read(|cx| e.read(cx).selected_range()), 0..7);
    run_command(cx, &h, "edit.cut");
    assert_eq!(text(cx), "");
    assert_eq!(clipboard(cx), "abc def");
    run_command(cx, &h, "edit.paste");
    assert_eq!(text(cx), "abc def");
    set_text(cx, &h, "abc def", 0..4);
    run_command(cx, &h, "edit.delete");
    assert_eq!(text(cx), "def");
    set_text(cx, &h, "abc", 0..3);
    run_command(cx, &h, "format.bold");
    run_command(cx, &h, "edit.undo");
    assert_eq!(text(cx), "abc");
    run_command(cx, &h, "edit.redo");
    assert_eq!(text(cx), "**abc**");
    cx.update(|cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string("x = 1".into())));
    set_text(cx, &h, "", 0..0);
    run_command(cx, &h, "edit.paste_as_code");
    assert!(text(cx).contains("```") && text(cx).contains("x = 1"), "{:?}", text(cx));
}

/// 상용구·사용자 정보 넣기 명령은 뺐다(2026-11-06 사용자 결정): 레지스트리·메뉴에 다시 생기지 않는다.
#[test]
fn phrase_and_user_info_commands_are_gone() {
    process_setup();
    let reg = build_registry().unwrap();
    for id in [
        "edit.insert_phrase",
        "edit.phrase_from_selection",
        "tools.phrases",
        "edit.user_name",
        "edit.user_org",
        "edit.user_email",
        "edit.user_signature",
        "settings.user_info",
    ] {
        assert!(reg.get(id).is_none(), "{id}");
    }
}

/// 이동 명령: 이전 제목·문제 다음/이전·북마크 넣기/이전/지우기·다음/이전 문서.
#[gpui::test]
fn go_commands_move_the_caret(cx: &mut TestAppContext) {
    let h = start(cx);
    let body = "# a\nx\n# b\ny\n";
    set_text(cx, &h, body, body.len()..body.len());
    focus_editor(cx, &h);
    run_command(cx, &h, "go.heading_prev");
    assert_eq!(caret_line(cx), 2, "이전 제목 # b");
    // 문제(MD018 `#제목` 띄어쓰기 없음) 줄 1·3
    set_text(cx, &h, "ok\n#bad\nok\n#bad2\n", 0..0);
    run_command(cx, &h, "go.problem_next");
    assert_eq!(caret_line(cx), 1);
    run_command(cx, &h, "go.problem_next");
    assert_eq!(caret_line(cx), 3);
    run_command(cx, &h, "go.problem_prev");
    assert_eq!(caret_line(cx), 1);
    // 북마크
    set_text(cx, &h, "l0\nl1\nl2\nl3\n", 0..0);
    run_command(cx, &h, "go.bookmark_toggle");
    set_text(cx, &h, "l0\nl1\nl2\nl3\n", 9..9);
    run_command(cx, &h, "go.bookmark_toggle");
    let e = editor(cx);
    let lines = |cx: &mut TestAppContext| cx.read(|cx| e.read(cx).bookmarks().iter().map(|b| b.line).collect::<Vec<_>>());
    assert_eq!(lines(cx), [0, 3]);
    run_command(cx, &h, "go.bookmark_prev");
    assert_eq!(caret_line(cx), 0, "이전 북마크");
    run_command(cx, &h, "go.bookmark_clear");
    assert!(lines(cx).is_empty(), "모두 지우기");
    // 다음·이전 문서
    let a = area(cx);
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.add_new(window, cx))).unwrap();
    frame(cx, &h);
    let sel = |cx: &mut TestAppContext| cx.read(|cx| a.read(cx).selected_index());
    let at = sel(cx);
    run_command(cx, &h, "go.next_document");
    assert_ne!(sel(cx), at);
    run_command(cx, &h, "go.prev_document");
    assert_eq!(sel(cx), at);
}

/// 파일 명령: 모두 저장·문서 주소 복사·에이전트에 참조 보내기(클립보드).
#[gpui::test]
fn file_commands_save_all_and_copy_references(cx: &mut TestAppContext) {
    let h = start(cx);
    let p1 = save_to(cx, &h, "one.md", "1\n");
    set_text(cx, &h, "1 고침\n", 0..0);
    let p2 = save_to(cx, &h, "two.md", "2\n");
    set_text(cx, &h, "2 고침\n", 0..0);
    run_command(cx, &h, "file.save_all");
    assert_eq!(std::fs::read_to_string(&p1).unwrap().replace("\r\n", "\n"), "1 고침\n");
    assert_eq!(std::fs::read_to_string(&p2).unwrap().replace("\r\n", "\n"), "2 고침\n");
    run_command(cx, &h, "file.copy_doc_uri");
    assert!(clipboard(cx).starts_with("lumimd://"), "{}", clipboard(cx));
    run_command(cx, &h, "edit.send_to_agent");
    assert!(clipboard(cx).contains("two.md"), "{}", clipboard(cx));
}

/// 표·코드 명령: 표 줄이기·JSON 정돈/한 줄로·박스 트리.
#[gpui::test]
fn table_and_code_commands_change_the_text(cx: &mut TestAppContext) {
    let h = start(cx);
    focus_editor(cx, &h);
    // 맞춘 표(줄 폭 같음)를 줄이면 칸 채움이 빠진다
    set_text(cx, &h, "|a|bbbb|\n|-|-|\n|ccc|d|\n", 1..1);
    run_command(cx, &h, "table.fit");
    let fitted = text(cx);
    set_text(cx, &h, &fitted, 1..1);
    run_command(cx, &h, "table.compact");
    assert_ne!(text(cx), fitted, "표 줄이기");
    assert!(text(cx).len() < fitted.len() && text(cx).contains("bbbb") && text(cx).contains("ccc"), "{:?}", text(cx));
    let json = "{\"a\":1,\"b\":[1,2]}";
    set_text(cx, &h, json, 0..json.len());
    run_command(cx, &h, "edit.code_format");
    let pretty = text(cx);
    assert!(pretty.contains('\n'), "정돈: {pretty:?}");
    let all = pretty.len();
    set_text(cx, &h, &pretty, 0..all);
    run_command(cx, &h, "edit.code_minify");
    assert!(!text(cx).trim_end().contains('\n'), "한 줄로: {:?}", text(cx));
    // 박스 트리: 캐럿이 ```boxtree 블록 안이면 들여쓰기에 연결선을 그린다
    let tree = "```boxtree\nroot\n  child\n    leaf\n```\n";
    set_text(cx, &h, tree, 12..12);
    run_command(cx, &h, "tools.box_tree");
    assert!(text(cx).contains('└') || text(cx).contains('├'), "박스 트리: {:?}", text(cx));
}

/// 창·나누기: 그룹 나누기(아래) → 다른 그룹으로 옮기기, 편집기 좌우 나누기 → 해제.
#[gpui::test]
fn split_commands_run(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor"); // 문서 나누기는 편집기 단독 보기에서만
    let a = area(cx);
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.add_new(window, cx))).unwrap();
    frame(cx, &h);
    run_command(cx, &h, "window.split_down");
    assert!(cx.read(|cx| a.read(cx).is_split()), "그룹 나누기");
    run_command(cx, &h, "window.move_to_other_group");
    let t = active_tab(cx);
    run_command(cx, &h, "view.split_right");
    assert!(cx.read(|cx| t.read(cx).split.is_split()), "편집기 좌우 나누기");
    run_command(cx, &h, "view.unsplit");
    assert!(!cx.read(|cx| t.read(cx).split.is_split()));
}

/// 도움말·대화상자 명령: Markdown 안내·단축키 쪽(도움말 창), 스크립트 관리.
#[gpui::test]
fn help_and_manager_commands_open_dialogs(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "자주 쓰는 말", 0..18);
    focus_editor(cx, &h);
    let opens = |cx: &mut TestAppContext, what: &str| {
        assert!(dialog_open(cx, &h), "{what}");
        close_dialog(cx, &h);
        focus_editor(cx, &h);
    };
    // Markdown 안내·단축키 쪽은 같은 도움말 창(별도 창)의 쪽으로 열린다 — 창은 하나, 쪽만 바뀐다
    run_command(cx, &h, "help.markdown_guide");
    settle(cx, &h);
    let guide = cx.read(|cx| crate::ext::help::open_page_for_test(cx));
    assert_eq!(guide, crate::ext::help::page_of_link("52-markdown.md"), "Markdown 안내 쪽");
    run_command(cx, &h, "help.shortcuts");
    settle(cx, &h);
    assert_eq!(cx.read(|cx| crate::ext::help::open_page_for_test(cx)), Some(crate::ext::help::pages().len()), "단축키 쪽");
    assert!(!dialog_open(cx, &h), "주 창에는 대화상자가 없다");
    cx.update(|cx| crate::ext::help::close_for_test(cx));
    let _ = &opens;
    // 스크립트 관리 도구 창은 재설계 전까지 막아 둠(`ext::SCRIPTS_ENABLED`) — 다시 켤 때 이 확인을 되살린다
}

/// 마지막 편집 자리(원본 GoToLastEdit)·쪽지로 떼어 내기(이름 창)·업데이트 확인(저장소 없음 = 알림만)·명령 팔레트·찾기 이전/바꾸기.
#[gpui::test]
fn remaining_edit_and_app_commands_run(cx: &mut TestAppContext) {
    // zip 판(업데이트 확인 명령이 있다)
    let _zip = crate::package::set_desktop_integration_for_test(true);
    let h = start(cx);
    focus_editor(cx, &h);
    set_text(cx, &h, "aaa\nbbb\nccc\n", 0..3);
    run_command(cx, &h, "format.bold");
    let e = editor(cx);
    let end = text(cx).len();
    cx.update(|cx| e.update(cx, |e, cx| e.set_selected_range(end..end, cx)));
    frame(cx, &h);
    assert_eq!(caret_line(cx), 3);
    run_command(cx, &h, "go.last_edit");
    assert_eq!(caret_line(cx), 0, "마지막 편집 자리(첫 줄)로");
    // 쪽지로 떼어 내기: 저장된 문서에서 고른 글 → 이름 창
    save_to(cx, &h, "note.md", "# 제목\n떼어 낼 글\n");
    focus_editor(cx, &h);
    set_text(cx, &h, "# 제목\n떼어 낼 글\n", 0..9);
    run_command(cx, &h, "edit.extract_note");
    assert!(dialog_open(cx, &h), "쪽지 이름 창");
    close_dialog(cx, &h);
    // 명령 팔레트(셸 대화상자)
    run_command(cx, &h, "app.command_palette");
    assert!(dialog_open(cx, &h), "명령 팔레트");
    close_dialog(cx, &h);
    // 업데이트 확인: 저장소가 비면 알림만(네트워크 없음). 스토어 판에 없는 것은 `store_build_has_store_update_item_only`
    set_prefs(cx, &h, |p| p.ext.update.github_repo.clear());
    let n = tab_count(cx);
    run_command(cx, &h, "help.check_update");
    assert!(!dialog_open(cx, &h) && tab_count(cx) == n);
    // 찾기 이전·바꾸기: 글을 바꾸지 않는다
    focus_editor(cx, &h);
    set_text(cx, &h, "ab ab ab", 8..8);
    run_command(cx, &h, "edit.find_previous");
    run_command(cx, &h, "edit.replace");
    assert_eq!(text(cx), "ab ab ab");
}

/// 묶음 풀기(원본 UnpackBundle): 묶음이 아닌 문서에서는 알리고 아무것도 바꾸지 않는다(거절 경로).
#[gpui::test]
fn unpack_bundle_refuses_a_plain_document(cx: &mut TestAppContext) {
    let h = start(cx);
    let path = save_to(cx, &h, "plain.md", "본문\n");
    let n = tab_count(cx);
    run_command(cx, &h, "file.unpack_bundle");
    assert_eq!(tab_count(cx), n);
    assert_eq!(text(cx), "본문\n");
    assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1, "새 파일을 만들지 않는다");
}

/// 앱 안 업데이트는 실행 때 고른다(`package::updater_enabled`, 2026-11-22): zip 판은 `help.check_update`(도움말 메뉴)가
/// 있고 스토어 메뉴 항목 `help.store_update` 는 없다. 스토어 판은 그 반대.
#[gpui::test]
fn zip_build_has_check_update_only(cx: &mut TestAppContext) {
    let has = |cx: &mut TestAppContext, id: &str| cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get(id).is_some());
    let _zip = crate::package::set_desktop_integration_for_test(true);
    let _h = start(cx);
    assert!(has(cx, "help.check_update"));
    assert!(!has(cx, "help.store_update"), "zip 판에는 스토어 업데이트 항목이 없다");
}

/// 스토어 판(패키지 실행): 스토어 업데이트 항목만 있고 앱 안 업데이트 명령은 없다.
#[gpui::test]
fn store_build_has_store_update_item_only(cx: &mut TestAppContext) {
    let has = |cx: &mut TestAppContext, id: &str| cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get(id).is_some());
    let _store = crate::package::set_desktop_integration_for_test(false);
    let _h = start(cx);
    assert!(!has(cx, "help.check_update"));
    assert!(has(cx, "help.store_update"));
}
