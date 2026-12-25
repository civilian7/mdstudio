//! 편집 > JSON/XML 서식 정리·한 줄로 줄이기. 원본 `LumiMD.CodeFormat`(`MdFormatCode`)과 탭의 「서식 정리」·「줄이기」.
//!
//! 원본은 `.json`·`.xml` 파일을 연 탭 전체에 썼다. 여기서는 마크다운 편집기라 대상을 넓혔다(원본 보강):
//! 1. 고른 글이 있으면 그것(갈래 = 그 자리 코드 블록의 언어 → 파일 확장자 → 첫 글자 `{`·`[`이면 JSON, `<`이면 XML)
//! 2. 없으면 캐럿이 든 ```` ```json ````·```` ```xml ```` 코드 블록의 안쪽
//! 3. 그것도 아니면 파일 확장자가 `.json`·`.xml`이면 문서 전체
//!
//! `.jsonl`·`.ndjson` 파일은 대상이 없다: 한 줄이 값 하나라 펼치면 형식이 깨진다(고른 글도).
//!
//! 문법이 틀리면 고치지 않고 「N줄 M칸: 까닭」(문서 줄 기준)을 알린다. 바꾼 결과는 편집 한 번(Ctrl+Z 한 번).
//! 들여쓰기는 원본 기본값 2칸.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_document::scan::{fence_lines, is_fence_line, split_lines};
use md_studio_structure::codeformat::{CodeKind, ErrorKind, FormatError, format_code};

gpui_kit::actions!(md_structure_code, [FormatCode, MinifyCode]);

const INDENT: usize = 2;

pub(super) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    let edit = lumi_shell::actions::menus::EDIT;
    reg.register(ActionSpec::new("edit.code_format", FormatCode).icon(Lucide::Braces).menu(edit, 760).enabled_when(crate::menu_ctx::write))?;
    reg.register(ActionSpec::new("edit.code_minify", MinifyCode).icon(Lucide::Minimize2).menu(edit, 770).enabled_when(crate::menu_ctx::write))?;
    Ok(())
}

pub(super) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &FormatCode, cx| crate::with_window(cx, |w, cx| run(false, w, cx)));
    cx.on_action(|_: &MinifyCode, cx| crate::with_window(cx, |w, cx| run(true, w, cx)));
}

/// 서식을 정리할 JSON/XML 글이 있는가(본문 팝업이 항목을 보일지 정한다).
pub(crate) fn target_exists(text: &str, sel: std::ops::Range<usize>, caret: usize, path_ext: Option<&str>) -> bool {
    pick_target(text, sel, caret, path_ext).is_some()
}

/// 서식을 정리할 자리: 바이트 범위·갈래·그 글이 시작하는 문서 줄(0부터).
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub range: std::ops::Range<usize>,
    pub kind: CodeKind,
    pub first_line: usize,
}

fn line_start(text: &str, line: usize) -> usize {
    crate::outline::line_offset(text, line)
}

/// 그 줄이 든 코드 블록: (여는 줄, 닫는 줄 — 없으면 문서 끝 다음 줄). 블록 밖이면 `None`.
fn fence_block(lines: &[&str], fence: &[bool], line: usize) -> Option<(usize, usize)> {
    if !fence.get(line).copied().unwrap_or(false) {
        return None;
    }
    let mut a = line;
    while a > 0 && fence[a - 1] {
        a -= 1;
    }
    let mut b = line;
    while b + 1 < fence.len() && fence[b + 1] {
        b += 1;
    }
    let close = if b > a && is_fence_line(lines[b]) { b } else { lines.len() };
    Some((a, close))
}

fn fence_info(line: &str) -> &str {
    line.trim_start().trim_start_matches(['`', '~']).split_whitespace().next().unwrap_or("")
}

fn sniff(text: &str) -> Option<CodeKind> {
    match text.trim_start().chars().next()? {
        '{' | '[' => Some(CodeKind::Json),
        '<' => Some(CodeKind::Xml),
        _ => None,
    }
}

/// 대상 고르기(위 머리말의 차례). `path_ext`는 파일 확장자.
pub(crate) fn pick_target(text: &str, sel: std::ops::Range<usize>, caret: usize, path_ext: Option<&str>) -> Option<Target> {
    let lines = split_lines(text);
    let fence = fence_lines(text);
    let line_of = |at: usize| text[..at.min(text.len())].matches('\n').count();
    // JSON Lines: 줄 바꿈이 값의 경계라 펼치거나 합치면 안 된다
    if path_ext.is_some_and(|e| ["jsonl", "ndjson"].iter().any(|x| e.trim_start_matches('.').eq_ignore_ascii_case(x))) {
        return None;
    }
    let ext_kind = path_ext.and_then(CodeKind::from_name);
    if !sel.is_empty() {
        let first_line = line_of(sel.start);
        let block_kind = fence_block(&lines, &fence, first_line).and_then(|(a, _)| CodeKind::from_name(fence_info(lines[a])));
        let kind = block_kind.or(ext_kind).or_else(|| sniff(&text[sel.clone()]))?;
        return Some(Target { range: sel, kind, first_line });
    }
    let caret_line = line_of(caret);
    if let Some((a, close)) = fence_block(&lines, &fence, caret_line)
        && let Some(kind) = CodeKind::from_name(fence_info(lines[a]))
        && close > a + 1
        && caret_line > a
        && caret_line < close
    {
        let start = line_start(text, a + 1);
        // 닫는 울타리 줄 앞의 줄바꿈은 남긴다
        let end = if close >= lines.len() { text.len() } else { line_start(text, close).saturating_sub(1) };
        return Some(Target { range: start..end.max(start), kind, first_line: a + 1 });
    }
    ext_kind.map(|kind| Target { range: 0..text.len(), kind, first_line: 0 })
}

fn reason(kind: &ErrorKind) -> String {
    let what = |w: &str| t!(&format!("codefmt.what-{w}"));
    match kind {
        ErrorKind::JsonUnicode => t!("codefmt.JsonUnicode"),
        ErrorKind::JsonEscape(a) => t!("codefmt.JsonEscape", arg = a.clone()),
        ErrorKind::StrEol => t!("codefmt.StrEol"),
        ErrorKind::StrOpen => t!("codefmt.StrOpen"),
        ErrorKind::UnexpectedChar(a) => t!("codefmt.UnexpectedChar", arg = a.clone()),
        ErrorKind::BadValue(a) => t!("codefmt.BadValue", arg = a.clone()),
        ErrorKind::StrayCloser(a) => t!("codefmt.StrayCloser", arg = a.clone()),
        ErrorKind::CloserMismatch(a) => t!("codefmt.CloserMismatch", arg = a.clone()),
        ErrorKind::KeyString => t!("codefmt.KeyString"),
        ErrorKind::Colon => t!("codefmt.Colon"),
        ErrorKind::Trailing => t!("codefmt.Trailing"),
        ErrorKind::CommaOrClose => t!("codefmt.CommaOrClose"),
        ErrorKind::UnclosedBracket => t!("codefmt.UnclosedBracket"),
        ErrorKind::NoValue => t!("codefmt.NoValue"),
        ErrorKind::Unterminated(w) => t!("codefmt.Unterminated", arg = what(w)),
        ErrorKind::LtInTag => t!("codefmt.LtInTag"),
        ErrorKind::TagOpen => t!("codefmt.TagOpen"),
        ErrorKind::DeclOpen => t!("codefmt.DeclOpen"),
        ErrorKind::TextOutsideRoot => t!("codefmt.TextOutsideRoot"),
        ErrorKind::LtAtEnd => t!("codefmt.LtAtEnd"),
        ErrorKind::CdataOutsideRoot => t!("codefmt.CdataOutsideRoot"),
        ErrorKind::StrayEndTag => t!("codefmt.StrayEndTag"),
        ErrorKind::EndTagMismatch { got, open } => t!("codefmt.EndTagMismatch", arg = got.clone(), open = open.clone()),
        ErrorKind::NoTagName => t!("codefmt.NoTagName"),
        ErrorKind::MultiRoot => t!("codefmt.MultiRoot"),
        ErrorKind::UnclosedTag(a) => t!("codefmt.UnclosedTag", arg = a.clone()),
        ErrorKind::NoRoot => t!("codefmt.NoRoot"),
    }
}

fn run(minify: bool, window: &mut Window, cx: &mut App) {
    let Some(editor) = crate::editor_ops::active_editor(cx) else { return };
    let (text, sel, caret) = {
        let e = editor.read(cx);
        (e.value().to_string(), e.selected_range(), e.cursor())
    };
    let path = crate::editor_ops::path(cx);
    let ext = path.as_deref().and_then(|p| p.extension()).and_then(|e| e.to_str()).map(str::to_string);
    let Some(target) = pick_target(&text, sel, caret, ext.as_deref()) else {
        window.push_notification(Notification::info(t!("codefmt.no-target")), cx);
        return;
    };
    let src = &text[target.range.clone()];
    match format_code(target.kind, src, minify, INDENT) {
        Ok(out) if out == src => window.push_notification(Notification::info(t!("codefmt.same")), cx),
        Ok(out) => {
            crate::editor_ops::replace_range(target.range.clone(), &out, Some(0), window, cx);
            window.push_notification(Notification::success(t!("codefmt.done")), cx);
        }
        Err(FormatError { line, col, kind }) => {
            let msg = t!("codefmt.error", line = target.first_line + line, col = col, reason = reason(&kind));
            window.push_notification(Notification::error(msg), cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CodeKind, pick_target};

    #[test]
    fn targets() {
        let t = "글\n```json\n{\"a\":1}\n```\n끝\n";
        let caret = t.find("\"a\"").unwrap();
        let got = pick_target(t, caret..caret, caret, Some("md")).unwrap();
        assert_eq!((&t[got.range.clone()], got.kind, got.first_line), ("{\"a\":1}", CodeKind::Json, 2));
        // 블록 밖 + md 문서: 대상 없음
        assert!(pick_target(t, 0..0, 0, Some("md")).is_none());
        // 고른 글: 첫 글자로 갈래
        let x = "<a><b/></a>";
        assert_eq!(pick_target(x, 0..x.len(), 0, Some("md")).unwrap().kind, CodeKind::Xml);
        // .json 문서 전체
        assert_eq!(pick_target("[1]", 0..0, 0, Some("json")).unwrap().range, 0..3);
        // JSON Lines 는 문서 전체도 고른 줄도 대상이 아니다
        let lines = "{\"a\":1}\n{\"a\":2}\n";
        assert_eq!(pick_target(lines, 0..0, 0, Some("jsonl")), None);
        assert_eq!(pick_target(lines, 0..7, 0, Some("JSONL")), None);
    }
}
