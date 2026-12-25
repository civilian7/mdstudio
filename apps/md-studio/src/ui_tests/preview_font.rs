//! 미리보기 본문은 소스 편집기 글꼴·크기를 따른다(원본 `setTypography`, 사용자 결정 2026-11-09, docs/80 D9).
//!
//! 시험 플랫폼의 글꼴은 가짜(모든 글자 폭이 같다)라 글꼴 **종류**는 여기서 가릴 수 없다 — 크기만 본다. 글꼴 종류는 화면 확인 몫.

use super::*;

/// 미리보기 내용 높이. 한 화면보다 짧으면 창 높이로 고정되므로 시험 글은 훨씬 길게 쓴다.
fn preview_height(cx: &mut TestAppContext, h: &Harness) -> f32 {
    let t = active_tab(cx);
    let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    for _ in 0..3 {
        settle(cx, h);
    }
    cx.read(|cx| preview.read(cx).content_height_for_test(cx))
}

/// 편집기 글자 크기만 키우면(앱 화면 UI 크기는 그대로) 미리보기 본문이 따라 커진다. 예전에는 UI 크기를 따랐다.
#[gpui::test]
fn preview_body_size_follows_the_editor_font_size(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    let doc = format!("{}\n\n", "가나다라 마바사 ".repeat(120)).repeat(40);
    set_text(cx, &h, &doc, 0..0);

    let (ui, editor) = cx.read(|cx| (f32::from(lumi_theme::ui_font_size(cx)), f32::from(lumi_theme::mono_font_size(cx))));
    let base = preview_height(cx, &h);
    assert!(base > 2000., "한 화면보다 훨씬 길어야 의미가 있다: {base}");

    cx.update(|cx| lumi_theme::set_font_sizes(cx, ui, editor * 1.8));
    let big = preview_height(cx, &h);
    assert!(big > base * 1.3, "편집기 크기를 키우면 본문이 커진다: {base} → {big}");

    // UI 크기만 키우면 본문 글자는 그대로다(문단 간격 같은 rem 여백만 조금 변한다) — 편집기 크기를 키운 만큼 커지지는 않는다
    cx.update(|cx| lumi_theme::set_font_sizes(cx, ui * 1.8, editor));
    let ui_only = preview_height(cx, &h);
    assert!((ui_only - base).abs() < (big - base) / 3., "UI 크기는 본문 글자에 영향이 적다: 기준 {base}, 편집기 {big}, UI {ui_only}");
}
