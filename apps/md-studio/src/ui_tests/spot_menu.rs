//! 본문 문맥 메뉴가 누른 자리에 맞는 묶음을 맨 위에 붙인다(src/editor_spot_menu.rs, 2026-11-12).
//! 실제 마우스 오른쪽 누르기로 연다: 글 영역 누르기는 캐럿을 그 자리로 옮기고(고른 글 안이면 선택 유지), 메뉴를 채울 때 그
//! 캐럿·선택으로 판정한다. 거터 메뉴의 「이 줄 복제·지우기·이 문제 교정」도 본다.

use std::collections::BTreeMap;

use super::*;
use gpui::{Modifiers, MouseButton, VisualTestContext};
use gpui_kit::base::input::{EditorRegion, GutterPart};

use crate::editor_spot_menu::{self as spot, groups_for, target_for_test};

const DOC: &str = "# 제목 하나\n\n- 항목 가\n- 항목 나\n\n| a | b |\n|---|---|\n| [칸](u.md) | 2 |\n\n![그림](없음.png) 그림 줄\n\n$x^2$ 수식 줄\n\n[링크](https://example.com/a) 링크 줄\n\n```json\n{\"a\": [1]}\n```\n\n끝 줄\n";

fn right_click(cx: &mut TestAppContext, h: &Harness, at: gpui::Point<gpui::Pixels>) {
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    vcx.run_until_parked();
    frame(cx, h);
    // 열린 메뉴를 닫는다(열어 둔 채면 다음 누르기를 메뉴 바깥 막이가 먹는다). 판정 사본은 그대로 남는다
    press(cx, h, "escape");
}

/// 그 글자 자리(바이트) 위를 오른쪽으로 누른다.
fn right_click_at(cx: &mut TestAppContext, h: &Harness, offset: usize) {
    let e = editor(cx);
    let (offset, next) = cx.read(|cx| {
        let t = e.read(cx).value().to_string();
        let mut o = offset.min(t.len());
        while !t.is_char_boundary(o) {
            o += 1;
        }
        (o, t[o..].chars().next().map_or(o, |c| o + c.len_utf8()))
    });
    let pt = cx.read(|cx| e.read(cx).range_to_bounds(&(offset..next))).expect("글자 자리").center();
    right_click(cx, h, pt);
}

fn groups(cx: &mut TestAppContext) -> Vec<&'static str> {
    cx.read(|cx| target_for_test(cx).map(|t| groups_for(&t)).unwrap_or_default())
}

/// 묶음 항목 이름(접근 키 표시 `(&X)`·`&`·흐림 표시 ` ~` 를 뗀다).
fn names(cx: &mut TestAppContext, group: &str) -> Vec<String> {
    popup_shape(cx, group)
        .iter()
        .map(|s| {
            let mut n = s.trim_end_matches(" ~").to_string();
            if let Some(i) = n.find("(&") {
                let end = n[i..].find(')').map_or(n.len(), |j| i + j + 1);
                n.replace_range(i..end, "");
            }
            n.replace('&', "").trim().to_string()
        })
        .collect()
}

fn selection(cx: &mut TestAppContext) -> std::ops::Range<usize> {
    let e = editor(cx);
    cx.read(|cx| e.read(cx).selected_range())
}

#[gpui::test]
fn body_groups_follow_the_clicked_place(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, DOC, 0..0);
    focus_editor(cx, &h);
    let at = |s: &str| DOC.find(s).unwrap_or_else(|| panic!("{s}"));
    for (needle, want) in [
        ("제목", vec![spot::HEADING_POPUP, spot::WORD_POPUP]),
        ("항목 나", vec![spot::LIST_POPUP, spot::WORD_POPUP]),
        ("칸", vec![spot::LINK_POPUP, spot::TABLE_POPUP]),
        ("그림", vec![spot::IMAGE_POPUP]),
        ("x^2", vec![]), // 수식 묶음은 없다(수식 편집 창 제거, 2026-11-12). 수식 위는 문단·낱말 묶음도 없다
        ("\"a\"", vec![spot::CODE_BLOCK_POPUP, spot::WORD_POPUP]), // 코드 블록 안: 문단 묶음 없음, 낱말은 있다
        ("끝 줄", vec![spot::PARAGRAPH_POPUP, spot::WORD_POPUP]),
    ] {
        let o = at(needle) + 1;
        right_click_at(cx, &h, o);
        let sel = selection(cx);
        assert!(sel.is_empty() && sel.start.abs_diff(o) <= 8,"{needle}: 누른 자리로 캐럿 {sel:?} (누른 곳 {o})");
        assert_eq!(groups(cx), want, "{needle}");
    }
    // 묶음 모양: 그 자리 개체 명령(누른 자리 상태로)
    right_click_at(cx, &h, at("항목 가") + 1);
    assert_eq!(names(cx, spot::LIST_POPUP), ["한 단계 안으로", "---", "번호 목록으로", "할 일 목록으로"], "지금 종류(글머리표)와 할 수 없는 「한 단계 밖으로」(맨 바깥 항목)는 숨김");
    right_click_at(cx, &h, at("칸"));
    assert_eq!(
        names(cx, spot::TABLE_POPUP),
        ["표 편집...", "---", "표 맞추기", "표 압축", "---", "행 아래에 넣기", "열 오른쪽에 넣기", "---", "표를 탭 구분 텍스트로 복사", "HTML 표로 바꾸기..."]
    );
    assert_eq!(names(cx, spot::LINK_POPUP), ["링크 따라가기", "링크 편집...", "---", "주소 복사", "링크 해제(텍스트만 남김)"]);
    right_click_at(cx, &h, at("제목"));
    assert_eq!(
        names(cx, spot::HEADING_POPUP),
        // 제목 1 이라 「제목 수준 올리기」는 나오지 않는다(해당 없는 항목은 숨긴다)
        ["제목 수준 내리기", "본문으로 바꾸기", "---", "이 절 선택", "이 절 접기", "이 절 복사", "---", "제목 번호 매기기..."]
    );
    assert_eq!(names(cx, spot::WORD_POPUP), ["이 단어 찾기", "같은 단어 모두 선택"]);
    // 메인 묶음에는 표 명령·새 문서로가 없다(누른 자리 묶음으로 옮김). 하위 메뉴도 없다(줄 ▸·선택 ▸ 를 풀어 놓음, 2026-11-13)
    let main = popup_shape(cx, crate::editor_menu::EDITOR_POPUP);
    let joined = main.join("|");
    assert!(!joined.contains("표 맞추기") && !joined.contains("새 문서로"), "{joined}");
    assert!(!main.iter().any(|l| l.starts_with('[')), "하위 메뉴 없음: {main:?}");
    for want in ["찾기", "줄 복제", "줄 지우기"] {
        assert!(main.iter().any(|l| l.starts_with(want)), "{want}: {main:?}");
    }
    // 문단 묶음(지금 종류 숨김이 없다 — 문단은 목록이 아니다)
    right_click_at(cx, &h, at("끝 줄") + 1);
    assert_eq!(
        names(cx, spot::PARAGRAPH_POPUP),
        ["제목 1로", "제목 2로", "제목 3으로", "---", "글머리 기호 목록으로", "번호 목록으로", "할 일 목록으로", "---", "인용으로", "코드 블록으로"]
    );
}

/// 2026-11-13: 문단·빈 줄·인용·할 일·낱말 묶음과 제목 줄 추가 항목이 누른 자리에 일한다.
#[gpui::test]
fn paragraph_quote_task_and_word_groups_edit_that_place(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let body = "# 제목 하나\n\n보통 문단 글\n\n> 인용 글\n\n- [ ] 할 일\n\n둘째 문단\n\n끝 글\n";
    set_text(cx, &h, body, 0..0);
    focus_editor(cx, &h);
    let at = |cx: &mut TestAppContext, s: &str| text(cx).find(s).unwrap_or_else(|| panic!("{s}"));
    // 보통 문단 → 제목 2
    let o = at(cx, "보통") + 1;
    right_click_at(cx, &h, o);
    assert_eq!(groups(cx), [spot::PARAGRAPH_POPUP, spot::WORD_POPUP]);
    run_command(cx, &h, "spot.heading_2");
    wait_until(cx, "제목 2로", |cx| text(cx).contains("\n## 보통 문단 글\n"));
    // 제목 줄 → 본문으로
    let o = at(cx, "## 보통") + 4;
    right_click_at(cx, &h, o);
    run_command(cx, &h, "spot.heading_to_body");
    wait_until(cx, "본문으로", |cx| text(cx).contains("\n\n보통 문단 글\n"));
    // 인용 풀기
    let o = at(cx, "인용 글") + 1;
    right_click_at(cx, &h, o);
    assert_eq!(groups(cx), [spot::QUOTE_POPUP, spot::WORD_POPUP]);
    assert_eq!(names(cx, spot::QUOTE_POPUP), ["인용 풀기"]);
    run_command(cx, &h, "spot.unquote");
    wait_until(cx, "인용 풀림", |cx| text(cx).contains("\n\n인용 글\n"));
    // 할 일: 지금 상태의 반대 하나만
    let o = at(cx, "할 일") + 1;
    right_click_at(cx, &h, o);
    assert_eq!(groups(cx), [spot::LIST_POPUP, spot::WORD_POPUP]);
    assert_eq!(names(cx, spot::LIST_POPUP)[..2], ["완료로 표시".to_string(), "---".to_string()]);
    run_command(cx, &h, "spot.task_check");
    wait_until(cx, "완료", |cx| text(cx).contains("- [x] 할 일"));
    let o = at(cx, "할 일") + 1;
    right_click_at(cx, &h, o);
    assert_eq!(names(cx, spot::LIST_POPUP).first().map(String::as_str), Some("미완료로 표시"));
    run_command(cx, &h, "spot.task_uncheck");
    wait_until(cx, "미완료", |cx| text(cx).contains("- [ ] 할 일"));
    // 코드 블록으로: 문단을 울타리로 감싼다
    let o = at(cx, "둘째") + 1;
    right_click_at(cx, &h, o);
    run_command(cx, &h, "spot.code_block");
    wait_until(cx, "코드 블록", |cx| text(cx).contains("\n```\n둘째 문단\n```\n"));
    // 낱말: 같은 단어 모두 선택(누른 낱말이 고른 글로) · 이 단어 찾기(찾기 줄을 그 낱말로)
    let o = at(cx, "끝 글") + "끝 ".len();
    right_click_at(cx, &h, o);
    assert_eq!(groups(cx), [spot::PARAGRAPH_POPUP, spot::WORD_POPUP]);
    run_command(cx, &h, "spot.select_word_all");
    frame(cx, &h);
    let sel = selection(cx);
    assert_eq!(&text(cx)[sel.clone()], "글", "{sel:?}");
    let e = editor(cx);
    cx.update(|cx| e.update(cx, |e, cx| e.set_selected_range(o..o, cx)));
    frame(cx, &h);
    let o = at(cx, "끝 글");
    right_click_at(cx, &h, o);
    run_command(cx, &h, "spot.find_word");
    frame(cx, &h);
    assert_eq!(cx.read(|cx| e.read(cx).search_session().query.to_string()), "끝");
}

/// 빈 줄: 넣기 묶음(삽입 메뉴의 명령 그대로).
#[gpui::test]
fn blank_lines_offer_insert_items(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let body = "첫 줄\n\n끝 줄\n";
    set_text(cx, &h, body, 0..0);
    focus_editor(cx, &h);
    // 빈 줄은 글자가 없다 — 둘째 줄 자리(첫 줄 바로 아래)를 누른다
    let e = editor(cx);
    let first = cx.read(|cx| e.read(cx).range_to_bounds(&(0.."첫".len()))).expect("첫 글자");
    let below = gpui::point(first.left() + gpui::px(2.), first.center().y + first.size.height);
    right_click(cx, &h, below);
    let sel = selection(cx);
    assert_eq!(sel, "첫 줄\n".len().."첫 줄\n".len(), "빈 줄에 캐럿");
    assert_eq!(groups(cx), [spot::BLANK_POPUP]);
    assert_eq!(names(cx, spot::BLANK_POPUP), ["표 삽입...", "그림 삽입...", "링크 삽입...", "다이어그램 삽입"]);
}

#[gpui::test]
fn clicked_place_commands_edit_that_place(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, DOC, 0..0);
    focus_editor(cx, &h);
    let at = |cx: &mut TestAppContext, s: &str| text(cx).find(s).unwrap_or_else(|| panic!("{s}"));
    // 목록 종류 바꾸기: 목록 하나(같은 단계 형제) 모두
    let o = at(cx, "항목 나");
    right_click_at(cx, &h, o);
    run_command(cx, &h, "spot.list_task");
    wait_until(cx, "할 일 목록", |cx| text(cx).contains("- [ ] 항목 가\n- [ ] 항목 나\n"));
    // 링크 풀기(텍스트만 남김)
    let o = at(cx, "[링크]") + 1;
    right_click_at(cx, &h, o);
    assert_eq!(groups(cx), [spot::LINK_POPUP], "링크 위");
    run_command(cx, &h, "spot.link_copy_url");
    frame(cx, &h);
    assert_eq!(cx.read(|cx| cx.read_from_clipboard().and_then(|c| c.text())).as_deref(), Some("https://example.com/a"));
    run_command(cx, &h, "spot.link_unwrap");
    wait_until(cx, "링크 풀림", |cx| text(cx).contains("\n링크 링크 줄\n"));
    // 제목 수준 내리기(그 절의 하위 제목도 함께)
    let o = at(cx, "제목 하나");
    right_click_at(cx, &h, o);
    run_command(cx, &h, "spot.heading_demote");
    wait_until(cx, "제목 내림", |cx| text(cx).starts_with("## 제목 하나\n"));
    // 코드 복사: 울타리 안 본문만
    let o = at(cx, "\"a\"");
    right_click_at(cx, &h, o);
    run_command(cx, &h, "spot.code_copy");
    frame(cx, &h);
    assert_eq!(cx.read(|cx| cx.read_from_clipboard().and_then(|c| c.text())).as_deref(), Some("{\"a\": [1]}"));
}

#[gpui::test]
fn selection_group_keeps_the_selection(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let s = DOC.find("항목 가").unwrap();
    set_text(cx, &h, DOC, s..s + "항목 가".len());
    focus_editor(cx, &h);
    right_click_at(cx, &h, s + 3);
    assert_eq!(selection(cx), s..s + "항목 가".len(), "고른 글 안 오른쪽 누르기는 선택을 그대로 둔다");
    assert_eq!(groups(cx), [spot::SELECTION_POPUP, spot::LIST_POPUP]);
    assert_eq!(
        names(cx, spot::SELECTION_POPUP),
        ["굵게", "기울임", "인라인 코드", "링크", "---", "선택한 텍스트를 새 문서로...", "---", "같은 단어 모두 선택", "선택한 줄마다 커서"]
    );
}

#[gpui::test]
fn plain_text_tabs_get_no_markdown_groups(cx: &mut TestAppContext) {
    let h = start(cx);
    let body = "# 제목 아님\n- 목록 아님\n| a | b |\n|---|---|\n";
    save_to(cx, &h, "글.txt", body);
    settle(cx, &h);
    let tab = active_tab(cx);
    assert!(cx.read(|cx| !tab.read(cx).is_markdown()));
    focus_editor(cx, &h);
    // 마크다운 묶음은 없고 낱말 묶음만(이 단어 찾기·같은 단어 모두 선택은 어느 탭에서나)
    for needle in ["제목", "목록"] {
        right_click_at(cx, &h, body.find(needle).unwrap() + 1);
        assert_eq!(groups(cx), [spot::WORD_POPUP], "{needle}");
    }
    right_click_at(cx, &h, body.find("| a").unwrap());
    assert!(groups(cx).iter().all(|g| *g == spot::WORD_POPUP), "{:?}", groups(cx));
    // 선택하면 선택 묶음은 붙지만 서식 항목은 숨는다(새 문서로만)
    let e = editor(cx);
    cx.update(|cx| e.update(cx, |e, cx| e.set_selected_range(2..15, cx)));
    frame(cx, &h);
    right_click_at(cx, &h, 5);
    assert_eq!(selection(cx), 2..15, "고른 글 안 오른쪽 누르기");
    assert_eq!(groups(cx), [spot::SELECTION_POPUP]);
    assert_eq!(names(cx, spot::SELECTION_POPUP), ["선택한 텍스트를 새 문서로...", "---", "같은 단어 모두 선택", "선택한 줄마다 커서"]);
}

#[gpui::test]
fn problem_lines_offer_a_fix_in_body_and_gutter(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    save_to(cx, &h, "문제.md", "# 제목\n\n끝 공백   \n\n다른 줄 공백 \n");
    settle(cx, &h);
    focus_editor(cx, &h);
    let e = editor(cx);
    let has_md009 = |cx: &mut TestAppContext| {
        cx.read(|cx| e.read(cx).diagnostics().is_some_and(|set| set.iter().any(|d| d.code.as_deref() == Some("MD009"))))
    };
    wait_until(cx, "MD009 진단", has_md009);
    // 본문: 그 줄을 누르면 문제 묶음, 교정은 그 줄만
    let o = text(cx).find("끝 공백").unwrap() + 1;
    right_click_at(cx, &h, o);
    assert!(groups(cx).contains(&spot::PROBLEM_POPUP), "{:?}", groups(cx));
    run_command(cx, &h, "spot.fix_problem");
    wait_until(cx, "그 줄만 교정", |cx| text(cx) == "# 제목\n\n끝 공백\n\n다른 줄 공백 \n");
    // 거터: 줄 번호 칸 메뉴에 「이 문제 교정」(그 줄에 문제가 있을 때만)
    wait_until(cx, "남은 MD009", has_md009);
    let gutter = |cx: &mut TestAppContext, line: usize| {
        let pt = cx.read(|cx| e.read(cx).region_point(EditorRegion::Gutter { line: Some(line), part: GutterPart::LineNumber })).expect("거터");
        right_click(cx, &h, pt);
    };
    gutter(cx, 0);
    assert!(!names(cx, crate::editor_region_menu::GUTTER_POPUP).iter().any(|n| n == "이 문제 수정"), "문제 없는 줄");
    gutter(cx, 4);
    let shape = names(cx, crate::editor_region_menu::GUTTER_POPUP);
    assert!(shape.iter().any(|n| n == "이 문제 수정"), "{shape:?}");
    run_command(cx, &h, "editor.gutter_fix_problem");
    wait_until(cx, "거터 교정", |cx| text(cx) == "# 제목\n\n끝 공백\n\n다른 줄 공백\n");
    // 거터: 이 줄 복제 · 이 줄 지우기
    gutter(cx, 2);
    run_command(cx, &h, "editor.gutter_duplicate_line");
    wait_until(cx, "줄 복제", |cx| text(cx) == "# 제목\n\n끝 공백\n끝 공백\n\n다른 줄 공백\n");
    gutter(cx, 0);
    run_command(cx, &h, "editor.gutter_delete_line");
    wait_until(cx, "줄 지우기", |cx| text(cx) == "\n끝 공백\n끝 공백\n\n다른 줄 공백\n");
}

/// 함께 붙을 수 있는 묶음끼리(선택+목록, 표+링크, 제목+문제 …) 접근 키가 겹치지 않는다(한국어·영어).
#[gpui::test]
fn access_keys_do_not_clash_across_groups_shown_together(cx: &mut TestAppContext) {
    let _h = start(cx);
    // 함께 붙을 수 있는 조합(groups_for 규칙): 낱말 묶음은 고른 글·링크·그림이 없을 때, 문단·빈 줄 묶음은 고른 글이 없을 때
    // (문단은 링크·그림도 없을 때). 공통 묶음(md_editor)은 그 안에서만 본다(누른 자리 묶음과는 예전부터 따로).
    let combos = {
        let mut v: Vec<Vec<&str>> = vec![vec![crate::editor_menu::EDITOR_POPUP]];
        let inline = [None, Some(spot::LINK_POPUP), Some(spot::IMAGE_POPUP)];
        for sel in [false, true] {
            for prob in [false, true] {
                for word in [false, true] {
                    if sel && word {
                        continue;
                    }
                    // 코드 블록: 선택·낱말·문제만 함께(+ JSON/XML 서식)
                    let mut code = vec![spot::CODE_BLOCK_POPUP, "md_editor/code"];
                    code.extend(sel.then_some(spot::SELECTION_POPUP));
                    code.extend(word.then_some(spot::WORD_POPUP));
                    code.extend(prob.then_some(spot::PROBLEM_POPUP));
                    v.push(code);
                    for il in inline.iter().filter(|i| !(sel || word) || i.is_none()) {
                        for table in [false, true] {
                            for line in [
                                None,
                                Some(spot::HEADING_POPUP),
                                Some(spot::LIST_POPUP),
                                Some(spot::QUOTE_POPUP),
                                Some(spot::PARAGRAPH_POPUP),
                                Some(spot::BLANK_POPUP),
                            ] {
                                if table && line.is_some() {
                                    continue;
                                }
                                if line == Some(spot::PARAGRAPH_POPUP) && (sel || il.is_some()) {
                                    continue;
                                }
                                if line == Some(spot::BLANK_POPUP) && (sel || word || il.is_some()) {
                                    continue;
                                }
                                let mut g: Vec<&str> = Vec::new();
                                g.extend(sel.then_some(spot::SELECTION_POPUP));
                                g.extend(*il);
                                g.extend(table.then_some(spot::TABLE_POPUP));
                                g.extend(line);
                                g.extend(word.then_some(spot::WORD_POPUP));
                                g.extend(prob.then_some(spot::PROBLEM_POPUP));
                                v.push(g);
                            }
                        }
                    }
                }
            }
        }
        v
    };
    let mut problems = Vec::new();
    for locale in ["ko", "en"] {
        lumi_i18n::set_thread_locale(Some(locale));
        let keys: BTreeMap<String, Vec<(String, Option<char>)>> = cx.read(|cx| {
            let reg = lumi_shell::ActionRegistry::global(cx);
            let tr = lumi_i18n::global();
            let mut m: BTreeMap<String, Vec<(String, Option<char>)>> = BTreeMap::new();
            for s in reg.specs() {
                for p in s.popup_placements() {
                    m.entry(p.path.clone()).or_default().push((s.id().to_string(), lumi_shell::ActionRegistry::access_key(&s.title_key(), tr).map(|c| c.to_ascii_uppercase())));
                }
            }
            m
        });
        for combo in &combos {
            let mut seen: BTreeMap<char, String> = BTreeMap::new();
            for g in combo {
                for (id, key) in keys.get(*g).into_iter().flatten() {
                    let Some(k) = key else {
                        problems.push(format!("{locale}: {id} 접근 키 없음"));
                        continue;
                    };
                    if let Some(prev) = seen.insert(*k, id.clone()) {
                        problems.push(format!("{locale}: {k} 겹침 — {prev} / {id} ({combo:?})"));
                    }
                }
            }
        }
    }
    lumi_i18n::set_thread_locale(None);
    problems.sort();
    problems.dedup();
    assert!(problems.is_empty(), "{problems:#?}");
}
