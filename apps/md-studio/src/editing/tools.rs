//! 도구 메뉴: 제목 번호·자동 교정·문서 정보. 원본 `TMdEditActions.RunNumberHeadings`·`RunAutoFix`,
//! `LumiMD.DocStats`(문서 정보 창).
//!
//! 원본 규칙:
//! - 제목이 없으면 창을 띄우지 않고 까닭만 알린다(고를 것도 넣을 것도 없다).
//! - 고르는 창은 **지난번 서식으로** 연다(세션 동안 기억). 번호는 처음에 「1.」 서식 — 「번호 제거」가 골라진 채 뜨면
//!   그대로 확인을 누른 사람의 번호가 지워진다.
//! - 결과는 반드시 말한다: 고친 링크 수, 고친 것과 남긴 것을 한 줄에.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{DialogWidth, button_row, close_button, form_dialog, row_gap};
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_editing::autofix::{FixReport, auto_fix_with_newline, detect};
use md_studio_editing::edits::edits_from_lines;
use md_studio_editing::numbering::{NumberStyle, number_headings};
use md_studio_editing::stats::scan_stats;
use md_studio_editing::headings;

use super::{Kind, TOOLS_MENU, caret_line, has_doc, notify, picker, text_and_lines, with_editor};
use crate::area::AreaHandle;

gpui_kit::actions!(md_tools, [NumberHeadings, AutoFix, DocInfo, DrawBoxTree]);

/// 세션 동안 기억하는 서식(원본 `FNumberStyle`).
struct LastStyles {
    number: NumberStyle,
}
impl Global for LastStyles {}
impl Default for LastStyles {
    fn default() -> Self {
        Self { number: NumberStyle::Decimal }
    }
}

pub(super) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.register(ActionSpec::new("tools.number_headings", NumberHeadings).icon(Lucide::ListOrdered).menu(TOOLS_MENU, 110).enabled_when(crate::menu_ctx::write))?;
    reg.register(ActionSpec::new("tools.autofix", AutoFix).icon(Lucide::Sparkles).key("f7").menu(TOOLS_MENU, 200).enabled_when(crate::menu_ctx::write))?;
    reg.register(
        ActionSpec::new("tools.box_tree", DrawBoxTree).icon(Lucide::FolderTree).menu(TOOLS_MENU, 210).enabled_when(crate::menu_ctx::write),
    )?;
    reg.register(ActionSpec::new("tools.doc_info", DocInfo).icon(Lucide::Info).menu(TOOLS_MENU, 300).enabled_when(has_doc))?;
    Ok(())
}

/// 서식 이름(창의 목록·알림).
fn style_label(style: NumberStyle) -> String {
    let name = t!(&format!("numbering.style.{}", style.id()));
    match style.sample() {
        "" => name,
        s => format!("{name}  {s}"),
    }
}

pub(super) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &NumberHeadings, cx| with_editor(cx, number));
    cx.on_action(|_: &AutoFix, cx| with_editor(cx, run_autofix));
    cx.on_action(|_: &DrawBoxTree, cx| with_editor(cx, draw_box_tree));
    cx.on_action(|_: &DocInfo, cx| with_editor(cx, |_, w, cx| open_doc_info(w, cx)));
}

fn number(editor: Entity<gpui_kit::component::input::EditorState>, window: &mut Window, cx: &mut App) {
    let text = editor.read(cx).text().to_string();
    let heads = headings(&text);
    if heads.is_empty() {
        notify(Kind::Info, t!("numbering.no_headings"), window, cx);
        return;
    }
    let styles = NumberStyle::ALL.to_vec();
    let initial = styles.iter().position(|s| *s == cx.default_global::<LastStyles>().number).unwrap_or(1);
    let labels = styles.iter().map(|s| style_label(*s)).collect();
    let (prev_heads, prev_styles) = (heads, styles.clone());
    let target = editor.downgrade();
    picker::open(
        || t!("numbering.title"),
        labels,
        initial,
        move |i| md_studio_editing::numbering::preview_lines(&prev_heads, prev_styles[i]),
        move |i, window, cx| {
            let style = styles[i];
            cx.default_global::<LastStyles>().number = style;
            let Some(editor) = target.upgrade() else { return };
            let (text, mut lines) = text_and_lines(&editor, cx);
            let report = number_headings(&mut lines, style);
            if report.headings > 0 {
                let new: Vec<Option<String>> = lines.into_iter().map(Some).collect();
                let edits = edits_from_lines(&text, &new);
                editor.update(cx, |e, cx| {
                    crate::tab_flags::guarded_edits(e, edits, window, cx);
                    e.focus(window, cx);
                });
            }
            let mut msg = match (report.headings, style) {
                (0, NumberStyle::None) => t!("numbering.none_to_strip"),
                (0, _) => t!("numbering.no_headings"),
                (n, NumberStyle::None) => t!("numbering.stripped", count = n),
                (n, _) => t!("numbering.applied", count = n),
            };
            if report.links > 0 {
                msg = t!("numbering.with_links", message = msg, count = report.links);
            }
            let kind = if report.headings > 0 { Kind::Success } else { Kind::Info };
            notify(kind, msg, window, cx);
        },
        window,
        cx,
    );
}

fn fix_summary(r: &FixReport) -> String {
    if r.total == 0 {
        return t!("autofix.nothing");
    }
    let head = if r.fixed == 0 { t!("autofix.none_fixable") } else { t!("autofix.fixed", count = r.fixed) };
    let mut rest = Vec::new();
    if r.uncertain > 0 {
        rest.push(t!("autofix.uncertain", count = r.uncertain));
    }
    if r.unfixable > 0 {
        rest.push(t!("autofix.manual", count = r.unfixable));
    }
    if rest.is_empty() { t!("autofix.summary", head = head) } else { t!("autofix.summary_rest", head = head, rest = rest.join(", ")) }
}

fn run_autofix(editor: Entity<gpui_kit::component::input::EditorState>, window: &mut Window, cx: &mut App) {
    let (text, lines) = text_and_lines(&editor, cx);
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let mut issues = detect(&refs);
    // 원본처럼 린트가 낸 문제 **전부**를 넘긴다 — 답이 문서 밖인 규칙(MD042·045·057 …)은 「직접 고쳐야 함」으로 센다.
    // 린트를 꺼 두었으면 고칠 수 있는 규칙만(목차 「문제」와 같은 목록).
    if crate::manage::editor_prefs::lint_on(cx) {
        let dir = crate::editor_ops::path(cx).and_then(|p| p.parent().map(|d| d.to_path_buf()));
        issues.extend(
            md_studio_structure::lint::report_with_files(&text, dir.as_deref(), |p| p.exists())
                .into_iter()
                .map(|r| md_studio_editing::autofix::Issue { rule: r.rule, line: r.line }),
        );
    }
    let result = auto_fix_with_newline(&refs, &issues, md_studio_editing::edits::newline_of(&text));
    if result.report.fixed > 0 {
        let edits = edits_from_lines(&text, &result.lines);
        editor.update(cx, |e, cx| {
            crate::tab_flags::guarded_edits(e, edits, window, cx);
            e.focus(window, cx);
        });
    }
    let kind = if result.report.fixed > 0 { Kind::Success } else { Kind::Info };
    notify(kind, fix_summary(&result.report), window, cx);
}

/// 박스 트리 맞추기(원본 `TMdEditActions.AlignBoxTree`): 캐럿이 든 ```boxtree 블록에 연결선을 그린다.
/// 달라진 것이 없으면 문서를 건드리지 않는다(빈 실행 취소를 남기지 않게).
fn draw_box_tree(editor: Entity<gpui_kit::component::input::EditorState>, window: &mut Window, cx: &mut App) {
    use md_studio_editing::boxtree::{TreeStyle, boxtree_range_at, draw_tree};
    let (text, lines) = text_and_lines(&editor, cx);
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let Some((first, last)) = boxtree_range_at(&refs, caret_line(&editor, cx)) else {
        notify(Kind::Info, t!("boxtree.not_in_block"), window, cx);
        return;
    };
    let style = lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| TreeStyle::from_name(&p.editing.box_tree_style)).unwrap_or_default();
    let body = refs[first..=last].join("\n");
    let drawn = draw_tree(&body, style);
    if drawn == body {
        notify(Kind::Info, t!("boxtree.already"), window, cx);
        return;
    }
    let new: Vec<String> = drawn.split('\n').map(str::to_string).collect();
    if let Some(edit) = md_studio_editing::edits::replace_lines(&text, first, last, &new) {
        editor.update(cx, |e, cx| {
            crate::tab_flags::guarded_edits(e, vec![edit], window, cx);
            e.focus(window, cx);
        });
        notify(Kind::Success, t!("boxtree.drawn"), window, cx);
    }
}

/// 수를 천 단위 쉼표로(1234567 → 1,234,567).
fn commas(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// 파일 크기: 바이트(천 단위 쉼표) + 1 KB 이상이면 읽기 쉬운 단위.
fn size_text(n: u64) -> String {
    let bytes = t!("docinfo.bytes", count = commas(n));
    let f = n as f64;
    let human = if n >= 1 << 30 { Some(format!("{:.1} GB", f / (1u64 << 30) as f64)) } else if n >= 1 << 20 { Some(format!("{:.1} MB", f / (1u64 << 20) as f64)) } else if n >= 1 << 10 { Some(format!("{:.1} KB", f / 1024.0)) } else { None };
    match human {
        Some(h) => format!("{bytes} ({h})"),
        None => bytes,
    }
}

/// 문서 정보 창의 인코딩 칸: `UTF-8 (BOM) ← CP949 · CRLF`. 원래 인코딩(← …)은 디스크 파일이 아직 그 인코딩일 때만 — 저장 뒤에는 UTF-8.
pub(crate) fn doc_info_encoding(doc: &md_studio_document::Document) -> String {
    let mut enc = String::from("UTF-8");
    if doc.has_bom() {
        enc.push_str(" (BOM)");
    }
    if let Some(from) = doc.converted_from() {
        enc = format!("{enc} ← {from}");
    }
    enc.push_str(if doc.used_crlf() { " · CRLF" } else { " · LF" });
    enc
}

/// 문서 정보 창(원본은 HTML 표를 뷰어에 실었다 — 여기는 대화상자의 두 칸 줄).
fn open_doc_info(window: &mut Window, cx: &mut App) {
    let Some(tab) = AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab()) else { return };
    let (name, path, text, encoding, size) = {
        let tab = tab.read(cx);
        let doc = tab.document();
        let enc = doc_info_encoding(doc);
        let size = doc.path().and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len());
        (tab.title(), doc.path().map(|p| p.display().to_string()), tab.text_lf(cx), enc, size)
    };
    let s = scan_stats(&text);
    let minutes = s.reading_minutes();
    let read = if minutes == 0 { t!("docinfo.under_minute") } else { t!("docinfo.minutes", count = minutes) };
    let heads: Vec<String> = (1..=6).filter(|&l| s.headings[l - 1] > 0).map(|l| format!("H{l} {}", s.headings[l - 1])).collect();
    let heads = if heads.is_empty() { t!("docinfo.none") } else { heads.join(", ") };
    let rows: Vec<(Option<String>, Vec<(String, String)>)> = vec![
        (
            Some(t!("docinfo.section.file")),
            vec![
                (t!("docinfo.size"), size.map_or_else(|| "-".to_string(), size_text)),
                (t!("docinfo.encoding"), encoding),
                (t!("docinfo.read_time"), read),
            ],
        ),
        (
            Some(t!("docinfo.section.volume")),
            vec![
                (t!("docinfo.lines"), commas(s.lines as u64)),
                (t!("docinfo.paragraphs"), commas(s.paragraphs as u64)),
                (t!("docinfo.words"), commas(s.words as u64)),
                (t!("docinfo.chars"), commas(s.chars as u64)),
                (t!("docinfo.chars_no_space"), commas(s.chars_no_space as u64)),
            ],
        ),
        (
            Some(t!("docinfo.section.structure")),
            vec![
                (t!("docinfo.headings"), format!("{} ({heads})", commas(s.heading_count as u64))),
                (t!("docinfo.tables"), commas(s.tables as u64)),
                (t!("docinfo.images"), commas(s.images as u64)),
                (t!("docinfo.links"), commas(s.links as u64)),
                (t!("docinfo.list_items"), commas(s.list_items as u64)),
                (t!("docinfo.quote_lines"), commas(s.quote_lines as u64)),
                (t!("docinfo.code_blocks"), t!("docinfo.code_blocks_value", count = commas(s.code_blocks as u64), lines = commas(s.code_lines as u64))),
            ],
        ),
    ];
    let path = path.unwrap_or_else(|| t!("docinfo.not_saved"));
    let form = form_dialog("HelpEditor", move || name.clone().into()).width(DialogWidth::S).outside_closes(true);
    form.open(window, cx, move |d, _, cx| {
        let muted = cx.theme().muted_foreground;
        let mut body = v_flex().gap(row_gap(cx)).pl(lumi_shell::dialog_kit::group_indent(cx)).child(div().w_full().min_w_0().truncate().text_color(muted).child(path.clone()));
        for (title, items) in &rows {
            if let Some(title) = title {
                // 그룹 머리: 이름 + 점선 한 줄, 항목은 그 아래 들여 쓴다(설정 패널과 같은 모양)
                body = body.child(lumi_shell::dialog_kit::group(title.clone(), cx));
            }
            for (k, v) in items {
                body = body.child(h_flex().gap(row_gap(cx)).justify_between().child(div().flex_none().text_color(muted).child(k.clone())).child(div().min_w_0().truncate().text_right().child(v.clone())));
            }
        }
        body = body.child(div().text_color(muted).child(t!("docinfo.footer")));
        d.child(body.child(button_row(cx).cancel(close_button("md-docinfo-close"))))
    });
}
