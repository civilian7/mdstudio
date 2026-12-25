//! 위쪽 도구 모음(2026-11-06): **기본 숨김** — `보기 > 도구 창 > 주 도구 모음`(`view.toggle_toolbar`)으로 켜면 왼쪽
//! `[새 문서][열기][저장] | [실행 취소][다시 실행]`, 오른쪽 끝 `[보기 형태 세그먼트][AI]`. 인쇄·확대·축소·설정·탐색기/개요 켜기는
//! 기본에서 빠지되 다시 올리면 아이콘 단추로 선다. 보기 형태 세그먼트는 문서 탭 줄 오른쪽 끝에도 늘 있고(`DocTabBar::trailing`),
//! 새 문서·열기·저장은 활동 바 빠른 동작에 있다.

use super::*;
use gpui::{Bounds, Modifiers, MouseButton, Pixels, VisualTestContext};

fn bounds(cx: &mut TestAppContext, h: &Harness, sel: &str) -> Option<Bounds<Pixels>> {
    frame(cx, h);
    frame(cx, h);
    VisualTestContext::from_window(h.window, cx).debug_bounds(Box::leak(sel.to_string().into_boxed_str()))
}

fn click(cx: &mut TestAppContext, h: &Harness, sel: &str) {
    let at = bounds(cx, h, sel).unwrap_or_else(|| panic!("화면에 없음: {sel}")).center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    frame(cx, h);
}

const OFF: &[&str] = &["view.zoom_in", "view.zoom_out", "app.settings", "view.toggle_explorer", "view.toggle_outline"];
/// 문서 탭 줄 끝 세그먼트(`bands::view_mode_segments`).
const TAB_SEG: &str = "md-tabs-view-mode";

/// 위쪽 주 도구 모음은 쓰지 않는다(2026-11-07): 켜는 메뉴도 없고, 옛 설정(`[layout] toolbar = true`)이 남아 있어도 보이지 않는다.
#[gpui::test]
fn main_toolbar_is_unavailable(cx: &mut TestAppContext) {
    let h = start_with(cx, |p| {
        let s = lumi_shell::HasShellPrefs::shell_mut(p);
        s.layout.toolbar = Some(true);
    });
    assert!(bounds(cx, &h, "lumi-shell-toolbar").is_none(), "저장된 보임 값이 있어도 보이지 않는다");
    assert!(!cx.read(lumi_shell::toolbar_shown));
    let has_item = cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get("view.toggle_toolbar").is_some_and(|s| s.menu_placements().next().is_some()));
    assert!(!has_item, "보기 메뉴에 주 도구 모음 항목이 없다");
    // 죽은 명령은 명령 팔레트·MCP 에도 없다(2026-11-15, docs/94 4.1절 8): 주 도구 모음 셋 + 주 도구 모음 밴드 넷
    let mut dead: Vec<String> = crate::menu_layout::DEAD_TOOLBAR_COMMANDS.iter().map(|s| s.to_string()).collect();
    dead.extend(crate::bands::BANDS.iter().filter(|b| !b.editor).map(|b| crate::bands::band_command(b.name)));
    assert_eq!(dead.len(), 7, "{dead:?}");
    for id in &dead {
        let in_palette = cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get(id).is_some_and(|s| s.in_palette()));
        assert!(!in_palette, "{id}: 명령 팔레트에 남아 있다");
        assert!(!crate::ext::mcp_tools_app::mcp_command_allowed(id), "{id}: MCP 허용 목록에 남아 있다");
    }
    // 단축키 설정 창 목록에도 없다(2026-11-15 사용자 「단축키 설정창도 감춤」), 편집기 도구 모음 밴드는 있다
    let rows: Vec<String> = cx.read(|cx| crate::manage::keymap_ui::build_rows(cx).into_iter().map(|r| r.id.to_string()).collect());
    for id in &dead {
        assert!(!rows.contains(id), "{id}: 단축키 설정 창에 남아 있다");
    }
    assert!(rows.iter().any(|r| r == "view.band_format"));
    // 편집기 도구 모음 밴드는 그대로 팔레트·MCP 에 있다
    assert!(cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get("view.band_format").is_some_and(|s| s.in_palette())));
    assert!(crate::ext::mcp_tools_app::mcp_command_allowed("view.band_format"));
}

/// 문서 탭 줄 오른쪽 끝에는 보기 형태 세그먼트가 없다(2026-11-07 제거: 보기 메뉴·F9로만 바꾼다).
#[gpui::test]
fn tab_strip_has_no_view_mode_segments(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 제목
", 0..0);
    assert!(bounds(cx, &h, "md-tabs").is_some());
    assert!(bounds(cx, &h, TAB_SEG).is_none(), "탭 줄 끝 세그먼트는 없다");
    run_command(cx, &h, "view.preview");
    assert!(bounds(cx, &h, TAB_SEG).is_none());
}

/// 활동 바 빠른 동작 기본 = 새 문서·열기·저장·다른 이름으로 저장·내보내기(실행 취소·다시 실행은 없다), AI 채팅은 패널 단추 하나뿐.
#[gpui::test]
fn activity_bar_quick_actions_have_file_commands(cx: &mut TestAppContext) {
    let h = start(cx);
    let quick: Vec<String> = cx.read(|cx| lumi_shell::activity_bar::quick_items(cx).iter().map(|s| s.to_string()).collect());
    assert_eq!(quick, ["file.new", "file.open", "file.save", "file.save_as", "file.export"]);
    let ys: Vec<f32> = ["file.new", "file.open", "file.save", "file.save_as", "file.export"]
        .iter()
        .map(|id| bounds(cx, &h, &format!("lumi-activity-{id}")).unwrap_or_else(|| panic!("활동 바 {id}")).origin.y.as_f32())
        .collect();
    assert!(ys.windows(2).all(|w| w[0] < w[1]), "차례: {ys:?}");
    assert!(bounds(cx, &h, "lumi-activity-view.toggle_ai_chat").is_none(), "AI 채팅은 패널 단추 하나뿐");
    // 빠른 동작은 파일 묶음 하나뿐이다(그림·표·플러그인 단추는 뺐다 — 묶음 키 `quick`)
    assert!(bounds(cx, &h, "lumi-shell-activity-quick").is_some(), "빠른 동작 묶음");
    assert!(bounds(cx, &h, "lumi-shell-activity-quick-1").is_none(), "둘째 묶음은 없다");
    let before = cx.read(|cx| crate::area::docs_state(cx).count);
    click(cx, &h, "lumi-activity-file.new");
    assert_eq!(cx.read(|cx| crate::area::docs_state(cx).count), before + 1, "새 문서");
}

