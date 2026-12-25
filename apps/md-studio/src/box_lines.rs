//! 괘선 줄 좁히기(2026-11-10, 사용자 지시: 괘선일 때는 행간을 줄여 괘선 문자가 붙게).
//!
//! 괘선 문자(U+2500~U+257F)는 글꼴의 **타고난 줄 높이**(위 + 아래)를 꽉 채우게 그려져 있다. 편집기 줄 간격(기본 1.5)이 그보다
//! 크면 표·트리의 세로선이 줄마다 끊긴다. 괘선 문자가 든 줄만 행 높이를 타고난 높이로 줄인다 — 글자 크기·줄 바꿈은 그대로
//! (포크 `set_tight_lines`, row_heights.rs). 미리보기의 괘선 코드 블록은 포크 `lumi_box_text.rs` 가 같은 높이를 쓴다.
//!
//! 글이 바뀔 때마다 바로 다시 건다(포크가 편집을 따라 옮기지 않는다 — 미루면 그 사이 줄 높이가 엉뚱한 줄에 걸린다): 글 판·배율이
//! 같으면 아무 일도 하지 않고, [`MAX_BYTES`] 를 넘는 문서는 좁히지 않는다(타자마다 글 전체를 훑으므로). 훑기는 Rope 청크를
//! 그대로 읽는다(글을 `String` 으로 펴지 않는다).

use std::collections::HashMap;
use std::ops::Range;

use gpui_kit::component::input::EditorState;
use gpui_kit::{App, Entity, EntityId, Global, Subscription};

/// 이보다 긴 문서는 좁히지 않는다.
const MAX_BYTES: usize = 2 * 1024 * 1024;

struct Slot {
    /// (글 판, 배율 × 1000).
    last: Option<(u64, u32)>,
    _sub: Subscription,
    _release: Subscription,
}

#[derive(Default)]
struct Slots(HashMap<EntityId, Slot>);

impl Global for Slots {}

/// 괘선 문자가 든 줄 범위(이어진 줄은 한 범위). UTF-8 에서 U+2500~U+257F 는 `E2 94 xx`·`E2 95 xx` 다.
#[cfg(test)]
pub(crate) fn box_line_ranges(text: &str) -> Vec<Range<usize>> {
    box_line_ranges_in(std::iter::once(text))
}

/// 같은 일을 글 조각들로(편집기 Rope 의 청크를 그대로 훑는다 — 타자마다 글 전체를 `String` 으로 펴지 않는다, docs/94 속도 10).
/// 조각은 글자 경계에서 나뉜다(`&str`)는 것만 기댄다: 세 바이트 글자가 조각 사이에 걸치지 않는다.
pub(crate) fn box_line_ranges_in<'a>(chunks: impl Iterator<Item = &'a str>) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut line = 0usize;
    // 이 줄에서 괘선을 이미 찾았다 — 줄 끝까지 더 볼 것이 없다(조각을 넘어 이어진다)
    let mut found = false;
    for chunk in chunks {
        let b = chunk.as_bytes();
        let mut i = 0usize;
        while i < b.len() {
            if found {
                match b[i..].iter().position(|&c| c == b'\n') {
                    Some(n) => {
                        i += n + 1;
                        line += 1;
                        found = false;
                    }
                    None => break,
                }
                continue;
            }
            match b[i] {
                b'\n' => line += 1,
                0xE2 if matches!(b.get(i + 1), Some(0x94 | 0x95)) => {
                    match out.last_mut() {
                        Some(r) if r.end == line + 1 => {}
                        Some(r) if r.end == line => r.end = line + 1,
                        _ => out.push(line..line + 1),
                    }
                    found = true;
                    continue;
                }
                _ => {}
            }
            i += 1;
        }
    }
    out
}

/// 행 높이 배율: 글꼴의 타고난 줄 높이 ÷ 편집기 줄 간격. 1 이상이면(줄 간격이 이미 좁다) 좁힐 것이 없다.
fn scale(cx: &App) -> f32 {
    let ts = cx.text_system();
    let id = ts.resolve_font(&gpui_kit::font(lumi_theme::mono_font_family(cx)));
    let size = gpui_kit::px(100.);
    let natural = (f32::from(ts.ascent(id, size)).abs() + f32::from(ts.descent(id, size)).abs()) / 100.;
    scale_for(natural, crate::manage::editor_prefs::line_spacing(cx))
}

fn scale_for(natural: f32, spacing: f32) -> f32 {
    if !natural.is_finite() || natural <= 0. {
        return 1.;
    }
    (natural.clamp(1.0, 1.5) / spacing).min(1.)
}

/// 새 편집기에 단다(`tab.rs make_editor`, 두 번째부터는 아무 일 없음).
pub(crate) fn attach(editor: &Entity<EditorState>, cx: &mut App) {
    let id = editor.entity_id();
    if cx.try_global::<Slots>().is_some_and(|s| s.0.contains_key(&id)) {
        return;
    }
    let sub = cx.observe(editor, |e, cx| refresh(&e, cx));
    let release = cx.observe_release(editor, move |_, cx| {
        if cx.try_global::<Slots>().is_some_and(|s| s.0.contains_key(&id)) {
            cx.default_global::<Slots>().0.remove(&id);
        }
    });
    cx.default_global::<Slots>().0.insert(id, Slot { last: None, _sub: sub, _release: release });
    refresh(editor, cx);
}

fn refresh(editor: &Entity<EditorState>, cx: &mut App) {
    let id = editor.entity_id();
    let s = scale(cx);
    let key = (editor.read(cx).text_revision(), (s * 1000.).round() as u32);
    let Some(slot) = cx.default_global::<Slots>().0.get_mut(&id) else { return };
    if slot.last == Some(key) {
        return;
    }
    slot.last = Some(key);
    let lines = if s >= 1. || editor.read(cx).text().len() > MAX_BYTES {
        Vec::new()
    } else {
        box_line_ranges_in(editor.read(cx).text().chunks()).into_iter().map(|r| (r, s)).collect()
    };
    editor.update(cx, |e, cx| e.set_tight_lines(lines, cx));
}

/// 열린 편집기 모두 다시(줄 간격·글꼴 설정을 바꾼 뒤).
pub(crate) fn refresh_all(cx: &mut App) {
    let ids: Vec<EntityId> = cx.try_global::<Slots>().map(|s| s.0.keys().copied().collect()).unwrap_or_default();
    let editors: Vec<Entity<EditorState>> = crate::area::AreaHandle::get(cx)
        .map(|a| a.read(cx).tab_entities().iter().map(|t| t.read(cx).primary_editor().clone()).collect())
        .unwrap_or_default();
    for e in editors.into_iter().filter(|e| ids.contains(&e.entity_id())) {
        refresh(&e, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_runs_of_lines_with_box_characters() {
        let text = "글\n┌─┐\n│가│\n└─┘\n\n보통 줄\n├─ a\n끝 ║";
        assert_eq!(box_line_ranges(text), vec![1..4, 6..8]);
        assert!(box_line_ranges("표 | a | b |\n+---+\n— → ★").is_empty(), "아스키 표·다른 기호는 괘선이 아니다");
        assert_eq!(box_line_ranges("─"), vec![0..1]);
        assert!(box_line_ranges("").is_empty());
    }

    /// 조각으로 나눠 훑어도(편집기 Rope 청크) 통째로 훑은 것과 같다 — 줄·괘선 줄이 조각 사이에 걸쳐도.
    #[test]
    fn chunked_scan_matches_whole_text() {
        let text = "글\n┌─┐\n│가│\n└─┘\n\n보통 줄\n├─ a\n끝 ║\n".repeat(40);
        let want = box_line_ranges(&text);
        assert!(!want.is_empty());
        for size in [1usize, 2, 3, 5, 7, 16, 61] {
            // 글자 경계에서만 자른다(Rope 청크가 그렇다)
            let mut chunks = Vec::new();
            let mut at = 0;
            while at < text.len() {
                let mut end = (at + size).min(text.len());
                while !text.is_char_boundary(end) {
                    end += 1;
                }
                chunks.push(&text[at..end]);
                at = end;
            }
            assert_eq!(box_line_ranges_in(chunks.into_iter()), want, "조각 {size}바이트");
        }
        // 실제 Rope 청크로도
        let rope = gpui_kit::component::input::Rope::from(text.as_str());
        assert_eq!(box_line_ranges_in(rope.chunks()), want);
    }

    #[test]
    fn scale_is_the_font_height_over_the_spacing() {
        assert!((scale_for(1.2, 1.5) - 0.8).abs() < 1e-6);
        assert_eq!(scale_for(1.3, 1.0), 1.0, "줄 간격이 이미 좁으면 그대로");
        assert_eq!(scale_for(f32::NAN, 1.5), 1.0);
        assert!((scale_for(0.5, 1.5) - 1.0 / 1.5).abs() < 1e-6, "이상한 글꼴 값은 1 로 자른다");
    }
}
