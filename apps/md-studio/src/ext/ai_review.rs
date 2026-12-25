//! 편집 제안 모아 검토(2026-11-10): 에이전트 대화에서 문서 고치기 도구를 부를 때마다 확인 창을 띄우는 대신, 고친 것을 사본에만
//! 쌓아 두었다가([`Staged`]) 답이 끝난 뒤 한 창에서 항목별로 골라 적용한다([`review`]).
//!
//! - 대화 중: 도구는 「쌓인 글」을 읽고 고친다(앞 제안 위에 다음 제안). 실제 문서는 그대로다.
//! - 검토: 항목마다 체크(처음엔 모두 켜짐). 고른 것만 차례대로 다시 맞춰([`merge_picked`]) 문서마다 편집 한 번(실행 취소 한 번)으로
//!   넣는다. 거른 제안 위에 얹힌 제안(같은 자리를 다시 고친 것)은 적용하지 못하고 그 까닭을 알린다.
//! - 대화 중 사용자가 그 문서를 손으로 고치면 그 문서의 앞 제안은 버린다(자리가 맞지 않는다).

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _, checkbox::Checkbox, notification::Notification, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth};
use md_studio_mcp::{Doc, WriteRequest};

use crate::area::AreaHandle;

type Edits = [(Range<usize>, String)];

/// 대화 동안 쌓인 제안과 문서별 (제안 전 실제 글, 쌓인 글).
#[derive(Default)]
pub(crate) struct Staged {
    items: Vec<WriteRequest>,
    texts: HashMap<i64, (String, String)>,
}

pub(crate) type SharedStaged = Arc<Mutex<Staged>>;

impl Staged {
    /// 문서 사본에 쌓인 글을 덮는다(실제 글이 제안 전 그대로일 때만 — 사용자가 고쳤으면 실제 글을 보여 준다).
    pub(crate) fn overlay(&self, docs: &mut [Doc]) {
        for d in docs {
            if let Some((live, staged)) = self.texts.get(&d.id)
                && d.text == *live
            {
                d.text = staged.clone();
                let clamp = |p: usize| {
                    let mut p = p.min(d.text.len());
                    while !d.text.is_char_boundary(p) {
                        p -= 1;
                    }
                    p
                };
                d.selection = clamp(d.selection.start)..clamp(d.selection.end);
            }
        }
    }

    /// 제안 하나를 쌓는다. `req.base` 가 쌓인 글과 다르면(사용자가 그 사이 고쳤다) 그 문서의 앞 제안을 버리고 새로 시작한다.
    pub(crate) fn stage(&mut self, req: WriteRequest) -> Result<(), String> {
        let after = apply_edits(&req.base, &req.edits).ok_or("the edit does not fit the document; read it again")?;
        let live = match self.texts.get(&req.doc) {
            Some((live, staged)) if *staged == req.base => live.clone(),
            Some(_) => {
                log::info!("편집 제안: 문서 {} 가 그 사이 바뀌어 앞 제안을 버린다", req.doc);
                self.items.retain(|r| r.doc != req.doc);
                req.base.clone()
            }
            None => req.base.clone(),
        };
        self.texts.insert(req.doc, (live, after));
        self.items.push(req);
        Ok(())
    }

    /// 쌓인 제안을 꺼낸다(부른 차례대로).
    pub(crate) fn take(&mut self) -> Vec<WriteRequest> {
        self.texts.clear();
        std::mem::take(&mut self.items)
    }
}

/// 한 글에 대한 동시 편집(겹치지 않는 구간들)을 적용한다. 구간이 글 밖·글자 중간·서로 겹치면 `None`.
fn apply_edits(base: &str, edits: &Edits) -> Option<String> {
    let mut order: Vec<&(Range<usize>, String)> = edits.iter().collect();
    order.sort_by_key(|e| std::cmp::Reverse((e.0.start, e.0.end)));
    let mut out = base.to_string();
    let mut limit = base.len();
    for (r, new) in order {
        if r.start > r.end || r.end > limit || !base.is_char_boundary(r.start) || !base.is_char_boundary(r.end) {
            return None;
        }
        out.replace_range(r.clone(), new);
        limit = r.start;
    }
    Some(out)
}

/// 거른 제안 때문에 「쌓인 글」(S) 과 「실제로 만들어 가는 글」(C) 이 달라진 구간: S 의 `s..s+s_len` ↔ C 의 길이 `c_len` 구간.
#[derive(Clone, Copy, Debug)]
struct Div {
    s: usize,
    s_len: usize,
    c_len: usize,
}

/// 편집 구간 `a..b`(S 좌표) 기준으로 갈린 구간을 (앞쪽 개수, 겹치는 것 끝 번호) 로 나눈다.
fn split(divs: &[Div], a: usize, b: usize) -> (usize, usize) {
    let i0 = divs.iter().position(|d| d.s + d.s_len > a).unwrap_or(divs.len());
    let mut i1 = i0;
    while i1 < divs.len() && divs[i1].s < b && a < divs[i1].s + divs[i1].s_len {
        i1 += 1;
    }
    (i0, i1)
}

/// 고른 제안만 차례대로 적용한 글. `items` = (그 제안의 편집 — 바로 앞 제안까지 모두 적용한 글 기준, 골랐는가).
/// 돌려주는 값 = (결과 글, 제안마다 적용했는가). 거른 제안이 바꾼 자리에 걸친 제안은 적용하지 못한다(`false`).
pub(crate) fn merge_picked(live: &str, items: &[(&Edits, bool)]) -> (String, Vec<bool>) {
    let mut c = live.to_string();
    let mut divs: Vec<Div> = Vec::new();
    let mut done = Vec::with_capacity(items.len());
    for (edits, picked) in items {
        let mut order: Vec<&(Range<usize>, String)> = edits.iter().collect();
        order.sort_by_key(|e| std::cmp::Reverse((e.0.start, e.0.end)));
        let clean = order.iter().all(|(r, _)| {
            let (i0, i1) = split(&divs, r.start, r.end);
            i0 == i1
        });
        let apply = *picked && clean;
        done.push(apply);
        for (r, new) in order {
            let (a, b) = (r.start, r.end);
            let (i0, i1) = split(&divs, a, b);
            let delta = new.len() as isize - (b - a) as isize;
            if apply {
                let off: isize = divs[..i0].iter().map(|d| d.c_len as isize - d.s_len as isize).sum();
                let (ca, cb) = ((a as isize + off) as usize, (b as isize + off) as usize);
                if cb > c.len() || !c.is_char_boundary(ca) || !c.is_char_boundary(cb) {
                    // 있을 수 없는 자리(안전망) — 이 편집은 건너뛴다
                    continue;
                }
                c.replace_range(ca..cb, new);
            } else {
                // 거름: S 에는 들어가고 C 에는 안 들어간다 → 갈린 구간으로 적어 둔다(걸친 구간은 하나로 합친다)
                let lo = divs[i0..i1].first().map_or(a, |d| d.s.min(a));
                let hi = divs[i0..i1].last().map_or(b, |d| (d.s + d.s_len).max(b));
                let extra: isize = divs[i0..i1].iter().map(|d| d.c_len as isize - d.s_len as isize).sum();
                let merged = Div { s: lo, s_len: ((hi - lo) as isize + delta) as usize, c_len: ((hi - lo) as isize + extra) as usize };
                divs.splice(i0..i1, [merged]);
                for d in &mut divs[i0 + 1..] {
                    d.s = (d.s as isize + delta) as usize;
                }
                continue;
            }
            for d in &mut divs[i1..] {
                d.s = (d.s as isize + delta) as usize;
            }
        }
    }
    (c, done)
}

/// 고른 제안을 문서에 넣는다(문서마다 편집 한 번). 돌려주는 값 = (적용한 수, 적용 못 한 까닭들).
fn apply_picked(items: &[WriteRequest], picks: &[bool], window: &mut Window, cx: &mut App) -> (usize, Vec<String>) {
    let mut docs: Vec<i64> = Vec::new();
    for r in items {
        if !docs.contains(&r.doc) {
            docs.push(r.doc);
        }
    }
    let (mut applied, mut failed) = (0usize, Vec::new());
    for doc in docs {
        let mine: Vec<(&WriteRequest, bool)> = items.iter().zip(picks).filter(|(r, _)| r.doc == doc).map(|(r, p)| (r, *p)).collect();
        let wanted = mine.iter().filter(|(_, p)| *p).count();
        if wanted == 0 {
            continue;
        }
        let title = mine[0].0.title.clone();
        let live = AreaHandle::get(cx)
            .and_then(|a| a.read(cx).tabs().iter().find(|t| t.entity_id().as_u64() as i64 == doc).cloned())
            .map(|t| t.read(cx).editor().read(cx).value().to_string());
        let Some(live) = live else {
            failed.push(format!("{title}: {}", t!("aireview.closed")));
            continue;
        };
        if live != mine[0].0.base {
            failed.push(format!("{title}: {}", t!("aireview.changed")));
            continue;
        }
        let list: Vec<(&Edits, bool)> = mine.iter().map(|(r, p)| (&r.edits[..], *p)).collect();
        let (text, done) = merge_picked(&live, &list);
        let ok = done.iter().filter(|d| **d).count();
        if ok < wanted {
            failed.push(format!("{title}: {}", t!("aireview.depends", count = (wanted - ok) as i64)));
        }
        if text == live {
            continue;
        }
        // 바뀐 가운데만 한 편집으로(앞뒤 같은 글은 건드리지 않는다)
        let pre = live.bytes().zip(text.bytes()).take_while(|(x, y)| x == y).count();
        let mut pre = pre.min(live.len()).min(text.len());
        while !live.is_char_boundary(pre) || !text.is_char_boundary(pre) {
            pre -= 1;
        }
        let suf = live[pre..].bytes().rev().zip(text[pre..].bytes().rev()).take_while(|(x, y)| x == y).count();
        let (mut le, mut te) = (live.len() - suf, text.len() - suf);
        while !live.is_char_boundary(le) || !text.is_char_boundary(te) {
            le += 1;
            te += 1;
        }
        let req = WriteRequest { tool: "review".into(), doc, title: title.clone(), base: live.clone(), edits: vec![(pre..le, text[pre..te].to_string())], summary: String::new(), preview: String::new() };
        match crate::ext::mcp_ui::apply_write(&req, window, cx) {
            Ok(()) => applied += ok,
            Err(e) => failed.push(format!("{title}: {e}")),
        }
    }
    (applied, failed)
}

/// 시험이 검토 창을 다룬다: 체크 상태와 [고른 것 적용] 손잡이.
#[cfg(test)]
pub(crate) struct ReviewForTest {
    pub submit: dialog_kit::FormSubmit,
    pub picks: Rc<RefCell<Vec<bool>>>,
}
#[cfg(test)]
impl Global for ReviewForTest {}

/// 미리 보기 한 토막(앞 몇 줄).
fn clip(s: &str) -> String {
    let mut out: String = s.lines().take(4).collect::<Vec<_>>().join("\n");
    if out.chars().count() > 240 {
        out = out.chars().take(240).collect();
        out.push('…');
    } else if s.lines().count() > 4 {
        out.push('…');
    }
    out
}

/// 검토 창: 제안을 차례대로 보이고 고른 것만 적용한다. 닫거나 [취소]면 아무것도 바꾸지 않는다.
pub(crate) fn review(items: Vec<WriteRequest>, window: &mut Window, cx: &mut App) {
    if items.is_empty() {
        return;
    }
    let total = items.len();
    let items = Rc::new(items);
    let picks = Rc::new(RefCell::new(vec![true; total]));
    let form = dialog_kit::form_dialog("HelpAi", || t!("aireview.title").into())
        .width(DialogWidth::L)
        .enter_submits(false)
        .on_submit({
            let (items, picks) = (items.clone(), picks.clone());
            move |window, cx| {
                let (applied, failed) = apply_picked(&items, &picks.borrow(), window, cx);
                crate::ext::mcp_ui::refresh_now(cx);
                window.push_notification(Notification::info(t!("aireview.done", total = total as i64, applied = applied as i64)), cx);
                if !failed.is_empty() {
                    window.push_notification(Notification::warning(t!("aireview.failed", reason = failed.join(" / "))), cx);
                }
                true
            }
        })
        .on_cancel(move |window, cx| window.push_notification(Notification::info(t!("aireview.discarded", total = total as i64)), cx));
    let submit = form.submitter();
    #[cfg(test)]
    cx.set_global(ReviewForTest { submit: submit.clone(), picks: picks.clone() });
    let many_docs = items.iter().any(|r| r.doc != items[0].doc);
    form.open(window, cx, move |d, _, cx| {
        let now = picks.borrow().clone();
        let chosen = now.iter().filter(|p| **p).count();
        let border = cx.theme().border;
        let rows = items.iter().enumerate().map(|(i, r)| {
            let picks = picks.clone();
            let label = if many_docs { format!("{} · {} — {}", r.title, r.tool, r.summary) } else { format!("{} — {}", r.tool, r.summary) };
            v_flex()
                .py_1()
                .gap_0p5()
                .when(i > 0, |s| s.border_t_1().border_color(border))
                .child(Checkbox::new(("aireview-item", i)).small().label(label).checked(now[i]).on_click(move |on: &bool, window, _| {
                    picks.borrow_mut()[i] = *on;
                    window.refresh();
                }))
                .when(!r.preview.trim().is_empty(), |s| s.child(dialog_kit::hint_text(clip(&r.preview), cx).pl_6().whitespace_normal()))
        });
        d.child(
            v_flex()
                .gap(dialog_kit::row_gap(cx))
                .child(div().whitespace_normal().child(t!("aireview.body", count = total as i64)))
                .child(div().id("aireview-list").max_h(px(360.)).overflow_y_scrollbar().child(v_flex().children(rows)))
                .child(dialog_kit::hint_text(t!("aireview.hint"), cx))
                .child(
                    dialog_kit::button_row(cx)
                        .ok(submit.button("aireview-apply", t!("common.ok")).disabled(chosen == 0))
                        .cancel(dialog_kit::cancel_button("aireview-discard")),
                ),
        )
    });
}

#[cfg(test)]
mod tests {
    // `use super::*` 는 gpui 의 `test` 매크로까지 끌어와 `#[test]` 와 부딪친다 — 쓰는 것만 가져온다
    use super::{Edits, Staged, apply_edits, merge_picked};
    use md_studio_mcp::{Doc, WriteRequest};
    use std::ops::Range;

    fn e(a: usize, b: usize, s: &str) -> (Range<usize>, String) {
        (a..b, s.to_string())
    }

    /// 제안을 차례로 쌓으면서(앞 제안을 모두 적용한 글 기준) 고른 것만 적용한 결과를 본다.
    fn run(live: &str, steps: &[(&str, &str, bool)]) -> (String, Vec<bool>) {
        // 각 단계 = 쌓인 글에서 `old`(처음 나오는 것)를 `new` 로
        let mut staged = live.to_string();
        let mut all: Vec<(Vec<(Range<usize>, String)>, bool)> = Vec::new();
        for (old, new, pick) in steps {
            let at = staged.find(old).unwrap_or_else(|| panic!("{old} 없음: {staged}"));
            let ed = vec![e(at, at + old.len(), new)];
            staged = apply_edits(&staged, &ed).unwrap();
            all.push((ed, *pick));
        }
        let list: Vec<(&Edits, bool)> = all.iter().map(|(ed, p)| (&ed[..], *p)).collect();
        merge_picked(live, &list)
    }

    #[test]
    fn all_picked_equals_the_staged_text() {
        let (t, d) = run("가 나 다 라", &[("나", "NA", true), ("라", "RA!", true), ("가", "", true)]);
        assert_eq!(t, " NA 다 RA!");
        assert_eq!(d, [true, true, true]);
    }

    #[test]
    fn skipping_one_keeps_the_others_in_place() {
        // 가운데를 거르면 뒤 제안의 자리가 밀리지 않은 글에 맞춰진다
        let (t, d) = run("one two three four", &[("one", "1111111", true), ("two", "2", false), ("three", "33", true), ("four", "", true)]);
        assert_eq!(t, "1111111 two 33 ");
        assert_eq!(d, [true, false, true, true]);
        let (t, _) = run("one two three four", &[("one", "1111111", false), ("two", "2", true), ("three", "33", false), ("four", "4", true)]);
        assert_eq!(t, "one 2 three 4");
        let (t, d) = run("한글 문장 하나", &[("한글", "", false), ("문장", "글", true), ("하나", "둘", false)]);
        assert_eq!(t, "한글 글 하나");
        assert_eq!(d, [false, true, false]);
    }

    #[test]
    fn a_change_on_top_of_a_skipped_one_is_not_applied() {
        // 둘째는 첫째가 넣은 글을 다시 고친다 → 첫째를 거르면 둘째도 못 넣는다. 셋째는 다른 자리라 들어간다
        let (t, d) = run("alpha beta gamma", &[("beta", "BETA-X", false), ("TA-X", "ta", true), ("gamma", "G", true)]);
        assert_eq!(t, "alpha beta G");
        assert_eq!(d, [false, false, true]);
        // 첫째를 고르면 모두 들어간다
        let (t, d) = run("alpha beta gamma", &[("beta", "BETA-X", true), ("TA-X", "ta", true), ("gamma", "G", true)]);
        assert_eq!(t, "alpha BEta G");
        assert_eq!(d, [true, true, true]);
    }

    #[test]
    fn inserts_and_deletes_around_a_skipped_change() {
        let live = "abcdef";
        // 1) c 앞에 XX 넣기(거름) 2) 맨 앞에 > 넣기 3) 맨 끝에 < 넣기 4) e 지우기
        let p1 = vec![e(2, 2, "XX")]; // abXXcdef
        let p2 = vec![e(0, 0, ">")]; // >abXXcdef
        let p3 = vec![e(9, 9, "<")]; // >abXXcdef<
        let p4 = vec![e(7, 8, "")]; // >abXXcdf<
        let (t, d) = merge_picked(live, &[(&p1[..], false), (&p2[..], true), (&p3[..], true), (&p4[..], true)]);
        assert_eq!(t, ">abcdf<");
        assert_eq!(d, [false, true, true, true]);
        // 여러 편집을 가진 제안 하나(동시에 두 군데)
        let multi = vec![e(0, 1, "A"), e(5, 6, "F")];
        let (t, d) = merge_picked(live, &[(&p1[..], false), (&[e(1, 2, "B"), e(7, 8, "F")][..], true)]);
        assert_eq!((t.as_str(), d), ("aBcdeF", vec![false, true]));
        assert_eq!(apply_edits(live, &multi).unwrap(), "AbcdeF");
        assert!(apply_edits(live, &[e(0, 3, ""), e(2, 4, "")]).is_none(), "겹치면 안 된다");
    }

    #[test]
    fn staging_overlays_and_restarts_when_the_user_edits() {
        let doc = |text: &str| Doc { id: 7, title: "a.md".into(), path: None, text: text.into(), selection: 0..0, active: true, dirty: false, disk: Default::default(), view: Default::default(), live_preview: false };
        let req = |base: &str, ed: (Range<usize>, String)| WriteRequest { tool: "replace_all".into(), doc: 7, title: "a.md".into(), base: base.into(), edits: vec![ed], summary: String::new(), preview: String::new() };
        let mut s = Staged::default();
        s.stage(req("고래 한 마리", e(0, 6, "상어"))).unwrap();
        let mut docs = vec![doc("고래 한 마리")];
        s.overlay(&mut docs);
        assert_eq!(docs[0].text, "상어 한 마리");
        s.stage(req("상어 한 마리", e(7, 10, "두"))).unwrap();
        assert_eq!(s.items.len(), 2);
        // 사용자가 문서를 고쳤다 → 실제 글이 보이고, 그 글 기준의 새 제안이 오면 앞 것은 버린다
        let mut docs = vec![doc("고래 세 마리")];
        s.overlay(&mut docs);
        assert_eq!(docs[0].text, "고래 세 마리");
        s.stage(req("고래 세 마리", e(0, 6, "문어"))).unwrap();
        assert_eq!(s.items.len(), 1);
        assert!(s.stage(req("abc", e(2, 9, "x"))).is_err());
        assert_eq!(s.take().len(), 1);
        assert!(s.take().is_empty());
    }
}
