//! 스크립트 호스트 API(`scripts_host.rs`, docs/71 11절): 앱 구성 읽기 · 앱 명령 실행 · 상태 칸 · 알림 · 저장 이벤트.
//! 스크립트 기능의 진입점(메뉴·팔레트·도구 창)은 막혀 있어(`ext::SCRIPTS_ENABLED`) 실행 흐름을 바로 부른다.

use super::*;
use crate::ext::ext_prefs::update_ext;
use crate::ext::{scripts_host, scripts_ui};

fn write_script(root: &Path, id: &str, manifest: &str, main: &str) -> PathBuf {
    let dir = root.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("manifest.json"), manifest).unwrap();
    std::fs::write(dir.join("main.js"), main).unwrap();
    dir
}

fn checked(cx: &mut TestAppContext, id: &str) -> bool {
    cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get(id).unwrap().is_checked(cx))
}

fn idle(cx: &mut TestAppContext) -> bool {
    cx.read(|cx| !scripts_ui::running(cx) && scripts_host::queued_for_test(cx) == 0)
}

/// 스크립트가 앱 구성을 읽고(내주는 명령만 보인다) 명령 실행·상태 칸을 요청하면, 끝난 뒤 앱이 반영한다.
#[gpui::test]
fn script_reads_the_app_and_its_requests_are_applied(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(|cx| cx.set_global(scripts_host::ForceForTest));
    set_text(cx, &h, "본문\n", 0..0);
    let root = tempfile::tempdir().unwrap();
    let dir = write_script(
        root.path(),
        "host-demo",
        r#"{ "id": "host-demo", "name": "호스트 시험", "permissions": ["app.read", "app.commands", "ui.status"], "operations": [{ "name": "run" }] }"#,
        r#"sc.operation('run', async () => {
  const d = await sc.app.describe();
  const has = d.commands.some((c) => c.id === 'view.line_numbers');
  const blocked = d.commands.some((c) => c.id === 'app.quit' || c.id.startsWith('explorer.'));
  await sc.app.run('view.line_numbers');
  let denied = false;
  try { await sc.app.run('app.quit'); } catch (e) { denied = true; }
  await sc.status.set(`${d.app.name} api${d.app.api} ${has} ${blocked} ${denied}`, '시험 칸');
  await sc.notify('끝났습니다', 'success');
});"#,
    );
    let before = checked(cx, "view.line_numbers");
    cx.update_window(h.window, |_, window, cx| scripts_ui::run_for_test(&dir, "run", serde_json::json!({}), window, cx)).unwrap();
    wait_until(cx, "상태 칸", |cx| cx.read(|cx| !scripts_host::status_items(cx).is_empty()));
    let items = cx.read(scripts_host::status_items);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].0, "host-demo");
    assert_eq!(items[0].1, "MDStudio api1 true false true", "앱 이름·판 · 내주는 명령 있음 · 막은 명령 없음 · 막은 명령 실행 거절");
    assert!(items[0].2.contains("호스트 시험") && items[0].2.contains("시험 칸"), "{}", items[0].2);
    wait_until(cx, "명령 실행(줄 번호 표시 뒤집힘)", |cx| checked(cx, "view.line_numbers") != before);
    run_command(cx, &h, "view.line_numbers");
}

/// 권한 없는 스크립트는 앱 구성을 받지 못한다(사본 자체를 싣지 않는다).
#[gpui::test]
fn script_without_permission_gets_no_app_description(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(|cx| cx.set_global(scripts_host::ForceForTest));
    set_text(cx, &h, "본문\n", 0..0);
    let root = tempfile::tempdir().unwrap();
    let dir = write_script(
        root.path(),
        "host-none",
        r#"{ "id": "host-none", "permissions": ["text.read", "text.write"], "operations": [{ "name": "run" }] }"#,
        r#"sc.operation('run', async () => {
  let why = 'ok';
  try { await sc.app.describe(); } catch (e) { why = String(e.message).split(':')[0]; }
  await sc.invoke('text.insert', { text: why, at: { line: 1, column: 1 } });
});"#,
    );
    cx.update_window(h.window, |_, window, cx| scripts_ui::run_for_test(&dir, "run", serde_json::json!({}), window, cx)).unwrap();
    wait_until(cx, "거절", |cx| text(cx).starts_with("SC_E_DENIED"));
}

/// `document.saved` 에 묶은 동작: 사용자가 저장하면 허락한 스크립트가 조용히 돌고, 스크립트가 한 저장·자동 저장(막은 저장)은 다시
/// 부르지 않는다. 허락하지 않은 스크립트는 돌지 않는다.
#[gpui::test]
fn saved_event_runs_trusted_scripts_once(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(|cx| cx.set_global(scripts_host::ForceForTest));
    let root = tempfile::tempdir().unwrap();
    let manifest = |id: &str| {
        format!(
            r#"{{ "id": "{id}", "name": "저장 정리", "permissions": ["text.read", "text.write", "document.write", "ui.status"],
  "operations": [{{ "name": "tidy" }}], "events": [{{ "on": "document.saved", "run": "tidy" }}] }}"#
        )
    };
    // 줄 끝 공백을 지우고 저장한다(저장이 저장을 부르면 끝나지 않는다) + 몇 번째 실행인지 글에 남긴다
    let main = r#"sc.operation('tidy', async ({ event, doc, title }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const out = text.split('\n').map((l) => l.replace(/[ \t]+$/, '')).join('\n') + '<!-- ' + event + ' -->\n';
  const lines = text.split('\n');
  const end = { line: lines.length, column: [...lines[lines.length - 1]].length + 1 };
  await sc.invoke('text.replace', { doc, edits: [{ range: { start: { line: 1, column: 1 }, end }, text: out }] });
  await sc.invoke('document.save', { doc });
  await sc.status.set('정리함 ' + title);
});"#;
    let dir = write_script(root.path(), "save-tidy", &manifest("save-tidy"), main);
    write_script(root.path(), "save-untrusted", &manifest("save-untrusted"), main);
    let folder = root.path().display().to_string();
    let sha = md_studio_scripts::fingerprint(&dir).unwrap();
    cx.update(|cx| {
        update_ext(cx, move |e| {
            e.scripts.folder = folder.clone();
            md_studio_scripts::trust(&mut e.scripts.trusted, "save-tidy", &sha);
        })
    });
    // 파일로 연 문서를 고쳐 저장한다(사용자 저장)
    let path = save_to(cx, &h, "saved-event.md", "처음\n");
    set_text(cx, &h, "가  \n나\n", 0..0);
    run_command(cx, &h, "file.save");
    wait_until(cx, "저장 이벤트 실행", |cx| text(cx) == "가\n나\n<!-- document.saved -->\n" && idle(cx));
    settle(cx, &h);
    assert_eq!(text(cx), "가\n나\n<!-- document.saved -->\n", "허락한 스크립트 하나만, 한 번만");
    assert_eq!(std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n"), "가\n나\n<!-- document.saved -->\n", "스크립트가 저장했다");
    let log = cx.read(scripts_ui::log_for_test);
    assert_eq!(log.iter().filter(|l| l.contains("document.saved")).count(), 1, "이벤트 실행은 한 번: {log:?}");
    let items = cx.read(scripts_host::status_items);
    assert_eq!(items.iter().map(|i| i.0.as_str()).collect::<Vec<_>>(), ["save-tidy"]);
    assert!(items[0].1.starts_with("정리함 "), "{}", items[0].1);

    // 막은 저장(자동 저장·MCP 저장과 같은 길)은 스크립트를 부르지 않는다
    let tab = cx.read(|cx| crate::area::AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab())).expect("탭");
    set_text(cx, &h, "다  \n", 0..0);
    cx.update(|cx| {
        let opts = lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.document.options()).unwrap_or_default();
        scripts_host::suppress(cx, |cx| tab.update(cx, |t, cx| t.save(&opts, cx))).unwrap();
    });
    settle(cx, &h);
    assert!(idle(cx));
    assert_eq!(text(cx), "다  \n", "막은 저장에는 돌지 않는다");
}
