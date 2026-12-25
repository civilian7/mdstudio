// lumiStudio: 새 파일 (2026-11-08) — Markdown 표를 원본 LumiMD 미리보기(sc-mdview)처럼 그리는 선택(MDStudio, docs/80 9절)
//!
//! 원본 미리보기는 브라우저 `table`(auto 레이아웃)이다: 표 폭은 **내용 폭**(창 폭으로 늘이지 않는다), 머리글은 **접지 않고**
//! (`th { white-space: nowrap }`), 칸은 가장 긴 낱말(min-content)까지만 줄고 그래도 넓으면 **가로로 굴린다**(잘라 내지 않는다),
//! 머리글 칸이 모두 비면 머리글 행을 **뺀다**(`dropEmptyTableHeads`). 포크 표 그리기는 기본이 칸 폭을 가득 채우고 열 바닥 폭이
//! 160~480px 규칙이라, [`TableLook`] 을 `TextViewStyle::with_table_look` 으로 준 표만 이 규칙을 따른다(기본값 = 예전 그대로).
//!
//! `node.rs` 의 자식 모듈이다(`#[path]`) — 열 폭 캐시(`TableColumnWidths`)를 같이 쓴다.

use gpui::{App, Window};

use super::{CELL_BORDER_PX, CELL_PAD_PX, Table, TableTextStyles};

/// 표를 그리는 규칙 선택. 기본값은 포크 예전 규칙 그대로다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableLook {
    /// 표 폭 = 내용 폭(칸이 넓어도 늘이지 않는다).
    pub content_width: bool,
    /// 머리글 칸은 한 줄(그 열은 머리글 폭 아래로 줄지 않는다).
    pub head_nowrap: bool,
    /// 열 바닥 폭 = 칸 안 가장 긴 낱말(그래도 넓으면 가로로 굴림). 끄면 예전 규칙.
    pub word_floor: bool,
    /// 머리글 칸이 모두 비면 머리글 행을 그리지 않는다.
    pub drop_empty_head: bool,
}

impl TableLook {
    /// 원본 sc-mdview 표와 같은 규칙(네 가지 모두).
    pub const ORIGINAL: Self = Self { content_width: true, head_nowrap: true, word_floor: true, drop_empty_head: true };

    /// 하나라도 켰나.
    pub fn any(&self) -> bool {
        self.content_width || self.head_nowrap || self.word_floor || self.drop_empty_head
    }
}

/// 열마다 바닥 폭 재료(칸 여백·경계를 더한 테두리 상자 폭, 기본 칸 여백 기준).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Floors {
    /// 머리글 칸 폭(한 줄).
    pub head: Vec<f32>,
    /// 칸 안 가장 긴 낱말 폭.
    pub word: Vec<f32>,
}

impl Floors {
    pub(super) fn new(col_count: usize) -> Self {
        Self { head: vec![0.; col_count], word: vec![0.; col_count] }
    }

    /// 칸 하나의 글 폭(`line_max` = 가장 긴 줄, `word` = 가장 긴 낱말)을 그 열에 더한다.
    pub(super) fn add(&mut self, row_ix: usize, ix: usize, col_count: usize, line_max: f32, word: f32) {
        let border = if ix + 1 < col_count { CELL_BORDER_PX } else { 0. };
        if let Some(w) = self.word.get_mut(ix) {
            *w = w.max(word + CELL_PAD_PX + border);
        }
        if row_ix == 0
            && let Some(h) = self.head.get_mut(ix)
        {
            *h = h.max(line_max + CELL_PAD_PX + border);
        }
    }
}

/// 한 줄에서 가장 긴 낱말(공백으로 나뉜 덩어리) 폭. 줄을 여러 조각으로 모양 잡으면 조각마다 [`Self::feed`] 한다.
#[derive(Default)]
pub(super) struct WordScan {
    start: f32,
    max: f32,
}

impl WordScan {
    /// 조각 `text`(모양 `layout`, 줄 안 시작 x `x0`)를 훑는다.
    pub(super) fn feed(&mut self, text: &str, layout: &gpui::LineLayout, x0: f32) {
        for (i, ch) in text.char_indices() {
            if ch.is_whitespace() {
                let x = x0 + f32::from(layout.x_for_index(i));
                self.max = self.max.max(x - self.start);
                self.start = x0 + f32::from(layout.x_for_index(i + ch.len_utf8()));
            }
        }
    }

    /// 줄 끝(`line_end`)에서 마친다.
    pub(super) fn finish(self, line_end: f32) -> f32 {
        self.max.max(line_end - self.start)
    }
}

/// 열 바닥 폭: 예전 규칙 값 `old` 를 선택에 따라 바꾼다(`w` = 열 내용 폭, 바닥은 그보다 클 수 없다).
pub(super) fn column_floor(look: &TableLook, old: f32, w: f32, head: f32, word: f32) -> f32 {
    let mut floor = if look.word_floor { word.min(w) } else { old };
    if look.head_nowrap {
        floor = floor.max(head.min(w));
    }
    floor
}

/// 머리글 행이 모두 빈 칸인가(글·그림·플러그인 내용이 없다).
pub(super) fn head_is_empty(table: &Table) -> bool {
    table.children.first().is_some_and(|row| {
        row.children.iter().all(|cell| {
            cell.children.text().trim().is_empty()
                && cell.children.children.iter().all(|node| node.custom.is_none() && node.image.is_none())
        })
    })
}

/// 이 표의 바닥 폭 재료(`measure_table_columns` 뒤 캐시에서). 플러그인 칸(그림·수식)은 통째로 한 낱말이라 그 폭을 다시 잰다.
pub(super) fn floors_of(
    table: &Table,
    col_count: usize,
    text_styles: &TableTextStyles,
    node_cx: &super::NodeContext,
    window: &mut Window,
    cx: &mut App,
) -> Floors {
    let cached = table.column_widths_cache.0.lock().ok().and_then(|c| c.clone());
    let Some(cached) = cached else { return Floors::new(col_count) };
    let mut floors = cached.floors.clone();
    if floors.word.len() != col_count {
        return Floors::new(col_count);
    }
    for &(row_ix, ix) in &cached.custom_cells {
        let cell = &table.children[row_ix].children[ix];
        let items = cell.children.inline_flow_items(None, &[], &[], node_cx, cx);
        let style = text_styles.row_refinement(row_ix).clone();
        let width = window.with_text_style(Some(style), |window| super::super::inline_flow::intrinsic_width(&items, window, cx));
        let w = f32::from(width);
        floors.add(row_ix, ix, col_count, w, w);
    }
    floors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_rules() {
        let old = 160.;
        // 예전 그대로
        assert_eq!(column_floor(&TableLook::default(), old, 400., 90., 50.), old);
        // 낱말 바닥: 가장 긴 낱말까지 줄어든다(내용 폭보다 크지 않다)
        let word = TableLook { word_floor: true, ..Default::default() };
        assert_eq!(column_floor(&word, old, 400., 90., 50.), 50.);
        assert_eq!(column_floor(&word, old, 30., 90., 50.), 30.);
        // 머리글 한 줄: 머리글 폭 아래로 줄지 않는다
        assert_eq!(column_floor(&TableLook::ORIGINAL, old, 400., 90., 50.), 90.);
        assert_eq!(column_floor(&TableLook { head_nowrap: true, ..Default::default() }, 10., 400., 90., 50.), 90.);
        assert!(TableLook::ORIGINAL.any() && !TableLook::default().any());
    }

    #[test]
    fn floors_add_padding_and_border() {
        let mut f = Floors::new(2);
        f.add(0, 0, 2, 40., 20.);
        f.add(1, 0, 2, 100., 30.);
        f.add(1, 1, 2, 10., 10.);
        // 머리글은 0행만, 낱말은 모든 행
        assert_eq!(f.head[0], 40. + CELL_PAD_PX + CELL_BORDER_PX);
        assert_eq!(f.word[0], 30. + CELL_PAD_PX + CELL_BORDER_PX);
        // 마지막 열은 경계가 없다
        assert_eq!(f.word[1], 10. + CELL_PAD_PX);
        assert_eq!(f.head[1], 0.);
    }

    use gpui::{
        Context, Hsla, IntoElement, Overflow, ParentElement as _, Render, Styled as _, StyleRefinement, TestAppContext,
        VisualTestContext, div, px,
    };

    use crate::text::{TextView, TextViewStyle};

    const HEAD: Hsla = Hsla { h: 0., s: 1., l: 0.5, a: 1. };

    struct Root {
        md: &'static str,
        width: f32,
        look: TableLook,
        scroll: bool,
    }

    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut table = StyleRefinement::default();
            if self.scroll {
                table.overflow.x = Some(Overflow::Scroll);
            }
            let style = TextViewStyle::default()
                .with_table(table)
                .with_table_head(StyleRefinement::default().bg(HEAD))
                .with_table_look(self.look);
            div().w(px(self.width)).child(TextView::markdown("look", self.md).style(style))
        }
    }

    /// (표 테두리 상자 폭, 머리글 음영 높이들) — 논리 px.
    fn draw(cx: &mut TestAppContext, md: &'static str, width: f32, look: TableLook, scroll: bool) -> (f32, Vec<f32>) {
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(move |_, _| Root { md, width, look, scroll });
        let cx: &mut VisualTestContext = cx;
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        let (quads, scale) = cx.update(|window, _| (window.rendered_quads(), window.scale_factor()));
        let frame = quads
            .iter()
            .filter(|q| q.border_widths.left.0 > 0. && q.border_widths.right.0 > 0. && q.border_widths.top.0 > 0. && q.border_widths.bottom.0 > 0.)
            .map(|q| q.bounds.size.width.0 / scale)
            .fold(0., f32::max);
        let heads = quads.iter().filter(|q| q.background == HEAD.into()).map(|q| q.bounds.size.height.0 / scale).collect();
        (frame, heads)
    }

    const SMALL: &str = "| A | B |\n|---|---|\n| 1 | 2 |";

    #[gpui::test]
    fn content_width_keeps_a_small_table_small(cx: &mut TestAppContext) {
        let (stock, _) = draw(cx, SMALL, 600., TableLook::default(), true);
        assert!(stock > 590., "예전: 칸을 가득 채운다 {stock}");
    }

    #[gpui::test]
    fn content_width_original(cx: &mut TestAppContext) {
        let (fit, _) = draw(cx, SMALL, 600., TableLook::ORIGINAL, true);
        assert!(fit > 20. && fit < 300., "원본: 내용 폭 {fit}");
    }

    const LONG_HEAD: &str = "| alpha beta gamma delta epsilon | b |\n|---|---|\n| x | y |";

    #[gpui::test]
    fn header_wraps_in_stock_layout(cx: &mut TestAppContext) {
        let (_, heads) = draw(cx, LONG_HEAD, 140., TableLook::default(), false);
        let (_, one) = draw_one_line(cx);
        assert!(heads[0] > one + 4., "예전: 좁으면 머리글이 접힌다 {heads:?} / 한 줄 {one}");
    }

    fn draw_one_line(cx: &mut TestAppContext) -> (f32, f32) {
        let (w, heads) = draw(cx, SMALL, 600., TableLook::default(), true);
        (w, heads[0])
    }

    #[gpui::test]
    fn header_stays_on_one_line_and_scrolls(cx: &mut TestAppContext) {
        let (frame, heads) = draw(cx, LONG_HEAD, 140., TableLook::ORIGINAL, true);
        let (_, one) = draw_one_line(cx);
        assert!((heads[0] - one).abs() < 1., "머리글 한 줄 {heads:?} / {one}");
        // 넓은 표는 칸 폭에서 멈추고(잘라 내지 않고) 가로로 굴린다
        assert!(frame <= 141., "표 상자는 칸 폭 {frame}");
    }

    #[gpui::test]
    fn empty_header_row_is_dropped(cx: &mut TestAppContext) {
        const EMPTY_HEAD: &str = "|   |   |\n|---|---|\n| 1 | 2 |";
        let (_, stock) = draw(cx, EMPTY_HEAD, 400., TableLook::default(), true);
        assert_eq!(stock.len(), 1, "예전: 빈 머리글 행도 그린다");
        let (_, dropped) = draw(cx, EMPTY_HEAD, 400., TableLook::ORIGINAL, true);
        assert!(dropped.is_empty(), "원본: 빈 머리글 행은 뺀다");
        // 머리글만 있는 표는 그대로 둔다
        let (_, only) = draw(cx, "|   |   |\n|---|---|", 400., TableLook::ORIGINAL, true);
        assert_eq!(only.len(), 1);
    }

    /// 칸 여백 4px 8px·머리글 굵게(MDStudio 미리보기 표)로 그린 표의 행 높이들(아래 경계가 있는 행 = 마지막 행 빼고) — 논리 px.
    fn row_heights(cx: &mut TestAppContext, md: &'static str, width: f32) -> Vec<f32> {
        struct Look {
            md: &'static str,
            width: f32,
        }
        impl Render for Look {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let mut table = StyleRefinement::default();
                table.overflow.x = Some(Overflow::Scroll);
                let style = TextViewStyle::default()
                    .with_table(table)
                    .with_table_head(StyleRefinement::default().bg(HEAD).font_weight(gpui::FontWeight::BOLD))
                    .with_table_cell(StyleRefinement::default().px(px(8.)).py(px(4.)))
                    .with_table_look(TableLook::ORIGINAL);
                div().w(px(self.width)).child(TextView::markdown("rows", self.md).style(style))
            }
        }
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(move |_, _| Look { md, width });
        let cx: &mut VisualTestContext = cx;
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        let (quads, scale) = cx.update(|window, _| (window.rendered_quads(), window.scale_factor()));
        quads
            .iter()
            .filter(|q| {
                let b = &q.border_widths;
                b.bottom.0 > 0. && b.top.0 == 0. && b.left.0 == 0. && b.right.0 == 0.
            })
            .map(|q| q.bounds.size.height.0 / scale)
            .collect()
    }

    /// 2026-11-19: 오른쪽이 텅 비었는데 칸 글이 접히던 것 — 잴 때는 줄 앞뒤 공백을 잘라 내고(`trim`) 그릴 때는 그 공백까지
    /// 그려서, 공백 하나만큼 칸이 모자랐다(`<br>` 앞뒤 공백, `&nbsp;`, 지운 HTML 주석 앞 공백). 넓은 칸(1200px)에서 모든 행이 한 줄이어야 한다.
    #[gpui::test]
    fn cells_do_not_wrap_when_the_table_has_room(cx: &mut TestAppContext) {
        let tallest = |rows: Vec<f32>| rows.into_iter().fold(0., f32::max);
        let one = tallest(row_heights(cx, "| h | h |
|---|---|
| a | b |
| c | d |", 1200.));
        let two = tallest(row_heights(cx, "| h | h |
|---|---|
| a<br>b | b |
| c | d |", 1200.));
        assert!(two > one + 4., "두 줄 기준 {two} / 한 줄 {one}");
        for md in [
            "| h | h |
|---|---|
| first line here <br> second line here |  |
| c | d |",
            "| h | h |
|---|---|
| tail space&nbsp; |  |
| c | d |",
            "| h | h |
|---|---|
| &nbsp;lead space |  |
| c | d |",
            "| h | h |
|---|---|
| **bold line** <br> *italic line* |  |
| c | d |",
            "| h | h |
|---|---|
| before comment <!-- memo --> |  |
| c | d |",
            "| h | h |
|---|---|
| `code` and text <br> next line |  |
| c | d |",
            "| h | h |
|---|---|
| plain words in one line |  |
| c | d |",
        ] {
            // <br> 칸은 두 줄이 맞다 — 그보다 높으면 접힌 것
            let want = if md.contains("<br>") { two } else { one };
            let got = tallest(row_heights(cx, md, 1200.));
            assert!(got <= want + 0.5, "칸이 접혔다: {md:?} 행 높이 {got} / 기대 {want}");
        }
    }
}
