//! 상태 표시줄 칩 사용자 지정(2026-10-27, 도구 모음 사용자 지정 [`crate::toolbar_custom`]과 같은 방식).
//!
//! 상태 표시줄의 칩(연결·줄:열·줄 끝 …)은 [`register_chip`]으로 이름을 등록한다. 상태 표시줄을 오른쪽 누르면 칩마다
//! 체크 항목이 든 메뉴가 열리고([`fill_menu`], 메뉴가 열린 채 켜고 끈다), 끈 칩 ID 는 설정 `[statusbar] hidden`에 남는다.
//! 칩을 그리는 쪽은 [`shown`]으로 보일지 정한다. 기본은 모두 보임, 모르는 ID 는 설정에 남는다.
//!
//! 칩의 **순서·묶음**은 그리는 쪽(앱 `StatusArea`)이 정한다. 언어·테마는 칩이 아니라 제목 표시줄 단추다(2026-10-30). 여기 등록 순서는 메뉴 순서와 묶음 사이 구분선에만
//! 쓰인다(`group`이 바뀌면 구분선).

use std::collections::BTreeSet;
use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, h_flex,
    menu::{PopupMenu, PopupMenuItem},
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde::{Deserialize, Deserializer, Serialize};

use crate::prefs::{shell_prefs, update_shell_prefs};

/// 설정 `[statusbar]`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StatusbarPrefs {
    /// 끈 칩 ID(정렬·중복 없음으로 저장).
    #[serde(deserialize_with = "lenient_ids", skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<String>,
    /// 칩 순서(사용자가 바꾼 구역만, 구역 안 보이는 순서대로 칩 ID 를 이어 붙인다). 기본 순서와 같은 구역은 저장하지 않는다.
    /// 모르는 ID 는 보존. 구역 경계는 넘지 않는다([`FIXED_GROUP`]은 순서 고정).
    #[serde(deserialize_with = "lenient_order", skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
}

/// 순서를 바꿀 수 없는 구역(왼쪽 연결·알림 칩 — 사이에 진행 문구가 끼어 있다).
pub const FIXED_GROUP: u8 = 0;

impl StatusbarPrefs {
    pub fn is_default(&self) -> bool {
        self.hidden.is_empty() && self.order.is_empty()
    }

    pub fn is_hidden(&self, id: &str) -> bool {
        self.hidden.iter().any(|h| h == id)
    }

    /// 보임/숨김을 정한다.
    pub fn set_shown(&mut self, id: &str, show: bool) {
        self.hidden.retain(|h| h != id);
        if !show {
            self.hidden.push(id.to_string());
            self.hidden.sort();
        }
    }

    /// 기본값으로: `known`(지금 앱이 아는 칩)의 숨김만 푼다. 모르는 ID 는 남긴다.
    pub fn reset(&mut self, known: &BTreeSet<String>) {
        self.hidden.retain(|h| !known.contains(h));
        self.order.retain(|h| !known.contains(h));
    }

    /// 한 구역의 순서를 정한다. `default` = 그 구역 칩의 기본(등록) 순서, `seq` = 원하는 순서. 같으면 저장 항목을 지운다.
    pub fn set_group_order(&mut self, default: &[&str], seq: &[&str]) {
        self.order.retain(|o| !default.contains(&o.as_str()));
        if seq != default {
            self.order.extend(seq.iter().map(|s| s.to_string()));
        }
    }

    /// 칩을 그리는 순서로 늘어놓는다. `items` = (칩 ID, 값)을 기본 순서로. 저장된 순서에 있는 칩은 그 순서로 앞에,
    /// 없는 칩(새로 생긴 칩)은 기본 순서로 뒤에. 접힘 우선순위와는 무관하다(보이는 순서만).
    pub fn arrange<T>(&self, items: Vec<(&str, T)>) -> Vec<T> {
        let mut keyed: Vec<((usize, usize), T)> = items
            .into_iter()
            .enumerate()
            .map(|(i, (id, v))| (self.order.iter().position(|o| o == id).map_or((1, i), |p| (0, p)), v))
            .collect();
        keyed.sort_by_key(|(k, _)| *k);
        keyed.into_iter().map(|(_, v)| v).collect()
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Lenient<T> {
    Ok(T),
    Bad(serde::de::IgnoredAny),
}

impl<T> Lenient<T> {
    fn ok(self) -> Option<T> {
        match self {
            Lenient::Ok(v) => Some(v),
            Lenient::Bad(_) => None,
        }
    }
}

fn lenient_ids<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let Some(list) = Lenient::<Vec<Lenient<String>>>::deserialize(d)?.ok() else {
        log::warn!("설정 [statusbar] hidden 형식이 맞지 않아 기본값(빈 목록)으로 읽음");
        return Ok(Vec::new());
    };
    let mut out: Vec<String> = Vec::new();
    for id in list.into_iter().filter_map(Lenient::ok) {
        if !id.is_empty() && !out.contains(&id) {
            out.push(id);
        }
    }
    out.sort();
    Ok(out)
}

fn lenient_order<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let Some(list) = Lenient::<Vec<Lenient<String>>>::deserialize(d)?.ok() else {
        log::warn!("설정 [statusbar] order 형식이 맞지 않아 기본값(빈 목록)으로 읽음");
        return Ok(Vec::new());
    };
    let mut out: Vec<String> = Vec::new();
    for id in list.into_iter().filter_map(Lenient::ok) {
        if !id.is_empty() && !out.contains(&id) {
            out.push(id);
        }
    }
    Ok(out)
}

/// `[statusbar]` 절 읽기(형식이 통째로 다르면 기본값).
pub(crate) fn lenient_prefs<'de, D: Deserializer<'de>>(d: D) -> Result<StatusbarPrefs, D::Error> {
    Ok(Lenient::<StatusbarPrefs>::deserialize(d)?.ok().unwrap_or_else(|| {
        log::warn!("설정 [statusbar] 형식이 맞지 않아 기본값으로 읽음");
        StatusbarPrefs::default()
    }))
}

/// 등록된 칩 하나.
#[derive(Clone, Debug, PartialEq)]
pub struct ChipDef {
    pub id: &'static str,
    /// 메뉴에 보일 이름의 문구 키.
    pub title_key: &'static str,
    /// 묶음 번호. 바뀌면 메뉴에 구분선.
    pub group: u8,
}

#[derive(Default)]
struct Registry(Vec<ChipDef>);

impl Global for Registry {}

/// 칩을 등록한다(같은 ID 는 한 번만 — 앱이 여러 번 만들어도 된다).
pub fn register_chip(cx: &mut App, id: &'static str, title_key: &'static str, group: u8) {
    if !cx.has_global::<Registry>() {
        cx.set_global(Registry::default());
    }
    let reg = cx.global_mut::<Registry>();
    if !reg.0.iter().any(|c| c.id == id) {
        reg.0.push(ChipDef { id, title_key, group });
    }
}

/// 등록된 칩(등록 순서).
pub fn chips(cx: &App) -> Vec<ChipDef> {
    cx.try_global::<Registry>().map(|r| r.0.clone()).unwrap_or_default()
}

/// 한 구역의 칩을 그리는 순서로(`items` = (칩 ID, 값) 기본 순서). 고정 구역은 그대로.
pub fn arrange_chips<T>(cx: &App, group: u8, items: Vec<(&str, T)>) -> Vec<T> {
    if group == FIXED_GROUP {
        return items.into_iter().map(|(_, v)| v).collect();
    }
    shell_prefs(cx).statusbar.arrange(items)
}

/// 칩 `id`를 같은 구역의 칩 `onto` 자리로 옮긴다(보이지 않는 칩의 저장 순서는 그대로 두고 상대 위치만 맞춘다).
/// 순서는 `order`에 저장된다. 옮겼으면 `true`. 고정 구역·다른 구역·모르는 칩이면 아무 일 없음.
pub fn move_chip(cx: &mut App, id: &str, onto: &str) -> bool {
    let defs = chips(cx);
    let Some(g) = defs.iter().find(|d| d.id == id).map(|d| d.group) else { return false };
    if g == FIXED_GROUP || id == onto || !defs.iter().any(|d| d.id == onto && d.group == g) {
        return false;
    }
    let default: Vec<&'static str> = defs.iter().filter(|d| d.group == g).map(|d| d.id).collect();
    let prefs = shell_prefs(cx).statusbar.clone();
    let mut full: Vec<&'static str> = prefs.arrange(default.iter().map(|i| (*i, *i)).collect());
    let (Some(from), Some(to)) = (full.iter().position(|x| *x == id), full.iter().position(|x| *x == onto)) else { return false };
    let item = full.remove(from);
    full.insert(to, item);
    update_shell_prefs(cx, |p| p.statusbar.set_group_order(&default, &full));
    cx.refresh_windows();
    true
}

/// 한 구역의 칩 요소를 그리는 순서로 늘어놓고 칩마다 **끌기**를 단다(같은 구역 안에서만 자리 바꾸기, 구역 밖에 놓으면 무시,
/// 고정 구역·`locked`(배치 잠금)는 끌기 없음). 칩 위에서 이동 임계값을 넘겨 끌 때만 시작하므로 누르기(클릭)·드롭다운은 그대로다.
pub fn arrange_chip_elements(cx: &App, group: u8, items: Vec<(&'static str, AnyElement)>) -> Vec<AnyElement> {
    if group == FIXED_GROUP || crate::reorder::is_locked(cx) || items.len() < 2 {
        return arrange_chips(cx, group, items);
    }
    let ordered: Vec<(&'static str, AnyElement)> = shell_prefs(cx).statusbar.arrange(items.into_iter().map(|(id, e)| (id, (id, e))).collect());
    let ids: Rc<Vec<&'static str>> = Rc::new(ordered.iter().map(|(id, _)| *id).collect());
    let scope = SharedString::from(format!("lumi-statusbar-{group}"));
    let accent = cx.theme().primary;
    let tr = lumi_i18n::global();
    let defs = chips(cx);
    ordered
        .into_iter()
        .enumerate()
        .map(|(ix, (id, el))| {
            let label = defs.iter().find(|d| d.id == id).map_or_else(|| SharedString::from(id), |d| SharedString::from(tr.tr(d.title_key)));
            let aria = lumi_i18n::t!("shell.statusbar.chip_aria", name = label.to_string());
            let cell = div()
                .id(SharedString::from(format!("lumi-sb-chip-{id}")))
                .debug_selector(move || format!("lumi-sb-chip-{id}"))
                .aria_label(SharedString::from(aria))
                .flex_none()
                .child(el);
            let cell = crate::reorder::attach_source(cell, true, scope.clone(), ix, id, None, label);
            // 키보드 대안: 칩(단추)에 초점이 있을 때 Alt+←/→ 로 같은 구역 안 이웃 칩과 자리를 바꾼다(Tab 으로 칩에 간다)
            let neighbors = ids.clone();
            let cell = cell.key_context(crate::reorder::KEY_CONTEXT_H).on_action(move |a: &crate::reorder::MoveBack, _, cx| {
                let _ = a;
                if let Some(other) = ix.checked_sub(1).and_then(|k| neighbors.get(k)) {
                    move_chip(cx, id, other);
                }
            });
            let neighbors = ids.clone();
            let cell = cell.on_action(move |_: &crate::reorder::MoveForward, _, cx| {
                if let Some(other) = neighbors.get(ix + 1) {
                    move_chip(cx, id, other);
                }
            });
            let ids = ids.clone();
            crate::reorder::attach_slot_target(
                cell,
                scope.clone(),
                ix,
                accent,
                Rc::new(move |from, to, _, cx| {
                    if let (Some(a), Some(b)) = (ids.get(from), ids.get(to)) {
                        move_chip(cx, a, b);
                    }
                }),
            )
            .into_any_element()
        })
        .collect()
}

/// 칩이 보이는가(꺼 두지 않았으면 보인다).
pub fn shown(cx: &App, id: &str) -> bool {
    !shell_prefs(cx).statusbar.is_hidden(id)
}

/// 칩 하나 보임/숨김을 바꾸고 다시 그린다(설정은 조용해진 뒤 저장).
pub fn toggle(cx: &mut App, id: &str) {
    let show = !shown(cx, id);
    update_shell_prefs(cx, |p| p.statusbar.set_shown(id, show));
    cx.refresh_windows();
}

/// 모든 칩을 보이게(기본값).
pub fn reset(cx: &mut App) {
    let known: BTreeSet<String> = chips(cx).iter().map(|c| c.id.to_string()).collect();
    update_shell_prefs(cx, |p| p.statusbar.reset(&known));
    cx.refresh_windows();
}

/// 사용자 지정 메뉴를 채운다: 칩마다 체크 항목(메뉴가 열린 채 바뀐다), 묶음 사이 구분선, 끝에 기본값으로.
pub fn fill_menu(mut menu: PopupMenu, _window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let tr = lumi_i18n::global();
    let mut last: Option<u8> = None;
    for def in chips(cx) {
        if last.is_some_and(|g| g != def.group) {
            menu = menu.separator();
        }
        last = Some(def.group);
        menu = menu.item(chip_item(def.id, tr.tr(def.title_key), cx));
    }
    menu.separator()
        .item(PopupMenuItem::new(tr.tr("shell.statusbar.customize")).on_click(|_, window, cx| crate::buttons_page::open(crate::buttons_page::ButtonsTab::Statusbar, window, cx)))
        .item(PopupMenuItem::new(tr.tr("shell.statusbar.reset")).on_click(|_, _, cx| reset(cx)))
}

/// 체크 항목: 이름 + 오른쪽 체크. 그릴 때마다 지금 설정을 읽는다.
fn chip_item(id: &'static str, title: String, cx: &App) -> PopupMenuItem {
    let _ = cx;
    PopupMenuItem::element(move |_, cx| {
        let on = shown(cx, id);
        let title = title.clone();
        h_flex()
            .w_full()
            .gap_3()
            .items_center()
            .debug_selector(move || format!("lumi-statusbar-menu-{id}"))
            .child(div().flex_1().min_w_0().child(title))
            .child(
                div()
                    .flex_none()
                    .w(lumi_theme::layout::IconSize::Medium.px(cx))
                    .when(on, |d| d.debug_selector(move || format!("lumi-statusbar-menu-check-{id}")).child(Icon::new(IconName::Check).xsmall())),
            )
    })
    .keep_open(true)
    .on_click(move |_, _, cx| toggle(cx, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn hidden_ids_round_trip_sorted_and_unique() {
        let mut p = StatusbarPrefs::default();
        assert!(p.is_default());
        p.set_shown("eol", false);
        p.set_shown("caret", false);
        p.set_shown("eol", false);
        assert_eq!(p.hidden, vec!["caret", "eol"]);
        assert!(p.is_hidden("eol") && !p.is_hidden("indent"));
        p.set_shown("caret", true);
        assert_eq!(p.hidden, vec!["eol"]);
    }

    #[test]
    fn reset_only_clears_known_ids() {
        let mut p = StatusbarPrefs { hidden: vec!["eol".into(), "plugin-chip".into()], order: vec!["eol".into(), "x".into()] };
        p.reset(&["eol".to_string()].into_iter().collect());
        assert_eq!(p.hidden, vec!["plugin-chip"]);
        assert_eq!(p.order, vec!["x"]);
    }

    #[test]
    fn group_order_saves_only_differences_and_arranges() {
        let mut p = StatusbarPrefs::default();
        let g1 = ["caret", "encoding", "eol"];
        p.set_group_order(&g1, &["eol", "caret", "encoding"]);
        p.set_group_order(&["a", "b"], &["a", "b"]);
        assert_eq!(p.order, ["eol", "caret", "encoding"], "기본과 같은 구역은 저장 안 함");
        assert_eq!(p.arrange(vec![("caret", 1), ("encoding", 2), ("eol", 3)]), [3, 1, 2]);
        assert_eq!(p.arrange(vec![("caret", 1), ("eol", 3), ("new", 9)]), [3, 1, 9], "없는 칩·숨은 칩은 건너뛰고 새 칩은 뒤");
        p.order.push("unknown".into());
        p.set_group_order(&g1, &g1);
        assert_eq!(p.order, ["unknown"], "기본으로 돌리면 그 구역만 지우고 모르는 ID 는 남긴다");
    }

    #[test]
    fn broken_order_falls_back() {
        #[derive(Deserialize)]
        struct W {
            #[serde(default, deserialize_with = "lenient_prefs")]
            statusbar: StatusbarPrefs,
        }
        let ok: W = toml_edit::de::from_str("[statusbar]
order = [\"b\", 3, \"a\", \"b\"]
").unwrap();
        assert_eq!(ok.statusbar.order, ["b", "a"]);
        let bad: W = toml_edit::de::from_str("[statusbar]
order = 7
hidden = [\"x\"]
").unwrap();
        assert!(bad.statusbar.order.is_empty() && bad.statusbar.hidden == ["x"], "그 값만 기본");
    }

    #[test]
    fn broken_values_fall_back_to_defaults() {
        #[derive(Deserialize)]
        struct W {
            #[serde(default, deserialize_with = "lenient_prefs")]
            statusbar: StatusbarPrefs,
        }
        let ok: W = toml_edit::de::from_str("[statusbar]\nhidden = [\"b\", \"a\", \"a\", 3]\n").unwrap();
        assert_eq!(ok.statusbar.hidden, vec!["a", "b"]);
        let bad: W = toml_edit::de::from_str("statusbar = 5\n").unwrap();
        assert!(bad.statusbar.is_default());
        let bad: W = toml_edit::de::from_str("[statusbar]\nhidden = \"x\"\n").unwrap();
        assert!(bad.statusbar.is_default());
    }
}
