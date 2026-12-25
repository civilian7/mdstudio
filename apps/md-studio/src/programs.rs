//! 도구 > 외부 프로그램 ▸ (Delphi IDE 「Tools > Configure Tools」·Visual Studio 「External Tools」 에 해당, 2026-11-20 사용자 요청).
//!
//! 이름: 설정 창의 「외부 도구」 쪽(Pandoc 설치 관리, `src/external_tools.rs`, 명령 `tools.external`)과 겹치지 않게 「외부 프로그램」.
//!
//! - 사용자가 등록한 프로그램을 도구 메뉴의 하위 메뉴에서 바로 실행한다. 항목 = 이름·실행 파일·인자·작업 폴더·출력 받기(없음 /
//!   메시지 창 / 새 문서)·실행 전 현재 문서 저장. 인자·작업 폴더에는 매크로 `$(FilePath)` 등(`programs/macros.rs`).
//! - 명령 칸 `tools.program_1` … `tools.program_20`(목록 **차례 자리**마다 하나 — Visual Studio `Tools.ExternalCommand1..` 과 같은
//!   방식). 명령 팔레트(「외부 프로그램: 이름」)·단축키 설정에서 칸에 키를 묶는다. 순서를 바꾸면 키는 그 자리에 남는다(설정 창 목록이
//!   자리마다 지금 키를 보인다). 빈 칸은 메뉴·팔레트·단축키 목록에 나오지 않는다.
//! - 메뉴: 등록한 것이 있으면 도구 > 외부 프로그램 ▸ [1 이름 …] | [실행 중지] | [외부 프로그램 설정...], 없으면 하위 메뉴 없이
//!   도구 > 외부 프로그램 설정... 하나(항목 하나짜리 하위 메뉴를 만들지 않는다 — UI 규칙).
//! - 설정은 `config.toml` `[programs]`(설정 창 `programs/dialog.rs` 의 [저장] 에서만 쓴다). 설정 창으로 저장한 항목은 지문(실행 파일·
//!   인자·작업 폴더의 SHA-256)을 함께 적는다 — 지문이 맞지 않는 항목(설정 파일을 손으로 고쳤거나 다른 PC 에서 복사한 것)은 처음
//!   실행할 때 명령 줄을 보이고 확인을 받는다(docs/93 「외부 프로그램」).
//! - **MCP·플러그인에서는 부르지 않는다**: 명령은 MCP 허용 목록(`ext/mcp_tools_app.rs`)에 없고, 플러그인의 앱 명령 실행도 그 목록을
//!   따른다. 도구 모음(편집기 도구 모음)은 후보 규칙상 도구 메뉴 명령을 받지 않는다(docs/94 13절 조사).

pub(crate) mod dialog;
pub(crate) mod macros;
pub(crate) mod runner;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::input::RopeExt as _;
use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_script::Level;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use serde::{Deserialize, Serialize};

use macros::MacroValues;

/// 명령 칸 수(목록에 둘 수 있는 프로그램 수).
pub(crate) const MAX_PROGRAMS: usize = 20;
/// 도구 메뉴의 하위 메뉴.
pub(crate) const MENU: &str = "tools/programs";
/// 하위 메뉴(·항목이 없을 때의 설정 명령)의 도구 메뉴 안 자리.
const MENU_ORDER: u32 = 700;

/// 칸(0부터)의 프로그램 실행.
#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = md_programs, no_json)]
pub(crate) struct RunProgram {
    pub index: usize,
}

gpui_kit::actions!(md_programs_more, [OpenPrograms, OpenProgramsFirst, StopProgram]);

/// 출력 받기.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Output {
    /// 받지 않는다(띄우고 끝).
    #[default]
    None,
    /// 아래 도구 창의 「메시지」 탭에 줄마다.
    Messages,
    /// 표준 출력을 새 문서 탭으로.
    NewDocument,
}

impl Output {
    pub(crate) const ALL: [Output; 3] = [Output::None, Output::Messages, Output::NewDocument];

    fn key(self) -> &'static str {
        match self {
            Output::None => "none",
            Output::Messages => "messages",
            Output::NewDocument => "new_document",
        }
    }

    /// 설정 글 → 값(모르는 글은 「없음」 — 설정 파일 하나가 틀려도 나머지를 읽는다).
    fn parse(s: &str) -> Self {
        Self::ALL.into_iter().find(|o| o.key() == s.trim()).unwrap_or_default()
    }

    pub(crate) fn label(self) -> String {
        match self {
            Output::None => t!("programs.output.none"),
            Output::Messages => t!("programs.output.messages"),
            Output::NewDocument => t!("programs.output.new_document"),
        }
    }
}

/// 등록한 프로그램 하나(`[[programs.items]]`).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub(crate) struct Program {
    pub name: String,
    /// 실행 파일(절대 경로).
    pub path: String,
    /// 인자 템플릿(매크로).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub args: String,
    /// 작업 폴더 템플릿(비우면 문서 폴더, 문서가 없으면 프로그램 폴더).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub folder: String,
    /// 출력 받기(`none`·`messages`·`new_document`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub output: String,
    /// 실행 전에 지금 문서를 저장한다.
    #[serde(skip_serializing_if = "is_false")]
    pub save_first: bool,
    /// 설정 창에서 저장할 때의 지문([`fingerprint`]). 다르면 처음 실행할 때 묻는다.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub approved: String,
}

fn is_false(v: &bool) -> bool {
    !*v
}

impl Program {
    pub(crate) fn output(&self) -> Output {
        Output::parse(&self.output)
    }

    pub(crate) fn set_output(&mut self, o: Output) {
        self.output = if o == Output::None { String::new() } else { o.key().to_string() };
    }

    /// 화면 이름(비었으면 실행 파일 이름).
    pub(crate) fn shown_name(&self) -> String {
        let n = self.name.trim();
        if !n.is_empty() {
            return n.to_string();
        }
        Path::new(self.path.trim()).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| t!("programs.unnamed"))
    }

    /// 실행 파일·인자·작업 폴더를 확인받았는가.
    pub(crate) fn is_approved(&self) -> bool {
        self.approved == fingerprint(self)
    }
}

/// 실행 파일·인자·작업 폴더의 지문(SHA-256 16진).
pub(crate) fn fingerprint(p: &Program) -> String {
    let text = format!("{}\0{}\0{}", p.path.trim(), p.args, p.folder.trim());
    ring::digest::digest(&ring::digest::SHA256, text.as_bytes()).as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// `[programs]`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub(crate) struct ProgramPrefs {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Program>,
}

impl ProgramPrefs {
    pub(crate) fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// 지금 목록(앞의 [`MAX_PROGRAMS`] 개).
pub(crate) fn programs(cx: &App) -> Vec<Program> {
    lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.programs.items.iter().take(MAX_PROGRAMS).cloned().collect()).unwrap_or_default()
}

fn program(index: usize, cx: &App) -> Option<Program> {
    lumi_shell::app_prefs::<crate::Prefs>(cx).and_then(|p| p.programs.items.get(index).cloned()).filter(|_| index < MAX_PROGRAMS)
}

/// 목록을 바꿔 저장한다(설정 창 [저장]·처음 실행 확인).
pub(crate) fn save_programs(items: Vec<Program>, cx: &mut App) {
    lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| p.programs.items = items.clone());
    lumi_shell::refresh_menus(cx);
}

fn has_programs(cx: &App) -> bool {
    !programs(cx).is_empty()
}

/// 출력을 받는 실행이 도는 중(한 번에 하나).
struct Running {
    name: String,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
struct RunState(Option<Running>);
impl Global for RunState {}

pub(crate) fn running(cx: &App) -> bool {
    cx.try_global::<RunState>().is_some_and(|s| s.0.is_some())
}

/// 칸 명령 ID(`index` 0부터 → `tools.program_1`).
pub(crate) fn command_id(index: usize) -> String {
    format!("tools.program_{}", index + 1)
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.add_menu(MENU, MENU_ORDER)?;
    for index in 0..MAX_PROGRAMS {
        let spec = ActionSpec::new(command_id(index), RunProgram { index })
            .icon(Lucide::Play)
            .menu(MENU, 10 + index as u32)
            // 메뉴 이름 `1 이름`(숫자가 접근 키 — 최근 파일과 같다), 빈 칸은 메뉴에 없다
            .dynamic_label(move |cx| program(index, cx).map(|p| if index < 9 { format!("{} {}", index + 1, p.shown_name()) } else { p.shown_name() }))
            .palette_title(move |cx| program(index, cx).map(|p| t!("programs.palette", name = p.shown_name())))
            .enabled_when(move |cx| program(index, cx).is_some());
        reg.register(spec)?;
    }
    reg.register(
        ActionSpec::new("tools.program_stop", StopProgram).icon(Lucide::CircleStop).menu(MENU, 800).enabled_when(running),
    )?;
    reg.set_menu_visible_when("tools.program_stop", running)?;
    reg.register(ActionSpec::new("tools.programs", OpenPrograms).icon(Lucide::SquareTerminal).menu(MENU, 900))?;
    // 하위 메뉴는 등록한 것이 있을 때만(설정 명령 하나뿐인 하위 메뉴를 만들지 않는다 — 팔레트·단축키는 그대로)
    reg.set_menu_visible_when("tools.programs", has_programs)?;
    // 등록한 것이 없을 때: 하위 메뉴 대신 도구 메뉴에 설정 명령 하나(팔레트·단축키 목록에는 위의 `tools.programs` 하나만)
    reg.register(
        ActionSpec::new("tools.programs_first", OpenProgramsFirst)
            .icon(Lucide::SquareTerminal)
            .menu(crate::editing::TOOLS_MENU, MENU_ORDER)
            .dynamic_label(|cx| (!has_programs(cx)).then(|| t!("action.tools.programs")))
            .hidden_in_palette(),
    )?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|a: &RunProgram, cx| {
        let index = a.index;
        crate::with_window(cx, move |window, cx| run(index, window, cx));
    });
    cx.on_action(|_: &OpenPrograms, cx| crate::with_window(cx, dialog::open));
    cx.on_action(|_: &OpenProgramsFirst, cx| crate::with_window(cx, dialog::open));
    cx.on_action(|_: &StopProgram, cx| stop(cx));
}

/// 도는 실행을 멈춘다.
pub(crate) fn stop(cx: &mut App) {
    if let Some(r) = cx.try_global::<RunState>().and_then(|s| s.0.as_ref()) {
        r.cancel.store(true, Ordering::SeqCst);
    }
}

fn warn(window: &mut Window, cx: &mut App, text: String) {
    window.push_notification(Notification::warning(text), cx);
}

/// 칸의 프로그램을 실행한다: (확인) → (저장) → 매크로 펼치기·검사 → 실행.
pub(crate) fn run(index: usize, window: &mut Window, cx: &mut App) {
    let Some(p) = program(index, cx) else { return };
    if p.is_approved() {
        save_then_launch(p, window, cx);
        return;
    }
    // 설정 창 밖에서 들어온 항목(설정 파일을 고쳤거나 복사함): 무엇을 실행하는지 보이고 묻는다
    let detail = format!("{}\n{}\n{}", p.path.trim(), p.args, p.folder.trim());
    let name = p.shown_name();
    let p2 = p.clone();
    lumi_shell::msgbox::confirm_destructive(
        "HelpPrograms",
        || t!("programs.confirm.title"),
        move || t!("programs.confirm.body", name = name.clone(), detail = detail.clone()),
        || String::new(),
        window,
        cx,
        move |window, cx| {
            // 확인한 지문을 적는다(같은 자리·같은 내용일 때만)
            let mut items = programs(cx);
            if let Some(it) = items.get_mut(index).filter(|it| **it == p2) {
                it.approved = fingerprint(it);
                save_programs(items, cx);
            }
            save_then_launch(p2.clone(), window, cx);
        },
    );
}

fn save_then_launch(p: Program, window: &mut Window, cx: &mut App) {
    let area = crate::area::AreaHandle::get(cx);
    let dirty = area.as_ref().and_then(|a| a.read(cx).active_tab()).is_some_and(|t| t.read(cx).is_dirty());
    match area {
        Some(area) if p.save_first && dirty => {
            let p = std::cell::RefCell::new(Some(p));
            area.update(cx, |a, cx| {
                a.save_active_then(
                    false,
                    move |ok, window, cx| {
                        if ok && let Some(p) = p.borrow_mut().take() {
                            launch(p, window, cx);
                        }
                    },
                    window,
                    cx,
                )
            });
        }
        _ => launch(p, window, cx),
    }
}

/// 실행 순간의 매크로 값.
pub(crate) fn macro_values(cx: &App) -> MacroValues {
    let caret = crate::editor_ops::active_editor(cx).map(|e| {
        let e = e.read(cx);
        let text = e.text();
        let at = e.cursor().min(text.len());
        let row = text.offset_to_point(at).row;
        let start = text.line_start_offset(row);
        (row + 1, text.slice(start..at).to_string().chars().count() + 1)
    });
    MacroValues {
        file: crate::editor_ops::path(cx),
        selection: crate::editor_ops::selected_text(cx).unwrap_or_default(),
        caret,
        workspace: crate::safe_open::context(None, cx).1,
    }
}

/// 실행할 것: 실행 파일·인자·작업 폴더.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub dir: PathBuf,
}

/// 항목 + 매크로 값 → 실행할 것(실행 파일이 있는지·폴더가 있는지까지 본다). 실패면 화면 문구.
pub(crate) fn plan(p: &Program, v: &MacroValues) -> Result<Plan, String> {
    let program = macros::check_program(&p.path).map_err(|e| e.text(p.path.trim()))?;
    let args = macros::expand_args(&p.args, &program, v).map_err(|e| e.text())?;
    let dir = match macros::expand_folder(&p.folder, v).map_err(|e| e.text())? {
        Some(d) => d,
        None => v.file.as_deref().and_then(Path::parent).or_else(|| program.parent()).map(Path::to_path_buf).unwrap_or_default(),
    };
    if !dir.is_absolute() || md_studio_insert::path_guard::is_network_or_device_path(&dir) || !dir.is_dir() {
        return Err(t!("programs.err.folder", path = dir.display().to_string()));
    }
    Ok(Plan { program, args, dir })
}

/// 메시지 창에 보일 명령 줄(인자는 빈칸이 있으면 따옴표로).
fn command_text(plan: &Plan) -> String {
    let mut s = format!("\"{}\"", plan.program.display());
    for a in &plan.args {
        if a.is_empty() || a.contains(char::is_whitespace) { s.push_str(&format!(" \"{a}\"")) } else { s.push_str(&format!(" {a}")) }
    }
    s
}

fn log(cx: &mut App, level: Level, text: String) {
    crate::ext::scripts_ui::log(cx, level, text);
}

fn launch(p: Program, window: &mut Window, cx: &mut App) {
    let plan = match plan(&p, &macro_values(cx)) {
        Ok(plan) => plan,
        Err(e) => {
            warn(window, cx, t!("programs.err.title", name = p.shown_name(), message = e));
            return;
        }
    };
    let name = p.shown_name();
    log::info!("external program: {} ({} args)", plan.program.display(), plan.args.len());
    let output = p.output();
    if output == Output::None {
        if let Err(e) = runner::spawn_detached(&plan.program, &plan.args, &plan.dir) {
            warn(window, cx, t!("programs.err.title", name = name, message = e.to_string()));
        }
        return;
    }
    if running(cx) {
        let busy = cx.try_global::<RunState>().and_then(|s| s.0.as_ref()).map(|r| r.name.clone()).unwrap_or_default();
        warn(window, cx, t!("programs.busy", name = busy));
        return;
    }
    let cancel = Arc::new(AtomicBool::new(false));
    cx.set_global(RunState(Some(Running { name: name.clone(), cancel: cancel.clone() })));
    lumi_shell::refresh_menus(cx);
    if output == Output::Messages {
        lumi_shell::show_tool(cx, crate::ext::messages_panel::TAB);
    }
    log(cx, Level::Info, t!("programs.log.start", name = name.clone(), command = command_text(&plan)));
    let job = cx.background_spawn(async move { runner::run_captured(&plan.program, &plan.args, &plan.dir, runner::TIMEOUT, runner::MAX_OUTPUT, cancel) });
    cx.spawn(async move |cx| {
        let result = job.await;
        let _ = cx.update(|cx| {
            cx.set_global(RunState(None));
            lumi_shell::refresh_menus(cx);
            finish(&name, output, result, cx);
        });
    })
    .detach();
}

/// 출력 받은 실행이 끝났다: 메시지 창·새 문서로.
fn finish(name: &str, output: Output, result: std::io::Result<runner::Captured>, cx: &mut App) {
    let r = match result {
        Ok(r) => r,
        Err(e) => {
            log(cx, Level::Error, t!("programs.err.title", name = name, message = e.to_string()));
            return;
        }
    };
    let new_doc = output == Output::NewDocument;
    if !new_doc && !r.stdout.trim().is_empty() {
        log(cx, Level::Info, r.stdout.trim_end().to_string());
    }
    if !r.stderr.trim().is_empty() {
        log(cx, Level::Warn, r.stderr.trim_end().to_string());
    }
    if r.truncated {
        log(cx, Level::Warn, t!("programs.log.truncated", size = (runner::MAX_OUTPUT >> 10).to_string()));
    }
    let end = if r.timed_out {
        t!("programs.log.timeout", name = name, seconds = runner::TIMEOUT.as_secs().to_string())
    } else if r.cancelled {
        t!("programs.log.cancelled", name = name)
    } else {
        t!("programs.log.end", name = name, code = r.code.map_or_else(|| "?".to_string(), |c| c.to_string()))
    };
    let failed = r.timed_out || r.code.is_some_and(|c| c != 0);
    log(cx, if failed { Level::Warn } else { Level::Info }, end);
    if new_doc && !r.cancelled {
        let text = r.stdout;
        let name = name.to_string();
        crate::with_window(cx, move |window, cx| {
            if text.trim().is_empty() {
                window.push_notification(Notification::info(t!("programs.no_output", name = name)), cx);
            } else {
                crate::export::web::new_document(&name, &text, window, cx);
            }
        });
    }
}

/// 시험: 이 목록으로 설정을 바꾼다(설정 창을 거치지 않는다 — 지문은 그대로).
#[cfg(test)]
pub(crate) fn set_for_test(items: Vec<Program>, cx: &mut App) {
    save_programs(items, cx);
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn prefs_round_trip_and_tolerate_unknown_output() {
        // 실행 파일 경로 표기는 그 OS 것(다른 OS 에서 `C:\y.exe` 는 파일 이름이 아니라 한 덩어리다)
        let y = if cfg!(windows) { r"C:\y.exe" } else { "/x/y" };
        let text = format!("[programs]\n[[programs.items]]\nname = \"보기\"\npath = 'C:\\x\\v.exe'\nargs = '$(FilePath)'\noutput = \"messages\"\nsave_first = true\n[[programs.items]]\npath = '{y}'\noutput = \"bogus\"\n");
        let p: crate::Prefs = toml_edit::de::from_str(&text).unwrap();
        let items = &p.programs.items;
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].output(), Output::Messages);
        assert!(items[0].save_first);
        assert_eq!(items[1].output(), Output::None, "모르는 값은 「없음」");
        assert_eq!(items[1].shown_name(), "y", "이름이 없으면 실행 파일 이름");
        let back: crate::Prefs = toml_edit::de::from_str(&toml_edit::ser::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.programs, p.programs);
        // 빈 목록은 쓰지 않는다
        let empty = toml_edit::ser::to_string(&crate::Prefs::default()).unwrap();
        assert!(!empty.contains("programs"), "{empty}");
    }

    /// 플러그인(앱 명령 실행 — 거부 목록)·MCP(허용 목록) 어느 쪽에서도 외부 프로그램 명령을 부르지 못한다.
    #[test]
    fn plugins_and_mcp_cannot_run_programs() {
        let mut ids: Vec<String> = (0..MAX_PROGRAMS).map(command_id).collect();
        ids.extend(["tools.programs", "tools.programs_first", "tools.program_stop"].map(String::from));
        for id in ids {
            assert!(crate::ext::mcp_tools_app::command_blocked(&id), "플러그인: {id}");
            assert!(!crate::ext::mcp_tools_app::mcp_command_allowed(&id), "MCP: {id}");
        }
    }

    #[test]
    fn fingerprint_changes_with_program_args_or_folder() {
        let mut p = Program { name: "a".into(), path: r"C:\x.exe".into(), args: "$(FilePath)".into(), ..Default::default() };
        p.approved = fingerprint(&p);
        assert!(p.is_approved());
        let mut renamed = p.clone();
        renamed.name = "b".into();
        renamed.save_first = true;
        assert!(renamed.is_approved(), "이름·저장 옵션은 지문에 들지 않는다");
        for change in [|q: &mut Program| q.path = r"C:\y.exe".into(), |q: &mut Program| q.args.push_str(" x"), |q: &mut Program| q.folder = "C:\\".into()] {
            let mut q = p.clone();
            change(&mut q);
            assert!(!q.is_approved());
        }
    }

    #[test]
    #[cfg(windows)]
    fn plan_uses_document_folder_by_default() {
        let dir = tempfile::tempdir().unwrap();
        let doc = dir.path().join("a.md");
        std::fs::write(&doc, "x").unwrap();
        let sys = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let exe = Path::new(&sys).join("System32").join("where.exe");
        let p = Program { path: exe.display().to_string(), args: "/R $(FileDir) $(FileName)".into(), ..Default::default() };
        let v = MacroValues { file: Some(doc.clone()), ..Default::default() };
        let plan = plan(&p, &v).unwrap();
        assert_eq!(plan.dir, dir.path());
        assert_eq!(plan.args, ["/R", &dir.path().display().to_string(), "a.md"]);
        // 없는 작업 폴더·없는 실행 파일은 실행하지 않는다
        let bad = Program { folder: dir.path().join("none").display().to_string(), ..p.clone() };
        assert!(plan_err(&bad, &v));
        let missing = Program { path: r"C:\nowhere\x.exe".into(), ..p };
        assert!(plan_err(&missing, &v));
    }

    #[cfg(windows)]
    fn plan_err(p: &Program, v: &MacroValues) -> bool {
        plan(p, v).is_err()
    }
}
