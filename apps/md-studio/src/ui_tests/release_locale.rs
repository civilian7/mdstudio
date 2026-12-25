//! 첫 출시는 한국어만(Store 정책 10.7): 제목 표시줄 언어 버튼이 없고(`ShellConfig::language_switch = false`), 언어 명령은
//! 메뉴·명령 팔레트에 없다. 언어 코드 경로와 `[appearance] language` 읽기는 그대로다(저장 값 `en` 으로 띄우는 시험은 두지 않는다 — 문구
//! 카탈로그가 프로세스 전역이라 함께 도는 다른 시험의 한국어 문구를 흔든다).

use super::*;

const LANGUAGE_COMMANDS: [&str; 3] = ["app.switch_language", "app.language.ko", "app.language.en"];

fn has(cx: &mut TestAppContext, h: &Harness, sel: &'static str) -> bool {
    frame(cx, h);
    gpui::VisualTestContext::from_window(h.window, cx).debug_bounds(sel).is_some()
}

#[gpui::test]
fn language_switch_is_hidden_in_this_release(cx: &mut TestAppContext) {
    let h = start(cx);
    assert!(!cx.read(lumi_shell::language_switch), "MDStudio 는 언어 전환을 끈다");
    assert!(has(cx, &h, "lumi-shell-theme"), "제목 표시줄이 그려졌다");
    assert!(!has(cx, &h, "lumi-shell-language"), "언어 버튼이 없다");
    for id in LANGUAGE_COMMANDS {
        let (placed, in_palette) = cx.read(|cx| {
            let s = lumi_shell::ActionRegistry::global(cx).get(id).unwrap_or_else(|| panic!("{id}: 명령은 남아 있다(다시 켜기 쉽게)"));
            (s.menu_placements().next().is_some(), s.in_palette())
        });
        assert!(!placed, "{id}: 메뉴에 없다");
        assert!(!in_palette, "{id}: 명령 팔레트에 없다");
        assert!(!crate::ext::mcp_tools_app::mcp_command_allowed(id), "{id}: MCP 로도 부를 수 없다");
    }
    let menus = app_menus(cx);
    assert!(!menus.iter().flat_map(|(_, items)| items).any(|(name, _)| name.contains("English") || name.contains("영어")), "메뉴 막대에 언어 항목이 없다");
}
