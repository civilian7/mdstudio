//! 묶음 N 설정: `[preview]` 미리보기 모양·`[complete]` 자동 완성 칸(원본 `LumiMD.Settings.Ui` 「미리보기」·「자동 완성」).
//! 소스 편집기 모양 칸(줄 간격·오른쪽 안내선·현재 줄 강조·찾은 글 색·린트·실시간 미리보기)은 `[editor]`(`manage/editor_prefs.rs`).
//! 설정 대화상자 「미리보기·완성」 쪽([`LookPage`])이 고친다.

use gpui_kit::component::{Sizable as _, checkbox::Checkbox, h_flex, input::{Input, InputEvent, InputState}, v_flex};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, LabelWidth};
use serde::{Deserialize, Serialize};

/// `[preview]`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct PreviewPrefs {
    /// 본문 최대 폭(px, 0 = 칸 끝까지). 원본 「미리보기 › 본문 폭」.
    pub max_width: u32,
    /// 문서 위 속성(앞맺음) 표시. 원본 「문서 위 속성 표시」.
    pub show_properties: bool,
    /// 표 아래 도구(정렬·복사·편집). 원본 `LiveTable` 몫.
    pub table_tools: bool,
    /// `![[문서]]` 끌어오기. 원본 `Embed`.
    pub embeds: bool,
    /// 미리보기를 굴리면 편집기도 따라 굴린다(편집기 → 미리보기는 늘).
    pub sync_from_preview: bool,
    /// 표 열 최소 폭: `false`(기본) = 원본 미리보기(sc-mdview `table`)처럼 열이 가장 긴 낱말 폭까지 접히고, `true` = 열이 바닥 폭
    /// (160~480px) 아래로는 줄지 않는다. 어느 쪽이든 그래도 넓으면 표가 가로로 굴러간다(잘라 내지 않는다, docs/80 9절).
    pub table_scroll: bool,
    /// 칸 글 접기(원본 `MdLiveTableWrap`). 끄면 칸이 한 줄이고 표는 늘 가로로 굴러간다(맞추면 글이 잘리므로).
    pub table_wrap: bool,
}

impl PreviewPrefs {
    /// 표 배치(포크 `TextViewStyle` 의 표 규칙에 넘길 값): (가로 굴리기, 한 줄 칸, 낱말 바닥 폭).
    pub(crate) fn table_layout(&self) -> (bool, bool, bool) {
        let nowrap = !self.table_wrap;
        (true, nowrap, !self.table_scroll && !nowrap)
    }
}

impl Default for PreviewPrefs {
    fn default() -> Self {
        Self { max_width: 0, show_properties: true, table_tools: true, embeds: true, sync_from_preview: true, table_scroll: false, table_wrap: true }
    }
}

/// `[complete]` 자동 완성(원본 「자동 완성」 칸: 문법·코드 언어·조각·이모지·링크 대상·자동 표시).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct CompletePrefs {
    /// 쓰는 동안 저절로 연다(끄면 Ctrl+Space 로만).
    pub auto_popup: bool,
    /// 울타리 코드 블록 언어 이름.
    pub code_languages: bool,
    /// 문법 조각·언어별 코드 블록(Ctrl+Space).
    pub syntax: bool,
    /// `:` 뒤 이모지·기호.
    pub symbols: bool,
    /// `[[#` 제목·`[[#^` 블록 아이디(링크 대상).
    pub link_targets: bool,
    /// 코드 조각(`snippets` 서식)을 이름으로 부르기(원본 `completeSnippets`, 기본 켬, Ctrl+Space).
    pub snippets: bool,
}

impl Default for CompletePrefs {
    fn default() -> Self {
        Self { auto_popup: true, code_languages: true, syntax: true, symbols: true, link_targets: true, snippets: true }
    }
}

/// 지금 `[preview]`.
pub(crate) fn preview(cx: &App) -> PreviewPrefs {
    lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.look.preview.clone()).unwrap_or_default()
}

/// 지금 `[complete]`.
pub(crate) fn complete(cx: &App) -> CompletePrefs {
    lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.look.complete.clone()).unwrap_or_default()
}

/// `Prefs` 에 펴 넣는 묶음.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub(crate) struct LookPrefs {
    pub preview: PreviewPrefs,
    pub complete: CompletePrefs,
}

fn update(cx: &mut App, f: impl FnOnce(&mut LookPrefs)) {
    let mut f = Some(f);
    lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| {
        if let Some(f) = f.take() {
            f(&mut p.look);
        }
    });
}

/// 설정 대화상자 「미리보기·완성」 쪽.
pub(crate) struct LookPage {
    width: Entity<InputState>,
    margin: Entity<InputState>,
    spacing: Entity<InputState>,
    error: Option<SharedString>,
    /// 지금 그릴 몫: 참 = 미리보기 모양만(설정 「미리보기」 쪽), 거짓 = 소스 편집기 모양 + 자동 완성(설정 「편집기」 쪽 아래).
    /// 설정 창이 쪽을 고를 때 정한다(2026-11-13 탭 통합 — 한 뷰가 두 쪽에 나뉘어 보인다).
    pub(crate) preview_only: bool,
    _subs: Vec<Subscription>,
}

impl LookPage {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let p = preview(cx);
        let e = crate::manage::editor_prefs::current(cx);
        let make = |v: String, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut s = InputState::new(window, cx);
                s.set_value(v, window, cx);
                s
            })
        };
        let width = make(p.max_width.to_string(), window, cx);
        let margin = make(e.margin_column.to_string(), window, cx);
        let spacing = make(format!("{}", e.line_spacing), window, cx);
        let mut subs = Vec::new();
        for (input, which) in [(&width, 0u8), (&margin, 1), (&spacing, 2)] {
            subs.push(cx.subscribe(input, move |this: &mut Self, input, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let text = input.read(cx).value().to_string();
                    this.apply(which, &text, cx);
                }
            }));
        }
        Self { width, margin, spacing, error: None, preview_only: false, _subs: subs }
    }

    fn apply(&mut self, which: u8, text: &str, cx: &mut Context<Self>) {
        let parsed = match which {
            0 => crate::ext::settings_ui::parse_in(text, 0u32..=4000, "mdlook.preview.width").map(|v| update(cx, move |p| p.preview.max_width = v)),
            1 => crate::ext::settings_ui::parse_in(text, 0usize..=400, "mdlook.editor.margin").map(|v| {
                crate::manage::editor_prefs::update(cx, move |e| e.margin_column = v);
            }),
            _ => crate::ext::settings_ui::parse_in(text, 1.0f32..=3.0, "mdlook.editor.spacing").map(|v| {
                crate::manage::editor_prefs::update(cx, move |e| e.line_spacing = v);
            }),
        };
        self.error = parsed.err().map(Into::into);
        if self.error.is_none() {
            crate::manage::editor_prefs::apply_all(cx);
            crate::preview_more::refresh_all(cx);
        }
        cx.notify();
    }

    fn row(label: SharedString, input: &Entity<InputState>, hint: SharedString, cx: &App) -> Div {
        h_flex()
            .gap_2()
            .child(div().w(LabelWidth::Long.px(cx)).flex_none().child(label))
            .child(div().w(px(90.)).child(Input::new(input).small()))
            .child(dialog_kit::hint_text(hint, cx))
    }
}

impl Render for LookPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = preview(cx);
        let c = complete(cx);
        let e = crate::manage::editor_prefs::current(cx);
        let pcheck = |id: &'static str, key: &'static str, on: bool, set: fn(&mut PreviewPrefs, bool), cx: &mut Context<Self>| {
            Checkbox::new(id).small().label(t!(key)).checked(on).on_click(cx.listener(move |_, v: &bool, _, cx| {
                let v = *v;
                update(cx, move |p| set(&mut p.preview, v));
                crate::preview_more::refresh_all(cx);
                cx.notify();
            }))
        };
        let ccheck = |id: &'static str, key: &'static str, on: bool, set: fn(&mut CompletePrefs, bool), cx: &mut Context<Self>| {
            Checkbox::new(id).small().label(t!(key)).checked(on).on_click(cx.listener(move |_, v: &bool, _, cx| {
                let v = *v;
                update(cx, move |p| set(&mut p.complete, v));
                cx.notify();
            }))
        };
        let echeck = |id: &'static str, key: &'static str, on: bool, set: fn(&mut crate::manage::editor_prefs::EditorPrefs, bool), cx: &mut Context<Self>| {
            Checkbox::new(id).small().label(t!(key)).checked(on).on_click(cx.listener(move |_, v: &bool, _, cx| {
                let v = *v;
                crate::manage::editor_prefs::update(cx, move |e| set(e, v));
                crate::manage::editor_prefs::apply_all(cx);
                cx.notify();
            }))
        };
        let gap = dialog_kit::row_gap(cx);
        // 「편집기」 쪽의 표시 묶음 아래에 이어 붙으므로 첫 묶음 머리가 아니다
        // 「편집기」 쪽의 [표시] 묶음에 머리 없이 이어 붙는다(줄 간격·안내선·강조·찾기 색 …), 린트·실시간 미리보기는 [기능]
        let editor = v_flex()
            .gap(gap)
            .child(Self::row(t!("mdlook.editor.spacing").into(), &self.spacing, t!("mdlook.editor.spacing_hint").into(), cx))
            .child(Self::row(t!("mdlook.editor.margin").into(), &self.margin, t!("mdlook.editor.margin_hint").into(), cx))
            .child(echeck("mdlook-active-line", "mdlook.editor.active_line", e.active_line, |e, v| e.active_line = v, cx))
            // 실시간 미리보기(편집기만 보기일 때, 2026-11-08 부활 — 상태 표시줄 칩·보기 메뉴와 같은 값)
            // (원본처럼 하나뿐 — 표기 감추기·드러내기 방식·소스 안 위젯 하위 칸은 2026-11-08 없앴다)
            .child(crate::manage::editor_prefs::search_color_row(cx))
            .child(crate::manage::editor_prefs::search_current_row(cx))
            .child(crate::manage::editor_prefs::box_tree_row(cx))
            .child(dialog_kit::group(t!("mdlook.editor.features"), cx))
            .child(echeck("mdlook-lint", "mdlook.editor.lint", e.lint, |e, v| e.lint = v, cx))
            .child(echeck("mdlook-live", "mdlook.editor.live_preview", e.live_preview, |e, v| e.live_preview = v, cx));
        let preview_part = v_flex()
            .gap(gap)
            .child(dialog_kit::group_first(t!("mdlook.preview.section"), cx))
            .child(Self::row(t!("mdlook.preview.width").into(), &self.width, t!("mdlook.preview.width_hint").into(), cx))
            .child(pcheck("mdlook-props", "mdlook.preview.properties", p.show_properties, |p, v| p.show_properties = v, cx))
            .child(pcheck("mdlook-tables", "mdlook.preview.table_tools", p.table_tools, |p, v| p.table_tools = v, cx))
            .child(pcheck("mdlook-table-scroll", "mdlook.preview.table_scroll", p.table_scroll, |p, v| p.table_scroll = v, cx))
            .child(pcheck("mdlook-table-wrap", "mdlook.preview.table_wrap", p.table_wrap, |p, v| p.table_wrap = v, cx))
            .child(pcheck("mdlook-embeds", "mdlook.preview.embeds", p.embeds, |p, v| p.embeds = v, cx))
            .child(pcheck("mdlook-sync", "mdlook.preview.sync", p.sync_from_preview, |p, v| p.sync_from_preview = v, cx));
        let complete_part = v_flex()
            .gap(gap)
            .child(dialog_kit::group(t!("mdlook.complete.section"), cx))
            .child(ccheck("mdlook-c-auto", "mdlook.complete.auto", c.auto_popup, |p, v| p.auto_popup = v, cx))
            .child(ccheck("mdlook-c-lang", "mdlook.complete.languages", c.code_languages, |p, v| p.code_languages = v, cx))
            .child(ccheck("mdlook-c-syntax", "mdlook.complete.syntax", c.syntax, |p, v| p.syntax = v, cx))
            .child(ccheck("mdlook-c-symbols", "mdlook.complete.symbols", c.symbols, |p, v| p.symbols = v, cx))
            .child(ccheck("mdlook-c-links", "mdlook.complete.links", c.link_targets, |p, v| p.link_targets = v, cx))
            .child(ccheck("mdlook-c-snippets", "mdlook.complete.snippets", c.snippets, |p, v| p.snippets = v, cx));
        let body = if self.preview_only { v_flex().gap(gap).child(preview_part) } else { v_flex().gap(gap).child(editor).child(complete_part) };
        body.when_some(self.error.clone(), |d, e| d.child(dialog_kit::error_text(e, cx)))
    }
}

use gpui_kit::prelude::FluentBuilder as _;

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn defaults_and_partial_toml() {
        let p: LookPrefs = toml_edit::de::from_str("[preview]\nmax_width = 800\n[complete]\nsymbols = false\n").unwrap();
        assert_eq!(p.preview.max_width, 800);
        // 표: 늘 가로로 굴린다(원본 미리보기는 잘라 내지 않는다). 기본은 칸 접기 + 낱말 바닥 폭, 「최소 폭 유지」면 예전 바닥 폭
        assert_eq!(p.preview.table_layout(), (true, false, true));
        let q = PreviewPrefs { table_wrap: false, ..Default::default() };
        assert_eq!(q.table_layout(), (true, true, false));
        let r = PreviewPrefs { table_scroll: true, ..Default::default() };
        assert_eq!(r.table_layout(), (true, false, false));
        assert!(p.preview.show_properties && p.preview.embeds);
        assert!(!p.complete.symbols && p.complete.auto_popup);
    }
}
