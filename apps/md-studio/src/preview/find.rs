//! 미리 보기 안에서 찾기(찾기 줄·강조·다음/이전).
//! `preview.rs` 에서 떼어 냈다(2026-11-11 구조 정리).

use super::*;

impl Preview {
    /// 찾은 곳이 있다(다음·이전 찾기 메뉴의 켜짐).
    pub(crate) fn find_has_matches(&self) -> bool {
        self.find.as_ref().is_some_and(|f| !f.matches.is_empty())
    }

    /// 찾는 말이 들어 있다(다음/이전 찾기가 바로 돈다).
    pub(crate) fn find_open(&self) -> bool {
        self.find.as_ref().is_some_and(|f| !f.query.is_empty())
    }

    /// 도구 모음 찾기 칸: (입력 상태, 찾은 수 글).
    pub(crate) fn find_ui(&self) -> Option<(Entity<InputState>, String)> {
        let f = self.find.as_ref()?;
        let status = if f.query.is_empty() {
            String::new()
        } else if f.matches.is_empty() {
            lumi_i18n::t!("pfind-none")
        } else {
            format!("{}/{}{}", f.current + 1, f.matches.len(), if f.matches.len() >= FIND_LIMIT { "+" } else { "" })
        };
        Some((f.input.clone(), status))
    }

    /// 찾기 입력란을 만들어 둔다(도구 모음의 찾기 칸 — 미리보기만 보기가 그릴 때).
    pub(crate) fn ensure_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.find.is_none() {
            let input = lumi_shell::search_input_state(lumi_i18n::t!("pfind-placeholder"), window, cx);
            // 언어를 바꾸면 안내 글도 다시 건다(만들 때 한 번 넣은 글)
            lumi_shell::relocalize::track_placeholder(&input, "pfind-placeholder", window, cx);
            let sub = cx.subscribe(&input, |this: &mut Self, _, ev: &InputEvent, cx| match ev {
                InputEvent::Change => this.run_find(cx),
                InputEvent::PressEnter { shift, .. } => this.find_next(!*shift, cx),
                _ => {}
            });
            self.find = Some(FindState { input, query: String::new(), matches: Vec::new(), current: 0, _sub: sub });
        }
    }

    /// 찾기 칸에 초점을 준다(찾기 명령).
    pub(crate) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ensure_find(window, cx);
        if let Some(f) = &self.find {
            f.input.update(cx, |s, cx| s.focus(window, cx));
        }
        cx.notify();
    }

    /// 입력한 말로 다시 찾는다(대소문자 무시, 그려진 글 안 — 큰 문서는 지금 그려진 구간).
    pub(super) fn run_find(&mut self, cx: &mut Context<Self>) {
        let Some(f) = &mut self.find else { return };
        let query = f.input.read(cx).value().to_string();
        let rendered = self.doc.read(cx).rendered_text();
        let text = rendered.as_str();
        let mut matches = Vec::new();
        if !query.is_empty() {
            let (hay, needle) = (text.to_lowercase(), query.to_lowercase());
            // 소문자로 바꿔 길이가 달라지는 글(특수 문자)이 있으면 원문에서 그대로 찾는다(자리가 어긋나지 않게)
            let (hay, needle) = if hay.len() == text.len() { (hay, needle) } else { (text.to_string(), query.clone()) };
            let mut from = 0;
            while let Some(at) = hay[from..].find(&needle) {
                let start = from + at;
                let end = start + needle.len();
                if text.is_char_boundary(start) && text.is_char_boundary(end) {
                    matches.push(start..end);
                    if matches.len() >= FIND_LIMIT {
                        break;
                    }
                }
                from = end.max(start + 1);
                while from < hay.len() && !hay.is_char_boundary(from) {
                    from += 1;
                }
            }
        }
        let keep = f.query == query;
        f.query = query;
        f.current = if keep { f.current.min(matches.len().saturating_sub(1)) } else { 0 };
        f.matches = matches;
        self.paint_find(true, cx);
    }

    /// 찾은 자리 강조를 칠하고 지금 자리를 보이게 한다.
    pub(super) fn paint_find(&mut self, reveal: bool, cx: &mut Context<Self>) {
        let Some(f) = &self.find else { return };
        let (hit, now) = (cx.theme().warning.opacity(0.35), cx.theme().primary.opacity(0.55));
        let highlights: Vec<RangeHighlight> =
            f.matches.iter().enumerate().map(|(i, r)| RangeHighlight::new(r.clone(), if i == f.current { now } else { hit })).collect();
        let at = f.matches.get(f.current).cloned();
        self.doc.update(cx, |d, cx| {
            if highlights.is_empty() {
                d.clear_range_highlights(cx);
            } else {
                let _ = d.set_range_highlights(highlights, cx);
            }
            if reveal && let Some(r) = at {
                let _ = d.reveal_range(r, cx);
            }
        });
        cx.notify();
    }

    /// 다음(orward)·이전 찾은 자리로(끝에서 돈다). 찾는 말이 없으면 입력란으로.
    pub(crate) fn find_next(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(f) = &mut self.find else { return };
        if f.matches.is_empty() {
            return;
        }
        let n = f.matches.len();
        f.current = if forward { (f.current + 1) % n } else { (f.current + n - 1) % n };
        self.paint_find(true, cx);
    }

    /// 찾기 줄 요약(찾은 수·지금 번호) — 시험·화면 표시용.
    #[cfg(test)]
    pub(crate) fn find_summary(&self) -> Option<(usize, usize)> {
        self.find.as_ref().map(|f| (f.matches.len(), f.current))
    }

    /// 시험: 찾는 말을 넣는다.
    #[cfg(test)]
    pub(crate) fn find_set_query_for_test(&mut self, q: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_find(window, cx);
        if let Some(f) = &self.find {
            f.input.update(cx, |s, cx| s.set_value(q.to_string(), window, cx));
        }
        self.run_find(cx);
    }
}
