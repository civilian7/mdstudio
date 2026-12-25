//! 미리보기 표(docs/80 9절): 원본 sc-mdview 표 모양·동작과 맞춘 것과 표가 많은·큰 문서 측정.
//! 측정(무시 시험): `cargo test -p md-studio --bin MDStudio perf_tables -- --ignored --nocapture`

use super::*;
use std::time::Instant;

/// 표 `n`개(행 `rows`·열 5), 표 사이에 문단.
fn tables_doc(n: usize, rows: usize) -> String {
    let mut s = String::new();
    for t in 0..n {
        s.push_str(&format!("## 표 {t}\n\n설명 문단 {t} **굵게** 와 `코드`.\n\n| 이름 | 수량 | 단가 | 비고 | 날짜 |\n|:--|--:|--:|:-:|---|\n"));
        for r in 0..rows {
            s.push_str(&format!("| 품목 {t}-{r} | {} | {}원 | 긴 비고 글이 여기에 들어갑니다 {r} | 2026-11-{:02} |\n", r * 3, r * 1000, r % 28 + 1));
        }
        s.push('\n');
    }
    s
}

fn preview_of(cx: &mut TestAppContext) -> Entity<crate::preview::Preview> {
    let t = active_tab(cx);
    cx.read(|cx| t.read(cx).preview_entity().clone())
}

/// 문서를 미리보기에 그리고 끝까지 굴려 본다(그리기 시간 = 열기 + 블록마다 한 화면).
fn measure(cx: &mut TestAppContext, h: &Harness, name: &str, doc: &str, last: &str) {
    let preview = preview_of(cx);
    let t0 = Instant::now();
    set_text(cx, h, doc, 0..0);
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    let last = last.to_string();
    wait_until(cx, "블록", |cx| cx.read(|cx| preview.read(cx).block_count_for_test(cx)) > 0);
    frame(cx, h);
    let open = t0.elapsed();
    let count = cx.read(|cx| preview.read(cx).block_count_for_test(cx));
    let t1 = Instant::now();
    let mut frames = 0u32;
    let mut worst = std::time::Duration::ZERO;
    for ix in (0..count).step_by((count / 60).max(1)) {
        cx.update(|cx| preview.update(cx, |p, cx| p.scroll_list_for_test(ix, 0.0, cx)));
        let f = Instant::now();
        frame(cx, h);
        worst = worst.max(f.elapsed());
        frames += 1;
    }
    let scroll = t1.elapsed();
    let t2 = Instant::now();
    frame(cx, h);
    let redraw = t2.elapsed();
    let shown = cx.read(|cx| preview.read(cx).rendered_for_test(cx));
    println!(
        "{name}: 열기+첫 화면 {open:?} · 블록 {count} · 굴리며 {frames}화면 {scroll:?}(평균 {:?}, 최악 {worst:?}) · 그대로 다시 그리기 {redraw:?} · 마지막 칸 보임 {}",
        scroll / frames.max(1),
        shown.contains(&last)
    );
}

/// 미리보기에 문서를 그리고 머리글 음영(글자색 6%) 사각형 폭 목록(논리 px)을 돌려준다.
fn head_shades(cx: &mut TestAppContext, h: &Harness, doc: &str) -> Vec<f32> {
    let preview = preview_of(cx);
    set_text(cx, h, doc, 0..0);
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    wait_until(cx, "블록", |cx| cx.read(|cx| preview.read(cx).block_count_for_test(cx)) > 0);
    settle(cx, h);
    use gpui_kit::component::ActiveTheme as _;
    let shade: gpui::Hsla = cx.read(|cx| cx.theme().foreground.opacity(0.06));
    cx.update_window(h.window, |_, window, _| {
        let scale = window.scale_factor();
        window.rendered_quads().iter().filter(|q| q.background == shade.into()).map(|q| q.bounds.size.width.0 / scale).collect()
    })
    .unwrap()
}

/// 원본 sc-mdview 표: 내용 폭(칸을 가득 채우지 않는다), 머리글 = 글자색 6% 음영, 머리글 칸이 모두 비면 머리글 행을 뺀다.
#[gpui::test]
fn preview_table_looks_like_the_original(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    let shades = head_shades(cx, &h, "| 이름 | 값 |\n|:--|--:|\n| 가 | 1 |\n");
    assert_eq!(shades.len(), 1, "머리글 음영 하나: {shades:?}");
    assert!(shades[0] > 30. && shades[0] < 260., "표는 내용 폭: {shades:?}");
    let none = head_shades(cx, &h, "|   |   |\n|---|---|\n| 가 | 1 |\n");
    assert!(none.is_empty(), "빈 머리글 행은 그리지 않는다: {none:?}");
}

/// 알림·`<details>`·`::: details`·인용·목록 안 표도 바깥 표와 같은 모양(내용 폭 + 머리글 음영 + 빈 머리글 빼기).
/// 중첩 TextView 가 표 스타일을 못 받으면 칸이 가득 차고 빈 머리글이 남았다(docs/98 6.3).
#[gpui::test]
fn preview_tables_inside_blocks_look_like_outer_tables(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    let tbl = "| 이름 | 값 |\n|:--|--:|\n| 가 | 1 |\n";
    let quote = |s: &str| s.lines().map(|l| format!("> {l}\n")).collect::<String>();
    let cases: [(&str, String); 5] = [
        ("알림", format!("> [!NOTE]\n> 설명\n>\n{}", quote(tbl))),
        ("details", format!("<details open>\n<summary>요약</summary>\n\n{tbl}\n</details>\n")),
        ("::: details", format!("::: details-open 요약\n{tbl}:::\n")),
        ("인용", quote(tbl)),
        ("목록", tbl.lines().map(|l| format!("  {l}\n")).collect::<String>().replacen("  ", "- ", 1)),
    ];
    for (name, doc) in cases {
        let shades = head_shades(cx, &h, &doc);
        assert_eq!(shades.len(), 1, "{name}: 머리글 음영 하나여야 한다: {shades:?}");
        assert!(shades[0] > 30. && shades[0] < 260., "{name}: 표는 내용 폭: {shades:?}");
    }
    let none = head_shades(cx, &h, &format!("> [!NOTE]\n{}", quote("|   |   |\n|---|---|\n| 가 | 1 |\n")));
    assert!(none.is_empty(), "알림 안 빈 머리글 행도 뺀다: {none:?}");
}

/// 칸 안 이스케이프한 파이프(`\|`)·`<br>` 줄바꿈·인라인 꾸밈은 원본(markdown-it)처럼 그려진다.
#[gpui::test]
fn preview_table_cells_keep_escapes_breaks_and_inline_marks(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    let preview = preview_of(cx);
    set_text(cx, &h, "| 식 | 메모 |\n|---|---|\n| `a \\| b` | 첫 줄<br>둘째 줄 |\n| **굵게** | ~~지움~~ |\n", 0..0);
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    wait_until(cx, "표", |cx| cx.read(|cx| preview.read(cx).rendered_for_test(cx)).contains("굵게"));
    let shown = cx.read(|cx| preview.read(cx).rendered_for_test(cx));
    assert!(shown.contains("a | b") && !shown.contains("\\|"), "파이프: {shown}");
    assert!(shown.contains("첫 줄") && shown.contains("둘째 줄") && !shown.contains("<br>"), "줄바꿈: {shown}");
    assert!(!shown.contains("**") && !shown.contains("~~"), "꾸밈 기호: {shown}");
}

/// 표 「이미지로 복사」: 지금 테마·글꼴로 구운 PNG(머리글·칸 글이 담긴 크기).
#[gpui::test]
fn preview_table_copies_as_png(cx: &mut TestAppContext) {
    let h = start(cx);
    let data = gpui_kit::component::text::TableData {
        headers: vec!["이름".into(), "값".into()],
        rows: vec![vec!["가".into(), "1".into()], vec!["긴 칸 글자".into(), "22".into()]],
        markdown: "| 이름 | 값 |\n| :-- | --: |\n| 가 | 1 |\n| 긴 칸 글자 | 22 |".into(),
        span: Some(0..10),
    };
    let png = cx.update_window(h.window, |_, window, cx| crate::preview_table::table_png(&data, window, cx)).unwrap().expect("PNG");
    assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
    // IHDR 폭·높이(배율 2 이상): 둘레 12 + 칸 여백이 담긴 크기
    let w = u32::from_be_bytes(png[16..20].try_into().unwrap());
    let ht = u32::from_be_bytes(png[20..24].try_into().unwrap());
    assert!(w >= 2 * 60 && ht >= 2 * 60, "{w}×{ht}");
}

#[gpui::test]
#[ignore = "측정"]
fn perf_tables_many_and_large(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    measure(cx, &h, "표 200개(10행)", &tables_doc(200, 10), "품목 199-9");
    measure(cx, &h, "표 1개(1,000행)", &tables_doc(1, 1000), "품목 0-999");
    measure(cx, &h, "표 20개(200행)", &tables_doc(20, 200), "품목 19-199");
}
