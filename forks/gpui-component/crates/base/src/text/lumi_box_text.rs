// lumiStudio: 수정함 (2026-11-10) — 줄 높이를 1 이 아니라 글꼴의 타고난 줄 높이로(`line_height`, 가지가 윗줄 글자와 겹치던 것)
// lumiStudio: 새 파일 (2026-11-08) — 괘선 표·박스 트리 코드 블록의 줄 높이를 1 로(MDStudio 미리보기, docs/80 P1)
//!
//! 원본 LumiMD 미리보기(`sc-mdview` `boxtable.ts`·`style.css` `.md-boxtable-text`) 규칙: 괘선 문자(`│┌┐…`)는 글자 상자의
//! 위아래 끝까지 그려지므로 코드 블록 기본 줄 높이(1.6)에서는 줄마다 세로줄이 끊긴다. 줄 높이를 **정확히 1** 로 두는 블록은
//! - 언어가 `boxtable` 또는 `boxtree`(대소문자·앞뒤 공백 무시), 또는
//! - 언어가 없고 **첫 줄**이 괘선·`+ - |`·공백뿐이면서 `┌ ╔ ─ ═` 중 하나를 품은 것(자동 판정 — 순수 아스키 `+---+` 나 `---` 는 아님).
//!
//! `boxtable-image`(그림으로 굽기)는 여기 몫이 아니다(보통 코드 블록 그대로).

/// 이 코드 블록을 괘선 글자 그대로(줄 높이 1) 그리는가.
pub(crate) fn is_box_text(lang: Option<&str>, code: &str) -> bool {
    match lang.map(str::trim).filter(|l| !l.is_empty()) {
        Some(l) => l.eq_ignore_ascii_case("boxtable") || l.eq_ignore_ascii_case("boxtree"),
        None => looks_like_box_table(code),
    }
}

/// 괘선 블록의 줄 높이(글꼴 크기의 배수): 글꼴의 **타고난 줄 높이**(위 + 아래)다. 괘선 글자는 그 높이를 꽉 채우게 그려져 있어 줄
/// 높이를 1 로 두면 다음 줄의 가지(`├`)가 윗줄 글자와 겹쳤다(화면 확인 2026-11-10: JetBrains Mono 계열은 1.32). 글꼴 값이
/// 이상하면 1~1.5 로 자른다.
pub(crate) fn line_height(family: gpui::SharedString, window: &gpui::Window) -> f32 {
    let ts = window.text_system();
    let id = ts.resolve_font(&gpui::font(family));
    let size = gpui::px(100.);
    let h = f32::from(ts.ascent(id, size)).abs() + f32::from(ts.descent(id, size)).abs();
    natural(h / 100.)
}

fn natural(ratio: f32) -> f32 {
    if ratio.is_finite() { ratio.clamp(1.0, 1.5) } else { 1.0 }
}

/// 원본 `looksLikeBoxTable`: 첫 줄만 본다.
fn looks_like_box_table(code: &str) -> bool {
    let first = code.split('\n').next().unwrap_or("");
    !first.is_empty()
        && first.chars().all(|c| c.is_whitespace() || "┌┬┐├┼┤└┴┘─│╔╦╗╠╬╣╚╩╝═║+-|".contains(c))
        && first.chars().any(|c| "┌╔─═".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_and_auto_detection() {
        assert!(is_box_text(Some("boxtable"), "a"));
        assert!(is_box_text(Some(" BoxTree "), "루트\n├─ a"));
        assert!(!is_box_text(Some("boxtable-image"), "┌─┐"));
        assert!(!is_box_text(Some("rust"), "┌─┐"));
        assert!(is_box_text(None, "┌──┬──┐\n│가│b │\n└──┴──┘"));
        assert!(is_box_text(Some(""), "╔══╗\n║x ║"));
        assert!(is_box_text(None, "+──+\n|a |"));
        assert!(!is_box_text(None, "+---+---+\n| a | b |"), "순수 아스키 표는 아님");
        assert!(!is_box_text(None, "---"));
        assert!(!is_box_text(None, "let a = 1; // ─"), "첫 줄에 다른 글자가 있으면 아님");
        assert!(!is_box_text(None, ""));
    }

    #[test]
    fn line_height_is_the_font_height_within_bounds() {
        assert_eq!(natural(1.32), 1.32);
        assert_eq!(natural(0.6), 1.0);
        assert_eq!(natural(3.0), 1.5);
        assert_eq!(natural(f32::NAN), 1.0);
    }
}
