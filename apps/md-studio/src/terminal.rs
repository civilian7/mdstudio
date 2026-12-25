//! 아래 도크 「터미널」 도구 창: SQLStudio 와 같은 내장 터미널(공용 `lumi-terminal-view`, 엔진 `lumi-terminal`, docs/39).
//!
//! - 명령: 보기 > 도구 창 > 터미널(`view.terminal`, Ctrl+`) · 새 터미널(`terminal.new`, Ctrl+Shift+` —
//!   SQLStudio 의 Ctrl+Shift+T 는 MDStudio 에서 표 편집(원본 LumiMD 키)이라 VS Code 키를 쓴다).
//! - 키 규칙은 SQLStudio 와 같다(터미널 초점에서 모든 키는 셸로, Ctrl+C = 중단). 통과 키: F1·Ctrl+Tab·Ctrl+Shift+Tab·Ctrl+F4·
//!   Alt+F4·Ctrl+`·Ctrl+Shift+`. **Alt+숫자는 셸로 간다**(MDStudio 의 Alt+숫자는 제목 서식이라 터미널 안에서는 뜻이 없다).
//!   터미널 안 찾기 = Ctrl+Shift+F(SQLStudio 와 같음 — 터미널 밖에서 같은 키는 파일 찾기다, 가로채기가 먼저 받는다).
//! - 시작 폴더: 지금 문서가 있는 폴더 → (저장 안 한 문서면) 탐색기 첫 뿌리 → 홈(`[terminal] start_in_document_dir`, 기본 켬).
//! - 환경 변수: 켠 때만(`document_env`, 기본 끔) `LUMI_DOC` = 지금 문서 경로 하나. 비밀은 없다. `TERM_PROGRAM=MDStudio`.
//! - **입력은 사용자가 낸 것만 셸로 간다.** AI·스크립트·MCP 가 터미널에 글을 보내는 길은 없다(소스 검사 시험이 지킨다).

use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputEvent, InputState},
    Sizable as _,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, LabelWidth};
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use serde::{Deserialize, Serialize};

pub(crate) use lumi_terminal_view::{TerminalPanel, TerminalPanelHandle};

/// 도구 창 탭 ID.
pub(crate) const TERMINAL_TAB: &str = "terminal";

gpui_kit::actions!(
    md_terminal,
    [
        /// 새 터미널을 열고(패널이 닫혀 있으면 열고) 초점을 준다.
        NewTerminal,
    ]
);

/// 스크롤백 줄 수 범위(SQLStudio 와 같다).
pub(crate) const SCROLLBACK_RANGE: std::ops::RangeInclusive<usize> = 500..=100_000;
/// 글꼴 크기 범위(px, 0 = 편집기 글꼴 크기).
pub(crate) const FONT_SIZE_RANGE: std::ops::RangeInclusive<f32> = 8.0..=40.0;

/// `[terminal]` 설정. 셸·스크롤백·깜빡임·붙여넣기 확인은 SQLStudio `[terminal]`과 같은 키다.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct TerminalPrefs {
    /// 셸: `auto`(pwsh → Windows PowerShell → cmd) · `pwsh` · `powershell` · `cmd` · `gitbash` · 실행 파일 경로.
    pub shell: String,
    /// 스크롤백 줄 수(기본 5,000).
    pub scrollback: usize,
    /// 커서 깜빡임(기본 켬).
    pub cursor_blink: bool,
    /// 여러 줄 붙여넣기 확인(기본 켬).
    pub confirm_paste: bool,
    /// 글꼴 크기(px). 0 = 편집기 글꼴 크기(확대·축소를 따른다, 기본).
    pub font_size: f32,
    /// 지금 문서 폴더에서 시작(기본 켬). 끄면 홈 폴더.
    pub start_in_document_dir: bool,
    /// 지금 문서 경로를 `LUMI_DOC` 환경 변수로(기본 끔).
    pub document_env: bool,
}

impl Default for TerminalPrefs {
    fn default() -> Self {
        Self {
            shell: "auto".into(),
            scrollback: 5_000,
            cursor_blink: true,
            confirm_paste: true,
            font_size: 0.0,
            start_in_document_dir: true,
            document_env: false,
        }
    }
}

impl TerminalPrefs {
    /// 범위 밖 값을 고친 사본.
    pub(crate) fn sanitized(&self) -> Self {
        let mut p = self.clone();
        p.scrollback = p.scrollback.clamp(*SCROLLBACK_RANGE.start(), *SCROLLBACK_RANGE.end());
        if p.shell.trim().is_empty() {
            p.shell = "auto".into();
        }
        if !p.font_size.is_finite() || (p.font_size != 0.0 && !FONT_SIZE_RANGE.contains(&p.font_size)) {
            p.font_size = 0.0;
        }
        p
    }
}

/// 지금 설정(`[terminal]`).
pub(crate) fn prefs_of(cx: &App) -> TerminalPrefs {
    lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.terminal.sanitized()).unwrap_or_default()
}

fn update(cx: &mut App, f: impl Fn(&mut TerminalPrefs) + 'static) {
    lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| f(&mut p.terminal));
}

/// 명령을 등록한다: 보기 > 도구 창 > 터미널(Ctrl+`)·새 터미널(Ctrl+Shift+`).
pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    lumi_shell::register_tool_panel(reg, "view.terminal", TERMINAL_TAB, Some("secondary-`"), 315)?;
    reg.register(
        ActionSpec::new("terminal.new", NewTerminal)
            .icon(Lucide::Terminal)
            .key("secondary-shift-`")
            .menu(lumi_shell::actions::menus::VIEW_TOOL_WINDOWS, 316),
    )?;
    Ok(())
}

/// MDStudio 의 터미널 차이(설정·시작 폴더·`LUMI_DOC`·통과 키).
struct MdTerminalHost;

impl lumi_terminal_view::TerminalHost for MdTerminalHost {
    fn options(&self, cx: &App) -> lumi_terminal_view::TerminalOptions {
        let p = prefs_of(cx);
        lumi_terminal_view::TerminalOptions {
            shell: p.shell,
            scrollback: p.scrollback,
            cursor_blink: p.cursor_blink,
            confirm_paste: p.confirm_paste,
            font_size: (p.font_size > 0.0).then_some(p.font_size),
        }
    }

    fn start(&self, cx: &App) -> lumi_terminal_view::StartSpec {
        let p = prefs_of(cx);
        let doc = current_document(cx);
        let roots = lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.files.roots.clone()).unwrap_or_default();
        let cwd = start_dir(p.start_in_document_dir, doc.as_deref(), &roots);
        lumi_terminal_view::StartSpec { cwd, env: document_env(p.document_env, doc.as_deref()) }
    }

    fn pass_keys(&self) -> lumi_terminal_view::PassKeys {
        lumi_terminal_view::PassKeys { alt_digits: false, new_terminal: lumi_terminal_view::NewTerminalKey::CtrlShiftBacktick }
    }
}

/// 지금 문서의 경로(저장한 문서만).
fn current_document(cx: &App) -> Option<PathBuf> {
    let area = crate::area::AreaHandle::get(cx)?;
    let tab = area.read(cx).active_tab()?;
    tab.read(cx).path().map(Path::to_path_buf)
}

/// 새 터미널의 시작 폴더: 지금 문서 폴더 → 탐색기 첫 뿌리(있는 폴더) → 홈. `in_doc_dir` 를 끄면 홈.
pub(crate) fn start_dir(in_doc_dir: bool, doc: Option<&Path>, roots: &[String]) -> Option<PathBuf> {
    if in_doc_dir {
        if let Some(dir) = doc.and_then(Path::parent).filter(|d| d.is_dir()) {
            return Some(dir.to_path_buf());
        }
        if let Some(root) = roots.iter().map(PathBuf::from).find(|r| r.is_dir()) {
            return Some(root);
        }
    }
    lumi_terminal_view::home_dir()
}

/// 덧붙일 환경 변수: `TERM_PROGRAM=MDStudio`, 켠 때만 `LUMI_DOC`(제어 문자는 공백으로). 비밀은 없다.
pub(crate) fn document_env(on: bool, doc: Option<&Path>) -> Vec<(String, String)> {
    let mut env = vec![("TERM_PROGRAM".to_string(), crate::APP_NAME.to_string())];
    if on && let Some(d) = doc {
        let v: String = d.display().to_string().chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        env.push(("LUMI_DOC".to_string(), v));
    }
    env
}

/// 명령 처리기·키 가로채기를 건다. 앱 시작 때 한 번.
pub(crate) fn register_handlers(cx: &mut App) {
    lumi_terminal_view::set_host(cx, MdTerminalHost);
    cx.on_action(|_: &NewTerminal, cx| {
        let Some(h) = cx.try_global::<TerminalPanelHandle>().map(|h| h.0.clone()) else { return };
        lumi_shell::show_tool(cx, TERMINAL_TAB);
        let _ = h.update(cx, |p, cx| p.new_terminal(None, cx));
        if let Some(window) = cx.active_window() {
            let h = h.clone();
            let _ = window.update(cx, |_, window, cx| {
                let _ = h.update(cx, |p, cx| p.focus(window, cx));
            });
        }
    });
    // 터미널을 열면 초점을 주고, 토글로 닫으면 직전 초점(없으면 지금 문서 편집기)으로 돌려준다(SQLStudio 와 같다)
    cx.on_action(|a: &lumi_shell::ToggleToolTab, cx| {
        cx.propagate();
        if a.tab != TERMINAL_TAB {
            return;
        }
        let was_shown = lumi_shell::dock::is_shown(cx, TERMINAL_TAB);
        cx.defer(move |cx| cx.defer(move |cx| after_toggle(was_shown, cx)));
    });
    lumi_terminal_view::install_key_intercept(cx);
}

fn after_toggle(was_shown: bool, cx: &mut App) {
    let Some(h) = cx.try_global::<TerminalPanelHandle>().map(|h| h.0.clone()) else { return };
    let Some(window) = cx.active_window() else { return };
    let shown = lumi_shell::dock::is_shown(cx, TERMINAL_TAB);
    let _ = window.update(cx, |_, window, cx| match (was_shown, shown) {
        (false, true) => {
            let prev = window.focused(cx).map(|f| f.downgrade());
            // 열 때 지금 문서 폴더에서 시작한 터미널로 맞춘다(없으면 새로 연다)
            let _ = h.update(cx, |p, cx| p.follow_start_dir(cx));
            let _ = h.update(cx, |p, cx| p.focus_from(prev, window, cx));
        }
        (true, false) => {
            let back = h.update(cx, |p, _| p.take_return_focus()).ok().flatten();
            match back.and_then(|w| w.upgrade()) {
                Some(f) => window.focus(&f, cx),
                None => {
                    if let Some(tab) = crate::area::AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab()) {
                        tab.update(cx, |t, cx| t.focus(window, cx));
                    }
                }
            }
        }
        _ => {}
    });
}

/// 패널을 만들고 전역 손잡이를 건다(주 창을 지을 때).
pub(crate) fn create(cx: &mut App) -> Entity<TerminalPanel> {
    let p = cx.new(TerminalPanel::new);
    cx.set_global(TerminalPanelHandle(p.downgrade()));
    p
}

// ── 설정 대화상자 「터미널」 쪽 ──

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Field {
    Shell,
    Scrollback,
    FontSize,
}

/// 설정 대화상자의 「터미널」 쪽. 값은 새 터미널부터 적용된다.
pub(crate) struct TerminalPage {
    inputs: std::collections::BTreeMap<Field, Entity<InputState>>,
    errors: std::collections::BTreeMap<Field, String>,
    _subs: Vec<Subscription>,
}

impl TerminalPage {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let p = prefs_of(cx);
        let font = if p.font_size > 0.0 { p.font_size.to_string() } else { "0".to_string() };
        let values = [
            (Field::Shell, p.shell.clone(), Some("auto".to_string())),
            (Field::Scrollback, p.scrollback.to_string(), None),
            (Field::FontSize, font, None),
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
            subs.push(cx.subscribe(&input, move |this: &mut Self, input, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let text = input.read(cx).value().to_string();
                    this.apply(field, &text, cx);
                }
            }));
            inputs.insert(field, input);
        }
        Self { inputs, errors: Default::default(), _subs: subs }
    }

    fn apply(&mut self, field: Field, text: &str, cx: &mut Context<Self>) {
        let v = text.trim().to_string();
        let r: Result<(), String> = match field {
            Field::Shell => {
                if v.is_empty() || v.eq_ignore_ascii_case("auto") {
                    update(cx, |p| p.shell = "auto".into());
                    Ok(())
                } else {
                    match lumi_terminal::shells::resolve(&v) {
                        Ok(_) => {
                            update(cx, move |p| p.shell = v.clone());
                            Ok(())
                        }
                        Err(_) => Err(t!("mdterm.settings.shell_not_found", name = v.clone())),
                    }
                }
            }
            Field::Scrollback => crate::ext::settings_ui::parse_in(&v, SCROLLBACK_RANGE, "mdterm.settings.scrollback").map(|n| update(cx, move |p| p.scrollback = n)),
            Field::FontSize => match v.parse::<f32>().ok().filter(|x| x.is_finite() && (*x == 0.0 || FONT_SIZE_RANGE.contains(x))) {
                Some(n) => {
                    update(cx, move |p| p.font_size = n);
                    Ok(())
                }
                None => Err(t!(
                    "mdset.range_invalid",
                    field = t!("mdterm.settings.font_size"),
                    min = FONT_SIZE_RANGE.start().to_string(),
                    max = FONT_SIZE_RANGE.end().to_string()
                )),
            },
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

    fn row(&self, label: String, field: Field, short: bool, hint: Option<String>, cx: &App) -> Div {
        let input = Input::new(&self.inputs[&field]).small();
        let body = if short { h_flex().child(div().w(LabelWidth::Short.px(cx)).flex_none().child(input)) } else { h_flex().child(div().flex_1().child(input)) };
        let body = body.gap(dialog_kit::row_gap(cx)).items_center().when_some(hint, |r, h| r.child(dialog_kit::hint_text(h, cx)));
        v_flex()
            .child(dialog_kit::field_row(label, LabelWidth::Long, body, cx))
            .when_some(self.errors.get(&field).cloned(), |d, e| d.child(dialog_kit::error_text(e, cx)))
    }

    /// 셸 고르기(2026-11-13 사용자: 글 칸 대신 드롭다운): 자동·PowerShell 7·Windows PowerShell·cmd·Git Bash. 설정 파일에 손으로 적은
    /// 다른 값(실행 파일 경로)은 그대로 한 줄 더 보인다. 고르면 글 칸에 쓴 것과 같은 검사(셸을 찾을 수 있나)를 거친다.
    fn shell_row(&self, current: &str, cx: &mut Context<Self>) -> Div {
        let mut options: Vec<(String, SharedString)> = vec![
            ("auto".into(), t!("mdterm.settings.shell_auto").into()),
            ("pwsh".into(), "PowerShell 7".into()),
            ("powershell".into(), "Windows PowerShell".into()),
            ("cmd".into(), "cmd".into()),
            ("gitbash".into(), "Git Bash".into()),
        ];
        let cur = current.trim();
        let cur = if cur.is_empty() { "auto" } else { cur };
        let now = match options.iter().position(|(v, _)| v.eq_ignore_ascii_case(cur)) {
            Some(i) => i,
            None => {
                options.push((cur.to_string(), cur.to_string().into()));
                options.len() - 1
            }
        };
        let values: Vec<String> = options.iter().map(|(v, _)| v.clone()).collect();
        let weak = cx.weak_entity();
        let picker = crate::ext::settings_ui::pick_dropdown(
            "mdterm-shell",
            now,
            options.into_iter().enumerate().map(|(i, (_, label))| (i, label)).collect(),
            move |i: usize, _, cx| {
                let Some(v) = values.get(i).cloned() else { return };
                let _ = weak.update(cx, |p, cx| p.apply(Field::Shell, &v, cx));
            },
            cx,
        );
        v_flex()
            .child(dialog_kit::field_row(t!("mdterm.settings.shell"), LabelWidth::Long, picker, cx))
            .when_some(self.errors.get(&Field::Shell).cloned(), |d, e| d.child(dialog_kit::error_text(e, cx)))
    }

    /// 시험용: 칸에 글을 쳤을 때와 같다.
    #[cfg(test)]
    pub(crate) fn type_for_test(&mut self, which: &str, text: &str, cx: &mut Context<Self>) {
        let field = match which {
            "shell" => Field::Shell,
            "scrollback" => Field::Scrollback,
            _ => Field::FontSize,
        };
        self.apply(field, text, cx);
    }

    #[cfg(test)]
    pub(crate) fn error_count_for_test(&self) -> usize {
        self.errors.len()
    }
}

impl Render for TerminalPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = prefs_of(cx);
        let check = |id: &'static str, label: String, on: bool, set: fn(&mut TerminalPrefs, bool), cx: &mut Context<Self>| {
            Checkbox::new(id).small().label(label).checked(on).on_click(cx.listener(move |_, v: &bool, _, cx| {
                let v = *v;
                update(cx, move |p| set(p, v));
                cx.notify();
            }))
        };
        v_flex()
            .id("mdterm-page")
            .gap(dialog_kit::row_gap(cx))
            .child(self.shell_row(&p.shell, cx))
            .child(self.row(t!("mdterm.settings.scrollback"), Field::Scrollback, true, None, cx))
            .child(self.row(t!("mdterm.settings.font_size"), Field::FontSize, true, Some(t!("mdterm.settings.font_size_hint")), cx))
            .child(check("mdterm-blink", t!("mdterm.settings.blink"), p.cursor_blink, |p, v| p.cursor_blink = v, cx))
            .child(check("mdterm-paste", t!("mdterm.settings.confirm_paste"), p.confirm_paste, |p, v| p.confirm_paste = v, cx))
            .child(check("mdterm-docdir", t!("mdterm.settings.start_doc_dir"), p.start_in_document_dir, |p, v| p.start_in_document_dir = v, cx))
            .child(
                div()
                    .id("mdterm-docenv-tip")
                    .tooltip(|window, cx| gpui_kit::component::tooltip::Tooltip::new(t!("mdterm.settings.document_env_tip")).build(window, cx))
                    .child(check("mdterm-docenv", t!("mdterm.settings.document_env"), p.document_env, |p, v| p.document_env = v, cx)),
            )
            .child(dialog_kit::hint_text(t!("mdterm.settings.next_terminal"), cx))
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn defaults_are_safe_and_out_of_range_values_are_fixed() {
        let p = TerminalPrefs::default();
        assert_eq!((p.shell.as_str(), p.scrollback, p.cursor_blink, p.confirm_paste, p.font_size), ("auto", 5_000, true, true, 0.0));
        assert!(p.start_in_document_dir && !p.document_env, "문서 경로 환경 변수는 기본 끔");
        let p = TerminalPrefs { scrollback: 3, shell: " ".into(), font_size: 200.0, ..Default::default() }.sanitized();
        assert_eq!((p.scrollback, p.shell.as_str(), p.font_size), (500, "auto", 0.0));
        let p: TerminalPrefs = toml_edit::de::from_str("scrollback = 1000\nfont_size = 15\n").unwrap();
        assert_eq!((p.scrollback, p.font_size, p.shell.as_str(), p.start_in_document_dir), (1000, 15.0, "auto", true));
    }

    #[test]
    fn start_dir_prefers_the_document_folder_then_the_explorer_root() {
        let dir = tempfile::tempdir().unwrap();
        let docs = dir.path().join("docs");
        let root = dir.path().join("root");
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::create_dir_all(&root).unwrap();
        let doc = docs.join("a.md");
        let roots = vec![dir.path().join("없는 폴더").display().to_string(), root.display().to_string()];
        assert_eq!(start_dir(true, Some(&doc), &roots), Some(docs.clone()));
        assert_eq!(start_dir(true, None, &roots), Some(root.clone()), "저장 안 한 문서 = 탐색기 뿌리(있는 폴더)");
        assert_eq!(start_dir(false, Some(&doc), &roots), lumi_terminal_view::home_dir(), "끄면 홈");
        assert_eq!(start_dir(true, None, &[]), lumi_terminal_view::home_dir());
    }

    #[test]
    fn document_env_is_off_by_default_and_has_only_the_document_path() {
        let doc = Path::new("C:/글/a\r\nb.md");
        let names = |v: &[(String, String)]| v.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>();
        assert_eq!(names(&document_env(false, Some(doc))), ["TERM_PROGRAM"]);
        let on = document_env(true, Some(doc));
        assert_eq!(names(&on), ["TERM_PROGRAM", "LUMI_DOC"]);
        assert!(!on[1].1.contains(['\r', '\n']));
        for (k, _) in &on {
            let lower = k.to_lowercase();
            assert!(!["pass", "secret", "token", "key", "user", "url"].iter().any(|w| lower.contains(w)), "{k}");
        }
    }

    /// 입력 경로는 사용자 입력뿐이다: 이 파일 밖(AI·스크립트·MCP …)이 패널로 글을 보내는 코드가 없고,
    /// AI·스크립트·MCP 모듈 크레이트는 터미널 크레이트에 기대지 않는다.
    #[test]
    fn only_the_terminal_module_can_write_to_a_session() {
        fn walk(dir: &Path, hits: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                let name = p.file_name().unwrap().to_string_lossy().to_string();
                if p.is_dir() {
                    if name != "ui_tests" {
                        walk(&p, hits);
                    }
                } else if name.ends_with(".rs") && name != "terminal.rs" && name != "ui_tests.rs" {
                    let text = std::fs::read_to_string(&p).unwrap();
                    for (i, l) in text.lines().enumerate() {
                        if l.trim_start().starts_with("//") {
                            continue;
                        }
                        let bad = l.contains("TerminalPanelHandle")
                            || l.contains("lumi_terminal::")
                            || l.contains("lumi_terminal_view::")
                            || (l.contains("TerminalPanel") && (l.contains(".paste_now(") || l.contains(".new_terminal(") || l.contains("send_text")));
                        if bad {
                            hits.push(format!("{}:{}: {}", p.display(), i + 1, l.trim()));
                        }
                    }
                }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut hits = Vec::new();
        walk(&root.join("src"), &mut hits);
        assert!(hits.is_empty(), "터미널 모듈 밖에서 터미널에 접근한다:\n{}", hits.join("\n"));
        for m in std::fs::read_dir(root.join("modules")).unwrap().flatten() {
            let toml = std::fs::read_to_string(m.path().join("Cargo.toml")).unwrap_or_default();
            assert!(!toml.contains("lumi-terminal"), "{} 가 터미널에 기댄다", m.path().display());
        }
    }

    /// 도구 창 탭 아이콘은 서로 다르다(같은 아이콘이면 활동 바에서 구별되지 않는다).
    #[test]
    fn tool_tab_icons_are_unique() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut icons = Vec::new();
        for f in ["main.rs", "ext.rs"] {
            let text = std::fs::read_to_string(root.join(f)).unwrap();
            // `ToolTab::new(` 마다 다음 `ToolTab::new(` 앞까지의 첫 `.icon(…)`
            let parts: Vec<&str> = text.split("ToolTab::new(").skip(1).collect();
            for part in parts {
                if let Some(i) = part.find(".icon(") {
                    let icon = part[i + 6..].split(')').next().unwrap_or("").rsplit("::").next().unwrap_or("").to_string();
                    if !icon.is_empty() {
                        icons.push(icon);
                    }
                }
            }
        }
        assert!(icons.contains(&"Terminal".to_string()), "{icons:?}");
        let mut seen = std::collections::BTreeSet::new();
        let dups: Vec<_> = icons.iter().filter(|i| !seen.insert(i.to_string())).collect();
        assert!(dups.is_empty(), "겹친 도구 창 아이콘: {dups:?} / {icons:?}");
    }
}
