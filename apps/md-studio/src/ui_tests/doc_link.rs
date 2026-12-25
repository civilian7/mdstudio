//! 탐색기 우클릭 「링크로 등록」(2026-11-09): 고른 마크다운 문서를 지금 문서의 앞맺음 `links:` 에 연결 문서로 더한다.

use super::*;

fn explorer(cx: &mut TestAppContext) -> Entity<crate::explorer::ExplorerPanel> {
    cx.read(|cx| cx.try_global::<crate::explorer::ExplorerHandle>().and_then(|e| e.0.upgrade())).expect("탐색기")
}

fn link_targets(cx: &mut TestAppContext) -> Vec<String> {
    md_studio_structure::frontmatter::front_links(&text(cx)).into_iter().map(|(_, t)| t).collect()
}

#[gpui::test]
fn explorer_menu_registers_selected_documents_as_links(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    std::fs::create_dir_all(w.join("sub")).unwrap();
    std::fs::write(w.join("a.md"), "# 현재\n").unwrap();
    std::fs::write(w.join("b.md"), "# b\n").unwrap();
    std::fs::write(w.join("sub/c d.md"), "# c\n").unwrap();
    std::fs::write(w.join("pic.png"), [1u8]).unwrap();
    cx.update(|cx| crate::explorer::add_folder(w.clone(), cx));
    settle(cx, &h);
    let ex = explorer(cx);
    let area = area(cx);
    let a = w.join("a.md");
    cx.update_window(h.window, |_, window, cx| area.update(cx, |ar, cx| ar.open_paths(vec![a.clone()], window, cx))).unwrap();
    wait_until(cx, "탐색기가 열린 문서를 고른다", |cx| cx.read(|cx| ex.read(cx).selected_paths() == [a.clone()]));
    let enabled = |cx: &mut TestAppContext| cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get("explorer.link_document").is_some_and(|s| s.is_enabled(cx)));
    let in_file_popup = cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get("explorer.link_document").is_some_and(|s| !s.popup_placements().is_empty()));
    assert!(in_file_popup, "탐색기 파일 문맥 메뉴에 있다");

    // 마크다운이 아닌 파일·폴더를 고르면 쓸 수 없다
    cx.update(|cx| ex.update(cx, |p, cx| p.select_paths(vec![w.join("pic.png")], cx)));
    assert!(!enabled(cx), "그림 파일은 연결로 등록하지 않는다");
    cx.update(|cx| ex.update(cx, |p, cx| p.select_paths(vec![w.join("sub")], cx)));
    assert!(!enabled(cx), "폴더도 아니다");

    // 한 문서를 등록하면 앞맺음이 생긴다
    cx.update(|cx| ex.update(cx, |p, cx| p.select_paths(vec![w.join("b.md")], cx)));
    assert!(enabled(cx));
    run_command(cx, &h, "explorer.link_document");
    assert_eq!(text(cx), "---\nlinks:\n  - b.md\n---\n# 현재\n");
    assert_eq!(link_targets(cx), ["b.md"]);
    // 같은 문서를 다시 등록해도 그대로(알림만)
    run_command(cx, &h, "explorer.link_document");
    assert_eq!(link_targets(cx), ["b.md"], "이미 있는 연결은 더하지 않는다");
    // 하위 폴더 문서: 상대 경로, 공백 이름 그대로
    cx.update(|cx| ex.update(cx, |p, cx| p.reveal(&w.join("sub/c d.md"), cx)));
    settle(cx, &h);
    cx.update(|cx| ex.update(cx, |p, cx| p.select_paths(vec![w.join("sub/c d.md")], cx)));
    run_command(cx, &h, "explorer.link_document");
    // 한 줄에 하나씩, 새 것은 맨 뒤(2026-11-12: 이름 내림차순 재정렬을 없앴다 — 끌어 바꾼 순서가 풀리지 않게)
    assert_eq!(link_targets(cx), ["b.md", "sub/c d.md"]);
    assert_eq!(text(cx), "---\nlinks:\n  - b.md\n  - sub/c d.md\n---\n# 현재\n");
    // 문서 자신은 연결하지 않는다
    cx.update(|cx| ex.update(cx, |p, cx| p.select_paths(vec![a.clone()], cx)));
    run_command(cx, &h, "explorer.link_document");
    assert_eq!(link_targets(cx), ["b.md", "sub/c d.md"]);
    // 되돌리기 한 걸음씩(등록 하나 = 편집 하나)
    run_command(cx, &h, "edit.undo");
    assert_eq!(link_targets(cx), ["b.md"]);
    run_command(cx, &h, "edit.undo");
    assert_eq!(text(cx), "# 현재\n");

    // 목차의 「연결된 문서」에 보인다
    cx.update(|cx| ex.update(cx, |p, cx| p.select_paths(vec![w.join("b.md")], cx)));
    run_command(cx, &h, "explorer.link_document");
    cx.update(|cx| lumi_shell::show_tool(cx, crate::outline::OUTLINE_TAB));
    let o = outline(cx);
    wait_until(cx, "연결된 문서 묶음", |cx| {
        frame(cx, &h);
        cx.read(|cx| o.read(cx).visible_titles().contains(&"@links".to_string()))
    });
}

#[gpui::test]
fn unsaved_document_cannot_get_links(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    std::fs::write(w.join("b.md"), "# b\n").unwrap();
    cx.update(|cx| crate::explorer::add_folder(w.clone(), cx));
    settle(cx, &h);
    set_text(cx, &h, "# 새 글\n", 0..0);
    let ex = explorer(cx);
    cx.update(|cx| ex.update(cx, |p, cx| p.select_paths(vec![w.join("b.md")], cx)));
    run_command(cx, &h, "explorer.link_document");
    assert_eq!(text(cx), "# 새 글\n", "저장하지 않은 문서는 상대 경로를 정할 수 없어 바꾸지 않는다");
}
