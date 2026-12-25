//! OS 탐색기에서 끌어다 놓은 파일: 문서가 이미 열려 있어도 영역 어디에 놓든 열린다(2026-11-07 사용자 보고 — 탭이 있을 때는
//! 그룹 그리기 경로가 놓기 처리기를 달지 않아 열리지 않았다).

use super::*;
use gpui::{ExternalPaths, FileDropEvent, InputEvent as _, point};

fn drop_files(cx: &mut TestAppContext, h: &Harness, files: Vec<std::path::PathBuf>) {
    // 편집기 본문 한가운데(실제로 놓는 자리)
    frame(cx, h);
    let e = editor(cx);
    let vp = cx.read(|cx| e.read(cx).text_geometry()).map(|g| g.viewport).expect("편집기 기하");
    let at = point(vp.origin.x + vp.size.width / 2., vp.origin.y + vp.size.height / 2.);
    cx.update_window(h.window, |_, window, cx| {
        window.draw(cx).clear(cx);
        window.dispatch_event(FileDropEvent::Entered { position: at, paths: ExternalPaths(files.into_iter().collect()) }.to_platform_input(), cx);
        window.dispatch_event(FileDropEvent::Submit { position: at }.to_platform_input(), cx);
    })
    .unwrap();
    cx.run_until_parked();
    settle(cx, h);
}

#[gpui::test]
fn dropped_markdown_opens_with_and_without_open_documents(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    let (a, b) = (w.join("drop-a.md"), w.join("drop-b.md"));
    std::fs::write(&a, "# a\n").unwrap();
    std::fs::write(&b, "# b\n").unwrap();
    let area = area(cx);
    let titles = |cx: &mut TestAppContext| cx.read(|cx| area.read(cx).tabs().iter().filter_map(|t| t.read(cx).path().map(|p| p.to_path_buf())).collect::<Vec<_>>());
    // 문서가 열려 있는 상태(새 문서 한 탭)에서 놓기
    drop_files(cx, &h, vec![a.clone()]);
    wait_until(cx, "놓은 문서가 열린다", |cx| cx.read(|cx| area.read(cx).tabs().iter().any(|t| t.read(cx).path().is_some_and(|p| p == a))));
    // 이미 연 문서가 있는 상태에서 또 놓기
    drop_files(cx, &h, vec![b.clone()]);
    wait_until(cx, "둘째 문서가 열린다", |cx| titles(cx).iter().any(|p| *p == b));
}

/// 앱 탐색기 패널에서 끌어다 본문에 놓아도 열린다(`DraggedFiles`).
#[gpui::test]
fn files_dragged_from_the_explorer_panel_open_when_dropped_on_the_editor(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    let a = w.join("panel-a.md");
    std::fs::write(&a, "# a\n").unwrap();
    cx.update(|cx| crate::explorer::add_folder(w.clone(), cx));
    settle(cx, &h);
    frame(cx, &h);
    let area = area(cx);
    let e = editor(cx);
    let vp = cx.read(|cx| e.read(cx).text_geometry()).map(|g| g.viewport).expect("편집기 기하");
    let at = point(vp.origin.x + vp.size.width / 2., vp.origin.y + vp.size.height / 2.);
    // 끌기 시작은 탐색기 패널 안 행에서 하므로, 시험은 놓기 처리기만 직접 부른다
    cx.update_window(h.window, |_, window, cx| {
        let _ = at;
        area.update(cx, |ar, cx| ar.drop_paths(&[a.clone()], window, cx));
    })
    .unwrap();
    wait_until(cx, "탐색기에서 놓은 문서가 열린다", |cx| cx.read(|cx| area.read(cx).tabs().iter().any(|t| t.read(cx).path().is_some_and(|p| p == a))));
}
