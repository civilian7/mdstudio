//! 플러그인 2~3단계(2026-11-14, docs/71 11.7절): `sc.storage` 왕복 · `document.opened`/`document.closed` 이벤트와 고리 방지 ·
//! 작업 폴더 파일 쓰기 · `.lumiplugin` 설치 확인(끌어 놓기 포함) · 매니저 그룹 차례·처음 접힘.

use super::*;
use crate::ext::ext_prefs::{ext, update_ext};
use gpui::{Modifiers, VisualTestContext};
use crate::ext::{plugin_package, scripts_host, scripts_ui};

fn idle(cx: &mut TestAppContext) -> bool {
    cx.read(|cx| !scripts_ui::running(cx) && scripts_host::queued_for_test(cx) == 0)
}

/// 내 플러그인 폴더(임시)에 파일 하나짜리 플러그인을 쓰고, 실행을 허락해 둔다.
fn trusted_plugin(cx: &mut TestAppContext, root: &Path, file: &str, src: &str) -> PathBuf {
    let path = root.join(file);
    std::fs::write(&path, src).unwrap();
    let m = md_studio_scripts::load_manifest(&path).unwrap();
    let sha = md_studio_scripts::fingerprint(&path).unwrap();
    let folder = root.display().to_string();
    cx.update(|cx| {
        update_ext(cx, move |e| {
            e.scripts.folder = folder.clone();
            md_studio_scripts::trust(&mut e.scripts.trusted, &m.id, &sha);
        })
    });
    path
}

/// `sc.storage`: 실행 사이에 값이 남는다(앱이 실행 전에 싣고, 성공한 실행 뒤에 쓴다). 실패한 실행의 변경은 버린다.
#[gpui::test]
fn storage_survives_between_runs_and_failed_runs_do_not_write(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "본문\n", 0..0);
    let root = tempfile::tempdir().unwrap();
    let src = "/**\n * @name 세기\n * @permissions text.read ui.status\n */\nsc.operation('run', async ({ fail }) => {\n  const n = (await sc.storage.get('count', 0)) + 1;\n  await sc.storage.set('count', n);\n  if (fail) throw new Error('일부러');\n  await sc.status.set('실행 ' + n);\n});\n";
    let path = trusted_plugin(cx, root.path(), "counter.js", src);
    let m = md_studio_scripts::load_manifest(&path).unwrap();
    assert!(m.permissions.iter().any(|p| p == "storage"), "sc.storage 를 쓰면 권한 배지용 범주가 붙는다: {:?}", m.permissions);
    assert!(cx.read(|_| scripts_ui::perm_badges(&m)).iter().any(|(t, _)| t == "설정 기억"));
    cx.update(|cx| cx.set_global(scripts_host::ForceForTest));
    for want in ["실행 1", "실행 2"] {
        cx.update_window(h.window, |_, window, cx| scripts_ui::run_for_test(&path, "run", serde_json::json!({}), window, cx)).unwrap();
        wait_until(cx, want, |cx| cx.read(|cx| scripts_host::status_items(cx).first().is_some_and(|i| i.1 == want)) && idle(cx));
    }
    let file = cx.read(scripts_ui::storage_dir).join("counter.json");
    let saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved["count"], serde_json::json!(2));
    // 실패한 실행: 고친 값(3)은 쓰지 않는다
    cx.update_window(h.window, |_, window, cx| scripts_ui::run_for_test(&path, "run", serde_json::json!({ "fail": true }), window, cx)).unwrap();
    wait_until(cx, "실패", |cx| idle(cx) && cx.read(|cx| scripts_ui::last_run("counter", cx)).is_some_and(|(ok, _)| !ok));
    let saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved["count"], serde_json::json!(2), "실패한 실행의 저장소 변경은 버린다");
}

/// `document.opened`·`document.closed`: 사용자가 파일을 열고 닫으면 허락한 스크립트가 한 번씩 돈다. 이벤트 스크립트가 연 파일·
/// 복원(막은 열기)은 다시 이벤트를 내지 않고, 이벤트 실행이 요청한 파일·탭 명령(열기·닫기·저장)은 건너뛴다.
#[gpui::test]
fn opened_and_closed_events_run_once_without_loops(cx: &mut TestAppContext) {
    let h = start(cx);
    let root = tempfile::tempdir().unwrap();
    let other = h.work().join("other.md");
    std::fs::write(&other, "다른 문서\n").unwrap();
    let other_js = serde_json::to_string(&other.display().to_string()).unwrap();
    // 열면: 그 문서 끝에 표식을 넣고, 다른 파일을 열고(이벤트를 다시 내면 안 된다), 탭 닫기 명령을 요청한다(건너뛰어야 한다)
    let open_src = format!(
        "/**\n * @name 열기 기록\n * @permissions text.read text.write document.read app.commands\n * @event document.opened\n */\nsc.operation('run', async ({{ event, doc, path }}) => {{\n  await sc.invoke('text.insert', {{ doc, text: '<!-- ' + event + ' -->', at: {{ line: 1, column: 1 }} }});\n  await sc.invoke('document.open', {{ path: {other_js} }});\n  try {{ await sc.app.run('file.close'); }} catch (e) {{}}\n}});\n"
    );
    trusted_plugin(cx, root.path(), "on-open.js", &open_src);
    let closed_log = h.work().join("closed.txt");
    let close_src = "/**\n * @name 닫기 기록\n * @permissions ui.status\n * @event document.closed\n */\nsc.operation('run', async ({ event, path, title }) => {\n  await sc.status.set(event + ' ' + title + ' ' + (path ? 'path' : 'none'));\n});\n";
    trusted_plugin(cx, root.path(), "on-close.js", close_src);
    cx.update(|cx| cx.set_global(scripts_host::ForceForTest));
    // 사용자가 연 파일: 이벤트 한 번
    let path = save_to(cx, &h, "opened.md", "본문\n");
    wait_until(cx, "열기 이벤트", |cx| text_of(cx, &path).is_some_and(|t| t.starts_with("<!-- document.opened -->")) && idle(cx));
    // 스크립트가 연 파일은 늦은 읽기일 수 있다
    wait_until(cx, "스크립트가 연 탭", |cx| text_of(cx, &other).is_some());
    settle(cx, &h);
    let log = cx.read(scripts_ui::log_for_test);
    assert_eq!(log.iter().filter(|l| l.contains("document.opened") && l.contains("열기 기록")).count(), 1, "스크립트가 연 다른 파일은 이벤트를 내지 않는다: {log:?}");
    assert!(text_of(cx, &other).is_some_and(|t| t == "다른 문서\n"), "스크립트가 연 파일은 탭으로 열리고 고치지 않았다: {:?} {log:?}", text_of(cx, &other));
    assert!(log.iter().any(|l| l.contains("file.close")), "이벤트 실행의 탭 명령은 건너뛰고 적는다: {log:?}");
    assert!(text_of(cx, &path).is_some(), "탭 닫기 요청은 하지 않았다");
    // 막은 열기(복원·MCP 와 같은 길)는 이벤트가 없다
    let quiet = h.work().join("quiet.md");
    std::fs::write(&quiet, "조용\n").unwrap();
    let a = area(cx);
    let q = quiet.clone();
    cx.update_window(h.window, |_, window, cx| scripts_host::suppress(cx, |cx| a.update(cx, |a, cx| a.open_paths(vec![q], window, cx)))).unwrap();
    settle(cx, &h);
    assert!(idle(cx) && text_of(cx, &quiet).is_some_and(|t| t == "조용\n"), "막은 열기에는 돌지 않는다");
    // 닫기: 지금 탭(quiet.md)을 닫으면 닫힘 이벤트 — 경로·제목이 온다
    run_command(cx, &h, "file.close");
    wait_until(cx, "닫힘 이벤트", |cx| cx.read(|cx| scripts_host::status_items(cx).iter().any(|i| i.1.starts_with("document.closed quiet"))) && idle(cx));
    assert!(cx.read(|cx| scripts_host::status_items(cx)).iter().any(|i| i.1.ends_with(" path")));
    let _ = closed_log;
}

/// 그 파일의 탭 글(없으면 `None`). 같은 파일이면 표기가 달라도 된다 — 스크립트가 연 파일은 실제 경로로 열린다
/// (`scripts_ui` 가 canonicalize — 맥 임시 폴더는 `/var/…` → `/private/var/…`).
fn text_of(cx: &mut TestAppContext, path: &Path) -> Option<String> {
    cx.read(|cx| {
        let a = crate::area::AreaHandle::get(cx)?;
        let t = a.read(cx).tabs().iter().find(|t| t.read(cx).path().is_some_and(|p| crate::bundle_save::same_file(p, path))).cloned()?;
        Some(t.read(cx).editor().read(cx).value().to_string())
    })
}

/// `workspace.write`: 탭으로 열리지 않은 파일은 디스크에, 열린 파일은 편집기에 넣고 저장한다. 읽기 권한만으로는 쓸 수 없다.
#[gpui::test]
fn workspace_writes_are_applied_after_the_run(cx: &mut TestAppContext) {
    let h = start(cx);
    let root = tempfile::tempdir().unwrap();
    let docs = h.work().join("docs");
    std::fs::create_dir_all(&docs).unwrap();
    std::fs::write(docs.join("a.md"), "# A\n").unwrap();
    std::fs::write(docs.join("b.md"), "# B\n").unwrap();
    // b.md 는 탭으로 열어 둔다(그 폴더가 뿌리가 된다)
    save_to(cx, &h, "docs/b.md", "# B\n");
    let src = "/**\n * @name 머리 달기\n * @permissions workspace.read workspace.write\n */\nsc.operation('run', async () => {\n  const { files } = await sc.workspace.files();\n  for (const f of files) {\n    const t = await sc.workspace.read(f.path);\n    await sc.workspace.write(f.path, t + '끝\\n');\n  }\n  return files.map((f) => f.rel);\n});\n";
    let path = trusted_plugin(cx, root.path(), "stamp.js", src);
    let m = md_studio_scripts::load_manifest(&path).unwrap();
    assert!(cx.read(|_| scripts_ui::perm_badges(&m)).iter().any(|(t, warn)| t == "작업 폴더 파일 수정" && matches!(warn, lumi_shell::chrome::Tone::Warning)));
    cx.update_window(h.window, |_, window, cx| scripts_ui::run_for_test(&path, "run", serde_json::json!({}), window, cx)).unwrap();
    wait_until(cx, "쓰기", |cx| idle(cx) && std::fs::read_to_string(docs.join("a.md")).is_ok_and(|t| t.ends_with("끝\n")));
    assert_eq!(std::fs::read_to_string(docs.join("a.md")).unwrap().replace("\r\n", "\n"), "# A\n끝\n");
    wait_until(cx, "열린 탭 저장", |_| std::fs::read_to_string(docs.join("b.md")).is_ok_and(|t| t.replace("\r\n", "\n") == "# B\n끝\n"));
    assert_eq!(text_of(cx, &docs.join("b.md")).as_deref(), Some("# B\n끝\n"), "열린 탭에는 편집으로 넣고 저장");
}

/// `.lumiplugin`: 내보낸 것을 [설치]하면 확인 상자(이름·판·할 수 있는 일)가 뜨고, Enter(기본 단추 = 설치)로 내 플러그인 폴더에 풀린다.
/// 실행 허락은 주지 않는다. 같은 id 를 다시 설치하면 판 견주기 문구. 문서 영역에 끌어 놓아도 탭이 아니라 확인 상자로 간다.
#[gpui::test]
fn package_install_confirms_and_never_trusts(cx: &mut TestAppContext) {
    let h = start(cx);
    let mine = tempfile::tempdir().unwrap();
    let folder = mine.path().display().to_string();
    cx.update(|cx| update_ext(cx, move |e| e.scripts.folder = folder.clone()));
    let src_dir = tempfile::tempdir().unwrap();
    let js = src_dir.path().join("share.js");
    std::fs::write(&js, "/**\n * @name 공유 도구\n * @version 1.1.0\n * @author 시험\n * @permissions text.read\n */\nsc.operation('run', async () => 1);\n").unwrap();
    let pkg_path = src_dir.path().join("share.lumiplugin");
    assert!(cx.update_window(h.window, |_, window, cx| plugin_package::export_to(&js, &pkg_path, window, cx)).unwrap());
    // 확인 사실: 지시문·할 수 있는 일, 위험하지 않아 기본 단추는 [설치]
    let pkg = md_studio_scripts::package::read(&pkg_path).unwrap();
    let f = cx.read(|_| plugin_package::facts(&pkg, mine.path(), &[]));
    assert!(f.instruction.contains("공유 도구") && f.instruction.contains("1.1.0"), "{}", f.instruction);
    assert!(f.content.contains("시험") && f.content.contains("읽기"), "{}", f.content);
    assert!(!f.risky && !f.replaces);
    // 끌어 놓기 → 탭이 아니라 확인 상자
    let tabs_before = cx.read(|cx| scripts_ui::doc_tabs(cx).len());
    let a = area(cx);
    let p = pkg_path.clone();
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.drop_paths(&[p], window, cx))).unwrap();
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "설치 확인 상자");
    assert_eq!(cx.read(|cx| scripts_ui::doc_tabs(cx).len()), tabs_before, "묶음은 문서로 열지 않는다");
    press(cx, &h, "enter");
    settle(cx, &h);
    let installed = mine.path().join("share.js");
    assert!(installed.is_file(), "설치됨");
    let m = md_studio_scripts::load_manifest(&installed).unwrap();
    let sha = md_studio_scripts::fingerprint(&installed).unwrap();
    assert_eq!(md_studio_scripts::trust_state(&cx.read(|cx| ext(cx).scripts.trusted.clone()), &m.id, &sha), md_studio_scripts::Trust::New, "실행 허락은 주지 않는다");
    // 같은 id 를 다시: 덮어쓰기 문구(같은 판)
    let f = cx.read(|_| plugin_package::facts(&pkg, mine.path(), &[]));
    assert!(f.replaces && f.content.contains("1.1.0"), "{}", f.content);
    // 깨진 묶음 → 오류 상자, 아무것도 풀지 않는다
    let bad = src_dir.path().join("bad.lumiplugin");
    std::fs::write(&bad, "not a zip").unwrap();
    cx.update_window(h.window, |_, window, cx| plugin_package::install_from(bad.clone(), window, cx)).unwrap();
    settle(cx, &h);
    assert!(dialog_open(cx, &h));
    close_dialog(cx, &h);
    assert_eq!(std::fs::read_dir(mine.path()).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "js")).count(), 1);
}

/// 매니저: 기본 그룹은 정해 둔 차례(「예제」는 맨 끝)이고 처음에는 접혀 있다(내 플러그인 그룹은 펼친 채). 찾으면 펼쳐 보인다.
/// 매니저를 열면 내 플러그인 폴더에 선언 파일 `_types/sc.d.ts` 가 생긴다.
#[gpui::test]
fn manager_orders_builtin_groups_and_starts_folded(cx: &mut TestAppContext) {
    use crate::ext::plugin_manager;
    let builtin = tempfile::tempdir().unwrap();
    for (file, group) in [("ex.js", "예제"), ("fmt.js", "정리·서식"), ("chk.js", "점검"), ("odd.js", "기타")] {
        std::fs::write(builtin.path().join(file), format!("/**\n * @name {file}\n * @group {group}\n */\nsc.operation('run', async () => 1);\n")).unwrap();
    }
    scripts_ui::set_builtin_folder_for_test(Some(builtin.path().to_path_buf()));
    let h = start(cx);
    let mine = tempfile::tempdir().unwrap();
    std::fs::write(mine.path().join("my.js"), "/**\n * @name 내 것\n * @group 내 도구\n */\nsc.operation('run', async () => 1);\n").unwrap();
    let folder = mine.path().display().to_string();
    cx.update(|cx| update_ext(cx, move |e| e.scripts.folder = folder.clone()));
    run_command(cx, &h, "tools.scripts");
    settle(cx, &h);
    let p = cx.read(plugin_manager::panel_for_test).expect("매니저");
    let groups = cx.read(|cx| p.read(cx).test_state(cx)).3;
    assert_eq!(groups, vec!["내 도구", "정리·서식", "점검", "기타", "예제"], "내 그룹 → 기본 그룹 차례 → 모르는 그룹 → 예제");
    let shown = cx.read(|cx| p.read(cx).shown_for_test(cx));
    let ids: Vec<String> = shown.iter().filter_map(|r| r.as_ref().err().map(|e| e.0.clone())).collect();
    assert_eq!(ids, vec!["my".to_string()], "기본 그룹은 처음에 접혀 있다: {shown:?}");
    cx.update_window(h.window, |_, window, cx| p.update(cx, |v, cx| v.search_for_test("chk", window, cx))).unwrap();
    let shown = cx.read(|cx| p.read(cx).shown_for_test(cx));
    assert!(shown.iter().any(|r| matches!(r, Err((id, ..)) if id == "chk")), "찾는 중에는 펼친다: {shown:?}");
    let dts = mine.path().join("_types").join("sc.d.ts");
    assert_eq!(std::fs::read_to_string(&dts).unwrap(), plugin_package::DTS);
    assert!(cx.read(|cx| scripts_ui::discover_all(cx)).iter().all(|e| !e.found.dir.starts_with(mine.path().join("_types"))), "_types 는 목록에 없다");
    scripts_ui::set_builtin_folder_for_test(None);
}

/// 매니저 [예제 문서](2026-11-14, docs/71 11.11절): 처음 누르면 사본을 설정 폴더에 풀고 탐색기에 더하고 README 를 연다 — 원본은 건드리지
/// 않는다. 고친 뒤 다시 누르면 덮어쓰지 않고 [다시 받기] 확인 상자: [아니요]는 그대로 열기, [예]는 처음 상태로 되돌린다.
#[gpui::test]
fn sample_documents_button_copies_opens_readme_and_asks_before_recopying(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "tools.scripts");
    settle(cx, &h);
    let dest = cx.read(|cx| crate::ext::ext_prefs::config_dir(cx).join("plugin-samples").join("ko"));
    assert!(!dest.exists());
    click_sel(cx, &h, "plugmgr-samples");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h), "처음에는 확인 없이 풀린다");
    assert!(dest.join("README.md").is_file() && dest.join("04-점검.md").is_file() && dest.join("images/ok.png").is_file(), "사본 폴더");
    let roots = cx.read(|cx| crate::explorer::state(cx).0);
    assert!(roots.iter().any(|r| Path::new(r) == dest), "탐색기 작업 영역에 사본 폴더: {roots:?}");
    let t = active_tab(cx);
    let open = cx.read(|cx| t.read(cx).user_path());
    assert_eq!(open.as_deref(), Some(dest.join("README.md").as_path()), "README 가 열린다");
    // 원본은 그대로 — 사본만 고친다
    std::fs::write(dest.join("01-정리-서식.md"), "내가 고쳤다\n").unwrap();
    std::fs::write(dest.join("mine.md"), "내 파일\n").unwrap();
    click_sel(cx, &h, "plugmgr-samples");
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "이미 있으면 다시 받기 확인 상자");
    assert_eq!(std::fs::read_to_string(dest.join("01-정리-서식.md")).unwrap(), "내가 고쳤다\n", "묻기 전에는 덮어쓰지 않는다");
    // [아니요]: 그대로 연다(고친 내용 유지)
    press(cx, &h, "n");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
    assert_eq!(std::fs::read_to_string(dest.join("01-정리-서식.md")).unwrap(), "내가 고쳤다\n");
    // [예]: 처음 상태로 다시 받는다(사용자가 더한 파일은 둔다)
    click_sel(cx, &h, "plugmgr-samples");
    settle(cx, &h);
    assert!(dialog_open(cx, &h));
    press(cx, &h, "y");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
    assert!(std::fs::read_to_string(dest.join("01-정리-서식.md")).unwrap().contains("4분기 서비스 운영 점검 보고"), "처음 상태로");
    assert_eq!(std::fs::read_to_string(dest.join("mine.md")).unwrap(), "내 파일\n");
}

fn click_sel(cx: &mut TestAppContext, h: &Harness, selector: &'static str) {
    frame(cx, h);
    let at = {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        vcx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} 이 보이지 않는다")).center()
    };
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_click(at, Modifiers::none());
    vcx.run_until_parked();
    frame(cx, h);
}

// ───────────── 결과 보이기(2026-11-14 — 「결과가 로그창에만 보이니 효용이 없다」) ─────────────

fn builtin(id: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/plugins").join(format!("{id}.js"))
}

fn run_builtin(cx: &mut TestAppContext, h: &Harness, id: &str, args: serde_json::Value) {
    cx.update(|cx| {
        if cx.has_global::<scripts_ui::LastToast>() {
            cx.remove_global::<scripts_ui::LastToast>();
        }
    });
    let path = builtin(id);
    cx.update_window(h.window, |_, window, cx| scripts_ui::run_for_test(&path, "run", args, window, cx)).unwrap();
    wait_until(cx, id, |cx| idle(cx) && cx.read(scripts_ui::last_toast).is_some());
    frame(cx, h);
}

/// 메시지 창에는 실행 기록 한 줄(끝 · 걸린 시간 · 요약)만 — 돌려준 값 JSON 을 통째로 찍지 않는다.
fn assert_log_has_no_json(cx: &mut TestAppContext, name: &str) {
    let log = cx.read(scripts_ui::log_for_test);
    assert!(log.iter().any(|l| l.starts_with("끝: ") && l.contains(name)), "끝 줄: {log:?}");
    assert!(!log.iter().any(|l| l.contains("{\"")), "JSON 덤프가 없다: {log:?}");
}

/// 고치는 플러그인: 문서에 바로 넣고 알림 「N곳을 고쳤습니다」, [되돌리기]로 원래대로. 바꿀 것이 없으면 「바꿀 곳이 없습니다」.
#[gpui::test]
fn fixing_plugin_shows_a_toast_and_undo_restores_the_document(cx: &mut TestAppContext) {
    let h = start(cx);
    let before = "이번Release는 GitHub저장소에\n";
    set_text(cx, &h, before, 0..0);
    run_builtin(cx, &h, "cjk-spacing", serde_json::json!({}));
    assert_eq!(text(cx), "이번 Release는 GitHub 저장소에\n");
    assert_eq!(cx.read(scripts_ui::last_toast).as_deref(), Some("한영 사이 띄어쓰기: 2곳을 수정했습니다"));
    assert_log_has_no_json(cx, "한영 사이 띄어쓰기");
    // [되돌리기]
    cx.update_window(h.window, |_, window, cx| scripts_ui::undo_last(window, cx)).unwrap();
    frame(cx, &h);
    assert_eq!(text(cx), before, "되돌리기로 원래 글");
    // 그 뒤 사용자가 고친 문서는 되돌리지 않는다
    run_builtin(cx, &h, "cjk-spacing", serde_json::json!({}));
    set_text(cx, &h, "내가 고침\n", 0..0);
    cx.update_window(h.window, |_, window, cx| scripts_ui::undo_last(window, cx)).unwrap();
    frame(cx, &h);
    assert_eq!(text(cx), "내가 고침\n");
    // 바꿀 것이 없다
    run_builtin(cx, &h, "tidy-whitespace", serde_json::json!({}));
    assert_eq!(cx.read(scripts_ui::last_toast).as_deref(), Some("공백 정리: 바꿀 곳이 없습니다"));
    // 매니저의 「최근 실행」에도 같은 요약
    assert!(cx.read(|cx| scripts_ui::last_run("cjk-spacing", cx)).is_some_and(|(ok, t)| ok && t.contains("2곳을 수정했습니다")));
}

/// 점검 플러그인: 「점검 결과」 탭에 플러그인 이름으로 묶이고, 줄을 누르면 그 줄로, 다시 실행하면 그 묶음만 바뀐다(없으면 사라진다).
#[gpui::test]
fn check_plugin_fills_the_findings_tab_and_rerun_replaces_its_group(cx: &mut TestAppContext) {
    use crate::ext::findings_panel;
    let h = start(cx);
    // 다른 플러그인의 묶음(다시 실행해도 남아야 한다)
    cx.update(|cx| {
        findings_panel::replace_group(
            findings_panel::Group {
                id: "other".into(),
                name: "다른 점검".into(),
                time: "00:00:00".into(),
                items: vec![findings_panel::Item {
                    severity: gpui_kit::component::highlighter::DiagnosticSeverity::Info,
                    message: "다른 것".into(),
                    path: None,
                    label: String::new(),
                    line: None,
                    column: None,
                    tab: None,
                }],
                dropped: 0,
            },
            cx,
        )
    });
    let body = "# 제목\n### 건너뜀\n\n본문 ![](a.png)\n";
    set_text(cx, &h, body, 0..0);
    run_builtin(cx, &h, "structure-check", serde_json::json!({}));
    assert_eq!(text(cx), body, "점검은 문서를 고치지 않는다");
    assert_eq!(cx.read(scripts_ui::last_toast).as_deref(), Some("문서 구조 점검: 문제 2개"));
    assert!(cx.read(|cx| lumi_shell::dock::is_shown(cx, findings_panel::TAB)), "점검 결과 탭이 앞으로");
    assert_log_has_no_json(cx, "문서 구조 점검");
    let groups = cx.read(findings_panel::groups);
    assert_eq!(groups.iter().map(|g| (g.name.as_str(), g.items.len())).collect::<Vec<_>>(), vec![("문서 구조 점검", 2), ("다른 점검", 1)], "새 묶음이 맨 위");
    let p = cx.read(findings_panel::panel_for_test).expect("점검 결과 창");
    let rows = cx.read(|cx| p.read(cx).rows_for_test(cx));
    assert_eq!(rows.len(), 5, "묶음 머리 2 + 항목 3: {rows:?}");
    assert_eq!(rows[0], None);
    assert!(rows[1].as_deref().is_some_and(|m| m.starts_with("제목 단계를 건너뜀")), "{rows:?}");
    // 누르기 = 그 줄·칸으로(캐럿은 맨 앞에 있었다)
    cx.update_window(h.window, |_, window, cx| p.update(cx, |p, cx| p.open_row(2, false, window, cx))).unwrap();
    frame(cx, &h);
    let e = editor(cx);
    let caret = cx.read(|cx| e.read(cx).cursor());
    assert_eq!(caret, body.find("![](a.png)").unwrap(), "4줄의 그림 자리로");
    // 고치고 다시 실행: 이 플러그인 묶음만 사라지고 다른 묶음은 그대로
    set_text(cx, &h, "# 제목\n\n## 둘\n", 0..0);
    run_builtin(cx, &h, "structure-check", serde_json::json!({}));
    assert_eq!(cx.read(scripts_ui::last_toast).as_deref(), Some("문서 구조 점검: 문제가 없습니다"));
    let groups = cx.read(findings_panel::groups);
    assert_eq!(groups.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), vec!["다른 점검"]);
}

/// 보고서 플러그인: 새 탭(저장하지 않은 문서, 제목 = 플러그인 이름 — 대상)으로 열고 알림 「결과를 새 탭으로 열었습니다」.
#[gpui::test]
fn report_plugin_opens_a_titled_new_tab(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 가나\n\n다라 마바\n", 0..0);
    let source = cx.read(|cx| scripts_ui::doc_tabs(cx).len());
    let doc_title = tab_title(cx);
    run_builtin(cx, &h, "doc-stats", serde_json::json!({}));
    assert_eq!(cx.read(|cx| scripts_ui::doc_tabs(cx).len()), source + 1, "새 탭 하나");
    assert_eq!(tab_title(cx), format!("문서 통계 — {doc_title}"));
    assert!(text(cx).starts_with("# 문서 통계"), "{}", text(cx));
    assert!(!tab_has_path(cx), "저장하지 않은 문서");
    assert_eq!(cx.read(scripts_ui::last_toast).as_deref(), Some("문서 통계: 결과를 새 탭으로 열었습니다"));
    assert_log_has_no_json(cx, "문서 통계");
}

fn tab_has_path(cx: &mut TestAppContext) -> bool {
    let t = active_tab(cx);
    cx.read(|cx| t.read(cx).path().is_some())
}

/// 「실행 중…」 알림은 짧은 실행에는 뜨지 않고, 끝난 뒤에는 남지 않는다(2026-11-14). [되돌리기]가 붙은 알림은 일반 알림보다 오래 뜬다.
#[gpui::test]
fn running_toast_does_not_linger_and_undo_toast_lasts_longer(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "이번Release는 GitHub저장소에\n", 0..0);
    run_builtin(cx, &h, "cjk-spacing", serde_json::json!({}));
    assert!(!cx.read(|cx| cx.has_global::<scripts_ui::RunningShown>()), "끝난 뒤 「실행 중…」 알림이 없다");
    assert!(scripts_ui::UNDO_TOAST_SECS > scripts_ui::TOAST_SECS, "[되돌리기] 알림은 일반 알림보다 오래");
    assert!(scripts_ui::RUNNING_TOAST_DELAY.as_millis() >= 300, "짧은 실행에는 띄우지 않는다");
}

/// 쓸 수 없는 상황(커서가 표 밖)은 실패가 아니라 사용 안내다: 최근 실행은 성공, 메시지 창에 오류 줄이 없다.
#[gpui::test]
fn unmet_precondition_is_guidance_not_failure(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "표가 없는 문서\n", 0..0);
    let path = builtin("table-align");
    cx.update_window(h.window, |_, window, cx| scripts_ui::run_for_test(&path, "run", serde_json::json!({}), window, cx)).unwrap();
    wait_until(cx, "table-align", |cx| idle(cx) && cx.read(|cx| scripts_ui::last_run("table-align", cx)).is_some());
    frame(cx, &h);
    assert!(cx.read(|cx| scripts_ui::last_run("table-align", cx)).is_some_and(|(ok, _)| ok), "오류가 아니다");
    let log = cx.read(scripts_ui::log_for_test);
    assert!(!log.iter().any(|l| l.contains("실패")), "메시지 창에 실패 줄이 없다: {log:?}");
    assert!(log.iter().any(|l| l.starts_with("끝: ")), "{log:?}");
    assert_eq!(text(cx), "표가 없는 문서\n");
}

/// 영어로 바꾸면 매니저의 찾기 칸 안내 글·기본 그룹 이름·기본 플러그인 이름이 영어가 된다(2026-11-14 — 예전에는 모두 한국어로 남았다).
/// 이름은 머리 주석 `@name:en`, 그룹은 `groups.txt` 둘째 칸, 안내 글은 `relocalize::track_placeholder`.
#[gpui::test]
fn plugin_manager_follows_the_ui_language(cx: &mut TestAppContext) {
    use crate::ext::plugin_manager;
    let h = start(cx);
    run_command(cx, &h, "tools.scripts");
    settle(cx, &h);
    let p = cx.read(plugin_manager::panel_for_test).expect("매니저");
    let has_hangul = |s: &str| s.chars().any(|c| ('가'..='힣').contains(&c));
    lumi_i18n::set_thread_locale(Some("ko"));
    cx.update(lumi_shell::relocalize::relocalize);
    let (ph_ko, groups_ko, names_ko) = cx.read(|cx| p.read(cx).labels_for_test(cx));
    lumi_i18n::set_thread_locale(Some("en"));
    cx.update(lumi_shell::relocalize::relocalize);
    frame(cx, &h);
    let (ph_en, groups_en, names_en) = cx.read(|cx| p.read(cx).labels_for_test(cx));
    lumi_i18n::set_thread_locale(None);
    cx.update(lumi_shell::relocalize::relocalize);
    assert!(has_hangul(&ph_ko) && !has_hangul(&ph_en), "찾기 칸 안내 글: {ph_ko} → {ph_en}");
    assert!(groups_ko.iter().any(|g| g == "정리·서식") && groups_en.iter().any(|g| g == "Tidy and Format"), "{groups_ko:?} → {groups_en:?}");
    assert!(groups_en.iter().all(|g| !has_hangul(g)), "기본 그룹 이름: {groups_en:?}");
    assert!(names_ko.iter().any(|n| n == "공백 정리") && names_en.iter().any(|n| n == "Tidy Whitespace"));
    assert_eq!(names_en.len(), names_ko.len());
    assert!(names_en.iter().all(|n| !has_hangul(n)), "기본 플러그인 이름: {names_en:?}");
}
