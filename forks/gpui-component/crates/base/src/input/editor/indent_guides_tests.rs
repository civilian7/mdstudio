// lumiStudio: 새 파일 (2026-10-30) — 들여쓰기 안내선 머리 없는 창 시험(indent_guides.rs)
// lumiStudio: 2026-11-25 — 활성 안내선(캐럿이 든 블록) 시험, 덮음 판정은 보통·활성 색 모두
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
    size,
};

use crate::input::EditorState;

struct Harness(Entity<EditorState>);

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.0.clone())
    }
}

fn editor(cx: &mut TestAppContext, text: &str, w: f32) -> (Entity<EditorState>, VisualTestContext) {
    cx.update(crate::init);
    let mut editor = None;
    let text = text.to_string();
    let window = cx.open_window(size(px(w), px(400.)), |window, cx| {
        let state = cx.new(|cx| EditorState::new(window, cx).soft_wrap(true).default_value(text));
        editor = Some(state.clone());
        Harness(state)
    });
    (editor.unwrap(), VisualTestContext::from_window(window.into(), cx))
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
}

/// 창 좌표(배율 적용) `(x, y)`를 안내선(보통 또는 활성) 경로가 덮는지. 캐럿이 든 블록은 활성 색으로 그린다.
fn guide_covers(editor: &Entity<EditorState>, cx: &mut VisualTestContext, x: f32, y: f32) -> bool {
    let (normal, active) = cx.update(|_, cx| {
        let s = &editor.read(cx).editor_style;
        let active = s.editor_indent_guide_active.unwrap_or_else(|| s.border.blend(s.foreground.opacity(0.35)));
        (s.border.opacity(0.85), active)
    });
    covers_with(cx, normal, x, y) || covers_with(cx, active, x, y)
}

/// 보통 안내선 색 경로만 덮는지.
fn normal_guide_covers(editor: &Entity<EditorState>, cx: &mut VisualTestContext, x: f32, y: f32) -> bool {
    let normal = cx.update(|_, cx| editor.read(cx).editor_style.border.opacity(0.85));
    covers_with(cx, normal, x, y)
}

/// 창 좌표(배율 적용) `(x, y)`를 `color` 경로의 삼각형 하나라도 덮는지.
fn covers_with(cx: &mut VisualTestContext, color: gpui::Hsla, x: f32, y: f32) -> bool {
    cx.update(|window, _| {
        let color = gpui::Background::from(color);
        window.rendered_paths().into_iter().filter(|p| p.color == color).any(|p| {
            p.vertices.chunks(3).any(|t| {
                if t.len() < 3 {
                    return false;
                }
                let (a, b, c) = (t[0].xy_position, t[1].xy_position, t[2].xy_position);
                let side = |p1: gpui::Point<gpui::ScaledPixels>, p2: gpui::Point<gpui::ScaledPixels>| {
                    (p2.x.0 - p1.x.0) * (y - p1.y.0) - (p2.y.0 - p1.y.0) * (x - p1.x.0)
                };
                let (d1, d2, d3) = (side(a, b), side(b, c), side(c, a));
                let neg = d1 < 0. || d2 < 0. || d3 < 0.;
                let pos = d1 > 0. || d2 > 0. || d3 > 0.;
                !(neg && pos)
            })
        })
    })
}

/// (안내선 x = 0 열의 창 x, 보이는 줄마다 (위쪽 y, 감긴 행 수), 줄 높이) — 모두 배율 적용.
fn geometry(editor: &Entity<EditorState>, cx: &mut VisualTestContext) -> (f32, Vec<(f32, usize)>, f32) {
    cx.update(|window, cx| {
        let scale = window.scale_factor();
        let s = editor.read(cx);
        let b = s.last_bounds.unwrap();
        let l = s.last_layout.as_ref().unwrap();
        let x = f32::from(b.origin.x + l.line_number_width) * scale;
        let rows = (0..l.lines.len())
            .map(|vi| (f32::from(b.origin.y + l.line_top(vi)) * scale, l.lines[vi].wrapped_lines.len()))
            .collect();
        (x, rows, f32::from(l.line_height) * scale)
    })
}

const BODY: &str = "SELECT\n    abcdef.id AS \"id\",\n    abcdef.signature AS \"signature\", abcdef.summary AS \"summary\", abcdef.kind AS \"kind\",\n    \n\n    abcdef.name AS \"name\"\nFROM t\n";

#[gpui::test]
fn guides_cover_wrapped_rows_and_whitespace_lines(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, BODY, 260.);
    draw(&mut cx);
    let (x, rows, h) = geometry(&editor, &mut cx);
    assert!(rows[2].1 > 1, "긴 줄은 감긴다: {rows:?}");
    let probe = |cx: &mut VisualTestContext, y: f32| guide_covers(&editor, cx, x, y);

    // 들여쓴 줄 첫 행.
    assert!(probe(&mut cx, rows[1].0 + h / 2.));
    // 감긴 줄의 이어지는 행들(예전에는 비었다).
    for r in 1..rows[2].1 {
        assert!(probe(&mut cx, rows[2].0 + h * r as f32 + h / 2.), "감긴 {r}번째 행");
    }
    // 공백만 있는 줄·빈 줄도 잇는다.
    assert!(probe(&mut cx, rows[3].0 + h / 2.), "공백만 있는 줄");
    assert!(probe(&mut cx, rows[4].0 + h / 2.), "빈 줄");
    // 들여쓰기 없는 줄에는 없다.
    assert!(!probe(&mut cx, rows[0].0 + h / 2.), "SELECT 줄");
    assert!(!probe(&mut cx, rows[6].0 + h / 2.), "FROM 줄");
}

#[gpui::test]
fn last_wrapped_line_of_a_block_is_covered(cx: &mut TestAppContext) {
    // 감긴 줄 바로 뒤가 들여쓰기 없는 줄이면 이어 긋기로 메워지지 않는다 — 줄 자체가 모든 행을 덮어야 한다.
    let body = "SELECT\n        abcdef.signature AS \"signature\", abcdef.summary AS \"summary\", abcdef.kind AS \"kind\"\nFROM t\n";
    let (editor, mut cx) = editor(cx, body, 260.);
    draw(&mut cx);
    let (x, rows, h) = geometry(&editor, &mut cx);
    assert!(rows[1].1 > 1, "긴 줄은 감긴다: {rows:?}");
    let last = rows[1].0 + h * (rows[1].1 - 1) as f32 + h / 2.;
    assert!(guide_covers(&editor, &mut cx, x, last), "마지막 감긴 행");
    assert!(!guide_covers(&editor, &mut cx, x, rows[2].0 + h / 2.), "FROM 줄");
}

/// 활성 안내선 색으로 그린 경로 꼭짓점의 (가운데 x, 위 y, 아래 y) — 배율 적용. 없으면 `None`.
fn active_extent(cx: &mut VisualTestContext, color: gpui::Hsla) -> Option<(f32, f32, f32)> {
    cx.update(|window, _| {
        let color = gpui::Background::from(color);
        let v: Vec<_> = window
            .rendered_paths()
            .into_iter()
            .filter(|p| p.color == color)
            .flat_map(|p| p.vertices.into_iter().map(|v| v.xy_position))
            .collect();
        if v.is_empty() {
            return None;
        }
        let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for p in v {
            x0 = x0.min(p.x.0);
            x1 = x1.max(p.x.0);
            y0 = y0.min(p.y.0);
            y1 = y1.max(p.y.0);
        }
        assert!(x1 - x0 < 4., "활성 안내선은 한 줄기: {x0}..{x1}");
        Some(((x0 + x1) / 2., y0, y1))
    })
}

fn put_caret(editor: &Entity<EditorState>, cx: &mut VisualTestContext, line: usize) {
    editor.update(cx, |s, cx| {
        let text = s.text.to_string();
        let offset: usize = text.split('\n').take(line).map(|l| l.len() + 1).sum::<usize>()
            + text.split('\n').nth(line).map_or(0, |l| l.len() - l.trim_start().len());
        s.set_selected_range(offset..offset, cx);
    });
}

/// 화면 캡처(2026-11-25)와 같은 JSON.
const JSON: &str = "{\n  \"order\": {\n    \"id\": 12345,\n    \"items\": [\n      {\n        \"sku\": \"A-1\",\n        \"qty\": 3\n      },\n      {\n        \"sku\": \"B-7\",\n        \"qty\": 1\n      }\n    ],\n    \"memo\": \"x\"\n  },\n  \"user\": \"admin\"\n}";

#[gpui::test]
fn active_guide_follows_the_caret_block(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, JSON, 600.);
    let active = gpui::hsla(0., 1., 0.5, 1.);
    editor.update(&mut cx, |s, _| {
        let mut style = s.editor_style.clone();
        style.editor_indent_guide_active = Some(active);
        s.set_editor_style(style);
    });

    // "sku" 줄(5): `{ … }` 객체(5~6 줄)의 안내선만.
    put_caret(&editor, &mut cx, 5);
    draw(&mut cx);
    let (x0, rows, h) = geometry(&editor, &mut cx);
    let (x_obj, top, bottom) = active_extent(&mut cx, active).expect("활성 안내선");
    assert!((top - rows[5].0).abs() < 1., "위 {top} / 5 줄 {}", rows[5].0);
    assert!(bottom <= rows[7].0 + 0.5 && bottom > rows[6].0 + h / 2., "아래 {bottom} / 7 줄 {}", rows[7].0);
    // 그 자리는 보통 색으로 겹쳐 긋지 않는다.
    assert!(!normal_guide_covers(&editor, &mut cx, x_obj, rows[5].0 + h / 2.), "보통 색이 활성 구간을 덮는다");
    // 같은 열 다른 객체(9~10 줄)는 보통 색.
    assert!(normal_guide_covers(&editor, &mut cx, x_obj, rows[9].0 + h / 2.), "다른 블록은 보통 색");

    // "id" 줄(2): "order" 객체 안내선(2칸) — 2~13 줄.
    put_caret(&editor, &mut cx, 2);
    draw(&mut cx);
    let (x_order, top, bottom) = active_extent(&mut cx, active).expect("활성 안내선");
    assert!((top - rows[2].0).abs() < 1.);
    assert!(bottom <= rows[14].0 + 0.5 && bottom > rows[13].0 + h / 2.);
    // 6칸 열은 2칸 열의 세 배 거리.
    let ratio = (x_obj - x0) / (x_order - x0);
    assert!((ratio - 3.).abs() < 0.2, "열 비율 {ratio} ({x0} {x_order} {x_obj})");

    // 맨 위 줄 밖 최상위 줄이 없는 글: 들여쓰기 없는 줄에 캐럿이면 활성 안내선 없음.
    editor.update_in(&mut cx, |s, window, cx| s.set_value("SELECT a\nFROM t\n    WHERE x", window, cx));
    put_caret(&editor, &mut cx, 0);
    draw(&mut cx);
    assert_eq!(active_extent(&mut cx, active), None);
}

#[gpui::test]
fn no_guides_when_turned_off(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, BODY, 260.);
    editor.update_in(&mut cx, |s, window, cx| s.set_indent_guides(false, window, cx));
    draw(&mut cx);
    let (x, rows, h) = geometry(&editor, &mut cx);
    assert!(!guide_covers(&editor, &mut cx, x, rows[1].0 + h / 2.));
}
