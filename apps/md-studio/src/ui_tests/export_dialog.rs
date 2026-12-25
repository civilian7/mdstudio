//! 파일 > 내보내기... 창(설정 창과 같은 틀): 저장 창 없이 폴더 + 파일 이름으로 바로 쓴다, 갈래를 바꾸면 확장자만 바뀐다,
//! 덮어쓰기 확인, 잘못된 이름 거부, 「내보낸 뒤 열기」.

use super::*;
#[allow(unused_imports)]
use gpui::AppContext as _;
use md_studio_export::targets::ExportKind;

fn open_export(cx: &mut TestAppContext, h: &Harness) -> Entity<crate::export::ExportForm> {
    run_command(cx, h, "file.export");
    settle(cx, h);
    assert!(dialog_open(cx, h), "내보내기 창");
    cx.read(crate::export::export_form).expect("내보내기 창 엔터티")
}

fn select(cx: &mut TestAppContext, h: &Harness, form: &Entity<crate::export::ExportForm>, kind: ExportKind) {
    cx.update_window(h.window, |_, window, cx| {
        form.update(cx, |f, cx| {
            let i = f.index_of(kind);
            f.select(i, window, cx);
        })
    })
    .unwrap();
    frame(cx, h);
}

fn name(cx: &mut TestAppContext, form: &Entity<crate::export::ExportForm>) -> String {
    cx.read(|cx| form.read(cx).name_input().read(cx).value().to_string())
}

fn set_name(cx: &mut TestAppContext, h: &Harness, form: &Entity<crate::export::ExportForm>, value: &str) {
    let input = cx.read(|cx| form.read(cx).name_input());
    let v = value.to_string();
    cx.update_window(h.window, |_, window, cx| input.update(cx, |s, cx| s.set_value(v, window, cx))).unwrap();
    frame(cx, h);
}

/// 기본 이름 = 문서 이름 + 갈래 확장자, 기본 폴더 = 문서 폴더. 갈래를 바꾸면 확장자만 바뀌고 고친 이름은 남는다.
#[gpui::test]
fn export_dialog_swaps_only_the_extension(cx: &mut TestAppContext) {
    let h = start(cx);
    save_to(cx, &h, "150 킹제임스 흠정역.md", "# 제목\n");
    // 숨긴 아래한글 갈래도 켜서 본다(`export::HANCOM_EXPORT` — 목록 규칙은 그대로)
    cx.update(|cx| cx.set_global(crate::export::OfferHancomExport));
    let form = open_export(cx, &h);
    select(cx, &h, &form, ExportKind::Pdf);
    assert_eq!(name(cx, &form), "150 킹제임스 흠정역.pdf");
    let dir = cx.read(|cx| form.read(cx).dir_input().read(cx).value().to_string());
    assert_eq!(PathBuf::from(&dir), h.work(), "기본 폴더 = 문서 폴더");
    select(cx, &h, &form, ExportKind::HtmlFile);
    assert_eq!(name(cx, &form), "150 킹제임스 흠정역.html");
    select(cx, &h, &form, ExportKind::Hwpx);
    assert_eq!(name(cx, &form), "150 킹제임스 흠정역.hwpx");
    // 이름을 고친 뒤에도 확장자만 바뀐다
    set_name(cx, &h, &form, "새 이름.hwpx");
    select(cx, &h, &form, ExportKind::Docx);
    assert_eq!(name(cx, &form), "새 이름.docx");
    // 확장자 없이 적은 이름은 갈래 확장자를 붙여 쓴다
    set_name(cx, &h, &form, "확장자 없음");
    let target = cx.read(|cx| form.read(cx).target_or_error(cx)).unwrap();
    assert_eq!(target, h.work().join("확장자 없음.docx"));
    close_dialog(cx, &h);
}

/// [내보내기](Enter)는 저장 창 없이 그 자리에 쓰고, 「내보낸 뒤 열기」면 OS 열기 자리로 경로를 넘긴다. 마지막 선택을 기억한다.
#[gpui::test]
fn export_dialog_writes_directly_and_opens(cx: &mut TestAppContext) {
    let h = start(cx);
    save_to(cx, &h, "바로.md", "# 제목\n\n본문 **굵게**\n");
    let opened: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
    let rec = opened.clone();
    cx.update(|cx| cx.set_global(crate::export::SystemOpener(Rc::new(move |p: &Path, _| rec.borrow_mut().push(p.to_path_buf())))));
    let form = open_export(cx, &h);
    select(cx, &h, &form, ExportKind::HtmlFile);
    assert!(!cx.read(|cx| form.read(cx).open_after()), "처음은 꺼짐");
    cx.update(|cx| form.update(cx, |f, cx| {
        f.set_open_after(true);
        cx.notify();
    }));
    frame(cx, &h);
    press(cx, &h, "enter");
    settle(cx, &h);
    assert!(!cx.did_prompt_for_new_path(), "저장 창을 띄우지 않는다");
    assert!(!dialog_open(cx, &h), "내보내기 창이 닫힌다");
    let out = h.work().join("바로.html");
    wait_until(cx, "HTML 파일", |_| std::fs::metadata(&out).map(|m| m.len() > 0).unwrap_or(false));
    assert!(String::from_utf8_lossy(&read_bytes(&out)).contains("<strong>굵게</strong>"));
    wait_until(cx, "내보낸 뒤 열기", |_| !opened.borrow().is_empty());
    assert_eq!(opened.borrow().as_slice(), [out.clone()]);
    let saved = cx.read(|cx| crate::media_prefs::current(cx).export);
    assert_eq!((saved.last_kind.as_str(), saved.open_after), ("html", true));
    assert_eq!(PathBuf::from(&saved.last_dir), h.work());

    // 다시 열면 마지막 갈래·열기 체크가 그대로
    let form = open_export(cx, &h);
    assert_eq!(cx.read(|cx| form.read(cx).kind()), ExportKind::HtmlFile);
    assert!(cx.read(|cx| form.read(cx).open_after()));
    close_dialog(cx, &h);
}

/// 같은 이름 파일이 있으면 덮어쓰기 확인 — 취소하면 파일 그대로·내보내기 창도 그대로, 확인하면 덮어쓴다.
#[gpui::test]
fn export_dialog_asks_before_overwriting(cx: &mut TestAppContext) {
    let h = start(cx);
    save_to(cx, &h, "덮기.md", "# 새 내용\n");
    let out = h.work().join("덮기.html");
    std::fs::write(&out, "OLD").unwrap();
    let form = open_export(cx, &h);
    select(cx, &h, &form, ExportKind::HtmlFile);
    press(cx, &h, "enter");
    settle(cx, &h);
    assert!(cx.read(crate::export::export_form).is_some() && dialog_open(cx, &h), "확인 창");
    // 처음 초점 = 취소: Enter 는 취소다
    press(cx, &h, "enter");
    settle(cx, &h);
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "OLD", "취소하면 파일 그대로");
    assert!(dialog_open(cx, &h), "내보내기 창은 열린 채");
    // 다시 → [덮어쓰기]로 초점을 옮겨 확인
    press(cx, &h, "enter");
    settle(cx, &h);
    press(cx, &h, "shift-tab");
    press(cx, &h, "enter");
    settle(cx, &h);
    // 위험 단추 2단계 확인(msgbox 카운트다운): 첫 Enter 는 무장만, 무장 중 다시 Enter = 실행
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "OLD", "첫 Enter 는 무장만");
    press(cx, &h, "enter");
    settle(cx, &h);
    wait_until(cx, "덮어쓰기", |_| std::fs::read_to_string(&out).is_ok_and(|s| s.contains("새 내용")));
    assert!(!dialog_open(cx, &h), "확인하면 두 창 모두 닫힌다");
}

/// 쓸 수 없는 이름·폴더는 칸 오류로 남고 Enter 로 닫히지 않는다(파일을 만들지 않는다).
#[gpui::test]
fn export_dialog_rejects_bad_names(cx: &mut TestAppContext) {
    let h = start(cx);
    save_to(cx, &h, "이름.md", "글\n");
    let form = open_export(cx, &h);
    select(cx, &h, &form, ExportKind::HtmlFile);
    for (bad, want) in [("a?b", "?"), ("CON", "예약"), ("", "입력"), ("a|b", "|")] {
        set_name(cx, &h, &form, bad);
        let err = cx.read(|cx| form.read(cx).target_or_error(cx)).expect_err(bad);
        assert!(err.contains(want), "{bad:?}: {err}");
        press(cx, &h, "enter");
        settle(cx, &h);
        assert!(dialog_open(cx, &h), "{bad:?}: 닫히지 않는다");
    }
    // 없는 폴더
    set_name(cx, &h, &form, "좋은 이름");
    let dir = cx.read(|cx| form.read(cx).dir_input());
    let missing = h.work().join("없는 폴더").display().to_string();
    cx.update_window(h.window, |_, window, cx| dir.update(cx, |s, cx| s.set_value(missing, window, cx))).unwrap();
    frame(cx, &h);
    assert!(cx.read(|cx| form.read(cx).target_or_error(cx)).is_err_and(|e| e.contains("폴더")));
    press(cx, &h, "enter");
    settle(cx, &h);
    assert!(dialog_open(cx, &h));
    let files: Vec<_> = std::fs::read_dir(h.work()).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(files.len(), 1, "문서 말고 만든 파일이 없다: {files:?}");
    close_dialog(cx, &h);
}

/// 내보내기 창 왼쪽 목록(공용 설정 틀)의 항목 이름이 잘리지 않는다(2026-11-14 「TextPack 파일(.textpack)」이 잘리던 결함): 목록 폭이
/// 가장 긴 이름에 맞춰 넓어진다(`settings_dialog::fitted_nav_width`). 한국어·영어 모두.
#[gpui::test]
fn export_list_titles_fit_in_ko_and_en(cx: &mut TestAppContext) {
    let h = start(cx);
    let mut problems = Vec::new();
    for lang in ["ko", "en"] {
        lumi_i18n::set_thread_locale(Some(lang));
        let _form = open_export(cx, &h);
        frame(cx, &h);
        let nav = gpui::VisualTestContext::from_window(h.window, cx).debug_bounds("lumi-settings-nav").expect("왼쪽 목록");
        for k in ExportKind::ALL {
            let title = lumi_i18n::t(&format!("export.kind.{}", k.key()));
            let need = cx.update_window(h.window, |_, window, cx| lumi_shell::settings_dialog::nav_title_width(&title, window, cx)).unwrap();
            if need > nav.size.width + gpui::px(0.5) {
                problems.push(format!("{lang}: 「{title}」 {need:?} > 목록 {:?}", nav.size.width));
            }
        }
        close_dialog(cx, &h);
    }
    lumi_i18n::set_thread_locale(None);
    assert!(problems.is_empty(), "{problems:#?}");
}
