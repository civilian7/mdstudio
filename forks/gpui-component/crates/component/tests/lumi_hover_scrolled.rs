// lumiStudio: 새 파일 (2026-10-31) — 굴린 편집기에서도 밑줄 위 마우스가 진단 카드를 띄우는지 시험
//! lumiStudio: hovering a diagnostic must open its card wherever the editor is scrolled.
//!
//! `last_bounds` is the text box with the scroll offset folded into its origin
//! (its size is the visible box). The mouse-move handler used it as "is the
//! pointer over the editor", so after scrolling down by `d` the lowest `d`
//! pixels of the editor counted as outside and every squiggle there was dead.

#[cfg(feature = "gpui-fast")]
extern crate gpui_fast as gpui;

use gpui::{
    AppContext as _, Context, Entity, IntoElement, Modifiers, ParentElement as _, Render,
    Styled as _, TestAppContext, VisualTestContext, Window, div, point, px, size,
};
use gpui_base::input::{Diagnostic, Position};
use gpui_component::input::{Editor, EditorState};

struct Harness {
    state: Entity<EditorState>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(Editor::new(&self.state).appearance(false).bordered(false).size_full())
    }
}

const ID: &str = "/*SQL_ID: com-sds-healthcare-ehr-api-med-mn-mnz-dao-MnzSmrtHsptPtntListAPIDAO-listSmrtHsptSthsPtnt */";

/// 문장 `n`개: 머리 주석 + `SELECT col_i FROM t WHERE a = NULL;` — 밑줄은 `= NULL`.
fn script(n: usize) -> String {
    (0..n).map(|i| format!("{ID}\nSELECT col_{i} FROM t WHERE a = NULL;\n")).collect()
}

fn setup(cx: &mut TestAppContext, text: String, wrap: bool) -> (Entity<EditorState>, &mut VisualTestContext) {
    cx.update(gpui_component::init);
    let mut state = None;
    let (_, vcx) = cx.add_window_view(|window, cx| {
        let editor = cx.new(|cx| EditorState::new(window, cx).language("sql").soft_wrap(wrap).default_value(text.clone()));
        editor.update(cx, |s, cx| {
            let lines: Vec<&str> = text.split('\n').collect();
            let set = s.diagnostics_mut().expect("code editor diagnostics");
            for (line, l) in lines.iter().enumerate() {
                if let Some(col) = l.find("= NULL") {
                    let p = |c: usize| Position::new(line as u32, c as u32);
                    set.push(Diagnostic::new(p(col)..p(col + 6), "use IS NULL"));
                }
            }
            cx.notify();
        });
        state = Some(editor.clone());
        Harness { state: editor }
    });
    VisualTestContext::update(vcx, |window, _| window.resize(size(px(700.), px(400.))));
    (state.unwrap(), vcx)
}

/// 보이는 밑줄마다 가운데에 마우스를 올린다 → (본 수, 카드가 안 뜬 수).
fn hover_visible(cx: &mut VisualTestContext, state: &Entity<EditorState>) -> (usize, usize) {
    VisualTestContext::update(cx, |window, cx| window.draw(cx).clear(cx));
    let (area, entries) = cx.read(|cx| {
        let s = state.read(cx);
        (s.input_bounds(), s.diagnostics().unwrap().iter().cloned().collect::<Vec<_>>())
    });
    let (mut seen, mut dead) = (0, 0);
    for e in entries {
        let Some(b) = cx.read(|cx| state.read(cx).range_to_bounds(&e.range)) else { continue };
        if !area.contains(&b.center()) || b.size.width <= px(1.) {
            continue;
        }
        seen += 1;
        cx.update(|_, cx| state.update(cx, |s, cx| s.clear_diagnostic_popover(cx)));
        cx.simulate_mouse_move(b.center(), None, Modifiers::none());
        cx.run_until_parked();
        if cx.read(|cx| state.read(cx).diagnostic_popover().map(|d| d.range.clone())) != Some(e.range.clone()) {
            dead += 1;
        }
    }
    (seen, dead)
}

#[gpui::test]
fn diagnostic_card_opens_after_vertical_scroll(cx: &mut TestAppContext) {
    let (state, cx) = setup(cx, script(60), true);
    let (seen, dead) = hover_visible(cx, &state);
    assert!(seen >= 4, "unscrolled: {seen}");
    assert_eq!(dead, 0, "unscrolled");
    for y in [-200.0, -1000.0, -2000.0] {
        cx.update(|_, cx| state.update(cx, |s, cx| s.set_scroll_offset(point(px(0.), px(y)), cx)));
        let (seen, dead) = hover_visible(cx, &state);
        assert!(seen >= 4, "scroll {y}: {seen}");
        assert_eq!(dead, 0, "scroll {y}: {dead} of {seen} squiggles had no card");
    }
}

#[gpui::test]
fn diagnostic_card_opens_after_horizontal_scroll(cx: &mut TestAppContext) {
    // 긴 머리 주석과 같은 줄의 밑줄: 가로로 굴려야 보인다.
    let text: String = (0..20).map(|i| format!("{ID}{ID} SELECT col_{i} FROM t WHERE a = NULL;\n")).collect();
    let (state, cx) = setup(cx, text, false);
    cx.update(|_, cx| state.update(cx, |s, cx| s.set_scroll_offset(point(px(-1400.), px(0.)), cx)));
    let (seen, dead) = hover_visible(cx, &state);
    assert!(seen >= 4, "{seen}");
    assert_eq!(dead, 0, "{dead} of {seen} squiggles had no card");
}
