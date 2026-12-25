//! 큰 문서 저장의 배경 처리(`tab/save_bg.rs`)와 텍스트팩 바깥 변경 감시(`tab_files.rs`·`area/files.rs`), 2026-11-13.
//!
//! 시험 실행기는 배경 일을 `run_until_parked` 때 돌린다 — 한 `update_window` 안에서 저장을 시작하고 고치면 「쓰는 도중」을 재현한다.

use std::io::Write as _;

use super::*;
use crate::tab::BG_SAVE_MIN_FOR_TEST;

/// 이 시험 스레드에서 작은 글도 배경 저장으로 가게 한다.
fn force_background() {
    BG_SAVE_MIN_FOR_TEST.with(|c| c.set(Some(8)));
}

fn notes(cx: &mut TestAppContext, h: &Harness) -> usize {
    cx.update_window(h.window, |_, window, cx| gpui_kit::component::WindowExt::notifications(window, cx).len()).unwrap()
}

/// 편집기 글을 바꾼다(그리지도, 배경 일을 돌리지도 않는다).
fn edit_now(t: &Entity<MdTab>, value: &str, window: &mut gpui::Window, cx: &mut gpui::App) {
    let editor = t.read(cx).editor().clone();
    let value = value.to_string();
    editor.update(cx, |e, cx| e.set_value(value, window, cx));
}

/// 작은 문서는 예전처럼 곧바로(같은 호출 안에서) 저장된다 — 배경으로 가지 않는다.
#[gpui::test]
fn small_document_still_saves_synchronously(cx: &mut TestAppContext) {
    let h = start(cx);
    let path = save_to(cx, &h, "작은.md", "# 처음\n");
    set_text(cx, &h, "# 처음\n\n고침\n", 0..0);
    let a = area(cx);
    let (saving, on_disk) = cx
        .update_window(h.window, |_, window, cx| {
            a.update(cx, |a, cx| a.save_active(false, window, cx));
            let t = a.read(cx).active_tab().unwrap();
            (t.read(cx).is_saving(), std::fs::read_to_string(&path).unwrap())
        })
        .unwrap();
    assert!(!saving, "작은 문서는 배경 저장이 아니다");
    assert_eq!(on_disk, "# 처음\n\n고침\n", "호출이 끝나기 전에 이미 썼다");
    assert!(!tab_dirty(cx));
}

/// 큰 문서: 저장 중 표시 → 쓰는 동안 고친 글은 수정됨으로 남는다(디스크에는 저장을 누른 때의 글) → 다시 저장하면 새 글.
/// (도는 동안의 동기 저장·다른 이름 저장은 아래 「검토 7」 시험들.)
#[gpui::test]
fn big_save_runs_in_background_and_later_edits_stay_dirty(cx: &mut TestAppContext) {
    let h = start(cx);
    force_background();
    let path = save_to(cx, &h, "큰.md", "# 처음\n");
    set_text(cx, &h, "# 처음\n\n저장할 글 A\n", 0..0);
    let a = area(cx);
    let t = active_tab(cx);
    let (saving, dirty, badge) = cx
        .update_window(h.window, |_, window, cx| {
            a.update(cx, |a, cx| a.save_active(false, window, cx));
            let (saving, dirty, badge) = {
                let r = t.read(cx);
                (r.is_saving(), r.is_dirty(), r.render_saving(cx).is_some())
            };
            // 쓰는 도중 고친다
            edit_now(&t, "# 처음\n\n저장 뒤에 고친 B\n", window, cx);
            (saving, dirty, badge)
        })
        .unwrap();
    assert!(saving && dirty && badge, "배경 저장 중: 수정됨으로 치고 표시가 보인다");
    frame(cx, &h);
    assert!(!cx.read(|cx| t.read(cx).is_saving()), "끝났다");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "# 처음\n\n저장할 글 A\n", "저장을 누른 때의 글");
    assert!(tab_dirty(cx), "쓰는 동안 고친 글은 아직 저장되지 않았다");
    assert!(cx.read(|cx| t.read(cx).render_saving(cx).is_none()), "표시가 사라진다");
    // 바깥 변경으로 착각하지 않는다(자기 쓰기)
    assert!(!cx.read(|cx| t.read(cx).outside_changed()));
    run_command(cx, &h, "file.save");
    frame(cx, &h);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "# 처음\n\n저장 뒤에 고친 B\n");
    assert!(!tab_dirty(cx));
}

/// 도는 동안 다시 저장하면 기다렸다가 한 번 더 쓴다(마지막 글이 디스크에, 수정됨 아님). 닫기는 저장을 묻는다(도는 동안 수정됨).
#[gpui::test]
fn resave_during_background_save_writes_the_latest_text(cx: &mut TestAppContext) {
    let h = start(cx);
    force_background();
    let path = save_to(cx, &h, "다시.md", "# 처음\n");
    set_text(cx, &h, "# 처음\n\n하나\n", 0..0);
    let a = area(cx);
    let t = active_tab(cx);
    cx.update_window(h.window, |_, window, cx| {
        a.update(cx, |a, cx| a.save_active(false, window, cx));
        edit_now(&t, "# 처음\n\n하나\n둘\n", window, cx);
        a.update(cx, |a, cx| a.save_active(false, window, cx));
        // 도는 중에 닫으려 하면 묻는다(조용히 닫히지 않는다)
        let ix = a.read(cx).selected_index();
        a.update(cx, |a, cx| a.close_tab(ix, window, cx));
    })
    .unwrap();
    assert!(dialog_open(cx, &h), "저장 중인 탭을 닫으면 묻는다");
    close_dialog(cx, &h);
    wait_until(cx, "두 번째 저장", |cx| !cx.read(|cx| t.read(cx).is_saving()));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "# 처음\n\n하나\n둘\n");
    assert!(!tab_dirty(cx));
    assert_eq!(tab_count(cx), 2, "닫기를 취소했으니 탭은 남는다(처음 새 문서 + 이 문서)");
}

/// 배경 저장이 실패하면 알리고 수정됨으로 남는다(원래 파일 자리는 그대로).
#[gpui::test]
fn background_save_failure_is_reported_and_stays_dirty(cx: &mut TestAppContext) {
    let h = start(cx);
    force_background();
    let dir = h.work().join("사라질 폴더");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("실패.md");
    std::fs::write(&path, "# 처음\n").unwrap();
    let a = area(cx);
    let p = path.clone();
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![p], window, cx))).unwrap();
    frame(cx, &h);
    set_text(cx, &h, "# 처음\n\n못 쓸 글\n", 0..0);
    // 폴더를 통째로 지운다 → 쓰기 실패(감시가 보기 전에 저장)
    std::fs::remove_dir_all(&dir).unwrap();
    let before = notes(cx, &h);
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.save_active(false, window, cx))).unwrap();
    frame(cx, &h);
    let t = active_tab(cx);
    assert!(!cx.read(|cx| t.read(cx).is_saving()));
    assert!(tab_dirty(cx), "실패하면 수정됨");
    assert!(notes(cx, &h) > before, "실패 알림");
    assert!(!path.exists());
}

/// 큰 텍스트팩도 배경에서 다시 묶고, 다시 묶은 `.textpack` 을 바깥 변경으로 착각하지 않는다.
#[gpui::test]
fn big_textpack_saves_in_background_without_false_alarm(cx: &mut TestAppContext) {
    let h = start(cx);
    force_background();
    let pack = h.work().join("큰 묶음.textpack");
    make_pack(&pack, "# 묶음\n");
    open(cx, &h, &pack);
    set_text(cx, &h, "# 묶음\n\n배경에서 다시 묶기\n", 0..0);
    let t = active_tab(cx);
    run_command(cx, &h, "file.save");
    wait_until(cx, "다시 묶기", |cx| !cx.read(|cx| t.read(cx).is_saving()));
    assert!(pack_text(&pack).contains("배경에서 다시 묶기"));
    assert!(!tab_dirty(cx));
    assert!(!cx.read(|cx| t.read(cx).outside_changed()), "다시 묶은 표식을 옮겼다");
    // 감시 몇 틱: 묻지도 다시 읽지도 않는다
    cx.executor().advance_clock(Duration::from_secs(5));
    frame(cx, &h);
    assert!(!dialog_open(cx, &h));
    assert_eq!(text(cx), "# 묶음\n\n배경에서 다시 묶기\n");
}

/// 텍스트팩 하나를 만든다(감싼 폴더 없이 `text.md`·`info.json`). 크기가 늘 달라지도록 본문 길이가 다르게 부른다.
fn make_pack(path: &Path, text: &str) {
    let tmp = path.with_extension("tmp-pack");
    {
        let f = std::fs::File::create(&tmp).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("info.json", o).unwrap();
        z.write_all(br#"{"version":2,"type":"net.daringfireball.markdown"}"#).unwrap();
        z.start_file("text.md", o).unwrap();
        z.write_all(text.as_bytes()).unwrap();
        z.finish().unwrap();
    }
    std::fs::rename(&tmp, path).unwrap();
}

fn pack_text(pack: &Path) -> String {
    use std::io::Read as _;
    let mut z = zip::ZipArchive::new(std::fs::File::open(pack).unwrap()).unwrap();
    let mut s = String::new();
    z.by_name("text.md").unwrap().read_to_string(&mut s).unwrap();
    s
}

fn open(cx: &mut TestAppContext, h: &Harness, p: &Path) {
    let a = area(cx);
    let p = p.to_path_buf();
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![p], window, cx))).unwrap();
    frame(cx, h);
}

/// 앱 밖에서 `.textpack` 을 바꿨다: 고친 것이 없으면 감시가 조용히 다시 풀어 읽는다(새 작업 폴더) — 일반 문서와 같은 규칙.
#[gpui::test]
fn textpack_changed_outside_is_reloaded_when_clean(cx: &mut TestAppContext) {
    let h = start(cx);
    let pack = h.work().join("밖.textpack");
    make_pack(&pack, "# 처음\n");
    open(cx, &h, &pack);
    let t = active_tab(cx);
    let old_work = cx.read(|cx| t.read(cx).files.bundle.as_ref().and_then(|b| b.work.as_ref().map(|w| w.path().to_path_buf()))).unwrap();
    make_pack(&pack, "# 바깥에서 고친 묶음 본문\n");
    wait_until(cx, "다시 읽기", |cx| text(cx) == "# 바깥에서 고친 묶음 본문\n");
    assert!(!tab_dirty(cx));
    assert_eq!(tab_title(cx), "밖.textpack");
    let new_work = cx.read(|cx| t.read(cx).files.bundle.as_ref().and_then(|b| b.work.as_ref().map(|w| w.path().to_path_buf()))).unwrap();
    assert_ne!(old_work, new_work, "새 작업 폴더에 다시 풀었다");
    assert!(cx.read(|cx| t.read(cx).path().is_some_and(|p| p.starts_with(&new_work))));
    // 다시 고쳐 저장하면 바깥 글 위에 저장된다(묻지 않는다)
    set_text(cx, &h, "# 바깥에서 고친 묶음 본문\n\n더함\n", 0..0);
    run_command(cx, &h, "file.save");
    wait_until(cx, "다시 묶기", |_| pack_text(&pack).contains("더함"));
    assert!(!dialog_open(cx, &h));
}

/// 고친 텍스트팩이 바깥에서 바뀌었다: 활성 탭이면 묻는다. 감시가 보기 전에 저장해도 덮어쓰지 않고 묻는다. 「덮어쓰기」면 표식을 옮기고
/// 저장한다.
#[gpui::test]
fn dirty_textpack_changed_outside_asks_before_overwrite(cx: &mut TestAppContext) {
    let h = start(cx);
    let pack = h.work().join("고친.textpack");
    make_pack(&pack, "# 처음\n");
    open(cx, &h, &pack);
    set_text(cx, &h, "# 처음\n\n앱에서 고침\n", 0..0);
    make_pack(&pack, "# 다른 프로그램이 쓴 본문입니다\n");
    // 감시 틱 전에 바로 저장 → 덮지 않고 묻는다(덮어쓰기 / 다시 불러오기 / 취소 — docs/94 M3)
    run_command(cx, &h, "file.save");
    assert!(dialog_open(cx, &h), "저장 전에 바깥 변경을 묻는다");
    assert_eq!(pack_text(&pack), "# 다른 프로그램이 쓴 본문입니다\n", "덮어쓰지 않았다");
    // 「덮어쓰기」 → 표식을 옮기고 곧바로 저장한다
    click_on(cx, &h, "file-prompt-0");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
    wait_until(cx, "덮어쓰기", |_| pack_text(&pack).contains("앱에서 고침"));
    let t = active_tab(cx);
    assert!(!cx.read(|cx| t.read(cx).outside_changed()), "표식을 옮겼다");
    assert!(!tab_dirty(cx));
}

/// 감시 틱이 고친 텍스트팩의 바깥 변경을 보고 묻는다(활성 탭).
#[gpui::test]
fn ticker_notices_textpack_change_on_dirty_tab(cx: &mut TestAppContext) {
    let h = start(cx);
    let pack = h.work().join("틱.textpack");
    make_pack(&pack, "# 처음\n");
    open(cx, &h, &pack);
    set_text(cx, &h, "# 처음\n\n앱에서 고침\n", 0..0);
    make_pack(&pack, "# 다른 프로그램이 쓴 더 긴 본문\n");
    wait_until(cx, "바깥 변경 물음", |cx| dialog_open(cx, &h));
    assert_eq!(text(cx), "# 처음\n\n앱에서 고침\n", "묻기만 하고 글은 그대로");
}

/// 끝을 기다릴 칸(`None` = 아직, `Some(성공)`).
type Done = std::rc::Rc<std::cell::Cell<Option<bool>>>;

fn done_cell() -> (Done, crate::tab::SaveDone) {
    let cell: Done = Default::default();
    let c = cell.clone();
    (cell, Box::new(move |r, _, _| c.set(Some(r.is_ok()))))
}

fn tab_path(cx: &mut TestAppContext, t: &Entity<MdTab>) -> Option<PathBuf> {
    cx.read(|cx| t.read(cx).path().map(Path::to_path_buf))
}

/// 큰 문서의 「다른 이름으로 저장」(보통 파일 → 보통 파일)은 배경에서: 도는 동안 경로·제목은 그대로(표시는 새 이름), 끝나면 한 번에
/// 새 경로·제목·깨끗함. 원래 파일은 그대로, 자기 쓰기를 바깥 변경으로 읽지 않는다.
#[gpui::test]
fn big_save_as_switches_path_and_title_at_once(cx: &mut TestAppContext) {
    let h = start(cx);
    force_background();
    let old = save_to(cx, &h, "원래.md", "# 처음\n");
    set_text(cx, &h, "# 처음\n\n새 이름으로\n", 0..0);
    let t = active_tab(cx);
    let new = h.work().join("새 이름.md");
    let (cell, done) = done_cell();
    let n2 = new.clone();
    let (saving, path_during, title_during, badge) = cx
        .update_window(h.window, |_, window, cx| {
            t.update(cx, |t, cx| t.save_as_in_background(&n2, &md_studio_document::Options::default(), done, window, cx));
            let r = t.read(cx);
            (r.is_saving(), r.path().map(Path::to_path_buf), r.title(), r.render_saving(cx).is_some())
        })
        .unwrap();
    assert!(saving && badge, "배경에서 쓴다");
    assert_eq!(path_during.as_deref(), Some(old.as_path()), "도는 동안 경로는 그대로");
    assert_eq!(title_during, "원래.md", "도는 동안 제목은 그대로");
    assert!(!cx.read(|cx| t.read(cx).edit_locked()), "링크를 고치지 않는 저장은 편집기를 잠그지 않는다");
    wait_until(cx, "다른 이름 저장", |_| cell.get().is_some());
    assert_eq!(cell.get(), Some(true));
    assert_eq!(tab_path(cx, &t).as_deref(), Some(new.as_path()));
    assert_eq!(tab_title(cx), "새 이름.md");
    assert!(!tab_dirty(cx));
    assert_eq!(std::fs::read_to_string(&new).unwrap(), "# 처음\n\n새 이름으로\n");
    assert_eq!(std::fs::read_to_string(&old).unwrap(), "# 처음\n", "원래 파일은 그대로");
    assert!(!cx.read(|cx| t.read(cx).outside_changed()));
}

/// 배경 다른 이름 저장이 실패하면 아무것도 바뀌지 않는다(경로·제목·수정됨). 저장 창 길에서는 알림.
#[gpui::test]
fn big_save_as_failure_keeps_the_tab(cx: &mut TestAppContext) {
    let h = start(cx);
    force_background();
    let old = save_to(cx, &h, "그대로.md", "# 처음\n");
    set_text(cx, &h, "# 처음\n\n못 쓸 곳\n", 0..0);
    let t = active_tab(cx);
    let before = notes(cx, &h);
    run_command(cx, &h, "file.save_as");
    assert!(cx.did_prompt_for_new_path());
    let bad = h.work().join("없는 폴더").join("x.md");
    cx.simulate_new_path_selection(move |_| Some(bad));
    wait_until(cx, "실패 알림", |cx| notes(cx, &h) > before);
    assert!(!cx.read(|cx| t.read(cx).is_saving()));
    assert_eq!(tab_path(cx, &t).as_deref(), Some(old.as_path()));
    assert_eq!(tab_title(cx), "그대로.md");
    assert!(tab_dirty(cx), "실패하면 수정됨 그대로");
    assert_eq!(std::fs::read_to_string(&old).unwrap(), "# 처음\n");
}

/// 큰 문서의 「TextBundle로 저장」(텍스트팩): 그림 복사·묶기를 배경에서 하고 도는 동안 편집기를 잠근다. 끝나면 고친 링크가 편집기에,
/// 제목·묶음 출처가 한 번에 바뀌고 다시 묶은 표식을 바깥 변경으로 읽지 않는다. 그 뒤 저장 창 길로 보통 파일로 되돌린다(그림 꺼내기).
#[gpui::test]
fn big_save_as_textpack_and_back_in_background(cx: &mut TestAppContext) {
    let h = start(cx);
    force_background();
    let w = h.work();
    std::fs::create_dir_all(w.join("doc.assets")).unwrap();
    std::fs::write(w.join("doc.assets/a.png"), [9u8, 9]).unwrap();
    std::fs::write(w.join("doc.md"), "# doc\n![a](doc.assets/a.png)\n").unwrap();
    open(cx, &h, &w.join("doc.md"));
    let t = active_tab(cx);
    let pack = w.join("묶음.textpack");
    let (cell, done) = done_cell();
    let p2 = pack.clone();
    let (saving, locked) = cx
        .update_window(h.window, |_, window, cx| {
            t.update(cx, |t, cx| t.save_as_in_background(&p2, &md_studio_document::Options::default(), done, window, cx));
            let r = t.read(cx);
            (r.is_saving(), r.edit_locked())
        })
        .unwrap();
    assert!(saving && locked, "링크를 고치는 저장은 도는 동안 편집기를 잠근다");
    assert_eq!(tab_title(cx), "doc.md", "도는 동안 제목은 그대로");
    wait_until(cx, "텍스트팩 저장", |_| cell.get().is_some());
    assert_eq!(cell.get(), Some(true));
    wait_until(cx, "편집기에 고친 링크", |cx| text(cx).contains("![a](assets/a.png)"));
    assert_eq!(tab_title(cx), "묶음.textpack");
    assert!(!tab_dirty(cx));
    assert!(!cx.read(|cx| t.read(cx).edit_locked()));
    assert!(pack_text_any(&pack).contains("assets/a.png"));
    assert!(!cx.read(|cx| t.read(cx).outside_changed()), "다시 묶은 표식을 옮겼다");
    assert!(w.join("doc.md").is_file() && w.join("doc.assets/a.png").is_file(), "원래 파일은 그대로");

    // 묶음 → 보통 파일(저장 창 길, 배경)
    run_command(cx, &h, "file.save_as");
    let back = w.join("back.md");
    let b2 = back.clone();
    cx.simulate_new_path_selection(move |_| Some(b2));
    wait_until(cx, "보통 파일로", |cx| tab_title(cx) == "back.md");
    assert_eq!(std::fs::read(w.join("back.assets/a.png")).unwrap(), [9, 9]);
    wait_until(cx, "편집기에 꺼낸 링크", |cx| text(cx).contains("![a](back.assets/a.png)"));
    assert!(cx.read(|cx| t.read(cx).files.bundle.is_none()), "이제 묶음이 아니다");
    assert!(!tab_dirty(cx));
}

/// 다른 이름 저장이 도는 동안 Ctrl+S: 기다렸다가 **새 경로**에 마지막 글을 쓴다(원래 파일은 그대로).
#[gpui::test]
fn save_during_background_save_as_goes_to_the_new_path(cx: &mut TestAppContext) {
    let h = start(cx);
    force_background();
    let old = save_to(cx, &h, "처음.md", "# 처음\n");
    set_text(cx, &h, "# 처음\n\n하나\n", 0..0);
    let a = area(cx);
    let t = active_tab(cx);
    let new = h.work().join("다음.md");
    let (cell, done) = done_cell();
    let n2 = new.clone();
    cx.update_window(h.window, |_, window, cx| {
        t.update(cx, |t, cx| t.save_as_in_background(&n2, &md_studio_document::Options::default(), done, window, cx));
        edit_now(&t, "# 처음\n\n하나\n둘\n", window, cx);
        a.update(cx, |a, cx| a.save_active(false, window, cx));
    })
    .unwrap();
    wait_until(cx, "이어진 저장", |cx| cell.get().is_some() && !cx.read(|cx| t.read(cx).is_saving()));
    assert_eq!(std::fs::read_to_string(&new).unwrap(), "# 처음\n\n하나\n둘\n");
    assert_eq!(std::fs::read_to_string(&old).unwrap(), "# 처음\n");
    assert!(!tab_dirty(cx));
}

/// 편집기 글은 작아도 그림이 큰 텍스트팩은 다시 묶기를 배경에서 한다(작업 폴더 총 크기 문턱). 그림이 작으면 예전처럼 곧바로.
#[gpui::test]
fn textpack_with_big_images_repacks_in_background(cx: &mut TestAppContext) {
    let h = start(cx);
    BG_SAVE_MIN_FOR_TEST.with(|c| c.set(Some(64 * 1024)));
    let a = area(cx);
    let save_now = |cx: &mut TestAppContext, pack: &Path| {
        open(cx, &h, pack);
        set_text(cx, &h, "# 묶음\n\n고침\n", 0..0);
        let t = active_tab(cx);
        let saving = cx
            .update_window(h.window, |_, window, cx| {
                a.update(cx, |a, cx| a.save_active(false, window, cx));
                t.read(cx).is_saving()
            })
            .unwrap();
        wait_until(cx, "다시 묶기", |cx| !cx.read(|cx| t.read(cx).is_saving()));
        assert!(pack_text(pack).contains("고침"));
        assert!(!tab_dirty(cx));
        saving
    };
    let big = h.work().join("그림 큰.textpack");
    make_pack_with(&big, "# 묶음\n", Some(&vec![7u8; 100 * 1024][..]));
    assert!(save_now(cx, &big), "그림까지 합쳐 문턱 이상 → 배경");
    let small = h.work().join("그림 작은.textpack");
    make_pack_with(&small, "# 묶음\n", Some(&[7u8; 16][..]));
    assert!(!save_now(cx, &small), "작은 묶음은 곧바로");
}

/// 그림 하나를 더한 텍스트팩(`assets/big.png`).
fn make_pack_with(path: &Path, text: &str, image: Option<&[u8]>) {
    let tmp = path.with_extension("tmp-pack");
    {
        let f = std::fs::File::create(&tmp).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("info.json", o).unwrap();
        z.write_all(br#"{"version":2,"type":"net.daringfireball.markdown"}"#).unwrap();
        z.start_file("text.md", o).unwrap();
        z.write_all(text.as_bytes()).unwrap();
        if let Some(bytes) = image {
            z.start_file("assets/big.png", o).unwrap();
            z.write_all(bytes).unwrap();
        }
        z.finish().unwrap();
    }
    std::fs::rename(&tmp, path).unwrap();
}

/// 텍스트팩 안 본문(감싼 폴더가 있어도).
fn pack_text_any(pack: &Path) -> String {
    use std::io::Read as _;
    let mut z = zip::ZipArchive::new(std::fs::File::open(pack).unwrap()).unwrap();
    let name = (0..z.len()).map(|i| z.by_index(i).unwrap().name().to_string()).find(|n| n == "text.md" || n.ends_with("/text.md")).unwrap();
    let mut s = String::new();
    z.by_name(&name).unwrap().read_to_string(&mut s).unwrap();
    s
}

/// 화면의 그 요소를 누른다(선택 대화상자 버튼 `file-prompt-<번호>`).
fn click_on(cx: &mut TestAppContext, h: &Harness, selector: &'static str) {
    frame(cx, h);
    let b = gpui::VisualTestContext::from_window(h.window, cx).debug_bounds(selector).unwrap_or_else(|| panic!("화면에 없다: {selector}"));
    let mut v = gpui::VisualTestContext::from_window(h.window, cx);
    v.simulate_mouse_move(b.center(), None, gpui::Modifiers::none());
    v.simulate_mouse_down(b.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
    v.simulate_mouse_up(b.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
    cx.run_until_parked();
    frame(cx, h);
}

// ── docs/94 「문서 열기·저장」 결함 보강(2026-11-15) ───────────────────────────────────────────────

/// 바깥 변경 정책을 정하고 띄운다.
fn start_with_policy(cx: &mut TestAppContext, policy: md_studio_files::external::ExternalPolicy) -> Harness {
    start_with(cx, move |p| p.workspace.external_change = policy)
}

/// M3: 정책이 `reload` 여도 Ctrl+S 는 편집을 버리지 않고 묻는다. 「덮어쓰기」면 지금 글이 저장된다.
#[gpui::test]
fn save_asks_even_when_policy_is_reload(cx: &mut TestAppContext) {
    let h = start_with_policy(cx, md_studio_files::external::ExternalPolicy::Reload);
    let path = save_to(cx, &h, "정책-다시읽기.md", "# 처음\n");
    set_text(cx, &h, "# 처음\n\n앱에서 고침\n", 0..0);
    std::fs::write(&path, "# 다른 프로그램이 길게 고쳐 쓴 본문\n").unwrap();
    run_command(cx, &h, "file.save");
    assert!(dialog_open(cx, &h), "정책과 무관하게 묻는다");
    assert_eq!(text(cx), "# 처음\n\n앱에서 고침\n", "편집을 버리지 않았다(전에는 여기서 다시 읽었다)");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "# 다른 프로그램이 길게 고쳐 쓴 본문\n", "아직 덮지 않았다");
    click_on(cx, &h, "file-prompt-0");
    settle(cx, &h);
    wait_until(cx, "덮어쓰기", |_| std::fs::read_to_string(&path).unwrap().contains("앱에서 고침"));
    assert!(!tab_dirty(cx) && !dialog_open(cx, &h));
}

/// M3: 정책이 `ignore` 여도 Ctrl+S 는 묻는다(전에는 알림 없이 저장도 하지 않았다). 「다시 불러오기」면 디스크 글, 취소면 그대로.
#[gpui::test]
fn save_asks_even_when_policy_is_ignore(cx: &mut TestAppContext) {
    let h = start_with_policy(cx, md_studio_files::external::ExternalPolicy::Ignore);
    let path = save_to(cx, &h, "정책-무시.md", "# 처음\n");
    set_text(cx, &h, "# 처음\n\n앱에서 고침\n", 0..0);
    std::fs::write(&path, "# 다른 프로그램이 길게 고쳐 쓴 본문\n").unwrap();
    run_command(cx, &h, "file.save");
    assert!(dialog_open(cx, &h), "정책과 무관하게 묻는다");
    // 취소(Esc 자리 = 맨 오른쪽): 아무것도 바뀌지 않는다
    click_on(cx, &h, "file-prompt-2");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h) && tab_dirty(cx));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "# 다른 프로그램이 길게 고쳐 쓴 본문\n");
    // 다시 저장 → 또 묻는다 → 「다시 불러오기」
    run_command(cx, &h, "file.save");
    assert!(dialog_open(cx, &h), "취소한 뒤에도 다시 묻는다");
    click_on(cx, &h, "file-prompt-1");
    settle(cx, &h);
    assert_eq!(text(cx), "# 다른 프로그램이 길게 고쳐 쓴 본문\n");
    assert!(!tab_dirty(cx));
}

/// M3: 닫기 확인의 「저장」도 같은 길이다 — 묻고, 「덮어쓰기」면 저장한 뒤 탭이 닫힌다.
#[gpui::test]
fn close_prompt_save_asks_about_outside_change_then_closes(cx: &mut TestAppContext) {
    let h = start_with_policy(cx, md_studio_files::external::ExternalPolicy::Ignore);
    let path = save_to(cx, &h, "닫기.md", "# 처음\n");
    set_text(cx, &h, "# 처음\n\n앱에서 고침\n", 0..0);
    std::fs::write(&path, "# 다른 프로그램이 길게 고쳐 쓴 본문\n").unwrap();
    let before = tab_count(cx);
    run_command(cx, &h, "file.close");
    assert!(dialog_open(cx, &h), "저장할까요?");
    // 「저장」 → 바깥 변경을 묻는다(탭은 아직 열려 있다)
    click_on(cx, &h, "file-prompt-0");
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "바깥 변경 물음");
    assert_eq!(tab_count(cx), before);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "# 다른 프로그램이 길게 고쳐 쓴 본문\n", "아직 덮지 않았다");
    // 「덮어쓰기」 → 저장하고 닫는다
    click_on(cx, &h, "file-prompt-0");
    settle(cx, &h);
    wait_until(cx, "저장하고 닫기", |cx| tab_count(cx) == before - 1);
    assert!(std::fs::read_to_string(&path).unwrap().contains("앱에서 고침"));
    assert!(!dialog_open(cx, &h));
}

/// H2: 손상 문서는 읽기 전용으로 열리고, 원본에는 저장되지 않으며, 확인을 거쳐 다른 이름으로 저장하면 보통 문서가 된다.
#[gpui::test]
fn damaged_document_opens_read_only_and_saves_under_another_name(cx: &mut TestAppContext) {
    let h = start(cx);
    let path = h.work().join("손상.md");
    let raw = [b'#', b' ', 0xFF, 0xFE, 0xFD, b'a', 0x80, b'\n'];
    std::fs::write(&path, raw).unwrap();
    open(cx, &h, &path);
    let t = active_tab(cx);
    assert!(cx.read(|cx| t.read(cx).document().read_damaged()));
    assert!(cx.read(|cx| crate::tab_flags::is_read_only(&t, cx) && t.read(cx).files.damaged_lock), "읽기 전용으로 연다");
    assert!(!cx.read(|cx| t.read(cx).editor().read(cx).is_editable()), "편집기도 잠겼다");
    // 원본 덮어쓰기는 거절(알림)
    let before = notes(cx, &h);
    run_command(cx, &h, "file.save");
    assert!(notes(cx, &h) > before && !dialog_open(cx, &h));
    assert_eq!(std::fs::read(&path).unwrap(), raw, "원본 바이트는 그대로");
    // 다른 이름으로 저장: 먼저 한 번 알리고 확인받는다 → 저장 창
    let copy = h.work().join("사본.md");
    run_command(cx, &h, "file.save_as");
    assert!(dialog_open(cx, &h), "대체 문자로 굳는다는 확인");
    click_on(cx, &h, "file-prompt-0");
    settle(cx, &h);
    let c2 = copy.clone();
    cx.simulate_new_path_selection(move |_| Some(c2));
    wait_until(cx, "다른 이름 저장", |_| copy.exists());
    frame(cx, &h);
    assert!(std::fs::read_to_string(&copy).unwrap().contains('\u{FFFD}'), "대체 문자로 굳은 사본");
    assert_eq!(std::fs::read(&path).unwrap(), raw, "원본은 그대로");
    assert!(cx.read(|cx| !t.read(cx).document().read_damaged() && !crate::tab_flags::is_read_only(&t, cx) && !t.read(cx).files.damaged_lock), "이제 보통 문서");
    assert_eq!(cx.read(|cx| t.read(cx).path().map(Path::to_path_buf)), Some(copy.clone()));
    // 그 뒤로는 그냥 저장된다
    frame(cx, &h);
    set_text(cx, &h, "# 고침\n", 0..0);
    run_command(cx, &h, "file.save");
    wait_until(cx, "보통 저장", |_| std::fs::read_to_string(&copy).unwrap() == "# 고침\n");
}

/// H2: 손상 문서의 다른 이름 저장에서 원본 경로를 고르면 거절된다(원본 바이트 보호).
#[gpui::test]
fn damaged_document_refuses_save_as_over_the_original(cx: &mut TestAppContext) {
    let h = start(cx);
    let path = h.work().join("손상2.md");
    let raw = [b'a', 0xFF, 0xFE, 0xFD, b'b', 0x80];
    std::fs::write(&path, raw).unwrap();
    open(cx, &h, &path);
    run_command(cx, &h, "file.save_as");
    click_on(cx, &h, "file-prompt-0");
    settle(cx, &h);
    let before = notes(cx, &h);
    let same = path.clone();
    cx.simulate_new_path_selection(move |_| Some(same));
    wait_until(cx, "거절 알림", |cx| notes(cx, &h) > before);
    assert_eq!(std::fs::read(&path).unwrap(), raw);
    let t = active_tab(cx);
    assert!(cx.read(|cx| t.read(cx).document().read_damaged() && crate::tab_flags::is_read_only(&t, cx)));
}

/// L6: 줄 끝이 섞인 파일을 열면 알리고, 저장하면 많은 쪽으로 통일된다.
#[gpui::test]
fn mixed_line_endings_are_announced_on_open(cx: &mut TestAppContext) {
    let h = start(cx);
    let path = h.work().join("섞임.md");
    std::fs::write(&path, "a\nb\nc\r\nd\n").unwrap();
    let before = notes(cx, &h);
    open(cx, &h, &path);
    assert!(notes(cx, &h) > before, "섞인 줄 끝 알림");
    set_text(cx, &h, "a\nb\nc\nd\ne\n", 0..0);
    run_command(cx, &h, "file.save");
    wait_until(cx, "저장", |_| std::fs::read(&path).unwrap() == b"a\nb\nc\nd\ne\n");
    // 섞이지 않은 파일은 알리지 않는다
    let plain = h.work().join("안섞임.md");
    std::fs::write(&plain, "a\r\nb\r\n").unwrap();
    let before = notes(cx, &h);
    open(cx, &h, &plain);
    assert_eq!(notes(cx, &h), before);
}

/// M4·L1: 자동 저장은 작은 문서도 배경 저장 길로 간다(호출 안에서는 아직 쓰지 않았다) — 「저장하는 중」 표시는 띄우지 않는다. 도는 동안의
/// 동기 「다른 이름으로 저장」(MCP·스크립트)은 거절하지 않고 쓰며(검토 7), 자동 저장이 끝나도 경로·기준값은 그 저장이 옮긴 것이 남는다.
#[gpui::test]
fn autosave_goes_through_background_save_for_small_documents(cx: &mut TestAppContext) {
    let h = start(cx);
    let path = save_to(cx, &h, "자동.md", "# 처음\n");
    set_text(cx, &h, "# 처음\n\n자동 저장될 글\n", 0..0);
    let (a, t) = (area(cx), active_tab(cx));
    let other = h.work().join("다른.md");
    let (saving, badge, on_disk, save_as) = cx
        .update_window(h.window, |_, window, cx| {
            a.update(cx, |a, cx| a.autosave(&|_: &Path| None, window, cx));
            let opts = md_studio_document::Options::default();
            let save_as = t.update(cx, |t, cx| t.save_as(&other, &opts, cx));
            (t.read(cx).is_saving(), t.read(cx).render_saving(cx).is_some(), std::fs::read_to_string(&path).unwrap(), save_as)
        })
        .unwrap();
    assert!(saving, "배경 저장 길");
    assert!(!badge, "작은 문서의 자동 저장은 표시를 띄우지 않는다");
    assert_eq!(on_disk, "# 처음\n", "UI 스레드에서 쓰지 않았다");
    assert!(save_as.is_ok(), "자동 저장과 겹쳐도 동기 다른 이름 저장은 된다: {save_as:?}");
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "# 처음\n\n자동 저장될 글\n", "호출 안에서 썼다");
    wait_until(cx, "자동 저장", |_| std::fs::read_to_string(&path).unwrap().contains("자동 저장될 글"));
    wait_until(cx, "저장 끝", |cx| !cx.read(|cx| t.read(cx).is_saving()));
    assert!(!tab_dirty(cx));
    // 자동 저장의 결과(옛 경로·옛 표식)를 문서에 되돌려 놓지 않는다(L1 — 두 쓰기가 경로·기준값을 두고 엇갈리지 않는다)
    assert_eq!(cx.read(|cx| t.read(cx).path().map(Path::to_path_buf)), Some(other.clone()), "경로는 다른 이름 저장이 옮긴 곳");
    assert!(!cx.read(|cx| t.read(cx).outside_changed()));
    cx.executor().advance_clock(Duration::from_secs(5));
    frame(cx, &h);
    assert!(!dialog_open(cx, &h) && !tab_dirty(cx));
    assert_eq!(text(cx), "# 처음\n\n자동 저장될 글\n");
}

/// L5: 자동 저장 실패는 탭마다 한 번만 알린다. 다시 성공한 뒤의 실패는 다시 알린다.
#[gpui::test]
fn autosave_failure_is_reported_once_per_tab(cx: &mut TestAppContext) {
    let h = start(cx);
    let dir = h.work().join("자동 저장 폴더");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("실패.md");
    std::fs::write(&path, "# 처음\n").unwrap();
    open(cx, &h, &path);
    set_text(cx, &h, "# 처음\n\n못 쓸 글\n", 0..0);
    // 폴더 자리에 파일을 둔다 → 쓰기 실패. 표식은 「사라졌다」 = 바깥 변경이 아니라 자동 저장이 시도한다
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::write(&dir, b"x").unwrap();
    let (a, t) = (area(cx), active_tab(cx));
    let autosave = |cx: &mut TestAppContext| {
        // 사라진 파일의 표식을 맞춰 둔다(감시가 「사라졌다」를 처리한 뒤와 같다)
        cx.update_window(h.window, |_, window, cx| {
            t.update(cx, |t, _| t.restamp_outside());
            a.update(cx, |a, cx| a.autosave(&|_: &Path| None, window, cx));
        })
        .unwrap();
        wait_until(cx, "자동 저장 끝", |cx| !cx.read(|cx| t.read(cx).is_saving()));
        frame(cx, &h);
    };
    let before = notes(cx, &h);
    autosave(cx);
    assert_eq!(notes(cx, &h), before + 1, "첫 실패는 알린다");
    assert!(tab_dirty(cx));
    autosave(cx);
    autosave(cx);
    assert_eq!(notes(cx, &h), before + 1, "같은 탭의 되풀이 실패는 다시 알리지 않는다");
    // 쓸 수 있게 되면 성공하고, 그 뒤의 실패는 다시 알린다
    std::fs::remove_file(&dir).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    autosave(cx);
    assert!(!tab_dirty(cx) && path.exists());
    assert!(!cx.read(|cx| t.read(cx).files.autosave_warned));
    set_text(cx, &h, "# 처음\n\n또 못 쓸 글\n", 0..0);
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::write(&dir, b"x").unwrap();
    autosave(cx);
    assert_eq!(notes(cx, &h), before + 2, "다시 성공한 뒤의 실패는 다시 알린다");
    let _ = std::fs::remove_file(&dir);
}

/// M1: 열려 있는 텍스트팩의 이름을 탐색기에서 바꾸면 탭의 묶음 경로가 따라간다 — 다음 저장이 새 이름에 쓰고 옛 이름을 되살리지 않는다.
#[gpui::test]
fn renamed_textpack_is_followed_by_its_tab(cx: &mut TestAppContext) {
    let h = start(cx);
    let (old, new) = (h.work().join("옛 이름.textpack"), h.work().join("새 이름.textpack"));
    make_pack(&old, "# 처음\n");
    open(cx, &h, &old);
    let (a, t) = (area(cx), active_tab(cx));
    std::fs::rename(&old, &new).unwrap();
    let (o, n) = (old.clone(), new.clone());
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.follow_move(&o, &n, window, cx))).unwrap();
    frame(cx, &h);
    assert_eq!(cx.read(|cx| t.read(cx).user_path()), Some(new.clone()), "묶음 경로가 따라갔다");
    assert_eq!(tab_title(cx), "새 이름.textpack");
    assert!(!cx.read(|cx| t.read(cx).outside_changed()), "옮긴 것을 바깥 변경으로 읽지 않는다");
    set_text(cx, &h, "# 처음\n\n이름을 바꾼 뒤 고침\n", 0..0);
    run_command(cx, &h, "file.save");
    wait_until(cx, "새 이름에 저장", |_| pack_text(&new).contains("이름을 바꾼 뒤 고침"));
    assert!(!dialog_open(cx, &h) && !tab_dirty(cx));
    assert!(!old.exists(), "옛 이름으로 다시 만들지 않는다");
    // 세션에도 새 경로로 실린다
    let snap = cx.read(|cx| a.read(cx).snapshot(cx));
    assert!(snap.tabs.iter().any(|s| Path::new(&s.path) == new) && !snap.tabs.iter().any(|s| Path::new(&s.path) == old));
}

/// M1: 열려 있는 TextBundle 폴더(또는 그 위 폴더)의 이름을 바꾸면 묶음 경로·뿌리·본문 파일이 함께 따라간다.
#[gpui::test]
fn renamed_textbundle_folder_is_followed_by_its_tab(cx: &mut TestAppContext) {
    let h = start(cx);
    let parent = h.work().join("폴더");
    let old = parent.join("옛 묶음.textbundle");
    std::fs::create_dir_all(old.join("assets")).unwrap();
    std::fs::write(old.join("text.md"), "# 묶음\n").unwrap();
    std::fs::write(old.join("info.json"), br#"{"version":2,"type":"net.daringfireball.markdown"}"#).unwrap();
    open(cx, &h, &old);
    let (a, t) = (area(cx), active_tab(cx));
    let follow = |cx: &mut TestAppContext, o: &Path, n: &Path| {
        std::fs::rename(o, n).unwrap();
        let (o, n) = (o.to_path_buf(), n.to_path_buf());
        cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.follow_move(&o, &n, window, cx))).unwrap();
        frame(cx, &h);
    };
    // 묶음 폴더 이름 바꾸기
    let new = parent.join("새 묶음.textbundle");
    follow(cx, &old, &new);
    let state = |cx: &mut TestAppContext| cx.read(|cx| {
        let r = t.read(cx);
        let b = r.files.bundle.as_ref().unwrap();
        (b.bundle.clone(), b.layout.root.clone(), b.layout.text_file.clone(), r.path().map(Path::to_path_buf))
    });
    assert_eq!(state(cx), (new.clone(), new.clone(), new.join("text.md"), Some(new.join("text.md"))));
    assert_eq!(tab_title(cx), "새 묶음.textbundle");
    set_text(cx, &h, "# 묶음\n\n고침\n", 0..0);
    let before = notes(cx, &h);
    run_command(cx, &h, "file.save");
    wait_until(cx, "저장", |_| std::fs::read_to_string(new.join("text.md")).unwrap().contains("고침"));
    assert_eq!(notes(cx, &h), before, "저장 오류 없음(전에는 info.json 을 옛 폴더에 쓰려다 실패)");
    assert!(!old.exists() && !tab_dirty(cx));
    // 위 폴더 옮기기
    let parent2 = h.work().join("옮긴 폴더");
    follow(cx, &parent, &parent2);
    let moved = parent2.join("새 묶음.textbundle");
    assert_eq!(state(cx), (moved.clone(), moved.clone(), moved.join("text.md"), Some(moved.join("text.md"))));
    set_text(cx, &h, "# 묶음\n\n또 고침\n", 0..0);
    run_command(cx, &h, "file.save");
    wait_until(cx, "옮긴 뒤 저장", |_| std::fs::read_to_string(moved.join("text.md")).unwrap().contains("또 고침"));
    assert!(!parent.exists());
}

// ── 2026-11-15 독립 검토: 저장·감시·열기 결함(검토 1·2·3·6·7·8) ─────────────────────────────────────

/// 감시 틱을 몇 번 돌린다(표식 읽기는 배경 스레드라 틱마다 한 번 더 돌려 받는다).
fn run_ticks(cx: &mut TestAppContext, h: &Harness, n: usize) {
    for _ in 0..n {
        cx.executor().advance_clock(Duration::from_millis(1600));
        cx.run_until_parked();
    }
    frame(cx, h);
}

/// 배경 저장을 시작하고, 그 쓰기가 나가기 전에 탐색기에서 이름을 바꾼다(`old` → `new`). 시험 실행기는 배경 일을 이 호출이 끝난 뒤에
/// 돌리므로 쓰기는 늘 이름을 바꾼 **뒤에** 시작 때의 (옛) 경로로 나간다.
fn save_then_rename(cx: &mut TestAppContext, h: &Harness, old: &Path, new: &Path) {
    let a = area(cx);
    let (o, n) = (old.to_path_buf(), new.to_path_buf());
    cx.update_window(h.window, |_, window, cx| {
        a.update(cx, |a, cx| a.save_active(false, window, cx));
        std::fs::rename(&o, &n).unwrap();
        a.update(cx, |a, cx| a.follow_move(&o, &n, window, cx));
    })
    .unwrap();
}

/// 검토 1(보통 파일): 배경 저장 도중 이름을 바꾸면 저장이 끝난 뒤 새 이름을 따라간다 — 옛 이름으로 파일이 되살아나지 않고, 새 이름
/// 파일에 마지막 편집이 있으며, 감시가 그것을 「바깥 변경」으로 읽어 편집을 버리지 않는다. 전에는 `finish_save` 가 경로를 옛 것으로 되돌렸다.
#[gpui::test]
fn rename_during_background_save_is_followed_after_the_write(cx: &mut TestAppContext) {
    let h = start(cx);
    force_background();
    let old = save_to(cx, &h, "옛 이름.md", "# 처음\n");
    let edit = "# 처음\n\n이름을 바꾸는 사이의 편집\n";
    set_text(cx, &h, edit, 0..0);
    let t = active_tab(cx);
    let new = h.work().join("새 이름.md");
    save_then_rename(cx, &h, &old, &new);
    assert!(cx.read(|cx| t.read(cx).is_saving()), "아직 쓰는 중");
    wait_until(cx, "저장 끝", |cx| !cx.read(|cx| t.read(cx).is_saving()));
    assert!(!old.exists(), "옛 이름으로 파일이 되살아나지 않는다");
    assert_eq!(std::fs::read_to_string(&new).unwrap(), edit, "마지막 편집은 새 이름 파일에");
    assert_eq!(tab_path(cx, &t).as_deref(), Some(new.as_path()), "경로가 따라갔다");
    assert_eq!(tab_title(cx), "새 이름.md");
    assert!(!tab_dirty(cx));
    assert!(!cx.read(|cx| t.read(cx).outside_changed()), "새 이름 파일을 바깥 변경으로 읽지 않는다");
    run_ticks(cx, &h, 3);
    assert!(!dialog_open(cx, &h));
    assert_eq!(text(cx), edit, "감시가 다시 읽어 편집을 버리지 않는다");
    // 그 뒤의 저장도 새 이름에
    set_text(cx, &h, "# 처음\n\n이름을 바꾼 뒤의 편집\n", 0..0);
    run_command(cx, &h, "file.save");
    wait_until(cx, "새 이름에 저장", |_| std::fs::read_to_string(&new).unwrap().contains("바꾼 뒤의 편집"));
    assert!(!old.exists());
}

/// 검토 1(텍스트팩): 배경에서 다시 묶는 도중 `.textpack` 이름을 바꾸면 — 전에는 옛 이름으로 다시 묶여 파일이 되살아나고, 옛 파일의
/// 표식이 새 이름에 붙어 다음 틱에 깨끗한 탭이 묻지 않고 다시 읽혔다(마지막 편집이 사라졌다).
#[gpui::test]
fn textpack_renamed_during_background_save_keeps_the_last_edit(cx: &mut TestAppContext) {
    let h = start(cx);
    force_background();
    let (old, new) = (h.work().join("a.textpack"), h.work().join("b.textpack"));
    make_pack(&old, "# 처음\n");
    open(cx, &h, &old);
    let edit = "# 처음\n\n다시 묶는 사이에 이름이 바뀐 편집\n";
    set_text(cx, &h, edit, 0..0);
    let t = active_tab(cx);
    save_then_rename(cx, &h, &old, &new);
    wait_until(cx, "다시 묶기 끝", |cx| !cx.read(|cx| t.read(cx).is_saving()));
    assert!(!old.exists(), "옛 이름의 텍스트팩이 되살아나지 않는다");
    assert_eq!(pack_text(&new), edit, "새 이름의 텍스트팩에 마지막 편집");
    assert_eq!(cx.read(|cx| t.read(cx).user_path()), Some(new.clone()));
    assert_eq!(tab_title(cx), "b.textpack");
    assert!(!tab_dirty(cx));
    assert!(!cx.read(|cx| t.read(cx).outside_changed()), "표식은 새 이름 파일의 것");
    run_ticks(cx, &h, 3);
    assert!(!dialog_open(cx, &h));
    assert_eq!(text(cx), edit, "감시가 옛 본문으로 다시 읽지 않는다");
}

/// 검토 1(TextBundle 폴더): 배경 저장 도중 묶음 폴더 이름을 바꾸면 옛 폴더로 나간 쓰기는 실패한다 — 알리지 않고 새 경로에 다시 쓴다.
#[gpui::test]
fn textbundle_folder_renamed_during_background_save_is_saved_at_the_new_path(cx: &mut TestAppContext) {
    let h = start(cx);
    force_background();
    let (old, new) = (h.work().join("옛 묶음.textbundle"), h.work().join("새 묶음.textbundle"));
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("text.md"), "# 묶음\n").unwrap();
    std::fs::write(old.join("info.json"), br#"{"version":2,"type":"net.daringfireball.markdown"}"#).unwrap();
    open(cx, &h, &old);
    let edit = "# 묶음\n\n폴더 이름이 바뀌는 사이의 편집\n";
    set_text(cx, &h, edit, 0..0);
    let t = active_tab(cx);
    let before = notes(cx, &h);
    save_then_rename(cx, &h, &old, &new);
    wait_until(cx, "새 경로에 저장", |cx| !cx.read(|cx| t.read(cx).is_saving()));
    assert_eq!(std::fs::read_to_string(new.join("text.md")).unwrap(), edit);
    assert!(!old.exists(), "옛 폴더가 되살아나지 않는다");
    assert_eq!(notes(cx, &h), before, "저장 오류를 알리지 않는다(새 경로에 다시 썼다)");
    assert!(!tab_dirty(cx));
    assert_eq!(cx.read(|cx| (t.read(cx).user_path(), t.read(cx).path().map(Path::to_path_buf))), (Some(new.clone()), Some(new.join("text.md"))));
    assert_eq!(tab_title(cx), "새 묶음.textbundle");
}

/// 검토 7: 배경 저장이 도는 동안 고른 「다른 이름으로 저장」은 거절되지 않고 줄을 선다 — 그 저장이 끝난 뒤 그때의 글로 새 경로에 쓴다.
/// 저장 창 길도 같다(전에는 자동 저장과 겹치면 「저장하는 중」 알림으로 끝났다).
#[gpui::test]
fn save_as_during_background_save_waits_its_turn(cx: &mut TestAppContext) {
    let h = start(cx);
    force_background();
    let old = save_to(cx, &h, "줄-처음.md", "# 처음\n");
    set_text(cx, &h, "# 처음\n\n하나\n", 0..0);
    let (a, t) = (area(cx), active_tab(cx));
    let new = h.work().join("줄-다음.md");
    let (cell, done) = done_cell();
    let n2 = new.clone();
    cx.update_window(h.window, |_, window, cx| {
        a.update(cx, |a, cx| a.save_active(false, window, cx));
        edit_now(&t, "# 처음\n\n하나\n둘\n", window, cx);
        t.update(cx, |t, cx| t.save_as_in_background(&n2, &md_studio_document::Options::default(), done, window, cx));
    })
    .unwrap();
    assert_eq!(cell.get(), None, "거절하지 않고 기다린다");
    wait_until(cx, "이어진 다른 이름 저장", |cx| cell.get().is_some() && !cx.read(|cx| t.read(cx).is_saving()));
    assert_eq!(cell.get(), Some(true));
    assert_eq!(std::fs::read_to_string(&old).unwrap(), "# 처음\n\n하나\n", "먼저 돌던 저장은 원래 파일에");
    assert_eq!(std::fs::read_to_string(&new).unwrap(), "# 처음\n\n하나\n둘\n", "다른 이름 저장은 차례가 왔을 때의 글로");
    assert_eq!(tab_path(cx, &t).as_deref(), Some(new.as_path()));
    assert!(!tab_dirty(cx));

    // 저장 창 길: 자동 저장이 도는 중에 「다른 이름으로 저장」 — 저장 창이 뜨고(알림으로 거절하지 않는다) 고른 경로에 저장된다
    set_text(cx, &h, "# 처음\n\n하나\n둘\n셋\n", 0..0);
    let before = notes(cx, &h);
    let saving = cx
        .update_window(h.window, |_, window, cx| {
            a.update(cx, |a, cx| a.autosave(&|_: &Path| None, window, cx));
            let saving = t.read(cx).is_saving();
            a.update(cx, |a, cx| a.save_active(true, window, cx));
            saving
        })
        .unwrap();
    assert!(saving, "자동 저장이 도는 중");
    assert!(cx.did_prompt_for_new_path(), "저장 창이 뜬다");
    let third = h.work().join("줄-셋째.md");
    let t3 = third.clone();
    cx.simulate_new_path_selection(move |_| Some(t3));
    wait_until(cx, "저장 창 길", |cx| tab_path(cx, &t).as_deref() == Some(third.as_path()) && !cx.read(|cx| t.read(cx).is_saving()));
    assert_eq!(std::fs::read_to_string(&third).unwrap(), "# 처음\n\n하나\n둘\n셋\n");
    assert_eq!(notes(cx, &h), before, "거절 알림이 없다");
    assert!(!tab_dirty(cx));
}

/// 검토 7: 자동 저장이 도는 중의 동기 저장(MCP `save_document`·스크립트)은 거절되지 않는다. 두 쓰기가 같은 파일에 엇갈려도 끝에는
/// 마지막 글이 디스크에 있고, 자기 쓰기를 바깥 변경으로 읽지 않는다.
#[gpui::test]
fn sync_save_during_autosave_is_not_refused(cx: &mut TestAppContext) {
    let h = start(cx);
    let path = save_to(cx, &h, "동기.md", "# 처음\n");
    set_text(cx, &h, "# 처음\n\n자동 저장이 집은 글\n", 0..0);
    let (a, t) = (area(cx), active_tab(cx));
    let last = "# 처음\n\n동기 저장이 쓴 마지막 글\n";
    let (saved, on_disk, saving) = cx
        .update_window(h.window, |_, window, cx| {
            a.update(cx, |a, cx| a.autosave(&|_: &Path| None, window, cx));
            edit_now(&t, last, window, cx);
            let opts = md_studio_document::Options::default();
            let saved = t.update(cx, |t, cx| t.save(&opts, cx));
            (saved, std::fs::read_to_string(&path).unwrap(), t.read(cx).is_saving())
        })
        .unwrap();
    assert!(saved.is_ok(), "「저장하는 중」 오류가 나지 않는다: {saved:?}");
    assert_eq!(on_disk, last, "호출 안에서 썼다");
    assert!(saving, "자동 저장은 아직 도는 중");
    wait_until(cx, "저장 끝", |cx| !cx.read(|cx| t.read(cx).is_saving()));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), last, "자동 저장의 옛 글이 나중에 놓여도 마지막 글로 다시 쓴다");
    assert!(!tab_dirty(cx));
    assert!(!cx.read(|cx| t.read(cx).outside_changed()));
    run_ticks(cx, &h, 3);
    assert!(!dialog_open(cx, &h));
    assert_eq!(text(cx), last);
    // 다른 이름 저장이 도는 중에는 여전히 거절한다(경로·묶음을 두고 엇갈린다)
    force_background();
    set_text(cx, &h, "# 처음\n\n다른 이름으로\n", 0..0);
    let other = h.work().join("동기-다른.md");
    let (_cell, done) = done_cell();
    let refused = cx
        .update_window(h.window, |_, window, cx| {
            let opts = md_studio_document::Options::default();
            t.update(cx, |t, cx| t.save_as_in_background(&other, &opts, done, window, cx));
            t.update(cx, |t, cx| t.save(&opts, cx)).is_err()
        })
        .unwrap();
    assert!(refused, "다른 이름 저장 중의 동기 저장은 거절");
    wait_until(cx, "다른 이름 저장 끝", |cx| !cx.read(|cx| t.read(cx).is_saving()));
}

/// 검토 3 공통: 고친 문서를 바깥에서 바꾸고 Ctrl+S → 충돌 상자에서 「취소」. (띄운 앱, 파일 경로)
fn cancel_save_conflict(cx: &mut TestAppContext, policy: md_studio_files::external::ExternalPolicy) -> (Harness, PathBuf) {
    let h = start_with_policy(cx, policy);
    let path = save_to(cx, &h, "충돌-취소.md", "# 처음\n");
    set_text(cx, &h, "# 처음\n\n앱에서 고침\n", 0..0);
    std::fs::write(&path, "# 다른 프로그램이 길게 고쳐 쓴 본문\n").unwrap();
    run_command(cx, &h, "file.save");
    assert!(dialog_open(cx, &h), "충돌 상자");
    click_on(cx, &h, "file-prompt-2");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
    (h, path)
}

/// 검토 3(`reload` 정책): 충돌 상자에서 취소한 뒤 감시가 편집을 버리고 다시 읽지 않는다. 다음 Ctrl+S 는 다시 묻는다.
#[gpui::test]
fn cancelled_save_conflict_is_not_reloaded_by_the_watcher(cx: &mut TestAppContext) {
    let (h, path) = cancel_save_conflict(cx, md_studio_files::external::ExternalPolicy::Reload);
    run_ticks(cx, &h, 4);
    assert_eq!(text(cx), "# 처음\n\n앱에서 고침\n", "취소했는데 편집을 버리고 다시 읽지 않는다");
    assert!(tab_dirty(cx) && !dialog_open(cx, &h));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "# 다른 프로그램이 길게 고쳐 쓴 본문\n");
    run_command(cx, &h, "file.save");
    assert!(dialog_open(cx, &h), "다음 저장은 다시 묻는다");
    close_dialog(cx, &h);
}

/// 검토 3(`ignore` 정책): 취소한 뒤 감시가 표식을 옮기지 않는다 — 다음 Ctrl+S 가 묻지 않고 덮어쓰지 않는다.
#[gpui::test]
fn cancelled_save_conflict_still_asks_on_the_next_save(cx: &mut TestAppContext) {
    let (h, path) = cancel_save_conflict(cx, md_studio_files::external::ExternalPolicy::Ignore);
    run_ticks(cx, &h, 4);
    let t = active_tab(cx);
    assert!(cx.read(|cx| t.read(cx).outside_changed()), "표식을 옮기지 않았다");
    run_command(cx, &h, "file.save");
    assert!(dialog_open(cx, &h), "묻지 않고 덮지 않는다");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "# 다른 프로그램이 길게 고쳐 쓴 본문\n");
    close_dialog(cx, &h);
}

/// 검토 3(`ask` 정책): 취소한 뒤 감시 상자가 한 번 더 뜨지 않는다. 디스크가 **또** 바뀌면 다시 판정한다(묻는다).
#[gpui::test]
fn cancelled_save_conflict_is_asked_again_only_when_the_disk_changes_again(cx: &mut TestAppContext) {
    let (h, path) = cancel_save_conflict(cx, md_studio_files::external::ExternalPolicy::Ask);
    run_ticks(cx, &h, 4);
    assert!(!dialog_open(cx, &h), "같은 표식을 감시가 또 묻지 않는다");
    assert_eq!(text(cx), "# 처음\n\n앱에서 고침\n");
    std::fs::write(&path, "# 다른 프로그램이 한 번 더, 더 길게 고쳐 쓴 본문\n").unwrap();
    wait_until(cx, "디스크가 또 바뀌면 묻는다", |cx| dialog_open(cx, &h));
    assert_eq!(text(cx), "# 처음\n\n앱에서 고침\n");
    close_dialog(cx, &h);
}

/// 텍스트팩 하나(본문은 바이트 그대로 — 손상 문서용).
fn make_pack_raw(path: &Path, text: &[u8]) {
    let f = std::fs::File::create(path).unwrap();
    let mut z = zip::ZipWriter::new(f);
    let o = zip::write::SimpleFileOptions::default();
    z.start_file("info.json", o).unwrap();
    z.write_all(br#"{"version":2,"type":"net.daringfireball.markdown"}"#).unwrap();
    z.start_file("text.md", o).unwrap();
    z.write_all(text).unwrap();
    z.finish().unwrap();
}

/// 검토 2: 손상된 묶음 문서를 **표기만 다른 같은 묶음**(정션·심볼릭 링크 너머의 경로)으로 「다른 이름으로 저장」해도 원본을 덮지
/// 않는다 — 동기 길·배경 길, 텍스트팩·TextBundle 폴더 모두 거절한다. 전에는 글자 비교뿐이라 새 묶음 갈래로 빠져 손상 본문으로 덮었다.
#[gpui::test]
fn damaged_bundle_save_as_through_an_alias_does_not_overwrite_the_original(cx: &mut TestAppContext) {
    let h = start(cx);
    let (real, link) = (h.work().join("real"), h.work().join("alias"));
    std::fs::create_dir_all(&real).unwrap();
    if !crate::bundle_save::alias_dir_for_test(&real, &link) {
        eprintln!("폴더 별칭(정션·심볼릭 링크)을 만들 수 없어 건너뜀");
        return;
    }
    let raw: &[u8] = &[b'#', b' ', 0xFF, 0xFE, 0xFD, b'a', 0x80, b'\n'];
    let opts = md_studio_document::Options::default();
    let try_both = |cx: &mut TestAppContext, via: &Path| {
        let t = active_tab(cx);
        assert!(cx.read(|cx| t.read(cx).document().read_damaged()), "손상 문서");
        let v = via.to_path_buf();
        let sync = cx.update_window(h.window, |_, _, cx| t.update(cx, |t, cx| t.save_as(&v, &opts, cx))).unwrap();
        assert!(matches!(sync, Err(md_studio_document::Error::Damaged)), "동기 길: {sync:?}");
        let (cell, done) = done_cell();
        let v = via.to_path_buf();
        cx.update_window(h.window, |_, window, cx| t.update(cx, |t, cx| t.save_as_in_background(&v, &opts, done, window, cx))).unwrap();
        wait_until(cx, "배경 길", |_| cell.get().is_some());
        assert_eq!(cell.get(), Some(false), "배경 길도 거절");
    };
    // 텍스트팩
    let pack = real.join("bad.textpack");
    make_pack_raw(&pack, raw);
    let before = std::fs::read(&pack).unwrap();
    open(cx, &h, &pack);
    try_both(cx, &link.join("bad.textpack"));
    assert_eq!(std::fs::read(&pack).unwrap(), before, "텍스트팩 원본은 그대로");
    // TextBundle 폴더
    let folder = real.join("bad.textbundle");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("text.md"), raw).unwrap();
    std::fs::write(folder.join("info.json"), br#"{"version":2,"type":"net.daringfireball.markdown"}"#).unwrap();
    open(cx, &h, &folder);
    try_both(cx, &link.join("bad.textbundle"));
    assert_eq!(std::fs::read(folder.join("text.md")).unwrap(), raw, "폴더 묶음의 원본 본문은 그대로");
}

/// 검토 2: 표기만 다른 같은 파일(정션 너머의 경로)은 탭 둘로 열리지 않는다 — 보통 파일·텍스트팩. 다른 파일은 따로 열린다.
#[gpui::test]
fn same_file_through_an_alias_path_opens_one_tab(cx: &mut TestAppContext) {
    let h = start(cx);
    let (real, link) = (h.work().join("real"), h.work().join("alias"));
    std::fs::create_dir_all(&real).unwrap();
    if !crate::bundle_save::alias_dir_for_test(&real, &link) {
        eprintln!("폴더 별칭(정션·심볼릭 링크)을 만들 수 없어 건너뜀");
        return;
    }
    std::fs::write(real.join("a.md"), "# a\n").unwrap();
    std::fs::write(real.join("b.md"), "# b\n").unwrap();
    make_pack(&real.join("p.textpack"), "# 묶음\n");
    open(cx, &h, &real.join("a.md"));
    let n = tab_count(cx);
    let first = active_tab(cx);
    open(cx, &h, &link.join("a.md"));
    assert_eq!(tab_count(cx), n, "같은 파일은 그 탭으로");
    assert!(active_tab(cx) == first);
    open(cx, &h, &real.join("p.textpack"));
    assert_eq!(tab_count(cx), n + 1);
    open(cx, &h, &link.join("p.textpack"));
    assert_eq!(tab_count(cx), n + 1, "같은 텍스트팩도 그 탭으로");
    open(cx, &h, &link.join("b.md"));
    assert_eq!(tab_count(cx), n + 2, "다른 파일은 따로 열린다");
}

/// 검토 6: 북마크를 고치고 곧바로 끝내도(주기 쓰기 2초 전) 종료 가드가 북마크 파일을 맞춰 쓴다.
#[gpui::test]
fn bookmarks_are_flushed_by_the_quit_guard(cx: &mut TestAppContext) {
    let h = start(cx);
    save_to(cx, &h, "bm-quit.md", "a\nb\nc\n");
    let file = crate::data_dir().expect("시험 데이터 폴더").join(md_studio_structure::bookmarks::FILE_NAME);
    focus_editor(cx, &h);
    run_command(cx, &h, "go.bookmark_toggle");
    let t = active_tab(cx);
    assert_eq!(cx.read(|cx| t.read(cx).primary_editor().read(cx).bookmarks().len()), 1, "북마크를 걸었다");
    let written = |file: &Path| std::fs::read_to_string(file).is_ok_and(|s| s.contains("bm-quit.md"));
    assert!(!written(&file), "주기 쓰기(2초 뒤)는 아직 돌지 않았다");
    let ok = cx.update_window(h.window, |_, window, cx| crate::area::quit_guard(window, cx)).unwrap();
    assert!(ok, "저장할 것이 없어 끝내기를 허락한다");
    assert!(written(&file), "끝내기 전에 북마크를 썼다");
}

/// 검토 8: 끝나지 않는 열기는 기한이 지나면 그 파일만 포기하고 알린다 — 줄을 선 다음 문서가 열리고, 열기 줄이 빈 뒤의 일(세션 복원의
/// 탭 상태 입히기·복구 사본 되살리기, 세션 쓰기 재개)이 풀린다. 전에는 「여는 중」 띠의 × 를 누를 때까지 붙잡혀 있었다.
#[gpui::test]
fn stuck_open_is_given_up_after_the_deadline(cx: &mut TestAppContext) {
    let h = start(cx);
    let (slow, next) = (h.work().join("멎은.md"), h.work().join("다음.md"));
    std::fs::write(&slow, "# 멎은\n").unwrap();
    std::fs::write(&next, "# 다음\n").unwrap();
    let a = area(cx);
    let (tabs, before) = (tab_count(cx), notes(cx, &h));
    crate::area::BUSY_AFTER_FOR_TEST.with(|c| c.set(80));
    crate::area::READ_DELAY_FOR_TEST.with(|c| c.set(4000));
    crate::area::OPEN_GIVE_UP_FOR_TEST.with(|c| c.set(Some(300)));
    let ran = Rc::new(std::cell::Cell::new(false));
    {
        let (p, n, ran) = (slow.clone(), next.clone(), ran.clone());
        cx.update_window(h.window, |_, window, cx| {
            a.update(cx, |a, cx| {
                a.open_paths(vec![p], window, cx);
                crate::area::READ_DELAY_FOR_TEST.with(|c| c.set(0));
                a.when_opened(Box::new(move |_, _, _| ran.set(true)), window, cx);
                a.open_paths(vec![n], window, cx);
            })
        })
        .unwrap();
    }
    assert_eq!(cx.read(|cx| a.read(cx).opening_name().map(str::to_string)), Some("멎은.md".to_string()));
    assert!(!ran.get(), "열기 줄이 빌 때까지 기다린다");
    wait_until(cx, "기한 뒤 포기", |cx| ran.get() && cx.read(|cx| a.read(cx).opening_name().is_none()));
    crate::area::BUSY_AFTER_FOR_TEST.with(|c| c.set(10_000));
    crate::area::OPEN_GIVE_UP_FOR_TEST.with(|c| c.set(None));
    assert_eq!(tab_count(cx), tabs + 1, "멎은 파일은 열지 않고 다음 문서만 열었다");
    assert_eq!(tab_title(cx), "다음.md");
    assert!(notes(cx, &h) > before, "포기했다고 알린다");
}
