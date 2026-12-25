//! 미리보기 확장 문법(docs/80 P0): 형광펜·첨자·밑줄·옵시디언 주석/태그/블록 참조·`:::` 상자·정의 목록·속성이 미리보기에 그려지고,
//! 상자 울타리로 바뀐 글의 자리가 할 일 상자 누르기에서 원문 자리로 옮겨진다.

use super::*;

const DOC: &str = "# 확장 {#내-아이디}\n\n물 H~2~O 와 넓이 9m^2^ 와 ==형광== 과 ++밑줄++ %%숨긴 주석%% 과 #태그 끝. ^blk-1\n\n%%\n여러 줄 숨김\n%%\n\n::: note 알아 두기\n- [ ] 상자 안 할 일\n:::\n\n::: details 펼치기\n접힌 본문\n:::\n\n마크다운\n:   읽기 쉬운 평문\n\n- [ ] 뒤 할 일\n";

#[gpui::test]
fn extended_syntax_renders_in_the_preview(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    set_text(cx, &h, DOC, 0..0);
    let t = active_tab(cx);
    let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    settle(cx, &h);
    wait_until(cx, "미리보기 글", |cx| cx.read(|cx| preview.read(cx).rendered_for_test(cx).contains("형광")));
    let shown = cx.read(|cx| preview.read(cx).rendered_for_test(cx));
    // 첨자는 기호 없이, 단일 물결은 취소선이 아니다(글자가 남는다)
    assert!(shown.contains("H2O"), "아래첨자: {shown}");
    assert!(shown.contains("9m2"), "위첨자: {shown}");
    // 형광펜·밑줄 구분자는 사라진다
    assert!(!shown.contains("==") && !shown.contains("++"), "구분자: {shown}");
    // 주석은 문단 안·여러 줄 모두 숨는다
    assert!(!shown.contains("숨긴 주석") && !shown.contains("여러 줄 숨김") && !shown.contains("%%"), "주석: {shown}");
    // 태그·블록 참조는 글자 그대로 보인다
    assert!(shown.contains("#태그") && shown.contains("^blk-1"), "태그·블록 참조: {shown}");
    // 제목의 속성 묶음은 떼어진다
    assert!(shown.contains("확장") && !shown.contains("{#"), "속성: {shown}");
    // 상자·정의 목록 표지는 글로 보이지 않는다
    assert!(!shown.contains(":::") && !shown.contains("lumi-box"), "상자: {shown}");
    assert!(shown.contains("읽기 쉬운 평문") && !shown.contains(":   읽기"), "정의 목록: {shown}");
    // 블록 지도는 원문 줄 번호로 맞는다(상자 하나 = 블록 하나, 줄 수 같음)
    let ready = crate::preview::prepared(DOC).into_owned();
    assert_eq!(ready.matches('\n').count(), DOC.matches('\n').count());
    let map = md_studio_preview::blocks::BlockMap::build(&ready);
    assert_eq!(cx.read(|cx| preview.read(cx).block_count_for_test(cx)), map.len(), "미리보기 블록 = 블록 지도 항목");
    let box_line = DOC.split('\n').position(|l| l.starts_with("::: note")).unwrap();
    assert!(map.blocks().iter().any(|b| b.first_line == box_line), "상자 블록이 원문 여는 줄에서 시작한다");

    // 상자 울타리로 길이가 바뀐 뒤의 할 일 상자를 눌러도 원문 자리가 고쳐진다
    let view_at = ready.find("- [ ] 뒤 할 일").unwrap();
    let doc_at = DOC.find("- [ ] 뒤 할 일").unwrap();
    assert_ne!(view_at, doc_at, "다듬은 글 자리는 원문 자리와 다르다");
    cx.update_window(h.window, |_, window, cx| preview.update(cx, |p, cx| p.toggle_task(view_at, false, window, cx))).unwrap();
    let after = text(cx);
    assert_eq!(&after[doc_at..doc_at + "- [x]".len()], "- [x]", "원문 자리의 상자가 고쳐졌다");
    // 상자 안 할 일: 중첩 TextView 가 본문 기준 자리를 내면 확장이 본문 시작 자리를 더한다(`extensions_at`)
    let ready = crate::preview::prepared(&after).into_owned();
    let body = ready.find("\n- [ ] 상자 안").unwrap() + 1;
    cx.update_window(h.window, |_, window, cx| preview.update(cx, |p, cx| p.toggle_task(body, false, window, cx))).unwrap();
    assert!(text(cx).contains("- [x] 상자 안 할 일"), "상자 안 할 일도 원문에서 고쳐졌다");
}

/// (2026-11-19, docs/99 4번) 미리보기 알림의 긴 제목은 상자 안에서 줄바꿈된다 — 예전엔 아이콘 옆 한 줄로 고정돼 오른쪽이 잘렸다.
#[gpui::test]
fn long_alert_title_wraps_inside_the_box(cx: &mut TestAppContext) {
    let title = "아주 긴 알림 제목이 미리보기 폭을 넘어서 여러 줄로 접혀야 한다 ".repeat(4);
    let doc = format!("> [!WARNING] {title}\n> 본문\n");
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    set_text(cx, &h, &doc, 0..0);
    let t = active_tab(cx);
    let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    settle(cx, &h);
    let bounds = |cx: &mut TestAppContext, sel: &'static str| {
        frame(cx, &h);
        gpui::VisualTestContext::from_window(h.window, cx).debug_bounds(sel)
    };
    wait_until(cx, "알림 상자", |cx| bounds(cx, "lumi-alert-title").is_some());
    let (b, t) = (bounds(cx, "lumi-alert").expect("알림 상자"), bounds(cx, "lumi-alert-title").expect("알림 제목"));
    assert!(t.right() <= b.right() + gpui::px(0.5), "제목이 상자 안: 상자 {b:?} 제목 {t:?}");
    assert!(t.size.height > gpui::px(30.), "긴 제목은 여러 줄: {t:?}");
}

/// P1: 이모지 단축 이름·약어. 약어 정의 줄은 사라지고, 정의를 고치면(다듬은 글이 같아도) 다시 파싱한다.
#[gpui::test]
fn emoji_and_abbreviations_render_in_the_preview(cx: &mut TestAppContext) {
    const P1: &str = "좋아요 :smile: 그리고 `:smile:` 와 HTML 문서.\n\n*[HTML]: Hyper Text Markup Language\n\n::: note\n상자 안 HTML :tada:\n:::\n";
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    set_text(cx, &h, P1, 0..0);
    let t = active_tab(cx);
    let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    settle(cx, &h);
    wait_until(cx, "미리보기 글", |cx| cx.read(|cx| preview.read(cx).rendered_for_test(cx).contains("좋아요")));
    let shown = cx.read(|cx| preview.read(cx).rendered_for_test(cx));
    assert!(shown.contains("좋아요 😄"), "이모지: {shown}");
    assert!(shown.contains(":smile:"), "코드 안은 그대로: {shown}");
    assert!(!shown.contains("*[HTML]") && !shown.contains("Hyper Text"), "약어 정의 줄은 숨는다: {shown}");
    assert!(shown.contains("HTML 문서"), "약어 글자는 그대로: {shown}");
    // 정의는 문서 전체에서 모은다(상자 본문은 따로 파싱되어도 같은 정의)
    let abbrs = cx.read(|cx| preview.read(cx).abbrs_for_test());
    assert_eq!(abbrs.title("HTML"), Some("Hyper Text Markup Language"));
    // 같은 길이로 풀이만 바꾼다 → 다듬은 글은 같고(공백) 정의 해시가 달라 다시 파싱 판이 바뀐다
    let before = abbrs.hash();
    let edited = P1.replace("Hyper Text Markup Language", "Hyper Text Markup Languagf");
    assert_eq!(crate::preview::prepared(P1), crate::preview::prepared(&edited));
    let len = text(cx).len();
    set_text(cx, &h, &edited, 0..len);
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    settle(cx, &h);
    wait_until(cx, "새 약어 풀이", |cx| cx.read(|cx| preview.read(cx).abbrs_for_test().title("HTML") == Some("Hyper Text Markup Languagf")));
    assert_ne!(cx.read(|cx| preview.read(cx).abbrs_for_test().hash()), before);
}

/// (2026-11-19, docs/98 #27·#33) 원시 HTML `<sub>`/`<sup>`(문단·마크다운 표·HTML 표 칸)·`<dl>`. 첨자가 든 칸이 그 첨자 때문에 접히지
/// 않는다(첨자 태그를 뺀 같은 문서와 내용 높이가 같다), 정의 목록의 용어와 뜻풀이가 한 줄로 붙지 않는다. 첨자가 든 HTML 표 칸·
/// HTML 문단이 여럿(같은 내용 포함)이어도 그리기가 죽지 않는다(원문 자리 없는 흐름 id 가 겹쳐 panic 하던 것).
#[gpui::test]
fn html_sub_sup_and_dl_render_in_the_preview(cx: &mut TestAppContext) {
    const DOC: &str = "문단 H<sub>2</sub>O 와 9m<SUP class=\"u\">2</SUP> 끝.\n\n| 식 | 값 |\n|---|---|\n| H<sub>2</sub>O | 9m<sup>2</sup> |\n\n<table><tr><th>이름</th><th>식</th></tr><tr><td>물</td><td>H<sub>2</sub>O 와 넓이 9m<sup>2</sup> 를 함께 적은 칸</td></tr><tr><td>이산화탄소</td><td><b>CO<sub>2</sub></b> 와 e<sup>iπ</sup> + 1 = 0</td></tr><tr><td>x<sup>2</sup></td><td>x<sup>2</sup></td></tr></table>\n\n<div><p>a<sup>1</sup></p><p>b<sup>2</sup> c <sub>3</sub></p></div>\n\n<dl>\n  <dt>HTML 용어</dt>\n  <dd>HTML <b>뜻풀이</b> x<sup>2</sup></dd>\n  <dt>둘째</dt><dd>둘째 뜻</dd>\n</dl>\n\n끝 문단\n";
    let plain: String = ["<sub>", "</sub>", "<SUP class=\"u\">", "</SUP>", "<sup>", "</sup>"].iter().fold(DOC.to_string(), |s, t| s.replace(t, ""));
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    let t = active_tab(cx);
    let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
    let mut show = |doc: &str| {
        let len = text(cx).len();
        set_text(cx, &h, doc, 0..len);
        cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
        let doc = doc.to_string();
        wait_until(cx, "미리보기 글", |cx| cx.read(|cx| preview.read(cx).shown_for_test() == doc && preview.read(cx).rendered_for_test(cx).contains("끝 문단")));
        settle(cx, &h);
        cx.read(|cx| (preview.read(cx).rendered_for_test(cx), preview.read(cx).content_height_for_test(cx)))
    };
    let (shown, height) = show(DOC);
    assert!(shown.contains("H2O") && shown.contains("9m2"), "첨자 글자: {shown}");
    assert!(!shown.to_ascii_lowercase().contains("<sup") && !shown.contains("<dl") && !shown.contains("<dt"), "태그가 글로 보이지 않는다: {shown}");
    assert!(shown.contains("HTML 용어") && shown.contains("뜻풀이") && shown.contains("둘째 뜻"), "정의 목록: {shown}");
    assert!(!shown.contains("용어HTML") && !shown.contains("둘째둘째"), "용어와 뜻풀이가 붙지 않는다: {shown}");
    let (_, plain_height) = show(&plain);
    assert!((height - plain_height).abs() < 8.0, "첨자 때문에 칸·줄이 접히지 않는다: 첨자 {height} / 평문 {plain_height}");
}

/// docs/98 6.5(#8·#9): 본문 글꼴로는 깨지던 이모지(VS16·ZWJ·키캡, 단축 이름 포함)가 미리보기 글에 한 덩어리로 남고(조각·중복 없음),
/// 따로 그리는 요소 때문에 문단·표 칸·제목이 접히지 않는다(같은 자리를 코드포인트 하나짜리 이모지로 바꾼 문서와 내용 높이가 같다).
#[gpui::test]
fn emoji_sequences_render_whole_in_the_preview(cx: &mut TestAppContext) {
    const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let doc = format!(
        "# 제목 \u{26A0}\u{FE0F}\n\n문단 하트 \u{2764}\u{FE0F} 가족 {FAMILY} 키캡 1\u{FE0F}\u{20E3} 단축 :warning: 끝.\n\n| 번호 | 이모지 | 설명 |\n|---|---|---|\n| 1 | \u{2764}\u{FE0F} {FAMILY} | 칸 |\n\n> [!NOTE]\n> 알림 {FAMILY}\n\n끝 문단\n"
    );
    let plain = [FAMILY, "\u{2764}\u{FE0F}", "\u{26A0}\u{FE0F}", "1\u{FE0F}\u{20E3}", ":warning:"].iter().fold(doc.clone(), |s, t| s.replace(t, "\u{1F600}"));
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    let t = active_tab(cx);
    let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
    let mut show = |doc: &str| {
        let len = text(cx).len();
        set_text(cx, &h, doc, 0..len);
        cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
        let doc = doc.to_string();
        wait_until(cx, "미리보기 글", |cx| cx.read(|cx| preview.read(cx).shown_for_test() == doc && preview.read(cx).rendered_for_test(cx).contains("끝 문단")));
        settle(cx, &h);
        cx.read(|cx| (preview.read(cx).rendered_for_test(cx), preview.read(cx).content_height_for_test(cx)))
    };
    let (shown, height) = show(&doc);
    assert!(shown.contains(&format!("가족 {FAMILY} 키캡 1\u{FE0F}\u{20E3} 단축 \u{26A0}\u{FE0F} 끝")), "문단 이모지가 한 덩어리로: {shown}");
    assert!(shown.contains("하트 \u{2764}\u{FE0F} 가족"), "VS16: {shown}");
    assert!(shown.contains("제목 \u{26A0}\u{FE0F}"), "제목: {shown}");
    assert_eq!(shown.matches(FAMILY).count(), 3, "문단·표 칸·알림, 중복 없음: {shown}");
    assert!(!shown.contains(":warning:"), "단축 이름은 이모지로: {shown}");
    let (_, plain_height) = show(&plain);
    assert!((height - plain_height).abs() < 8.0, "이모지 요소 때문에 줄·칸이 접히지 않는다: 이모지 {height} / 단일 이모지 {plain_height}");
}
