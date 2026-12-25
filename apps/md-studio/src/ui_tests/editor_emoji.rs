//! (2026-11-19, docs/99 「편집기 이모지」) 원문 편집기의 이모지: 본문 글꼴(D2Coding)로는 흑백·조각이 되던 VS16(`❤️`)·ZWJ(`👨‍👩‍👧`)·
//! 키캡(`1️⃣`) 자소를 포크가 이모지 글꼴로 따로 모양 잡아 그린다(포크 `emoji_runs.rs`). 미리보기(`md_studio_preview::emoji`)와 같은
//! 판정인지, 이모지 글꼴로 나간 폭으로 캐럿·누르기·줄 바꿈이 그리기와 맞는지 본다.
//!
//! 시험 글자 체계(`NoopTextSystem`)는 글꼴을 가리지 않아(모든 글꼴 = 같은 번호·같은 폭) 이모지 글꼴로 나갔는지 보이지 않는다. 그래서 그것을
//! 감싸 이모지 글꼴에만 「글자 크기 1.5배 한 덩어리」 폭을 주는 글자 체계로 앱을 띄운다(본문 글꼴은 그대로 — 좁은 글자 0.6배).

use super::*;
use gpui::{
    Bounds, DevicePixels, FontId, FontMetrics, FontRun, GlyphId, NoopTextSystem, Pixels, PlatformTextSystem,
    RenderGlyphParams, ShapedGlyph, ShapedRun, Size, TextRenderingMode,
};
use gpui_kit::component::input::{EMOJI_FONT_FAMILY, needs_emoji_font};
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
            // 편집기는 이모지 자소를 하나씩 따로 모양 잡는다 — 글 전체가 글리프 하나
            let glyph = ShapedGlyph { id: GlyphId(1), position: gpui::point(gpui::px(0.), gpui::px(0.)), index: 0, is_emoji: true };
            layout.width = font_size * EMOJI_EM;
            layout.runs = vec![ShapedRun { font_id: EMOJI_ID, glyphs: vec![glyph] }];
        }
        layout
    }
    fn recommended_rendering_mode(&self, font_id: FontId, font_size: Pixels) -> TextRenderingMode {
        self.0.recommended_rendering_mode(font_id, font_size)
    }
}

/// 이모지 글꼴을 가려 재는 글자 체계로 띄운 시험 문맥.
fn emoji_cx() -> TestAppContext {
    TestAppContext::build_with_text_system(gpui::TestDispatcher::new(0), None, Arc::new(EmojiTextSystem(NoopTextSystem::new())))
}

const HEART: &str = "\u{2764}\u{FE0F}";
const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
const KEYCAP: &str = "1\u{FE0F}\u{20E3}";

fn x_at(cx: &mut TestAppContext, o: usize) -> f32 {
    let e = editor(cx);
    cx.read(|cx| e.read(cx).range_to_bounds(&(o..o))).map(|b| f32::from(b.origin.x)).expect("글자 자리")
}

fn y_at(cx: &mut TestAppContext, o: usize) -> f32 {
    let e = editor(cx);
    cx.read(|cx| e.read(cx).range_to_bounds(&(o..o))).map(|b| f32::from(b.origin.y)).expect("글자 자리")
}

fn cursor(cx: &mut TestAppContext) -> usize {
    let e = editor(cx);
    cx.read(|cx| e.read(cx).cursor())
}

/// 편집기 판정이 미리보기 판정과 같다(같은 이모지를 두 곳이 같이 다룬다).
#[test]
fn editor_emoji_rule_matches_the_preview() {
    let samples = [
        HEART, "\u{26A0}\u{FE0F}", "\u{A9}\u{FE0F}", "\u{2764}", "\u{2764}\u{FE0E}", FAMILY, "\u{1F469}\u{1F3FD}\u{200D}\u{1F4BB}",
        "\u{1F3F3}\u{FE0F}\u{200D}\u{1F308}", KEYCAP, "#\u{20E3}", "1\u{FE0F}", "\u{1F600}", "\u{1F44D}\u{1F3FD}", "\u{1F1F0}\u{1F1F7}",
        "a\u{200D}", "\u{0915}\u{094D}\u{200D}", "\u{AC00}\u{FE0F}", "", "\u{AC00}", "\u{1F680}",
    ];
    for g in samples {
        assert_eq!(needs_emoji_font(g), md_studio_preview::emoji::needs_emoji_font(g), "{g:?}");
    }
    for name in ["warning", "heart", "rocket", "smile", "thumbsup", "family"] {
        if let Some(e) = md_studio_preview::emoji::lookup(name) {
            assert_eq!(needs_emoji_font(e), md_studio_preview::emoji::needs_emoji_font(e), ":{name}:");
        }
    }
}

/// VS16·ZWJ·키캡 이모지는 이모지 글꼴 폭(한 덩어리)으로 놓이고 뒤 글자 x 가 그 폭만큼, 캐럿은 자소 하나를 한 번에 건너며 누르기는
/// 이모지 가운데 기준. 😀·글자 표현 `❤` 는 본문 글꼴 그대로. 실시간 미리보기(감춘 표기)를 켜도 같다.
#[test]
fn editor_emoji_lay_out_with_the_emoji_font_width() {
    let mut cx = emoji_cx();
    let cx = &mut cx;
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let lines = [
        format!("a{HEART}b"),
        format!("\u{AC00}{FAMILY}\u{B098}"),
        format!("{KEYCAP}x"),
        "a\u{1F600}b \u{2764}c".to_string(),
        format!("**{HEART}**Y"),
        "end".to_string(),
    ];
    let src = lines.join("\n");
    set_text(cx, &h, &src, src.len()..src.len());
    frame(cx, &h);
    let mut starts = Vec::new();
    let mut at = 0;
    for l in &lines {
        starts.push(at);
        at += l.len() + 1;
    }
    let cell = x_at(cx, starts[5] + 1) - x_at(cx, starts[5]);
    assert!(cell > 1.0, "칸 폭 {cell}");
    let emoji = cell / 0.6 * EMOJI_EM;
    // 줄 0: ❤️ 뒤 b
    let w = x_at(cx, starts[0] + 1 + HEART.len()) - x_at(cx, starts[0] + 1);
    assert!((w - emoji).abs() < 0.6, "❤️ 폭 {w} · 기대 {emoji}");
    // 줄 1: 한글 사이 가족
    let fam = starts[1] + "\u{AC00}".len();
    let w = x_at(cx, fam + FAMILY.len()) - x_at(cx, fam);
    assert!((w - emoji).abs() < 0.6, "가족 폭 {w}");
    // 줄 2: 키캡
    let w = x_at(cx, starts[2] + KEYCAP.len()) - x_at(cx, starts[2]);
    assert!((w - emoji).abs() < 0.6, "키캡 폭 {w}");
    // 줄 3: 😀(보조 평면 글자 = 2칸)·❤(1칸)는 본문 글꼴 그대로
    let w = x_at(cx, starts[3] + 5) - x_at(cx, starts[3] + 1);
    assert!((w - cell * 2.).abs() < 0.6, "\u{1F600} 폭 {w}");
    let w = x_at(cx, starts[3] + 10) - x_at(cx, starts[3] + 7);
    assert!((w - cell).abs() < 0.6, "글자 표현 \u{2764} 폭 {w}");
    // 캐럿: 가족 앞에서 오른쪽 한 번 = 가족 뒤, 왼쪽 한 번 = 가족 앞
    focus_editor(cx, &h);
    let e = editor(cx);
    cx.update_window(h.window, |_, _, cx| e.update(cx, |s, cx| s.set_selected_range(fam..fam, cx))).unwrap();
    frame(cx, &h);
    cx.simulate_keystrokes(h.window, "right");
    frame(cx, &h);
    assert_eq!(cursor(cx), fam + FAMILY.len(), "오른쪽: 자소 하나");
    cx.simulate_keystrokes(h.window, "left");
    frame(cx, &h);
    assert_eq!(cursor(cx), fam, "왼쪽: 자소 하나");
    // 실시간 미리보기: `**` 를 감춰도 이모지는 이모지 글꼴 폭, Y 는 그 뒤
    cx.update_window(h.window, |_, _, cx| e.update(cx, |s, cx| s.set_selected_range(src.len()..src.len(), cx))).unwrap();
    run_command(cx, &h, "view.live_preview");
    wait_until(cx, "감추기", |cx| {
        let e = editor(cx);
        cx.read(|cx| e.read(cx).effective_concealed_ranges().iter().any(|r| r.start >= starts[4] && r.end <= starts[5]))
    });
    frame(cx, &h);
    let heart = starts[4] + 2;
    let w = x_at(cx, heart + HEART.len()) - x_at(cx, heart);
    assert!((w - emoji).abs() < 0.6, "감춘 줄 ❤️ 폭 {w}");
    assert!((x_at(cx, heart) - x_at(cx, starts[5])).abs() < 0.6, "감춘 `**` 뒤 ❤️ 는 줄 처음");
    run_command(cx, &h, "view.live_preview");
}

/// 줄 바꿈: 이모지가 많은 긴 줄도 어느 글자도 글 영역 폭을 넘지 않는다(끊기와 그리기가 같은 이모지 폭 — 다르면 이모지 폭만큼 넘친다).
#[test]
fn editor_emoji_soft_wrap_matches_painting() {
    let mut cx = emoji_cx();
    let cx = &mut cx;
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let unit = format!("\u{AC00}\u{C871} {FAMILY} {HEART} {KEYCAP} ");
    let line = unit.repeat(30);
    let src = format!("{line}\nend");
    set_text(cx, &h, &src, src.len()..src.len());
    frame(cx, &h);
    let e = editor(cx);
    let g = cx.read(|cx| e.read(cx).text_geometry()).expect("그린 뒤");
    let right = f32::from(g.viewport.right());
    let first_y = y_at(cx, 0);
    let mut rows = 1;
    let mut last_y = first_y;
    let mut at = 0;
    let cell = x_at(cx, src.len() - 2) - x_at(cx, src.len() - 3);
    let emoji = cell / 0.6 * EMOJI_EM;
    let mut checked = 0;
    while at < line.len() {
        // 접힌 행 안의 가족 이모지도 이모지 글꼴 폭
        if line[at..].starts_with(FAMILY) && (y_at(cx, at) - y_at(cx, at + FAMILY.len())).abs() < 1.0 {
            let w = x_at(cx, at + FAMILY.len()) - x_at(cx, at);
            assert!((w - emoji).abs() < 0.6, "바이트 {at} 가족 폭 {w} · 기대 {emoji}");
            checked += 1;
        }
        let next = line[at..].chars().next().map_or(line.len(), |c| at + c.len_utf8());
        // 이모지 자소의 첫 바이트만(자소 안 바이트는 캐럿이 서지 않는다)
        let x = x_at(cx, at);
        assert!(x <= right + 0.6, "바이트 {at} x {x} > 오른쪽 {right}");
        let y = y_at(cx, at);
        if y > last_y + 1.0 {
            rows += 1;
            last_y = y;
        }
        at = [FAMILY, HEART, KEYCAP].iter().find(|g| line[at..].starts_with(**g)).map_or(next, |g| at + g.len());
    }
    assert!(rows > 2, "접힌다: {rows}행");
    assert!(checked > 20, "잰 가족 {checked}개");
}
