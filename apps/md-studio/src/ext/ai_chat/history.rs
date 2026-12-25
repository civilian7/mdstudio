//! AI 채팅의 대화 기록: 저장소(SQLite) 경로·열기·범위와 「지난 대화」 목록 창.
//! `ai_chat.rs` 에서 떼어 냈다(2026-11-11 구조 정리).

use super::*;
use gpui_kit::component::Sizable as _;

/// 예전 판 대화 폴더(`<설정 폴더>/ai-chats`, 대화 하나 = JSON 하나) — 처음 열 때 기록으로 옮긴다(파일은 그대로).
pub(super) fn old_chats_dir(cx: &App) -> std::path::PathBuf {
    crate::ext::ext_prefs::config_dir(cx).join("ai-chats")
}

/// 대화 기록 파일(`<설정 폴더>/ai-chat-history.db`, 원본 `history.db` 의 `ai_conversations`·`ai_messages`).
pub(crate) fn history_path(cx: &App) -> std::path::PathBuf {
    crate::ext::ext_prefs::config_dir(cx).join("ai-chat-history.db")
}

/// 대화 기록을 연다. 파일마다 프로세스에서 처음 열 때 옛 JSON 을 옮기고 보존 기간이 지난 대화·빈 대화를 지운다(원본 `Initialize`).
pub(crate) fn open_store(cx: &App) -> Result<md_studio_ai::history::ChatStore, String> {
    use std::sync::{Mutex, OnceLock};
    static READY: OnceLock<Mutex<std::collections::HashSet<std::path::PathBuf>>> = OnceLock::new();
    let path = history_path(cx);
    let mut store = md_studio_ai::history::ChatStore::open(&path)?;
    let first = READY.get_or_init(Default::default).lock().map(|mut s| s.insert(path.clone())).unwrap_or(false);
    if first {
        let moved = store.import_json_dir(&old_chats_dir(cx));
        let gone = store.cleanup(crate::ext::ext_prefs::ext(cx).ai.chat_history.retention_days);
        if moved + gone > 0 {
            log::info!("AI chat history: imported {moved}, removed {gone}");
        }
    }
    Ok(store)
}

/// 대화 기록 범위: 활성 문서 경로(저장하지 않은 문서는 빈 범위 — 원본 `ChatGetHistoryScope`).
pub(crate) fn history_scope(cx: &App) -> String {
    crate::area::AreaHandle::get(cx)
        .and_then(|a| a.read(cx).active_tab())
        .and_then(|t| t.read(cx).path().map(|p| p.display().to_string()))
        .unwrap_or_default()
}

/// 대화 목록 창 상태: 범위(지금 문서 / 모든 문서)와 읽은 목록.
pub(super) struct ChatList {
    scope: String,
    all: bool,
    items: Vec<md_studio_ai::history::Summary>,
}

impl ChatList {
    fn reload(&mut self, cx: &App) {
        let scope = (!self.all).then_some(self.scope.as_str());
        // 지금 문서 범위는 원본처럼 20개, 모든 문서는 넉넉히
        let limit = if self.all { 500 } else { md_studio_ai::history::DEFAULT_LIMIT };
        self.items = open_store(cx).map(|s| s.list(scope, limit)).unwrap_or_default();
    }
}

/// 범위 글 → 보일 이름(파일 이름, 빈 범위는 「저장하지 않은 문서」).
pub(super) fn scope_label(scope: &str) -> String {
    if scope.is_empty() {
        return t!("aichat.scope_unsaved");
    }
    std::path::Path::new(scope).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| scope.to_string())
}

/// 대화 목록 창: 지금 문서의 대화(원본 범위 규칙) — [모든 문서]로 넓히기, [열기]·[삭제].
pub(crate) fn open_chat_list(panel: WeakEntity<ChatPanel>, window: &mut Window, cx: &mut App) {
    use lumi_shell::dialog_kit::{self, DialogWidth};
    let scope = history_scope(cx);
    let list = cx.new(|cx| {
        let mut l = ChatList { scope, all: false, items: Vec::new() };
        l.reload(cx);
        l
    });
    let form = dialog_kit::form_dialog("HelpAi", || t!("aichat.list_title").into()).width(DialogWidth::M).on_submit(|_, _| true);
    let close = form.submitter();
    form.open(window, cx, move |d, _, cx| {
        let (items, all, scope) = {
            let l = list.read(cx);
            (l.items.clone(), l.all, l.scope.clone())
        };
        let theme = cx.theme().clone();
        let rows = items.into_iter().enumerate().map(|(i, s)| {
            let (p1, l2) = (panel.clone(), list.clone());
            let id = s.id;
            let when = chrono::DateTime::from_timestamp(s.updated, 0).map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default();
            let turns = t!("aichat.turns", count = s.turns as i64);
            let meta = if all { format!("{} · {when} · {turns}", scope_label(&s.scope)) } else { format!("{when} · {turns}") };
            h_flex()
                .gap_2()
                .py_1()
                .border_b_1()
                .border_color(theme.border)
                .child(div().flex_1().min_w_0().truncate().child(if s.title.is_empty() { id.to_string() } else { s.title.clone() }))
                .child(div().text_color(theme.muted_foreground).child(meta))
                .child(chrome::chip(("aichat-open", i)).label(t!("aichat.open")).build(cx).on_click(move |_, window, cx| {
                    let r = p1.update(cx, |p, cx| p.load_conv(id, cx)).unwrap_or(Ok(()));
                    match r {
                        Ok(()) => window.close_dialog(cx),
                        Err(e) => window.push_notification(Notification::error(e), cx),
                    }
                }))
                .child(chrome::chip(("aichat-del", i)).label(t!("aichat.delete")).build(cx).on_click(move |_, _, cx| {
                    if let Ok(s) = open_store(cx) {
                        let _ = s.delete(id);
                    }
                    l2.update(cx, |l, cx| {
                        l.reload(cx);
                        cx.notify();
                    });
                }))
        });
        let empty = list.read(cx).items.is_empty();
        let l3 = list.clone();
        let header = if all { t!("aichat.scope_all") } else { t!("aichat.scope_doc", name = scope_label(&scope)) };
        d.child(
            v_flex()
                .gap(dialog_kit::row_gap(cx))
                .child(
                    h_flex()
                        .gap_2()
                        .child(div().flex_1().min_w_0().truncate().child(header))
                        .child(gpui_kit::component::checkbox::Checkbox::new("aichat-all").small().label(t!("aichat.scope_all_check")).checked(all).on_click(move |v, _, cx| {
                            let v = *v;
                            l3.update(cx, |l, cx| {
                                l.all = v;
                                l.reload(cx);
                                cx.notify();
                            });
                        })),
                )
                .child(div().id("aichat-list").max_h(layout::row_h(cx) * 16.).overflow_y_scrollbar().children(rows).when(empty, |d| d.child(dialog_kit::hint_text(t!("aichat.empty"), cx))))
                .child(dialog_kit::hint_text(t!("aichat.list_hint"), cx))
                .child(dialog_kit::button_row(cx).cancel(close.button("aichat-close", t!("mdset.close")))),
        )
    });
}
