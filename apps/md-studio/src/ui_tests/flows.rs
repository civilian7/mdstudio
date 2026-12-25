//! 명령 흐름: 메뉴·팔레트와 같은 경로(`lumi_shell::dispatch`)로 명령을 보내 실제 앱 상태가 바뀌는지 본다.

use super::*;
#[allow(unused_imports)]
use gpui::AppContext as _;

/// 서식 명령 18개가 각각 편집기 글에 적용된다(빈 문서의 `글` 한 줄을 골라서 — 실행 취소 한 번 단위).
#[gpui::test]
fn format_commands_apply_to_the_editor(cx: &mut TestAppContext) {
    let h = start(cx);
    // (명령, 고른 `abc` 에서 기대하는 결과 — 포함 검사)
    let cases: &[(&str, &str)] = &[
        ("format.bold", "**abc**"),
        ("format.italic", "*abc*"),
        ("format.strike", "~~abc~~"),
        ("format.code", "`abc`"),
        ("format.link", "[abc]("),
        ("format.paragraph", "abc"),
        ("format.h1", "# abc"),
        ("format.h2", "## abc"),
        ("format.h3", "### abc"),
        ("format.h4", "#### abc"),
        ("format.h5", "##### abc"),
        ("format.h6", "###### abc"),
        ("format.bullet", "- abc"),
        ("format.ordered", "1. abc"),
        ("format.task", "- [ ] abc"),
        ("format.quote", "> abc"),
        ("format.code_block", "```"),
        ("format.rule", "---"),
    ];
    let mut wrong = Vec::new();
    for (id, want) in cases {
        set_text(cx, &h, "abc", 0..3);
        run_command(cx, &h, id);
        let got = text(cx);
        let changed = got != "abc" || *id == "format.paragraph";
        if !got.contains(want) || !changed {
            wrong.push(format!("{id}: {got:?} (기대 {want:?})"));
        }
    }
    assert!(wrong.is_empty(), "서식 명령 결과:\n{}", wrong.join("\n"));
    // 제목 → 문단(서식 걷어내기)
    set_text(cx, &h, "## abc", 3..6);
    run_command(cx, &h, "format.paragraph");
    assert_eq!(text(cx), "abc");
}

/// 새 문서 → 글 → 저장(다른 이름으로: 경로 대화상자) → 파일 내용(새 문서 = BOM 없음·CRLF) → 고치고 닫기 → 저장 확인 → 다시 열기.
#[gpui::test]
fn save_close_and_reopen_round_trip(cx: &mut TestAppContext) {
    let h = start(cx);
    let path = h.work().join("새 문서.md");
    set_text(cx, &h, "# 제목\n\n본문 한 줄\n", 0..0);
    assert!(tab_dirty(cx), "고친 문서는 수정됨");
    run_command(cx, &h, "file.save");
    assert!(cx.did_prompt_for_new_path(), "경로 없는 문서 저장은 경로를 묻는다");
    let p = path.clone();
    cx.simulate_new_path_selection(move |_| Some(p));
    wait_until(cx, "저장", |_| path.is_file());
    frame(cx, &h);
    let bytes = read_bytes(&path);
    assert!(!bytes.starts_with(&[0xEF, 0xBB, 0xBF]), "새 문서는 BOM 없음");
    let s = String::from_utf8(bytes).unwrap();
    assert_eq!(s, "# 제목\r\n\r\n본문 한 줄\r\n", "새 문서는 CRLF");
    assert!(!tab_dirty(cx), "저장 뒤 수정됨 아님");
    assert_eq!(tab_title(cx), "새 문서.md");

    // 고친 뒤 닫기 → 저장 확인 대화상자 → [저장] → 닫힘 + 파일에 반영
    set_text(cx, &h, "# 제목\n\n둘째\n", 0..0);
    run_command(cx, &h, "file.close");
    assert!(dialog_open(cx, &h), "수정된 문서 닫기는 묻는다");
    focus_dialog_default_and_enter(cx, &h);
    wait_until(cx, "저장 후 닫힘", |cx| tab_count(cx) == 0);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "# 제목\r\n\r\n둘째\r\n");

    // 다시 열기(열기 대화상자)
    run_command(cx, &h, "file.open");
    assert!(cx.did_prompt_for_paths(), "열기는 경로를 묻는다");
    let p = path.clone();
    cx.simulate_path_prompt_response(move |_| Some(vec![p]));
    wait_until(cx, "열림", |cx| tab_count(cx) == 1);
    assert_eq!(text(cx), "# 제목\n\n둘째\n", "편집기 글은 LF");
    assert!(!tab_dirty(cx), "열자마자 수정됨이 아니다");
}

/// 처음 초점이 저장 확인의 기본 단추에 있을 때 Enter = 저장(대화상자 규칙: 저장 확인 Enter = 저장).
fn focus_dialog_default_and_enter(cx: &mut TestAppContext, h: &Harness) {
    let got = press(cx, h, "enter");
    let _ = got;
    settle(cx, h);
}

/// BOM 과 LF 를 쓴 파일은 저장해도 그대로(keep 정책).
#[gpui::test]
fn open_keeps_bom_and_line_endings_on_save(cx: &mut TestAppContext) {
    let h = start(cx);
    let path = h.work().join("bom.md");
    std::fs::write(&path, b"\xEF\xBB\xBFline1\nline2\n").unwrap();
    let a = area(cx);
    let p = path.clone();
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![p], window, cx))).unwrap();
    frame(cx, &h);
    assert_eq!(text(cx), "line1\nline2\n");
    set_text(cx, &h, "line1\nline2\nline3\n", 0..0);
    run_command(cx, &h, "file.save");
    wait_until(cx, "저장", |_| std::fs::read(&path).unwrap().ends_with(b"line3\n"));
    assert_eq!(read_bytes(&path), b"\xEF\xBB\xBFline1\nline2\nline3\n");
}

/// 찾기(Ctrl+F 명령)가 편집기 찾기 패널을 열고, 다음 찾기가 일치를 고른다. 줄로 이동 대화상자는 입력 → Enter 로 그 줄로 간다.
#[gpui::test]
fn find_and_go_to_line(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "one\ntwo\nthree two\nfour\n", 0..0);
    focus_editor(cx, &h);
    run_command(cx, &h, "edit.find");
    let open = { let e = editor(cx); cx.read(|cx| e.read(cx).search_session().open) };
    assert!(open, "찾기 패널이 열린다");
    cx.simulate_input(h.window, "two");
    frame(cx, &h);
    focus_editor(cx, &h);
    run_command(cx, &h, "edit.find_next");
    let sel = { let e = editor(cx); cx.read(|cx| e.read(cx).selected_range()) };
    let t = text(cx);
    assert_eq!(&t[sel.clone()], "two", "다음 찾기가 일치를 고른다: {sel:?}");

    // 줄로 이동: 대화상자 입력란에 4 → Enter
    focus_editor(cx, &h);
    run_command(cx, &h, "go.line");
    assert!(dialog_open(cx, &h), "줄로 이동 대화상자");
    cx.simulate_keystrokes(h.window, "secondary-a");
    cx.simulate_input(h.window, "4");
    press(cx, &h, "enter");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h), "Enter 로 닫힘");
    let caret = { let e = editor(cx); cx.read(|cx| e.read(cx).cursor()) };
    let line = t[..caret.min(t.len())].matches('\n').count();
    assert_eq!(line, 3, "4번째 줄(0부터 3)로 간다: 캐럿 {caret}");
}

/// 목차 도구 창이 지금 문서의 제목을 따라간다(글을 바꾸면 다시 훑는다).
#[gpui::test]
fn outline_follows_headings(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.toggle_outline");
    set_text(cx, &h, "# 하나\n\n## 둘\n\n본문\n", 0..0);
    frame(cx, &h);
    let o = outline(cx);
    // 묶음 머리 줄(2026-11-07 `목차`·`그림`·`표`)은 빼고 제목만
    let titles = |cx: &mut TestAppContext| {
        cx.read(|cx| {
            o.read(cx)
                .rows()
                .iter()
                .filter(|r| !matches!(r.kind, md_studio_structure::outline::RowKind::Group(_)))
                .map(|r| r.text.clone())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(titles(cx), vec!["하나".to_string(), "둘".to_string()]);
    set_text(cx, &h, "# 하나\n\n## 둘\n\n### 셋\n", 0..0);
    frame(cx, &h);
    assert_eq!(titles(cx), vec!["하나".to_string(), "둘".to_string(), "셋".to_string()]);
}

/// 다음/이전 제목 명령이 캐럿을 제목 줄로 옮긴다.
#[gpui::test]
fn heading_navigation_moves_caret(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# a\ntext\n## b\ntext\n", 0..0);
    focus_editor(cx, &h);
    run_command(cx, &h, "go.heading_next");
    let caret = { let e = editor(cx); cx.read(|cx| e.read(cx).cursor()) };
    let t = text(cx);
    assert!(t[caret..].starts_with("## b") || t[..caret].ends_with("\n") && t[caret..].starts_with("## b"), "캐럿 {caret}: {:?}", &t[caret..]);
}

/// 새 문서·탭 닫기(수정 안 함 = 묻지 않음)·모두 닫기.
#[gpui::test]
fn new_and_close_documents(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "file.new");
    run_command(cx, &h, "file.new");
    assert_eq!(tab_count(cx), 3);
    run_command(cx, &h, "file.close");
    assert_eq!(tab_count(cx), 2, "수정 안 한 새 문서는 묻지 않고 닫힌다");
    assert!(!dialog_open(cx, &h));
    run_command(cx, &h, "tabs.close_all");
    settle(cx, &h);
    assert_eq!(tab_count(cx), 0);
    run_command(cx, &h, "file.new");
    assert_eq!(tab_count(cx), 1);
}

/// 탐색기: 폴더를 뿌리로 열고 문서를 열기 명령으로 연다.
#[gpui::test]
fn explorer_opens_a_document(cx: &mut TestAppContext) {
    let h0 = tempfile::tempdir().unwrap();
    let root = h0.path().to_path_buf();
    std::fs::write(root.join("a.md"), "# 탐색기\n").unwrap();
    let r = root.display().to_string();
    let h = start_with(cx, move |p| p.files.roots = vec![r]);
    let a = area(cx);
    let path = root.join("a.md");
    // 탐색기의 열기 처리와 같은 경로(파일 하나 열기)
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![path.clone()], window, cx))).unwrap();
    frame(cx, &h);
    assert_eq!(text(cx), "# 탐색기\n");
    // 같은 파일을 다시 열면 그 탭으로(새 탭 아님)
    let n = tab_count(cx);
    let path = root.join("a.md");
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![path], window, cx))).unwrap();
    frame(cx, &h);
    assert_eq!(tab_count(cx), n);
}

/// 표: 표 맞추기 → 탭 구분 텍스트로 복사.
#[gpui::test]
fn table_commands_paste_fit_and_copy(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "", 0..0);
    focus_editor(cx, &h);
    // 맞추기: 칸 폭이 같아진다
    set_text(cx, &h, "|a|bbbb|\n|-|-|\n|ccc|d|\n", 1..1);
    run_command(cx, &h, "table.fit");
    let t = text(cx);
    let widths: Vec<usize> = t.lines().map(|l| l.chars().count()).collect();
    assert!(widths.windows(2).all(|w| w[0] == w[1]), "맞춘 표는 줄 폭이 같다: {t:?}");
    run_command(cx, &h, "table.copy_tsv");
    let clip = cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
    assert!(clip.contains("a\tbbbb") && clip.contains("ccc\td"), "탭 구분: {clip:?}");
}

/// 1×1 PNG.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F, 0x15, 0xC4, 0x89,
    0, 0, 0, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0, 1, 0, 0, 5, 0, 1, 0x0D, 0x0A, 0x2D, 0xB4, 0, 0, 0, 0, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42,
    0x60, 0x82,
];

/// 그림 붙여넣기: 클립보드 그림 → `<문서>.assets/<문서>_0001.png` + 마크다운 그림 줄.
#[gpui::test]
fn paste_image_saves_asset_and_inserts_markdown(cx: &mut TestAppContext) {
    let h = start(cx);
    let doc = save_to(cx, &h, "그림.md", "글\n");
    set_text(cx, &h, "글\n", 4..4);
    cx.write_to_clipboard(gpui::ClipboardItem::new_image(&gpui::Image::from_bytes(gpui::ImageFormat::Png, PNG.to_vec())));
    run_command(cx, &h, "insert.paste_image");
    settle(cx, &h);
    let assets = doc.with_extension("assets");
    let saved: Vec<String> = std::fs::read_dir(&assets).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default();
    assert_eq!(saved.len(), 1, "그림 파일 하나: {saved:?} ({})", assets.display());
    assert!(saved[0].ends_with(".png"), "{saved:?}");
    let t = text(cx);
    assert!(t.contains("![") && t.contains(&saved[0]), "그림 줄: {t:?}");
}

/// 내보내기: HTML·PDF 파일이 만들어진다(경로 대화상자 → 배경 작업).
#[gpui::test]
fn export_html_and_pdf_write_files(cx: &mut TestAppContext) {
    let h = start(cx);
    save_to(cx, &h, "내보내기.md", "# 제목\n\n본문 **굵게**\n\n| a | b |\n|---|---|\n| 1 | 2 |\n");
    let cases: [(&str, &str, &[u8]); 2] = [("file.export_html", "html", b"<"), ("file.export_pdf", "pdf", b"%PDF")];
    for (id, ext, magic) in cases {
        // 갈래별 명령은 내보내기 대화상자를 그 갈래로 연다(저장 창 없이 문서 폴더에 `문서명.확장자`) — Enter 로 바로 쓴다
        let out = h.work().join(format!("내보내기.{ext}"));
        run_command(cx, &h, id);
        assert!(!cx.did_prompt_for_new_path(), "{id}: OS 저장 창을 띄우지 않는다");
        press(cx, &h, "enter");
        wait_until(cx, id, |_| std::fs::metadata(&out).map(|m| m.len() > 0).unwrap_or(false));
        let bytes = read_bytes(&out);
        assert!(bytes.windows(magic.len()).take(200).any(|w| w == magic), "{id}: 머리 {:?}", String::from_utf8_lossy(&bytes[..bytes.len().min(80)]));
        if ext == "html" {
            let s = String::from_utf8_lossy(&bytes);
            assert!(s.contains("<strong>굵게</strong>") && s.contains("<table"), "{id}: 본문");
        }
    }
}

/// 편집 그룹: 오른쪽으로 나누기 → 둘 → 다음 그룹으로 → 병합.
#[gpui::test]
fn editor_groups_split_and_join(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "file.new");
    assert_eq!(tab_count(cx), 2);
    let a = area(cx);
    run_command(cx, &h, "window.split_right");
    assert!(cx.read(|cx| a.read(cx).is_split()), "그룹 둘");
    run_command(cx, &h, "window.focus_next_group");
    run_command(cx, &h, "window.join_groups");
    assert!(!cx.read(|cx| a.read(cx).is_split()), "병합");
    assert_eq!(tab_count(cx), 2, "탭은 그대로");
}

/// 편집기 나누기: 둘째 칸이 생기고(일하던 칸 = 둘째), 둘째 칸에 친 글이 주 칸에도 보이며, 해제하면 주 칸 하나.
#[gpui::test]
fn editor_split_mirrors_text(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor"); // 문서 나누기는 편집기 단독 보기에서만
    set_text(cx, &h, "abc", 3..3);
    run_command(cx, &h, "view.split_down");
    let t = active_tab(cx);
    let (active, primary) = cx.read(|cx| (t.read(cx).editor().clone(), t.read(cx).primary_editor().clone()));
    assert_ne!(active, primary, "나뉘면 일하던 칸은 둘째 칸");
    cx.update_window(h.window, |_, window, cx| {
        active.update(cx, |e, cx| {
            e.set_selected_range(3..3, cx);
            e.focus(window, cx);
        })
    })
    .unwrap();
    cx.simulate_input(h.window, "XY");
    frame(cx, &h);
    assert_eq!(cx.read(|cx| primary.read(cx).value().to_string()), "abcXY", "주 칸이 같은 글");
    run_command(cx, &h, "view.unsplit");
    let (active, primary) = cx.read(|cx| (t.read(cx).editor().clone(), t.read(cx).primary_editor().clone()));
    assert_eq!(active, primary, "해제하면 주 칸 하나");
    assert_eq!(text(cx), "abcXY");
}

fn active_tab_path(a: &Entity<DocArea>, cx: &gpui::App) -> Option<PathBuf> {
    a.read(cx).active_tab().and_then(|t| t.read(cx).path().map(PathBuf::from))
}

/// 세션: 연 파일·고른 탭을 저장하고 모두 닫은 뒤 되살린다. 세션 복원은 설정 없이 늘 켜져 있다(2026-11-06).
#[gpui::test]
fn session_save_and_restore(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "file.close");
    let b_path = save_to(cx, &h, "b.md", "# b\n");
    let a_path = save_to(cx, &h, "a.md", "# a\n");
    let a2 = area(cx);
    assert_eq!(tab_count(cx), 2);
    cx.update(|cx| crate::area::save_session_now(cx));
    let session = crate::data_dir().expect("데이터 폴더").join(md_studio_files::session::SESSION_FILE);
    assert!(session.is_file(), "세션 파일: {}", session.display());
    run_command(cx, &h, "tabs.close_all");
    settle(cx, &h);
    assert_eq!(tab_count(cx), 0);
    let restored = cx.update_window(h.window, |_, window, cx| a2.update(cx, |a, cx| crate::area::restore_session(a, window, cx))).unwrap();
    frame(cx, &h);
    assert!(restored, "되살림");
    let paths: Vec<PathBuf> = cx.read(|cx| a2.read(cx).tabs().iter().filter_map(|t| t.read(cx).path().map(PathBuf::from)).collect());
    assert_eq!(paths, vec![b_path, a_path.clone()], "같은 탭 차례");
    assert_eq!(cx.read(|cx| active_tab_path(&a2, cx)), Some(a_path), "고른 탭");
}

/// 설정 바꾸기(보기 > 자동 줄 바꿈 체크 명령)가 설정 파일(config.toml)에 저장된다. 설정 대화상자도 열린다.
#[gpui::test]
fn toggling_a_view_setting_is_saved(cx: &mut TestAppContext) {
    let h = start(cx);
    let before = cx.read(|cx| lumi_shell::app_prefs::<Prefs>(cx).unwrap().view.soft_wrap);
    run_command(cx, &h, "view.word_wrap");
    let after = cx.read(|cx| lumi_shell::app_prefs::<Prefs>(cx).unwrap().view.soft_wrap);
    assert_ne!(before, after);
    cx.update(lumi_shell::flush_prefs);
    let toml = std::fs::read_to_string(h.dir.path().join("config.toml")).unwrap_or_default();
    assert!(toml.contains(&format!("soft_wrap = {after}")), "config.toml: {toml}");
    run_command(cx, &h, "app.settings");
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "설정 대화상자");
    close_dialog(cx, &h);
}

/// F1: 편집기에서 누르면 사용 설명서가 열린다. 정보 대화상자도 열리고 Esc 로 닫힌다.
#[gpui::test]
fn f1_opens_help_and_about_opens(cx: &mut TestAppContext) {
    let h = start(cx);
    focus_editor(cx, &h);
    press(cx, &h, "f1");
    settle(cx, &h);
    // 사용 설명서는 대화상자가 아니라 별도 창으로 뜬다(주 창은 그대로 쓸 수 있다)
    assert!(!dialog_open(cx, &h), "주 창에 대화상자가 뜨지 않는다");
    assert!(cx.read(|cx| crate::ext::help::open_page_for_test(cx)).is_some(), "도움말 창");
    cx.update(|cx| crate::ext::help::close_for_test(cx));
    settle(cx, &h);
    assert!(cx.read(|cx| crate::ext::help::open_page_for_test(cx)).is_none());
    run_command(cx, &h, "app.about");
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "정보 대화상자");
    press(cx, &h, "escape");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
}

/// 글을 고른 채 백틱·`*`·괄호를 치면 선택을 감싸고(원래 글은 그대로 선택), 같은 글자를 또 치면 한 겹 더 감싼다. 실행 취소 한 번에 돌아간다.
#[gpui::test]
fn typing_an_opener_over_a_selection_wraps_it(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "abc def\n", 4..7);
    focus_editor(cx, &h);
    cx.simulate_input(h.window, "`");
    assert_eq!(text(cx), "abc `def`\n");
    cx.simulate_input(h.window, "`");
    assert_eq!(text(cx), "abc ``def``\n", "같은 글자를 또 치면 한 겹 더");
    let sel = { let e = editor(cx); cx.read(|cx| e.read(cx).selected_range()) };
    assert_eq!(&text(cx)[sel], "def", "원래 글이 그대로 선택돼 있다");
    cx.simulate_input(h.window, "(");
    assert_eq!(text(cx), "abc ``(def)``\n");
}

/// 편집기에서 글자를 두 번 누르면 그 낱말이 선택된다(한글 포함).
#[gpui::test]
fn double_click_selects_the_word(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, VisualTestContext};
    let h = start(cx);
    set_text(cx, &h, "hello 한글단어 world\n", 0..0);
    frame(cx, &h);
    focus_editor(cx, &h);
    let e = editor(cx);
    let r = cx.read(|cx| e.read(cx).range_to_bounds(&(8..11))).expect("글 자리");
    let pos = r.center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    for n in 1..=2 {
        vcx.simulate_event(MouseDownEvent { button: MouseButton::Left, position: pos, modifiers: Modifiers::none(), click_count: n, first_mouse: false });
        vcx.simulate_event(MouseUpEvent { button: MouseButton::Left, position: pos, modifiers: Modifiers::none(), click_count: n });
    }
    drop(vcx);
    let sel = cx.read(|cx| e.read(cx).selected_range());
    assert_eq!(&text(cx)[sel], "한글단어", "더블클릭 = 낱말 선택");
}

/// 서식 > 코드: 고른 글·캐럿 낱말을 백틱으로 감싼다(메뉴 명령 경유).
#[gpui::test]
fn code_format_command_wraps_with_backticks(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "abc def\n", 4..7);
    focus_editor(cx, &h);
    run_command(cx, &h, "format.code");
    assert_eq!(text(cx), "abc `def`\n");
    set_text(cx, &h, "abc 한글단어 x\n", 6..6);
    focus_editor(cx, &h);
    run_command(cx, &h, "format.code");
    assert_eq!(text(cx), "abc `한글단어` x\n");
}

/// 상태 표시줄 `파일명 > 제목 > 제목`의 각 부분을 누르면 그 위치로 간다.
#[gpui::test]
fn status_breadcrumb_parts_jump_to_their_place(cx: &mut TestAppContext) {
    use gpui::{Modifiers, VisualTestContext};
    let h = start(cx);
    let doc = "# 큰제목
본문
## 작은제목
더 많은 본문
";
    set_text(cx, &h, doc, doc.len()..doc.len());
    focus_editor(cx, &h);
    if !cx.read(|cx| lumi_shell::shell_prefs(cx).layout.statusbar) {
        run_command(cx, &h, "view.statusbar");
    }
    frame(cx, &h);
    frame(cx, &h);
    let click = |cx: &mut TestAppContext, sel: &'static str| {
        let at = VisualTestContext::from_window(h.window, cx).debug_bounds(sel).unwrap_or_else(|| panic!("없음: {sel}")).center();
        VisualTestContext::from_window(h.window, cx).simulate_click(at, Modifiers::none());
        frame(cx, &h);
    };
    let e = editor(cx);
    click(cx, "md-crumb-2");
    let caret = cx.read(|cx| e.read(cx).cursor());
    assert_eq!(&doc[caret..caret + 3], "## ", "작은제목 줄로 간다");
    click(cx, "md-crumb-1");
    let caret = cx.read(|cx| e.read(cx).cursor());
    assert_eq!(caret, 0, "큰제목 줄(0)로 간다");
    // 파일명 = 문서 맨 위(캐럿이 끝에 있다가도)
    set_text(cx, &h, doc, doc.len()..doc.len());
    focus_editor(cx, &h);
    frame(cx, &h);
    frame(cx, &h);
    click(cx, "md-crumb-0");
    let caret = cx.read(|cx| e.read(cx).cursor());
    assert_eq!(caret, 0, "문서명을 누르면 맨 위로 간다");
}

/// 상태 표시줄 읽기 전용 칩: 누르면 읽기 전용이 켜지고 다시 누르면 꺼진다.
#[gpui::test]
fn status_read_only_chip_toggles(cx: &mut TestAppContext) {
    use gpui::{Modifiers, VisualTestContext};
    let h = start(cx);
    set_text(cx, &h, "abc\n", 0..0);
    if !cx.read(|cx| lumi_shell::shell_prefs(cx).layout.statusbar) {
        run_command(cx, &h, "view.statusbar");
    }
    frame(cx, &h);
    frame(cx, &h);
    let ro = |cx: &mut TestAppContext| cx.read(crate::menu_ctx::read_only);
    assert!(!ro(cx));
    let click = |cx: &mut TestAppContext| {
        let at = VisualTestContext::from_window(h.window, cx).debug_bounds("md-status-readonly").expect("읽기 전용 칩").center();
        VisualTestContext::from_window(h.window, cx).simulate_click(at, Modifiers::none());
        settle(cx, &h);
        frame(cx, &h);
    };
    click(cx);
    assert!(ro(cx), "누르면 읽기 전용");
    click(cx);
    assert!(!ro(cx), "다시 누르면 해제");
}

