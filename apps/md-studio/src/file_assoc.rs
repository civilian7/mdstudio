//! 설정 > 파일 연결(8차 F, 원본 설정 「파일 연결」 `.md·.txt·.json·.jsonl·.xml` + `lumimd://` URL 프로토콜 — `LumiMD.Product`).
//! 2026-11-14: `.lumiplugin`(플러그인 묶음) 줄을 같은 표에 더했다 — 여는 명령은 문서와 같고(`"exe" "%1"`), 앱이 시작 인자·
//! 둘째 실행이 넘긴 경로에서 확장자를 보고 문서 대신 **설치 확인 상자**로 보낸다(`ext::plugin_package::split_packages`).
//! 연결로 들어와도 확인 없이 설치하지 않고 실행 허락도 주지 않는다. 「시작할 때 묻기」 대상은 아니다(`assoc::asked_at_start`).
//!
//! 규칙은 툴킷 독립 `md_studio_files::assoc`(현재 사용자 레지스트리만, 기본 앱은 건드리지 않고 「연결 프로그램」 후보에 올림).
//! 설정 대화상자의 한 쪽(2026-11-07, 예전 도구 > 파일 연결... 대화상자): 체크 상자 다섯 + 지금 상태, [적용] 뒤 Windows 기본 앱 설정을
//! 여는 단추. 처음 열면 등록된 것만 체크돼 있다. 명령 `tools.file_assoc`(명령 팔레트)은 설정 대화상자를 이 쪽으로 연다.
//! **[적용]은 누르는 즉시 레지스트리에 쓴다** — 설정 대화상자 [취소]로 되돌리지 않는다(쪽 안에 한 줄로 알린다).
//! 「시작할 때 묻기」 체크는 설정 값이라 다른 칸처럼 [저장]에서 쓰고 [취소]로 되돌린다.
//! **시작할 때 묻기**(원본 `TfrmMain.CheckFileAssociation`·설정 `fileAssocPrompt`, 10차): `.md·.txt·.json·.jsonl·.xml` 가운데 아직
//! 연결되지 않은 것이 있으면 주 창이 뜬 뒤 한 번 묻는다([연결] [아니요], 처음 초점 = 아니요 — 원본 `DefaultButton := tdbNo`,
//! 「다시 표시하지 않음」은 어느 단추든 지킨다). URL 프로토콜은 묻지 않는다(원본과 같다). 바깥 자동화(MCP 다리·`lumimd:` 주소)·
//! 다시 시작으로 뜬 실행, Windows 가 아닌 OS, **디버그 빌드**(`MDSTUDIO_ASSOC_PROMPT=1`이면 묻는다 — 개발·시험 실행마다 창이
//! 뜨지 않게)에서는 묻지 않는다. 끄고 켜기는 설정 > 파일 연결의 체크 상자(`[files] assoc_prompt_off`).
//!
//! **패키지 밖 실행에서만**(2026-11-15 docs/94 4.1절, 2026-11-22 실행 때 판단으로 바꿈 — [`crate::package::desktop_integration`]):
//! MSIX 패키지로 실행 중이면(Microsoft Store 판) 파일 연결·주소 프로토콜을 매니페스트가 맡으므로 HKCU 레지스트리를 쓰는 이 기능을
//! 끈다 — 명령 `tools.file_assoc`·시작 때 묻기·설정 「파일 연결」 묶음이 없다([`register`]·[`register_handlers`] 가 아무것도 하지
//! 않고, 설정 창은 `settings_ui` 가 가른다). zip 을 풀어 실행한 판·디버그 실행은 켠다. 문구 카탈로그는 늘 싣는다.

use std::rc::Rc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{Disableable as _, Sizable as _, WindowExt as _, h_flex, notification::Notification, v_flex};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth};
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_files::assoc::{self, Registry, Status};

gpui_kit::actions!(md_file_assoc, [FileAssoc]);

/// 시험이 레지스트리를 메모리 모의로 바꾼다.
pub(crate) struct AssocRegistry(pub Rc<dyn Registry>);
impl Global for AssocRegistry {}

fn registry(cx: &App) -> Rc<dyn Registry> {
    if let Some(r) = cx.try_global::<AssocRegistry>() {
        return r.0.clone();
    }
    // 시험은 모의를 걸지 않았어도 실제 레지스트리를 읽지도 쓰지도 않는다(설정 쪽 순회 시험이 이 쪽을 그린다)
    #[cfg(test)]
    return Rc::new(assoc::MemoryRegistry::default());
    #[cfg(not(test))]
    Rc::new(assoc::RegExe)
}

fn exe() -> std::path::PathBuf {
    std::env::current_exe().unwrap_or_default()
}

/// 이 실행에 파일 연결 기능이 있는가: Windows(HKCU 레지스트리 — 맥·리눅스의 연결은 앱 번들·`.desktop` 몫이라 이 기능이 없다)
/// + 패키지 밖 실행. 명령·처리기·메뉴 자리·설정 묶음이 모두 이 값을 본다(2026-11-26 맥 점검: 맥에서도 명령이 있어 빈 문서 쪽을 열었다).
pub(crate) fn available() -> bool {
    cfg!(windows) && crate::package::desktop_integration()
}

/// 패키지(스토어) 판·Windows 가 아닌 OS 는 명령을 등록하지 않는다.
pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    if !available() {
        return Ok(());
    }
    crate::ext::ext_menus::ensure(reg)?;
    reg.register(ActionSpec::new("tools.file_assoc", FileAssoc).icon(Lucide::Link).menu(crate::ext::ext_menus::TOOLS, 610))?;
    Ok(())
}

/// 패키지(스토어) 판·Windows 가 아닌 OS 는 처리기도 시작 때 묻기도 없다.
pub(crate) fn register_handlers(cx: &mut App) {
    if !available() {
        return;
    }
    // 설정 대화상자의 「파일 연결」 쪽으로 연다(2026-11-07, 예전 별도 대화상자)
    cx.on_action(|_: &FileAssoc, cx| crate::with_window(cx, |window, cx| crate::ext::settings_ui::open_page(crate::ext::settings_ui::Page::Document, window, cx)));
    cx.defer(|cx| {
        if prompt_allowed(cx) {
            crate::with_window(cx, prompt_on_start);
        }
    });
}

/// 시험이 시작 묻기를 켠다(디버그 빌드에서도 묻게).
#[cfg(test)]
pub(crate) struct ForcePrompt;
#[cfg(test)]
impl Global for ForcePrompt {}

/// 시작 묻기를 할 실행인가(설정·OS·바깥 자동화·빌드 — 레지스트리는 보지 않는다).
fn prompt_allowed(cx: &App) -> bool {
    if !available() {
        return false;
    }
    #[cfg(test)]
    if cx.has_global::<ForcePrompt>() {
        return !off(cx);
    }
    let dev_ok = !crate::package::dev_or_isolated_run() || std::env::var("MDSTUDIO_ASSOC_PROMPT").is_ok_and(|v| v.trim() == "1");
    let f = crate::start_mode::flags(cx);
    cfg!(windows) && !cfg!(test) && dev_ok && !f.mcp && !f.uri && !f.restart && !off(cx)
}

#[cfg(test)]
pub(crate) fn prompt_allowed_for_test(cx: &App) -> bool {
    prompt_allowed(cx)
}

fn off(cx: &App) -> bool {
    lumi_shell::app_prefs::<crate::Prefs>(cx).is_some_and(|p| p.files.assoc_prompt_off)
}

/// 아직 연결되지 않은 확장자 묶음(원본 `LPending` — 「고칠 것 있음」도 넣는다). 문서 형식만 — 플러그인 묶음(`.lumiplugin`)은
/// 설정 > 파일 연결의 체크로만 연결한다(이미 문서 형식을 다 연결한 사용자에게 다시 묻지 않게).
pub(crate) fn pending(cx: &App) -> Vec<&'static assoc::Group> {
    let (r, exe) = (registry(cx), exe());
    assoc::GROUPS.iter().filter(|g| assoc::asked_at_start(g) && assoc::status(r.as_ref(), &exe, g) != Status::On).collect()
}

/// 시작할 때 묻기(원본 `CheckFileAssociation`).
pub(crate) fn prompt_on_start(window: &mut Window, cx: &mut App) {
    let groups = pending(cx);
    if groups.is_empty() {
        return;
    }
    let view = cx.new(|_| PromptView { dont_ask: false });
    #[cfg(test)]
    cx.set_global(PromptHandle(view.downgrade()));
    let no_focus = cx.focus_handle();
    let form = dialog_kit::form_dialog("HelpSettings", || t!("mdassoc.prompt.title").into()).width(DialogWidth::M).enter_submits(false).initial_focus(no_focus.clone());
    form.open(window, cx, move |d, _, cx| {
        let (v_yes, v_no) = (view.clone(), view.clone());
        d.child(
            v_flex()
                .gap(dialog_kit::row_gap(cx))
                .child(dialog_kit::group(t!("mdassoc.prompt.instruction"), cx))
                .child(dialog_kit::hint_text(t!("mdassoc.prompt.body"), cx))
                .child(view.clone())
                .child(
                    dialog_kit::button_row(cx)
                        .ok(Button::new("mdassoc-prompt-yes").label(t!("common.yes")).on_click(move |_, window, cx| {
                            prompt_answer(&v_yes, true, window, cx);
                        }))
                        .cancel(Button::new("mdassoc-prompt-no").outline().label(t!("common.no")).with_focus_handle(&no_focus).on_click(move |_, window, cx| {
                            prompt_answer(&v_no, false, window, cx);
                        })),
                ),
        )
    });
}

/// 답(예·아니요). 「다시 표시하지 않음」은 어느 쪽이든 지킨다(원본).
pub(crate) fn prompt_answer(view: &Entity<PromptView>, yes: bool, window: &mut Window, cx: &mut App) {
    if view.read(cx).dont_ask {
        lumi_shell::update_app_prefs::<crate::Prefs>(cx, |p| p.files.assoc_prompt_off = true);
    }
    window.close_dialog(cx);
    if !yes {
        return;
    }
    let (r, exe) = (registry(cx), exe());
    let mut ok = true;
    for g in pending(cx) {
        if assoc::register(r.as_ref(), &exe, g, &lumi_i18n::t(&format!("mdassoc.desc.{}", g.id))).is_err() {
            ok = false;
        }
    }
    let n = if ok { Notification::info(t!("mdassoc.prompt.done")) } else { Notification::warning(t!("mdassoc.prompt.failed")) };
    window.push_notification(n, cx);
}

/// 시작 묻기 본문의 「다시 표시하지 않음」.
pub(crate) struct PromptView {
    pub dont_ask: bool,
}

#[cfg(test)]
pub(crate) struct PromptHandle(pub WeakEntity<PromptView>);
#[cfg(test)]
impl Global for PromptHandle {}

impl Render for PromptView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Checkbox::new("mdassoc-prompt-dont-ask").small().label(t!("mdassoc.prompt.dont_ask")).checked(self.dont_ask).on_click(cx.listener(|v, c: &bool, _, cx| {
            v.dont_ask = *c;
            cx.notify();
        }))
    }
}

/// 줄 하나: 확장자 묶음 `0..GROUPS.len()` 또는 URL 프로토콜(맨 끝).
const ROWS: usize = assoc::GROUPS.len() + 1;

pub(crate) struct AssocView {
    /// 시작할 때 묻기(원본 설정 「시작할 때 파일 연결 여부 묻기」, 바로 저장).
    ask: bool,
    want: [bool; ROWS],
    status: [Status; ROWS],
    message: Option<(bool, String)>,
}

#[cfg(test)]
pub(crate) struct AssocHandle(pub WeakEntity<AssocView>);
#[cfg(test)]
impl Global for AssocHandle {}

impl AssocView {
    fn read_status(cx: &App) -> [Status; ROWS] {
        let (r, exe) = (registry(cx), exe());
        let mut s = [Status::Off; ROWS];
        for (i, g) in assoc::GROUPS.iter().enumerate() {
            s[i] = assoc::status(r.as_ref(), &exe, g);
        }
        s[ROWS - 1] = assoc::protocol_status(r.as_ref(), &exe);
        s
    }

    fn new(cx: &App) -> Self {
        let status = Self::read_status(cx);
        Self { ask: !off(cx), want: status.map(|s| s != Status::Off), status, message: None }
    }

    /// [적용]: 체크한 것은 등록(고칠 것 포함), 끈 것은 지움.
    pub(crate) fn apply(&mut self, cx: &mut Context<Self>) {
        let (r, exe) = (registry(cx), exe());
        let mut errors = Vec::new();
        for i in 0..ROWS {
            let (want, now) = (self.want[i], self.status[i]);
            let res = match (i < ROWS - 1, want) {
                (true, true) if now != Status::On => {
                    let g = &assoc::GROUPS[i];
                    assoc::register(r.as_ref(), &exe, g, &lumi_i18n::t(&format!("mdassoc.desc.{}", g.id)))
                }
                (true, false) if now != Status::Off => assoc::unregister(r.as_ref(), &assoc::GROUPS[i]),
                (false, true) if now != Status::On => assoc::register_protocol(r.as_ref(), &exe),
                (false, false) if now != Status::Off => assoc::unregister_protocol(r.as_ref(), &exe).map_err(|e| if e == "other-owner" { t!("mdassoc.other_owner") } else { e }),
                _ => Ok(()),
            };
            if let Err(e) = res {
                errors.push(e);
            }
        }
        self.status = Self::read_status(cx);
        self.message = Some(if errors.is_empty() { (false, t!("mdassoc.applied")) } else { (true, t!("mdassoc.failed", error = errors.join(" · "))) });
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn set_want(&mut self, i: usize, on: bool) {
        self.want[i] = on;
    }
    #[cfg(test)]
    pub(crate) fn status_for_test(&self) -> [Status; ROWS] {
        self.status
    }
}

fn status_text(s: Status) -> String {
    match s {
        Status::Off => t!("mdassoc.status.off"),
        Status::On => t!("mdassoc.status.on"),
        Status::Stale => t!("mdassoc.status.stale"),
    }
}

impl Render for AssocView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let windows = cfg!(windows);
        // 차례(2026-11-13 사용자): 시작할 때 묻기 → 확장자 체크(이름만) → [적용]. 설명 문단과 「Windows 기본 앱 설정」 버튼은 뺐다
        let mut body = v_flex().debug_selector(|| "mdassoc-page".into()).gap(dialog_kit::row_gap(cx)).child(
            Checkbox::new("mdassoc-ask").small()
                .label(t!("mdassoc.ask_on_start"))
                .checked(self.ask)
                .disabled(!windows)
                .on_click(cx.listener(|v, c: &bool, _, cx| {
                    v.ask = *c;
                    let off = !*c;
                    lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| p.files.assoc_prompt_off = off);
                    cx.notify();
                })),
        );
        // 마지막 줄(`lumimd://` 주소 프로토콜)은 보이지 않는다(2026-11-13 재검토: 문서 주소 복사를 숨겼다 — 등록 코드는 남는다)
        for i in 0..ROWS - 1 {
            let label = lumi_i18n::t(&format!("mdassoc.group.{}", assoc::GROUPS[i].id));
            let on = self.want[i];
            body = body.child(dialog_kit::field_row(
                status_text(self.status[i]),
                dialog_kit::LabelWidth::Short,
                Checkbox::new(("mdassoc-row", i)).small().label(label).checked(on).disabled(!windows).on_click(cx.listener(move |v, c: &bool, _, cx| {
                    v.want[i] = *c;
                    cx.notify();
                })),
                cx,
            ));
        }
        if let Some((bad, m)) = &self.message {
            body = body.child(if *bad { dialog_kit::error_text(m.clone(), cx) } else { dialog_kit::hint_text(m.clone(), cx) });
        }
        // 대화상자 꼬리([확인]·[취소])는 설정 틀 몫 — [적용]은 누르는 즉시 등록한다
        body.child(h_flex().child(Button::new("mdassoc-apply").small().outline().label(t!("mdassoc.apply")).disabled(!windows).on_click(cx.listener(|v, _, _, cx| v.apply(cx)))))
    }
}

/// 설정 「파일 연결」 쪽을 만든다(설정 대화상자가 처음 이 쪽을 보일 때).
pub(crate) fn new_page(cx: &mut App) -> Entity<AssocView> {
    let view = cx.new(|cx| AssocView::new(cx));
    #[cfg(test)]
    cx.set_global(AssocHandle(view.downgrade()));
    view
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn rows_cover_original_table() {
        let exts: Vec<&str> = assoc::GROUPS.iter().flat_map(|g| g.exts.iter().copied()).collect();
        for e in [".md", ".txt", ".json", ".jsonl", ".xml", ".lumiplugin"] {
            assert!(exts.contains(&e), "{e}");
        }
        assert_eq!(assoc::PROTOCOL, "lumimd");
    }
}
