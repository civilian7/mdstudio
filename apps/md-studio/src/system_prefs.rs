//! 설정 「네트워크」 쪽과 남은 원본 설정 칸(6차 A). 원본 `LumiMD.Settings.Ui`:
//!
//! | 원본 칸 | 설정 키 | 쓰는 곳 |
//! |---|---|---|
//! | 프록시(Windows 설정 따르기·사용 안 함·직접 지정)·주소·우회·계정 | `[network] proxy`·`address`·`bypass`·`user` | `lumi_rest::set_process_proxy` — 웹 열기·웹 그림·스크립트 fetch·업데이트(모두 `lumi-rest`) |
//! | 프록시 암호 | OS 키 저장소 계정 `proxy-password`(설정 파일에 쓰지 않는다) | 같은 곳 |
//! | 크래시 증거·동의·기록 폴더 | `[crash] minidumps`·`keep`·`notify` | 미니덤프 감시(`lumi_diag::minidump`, **이 PC 에만 — 보내지 않는다**), 다음 시작 알림·동의 |
//! | 확대 상한·확대 비율 기억 | 셸 `[appearance] zoom_max_percent`·`remember_zoom` | `lumi-shell` 확대·축소 |
//! | 미니 도구 모음 표시 | `[nav] context_bar` | 떠 있는 문맥 도구(`src/context_bar.rs`, 보기 메뉴와 같은 값) |
//!
//! 원본과 다른 점(정직하게):
//! - 「크래시 보고 서버 전송에 동의」는 없다 — lumiStudio 진단은 로컬만(docs/16 결정, 업로드 서버 없음). 대신 미니덤프를 남길지 묻는다.
//! - 프록시 「Windows 설정 따르기」는 고정 프록시(레지스트리 `ProxyServer`·`ProxyOverride`)와 환경 변수만. 자동 구성 스크립트(PAC·WPAD)와
//!   Windows 통합 인증(NTLM·Kerberos, 원본은 계정을 비우면 로그인 계정으로 인증)은 없다 — 계정이 필요한 프록시는 「직접 지정」 + 계정·암호(Basic).
//! - AI 연결(`lumi-ai`)은 따로 reqwest 를 쓰며 OS 프록시 설정을 그대로 따른다(「직접 지정」은 AI 에는 안 걸린다).
//! - 프록시를 켜도 사설 주소 검사(SSRF)는 남는다: 프록시로 보낼 요청은 보내기 전에 이 PC 에서 이름을 풀어 검사한다(`lumi-rest` `proxy.rs`).
//!
//! Git 경로 칸(`[git] path`)은 2026-11-13 Git 기능과 함께 없앴다(사용자 결정). 옛 설정 파일의 `[git]` 은 읽을 때 무시된다.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _,
    button::Button,
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputEvent, InputState},
    notification::Notification,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth, LabelWidth};
use serde::{Deserialize, Serialize};

/// 프록시 암호 키 저장소 계정.
pub(crate) const PROXY_PASSWORD_ACCOUNT: &str = "proxy-password";

// ───────────────────────── 설정 ─────────────────────────

/// `[network] proxy`.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ProxyChoice {
    /// OS 설정 따르기(원본 기본·권장).
    #[default]
    System,
    /// 사용 안 함.
    Direct,
    /// 직접 지정.
    Manual,
}

/// `[network]`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub(crate) struct NetworkPrefs {
    pub proxy: ProxyChoice,
    /// `host:port`(직접 지정).
    pub address: String,
    /// 우회 목록(`;`): `<local>;*.company.com;10.*`.
    pub bypass: String,
    /// 프록시 계정(비면 인증 없음). 암호는 키 저장소.
    pub user: String,
}

/// `[crash] minidumps`.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MinidumpChoice {
    /// 남기고, 처음 남긴 뒤 다음 시작 때 계속 남길지 묻는다.
    #[default]
    Ask,
    On,
    Off,
}

/// `[crash]` 비정상 종료 진단(SQLStudio 와 같은 키, 로컬만).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct CrashPrefs {
    pub minidumps: MinidumpChoice,
    /// 남길 미니덤프 수(1~100).
    pub keep: usize,
    /// 다음 시작 때 지난 비정상 종료를 알린다.
    pub notify: bool,
}

impl Default for CrashPrefs {
    fn default() -> Self {
        Self { minidumps: MinidumpChoice::Ask, keep: 10, notify: true }
    }
}

impl CrashPrefs {
    pub fn keep_count(&self) -> usize {
        self.keep.clamp(1, 100)
    }
}

/// 6차 A 설정(`Prefs` 에 펴서 넣는다): `[network]`·`[crash]`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub(crate) struct SystemPrefs {
    pub network: NetworkPrefs,
    pub crash: CrashPrefs,
}

pub(crate) fn current(cx: &App) -> SystemPrefs {
    lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.system.clone()).unwrap_or_default()
}

fn update(cx: &mut App, f: impl Fn(&mut SystemPrefs) + 'static) {
    lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| f(&mut p.system));
}

// ───────────────────────── 프록시 ─────────────────────────

/// 설정 + 키 저장소 암호 → `lumi-rest` 프록시.
pub(crate) fn proxy_settings(n: &NetworkPrefs, password: Option<String>) -> lumi_rest::ProxySettings {
    lumi_rest::ProxySettings {
        mode: match n.proxy {
            ProxyChoice::System => lumi_rest::ProxyMode::System,
            ProxyChoice::Direct => lumi_rest::ProxyMode::Direct,
            ProxyChoice::Manual => lumi_rest::ProxyMode::Manual,
        },
        address: n.address.trim().to_string(),
        bypass: n.bypass.trim().to_string(),
        user: n.user.trim().to_string(),
        password: if n.user.trim().is_empty() { String::new() } else { password.unwrap_or_default() },
    }
}

/// 프로세스 프록시를 지금 설정으로 건다(시작할 때·칸을 바꿀 때). 「직접 지정」인데 주소가 틀리면 프록시 없이(알림은 설정 칸이 한다).
pub(crate) fn apply_network(cx: &App) {
    // 사내 프록시의 Windows 통합 인증(NTLM/Kerberos 자동 통과): 앱 안 로컬 중계기가 대신 협상한다(Windows 만, 인증이 필요 없는
    // 프록시는 그대로 통과). SQLStudio 는 설정 칸이 있고, MDStudio 는 칸 없이 늘 켠다(사용자 결정 2026-11-04).
    lumi_rest::set_integrated_auth(true);
    let n = current(cx).network;
    let password = if n.proxy == ProxyChoice::Manual && !n.user.trim().is_empty() {
        crate::ext::secrets::get(PROXY_PASSWORD_ACCOUNT).unwrap_or_else(|e| {
            log::warn!("프록시 암호를 읽지 못함: {e}");
            None
        })
    } else {
        None
    };
    let s = proxy_settings(&n, password);
    if s.mode == lumi_rest::ProxyMode::Manual && lumi_rest::parse_proxy_address(&s.address).is_err() {
        lumi_rest::set_process_proxy(Some(lumi_rest::ProxySettings::default()));
        return;
    }
    lumi_rest::set_process_proxy(Some(s));
}

// ───────────────────────── 크래시 ─────────────────────────

static LOG_DIR: OnceLock<PathBuf> = OnceLock::new();
static CRASH_DIR: OnceLock<PathBuf> = OnceLock::new();

/// 진단 초기화 뒤 `main` 만 부른다. 앱 UI 시험은 정하지 않으므로 사용자 폴더를 읽지 않는다.
pub(crate) fn set_diag_dirs(log_dir: &Path, crash_dir: &Path) {
    let _ = LOG_DIR.set(log_dir.to_path_buf());
    let _ = CRASH_DIR.set(crash_dir.to_path_buf());
}

fn crash_dir() -> Option<PathBuf> {
    CRASH_DIR.get().cloned()
}

fn log_dir() -> Option<PathBuf> {
    LOG_DIR.get().cloned()
}

/// 미니덤프 감시를 백그라운드에서 켠다(`off` 면 아무 일도 없다). `main` 이 설정을 연 뒤 부른다.
pub(crate) fn start_monitor(prefs: &CrashPrefs) {
    let Some(dir) = crash_dir() else { return };
    if prefs.minidumps == MinidumpChoice::Off {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    lumi_diag::minidump::start_in_background(lumi_diag::minidump::MonitorOptions {
        exe,
        dump_dir: dir,
        keep: prefs.keep_count(),
        app_name: crate::APP_NAME.into(),
        app_version: env!("CARGO_PKG_VERSION").into(),
    });
}

fn open_dir(dir: &Path, cx: &mut App) {
    let _ = std::fs::create_dir_all(dir);
    cx.open_with_system(dir);
}

/// 주 창이 뜬 뒤: 지난 실행의 비정상 종료를 알린다(크래시 폴더를 정하지 않은 실행·알림 끔이면 아무 일도 없다).
pub(crate) fn notify_previous(window: &mut Window, cx: &mut App) {
    if let Some(dir) = crash_dir() {
        notify_previous_in(&dir, window, cx);
    }
}

/// [`notify_previous`]의 폴더 지정판(시험).
pub(crate) fn notify_previous_in(dir: &Path, window: &mut Window, cx: &mut App) {
    let prefs = current(cx).crash;
    let fresh = lumi_diag::crash_files::unnoticed(dir);
    if fresh.is_empty() {
        return;
    }
    lumi_diag::crash_files::prune_dumps(dir, prefs.keep_count());
    if let Err(e) = lumi_diag::crash_files::mark_noticed(dir) {
        log::warn!("크래시 알림 기록 실패: {e}");
    }
    let (reports, dumps) = (fresh.reports.len(), fresh.dumps.len());
    // 동의는 알림 설정과 상관없이 묻는다(덤프를 남긴 것을 알려야 하므로)
    if prefs.minidumps == MinidumpChoice::Ask && dumps > 0 {
        open_consent(dir.to_path_buf(), reports, dumps, window, cx);
        return;
    }
    if !prefs.notify {
        return;
    }
    let dir = dir.to_path_buf();
    window.push_notification(
        Notification::warning(t!("mdsys.crash.notice_message", reports = reports, dumps = dumps))
            .title(t!("mdsys.crash.notice_title"))
            .autohide(false)
            .on_click(move |_, _, cx| open_dir(&dir, cx)),
        cx,
    );
}

fn set_choice(choice: MinidumpChoice, cx: &mut App) {
    update(cx, move |s| s.crash.minidumps = choice);
}

/// 동의 대화상자: 미니덤프를 계속 남길지. Enter = 계속 남기기, Esc = 나중에(다음 덤프 때 다시 묻는다).
fn open_consent(dir: PathBuf, reports: usize, dumps: usize, window: &mut Window, cx: &mut App) {
    let form = dialog_kit::form_dialog("HelpSettings", || t!("mdsys.crash.consent_title").into()).width(DialogWidth::M).on_submit(|_, cx| {
        set_choice(MinidumpChoice::On, cx);
        true
    });
    let keep = form.submitter();
    form.open(window, cx, move |d, _, cx| {
        let (dir_open, dir_delete) = (dir.clone(), dir.clone());
        d.child(
            v_flex()
                .gap(dialog_kit::row_gap(cx))
                .child(div().whitespace_normal().child(t!("mdsys.crash.consent_message", reports = reports, dumps = dumps)))
                .child(dialog_kit::hint_text(t!("mdsys.crash.consent_hint"), cx))
                .child(
                    dialog_kit::button_row_with_left(
                        Button::new("mdsys-crash-open").outline().label(t!("mdsys.crash.open_folder")).on_click(move |_, _, cx| open_dir(&dir_open, cx)),
                        cx,
                    )
                    .ok(keep.button("mdsys-crash-on", t!("common.yes")))
                    .cancel(Button::new("mdsys-crash-off").outline().label(t!("common.no")).on_click(move |_, window, cx| {
                        set_choice(MinidumpChoice::Off, cx);
                        let n = lumi_diag::crash_files::delete_dumps(&dir_delete);
                        log::info!("미니덤프 {n}개를 지움(동의 거둠)");
                        window.close_dialog(cx);
                    })),
                ),
        )
    });
}

/// 설정 「파일·그림·인쇄 › 진단」 아래 칸: 미니덤프(묻기·남기기·남기지 않기)·보관 수·다음 시작 알림·기록/크래시 폴더 열기.
pub(crate) fn crash_rows(cx: &App) -> Div {
    let c = current(cx).crash;
    // 고르기는 설정 창 공용 드롭다운(고른 것만 색을 채운 단추 묶음 대신)
    let dumps = crate::ext::settings_ui::pick_dropdown(
        "mdsys-crash-dumps",
        c.minidumps,
        vec![
            (MinidumpChoice::Ask, SharedString::from(t!("mdsys.crash.ask"))),
            (MinidumpChoice::On, SharedString::from(t!("mdsys.crash.on"))),
            (MinidumpChoice::Off, SharedString::from(t!("mdsys.crash.off"))),
        ],
        |v, window, cx| {
            set_choice(v, cx);
            window.refresh();
        },
        cx,
    );
    let keeps = crate::ext::settings_ui::pick_dropdown(
        "mdsys-crash-keep",
        c.keep_count(),
        [3usize, 10, 30, 100].into_iter().map(|n| (n, SharedString::from(n.to_string()))).collect(),
        |n, window, cx| {
            update(cx, move |s| s.crash.keep = n);
            window.refresh();
        },
        cx,
    );
    let (logs, crashes) = (log_dir(), crash_dir());
    v_flex()
        .gap(dialog_kit::row_gap(cx))
        .child(dialog_kit::field_row(
            t!("mdsys.crash.minidumps"),
            LabelWidth::Long,
            dumps,
            cx,
        ))
        .child(dialog_kit::field_row(t!("mdsys.crash.keep"), LabelWidth::Long, keeps, cx))
        .child(Checkbox::new("mdsys-crash-notify").small().label(t!("mdsys.crash.notify")).checked(c.notify).on_click(|on: &bool, window, cx| {
            let on = *on;
            update(cx, move |s| s.crash.notify = on);
            window.refresh();
        }))
        .child(dialog_kit::hint_text(t!("mdsys.crash.hint"), cx))
        .child(
            h_flex()
                .gap_2()
                .child(Button::new("mdsys-open-logs").small().outline().label(t!("mdsys.crash.open_logs")).disabled(logs.is_none()).on_click(move |_, _, cx| {
                    if let Some(d) = &logs {
                        open_dir(d, cx);
                    }
                }))
                .child(Button::new("mdsys-open-crash").small().outline().label(t!("mdsys.crash.open_folder")).disabled(crashes.is_none()).on_click(move |_, _, cx| {
                    if let Some(d) = &crashes {
                        open_dir(d, cx);
                    }
                })),
        )
}

// ───────────────────────── 확대·미니 도구 모음·나누기 칸 ─────────────────────────

/// 설정 「일반 › 글꼴」 아래: 확대 상한(%)·확대 비율 기억(셸 `[appearance]`).
pub(crate) fn zoom_rows(cx: &App) -> Div {
    let a = lumi_shell::shell_prefs(cx).appearance.clone();
    let caps = crate::ext::settings_ui::pick_dropdown(
        "mdsys-zoom-cap",
        a.zoom_max_percent,
        [0u32, 150, 200, 300].into_iter().map(|pct| (pct, SharedString::from(if pct == 0 { t!("mdsys.zoom.no_cap") } else { format!("{pct}%") }))).collect(),
        |pct, window, cx| {
            lumi_shell::update_shell_prefs(cx, |p| p.appearance.zoom_max_percent = pct);
            window.refresh();
        },
        cx,
    );
    v_flex()
        .gap(dialog_kit::row_gap(cx))
        .child(dialog_kit::field_row(t!("mdsys.zoom.max"), LabelWidth::Long, caps, cx))
        .child(Checkbox::new("mdsys-zoom-remember").small().label(t!("mdsys.zoom.remember")).checked(a.remember_zoom).on_click(|on: &bool, window, cx| {
            let on = *on;
            lumi_shell::update_shell_prefs(cx, |p| {
                p.appearance.remember_zoom = on;
                // 켜면 확대 전 크기는 필요 없다(지금 크기를 기억)
                if on {
                    p.appearance.zoom_home = None;
                }
            });
            window.refresh();
        }))
}

/// 설정 「편집기 › 표시」 아래: 미니 도구 모음 표시.
pub(crate) fn editor_rows(cx: &App) -> Div {
    let mini = lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.nav.context_bar).unwrap_or(true);
    v_flex()
        .gap(dialog_kit::row_gap(cx))
        .child(Checkbox::new("mdsys-mini-toolbar").small().label(t!("mdsys.editor.mini_toolbar")).checked(mini).on_click(|on: &bool, window, cx| {
            let on = *on;
            lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| p.nav.context_bar = on);
            lumi_shell::refresh_menus(cx);
            window.refresh();
        }))
}

// ───────────────────────── 「네트워크」 쪽 ─────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Field {
    Address,
    Bypass,
    User,
    Password,
}

/// 설정 대화상자의 「네트워크」 쪽.
pub(crate) struct SystemPage {
    inputs: std::collections::BTreeMap<Field, Entity<InputState>>,
    errors: std::collections::BTreeMap<Field, String>,
    /// 키 저장소 암호 상태 글(저장됨·지움·실패).
    password_note: Option<String>,
    _subs: Vec<Subscription>,
}

impl SystemPage {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let s = current(cx);
        let has_password = matches!(crate::ext::secrets::get(PROXY_PASSWORD_ACCOUNT), Ok(Some(_)));
        let values = [
            (Field::Address, s.network.address.clone(), Some("proxy.company.com:8080".to_string()), false),
            (Field::Bypass, s.network.bypass.clone(), Some("<local>;*.company.com;10.*".to_string()), false),
            (Field::User, s.network.user.clone(), None, false),
            (Field::Password, String::new(), Some(if has_password { t!("mdsys.net.password_saved") } else { String::new() }), true),
        ];
        let mut inputs = std::collections::BTreeMap::new();
        let mut subs = Vec::new();
        for (field, value, ph, masked) in values {
            let input = cx.new(|cx| {
                let mut st = InputState::new(window, cx).masked(masked);
                if let Some(ph) = ph.filter(|p| !p.is_empty()) {
                    st = st.placeholder(ph);
                }
                st.set_value(value, window, cx);
                st
            });
            // 번역한 안내 글(저장된 비밀번호 표시)은 언어를 바꾸면 다시 건다
            if field == Field::Password && has_password {
                lumi_shell::relocalize::track_placeholder(&input, "mdsys.net.password_saved", window, cx);
            }
            if field != Field::Password {
                subs.push(cx.subscribe(&input, move |this: &mut Self, input, ev: &InputEvent, cx| {
                    if matches!(ev, InputEvent::Change) {
                        let text = input.read(cx).value().to_string();
                        this.apply(field, &text, cx);
                    }
                }));
            }
            inputs.insert(field, input);
        }
        Self { inputs, errors: Default::default(), password_note: None, _subs: subs }
    }

    fn apply(&mut self, field: Field, text: &str, cx: &mut Context<Self>) {
        let v = text.trim().to_string();
        let r: Result<(), String> = match field {
            Field::Address => {
                let bad = !v.is_empty() && lumi_rest::parse_proxy_address(&v).is_err();
                update(cx, move |s| s.network.address = v.clone());
                if bad { Err(t!("mdsys.net.address_invalid")) } else { Ok(()) }
            }
            Field::Bypass => {
                update(cx, move |s| s.network.bypass = v.clone());
                Ok(())
            }
            Field::User => {
                update(cx, move |s| s.network.user = v.clone());
                Ok(())
            }
            Field::Password => Ok(()),
        };
        match r {
            Ok(()) => {
                self.errors.remove(&field);
            }
            Err(e) => {
                self.errors.insert(field, e);
            }
        }
        if matches!(field, Field::Address | Field::Bypass | Field::User) {
            apply_network(cx);
        }
        cx.notify();
    }

    fn set_mode(&mut self, mode: ProxyChoice, cx: &mut Context<Self>) {
        update(cx, move |s| s.network.proxy = mode);
        apply_network(cx);
        cx.notify();
    }

    /// [암호 저장]: 칸 글을 키 저장소에(빈 칸이면 지운다). 설정 파일에는 쓰지 않는다.
    fn save_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.inputs[&Field::Password].clone();
        let pw = input.read(cx).value().to_string();
        let note = match crate::ext::secrets::set(PROXY_PASSWORD_ACCOUNT, &pw) {
            Ok(()) if pw.is_empty() => t!("mdsys.net.password_cleared"),
            Ok(()) => t!("mdsys.net.password_stored"),
            Err(e) => t!("mdsys.net.password_failed", error = e),
        };
        input.update(cx, |s, cx| s.set_value(String::new(), window, cx));
        self.password_note = Some(note);
        apply_network(cx);
        cx.notify();
    }

    fn row(&self, label: String, field: Field, cx: &App) -> Div {
        v_flex()
            .child(dialog_kit::field_row(label, LabelWidth::Long, Input::new(&self.inputs[&field]).small(), cx))
            .when_some(self.errors.get(&field).cloned(), |d, e| d.child(dialog_kit::error_text(e, cx)))
    }

}

impl Render for SystemPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = current(cx);
        let mode = s.network.proxy;
        let manual = mode == ProxyChoice::Manual;
        let weak = cx.weak_entity();
        let modes = crate::ext::settings_ui::pick_dropdown(
            "mdsys-proxy",
            mode,
            [(ProxyChoice::System, "mdsys.net.system"), (ProxyChoice::Direct, "mdsys.net.direct"), (ProxyChoice::Manual, "mdsys.net.manual")]
                .into_iter()
                .map(|(v, key)| (v, SharedString::from(t!(key))))
                .collect(),
            move |v, _, cx| {
                let _ = weak.update(cx, |p, cx| p.set_mode(v, cx));
            },
            cx,
        );
        let muted = cx.theme().muted_foreground;
        v_flex()
            .gap(dialog_kit::row_gap(cx))
            .child(dialog_kit::group_first(t!("mdsys.net.section"), cx))
            .child(dialog_kit::field_row(t!("mdsys.net.mode"), LabelWidth::Long, modes, cx))
            .child(div().when(!manual, |d| d.opacity(0.6)).child(
                v_flex()
                    .gap(dialog_kit::row_gap(cx))
                    .child(self.row(t!("mdsys.net.address"), Field::Address, cx))
                    .child(self.row(t!("mdsys.net.bypass"), Field::Bypass, cx))
                    .child(self.row(t!("mdsys.net.user"), Field::User, cx))
                    .child(dialog_kit::field_row(
                        t!("mdsys.net.password"),
                        LabelWidth::Long,
                        h_flex()
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&self.inputs[&Field::Password]).small()))
                            .child(Button::new("mdsys-proxy-pw-save").small().outline().label(t!("mdsys.net.password_save")).on_click(cx.listener(|p, _, window, cx| p.save_password(window, cx)))),
                        cx,
                    ))
                    .when_some(self.password_note.clone(), |d, n| d.child(div().text_color(muted).child(n))),
            ))
            .child(dialog_kit::hint_text(t!("mdsys.net.manual_hint"), cx))
    }
}

/// 시작할 때(처리기 등록): 프록시를 걸고, 주 창이 뜨면 지난 비정상 종료를 알린다.
pub(crate) fn register_handlers(cx: &mut App) {
    apply_network(cx);
    cx.defer(|cx| crate::with_window(cx, notify_previous));
    cx.defer(|cx| crate::with_window(cx, crate::whats_new::notify));
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn toml_sections_and_defaults() {
        let s: SystemPrefs = toml_edit::de::from_str("").unwrap();
        assert_eq!(s.network.proxy, ProxyChoice::System, "원본 기본: OS 설정 따르기");
        assert_eq!(s.crash, CrashPrefs::default());
        let s: SystemPrefs = toml_edit::de::from_str(
            "[network]\nproxy = \"manual\"\naddress = \"p:3128\"\nuser = \"kim\"\n[git]\npath = \"C:/git/bin/git.exe\"\n[crash]\nminidumps = \"off\"\nkeep = 0\n[editor_split]\nhandles = \"both\"\n",
        )
        .unwrap();
        assert_eq!((s.network.proxy, s.crash.minidumps, s.crash.keep_count()), (ProxyChoice::Manual, MinidumpChoice::Off, 1));
        // 예전 설정 파일의 `[editor_split] handles`·`[git] path`(제거된 칸)는 읽어도 무시된다
        assert!(!toml_edit::ser::to_string(&s).unwrap().contains("git"));
        // 암호는 계정이 있을 때만 넘긴다, 설정 파일에는 암호 칸이 없다
        let p = proxy_settings(&s.network, Some("pw".into()));
        assert_eq!((p.mode, p.user.as_str(), p.password.as_str()), (lumi_rest::ProxyMode::Manual, "kim", "pw"));
        let text = toml_edit::ser::to_string(&s).unwrap();
        assert!(!text.contains("password") && !text.contains("pw"), "{text}");
        let no_user = NetworkPrefs { user: String::new(), ..s.network.clone() };
        assert!(proxy_settings(&no_user, Some("pw".into())).password.is_empty());
    }
}
