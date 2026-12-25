//! 코드 리뷰 10건(2026-11-08): 미러 미리보기·펜스 색·목차·수정 여부의 큰 문서 경로. (블레임·기록 비교·git 거터 건 2·3·5 와
//! 9의 거터 부분은 2026-11-13 Git 기능과 함께 지웠다)
//! 성능 건은 결과가 예전과 같은지 + UI 스레드에서 글 전체를 다루는 횟수(시험 계수기)를 함께 본다.

use std::time::Duration;

use super::*;

/// 256 KB 를 넘는 문서(미리보기 구간 보기·목차 쉼의 「큰 글」 길).
fn big_text() -> String {
    let mut s = String::from("# 처음\n\n");
    for i in 0..4_000 {
        if i % 500 == 0 {
            s.push_str(&format!("## 절 {i}\n\n"));
        }
        s.push_str(&format!("{i} 번째 줄 **굵게** 와 [링크](https://example.com/{i}) 가 든 문장입니다.\n"));
    }
    assert!(s.len() >= md_studio_preview::view_window::MIN_BYTES);
    s
}

/// 4. 펜스 색: 스크롤(캐럿 이동)로 칠할 창을 옮길 때 글 전체를 복사하지 않고, 글이 바뀐 뒤 훑기도 UI 스레드에서 하지 않는다.
/// 칠한 결과(창 안 블록)는 예전과 같다.
#[gpui::test]
fn fence_colors_scroll_without_copying_the_text(cx: &mut TestAppContext) {
    let h = start(cx);
    let mut body = String::new();
    for i in 0..1_200 {
        body.push_str(&format!("## 절 {i}\n\n```csharp\n"));
        for j in 0..16 {
            body.push_str(&format!("public int F{j}(string s) {{ return s.Length + {j}; }} // c\n"));
        }
        body.push_str("```\n\n");
    }
    set_text(cx, &h, &body, 0..0);
    let e = editor(cx);
    let painted = |cx: &mut TestAppContext| cx.read(|cx| crate::fence_colors::painted_for_test(&e, cx));
    wait_until(cx, "처음 색", |cx| !painted(cx).0.is_empty());
    let settle = |cx: &mut TestAppContext| {
        for _ in 0..4 {
            cx.executor().advance_clock(Duration::from_millis(200));
            frame(cx, &h);
        }
    };
    settle(cx);
    let before = crate::fence_colors::ui_copies_for_test();
    for frac in [2usize, 4, 7] {
        let at = body.len() * frac / 8;
        let at = (at..).find(|&i| body.is_char_boundary(i)).unwrap();
        cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(at..at, cx)));
        frame(cx, &h);
        settle(cx);
        let line = body[..at].matches('\n').count();
        let window = cx.read(|cx| crate::fence_colors::window_for_test(&e, cx)).unwrap();
        assert!(window.contains(&line), "캐럿 줄 {line} 이 창 {window:?} 안");
        // 창 안 블록의 꾸밈은 그 자리 글 = `public` 줄에 걸린다
        let (list, _) = painted(cx);
        assert!(list.iter().any(|d| body[..d.range.start].matches('\n').count().abs_diff(line) < crate::fence_colors::MARGIN));
    }
    assert_eq!(crate::fence_colors::ui_copies_for_test(), before, "스크롤로 글 전체를 복사하지 않는다");
    // 편집 쉼 뒤에도 UI 스레드는 글을 펴지 않는다(배경에서 훑는다) — 결과는 따라온다
    focus_editor(cx, &h);
    cx.simulate_input(h.window, "x");
    frame(cx, &h);
    settle(cx);
    assert!(!painted(cx).0.is_empty());
    assert_eq!(crate::fence_colors::ui_copies_for_test(), before, "편집 뒤 훑기도 배경에서");
}

/// 6. 목차: 큰 글을 고치는 중(쉼 대기)에 다른 탭으로 옮기면 곧바로 그 탭의 목차를 보인다(이전 탭 목차가 남지 않는다).
#[gpui::test]
fn outline_follows_tab_switch_while_waiting(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(|cx| lumi_shell::show_tool(cx, crate::outline::OUTLINE_TAB));
    frame(cx, &h);
    let body = big_text();
    set_text(cx, &h, &body, 0..0);
    let o = outline(cx);
    let has = |cx: &mut TestAppContext, title: &str| cx.read(|cx| o.read(cx).rows().iter().any(|r| r.text == title));
    wait_until(cx, "처음 목차", |cx| has(cx, "절 3500"));
    // 큰 글을 고친다 → 같은 편집기라 쉼 뒤 훑기(시계를 돌리지 않는다)
    focus_editor(cx, &h);
    cx.simulate_input(h.window, "z");
    frame(cx, &h);
    run_command(cx, &h, "file.new");
    set_text(cx, &h, "# 둘째 탭 제목\n", 0..0);
    frame(cx, &h);
    assert!(has(cx, "둘째 탭 제목"), "옮긴 탭 목차");
    assert!(!has(cx, "절 3500"), "이전 탭 목차가 남지 않는다");
    // 되돌아가면 (같은 판이면) 캐시로 바로
    let a = area(cx);
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.select(0, window, cx))).unwrap();
    frame(cx, &h);
    wait_until(cx, "첫 탭 목차", |cx| {
        cx.executor().advance_clock(Duration::from_millis(200));
        frame(cx, &h);
        has(cx, "절 3500")
    });
    assert!(!has(cx, "둘째 탭 제목"));
}

/// 7·8. 목차: 글자가 아닌 목록 키(화살표)에는 줄 이름표를 만들지 않고, 줄을 그릴 때 「끝 놓을 자리」는 그리기마다 한 번만 센다.
/// 타자 찾기는 그대로 된다.
#[gpui::test]
fn outline_keys_and_rows_do_not_rebuild_per_row(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(|cx| lumi_shell::show_tool(cx, crate::outline::OUTLINE_TAB));
    frame(cx, &h);
    let body: String = (0..300).map(|i| format!("# 제목 {i}\n본문\n")).chain(std::iter::once("# Mango\n".to_string())).collect();
    set_text(cx, &h, &body, 0..0);
    let o = outline(cx);
    wait_until(cx, "목차", |cx| cx.read(|cx| o.read(cx).rows().len()) > 300);
    frame(cx, &h);
    let key = |k: &str| {
        let mut keystroke = gpui::Keystroke::parse(k).unwrap();
        if k.chars().count() == 1 {
            keystroke.key_char = Some(k.to_string());
        }
        gpui::KeyDownEvent { keystroke, is_held: false, prefer_character_input: false }
    };
    let (labels0, _) = crate::outline::counts_for_test();
    for k in ["down", "down", "pagedown", "up", "enter", "home"] {
        let ev = key(k);
        cx.update(|cx| o.update(cx, |o, cx| o.type_ahead_for_test(&ev, cx)));
    }
    assert_eq!(crate::outline::counts_for_test().0, labels0, "글자 아닌 키에는 이름표를 만들지 않는다");
    // 타자 찾기는 된다: m → Mango
    let ev = key("m");
    cx.update(|cx| o.update(cx, |o, cx| o.type_ahead_for_test(&ev, cx)));
    assert_eq!(cx.read(|cx| o.read(cx).selected_title()).as_deref(), Some("Mango"));
    // 그린 줄 수(줄마다 이름표 하나)에 견주어 끝 놓을 자리 세기는 목록 그리기(processor 부름)마다 한 번 — 줄마다가 아니다
    let (labels0, drops0) = crate::outline::counts_for_test();
    frame(cx, &h);
    let (labels1, drops1) = crate::outline::counts_for_test();
    let (rows, drops) = (labels1 - labels0, drops1 - drops0);
    eprintln!("[측정] 한 화면: 그린 줄 {rows}, 끝 놓을 자리 세기 {drops}");
    assert!(rows >= 10 && drops * 5 <= rows, "끝 놓을 자리는 줄마다 세지 않는다: 줄 {rows}, 세기 {drops}");
}

/// 9. 닫힌 탭의 편집기 항목은 목차 캐시에서 빠진다.
#[gpui::test]
fn closed_tabs_leave_no_outline_entries(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(|cx| lumi_shell::show_tool(cx, crate::outline::OUTLINE_TAB));
    frame(cx, &h);
    let o = outline(cx);
    for i in 0..3 {
        save_to(cx, &h, &format!("d{i}.md"), &format!("# 문서 {i}\n"));
        wait_until(cx, "목차", |cx| cx.read(|cx| o.read(cx).rows().iter().any(|r| r.text == format!("문서 {i}"))));
    }
    let n = tab_count(cx);
    assert!(cx.read(|cx| o.read(cx).cache_len_for_test()) >= 3);
    // 마지막 탭만 두고 닫는다
    let a = area(cx);
    for _ in 0..n - 1 {
        cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.close_tab(0, window, cx))).unwrap();
        settle(cx, &h);
    }
    assert_eq!(tab_count(cx), 1);
    for _ in 0..3 {
        settle(cx, &h);
    }
    let live = cx.read(|cx| o.read(cx).cache_len_for_test());
    assert!(live <= 1, "목차 캐시는 살아 있는 편집기만: {live}");
}

/// 10. 수정 여부: 글 길이가 원본과 다르게 바뀌는 입력은 글을 견주지 않는다. 되돌려 같은 글·저장 뒤는 예전처럼 「수정 아님」,
/// 줄 끝만 CRLF 로 바뀐 같은 글도(쉼 뒤) 「수정 아님」.
#[gpui::test]
fn dirty_flag_avoids_full_compares_while_typing(cx: &mut TestAppContext) {
    let h = start(cx);
    let body = big_text();
    save_to(cx, &h, "big.md", &body);
    assert!(!tab_dirty(cx));
    focus_editor(cx, &h);
    let e = editor(cx);
    let end = text(cx).len();
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(end..end, cx)));
    let before = crate::tab::compared_bytes_for_test();
    press(cx, &h, "x");
    assert!(tab_dirty(cx), "한 글자 넣으면 수정됨");
    press(cx, &h, "y");
    assert!(tab_dirty(cx));
    assert!(crate::tab::compared_bytes_for_test() - before < 1024, "길이가 늘면 견주지 않는다: {}", crate::tab::compared_bytes_for_test() - before);
    press(cx, &h, "backspace");
    press(cx, &h, "backspace");
    assert!(!tab_dirty(cx), "되돌려 같은 글이면 수정 아님");
    press(cx, &h, "q");
    run_command(cx, &h, "file.save");
    assert!(!tab_dirty(cx), "저장하면 수정 아님");
    // 줄 끝만 CRLF 인 같은 글
    let now = text(cx);
    let crlf = now.replace('\n', "\r\n");
    cx.update_window(h.window, |_, window, cx| e.update(cx, |s, cx| s.set_value(crlf, window, cx))).unwrap();
    frame(cx, &h);
    settle(cx, &h);
    settle(cx, &h);
    assert!(!tab_dirty(cx), "줄 끝만 다른 같은 글은 수정 아님");
}

/// 복구 사본: 저장하지 않은 문서의 글이 데이터 폴더에 적히고, 다음 시작 때 되살아난다. 저장했거나 정상 종료하면 지워진다.
/// 사본은 봉인된 `.mdr` 로만 쓰이고(평문 없음), 옛 판 평문 `.json` 은 되살린 뒤 지워져 다음 틱에 암호문으로 바뀐다.
#[gpui::test]
fn unsaved_text_is_written_for_recovery_and_restored(cx: &mut TestAppContext) {
    let h = start(cx);
    let dir = crate::data_dir().expect("시험 데이터 폴더").join("recovery");
    let files = |dir: &std::path::Path| std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "mdr" || x == "json")).count();
    focus_editor(cx, &h);
    set_text(cx, &h, "저장 안 한 글\n", 0..0);
    wait_until(cx, "수정됨", |cx| cx.read(|cx| crate::area::docs_state(cx).count) > 0 && active_dirty(cx));
    let area = cx.read(crate::area::AreaHandle::get).expect("문서 영역");
    cx.update(|cx| crate::recovery::tick(&area, cx));
    wait_until(cx, "복구 사본", |_| files(&dir) == 1);
    let sealed = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "mdr")).expect("봉인 사본");
    let raw = std::fs::read(&sealed).unwrap();
    assert!(raw.starts_with(b"MDSRCV") && !String::from_utf8_lossy(&raw).contains("저장 안 한 글"), "디스크에는 암호문만");
    let before = cx.read(|cx| area.read(cx).tabs().len());
    let restore = |cx: &mut TestAppContext| cx.update_window(h.window, |_, window, cx| area.update(cx, |a, cx| crate::recovery::restore(a, window, cx))).unwrap();
    // 이 실행이 적고 있는 사본은 되살리지 않는다
    assert_eq!(restore(cx), 0, "내 사본");
    assert_eq!(files(&dir), 1);
    // 살아 있는 다른 실행(잠금을 쥐고 있다)의 사본도 건드리지 않는다
    let mine = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "mdr")).unwrap();
    let other = dir.join("77.lock");
    let held = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&other).unwrap();
    held.try_lock().expect("시험 잠금");
    std::fs::copy(&mine, dir.join("77-1.mdr")).unwrap();
    assert_eq!(restore(cx), 0, "살아 있는 실행의 사본");
    assert_eq!(files(&dir), 2);
    drop(held);
    // 끝난 실행(잠금이 풀렸다)의 사본은 새 문서로 되살리고, 파일은 이 실행의 사본으로 넘겨받는다(옛 이름은 남지 않는다 — 검토 4:
    // 지우지 않고 이름만 바꾼다. 그 탭의 새 사본이 그 자리에 덮어써진다)
    let n = restore(cx);
    assert_eq!(n, 1);
    assert!(!dir.join("77-1.mdr").exists() && !other.exists(), "읽은 사본의 옛 이름과 그 잠금은 남지 않는다");
    assert_eq!(files(&dir), 2, "되살린 사본은 새 사본이 적힐 때까지 남는다");
    assert_eq!(cx.read(|cx| area.read(cx).tabs().len()), before + 1, "이름 없는 문서는 새 문서로");
    assert_eq!(text(cx), "저장 안 한 글\n");
    // 옛 판 평문 사본(잠금 없음 = 끝난 실행): 되살린다 — 되살린 탭이 다음 틱에 암호문으로 적힌 뒤에 평문 파일을 지운다
    let legacy = dir.join("66-1.json");
    std::fs::write(&legacy, "{\"path\":null,\"title\":\"옛 글\",\"text\":\"옛 평문 사본\\n\"}").unwrap();
    let mdr_count = |dir: &std::path::Path| std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "mdr")).count();
    let sealed_before = mdr_count(&dir);
    assert_eq!(restore(cx), 1, "옛 평문 사본도 되살린다");
    assert!(!legacy.exists(), "옛 이름의 평문 사본은 남지 않는다(이 실행의 이름으로 넘겨받았다)");
    assert_eq!(text(cx), "옛 평문 사본\n");
    cx.update(|cx| crate::recovery::tick(&area, cx));
    // 되살린 두 탭(위 77-1 과 이 66-1)이 함께 봉인되어 적힌다: 77-1 은 넘겨받은 봉인 사본 자리에 덮어쓰고(수는 그대로), 66-1 은
    // 새 봉인 사본이 하나 늘고 평문 사본이 지워진다
    wait_until(cx, "되살린 탭의 봉인 사본", |_| mdr_count(&dir) == sealed_before + 1 && files(&dir) == sealed_before + 1);
    assert!(std::fs::read_dir(&dir).unwrap().flatten().all(|e| e.path().extension().is_none_or(|x| x != "json")), "평문 사본이 남지 않는다");
    // 정상 종료는 폴더를 비운다 — 그 뒤에 틱이 돌거나 늦은 쓰기가 끝나도 파일이 다시 생기지 않는다
    cx.update(|cx| crate::recovery::tick(&area, cx));
    // 정상 종료는 이 실행의 것만 지운다 — 다른 실행의 사본은 남는다
    std::fs::write(dir.join("88-1.json"), b"{}").unwrap();
    cx.update(|cx| crate::recovery::clear(cx));
    cx.update(|cx| crate::recovery::tick(&area, cx));
    settle(cx, &h);
    assert_eq!(files(&dir), 1, "남의 사본만 남음");
    let _ = std::fs::remove_file(dir.join("88-1.json"));
}

fn active_dirty(cx: &mut TestAppContext) -> bool {
    cx.read(|cx| crate::area::AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab()).is_some_and(|t| t.read(cx).is_dirty()))
}

/// 꺼진 명령은 단축키로도 실행되지 않는다: 읽기 전용 문서에서 굵게(Ctrl+B)는 처리기에 가지도 않는다(알림도 없다).
/// 읽기 전용을 풀면 같은 키가 다시 듣는다. 화면 단추가 보내는 명령은 막지 않는다(`run_command` = 키가 아닌 길).
#[gpui::test]
fn disabled_commands_do_not_run_from_keys(cx: &mut TestAppContext) {
    let h = start(cx);
    focus_editor(cx, &h);
    set_text(cx, &h, "글자\n", 0..6);
    settle(cx, &h);
    let notes = |cx: &mut TestAppContext| cx.update_window(h.window, |_, window, cx| gpui_kit::component::WindowExt::notifications(window, cx).len()).unwrap();
    run_command(cx, &h, "view.read_only");
    settle(cx, &h);
    assert!(!cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get("format.bold").unwrap().is_enabled(cx)), "읽기 전용이면 굵게가 꺼진다");
    let before = notes(cx);
    press_cmd(cx, &h, "format.bold");
    settle(cx, &h);
    assert_eq!(text(cx), "글자\n", "읽기 전용 문서는 그대로");
    assert_eq!(notes(cx), before, "처리기에 가지 않았다(거절 알림도 없다)");
    // 풀면 다시 듣는다
    run_command(cx, &h, "view.read_only");
    settle(cx, &h);
    focus_editor(cx, &h);
    press_cmd(cx, &h, "format.bold");
    wait_until(cx, "굵게", |cx| text(cx) == "**글자**\n");
}

/// 복구 사본은 모달 창이 떠 있는 동안에도 적힌다(docs/94 L2) — 감시 틱이 대화상자 검사보다 먼저 적는다. 전에는 대화상자를 띄워 둔
/// 채로는 사본이 없었다.
#[gpui::test]
fn recovery_copy_is_written_while_a_dialog_is_open(cx: &mut TestAppContext) {
    let h = start(cx);
    let dir = crate::data_dir().expect("시험 데이터 폴더").join("recovery");
    let copies = |dir: &std::path::Path| std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "mdr")).count();
    focus_editor(cx, &h);
    set_text(cx, &h, "대화상자를 띄워 둔 채 남은 글\n", 0..0);
    // 수정된 탭 닫기 → 저장 확인 상자가 뜬 채로 둔다
    run_command(cx, &h, "file.close");
    assert!(dialog_open(cx, &h), "저장 확인");
    assert_eq!(copies(&dir), 0, "아직 틱이 돌지 않았다");
    wait_until(cx, "모달 중 복구 사본", |_| copies(&dir) == 1);
    assert!(dialog_open(cx, &h), "상자는 그대로 떠 있다");
    close_dialog(cx, &h);
    cx.update(|cx| crate::recovery::clear(cx));
}

/// 2026-11-15 검토 4·5: 되살린 복구 사본은 그 탭의 새 사본이 적히기 전까지 디스크에 남는다(되살리자마자 지우지 않는다 — 재시작 직후
/// 다시 죽어도 글이 남는다). 그리고 「내 것」은 pid 가 아니라 이 실행의 이름 머리로 가린다: pid 가 지금 실행과 같은, 끝난 실행의
/// 사본(pid 재사용)도 되살리고, 정상 종료가 그것을 읽지도 않은 채 지우지 않는다.
#[gpui::test]
fn restored_copy_is_kept_until_rewritten_and_pid_reuse_is_restored(cx: &mut TestAppContext) {
    let h = start(cx);
    let dir = crate::data_dir().expect("시험 데이터 폴더").join("recovery");
    std::fs::create_dir_all(&dir).unwrap();
    let copies = |dir: &std::path::Path| -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".mdr") || n.ends_with(".json"))
            .collect();
        v.sort();
        v
    };
    let me = std::process::id();
    // 끝난 실행이 남긴 옛 형식 평문 사본 — pid 가 지금 실행과 같다(pid 재사용)
    let first = dir.join(format!("{me}-7.json"));
    std::fs::write(&first, "{\"path\":null,\"title\":\"옛 글\",\"text\":\"죽기 전의 글\\n\"}").unwrap();
    let area = cx.read(crate::area::AreaHandle::get).expect("문서 영역");
    let restore = |cx: &mut TestAppContext| cx.update_window(h.window, |_, window, cx| area.update(cx, |a, cx| crate::recovery::restore(a, window, cx))).unwrap();
    assert_eq!(restore(cx), 1, "pid 가 같아도 되살린다(전에는 「내 것」으로 보고 건너뛰었다)");
    assert_eq!(text(cx), "죽기 전의 글\n");
    // 되살린 직후 — 새 사본이 아직 적히지 않았다: 옛 사본이 (이 실행의 이름으로 바뀌어) 남아 있다
    let kept = copies(&dir);
    assert_eq!(kept.len(), 1, "되살린 사본을 지우지 않았다: {kept:?}");
    assert!(!first.exists() && kept[0].starts_with(&format!("{me}-")) && kept[0].ends_with(".json"), "이 실행의 이름으로 넘겨받았다: {kept:?}");
    assert_eq!(restore(cx), 0, "넘겨받은 사본은 다시 되살리지 않는다");
    assert_eq!(copies(&dir), kept);
    // 다음 틱이 봉인 사본을 적고, 그 뒤에야 옛 평문 사본을 지운다
    cx.update(|cx| crate::recovery::tick(&area, cx));
    wait_until(cx, "새 봉인 사본", |_| {
        let now = copies(&dir);
        now.len() == 1 && now[0].ends_with(".mdr")
    });
    // 정상 종료는 이 실행이 적은 것만 지운다 — pid 만 같은 옛 실행의 사본은 남는다(전에는 읽지도 않고 지웠다)
    let other = dir.join(format!("{me}-8.json"));
    std::fs::write(&other, "{\"path\":null,\"title\":\"둘째\",\"text\":\"아직 읽지 않은 글\\n\"}").unwrap();
    cx.update(|cx| crate::recovery::clear(cx));
    assert_eq!(copies(&dir), vec![format!("{me}-8.json")], "이 실행의 사본만 지운다");
    let _ = std::fs::remove_file(other);
}
