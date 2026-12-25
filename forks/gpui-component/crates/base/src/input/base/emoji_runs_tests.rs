// lumiStudio: 새 파일 (2026-11-19) — 이모지 표현 자소(VS16·ZWJ·키캡)를 이모지 글꼴 조각으로(editor/display_map/emoji_runs.rs) 시험
//!
//! 시험 글자 체계(`NoopTextSystem`)는 글꼴을 가리지 않아(모든 글꼴 = 같은 번호) 이모지 글꼴로 나갔는지 알 수 없다. 그래서 그것을 감싸
//! 이모지 글꼴([`EMOJI_FONT_FAMILY`])에만 다른 글꼴 번호와 「자소 하나 = 글자 크기 1.5배」 폭을 주는 글자 체계로 그린다. 다른 글꼴은
//! 그대로(좁은 글자 0.6배, 보조 평면 글자 1.2배) — 공백 한 칸 `cell` = 0.6배, 이모지 = 2.5칸.
use super::*;
use crate::input::display_map::EMOJI_FONT_FAMILY;
use crate::input::TabSize;
use gpui::{
    DevicePixels, FontId, FontMetrics, FontRun, GlyphId, NoopTextSystem, PlatformTextSystem, RenderGlyphParams,
    ShapedGlyph, ShapedRun, Size, TestAppContext, TextRenderingMode, VisualTestContext,
};
use std::borrow::Cow;
use std::sync::Arc;

const EMOJI_ID: FontId = FontId(9);
const EMOJI_EM: f32 = 1.5;

struct EmojiTextSystem(NoopTextSystem);

impl PlatformTextSystem for EmojiTextSystem {
    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> anyhow::Result<()> {
        self.0.add_fonts(fonts)
    }
    fn all_font_names(&self) -> Vec<String> {
        self.0.all_font_names()
    }
    fn font_id(&self, descriptor: &gpui::Font) -> anyhow::Result<FontId> {
        if descriptor.family.as_ref() == EMOJI_FONT_FAMILY { Ok(EMOJI_ID) } else { self.0.font_id(descriptor) }
    }
    fn font_metrics(&self, font_id: FontId) -> FontMetrics {
        self.0.font_metrics(font_id)
    }
    fn typographic_bounds(&self, font_id: FontId, glyph_id: GlyphId) -> anyhow::Result<Bounds<f32>> {
        self.0.typographic_bounds(font_id, glyph_id)
    }
    fn advance(&self, font_id: FontId, glyph_id: GlyphId) -> anyhow::Result<Size<f32>> {
        self.0.advance(font_id, glyph_id)
    }
    fn glyph_for_char(&self, font_id: FontId, ch: char) -> Option<GlyphId> {
        self.0.glyph_for_char(font_id, ch)
    }
    fn glyph_raster_bounds(&self, params: &RenderGlyphParams) -> anyhow::Result<Bounds<DevicePixels>> {
        self.0.glyph_raster_bounds(params)
    }
    fn rasterize_glyph(
        &self,
        params: &RenderGlyphParams,
        raster_bounds: Bounds<DevicePixels>,
    ) -> anyhow::Result<(Size<DevicePixels>, Vec<u8>)> {
        self.0.rasterize_glyph(params, raster_bounds)
    }
    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> gpui::LineLayout {
        let mut layout = self.0.layout_line(text, font_size, runs);
        if !runs.is_empty() && runs.iter().all(|r| r.font_id == EMOJI_ID) {
            // 컬러 이모지 글꼴: 자소 하나가 글리프 하나(ZWJ 연쇄·키캡도 한 덩어리)
            let mut x = px(0.);
            let glyphs = text
                .grapheme_indices(true)
                .map(|(index, _)| {
                    let g = ShapedGlyph { id: GlyphId(1), position: point(x, px(0.)), index, is_emoji: true };
                    x += font_size * EMOJI_EM;
                    g
                })
                .collect();
            layout.width = x;
            layout.runs = vec![ShapedRun { font_id: EMOJI_ID, glyphs }];
        }
        layout
    }
    fn recommended_rendering_mode(&self, font_id: FontId, font_size: Pixels) -> TextRenderingMode {
        self.0.recommended_rendering_mode(font_id, font_size)
    }
}

type Input = Entity<InputBaseState<EditorMode>>;

fn editor(text: &str, wrap: bool) -> (Input, VisualTestContext) {
    let mut cx = TestAppContext::build_with_text_system(
        gpui::TestDispatcher::new(0),
        None,
        Arc::new(EmojiTextSystem(NoopTextSystem::new())),
    );
    cx.update(crate::init);
    let view = InputView::<EditorMode>::build_editor(&mut cx, move |s| {
        s.line_number(true).soft_wrap(wrap).tab_size(TabSize { tab_size: 4, hard_tabs: true })
    });
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), &mut cx);
    let input = view.input.clone();
    let text = text.to_string();
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value(text, window, cx);
            state.focus(window, cx);
        });
    });
    cx.run_until_parked();
    (input, cx)
}

fn bounds_of(cx: &mut VisualTestContext, input: &Input, offset: usize) -> Bounds<Pixels> {
    input.read_with(cx, |s, _| s.range_to_bounds(&(offset..offset)).expect("보이는 자리"))
}

fn x_of(cx: &mut VisualTestContext, input: &Input, offset: usize) -> f32 {
    let left = input.read_with(cx, |s, _| s.text_geometry().expect("그린 뒤").text_left);
    f32::from(bounds_of(cx, input, offset).left() - left)
}

fn cell(cx: &mut VisualTestContext, input: &Input) -> f32 {
    f32::from(input.read_with(cx, |s, _| s.text_geometry().expect("그린 뒤").cell_width))
}

fn caret_to(cx: &mut VisualTestContext, input: &Input, offset: usize) {
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_selected_range(offset..offset, cx)));
    cx.run_until_parked();
}

fn starts(text: &str) -> Vec<usize> {
    std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.6
}

/// 보이는 줄 `ix` 의 행마다 조각 (행 안 범위, 글꼴). 평범한 길(조각 없음)이면 행마다 빈 목록.
fn fragments(cx: &mut VisualTestContext, input: &Input, ix: usize) -> Vec<Vec<(Range<usize>, Option<FontId>)>> {
    input.read_with(cx, |s, _| {
        s.last_layout.as_ref().expect("그린 뒤").lines[ix].wrapped_lines.iter().map(|l| l.fragments_for_test()).collect()
    })
}

const HEART: &str = "\u{2764}\u{FE0F}";
const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
const KEYCAP: &str = "1\u{FE0F}\u{20E3}";

/// VS16·ZWJ·키캡 자소는 이모지 글꼴로 따로 잡은 조각 — 폭(그 뒤 글자 x)·글꼴이 그린 것과 같고, 코드포인트 하나짜리 이모지·글자 표현
/// `❤`·이모지 없는 줄은 예전 길 그대로.
#[test]
fn emoji_graphemes_are_shaped_alone_with_the_emoji_font() {
    let text = format!(
        "a{HEART}b\n\u{AC00}{FAMILY}\u{B098}\n{KEYCAP}x \u{1F600}y \u{2764}z\nplain \u{1F600} text\nend"
    );
    let (input, mut cx) = editor(&text, false);
    caret_to(&mut cx, &input, text.len());
    let s = starts(&text);
    let c = cell(&mut cx, &input);
    assert!(c > 0.);
    let emoji = c / 0.6 * EMOJI_EM;
    // 줄 0: a(1칸) ❤️(이모지 하나) b
    assert!(near(x_of(&mut cx, &input, s[0] + 1), c));
    let b = s[0] + 1 + HEART.len();
    assert!(near(x_of(&mut cx, &input, b) - x_of(&mut cx, &input, s[0] + 1), emoji), "❤️ 폭 {}", x_of(&mut cx, &input, b));
    let f = fragments(&mut cx, &input, 0);
    assert!(f[0].contains(&(1..1 + HEART.len(), Some(EMOJI_ID))), "❤️ 조각: {f:?}");
    assert!(f[0].iter().filter(|(_, font)| *font == Some(EMOJI_ID)).count() == 1, "이모지 조각은 하나: {f:?}");
    // 줄 1: 한글 사이 ZWJ 가족도 한 덩어리
    let fam = s[1] + "\u{AC00}".len();
    assert!(near(x_of(&mut cx, &input, fam + FAMILY.len()) - x_of(&mut cx, &input, fam), emoji), "가족 폭");
    assert!(fragments(&mut cx, &input, 1)[0].contains(&(3..3 + FAMILY.len(), Some(EMOJI_ID))));
    // 줄 2: 키캡은 이모지, 😀 와 글자 표현 ❤ 는 본문 글꼴 조각 안
    assert!(near(x_of(&mut cx, &input, s[2] + KEYCAP.len()), emoji), "키캡 폭");
    let f = fragments(&mut cx, &input, 2);
    assert_eq!(f[0].iter().filter(|(_, font)| *font == Some(EMOJI_ID)).count(), 1, "키캡만 이모지 글꼴: {f:?}");
    // 줄 3: 이모지 표현 표식이 없는 줄은 예전 길(조각 배치 아님)
    assert!(fragments(&mut cx, &input, 3).iter().all(|row| row.is_empty()), "평범한 줄");
}

/// 캐럿은 이모지 자소를 한 번에 건너고, 누르기는 이모지 가운데 기준, 선택 폭 = 그린 폭.
#[test]
fn caret_and_clicks_treat_an_emoji_as_one_cell() {
    let text = format!("first\nx{FAMILY}y\nlast");
    let (input, mut cx) = editor(&text, false);
    let s = starts(&text);
    let c = cell(&mut cx, &input);
    let emoji = c / 0.6 * EMOJI_EM;
    caret_to(&mut cx, &input, s[1] + 1);
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    assert_eq!(input.read_with(&cx, |s, _| s.cursor()), s[1] + 1 + FAMILY.len(), "자소 하나를 건넌다");
    cx.simulate_keystrokes("left");
    cx.run_until_parked();
    assert_eq!(input.read_with(&cx, |s, _| s.cursor()), s[1] + 1);
    let click = |cx: &mut VisualTestContext, dx: f32| {
        let b = bounds_of(cx, &input, s[1]);
        let at = point(b.left() + px(dx), b.center().y);
        cx.simulate_mouse_move(at, None, gpui::Modifiers::none());
        cx.simulate_mouse_down(at, gpui::MouseButton::Left, gpui::Modifiers::none());
        cx.simulate_mouse_up(at, gpui::MouseButton::Left, gpui::Modifiers::none());
        cx.run_until_parked();
    };
    click(&mut cx, c + emoji * 0.3);
    assert_eq!(input.read_with(&cx, |s, _| s.cursor()), s[1] + 1, "이모지 앞쪽");
    click(&mut cx, c + emoji * 0.7);
    assert_eq!(input.read_with(&cx, |s, _| s.cursor()), s[1] + 1 + FAMILY.len(), "이모지 뒤쪽");
    cx.update(|_, cx| input.update(cx, |st, cx| st.set_selected_range(s[1] + 1..s[1] + 1 + FAMILY.len(), cx)));
    cx.run_until_parked();
    let (a, b) = input.read_with(&cx, |st, _| st.text_geometry().unwrap()).selection_x.expect("선택");
    assert!(near(f32::from(b - a), emoji), "선택 폭 {:?}", b - a);
    // 지우기도 자소 하나(조각난 ZWJ 를 남기지 않는다)
    caret_to(&mut cx, &input, s[1] + 1 + FAMILY.len());
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    assert_eq!(input.read_with(&cx, |s, _| s.text.to_string()), "first\nxy\nlast");
}

/// 탭 위치·감춘 표기와 섞여도 같은 폭: `❤️\tX` 의 X 는 탭 위치(4칸), 감춘 `**` 사이 이모지도 이모지 글꼴.
#[test]
fn emoji_mix_with_tabs_and_concealed_ranges() {
    let text = format!("{HEART}\tX\n**{HEART}**Y\nend");
    let (input, mut cx) = editor(&text, false);
    let s = starts(&text);
    caret_to(&mut cx, &input, text.len());
    let c = cell(&mut cx, &input);
    let emoji = c / 0.6 * EMOJI_EM;
    assert!(emoji < c * 4.);
    assert!(near(x_of(&mut cx, &input, HEART.len() + 1), c * 4.), "탭 뒤 X: {}", x_of(&mut cx, &input, HEART.len() + 1));
    cx.update(|_, cx| input.update(cx, |st, cx| st.set_concealed_ranges(vec![s[1]..s[1] + 2, s[1] + 2 + HEART.len()..s[1] + 4 + HEART.len()], cx)));
    cx.run_until_parked();
    let y = s[1] + 4 + HEART.len();
    assert!(near(x_of(&mut cx, &input, y), emoji), "감춘 줄 Y: {}", x_of(&mut cx, &input, y));
    assert!(fragments(&mut cx, &input, 1)[0].contains(&(2..2 + HEART.len(), Some(EMOJI_ID))));
}

/// 줄 바꿈: 이모지가 많은 줄도 어느 자리도 폭을 넘지 않고(끊기가 그리기와 같은 폭), 이모지는 행 경계에서 갈라지지 않는다.
#[test]
fn soft_wrap_uses_the_emoji_width() {
    let long = format!("\u{AC00}\u{C871} {FAMILY} {HEART} ").repeat(40);
    let text = format!("{long}\nend");
    let (input, mut cx) = editor(&text, true);
    caret_to(&mut cx, &input, text.len());
    let g = input.read_with(&cx, |st, _| st.text_geometry().unwrap());
    let right = f32::from(g.viewport.right() - g.text_left);
    let rows = fragments(&mut cx, &input, 0);
    assert!(rows.len() > 1, "접힌다");
    for (start, grapheme) in long.grapheme_indices(true) {
        let end = start + grapheme.len();
        let x = x_of(&mut cx, &input, start);
        assert!(x <= right + 0.6, "바이트 {start} x {x} > 폭 {right}");
        // 이모지 끝도 같은 행에서 폭 안(행 끝에 걸친 이모지 없음)
        if grapheme == FAMILY || grapheme == HEART {
            let (a, b) = (bounds_of(&mut cx, &input, start), bounds_of(&mut cx, &input, end));
            if a.top() == b.top() {
                assert!(f32::from(b.left() - g.text_left) <= right + 0.6, "이모지 끝 바이트 {end}");
            }
        }
    }
    // 행마다 이모지 조각은 이모지 글꼴(조각 범위가 이모지 하나씩)
    let emoji_fragments: usize = rows.iter().map(|r| r.iter().filter(|(_, f)| *f == Some(EMOJI_ID)).count()).sum();
    assert_eq!(emoji_fragments, 80, "가족·하트 40개씩");
}
