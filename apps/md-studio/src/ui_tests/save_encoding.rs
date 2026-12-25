//! UTF-8 이 아닌 문서(CP949·UTF-16)를 저장하면 UTF-8 로 바뀐다는 알림(2026-11-16): 저장이 성공한 뒤 탭마다 한 번, 모달 없이.
//! 저장 경로(동기·배경·다른 이름·자동 저장)가 모두 `MdTab::after_save` 를 지나며 문서(`take_utf8_notice`)에서 꺼내 알린다.
//! 시험 파일은 시험 안에서 임시 작업 폴더에 바이트로 만든다.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::tab::BG_SAVE_MIN_FOR_TEST;

/// 앱 토스트 글을 모은다(`set_push_observer` — 이 시험 앱 하나의 전역).
fn collect_toasts(cx: &mut TestAppContext) -> Rc<RefCell<Vec<String>>> {
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    let sink = log.clone();
    cx.update(|cx| {
        gpui_kit::component::notification::set_push_observer(cx, move |info, _| {
            if let Some(m) = &info.message {
                sink.borrow_mut().push(m.to_string());
            }
        })
    });
    log
}

/// 모은 토스트 가운데 「UTF-8 로 바뀌어 저장됨」(원래 인코딩 `from`)의 수.
fn converted(log: &Rc<RefCell<Vec<String>>>, from: &str) -> usize {
    let want = lumi_i18n::t!("files.save.converted_utf8", from = from);
    log.borrow().iter().filter(|m| **m == want).count()
}

/// 이 알림 전체(어느 인코딩이든)의 수.
fn converted_any(log: &Rc<RefCell<Vec<String>>>) -> usize {
    ["CP949", "UTF-16 LE", "UTF-16 BE"].iter().map(|f| converted(log, f)).sum()
}

/// CP949 로 쓴 `# 한글\n`(한 = C7 D1, 글 = B1 DB — UTF-8 로는 풀리지 않는 바이트).
const CP949_HANGUL: &[u8] = b"# \xC7\xD1\xB1\xDB\n";

fn utf16le(text: &str) -> Vec<u8> {
    let mut v = vec![0xFF, 0xFE];
    for u in text.encode_utf16() {
        v.extend_from_slice(&u.to_le_bytes());
    }
    v
}

fn open(cx: &mut TestAppContext, h: &Harness, p: &Path) {
    let a = area(cx);
    let p = p.to_path_buf();
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![p], window, cx))).unwrap();
    frame(cx, h);
}

/// 저장하고 디스크가 `want` 가 될 때까지 기다린다.
fn save_and_wait(cx: &mut TestAppContext, h: &Harness, path: &Path, want: &[u8]) {
    run_command(cx, h, "file.save");
    wait_until(cx, "저장", |_| std::fs::read(path).ok().as_deref() == Some(want));
    let t = active_tab(cx);
    wait_until(cx, "저장 끝", |cx| !cx.read(|cx| t.read(cx).is_saving()));
    frame(cx, h);
}

/// CP949 파일: 첫 저장 뒤 알림 한 번(저장은 UTF-8 — 바이트 규칙은 그대로), 두 번째 저장·같은 탭의 다른 이름 저장은 알리지 않는다.
#[gpui::test]
fn cp949_document_is_announced_once_when_saved_as_utf8(cx: &mut TestAppContext) {
    let h = start(cx);
    let log = collect_toasts(cx);
    let path = h.work().join("옛 문서.md");
    std::fs::write(&path, CP949_HANGUL).unwrap();
    open(cx, &h, &path);
    assert_eq!(converted_any(&log), 0, "열기만 해서는 알리지 않는다(열 때는 따로 「변환해 열었다」 알림)");
    set_text(cx, &h, "# 제목\n\n본문 고침\n", 0..0);
    save_and_wait(cx, &h, &path, "# 제목\n\n본문 고침\n".as_bytes());
    assert_eq!(converted(&log, "CP949"), 1, "첫 저장 뒤 한 번");
    assert!(!dialog_open(cx, &h), "묻지 않는다(모달 아님)");
    set_text(cx, &h, "# 제목\n\n두 번째\n", 0..0);
    save_and_wait(cx, &h, &path, "# 제목\n\n두 번째\n".as_bytes());
    assert_eq!(converted_any(&log), 1, "두 번째 저장은 알리지 않는다");
    let other = h.work().join("다른 이름.md");
    let t = active_tab(cx);
    let opts = md_studio_document::Options::default();
    cx.update(|cx| t.update(cx, |t, cx| t.save_as(&other, &opts, cx))).unwrap();
    frame(cx, &h);
    assert!(other.exists());
    assert_eq!(converted_any(&log), 1, "같은 탭의 다른 이름 저장도 다시 알리지 않는다");
}

fn status_shows(cx: &mut TestAppContext, h: &Harness, enc: &str) -> bool {
    frame(cx, h);
    gpui::VisualTestContext::from_window(h.window, cx).debug_bounds(Box::leak(format!("md-status-encoding-{enc}").into_boxed_str())).is_some()
}

fn doc_info_encoding(cx: &mut TestAppContext) -> String {
    let t = active_tab(cx);
    cx.read(|cx| crate::editing::tools::doc_info_encoding(t.read(cx).document()))
}

/// 보이는 인코딩: 저장 전에는 원래 인코딩(상태 표시줄 CP949, 문서 정보 `UTF-8 ← CP949`), 저장 뒤에는 실제 것(UTF-8) —
/// 「UTF-8 로 바뀌었다」고 알린 뒤에도 CP949 로 보이지 않는다.
#[gpui::test]
fn status_bar_and_doc_info_show_utf8_after_the_save(cx: &mut TestAppContext) {
    let h = start(cx);
    let path = h.work().join("표시.md");
    std::fs::write(&path, CP949_HANGUL).unwrap();
    open(cx, &h, &path);
    assert!(status_shows(cx, &h, "CP949"), "저장 전 상태 표시줄");
    assert!(!status_shows(cx, &h, "UTF-8"));
    assert_eq!(doc_info_encoding(cx), "UTF-8 ← CP949 · LF", "저장 전 문서 정보");
    set_text(cx, &h, "# 한글\n\n고침\n", 0..0);
    save_and_wait(cx, &h, &path, "# 한글\n\n고침\n".as_bytes());
    assert!(status_shows(cx, &h, "UTF-8"), "저장 뒤 상태 표시줄");
    assert!(!status_shows(cx, &h, "CP949"));
    assert_eq!(doc_info_encoding(cx), "UTF-8 · LF", "저장 뒤 문서 정보");
}

/// UTF-8 파일(BOM 있음·없음)은 저장해도 알리지 않는다.
#[gpui::test]
fn utf8_documents_are_not_announced_on_save(cx: &mut TestAppContext) {
    let h = start(cx);
    let log = collect_toasts(cx);
    let plain = h.work().join("utf8.md");
    std::fs::write(&plain, "# 한글\n").unwrap();
    open(cx, &h, &plain);
    set_text(cx, &h, "# 한글\n\n고침\n", 0..0);
    save_and_wait(cx, &h, &plain, "# 한글\n\n고침\n".as_bytes());
    let bom = h.work().join("bom.md");
    std::fs::write(&bom, b"\xEF\xBB\xBF# BOM\n").unwrap();
    open(cx, &h, &bom);
    set_text(cx, &h, "# BOM\n\n고침\n", 0..0);
    save_and_wait(cx, &h, &bom, "\u{FEFF}# BOM\n\n고침\n".as_bytes());
    assert_eq!(converted_any(&log), 0);
}

/// 큰 문서(배경 저장 길): UTF-16 문서도 배경 쓰기가 끝난 뒤 한 번, 다시 저장하면 없음.
#[gpui::test]
fn background_save_of_a_converted_document_is_announced_once(cx: &mut TestAppContext) {
    let h = start(cx);
    BG_SAVE_MIN_FOR_TEST.with(|c| c.set(Some(8)));
    let log = collect_toasts(cx);
    let path = h.work().join("utf16.md");
    std::fs::write(&path, utf16le("# 큰 문서\n")).unwrap();
    open(cx, &h, &path);
    set_text(cx, &h, "# 큰 문서\n\n배경 저장\n", 0..0);
    let (a, t) = (area(cx), active_tab(cx));
    let saving = cx
        .update_window(h.window, |_, window, cx| {
            a.update(cx, |a, cx| a.save_active(false, window, cx));
            t.read(cx).is_saving()
        })
        .unwrap();
    assert!(saving, "배경 저장 길");
    assert_eq!(converted_any(&log), 0, "쓰기가 끝나기 전에는 알리지 않는다");
    wait_until(cx, "배경 저장 끝", |cx| !cx.read(|cx| t.read(cx).is_saving()));
    frame(cx, &h);
    assert_eq!(std::fs::read(&path).unwrap(), "# 큰 문서\n\n배경 저장\n".as_bytes(), "UTF-8 로 썼다");
    assert_eq!(converted(&log, "UTF-16 LE"), 1);
    set_text(cx, &h, "# 큰 문서\n\n또\n", 0..0);
    save_and_wait(cx, &h, &path, "# 큰 문서\n\n또\n".as_bytes());
    assert_eq!(converted_any(&log), 1, "두 번째 배경 저장은 알리지 않는다");
}

/// 자동 저장도 첫 변환 때 한 번 알린다(사용자가 모르는 채 인코딩이 바뀌지 않게) — 그 뒤 저장은 조용하다.
#[gpui::test]
fn autosave_announces_the_first_conversion_once(cx: &mut TestAppContext) {
    let h = start(cx);
    let log = collect_toasts(cx);
    let path = h.work().join("자동.md");
    std::fs::write(&path, CP949_HANGUL).unwrap();
    open(cx, &h, &path);
    set_text(cx, &h, "# 자동\n\n자동 저장될 글\n", 0..0);
    let (a, t) = (area(cx), active_tab(cx));
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.autosave(&|_: &Path| None, window, cx))).unwrap();
    wait_until(cx, "자동 저장", |_| std::fs::read(&path).unwrap() == "# 자동\n\n자동 저장될 글\n".as_bytes());
    wait_until(cx, "자동 저장 끝", |cx| !cx.read(|cx| t.read(cx).is_saving()));
    frame(cx, &h);
    assert_eq!(converted(&log, "CP949"), 1, "자동 저장의 첫 변환");
    assert!(!dialog_open(cx, &h));
    set_text(cx, &h, "# 자동\n\n직접 저장\n", 0..0);
    save_and_wait(cx, &h, &path, "# 자동\n\n직접 저장\n".as_bytes());
    assert_eq!(converted_any(&log), 1, "그 뒤 직접 저장은 알리지 않는다");
}
