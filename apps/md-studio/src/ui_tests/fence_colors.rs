//! 편집기 본문 펜스 코드 색(`fence_colors.rs`, docs/59): 문법 없는 언어만·테마 색·편집 따라감·끄기·큰 문서.

use std::time::{Duration, Instant};

use gpui::Hsla;
use gpui_kit::component::ActiveTheme as _;

use super::*;

const DOC: &str = "# 제목\n\npublic class 밖 int x = 5;\n\n```csharp\n// note\npublic class A { string s = \"x\"; int n = 5; }\n```\n\n```powershell\n# ps comment\n$name = \"lumi\"\nif ($name) { Write-Host 1 }\n```\n\n~~~kotlin\nfun main() { val v = 42 }\n~~~\n\n```python\ndef f(): return \"py\" # c\n```\n";

fn painted(cx: &mut TestAppContext) -> (Vec<gpui_kit::component::input::TextDecoration>, Vec<std::ops::Range<usize>>) {
    let e = editor(cx);
    cx.read(|cx| crate::fence_colors::painted_for_test(&e, cx))
}

fn theme_color(cx: &mut TestAppContext, name: &str) -> Option<Hsla> {
    cx.read(|cx| cx.theme().highlight_theme.style(name).and_then(|s| s.color))
}

/// `text` 의 `from` 뒤 첫 `word` 를 덮는 꾸밈 색.
fn color_at(cx: &mut TestAppContext, text: &str, from: &str, word: &str) -> Option<Hsla> {
    let base = text.find(from).unwrap();
    let start = base + text[base..].find(word).unwrap();
    let (list, _) = painted(cx);
    list.iter().find(|d| d.range.start <= start && start + word.len() <= d.range.end).and_then(|d| d.style.color)
}

fn settle_colors(cx: &mut TestAppContext, h: &Harness) {
    for _ in 0..4 {
        cx.executor().advance_clock(Duration::from_millis(200));
        frame(cx, h);
    }
}

#[gpui::test]
fn fences_without_a_grammar_get_theme_colors(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, DOC, 0..0);
    wait_until(cx, "펜스 색", |cx| !painted(cx).0.is_empty());
    let (kw, cm, st, num) = (theme_color(cx, "keyword"), theme_color(cx, "comment"), theme_color(cx, "string"), theme_color(cx, "number"));
    assert!(kw.is_some() && cm.is_some());
    // C#
    assert_eq!(color_at(cx, DOC, "```csharp", "// note"), cm);
    assert_eq!(color_at(cx, DOC, "```csharp", "public"), kw);
    assert_eq!(color_at(cx, DOC, "```csharp", "\"x\""), st);
    assert_eq!(color_at(cx, DOC, "string s", "5"), num);
    // PowerShell
    assert_eq!(color_at(cx, DOC, "```powershell", "# ps comment"), cm);
    assert_eq!(color_at(cx, DOC, "```powershell", "if"), kw);
    // Kotlin(물결 울타리)
    assert_eq!(color_at(cx, DOC, "~~~kotlin", "fun"), kw);
    assert_eq!(color_at(cx, DOC, "~~~kotlin", "val"), kw);
    // 꾸밈은 모두 문법 없는 블록 안에만: 문단의 `public`·울타리 줄·python 블록(tree-sitter 몫)에는 없다
    let blocks: Vec<std::ops::Range<usize>> = ["```csharp\n", "```powershell\n", "~~~kotlin\n"]
        .iter()
        .map(|open| {
            let s = DOC.find(open).unwrap() + open.len();
            let close = if open.starts_with('~') { "~~~" } else { "```" };
            s..s + DOC[s..].find(close).unwrap()
        })
        .collect();
    let (list, tracked) = painted(cx);
    assert_eq!(list.len(), tracked.len());
    for d in &list {
        assert!(blocks.iter().any(|b| b.start <= d.range.start && d.range.end <= b.end), "블록 밖 꾸밈 {:?} {:?}", d.range, &DOC[d.range.clone()]);
    }
    assert!(color_at(cx, DOC, "```python", "def").is_none(), "python 은 tree-sitter 가 칠한다");
}

#[gpui::test]
fn fence_colors_follow_edits_and_switches(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, DOC, 0..0);
    wait_until(cx, "펜스 색", |cx| !painted(cx).0.is_empty());
    let (before, _) = painted(cx);
    // 맨 앞에 줄을 넣으면: 쉼 전에도 편집기가 범위를 옮기고, 쉼 뒤 다시 건 꾸밈도 같은 자리
    focus_editor(cx, &h);
    cx.simulate_input(h.window, "가나\n");
    frame(cx, &h);
    let shift = "가나\n".len();
    let (_, moved) = painted(cx);
    assert_eq!(moved, before.iter().map(|d| d.range.start + shift..d.range.end + shift).collect::<Vec<_>>(), "편집을 따라 옮김");
    settle_colors(cx, &h);
    let (after, tracked) = painted(cx);
    assert_eq!(after.iter().map(|d| d.range.clone()).collect::<Vec<_>>(), moved);
    assert_eq!(tracked, moved);
    // 블록 안을 고치면 그 블록만 다시: `int` → `long`(C# 키워드)
    let now = text(cx);
    let at = now.find("int n").unwrap();
    let e = editor(cx);
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(at..at + 3, cx)));
    cx.simulate_input(h.window, "long");
    settle_colors(cx, &h);
    let now = text(cx);
    let kw = theme_color(cx, "keyword");
    assert_eq!(color_at(cx, &now, "string s", "long"), kw);
    // 블록을 깨면(여는 울타리 지움) 색도 사라진다
    let open = now.find("```csharp").unwrap();
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(open..open + 3, cx)));
    cx.simulate_input(h.window, "x");
    settle_colors(cx, &h);
    let now = text(cx);
    assert!(color_at(cx, &now, "xcsharp", "public").is_none(), "울타리가 아니면 칠하지 않는다");
    // 구문 강조 끄기 → 지움, 켜기 → 다시
    run_command(cx, &h, "view.syntax_highlight");
    assert!(painted(cx).0.is_empty() && painted(cx).1.is_empty());
    run_command(cx, &h, "view.syntax_highlight");
    settle_colors(cx, &h);
    assert!(!painted(cx).0.is_empty());
    // 미리보기만 보기 → 쉰다, 편집기로 돌아오면 다시
    run_command(cx, &h, "view.mode_preview");
    assert!(painted(cx).1.is_empty());
    run_command(cx, &h, "view.mode_editor");
    settle_colors(cx, &h);
    assert!(!painted(cx).0.is_empty());
}

#[gpui::test]
fn big_document_paints_only_near_the_viewport(cx: &mut TestAppContext) {
    let h = start(cx);
    // 5만 줄 남짓: 울타리 2,500개(C# 블록 18줄 + 제목·문단)
    let mut body = String::new();
    for i in 0..2_500 {
        body.push_str(&format!("## 절 {i}\n\n```csharp\n"));
        for j in 0..16 {
            body.push_str(&format!("public int F{j}(string s) {{ return s.Length + {j}; }} // c\n"));
        }
        body.push_str("```\n\n");
    }
    let lines = body.lines().count();
    assert!(lines >= 50_000, "{lines}");
    set_text(cx, &h, &body, 0..0);
    wait_until(cx, "처음 색", |cx| !painted(cx).0.is_empty());
    let e = editor(cx);
    let window = cx.read(|cx| crate::fence_colors::window_for_test(&e, cx)).unwrap();
    assert!(window.end <= 2 * crate::fence_colors::MARGIN + 200, "보이는 줄 ± 여유만: {window:?}");
    let (list, _) = painted(cx);
    let last_line = list.iter().map(|d| body[..d.range.start].matches('\n').count()).max().unwrap();
    assert!(last_line < window.end, "창 밖 줄은 칠하지 않는다");
    // 한가운데로 옮기면 창도 따라간다
    let mid = body.len() / 2;
    let mid = (mid..).find(|&i| body.is_char_boundary(i)).unwrap();
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(mid..mid, cx)));
    frame(cx, &h);
    settle_colors(cx, &h);
    let mid_line = body[..mid].matches('\n').count();
    let window = cx.read(|cx| crate::fence_colors::window_for_test(&e, cx)).unwrap();
    assert!(window.contains(&mid_line), "캐럿 줄 {mid_line} 이 창 {window:?} 안");
    // 입력 한 번 비용: 글자 입력·그리기(쉼 전) / 쉼 뒤 다시 걸기
    focus_editor(cx, &h);
    let started = Instant::now();
    cx.simulate_input(h.window, "x");
    frame(cx, &h);
    let typing = started.elapsed();
    settle_colors(cx, &h);
    // 쉼 뒤 한 번(글 복사·훑기·창 안 블록 강조(기억)·꾸밈 걸기)만 따로
    let mut once = Vec::new();
    for _ in 0..3 {
        let started = Instant::now();
        cx.update(|cx| crate::fence_colors::rescan_for_test(&e, cx));
        once.push(started.elapsed());
    }
    eprintln!("[측정, debug] {lines}줄 {} KB: 입력+그리기(앱 전체) {typing:?}, 쉼 뒤 펜스 색 다시 걸기 {once:?}, 꾸밈 {}개", body.len() / 1024, painted(cx).0.len());
}
