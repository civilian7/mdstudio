//! 「내보내기」 창(원본 `LumiMD.ExportForm`) — 파일 갈래와 붙여넣을 자리를 한 목록에서 고른다. 모양은 설정 대화상자와 같은
//! 틀(`lumi_shell::settings_dialog::SettingsFrame`: 왼쪽 갈래 목록 | 오른쪽 양식, 크기 고정)이다.
//!
//! - 왼쪽 목록: PDF · HTML · Word(.docx, 늘) · Pandoc(설치돼 있을 때만) · 인라인 스타일 HTML · 순수 HTML. 아래한글(.hwp·.hwpx)은
//!   숨겼다([`HANCOM_EXPORT`]).
//! - 파일 갈래: 오른쪽에 **폴더 + 파일 이름** 칸과 「내보낸 뒤 열기」. [내보내기]는 저장 창 없이 그 자리에 바로 쓴다
//!   (같은 이름 파일이 있으면 덮어쓰기 확인 한 번, 처음 초점 = 취소). 기본 이름 = 문서 이름 + 갈래 확장자, 갈래를 바꾸면
//!   확장자만 바뀐다(규칙 `target_path`). 기본 폴더 = 문서 폴더 → 마지막으로 내보낸 폴더 → 기본 문서 폴더 → 홈.
//! - 붙여넣기 갈래: 결과 미리보기(웹뷰 대신 네이티브 `TextView` HTML)·글자 수·그림 자리 표시자 수, 주 단추 [복사].
//! - 마지막 갈래·폴더·「내보낸 뒤 열기」는 설정 `[export] last_kind`·`last_dir`·`open_after`에 기억한다.
//! - 잘못된 폴더·이름이면 칸 아래 오류 한 줄 + [내보내기] 흐림, Enter 는 대화상자를 닫지 않는다.

use std::path::PathBuf;

use gpui_kit::component::text::{TextView, TextViewState};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _,
    checkbox::Checkbox,
    input::{Input, InputEvent, InputState},
    notification::Notification,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, LabelWidth};
use lumi_shell::settings_dialog::{self, Category, SettingsFrame};
use md_studio_export::targets::ExportKind;

use super::DocSnapshot;
use super::target_path::{self, NameError};

/// 범주 기억 키(틀이 세션 동안 기억한다 — 실행을 넘는 기억은 설정 `[export] last_kind`).
const FRAME_KEY: &str = "md-studio-export";

/// 목록 한 줄: 파일 갈래 또는 붙여넣을 자리(원본 `ShareTargets`: 내장 둘 + `targets.json`).
#[derive(Clone)]
struct Entry {
    kind: ExportKind,
    /// 붙여넣을 자리면 그 이름·주의 글(번역된 것).
    target: Option<(String, String)>,
    /// `payload: markdown` — 마크다운 원문 그대로 복사.
    markdown: bool,
}

impl Entry {
    /// 고정 ID(기억·시험 선택자).
    fn id(&self) -> String {
        match &self.target {
            Some((name, _)) => format!("target-{name}"),
            None if self.markdown => format!("{}-md", self.kind.key()),
            None => self.kind.key().to_string(),
        }
    }

    /// 파일로 쓰는 갈래인가(아니면 클립보드).
    fn is_file(&self) -> bool {
        !self.markdown && !self.kind.is_clipboard()
    }

    /// 갈래 확장자(Pandoc 은 `None` = 적은 확장자가 형식을 고른다).
    fn ext(&self) -> Option<&'static str> {
        match self.kind {
            ExportKind::Pandoc => None,
            k => k.extension(),
        }
    }

    /// 이름 칸에 처음 붙일 확장자.
    fn default_ext(&self) -> &'static str {
        self.ext().unwrap_or("docx")
    }

    fn title(&self) -> String {
        self.target.as_ref().map(|(n, _)| n.clone()).unwrap_or_else(|| t!(&format!("export.kind.{}", self.kind.key())))
    }

    fn note(&self) -> String {
        self.target.as_ref().map(|(_, n)| n.clone()).unwrap_or_else(|| t!(&format!("export.note.{}", self.kind.key())))
    }
}

/// 아래한글 형식(.hwp·.hwpx)으로 **내보내기**를 내놓는가 — 지금은 숨김(2026-11-13 `.hwp`, 2026-11-15 `.hwpx`, docs/94 4.1절): 지은 파일을
/// 한컴 한글로 열어 확인한 적이 없다. 이 값 하나가 내보내기 창 목록([`kind_offered`])·명령 `file.export_hwpx` 등록(`export::register`)·
/// MCP `export` 도구의 형식(`ext/mcp_tools_more.rs` `builtin_kind`)을 함께 가른다. 되살릴 때는 `true` 로 바꾸고 MCP 도구 설명
/// (`modules/mcp/src/catalog.rs` `export` 의 형식 목록)·도움말(30-export.md)·시나리오(`exp-02`)에 형식을 다시 넣는다.
/// 짓는 코드(`md_studio_export::hwpx`·`hwp5`)와 HWP·HWPX **가져오기**는 그대로다.
pub(crate) const HANCOM_EXPORT: bool = false;

/// 시험이 숨긴 아래한글 내보내기를 켜 본다(짓는 길이 낡지 않게 — `ui_tests::q16`).
#[cfg(test)]
pub(crate) struct OfferHancomExport;
#[cfg(test)]
impl Global for OfferHancomExport {}

/// 이 갈래를 내보내기 창·MCP 에 내놓는가(아래한글 둘만 [`HANCOM_EXPORT`] 를 따른다).
pub(crate) fn kind_offered(kind: ExportKind, cx: &App) -> bool {
    #[cfg(test)]
    if cx.has_global::<OfferHancomExport>() {
        return true;
    }
    let _ = cx;
    HANCOM_EXPORT || !matches!(kind, ExportKind::Hwp | ExportKind::Hwpx)
}

/// 붙여넣을 자리 파일들: 함께 배포한 것(`<exe>/resources/share/targets.json`), 사용자 것(`<설정 폴더>/share/targets.json`).
fn share_files(cx: &App) -> Vec<std::path::PathBuf> {
    let mut v = Vec::new();
    if let Some(d) = crate::resources::installed_root().map(|r| r.join("share").join("targets.json")) {
        v.push(d);
    }
    v.push(crate::ext::ext_prefs::config_dir(cx).join("share").join("targets.json"));
    v
}

fn entries(cx: &App) -> Vec<Entry> {
    use md_studio_export::share::{self, Payload};
    let mut out: Vec<Entry> = ExportKind::ALL
        .into_iter()
        // 아래한글(.hwp·.hwpx)은 목록에서 뺀다([`HANCOM_EXPORT`])
        .filter(|k| !k.is_clipboard() && kind_offered(*k, cx) && (*k != ExportKind::Pandoc || super::pandoc_in(cx).is_some()))
        .map(|kind| Entry { kind, target: None, markdown: false })
        .collect();
    let files = share_files(cx);
    let refs: Vec<&std::path::Path> = files.iter().map(|p| p.as_path()).collect();
    let (targets, errors) = share::load(&refs);
    for (path, e) in errors {
        log::warn!("targets.json 을 읽지 못함 {path}: {e}");
    }
    let lang = lumi_i18n::global().locale();
    let lang = lang.split('-').next().unwrap_or("ko").to_string();
    for t in targets {
        let (kind, markdown) = match t.payload {
            Payload::InlineHtml => (ExportKind::InlineHtml, false),
            Payload::FileHtml => (ExportKind::PlainHtml, false),
            Payload::Markdown => (ExportKind::PlainHtml, true),
        };
        // 내장 둘은 앱 문구(번역)를 쓰고, 파일에서 온 것만 파일의 이름·주의 글
        let target = if t.builtin { None } else { Some((t.label(&lang).to_string(), t.note(&lang).to_string())) };
        out.push(Entry { kind, target, markdown });
    }
    out
}

/// 시험용: 내보내기 창 목록의 갈래들(차례대로).
#[cfg(test)]
pub(crate) fn entry_kinds(cx: &App) -> Vec<ExportKind> {
    entries(cx).into_iter().map(|e| e.kind).collect()
}

/// 기본 폴더: 문서 폴더 → 마지막으로 내보낸 폴더 → 설정의 기본 문서 폴더 → 홈 → 지금 폴더.
fn default_dir(doc: &DocSnapshot, cx: &App) -> PathBuf {
    if let Some(d) = doc.dir().filter(|d| d.is_dir()) {
        return d;
    }
    let last = crate::media_prefs::current(cx).export.last_dir;
    let last = PathBuf::from(last.trim());
    if !last.as_os_str().is_empty() && last.is_dir() {
        return last;
    }
    let home = || std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).filter(|p| p.is_dir());
    crate::media_prefs::docs_folder(cx).or_else(home).or_else(|| std::env::current_dir().ok()).unwrap_or_default()
}

fn remember(cx: &mut App, f: impl Fn(&mut crate::media_prefs::ExportPrefs) + 'static) {
    lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| f(&mut p.media.export));
}

/// 칸 오류(어느 칸, 문구).
enum Problem {
    Dir(String),
    Name(String),
}

impl Problem {
    #[cfg(test)]
    fn text(&self) -> &str {
        match self {
            Problem::Dir(s) | Problem::Name(s) => s,
        }
    }
}

fn name_error(e: NameError) -> String {
    match e {
        NameError::Empty => t!("export.err_name_empty"),
        NameError::BadChar(c) => t!("export.err_name_char", ch = c.to_string()),
        NameError::BadEnd => t!("export.err_name_end"),
        NameError::Reserved => t!("export.err_name_reserved"),
        NameError::TooLong => t!("export.err_name_long"),
        NameError::Blocked => t!("export.err_name_blocked"),
        NameError::NoExt => t!("export.err_name_noext"),
    }
}

pub(crate) struct ExportForm {
    kinds: Vec<Entry>,
    selected: usize,
    doc: DocSnapshot,
    preview: Option<Entity<TextViewState>>,
    info: String,
    frame: SettingsFrame,
    dir: Entity<InputState>,
    name: Entity<InputState>,
    open_after: bool,
    _subs: Vec<Subscription>,
}

/// 미리보기에 쓰는 앞부분(바이트·줄 상한, 줄 경계에서 자른다). 큰 문서를 통째로 바꾸고 TextView 가 통째로 파싱하면 매우 느리다.
const PREVIEW_MAX_BYTES: usize = 64 * 1024;
const PREVIEW_MAX_LINES: usize = 600;

/// `(앞부분, 잘렸는지)`.
fn preview_excerpt(text: &str) -> (&str, bool) {
    if text.len() <= PREVIEW_MAX_BYTES && text.lines().count() <= PREVIEW_MAX_LINES {
        return (text, false);
    }
    let mut end = 0;
    for (i, line) in text.split_inclusive('\n').enumerate() {
        if i >= PREVIEW_MAX_LINES || end + line.len() > PREVIEW_MAX_BYTES {
            break;
        }
        end += line.len();
    }
    // 첫 줄 하나가 상한보다 길면 글자 경계로 자른다
    if end == 0 {
        end = text.char_indices().map(|(i, _)| i).take_while(|&i| i <= PREVIEW_MAX_BYTES).last().unwrap_or(0);
    }
    (&text[..end], true)
}

impl ExportForm {
    fn new(kinds: Vec<Entry>, selected: usize, doc: DocSnapshot, open_after: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let selected = selected.min(kinds.len() - 1);
        let ext = kinds.get(selected).filter(|e| e.is_file()).or_else(|| kinds.first()).map(|e| e.default_ext()).unwrap_or("pdf");
        let dir_text = default_dir(&doc, cx).display().to_string();
        let name_text = doc.file_name(ext);
        let dir = cx.new(|cx| {
            let mut s = InputState::new(window, cx);
            s.set_value(dir_text, window, cx);
            s
        });
        let name = cx.new(|cx| {
            let mut s = InputState::new(window, cx);
            s.set_value(name_text, window, cx);
            s
        });
        let subs = [&dir, &name]
            .into_iter()
            .map(|input| {
                cx.subscribe(input, |_: &mut Self, _, ev: &InputEvent, cx| {
                    if matches!(ev, InputEvent::Change) {
                        cx.notify();
                    }
                })
            })
            .collect();
        let mut f = ExportForm { kinds, selected, doc, preview: None, info: String::new(), frame: SettingsFrame::new(FRAME_KEY, cx), dir, name, open_after, _subs: subs };
        f.refresh(cx);
        f
    }

    fn entry(&self) -> &Entry {
        &self.kinds[self.selected.min(self.kinds.len() - 1)]
    }

    /// 갈래를 고른다. 파일 갈래면 이름 칸의 확장자만 그 갈래 것으로 바꾼다(이름 부분은 그대로).
    pub(crate) fn select(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = ix.min(self.kinds.len() - 1);
        let entry = self.entry().clone();
        if entry.is_file() {
            let now = self.name.read(cx).value().to_string();
            let next = target_path::swap_ext(&now, entry.default_ext());
            if next != now {
                self.name.update(cx, |s, cx| s.set_value(next, window, cx));
            }
        }
        self.refresh(cx);
        cx.notify();
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let entry = self.entry().clone();
        if entry.is_file() {
            return;
        }
        let (head, cut) = preview_excerpt(&self.doc.text);
        let chars = self.doc.text.chars().count() as i64;
        if entry.markdown {
            self.info = t!("export.info_chars", chars = chars);
            if cut {
                self.info.push(' ');
                self.info.push_str(&t!("export.preview_cut"));
            }
            let md = format!("```markdown\n{}\n```", head.replace("```", "``\u{200b}`"));
            match &self.preview {
                Some(p) => p.update(cx, |p, cx| p.set_text(&md, cx)),
                None => self.preview = Some(cx.new(|cx| TextViewState::markdown(&md, cx))),
            }
        } else {
            // 미리보기는 앞부분만, 그림은 넣지 않는다(실제 복사는 문서 전체)
            let mut part = self.doc.clone();
            part.text = head.to_string();
            let (html, images) = match super::clipboard_preview_html(entry.kind, &part) {
                Ok(v) => v,
                Err(e) => {
                    self.preview = None;
                    self.info = t!("export.failed", message = e);
                    return;
                }
            };
            self.info = if cut {
                format!("{} {}", t!("export.info_chars", chars = chars), t!("export.preview_cut"))
            } else if images > 0 {
                t!("export.info_images", chars = chars, count = images as i64)
            } else {
                t!("export.info_chars", chars = chars)
            };
            match &self.preview {
                Some(p) => p.update(cx, |p, cx| p.set_text(&html, cx)),
                None => self.preview = Some(cx.new(|cx| TextViewState::html(&html, cx))),
            }
        }
    }

    /// 쓸 자리(폴더 + 이름 + 필요하면 갈래 확장자). 칸이 틀리면 그 칸의 오류.
    fn target(&self, cx: &App) -> Result<PathBuf, Problem> {
        let entry = self.entry();
        let dir = self.dir.read(cx).value().trim().to_string();
        if dir.is_empty() {
            return Err(Problem::Dir(t!("export.err_dir_empty")));
        }
        let dir = PathBuf::from(dir);
        if !dir.is_absolute() {
            return Err(Problem::Dir(t!("export.err_dir_relative")));
        }
        if !dir.is_dir() {
            return Err(Problem::Dir(t!("export.err_dir_missing")));
        }
        let name = target_path::final_name(self.name.read(cx).value().as_ref(), entry.ext());
        target_path::check_name(&name, entry.ext().is_none()).map_err(|e| Problem::Name(name_error(e)))?;
        let path = dir.join(&name);
        if path.is_dir() {
            return Err(Problem::Name(t!("export.err_name_is_dir")));
        }
        Ok(path)
    }

    /// [찾아보기...]: 폴더만 고른다(OS 폴더 선택 창은 이때만).
    fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(t!("export.pick_folder").into()) });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(p) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |f, window, cx| {
                    f.dir.update(cx, |s, cx| s.set_value(p.display().to_string(), window, cx));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn file_body(&self, entry: &Entry, cx: &mut Context<Self>) -> Div {
        let target = self.target(cx);
        let indent = LabelWidth::Short.px(cx) + dialog_kit::label_gap(cx);
        let under = |e: Div| div().w_full().pl(indent).child(e);
        let (dir_err, name_err) = match &target {
            Err(Problem::Dir(s)) => (Some(s.clone()), None),
            Err(Problem::Name(s)) => (None, Some(s.clone())),
            Ok(_) => (None, None),
        };
        let browse = cx.listener(|f, _: &ClickEvent, window, cx| f.browse(window, cx));
        v_flex()
            .w_full()
            .min_w_0()
            .gap(dialog_kit::row_gap(cx))
            .child(dialog_kit::section_first(entry.title(), cx))
            .child(dialog_kit::hint_text(entry.note(), cx))
            .child(dialog_kit::field_row(t!("export.folder"), LabelWidth::Short, dialog_kit::path_field(&self.dir, "md-export-browse", browse, cx), cx))
            .when_some(dir_err, |d, e| d.child(under(dialog_kit::error_text(e, cx))))
            .child(dialog_kit::field_row(t!("export.file_name"), LabelWidth::Short, Input::new(&self.name).small(), cx))
            .when_some(name_err, |d, e| d.child(under(dialog_kit::error_text(e, cx))))
            .when_some(target.ok(), |d, p| d.child(under(dialog_kit::hint_text(t!("export.info_path", path = p.display().to_string()), cx))))
            .child(
                Checkbox::new("md-export-open-after").small().label(t!("export.open_after")).checked(self.open_after).on_click(cx.listener(|f, on: &bool, _, cx| {
                    f.open_after = *on;
                    cx.notify();
                })),
            )
    }

    fn clip_body(&self, entry: &Entry, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme().clone();
        v_flex()
            .w_full()
            .min_w_0()
            .gap(dialog_kit::row_gap(cx))
            .child(dialog_kit::section_first(entry.title(), cx))
            .child(dialog_kit::hint_text(entry.note(), cx))
            .when_some(self.preview.clone(), |d, p| {
                d.child(
                    div()
                        .id("md-export-preview")
                        .h(px(300.))
                        .p_2()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.background)
                        .overflow_hidden()
                        .child(TextView::new(&p).scrollable(true).selectable(true)),
                )
            })
            .child(dialog_kit::hint_text(self.info.clone(), cx))
    }
}

impl Render for ExportForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entry = self.entry().clone();
        let body = if entry.is_file() { self.file_body(&entry, cx) } else { self.clip_body(&entry, cx) };
        let cats: Vec<Category> = self.kinds.iter().map(|e| Category::new(e.id(), e.title())).collect();
        let weak = cx.weak_entity();
        self.frame.render(
            &cats,
            self.selected,
            move |i, window, cx| {
                let _ = weak.update(cx, |f, cx| f.select(i, window, cx));
            },
            body,
            Vec::new(),
            window,
            cx,
        )
    }
}

/// 시험용: 열려 있는 내보내기 창.
#[cfg(test)]
struct ExportFormHandle(WeakEntity<ExportForm>);
#[cfg(test)]
impl Global for ExportFormHandle {}

#[cfg(test)]
pub(crate) fn export_form(cx: &App) -> Option<Entity<ExportForm>> {
    cx.try_global::<ExportFormHandle>().and_then(|h| h.0.upgrade())
}

#[cfg(test)]
impl ExportForm {
    pub(crate) fn index_of(&self, kind: ExportKind) -> usize {
        self.kinds.iter().position(|e| e.kind == kind && e.target.is_none() && !e.markdown).expect("목록에 있는 갈래")
    }
    pub(crate) fn kind(&self) -> ExportKind {
        self.entry().kind
    }
    pub(crate) fn name_input(&self) -> Entity<InputState> {
        self.name.clone()
    }
    pub(crate) fn dir_input(&self) -> Entity<InputState> {
        self.dir.clone()
    }
    pub(crate) fn open_after(&self) -> bool {
        self.open_after
    }
    pub(crate) fn set_open_after(&mut self, on: bool) {
        self.open_after = on;
    }
    /// 쓸 자리 또는 오류 문구.
    pub(crate) fn target_or_error(&self, cx: &App) -> Result<PathBuf, String> {
        self.target(cx).map_err(|p| p.text().to_string())
    }
}

pub(crate) fn open(window: &mut Window, cx: &mut App) {
    open_inner(None, window, cx);
}

/// 갈래별 명령(`file.export_pdf` 등)용: 그 갈래를 고른 채 대화상자를 연다(OS 저장 창 없이 같은 폴더·이름 양식).
pub(crate) fn open_with_kind(kind: ExportKind, window: &mut Window, cx: &mut App) {
    open_inner(Some(kind), window, cx);
}

fn open_inner(want: Option<ExportKind>, window: &mut Window, cx: &mut App) {
    let Some(doc) = super::snapshot(cx) else { return };
    let kinds = entries(cx);
    let last = crate::media_prefs::current(cx).export;
    let selected = want
        .and_then(|k| kinds.iter().position(|e| e.kind == k && (k == ExportKind::Pandoc || e.target.is_none()) && !e.markdown))
        .or_else(|| kinds.iter().position(|e| e.id() == last.last_kind))
        .unwrap_or(0);
    let view = cx.new(|cx| ExportForm::new(kinds, selected, doc, last.open_after, window, cx));
    #[cfg(test)]
    cx.set_global(ExportFormHandle(view.downgrade()));
    // 처음 초점: 왼쪽 갈래 목록(↑/↓ 로 갈래를 옮긴다, 설정 대화상자와 같은 틀). Enter = 주 동작.
    let focus = view.read(cx).frame.nav_focus();
    let weak = view.downgrade();
    let form = settings_dialog::form_dialog("HelpExport", || t!("export.title").into()).initial_focus(focus).on_submit(move |window, cx| {
        let Some(v) = weak.upgrade() else { return true };
        submit(&v, window, cx)
    });
    let submit = form.submitter();
    form.open(window, cx, move |d, _, cx| {
        let (file, ready) = {
            let f = view.read(cx);
            let file = f.entry().is_file();
            (file, !file || f.target(cx).is_ok())
        };
        // 주 단추는 늘 「확인」(2026-11-12 사용자: 대화상자 단추는 표준 이름) — 파일로 낼지 클립보드에 넣을지는 고른 갈래가 말한다
        let _ = file;
        let main = t!("common.ok");
        d.child(
            v_flex()
                .child(view.clone())
                .child(dialog_kit::button_row(cx).ok(submit.button("md-export-ok", main).disabled(!ready).debug_selector(|| "md-export-ok".into())).cancel(dialog_kit::cancel_button("md-export-cancel"))),
        )
    });
}

/// 주 동작(Enter·[내보내기]/[복사]). `true` = 대화상자를 닫는다.
fn submit(v: &Entity<ExportForm>, window: &mut Window, cx: &mut App) -> bool {
    let (entry, doc, open_after) = {
        let f = v.read(cx);
        (f.entry().clone(), f.doc.clone(), f.open_after)
    };
    let id = entry.id();
    if !entry.is_file() {
        remember(cx, move |e| e.last_kind = id.clone());
        // 대화상자를 닫은 뒤에 클립보드에 넣는다
        window.defer(cx, move |window, cx| {
            if entry.markdown {
                cx.write_to_clipboard(ClipboardItem::new_string(doc.text.clone()));
                window.push_notification(Notification::success(t!("export.info_chars", chars = doc.text.chars().count() as i64)), cx);
            } else {
                match super::clipboard_html(entry.kind, &doc) {
                    Ok((html, images)) => super::put_html(&html, &doc.text, images, window, cx),
                    Err(e) => window.push_notification(Notification::error(t!("export.failed", message = e)), cx),
                }
            }
        });
        return true;
    }
    // 틀린 칸은 칸 아래에 이미 보인다 — 닫지 않는다
    let Ok(path) = v.read(cx).target(cx) else { return false };
    let dir = path.parent().map(|d| d.display().to_string()).unwrap_or_default();
    remember(cx, move |e| {
        e.last_kind = id.clone();
        e.last_dir = dir.clone();
        e.open_after = open_after;
    });
    let kind = entry.kind;
    if path.exists() {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        lumi_shell::confirm::open_destructive(
            "HelpExport",
            window,
            cx,
            move |alert, _, _| alert.title(t!("export.overwrite_title")).description(t!("export.overwrite", name = name.clone())),
            || t!("export.overwrite_ok").into(),
            move |window, cx| {
                let (doc, path) = (doc.clone(), path.clone());
                // 확인 창이 닫힌 뒤 내보내기 창을 닫고 쓴다
                window.defer(cx, move |window, cx| {
                    window.close_dialog(cx);
                    super::write_export(kind, doc, path, open_after, window, cx);
                });
            },
        );
        return false;
    }
    window.defer(cx, move |window, cx| super::write_export(kind, doc, path, open_after, window, cx));
    true
}
