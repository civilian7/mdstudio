//! 토큰 모델. `themes/islands-*.json`(gen_theme.py 생성)의 구조를 그대로 옮긴 타입이다.
//!
//! 색 토큰 구조체는 `tokens!` 매크로로 만든다. 필드가 JSON 과 하나라도 어긋나면
//! (`deny_unknown_fields` + 필수 필드) 읽기가 실패하므로 생성기와 모델이 항상 맞물린다.
//! 이 파일의 `tokens!` 목록은 JSON 의 키와 같은 순서다.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::color::Color;

/// 색 토큰만 가진 구조체를 정의한다. `collect` 는 `경로.필드` 이름과 색을 모아 준다(시험·점검용).
macro_rules! tokens {
    ($(#[$meta:meta])* $name:ident { $($field:ident),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            $(pub $field: Color,)+
        }

        impl $name {
            pub(crate) fn collect(&self, prefix: &str, out: &mut Vec<(String, Color)>) {
                $(out.push((format!("{prefix}.{}", stringify!($field)), self.$field));)+
            }
        }
    };
}

tokens! {
    /// 면(Islands 의 깊이 층). window 는 섬 사이 틈과 주 창 바탕, panel 이 섬 안쪽이다.
    SemanticSurface {
        window,
        window_alt,
        panel,
        panel_alt,
        panel_inline,
        editor,
        popup,
        raised,
        input,
        feedback
    }
}

tokens! {
    /// 테두리와 구분선.
    SemanticBorder {
        window,
        panel,
        panel_inline,
        editor,
        popup,
        control,
        control_disabled,
        control_raised,
        divider
    }
}

tokens! {
    /// 글자색 단계.
    SemanticText {
        primary,
        muted,
        secondary,
        disabled,
        on_accent,
        link
    }
}

tokens! {
    /// 브랜드 강조색.
    SemanticAccent {
        brand,
        brand_border,
        brand_soft,
        brand_soft_border,
        brand_hover,
        neutral
    }
}

tokens! {
    /// 선택·호버 바탕.
    SemanticSelection {
        active,
        active_muted,
        inactive,
        hover,
        text
    }
}

tokens! {
    /// 호버·눌림 때 위에 덮는 반투명색.
    SemanticOverlay {
        hover,
        pressed,
        border
    }
}

tokens! {
    /// 포커스 표시.
    SemanticFocus {
        ring
    }
}

tokens! {
    /// 아이콘 색.
    SemanticIcon {
        default,
        disabled,
        on_accent
    }
}

tokens! {
    /// 주 창.
    ComponentWindow {
        bg,
        border,
        island_border
    }
}

tokens! {
    /// 도구 모음.
    ComponentToolbar {
        bg,
        separator,
        button_hover,
        button_pressed,
        selected_bg,
        selected_hover_bg,
        run_bg,
        stop_bg
    }
}

tokens! {
    /// 탭.
    ComponentTab {
        bg,
        hover_bg,
        selected_bg,
        selected_border,
        selected_bg_inactive,
        selected_border_inactive,
        under_border,
        fg,
        fg_muted
    }
}

tokens! {
    /// 도구 창(좌우하 패널).
    ComponentToolWindow {
        bg,
        header_border,
        stripe_bg,
        button_fg,
        button_selected_fg,
        button_selected_bg
    }
}

tokens! {
    /// 상태 표시줄.
    ComponentStatusbar {
        bg,
        fg,
        hover_fg,
        hover_bg
    }
}

tokens! {
    /// 트리. `kind_*_fg/bg` = 레퍼런스 항목 종류 칩(영문자 한 글자, 불투명 바탕, 대비 4.5:1 이상).
    ComponentTree {
        bg,
        fg,
        hover_bg,
        selection_bg,
        selection_bg_inactive,
        indent_guide,
        file_sql,
        file_script,
        file_json,
        file_table,
        file_image,
        file_database,
        file_pdf,
        kind_function_fg,
        kind_function_bg,
        kind_method_fg,
        kind_method_bg,
        kind_type_fg,
        kind_type_bg,
        kind_keyword_fg,
        kind_keyword_bg,
        kind_value_fg,
        kind_value_bg,
        kind_other_fg,
        kind_other_bg
    }
}

tokens! {
    /// 목록.
    ComponentList {
        bg,
        fg,
        hover_bg,
        selection_bg,
        selection_fg
    }
}

tokens! {
    /// 그리드(표). pending_* 는 제출 전 변경 셀.
    ComponentGrid {
        bg,
        fg,
        header_bg,
        header_fg,
        header_border,
        line,
        stripe,
        hover_bg,
        selection_bg,
        selection_bg_inactive,
        selection_fg,
        null_fg,
        pending_edit_bg,
        pending_insert_bg,
        pending_delete_bg,
        pending_edit_border
    }
}

tokens! {
    /// ERD 다이어그램 캔버스.
    ComponentDiagram {
        bg,
        grid,
        entity_bg,
        header_bg,
        border,
        edge,
        highlight,
        key,
        area_bg,
        note_bg
    }
}

tokens! {
    /// 팝업.
    ComponentPopup {
        bg,
        border,
        separator
    }
}

tokens! {
    /// 메뉴. `keycap_*` = 단축키 키캡(키마다 상자, 메뉴·명령 팔레트·툴팁·단축키 설정 공용).
    ComponentMenu {
        bg,
        border,
        separator,
        hover_bg,
        fg,
        fg_disabled,
        keycap_bg,
        keycap_border,
        keycap_fg
    }
}

tokens! {
    /// 툴팁.
    ComponentTooltip {
        bg,
        border,
        fg,
        fg_muted
    }
}

tokens! {
    /// 버튼. primary 는 브랜드색 채움.
    ComponentButton {
        bg,
        border,
        fg,
        hover_bg,
        pressed_bg,
        primary_bg,
        primary_border,
        primary_fg,
        primary_hover_bg
    }
}

tokens! {
    /// 입력 필드.
    ComponentInput {
        bg,
        fg,
        border,
        border_focus,
        border_error,
        border_warning,
        placeholder,
        bg_disabled,
        fg_disabled
    }
}

tokens! {
    /// 스크롤바.
    ComponentScrollbar {
        thumb,
        thumb_hover,
        track
    }
}

tokens! {
    /// 분할선.
    ComponentSplitter {
        bg
    }
}

tokens! {
    /// 토글 스위치.
    ComponentToggle {
        on_bg,
        off_bg,
        on_notch,
        off_notch
    }
}

tokens! {
    /// 진행 막대.
    ComponentProgress {
        bar,
        track
    }
}

tokens! {
    /// 상태 하나의 색 묶음. fg 는 글자, bg/border 는 알림 바탕과 테두리, solid 는 채움 버튼 색.
    StatusColors {
        fg,
        bg,
        border,
        solid,
        solid_hover
    }
}

tokens! {
    /// 에디터 색(`syntax` 는 따로 있다).
    Editor {
        bg,
        fg,
        caret,
        caret_row_bg,
        selection_bg,
        selection_fg,
        selection_bg_inactive,
        line_number,
        line_number_active,
        gutter_bg,
        indent_guide,
        indent_guide_active,
        whitespace,
        match_brace_bg,
        search_match_bg,
        identifier_highlight_bg,
        error_underline,
        warning_underline,
        warning_marker,
        inlay_bg,
        inlay_fg,
        console_bg,
        bookmark_bg,
        bookmark_fg,
        bookmark_stripe
    }
}

/// 상태 4종(성공·경고·오류·정보)의 색 묶음.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Status {
    pub success: StatusColors,
    pub warning: StatusColors,
    pub error: StatusColors,
    pub info: StatusColors,
}

impl Status {
    pub(crate) fn collect(&self, prefix: &str, out: &mut Vec<(String, Color)>) {
        self.success.collect(&format!("{prefix}.success"), out);
        self.warning.collect(&format!("{prefix}.warning"), out);
        self.error.collect(&format!("{prefix}.error"), out);
        self.info.collect(&format!("{prefix}.info"), out);
    }
}

/// 의미 토큰: 화면 전체가 공유하는 면, 테두리, 글자, 강조, 상태, 선택.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Semantic {
    pub surface: SemanticSurface,
    pub border: SemanticBorder,
    pub text: SemanticText,
    pub accent: SemanticAccent,
    pub selection: SemanticSelection,
    pub overlay: SemanticOverlay,
    pub focus: SemanticFocus,
    pub icon: SemanticIcon,
    pub status: Status,
}

impl Semantic {
    pub(crate) fn collect(&self, prefix: &str, out: &mut Vec<(String, Color)>) {
        self.surface.collect(&format!("{prefix}.surface"), out);
        self.border.collect(&format!("{prefix}.border"), out);
        self.text.collect(&format!("{prefix}.text"), out);
        self.accent.collect(&format!("{prefix}.accent"), out);
        self.selection.collect(&format!("{prefix}.selection"), out);
        self.overlay.collect(&format!("{prefix}.overlay"), out);
        self.focus.collect(&format!("{prefix}.focus"), out);
        self.icon.collect(&format!("{prefix}.icon"), out);
        self.status.collect(&format!("{prefix}.status"), out);
    }
}

/// 컴포넌트 토큰: 위젯별 색.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    pub window: ComponentWindow,
    pub toolbar: ComponentToolbar,
    pub tab: ComponentTab,
    pub tool_window: ComponentToolWindow,
    pub statusbar: ComponentStatusbar,
    pub tree: ComponentTree,
    pub list: ComponentList,
    pub grid: ComponentGrid,
    pub popup: ComponentPopup,
    pub menu: ComponentMenu,
    pub tooltip: ComponentTooltip,
    pub button: ComponentButton,
    pub input: ComponentInput,
    pub scrollbar: ComponentScrollbar,
    pub splitter: ComponentSplitter,
    pub toggle: ComponentToggle,
    pub progress: ComponentProgress,
    pub diagram: ComponentDiagram,
}

impl Component {
    pub(crate) fn collect(&self, prefix: &str, out: &mut Vec<(String, Color)>) {
        self.window.collect(&format!("{prefix}.window"), out);
        self.toolbar.collect(&format!("{prefix}.toolbar"), out);
        self.tab.collect(&format!("{prefix}.tab"), out);
        self.tool_window.collect(&format!("{prefix}.tool_window"), out);
        self.statusbar.collect(&format!("{prefix}.statusbar"), out);
        self.tree.collect(&format!("{prefix}.tree"), out);
        self.list.collect(&format!("{prefix}.list"), out);
        self.grid.collect(&format!("{prefix}.grid"), out);
        self.popup.collect(&format!("{prefix}.popup"), out);
        self.menu.collect(&format!("{prefix}.menu"), out);
        self.tooltip.collect(&format!("{prefix}.tooltip"), out);
        self.button.collect(&format!("{prefix}.button"), out);
        self.input.collect(&format!("{prefix}.input"), out);
        self.scrollbar.collect(&format!("{prefix}.scrollbar"), out);
        self.splitter.collect(&format!("{prefix}.splitter"), out);
        self.toggle.collect(&format!("{prefix}.toggle"), out);
        self.progress.collect(&format!("{prefix}.progress"), out);
        self.diagram.collect(&format!("{prefix}.diagram"), out);
    }
}

/// 구문 강조 한 항목: 색과 굵기·기울임.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyntaxStyle {
    pub color: Color,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
}

/// SQL 편집에 필요한 구문 색. 에디터 연결은 [`crate::highlight_theme_json`]을 본다.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Syntax {
    pub keyword: SyntaxStyle,
    pub string: SyntaxStyle,
    pub string_escape: SyntaxStyle,
    pub number: SyntaxStyle,
    pub comment: SyntaxStyle,
    pub doc_comment: SyntaxStyle,
    pub identifier: SyntaxStyle,
    pub function: SyntaxStyle,
    pub r#type: SyntaxStyle,
    pub table: SyntaxStyle,
    pub column: SyntaxStyle,
    pub constant: SyntaxStyle,
    pub operator: SyntaxStyle,
    pub punctuation: SyntaxStyle,
    pub parameter: SyntaxStyle,
    pub attribute: SyntaxStyle,
    pub error: SyntaxStyle,
}

impl Syntax {
    pub(crate) fn collect(&self, prefix: &str, out: &mut Vec<(String, Color)>) {
        let all = [
            ("keyword", self.keyword),
            ("string", self.string),
            ("string_escape", self.string_escape),
            ("number", self.number),
            ("comment", self.comment),
            ("doc_comment", self.doc_comment),
            ("identifier", self.identifier),
            ("function", self.function),
            ("type", self.r#type),
            ("table", self.table),
            ("column", self.column),
            ("constant", self.constant),
            ("operator", self.operator),
            ("punctuation", self.punctuation),
            ("parameter", self.parameter),
            ("attribute", self.attribute),
            ("error", self.error),
        ];
        for (name, style) in all {
            out.push((format!("{prefix}.{name}"), style.color));
        }
    }
}

/// 글꼴 제안과 크기(px).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FontMetrics {
    /// 화면 글꼴 후보. 앞에서부터 설치된 첫 글꼴을 쓴다.
    pub ui_families: Vec<String>,
    /// 고정폭 글꼴 후보.
    pub mono_families: Vec<String>,
    pub ui_size: f32,
    pub small_size: f32,
    pub mono_size: f32,
}

/// 모서리 반경(px).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RadiusMetrics {
    pub control: f32,
    pub compact: f32,
    pub tab: f32,
    pub tooltip: f32,
    pub banner: f32,
    /// 섬(패널) 모서리.
    pub panel: f32,
}

/// 간격(px).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpacingMetrics {
    /// 섬 사이 틈.
    pub island_gap: f32,
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
}

/// 행·컨트롤 높이(px, UI 글꼴 13px 기준 값).
///
/// 앱은 이 값을 직접 쓰지 않고 [`crate::layout`]의 함수(UI 글꼴에 비례, 확대·축소를 따름)로 읽는다.
/// `control_height_compact`·`row_height`·`tree_row_height`는 Islands 원본 참고용이다(앱이 읽지 않음).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizeMetrics {
    /// 입력란이 든 표 행(디자이너): [`crate::layout::control_row_h`].
    pub control_height: f32,
    pub control_height_compact: f32,
    pub row_height: f32,
    /// 목록 행(작은 글씨 12px 기준): [`crate::layout::row_h`].
    pub row_height_compact: f32,
    pub tree_row_height: f32,
    /// 문서 탭: [`crate::layout::tab_h`].
    pub tab_height: f32,
    /// 제목 표시줄(포크 `TitleBar` 고정 34px와 같다).
    pub title_bar_height: f32,
    /// 결과 푸터: [`crate::layout::footer_h`]. (상태 표시줄은 `subbar_height`를 따른다: [`crate::layout::status_h`].)
    pub statusbar_height: f32,
    /// 주 도구 모음·도구 창 머리 줄·편집기 머리 줄: [`crate::layout::bar_h`].
    pub toolbar_height: f32,
    /// 패널 안 하위 도구 모음·패널 머리 줄: [`crate::layout::subbar_h`].
    pub subbar_height: f32,
}

/// 치수 토큰.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metrics {
    pub font: FontMetrics,
    pub radius: RadiusMetrics,
    pub spacing: SpacingMetrics,
    pub size: SizeMetrics,
}

/// 생성 정보.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Meta {
    pub name: String,
    pub mode: String,
    pub source: String,
    pub source_commit: String,
    pub generator: String,
}

/// 테마 한 벌의 전체 토큰. 원색 팔레트 → 의미 → 컴포넌트 3단에 에디터·구문·치수가 붙는다.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tokens {
    pub meta: Meta,
    /// 이름 있는 원색(`gray-30`, `blue-80`, `white`, `transparent-white-20` …).
    pub palette: BTreeMap<String, Color>,
    pub semantic: Semantic,
    pub component: Component,
    pub editor: Editor,
    pub syntax: Syntax,
    pub metrics: Metrics,
    /// 토큰 경로 → 출처 설명(`colors:`/`ui:`/`scheme:` 는 JetBrains 소스 키, `ours` 는 우리 값).
    pub sources: BTreeMap<String, String>,
}

impl Tokens {
    /// 의미·컴포넌트·에디터·구문의 모든 색을 `경로` 와 함께 모은다(팔레트 제외).
    pub fn colors(&self) -> Vec<(String, Color)> {
        let mut out = Vec::new();
        self.semantic.collect("semantic", &mut out);
        self.component.collect("component", &mut out);
        self.editor.collect("editor", &mut out);
        self.syntax.collect("syntax", &mut out);
        out
    }

    /// 팔레트에서 이름으로 색을 찾는다.
    pub fn palette_color(&self, name: &str) -> Option<Color> {
        self.palette.get(name).copied()
    }

    /// 어두운 테마인지.
    pub fn is_dark(&self) -> bool {
        self.meta.mode == "dark"
    }
}
