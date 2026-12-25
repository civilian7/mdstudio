//! 플러그인 템플릿·스니펫 기능(`template.*`·`snippet.insert`, 2026-11-20)을 실제 JS 플러그인으로 앱에서 돌린다: 앱이 싣는 자료(메뉴·MCP 와
//! 같은 폴더), 실행 뒤 새 탭·스니펫 반영과 `{{커서}}` 캐럿, 사용자 정보는 설정 > MCP 「AI 앱에 사용자 정보 제공」을 따른다.

use super::*;
use crate::ext::{scripts_host, scripts_ui};

fn write_plugin(root: &Path, id: &str, permissions: &str, main: &str) -> PathBuf {
    let dir = root.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("manifest.json"), format!(r#"{{ "id": "{id}", "name": "템플릿 시험", "permissions": {permissions}, "operations": [{{ "name": "run" }}] }}"#)).unwrap();
    std::fs::write(dir.join("main.js"), main).unwrap();
    dir
}

fn run(cx: &mut TestAppContext, h: &Harness, dir: &Path) {
    cx.update_window(h.window, |_, window, cx| scripts_ui::run_for_test(dir, "run", serde_json::json!({}), window, cx)).unwrap();
    wait_until(cx, "플러그인 실행이 끝남", |cx| cx.read(|cx| !scripts_ui::running(cx)));
    settle(cx, h);
}

const MAIN: &str = r#"sc.operation('run', async () => {
  const { items } = await sc.invoke('template.list', { query: '플러그인시험' });
  const sn = await sc.invoke('snippet.insert', { name: '플러그인시험', values: { '고객': 'ACME' } });
  const made = await sc.invoke('template.new', { name: '플러그인시험', title: '새 회의', values: { '고객': 'B사' } });
  let denied = '';
  try { await sc.invoke('snippet.insert', { name: '플러그인시험', values: { '작성자': '가짜' } }); } catch (e) { denied = 'denied'; }
  await sc.status.set(`${items.length} ${items.map((i) => i.kind + ':' + i.tokens.join(',')).join(' ')} ${sn.doc} ${made.title} ${denied}`);
});"#;

/// 실제 플러그인: 사용자 템플릿·스니펫 목록 → 스니펫(커서 자리, 캐럿은 `{{커서}}`) → 새 문서(새 탭, 캐럿은 `{{커서}}`).
/// 사용자 정보 공유가 꺼져 있으면 작성자는 빈 값, 켜면 채운다. 기본 토큰 이름 값은 거절.
#[gpui::test]
fn plugin_inserts_snippets_and_makes_documents_from_templates(cx: &mut TestAppContext) {
    let h = start_with(cx, |p| {
        p.ext.user.name = "홍길동".into();
        p.ext.user.email = "hong@example.com".into();
    });
    cx.update(|cx| cx.set_global(scripts_host::ForceForTest));
    super::mcp_review::write_user_template(cx, "플러그인시험", "[{{고객}}|{{작성자}}|{{커서}}]");
    let root = tempfile::tempdir().unwrap();
    let dir = write_plugin(root.path(), "tpl-ui", r#"["app.read", "document.write", "text.write", "ui.status"]"#, MAIN);
    set_text(cx, &h, "앞뒤", "앞".len().."앞".len());
    let tabs = tab_count(cx);
    let first = cx.read(|cx| crate::area::AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab())).expect("문서 탭");
    run(cx, &h, &dir);
    // 새 탭: 지금 탭, 캐럿은 `{{커서}}` 자리, 공유가 꺼져 있어 작성자는 빈 값
    assert_eq!(tab_count(cx), tabs + 1);
    assert_eq!(text(cx), "[B사||]");
    let e = editor(cx);
    let sel = cx.read(|cx| e.read(cx).selected_range());
    assert_eq!(sel, "[B사||".len().."[B사||".len(), "새 문서 캐럿은 {{{{커서}}}} 자리");
    let items = cx.read(scripts_host::status_items);
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0].1, "2 template:고객 snippet:고객 1 새 회의.md denied", "{items:?}");
    // 원래 탭: 스니펫이 커서 자리에, 캐럿은 `{{커서}}`
    let (got, sel) = cx.read(|cx| {
        let e = first.read(cx).editor().read(cx);
        (e.value().to_string(), e.selected_range())
    });
    assert_eq!(got, "앞[ACME||]뒤");
    assert_eq!(sel, "앞[ACME||".len().."앞[ACME||".len(), "스니펫 캐럿은 {{{{커서}}}} 자리");
    // 공유를 켜면 플러그인도 사용자 정보를 채운다
    cx.update(|cx| crate::ext::ext_prefs::update_ext(cx, |e| e.mcp.share_user_info = true));
    run(cx, &h, &dir);
    assert_eq!(text(cx), "[B사|홍길동|]");
}

/// 권한이 없으면 앱이 자료를 싣지 않고 기능도 거절한다(`text.read` 만 있는 플러그인).
#[gpui::test]
fn plugin_without_permission_cannot_use_templates(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(|cx| cx.set_global(scripts_host::ForceForTest));
    let root = tempfile::tempdir().unwrap();
    let dir = write_plugin(
        root.path(),
        "tpl-none",
        r#"["text.read", "text.write"]"#,
        r#"sc.operation('run', async () => {
  let why = 'ok';
  try { await sc.invoke('template.list', {}); } catch (e) { why = String(e.message).split(':')[0]; }
  await sc.invoke('text.insert', { text: why, at: { line: 1, column: 1 } });
});"#,
    );
    set_text(cx, &h, "", 0..0);
    run(cx, &h, &dir);
    assert_eq!(text(cx), "SC_E_DENIED");
}
