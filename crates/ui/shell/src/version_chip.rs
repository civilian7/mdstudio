//! 제목 표시줄 버전 칩: 앱 이름 오른쪽에 `v0.1.0` 알약(pill). 업데이트가 있다고 알리면(`set_update_available`)
//! 성공 색으로 바뀌고 알약 배경만 부드럽게 깜빡인다(불투명도 애니메이션, 글자는 또렷하게). 줄이는 모션 설정(`cx.reduce_motion()`)과 시험 하네스에서는
//! 정지한 한 장면만 그린다. 누르면 정보 대화상자.
//!
//! 앱이 업데이트 확인(docs/41) 결과로 `lumi_shell::set_update_available(cx, Some("0.2.0"))`를 부르면 깜빡이고, 그때 칩을 누르면
//! 명령 `help.check_update`(확인 대화상자)를 보낸다.
//!
//! 색은 이미 대비 시험을 거친 상태 토큰이다: 평소 `status.info.fg / info.bg`, 업데이트 `status.success.fg / success.bg`
//! (`lumi-theme` `contrast_pairs`). 알약 모서리는 "안쪽 패널 둥근 모서리 금지" 원칙의 예외다(칩은 컨트롤).

use std::time::Duration;

use gpui_kit::*;
use gpui_kit::prelude::FluentBuilder as _;
use lumi_i18n::t;
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout;

use crate::actions::ShowAbout;
use crate::chrome::hsla;

/// 업데이트 가능 상태(전역). `Some(새 버전)`이면 있다.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UpdateAvailable(pub Option<SharedString>);

impl Global for UpdateAvailable {}

/// 업데이트 가능 상태를 알린다(`None`이면 해제). 바뀌었을 때만 모든 창을 다시 그린다.
pub fn set_update_available(cx: &mut App, version: Option<impl Into<SharedString>>) {
    let next = UpdateAvailable(version.map(Into::into));
    if cx.try_global::<UpdateAvailable>() == Some(&next) {
        return;
    }
    cx.set_global(next);
    cx.refresh_windows();
}

/// 지금 알린 새 버전(없으면 `None`).
pub fn update_available(cx: &App) -> Option<SharedString> {
    cx.try_global::<UpdateAvailable>().and_then(|u| u.0.clone())
}

/// 깜빡임 주기.
const BLINK: Duration = Duration::from_millis(1600);

/// 칩 불투명도 범위(가장 옅을 때 1 - `DIP`).
const DIP: f32 = 0.55;

/// 불투명도: 애니메이션 진행 `delta`(0..1) → 1 → (1 - DIP) → 1 부드러운 왕복.
pub fn blink_opacity(delta: f32) -> f32 {
    let wave = 0.5 - 0.5 * (delta * std::f32::consts::TAU).cos(); // 0 → 1 → 0
    1.0 - DIP * wave
}

/// 칩. `app_name`은 앱 이름, `version`은 이 앱 버전(정보 대화상자와 같은 `ShellConfig.version`).
/// 한 알약 안에 `이름 v버전`이 들어가고 버전만 작은 글씨 + 약간 옅게 보인다(이름은 UI 글씨 굵게).
pub fn version_chip(app_name: &str, version: &str, logo: Option<crate::LogoSource>, cx: &App) -> AnyElement {
    let tokens = lumi_theme::tokens(crate::current_theme(cx));
    let status = &tokens.semantic.status;
    let update = update_available(cx);
    let has_update = update.is_some();
    let colors = if update.is_some() { &status.success } else { &status.info };
    let tip = match &update {
        Some(v) => t!("shell.version.tip_update", version = v.to_string()),
        None => t!("shell.version.tip", version = version.to_string()),
    };
    let ui = lumi_theme::ui_font_size(cx).as_f32();
    // 알약 배경(깜빡임 대상)과 글자(늘 또렷하게)를 두 층으로 나눈다: 업데이트가 있어도 이름·버전 글자는 흐려지지 않는다.
    let background = div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        // 알약: 칩은 컨트롤이므로 둥근 모서리 예외
        .rounded_full()
        .bg(hsla(colors.bg));
    let background = if update.is_some() && !cx.reduce_motion() {
        background
            .with_animation(
                "lumi-shell-version-blink",
                Animation::new(BLINK).repeat(),
                |this, delta| this.opacity(blink_opacity(delta)),
            )
            .into_any_element()
    } else {
        background.into_any_element()
    };
    div()
        .id("lumi-shell-version-chip")
        .relative()
        .flex_none()
        .h(px(layout::scale(ui, 22.0)))
        .px(layout::pad_x(cx) * 1.5)
        .flex()
        .items_center()
        .rounded_full()
        .text_color(hsla(colors.fg))
        .whitespace_nowrap()
        .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
        // 평소에는 정보 표시와 창 끌기 자리일 뿐 누르는 단추가 아니다(프로그램 정보는 도움말 메뉴).
        // 새 버전을 알렸을 때만 눌러서 업데이트 확인 명령(앱이 대화상자를 연다)을 부른다.
        .when(has_update, |this| {
            this.cursor_pointer().on_click(move |_, window, cx| {
                if crate::dispatch(cx, "help.check_update").is_err() {
                    window.dispatch_action(Box::new(ShowAbout), cx)
                }
            })
        })
        .child(background)
        .child(
            div()
                .relative()
                .flex()
                .items_center()
                .gap(layout::gap_sm(cx))
                // 앱 아이콘은 칩 안 맨 앞에(글자와 같은 색, 정보 대화상자 로고와 같은 아이콘)
                // 색 있는 앱 아이콘은 같은 크기의 그림으로(글자색을 입히지 않는다)
                .children(logo.map(|logo| match logo {
                    crate::LogoSource::Icon(icon) => crate::chrome::icon(icon, layout::IconSize::Small, cx).into_any_element(),
                    crate::LogoSource::Image { small, .. } => {
                        // 색 그림은 단색 아이콘보다 조금 크게(16 @ UI 13): 12px 이면 원통·표식이 뭉개진다. 칩 높이 22 안에 든다
                        let side = layout::IconSize::Large.px(cx);
                        img(small).flex_none().size(side).into_any_element()
                    }
                }))
                .child(div().text_ui().font_weight(FontWeight::SEMIBOLD).child(app_name.to_string()))
                .child(div().text_small().opacity(0.8).child(format!("v{version}"))),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn blink_is_smooth_and_periodic() {
        assert!((blink_opacity(0.0) - 1.0).abs() < 1e-6);
        assert!((blink_opacity(1.0) - 1.0).abs() < 1e-5);
        assert!((blink_opacity(0.5) - (1.0 - DIP)).abs() < 1e-6);
        // 가장 옅을 때도 읽을 수 있게 절반 이상 남는다
        assert!((0..=100).all(|i| blink_opacity(i as f32 / 100.0) >= 0.4));
    }
}
