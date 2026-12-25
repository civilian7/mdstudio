//! 활동 바(VS Code 스타일): 창 왼쪽 가장자리의 폭 고정 세로 아이콘 줄(docs/34 D8).
//!
//! 한 줄이 **모든 도구 창(좌·우·아래 도크)의 보이기/감추기**와 자주 쓰는 명령, 관리성 단추를 맡는다. 위에서 아래로:
//! 왼쪽 도크 패널들 | 아래 도크 패널들 | 오른쪽 도크 패널들(문서 영역 옆 패널 포함) | 빠른 동작 …(공백)… 관리(맨 아래).
//! 구역 안 순서는 도킹 탭 순서를 따른다. 그리기는 `Workbench::render_activity_bar`, 이 모듈은 툴킷 독립 계산과 설정,
//! 사용자 지정 메뉴를 가진다.
//!
//! - **빠른 동작 / 관리** 집합은 주 도구 모음 사용자 지정(`toolbar_custom`)과 같은 방식이다: 설정 `[activitybar]`
//!   (`hidden`·`order`)에 기본과의 차이만 저장한다. 기본 집합은 `ActionSpec::activity(묶음, 순서)`.
//!   **활동 바에는 개발자가 지정한 명령(`ActionSpec::activity`)만 나온다**(2026-11-09 사용자 결정) — 사용자가 명령을 더 올리는 기능은 없다.
//!   예전 설정의 `added` 값은 읽기만 하고 무시한다(파일에는 그대로 남는다).
//! - 좁거나 낮은 창은 [`fit_count`]가 들어가는 만큼만 그리고 나머지는 `…` 넘침 메뉴로 보낸다(관리 묶음은 늘 보인다).

use std::collections::BTreeSet;

use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::{App, Context, SharedString, Window};

use crate::prefs::{shell_prefs, update_shell_prefs};
use crate::registry::{ActionRegistry, ActionSpec, mnemonic_label};
use crate::toolbar_custom::{Candidate, Target, ToolbarPrefs, candidates};

/// 빠른 동작 묶음 이름(`ActionSpec::activity`).
pub const QUICK: &str = "quick";
/// 관리 묶음 이름(맨 아래에 붙는다).
pub const MANAGE: &str = "manage";

/// 한 묶음의 보이는 명령 ID 순서. `defaults` = (ID, 기본 순서) 등록 순서대로, `added`는 빠른 동작에만 쓴다.
/// 기본 명령은 `prefs.order` 재정의 → 기본 순서 → 등록 순서, 숨긴 것은 뺀다. 올린 명령은 그 뒤에 `added` 순서로.
pub fn arrange_group(defaults: &[(SharedString, u32)], added: &[SharedString], prefs: &ToolbarPrefs) -> Vec<SharedString> {
    let mut keyed: Vec<(u32, usize, &SharedString)> = defaults
        .iter()
        .enumerate()
        .filter(|(_, (id, _))| !prefs.is_hidden(id))
        .map(|(i, (id, o))| (prefs.order.get(id.as_ref()).copied().unwrap_or(*o), i, id))
        .collect();
    keyed.sort_by_key(|(o, i, _)| (*o, *i));
    let mut out: Vec<SharedString> = keyed.into_iter().map(|(.., id)| id.clone()).collect();
    for id in added {
        if !out.contains(id) && !defaults.iter().any(|(d, _)| d == id) {
            out.push(id.clone());
        }
    }
    out
}

/// 들어가는 항목 수. `groups` = 묶음별 항목 수(순서대로), 묶음 사이에 `sep`, 항목 한 칸 `item`, 넘침 단추 `more`.
/// 전부 들어가면 `total`, 아니면 넘침 단추 자리까지 뺀 만큼. `capacity`가 0 이하(아직 못 잼)면 전부.
pub fn fit_count(groups: &[usize], item: f32, sep: f32, more: f32, capacity: f32) -> usize {
    let total: usize = groups.iter().sum();
    if capacity <= 0.0 {
        return total;
    }
    let height = |k: usize| -> f32 {
        let (mut left, mut h, mut touched) = (k, 0.0f32, 0usize);
        for &g in groups {
            let take = g.min(left);
            if take == 0 {
                break;
            }
            left -= take;
            h += take as f32 * item;
            touched += 1;
        }
        h + touched.saturating_sub(1) as f32 * sep
    };
    if height(total) <= capacity {
        return total;
    }
    (0..total).rev().find(|k| height(*k) + more <= capacity).unwrap_or(0)
}

/// 앱이 정한 활동 바 `더 추가` 후보 규칙(없으면 모두 허용 — SQLStudio·eGovStudio 는 예전과 같다).
struct CandidateFilter(std::rc::Rc<dyn Fn(&ActionSpec) -> bool>);

impl gpui_kit::Global for CandidateFilter {}

/// 활동 바에 올릴 수 있는 명령 규칙을 정한다(앱 시작 때 한 번). 활동 바는 패널 전환 + 앱 수준 빠른 동작 자리라, 편집 명령을
/// 올리지 못하게 막는 앱(MDStudio)이 옵트인한다. 기본 집합(`ActionSpec::activity`)은 규칙과 무관하게 늘 후보다. 설정에 이미 올려 둔
/// 명령이 규칙 밖이면 목록·활동 바에서만 보이지 않고 설정 값은 그대로 남는다(규칙을 풀면 다시 보인다).
pub fn set_activity_candidate_filter(cx: &mut App, allow: impl Fn(&ActionSpec) -> bool + 'static) {
    cx.set_global(CandidateFilter(std::rc::Rc::new(allow)));
}

/// 명령 `spec`을 활동 바에 올릴 수 있는가(기본 집합이거나 앱 규칙을 지남).
pub fn candidate_allowed(cx: &App, spec: &ActionSpec) -> bool {
    spec.activity_placement().is_some() || cx.try_global::<CandidateFilter>().is_none_or(|f| (f.0)(spec))
}

/// 명령 ID 판정판([`candidate_allowed`]). 등록되지 않은 ID 는 거짓.
pub fn candidate_allowed_id(cx: &App, id: &str) -> bool {
    ActionRegistry::global(cx).get(id).is_some_and(|s| candidate_allowed(cx, s))
}

/// 활동 바 후보 = 개발자가 활동 바에 지정한 명령(`ActionSpec::activity`)뿐. 사용자가 다른 명령을 올릴 수 없다(2026-11-09).
pub fn activity_candidates(cx: &App) -> Vec<Candidate> {
    let reg = ActionRegistry::global(cx);
    candidates(cx)
        .into_iter()
        .filter(|c| reg.get(&c.id).is_some_and(|s| s.icon_name().is_some() && s.activity_placement().is_some()))
        .collect()
}

/// 사용자 지정 편집기(설정 「도구 모음·단추」 쪽) 후보: 활동 바 후보(아이콘 있는 메뉴·도구 모음 명령)에 활동 바 기본 자리를 `default`로 붙인다.
pub(crate) fn dialog_candidates(cx: &App) -> Vec<Candidate> {
    let reg = ActionRegistry::global(cx);
    activity_candidates(cx)
        .into_iter()
        .map(|mut c| {
            c.default = reg.get(&c.id).and_then(|s| s.activity_placement().cloned());
            c
        })
        .collect()
}

/// 편집기 오른쪽 목록: (묶음, ID). 숨긴 기본 명령도 줄로 남고(흐리게), 올린 명령은 빠른 동작 끝에 붙는다.
pub(crate) fn list_rows(cx: &App, prefs: &ToolbarPrefs) -> Vec<(SharedString, SharedString)> {
    let all = ToolbarPrefs { order: prefs.order.clone(), added: prefs.added.clone(), ..Default::default() };
    let quick = arrange_group(&defaults(cx, QUICK), &valid_added(cx, &all), &all);
    let manage = arrange_group(&defaults(cx, MANAGE), &[], &all);
    quick
        .into_iter()
        .map(|id| (SharedString::from(QUICK), id))
        .chain(manage.into_iter().map(|id| (SharedString::from(MANAGE), id)))
        .collect()
}

/// 묶음 `group`의 기본 명령(등록 순서): (ID, 기본 순서).
fn defaults(cx: &App, group: &str) -> Vec<(SharedString, u32)> {
    ActionRegistry::global(cx)
        .specs()
        .iter()
        .filter(|s| s.icon_name().is_some())
        .filter_map(|s| s.activity_placement().filter(|(g, _)| g.as_ref() == group).map(|(_, o)| (s.id().clone(), *o)))
        .collect()
}

/// 사용자가 올린 명령은 없다(활동 바는 개발자 지정 명령만). 예전 설정의 `added` 는 무시한다.
fn valid_added(_cx: &App, _prefs: &ToolbarPrefs) -> Vec<SharedString> {
    Vec::new()
}

/// 지금 보이는 빠른 동작 명령 ID(순서대로).
pub fn quick_items(cx: &App) -> Vec<SharedString> {
    let prefs = shell_prefs(cx).activity.clone();
    arrange_group(&defaults(cx, QUICK), &valid_added(cx, &prefs), &prefs)
}

/// 빠른 동작을 기본 순서의 백의 자리가 바뀔 때마다 나눈 묶음(묶음 사이에 구분선). 사용자가 올린 명령은 마지막 묶음에 붙는다.
pub fn quick_groups(cx: &App) -> Vec<Vec<SharedString>> {
    let defs = defaults(cx, QUICK);
    let key_of = |id: &SharedString| defs.iter().find(|(d, _)| d == id).map_or(u32::MAX, |(_, o)| o / 100);
    let mut out: Vec<Vec<SharedString>> = Vec::new();
    let mut last: Option<u32> = None;
    for id in quick_items(cx) {
        let k = key_of(&id);
        if last != Some(k) {
            out.push(Vec::new());
            last = Some(k);
        }
        out.last_mut().expect("묶음").push(id);
    }
    out
}

/// 지금 보이는 관리 명령 ID(순서대로, 올린 명령은 빠른 동작으로 간다).
pub fn manage_items(cx: &App) -> Vec<SharedString> {
    let prefs = shell_prefs(cx).activity.clone();
    arrange_group(&defaults(cx, MANAGE), &[], &prefs)
}

/// 명령 `id`가 속한 묶음의 보이는 목록과 그 안 위치.
fn group_of(cx: &App, id: &str) -> Option<(&'static str, Vec<SharedString>)> {
    let quick = quick_items(cx);
    if quick.iter().any(|q| q == id) {
        return Some((QUICK, quick));
    }
    let manage = manage_items(cx);
    manage.iter().any(|q| q == id).then_some((MANAGE, manage))
}

/// `id`를 `delta`(−1 위, +1 아래)만큼 옮긴 새 순서. 기본 명령과 올린 명령 경계는 넘지 않는다. 옮길 수 없으면 `None`.
pub fn moved(shown: &[SharedString], is_added: impl Fn(&str) -> bool, id: &str, delta: i32) -> Option<Vec<SharedString>> {
    let ix = shown.iter().position(|s| s == id)?;
    let to = ix as i64 + delta as i64;
    if to < 0 || to as usize >= shown.len() || is_added(&shown[to as usize]) != is_added(id) {
        return None;
    }
    let mut out = shown.to_vec();
    out.swap(ix, to as usize);
    Some(out)
}

/// 보이는 목록을 `new_order`로 바꾼다: 기본 명령은 `order` 재정의, 올린 명령은 `added` 순서.
pub(crate) fn apply_order(prefs: &mut ToolbarPrefs, new_order: &[SharedString], is_added: impl Fn(&str) -> bool) {
    let (added, defs): (Vec<&SharedString>, Vec<&SharedString>) = new_order.iter().partition(|id| is_added(id));
    for (i, id) in defs.into_iter().enumerate() {
        prefs.order.insert(id.to_string(), (i as u32 + 1) * 10);
    }
    let listed: BTreeSet<String> = added.iter().map(|s| s.to_string()).collect();
    let mut next: Vec<String> = added.iter().map(|s| s.to_string()).collect();
    next.extend(prefs.added.iter().filter(|a| !listed.contains(*a)).cloned());
    prefs.added = next;
}

/// 활동 바 명령 `id`를 위(−1)·아래(+1)로 옮길 수 있는가.
pub fn can_move(cx: &App, id: &str, delta: i32) -> bool {
    let Some((_, shown)) = group_of(cx, id) else { return false };
    let reg = ActionRegistry::global(cx);
    moved(&shown, |i| reg.get(i).is_some_and(|s| s.activity_placement().is_none()), id, delta).is_some()
}

/// 활동 바 명령 `id`를 옮긴다. 옮겼으면 `true`.
pub fn move_item(cx: &mut App, id: &str, delta: i32) -> bool {
    let Some((_, shown)) = group_of(cx, id) else { return false };
    let reg = ActionRegistry::global(cx);
    let added: BTreeSet<String> = shown
        .iter()
        .filter(|i| reg.get(i).is_some_and(|s| s.activity_placement().is_none()))
        .map(|i| i.to_string())
        .collect();
    let Some(order) = moved(&shown, |i| added.contains(i), id, delta) else { return false };
    update_shell_prefs(cx, |p| apply_order(&mut p.activity, &order, |i| added.contains(i)));
    cx.refresh_windows();
    true
}

/// 묶음(`QUICK`/`MANAGE`)의 보이는 목록.
fn group_items(cx: &App, group: &str) -> Vec<SharedString> {
    if group == MANAGE { manage_items(cx) } else { quick_items(cx) }
}

/// 끌어 놓기: `from` 번째를 `to` 번째 항목 앞으로 옮긴 새 순서. 기본 명령이 올린 명령 뒤로 가거나 그 반대면 `None`.
pub fn dragged(shown: &[SharedString], is_added: impl Fn(&str) -> bool, from: usize, to: usize) -> Option<Vec<SharedString>> {
    if from >= shown.len() || to > shown.len() || to == from || to == from + 1 {
        return None;
    }
    let mut out = shown.to_vec();
    crate::reorder::move_before(&mut out, from, to);
    let mut seen_added = false;
    for id in &out {
        let a = is_added(id);
        if seen_added && !a {
            return None;
        }
        seen_added |= a;
    }
    Some(out)
}

/// 끌어 놓을 수 있는가(표식 판단).
pub fn can_drag(cx: &App, group: &str, from: usize, to: usize) -> bool {
    let shown = group_items(cx, group);
    let reg = ActionRegistry::global(cx);
    dragged(&shown, |i| reg.get(i).is_some_and(|s| s.activity_placement().is_none()), from, to).is_some()
}

/// 끌어 놓기로 순서를 바꾼다(`[activitybar] order` 저장). 옮겼으면 `true`.
pub fn drag_item(cx: &mut App, group: &str, from: usize, to: usize) -> bool {
    let shown = group_items(cx, group);
    let reg = ActionRegistry::global(cx);
    let added: BTreeSet<String> = shown
        .iter()
        .filter(|i| reg.get(i).is_some_and(|s| s.activity_placement().is_none()))
        .map(|i| i.to_string())
        .collect();
    let Some(order) = dragged(&shown, |i| added.contains(i), from, to) else { return false };
    update_shell_prefs(cx, |p| apply_order(&mut p.activity, &order, |i| added.contains(i)));
    cx.refresh_windows();
    true
}

/// 활동 바를 기본값(기본 집합, 등록 순서)으로. 앱 규칙 밖에 올려 둔 값은 모르는 ID 처럼 남긴다.
pub fn reset(cx: &mut App) {
    let known: BTreeSet<String> = candidates(cx)
        .into_iter()
        .filter(|c| candidate_allowed_id(cx, &c.id))
        .map(|c| c.id.to_string())
        .collect();
    update_shell_prefs(cx, |p| p.activity.reset(&known));
    cx.refresh_windows();
}

/// 우클릭 사용자 지정 메뉴: 눌린 단추의 위/아래 이동 | 지금 집합 체크(개발자 지정 명령만) | 설정·기본값·숨기기.
/// 체크 항목은 주 도구 모음 메뉴와 같은 것이고, 누르거나 Enter 를 눌러도 메뉴가 열린 채 바뀐다.
pub fn fill_menu(mut menu: PopupMenu, on: Option<SharedString>, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let tr = lumi_i18n::global();
    let label = |key: &str| mnemonic_label(&tr.tr(key), ActionRegistry::access_key(key, tr));
    if let Some(id) = on.filter(|id| group_of(cx, id).is_some()) {
        for (key, delta) in [("shell.activity.menu.up", -1), ("shell.activity.menu.down", 1)] {
            let target = id.clone();
            menu = menu.item(
                PopupMenuItem::new(label(key))
                    .disabled(!can_move(cx, &id, delta))
                    .on_click(move |_, _, cx| {
                        move_item(cx, &target, delta);
                    }),
            );
        }
        menu = menu.separator();
    }
    let shown: Vec<SharedString> = quick_items(cx).into_iter().chain(manage_items(cx)).collect();
    // 지금 집합 = 기본 명령 전부(숨긴 것 포함, 다시 켤 수 있게) + 올린 명령
    let mut set: Vec<SharedString> = defaults(cx, QUICK).into_iter().chain(defaults(cx, MANAGE)).map(|(id, _)| id).collect();
    for id in shown {
        if !set.contains(&id) {
            set.push(id);
        }
    }
    for id in set {
        menu = menu.item(crate::toolbar_custom::menu::toggle_item(id, Target::Activity, cx));
    }
    let _ = window;
    menu.separator()
        .item(PopupMenuItem::new(label("shell.activity.menu.customize")).on_click(|_, window, cx| {
            crate::buttons_page::open(crate::buttons_page::ButtonsTab::Activity, window, cx)
        }))
        .item(PopupMenuItem::new(label("shell.activity.menu.reset")).on_click(|_, _, cx| reset(cx)))
        .item(PopupMenuItem::new(label("shell.activity.menu.hide")).on_click(|_, _, cx| {
            let _ = crate::dispatch(cx, "view.activity_bar");
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(x: &str) -> SharedString {
        SharedString::from(x.to_string())
    }
    fn ids(v: &[SharedString]) -> Vec<&str> {
        v.iter().map(|x| x.as_ref()).collect()
    }
    fn defs() -> Vec<(SharedString, u32)> {
        vec![(s("a"), 100), (s("b"), 110), (s("c"), 120)]
    }

    #[test]
    fn arrange_hides_reorders_and_appends_added() {
        let mut p = ToolbarPrefs::default();
        assert_eq!(ids(&arrange_group(&defs(), &[], &p)), ["a", "b", "c"]);
        p.hidden = vec!["b".into()];
        p.order.insert("c".into(), 5);
        assert_eq!(ids(&arrange_group(&defs(), &[s("x"), s("a")], &p)), ["c", "a", "x"], "올린 명령은 끝, 기본 명령 중복은 무시");
    }

    #[test]
    fn move_swaps_inside_default_or_added_only() {
        let shown = vec![s("a"), s("b"), s("x"), s("y")];
        let is_added = |i: &str| i == "x" || i == "y";
        assert_eq!(ids(&moved(&shown, is_added, "b", -1).unwrap()), ["b", "a", "x", "y"]);
        assert!(moved(&shown, is_added, "a", -1).is_none(), "맨 위");
        assert!(moved(&shown, is_added, "b", 1).is_none(), "기본 → 올린 경계는 못 넘음");
        assert_eq!(ids(&moved(&shown, is_added, "y", -1).unwrap()), ["a", "b", "y", "x"]);
        let mut p = ToolbarPrefs { added: vec!["x".into(), "y".into(), "z".into()], ..Default::default() };
        apply_order(&mut p, &moved(&shown, is_added, "y", -1).unwrap(), is_added);
        assert_eq!(p.added, ["y", "x", "z"], "보이지 않는 올린 명령은 뒤에 남는다");
        let mut p = ToolbarPrefs::default();
        apply_order(&mut p, &moved(&shown, is_added, "b", -1).unwrap(), is_added);
        assert_eq!((p.order["b"], p.order["a"]), (10, 20));
    }

    #[test]
    fn fit_counts_items_separators_and_more_button() {
        // 묶음 3 + 2 + 4, 항목 40·구분 9·더 보기 40
        let g = [3, 2, 4];
        assert_eq!(fit_count(&g, 40.0, 9.0, 40.0, 0.0), 9, "못 쟀으면 전부");
        assert_eq!(fit_count(&g, 40.0, 9.0, 40.0, 9.0 * 40.0 + 18.0), 9);
        // 높이 400: 전부는 378 → 들어감
        assert_eq!(fit_count(&g, 40.0, 9.0, 40.0, 400.0), 9);
        // 높이 300: 7개 = 280+18 → 넘침 단추 40 더하면 338 > 300 → 6개 = 240+18+40=298
        assert_eq!(fit_count(&g, 40.0, 9.0, 40.0, 300.0), 6);
        assert_eq!(fit_count(&g, 40.0, 9.0, 40.0, 30.0), 0);
    }
}
