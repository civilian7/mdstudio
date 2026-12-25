//! 토큰을 gpui-component 테마 체계에 옮긴다.
//!
//! 포크를 고치지 않고 공개 API만 쓴다: 토큰으로 `ThemeConfig`(색 키는 `ThemeConfigColors`의 serde
//! 이름, 구문 색은 `highlight`)를 만들어 `Theme::apply_config`로 설치하고 `Theme::change`로 모드를 바꾼다.
//! `ThemeConfig` 는 JSON 으로 만들어 serde 로 읽는다. 그러면 gpui-component 가 필드를 늘려도 키 이름만
//! 맞으면 이어서 동작한다.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::App;
use gpui_kit::component::highlighter::HighlightTheme;
use gpui_kit::component::{Theme, ThemeConfig, ThemeMode};
use serde_json::{Map, Value, json};

use crate::model::{SyntaxStyle, Tokens};
use crate::{Color, Mode, tokens};

/// 테마 설치 실패.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    /// 만든 설정을 gpui-component 가 읽지 못했다(키 이름 불일치 등 코드 오류).
    #[error("gpui-component 테마 설정으로 변환하지 못했다: {0}")]
    Config(#[from] serde_json::Error),
}

/// 후보 가운데 설치된 첫 글꼴. 없으면 `None`(gpui-component 기본 글꼴을 쓴다).
fn pick_font(candidates: &[String], installed: &[String]) -> Option<String> {
    candidates
        .iter()
        .find(|c| installed.iter().any(|i| i.eq_ignore_ascii_case(c)))
        .cloned()
}

/// 구분선이 바탕과 가져야 할 최소 대비(WCAG 휘도 대비). 1.25:1 선은 화면에서 "안 보인다"는 보고를 받았다(2026-10-29).
pub const DIVIDER_MIN_CONTRAST: f64 = 1.4;

/// 불투명 두 색의 WCAG 2.x 휘도 대비(1 ~ 21).
pub fn contrast_ratio(a: Color, b: Color) -> f64 {
    fn lum(c: Color) -> f64 {
        let ch = |v: u8| {
            let v = v as f64 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
    }
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// 제목 표시줄과 도구 모음 사이 선 색.
///
/// 이 선은 위·아래가 같은 회색(제목 표시줄 바탕 = 도구 모음 바탕)이라 선 하나로만 경계가 보인다. 다른 패널 안 선
/// (`border.control`)은 한쪽이 흰 패널이라 경계가 저절로 보이지만 여기서는 아니다: 라이트 `#D1D3D9` / `#E9EAEE` = 1.25:1 로
/// 사용자가 "선이 안 보인다"고 보고했다(2026-10-29, 실제 화면 캡처에서 선은 그려져 있었다). 그래서 `border.control`이
/// 도구 모음 바탕과 [`DIVIDER_MIN_CONTRAST`] 미만이면 같은 회색 팔레트(`gray-*`)에서 바탕과 반대쪽으로 한 단계씩 나아가
/// 처음 넘는 색을 쓴다(라이트 gray-120 `#C3C5CB` 1.44:1, 다크는 `border.control` `#40434A` 1.49:1 그대로).
pub fn title_divider(t: &Tokens) -> Color {
    let base = t.semantic.border.control;
    let bg = t.component.toolbar.bg;
    if contrast_ratio(base, bg) >= DIVIDER_MIN_CONTRAST {
        return base;
    }
    let base_c = contrast_ratio(base, bg);
    let darker = |c: Color| (c.r as u32 + c.g as u32 + c.b as u32) < (bg.r as u32 + bg.g as u32 + bg.b as u32);
    let mut grays: Vec<(f64, Color)> = t
        .palette
        .iter()
        .filter(|(name, _)| name.starts_with("gray-"))
        .map(|(_, c)| (contrast_ratio(*c, bg), *c))
        .filter(|(cr, c)| darker(*c) == darker(base) && *cr > base_c)
        .collect();
    grays.sort_by(|a, b| a.0.total_cmp(&b.0));
    grays.into_iter().find(|(cr, _)| *cr >= DIVIDER_MIN_CONTRAST).map_or(base, |(_, c)| c)
}

/// 토큰 → gpui-component `ThemeConfigColors` 키·값. 표 하나로 대응을 한눈에 본다.
fn gpui_colors(t: &Tokens) -> Vec<(&'static str, Color)> {
    let s = &t.semantic;
    let c = &t.component;
    let e = &t.editor;
    // 차트·기본 색상환은 소스에 없어 팔레트의 90 단계를 쓴다(우리 선택).
    let pal = |name: &str| t.palette_color(name).unwrap_or(s.accent.brand);
    vec![
        ("background", s.surface.panel),
        ("foreground", s.text.primary),
        ("border", s.border.control),
        ("caret", e.caret),
        ("ring", s.focus.ring),
        ("selection.background", e.selection_bg),
        ("window.border", s.border.window),
        ("drag.border", s.focus.ring),
        ("drop_target.background", s.accent.brand_soft),
        // 호버 바탕(메뉴·목록 항목)은 반투명 덮개라 어떤 면 위에서도 어울린다.
        ("accent.background", s.overlay.hover),
        ("accent.foreground", s.text.primary),
        ("accordion.background", s.surface.panel),
        ("muted.background", s.surface.raised),
        ("muted.foreground", s.text.muted),
        ("popover.background", c.popup.bg),
        ("popover.foreground", s.text.primary),
        ("primary.background", s.accent.brand),
        ("primary.hover.background", s.accent.brand_hover),
        ("primary.active.background", s.accent.brand_hover),
        ("primary.foreground", s.text.on_accent),
        ("secondary.background", s.surface.raised),
        ("secondary.hover.background", s.selection.inactive),
        ("secondary.active.background", s.border.control),
        ("secondary.foreground", s.text.primary),
        ("danger.background", s.status.error.solid),
        ("danger.hover.background", s.status.error.solid_hover),
        ("danger.active.background", s.status.error.solid_hover),
        ("danger.foreground", s.text.on_accent),
        ("success.background", s.status.success.solid),
        ("success.hover.background", s.status.success.solid_hover),
        ("success.active.background", s.status.success.solid_hover),
        ("success.foreground", s.text.on_accent),
        ("warning.background", s.status.warning.solid),
        ("warning.hover.background", s.status.warning.solid_hover),
        ("warning.active.background", s.status.warning.solid_hover),
        ("warning.foreground", s.text.on_accent),
        ("info.background", s.status.info.solid),
        ("info.hover.background", s.status.info.solid_hover),
        ("info.active.background", s.status.info.solid_hover),
        ("info.foreground", s.text.on_accent),
        // 버튼: 기본은 테두리만, primary 는 채움
        ("button.background", c.button.bg),
        ("button.hover.background", c.button.hover_bg),
        ("button.active.background", c.button.pressed_bg),
        ("button.foreground", c.button.fg),
        ("button.primary.background", c.button.primary_bg),
        ("button.primary.hover.background", c.button.primary_hover_bg),
        ("button.primary.active.background", s.accent.brand_hover),
        ("button.primary.foreground", c.button.primary_fg),
        ("input.border", c.input.border),
        ("link", s.text.link),
        ("link.hover", s.text.link),
        ("link.active", s.text.link),
        ("group_box.background", s.surface.panel_inline),
        ("group_box.foreground", s.text.primary),
        ("group_box.title.foreground", s.text.muted),
        // 목록
        ("list.background", s.surface.panel),
        ("list.active.background", c.list.selection_bg),
        ("list.active.border", c.list.selection_bg),
        ("list.even.background", c.grid.stripe),
        ("list.head.background", c.grid.header_bg),
        ("list.hover.background", c.list.hover_bg),
        // 표
        ("table.background", c.grid.bg),
        ("table.active.background", c.grid.selection_bg),
        ("table.active.border", c.grid.selection_bg),
        ("table.even.background", c.grid.stripe),
        ("table.head.background", c.grid.header_bg),
        ("table.head.foreground", c.grid.header_fg),
        ("table.foot.background", c.grid.header_bg),
        ("table.foot.foreground", c.grid.header_fg),
        ("table.hover.background", c.grid.hover_bg),
        ("table.row.border", c.grid.line),
        // 기타 위젯
        ("progress.bar.background", c.progress.bar),
        ("scrollbar.background", c.scrollbar.track),
        ("scrollbar.thumb.background", c.scrollbar.thumb),
        ("scrollbar.thumb.hover.background", c.scrollbar.thumb_hover),
        ("sidebar.background", c.tool_window.bg),
        ("sidebar.foreground", s.text.primary),
        ("sidebar.border", s.border.panel),
        ("sidebar.accent.background", c.tree.selection_bg),
        ("sidebar.accent.foreground", s.text.primary),
        ("sidebar.primary.background", s.accent.brand),
        ("sidebar.primary.foreground", s.text.on_accent),
        ("skeleton.background", s.surface.raised),
        ("slider.background", s.accent.brand),
        ("slider.thumb.background", s.text.on_accent),
        ("switch.background", c.toggle.off_bg),
        ("switch.thumb.background", c.toggle.off_notch),
        ("tab.background", c.tab.bg),
        ("tab.active.background", c.tab.selected_bg),
        ("tab.active.foreground", s.text.primary),
        ("tab.foreground", c.tab.fg_muted),
        ("tab_bar.background", c.tab.bg),
        ("tab_bar.segmented.background", s.surface.raised),
        ("title_bar.background", c.toolbar.bg),
        // 제목 표시줄 아래 선이 제목 표시줄과 도구 모음 사이의 선 하나다(도구 모음 위 선은 없앴다). [`title_divider`] 참고.
        ("title_bar.border", title_divider(t)),
        ("status_bar.background", c.statusbar.bg),
        ("status_bar.border", s.border.divider),
        // 차트와 기본 색상환(우리 선택: 팔레트 90 단계)
        ("chart.1", pal("blue-90")),
        ("chart.2", pal("green-90")),
        ("chart.3", pal("yellow-90")),
        ("chart.4", pal("red-90")),
        ("chart.5", pal("purple-90")),
        ("chart.bullish", pal("green-90")),
        ("chart.bearish", pal("red-90")),
        ("chart.grid", s.border.popup),
        ("base.red", pal("red-90")),
        ("base.green", pal("green-90")),
        ("base.blue", pal("blue-90")),
        ("base.yellow", pal("yellow-90")),
        ("base.magenta", pal("purple-90")),
    ]
}

fn syntax_entry(style: &SyntaxStyle) -> Value {
    let mut m = Map::new();
    m.insert("color".into(), json!(style.color.to_hex()));
    if style.italic {
        m.insert("font_style".into(), json!("italic"));
    }
    if style.bold {
        m.insert("font_weight".into(), json!(700));
    }
    Value::Object(m)
}

/// 구문 색을 gpui-component 하이라이트 이름(tree-sitter 캡처 이름)에 대응시킨 `highlight` JSON.
///
/// SQL 문법(tree-sitter-sequel)은 `@keyword`, `@string`, `@number`, `@comment`, `@function.call`,
/// `@type`, `@variable`, `@operator`, `@punctuation.*`, `@boolean`, `@attribute` 를 쓴다.
/// gpui-component 는 `keyword.operator` 같은 이름을 앞 토막(`keyword`)으로 되돌려 찾는다.
/// `parameter`, `field`, `conditional`, `storageclass` 같은 캡처는 gpui-component 의 이름 목록에
/// 없어서 색이 붙지 않는다(에디터 연결 단계에서 목록 확장 여부를 정한다).
pub fn highlight_theme_json(t: &Tokens) -> Value {
    let y = &t.syntax;
    let e = &t.editor;
    let s = &t.semantic.status;
    let mut syntax = Map::new();
    let mut put = |names: &[&str], style: &SyntaxStyle| {
        for n in names {
            syntax.insert((*n).into(), syntax_entry(style));
        }
    };
    put(&["keyword", "preproc", "tag"], &y.keyword);
    put(&["string", "string.special", "text.literal"], &y.string);
    put(&["string.escape"], &y.string_escape);
    put(&["number"], &y.number);
    put(&["comment"], &y.comment);
    // 포크의 `SyntaxColors::comment_doc` 는 JSON 이름이 `comment_doc` 이다(다른 점 찍힌 이름과 달리 rename 이 없다). 예전에는
    // `comment.doc` 만 넣어 문서 주석(`//!`·`///`·`/** */`)이 전용 색을 못 받고 보통 주석 색으로 떨어졌다(2026-11-11).
    put(&["comment_doc", "comment.doc"], &y.doc_comment);
    put(&["function", "constructor"], &y.function);
    put(&["type", "enum", "variant"], &y.r#type);
    put(&["variable", "primary"], &y.identifier);
    put(&["variable.special"], &y.parameter);
    put(&["property"], &y.column);
    put(&["constant", "boolean"], &y.constant);
    put(&["operator"], &y.operator);
    put(
        &["punctuation", "punctuation.bracket", "punctuation.delimiter", "punctuation.special"],
        &y.punctuation,
    );
    put(&["attribute", "label"], &y.attribute);
    // Markdown(MDStudio·글 문서): 제목은 굵게, 강조는 기울임·굵게, 링크 글·주소·인라인 코드·목록 표식
    let mut heading = y.function.clone();
    heading.bold = true;
    put(&["title"], &heading);
    let mut em = y.identifier.clone();
    em.italic = true;
    put(&["emphasis"], &em);
    let mut strong = y.identifier.clone();
    strong.bold = true;
    put(&["emphasis.strong"], &strong);
    put(&["link_text", "text.reference"], &y.r#type);
    put(&["link_uri", "text.uri"], &y.string);
    put(&["text.code.span"], &y.string);
    put(&["punctuation.list_marker"], &y.keyword);
    // 주입된 언어(스크립트 `db.select(`…`)` 안 SQL, docs/27 24절)의 바탕: 문자열 색 대신 편집기 글자색.
    // 포크 `injection.host-style "embedded"`가 주입 범위 아래에 깔고, SQL 토큰 색이 그 위에 온다.
    syntax.insert("embedded".into(), json!({ "color": e.fg.to_hex() }));

    json!({
        "editor.background": e.bg.to_hex(),
        "editor.foreground": e.fg.to_hex(),
        "editor.active_line.background": e.caret_row_bg.to_hex(),
        "editor.line_number": e.line_number.to_hex(),
        "editor.active_line_number": e.line_number_active.to_hex(),
        "editor.invisible": e.whitespace.to_hex(),
        "editor.gutter.background": e.gutter_bg.to_hex(),
        "editor.indent_guide.active": e.indent_guide_active.to_hex(),
        "error":e.error_underline.to_hex(),
        "error.background": s.error.bg.to_hex(),
        "error.border": s.error.border.to_hex(),
        // 진단 경고 색(밑줄·거터 표식·문제 탭): 라이트는 흰 바탕 대비가 나은 짙은 노랑, 다크는 밑줄 노랑 그대로
        "warning": e.warning_marker.to_hex(),
        "warning.background": s.warning.bg.to_hex(),
        "warning.border": s.warning.border.to_hex(),
        "info": s.info.fg.to_hex(),
        "info.background": s.info.bg.to_hex(),
        "info.border": s.info.border.to_hex(),
        "success": s.success.fg.to_hex(),
        "success.background": s.success.bg.to_hex(),
        "success.border": s.success.border.to_hex(),
        "syntax": Value::Object(syntax),
    })
}

/// 에디터가 바로 쓰는 하이라이트 테마(`Theme::highlight_theme` 와 같은 형식).
pub fn highlight_theme(mode: Mode) -> Result<Arc<HighlightTheme>, serde_json::Error> {
    let t = tokens(mode);
    let theme: HighlightTheme = serde_json::from_value(json!({
        "name": t.meta.name,
        "appearance": mode.name(),
        "style": highlight_theme_json(t),
    }))?;
    Ok(Arc::new(theme))
}

/// 설치된 글꼴 이름 목록에서 글꼴을 골라 gpui-component `ThemeConfig` JSON 을 만든다(목록이 비면 기본 글꼴).
pub fn theme_config_json(t: &Tokens, installed_fonts: &[String]) -> Value {
    let mut colors = Map::new();
    for (key, color) in gpui_colors(t) {
        colors.insert(key.into(), json!(color.to_hex()));
    }
    let m = &t.metrics;
    let mut cfg = json!({
        "name": t.meta.name,
        "mode": t.meta.mode,
        "font.size": rem_for_ui(m.font.ui_size),
        "mono_font.size": m.font.mono_size,
        // gpui-component 의 radius 는 정수 px 이다.
        "radius": m.radius.control.round() as usize,
        "radius.lg": m.radius.banner.round() as usize,
        // Islands 는 그림자 없는 평면이다.
        "shadow": false,
        "colors": Value::Object(colors),
        "highlight": highlight_theme_json(t),
    });
    if let Some(f) = pick_font(&m.font.ui_families, installed_fonts) {
        cfg["font.family"] = json!(f);
    }
    if let Some(f) = pick_font(&m.font.mono_families, installed_fonts) {
        cfg["mono_font.family"] = json!(f);
    }
    cfg
}

fn gpui_mode(mode: Mode) -> ThemeMode {
    match mode {
        Mode::Dark => ThemeMode::Dark,
        Mode::Light => ThemeMode::Light,
    }
}

/// 두 모드의 테마를 gpui-component 에 설치하고 `initial` 모드로 전환한다.
///
/// `gpui_kit::init(cx)` 다음에 부른다. 이후 모드 전환은 [`set_mode`].
pub fn install(cx: &mut App, initial: Mode) -> Result<(), InstallError> {
    let installed: Vec<String> = cx.text_system().all_font_names();
    let mut configs = Vec::new();
    for mode in Mode::ALL {
        let value = theme_config_json(tokens(mode), &installed);
        configs.push(Rc::new(serde_json::from_value::<ThemeConfig>(value)?));
    }
    Theme::update(cx, |theme| {
        // apply_config 는 해당 모드의 설정을 등록하고 그 모드로 바꾼다.
        for config in &configs {
            theme.apply_config(config);
        }
    });
    Theme::change(gpui_mode(initial), None, cx);
    set_keycap_colors(cx, initial);
    // 업무 도구라 넘치는 목록은 처음부터 스크롤바가 보여야 한다(기본은 스크롤할 때만 나타남)
    Theme::set_scrollbar_mode(gpui_kit::component::scroll::ScrollbarMode::Always, cx);
    Ok(())
}

/// 모드를 바꾼다(설치된 Islands 테마를 다시 불러오고 모든 창을 다시 그린다).
///
/// 테마를 다시 불러오면 글꼴 크기가 토큰 값으로 돌아가므로, 사용자 글꼴 크기를 쓰는 앱은 이어서
/// [`set_font_sizes`]를 다시 부른다(`lumi-shell`이 한다).
pub fn set_mode(cx: &mut App, mode: Mode) {
    Theme::change(gpui_mode(mode), None, cx);
    set_keycap_colors(cx, mode);
}

/// 단축키 키캡 색(`component.menu.keycap_*`)을 포크 키캡(`lumi_keycap`, 메뉴·팔레트·툴팁 공용)에 건다.
/// 포크 `ThemeConfig` 에는 키캡 칸이 없어 전역 하나로 넘긴다(2026-10-29).
fn set_keycap_colors(cx: &mut App, mode: Mode) {
    let m = &tokens(mode).component.menu;
    gpui_kit::component::lumi_keycap::set_keycap_colors(
        gpui_kit::component::lumi_keycap::KeycapColors {
            bg: hsla(m.keycap_bg),
            border: hsla(m.keycap_border),
            fg: hsla(m.keycap_fg),
        },
        cx,
    );
}

/// gpui-component 컨트롤의 보통 글자는 `text_sm`(= 0.875 rem)이다.
/// 그래서 **rem(= 테마 `font_size`)을 UI 글꼴 크기 / 0.875로 둔다**: UI 13px이면 rem 14.86px →
/// 메뉴·탭·입력란·버튼(`text_sm`) 13px. 원래 보조 글자(`text_xs` = 0.75 rem)는 11.1px로 정책(12px)과 어긋나서
/// 포크에 역할 메서드 `text_ui`/`text_small`(`gpui_kit::component::TextRoleExt`)을 두고 `text_xs`를 바꿨다.
/// (2026-10-15 점검: 전에는 rem = 13px이라 컨트롤 글자가 11.4px로 그려져 "작다"는 지적을 받았다.
/// 2026-10-21 점검: 글꼴 정책 — docs/24 '글꼴 정책'.)
pub const TEXT_SM_RATIO: f32 = gpui_kit::component::UI_TEXT_REMS;

/// 작은 글씨 / rem(UI 13px 일 때 12px). 확대·축소하면 UI 글꼴에 비례한다.
pub const SMALL_RATIO: f32 = gpui_kit::component::SMALL_TEXT_REMS;

/// 아주 작은 글씨 / rem: UI 13px 일 때 10px(포크 `text_tiny()`와 같은 값). **허용된 자리만** 쓴다
/// (메뉴 단축키 키캡, 탐색기 꼬리표 PK·FK·오른쪽 열 타입 — 2026-10-25 정책 인정, docs/24 '글꼴 정책').
/// 다른 곳에 쓰면 `font_policy` 시험이 실패한다.
pub const TINY_RATIO: f32 = TEXT_SM_RATIO * 10.0 / 13.0;

/// 큰 제목(시작 화면 제목·정보 대화상자의 제품명만) / rem: UI 13px 일 때 18px.
pub const HEADING_RATIO: f32 = TEXT_SM_RATIO * 18.0 / 13.0;

/// UI 글꼴 크기 → rem.
pub fn rem_for_ui(ui: f32) -> f32 {
    ui / TEXT_SM_RATIO
}

/// 지금 UI 글꼴 크기(px): 메뉴·탭·입력란·버튼·그리드 머리글·대화상자 본문의 보통 글자. 확대·축소를 따른다.
/// 크기를 정하지 않은 글자도 이 크기다(포크 Root 와 셸 workbench 가 기본값으로 건다).
pub fn ui_font_size(cx: &App) -> gpui_kit::Pixels {
    Theme::global(cx).font_size * TEXT_SM_RATIO
}

/// UI 글꼴 크기에 비율을 곱한 크기(문서 확대처럼 영역 하나만 키울 때: 미리보기 본문).
pub fn scaled_ui_font_size(cx: &App, ratio: f32) -> gpui_kit::Pixels {
    ui_font_size(cx) * ratio
}

/// 작은 글씨(상태 표시줄, 열 타입, 개수, 설명 줄, 키캡, 작은 버튼): UI 13px 일 때 12px.
/// 포크 `text_small()`과 같은 값이다.
pub fn small_font_size(cx: &App) -> gpui_kit::Pixels {
    Theme::global(cx).font_size * SMALL_RATIO
}

/// 아주 작은 글씨 크기: UI 13px 일 때 10px. 허용된 자리(메뉴 키캡·탐색기 꼬리표·열 타입)만 쓴다([`TINY_RATIO`]).
pub fn tiny_font_size(cx: &App) -> gpui_kit::Pixels {
    Theme::global(cx).font_size * TINY_RATIO
}

/// 토큰 색 → GPUI 색(사본을 두지 않는다: 셸·앱 모두 이것을 쓴다).
pub fn hsla(c: Color) -> gpui_kit::Hsla {
    gpui_kit::Rgba {
        r: c.r as f32 / 255.0,
        g: c.g as f32 / 255.0,
        b: c.b as f32 / 255.0,
        a: c.a as f32 / 255.0,
    }
    .into()
}

impl From<Color> for gpui_kit::Hsla {
    fn from(c: Color) -> Self {
        hsla(c)
    }
}

/// 큰 제목 크기(시작 화면 제목, 정보 대화상자의 제품명): UI 13px 일 때 18px. 다른 곳에는 쓰지 않는다.
pub fn heading_font_size(cx: &App) -> gpui_kit::Pixels {
    Theme::global(cx).font_size * HEADING_RATIO
}

/// 고정폭 글꼴(SQL 편집기·결과 그리드·코드 블록) 크기. 편집기 확대·축소를 따른다.
pub fn mono_font_size(cx: &App) -> gpui_kit::Pixels {
    Theme::global(cx).mono_font_size
}

/// 고정폭 글꼴 이름(D2Coding 번들 → 설치 글꼴 후보 순).
pub fn mono_font_family(cx: &App) -> gpui_kit::SharedString {
    Theme::global(cx).mono_font_family.clone()
}

/// UI 글꼴 이름(맑은 고딕 → 후보 순).
pub fn ui_font_family(cx: &App) -> gpui_kit::SharedString {
    Theme::global(cx).font_family.clone()
}

/// 사용자가 고른 글꼴 이름을 건다(설정 `[appearance] ui_font_family`·`editor_font_family`). `None`이나 설치되지 않은
/// 이름이면 토큰 기본(설치 글꼴 중 첫 후보)으로 돌린다. 모든 창을 다시 그린다.
pub fn set_font_families(cx: &mut App, ui: Option<&str>, mono: Option<&str>) {
    let installed: Vec<String> = cx.text_system().all_font_names();
    let m = &tokens(current_mode(cx)).metrics.font;
    let choose = |want: Option<&str>, candidates: &[String]| -> Option<String> {
        want.map(str::trim)
            .filter(|w| !w.is_empty())
            .and_then(|w| installed.iter().find(|i| i.eq_ignore_ascii_case(w)).cloned())
            .or_else(|| pick_font(candidates, &installed))
    };
    let ui = choose(ui, &m.ui_families);
    let mono = choose(mono, &m.mono_families);
    let theme = Theme::global_mut(cx);
    if let Some(f) = ui {
        theme.font_family = f.into();
    }
    if let Some(f) = mono {
        theme.mono_font_family = f.into();
    }
    Theme::sync_base(cx);
    cx.refresh_windows();
}

/// 설치된 글꼴 이름인가(대소문자 무시). 설정 대화상자 칸 검사용.
pub fn is_installed_font(cx: &App, name: &str) -> bool {
    let name = name.trim();
    !name.is_empty() && cx.text_system().all_font_names().iter().any(|i| i.eq_ignore_ascii_case(name))
}

fn current_mode(cx: &App) -> Mode {
    if Theme::global(cx).mode.is_dark() { Mode::Dark } else { Mode::Light }
}

/// UI 글꼴 크기와 고정폭(에디터) 글꼴 크기를 바꾼다(px). 창의 rem은 [`rem_for_ui`]다.
/// 토큰의 `metrics.font.ui_size`/`mono_size`가 기본값이다. 모든 창을 다시 그린다.
pub fn set_font_sizes(cx: &mut App, ui: f32, mono: f32) {
    let theme = Theme::global_mut(cx);
    theme.font_size = gpui_kit::px(rem_for_ui(ui));
    theme.mono_font_size = gpui_kit::px(mono);
    // Base 층(TextView 코드 블록 등)은 자기 사본(typography 토큰)을 쓰므로 함께 갱신한다.
    // 빼먹으면 확대·축소해도 AI 답의 코드 블록 크기가 그대로였다(2026-10-21).
    Theme::sync_base(cx);
    cx.refresh_windows();
}
