//! 메시지 창(아래 도구 창의 「메시지」 탭, 2026-11-11 사용자 요청): 로그 메시지가 쌓이는 곳 — Delphi IDE 의 Messages 창에 해당한다.
//!
//! 지금 여기로 오는 것(`scripts_ui::log`):
//! - 플러그인 실행: 시작 줄, `console.log/warn/error`, 끝 줄(걸린 시간·결과 요약 「3곳을 고쳤습니다 · 문제 4개」)·실패(오류 글과 줄 번호).
//!   돌려준 값 JSON 은 찍지 않는다(2026-11-14 — 결과는 문서·알림·「점검 결과」 탭·새 탭에 보인다, `scripts_ui.rs` 「결과 보이기」)
//! - 플러그인 시험(코드 탭의 [시험]): 출력과 「요청」 줄
//! - 호스트 API: 실행한 앱 명령·건너뛴 명령, 저장 이벤트로 돈 실행, 비밀값이 없어 건너뜀
//! - 만들기·복사·삭제·저장 같은 매니저의 일
//!
//! 줄마다 시각과 수준 색(오류 빨강·경고 노랑). 새 줄이 오면 맨 아래로 따라간다. [지우기] [복사].
//! 글은 마우스로 끌어 고를 수 있다(여러 줄에 걸쳐도 — 한 선택 문서, Ctrl+C 로 복사, 2026-11-14 사용자 「메세지는 선택이 안됨」).
//! 오류가 적히면 이 탭을 앞으로 보인다(`scripts_ui::log`). 기록은 앱을 끄면 사라진다(앞의 500줄만 든다).

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_script::Level;
use lumi_shell::chrome;
use lumi_theme::TextRoleExt as _;

use crate::ext::scripts_ui;

/// 아래 도크 탭 ID.
pub(crate) const TAB: &str = "messages";

pub(crate) struct MessagesPanel {
    scroll: ScrollHandle,
    /// 모든 줄이 함께 쓰는 선택 문서(줄을 넘나들며 고른다).
    selection: gpui_kit::base::TextSelectionHandle,
    seen: usize,
    _sub: Subscription,
}

impl MessagesPanel {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        // 기록이 바뀌면 다시 그리고, 줄이 늘었으면 맨 아래로
        let sub = cx.observe_global::<scripts_ui::ScriptLog>(|v, cx| {
            let n = scripts_ui::log_lines(cx).len();
            if n != v.seen {
                v.seen = n;
                v.scroll.scroll_to_bottom();
            }
            cx.notify();
        });
        let selection = gpui_kit::base::TextSelectionHandle::new(String::new(), cx);
        MessagesPanel { scroll: ScrollHandle::new(), selection, seen: 0, _sub: sub }
    }
}

impl Render for MessagesPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let lines = scripts_ui::log_lines(cx);
        let empty = lines.is_empty();
        let copy_text: String = lines.iter().map(|(time, _, text)| format!("{time}  {text}\n")).collect();
        // 다른 도구 창과 같은 머리 줄(높이·여백·아래 선)
        let bar = chrome::panel_toolbar(chrome::Bar::Side, cx)
            .child(div().text_small().text_color(theme.muted_foreground).child(t!("messages.count", count = lines.len() as i64)))
            .child(div().flex_1())
            .child(chrome::chip("md-messages-copy").icon(Lucide::Copy).label(t!("messages.copy")).build(cx).disabled(empty).on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copy_text.clone()));
            }))
            .child(chrome::chip("md-messages-clear").icon(Lucide::Trash).label(t!("messages.clear")).build(cx).disabled(empty).on_click(|_, _, cx| scripts_ui::clear_log(cx)));
        let body: AnyElement = if empty {
            chrome::empty_state(Some(Lucide::MessageSquareText), t!("messages.empty"), None).debug_selector("md-messages-empty").into_any_element()
        } else {
            v_flex()
                .p_1()
                .font_family(lumi_theme::mono_font_family(cx))
                .text_size(lumi_theme::small_font_size(cx))
                .children(lines.into_iter().enumerate().map(|(i, (time, level, text))| {
                    let color = match level {
                        Level::Error => theme.danger,
                        Level::Warn => theme.warning,
                        _ => theme.foreground,
                    };
                    let style = |c: Hsla| TextStyleRefinement { color: Some(c), ..Default::default() };
                    // 글은 한 선택 문서의 조각(줄 차례) — 끌면 줄을 넘어 이어서 고르고, 복사하면 줄마다 한 줄. 시각은 고르지 않는다
                    let text_run = gpui_kit::base::SelectableText::with_handle(("md-msg-text", i), self.selection.clone(), text)
                        .document_order(i as u64)
                        .text_style(style(color));
                    h_flex()
                        .gap_2()
                        .items_start()
                        .child(div().flex_none().text_color(theme.muted_foreground).child(time))
                        .child(div().flex_1().min_w_0().whitespace_normal().child(text_run))
                }))
                .into_any_element()
        };
        v_flex()
            .id("md-messages")
            .debug_selector(|| "md-messages".into())
            .size_full()
            .bg(theme.background)
            .text_ui()
            .child(bar)
            // 빈 상태는 다른 탭처럼 가운데(아이콘 + 한 줄) — 스크롤 칸 안에서는 높이가 접혀 위에 붙는다
            .child(if empty {
                div().id("md-messages-list").flex_1().min_h_0().child(body)
            } else {
                div().id("md-messages-list").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.scroll).child(body).vertical_scrollbar(&self.scroll)
            })
    }
}
