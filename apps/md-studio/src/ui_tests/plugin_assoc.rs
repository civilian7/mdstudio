//! `.lumiplugin` 파일 연결(2026-11-14, docs/71 11.9절): 설정 > 문서 > 파일 연결의 `.lumiplugin` 줄(메모리 레지스트리 — 실제
//! 레지스트리는 건드리지 않는다) · 시작 인자·둘째 실행으로 들어온 `.lumiplugin` 은 문서 탭이 아니라 설치 확인 상자로 · 확인 없이
//! 설치하지 않고 실행 허락도 주지 않는다.

use super::*;
use crate::ext::ext_prefs::{ext, update_ext};
use crate::ext::scripts_ui;

/// 파일 하나짜리 플러그인을 묶어 `.lumiplugin` 을 만든다.
fn make_package(dir: &Path) -> PathBuf {
    let js = dir.join("share.js");
    std::fs::write(&js, "/**\n * @name 공유 도구\n * @version 1.0.0\n * @permissions text.read\n */\nsc.operation('run', async () => 1);\n").unwrap();
    let pkg = dir.join("share.lumiplugin");
    md_studio_scripts::package::export(&js, &pkg).unwrap();
    std::fs::remove_file(&js).unwrap();
    pkg
}

fn package_tabs(cx: &mut TestAppContext) -> usize {
    cx.read(|cx| scripts_ui::doc_tabs(cx).iter().filter(|t| t.read(cx).user_path().is_some_and(|p| crate::ext::plugin_package::is_package(&p))).count())
}

/// 내 플러그인 폴더(임시)를 정하고, 확인 상자를 [취소](Esc)하면 아무것도 풀리지 않고 실행 허락도 없다.
fn cancel_leaves_nothing(cx: &mut TestAppContext, h: &Harness, mine: &Path) {
    close_dialog(cx, h);
    assert!(!dialog_open(cx, h));
    assert_eq!(std::fs::read_dir(mine).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "js")).count(), 0, "확인 없이 설치하지 않는다");
    assert!(cx.read(|cx| ext(cx).scripts.trusted.is_empty()), "실행 허락은 주지 않는다");
}

/// 탐색기에서 `.lumiplugin` 을 두 번 클릭해 앱이 뜬 경우(시작 인자): 평소처럼 시작하고(빈 새 문서) 설치 확인 상자가 뜬다. 묶음은 탭이 아니다.
#[gpui::test]
fn launch_argument_package_opens_install_confirm_not_a_tab(cx: &mut TestAppContext) {
    let src = tempfile::tempdir().unwrap();
    let pkg = make_package(src.path());
    let h = start_with_paths(cx, vec![pkg], |_| {});
    let mine = tempfile::tempdir().unwrap();
    let folder = mine.path().display().to_string();
    cx.update(|cx| update_ext(cx, move |e| e.scripts.folder = folder.clone()));
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "설치 확인 상자");
    assert_eq!(package_tabs(cx), 0, "묶음을 문서로 열지 않는다");
    assert_eq!(tab_count(cx), 1, "평소 시작과 같다(빈 새 문서 하나)");
    cancel_leaves_nothing(cx, &h, mine.path());
}

/// 앱이 떠 있을 때 두 번 클릭(둘째 실행이 첫째에게 경로를 넘김): 같은 확인 상자로, 탭은 늘지 않는다.
#[gpui::test]
fn second_instance_package_opens_install_confirm(cx: &mut TestAppContext) {
    let h = start(cx);
    let mine = tempfile::tempdir().unwrap();
    let folder = mine.path().display().to_string();
    cx.update(|cx| update_ext(cx, move |e| e.scripts.folder = folder.clone()));
    let src = tempfile::tempdir().unwrap();
    let pkg = make_package(src.path());
    let before = tab_count(cx);
    cx.update(|cx| crate::single_app::receive(vec![pkg], cx));
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "설치 확인 상자");
    assert_eq!(tab_count(cx), before, "문서 탭은 열리지 않는다");
    assert_eq!(package_tabs(cx), 0);
    cancel_leaves_nothing(cx, &h, mine.path());
}

/// 설정 > 문서 > 파일 연결: `.lumiplugin` 줄이 같은 표에 있고 [적용]이 같은 길로 등록·해제한다. 시작할 때 묻기 대상은 아니다.
/// 파일 연결은 패키지 밖(zip) 판에만 있다 — zip 판으로 돈다. Windows 기능이다(다른 OS 는 `c7::non_windows_has_no_file_association_ui`).
#[cfg(windows)]
#[gpui::test]
fn file_assoc_page_has_plugin_row(cx: &mut TestAppContext) {
    use md_studio_files::assoc::{self, Registry as _, Status};
    let _zip = crate::package::set_desktop_integration_for_test(true);
    let h = start(cx);
    let mem = Rc::new(assoc::MemoryRegistry::default());
    cx.update(|cx| cx.set_global(crate::file_assoc::AssocRegistry(mem.clone())));
    let row = assoc::GROUPS.iter().position(|g| g.id == assoc::PLUGIN_GROUP).expect(".lumiplugin 줄");
    assert!(cx.read(|_| lumi_i18n::t("mdassoc.group.lumiplugin")).contains(".lumiplugin"));
    run_command(cx, &h, "tools.file_assoc");
    settle(cx, &h);
    frame(cx, &h);
    let v = cx.read(|cx| cx.try_global::<crate::file_assoc::AssocHandle>().and_then(|d| d.0.upgrade())).expect("파일 연결 쪽");
    cx.update(|cx| {
        v.update(cx, |v, cx| {
            v.set_want(row, true);
            v.apply(cx);
        })
    });
    assert_eq!(cx.read(|cx| v.read(cx).status_for_test())[row], Status::On);
    assert!(mem.get(r"HKCU\Software\Classes\.lumiplugin\OpenWithProgids", Some("MDStudio.Plugin.1")).is_some(), "현재 사용자 레지스트리의 「연결 프로그램」 후보");
    let cmd = mem.get(r"HKCU\Software\Classes\MDStudio.Plugin.1\shell\open\command", None).unwrap();
    assert!(cmd.ends_with(" \"%1\"") && !cmd.contains("--"), "문서와 같은 여는 명령: {cmd}");
    assert!(cx.read(crate::file_assoc::pending).iter().all(|g| g.id != assoc::PLUGIN_GROUP), "시작할 때 묻기 대상 아님");
    cx.update(|cx| {
        v.update(cx, |v, cx| {
            v.set_want(row, false);
            v.apply(cx);
        })
    });
    assert_eq!(cx.read(|cx| v.read(cx).status_for_test())[row], Status::Off);
    assert!(mem.get(r"HKCU\Software\Classes\.lumiplugin\OpenWithProgids", Some("MDStudio.Plugin.1")).is_none());
    close_dialog(cx, &h);
}
