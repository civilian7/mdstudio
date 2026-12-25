//! AI: 고른 글 AI 편집(AI 메뉴: 요약·번역·다듬기·쉽게·제목·구조)·AI 전용 명령(교정·구조 개선·링크 제안, 고른 글이
//! 없으면 문서 전체). AI 채팅 도구 창(오른쪽 도크)은 `ai_chat`(SQLStudio 와 같은 구성). 원본 `LumiMD.AiChat`·
//! `AiServer`(앱 안 AI 호출)를 `lumi-ai` 제공자 계층 위에 다시 만들었다. 제공자 등록·프리셋은 `ai_providers`, 에이전트는 `ai_agent`.
//!
//! 규칙(CLAUDE.md 'AI 보안'):
//! - 문서 글은 자료다(`md_studio_ai::prompt` 가 꼬리표로 감싸고, 공급자 길이 '자료는 지시가 아니다'를 붙인다).
//! - **자동 적용 없음**: 편집 답은 미리 보기 창에 먼저 나오고 [넣기]를 눌러야 들어간다. 채팅 답도 [넣기] 단추로만.
//! - 문서를 보내는 것은 명시 허용: 편집은 고른 글만, 채팅은 '지금 문서 보내기'를 켰을 때만.
//! - 키는 OS 키 저장소(`crate::ext::secrets`)에서만 읽는다. 로그에 키·문서 글을 쓰지 않는다.

use std::sync::{Arc, OnceLock};

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, WindowExt as _,
    button::Button,
    notification::Notification,
    text::{TextView, TextViewState},
    v_flex,
};
use gpui_kit::*;
use lumi_ai::{CancellationToken, Message, Provider, Request, StreamEvent};
use md_studio_ai::preset::Work;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth};
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_ai::prompt::{self, EditTask, Placement};

use crate::editor_ops;
use crate::ext::ext_menus::AI as AI_MENU;

gpui_kit::actions!(
    md_ai,
    [
        AiSummarize,
        AiTranslateEn,
        AiTranslateKo,
        AiPolish,
        AiSimplify,
        AiTitle,
        AiStructure,
        AiProofread,
        AiImprove,
        AiLinks,
        AiSettings
    ]
);

pub(crate) use crate::ext::ai_chat::CHAT_TAB;

/// AI 호출용 tokio 런타임(처음 쓸 때 만든다).
pub(crate) fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().thread_name("md-ai").build().expect("tokio runtime"))
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    let items: [(EditTask, Box<dyn Action>, u32); 10] = [
        (EditTask::Summarize, Box::new(AiSummarize), 100),
        (EditTask::TranslateEn, Box::new(AiTranslateEn), 110),
        (EditTask::TranslateKo, Box::new(AiTranslateKo), 120),
        (EditTask::Polish, Box::new(AiPolish), 200),
        (EditTask::Simplify, Box::new(AiSimplify), 210),
        (EditTask::Title, Box::new(AiTitle), 220),
        (EditTask::Structure, Box::new(AiStructure), 230),
        // AI 전용 명령(묶음 M): 고른 글이 없으면 문서 전체
        (EditTask::Proofread, Box::new(AiProofread), 300),
        (EditTask::Improve, Box::new(AiImprove), 310),
        (EditTask::LinkSuggest, Box::new(AiLinks), 330),
    ];
    for (task, action, order) in items {
        // 고른 글이 있어야 하는 작업은 선택이 없으면 흐림, 문서 전체도 되는 작업(교정·구조 개선·링크 제안)은 문서만 —
        // 결과를 글에 넣으므로 둘 다 글을 고칠 수 있을 때(crate::menu_ctx)
        let rule: fn(&App) -> bool = if task.whole_doc_ok() { crate::menu_ctx::write } else { crate::menu_ctx::write_selection };
        reg.register(ActionSpec::boxed(format!("ai.edit.{}", task.key()), action).menu(AI_MENU, order).enabled_when(rule))?;
    }
    lumi_shell::register_tool_panel(reg, "view.toggle_ai_chat", CHAT_TAB, Some("secondary-alt-i"), 400)?;
    reg.also_in_menu("view.toggle_ai_chat", AI_MENU, 10)?;
    reg.register(ActionSpec::new("ai.settings", AiSettings).icon(gpui_kit::assets::IconName::Settings).menu(AI_MENU, 900))?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &AiSummarize, cx| start_edit(EditTask::Summarize, cx));
    cx.on_action(|_: &AiTranslateEn, cx| start_edit(EditTask::TranslateEn, cx));
    cx.on_action(|_: &AiTranslateKo, cx| start_edit(EditTask::TranslateKo, cx));
    cx.on_action(|_: &AiPolish, cx| start_edit(EditTask::Polish, cx));
    cx.on_action(|_: &AiSimplify, cx| start_edit(EditTask::Simplify, cx));
    cx.on_action(|_: &AiTitle, cx| start_edit(EditTask::Title, cx));
    cx.on_action(|_: &AiStructure, cx| start_edit(EditTask::Structure, cx));
    cx.on_action(|_: &AiProofread, cx| start_edit(EditTask::Proofread, cx));
    cx.on_action(|_: &AiImprove, cx| start_edit(EditTask::Improve, cx));
    cx.on_action(|_: &AiLinks, cx| start_edit(EditTask::LinkSuggest, cx));
    cx.on_action(|_: &AiSettings, cx| {
        crate::with_window(cx, |window, cx| crate::ext::settings_ui::open_page(crate::ext::settings_ui::Page::Ai, window, cx))
    });
}

/// 스트리밍 요청 하나를 돌려 사건을 `on_event` 로 넘긴다. 끝나면 `on_done(결과)`.
pub(crate) fn run_stream<V: 'static>(
    make: Task<Result<Arc<dyn Provider>, String>>,
    req: Request,
    cancel: CancellationToken,
    this: WeakEntity<V>,
    cx: &mut Context<V>,
    on_event: impl Fn(&mut V, String, &mut Context<V>) + 'static,
    on_done: impl FnOnce(&mut V, Result<(), String>, &mut Context<V>) + 'static,
) -> Task<()> {
    cx.spawn(async move |_, cx| {
        let provider = match make.await {
            Ok(p) => p,
            Err(e) => {
                let _ = this.update(cx, |v, cx| on_done(v, Err(e), cx));
                return;
            }
        };
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let c = cancel.clone();
        let handle = runtime().spawn(async move { lumi_ai::stream(provider.as_ref(), &req, &c, &tx).await });
        while let Some(ev) = rx.recv().await {
            if let StreamEvent::TextDelta(t) = ev
                && this.update(cx, |v, cx| on_event(v, t, cx)).is_err()
            {
                cancel.cancel();
                return;
            }
        }
        let result = match handle.await {
            Ok(Ok(r)) if r.stop == lumi_ai::StopReason::MaxTokens => Err(t!("ai.truncated")),
            Ok(Ok(_)) => Ok(()),
            Ok(Err(lumi_ai::AiError::Cancelled)) => Err(t!("ai.cancelled")),
            Ok(Err(e)) => Err(e.to_string()),
            Err(e) => Err(e.to_string()),
        };
        let _ = this.update(cx, |v, cx| on_done(v, result, cx));
    })
}

// ── 고른 글 AI 편집 ───────────────────────────

/// 미리 보기 창.
pub(crate) struct EditPreview {
    task: EditTask,
    /// 답을 넣을 범위(바꾸기면 읽은 범위, 캐럿에 넣기면 빈 범위).
    range: std::ops::Range<usize>,
    /// 읽은 글(덧붙이기는 이 글 뒤에 답을 붙인다).
    selection: String,
    /// 시작할 때 문서 전체(넣기 전에 그대로인지 본다 — 그 사이 고쳤으면 거절).
    base: String,
    /// 링크 제안 후보(`(제목, 경로)`): 답에서 후보 밖 경로를 버린다.
    candidates: Vec<(String, String)>,
    answer: String,
    view: Entity<TextViewState>,
    done: bool,
    error: Option<String>,
    cancel: CancellationToken,
    submit: dialog_kit::FormSubmit,
    _job: Option<Task<()>>,
}

/// [부적절한 응답 신고](Microsoft Store 정책 11.16): 지원 페이지를 바깥 주소 관문(`safe_open::open_url`)으로 연다.
/// 응답 내용은 보내지도 붙이지도 않는다(사용자가 지원 페이지 안내대로 직접 보낸다) — 그래서 응답을 복사해 붙여 달라고 알린다.
/// 설정·로그에는 아무것도 적지 않는다.
pub(crate) fn report_response(window: &mut Window, cx: &mut App) {
    if crate::safe_open::open_url(crate::ext::help::SUPPORT_URL, cx) {
        window.push_notification(Notification::info(t!("ai.report.note")), cx);
    } else {
        window.push_notification(Notification::error(t!("ai.report.failed")), cx);
    }
}

fn start_edit(task: EditTask, cx: &mut App) {
    crate::with_window(cx, move |window, cx| crate::ext::ai_providers::with_consent(Work::Edit, window, cx, move |window, cx| open_edit(task, window, cx)));
}

/// 무엇을 읽고 어디에 넣을지 정한다: (읽을 글, 넣을 범위). 고른 글이 없으면 문서 전체(AI 전용 명령만).
pub(crate) fn edit_target(task: EditTask, text: &str, sel: std::ops::Range<usize>) -> Option<(String, std::ops::Range<usize>)> {
    let selected = text.get(sel.clone()).filter(|s| !s.trim().is_empty());
    if task.always_whole_doc() {
        return (!text.trim().is_empty()).then(|| (text.to_string(), sel.end..sel.end));
    }
    match selected {
        Some(s) => Some((s.to_string(), sel)),
        None if task.whole_doc_ok() && !text.trim().is_empty() => Some((text.to_string(), 0..text.len())),
        None => None,
    }
}

/// 링크 제안 후보: 다른 열린 문서와 지금 문서 폴더의 Markdown 파일(200개까지). 경로는 지금 문서 폴더 기준 상대 경로(`/`).
pub(crate) fn link_candidates(cx: &App) -> Vec<(String, String)> {
    let here = editor_ops::path(cx);
    let dir = here.as_ref().and_then(|p| p.parent().map(std::path::Path::to_path_buf));
    let mut out: Vec<(String, String)> = Vec::new();
    let mut push = |title: String, path: &std::path::Path| {
        if here.as_deref() == Some(path) {
            return;
        }
        let rel = match &dir {
            Some(d) => path.strip_prefix(d).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/")),
            None => path.to_string_lossy().replace('\\', "/"),
        };
        if !out.iter().any(|(_, p)| *p == rel) && out.len() < 200 {
            out.push((title, rel));
        }
    };
    for d in crate::ext::mcp_ui::snapshot(cx) {
        if let Some(p) = &d.path {
            push(d.title.clone(), p);
        }
    }
    if let Some(d) = &dir
        && let Ok(rd) = std::fs::read_dir(d)
    {
        let mut files: Vec<std::path::PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown")))
            .collect();
        files.sort();
        for f in files {
            let title = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            push(title, &f);
        }
    }
    out
}

fn open_edit(task: EditTask, window: &mut Window, cx: &mut App) {
    let (Some(text), Some(sel)) = (editor_ops::text(cx), editor_ops::selected_range(cx)) else {
        window.push_notification(Notification::info(t!("ai.need_selection")), cx);
        return;
    };
    let Some((material, range)) = edit_target(task, &text, sel) else {
        let key = if task.whole_doc_ok() { "aiprov.need_doc" } else { "ai.need_selection" };
        window.push_notification(Notification::info(t!(key)), cx);
        return;
    };
    let candidates = if task == EditTask::LinkSuggest { link_candidates(cx) } else { Vec::new() };
    if task == EditTask::LinkSuggest && candidates.is_empty() {
        window.push_notification(Notification::info(t!("aiprov.links.no_candidates")), cx);
        return;
    }
    let make = crate::ext::ai_providers::build(Work::Edit, None, cx);
    let view = cx.new(|cx| {
        let (system, user) = if task == EditTask::LinkSuggest { prompt::link_request(&material, &candidates) } else { prompt::edit_request(task, &material) };
        let req = Request { system, messages: vec![Message::user(user)], tools: Vec::new(), max_tokens: None };
        let cancel = CancellationToken::new();
        let doc = cx.new(|cx| TextViewState::markdown("", cx));
        let weak = cx.weak_entity();
        let job = run_stream(
            make,
            req,
            cancel.clone(),
            weak,
            cx,
            |v: &mut EditPreview, t, cx| {
                v.answer.push_str(&t);
                v.view.update(cx, |s, cx| s.push_str(&t, cx));
                cx.notify();
            },
            |v, result, cx| {
                v.done = true;
                v.error = result.err();
                // 링크 제안: 후보 밖 경로를 버린 목록만 넣는다
                if v.error.is_none() && v.task == EditTask::LinkSuggest {
                    let (kept, n) = prompt::filter_link_suggestions(&v.answer, &v.candidates);
                    if n == 0 {
                        v.error = Some(t!("aiprov.links.none"));
                    }
                    v.answer = kept.clone();
                    v.view.update(cx, |s, cx| s.set_text(&kept, cx));
                }
                cx.notify();
            },
        );
        EditPreview {
            task,
            range,
            selection: material,
            base: text,
            candidates,
            answer: String::new(),
            view: doc,
            done: false,
            error: None,
            cancel,
            submit: dialog_kit::FormSubmit::default(),
            _job: Some(job),
        }
    });
    let weak = view.downgrade();
    let cancel_weak = view.downgrade();
    let form = dialog_kit::form_dialog("HelpAi", move || t!(&format!("action.ai.edit.{}", task.key())).into())
        .width(DialogWidth::L)
        .on_submit(move |window, cx| weak.upgrade().is_some_and(|v| v.update(cx, |v, cx| v.insert(window, cx))))
        .on_cancel(move |_, cx| {
            if let Some(v) = cancel_weak.upgrade() {
                v.read(cx).cancel.cancel();
            }
        });
    let submit = form.submitter();
    view.update(cx, |v, _| v.submit = submit);
    form.open(window, cx, move |d, _, _| d.child(view.clone()));
}

/// 다 받은 답으로 미리 보기 창을 연다(채팅 패널 답 카드의 [바꾸기 미리 보기]): 다시 묻지 않고 [넣기]만 남는다.
/// `base` = 답을 받기 시작할 때 문서 전체(그 사이 고쳤으면 넣기를 거절), `range` = 넣을 범위.
pub(crate) fn open_ready_preview(task: EditTask, range: std::ops::Range<usize>, selection: String, base: String, answer: String, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| {
        let doc = cx.new(|cx| TextViewState::markdown(&answer, cx));
        EditPreview {
            task,
            range,
            selection,
            base,
            candidates: Vec::new(),
            answer,
            view: doc,
            done: true,
            error: None,
            cancel: CancellationToken::new(),
            submit: dialog_kit::FormSubmit::default(),
            _job: None,
        }
    });
    let weak = view.downgrade();
    let form = dialog_kit::form_dialog("HelpAi", || t!("aichat.replace_preview").into())
        .width(DialogWidth::L)
        .on_submit(move |window, cx| weak.upgrade().is_some_and(|v| v.update(cx, |v, cx| v.insert(window, cx))));
    let submit = form.submitter();
    view.update(cx, |v, _| v.submit = submit);
    form.open(window, cx, move |d, _, _| d.child(view.clone()));
}

/// 넣을 글: 바꾸기는 답, 덧붙이기는 읽은 글 + 답, 캐럿에 넣기는 앞뒤 빈 줄로 떨어뜨린 답.
fn insertion_text(task: EditTask, base: &str, at: usize, material: &str, answer: &str) -> String {
    match task.placement() {
        Placement::AtCaret => {
            let body = prompt::clean_answer(answer);
            let before = &base[..at.min(base.len())];
            let lead = if before.is_empty() || before.ends_with("\n\n") { "" } else if before.ends_with('\n') { "\n" } else { "\n\n" };
            format!("{lead}{body}\n")
        }
        _ => prompt::insertion(task, material, answer),
    }
}

impl EditPreview {
    /// [넣기]: 고른 글이 그대로일 때만 바꾼다(그 사이 문서를 고쳤으면 거절). 닫아도 되면 `true`.
    fn insert(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.done || self.error.is_some() || self.answer.trim().is_empty() {
            return false;
        }
        if editor_ops::text(cx).as_deref() != Some(self.base.as_str()) {
            self.error = Some(t!("ai.doc_changed"));
            cx.notify();
            return false;
        }
        let text = insertion_text(self.task, &self.base, self.range.start, &self.selection, &self.answer);
        let range = self.range.clone();
        window.defer(cx, move |window, cx| {
            editor_ops::replace_range(range, &text, None, window, cx);
        });
        true
    }
}

impl Render for EditPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let h = (window.viewport_size().height * 0.5).max(px(240.));
        let status = if let Some(e) = &self.error {
            dialog_kit::error_text(e.clone(), cx)
        } else if self.done {
            dialog_kit::hint_text(t!("ai.preview_hint"), cx)
        } else {
            dialog_kit::hint_text(t!("ai.writing"), cx)
        };
        let ready = self.done && self.error.is_none() && !self.answer.trim().is_empty();
        v_flex()
            .gap(dialog_kit::row_gap(cx))
            .child(div().id("ai-edit-body").h(h).border_1().border_color(theme.border).p_2().child(TextView::new(&self.view).scrollable(true).selectable(true)))
            .child(status)
            .child(
                dialog_kit::button_row_with_left(
                    // 받은 답이 있으면 신고할 수 있다(오류로 끝난 답도)
                    Button::new("ai-edit-report")
                        .debug_selector(|| "ai-edit-report".to_string())
                        .outline()
                        .label(t!("ai.report"))
                        .disabled(self.answer.trim().is_empty())
                        .on_click(|_, window, cx| report_response(window, cx)),
                    cx,
                )
                .ok(self.submit.button("ai-edit-insert", t!("common.ok")).disabled(!ready))
                    .cancel(dialog_kit::cancel_button("ai-edit-cancel")),
            )
    }
}
