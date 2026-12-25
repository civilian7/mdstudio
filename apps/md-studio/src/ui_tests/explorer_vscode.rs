//! 탐색기가 VS Code 처럼 동작한다(공용 `lumi-file-explorer`): 열린 문서를 자동으로 찾아 펼쳐 고르고, 복사·붙여넣기·잘라내기가 명령으로
//! 되고, 열 수 없는 파일은 열지 않는다. 화면 그리기는 시험하지 않고 패널 상태와 디스크로 본다.

use super::*;

fn explorer(cx: &mut TestAppContext) -> Entity<crate::explorer::ExplorerPanel> {
    cx.read(|cx| cx.try_global::<crate::explorer::ExplorerHandle>().and_then(|e| e.0.upgrade())).expect("탐색기")
}

#[gpui::test]
fn active_document_is_revealed_and_files_copy_paste_by_command(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    std::fs::create_dir_all(w.join("docs/sub")).unwrap();
    std::fs::write(w.join("docs/sub/a.md"), "# a\n").unwrap();
    std::fs::write(w.join("docs/b.md"), "# b\n").unwrap();
    std::fs::write(w.join("docs/pic.png"), [1u8, 2, 3]).unwrap();
    cx.update(|cx| crate::explorer::add_folder(w.clone(), cx));
    settle(cx, &h);
    let ex = explorer(cx);
    // 문서를 열면 탐색기가 그 파일까지 펼쳐 고른다(VS Code 자동 찾기)
    let a = w.join("docs/sub/a.md");
    let area = area(cx);
    cx.update_window(h.window, |_, window, cx| area.update(cx, |a2, cx| a2.open_paths(vec![a.clone()], window, cx))).unwrap();
    wait_until(cx, "탐색기가 열린 문서를 고른다", |cx| cx.read(|cx| ex.read(cx).selected_paths() == [a.clone()]));
    assert!(cx.read(|cx| ex.read(cx).is_expanded(&w.join("docs/sub"))), "문서의 폴더가 펼쳐진다");
    // 복사 → 같은 폴더에 붙여넣기: `a (2).md`, 원본은 그대로
    run_command(cx, &h, "explorer.copy");
    run_command(cx, &h, "explorer.paste");
    wait_until(cx, "복사본", |_| w.join("docs/sub/a (2).md").is_file());
    assert!(a.is_file());
    // 잘라내기 → 다른 폴더에 붙여넣기: 옮겨지고 열린 탭 경로가 따라간다
    let docs = w.join("docs");
    cx.update(|cx| ex.update(cx, |p, cx| p.select_paths(vec![w.join("docs/sub/a (2).md")], cx)));
    run_command(cx, &h, "explorer.cut");
    cx.update(|cx| ex.update(cx, |p, cx| p.select_paths(vec![docs.clone()], cx)));
    run_command(cx, &h, "explorer.paste");
    wait_until(cx, "옮긴 파일", |_| w.join("docs/a (2).md").is_file() && !w.join("docs/sub/a (2).md").exists());
    // 붙여넣은 항목을 드러내는 지연(150ms)이 끝난 뒤
    cx.executor().advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    // 폴더 모두 접기: 뿌리는 펼친 채
    run_command(cx, &h, "explorer.collapse_all");
    settle(cx, &h);
    assert!(!cx.read(|cx| ex.read(cx).is_expanded(&docs)));
    assert!(cx.read(|cx| ex.read(cx).is_expanded(&w)));
    // 접기/펼치기 토글(머리 줄 단추): 접힌 상태에서 누르면 방금 접은 폴더가 되살아나고, 다시 누르면 접힌다
    assert!(!cx.read(|cx| ex.read(cx).any_expanded()));
    cx.update(|cx| ex.update(cx, |p, cx| p.toggle_collapse(cx)));
    settle(cx, &h);
    assert!(cx.read(|cx| ex.read(cx).any_expanded()), "접은 폴더를 되살린다");
    assert!(cx.read(|cx| ex.read(cx).is_expanded(&docs)));
    cx.update(|cx| ex.update(cx, |p, cx| p.toggle_collapse(cx)));
    settle(cx, &h);
    assert!(!cx.read(|cx| ex.read(cx).any_expanded()), "펼친 폴더가 있으면 모두 접는다");
    // 마크다운이 아닌 파일은 열지 않는다
    let before = cx.read(|cx| area.read(cx).tabs().len());
    cx.update(|cx| {
        use lumi_file_explorer::ExplorerHost as _;
        crate::explorer::MdExplorerHost.open(&w.join("docs/pic.png"), cx);
    });
    settle(cx, &h);
    assert_eq!(cx.read(|cx| area.read(cx).tabs().len()), before, "그림 파일은 탭으로 열지 않는다");
}

/// 탐색기 필터 칸에 글이 들어가고 목록이 걸러진다.
#[gpui::test]
fn explorer_filter_accepts_typing(cx: &mut TestAppContext) {
    use gpui::{Modifiers, VisualTestContext};
    let h = start(cx);
    let w = h.work();
    std::fs::create_dir_all(w.join("docs")).unwrap();
    std::fs::write(w.join("docs/alpha.md"), "# a\n").unwrap();
    std::fs::write(w.join("docs/beta.md"), "# b\n").unwrap();
    cx.update(|cx| crate::explorer::add_folder(w.clone(), cx));
    settle(cx, &h);
    frame(cx, &h);
    let ex = explorer(cx);
    let tb = VisualTestContext::from_window(h.window, cx).debug_bounds("files-toolbar").expect("탐색기 도구 줄");
    let at = gpui::point(tb.left() + gpui::px(50.), tb.center().y);
    VisualTestContext::from_window(h.window, cx).simulate_click(at, Modifiers::none());
    frame(cx, &h);
    cx.simulate_input(h.window, "alp");
    frame(cx, &h);
    cx.executor().advance_clock(std::time::Duration::from_millis(400));
    frame(cx, &h);
    assert_eq!(cx.read(|cx| ex.read(cx).filter_for_test()), "alp", "필터 칸에 입력된다");
}

/// 위로(`explorer.go_up`): 작업 영역 폴더가 부모로 바뀐다. 경로 막대는 없다.
#[gpui::test]
fn explorer_path_bar_goes_up(cx: &mut TestAppContext) {
    use gpui::VisualTestContext;
    let h = start(cx);
    let w = h.work();
    let sub = w.join("a/b");
    std::fs::create_dir_all(&sub).unwrap();
    cx.update(|cx| crate::explorer::add_folder(sub.clone(), cx));
    settle(cx, &h);
    frame(cx, &h);
    frame(cx, &h);
    let ex = explorer(cx);
    let roots = |cx: &mut TestAppContext| cx.read(|cx| ex.read(cx).roots());
    assert!(roots(cx).contains(&sub), "{:?}", roots(cx));
    // 경로 막대는 쓰지 않는다(2026-11-07) — 위로는 명령(Alt+↑·문맥 메뉴)으로
    assert!(VisualTestContext::from_window(h.window, cx).debug_bounds("md-files-up").is_none(), "탐색기 도구 줄에 경로 막대가 없다");
    run_command(cx, &h, "explorer.go_up");
    frame(cx, &h);
    assert!(roots(cx).contains(&w.join("a")) && !roots(cx).contains(&sub), "{:?}", roots(cx));
    // 명령으로 한 번 더
    run_command(cx, &h, "explorer.go_up");
    frame(cx, &h);
    assert!(roots(cx).contains(&w), "{:?}", roots(cx));
}

/// 드라이브 루트에서 위로 = 「내 컴퓨터」 구역(드라이브가 늘 보이는 구역으로 가서 그 머리 줄을 고른다). Windows 전용.
#[cfg(windows)]
#[gpui::test]
fn explorer_top_level_is_this_pc(cx: &mut TestAppContext) {
    let h = start(cx);
    let drive = h.work().ancestors().last().expect("드라이브 루트").to_path_buf();
    cx.update(|cx| crate::explorer::replace_root(None, drive.clone(), cx));
    settle(cx, &h);
    frame(cx, &h);
    let ex = explorer(cx);
    // 드라이브를 작업 영역에 고정했어도 내 컴퓨터 구역의 드라이브 목록은 그대로
    assert!(cx.read(|cx| ex.read(cx).drives().contains(&drive)));
    cx.update(|cx| ex.update(cx, |p, cx| p.set_section_open(lumi_file_explorer::Section::Computer, false, cx)));
    run_command(cx, &h, "explorer.go_up");
    frame(cx, &h);
    assert_eq!(cx.read(|cx| ex.read(cx).active_section()), Some(lumi_file_explorer::Section::Computer), "드라이브 위 = 내 컴퓨터 머리 줄");
    assert!(cx.read(|cx| ex.read(cx).section_open(lumi_file_explorer::Section::Computer)), "접혀 있던 내 컴퓨터를 펼친다");
    assert!(cx.read(|cx| ex.read(cx).roots().contains(&drive)), "작업 영역은 바꾸지 않는다");
    // 내 컴퓨터에서는 더 위가 없다
    let can_up = cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get("explorer.go_up").is_some_and(|s| s.is_enabled(cx)));
    assert!(!can_up);
    // 드라이브 단추·조각으로 드라이브를 고르면 내 컴퓨터 구역의 그 드라이브를 펼쳐 고른다(작업 영역은 그대로)
    cx.update(|cx| crate::explorer::reveal_folder(drive.clone(), cx));
    settle(cx, &h);
    assert_eq!(cx.read(|cx| ex.read(cx).selected_paths().to_vec()), vec![drive.clone()]);
    assert!(cx.read(|cx| ex.read(cx).is_expanded(&drive)));
}

/// 작업 영역 + 내 컴퓨터 두 구역: 폴더는 작업 영역에 고정되고, 구역 접힘이 설정에 남고, 차례를 옮기고, 닫아도 디스크는 그대로.
#[gpui::test]
fn explorer_sections_pin_order_and_close(cx: &mut TestAppContext) {
    use gpui::{Modifiers, VisualTestContext};
    use lumi_file_explorer::Section;
    let h = start(cx);
    let w = h.work();
    let (one, two) = (w.join("one"), w.join("two"));
    std::fs::create_dir_all(one.join("docs/sub")).unwrap();
    std::fs::write(one.join("docs/sub/a.md"), "# a\n").unwrap();
    std::fs::create_dir_all(&two).unwrap();
    cx.update(|cx| crate::explorer::add_folder(one.clone(), cx));
    cx.update(|cx| crate::explorer::add_folder(two.clone(), cx));
    settle(cx, &h);
    frame(cx, &h);
    let ex = explorer(cx);
    let roots = |cx: &mut TestAppContext| cx.read(|cx| ex.read(cx).roots());
    let pos = |r: &[std::path::PathBuf], p: &std::path::Path| r.iter().position(|x| x == p);
    assert!(cx.read(|cx| ex.read(cx).has_sections()), "MDStudio 는 구역 모드");
    let r = roots(cx);
    assert!(pos(&r, &one) < pos(&r, &two) && pos(&r, &two).is_some(), "더한 차례대로 작업 영역에: {r:?}");
    let drives = cx.read(|cx| ex.read(cx).drives().to_vec());
    assert!(!drives.is_empty() && !r.iter().any(|x| drives.contains(x)), "드라이브는 작업 영역 목록에 없다: {r:?}");
    for sel in ["files-section-workspace", "files-section-computer", "files-section-count", "files-section-add"] {
        assert!(VisualTestContext::from_window(h.window, cx).debug_bounds(sel).is_some(), "{sel}");
    }
    // 구역 머리 줄을 누르면 접히고 설정에 남는다
    let collapsed = |cx: &mut TestAppContext| cx.read(|cx| lumi_shell::app_prefs::<crate::prefs::Prefs>(cx).map(|p| p.workspace.collapsed_sections.clone()).unwrap_or_default());
    let at = VisualTestContext::from_window(h.window, cx).debug_bounds("files-section-computer").unwrap().center();
    VisualTestContext::from_window(h.window, cx).simulate_click(at, Modifiers::none());
    frame(cx, &h);
    assert_eq!(collapsed(cx), vec!["computer".to_string()]);
    assert!(!cx.read(|cx| ex.read(cx).section_open(Section::Computer)));
    let at = VisualTestContext::from_window(h.window, cx).debug_bounds("files-section-computer").unwrap().center();
    VisualTestContext::from_window(h.window, cx).simulate_click(at, Modifiers::none());
    frame(cx, &h);
    assert!(collapsed(cx).is_empty());
    // 위로 이동(문맥 메뉴 명령): two 를 one 앞으로
    cx.update(|cx| ex.update(cx, |p, cx| p.select_paths(vec![two.clone()], cx)));
    run_command(cx, &h, "explorer.move_root_up");
    settle(cx, &h);
    let r = roots(cx);
    assert!(pos(&r, &two) < pos(&r, &one), "{r:?}");
    let saved = cx.read(|cx| lumi_shell::app_prefs::<crate::prefs::Prefs>(cx).map(|p| p.files.roots.clone()).unwrap_or_default());
    assert!(saved.iter().position(|s| *s == two.display().to_string()) < saved.iter().position(|s| *s == one.display().to_string()), "차례가 저장된다: {saved:?}");
    // 작업 영역에서 닫기: 목록에서만 빠지고 디스크는 그대로
    run_command(cx, &h, "explorer.remove_root");
    settle(cx, &h);
    assert!(!roots(cx).contains(&two) && two.is_dir());
    // 폴더를 드러내 고른다(작업 영역은 그대로)
    let sub = one.join("docs/sub");
    cx.update(|cx| ex.update(cx, |p, cx| p.reveal(&sub, cx)));
    settle(cx, &h);
    frame(cx, &h);
    let before = roots(cx);
    cx.update(|cx| crate::explorer::reveal_folder(one.join("docs"), cx));
    settle(cx, &h);
    assert_eq!(cx.read(|cx| ex.read(cx).selected_paths().to_vec()), vec![one.join("docs")]);
    assert_eq!(roots(cx), before, "드러내기는 작업 영역을 바꾸지 않는다");
    // ↑ 은 작업 영역 폴더 안이면 부모를 고르고, 작업 영역 폴더면 그 부모로 바꾼다
    run_command(cx, &h, "explorer.go_up");
    settle(cx, &h);
    assert_eq!(cx.read(|cx| ex.read(cx).selected_paths().to_vec()), vec![one.clone()]);
    // 작업 영역에 추가(내 컴퓨터의 폴더를 고정)
    let docs = one.join("docs");
    cx.update(|cx| ex.update(cx, |p, cx| p.select_paths(vec![docs.clone()], cx)));
    run_command(cx, &h, "explorer.pin_folder");
    settle(cx, &h);
    assert!(roots(cx).contains(&docs));
}

/// 새 파일·새 폴더는 도구 줄에 단추가 없고(실수로 만들기 쉽다) 문맥 메뉴에만 있다. 공용 패널의 기본(단추 있음)은 그대로다.
#[gpui::test]
fn explorer_new_file_and_folder_are_context_menu_only(cx: &mut TestAppContext) {
    use gpui::VisualTestContext;
    let h = start(cx);
    frame(cx, &h);
    frame(cx, &h);
    let has = |cx: &mut TestAppContext, sel: &'static str| VisualTestContext::from_window(h.window, cx).debug_bounds(sel).is_some();
    assert!(has(cx, "files-toolbar"), "도구 줄은 있다");
    assert!(!has(cx, "files-new-file") && !has(cx, "files-new-folder"), "새 파일·새 폴더 단추는 도구 줄에 없다");
    let ids = cx.read(|cx| {
        let reg = lumi_shell::ActionRegistry::global(cx);
        ["explorer.new_file", "explorer.new_folder"].map(|id| reg.get(id).is_some_and(|s| !s.popup_placements().is_empty()))
    });
    assert_eq!(ids, [true, true], "문맥 메뉴에는 있다");
}