//! 셸 설정: 창 위치·크기, 테마, 언어, 도구 창 배치. 저장은 `lumi-settings`(config.toml)가 한다.
//!
//! 앱은 자기 설정 타입에 [`ShellPrefs`]를 `#[serde(flatten)]`으로 넣고 [`HasShellPrefs`]를 구현한다.
//! 그러면 `[window]`, `[appearance]`, `[layout]`, `[toolbar]`, `[statusbar]` 절이 앱 설정 파일의 최상위 절이 된다.
//!
//! ```ignore
//! #[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
//! #[serde(default)]
//! struct Prefs {
//!     #[serde(flatten)]
//!     shell: ShellPrefs,
//! }
//! impl lumi_settings::Settings for Prefs { const APP_ID: &'static str = "SQLStudio"; const SCHEMA_VERSION: u32 = 1; }
//! impl HasShellPrefs for Prefs { fn shell(&self) -> &ShellPrefs { &self.shell } fn shell_mut(&mut self) -> &mut ShellPrefs { &mut self.shell } }
//! ```

use std::any::Any;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui_kit::{App, Global};
use lumi_settings::{SaveStatus, Settings, SettingsStore};
use serde::{Deserialize, Serialize};

use crate::layout::LayoutPrefs;

/// 창 위치와 크기(논리 픽셀). `width`가 0이면 저장된 값이 없다는 뜻이다.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowPrefs {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
    /// 창 위치·크기를 기억하는가(기본 참 — 예전과 같다). 끄면 늘 기본 크기로 화면 가운데에 열고 바뀐 자리도 적지 않는다.
    /// **저장해 둔 값은 지우지 않는다** — 다시 켜면 그 자리로 돌아온다(델파이 MDStudio `rememberWindowPos`). 참이면 파일에 쓰지 않는다.
    #[serde(skip_serializing_if = "is_true")]
    pub remember: bool,
    /// 저장 때 창이 있던 모니터(키·영역·배율). 예전 설정 파일에는 없다 — 그때는 좌표만으로 판정한다.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monitor: Option<crate::window_fit::SavedMonitor>,
}

impl Default for WindowPrefs {
    fn default() -> Self {
        Self { x: 0.0, y: 0.0, width: 0.0, height: 0.0, maximized: false, remember: true, monitor: None }
    }
}

impl WindowPrefs {
    /// 저장된 위치가 있는가.
    pub fn is_set(&self) -> bool {
        self.width >= 200.0 && self.height >= 150.0 && self.x.is_finite() && self.y.is_finite()
    }

    /// 저장된 창 경계(없으면 `None`). 지금 모니터에 맞추기는 [`crate::window_fit`].
    pub fn saved_rect(&self) -> Option<crate::window_fit::Rect> {
        (self.remember && self.is_set())
            .then(|| crate::window_fit::Rect::new(self.x, self.y, self.width, self.height))
    }
}

/// 테마, 언어, 글꼴 크기.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearancePrefs {
    /// `dark` 또는 `light`.
    pub theme: String,
    /// 언어 태그(`ko`, `en`).
    pub language: String,
    /// UI 글꼴 크기(px). 창의 rem 크기라 UI 전체가 비례한다. 기본은 테마 토큰 `metrics.font.ui_size`.
    pub ui_font_size: f32,
    /// 에디터·고정폭 글꼴 크기(px). 기본은 `metrics.font.mono_size`.
    pub editor_font_size: f32,
    /// UI 글꼴 이름. 비면 테마 기본(맑은 고딕 → 후보 순). 설치되지 않은 이름도 기본으로.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ui_font_family: String,
    /// 에디터·고정폭 글꼴 이름(SQL 편집기·결과 그리드·코드 블록). 비면 테마 기본(번들 D2Coding → 후보 순).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub editor_font_family: String,
    /// 확대 상한(%, 기본 글꼴 크기 대비). 0 = 글꼴 크기 상한([`FONT_SIZE_MAX`])까지(기본 — 예전 동작). MDStudio 설정 칸(원본 「확대 상한」).
    #[serde(skip_serializing_if = "is_zero")]
    pub zoom_max_percent: u32,
    /// 확대 비율 기억(기본 켬 — 예전 동작). 끄면 확대·축소는 이번 실행에서만: 다음 시작 때 확대 전 크기([`Self::zoom_home`])로 연다.
    #[serde(skip_serializing_if = "is_true")]
    pub remember_zoom: bool,
    /// 기억 끔일 때 처음 확대·축소하기 전 크기(UI, 편집기). 설정에서 글꼴 크기를 직접 정하면 지운다.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zoom_home: Option<[f32; 2]>,
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}

fn is_true(v: &bool) -> bool {
    *v
}

/// 확대 상한 칸 범위(%). 0 = 상한 없음(글꼴 크기 상한까지).
pub const ZOOM_MAX_PERCENT_RANGE: std::ops::RangeInclusive<u32> = 110..=300;

/// 글꼴 크기 범위(px). 확대·축소는 1px씩.
pub const FONT_SIZE_MIN: f32 = 10.0;
pub const FONT_SIZE_MAX: f32 = 28.0;

/// 문서 확대(`zoom_editor_only` 앱 — MDStudio)의 비율 범위(%). VS Code `window.zoomLevel` −8…+9 (한 단계 1.2배 → 1.2⁻⁸ = 23%, 1.2⁹ = 516%).
pub const DOC_ZOOM_MIN_PERCENT: u32 = 23;
pub const DOC_ZOOM_MAX_PERCENT: u32 = 516;
/// 문서 확대 단추(Ctrl+= / Ctrl+- / 상태 표시줄 ±)가 한 번에 바꾸는 비율(%). 10의 배수에 붙는다(23% → 30%, 95% → 100%).
pub const DOC_ZOOM_STEP_PERCENT: u32 = 10;

/// 편집기 글꼴로 받아들이는 크기 범위(px) — 기본 편집기 글꼴의 [`DOC_ZOOM_MIN_PERCENT`]…[`DOC_ZOOM_MAX_PERCENT`].
/// SQLStudio 등 UI 글꼴과 함께 1px 씩 확대하는 앱은 이 범위 안에서 [`FONT_SIZE_MIN`]…[`FONT_SIZE_MAX`] 만 쓴다.
pub fn editor_font_range() -> (f32, f32) {
    let base = AppearancePrefs::default().editor_font_size;
    (base * DOC_ZOOM_MIN_PERCENT as f32 / 100.0, base * DOC_ZOOM_MAX_PERCENT as f32 / 100.0)
}

impl Default for AppearancePrefs {
    fn default() -> Self {
        let font = &lumi_theme::tokens(lumi_theme::Mode::Dark).metrics.font;
        Self {
            theme: "dark".into(),
            language: "ko".into(),
            ui_font_size: font.ui_size,
            editor_font_size: font.mono_size,
            ui_font_family: String::new(),
            editor_font_family: String::new(),
            zoom_max_percent: 0,
            remember_zoom: true,
            zoom_home: None,
        }
    }
}

impl AppearancePrefs {
    /// 쓸 수 있는 글꼴 크기(범위 밖이나 잘못된 값은 기본값으로).
    pub fn font_sizes(&self) -> (f32, f32) {
        let d = Self::default();
        let fix = |v: f32, def: f32, (lo, hi): (f32, f32)| {
            if v.is_finite() && (lo..=hi).contains(&v) {
                v
            } else {
                def
            }
        };
        (
            fix(self.ui_font_size, d.ui_font_size, (FONT_SIZE_MIN, FONT_SIZE_MAX)),
            // 편집기는 문서 확대 범위(3~67px)까지 받는다
            fix(self.editor_font_size, d.editor_font_size, (FONT_SIZE_MIN.min(editor_font_range().0), FONT_SIZE_MAX.max(editor_font_range().1))),
        )
    }

    /// 두 크기를 `delta`만큼 바꾼다(범위 안으로). `delta`가 0이면 기본값으로 되돌린다(기억 끔이고 확대 전 크기가 있으면 그 크기로).
    /// 확대는 [`Self::zoom_max_percent`]를 넘지 않는다(이미 넘는 크기는 줄이지 않는다).
    pub fn zoom(&mut self, delta: f32) {
        self.zoom_scoped(delta, false);
    }

    /// [`Self::zoom`] — `editor_only`면 편집기(고정폭) 글꼴만 바꾸고 UI 글꼴은 그대로 둔다(문서 확대).
    pub fn zoom_scoped(&mut self, delta: f32, editor_only: bool) {
        let d = Self::default();
        if delta == 0.0 {
            if !self.remember_zoom
                && let Some([ui, editor]) = self.zoom_home.take()
            {
                if !editor_only {
                    self.ui_font_size = ui;
                }
                self.editor_font_size = editor;
                return;
            }
            if !editor_only {
                self.ui_font_size = d.ui_font_size;
            }
            self.editor_font_size = d.editor_font_size;
            return;
        }
        let (ui, editor) = self.font_sizes();
        if !self.remember_zoom && self.zoom_home.is_none() {
            self.zoom_home = Some([ui, editor]);
        }
        if editor_only {
            // 문서 확대: `delta` 한 칸 = 10%(10의 배수에 붙음), 범위는 VS Code 와 같다. UI 글꼴은 그대로.
            let now = (editor / d.editor_font_size * 100.0).round() as i64;
            let (lo, hi) = self.zoom_percent_range_scoped(true);
            let mut pct = now;
            for _ in 0..(delta.abs().round().max(1.0) as u32) {
                let step = DOC_ZOOM_STEP_PERCENT as i64;
                pct = if delta > 0.0 { (pct.div_euclid(step) + 1) * step } else if pct.rem_euclid(step) == 0 { pct - step } else { pct.div_euclid(step) * step };
            }
            // 이미 상한 넘게 키운 크기는 확대해도 줄지 않는다(`zoom_max_percent`)
            let hi = if delta > 0.0 { (hi as i64).max(now) } else { hi as i64 };
            let pct = pct.clamp(lo as i64, hi.max(lo as i64));
            self.editor_font_size = d.editor_font_size * pct as f32 / 100.0;
            return;
        }
        let step = |now: f32, def: f32| {
            let mut v = now + delta;
            if delta > 0.0 && self.zoom_max_percent > 0 {
                let cap = (def * self.zoom_max_percent as f32 / 100.0).clamp(FONT_SIZE_MIN, FONT_SIZE_MAX);
                v = v.min(cap.max(now));
            }
            v.clamp(FONT_SIZE_MIN, FONT_SIZE_MAX)
        };
        if !editor_only {
            self.ui_font_size = step(ui, d.ui_font_size);
        }
        self.editor_font_size = step(editor, d.editor_font_size);
    }

    /// 시작할 때: 기억 끔이면 확대 전 크기로 되돌린다(있으면). 바뀌었으면 `true`.
    pub fn restore_zoom_on_start(&mut self) -> bool {
        if self.remember_zoom {
            return false;
        }
        match self.zoom_home.take() {
            Some([ui, editor]) => {
                self.ui_font_size = ui;
                self.editor_font_size = editor;
                true
            }
            None => false,
        }
    }

    /// 슬라이더가 고를 수 있는 확대 비율 범위(%, 글꼴 크기 범위와 확대 상한 설정 안).
    pub fn zoom_percent_range(&self) -> (u32, u32) {
        self.zoom_percent_range_scoped(false)
    }

    /// [`Self::zoom_percent_range`] — `editor_only`면 편집기 글꼴 기준.
    pub fn zoom_percent_range_scoped(&self, editor_only: bool) -> (u32, u32) {
        let d = Self::default();
        if editor_only {
            let mut hi = DOC_ZOOM_MAX_PERCENT;
            if self.zoom_max_percent > 0 {
                hi = hi.min(self.zoom_max_percent.max(100));
            }
            return (DOC_ZOOM_MIN_PERCENT, hi);
        }
        let base = d.ui_font_size;
        let lo = (FONT_SIZE_MIN / base * 100.0).ceil() as u32;
        let mut hi = (FONT_SIZE_MAX / base * 100.0).floor() as u32;
        if self.zoom_max_percent > 0 {
            hi = hi.min(self.zoom_max_percent.max(100));
        }
        // 비율 표시는 세 자리(최대 999%)를 넘지 않는다
        (lo, hi.min(999).max(lo))
    }

    /// 확대 비율을 바로 정한다(슬라이더). 범위 안으로 맞추고, 확대 전 크기를 기억하는 규칙은 [`Self::zoom`]과 같다.
    pub fn zoom_to(&mut self, percent: u32) {
        self.zoom_to_scoped(percent, false);
    }

    /// [`Self::zoom_to`] — `editor_only`면 편집기 글꼴만.
    pub fn zoom_to_scoped(&mut self, percent: u32, editor_only: bool) {
        let d = Self::default();
        let (lo, hi) = self.zoom_percent_range_scoped(editor_only);
        let pct = percent.clamp(lo, hi) as f32 / 100.0;
        if !self.remember_zoom && self.zoom_home.is_none() {
            let (ui, editor) = self.font_sizes();
            self.zoom_home = Some([ui, editor]);
        }
        if !editor_only {
            self.ui_font_size = (d.ui_font_size * pct).clamp(FONT_SIZE_MIN, FONT_SIZE_MAX);
            self.editor_font_size = (d.editor_font_size * pct).clamp(FONT_SIZE_MIN, FONT_SIZE_MAX);
        } else {
            // 문서 확대: 편집기 글꼴만, VS Code 범위(`percent` 는 위에서 이미 그 범위로 맞췄다)
            self.editor_font_size = d.editor_font_size * pct;
        }
    }

    /// 지금 확대 비율(%, UI 글꼴 기준).
    pub fn zoom_percent(&self) -> u32 {
        self.zoom_percent_scoped(false)
    }

    /// [`Self::zoom_percent`] — `editor_only`면 편집기 글꼴 기준.
    pub fn zoom_percent_scoped(&self, editor_only: bool) -> u32 {
        let d = Self::default();
        let (ui, editor) = self.font_sizes();
        if editor_only { (editor / d.editor_font_size * 100.0).round() as u32 } else { (ui / d.ui_font_size * 100.0).round() as u32 }
    }
    pub fn theme_mode(&self) -> lumi_theme::Mode {
        if self.theme == "light" {
            lumi_theme::Mode::Light
        } else {
            lumi_theme::Mode::Dark
        }
    }
}

/// 셸이 저장하는 설정 전체.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShellPrefs {
    pub window: WindowPrefs,
    pub appearance: AppearancePrefs,
    pub layout: LayoutPrefs,
    /// 주 도구 모음 사용자 지정(`[toolbar]`: 숨긴 단추·순서 재정의). 깨진 값은 기본값으로 읽는다.
    #[serde(
        deserialize_with = "crate::toolbar_custom::lenient_prefs",
        skip_serializing_if = "crate::toolbar_custom::ToolbarPrefs::is_default"
    )]
    pub toolbar: crate::toolbar_custom::ToolbarPrefs,
    /// 활동 바(창 왼쪽 세로 줄) 사용자 지정(`[activitybar]`: 숨긴 빠른 동작·올린 명령·순서). 주 도구 모음과 같은 꼴의 차이만 저장.
    #[serde(
        rename = "activitybar",
        deserialize_with = "crate::toolbar_custom::lenient_prefs",
        skip_serializing_if = "crate::toolbar_custom::ToolbarPrefs::is_default"
    )]
    pub activity: crate::toolbar_custom::ToolbarPrefs,
    /// 앱이 그리는 편집기 도구 모음 사용자 지정(`[editor_toolbar]`: 숨긴 단추·올린 명령·순서, 기본과의 차이만). 묶음(밴드) 켜기/끄기는
    /// `[toolbar] groups` 그대로다. 편집기 도구 모음이 없는 앱은 비어 있어 파일에 쓰지 않는다.
    #[serde(
        deserialize_with = "crate::toolbar_custom::lenient_prefs",
        skip_serializing_if = "crate::toolbar_custom::ToolbarPrefs::is_default"
    )]
    pub editor_toolbar: crate::toolbar_custom::ToolbarPrefs,
    /// 상태 표시줄 칩 사용자 지정(`[statusbar]`: 끈 칩). 깨진 값은 기본값으로 읽는다.
    #[serde(
        deserialize_with = "crate::statusbar::lenient_prefs",
        skip_serializing_if = "crate::statusbar::StatusbarPrefs::is_default"
    )]
    pub statusbar: crate::statusbar::StatusbarPrefs,
    /// 명령 팔레트(`[palette]`: 정렬 방식·최근 실행한 명령). 깨진 값은 기본값으로 읽는다.
    #[serde(
        deserialize_with = "crate::palette::prefs::lenient_prefs",
        skip_serializing_if = "crate::palette::PalettePrefs::is_default"
    )]
    pub palette: crate::palette::PalettePrefs,
}

/// 앱 설정 타입이 셸 설정을 품고 있음을 알린다.
pub trait HasShellPrefs {
    fn shell(&self) -> &ShellPrefs;
    fn shell_mut(&mut self) -> &mut ShellPrefs;
}

/// 셸이 쓰는 설정 저장소. `SettingsStore<T>`(`T: Settings + HasShellPrefs`)가 구현한다.
pub trait PrefsBackend: 'static {
    fn shell(&self) -> &ShellPrefs;
    /// 바꾸고, 실제로 값이 바뀌었으면 `true`.
    fn update_shell(&mut self, f: &mut dyn FnMut(&mut ShellPrefs)) -> bool;
    /// 저장할 때가 됐으면 저장한다. 다음에 다시 부를 시각을 돌려준다.
    fn tick(&mut self, now: Instant) -> Option<Instant>;
    /// 지금 저장한다.
    fn flush(&mut self) -> Result<(), String>;
    /// 설정 파일 경로(메모리 전용이면 `None`).
    fn path(&self) -> Option<PathBuf>;
    /// 앱 설정 전체(`SettingsStore<T>`의 `T`). 앱이 [`app_prefs`]로 자기 타입으로 꺼내 쓴다.
    fn app_any(&self) -> &dyn Any;
    /// 앱 설정을 바꾼다. `f`는 `&mut T`를 `&mut dyn Any`로 받는다. 값이 바뀌었으면 `true`.
    fn update_app_any(&mut self, f: &mut dyn FnMut(&mut dyn Any)) -> bool;
    /// 설정 전체의 사본(저장 대기 표시 포함). 설정 대화상자의 [취소]가 되돌릴 때 쓴다.
    fn snapshot(&self) -> (Box<dyn Any>, bool);
    /// [`Self::snapshot`]을 되돌린다. 값이 바뀌었으면 `true`.
    fn restore(&mut self, snapshot: Box<dyn Any>, dirty: bool) -> bool;
}

impl<T: Settings + HasShellPrefs + 'static> PrefsBackend for SettingsStore<T> {
    fn shell(&self) -> &ShellPrefs {
        self.get().shell()
    }

    fn update_shell(&mut self, f: &mut dyn FnMut(&mut ShellPrefs)) -> bool {
        self.update(|p| f(p.shell_mut()))
    }

    fn tick(&mut self, now: Instant) -> Option<Instant> {
        let r = SettingsStore::tick(self, now);
        if let SaveStatus::Failed(e) = &r.status {
            log::warn!("설정 저장 실패(다시 시도함): {e}");
        }
        r.next_deadline
    }

    fn flush(&mut self) -> Result<(), String> {
        SettingsStore::flush(self).map_err(|e| e.to_string())
    }

    fn path(&self) -> Option<PathBuf> {
        SettingsStore::path(self).map(|p| p.to_path_buf())
    }

    fn app_any(&self) -> &dyn Any {
        self.get()
    }

    fn update_app_any(&mut self, f: &mut dyn FnMut(&mut dyn Any)) -> bool {
        self.update(|p| f(p))
    }

    fn snapshot(&self) -> (Box<dyn Any>, bool) {
        let (value, dirty) = SettingsStore::snapshot(self);
        (Box::new(value), dirty)
    }

    fn restore(&mut self, snapshot: Box<dyn Any>, dirty: bool) -> bool {
        match snapshot.downcast::<T>() {
            Ok(value) => SettingsStore::restore(self, *value, dirty),
            Err(_) => false,
        }
    }
}

/// GPUI 전역 설정 저장소.
pub(crate) struct PrefsGlobal {
    pub(crate) backend: Box<dyn PrefsBackend>,
    /// 저장 예약이 걸려 있는가(끌기처럼 잦은 변경에 타이머를 하나만 건다).
    save_scheduled: bool,
    /// 열려 있는 설정 트랜잭션(설정 대화상자의 [저장]/[취소]). 있는 동안 값은 메모리에서만 바뀐다.
    txn: Option<TxnState>,
}

/// 설정 트랜잭션이 열 때 잡아 둔 사본.
struct TxnState {
    snapshot: Box<dyn Any>,
    dirty: bool,
}

impl Global for PrefsGlobal {}

impl PrefsGlobal {
    pub(crate) fn new(backend: Box<dyn PrefsBackend>) -> Self {
        Self {
            backend,
            save_scheduled: false,
            txn: None,
        }
    }
}

/// 현재 셸 설정.
pub fn shell_prefs(cx: &App) -> &ShellPrefs {
    cx.global::<PrefsGlobal>().backend.shell()
}

/// 셸 설정을 바꾸고 저장을 예약한다(바뀐 뒤 0.5초 동안 조용하면 저장).
pub fn update_shell_prefs(cx: &mut App, mut f: impl FnMut(&mut ShellPrefs)) {
    let changed = cx.global_mut::<PrefsGlobal>().backend.update_shell(&mut f);
    if changed {
        schedule_save(cx, Duration::from_millis(600));
    }
}

fn schedule_save(cx: &mut App, after: Duration) {
    let g = cx.global_mut::<PrefsGlobal>();
    // 설정 트랜잭션 중에는 저장하지 않는다(commit 이 저장을 건다)
    if g.save_scheduled || g.txn.is_some() {
        return;
    }
    g.save_scheduled = true;
    cx.spawn(async move |cx| {
        cx.background_executor().timer(after).await;
        cx.update(|cx| {
            let g = cx.global_mut::<PrefsGlobal>();
            g.save_scheduled = false;
            // 예약해 둔 저장이 트랜잭션 중에 깨어나도 쓰지 않는다
            if g.txn.is_some() {
                return;
            }
            let next = g.backend.tick(Instant::now());
            if let Some(at) = next {
                let wait = at.saturating_duration_since(Instant::now()) + Duration::from_millis(20);
                schedule_save(cx, wait);
            }
        });
    })
    .detach();
}

/// 앱 설정 전체. `T`는 `SettingsStore<T>`로 넘긴 앱 설정 타입이다(다르면 `None`).
pub fn app_prefs<T: 'static>(cx: &App) -> Option<&T> {
    cx.global::<PrefsGlobal>().backend.app_any().downcast_ref::<T>()
}

/// 앱 설정을 바꾸고 저장을 예약한다(셸 설정과 같은 파일, 같은 디바운스). `T`가 다르면 아무것도 하지 않는다.
pub fn update_app_prefs<T: 'static>(cx: &mut App, mut f: impl FnMut(&mut T)) {
    let changed = cx
        .global_mut::<PrefsGlobal>()
        .backend
        .update_app_any(&mut |any| {
            if let Some(t) = any.downcast_mut::<T>() {
                f(t);
            }
        });
    if changed {
        schedule_save(cx, Duration::from_millis(600));
    }
}

/// 설정 트랜잭션을 연다: 지금 설정 전체를 사본으로 잡아 두고, 닫을 때까지 **디스크 저장을 미룬다**(값은 메모리에서 바로
/// 바뀌어 화면에 미리 보인다). 이미 열려 있으면 `false`(바꾸지 않는다). [`commit_prefs_txn`]/[`rollback_prefs_txn`]으로 닫는다.
pub fn begin_prefs_txn(cx: &mut App) -> bool {
    let g = cx.global_mut::<PrefsGlobal>();
    if g.txn.is_some() {
        return false;
    }
    let (snapshot, dirty) = g.backend.snapshot();
    g.txn = Some(TxnState { snapshot, dirty });
    true
}

/// 트랜잭션이 열려 있는가.
pub fn prefs_txn_open(cx: &App) -> bool {
    cx.global::<PrefsGlobal>().txn.is_some()
}

/// 바꾼 값을 확정한다: 미뤄 둔 저장을 바로 건다.
pub fn commit_prefs_txn(cx: &mut App) {
    let g = cx.global_mut::<PrefsGlobal>();
    if g.txn.take().is_some() {
        // [저장]을 눌렀으니 디바운스 없이 바로 쓴다(실패하면 보통 저장 예약이 다시 시도한다)
        if let Err(e) = g.backend.flush() {
            log::warn!("설정 저장 실패(다시 시도함): {e}");
            schedule_save(cx, Duration::from_millis(600));
        }
    }
}

/// 바꾼 값을 버린다: 열 때의 사본으로 되돌리고(파일은 건드리지 않는다) 트랜잭션을 닫는다. 값이 실제로 바뀌었으면 `true` —
/// 앱은 그때 화면 반영 훅(글꼴·편집기 모양 …)을 다시 부른다.
pub fn rollback_prefs_txn(cx: &mut App) -> bool {
    let g = cx.global_mut::<PrefsGlobal>();
    let Some(txn) = g.txn.take() else { return false };
    let changed = g.backend.restore(txn.snapshot, txn.dirty);
    if txn.dirty {
        // 열기 전부터 저장 대기였던 값은 원래대로 저장한다
        schedule_save(cx, Duration::from_millis(600));
    }
    changed
}

/// 지금 저장한다(종료할 때). 도킹 배치(`layout.json`)도 함께. 설정 트랜잭션이 열려 있으면(대화상자가 열린 채 종료) 그 변경은 버린다.
pub fn flush_prefs(cx: &mut App) {
    if prefs_txn_open(cx) {
        rollback_prefs_txn(cx);
    }
    crate::dock::persist::flush(cx);
    if let Err(e) = cx.global_mut::<PrefsGlobal>().backend.flush() {
        log::warn!("설정 저장 실패: {e}");
    }
}

/// 설정 파일 경로.
pub fn prefs_path(cx: &App) -> Option<PathBuf> {
    cx.global::<PrefsGlobal>().backend.path()
}
