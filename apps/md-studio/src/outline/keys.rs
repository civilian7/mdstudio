//! 목차 패널의 키보드 조작(공용 목록 키 list.*).
//! `outline.rs` 에서 떼어 냈다(2026-11-11 구조 정리).

use super::*;

impl OutlinePanel {
    // ── 키보드(공용 목록 키 `list.*`) ─────────────────────────────────────

    /// 지금 고른 줄(`rows` 차례, 보이는 줄로 맞춤). 고른 것이 없으면 캐럿 절의 제목.
    pub(super) fn cursor_row(&self) -> Option<usize> {
        self.selected.or_else(|| current_heading(&self.rows, self.caret_line)).map(|i| self.nearest_visible(i))
    }

    pub(super) fn select_row(&mut self, i: usize, cx: &mut Context<Self>) {
        self.selected = Some(i);
        if let Ok(pos) = self.visible.binary_search(&i) {
            self.list_scroll.scroll_to_item(pos, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    pub(super) fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.sync_visible(cx);
        let cur = self.cursor_row().and_then(|i| self.visible.binary_search(&i).ok());
        if let Some(p) = lk::step_index(cur, self.visible.len(), delta) {
            self.select_row(self.visible[p], cx);
        }
    }

    pub(super) fn page(&self, cx: &App) -> isize {
        let viewport = self.list_scroll.0.borrow().base_handle.bounds().size.height;
        lk::page_step(viewport, layout::row_h(cx)) as isize
    }

    /// ← : 펼친 제목이면 접고, 접혔거나 하위가 없으면 부모 제목으로.
    pub(super) fn collapse_key(&mut self, cx: &mut Context<Self>) {
        self.sync_visible(cx);
        let Some(i) = self.cursor_row() else { return };
        if self.kids.get(i).copied().unwrap_or(false) && !self.folded.get(i).copied().unwrap_or(false) && !self.searching() {
            self.selected = Some(i);
            self.set_folded(i, true, cx);
        } else if let Some(p) = parent_heading(&self.rows, i) {
            self.select_row(p, cx);
        }
    }

    /// → : 접힌 제목이면 펴고, 펼쳤으면 첫 하위로.
    pub(super) fn expand_key(&mut self, cx: &mut Context<Self>) {
        self.sync_visible(cx);
        let Some(i) = self.cursor_row() else { return };
        if !self.kids.get(i).copied().unwrap_or(false) {
            return;
        }
        // 찾는 중: 접힘은 무시하므로 첫 하위(보이면)로만
        if self.searching() {
            if self.visible.binary_search(&(i + 1)).is_ok() {
                self.select_row(i + 1, cx);
            }
            return;
        }
        if self.folded.get(i).copied().unwrap_or(false) {
            self.selected = Some(i);
            self.set_folded(i, false, cx);
        } else {
            self.select_row(i + 1, cx);
        }
    }

    /// Enter(편집기로 가며 초점도) · Space(가 보기, 초점은 목록에). 묶음 머리 줄이면 접기/펼치기(초점은 목록에).
    pub(super) fn go_selected(&mut self, leave: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.cursor_row() else { return };
        if matches!(self.rows[i].kind, RowKind::Group(_)) {
            self.sync_visible(cx);
            let folded = self.folded.get(i).copied().unwrap_or(false);
            self.selected = Some(i);
            self.set_folded(i, !folded, cx);
            return;
        }
        let line = self.rows[i].line;
        self.selected = Some(i);
        if self.rows[i].kind == RowKind::Link {
            Self::open_linked(self.rows[i].text.clone(), window, cx);
            return;
        }
        self.jump(line, window, cx);
        if leave {
            lk::leave_list(window, cx);
        }
    }

    /// 타자 찾기. 줄 이름표는 찾을 때(글자 입력) 필요한 줄만 그때 만든다 — 화살표·Enter 같은 목록 키마다 모든 줄을 만들지 않는다.
    pub(super) fn type_ahead(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let cur = self.cursor_row().and_then(|i| self.visible.binary_search(&i).ok());
        let (rows, visible) = (&self.rows, &self.visible);
        if let Some(Some(p)) = lk::type_ahead(&mut self.ahead, ev, visible.len(), cur, |k| Self::row_label(&rows[visible[k]])) {
            let i = self.visible[p];
            self.select_row(i, cx);
            cx.stop_propagation();
        }
    }

    /// 찾기 칸에 초점이 있는가(공용 목록 키가 칸에서 왔는가).
    pub(super) fn from_search(&self, window: &Window, cx: &App) -> bool {
        lk::from_search(&self.query.read(cx).focus_handle(cx), window)
    }

    /// 찾기 칸 → 목록: 목록에 초점, 고른 줄이 없으면 보이는 첫 항목(묶음 머리 줄 아닌 것).
    pub(super) fn enter_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        self.sync_visible(cx);
        if self.selected.is_none_or(|s| self.visible.binary_search(&s).is_err()) {
            let first = self.visible.iter().copied().find(|&i| !matches!(self.rows[i].kind, RowKind::Group(_))).or(self.visible.first().copied());
            if let Some(i) = first {
                self.select_row(i, cx);
            }
        }
        cx.notify();
    }

    pub(super) fn list_actions<E: InteractiveElement>(el: E, cx: &mut Context<Self>) -> E {
        el.on_action(cx.listener(|this, _: &lk::SelectPrev, window, cx| {
            if this.from_search(window, cx) {
                return;
            }
            this.move_selection(-1, cx)
        }))
        .on_action(cx.listener(|this, _: &lk::SelectNext, window, cx| {
            if this.from_search(window, cx) {
                return this.enter_list(window, cx);
            }
            this.move_selection(1, cx)
        }))
        .on_action(cx.listener(|this, _: &lk::PageUp, _, cx| {
            let p = this.page(cx);
            this.move_selection(-p, cx)
        }))
        .on_action(cx.listener(|this, _: &lk::PageDown, _, cx| {
            let p = this.page(cx);
            this.move_selection(p, cx)
        }))
        .on_action(cx.listener(|this, _: &lk::SelectFirst, _, cx| this.move_selection(isize::MIN / 2, cx)))
        .on_action(cx.listener(|this, _: &lk::SelectLast, _, cx| this.move_selection(isize::MAX / 2, cx)))
        .on_action(cx.listener(|this, _: &lk::Activate, window, cx| {
            if this.from_search(window, cx) {
                return this.enter_list(window, cx);
            }
            this.go_selected(true, window, cx)
        }))
        .on_action(cx.listener(|this, _: &lk::Preview, window, cx| this.go_selected(false, window, cx)))
        .on_action(cx.listener(|this, _: &lk::Collapse, _, cx| this.collapse_key(cx)))
        .on_action(cx.listener(|this, _: &lk::Expand, _, cx| this.expand_key(cx)))
        .on_action(cx.listener(|this, _: &lk::Cancel, window, cx| {
            // 찾기 칸에 글이 있으면 칸이 지운다(Esc 지우기)
            if this.from_search(window, cx) && !this.query.read(cx).value().is_empty() {
                cx.propagate();
            } else if !this.ahead.prefix().is_empty() {
                this.ahead.reset();
            } else {
                lk::leave_list(window, cx);
            }
        }))
    }
}
