// lumiStudio: 수정함 (2026-10-22) — 툴팁 같은 메시지 상자 → VS Code 호버 카드(diagnostic_card.rs): 빠른 수정을 코드 동작 공급자에게 묻고, 같은 자리 마우스 설명을 함께 보인다
// lumiStudio: 수정함 (2026-10-22) — 고정 카드는 Popover::avoid_text(글을 덜 가리는 자리)
use std::rc::Rc;

use gpui::{
    App, AppContext as _, Context, Empty, Entity, IntoElement, Render, Styled, WeakEntity, Window,
};

use crate::{
    highlighter::DiagnosticEntry,
    input::{
        EditorState,
        popovers::{Popover, diagnostic_card},
    },
};

pub struct DiagnosticPopover {
    state: WeakEntity<EditorState>,
    pub(crate) diagnostic: Rc<DiagnosticEntry>,
    /// 진단 범위의 빠른 수정(코드 동작). 카드가 뜰 때 한 번 묻는다.
    actions: Vec<gpui_base::input::CodeActionItem>,
    _task: Option<gpui::Task<()>>,
}

impl DiagnosticPopover {
    pub fn new(
        diagnostic: &DiagnosticEntry,
        state: Entity<EditorState>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        let diagnostic = Rc::new(diagnostic.clone());
        let providers = state.read(cx).lsp().code_action_providers.clone();
        let range = diagnostic.range.clone();
        let mut tasks = Vec::new();
        for provider in providers {
            let task = provider.code_actions(state.clone(), range.clone(), window, cx);
            tasks.push((provider.id(), task));
        }

        cx.new(|cx: &mut Context<Self>| {
            let task = (!tasks.is_empty()).then(|| {
                cx.spawn(async move |this, cx| {
                    let mut items = Vec::new();
                    for (provider_id, task) in tasks {
                        if let Ok(actions) = task.await {
                            items.extend(actions.into_iter().map(|action| gpui_base::input::CodeActionItem {
                                provider_id: provider_id.clone(),
                                action,
                            }));
                        }
                    }
                    let _ = this.update(cx, |p, cx| {
                        p.actions = items;
                        cx.notify();
                    });
                })
            });
            Self {
                diagnostic,
                state: state.downgrade(),
                actions: Vec::new(),
                _task: task,
            }
        })
    }
}

impl Render for DiagnosticPopover {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(state) = self.state.upgrade() else {
            return Empty.into_any_element();
        };
        let (options, hover, pinned) = {
            let s = state.read(cx);
            let pinned = s.is_diagnostic_card_pinned();
            let options = s.lsp().diagnostic_card.clone();
            let range = &self.diagnostic.range;
            let hover = options
                .merge_hover
                .then(|| s.hover_popover())
                .flatten()
                .filter(|h| h.symbol_range.start <= range.end && range.start <= h.symbol_range.end)
                .map(|h| diagnostic_card::hover_markdown(&h.hover).into());
            (options, hover, pinned)
        };
        let content = diagnostic_card::DiagnosticCardContent {
            entry: self.diagnostic.clone(),
            options,
            actions: self.actions.clone(),
            hover,
        };
        let card_state = state.clone();

        Popover::new(
            "diagnostic-popover",
            state,
            self.diagnostic.range.clone(),
            move |window, cx| diagnostic_card::render_card(card_state.clone(), &content, window, cx),
        )
        .px_1()
        .py_1()
        // 고정 카드(F8·눈금 누르기)는 오래 남으므로 둘레 글을 덜 가리는 자리에(위·아래·옆).
        .avoid_text(pinned)
        .into_any_element()
    }
}
