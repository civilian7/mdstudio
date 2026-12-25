//! 공용 설정 대화상자 틀 시험: 크기 고정(범주를 바꿔도 같다)·세로 스크롤만·가로 넘침 없음·↑/↓·범주 기억·F1 문맥.

use gpui::{AnyWindowHandle, Bounds, Pixels, TestAppContext, VisualTestContext, px, size};
use gpui_kit::{AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, Window, div};
use serde::{Deserialize, Serialize};

// `use super::*`는 gpui 의 `test` 매크로까지 가져와 `#[test]`가 그것으로 풀린다
use super::{Category, FRAME_H, FRAME_MIN_H, NAV_CONTEXT, NAV_W, SettingsFrame, WIDTH, form_dialog, horizontal_overflow, nav_width, remembered};
use crate::dialog_kit::{self, DialogWidth};
use gpui_kit::component::v_flex;
use lumi_theme::layout;
use crate::prefs::{HasShellPrefs, ShellPrefs};
use crate::{ActionRegistry, ShellConfig, WorkbenchParts};

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
struct SdPrefs {
    #[serde(flatten)]
    shell: ShellPrefs,
}

impl lumi_settings::Settings for SdPrefs {
    const APP_ID: &'static str = "lumi-shell-settings-dialog-test";
    const SCHEMA_VERSION: u32 = 1;
}

impl HasShellPrefs for SdPrefs {
    fn shell(&self) -> &ShellPrefs {
        &self.shell
    }
    fn shell_mut(&mut self) -> &mut ShellPrefs {
        &mut self.shell
    }
}

struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

const KEY: &str = "settings-test";
const PAGES: [&str; 4] = ["short", "tall", "prose", "wide"];

/// 시험용 설정 화면: 짧은 쪽 · 긴 쪽(세로 스크롤) · 긴 글(줄바꿈, 오류 줄) · 일부러 넓은 쪽(가로 넘침 판정 확인).
struct Demo {
    frame: SettingsFrame,
    page: usize,
}

impl Render for Demo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cats: Vec<Category> = PAGES.iter().map(|p| Category::new(*p, format!("page {p}"))).collect();
        let body = match self.page {
            0 => v_flex().child("one").child("two"),
            1 => v_flex().children((0..80).map(|i| div().w_full().h(layout::control_row_h(cx)).child(format!("row {i}")))),
            2 => v_flex().child(div().w_full().child("a long description that must wrap ".repeat(80))),
            _ => v_flex().child(div().w(nav_width(cx) * 20.).h(layout::control_row_h(cx)).bg(gpui::red())),
        };
        let weak = cx.weak_entity();
        let errors = if self.page == 2 { vec![dialog_kit::error_text("bad value", cx).into_any_element()] } else { Vec::new() };
        let frame = self.frame.render(
            &cats,
            self.page,
            move |i, _, cx| {
                let _ = weak.update(cx, |d, cx| {
                    d.page = i;
                    cx.notify();
                });
            },
            body,
            errors,
            window,
            cx,
        );
        v_flex().child(frame).child(dialog_kit::button_row(cx).cancel(dialog_kit::close_button("sd-close")))
    }
}

struct TempDir(std::path::PathBuf);

impl TempDir {
    fn new() -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!("lumi-shell-sd-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Harness {
    window: AnyWindowHandle,
    demo: Entity<Demo>,
    _dir: TempDir,
}

fn frame(cx: &mut TestAppContext, h: &Harness) {
    for _ in 0..3 {
        cx.update_window(h.window, |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
}

fn bounds(cx: &mut TestAppContext, h: &Harness, sel: &'static str) -> Bounds<Pixels> {
    frame(cx, h);
    VisualTestContext::from_window(h.window, cx).debug_bounds(sel).unwrap_or_else(|| panic!("not on screen: {sel}"))
}

fn start(cx: &mut TestAppContext) -> Harness {
    let dir = TempDir::new();
    let (store, _) = lumi_settings::SettingsStore::<SdPrefs>::open_at(&dir.0);
    let window = cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
        let mut reg = ActionRegistry::new();
        crate::register_standard(&mut reg).unwrap();
        crate::init(cx, ShellConfig::new("SdTest", "0.0.0"), reg, Box::new(store)).unwrap();
        crate::open_main_window(cx, |_, cx| WorkbenchParts {
            center: cx.new(|_| Blank).into(),
            left: None,
            right: None,
            bottom: None,
            status: None,
            title_status: None,
            toolbar_widgets: Vec::new(),
        })
        .unwrap()
    });
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(1280.), px(900.)));
    let demo = cx
        .update_window(window, |_, window, cx| {
            let demo = cx.new(|cx| Demo { frame: SettingsFrame::new(KEY, cx), page: 0 });
            let focus = demo.read(cx).frame.nav_focus();
            let d = demo.clone();
            form_dialog("HelpSettings", || "Settings".into()).initial_focus(focus).open(window, cx, move |dlg, _, _| dlg.child(d.clone()));
            demo
        })
        .unwrap();
    let h = Harness { window, demo, _dir: dir };
    frame(cx, &h);
    h
}

fn press(cx: &mut TestAppContext, h: &Harness, keys: &str) {
    VisualTestContext::from_window(h.window, cx).simulate_keystrokes(keys);
    frame(cx, h);
}

fn page(cx: &mut TestAppContext, h: &Harness) -> usize {
    cx.read(|cx| h.demo.read(cx).page)
}

/// 오른쪽 패널 안에서 패널 오른쪽 끝을 넘은 사각형 수.
fn overflow(cx: &mut TestAppContext, h: &Harness) -> usize {
    frame(cx, h);
    let body = cx.read(|cx| h.demo.read(cx).frame.body_bounds()).expect("panel bounds");
    cx.update_window(h.window, |_, window, _| {
        let quads: Vec<_> = window.rendered_quads().into_iter().map(|q| (q.bounds, q.content_mask.bounds)).collect();
        horizontal_overflow(body, window.scale_factor(), quads).len()
    })
    .unwrap()
}

/// 범주를 바꿔도(오류 줄이 생겨도) 대화상자 크기가 같다. 긴 쪽은 세로로만 스크롤되고 가로 넘침이 없다.
#[gpui::test]
fn size_is_fixed_and_panel_scrolls_only_vertically(cx: &mut TestAppContext) {
    let h = start(cx);
    let stack = cx.update_window(h.window, |_, window, _| format!("{:?}", window.context_stack())).unwrap();
    assert!(stack.contains("HelpSettings") && stack.contains(NAV_CONTEXT), "first focus = category list, F1 context: {stack}");
    let d0 = bounds(cx, &h, "dialog-0");
    let f0 = bounds(cx, &h, "lumi-settings-frame");
    let want_w = cx.update(|cx| WIDTH.px(cx));
    assert!((d0.size.width - want_w).abs() < px(0.5), "fixed width {:?} vs {want_w:?}", d0.size.width);
    assert_eq!(overflow(cx, &h), 0, "short page");
    for want in 1..=2 {
        press(cx, &h, "down");
        assert_eq!(page(cx, &h), want, "down = next category");
        assert_eq!(bounds(cx, &h, "dialog-0").size, d0.size, "category {want}: same dialog size");
        assert_eq!(bounds(cx, &h, "lumi-settings-frame").size, f0.size, "category {want}: same frame size");
        assert_eq!(overflow(cx, &h), 0, "category {want}: no horizontal overflow");
        let max = cx.read(|cx| h.demo.read(cx).frame.body_scroll().max_offset());
        assert_eq!(max.x, px(0.), "no horizontal scroll");
        if want == 1 {
            assert!(max.y > px(100.), "tall page scrolls vertically: {max:?}");
        }
    }
    assert_eq!(cx.read(|cx| remembered(KEY, cx)).as_deref(), Some("prose"), "last category remembered");
    press(cx, &h, "up");
    assert_eq!(page(cx, &h), 1);
    press(cx, &h, "end");
    assert_eq!(page(cx, &h), 3);
    assert_eq!(bounds(cx, &h, "dialog-0").size, d0.size);
    assert!(overflow(cx, &h) > 0, "the detector catches a deliberately wide page");
    press(cx, &h, "home");
    assert_eq!(page(cx, &h), 0);
    // 누르기로도 고른다
    let at = bounds(cx, &h, "lumi-settings-cat-tall").center();
    VisualTestContext::from_window(h.window, cx).simulate_click(at, gpui::Modifiers::none());
    frame(cx, &h);
    assert_eq!(page(cx, &h), 1);
    press(cx, &h, "escape");
    let open = cx.update_window(h.window, |_, window, cx| gpui_kit::component::WindowExt::has_active_dialog(window, cx)).unwrap();
    assert!(!open, "Esc closes");
}

#[core::prelude::v1::test]
fn frame_size_constants() {
    assert_eq!(WIDTH, DialogWidth::L);
    assert!(FRAME_MIN_H < FRAME_H && NAV_W < WIDTH.base() / 3.);
}

// ─────────────────── 저장·취소 방식(트랜잭션) ───────────────────

fn config_text(h: &Harness) -> String {
    std::fs::read_to_string(h._dir.0.join("config.toml")).unwrap_or_default()
}

fn ui_size(cx: &mut TestAppContext) -> f32 {
    cx.update(|cx| crate::shell_prefs(cx).appearance.ui_font_size)
}

/// 열려 있는 동안 값은 메모리에서 바뀌지만 파일은 쓰지 않는다. [취소] = 사본으로 되돌리고 파일은 그대로.
#[gpui::test]
fn txn_cancel_restores_and_never_writes(cx: &mut TestAppContext) {
    let h = start(cx);
    let before = config_text(&h);
    let orig = ui_size(cx);
    let changed = if orig > 20. { 14. } else { 21. };
    cx.update(|cx| {
        assert!(crate::begin_prefs_txn(cx), "처음 연다");
        assert!(!crate::begin_prefs_txn(cx), "이미 열려 있으면 다시 열지 않는다");
        crate::update_shell_prefs(cx, |p| p.appearance.ui_font_size = changed);
    });
    cx.executor().advance_clock(std::time::Duration::from_secs(3));
    cx.run_until_parked();
    assert_eq!(ui_size(cx), changed, "메모리 값은 바로 바뀐다(미리 보기)");
    assert_eq!(config_text(&h), before, "트랜잭션 중에는 저장하지 않는다");
    assert!(cx.update(crate::rollback_prefs_txn), "바뀐 값이 있었다");
    assert_eq!(ui_size(cx), orig, "사본으로 되돌아온다");
    cx.executor().advance_clock(std::time::Duration::from_secs(3));
    cx.run_until_parked();
    assert_eq!(config_text(&h), before, "되돌린 뒤에도 파일은 그대로");
    assert!(!cx.update(|cx| crate::prefs_txn_open(cx)));
    assert!(!cx.update(crate::rollback_prefs_txn), "닫힌 뒤에는 할 일이 없다");
}

/// [저장] = 미뤄 둔 저장을 건다.
#[gpui::test]
fn txn_commit_writes_the_file(cx: &mut TestAppContext) {
    let h = start(cx);
    let orig = ui_size(cx);
    let changed = if orig > 20. { 14. } else { 21. };
    cx.update(|cx| {
        crate::begin_prefs_txn(cx);
        crate::update_shell_prefs(cx, |p| p.appearance.ui_font_size = changed);
        crate::commit_prefs_txn(cx);
    });
    // 저장은 디바운스 없이 바로 쓴다
    assert!(config_text(&h).contains(&format!("ui_font_size = {changed:.1}")), "{}", config_text(&h));
    assert_eq!(ui_size(cx), changed);
}

/// 종료할 때(`flush_prefs`) 트랜잭션이 열려 있으면 그 변경은 파일에 남기지 않는다.
#[gpui::test]
fn txn_open_at_quit_is_discarded(cx: &mut TestAppContext) {
    let h = start(cx);
    let orig = ui_size(cx);
    let changed = if orig > 20. { 14. } else { 21. };
    cx.update(|cx| {
        crate::begin_prefs_txn(cx);
        crate::update_shell_prefs(cx, |p| p.appearance.ui_font_size = changed);
        crate::flush_prefs(cx);
    });
    assert_eq!(ui_size(cx), orig, "종료 저장 전에 되돌린다");
    assert!(!config_text(&h).contains(&format!("ui_font_size = {changed:.1}")), "{}", config_text(&h));
    assert!(!cx.update(|cx| crate::prefs_txn_open(cx)));
}

/// 맨 위 구역 제목에는 위 선이 없고, 둘째부터는 있다.
#[gpui::test]
fn first_section_has_no_top_line(cx: &mut TestAppContext) {
    let _h = start(cx);
    cx.update(|cx| {
        let mut first = dialog_kit::section_first("title", cx);
        let mut next = dialog_kit::section("title", cx);
        assert!(first.style().border_widths.top.is_none(), "첫 구역은 선 없음");
        assert!(next.style().border_widths.top.is_some(), "둘째 구역부터 선");
    });
}
