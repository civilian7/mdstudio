//! 문서 창(원본 `LumiMD.DocWindow`): 편집기째 새 창으로(`window.move_to_new_window`·`window.move_to_main_window`, 메뉴에는 내지 않는다).
//! 읽기 전용 미러 「창 > 새 창에서 미리보기」는 2026-11-12 뺐다(사용자: 이미 미리보기를 제공한다).

use gpui_kit::component::input::EditorState;
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};

use crate::preview::Preview;
use lumi_theme::TextRoleExt as _;

// ───────────────────────── 편집기째 새 창으로(9차 G) ─────────────────────────
//
// 원본 `MoveToNewWindow`·`MoveToMainWindow`(`LumiMD.DocWindow`·`MainForm`): 탭을 편집기째 다른 창으로 옮기고 다시 주 창으로 돌린다.
// 포크 `EditorState` 는 만들 때 받은 창에 깜빡임·IME·창 활성 구독을 걸어 엔터티를 다른 창으로 옮길 수 없다. 대신 편집기 나누기와
// 같은 포크 미러(`input/base/mirror.rs`, 9차 G 에서 칸이 **다른 창**에 있어도 되게 고쳤다: 상대 칸 작업은 그 칸의 창 안에서 연다)로
// 새 창에 **같은 문서를 고칠 수 있는 둘째 칸**을 만든다:
// - 글·실행 취소는 하나(기록은 탭의 주 편집기). 새 창에서 Ctrl+Z 는 주 칸 기록을 되돌린다. 저장(Ctrl+S)은 그 탭을 저장한다.
// - 새 창에는 편집기 + 미리보기(주 편집기를 지켜본다). 칸마다 캐럿·스크롤·접힘은 따로.
// - [주 창으로](창 > 주 창으로 돌려놓기·새 창 머리 단추): 새 창의 캐럿·스크롤·접힘을 탭이 받고 그 탭을 고른 뒤 새 창을 닫는다(원본 MoveToMainWindow).
//   창을 그냥 닫아도 미러만 풀린다(글은 이미 같다).
// - 탭이 이미 나뉘어 있으면(편집기 나누기) 먼저 합친다 — 미러 짝은 하나뿐이다. 새 창에 가 있는 동안 그 탭은 나누지 않는다.
// - 탭을 닫으면 새 창은 마지막 글을 남기고 「문서가 닫혔다」를 보인다(짝이 사라지면 칸이 홀로 선다).

gpui_kit::actions!(md_doc_window_move, [MoveToNewWindow, MoveToMainWindow]);

/// 「편집기째 새 창으로」·「주 창으로 돌려놓기」를 메뉴에 노출할지(2026-11-07 사용자 결정: 뺀다).
pub(crate) const EDITOR_WINDOW_ENABLED: bool = false;

/// 열린 편집기 창(창 손잡이·탭).
#[derive(Default)]
pub(crate) struct DocWindows(pub(crate) Vec<(AnyWindowHandle, WeakEntity<crate::tab::MdTab>, WeakEntity<DocEditor>)>);

impl Global for DocWindows {}

fn doc_windows_open(cx: &App) -> bool {
    cx.try_global::<DocWindows>().is_some_and(|d| !d.0.is_empty())
}

pub(crate) fn register_move(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.register(
        ActionSpec::new("window.move_to_new_window", MoveToNewWindow)
            .icon(gpui_kit::assets::IconName::ExternalLink)
            .menu(crate::area::groups::WINDOW_MENU, 190)
            .popup("md_tabs", 435)
            .enabled_when(crate::area::has_docs),
    )?;
    reg.register(ActionSpec::new("window.move_to_main_window", MoveToMainWindow).menu(crate::area::groups::WINDOW_MENU, 195).enabled_when(doc_windows_open))?;
    if !EDITOR_WINDOW_ENABLED {
        // 진입점 닫기: 메뉴·탭 문맥 메뉴·팔레트에서 뺀다(명령 자체와 코드는 남긴다)
        for id in ["window.move_to_new_window", "window.move_to_main_window"] {
            reg.unplace(id)?;
            let _ = reg.unplace_popup(id, "md_tabs");
            reg.hide_in_palette(id)?;
        }
    }
    Ok(())
}

pub(crate) fn register_move_handlers(cx: &mut App) {
    cx.on_action(|_: &MoveToNewWindow, cx| crate::with_window(cx, open_editor_window));
    cx.on_action(|_: &MoveToMainWindow, cx| {
        // 지금 창이 편집기 창이면 그것, 아니면 마지막에 연 것
        let active = cx.active_window();
        let pick = cx.try_global::<DocWindows>().and_then(|d| d.0.iter().find(|(h, _, _)| Some(*h) == active).or(d.0.last()).map(|(h, _, v)| (*h, v.clone())));
        // 16차: 그 창에서 부른 명령이면 지금 그 창을 빌린 채라 바로 `update` 하면 조용히 실패한다 — 미뤄서 한다
        if let Some((h, view)) = pick {
            cx.defer(move |cx| {
                let _ = h.update(cx, |_, window, cx| {
                    let _ = view.update(cx, |v, cx| v.back_to_main(window, cx));
                });
            });
        }
    });
}

/// 새 창의 뿌리: 머리 줄 + 편집기(둘째 칸) | 미리보기.
pub(crate) struct DocEditor {
    tab: WeakEntity<crate::tab::MdTab>,
    primary: WeakEntity<EditorState>,
    secondary: Entity<EditorState>,
    preview: Entity<Preview>,
    title: SharedString,
    main: AnyWindowHandle,
    _subs: Vec<Subscription>,
}

impl DocEditor {
    /// [주 창으로]: 이 칸의 보기를 탭이 받고, 탭을 고르고, 창을 닫는다.
    pub(crate) fn back_to_main(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.secondary.read(cx).split_pane_view();
        self.unlink(cx);
        if let Some(p) = self.primary.upgrade() {
            p.update(cx, |p, cx| p.restore_split_pane_view(&view, cx));
        }
        let tab = self.tab.clone();
        let _ = self.main.update(cx, move |_, w, cx| {
            if let (Some(area), Some(tab)) = (crate::area::AreaHandle::get(cx), tab.upgrade()) {
                area.update(cx, |a, cx| {
                    if let Some(ix) = a.tabs().iter().position(|t| *t == tab) {
                        a.select(ix, w, cx);
                    }
                });
                let e = tab.read(cx).primary_editor().clone();
                e.update(cx, |s, cx| s.focus(w, cx));
            }
            w.activate_window();
        });
        window.remove_window();
    }

    fn unlink(&mut self, cx: &mut App) {
        self.secondary.update(cx, |s, _| s.unlink_split_pane());
        if let Some(p) = self.primary.upgrade() {
            p.update(cx, |p, _| p.unlink_split_pane());
        }
        if cx.has_global::<DocWindows>() {
            let tab = self.tab.clone();
            cx.global_mut::<DocWindows>().0.retain(|(_, t, _)| *t != tab && t.upgrade().is_some());
        }
    }

    /// Ctrl+S: 그 탭을 주 창에서 저장한다.
    fn save(&mut self, cx: &mut Context<Self>) {
        let tab = self.tab.clone();
        let _ = self.main.update(cx, move |_, w, cx| {
            if let (Some(area), Some(tab)) = (crate::area::AreaHandle::get(cx), tab.upgrade()) {
                area.update(cx, |a, cx| {
                    if let Some(ix) = a.tabs().iter().position(|t| *t == tab) {
                        a.select(ix, w, cx);
                        a.save_active(false, w, cx);
                    }
                });
            }
        });
    }

    #[cfg(test)]
    pub(crate) fn secondary_for_test(&self) -> Entity<EditorState> {
        self.secondary.clone()
    }
}

impl Render for DocEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let closed = self.tab.upgrade().is_none();
        let note = if closed { t!("docwin.closed") } else { t!("docwin.editable") };
        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .on_action(cx.listener(|this, _: &crate::SaveDocument, _, cx| this.save(cx)))
            // 캡션바는 직접 그린다(2026-11-13 사용자: 딸린 창도 주 창과 같은 캡션바) — 도움말·편집기 도구 모음 창과 같은 공용 부품
            .child(lumi_shell::workbench::window_caption(
                t!("docwin.edit_title", name = self.title.to_string()).into(),
                gpui_kit::assets::IconName::FileText,
                window,
                cx,
            ))
            .child(
                h_flex()
                    .px_3()
                    .py_1()
                    .gap_2()
                    .border_b_1()
                    .border_color(theme.border)
                    .text_ui()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(self.title.clone()))
                    .child(div().flex_1().min_w_0().truncate().text_color(theme.muted_foreground).child(note))
                    .when(!closed, |d| {
                        d.child(
                            lumi_shell::chrome::chip("md-docwin-back")
                                .outline()
                                .label(t!("action.window.move_to_main_window"))
                                .build(cx)
                                .on_click(cx.listener(|this, _, window, cx| this.back_to_main(window, cx))),
                        )
                    }),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("md-docwin-source")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(gpui_kit::component::input::Editor::new(&self.secondary).size_full())
                            // 거터·미니맵·스크롤바 영역 메뉴(본체는 편집기 자체 메뉴, src/editor_menu.rs)
                            .context_menu({
                                let pane = self.secondary.clone();
                                move |m, w, cx| crate::editor_menu::fill_regions_only(m, &pane, w, cx)
                            }),
                    )
                    .child(div().w(px(1.)).h_full().flex_none().bg(theme.border))
                    .child(div().flex_1().min_w_0().h_full().child(self.preview.clone())),
            )
    }
}

fn open_editor_window(window: &mut Window, cx: &mut App) {
    let Some(tab) = crate::area::AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab()) else { return };
    // 탭이 나뉘어 있으면 먼저 합친다(미러 짝은 하나)
    tab.update(cx, |t, cx| t.unsplit(crate::editor_split::Pane::Primary, window, cx));
    let (primary, dir, title) = {
        let t = tab.read(cx);
        (t.primary_editor().clone(), t.path().and_then(|p| p.parent()).map(|p| p.to_path_buf()), t.title())
    };
    if primary.read(cx).split_role().is_some() {
        // 이미 다른 창에 가 있다 — 그 창을 앞으로
        if let Some(h) = cx.try_global::<DocWindows>().and_then(|d| d.0.iter().find(|(_, t, _)| *t == tab.downgrade()).map(|(h, _, _)| *h)) {
            let _ = h.update(cx, |_, w, _| w.activate_window());
        }
        return;
    }
    let main = window.window_handle();
    let bounds = Bounds::centered(None, size(px(1100.), px(820.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(t!("docwin.edit_title", name = title.to_string()).into()),
            ..gpui_kit::component::TitleBar::title_bar_options()
        }),
        focus: true,
        show: true,
        ..gpui_kit::component::TitleBar::window_options()
    };
    let weak_tab = tab.downgrade();
    let opened = gpui_kit::open_window(options, cx, move |window, cx| {
        let p = lumi_shell::app_prefs::<crate::prefs::Prefs>(cx).cloned().unwrap_or_default();
        let view_prefs = crate::manage::editor_prefs::current(cx);
        let secondary = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(crate::cmd_gaps::editor_language(cx))
                .line_number(view_prefs.line_numbers)
                .folding(view_prefs.folding)
                .indent_guides(view_prefs.indent_guides)
                .searchable(true)
                .soft_wrap(p.view.soft_wrap)
                .tab_size(gpui_kit::component::input::TabSize { tab_size: p.document.tab_width, hard_tabs: false })
        });
        crate::cmd_gaps::setup_editor(&secondary, cx);
        crate::manage::editor_prefs::apply_look(&secondary, &view_prefs, cx);
        crate::source_colors::attach(&secondary, cx);
        crate::fence_colors::attach(&secondary, None, cx);
        EditorState::link_split_panes(&primary, &secondary, window, cx);
        let here = window.window_handle();
        primary.update(cx, |s, _| s.set_split_peer_window(Some(here)));
        secondary.update(cx, |s, _| s.set_split_peer_window(Some(main)));
        let preview = cx.new(|cx| Preview::new(&primary, dir, cx));
        secondary.update(cx, |s, cx| s.focus(window, cx));
        let tab_for_watch = weak_tab.clone();
        let tab_for_list = weak_tab.clone();
        let view = cx.new(|cx| {
            let mut subs = Vec::new();
            if let Some(t) = tab_for_watch.upgrade() {
                subs.push(cx.observe_release(&t, |_: &mut DocEditor, _, cx| cx.notify()));
            }
            // 창이 닫히면(× 포함) 미러를 푼다
            subs.push(cx.on_release(|this: &mut DocEditor, cx| {
                this.secondary.update(cx, |s, _| s.unlink_split_pane());
                if let Some(p) = this.primary.upgrade() {
                    p.update(cx, |p, _| p.unlink_split_pane());
                }
                if cx.has_global::<DocWindows>() {
                    let tab = this.tab.clone();
                    cx.global_mut::<DocWindows>().0.retain(|(_, t, _)| *t != tab && t.upgrade().is_some());
                }
                lumi_shell::refresh_menus(cx);
            }));
            DocEditor { tab: weak_tab, primary: primary.downgrade(), secondary, preview, title: title.clone().into(), main, _subs: subs }
        });
        cx.default_global::<DocWindows>().0.push((here, tab_for_list, view.downgrade()));
        view
    });

    if let Err(e) = opened {
        log::warn!("편집기 창을 열지 못했다: {e}");
    }
    lumi_shell::refresh_menus(cx);
}
