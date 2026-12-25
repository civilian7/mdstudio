//! 보기 형태 셋: 편집기 | 미리보기 | 편집기+미리보기(스플리터). 도구 모음·보기 메뉴에서 고른다(F9 는 차례로 넘긴다).
//!
//! 판정은 설정(`[view] preview`)과 탭 깃발(`preview_only`)만 읽는다 — 메뉴 `enabled_when`·`checked`가 탭·편집기 엔티티를 읽으면
//! 그리는 중 이중 빌림이 되기 때문이다. **문서 나누기(같은 문서 두 칸)는 편집기 단독일 때만** 허용한다(`editor_only`).

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::*;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};

use crate::area::{AreaHandle, docs_state};
use crate::prefs::Prefs;

gpui_kit::actions!(md_view_mode, [ViewModeEditor, ViewModePreview, ViewModeSplit]);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ViewMode {
    Editor,
    Preview,
    Split,
}

/// 지금 탭의 보기 형태.
pub(crate) fn current(cx: &App) -> ViewMode {
    let only = docs_state(cx).active.is_some_and(|t| crate::cmd_gaps::preview_only(t, cx));
    if only {
        return ViewMode::Preview;
    }
    if lumi_shell::app_prefs::<Prefs>(cx).is_some_and(|p| p.view.preview) { ViewMode::Split } else { ViewMode::Editor }
}

/// 문서 나누기를 허용하는가(편집기 단독일 때만).
pub(crate) fn editor_only(cx: &App) -> bool {
    current(cx) == ViewMode::Editor
}

/// 보기 형태를 바꾼다. 편집기 단독이 아니면 나눈 편집기는 하나로 합친다.
pub(crate) fn set(mode: ViewMode, cx: &mut App) {
    let Some(area) = AreaHandle::get(cx) else { return };
    if let Some(tab) = area.read(cx).active_tab() {
        crate::cmd_gaps::set_preview_only(tab.entity_id(), mode == ViewMode::Preview, cx);
    }
    // 미리보기만일 때는 나란히 켜 둔 설정을 건드리지 않는다
    if mode != ViewMode::Preview {
        let want = mode == ViewMode::Split;
        area.update(cx, |a, cx| a.set_preview(want, cx));
    }
    if mode != ViewMode::Editor {
        let area2 = area.clone();
        crate::with_window(cx, move |window, cx| {
            let tabs = area2.read(cx).tabs().to_vec();
            for t in tabs {
                t.update(cx, |t, cx| t.unsplit_if_split(window, cx));
            }
        });
    }
    if let Some(tab) = area.read(cx).active_tab() {
        tab.update(cx, |_, cx| cx.notify());
    }
    // 미리보기만 보기는 편집기가 숨으므로 초점을 미리보기에 줘 키보드로 굴릴 수 있게(그린 뒤에 준다)
    if mode == ViewMode::Preview {
        if let Some(tab) = area.read(cx).active_tab() {
            crate::with_window(cx, move |window, cx| {
                let preview = tab.read(cx).preview_entity().clone();
                let handle = preview.read(cx).focus_handle();
                window.defer(cx, move |window, cx| handle.focus(window, cx));
            });
        }
    }
    // 펜스 코드 색은 미리보기만 보기에서 쉰다 — 편집기가 다시 보이면 다시 건다
    crate::fence_colors::refresh_all(cx);
    lumi_shell::refresh_menus(cx);
}

fn cycle(cx: &mut App) {
    let next = match current(cx) {
        ViewMode::Editor => ViewMode::Split,
        ViewMode::Split => ViewMode::Preview,
        ViewMode::Preview => ViewMode::Editor,
    };
    set(next, cx);
}

/// 메뉴 자리: 보기 > 보기 형태 ▸.
pub(crate) const MENU: &str = "view/mode";

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.add_menu(MENU, 99)?;
    let has_doc = |cx: &App| crate::area::has_docs(cx);
    let is = |m: ViewMode| move |cx: &App| current(cx) == m;
    reg.register(ActionSpec::new("view.mode_editor", ViewModeEditor).icon(Lucide::FileText).menu(MENU, 10).enabled_when(has_doc).checked(is(ViewMode::Editor)))?;
    reg.register(ActionSpec::new("view.mode_split", ViewModeSplit).icon(Lucide::Columns2).menu(MENU, 20).enabled_when(has_doc).checked(is(ViewMode::Split)))?;
    reg.register(ActionSpec::new("view.mode_preview", ViewModePreview).icon(Lucide::Eye).menu(MENU, 30).enabled_when(has_doc).checked(is(ViewMode::Preview)))?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &ViewModeEditor, cx| set(ViewMode::Editor, cx));
    cx.on_action(|_: &ViewModeSplit, cx| set(ViewMode::Split, cx));
    cx.on_action(|_: &ViewModePreview, cx| set(ViewMode::Preview, cx));
    cx.on_action(|_: &crate::TogglePreview, cx| cycle(cx));
}
