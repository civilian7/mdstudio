//! AI 채팅의 작성부: 입력란 높이·입력 기록(↑↓)·슬래시 명령(`/요약` …)·즐겨찾기([★]).
//! `ai_chat.rs` 에서 떼어 냈다(2026-11-11 구조 정리) — 같은 `ChatPanel` 의 메서드들이다.

use super::*;

impl ChatPanel {
    // ── 작성부 높이·입력 기록·슬래시 ──

    /// 입력 기록: 입력이 비었거나 기록을 보는 중이면 위 = 이전 입력, 아래 = 다음 입력. 처리했으면 `true`.
    pub(super) fn history_nav(&mut self, up: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.sent_inputs.is_empty() {
            return false;
        }
        let target = match (up, self.hist_ix) {
            (true, None) if self.input.read(cx).value().is_empty() => {
                self.hist_draft.clear();
                Some(self.sent_inputs.len() - 1)
            }
            (true, Some(i)) => Some(i.saturating_sub(1)),
            (false, Some(i)) if i + 1 < self.sent_inputs.len() => Some(i + 1),
            (false, Some(_)) => None,
            _ => return false,
        };
        self.hist_ix = target;
        self.hist_moved = true;
        let text = match target {
            Some(i) => self.sent_inputs[i].clone(),
            None => std::mem::take(&mut self.hist_draft),
        };
        self.input.update(cx, |s, cx| s.set_value(text, window, cx));
        true
    }

    /// [/] 단추: 입력란을 `/` 로 바꿔 명령 목록을 연다(이미 열려 있으면 닫고 비운다). 쓰던 글은 `/` 로 시작하지 않으면 지우지 않는다 —
    /// 그때는 목록을 열 수 없으므로(목록은 `/` 로 시작하는 입력에만 뜬다) 초점만 준다.
    pub(super) fn open_slash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().to_string();
        let open = self.slash_view_for(&text).is_some();
        if open {
            self.input.update(cx, |s, cx| s.set_value("", window, cx));
        } else if text.trim().is_empty() || text.starts_with('/') {
            self.slash_closed = false;
            self.hist_ix = None;
            self.slash_sel = 0;
            self.input.update(cx, |s, cx| s.set_value(SLASH_LABEL, window, cx));
        }
        self.input.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    /// 즐겨찾기를 입력란에 넣는다(보내지는 않는다 — 고쳐서 Enter).
    pub(super) fn use_favorite(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.hist_ix = None;
        self.slash_closed = !text.starts_with('/');
        self.slash_sel = 0;
        let text = text.to_string();
        self.input.update(cx, |s, cx| {
            s.set_value(text, window, cx);
            s.focus(window, cx);
        });
        cx.notify();
    }

    /// 지금 입력을 즐겨찾기에 더한다(같은 글은 한 번만, 가장 최근 것이 위 — 50개까지).
    pub(super) fn add_favorite(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        crate::ext::ext_prefs::update_ext(cx, move |e| {
            e.ai.favorites.retain(|f| f != &text);
            e.ai.favorites.insert(0, text.clone());
            e.ai.favorites.truncate(FAVORITES_MAX);
        });
        cx.notify();
    }

    /// [★] 단추(2026-11-11 사용자 결정): 자주 쓰는 명령을 적어 두고 불러 쓴다 — 목록에서 고르면 입력란에 들어간다.
    /// 메뉴: 즐겨찾기들 | 지금 입력을 즐겨찾기에 추가 · 즐겨찾기 지우기 ▸.
    pub(super) fn render_favorites(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let weak = cx.entity().downgrade();
        let can_add = !self.input.read(cx).value().trim().is_empty();
        chrome::icon_chip("md-ai-fav", Lucide::Star, layout::IconSize::Small, cx).debug_selector(|| "md-ai-fav".into()).tooltip(t!("aichat.fav.tip")).dropdown_menu(move |mut menu, window, cx| {
            let favorites = crate::ext::ext_prefs::ext(cx).ai.favorites;
            let label = |f: &str| {
                let one: String = f.split_whitespace().collect::<Vec<_>>().join(" ");
                if one.chars().count() > 48 { format!("{}…", one.chars().take(48).collect::<String>()) } else { one }
            };
            // 즐겨찾기가 없으면 「없음」 항목을 흐리게 두지 않고 추가 항목만 보인다
            for f in favorites.clone() {
                let w = weak.clone();
                menu = menu.item(PopupMenuItem::new(label(&f)).on_click(move |_, window, cx| {
                    let _ = w.update(cx, |this, cx| this.use_favorite(&f, window, cx));
                }));
            }
            let w = weak.clone();
            if !favorites.is_empty() {
                menu = menu.separator();
            }
            menu = menu.item(PopupMenuItem::new(t!("aichat.fav.add")).disabled(!can_add).on_click(move |_, _, cx| {
                let _ = w.update(cx, |this, cx| this.add_favorite(cx));
            }));
            if !favorites.is_empty() {
                menu = menu.submenu(t!("aichat.fav.remove"), window, cx, move |mut sub, _, _| {
                    for f in favorites.clone() {
                        sub = sub.item(PopupMenuItem::new(label(&f)).on_click(move |_, _, cx| {
                            let f = f.clone();
                            crate::ext::ext_prefs::update_ext(cx, move |e| e.ai.favorites.retain(|x| x != &f));
                        }));
                    }
                    sub
                });
            }
            menu
        })
        .into_any_element()
    }

    #[cfg(test)]
    pub(crate) fn favorite_for_test(&mut self, add: bool, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if add {
            self.add_favorite(cx);
        } else {
            self.use_favorite(text, window, cx);
        }
    }

    /// 슬래시 목록 이름 (항목 전부, 거른 번호) — 입력이 `/`로 시작하고 공백 전이며 닫지 않았을 때만.
    pub(super) fn slash_view_for(&self, text: &str) -> Option<(Vec<SlashItem>, Vec<usize>)> {
        if self.slash_closed || self.hist_ix.is_some() {
            return None;
        }
        let q = kit::slash::query(text)?;
        let items = slash_items();
        let shown = kit::slash::filter_by(&items, q, |it| (it.name.as_str(), it.aliases.as_slice()));
        (!shown.is_empty()).then_some((items, shown))
    }

    pub(super) fn slash_enabled(&self, action: SlashAction, cx: &App) -> bool {
        match action {
            SlashAction::Task(_) => self.running.is_none() && crate::area::has_docs(cx),
            SlashAction::Save => self.running.is_none() && self.items.iter().any(|i| i.kind == ItemKind::Assistant && !i.partial && i.error.is_none()),
            SlashAction::Agent => Self::agent_possible(cx),
            SlashAction::Script => self.running.is_none(),
            _ => true,
        }
    }

    pub(super) fn run_slash(&mut self, action: SlashAction, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |s, cx| s.set_value("", window, cx));
        self.slash_sel = 0;
        match action {
            SlashAction::Task(task) => self.run_task(task, window, cx),
            SlashAction::NewChat => self.new_chat(window, cx),
            SlashAction::Settings => window.defer(cx, |window, cx| window.dispatch_action(Box::new(ai_ui::AiSettings), cx)),
            SlashAction::Save => {
                if let Err(e) = self.save_conv(cx) {
                    window.push_notification(Notification::error(e), cx);
                }
            }
            SlashAction::List => {
                let weak = cx.weak_entity();
                window.defer(cx, move |window, cx| open_chat_list(weak, window, cx));
            }
            SlashAction::Agent => {
                let on = !self.agent_on;
                self.set_agent(on, cx);
            }
            SlashAction::Material(m) => self.set_material(m, cx),
            SlashAction::Script => self.set_script_mode(true, window, cx),
        }
        self.input.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    pub(super) fn on_input_move(&mut self, up: bool, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().to_string();
        if let Some((_, shown)) = self.slash_view_for(&text) {
            self.slash_sel = kit::slash::step(self.slash_sel, shown.len(), up);
            self.slash_scroll.scroll_to_item(self.slash_sel);
            cx.notify();
        } else if !self.history_nav(up, window, cx) {
            cx.propagate();
        }
    }

    pub(super) fn on_input_accept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().to_string();
        let Some((items, shown)) = self.slash_view_for(&text) else {
            cx.propagate();
            return;
        };
        let action = items[shown[self.slash_sel.min(shown.len() - 1)]].action;
        if self.slash_enabled(action, cx) {
            self.run_slash(action, window, cx);
        }
    }

    pub(super) fn on_input_close(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().to_string();
        if self.slash_view_for(&text).is_none() {
            cx.propagate();
            return;
        }
        self.slash_closed = true;
        cx.notify();
    }

    pub(super) fn toolbar_look(&self, cx: &App) -> ToolbarLook {
        self.composer.toolbar_look(cx)
    }
}
