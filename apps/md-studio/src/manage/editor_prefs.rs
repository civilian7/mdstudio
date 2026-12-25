//! `[editor]` 소스 편집기 표시 설정(원본 `Settings.Ui` 「소스 편집기 › 표시」: 줄 번호·접기 여백, 들여쓰기 안내선).
//! 설정 대화상자 「편집기」 쪽이 고치고, 새 탭은 만들 때(`tab.rs make_editor`), 열린 탭은 [`apply_all`] 로 바로 건다.
//!
//! 묶음 N 이 더한 칸(설정 「미리보기·완성」 쪽 `look_prefs.rs` 가 고친다):
//! 줄 간격·오른쪽 안내선·현재 줄 강조·찾은 글 색(포크 `lumi_editor_look.rs`)·마크다운 린트·실시간 미리보기 모드(`live_preview.rs`,
//! 2026-11-06 지웠다가 2026-11-08 되살림 — `[editor] live_preview` 키를 다시 읽는다).

use gpui_kit::component::{Sizable as _, button::Button, h_flex, menu::{DropdownMenu as _, PopupMenuItem}};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::LabelWidth;
use serde::{Deserialize, Serialize};

/// 찾은 글 색(`[editor] search_color`): 테마 기본(흐린 선택색) 또는 고른 색.
#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SearchColor {
    #[default]
    Theme,
    Yellow,
    Orange,
    Green,
    Blue,
}

impl SearchColor {
    pub const ALL: [SearchColor; 5] = [SearchColor::Theme, SearchColor::Yellow, SearchColor::Orange, SearchColor::Green, SearchColor::Blue];

    fn key(self) -> &'static str {
        match self {
            SearchColor::Theme => "mdlook.search.theme",
            SearchColor::Yellow => "mdlook.search.yellow",
            SearchColor::Orange => "mdlook.search.orange",
            SearchColor::Green => "mdlook.search.green",
            SearchColor::Blue => "mdlook.search.blue",
        }
    }

    /// 칠할 색(반투명 — 글자가 비쳐야 한다). 테마 기본이면 `None`.
    pub fn color(self) -> Option<Hsla> {
        let c = match self {
            SearchColor::Theme => return None,
            SearchColor::Yellow => 0xF5C518,
            SearchColor::Orange => 0xFF8C1A,
            SearchColor::Green => 0x3FB950,
            SearchColor::Blue => 0x4C8DFF,
        };
        Some(Hsla::from(rgb(c)).opacity(0.38))
    }

    /// 지금 일치 칠 색 — 다른 일치보다 짙게(글자가 비치게 반투명). 테마 기본이면 `None`(선택색).
    pub fn current_color(self) -> Option<Hsla> {
        self.color().map(|c| Hsla { a: 0.62, ..c })
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct EditorPrefs {
    /// 줄 번호 표시(원본 `view.lineNumbers`, 기본 켬).
    pub line_numbers: bool,
    /// 접기 여백 표시(원본 `view.codeFolding`, 기본 켬). 끄면 접힌 곳도 모두 펴진다.
    pub folding: bool,
    /// 들여쓰기 안내선(원본에 없던 것 — 포크 편집기 기능, 기본 켬).
    pub indent_guides: bool,
    /// 줄 간격(글자 크기의 배수, 1.0~3.0, 기본 1.5 = 포크 편집기 기본). 원본 「줄 간격」.
    pub line_spacing: f32,
    /// 오른쪽 안내선 칸(0 = 없음). 원본 「오른쪽 안내선」.
    pub margin_column: usize,
    /// 커서 줄 강조(기본 켬). 원본 「커서 줄 강조」.
    pub active_line: bool,
    /// 찾은 글 색. 원본 「찾은 텍스트 강조 색」.
    pub search_color: SearchColor,
    /// 지금 일치(찾기에서 고른 하나)의 색(원본 `findCurrentColor`). 테마 기본 = 선택색(예전과 같다).
    pub search_current_color: SearchColor,
    /// 마크다운 린트(기본 켬): 편집기 진단(밑줄·거터·스크롤바·카드)과 아래 「문제」 창. 원본 「마크다운 린트」.
    pub lint: bool,
    /// 실시간 미리보기 모드(편집기만 보기일 때 소스 안에서 표기 감추기·꾸밈·표/수식/그림, 기본 끔). 원본 「실시간 미리보기」.
    pub live_preview: bool,
    /// 마지막에 적용한 편집기 단축키 배치 ID(`default`·`visualstudio`·`borland`·`jetbrains`, 빈 글 = 고른 적 없음). 8차 F —
    /// 원본 `EditorKeymap` 이름 저장. 키 자체는 `keymap.toml` 차이로 남고 이것은 이름표(표시·다음에 열 때 고른 칸)다.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub keymap_preset: String,
}

impl Default for EditorPrefs {
    fn default() -> Self {
        Self {
            line_numbers: true,
            folding: true,
            indent_guides: true,
            line_spacing: 1.5,
            margin_column: 0,
            active_line: true,
            search_color: SearchColor::Theme,
            search_current_color: SearchColor::Theme,
            lint: true,
            live_preview: false,
            keymap_preset: String::new(),
        }
    }
}

/// 지금 값.
pub(crate) fn current(cx: &App) -> EditorPrefs {
    lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.editor.clone()).unwrap_or_default()
}

/// `[editor]` 고치기.
pub(crate) fn update(cx: &mut App, f: impl FnOnce(&mut EditorPrefs)) {
    let mut f = Some(f);
    lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| {
        if let Some(f) = f.take() {
            f(&mut p.editor);
        }
    });
}

/// 줄 간격(편집기 그리기 `tab.rs` 가 쓴다, 1.0~3.0 로 묶음).
pub(crate) fn line_spacing(cx: &App) -> f32 {
    let v = current(cx).line_spacing;
    if v.is_finite() { v.clamp(1.0, 3.0) } else { 1.5 }
}

/// 마크다운 린트를 켰는가(편집기 진단·문제 창).
pub(crate) fn lint_on(cx: &App) -> bool {
    current(cx).lint
}

/// 편집기 하나에 묶음 N 모양(안내선·현재 줄·찾은 글 색)을 건다.
pub(crate) fn apply_look(editor: &Entity<gpui_kit::component::input::EditorState>, e: &EditorPrefs, cx: &mut App) {
    let (margin, active, search, current) = (e.margin_column, e.active_line, e.search_color.color(), e.search_current_color.current_color());
    // 행 번호는 1·5·10…만 숫자, 나머지는 점. 현재 줄은 늘 숫자(SQLStudio 와 같은 규칙)
    let active_number = lumi_theme::hsla(lumi_theme::tokens(lumi_shell::current_theme(cx)).editor.line_number_active);
    // 거터는 본문보다 한 단계 진하게(라이트: 어둡게, 다크: 더 어둡게), 줄 번호 칸은 좁게
    use gpui_kit::component::ActiveTheme as _;
    let bg = cx.theme().background;
    let gutter = Hsla { l: bg.l * if cx.theme().is_dark() { 0.8 } else { 0.95 }, ..bg };
    editor.update(cx, |s, cx| {
        s.set_gutter_background(Some(gutter), cx);
        s.set_compact_gutter(true, cx);
        // 글을 고른 채 여는 글자(백틱·`*`·`_`·`~`·따옴표·괄호)를 치면 감싼다(같은 글자를 또 치면 한 겹 더 — 백틱 둘 = ``코드``)
        s.set_surround_pairs(
            [('`', "`"), ('*', "*"), ('_', "_"), ('~', "~"), ('"', "\""), ('\'', "'"), ('(', ")"), ('[', "]"), ('{', "}"), ('<', ">")]
                .into_iter()
                .map(|(c, e)| (c, e.to_string()))
                .collect(),
        );
        s.set_min_line_number_digits(Some(5), cx); // 문서를 읽어 줄 수가 늘어도 거터 너비가 변하지 않게 5자리 고정
        s.set_line_number_interval(Some(5), cx);
        s.set_active_line_number_color(Some(active_number), cx);
        s.set_margin_guide((margin > 0).then_some(margin), cx);
        s.set_active_line_highlight(active, cx);
        s.set_search_match_color(search, cx);
        s.set_search_current_color(current, cx);
    });
}

/// 테마(다크↔라이트)가 바뀌면 열린 편집기의 거터 색을 다시 건다(거터 색은 테마 바탕에서 계산해 편집기에 걸어 두는 값이라
/// 걸어 둔 채로는 새 테마 바탕과 어긋난다).
pub(crate) fn watch_theme(cx: &mut App) {
    cx.observe_global::<gpui_kit::component::Theme>(|cx| apply_all(cx)).detach();
}

/// 열린 탭 모두에 건다.
pub(crate) fn apply_all(cx: &mut App) {
    let e = current(cx);
    crate::with_window(cx, move |window, cx| {
        let Some(area) = crate::area::AreaHandle::get(cx) else { return };
        let editors: Vec<_> = area.read(cx).tabs().iter().map(|t| t.read(cx).editor().clone()).collect();
        for ed in editors {
            ed.update(cx, |s, cx| {
                s.set_line_number(e.line_numbers, window, cx);
                s.set_folding(e.folding, window, cx);
                s.set_indent_guides(e.indent_guides, window, cx);
            });
            apply_look(&ed, &e, cx);
        }
        // 마크다운 린트를 켜고 끈 것을 바로 반영(편집기 진단을 다시 검사)
        crate::lint_marks::relint_all(cx);
        crate::live_preview::refresh_all(cx);
        crate::live_blocks::refresh_all(cx);
        // 괘선 줄 높이(줄 간격·글꼴에 달렸다)
        crate::box_lines::refresh_all(cx);
        // 줄 간격은 그릴 때 읽는다
        area.update(cx, |_, cx| cx.notify());
        for t in area.read(cx).tabs().to_vec() {
            t.update(cx, |_, cx| cx.notify());
        }
    });
}

fn pick_button<T: Copy + PartialEq + 'static>(
    id: &'static str,
    label: SharedString,
    current: T,
    choices: Vec<(T, SharedString)>,
    set: fn(&mut App, T),
    cx: &App,
) -> Div {
    let shown = choices.iter().find(|(v, _)| *v == current).map(|(_, l)| l.clone()).unwrap_or_default();
    h_flex().gap_2().child(div().w(LabelWidth::Long.px(cx)).flex_none().child(label)).child(
        div().w(LabelWidth::Long.px(cx)).flex_none().child(Button::new(id).small().outline().w_full().label(shown).dropdown_caret(true).dropdown_menu(move |mut m, _, _| {
            for (v, text) in choices.clone() {
                m = m.item(PopupMenuItem::new(text).checked(v == current).on_click(move |_, _, cx| set(cx, v)));
            }
            m
        })),
    )
}

/// 설정 줄: 찾은 글 색.
pub(crate) fn search_color_row(cx: &App) -> Div {
    let now = current(cx).search_color;
    pick_button(
        "mdlook-search-color",
        t!("mdlook.editor.search_color").into(),
        now,
        SearchColor::ALL.iter().map(|c| (*c, SharedString::from(t!(c.key())))).collect(),
        |cx, v| {
            update(cx, move |e| e.search_color = v);
            apply_all(cx);
            cx.refresh_windows();
        },
        cx,
    )
}

/// 설정 줄: 지금 일치 색(원본 「현재 일치 색」 `findCurrentColor`).
pub(crate) fn search_current_row(cx: &App) -> Div {
    let now = current(cx).search_current_color;
    pick_button(
        "mdlook-search-current",
        t!("mdlook.editor.search_current").into(),
        now,
        SearchColor::ALL.iter().map(|c| (*c, SharedString::from(t!(c.key())))).collect(),
        |cx, v| {
            update(cx, move |e| e.search_current_color = v);
            apply_all(cx);
            cx.refresh_windows();
        },
        cx,
    )
}

/// 설정 줄: 박스 트리 선 모양(`[editing] box_tree_style`, 원본 「박스 트리 선 모양」).
pub(crate) fn box_tree_row(cx: &App) -> Div {
    let now = lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| md_studio_editing::boxtree::TreeStyle::from_name(&p.editing.box_tree_style)).unwrap_or_default();
    use md_studio_editing::boxtree::TreeStyle;
    pick_button(
        "mdlook-box-tree",
        t!("mdlook.editor.box_tree").into(),
        now,
        vec![(TreeStyle::Line, SharedString::from(t!("mdlook.box_tree.line"))), (TreeStyle::Ascii, SharedString::from(t!("mdlook.box_tree.ascii")))],
        |cx, v| {
            let name = if v == md_studio_editing::boxtree::TreeStyle::Ascii { "ascii" } else { "line" };
            lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| p.editing.box_tree_style = name.to_string());
            cx.refresh_windows();
        },
        cx,
    )
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn defaults_and_partial_toml() {
        let e: EditorPrefs = toml_edit::de::from_str("line_numbers = false\n").unwrap();
        assert_eq!(e, EditorPrefs { line_numbers: false, ..Default::default() });
        let e: EditorPrefs = toml_edit::de::from_str("margin_column = 80\nsearch_color = \"orange\"\nlive_preview = true\n").unwrap();
        assert_eq!((e.margin_column, e.search_color, e.live_preview, e.lint), (80, SearchColor::Orange, true, true));
        assert!(!EditorPrefs::default().live_preview, "기본 끔");
        assert!(SearchColor::Theme.color().is_none() && SearchColor::Green.color().is_some());
    }
}
