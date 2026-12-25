//! 설정 「파일·그림」 쪽(묶음 K). 원본 `LumiMD.Settings.Ui`의 남은 칸 중 이 묶음 것:
//!
//! | 원본 칸 | 설정 키 | 쓰는 곳 |
//! |---|---|---|
//! | 그림 이름 접두어(`image.namePrefix`) | `[image] name_prefix` | 문서 이름으로 그림 파일 이름을 못 지을 때(`md_studio_insert::image`) |
//! | 대체 텍스트(`image.altText`) | `[image] alt_text` | 붙여넣기·대체 글이 빈 그림. 비우면 지금 언어 기본값(원본과 같다 — 저장 시점 언어로 굳지 않게) |
//! | 웹 그림 다운로드(`image.pasteDownload`) | `[image] paste_download` | 붙여넣은 글의 웹 그림을 곧바로 문서 옆에 받는다(기본 끔) |
//! | 기본 문서 폴더(`app.docsFolder`) | `[library] docs_folder` | 새 문서 저장 창이 처음 여는 폴더(지난 폴더가 없을 때) |
//! | 최근 파일 개수(`app.recentMax`, 1~8) | `[library] recent_max` | 파일 > 최근 파일 ▸ 칸 수 |
//! | 진단 로그 수준·보관 일수 | `[diag] log_level`·`log_days` | 시작할 때 `lumi_diag::init`(다음 실행부터) |
//!
//! 프록시·크래시 증거는 6차 A `src/system_prefs.rs`(프록시는 `lumi-rest` 가 켜도 사설 주소 검사가 빠지지 않게 보내기 전에 검사).

use gpui_kit::component::{
    Disableable as _, Sizable as _, WindowExt as _,
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputEvent, InputState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, LabelWidth};
use serde::{Deserialize, Serialize};

/// `[image]`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub(crate) struct ImagePrefs {
    /// 그림 이름 앞머리(비우면 `image`).
    pub name_prefix: String,
    /// 붙여넣은 그림의 대체 글(비우면 지금 언어 기본값).
    pub alt_text: String,
    /// 붙여넣은 글의 웹 그림을 곧바로 받는다.
    pub paste_download: bool,
}

/// `[library]`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct LibraryPrefs {
    /// 기본 문서 폴더(비면 없음).
    pub docs_folder: String,
    /// 최근 파일 메뉴 칸 수(1~8, 원본 상한 8).
    pub recent_max: usize,
}

impl Default for LibraryPrefs {
    fn default() -> Self {
        Self { docs_folder: String::new(), recent_max: RECENT_MAX }
    }
}

/// `[diag]`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct DiagPrefs {
    /// error | warn | info | debug | trace.
    pub log_level: String,
    /// 로그 보관 일수(1~365).
    pub log_days: usize,
    /// 진단 로그를 남긴다(원본 `diagLog`, 기본 켬). 끄면 다음 실행부터 로그 줄을 쓰지 않는다(수준 `off`). 패닉 보고·미니덤프는 따로.
    pub log: bool,
}

impl Default for DiagPrefs {
    fn default() -> Self {
        Self { log_level: "info".into(), log_days: 14, log: true }
    }
}

/// `[export]` 내보내기(9차 G).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub(crate) struct ExportPrefs {
    /// HTML·PDF·인쇄에서 수식을 RaTeX 그림으로(기본, 원본 `MdBakeHtmlMath`) 또는 원문 TeX 로.
    pub math: md_studio_export::math_bake::MathMode,
    /// 내보내기 창 「내보낸 뒤 열기」(마지막 선택, 기본 끔).
    pub open_after: bool,
    /// 내보내기 창에서 마지막으로 고른 갈래(목록 ID, 비면 첫 갈래).
    pub last_kind: String,
    /// 마지막으로 내보낸 폴더(저장 안 한 새 문서의 기본 폴더).
    pub last_dir: String,
}

/// 묶음 K 설정(`Prefs`에 펴서 넣는다).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub(crate) struct MediaPrefs {
    pub image: ImagePrefs,
    pub library: LibraryPrefs,
    pub diag: DiagPrefs,
    /// `[tools]` 외부 도구(Pandoc 경로, `src/external_tools.rs`).
    pub tools: crate::external_tools::ToolPrefs,
    pub export: ExportPrefs,
}

/// 내보내기 수식 모양.
pub(crate) fn export_math(cx: &App) -> md_studio_export::math_bake::MathMode {
    current(cx).export.math
}

pub(crate) const RECENT_MAX: usize = 8;
const LEVELS: [&str; 5] = ["error", "warn", "info", "debug", "trace"];

pub(crate) fn current(cx: &App) -> MediaPrefs {
    lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.media.clone()).unwrap_or_default()
}

fn update(cx: &mut App, f: impl Fn(&mut MediaPrefs) + 'static) {
    lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| f(&mut p.media));
}

/// (이름 앞머리, 대체 글 기본값).
pub(crate) fn image_defaults(cx: &App) -> (String, String) {
    let i = current(cx).image;
    let alt = if i.alt_text.trim().is_empty() { t!("ins.image.alt_default") } else { i.alt_text.trim().to_string() };
    (i.name_prefix.trim().to_string(), alt)
}

/// 최근 파일 메뉴 칸 수.
pub(crate) fn recent_max(cx: &App) -> usize {
    current(cx).library.recent_max.clamp(1, RECENT_MAX)
}

/// 기본 문서 폴더(있는 폴더일 때만).
pub(crate) fn docs_folder(cx: &App) -> Option<std::path::PathBuf> {
    let d = current(cx).library.docs_folder;
    let p = std::path::PathBuf::from(d.trim());
    (!d.trim().is_empty() && p.is_dir()).then_some(p)
}

/// 시작할 때 진단 설정을 설정 파일에서 직접 읽어(셸이 서기 전) `lumi_diag` 옵션에 얹는다.
pub(crate) fn diag_options(opts: lumi_diag::Options) -> lumi_diag::Options {
    let Some(d) = read_diag() else { return opts };
    opts.level(diag_level(&d)).retention_days(d.log_days.clamp(1, 365))
}

/// 시작할 때 걸 로그 수준: 로그를 끄면 `off`(줄을 하나도 쓰지 않는다), 아니면 고른 수준(모르는 값은 info).
pub(crate) fn diag_level(d: &DiagPrefs) -> String {
    if !d.log {
        return "off".into();
    }
    if LEVELS.contains(&d.log_level.as_str()) { d.log_level.clone() } else { "info".into() }
}

fn read_diag() -> Option<DiagPrefs> {
    use lumi_settings::paths::{Location, Portable, Probe, resolve};
    use lumi_settings::Settings as _;
    let portable = Portable { markers: crate::Prefs::PORTABLE_MARKERS, dir: crate::Prefs::PORTABLE_DIR };
    let dir = resolve(crate::APP_NAME, &portable, &Location::Auto, &Probe::default()).dir?;
    let text = std::fs::read_to_string(dir.join("config.toml")).ok()?;
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct OnlyDiag {
        diag: DiagPrefs,
    }
    toml_edit::de::from_str::<OnlyDiag>(&text).ok().map(|o| o.diag)
}

/// 설정 폴더와 그 판정(설치형·포터블, 원본 `LumiMD.Paths` 의 판정 몫 — 판정은 공용 `lumi_settings::paths`).
pub(crate) fn config_location() -> (Option<std::path::PathBuf>, String) {
    use lumi_settings::paths::{Location, Portable, Probe, resolve};
    use lumi_settings::Settings as _;
    let portable = Portable { markers: crate::Prefs::PORTABLE_MARKERS, dir: crate::Prefs::PORTABLE_DIR };
    let r = resolve(crate::APP_NAME, &portable, &Location::Auto, &Probe::default());
    let rule = match r.rule {
        lumi_settings::paths::Rule::Portable => t!("mdmedia.lib.mode_portable"),
        lumi_settings::paths::Rule::Platform => t!("mdmedia.lib.mode_installed"),
        other => other.to_string(),
    };
    (r.dir, rule)
}

// ───────────────────────── 설정 쪽 ─────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Field {
    Prefix,
    Alt,
    DocsFolder,
    RecentMax,
    LogDays,
}

/// 설정 대화상자의 「파일·그림」 쪽.
pub(crate) struct MediaPage {
    inputs: std::collections::BTreeMap<Field, Entity<InputState>>,
    errors: std::collections::BTreeMap<Field, String>,
    /// 사용자 폴더 갈래를 바꿨다(다음 시작부터) — 그 뒤 단추를 잠그고 알린다.
    switched: Option<String>,
    /// 지금 그릴 몫: 참 = 진단(로그·크래시 덤프)만(설정 「시스템」 쪽 아래), 거짓 = 그림·문서 폴더(설정 「파일·그림」 쪽).
    /// 설정 창이 쪽을 고를 때 정한다(2026-11-13 탭 통합).
    pub(crate) diag_only: bool,
    _subs: Vec<Subscription>,
}

/// 사용자 폴더 갈래 바꾸기 계획(원본 「사용자 폴더」 칸의 바꾸기 단추). 바꿀 수 없으면 까닭 문구.
fn user_folder_plan() -> Result<md_studio_files::user_folder::Switch, String> {
    use lumi_settings::Settings as _;
    use lumi_settings::paths::{Location, Portable, Probe, Rule, resolve};
    use md_studio_files::user_folder::{Blocked, plan};
    let portable = Portable { markers: crate::Prefs::PORTABLE_MARKERS, dir: crate::Prefs::PORTABLE_DIR };
    let probe = Probe::default();
    let r = resolve(crate::APP_NAME, &portable, &Location::Auto, &probe);
    let portable_now = match &r.rule {
        Rule::Portable => true,
        Rule::Platform | Rule::Fallback => false,
        Rule::EnvVar(v) | Rule::Isolated(v) => return Err(t!("mdmedia.lib.switch_overridden", name = v.clone())),
        _ => return Err(t!("mdmedia.lib.switch_overridden", name = r.rule.to_string())),
    };
    let from = r.dir.ok_or_else(|| t!("mdmedia.lib.switch_overridden", name = r.rule.to_string()))?;
    let platform = probe.platform_config_dir.as_ref().map(|d| d.join(crate::APP_NAME));
    let env = |v: &str| std::env::var(v).ok();
    plan(portable_now, &from, probe.exe_dir.as_deref(), platform.as_deref(), crate::Prefs::PORTABLE_MARKERS, crate::Prefs::PORTABLE_DIR, &env).map_err(|b| match b {
        Blocked::SystemInstall => t!("mdmedia.lib.switch_system"),
        Blocked::Overridden(v) => t!("mdmedia.lib.switch_overridden", name = v),
        Blocked::NoExeDir => t!("mdmedia.lib.switch_no_exe"),
    })
}

impl MediaPage {
    /// 확인을 받고 바꾼다(표시 파일 → 베끼기). 다음 시작부터 새 자리.
    fn switch_user_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let plan = match user_folder_plan() {
            Ok(p) => p,
            Err(e) => {
                window.push_notification(gpui_kit::component::notification::Notification::warning(e), cx);
                return;
            }
        };
        let target = if plan.to_portable { t!("mdmedia.lib.mode_portable") } else { t!("mdmedia.lib.mode_installed") };
        let weak = cx.entity().downgrade();
        let (t2, t3) = (target.clone(), target.clone());
        lumi_shell::confirm::open_destructive(
            "HelpSettings",
            window,
            cx,
            move |alert, _, _| alert.title(t!("mdmedia.lib.config_folder")).description(t!("mdmedia.lib.switch_confirm", mode = t2.clone())),
            move || t!("mdmedia.lib.switch_to", mode = t3.clone()).into(),
            move |window, cx| match md_studio_files::user_folder::apply(&plan, &t!("mdmedia.lib.marker_note")) {
                Ok(_) => {
                    let msg = t!("mdmedia.lib.switch_done", mode = target.clone(), path = plan.to.display().to_string());
                    let _ = weak.update(cx, |p, cx| {
                        p.switched = Some(msg);
                        cx.notify();
                    });
                }
                Err(e) => window.push_notification(
                    gpui_kit::component::notification::Notification::error(t!("mdmedia.lib.switch_failed", message = e.to_string())),
                    cx,
                ),
            },
        );
    }
}

fn parse_in<T: std::str::FromStr + PartialOrd + std::fmt::Display + Copy>(v: &str, lo: T, hi: T, field: &str) -> Result<T, String> {
    match v.trim().parse::<T>() {
        Ok(n) if n >= lo && n <= hi => Ok(n),
        _ => Err(t!("mdset.range_invalid", field = t!(field), min = lo.to_string(), max = hi.to_string())),
    }
}

impl MediaPage {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let m = current(cx);
        let values = [
            (Field::Prefix, m.image.name_prefix.clone(), Some("image".to_string())),
            (Field::Alt, m.image.alt_text.clone(), Some(t!("ins.image.alt_default"))),
            (Field::DocsFolder, m.library.docs_folder.clone(), Some(t!("mdmedia.lib.docs_placeholder"))),
            (Field::RecentMax, m.library.recent_max.to_string(), None),
            (Field::LogDays, m.diag.log_days.to_string(), None),
        ];
        let mut inputs = std::collections::BTreeMap::new();
        let mut subs = Vec::new();
        for (field, value, ph) in values {
            let input = cx.new(|cx| {
                let mut s = InputState::new(window, cx);
                if let Some(ph) = ph {
                    s = s.placeholder(ph);
                }
                s.set_value(value, window, cx);
                s
            });
            // 번역한 안내 글은 언어를 바꾸면 다시 건다(설정 창에서 언어를 바꾸는 동안 이 쪽이 열려 있다)
            let key = match field {
                Field::Alt => Some("ins.image.alt_default"),
                Field::DocsFolder => Some("mdmedia.lib.docs_placeholder"),
                _ => None,
            };
            if let Some(key) = key {
                lumi_shell::relocalize::track_placeholder(&input, key, window, cx);
            }
            subs.push(cx.subscribe(&input, move |this: &mut Self, input, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let text = input.read(cx).value().to_string();
                    this.apply(field, &text, cx);
                }
            }));
            inputs.insert(field, input);
        }
        Self { inputs, errors: Default::default(), switched: None, diag_only: false, _subs: subs }
    }


    fn apply(&mut self, field: Field, text: &str, cx: &mut Context<Self>) {
        let v = text.trim().to_string();
        let r: Result<(), String> = match field {
            Field::Prefix => {
                update(cx, move |m| m.image.name_prefix = v.clone());
                Ok(())
            }
            Field::Alt => {
                update(cx, move |m| m.image.alt_text = v.clone());
                Ok(())
            }
            Field::DocsFolder => {
                if v.is_empty() || std::path::Path::new(&v).is_dir() {
                    update(cx, move |m| m.library.docs_folder = v.clone());
                    Ok(())
                } else {
                    Err(t!("mdmedia.lib.docs_missing"))
                }
            }
            Field::RecentMax => parse_in(&v, 1usize, RECENT_MAX, "mdmedia.lib.recent_max").map(|n| {
                update(cx, move |m| m.library.recent_max = n);
                cx.defer(lumi_shell::refresh_menus);
            }),
            Field::LogDays => parse_in(&v, 1usize, 365, "mdmedia.diag.log_days").map(|n| update(cx, move |m| m.diag.log_days = n)),
        };
        match r {
            Ok(()) => {
                self.errors.remove(&field);
            }
            Err(e) => {
                self.errors.insert(field, e);
            }
        }
        cx.notify();
    }

    fn row(&self, label: String, field: Field, short: bool, cx: &App) -> Div {
        let input = Input::new(&self.inputs[&field]).small();
        let body = if short { h_flex().child(div().w(LabelWidth::Short.px(cx)).flex_none().child(input)) } else { h_flex().child(div().flex_1().child(input)) };
        v_flex()
            .child(dialog_kit::field_row(label, LabelWidth::Long, body, cx))
            .when_some(self.errors.get(&field).cloned(), |d, e| d.child(dialog_kit::error_text(e, cx)))
    }
}

impl Render for MediaPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let m = current(cx);
        let (dir, mode) = config_location();
        // 고르기는 설정 창 공용 드롭다운(고른 것만 색을 채운 단추 묶음 대신)
        let level_now = LEVELS.iter().copied().find(|lv| m.diag.log_level == *lv).unwrap_or("info");
        let weak = cx.weak_entity();
        let level_btns = crate::ext::settings_ui::pick_dropdown(
            "mdmedia-lv",
            level_now,
            LEVELS.iter().map(|lv| (*lv, SharedString::from(*lv))).collect(),
            move |lv, _, cx| {
                update(cx, move |m| m.diag.log_level = lv.to_string());
                let _ = weak.update(cx, |_, cx| cx.notify());
            },
            cx,
        );
        let weak_math = cx.weak_entity();
        let gap = dialog_kit::row_gap(cx);
        let files = v_flex()
            .gap(gap)
            .child(dialog_kit::group(t!("mdmedia.image.section"), cx))
            .child(Checkbox::new("mdmedia-paste-dl").small().label(t!("mdmedia.image.paste_download")).checked(m.image.paste_download).on_click(
                cx.listener(|_, on: &bool, _, cx| {
                    let on = *on;
                    update(cx, move |m| m.image.paste_download = on);
                    cx.notify();
                }),
            ))
            .child(self.row(t!("mdmedia.image.alt"), Field::Alt, false, cx))
            .child(self.row(t!("mdmedia.image.prefix"), Field::Prefix, true, cx))
            .child(dialog_kit::field_row(
                t!("mdmedia.export.math"),
                LabelWidth::Long,
                crate::ext::settings_ui::pick_dropdown(
                    "mdmedia-math",
                    m.export.math,
                    [(md_studio_export::math_bake::MathMode::Image, "mdmedia.export.math_image"), (md_studio_export::math_bake::MathMode::Tex, "mdmedia.export.math_tex")]
                        .into_iter()
                        .map(|(mode, key)| (mode, SharedString::from(t!(key))))
                        .collect(),
                    move |mode, _, cx| {
                        update(cx, move |m| m.export.math = mode);
                        let _ = weak_math.update(cx, |_, cx| cx.notify());
                    },
                    cx,
                ),
                cx,
            ))

            .child(dialog_kit::group(t!("mdmedia.lib.section"), cx))
            .child(self.row(t!("mdmedia.lib.docs_folder"), Field::DocsFolder, false, cx))
            .child(self.row(t!("mdmedia.lib.recent_max"), Field::RecentMax, true, cx))
            .child(dialog_kit::field_row(
                t!("mdmedia.lib.config_folder"),
                LabelWidth::Long,
                dialog_kit::hint_text(format!("{} · {}", dir.as_ref().map(|d| d.display().to_string()).unwrap_or_else(|| "—".into()), mode), cx),
                cx,
            ))
            .child({
                // 폴더 열기 · 갈래 바꾸기(갈 곳을 단추 글에 미리 적는다 — 원본). 바꿀 수 없으면 잠그고 까닭을 툴팁에
                let plan = user_folder_plan();
                let label = match &plan {
                    Ok(p) if p.to_portable => t!("mdmedia.lib.switch_to", mode = t!("mdmedia.lib.mode_portable")),
                    _ => t!("mdmedia.lib.switch_to", mode = t!("mdmedia.lib.mode_installed")),
                };
                let tip = match &plan {
                    Ok(_) => t!("mdmedia.lib.switch_hint"),
                    Err(e) => e.clone(),
                };
                let dir2 = dir.clone();
                h_flex()
                    .gap_2()
                    .child(gpui_kit::component::button::Button::new("mdmedia-open-config").small().outline().label(t!("mdmedia.lib.open_folder")).disabled(dir.is_none()).on_click(
                        move |_, _, cx| {
                            if let Some(d) = &dir2 {
                                cx.open_with_system(d);
                            }
                        },
                    ))
                    .child(
                        gpui_kit::component::button::Button::new("mdmedia-switch-config")
                            .small()
                            .outline()
                            .label(label)
                            .tooltip(tip)
                            .disabled(plan.is_err() || self.switched.is_some())
                            .on_click(cx.listener(|p, _, window, cx| p.switch_user_folder(window, cx))),
                    )
            })
            .when_some(self.switched.clone(), |d, m| d.child(dialog_kit::hint_text(m, cx)));
        let diag = v_flex()
            .gap(gap)
            .child(dialog_kit::group(t!("mdmedia.diag.section"), cx))
            // 진단 로그 남기기(원본 `diagLog`) — 끄면 다음 실행부터 줄을 쓰지 않는다
            .child(Checkbox::new("mdmedia-diag-log").small().label(t!("mdp15.diag.log")).checked(m.diag.log).on_click(cx.listener(|_, on: &bool, _, cx| {
                let on = *on;
                update(cx, move |m| m.diag.log = on);
                cx.notify();
            })))
            .child(dialog_kit::field_row(t!("mdmedia.diag.level"), LabelWidth::Long, level_btns, cx))
            .child(self.row(t!("mdmedia.diag.log_days"), Field::LogDays, true, cx))
            .child(dialog_kit::hint_text(t!("mdmedia.diag.next_run"), cx))
            // 크래시 증거·동의·기록 폴더(6차 A, `src/system_prefs.rs`)
            .child(crate::system_prefs::crash_rows(cx));
        if self.diag_only { diag } else { files }
    }
}

#[cfg(test)]
mod tests {
    // gpui_kit::* 의 test 매크로가 아니라 표준 #[test]
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn toml_sections_and_defaults() {
        let m: MediaPrefs = toml_edit::de::from_str("[image]\nname_prefix = \"pic\"\n[library]\nrecent_max = 3\n").unwrap();
        assert_eq!(m.image.name_prefix, "pic");
        assert!(!m.image.paste_download, "웹 그림 받기는 기본 끔");
        assert_eq!(m.library.recent_max, 3);
        assert_eq!(m.diag.log_level, "info");
    }
}
