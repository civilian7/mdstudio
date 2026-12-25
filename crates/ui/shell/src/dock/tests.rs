//! 셸 도킹 UI 시험(docs/34 7절 D1·D2). 머리 없는 창에서 실제 마우스 사건으로 끌어 놓는다(사람 입력·실제 화면 없음).
//! 스파이크(`demos/014-docking-spike`) 시험을 제품 셸로 옮겼다.

use gpui::{
    AnyWindowHandle, Bounds, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px, size,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _,
    Styled as _, Window, div,
};
use serde::{Deserialize, Serialize};

use crate::prefs::{HasShellPrefs, ShellPrefs};
use crate::{ActionRegistry, ShellConfig, ToolTab, ToolWindow, WorkbenchParts};

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
struct DockPrefs {
    #[serde(flatten)]
    shell: ShellPrefs,
}

impl lumi_settings::Settings for DockPrefs {
    const APP_ID: &'static str = "lumi-shell-dock-test";
    const SCHEMA_VERSION: u32 = 1;
}

impl HasShellPrefs for DockPrefs {
    fn shell(&self) -> &ShellPrefs {
        &self.shell
    }
    fn shell_mut(&mut self) -> &mut ShellPrefs {
        &mut self.shell
    }
}

/// 이름만 보이는 앱 화면(상태 `clicks`가 배치 바뀜·복원에도 살아남는지 본다).
struct Probe {
    name: &'static str,
    clicks: usize,
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let name = self.name;
        div()
            .size_full()
            .debug_selector(move || format!("panel-{name}"))
            .child(format!("{name} {}", self.clicks))
            // 문서 영역에는 패널이 아닌 끌기 원점(문서 탭·차트 상자 줌 같은 "다른 끌기")을 둔다.
            .when(name == "center", |d| {
                d.child(
                    div()
                        .id("probe-drag")
                        .debug_selector(|| "probe-drag".into())
                        .w(px(60.))
                        .h(px(20.))
                        .on_drag(OtherDrag, |_, _, _, cx| cx.new(|_| OtherDrag)),
                )
            })
    }
}

/// 패널이 아닌 끌기 값(문서 탭 끌기 대신).
#[derive(Clone)]
struct OtherDrag;

impl Render for OtherDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

struct Harness {
    window: AnyWindowHandle,
    _dir: TempDir,
}

/// 시험마다 다른 임시 설정 폴더(끝나면 지운다).
struct TempDir(std::path::PathBuf);

impl TempDir {
    fn new(prepare: impl FnOnce(&std::path::Path)) -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "lumi-shell-dock-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        prepare(&dir);
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) const DEFAULT: &str = "left=[explorer] center=[documents] right(닫힘)=[ai*,sqlref] bottom=[output*,problems]";

fn start(cx: &mut TestAppContext) -> Harness {
    start_in(cx, |_| {})
}

/// 상태 표시줄 칩 시험용 앱 영역: 같은 구역(1) 칩 둘 `alpha`·`beta`를 오른쪽에 그린다(앱 `StatusArea`처럼
/// [`crate::statusbar::arrange_chip_elements`]로). 셸은 2026-10-30부터 상태 표시줄 칩을 갖지 않는다(언어·테마는 제목 표시줄).
struct ChipProbe;

const PROBE_CHIPS: [&str; 2] = ["alpha", "beta"];

impl Render for ChipProbe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items: Vec<(&'static str, gpui_kit::AnyElement)> = PROBE_CHIPS
            .into_iter()
            .filter(|id| crate::statusbar::shown(cx, id))
            .map(|id| {
                use gpui_kit::component::button::{Button, ButtonVariants as _};
                use gpui_kit::component::Sizable as _;
                let b = Button::new(gpui_kit::SharedString::from(format!("probe-chip-{id}"))).debug_selector(move || format!("probe-chip-{id}")).label(id).xsmall().ghost();
                (id, b.into_any_element())
            })
            .collect();
        let chips = crate::statusbar::arrange_chip_elements(cx, 1, items);
        div().size_full().flex().flex_row().items_center().child(div().flex_1().h_full()).children(chips)
    }
}

/// 상태 표시줄에 [`ChipProbe`]를 둔 셸.
fn start_with_chips(cx: &mut TestAppContext) -> Harness {
    start_opts(cx, |_| {}, true)
}

/// 셸을 띄운다. `prepare`는 띄우기 전에 설정 폴더에 파일을 둔다(옛 config.toml·layout.json).
fn start_in(cx: &mut TestAppContext, prepare: impl FnOnce(&std::path::Path)) -> Harness {
    start_opts(cx, prepare, false)
}

thread_local! {
    /// 개발자가 지정한 빠른 동작(`ActionSpec::activity("quick", …)`)을 시험 셸에 둔다.
    static QUICK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// 앱 기본 배치(`set_layout_default`)를 건 셸.
    static APP_LAYOUT: std::cell::RefCell<Option<crate::LayoutPrefs>> = const { std::cell::RefCell::new(None) };
    /// 창 폭으로 계산하는 앱 기본(`set_layout_default_with`: 왼쪽 = 창 폭의 20%).
    static WIDTH_RULE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// 앱 기본 배치를 건 셸(MDStudio 처럼: 왼쪽 240, 오른쪽 보임·고른 탭 sqlref).
fn start_app_default(cx: &mut TestAppContext, prepare: impl FnOnce(&std::path::Path)) -> Harness {
    let mut d = crate::LayoutPrefs::default();
    d.left.size = 240.0;
    d.right.visible = true;
    d.tabs.insert("right".into(), "sqlref".into());
    APP_LAYOUT.with(|a| *a.borrow_mut() = Some(d));
    let h = start_in(cx, prepare);
    APP_LAYOUT.with(|a| *a.borrow_mut() = None);
    h
}

/// 빠른 동작(명령 팔레트·종료)이 개발자 지정으로 들어 있는 셸.
fn start_quick(cx: &mut TestAppContext) -> Harness {
    QUICK.with(|q| q.set(true));
    let h = start(cx);
    QUICK.with(|q| q.set(false));
    h
}

fn start_opts(cx: &mut TestAppContext, prepare: impl FnOnce(&std::path::Path), chips: bool) -> Harness {
    let dir = TempDir::new(prepare);
    let (store, _) = lumi_settings::SettingsStore::<DockPrefs>::open_at(&dir.0);
    let window = cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
        let mut reg = ActionRegistry::new();
        crate::register_standard(&mut reg).unwrap();
        if QUICK.with(|q| q.get()) {
            reg.set_activity("app.command_palette", Some(("quick", 100))).unwrap();
            reg.set_activity("app.quit", Some(("quick", 110))).unwrap();
        }
        crate::register_tool_panel(&mut reg, "view.toggle_explorer", "explorer", Some("alt-1"), 100).unwrap();
        crate::register_tool_panel(&mut reg, "view.problems", "problems", Some("alt-6"), 106).unwrap();
        crate::register_tool_panel(&mut reg, "view.toggle_ai", "ai", Some("alt-9"), 120).unwrap();
        crate::init(cx, ShellConfig::new("DockTest", "0.0.0"), reg, Box::new(store)).unwrap();
        if let Some(d) = APP_LAYOUT.with(|a| a.borrow().clone()) {
            crate::set_layout_default(cx, d);
        }
        if WIDTH_RULE.with(|w| w.get()) {
            crate::set_layout_default_with(cx, |w| {
                let mut d = crate::LayoutPrefs::default();
                d.left.size = (w * 0.2).round();
                d
            });
        }
        crate::open_main_window(cx, |_, cx| {
            let v = |name: &'static str, cx: &mut gpui_kit::App| cx.new(|_| Probe { name, clicks: 0 });
            let status = chips.then(|| {
                // 상태 표시줄은 기본 숨김(안 A): 칩 시험은 켜고 본다.
                crate::update_shell_prefs(cx, |p| p.layout.statusbar = true);
                for id in PROBE_CHIPS {
                    crate::statusbar::register_chip(cx, id, "tool.output", 1);
                }
                cx.new(|_| ChipProbe).into()
            });
            WorkbenchParts {
                center: v("center", cx).into(),
                left: Some(ToolWindow::new("tool.explorer", v("explorer", cx)).id("explorer")),
                right: Some(ToolWindow::tabbed(vec![
                    ToolTab::new("ai", "tool.ai", v("ai", cx)).closable(true),
                    ToolTab::new("sqlref", "tool.sqlref", v("sqlref", cx)).closable(true),
                ])),
                bottom: Some(ToolWindow::tabbed(vec![
                    ToolTab::new("output", "tool.output", v("output", cx)),
                    ToolTab::new("problems", "tool.problems", v("problems", cx)),
                ])),
                status,
                title_status: None,
                toolbar_widgets: Vec::new(),
            }
        })
        .unwrap()
    });
    let vcx = VisualTestContext::from_window(window, cx);
    vcx.simulate_resize(size(px(1200.), px(800.)));
    let h = Harness { window, _dir: dir };
    frame(cx, &h);
    h
}

fn frame(cx: &mut TestAppContext, h: &Harness) {
    cx.update_window(h.window, |_, window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn bounds(cx: &mut TestAppContext, h: &Harness, selector: &'static str) -> Bounds<Pixels> {
    frame(cx, h);
    VisualTestContext::from_window(h.window, cx).debug_bounds(selector).unwrap_or_else(|| panic!("화면에 없음: {selector}"))
}

fn has(cx: &mut TestAppContext, h: &Harness, selector: &'static str) -> bool {
    frame(cx, h);
    VisualTestContext::from_window(h.window, cx).debug_bounds(selector).is_some()
}

fn at(b: Bounds<Pixels>, fx: f32, fy: f32) -> Point<Pixels> {
    point(b.origin.x + b.size.width * fx, b.origin.y + b.size.height * fy)
}

fn layout(cx: &mut TestAppContext) -> String {
    cx.read(|cx| super::snapshot(cx).layout().to_string())
}

/// 탭을 잡아 `to`로 끌어 놓는다. 놓기 직전 놓을 자리 미리 보기가 있었는지 돌려준다.
fn drag_tab(
    cx: &mut TestAppContext,
    h: &Harness,
    tab: &'static str,
    to: impl FnOnce(&mut TestAppContext, &Harness) -> Point<Pixels>,
) -> bool {
    let from = bounds(cx, h, tab).center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(from + point(px(12.), px(8.)), MouseButton::Left, Modifiers::none());
    frame(cx, h);
    let to = to(cx, h);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    frame(cx, h);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(to + point(px(1.), px(1.)), MouseButton::Left, Modifiers::none());
    frame(cx, h);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    let seen = vcx.debug_bounds("lumi-shell-drop-indicator").is_some();
    vcx.simulate_mouse_up(to + point(px(1.), px(1.)), MouseButton::Left, Modifiers::none());
    frame(cx, h);
    seen
}

fn dispatch(cx: &mut TestAppContext, h: &Harness, id: &str) {
    cx.update(|cx| crate::dispatch(cx, id).unwrap());
    frame(cx, h);
}

/// 기본 배치는 도킹 전과 같다: 왼쪽 탐색기, 아래 [출력 | 문제], 오른쪽 [AI | SQL](닫힘). 머리 줄 높이 `bar_h`,
/// 왼쪽 도크 내용 폭 = 설정 크기(280), 문서 영역은 탭 줄 없이 머리 줄 아래부터.
#[gpui::test]
fn default_layout_matches_the_old_workbench(cx: &mut TestAppContext) {
    let h = start(cx);
    assert_eq!(layout(cx), DEFAULT);
    let bar = cx.update(|cx| lumi_theme::layout::bar_h(cx));
    for side in ["lumi-shell-tool-header-left", "lumi-shell-tool-header-bottom"] {
        let b = bounds(cx, &h, side);
        assert!((b.size.height - bar).abs() < px(0.6), "{side}: {:?}", b.size.height);
    }
    assert!(!has(cx, &h, "lumi-shell-tool-header-right"), "닫힌 오른쪽 도크는 그리지 않는다");
    let explorer = bounds(cx, &h, "panel-explorer");
    assert!((explorer.size.width - px(280.)).abs() < px(0.6), "탐색기 내용 폭 {:?}", explorer.size.width);
    // 문서 영역: 활동 바(폭 고정, 늘 보임) + 구분선 1 + 왼쪽 도크(280 + 구분선 1) 오른쪽, 작업 영역 맨 위(탭 줄 없음).
    let activity_w = cx.update(|cx| lumi_theme::layout::activity_w(cx));
    let bar = bounds(cx, &h, "lumi-shell-activity-bar");
    assert!(bar.origin.x < px(0.6) && (bar.size.width - activity_w).abs() < px(0.6), "활동 바는 왼쪽 가장자리 고정 폭: {bar:?}");
    let center = bounds(cx, &h, "panel-center");
    assert!((center.origin.x - (activity_w + px(282.))).abs() < px(0.6), "{center:?}");
    let header = bounds(cx, &h, "lumi-shell-tool-header-left");
    assert!((center.origin.y - header.origin.y).abs() < px(0.6), "문서 영역은 도구 창 머리 줄과 같은 높이에서 시작");
    // 아래 탭 줄: 탭 둘, 고른 탭(출력)
    assert!(has(cx, &h, "lumi-shell-tab-output") && has(cx, &h, "lumi-shell-tab-problems"));
}

/// 앱 기본 배치(`set_layout_default`): 첫 실행·기본 배치로 되돌리기가 그것을 따르고, 저장된 배치·고친 옛 `[layout]`은 그대로.
/// 앱 기본을 걸지 않은 셸은 위 시험(280, 오른쪽 닫힘) 그대로다.
const APP_DEFAULT: &str = "left=[explorer] center=[documents] right=[ai,sqlref*] bottom=[output*,problems]";

#[gpui::test]
fn app_layout_default_applies_on_first_run_and_reset(cx: &mut TestAppContext) {
    let h = start_app_default(cx, |_| {});
    assert_eq!(layout(cx), APP_DEFAULT, "첫 실행 = 앱 기본");
    assert!((bounds(cx, &h, "panel-explorer").size.width - px(240.)).abs() < px(0.6), "왼쪽 240");
    assert!((bounds(cx, &h, "panel-sqlref").size.width - px(340.)).abs() < px(0.6), "오른쪽은 셸 기본 폭");
    // 바꾸고 저장 → 기본 배치로 되돌리기 = 앱 기본 → 저장 파일 복원 = 바꾼 배치(저장된 배치가 이긴다)
    dispatch(cx, &h, "view.toggle_ai");
    cx.update(|cx| crate::set_tool_window_size(cx, crate::ToolSide::Left, 300.0));
    let arranged = layout(cx);
    assert_ne!(arranged, APP_DEFAULT);
    cx.update(|cx| crate::flush_prefs(cx));
    dispatch(cx, &h, "view.reset_layout");
    assert_eq!(layout(cx), APP_DEFAULT, "되돌리기 = 앱 기본");
    assert!((bounds(cx, &h, "panel-explorer").size.width - px(240.)).abs() < px(0.6));
    let wb = workbench(cx);
    cx.update_window(h.window, |_, window, cx| wb.update(cx, |wb, cx| super::persist::restore_or_default(&mut wb.dock, window, cx))).unwrap();
    frame(cx, &h);
    assert_eq!(layout(cx), arranged, "저장된 배치 복원");
    assert!((bounds(cx, &h, "panel-explorer").size.width - px(300.)).abs() < px(0.6));
}

/// 창 폭으로 계산하는 앱 기본: 되돌리기 때 그 순간 창 폭으로 다시 계산한다. 창 크기만 바꾸면 그대로(저장된 폭 유지).
#[gpui::test]
fn app_layout_default_follows_the_window_width(cx: &mut TestAppContext) {
    WIDTH_RULE.with(|w| w.set(true));
    let h = start(cx);
    WIDTH_RULE.with(|w| w.set(false));
    for (w, left) in [(1000.0, 200.0), (1500.0, 300.0)] {
        VisualTestContext::from_window(h.window, cx).simulate_resize(size(px(w), px(800.)));
        frame(cx, &h);
        dispatch(cx, &h, "view.reset_layout");
        assert!((bounds(cx, &h, "panel-explorer").size.width - px(left)).abs() < px(0.6), "창 {w}");
    }
    VisualTestContext::from_window(h.window, cx).simulate_resize(size(px(1300.), px(800.)));
    assert!((bounds(cx, &h, "panel-explorer").size.width - px(300.)).abs() < px(0.6), "창 크기만 바꾸면 그대로");
}

/// 사용자가 고친 옛 `[layout]`(배치 파일 없음)은 앱 기본보다 앞선다. 깨진 배치 파일은 앱 기본으로(다음 시험).
#[gpui::test]
fn app_layout_default_keeps_customized_old_prefs(cx: &mut TestAppContext) {
    let h = start_app_default(cx, |dir| {
        std::fs::write(dir.join("config.toml"), "schema_version = 1
[layout.left]
size = 300.0
").unwrap();
    });
    assert_eq!(layout(cx), DEFAULT, "고친 옛 값(오른쪽 닫힘)");
    assert!((bounds(cx, &h, "panel-explorer").size.width - px(300.)).abs() < px(0.6));
}

#[gpui::test]
fn app_layout_default_replaces_broken_layout_file(cx: &mut TestAppContext) {
    let h = start_app_default(cx, |dir| std::fs::write(dir.join(super::persist::LAYOUT_FILE), "{ 깨짐").unwrap());
    assert_eq!(layout(cx), APP_DEFAULT);
    let _ = h;
}

/// 패널 4개를 가장자리 4곳으로: 탭 묶기 → 분할 → 빈 도크(닫힘)로 가장자리 놓기 → 위쪽(가운데 분할).
#[gpui::test]
fn panels_move_to_four_edges_with_tabs_and_splits(cx: &mut TestAppContext) {
    let h = start(cx);
    // ① 오른쪽(AI)을 열고 문제를 AI 탭 옆으로(내용 칸 가운데 = 탭 묶기). 탭 셋이 다 보이게 넓힌다.
    dispatch(cx, &h, "view.toggle_ai");
    cx.update(|cx| crate::set_tool_window_size(cx, crate::ToolSide::Right, 520.0));
    let seen = drag_tab(cx, &h, "lumi-shell-tab-problems", |cx, h| at(bounds(cx, h, "lumi-shell-group-ai"), 0.5, 0.5));
    assert!(seen, "끄는 동안 놓을 자리 미리 보기");
    assert!(!has(cx, &h, "lumi-shell-drop-indicator"), "놓은 뒤 미리 보기는 사라진다");
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right=[ai,sqlref,problems*] bottom=[output]");
    // ② 탐색기(왼쪽 도크의 마지막 패널)를 출력 오른쪽 가장자리로 = 아래 도크 안 가로 분할. 빈 왼쪽 도크는 닫힌다.
    drag_tab(cx, &h, "lumi-shell-tab-explorer", |cx, h| at(bounds(cx, h, "lumi-shell-group-output"), 0.92, 0.6));
    assert_eq!(layout(cx), "left(닫힘)=[] center=[documents] right=[ai,sqlref,problems*] bottom=([output]|[explorer])");
    // ③ 출력을 창 왼쪽 가장자리 띠로 = 닫혀 있던 빈 왼쪽 도크에 놓고 연다.
    drag_tab(cx, &h, "lumi-shell-tab-output", |cx, h| at(bounds(cx, h, "lumi-shell-edge-left"), 0.5, 0.5));
    assert_eq!(layout(cx), "left=[output] center=[documents] right=[ai,sqlref,problems*] bottom=[explorer]");
    // ④ AI 를 위쪽 가장자리 띠로 = 위쪽 도크가 없으므로 문서 영역 위를 나눈다.
    drag_tab(cx, &h, "lumi-shell-tab-ai", |cx, h| at(bounds(cx, h, "lumi-shell-edge-top"), 0.5, 0.5));
    assert_eq!(layout(cx), "left=[output] center=([ai]/[documents]) right=[sqlref,problems*] bottom=[explorer]");
    assert!(bounds(cx, &h, "panel-center").size.width > px(300.), "문서 영역은 그대로 그려진다");
}

/// 도구 패널을 문서 영역 가운데에 놓으면 탭으로 섞이지 않고(미리 보기도 없음, 포크 P1), 가장자리는 분할(Q1).
#[gpui::test]
fn documents_area_refuses_tabs_but_accepts_splits(cx: &mut TestAppContext) {
    let h = start(cx);
    let seen = drag_tab(cx, &h, "lumi-shell-tab-problems", |cx, h| at(bounds(cx, h, "panel-center"), 0.5, 0.5));
    assert!(!seen, "문서 영역 가운데에 '탭 묶기' 미리 보기를 그리지 않는다");
    assert_eq!(layout(cx), DEFAULT);
    drag_tab(cx, &h, "lumi-shell-tab-problems", |cx, h| at(bounds(cx, h, "panel-center"), 0.96, 0.5));
    assert_eq!(layout(cx), "left=[explorer] center=([documents]|[problems]) right(닫힘)=[ai*,sqlref] bottom=[output]");
    // 가운데로 나뉘어 들어간 패널도 명령으로 닫고(숨김) 다시 연다.
    dispatch(cx, &h, "view.problems");
    assert!(!cx.read(|cx| super::is_shown(cx, "problems")));
    dispatch(cx, &h, "view.problems");
    assert!(cx.read(|cx| super::is_shown(cx, "problems")));
}

/// 도구 창 명령(Alt+6 같은 것)은 패널이 어디로 옮겨졌든 그 패널을 찾아 연다. 체크 표시도 따라간다.
#[gpui::test]
fn commands_follow_the_panel_wherever_it_moved(cx: &mut TestAppContext) {
    let h = start(cx);
    dispatch(cx, &h, "view.toggle_ai");
    drag_tab(cx, &h, "lumi-shell-tab-problems", |cx, h| at(bounds(cx, h, "lumi-shell-group-ai"), 0.5, 0.5));
    dispatch(cx, &h, "view.toggle_ai"); // AI 고르기(보이지만 고른 탭이 아니었다)
    dispatch(cx, &h, "view.toggle_ai"); // 보이고 고름 → 오른쪽 도크 닫기
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right(닫힘)=[ai*,sqlref,problems] bottom=[output]");
    let checked = |cx: &mut TestAppContext, id: &str| {
        cx.read(|cx| ActionRegistry::global(cx).get(id).is_some_and(|s| s.is_checked(cx)))
    };
    assert!(!checked(cx, "view.problems"));
    dispatch(cx, &h, "view.problems");
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right=[ai,sqlref,problems*] bottom=[output]");
    assert!(checked(cx, "view.problems"));
    // show_tool 도 패널을 찾아 연다(자리 인자 없음).
    cx.update(|cx| crate::show_tool(cx, "sqlref"));
    frame(cx, &h);
    assert_eq!(cx.read(|cx| super::snapshot(cx).selected_in(crate::ToolSide::Right).map(str::to_string)), Some("sqlref".into()));
}

/// 탭 × = 숨기기: 이웃 탭으로, 마지막 보이는 탭이면 도크를 닫고 숨긴 표시를 지운다. 명령이 다시 연다(마지막 자리).
#[gpui::test]
fn tab_close_hides_and_commands_reopen(cx: &mut TestAppContext) {
    let h = start(cx);
    dispatch(cx, &h, "view.toggle_ai");
    let click = |cx: &mut TestAppContext, h: &Harness, sel: &'static str| {
        let b = bounds(cx, h, sel);
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        vcx.simulate_click(b.center(), Modifiers::none());
        frame(cx, h);
    };
    click(cx, &h, "lumi-shell-tab-close-ai");
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right=[ai~,sqlref*] bottom=[output*,problems]");
    assert!(!has(cx, &h, "lumi-shell-tab-ai"), "숨긴 탭은 탭 줄에서 빠진다");
    click(cx, &h, "lumi-shell-tab-close-sqlref");
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right(닫힘)=[ai,sqlref*] bottom=[output*,problems]");
    dispatch(cx, &h, "view.toggle_ai");
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right=[ai*,sqlref] bottom=[output*,problems]");
}

/// 도크 머리 줄의 숨기기(−)·보기 > 도구 창 > 아래 도구 창: 도크를 닫고 다시 연다. 닫힌 아래 도크는 띠를 남기지 않는다(P2).
#[gpui::test]
fn hide_button_and_dock_toggle(cx: &mut TestAppContext) {
    let h = start(cx);
    let center_h = bounds(cx, &h, "panel-center").size.height;
    let b = bounds(cx, &h, "lumi-shell-hide-bottom");
    VisualTestContext::from_window(h.window, cx).simulate_click(b.center(), Modifiers::none());
    frame(cx, &h);
    assert!(layout(cx).contains("bottom(닫힘)"));
    let closed_h = bounds(cx, &h, "panel-center").size.height;
    // 아래 도크(220 + 구분선 1)만큼 문서 영역이 길어진다(띠 없음).
    assert!((closed_h - center_h - px(221.)).abs() < px(0.6), "{center_h:?} → {closed_h:?}");
    cx.update(|cx| cx.dispatch_action(&crate::actions::ToggleBottomToolWindow));
    frame(cx, &h);
    assert_eq!(layout(cx), DEFAULT);
}

/// 도크 안쪽 구분선을 끌어 크기를 바꾼다(도구 창 최소 120, 가운데 최소 240).
#[gpui::test]
fn dragging_the_dock_edge_resizes_it(cx: &mut TestAppContext) {
    let h = start(cx);
    let explorer = bounds(cx, &h, "panel-explorer");
    let edge = point(explorer.right() + px(0.5), explorer.center().y);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(edge, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(edge + point(px(8.), px(0.)), MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(edge + point(px(60.), px(0.)), MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(edge + point(px(60.), px(0.)), MouseButton::Left, Modifiers::none());
    frame(cx, &h);
    let w = bounds(cx, &h, "panel-explorer").size.width;
    assert!((w - px(340.)).abs() < px(2.), "끈 만큼 넓어진다: {w:?}");
    cx.update(|cx| crate::set_tool_window_size(cx, crate::ToolSide::Left, 10.0));
    frame(cx, &h);
    assert!((bounds(cx, &h, "panel-explorer").size.width - px(crate::layout::MIN_TOOL_SIZE)).abs() < px(0.6));
}

// ───────────── D2: 저장·복원·이주·병합·되돌리기·잠금 ─────────────

fn workbench(cx: &mut TestAppContext) -> gpui_kit::Entity<crate::Workbench> {
    cx.read(|cx| cx.global::<crate::ShellRuntime>().main.as_ref().and_then(|(_, wb)| wb.upgrade())).expect("주 창")
}

fn layout_file(h: &Harness) -> std::path::PathBuf {
    h._dir.0.join(super::persist::LAYOUT_FILE)
}

/// 배치를 바꾸고 저장(종료 때 `flush_prefs`) → 기본 배치로 되돌리기 → 파일에서 복원 = 같은 배치·같은 엔터티.
/// 다시 저장한 글은 바이트까지 같다.
#[gpui::test]
fn layout_saves_resets_and_restores(cx: &mut TestAppContext) {
    let h = start(cx);
    dispatch(cx, &h, "view.toggle_ai");
    drag_tab(cx, &h, "lumi-shell-tab-problems", |cx, h| at(bounds(cx, h, "lumi-shell-group-ai"), 0.5, 0.5));
    let arranged = layout(cx);
    cx.update(|cx| crate::flush_prefs(cx));
    let saved = std::fs::read_to_string(layout_file(&h)).expect("layout.json");
    assert!(saved.contains("\"format\": \"lumi-shell-layout\""), "{saved}");

    dispatch(cx, &h, "view.reset_layout");
    assert_eq!(layout(cx), DEFAULT, "기본 배치로 되돌리기");

    let wb = workbench(cx);
    let before = cx.read(|cx| wb.read(cx).dock.panel("problems", cx).unwrap().entity_id());
    cx.update_window(h.window, |_, window, cx| wb.update(cx, |wb, cx| super::persist::restore_or_default(&mut wb.dock, window, cx))).unwrap();
    frame(cx, &h);
    assert_eq!(layout(cx), arranged, "복원 뒤 같은 배치");
    let view = cx.read(|cx| {
        let wb = wb.read(cx);
        let pid = gpui_kit::base::dock::PanelId::from(before);
        wb.dock.area.read(cx).panel(pid).map(|v| v.view().entity_id())
    });
    assert_eq!(view, Some(before), "새로 만들지 않은 같은 엔터티");
    cx.update(|cx| crate::flush_prefs(cx));
    assert_eq!(std::fs::read_to_string(layout_file(&h)).unwrap(), saved, "다시 저장해도 같은 글");
}

/// 처음 실행(`layout.json` 없음): 옛 설정 `[layout]`(보임·크기·고른 탭·닫은 탭)이 배치로 옮겨지고 파일이 생긴다.
#[gpui::test]
fn old_layout_section_migrates_on_first_run(cx: &mut TestAppContext) {
    let h = start_in(cx, |dir| {
        std::fs::write(
            dir.join("config.toml"),
            "schema_version = 1\n[layout.left]\nsize = 300.0\n[layout.right]\nvisible = true\nsize = 400.0\n\
             [layout.bottom]\nvisible = true\nsize = 220.0\n[layout.tabs]\nright = \"sqlref\"\n[layout.closed]\nbottom = [\"problems\"]\n",
        )
        .unwrap();
    });
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right=[ai,sqlref*] bottom=[output*,problems~]");
    assert!((bounds(cx, &h, "panel-explorer").size.width - px(300.)).abs() < px(0.6));
    assert!((bounds(cx, &h, "panel-sqlref").size.width - px(400.)).abs() < px(0.6));
    cx.update(|cx| crate::flush_prefs(cx));
    let text = std::fs::read_to_string(layout_file(&h)).expect("이주 뒤 layout.json");
    assert!(super::persist::parse(&text).is_ok());
}

/// 깨진 파일·옛 판·같은 패널이 두 곳·문서 영역 없음 = 기본 배치(경고 로그).
#[gpui::test]
fn broken_layout_file_falls_back_to_default(cx: &mut TestAppContext) {
    let h = start_in(cx, |dir| std::fs::write(dir.join(super::persist::LAYOUT_FILE), "{ 깨짐").unwrap());
    assert_eq!(layout(cx), DEFAULT);
    let _ = h;
}

#[test]
fn layout_file_is_checked_before_loading() {
    use super::persist::{LoadError, parse};
    assert!(matches!(parse("{ 깨짐"), Err(LoadError::Parse(_))));
    let doc = |name: &str, format: &str, version: u32, dock_version: usize| {
        format!(
            r#"{{"format":"{format}","version":{version},"dock":{{"version":{dock_version},"center":{{"panel_name":"StackPanel","children":[{{"panel_name":"TabPanel","children":[{{"panel_name":"{name}","children":[],"info":{{"panel":null}}}}],"info":{{"tabs":{{"active_index":0}}}}}}],"info":{{"stack":{{"sizes":[100.0],"axis":0}}}}}}}}}}"#
        )
    };
    assert!(parse(&doc("documents", "lumi-shell-layout", 1, 1)).is_ok());
    assert_eq!(parse(&doc("documents", "other", 1, 1)).err(), Some(LoadError::Format));
    assert_eq!(parse(&doc("documents", "lumi-shell-layout", 2, 1)).err(), Some(LoadError::Version));
    assert_eq!(parse(&doc("documents", "lumi-shell-layout", 1, 0)).err(), Some(LoadError::Version));
    assert!(matches!(parse(&doc("output", "lumi-shell-layout", 1, 1)), Err(LoadError::Invalid(_))), "문서 영역이 없다");
}

/// 병합: 파일에 없는 패널(새 기능)은 기본 자리로 더하고, 이 빌드가 모르는 패널은 보이지 않게 들고 가 다음 저장에 남긴다.
#[gpui::test]
fn restore_merges_missing_and_keeps_unknown_panels(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(|cx| crate::flush_prefs(cx));
    let saved = std::fs::read_to_string(layout_file(&h)).unwrap();
    // 문제 패널을 "future_panel"(모르는 패널)로 바꾼 파일 = 문제는 없고 모르는 패널이 있다.
    let edited = saved.replace("\"problems\"", "\"future_panel\"");
    assert_ne!(edited, saved);
    std::fs::write(layout_file(&h), &edited).unwrap();
    let wb = workbench(cx);
    cx.update_window(h.window, |_, window, cx| wb.update(cx, |wb, cx| super::persist::restore_or_default(&mut wb.dock, window, cx))).unwrap();
    frame(cx, &h);
    let now = layout(cx);
    assert!(now.contains("bottom=[output,?~,problems*]"), "문제는 아래 도크로 되돌아오고 모르는 패널은 숨은 자리 지킴이: {now}");
    assert!(has(cx, &h, "lumi-shell-tab-output") && has(cx, &h, "lumi-shell-tab-problems"));
    cx.update(|cx| crate::flush_prefs(cx));
    let again = std::fs::read_to_string(layout_file(&h)).unwrap();
    assert!(again.contains("future_panel") && again.contains("\"problems\""), "모르는 패널이 다음 저장에 남는다");
}

/// 배치 잠금: 체크 표시, 탭을 끌어도 옮겨지지 않고 가장자리 띠도 없다. 크기 조절·명령은 그대로.
#[gpui::test]
fn layout_lock_blocks_dragging(cx: &mut TestAppContext) {
    let h = start(cx);
    let checked = |cx: &mut TestAppContext| cx.read(|cx| ActionRegistry::global(cx).get("view.lock_layout").is_some_and(|s| s.is_checked(cx)));
    assert!(!checked(cx));
    dispatch(cx, &h, "view.lock_layout");
    assert!(checked(cx));
    drag_tab(cx, &h, "lumi-shell-tab-problems", |cx, h| at(bounds(cx, h, "panel-explorer"), 0.5, 0.5));
    assert_eq!(layout(cx), DEFAULT, "잠그면 옮겨지지 않는다");
    dispatch(cx, &h, "view.problems");
    assert!(cx.read(|cx| super::is_shown(cx, "problems")), "명령은 그대로");
    dispatch(cx, &h, "view.lock_layout");
    assert!(!checked(cx));
    drag_tab(cx, &h, "lumi-shell-tab-problems", |cx, h| at(bounds(cx, h, "panel-explorer"), 0.5, 0.5));
    assert_eq!(layout(cx), "left=[explorer,problems*] center=[documents] right(닫힘)=[ai*,sqlref] bottom=[output]");
}

// ───────────── D3: 끌기 UX(탭 사이·다른 끌기·Esc·끄는 미리 보기·창 줄이기) ─────────────

/// 탭 위에 놓기 = 그 탭 앞, 같은 그룹 안 순서 바꾸기도 같다. 제자리(자기 탭 위)는 그대로.
#[gpui::test]
fn tabs_drop_between_tabs(cx: &mut TestAppContext) {
    let h = start(cx);
    dispatch(cx, &h, "view.toggle_ai");
    cx.update(|cx| crate::set_tool_window_size(cx, crate::ToolSide::Right, 520.0));
    // 다른 그룹에서: 문제 → AI 탭 앞
    drag_tab(cx, &h, "lumi-shell-tab-problems", |cx, h| bounds(cx, h, "lumi-shell-tab-ai").center());
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right=[problems*,ai,sqlref] bottom=[output]");
    // 같은 그룹에서: SQL → 문제 앞(맨 앞으로)
    drag_tab(cx, &h, "lumi-shell-tab-sqlref", |cx, h| bounds(cx, h, "lumi-shell-tab-problems").center());
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right=[sqlref*,problems,ai] bottom=[output]");
    // 같은 그룹에서 뒤로: SQL → AI 앞(= 문제 뒤)
    drag_tab(cx, &h, "lumi-shell-tab-sqlref", |cx, h| bounds(cx, h, "lumi-shell-tab-ai").center());
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right=[problems,sqlref*,ai] bottom=[output]");
    // 제자리: 자기 탭 위 = 그대로
    drag_tab(cx, &h, "lumi-shell-tab-ai", |cx, h| bounds(cx, h, "lumi-shell-tab-ai").center() + point(px(3.), px(0.)));
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right=[problems,sqlref*,ai] bottom=[output]");
}

#[test]
fn insert_slot_skips_no_op_positions() {
    use gpui_kit::base::dock::PanelId;
    let ids: Vec<PanelId> = (1..=4u64).map(PanelId::from_u64).collect();
    let slot = |same, before| super::skin::slot_for(&ids, same, ids[1], before);
    assert_eq!(slot(true, 1), None, "자기 앞");
    assert_eq!(slot(true, 2), None, "자기 뒤");
    assert_eq!(slot(true, 0), Some(0));
    assert_eq!(slot(true, 3), Some(2), "빠진 뒤 칸");
    assert_eq!(slot(true, 4), Some(3), "맨 뒤");
    assert_eq!(slot(false, 1), Some(1), "다른 그룹은 그 칸 그대로");
}

#[test]
fn reveal_shift_brings_clipped_tab_into_strip() {
    use super::skin::reveal_shift;
    // 줄 [100, 200]
    assert_eq!(reveal_shift(120.0, 160.0, 100.0, 200.0), 0.0, "온전히 보이면 그대로");
    assert_eq!(reveal_shift(80.0, 130.0, 100.0, 200.0), 20.0, "왼쪽이 잘리면 오른쪽으로 민다(표식 자리)");
    assert_eq!(reveal_shift(170.0, 230.0, 100.0, 200.0), -30.0, "오른쪽이 잘리면 왼쪽으로");
    assert_eq!(reveal_shift(150.0, 300.0, 100.0, 200.0), -50.0, "줄보다 넓으면 왼쪽 끝을 넘지 않는다");
}

/// 가장자리 띠는 패널을 끌 때만: 패널이 아닌 끌기(문서 탭·차트 상자 줌 자리)·도크 크기 조절 끌기에는 없다.
#[gpui::test]
fn edge_zones_only_for_panel_drags(cx: &mut TestAppContext) {
    let h = start(cx);
    let zones = |cx: &mut TestAppContext, h: &Harness| {
        ["lumi-shell-edge-top", "lumi-shell-edge-right"].into_iter().filter(|s| has(cx, h, s)).count()
    };
    // ① 다른 끌기
    let from = bounds(cx, &h, "probe-drag").center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(from + point(px(20.), px(10.)), MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(from + point(px(40.), px(20.)), MouseButton::Left, Modifiers::none());
    assert!(cx.read(|cx| cx.has_active_drag()), "다른 끌기가 시작됐다");
    assert_eq!(zones(cx, &h), 0, "다른 끌기에는 가장자리 띠가 없다");
    VisualTestContext::from_window(h.window, cx).simulate_mouse_up(from + point(px(40.), px(20.)), MouseButton::Left, Modifiers::none());
    frame(cx, &h);
    // ② 도크 크기 조절 끌기
    let explorer = bounds(cx, &h, "panel-explorer");
    let edge = point(explorer.right() + px(0.5), explorer.center().y);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(edge, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(edge + point(px(8.), px(0.)), MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(edge + point(px(20.), px(0.)), MouseButton::Left, Modifiers::none());
    assert_eq!(zones(cx, &h), 0, "크기 조절 끌기에는 가장자리 띠가 없다");
    VisualTestContext::from_window(h.window, cx).simulate_mouse_up(edge + point(px(20.), px(0.)), MouseButton::Left, Modifiers::none());
    frame(cx, &h);
    // ③ 패널 끌기에는 있다(위 + 닫힌 오른쪽)
    let from = bounds(cx, &h, "lumi-shell-tab-problems").center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(from + point(px(12.), px(-40.)), MouseButton::Left, Modifiers::none());
    assert_eq!(zones(cx, &h), 2, "패널 끌기 = 위·닫힌 오른쪽 띠");
    assert!(has(cx, &h, "lumi-shell-drag-ghost"), "끄는 동안 탭 모양 미리 보기");
    VisualTestContext::from_window(h.window, cx).simulate_mouse_up(from + point(px(12.), px(-40.)), MouseButton::Left, Modifiers::none());
    frame(cx, &h);
    assert_eq!(zones(cx, &h), 0);
    assert!(!has(cx, &h, "lumi-shell-drag-ghost"));
}

/// 패널을 끄는 중 Esc = 끌기 취소: 미리 보기·띠가 사라지고, 그 뒤 놓아도 배치는 그대로다.
#[gpui::test]
fn escape_cancels_a_panel_drag(cx: &mut TestAppContext) {
    let h = start(cx);
    let from = bounds(cx, &h, "lumi-shell-tab-problems").center();
    let to = at(bounds(cx, &h, "panel-explorer"), 0.5, 0.5);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(from + point(px(12.), px(8.)), MouseButton::Left, Modifiers::none());
    frame(cx, &h);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(to + point(px(1.), px(1.)), MouseButton::Left, Modifiers::none());
    assert!(has(cx, &h, "lumi-shell-drop-indicator"), "놓을 자리 미리 보기");
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_keystrokes("escape");
    frame(cx, &h);
    assert!(!cx.read(|cx| cx.has_active_drag()), "끌기가 멈췄다");
    assert!(!has(cx, &h, "lumi-shell-drop-indicator") && !has(cx, &h, "lumi-shell-edge-top") && !has(cx, &h, "lumi-shell-drag-ghost"));
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(to + point(px(2.), px(2.)), MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(to + point(px(2.), px(2.)), MouseButton::Left, Modifiers::none());
    frame(cx, &h);
    assert_eq!(layout(cx), DEFAULT, "취소한 끌기는 아무것도 옮기지 않는다");
}

/// 창이 줄면 문서 영역 최소 폭(240)을 지키도록 큰 도크부터 줄인다(도구 창 최소 120 아래로는 안 줄임).
#[gpui::test]
fn shrinking_the_window_keeps_the_center_minimum(cx: &mut TestAppContext) {
    let h = start(cx);
    dispatch(cx, &h, "view.toggle_ai");
    cx.update(|cx| crate::set_tool_window_size(cx, crate::ToolSide::Left, 420.0));
    frame(cx, &h);
    cx.update(|cx| crate::set_tool_window_size(cx, crate::ToolSide::Right, 360.0));
    frame(cx, &h);
    VisualTestContext::from_window(h.window, cx).simulate_resize(size(px(900.), px(800.)));
    frame(cx, &h);
    frame(cx, &h);
    let center = bounds(cx, &h, "panel-center").size.width;
    assert!(center >= px(crate::layout::MIN_CENTER_SIZE - 1.), "문서 영역 {center:?}");
    let (l, r) = (bounds(cx, &h, "panel-explorer").size.width, bounds(cx, &h, "panel-ai").size.width);
    assert!(l < px(420.) && l >= px(crate::layout::MIN_TOOL_SIZE - 1.), "왼쪽 {l:?}");
    assert!(r >= px(crate::layout::MIN_TOOL_SIZE - 1.), "오른쪽 {r:?}");
}

// ───────────── D4: 탭 문맥 메뉴·키보드 옮기기·최대화·도구 창 띠·도크 명령 ─────────────

fn right_click(cx: &mut TestAppContext, h: &Harness, sel: &'static str) {
    let b = bounds(cx, h, sel);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(b.center(), MouseButton::Right, Modifiers::none());
    vcx.simulate_mouse_up(b.center(), MouseButton::Right, Modifiers::none());
    frame(cx, h);
    // 열린 문맥 메뉴는 Esc 로 닫는다(명령은 시험이 직접 보낸다).
    VisualTestContext::from_window(h.window, cx).simulate_keystrokes("escape");
    frame(cx, h);
}

/// 탭 문맥 메뉴 묶음: 숨기기 | 왼쪽·오른쪽·아래·위로 옮기기 | 최대화. 오른쪽 누른 탭이 메뉴 명령의 대상이다.
#[gpui::test]
fn tab_menu_moves_hides_and_zooms_the_clicked_panel(cx: &mut TestAppContext) {
    let h = start(cx);
    let ids: Vec<String> = cx.read(|cx| {
        ActionRegistry::global(cx)
            .popup_entries(super::TAB_MENU, lumi_i18n::global(), &|_| false, &|_| true)
            .into_iter()
            .map(|e| match e {
                crate::PopupEntry::Separator => "|".to_string(),
                crate::PopupEntry::Action { id, .. } => id.to_string(),
                crate::PopupEntry::Submenu { .. } => "▸".to_string(),
            })
            .collect()
    });
    assert_eq!(
        ids.join(" "),
        "view.dock.hide | view.dock.move_left view.dock.move_right view.dock.move_bottom view.dock.move_top | view.dock.zoom"
    );
    // 문제 탭을 오른쪽 누르고 '왼쪽 도크로' → 탐색기 옆 탭
    right_click(cx, &h, "lumi-shell-tab-problems");
    dispatch(cx, &h, "view.dock.move_left");
    assert_eq!(layout(cx), "left=[explorer,problems*] center=[documents] right(닫힘)=[ai*,sqlref] bottom=[output]");
    // 최대화: 그 그룹이 작업 영역 전체, 문서 영역은 그려지지 않는다. 다시 = 되돌리기
    right_click(cx, &h, "lumi-shell-tab-problems");
    dispatch(cx, &h, "view.dock.zoom");
    assert!(cx.read(|cx| super::snapshot(cx).zoomed()));
    assert!(!has(cx, &h, "panel-center"), "최대화 중 문서 영역은 가려진다");
    dispatch(cx, &h, "view.dock.zoom");
    assert!(!cx.read(|cx| super::snapshot(cx).zoomed()));
    assert!(has(cx, &h, "panel-center"));
    // 숨기기 = 탭 × 와 같다
    right_click(cx, &h, "lumi-shell-tab-explorer");
    dispatch(cx, &h, "view.dock.hide");
    assert_eq!(layout(cx), "left=[explorer~,problems*] center=[documents] right(닫힘)=[ai*,sqlref] bottom=[output]");
}

/// 마우스 없이 옮기기: 명령(키·팔레트·보기 > 도구 창 > 패널 옮기기)이 마지막으로 연 패널에 작용한다.
#[gpui::test]
fn keyboard_commands_move_the_current_panel(cx: &mut TestAppContext) {
    let h = start(cx);
    dispatch(cx, &h, "view.problems"); // 고르기(이 패널이 명령 대상)
    dispatch(cx, &h, "view.dock.move_right");
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right=[ai,sqlref,problems*] bottom=[output]");
    // 빠진 도크는 남은 패널로 열려 있다
    dispatch(cx, &h, "view.dock.move_top");
    assert_eq!(layout(cx), "left=[explorer] center=([problems]/[documents]) right=[ai,sqlref*] bottom=[output]");
    dispatch(cx, &h, "view.dock.move_bottom");
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right=[ai,sqlref*] bottom=[output,problems*]");
    // 이미 그 도크에 있으면 그대로(보이기만)
    dispatch(cx, &h, "view.dock.move_bottom");
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right=[ai,sqlref*] bottom=[output,problems*]");
    // 숨긴 패널도 옮기면 다시 보인다
    dispatch(cx, &h, "view.dock.hide");
    assert!(!cx.read(|cx| super::is_shown(cx, "problems")));
    dispatch(cx, &h, "view.dock.move_left");
    assert!(cx.read(|cx| super::is_shown(cx, "problems")));
    // 도크 열기/닫기(보기 > 도구 창, 체크)
    let checked = |cx: &mut TestAppContext, id: &str| cx.read(|cx| ActionRegistry::global(cx).get(id).is_some_and(|s| s.is_checked(cx)));
    assert!(checked(cx, "view.dock.right"));
    dispatch(cx, &h, "view.dock.right");
    assert!(!checked(cx, "view.dock.right") && layout(cx).contains("right(닫힘)=[ai,sqlref*]"));
    dispatch(cx, &h, "view.dock.right");
    assert!(checked(cx, "view.dock.right"));
}

/// 활동 바(docs/34 D8): 창 왼쪽 고정 폭 세로 줄에 모든 도구 창 아이콘(왼쪽 도크 | 아래 도크 | 오른쪽 도크 순 구역).
/// 접힌 패널이 없어도 늘 보인다. 누르면 보이기/감추기, 보이는 패널은 고른 모양, 패널을 끌어 구역에 놓으면 그 도크로.
/// 보기 > 도구 창 > 활동 바로 끈다.
#[gpui::test]
fn activity_bar_lists_every_panel_by_dock_and_toggles(cx: &mut TestAppContext) {
    let h = start(cx);
    let bar = bounds(cx, &h, "lumi-shell-activity-bar");
    // 구역 순서: 왼쪽(탐색기) → 아래(출력·문제) → 오른쪽(AI·SQL), 구역 안은 도킹 탭 순서
    let ys: Vec<_> = ["explorer", "output", "problems", "ai", "sqlref"]
        .iter()
        .map(|id| {
            let sel: &'static str = Box::leak(format!("lumi-shell-strip-{id}").into_boxed_str());
            let b = bounds(cx, &h, sel);
            assert!(bar.contains(&b.center()), "{id} 아이콘은 활동 바 안에");
            b.center().y
        })
        .collect();
    assert!(ys.windows(2).all(|w| w[0] < w[1]), "구역 순서 왼쪽 → 아래 → 오른쪽: {ys:?}");
    let click = |cx: &mut TestAppContext, h: &Harness, sel: &'static str| {
        let b = bounds(cx, h, sel);
        VisualTestContext::from_window(h.window, cx).simulate_click(b.center(), Modifiers::none());
        frame(cx, h);
    };
    click(cx, &h, "lumi-shell-strip-sqlref");
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right=[ai,sqlref*] bottom=[output*,problems]");
    // 도크가 열려도 활동 바는 그대로(아이콘은 모두 남는다)
    assert!(has(cx, &h, "lumi-shell-strip-ai") && has(cx, &h, "lumi-shell-activity-bar"));
    // 이미 고른 패널을 다시 누르면 감춤(VS Code 방식)
    click(cx, &h, "lumi-shell-strip-sqlref");
    assert!(layout(cx).contains("right(닫힘)") || layout(cx).contains("sqlref~"), "{}", layout(cx));
    // 패널을 활동 바 오른쪽 구역에 놓기 = 오른쪽 도크로
    dispatch(cx, &h, "view.dock.right");
    drag_tab(cx, &h, "lumi-shell-tab-problems", |cx, h| bounds(cx, h, "lumi-shell-strip-ai").center());
    assert!(layout(cx).contains("problems"), "{}", layout(cx));
    assert!(!layout(cx).contains("bottom=[output,problems"), "{}", layout(cx));
    // 활동 바 끄기: 아이콘이 모두 사라지고 탐색기가 창 왼쪽부터
    dispatch(cx, &h, "view.activity_bar");
    assert!(!has(cx, &h, "lumi-shell-activity-bar") && !has(cx, &h, "lumi-shell-strip-ai"));
    assert!(bounds(cx, &h, "panel-explorer").origin.x < px(1.));
    assert!(!cx.read(|cx| crate::prefs::shell_prefs(cx).layout.strips));
}

// ───────────── 띠 아이콘 끌기·두 번 누르기 최대화(2026-10-26) ─────────────

fn double_click(cx: &mut TestAppContext, h: &Harness, sel: &'static str) {
    let at = bounds(cx, h, sel).center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    for n in 1..=2 {
        vcx.simulate_event(gpui::MouseDownEvent { position: at, modifiers: Modifiers::none(), button: MouseButton::Left, click_count: n, first_mouse: false });
        vcx.simulate_event(gpui::MouseUpEvent { position: at, modifiers: Modifiers::none(), button: MouseButton::Left, click_count: n });
    }
    frame(cx, h);
}

/// 띠 아이콘 끌기: 같은 띠 안 순서(그 아이콘 앞), 다른 띠의 아이콘 앞(그 패널 묶음으로, 닫힌 도크는 닫힌 채),
/// 띠 빈 곳(그 쪽 도크로 열림), 도크 탭 줄. 끄는 동안 탭 모양 미리 보기·가장자리 띠. Esc 취소, 잠금 중엔 끌리지 않는다.
#[gpui::test]
fn strip_icons_drag_to_reorder_and_move(cx: &mut TestAppContext) {
    let h = start(cx);
    // 같은 띠 안: SQL 을 AI 앞으로 — 닫힌 도크는 닫힌 채(순서만)
    let ghost = {
        let from = bounds(cx, &h, "lumi-shell-strip-sqlref").center();
        let to = at(bounds(cx, &h, "lumi-shell-strip-ai"), 0.5, 0.3);
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        vcx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        vcx.simulate_mouse_move(from + point(px(2.), px(-12.)), MouseButton::Left, Modifiers::none());
        frame(cx, &h);
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        vcx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        frame(cx, &h);
        let seen = has(cx, &h, "lumi-shell-drag-ghost") && has(cx, &h, "lumi-shell-edge-top");
        VisualTestContext::from_window(h.window, cx).simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        frame(cx, &h);
        seen
    };
    assert!(ghost, "띠 아이콘 끌기도 패널 끌기(미리 보기·가장자리 띠)");
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right(닫힘)=[sqlref,ai*] bottom=[output*,problems]");
    // 제자리(바로 앞)에 놓으면 그대로
    drag_tab(cx, &h, "lumi-shell-strip-sqlref", |cx, h| at(bounds(cx, h, "lumi-shell-strip-ai"), 0.5, 0.3));
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right(닫힘)=[sqlref,ai*] bottom=[output*,problems]");
    // 문제를 숨긴다 → AI 아이콘을 활동 바의 출력 아이콘 앞으로(아래 도크 묶음, 숨김 아닌 채)
    dispatch(cx, &h, "view.problems");
    dispatch(cx, &h, "view.dock.hide");
    assert!(has(cx, &h, "lumi-shell-activity-bar"));
    drag_tab(cx, &h, "lumi-shell-strip-ai", |cx, h| at(bounds(cx, h, "lumi-shell-strip-output"), 0.5, 0.3));
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right(닫힘)=[sqlref] bottom=[ai,output*,problems~]");
    // 왼쪽 도크의 탐색기 아이콘 앞 = 왼쪽 도크로(열림)
    drag_tab(cx, &h, "lumi-shell-strip-sqlref", |cx, h| at(bounds(cx, h, "lumi-shell-strip-explorer"), 0.5, 0.3));
    assert_eq!(layout(cx), "left=[sqlref,explorer*] center=[documents] right(닫힘)=[] bottom=[ai,output*,problems~]");
    // 띠 아이콘을 도크 탭 줄에 놓기 = 그 묶음 끝
    drag_tab(cx, &h, "lumi-shell-strip-problems", |cx, h| at(bounds(cx, h, "lumi-shell-tool-header-left"), 0.9, 0.5));
    assert!(layout(cx).contains("explorer,problems~] center"), "{}", layout(cx));
    assert!(layout(cx).ends_with("bottom=[ai,output*]"), "{}", layout(cx));
}

/// 띠 아이콘 끌기 Esc 취소·잠금 중 끌기 없음.
#[gpui::test]
fn strip_icon_drag_cancels_and_respects_the_lock(cx: &mut TestAppContext) {
    let h = start(cx);
    let from = bounds(cx, &h, "lumi-shell-strip-sqlref").center();
    let to = at(bounds(cx, &h, "lumi-shell-strip-ai"), 0.5, 0.3);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(from + point(px(2.), px(-12.)), MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    assert!(has(cx, &h, "lumi-shell-drag-ghost"));
    VisualTestContext::from_window(h.window, cx).simulate_keystrokes("escape");
    frame(cx, &h);
    assert!(!cx.read(|cx| cx.has_active_drag()));
    VisualTestContext::from_window(h.window, cx).simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    frame(cx, &h);
    assert_eq!(layout(cx), DEFAULT, "취소한 띠 끌기는 아무것도 옮기지 않는다");
    // 잠금: 끌기가 붙지 않는다(미리 보기 없음·배치 그대로)
    dispatch(cx, &h, "view.lock_layout");
    let from = bounds(cx, &h, "lumi-shell-strip-sqlref").center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(from + point(px(2.), px(-12.)), MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    assert!(!has(cx, &h, "lumi-shell-drag-ghost"), "잠금 중엔 띠 아이콘이 끌리지 않는다");
    VisualTestContext::from_window(h.window, cx).simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    frame(cx, &h);
    assert_eq!(layout(cx), DEFAULT);
}

/// 두 번 누르기 = 그 패널 최대화 / 되돌리기: 탭·혼자인 패널 머리 줄·띠 아이콘(접힌 패널은 열고 최대화).
#[gpui::test]
fn double_click_zooms_tabs_headers_and_strip_icons(cx: &mut TestAppContext) {
    let h = start(cx);
    let zoomed = |cx: &mut TestAppContext| cx.read(|cx| super::snapshot(cx).zoomed());
    double_click(cx, &h, "lumi-shell-tab-problems");
    assert!(zoomed(cx));
    assert!(!has(cx, &h, "panel-center"));
    assert!(layout(cx).contains("bottom=[output,problems*]"), "{}", layout(cx));
    double_click(cx, &h, "lumi-shell-tab-problems");
    assert!(!zoomed(cx));
    // 혼자인 패널(탐색기) 머리 줄
    double_click(cx, &h, "lumi-shell-tab-explorer");
    assert!(zoomed(cx));
    double_click(cx, &h, "lumi-shell-tab-explorer");
    assert!(!zoomed(cx));
    // 띠 아이콘: 닫힌 오른쪽 도크의 SQL → 열고 최대화
    double_click(cx, &h, "lumi-shell-strip-sqlref");
    assert!(zoomed(cx), "{}", layout(cx));
    assert!(cx.read(|cx| super::is_shown(cx, "sqlref")));
    assert!(has(cx, &h, "panel-sqlref") && !has(cx, &h, "panel-center"));
    // 활동 바는 늘 남는다(둘째 누르기가 같은 아이콘에 닿는다)
    assert!(has(cx, &h, "lumi-shell-strip-sqlref") && has(cx, &h, "lumi-shell-activity-bar"));
}

// ───────────── 활동 바: 빠른 동작·관리 묶음·사용자 지정·넘침(2026-10-27) ─────────────

/// 구역 순서: 도구 창 구역 → 빠른 동작(명령 팔레트) → … → 관리(설정·정보, 맨 아래). 우클릭 = 사용자 지정 메뉴.
#[gpui::test]
fn activity_bar_has_quick_and_manage_groups(cx: &mut TestAppContext) {
    // 빠른 동작은 개발자가 지정한 것만(기본 셸 공용 명령에는 없다)
    let h = start(cx);
    assert!(!has(cx, &h, "lumi-activity-app.command_palette"));
    drop(h);
    let h = start_quick(cx);
    let bar = bounds(cx, &h, "lumi-shell-activity-bar");
    let sqlref = bounds(cx, &h, "lumi-shell-strip-sqlref");
    let quick = bounds(cx, &h, "lumi-activity-app.command_palette");
    let settings = bounds(cx, &h, "lumi-activity-app.settings");
    let about = bounds(cx, &h, "lumi-activity-app.about");
    assert!(sqlref.center().y < quick.center().y, "도구 창 구역 아래에 빠른 동작");
    assert!(quick.center().y < settings.center().y && settings.center().y < about.center().y, "관리 묶음은 아래");
    assert!(bar.bottom() - about.bottom() < px(20.), "관리 묶음은 맨 아래에 붙는다: {bar:?} {about:?}");
    // 우클릭 = 사용자 지정 메뉴
    let right = bounds(cx, &h, "lumi-activity-app.settings").center();
    VisualTestContext::from_window(h.window, cx).simulate_mouse_down(right, MouseButton::Right, Modifiers::none());
    frame(cx, &h);
    let wb = cx.read(|cx| cx.global::<crate::ShellRuntime>().main.clone().unwrap().1);
    assert!(cx.read(|cx| wb.upgrade().unwrap().read(cx).toolbar_menu().is_some()), "활동 바 단추 우클릭은 사용자 지정 메뉴를 연다");
}

/// 설정 `[activitybar]`: 숨기기·올리기·옮기기가 차이만 저장되고 바에 반영된다. 모르는 ID 는 남는다.
#[gpui::test]
fn activity_bar_customization_round_trips(cx: &mut TestAppContext) {
    let h = start(cx);
    use crate::toolbar_custom::{Target, toggle_in};
    assert!(cx.read(|cx| crate::activity_bar::manage_items(cx)).iter().map(|s| s.to_string()).eq(["app.settings".to_string(), "app.about".to_string()]));
    // 숨기기 → 바에서 사라짐, 설정엔 hidden 만
    cx.update(|cx| toggle_in(cx, "app.settings", Target::Activity));
    assert!(!has(cx, &h, "lumi-activity-app.settings"));
    let prefs = cx.read(|cx| crate::prefs::shell_prefs(cx).activity.clone());
    assert_eq!(prefs.hidden, ["app.settings"]);
    assert!(prefs.added.is_empty() && prefs.order.is_empty());
    // 다시 켜기 → 기본과 같으니 저장 없음
    cx.update(|cx| toggle_in(cx, "app.settings", Target::Activity));
    assert!(has(cx, &h, "lumi-activity-app.settings"));
    assert!(cx.read(|cx| crate::prefs::shell_prefs(cx).activity.is_default()));
    // 개발자가 지정하지 않은 명령은 올릴 수 없다(켜 보아도 아무 일 없다)
    cx.update(|cx| toggle_in(cx, "app.command_palette", Target::Activity));
    cx.update(|cx| toggle_in(cx, "app.quit", Target::Activity));
    assert!(!has(cx, &h, "lumi-activity-app.quit") && !has(cx, &h, "lumi-activity-app.command_palette"));
    assert!(cx.read(|cx| crate::prefs::shell_prefs(cx).activity.is_default()), "설정에도 쓰지 않는다");
    // 옮기기: 정보를 설정 위로 → order 재정의
    assert!(cx.update(|cx| crate::activity_bar::move_item(cx, "app.about", -1)));
    frame(cx, &h);
    assert!(bounds(cx, &h, "lumi-activity-app.about").center().y < bounds(cx, &h, "lumi-activity-app.settings").center().y);
    assert!(!cx.update(|cx| crate::activity_bar::move_item(cx, "app.about", -1)), "맨 위는 더 못 올림");
    // 설정 파일 꼴: [activitybar] 절에 차이만, 모르는 ID 는 보존
    let toml = cx.read(|cx| toml_edit::ser::to_string(&crate::prefs::shell_prefs(cx)).unwrap());
    assert!(toml.contains("activitybar") && toml.contains("app.about"), "{toml}");
    let mut read: ShellPrefs = toml_edit::de::from_str("[activitybar]
added = [\"zzz.unknown\"]
hidden = 5
").unwrap();
    assert_eq!(read.activity.added, ["zzz.unknown"], "깨진 hidden 은 그 값만 기본으로, 모르는 ID 는 보존");
    assert!(read.activity.hidden.is_empty());
    read.activity.reset(&Default::default());
    assert_eq!(read.activity.added, ["zzz.unknown"]);
    // 기본값으로
    cx.update(crate::activity_bar::reset);
    frame(cx, &h);
    assert!(cx.read(|cx| crate::prefs::shell_prefs(cx).activity.is_default()));
}

/// 낮은 창에서는 들어가는 만큼만 그리고 나머지는 `…` 넘침 메뉴로(관리 묶음은 늘 보인다).
#[gpui::test]
fn activity_bar_overflows_into_a_menu_when_short(cx: &mut TestAppContext) {
    let h = start(cx);
    assert!(!has(cx, &h, "lumi-activity-overflow"), "충분히 높으면 넘침 없음");
    let vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_resize(size(px(1000.), px(330.)));
    frame(cx, &h);
    frame(cx, &h);
    assert!(has(cx, &h, "lumi-activity-overflow"), "낮은 창은 넘침 단추");
    assert!(has(cx, &h, "lumi-activity-app.settings") && has(cx, &h, "lumi-activity-app.about"), "관리 묶음은 늘 보인다");
    assert!(has(cx, &h, "lumi-shell-strip-explorer"), "앞쪽 항목은 남는다");
    let bar = bounds(cx, &h, "lumi-shell-activity-bar");
    let more = bounds(cx, &h, "lumi-activity-overflow");
    assert!(bar.contains(&more.center()) && more.bottom() <= bounds(cx, &h, "lumi-activity-app.settings").origin.y + px(1.));
}

/// 활동 바 넘침도 **스스로** 다시 그려 자리 잡는다(높이를 재는 때가 그리는 도중): 저절로 그린 결과 = 강제로 더 그린 결과.
#[gpui::test]
fn activity_bar_overflow_settles_without_an_extra_redraw(cx: &mut TestAppContext) {
    let h = start(cx);
    let state = |cx: &mut TestAppContext| {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        (vcx.debug_bounds("lumi-activity-overflow"), vcx.debug_bounds("lumi-shell-strip-explorer").is_some())
    };
    let mut bad = Vec::new();
    for height in [700, 330, 700, 290, 520, 300, 900, 360, 340, 600] {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        vcx.simulate_resize(size(px(1000.), px(height as f32)));
        vcx.run_until_parked();
        let natural = state(cx);
        frame(cx, &h);
        frame(cx, &h);
        if state(cx) != natural {
            bad.push(height);
        }
    }
    assert!(bad.is_empty(), "한 번 더 그려야 자리 잡는 높이: {bad:?}");
}

/// 분할된 도크 그룹(뿌리가 아닌 그룹)의 탭 줄은 그린 폭을 재어 맞춘다. 폭이 바뀌면 **스스로** 다시 그려 자리 잡는다
/// (재는 때가 그리는 도중이라 `refresh`를 미뤄야 한다): 저절로 그린 결과 = 강제로 더 그린 결과.
#[gpui::test]
fn split_group_tabs_settle_without_an_extra_redraw(cx: &mut TestAppContext) {
    let h = start(cx);
    // 탐색기를 출력 오른쪽 가장자리로 = 아래 도크 안 가로 분할. [output, problems] 는 뿌리가 아닌 그룹이 되고 폭은 창 폭을 따른다.
    drag_tab(cx, &h, "lumi-shell-tab-explorer", |cx, h| at(bounds(cx, h, "lumi-shell-group-output"), 0.92, 0.6));
    assert!(layout(cx).contains("bottom=([output*,problems]|[explorer])"), "{}", layout(cx));
    let state = |cx: &mut TestAppContext| {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        ["lumi-shell-tab-output", "lumi-shell-tab-problems"].map(|s| vcx.debug_bounds(s).map(|b| f32::from(b.size.width).round()))
    };
    let mut bad = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for width in [1200, 420, 1200, 380, 700, 400, 1300, 450, 430, 900] {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        vcx.simulate_resize(size(px(width as f32), px(800.)));
        vcx.run_until_parked();
        let natural = state(cx);
        frame(cx, &h);
        frame(cx, &h);
        let forced = state(cx);
        seen.insert(format!("{forced:?}"));
        if forced != natural {
            bad.push(width);
        }
    }
    assert!(seen.len() > 1, "폭에 따라 탭 모양이 바뀌어야 의미 있는 시험: {seen:?}");
    assert!(bad.is_empty(), "한 번 더 그려야 자리 잡는 폭: {bad:?}");
}

// ───────────── 활동 바 사용자 지정 대화상자(2026-10-27) ─────────────

fn dyn_bounds(cx: &mut TestAppContext, h: &Harness, sel: &str) -> Option<Bounds<Pixels>> {
    frame(cx, h);
    VisualTestContext::from_window(h.window, cx).debug_bounds(Box::leak(sel.to_string().into_boxed_str()))
}

fn click_dyn(cx: &mut TestAppContext, h: &Harness, sel: &str) {
    let at = dyn_bounds(cx, h, sel).unwrap_or_else(|| panic!("화면에 없음: {sel}")).center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    frame(cx, h);
}

fn activity_prefs(cx: &mut TestAppContext) -> crate::toolbar_custom::ToolbarPrefs {
    cx.read(|cx| crate::prefs::shell_prefs(cx).activity.clone())
}

/// 보기 메뉴 명령 = 「도구 모음·단추」 쪽(활동 바 탭, 앱 설정 대화상자가 없으면 이 쪽만 든 대화상자): 찾기로 거르고,
/// 숨기기(체크)·묶음 안 위로 옮기기 — 누를 때마다 바로 `[activitybar]` 에 차이만 저장되어 바에 반영된다. [기본값으로]도 바로.
/// **후보는 개발자가 지정한 명령뿐**이라 사용자가 다른 명령을 올릴 수 없다(2026-11-09).
#[gpui::test]
fn activity_customize_page_hides_and_reorders_at_once(cx: &mut TestAppContext) {
    let h = start_quick(cx);
    dispatch(cx, &h, "view.activity_bar_customize");
    assert!(has(cx, &h, "lumi-ab-editor-cands") && has(cx, &h, "lumi-ab-editor-list"));
    // 후보 = 개발자가 활동 바에 지정한 명령뿐
    let (cands, all_dev) = cx.read(|cx| {
        let reg = crate::ActionRegistry::global(cx);
        let c = crate::activity_bar::activity_candidates(cx);
        (c.len(), c.iter().all(|c| reg.get(&c.id).is_some_and(|s| s.activity_placement().is_some())))
    });
    assert!(cands > 0 && all_dev, "개발자 지정 명령만 후보");
    assert!(dyn_bounds(cx, &h, "lumi-ab-cand-app.about").is_some());
    cx.simulate_input(h.window, "quit");
    frame(cx, &h);
    assert!(dyn_bounds(cx, &h, "lumi-ab-cand-app.quit").is_some());
    assert!(dyn_bounds(cx, &h, "lumi-ab-cand-app.about").is_none(), "찾기로 걸러진다");
    // 지금 집합에 이미 있는 명령이라 오른쪽 목록에도 처음부터 있다
    assert!(dyn_bounds(cx, &h, "lumi-ab-editor-row-app.quit").is_some());
    // 기본 명령 숨기기(체크 끄기): 줄은 남는다
    click_dyn(cx, &h, "lumi-ab-editor-row-app.settings");
    cx.simulate_keystrokes(h.window, "space");
    frame(cx, &h);
    assert!(dyn_bounds(cx, &h, "lumi-ab-editor-row-app.settings").is_some(), "숨겨도 줄이 남는다");
    // 관리 묶음 안에서 정보를 위로: 설정이 첫 줄이었으니 정보를 올리면 둘의 순서가 바뀐다
    click_dyn(cx, &h, "lumi-ab-editor-row-app.about");
    click_dyn(cx, &h, "lumi-ab-editor-up");
    let rows = dyn_bounds(cx, &h, "lumi-ab-editor-row-app.quit").unwrap();
    let about = dyn_bounds(cx, &h, "lumi-ab-editor-row-app.about").unwrap();
    assert!(rows.origin.y < about.origin.y, "빠른 동작 묶음이 관리 묶음 위");
    let p = activity_prefs(cx);
    assert_eq!(p.hidden, ["app.settings"]);
    assert!(p.added.is_empty(), "올린 명령은 없다: {:?}", p.added);
    assert!(p.order["app.about"] < p.order["app.settings"], "{:?}", p.order);
    assert!(!has(cx, &h, "lumi-activity-app.settings"));
    assert!(has(cx, &h, "lumi-activity-app.quit") && has(cx, &h, "lumi-activity-app.about"));
    let about = dyn_bounds(cx, &h, "lumi-activity-app.about").unwrap();
    assert!(about.origin.y > dyn_bounds(cx, &h, "lumi-activity-app.quit").unwrap().origin.y);
    // [닫기] 뒤 다시 열어도 그대로, [기본값으로] = 바로 기본
    click_dyn(cx, &h, "lumi-buttons-close");
    assert_eq!(activity_prefs(cx), p, "닫아도 그대로");
    dispatch(cx, &h, "view.activity_bar_customize");
    click_dyn(cx, &h, "lumi-ab-editor-reset");
    assert!(activity_prefs(cx).is_default(), "기본값으로 = 바로 기본");
    assert!(has(cx, &h, "lumi-activity-app.settings"));
    click_dyn(cx, &h, "lumi-buttons-close");
}

/// 우클릭 메뉴의 '사용자 지정...'(접근 키 C)이 「도구 모음·단추」 쪽(활동 바 탭)을 연다.
#[gpui::test]
fn activity_context_menu_opens_the_customize_page(cx: &mut TestAppContext) {
    let h = start(cx);
    let right = bounds(cx, &h, "lumi-activity-app.settings").center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(right, MouseButton::Right, Modifiers::none());
    vcx.simulate_mouse_up(right, MouseButton::Right, Modifiers::none());
    frame(cx, &h);
    assert!(!has(cx, &h, "lumi-ab-editor-cands"));
    VisualTestContext::from_window(h.window, cx).simulate_keystrokes("c");
    frame(cx, &h);
    assert!(has(cx, &h, "lumi-ab-editor-cands"), "접근 키 C 로 쪽이 열린다");
}

// ───────────── 상태 표시줄 사용자 지정: 구역 안 순서(2026-10-27) ─────────────

/// 같은 구역 칩 둘(시험용 `alpha`·`beta`)의 순서를 「도구 모음·단추」 쪽(상태 표시줄 탭)에서 바꾼다: 누르는 즉시 `[statusbar] order`에
/// 차이만 저장되어 칩 순서가 바뀐다. 구역 끝을 넘지 않는다. [기본값으로]면 저장 항목이 사라진다. 탭으로 다른 줄로 옮길 수 있다.
#[gpui::test]
fn statusbar_page_reorders_chips_inside_a_group(cx: &mut TestAppContext) {
    let h = start_with_chips(cx);
    let x = |cx: &mut TestAppContext, sel: &str| dyn_bounds(cx, &h, sel).unwrap_or_else(|| panic!("없음: {sel}")).origin.x;
    assert!(x(cx, "lumi-sb-chip-alpha") < x(cx, "lumi-sb-chip-beta"), "기본은 등록 순서");
    dispatch(cx, &h, "view.statusbar_customize");
    assert!(has(cx, &h, "lumi-sb-editor-list"));
    click_dyn(cx, &h, "lumi-sb-row-alpha");
    assert!(dyn_bounds(cx, &h, "lumi-sb-up").is_some());
    click_dyn(cx, &h, "lumi-sb-down");
    click_dyn(cx, &h, "lumi-sb-down"); // 구역 끝: 더 못 내려간다
    let p = cx.read(|cx| crate::shell_prefs(cx).statusbar.clone());
    assert_eq!(p.order, ["beta", "alpha"], "바로 쓴다: {p:?}");
    assert!(x(cx, "lumi-sb-chip-beta") < x(cx, "lumi-sb-chip-alpha"), "순서가 바뀐다");
    click_dyn(cx, &h, "lumi-sb-reset");
    assert!(cx.read(|cx| crate::shell_prefs(cx).statusbar.is_default()));
    assert!(x(cx, "lumi-sb-chip-alpha") < x(cx, "lumi-sb-chip-beta"));
    // 탭: 상태 표시줄 → 활동 바
    click_dyn(cx, &h, "lumi-buttons-tab-activity");
    assert!(has(cx, &h, "lumi-ab-editor-list") && !has(cx, &h, "lumi-sb-editor-list"));
    click_dyn(cx, &h, "lumi-buttons-close");
}

/// D4 키보드 대안: 칩(단추)에 초점이 있을 때 Alt+→ 로 같은 구역 이웃과 자리를 바꾼다(Tab 으로 칩에 간다).
#[gpui::test]
fn statusbar_chips_reorder_with_alt_arrows(cx: &mut TestAppContext) {
    let h = start_with_chips(cx);
    let order = |cx: &mut TestAppContext| cx.read(|cx| crate::shell_prefs(cx).statusbar.order.clone());
    let mut found = false;
    for _ in 0..200 {
        VisualTestContext::from_window(h.window, cx).simulate_keystrokes("tab");
        frame(cx, &h);
        let stack = cx.update_window(h.window, |_, window, _| window.context_stack()).unwrap();
        if !stack.iter().any(|c| format!("{c:?}").contains(crate::reorder::KEY_CONTEXT_H)) {
            continue;
        }
        VisualTestContext::from_window(h.window, cx).simulate_keystrokes("alt-right");
        frame(cx, &h);
        found = true;
        break;
    }
    assert!(found, "Tab 으로 칩에 간다");
    assert_eq!(order(cx), ["beta", "alpha"], "첫 칩에서 Alt+→");
    let x = |cx: &mut TestAppContext, sel: &str| dyn_bounds(cx, &h, sel).unwrap().origin.x;
    assert!(x(cx, "lumi-sb-chip-beta") < x(cx, "lumi-sb-chip-alpha"));
    // 이동 뒤 초점 유지: 초점이 옮긴 칩(alpha, 이제 두 번째)에 남아 있으면 Alt+← 가 되돌린다
    // (자리를 따라 beta 로 갔다면 첫 칸이라 아무 일도 없다)
    VisualTestContext::from_window(h.window, cx).simulate_keystrokes("alt-left");
    frame(cx, &h);
    assert!(x(cx, "lumi-sb-chip-alpha") < x(cx, "lumi-sb-chip-beta"), "초점이 옮긴 칩에 남는다: {:?}", order(cx));
}

/// 초점이 있는 도구 창 탭의 패널 ID(키 문맥 `tool_tab`).
fn focused_tool_tab(cx: &mut TestAppContext, h: &Harness) -> Option<String> {
    let stack = cx.update_window(h.window, |_, window, _| window.context_stack()).unwrap();
    stack.iter().rev().find_map(|c| c.get("tool_tab").map(|s| s.to_string()))
}

/// Tab 으로 돌아 도구 창 탭 `id`에 초점을 둔다.
fn tab_to_tool_tab(cx: &mut TestAppContext, h: &Harness, id: &str) -> bool {
    for _ in 0..200 {
        VisualTestContext::from_window(h.window, cx).simulate_keystrokes("tab");
        frame(cx, h);
        if focused_tool_tab(cx, h).as_deref() == Some(id) {
            return true;
        }
    }
    false
}

/// 도구 창 탭 순서 키보드 대안(2026-11-25): Tab 으로 탭에 가서 Alt+←/→ = 같은 묶음 안 이웃과 자리 바꾸기(칩과 같은 키).
/// 옮긴 뒤에도 초점은 그 탭에 남고, 고른 탭은 고른 채, 묶음 끝·배치 잠금이면 아무 일 없음. 마우스로 탭을 누르면 탭이 아니라
/// 예전처럼 패널 쪽이 초점을 받는다(탭 문맥 없음).
#[gpui::test]
fn tool_window_tabs_reorder_with_alt_arrows_and_keep_focus(cx: &mut TestAppContext) {
    let h = start(cx);
    assert_eq!(layout(cx), DEFAULT);
    assert!(DEFAULT.contains("bottom=[output*,problems]"), "{DEFAULT}");
    assert!(tab_to_tool_tab(cx, &h, "output"), "Tab 으로 출력 탭에 간다");
    let key = |cx: &mut TestAppContext, k: &str| {
        VisualTestContext::from_window(h.window, cx).simulate_keystrokes(k);
        frame(cx, &h);
    };
    // 첫 칸에서 Alt+← = 아무 일 없음
    key(cx, "alt-left");
    assert!(layout(cx).ends_with("bottom=[output*,problems]"), "{}", layout(cx));
    key(cx, "alt-right");
    assert!(layout(cx).ends_with("bottom=[problems,output*]"), "옮긴 탭은 고른 채: {}", layout(cx));
    assert_eq!(focused_tool_tab(cx, &h).as_deref(), Some("output"), "이동 뒤 초점이 같은 탭에 남는다");
    let x = |cx: &mut TestAppContext, sel: &'static str| bounds(cx, &h, sel).origin.x;
    assert!(x(cx, "lumi-shell-tab-problems") < x(cx, "lumi-shell-tab-output"), "화면 차례도 바뀜");
    // 끝 칸에서 Alt+→ = 아무 일 없음, Alt+← = 되돌림(초점이 남아 있으므로)
    key(cx, "alt-right");
    assert!(layout(cx).ends_with("bottom=[problems,output*]"), "{}", layout(cx));
    key(cx, "alt-left");
    assert!(layout(cx).ends_with("bottom=[output*,problems]"), "{}", layout(cx));
    assert_eq!(focused_tool_tab(cx, &h).as_deref(), Some("output"));
    // 고르지 않은 탭(문제)도 옮길 수 있고, 골라지지는 않는다
    assert!(tab_to_tool_tab(cx, &h, "problems"));
    key(cx, "alt-left");
    assert!(layout(cx).ends_with("bottom=[problems,output*]"), "{}", layout(cx));
    assert_eq!(focused_tool_tab(cx, &h).as_deref(), Some("problems"));
    // 배치 잠금: 키가 붙지 않는다
    dispatch(cx, &h, "view.lock_layout");
    assert!(tab_to_tool_tab(cx, &h, "problems"), "잠가도 Tab 으로는 간다");
    key(cx, "alt-right");
    assert!(layout(cx).ends_with("bottom=[problems,output*]"), "잠금 중엔 그대로: {}", layout(cx));
    dispatch(cx, &h, "view.lock_layout");
    // 마우스 누르기는 탭에 초점을 두지 않는다(예전처럼 패널 쪽)
    let c = bounds(cx, &h, "lumi-shell-tab-output").center();
    VisualTestContext::from_window(h.window, cx).simulate_click(c, Modifiers::none());
    frame(cx, &h);
    assert_eq!(focused_tool_tab(cx, &h), None, "누르기로는 탭 문맥이 생기지 않는다");
}

/// 2026-10-30: 셸은 상태 표시줄에 언어·테마·버전·보유자를 그리지 않고, 언어는 제목 표시줄 단추(테마 단추 바로 왼쪽)다.
/// 언어 단추를 누르면 언어 목록 팝업이 열린다(고르기는 프로세스 전역 언어를 바꿔 다른 시험을 흔들므로 앱 UI 시험이 맡는다).
#[gpui::test]
fn language_button_sits_left_of_theme_button_and_status_bar_has_no_shell_chips(cx: &mut TestAppContext) {
    let h = start(cx);
    for sel in ["lumi-shell-status-language", "lumi-shell-status-theme", "lumi-shell-status-identity", "lumi-sb-chip-language", "lumi-sb-chip-theme"] {
        assert!(dyn_bounds(cx, &h, sel).is_none(), "상태 표시줄에 없어야 한다: {sel}");
    }
    assert!(cx.read(|cx| crate::statusbar::chips(cx).is_empty()), "셸이 등록한 칩 없음");
    let lang = bounds(cx, &h, "lumi-shell-language");
    let theme = bounds(cx, &h, "lumi-shell-theme");
    let search = bounds(cx, &h, "lumi-shell-palette");
    assert!(search.right() <= lang.origin.x && lang.right() <= theme.origin.x, "검색 | 언어 | 테마: {search:?} {lang:?} {theme:?}");
    assert!((lang.size.height - theme.size.height).abs() < px(0.5) && (lang.size.width - theme.size.width).abs() < px(0.5), "같은 크기");
    assert!((lang.center().y - theme.center().y).abs() < px(0.5), "같은 줄");
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_click(lang.center(), Modifiers::none());
    drop(vcx);
    frame(cx, &h);
    // 팝업 메뉴: 등록된 언어마다 항목 하나
    for l in lumi_i18n::global().locales() {
        assert!(dyn_bounds(cx, &h, &format!("lumi-shell-language-{l}")).is_some(), "언어 팝업 항목 {l}");
    }
}

// ───────────── 끌어서 순서 바꾸기(2026-10-27): 활동 바 단추·사용자 지정 대화상자·상태 표시줄 칩 ─────────────

/// 실제 마우스 사건으로 끈다: 누르기 → 임계값 넘게 이동 → 대상으로 이동. `drop` 이면 거기서 놓는다. 끌기가 시작됐는지 돌려준다.
fn reorder_drag(cx: &mut TestAppContext, h: &Harness, from: Point<Pixels>, to: Point<Pixels>, drop: bool) -> bool {
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(from, None, Modifiers::none());
    vcx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(from + point(px(3.), px(3.)), MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(from + point(px(12.), px(12.)), MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(to + point(px(0.5), px(0.5)), MouseButton::Left, Modifiers::none());
    let started = has(cx, h, "lumi-shell-reorder-ghost");
    if drop {
        VisualTestContext::from_window(h.window, cx).simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        frame(cx, h);
    }
    started
}

fn dyn_center(cx: &mut TestAppContext, h: &Harness, sel: &str) -> Point<Pixels> {
    dyn_bounds(cx, h, sel).unwrap_or_else(|| panic!("화면에 없음: {sel}")).center()
}

/// 활동 바: 빠른 동작·관리 단추를 같은 묶음 안에서 끌어 순서를 바꾼다(놓으면 `[activitybar] order` 저장).
/// 묶음 사이(빠른 동작 ↔ 관리)는 받지 않고, Esc 는 끌기만 취소하며, 배치를 잠그면 끌기가 붙지 않는다.
#[gpui::test]
fn activity_bar_buttons_reorder_by_dragging(cx: &mut TestAppContext) {
    let h = start_quick(cx);
    frame(cx, &h);
    let y = |cx: &mut TestAppContext, sel: &str| dyn_bounds(cx, &h, sel).unwrap().origin.y;
    assert!(y(cx, "lumi-activity-app.command_palette") < y(cx, "lumi-activity-app.quit"), "처음 순서");
    let (from, to) = (dyn_center(cx, &h, "lumi-activity-app.quit"), dyn_center(cx, &h, "lumi-activity-app.command_palette"));
    assert!(reorder_drag(cx, &h, from, to, false), "끌기 시작: 끄는 상자");
    assert!(activity_prefs(cx).is_default(), "놓기 전에는 그대로");
    // Esc = 끌기만 취소
    VisualTestContext::from_window(h.window, cx).simulate_keystrokes("escape");
    frame(cx, &h);
    assert!(!cx.read(|cx| cx.has_active_drag()) && !has(cx, &h, "lumi-shell-reorder-ghost"));
    VisualTestContext::from_window(h.window, cx).simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    frame(cx, &h);
    assert!(activity_prefs(cx).is_default(), "취소한 끌기는 저장하지 않는다");
    // 놓기
    let (from, to) = (dyn_center(cx, &h, "lumi-activity-app.quit"), dyn_center(cx, &h, "lumi-activity-app.command_palette"));
    assert!(reorder_drag(cx, &h, from, to, true));
    let p = activity_prefs(cx);
    assert!(p.order["app.quit"] < p.order["app.command_palette"], "순서가 저장된다: {:?}", p.order);
    assert!(p.added.is_empty());
    assert!(y(cx, "lumi-activity-app.quit") < y(cx, "lumi-activity-app.command_palette"));
    // 관리: 정보를 설정 앞으로
    let (from, to) = (dyn_center(cx, &h, "lumi-activity-app.about"), dyn_center(cx, &h, "lumi-activity-app.settings"));
    assert!(reorder_drag(cx, &h, from, to, true));
    let p = activity_prefs(cx);
    assert!(p.order["app.about"] < p.order["app.settings"], "{:?}", p.order);
    assert!(y(cx, "lumi-activity-app.about") < y(cx, "lumi-activity-app.settings"));
    // 묶음 사이: 관리 단추를 빠른 동작 단추에 놓아도 아무 일 없다
    let before = activity_prefs(cx);
    let (from, to) = (dyn_center(cx, &h, "lumi-activity-app.settings"), dyn_center(cx, &h, "lumi-activity-app.quit"));
    reorder_drag(cx, &h, from, to, true);
    assert_eq!(activity_prefs(cx), before, "묶음 사이 이동은 받지 않는다");
    // 잠금: 끌기가 붙지 않는다
    dispatch(cx, &h, "view.lock_layout");
    let (from, to) = (dyn_center(cx, &h, "lumi-activity-app.quit"), dyn_center(cx, &h, "lumi-activity-app.command_palette"));
    assert!(!reorder_drag(cx, &h, from, to, true), "잠금 중엔 끌기 없음");
    assert_eq!(activity_prefs(cx), before);
}

/// 활동 바 단추를 그냥 누르면(끌지 않으면) 끌기가 시작되지 않고 저장도 없다.
#[gpui::test]
fn plain_click_on_activity_button_does_not_drag(cx: &mut TestAppContext) {
    let h = start(cx);
    let at = bounds(cx, &h, "lumi-activity-app.about").center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    assert!(!cx.read(|cx| cx.has_active_drag()));
    VisualTestContext::from_window(h.window, cx).simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    frame(cx, &h);
    assert!(activity_prefs(cx).is_default());
}

/// 「도구 모음·단추」 쪽(활동 바 탭): 오른쪽 목록 줄을 끌어 순서를 바꾼다(놓으면 바로 저장, Esc 는 끌기만 취소).
#[gpui::test]
fn activity_page_rows_reorder_by_dragging(cx: &mut TestAppContext) {
    let h = start(cx);
    dispatch(cx, &h, "view.activity_bar_customize");
    let (from, to) = (dyn_center(cx, &h, "lumi-ab-editor-row-app.about"), dyn_center(cx, &h, "lumi-ab-editor-row-app.settings"));
    assert!(reorder_drag(cx, &h, from, to, false));
    VisualTestContext::from_window(h.window, cx).simulate_keystrokes("escape");
    frame(cx, &h);
    assert!(has(cx, &h, "lumi-ab-editor-list"), "Esc 는 끌기만 취소하고 대화상자는 닫지 않는다");
    assert!(!cx.read(|cx| cx.has_active_drag()));
    VisualTestContext::from_window(h.window, cx).simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    frame(cx, &h);
    assert!(activity_prefs(cx).is_default(), "취소한 끌기 = 변화 없음");
    let (from, to) = (dyn_center(cx, &h, "lumi-ab-editor-row-app.about"), dyn_center(cx, &h, "lumi-ab-editor-row-app.settings"));
    assert!(reorder_drag(cx, &h, from, to, true));
    let p = activity_prefs(cx);
    assert!(p.order["app.about"] < p.order["app.settings"], "놓으면 바로 저장: {:?}", p.order);
}

/// 「도구 모음·단추」 쪽(활동 바 탭): 묶음 사이(빠른 동작 → 관리 줄)는 받지 않는다.
#[gpui::test]
fn activity_page_drag_respects_groups(cx: &mut TestAppContext) {
    let h = start_quick(cx);
    dispatch(cx, &h, "view.activity_bar_customize");
    let (from, to) = (dyn_center(cx, &h, "lumi-ab-editor-row-app.quit"), dyn_center(cx, &h, "lumi-ab-editor-row-app.settings"));
    reorder_drag(cx, &h, from, to, true);
    assert!(activity_prefs(cx).is_default(), "묶음 사이 이동은 받지 않는다: {:?}", activity_prefs(cx));
}

/// 「도구 모음·단추」 쪽(상태 표시줄 탭): 같은 구역 안 줄을 끌어 바꾼다(Esc 취소, 놓으면 바로 저장).
#[gpui::test]
fn statusbar_page_rows_reorder_by_dragging(cx: &mut TestAppContext) {
    let h = start_with_chips(cx);
    dispatch(cx, &h, "view.statusbar_customize");
    let (from, to) = (dyn_center(cx, &h, "lumi-sb-row-beta"), dyn_center(cx, &h, "lumi-sb-row-alpha"));
    assert!(reorder_drag(cx, &h, from, to, false));
    VisualTestContext::from_window(h.window, cx).simulate_keystrokes("escape");
    frame(cx, &h);
    assert!(has(cx, &h, "lumi-sb-editor-list"), "대화상자는 열려 있다");
    VisualTestContext::from_window(h.window, cx).simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    frame(cx, &h);
    assert!(cx.read(|cx| crate::shell_prefs(cx).statusbar.is_default()), "취소한 끌기는 저장하지 않는다");
    let (from, to) = (dyn_center(cx, &h, "lumi-sb-row-beta"), dyn_center(cx, &h, "lumi-sb-row-alpha"));
    assert!(reorder_drag(cx, &h, from, to, true));
    assert_eq!(cx.read(|cx| crate::shell_prefs(cx).statusbar.order.clone()), ["beta", "alpha"]);
}

/// 상태 표시줄 칩을 직접 끌어 같은 구역 안에서 자리를 바꾼다. 그냥 누르면 끌기가 아니다. 구역 밖에 놓으면 무시, 잠그면 끌기 없음.
#[gpui::test]
fn statusbar_chips_reorder_by_dragging(cx: &mut TestAppContext) {
    let h = start_with_chips(cx);
    let x = |cx: &mut TestAppContext, sel: &str| dyn_bounds(cx, &h, sel).unwrap_or_else(|| panic!("없음: {sel}")).origin.x;
    assert!(x(cx, "lumi-sb-chip-alpha") < x(cx, "lumi-sb-chip-beta"));
    // 그냥 누르기 = 끌기 아님
    let at = dyn_center(cx, &h, "lumi-sb-chip-beta");
    VisualTestContext::from_window(h.window, cx).simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    assert!(!cx.read(|cx| cx.has_active_drag()));
    VisualTestContext::from_window(h.window, cx).simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    frame(cx, &h);
    assert!(cx.read(|cx| crate::shell_prefs(cx).statusbar.is_default()));
    // Esc 취소
    let (from, to) = (dyn_center(cx, &h, "lumi-sb-chip-alpha"), dyn_center(cx, &h, "lumi-sb-chip-beta"));
    assert!(reorder_drag(cx, &h, from, to, false));
    VisualTestContext::from_window(h.window, cx).simulate_keystrokes("escape");
    frame(cx, &h);
    VisualTestContext::from_window(h.window, cx).simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    frame(cx, &h);
    assert!(cx.read(|cx| crate::shell_prefs(cx).statusbar.is_default()), "취소한 끌기는 저장하지 않는다");
    // 구역 밖(상태 표시줄 왼쪽 빈 곳)에 놓으면 무시
    let bar = bounds(cx, &h, "lumi-shell-status");
    let outside = point(bar.origin.x + bar.size.width / 4., bar.center().y);
    let from = dyn_center(cx, &h, "lumi-sb-chip-alpha");
    reorder_drag(cx, &h, from, outside, true);
    assert!(cx.read(|cx| crate::shell_prefs(cx).statusbar.is_default()), "구역 밖에 놓으면 무시");
    // 놓기: alpha 를 beta 자리로 -> beta, alpha
    let (from, to) = (dyn_center(cx, &h, "lumi-sb-chip-alpha"), dyn_center(cx, &h, "lumi-sb-chip-beta"));
    assert!(reorder_drag(cx, &h, from, to, true));
    assert_eq!(cx.read(|cx| crate::shell_prefs(cx).statusbar.order.clone()), ["beta", "alpha"]);
    assert!(x(cx, "lumi-sb-chip-beta") < x(cx, "lumi-sb-chip-alpha"));
    // 잠금: 끌기 없음
    dispatch(cx, &h, "view.lock_layout");
    let (from, to) = (dyn_center(cx, &h, "probe-chip-beta"), dyn_center(cx, &h, "probe-chip-alpha"));
    assert!(!reorder_drag(cx, &h, from, to, true), "잠금 중엔 칩이 끌리지 않는다");
}

/// G5: 탭 줄이 아이콘만으로도 모자라면 탭을 감추지 않고 가로로 스크롤하고, 탭을 끄는 동안 포인터를 탭 줄 오른쪽 가장자리에 두면
/// 자동으로 스크롤한다(놓거나 Esc 로 끌기를 끝내면 멈춘다).
#[gpui::test]
fn narrow_tab_strip_scrolls_and_auto_scrolls_while_dragging(cx: &mut TestAppContext) {
    let h = start(cx);
    dispatch(cx, &h, "view.toggle_ai");
    // 넓을 때 둘째 탭을 고른 뒤 좁히면(폭이 바뀌어도) 고른 탭이 줄 안에 온전히 보이게 스크롤한다
    let sql = bounds(cx, &h, "lumi-shell-tab-sqlref").center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_click(sql, Modifiers::none());
    drop(vcx);
    frame(cx, &h);
    cx.update(|cx| crate::set_tool_window_size(cx, crate::ToolSide::Right, 190.0));
    frame(cx, &h);
    let header = bounds(cx, &h, "lumi-shell-tool-header-right");
    let sel = bounds(cx, &h, "lumi-shell-tab-sqlref");
    assert!(sel.right() <= header.right(), "고른 탭은 줄 안에 온전히 보인다: {sel:?} / {header:?}");
    // 첫 탭으로 돌리고(넓힌 채) 다시 좁혀 시작한다
    cx.update(|cx| crate::set_tool_window_size(cx, crate::ToolSide::Right, 400.0));
    frame(cx, &h);
    let ai = bounds(cx, &h, "lumi-shell-tab-ai").center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_click(ai, Modifiers::none());
    drop(vcx);
    frame(cx, &h);
    cx.update(|cx| crate::set_tool_window_size(cx, crate::ToolSide::Right, 120.0));
    frame(cx, &h);
    // 감추지 않는다: 둘 다 그려진다
    assert!(has(cx, &h, "lumi-shell-tab-ai") && has(cx, &h, "lumi-shell-tab-sqlref"), "넘쳐도 탭은 모두 그려진다");
    let header = bounds(cx, &h, "lumi-shell-tool-header-right");
    let x_of = |cx: &mut TestAppContext, h: &Harness| bounds(cx, h, "lumi-shell-tab-sqlref").origin.x;
    assert!(x_of(cx, &h) + bounds(cx, &h, "lumi-shell-tab-sqlref").size.width > header.right(), "둘째 탭이 줄 밖으로 넘친다");
    let start_x = x_of(cx, &h);
    // 아래 [출력] 탭을 잡아 오른쪽 탭 줄 오른쪽 가장자리 띠에 둔다
    let from = bounds(cx, &h, "lumi-shell-tab-output").center();
    let edge = point(header.right() - px(40.), header.center().y);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(from + point(px(12.), px(8.)), MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(edge, MouseButton::Left, Modifiers::none());
    drop(vcx);
    let mut moved = false;
    for _ in 0..60 {
        cx.executor().advance_clock(std::time::Duration::from_millis(20));
        cx.run_until_parked();
        if x_of(cx, &h) < start_x - px(10.) {
            moved = true;
            break;
        }
    }
    assert!(moved, "끄는 동안 가장자리에서 자동 스크롤");
    // Esc 로 끌기를 끝내면 멈춘다
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_keystrokes("escape");
    drop(vcx);
    frame(cx, &h);
    assert!(!cx.read(|cx| cx.has_active_drag()));
    cx.executor().advance_clock(std::time::Duration::from_millis(100));
    cx.run_until_parked();
    let stopped = x_of(cx, &h);
    for _ in 0..5 {
        cx.executor().advance_clock(std::time::Duration::from_millis(50));
        cx.run_until_parked();
    }
    assert_eq!(x_of(cx, &h), stopped, "끝낸 뒤에는 더 스크롤하지 않는다");
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_up(edge, MouseButton::Left, Modifiers::none());
    drop(vcx);
    frame(cx, &h);
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right=[ai*,sqlref] bottom=[output*,problems]", "취소한 끌기는 아무것도 옮기지 않는다");
}

/// G5 후속: 넘친 탭 줄에서 패널을 끄는 포인터가 줄 가장자리에 잘린 탭 위에 오면 그 탭을 곧바로(자동 스크롤 시계 없이) 온전히
/// 드러낸다 — 놓을 자리 표식(탭 왼쪽 2px)이 보이게. 실제 마우스 사건으로 끈다.
#[gpui::test]
fn dragging_over_a_clipped_tab_reveals_it(cx: &mut TestAppContext) {
    let h = start(cx);
    dispatch(cx, &h, "view.toggle_ai");
    // 둘째 탭을 고른 채 좁히면 고른 탭이 오른쪽에 온전히 보이고 첫 탭은 왼쪽에서 잘린다
    let sql = bounds(cx, &h, "lumi-shell-tab-sqlref").center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_click(sql, Modifiers::none());
    drop(vcx);
    frame(cx, &h);
    cx.update(|cx| crate::set_tool_window_size(cx, crate::ToolSide::Right, 200.0));
    frame(cx, &h);
    let header = bounds(cx, &h, "lumi-shell-tool-header-right");
    let ai = bounds(cx, &h, "lumi-shell-tab-ai");
    assert!(ai.left() < header.left(), "첫 탭이 왼쪽에서 잘린다: {ai:?} / {header:?}");
    assert!(ai.right() > header.left() + px(12.), "잘린 탭의 일부는 보인다: {ai:?} / {header:?}");
    // 아래 [출력] 탭을 잡아 잘린 [AI] 탭의 보이는 부분 위로 옮긴다(시계를 돌리지 않으므로 가장자리 자동 스크롤은 아니다)
    let from = bounds(cx, &h, "lumi-shell-tab-output").center();
    let over = point(header.left() + px(8.), ai.center().y);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(from + point(px(12.), px(8.)), MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(over, MouseButton::Left, Modifiers::none());
    // 첫 이동에서 줄 테두리를 재고, 다음 이동에서 드러낸다
    vcx.simulate_mouse_move(over + point(px(1.), px(0.)), MouseButton::Left, Modifiers::none());
    drop(vcx);
    cx.run_until_parked();
    assert!(cx.read(|cx| cx.has_active_drag()), "아직 끄는 중");
    let shown = bounds(cx, &h, "lumi-shell-tab-ai");
    assert!(shown.left() >= header.left(), "잘린 탭이 온전히 드러난다(왼쪽 표식 자리): {ai:?} → {shown:?} / {header:?}");
    assert!(shown.left() > ai.left(), "줄이 오른쪽으로 스크롤됐다: {ai:?} → {shown:?}");
    // 이미 온전히 보이는 탭 위에서는 더 움직이지 않는다
    let still = point(shown.left() + px(10.), shown.center().y);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(still, MouseButton::Left, Modifiers::none());
    drop(vcx);
    cx.run_until_parked();
    assert_eq!(bounds(cx, &h, "lumi-shell-tab-ai").origin.x, shown.origin.x, "보이는 탭은 그대로");
    // Esc 로 끝내면 아무것도 옮기지 않는다
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_keystrokes("escape");
    vcx.simulate_mouse_up(still, MouseButton::Left, Modifiers::none());
    drop(vcx);
    frame(cx, &h);
    assert_eq!(layout(cx), "left=[explorer] center=[documents] right=[ai,sqlref*] bottom=[output*,problems]");
}

/// 상태 표시줄은 기본 보임(2026-11-02 안 A 되돌림, docs/24). 끄면 줄이 없고 작업 영역이 창 맨 아래까지(아래 선 없음).
/// `view.statusbar`로 켜면 작업 영역이 `status_h`만큼 줄고 설정에 남는다, 다시 끄면 사라진다.
#[gpui::test]
fn statusbar_is_hidden_by_default_and_toggles(cx: &mut TestAppContext) {
    let h = start_with_chips(cx);
    assert!(crate::layout::LayoutPrefs::default().statusbar, "기본 = 보임");
    // 숨긴 모양을 보려고 끈다
    cx.update(|cx| crate::update_shell_prefs(cx, |p| p.layout.statusbar = false));
    frame(cx, &h);
    assert!(!has(cx, &h, "lumi-shell-status"));
    let window_h = cx.update_window(h.window, |_, w, _| w.viewport_size().height).unwrap();
    let area = bounds(cx, &h, "lumi-shell-work-area");
    assert!((area.bottom() - window_h).abs() < px(0.5), "작업 영역이 창 맨 아래까지: {area:?} / {window_h:?}");
    dispatch(cx, &h, "view.statusbar");
    assert!(cx.read(|cx| crate::shell_prefs(cx).layout.statusbar));
    let bar = bounds(cx, &h, "lumi-shell-status");
    let area2 = bounds(cx, &h, "lumi-shell-work-area");
    let status_h = cx.read(|cx| crate::chrome::Bar::Status.height(cx));
    assert!((bar.size.height - status_h).abs() < px(0.5));
    assert!((area.size.height - area2.size.height - status_h).abs() < px(0.5), "{area:?} → {area2:?}");
    dispatch(cx, &h, "view.statusbar");
    assert!(!has(cx, &h, "lumi-shell-status"));
    assert!(!cx.read(|cx| crate::shell_prefs(cx).layout.statusbar));
}
