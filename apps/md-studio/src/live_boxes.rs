//! 실시간 미리보기의 줄 안 칸(포크 `InlineBox`)을 두 곳이 나눠 쓴다(2026-11-06):
//! - 문장 속 수식 `$…$` 그림(`live_blocks.rs`, 위젯이 켜져 있을 때),
//! - 표기 그림 — 글머리 목록 기호 •◦▪·할 일 상자 ☐/☑ (`live_preview.rs`, 표기 감추기가 켜져 있을 때 — 원본 `BULLET_GLYPHS`·`TASK_*_GLYPH`).
//!
//! 포크 편집기는 칸 목록·그리기·누르기 처리기를 하나씩만 갖는다. 그래서 두 쪽이 자기 몫을 여기에 두면 합쳐서 걸고, 그리기·누르기는
//! 칸 표지([`SYNTAX_BIT`])로 나눠 보낸다. 표기 칸 표지 = `SYNTAX_BIT | 종류 번호`(같은 표지 칸이 여럿이어도 된다 — 칸은 범위로 가린다).

use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::base::input::{InlineBox, InlineBoxClick, InlineBoxRenderer};
use gpui_kit::component::input::EditorState;
use gpui_kit::*;

/// 표기 칸 표지에 켜는 비트(수식 칸 표지는 이 비트를 끈다).
pub(crate) const SYNTAX_BIT: u64 = 1 << 63;

/// 칸 몫.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Math,
    Syntax,
}

#[derive(Default)]
struct Entry {
    math: Vec<InlineBox>,
    syntax: Vec<InlineBox>,
}

#[derive(Default)]
struct Parts {
    entries: HashMap<EntityId, Entry>,
    subs: HashMap<EntityId, Subscription>,
}

impl Global for Parts {}

/// 이 편집기의 몫 하나를 바꾸고 합친 칸을 건다(처음이면 그리기·누르기 처리기도 건다).
pub(crate) fn set(editor: &Entity<EditorState>, part: Part, boxes: Vec<InlineBox>, cx: &mut App) {
    let id = editor.entity_id();
    if !cx.try_global::<Parts>().is_some_and(|p| p.subs.contains_key(&id)) {
        let sub = cx.observe_release(editor, move |_, cx| {
            if cx.has_global::<Parts>() {
                let p = cx.global_mut::<Parts>();
                p.entries.remove(&id);
                p.subs.remove(&id);
            }
        });
        cx.default_global::<Parts>().subs.insert(id, sub);
    }
    let parts = cx.default_global::<Parts>();
    let entry = parts.entries.entry(id).or_default();
    let slot = match part {
        Part::Math => &mut entry.math,
        Part::Syntax => &mut entry.syntax,
    };
    // 같아 보여도 건다 — 편집이 칸에 닿으면 포크가 그 칸을 버리므로 여기 기억과 편집기가 다를 수 있다(같으면 포크가 건너뛴다)
    *slot = boxes;
    let mut all: Vec<InlineBox> = entry.math.iter().chain(entry.syntax.iter()).cloned().collect();
    all.sort_by_key(|b| b.range.start);
    let weak = editor.downgrade();
    editor.update(cx, |s, cx| {
        if !s.has_inline_box_renderer() {
            s.set_inline_box_renderer(Some(renderer()), cx);
        }
        if !s.has_inline_box_click_handler() {
            s.set_inline_box_click_handler(Some(Rc::new(move |click: &InlineBoxClick, window: &mut Window, cx: &mut App| {
                if click.id & SYNTAX_BIT != 0 {
                    crate::live_preview::on_box_click(&weak, click, window, cx);
                }
            })));
        }
        s.set_inline_boxes(all, cx);
    });
}

/// 이 편집기에 지금 건 몫(시험·누르기 뒤 바로 고쳐 걸기).
pub(crate) fn get(editor: &Entity<EditorState>, part: Part, cx: &App) -> Vec<InlineBox> {
    cx.try_global::<Parts>()
        .and_then(|p| p.entries.get(&editor.entity_id()))
        .map(|e| match part {
            Part::Math => e.math.clone(),
            Part::Syntax => e.syntax.clone(),
        })
        .unwrap_or_default()
}

/// 표지로 나눠 그린다.
fn renderer() -> InlineBoxRenderer {
    Rc::new(|b: &InlineBox, size: Size<Pixels>, window: &mut Window, cx: &mut App| {
        if b.id & SYNTAX_BIT != 0 { crate::live_preview::syntax_box_el(b, size, window, cx) } else { crate::live_blocks::inline_math_el(b, size, cx) }
    })
}
