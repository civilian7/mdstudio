//! 표준 메시지 상자 시험(`msgbox.rs`): 배치(아이콘·본문·단추 띠, 실제 그린 자리), 기본 단추 초점·Enter, Esc·× 규칙,
//! 단추 순서·같은 폭, 파괴 확인 규칙(기본 초점 = 취소), 접근 키, ←/→, 언어 전환, 긴 본문, F1 문맥, 래퍼(choice·confirm).

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{AnyWindowHandle, Bounds, Pixels, TestAppContext, VisualTestContext, px, size};
use gpui_kit::{AppContext as _, Context, IntoElement, Render, Styled as _, Window, div};
use serde::{Deserialize, Serialize};

use super::{Buttons, MsgBox, MsgButton, MsgKind, Role, YES, NO, CANCEL, OK, standard_label};
use crate::prefs::{HasShellPrefs, ShellPrefs};
use crate::{ActionRegistry, ShellConfig, WorkbenchParts};
use lumi_theme::layout;

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
struct MbPrefs {
    #[serde(flatten)]
    shell: ShellPrefs,
}

impl lumi_settings::Settings for MbPrefs {
    const APP_ID: &'static str = "lumi-shell-msgbox-test";
    const SCHEMA_VERSION: u32 = 1;
}

impl HasShellPrefs for MbPrefs {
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
        let d = std::env::temp_dir().join(format!("lumi-shell-mb-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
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
    log: Rc<RefCell<Vec<String>>>,
    _dir: TempDir,
}

fn start(cx: &mut TestAppContext) -> Harness {
    let dir = TempDir::new();
    let (store, _) = lumi_settings::SettingsStore::<MbPrefs>::open_at(&dir.0);
    let window = cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
        let mut reg = ActionRegistry::new();
        crate::register_standard(&mut reg).unwrap();
        crate::init(cx, ShellConfig::new("MbTest", "0.0.0"), reg, Box::new(store)).unwrap();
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
    let h = Harness { window, log: Rc::default(), _dir: dir };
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

fn bounds(cx: &mut TestAppContext, h: &Harness, sel: &'static str) -> Bounds<Pixels> {
    frame(cx, h);
    VisualTestContext::from_window(h.window, cx).debug_bounds(sel).unwrap_or_else(|| panic!("not on screen: {sel}"))
}

fn on_screen(cx: &mut TestAppContext, h: &Harness, sel: &'static str) -> bool {
    frame(cx, h);
    VisualTestContext::from_window(h.window, cx).debug_bounds(sel).is_some()
}

fn press(cx: &mut TestAppContext, h: &Harness, keys: &str) {
    VisualTestContext::from_window(h.window, cx).simulate_keystrokes(keys);
    frame(cx, h);
}

fn click(cx: &mut TestAppContext, h: &Harness, sel: &'static str) {
    let at = bounds(cx, h, sel).center();
    VisualTestContext::from_window(h.window, cx).simulate_click(at, gpui::Modifiers::none());
    frame(cx, h);
}

fn open(cx: &mut TestAppContext, h: &Harness, f: impl FnOnce(Rc<RefCell<Vec<String>>>, &mut Window, &mut gpui::App)) {
    let log = h.log.clone();
    cx.update_window(h.window, |_, window, cx| f(log, window, cx)).unwrap();
    frame(cx, h);
}

fn logged(h: &Harness) -> Vec<String> {
    h.log.borrow().clone()
}

fn dialogs(cx: &mut TestAppContext, h: &Harness) -> bool {
    on_screen(cx, h, "dialog-0")
}

fn yes_no_cancel(kind: MsgKind, message: &'static str) -> impl FnOnce(Rc<RefCell<Vec<String>>>, &mut Window, &mut gpui::App) {
    move |log, window, cx| {
        MsgBox::new("HelpFiles", kind, || "제목".into(), move || message.to_string())
            .buttons(Buttons::YesNoCancel)
            .on_result(move |c, _, _| log.borrow_mut().push(c.to_string()))
            .open(window, cx);
    }
}

/// 아이콘은 본문 왼쪽, 단추 띠는 본문 아래에서 상자 좌우·아래 가장자리까지, 단추는 [예][아니요][취소] 차례로 오른쪽 정렬·같은 크기.
#[gpui::test]
fn layout_icon_body_band_and_buttons(cx: &mut TestAppContext) {
    let h = start(cx);
    open(cx, &h, yes_no_cancel(MsgKind::Warning, "저장할까요?"));
    let dialog = bounds(cx, &h, "dialog-0");
    let icon = bounds(cx, &h, "msgbox-icon");
    let message = bounds(cx, &h, "msgbox-message");
    let band = bounds(cx, &h, "msgbox-band");
    let want_icon = cx.update(|cx| super::icon_size(cx));
    assert!((icon.size.width - want_icon).abs() < px(1.), "icon size {icon:?} vs {want_icon:?}");
    assert!(icon.right() <= message.left(), "icon left of the text: {icon:?} {message:?}");
    assert!(message.bottom() <= band.top(), "band under the body");
    assert!((band.left() - dialog.left()).abs() <= px(1.5) && (dialog.right() - band.right()).abs() <= px(1.5), "band spans the width: {band:?} in {dialog:?}");
    assert!((dialog.bottom() - band.bottom()).abs() <= px(1.5), "band reaches the bottom: {band:?} in {dialog:?}");
    let b: Vec<_> = ["msgbox-yes", "msgbox-no", "msgbox-cancel"].iter().map(|s| bounds(cx, &h, s)).collect();
    assert!(b[0].right() <= b[1].left() && b[1].right() <= b[2].left(), "order yes, no, cancel: {b:?}");
    let (bw, bh) = cx.update(|cx| (layout::dialog_button_w(cx), layout::dialog_button_h(cx)));
    for x in &b {
        assert!((x.size.width - b[0].size.width).abs() < px(0.5), "same width {b:?}");
        assert!(x.size.width >= bw - px(0.5), "min width");
        assert!((x.size.height - bh).abs() < px(0.5), "button height {x:?}");
        assert!(band.top() < x.top() && x.bottom() < band.bottom(), "buttons inside the band");
    }
    assert!(band.right() - b[2].right() < px(40.), "right aligned");
    let stack = cx.update_window(h.window, |_, window, _| format!("{:?}", window.context_stack())).unwrap();
    assert!(stack.contains("HelpFiles"), "F1 context: {stack}");
}

/// 기본 단추(처음엔 첫 단추)가 초점을 받고 Enter 가 그것을 누른다. 기본 단추를 바꾸면 그 단추.
#[gpui::test]
fn default_button_and_enter(cx: &mut TestAppContext) {
    let h = start(cx);
    open(cx, &h, yes_no_cancel(MsgKind::Question, "q"));
    press(cx, &h, "enter");
    assert_eq!(logged(&h), [YES]);
    assert!(!dialogs(cx, &h), "closed");
    open(cx, &h, |log, window, cx| {
        MsgBox::new("HelpFiles", MsgKind::Question, || "t".into(), || "q".into())
            .buttons(Buttons::YesNoCancel)
            .default_button(NO)
            .on_result(move |c, _, _| log.borrow_mut().push(c.to_string()))
            .open(window, cx);
    });
    press(cx, &h, "enter");
    assert_eq!(logged(&h), [YES, NO]);
}

/// Esc = 취소 단추, 취소가 없으면 맨 오른쪽 단추([예][아니요] → 아니요, [확인] → 확인).
#[gpui::test]
fn escape_rules(cx: &mut TestAppContext) {
    let h = start(cx);
    for (buttons, want) in [(Buttons::YesNoCancel, CANCEL), (Buttons::YesNo, NO), (Buttons::Ok, OK)] {
        open(cx, &h, move |log, window, cx| {
            MsgBox::new("HelpFiles", MsgKind::Info, || "t".into(), || "m".into())
                .buttons(buttons)
                .on_result(move |c, _, _| log.borrow_mut().push(c.to_string()))
                .open(window, cx);
        });
        press(cx, &h, "escape");
        assert_eq!(logged(&h).last().map(String::as_str), Some(want));
        assert!(!dialogs(cx, &h));
    }
}

/// 접근 키(글자·Alt+글자)와 ←/→ 단추 옮기기.
#[gpui::test]
fn access_keys_and_arrows(cx: &mut TestAppContext) {
    let h = start(cx);
    open(cx, &h, yes_no_cancel(MsgKind::Question, "q"));
    press(cx, &h, "n");
    assert_eq!(logged(&h), [NO]);
    open(cx, &h, yes_no_cancel(MsgKind::Question, "q"));
    press(cx, &h, "alt-y");
    assert_eq!(logged(&h), [NO, YES]);
    open(cx, &h, yes_no_cancel(MsgKind::Question, "q"));
    press(cx, &h, "right right enter");
    assert_eq!(logged(&h), [NO, YES, CANCEL], "→ twice from yes = cancel");
    open(cx, &h, yes_no_cancel(MsgKind::Question, "q"));
    press(cx, &h, "left enter");
    assert_eq!(logged(&h), [NO, YES, CANCEL, CANCEL], "← wraps from yes to cancel");
}

/// 파괴 확인 열기: 0 = 새 `MsgBox`(위험 단추), 1 = 예전 래퍼 `confirm::open_destructive_with_cancel`. 카운트다운 상태를 돌려준다.
fn open_danger(cx: &mut TestAppContext, h: &Harness, which: usize, no_countdown: bool) -> super::DangerArm {
    let log = h.log.clone();
    let arm = cx
        .update_window(h.window, move |_, window, cx| {
            let l2 = log.clone();
            if which == 0 {
                let mut danger = MsgButton::new("destructive", || "&Delete".into(), Role::Danger)
                    .selector("destructive-ok")
                    .on_click(move |_, _| l2.borrow_mut().push("run".into()));
                if no_countdown {
                    danger = danger.no_countdown();
                }
                let handle = MsgBox::new("HelpFiles", MsgKind::Warning, || "휴지통으로 보내기".into(), || "보낼까요?".into())
                    .buttons(Buttons::Custom(vec![danger, MsgButton::standard(CANCEL, Role::Cancel).selector("destructive-cancel")]))
                    .default_button("destructive")
                    .on_result(move |c, _, _| log.borrow_mut().push(c.to_string()))
                    .open(window, cx);
                handle.arms[0].clone()
            } else {
                crate::confirm::open_destructive_with_cancel(
                    "HelpFiles",
                    window,
                    cx,
                    |a, _, _| a.title("휴지통으로 보내기").description("보낼까요?"),
                    || "&Delete".into(),
                    move |_, _| l2.borrow_mut().push("run".into()),
                    move |_, _| log.borrow_mut().push(CANCEL.into()),
                )
                .countdown
            }
        })
        .unwrap();
    frame(cx, h);
    arm
}

fn ran(h: &Harness) -> bool {
    logged(h).iter().any(|l| l == "run")
}

/// 테스트 시계를 `secs`초 돌린다.
fn tick(cx: &mut TestAppContext, h: &Harness, secs: u64) {
    for _ in 0..secs {
        cx.executor().advance_clock(std::time::Duration::from_secs(1));
        frame(cx, h);
    }
}

/// 파괴 확인: 기본 초점 = 취소, Enter = 취소, 위험 단추엔 접근 키 없음, Tab → Enter 는 무장만(2단계), 무장 중 Enter = 실행.
/// 새 도우미와 예전 래퍼 둘 다.
#[gpui::test]
fn destructive_keeps_the_p1_rules(cx: &mut TestAppContext) {
    let h = start(cx);
    for i in 0..2 {
        h.log.borrow_mut().clear();
        open_danger(cx, &h, i, false);
        assert!(on_screen(cx, &h, "msgbox-band") && on_screen(cx, &h, "msgbox-icon"), "#{i}: standard look");
        let (ok, cancel) = (bounds(cx, &h, "destructive-ok"), bounds(cx, &h, "destructive-cancel"));
        assert!(ok.right() <= cancel.left(), "#{i}: [danger] [cancel]");
        press(cx, &h, "d");
        assert!(dialogs(cx, &h) && !ran(&h), "#{i}: no access key on danger");
        press(cx, &h, "enter");
        assert_eq!(logged(&h), [CANCEL], "#{i}: Enter = cancel (default focus)");
        assert!(!dialogs(cx, &h));
        h.log.borrow_mut().clear();
        let arm = open_danger(cx, &h, i, false);
        press(cx, &h, "tab enter");
        assert!(!ran(&h) && dialogs(cx, &h), "#{i}: first Tab → Enter only arms");
        assert_eq!(arm.left(), Some(5), "#{i}: armed with 5");
        press(cx, &h, "enter");
        assert!(ran(&h) && !dialogs(cx, &h), "#{i}: Enter while armed runs: {:?}", logged(&h));
        assert_eq!(arm.left(), None, "#{i}: disarmed after running");
    }
}

/// 카운트다운: 첫 클릭은 실행 안 함·글에 숫자·1초마다 줄어듦, 0 이 되면 풀려 실행 안 함, 다시 클릭(무장 중) = 실행,
/// 취소·Esc 는 무장 중에도 닫는다(타이머 멈춤).
#[gpui::test]
fn danger_countdown_arms_ticks_and_expires(cx: &mut TestAppContext) {
    let h = start(cx);
    for i in 0..2 {
        // 클릭 → 무장, 1초마다 감소, 0 이면 풀림(실행 안 함)
        h.log.borrow_mut().clear();
        let arm = open_danger(cx, &h, i, false);
        let narrow = bounds(cx, &h, "destructive-ok");
        click(cx, &h, "destructive-ok");
        assert!(!ran(&h) && dialogs(cx, &h), "#{i}: first click does not run");
        assert_eq!(arm.left(), Some(5));
        let wide = bounds(cx, &h, "destructive-ok");
        assert!(wide.size.width >= narrow.size.width, "#{i}: label grows with ' (5)'");
        tick(cx, &h, 1);
        assert_eq!(arm.left(), Some(4), "#{i}: 5 → 4 after a second");
        tick(cx, &h, 3);
        assert_eq!(arm.left(), Some(1));
        tick(cx, &h, 1);
        assert_eq!(arm.left(), None, "#{i}: expires at 0");
        assert!(!ran(&h) && dialogs(cx, &h), "#{i}: expiring cancels the run, dialog stays");
        // 다시 무장 → 다시 클릭 = 실행
        click(cx, &h, "destructive-ok");
        tick(cx, &h, 2);
        assert_eq!(arm.left(), Some(3));
        click(cx, &h, "destructive-ok");
        assert!(ran(&h) && !dialogs(cx, &h), "#{i}: second click while armed runs");
        // 무장 중 취소·Esc = 닫기(실행 안 함), 타이머 멈춤
        for close in ["cancel", "escape"] {
            h.log.borrow_mut().clear();
            let arm = open_danger(cx, &h, i, false);
            click(cx, &h, "destructive-ok");
            assert_eq!(arm.left(), Some(5));
            if close == "cancel" {
                click(cx, &h, "destructive-cancel");
            } else {
                press(cx, &h, "escape");
            }
            assert!(!ran(&h) && !dialogs(cx, &h), "#{i} {close}: closes without running");
            assert_eq!(arm.left(), None, "#{i} {close}: disarmed (timer stopped)");
            tick(cx, &h, 6);
            assert!(!ran(&h));
        }
    }
}

/// 설정 0 = 카운트다운 끔(예전처럼 한 번에 실행), `no_countdown` 단추도 한 번에 실행. 설정 글 읽기.
#[gpui::test]
fn countdown_off_runs_at_once(cx: &mut TestAppContext) {
    let h = start(cx);
    assert_eq!(super::countdown_from_toml("[confirm]\ndanger_countdown_secs = 0\n"), 0);
    assert_eq!(super::countdown_from_toml("[confirm]\ndanger_countdown_secs = 3\n"), 3);
    assert_eq!(super::countdown_from_toml("[confirm]\ndanger_countdown_secs = 999\n"), super::MAX_COUNTDOWN_SECS);
    assert_eq!(super::countdown_from_toml("[confirm]\nclose_editors_on_disconnect = \"ask\"\n"), 5, "SQLStudio [confirm] without the key");
    assert_eq!(super::countdown_from_toml("not toml ["), 5);
    assert_eq!(super::countdown_from_toml("[confirm] # x
 danger_countdown_secs = 2 # y
[other]
danger_countdown_secs = 9
"), 2);
    assert_eq!(super::countdown_from_toml("[other]
danger_countdown_secs = 9
"), 5, "other table");
    assert_eq!(super::countdown_label("삭제", 5), "삭제 (5)");
    assert_eq!(cx.update(|cx| super::danger_countdown_secs(cx)), 5, "default when the settings file has no key");
    // no_countdown 단추
    h.log.borrow_mut().clear();
    open_danger(cx, &h, 0, true);
    click(cx, &h, "destructive-ok");
    assert!(ran(&h) && !dialogs(cx, &h), "no_countdown: one click runs");
    // 설정 0
    cx.update(|cx| super::set_danger_countdown_secs(cx, 0));
    for i in 0..2 {
        h.log.borrow_mut().clear();
        open_danger(cx, &h, i, false);
        click(cx, &h, "destructive-ok");
        assert!(ran(&h) && !dialogs(cx, &h), "#{i}: countdown off = one click runs");
    }
}

/// 공용 고르기 래퍼(`choice::open_choice`): 선택자 `file-prompt-N`, 취소 맨 오른쪽, Enter = 기본, Esc = 취소(일 없음).
#[gpui::test]
fn choice_wrapper(cx: &mut TestAppContext) {
    use crate::choice::{Choice, open_choice};
    use gpui_kit::component::button::ButtonVariant;
    let h = start(cx);
    let mk = |log: Rc<RefCell<Vec<String>>>, window: &mut Window, cx: &mut gpui::App| {
        let (a, b) = (log.clone(), log);
        open_choice(
            "HelpFiles",
            || "저장".into(),
            || "저장할까요?".into(),
            None,
            vec![
                Choice::cancel(),
                Choice::new(|| "저장".into(), ButtonVariant::Primary, move |_, _| a.borrow_mut().push("save".into())),
                Choice::new(|| "저장 안 함".into(), ButtonVariant::Secondary, move |_, _| b.borrow_mut().push("discard".into())),
            ],
            1,
            window,
            cx,
        );
    };
    open(cx, &h, mk);
    let p: Vec<_> = ["file-prompt-1", "file-prompt-2", "file-prompt-0"].iter().map(|s| bounds(cx, &h, s)).collect();
    assert!(p[0].right() <= p[1].left() && p[1].right() <= p[2].left(), "cancel rightmost: {p:?}");
    assert!(on_screen(cx, &h, "msgbox-icon"), "question icon");
    press(cx, &h, "enter");
    assert_eq!(logged(&h), ["save"]);
    open(cx, &h, mk);
    press(cx, &h, "escape");
    assert_eq!(logged(&h), ["save"], "Esc = cancel, nothing run");
    assert!(!dialogs(cx, &h));
}

/// 긴 본문: 상자가 창보다 크지 않고 단추 띠가 창 안에 보인다.
#[gpui::test]
fn long_body_stays_in_the_window(cx: &mut TestAppContext) {
    let h = start(cx);
    VisualTestContext::from_window(h.window, cx).simulate_resize(size(px(800.), px(500.)));
    let long: &'static str = Box::leak("아주 긴 본문입니다. ".repeat(600).into_boxed_str());
    open(cx, &h, yes_no_cancel(MsgKind::Error, long));
    let dialog = bounds(cx, &h, "dialog-0");
    let band = bounds(cx, &h, "msgbox-band");
    assert!(dialog.bottom() <= px(500.) && dialog.right() <= px(800.), "dialog fits the window: {dialog:?}");
    assert!(band.bottom() <= dialog.bottom() + px(1.) && band.top() > dialog.top(), "band visible: {band:?}");
    assert!(on_screen(cx, &h, "msgbox-cancel"));
}

/// 언어 전환: 표준 단추 이름은 지금 언어를 따르고, 제목·본문·단추 이름은 그릴 때마다 다시 번역된다.
#[gpui::test]
fn labels_follow_the_language(cx: &mut TestAppContext) {
    let h = start(cx);
    lumi_i18n::set_thread_locale(Some("ko"));
    let ko = standard_label(YES);
    lumi_i18n::set_thread_locale(Some("en"));
    let en = standard_label(YES);
    lumi_i18n::set_thread_locale(None);
    assert_eq!((ko.as_str(), en.as_str()), ("예(&Y)", "&Yes"));
    let calls = Rc::new(std::cell::Cell::new(0));
    let c2 = calls.clone();
    open(cx, &h, move |_, window, cx| {
        MsgBox::new(
            "HelpFiles",
            MsgKind::Info,
            move || {
                c2.set(c2.get() + 1);
                "t".into()
            },
            || "m".into(),
        )
        .open(window, cx);
    });
    let before = calls.get();
    frame(cx, &h);
    assert!(calls.get() > before, "title is re-evaluated on every render");
}

/// 글 하나로 메시지 상자를 열어 상자 크기와 (최소·최대 폭)을 돌려준다.
fn fitted(cx: &mut TestAppContext, message: &'static str) -> (gpui::Bounds<gpui::Pixels>, Pixels, Pixels) {
    let h = start(cx);
    let (lo, hi) = cx.update(|cx| {
        let ui = lumi_theme::ui_font_size(cx).as_f32();
        (px(layout::scale(ui, 340.)), px(layout::scale(ui, 560.)))
    });
    open(cx, &h, yes_no_cancel(MsgKind::Question, message));
    (bounds(cx, &h, "dialog-0"), lo, hi)
}

/// 폭은 내용에 맞는다(TaskDialog 처럼): 짧은 글은 좁고(최소 폭 이상), 긴 글은 넓어지되 최대를 넘지 않는다.
#[gpui::test]
fn width_fits_short_text(cx: &mut TestAppContext) {
    let (short, lo, hi) = fitted(cx, "저장할까요?");
    assert!(short.size.width >= lo - px(1.) && short.size.width < hi - px(40.), "짧은 글은 좁다: {short:?}");
}

#[gpui::test]
fn width_grows_with_text_up_to_the_limit(cx: &mut TestAppContext) {
    let (short, ..) = fitted(cx, "저장할까요?");
    let (long, _, hi) = fitted(cx, "이 문서에는 아직 저장하지 않은 변경 사항이 있습니다. 닫기 전에 저장하시겠습니까?");
    assert!(long.size.width > short.size.width && long.size.width <= hi + px(1.), "긴 글은 넓다: {long:?} vs {short:?}");
}

/// 아주 긴 글은 최대 폭에서 줄을 바꾸고 높이가 늘어난다.
#[gpui::test]
fn very_long_text_wraps_at_the_max_width(cx: &mut TestAppContext) {
    let (long, ..) = fitted(cx, "이 문서에는 아직 저장하지 않은 변경 사항이 있습니다. 닫기 전에 저장하시겠습니까?");
    let (huge, _, hi) = fitted(cx, Box::leak("아주 긴 안내 문장입니다. ".repeat(30).into_boxed_str()));
    assert!(huge.size.width <= hi + px(1.) && huge.size.height > long.size.height, "줄을 바꾼다: {huge:?} vs {long:?}");
}

// ── TaskDialog 확장(2026-11-14, docs/91) ─────────────────────────────────────

use super::{CommandLink, MsgBoxHandle, MsgRadio, TaskDialog, TaskResult};

/// 결과 기록: `button|verified|radio`.
fn record(log: Rc<RefCell<Vec<String>>>) -> impl Fn(&TaskResult, &mut Window, &mut gpui::App) + 'static {
    move |r, _, _| log.borrow_mut().push(format!("{}|{}|{}", r.button, r.verified, r.radio.as_deref().unwrap_or("-")))
}

/// 대화상자를 열고 손잡이를 돌려준다.
fn open_task(cx: &mut TestAppContext, h: &Harness, f: impl FnOnce(Rc<RefCell<Vec<String>>>) -> TaskDialog) -> MsgBoxHandle {
    let log = h.log.clone();
    let handle = cx.update_window(h.window, |_, window, cx| f(log).open(window, cx)).unwrap();
    frame(cx, h);
    handle
}

fn focused(cx: &mut TestAppContext, h: &Harness, f: &gpui::FocusHandle) -> bool {
    let f = f.clone();
    cx.update_window(h.window, move |_, window, _| f.is_focused(window)).unwrap()
}

fn focus(cx: &mut TestAppContext, h: &Harness, f: &gpui::FocusHandle) {
    let f = f.clone();
    cx.update_window(h.window, move |_, window, cx| f.focus(window, cx)).unwrap();
    frame(cx, h);
}

fn size_range(cx: &mut TestAppContext) -> (Pixels, Pixels) {
    cx.update(|cx| {
        let ui = lumi_theme::ui_font_size(cx).as_f32();
        (px(layout::scale(ui, 340.)), px(layout::scale(ui, 560.)))
    })
}

const LONG: &str = "첫째 줄 자세한 내용입니다.\n둘째 줄\n셋째 줄\n넷째 줄\n다섯째 줄\n여섯째 줄\n일곱째 줄\n여덟째 줄\n아홉째 줄\n열째 줄\n열한째 줄\n열두째 줄\n열셋째 줄\n열넷째 줄";

/// 주 지시문은 본문 위, 둘 다 아이콘 오른쪽. 본문이 비면 본문 줄은 없다.
#[gpui::test]
fn instruction_above_content(cx: &mut TestAppContext) {
    let h = start(cx);
    open_task(cx, &h, |_| {
        TaskDialog::task("HelpFiles", || "제목".into())
            .icon(MsgKind::Warning)
            .instruction(|| "파일을 덮어쓸까요?".into())
            .content(|| "같은 이름의 파일이 이미 있습니다.".into())
    });
    let icon = bounds(cx, &h, "msgbox-icon");
    let ins = bounds(cx, &h, "msgbox-instruction");
    let msg = bounds(cx, &h, "msgbox-message");
    assert!(icon.right() <= ins.left() && icon.right() <= msg.left(), "text right of the icon");
    assert!(ins.bottom() <= msg.top(), "instruction above content: {ins:?} {msg:?}");
    press(cx, &h, "escape");
    open_task(cx, &h, |_| TaskDialog::task("HelpFiles", || "t".into()).instruction(|| "지시문만".into()));
    assert!(on_screen(cx, &h, "msgbox-instruction") && !on_screen(cx, &h, "msgbox-message"), "no empty content line");
    assert!(!on_screen(cx, &h, "msgbox-icon"), "task() has no icon by default");
}

/// 자세히 보기: 처음 접힘, 누르면 펼쳐 높이가 늘고(상한 안·스크롤), 다시 누르면 접힘. Space·Enter 로도. [복사]는 글 전체.
#[gpui::test]
fn expanded_information_toggles(cx: &mut TestAppContext) {
    let h = start(cx);
    let handle = open_task(cx, &h, |_| {
        TaskDialog::task("HelpFiles", || "오류".into()).icon(MsgKind::Error).content(|| "실행하지 못했습니다.".into()).expanded(|| LONG.into())
    });
    assert_eq!(handle.expanded(), Some(false));
    assert!(!on_screen(cx, &h, "msgbox-expanded"), "collapsed at first");
    let small = bounds(cx, &h, "dialog-0");
    click(cx, &h, "msgbox-expander");
    assert_eq!(handle.expanded(), Some(true));
    let big = bounds(cx, &h, "dialog-0");
    let block = bounds(cx, &h, "msgbox-expanded");
    let cap = cx.update(|cx| px(layout::scale(lumi_theme::ui_font_size(cx).as_f32(), 160.)));
    assert!(big.size.height > small.size.height, "grows: {small:?} → {big:?}");
    assert!(block.size.height <= cap + px(1.), "height capped (scrolls): {block:?} cap {cap:?}");
    assert!(block.bottom() <= bounds(cx, &h, "msgbox-band").top(), "in the content area");
    // 복사
    click(cx, &h, "msgbox-copy");
    let clip = cx.update(|cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(clip.as_deref(), Some(LONG));
    // 다시 누르면 접힘
    click(cx, &h, "msgbox-expander");
    assert_eq!(handle.expanded(), Some(false));
    assert!(!on_screen(cx, &h, "msgbox-expanded") && dialogs(cx, &h));
    // 키: Space·Enter 는 접기/펼치기(대화상자는 닫히지 않는다)
    focus(cx, &h, &handle.expander);
    press(cx, &h, "space");
    assert_eq!(handle.expanded(), Some(true), "Space opens");
    press(cx, &h, "enter");
    assert_eq!(handle.expanded(), Some(false), "Enter closes");
    assert!(dialogs(cx, &h) && logged(&h).is_empty(), "the dialog stays open");
}

/// 자세히 보기를 푸터 쪽에: 단추 띠 아래 칸에 펼쳐진다.
#[gpui::test]
fn expanded_in_footer_goes_below_the_buttons(cx: &mut TestAppContext) {
    let h = start(cx);
    open_task(cx, &h, |_| {
        TaskDialog::task("HelpFiles", || "t".into()).content(|| "본문".into()).expanded(|| "자세한 내용".into()).expanded_open(true).expanded_in_footer()
    });
    let block = bounds(cx, &h, "msgbox-expanded");
    let ok = bounds(cx, &h, "msgbox-ok");
    let band = bounds(cx, &h, "msgbox-band");
    assert!(block.top() >= ok.bottom() && block.bottom() <= band.bottom() + px(1.), "below the buttons inside the band: {block:?} {ok:?}");
}

/// 확인 체크: 처음 상태, 누르면 바뀌고, 결과 콜백에 단추 ID 와 함께 온다.
#[gpui::test]
fn verification_reaches_the_result(cx: &mut TestAppContext) {
    let h = start(cx);
    let handle = open_task(cx, &h, |log| {
        TaskDialog::task("HelpFiles", || "t".into())
            .content(|| "본문".into())
            .verification(super::task::dont_ask_label, false)
            .buttons(Buttons::OkCancel)
            .on_task_result(record(log))
    });
    let verify = bounds(cx, &h, "msgbox-verify");
    let ok = bounds(cx, &h, "msgbox-ok");
    assert!(verify.right() <= ok.left() && verify.top() >= bounds(cx, &h, "msgbox-band").top(), "left of the buttons in the band");
    click(cx, &h, "msgbox-verify");
    assert_eq!(handle.verified(), Some(true));
    press(cx, &h, "enter");
    assert_eq!(logged(&h), ["ok|true|-"]);
    // 처음 체크 + Esc
    open_task(cx, &h, |log| {
        TaskDialog::task("HelpFiles", || "t".into())
            .content(|| "본문".into())
            .verification(|| "&Remember".into(), true)
            .buttons(Buttons::OkCancel)
            .on_task_result(record(log))
    });
    press(cx, &h, "r");
    press(cx, &h, "escape");
    assert_eq!(logged(&h)[1], "cancel|false|-", "access key toggled it off, Esc = cancel");
}

/// 라디오: 처음 선택, ↑/↓(돌아감), 누르기, 접근 키, 결과에 선택 ID.
#[gpui::test]
fn radios_select_with_keys_and_clicks(cx: &mut TestAppContext) {
    let h = start(cx);
    let mk = |log: Rc<RefCell<Vec<String>>>| {
        TaskDialog::task("HelpFiles", || "내보내기".into())
            .instruction(|| "형식을 고르세요".into())
            .radios(vec![MsgRadio::new("csv", || "CSV".into()), MsgRadio::new("xlsx", || "&Excel".into()), MsgRadio::new("json", || "JSON".into())], Some("xlsx"))
            .buttons(Buttons::OkCancel)
            .on_task_result(record(log))
    };
    let handle = open_task(cx, &h, mk);
    assert_eq!(handle.radio().as_deref(), Some("xlsx"));
    let (a, b) = (bounds(cx, &h, "msgbox-radio-csv"), bounds(cx, &h, "msgbox-radio-xlsx"));
    assert!(a.bottom() <= b.top(), "vertical");
    focus(cx, &h, &handle.radios);
    press(cx, &h, "down");
    assert_eq!(handle.radio().as_deref(), Some("json"));
    press(cx, &h, "down");
    assert_eq!(handle.radio().as_deref(), Some("csv"), "wraps");
    press(cx, &h, "up");
    assert_eq!(handle.radio().as_deref(), Some("json"));
    click(cx, &h, "msgbox-radio-csv");
    assert_eq!(handle.radio().as_deref(), Some("csv"));
    press(cx, &h, "e");
    assert_eq!(handle.radio().as_deref(), Some("xlsx"), "access key");
    assert!(dialogs(cx, &h));
    press(cx, &h, "enter");
    assert_eq!(logged(&h), ["ok|false|xlsx"], "Enter on the radios = default button");
}

/// 명령 링크: 단추를 정하지 않으면 [취소]만, 처음 초점 = 첫 링크(Enter), ↓/↑·Space·누르기, Esc = 취소, 폭은 최대.
#[gpui::test]
fn command_links_keys_and_clicks(cx: &mut TestAppContext) {
    let h = start(cx);
    let clicked = Rc::new(std::cell::Cell::new(0));
    let mk = {
        let clicked = clicked.clone();
        move |log: Rc<RefCell<Vec<String>>>| {
            let c = clicked.clone();
            TaskDialog::task("HelpFiles", || "연결".into())
                .icon(MsgKind::Question)
                .instruction(|| "어떻게 연결할까요?".into())
                .command_links(vec![
                    CommandLink::new("direct", || "직접 연결".into()).note(|| "DB 서버에 바로 연결합니다".into()),
                    CommandLink::new("ssh", || "&SSH 터널".into()).note(|| "SSH 서버를 거쳐 연결합니다".into()).on_click(move |_, _| c.set(c.get() + 1)),
                ])
                .on_task_result(record(log))
        }
    };
    let handle = open_task(cx, &h, mk.clone());
    assert!(on_screen(cx, &h, "msgbox-cancel") && !on_screen(cx, &h, "msgbox-ok"), "only [Cancel]");
    let (_, hi) = size_range(cx);
    assert!((bounds(cx, &h, "dialog-0").size.width - hi).abs() <= px(1.), "max width");
    let (d, s) = (bounds(cx, &h, "msgbox-link-direct"), bounds(cx, &h, "msgbox-link-ssh"));
    assert!(d.bottom() <= s.top() && d.size.width > px(200.), "big rows, vertical: {d:?} {s:?}");
    assert!(focused(cx, &h, &handle.links[0]), "first link has the focus");
    press(cx, &h, "enter");
    assert_eq!(logged(&h), ["direct|false|-"]);
    open_task(cx, &h, mk.clone());
    press(cx, &h, "down space");
    assert_eq!(logged(&h)[1], "ssh|false|-");
    assert_eq!(clicked.get(), 1, "the link's own action ran");
    open_task(cx, &h, mk.clone());
    press(cx, &h, "down up enter");
    assert_eq!(logged(&h)[2], "direct|false|-");
    open_task(cx, &h, mk.clone());
    click(cx, &h, "msgbox-link-ssh");
    assert_eq!(logged(&h)[3], "ssh|false|-");
    open_task(cx, &h, mk.clone());
    press(cx, &h, "s");
    assert_eq!(logged(&h)[4], "ssh|false|-", "access key");
    open_task(cx, &h, mk);
    press(cx, &h, "escape");
    assert_eq!(logged(&h)[5], "cancel|false|-");
    assert!(!dialogs(cx, &h));
}

/// 푸터 문구: 단추 아래 칸(작은 아이콘 + 12px 글), 단추 띠는 여전히 상자 아래 끝까지.
#[gpui::test]
fn footer_text_sits_under_the_buttons(cx: &mut TestAppContext) {
    let h = start(cx);
    open_task(cx, &h, |_| {
        TaskDialog::task("HelpFiles", || "t".into())
            .content(|| "본문".into())
            .footer(MsgKind::Info, || "설정에서 바꿀 수 있습니다.".into())
    });
    let footer = bounds(cx, &h, "msgbox-footer");
    let ok = bounds(cx, &h, "msgbox-ok");
    let band = bounds(cx, &h, "msgbox-band");
    let dialog = bounds(cx, &h, "dialog-0");
    assert!(footer.top() >= ok.bottom(), "under the buttons: {footer:?} {ok:?}");
    assert!((dialog.bottom() - band.bottom()).abs() <= px(1.5), "band (with the footer) reaches the bottom");
    let small = cx.update(|cx| lumi_theme::small_font_size(cx));
    assert!(footer.size.height < small * 2.5, "one small line: {footer:?}");
}

/// 폭은 새 요소까지 재서 맞춘다: 긴 지시문·라디오·확인 체크·푸터는 넓히고, 최대를 넘지 않는다.
#[gpui::test]
fn width_fits_the_new_parts(cx: &mut TestAppContext) {
    let h = start(cx);
    let (lo, hi) = size_range(cx);
    let measure = |cx: &mut TestAppContext, f: Box<dyn FnOnce(TaskDialog) -> TaskDialog>| -> Pixels {
        open_task(cx, &h, move |_| f(TaskDialog::task("HelpFiles", || "t".into()).content(|| "짧은 글".into())));
        let w = bounds(cx, &h, "dialog-0").size.width;
        press(cx, &h, "escape");
        w
    };
    let base = measure(cx, Box::new(|d| d));
    assert!(base >= lo - px(1.) && base < hi - px(40.), "short = narrow: {base:?}");
    let long = "이 문장은 지시문이나 선택지·확인 체크·푸터 글이 길 때 상자가 넓어지는지 보는 꽤 긴 시험용 문장입니다";
    for (what, f) in [
        ("instruction", Box::new(move |d: TaskDialog| d.instruction(move || long.into())) as Box<dyn FnOnce(TaskDialog) -> TaskDialog>),
        ("radio", Box::new(move |d: TaskDialog| d.radios(vec![MsgRadio::new("a", move || long.into())], None))),
        ("verification", Box::new(move |d: TaskDialog| d.verification(move || long.into(), false))),
        ("footer", Box::new(move |d: TaskDialog| d.footer(MsgKind::Info, move || long.into()))),
    ] {
        let w = measure(cx, f);
        assert!(w > base + px(20.) && w <= hi + px(1.), "{what} widens: {w:?} vs {base:?}");
    }
}

/// Tab 차례: 본문 컨트롤(라디오) → 띠 왼쪽(확인 체크) → 단추. 처음 초점은 기본 단추.
#[gpui::test]
fn tab_order_body_then_band_then_buttons(cx: &mut TestAppContext) {
    let h = start(cx);
    let handle = open_task(cx, &h, |_| {
        TaskDialog::task("HelpFiles", || "t".into())
            .content(|| "본문".into())
            .radios(vec![MsgRadio::new("a", || "A".into()), MsgRadio::new("b", || "B".into())], None)
            .verification(super::task::dont_ask_label, false)
            .buttons(Buttons::OkCancel)
    });
    let (ok, cancel) = (handle.focus[0].clone(), handle.focus[1].clone());
    assert!(focused(cx, &h, &ok), "default button first");
    press(cx, &h, "tab");
    assert!(focused(cx, &h, &cancel));
    press(cx, &h, "tab");
    assert!(focused(cx, &h, &handle.radios), "wraps to the body controls");
    press(cx, &h, "tab");
    assert!(!focused(cx, &h, &handle.radios) && !focused(cx, &h, &ok) && !focused(cx, &h, &cancel), "then the check box");
    // 체크 상자는 Space 를 뗄 때 바뀐다(포크 기본 체크 상자) — 누름·뗌을 함께 보낸다
    {
        let mut v = VisualTestContext::from_window(h.window, cx);
        let k = gpui::Keystroke::parse("space").unwrap();
        v.simulate_event(gpui::KeyDownEvent { keystroke: k.clone(), is_held: false, prefer_character_input: false });
        v.simulate_event(gpui::KeyUpEvent { keystroke: k });
    }
    frame(cx, &h);
    assert_eq!(handle.verified(), Some(true), "Space toggles the check box");
    press(cx, &h, "tab");
    assert!(focused(cx, &h, &ok), "then the buttons");
}

/// 자동 닫힘: 단추 글에 남은 초, 1초마다 줄고 0 이면 그 단추로 닫힌다.
#[gpui::test]
fn timeout_presses_the_button(cx: &mut TestAppContext) {
    let h = start(cx);
    let handle = open_task(cx, &h, |log| {
        TaskDialog::task("HelpFiles", || "t".into())
            .content(|| "곧 닫힙니다".into())
            .buttons(Buttons::OkCancel)
            .timeout(3, OK)
            .on_task_result(record(log))
    });
    assert_eq!(handle.timeout_left(), Some(3));
    tick(cx, &h, 2);
    assert_eq!(handle.timeout_left(), Some(1));
    assert!(dialogs(cx, &h) && logged(&h).is_empty());
    tick(cx, &h, 1);
    assert!(!dialogs(cx, &h), "closed at 0");
    assert_eq!(logged(&h), ["ok|false|-"]);
    tick(cx, &h, 3);
    assert_eq!(logged(&h).len(), 1, "fires once");
}

/// 포커스 링: 처음 초점과 Tab 으로 도는 모든 요소(명령 링크·라디오·자세히 보기·복사·체크·단추)의 링이 잘리지 않는다.
#[gpui::test]
fn focus_rings_are_not_clipped(cx: &mut TestAppContext) {
    use gpui_kit::{Quad, ScaledPixels};
    use gpui_kit::component::ActiveTheme as _;
    let h = start(cx);
    let rings = |cx: &mut TestAppContext| -> Vec<Quad> {
        frame(cx, &h);
        cx.update_window(h.window, |_, window, cx| {
            let ring = cx.theme().ring;
            let want = window.scale_factor() * 3.0;
            window
                .rendered_quads()
                .into_iter()
                .filter(|q| {
                    let w = q.border_widths;
                    let c = q.border_color;
                    [w.top, w.left, w.bottom, w.right].iter().all(|v| (v.0 - want).abs() < 0.01)
                        && (c.h - ring.h).abs() < 0.01
                        && (c.s - ring.s).abs() < 0.01
                        && (c.l - ring.l).abs() < 0.01
                        && c.a > 0.0
                        && c.a < ring.a
                })
                .collect()
        })
        .unwrap()
    };
    let check = |cx: &mut TestAppContext, step: usize| -> usize {
        let mut groups: Vec<(gpui::Bounds<ScaledPixels>, gpui::Bounds<ScaledPixels>)> = Vec::new();
        for q in &rings(cx) {
            let m = q.content_mask.bounds.intersect(&q.bounds);
            match groups.iter_mut().find(|(b, _)| *b == q.bounds) {
                Some((_, u)) => *u = u.union(&m),
                None => groups.push((q.bounds, m)),
            }
        }
        let eps = ScaledPixels(0.5);
        for (b, u) in &groups {
            let ok = u.origin.x <= b.origin.x + eps
                && u.origin.y <= b.origin.y + eps
                && u.origin.x + u.size.width + eps >= b.origin.x + b.size.width
                && u.origin.y + u.size.height + eps >= b.origin.y + b.size.height;
            assert!(ok, "Tab {step}: ring clipped {b:?} visible {u:?}");
        }
        groups.len()
    };
    open_task(cx, &h, |_| {
        TaskDialog::task("HelpFiles", || "t".into())
            .icon(MsgKind::Shield)
            .instruction(|| "지시문".into())
            .radios(vec![MsgRadio::new("a", || "A".into()), MsgRadio::new("b", || "B".into())], None)
            .command_links(vec![CommandLink::new("x", || "링크 X".into()), CommandLink::new("y", || "링크 Y".into())])
            .expanded(|| "자세히".into())
            .expanded_open(true)
            .verification(super::task::dont_ask_label, false)
            .footer(MsgKind::Success, || "푸터".into())
    });
    let mut seen = check(cx, 0);
    for step in 1..=8 {
        press(cx, &h, "tab");
        seen += check(cx, step);
    }
    assert!(seen >= 4, "rings were seen ({seen})");
}

/// 예전 경고 대화상자 꼴 파괴 확인도 내용에 맞는 폭: 짧은 글은 좁고(448 고정 아님), 긴 글은 최대 폭까지.
#[gpui::test]
fn destructive_alert_width_fits_the_text(cx: &mut TestAppContext) {
    let h = start(cx);
    let (lo, hi) = size_range(cx);
    let open_d = |cx: &mut TestAppContext, text: &'static str| -> Pixels {
        cx.update_window(h.window, move |_, window, cx| {
            crate::confirm::open_destructive("HelpFiles", window, cx, move |a, _, _| a.title("삭제").description(text), || "삭제".into(), |_, _| {});
        })
        .unwrap();
        let w = bounds(cx, &h, "dialog-0").size.width;
        press(cx, &h, "escape");
        w
    };
    let short = open_d(cx, "지울까요?");
    let long = open_d(cx, "선택한 항목 열두 개를 모두 지웁니다. 지운 뒤에는 되돌릴 수 없습니다. 계속하시겠습니까? 정말로 지울까요?");
    assert!(short >= lo - px(1.) && short < px(448.) - px(20.), "short = narrow: {short:?}");
    assert!(long > short && long <= hi + px(1.), "long = wider: {long:?}");
}

/// 함수형 메시지 상자: 한 줄로 열리고, 확인/아니요가 콜백으로 돌아온다.
#[gpui::test]
fn quick_functions_open_and_answer(cx: &mut TestAppContext) {
    let h = start(cx);
    open(cx, &h, |_, window, cx| super::quick::show_info("제목", "저장했습니다.", window, cx));
    assert!(dialogs(cx, &h), "show_info 가 연다");
    click(cx, &h, "msgbox-ok");
    assert!(!dialogs(cx, &h), "[확인]으로 닫힌다");

    open(cx, &h, |_, window, cx| super::quick::show_error_detail("오류", "열 수 없습니다.", "os error 2", window, cx));
    assert!(dialogs(cx, &h) && on_screen(cx, &h, "msgbox-expander"), "자세히 보기가 붙는다");
    click(cx, &h, "msgbox-ok");

    open(cx, &h, |log, window, cx| {
        super::quick::confirm_message("삭제", "지울까요?", move |_, _| log.borrow_mut().push("yes".into()), window, cx)
    });
    click(cx, &h, "msgbox-no");
    assert!(logged(&h).is_empty(), "아니요는 부르지 않는다");
    open(cx, &h, |log, window, cx| {
        super::quick::confirm_message("삭제", "지울까요?", move |_, _| log.borrow_mut().push("yes".into()), window, cx)
    });
    click(cx, &h, "msgbox-yes");
    assert_eq!(logged(&h), vec!["yes".to_string()]);
}

/// 꺼진 단추(`MsgButton::disabled`): 누르기·Tab → Enter 로 닫히지 않고, 다른 단추·Esc 는 그대로.
#[gpui::test]
fn disabled_button_does_nothing(cx: &mut TestAppContext) {
    let h = start(cx);
    let handle = open_task(cx, &h, |log| {
        TaskDialog::task("HelpFiles", || "권한".into())
            .content(|| "허용할까요?".into())
            .buttons(Buttons::Custom(vec![
                MsgButton::new("allow", || "허용".into(), Role::Danger).no_countdown().disabled(true).selector("mb-allow"),
                MsgButton::new("off", || "없이".into(), Role::Neutral).selector("mb-off"),
                MsgButton::standard(CANCEL, Role::Cancel),
            ]))
            .on_task_result(record(log))
    });
    click(cx, &h, "mb-allow");
    assert!(dialogs(cx, &h) && logged(&h).is_empty(), "꺼진 단추 누르기는 아무 일 없음");
    focus(cx, &h, &handle.focus[0]);
    press(cx, &h, "enter");
    assert!(dialogs(cx, &h) && logged(&h).is_empty(), "초점이 있어도 Enter 로 누르지 않음");
    click(cx, &h, "mb-off");
    assert_eq!(logged(&h), ["off|false|-"]);
}
