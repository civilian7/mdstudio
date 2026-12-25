//! 구문·제목 색 사용자 칸(9차 G, 원본 `LumiMD.SourceConfig` `MdApplySourceSyntaxColors`·`MdApplySourceHeadings` + 설정 「구문 색」).
//!
//! 원본은 제목 수준마다 색 여섯과 구성 일곱(코드 블록·인라인 코드 = **바탕**, 링크·인용·취소선·굵게·기울임 = 글자색)을 설정 파일에
//! `#rrggbb` 로 두고 원문 편집기에 칠했다. 여기는 **테마 토큰(lumi-theme Islands 구문 색) 위에 덮어쓰기**로 한다:
//! - 설정 `[source_colors]` 칸마다 `#rrggbb` 또는 빈 글(= 테마 색 그대로 — 어두운·밝은 테마 모두 읽히는 기본값). 모르는 값은 무시.
//! - 칠하는 곳: 탭 소스 편집기(편집기 나누기 둘째 칸 포함) — 포크 편집기 꾸밈(`TextDecorationCollection`, 구문 강조 색을 이긴다).
//!   자리는 툴킷 독립 `md_studio_preview::srccolor::color_spans`(미리보기와 같은 파서).
//! - 원본 규칙: 「구문 강조」(보기 > 편집기 표시)를 끄면 사용자 색도 끈다(`SyntaxHighlight` 하나가 둘을 함께 가른다).
//! - 설정 창 「구문 색」 쪽: 칸마다 색 견본·`#rrggbb` 입력·[기본값], 아래 미리 보기 편집기(같은 꾸밈), 대비가 4.5:1 아래면 경고(글자색은
//!   편집기 바탕과, 바탕색은 편집기 글자색과 견준다 — `lumi_theme::contrast_ratio`). [모두 기본값으로].

use std::collections::HashMap;
use std::time::Duration;

use gpui_kit::component::color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState};
use gpui_kit::component::input::{Editor, EditorState, Input, InputEvent, InputState, TextDecoration, TextDecorationCollection};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, button::Button, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, LabelWidth};
use md_studio_preview::srccolor::{ColorTarget, color_spans};
use serde::{Deserialize, Serialize};

/// `[source_colors]` — 칸마다 `#rrggbb`, 빈 글은 테마 색.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Hash, Debug, Default)]
#[serde(default)]
pub(crate) struct SourceColorPrefs {
    pub h1: String,
    pub h2: String,
    pub h3: String,
    pub h4: String,
    pub h5: String,
    pub h6: String,
    pub code_block: String,
    pub inline_code: String,
    pub link: String,
    pub quote: String,
    pub strike: String,
    pub bold: String,
    pub italic: String,
}

/// 칸 차례(설정 창 줄 차례 = 원본 제목 여섯 + `MD_SYNTAX` 차례).
pub(crate) const KINDS: [ColorTarget; 13] = [
    ColorTarget::Heading(1),
    ColorTarget::Heading(2),
    ColorTarget::Heading(3),
    ColorTarget::Heading(4),
    ColorTarget::Heading(5),
    ColorTarget::Heading(6),
    ColorTarget::CodeBlock,
    ColorTarget::InlineCode,
    ColorTarget::Link,
    ColorTarget::Quote,
    ColorTarget::Strike,
    ColorTarget::Bold,
    ColorTarget::Italic,
];

/// 바탕을 칠하는 구성(원본 `Background: True`).
pub(crate) fn is_background(k: ColorTarget) -> bool {
    matches!(k, ColorTarget::CodeBlock | ColorTarget::InlineCode)
}

fn key(k: ColorTarget) -> &'static str {
    match k {
        ColorTarget::Heading(1) => "h1",
        ColorTarget::Heading(2) => "h2",
        ColorTarget::Heading(3) => "h3",
        ColorTarget::Heading(4) => "h4",
        ColorTarget::Heading(5) => "h5",
        ColorTarget::Heading(_) => "h6",
        ColorTarget::CodeBlock => "code_block",
        ColorTarget::InlineCode => "inline_code",
        ColorTarget::Link => "link",
        ColorTarget::Quote => "quote",
        ColorTarget::Strike => "strike",
        ColorTarget::Bold => "bold",
        ColorTarget::Italic => "italic",
    }
}

impl SourceColorPrefs {
    pub(crate) fn get(&self, k: ColorTarget) -> &str {
        match key(k) {
            "h1" => &self.h1,
            "h2" => &self.h2,
            "h3" => &self.h3,
            "h4" => &self.h4,
            "h5" => &self.h5,
            "h6" => &self.h6,
            "code_block" => &self.code_block,
            "inline_code" => &self.inline_code,
            "link" => &self.link,
            "quote" => &self.quote,
            "strike" => &self.strike,
            "bold" => &self.bold,
            _ => &self.italic,
        }
    }

    pub(crate) fn set(&mut self, k: ColorTarget, v: String) {
        let slot = match key(k) {
            "h1" => &mut self.h1,
            "h2" => &mut self.h2,
            "h3" => &mut self.h3,
            "h4" => &mut self.h4,
            "h5" => &mut self.h5,
            "h6" => &mut self.h6,
            "code_block" => &mut self.code_block,
            "inline_code" => &mut self.inline_code,
            "link" => &mut self.link,
            "quote" => &mut self.quote,
            "strike" => &mut self.strike,
            "bold" => &mut self.bold,
            _ => &mut self.italic,
        };
        *slot = v;
    }

    /// 덮어쓴 색(없거나 틀린 글이면 `None` = 테마 색).
    pub(crate) fn color(&self, k: ColorTarget) -> Option<Hsla> {
        parse_hex(self.get(k)).map(|c| rgb(c).into())
    }

    fn any(&self) -> bool {
        KINDS.iter().any(|k| self.color(*k).is_some())
    }
}

/// `#rrggbb`·`rrggbb` → 0xRRGGBB. 그 밖은 `None`.
pub(crate) fn parse_hex(s: &str) -> Option<u32> {
    let s = s.trim();
    let h = s.strip_prefix('#').unwrap_or(s);
    (h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit())).then(|| u32::from_str_radix(h, 16).ok()).flatten()
}

/// 색 → `#rrggbb`(투명도는 버린다 — 구문 색은 불투명).
fn hex_of(c: Hsla) -> String {
    let c = c.to_rgb();
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c.r), b(c.g), b(c.b))
}

pub(crate) fn current(cx: &App) -> SourceColorPrefs {
    lumi_shell::app_prefs::<crate::prefs::Prefs>(cx).map(|p| p.source_colors.clone()).unwrap_or_default()
}

fn update(cx: &mut App, f: impl Fn(&mut SourceColorPrefs) + 'static) {
    lumi_shell::update_app_prefs::<crate::prefs::Prefs>(cx, move |p| f(&mut p.source_colors));
    refresh_all(cx);
    // 미리보기도 같은 색을 쓴다(docs/80 P1)
    crate::preview_more::refresh_all(cx);
}

/// 제목 수준 색(덮어썼고 구문 강조가 켜져 있을 때) — 실시간 미리보기 꾸밈(2026-11-08 부활)도 이 색을 쓴다.
pub(crate) fn heading_color(level: u8, cx: &App) -> Option<Hsla> {
    syntax_on(cx).then(|| current(cx).color(ColorTarget::Heading(level.clamp(1, 6)))).flatten()
}

/// 미리보기에 보낼 색(docs/80 P1, 원본 `TMdDocTab.ApplyViewerSyntaxColors`): 제목 1~6·링크 글자색과 코드 블록·인라인 코드 바탕.
/// 「구문 강조」를 끄면 원본처럼 모두 비운다(미리보기 기본 색). 인용·취소선·굵게·기울임 글자색은 포크 미리보기 스타일에 칸이 없어 보내지 않는다.
pub(crate) struct PreviewColors {
    pub text: gpui_kit::component::text::LumiTextColors,
    pub code_block: Option<Hsla>,
    pub inline_code: Option<Hsla>,
}

pub(crate) fn for_preview(cx: &App) -> PreviewColors {
    let prefs = if syntax_on(cx) { current(cx) } else { SourceColorPrefs::default() };
    preview_colors(&prefs)
}

pub(crate) fn preview_colors(prefs: &SourceColorPrefs) -> PreviewColors {
    let mut headings = [None; 6];
    for (i, h) in headings.iter_mut().enumerate() {
        *h = prefs.color(ColorTarget::Heading(i as u8 + 1));
    }
    PreviewColors {
        text: gpui_kit::component::text::LumiTextColors { headings, link: prefs.color(ColorTarget::Link) },
        // 편집기와 같은 짙기(바탕에 0.55 로 깐다)
        code_block: prefs.color(ColorTarget::CodeBlock).map(|c| c.opacity(0.55)),
        inline_code: prefs.color(ColorTarget::InlineCode).map(|c| c.opacity(0.55)),
    }
}

fn syntax_on(cx: &App) -> bool {
    lumi_shell::app_prefs::<crate::prefs::Prefs>(cx).is_none_or(|p| p.display.syntax_highlight)
}

/// 꾸밈 목록(덮어쓴 칸만).
#[cfg(test)]
pub(crate) fn decorations(text: &str, prefs: &SourceColorPrefs) -> Vec<TextDecoration> {
    if !prefs.any() {
        return Vec::new();
    }
    styled(color_spans(text), prefs)
}

/// 색 자리 → 꾸밈(설정에 색이 있는 칸만).
fn styled(spans: Vec<(std::ops::Range<usize>, ColorTarget)>, prefs: &SourceColorPrefs) -> Vec<TextDecoration> {
    spans
        .into_iter()
        .filter_map(|(range, k)| {
            let c = prefs.color(k)?;
            let style = if is_background(k) {
                HighlightStyle { background_color: Some(c.opacity(0.55)), ..Default::default() }
            } else {
                HighlightStyle { color: Some(c), ..Default::default() }
            };
            Some(TextDecoration::new(range, style))
        })
        .collect()
}

// ───────────────────────── 편집기에 칠하기 ─────────────────────────

const DEBOUNCE: Duration = Duration::from_millis(150);
/// 이 크기부터는 칠하지 않는다(타자마다 다시 파싱). 미리보기가 구간 보기로 넘어가는 크기와 같다(docs/94 속도 13 — 예전 512KB 는
/// 미리보기가 이미 통째 파싱을 그만둔 256~512KB 문서를 쉼마다 통째로 파싱했다).
const MAX_BYTES: usize = md_studio_preview::view_window::MIN_BYTES;

struct Slot {
    editor: WeakEntity<EditorState>,
    collection: TextDecorationCollection,
    last: Option<(u64, u64)>,
    pending: Option<Task<()>>,
    /// 배경 파싱(글 전체 markdown 파싱은 수백 KB 에서 수 초 — UI 스레드에서 하지 않는다, docs/93 재점검). 새 판이 오면 버린다.
    job: Option<Task<()>>,
    _sub: Subscription,
    _release: Subscription,
}

#[derive(Default)]
struct Slots(HashMap<EntityId, Slot>);

impl Global for Slots {}

fn hash_of<T: std::hash::Hash>(v: &T) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// 새 편집기에 단다(탭 소스 편집기·나누기 칸·미리 보기).
pub(crate) fn attach(editor: &Entity<EditorState>, cx: &mut App) {
    let id = editor.entity_id();
    if cx.try_global::<Slots>().is_some_and(|s| s.0.contains_key(&id)) {
        return;
    }
    let collection = editor.update(cx, |s, cx| s.create_decorations_collection(Vec::new(), cx));
    let weak = editor.downgrade();
    let sub = cx.observe(editor, move |_, cx| schedule(weak.clone(), cx));
    let release = cx.observe_release(editor, move |_, cx| {
        if cx.try_global::<Slots>().is_some_and(|s| s.0.contains_key(&id)) {
            cx.default_global::<Slots>().0.remove(&id);
        }
    });
    cx.default_global::<Slots>().0.insert(id, Slot { editor: editor.downgrade(), collection, last: None, pending: None, job: None, _sub: sub, _release: release });
    refresh(&editor.downgrade(), cx);
}

fn schedule(editor: WeakEntity<EditorState>, cx: &mut App) {
    let Some(e) = editor.upgrade() else { return };
    let id = e.entity_id();
    let task = cx.spawn(async move |cx| {
        cx.background_executor().timer(DEBOUNCE).await;
        let _ = cx.update(|cx| refresh(&editor, cx));
    });
    if let Some(slot) = cx.default_global::<Slots>().0.get_mut(&id) {
        slot.pending = Some(task);
    }
}

fn refresh(editor: &WeakEntity<EditorState>, cx: &mut App) {
    let Some(e) = editor.upgrade() else { return };
    let id = e.entity_id();
    let prefs = if syntax_on(cx) { current(cx) } else { SourceColorPrefs::default() };
    // 캐럿·스크롤 알림마다 글 전체를 복사·해시하지 않는다: 글 번호로 키를 만든다
    let key = (e.read(cx).text_revision(), hash_of(&prefs));
    let Some(slot) = cx.default_global::<Slots>().0.get_mut(&id) else { return };
    if slot.last == Some(key) {
        return;
    }
    slot.last = Some(key);
    slot.job = None;
    let collection = slot.collection.clone();
    // 큰 글은 꾸미지 않는다 — 길이는 글을 복사하기 전에 본다(예전에는 수 MB 를 복사한 뒤 버렸다)
    if !prefs.any() || e.read(cx).text().len() >= MAX_BYTES {
        collection.set(Vec::new(), cx);
        return;
    }
    // 파싱은 배경에서(표 수백 KB 는 markdown-rs 가 수 초~수십 초 — 예전에는 타자마다 UI 가 멈췄다). 끝났을 때 글 판이 그대로일 때만 칠한다
    let text = e.read(cx).value().to_string();
    let weak = editor.clone();
    let task = cx.spawn(async move |cx: &mut AsyncApp| {
        let spans = cx.background_spawn(async move { color_spans(&text) }).await;
        let _ = cx.update(|cx| {
            let current = weak.upgrade().is_some_and(|e| cx.try_global::<Slots>().and_then(|s| s.0.get(&e.entity_id())).is_some_and(|s| s.last == Some(key)));
            if current {
                collection.set(styled(spans, &prefs), cx);
            }
        });
    });
    if let Some(slot) = cx.default_global::<Slots>().0.get_mut(&id) {
        slot.job = Some(task);
    }
}

/// 열린 편집기 모두 다시(설정·구문 강조 토글 뒤).
pub(crate) fn refresh_all(cx: &mut App) {
    let editors: Vec<WeakEntity<EditorState>> = cx.try_global::<Slots>().map(|s| s.0.values().map(|v| v.editor.clone()).collect()).unwrap_or_default();
    for e in editors {
        if let Some(id) = e.upgrade().map(|e| e.entity_id())
            && let Some(slot) = cx.default_global::<Slots>().0.get_mut(&id)
        {
            slot.last = None;
        }
        refresh(&e, cx);
    }
    // 실시간 미리보기 제목 꾸밈도 사용자 색을 쓴다
    crate::live_preview::refresh_all(cx);
}

// ───────────────────────── 설정 창 쪽 ─────────────────────────

/// 대비 경고 기준(UI 원칙: 글자 대비 4.5:1).
const MIN_CONTRAST: f64 = 4.5;

fn to_theme_color(c: Hsla) -> lumi_theme::Color {
    let r = c.to_rgb();
    lumi_theme::Color::rgb((r.r * 255.).round() as u8, (r.g * 255.).round() as u8, (r.b * 255.).round() as u8)
}

/// 칸의 대비(글자색 칸 = 색 ↔ 편집기 바탕, 바탕 칸 = 편집기 글자 ↔ 바탕에 깐 색).
pub(crate) fn contrast(k: ColorTarget, c: Hsla, cx: &App) -> f64 {
    let theme = cx.theme();
    let (bg, fg) = (theme.background, theme.foreground);
    if is_background(k) {
        // 편집기 바탕 위에 반투명으로 깐 색
        let mix = blend(c.opacity(0.55), bg);
        lumi_theme::contrast_ratio(to_theme_color(fg), to_theme_color(mix))
    } else {
        lumi_theme::contrast_ratio(to_theme_color(c), to_theme_color(bg))
    }
}

fn blend(top: Hsla, under: Hsla) -> Hsla {
    let (a, t, u) = (top.a, top.to_rgb(), under.to_rgb());
    Rgba { r: t.r * a + u.r * (1. - a), g: t.g * a + u.g * (1. - a), b: t.b * a + u.b * (1. - a), a: 1. }.into()
}

/// 미리 보기 글: 칸 이름(카탈로그)으로 짓는다 — 칸마다 한 번씩 나온다.
fn sample_text() -> String {
    let h: Vec<String> = (1..=6).map(|n| format!("{} {}", "#".repeat(n), t!("mdcolor.heading", level = n as i64))).collect();
    format!(
        "{}\n\n**{}** *{}* ~~{}~~ `{}` [{}](https://example.com)\n\n> {}\n\n```\n{}\n```\n",
        h.join("\n"),
        t!("mdcolor.bold"),
        t!("mdcolor.italic"),
        t!("mdcolor.strike"),
        t!("mdcolor.inline_code"),
        t!("mdcolor.link"),
        t!("mdcolor.quote"),
        t!("mdcolor.code_block"),
    )
}

/// 설정 창 「구문 색」 쪽.
pub(crate) struct SourceColorsPage {
    inputs: Vec<(ColorTarget, Entity<InputState>)>,
    /// 줄마다 색 고르기(`inputs` 와 같은 차례). 고르면 칸에 `#rrggbb` 가 들어가고, 칸에 적으면 견본이 따라온다.
    pickers: Vec<Entity<ColorPickerState>>,
    sample: Entity<EditorState>,
    _subs: Vec<Subscription>,
}

impl SourceColorsPage {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let now = current(cx);
        let mut inputs = Vec::new();
        let mut pickers = Vec::new();
        let mut subs = Vec::new();
        for (i, k) in KINDS.into_iter().enumerate() {
            let v = now.get(k).to_string();
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(t!("mdcolor.theme")).default_value(v));
            // 언어를 바꾸면 안내 글도 다시 건다(만들 때 한 번 넣은 글)
            lumi_shell::relocalize::track_placeholder(&input, "mdcolor.theme", window, cx);
            subs.push(cx.subscribe_in(&input, window, move |this: &mut Self, input, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::Change) {
                    let text = input.read(cx).value().to_string();
                    this.apply(k, &text, cx);
                    // 칸에 적은 색을 색 고르기 견본에도(알림 없이 — 되돌아오지 않는다)
                    let color: Option<Hsla> = parse_hex(&text).map(|c| gpui_kit::rgb(c).into());
                    this.pickers[i].update(cx, |p, cx| match color {
                        Some(c) => p.set_value(c, window, cx),
                        None => p.clear_value(window, cx),
                    });
                }
            }));
            let start = now.color(k);
            let picker = cx.new(|cx| {
                let p = ColorPickerState::new(window, cx);
                match start {
                    Some(c) => p.default_value(c),
                    None => p,
                }
            });
            // 색 고르기에서 고르면 칸에 `#rrggbb` 로 적고 반영한다(비우면 테마 색)
            subs.push(cx.subscribe_in(&picker, window, move |this: &mut Self, _, ev: &ColorPickerEvent, window, cx| {
                let ColorPickerEvent::Change(color) = ev;
                let text = color.map(hex_of).unwrap_or_default();
                this.inputs[i].1.update(cx, |s, cx| s.set_value(text.clone(), window, cx));
                this.apply(k, &text, cx);
            }));
            inputs.push((k, input));
            pickers.push(picker);
        }
        let sample = cx.new(|cx| EditorState::new(window, cx).language(crate::cmd_gaps::editor_language(cx)).line_number(false).soft_wrap(true).default_value(sample_text()));
        attach(&sample, cx);
        Self { inputs, pickers, sample, _subs: subs }
    }

    /// 칸 글 반영: 빈 글 = 테마, `#rrggbb` 는 저장, 틀린 글은 저장하지 않는다(줄 아래 오류).
    pub(crate) fn apply(&mut self, k: ColorTarget, text: &str, cx: &mut Context<Self>) {
        let text = text.trim();
        if text.is_empty() || parse_hex(text).is_some() {
            let norm = parse_hex(text).map(|c| format!("#{c:06x}")).unwrap_or_default();
            update(cx, move |p| p.set(k, norm.clone()));
        }
        cx.notify();
    }


    fn reset(&mut self, k: Option<ColorTarget>, window: &mut Window, cx: &mut Context<Self>) {
        for (i, (kk, input)) in self.inputs.iter().enumerate() {
            if k.is_none_or(|k| k == *kk) {
                input.update(cx, |s, cx| s.set_value("", window, cx));
                self.pickers[i].update(cx, |p, cx| p.clear_value(window, cx));
            }
        }
        match k {
            Some(k) => update(cx, move |p| p.set(k, String::new())),
            None => update(cx, |p| *p = SourceColorPrefs::default()),
        }
        cx.notify();
    }

    fn label(k: ColorTarget) -> String {
        match k {
            ColorTarget::Heading(n) => t!("mdcolor.heading", level = n as i64),
            other => t!(&format!("mdcolor.{}", key(other))),
        }
    }


}

impl Render for SourceColorsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let prefs = current(cx);
        let border = cx.theme().border;
        let pickers = self.pickers.clone();
        let rows: Vec<AnyElement> = self
            .inputs
            .iter()
            .enumerate()
            .map(|(i, (k, input))| {
                let k = *k;
                let text = input.read(cx).value().trim().to_string();
                let bad = !text.is_empty() && parse_hex(&text).is_none();
                let color = prefs.color(k);
                let warn = color.map(|c| contrast(k, c, cx)).filter(|r| *r < MIN_CONTRAST);
                // 견본 겸 색 고르기 버튼(누르면 색상표 — 고른 색이 칸에 들어간다)
                let swatch = div().flex_none().child(ColorPicker::new(&pickers[i]).small());
                let body = h_flex()
                    .gap(dialog_kit::row_gap(cx))
                    .items_center()
                    .child(swatch)
                    .child(div().w(LabelWidth::Short.px(cx)).flex_none().child(Input::new(input).small()))
                    .child(
                        Button::new(("mdcolor-reset", i))
                            .small()
                            .outline()
                            .label(t!("mdcolor.default"))
                            .on_click(cx.listener(move |this, _, window, cx| this.reset(Some(k), window, cx))),
                    );
                v_flex()
                    .child(dialog_kit::field_row(Self::label(k), LabelWidth::Long, body, cx))
                    .when(bad, |d| d.child(dialog_kit::error_text(t!("mdcolor.bad"), cx)))
                    .when_some(warn, |d, r| d.child(dialog_kit::error_text(t!("mdcolor.low_contrast", ratio = format!("{r:.1}")), cx)))
                    .into_any_element()
            })
            .collect();
        v_flex()
            .gap(dialog_kit::row_gap(cx))
            .child(dialog_kit::hint_text(t!("mdcolor.hint"), cx))
            .child(dialog_kit::group(t!("mdcolor.headings"), cx))
            .children(rows.into_iter().enumerate().flat_map(|(i, r)| {
                let mut v = Vec::new();
                if i == 6 {
                    v.push(dialog_kit::group(t!("mdcolor.syntax"), cx).into_any_element());
                }
                v.push(r);
                v
            }))
            .child(dialog_kit::group(t!("mdcolor.preview"), cx))
            // 예제 전체가 한 번에 보이는 높이(2026-11-13 사용자: 쪽 스크롤바 안에 스크롤바가 또 생겨 불편했다) — 예제 줄 수 + 줄 바꿈
            // 여유 두 줄, 줄 높이는 편집기 글꼴 크기 기준으로 넉넉히
            .child(div().h(px((sample_text().lines().count() as f32 + 2.) * lumi_shell::shell_prefs(cx).appearance.font_sizes().1 * 1.7)).border_1().border_color(border).child(Editor::new(&self.sample).appearance(false).bordered(false).size_full()))
            .child(
                h_flex().child(
                    Button::new("mdcolor-reset-all")
                        .small()
                        .outline()
                        .label(t!("mdcolor.reset_all"))
                        .on_click(cx.listener(|this, _, window, cx| this.reset(None, window, cx))),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    /// docs/80 P1: 미리보기로 보내는 색 — 제목·링크 글자색, 코드 바탕은 편집기와 같은 짙기, 비운 칸은 없음.
    #[test]
    fn preview_colors_follow_source_prefs() {
        let none = preview_colors(&SourceColorPrefs::default());
        assert!(!none.text.any() && none.code_block.is_none() && none.inline_code.is_none());
        let mut p = SourceColorPrefs::default();
        p.set(ColorTarget::Heading(2), "#ff0000".into());
        p.set(ColorTarget::Link, "#0000ff".into());
        p.set(ColorTarget::CodeBlock, "#00ff00".into());
        let c = preview_colors(&p);
        assert_eq!(c.text.headings[1], Some(rgb(0xff0000).into()));
        assert!(c.text.headings[0].is_none());
        assert_eq!(c.text.link, Some(rgb(0x0000ff).into()));
        assert_eq!(c.code_block.map(|h| h.a), Some(0.55));
        assert!(c.inline_code.is_none());
    }

    #[test]
    fn prefs_round_trip_and_hex() {
        assert_eq!(parse_hex("#1F6FEB"), Some(0x1f6feb));
        assert_eq!(parse_hex("1f6feb"), Some(0x1f6feb));
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(parse_hex("red"), None);
        let mut p = SourceColorPrefs::default();
        assert!(!p.any());
        p.set(ColorTarget::Heading(2), "#2e7bd0".into());
        p.set(ColorTarget::CodeBlock, "zzz".into());
        assert!(p.color(ColorTarget::Heading(2)).is_some() && p.color(ColorTarget::CodeBlock).is_none());
        let text = toml_edit::ser::to_string(&p).unwrap();
        let back: SourceColorPrefs = toml_edit::de::from_str(&text).unwrap();
        assert_eq!(back, p);
        // 덮어쓴 칸만 꾸민다: 제목 2 만
        let d = decorations("# 하나\n## 둘\n`c`\n", &p);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].range, 9..15);
    }
}
