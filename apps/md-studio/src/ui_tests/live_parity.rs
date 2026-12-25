//! 실시간 미리보기를 원본(`LumiMD.LivePreview`·`LiveScan`·`LiveTable`)과 맞춘 것(2026-11-08, 사용자 보고 「표가 제대로 표현 안 됨,
//! 마크다운 태그가 보임」): 편집기만 보기 + 실시간 미리보기 하나만 켜면 표기를 감추고(닿은 표기만 원문) 표를 원본 모양으로 그린다.

use super::*;
use gpui::{Bounds, Pixels, VisualTestContext};

const DOC: &str = "# 제목

**굵게** *기울임* ~~취소~~ `코드` [링크](http://a.b) <http://c.d> a\\*b ==형광== [[문서|위키]]

| 이름 | **값** | 설명 |
|------|:-----:|-----:|
| 가 | `1` | [링크](u) |
| 나나나 | 2 | 긴 설명 글 |

끝";

fn bounds(cx: &mut TestAppContext, h: &Harness, selector: &str) -> Option<Bounds<Pixels>> {
    frame(cx, h);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    let s: &'static str = Box::leak(selector.to_string().into_boxed_str());
    vcx.debug_bounds(s)
}

fn open(cx: &mut TestAppContext) -> Harness {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, DOC, DOC.len()..DOC.len());
    run_command(cx, &h, "view.live_preview");
    let e = editor(cx);
    wait_until(cx, "표 위젯", |cx| !cx.read(|cx| crate::live_blocks::shown_tables(&e, cx)).is_empty());
    wait_until(cx, "감추기", |cx| cx.read(|cx| e.read(cx).effective_concealed_ranges().len()) >= 16);
    frame(cx, &h);
    h
}

/// 감출 표기(원본 `MdLivePlanOf`): 제목 `# `·굵게·기울임·취소선·코드·링크 `[`·`](주소)`·자동 링크 꺾쇠·이스케이프 역슬래시·형광 `==`·
/// 위키 링크 괄호. 캐럿이 닿은 꾸밈 하나만 드러나고 같은 줄 다른 표기는 감춘 채(줄 단위가 아니다). 글은 그대로.
#[gpui::test]
fn live_preview_hides_every_inline_marker_like_the_original(cx: &mut TestAppContext) {
    let h = open(cx);
    let e = editor(cx);
    let table_at = DOC.find("| 이름").unwrap();
    let hidden = |cx: &mut TestAppContext| -> Vec<String> {
        cx.read(|cx| e.read(cx).effective_concealed_ranges().iter().filter(|r| r.end <= table_at).map(|r| DOC[r.clone()].to_string()).collect())
    };
    let all = vec!["# ", "**", "**", "*", "*", "~~", "~~", "`", "`", "[", "](http://a.b)", "<", ">", "\\", "==", "==", "[[문서|", "]]"];
    assert_eq!(hidden(cx), all);
    // 형광 안쪽은 노랑 바탕, 굵게는 굵기
    let at = DOC.find("형광").unwrap();
    let style = cx.read(|cx| crate::live_preview::decoration_at(&e, at, cx));
    assert!(style.is_some_and(|s| s.background_color.is_some()), "형광 바탕: {style:?}");
    // 캐럿을 굵게 안으로: 그 `**` 둘만 원문, 같은 줄의 나머지는 감춘 채
    let bold = DOC.find("굵게").unwrap() + 3;
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(bold..bold, cx)));
    frame(cx, &h);
    let mut want = all.clone();
    want.drain(1..3);
    assert_eq!(hidden(cx), want);
    // 제목 줄: `# ` 만 원문
    let head = DOC.find("제목").unwrap();
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(head..head, cx)));
    frame(cx, &h);
    assert_eq!(hidden(cx), all[1..].to_vec());
    assert_eq!(text(cx), DOC, "글은 그대로");
}

/// 각주(원본 `MdLiveFootnoteNumbers`·`MdLiveSuperscript`): 참조 `[^이름]`·정의 머리 `[^이름]:` 는 참조 차례의 위첨자 번호 칸, 정의 없는
/// 참조는 원문. 캐럿이 참조에 닿으면 그 참조만 원문.
#[gpui::test]
fn live_preview_numbers_footnotes(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let src = "첫[^b] 둘[^a] 없음[^x]\n\n[^a]: 에이\n[^b]: 비\n\n끝";
    set_text(cx, &h, src, src.len()..src.len());
    run_command(cx, &h, "view.live_preview");
    let e = editor(cx);
    let boxes = |cx: &mut TestAppContext| -> Vec<(String, u64)> {
        cx.read(|cx| {
            e.read(cx)
                .effective_inline_boxes()
                .iter()
                .filter(|b| (b.id & !crate::live_boxes::SYNTAX_BIT) >= 1000)
                .map(|b| (src[b.range.clone()].to_string(), (b.id & !crate::live_boxes::SYNTAX_BIT) - 1000))
                .collect()
        })
    };
    wait_until(cx, "각주 칸", |cx| boxes(cx).len() == 4);
    assert_eq!(boxes(cx), vec![("[^b]".to_string(), 1), ("[^a]".into(), 2), ("[^a]:".into(), 2), ("[^b]:".into(), 1)]);
    frame(cx, &h);
    assert!(bounds(cx, &h, "md-live-footnote").is_some(), "위첨자 그림");
    let at = src.find("[^a]").unwrap() + 1;
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(at..at, cx)));
    frame(cx, &h);
    assert_eq!(boxes(cx).len(), 3, "닿은 참조만 원문");
    assert_eq!(text(cx), src);
}

/// 표 위젯(원본 `DrawTable`): 원문 표 줄을 덮고, 칸 글은 표기를 감춘 보일 글, 표 폭은 열 폭 합(본문 폭을 다 채우지 않는다),
/// 열은 행마다 같은 자리·폭, 행 높이 = 줄 높이 + 12px, 머리글 정렬 없으면 가운데. 캐럿이 표에 들어가면 원문.
#[gpui::test]
fn live_preview_draws_tables_like_the_original(cx: &mut TestAppContext) {
    let h = open(cx);
    let e = editor(cx);
    let tables = cx.read(|cx| crate::live_blocks::shown_tables(&e, cx));
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].0, 4, "표 첫 줄");
    let want: Vec<Vec<String>> =
        [["이름", "값", "설명"], ["가", "1", "링크"], ["나나나", "2", "긴 설명 글"]].iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect();
    assert_eq!(tables[0].1, want, "칸 글은 표기를 감춘 보일 글");
    // 표를 덮어 그린다(캐럿 밖)
    let painted = cx.read(|cx| e.read(cx).visible_blocks());
    assert!(painted.iter().any(|(_, _, revealed)| !revealed), "표 덮개: {painted:?}");
    let grid = bounds(cx, &h, "md-live-table-grid").expect("표 격자");
    let g = cx.read(|cx| e.read(cx).text_geometry()).expect("기하");
    let lh = g.line_height;
    // 열: 행마다 같은 자리·폭
    let cell = |cx: &mut TestAppContext, r: usize, c: usize| bounds(cx, &h, &format!("md-live-cell-{r}-{c}")).unwrap_or_else(|| panic!("칸 {r}-{c}"));
    let mut widths = Vec::new();
    for c in 0..3 {
        let head = cell(cx, 0, c);
        for r in 1..3 {
            let b = cell(cx, r, c);
            assert!((b.origin.x - head.origin.x).abs() < gpui::px(0.5) && (b.size.width - head.size.width).abs() < gpui::px(0.5), "열 {c} 행 {r}: {head:?} {b:?}");
        }
        widths.push(head.size.width);
    }
    // 열 폭은 글 너비대로: 값(짧음) < 이름 < 설명
    assert!(widths[1] < widths[0] && widths[0] < widths[2], "{widths:?}");
    // 표 폭 = 열 폭 합, 본문 폭보다 좁다
    let sum = widths.iter().copied().fold(gpui::px(0.), |a, w| a + w);
    assert!((grid.size.width - sum).abs() < gpui::px(2.), "표 폭 {grid:?} · 열 합 {sum:?}");
    assert!(grid.size.width < g.viewport.size.width * 0.8, "본문을 다 채우지 않는다: {grid:?}");
    // 행 높이 = 줄 높이 + 12px(원본 TABLE_ROW_PAD_96 — 칸은 행 아래 괘선 1px 만큼 짧다), 행끼리 맞붙는다
    for r in 0..3 {
        let b = cell(cx, r, 0);
        assert!((b.size.height + gpui::px(1.) - (lh + gpui::px(12.))).abs() < gpui::px(0.5), "행 {r}: {b:?} · 줄 높이 {lh:?}");
        if r > 0 {
            let up = cell(cx, r - 1, 0);
            assert!((b.origin.y - (up.origin.y + lh + gpui::px(12.))).abs() < gpui::px(0.5), "행 {r} 자리: {up:?} {b:?}");
        }
    }
    // 위 괘선 1px: 격자 위 = 머리글 칸 위 − 1px
    assert!((cell(cx, 0, 0).origin.y - grid.origin.y - gpui::px(1.)).abs() < gpui::px(0.5));
    // 캐럿을 표 안으로: 원문(덮개가 걷힌다)
    let inside = DOC.find("| 가").unwrap() + 2;
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(inside..inside, cx)));
    assert!(bounds(cx, &h, "md-live-table-grid").is_none(), "캐럿이 표 안: 원문");
    assert_eq!(text(cx), DOC);
}
