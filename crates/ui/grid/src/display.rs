//! 그리드 표시 설정(앱 설정 `[grid]`, 도구 > 설정... '그리드' 쪽). 모든 그리드가 함께 쓰는 GPUI 전역 하나다.
//!
//! - NULL 표시 글(`<null>` 기본)과 NULL 칸 배경(기본 끔), 교대 행 색(기본 켬)
//! - 셀 글꼴: 고정폭(편집기 글꼴, 기본) 또는 UI 글꼴. 크기는 둘 다 편집기 글꼴 크기(확대·축소를 따른다)
//! - 숫자 자동 서식(기본 켬, [`crate::AutoNumber`]): 천 단위 쉼표 + 열마다 같은 소수 자릿수. 끄면 원본 그대로. 열 사용자 서식이 앞선다.
//! - Enter: 셀 편집 시작(기본, F2 와 같음) 또는 아래 셀로. 편집기 안 Enter(확정 + 아래)는 그대로다.
//! - 표시 시간대(기본 KST, [`crate::timezone`]): 시간대 있는 값만 그 시간대 시각으로 보인다(값은 원본).
//!
//! 앱이 값을 바꾸면 [`set_display`]가 모든 창을 다시 그린다. 걸지 않으면 기본값이다.

use gpui_kit::{App, Global, SharedString};

/// Enter 키 동작(편집기 밖).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EnterAction {
    /// 커서 셀 편집 시작(F2 와 같음).
    #[default]
    Edit,
    /// 아래 셀로(편집은 F2).
    MoveDown,
}

/// 셀 글꼴.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CellFont {
    /// 고정폭(편집기 글꼴).
    #[default]
    Mono,
    /// UI 글꼴.
    Ui,
}

/// 그리드 표시 설정.
#[derive(Clone, Debug, PartialEq)]
pub struct GridDisplay {
    /// NULL 칸에 보일 글. 빈 글이면 빈칸(복사·내보내기 값은 그대로 NULL).
    pub null_text: SharedString,
    /// NULL 칸 배경을 옅게 칠한다.
    pub null_background: bool,
    /// 홀수 행 줄무늬.
    pub striped: bool,
    pub font: CellFont,
    pub enter: EnterAction,
    /// 숫자 자동 서식(열 사용자 서식이 없을 때).
    pub auto_numbers: bool,
    /// 새 그리드의 푸터(합계 줄) 기본 보임(기본 끔). 그리드마다 [`crate::DataGrid::set_totals_visible`]로 바꾼다.
    pub footer: bool,
    /// 새 그리드의 행 번호 칸 기본 보임(기본 켬).
    pub row_numbers: bool,
    /// 새 그리드의 그룹 막대 항상 보이기(기본 끔 = 그룹이 있거나 머리글을 끄는 동안만).
    pub group_bar_always: bool,
    /// 시간대 있는 값(`DateTimeTz`)을 보일 시간대(기본 KST, [`crate::timezone`]). 표시·오프셋 없는 입력에만 쓴다.
    pub time_zone: crate::timezone::TimeZoneSetting,
}

impl Default for GridDisplay {
    fn default() -> Self {
        Self {
            null_text: SharedString::new_static(crate::NULL_TEXT),
            null_background: false,
            striped: true,
            font: CellFont::Mono,
            enter: EnterAction::Edit,
            auto_numbers: true,
            footer: false,
            row_numbers: true,
            group_bar_always: false,
            time_zone: crate::timezone::TimeZoneSetting::default(),
        }
    }
}

struct DisplayGlobal(GridDisplay);
impl Global for DisplayGlobal {}

/// 지금 표시 설정(건 적이 없으면 기본값).
pub fn display(cx: &App) -> GridDisplay {
    cx.try_global::<DisplayGlobal>().map(|g| g.0.clone()).unwrap_or_default()
}

/// 표시 설정을 바꾸고 모든 창을 다시 그린다. 같은 값이면 아무 일도 하지 않는다.
pub fn set_display(cx: &mut App, d: GridDisplay) {
    if cx.try_global::<DisplayGlobal>().is_some_and(|g| g.0 == d) {
        return;
    }
    cx.set_global(DisplayGlobal(d));
    cx.refresh_windows();
}

/// 셀 글꼴 이름(설정에 따라 고정폭 또는 UI 글꼴).
pub(crate) fn cell_font_family(cx: &App) -> SharedString {
    use gpui_kit::component::ActiveTheme as _;
    let theme = cx.theme();
    match display(cx).font {
        CellFont::Mono => theme.mono_font_family.clone(),
        CellFont::Ui => theme.font_family.clone(),
    }
}

/// 푸터 집계 이름(앱이 언어에 맞게 건다, 그리는 때마다 부른다). 걸지 않으면 영어 이름.
pub type FooterLabeler = std::rc::Rc<dyn Fn(crate::FooterAgg) -> SharedString>;

struct FooterLabelsGlobal(FooterLabeler);
impl Global for FooterLabelsGlobal {}

/// 푸터 칸 집계 이름을 정한다(예: `합계`·`평균`). 언어가 바뀌면 그리는 때 새 이름을 쓴다(함수가 지금 언어를 읽는다).
pub fn set_footer_labels(cx: &mut App, f: FooterLabeler) {
    cx.set_global(FooterLabelsGlobal(f));
}

/// 지금 푸터 집계 이름.
pub(crate) fn footer_label(cx: &App, agg: crate::FooterAgg) -> SharedString {
    match cx.try_global::<FooterLabelsGlobal>() {
        Some(g) => (g.0)(agg),
        None => SharedString::new_static(agg.default_label()),
    }
}

/// 빈 그룹 막대 안내 글(앱이 언어에 맞게 건다, 그리는 때마다 부른다). 걸지 않으면 영어.
pub type TextFn = std::rc::Rc<dyn Fn() -> SharedString>;

struct GroupBarHintGlobal(TextFn);
impl Global for GroupBarHintGlobal {}

/// 그룹 막대를 늘 보일 때 그룹이 없으면 보일 안내 글(예: "머리글을 여기로 끌어 그룹화").
pub fn set_group_bar_hint(cx: &mut App, f: TextFn) {
    cx.set_global(GroupBarHintGlobal(f));
}

pub(crate) fn group_bar_hint(cx: &App) -> SharedString {
    match cx.try_global::<GroupBarHintGlobal>() {
        Some(g) => (g.0)(),
        None => SharedString::new_static("Drag a column header here to group by it"),
    }
}

#[cfg(test)]
mod tests {
    use super::GridDisplay;

    #[::core::prelude::v1::test]
    fn view_part_defaults_match_old_behavior() {
        let d = GridDisplay::default();
        assert_eq!((d.footer, d.row_numbers, d.group_bar_always, d.striped), (false, true, false, true), "푸터 끔·행 번호 켬·그룹 막대 자동·교대 행 색 켬");
    }
}
