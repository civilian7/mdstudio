//! 소스 편집기 본문 문맥 메뉴의 「누른 자리」 묶음(2026-11-12 사용자: 누른 자리에 맞게 메뉴를 강화).
//!
//! 본문을 오른쪽으로 누르면 누른 자리가 무엇인지 판정해(`md_studio_commands::spot`) 그 개체용 묶음을 메뉴 **맨 위**에 붙인다.
//! 해당 없는 묶음은 흐리지 않고 붙이지 않는다. 마크다운이 아닌 탭에서는 선택 묶음의 「선택한 텍스트를 새 문서로」만 남는다.
//!
//! | 누른 자리 | 묶음(`md_editor_at/…`) |
//! |---|---|
//! | 선택한 텍스트 | 굵게 · 기울임 · 인라인 코드 · 링크 \| 선택한 텍스트를 새 문서로 \| 같은 단어 모두 선택 · 선택한 줄마다 캐럿 |
//! | 링크 | 링크 따라가기 · 링크 편집... \| 주소 복사 · 링크 풀기(텍스트만 남김) |
//! | 그림 | 그림 편집... \| 그림 파일 열기 · 경로 복사 · 파일 탐색기에서 보기 |
//! | 표 | 표 편집... \| 표 맞추기 · 표 압축 \| 행 아래에 넣기 · 열 오른쪽에 넣기 \| 표를 탭 구분 텍스트로 복사 · HTML 표로 바꾸기... |
//! | 코드 블록 | 코드 복사 · 언어 바꾸기... (+ JSON/XML 이면 서식 정리·한 줄로 — `md_editor/code`) |
//! | 제목 줄 | 제목 수준 올리기 · 내리기 · 본문으로 바꾸기 \| 이 절 선택 · 이 절 접기 · 이 절 복사 \| 제목 번호 매기기... |
//! | 목록 줄 | (할 일이면) 완료로 표시 / 미완료로 표시 \| 한 단계 안으로 · 밖으로 \| 글머리표·번호·할 일 목록으로(지금 종류는 숨김) |
//! | 인용 줄 | 인용 풀기 |
//! | 보통 문단 줄(선택 없음) | 제목 1·2·3으로 \| 글머리표·번호·할 일 목록으로 \| 인용으로 · 코드 블록으로 |
//! | 빈 줄(선택 없음) | 표 삽입... · 그림 삽입... · 링크 삽입... · 다이어그램 삽입 |
//! | 낱말(선택 없음, 어느 탭이나) | 이 단어 찾기 · 같은 단어 모두 선택 |
//! | 고칠 수 있는 문제가 있는 줄 | 이 문제 교정 |
//!
//! - 2026-11-13(사용자 승인 표): 인용·문단·빈 줄·낱말 묶음과 제목·목록 추가 항목. 하위 메뉴는 만들지 않는다(묶음은 구분선).
//!   본문 메뉴의 줄 ▸·선택 ▸ 하위 메뉴는 없앴다 — 줄 복제·줄 지우기·찾기는 공통 묶음(`editor_menu`)에, 같은 단어 모두 선택·
//!   선택한 줄마다 캐럿은 선택 묶음에 풀어 놓는다(줄 옮기기·들여쓰기·줄 주석·다음 같은 단어는 편집 메뉴·단축키·팔레트).
//! - 코드 블록 안에서는 문단·빈 줄·인용·할 일 묶음이 나오지 않는다(줄 종류가 없다 — `spot_at`). 마크다운이 아닌 탭은 선택·낱말만.
//! - 문단·제목 바꾸기는 서식 메뉴와 같은 규칙(`md_studio_document::format::apply_format`)을 **누른 줄에** 건다(서식 명령으로
//!   넘기면 나뉜 창에서 다른 칸에 일하고, 메뉴를 연 뒤 바뀐 글 검사를 거치지 않는다).
//!
//! - **누른 자리 = 캐럿**: 글 영역의 오른쪽 누르기는 포크 편집기가 캐럿을 그 자리로 옮긴다(고른 글 안을 누르면 선택 유지 —
//!   포크 `region_hit_tests.rs` 「글 영역은 예전 그대로」). 그래서 메뉴를 채울 때 그 칸의 캐럿·선택으로 판정한다(포크 수정 없음).
//! - 판정은 메뉴를 채울 때 한 번 하고 전역 [`SpotMenu`]에 적어 둔다. 항목의 켜짐·보임 조건은 그 사본만 읽는다(엔터티를 읽지 않는다
//!   — `menu_ctx` 와 같은 까닭). 새 명령은 그 사본의 편집기·줄에 일한다(팔레트에는 숨김). 그 사이 글이 바뀌었으면 하지 않고 알린다.
//! - 이미 있는 명령(표 명령·링크 따라가기·서식·새 문서로·JSON/XML 서식)은 그대로 놓는다 — 캐럿이 누른 자리라 그대로 맞다.

use std::ops::Range;
use std::path::PathBuf;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{EditorState, RopeExt as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_commands::spot::{self, Inline, Spot};
use md_studio_document::format::Format;
use md_studio_editing::blocks::{self, LineKind, ListKind};

use crate::lint_fixes::Fix;

/// 선택한 텍스트.
pub(crate) const SELECTION_POPUP: &str = "md_editor_at/selection";
pub(crate) const LINK_POPUP: &str = "md_editor_at/link";
pub(crate) const IMAGE_POPUP: &str = "md_editor_at/image";
pub(crate) const TABLE_POPUP: &str = "md_editor_at/table";
/// 코드 블록(울타리). JSON/XML 서식 묶음(`editor_menu::CODE_POPUP`)이 바로 뒤에 붙는다.
pub(crate) const CODE_BLOCK_POPUP: &str = "md_editor_at/code_block";
pub(crate) const HEADING_POPUP: &str = "md_editor_at/heading";
pub(crate) const LIST_POPUP: &str = "md_editor_at/list";
pub(crate) const PROBLEM_POPUP: &str = "md_editor_at/problem";
pub(crate) const QUOTE_POPUP: &str = "md_editor_at/quote";
pub(crate) const PARAGRAPH_POPUP: &str = "md_editor_at/paragraph";
pub(crate) const BLANK_POPUP: &str = "md_editor_at/blank";
pub(crate) const WORD_POPUP: &str = "md_editor_at/word";

gpui_kit::actions!(
    md_spot_menu,
    [
        LinkEdit,
        LinkCopyUrl,
        LinkUnwrap,
        ImageEdit,
        ImageOpen,
        ImageCopyPath,
        ImageReveal,
        HeadingPromote,
        HeadingDemote,
        SectionSelect,
        SectionFold,
        SectionCopy,
        ListIndent,
        ListOutdent,
        ListBullet,
        ListNumbered,
        ListTask,
        CodeCopy,
        CodeLanguage,
        FixProblem,
        HeadingOne,
        HeadingTwo,
        HeadingThree,
        HeadingToBody,
        NumberHeadings,
        MakeQuote,
        MakeCodeBlock,
        Unquote,
        TaskCheck,
        TaskUncheck,
        FindWord,
        SelectWordAll,
        InsertTable,
        InsertImage,
        InsertLink,
        InsertDiagram,
    ]
);

/// 메뉴를 연 자리와 그 자리에서 할 수 있는 것(메뉴를 채울 때 한 번 계산).
#[derive(Clone)]
pub(crate) struct SpotTarget {
    editor: WeakEntity<EditorState>,
    window: AnyWindowHandle,
    /// 판정한 때의 글 판(바뀌었으면 고치는 명령은 하지 않는다).
    revision: u64,
    pub markdown: bool,
    /// 글을 고칠 수 있다(편집기·탭 모두).
    pub editable: bool,
    pub spot: Spot,
    /// 판정한 줄의 시작 바이트.
    line_start: usize,
    pub can_promote: bool,
    pub can_demote: bool,
    pub can_outdent: bool,
    /// 제목 절을 접을 수 있고 지금 펼쳐져 있다.
    pub can_fold: bool,
    /// 그림의 로컬 파일(있을 때만).
    image_file: Option<PathBuf>,
    /// 이 줄의 빠른 수정(편집이 있는 것 하나).
    pub fix: Option<Fix>,
    /// 할 일 항목이면 완료 여부.
    pub task_checked: Option<bool>,
}

#[derive(Default)]
struct SpotMenu(Option<SpotTarget>);

impl Global for SpotMenu {}

fn target(cx: &App) -> Option<&SpotTarget> {
    cx.try_global::<SpotMenu>().and_then(|m| m.0.as_ref())
}

/// 시험: 마지막으로 연 본문 메뉴의 자리.
#[cfg(test)]
pub(crate) fn target_for_test(cx: &App) -> Option<SpotTarget> {
    target(cx).cloned()
}

/// 본문 메뉴가 아닌 메뉴(거터 …)를 열 때 지난 자리를 지운다.
pub(crate) fn clear(cx: &mut App) {
    cx.set_global(SpotMenu(None));
}

fn on(f: impl Fn(&SpotTarget) -> bool + 'static) -> impl Fn(&App) -> bool + 'static {
    move |cx| target(cx).is_some_and(&f)
}

fn link_inline(t: &SpotTarget) -> bool {
    matches!(t.spot.inline, Some(Inline::Link { range: Some(_), .. }))
}

fn kind_is(t: &SpotTarget, k: ListKind) -> bool {
    t.spot.line_kind == Some(LineKind::ListItem(k))
}

fn is_heading(t: &SpotTarget) -> bool {
    matches!(t.spot.line_kind, Some(LineKind::Heading(_)))
}

fn is_list(t: &SpotTarget) -> bool {
    matches!(t.spot.line_kind, Some(LineKind::ListItem(_)))
}

fn is_quote(t: &SpotTarget) -> bool {
    t.spot.line_kind == Some(LineKind::Quote)
}

/// 보통 문단 줄(고른 글이 없고, 링크·그림·수식·표 위가 아니다).
fn is_paragraph(t: &SpotTarget) -> bool {
    t.spot.line_kind == Some(LineKind::Paragraph) && !t.spot.selection && t.spot.inline.is_none() && t.spot.table.is_none()
}

/// 빈 줄(고른 글이 없다).
fn is_blank(t: &SpotTarget) -> bool {
    t.spot.line_kind == Some(LineKind::Blank) && !t.spot.selection
}

/// 캐럿이 낱말 위(고른 글이 없고 링크·그림·수식 위가 아니다).
fn on_word(t: &SpotTarget) -> bool {
    t.spot.word.is_some() && !t.spot.selection && t.spot.inline.is_none()
}

/// 명령 등록 + 문맥 메뉴 묶음(이미 있는 명령은 다 등록된 뒤에 부른다 — `editor_menu::register`).
pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    let write = |f: fn(&SpotTarget) -> bool| on(move |t| t.editable && f(t));
    let cmd = |id: &str, action: Box<dyn Action>| ActionSpec::boxed(id.to_string(), action).hidden_in_palette();
    reg.register(cmd("spot.link_edit", Box::new(LinkEdit)).enabled_when(write(link_inline)))?;
    reg.register(cmd("spot.link_copy_url", Box::new(LinkCopyUrl)).enabled_when(on(|t| matches!(t.spot.inline, Some(Inline::Link { .. })))))?;
    reg.register(cmd("spot.link_unwrap", Box::new(LinkUnwrap)).enabled_when(write(link_inline)))?;
    let image = |t: &SpotTarget| matches!(t.spot.inline, Some(Inline::Image { .. }));
    reg.register(cmd("spot.image_edit", Box::new(ImageEdit)).enabled_when(write(image)))?;
    reg.register(cmd("spot.image_open", Box::new(ImageOpen)).enabled_when(on(move |t| image(t) && (t.image_file.is_some() || image_url(t).is_some_and(is_web)))))?;
    reg.register(cmd("spot.image_copy_path", Box::new(ImageCopyPath)).enabled_when(on(image)))?;
    reg.register(cmd("spot.image_reveal", Box::new(ImageReveal)).enabled_when(on(|t| t.image_file.is_some())))?;
    reg.register(cmd("spot.heading_promote", Box::new(HeadingPromote)).enabled_when(write(|t| t.can_promote)))?;
    reg.register(cmd("spot.heading_demote", Box::new(HeadingDemote)).enabled_when(write(|t| t.can_demote)))?;
    reg.register(cmd("spot.heading_to_body", Box::new(HeadingToBody)).enabled_when(write(is_heading)))?;
    reg.register(cmd("spot.section_select", Box::new(SectionSelect)).enabled_when(on(is_heading)))?;
    reg.register(cmd("spot.section_fold", Box::new(SectionFold)).enabled_when(on(|t| t.can_fold)))?;
    reg.register(cmd("spot.section_copy", Box::new(SectionCopy)).enabled_when(on(is_heading)))?;
    reg.register(cmd("spot.number_headings", Box::new(NumberHeadings)).enabled_when(write(is_heading)))?;
    reg.register(cmd("spot.list_indent", Box::new(ListIndent)).enabled_when(write(is_list)))?;
    reg.register(cmd("spot.list_outdent", Box::new(ListOutdent)).enabled_when(write(|t| t.can_outdent)))?;
    // 목록 종류 바꾸기는 목록 줄(목록 하나 모두)과 보통 문단 줄(그 줄을 항목으로) 두 묶음에 놓인다
    let list_or_para = |t: &SpotTarget| is_list(t) || is_paragraph(t);
    reg.register(cmd("spot.list_bullet", Box::new(ListBullet)).enabled_when(write(list_or_para)))?;
    reg.register(cmd("spot.list_numbered", Box::new(ListNumbered)).enabled_when(write(list_or_para)))?;
    reg.register(cmd("spot.list_task", Box::new(ListTask)).enabled_when(write(list_or_para)))?;
    reg.register(cmd("spot.task_check", Box::new(TaskCheck)).enabled_when(write(|t| t.task_checked == Some(false))))?;
    reg.register(cmd("spot.task_uncheck", Box::new(TaskUncheck)).enabled_when(write(|t| t.task_checked == Some(true))))?;
    reg.register(cmd("spot.unquote", Box::new(Unquote)).enabled_when(write(is_quote)))?;
    reg.register(cmd("spot.heading_1", Box::new(HeadingOne)).enabled_when(write(is_paragraph)))?;
    reg.register(cmd("spot.heading_2", Box::new(HeadingTwo)).enabled_when(write(is_paragraph)))?;
    reg.register(cmd("spot.heading_3", Box::new(HeadingThree)).enabled_when(write(is_paragraph)))?;
    reg.register(cmd("spot.quote", Box::new(MakeQuote)).enabled_when(write(is_paragraph)))?;
    reg.register(cmd("spot.code_block", Box::new(MakeCodeBlock)).enabled_when(write(is_paragraph)))?;
    reg.register(cmd("spot.insert_table", Box::new(InsertTable)).enabled_when(write(is_blank)))?;
    reg.register(cmd("spot.insert_image", Box::new(InsertImage)).enabled_when(write(is_blank)))?;
    reg.register(cmd("spot.insert_link", Box::new(InsertLink)).enabled_when(write(is_blank)))?;
    reg.register(cmd("spot.insert_diagram", Box::new(InsertDiagram)).enabled_when(write(is_blank)))?;
    // 찾기·고르기는 읽기 전용 문서에서도 된다
    reg.register(cmd("spot.find_word", Box::new(FindWord)).enabled_when(on(on_word)))?;
    reg.register(cmd("spot.select_word_all", Box::new(SelectWordAll)).enabled_when(on(on_word)))?;
    reg.register(cmd("spot.code_copy", Box::new(CodeCopy)).enabled_when(on(|t| t.spot.fence.is_some())))?;
    reg.register(cmd("spot.code_language", Box::new(CodeLanguage)).enabled_when(write(|t| t.spot.fence.is_some())))?;
    reg.register(cmd("spot.fix_problem", Box::new(FixProblem)).enabled_when(write(|t| t.fix.is_some())))?;

    // 백의 자리 = 구분선 묶음
    let place = |reg: &mut ActionRegistry, group: &str, items: &[(&str, u32)]| -> Result<(), RegistryError> {
        for &(id, order) in items {
            reg.place_popup(id, group, order)?;
        }
        Ok(())
    };
    // 선택: 서식 | 새 문서로 | 여러 캐럿(예전 본문 메뉴 선택 ▸ 를 풀어 놓음 — 이미 있는 명령, 2026-11-13)
    place(
        reg,
        SELECTION_POPUP,
        &[
            ("format.bold", 100),
            ("format.italic", 110),
            ("format.code", 120),
            ("format.link", 130),
            ("edit.extract_note", 200),
            ("editor.select_all_occurrences", 300),
            ("editor.add_carets_to_line_ends", 310),
        ],
    )?;
    place(reg, LINK_POPUP, &[("go.follow_link", 100), ("spot.link_edit", 110), ("spot.link_copy_url", 200), ("spot.link_unwrap", 210)])?;
    place(reg, IMAGE_POPUP, &[("spot.image_edit", 100), ("spot.image_open", 200), ("spot.image_copy_path", 210), ("spot.image_reveal", 220)])?;
    place(
        reg,
        TABLE_POPUP,
        &[
            ("table.edit", 100),
            ("table.fit", 200),
            ("table.compact", 210),
            ("table.row_below", 300),
            ("table.col_right", 310),
            ("table.copy_tsv", 400),
            ("table.to_html", 410),
        ],
    )?;
    place(reg, CODE_BLOCK_POPUP, &[("spot.code_copy", 100), ("spot.code_language", 110)])?;
    place(
        reg,
        HEADING_POPUP,
        &[
            ("spot.heading_promote", 100),
            ("spot.heading_demote", 110),
            ("spot.heading_to_body", 120),
            ("spot.section_select", 200),
            ("spot.section_fold", 210),
            ("spot.section_copy", 220),
            ("spot.number_headings", 300),
        ],
    )?;
    place(
        reg,
        LIST_POPUP,
        &[
            ("spot.task_check", 50),
            ("spot.task_uncheck", 60),
            ("spot.list_indent", 100),
            ("spot.list_outdent", 110),
            ("spot.list_bullet", 200),
            ("spot.list_numbered", 210),
            ("spot.list_task", 220),
        ],
    )?;
    place(reg, QUOTE_POPUP, &[("spot.unquote", 100)])?;
    place(
        reg,
        PARAGRAPH_POPUP,
        &[
            ("spot.heading_1", 100),
            ("spot.heading_2", 110),
            ("spot.heading_3", 120),
            ("spot.list_bullet", 200),
            ("spot.list_numbered", 210),
            ("spot.list_task", 220),
            ("spot.quote", 300),
            ("spot.code_block", 310),
        ],
    )?;
    // 빈 줄: 삽입 메뉴의 명령으로 넘긴다(캐럿이 누른 자리). 삽입 메뉴 안 이름(「표...」)은 문맥 메뉴에서 뜻이 모자라 감쌌다
    place(reg, BLANK_POPUP, &[("spot.insert_table", 100), ("spot.insert_image", 110), ("spot.insert_link", 120), ("spot.insert_diagram", 130)])?;
    place(reg, WORD_POPUP, &[("spot.find_word", 100), ("spot.select_word_all", 110)])?;
    place(reg, PROBLEM_POPUP, &[("spot.fix_problem", 100)])?;

    // 서식 단추는 마크다운 글(코드 블록 밖)에서만. 사본이 없으면(시험의 묶음 모양) 보인다
    for id in ["format.bold", "format.italic", "format.code", "format.link"] {
        reg.set_popup_visible_when(id, |cx| target(cx).is_none_or(|t| t.markdown && t.spot.fence.is_none()))?;
    }
    // 파이프 표에만 일하는 표 명령(HTML 표에서는 표 편집만 남는다). 맞추기·압축·TSV 복사는 editor_menu 가 건다
    for id in ["table.row_below", "table.col_right", "table.to_html"] {
        reg.set_popup_visible_when(id, crate::menu_ctx::in_table)?;
    }
    // 목록 종류: 지금 종류는 감춘다
    reg.set_popup_visible_when("spot.list_bullet", |cx| target(cx).is_none_or(|t| !kind_is(t, ListKind::Bullet)))?;
    reg.set_popup_visible_when("spot.list_numbered", |cx| target(cx).is_none_or(|t| !kind_is(t, ListKind::Numbered)))?;
    reg.set_popup_visible_when("spot.list_task", |cx| target(cx).is_none_or(|t| !kind_is(t, ListKind::Task)))?;
    // 할 일: 지금 상태의 반대 하나만
    reg.set_popup_visible_when("spot.task_check", |cx| target(cx).is_none_or(|t| t.task_checked == Some(false)))?;
    reg.set_popup_visible_when("spot.task_uncheck", |cx| target(cx).is_none_or(|t| t.task_checked == Some(true)))?;
    Ok(())
}

fn image_url(t: &SpotTarget) -> Option<&str> {
    match &t.spot.inline {
        Some(Inline::Image { url, .. }) => Some(url),
        _ => None,
    }
}

fn is_web(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

/// 들여쓰기 한 단계 공백 수(`manage::editor_keys` 의 마크다운 규칙과 같다).
fn indent_unit(cx: &App) -> usize {
    lumi_shell::app_prefs::<crate::Prefs>(cx).map_or(4, |p| p.document.tab_width).clamp(2, 4)
}

/// 본문 메뉴를 채우기 직전: 그 칸에서 누른 자리를 판정해 적어 두고, 붙일 묶음을 차례대로 돌려준다
/// (JSON/XML 서식 묶음은 `editor_menu`가 따로 판정해 코드 블록 묶음 뒤에 붙인다).
pub(crate) fn capture(pane: &Entity<EditorState>, window: &Window, cx: &mut App) -> Vec<&'static str> {
    let markdown = crate::area::AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab()).is_some_and(|t| t.read(cx).is_markdown());
    let doc_dir = crate::editor_ops::path(cx).and_then(|p| p.parent().map(std::path::Path::to_path_buf));
    let unit = indent_unit(cx);
    let write = crate::menu_ctx::write(cx);
    let e = pane.read(cx);
    let text = e.value().to_string();
    let sel = e.selected_range();
    let caret = e.cursor();
    let editable = write && e.is_editable();
    let mut spot = spot::spot_at(&text, sel, caret);
    if !markdown {
        // 소스코드·일반 텍스트 탭: 마크다운 판정은 쓰지 않는다(선택만)
        spot = Spot { selection: spot.selection, line: spot.line, word: spot.word, ..Default::default() };
    }
    let task_checked = if markdown { blocks::task_state(&text, spot.line) } else { None };
    let line_start = e.text().line_start_offset(spot.line);
    let shift = |outdent: bool| !md_studio_editing::indent::indent_edits(&text, line_start..line_start, unit, outdent, true).is_empty();
    let heading = matches!(spot.line_kind, Some(LineKind::Heading(_)));
    let list = matches!(spot.line_kind, Some(LineKind::ListItem(_)));
    let can_fold = heading && e.fold_state_at_line(spot.line) == Some(false);
    let fix = if markdown { crate::lint_fixes::line_quick_fix(e, spot.line, doc_dir.as_deref()) } else { None };
    let image_file = match &spot.inline {
        // 바깥·UNC·장치 경로·링크를 거친 경로는 디스크에 묻지 않는다(존재 검사만으로 SMB 접속, docs/93 H2). 정규화한 경로를 쓴다
        Some(Inline::Image { url, .. }) => spot::local_image_path(url, doc_dir.as_deref())
            .and_then(|p| crate::safe_open::touchable(&p, doc_dir.as_deref(), cx))
            .filter(|p| p.is_file()),
        _ => None,
    };
    let t = SpotTarget {
        editor: pane.downgrade(),
        window: window.window_handle(),
        revision: e.text_revision(),
        markdown,
        editable,
        line_start,
        can_promote: heading && shift(true),
        can_demote: heading && shift(false),
        can_outdent: list && shift(true),
        can_fold,
        image_file,
        fix,
        task_checked,
        spot,
    };
    let groups = groups_for(&t);
    cx.set_global(SpotMenu(Some(t)));
    groups
}

/// 그 자리에 붙일 묶음(맨 위부터).
pub(crate) fn groups_for(t: &SpotTarget) -> Vec<&'static str> {
    let mut out = Vec::new();
    if t.spot.selection {
        out.push(SELECTION_POPUP);
    }
    if !t.markdown {
        // 소스코드·일반 텍스트 탭: 선택·낱말만
        if on_word(t) {
            out.push(WORD_POPUP);
        }
        return out;
    }
    match &t.spot.inline {
        Some(Inline::Link { .. }) => out.push(LINK_POPUP),
        Some(Inline::Image { .. }) => out.push(IMAGE_POPUP),
        // 수식 묶음은 없다(수식 편집 창을 없앴다, 2026-11-12)
        Some(Inline::Math) => {}
        None => {}
    }
    if t.spot.table.is_some() {
        out.push(TABLE_POPUP);
    }
    if t.spot.fence.is_some() {
        out.push(CODE_BLOCK_POPUP);
    }
    match t.spot.line_kind {
        Some(LineKind::Heading(_)) => out.push(HEADING_POPUP),
        Some(LineKind::ListItem(_)) => out.push(LIST_POPUP),
        Some(LineKind::Quote) => out.push(QUOTE_POPUP),
        _ if is_paragraph(t) => out.push(PARAGRAPH_POPUP),
        _ if is_blank(t) => out.push(BLANK_POPUP),
        _ => {}
    }
    if on_word(t) {
        out.push(WORD_POPUP);
    }
    if t.fix.is_some() {
        out.push(PROBLEM_POPUP);
    }
    out
}

// ───────────────────────── 처리기 ─────────────────────────

/// 메뉴를 연 편집기에 일을 시킨다(액션 처리가 끝난 뒤, 그 창에서).
fn with_target(cx: &mut App, f: impl FnOnce(SpotTarget, Entity<EditorState>, &mut Window, &mut App) + 'static) {
    let Some(t) = target(cx).cloned() else { return };
    let Some(editor) = t.editor.upgrade() else { return };
    cx.defer(move |cx| {
        let window = t.window;
        let _ = window.update(cx, |_, window, cx| f(t, editor, window, cx));
    });
}

/// 글을 고치는 명령: 판정한 뒤 글이 바뀌었거나 고칠 수 없으면 하지 않는다. `f(글, 대상) -> (편집들, 새 캐럿)`.
fn edit_target(cx: &mut App, f: impl FnOnce(&str, &SpotTarget) -> Option<(Vec<(Range<usize>, String)>, Option<usize>)> + 'static) {
    with_target(cx, move |t, editor, window, cx| {
        if crate::tab_flags::refuse_read_only(window, cx) || !editor.read(cx).is_editable() {
            return;
        }
        if editor.read(cx).text_revision() != t.revision {
            window.push_notification(Notification::info(t!("mdspot-stale")), cx);
            return;
        }
        let text = editor.read(cx).value().to_string();
        let Some((edits, caret)) = f(&text, &t) else { return };
        if edits.is_empty() {
            return;
        }
        editor.update(cx, |s, cx| {
            crate::tab_flags::guarded_edits(s, edits, window, cx);
            if let Some(c) = caret {
                let c = c.min(s.text().len());
                s.set_selected_range(c..c, cx);
            }
            s.focus(window, cx);
        });
    });
}

fn copy(cx: &mut App, text: String) {
    cx.write_to_clipboard(ClipboardItem::new_string(text));
}

/// 이미 있는 명령으로 보낸다(캐럿이 누른 자리라 그 명령이 그 개체에 일한다).
fn forward(cx: &mut App, id: &'static str) {
    if let Err(e) = lumi_shell::dispatch(cx, id) {
        log::warn!("문맥 메뉴 명령 {id}: {e}");
    }
}

/// 목록 종류 바꾸기: 목록 줄이면 그 목록 하나 모두(`list_kind_edits`), 보통 문단 줄이면 그 줄을 항목으로(서식 메뉴 규칙).
fn convert_list(cx: &mut App, to: ListKind) {
    let format = match to {
        ListKind::Bullet => Format::Bullet,
        ListKind::Numbered => Format::Ordered,
        ListKind::Task => Format::Task,
    };
    edit_target(cx, move |text, t| {
        if is_list(t) { Some((blocks::list_kind_edits(text, t.spot.line, to), None)) } else { format_edits(text, t, format) }
    });
}

/// 누른 줄에 서식 메뉴의 줄머리 규칙(제목·본문·목록·인용)을 건다. 캐럿은 그 줄 끝.
fn format_edits(text: &str, t: &SpotTarget, format: Format) -> Option<(Vec<(Range<usize>, String)>, Option<usize>)> {
    let at = t.line_start.min(text.len());
    let applied = md_studio_document::format::apply_format(text, at..at, format, "")?;
    Some((applied.edits, Some(applied.selection.end)))
}

fn format_line(cx: &mut App, format: Format) {
    edit_target(cx, move |text, t| format_edits(text, t, format));
}

/// 메뉴를 연 뒤 글이 바뀌었으면 알리고 `false`.
fn fresh(t: &SpotTarget, editor: &Entity<EditorState>, window: &mut Window, cx: &mut App) -> bool {
    if editor.read(cx).text_revision() == t.revision {
        return true;
    }
    window.push_notification(Notification::info(t!("mdspot-stale")), cx);
    false
}

fn shift(cx: &mut App, outdent: bool) {
    let unit = indent_unit(cx);
    edit_target(cx, move |text, t| {
        let at = t.line_start;
        Some((md_studio_editing::indent::indent_edits(text, at..at, unit, outdent, true), None))
    });
}

/// 언어 바꾸기: 이름 대화상자로 묻고 여는 줄의 언어 낱말을 바꾼다(비우면 언어를 뺀다).
fn change_language(cx: &mut App) {
    with_target(cx, |t, editor, window, cx| {
        let Some(fence) = t.spot.fence.clone() else { return };
        let initial = fence.lang.clone();
        let weak = editor.downgrade();
        let revision = t.revision;
        let on_ok: crate::name_dialog::OnName = std::rc::Rc::new(move |name, window, cx| {
            let lang = name.trim().to_string();
            if lang.contains(char::is_whitespace) || lang.contains('`') || lang.contains('~') {
                return Err(t!("mdspot-language-invalid"));
            }
            let Some(editor) = weak.upgrade() else { return Ok(()) };
            if crate::tab_flags::refuse_read_only(window, cx) {
                return Ok(());
            }
            if editor.read(cx).text_revision() != revision {
                window.push_notification(Notification::info(t!("mdspot-stale")), cx);
                return Ok(());
            }
            let range = fence.lang_range.clone();
            // 언어를 처음 넣을 때는 표식 바로 뒤(정보 문자열이 따로 있으면 그 앞에 공백 하나)
            let text = editor.read(cx).value().to_string();
            let rest_starts = text[range.end..].starts_with(|c: char| !c.is_whitespace());
            let new = if range.is_empty() && rest_starts && !lang.is_empty() { format!("{lang} ") } else { lang };
            editor.update(cx, |s, cx| {
                crate::tab_flags::guarded_edits(s, vec![(range, new)], window, cx);
                s.focus(window, cx);
            });
            Ok(())
        });
        crate::name_dialog::open(|| t!("mdspot-language-title").into(), initial, false, on_ok, window, cx);
    });
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &LinkEdit, cx| forward(cx, "insert.link"));
    cx.on_action(|_: &ImageEdit, cx| forward(cx, "insert.image"));
    cx.on_action(|_: &LinkCopyUrl, cx| {
        if let Some(Inline::Link { url, .. }) = target(cx).and_then(|t| t.spot.inline.clone()) {
            copy(cx, url);
        }
    });
    cx.on_action(|_: &LinkUnwrap, cx| {
        edit_target(cx, |_, t| {
            let (r, new) = spot::unwrap_link(t.spot.inline.as_ref()?)?;
            let caret = r.start + new.len();
            Some((vec![(r, new)], Some(caret)))
        })
    });
    cx.on_action(|_: &ImageOpen, cx| {
        with_target(cx, |t, _, window, cx| {
            if let Some(p) = &t.image_file {
                // 관문: 실행 계열이면 열지 않고 폴더에서 보이기(docs/93 H1)
                crate::safe_open::open_local(p, None, window, cx);
            } else if let Some(url) = image_url(&t).filter(|u| is_web(u)) {
                // 관문: 따옴표·제어 문자·공백 든 주소는 OS 로 넘기지 않는다(docs/93 재점검 5)
                if !crate::safe_open::open_url(url, cx) {
                    window.push_notification(Notification::warning(t!("nav-link-blocked", url = url.to_string())), cx);
                }
            } else {
                window.push_notification(Notification::warning(t!("outline.image-missing", path = image_url(&t).unwrap_or("").to_string())), cx);
            }
        })
    });
    cx.on_action(|_: &ImageCopyPath, cx| {
        let Some(t) = target(cx) else { return };
        let path = match (&t.image_file, image_url(t)) {
            (Some(p), _) => p.display().to_string(),
            (None, Some(url)) => url.to_string(),
            _ => return,
        };
        copy(cx, path);
    });
    cx.on_action(|_: &ImageReveal, cx| {
        if let Some(p) = target(cx).and_then(|t| t.image_file.clone()) {
            cx.reveal_path(&p);
        }
    });
    // 제목 수준: 캐럿만 있는 제목 줄의 들여쓰기·내어쓰기 규칙(그 절의 하위 제목도 함께 — 목차 창과 같다)
    cx.on_action(|_: &HeadingPromote, cx| shift(cx, true));
    cx.on_action(|_: &HeadingDemote, cx| shift(cx, false));
    cx.on_action(|_: &SectionSelect, cx| {
        with_target(cx, |t, editor, window, cx| {
            let text = editor.read(cx).value().to_string();
            if editor.read(cx).text_revision() != t.revision {
                return;
            }
            let Some(r) = blocks::section_range(&text, t.spot.line) else { return };
            editor.update(cx, |s, cx| {
                s.set_selected_range(r, cx);
                s.focus(window, cx);
            });
        })
    });
    cx.on_action(|_: &SectionFold, cx| {
        with_target(cx, |t, editor, _, cx| {
            let line = t.spot.line;
            editor.update(cx, |s, cx| {
                if s.fold_state_at_line(line) == Some(false) {
                    s.toggle_fold_at_line(line, cx);
                }
            });
        })
    });
    cx.on_action(|_: &SectionCopy, cx| {
        with_target(cx, |t, editor, _, cx| {
            let text = editor.read(cx).value().to_string();
            if let Some(r) = blocks::section_range(&text, t.spot.line) {
                copy(cx, text[r].to_string());
            }
        })
    });
    cx.on_action(|_: &ListIndent, cx| shift(cx, false));
    cx.on_action(|_: &ListOutdent, cx| shift(cx, true));
    cx.on_action(|_: &ListBullet, cx| convert_list(cx, ListKind::Bullet));
    cx.on_action(|_: &ListNumbered, cx| convert_list(cx, ListKind::Numbered));
    cx.on_action(|_: &ListTask, cx| convert_list(cx, ListKind::Task));
    cx.on_action(|_: &CodeCopy, cx| {
        with_target(cx, |t, editor, _, cx| {
            let Some(f) = &t.spot.fence else { return };
            let s = editor.read(cx);
            if s.text_revision() != t.revision || f.body.end > s.text().len() {
                return;
            }
            let body = s.text().slice(f.body.clone()).to_string();
            copy(cx, body);
        })
    });
    cx.on_action(|_: &CodeLanguage, cx| change_language(cx));
    // 제목 줄: 본문으로·제목 번호 매기기(도구 메뉴 명령으로 넘긴다)
    cx.on_action(|_: &HeadingToBody, cx| format_line(cx, Format::Paragraph));
    cx.on_action(|_: &NumberHeadings, cx| forward(cx, "tools.number_headings"));
    // 빈 줄: 삽입 메뉴 명령으로
    cx.on_action(|_: &InsertTable, cx| forward(cx, "insert.table"));
    cx.on_action(|_: &InsertImage, cx| forward(cx, "insert.image"));
    cx.on_action(|_: &InsertLink, cx| forward(cx, "insert.link"));
    cx.on_action(|_: &InsertDiagram, cx| forward(cx, "insert.diagram"));
    // 보통 문단 줄
    cx.on_action(|_: &HeadingOne, cx| format_line(cx, Format::H1));
    cx.on_action(|_: &HeadingTwo, cx| format_line(cx, Format::H2));
    cx.on_action(|_: &HeadingThree, cx| format_line(cx, Format::H3));
    cx.on_action(|_: &MakeQuote, cx| format_line(cx, Format::Quote));
    cx.on_action(|_: &MakeCodeBlock, cx| {
        edit_target(cx, |text, t| {
            let (r, new, caret) = blocks::code_block_edit(text, t.spot.line)?;
            Some((vec![(r, new)], Some(caret)))
        })
    });
    // 인용 줄·할 일 항목
    cx.on_action(|_: &Unquote, cx| edit_target(cx, |text, t| Some((blocks::unquote_edits(text, t.spot.line), None))));
    let toggle = |cx: &mut App| edit_target(cx, |text, t| Some((vec![blocks::task_toggle_edit(text, t.spot.line)?], None)));
    cx.on_action(move |_: &TaskCheck, cx| toggle(cx));
    cx.on_action(move |_: &TaskUncheck, cx| toggle(cx));
    // 낱말: 찾기 창을 그 낱말로 연다(편집 > 찾기와 같은 편집기 찾기 줄) · 같은 단어 모두 선택
    cx.on_action(|_: &FindWord, cx| {
        with_target(cx, |t, editor, window, cx| {
            if !fresh(&t, &editor, window, cx) {
                return;
            }
            let Some(r) = t.spot.word.clone() else { return };
            editor.update(cx, |s, cx| {
                let word = s.text().slice(r).to_string();
                let case_insensitive = s.search_session().case_insensitive;
                s.set_search_query(word, case_insensitive, cx);
                s.open_search(false, cx);
            });
        })
    });
    cx.on_action(|_: &SelectWordAll, cx| {
        with_target(cx, |t, editor, window, cx| {
            if !fresh(&t, &editor, window, cx) {
                return;
            }
            // 캐럿은 누른 낱말 위에 있다 — 그 낱말과 같은 것을 모두 고른다
            crate::manage::selection_cmds::select_all_in(&editor, window, cx);
        })
    });
    cx.on_action(|_: &FixProblem, cx| {
        with_target(cx, |t, editor, window, cx| {
            let Some(fix) = t.fix.clone() else { return };
            if crate::tab_flags::refuse_read_only(window, cx) {
                return;
            }
            if editor.read(cx).text_revision() != t.revision {
                window.push_notification(Notification::info(t!("mdspot-stale")), cx);
                return;
            }
            editor.update(cx, |s, cx| {
                crate::lint_fixes::apply_fix_now(s, &fix, window, cx);
                s.focus(window, cx);
            });
        })
    });
}
