//! 플러그인(JS 확장) 쓰기 쉽게: 팔레트·단축키 칸 실행 · 실행 결과 미리 보기([적용]·[취소]) · AI 로 만든 플러그인 검사·저장 ·
//! 플러그인 매니저(오른쪽 도구 창: 목록·켜기·복사·실행)와 코드 탭(문서 탭에서 코드·시험 문서, 2026-11-11 재설계).

use super::*;
use crate::ext::{ai_chat, scripts_author, scripts_slots, scripts_ui};
use crate::ext::ext_prefs::ext;

fn slot_of(cx: &mut TestAppContext, id: &str) -> usize {
    cx.read(|cx| scripts_slots::slot_of(id, cx)).unwrap_or_else(|| panic!("{id} 칸 없음"))
}

fn palette_title(cx: &mut TestAppContext, slot: usize) -> Option<Option<String>> {
    cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get(&format!("script.run_{slot}")).and_then(|s| s.dynamic_palette_title(cx)))
}

/// 기본 플러그인이 칸 명령으로 팔레트에 나오고, 실행하면 바로 문서에 들어간다(묻는 창 없음) — 실행 취소 한 번으로 되돌린다.
#[gpui::test]
fn script_slot_runs_from_palette_and_undo_reverts(cx: &mut TestAppContext) {
    let h = start(cx);
    focus_editor(cx, &h);
    let doc = "b\na\nb\n";
    set_text(cx, &h, doc, 0..doc.len());
    let slot = slot_of(cx, "sort-lines");
    let title = palette_title(cx, slot).flatten().expect("팔레트 제목");
    assert!(title.starts_with("플러그인: 줄 정렬"), "{title}");
    // 메뉴 막대에는 플러그인·AI 메뉴가 없다(2026-11-11): 매니저는 왼쪽 활동 바 단추로 연다
    cx.update(lumi_shell::refresh_menus);
    frame(cx, &h);
    let bar: Vec<String> = app_menus(cx).into_iter().map(|(n, _)| n.replace('&', "")).collect();
    assert!(!bar.iter().any(|n| n.starts_with("플러그인") || n.starts_with("AI")), "{bar:?}");
    assert!(cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get("tools.scripts").is_some_and(|s| s.activity_placement().is_none())), "활동 바 단추는 도구 창 탭의 것 하나뿐(빠른 동작 쪽에는 없다)");
    // 실행: 묻지 않고 바로 들어간다
    run_command(cx, &h, &format!("script.run_{slot}"));
    wait_until(cx, "실행 결과", |cx| text(cx) == "a\nb\n");
    assert!(!dialog_open(cx, &h), "바뀔 내용을 묻는 창은 없다");
    // 잘못됐으면 실행 취소 한 번
    focus_editor(cx, &h);
    run_command(cx, &h, "edit.undo");
    wait_until(cx, "실행 취소", |cx| text(cx) == doc);
}

/// AI 답을 풀어 검사를 지나면 초안(미리 보기 → 저장), 둘째 답도 걸리면 오류. 저장은 실행 허락을 주지 않는다. Enter 로 저장되지 않는다.
#[gpui::test]
fn ai_script_draft_is_checked_previewed_and_saved_untrusted(cx: &mut TestAppContext) {
    let h = start(cx);
    assert_eq!(ai_chat::ChatPanel::script_command_for_test("/script 줄 정렬"), Some("줄 정렬".into()));
    assert_eq!(ai_chat::ChatPanel::script_command_for_test("/플러그인"), Some(String::new()));
    assert_eq!(ai_chat::ChatPanel::script_command_for_test("/요약 이것"), None);
    let panel = cx.read(ai_chat::chat_panel).expect("채팅 창");
    let good = "만들었습니다.\n\n```json\n{\"id\":\"upper-sel\",\"name\":\"대문자로\",\"permissions\":[\"text.read\",\"text.write\"],\"operations\":[{\"name\":\"run\",\"title\":\"대문자로\"}]}\n```\n\n```js\nsc.operation('run', async ({ doc }) => {\n  const s = await sc.invoke('text.selection', { doc });\n  await sc.invoke('text.replace', { doc, edits: [{ range: s.range, text: s.text.toUpperCase() }] });\n  return { n: s.text.length };\n});\n```\n";
    cx.update(|cx| panel.update(cx, |p, cx| p.push_script_answer_for_test("고른 글을 대문자로", good, 0, cx)));
    let (_, draft, errors, _) = cx.read(|cx| panel.read(cx).script_state_for_test());
    let draft = draft.expect("검사를 지난 초안");
    assert!(errors.iter().all(Option::is_none), "{errors:?}");
    assert!(draft.script.starts_with("/**"), "저장할 꼴은 머리 주석을 단 파일 하나");
    // 미리 보기: Enter 로는 저장하지 않는다
    let d2 = draft.clone();
    cx.update_window(h.window, |_, window, cx| scripts_author::open_preview(d2, window, cx)).unwrap();
    frame(cx, &h);
    assert!(dialog_open(cx, &h));
    press(cx, &h, "enter");
    assert!(dialog_open(cx, &h), "Enter 로 저장·닫힘 없음");
    close_dialog(cx, &h);
    // 저장: 내 스크립트 폴더, 실행 허락 없음(처음 실행 때 확인), 칸이 생긴다
    let dir = cx.read(|cx| scripts_author::save_for_test(&draft, cx)).expect("저장");
    assert!(dir.starts_with(cx.read(scripts_ui::folder)), "{}", dir.display());
    assert!(md_studio_scripts::is_single(&dir) && dir.ends_with("upper-sel.js"), "파일 하나로 저장: {}", dir.display());
    let sha = md_studio_scripts::fingerprint(&dir).unwrap();
    let trusted = cx.read(|cx| ext(cx).scripts.trusted.clone());
    assert_eq!(md_studio_scripts::trust_state(&trusted, "upper-sel", &sha), md_studio_scripts::Trust::New);
    cx.update(scripts_slots::refresh);
    let slot = slot_of(cx, "upper-sel");
    assert!(palette_title(cx, slot).flatten().is_some_and(|t| t.contains("대문자로")));
    // 둘째 답(되묻기 뒤)도 걸리면 오류만, 초안 없음
    cx.update(|cx| panel.update(cx, |p, cx| p.push_script_answer_for_test("x", "```json\n{\"id\":\"x\"}\n```", 1, cx)));
    let (_, draft, errors, _) = cx.read(|cx| panel.read(cx).script_state_for_test());
    assert!(draft.is_none());
    assert!(errors.last().cloned().flatten().is_some_and(|e| e.contains("검사")), "{errors:?}");
}

/// 플러그인 매니저(오른쪽 도구 창): 내 플러그인이 없으면 기본 플러그인부터 보인다. 복사 → 내 플러그인(실행 허락 이어 받음, 칸도 받는다),
/// 켜기·끄기, [실행]은 지금 문서에 실행하고 최근 실행을 남긴다.
#[gpui::test]
fn plugin_manager_lists_copies_toggles_and_runs(cx: &mut TestAppContext) {
    use crate::ext::plugin_manager;
    let h = start(cx);
    focus_editor(cx, &h);
    let doc = "b\na\nb\n";
    set_text(cx, &h, doc, 0..doc.len());
    run_command(cx, &h, "tools.scripts");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h), "매니저는 대화상자가 아니라 도구 창이다");
    let p = cx.read(plugin_manager::panel_for_test).expect("매니저 패널");
    let (picked, mine, builtin, groups) = cx.read(|cx| p.read(cx).test_state(cx));
    assert!(picked.is_some() && mine.is_empty() && builtin > 0, "폴더를 읽은 것이 곧 목록: {picked:?} {mine:?} {builtin}");
    assert!(groups.iter().any(|g| g == "정리·서식") && groups.iter().any(|g| g == "만들기"), "그룹: {groups:?}");
    // 기본 그룹은 처음에 접혀 있고(2026-11-14), 접힌 그룹의 플러그인을 고르면 펴진다
    cx.update(|cx| p.update(cx, |v, cx| v.pick_for_test("sort-lines", cx)));
    assert!(cx.update(|cx| p.update(cx, |v, cx| v.toggle_group_for_test("정리·서식", cx))), "골랐을 때 펴졌다 → 다시 누르면 접힌다");
    assert!(!cx.update(|cx| p.update(cx, |v, cx| v.toggle_group_for_test("정리·서식", cx))));
    // 복사: 내 플러그인으로 옮겨 가 그 복사본이 골라진다
    cx.update(|cx| {
        p.update(cx, |v, cx| {
            v.pick_for_test("tidy-whitespace", cx);
            v.copy_for_test(cx);
        })
    });
    frame(cx, &h);
    let (picked, mine, _, groups) = cx.read(|cx| p.read(cx).test_state(cx));
    assert_eq!(mine.len(), 1);
    assert_eq!(groups.first().map(String::as_str), Some("정리·서식"), "복사본은 원본의 그룹을 따르고 내 플러그인이 먼저 온다: {groups:?}");
    let id = mine[0].clone();
    assert!(id.starts_with("tidy-whitespace-") && picked.as_deref() == Some(id.as_str()), "{id} {picked:?}");
    let dir = cx.read(scripts_ui::folder).join(format!("{id}.js"));
    let sha = md_studio_scripts::fingerprint(&dir).unwrap();
    let trusted = cx.read(|cx| ext(cx).scripts.trusted.clone());
    assert_eq!(md_studio_scripts::trust_state(&trusted, &id, &sha), md_studio_scripts::Trust::Trusted, "검수된 기본 플러그인의 복사본");
    assert!(cx.read(|cx| scripts_slots::slot_of(&id, cx)).is_some(), "복사본도 칸을 받는다");
    // [실행]: 지금 문서에 실행
    cx.update_window(h.window, |_, window, cx| {
        p.update(cx, |v, cx| {
            v.pick_for_test("sort-lines", cx);
            v.run_for_test(window, cx);
        })
    })
    .unwrap();
    wait_until(cx, "실행 결과", |cx| text(cx) == "a\nb\n");
    assert!(cx.read(|cx| scripts_ui::last_run("sort-lines", cx)).is_some_and(|(ok, _)| ok), "최근 실행이 남는다");
}

/// 코드 탭: 플러그인 파일은 문서 탭으로 열린다(JS 편집 보조 + 위 도구 줄). 실행(F5)은 마지막으로 보던 문서에 바로 돌린다(플러그인
/// 코드는 건드리지 않는다). 고쳐 저장하면 실행 허락이 이어지고 저장 이벤트는 나지 않는다.
#[gpui::test]
fn plugin_file_opens_as_a_code_tab_and_runs_on_the_last_document(cx: &mut TestAppContext) {
    use crate::ext::plugin_bench;
    let h = start(cx);
    focus_editor(cx, &h);
    let real = "z\ny\nx\n";
    set_text(cx, &h, real, 0..real.len());
    let doc_tab = cx.read(|cx| crate::area::AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab())).expect("문서 탭");
    let doc_text = |cx: &mut TestAppContext| cx.read(|cx| doc_tab.read(cx).editor().read(cx).value().to_string());
    let dir = cx.update(|cx| scripts_ui::copy_to_mine(&scripts_ui::builtin_folder().unwrap().join("sort-lines.js"), cx)).expect("복사");
    let id = md_studio_scripts::load_manifest(&dir).unwrap().id;
    let d2 = dir.clone();
    cx.update_window(h.window, |_, window, cx| plugin_bench::open_code(&d2, window, cx)).unwrap();
    settle(cx, &h);
    let area = cx.read(crate::area::AreaHandle::get).expect("문서 영역");
    let tab = cx.read(|cx| area.read(cx).active_tab()).expect("코드 탭");
    assert!(tab != doc_tab && cx.read(|cx| tab.read(cx).is_plugin()), "플러그인 파일 = 코드 탭");
    assert!(md_studio_scripts::is_single(&dir), "기본 플러그인은 파일 하나짜리 — 복사본도 파일 하나");
    assert!(!cx.read(|cx| tab.read(cx).title()).contains("main.js"), "{}", cx.read(|cx| tab.read(cx).title()));
    assert!(!cx.read(|cx| doc_tab.read(cx).is_plugin()));
    assert!(cx.read(|cx| area.read(cx).document_tab(cx)) == Some(doc_tab.clone()), "지금 문서 = 마지막으로 보던 문서 탭");
    // 코드 편집기에 완성·마우스 설명이 달려 있다
    let code = cx.read(|cx| tab.read(cx).editor().clone());
    assert!(cx.read(|cx| code.read(cx).lsp().completion_provider.is_some() && code.read(cx).lsp().hover_provider.is_some()), "자동 완성·마우스 설명");

    // 실행: 마지막으로 보던 문서에 바로 들어간다
    let bench = cx.read(|cx| tab.read(cx).plugin_bench()).expect("플러그인 문맥");
    cx.update(|cx| bench.update(cx, |v, cx| v.run(cx)));
    wait_until(cx, "실행 결과", |cx| doc_text(cx) == "x\ny\nz\n");
    assert!(!dialog_open(cx, &h), "바뀔 내용을 묻는 창은 없다");
    assert!(cx.read(|cx| tab.read(cx).editor().read(cx).value().to_string()).contains("sc.operation"), "플러그인 코드는 건드리지 않는다");

    // 고쳐 저장(문서 탭의 저장 그대로): 실행 허락이 이어지고 저장 이벤트는 줄 서지 않는다
    let src = format!("{}\n// 고침\n", std::fs::read_to_string(&dir).unwrap().replace("\r\n", "\n"));
    let s2 = src.clone();
    cx.update(|cx| cx.set_global(crate::ext::scripts_host::ForceForTest));
    cx.update_window(h.window, |_, window, cx| {
        area.update(cx, |a, cx| {
            let ix = a.tabs().iter().position(|t| *t == tab).unwrap();
            a.select(ix, window, cx);
        });
        code.update(cx, |e, cx| e.set_value(s2.clone(), window, cx));
    })
    .unwrap();
    settle(cx, &h);
    assert!(cx.read(|cx| tab.read(cx).is_dirty()));
    run_command(cx, &h, "file.save");
    wait_until(cx, "저장", |cx| !cx.read(|cx| tab.read(cx).is_dirty()));
    assert!(std::fs::read_to_string(&dir).unwrap().replace("\r\n", "\n").contains("// 고침"));
    let sha = md_studio_scripts::fingerprint(&dir).unwrap();
    let trusted = cx.read(|cx| ext(cx).scripts.trusted.clone());
    assert_eq!(md_studio_scripts::trust_state(&trusted, &id, &sha), md_studio_scripts::Trust::Trusted, "여기서 저장한 것은 다시 묻지 않는다");
    assert_eq!(cx.read(crate::ext::scripts_host::queued_for_test), 0, "플러그인 파일 저장은 문서 저장 이벤트가 아니다");
}

/// 매니저 트리의 그룹 관리: 플러그인을 다른 그룹으로(내 플러그인은 파일 머리 주석 `@group`, 기본 플러그인은 설정에), 그룹 이름 바꾸기,
/// 그룹 풀기, 모두 접기·펼치기. 내 플러그인은 고쳐 적어도 실행 허락이 이어진다.
#[gpui::test]
fn plugin_manager_manages_groups(cx: &mut TestAppContext) {
    use crate::ext::plugin_manager;
    let h = start(cx);
    run_command(cx, &h, "tools.scripts");
    settle(cx, &h);
    let p = cx.read(plugin_manager::panel_for_test).expect("매니저 패널");
    let groups = |cx: &mut TestAppContext| cx.read(|cx| p.read(cx).test_state(cx)).3;
    let dir = cx.update(|cx| scripts_ui::copy_to_mine(&scripts_ui::builtin_folder().unwrap().join("sort-lines.js"), cx)).expect("복사");
    let id = md_studio_scripts::load_manifest(&dir).unwrap().id;
    cx.update(|cx| plugin_manager::show(None, cx));
    settle(cx, &h);
    // 내 플러그인 → 새 그룹: 머리 주석이 바뀌고 실행 허락은 그대로
    let mine = id.clone();
    cx.update(|cx| p.update(cx, |v, cx| v.move_for_test(&mine, "내 도구", cx)));
    assert_eq!(md_studio_scripts::load_manifest(&dir).unwrap().group, "내 도구");
    assert!(std::fs::read_to_string(&dir).unwrap().contains("@group 내 도구"));
    assert_eq!(groups(cx).first().map(String::as_str), Some("내 도구"), "내 플러그인의 그룹이 먼저");
    let sha = md_studio_scripts::fingerprint(&dir).unwrap();
    let trusted = cx.read(|cx| ext(cx).scripts.trusted.clone());
    assert_eq!(md_studio_scripts::trust_state(&trusted, &id, &sha), md_studio_scripts::Trust::Trusted, "그룹을 옮겨도 다시 묻지 않는다");
    // 기본 플러그인 → 같은 그룹: 파일은 그대로, 설정에 적는다. 원래 그룹으로 돌리면 설정에서 지운다
    cx.update(|cx| p.update(cx, |v, cx| v.move_for_test("tidy-whitespace", "내 도구", cx)));
    assert!(cx.read(|cx| ext(cx).scripts.groups.clone()).iter().any(|g| g == "tidy-whitespace|내 도구"));
    assert_eq!(md_studio_scripts::load_manifest(&scripts_ui::builtin_folder().unwrap().join("tidy-whitespace.js")).unwrap().group, "정리·서식", "기본 플러그인 파일은 고치지 않는다");
    cx.update(|cx| p.update(cx, |v, cx| v.move_for_test("tidy-whitespace", "정리·서식", cx)));
    assert!(cx.read(|cx| ext(cx).scripts.groups.clone()).is_empty());
    // 그룹 이름 바꾸기 → 그룹 풀기(그룹에서 빼면 그룹 머리 없이 맨 위에 — 「내 플러그인」 같은 자동 그룹은 없다)
    cx.update(|cx| p.update(cx, |v, cx| v.rename_group_for_test("내 도구", "연습", cx)));
    assert!(groups(cx).iter().any(|g| g == "연습") && !groups(cx).iter().any(|g| g == "내 도구"), "{:?}", groups(cx));
    cx.update(|cx| p.update(cx, |v, cx| v.rename_group_for_test("연습", "", cx)));
    assert_eq!(md_studio_scripts::load_manifest(&dir).unwrap().group, "");
    assert!(!groups(cx).iter().any(|g| g == "내 플러그인" || g == "기본" || g.is_empty()), "{:?}", groups(cx));
    let shown = cx.read(|cx| p.read(cx).shown_for_test(cx));
    assert!(matches!(shown.first(), Some(Err((first, false, _, _))) if *first == id), "그룹 없는 줄이 머리 없이 맨 위에: {shown:?}");
    // 모두 접기·펼치기
    let n = groups(cx).len();
    assert_eq!(cx.update(|cx| p.update(cx, |v, cx| v.collapse_all_for_test(true, cx))), n);
    assert_eq!(cx.update(|cx| p.update(cx, |v, cx| v.collapse_all_for_test(false, cx))), 0);
    // 찾기 칸: 맞는 플러그인이 든 그룹만 남는다
    cx.update_window(h.window, |_, window, cx| p.update(cx, |v, cx| v.search_for_test("스크랩", window, cx))).unwrap();
    assert_eq!(groups(cx), vec!["만들기".to_string()]);
    cx.update_window(h.window, |_, window, cx| p.update(cx, |v, cx| v.search_for_test("", window, cx))).unwrap();
    assert_eq!(groups(cx).len(), n);
}

/// 「플러그인 정보」 창: 코드 탭의 머리 주석을 양식으로 고친다 — [확인]은 편집기 글을 한 번의 편집으로 바꾸고(저장은 따로),
/// 양식에 없는 꼬리표와 본문은 그대로다. 읽지 못하는 입력값 줄이 있으면 닫지 않는다.
#[gpui::test]
fn plugin_info_dialog_rewrites_the_header_comment(cx: &mut TestAppContext) {
    use crate::ext::{plugin_bench, plugin_header};
    let h = start(cx);
    let dir = cx.update(|cx| scripts_ui::copy_to_mine(&scripts_ui::builtin_folder().unwrap().join("sort-lines.js"), cx)).expect("복사");
    cx.update_window(h.window, |_, window, cx| plugin_bench::open_code(&dir, window, cx)).unwrap();
    settle(cx, &h);
    let tab = cx.read(|cx| crate::area::AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab())).expect("코드 탭");
    assert!(cx.read(|cx| tab.read(cx).is_plugin()));
    let code = |cx: &mut TestAppContext| cx.read(|cx| tab.read(cx).editor().read(cx).value().to_string());
    let before = code(cx);
    let form = cx.update_window(h.window, |_, window, cx| plugin_header::form_for_test(&tab, window, cx)).unwrap();
    settle(cx, &h);
    let form = form.or_else(|| cx.update_window(h.window, |_, window, cx| plugin_header::form_for_test(&tab, window, cx)).unwrap()).expect("양식");
    // 그룹은 드롭다운(새 플러그인 창과 같다): 지금 그룹이 골라져 있고, 「새 그룹...」을 고르면 이름 칸의 값이 들어간다
    let (groups, picked) = cx.read(|cx| form.read(cx).groups_for_test());
    assert_eq!(picked.as_deref(), Some("정리·서식"), "{groups:?}");
    assert!(groups.iter().any(|g| g == "정리·서식"), "{groups:?}");
    cx.update_window(h.window, |_, window, cx| form.update(cx, |f, cx| f.pick_group_for_test(None, "내 그룹", window, cx))).unwrap();
    cx.update_window(h.window, |_, window, cx| form.update(cx, |f, cx| f.set_for_test("내 정렬", "*", "document.write", true, window, cx))).unwrap();
    assert!(cx.update_window(h.window, |_, window, cx| form.update(cx, |f, cx| f.submit_for_test(window, cx))).unwrap());
    let after = code(cx);
    assert!(after.contains(" * @name 내 정렬\n") && after.contains(" * @network *\n"), "{after}");
    assert!(after.contains(" * @group 내 그룹\n"), "{after}");
    assert!(after.contains("document.write") && after.contains("text.write"), "{after}");
    let body = |t: &str| t[t.find("*/").unwrap()..].to_string();
    assert_eq!(body(&before), body(&after), "본문은 그대로");
    assert!(cx.read(|cx| tab.read(cx).is_dirty()), "편집기만 고친다 — 저장은 따로");
    let m = md_studio_scripts::Manifest::from_script(&dir, &after).unwrap();
    assert_eq!(m.name, "내 정렬");
    assert!(m.network_any() && m.allows("document.write"));
    assert_eq!(m.operations[0].mcp, md_studio_scripts::load_manifest(&dir).unwrap().operations[0].mcp, "양식에서 건드리지 않은 것은 그대로");
}

/// 기본/내 플러그인을 화면에서 나누지 않는다(2026-11-13): 그룹 없는 플러그인은 그룹 머리 없이 맨 위에, 기본 플러그인 [편집]은 같은 id 의
/// 사본을 내 플러그인 폴더에 만들어 원본을 가리고(원본 파일은 그대로), 사본을 지우면 원본이 돌아온다. 기본 플러그인 삭제 = 숨김(파일은
/// 그대로) → 「숨긴 기본 플러그인 다시 보이기」. 기본 플러그인 폴더는 임시 폴더(예제 파일에 기대지 않는다).
#[gpui::test]
fn plugin_manager_shows_one_list_and_edits_builtins_through_copies(cx: &mut TestAppContext) {
    use crate::ext::plugin_manager;
    let builtin = tempfile::tempdir().unwrap();
    let alpha = builtin.path().join("alpha.js");
    let alpha_src = "/**\n * @name 알파\n */\nsc.operation('run', async () => 1);\n";
    std::fs::write(&alpha, alpha_src).unwrap();
    std::fs::write(builtin.path().join("beta.js"), "/**\n * @name 베타\n * @group 묶음\n */\nsc.operation('run', async () => 1);\n").unwrap();
    scripts_ui::set_builtin_folder_for_test(Some(builtin.path().to_path_buf()));
    let h = start(cx);
    run_command(cx, &h, "tools.scripts");
    settle(cx, &h);
    let p = cx.read(plugin_manager::panel_for_test).expect("매니저 패널");
    let shown = |cx: &mut TestAppContext| cx.read(|cx| p.read(cx).shown_for_test(cx));
    // 기본 그룹은 처음에 접혀 있다(2026-11-14) — 이 시험은 펼쳐 놓고 본다
    cx.update(|cx| p.update(cx, |v, cx| v.collapse_all_for_test(false, cx)));
    // 하나의 목록: 그룹 없는 알파는 머리 없이 맨 위, 사용자 그룹 「묶음」만 머리 줄
    let s = shown(cx);
    assert!(matches!(&s[..], [Err((a, false, true, _)), Ok(g), Err((b, true, true, _))] if a == "alpha" && g == "묶음" && b == "beta"), "{s:?}");
    // 기본 플러그인 [편집] = 같은 id 의 사본을 내 폴더에 만들어 연다. 사본이 원본을 가린다
    let copy = cx.update(|cx| p.update(cx, |v, cx| v.edit_for_test("alpha", cx))).expect("사본");
    assert!(copy.starts_with(cx.read(scripts_ui::folder)), "{}", copy.display());
    assert_eq!(md_studio_scripts::load_manifest(&copy).unwrap().id, "alpha");
    assert_eq!(std::fs::read_to_string(&alpha).unwrap(), alpha_src, "원본 파일은 그대로");
    let s = shown(cx);
    let alphas: Vec<_> = s.iter().filter_map(|r| r.as_ref().err()).filter(|r| r.0 == "alpha").collect();
    assert!(alphas.len() == 1 && !alphas[0].2 && alphas[0].3 == copy, "사본만 보인다: {s:?}");
    let (picked, mine, _, _) = cx.read(|cx| p.read(cx).test_state(cx));
    assert_eq!((picked.as_deref(), mine), (Some("alpha"), vec!["alpha".to_string()]));
    // 사본은 내 플러그인과 같다: 실행 허락을 주지 않는다(처음 실행 때 확인)
    assert!(!cx.read(|cx| crate::ext::plugin_bench::is_trusted(&copy, cx)));
    // 같은 id 의 사본이 이미 있으면 [편집]은 그 사본을 연다(또 만들지 않는다)
    assert_eq!(cx.update(|cx| p.update(cx, |v, cx| v.edit_for_test("alpha", cx))), Some(copy.clone()));
    // 사본 삭제 = 사본을 휴지통으로, 원본이 다시 보인다(숨김 아님)
    assert_eq!(cx.update(|cx| p.update(cx, |v, cx| v.delete_for_test("alpha", cx))), Some("plugmgr.revert_body"));
    assert!(!copy.exists());
    let s = shown(cx);
    assert!(s.iter().any(|r| matches!(r, Err((id, _, true, _)) if id == "alpha")), "{s:?}");
    assert!(cx.read(|cx| ext(cx).scripts.hidden.is_empty()));
    // 기본 플러그인 삭제 = 설정에 숨김으로 적고 목록에서 뺀다(파일은 그대로). 모르는 id 는 그대로 둔다
    cx.update(|cx| crate::ext::ext_prefs::update_ext(cx, |e| e.scripts.hidden = vec!["other-version-only".into()]));
    assert_eq!(cx.update(|cx| p.update(cx, |v, cx| v.delete_for_test("beta", cx))), Some("plugmgr.hide_body"));
    assert!(builtin.path().join("beta.js").is_file());
    assert_eq!(cx.read(|cx| ext(cx).scripts.hidden.clone()), vec!["other-version-only".to_string(), "beta".to_string()]);
    let s = shown(cx);
    assert!(!s.iter().any(|r| matches!(r, Err((id, ..)) if id == "beta")) && !s.iter().any(|r| r.is_ok()), "숨긴 것과 빈 그룹 머리가 없다: {s:?}");
    assert!(cx.read(|cx| scripts_slots::slot_of("beta", cx)).is_some(), "칸은 남는다(다시 보이면 같은 단축키)");
    assert_eq!(cx.read(scripts_ui::hidden_count), 1);
    // 다시 보이기: 지금 있는 기본 플러그인의 숨김만 푼다
    cx.update(|cx| p.update(cx, |v, cx| v.unhide_for_test(cx)));
    assert_eq!(cx.read(|cx| ext(cx).scripts.hidden.clone()), vec!["other-version-only".to_string()]);
    assert_eq!(cx.read(scripts_ui::hidden_count), 0);
    assert!(shown(cx).iter().any(|r| matches!(r, Err((id, true, true, _)) if id == "beta")));
    // 내가 만든 플러그인 삭제 = 휴지통(완전 삭제 문구)
    let mine = cx.read(scripts_ui::folder).join("gamma.js");
    std::fs::write(&mine, "/**\n * @name 감마\n */\nsc.operation('run', async () => 1);\n").unwrap();
    cx.update(|cx| plugin_manager::show(None, cx));
    assert_eq!(cx.update(|cx| p.update(cx, |v, cx| v.delete_for_test("gamma", cx))), Some("scriptmgr.delete_body"));
    assert!(!mine.exists());
    scripts_ui::set_builtin_folder_for_test(None);
}
