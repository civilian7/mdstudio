//! 배치 치수 토큰(2026-10-25 UX 점검 묶음 A, docs/32-ux-audit-visual.md 8절).
//!
//! 높이·아이콘·간격·여백을 **UI 글꼴 크기에 비례하는 함수**로 둔다. 그래서 확대·축소(Ctrl+= / Ctrl+- / Ctrl+0)를
//! 따른다. 값은 반올림한 정수 px다. 기준 값(UI 13px일 때)은 테마 JSON `metrics.size.*`와 아래 상수 표에서 온다.
//!
//! | 함수 | 13px일 때 | 쓰는 곳 |
//! |---|---|---|
//! | [`toolbar_h`] | 36 | **주 도구 모음 줄만**(제목 표시줄 34 바로 아래, 활동 바 폭 40 과 어울리게 — 2026-11-06 "툴바 단추가 활동 바보다 작아 보임") |
//! | [`toolbar_icon`] | 18 | 주 도구 모음 아이콘(단추 상자 = 18 / 0.75 = 24, `lumi_shell::chrome::icon_button_size` 규칙) |
//! | [`toolbar_gap`]/[`toolbar_sep_x`] | 4/8 | 주 도구 모음 단추 사이 / 구분선 좌우 여백(다른 줄의 `gap_xs`·`gap_sm`은 그대로) |
//! | [`bar_h`] | 32 | **탭 줄 전부**(문서 탭·도구 창 탭·탭 하나뿐인 패널 머리 줄, `lumi_shell::chrome::tab_strip`), 편집기·스크립트·도움말·디자이너 머리 줄 |
//! | [`subbar_h`] | 28 | 결과·차트·계획·ERD 도구 모음, AI·레퍼런스 상세 머리 줄, 디자이너 구역 탭, 하단·왼쪽 패널 머리 줄 |
//! | [`footer_h`] | 24 | 결과 푸터 |
//! | [`status_h`] | 28 | 상태 표시줄(= `subbar_h`: 창 전체를 가로지르는 바라 하위 줄과 같은 높이, 칩 단추 20px 위·아래 여유 4px) |
//! | [`tab_h`] | 30 | (2026-10-26부터 셸은 쓰지 않음 — 문서 탭 줄도 `bar_h`. 테마 `tab_height` 토큰과 함께 남겨 둔다) |
//! | [`row_h`] | 22 | 목록 행(작은 글씨 기준: 탐색기·문제·히스토리·북마크·계획 트리·대화상자 목록) |
//! | [`control_row_h`] | 28 | 입력란이 든 표 행(디자이너) |
//! | [`dialog_button_h`] | 24 | 대화상자 단추 줄(footer) 단추 높이 — 모든 footer 단추가 같다 |
//! | [`dialog_button_w`] | 80 | 대화상자 단추 최소 폭('저장 안 함'·"Don't Save"가 들어간다). 더 긴 문구가 있으면 그 묶음은 가장 긴 것에 맞춰 같은 폭 |
//! | [`FOCUS_RING_ROOM`] | 3 | 포커스 링(컨트롤 바깥 3px)이 잘리지 않게 자르는 상위 컨테이너가 남기는 여백 |
//! | [`IconSize`] `Small`/`Medium`/`Large` | 12/14/16 | 행 안 보조·닫기 / 패널 도구 모음·목록·도구 창 탭 / 주 도구 모음·탐색기 노드 |
//! | [`close_box`] | 16 | 탭·검색 칸 닫기 칸 |
//! | [`gap_xs`]/[`gap_sm`]/[`gap_icon`]/[`gap_md`] | 2/4/6/8 | 아이콘 단추 사이 / 묶음 사이 / 아이콘+글자 / 목록 칸 사이 |
//! | [`pad_x`]/[`row_pad_x`] | 8/12 | 도구 모음·머리 줄 좌우 / 목록 행 좌우 |
//! | [`sep_len`] | 막대의 50% | 도구 모음 세로 구분선 |
//! | [`search_w`] | 240 | 패널 검색 입력란 폭 |
//! | [`chip_h`]/[`chip_pad_x`] | 20/6 | 칩(작은 글자 단추·거르기 칩·알약 단추·아이콘 칩), `lumi_shell::chrome::chip` |
//! | [`badge_h`] | 16 | 배지(비대화형: 개수·방언·종류 칩), 작은 글씨 × 1.3 |
//! | [`diff_link_w`] | 28 | 나란히 비교 두 편집기 사이 연결 띠(변경 블록을 잇는 리본, MDStudio 기록 비교) |
//! | [`diff_ruler_w`] | 12 | 비교 변경 눈금(문서 전체 대비 변경 자리 막대, 편집기 스크롤바 옆, MDStudio 기록 비교) |
//! | [`RADIUS_MINI`] | 3 | 배지·꼬리표·키캡·닫기 칸(칩·단추 같은 컨트롤은 테마 `radius`, 떠 있는 상자는 `radius_lg`) |
//!
//! 계산은 GPUI를 모르는 [`Layout::for_fonts`]가 하고, `cx`를 받는 함수는 지금 글꼴 크기를 넣어 부른다.

use gpui_kit::{App, Pixels, px};

use crate::model::SizeMetrics;

/// 기준 UI 글꼴 크기(px): 아래 상수 표의 값은 이 크기일 때다.
pub const BASE_UI: f32 = 13.0;
/// 기준 작은 글씨 크기(px).
pub const BASE_SMALL: f32 = 12.0;

/// 배지·칩·꼬리표·키캡·닫기 칸 반지름(px, 고정).
pub const RADIUS_MINI: Pixels = px(3.0);
/// 1px 선 굵기.
pub const LINE: Pixels = px(1.0);
/// 포커스 링 여백(px, 고정): 포크 `focus_ring`이 컨트롤 테두리 **바깥**에 그리는 링 굵기(3px)와 같다.
/// 내용을 자르는(`overflow_hidden`·스크롤) 컨테이너는 컨트롤 둘레에 이만큼 남겨야 링이 잘리지 않는다.
pub const FOCUS_RING_ROOM: Pixels = px(3.0);

/// 아이콘 크기 역할. 값은 UI 글꼴에 비례한다(13px일 때 12/14/16).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconSize {
    /// 12: 닫기·펼침 화살표·행 안 보조 아이콘·`xsmall` 단추.
    Small,
    /// 14: 패널 도구 모음 아이콘·목록 아이콘·도구 창 탭 아이콘.
    Medium,
    /// 16: 주 도구 모음·탐색기 노드.
    Large,
}

impl IconSize {
    /// UI 13px일 때 값.
    pub const fn base(self) -> f32 {
        match self {
            IconSize::Small => 12.0,
            IconSize::Medium => 14.0,
            IconSize::Large => 16.0,
        }
    }

    /// 지금 글꼴 크기에서의 값.
    pub fn px(self, cx: &App) -> Pixels {
        px(scale(crate::ui_font_size(cx).as_f32(), self.base()))
    }

    /// 포크 아이콘·단추에 넘길 크기(`Icon::with_size`, `Button::icon_size`).
    pub fn size(self, cx: &App) -> gpui_kit::component::Size {
        gpui_kit::component::Size::Size(self.px(cx))
    }
}

/// 대화상자 단추 최소 폭(UI 13px일 때): '저장 안 함'·"Don't Save"(13px 약 56·63 + 좌우 여백·테두리)가 들어간다.
pub const DIALOG_BUTTON_W: f32 = 80.0;
/// 대화상자 단추 높이(UI 13px일 때). 입력란 높이(28)보다 낮게 — 28 이면 단추가 커 보였다(2026-11-14 사용자).
pub const DIALOG_BUTTON_H: f32 = 24.0;

/// 주 도구 모음 줄 높이(UI 13px일 때). 제목 표시줄(34)보다 조금 크고 활동 바 폭(40)보다 작다: 아이콘 18·단추 24 가
/// 위·아래 6px 여유로 앉고, 보기 형태 세그먼트(24 + 테두리·안쪽 여백 4 = 28)도 위·아래 4px 로 든다.
pub const TOOLBAR_H: f32 = 36.0;
/// 주 도구 모음 아이콘 크기(UI 13px일 때). 단추 상자는 이 값 / 0.75 = 24.
pub const TOOLBAR_ICON: f32 = 18.0;

/// 칩 높이(UI 13px일 때, docs/24 '칩 규격'): 상태 표시줄·도구 줄 칩, 거르기 칩, 알약 단추, 아이콘 칩(정사각).
pub const CHIP_H: f32 = 20.0;
/// 칩 좌우 여백(UI 13px일 때).
pub const CHIP_PAD_X: f32 = 6.0;
/// 배지 높이 = 작은 글씨 × 이 값(12 → 16). 개수 배지·방언 배지·종류 칩(정사각)이 같은 높이다.
pub const BADGE_EM: f32 = 1.3;

/// `ui` 글꼴일 때 기준 값 `base`(13px 기준)를 비례시켜 반올림한다.
pub fn scale(ui: f32, base: f32) -> f32 {
    (ui * base / BASE_UI).round()
}

/// 한 글꼴 크기에서의 배치 치수(정수 px). GPUI 없이 계산한다(시험·문서용).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub bar_h: f32,
    pub subbar_h: f32,
    pub footer_h: f32,
    pub status_h: f32,
    pub tab_h: f32,
    pub row_h: f32,
    pub control_row_h: f32,
    pub dialog_button_h: f32,
    pub dialog_button_w: f32,
    pub icon_small: f32,
    pub icon_medium: f32,
    pub icon_large: f32,
    pub close_box: f32,
    pub activity_w: f32,
    pub gap_xs: f32,
    pub gap_sm: f32,
    pub gap_icon: f32,
    pub gap_md: f32,
    pub pad_x: f32,
    pub row_pad_x: f32,
    pub search_w: f32,
    pub chip_h: f32,
    pub chip_pad_x: f32,
    pub badge_h: f32,
    pub toolbar_h: f32,
    pub toolbar_icon: f32,
    pub toolbar_gap: f32,
    pub toolbar_sep_x: f32,
    pub diff_link_w: f32,
    pub diff_ruler_w: f32,
}

impl Layout {
    /// UI 글꼴 `ui`, 작은 글씨 `small`(px), 크기 토큰 `m`(UI 13px 기준 값)에서의 치수.
    pub fn for_fonts(ui: f32, small: f32, m: &SizeMetrics) -> Self {
        let s = |base: f32| scale(ui, base);
        Self {
            bar_h: s(m.toolbar_height),
            subbar_h: s(m.subbar_height),
            footer_h: s(m.statusbar_height),
            // 상태 표시줄은 문서 영역 안 푸터(24)가 아니라 창 전체 바: 하위 도구 줄과 같은 28(2026-10-27)
            status_h: s(m.subbar_height),
            tab_h: s(m.tab_height),
            // 목록 행은 작은 글씨에 비례(탐색기 규칙 `round(small × 1.8)`과 같은 값)
            row_h: (small * m.row_height_compact / BASE_SMALL).round(),
            control_row_h: s(m.control_height),
            dialog_button_h: s(DIALOG_BUTTON_H),
            dialog_button_w: s(DIALOG_BUTTON_W),
            icon_small: s(IconSize::Small.base()),
            icon_medium: s(IconSize::Medium.base()),
            icon_large: s(IconSize::Large.base()),
            close_box: s(16.0),
            // 활동 바(창 왼쪽 세로 아이콘 줄) 폭 = 항목 정사각 한 변(아이콘 16 + 위아래 12)
            activity_w: s(40.0),
            gap_xs: s(2.0),
            gap_sm: s(4.0),
            gap_icon: s(6.0),
            gap_md: s(8.0),
            pad_x: s(8.0),
            row_pad_x: s(12.0),
            search_w: s(240.0),
            // 칩(작은 글자 단추) 높이 20: 상태 표시줄·하위 도구 줄(28) 안에 위·아래 4px, 사이드바 도구 줄(32) 안에 6px,
            // 결과 푸터(24) 안에 2px. 좌우 여백 6. 배지(비대화형)는 작은 글씨 × 1.3(16) — 목록 행(22)·레퍼런스 줄(26) 안에 든다
            chip_h: s(CHIP_H),
            chip_pad_x: s(CHIP_PAD_X),
            badge_h: (small * BADGE_EM).round(),
            // 주 도구 모음만(2026-11-06): 단추 사이 4·구분선 좌우 8 — 예전 2·4 는 단추가 빽빽해 묶음이 안 읽혔다
            toolbar_h: s(TOOLBAR_H),
            toolbar_icon: s(TOOLBAR_ICON),
            toolbar_gap: s(4.0),
            toolbar_sep_x: s(8.0),
            // 나란히 비교 연결 띠(2026-11-07): 리본 곡선이 읽히고 « 단추(16)가 좌우 6px 여유로 든다
            diff_link_w: s(28.0),
            // 비교 변경 눈금(2026-11-07): 표식 막대 8 + 좌우 2px 여유, 스크롤바(약 12)와 같은 결
            diff_ruler_w: s(12.0),
        }
    }

    /// 지금 테마·글꼴 크기의 치수.
    pub fn of(cx: &App) -> Self {
        let m = &crate::tokens(current_mode(cx)).metrics.size;
        Self::for_fonts(crate::ui_font_size(cx).as_f32(), crate::small_font_size(cx).as_f32(), m)
    }
}

fn current_mode(cx: &App) -> crate::Mode {
    use gpui_kit::component::ActiveTheme as _;
    if cx.theme().mode.is_dark() { crate::Mode::Dark } else { crate::Mode::Light }
}

macro_rules! layout_fn {
    ($($(#[$doc:meta])* $name:ident;)*) => {
        $(
            $(#[$doc])*
            pub fn $name(cx: &App) -> Pixels {
                px(Layout::of(cx).$name)
            }
        )*
    };
}

layout_fn! {
    /// 주 도구 모음·도구 창 머리 줄·편집기 머리 줄 높이(13px일 때 32).
    bar_h;
    /// 패널 안 하위 도구 모음·패널 머리 줄 높이(28).
    subbar_h;
    /// 결과 푸터 높이(24).
    footer_h;
    /// 상태 표시줄 높이(28, `subbar_h`와 같다).
    status_h;
    /// 옛 문서 탭 높이(30). 셸 탭 줄은 이제 [`bar_h`]를 쓴다.
    tab_h;
    /// 목록 행 높이(22, 작은 글씨 비례).
    row_h;
    /// 입력란이 든 표 행 높이(28).
    control_row_h;
    /// 대화상자 단추 줄 단추 높이(28).
    dialog_button_h;
    /// 대화상자 단추 최소 폭(88).
    dialog_button_w;
    /// 탭·검색 칸 닫기 칸(16).
    close_box;
    /// 활동 바 폭·항목 한 변(40).
    activity_w;
    /// 아이콘 단추 사이(2).
    gap_xs;
    /// 단추·입력란·글 묶음 사이(4).
    gap_sm;
    /// 아이콘 + 글자(6).
    gap_icon;
    /// 목록 행 칸 사이(8).
    gap_md;
    /// 도구 모음·머리 줄 좌우 여백(8).
    pad_x;
    /// 목록 행 좌우 여백(12).
    row_pad_x;
    /// 패널 검색 입력란 폭(240).
    search_w;
    /// 칩(작은 글자 단추) 높이(20). `lumi_shell::chrome::chip`이 쓴다.
    chip_h;
    /// 칩 좌우 여백(6).
    chip_pad_x;
    /// 배지 높이(16, 작은 글씨 × 1.3).
    badge_h;
    /// 주 도구 모음 줄 높이(36). 다른 줄은 [`bar_h`].
    toolbar_h;
    /// 주 도구 모음 아이콘(18).
    toolbar_icon;
    /// 주 도구 모음 단추 사이(4).
    toolbar_gap;
    /// 주 도구 모음 구분선 좌우 여백(8).
    toolbar_sep_x;
    /// 나란히 비교 두 편집기 사이 연결 띠 폭(28).
    diff_link_w;
    /// 비교 변경 눈금 폭(12).
    diff_ruler_w;
}

/// 칩·작은 단추 안 글자의 세로 보정(위로 1px, UI 글꼴 비례). 칩 높이 안에서 글자 상자는 가운데에 있지만 이 UI 글꼴은 글자 그림이
/// 상자 안에서 1px 아래로 앉아(2026-11-05 실제 화면에서 잼: 22px 단추에서 한글 그림 중심이 단추 중심보다 1px 아래, 숫자는 1.5px)
/// 글자가 아래로 치우쳐 보인다. [`crate::layout`]을 쓰는 칩([`lumi_shell::chrome::chip`])이 글자 줄에 `relative().top(-text_lift)`로 건다.
pub fn text_lift(cx: &App) -> Pixels {
    px(scale(crate::ui_font_size(cx).as_f32(), 1.0))
}

/// 도구 모음 세로 구분선 길이: 막대 높이의 50%(32 → 16, 28 → 14, 24 → 12).
pub fn sep_len(bar: Pixels) -> Pixels {
    px((bar.as_f32() * 0.5).round())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Mode, tokens};

    #[test]
    fn 기준_글꼴에서_표준_값이다() {
        for mode in Mode::ALL {
            let l = Layout::for_fonts(13.0, 12.0, &tokens(mode).metrics.size);
            assert_eq!(
                (l.bar_h, l.subbar_h, l.footer_h, l.tab_h, l.row_h, l.control_row_h),
                (32.0, 28.0, 24.0, 30.0, 22.0, 28.0)
            );
            assert_eq!(l.status_h, 28.0);
            assert_eq!((l.icon_small, l.icon_medium, l.icon_large, l.close_box), (12.0, 14.0, 16.0, 16.0));
            assert_eq!(l.activity_w, 40.0);
            assert_eq!((l.gap_xs, l.gap_sm, l.gap_icon, l.gap_md, l.pad_x, l.row_pad_x), (2.0, 4.0, 6.0, 8.0, 8.0, 12.0));
            assert_eq!(l.search_w, 240.0);
            assert_eq!((l.chip_h, l.chip_pad_x, l.badge_h), (20.0, 6.0, 16.0));
            // 칩은 상태 표시줄·하위 도구 줄 안에 위·아래 4px, 결과 푸터 안에 2px 여유로 앉는다
            assert!(l.status_h - l.chip_h >= 8.0 && l.footer_h - l.chip_h >= 4.0);
            assert!(l.badge_h < l.row_h, "배지는 목록 행을 늘리지 않는다");
            assert_eq!((l.dialog_button_h, l.dialog_button_w), (24.0, 80.0));
            assert_eq!(sep_len(px(l.bar_h)), px(16.0));
            assert_eq!(sep_len(px(l.subbar_h)), px(14.0));
            assert_eq!(sep_len(px(l.footer_h)), px(12.0));
            // 주 도구 모음(2026-11-06): 줄 36 · 아이콘 18(상자 24) · 단추 사이 4 · 구분선 좌우 8
            assert_eq!((l.toolbar_h, l.toolbar_icon, l.toolbar_gap, l.toolbar_sep_x), (36.0, 18.0, 4.0, 8.0));
            assert!(l.toolbar_h > l.bar_h && l.toolbar_h < l.activity_w, "제목 표시줄·탭 줄보다 크고 활동 바 폭보다 작다");
            assert!(l.toolbar_h - l.toolbar_icon / 0.75 >= 12.0, "단추 상자 위·아래 6px 여유");
            assert_eq!(sep_len(px(l.toolbar_h)), px(18.0));
        }
    }

    #[test]
    fn 확대하면_비례해서_커지고_정수다() {
        let m = &tokens(Mode::Dark).metrics.size;
        let base = Layout::for_fonts(13.0, 12.0, m);
        let big = Layout::for_fonts(16.0, 16.0 * 12.0 / 13.0, m);
        let small = Layout::for_fonts(10.0, 10.0 * 12.0 / 13.0, m);
        assert!(big.bar_h > base.bar_h && big.row_h > base.row_h && big.icon_large > base.icon_large);
        assert!(small.bar_h < base.bar_h && small.row_h < base.row_h);
        for l in [base, big, small] {
            for v in [l.bar_h, l.subbar_h, l.footer_h, l.status_h, l.row_h, l.icon_small, l.icon_medium, l.gap_icon, l.search_w, l.chip_h, l.badge_h] {
                assert_eq!(v, v.round(), "{l:?}");
            }
            // 위계는 확대·축소에도 그대로다
            assert!(l.bar_h > l.subbar_h && l.subbar_h > l.footer_h && l.footer_h > l.row_h);
            assert_eq!(l.status_h, l.subbar_h, "상태 표시줄 = 하위 도구 줄 높이");
            assert!(l.subbar_h > l.chip_h && l.chip_h > l.badge_h, "칩은 도구 줄 안, 배지는 칩보다 낮다: {l:?}");
            assert!(l.icon_large >= l.icon_medium && l.icon_medium >= l.icon_small);
        }
        // 목록 행은 탐색기 규칙(작은 글씨 × 1.8 반올림)과 같다
        for small_px in [10.0_f32, 11.0, 12.0, 13.0, 14.0, 16.0] {
            let l = Layout::for_fonts(small_px * 13.0 / 12.0, small_px, m);
            assert!((l.row_h - (small_px * 1.8).round()).abs() <= 1.0, "{small_px}: {}", l.row_h);
        }
    }

    /// 테마 JSON 의 크기 토큰이 화면의 실제 값과 같다(2026-10-25: Islands 원본 40 그대로였던 어긋남 해소).
    #[test]
    fn 크기_토큰이_실제_화면_값과_같다() {
        for mode in Mode::ALL {
            let m = &tokens(mode).metrics.size;
            assert_eq!(m.toolbar_height, 32.0);
            assert_eq!(m.subbar_height, 28.0);
            assert_eq!(m.statusbar_height, 24.0);
            assert_eq!(m.tab_height, 30.0);
            assert_eq!(px(m.title_bar_height), gpui_kit::component::TITLE_BAR_HEIGHT, "포크 TitleBar 높이");
            assert_eq!(m.row_height_compact, 22.0);
            assert_eq!(m.control_height, 28.0);
        }
    }
}
