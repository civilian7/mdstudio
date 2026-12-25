//! 5-B: 실시간 미리보기 표기 감추기(`live_preview.rs` + 포크 `conceal.rs`).

use super::*;

/// 표기 감추기: 실시간 미리보기가 켜져 있을 때만, 닿지 않은 표기를 감추고(원문·값은 그대로), 끄면 모두 보인다.
#[gpui::test]
fn live_preview_hide_conceals_markup_off_the_caret_line(cx: &mut TestAppContext) {
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    let src = "**굵게** 글\n## 제목\n끝";
    set_text(cx, &h, src, src.len()..src.len()); // 캐럿은 마지막 줄
    run_command(cx, &h, "view.live_preview");
    // 원본처럼 스위치 하나 — 실시간 미리보기만 켜면 표기 감추기(2026-11-08 하위 설정 없앰)
    let e = editor(cx);
    wait_until(cx, "감추기 범위", |cx| !cx.read(|cx| e.read(cx).effective_concealed_ranges()).is_empty());
    let hidden: Vec<String> = cx.read(|cx| e.read(cx).effective_concealed_ranges().iter().map(|r| src[r.clone()].to_string()).collect());
    assert_eq!(hidden, vec!["**", "**", "## "], "{hidden:?}");
    assert_eq!(text(cx), src, "글은 그대로");
    // 캐럿을 굵게 안으로: 그 굵게가 같은 프레임에 드러난다(디바운스를 기다리지 않음)
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(2..2, cx)));
    frame(cx, &h);
    let hidden: Vec<String> = cx.read(|cx| e.read(cx).effective_concealed_ranges().iter().map(|r| src[r.clone()].to_string()).collect());
    assert_eq!(hidden, vec!["## "], "닿은 굵게는 드러나고 제목 줄만 감춘다");
    // 실시간 미리보기를 끄면 감추기도 풀린다
    run_command(cx, &h, "view.live_preview");
    wait_until(cx, "감추기 풀림", |cx| cx.read(|cx| e.read(cx).concealed_ranges()).is_empty());
    assert!(!cx.read(|cx| crate::live_preview::enabled(cx)));
}

/// (2026-11-06) 드러내기 단위(원본 `MdLiveReveal`): 캐럿이 닿은 꾸밈만 드러나고 같은 줄의 다른 표기는 감춘 채, 줄 머리 표기
/// (`## `)는 그 줄 어디서나, 울타리는 블록 안 어디서나. 캐럿 줄에도 굵게 꾸밈이 남는다. 읽기 전용 문서는 드러내지 않는다.
#[gpui::test]
fn live_preview_reveals_only_the_touched_construct(cx: &mut TestAppContext) {
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    let src = "**굵게** 글 *기울임*
## 제목
```
코드
```
끝";
    set_text(cx, &h, src, src.len()..src.len());
    run_command(cx, &h, "view.live_preview");
    // 원본(`crHost` + `MdLiveReveal`)과 같은 표기 단위가 유일한 방식(2026-11-08 「줄 단위」 설정 없앰)
    let e = editor(cx);
    let hidden = |cx: &mut TestAppContext| -> Vec<String> { cx.read(|cx| e.read(cx).effective_concealed_ranges().iter().map(|r| src[r.clone()].to_string()).collect()) };
    wait_until(cx, "감추기 범위", |cx| hidden(cx).len() == 7);
    let caret = |cx: &mut TestAppContext, at: usize| {
        cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(at..at, cx)));
        frame(cx, &h);
    };
    // 같은 줄이어도 꾸밈 밖이면 모두 감춘 채
    caret(cx, src.find("글").unwrap());
    assert_eq!(hidden(cx), vec!["**", "**", "*", "*", "## ", "```", "```"]);
    // 꾸밈 안·양 끝: 그 꾸밈만
    caret(cx, src.find("기울임").unwrap() + 3);
    assert_eq!(hidden(cx), vec!["**", "**", "## ", "```", "```"]);
    // 제목 줄 = `## `, 코드 블록 안 = 두 울타리
    caret(cx, src.find("제목").unwrap());
    assert_eq!(hidden(cx), vec!["**", "**", "*", "*", "```", "```"]);
    caret(cx, src.find("코드").unwrap());
    assert_eq!(hidden(cx), vec!["**", "**", "*", "*", "## "]);
    // 캐럿 줄에도 굵게 꾸밈
    caret(cx, src.find("글").unwrap());
    let style = cx.read(|cx| crate::live_preview::decoration_at(&e, src.find("굵게").unwrap(), cx));
    assert!(style.is_some_and(|s| s.font_weight.is_some()), "{style:?}");
    // 읽기 전용: 굵게 안에 캐럿이 있어도 드러내지 않는다
    run_command(cx, &h, "view.read_only");
    caret(cx, 2);
    assert_eq!(hidden(cx).len(), 7, "읽기 전용은 감춘 채");
    run_command(cx, &h, "view.read_only");
    caret(cx, 2);
    assert_eq!(hidden(cx).len(), 5);
    assert_eq!(text(cx), src);
}


/// (2026-11-08) 옛 설정 파일에 꺼짐·줄 단위로 남은 하위 키(`live_preview_hide = false`·`live_preview_blocks = false`·
/// `live_preview_reveal = "line"` — 사용자 설정 그대로)가 있어도 실시간 미리보기를 켜면 원본처럼 표기를 감추고(닿은 표기만 원문) 표를 그린다.
#[gpui::test]
fn live_preview_ignores_stale_sub_settings(cx: &mut TestAppContext) {
    let h = start(cx);
    let stale: crate::cmd_gaps::DisplayPrefs =
        toml_edit::de::from_str("live_preview_hide = false\nlive_preview_blocks = false\nlive_preview_reveal = \"line\"\n").unwrap();
    cx.update(|cx| lumi_shell::update_app_prefs::<Prefs>(cx, move |p| p.display = stale.clone()));
    run_command(cx, &h, "view.mode_editor");
    let src = "**굵게** 글 *기울임*\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n끝";
    set_text(cx, &h, src, src.len()..src.len());
    run_command(cx, &h, "view.live_preview");
    let e = editor(cx);
    let hidden = |cx: &mut TestAppContext| -> Vec<String> { cx.read(|cx| e.read(cx).effective_concealed_ranges().iter().map(|r| src[r.clone()].to_string()).collect()) };
    wait_until(cx, "감추기", |cx| hidden(cx).len() >= 4);
    wait_until(cx, "표 위젯", |cx| cx.read(|cx| e.read(cx).blocks().iter().any(|b| b.cover && b.lines == (2..5))));
    // 같은 줄이어도 닿지 않은 꾸밈은 감춘 채(줄 단위가 아니다)
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(src.find("글").unwrap()..src.find("글").unwrap(), cx)));
    frame(cx, &h);
    assert_eq!(&hidden(cx)[..4], ["**", "**", "*", "*"]);
}
/// (2026-11-06, 3단계) 글머리 목록 표지는 깊이별 •◦▪, 할 일 상자는 ☐/☑ 칸(그룹 = 줄 — 캐럿이 그 줄에 오면 원문). 상자를 실제
/// 마우스로 누르면 원문 `[ ]`↔`[x]` 한 글자만 고치고(캐럿 그대로, 칸 그대로), 실행 취소 한 번이면 원래 글. 읽기 전용이면 고치지 않는다.
#[gpui::test]
fn live_preview_draws_bullets_and_toggles_task_boxes(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton, VisualTestContext};
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    let src = "- 하나
  * 둘
- [ ] 할 일
- [x] 끝냄

본문";
    let end = src.len();
    set_text(cx, &h, src, end..end);
    run_command(cx, &h, "view.live_preview");
    let e = editor(cx);
    let ids = |cx: &mut TestAppContext| -> Vec<(String, u64)> {
        cx.read(|cx| e.read(cx).effective_inline_boxes().iter().map(|b| (src[b.range.clone()].to_string(), b.id & !crate::live_boxes::SYNTAX_BIT)).collect())
    };
    wait_until(cx, "목록 칸", |cx| ids(cx).len() == 4);
    frame(cx, &h);
    assert_eq!(ids(cx), vec![("-".into(), 1), ("*".into(), 2), ("- [ ]".into(), 10), ("- [x]".into(), 11)]);
    let drawn = |cx: &mut TestAppContext, sel: &'static str| VisualTestContext::from_window(h.window, cx).debug_bounds(sel).is_some();
    assert!(drawn(cx, "md-live-task-open") && drawn(cx, "md-live-task-done"), "상자 그림");
    // 캐럿이 그 줄에 오면 원문(그 줄 칸만)
    let task = src.find("- [ ]").unwrap();
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(task + 8..task + 8, cx)));
    frame(cx, &h);
    assert_eq!(ids(cx).len(), 3);
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(end..end, cx)));
    frame(cx, &h);
    // 상자 누르기(실제 마우스) → `[x]`, 캐럿 그대로, 칸은 체크로 그대로
    let click = |cx: &mut TestAppContext| {
        let at = cx.read(|cx| e.read(cx).clickable_inline_box_bounds(task)).expect("그린 상자").center();
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        frame(cx, &h);
    };
    click(cx);
    let toggled = src.replacen("- [ ] 할", "- [x] 할", 1);
    assert_eq!(text(cx), toggled);
    assert_eq!(cx.read(|cx| e.read(cx).selected_range()), end..end, "캐럿 그대로");
    assert!(ids(cx).contains(&("- [x]".to_string(), 11)), "누른 칸은 바로 체크로: {:?}", ids(cx));
    // 다시 누르면 되돌리고, 실행 취소 한 번이면 그 앞 글
    click(cx);
    assert_eq!(text(cx), src);
    focus_editor(cx, &h);
    press(cx, &h, "secondary-z");
    assert_eq!(text(cx), toggled, "실행 취소 한 번 = 한 번 누르기");
    press(cx, &h, "secondary-z");
    assert_eq!(text(cx), src);
    // 읽기 전용: 누르기가 글을 고치지 않는다
    run_command(cx, &h, "view.read_only");
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(end..end, cx)));
    frame(cx, &h);
    wait_until(cx, "상자 칸", |cx| cx.read(|cx| e.read(cx).clickable_inline_box_bounds(task)).is_some());
    click(cx);
    assert_eq!(text(cx), src, "읽기 전용은 그대로");
    run_command(cx, &h, "view.read_only");
}

/// (2026-11-06, 4단계) 인용 `> ` = 두 칸 폭 막대 칸 + 블록 옅은 바탕, 알림 블록 = 종류 색 막대·바탕 + 표지 자리에 종류 이름, 수평선 =
/// 덮어 1px 선. 캐럿이 그 줄에 오면 원문(바탕은 그대로). 글은 그대로.
#[gpui::test]
fn live_preview_draws_quotes_alerts_and_rules(cx: &mut TestAppContext) {
    use gpui::VisualTestContext;
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    let src = "> 인용 **굵게**
> 둘째

> [!TIP] 제목
> 본문

---

끝";
    let end = src.len();
    set_text(cx, &h, src, end..end);
    run_command(cx, &h, "view.live_preview");
    let e = editor(cx);
    let ids = |cx: &mut TestAppContext| -> Vec<(String, u64)> {
        cx.read(|cx| e.read(cx).effective_inline_boxes().iter().map(|b| (src[b.range.clone()].to_string(), b.id & !crate::live_boxes::SYNTAX_BIT)).collect())
    };
    wait_until(cx, "인용 칸", |cx| ids(cx).len() == 5);
    frame(cx, &h);
    // 보통 인용 막대(20) 둘, 알림(도움말 = 2번째) 막대(22) 둘 + 종류 이름(32)
    assert_eq!(ids(cx), vec![("> ".into(), 20), ("> ".into(), 20), ("> ".into(), 22), ("[!TIP]".into(), 32), ("> ".into(), 22)]);
    let drawn = |cx: &mut TestAppContext, sel: &'static str| VisualTestContext::from_window(h.window, cx).debug_bounds(sel);
    let bar = drawn(cx, "md-live-quote-bar").expect("막대");
    assert!((bar.size.width - gpui::px(3.)).abs() < gpui::px(0.5), "3px 막대: {bar:?}");
    assert!(drawn(cx, "md-live-alert-title").is_some(), "종류 이름");
    // 바탕: 인용 블록·알림 블록 각각 한 범위
    let areas: Vec<String> = cx.read(|cx| crate::live_preview::area_ranges(&e, cx).into_iter().map(|r| src[r].to_string()).collect());
    assert_eq!(areas, vec!["> 인용 **굵게**
> 둘째", "> [!TIP] 제목
> 본문"]);
    // 수평선: 원문 줄을 덮는 블록 + 1px 선
    let rule_line = 6;
    wait_until(cx, "수평선 블록", |cx| cx.read(|cx| e.read(cx).blocks().iter().any(|b| b.lines == (rule_line..rule_line + 1) && b.cover)));
    frame(cx, &h);
    let rule = drawn(cx, "md-live-rule").expect("수평선");
    assert!(rule.size.width > gpui::px(50.), "{rule:?}");
    // 캐럿을 인용 첫 줄로: 그 줄 막대만 원문(같은 프레임), 바탕은 그대로. 닿지 않은 굵게 표기는 감춘 채(원본 표기 단위)
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(2..2, cx)));
    frame(cx, &h);
    assert_eq!(ids(cx).len(), 4);
    let hidden: Vec<String> = cx.read(|cx| e.read(cx).effective_concealed_ranges().iter().map(|r| src[r.clone()].to_string()).collect());
    assert_eq!(hidden, vec!["**", "**"]);
    assert_eq!(cx.read(|cx| crate::live_preview::area_ranges(&e, cx).len()), 2);
    assert_eq!(text(cx), src);
}

/// (2026-11-19) 좁아져 소프트 줄 바꿈으로 접힌 인용·알림 줄: 이어지는 행이 `> ` 폭만큼 들여써지고(포크 `set_wrap_hang_indents`) 그 자리에
/// 막대가 이어진다(포크 `ContinuationStrip`) — 사용자 보고 「폭이 좁아지면 띠가 끊어진다」. 겹친 인용은 깊이마다, 알림도. 캐럿이 와서
/// 표지가 드러나도 막대는 그대로(들여쓴 빈 자리), 실시간 미리보기를 끄면 막대도 들여쓰기 글자도 없다.
#[gpui::test]
fn live_preview_quote_bar_continues_on_wrapped_rows(cx: &mut TestAppContext) {
    use gpui::VisualTestContext;
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let long = "표기 실측 조사 한 항목. ".repeat(30);
    let src = format!("> {long}\n> > {long}\n\n> [!NOTE] 제목\n> {long}\n\n끝");
    let end = src.len();
    set_text(cx, &h, &src, end..end);
    run_command(cx, &h, "view.live_preview");
    let e = editor(cx);
    let strips = |cx: &mut TestAppContext| cx.read(|cx| e.read(cx).continuation_strip_bounds());
    wait_until(cx, "이어지는 행 막대", |cx| strips(cx).len() == 4);
    frame(cx, &h);
    // 첫 줄 1 + 겹친 줄 2(깊이마다) + 알림 본문 줄 1. 알림 첫 줄(`> [!NOTE] 제목`)은 접히지 않아 없다
    let got = strips(cx);
    assert_eq!(got.len(), 4, "{got:?}");
    let g = cx.read(|cx| e.read(cx).text_geometry()).expect("기하");
    let cell = g.cell_width;
    let bar = gpui::px(3.);
    // x = 막대 칸 가운데(칸 폭 두 칸): 깊이 1 = 한 칸, 깊이 2 = 세 칸 — 첫 행 막대와 같은 x
    let x0 = g.text_left + cell - bar / 2.;
    let x1 = g.text_left + cell * 3. - bar / 2.;
    for (s, want) in got.iter().zip([x0, x0, x1, x0]) {
        assert!((s.origin.x - want).abs() < gpui::px(0.6), "x: {s:?} 기대 {want:?}");
        assert!((s.size.width - bar).abs() < gpui::px(0.01));
        assert!(s.size.height >= g.line_height * 1.5, "이어지는 행 여럿: {s:?}");
    }
    // 첫 행 막대 칸과 맞닿아 이어진다: 화면에 그린 막대 중 하나는 x 가 같고 그 아래 끝이 띠 위 끝
    let drawn = VisualTestContext::from_window(h.window, cx).debug_bounds("md-live-quote-bar").expect("첫 행 막대");
    assert!(
        got.iter().any(|s| (s.origin.x - drawn.origin.x).abs() < gpui::px(0.6) && (s.origin.y - drawn.bottom()).abs() < gpui::px(1.)),
        "막대 {drawn:?} 띠 {got:?}"
    );
    // 캐럿을 첫 인용 줄로(표지 드러남): 띠는 그대로 넷(들여쓴 빈 자리)
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(2..2, cx)));
    frame(cx, &h);
    assert_eq!(strips(cx).len(), 4, "드러나도 이어지는 행 막대");
    assert_eq!(text(cx), src, "글은 그대로");
    // 끄면 띠 없음
    run_command(cx, &h, "view.live_preview");
    wait_until(cx, "띠 지움", |cx| strips(cx).is_empty());
}

/// (2026-11-19, docs/99 곁가지) 실시간 미리보기 코드 블록·인용 바탕이 라이트 테마에서도 편집기 바탕과 구별된다(예전엔 `muted` = 흰색이라
/// 255,255,255). 라이트는 미리보기 코드 블록 바탕(테마 `accent`)과 같은 색, 다크는 예전 값 그대로.
#[gpui::test]
fn live_preview_code_and_quote_backgrounds_show_in_both_themes(cx: &mut TestAppContext) {
    let _h = start(cx);
    // 바탕(불투명) 위에 반투명 색을 얹은 밝기 차이
    fn over(bg: gpui::Hsla, fg: gpui::Hsla) -> f32 {
        let (b, f) = (gpui::Rgba::from(bg), gpui::Rgba::from(fg));
        let mix = |x: f32, y: f32| x * (1.0 - f.a) + y * f.a;
        let lum = |r: f32, g: f32, bl: f32| 0.2126 * r + 0.7152 * g + 0.0722 * bl;
        (lum(b.r, b.g, b.b) - lum(mix(b.r, f.r), mix(b.g, f.g), mix(b.b, f.b))).abs()
    }
    for mode in lumi_theme::Mode::ALL {
        cx.update(|cx| lumi_theme::set_mode(cx, mode));
        let (code, quote, bg, muted, accent) = cx.read(|cx| {
            use gpui_kit::component::ActiveTheme as _;
            let t = cx.theme();
            (crate::live_preview::code_bg(cx), crate::live_preview::quote_bg(cx), t.background, t.muted, t.accent)
        });
        // 편집기 바탕 = 테마 바탕(두 테마 모두 surface.panel = editor.bg)
        let editor_bg = bg;
        if mode.is_dark() {
            assert_eq!(code, muted.opacity(0.7), "다크는 예전 그대로");
            assert_eq!(quote, muted.opacity(0.45));
        } else {
            assert_eq!(code, accent, "라이트 코드 블록 = 미리보기 코드 블록 바탕");
        }
        let inline = cx.read(crate::live_preview::inline_code_bg);
        if mode.is_dark() {
            assert_eq!(inline, muted, "다크 인라인 코드는 예전 그대로");
        } else {
            assert_eq!(inline, accent, "라이트 인라인 코드 = 미리보기 인라인 코드 바탕");
            assert!(over(editor_bg, inline) > 0.02, "라이트 인라인 코드 바탕이 본문 바탕과 구별");
        }
        let (dc, dq) = (over(editor_bg, code), over(editor_bg, quote));
        assert!(dc > 0.02 && dq > 0.015, "{mode:?}: 바탕과 구별(코드 {dc}, 인용 {dq})");
        assert!(dc > dq, "{mode:?}: 인용이 코드보다 옅다");
    }
}

/// 줄 `line`(바이트 범위)의 화면 행마다 첫 글자 (바이트, x, y) — docs/99 부록의 측정 방식(`range_to_bounds`).
fn row_starts(cx: &mut TestAppContext, src: &str, line: std::ops::Range<usize>) -> Vec<(usize, f32, f32)> {
    let e = editor(cx);
    let mut out = Vec::new();
    let mut last_y = f32::MIN;
    for (i, _) in src[line.clone()].char_indices() {
        let o = line.start + i;
        if let Some(b) = cx.read(|cx| e.read(cx).range_to_bounds(&(o..o))) {
            let y = f32::from(b.origin.y);
            if y > last_y + 2.0 {
                out.push((o, f32::from(b.origin.x), y));
                last_y = y;
            }
        }
    }
    out
}

/// 바이트 `o` 글자의 x.
fn x_at(cx: &mut TestAppContext, o: usize) -> f32 {
    let e = editor(cx);
    cx.read(|cx| e.read(cx).range_to_bounds(&(o..o))).map(|b| f32::from(b.origin.x)).expect("글자 자리")
}

/// (2026-11-19, docs/99 「탭 폭」) 편집기에서 탭은 다음 탭 위치(설정 탭 폭 4칸 간격)까지 — 예전엔 글꼴의 탭 글리프라 공백 한 칸 폭이었다
/// (`\tX` 의 X 가 1칸, `a\tX` 가 2칸). 실시간 미리보기를 켜도(감춘 표기가 있는 줄) 같다.
#[gpui::test]
fn editor_tabs_reach_the_next_tab_stop(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let lines = ["X", "\tX", "    X", "\t\tX", "a\tX", "가\tX", "**굵게**\tX", "끝"];
    let src = lines.join("\n");
    let end = src.len();
    set_text(cx, &h, &src, end..end);
    frame(cx, &h);
    let mut starts = Vec::new();
    let mut at = 0;
    for l in &lines {
        starts.push(at);
        at += l.len() + 1;
    }
    let left = x_at(cx, starts[0]);
    let cell = x_at(cx, starts[2] + 1) - x_at(cx, starts[2]);
    assert!(cell > 1.0, "칸 폭 {cell}");
    // (줄, X 바이트, 기대 칸)
    let checks: [(usize, usize, f32); 5] = [(1, 1, 4.), (2, 4, 4.), (3, 2, 8.), (4, 2, 4.), (5, 4, 4.)];
    let measure = |cx: &mut TestAppContext| -> Vec<f32> { checks.iter().map(|&(l, b, _)| x_at(cx, starts[l] + b) - left).collect() };
    let got = measure(cx);
    for (&(line, _, cells), x) in checks.iter().zip(&got) {
        assert!((x - cell * cells).abs() < 0.6, "줄 {line} {:?}: X x {x} · 기대 {} (칸 {cell}) — 전체 {got:?}", lines[line], cell * cells);
    }
    // 실시간 미리보기: `**` 를 감춘 줄도 탭은 다음 위치(굵게 두 글자 = 4칸 → 탭은 8칸까지)
    run_command(cx, &h, "view.live_preview");
    let e = editor(cx);
    wait_until(cx, "감추기", |cx| cx.read(|cx| e.read(cx).effective_concealed_ranges().iter().any(|r| r.start >= starts[6] && r.end <= starts[7])));
    frame(cx, &h);
    let x = x_at(cx, starts[6] + "**굵게**\t".len()) - left;
    let bold_end = x_at(cx, starts[6] + "**굵게".len()) - left;
    let stop = ((bold_end + 0.05) / (cell * 4.)).floor() * cell * 4. + cell * 4.;
    assert!((x - stop).abs() < 0.6, "감춘 줄 X x {x} · 기대 {stop} (굵게 끝 {bold_end})");
    for (&(line, _, cells), x) in checks.iter().zip(&measure(cx)) {
        assert!((x - cell * cells).abs() < 0.6, "실시간 미리보기 줄 {line}: {x}");
    }
    run_command(cx, &h, "view.live_preview");
}

/// (2026-11-19, docs/99 「탭 폭」) 미리보기(TextView)에서도 탭은 다음 탭 위치(설정 탭 폭 4칸 간격)까지 — 예전엔 글꼴 탭 글리프 폭
/// (거의 0)이라 Go 코드의 탭 들여쓰기가 사라졌다. 원문 탭은 그대로: 끌어 고르면 `\t`, 복사해도 `\t`(공백으로 펼치지 않음).
#[gpui::test]
fn preview_tabs_reach_the_next_tab_stop(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton, VisualTestContext};
    use gpui_kit::component::text::RangeHighlight;
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    let preview = {
        let t = active_tab(cx);
        cx.read(|cx| t.read(cx).preview_entity().clone())
    };
    set_text(cx, &h, "```go\nfunc f() {\n\tX\n    X\n}\n```\n", 0..0);
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    wait_until(cx, "코드 블록", |cx| cx.read(|cx| preview.read(cx).rendered_for_test(cx)).contains("    X"));
    settle(cx, &h);
    let doc = cx.read(|cx| preview.read(cx).doc_for_test());
    let shown = cx.read(|cx| preview.read(cx).rendered_for_test(cx));
    let tab = shown.find("\tX").expect("탭 줄");
    let spaces = shown.find("    X").expect("공백 줄");
    // 범위 강조 색으로 글자 자리 재기: 탭·그 뒤 X, 공백 줄 첫 공백·X
    let colors = [gpui::hsla(0., 1., 0.5, 1.), gpui::hsla(0.3, 1., 0.5, 1.), gpui::hsla(0.6, 1., 0.5, 1.), gpui::hsla(0.8, 1., 0.5, 1.)];
    let ranges = [tab..tab + 1, tab + 1..tab + 2, spaces..spaces + 1, spaces + 4..spaces + 5];
    cx.update(|cx| {
        doc.update(cx, |d, cx| d.set_range_highlights(ranges.iter().zip(colors).map(|(r, c)| RangeHighlight::new(r.clone(), c)), cx))
    })
    .expect("범위 강조");
    frame(cx, &h);
    let boxes: Vec<gpui::Bounds<f32>> = cx
        .update_window(h.window, |_, window, _| {
            let scale = window.scale_factor();
            let quads = window.rendered_quads();
            colors
                .iter()
                .map(|c| {
                    let q = quads.iter().find(|q| q.background == (*c).into()).expect("강조 사각형");
                    gpui::Bounds::new(gpui::point(q.bounds.origin.x.0 / scale, q.bounds.origin.y.0 / scale), gpui::size(q.bounds.size.width.0 / scale, q.bounds.size.height.0 / scale))
                })
                .collect()
        })
        .unwrap();
    let (tab_box, x1, space1, x2) = (boxes[0], boxes[1], boxes[2], boxes[3]);
    let cell = x2.size.width; // 고정폭: X 폭 = 공백 폭
    println!("미리보기 탭: 줄 시작 {} · \\tX 의 X x {} · 공백 4칸 뒤 X x {} · 칸 {cell} · 탭 폭 {}", tab_box.origin.x, x1.origin.x, x2.origin.x, tab_box.size.width);
    assert!(cell > 1., "칸 폭 {cell}");
    assert!((tab_box.origin.x - space1.origin.x).abs() < 0.6, "두 줄 시작이 같다: {boxes:?}");
    assert!((x1.origin.x - x2.origin.x).abs() < 0.6, "\\tX 의 X 는 공백 네 칸 뒤 X 와 같은 x: {boxes:?}");
    // 강조 사각형은 화소에 맞춰 그려져(칸 7.8 → 8) 4칸이면 1px 안쪽 차이
    assert!((tab_box.size.width - cell * 4.).abs() < 1.5, "탭 폭 = 공백 4칸: {boxes:?}");

    // 끌어 고르기: 탭 칸 왼쪽 끝 → X 오른쪽 끝. 고른 글·복사한 글에 원문 탭
    cx.update(|cx| doc.update(cx, |d, cx| d.clear_range_highlights(cx)));
    let y = tab_box.origin.y + tab_box.size.height / 2.;
    let from = gpui::point(gpui::px(tab_box.origin.x + 0.5), gpui::px(y));
    let to = gpui::point(gpui::px(x1.origin.x + x1.size.width - 0.5), gpui::px(y));
    {
        let mut v = VisualTestContext::from_window(h.window, cx);
        v.simulate_mouse_move(from, None, Modifiers::none());
        v.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        v.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        v.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    }
    cx.run_until_parked();
    frame(cx, &h);
    let selected = cx.read(|cx| doc.read(cx).selected_text());
    // 줄 끝까지 끌면 줄바꿈까지 고른다(코드 블록 행) — 앞의 탭이 핵심
    assert_eq!(selected.trim_end_matches('\n'), "\tX", "고른 글");
    cx.dispatch_action(h.window, gpui_kit::component::input::Copy);
    cx.run_until_parked();
    let clip = cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
    assert_eq!(clip, "\tX", "복사한 글");
}

/// (2026-11-19, docs/99 1·5·8·9번) 실시간 미리보기에서 접힌 목록·할 일·번호·중첩·인용 안 목록·목록 안 인용·정의 목록 줄의 이어지는 행이
/// 표지 아래가 아니라 글 시작 x 에서 시작한다(포크 `set_wrap_hang_indents`, [`crate::live_preview`] `hang_indents`). `- > 인용` 은 이어지는
/// 행에도 막대가 그려진다. 탭으로 들여쓴 줄은 탭 뒤 글 x(6번, 포크 공통 규칙). 실시간 미리보기를 끄면 목록은 원문 그대로(표지 아래 — 일반
/// 편집기 관례), 탭 줄은 그대로 탭 뒤.
#[gpui::test]
fn live_preview_list_rows_hang_under_the_item_text(cx: &mut TestAppContext) {
    let h = start(cx);
    // 오른쪽 AI 채팅(첫 실행에 열림)을 닫아 편집기 폭을 예전대로 — 접힌 행이 늘어 확인할 줄이 화면 밖으로 밀리지 않게
    cx.update(|cx| lumi_shell::set_tool_window_open(cx, lumi_shell::ToolSide::Right, false));
    frame(cx, &h);
    run_command(cx, &h, "view.mode_editor");
    let long = "목록 항목 글이 길어서 여러 행으로 접힌다. ".repeat(10);
    let items = [
        format!("- {long}"),
        format!("- [ ] {long}"),
        format!("1. {long}"),
        "- 위".to_string(),
        format!("  - {long}"),
        format!("> - {long}"),
        format!("- > {long}"),
        String::new(),
        "용어".to_string(),
        format!(": {long}"),
        String::new(),
        format!("\t{long}"),
        String::new(),
        "끝".to_string(),
    ];
    let src = items.join("\n");
    let end = src.len();
    set_text(cx, &h, &src, end..end);
    // 줄마다 바이트 범위, 확인할 (줄 번호, 글 시작 바이트 — 줄 처음 기준)
    let mut starts = Vec::new();
    let mut at = 0;
    for l in &items {
        starts.push(at..at + l.len());
        at += l.len() + 1;
    }
    let checks: [(usize, usize); 8] = [(0, 2), (1, 6), (2, 3), (4, 4), (5, 4), (6, 4), (9, 2), (11, 1)];
    run_command(cx, &h, "view.live_preview");
    let e = editor(cx);
    let hung = |cx: &mut TestAppContext| {
        frame(cx, &h);
        let r = row_starts(cx, &src, starts[0].clone());
        r.len() >= 2 && (r[1].1 - x_at(cx, starts[0].start + 2)).abs() < 0.6
    };
    wait_until(cx, "목록 이어지는 행 들여쓰기", hung);
    for (line, text_at) in checks {
        let rows = row_starts(cx, &src, starts[line].clone());
        assert!(rows.len() >= 2, "줄 {line} 이 접혀야 한다: {rows:?}");
        let want = x_at(cx, starts[line].start + text_at);
        assert!((rows[1].1 - want).abs() < 0.6, "줄 {line} 이어지는 행 x {} · 글 시작 x {want}", rows[1].1);
        assert!(rows[0].1 < want, "줄 {line}: 첫 행은 표지부터");
    }
    // 목록 안 인용 `- > 글`: 이어지는 행 막대(인용 줄 둘 — `> - 글` 과 `- > 글`)
    let strips = cx.read(|cx| e.read(cx).continuation_strip_bounds());
    assert_eq!(strips.len(), 2, "{strips:?}");
    let quote_line = &starts[6];
    let bar_x = x_at(cx, quote_line.start + 2);
    assert!(strips.iter().any(|s| f32::from(s.origin.x) > bar_x - 0.5 && f32::from(s.right()) < x_at(cx, quote_line.start + 4) + 0.5), "`>` 칸 안: {strips:?}");
    assert_eq!(text(cx), src, "글은 그대로");
    // 끄면 목록은 원문 그대로 표지 아래, 탭 줄은 탭 뒤 글 x(일반 편집기도 같은 규칙)
    run_command(cx, &h, "view.live_preview");
    let text_left = cx.read(|cx| e.read(cx).text_geometry()).map(|g| f32::from(g.text_left)).expect("기하");
    wait_until(cx, "꺼짐", |cx| {
        frame(cx, &h);
        let r = row_starts(cx, &src, starts[0].clone());
        r.len() >= 2 && (r[1].1 - text_left).abs() < 0.6
    });
    let rows = row_starts(cx, &src, starts[11].clone());
    let want = x_at(cx, starts[11].start + 1);
    assert!(rows.len() >= 2 && (rows[1].1 - want).abs() < 0.6 && want > text_left + 1.0, "탭 줄: {rows:?} 글 x {want}");
}

/// (2026-11-19, docs/99 7번) 실시간 미리보기의 배율 제목 줄(H1 1.6배): 거터 북마크 칸 판정이 배율 행 높이 전체 — 예전엔 아래쪽 약 37%가 `None`.
#[gpui::test]
fn heading_row_bookmark_gutter_covers_the_scaled_height(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let src = "본문\n\n# 짧은 제목\n\n끝";
    let end = src.len();
    set_text(cx, &h, src, end..end);
    run_command(cx, &h, "view.live_preview");
    let e = editor(cx);
    wait_until(cx, "제목 배율", |cx| cx.read(|cx| e.read(cx).blocks().iter().any(|b| b.text_scale() > 1.5)));
    frame(cx, &h);
    let p = cx.read(|cx| e.read(cx).bookmark_gutter_point(2)).expect("북마크 칸");
    let tops = cx.read(|cx| e.read(cx).visible_line_tops());
    let top = |l: usize| tops.iter().find(|(x, _)| *x == l).map(|t| t.1).expect("줄 위치");
    let row = top(3) - top(2);
    let lh = cx.read(|cx| e.read(cx).text_geometry()).map(|g| g.line_height).expect("기하");
    assert!(row > lh * 1.5, "H1 행 높이: {row:?} / {lh:?}");
    // 칸 가운데(첫 행 줄 높이 가운데) 기준으로 위쪽 끝·아래쪽 끝 바로 앞까지 그 줄
    let row_top = p.y - lh / 2.;
    for f in [0.05f32, 0.5, 0.8, 0.97] {
        let at = gpui::point(p.x, row_top + row * f);
        assert_eq!(cx.read(|cx| e.read(cx).bookmark_gutter_line_at(at)), Some(2), "행 높이의 {f}");
    }
}
