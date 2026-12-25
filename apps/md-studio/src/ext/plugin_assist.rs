//! 플러그인(JS) 편집 보조: `lumi-jsassist`(툴킷 독립, SQLStudio 의 DB 스크립트 편집과 같은 엔진)를 플러그인 편집기의 포크 확장 지점에 잇는다.
//!
//! - 자동 완성 [`ScCompletion`]: 전역(`sc`·`fetch`·`console`)·멤버(`sc.` → `invoke`·`operation`·`app`…, `sc.app.` → `describe`·`run`)·
//!   지역 이름·키워드. **`sc.invoke('` 안**에서는 앱 기능 이름(`text.get`·`document.new`·`app.describe` …, `md_studio_scripts::OPS`)과
//!   그 기능에 필요한 권한을 보인다([`invoke_names`]).
//! - 마우스 설명 [`ScHover`]: API 표(`resources/plugins-ref/scref.toml`)의 시그니처·요약.
//! - 구문 오류 [`syntax_diagnostics`]: tree-sitter 오류 마디(편집기가 글이 바뀔 때 건다).

use std::ops::Range;
use std::rc::Rc;
use std::sync::OnceLock;

use anyhow::Result;
use gpui_kit::component::highlighter::{Diagnostic, DiagnosticSeverity};
use gpui_kit::component::input::{CompletionProvider, EditorState, HoverProvider, Rope, RopeExt as _};
use gpui_kit::{App, Entity, Task, Window, px};
use lsp_types::{CompletionContext, CompletionItem, CompletionItemKind, CompletionResponse, CompletionTextEdit, InsertTextFormat, TextEdit};
use lumi_jsassist::Api;
use lumi_jsassist::complete::{ItemKind, NoEnv, Options};

/// 플러그인 API 표.
pub(crate) fn api() -> &'static Api {
    static API: OnceLock<Api> = OnceLock::new();
    API.get_or_init(|| match Api::from_toml(include_str!("../../resources/plugins-ref/scref.toml")) {
        Ok(a) => a,
        Err(e) => {
            log::error!("플러그인 API 표를 읽지 못함: {e}");
            Api::default()
        }
    })
}

/// 캐럿이 `sc.invoke('…` 의 첫 문자열 인자 안이면 (바꿀 범위 = 따옴표 안에서 캐럿까지, 맞는 앱 기능 이름들 — (이름, 필요한 권한)).
pub(crate) fn invoke_names(text: &str, offset: usize) -> Option<(Range<usize>, Vec<(&'static str, &'static str)>)> {
    let before = text.get(..offset)?;
    // 같은 줄에서 캐럿 앞의 여는 따옴표
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let line = &before[line_start..];
    let quote_at = line.rfind(['\'', '"', '`'])?;
    let typed = &line[quote_at + 1..];
    if typed.contains(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '_')) {
        return None;
    }
    let head = line[..quote_at].trim_end();
    let head = head.strip_suffix('(')?.trim_end();
    if !(head.ends_with("sc.invoke") || head.ends_with("native.invoke")) {
        return None;
    }
    let names: Vec<(&'static str, &'static str)> = md_studio_scripts::OPS
        .iter()
        .filter(|n| n.starts_with(typed) || n.contains(&format!(".{typed}")))
        .map(|n| (*n, md_studio_scripts::op_category(n).unwrap_or("")))
        .collect();
    let start = line_start + quote_at + 1;
    Some((start..offset, names))
}

fn lsp_kind(kind: ItemKind) -> CompletionItemKind {
    match kind {
        ItemKind::Function => CompletionItemKind::FUNCTION,
        ItemKind::Method => CompletionItemKind::METHOD,
        ItemKind::Property => CompletionItemKind::PROPERTY,
        ItemKind::Global => CompletionItemKind::MODULE,
        ItemKind::Variable => CompletionItemKind::VARIABLE,
        ItemKind::Keyword => CompletionItemKind::KEYWORD,
        ItemKind::Snippet => CompletionItemKind::SNIPPET,
        _ => CompletionItemKind::TEXT,
    }
}

/// 완성 결과 → 편집기 항목(캐럿 자리는 `$0`).
fn to_items(list: &lumi_jsassist::complete::Completions, rope: &Rope) -> Vec<CompletionItem> {
    let range = lsp_types::Range { start: rope.offset_to_position(list.replace.start), end: rope.offset_to_position(list.replace.end) };
    list.items
        .iter()
        // DB 스크립트용 항목(프로필·테이블·머리 지시어 …)과 문구가 없는 스니펫은 뺀다
        .filter(|it| matches!(it.kind, ItemKind::Function | ItemKind::Method | ItemKind::Property | ItemKind::Global | ItemKind::Variable | ItemKind::Keyword))
        .map(|it| {
            let (new_text, snippet) = match it.caret {
                Some(k) if k < it.insert.len() && it.insert.is_char_boundary(k) && !it.insert.contains('$') => (format!("{}$0{}", &it.insert[..k], &it.insert[k..]), true),
                _ => (it.insert.clone(), false),
            };
            CompletionItem {
                label: it.label.clone(),
                kind: Some(lsp_kind(it.kind)),
                detail: it.detail.clone().filter(|d| !d.is_empty()),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text })),
                insert_text_format: snippet.then_some(InsertTextFormat::SNIPPET),
                ..Default::default()
            }
        })
        .collect()
}

pub(crate) struct ScCompletion;

impl CompletionProvider for ScCompletion {
    fn completions(&self, text: &Rope, offset: usize, trigger: CompletionContext, _window: &mut Window, cx: &mut App) -> Task<Result<CompletionResponse>> {
        let rope = text.clone();
        let src = text.to_string();
        // 앱 기능 이름(`sc.invoke('` 안)
        if let Some((replace, names)) = invoke_names(&src, offset) {
            let range = lsp_types::Range { start: rope.offset_to_position(replace.start), end: rope.offset_to_position(replace.end) };
            let items = names
                .into_iter()
                .map(|(name, perm)| CompletionItem {
                    label: name.to_string(),
                    kind: Some(CompletionItemKind::FUNCTION),
                    detail: (!perm.is_empty()).then(|| perm.to_string()),
                    text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text: name.to_string() })),
                    ..Default::default()
                })
                .collect();
            return Task::ready(Ok(CompletionResponse::Array(items)));
        }
        let explicit = trigger.trigger_kind == lsp_types::CompletionTriggerKind::INVOKED;
        cx.spawn(async move |cx| {
            let list = cx.background_executor().spawn(async move { lumi_jsassist::complete::complete(&src, offset, api(), &NoEnv, Options { explicit }) }).await;
            Ok(CompletionResponse::Array(to_items(&list, &rope)))
        })
    }

    fn is_completion_trigger(&self, _offset: usize, new_text: &str, _cx: &mut App) -> bool {
        let mut chars = new_text.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => c.is_alphabetic() || matches!(c, '_' | '$' | '.' | '\'' | '"' | '`'),
            _ => false,
        }
    }
}

pub(crate) struct ScHover;

impl HoverProvider for ScHover {
    fn hover(&self, text: &Rope, offset: usize, _window: &mut Window, cx: &mut App) -> Task<Result<Option<lsp_types::Hover>>> {
        let src = text.to_string();
        let rope = text.clone();
        let en = lumi_i18n::global().locale() == "en";
        cx.spawn(async move |cx| {
            let h = cx.background_executor().spawn(async move { lumi_jsassist::hover::hover(&src, offset, api()) }).await;
            let Some(h) = h else { return Ok(None) };
            let md = match h.entry.map(|e| &api().entries[e]) {
                Some(e) => {
                    let mut s = format!("```js\n{}\n```", e.sig.trim());
                    let sum = e.summary(en).trim();
                    if !sum.is_empty() {
                        s.push_str(&format!("\n\n{sum}"));
                    }
                    s
                }
                None => match h.ty.as_deref() {
                    Some(ty) => format!("```js\n{}: {}\n```", h.name, ty.trim_start_matches(lumi_jsassist::infer::BUILTIN_PREFIX)),
                    None => return Ok(None),
                },
            };
            let range = lsp_types::Range { start: rope.offset_to_position(h.range.start), end: rope.offset_to_position(h.range.end) };
            Ok(Some(lsp_types::Hover { contents: lsp_types::HoverContents::Markup(lsp_types::MarkupContent { kind: lsp_types::MarkupKind::Markdown, value: md }), range: Some(range) }))
        })
    }
}

/// 구문 오류(편집기 밑줄·여백 표식).
pub(crate) fn syntax_diagnostics(text: &str, rope: &Rope) -> Vec<Diagnostic> {
    lumi_jsassist::diag::syntax_diagnostics(text, None)
        .into_iter()
        .map(|d| {
            let (a, b) = (d.range.start.min(rope.len()), d.range.end.min(rope.len()));
            Diagnostic::new(rope.offset_to_position(a)..rope.offset_to_position(b), d.message).with_severity(DiagnosticSeverity::Error)
        })
        .collect()
}

/// 구문 오류를 편집기에 다시 건다(글이 바뀔 때).
pub(crate) fn refresh_syntax(editor: &Entity<EditorState>, cx: &mut App) {
    editor.update(cx, |s, cx| {
        let rope = s.text().clone();
        let diags = syntax_diagnostics(&rope.to_string(), &rope);
        if let Some(set) = s.diagnostics_mut() {
            set.reset(&rope);
            set.extend(diags);
        }
        cx.notify();
    });
}

/// 편집기에 완성·마우스 설명을 단다(`.js` 파일일 때).
pub(crate) fn attach(editor: &Entity<EditorState>, cx: &mut App) {
    editor.update(cx, |s, cx| {
        s.set_diagnostic_marks(true, cx);
        let lsp = s.lsp_mut();
        lsp.completion_provider = Some(Rc::new(ScCompletion));
        lsp.hover_provider = Some(Rc::new(ScHover));
        lsp.completion_menu.max_width = px(520.);
    });
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    fn labels(src: &str) -> Vec<String> {
        let list = lumi_jsassist::complete::complete(src, src.len(), api(), &NoEnv, Options { explicit: true });
        list.items.iter().map(|i| i.label.clone()).collect()
    }

    #[test]
    fn api_table_parses_and_completes_members() {
        assert!(api().entries.len() >= 15, "API 표를 읽었다");
        let sc = labels("sc.");
        for m in ["invoke", "operation", "app", "status", "notify"] {
            assert!(sc.iter().any(|l| l == m), "sc. → {m}: {sc:?}");
        }
        let app = labels("sc.app.");
        assert!(app.iter().any(|l| l == "describe") && app.iter().any(|l| l == "run"), "{app:?}");
        let status = labels("await sc.status.");
        assert!(status.iter().any(|l| l == "set"), "{status:?}");
        let global = labels("s");
        assert!(global.iter().any(|l| l == "sc"), "{global:?}");
    }

    #[test]
    fn invoke_string_offers_app_functions() {
        let src = "const r = await sc.invoke('text.";
        let (range, names) = invoke_names(src, src.len()).expect("invoke 문자열 안");
        assert_eq!(&src[range], "text.");
        let only: Vec<&str> = names.iter().map(|n| n.0).collect();
        assert!(only.contains(&"text.get") && only.contains(&"text.replace") && !only.contains(&"document.new"), "{only:?}");
        assert!(names.iter().any(|n| *n == ("text.replace", "text.write")), "권한이 함께 나온다");
        // 빈 글이면 모두
        let src = "await sc.invoke(\"";
        assert_eq!(invoke_names(src, src.len()).unwrap().1.len(), md_studio_scripts::OPS.len());
        // 낱말 가운데 조각으로도(`.` 뒤)
        let src = "sc.invoke('repl";
        assert_eq!(invoke_names(src, src.len()).unwrap().1.iter().map(|n| n.0).collect::<Vec<_>>(), ["text.replace"]);
        // 다른 함수의 문자열·둘째 인자는 아니다
        assert!(invoke_names("console.log('text.", 18).is_none());
        let src = "sc.invoke('text.get', { doc: '";
        assert!(invoke_names(src, src.len()).is_none());
    }
}
