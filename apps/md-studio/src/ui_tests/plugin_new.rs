//! 「새 플러그인」 대화상자(2026-11-14, `ext/plugin_new.rs`): 칸 채우기 → 만들기 → 파일·코드 탭·매니저 고르기, 중복 ID 오류와 [만들기]
//! 막힘, 한글 이름의 ID, 권한·이벤트가 머리 주석에 들어감, 그룹 드롭다운·새 그룹, 포커스 링이 잘리지 않음.

use super::*;
use crate::ext::ext_prefs::{ext, update_ext};
use crate::ext::{plugin_manager, plugin_new, scripts_ui};
use md_studio_scripts::newplugin::Starter;

/// 내 플러그인 폴더(임시)를 정하고 대화상자를 연다. 양식을 돌려준다.
fn open_dialog(cx: &mut TestAppContext, h: &Harness, mine: &Path) -> Entity<plugin_new::NewPluginForm> {
    let folder = mine.display().to_string();
    cx.update(|cx| update_ext(cx, move |e| e.scripts.folder = folder.clone()));
    run_command(cx, h, "script.new");
    settle(cx, h);
    assert!(dialog_open(cx, h), "「새 플러그인」 대화상자");
    cx.read(plugin_new::form_for_test).expect("양식")
}

type State = (String, String, String, bool, Option<String>, Option<String>);

fn state(cx: &mut TestAppContext, f: &Entity<plugin_new::NewPluginForm>) -> State {
    cx.read(|cx| f.read(cx).state_for_test(cx))
}

fn visible(cx: &mut TestAppContext, h: &Harness, selector: &'static str) -> bool {
    frame(cx, h);
    gpui::VisualTestContext::from_window(h.window, cx).debug_bounds(selector).is_some()
}

fn focus_input(cx: &mut TestAppContext, h: &Harness, f: &Entity<plugin_new::NewPluginForm>, which: &str) {
    let input = cx.read(|cx| f.read(cx).input_for_test(which));
    cx.update_window(h.window, |_, window, cx| input.update(cx, |s, cx| s.focus(window, cx))).unwrap();
    frame(cx, h);
}

/// 이름을 치면 ID 가 따라 제안되고, Enter(= [만들기])로 파일이 생겨 코드 탭으로 열리고 매니저에서 골라진다.
/// 만든 사람은 지난 입력이 기본값이고, 만든 뒤 다시 기억한다. 권한 체크가 머리 주석(미리 보기·파일)에 들어간다.
#[gpui::test]
fn fill_create_opens_code_tab_and_selects_in_manager(cx: &mut TestAppContext) {
    let h = start(cx);
    let mine = tempfile::tempdir().unwrap();
    cx.update(|cx| update_ext(cx, |e| e.scripts.author = "시험자".into()));
    let f = open_dialog(cx, &h, mine.path());
    let s = state(cx, &f);
    assert!(!s.3, "이름이 비면 [만들기]가 눌리지 않는다");
    assert!(s.5.as_deref().is_some_and(|w| w.contains("이름")), "{s:?}");
    assert_eq!(cx.read(|cx| f.read(cx).input_for_test("author").read(cx).value().to_string()), "시험자", "만든 사람 = 지난 입력");
    cx.simulate_input(h.window, "Word Tools");
    frame(cx, &h);
    let s = state(cx, &f);
    assert_eq!((s.0.as_str(), s.1.as_str(), s.2.as_str(), s.3), ("Word Tools", "word-tools", "내 플러그인", true), "{s:?}");
    // 권한: 상태 표시줄을 켜면 미리 보기의 @permissions 에 들어간다(표 차례)
    cx.update(|cx| f.update(cx, |v, cx| v.set_perm_for_test("ui.status", true, cx)));
    let preview = cx.read(|cx| f.read(cx).preview_for_test(cx));
    assert!(preview.contains(" * @name Word Tools\n") && preview.contains(" * @permissions text.read text.write ui.status\n"), "{preview}");
    assert!(visible(cx, &h, "plugnew-preview"), "미리 보기 상자");
    // 만든 사람을 바꾸고 Enter
    let author = cx.read(|cx| f.read(cx).input_for_test("author"));
    cx.update_window(h.window, |_, window, cx| author.update(cx, |s, cx| s.set_value("홍길동", window, cx))).unwrap();
    focus_input(cx, &h, &f, "name");
    press(cx, &h, "enter");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h), "만들면 닫힌다");
    let file = mine.path().join("word-tools.js");
    assert!(file.is_file(), "파일 이름 = ID");
    let m = md_studio_scripts::load_manifest(&file).unwrap();
    assert_eq!((m.id.as_str(), m.name.as_str(), m.group.as_str(), m.author.as_str(), m.version.as_str()), ("word-tools", "Word Tools", "내 플러그인", "홍길동", "1.0.0"));
    assert_eq!(m.permissions, vec!["text.read", "text.write", "ui.status"]);
    let sha = md_studio_scripts::fingerprint(&file).unwrap();
    assert_eq!(md_studio_scripts::trust_state(&cx.read(|cx| ext(cx).scripts.trusted.clone()), &m.id, &sha), md_studio_scripts::Trust::Trusted, "이 앱에서 만든 것은 실행을 허락해 둔다");
    assert_eq!(cx.read(|cx| ext(cx).scripts.author.clone()), "홍길동", "만든 사람을 기억한다");
    wait_until(cx, "코드 탭", |cx| {
        let t = active_tab(cx);
        cx.read(|cx| t.read(cx).path().is_some_and(|p| crate::bundle_save::same_path(p, &file)))
    });
    let p = cx.read(plugin_manager::panel_for_test).expect("매니저");
    wait_until(cx, "매니저에서 고름", |cx| cx.read(|cx| p.read(cx).test_state(cx).0.as_deref() == Some("word-tools")));
}

/// 기본 플러그인과 같은 ID 는 즉시 오류 줄 + [만들기] 막힘(Enter 도 만들지 않는다). 한글 이름은 ID 제안이 비어 직접 적게 한다 —
/// 직접 적은 ID 는 이름을 바꿔도 그대로다. 내 플러그인 폴더에 같은 파일이 있어도 막는다.
#[gpui::test]
fn duplicate_id_blocks_and_korean_name_needs_an_id(cx: &mut TestAppContext) {
    let builtin = tempfile::tempdir().unwrap();
    std::fs::write(builtin.path().join("sort-lines.js"), "/**\n * @name 줄 정렬\n * @group 정리·서식\n */\nsc.operation('run', async () => 1);\n").unwrap();
    scripts_ui::set_builtin_folder_for_test(Some(builtin.path().to_path_buf()));
    let h = start(cx);
    let mine = tempfile::tempdir().unwrap();
    std::fs::write(mine.path().join("mine.js"), "/**\n * @name 내 것\n */\nsc.operation('run', async () => 1);\n").unwrap();
    let f = open_dialog(cx, &h, mine.path());
    cx.simulate_input(h.window, "Sort Lines");
    frame(cx, &h);
    let s = state(cx, &f);
    assert_eq!(s.1, "sort-lines");
    assert!(!s.3 && s.4.as_deref().is_some_and(|e| e.contains("sort-lines") && e.contains("이미")), "{s:?}");
    assert!(visible(cx, &h, "plugnew-id-error"), "ID 아래 오류 줄");
    press(cx, &h, "enter");
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "검사를 못 지나면 닫지 않는다");
    assert!(!mine.path().join("sort-lines.js").exists());
    // 한글 이름: 제안이 비어 ID 를 적으라는 오류
    press(cx, &h, "secondary-a");
    cx.simulate_input(h.window, "줄 정리");
    frame(cx, &h);
    let s = state(cx, &f);
    assert_eq!((s.0.as_str(), s.1.as_str(), s.3), ("줄 정리", "", false), "{s:?}");
    assert!(s.4.as_deref().is_some_and(|e| e.contains("ID")), "{s:?}");
    // ID 를 직접 적는다 → 이름을 바꿔도 그대로
    focus_input(cx, &h, &f, "id");
    cx.simulate_input(h.window, "jul-jeongri");
    frame(cx, &h);
    assert!(state(cx, &f).3);
    focus_input(cx, &h, &f, "name");
    press(cx, &h, "end");
    cx.simulate_input(h.window, " Plus");
    frame(cx, &h);
    assert_eq!(state(cx, &f).1, "jul-jeongri", "직접 적은 ID 는 바꾸지 않는다");
    // 내 플러그인 폴더의 같은 파일
    focus_input(cx, &h, &f, "id");
    press(cx, &h, "secondary-a");
    cx.simulate_input(h.window, "mine");
    frame(cx, &h);
    let s = state(cx, &f);
    assert!(!s.3 && s.4.as_deref().is_some_and(|e| e.contains("mine")), "{s:?}");
    // 모양이 틀린 ID
    press(cx, &h, "secondary-a");
    cx.simulate_input(h.window, "Bad ID");
    frame(cx, &h);
    assert!(!state(cx, &f).3);
    close_dialog(cx, &h);
    scripts_ui::set_builtin_folder_for_test(None);
}

/// 그룹 드롭다운: 기본 「내 플러그인」 + 내 그룹 + 기본 플러그인 그룹. 「새 그룹...」을 고르면 이름 칸이 생기고(초점), 비면 막힌다.
#[gpui::test]
fn group_dropdown_and_new_group(cx: &mut TestAppContext) {
    let builtin = tempfile::tempdir().unwrap();
    std::fs::write(builtin.path().join("fmt.js"), "/**\n * @name 서식\n * @group 정리·서식\n */\nsc.operation('run', async () => 1);\n").unwrap();
    scripts_ui::set_builtin_folder_for_test(Some(builtin.path().to_path_buf()));
    let h = start(cx);
    let mine = tempfile::tempdir().unwrap();
    std::fs::write(mine.path().join("my.js"), "/**\n * @name 내 것\n * @group 내 도구\n */\nsc.operation('run', async () => 1);\n").unwrap();
    let f = open_dialog(cx, &h, mine.path());
    assert_eq!(cx.read(|cx| f.read(cx).groups_for_test()), vec!["내 플러그인", "내 도구", "정리·서식"]);
    cx.simulate_input(h.window, "Grouped");
    frame(cx, &h);
    // 있는 그룹 고르기
    cx.update_window(h.window, |_, window, cx| f.update(cx, |v, cx| v.pick_group_for_test(Some("내 도구".into()), window, cx))).unwrap();
    assert_eq!(state(cx, &f).2, "내 도구");
    // 새 그룹: 이름 칸에 초점, 비면 막힘
    cx.update_window(h.window, |_, window, cx| f.update(cx, |v, cx| v.pick_group_for_test(None, window, cx))).unwrap();
    frame(cx, &h);
    let s = state(cx, &f);
    assert!(!s.3 && s.5.as_deref().is_some_and(|w| w.contains("그룹")), "{s:?}");
    assert!(visible(cx, &h, "plugnew-why"), "까닭 한 줄");
    cx.simulate_input(h.window, "새 묶음");
    frame(cx, &h);
    let s = state(cx, &f);
    assert_eq!((s.2.as_str(), s.3), ("새 묶음", true), "새 그룹 칸에 초점이 가 있었다: {s:?}");
    press(cx, &h, "enter");
    settle(cx, &h);
    let m = md_studio_scripts::load_manifest(&mine.path().join("grouped.js")).unwrap();
    assert_eq!(m.group, "새 묶음");
    scripts_ui::set_builtin_folder_for_test(None);
}

/// 시작 틀을 바꾸면 권한 기본값이 바뀐다. 경고 색 권한·이벤트는 경고 줄이 보이고, 인터넷 접속은 접속할 곳을 적어야 만든다.
/// 시작 틀이 쓰는 권한을 빼면 알린다. AI 로 넘길 요청 글에는 문서 권한만 들어간다.
#[gpui::test]
fn starter_permissions_events_and_network_reach_the_header(cx: &mut TestAppContext) {
    let h = start(cx);
    let mine = tempfile::tempdir().unwrap();
    let f = open_dialog(cx, &h, mine.path());
    cx.simulate_input(h.window, "Folder Check");
    frame(cx, &h);
    cx.update(|cx| f.update(cx, |v, cx| v.set_starter_for_test(Starter::Workspace, cx)));
    let preview = cx.read(|cx| f.read(cx).preview_for_test(cx));
    assert!(preview.contains(" * @permissions document.write workspace.read\n"), "{preview}");
    // 문서 저장(document.write)은 작업 폴더에 새 파일을 쓴다 — 경고 줄(2026-11-15 보안 점검 H3)
    assert!(visible(cx, &h, "plugnew-risky") && !visible(cx, &h, "plugnew-events-warn"));
    cx.update(|cx| f.update(cx, |v, cx| v.set_perm_for_test("document.write", false, cx)));
    assert!(!visible(cx, &h, "plugnew-risky"), "읽기 권한만이면 경고 줄 없음");
    cx.update(|cx| f.update(cx, |v, cx| v.set_perm_for_test("document.write", true, cx)));
    cx.update(|cx| f.update(cx, |v, cx| v.set_perm_for_test("workspace.write", true, cx)));
    assert!(visible(cx, &h, "plugnew-risky"), "쓰기 권한은 경고 줄");
    cx.update(|cx| f.update(cx, |v, cx| v.set_perm_for_test("document.saved", true, cx)));
    assert!(visible(cx, &h, "plugnew-events-warn"), "이벤트는 경고 줄");
    // 인터넷 접속: 접속할 곳이 비면 막힘
    cx.update(|cx| f.update(cx, |v, cx| v.set_perm_for_test("network", true, cx)));
    let s = state(cx, &f);
    assert!(!s.3 && s.5.as_deref().is_some_and(|w| w.contains("사이트")), "{s:?}");
    let net = cx.read(|cx| f.read(cx).input_for_test("network"));
    cx.update_window(h.window, |_, window, cx| net.update(cx, |s, cx| s.set_value("api.example.com", window, cx))).unwrap();
    assert!(state(cx, &f).3);
    let preview = cx.read(|cx| f.read(cx).preview_for_test(cx));
    assert!(preview.contains(" * @network api.example.com\n") && preview.contains(" * @event document.saved\n"), "{preview}");
    let req = cx.read(|cx| f.read(cx).ai_request_for_test(cx));
    assert!(req.contains("Folder Check") && req.contains("document.write") && !req.contains("workspace") && req.contains("api.example.com"), "{req}");
    // 만들어 다시 읽기
    press(cx, &h, "enter");
    settle(cx, &h);
    let m = md_studio_scripts::load_manifest(&mine.path().join("folder-check.js")).unwrap();
    assert_eq!(m.permissions, vec!["document.write", "workspace.read", "workspace.write"]);
    assert_eq!(m.network, vec!["api.example.com"]);
    assert_eq!(m.events.iter().map(|e| e.on.as_str()).collect::<Vec<_>>(), vec!["document.saved"]);
}

/// 포커스 링: 처음 초점(이름 칸)과 Tab 으로 도는 모든 칸·체크 상자·드롭다운·칩·단추의 링이 잘리지 않는다(칸 영역은 굴리는 영역이라
/// 사방에 `FOCUS_RING_ROOM` 여유를 둔다).
#[gpui::test]
fn focus_rings_are_not_clipped(cx: &mut TestAppContext) {
    use gpui_kit::component::ActiveTheme as _;
    use gpui_kit::{Quad, ScaledPixels};
    let h = start(cx);
    // 칸 영역이 굴러가지 않을 만큼 큰 창(굴러서 가려진 것은 링 여유 문제가 아니다)
    cx.simulate_window_resize(h.window, gpui::size(gpui::px(1400.), gpui::px(1600.)));
    let mine = tempfile::tempdir().unwrap();
    let _f = open_dialog(cx, &h, mine.path());
    cx.simulate_input(h.window, "Ring Check");
    let rings = |cx: &mut TestAppContext| -> Vec<Quad> {
        frame(cx, &h);
        cx.update_window(h.window, |_, window, cx| {
            let ring = cx.theme().ring;
            let want = window.scale_factor() * 3.0;
            window
                .rendered_quads()
                .into_iter()
                .filter(|q| {
                    let w = q.border_widths;
                    let c = q.border_color;
                    [w.top, w.left, w.bottom, w.right].iter().all(|v| (v.0 - want).abs() < 0.01)
                        && (c.h - ring.h).abs() < 0.01
                        && (c.s - ring.s).abs() < 0.01
                        && (c.l - ring.l).abs() < 0.01
                        && c.a > 0.0
                        && c.a < ring.a
                })
                .collect()
        })
        .unwrap()
    };
    let mut seen = 0;
    for step in 0..40 {
        let mut groups: Vec<(gpui::Bounds<ScaledPixels>, gpui::Bounds<ScaledPixels>)> = Vec::new();
        for q in &rings(cx) {
            let m = q.content_mask.bounds.intersect(&q.bounds);
            match groups.iter_mut().find(|(b, _)| *b == q.bounds) {
                Some((_, u)) => *u = u.union(&m),
                None => groups.push((q.bounds, m)),
            }
        }
        let eps = ScaledPixels(0.5);
        for (b, u) in &groups {
            let ok = u.origin.x <= b.origin.x + eps
                && u.origin.y <= b.origin.y + eps
                && u.origin.x + u.size.width + eps >= b.origin.x + b.size.width
                && u.origin.y + u.size.height + eps >= b.origin.y + b.size.height;
            assert!(ok, "Tab {step}: 링이 잘림 {b:?} 보이는 곳 {u:?}");
        }
        seen += groups.len();
        press(cx, &h, "tab");
    }
    assert!(seen >= 20, "Tab 으로 여러 요소를 돌며 링을 보았다: {seen}");
    close_dialog(cx, &h);
}
