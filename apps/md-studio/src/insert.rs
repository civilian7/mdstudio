//! 삽입 메뉴(원본 `LumiMD.EditActions`의 표·그림·링크·기호·수식 명령)와 표 ▸ 하위 메뉴.
//! 글 규칙은 툴킷 독립 `md_studio_insert`, 여기서는 명령·편집기 적용·대화상자만 한다.
//!
//! 원본에서 가져온 동작 규칙:
//! - 편집은 늘 한 번(`apply_edits`)이라 Ctrl+Z 한 번에 되돌린다.
//! - 「아무 일도 없었다」면 **왜**인지 알린다(맞출 것이 없었다 / 이미 맞아 있다 / 표 밖이다를 가른다).
//! - 표 편집·맞추기는 고친 것이 없으면 문서를 건드리지 않는다(왕복이 항등이 아니다).
//! - Ctrl+V: 클립보드에 **글이 없고 그림만** 있으면 그림 붙여넣기, 탭 글이 표 모양이면(코드 블록 밖) 파이프 표로.
//!   쉼표 CSV 는 바꾸지 않는다(「CSV를 표로 붙여넣기」 명령은 2026-11-12 뺐다 — 클립보드 CSV 가 얼마나 클지 모른다).

mod image_form;
mod image_ui;
mod link_ui;
mod symbol_ui;
pub(crate) mod table_grid;
mod table_html_ui;
mod table_ui;
mod web_images;

use std::ops::Range;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::input::EditorState;
use gpui_kit::component::{WindowExt as _, button::ButtonVariant, notification::Notification};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_insert::{boxtable, lines::LineIndex, table, tabletext};

use crate::area::AreaHandle;

/// 삽입 명령이 놓이는 메뉴: 서식 메뉴의 「넣기」 묶음(2026-11-13 사용자 — 삽입 메뉴를 서식에 합쳤다. 마크다운에서는 둘의 경계가
/// 흐리고 삽입이 여섯 항목뿐이었다). 메뉴는 `format_cmds` 가 만든다.
pub(crate) const MENU: &str = "format";

gpui_kit::actions!(
    md_insert,
    [
        InsertTable,
        InsertImage,
        PasteImage,
        EditLink,
        CheckLinks,
        InsertSymbol,
        /// 순서도 예제가 든 ```mermaid 블록 넣기.
        InsertDiagram,
        EditTable,
        FitTable,
        CompactTable,
        CopyTableTsv,
        TableToHtml,
        AlignBoxTable,
        DownloadWebImages,
        /// 캐럿 칸 아래에 행 넣기(창 없이, 6차 B).
        TableRowBelow,
        /// 캐럿 칸 오른쪽에 열 넣기(창 없이, 6차 B).
        TableColRight,
    ]
);

fn has_doc(cx: &App) -> bool {
    crate::area::has_docs(cx)
}

/// 삽입 > 다이어그램(2026-11-12 사용자 「삽입 메뉴에 mermaid 관련이 없다」): Mermaid 코드 블록 예제를 캐럿 자리에 넣는다.
/// `%이름%` 은 화면 언어의 낱말로 바뀐다. 다이어그램 예제는 하나(2026-11-12 사용자: 종류별 항목은 사실상 하나다 — 모두 ```mermaid 블록을 넣고 그 안의 내용만 다르다).
/// 가장 흔한 순서도를 넣는다. 다른 종류는 블록 첫 줄을 바꾼다(`sequenceDiagram`·`classDiagram`·`stateDiagram-v2`, 도움말 06).
const DIAGRAM_SAMPLE: &str = "flowchart TD\n    A[%start%] --> B{%condition%}\n    B -->|%yes%| C[%process%]\n    B -->|%no%| D[%end%]\n    C --> D";

/// 예제에 쓰는 낱말 이름([`DIAGRAM_SAMPLE`] 의 `%이름%`, 문구 `mddiag.<이름>`).
const DIAGRAM_WORDS: [&str; 6] = ["start", "condition", "yes", "no", "process", "end"];

/// 넣을 Mermaid 코드 블록(울타리 포함).
pub(crate) fn diagram_block() -> String {
    let mut body = DIAGRAM_SAMPLE.to_string();
    for word in DIAGRAM_WORDS {
        body = body.replace(&format!("%{word}%"), &t!(&format!("mddiag.{word}")));
    }
    format!("```mermaid\n{body}\n```")
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    // 흐림(crate::menu_ctx): 넣기·고치기는 글을 고칠 수 있을 때, 깨진 링크 찾기는 읽기만 하므로 문서만,
    // 표 명령은 캐럿이 표 안일 때(TSV 복사는 읽기 전용에서도, CSV 를 표로·박스 표는 캐럿 자리와 무관)
    use crate::menu_ctx as m;
    // 단축키는 기호(Ctrl+.)만 둔다(2026-11-12 사용자: 표·그림·수식의 조합 키는 외우기 어렵다 — 다 넣거나 하나만).
    // 필요한 사람은 단축키 설정에서 건다
    let cmd = |spec: ActionSpec, order: u32| spec.menu(MENU, order).enabled_when(m::write);
    reg.register(cmd(ActionSpec::new("insert.table", InsertTable).icon(Lucide::Table), 100))?;
    reg.register(cmd(ActionSpec::new("insert.image", InsertImage).icon(Lucide::Image), 200))?;
    reg.register(cmd(ActionSpec::new("insert.paste_image", PasteImage).icon(Lucide::ClipboardPaste), 210))?;
    reg.register(cmd(ActionSpec::new("insert.download_images", DownloadWebImages).icon(Lucide::Download), 215))?;
    reg.register(cmd(ActionSpec::new("insert.link", EditLink).icon(Lucide::Link), 300))?;
    reg.register(ActionSpec::new("insert.check_links", CheckLinks).icon(Lucide::Unlink).menu(MENU, 310).enabled_when(has_doc))?;
    reg.register(cmd(ActionSpec::new("insert.symbol", InsertSymbol).icon(Lucide::Omega).key("secondary-."), 400))?;
    // 다이어그램 종류별 Mermaid 예제: 하위 메뉴 없이 삽입 메뉴에 풀어 놓는다(2026-11-12 사용자) — 기호 다음 구분선 아래 한 묶음.
    reg.register(cmd(ActionSpec::new("insert.diagram", InsertDiagram).icon(Lucide::Workflow), 160))?;
    // 편집 > 표 ▸ 는 없앴다(2026-11-12 사용자): 표 명령은 메뉴 막대에 없고 단축키·명령 팔레트·편집기 문맥 메뉴·도구 모음에서 쓴다
    let tcmd = |spec: ActionSpec, _order: u32, rule: fn(&App) -> bool| spec.enabled_when(rule);
    reg.register(tcmd(ActionSpec::new("table.edit", EditTable).icon(Lucide::Pen).key("secondary-shift-t"), 100, m::edit_table))?;
    reg.register(tcmd(ActionSpec::new("table.fit", FitTable).icon(Lucide::UnfoldHorizontal), 110, m::write_table))?;
    reg.register(tcmd(ActionSpec::new("table.row_below", TableRowBelow).icon(Lucide::Rows3), 130, m::write_table))?;
    reg.register(tcmd(ActionSpec::new("table.col_right", TableColRight).icon(Lucide::Columns3), 140, m::write_table))?;
    reg.register(tcmd(ActionSpec::new("table.compact", CompactTable), 120, m::write_table))?;
    reg.register(tcmd(ActionSpec::new("table.copy_tsv", CopyTableTsv).icon(Lucide::Copy), 200, m::in_table))?;
    reg.register(tcmd(ActionSpec::new("table.to_html", TableToHtml), 220, m::write_table))?;
    reg.register(tcmd(ActionSpec::new("table.align_box", AlignBoxTable).key("secondary-shift-b"), 300, m::write))?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &InsertTable, cx| with_window(cx, table_ui::open_picker));
    cx.on_action(|_: &InsertDiagram, cx| with_window(cx, |w, cx| insert_block_then_leave(&diagram_block(), w, cx)));
    // 캐럿이 HTML 표(`<table>`) 안이면 HTML 표 창(병합·폭), 아니면 파이프 표 창 — 둘 다 그리드 창(`table_grid`)
    cx.on_action(|_: &EditTable, cx| {
        with_window(cx, |w, cx| {
            if !table_grid::open_html_at_caret(w, cx) {
                table_grid::open_markdown(w, cx);
            }
        })
    });
    cx.on_action(|_: &DownloadWebImages, cx| with_window(cx, |w, cx| web_images::download(None, w, cx)));
    cx.on_action(|_: &TableRowBelow, cx| with_window(cx, |w, cx| table_ui::insert_at_caret(false, w, cx)));
    cx.on_action(|_: &TableColRight, cx| with_window(cx, |w, cx| table_ui::insert_at_caret(true, w, cx)));
    cx.on_action(|_: &FitTable, cx| with_window(cx, |w, cx| rewrite_table(true, w, cx)));
    cx.on_action(|_: &CompactTable, cx| with_window(cx, |w, cx| rewrite_table(false, w, cx)));
    cx.on_action(|_: &CopyTableTsv, cx| with_window(cx, copy_table_tsv));
    cx.on_action(|_: &TableToHtml, cx| with_window(cx, table_to_html));
    cx.on_action(|_: &AlignBoxTable, cx| with_window(cx, align_box_table));
    cx.on_action(|_: &InsertImage, cx| with_window(cx, image_ui::insert_file));
    cx.on_action(|_: &PasteImage, cx| {
        with_window(cx, |w, cx| {
            if !image_ui::paste_clipboard(w, cx) {
                info(w, cx, t!("ins.image.no_clipboard"));
            }
        })
    });
    cx.on_action(|_: &EditLink, cx| with_window(cx, link_ui::open_at_caret));
    cx.on_action(|_: &CheckLinks, cx| with_window(cx, link_ui::check_links));
    cx.on_action(|_: &InsertSymbol, cx| with_window(cx, symbol_ui::open));
    table_grid::init(cx);
    install_paste(cx);
}

fn with_window(cx: &mut App, f: impl FnOnce(&mut Window, &mut App) + 'static) {
    crate::with_window(cx, f);
}

// ───────────────────────── 편집기 도우미 ─────────────────────────

/// 지금 탭의 소스 편집기.
fn editor(cx: &App) -> Option<Entity<EditorState>> {
    let tab = AreaHandle::get(cx)?.read(cx).active_tab()?;
    Some(tab.read(cx).editor().clone())
}

/// 지금 문서 경로(저장 안 했으면 `None`).
fn doc_path(cx: &App) -> Option<std::path::PathBuf> {
    let tab = AreaHandle::get(cx)?.read(cx).active_tab()?;
    tab.read(cx).path().map(std::path::Path::to_path_buf)
}

/// (글, 고른 범위) — 범위는 앞뒤를 맞춘 바이트.
fn text_and_sel(cx: &App) -> Option<(String, Range<usize>)> {
    let e = editor(cx)?;
    let e = e.read(cx);
    let r = e.selected_range();
    // Rope 에서 한 번만 편다(`value().to_string()` 은 글 전체를 세 번 복사 — docs/94 속도 4)
    Some((e.text().to_string(), r.start.min(r.end)..r.start.max(r.end)))
}

/// 범위를 글로 바꾸고(실행 취소 한 번) `select`(넣은 글 기준 상대 범위, 없으면 끝에 캐럿)를 고른다.
fn replace(range: Range<usize>, text: String, select: Option<Range<usize>>, window: &mut Window, cx: &mut App) {
    let Some(editor) = editor(cx) else { return };
    if crate::tab_flags::refuse_read_only(window, cx) {
        return;
    }
    editor.update(cx, |e, cx| {
        let len = e.text().len();
        let start = range.start.min(len);
        let end = range.end.clamp(start, len);
        let sel = select.unwrap_or(text.len()..text.len());
        e.apply_edits(vec![(start..end, text)], window, cx);
        e.set_selected_range(start + sel.start..start + sel.end, cx);
        e.focus(window, cx);
    });
}

/// 블록(표·블록 수식)을 고른 자리에 앞뒤 빈 줄을 맞춰 넣는다.
fn insert_block(block: &str, window: &mut Window, cx: &mut App) {
    let Some((text, sel)) = text_and_sel(cx) else { return };
    let spaced = table::block_at_selection(&text, sel.clone(), block);
    let at = spaced.find(block).unwrap_or(0) + block.len();
    replace(sel, spaced, Some(at..at), window, cx);
}

/// 블록을 넣고 캐럿을 그 블록 **다음 줄**에 둔다(다이어그램): 실시간 미리보기는 캐럿이 닿은 블록의 원문을 드러내므로, 캐럿이 닫는
/// 울타리 줄에 남으면 넣자마자 코드와 그림이 함께 보인다(2026-11-12 사용자: 코드 블록은 안 보여야 한다). 문서 끝이면 줄을 하나 더 만든다.
fn insert_block_then_leave(block: &str, window: &mut Window, cx: &mut App) {
    let Some((text, sel)) = text_and_sel(cx) else { return };
    let mut spaced = table::block_at_selection(&text, sel.clone(), block);
    let end = spaced.find(block).unwrap_or(0) + block.len();
    // 넣는 글이 블록에서 끝나고 그 뒤에 문서 글도 없으면 빈 줄을 만든다
    if end == spaced.len() && !text[sel.end.min(text.len())..].starts_with('\n') {
        spaced.push('\n');
    }
    let at = if end < spaced.len() { spaced.len() } else { end + 1 };
    replace(sel, spaced, Some(at..at), window, cx);
}

fn info(window: &mut Window, cx: &mut App, msg: String) {
    window.push_notification(Notification::info(msg), cx);
}

fn success(window: &mut Window, cx: &mut App, msg: String) {
    window.push_notification(Notification::success(msg), cx);
}

fn error(window: &mut Window, cx: &mut App, msg: String) {
    window.push_notification(Notification::error(msg), cx);
}

/// 캐럿이 울타리 코드 블록 안인가(여는·닫는 줄 포함).
fn caret_in_fence(text: &str, caret: usize) -> bool {
    let line = LineIndex::new(text).line_of(caret);
    md_studio_document::scan::fence_lines(text).get(line).copied().unwrap_or(false)
}

// ───────────────────────── 표 명령 ─────────────────────────

/// 캐럿의 파이프 표(없으면 「표 안에 커서를 두십시오」).
fn table_at_caret(window: &mut Window, cx: &mut App) -> Option<table::TableAt> {
    let (text, sel) = text_and_sel(cx)?;
    let at = table::table_at(&text, sel.start);
    if at.is_none() {
        info(window, cx, t!("ins.table.need_caret"));
    }
    at
}

/// 표 맞추기(`padded`)·압축. 원문과 같으면 「이미 …」.
fn rewrite_table(padded: bool, window: &mut Window, cx: &mut App) {
    let Some(at) = table_at_caret(window, cx) else { return };
    let after = at.table.to_markdown(padded);
    if after == at.source {
        let key = if padded { "ins.table.already_fit" } else { "ins.table.already_compact" };
        info(window, cx, t!(key));
        return;
    }
    // 되쓴 뒤 캐럿은 보던 줄 머리로(원본과 같다)
    let caret_line = text_and_sel(cx).map(|(t, s)| LineIndex::new(&t).line_of(s.start)).unwrap_or(at.first_line);
    let rel_line = caret_line.saturating_sub(at.first_line).min(after.matches('\n').count());
    let caret = after.split('\n').take(rel_line).map(|l| l.len() + 1).sum::<usize>();
    replace(at.range, after, Some(caret..caret), window, cx);
    let key = if padded { "ins.table.fitted" } else { "ins.table.compacted" };
    success(window, cx, t!(key));
}

fn copy_table_tsv(window: &mut Window, cx: &mut App) {
    let Some(at) = table_at_caret(window, cx) else { return };
    cx.write_to_clipboard(ClipboardItem::new_string(tabletext::table_to_tsv(&at.table)));
    info(window, cx, t!("ins.table.copied", rows = at.table.row_count(), cols = at.table.col_count()));
}

/// 표를 HTML 표로(열 폭을 정할 수 있는 모양). 돌아오는 길은 없다 — 먼저 묻는다.
fn table_to_html(window: &mut Window, cx: &mut App) {
    let Some(at) = table_at_caret(window, cx) else { return };
    let html = at.table.to_html();
    let range = at.range.clone();
    lumi_shell::choice::open_choice(
        "HelpInsertTable",
        || t!("ins.table.to_html_title"),
        || t!("ins.table.to_html_warn"),
        None,
        vec![
            lumi_shell::choice::Choice::new(|| t!("common.ok"), ButtonVariant::Primary, move |window, cx| {
                replace(range.clone(), html.clone(), None, window, cx);
                success(window, cx, t!("ins.table.converted_html"));
            }),
            lumi_shell::choice::Choice::cancel(),
        ],
        1,
        window,
        cx,
    );
}

/// 박스 표 맞추기: 고른 줄들, 없으면 캐럿이 든 코드 블록 안. 탭을 먼저 편다.
fn align_box_table(window: &mut Window, cx: &mut App) {
    let Some((text, sel)) = text_and_sel(cx) else { return };
    let idx = LineIndex::new(&text);
    let lines = idx.lines(&text);
    let (sf, sl) = (idx.line_of(sel.start), idx.line_of(sel.end));
    let Some((first, last)) = boxtable::box_range(&lines, sf, sl, md_studio_document::scan::is_fence_line) else {
        info(window, cx, t!("ins.box.not_found"));
        return;
    };
    let tab_w = lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.document.tab_width).unwrap_or(4);
    let flat: Vec<String> = lines[first..=last].iter().map(|l| md_studio_insert::width::expand_tabs(l, tab_w)).collect();
    // 글꼴에 없거나 칸 폭이 안 맞는 기호(✓ ▾ 🚫 …)는 같은 뜻의 칸 폭 맞는 글자로 바꾼다(끄는 설정: `[editing] box_keep_symbols`)
    let keep = lumi_shell::app_prefs::<crate::Prefs>(cx).is_some_and(|p| p.editing.box_keep_symbols);
    let (flat, replaced, left) = if keep { (flat, Vec::new(), Vec::new()) } else { boxtable::replace_off_grid_symbols(&flat, off_grid_fn(cx)) };
    let expanded = flat.iter().zip(&lines[first..=last]).any(|(a, b)| a != b);
    let aligned = boxtable::align_box_table(&flat);
    // 칸 수로는 맞아도 편집기 글꼴이 칸 격자를 지키지 않으면 화면에서는 어긋나 보인다 — 「이미 맞음」·「맞춤」 어느 쪽이든 알린다
    let font_warning = grid_font_mismatch(cx).map(|f| t!("ins.box.font_grid", font = f.to_string()));
    if aligned.is_none() && !expanded {
        info(window, cx, t!("ins.box.already"));
        if let Some(w) = font_warning {
            info(window, cx, w);
        }
        return;
    }
    let out = aligned.unwrap_or(flat).join("\n");
    let range = idx.line_start(first)..idx.line_end(&text, last);
    // 캐럿은 원본처럼 같은 줄·같은 글자 자리에 둔다(줄이 짧아졌으면 줄 끝) — 맞춘 줄 끝으로 보내면 화면이 옆으로 끌려간다
    let caret = editor(cx).map(|e| e.read(cx).cursor()).unwrap_or(sel.start).min(text.len());
    let caret_line = idx.line_of(caret);
    let at = (first..=last)
        .contains(&caret_line)
        .then(|| text.get(idx.line_start(caret_line)..caret).map(|s| s.chars().count()))
        .flatten()
        .and_then(|col| boxtable::caret_in_aligned(&out, caret_line - first, col))
        .unwrap_or(0);
    replace(range, out, Some(at..at), window, cx);
    if let Some(w) = font_warning {
        info(window, cx, w);
    }
    if replaced.is_empty() {
        success(window, cx, t!("ins.box.aligned"));
    } else {
        let n: usize = replaced.iter().map(|r| r.2).sum();
        let list = replaced.iter().map(|(c, r, k)| format!("{c}→{r}{}", if *k > 1 { format!("×{k}") } else { String::new() })).collect::<Vec<_>>().join(" ");
        success(window, cx, t!("ins.box.symbols", n = n.to_string(), list = list));
    }
    if !left.is_empty() {
        let list: String = left.iter().take(8).collect::<Vec<_>>().iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" ");
        info(window, cx, t!("ins.box.offgrid", list = list));
    }
}

/// 에디터(고정폭) 글꼴에서 칸 격자에 안 맞는 글자를 알아내는 판정: 글꼴에 글리프가 없거나(다른 글꼴에서 가져와 그린다),
/// 진행 폭이 ASCII `0` 의 칸 폭 × 표시 칸 수(반각 1·전각 2)와 5% 넘게 다르면 참. ASCII·괘선·한글·한자·가나는 따지지 않는다
/// (글꼴에 한글이 없으면 어차피 정렬이 안 되고, 알림이 한글 전부가 되는 것을 막는다).
fn off_grid_fn(cx: &App) -> impl Fn(char) -> bool {
    use gpui_kit::component::ActiveTheme as _;
    let ts = cx.text_system().clone();
    let font_id = ts.resolve_font(&gpui::font(cx.theme().mono_font_family.clone()));
    let size = px(16.);
    let cell = ts.advance(font_id, size, '0').map(|a| a.width.as_f32()).unwrap_or(0.0);
    let cache = std::cell::RefCell::new(std::collections::HashMap::<char, bool>::new());
    move |ch: char| {
        if ch.is_ascii() || ('\u{2500}'..='\u{257F}').contains(&ch) || is_cjk_text(ch) {
            return false;
        }
        // 이모지 계열은 글꼴이 대신 그려 2칸이 되는데 원본 폭표는 1칸으로 센다(🚫 U+1F6AB 등) — 측정과 무관하게 격자 밖
        if is_emoji_like(ch) {
            return true;
        }
        if let Some(v) = cache.borrow().get(&ch) {
            return *v;
        }
        let want = md_studio_insert::width::char_width(ch) as f32;
        let v = match ts.advance(font_id, size, ch) {
            Err(_) => true,
            Ok(a) => cell > 0.0 && want > 0.0 && (a.width.as_f32() / cell - want).abs() > 0.05 * want,
        };
        cache.borrow_mut().insert(ch, v);
        v
    }
}

/// 편집기 고정폭 글꼴이 박스 표의 칸 격자(한글 = 영문 두 칸, 괘선 = 한 칸)를 지키지 않으면 그 글꼴 이름.
///
/// 원본(Delphi `TCustomTextEditor`)은 고정폭 글꼴이면 글자마다 **칸 자리에 따로 찍어**(`FixedCellWidth`·`D2DCharOffsets` —
/// 전각 = 2칸 × `CharWidth`) 글꼴의 실제 글자 폭과 무관하게 세로선이 섰다. 포크 편집기는 글꼴의 진행 폭대로 줄을 짜므로
/// (한글이 다른 글꼴로 떨어지면 영문 두 칸과 다르다) 칸 수로 맞춘 표도 줄마다 밀려 보인다 — 맞추기로 고칠 수 없는 쪽이라 알린다.
/// 대체 글꼴까지 친 실제 폭(`layout_width`)으로 잰다. 5% 넘게 다르면 어긋난다고 본다(번들 D2Coding 은 정확히 0.5 / 1.0 em).
fn grid_font_mismatch(cx: &App) -> Option<SharedString> {
    use gpui_kit::component::ActiveTheme as _;
    let family = cx.theme().mono_font_family.clone();
    let ts = cx.text_system().clone();
    let id = ts.resolve_font(&gpui::font(family.clone()));
    let size = px(16.);
    let cell = ts.layout_width(id, size, '0').as_f32();
    if cell <= 0.0 {
        return None;
    }
    let off = |ch: char, cells: f32| (ts.layout_width(id, size, ch).as_f32() / cell - cells).abs() > 0.05 * cells;
    (off('가', 2.0) || off('─', 1.0) || off('│', 1.0)).then_some(family)
}

/// 이모지 그림문자(그림 글꼴로 2칸 폭에 그려지는 것들).
fn is_emoji_like(ch: char) -> bool {
    matches!(ch, '\u{1F000}'..='\u{1FAFF}' | '\u{2705}' | '\u{274C}' | '\u{274E}' | '\u{26D4}' | '\u{2B50}' | '\u{2B1B}' | '\u{2B1C}' | '\u{23E9}'..='\u{23F3}')
}

/// 한글·한자·가나(칸 폭 판정에서 뺀다).
fn is_cjk_text(ch: char) -> bool {
    matches!(ch, '\u{1100}'..='\u{11FF}' | '\u{3040}'..='\u{30FF}' | '\u{3130}'..='\u{318F}' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7A3}' | '\u{FF00}'..='\u{FFEF}')
}

// ───────────────────────── Ctrl+V 가로채기 ─────────────────────────

fn install_paste(cx: &mut App) {
    cx.intercept_keystrokes(|ev, window, cx| {
        let k = &ev.keystroke;
        let m = &k.modifiers;
        if k.key != "v" || !m.secondary() || m.shift || m.alt {
            return;
        }
        let Some(ed) = editor(cx) else { return };
        if !ed.read(cx).focus_handle(cx).is_focused(window) {
            return;
        }
        if smart_paste(window, cx) {
            cx.stop_propagation();
        }
    })
    .detach();
}

/// 이 줄 수·크기를 넘는 탭 구분 글은 표로 바꾸기 전에 묻는다.
const LARGE_TABLE_ROWS: usize = 300;
const LARGE_TABLE_BYTES: usize = 100 * 1024;
/// 표인지 가릴 때 보는 앞 줄 수.
const LARGE_TABLE_SAMPLE_ROWS: usize = 20;

fn is_large_table_text(text: &str) -> bool {
    text.len() > LARGE_TABLE_BYTES || text.bytes().filter(|&b| b == b'\n').take(LARGE_TABLE_ROWS + 1).count() > LARGE_TABLE_ROWS
}

/// 큰 표 붙여넣기 확인 창. [확인] = 표로 바꿔 넣는다(표가 아니면 글 그대로), [취소] = 붙이지 않는다.
fn confirm_large_table_paste(text: String, window: &mut Window, cx: &mut App) {
    let rows = text.lines().count();
    let cols = text.lines().next().map_or(1, |l| l.split('\t').count());
    let kb = text.len().div_ceil(1024);
    lumi_shell::msgbox::confirm(
        "HelpInsertTable",
        || t!("ins.table.paste_large_title"),
        move || t!("ins.table.paste_large_message", rows = rows as i64, cols = cols as i64, kb = kb as i64),
        window,
        cx,
        move |window, cx| {
            let block = tabletext::tabbed_text_to_table(&text).unwrap_or_else(|| text.clone());
            insert_block(&block, window, cx);
        },
    );
}

/// 그림만 있으면 그림으로, 탭 표 글이면(코드 블록 밖) 표로 붙여넣는다. 맡지 않았으면 `false`(편집기의 보통 붙여넣기).
fn smart_paste(window: &mut Window, cx: &mut App) -> bool {
    let Some(item) = cx.read_from_clipboard() else { return false };
    match item.text().filter(|t| !t.trim().is_empty()) {
        Some(text) => {
            // 문서 글은 유튜브 주소·탭 구분 글일 때만 읽는다(코드 블록 안인지 보려고) — 보통 붙여넣기마다 글 전체를 복사하지
            // 않는다(docs/94 속도 4)
            let video = md_studio_insert::youtube::video_id(&text);
            if video.is_none() && !text.contains('\t') {
                if editor(cx).is_none() {
                    return false;
                }
                web_images::after_paste(&text, cx);
                return false;
            }
            let Some((doc, sel)) = text_and_sel(cx) else { return false };
            // 유튜브 주소 하나 → 썸네일 링크(원본 Plugin.Youtube, 망 접속 없음). 코드 블록 안은 글자 그대로
            if let Some(id) = video.filter(|_| !caret_in_fence(&doc, sel.start)) {
                replace(sel, md_studio_insert::youtube::thumbnail_link(&id, &t!("mdmedia.youtube.alt")), None, window, cx);
                return true;
            }
            let tabbed = text.contains('\t') && !caret_in_fence(&doc, sel.start);
            // 큰 탭 구분 글(엑셀의 넓은 범위 등)은 표로 바꾸기 전에 묻는다(2026-11-12 사용자): 앞부분만 보고 표인지 가리고,
            // [확인]이면 표로, [취소]면 아무것도 붙이지 않는다
            if tabbed && is_large_table_text(&text) {
                let head: String = text.lines().take(LARGE_TABLE_SAMPLE_ROWS).collect::<Vec<_>>().join("\n");
                if tabletext::tabbed_text_to_table(&head).is_some() {
                    confirm_large_table_paste(text, window, cx);
                    return true;
                }
            }
            let table = tabbed.then(|| tabletext::tabbed_text_to_table(&text)).flatten();
            let Some(md) = table else {
                // 보통 붙여넣기 — 붙인 글의 웹 그림을 곧바로 받는다(설정 `[image] paste_download`, 편집기가 붙인 뒤)
                web_images::after_paste(&text, cx);
                return false;
            };
            insert_block(&md, window, cx);
            true
        }
        None => image_ui::paste_clipboard(window, cx),
    }
}
