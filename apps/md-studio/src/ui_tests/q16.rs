//! 16차: 실행 시험이 없던 명령(`file.export_hwpx`·`file.export_pandoc`·`app.quit`·
//! `window.move_to_main_window`)를 실제로 실행한다. 바깥 창·실제 종료·바깥 프로그램(Pandoc)은 앱 전역 주입
//! (`export::SystemOpener`·`export::PandocExe`·`area::QuitHook`)으로 바꿔 끼우고, 저장 창은 시험 플랫폼이 답한다.

use super::*;
use std::io::Read as _;

/// 파일 > 다른 형식으로 내보내기 > HWPX: 저장 창에 경로를 주면 그 자리에 .hwpx 가 생긴다 — zip 구조(첫 항목 mimetype 무압축,
/// 본문 section0.xml)와 다시 들여온 마크다운의 글을 확인한다.
#[gpui::test]
fn export_hwpx_writes_a_valid_package(cx: &mut TestAppContext) {
    let h = start(cx);
    save_to(cx, &h, "보고서.md", "# 분기 보고\n\n매출이 **늘었다**.\n\n- 첫째 항목\n- 둘째 항목\n");
    // 내보내기 대화상자가 HWPX 갈래로 열리고(저장 창 없음) Enter 로 문서 폴더에 `보고서.hwpx` 를 쓴다
    let out = h.work().join("보고서.hwpx");
    // 아래한글 내보내기는 숨겼다(`export::HANCOM_EXPORT` — 명령 `file.export_hwpx` 도 없다). 짓는 길이 낡지 않게 시험만 켜서 연다
    assert_eq!(cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get("file.export_hwpx").is_some()), crate::export::HANCOM_EXPORT);
    assert_eq!(cx.read(crate::export::entry_kinds).contains(&md_studio_export::targets::ExportKind::Hwpx), crate::export::HANCOM_EXPORT, "내보내기 창 목록");
    cx.update(|cx| cx.set_global(crate::export::OfferHancomExport));
    cx.update(|cx| crate::with_window(cx, |w, cx| crate::export::open_with_kind(md_studio_export::targets::ExportKind::Hwpx, w, cx)));
    settle(cx, &h);
    assert!(!cx.did_prompt_for_new_path(), "HWPX 내보내기는 OS 저장 창을 띄우지 않는다");
    press(cx, &h, "enter");
    wait_until(cx, "hwpx 파일", |_| out.is_file());
    let bytes = read_bytes(&out);
    assert!(md_studio_export::hwpx_import::is_hwpx(&bytes), "HWPX 머리");
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes.clone())).expect("zip");
    let names: Vec<String> = zip.file_names().map(str::to_string).collect();
    for want in ["mimetype", "version.xml", "Contents/header.xml", "Contents/section0.xml", "Contents/content.hpf", "META-INF/container.xml"] {
        assert!(names.iter().any(|n| n == want), "{want} 없음: {names:?}");
    }
    {
        let first = zip.by_index(0).unwrap();
        assert_eq!(first.name(), "mimetype", "첫 항목은 mimetype");
        assert_eq!(first.compression(), zip::CompressionMethod::Stored, "mimetype 은 무압축");
    }
    let mut mime = String::new();
    zip.by_name("mimetype").unwrap().read_to_string(&mut mime).unwrap();
    assert_eq!(mime, "application/hwp+zip");
    let mut section = String::new();
    zip.by_name("Contents/section0.xml").unwrap().read_to_string(&mut section).unwrap();
    for w in ["분기 보고", "늘었다", "첫째 항목", "둘째 항목"] {
        assert!(section.contains(w), "본문에 {w}");
    }
    let back = md_studio_export::hwpx_import::to_markdown(&bytes, None, "").expect("다시 들여오기").markdown;
    assert!(back.contains("분기 보고") && back.contains("둘째 항목"), "들여온 글: {back}");
    // .part·임시 파일 없이 그 이름 하나만
    let left: Vec<_> = std::fs::read_dir(h.work()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(left.iter().all(|n| n == "보고서.md" || n == "보고서.hwpx"), "남은 파일: {left:?}");
}

/// 가짜 Pandoc: 받은 인수를 `args.txt` 에 적고 입력(마크다운)을 `--output` 자리에 그대로 복사한다.
fn fake_pandoc(dir: &Path) -> (PathBuf, PathBuf) {
    let log = dir.join("args.txt");
    #[cfg(windows)]
    let exe = {
        let p = dir.join("fake-pandoc.cmd");
        let body = format!("@echo off\r\n>\"{}\" echo %*\r\ncopy /y \"%~1\" \"%~7\" >nul\r\nexit /b %errorlevel%\r\n", log.display());
        std::fs::write(&p, body).unwrap();
        p
    };
    #[cfg(not(windows))]
    let exe = {
        use std::os::unix::fs::PermissionsExt as _;
        let p = dir.join("fake-pandoc.sh");
        std::fs::write(&p, format!("#!/bin/sh\necho \"$@\" > '{}'\ncp \"$1\" \"$7\"\n", log.display())).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    };
    (exe, log)
}

/// 파일 > 다른 형식으로 내보내기 > Pandoc: 이 PC 에 Pandoc 이 없어도 실행 파일 자리를 가짜로 바꿔 끼워 실행한다.
/// 인수(읽기 문법·쓰기 이름·`.part` 출력·`--standalone`·문서 폴더)와 `.part` → 제 이름 바꿔 끼우기를 확인한다.
/// 「Pandoc 사용」을 끄면 메뉴가 꺼진다.
#[gpui::test]
fn export_pandoc_runs_the_executable_with_expected_args(cx: &mut TestAppContext) {
    let h = start(cx);
    let body = "# 제목\n\n본문 $x^2$\n";
    let doc = save_to(cx, &h, "pandoc-src.md", body);
    let tools = h.dir.path().join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    let (exe, log) = fake_pandoc(&tools);
    cx.update(|cx| cx.set_global(crate::export::PandocExe(exe.clone())));
    // 「Pandoc 사용」은 기본 끔(2026-11-15) — 켜야 명령이 켜진다
    cx.update(|cx| crate::external_tools::set_use_pandoc(true, cx));
    frame(cx, &h);
    let enabled = |cx: &mut TestAppContext| cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get("file.export_pandoc").is_some_and(|s| s.is_enabled(cx)));
    assert!(enabled(cx), "Pandoc 이 있으면 켜진다");

    let out = h.work().join("pandoc-src.docx");
    run_command(cx, &h, "file.export_pandoc");
    assert!(!cx.did_prompt_for_new_path(), "OS 저장 창을 띄우지 않는다");
    press(cx, &h, "enter");
    wait_until(cx, "Pandoc 결과", |_| out.is_file());
    assert_eq!(std::fs::read_to_string(&out).unwrap().replace("\r\n", "\n"), body, "가짜 Pandoc 이 받은 입력 = 문서 원문");
    let args = std::fs::read_to_string(&log).unwrap();
    let part = format!("{}.part", out.display());
    for want in ["--from gfm+tex_math_dollars", "--to docx", "--output", "--standalone", "--resource-path"] {
        assert!(args.contains(want), "인수 {want}: {args}");
    }
    assert!(args.contains(&part), ".part 에 받는다: {args}");
    assert!(args.contains(&doc.parent().unwrap().display().to_string()), "문서 폴더 = --resource-path: {args}");
    assert!(!Path::new(&part).exists(), ".part 는 바꿔 끼운 뒤 없다");

    // 「Pandoc 사용」 끄기 → 명령이 꺼진다(바꿔 끼운 자리도)
    cx.update(|cx| crate::external_tools::set_use_pandoc(false, cx));
    frame(cx, &h);
    assert!(!enabled(cx), "Pandoc 사용을 끄면 메뉴가 꺼진다");
    cx.update(|cx| crate::external_tools::set_use_pandoc(true, cx));
}

/// 파일 > 끝내기: 종료 가드를 거친다 — 수정한 문서가 있으면 그 탭의 저장 확인을 띄우고 끝내지 않는다. 저장해 닫은 뒤
/// 다시 끝내기는 세션을 남기고 끝낸다(실제 `App::quit` 은 `area::QuitHook` 으로 바꿔 끼움).
#[gpui::test]
fn quit_goes_through_the_guard(cx: &mut TestAppContext) {
    let h = start(cx);
    let quits = Rc::new(std::cell::Cell::new(0usize));
    let q = quits.clone();
    cx.update(|cx| cx.set_global(crate::area::QuitHook(Rc::new(move |_| q.set(q.get() + 1)))));
    let path = save_to(cx, &h, "끝내기.md", "처음\n");
    set_text(cx, &h, "고친 글\n", 0..0);
    assert!(tab_dirty(cx));
    let session = thread_data_dir().unwrap().join(md_studio_files::session::SESSION_FILE);
    let _ = std::fs::remove_file(&session);

    run_command(cx, &h, "app.quit");
    settle(cx, &h);
    assert_eq!(quits.get(), 0, "수정한 문서가 있으면 끝내지 않는다");
    assert!(dialog_open(cx, &h), "저장 확인을 띄운다");
    assert!(!session.exists(), "묻는 동안 세션을 쓰지 않는다");
    // Enter = 저장(처음 초점) → 저장하고 그 탭을 닫는다. 끝내기는 사용자가 다시 한다(원본과 같음)
    press(cx, &h, "enter");
    settle(cx, &h);
    wait_until(cx, "저장 후 닫힘", |cx| !cx.read(|cx| AreaHandle::get(cx).unwrap().read(cx).tabs().iter().any(|t| t.read(cx).path() == Some(path.as_path()))));
    assert_eq!(std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n"), "고친 글\n");
    assert_eq!(quits.get(), 0);

    run_command(cx, &h, "app.quit");
    settle(cx, &h);
    assert_eq!(quits.get(), 1, "수정한 문서가 없으면 바로 끝낸다");
    assert!(!dialog_open(cx, &h));
    assert!(session.is_file(), "끝내기 전에 세션을 남긴다");
}

/// 창 > 주 창으로: 편집기째 새 창이 떠 있을 때만 켜지고, 실행하면 새 창이 닫히며 미러가 풀리고 탭을 고른다.
#[gpui::test]
fn move_to_main_window_closes_the_editor_window(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "둘째 창\n", 0..0);
    let enabled = |cx: &mut TestAppContext| cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get("window.move_to_main_window").is_some_and(|s| s.is_enabled(cx)));
    assert!(!enabled(cx), "편집기 창이 없으면 꺼짐");
    let windows_before = cx.read(|cx| cx.windows().len());
    run_command(cx, &h, "window.move_to_new_window");
    cx.run_until_parked();
    let (win, _, _) = cx.read(|cx| cx.global::<crate::doc_window::DocWindows>().0.first().cloned()).expect("편집기 창");
    assert_eq!(cx.read(|cx| cx.windows().len()), windows_before + 1, "창이 하나 늘었다");
    assert!(enabled(cx), "편집기 창이 있으면 켜짐");
    let e = editor(cx);
    assert!(cx.read(|cx| e.read(cx).split_role().is_some()), "나가 있는 동안 미러");
    // 새 창이 앞 창일 때(사용자가 그 창의 메뉴·키로 부르는 경우)
    cx.update_window(win, |_, window, _| window.activate_window()).unwrap();
    cx.run_until_parked();
    run_command(cx, &h, "window.move_to_main_window");
    cx.run_until_parked();
    assert!(cx.read(|cx| cx.global::<crate::doc_window::DocWindows>().0.is_empty()), "편집기 창 목록이 비었다");
    assert_eq!(cx.read(|cx| cx.windows().len()), windows_before, "새 창이 닫혔다");
    assert!(cx.read(|cx| e.read(cx).split_role().is_none()), "미러가 풀렸다");
    assert!(!enabled(cx), "다시 꺼짐");
    assert_eq!(text(cx), "둘째 창\n");
}

/// 내보내기 창의 Word(.docx): Pandoc 을 끈 채로도 목록에 있고, 명령 `file.export_docx` 는 저장 창이 준 자리에 실제 .docx 를 짓는다 —
/// zip 부품, 제목 스타일·그림, 다시 들여온 마크다운(제목·목록·표·굵게·그림)을 확인한다.
#[gpui::test]
fn export_docx_is_listed_without_pandoc_and_writes_a_word_document(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(|cx| crate::external_tools::set_use_pandoc(false, cx));
    let kinds = cx.read(crate::export::entry_kinds);
    assert!(kinds.contains(&md_studio_export::targets::ExportKind::Docx), "Word 항목: {kinds:?}");
    assert!(!kinds.contains(&md_studio_export::targets::ExportKind::Pandoc), "Pandoc 은 꺼져 있다: {kinds:?}");

    // 문서 폴더 안 그림(1×1 PNG)
    let png: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0, 0x90, 0x77, 0x53, 0xDE, 0, 0, 0,
        0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0, 0, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB0, 0, 0, 0, 0, 0x49, 0x45, 0x4E, 0x44, 0xAE,
        0x42, 0x60, 0x82,
    ];
    std::fs::write(h.work().join("점.png"), png).unwrap();
    save_to(cx, &h, "보고서.md", "# 분기 보고\n\n매출이 **늘었다**.\n\n- 첫째 항목\n- 둘째 항목\n\n| 품목 | 수량 |\n|---|---:|\n| 사과 | 3 |\n\n![점](점.png)\n");
    let out = h.work().join("보고서.docx");
    run_command(cx, &h, "file.export_docx");
    assert!(!cx.did_prompt_for_new_path(), "Word 내보내기는 OS 저장 창을 띄우지 않는다");
    press(cx, &h, "enter");
    wait_until(cx, "docx 파일", |_| out.is_file());
    let bytes = read_bytes(&out);
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes.clone())).expect("zip");
    let names: Vec<String> = zip.file_names().map(str::to_string).collect();
    for want in ["[Content_Types].xml", "_rels/.rels", "word/document.xml", "word/styles.xml", "word/numbering.xml", "word/_rels/document.xml.rels", "word/media/image1.png"] {
        assert!(names.iter().any(|n| n == want), "{want} 없음: {names:?}");
    }
    let mut doc = String::new();
    zip.by_name("word/document.xml").unwrap().read_to_string(&mut doc).unwrap();
    assert!(doc.contains("<w:pStyle w:val=\"Heading1\"/>") && doc.contains("분기 보고") && doc.contains("<a:blip r:embed="), "{doc}");
    let assets = h.work().join("back.assets");
    let back = md_studio_export::doc_import::docx_to_markdown(&bytes, Some(&assets), "back.assets/").expect("다시 들여오기");
    let md = back.markdown;
    for want in ["# 분기 보고", "**늘었다**", "- 첫째 항목", "- 둘째 항목", "| 사과 | 3 |", "![](back.assets/image1.png)"] {
        assert!(md.contains(want), "들여온 글에 {want}: {md}");
    }
    // .part·임시 파일 없이 그 이름 하나만(되읽은 그림 폴더는 이 시험이 만든 것)
    let left: Vec<_> = std::fs::read_dir(h.work()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(left.iter().all(|n| ["보고서.md", "보고서.docx", "점.png", "back.assets"].contains(&n.as_str())), "남은 파일: {left:?}");
    cx.update(|cx| crate::external_tools::set_use_pandoc(true, cx));
}
