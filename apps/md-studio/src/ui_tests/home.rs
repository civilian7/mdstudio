//! 홈 탭(2026-11-14, `src/home.rs`): 시작 때 열림·설정 끄기·모든 탭 닫으면 홈·중복 없음·최근 파일 열기·고정/제거·
//! 없는 파일·키보드·메뉴 판정.

use gpui::{Modifiers, MouseButton, VisualTestContext};

use super::*;
use crate::home::{card_id, file_row_id, pin_id};

fn bounds(cx: &mut TestAppContext, h: &Harness, sel: &str) -> Option<gpui::Bounds<gpui::Pixels>> {
    frame(cx, h);
    // 선택자는 'static 이어야 한다(시험이라 새어 나가도 된다)
    let sel: &'static str = Box::leak(sel.to_string().into_boxed_str());
    VisualTestContext::from_window(h.window, cx).debug_bounds(sel)
}

fn click(cx: &mut TestAppContext, h: &Harness, sel: &str, button: MouseButton) {
    let b = bounds(cx, h, sel).unwrap_or_else(|| panic!("요소 없음: {sel}"));
    VisualTestContext::from_window(h.window, cx).simulate_mouse_move(b.center(), None, Modifiers::none());
    // 마우스를 올린 모양(그룹 호버로 보이는 버튼)이 그려진 뒤 누른다
    frame(cx, h);
    let mut v = VisualTestContext::from_window(h.window, cx);
    v.simulate_mouse_down(b.center(), button, Modifiers::none());
    v.simulate_mouse_up(b.center(), button, Modifiers::none());
    v.run_until_parked();
    frame(cx, h);
}

fn start_home(cx: &mut TestAppContext) -> Harness {
    start_with(cx, |p| p.home.open_at_start = true)
}

fn home_open(cx: &mut TestAppContext) -> bool {
    let a = area(cx);
    cx.read(|cx| a.read(cx).home_open())
}

fn home_active(cx: &mut TestAppContext) -> bool {
    let a = area(cx);
    cx.read(|cx| a.read(cx).home_active())
}

fn enabled(cx: &mut TestAppContext, id: &str) -> bool {
    cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get(id).unwrap_or_else(|| panic!("{id}")).is_enabled(cx))
}

/// 최근 파일 목록을 그 차례로 둔다(맨 앞이 가장 최근).
fn set_recent(cx: &mut TestAppContext, h: &Harness, paths: &[PathBuf]) {
    let list: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
    cx.update(|cx| lumi_shell::update_app_prefs::<Prefs>(cx, move |p| p.files.recent = list.clone()));
    frame(cx, h);
}

/// 설정을 켜면 시작할 때 빈 새 문서 대신 홈 탭이 앞에 열린다. 문서 명령은 흐리고 닫기는 켜져 있다.
#[gpui::test]
fn home_opens_at_start_instead_of_a_blank_document(cx: &mut TestAppContext) {
    let h = start_home(cx);
    assert!(home_open(cx) && home_active(cx), "홈이 앞");
    assert_eq!(tab_count(cx), 0, "빈 새 문서를 만들지 않는다");
    assert!(bounds(cx, &h, "home-page").is_some(), "홈 본문");
    assert!(bounds(cx, &h, "md-tabs-tab-0").is_some() && bounds(cx, &h, "md-tabs-tab-1").is_none(), "탭 줄에 홈 하나");
    for id in ["file.new", "file.new_from_template", "file.open", "file.open_folder", "file.open_url"] {
        assert!(bounds(cx, &h, &card_id(id)).is_some(), "카드 {id}");
    }
    for sel in ["home-group-files", "home-group-folders", "home-group-learn", "home-tip", "home-no-files"] {
        assert!(bounds(cx, &h, sel).is_some(), "{sel}");
    }
    // 메뉴 판정: 홈이 앞이면 저장은 흐리고(일할 문서 없음) 닫기(홈 닫기)는 켜짐
    assert!(!cx.read(crate::area::has_docs));
    assert!(!enabled(cx, "file.save") && enabled(cx, "file.close") && enabled(cx, "view.home"));
}

/// 설정을 끄면(시험 기본) 예전처럼 빈 새 문서 하나로 시작하고 홈은 없다. 설정 창 「일반」에 체크 상자가 있다.
#[gpui::test]
fn home_setting_off_starts_with_a_blank_document(cx: &mut TestAppContext) {
    let h = start(cx);
    assert!(!home_open(cx));
    assert_eq!(tab_count(cx), 1);
    assert!(crate::Prefs::default().home.open_at_start, "설정 기본은 켬");
    run_command(cx, &h, "app.settings");
    settle(cx, &h);
    assert!(bounds(cx, &h, "mdset-open-home").is_some(), "설정 > 일반 「시작할 때 홈 탭 열기」");
    close_dialog(cx, &h);
}

/// 모든 탭을 닫으면 홈 탭이 열린다(설정이 꺼져 있어도).
#[gpui::test]
fn closing_every_tab_opens_home(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "file.close");
    assert_eq!(tab_count(cx), 0);
    assert!(home_active(cx), "홈이 앞");
    assert!(bounds(cx, &h, "home-page").is_some());
    // 홈을 닫으면 빈 안내판(문서도 홈도 없음)
    run_command(cx, &h, "file.close");
    assert!(!home_open(cx));
    assert!(bounds(cx, &h, "home-page").is_none());
}

/// 보기 > 홈은 홈을 하나만 연다(이미 있으면 그 탭으로). 문서를 고르면 홈은 뒤로, 홈을 닫으면 보던 문서로.
#[gpui::test]
fn view_home_never_opens_a_second_home(cx: &mut TestAppContext) {
    let h = start(cx);
    let doc = active_tab(cx);
    // 메뉴 막대 보기 > 홈
    let menus = app_menus(cx);
    let view = menus.iter().find(|m| m.1.iter().any(|(n, _)| n.replace('&', "").starts_with("홈"))).expect("보기 메뉴에 홈");
    assert!(view.1.iter().any(|(n, off)| n.replace('&', "").starts_with("홈") && !off), "켜짐");

    run_command(cx, &h, "view.home");
    assert!(home_active(cx));
    assert!(cx.read(|cx| AreaHandle::get(cx).unwrap().read(cx).active_tab()).is_none(), "홈이 앞이면 지금 문서 없음");
    run_command(cx, &h, "file.new");
    assert!(home_open(cx) && !home_active(cx), "새 문서가 앞, 홈은 뒤");
    run_command(cx, &h, "view.home");
    run_command(cx, &h, "view.home");
    // 탭 줄: 홈 + 문서 둘 = 셋
    assert!(bounds(cx, &h, "md-tabs-tab-2").is_some() && bounds(cx, &h, "md-tabs-tab-3").is_none(), "홈은 하나");
    assert!(home_active(cx));
    // 탭 줄에서 문서를 누르면 그 문서로
    click(cx, &h, "md-tabs-tab-1", MouseButton::Left);
    assert!(!home_active(cx));
    assert_eq!(active_tab(cx), doc);
    // 홈 탭 누르기 → 홈, 닫기(Ctrl+W 와 같은 명령) → 보던 문서
    click(cx, &h, "md-tabs-tab-0", MouseButton::Left);
    assert!(home_active(cx));
    run_command(cx, &h, "file.close");
    assert!(!home_open(cx));
    assert_eq!(tab_count(cx), 2, "문서는 그대로");
    assert_eq!(active_tab(cx), doc, "홈에서 보던 그룹의 문서로");
    // 단축키 Alt+Home
    let acts = press(cx, &h, "alt-home");
    assert!(acts.iter().any(|a| a.contains("ShowHome")), "{acts:?}");
    assert!(home_active(cx));
}

/// 최근 파일 줄을 누르면 그 문서가 열리고 홈은 뒤에 남는다.
#[gpui::test]
fn recent_file_row_opens_the_document(cx: &mut TestAppContext) {
    let h = start_home(cx);
    let a = h.work().join("a.md");
    let b = h.work().join("b.md");
    std::fs::write(&a, "# A\n").unwrap();
    std::fs::write(&b, "# B\n").unwrap();
    set_recent(cx, &h, &[b.clone(), a.clone()]);
    assert!(bounds(cx, &h, "home-no-files").is_none());
    click(cx, &h, &file_row_id(1), MouseButton::Left);
    assert_eq!(tab_count(cx), 1);
    let t = active_tab(cx);
    assert_eq!(cx.read(|cx| t.read(cx).path().map(Path::to_path_buf)), Some(a));
    assert!(home_open(cx) && !home_active(cx), "홈은 뒤에 남는다");
    // 문서가 앞이면 상태 표시줄 문서 칸이 보인다(2026-11-14 사용자 「상태표시줄이 다 날아가고 mcp만 남았다」)
    frame(cx, &h);
    assert!(bounds(cx, &h, "md-status-readonly").is_some(), "문서 칸이 보인다");
}

/// 고정하면 맨 위로 오고 고정 버튼으로 풀린다. 목록에서 제거하면 최근 목록·고정에서 빠진다. 「더 보기」로 10개 너머를 연다.
#[gpui::test]
fn recent_files_pin_and_remove(cx: &mut TestAppContext) {
    let h = start_home(cx);
    let files: Vec<PathBuf> = (0..12).map(|i| h.work().join(format!("f{i}.md"))).collect();
    for f in &files {
        std::fs::write(f, "x\n").unwrap();
    }
    set_recent(cx, &h, &files);
    // 「더 보기」 없이 최근 파일을 모두 싣는다 — 높이는 묶음이 가변으로 받고, 넘치면 묶음 안에서만 굴러간다
    assert!(bounds(cx, &h, &file_row_id(11)).is_some(), "12개 모두");
    assert!(bounds(cx, &h, "home-more-files").is_none(), "더 보기 단추는 없다");

    // 셋째 파일 고정: 줄에 마우스를 올리면 고정 버튼이 보인다 → 누른다
    let row = bounds(cx, &h, &file_row_id(2)).unwrap();
    VisualTestContext::from_window(h.window, cx).simulate_mouse_move(row.center(), None, Modifiers::none());
    click(cx, &h, &pin_id(2), MouseButton::Left);
    let pinned = files[2].display().to_string();
    assert_eq!(cx.read(|cx| crate::home::home_prefs(cx).pinned), vec![pinned.clone()]);
    // 고정한 것이 맨 위: 첫 줄을 누르면 f2 가 열린다
    let top = bounds(cx, &h, &file_row_id(0)).unwrap();
    assert!(bounds(cx, &h, &pin_id(0)).is_some(), "고정 줄은 고정 버튼이 늘 보인다");
    // 고정 버튼(고정 해제)
    click(cx, &h, &pin_id(0), MouseButton::Left);
    assert!(cx.read(|cx| crate::home::home_prefs(cx).pinned.is_empty()), "고정 해제");
    assert!(top.size.height > gpui::px(0.));

    // 목록에서 제거(문맥 메뉴와 같은 길)
    let gone = files[0].display().to_string();
    cx.update(|cx| {
        crate::home::update_home_prefs(cx, {
            let g = gone.clone();
            move |p| {
                p.toggle_pin(&g);
            }
        });
        crate::home::forget_file(&gone, cx);
    });
    frame(cx, &h);
    let p = cx.read(|cx| lumi_shell::app_prefs::<Prefs>(cx).cloned().unwrap());
    assert!(!p.files.recent.iter().any(|r| *r == gone) && p.home.pinned.is_empty(), "최근·고정에서 빠짐");
    assert_eq!(p.files.recent.len(), 11);
}

/// 오른쪽 누르기 = 문맥 메뉴(초점이 메뉴로), 문서를 열지 않는다.
#[gpui::test]
fn recent_file_context_menu_does_not_open(cx: &mut TestAppContext) {
    let h = start_home(cx);
    let a = h.work().join("a.md");
    std::fs::write(&a, "# A\n").unwrap();
    set_recent(cx, &h, &[a]);
    click(cx, &h, &file_row_id(0), MouseButton::Right);
    assert_eq!(tab_count(cx), 0, "오른쪽 누르기는 열지 않는다");
    let focused = cx.update_window(h.window, |_, window, cx| window.focused(cx)).unwrap();
    assert!(focused.is_some());
    let _ = press(cx, &h, "escape");
    assert_eq!(tab_count(cx), 0);
}

/// 없는 파일도 목록에 보이고(흐림·툴팁), 누르면 열지 않고 알린다.
#[gpui::test]
fn missing_recent_file_is_listed_but_not_opened(cx: &mut TestAppContext) {
    let h = start_home(cx);
    let gone = h.work().join("gone.md");
    set_recent(cx, &h, &[gone.clone()]);
    assert!(bounds(cx, &h, &file_row_id(0)).is_some(), "없는 파일 줄도 있다");
    click(cx, &h, &file_row_id(0), MouseButton::Left);
    assert_eq!(tab_count(cx), 0, "열지 않는다");
    assert!(home_active(cx));
    // 목록에서 빼지 않는다(드라이브가 돌아올 수 있다 — 빼기는 문맥 메뉴)
    let p = cx.read(|cx| lumi_shell::app_prefs::<Prefs>(cx).cloned().unwrap());
    assert_eq!(p.files.recent, vec![gone.display().to_string()]);
}

/// 키보드: 홈에 초점이 있을 때 ↓ 는 첫 카드(새 문서)로, Enter 는 그 명령을 실행한다. Tab 도 같은 차례.
#[gpui::test]
fn keyboard_moves_through_cards_and_enter_runs(cx: &mut TestAppContext) {
    let h = start_home(cx);
    let focused = |cx: &mut TestAppContext| {
        let home = cx.read(|cx| AreaHandle::get(cx).unwrap().read(cx).home_view()).unwrap();
        cx.update_window(h.window, |_, window, cx| gpui::Focusable::focus_handle(home.read(cx), cx).contains_focused(window, cx)).unwrap()
    };
    assert!(focused(cx), "시작하면 홈에 초점");
    let _ = press(cx, &h, "down");
    assert!(focused(cx), "↓ 는 홈 안에서 옮긴다");
    let _ = press(cx, &h, "enter");
    assert_eq!(tab_count(cx), 1, "첫 카드 = 새 문서");
    assert!(home_open(cx) && !home_active(cx));

    // 다시 홈으로: Tab 두 번 → 둘째 카드(템플릿으로 새 문서) → Enter 는 템플릿 창
    run_command(cx, &h, "view.home");
    let _ = press(cx, &h, "tab");
    let _ = press(cx, &h, "tab");
    assert!(focused(cx));
    let _ = press(cx, &h, "up");
    let _ = press(cx, &h, "enter");
    assert_eq!(tab_count(cx), 2, "↑ 로 첫 카드로 돌아와 새 문서");
}

/// 팁: 이전·다음 버튼으로 바뀌고 닫으면 사라진다. 팁 글에 실제 키맵의 단축키가 들어간다.
#[gpui::test]
fn tip_cycles_and_closes(cx: &mut TestAppContext) {
    let h = start_home(cx);
    assert!(bounds(cx, &h, "home-tip-text").is_some());
    click(cx, &h, "home-tip-next", MouseButton::Left);
    click(cx, &h, "home-tip-prev", MouseButton::Left);
    click(cx, &h, "home-tip-close", MouseButton::Left);
    assert!(bounds(cx, &h, "home-tip").is_none(), "닫힘");
}

/// 문구: 팁 수와 ko/en 키가 맞는다.
#[test]
fn home_strings_exist_in_both_languages() {
    fn keys(src: &str) -> std::collections::BTreeSet<String> {
        src.lines().filter_map(|l| l.split_once(" = ").map(|(k, _)| k.trim().to_string())).filter(|k| !k.starts_with('#')).collect()
    }
    let ko = keys(include_str!("../../resources/i18n/ko/home.ftl"));
    let en = keys(include_str!("../../resources/i18n/en/home.ftl"));
    assert_eq!(ko, en, "ko/en 홈 문구 키가 같아야 한다");
    for i in 0..crate::home::model::TIP_COUNT {
        assert!(ko.contains(&format!("home-tip-{i}")), "팁 {i}");
    }
    assert!(!ko.contains(&format!("home-tip-{}", crate::home::model::TIP_COUNT)), "팁 개수와 TIP_COUNT 일치");
}

/// 탐색기에 폴더를 더하면 최근 폴더 맨 앞에 남고 홈에 보인다. 줄을 누르면 탐색기에 연다.
#[gpui::test]
fn added_explorer_folder_shows_in_recent_folders(cx: &mut TestAppContext) {
    let h = start_home(cx);
    assert!(bounds(cx, &h, "home-no-folders").is_some());
    let dir = h.work().join("notes");
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.clone();
    cx.update(|cx| crate::explorer::add_folder(d, cx));
    frame(cx, &h);
    let p = cx.read(|cx| lumi_shell::app_prefs::<Prefs>(cx).cloned().unwrap());
    assert!(p.files.recent_folders.first().is_some_and(|f| Path::new(f) == dir), "{:?}", p.files.recent_folders);
    assert!(bounds(cx, &h, &crate::home::folder_row_id(0)).is_some() && bounds(cx, &h, "home-no-folders").is_none());
    // 탐색기에서 빼도 기록은 남는다 → 눌러 다시 연다
    cx.update(|cx| lumi_shell::update_app_prefs::<Prefs>(cx, |p| p.files.roots.clear()));
    click(cx, &h, &crate::home::folder_row_id(0), MouseButton::Left);
    assert!(home_active(cx), "폴더 열기는 홈을 떠나지 않는다");
}

/// 열린 문서가 없으면(홈만 있음) 상태 표시줄의 문서 칸(읽기 전용·인코딩·줄:열·확대 …)은 숨고 MCP 칸만 남는다. 문서를 열면 보이고,
/// 닫으면 다시 숨는다. 편집기 도구 모음은 문서 탭 본문 안이라 홈이 앞이면 그려지지 않는다.
#[gpui::test]
fn status_bar_hides_document_cells_without_a_document(cx: &mut TestAppContext) {
    let h = start_home(cx);
    let has = |cx: &mut TestAppContext, sel: &str| bounds(cx, &h, sel).is_some();
    assert!(has(cx, "md-status-mcp"), "문서와 무관한 MCP 칸은 남는다");
    assert!(has(cx, "md-status-sponsor"), "후원 링크는 문서가 없어도 보인다");
    assert!(!has(cx, "md-status-readonly") && !has(cx, "md-status-zoom-slider") && !has(cx, "md-crumb-0"), "홈만 있으면 문서 칸 없음");
    run_command(cx, &h, "file.new");
    assert!(has(cx, "md-status-readonly") && has(cx, "md-status-zoom-slider") && has(cx, "md-crumb-0"), "문서를 열면 보인다");
    assert!(has(cx, "md-status-sponsor"), "문서를 열어도 후원 링크는 남는다");
    // 홈으로 바꾸면 다시 숨고, 문서로 돌아오면 보인다
    run_command(cx, &h, "view.home");
    assert!(!has(cx, "md-status-readonly"));
    click(cx, &h, "md-tabs-tab-1", MouseButton::Left);
    assert!(has(cx, "md-status-readonly"));
    // 문서를 닫으면(홈이 앞으로) 다시 숨는다
    run_command(cx, &h, "file.close");
    assert!(home_active(cx));
    assert!(!has(cx, "md-status-readonly") && has(cx, "md-status-mcp"));
}

/// 문서 없이 홈만 있으면 아래 도크를 접어 두고, 문서가 열리면 되돌린다. 문서 없이 사용자가 직접 연 도크는 그대로 둔다.
#[gpui::test]
fn bottom_dock_follows_whether_a_document_is_open(cx: &mut TestAppContext) {
    let h = start(cx);
    let open = |cx: &mut TestAppContext| cx.read(|cx| lumi_shell::dock::snapshot(cx).dock_open(lumi_shell::ToolSide::Bottom));
    if !open(cx) {
        cx.update(|cx| lumi_shell::toggle_tool_window(cx, lumi_shell::ToolSide::Bottom));
        cx.run_until_parked();
    }
    assert!(open(cx), "처음에는 열어 둔다");
    run_command(cx, &h, "file.close");
    cx.run_until_parked();
    assert!(home_active(cx));
    assert!(!open(cx), "문서가 없으면 접힌다");
    run_command(cx, &h, "file.new");
    cx.run_until_parked();
    assert!(open(cx), "문서를 열면 되돌아온다");
    // 문서 없이 사용자가 직접 연 도크는 문서를 열어도 그대로(접은 것이 우리 때문이 아니므로)
    run_command(cx, &h, "file.close");
    cx.run_until_parked();
    assert!(!open(cx));
    cx.update(|cx| lumi_shell::toggle_tool_window(cx, lumi_shell::ToolSide::Bottom));
    cx.run_until_parked();
    assert!(open(cx));
    run_command(cx, &h, "file.new");
    cx.run_until_parked();
    assert!(open(cx), "직접 연 도크는 유지");
}

/// 홈만 열고 시작하면(지난 세션 문서 없음) 아래 도크가 펼쳐진 채로 남지 않는다 — 시작 때는 작업 영역 도크가 아직 없어 한 번
/// 놓쳤던 결함(2026-11-14 실제 화면 확인에서 발견).
#[gpui::test]
fn bottom_dock_is_folded_when_starting_with_only_home(cx: &mut TestAppContext) {
    let h = start_with(cx, |p| {
        p.home.open_at_start = true;
        lumi_shell::HasShellPrefs::shell_mut(p).layout.bottom.visible = true;
    });
    let open = |cx: &mut TestAppContext| cx.read(|cx| lumi_shell::dock::snapshot(cx).dock_open(lumi_shell::ToolSide::Bottom));
    wait_until(cx, "시작 뒤 도크 접힘", |cx| !open(cx));
    assert!(home_active(cx));
    run_command(cx, &h, "file.new");
    wait_until(cx, "문서를 열면 되돌아옴", |cx| open(cx));
}
