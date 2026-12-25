//! 단축키: 등록된 모든 단축키가 한 타 3키 이하이고 예약 키(편집 필수·OS·메뉴 접근 키)를 쓰지 않으며, 같은 문맥에서 서로 다른
//! 명령이 같은 키를 쓰지 않는다(레지스트리 기준 + 실제 초점 자리의 키 문맥 더미 기준).

use std::collections::{BTreeMap, BTreeSet};

use gpui::{KeyBinding, KeyContext, Keystroke};
use lumi_shell::keymap::{KeymapOverrides, Reserved, find_conflicts, reserved};

use super::*;
#[allow(unused_imports)]
use gpui::AppContext as _;

/// 일부러 예약 키를 쓰는 명령: (명령 ID, 키, 이유). 표준 편집 명령이 OS 표준 키를 메뉴에 보이려고 같은 키를 건다.
const RESERVED_ALLOWED: &[(&str, &str, &str)] =
    &[("edit.redo", "secondary-shift-z", "원본 LumiMD 다시 실행 키(Shortcuts.pas 503줄) — 포크는 Windows·Linux 에 Ctrl+Y 만 건다, 편집기 문맥")];

/// 일부러 겹친 키(명령 ID 둘, 키) — 문맥이 달라 실제 초점 자리에서 이기는 쪽이 정해진 것. 아래 실제 초점 시험이 승자를 단정한다.
const INTENDED_OVERLAPS: &[(&str, &str, &str)] = &[
    // 탐색기 안 F2 = 이름 바꾸기(탐색기 문맥), 그 밖 F2 = 다음 북마크(원본 LumiMD 키). 탐색기 등록을 맨 뒤에 둬 탐색기가 이긴다.
    ("explorer.rename", "go.bookmark_next", "f2"),
    // 목록(탐색기) 초점에서 Ctrl+F = 이름 거르기 칸, Ctrl+Enter = 목록 다른 실행(탐색기엔 뜻 없음). 목록 키 등록이 뒤라 목록이 이긴다.
    ("list.focus_search", "edit.find", "ctrl-f"),
    ("list.activate_alt", "edit.edit_object", "ctrl-enter"),
];

fn key_bindings() -> Vec<KeyBinding> {
    build_registry().unwrap().key_bindings()
}

fn binding_key(b: &KeyBinding) -> String {
    b.keystrokes().iter().map(|k| k.unparse()).collect::<Vec<_>>().join(" ")
}

/// 레지스트리 기준: 3키 이하·예약 키 없음.
#[test]
fn shortcuts_have_at_most_three_keys_and_avoid_reserved_keys() {
    process_setup();
    let reg = build_registry().unwrap();
    let menu_keys: Vec<char> = reg.top_menu_access_keys(lumi_i18n::global()).into_iter().map(|c| c.to_ascii_lowercase()).collect();
    assert!(menu_keys.len() >= 6, "메뉴 막대 접근 키: {menu_keys:?}");
    let mut problems = Vec::new();
    let mut used = BTreeSet::new();
    for spec in reg.specs() {
        for k in spec.keys() {
            for stroke in k.keystrokes.split_whitespace() {
                let ks = Keystroke::parse(stroke).unwrap_or_else(|e| panic!("{}: {stroke}: {e}", spec.id()));
                let Some(r) = reserved(&ks, &menu_keys) else { continue };
                let allowed = RESERVED_ALLOWED.iter().any(|(id, key, _)| *id == spec.id().as_ref() && *key == k.keystrokes);
                if allowed {
                    used.insert((spec.id().to_string(), k.keystrokes.clone()));
                    continue;
                }
                // 문맥 안 키(탐색기 Enter·F2·Delete 처럼 그 목록에서만 쓰는 편집 키)는 편집 키 예약에 걸리지 않는다
                if k.context.is_some() && (r == Reserved::Editing || r == Reserved::Clipboard) {
                    continue;
                }
                problems.push(format!("{} {} ({:?}) 문맥 {:?}", spec.id(), k.keystrokes, r, k.context));
            }
        }
    }
    let stale: Vec<_> = RESERVED_ALLOWED.iter().filter(|(id, key, _)| !used.contains(&(id.to_string(), key.to_string()))).collect();
    assert!(stale.is_empty(), "낡은 예약 키 허용 목록: {stale:?}");
    assert!(problems.is_empty(), "예약 키·4키 조합 {}개:\n{}", problems.len(), problems.join("\n"));
}

/// 레지스트리 기준: 서로 다른 명령(다른 액션)이 겹치는 문맥에서 같은 키를 쓰지 않는다. 의도된 겹침은 목록에 적고, 목록이 낡으면 실패.
#[test]
fn shortcuts_do_not_conflict_in_registry() {
    process_setup();
    let reg = build_registry().unwrap();
    let ov = KeymapOverrides::default();
    let mut pairs: BTreeSet<(String, String, String)> = BTreeSet::new();
    for spec in reg.specs() {
        for k in spec.keys() {
            for c in find_conflicts(&reg, &ov, spec.id(), &k.keystrokes) {
                let (a, b) = if spec.id().as_ref() < c.id.as_ref() { (spec.id().to_string(), c.id.to_string()) } else { (c.id.to_string(), spec.id().to_string()) };
                let key = lumi_shell::keymap::normalize(&k.keystrokes).unwrap_or(k.keystrokes.clone());
                pairs.insert((a, b, format!("{key} [{:?} / {:?}]", k.context, c.context)));
            }
        }
    }
    let intended = |a: &str, b: &str| INTENDED_OVERLAPS.iter().any(|(x, y, _)| (*x == a && *y == b) || (*x == b && *y == a));
    let bad: Vec<String> = pairs.iter().filter(|(a, b, _)| !intended(a, b)).map(|(a, b, k)| format!("{a} ↔ {b}: {k}")).collect();
    let stale: Vec<_> = INTENDED_OVERLAPS.iter().filter(|(x, y, _)| !pairs.iter().any(|(a, b, _)| (a == x && b == y) || (a == y && b == x))).collect();
    assert!(stale.is_empty(), "낡은 의도된 겹침 목록: {stale:?}");
    assert!(bad.is_empty(), "단축키 충돌 {}개:\n{}", bad.len(), bad.join("\n"));
}

/// 같은 깊이에서 등록 순서로 이기는 것을 의도한 짝: (이기는 액션, 지는 액션). 아래 승자 단정이 지킨다.
const INTENDED_WINNERS: &[(&str, &str)] = &[
    ("lumi_file_explorer::Rename", "md_bookmarks::NextBookmark"),
    ("lumi_list::FocusSearch", "md_edit::EditFind"),
    ("lumi_list::ActivateAlt", "md_cmd_gaps::EditObject"),
];

fn context_stack(cx: &mut TestAppContext, h: &Harness) -> Vec<KeyContext> {
    cx.update_window(h.window, |_, window, _| window.context_stack()).unwrap()
}

fn stack_text(stack: &[KeyContext]) -> String {
    stack.iter().map(|c| format!("{c:?}")).collect::<Vec<_>>().join(" > ")
}

/// 실제 초점 자리(편집기·탐색기·작업대)의 키 문맥 더미에서, 같은 키가 같은 깊이에서 서로 다른 앱 액션 둘에 걸리지 않는다
/// (GPUI 는 같은 깊이면 나중에 등록한 것이 이기므로 등록 순서에 기대는 숨은 충돌). 포크 입력란 키가 앱 키를 이기는 것은 보고만 한다.
#[gpui::test]
fn no_hidden_conflicts_at_real_focus_targets(cx: &mut TestAppContext) {
    let h = start(cx);
    let mut stacks: BTreeMap<&str, Vec<KeyContext>> = BTreeMap::new();
    focus_editor(cx, &h);
    stacks.insert("소스 편집기", context_stack(cx, &h));
    let explorer = cx.read(|cx| cx.try_global::<crate::explorer::ExplorerHandle>().and_then(|e| e.0.upgrade())).expect("탐색기");
    cx.update_window(h.window, |_, window, cx| {
        let f = gpui::Focusable::focus_handle(explorer.read(cx), cx);
        window.focus(&f, cx);
    })
    .unwrap();
    frame(cx, &h);
    stacks.insert("탐색기", context_stack(cx, &h));
    for (name, stack) in &stacks {
        assert!(!stack.is_empty(), "{name}: 키 문맥 없음");
    }

    let app = key_bindings();
    let app_ids: BTreeSet<(String, String, String)> =
        app.iter().map(|b| (binding_key(b), b.action().name().to_string(), b.predicate().map(|p| p.to_string()).unwrap_or_default())).collect();
    let keymap = cx.read(|cx| cx.key_bindings());
    let keymap = keymap.borrow();
    let keys: BTreeSet<String> = app.iter().map(binding_key).collect();
    let mut problems = Vec::new();
    let mut shadowed = Vec::new();
    for (name, stack) in &stacks {
        for key in &keys {
            let input: Vec<Keystroke> = key.split(' ').map(|k| Keystroke::parse(k).unwrap()).collect();
            let mut hits: Vec<(usize, String)> = Vec::new();
            for b in keymap.bindings() {
                let id = (binding_key(b), b.action().name().to_string(), b.predicate().map(|p| p.to_string()).unwrap_or_default());
                if !app_ids.contains(&id) || b.match_keystrokes(&input) != Some(false) {
                    continue;
                }
                let depth = match b.predicate() {
                    Some(p) => p.depth_of(stack),
                    None => Some(stack.len()),
                };
                if let Some(d) = depth {
                    hits.push((d, id.1));
                }
            }
            let (winners, _) = keymap.bindings_for_input(&input, stack);
            let Some(w) = winners.first() else { continue };
            let winner = w.action().name().to_string();
            let wdepth = match w.predicate() {
                Some(p) => p.depth_of(stack),
                None => Some(stack.len()),
            };
            let intended = |w: &str, a: &str| INTENDED_WINNERS.contains(&(w, a));
            let unexpected: BTreeSet<&str> =
                hits.iter().filter(|(d, a)| Some(*d) == wdepth && *a != winner && !intended(&winner, a)).map(|(_, a)| a.as_str()).collect();
            if !unexpected.is_empty() {
                problems.push(format!("[{name}] {key}: 이김 {winner}, 같은 깊이에 {unexpected:?}"));
            }
            if !hits.is_empty() && !hits.iter().any(|(_, a)| *a == winner) {
                shadowed.push(format!("[{name}] {key}: 앱 {:?} ← 이김 {winner}", hits.iter().map(|(_, a)| a.as_str()).collect::<Vec<_>>()));
            }
        }
    }
    if !shadowed.is_empty() {
        eprintln!("앱 키를 이긴 다른 바인딩(보고):\n{}", shadowed.join("\n"));
    }
    assert!(problems.is_empty(), "숨은 키 충돌:\n{}\n\n문맥:\n{}", problems.join("\n"), {
        stacks.iter().map(|(n, s)| format!("{n}: {}", stack_text(s))).collect::<Vec<_>>().join("\n")
    });

    // 대표 키의 실제 승자
    let winner = |stack: &[KeyContext], key: &str| -> String {
        let input: Vec<Keystroke> = key.split(' ').map(|k| Keystroke::parse(k).unwrap()).collect();
        keymap.bindings_for_input(&input, stack).0.first().map(|b| b.action().name().to_string()).unwrap_or_default()
    };
    let editor = &stacks["소스 편집기"];
    let tree = &stacks["탐색기"];
    assert_eq!(winner(editor, "secondary-b"), action_name("format.bold"));
    assert_eq!(winner(editor, "secondary-s"), action_name("file.save"));
    assert_eq!(winner(editor, "f9"), action_name("view.preview"));
    assert_eq!(winner(tree, "f2"), action_name("explorer.rename"));
    // 탐색기 Delete 는 공용 목록 키(`list.delete`)이고 패널이 `explorer.delete` 로 넘긴다
    assert_eq!(winner(tree, "delete"), "lumi_list::Delete");
    assert_ne!(winner(editor, "delete"), "lumi_list::Delete", "편집기 Delete 는 탐색기 지우기가 아니다");
}

/// 실제 키 입력이 레지스트리 명령으로 간다(편집기 초점, 키맵 해석 그대로).
#[gpui::test]
fn shortcuts_reach_commands_from_the_editor(cx: &mut TestAppContext) {
    let h = start(cx);
    focus_editor(cx, &h);
    set_text(cx, &h, "abc", 0..3);
    focus_editor(cx, &h);
    let got = press_cmd(cx, &h, "format.bold");
    assert!(got.contains(&action_name("format.bold")), "{got:?}");
    assert_eq!(text(cx), "**abc**");
    let got = press(cx, &h, "alt-1");
    assert!(got.contains(&action_name("format.h1")), "{got:?}");
    assert!(text(cx).starts_with("# "), "{:?}", text(cx));
}
