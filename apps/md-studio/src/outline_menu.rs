//! 목차 창 줄의 오른쪽 누르기 메뉴(2026-11-07). 줄 종류마다 묶음 하나 — 그 종류에 맞는 항목만:
//!
//! | 묶음 | 항목 |
//! |---|---|
//! | 제목 | 이동 · 이 절 선택 \| 접기 · 펼치기 · 하위 모두 접기 · 하위 모두 펼치기 \| 제목 수준 올리기 · 내리기 \| 이 절 복사 \| 이 절 삭제... |
//! | 그림 | 이동 \| 그림 열기 · 그림 주소 복사 |
//! | 표 | 이동 · 표 편집... |
//! | 묶음 머리 줄 | 접기 · 펼치기 \| 하위 모두 접기 · 하위 모두 펼치기 |
//!
//! - 레지스트리 문맥 메뉴(`place_popup`)라 접근 키 겹침·구분선 시험이 함께 본다. 명령은 팔레트에 숨긴다.
//! - 판정(`enabled_when`)은 오른쪽 누른 순간 목차 창이 계산해 둔 사본([`Target`], 전역)만 읽는다 — 탭·편집기 엔터티를 판정
//!   안에서 읽지 않는다(메뉴를 만드는 도중 이중 빌림).
//! - 글을 고치는 항목(수준 올리기/내리기·삭제)은 목차가 지금 글 판과 같을 때만 한다(아니면 알림). 삭제는 파괴 확인(처음 초점 =
//!   취소), 모두 실행 취소 한 번.

use gpui_kit::*;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};

use crate::outline::{OutlineHandle, OutlinePanel};

pub(crate) const HEADING_POPUP: &str = "md_outline_heading";
pub(crate) const FIGURE_POPUP: &str = "md_outline_figure";
pub(crate) const TABLE_POPUP: &str = "md_outline_table";
pub(crate) const GROUP_POPUP: &str = "md_outline_group";

gpui_kit::actions!(
    md_outline_menu,
    [
        OutlineGo,
        OutlineSelectSection,
        OutlineFold,
        OutlineUnfold,
        OutlineFoldChildren,
        OutlineUnfoldChildren,
        OutlineFoldAll,
        OutlineUnfoldAll,
        OutlinePromote,
        OutlineDemote,
        OutlineCopySection,
        OutlineDeleteSection,
        OutlineOpenImage,
        OutlineCopyImageUrl,
        OutlineEditTable,
    ]
);

/// 줄 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Heading,
    Figure,
    Table,
    Group,
    /// 연결된 문서 줄(앞맺음 `links:`) — 문맥 메뉴 없음.
    Link,
}

/// 메뉴를 연 줄과 그 줄에서 할 수 있는 것(오른쪽 누른 순간 계산).
#[derive(Clone, Debug)]
pub(crate) struct Target {
    pub row: usize,
    pub line: usize,
    pub kind: Kind,
    /// 계산한 때의 목차 줄 판(바뀌었으면 하지 않는다).
    pub rows_gen: u64,
    pub can_fold: bool,
    pub can_unfold: bool,
    pub can_fold_children: bool,
    pub can_unfold_children: bool,
    pub can_promote: bool,
    pub can_demote: bool,
    /// 그림 주소(그림 줄만).
    pub image: Option<String>,
}

#[derive(Default)]
struct MenuTarget(Option<Target>);

impl Global for MenuTarget {}

pub(crate) fn set_target(t: Target, cx: &mut App) {
    cx.set_global(MenuTarget(Some(t)));
}

pub(crate) fn clear_target(cx: &mut App) {
    cx.set_global(MenuTarget(None));
}

fn target(cx: &App) -> Option<Target> {
    cx.try_global::<MenuTarget>().and_then(|t| t.0.clone())
}

/// 메뉴 대상(시험).
#[cfg(test)]
pub(crate) fn target_for_test(cx: &App) -> Option<Target> {
    target(cx)
}

/// 지금 대상 줄의 메뉴 묶음(빈 자리를 눌렀으면 `None` — 메뉴 없음).
pub(crate) fn target_group(cx: &App) -> Option<&'static str> {
    Some(match target(cx)?.kind {
        Kind::Link => return None,
        Kind::Heading => HEADING_POPUP,
        Kind::Figure => FIGURE_POPUP,
        Kind::Table => TABLE_POPUP,
        Kind::Group => GROUP_POPUP,
    })
}

fn is(kind: Kind) -> impl Fn(&App) -> bool + 'static {
    move |cx| target(cx).is_some_and(|t| t.kind == kind)
}

fn flag(f: fn(&Target) -> bool) -> impl Fn(&App) -> bool + 'static {
    move |cx| target(cx).is_some_and(|t| f(&t))
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.register(ActionSpec::new("outline.go", OutlineGo).hidden_in_palette().enabled_when(|cx| target(cx).is_some_and(|t| t.kind != Kind::Group)))?;
    reg.register(ActionSpec::new("outline.select_section", OutlineSelectSection).hidden_in_palette().enabled_when(is(Kind::Heading)))?;
    reg.register(ActionSpec::new("outline.fold", OutlineFold).hidden_in_palette().enabled_when(flag(|t| t.can_fold)))?;
    reg.register(ActionSpec::new("outline.unfold", OutlineUnfold).hidden_in_palette().enabled_when(flag(|t| t.can_unfold)))?;
    reg.register(ActionSpec::new("outline.fold_children", OutlineFoldChildren).hidden_in_palette().enabled_when(flag(|t| t.can_fold_children)))?;
    reg.register(ActionSpec::new("outline.unfold_children", OutlineUnfoldChildren).hidden_in_palette().enabled_when(flag(|t| t.can_unfold_children)))?;
    // 목차 전체: 어느 줄에서 열어도 끝에 있다(도구 줄 단추 대신 — 2026-11-11, 모든 화면 같은 방식)
    reg.register(ActionSpec::new("outline.fold_all", OutlineFoldAll).icon(gpui_kit::assets::IconName::ChevronsDownUp).hidden_in_palette())?;
    reg.register(ActionSpec::new("outline.unfold_all", OutlineUnfoldAll).icon(gpui_kit::assets::IconName::ChevronsUpDown).hidden_in_palette())?;
    reg.register(ActionSpec::new("outline.promote", OutlinePromote).hidden_in_palette().enabled_when(flag(|t| t.can_promote)))?;
    reg.register(ActionSpec::new("outline.demote", OutlineDemote).hidden_in_palette().enabled_when(flag(|t| t.can_demote)))?;
    reg.register(ActionSpec::new("outline.copy_section", OutlineCopySection).hidden_in_palette().enabled_when(is(Kind::Heading)))?;
    reg.register(ActionSpec::new("outline.delete_section", OutlineDeleteSection).hidden_in_palette().enabled_when(is(Kind::Heading)))?;
    reg.register(ActionSpec::new("outline.open_image", OutlineOpenImage).hidden_in_palette().enabled_when(flag(|t| t.image.is_some())))?;
    reg.register(ActionSpec::new("outline.copy_image_url", OutlineCopyImageUrl).hidden_in_palette().enabled_when(flag(|t| t.image.is_some())))?;
    reg.register(ActionSpec::new("outline.edit_table", OutlineEditTable).hidden_in_palette().enabled_when(is(Kind::Table)))?;

    // 백의 자리 = 구분선 묶음. 파괴 항목(삭제)은 마지막 묶음
    for (id, order) in [
        ("outline.go", 100),
        ("outline.select_section", 110),
        ("outline.fold", 200),
        ("outline.unfold", 210),
        ("outline.fold_children", 220),
        ("outline.unfold_children", 230),
        ("outline.fold_all", 240),
        ("outline.unfold_all", 250),
        ("outline.promote", 300),
        ("outline.demote", 310),
        ("outline.copy_section", 400),
        ("outline.delete_section", 900),
    ] {
        reg.place_popup(id, HEADING_POPUP, order)?;
    }
    for (id, order) in [("outline.go", 100), ("outline.open_image", 200), ("outline.copy_image_url", 210), ("outline.fold_all", 300), ("outline.unfold_all", 310)] {
        reg.place_popup(id, FIGURE_POPUP, order)?;
    }
    for (id, order) in [("outline.go", 100), ("outline.edit_table", 110), ("outline.fold_all", 300), ("outline.unfold_all", 310)] {
        reg.place_popup(id, TABLE_POPUP, order)?;
    }
    for (id, order) in [("outline.fold", 100), ("outline.unfold", 110), ("outline.fold_children", 200), ("outline.unfold_children", 210), ("outline.fold_all", 220), ("outline.unfold_all", 230)] {
        reg.place_popup(id, GROUP_POPUP, order)?;
    }
    Ok(())
}

/// 목차 창에 일을 시킨다(액션 처리가 끝난 뒤, 창 안에서).
fn with_panel(cx: &mut App, f: impl FnOnce(&mut OutlinePanel, &Target, &mut Window, &mut Context<OutlinePanel>) + 'static) {
    let Some(t) = target(cx) else { return };
    let Some(panel) = cx.try_global::<OutlineHandle>().and_then(|h| h.0.upgrade()) else { return };
    crate::with_window(cx, move |window, cx| panel.update(cx, |p, cx| f(p, &t, window, cx)));
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &OutlineGo, cx| with_panel(cx, |p, t, w, cx| p.menu_go(t, w, cx)));
    cx.on_action(|_: &OutlineSelectSection, cx| with_panel(cx, |p, t, w, cx| p.menu_select_section(t, w, cx)));
    cx.on_action(|_: &OutlineFold, cx| with_panel(cx, |p, t, _, cx| p.menu_fold(t, true, cx)));
    cx.on_action(|_: &OutlineUnfold, cx| with_panel(cx, |p, t, _, cx| p.menu_fold(t, false, cx)));
    cx.on_action(|_: &OutlineFoldChildren, cx| with_panel(cx, |p, t, _, cx| p.menu_fold_children(t, true, cx)));
    cx.on_action(|_: &OutlineUnfoldChildren, cx| with_panel(cx, |p, t, _, cx| p.menu_fold_children(t, false, cx)));
    for fold in [true, false] {
        let run = move |cx: &mut App| {
            if let Some(panel) = cx.try_global::<OutlineHandle>().and_then(|h| h.0.upgrade()) {
                cx.defer(move |cx| panel.update(cx, |p, cx| p.fold_everything(fold, cx)));
            }
        };
        if fold {
            cx.on_action(move |_: &OutlineFoldAll, cx| run(cx));
        } else {
            cx.on_action(move |_: &OutlineUnfoldAll, cx| run(cx));
        }
    }
    cx.on_action(|_: &OutlinePromote, cx| with_panel(cx, |p, t, w, cx| p.menu_shift(t, -1, w, cx)));
    cx.on_action(|_: &OutlineDemote, cx| with_panel(cx, |p, t, w, cx| p.menu_shift(t, 1, w, cx)));
    cx.on_action(|_: &OutlineCopySection, cx| with_panel(cx, |p, t, w, cx| p.menu_copy_section(t, w, cx)));
    cx.on_action(|_: &OutlineDeleteSection, cx| with_panel(cx, |p, t, w, cx| p.menu_delete_section(t, w, cx)));
    cx.on_action(|_: &OutlineOpenImage, cx| with_panel(cx, |p, t, w, cx| p.menu_open_image(t, w, cx)));
    cx.on_action(|_: &OutlineCopyImageUrl, cx| {
        if let Some(url) = target(cx).and_then(|t| t.image) {
            cx.write_to_clipboard(ClipboardItem::new_string(url));
        }
    });
    cx.on_action(|_: &OutlineEditTable, cx| with_panel(cx, |p, t, w, cx| p.menu_edit_table(t, w, cx)));
}
