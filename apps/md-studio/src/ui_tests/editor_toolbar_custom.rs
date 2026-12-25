//! 편집기 도구 모음 사용자 지정(2026-11-07): 편집 명령의 집은 문서 바로 위 편집기 도구 모음이다. 줄 오른쪽 누르기 = 사용자
//! 지정 창(2026-11-15: 항목 하나짜리 메뉴 대신 바로 연다), 단추 숨김·추가·순서는 `[editor_toolbar]`에 기본과의 차이만,
//! 밴드 켜기/끄기(보기 > 도구 모음 ▸)는 그대로 공존. 활동 바는 패널 전환 + 앱 수준 명령만(`bands::ACTIVITY_MENUS`).

use super::*;
use gpui::{Bounds, Modifiers, MouseButton, Pixels, VisualTestContext, point, px};

fn bounds(cx: &mut TestAppContext, h: &Harness, sel: &str) -> Option<Bounds<Pixels>> {
    frame(cx, h);
    frame(cx, h);
    VisualTestContext::from_window(h.window, cx).debug_bounds(Box::leak(sel.to_string().into_boxed_str()))
}

fn has(cx: &mut TestAppContext, h: &Harness, sel: &str) -> bool {
    bounds(cx, h, sel).is_some()
}

fn click(cx: &mut TestAppContext, h: &Harness, sel: &str) {
    let at = bounds(cx, h, sel).unwrap_or_else(|| panic!("화면에 없음: {sel}")).center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    frame(cx, h);
}

/// 편집기 도구 모음 줄의 오른쪽 끝 빈 곳을 오른쪽 누른다.
fn right_click_bar(cx: &mut TestAppContext, h: &Harness) {
    let bar = bounds(cx, h, "md-etb").expect("편집기 도구 모음");
    let at = point(bar.right() - px(6.), bar.center().y);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    frame(cx, h);
}

fn x_of(cx: &mut TestAppContext, h: &Harness, id: &str) -> f32 {
    bounds(cx, h, &format!("md-etb-{id}")).unwrap_or_else(|| panic!("편집기 도구 모음에 없음: {id}")).origin.x.as_f32()
}

fn etb_prefs(cx: &mut TestAppContext) -> lumi_shell::toolbar_custom::ToolbarPrefs {
    cx.read(|cx| lumi_shell::shell_prefs(cx).editor_toolbar.clone())
}

fn checked(cx: &mut TestAppContext, id: &str) -> bool {
    let id = id.to_string();
    cx.read(move |cx| lumi_shell::ActionRegistry::global(cx).get(&id).is_some_and(|s| s.is_checked(cx)))
}

/// 줄 오른쪽 누르기 → 메뉴 없이 사용자 지정 창이 바로 열린다(2026-11-15 사용자: 항목 하나짜리 메뉴 금지 — 버튼 체크·더 추가 ▸·
/// 기본값으로는 2026-11-13 에 빠졌고 그 일은 별도 창에서 한다). 버튼 숨기기는 설정 `[editor_toolbar] hidden` 에 그 ID 만 남고 줄에서 바로 빠진다. 기본값으로 되돌리면 돌아온다.
#[gpui::test]
fn right_click_opens_the_customize_window_without_a_menu(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 제목
", 0..0);
    assert!(has(cx, &h, "md-etb-format.bold"));
    assert!(!cx.read(crate::editor_toolbar_window::is_open));
    right_click_bar(cx, &h);
    wait_until(cx, "오른쪽 누르기로 연 편집기 도구 모음 창", |cx| cx.read(crate::editor_toolbar_window::is_open));
    for gone in ["lumi-tb-menu-format.bold", "lumi-tb-menu-check-format.bold", "lumi-tb-menu-edit.find"] {
        assert!(!has(cx, &h, gone), "우클릭 메뉴가 뜨지 않는다: {gone}");
    }
    assert!(!dialog_open(cx, &h), "주 창 안의 대화상자가 아니다");
    cx.update(crate::editor_toolbar_window::close);
    settle(cx, &h);
    assert!(!cx.read(crate::editor_toolbar_window::is_open));
    cx.update(|cx| {
        lumi_shell::prefs::update_shell_prefs(cx, |p| p.editor_toolbar.hidden = vec!["format.bold".into()]);
        cx.refresh_windows();
    });
    settle(cx, &h);
    assert!(!has(cx, &h, "md-etb-format.bold"), "숨긴 단추는 줄에서 빠진다");
    assert!(has(cx, &h, "md-etb-format.italic"), "같은 밴드 다른 단추는 그대로");
    let p = etb_prefs(cx);
    assert_eq!(p.hidden, ["format.bold"]);
    assert!(p.added.is_empty() && p.order.is_empty() && p.groups.is_empty(), "차이만: {p:?}");
    assert!(cx.read(|cx| lumi_shell::shell_prefs(cx).toolbar.hidden.is_empty()), "주 도구 모음 설정은 그대로");
    cx.update(lumi_shell::toolbar_custom::reset_editor);
    assert!(has(cx, &h, "md-etb-format.bold"), "기본값으로 되돌리기");
    assert!(etb_prefs(cx).is_default());
}

/// 메뉴 명령 올리기(올린 명령은 밴드 뒤·매크로 묶음 앞)와 묶음 안 순서. 밴드 켜기/끄기와 공존: 밴드를 끄면 숨김·순서 값은 남고,
/// 다시 켜면 그대로 돌아온다. 설정 파일에는 `[editor_toolbar]` 절로 차이만 쓴다.
#[gpui::test]
fn added_and_ordered_buttons_coexist_with_band_toggles(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 제목\n", 0..0);
    assert!(!has(cx, &h, "md-etb-edit.undo"), "실행 취소는 기본 구성이 아니다");
    cx.update(|cx| {
        lumi_shell::prefs::update_shell_prefs(cx, |p| {
            p.editor_toolbar.added = vec!["edit.undo".into(), "gone.command".into()];
            p.editor_toolbar.order.insert("format.italic".into(), 1);
        });
        cx.refresh_windows();
    });
    assert!(x_of(cx, &h, "format.italic") < x_of(cx, &h, "format.bold"), "묶음 안 순서");
    let undo = x_of(cx, &h, "edit.undo");
    assert!(undo > x_of(cx, &h, "format.task"), "올린 명령은 밴드 뒤");
    // 밴드 끄기 → 단추째 빠지고 값은 남는다
    run_command(cx, &h, "view.band_format");
    assert!(!checked(cx, "view.band_format"));
    assert!(!has(cx, &h, "md-etb-format.italic") && !has(cx, &h, "md-etb-format.bold"));
    assert!(has(cx, &h, "md-etb-edit.undo"), "올린 명령 묶음은 밴드와 무관");
    assert_eq!(etb_prefs(cx).order.get("format.italic"), Some(&1));
    run_command(cx, &h, "view.band_format");
    assert!(x_of(cx, &h, "format.italic") < x_of(cx, &h, "format.bold"));
    // 설정 파일 꼴: editor_toolbar 칸, 모르는 ID 보존. 기본이면 절이 없다
    let text = cx.read(|cx| toml_edit::ser::to_string(lumi_shell::shell_prefs(cx)).unwrap());
    assert!(text.contains("editor_toolbar"), "{text}");
    assert!(text.contains("gone.command"), "모르는 ID 는 지우지 않는다: {text}");
    let blank = toml_edit::ser::to_string(&lumi_shell::ShellPrefs::default()).unwrap();
    assert!(!blank.contains("editor_toolbar"), "{blank}");
    // 깨진 값은 그 값만 기본으로
    let read: lumi_shell::ShellPrefs = toml_edit::de::from_str("[editor_toolbar]\nhidden = 3\nadded = [\"edit.undo\", 5]\n").unwrap();
    assert!(read.editor_toolbar.hidden.is_empty());
    assert_eq!(read.editor_toolbar.added, ["edit.undo"]);
}

/// 명령 `editor_toolbar.customize`(보기 메뉴) = MDStudio 의 **별도 창**(편집기 도구 모음만, 2026-11-13 사용자: 주 창 안의 대화상자는
/// 고치는 대상인 도구 모음을 가린다). 주 창에는 대화상자가 뜨지 않는다. 다시 부르면 같은 창이다. 체크·순서·[기본값으로]의 동작은
/// 공용 부품 시험(`lumi_shell::toolbar_custom::tests`)이 본다.
#[gpui::test]
fn customize_command_opens_the_buttons_dialog(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 제목
", 0..0);
    run_command(cx, &h, crate::bands::CUSTOMIZE_EDITOR_TOOLBAR);
    wait_until(cx, "편집기 도구 모음 창", |cx| cx.read(crate::editor_toolbar_window::is_open));
    assert!(!dialog_open(cx, &h), "주 창 안의 대화상자가 아니다");
    run_command(cx, &h, crate::bands::CUSTOMIZE_EDITOR_TOOLBAR);
    settle(cx, &h);
    assert!(cx.read(crate::editor_toolbar_window::is_open), "다시 불러도 같은 창");
    // 체크를 바꿔도 [확인]을 누르기 전에는 도구 모음이 그대로다(2026-11-13 사용자)
    assert!(!cx.update(|cx| crate::editor_toolbar_window::toggle_for_test("format.bold", false, cx)), "창 안에서는 체크가 꺼진다");
    settle(cx, &h);
    assert!(etb_prefs(cx).is_default() && has(cx, &h, "md-etb-format.bold"), "[확인] 전에는 그대로");
    // 한 번 더 뒤집어(다시 켬) 다른 버튼을 끄고 [확인] → 그때 반영된다
    assert!(cx.update(|cx| crate::editor_toolbar_window::toggle_for_test("format.bold", false, cx)));
    assert!(!cx.update(|cx| crate::editor_toolbar_window::toggle_for_test("format.italic", true, cx)));
    settle(cx, &h);
    assert_eq!(etb_prefs(cx).hidden, ["format.italic"], "[확인] 뒤에 반영");
    assert!(!has(cx, &h, "md-etb-format.italic") && has(cx, &h, "md-etb-format.bold"));
    // order: move a row down one step (Ctrl+Down) - nothing changes until OK
    let (moved, list) = cx.update(|cx| crate::editor_toolbar_window::move_for_test("format.bold", 1, false, cx));
    let pos = |l: &[String], id: &str| l.iter().position(|x| x == id).unwrap();
    assert!(moved && pos(&list, "format.bold") > pos(&list, "format.italic"), "{list:?}");
    assert!(etb_prefs(cx).order.is_empty(), "not applied before OK");
    // dragging across groups is refused, inside the group it moves; OK applies the order
    let other = list.last().unwrap().clone();
    assert!(!cx.update(|cx| crate::editor_toolbar_window::drag_for_test("format.bold", &other, cx)));
    assert!(cx.update(|cx| crate::editor_toolbar_window::drag_for_test("format.bold", "format.italic", cx)));
    let (moved, _) = cx.update(|cx| crate::editor_toolbar_window::move_for_test("format.bold", 1, true, cx));
    settle(cx, &h);
    assert!(moved);
    let order = etb_prefs(cx).order;
    assert!(order["format.bold"] > order["format.italic"], "{order:?}");
    cx.update(lumi_shell::toolbar_custom::reset_editor);
    cx.update(crate::editor_toolbar_window::close);
    settle(cx, &h);
    assert!(!cx.read(crate::editor_toolbar_window::is_open));
    // 별도 창을 닫은 뒤 주 창으로 돌아온다
    cx.update_window(h.window, |_, window, _| window.activate_window()).unwrap();
    settle(cx, &h);
    // 활동 바 사용자 지정 명령 = 공용 「도구 모음·버튼」 대화상자의 활동 바 탭(공용 화면은 그대로)
    run_command(cx, &h, "view.activity_bar_customize");
    wait_until(cx, "활동 바 대화상자", |cx| dialog_open(cx, &h));
    assert!(has(cx, &h, "lumi-ab-editor-list") && !has(cx, &h, "lumi-etb-editor-list"));
    close_dialog(cx, &h);
}

/// 활동 바 `더 추가` 후보 = 앱 수준 메뉴(파일·보기·창·도구·도움말) 명령만. 편집·서식·삽입·이동·AI 명령은 후보가 아니고, 예전에
/// 설정에 올려 둔 편집 명령은 활동 바에 보이지 않지만 값은 남는다. 기본 빠른 동작(그림·표 삽입)은 그대로.
#[gpui::test]
fn activity_bar_candidates_exclude_editing_commands(cx: &mut TestAppContext) {
    let _h = start_with(cx, |p| {
        let s = lumi_shell::HasShellPrefs::shell_mut(p);
        s.activity.added = vec!["format.bold".into()];
    });
    let cands: Vec<(String, Option<String>)> = cx.read(|cx| {
        lumi_shell::activity_bar::activity_candidates(cx).into_iter().map(|c| (c.id.to_string(), c.menu)).collect()
    });
    assert!(!cands.is_empty());
    for (id, menu) in &cands {
        let is_default = cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get(id).is_some_and(|s| s.activity_placement().is_some()));
        assert!(is_default || crate::bands::activity_allowed(id, menu.as_deref()), "활동 바 후보에 앱 수준 밖 명령: {id} ({menu:?})");
    }
    for id in ["format.bold", "edit.undo", "edit.find", "go.line"] {
        assert!(!cands.iter().any(|(c, _)| c == id), "편집 명령 {id}");
    }
    let quick: Vec<String> = cx.read(|cx| lumi_shell::activity_bar::quick_items(cx).iter().map(|s| s.to_string()).collect());
    assert_eq!(quick, ["file.new", "file.open", "file.save", "file.save_as", "file.export"], "기본 그대로, 규칙 밖 값은 안 보임");
    assert_eq!(cx.read(|cx| lumi_shell::shell_prefs(cx).activity.added.clone()), ["format.bold"], "설정 값은 남는다");
}

/// 미리보기만 보기: 편집 단추는 빠지고 미리보기에서 쓸 수 있는 기능(복사·모두 선택·찾기·확대·축소·인쇄·내보내기)이 줄에 선다.
/// 단추를 누르면 그 명령이 실행된다(확대).
#[gpui::test]
fn preview_only_toolbar_offers_preview_features(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 제목\n\n본문\n", 0..0);
    run_command(cx, &h, "view.mode_preview");
    settle(cx, &h);
    assert!(!has(cx, &h, "md-etb-format.bold"), "편집 단추는 뺀다");
    assert!(has(cx, &h, "md-pfind-input"), "찾기 칸");
    for id in crate::editor_toolbar::PREVIEW_GROUPS.iter().flat_map(|g| g.iter()) {
        assert!(has(cx, &h, &format!("md-etb-{id}")), "미리보기 도구 모음에 없음: {id}");
    }
    // 편집기로 돌아오면 미리보기 묶음은 사라진다
    run_command(cx, &h, "view.mode_editor");
    settle(cx, &h);
    assert!(!has(cx, &h, "md-etb-file.export") && has(cx, &h, "md-etb-format.bold"));
}

/// 미리보기만 보기에서 찾기: 편집기가 아니라 미리보기 위에 찾기 줄이 뜨고, 찾는 말이 강조·세어지고, 다음/이전이 돈다. 편집기 찾기 패널은 열리지 않는다.
#[gpui::test]
fn preview_only_find_opens_in_the_preview(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 제목\n\n사과 바나나 사과\n\n포도 사과\n", 0..0);
    run_command(cx, &h, "view.mode_preview");
    settle(cx, &h);
    let t = active_tab(cx);
    let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
    wait_until(cx, "미리보기 글", |cx| cx.read(|cx| preview.read(cx).rendered_for_test(cx).contains("포도")));
    assert!(has(cx, &h, "md-pfind-input"), "도구 모음에 찾기 칸이 고정돼 있다");
    run_command(cx, &h, "edit.find");
    settle(cx, &h);
    cx.update_window(h.window, |_, window, cx| preview.update(cx, |p, cx| p.find_set_query_for_test("사과", window, cx))).unwrap();
    assert_eq!(cx.read(|cx| preview.read(cx).find_summary()), Some((3, 0)), "사과 3곳, 첫째");
    run_command(cx, &h, "edit.find_next");
    assert_eq!(cx.read(|cx| preview.read(cx).find_summary()), Some((3, 1)));
    run_command(cx, &h, "edit.find_previous");
    run_command(cx, &h, "edit.find_previous");
    assert_eq!(cx.read(|cx| preview.read(cx).find_summary()), Some((3, 2)), "처음에서 이전은 끝으로 돈다");
    // 도구 모음의 다음·이전 단추
    click(cx, &h, "md-pfind-next");
    assert_eq!(cx.read(|cx| preview.read(cx).find_summary()), Some((3, 0)), "다음 단추: 끝에서 처음으로 돈다");
    // 지우면 강조·개수가 없어진다(칸은 그대로)
    cx.update_window(h.window, |_, window, cx| preview.update(cx, |p, cx| p.find_set_query_for_test("", window, cx))).unwrap();
    assert_eq!(cx.read(|cx| preview.read(cx).find_summary()), Some((0, 0)));
    assert!(has(cx, &h, "md-pfind-input"));
}

/// 상태 표시줄 오른쪽: MCP 켜짐/꺼짐 칸은 꺼져 있어도 남고, 확대 (-)슬라이더(+) | 100% 가 Ctrl+-/+ 와 같은 설정을 바꾼다.
#[gpui::test]
fn status_bar_shows_mcp_state_and_zoom_control(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 제목\n", 0..0);
    assert!(has(cx, &h, "md-status-mcp"), "MCP 칸은 꺼져 있어도 보인다");
    for sel in ["md-status-zoom-out", "md-status-zoom-slider", "md-status-zoom-in", "md-status-zoom-pct"] {
        assert!(has(cx, &h, sel), "확대 조절에 없음: {sel}");
    }
    let pct = |cx: &mut TestAppContext| cx.read(|cx| lumi_shell::zoom_state(cx).0);
    let base = pct(cx);
    assert_eq!(base, 100);
    // 단추 한 번 = 10%, 범위는 VS Code(23~516%)
    assert_eq!(cx.read(|cx| lumi_shell::zoom_state(cx).1), (23, 516));
    click(cx, &h, "md-status-zoom-in");
    assert_eq!(pct(cx), 110, "+ 단추");
    click(cx, &h, "md-status-zoom-out");
    click(cx, &h, "md-status-zoom-out");
    assert_eq!(pct(cx), 90, "- 단추");
    click(cx, &h, "md-status-zoom-pct");
    assert_eq!(pct(cx), 100, "퍼센트 글을 누르면 100% 로");
}

/// 넘침은 **스스로** 다시 그려 자리 잡는다(재는 때가 그리는 도중이라 `Window::refresh` 는 무시된다 — 단추가 잘린 채 남았다).
/// 여러 폭에서 저절로 그린 결과 = 강제로 더 그린 결과.
#[gpui::test]
fn editor_toolbar_overflow_settles_without_an_extra_redraw(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 제목
", 0..0);
    frame(cx, &h);
    let state = |cx: &mut TestAppContext| {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        let chevron = vcx.debug_bounds("md-etb-overflow");
        let shown: Vec<bool> = crate::bands::BANDS
            .iter()
            .filter(|b| b.editor)
            .flat_map(|b| b.items.iter())
            .map(|(id, _)| vcx.debug_bounds(Box::leak(format!("md-etb-{id}").into_boxed_str())).is_some())
            .collect();
        (chevron, shown)
    };
    let mut bad = Vec::new();
    for w in (440..=1100).rev().step_by(13).chain((440..=1100).step_by(17)) {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        vcx.simulate_resize(gpui::size(px(w as f32), px(700.)));
        vcx.run_until_parked();
        let natural = state(cx);
        frame(cx, &h);
        frame(cx, &h);
        if state(cx) != natural {
            bad.push(w);
        }
    }
    assert!(bad.is_empty(), "한 번 더 그려야 자리 잡는 폭: {bad:?}");
}

/// 좁은 창: 편집기 도구 모음의 넘친 단추는 감추고 `»` 넘침 단추로 모은다(보기 형태 묶음은 늘 보인다). 넓히면 돌아온다.
#[gpui::test]
fn narrow_window_gives_the_editor_toolbar_an_overflow_button(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 제목\n", 0..0);
    assert!(!has(cx, &h, "md-etb-overflow"), "넓을 때는 넘침 단추가 없다");
    VisualTestContext::from_window(h.window, cx).simulate_resize(gpui::size(px(520.), px(700.)));
    frame(cx, &h);
    frame(cx, &h);
    assert!(has(cx, &h, "md-etb-overflow"), "좁으면 넘침 단추");
    let chevron = bounds(cx, &h, "md-etb-overflow").unwrap();
    let bar = bounds(cx, &h, "md-etb").unwrap();
    assert!(chevron.right() <= bar.right() + px(0.5), "넘침 단추가 잘리지 않는다");
    assert!(has(cx, &h, "md-etb-view.mode_editor"), "보기 형태 묶음은 그대로");
    VisualTestContext::from_window(h.window, cx).simulate_resize(gpui::size(px(1600.), px(900.)));
    frame(cx, &h);
    frame(cx, &h);
    assert!(!has(cx, &h, "md-etb-overflow"), "넓히면 사라진다");
}

/// 활동 바 순서: 빠른 동작(새 문서·열기·저장)이 맨 위, 도구 창 단추(탐색기 …)가 그 아래, 관리(설정 …)는 맨 아래.
#[gpui::test]
fn activity_bar_puts_quick_actions_first(cx: &mut TestAppContext) {
    let h = start(cx);
    let y = |cx: &mut TestAppContext, sel: &str| bounds(cx, &h, sel).unwrap_or_else(|| panic!("활동 바에 없음: {sel}")).origin.y.as_f32();
    let (new, open, save) = (y(cx, "lumi-activity-file.new"), y(cx, "lumi-activity-file.open"), y(cx, "lumi-activity-file.save"));
    let explorer = y(cx, "lumi-shell-strip-explorer");
    assert!(new < open && open < save, "새 문서 → 열기 → 저장");
    assert!(save < explorer, "빠른 동작이 도구 창 단추보다 위: 저장 {save} / 탐색기 {explorer}");
}

/// 확대·축소(슬라이더·Ctrl+=/-)는 편집기(문서) 글꼴에만 적용된다: UI 글꼴은 그대로, 편집기 글꼴은 따라 커진다. 100%로 돌리면 원래대로.
#[gpui::test]
fn zoom_changes_only_the_editor_font(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 제목\n", 0..0);
    let sizes = |cx: &mut TestAppContext| cx.read(|cx| lumi_shell::shell_prefs(cx).appearance.font_sizes());
    let (ui0, ed0) = sizes(cx);
    click(cx, &h, "md-status-zoom-in");
    click(cx, &h, "md-status-zoom-in");
    let (ui1, ed1) = sizes(cx);
    assert_eq!(ui1, ui0, "UI 글꼴은 그대로");
    assert!(ed1 > ed0, "편집기 글꼴은 커진다: {ed0} → {ed1}");
    assert!(cx.read(|cx| lumi_shell::editor_zoom_ratio(cx)) > 1.0);
    click(cx, &h, "md-status-zoom-pct");
    let (ui2, ed2) = sizes(cx);
    assert_eq!((ui2, ed2), (ui0, ed0), "100% 로 되돌린다");
}

/// 박스 표 맞추기: 글꼴에 없거나 칸 폭이 안 맞는 기호(🚫)는 같은 뜻의 칸 폭 맞는 글자로 바꾸고 테두리를 맞춘다. 실행 취소로 되돌린다.
/// 끄는 설정(`[editing] box_keep_symbols`)이면 기호는 그대로 둔다.
#[gpui::test]
fn align_box_table_replaces_off_grid_symbols(cx: &mut TestAppContext) {
    let h = start(cx);
    let doc = "```boxtable\n┌────────┐\n│ 한글 🚫 │\n│ abc │\n└────────┘\n```\n";
    set_text(cx, &h, doc, 0..0);
    // 캐럿을 코드 블록 안(박스 줄)으로
    set_text(cx, &h, doc, 20..20);
    run_command(cx, &h, "table.align_box");
    settle(cx, &h);
    let after = text(cx);
    assert!(!after.contains('🚫'), "기호가 바뀐다: {after:?}");
    assert!(after.contains("(x)"), "대체 글자: {after:?}");
    // 오른쪽 테두리가 같은 표시 폭
    let widths: Vec<usize> = after.lines().filter(|l| l.starts_with(['┌', '│', '└'])).map(md_studio_insert::width::display_width).collect();
    assert!(widths.windows(2).all(|w| w[0] == w[1]), "{widths:?}\n{after}");
    // 끄면 그대로
    set_text(cx, &h, doc, 20..20);
    cx.update(|cx| lumi_shell::update_app_prefs::<crate::Prefs>(cx, |p| p.editing.box_keep_symbols = true));
    run_command(cx, &h, "table.align_box");
    settle(cx, &h);
    assert!(text(cx).contains('🚫'), "끄면 그대로: {:?}", text(cx));
    cx.update(|cx| lumi_shell::update_app_prefs::<crate::Prefs>(cx, |p| p.editing.box_keep_symbols = false));
}