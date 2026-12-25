//! 설명서 「따라하기」(docs/100): 쪽 ↔ 짝 시나리오 검사, 연습 파일 링크(`mdstudio-tutorial:`)·다시 받기 확인, 홈 탭 배우기 카드.
//!
//! 짝 검사: 따라하기 쪽(`NN-tut-*.md` — 04~09 와 45-tut-agents) 본문의 굵은 메뉴 경로(`**서식 > 표...**`)를 차례대로 뽑아 인벤토리로 명령 ID 로
//! 바꾸고, 짝 시나리오(`tests/scenarios/tut-NN-*.toml`)의 `command` 차례와 같은지 본다(ko·en 모두). 연습 파일 링크도 시나리오의
//! `tutorial` 단계와 같아야 한다. 쪽 글을 고치거나 메뉴가 바뀌면 이 시험이 시나리오(= 실제로 도는 단계)와 어긋난 곳을 알린다.

use std::collections::BTreeMap;

use gpui::{Modifiers, MouseButton, VisualTestContext};

use super::manual::inventory;
use super::manual_md as md;
use super::manual_text::{norm_path, path_refs};
use super::*;

use crate::ext::tutorials::is_tutorial_page;

/// 메뉴 경로(다듬은 꼴) → 명령 ID.
fn path_ids(locale: &str) -> BTreeMap<String, String> {
    inventory(locale).menus.into_iter().map(|m| (norm_path(&format!("{} > {}", m.menu, m.caption)), m.id)).collect()
}

/// 본문의 `mdstudio-tutorial:` 링크 (글자, 대상) 들, 차례대로.
fn scheme_links(text: &str) -> Vec<(String, String)> {
    let head = format!("]({}", crate::ext::tutorials::SCHEME);
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find(&head) {
        let label = rest[..i].rfind('[').map(|s| rest[s + 1..i].to_string()).unwrap_or_default();
        let after = &rest[i + head.len()..];
        let end = after.find(')').unwrap_or(after.len());
        out.push((label, after[..end].to_string()));
        rest = &after[end..];
    }
    out
}

/// 본문의 연습 파일 링크(`](mdstudio-tutorial:<편>)`) 이름들, 차례대로. [해 보기](`<편>/<k>`)는 뺀다.
fn tutorial_links(text: &str) -> Vec<String> {
    scheme_links(text).into_iter().map(|(_, t)| t).filter(|t| !t.contains('/')).collect()
}

/// [해 보기] 링크 글자(설명서 언어별).
fn try_label(lang: &str) -> &'static str {
    if lang == "en" { "Try it" } else { "해 보기" }
}

#[test]
fn tutorial_pages_follow_their_scenarios() {
    let scenarios = super::scenario::load_all();
    let mut bad = Vec::new();
    let mut checked = 0;
    for lang in ["ko", "en"] {
        let ids = path_ids(lang);
        let pages: Vec<(&str, &str)> = crate::ext::help::pages_for(lang).iter().copied().filter(|(n, _)| is_tutorial_page(n)).collect();
        assert!(pages.len() >= 3, "{lang}: 따라하기 쪽 {}개", pages.len());
        for (name, text) in pages {
            let prefix = format!("tut-{}-", &name[..2]);
            let pair: Vec<&super::scenario::Scenario> = scenarios.iter().filter(|s| s.name.starts_with(&prefix)).collect();
            let [sc] = pair.as_slice() else {
                bad.push(format!("{lang} {name}: 짝 시나리오 tests/scenarios/{prefix}*.toml 이 하나여야 한다 — {}개", pair.len()));
                continue;
            };
            let mut page_cmds = Vec::new();
            for r in path_refs(&[(name, md::lines(text))]) {
                match ids.get(&r.path) {
                    Some(id) => page_cmds.push(id.clone()),
                    None => bad.push(format!("{lang} {}: 메뉴에 없는 경로 **{}**", r.at, r.path)),
                }
            }
            let sc_cmds = sc.values_of("command");
            if page_cmds != sc_cmds {
                bad.push(format!("{lang} {name}: 쪽의 메뉴 경로 차례 {page_cmds:?} ≠ 시나리오 {} 의 command 차례 {sc_cmds:?}", sc.name));
            }
            let links = tutorial_links(text);
            let sc_tut = sc.values_of("tutorial");
            if links != sc_tut {
                bad.push(format!("{lang} {name}: 연습 파일 링크 {links:?} ≠ 시나리오 tutorial 단계 {sc_tut:?}"));
            }
            for l in &links {
                if crate::ext::tutorials::known(l).is_none() || format!("{l}.md") != name {
                    bad.push(format!("{lang} {name}: 연습 파일 링크 `{l}` 은(는) 이 쪽의 등록된 편이어야 한다"));
                }
            }
            checked += 1;
        }
    }
    // 시나리오 쪽에서도: tut-* 시나리오마다 쪽이 있다
    for sc in scenarios.iter().filter(|s| s.name.starts_with("tut-")) {
        let num = sc.name.get(4..6).unwrap_or("");
        if !crate::ext::help::pages_for("ko").iter().any(|(n, _)| n.starts_with(num) && is_tutorial_page(n)) {
            bad.push(format!("시나리오 {}: 짝 쪽(NN-tut-*.md)이 없다", sc.name));
        }
    }
    assert!(checked >= 6, "짝 검사 {checked}쪽");
    assert!(bad.is_empty(), "따라하기 쪽 ↔ 시나리오 어긋남 {}건:\n{}", bad.len(), bad.join("\n"));
}

/// [해 보기](`mdstudio-tutorial:<편>/<k>`): 메뉴 경로가 있는 단계 줄마다 끝에 하나, k = 그 쪽에서 그 경로의 차례(ko·en).
/// 메뉴 경로가 없는 줄(입력 단계 등)에는 없다. 앱이 링크를 푸는 길(`resolve_try` — 쪽 본문 → k번째 경로 → 명령)이 짝 검사와 같은
/// 명령을 내고, 그 명령은 [해 보기]로 실행할 수 있는 것(MCP 허용 목록 또는 `TRY_WRITERS`)이다. 앱의 경로 뽑기(`menu_paths`)는
/// 설명서 메뉴 경로 시험(`path_refs`)과 모든 쪽에서 같다.
#[test]
fn try_links_follow_the_menu_paths_of_each_page() {
    use crate::ext::tutorials::{menu_paths, resolve_try};
    let mut bad = Vec::new();
    let mut links = 0;
    for lang in ["ko", "en"] {
        let ids = path_ids(lang);
        for (name, text) in crate::ext::help::pages_for(lang).iter().copied() {
            // 앱의 경로 뽑기 = 설명서 시험의 경로 뽑기(모든 쪽)
            let app: Vec<String> = menu_paths(text).iter().map(|p| norm_path(p)).collect();
            let test: Vec<String> = path_refs(&[(name, md::lines(text))]).into_iter().map(|r| r.path).collect();
            if app != test {
                bad.push(format!("{lang} {name}: 앱 경로 뽑기 {app:?} ≠ 시험 {test:?}"));
            }
            let page = name.trim_end_matches(".md");
            let mut k = 0;
            for l in md::lines(text) {
                let paths = menu_paths(&l.raw).len();
                let tries: Vec<(String, String)> = scheme_links(&l.raw).into_iter().filter(|(_, t)| t.contains('/')).collect();
                if !is_tutorial_page(name) {
                    if !tries.is_empty() {
                        bad.push(format!("{lang} {name}:{} 따라하기 쪽이 아닌데 [해 보기]", l.no));
                    }
                    continue;
                }
                let want: Vec<(String, String)> = (0..paths).map(|i| (try_label(lang).to_string(), format!("{page}/{}", k + i + 1))).collect();
                if tries != want {
                    bad.push(format!("{lang} {name}:{} [해 보기] {tries:?} ≠ 기대 {want:?}", l.no));
                }
                k += paths;
            }
            if !is_tutorial_page(name) {
                continue;
            }
            for i in 1..=k {
                links += 1;
                let href = format!("{page}/{i}");
                match resolve_try(&href, crate::ext::help::pages_for(lang), |p| ids.get(&norm_path(p)).cloned()) {
                    Ok(step) => {
                        if Some(&step.id) != ids.get(&norm_path(&menu_paths(text)[i - 1])) {
                            bad.push(format!("{lang} {href}: 명령 {}", step.id));
                        }
                    }
                    Err(e) => bad.push(format!("{lang} {href}: 풀리지 않음 — {e}")),
                }
            }
            // 범위 밖 번호는 풀리지 않는다
            if resolve_try(&format!("{page}/{}", k + 1), crate::ext::help::pages_for(lang), |p| ids.get(&norm_path(p)).cloned()).is_ok() {
                bad.push(format!("{lang} {page}/{}: 범위 밖인데 풀림", k + 1));
            }
        }
    }
    assert!(links >= 26, "[해 보기] {links}개");
    assert!(bad.is_empty(), "[해 보기] 어긋남 {}건:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn pair_check_parsing() {
    assert!(is_tutorial_page("04-tut-first.md") && is_tutorial_page("09-tut-recover.md") && is_tutorial_page("45-tut-agents.md"));
    assert!(!is_tutorial_page("02-tutorials.md") && !is_tutorial_page("41-mcp.md") && !is_tutorial_page("03-layout.md") && !is_tutorial_page("4-tut-x.md") && !is_tutorial_page("x5-tut-x.md"));
    assert_eq!(tutorial_links("[연습 파일 열기](mdstudio-tutorial:05-tut-report) 와 [x](05-tut-report.md)"), vec!["05-tut-report".to_string()]);
    // [해 보기]는 연습 파일 링크로 세지 않고, 링크 글자는 메뉴 경로가 아니다
    let line = "2. **서식 > 표...** 를 클릭합니다. [해 보기](mdstudio-tutorial:05-tut-report/1)";
    assert!(tutorial_links(line).is_empty());
    assert_eq!(scheme_links(line), vec![("해 보기".to_string(), "05-tut-report/1".to_string())]);
    assert_eq!(path_refs(&[("x.md", md::lines(line))]).len(), 1);
    // 쪽 경로는 인벤토리로 명령 ID 가 된다
    let ids = path_ids("ko");
    assert_eq!(ids.get("서식 > 표").map(String::as_str), Some("insert.table"));
    assert_eq!(ids.get("파일 > 새 문서").map(String::as_str), Some("file.new"));
}

fn sel_bounds(cx: &mut TestAppContext, h: &Harness, sel: &str) -> Option<gpui::Bounds<gpui::Pixels>> {
    frame(cx, h);
    let sel: &'static str = Box::leak(sel.to_string().into_boxed_str());
    VisualTestContext::from_window(h.window, cx).debug_bounds(sel)
}

fn click_sel(cx: &mut TestAppContext, h: &Harness, sel: &str) {
    let b = sel_bounds(cx, h, sel).unwrap_or_else(|| panic!("요소 없음: {sel}"));
    VisualTestContext::from_window(h.window, cx).simulate_mouse_move(b.center(), None, Modifiers::none());
    frame(cx, h);
    let mut v = VisualTestContext::from_window(h.window, cx);
    v.simulate_mouse_down(b.center(), MouseButton::Left, Modifiers::none());
    v.simulate_mouse_up(b.center(), MouseButton::Left, Modifiers::none());
    v.run_until_parked();
    settle(cx, h);
}

fn follow(cx: &mut TestAppContext, h: &Harness, href: &str) -> bool {
    let routed = cx.update(|cx| lumi_shell::help_window::route_app_link(href, cx));
    settle(cx, h);
    routed
}

/// 설명서 링크 `mdstudio-tutorial:<편>` → 문서 폴더(시험은 작업 폴더) 아래 `MDStudio 따라하기\<편>\` 로 복사하고 첫 문서를 연다.
/// 등록되지 않은 이름(경로 꼴 포함)은 아무것도 하지 않는다. 이미 있으면 묻는다: [아니요] 그대로 열기, [예] 처음 상태로(사용자가 더한 파일은 둔다).
#[gpui::test]
fn tutorial_link_copies_practice_files_and_asks_before_copying_again(cx: &mut TestAppContext) {
    let h = start(cx);
    let root = h.work().join("MDStudio 따라하기");
    // 앱이 받는 스킴이 아니면 넘기지 않는다, 받는 스킴이라도 모르는 이름이면 아무것도 하지 않는다
    assert!(!follow(cx, &h, "https://example.com"));
    for bad in ["mdstudio-tutorial:../05-tut-report", "mdstudio-tutorial:C:\\Windows", "mdstudio-tutorial:04-tut-first"] {
        assert!(follow(cx, &h, bad), "{bad}: 스킴은 앱이 받는다");
        assert!(!root.exists(), "{bad}: 아무것도 만들지 않는다");
        assert!(!dialog_open(cx, &h));
    }
    assert_eq!(tab_count(cx), 1);
    assert!(follow(cx, &h, "mdstudio-tutorial:05-tut-report"));
    let doc = root.join("05-tut-report").join("주간 보고.md");
    assert!(doc.is_file() && root.join("05-tut-report/img/chart.png").is_file(), "연습 파일 복사");
    assert_eq!(tab_count(cx), 2);
    assert!(tab_title(cx).contains("주간 보고.md"), "{}", tab_title(cx));
    let original = std::fs::read_to_string(&doc).unwrap();
    // 고친 뒤 다시 누르면 묻는다 — [아니요]는 고친 그대로
    std::fs::write(&doc, "고친 글\n").unwrap();
    std::fs::write(root.join("05-tut-report/내 메모.md"), "메모\n").unwrap();
    follow(cx, &h, "mdstudio-tutorial:05-tut-report");
    assert!(dialog_open(cx, &h), "다시 받을지 묻는다");
    click_sel(cx, &h, "msgbox-no");
    assert!(!dialog_open(cx, &h));
    assert_eq!(std::fs::read_to_string(&doc).unwrap(), "고친 글\n");
    // [예]는 처음 상태로(묶음에 든 파일만 덮는다)
    follow(cx, &h, "mdstudio-tutorial:05-tut-report");
    assert!(dialog_open(cx, &h));
    click_sel(cx, &h, "msgbox-yes");
    assert_eq!(std::fs::read_to_string(&doc).unwrap(), original);
    assert!(root.join("05-tut-report/내 메모.md").is_file(), "사용자가 더한 파일은 둔다");
}

/// 홈 탭 배우기의 「따라하기」 카드는 설명서를 「따라하기」 안내 쪽으로 연다.
#[gpui::test]
fn home_tutorials_card_opens_the_tutorials_page(cx: &mut TestAppContext) {
    let h = start_with(cx, |p| p.home.open_at_start = true);
    let sel = crate::home::learn_id("tutorials").to_string();
    assert!(sel_bounds(cx, &h, &sel).is_some(), "배우기 카드 {sel}");
    click_sel(cx, &h, &sel);
    let want = crate::ext::help::page_of_link(crate::ext::help::TUTORIALS_PAGE);
    assert!(want.is_some(), "안내 쪽 {}", crate::ext::help::TUTORIALS_PAGE);
    assert_eq!(cx.read(crate::ext::help::open_page_for_test), want);
    cx.update(crate::ext::help::close_for_test);
    settle(cx, &h);
}

fn notes(cx: &mut TestAppContext, h: &Harness) -> usize {
    cx.update_window(h.window, |_, window, cx| gpui_kit::component::WindowExt::notifications(window, cx).len()).unwrap()
}

/// [해 보기] `mdstudio-tutorial:<편>/<k>` → 그 쪽 k번째 메뉴 경로의 명령을 실행하고 메뉴 경로를 알린다(F1 창 링크와 같은 길).
/// 05/1 서식 > 표... → 표 삽입 창, 05/4 파일 > 저장 → 연습 폴더 문서라도 한 번 묻고 저장, 04/2 파일 > 새 문서 → 새 탭,
/// 04/5 파일 > 저장(경로 없는 새 문서) → 저장 창이 그 편의 연습 폴더에서 열린다.
#[gpui::test]
fn try_link_runs_the_menu_command_of_that_step(cx: &mut TestAppContext) {
    let h = start(cx);
    assert!(follow(cx, &h, "mdstudio-tutorial:05-tut-report"));
    let doc = h.work().join("MDStudio 따라하기").join("05-tut-report").join("주간 보고.md");
    assert!(tab_title(cx).contains("주간 보고.md"), "{}", tab_title(cx));
    let before = notes(cx, &h);
    assert!(follow(cx, &h, "mdstudio-tutorial:05-tut-report/1"));
    wait_until(cx, "표 삽입 창", |cx| dialog_open(cx, &h));
    assert!(sel_bounds(cx, &h, "md-tpick-3-3").is_some(), "표 삽입 창의 격자");
    assert!(notes(cx, &h) > before, "실행한 메뉴 경로를 알린다");
    close_dialog(cx, &h);
    // 파일 > 저장: 묻고 저장
    set_text(cx, &h, "고친 글\n", 0..0);
    assert!(tab_dirty(cx));
    follow(cx, &h, "mdstudio-tutorial:05-tut-report/4");
    assert!(dialog_open(cx, &h), "저장 전에 묻는다");
    click_sel(cx, &h, "msgbox-ok");
    wait_until(cx, "저장", |cx| !tab_dirty(cx));
    assert_eq!(std::fs::read_to_string(&doc).unwrap(), "고친 글\n");
    // 04 편: 새 문서 → 저장 창이 연습 폴더에서
    let n = tab_count(cx);
    follow(cx, &h, "mdstudio-tutorial:04-tut-first/1");
    assert_eq!(tab_count(cx), n + 1, "파일 > 새 문서");
    follow(cx, &h, "mdstudio-tutorial:04-tut-first/5");
    assert!(cx.did_prompt_for_new_path(), "경로 없는 새 문서는 저장 창");
    let want = h.work().join("MDStudio 따라하기").join("04-tut-first");
    let out = want.join("주간 보고.md");
    let seen = std::rc::Rc::new(std::cell::RefCell::new(None));
    let (s2, o2) = (seen.clone(), out.clone());
    cx.simulate_new_path_selection(move |dir| {
        *s2.borrow_mut() = Some(dir.to_path_buf());
        Some(o2)
    });
    wait_until(cx, "새 문서 저장", |_| out.is_file());
    assert_eq!(seen.borrow().as_deref(), Some(want.as_path()), "저장 창 시작 폴더");
}

/// 거절: 따라하기 쪽이 아닌 이름·없는 편·범위 밖 번호·번호 꼴이 아닌 글은 아무것도 하지 않는다. 파일을 쓰는 명령(저장·내보내기)은
/// 지금 문서가 연습 폴더 밖이면 실행하지 않고 알림만 — 쓰지 않는 명령(서식 > 표...)은 어디서나 실행한다.
#[gpui::test]
fn try_link_refuses_unknown_steps_and_writes_outside_the_practice_folder(cx: &mut TestAppContext) {
    let h = start(cx);
    let outside = save_to(cx, &h, "밖.md", "원래\n");
    let n = tab_count(cx);
    let before = notes(cx, &h);
    for bad in [
        "05-tut-report/0", "05-tut-report/5", "05-tut-report/01", "05-tut-report/1/2", "05-tut-report/x", "05-tut-report/", "05-tut-report/-1",
        "03-layout/1", "99-tut-x/1", "02-tutorials/1", "../05-tut-report/1", "05-TUT-REPORT/1", "C:\\05-tut-report/1",
    ] {
        assert!(follow(cx, &h, &format!("mdstudio-tutorial:{bad}")), "{bad}: 스킴은 앱이 받는다");
        assert!(!dialog_open(cx, &h), "{bad}: 창");
        assert_eq!(tab_count(cx), n, "{bad}: 탭");
        assert_eq!(notes(cx, &h), before, "{bad}: 알림");
    }
    assert!(!h.work().join("MDStudio 따라하기").exists(), "아무것도 만들지 않는다");
    // 연습 폴더 밖 문서: 저장·내보내기는 실행하지 않고 알림
    set_text(cx, &h, "고침\n", 0..0);
    follow(cx, &h, "mdstudio-tutorial:05-tut-report/4");
    assert!(!dialog_open(cx, &h), "저장을 묻지도 않는다");
    assert!(notes(cx, &h) > before, "연습 폴더 밖 알림");
    assert!(tab_dirty(cx));
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "원래\n");
    follow(cx, &h, "mdstudio-tutorial:06-tut-export/3");
    assert!(!dialog_open(cx, &h), "내보내기 창을 열지 않는다");
    follow(cx, &h, "mdstudio-tutorial:05-tut-report/2");
    assert!(!dialog_open(cx, &h), "그림 넣기(그림 파일을 연습 폴더 밖에 복사)도 하지 않는다");
    // 쓰지 않는 명령은 연습 폴더 밖에서도
    follow(cx, &h, "mdstudio-tutorial:05-tut-report/1");
    wait_until(cx, "표 삽입 창", |cx| dialog_open(cx, &h));
    close_dialog(cx, &h);
}

/// 창만 여는 [해 보기](`TRY_DIALOGS` — 07 파일 > 열기, 08 파일 > 템플릿으로 새 문서)는 그 편의 연습 파일을 받은 뒤에만 연다(전에는 알림만).
/// 07 은 열 `.md` 가 없어 [연습 파일 열기]가 복사만 하고 폴더를 알린다. 내 템플릿 폴더 안 문서의 저장(08/2)은 연습 폴더 안처럼 묻고 저장한다.
#[gpui::test]
fn try_link_opens_windows_after_the_practice_files_and_saves_my_template(cx: &mut TestAppContext) {
    let h = start(cx);
    let root = h.work().join("MDStudio 따라하기");
    // 07/1 파일 > 열기: 연습 파일을 받기 전에는 알림만
    let before = notes(cx, &h);
    follow(cx, &h, "mdstudio-tutorial:07-tut-import/1");
    assert!(!cx.did_prompt_for_paths(), "열기 창을 열지 않는다");
    assert!(notes(cx, &h) > before, "연습 파일을 먼저 받으라는 알림");
    // [연습 파일 열기]: 가져올 문서만 복사하고(열 .md 없음) 폴더를 알린다
    let (n, before) = (tab_count(cx), notes(cx, &h));
    follow(cx, &h, "mdstudio-tutorial:07-tut-import");
    let dir = root.join("07-tut-import");
    assert!(dir.join("받은 보고.hwpx").is_file() && dir.join("받은 보고.docx").is_file(), "연습 파일 복사");
    assert_eq!(tab_count(cx), n, "열 문서가 없다");
    assert!(notes(cx, &h) > before, "복사한 폴더를 알린다");
    // 이제 열기 창이 열린다(쓰는 일은 사용자가 창에서 고른 뒤 — 여기서는 취소)
    follow(cx, &h, "mdstudio-tutorial:07-tut-import/1");
    assert!(cx.did_prompt_for_paths(), "열기 창");
    cx.simulate_path_prompt_response(|_| None);
    settle(cx, &h);
    assert_eq!(tab_count(cx), n);
    // 08/1 템플릿 창: 08 연습 파일을 받기 전에는 열지 않는다
    follow(cx, &h, "mdstudio-tutorial:08-tut-template/1");
    assert!(!dialog_open(cx, &h), "템플릿 창을 열지 않는다");
    follow(cx, &h, "mdstudio-tutorial:08-tut-template");
    assert!(tab_title(cx).contains("주간 보고.md"), "{}", tab_title(cx));
    follow(cx, &h, "mdstudio-tutorial:08-tut-template/1");
    wait_until(cx, "템플릿 창", |cx| dialog_open(cx, &h));
    close_dialog(cx, &h);
    // 내 템플릿 폴더 안 문서: 저장(08/2)은 묻고 저장한다
    let tpl_dir = cx.read(|cx| crate::manage::template_manager::user_dir(md_studio_manage::templates::Kind::Document, cx)).expect("내 템플릿 폴더");
    std::fs::create_dir_all(&tpl_dir).unwrap();
    let tpl = tpl_dir.join("시험 템플릿.md");
    std::fs::write(&tpl, "# {{커서}}\n").unwrap();
    let a = area(cx);
    let p = tpl.clone();
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![p], window, cx))).unwrap();
    settle(cx, &h);
    assert!(tab_title(cx).contains("시험 템플릿.md"), "{}", tab_title(cx));
    set_text(cx, &h, "# 고친 템플릿\n", 0..0);
    follow(cx, &h, "mdstudio-tutorial:08-tut-template/2");
    assert!(dialog_open(cx, &h), "저장 전에 묻는다");
    click_sel(cx, &h, "msgbox-ok");
    wait_until(cx, "템플릿 저장", |cx| !tab_dirty(cx));
    assert_eq!(std::fs::read_to_string(&tpl).unwrap(), "# 고친 템플릿\n");
}
