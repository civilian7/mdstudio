//! 표 삽입(크기 고르기 격자, 원본 `SCPickTableSize`)과 창 없는 행·열 넣기. 표 편집 창(그리드)은 `table_grid`.
//!
//! - 고르기: 마우스를 올린 칸까지가 표 크기(행은 머리글 포함), 누르면 넣는다. 처음은 3 × 3, 화살표로도 고른다, Enter = 넣기.

use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth};
use md_studio_insert::table;

const PICK_ROWS: usize = 10;
const PICK_COLS: usize = 10;

struct Picker {
    rows: usize,
    cols: usize,
    focus: FocusHandle,
    submit: Option<dialog_kit::FormSubmit>,
}

pub(super) fn open_picker(window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| Picker { rows: 3, cols: 3, focus: cx.focus_handle(), submit: None });
    let weak = view.downgrade();
    let focus = view.read(cx).focus.clone();
    let form = dialog_kit::form_dialog("HelpInsertTable", || t!("ins.table.pick_title").into())
        .width(DialogWidth::Xs)
        .outside_closes(true)
        .initial_focus(focus)
        .on_submit(move |window, cx| {
            if let Some(v) = weak.upgrade() {
                let (r, c) = (v.read(cx).rows, v.read(cx).cols);
                insert_new(r, c, window, cx);
            }
            true
        });
    let submit = form.submitter();
    let s2 = submit.clone();
    view.update(cx, |v, _| v.submit = Some(s2));
    form.open(window, cx, move |d, _, cx| {
        d.child(
            v_flex().gap(dialog_kit::row_gap(cx)).child(view.clone()).child(
                dialog_kit::button_row(cx).ok(submit.button("md-tpick-ok", t!("common.ok"))).cancel(dialog_kit::cancel_button("md-tpick-cancel")),
            ),
        )
    });
}

/// 빈 표를 넣고 첫 칸에 캐럿을 둔다.
fn insert_new(rows: usize, cols: usize, window: &mut Window, cx: &mut App) {
    let md = table::empty_table_markdown(rows, cols);
    super::insert_block(&md, window, cx);
    // 넣은 표의 첫 칸(`| ` 뒤)으로
    if let Some((text, sel)) = super::text_and_sel(cx) {
        let start = text[..sel.start].rfind(&md).unwrap_or(sel.start.saturating_sub(md.len()));
        let at = start + 2;
        super::replace(at..at, String::new(), Some(0..0), window, cx);
    }
}

impl Render for Picker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let cell = px(18.);
        let (rows, cols) = (self.rows, self.cols);
        let mut grid = v_flex().gap(px(2.));
        for r in 1..=PICK_ROWS {
            let mut line = h_flex().gap(px(2.));
            for c in 1..=PICK_COLS {
                let on = r <= rows && c <= cols;
                line = line.child(
                    div()
                        .id(("md-tpick", r * 100 + c))
                        // 시험 선택자: 「따라하기」 시나리오가 사람처럼 칸을 누른다(docs/100)
                        .debug_selector(move || format!("md-tpick-{r}-{c}"))
                        .size(cell)
                        .border_1()
                        .rounded(px(2.))
                        .border_color(if on { theme.primary } else { theme.border })
                        .when(on, |d| d.bg(theme.primary.opacity(0.25)))
                        .on_hover(cx.listener(move |v, hovered: &bool, _, cx| {
                            if *hovered {
                                v.rows = r;
                                v.cols = c;
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(move |v, _: &ClickEvent, window, cx| {
                            v.rows = r;
                            v.cols = c;
                            if let Some(s) = v.submit.clone() {
                                window.defer(cx, move |window, cx| s.run(window, cx));
                            }
                        })),
                );
            }
            grid = grid.child(line);
        }
        v_flex()
            .id("md-tpick-root")
            .track_focus(&self.focus)
            .gap_2()
            .on_key_down(cx.listener(|v, ev: &KeyDownEvent, _, cx| {
                let (dr, dc): (isize, isize) = match ev.keystroke.key.as_str() {
                    "up" => (-1, 0),
                    "down" => (1, 0),
                    "left" => (0, -1),
                    "right" => (0, 1),
                    _ => return,
                };
                v.rows = (v.rows as isize + dr).clamp(1, PICK_ROWS as isize) as usize;
                v.cols = (v.cols as isize + dc).clamp(1, PICK_COLS as isize) as usize;
                cx.notify();
                cx.stop_propagation();
            }))
            .child(grid)
            .child(div().text_color(theme.muted_foreground).child(t!("ins.table.size", rows = rows, cols = cols)))
    }
}

/// 표 편집 창 없이 캐럿 칸 기준으로 행(아래)·열(오른쪽)을 넣는다(원본 문맥 도구 「행 넣기·열 넣기」, 6차 B).
/// 넣은 칸 첫 자리로 캐럿을 옮긴다. 표는 맞춘 꼴(`table.fit`과 같은 규칙)로 다시 쓴다 — 실행 취소 한 번.
pub(super) fn insert_at_caret(col: bool, window: &mut Window, cx: &mut App) {
    let Some(at) = super::table_at_caret(window, cx) else { return };
    let Some((text, sel)) = super::text_and_sel(cx) else { return };
    let (r, c) = at.cell_at(&text, sel.start);
    let mut t = at.table.clone();
    let (nr, nc) = if col {
        t.insert_col(c + 1);
        (r, c + 1)
    } else {
        t.insert_row(r + 1);
        (r + 1, c)
    };
    let md = t.to_markdown(true);
    // 새 칸의 원문 자리: 모델 행 → 줄(머리글 0, 구분 줄 1, 본문 r → r+1), 그 줄에서 nc 번째 칸의 `| ` 뒤
    let line = if nr == 0 { 0 } else { nr + 1 };
    let line_start: usize = md.split('\n').take(line).map(|l| l.len() + 1).sum();
    let row_text = md.split('\n').nth(line).unwrap_or("");
    let mut pipes = 0usize;
    let mut caret_in_row = row_text.len();
    for (i, b) in row_text.bytes().enumerate() {
        if b == b'|' {
            if pipes == nc {
                caret_in_row = (i + 2).min(row_text.len());
                break;
            }
            pipes += 1;
        }
    }
    let caret = line_start + caret_in_row;
    super::replace(at.range.clone(), md, Some(caret..caret), window, cx);
}

