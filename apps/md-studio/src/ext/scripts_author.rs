//! AI 로 스크립트 만들기(2026-11-07): AI 채팅(`/script` 또는 도구 > 스크립트 ▸ AI로 스크립트 만들기...)에 하고 싶은 일을 쓰면 AI 가
//! `manifest.json` + `main.js` 한 벌을 만들고(규칙·검사는 `md_studio_scripts::author`), 답 카드의 [미리 보기·저장] →
//! 미리 보기(코드 전체 + 요청한 권한 요약) → [저장](내 스크립트 폴더, id 가 겹치면 `-2`…).
//!
//! 보안(CLAUDE.md 'AI 보안'): **자동 실행·자동 허락 없음** — 저장해도 지문을 기억하지 않아 처음 실행할 때 늘 실행 확인을 거친다.
//! 문서 글은 보내지 않는다(요청 글만). 문서 읽기·쓰기 밖의 요청(망·비밀값·다른 확장·문서 만들기)은 미리 보기에서 경고 색으로 따로 보인다.
//! 만든 스크립트는 `"preview": true` 라 실행해도 바뀐 내용을 먼저 나란히 보여 준다.

use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, button::Button, h_flex, notification::Notification, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::chrome::{self, Tone};
use lumi_shell::dialog_kit::{self, DialogWidth, LabelWidth};
use md_studio_ai::preset::Work;
use md_studio_scripts::author::{self, Draft, Extra};

use crate::ext::{ai_chat, ai_providers, ai_ui, scripts_slots, scripts_ui};

/// 도구 > 스크립트 ▸ AI로 스크립트 만들기...: AI 채팅 창을 보이고 '스크립트 만들기'를 켠다. AI 설정이 없으면 설정 쪽을 연다.
pub(crate) fn start_from_menu(window: &mut Window, cx: &mut App) {
    if !ai_ready(window, cx) {
        return;
    }
    lumi_shell::show_tool(cx, ai_chat::CHAT_TAB);
    if let Some(p) = ai_chat::chat_panel(cx) {
        p.update(cx, |p, cx| p.set_script_mode(true, window, cx));
    }
}

/// AI 를 쓸 수 있나(없으면 알리고 AI 설정을 연다).
fn ai_ready(window: &mut Window, cx: &mut App) -> bool {
    let s = ai_providers::settings(cx);
    let preset = s.resolve(Work::Chat).preset;
    if !ai_providers::usable(preset, &s, cx) {
        window.push_notification(Notification::info(t!("aichat.script.need_ai")), cx);
        window.dispatch_action(Box::new(ai_ui::AiSettings), cx);
        return false;
    }
    true
}

/// 「새 플러그인」 대화상자의 [AI로 만들기]: '스크립트 만들기'를 켜고 요청 칸에 그 입력을 채운다(보내기는 사람이 — 동의 흐름 그대로).
pub(crate) fn start_with_request(request: String, window: &mut Window, cx: &mut App) {
    if !ai_ready(window, cx) {
        return;
    }
    lumi_shell::show_tool(cx, ai_chat::CHAT_TAB);
    if let Some(p) = ai_chat::chat_panel(cx) {
        p.update(cx, |p, cx| p.set_script_request(request, window, cx));
    }
}

/// 권한 요약 한 줄(문서 읽기·쓰기).
fn perms_text(d: &Draft) -> String {
    if d.manifest.permissions.is_empty() { t!("scripts.no_perms") } else { d.manifest.permissions.join(", ") }
}

/// 문서 읽기·쓰기 밖의 요청(경고 줄).
fn extra_lines(d: &Draft) -> Vec<String> {
    author::extra_requests(&d.manifest)
        .into_iter()
        .map(|x| match x {
            Extra::DocumentOpen => t!("scriptauthor.extra_docopen"),
            Extra::DocumentWrite => t!("scriptauthor.extra_docwrite"),
            Extra::Permission(p) => t!("scriptauthor.extra_perm", perm = p),
            Extra::Events(e) => t!("scriptauthor.extra_events", events = e.join(", ")),
            Extra::Network(h) => t!("scriptauthor.extra_network", hosts = h.join(", ")),
            Extra::Secrets(s) => t!("scriptauthor.extra_secrets", names = s.join(", ")),
            Extra::Calls(c) => t!("scriptauthor.extra_calls", calls = c.join(", ")),
        })
        .collect()
}

/// 답 카드 아래 줄: 이름·권한 배지 + [미리 보기·저장].
pub(crate) fn draft_row(ix: usize, d: Draft, cx: &App) -> AnyElement {
    let extra = !author::extra_requests(&d.manifest).is_empty();
    let name = d.manifest.display_name().to_string();
    let d2 = d.clone();
    h_flex()
        .id(("md-ai-script-draft", ix))
        .w_full()
        .gap_2()
        .items_center()
        .child(chrome::icon(gpui_kit::assets::IconName::SquareTerminal, lumi_theme::layout::IconSize::Medium, cx))
        .child(div().flex_1().min_w_0().truncate().child(name))
        .child(if extra { chrome::badge(t!("scriptauthor.badge_extra"), Tone::Warning, cx) } else { chrome::badge(t!("scriptauthor.badge_doc"), Tone::Neutral, cx) })
        .child(
            Button::new(("md-ai-script-preview", ix)).small()
                .outline()
                .label(t!("scriptauthor.preview_btn"))
                .on_click(move |_, window, cx| open_preview(d2.clone(), window, cx)),
        )
        .into_any_element()
}

/// 미리 보기 대화상자: 이름·id·설명·권한(밖의 요청은 경고) + 저장할 파일(머리 주석 + 코드, 읽기 전용) · [저장][취소]. Enter 로 저장하지 않는다.
pub(crate) fn open_preview(d: Draft, window: &mut Window, cx: &mut App) {
    // 저장할 파일 그대로(머리 주석 + 코드 — 파일 하나)
    let js = cx.new(|cx| EditorState::new(window, cx).language("javascript").line_number(true).default_value(d.script.clone()));
    let error: Entity<Option<String>> = cx.new(|_| None);
    let d_save = d.clone();
    let e2 = error.clone();
    let form = dialog_kit::form_dialog("HelpScripts", || t!("scriptauthor.title").into()).width(DialogWidth::Xl).enter_submits(false).on_submit(move |window, cx| {
        match save(&d_save, cx) {
            Ok(dir) => {
                window.defer(cx, move |window, cx| after_save(dir, window, cx));
                true
            }
            Err(e) => {
                e2.update(cx, |v, cx| {
                    *v = Some(t!("scriptauthor.save_error", error = e));
                    cx.notify();
                });
                false
            }
        }
    });
    let submit = form.submitter();
    let cancel_focus = cx.focus_handle();
    let form = form.initial_focus(cancel_focus.clone());
    let extras = extra_lines(&d);
    form.open(window, cx, move |dlg, window, cx| {
        let theme = cx.theme().clone();
        let height = (window.viewport_size().height * 0.42).max(px(160.));
        let kv = |k: String, v: String, cx: &App| dialog_kit::field_row(k, LabelWidth::Short, div().whitespace_normal().child(v), cx);
        dlg.child(
            v_flex()
                .gap(dialog_kit::row_gap(cx))
                .child(kv(t!("scriptauthor.name"), format!("{}  ({})", d.manifest.display_name(), d.manifest.id), cx))
                .when(!d.manifest.description.is_empty(), |v| v.child(kv(t!("scriptauthor.desc"), d.manifest.shown_description().to_string(), cx)))
                .child(kv(t!("scripts.trust.perms"), perms_text(&d), cx))
                .children(extras.iter().map(|x| dialog_kit::warn_text(x.clone(), cx)))
                .child(
                    div()
                        .h(height)
                        .border_1()
                        .border_color(theme.border)
                        .child(Editor::new(&js).readonly(true).size_full()),
                )
                .child(dialog_kit::hint_text(t!("scriptauthor.hint"), cx))
                .when_some(error.read(cx).clone(), |v, e| v.child(dialog_kit::error_text(e, cx)))
                .child(
                    dialog_kit::button_row(cx)
                        .ok(submit.button("md-sa-save", t!("common.ok")))
                        .cancel(dialog_kit::cancel_button("md-sa-cancel").with_focus_handle(&cancel_focus)),
                ),
        )
    });
}

/// 내 스크립트 폴더에 저장(id 가 함께 오는·내가 넣은 스크립트와 겹치면 바꿔서). 신뢰하지 않는다.
fn save(d: &Draft, cx: &App) -> Result<std::path::PathBuf, String> {
    let taken: Vec<String> = scripts_ui::discover_raw(cx).into_iter().filter_map(|e| e.found.manifest.ok().map(|m| m.id)).collect();
    let root = scripts_ui::folder(cx);
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    author::save(&root, d, &taken)
}

/// 저장한 뒤: 칸·메뉴를 맞추고 스크립트 창에서 그 스크립트를 고른다(실행은 하지 않는다).
fn after_save(dir: std::path::PathBuf, window: &mut Window, cx: &mut App) {
    scripts_slots::refresh(cx);
    scripts_ui::show_and_select(&dir, cx);
    let name = md_studio_scripts::load_manifest(&dir).map(|m| m.display_name().to_string()).unwrap_or_default();
    window.push_notification(Notification::success(t!("scriptauthor.saved", name = name)), cx);
}

#[cfg(test)]
pub(crate) fn save_for_test(d: &Draft, cx: &App) -> Result<std::path::PathBuf, String> {
    save(d, cx)
}
