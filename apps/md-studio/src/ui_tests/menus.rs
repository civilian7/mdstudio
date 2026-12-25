//! 메뉴 막대·문맥 메뉴: 패닉 없이 모두 만들어지고, 같은 단계의 접근 키가 겹치지 않으며, 놓인 명령마다 접근 키가 있다
//! (숫자로 시작하는 동적 항목 — 최근 파일·작업 영역 — 은 그 숫자). ko·en 둘 다.

use std::collections::BTreeMap;

use super::*;
#[allow(unused_imports)]
use gpui::AppContext as _;

/// 한 메뉴(모양 목록: 하위 메뉴는 `[제목]` 뒤 두 칸 들여쓰기, 흐림은 끝 ` ~`)의 접근 키 문제.
fn access_key_problems(menu: &str, shape: &[String], out: &mut Vec<String>) {
    let mut seen: BTreeMap<(usize, char), String> = BTreeMap::new();
    for raw in shape {
        let depth = raw.len() - raw.trim_start().len();
        let item = raw.trim_start();
        if item == "---" || item == "?" {
            continue;
        }
        if item.starts_with('[') {
            // 하위 메뉴 제목: 이 단계의 키로 세고, 그 아래는 새로 센다
            seen.retain(|(d, _), _| *d <= depth);
        }
        let name = item.trim_start_matches('[').trim_end_matches(']').trim_end_matches(" ~");
        match access_key_of(name) {
            Some(k) => {
                if let Some(prev) = seen.insert((depth, k), name.to_string()) {
                    out.push(format!("{menu}: {k} 겹침 — {prev} / {name}"));
                }
            }
            None if name.chars().next().is_some_and(|c| c.is_ascii_digit()) => {}
            None => out.push(format!("{menu}: 접근 키 없음 — {name}")),
        }
    }
}

/// 메뉴 막대 이름끼리의 접근 키(Alt+글자)도 겹치지 않아야 한다.
fn top_level_problems(menus: &[(String, Vec<(String, bool)>)], out: &mut Vec<String>) {
    let mut seen: BTreeMap<char, String> = BTreeMap::new();
    for (name, _) in menus {
        match access_key_of(name) {
            Some(k) => {
                if let Some(prev) = seen.insert(k, name.clone()) {
                    out.push(format!("메뉴 막대: {k} 겹침 — {prev} / {name}"));
                }
            }
            None => out.push(format!("메뉴 막대: 접근 키 없음 — {name}")),
        }
    }
}

/// 메뉴 막대(문서 있음·없음)와 모든 팝업 묶음의 모양을 모은다.
fn all_shapes(cx: &mut TestAppContext, check: &dyn Fn(&str, &[String], &mut Vec<String>)) -> (Vec<String>, Vec<(String, Vec<String>)>) {
    let h = start(cx);
    cx.update(lumi_shell::refresh_menus);
    frame(cx, &h);
    let mut problems = Vec::new();
    let mut shapes: Vec<(String, Vec<String>)> = Vec::new();
    let menus = app_menus(cx);
    top_level_problems(&menus, &mut problems);
    for (top, items) in menus {
        let shape: Vec<String> = items.into_iter().map(|(n, _)| n).collect();
        check(&top, &shape, &mut problems);
        shapes.push((top, shape));
    }
    let groups = cx.read(|cx| lumi_shell::ActionRegistry::global(cx).popup_groups());
    assert!(!groups.is_empty(), "팝업 묶음 없음");
    for g in groups {
        let shape = popup_shape(cx, &g);
        check(&g, &shape, &mut problems);
        shapes.push((g, shape));
    }
    (problems, shapes)
}

fn report(problems: &[String], shapes: &[(String, Vec<String>)]) -> String {
    let bad: Vec<String> = shapes
        .iter()
        .filter(|(m, _)| problems.iter().any(|p| p.starts_with(&format!("{m}:"))))
        .map(|(m, s)| format!("{m}:\n  {}", s.join("\n  ")))
        .collect();
    format!("{}개:\n{}\n\n{}", problems.len(), problems.join("\n"), bad.join("\n"))
}

/// 구분선이 맨 앞·맨 끝이거나 둘이 잇달아 있으면(빈 묶음) 문제.
fn separator_problems(menu: &str, shape: &[String], out: &mut Vec<String>) {
    let mut prev_sep_or_start: Vec<bool> = vec![true]; // 단계마다: 앞이 구분선이거나 시작
    for raw in shape {
        let depth = (raw.len() - raw.trim_start().len()) / 2;
        prev_sep_or_start.truncate(depth + 1);
        while prev_sep_or_start.len() < depth + 1 {
            prev_sep_or_start.push(true);
        }
        let sep = raw.trim() == "---";
        if sep && prev_sep_or_start[depth] {
            out.push(format!("{menu}: 빈 묶음(구분선이 맨 앞이거나 잇달아) — {}번째 단계", depth));
        }
        prev_sep_or_start[depth] = sep;
    }
    if shape.last().is_some_and(|l| l.trim() == "---") {
        out.push(format!("{menu}: 구분선으로 끝남"));
    }
}

#[gpui::test]
fn every_menu_and_popup_item_has_a_unique_access_key(cx: &mut TestAppContext) {
    let (problems, shapes) = all_shapes(cx, &|menu, shape, problems| {
        access_key_problems(menu, shape, problems);
        separator_problems(menu, shape, problems);
    });
    assert!(problems.is_empty(), "접근 키 문제 {}", report(&problems, &shapes));
}

/// 영어 UI: 접근 키는 영어 이름 안 글자다(`Find(&S)` 처럼 괄호가 붙는 꼴은 영어 메뉴에 없다). 겹침·누락 규칙은 같다.
#[gpui::test]
fn english_access_keys_are_letters_inside_the_name(cx: &mut TestAppContext) {
    // 스토어 판: 메뉴 항목이 zip 판보다 하나 많다(`help.store_update`) — 한국어 쪽 검사는 zip 판으로 돈다
    let _store = crate::package::set_desktop_integration_for_test(false);
    lumi_i18n::set_thread_locale(Some("en"));
    let check = |menu: &str, shape: &[String], problems: &mut Vec<String>| {
        access_key_problems(menu, shape, problems);
        for raw in shape {
            let name = raw.trim_start().trim_start_matches('[').trim_end_matches(']').trim_end_matches(" ~");
            let body = name.split("(&").next().unwrap_or(name);
            if name.contains("(&") && body.chars().any(|c| c.is_ascii_alphabetic()) {
                problems.push(format!("{menu}: 이름 밖 접근 키 — {name}"));
            }
        }
    };
    let (problems, shapes) = all_shapes(cx, &check);
    lumi_i18n::set_thread_locale(None);
    assert!(problems.is_empty(), "영어 접근 키 문제 {}", report(&problems, &shapes));
}

/// 메뉴 막대 길이·깊이(docs/79): 한 메뉴·하위 메뉴마다 항목(구분선 뺌) 20개 이하, 하위 메뉴는 2단까지(하위 메뉴 안 하위 메뉴 없음).
#[gpui::test]
fn menu_bar_menus_are_short_and_shallow(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(lumi_shell::refresh_menus);
    frame(cx, &h);
    let mut problems = Vec::new();
    for (top, items) in app_menus(cx) {
        // 단계별 항목 수: (깊이, 하위 메뉴 이름) → 수
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut path: Vec<String> = vec![top.clone()];
        for (raw, _) in &items {
            let depth = (raw.len() - raw.trim_start().len()) / 2;
            path.truncate(depth + 1);
            let item = raw.trim_start();
            if item == "---" {
                continue;
            }
            *counts.entry(path.join(" > ")).or_default() += 1;
            if item.starts_with('[') {
                if depth >= 1 {
                    problems.push(format!("{top}: 3단 하위 메뉴 — {}", path.join(" > ")));
                }
                path.push(item.trim_start_matches('[').trim_end_matches(']').to_string());
            }
        }
        for (menu, n) in counts {
            if n > 20 {
                problems.push(format!("{menu}: 항목 {n}개(20개 넘음)"));
            }
        }
    }
    assert!(problems.is_empty(), "메뉴 길이·깊이 문제: {problems:#?}");
}

/// 메뉴 검토(docs/79, 2026-11-08 권장안) 결과가 메뉴 막대에 그대로 있다: 막대 차례, 인쇄·폴더 열기·보기 형태·탭 그룹 ▸ 자리,
/// 뺀 항목(주 도구 모음 밴드·비교 셋·사용자 지정 ▸)은 없다.
#[gpui::test]
fn menu_review_layout_holds(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(lumi_shell::refresh_menus);
    frame(cx, &h);
    let menus = app_menus(cx);
    let plain = |s: &str| s.replace('&', "").split('(').next().unwrap_or("").trim().to_string();
    let bar: Vec<String> = menus.iter().map(|(n, _)| plain(n)).collect();
    assert_eq!(bar, ["파일", "편집", "검색", "서식", "보기", "도구", "창", "도움말"], "메뉴 막대 차례");
    let names = |top: &str| -> Vec<String> {
        menus.iter().find(|(n, _)| plain(n) == top).map(|(_, items)| items.iter().map(|(n, _)| n.replace('&', "")).collect()).unwrap_or_default()
    };
    let has = |top: &str, want: &str| names(top).iter().any(|n| n.trim_start().starts_with(want));
    assert!(has("파일", "내보내기") && has("파일", "폴더 열기"), "파일: {:?}", names("파일"));
    assert!(!has("파일", "PDF로 열어 인쇄") && !has("파일", "TextPack"), "인쇄·TextPack 별도 메뉴는 없다(내보내기 창으로 통합): {:?}", names("파일"));
    let view = names("보기");
    assert!(view.first().is_some_and(|n| n.starts_with("[보기 형태")), "보기 맨 위 = 보기 형태 ▸: {view:?}");
    assert!(has("보기", "보기 형태 전환") && has("보기", "편집기 도구 모음 사용자 지정") && has("보기", "[편집기 도구 모음"), "보기: {view:?}");
    for gone in ["비교:", "[사용자 지정", "활동 바 사용자 지정"] {
        assert!(!view.iter().any(|n| n.trim_start().starts_with(gone)), "보기에서 뺌 — {gone}: {view:?}");
    }
    // 편집기 도구 모음 ▸ = 편집기 밴드만
    let bands = crate::bands::BANDS.iter().filter(|b| b.editor).count();
    let start_ix = view.iter().position(|n| n.starts_with("[편집기 도구 모음")).unwrap();
    let in_toolbars = view[start_ix + 1..].iter().take_while(|n| n.starts_with("  ")).filter(|n| n.trim() != "---").count();
    assert_eq!(in_toolbars, bands, "편집기 도구 모음 ▸: {view:?}");
    let window = names("창");
    // 「탭 그룹 ▸」 하위 메뉴는 없앴다(2026-11-13) — 나누기 둘만 창 맨 위에 바로
    assert!(window.first().is_some_and(|n| n.starts_with("탭 그룹을 오른쪽에 나누기")) && !window.iter().any(|n| n.starts_with('[') || n.contains("합치기")), "{window:?}");
    assert!(has("도구", "문제 자동 수정") && has("검색", "찾기") && !has("검색", "찾기..."), "이름");
}

/// 문서가 없을 때(모두 닫은 뒤)도 메뉴가 패닉 없이 다시 만들어지고, 문서가 필요한 명령은 흐려진다.
#[gpui::test]
fn menus_rebuild_without_documents(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "file.close");
    settle(cx, &h);
    assert_eq!(tab_count(cx), 0, "빈 새 문서는 묻지 않고 닫힌다");
    cx.update(lumi_shell::refresh_menus);
    frame(cx, &h);
    let file = app_menus(cx).into_iter().find(|(n, _)| n.contains("파일")).expect("파일 메뉴").1;
    let save = file.iter().find(|(n, _)| n.starts_with("저장(")).expect("저장 항목");
    assert!(save.1, "문서가 없으면 저장이 흐려진다: {file:?}");
    for g in cx.read(|cx| lumi_shell::ActionRegistry::global(cx).popup_groups()) {
        let _ = popup_shape(cx, &g);
    }
}

/// 접근 키 표(묶음 → 명령 ID·이름)를 찍는다: `묶음<TAB>ID<TAB>이름`. 하위 메뉴는 `menu:<경로>`. 접근 키 풀이 도구용.
#[test]
#[ignore]
fn dump_access_key_table() {
    process_setup();
    for (l, n, t) in lumi_shell::SHELL_CATALOGS {
        lumi_i18n::global().add_ftl(l, n, t).unwrap();
    }
    let reg = build_registry().unwrap();
    for locale in ["ko", "en"] {
        lumi_i18n::set_thread_locale(Some(locale));
        let tr = lumi_i18n::global();
        for path in reg.menu_paths() {
            let parent = path.rsplit_once('/').map_or("<bar>".to_string(), |(p, _)| p.to_string());
            eprintln!("{locale}\t{parent}\tmenu:{path}\t{}", reg.menu_bar_label(&path, tr));
        }
        for s in reg.specs() {
            for p in s.menu_placements() {
                eprintln!("{locale}\t{}\t{}\t{}", p.path, s.id(), reg.menu_label(s.id(), tr));
            }
            for p in s.popup_placements() {
                eprintln!("{locale}\tpopup:{}\t{}\t{}", p.path, s.id(), reg.menu_label(s.id(), tr));
            }
        }
    }
    lumi_i18n::set_thread_locale(None);
}

/// 메뉴 검토용 표: `묶음<TAB>순서<TAB>ID<TAB>이름<TAB>키` (ko). `cargo test -p md-studio --bin MDStudio dump_menu_review -- --ignored --nocapture`
#[test]
#[ignore]
fn dump_menu_review() {
    process_setup();
    for (l, n, t) in lumi_shell::SHELL_CATALOGS {
        lumi_i18n::global().add_ftl(l, n, t).unwrap();
    }
    let reg = build_registry().unwrap();
    lumi_i18n::set_thread_locale(Some("ko"));
    let tr = lumi_i18n::global();
    for path in reg.menu_paths() {
        println!("MENU\t{path}\t{}", reg.menu_bar_label(&path, tr));
    }
    for s in reg.specs() {
        let keys: Vec<String> = s.keys().iter().map(|k| format!("{:?}", k)).collect();
        for p in s.menu_placements() {
            println!("ITEM\t{}\t{}\t{}\t{}\t{}", p.path, p.order, s.id(), reg.menu_label(s.id(), tr), keys.join(" | "));
        }
    }
    lumi_i18n::set_thread_locale(None);
}

/// 메뉴 모양 덤프(검토용): `cargo test -p md-studio --bin MDStudio dump_menu_shapes -- --ignored --nocapture`
#[gpui::test]
#[ignore]
fn dump_menu_shapes(cx: &mut TestAppContext) {
    let (_, shapes) = all_shapes(cx, &|_, _, _| {});
    for (m, s) in shapes {
        eprintln!("MENUSHAPE {m}:\n  {}", s.join("\n  "));
    }
}

/// 발견성 점검(검토용): 메뉴 막대·도구 모음 어디에도 없는 명령(키·팔레트로만 닿는 것)을 뽑는다.
/// `cargo test -p md-studio --bin MDStudio dump_hidden_commands -- --ignored --nocapture`
#[gpui::test]
#[ignore]
fn dump_hidden_commands(cx: &mut TestAppContext) {
    let _h = start(cx);
    let rows = cx.read(|cx| {
        let reg = lumi_shell::ActionRegistry::global(cx);
        let mut v: Vec<String> = Vec::new();
        for s in reg.specs() {
            let in_menu = s.menu_placements().next().is_some();
            let in_popup = !s.popup_placements().is_empty();
            let tb = s.is_toolbar_candidate();
            if !in_menu {
                let keys: Vec<String> = s.keys().iter().map(|k| format!("{k:?}")).collect();
                v.push(format!("HIDDEN {} popup={} toolbar={} keys={}", s.id(), in_popup, tb, keys.join(",")));
            }
        }
        v
    });
    for r in rows {
        eprintln!("{r}");
    }
}

/// 메뉴 지도: 메뉴 막대와 문맥 메뉴에 **어떤 명령이 어느 자리에 놓였는지**를 한 파일(`src/ui_tests/menu_map.txt`)에 적어 두고
/// 지금 레지스트리와 견준다. 명령의 자리는 모듈의 `.menu()`·`menu_layout`·`bands` 등 여러 곳이 차례로 정하므로(2026-11-11
/// 구조 검토), 「이 명령이 어디 나오나」는 이 파일을 보면 된다 — 자리를 바꾸면 이 시험이 달라진 줄을 보여 준다.
/// 일부러 바꿨으면 `MDSTUDIO_UPDATE_MENU_MAP=1 cargo test -p md-studio menu_map` 으로 파일을 다시 쓴다.
/// 파일은 스토어 판(패키지 실행) 자리다 — zip 판은 [`zip_menu_map_differs_only_by_the_store_update_item`].
#[gpui::test]
fn menu_map_matches_the_registry(cx: &mut TestAppContext) {
    let _store = crate::package::set_desktop_integration_for_test(false);
    let _h = start(cx);
    let now = menu_map(cx);
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui_tests/menu_map.txt");
    if std::env::var_os("MDSTUDIO_UPDATE_MENU_MAP").is_some() {
        std::fs::write(&file, &now).unwrap();
        return;
    }
    let saved = std::fs::read_to_string(&file).unwrap_or_default().replace("\r\n", "\n");
    if saved != now {
        let (a, b): (Vec<&str>, Vec<&str>) = (saved.lines().collect(), now.lines().collect());
        let gone: Vec<&&str> = a.iter().filter(|l| !b.contains(l)).take(20).collect();
        let new: Vec<&&str> = b.iter().filter(|l| !a.contains(l)).take(20).collect();
        panic!("메뉴 자리가 메뉴 지도와 다르다(일부러 바꿨으면 MDSTUDIO_UPDATE_MENU_MAP=1 로 다시 쓴다)\n없어진 줄: {gone:#?}\n새 줄: {new:#?}");
    }
}

/// zip 판(패키지 밖 실행)의 메뉴는 스토어 판 지도에서 스토어 업데이트 항목 자리가 앱 안 업데이트 확인으로 바뀐 것이다(`package::desktop_integration`).
#[gpui::test]
fn zip_menu_map_differs_only_by_the_store_update_item(cx: &mut TestAppContext) {
    let _zip = crate::package::set_desktop_integration_for_test(true);
    let _h = start(cx);
    let store = include_str!("menu_map.txt").replace("\r\n", "\n");
    let expected: Vec<String> = store.lines().map(|l| l.replace(" help.store_update", " help.check_update")).collect();
    assert_eq!(menu_map(cx).lines().collect::<Vec<_>>(), expected);
}

/// 지금 레지스트리의 메뉴 지도 글.
fn menu_map(cx: &mut TestAppContext) -> String {
    cx.read(|cx| {
        let reg = lumi_shell::ActionRegistry::global(cx);
        let mut out = String::from("# 메뉴 막대: 메뉴 경로 [부모 안 순서] / 순서 명령\n");
        let mut bar: BTreeMap<String, Vec<(u32, String)>> = reg.menu_paths().into_iter().map(|p| (p, Vec::new())).collect();
        let mut popups: BTreeMap<String, Vec<(u32, String)>> = BTreeMap::new();
        for s in reg.specs() {
            for m in s.menu_placements() {
                bar.entry(m.path.clone()).or_default().push((m.order, s.id().to_string()));
            }
            for m in s.popup_placements() {
                popups.entry(m.path.clone()).or_default().push((m.order, s.id().to_string()));
            }
        }
        for (path, mut items) in bar {
            items.sort();
            let order = reg.menu_path_order(&path).map_or("-".to_string(), |o| o.to_string());
            out.push_str(&format!("{path} [{order}]\n"));
            for (o, id) in items {
                out.push_str(&format!("  {o} {id}\n"));
            }
        }
        out.push_str("# 문맥 메뉴: 묶음 경로 / 순서 명령\n");
        for (path, mut items) in popups {
            items.sort();
            out.push_str(&format!("{path}\n"));
            for (o, id) in items {
                out.push_str(&format!("  {o} {id}\n"));
            }
        }
        out
    })
}

/// 메뉴 막대의 항목에는 아이콘이 있다(2026-11-13 사용자): 켜고 끄는 체크 항목이 아닌데 아이콘이 없는 항목이 없어야 한다.
/// 하위 메뉴 머리(「제목 ▸」 등)와 체크 항목(체크 표시 자리)은 예외. 창 메뉴의 열린 문서 목록·최근 파일은 이름이 곧 내용이라 예외.
#[gpui::test]
fn menu_bar_commands_have_icons(cx: &mut TestAppContext) {
    // 스토어 판: 메뉴 항목이 zip 판보다 하나 많다(`help.store_update`)
    let _store = crate::package::set_desktop_integration_for_test(false);
    let _h = start(cx);
    let missing: Vec<String> = cx.read(|cx| {
        let reg = lumi_shell::ActionRegistry::global(cx);
        let mut out: Vec<String> = reg
            .specs()
            .iter()
            .filter(|s| s.menu_placements().next().is_some() && s.icon_name().is_none() && s.checked_fn().is_none())
            .map(|s| s.id().to_string())
            .filter(|id| !id.starts_with("window.doc_") && !id.starts_with("file.recent_"))
            .collect();
        out.sort();
        out
    });
    assert!(missing.is_empty(), "아이콘 없는 메뉴 항목 {}개: {missing:?}", missing.len());
}
