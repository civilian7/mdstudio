//! 편집 메뉴의 찾기·바꾸기·다음/이전 찾기. 편집기(포크)의 검색 패널을 연다. 원본 `FindInDoc`·`SourceFind`.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::actions::menus;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};

use crate::area::AreaHandle;

gpui_kit::actions!(md_edit, [EditFind, EditReplace, EditFindNext, EditFindPrevious]);

fn has_doc(cx: &App) -> bool {
    crate::area::has_docs(cx)
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    // 표준 편집: 포크 입력란 액션을 그대로 보낸다(단축키는 포크 키맵, 메뉴는 열기 전 초점인 편집기에 보낸다)
    // 흐림(crate::menu_ctx): 실행 취소·다시 실행 = 그 기록이 있을 때, 잘라내기 = 고칠 수 있는 고른 글, 복사 = 고른 글 또는 미리보기,
    // 붙여넣기 = 글을 고칠 수 있을 때, 모두 선택 = 문서(미리보기 문맥 메뉴에서도)
    use crate::menu_ctx as m;
    let rules: [fn(&App) -> bool; 6] = [m::undo, m::redo, m::write_selection, m::copy, m::write, m::doc];
    for ((id, action, order), rule) in [
        ("edit.undo", Box::new(Undo) as Box<dyn Action>, 10),
        ("edit.redo", Box::new(Redo), 20),
        ("edit.cut", Box::new(Cut), 30),
        ("edit.copy", Box::new(Copy), 40),
        ("edit.paste", Box::new(Paste), 50),
        ("edit.select_all", Box::new(SelectAll), 60),
    ]
    .into_iter()
    .zip(rules)
    {
        let mut spec = ActionSpec::boxed(id, action).menu(menus::EDIT, order).hidden_in_palette().enabled_when(rule);
        // 원본 다시 실행은 Ctrl+Shift+Z(`MD_SHORTCUTS` Shortcuts.pas 503줄, 편집기 기본 표). 포크는 Windows·Linux 에 Ctrl+Y 만 건다.
        // `secondary-`라 맥은 ⌘⇧Z(맥 표준·포크 맥 키와 같다) — 맥에서 ⌃⇧Z 를 메뉴에 보이지 않는다
        if id == "edit.redo" {
            spec = spec.key_in("secondary-shift-z", "Input");
        }
        reg.register(spec)?;
    }
    reg.register(ActionSpec::new("edit.find", EditFind).icon(Lucide::Search).key("secondary-f").menu(menus::EDIT, 100).enabled_when(has_doc))?;
    reg.register(ActionSpec::new("edit.replace", EditReplace).icon(Lucide::Replace).key("secondary-h").menu(menus::EDIT, 110).enabled_when(m::write))?;
    reg.register(ActionSpec::new("edit.find_next", EditFindNext).icon(Lucide::ArrowDown).key("f3").menu(menus::EDIT, 120).enabled_when(has_doc))?;
    reg.register(
        ActionSpec::new("edit.find_previous", EditFindPrevious).icon(Lucide::ArrowUp).key("shift-f3").menu(menus::EDIT, 130).enabled_when(has_doc),
    )?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    // 미리보기만 보기에는 편집기가 안 보이므로 찾기는 미리보기 안에서 한다(찾기 줄·강조)
    cx.on_action(|_: &EditFind, cx| {
        with_area(cx, |a, w, cx| match preview_of_preview_only(a, cx) {
            Some(p) => p.update(cx, |p, cx| p.open_find(w, cx)),
            None => a.open_search(false, cx),
        })
    });
    cx.on_action(|_: &EditReplace, cx| with_area(cx, |a, _, cx| a.open_search(true, cx)));
    cx.on_action(|_: &EditFindNext, cx| with_area(cx, |a, w, cx| step(a, true, w, cx)));
    cx.on_action(|_: &EditFindPrevious, cx| with_area(cx, |a, w, cx| step(a, false, w, cx)));
}

/// 지금 탭이 미리보기만 보기면 그 미리보기.
fn preview_of_preview_only(a: &crate::area::DocArea, cx: &App) -> Option<Entity<crate::preview::Preview>> {
    let tab = a.active_tab()?;
    crate::cmd_gaps::preview_only(tab.entity_id(), cx).then(|| tab.read(cx).preview_entity().clone())
}

/// 다음·이전 찾기: 미리보기만 보기면 미리보기 안에서(찾기 줄이 없으면 연다), 아니면 편집기에서.
fn step(a: &mut crate::area::DocArea, forward: bool, w: &mut Window, cx: &mut Context<crate::area::DocArea>) {
    match preview_of_preview_only(a, cx) {
        Some(p) => p.update(cx, |p, cx| if p.find_open() { p.find_next(forward, cx) } else { p.open_find(w, cx) }),
        None => a.find_step(forward, w, cx),
    }
}

fn with_area(cx: &mut App, f: impl FnOnce(&mut crate::area::DocArea, &mut Window, &mut Context<crate::area::DocArea>) + 'static) {
    let Some(area) = AreaHandle::get(cx) else { return };
    crate::with_window(cx, move |window, cx| {
        area.update(cx, |a, cx| f(a, window, cx));
    });
}

/// 다음/이전 찾기에서 못 찾았을 때의 알림 문구.
pub(crate) fn not_found(query: &str) -> String {
    t!("edit.find_none", query = query.to_string())
}
