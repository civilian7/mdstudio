//! 설정 대화상자 「도구 모음·단추」 쪽(2026-11-08, 사용자 "버튼 편집과 설정창을 통합해").
//!
//! 예전에는 단추 줄마다 따로 있던 사용자 지정 대화상자 넷(주 도구 모음·편집기 도구 모음·활동 바·상태 표시줄)을 설정 대화상자의
//! 한 쪽으로 모았다. 쪽 위 탭으로 줄을 고르고, 본문은 같은 뷰 부품([`ToolbarEditor`]·[`StatusbarEditor`])을 쓴다.
//!
//! - **바로 반영**: 체크·순서·[기본값으로]가 누르는 즉시 설정(`[toolbar]`·`[editor_toolbar]`·`[activitybar]`·`[statusbar]`)에 쓰이고
//!   화면에 보인다. 설정 대화상자가 [저장]·[취소] 방식이면(MDStudio) [취소]가 되돌린다.
//! - **탭**: 앱이 쓰는 줄만 보인다 — 주 도구 모음(앱이 [`crate::set_toolbar_unavailable`]로 끄지 않았을 때), 편집기 도구 모음(앱이
//!   [`crate::toolbar_custom::set_editor_toolbar`]로 알렸을 때), 활동 바(늘), 상태 표시줄(칩이 있을 때). 마지막 탭은 세션 동안 기억한다.
//! - **진입점**: 명령 `toolbar.customize`·`view.activity_bar_customize`·`view.statusbar_customize`, 단추 줄 우클릭 메뉴의
//!   `사용자 지정...`은 [`open`]을 부른다. 앱이 [`set_opener`]로 설정 대화상자를 걸었으면 그 대화상자를 이 쪽·탭으로 열고(이미 열려
//!   있으면 쪽만 옮긴다 — 앱 몫), 걸지 않았으면 이 쪽 하나만 든 대화상자를 연다([`open_dialog`]).
//!
//! ```ignore
//! // 앱 설정 대화상자: 쪽 하나를 더하고, 본문은 높이를 채운 이 엔터티
//! let page = self.buttons.get_or_insert_with(|| cx.new(|cx| ButtonsPage::new(None, cx))).clone();
//! div().w_full().min_w_0().h(self.frame.fill_height(window, cx)).child(page)
//! // 시작 때: 명령이 설정 대화상자를 이 쪽으로 열게
//! lumi_shell::buttons_page::set_opener(cx, |tab, window, cx| settings::open_buttons(tab, window, cx));
//! ```

use gpui_kit::component::{
    Sizable as _,
    button::Button,
    h_flex,
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_theme::layout;

use crate::dialog_kit;
use crate::statusbar_editor::StatusbarEditor;
use crate::toolbar_custom::Target;
use crate::toolbar_custom::editor::ToolbarEditor;

/// 범주 제목 문구 키(앱 설정 대화상자가 범주 이름으로 쓴다).
pub const TITLE_KEY: &str = "shell.buttons.page";

/// 쪽 안 탭(단추 줄 하나).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonsTab {
    Toolbar,
    EditorToolbar,
    Activity,
    Statusbar,
}

impl ButtonsTab {
    pub const ALL: [ButtonsTab; 4] = [ButtonsTab::Toolbar, ButtonsTab::EditorToolbar, ButtonsTab::Activity, ButtonsTab::Statusbar];

    /// 시험 선택자 꼬리(`lumi-buttons-tab-<id>`).
    pub fn id(self) -> &'static str {
        match self {
            ButtonsTab::Toolbar => "toolbar",
            ButtonsTab::EditorToolbar => "editor_toolbar",
            ButtonsTab::Activity => "activity",
            ButtonsTab::Statusbar => "statusbar",
        }
    }

    fn title_key(self) -> &'static str {
        match self {
            ButtonsTab::Toolbar => "shell.buttons.tab.toolbar",
            ButtonsTab::EditorToolbar => "shell.buttons.tab.editor_toolbar",
            ButtonsTab::Activity => "shell.buttons.tab.activity",
            ButtonsTab::Statusbar => "shell.buttons.tab.statusbar",
        }
    }

    fn target(self) -> Option<Target> {
        match self {
            ButtonsTab::Toolbar => Some(Target::Toolbar),
            ButtonsTab::EditorToolbar => Some(Target::EditorToolbar),
            ButtonsTab::Activity => Some(Target::Activity),
            ButtonsTab::Statusbar => None,
        }
    }

    /// [기본값으로] 단추 위젯 ID(예전 대화상자와 같은 선택자).
    fn reset_id(self) -> String {
        match self.target() {
            Some(t) => format!("{}-editor-reset", t.id_prefix()),
            None => "lumi-sb-reset".into(),
        }
    }
}

/// 이 앱에서 보일 탭(차례 고정).
pub fn available(cx: &App) -> Vec<ButtonsTab> {
    ButtonsTab::ALL
        .into_iter()
        .filter(|t| match t {
            ButtonsTab::Toolbar => crate::toolbar_available(cx),
            ButtonsTab::EditorToolbar => crate::toolbar_custom::has_editor_toolbar(cx),
            ButtonsTab::Activity => true,
            ButtonsTab::Statusbar => !crate::statusbar::chips(cx).is_empty(),
        })
        .collect()
}

/// 세션 동안 마지막으로 본 탭.
struct LastTab(ButtonsTab);

impl Global for LastTab {}

/// 쪽 상태: 탭마다 편집기를 처음 볼 때 만든다.
pub struct ButtonsPage {
    tab: ButtonsTab,
    toolbar: Option<Entity<ToolbarEditor>>,
    editor_toolbar: Option<Entity<ToolbarEditor>>,
    activity: Option<Entity<ToolbarEditor>>,
    statusbar: Option<Entity<StatusbarEditor>>,
    /// 탭을 바꿨다: 다음 그리기에서 새 탭의 단추 목록에 초점(사라진 칸에 초점이 남아 Esc·F1 이 대화상자에 닿지 않는 것을 막는다).
    refocus: bool,
}

impl ButtonsPage {
    /// `tab`: 처음 탭(없으면 마지막으로 본 탭, 그것도 없으면 첫 탭). 이 앱에 없는 탭이면 첫 탭.
    pub fn new(tab: Option<ButtonsTab>, cx: &mut App) -> Self {
        let want = tab.or_else(|| cx.try_global::<LastTab>().map(|l| l.0));
        Self { tab: pick(want, cx), toolbar: None, editor_toolbar: None, activity: None, statusbar: None, refocus: false }
    }

    pub fn tab(&self) -> ButtonsTab {
        self.tab
    }

    /// 탭을 바꾼다(이 앱에 없는 탭이면 첫 탭). 이미 만든 편집기는 설정을 다시 읽는다.
    pub fn set_tab(&mut self, tab: ButtonsTab, cx: &mut Context<Self>) {
        self.tab = pick(Some(tab), cx);
        self.refocus = true;
        cx.set_global(LastTab(self.tab));
        match self.tab {
            ButtonsTab::Statusbar => {
                if let Some(e) = &self.statusbar {
                    e.update(cx, |e, cx| e.reload(cx));
                }
            }
            t => {
                if let Some(e) = self.slot(t).clone() {
                    e.update(cx, |e, cx| e.reload(cx));
                }
            }
        }
        cx.notify();
    }

    fn slot(&mut self, tab: ButtonsTab) -> &mut Option<Entity<ToolbarEditor>> {
        match tab {
            ButtonsTab::Toolbar => &mut self.toolbar,
            ButtonsTab::EditorToolbar => &mut self.editor_toolbar,
            _ => &mut self.activity,
        }
    }

    /// 지금 탭의 단추 줄 편집기(없으면 만든다). 상태 표시줄 탭이면 `None`.
    pub fn toolbar_editor(&mut self, window: &mut Window, cx: &mut App) -> Option<Entity<ToolbarEditor>> {
        let target = self.tab.target()?;
        Some(self.slot(self.tab).get_or_insert_with(|| cx.new(|cx| ToolbarEditor::new(target, window, cx))).clone())
    }

    /// 상태 표시줄 편집기(없으면 만든다).
    pub fn statusbar_editor(&mut self, cx: &mut App) -> Entity<StatusbarEditor> {
        self.statusbar.get_or_insert_with(|| cx.new(StatusbarEditor::new)).clone()
    }

    /// 지금 탭의 처음 초점: 단추 줄이면 찾기 칸, 상태 표시줄이면 목록(편집기가 없으면 만든다).
    pub fn initial_focus(&mut self, window: &mut Window, cx: &mut App) -> FocusHandle {
        match self.toolbar_editor(window, cx) {
            Some(e) => e.read(cx).find_focus(cx),
            None => self.statusbar_editor(cx).read(cx).focus_handle(),
        }
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.toolbar_editor(window, cx) {
            Some(e) => e.update(cx, |e, cx| e.reset(cx)),
            None => self.statusbar_editor(cx).update(cx, |e, cx| e.reset(cx)),
        }
    }
}

fn pick(want: Option<ButtonsTab>, cx: &App) -> ButtonsTab {
    let tabs = available(cx);
    want.filter(|t| tabs.contains(t)).or_else(|| tabs.first().copied()).unwrap_or(ButtonsTab::Activity)
}

impl Render for ButtonsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs = available(cx);
        let selected = tabs.iter().position(|t| *t == self.tab).unwrap_or(0);
        let mut bar = TabBar::new("lumi-buttons-tabs").underline().small().selected_index(selected);
        for t in &tabs {
            let id = t.id();
            bar = bar.child(Tab::new().label(t!(t.title_key())).debug_selector(move || format!("lumi-buttons-tab-{id}")));
        }
        let pick_tabs = tabs.clone();
        let bar = bar.on_click(cx.listener(move |this, i: &usize, _, cx| {
            if let Some(t) = pick_tabs.get(*i) {
                this.set_tab(*t, cx);
            }
        }));
        if std::mem::take(&mut self.refocus) {
            // 목록에(찾기 칸은 Esc 를 삼킨다): 탭을 옮겨도 Esc·F1 이 대화상자에 닿는다
            let focus = match self.toolbar_editor(window, cx) {
                Some(e) => e.read(cx).order_focus(),
                None => self.statusbar_editor(cx).read(cx).focus_handle(),
            };
            focus.focus(window, cx);
        }
        let body: AnyElement = match self.toolbar_editor(window, cx) {
            Some(e) => e.into_any_element(),
            None => self.statusbar_editor(cx).into_any_element(),
        };
        let reset_id = self.tab.reset_id();
        let sel = reset_id.clone();
        v_flex()
            .id("lumi-buttons-page")
            .debug_selector(|| "lumi-buttons-page".into())
            .size_full()
            .min_w_0()
            .gap(layout::gap_md(cx))
            .child(div().flex_none().w_full().child(bar))
            .child(div().flex_1().min_h_0().w_full().min_w_0().child(body))
            .child(
                h_flex().flex_none().child(
                    Button::new(SharedString::from(reset_id))
                        .debug_selector(move || sel.clone())
                        .outline()
                        .small()
                        .label(t!("shell.toolbar.dialog.reset"))
                        .on_click(cx.listener(|this, _, window, cx| this.reset(window, cx))),
                ),
            )
    }
}

type Opener = std::rc::Rc<dyn Fn(ButtonsTab, &mut Window, &mut App)>;

/// 앱이 건 「도구 모음·단추」 쪽 여는 길.
struct ButtonsOpener(Opener);

impl Global for ButtonsOpener {}

/// 진입점([`open`])이 앱 설정 대화상자를 이 쪽·탭으로 열게 한다. 앱은 설정 대화상자가 이미 열려 있으면 쪽만 옮긴다.
pub fn set_opener(cx: &mut App, open: impl Fn(ButtonsTab, &mut Window, &mut App) + 'static) {
    cx.set_global(ButtonsOpener(std::rc::Rc::new(open)));
}

/// 「도구 모음·단추」 쪽을 `tab` 탭으로 연다: 앱 설정 대화상자([`set_opener`]), 없으면 이 쪽만 든 대화상자([`open_dialog`]).
pub fn open(tab: ButtonsTab, window: &mut Window, cx: &mut App) {
    match cx.try_global::<ButtonsOpener>().map(|o| o.0.clone()) {
        Some(open) => open(tab, window, cx),
        None => open_dialog(tab, window, cx),
    }
}

/// [`open`]을 주 창에서(창이 없는 명령 처리기에서 부를 때).
pub fn open_in_workbench(tab: ButtonsTab, cx: &mut App) {
    crate::with_workbench(cx, move |_, window, cx| open(tab, window, cx));
}

/// 앱 설정 대화상자가 없을 때: 이 쪽 하나만 든 대화상자(설정 대화상자와 같은 폭·높이, 바로 반영, [닫기]·Enter·Esc = 닫기).
pub fn open_dialog(tab: ButtonsTab, window: &mut Window, cx: &mut App) {
    let page = cx.new(|cx| ButtonsPage::new(Some(tab), cx));
    let focus = page.update(cx, |p, cx| p.initial_focus(window, cx));
    let form =
        crate::settings_dialog::form_dialog("HelpSettings", || t!("shell.buttons.page").into()).initial_focus(focus).on_submit(|_, _| true);
    let close = form.submitter();
    form.open(window, cx, move |d, window, cx| {
        d.child(
            v_flex()
                .child(div().w_full().min_w_0().h(crate::settings_dialog::frame_height(window, cx)).child(page.clone()))
                .child(dialog_kit::button_row(cx).cancel(close.button("lumi-buttons-close", t!("common.close")).debug_selector(|| "lumi-buttons-close".into()))),
        )
    });
}
