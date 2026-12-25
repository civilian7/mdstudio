//! 목차 패널의 머리 줄과 찾기 칸.
//! `outline.rs` 에서 떼어 냈다(2026-11-11 구조 정리).

use super::*;

impl OutlinePanel {
    // ── 머리 줄 · 찾기 ──────────────────────────────────────────────────

    /// 머리 줄: [목차 찾기] 칸. 모두 접기/펼치기는 오른쪽 누르기 메뉴에 있다(2026-11-11 — 모든 화면 같은 방식).
    pub(super) fn toolbar(&self, cx: &mut Context<Self>) -> Div {
        chrome::panel_toolbar(chrome::Bar::Side, cx)
            .gap(layout::gap_sm(cx))
            .child(div().flex_1().min_w_0().child(lumi_shell::SearchInput::new("md-outline-search", &self.query).drives_list()))
    }

    /// 찾는 중인가(찾을 말이 있다).
    pub(crate) fn searching(&self) -> bool {
        !self.search.words.is_empty()
    }

    /// 찾을 말이 바뀌었다.
    pub(super) fn set_query(&mut self, text: &str, cx: &mut Context<Self>) {
        let words = query_words(text);
        if words == self.search.words {
            return;
        }
        let was = self.searching();
        self.search.words = words;
        if !self.searching() {
            // 지우면 접힘 그대로의 보이는 줄로(접힘 집합은 건드린 적 없다)
            self.search.task = None;
            self.search.found = None;
            self.vis_for = None;
            self.scroll_pending = true;
        } else if !was {
            self.selected = None;
        }
        self.refilter(cx);
        cx.notify();
    }

    /// 지금 줄·낱말로 다시 거른다(작은 목차는 바로, 큰 목차는 쉼 뒤 배경에서).
    pub(super) fn refilter(&mut self, cx: &mut Context<Self>) {
        if !self.searching() {
            return;
        }
        let words = self.search.words.clone();
        let rows_gen = self.rows_gen;
        if self.search.found.as_ref().is_some_and(|(g, w, _)| *g == rows_gen && *w == words) {
            return;
        }
        // 화면 글(소문자)은 줄 판마다 한 번
        if self.search.labels.as_ref().is_none_or(|(g, _, _)| *g != rows_gen) {
            let labels: Vec<String> = self.rows.iter().map(|r| if matches!(r.kind, RowKind::Group(_)) { String::new() } else { Self::row_label(r).to_lowercase() }).collect();
            self.search.labels = Some((rows_gen, Arc::new(self.rows.clone()), Arc::new(labels)));
        }
        let Some((_, rows, labels)) = self.search.labels.clone() else { return };
        if rows.len() <= SEARCH_SYNC_ROWS {
            let found = search(&rows, &labels, &words);
            self.take_found(rows_gen, words, found, cx);
            return;
        }
        self.search.task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SEARCH_DELAY).await;
            let w = words.clone();
            let found = cx.background_spawn(async move { search(&rows, &labels, &w) }).await;
            let _ = this.update(cx, |this, cx| {
                if this.rows_gen == rows_gen && this.search.words == words {
                    this.take_found(rows_gen, words, found, cx);
                }
            });
        }));
    }

    pub(super) fn take_found(&mut self, rows_gen: u64, words: Vec<String>, found: Found, cx: &mut Context<Self>) {
        self.search.found = Some((rows_gen, words, found));
        self.search.task = None;
        self.vis_for = None;
        self.scroll_pending = true;
        cx.notify();
    }

    /// 찾은 줄 수(시험, 결과가 없으면 `None`).
    #[cfg(test)]
    pub(crate) fn found_count(&self) -> Option<usize> {
        self.search.found.as_ref().map(|(_, _, f)| f.count)
    }

    /// 찾기 칸(시험).
    #[cfg(test)]
    pub(crate) fn query_for_test(&self) -> Entity<InputState> {
        self.query.clone()
    }
}
