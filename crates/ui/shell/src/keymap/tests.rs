use gpui_kit::{Action, AsKeystroke as _, KeyContext, Keymap};

use super::*;
use crate::registry::{ActionRegistry, ActionSpec};

gpui_kit::actions!(lumi_shell_keymap_test, [First, Second, Third, Fourth, Fifth]);

fn ks(s: &str) -> Keystroke {
    Keystroke::parse(s).unwrap()
}

fn reg() -> ActionRegistry {
    let mut r = ActionRegistry::new();
    r.register(ActionSpec::new("t.first", First).key_in("ctrl-k", "Editor")).unwrap();
    r.register(ActionSpec::new("t.second", Second).key("ctrl-j")).unwrap();
    r.register(ActionSpec::new("t.third", Third).key_in("f5", "Editor").key_in("f5", "Grid")).unwrap();
    r.register(ActionSpec::new("t.fourth", Fourth)).unwrap();
    // 같은 액션을 두 자리에(앱의 console.close / window.close_tab 처럼): 문맥 없는 키와 Grid 문맥 키
    r.register(ActionSpec::new("t.fifth_a", Fifth).key("ctrl-u")).unwrap();
    r.register(ActionSpec::new("t.fifth_b", Fifth).key_in("ctrl-u", "Grid")).unwrap();
    r
}

fn stack(names: &[&str]) -> Vec<KeyContext> {
    names.iter().map(|n| KeyContext::parse(n).unwrap()).collect()
}

/// 이 문맥 더미에서 키가 일으키는 액션 이름(없으면 빈 글).
fn winner(keymap: &Keymap, key: &str, contexts: &[KeyContext]) -> String {
    let input: Vec<Keystroke> = key.split(' ').map(ks).collect();
    keymap.bindings_for_input(&input, contexts).0.first().map(|b| b.action().name().to_string()).unwrap_or_default()
}

#[test]
fn reserved_keys() {
    let menu = ['f', 'e'];
    for (k, want) in [
        ("tab", Some(Reserved::Editing)),
        ("shift-tab", Some(Reserved::Editing)),
        ("enter", Some(Reserved::Editing)),
        ("a", Some(Reserved::Editing)),
        ("shift-a", Some(Reserved::Editing)),
        ("delete", Some(Reserved::Editing)),
        ("left", Some(Reserved::Editing)),
        ("escape", Some(Reserved::Editing)),
        ("shift", Some(Reserved::ModifierOnly)),
        ("ctrl-escape", Some(Reserved::System)),
        ("alt-tab", Some(Reserved::System)),
        ("alt-f4", Some(Reserved::System)),
        ("ctrl-alt-delete", Some(Reserved::System)),
        // 클립보드 키는 OS 의 주 수식 키(Windows Ctrl, macOS ⌘) — `secondary-`
        ("secondary-c", Some(Reserved::Clipboard)),
        ("secondary-v", Some(Reserved::Clipboard)),
        ("secondary-z", Some(Reserved::Clipboard)),
        ("secondary-shift-z", Some(Reserved::Clipboard)),
        ("alt-f", Some(Reserved::MenuAccess('F'))),
        ("alt-e", Some(Reserved::MenuAccess('E'))),
        ("f5", None),
        ("shift-f5", None),
        ("ctrl-alt-k", None),
        ("ctrl-shift-c", None),
        ("ctrl-tab", None),
        ("alt-1", None),
        ("alt-x", None),
        ("ctrl-alt-c", None),
    ] {
        assert_eq!(reserved(&ks(k), &menu), want, "{k}");
    }
}

#[test]
fn normalize_and_display() {
    if !cfg!(target_os = "macos") {
        assert_eq!(normalize("secondary-enter").as_deref(), Some("ctrl-enter"));
        assert_eq!(display("secondary-alt-e"), "Ctrl+Alt+E");
    }
    assert_eq!(normalize("  ctrl-k   ctrl-s ").as_deref(), Some("ctrl-k ctrl-s"));
    assert_eq!(normalize(""), None);
    assert_eq!(normalize("ctrl-"), None);
}

#[test]
fn conflicts_follow_key_and_context() {
    let r = reg();
    let ov = KeymapOverrides::default();
    // Editor 문맥끼리 같은 키
    let c = find_conflicts(&r, &ov, "t.third", "ctrl-k");
    assert_eq!(c.iter().map(|c| c.id.to_string()).collect::<Vec<_>>(), ["t.first"]);
    // 문맥 없는 키는 어느 문맥과도 겹친다
    let c = find_conflicts(&r, &ov, "t.first", "ctrl-j");
    assert_eq!(c[0].id.as_ref(), "t.second");
    // 문맥이 다르면 겹치지 않는다(Editor 만 쓰는 t.first 의 ctrl-k 와 Grid 는 따로) — 문맥 없는 t.fourth 는 겹친다
    assert!(find_conflicts(&r, &ov, "t.fourth", "ctrl-k").iter().any(|c| c.id.as_ref() == "t.first"));
    // 같은 액션(t.fifth_a / t.fifth_b)끼리는 충돌로 보지 않는다
    assert!(find_conflicts(&r, &ov, "t.fifth_a", "ctrl-u").is_empty());
    // 여러 타: 앞 타가 같으면 겹친다
    let mut ov2 = KeymapOverrides::default();
    set_keys(&r, &mut ov2, "t.fourth", vec!["ctrl-q ctrl-w".into()]);
    assert_eq!(find_conflicts(&r, &ov2, "t.second", "ctrl-q")[0].id.as_ref(), "t.fourth");
    assert!(find_conflicts(&r, &ov2, "t.second", "ctrl-w").is_empty());
}

#[test]
fn assign_replaces_takes_from_others_and_resets_to_default() {
    let r = reg();
    let mut ov = KeymapOverrides::default();
    // 예약 키 거부
    assert_eq!(assign(&r, &mut ov, "t.fourth", "tab", Assign::Replace, true, &[]), Err(AssignError::Reserved(Reserved::Editing)));
    assert_eq!(assign(&r, &mut ov, "t.fourth", "ctrl-", Assign::Replace, true, &[]), Err(AssignError::Invalid));
    assert_eq!(assign(&r, &mut ov, "t.nope", "f6", Assign::Replace, true, &[]), Err(AssignError::UnknownId));
    assert!(ov.is_empty());
    // 충돌하는 t.second 에서 빼고 t.fourth 에 건다
    assign(&r, &mut ov, "t.fourth", "ctrl-j", Assign::Replace, true, &[]).unwrap();
    assert_eq!(ov.get("t.fourth"), Some(&vec!["ctrl-j".to_string()]));
    assert_eq!(ov.get("t.second"), Some(&Vec::new()), "키 없음");
    let fourth = r.get("t.fourth").unwrap();
    assert_eq!(effective_keys(fourth, &ov), vec![KeySpec { keystrokes: "ctrl-j".into(), context: None }]);
    // 다른 명령에서 빼지 않으면 그대로
    assign(&r, &mut ov, "t.first", "ctrl-j", Assign::Add, false, &[]).unwrap();
    assert_eq!(ov.get("t.first"), Some(&vec!["ctrl-k".to_string(), "ctrl-j".to_string()]));
    assert_eq!(ov.get("t.fourth"), Some(&vec!["ctrl-j".to_string()]));
    // 새 키는 기본 키 문맥에 걸린다(t.third: Editor·Grid 둘 다)
    assign(&r, &mut ov, "t.third", "f6", Assign::Replace, true, &[]).unwrap();
    let third = r.get("t.third").unwrap();
    let ctx: Vec<Option<String>> = effective_keys(third, &ov).into_iter().map(|k| k.context).collect();
    assert_eq!(ctx, [Some("Editor".to_string()), Some("Grid".to_string())]);
    // 기본과 같게 되돌리면 재정의가 사라진다
    set_keys(&r, &mut ov, "t.third", vec!["f5".into()]);
    assert!(ov.get("t.third").is_none());
    set_keys(&r, &mut ov, "t.first", vec!["ctrl-k".into()]);
    assert!(ov.get("t.first").is_none());
    // 기본값 되돌리기: 기본 키(ctrl-j)를 가져간 t.fourth 에서 뺀다
    assert!(reset_to_default(&r, &mut ov, "t.second"));
    assert!(ov.get("t.second").is_none());
    assert!(ov.get("t.fourth").is_none(), "t.fourth 는 키 없음 = 기본");
    assert!(!reset_to_default(&r, &mut ov, "t.second"), "이미 기본");
}

#[test]
fn plan_bindings_unbinds_old_keys_and_restores_defaults() {
    let r = reg();
    let mut keymap = Keymap::new(r.key_bindings());
    let editor = stack(&["Workspace", "Editor"]);
    let grid = stack(&["Workspace", "Grid"]);
    assert_eq!(winner(&keymap, "ctrl-k", &editor), First.name());

    // t.first: ctrl-k → ctrl-l, t.fifth_a: ctrl-u → ctrl-i (문맥 없는 Unbind 가 t.fifth_b 의 Grid ctrl-u 도 끄므로 다시 건다)
    let mut ov = KeymapOverrides::default();
    set_keys(&r, &mut ov, "t.first", vec!["ctrl-l".into()]);
    set_keys(&r, &mut ov, "t.fifth_a", vec!["ctrl-i".into()]);
    let (adds, applied) = plan_bindings(&r, &BTreeMap::new(), &ov);
    keymap.add_bindings(adds);
    assert_eq!(winner(&keymap, "ctrl-k", &editor), "", "옛 키는 꺼진다");
    assert_eq!(winner(&keymap, "ctrl-l", &editor), First.name());
    assert_eq!(winner(&keymap, "ctrl-l", &grid), "", "문맥은 기본 키의 것(Editor)");
    assert_eq!(winner(&keymap, "ctrl-i", &grid), Fifth.name());
    assert_eq!(winner(&keymap, "ctrl-u", &editor), "", "t.fifth_a 의 옛 키");
    assert_eq!(winner(&keymap, "ctrl-u", &grid), Fifth.name(), "같은 액션의 다른 명령(t.fifth_b) 키는 살아 있다");
    // 메뉴 키캡(마지막 바인딩)
    let shown = keymap.bindings_for_action(&First).last().map(|b| b.keystrokes()[0].as_keystroke().unparse());
    assert_eq!(shown.as_deref(), Some("ctrl-l"));
    // 바뀌지 않은 명령은 기록하지 않는다
    assert!(applied.contains_key("t.first") && !applied.contains_key("t.second"));

    // 모두 기본값으로
    let (adds, applied) = plan_bindings(&r, &applied, &KeymapOverrides::default());
    keymap.add_bindings(adds);
    assert_eq!(winner(&keymap, "ctrl-k", &editor), First.name());
    assert_eq!(winner(&keymap, "ctrl-l", &editor), "");
    assert_eq!(winner(&keymap, "ctrl-i", &grid), "");
    assert_eq!(winner(&keymap, "ctrl-u", &editor), Fifth.name());
    assert_eq!(winner(&keymap, "ctrl-u", &grid), Fifth.name());
    let shown = keymap.bindings_for_action(&First).last().map(|b| b.keystrokes()[0].as_keystroke().unparse());
    assert_eq!(shown.as_deref(), Some("ctrl-k"));

    // 같은 재정의를 다시 적용하면 더할 것이 없다
    let (adds, _) = plan_bindings(&r, &applied, &KeymapOverrides::default());
    assert!(adds.is_empty());
}

#[test]
fn sanitize_drops_unknown_invalid_and_reserved() {
    let r = reg();
    let mut ov = KeymapOverrides::default();
    ov.bindings.insert("t.nope".into(), vec!["f6".into()]);
    ov.bindings.insert("t.first".into(), vec!["tab".into()]);
    ov.bindings.insert("t.second".into(), vec!["ctrl-".into(), "secondary-alt-j".into()]);
    ov.bindings.insert("t.fourth".into(), Vec::new());
    let (clean, warnings) = sanitize(&r, &ov, &[]);
    assert_eq!(warnings.len(), 3, "{warnings:?}");
    assert!(clean.get("t.nope").is_none() && clean.get("t.first").is_none(), "모두 잘못이면 기본값");
    assert_eq!(clean.get("t.second").map(|v| v.len()), Some(1));
    assert!(clean.get("t.fourth").is_none(), "기본(키 없음)과 같다");
}

#[test]
fn overrides_toml_round_trip() {
    let mut ov = KeymapOverrides::default();
    ov.bindings.insert("console.new".into(), vec!["ctrl-alt-k".into()]);
    ov.bindings.insert("app.settings".into(), Vec::new());
    let text = toml_edit::ser::to_string_pretty(&ov).unwrap();
    assert!(text.contains("[bindings]"), "{text}");
    let back: KeymapOverrides = toml_edit::de::from_str(&text).unwrap();
    assert_eq!(back, ov);
    let empty: KeymapOverrides = toml_edit::de::from_str("").unwrap();
    assert!(empty.is_empty());
}

/// 한 타에 키 3개까지: 수정 키 + 글쇠가 4개 이상이면 지정할 수 없다.
#[test]
fn four_key_strokes_are_rejected() {
    let menu = ['f'];
    for k in ["ctrl-alt-shift-e", "ctrl-alt-shift-enter", "cmd-alt-shift-up", "ctrl-shift-alt-f9"] {
        assert_eq!(reserved(&ks(k), &menu), Some(Reserved::TooManyKeys), "{k}");
    }
    for k in ["ctrl-alt-e", "ctrl-shift-f9", "alt-shift-up", "ctrl-alt-enter"] {
        assert_eq!(reserved(&ks(k), &menu), None, "{k}");
    }
    let reg = reg();
    let mut ov = KeymapOverrides::default();
    let id = reg.specs()[0].id().to_string();
    assert_eq!(assign(&reg, &mut ov, &id, "ctrl-alt-shift-k", Assign::Replace, false, &menu), Err(AssignError::Reserved(Reserved::TooManyKeys)));
    ov.bindings.insert(id.clone(), vec!["ctrl-alt-shift-k".into()]);
    let (clean, warnings) = sanitize(&reg, &ov, &menu);
    assert!(clean.is_empty() && warnings.len() == 1, "{clean:?} {warnings:?}");
}
