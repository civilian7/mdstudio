//! 자료 묶음(2026-11-14, docs/71 11.10절): 기본 묶음 설치 → 템플릿·스니펫 목록에 바로 보임 → 묶음 단위 삭제(고친 파일은 묻는다) ·
//! 같은 이름 처리(건너뛰기 기본 / 덮어쓰기) · `.lumiplugin` 파일 설치(같은 진입) · 키맵 프리셋·교정표가 읽는 자리 · 매니저 구역 ·
//! 「자료 묶음 만들기」.

use super::*;
use crate::ext::data_pack::{self, Source};
use crate::ext::{data_pack_new, plugin_manager, plugin_package};
use md_studio_files::templates::Kind;
use md_studio_scripts::pack::{self, OnConflict};

/// 깃발이 꺼져 있는 판이므로 이 파일의 시험은 스레드 안에서 켠다(숨김 시험은 `hidden_tests` 쪽).
fn start_packs(cx: &mut TestAppContext) -> Harness {
    data_pack::enable_for_test();
    start(cx)
}

fn bundled(id: &str) -> pack::Pack {
    data_pack::bundled().into_iter().find(|p| p.meta.id == id).unwrap_or_else(|| panic!("기본 자료 묶음 {id}"))
}

fn names(kind: Kind, cx: &mut TestAppContext) -> Vec<(String, bool)> {
    cx.read(|cx| crate::templates_ui::load(kind, cx)).into_iter().map(|t| (t.name, t.user)).collect()
}

/// 기본 묶음 [설치](확인 상자 → Enter) → 템플릿·스니펫 고르는 목록에 바로 나오고 매니저 구역에 「설치됨」으로 골라진다.
/// 설치한 뒤 고친 파일이 있으면 삭제가 묻고(기본 = 고친 파일은 남기기), 나머지만 지운다.
#[gpui::test]
fn bundled_pack_installs_into_lists_and_is_removed_by_pack(cx: &mut TestAppContext) {
    let h = start_packs(cx);
    run_command(cx, &h, "tools.scripts");
    settle(cx, &h);
    let p = cx.read(plugin_manager::panel_for_test).expect("매니저");
    let (head, rows, _) = cx.read(|cx| p.read(cx).packs_for_test(cx));
    assert!(head && rows.is_empty(), "설치한 것이 없으면 구역은 접혀 있다: {rows:?}");
    cx.update(|cx| p.update(cx, |v, cx| v.pick_pack_for_test("meeting-report", cx)));
    let (_, rows, sel) = cx.read(|cx| p.read(cx).packs_for_test(cx));
    assert_eq!(rows.len(), data_pack::bundled().len());
    assert!(rows.iter().all(|r| !r.1) && sel.as_deref() == Some("meeting-report"), "{rows:?}");
    // 설치 전에는 목록에 없다
    assert!(!names(Kind::Document, cx).contains(&("월간 업무 보고".to_string(), true)));

    let pk = bundled("meeting-report");
    let f = cx.read(|cx| data_pack::facts(&pk, &data_pack::dirs(cx), &data_pack::records(cx)));
    assert!(f.instruction.contains("회의·보고 세트"), "{}", f.instruction);
    assert!(f.content.contains("템플릿 3개") && f.content.contains("스니펫 4개"), "{}", f.content);
    assert_eq!((f.conflicts, f.skipped, f.replaces.clone()), (0, 0, None));
    assert!(f.details.contains("월간 업무 보고") && !f.details.contains("→") && !f.details.contains(":\\"), "자세히 보기는 종류 · 이름 목록(경로 없음): {}", f.details);
    cx.update_window(h.window, |_, window, cx| data_pack::confirm(Source::Bundled, pk.clone(), window, cx)).unwrap();
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "설치 확인 상자");
    press(cx, &h, "enter");
    settle(cx, &h);
    assert!(names(Kind::Document, cx).contains(&("월간 업무 보고".to_string(), true)), "템플릿 목록에 바로");
    assert!(names(Kind::Snippet, cx).contains(&("참석자 표".to_string(), true)), "스니펫 목록에 바로");
    let rec = cx.read(|cx| data_pack::records(cx)).get("meeting-report").cloned().expect("설치 기록");
    assert_eq!((rec.source.as_str(), rec.files.len()), ("bundled", 7));
    let (_, rows, sel) = cx.read(|cx| p.read(cx).packs_for_test(cx));
    assert!(rows.contains(&("meeting-report".to_string(), true)) && sel.as_deref() == Some("meeting-report"), "{rows:?}");
    // 다시 설치하면 「바꿉니다」, 자기 파일은 겹침이 아니다
    let f = cx.read(|cx| data_pack::facts(&pk, &data_pack::dirs(cx), &data_pack::records(cx)));
    assert_eq!((f.conflicts, f.replaces.as_deref()), (0, Some("1.0.0")));

    // 하나를 고친 뒤 삭제 → 묻는다 → Enter(고친 파일은 남기기)
    let dirs = cx.read(data_pack::dirs);
    let changed = dirs.snippets.join("회의·보고").join("참석자 표.md");
    std::fs::write(&changed, "내가 고침").unwrap();
    std::fs::write(dirs.snippets.join("내 조각.md"), "x").unwrap();
    cx.update_window(h.window, |_, window, cx| data_pack::remove("meeting-report", window, cx)).unwrap();
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "고친 파일이 있어 묻는다");
    press(cx, &h, "enter");
    settle(cx, &h);
    assert_eq!(std::fs::read_to_string(&changed).unwrap(), "내가 고침", "고친 파일은 남는다");
    assert!(dirs.snippets.join("내 조각.md").is_file(), "묶음과 상관없는 내 파일은 그대로");
    assert!(!names(Kind::Document, cx).contains(&("월간 업무 보고".to_string(), true)), "묶음의 템플릿은 지워졌다");
    assert!(cx.read(|cx| data_pack::records(cx)).get("meeting-report").is_none());
    let (_, rows, _) = cx.read(|cx| p.read(cx).packs_for_test(cx));
    assert!(rows.contains(&("meeting-report".to_string(), false)), "다시 「설치 안 됨」 기본 묶음으로: {rows:?}");
}

/// 같은 이름(내용이 다른 내 파일)이 있으면 확인 상자에 라디오가 생기고 처음 선택은 건너뛰기(내 파일 그대로). 덮어쓰기를 고르면 바꾼다.
#[gpui::test]
fn same_names_are_skipped_by_default_and_overwritten_on_choice(cx: &mut TestAppContext) {
    let h = start_packs(cx);
    let dirs = cx.read(data_pack::dirs);
    let mine = dirs.snippets.join("글쓰기").join("저자 소개.md");
    std::fs::create_dir_all(mine.parent().unwrap()).unwrap();
    std::fs::write(&mine, "내 저자 소개").unwrap();
    let pk = bundled("writing");
    let f = cx.read(|cx| data_pack::facts(&pk, &data_pack::dirs(cx), &data_pack::records(cx)));
    assert_eq!(f.conflicts, 1);
    assert!(f.content.contains("저자 소개"), "{}", f.content);
    cx.update_window(h.window, |_, window, cx| data_pack::confirm(Source::Bundled, pk.clone(), window, cx)).unwrap();
    settle(cx, &h);
    press(cx, &h, "enter");
    settle(cx, &h);
    assert_eq!(std::fs::read_to_string(&mine).unwrap(), "내 저자 소개", "기본은 건너뛰기");
    let rec = cx.read(|cx| data_pack::records(cx)).get("writing").cloned().unwrap();
    assert_eq!(rec.files.len(), pk.items.len() - 1, "건너뛴 것은 이 묶음의 파일로 적지 않는다");
    // 덮어쓰기
    let rec = cx.update_window(h.window, |_, window, cx| data_pack::install_now(&Source::Bundled, &pk, OnConflict::Overwrite, window, cx)).unwrap().unwrap();
    assert_eq!(rec.files.len(), pk.items.len());
    assert_ne!(std::fs::read_to_string(&mine).unwrap(), "내 저자 소개");
}

/// `.lumiplugin` 자료 묶음은 플러그인과 같은 진입(설치 → 확인 상자)으로 들어오고, 키맵 프리셋 창·교정표 읽기에 바로 잡힌다.
/// 기본 묶음의 VS Code 배치는 거부되는 키가 없다.
#[gpui::test]
fn pack_file_installs_through_the_plugin_door_and_feeds_keymaps_and_corrections(cx: &mut TestAppContext) {
    let h = start_packs(cx);
    let out_dir = tempfile::tempdir().unwrap();
    let file = out_dir.path().join("tech-docs-1.0.0.lumiplugin");
    pack::write(&bundled("tech-docs"), &file).unwrap();
    cx.update_window(h.window, |_, window, cx| plugin_package::install_from(file.clone(), window, cx)).unwrap();
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "자료 묶음 확인 상자");
    press(cx, &h, "enter");
    settle(cx, &h);
    let rec = cx.read(|cx| data_pack::records(cx)).get("tech-docs").cloned().expect("설치 기록");
    assert_eq!(rec.source, "tech-docs-1.0.0.lumiplugin");
    // 내 키맵(자료 묶음이 풀어 두던 자리 — 앱 기본이 된 VS Code 배치를 다른 id 로 복사)이 프리셋 목록에 잡힌다
    let kdir = cx.read(|cx| data_pack::dirs(cx).keymaps);
    std::fs::create_dir_all(&kdir).unwrap();
    std::fs::write(kdir.join("mine.toml"), include_str!("../../resources/keymaps/vscode.toml").replace("id = \"vscode\"", "id = \"mine\"")).unwrap();
    let presets = cx.read(crate::manage::keymap_presets::presets);
    let vs = presets.iter().find(|p| p.preset.id == "mine").expect("내 배치가 프리셋 목록에");
    assert_eq!(presets.first().map(|p| p.preset.id.as_str()), Some("default"));
    let pv = cx.read(|cx| {
        use lumi_shell::keymap as km;
        km::preset::preview(lumi_shell::ActionRegistry::global(cx), &km::current_overrides(cx), vs, &km::menu_access_keys(cx))
    });
    assert!(pv.rejected.is_empty(), "거부된 키: {:?}", pv.rejected);
    assert!(!pv.changes.is_empty());
    assert!(names(Kind::Snippet, cx).contains(&("HTTP 상태 코드 표".to_string(), true)));

    // 교정표: 설치 전 0 → 설치 뒤 2(스크립트 실행 때 `lumimd.corrections.get` 이 읽는 자리)
    let dirs = cx.read(data_pack::dirs);
    assert!(pack::load_corrections(&dirs.corrections).is_empty());
    cx.update_window(h.window, |_, window, cx| data_pack::install_now(&Source::Bundled, &bundled("ko-spelling"), OnConflict::Skip, window, cx)).unwrap().unwrap();
    let tables = pack::load_corrections(&dirs.corrections);
    assert_eq!(tables.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["맞춤법 확장", "외래어 표기"]);
    assert!(tables.iter().all(|t| t.pairs.len() >= 40), "{:?}", tables.iter().map(|t| t.pairs.len()).collect::<Vec<_>>());
    // 코드가 든 묶음은 문서로도 플러그인으로도 들이지 않는다(오류 상자)
    let bad = out_dir.path().join("bad.lumiplugin");
    std::fs::write(&bad, "not a zip").unwrap();
    cx.update_window(h.window, |_, window, cx| plugin_package::install_from(bad.clone(), window, cx)).unwrap();
    settle(cx, &h);
    assert!(dialog_open(cx, &h));
    close_dialog(cx, &h);
}

/// 매니저: 목록 키(↓)가 플러그인 줄에서 자료 묶음 줄로 넘어가고, 묶음을 고르면 아래가 묶음 도구 줄로 바뀐다. 찾기는 묶음에도 걸린다.
#[gpui::test]
fn manager_pack_section_joins_list_keys_and_search(cx: &mut TestAppContext) {
    let empty = tempfile::tempdir().unwrap();
    crate::ext::scripts_ui::set_builtin_folder_for_test(Some(empty.path().to_path_buf()));
    let h = start_packs(cx);
    let mine = tempfile::tempdir().unwrap();
    std::fs::write(mine.path().join("one.js"), "/**\n * @name 하나\n */\nsc.operation('run', async () => 1);\n").unwrap();
    let folder = mine.path().display().to_string();
    cx.update(|cx| crate::ext::ext_prefs::update_ext(cx, move |e| e.scripts.folder = folder.clone()));
    run_command(cx, &h, "tools.scripts");
    settle(cx, &h);
    let p = cx.read(plugin_manager::panel_for_test).expect("매니저");
    cx.update(|cx| p.update(cx, |v, cx| v.collapse_all_for_test(false, cx)));
    cx.update(|cx| p.update(cx, |v, cx| v.pick_for_test("one", cx)));
    cx.update(|cx| p.update(cx, |v, cx| v.move_for_keys_test(1, cx)));
    let (_, rows, sel) = cx.read(|cx| p.read(cx).packs_for_test(cx));
    assert_eq!(sel.as_deref(), Some(rows[0].0.as_str()), "플러그인 다음 줄 = 첫 자료 묶음");
    assert_eq!(cx.read(|cx| p.read(cx).test_state(cx)).0, None, "묶음을 고르면 플러그인 선택은 비운다");
    frame(cx, &h);
    cx.update(|cx| p.update(cx, |v, cx| v.move_for_keys_test(-1, cx)));
    assert_eq!(cx.read(|cx| p.read(cx).test_state(cx)).0.as_deref(), Some("one"));
    cx.update_window(h.window, |_, window, cx| p.update(cx, |v, cx| v.search_for_test("맞춤법", window, cx))).unwrap();
    let (head, rows, _) = cx.read(|cx| p.read(cx).packs_for_test(cx));
    assert!(head && rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>() == ["ko-spelling"], "{rows:?}");
    crate::ext::scripts_ui::set_builtin_folder_for_test(None);
}

/// 「자료 묶음 만들기」: 내 것 뿌리의 항목을 종류별로 보이고(형식이 틀린 것은 체크 불가), 이름·ID·항목을 채워야 [만들기]가 눌린다.
#[gpui::test]
fn new_pack_form_lists_my_items_and_builds(cx: &mut TestAppContext) {
    let h = start_packs(cx);
    let dirs = cx.read(data_pack::dirs);
    std::fs::create_dir_all(dirs.templates.join("회의")).unwrap();
    std::fs::write(dirs.templates.join("회의").join("정기 회의.md"), "<!-- lumi:\n  name: 정기 회의록\n-->\n# {{커서}}\n").unwrap();
    std::fs::create_dir_all(&dirs.snippets).unwrap();
    std::fs::write(dirs.snippets.join("서명.md"), "— 홍길동").unwrap();
    std::fs::create_dir_all(&dirs.corrections).unwrap();
    std::fs::write(dirs.corrections.join("깨짐.csv"), "한 칸만\n").unwrap();
    cx.update_window(h.window, |_, window, cx| data_pack_new::open(window, cx)).unwrap();
    settle(cx, &h);
    let f = cx.read(data_pack_new::form_for_test).expect("양식");
    let (items, ready, why) = cx.read(|cx| f.read(cx).state_for_test(cx));
    assert_eq!(items, vec![("templates/회의/정기 회의.md".to_string(), false), ("snippets/서명.md".to_string(), false), ("corrections/깨짐.csv".to_string(), true)]);
    assert!(!ready && why.is_some());
    let set = |which: &str, text: &str, cx: &mut TestAppContext| {
        let input = cx.read(|cx| f.read(cx).input_for_test(which));
        let text = text.to_string();
        cx.update_window(h.window, |_, window, cx| input.update(cx, |s, cx| s.set_value(text, window, cx))).unwrap();
    };
    set("name", "회의 세트", cx);
    let (_, ready, why) = cx.read(|cx| f.read(cx).state_for_test(cx));
    assert!(!ready && why.is_some(), "한글 이름은 ID 를 제안하지 못한다 — ID 를 적어야");
    set("id", "meeting-set", cx);
    let (_, ready, _) = cx.read(|cx| f.read(cx).state_for_test(cx));
    assert!(!ready, "항목을 하나 이상");
    cx.update(|cx| f.update(cx, |v, cx| v.check_for_test(0, true, cx)));
    cx.update(|cx| f.update(cx, |v, cx| v.check_for_test(1, true, cx)));
    let (_, ready, why) = cx.read(|cx| f.read(cx).state_for_test(cx));
    assert!(ready, "{why:?}");
    let built = cx.read(|cx| f.read(cx).build_for_test(cx)).unwrap();
    assert_eq!(built.items.iter().map(|i| i.path_in_pack()).collect::<Vec<_>>(), ["templates/회의/정기 회의.md", "snippets/서명.md"]);
    assert_eq!(built.items[0].name, "정기 회의록");
    close_dialog(cx, &h);
}

/// VS Code 배치는 앱 기본 프리셋이다(2026-11-14): 거부되는 키가 없다.
#[gpui::test]
fn vscode_keymap_is_a_builtin_preset_without_rejections(cx: &mut TestAppContext) {
    let _h = start(cx);
    let presets = cx.read(crate::manage::keymap_presets::presets);
    let vs = presets.iter().find(|p| p.preset.id == "vscode").expect("기본 프리셋");
    let pv = cx.read(|cx| {
        use lumi_shell::keymap as km;
        km::preset::preview(lumi_shell::ActionRegistry::global(cx), &km::current_overrides(cx), vs, &km::menu_access_keys(cx))
    });
    assert!(pv.rejected.is_empty(), "거부된 키: {:?}", pv.rejected);
    assert!(!pv.changes.is_empty());
}

/// 깃발이 꺼진 판(기본): 매니저에 자료 묶음 구역이 없고, `kind = "pack"` 파일은 풀지 않고 안내만 한다. 기본 자료는 앱 기본으로 들어가 있다.
#[gpui::test]
fn hidden_by_default_manager_has_no_pack_section_and_pack_files_are_refused(cx: &mut TestAppContext) {
    assert!(!data_pack::ENABLED && !data_pack::enabled());
    let h = start(cx);
    run_command(cx, &h, "tools.scripts");
    settle(cx, &h);
    let p = cx.read(plugin_manager::panel_for_test).expect("매니저");
    let (head, rows, _) = cx.read(|cx| p.read(cx).packs_for_test(cx));
    assert!(!head && rows.is_empty(), "구역도 줄도 없다: {head} {rows:?}");
    // 묶음 파일: 안내 상자만, 설치 기록·파일 없음
    let out_dir = tempfile::tempdir().unwrap();
    let file = out_dir.path().join("writing-1.0.0.lumiplugin");
    pack::write(&bundled("writing"), &file).unwrap();
    cx.update_window(h.window, |_, window, cx| plugin_package::install_from(file.clone(), window, cx)).unwrap();
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "안내 상자");
    close_dialog(cx, &h);
    assert!(cx.read(|cx| data_pack::records(cx)).get("writing").is_none());
    assert!(!names(Kind::Document, cx).iter().any(|n| n.1), "내 것으로 풀린 템플릿 없음");
    // 기본 묶음 내용물은 앱 기본 자료에 있다
    let docs = names(Kind::Document, cx);
    let snips = names(Kind::Snippet, cx);
    for n in ["월간 업무 보고", "개발 일지 (하루)", "CLI 도구 사용법", "뉴스레터"] {
        assert!(docs.contains(&(n.to_string(), false)), "기본 템플릿 {n}");
    }
    for n in ["참석자 표", "TIL", "HTTP 상태 코드 표", "저자 소개"] {
        assert!(snips.contains(&(n.to_string(), false)), "기본 스니펫 {n}");
    }
}
