//! 큰 문서 반응 측정(무시 시험, `cargo test -p md-studio --bin MDStudio perf -- --ignored --nocapture`):
//! 3 MB 마크다운을 열고(set_value + 한 프레임) 방향 키를 눌러 한 번에 드는 시간을 잰다. 디버그 빌드 수치라 비교용이다.

use super::*;
use gpui_kit::base::input::RopeExt as _;
use std::time::Instant;

fn big_doc(lines: usize) -> String {
    let mut s = String::new();
    for i in 0..lines {
        if i % 40 == 0 {
            s.push_str(&format!("## 제목 {}\n\n", i / 40));
        }
        s.push_str(&format!("{i} 줄입니다. **굵게** 와 `코드` 그리고 [링크](https://example.com/{i}) 가 섞인 한국어 문장을 길게 이어 씁니다.\n"));
    }
    s
}

#[gpui::test]
#[ignore = "측정"]
fn big_document_open_and_key_scroll(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let doc = real_or_big();
    let t0 = Instant::now();
    set_text(cx, &h, &doc, 0..0);
    println!("열기(설정 + 첫 프레임): {:?} · {} MB", t0.elapsed(), doc.len() / 1_000_000);
    focus_editor(cx, &h);
    let t1 = Instant::now();
    for _ in 0..30 {
        press(cx, &h, "down");
    }
    println!("아래 키 30번: {:?} (한 번 평균 {:?})", t1.elapsed(), t1.elapsed() / 30);
    let t2 = Instant::now();
    for _ in 0..5 {
        press(cx, &h, "pagedown");
    }
    println!("PageDown 5번: {:?}", t2.elapsed());
}

#[gpui::test]
#[ignore = "측정"]
fn big_document_open_split_mode(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    let doc = real_or_big();
    let t0 = Instant::now();
    set_text(cx, &h, &doc, 0..0);
    println!("분할 열기: {:?}", t0.elapsed());
    focus_editor(cx, &h);
    let t1 = Instant::now();
    for _ in 0..10 {
        press(cx, &h, "down");
    }
    println!("분할 아래 키 10번 평균 {:?}", t1.elapsed() / 10);
}

#[test]
#[ignore = "측정"]
fn big_document_pure_costs() {
    let text = real_or_big();
    macro_rules! t {
        ($n:expr, $e:expr) => {{
            let t = Instant::now();
            let r = $e;
            println!("{:<22}{:?}", $n, t.elapsed());
            r
        }};
    }
    let p = t!("prepared", crate::preview::prepared(&text));
    t!("BlockMap", md_studio_preview::blocks::BlockMap::build(&p));
    t!("Footnotes", md_studio_preview::footnote::Footnotes::build(&text));
    t!("outline_rows", md_studio_structure::outline::outline_rows(&text));
    let lines = t!("split_lines", md_studio_document::scan::split_lines(&text));
    t!("autofix", md_studio_editing::autofix::detect(&lines));
    t!("lint", md_studio_structure::lint::report_with_files(&text, None, |p| p.exists()));
    t!("scan_stats", md_studio_editing::stats::scan_stats(&text));
}

/// 환경 변수 `MD_PERF_FILE` 이 있으면 그 실제 파일, 없으면 합성 문서.
fn real_or_big() -> String {
    match std::env::var("MD_PERF_FILE") {
        Ok(p) => std::fs::read_to_string(p).expect("읽기"),
        Err(_) => big_doc(25_000),
    }
}

#[gpui::test]
#[ignore = "측정"]
fn real_file_open_blocking_breakdown(cx: &mut TestAppContext) {
    let h = start(cx);
    let p = std::path::PathBuf::from(std::env::var("MD_PERF_FILE").expect("MD_PERF_FILE"));
    let a = area(cx);
    let t0 = Instant::now();
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![p], window, cx))).unwrap();
    println!("open_paths 호출(UI 막힘): {:?}", t0.elapsed());
    if let Ok(m) = std::env::var("MD_MODE") {
        run_command(cx, &h, &m);
        println!("모드 {m} 설정 뒤 대기");
    }
    for i in 0..6 {
        let t = Instant::now();
        cx.update_window(h.window, |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        })
        .unwrap();
        println!("그리기 {i}: {:?}", t.elapsed());
        let t = Instant::now();
        cx.run_until_parked();
        println!("  대기 작업 {i}: {:?}", t.elapsed());
    }
}

/// 실시간 미리보기(꾸밈 + 표기 감추기 + 위젯)를 켠 큰 문서: 첫 결과까지, 스크롤 한 번(구간 다시 계산 포함), 글자 하나 칠 때의
/// 비용(`cargo test -p md-studio --bin MDStudio perf_live -- --ignored --nocapture`, `MD_PERF_FILE` 이 있으면 그 파일 — 없으면 합성
/// 5 MB). 시험 실행기는 배경 작업도 같은 스레드에서 돌리므로 '대기 작업'은 UI 스레드 몫 + 배경 계산 몫이다(실제 앱에서는 배경 몫이
/// UI 를 막지 않는다). 디버그 빌드 수치.
#[gpui::test]
#[ignore = "측정"]
fn perf_live_preview_big_document(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let doc = match std::env::var("MD_PERF_FILE") {
        Ok(p) => std::fs::read_to_string(p).expect("읽기"),
        Err(_) => big_doc(60_000),
    };
    set_text(cx, &h, &doc, 0..0);
    // 원본처럼 스위치 하나(2026-11-08) — 켜면 꾸밈·표기 감추기·위젯이 함께. MD_LIVE=off 면 끈 채로 잰다
    let want = std::env::var("MD_LIVE").unwrap_or_else(|_| "lp,hide,blocks".into());
    if want != "off" {
        run_command(cx, &h, "view.live_preview");
    }
    let e = editor(cx);
    let t0 = Instant::now();
    let mut waited = 0;
    while want.contains("hide") && cx.read(|cx| e.read(cx).concealed_ranges().is_empty()) && waited < 400 {
        cx.executor().advance_clock(std::time::Duration::from_millis(50));
        cx.run_until_parked();
        waited += 1;
    }
    println!("{} MB · 첫 꾸밈까지(대기 포함): {:?}", doc.len() / 1_000_000, t0.elapsed());
    let lines = cx.read(|cx| e.read(cx).text().lines_len());
    let lh = cx.read(|cx| e.read(cx).line_height()).unwrap_or(gpui::px(20.));
    let (mut draw_max, mut work_max) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
    for k in 1..=10 {
        let line = lines * k / 11;
        cx.update(|cx| e.update(cx, |s, cx| s.set_scroll_offset(gpui::point(gpui::px(0.), -(lh * line as f32)), cx)));
        let t = Instant::now();
        frame(cx, &h);
        let draw = t.elapsed();
        let t = Instant::now();
        cx.executor().advance_clock(std::time::Duration::from_millis(100));
        cx.run_until_parked();
        let work = t.elapsed();
        let t = Instant::now();
        frame(cx, &h);
        let redraw = t.elapsed();
        println!("스크롤 {line}줄: 그리기 {draw:?} · 구간 계산 {work:?} · 다시 그리기 {redraw:?}");
        draw_max = draw_max.max(draw.max(redraw));
        work_max = work_max.max(work);
    }
    println!("최대: 그리기 {draw_max:?} · 구간 계산 {work_max:?}");
    focus_editor(cx, &h);
    let mid = cx.read(|cx| e.read(cx).text().line_start_offset(lines / 2));
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(mid..mid, cx)));
    frame(cx, &h);
    let t = Instant::now();
    for _ in 0..10 {
        press(cx, &h, "x");
    }
    println!("글자 10번(그리기 포함): {:?}", t.elapsed());
    let t = Instant::now();
    cx.executor().advance_clock(std::time::Duration::from_millis(200));
    cx.run_until_parked();
    println!("편집 뒤 구간 다시(색인 + 파싱): {:?}", t.elapsed());
}

/// 큰 문서 탭 ↔ 작은 문서 탭 전환 비용(`MD_PERF_FILE` 필수, `MD_MODE` 로 보기 형태, 예 view.mode_split).
/// `cargo test -p md-studio --bin MDStudio perf_tab_switch -- --ignored --nocapture`
#[gpui::test]
#[ignore = "측정"]
fn perf_tab_switch_big_document(cx: &mut TestAppContext) {
    let h = start(cx);
    let big = std::path::PathBuf::from(std::env::var("MD_PERF_FILE").expect("MD_PERF_FILE"));
    let small = std::env::temp_dir().join("md_perf_small.md");
    std::fs::write(&small, "# 작은 문서\n\n내용\n").unwrap();
    let a = area(cx);
    if let Ok(m) = std::env::var("MD_MODE") {
        run_command(cx, &h, &m);
    }
    let settle = |cx: &mut TestAppContext, label: &str| {
        for i in 0..4 {
            let t = Instant::now();
            cx.update_window(h.window, |_, window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            })
            .unwrap();
            let d = t.elapsed();
            let t = Instant::now();
            cx.run_until_parked();
            println!("  {label} 그리기 {i}: {d:?} · 대기 {:?}", t.elapsed());
        }
    };
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![big], window, cx))).unwrap();
    settle(cx, "큰 문서 열기");
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![small], window, cx))).unwrap();
    settle(cx, "작은 문서 열기");
    for round in 0..2 {
        for (name, ix) in [("큰 문서로", 0usize), ("작은 문서로", 1)] {
            let t = Instant::now();
            cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.select(ix, window, cx))).unwrap();
            println!("[{round}] {name} select 호출: {:?}", t.elapsed());
            settle(cx, name);
        }
    }
}

/// 글자 입력 실제 경로(쉼 타이머·감시 틱·배경 작업 포함): 큰 문서에서 글자를 칠 때마다 시험 시계를 `MD_TYPE_GAP_MS`(기본 60)만큼
/// 돌려 미리보기·목차·제목 경로 쉼이 실제처럼 돈다. 시험 실행기는 배경 작업도 같은 스레드에서 돌리므로 시간은 UI 몫 +
/// 배경 몫의 합이다(실제 앱에서 배경 몫은 UI 를 막지 않는다).
/// `MD_MODE`(기본 view.mode_split), `MD_OUTLINE=0` 이면 목차 창을 열지 않는다, `MD_LINES`(기본 64000).
/// `cargo test -p md-studio --bin MDStudio perf_typing -- --ignored --nocapture`
#[gpui::test]
#[ignore = "측정"]
fn perf_typing_real_path(cx: &mut TestAppContext) {
    let h = start(cx);
    let mode = std::env::var("MD_MODE").unwrap_or_else(|_| "view.mode_split".into());
    run_command(cx, &h, &mode);
    if std::env::var("MD_OUTLINE").as_deref() != Ok("0") {
        run_command(cx, &h, "view.toggle_outline");
    }
    let lines = std::env::var("MD_LINES").ok().and_then(|s| s.parse().ok()).unwrap_or(64_000);
    let doc = match std::env::var("MD_PERF_FILE") {
        Ok(p) => std::fs::read_to_string(p).expect("읽기"),
        Err(_) => big_doc(lines),
    };
    let _repo = if let Ok(ext) = std::env::var("MD_EXT") {
        // 같은 글을 다른 종류의 탭으로(`MD_EXT=txt` = 일반 텍스트 탭 — 마크다운 꾸밈 없이 편집기만의 비용)
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(format!("big.{ext}"));
        std::fs::write(&file, &doc).unwrap();
        let a = area(cx);
        cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![file], window, cx))).unwrap();
        Some(dir)
    } else {
        set_text(cx, &h, &doc, 0..0);
        None
    };
    let t = Instant::now();
    for _ in 0..40 {
        cx.executor().advance_clock(std::time::Duration::from_millis(250));
        frame(cx, &h);
    }
    println!("{} MB · {} 모드 · 열고 10초 쉬기(배경 포함): {:?}", doc.len() / 1_000_000, mode, t.elapsed());
    let e = editor(cx);
    focus_editor(cx, &h);
    let total = cx.read(|cx| e.read(cx).text().lines_len());
    println!("진단 {}개", cx.read(|cx| e.read(cx).diagnostics().map_or(0, |d| d.len())));
    let mid = cx.read(|cx| e.read(cx).text().line_start_offset(total / 2));
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(mid..mid, cx)));
    frame(cx, &h);
    let gap = std::time::Duration::from_millis(std::env::var("MD_TYPE_GAP_MS").ok().and_then(|s| s.parse().ok()).unwrap_or(60));
    let (mut max, t) = (std::time::Duration::ZERO, Instant::now());
    let (mut keys, mut after, mut key_only) = (std::time::Duration::ZERO, std::time::Duration::ZERO, std::time::Duration::ZERO);
    let mut key_sync = std::time::Duration::ZERO;
    for _ in 0..30 {
        let k = Instant::now();
        // 키 전달(화면 스레드에서 동기로 도는 몫: 편집 + 구독자·관찰자)과 곧바로 도는 일(쉼 없는 배경·앞 작업)을 따로 잰다 —
        // `simulate_keystrokes` 는 둘을 합친다(시험 실행기는 배경 일도 같은 스레드에서 돌린다)
        cx.dispatch_keystroke(h.window, gpui::Keystroke::parse("x").unwrap());
        key_sync += k.elapsed();
        cx.run_until_parked();
        let a = Instant::now();
        cx.update_window(h.window, |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        })
        .unwrap();
        let b = Instant::now();
        keys += b - k;
        key_only += a - k;
        cx.run_until_parked();
        cx.executor().advance_clock(gap);
        cx.run_until_parked();
        after += b.elapsed();
        max = max.max(k.elapsed());
    }
    println!("글자 30번(간격 {gap:?}, 쉼·배경 포함): {:?} · 한 번 평균 {:?} · 최대 {max:?}", t.elapsed(), t.elapsed() / 30);
    println!("  그중 키 + 그리기(UI) 평균 {:?}(키 처리 {:?} = 화면 스레드 {:?} + 곧바로 도는 일 {:?} · 그리기 {:?}) · 그 뒤 대기 작업(쉼·배경) 평균 {:?}", keys / 30, key_only / 30, key_sync / 30, (key_only - key_sync) / 30, (keys - key_only) / 30, after / 30);
    let t = Instant::now();
    for _ in 0..12 {
        cx.executor().advance_clock(std::time::Duration::from_millis(250));
        cx.run_until_parked();
    }
    println!("입력 멈춘 뒤 3초(쉼 끝난 작업): {:?}", t.elapsed());
    let tab = active_tab(cx);
    assert!(cx.read(|cx| tab.read(cx).is_dirty()));
}

/// 큰 문서 각주 번호: 통째 파싱(`Footnotes::build`) ↔ 구간 파싱(`build_segmented`, 처음·한 줄 고친 뒤 기억 재사용). 결과가 같은지도 본다.
/// `cargo test -p md-studio --bin MDStudio perf_footnotes -- --ignored --nocapture`(`MD_LINES` 기본 64000)
#[test]
#[ignore = "측정"]
fn perf_footnotes_segmented() {
    use md_studio_preview::footnote::{Footnotes, SEGMENT_BYTES, SegCache};
    let lines = std::env::var("MD_LINES").ok().and_then(|s| s.parse().ok()).unwrap_or(64_000);
    // 각주 참조를 문서 곳곳(200곳)에, 정의는 끝에
    let step = (lines / 200).max(1);
    let mut text: String = big_doc(lines)
        .split_inclusive('\n')
        .enumerate()
        .map(|(i, l)| if i % step == 7 && i / step < 200 { format!("{} 각주[^n{}]\n", l.trim_end_matches('\n'), i / step) } else { l.to_string() })
        .collect();
    for i in 0..200 {
        text.push_str(&format!("\n[^n{i}]: 각주 {i} 본문\n"));
    }
    let ready = crate::preview::prepared(&text).into_owned();
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let t = Instant::now();
    let index = md_studio_preview::segment::SegmentIndex::new(&ready);
    println!("{} MB · 구간 표: {:?}", ready.len() / 1_000_000, t.elapsed());
    let mut cache = SegCache::new();
    let t = Instant::now();
    let seg = Footnotes::build_segmented(&ready, &index, SEGMENT_BYTES, &mut cache, &cancel).unwrap();
    println!("구간 파싱(처음): {:?}", t.elapsed());
    let edited = ready.replacen("0 줄입니다.", "0 줄입니다 고침.", 1);
    let index2 = md_studio_preview::segment::SegmentIndex::new(&edited);
    let t = Instant::now();
    let seg2 = Footnotes::build_segmented(&edited, &index2, SEGMENT_BYTES, &mut cache, &cancel).unwrap();
    println!("구간 파싱(한 줄 고친 뒤, 기억 재사용): {:?}", t.elapsed());
    if std::env::var("MD_WHOLE").as_deref() == Ok("1") {
        let t = Instant::now();
        let whole = Footnotes::build(&ready);
        println!("통째 파싱: {:?}", t.elapsed());
        assert_eq!(seg, whole);
        assert_eq!(seg2, Footnotes::build(&edited));
    }
    assert_eq!(seg.len(), 200);
}

/// 편집기 폭이 바뀔 때 다시 감기(소프트 줄 바꿈) 시간 — 32 KiB 넘는 글은 글자 폭 표 길(2026-11-06). 편집기만 보기에서 창 폭을
/// 바꿔 한 프레임을 잰다(미리보기 몫 없음). 디버그 빌드 수치라 비교용. `MD_KIB`(기본 100) 크기 글 하나.
/// ※ 시험 창의 글자 체계는 재기가 싸서 표 길과 줄마다 재는 길의 차이가 거의 안 보인다(2026-11-06 확인: 두 길 모두 5~7 ms) —
///   실제 차이(250 KiB 2,554 → 34 ms)는 릴리스 앱(DirectWrite)에서 잰 값이다. 이 시험은 다시 감기가 멈추지 않는지만 본다.
/// `cargo test -p md-studio --bin MDStudio perf_rewrap -- --ignored --nocapture`
#[gpui::test]
#[ignore = "측정"]
fn perf_rewrap_on_width_change(cx: &mut TestAppContext) {
    let kib: usize = std::env::var("MD_KIB").ok().and_then(|v| v.parse().ok()).unwrap_or(100);
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let mut doc = String::new();
    let mut i = 0;
    while doc.len() < kib * 1024 {
        doc.push_str(&format!("{i} 한글과 English 가 섞인 긴 문장을	탭과 전각　글자까지 넣어 화면 폭을 넘도록 이어 씁니다 — mixed text line {i}.
"));
        i += 1;
    }
    let t = Instant::now();
    set_text(cx, &h, &doc, 0..0);
    frame(cx, &h);
    eprintln!("다시 감기 {kib} KiB ({i} 줄): 열기 {:?}", t.elapsed());
    for w in [900.0f32, 700.0, 1100.0] {
        cx.simulate_window_resize(h.window, gpui::size(gpui::px(w), gpui::px(700.)));
        let t = Instant::now();
        frame(cx, &h);
        eprintln!("다시 감기 {kib} KiB: 폭 {w} 프레임 {:?}", t.elapsed());
    }
}

/// 큰 문서에서 타자 말고 자주 하는 일들(`MD_PERF_FILE` 필수): 줄·쪽 스크롤, 문서 끝/처음으로 건너뛰기, 찾기(흔한 낱말·드문 낱말),
/// 찾기를 켠 채 타자, 저장. 「화면 스레드」는 그 호출이 돌아올 때까지, 「그 뒤」는 곧바로 도는 배경·앞 작업(시험 실행기는 같은
/// 스레드에서 돌린다).
/// `cargo test --release -p md-studio --bin MDStudio perf_big_ops -- --ignored --nocapture`
#[gpui::test]
#[ignore = "측정"]
fn perf_big_ops(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, &std::env::var("MD_MODE").unwrap_or_else(|_| "view.mode_editor".into()));
    let src = std::path::PathBuf::from(std::env::var("MD_PERF_FILE").expect("MD_PERF_FILE"));
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("big.md");
    std::fs::copy(&src, &file).unwrap();
    let a = area(cx);
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![file.clone()], window, cx))).unwrap();
    for _ in 0..40 {
        cx.executor().advance_clock(std::time::Duration::from_millis(250));
        frame(cx, &h);
    }
    let e = editor(cx);
    focus_editor(cx, &h);
    let len = cx.read(|cx| e.read(cx).text().len());
    println!("{} MB", len / 1_000_000);
    // 한 번의 조작: 화면 스레드(호출) · 그리기 · 그 뒤
    let step = |cx: &mut TestAppContext, f: &mut dyn FnMut(&mut TestAppContext)| {
        let t = Instant::now();
        f(cx);
        let call = t.elapsed();
        let t = Instant::now();
        cx.update_window(h.window, |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        })
        .unwrap();
        let draw = t.elapsed();
        let t = Instant::now();
        cx.run_until_parked();
        (call, draw, t.elapsed())
    };
    let report = |name: &str, runs: &[(std::time::Duration, std::time::Duration, std::time::Duration)]| {
        let n = runs.len() as u32;
        let sum = |pick: fn(&(std::time::Duration, std::time::Duration, std::time::Duration)) -> std::time::Duration| runs.iter().map(pick).sum::<std::time::Duration>();
        let max = runs.iter().map(|r| r.0 + r.1).max().unwrap_or_default();
        println!("{name}: 화면 스레드 {:?} · 그리기 {:?} · 그 뒤 {:?} (최대 화면 {:?}, {n}번)", sum(|r| r.0) / n, sum(|r| r.1) / n, sum(|r| r.2) / n, max);
    };
    let key = |cx: &mut TestAppContext, k: &str| cx.dispatch_keystroke(h.window, gpui::Keystroke::parse(k).unwrap());
    // 가운데에서 시작
    let mid = cx.read(|cx| {
        let t = e.read(cx).text();
        t.line_start_offset(t.lines_len() / 2)
    });
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(mid..mid, cx)));
    frame(cx, &h);
    let runs: Vec<_> = (0..30).map(|_| step(cx, &mut |cx| key(cx, "down"))).collect();
    report("아래 키", &runs);
    let runs: Vec<_> = (0..20).map(|_| step(cx, &mut |cx| key(cx, "pagedown"))).collect();
    report("PageDown", &runs);
    let runs = [step(cx, &mut |cx| key(cx, "ctrl-end")), step(cx, &mut |cx| key(cx, "ctrl-home")), step(cx, &mut |cx| key(cx, "ctrl-end")), step(cx, &mut |cx| key(cx, "ctrl-home"))];
    report("문서 끝/처음으로", &runs);
    // 찾기: 흔한 낱말·드문 낱말
    for (name, query) in [("찾기(흔한 낱말 `은`)", "은"), ("찾기(드문 낱말)", "성구사전")] {
        let runs = [step(cx, &mut |cx| cx.update(|cx| e.update(cx, |s, cx| s.set_search_query(query, true, cx))))];
        let count = cx.read(|cx| e.read(cx).search_session().matcher.len());
        report(&format!("{name} {count}건"), &runs);
        let runs: Vec<_> = (0..5).map(|_| step(cx, &mut |cx| cx.update(|cx| e.update(cx, |s, cx| drop(s.next_search_match(cx)))))).collect();
        report("  다음 찾기", &runs);
        // 찾기를 켠 채 타자
        cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(mid..mid, cx)));
        frame(cx, &h);
        let runs: Vec<_> = (0..10).map(|_| step(cx, &mut |cx| key(cx, "x"))).collect();
        report("  찾기를 켠 채 글자 하나", &runs);
    }
    cx.update(|cx| e.update(cx, |s, cx| s.close_search(cx)));
    frame(cx, &h);
    // 저장
    let runs = [step(cx, &mut |cx| cx.update(|cx| drop(lumi_shell::dispatch(cx, "file.save"))))];
    report("저장", &runs);
    for i in 0..8 {
        let t = Instant::now();
        cx.executor().advance_clock(std::time::Duration::from_millis(250));
        cx.run_until_parked();
        println!("  저장 뒤 {i}: {:?}", t.elapsed());
    }
    println!("저장한 파일 {} MB", std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0) / 1_000_000);
}
