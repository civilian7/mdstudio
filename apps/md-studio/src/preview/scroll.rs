//! 미리 보기의 굴리기: 키보드 굴리기와 편집기 ↔ 미리 보기 스크롤 맞추기.
//! `preview.rs` 에서 떼어 냈다(2026-11-11 구조 정리).

use super::*;

impl Preview {
    /// 키보드로 굴린다: `lines` 줄씩, 쪽 단위면 보이는 높이의 90%.
    pub(super) fn key_scroll(&mut self, step: KeyStep, cx: &mut Context<Self>) {
        if self.win.is_some() {
            self.key_scrolled = true;
            self.quiet_until = None;
        } else {
            self.quiet_until = Some(std::time::Instant::now() + Duration::from_millis(400));
        }
        self.doc.update(cx, |d, cx| {
            let list = d.list_state();
            let view = list.viewport_bounds().size.height;
            match step {
                KeyStep::Lines(n) => list.scroll_by(px(KEY_LINE_PX) * n as f32),
                KeyStep::Page(dir) => list.scroll_by(view * 0.9 * dir as f32),
                KeyStep::Top => list.scroll_to(ListOffset { item_ix: 0, offset_in_item: px(0.) }),
                KeyStep::Bottom => list.scroll_to_end(),
            }
            cx.notify();
        });
    }

    /// 미리보기를 맨 위 블록 `ix` 의 `frac` 자리로 굴린다.
    pub(super) fn scroll_to_block(&mut self, ix: usize, frac: f32, cx: &mut Context<Self>) {
        self.doc.update(cx, |d, cx| {
            let list = d.list_state();
            let count = list.item_count();
            if count == 0 {
                return;
            }
            let ix = ix.min(count - 1);
            let offset = list.bounds_for_item(ix).map(|b| b.size.height * frac).unwrap_or(px(0.));
            list.scroll_to(ListOffset { item_ix: ix, offset_in_item: offset });
            cx.notify();
        });
    }

    /// 편집기 맨 윗줄이 바뀌었으면 미리보기를 그 블록으로(원본 `TMdPreviewSync.SyncNow`).
    pub(super) fn sync_scroll(&mut self, cx: &mut Context<Self>) {
        // 숨은 미리보기는 맞추지 않는다(보이게 되면 다음 틱이 맞춘다)
        if !self.visible() {
            return;
        }
        let Some(editor) = self.editor.upgrade() else { return };
        // 스크롤바 썸네일을 끄는 중이거나 끌어 둔 줄이 남았으면: 그 줄 둘레로 구간을 맞춘다(끄는 동안은 다른 맞추기를 하지 않는다 —
        // 편집기를 따라 굴리거나 구간을 되돌리면 썸네일과 내용이 어긋난다)
        if self.bar.dragging() || self.bar.has_target() {
            self.follow_bar(&editor, cx);
            if self.bar.dragging() || self.bar.has_target() {
                return;
            }
        }
        // 편집기가 한 번도 그려지지 않았으면(미리보기만 보기로 큰 문서를 열었다) 맨 윗줄을 모른다 — 구간 보기는 마지막으로 맞춘 줄을
        // 편집기 자리로 삼아 미리보기 쪽 굴리기(마우스·키)로 구간을 따라가게 한다
        // 미리보기만 보기에서도 편집기는 숨기 전 맨 윗줄에 멈춰 있어(그려지지 않는다) 그 줄로 구간을 되돌리지 않게, 구간 보기는 마지막으로
        // 맞춘 줄을 편집기 자리로 삼는다
        // 통째로 그리는 문서도 같다(2026-12-10 사용자 보고): 숨은 편집기에 준 자리는 그려질 때까지 적용되지 않아, 옛 맨 윗줄을
        // 편집기가 움직인 것으로 보고 휠로 굴린 미리보기를 그 줄로 되돌렸다
        let hidden = self.owner_tab.is_some_and(|t| crate::cmd_gaps::preview_only(t, cx));
        if !hidden {
            self.wheel_scrolled = false;
        } else if self.wheel_scrolled && self.win.is_none() && self.synced_line.is_none() {
            // 아직 맞춘 줄이 없는데 사람이 이미 굴렸다: 블록 지도가 준비되면 지금 보이는 줄을 맞춘 줄로 삼고, 그 전에는 건드리지 않는다
            let (ix, count) = {
                let doc = self.doc.read(cx);
                let list = doc.list_state();
                (list.logical_scroll_top().item_ix, list.item_count())
            };
            if count > 0 && count == self.item_map().len() {
                self.synced_line = self.item_map().line_for_block(ix.min(count - 1), 0.0);
                self.preview_top = Some(ix.min(count - 1));
            }
            return;
        }
        let top = match self.editor_top(cx) {
            Some(t) if !hidden => t,
            other if hidden || self.win.is_some() => match self.synced_line.or(other) {
                Some(t) => t,
                None if self.win.is_some() => 0,
                None => return,
            },
            _ => return,
        };
        // 구간 보기: 구간을 만드는 중이면 기다린다(다 되면 그 줄로 굴린다 — 파싱 결과 알림을 놓쳐도 여기서 다시 본다)
        if self.win.is_some() && (self.win_job.is_some() || self.pending_line.is_some()) {
            self.scroll_pending(cx);
            return;
        }
        // 미리보기를 사람이 굴렸으면 편집기를 따라 굴린다(묶음 N). 구간 보기에서 빈 칸까지 굴렸으면 그 줄 둘레로 구간을 다시 만든다
        if self.sync_from_preview(top, &editor, cx) {
            if let (Some(line), Some(w)) = (self.synced_line, &self.win)
                && !w.plan.covers(line, view_window::SLACK_LINES)
            {
                let (doc, index) = (w.doc.clone(), w.index.clone());
                self.rebuild_window(doc, Some(index), line, false, cx);
            }
            return;
        }
        // 우리가 굴려 둔 뒤 편집기가 움직이지 않았으면 편집기 쪽 변화는 없다(감긴 줄 때문에 맨 윗줄이 어림과 다른 것을 새 이동으로 보지 않는다)
        let editor_idle = match self.editor_set_y {
            Some(y) if (editor.read(cx).scroll_offset().y.as_f32() - y).abs() < 1.0 => true,
            Some(_) => {
                self.editor_set_y = None;
                false
            }
            None => false,
        };
        if editor_idle || self.synced_line == Some(top) {
            self.follow_spacer(&editor, cx);
            return;
        }
        // 구간 보기: 편집기가 구간 끝 가까이·밖으로 가면 그 둘레로 구간을 다시 만든다(다 되면 그 줄로 굴린다)
        if let Some(w) = &self.win
            && !w.plan.covers(top, view_window::SLACK_LINES)
        {
            self.synced_line = Some(top);
            let (doc, index) = (w.doc.clone(), w.index.clone());
            self.rebuild_window(doc, Some(index), top, false, cx);
            return;
        }
        self.quiet_until = Some(std::time::Instant::now() + std::time::Duration::from_millis(400));
        self.synced_line = Some(top);
        let count = self.doc.read(cx).list_state().item_count();
        if count == self.item_map().len() {
            if let Some((ix, frac)) = self.item_map().block_for_line(top) {
                // 맨 위면 미리보기도 맨 위
                let frac = if top == 0 { 0.0 } else { frac };
                self.scroll_to_block(ix, frac, cx);
            }
        } else if count > 0 && self.win.is_none() {
            // 블록 차례가 어긋났으면(아직 파싱 중 등) 비율로 떨어진다(원본과 같다)
            let total = self.shown.lines().count().max(1);
            self.scroll_to_block((top * count) / total, 0.0, cx);
        }
    }

    /// 스크롤바를 끌어 가려는 줄이 있으면 그 줄을 맨 위로: 구간 안이면 바로 굴리고, 밖이면 그 둘레로 구간을 다시 만든다(만드는 중이면 가장
    /// 새 줄만 남겨 두었다가 다 되면). 편집기도 그 줄로 옮겨 편집기 쪽 맞추기가 되돌리지 않게 한다.
    pub(super) fn follow_bar(&mut self, editor: &Entity<EditorState>, cx: &mut Context<Self>) {
        // 막 만든 구간이 파싱되어 기다리던 줄로 굴릴 차례인지 본다(끄는 동안은 아래 일반 맞추기가 돌지 않아 여기서 한다)
        if self.win_job.is_none() && self.pending_line.is_some() {
            self.scroll_pending(cx);
        }
        if self.win_job.is_some() || self.pending_line.is_some() {
            return;
        }
        let (map_len, doc_lines) = match &self.win {
            Some(w) => (w.plan.blocks.len(), w.plan.doc_lines),
            None => (self.blocks.len(), self.shown.lines().count().max(1)),
        };
        if self.doc.read(cx).list_state().item_count() != map_len {
            return;
        }
        let Some(line_f) = self.bar.take_target() else { return };
        let line = (line_f.round() as usize).min(doc_lines.saturating_sub(1));
        let found = self.item_map().block_for_line(line);
        // 구간 보기면 구간 밖일 때 그 둘레로 다시 만든다(통째로 그리는 문서는 늘 안이다)
        let (covered, rebuild) = match &self.win {
            Some(w) => (w.plan.covers(line, view_window::SLACK_LINES), Some((w.doc.clone(), w.index.clone()))),
            None => (true, None),
        };
        let set_y = editor.update(cx, |e, cx| {
            let lh = e.line_height().unwrap_or(px(16.));
            let x = e.scroll_offset().x;
            e.set_scroll_offset(point(x, -(lh * line as f32)), cx);
            (-(lh * line as f32)).as_f32()
        });
        self.editor_set_y = Some(set_y);
        self.synced_line = Some(line);
        match (covered, found, rebuild) {
            (true, Some((ix, frac)), _) => {
                self.quiet_until = Some(std::time::Instant::now() + std::time::Duration::from_millis(400));
                self.preview_top = None;
                self.scroll_to_block(ix, frac, cx);
            }
            (_, _, Some((doc, index))) => self.rebuild_window(doc, Some(index), line, false, cx),
            _ => {}
        }
    }
    /// 구간 보기에서 미리보기가 빈 칸(구간 밖)까지 굴려졌으면 — 스크롤바를 끌어 끝으로 가거나 마우스가 미리보기 밖에 있어도 —
    /// 그 줄 둘레로 구간을 다시 만들고 편집기도 그 줄로 옮긴다(안 그러면 빈 화면만 보인다).
    pub(super) fn follow_spacer(&mut self, editor: &Entity<EditorState>, cx: &mut Context<Self>) {
        // (구간을 막 다시 만든 직후의 조용한 시간은 따지지 않는다 — 빈 칸에 닿았을 때만 움직이므로 우리 굴림과 헷갈리지 않고,
        // 기다리면 끌기가 이어질 때 빈 화면이 그만큼 길어진다)
        if self.win_job.is_some() || self.pending_line.is_some() {
            return;
        }
        let Some(w) = &self.win else { return };
        let (ix, frac, count) = {
            let list = self.doc.read(cx).list_state();
            let off = list.logical_scroll_top();
            let count = list.item_count();
            let frac = list.bounds_for_item(off.item_ix).map(|b| (off.offset_in_item / b.size.height.max(px(1.))).clamp(0., 1.)).unwrap_or(0.);
            (off.item_ix, frac, count)
        };
        if count == 0 || count != w.plan.blocks.len() {
            return;
        }
        let (ix, frac) = if ix >= count { (count - 1, 1.0) } else { (ix, frac) };
        let Some(line) = w.plan.blocks.line_for_block(ix, frac) else { return };
        if w.plan.seg.lines().contains(&line) {
            return;
        }
        let (doc, index) = (w.doc.clone(), w.index.clone());
        let set_y = editor.update(cx, |e, cx| {
            let lh = e.line_height().unwrap_or(px(16.));
            let x = e.scroll_offset().x;
            e.set_scroll_offset(point(x, -(lh * line as f32)), cx);
            // (읽어 오면 다음 그리기 전이라 옛 값이다 — 준 값을 적어 둔다)
            (-(lh * line as f32)).as_f32()
        });
        self.editor_set_y = Some(set_y);
        self.synced_line = Some(line);
        self.rebuild_window(doc, Some(index), line, false, cx);
    }

    /// 미리보기 맨 위 블록이 사람 손으로 바뀌었으면 편집기를 그 원문 줄로 굴린다(묶음 N). 굴렸으면 참.
    /// 편집기 자리는 줄 × 줄 높이 어림이라 긴 줄이 감긴 문서에서는 조금 어긋난다.
    pub(super) fn sync_from_preview(&mut self, editor_top: usize, editor: &Entity<EditorState>, cx: &mut Context<Self>) -> bool {
        let (top, count) = {
            let list = self.doc.read(cx).list_state();
            let off = list.logical_scroll_top();
            let count = list.item_count();
            // 끝까지 굴린 직후(End)는 맨 위 항목 번호가 항목 수와 같다 — 마지막 항목의 끝으로 본다
            if count > 0 && off.item_ix >= count {
                ((count - 1, 1.0), count)
            } else {
                let frac = list.bounds_for_item(off.item_ix).map(|b| (off.offset_in_item / b.size.height.max(px(1.))).clamp(0., 1.)).unwrap_or(0.);
                ((off.item_ix, frac), count)
            }
        };
        let before = self.preview_top.replace(top.0);
        let quiet = self.quiet_until.is_some_and(|t| std::time::Instant::now() < t);
        let key = self.key_scrolled && self.win.is_some();
        let human = self.hovered || key;
        // 키로 굴렸으면 처음 본 맨 위 항목이라도(틱이 키보다 늦게 처음 돈 경우) 바뀐 것으로 본다
        let changed = before != Some(top.0) && (before.is_some() || key);
        if changed {
            self.key_scrolled = false;
        }
        if !human || quiet || !changed || count != self.item_map().len() || !crate::look_prefs::preview(cx).sync_from_preview {
            return false;
        }
        let Some(line) = self.item_map().line_for_block(top.0, top.1) else { return false };
        if line == editor_top {
            return false;
        }
        let set_y = editor.update(cx, |e, cx| {
            let lh = e.line_height().unwrap_or(px(16.));
            let x = e.scroll_offset().x;
            e.set_scroll_offset(point(x, -(lh * line as f32)), cx);
            // (읽어 오면 다음 그리기 전이라 옛 값이다 — 준 값을 적어 둔다)
            (-(lh * line as f32)).as_f32()
        });
        self.editor_set_y = Some(set_y);
        self.synced_line = Some(line);
        true
    }
}
