//! 문서가 하나도 없을 때의 안내판(원본 `LumiMD.WelcomeBoard`): 흐린 앱 아이콘, 자주 쓰는 명령과 단축키, 끌어다 놓기 안내.
//!
//! 원본 규칙: **단추가 아니라 안내다** — 예전 시작 화면의 단추·최근 목록은 「같은 명령의 세 번째 길」이라 걷어냈다.
//! 무엇을 누르면 되는지만 보인다. 늘 가운데(창 크기가 바뀌어도).

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{ActiveTheme as _, Icon, h_flex, v_flex};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::ActionRegistry;

/// 안내판에 보일 명령(차례가 곧 화면 차례).
/// 원본 차례(새 문서·서식으로 새 문서·열기·파일 찾기·URL에서 열기)에 폴더 열기·파일에서 찾기·명령 팔레트를 더했다.
const ROWS: [&str; 6] = ["file.new", "file.new_from_template", "file.open", "file.open_url", "edit.find_in_files", "app.command_palette"];

/// 명령 이름(접근 키 표시·말줄임표 뗌)과 첫 단축키 — **지금 키맵**(단축키 설정에서 바꾼 키 포함, 원본 `MdShortcutText`).
fn row(id: &str, cx: &App) -> Option<(String, Option<String>)> {
    let reg = ActionRegistry::global(cx);
    let spec = reg.get(id)?;
    let title = reg.title(id, lumi_i18n::global()).trim_end_matches("...").trim_end_matches('…').to_string();
    let key = lumi_shell::keymap::effective_keystrokes(spec, &lumi_shell::keymap::current_overrides(cx)).into_iter().next();
    Some((title, key))
}

/// 안내판.
pub fn view(cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (fg, muted) = (theme.foreground, theme.muted_foreground);
    // 크기는 UI 글꼴 비례(확대·축소를 따른다)
    let ui = lumi_theme::ui_font_size(cx);
    let rows = ROWS.iter().filter_map(|id| row(id, cx)).map(|(title, key)| {
        h_flex()
            .gap(ui * 1.5)
            .h(ui * 2.4)
            .child(div().w(ui * 17.).flex().justify_end().text_color(fg).child(title))
            .child(div().w(ui * 17.).children(key.map(|k| lumi_shell::keymap::keycaps_element(&k, cx))))
    });
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .child(div().opacity(0.22).mb(ui * 2.).child(Icon::new(Lucide::FileText).size(ui * 5.5).text_color(muted)))
        .children(rows)
        .child(div().mt(ui * 1.8).text_color(muted).child(t!("welcome.drop")))
        .into_any_element()
}
