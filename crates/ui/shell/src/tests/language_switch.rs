//! 제목 표시줄 언어 버튼 스위치(`ShellConfig::language_switch`): 기본(참)이면 보이고, 거짓이면 그리지 않는다(테마 버튼은 그대로).
//! 언어 명령 자체와 `[appearance] language` 읽기는 바꾸지 않는다.

use gpui::{AnyWindowHandle, TestAppContext, VisualTestContext, px, size};
use gpui_kit::{AppContext as _, Context, IntoElement, Render, Styled as _, Window, div};
use serde::{Deserialize, Serialize};

use crate::prefs::{HasShellPrefs, ShellPrefs};
use crate::{ActionRegistry, ShellConfig, WorkbenchParts};

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
struct LsPrefs {
    #[serde(flatten)]
    shell: ShellPrefs,
}

impl lumi_settings::Settings for LsPrefs {
    const APP_ID: &'static str = "lumi-shell-language-switch-test";
    const SCHEMA_VERSION: u32 = 1;
}

impl HasShellPrefs for LsPrefs {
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

struct TempDir(std::path::PathBuf);

impl TempDir {
    fn new() -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!("lumi-shell-ls-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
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
    _dir: TempDir,
}

fn start(cx: &mut TestAppContext, language_switch: bool) -> Harness {
    let dir = TempDir::new();
    let (store, _) = lumi_settings::SettingsStore::<LsPrefs>::open_at(&dir.0);
    let window = cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
        let mut reg = ActionRegistry::new();
        crate::register_standard(&mut reg).unwrap();
        let mut config = ShellConfig::new("LsTest", "0.0.0");
        config.language_switch = language_switch;
        crate::init(cx, config, reg, Box::new(store)).unwrap();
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
    let h = Harness { window, _dir: dir };
    frame(cx, &h);
    h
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

fn has(cx: &mut TestAppContext, h: &Harness, sel: &'static str) -> bool {
    frame(cx, h);
    VisualTestContext::from_window(h.window, cx).debug_bounds(sel).is_some()
}

#[gpui::test]
fn language_button_is_shown_by_default(cx: &mut TestAppContext) {
    assert!(ShellConfig::default().language_switch, "기본은 켬(SQLStudio·eGovStudio 그대로)");
    let h = start(cx, true);
    assert!(cx.read(crate::language_switch));
    assert!(has(cx, &h, "lumi-shell-theme"), "제목 표시줄이 그려졌다");
    assert!(has(cx, &h, "lumi-shell-language"), "언어 버튼");
}

#[gpui::test]
fn language_button_is_hidden_when_switching_is_off(cx: &mut TestAppContext) {
    let h = start(cx, false);
    assert!(!cx.read(crate::language_switch));
    assert!(has(cx, &h, "lumi-shell-theme"), "테마 버튼은 그대로");
    assert!(!has(cx, &h, "lumi-shell-language"), "언어 버튼이 없다");
}
