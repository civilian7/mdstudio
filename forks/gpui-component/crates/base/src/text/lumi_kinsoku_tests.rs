// lumiStudio: 새 파일 (2026-12-09) — 줄바꿈 금칙처리·한글 어절 단위 시험(gpui `text_system/lumi_kinsoku.rs`). gpui-pre lib 시험은 이 포크에서
// 빌드되지 않아(글꼴 자산·`util_macros` 없음) 여기 둔다. 두 줄바꿈 길(`LineWrapper::wrap_line` — 편집기·표 행 높이,
// `shape_text` 의 `compute_wrap_boundaries` — 미리보기 글)을 모두 본다.
use std::sync::Arc;

use gpui::{IndentAdjustment, LineFragment, SharedString, TestApp, TextStyle, font, px};

use super::inline::{
    test_draw::in_prepaint,
    test_fonts::{BODY, WideMonoTextSystem},
    text_runs,
};

/// 금칙 시험 글: 한자는 글자마다 나눌 수 있어(한글은 어절 단위라 안 된다) 어느 폭에서든 금칙만으로 자리가 갈린다.
const TEXT: &str = "漢字漢(字漢字)漢字漢。漢字漢「字漢」字漢字、漢字漢，字漢？字漢字（漢字）漢 字漢“字漢”字.";

/// 줄 머리에 오면 안 되는 글자 / 줄 끝에 남으면 안 되는 글자(gpui 금칙 목록의 대표).
fn breaks_kinsoku(before: char, after: char) -> bool {
    ")）」』】》。、，.,?？!！”".contains(after) || "(（「『【《“".contains(before)
}

fn pair_at(text: &str, ix: usize) -> (char, char) {
    (text[..ix].chars().next_back().unwrap(), text[ix..].chars().next().unwrap())
}

/// 몸 글꼴 16px = 글자마다 8px. 3~12 글자 폭(반 글자 간격)마다 줄을 바꿔 본다.
fn widths() -> impl Iterator<Item = gpui::Pixels> {
    (6..=24).map(|half| px(4. * half as f32))
}

#[test]
fn line_wrapper_keeps_kinsoku() {
    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    in_prepaint(&mut app, |_, cx| {
        let mut wrapper = cx.text_system().line_wrapper(font(BODY), px(16.));
        for width in widths() {
            let boundaries: Vec<_> =
                wrapper.wrap_line(&[LineFragment::text(TEXT)], width, IndentAdjustment::NoIndent).collect();
            assert!(!boundaries.is_empty(), "폭 {width:?}");
            for b in boundaries {
                let (before, after) = pair_at(TEXT, b.ix);
                assert!(!breaks_kinsoku(before, after), "폭 {width:?}: {before:?} | {after:?} 에서 바뀜");
            }
        }
    });
}

#[test]
fn shaped_text_keeps_kinsoku() {
    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    in_prepaint(&mut app, |window, _| {
        let style = TextStyle { font_family: BODY.into(), font_size: px(16.).into(), ..Default::default() };
        let runs = text_runs(TEXT.len(), &style, &[]);
        for width in widths() {
            let lines = window
                .text_system()
                .shape_text(SharedString::from(TEXT), px(16.), &runs, Some(width), None)
                .unwrap();
            let line = &lines[0];
            assert!(!line.wrap_boundaries.is_empty(), "폭 {width:?}");
            for b in line.wrap_boundaries.iter() {
                let ix = line.unwrapped_layout.runs[b.run_ix].glyphs[b.glyph_ix].index;
                let (before, after) = pair_at(TEXT, ix);
                assert!(!breaks_kinsoku(before, after), "폭 {width:?}: {before:?} | {after:?} 에서 바뀜");
            }
        }
    });
}

/// 금칙 때문에 줄바꿈 자리가 하나도 없으면 예전처럼 글자 단위로 자른다(폭을 넘기지 않는다).
#[test]
fn kinsoku_only_text_still_wraps() {
    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    in_prepaint(&mut app, |_, cx| {
        let text = "。。。。。。。。。。";
        let mut wrapper = cx.text_system().line_wrapper(font(BODY), px(16.));
        let n = wrapper.wrap_line(&[LineFragment::text(text)], px(32.), IndentAdjustment::NoIndent).count();
        assert!(n >= 2, "줄이 바뀌지 않았다 ({n})");
    });
}

/// 한글은 어절(띄어쓰기) 단위로 나눈다 — 가장 긴 어절이 들어가는 폭이면 모든 줄바꿈이 띄어쓰기 뒤다
/// (`바꾼다(괄호도`·`영어word도`처럼 부호·영문이 붙은 것도 한 어절).
#[test]
fn hangul_wraps_by_eojeol() {
    let text = "우리 말은 어절 단위로 줄을 바꾼다(괄호도 붙는다). 영어word도 붙고 숫자 32비트도 그렇다.";
    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    in_prepaint(&mut app, move |window, cx| {
        let mut wrapper = cx.text_system().line_wrapper(font(BODY), px(16.));
        let style = TextStyle { font_family: BODY.into(), font_size: px(16.).into(), ..Default::default() };
        let runs = text_runs(text.len(), &style, &[]);
        for chars in 8..=16 {
            let width = px(8. * chars as f32);
            let a: Vec<usize> =
                wrapper.wrap_line(&[LineFragment::text(text)], width, IndentAdjustment::NoIndent).map(|b| b.ix).collect();
            let line = &window
                .text_system()
                .shape_text(SharedString::from(text), px(16.), &runs, Some(width), None)
                .unwrap()[0];
            let b: Vec<usize> = line
                .wrap_boundaries
                .iter()
                .map(|b| line.unwrapped_layout.runs[b.run_ix].glyphs[b.glyph_ix].index)
                .collect();
            for (path, ixs) in [("wrap_line", &a), ("shape_text", &b)] {
                assert!(!ixs.is_empty(), "{path} 폭 {chars}글자");
                for &ix in ixs {
                    let (before, after) = pair_at(text, ix);
                    assert_eq!(before, ' ', "{path} 폭 {chars}글자: {before:?} | {after:?} — 어절 안에서 바뀜");
                }
            }
        }
    });
}

/// 줄보다 긴 어절은 예전처럼 글자 단위로 자른다(넘치지 않는다).
#[test]
fn eojeol_longer_than_the_line_still_wraps() {
    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    in_prepaint(&mut app, |_, cx| {
        let mut wrapper = cx.text_system().line_wrapper(font(BODY), px(16.));
        let n = wrapper
            .wrap_line(&[LineFragment::text("가나다라마바사아자차카타")], px(32.), IndentAdjustment::NoIndent)
            .count();
        assert!(n >= 2, "줄이 바뀌지 않았다 ({n})");
    });
}
