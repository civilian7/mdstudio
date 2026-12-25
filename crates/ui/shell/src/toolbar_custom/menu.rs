//! 도구 모음 사용자 지정 메뉴(우클릭·`toolbar.customize`)와 넘침(`»`) 메뉴.
//!
//! 사용자 지정 메뉴: ① 지금 도구 모음 집합(기본 명령 + 올린 명령, 도구 모음과 같은 묶음 순서·구분선)의 체크 항목
//! ② `더 추가 ▸` — 메뉴 막대 구조 그대로(파일 ▸, 편집 ▸ 줄 ▸ …) 모든 후보의 체크 항목 ③ 기본값으로 되돌리기 ·
//! 사용자 지정...(설정 「도구 모음·단추」 쪽) · 도구 모음 숨기기. 체크 항목은 아이콘 + 이름 + 지금 단축키 키캡이고, 누르거나 Enter 를 눌러도
//! **메뉴가 열린 채** 바뀐다(포크 `PopupMenuItem::keep_open`): 여러 개를 잇달아 고른다. 체크 표시는 그릴 때마다 설정을 읽는다
//! (메뉴를 다시 만들지 않아 키보드 고른 자리가 남는다).

use lumi_theme::TextRoleExt as _;
use gpui_kit::component::{ActiveTheme as _, 
    Icon, IconName, Sizable as _, h_flex,
    menu::{PopupMenu, PopupMenuItem},
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Candidate, FLAT_MENU_LIMIT, MenuRow, Target, candidates, current_items, menu_rows_with};
use crate::prefs::shell_prefs;
use crate::registry::{ActionRegistry, mnemonic_label};

/// 사용자 지정 메뉴를 채운다.
pub fn fill(mut menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let cands = candidates(cx);
    let items = current_items(&cands, &shell_prefs(cx).toolbar);
    let ends = ActionRegistry::global(cx).toolbar_end_groups().clone();
    for row in menu_rows_with(&items, &shell_prefs(cx).toolbar, FLAT_MENU_LIMIT, &ends) {
        menu = match row {
            MenuRow::Separator => menu.separator(),
            MenuRow::Toggle(id) => menu.item(toggle_item(id, Target::Toolbar, cx)),
            MenuRow::Group { group, ids } => menu.submenu(super::group_title(&group), window, cx, move |mut sub, _, cx| {
                for id in &ids {
                    sub = sub.item(toggle_item(id.clone(), Target::Toolbar, cx));
                }
                sub
            }),
        };
    }
    let tr = lumi_i18n::global();
    let label = |key: &str| mnemonic_label(&tr.tr(key), ActionRegistry::access_key(key, tr));
    // 더 추가 ▸ : 메뉴 막대 구조 그대로 + 메뉴 막대에 없는 후보(기본 도구 모음에서 뺀 명령, `set_toolbar_candidate`)는 끝 묶음
    let extra: Vec<SharedString> = cands.iter().filter(|c| c.menu.is_none() && c.default.is_none()).map(|c| c.id.clone()).collect();
    let menu_cands: std::rc::Rc<Vec<Candidate>> = std::rc::Rc::new(cands.into_iter().filter(|c| c.menu.is_some()).collect());
    menu = menu.separator().submenu(label("shell.toolbar.menu.more"), window, cx, move |sub, window, cx| {
        let mut sub = fill_tree(sub, "", &menu_cands, Target::Toolbar, window, cx);
        if !extra.is_empty() {
            sub = sub.separator();
            for id in &extra {
                sub = sub.item(toggle_item(id.clone(), Target::Toolbar, cx));
            }
        }
        sub
    });
    let toolbar_on = crate::toolbar_shown(cx);
    menu.separator()
        .item(PopupMenuItem::new(label("shell.toolbar.menu.reset")).on_click(|_, _, cx| super::reset(cx)))
        .item(
            PopupMenuItem::new(label("shell.toolbar.menu.customize"))
                .on_click(|_, window, cx| crate::buttons_page::open(crate::buttons_page::ButtonsTab::Toolbar, window, cx)),
        )
        .item(
            PopupMenuItem::new(label(if toolbar_on { "shell.toolbar.menu.hide" } else { "shell.toolbar.menu.show" }))
                .on_click(|_, _, cx| {
                    let _ = crate::dispatch(cx, "view.toggle_toolbar");
                }),
        )
}

/// 편집기 도구 모음 사용자 지정 메뉴(줄 오른쪽 누르기): ① 지금 구성(보이는 묶음의 기본 단추 + 올린 명령, 줄과 같은 차례·구분선)의
/// 체크 항목 ② `더 추가 ▸`(메뉴 막대 구조 그대로, 아이콘 있는 명령) ③ 기본값으로 되돌리기 · 사용자 지정... . 꺼 둔 묶음(밴드)의
/// 단추는 ①에 나오지 않는다(보기 > 도구 모음 ▸ 으로 켠다 — 그 켜기/끄기는 그대로).
pub fn fill_editor(mut menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let cands = super::editor_candidates(cx);
    let prefs = shell_prefs(cx).editor_toolbar.clone();
    let items: Vec<_> = current_items(&cands, &prefs)
        .into_iter()
        .filter(|(g, ..)| g.as_ref() == super::ADDED_GROUP || super::group_shown(cx, g))
        .collect();
    for row in menu_rows_with(&items, &prefs, FLAT_MENU_LIMIT, &Default::default()) {
        menu = match row {
            MenuRow::Separator => menu.separator(),
            MenuRow::Toggle(id) => menu.item(toggle_item(id, Target::EditorToolbar, cx)),
            MenuRow::Group { group, ids } => menu.submenu(super::group_title(&group), window, cx, move |mut sub, _, cx| {
                for id in &ids {
                    sub = sub.item(toggle_item(id.clone(), Target::EditorToolbar, cx));
                }
                sub
            }),
        };
    }
    let tr = lumi_i18n::global();
    let label = |key: &str| mnemonic_label(&tr.tr(key), ActionRegistry::access_key(key, tr));
    let extra: Vec<SharedString> = cands.iter().filter(|c| c.menu.is_none() && c.default.is_none()).map(|c| c.id.clone()).collect();
    let menu_cands: std::rc::Rc<Vec<Candidate>> = std::rc::Rc::new(cands.into_iter().filter(|c| c.menu.is_some()).collect());
    menu = menu.separator().submenu(label("shell.toolbar.menu.more"), window, cx, move |sub, window, cx| {
        let mut sub = fill_tree(sub, "", &menu_cands, Target::EditorToolbar, window, cx);
        if !extra.is_empty() {
            sub = sub.separator();
            for id in &extra {
                sub = sub.item(toggle_item(id.clone(), Target::EditorToolbar, cx));
            }
        }
        sub
    });
    menu.separator()
        .item(PopupMenuItem::new(label("shell.toolbar.menu.reset")).on_click(|_, _, cx| super::reset_editor(cx)))
        .item(
            PopupMenuItem::new(label("shell.toolbar.menu.customize"))
                .on_click(|_, window, cx| crate::buttons_page::open(crate::buttons_page::ButtonsTab::EditorToolbar, window, cx)),
        )
}

/// `path` 바로 아래 항목과 하위 메뉴(메뉴 막대 순서). `path`가 비면 최상위 메뉴들.
pub(crate) fn fill_tree(
    mut menu: PopupMenu,
    path: &str,
    cands: &std::rc::Rc<Vec<Candidate>>,
    target: Target,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let mut seen: Vec<String> = Vec::new();
    let mut last_order: Option<u32> = None;
    let depth = if path.is_empty() { 0 } else { path.split('/').count() };
    for c in cands.iter() {
        let Some(m) = c.menu.as_deref() else { continue };
        let inside = path.is_empty() || m == path || m.starts_with(&format!("{path}/"));
        if !inside {
            continue;
        }
        if m == path {
            // 같은 메뉴 안 묶음(백의 자리)이 바뀌면 구분선 — 메뉴 막대와 같은 모양.
            let order = *c.sort.last().unwrap_or(&0);
            if last_order.is_some_and(|o| o / 100 != order / 100) {
                menu = menu.separator();
            }
            last_order = Some(order);
            menu = menu.item(toggle_item(c.id.clone(), target, cx));
        } else {
            let child: String = m.split('/').take(depth + 1).collect::<Vec<_>>().join("/");
            if seen.contains(&child) {
                continue;
            }
            seen.push(child.clone());
            let title = ActionRegistry::global(cx).menu_title(&child, lumi_i18n::global());
            let cands = cands.clone();
            menu = menu.submenu(title, window, cx, move |sub, window, cx| fill_tree(sub, &child, &cands, target, window, cx));
        }
    }
    menu
}

/// 넘침(`»`) 메뉴: 창이 좁아 감춘 단추들(아이콘·이름·키캡·체크·흐림은 메뉴 막대와 같다).
pub fn fill_overflow(mut menu: PopupMenu, ids: &[SharedString], cx: &App) -> PopupMenu {
    let reg = ActionRegistry::global(cx);
    let tr = lumi_i18n::global();
    for id in ids {
        if let Some(spec) = reg.get(id) {
            menu = menu.menu_with_check_and_disabled(
                reg.title(id, tr),
                spec.is_checked(cx),
                spec.action().boxed_clone(),
                !spec.is_enabled(cx),
            );
        }
    }
    menu
}

/// 단추 하나의 체크 항목(아이콘 + 이름 + 단축키 키캡 + 체크). 그릴 때마다 지금 보임 여부·키를 읽는다.
pub(crate) fn toggle_item(id: SharedString, target: Target, cx: &App) -> PopupMenuItem {
    let reg = ActionRegistry::global(cx);
    let title: SharedString = reg.title(&id, lumi_i18n::global()).into();
    let icon = reg.get(&id).and_then(|s| s.icon_name().cloned());
    let render_id = id.clone();
    PopupMenuItem::element(move |window, cx| {
        let shown = super::is_shown_in(cx, &render_id, target);
        let other = super::elsewhere(cx, &render_id, target);
        let key = super::keycap(&render_id, window, cx);
        let sel = render_id.clone();
        let check = render_id.clone();
        h_flex()
            .w_full()
            .gap_3()
            .items_center()
            .debug_selector(move || format!("lumi-tb-menu-{sel}"))
            .child(div().flex_1().min_w_0().child(title.clone()))
            .children(other.map(|t| div().flex_none().text_color(cx.theme().muted_foreground).text_small().child(t)))
            .children(key)
            .child(
                div()
                    .flex_none()
                    .w(lumi_theme::layout::IconSize::Medium.px(cx))
                    .when(shown, |d| {
                        d.debug_selector(move || format!("lumi-tb-menu-check-{check}"))
                            .child(Icon::new(IconName::Check).xsmall())
                    }),
            )
    })
    .when_some(icon, |item, icon| item.icon(Icon::new(icon)))
    .keep_open(true)
    .on_click(move |_, _, cx| super::toggle_in(cx, &id, target))
}
