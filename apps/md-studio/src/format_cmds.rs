//! 서식 명령(굵게·제목·목록 …): 메뉴 `서식`, 단축키는 원본(`LumiMD.Shortcuts`)의 표를 따른다.
//! 글 규칙은 툴킷 독립 `md_studio_document::format`, 여기서는 명령 등록과 편집기 적용만 한다.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::*;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_document::format::Format;

use crate::area::AreaHandle;

pub(crate) const MENU: &str = "format";
/// 본문·제목 1~6 하위 메뉴.
const HEADING_MENU: &str = "format/heading";

gpui_kit::actions!(
    md_format,
    [
        FormatBold,
        FormatItalic,
        FormatStrike,
        FormatCode,
        FormatLink,
        FormatParagraph,
        FormatH1,
        FormatH2,
        FormatH3,
        FormatH4,
        FormatH5,
        FormatH6,
        FormatBullet,
        FormatOrdered,
        FormatTask,
        FormatQuote,
        FormatCodeBlock,
        FormatRule,
    ]
);

/// 서식 명령 하나: ID, 서식, 아이콘, 키, 메뉴 순서, 도구 모음 순서(없으면 `None`).
struct Entry {
    id: &'static str,
    format: Format,
    icon: Lucide,
    key: &'static str,
    order: u32,
    toolbar: Option<u32>,
}

const ENTRIES: &[Entry] = &[
    Entry { id: "format.bold", format: Format::Bold, icon: Lucide::Bold, key: "secondary-b", order: 100, toolbar: Some(200) },
    Entry { id: "format.italic", format: Format::Italic, icon: Lucide::Italic, key: "secondary-i", order: 110, toolbar: Some(210) },
    Entry { id: "format.strike", format: Format::Strike, icon: Lucide::Strikethrough, key: "alt-d", order: 120, toolbar: Some(220) },
    Entry { id: "format.code", format: Format::Code, icon: Lucide::Code, key: "alt-c", order: 130, toolbar: Some(230) },
    Entry { id: "format.link", format: Format::Link, icon: Lucide::Link, key: "alt-l", order: 140, toolbar: Some(240) },
    Entry { id: "format.paragraph", format: Format::Paragraph, icon: Lucide::Pilcrow, key: "alt-0", order: 200, toolbar: None },
    Entry { id: "format.h1", format: Format::H1, icon: Lucide::Heading1, key: "alt-1", order: 210, toolbar: None },
    Entry { id: "format.h2", format: Format::H2, icon: Lucide::Heading2, key: "alt-2", order: 220, toolbar: None },
    Entry { id: "format.h3", format: Format::H3, icon: Lucide::Heading3, key: "alt-3", order: 230, toolbar: None },
    Entry { id: "format.h4", format: Format::H4, icon: Lucide::Heading4, key: "alt-4", order: 240, toolbar: None },
    Entry { id: "format.h5", format: Format::H5, icon: Lucide::Heading5, key: "alt-5", order: 250, toolbar: None },
    Entry { id: "format.h6", format: Format::H6, icon: Lucide::Heading6, key: "alt-6", order: 260, toolbar: None },
    Entry { id: "format.bullet", format: Format::Bullet, icon: Lucide::List, key: "alt-7", order: 400, toolbar: Some(300) },
    Entry { id: "format.ordered", format: Format::Ordered, icon: Lucide::ListOrdered, key: "alt-8", order: 410, toolbar: Some(310) },
    Entry { id: "format.task", format: Format::Task, icon: Lucide::ListTodo, key: "alt-9", order: 420, toolbar: Some(320) },
    Entry { id: "format.quote", format: Format::Quote, icon: Lucide::Quote, key: "alt-q", order: 500, toolbar: Some(330) },
    Entry { id: "format.code_block", format: Format::CodeBlock, icon: Lucide::SquareCode, key: "alt-k", order: 510, toolbar: None },
    Entry { id: "format.rule", format: Format::HorizontalRule, icon: Lucide::Minus, key: "alt-r", order: 520, toolbar: None },
];

/// 글을 고칠 수 있을 때만 켠다(문서가 있고, 편집기가 보이고, 읽기 전용이 아니다 — `crate::menu_ctx::write`).
fn has_doc(cx: &App) -> bool {
    crate::menu_ctx::write(cx)
}

fn spec(e: &Entry) -> ActionSpec {
    let s = match e.format {
        Format::Bold => ActionSpec::new(e.id, FormatBold),
        Format::Italic => ActionSpec::new(e.id, FormatItalic),
        Format::Strike => ActionSpec::new(e.id, FormatStrike),
        Format::Code => ActionSpec::new(e.id, FormatCode),
        Format::Link => ActionSpec::new(e.id, FormatLink),
        Format::Paragraph => ActionSpec::new(e.id, FormatParagraph),
        Format::H1 => ActionSpec::new(e.id, FormatH1),
        Format::H2 => ActionSpec::new(e.id, FormatH2),
        Format::H3 => ActionSpec::new(e.id, FormatH3),
        Format::H4 => ActionSpec::new(e.id, FormatH4),
        Format::H5 => ActionSpec::new(e.id, FormatH5),
        Format::H6 => ActionSpec::new(e.id, FormatH6),
        Format::Bullet => ActionSpec::new(e.id, FormatBullet),
        Format::Ordered => ActionSpec::new(e.id, FormatOrdered),
        Format::Task => ActionSpec::new(e.id, FormatTask),
        Format::Quote => ActionSpec::new(e.id, FormatQuote),
        Format::CodeBlock => ActionSpec::new(e.id, FormatCodeBlock),
        Format::HorizontalRule => ActionSpec::new(e.id, FormatRule),
    };
    // 본문·제목 1~6은 `제목 ▸` 하위 메뉴로(2026-11-07)
    let path = if (200..300).contains(&e.order) { HEADING_MENU } else { MENU };
    let s = s.icon(e.icon.clone()).key(e.key).menu(path, e.order).enabled_when(has_doc);
    match e.toolbar {
        Some(order) => s.toolbar("format", order),
        None => s,
    }
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.add_menu(MENU, 300)?;
    reg.add_menu(HEADING_MENU, 200)?;
    for e in ENTRIES {
        reg.register(spec(e))?;
    }
    Ok(())
}

fn apply(format: Format, cx: &mut App) {
    let Some(area) = AreaHandle::get(cx) else { return };
    crate::with_window(cx, move |window, cx| {
        area.update(cx, |a, cx| a.apply_format(format, window, cx));
    });
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &FormatBold, cx| apply(Format::Bold, cx));
    cx.on_action(|_: &FormatItalic, cx| apply(Format::Italic, cx));
    cx.on_action(|_: &FormatStrike, cx| apply(Format::Strike, cx));
    cx.on_action(|_: &FormatCode, cx| apply(Format::Code, cx));
    cx.on_action(|_: &FormatLink, cx| apply(Format::Link, cx));
    cx.on_action(|_: &FormatParagraph, cx| apply(Format::Paragraph, cx));
    cx.on_action(|_: &FormatH1, cx| apply(Format::H1, cx));
    cx.on_action(|_: &FormatH2, cx| apply(Format::H2, cx));
    cx.on_action(|_: &FormatH3, cx| apply(Format::H3, cx));
    cx.on_action(|_: &FormatH4, cx| apply(Format::H4, cx));
    cx.on_action(|_: &FormatH5, cx| apply(Format::H5, cx));
    cx.on_action(|_: &FormatH6, cx| apply(Format::H6, cx));
    cx.on_action(|_: &FormatBullet, cx| apply(Format::Bullet, cx));
    cx.on_action(|_: &FormatOrdered, cx| apply(Format::Ordered, cx));
    cx.on_action(|_: &FormatTask, cx| apply(Format::Task, cx));
    cx.on_action(|_: &FormatQuote, cx| apply(Format::Quote, cx));
    cx.on_action(|_: &FormatCodeBlock, cx| apply(Format::CodeBlock, cx));
    cx.on_action(|_: &FormatRule, cx| apply(Format::HorizontalRule, cx));
}
