//! 열기·가져오기 통합과 세션 복원 늘 켬(2026-11-06 사용자 결정).
//!
//! - 파일 > 열기 대화상자 필터: 지원하는 모든 문서 / 마크다운 문서 / 가져올 수 있는 문서 / 모든 파일.
//! - 열기에서 고른 가져오기 형식(내용으로 가린다)은 같은 폴더의 `이름.md` 로 바꿔 탭으로 연다. 있는 파일은 덮어쓰지 않고 `이름 (2).md`.
//! - 예전 설정 파일의 `[workspace] restore_session = false` 는 오류 없이 읽고 무시한다.

use super::*;
use std::io::Write as _;

/// 시험용 DOCX(본문 한 문단).
fn docx(text: &str) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("[Content_Types].xml", o).unwrap();
        z.write_all(b"<Types/>").unwrap();
        z.start_file("word/document.xml", o).unwrap();
        let body = format!(r#"<w:document xmlns:w="w"><w:body><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:body></w:document>"#);
        z.write_all(body.as_bytes()).unwrap();
        z.start_file("word/_rels/document.xml.rels", o).unwrap();
        z.write_all(b"<Relationships/>").unwrap();
        z.finish().unwrap();
    }
    buf
}

fn tab_paths(cx: &mut TestAppContext) -> Vec<PathBuf> {
    cx.read(|cx| AreaHandle::get(cx).unwrap().read(cx).tabs().iter().filter_map(|t| t.read(cx).path().map(Path::to_path_buf)).collect())
}

#[test]
fn open_dialog_filters_cover_markdown_and_importable_documents() {
    process_setup();
    let names = |f: &[gpui::FileTypeFilter]| f.iter().map(|x| x.name.to_string()).collect::<Vec<_>>();
    let exts = |f: &gpui::FileTypeFilter| f.extensions.iter().map(|e| e.to_string()).collect::<Vec<_>>();
    let f = crate::hwp_import::open_filters(false);
    assert_eq!(
        names(&f),
        [
            lumi_i18n::t("doc.open_filter.all"),
            lumi_i18n::t("doc.open_filter.markdown"),
            lumi_i18n::t("doc.open_filter.import"),
            lumi_i18n::t("ins.image.filter_all"),
        ]
    );
    for want in ["md", "markdown", "txt", "hwp", "hwpx", "docx", "xlsx", "xls", "ods", "pdf"] {
        assert!(exts(&f[0]).iter().any(|e| e == want), "모든 문서에 {want}");
    }
    assert_eq!(exts(&f[1]), crate::hwp_import::MARKDOWN_EXTS);
    assert!(!exts(&f[2]).iter().any(|e| e == "md"), "가져오기 필터에 마크다운은 없다");
    assert!(exts(&f[3]).is_empty(), "모든 파일");
    assert!(!exts(&f[0]).iter().any(|e| e == "epub"), "Pandoc 이 없으면 Pandoc 확장자도 없다");
    // 마크다운 확장자는 탐색기·바로 열기 판단과 같은 목록
    for e in crate::hwp_import::MARKDOWN_EXTS {
        assert!(crate::explorer::is_markdown(Path::new(&format!("a.{e}"))), "{e}");
    }
    let p = crate::hwp_import::open_filters(true);
    for want in ["epub", "odt", "docbook"] {
        assert!(exts(&p[0]).iter().any(|e| e == want) && exts(&p[2]).iter().any(|e| e == want), "Pandoc 이 있으면 {want}");
    }
    assert_eq!(exts(&p[2]).iter().filter(|e| *e == "docx").count(), 1, "겹치는 확장자는 한 번");
}

/// 「가져올 수 있는 문서」 필터에는 열기가 실제로 가져오는(변환하는) 확장자만 둔다. `.html`·`.tex` 처럼 편집기가 원문 그대로 여는
/// 형식(`doc_kind::openable`)은 Pandoc 이 있어도 가져오지 않으므로 그 필터에 두지 않는다(「지원하는 모든 문서」에는 남는다).
#[test]
fn open_dialog_import_filter_lists_only_formats_open_actually_imports() {
    process_setup();
    let exts = |f: &gpui::FileTypeFilter| f.extensions.iter().map(|e| e.to_string()).collect::<Vec<_>>();
    let p = crate::hwp_import::open_filters(true);
    for e in exts(&p[2]) {
        assert!(!crate::hwp_import::is_document(Path::new(&format!("a.{e}"))), "가져오기 필터의 {e} 는 열기에서 원문으로 열린다");
    }
    for e in ["html", "htm", "tex", "rtf"] {
        assert!(exts(&p[0]).iter().any(|x| x == e), "모든 문서에는 {e} 가 남는다");
    }
    assert!(exts(&p[2]).iter().any(|x| x == "epub"), "Pandoc 가져오기 형식은 남는다");
}

#[test]
fn import_target_never_overwrites() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    assert_eq!(crate::hwp_import::free_target(d, "보고서", |_| false), d.join("보고서.md"));
    std::fs::write(d.join("보고서.md"), "기존").unwrap();
    assert_eq!(crate::hwp_import::free_target(d, "보고서", |_| false), d.join("보고서 (2).md"));
    // 남은 그림 폴더도 피한다(그림을 덮어쓰지 않게)
    std::fs::create_dir(d.join("보고서 (2).assets")).unwrap();
    assert_eq!(crate::hwp_import::free_target(d, "보고서", |_| false), d.join("보고서 (3).md"));
    // 같은 묶음에서 이미 고른 이름도 피한다
    let taken = d.join("보고서 (3).md");
    assert_eq!(crate::hwp_import::free_target(d, "보고서", |p| p == taken), d.join("보고서 (4).md"));
    assert!(crate::hwp_import::dir_writable(d));
}

/// 파일 > 열기에서 마크다운과 DOCX 두 개를 함께 고르면: 마크다운은 그대로, DOCX 는 같은 폴더의 `.md` 로 바꿔 탭으로 연다.
/// 같은 이름 `보고서.md` 가 있으면 덮어쓰지 않고 `보고서 (2).md` 를 만든다. 저장 위치는 묻지 않는다.
#[gpui::test]
fn open_converts_importable_documents_next_to_the_source(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    let memo = w.join("메모.md");
    std::fs::write(&memo, "# 메모\n").unwrap();
    let report = w.join("보고서.docx");
    std::fs::write(&report, docx("보고서 본문")).unwrap();
    std::fs::write(w.join("보고서.md"), "기존 글").unwrap();
    // 확장자가 아니라 내용으로 가린다: 이름만 .bin 인 DOCX
    let table = w.join("표.bin");
    std::fs::write(&table, docx("표 본문")).unwrap();

    run_command(cx, &h, "file.open");
    assert!(cx.did_prompt_for_paths(), "열기 대화상자");
    let picked = vec![memo.clone(), report.clone(), table.clone()];
    cx.simulate_path_prompt_response(move |o| {
        assert!(o.multiple, "여러 개 고르기");
        Some(picked)
    });
    let converted = w.join("보고서 (2).md");
    let table_md = w.join("표.md");
    wait_until(cx, "바꾼 두 문서가 탭으로", |cx| {
        let tabs = tab_paths(cx);
        tabs.contains(&converted) && tabs.contains(&table_md)
    });
    settle(cx, &h);
    assert!(!cx.did_prompt_for_new_path(), "저장 위치를 묻지 않는다");
    assert_eq!(std::fs::read_to_string(w.join("보고서.md")).unwrap(), "기존 글", "있는 파일은 덮어쓰지 않는다");
    assert!(std::fs::read_to_string(&converted).unwrap().contains("보고서 본문"));
    assert!(std::fs::read_to_string(&table_md).unwrap().contains("표 본문"));
    let tabs = tab_paths(cx);
    assert!(tabs.contains(&memo), "마크다운은 그대로 연다: {tabs:?}");
    assert!(!tabs.contains(&report), "원본 DOCX 를 글로 열지 않는다");
}

/// 예전 설정 파일에 `restore_session = false` 가 있어도 오류 없이 읽는다(그 칸은 이제 없고, 세션은 늘 되살린다).
#[test]
fn old_restore_session_setting_is_read_and_ignored() {
    let t = tempfile::tempdir().unwrap();
    std::fs::write(t.path().join("config.toml"), "[workspace]\nrestore_session = false\nautosave_secs = 7\nshow_hidden = true\n").unwrap();
    let (store, _) = SettingsStore::<Prefs>::open_at(t.path());
    let w = &store.get().workspace;
    assert_eq!(w.autosave_secs, 7, "같은 표의 다른 칸은 그대로 읽힌다");
    assert!(w.show_hidden);
}

/// 세션 복원은 설정 없이 늘 켜져 있다: 저장한 세션을 되살린다.
#[gpui::test]
fn session_restores_without_any_setting(cx: &mut TestAppContext) {
    let h = start(cx);
    let a = save_to(cx, &h, "세션.md", "# 세션\n");
    cx.update(|cx| crate::area::save_session_now(cx));
    run_command(cx, &h, "tabs.close_all");
    settle(cx, &h);
    assert_eq!(tab_count(cx), 0);
    let ar = area(cx);
    let restored = cx.update_window(h.window, |_, window, cx| ar.update(cx, |a, cx| crate::area::restore_session(a, window, cx))).unwrap();
    frame(cx, &h);
    assert!(restored);
    assert_eq!(tab_paths(cx), vec![a]);
}
