//! 소스 자동 완성 공급자(일부): 울타리 언어 이름·`[[#` 문서 안 제목. 규칙은 `md_studio_editing::complete`.
//! 원본 `TMdSourceCompletion`. 편집기마다 [`attach`]가 한 번 붙인다.
//! 그 밖의 자리(`[[#^` 블록 아이디·`:` 기호·직접 부를 때 문법 조각)는 `md_studio_structure::complete_extra`(묶음 G).

use std::rc::Rc;

use anyhow::Result;
use gpui_kit::component::input::{CompletionProvider, EditorState, Rope, RopeExt as _};
use gpui_kit::{App, Entity, Task, Window};
use lsp_types::{CompletionContext, CompletionItem, CompletionItemKind, CompletionResponse, CompletionTextEdit, TextEdit};
use lumi_i18n::t;
use md_studio_editing::complete::{Detail, complete, is_trigger};

struct MdCompletion;

fn detail(d: &Detail) -> String {
    match d {
        Detail::Special(name) => t!(&format!("complete.fence.{}", name.replace('-', "_"))),
        Detail::Language => t!("complete.language"),
        Detail::PlainLanguage => t!("complete.language_plain"),
        Detail::Heading { level, line } => t!("complete.heading", level = *level, line = *line),
    }
}

/// 캐럿 줄 조각이 `md_studio_editing::complete` 의 어느 자리인가(그 규칙을 줄만으로 미리 가른다 — 같은 조건).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineSpot {
    /// 울타리 줄(` ``` ` 뒤 언어 이름) — 줄만 본다.
    Fence,
    /// 닫히지 않은 `[[…#` — 문서의 제목 목록이 필요하다.
    WikiHeading,
    Other,
}

fn line_spot(before: &str) -> LineSpot {
    if before.trim_start().starts_with("```") {
        return LineSpot::Fence;
    }
    let Some(wiki) = before.rfind("[[") else { return LineSpot::Other };
    let after = &before[wiki + 2..];
    if after.contains("]]") || after.contains('|') || !after.contains('#') {
        return LineSpot::Other;
    }
    LineSpot::WikiHeading
}

impl CompletionProvider for MdCompletion {
    fn completions(&self, text: &Rope, offset: usize, trigger: CompletionContext, _window: &mut Window, cx: &mut App) -> Task<Result<CompletionResponse>> {
        // 글자마다 불린다: 캐럿 줄 조각만 먼저 보고, 문서 전체가 있어야 답하는 자리(`[[#` 제목·`[[#^` 블록 아이디·직접 부른
        // 보통 자리)에서만 글을 편다. 예전에는 줄에 `[[` 나 `:` 가 있기만 하면 타자마다 글 전체를 복사했다(docs/94 속도 5).
        let row = text.offset_to_point(offset).row;
        let line_start = text.line_start_offset(row);
        let before = text.slice(line_start..offset).to_string();
        let invoked = trigger.trigger_kind == lsp_types::CompletionTriggerKind::INVOKED;
        // 설정 「자동 완성」 칸(묶음 N, `[complete]`): 저절로 열기 끄면 Ctrl+Space 로만, 종류별 끄기
        let want = crate::look_prefs::complete(cx);
        if !invoked && !want.auto_popup {
            return Task::ready(Ok(CompletionResponse::Array(Vec::new())));
        }
        let found = match line_spot(&before) {
            // 울타리 언어 이름은 줄만 본다 — 줄 조각으로 묻고 바꿀 범위만 문서 자리로 옮긴다
            LineSpot::Fence => complete(&before, before.len(), invoked).map(|mut c| {
                c.replace = line_start + c.replace.start..line_start + c.replace.end;
                c
            }),
            LineSpot::WikiHeading => complete(&text.to_string(), offset, invoked),
            LineSpot::Other => None,
        };
        let found = found.map(|mut c| {
            c.items.retain(|i| match i.detail {
                Detail::Heading { .. } => want.link_targets,
                Detail::Special(_) | Detail::Language | Detail::PlainLanguage => want.code_languages,
            });
            c
        }).filter(|c| !c.items.is_empty());
        if found.is_none() && (invoked || before.contains("[[#^") || before.contains(':')) {
            use md_studio_structure::complete_extra::{self, LineAnswer};
            let recent = lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.insert.recent_symbols.clone()).unwrap_or_default();
            // 기호(`:`)는 줄 조각만으로 끝난다. 블록 아이디·직접 부른 보통 자리만 문서 전체를 편다
            let extra = match complete_extra::complete_in_line(&before, line_start, invoked, &recent) {
                LineAnswer::Done(c) => c,
                LineAnswer::NeedsDocument => complete_extra::complete(&text.to_string(), offset, invoked, &recent),
            };
            if let Some(mut extra) = extra {
                use md_studio_structure::complete_extra::Kind;
                // 보통 자리(문법 조각 갈래)에서 직접 부르면 코드 조각도 함께(원본 `completeSnippets`, 상용구 갈래는 2026-11-06 제거)
                let plain = invoked && extra.items.iter().all(|i| matches!(i.kind, Kind::Syntax | Kind::CodeBlock));
                extra.items.retain(|i| match i.kind {
                    Kind::Block => want.link_targets,
                    Kind::Symbol => want.symbols,
                    Kind::Syntax | Kind::CodeBlock => want.syntax,
                });
                let mut items = extra_items(text, extra);
                if plain && want.snippets {
                    items.extend(named_items(text, offset, &before, cx));
                }
                return Task::ready(Ok(CompletionResponse::Array(items)));
            }
        }
        let items = match found {
            Some(c) => {
                let range = lsp_types::Range { start: text.offset_to_position(c.replace.start), end: text.offset_to_position(c.replace.end) };
                c.items
                    .iter()
                    .map(|i| CompletionItem {
                        label: i.label.clone(),
                        kind: Some(match i.detail {
                            Detail::Heading { .. } => CompletionItemKind::REFERENCE,
                            _ => CompletionItemKind::KEYWORD,
                        }),
                        detail: Some(detail(&i.detail)),
                        // 원본처럼 우리가 이미 거른 차례(특수 이름 먼저)를 지킨다
                        sort_text: None,
                        text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text: i.insert.clone() })),
                        ..Default::default()
                    })
                    .collect()
            }
            None => Vec::new(),
        };
        Task::ready(Ok(CompletionResponse::Array(items)))
    }

    fn is_completion_trigger(&self, _offset: usize, new_text: &str, _cx: &mut App) -> bool {
        is_trigger(new_text)
    }
}

/// 나머지 자리 후보 → LSP 항목(캐럿 자리가 있으면 `$0` 꼴 스니펫).
fn extra_items(text: &Rope, c: md_studio_structure::complete_extra::Completions) -> Vec<CompletionItem> {
    use md_studio_structure::complete_extra::Kind;
    let range = lsp_types::Range { start: text.offset_to_position(c.replace.start), end: text.offset_to_position(c.replace.end) };
    c.items
        .into_iter()
        .enumerate()
        .map(|(n, i)| {
            let (new_text, format) = match i.caret {
                Some(at) => {
                    // 포크는 `$0`(삽입 뒤 캐럿)만 안다 — 이스케이프는 없다
                    (format!("{}$0{}", &i.insert[..at], &i.insert[at..]), Some(lsp_types::InsertTextFormat::SNIPPET))
                }
                None => (i.insert.clone(), None),
            };
            let detail = match i.kind {
                Kind::Syntax => t!(&format!("complete-extra.syntax.{}", i.detail)),
                Kind::CodeBlock => t!("complete-extra.codeblock", lang = i.detail.clone()),
                Kind::Block | Kind::Symbol => i.detail.clone(),
            };
            CompletionItem {
                label: i.label,
                kind: Some(match i.kind {
                    Kind::Block => CompletionItemKind::REFERENCE,
                    Kind::Symbol => CompletionItemKind::TEXT,
                    Kind::Syntax | Kind::CodeBlock => CompletionItemKind::SNIPPET,
                }),
                detail: Some(detail),
                // 우리가 정한 차례(최근 기호·문법 먼저)를 지킨다
                sort_text: Some(format!("{n:05}")),
                filter_text: None,
                insert_text_format: format,
                text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text })),
                ..Default::default()
            }
        })
        .collect()
}

/// 캐럿 앞 낱말(공백·문장 부호가 아닌 글자 — 한글 준말도): (시작 바이트, 낱말).
fn word_before(before: &str) -> (usize, &str) {
    let start = before.char_indices().rev().take_while(|(_, c)| c.is_alphanumeric() || *c == '_' || *c == '-').last().map_or(before.len(), |(i, _)| i);
    (start, &before[start..])
}

/// 코드 조각(서식 `snippets`)의 부를 이름: 검색어의 첫 영문 낱말, 없으면 이름(원본 `SnippetTemplateEntries`·`FirstAsciiWord`).
fn snippet_keyword(t: &md_studio_files::templates::Template) -> String {
    t.keywords
        .split(|c: char| c.is_whitespace() || c == ',')
        .find(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        .map_or_else(|| t.name.clone(), str::to_string)
}

/// 낱말이 부를 이름의 앞부분인가(대소문자 무시, 빈 낱말이면 모두).
fn calls(key: &str, word: &str) -> bool {
    word.is_empty() || key.to_lowercase().starts_with(&word.to_lowercase())
}

/// 코드 조각 후보(원본 `TMdSourceCompletion`의 조각 갈래, 목록에서 고를 때만 들어간다). 상용구 갈래는 제거(2026-11-06 사용자 결정).
fn named_items(text: &Rope, offset: usize, before: &str, cx: &App) -> Vec<CompletionItem> {
    const MAX: usize = 60;
    let (start, word) = word_before(before);
    let start = offset - (before.len() - start);
    let range = lsp_types::Range { start: text.offset_to_position(start), end: text.offset_to_position(offset) };
    let edit = |label: String, body: String, caret: Option<usize>, detail: String, n: usize| {
        let (new_text, format) = match caret.filter(|&c| c <= body.len() && body.is_char_boundary(c)) {
            Some(at) => (format!("{}$0{}", &body[..at], &body[at..]), Some(lsp_types::InsertTextFormat::SNIPPET)),
            None => (body, None),
        };
        CompletionItem {
            label,
            kind: Some(CompletionItemKind::SNIPPET),
            detail: Some(detail),
            sort_text: Some(format!("z{n:05}")),
            insert_text_format: format,
            text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text })),
            ..Default::default()
        }
    };
    let mut out = Vec::new();
    for t in crate::templates_ui::load(md_studio_files::templates::Kind::Snippet, cx) {
        if out.len() >= MAX {
            break;
        }
        let key = snippet_keyword(&t);
        if !calls(&key, word) {
            continue;
        }
        let Some((body, caret)) = crate::templates_ui::expanded(&t, cx) else { continue };
        let n = out.len();
        out.push(edit(key, body, caret, t!("complete.snippet", name = t.name.clone()), n));
    }
    out
}

#[cfg(test)]
pub(crate) fn named_items_for_test(text: &Rope, offset: usize, before: &str, cx: &App) -> Vec<CompletionItem> {
    named_items(text, offset, before, cx)
}

/// 편집기에 완성 공급자를 단다(이미 다른 공급자가 있으면 두고 손대지 않는다).
pub(super) fn attach(editor: &Entity<EditorState>, cx: &mut App) {
    editor.update(cx, |s, _| {
        let lsp = s.lsp_mut();
        if lsp.completion_provider.is_none() {
            lsp.completion_provider = Some(Rc::new(MdCompletion));
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn named_items_word_and_keyword_rules() {
        use super::{calls, snippet_keyword, word_before};
        assert_eq!(word_before("안녕 인사"), (7, "인사"));
        assert_eq!(word_before("a (sig"), (3, "sig"));
        assert_eq!(word_before("끝 "), (4, ""));
        let t = |kw: &str| md_studio_files::templates::Template {
            category: String::new(),
            name: "회의록".into(),
            summary: String::new(),
            keywords: kw.into(),
            path: Default::default(),
            save_as: String::new(),
            order: 0,
            user: false,
            key: String::new(),
        };
        assert_eq!(snippet_keyword(&t("회의 meeting notes")), "meeting");
        assert_eq!(snippet_keyword(&t("회의")), "회의록");
        assert!(calls("Meeting", "mee") && calls("x", "") && !calls("sig", "meet"));
    }

    /// 줄 조각으로 미리 가른 자리가 문서 전체로 물은 답과 어긋나지 않는다(docs/94 속도 5): 「다른 자리」면 답이 없고,
    /// 울타리 줄은 줄만으로 물어도 같은 후보·같은 문서 범위다.
    #[test]
    fn line_spot_agrees_with_the_whole_document_answer() {
        use super::{LineSpot, line_spot};
        use md_studio_editing::complete::complete;
        let doc = "# 제목 하나\n\n글 [[닫힌]] 링크\n\n";
        let lines = ["```p", "  ```", "```", "[[#제", "[[문서#제", "[[문서|이름#", "[[닫힌]] 뒤 : 글", "보통 글 :sm", "한글 [[#^블록", "[[", "글 `[[#`"];
        for line in lines {
            for invoked in [false, true] {
                let text = format!("{doc}{line}");
                let whole = complete(&text, text.len(), invoked);
                match line_spot(line) {
                    LineSpot::Other => assert!(whole.is_none(), "{line:?} 는 문서를 읽어야 답이 나온다"),
                    LineSpot::Fence => {
                        let part = complete(line, line.len(), invoked).map(|mut c| {
                            c.replace = doc.len() + c.replace.start..doc.len() + c.replace.end;
                            c
                        });
                        assert_eq!(part.as_ref().map(|c| (&c.replace, c.items.len())), whole.as_ref().map(|c| (&c.replace, c.items.len())), "{line:?}");
                    }
                    LineSpot::WikiHeading => {}
                }
            }
        }
        assert_eq!(line_spot("[[#제"), LineSpot::WikiHeading);
        assert_eq!(line_spot("보통 글 [[닫힌]] 뒤"), LineSpot::Other);
    }

    use gpui_kit::component::highlighter::LanguageRegistry;
    use md_studio_editing::complete::{FENCE_LANGUAGES, FENCE_PLAIN};

    /// 울타리 이름 완성의 「구문 강조」/「강조 없음」 표시가 이 앱의 tree-sitter 문법(정적으로 켠 문법)과
    /// 맞는다(13차). `text` 는 문법 없는 평문으로 등록돼 있다.
    #[test]
    fn fence_language_details_match_the_compiled_grammars() {
        crate::code_colors::install();
        for name in FENCE_LANGUAGES {
            let colored = LanguageRegistry::singleton().language(name).is_some_and(|c| c.has_grammar());
            assert_eq!(colored, !FENCE_PLAIN.contains(&name), "{name}: 칠함={colored}");
        }
        assert!(FENCE_PLAIN.iter().all(|p| FENCE_LANGUAGES.contains(p)));
    }
}
