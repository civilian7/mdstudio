//! 정보 대화상자(`app.about`, 도움말 > 프로그램 정보...).
//!
//! 원본 LumiQuery `TFormAbout`(480px: 왼쪽 64px 로고, 제품명 18pt, 판·빌드, 버전, 저작권 경고 문단, 꼬리 왼쪽 홈페이지 링크 +
//! [확인])을 간결하게 옮겼다(2026-10-26):
//!
//! ```text
//! [로고]  SQLStudio                         ← 제목 하나(큰 제목 18px)
//!         버전 0.1.0                        ← 13px, 누르면 복사
//!         abc1234 · 2026-10-26 · release · windows-x86_64   ← 12px 보조색, 넘치면 말줄임 + 툴팁, 누르면 복사
//!         Copyright © …                     ← 12px 보조색
//!         홈페이지 · 업데이트 확인            ← 12px 흐린 글 링크(레지스트리 명령)
//!                          [진단 정보 복사] [오픈소스 라이선스...] [닫기]
//! ```
//!
//! - 폭 S(520), Enter = 닫기, Esc·× = 닫기, 바깥 누르기 = 닫기(정보형), F1 문맥 [`HELP_CONTEXT`].
//! - 런타임 정보(OS 버전·GPU·언어·폴더)는 화면에 두지 않고 [진단 정보 복사]로 넘긴다.
//! - 단추·링크는 앱이 [`crate::ShellConfig`]에 명령 ID 로 준다(셸은 앱 명령을 모른다). 단추가 없으면 옛 오픈소스 고지 목록.

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _,
    button::Button,
    h_flex,
    notification::Notification,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout;

use crate::dialog_kit::{self, DialogWidth, FormSubmit, LabelWidth};
use crate::registry::ActionRegistry;

/// F1 문맥(앱 `help::DIALOG_PAGES`가 쪽을 고른다).
pub const HELP_CONTEXT: &str = "HelpAbout";

/// 로고 한 변(UI 13px 기준, 글꼴 비례)과 그 안 아이콘.
const LOGO: f32 = 48.;
const LOGO_ICON: f32 = 28.;

/// 빌드 줄: `커밋 · 날짜 · 프로필 · 대상`(없는 값은 뺀다). 빈 글이면 줄을 그리지 않는다.
pub fn build_line(config: &crate::ShellConfig) -> String {
    config.build.iter().chain(config.build_details.iter()).map(|s| s.trim()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// 복사 글: `SQLStudio 0.1.0 (abc1234 · 2026-10-26 · release · windows-x86_64)`.
pub fn copy_text(config: &crate::ShellConfig) -> String {
    let build = build_line(config);
    if build.is_empty() { format!("{} {}", config.app_name, config.version) } else { format!("{} {} ({build})", config.app_name, config.version) }
}

/// 정보 대화상자 아래에 보일 버전 히스토리(앱이 준 글).
struct History(SharedString);
impl Global for History {}

/// 정보 대화상자 아래에 **버전 히스토리**를 보인다(앱이 파일에서 읽어 넘긴 글 — 줄 단위 평문). `## ` 로 시작하는 줄은 판 머리(굵게),
/// `- ` 로 시작하는 줄은 항목, 빈 줄은 간격이다. 빈 글이면 그 칸을 그리지 않는다. 길면 그 칸만 스크롤한다.
pub fn set_history(cx: &mut App, text: impl Into<SharedString>) {
    cx.set_global(History(text.into()));
}

/// 버전 히스토리 칸(없으면 `None`).
fn history(cx: &App) -> Option<Div> {
    use gpui_kit::component::scroll::ScrollableElement as _;
    let text = cx.try_global::<History>().map(|h| h.0.clone()).filter(|t| !t.trim().is_empty())?;
    let theme = cx.theme();
    let (fg, muted) = (theme.foreground, theme.muted_foreground);
    let ui = lumi_theme::ui_font_size(cx).as_f32();
    let lines: Vec<AnyElement> = text
        .lines()
        .map(|l| {
            let l = l.trim_end();
            if let Some(head) = l.strip_prefix("## ") {
                div().pt(layout::gap_md(cx)).font_weight(FontWeight::SEMIBOLD).text_color(fg).child(head.trim().to_string()).into_any_element()
            } else if let Some(item) = l.strip_prefix("- ") {
                div().pl(layout::gap_md(cx)).text_color(muted).whitespace_normal().child(format!("• {}", item.trim())).into_any_element()
            } else if l.trim().is_empty() || l.starts_with("# ") {
                // 문서 제목 줄(`# `)은 칸 머리가 대신한다
                div().h(layout::gap_sm(cx)).into_any_element()
            } else {
                div().text_color(muted).whitespace_normal().child(l.to_string()).into_any_element()
            }
        })
        .collect();
    Some(
        v_flex().gap(layout::gap_sm(cx)).child(dialog_kit::section(t!("shell.about.history"), cx)).child(
            div()
                .id("lumi-about-history")
                .debug_selector(|| "lumi-about-history".to_string())
                .max_h(px(layout::scale(ui, 220.)))
                .text_ui()
                .child(v_flex().children(lines))
                .overflow_y_scrollbar(),
        ),
    )
}

/// 연다.
pub(crate) fn open(config: &crate::ShellConfig, window: &mut Window, cx: &mut App) {
    let config = config.clone();
    // 정보형: Enter·[닫기]·Esc·×·바깥 누르기 = 닫기. 처음 초점은 대화상자 자체(Enter 가 닫는다).
    let form = dialog_kit::form_dialog(HELP_CONTEXT, || t!("shell.about.title").into())
        .width(DialogWidth::S)
        .outside_closes(true)
        .on_submit(|_, _| true);
    let close = form.submitter();
    form.open(window, cx, move |d, _, cx| d.child(body(&config, &close, cx)));
}

/// 누르면 복사하는 글 칸(버전·빌드 줄). 넘치면 말줄임, 툴팁에 전체 글과 "눌러서 복사".
fn copyable(id: &'static str, text: String, copy: String, cx: &App) -> Stateful<Div> {
    let fg = cx.theme().foreground;
    let tip: SharedString = format!("{text}\n{}", t!("shell.about.copy_tip")).into();
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .role(Role::Button)
        .aria_label(SharedString::from(text.clone()))
        .min_w_0()
        .truncate()
        .cursor_pointer()
        .hover(move |s| s.text_color(fg))
        .child(text)
        .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
        .on_click(move |_, window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
            window.push_notification(Notification::info(t!("shell.about.copied")), cx);
        })
}

fn body(config: &crate::ShellConfig, close: &FormSubmit, cx: &App) -> Div {
    let theme = cx.theme();
    let (fg, muted, primary) = (theme.foreground, theme.muted_foreground, theme.primary);
    let ui = lumi_theme::ui_font_size(cx).as_f32();
    let reg = ActionRegistry::global(cx);
    let tr = lumi_i18n::global();
    let copy = copy_text(config);

    // 로고(앱 아이콘 자리): 주색 옅은 바탕의 정사각, 컨트롤 반지름
    // 색 있는 앱 아이콘이면 바탕 없이 그 그림을 로고 자리 크기 그대로
    let logo = config.logo.clone().map(|logo| match logo {
        crate::LogoSource::Icon(icon) => div()
            .flex_none()
            .size(px(layout::scale(ui, LOGO)))
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme.radius)
            .bg(primary.opacity(0.12))
            .child(gpui_kit::component::Icon::new(icon).with_size(gpui_kit::component::Size::Size(px(layout::scale(ui, LOGO_ICON)))).text_color(primary)),
        crate::LogoSource::Image { large, .. } => div().flex_none().size(px(layout::scale(ui, LOGO))).child(img(large).size_full()),
    });

    let build = build_line(config);
    let mut text = v_flex()
        .flex_1()
        .min_w_0()
        .gap(layout::gap_sm(cx))
        .child(
            div()
                .debug_selector(|| "lumi-about-name".to_string())
                .text_size(lumi_theme::heading_font_size(cx))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(fg)
                .truncate()
                .child(config.app_name.clone()),
        )
        .child(div().text_ui().text_color(fg).child(copyable("lumi-about-version", format!("{} {}", t!("shell.about.version"), config.version), copy.clone(), cx)));
    if let Some(e) = &config.edition {
        text = text.child(div().text_small().text_color(muted).child(e.clone()));
    }
    if !build.is_empty() {
        text = text.child(div().text_small().text_color(muted).child(copyable("lumi-about-build", build, copy.clone(), cx)));
    }
    if let Some(c) = &config.copyright {
        let tip = c.clone();
        text = text.child(
            div()
                .id("lumi-about-copyright")
                .debug_selector(|| "lumi-about-copyright".to_string())
                .text_small()
                .text_color(muted)
                .truncate()
                .child(c.clone())
                .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)),
        );
    }
    if let Some(h) = &config.license_holder {
        text = text.child(div().text_small().text_color(muted).truncate().child(format!("{} {h}", t!("shell.about.license_holder"))));
    }
    // 흐린 글 링크(홈페이지·업데이트 확인 …): 누르면 그 명령. 정보 대화상자는 그대로 둔다(명령이 알림을 띄운다).
    let links: Vec<AnyElement> = config
        .about_links
        .iter()
        .filter_map(|id| {
            // 꺼진 명령의 링크는 그리지 않는다(예: 문서 파일이 없는 「이용약관」) — 해당 없는 항목은 숨긴다
            let spec = reg.get(id).filter(|s| s.is_enabled(cx))?;
            let action = spec.action().boxed_clone();
            let title = reg.title(id, tr).trim_end_matches("...").trim_end_matches('…').to_string();
            let sel = format!("lumi-about-link-{id}");
            Some(
                div()
                    .id(SharedString::from(sel.clone()))
                    .debug_selector(move || sel.clone())
                    .role(Role::Link)
                    .aria_label(SharedString::from(title.clone()))
                    .text_small()
                    .text_color(muted)
                    .cursor_pointer()
                    .hover(move |s| s.text_color(fg).underline())
                    .child(title)
                    .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
                    .into_any_element(),
            )
        })
        .collect();
    if !links.is_empty() {
        text = text.child(h_flex().flex_wrap().gap(layout::gap_md(cx)).children(links));
    }

    let mut root = v_flex().gap(dialog_kit::row_gap(cx)).child(h_flex().items_start().gap(dialog_kit::group_gap(cx)).children(logo).child(text));

    // 단추가 없는 앱: 옛 오픈소스 고지 목록(라이선스 화면이 있으면 단추로 넘긴다)
    if config.about_buttons.is_empty() && !config.notices.is_empty() {
        root = root.child(dialog_kit::section(t!("shell.about.notices"), cx)).children(config.notices.iter().map(|(name, lic)| {
            h_flex()
                .gap(dialog_kit::label_gap(cx))
                .text_ui()
                .child(div().w(LabelWidth::Long.px(cx)).flex_none().child(name.clone()))
                .child(div().flex_1().min_w_0().text_color(muted).child(lic.clone()))
        }));
    }

    // 버전 히스토리(앱이 주었을 때만, [`set_history`])
    if let Some(h) = history(cx) {
        root = root.child(h);
    }

    // 단추: [앱 명령…] [닫기](한국식 차례: 대안 → 닫기, 같은 폭·높이)
    let mut row = dialog_kit::button_row(cx);
    for cmd in &config.about_buttons {
        let Some(spec) = reg.get(&cmd.id) else { continue };
        let action = spec.action().boxed_clone();
        let enabled = spec.is_enabled(cx);
        let closes = cmd.closes;
        let sel = format!("lumi-about-cmd-{}", cmd.id);
        row = row.other(
            Button::new(SharedString::from(sel.clone()))
                .debug_selector(move || sel.clone())
                .outline()
                .label(reg.title(&cmd.id, tr))
                .when(!enabled, |b| b.disabled(true))
                .on_click(move |_, window, cx| {
                    if closes {
                        window.close_dialog(cx);
                    }
                    window.dispatch_action(action.boxed_clone(), cx);
                }),
        );
    }
    root.child(row.cancel(close.button("lumi-about-close", t!("common.close")).debug_selector(|| "lumi-about-close".to_string())))
}

#[cfg(test)]
mod tests {
    // gpui_kit::* 의 `test` 매크로 대신 표준 #[test]
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn build_line_joins_present_parts() {
        let mut c = crate::ShellConfig::new("SQLStudio", "0.1.0");
        assert_eq!(build_line(&c), "");
        assert_eq!(copy_text(&c), "SQLStudio 0.1.0");
        c.build = Some("abc1234".into());
        c.build_details = vec!["2026-10-26".into(), "".into(), "release".into(), "windows-x86_64".into()];
        assert_eq!(build_line(&c), "abc1234 · 2026-10-26 · release · windows-x86_64");
        assert_eq!(copy_text(&c), "SQLStudio 0.1.0 (abc1234 · 2026-10-26 · release · windows-x86_64)");
    }
}
