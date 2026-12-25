use serde::{Deserialize, Serialize};

use crate::actions::{OpenCommandPalette, ToggleLeftToolWindow, register_standard};
use crate::palette::rank;
use crate::prefs::{self, AppearancePrefs, HasShellPrefs, ShellPrefs};
use crate::registry::{ActionRegistry, ActionSpec};

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
struct AppPrefs {
    #[serde(flatten)]
    shell: ShellPrefs,
    editor: EditorPrefs,
}

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
struct EditorPrefs {
    font_size: u32,
}

impl lumi_settings::Settings for AppPrefs {
    const APP_ID: &'static str = "lumi-shell-test";
    const SCHEMA_VERSION: u32 = 1;
}

impl HasShellPrefs for AppPrefs {
    fn shell(&self) -> &ShellPrefs {
        &self.shell
    }
    fn shell_mut(&mut self) -> &mut ShellPrefs {
        &mut self.shell
    }
}

/// 앱 설정에 `#[serde(flatten)]`으로 넣은 셸 설정이 config.toml의 최상위 절로 저장되고 다시 읽힌다.
#[test]
fn shell_prefs_flatten_into_top_level_sections() {
    let dir = std::env::temp_dir().join(format!("lumi-shell-prefs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    {
        let (mut store, report) = lumi_settings::SettingsStore::<AppPrefs>::open_at(&dir);
        assert!(!report.has_problems(), "{report:?}");
        store.update(|p| {
            p.shell.appearance.theme = "light".into();
            p.shell.appearance.language = "en".into();
            p.shell.layout.left.size = 333.0;
            p.shell.layout.right.visible = true;
            p.shell.window.width = 1280.0;
            p.editor.font_size = 15;
            p.shell.statusbar.set_shown("eol", false);
        });
        store.flush().unwrap();
    }
    let text = std::fs::read_to_string(dir.join("config.toml")).unwrap();
    for section in ["[window]", "[appearance]", "[layout.left]", "[editor]", "[statusbar]"] {
        assert!(text.contains(section), "{section} 절이 없다:\n{text}");
    }
    let (store, report) = lumi_settings::SettingsStore::<AppPrefs>::open_at(&dir);
    assert!(!report.has_problems(), "{report:?}");
    let p = store.get();
    assert_eq!(p.shell.appearance.theme, "light");
    assert_eq!(p.shell.appearance.theme_mode(), lumi_theme::Mode::Light);
    assert_eq!(p.shell.layout.left.size, 333.0);
    assert!(p.shell.layout.right.visible);
    assert_eq!(p.shell.window.width, 1280.0);
    assert_eq!(p.editor.font_size, 15);
    assert_eq!(p.shell.statusbar.hidden, vec!["eol"], "[statusbar] hidden 왕복");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 잘못된 값이 든 절은 그 절만 기본값으로 돌아간다.
#[test]
fn broken_section_resets_only_itself() {
    let doc: toml_edit::DocumentMut =
        "schema_version = 1\n[appearance]\ntheme = 3\n[layout.left]\nsize = 400.0\n"
            .parse()
            .unwrap();
    let (p, errors) = lumi_settings::document::deserialize_sections::<AppPrefs>(&doc);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(p.shell.appearance.theme, "dark");
    assert_eq!(p.shell.layout.left.size, 400.0);
}

fn palette_registry() -> ActionRegistry {
    let mut reg = ActionRegistry::new();
    register_standard(&mut reg).unwrap();
    reg.register(ActionSpec::new("view.toggle_explorer", ToggleLeftToolWindow).hidden_in_palette())
        .unwrap();
    reg
}

fn i18n(locale: &str) -> lumi_i18n::I18n {
    let i18n = lumi_i18n::I18n::with_shared(locale);
    for (l, name, text) in crate::SHELL_CATALOGS {
        i18n.add_ftl(l, name, text).unwrap();
    }
    i18n
}

#[test]
fn palette_ranks_by_localized_title_and_id() {
    let reg = palette_registry();
    let ko = i18n("ko");

    // 빈 질의: 팔레트에 보이는 명령 모두, 등록 순서. 숨긴 명령은 빠진다.
    let all = rank(&reg, &ko, "");
    assert_eq!(
        all.len(),
        reg.specs().iter().filter(|s| s.in_palette()).count()
    );
    assert!(all.iter().all(|m| m.id.as_ref() != "view.toggle_explorer"));

    // 한국어 제목으로 찾기
    let hits = rank(&reg, &ko, "팔레트");
    assert_eq!(hits[0].id.as_ref(), "app.command_palette");
    assert_eq!(hits[0].title, "명령 팔레트...");

    // 퍼지: 띄엄띄엄 친 글자
    assert_eq!(rank(&reg, &ko, "테전")[0].id.as_ref(), "app.toggle_theme");

    // ID로 찾기(영어 낱말)
    assert_eq!(rank(&reg, &ko, "quit")[0].id.as_ref(), "app.quit");
    assert!(rank(&reg, &ko, "zzzz").is_empty());

    // 영어 화면
    let en = i18n("en");
    let hits = rank(&reg, &en, "palette");
    assert_eq!(hits[0].title, "Command Palette...");

    // 동적 제목(사용자가 이름을 붙이는 슬롯): 제목을 바꾸고, `Some(None)`이면 뺀다
    let dynamic = |spec: &crate::registry::ActionSpec| match spec.id().as_ref() {
        "app.quit" => Some(Some("AI 함수: 감사 열 추가".to_string())),
        "app.toggle_theme" => Some(None),
        _ => None,
    };
    let hits = crate::palette::rank_with(&reg, &ko, "감사 열", &dynamic);
    assert_eq!((hits[0].id.as_ref(), hits[0].title.as_str()), ("app.quit", "AI 함수: 감사 열 추가"));
    let all = crate::palette::rank_with(&reg, &ko, "", &dynamic);
    assert!(all.iter().all(|m| m.id.as_ref() != "app.toggle_theme"), "빈 슬롯은 팔레트에서 빠진다");
}

#[test]
fn standard_registry_has_palette_shortcuts_and_complete_catalogs() {
    let reg = palette_registry();
    let palette: Vec<_> = reg
        .key_bindings()
        .into_iter()
        .filter(|b| b.action().partial_eq(&OpenCommandPalette))
        .collect();
    assert_eq!(palette.len(), 2, "Ctrl+K, Ctrl+Shift+P");
    // 표시 키캡(나중에 등록한 바인딩) = Ctrl+K(macOS Cmd+K)
    assert_eq!(palette.last().map(|b| b.keystrokes().iter().map(|k| k.unparse()).collect::<Vec<_>>().join(" ")).as_deref(), Some(if cfg!(target_os = "macos") { "cmd-k" } else { "ctrl-k" }));

    // 모든 표준 명령·메뉴에 ko/en 문구가 있다.
    let i18n = i18n("ko");
    for spec in reg.specs().iter().filter(|s| s.id().starts_with("app.")) {
        assert!(i18n.has(&spec.title_key()), "{}", spec.title_key());
    }
    let reports = i18n.coverage_all("en");
    assert!(reports.iter().all(|r| r.is_complete()), "{reports:?}");
}

/// 글꼴 확대·축소: 1px씩, 범위 안으로, 0이면 기본값. 잘못된 저장 값은 기본값으로 읽는다.
#[test]
fn zoom_changes_font_sizes_within_range() {
    let mut a = AppearancePrefs::default();
    let (ui, editor) = a.font_sizes();
    a.zoom(1.0);
    assert_eq!(a.font_sizes(), (ui + 1.0, editor + 1.0));
    for _ in 0..100 {
        a.zoom(-1.0);
    }
    assert_eq!(a.font_sizes(), (prefs::FONT_SIZE_MIN, prefs::FONT_SIZE_MIN));
    a.zoom(0.0);
    assert_eq!(a.font_sizes(), (ui, editor));
    a.ui_font_size = f32::NAN;
    a.editor_font_size = 99.0;
    assert_eq!(a.font_sizes(), (ui, editor));
}

/// 문서 확대(편집기 글꼴만 — MDStudio): 범위는 VS Code(23~516%), 한 번에 10%(10의 배수에 붙음), UI 글꼴은 그대로.
#[test]
fn doc_zoom_uses_vscode_range_and_ten_percent_steps() {
    let mut a = AppearancePrefs::default();
    let ui = a.ui_font_size;
    assert_eq!(a.zoom_percent_range_scoped(true), (23, 516));
    assert_eq!(a.zoom_percent_scoped(true), 100);
    a.zoom_scoped(1.0, true);
    assert_eq!(a.zoom_percent_scoped(true), 110);
    a.zoom_scoped(-1.0, true);
    a.zoom_scoped(-1.0, true);
    assert_eq!(a.zoom_percent_scoped(true), 90);
    // 맨 아래: 30% 다음은 최소 23%(10 단위에 안 맞아도 범위 끝에 멈춘다), 거기서 더 줄지 않는다
    for _ in 0..30 {
        a.zoom_scoped(-1.0, true);
    }
    assert_eq!(a.zoom_percent_scoped(true), 23);
    a.zoom_scoped(1.0, true);
    assert_eq!(a.zoom_percent_scoped(true), 30);
    // 맨 위: 510% 다음은 최대 516%
    for _ in 0..80 {
        a.zoom_scoped(1.0, true);
    }
    assert_eq!(a.zoom_percent_scoped(true), 516);
    // 10의 배수가 아닌 곳(슬라이더로 정한 95%)에서는 가까운 10의 배수로
    a.zoom_to_scoped(95, true);
    a.zoom_scoped(1.0, true);
    assert_eq!(a.zoom_percent_scoped(true), 100);
    a.zoom_to_scoped(95, true);
    a.zoom_scoped(-1.0, true);
    assert_eq!(a.zoom_percent_scoped(true), 90);
    // 슬라이더로 범위 밖을 정해도 범위 안으로
    a.zoom_to_scoped(5, true);
    assert_eq!(a.zoom_percent_scoped(true), 23);
    a.zoom_to_scoped(9999, true);
    assert_eq!(a.zoom_percent_scoped(true), 516);
    assert_eq!(a.ui_font_size, ui, "UI 글꼴은 그대로");
    // 저장 값으로 읽어도 범위 안이면 그대로(예전에는 10~28px 밖이면 기본값으로 되돌렸다)
    assert_eq!(a.font_sizes().1, a.editor_font_size);
    // 확대 상한 설정(150%)은 문서 확대에도 걸린다
    let mut a = AppearancePrefs { zoom_max_percent: 150, ..AppearancePrefs::default() };
    for _ in 0..30 {
        a.zoom_scoped(1.0, true);
    }
    assert_eq!(a.zoom_percent_scoped(true), 150);
    // 기존(UI 와 함께 1px) 확대는 그대로
    let mut b = AppearancePrefs::default();
    let (u, e) = b.font_sizes();
    b.zoom(1.0);
    assert_eq!(b.font_sizes(), (u + 1.0, e + 1.0));
}

/// 확대 상한(%)·확대 비율 기억(MDStudio 설정 칸). 기본값은 예전과 같고 설정 파일에 새 키를 쓰지 않는다.
#[test]
fn zoom_cap_and_remember() {
    let d = AppearancePrefs::default();
    assert!(d.remember_zoom && d.zoom_max_percent == 0 && d.zoom_home.is_none());
    let text = toml_edit::ser::to_string(&d).unwrap();
    assert!(!text.contains("zoom"), "default writes no zoom keys: {text}");
    // 상한 150%: UI 13px 기본이면 19.5px 넘게 커지지 않는다
    let mut a = AppearancePrefs { zoom_max_percent: 150, ..AppearancePrefs::default() };
    for _ in 0..50 {
        a.zoom(1.0);
    }
    assert!(a.font_sizes().0 <= d.ui_font_size * 1.5 + 0.01, "{:?}", a.font_sizes());
    assert!(a.zoom_percent() <= 150);
    // 이미 상한보다 큰 크기는 확대해도 줄지 않는다
    let mut a = AppearancePrefs { zoom_max_percent: 110, ui_font_size: 24.0, ..AppearancePrefs::default() };
    a.zoom(1.0);
    assert_eq!(a.font_sizes().0, 24.0);
    // 기억 끔: 확대 전 크기를 남기고, 다시 시작하면 그 크기로
    let mut a = AppearancePrefs { remember_zoom: false, ui_font_size: 14.0, editor_font_size: 15.0, ..AppearancePrefs::default() };
    a.zoom(1.0);
    a.zoom(1.0);
    assert_eq!(a.zoom_home, Some([14.0, 15.0]));
    let mut b = a.clone();
    assert!(b.restore_zoom_on_start());
    assert_eq!(b.font_sizes(), (14.0, 15.0));
    assert!(b.zoom_home.is_none());
    // 기억 끔에서 0(되돌리기) = 확대 전 크기
    a.zoom(0.0);
    assert_eq!(a.font_sizes(), (14.0, 15.0));
    // 기억 켬이면 시작 때 아무것도 하지 않는다
    let mut c = AppearancePrefs { zoom_home: Some([20.0, 20.0]), ..AppearancePrefs::default() };
    assert!(!c.restore_zoom_on_start());
}

/// 외부 모니터에 있던 창 위치가 저장된 설정 파일을, 노트북 화면 하나뿐인 구성에서 열면 보이는 곳으로 옮긴다.
/// (수동 확인 절차와 같은 값: `[window] x = -5000`)
#[test]
fn saved_window_on_removed_monitor_is_recovered_from_config_file() {
    use crate::window_fit::{DisplayInfo, Rect, fit_window_bounds, is_visible};

    let dir = std::env::temp_dir().join(format!("lumi-shell-winfit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("config.toml"),
        "[window]\nx = -5000.0\ny = 120.0\nwidth = 1600.0\nheight = 1000.0\nmaximized = false\n",
    )
    .unwrap();
    let (store, report) = lumi_settings::SettingsStore::<AppPrefs>::open_at(&dir);
    assert!(!report.has_problems(), "{report:?}");
    let w = &store.get().shell.window;
    let saved = w.saved_rect().expect("저장된 창 위치");
    let laptop = [DisplayInfo {
        bounds: Rect::new(0.0, 0.0, 1920.0, 1080.0),
        work: Rect::new(0.0, 0.0, 1920.0, 1032.0),
    }];
    assert!(!is_visible(&saved, &laptop));
    let fit = fit_window_bounds(Some(saved), w.maximized, &laptop, Some(0)).unwrap();
    assert!(fit.moved);
    assert!(is_visible(&fit.bounds, &laptop), "{fit:?}");
    assert_eq!(fit.display, Some(0));

    // 외부 모니터(왼쪽 5120×1440 와이드)가 다시 있으면 그대로 둔다.
    let both = [
        DisplayInfo { bounds: Rect::new(-5120.0, 0.0, 5120.0, 1440.0), work: Rect::new(-5120.0, 0.0, 5120.0, 1392.0) },
        laptop[0],
    ];
    let fit = fit_window_bounds(Some(saved), w.maximized, &both, Some(1)).unwrap();
    assert!(!fit.moved);
    assert_eq!(fit.display, Some(0));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 창 위치 기억 끔(`[window] remember = false`, 델파이 MDStudio `rememberWindowPos`): 저장 값은 남되 시작 자리로 쓰지 않는다.
/// 기본(참)은 파일에 쓰지 않아 SQLStudio 설정 파일은 그대로다.
#[test]
fn window_remember_off_ignores_saved_bounds_but_keeps_them() {
    let w: crate::prefs::WindowPrefs = toml_edit::de::from_str("x = 10.0\ny = 20.0\nwidth = 900.0\nheight = 600.0\nremember = false\n").unwrap();
    assert!(w.is_set(), "저장 값은 그대로 남는다");
    assert!(w.saved_rect().is_none(), "끄면 시작 자리로 쓰지 않는다");
    let on = crate::prefs::WindowPrefs { remember: true, ..w.clone() };
    assert!(on.saved_rect().is_some(), "다시 켜면 그 자리로");
    assert!(crate::prefs::WindowPrefs::default().remember, "기본 = 기억");
    let text = toml_edit::ser::to_string(&crate::prefs::WindowPrefs::default()).unwrap();
    assert!(!text.contains("remember"), "기본값은 쓰지 않는다: {text}");
    let text = toml_edit::ser::to_string(&w).unwrap();
    assert!(text.contains("remember = false"), "{text}");
}

/// 창 위치에 모니터(키·영역·배율)를 함께 남긴다. 예전 설정(모니터 없음)도 그대로 읽히고, 없으면 쓰지 않는다.
#[test]
fn window_monitor_is_saved_and_old_files_still_load() {
    use crate::window_fit::SavedMonitor;

    let old: crate::prefs::WindowPrefs =
        toml_edit::de::from_str("x = 10.0\ny = 20.0\nwidth = 900.0\nheight = 600.0\nmaximized = true\n").unwrap();
    assert_eq!(old.monitor, None);
    assert!(old.saved_rect().is_some() && old.maximized);
    let text = toml_edit::ser::to_string(&old).unwrap();
    assert!(!text.contains("monitor"), "모니터를 모르면 쓰지 않는다: {text}");

    let m = SavedMonitor { id: r"monitor:\\?\DISPLAY#DEL40F4#5&1&0&UID4352#{e6f07b5f}".into(), x: 1920.0, y: 0.0, width: 2560.0, height: 1440.0, scale: 1.5 };
    let new = crate::prefs::WindowPrefs { monitor: Some(m.clone()), ..old.clone() };
    let text = toml_edit::ser::to_string(&new).unwrap();
    let back: crate::prefs::WindowPrefs = toml_edit::de::from_str(&text).unwrap();
    assert_eq!(back, new, "{text}");

    // 설정 파일 전체로도: 모니터 표가 일부만 있어도(필드 빠짐) 읽힌다
    let dir = std::env::temp_dir().join(format!("lumi-shell-winmon-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("config.toml"),
        "[window]\nx = 2000.0\ny = 100.0\nwidth = 1200.0\nheight = 800.0\n\n[window.monitor]\nid = \"uuid:abc\"\nwidth = 2560.0\nheight = 1440.0\n",
    )
    .unwrap();
    let (store, report) = lumi_settings::SettingsStore::<AppPrefs>::open_at(&dir);
    assert!(!report.has_problems(), "{report:?}");
    let got = store.get().shell.window.monitor.clone().expect("모니터");
    assert_eq!((got.id.as_str(), got.x, got.width, got.scale), ("uuid:abc", 0.0, 2560.0, 0.0));
    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
}
