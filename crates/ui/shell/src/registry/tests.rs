use std::collections::BTreeMap;

use gpui_kit::{Menu, MenuItem};

use super::*;

gpui_kit::actions!(lumi_shell_registry_test, [First, Second, Third, Fourth]);

/// 시험용 문구 표: 현재 언어 → 폴백 언어 순서로 찾는다(`lumi_i18n::I18n`과 같은 규칙).
struct Table {
    active: BTreeMap<&'static str, &'static str>,
    fallback: BTreeMap<&'static str, &'static str>,
}

impl Translate for Table {
    fn has(&self, key: &str) -> bool {
        self.active.contains_key(key) || self.fallback.contains_key(key)
    }
    fn tr(&self, key: &str) -> String {
        self.active
            .get(key)
            .or_else(|| self.fallback.get(key))
            .map(|s| s.to_string())
            .unwrap_or_else(|| key.to_string())
    }
}

fn table() -> Table {
    Table {
        active: BTreeMap::from([
            ("menu.file", "파일"),
            ("menu.view", "보기"),
            ("menu.view.appearance", "모양"),
            ("action.file.first", "첫째"),
            ("action.view.second", "둘째"),
        ]),
        fallback: BTreeMap::from([
            ("menu.file", "File"),
            ("menu.view", "View"),
            ("action.file.first", "First"),
            ("action.view.second", "Second"),
            ("action.view.third", "Third"),
        ]),
    }
}

fn registry() -> ActionRegistry {
    let mut reg = ActionRegistry::new();
    reg.add_menu("file", 100).unwrap();
    reg.add_menu("view", 200).unwrap();
    reg.add_menu("view/appearance", 150).unwrap();
    reg.add_menu("empty", 300).unwrap();
    reg.register(
        ActionSpec::new("file.first", First)
            .key("secondary-shift-p")
            .key("ctrl-k ctrl-s")
            .menu("file", 100),
    )
    .unwrap();
    reg.register(
        ActionSpec::new("view.second", Second)
            .key_in("alt-1", "Workbench")
            .menu("view", 120),
    )
    .unwrap();
    reg.register(ActionSpec::new("view.third", Third).menu("view/appearance", 100))
        .unwrap();
    reg.register(
        ActionSpec::new("view.fourth", Fourth)
            .menu("view", 210)
            .hidden_in_palette(),
    )
    .unwrap();
    reg
}

fn menu_names(menu: &Menu) -> Vec<String> {
    menu.items
        .iter()
        .map(|item| match item {
            MenuItem::Separator => "---".to_string(),
            MenuItem::Submenu(m) => format!("[{}]", m.name),
            MenuItem::Action { name, .. } => name.to_string(),
            MenuItem::SystemMenu(_) => "system".to_string(),
        })
        .collect()
}

#[test]
fn registers_and_looks_up_by_id() {
    let reg = registry();
    assert_eq!(reg.len(), 4);
    let ids: Vec<&str> = reg.ids().map(|s| s.as_ref()).collect();
    assert_eq!(
        ids,
        ["file.first", "view.second", "view.third", "view.fourth"]
    );

    let spec = reg.get("view.second").unwrap();
    assert_eq!(spec.title_key(), "action.view.second");
    assert!(spec.action().partial_eq(&Second));
    assert!(reg.get("view.nothing").is_none());

    let built = reg.build_action("file.first").unwrap();
    assert!(built.partial_eq(&First));
    assert_eq!(
        reg.build_action("x.y").unwrap_err(),
        RegistryError::UnknownId("x.y".into())
    );

    // 액션 값 → ID (메뉴·단축키로 들어온 액션의 ID 기록)
    assert_eq!(reg.id_of(&Third).map(|s| s.as_ref()), Some("view.third"));
}

#[test]
fn rejects_bad_registrations() {
    let mut reg = registry();
    assert_eq!(
        reg.register(ActionSpec::new("file.first", Second))
            .unwrap_err(),
        RegistryError::DuplicateId("file.first".into())
    );
    for bad in [
        "first",
        "File.first",
        "file..first",
        "file.first-x",
        ".file",
    ] {
        assert_eq!(
            reg.register(ActionSpec::new(bad, First)).unwrap_err(),
            RegistryError::InvalidId(bad.into())
        );
    }
    assert!(matches!(
        reg.register(ActionSpec::new("file.bad_key", First).key("ctrl-foo-p")),
        Err(RegistryError::InvalidKey { .. })
    ));
    assert!(matches!(
        reg.register(ActionSpec::new("file.bad_context", First).key_in("ctrl-1", "a &&")),
        Err(RegistryError::InvalidContext { .. })
    ));
    assert!(matches!(
        reg.register(ActionSpec::new("file.bad_menu", First).menu("tools", 100)),
        Err(RegistryError::UnknownMenu { .. })
    ));
    assert_eq!(
        reg.add_menu("file", 1).unwrap_err(),
        RegistryError::DuplicateMenu("file".into())
    );
    assert!(matches!(
        reg.add_menu("tools/sub", 1),
        Err(RegistryError::UnknownMenu { .. })
    ));
    // 실패한 등록은 아무것도 남기지 않는다.
    assert_eq!(reg.len(), 4);
}

#[test]
fn generates_key_bindings() {
    let reg = registry();
    let bindings = reg.key_bindings();
    assert_eq!(bindings.len(), 3);

    let first: Vec<_> = bindings
        .iter()
        .filter(|b| b.action().partial_eq(&First))
        .collect();
    assert_eq!(first.len(), 2);
    assert_eq!(first[0].keystrokes().len(), 1);
    // `secondary`는 macOS에서 Cmd, 그 밖에서 Ctrl
    let m = first[0].keystrokes()[0].inner().modifiers;
    assert!(m.shift);
    if cfg!(target_os = "macos") {
        assert!(m.platform);
    } else {
        assert!(m.control);
    }
    assert_eq!(first[1].keystrokes().len(), 2, "두 타 단축키");

    let second = bindings
        .iter()
        .find(|b| b.action().partial_eq(&Second))
        .unwrap();
    assert!(second.predicate().is_some(), "문맥 단축키");
}

#[test]
fn generates_menus_with_groups_and_submenus() {
    let reg = registry();
    let tr = table();
    let menus = reg.build_menus(&tr, &|spec| spec.id().as_ref() == "view.third");

    // 항목 없는 메뉴(empty)는 빠지고, 최상위는 add_menu 순서.
    let names: Vec<&str> = menus.iter().map(|m| m.name.as_ref()).collect();
    assert_eq!(names, ["파일", "보기"]);
    assert_eq!(menu_names(&menus[0]), ["첫째"]);

    // 보기: 둘째(120) → 하위 메뉴 모양(150) → 구분선(백의 자리 1 → 2) → 넷째(210)
    assert_eq!(
        menu_names(&menus[1]),
        ["둘째", "[모양]", "---", "view.fourth"]
    );
    let MenuItem::Submenu(appearance) = &menus[1].items[1] else {
        panic!("하위 메뉴")
    };
    // 한국어에 없으면 영어
    assert_eq!(menu_names(appearance), ["Third"]);
    let MenuItem::Action {
        checked, action, ..
    } = &appearance.items[0]
    else {
        panic!("액션")
    };
    assert!(*checked);
    assert!(action.partial_eq(&Third));
}

/// 동적 이름: 이름을 바꾸고(`&`는 접근 키 표시로 바꾸지 않는다), `Some(None)`이면 뺀다.
#[test]
fn dynamic_labels_replace_or_hide_items() {
    let reg = registry();
    let tr = table();
    let label = |spec: &ActionSpec| match spec.id().as_ref() {
        "file.first" => Some(Some("1 a&b.sql".to_string())),
        "view.second" => Some(None),
        _ => None,
    };
    let menus = reg.build_menus_dynamic(&tr, &|_| false, &|_| true, &label, false);
    assert_eq!(menu_names(&menus[0]), ["1 a&b.sql"]);
    assert_eq!(menu_names(&menus[1])[0], "[모양]", "숨긴 항목은 빠진다");
    let menus = reg.build_menus_dynamic(&tr, &|_| false, &|_| true, &label, true);
    assert_eq!(menu_names(&menus[0]), ["&1 a&&b.sql"], "첫 숫자가 접근 키, 이름의 &는 &&");
}

/// 동적 이름이 숫자로 시작하지 않으면 문구 카탈로그의 접근 키(`<키>.key`)를 쓴다(창 메뉴 "창 목록...").
#[test]
fn dynamic_labels_without_digit_use_catalog_access_key() {
    let reg = registry();
    let mut tr = table();
    tr.active.insert("action.file.first.key", "W");
    let label = |spec: &ActionSpec| (spec.id().as_ref() == "file.first").then(|| Some("창 목록...".to_string()));
    let menus = reg.build_menus_dynamic(&tr, &|_| false, &|_| true, &label, true);
    assert_eq!(menu_names(&menus[0]), ["창 목록(&W)..."]);
}

#[test]
fn title_falls_back_to_english_then_id() {
    let reg = registry();
    let tr = table();
    assert_eq!(reg.title("file.first", &tr), "첫째");
    assert_eq!(
        reg.title("view.third", &tr),
        "Third",
        "한국어에 없으면 영어"
    );
    assert_eq!(
        reg.title("view.fourth", &tr),
        "view.fourth",
        "어디에도 없으면 ID"
    );
    assert_eq!(reg.menu_title("view/appearance", &tr), "모양");
    assert_eq!(reg.menu_title("empty", &tr), "empty");
}

#[test]
fn title_uses_lumi_i18n_catalogs() {
    let i18n = lumi_i18n::I18n::with_shared("ko");
    i18n.add_ftl("ko", "t.ftl", "action-file-first = 첫째\n")
        .unwrap();
    i18n.add_ftl(
        "en",
        "t.ftl",
        "action-file-first = First\naction-view-second = Second\n",
    )
    .unwrap();
    let reg = registry();
    assert_eq!(reg.title("file.first", &i18n), "첫째");
    assert_eq!(reg.title("view.second", &i18n), "Second");
    assert_eq!(reg.title("view.third", &i18n), "view.third");
    i18n.set_locale("en").unwrap();
    assert_eq!(reg.title("file.first", &i18n), "First");
}

/// 팝업 묶음: 순서, 구분선, 흐림 상태, 다른 묶음 제외, 묶음 이름 검사.
#[test]
fn builds_popup_entries_from_groups() {
    let mut reg = ActionRegistry::new();
    reg.register(ActionSpec::new("file.first", First).popup("tree/node", 210))
        .unwrap();
    reg.register(
        ActionSpec::new("view.second", Second)
            .popup("tree/node", 100)
            .popup("tree/other", 100),
    )
    .unwrap();
    reg.register(ActionSpec::new("view.third", Third).popup("tree/node", 110))
        .unwrap();
    assert!(matches!(
        reg.register(ActionSpec::new("view.fourth", Fourth).popup("Bad Group", 1)),
        Err(RegistryError::UnknownMenu { .. })
    ));

    let entries = reg.popup_entries("tree/node", &table(), &|_| false, &|s| {
        s.id().as_ref() != "view.third"
    });
    let shape: Vec<String> = entries
        .iter()
        .map(|e| match e {
            PopupEntry::Separator => "-".to_string(),
            PopupEntry::Action {
                id, title, disabled, ..
            } => format!("{id}:{title}:{disabled}"),
            PopupEntry::Submenu { path, .. } => format!("[{path}]"),
        })
        .collect();
    assert_eq!(
        shape,
        [
            "view.second:둘째:false",
            "view.third:Third:true",
            "-",
            "file.first:첫째:false"
        ]
    );
    assert_eq!(
        reg.popup_entries("tree/other", &table(), &|_| false, &|_| true)
            .len(),
        1
    );
    assert!(reg.popup_entries("none", &table(), &|_| false, &|_| true).is_empty());
}

/// 팝업 하위 메뉴: 부모 묶음 안 order 자리에 놓이고(구분선 규칙 같음), 안의 항목은 그 경로의 popup 순서,
/// 항목이 없는 하위 메뉴는 빠진다. 경로 검사·중복.
#[test]
fn builds_popup_submenus() {
    let mut reg = ActionRegistry::new();
    reg.add_popup_menu("tree/node/sql", 150).unwrap();
    reg.add_popup_menu("tree/node/empty", 160).unwrap();
    assert!(matches!(reg.add_popup_menu("tree/node/sql", 1), Err(RegistryError::DuplicateMenu(_))));
    assert!(reg.add_popup_menu("nogroup", 1).is_err(), "부모 묶음이 없는 경로");
    reg.register(ActionSpec::new("file.first", First).popup("tree/node", 100)).unwrap();
    reg.register(ActionSpec::new("view.second", Second).popup("tree/node/sql", 200)).unwrap();
    reg.register(ActionSpec::new("view.third", Third).popup("tree/node/sql", 100)).unwrap();
    reg.register(ActionSpec::new("view.fourth", Fourth).popup("tree/node", 210)).unwrap();
    let entries = reg.popup_entries("tree/node", &table(), &|_| false, &|_| true);
    fn shape(e: &[PopupEntry]) -> Vec<String> {
        e.iter()
            .map(|e| match e {
                PopupEntry::Separator => "-".into(),
                PopupEntry::Action { id, .. } => id.to_string(),
                PopupEntry::Submenu { path, entries, .. } => format!("{path}[{}]", shape(entries).join(" ")),
            })
            .collect()
    }
    assert_eq!(shape(&entries), ["file.first", "tree/node/sql[view.third - view.second]", "-", "view.fourth"]);
}

/// 등록된 명령의 메뉴 자리 옮기기(셸 표준 명령 → 앱 메뉴)와 다른 메뉴에도 놓기(같은 액션, 중복 등록 없음).
#[test]
fn moves_and_adds_menu_placements() {
    let mut reg = registry();
    let tr = table();
    // 파일의 첫째를 보기로 옮긴다 → 파일 메뉴는 비어 빠진다
    reg.move_to_menu("file.first", "view", 300).unwrap();
    // 셋째(보기 > 모양)를 보기에도 놓는다
    reg.also_in_menu("view.third", "view", 100).unwrap();
    let menus = reg.build_menus(&tr, &|_| false);
    let names: Vec<&str> = menus.iter().map(|m| m.name.as_ref()).collect();
    assert_eq!(names, ["보기"]);
    assert_eq!(menu_names(&menus[0]), ["Third", "둘째", "[모양]", "---", "view.fourth", "---", "첫째"]);
    let MenuItem::Submenu(appearance) = &menus[0].items[2] else { panic!("하위 메뉴") };
    assert_eq!(menu_names(appearance), ["Third"], "원래 자리에도 남는다");
    assert_eq!(reg.len(), 4, "등록 수는 그대로");
    assert_eq!(reg.get("view.third").unwrap().menu_placements().count(), 2);
    assert_eq!(
        reg.move_to_menu("x.y", "view", 1).unwrap_err(),
        RegistryError::UnknownId("x.y".into())
    );
    assert!(matches!(reg.also_in_menu("view.third", "nowhere", 1), Err(RegistryError::UnknownMenu { .. })));
}

/// 메뉴 재배치(docs/47): 하위 메뉴를 다른 부모로 옮겨도 옛 경로의 이름을 쓰고, `place`·`unplace`·`remove_menu`·
/// `set_menu_order`가 자리를 바꾼다. `action.<id>.menu` 문구가 있으면 메뉴에서만 그 짧은 이름.
#[test]
fn rearranges_menus_and_uses_short_menu_names() {
    let mut reg = registry();
    let mut tr = table();
    tr.active.insert("action.view.second.menu", "둘");
    reg.add_menu("code", 150).unwrap();
    reg.move_menu("view/appearance", "code/appearance", 500).unwrap();
    assert!(reg.move_menu("view/appearance", "code/x", 1).is_err(), "이미 옮김");
    reg.place("view.fourth", "code", 100).unwrap();
    reg.unplace("file.first").unwrap();
    reg.set_menu_order("view", 50).unwrap();
    let menus = reg.build_menus(&tr, &|_| false);
    let names: Vec<&str> = menus.iter().map(|m| m.name.as_ref()).collect();
    assert_eq!(names, ["보기", "code"], "파일은 비어 빠지고 보기가 앞으로");
    assert_eq!(menu_names(&menus[0]), ["둘"], "메뉴에서는 짧은 이름");
    assert_eq!(reg.title("view.second", &tr), "둘째", "팔레트 제목은 그대로");
    assert_eq!(menu_names(&menus[1]), ["view.fourth", "---", "[모양]"]);
    assert_eq!(reg.menu_title("code/appearance", &tr), "모양", "옛 경로의 이름");
    reg.remove_menu("code").unwrap();
    assert!(reg.get("view.fourth").unwrap().menu_placement().is_none());
    assert!(!reg.menu_paths().iter().any(|p| p.starts_with("code")));
}

/// 한글 Windows 표준 `이름(&S)...`: 접근 키는 줄임표 앞에 온다.
#[test]
fn mnemonic_keeps_ellipsis_after_access_key() {
    assert_eq!(mnemonic_label("저장...", Some('s')), "저장(&S)...");
    assert_eq!(mnemonic_label("저장…", Some('s')), "저장(&S)…");
    assert_eq!(mnemonic_label("편집", Some('e')), "편집(&E)");
    assert_eq!(mnemonic_label("Save...", Some('s')), "&Save...");
    assert_eq!(mnemonic_label("가져오기", None), "가져오기");
}

/// 체크 표시를 쓰는 명령(토글)은 메뉴 아이콘이 없다. 아이콘이 있어도 체크 가능이면 `icon_for` 가 `None`, 도구 모음용 `icon_name` 은 그대로.
#[test]
fn checkable_commands_have_no_menu_icon() {
    use gpui_kit::assets::IconName;
    let mut reg = ActionRegistry::new();
    reg.add_menu("file", 100).unwrap();
    reg.register(ActionSpec::new("file.first", First).icon(IconName::Play).menu("file", 100)).unwrap();
    reg.register(ActionSpec::new("file.second", Second).icon(IconName::Play).checked(|_| false).menu("file", 110)).unwrap();
    assert!(reg.icon_for(&First).is_some(), "체크 없는 명령은 메뉴 아이콘을 그대로 가진다");
    assert!(reg.icon_for(&Second).is_none(), "체크 가능한 명령은 메뉴 아이콘이 없다");
    assert!(reg.get("file.second").unwrap().icon_name().is_some(), "도구 모음 아이콘은 그대로");
}

/// 등록 뒤 고치기: 도구 모음 자리·아이콘·기본 단축키(문맥 키는 그대로, 틀린 키는 바꾸지 않음).
#[test]
fn set_toolbar_icon_and_keys_after_registration() {
    let mut reg = registry();
    let id = reg.ids().next().unwrap().to_string();
    reg.set_toolbar(&id, Some(("band", 42))).unwrap();
    assert_eq!(reg.get(&id).unwrap().toolbar_placement().map(|(g, o)| (g.to_string(), *o)), Some(("band".into(), 42)));
    reg.set_toolbar(&id, None).unwrap();
    assert!(reg.get(&id).unwrap().toolbar_placement().is_none());
    reg.set_icon(&id, gpui_kit::assets::IconName::Plus).unwrap();
    assert!(reg.get(&id).unwrap().icon_name().is_some());
    reg.set_keys(&id, &["ctrl-shift-f11", "ctrl-alt-f11"]).unwrap();
    let plain: Vec<String> = reg.get(&id).unwrap().keys().iter().filter(|k| k.context.is_none()).map(|k| k.keystrokes.clone()).collect();
    assert_eq!(plain, ["ctrl-shift-f11", "ctrl-alt-f11"]);
    assert!(reg.set_keys(&id, &["   "]).is_err());
    assert_eq!(reg.get(&id).unwrap().keys().iter().filter(|k| k.context.is_none()).count(), 2, "틀린 키면 그대로");
    reg.set_keys(&id, &[]).unwrap();
    assert!(reg.get(&id).unwrap().keys().iter().all(|k| k.context.is_some()));
    assert!(reg.set_keys("no.such", &[]).is_err());
}
