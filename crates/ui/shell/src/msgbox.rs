//! 표준 메시지 상자(Windows `MessageBox` 관례, 2026-11-07 사용자 결정 "메시지 박스도 표준화… 윈도우 스타일로").
//!
//! 모양(docs/24 '표준 메시지 상자(msgbox)'):
//!
//! ```text
//! ┌ 제목 ──────────────────────────────────┐  ← 대화상자 캡션바(제목)
//! │ [아이콘]  본문 (여러 줄, 줄바꿈)          │  ← 큰 아이콘(32, UI 글꼴 비례) + 본문 + 보조 설명(흐린 작은 글씨)
//! ├──────────────────────────────────────────┤  ← 단추 띠: 위 구분선 + 캡션과 같은 바탕
//! │                    [예(Y)] [아니요(N)] [취소] │  ← 오른쪽 정렬, 같은 높이·같은 폭(dialog_kit::ButtonRow)
//! └──────────────────────────────────────────┘
//! ```
//!
//! 규칙:
//! - **단추 순서는 한국식 긍정 → 부정**(docs/32 '단추 순서'): 넘긴 차례대로 왼쪽부터 놓되 [`Role::Cancel`] 단추는 늘 맨 오른쪽.
//! - **기본 단추**: 처음 초점(포커스 링)을 받고 초점이 단추 밖일 때 Enter 가 누르는 단추. 따로 정하지 않으면 첫 단추.
//!   **[`Role::Danger`] 단추는 기본 단추가 될 수 없다** — 정해도 위험하지 않은 첫 단추(보통 취소)로 바뀐다(docs/32 'P1 안전':
//!   Enter 로 파괴하지 않는다. 파괴는 마우스·Tab → Enter·Space).
//! - **Enter = 초점이 있는 단추**(처음엔 기본 단추). ←/→ 로 단추 사이를 옮긴다.
//! - **Esc = 취소 단추**([`Role::Cancel`] 중 첫 것). 취소 단추가 없으면 **맨 오른쪽(마지막) 단추**다
//!   (예: [확인] → 확인, [예][아니요] → 아니요). 캡션 × 는 두지 않는다 — Tab 이 단추 사이만 돈다(예전 확인 대화상자와 같은 차례).
//! - **접근 키**: 단추 이름의 `&` 다음 글자(`예(&Y)`, `&Retry`, 메뉴와 같은 표기 — `lumi_menu::parse_mnemonic`). 글자만 또는
//!   Alt+글자로 누른다. 같은 상자 안에서 겹치면 앞 단추만 갖는다. **위험 단추에는 접근 키를 주지 않는다**(실수로 파괴하지 않게).
//! - 바깥 누르기로 닫지 않는다. F1 문맥(`Help…`)은 필수다.
//! - 제목·본문·단추 이름은 그릴 때마다 번역한다(열린 채 언어를 바꾸면 따라온다 — 빌더 안 번역 규칙).
//!
//! ```ignore
//! use lumi_shell::msgbox::{self, Buttons, MsgBox, MsgKind};
//! msgbox::ask_cancel("HelpFiles", || t!("doc.save_prompt.title"), move || t!("doc.save_prompt.one", name = n.clone()), window, cx,
//!     move |choice, window, cx| match choice {
//!         msgbox::YES => save(window, cx),
//!         msgbox::NO => discard(window, cx),
//!         _ => {}
//!     });
//! ```
//!
//! **TaskDialog 확장(2026-11-14, docs/91)**: 주 지시문·본문·자세히 보기·확인 체크·라디오·명령 링크·푸터·자동 닫힘·성공/방패
//! 아이콘을 같은 빌더에 더했다([`task`] 모듈, 별칭 [`TaskDialog`], 결과 [`TaskResult`]). 쓰지 않으면 예전과 같다.
//! 폭은 새 요소까지 재서 맞춘다([`Fit`]).
//!
//! 파괴 확인은 [`confirm_destructive`](새 코드) 또는 [`crate::confirm::open_destructive`](예전 호출처, 경고 대화상자 꼴 —
//! 같은 아이콘·단추 띠를 [`alert_chrome`]·[`band`]로 받는다)를 쓴다.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, Size, WindowExt as _,
    button::Button,
    dialog::AlertDialog,
    menu::lumi_menu::{mnemonic_label, parse_mnemonic},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_theme::layout;

use crate::dialog_kit::{self, ButtonRow, DialogWidth};

// ── 표준 단추 ID ─────────────────────────────────────────────────────────────

pub const OK: &str = "ok";
pub const CANCEL: &str = "cancel";
pub const YES: &str = "yes";
pub const NO: &str = "no";
pub const RETRY: &str = "retry";
pub const IGNORE: &str = "ignore";
pub const CLOSE: &str = "close";

/// 표준 단추 이름(지금 언어, `&` 접근 키 표기 포함). 모르는 ID 면 ID 그대로.
pub fn standard_label(id: &str) -> String {
    match id {
        OK => t!("msgbox.ok"),
        CANCEL => t!("msgbox.cancel"),
        YES => t!("msgbox.yes"),
        NO => t!("msgbox.no"),
        RETRY => t!("msgbox.retry"),
        IGNORE => t!("msgbox.ignore"),
        CLOSE => t!("msgbox.close"),
        other => other.to_string(),
    }
}

// ── 종류·역할 ────────────────────────────────────────────────────────────────

/// 아이콘 종류(Windows `MB_ICON*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsgKind {
    /// 아이콘 없음.
    None,
    /// 알림(파란 i).
    Info,
    /// 질문(파란 ?): 저장 확인·고르기.
    Question,
    /// 경고(노란 삼각형): 되돌릴 수 없는 일·파괴 확인.
    Warning,
    /// 오류(빨간 ×).
    Error,
    /// 성공(초록 ✓) — TaskDialog 확장(2026-11-14).
    Success,
    /// 방패(보안·권한이 필요한 일, Windows `TD_SHIELD_ICON`) — TaskDialog 확장(2026-11-14).
    Shield,
}

impl MsgKind {
    pub fn icon(self) -> Option<Lucide> {
        match self {
            Self::None => None,
            Self::Info => Some(Lucide::Info),
            Self::Question => Some(Lucide::CircleQuestionMark),
            Self::Warning => Some(Lucide::TriangleAlert),
            Self::Error => Some(Lucide::CircleX),
            Self::Success => Some(Lucide::CircleCheck),
            Self::Shield => Some(Lucide::ShieldCheck),
        }
    }

    pub fn color(self, cx: &App) -> Hsla {
        let t = cx.theme();
        match self {
            Self::None | Self::Info | Self::Question | Self::Shield => t.info,
            Self::Warning => t.warning,
            Self::Error => t.danger,
            Self::Success => t.success,
        }
    }
}

/// 단추 역할(모양·자리·Enter/Esc 규칙).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// 주 동작(주색 단추).
    Primary,
    /// 되돌릴 수 없는 동작(빨강). 기본 단추가 될 수 없고 접근 키가 없다.
    Danger,
    /// 보통 단추(테두리): '저장 안 함'·'아니요' 같은 대안.
    Neutral,
    /// 취소(테두리, 맨 오른쪽, Esc).
    Cancel,
}

type Text = Rc<dyn Fn() -> String>;
type Act = Rc<dyn Fn(&mut Window, &mut App)>;
type OnResult = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// 단추 하나.
#[derive(Clone)]
pub struct MsgButton {
    id: SharedString,
    label: Text,
    role: Role,
    tooltip: Option<Text>,
    selector: Option<SharedString>,
    on_click: Option<Act>,
    countdown: bool,
    disabled: bool,
}

impl MsgButton {
    /// `label`은 그릴 때마다 불린다(빌더 안 번역). `&` 다음 글자가 접근 키다.
    pub fn new(id: impl Into<SharedString>, label: impl Fn() -> String + 'static, role: Role) -> Self {
        Self { id: id.into(), label: Rc::new(label), role, tooltip: None, selector: None, on_click: None, countdown: true, disabled: false }
    }

    /// 위험 단추의 2단계 확인(카운트다운)을 끈다 — 되돌리기 쉬운 '저위험' 확인에만(예: 단축키 바꾸기).
    pub fn no_countdown(mut self) -> Self {
        self.countdown = false;
        self
    }

    /// 단추를 끈다(보이되 누를 수 없다 — 클릭·Enter·Space·접근 키 모두 무시). 예: 검사에 실패한 항목이 있는 권한 허용 단추.
    /// Esc 는 꺼진 단추를 고르지 않게 취소 역할 단추에는 쓰지 않는다.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// 이 단추가 누를 때 카운트다운을 거치는가(위험 단추이고 [`Self::no_countdown`]을 부르지 않았다).
    pub fn has_countdown(&self) -> bool {
        self.role == Role::Danger && self.countdown
    }

    /// 표준 단추([`OK`]·[`CANCEL`]·[`YES`] …, 이름은 [`standard_label`]).
    pub fn standard(id: &'static str, role: Role) -> Self {
        Self::new(id, move || standard_label(id), role)
    }

    /// 이 단추를 눌렀을 때만 하는 일([`MsgBox::on_result`]보다 먼저 불린다).
    pub fn on_click(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    pub fn tooltip(mut self, text: impl Fn() -> String + 'static) -> Self {
        self.tooltip = Some(Rc::new(text));
        self
    }

    /// 시험 선택자(`debug_bounds`). 기본 `msgbox-<id>`.
    pub fn selector(mut self, selector: impl Into<SharedString>) -> Self {
        self.selector = Some(selector.into());
        self
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn role(&self) -> Role {
        self.role
    }
}

/// 단추 모음(Windows `MB_OK` …). 순서는 한국식 긍정 → 부정.
#[derive(Clone)]
pub enum Buttons {
    /// [확인]
    Ok,
    /// [확인] [취소]
    OkCancel,
    /// [예] [아니요]
    YesNo,
    /// [예] [아니요] [취소]
    YesNoCancel,
    /// [다시 시도] [취소]
    RetryCancel,
    /// 직접(`(id, 이름, 역할)` — [`MsgButton::new`]).
    Custom(Vec<MsgButton>),
}

impl Buttons {
    pub fn into_vec(self) -> Vec<MsgButton> {
        use MsgButton as B;
        match self {
            Self::Ok => vec![B::standard(OK, Role::Primary)],
            Self::OkCancel => vec![B::standard(OK, Role::Primary), B::standard(CANCEL, Role::Cancel)],
            Self::YesNo => vec![B::standard(YES, Role::Primary), B::standard(NO, Role::Neutral)],
            Self::YesNoCancel => {
                vec![B::standard(YES, Role::Primary), B::standard(NO, Role::Neutral), B::standard(CANCEL, Role::Cancel)]
            }
            Self::RetryCancel => vec![B::standard(RETRY, Role::Primary), B::standard(CANCEL, Role::Cancel)],
            Self::Custom(v) => v,
        }
    }
}

// ── 순서·기본·Esc·접근 키(GPUI 없이 계산, 시험 대상) ─────────────────────────

/// 화면 차례: 넘긴 차례대로, 다만 취소 역할은 맨 오른쪽(그 안에서는 넘긴 차례).
pub fn display_order(roles: &[Role]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..roles.len()).filter(|&i| roles[i] != Role::Cancel).collect();
    order.extend((0..roles.len()).filter(|&i| roles[i] == Role::Cancel));
    order
}

/// 기본 단추(화면 차례의 번호가 아니라 넘긴 번호). `requested`가 위험 단추면 무시한다.
/// 없으면 화면 차례에서 위험하지 않은 첫 단추, 모두 위험하면 마지막 단추.
pub fn default_index(roles: &[Role], requested: Option<usize>) -> usize {
    if let Some(r) = requested.filter(|&r| r < roles.len() && roles[r] != Role::Danger) {
        return r;
    }
    let order = display_order(roles);
    order.iter().copied().find(|&i| roles[i] != Role::Danger).or_else(|| order.last().copied()).unwrap_or(0)
}

/// Esc 가 고르는 단추: 첫 취소 단추, 없으면 화면 맨 오른쪽 단추.
pub fn escape_index(roles: &[Role]) -> usize {
    let order = display_order(roles);
    order.iter().copied().find(|&i| roles[i] == Role::Cancel).or_else(|| order.last().copied()).unwrap_or(0)
}

/// 단추마다 접근 키(소문자). 위험 단추는 없음, 겹치면 화면 차례 앞 단추만.
pub fn access_keys(labels: &[String], roles: &[Role]) -> Vec<Option<char>> {
    let mut keys = vec![None; labels.len()];
    let mut taken = Vec::new();
    for i in display_order(roles) {
        if roles[i] == Role::Danger {
            continue;
        }
        if let Some((_, k)) = parse_mnemonic(&labels[i]).1
            && !taken.contains(&k)
        {
            taken.push(k);
            keys[i] = Some(k);
        }
    }
    keys
}

/// `&` 표기를 뺀 이름(접근 키를 쓰지 않을 때 보일 글).
fn plain(label: &str) -> String {
    parse_mnemonic(label).0
}

// ── 치수 ─────────────────────────────────────────────────────────────────────

/// 큰 아이콘(UI 13px 일 때 32, Windows 메시지 상자 아이콘과 같은 크기).
pub fn icon_size(cx: &App) -> Pixels {
    px(layout::scale(lumi_theme::ui_font_size(cx).as_f32(), 32.))
}

/// 상자 안쪽 좌우·위 여백(13px 일 때 16 = 포크 대화상자 기본). 단추 띠는 이만큼 바깥으로 늘여 가장자리까지 채운다.
pub fn pad(cx: &App) -> Pixels {
    px(layout::scale(lumi_theme::ui_font_size(cx).as_f32(), 16.))
}

/// 아이콘–본문 틈(12).
pub fn icon_gap(cx: &App) -> Pixels {
    dialog_kit::group_gap(cx)
}

fn icon_el(kind: MsgKind, cx: &App) -> Option<AnyElement> {
    kind.icon().map(|name| {
        div()
            .flex_none()
            .debug_selector(|| "msgbox-icon".to_string())
            .child(Icon::from(name).with_size(Size::Size(icon_size(cx))).text_color(kind.color(cx)))
            .into_any_element()
    })
}

/// 단추 띠: 위 구분선(캡션 아래 선과 같은 색) + 캡션과 같은 바탕, 상자 좌우·아래 가장자리까지(`pad`만큼 바깥으로).
/// 대화상자는 좌우 여백 `pad`, 아래 여백 0 이어야 한다([`alert_chrome`]·[`MsgBox::open`]이 맞춘다).
pub fn band(row: ButtonRow, cx: &App) -> Div {
    band_with(row, None, cx)
}

/// [`band`] + 아래 칸(푸터 문구·푸터 쪽 자세히 보기, TaskDialog). 두 칸 사이는 같은 색 1px 선.
fn band_with(row: ButtonRow, extra: Option<AnyElement>, cx: &App) -> Div {
    let p = pad(cx);
    let radius = (cx.theme().radius_lg - layout::LINE).max(Pixels::ZERO);
    let line = cx.theme().title_bar_border;
    v_flex()
        .debug_selector(|| "msgbox-band".to_string())
        .ml(-p)
        .mr(-p)
        .bg(cx.theme().title_bar)
        .border_t_1()
        .border_color(line)
        .rounded_b(radius)
        .child(div().px(p).py(layout::gap_md(cx)).child(row))
        .when_some(extra, |c, e| c.child(div().px(p).py(layout::gap_md(cx)).border_t_1().border_color(line).child(e)))
}

/// 경고 대화상자(`AlertDialog`)에 메시지 상자 모양을 입힌다: 큰 아이콘, 보통 글자색 본문, 여백(캡션 × 는 두지 않는다).
/// 꼬리는 [`band`]로 넣는다. [`crate::confirm::open_destructive`]가 쓴다.
pub fn alert_chrome(alert: AlertDialog, kind: MsgKind, cx: &App) -> AlertDialog {
    let p = pad(cx);
    let alert = alert.pt(p).pl(p).pr(p).pb(Pixels::ZERO).message_layout(icon_gap(cx), icon_size(cx));
    match icon_el(kind, cx) {
        Some(icon) => alert.icon(icon),
        None => alert,
    }
}

// ── 위험 단추 카운트다운(2단계 확인) ─────────────────────────────────────────

/// 설정 `[confirm] danger_countdown_secs`(기본 5, 0 = 끔)를 읽어 둔 값(또는 앱·시험이 정한 값).
struct DangerCountdown(u32);

impl Global for DangerCountdown {}

/// 기본 카운트다운 초.
pub const DEFAULT_COUNTDOWN_SECS: u32 = 5;
/// 카운트다운 초 상한(설정이 이보다 크면 줄인다).
pub const MAX_COUNTDOWN_SECS: u32 = 30;

/// 위험 단추 카운트다운 초(0 = 끔). 처음 부를 때 설정 파일의 `[confirm] danger_countdown_secs`를 한 번 읽어 둔다.
/// 셸 설정 구조체(`ShellPrefs`)에 넣지 않은 까닭: SQLStudio 앱 설정이 이미 `[confirm]` 표를 쓴다 — 두 구조체가 같은 표를
/// 가지면(flatten) 저장 때 겹친다. 그래서 파일 글에서 이 키만 읽는다. 파일을 고치면 다시 시작해야 반영된다.
/// 값이 없거나 틀리면 기본 5, 상한 30.
pub fn danger_countdown_secs(cx: &mut App) -> u32 {
    if let Some(d) = cx.try_global::<DangerCountdown>() {
        return d.0;
    }
    let path = if cx.has_global::<crate::prefs::PrefsGlobal>() { crate::prefs_path(cx) } else { None };
    let secs = path.and_then(|p| std::fs::read_to_string(p).ok()).map_or(DEFAULT_COUNTDOWN_SECS, |text| countdown_from_toml(&text));
    cx.set_global(DangerCountdown(secs));
    secs
}

/// 설정 글에서 `[confirm] danger_countdown_secs`(없거나 틀리면 기본 5, 상한 30).
/// 셸 의존을 늘리지 않으려고 TOML 전체를 해석하지 않고 `[confirm]` 표 안의 `danger_countdown_secs = 정수` 한 줄만 본다
/// (주석·공백 허용, 인라인 표·점 표기 `confirm.danger_countdown_secs`는 읽지 않는다).
pub fn countdown_from_toml(text: &str) -> u32 {
    let mut in_confirm = false;
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') {
            in_confirm = line.trim_start_matches('[').trim_end_matches(']').trim() == "confirm";
            continue;
        }
        if !in_confirm {
            continue;
        }
        if let Some((k, v)) = line.split_once('=')
            && k.trim() == "danger_countdown_secs"
        {
            return match v.trim().replace('_', "").parse::<i64>() {
                Ok(n) if n >= 0 => n.min(MAX_COUNTDOWN_SECS as i64) as u32,
                _ => DEFAULT_COUNTDOWN_SECS,
            };
        }
    }
    DEFAULT_COUNTDOWN_SECS
}

/// 카운트다운 초를 정한다(시험·앱). 0 = 끔.
pub fn set_danger_countdown_secs(cx: &mut App, secs: u32) {
    cx.set_global(DangerCountdown(secs.min(MAX_COUNTDOWN_SECS)));
}

/// 무장한 위험 단추 글: `삭제 (5)`.
pub fn countdown_label(label: &str, left: u32) -> String {
    format!("{label} ({left})")
}

/// 위험 단추 하나의 2단계 확인 상태. 첫 누르기 = 무장(남은 초를 1초마다 줄인다), 무장 중 누르기 = 실행,
/// 0 이 되면 저절로 풀린다(= 취소, 실행 안 함). 타이머는 이 값(과 모든 사본)이 없어지거나 [`Self::disarm`]하면 멈춘다 —
/// 대화상자가 닫히면 그 그리기 함수(사본을 쥔 것)가 사라지므로 누수가 없다.
#[derive(Clone, Default)]
pub struct DangerArm {
    left: Rc<Cell<u32>>,
    task: Rc<RefCell<Option<Task<()>>>>,
}

impl DangerArm {
    /// 무장 중이면 남은 초.
    pub fn left(&self) -> Option<u32> {
        Some(self.left.get()).filter(|n| *n > 0)
    }

    /// 무장을 푼다(타이머도 멈춘다).
    pub fn disarm(&self) {
        self.left.set(0);
        self.task.borrow_mut().take();
    }

    /// 누르기. 실행해야 하면 `true`(무장 중이었거나 카운트다운이 꺼짐), 이번에 무장했으면 `false`.
    pub fn press(&self, window: &mut Window, cx: &mut App) -> bool {
        let secs = danger_countdown_secs(cx);
        if secs == 0 || self.left().is_some() {
            self.disarm();
            return true;
        }
        self.left.set(secs);
        let left = self.left.clone();
        let task = window.spawn(cx, async move |cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let n = left.get().saturating_sub(1);
                left.set(n);
                let _ = cx.update(|window, _| window.refresh());
                if n == 0 {
                    break;
                }
            }
        });
        *self.task.borrow_mut() = Some(task);
        window.refresh();
        false
    }
}

// ── 빌더 ─────────────────────────────────────────────────────────────────────

/// 메시지 상자 빌더. [`MsgBox::new`]·[`MsgBox::task`] 또는 도우미([`info`]·[`warning`]·[`error`]·[`question`]·[`confirm`]·[`ask`]·
/// [`ask_cancel`]·[`confirm_destructive`])로 만든다. Windows TaskDialog 수준 요소(주 지시문·자세히 보기·확인 체크·라디오·
/// 명령 링크·푸터·자동 닫힘)는 [`task`] 모듈의 빌더 메서드다 — [`TaskDialog`]는 같은 형의 다른 이름(docs/91).
pub struct MsgBox {
    help: &'static str,
    kind: MsgKind,
    title: Text,
    message: Text,
    detail: Option<Text>,
    buttons: Vec<MsgButton>,
    /// 단추를 직접 정했는가(명령 링크만 두고 단추를 정하지 않으면 기본 [확인] 대신 [취소] 하나).
    buttons_set: bool,
    default: Option<SharedString>,
    /// `None` = 내용에 맞춰 폭을 정한다(Windows TaskDialog 처럼, [`fit_px`]).
    width: Option<DialogWidth>,
    on_result: Option<OnResult>,
    task: task::Parts,
}

/// Windows TaskDialog 에 대응하는 이름. [`MsgBox`]와 같은 빌더다(`TaskDialog::task(..)`로 시작하면 읽기 좋다).
pub type TaskDialog = MsgBox;

impl MsgBox {
    /// `help`: F1 문맥(`Help…`, 필수). `title`·`message`는 그릴 때마다 불린다. 단추 기본은 [`Buttons::Ok`].
    /// `message`는 TaskDialog 의 본문(content)이다 — 빈 글이면 본문 줄을 그리지 않는다.
    pub fn new(
        help: &'static str,
        kind: MsgKind,
        title: impl Fn() -> String + 'static,
        message: impl Fn() -> String + 'static,
    ) -> Self {
        dialog_kit::check_help_context(help);
        Self {
            help,
            kind,
            title: Rc::new(title),
            message: Rc::new(message),
            detail: None,
            buttons: Buttons::Ok.into_vec(),
            buttons_set: false,
            default: None,
            width: None,
            on_result: None,
            task: task::Parts::default(),
        }
    }

    /// 본문 아래 보조 설명(흐린 작은 글씨, 한 줄 권장).
    pub fn detail(mut self, detail: impl Fn() -> String + 'static) -> Self {
        self.detail = Some(Rc::new(detail));
        self
    }

    pub(crate) fn detail_rc(mut self, detail: Option<Rc<dyn Fn() -> String>>) -> Self {
        self.detail = detail;
        self
    }

    pub fn buttons(mut self, buttons: Buttons) -> Self {
        self.buttons = buttons.into_vec();
        self.buttons_set = true;
        self
    }

    /// 기본 단추 ID(처음 초점·초점 밖 Enter). 위험 단추면 무시된다([`default_index`]). 명령 링크 ID 도 된다.
    pub fn default_button(mut self, id: impl Into<SharedString>) -> Self {
        self.default = Some(id.into());
        self
    }

    /// 폭을 고정한다(기본은 내용에 맞춤).
    pub fn width(mut self, width: DialogWidth) -> Self {
        self.width = Some(width);
        self
    }

    /// 단추(또는 명령 링크)를 고르면(Esc 포함) 그 ID 로 불린다. 대화상자는 이미 닫혔다.
    /// 확인 체크·라디오 선택까지 받으려면 [`Self::on_task_result`].
    pub fn on_result(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_result = Some(Rc::new(f));
        self
    }

    /// 연다. 기본 단추(명령 링크만 있고 기본을 정하지 않았으면 첫 명령 링크)에 초점을 준다.
    /// 돌려준 손잡이의 초점 핸들·카운트다운은 단추 차례(넘긴 차례)대로다(시험·특수 초점용).
    pub fn open(self, window: &mut Window, cx: &mut App) -> MsgBoxHandle {
        let MsgBox { help, kind, title, message, detail, mut buttons, buttons_set, default, width, on_result, task } = self;
        if !buttons_set && !task.links.is_empty() {
            buttons = vec![MsgButton::standard(CANCEL, Role::Cancel)];
        }
        assert!(!buttons.is_empty(), "메시지 상자에는 단추가 하나 이상 있어야 한다");
        let roles: Vec<Role> = buttons.iter().map(|b| b.role).collect();
        let requested = default.as_ref().and_then(|d| buttons.iter().position(|b| &b.id == d));
        let default_ix = default_index(&roles, requested);
        let escape_ix = escape_index(&roles);
        let focus: Rc<Vec<FocusHandle>> = Rc::new(buttons.iter().map(|_| cx.focus_handle()).collect());
        let arms: Vec<DangerArm> = buttons.iter().map(|_| DangerArm::default()).collect();
        let rt = task::Runtime::new(&task, &buttons, default.as_ref(), requested.is_some(), cx);
        let state = Rc::new(State { buttons, on_result, focus: focus.clone(), default_ix, arms: arms.clone(), kind, message, detail, task, rt });
        state.start_timer(window, cx);

        let s_open = state.clone();
        window.open_dialog(cx, move |d, window, cx| {
            let state = &s_open;
            let p = pad(cx);
            let (s_ok, s_cancel, s_body, s_band) = (state.clone(), state.clone(), state.clone(), state.clone());
            d.key_context(help)
                .w(match width {
                    Some(w) => w.px(cx),
                    None => state.fit_width(window, cx),
                })
                .pt(p)
                .pl(p)
                .pr(p)
                .pb(Pixels::ZERO)
                .title(title())
                // 캡션 × 는 두지 않는다: 단추 사이 Tab 차례가 예전 확인 대화상자와 같게(×가 있으면 마지막 단추 뒤 Tab 이 ×로 간다)
                .close_button(false)
                .overlay_closable(false)
                .child(state.body(window, cx).on_key_down(move |ev, window, cx| {
                    if s_body.key(ev, window, cx) {
                        cx.stop_propagation();
                    }
                }))
                .footer({
                    let row = state.button_row(window, cx);
                    // 키: ←/→ 단추 옮기기, ↑/↓ 라디오·명령 링크, Space, 접근 키(글자 또는 Alt+글자)
                    band_with(row, state.band_extra(window, cx), cx).on_key_down(move |ev, window, cx| {
                        if s_band.key(ev, window, cx) {
                            cx.stop_propagation();
                        }
                    })
                })
                // Enter = 초점이 있는 단추·명령 링크(자세히 보기에 있으면 접기/펼치기, 그 밖이면 기본 단추)
                .on_ok(move |_, window, cx| {
                    s_ok.enter(window, cx);
                    false
                })
                // Esc = 취소 단추(없으면 맨 오른쪽 단추)
                .on_cancel(move |_, window, cx| {
                    s_cancel.finish(escape_ix, window, cx);
                    false
                })
        });
        match state.rt.default_link {
            Some(i) => state.rt.link_focus[i].focus(window, cx),
            None => {
                if let Some(f) = focus.get(default_ix) {
                    f.focus(window, cx);
                }
            }
        }
        MsgBoxHandle {
            focus: focus.as_ref().clone(),
            arms,
            links: state.rt.link_focus.clone(),
            radios: state.rt.radio_focus.clone(),
            expander: state.rt.expander_focus.clone(),
            state: Rc::downgrade(&state),
        }
    }
}

/// 연 메시지 상자의 손잡이(시험·특수 초점용). 단추 차례(넘긴 차례)대로.
pub struct MsgBoxHandle {
    pub focus: Vec<FocusHandle>,
    /// 단추마다 카운트다운 상태(위험 단추가 아니면 늘 풀림).
    pub arms: Vec<DangerArm>,
    /// 명령 링크마다 초점 핸들(넘긴 차례).
    pub links: Vec<FocusHandle>,
    /// 라디오 묶음 초점 핸들(라디오가 없으면 쓰이지 않는다).
    pub radios: FocusHandle,
    /// 「자세히 보기」 초점 핸들(자세히 보기가 없으면 쓰이지 않는다).
    pub expander: FocusHandle,
    state: std::rc::Weak<State>,
}

impl MsgBoxHandle {
    /// 열려 있는 동안 확인 체크 상태(닫혔으면 `None`).
    pub fn verified(&self) -> Option<bool> {
        self.state.upgrade().map(|s| s.rt.verified.get())
    }

    /// 열려 있는 동안 고른 라디오 ID.
    pub fn radio(&self) -> Option<SharedString> {
        self.state.upgrade().and_then(|s| s.radio_id())
    }

    /// 열려 있는 동안 자세히 보기가 펼쳐졌는가.
    pub fn expanded(&self) -> Option<bool> {
        self.state.upgrade().map(|s| s.rt.open.get())
    }

    /// 자동 닫힘까지 남은 초(없거나 닫혔으면 `None`).
    pub fn timeout_left(&self) -> Option<u32> {
        self.state.upgrade().and_then(|s| s.rt.timeout_ix.map(|_| s.rt.timeout_left.get()))
    }
}

/// 내용 맞춤 폭의 재료(UI 13px 기준 규칙: 아이콘 + 가장 긴 글줄 + 좌우 여백, 단추 띠가 들어갈 만큼은 보장,
/// [최소 340, 최대 560] 안). 긴 글은 최대 폭에서 줄을 바꾸고 높이는 내용을 따른다.
#[derive(Default)]
pub(crate) struct Fit {
    /// 큰 아이콘이 있는가.
    pub icon: bool,
    /// 아이콘 오른쪽 글 칸에서 가장 넓은 줄(지시문·본문·보조 설명·라디오).
    pub text: f32,
    /// 단추 띠 왼쪽(자세히 보기·확인 체크) 폭.
    pub band_left: f32,
    /// 단추 수.
    pub buttons: usize,
    /// 푸터 줄(아이콘 열과 상관없이 상자 폭 전체를 쓴다).
    pub footer: f32,
    /// 최대 폭으로(명령 링크).
    pub max: bool,
}

/// [`Fit`] → 폭.
pub(crate) fn fit_px(fit: &Fit, cx: &App) -> Pixels {
    let ui_f = lumi_theme::ui_font_size(cx).as_f32();
    let (lo, hi) = (layout::scale(ui_f, 340.0), layout::scale(ui_f, 560.0));
    if fit.max {
        return px(hi);
    }
    let p = f32::from(pad(cx));
    let gap = f32::from(layout::gap_md(cx));
    let icon = if fit.icon { f32::from(icon_size(cx)) + f32::from(icon_gap(cx)) } else { 0.0 };
    let bw = f32::from(layout::dialog_button_w(cx));
    let mut row = fit.buttons as f32 * bw + fit.buttons.saturating_sub(1) as f32 * gap;
    if fit.band_left > 0.0 {
        row += fit.band_left + gap;
    }
    // 글 폭 + 여유(글자 끝에 닿지 않게)
    let room = layout::scale(ui_f, 16.0);
    let content = p * 2.0 + icon + fit.text + room;
    let want = content.max(row + p * 2.0).max(fit.footer + p * 2.0 + room);
    px(want.clamp(lo, hi).round())
}

/// 글 한 덩이에서 가장 넓은 줄의 폭(px).
pub(crate) fn text_w(text: &str, size: Pixels, weight: FontWeight, window: &mut Window, cx: &App) -> f32 {
    let mut font = gpui::font(cx.theme().font_family.clone());
    font.weight = weight;
    text.lines()
        .map(|l| {
            let run = gpui::TextRun { len: l.len(), font: font.clone(), color: gpui::Hsla::default(), background_color: None, underline: None, strikethrough: None };
            f32::from(window.text_system().shape_line(l.to_string().into(), size, &[run], None).width())
        })
        .fold(0.0, f32::max)
}

/// 본문 글 하나짜리 상자의 맞춤 폭(예전 경고 대화상자 꼴 파괴 확인 [`crate::confirm::open_destructive`]가 쓴다).
pub(crate) fn fit_message_width(kind: MsgKind, message: &str, buttons: usize, window: &mut Window, cx: &App) -> Pixels {
    let text = text_w(message, lumi_theme::ui_font_size(cx), FontWeight::NORMAL, window, cx);
    fit_px(&Fit { icon: kind.icon().is_some(), text, buttons, ..Fit::default() }, cx)
}

struct State {
    buttons: Vec<MsgButton>,
    on_result: Option<OnResult>,
    focus: Rc<Vec<FocusHandle>>,
    default_ix: usize,
    /// 단추마다 카운트다운(위험 단추만 쓴다).
    arms: Vec<DangerArm>,
    kind: MsgKind,
    message: Text,
    detail: Option<Text>,
    /// TaskDialog 요소(정한 것)와 실행 상태.
    task: task::Parts,
    rt: task::Runtime,
}

impl State {
    fn focused(&self, window: &Window) -> Option<usize> {
        self.focus.iter().position(|f| f.is_focused(window))
    }

    /// 단추 누르기(클릭·Enter·Space·접근 키). 카운트다운 단추는 첫 누르기에 무장만 하고, 무장 중 다시 누르면 실행한다.
    fn press(&self, ix: usize, window: &mut Window, cx: &mut App) {
        if self.buttons.get(ix).is_some_and(|b| b.disabled) {
            return;
        }
        if self.buttons.get(ix).is_some_and(MsgButton::has_countdown) && !self.arms[ix].press(window, cx) {
            return;
        }
        self.finish(ix, window, cx);
    }

    /// 대화상자를 닫고(엔터티를 빌리지 않은 채) 그 단추의 일과 결과 콜백을 부른다. 무장한 카운트다운은 모두 푼다.
    fn finish(&self, ix: usize, window: &mut Window, cx: &mut App) {
        self.close(task::Pick::Button(ix), window, cx);
    }

    fn button_row(self: &Rc<Self>, window: &mut Window, cx: &mut App) -> ButtonRow {
        let labels: Vec<String> = self.buttons.iter().map(|b| (b.label)()).collect();
        let roles: Vec<Role> = self.buttons.iter().map(|b| b.role).collect();
        let keys = self.mnemonics().buttons;
        let mut row = dialog_kit::alert_button_row(cx);
        if let Some(left) = self.band_left(window, cx) {
            row = row.left(left);
        }
        for ix in display_order(&roles) {
            let b = &self.buttons[ix];
            let label = &labels[ix];
            let selector: SharedString = b.selector.clone().unwrap_or_else(|| format!("msgbox-{}", b.id).into());
            let s = self.clone();
            let mut button = Button::new(ElementId::Name(selector.clone()))
                .debug_selector(move || selector.to_string())
                .with_focus_handle(&self.focus[ix])
                .accessibility_label(plain(label))
                .disabled(b.disabled)
                .on_click(move |_, window, cx| s.press(ix, window, cx));
            let armed = if b.has_countdown() { self.arms[ix].left() } else { None };
            let timed = (self.rt.timeout_ix == Some(ix)).then(|| self.rt.timeout_left.get()).filter(|n| *n > 0);
            button = match (armed, timed) {
                (Some(n), _) | (None, Some(n)) => button.label(countdown_label(&plain(label), n)),
                (None, None) if keys[ix].is_some() => button.child(mnemonic_label(label, true)),
                (None, None) => button.label(plain(label)),
            };
            if armed.is_some() {
                button = button.tooltip(t!("msgbox.countdown_tip"));
            } else if timed.is_some() {
                button = button.tooltip(t!("msgbox.timeout_tip"));
            } else if let Some(tip) = &b.tooltip {
                button = button.tooltip(tip());
            }
            // 단추는 색으로 채우지 않는다(2026-11-12 사용자: 표준 방식) — 모두 보통 단추, 기본 단추만 강조색 테두리.
            // 위험한 동작은 색이 아니라 아이콘·글·카운트다운으로 알린다
            button = match b.role {
                Role::Primary => button.outline().border_color(cx.theme().primary),
                Role::Danger | Role::Neutral | Role::Cancel => button.outline(),
            };
            if armed.is_some() {
                // 무장 중: 위험 색 테두리
                button = button.border_color(cx.theme().danger);
            }
            row = if b.role == Role::Cancel { row.cancel(button) } else { row.other(button) };
        }
        row
    }
}

// ── 도우미 ───────────────────────────────────────────────────────────────────

type Result3 = dyn Fn(&str, &mut Window, &mut App);

fn simple(
    help: &'static str,
    kind: MsgKind,
    title: impl Fn() -> String + 'static,
    message: impl Fn() -> String + 'static,
) -> MsgBox {
    MsgBox::new(help, kind, title, message)
}

/// 알림 [확인].
pub fn info(help: &'static str, title: impl Fn() -> String + 'static, message: impl Fn() -> String + 'static, window: &mut Window, cx: &mut App) {
    simple(help, MsgKind::Info, title, message).open(window, cx);
}

/// 경고 [확인].
pub fn warning(help: &'static str, title: impl Fn() -> String + 'static, message: impl Fn() -> String + 'static, window: &mut Window, cx: &mut App) {
    simple(help, MsgKind::Warning, title, message).open(window, cx);
}

/// 오류 [확인].
pub fn error(help: &'static str, title: impl Fn() -> String + 'static, message: impl Fn() -> String + 'static, window: &mut Window, cx: &mut App) {
    simple(help, MsgKind::Error, title, message).open(window, cx);
}

/// 질문 [확인] [취소] — `on_ok`는 확인일 때만.
pub fn question(
    help: &'static str,
    title: impl Fn() -> String + 'static,
    message: impl Fn() -> String + 'static,
    window: &mut Window,
    cx: &mut App,
    on_ok: impl Fn(&mut Window, &mut App) + 'static,
) {
    simple(help, MsgKind::Question, title, message)
        .buttons(Buttons::OkCancel)
        .on_result(move |c, window, cx| {
            if c == OK {
                on_ok(window, cx)
            }
        })
        .open(window, cx);
}

/// 확인 [확인] [취소](경고 아이콘) — `on_ok`는 확인일 때만. 되돌릴 수 없는 일이면 [`confirm_destructive`].
pub fn confirm(
    help: &'static str,
    title: impl Fn() -> String + 'static,
    message: impl Fn() -> String + 'static,
    window: &mut Window,
    cx: &mut App,
    on_ok: impl Fn(&mut Window, &mut App) + 'static,
) {
    simple(help, MsgKind::Warning, title, message)
        .buttons(Buttons::OkCancel)
        .on_result(move |c, window, cx| {
            if c == OK {
                on_ok(window, cx)
            }
        })
        .open(window, cx);
}

/// 질문 [예] [아니요] — 결과 [`YES`]·[`NO`](Esc = 아니요).
pub fn ask(
    help: &'static str,
    title: impl Fn() -> String + 'static,
    message: impl Fn() -> String + 'static,
    window: &mut Window,
    cx: &mut App,
    on_result: impl Fn(&str, &mut Window, &mut App) + 'static,
) {
    simple(help, MsgKind::Question, title, message).buttons(Buttons::YesNo).on_result(on_result).open(window, cx);
}

/// 질문 [예] [아니요] [취소] — 결과 [`YES`]·[`NO`]·[`CANCEL`](Esc).
pub fn ask_cancel(
    help: &'static str,
    title: impl Fn() -> String + 'static,
    message: impl Fn() -> String + 'static,
    window: &mut Window,
    cx: &mut App,
    on_result: impl Fn(&str, &mut Window, &mut App) + 'static,
) {
    let f: Rc<Result3> = Rc::new(on_result);
    simple(help, MsgKind::Question, title, message)
        .buttons(Buttons::YesNoCancel)
        .on_result(move |c, w, cx| f(c, w, cx))
        .open(window, cx);
}

/// 파괴 확인 [예(빨강)] [아니요](`action` 은 이제 화면에 쓰지 않는다 — 부르는 쪽을 깨지 않으려고 남긴 인자): 기본 초점 = 취소, Enter 는 초점 단추(처음엔 취소), 파괴는 마우스·Tab → Enter·Space,
/// 위험 단추에는 접근 키가 없다(docs/32 'P1 안전' 그대로). `action`은 동작 이름("삭제", "휴지통으로").
/// 단추 선택자는 `destructive-ok`·`destructive-cancel`(예전 [`crate::confirm::open_destructive`]와 같다).
pub fn confirm_destructive(
    help: &'static str,
    title: impl Fn() -> String + 'static,
    message: impl Fn() -> String + 'static,
    _action: impl Fn() -> String + 'static,
    window: &mut Window,
    cx: &mut App,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
) {
    MsgBox::new(help, MsgKind::Warning, title, message)
        .buttons(Buttons::Custom(vec![
            // 단추는 표준 이름 [예] [아니요](2026-11-13 사용자 — 전에는 동작 이름 「삭제」·「휴지통으로」). 위험 단추에는 접근 키를 두지 않는다
            MsgButton::new("destructive", || t!("common.yes"), Role::Danger).selector("destructive-ok").on_click(on_confirm),
            MsgButton::standard(NO, Role::Cancel).selector("destructive-cancel"),
        ]))
        .open(window, cx);
}

#[cfg(test)]
mod tests {
    // `use super::*`는 gpui 의 `test` 매크로까지 가져와 `#[test]`가 그것으로 풀린다
    use super::{Buttons, CANCEL, NO, OK, RETRY, Role, YES, access_keys, default_index, display_order, escape_index};

    const P: Role = Role::Primary;
    const D: Role = Role::Danger;
    const N: Role = Role::Neutral;
    const C: Role = Role::Cancel;

    #[test]
    fn 취소는_맨_오른쪽이고_나머지는_넘긴_차례() {
        assert_eq!(display_order(&[C, P, N]), [1, 2, 0]);
        assert_eq!(display_order(&[P, N, C]), [0, 1, 2]);
        assert_eq!(display_order(&[D, C]), [0, 1]);
    }

    #[test]
    fn 위험_단추는_기본_단추가_될_수_없다() {
        assert_eq!(default_index(&[D, C], None), 1);
        assert_eq!(default_index(&[D, C], Some(0)), 1, "위험을 기본으로 정해도 취소로");
        assert_eq!(default_index(&[P, N, C], None), 0);
        assert_eq!(default_index(&[P, N, C], Some(1)), 1);
        assert_eq!(default_index(&[D], None), 0, "모두 위험이면 마지막");
    }

    #[test]
    fn esc_는_취소_없으면_맨_오른쪽() {
        assert_eq!(escape_index(&[P, N, C]), 2);
        assert_eq!(escape_index(&[P, N]), 1, "[예][아니요] → 아니요");
        assert_eq!(escape_index(&[P]), 0, "[확인] → 확인");
        assert_eq!(escape_index(&[C, P]), 0);
    }

    #[test]
    fn 접근_키는_겹치지_않고_위험_단추엔_없다() {
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(access_keys(&l(&["예(&Y)", "아니요(&N)", "취소"]), &[P, N, C]), [Some('y'), Some('n'), None]);
        assert_eq!(access_keys(&l(&["&Save", "Don't &Save"]), &[P, N]), [Some('s'), None], "겹치면 앞 단추만");
        assert_eq!(access_keys(&l(&["&Delete", "취소"]), &[D, C]), [None, None]);
    }

    #[test]
    fn 표준_단추_모음() {
        let ids = |b: Buttons| b.into_vec().iter().map(|b| b.id().to_string()).collect::<Vec<_>>();
        assert_eq!(ids(Buttons::Ok), [OK]);
        assert_eq!(ids(Buttons::OkCancel), [OK, CANCEL]);
        assert_eq!(ids(Buttons::YesNo), [YES, NO]);
        assert_eq!(ids(Buttons::YesNoCancel), [YES, NO, CANCEL]);
        assert_eq!(ids(Buttons::RetryCancel), [RETRY, CANCEL]);
    }
}

#[path = "msgbox/task.rs"]
pub mod task;
pub use task::{CommandLink, MsgRadio, TaskResult};

#[path = "msgbox/quick.rs"]
pub mod quick;
pub use quick::{ask_message, confirm_message, show_error, show_error_detail, show_info, show_message, show_success, show_warning};

#[cfg(test)]
#[path = "tests/msgbox.rs"]
mod ui_tests;
