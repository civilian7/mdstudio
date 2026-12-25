//! 머리 없는 창 시험(TestAppContext): 그리기·누르기·키·체크·열 폭 끌기·정렬·고정 열·묶음, 그리고 측정(무시 시험).

use std::cell::{Cell as StdCell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use gpui::{App, Bounds, Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, TestAppContext, VisualTestContext, point, px};
use lumi_shell::list_keys as lk;

use crate::{Cell, CheckState, Column, ReportDelegate, ReportEvent, ReportLayout, ReportList, RowKey, RowKind};

/// 계산으로 행을 내는 델리게이트(데이터를 쥐지 않는다). `groups`면 10행마다 묶음 머리 행.
struct Synthetic {
    n: Rc<StdCell<usize>>,
    groups: bool,
    collapsed: Rc<StdCell<bool>>,
}

impl ReportDelegate for Synthetic {
    fn row_count(&self, _: &App) -> usize {
        self.n.get()
    }
    fn row_key(&self, row: usize, _: &App) -> RowKey {
        format!("r{row}").into()
    }
    fn cell(&self, row: usize, column: &Column, _: &App) -> Cell {
        match column.id.as_ref() {
            "name" => Cell::text(format!("항목 {row}")).highlight(0..3),
            "size" => Cell::text((row * 3).to_string()).muted(),
            _ => Cell::text(format!("긴 경로 /a/b/c/{row}/file.md")),
        }
    }
    fn has_groups(&self, _: &App) -> bool {
        self.groups
    }
    fn row_kind(&self, row: usize, _: &App) -> RowKind {
        if self.groups && row % 10 == 0 { RowKind::Group { collapsed: self.collapsed.get() } } else { RowKind::Item }
    }
    fn group_cell(&self, row: usize, _: &App) -> Cell {
        Cell::text(format!("묶음 {}", row / 10))
    }
    fn row_indent(&self, row: usize, _: &App) -> usize {
        usize::from(self.groups && row % 10 != 0)
    }
}

fn columns() -> Vec<Column> {
    vec![
        Column::new("name", "이름").fixed(120.0).frozen(true).sortable(true),
        Column::new("size", "크기").fixed(80.0).right().sortable(true),
        Column::new("path", "경로").fraction(1.0).min_width(200.0),
    ]
}

struct Fx {
    list: Entity<ReportList>,
    cx: VisualTestContext,
    n: Rc<StdCell<usize>>,
    events: Rc<RefCell<Vec<ReportEvent>>>,
}

fn setup(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        lumi_theme::install(cx, lumi_theme::Mode::Light).unwrap();
        let mut reg = lumi_shell::ActionRegistry::new();
        lk::register(&mut reg).unwrap();
        cx.bind_keys(reg.key_bindings());
        cx.set_global(reg);
        crate::register_catalogs(lumi_i18n::global()).unwrap();
    });
}

fn open(cx: &mut TestAppContext, n: usize, groups: bool, cols: Vec<Column>, f: impl FnOnce(ReportList) -> ReportList + 'static) -> Fx {
    setup(cx);
    let count = Rc::new(StdCell::new(n));
    let c2 = count.clone();
    let (list, vcx) = cx.add_window_view(move |_, cx| {
        f(ReportList::new("t", Synthetic { n: c2, groups, collapsed: Rc::new(StdCell::new(false)) }, cols, cx))
    });
    let events = Rc::new(RefCell::new(Vec::new()));
    let log = events.clone();
    let mut vcx = vcx.clone();
    vcx.update(|_, cx| cx.subscribe(&list, move |_, ev: &ReportEvent, _| log.borrow_mut().push(ev.clone())).detach());
    let mut fx = Fx { list, cx: vcx, n: count, events };
    fx.frame();
    fx.frame();
    fx
}

fn sel(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

impl Fx {
    fn frame(&mut self) {
        self.cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        self.cx.run_until_parked();
    }
    fn bounds(&mut self, s: String) -> Bounds<Pixels> {
        self.frame();
        let name = sel(s);
        self.cx.debug_bounds(name).unwrap_or_else(|| panic!("화면에 없음: {name}"))
    }
    fn click(&mut self, s: String, count: usize) {
        let at = self.bounds(s).center();
        self.cx.simulate_mouse_move(at, None, Modifiers::none());
        for n in 1..=count {
            self.cx.simulate_event(MouseDownEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::none(), click_count: n, first_mouse: false });
            self.cx.simulate_event(MouseUpEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::none(), click_count: n });
        }
        self.frame();
    }
    fn keys(&mut self, k: &str) {
        self.cx.simulate_keystrokes(k);
        self.frame();
    }
    fn read<R>(&mut self, f: impl FnOnce(&ReportList, &App) -> R) -> R {
        self.list.read_with(&self.cx, |l, cx| f(l, cx))
    }
    fn take_events(&mut self) -> Vec<ReportEvent> {
        std::mem::take(&mut self.events.borrow_mut())
    }
}

#[gpui::test]
fn click_keys_activate_and_copy(cx: &mut TestAppContext) {
    let mut f = open(cx, 50, false, columns(), |l| l);
    f.click("t-3".into(), 1);
    assert_eq!(f.read(|l, _| l.cursor()), Some(3));
    let ev = f.take_events();
    assert!(ev.contains(&ReportEvent::Clicked { row: 3, key: "r3".into() }), "{ev:?}");
    f.keys("down down");
    assert_eq!(f.read(|l, _| l.cursor()), Some(5));
    assert_eq!(f.read(|l, _| l.cursor_key().cloned()), Some("r5".into()));
    f.take_events();
    f.keys("enter");
    assert!(f.take_events().contains(&ReportEvent::Activated { row: 5, key: "r5".into(), alt: false }));
    f.click("t-7".into(), 2);
    assert!(f.take_events().contains(&ReportEvent::Activated { row: 7, key: "r7".into(), alt: false }), "두 번 누르기 = 실행");
    f.keys("end");
    assert_eq!(f.read(|l, _| l.cursor()), Some(49));
    f.keys("home");
    assert_eq!(f.read(|l, _| l.cursor()), Some(0));
    // Space(체크 상자 없음) = 미리 보기
    f.keys("space");
    assert!(f.take_events().contains(&ReportEvent::Preview { row: 0, key: "r0".into() }));
    // Ctrl+C = 보이는 열 글을 탭으로
    f.keys("ctrl-c");
    let text = f.cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
    assert_eq!(text, "항목 0\t0\t긴 경로 /a/b/c/0/file.md");
}

#[gpui::test]
fn checkboxes_space_header_and_prune(cx: &mut TestAppContext) {
    let mut f = open(cx, 5, false, columns(), |l| l.checkboxes(true).row_numbers(true).multi_select(true));
    assert_eq!(f.read(|l, _| l.check_state()), CheckState::Unchecked);
    f.click("t-check-1".into(), 1);
    assert!(f.read(|l, _| l.is_checked("r1")));
    assert_eq!(f.read(|l, _| l.check_state()), CheckState::Mixed);
    assert!(f.take_events().contains(&ReportEvent::ChecksChanged));
    // 머리글 = 모두 선택 → 다시 누르면 모두 해제
    f.click("t-check-all".into(), 1);
    assert_eq!(f.read(|l, _| l.check_state()), CheckState::Checked);
    assert_eq!(f.read(|l, _| l.checked().len()), 5);
    f.click("t-check-all".into(), 1);
    assert_eq!(f.read(|l, _| l.check_state()), CheckState::Unchecked);
    // Space = 고른 행 체크 토글(Shift 로 넓힌 범위 모두)
    f.click("t-2".into(), 1);
    f.keys("shift-down space");
    assert!(f.read(|l, _| l.is_checked("r2") && l.is_checked("r3")));
    f.keys("space");
    assert!(f.read(|l, _| l.checked().is_empty()), "모두 켜졌으면 끈다");
    // 행이 줄면 refresh 뒤 없어진 키를 걷는다
    f.click("t-check-4".into(), 1);
    f.n.set(3);
    f.list.update(&mut f.cx, |l, cx| l.refresh(cx));
    f.frame();
    assert!(f.read(|l, _| l.checked().is_empty()));
    // 행 번호 칸이 고정 영역에 있다
    let g = f.read(|l, _| l.geometry().clone());
    assert!(g.check_w > 0.0 && g.number_w > 0.0 && g.frozen_w > g.check_w + g.number_w);
}

#[gpui::test]
fn frozen_columns_stay_while_scrolling(cx: &mut TestAppContext) {
    let wide = vec![
        Column::new("name", "이름").fixed(120.0).frozen(true),
        Column::new("size", "크기").fixed(3000.0),
        Column::new("path", "경로").fixed(3000.0),
    ];
    let mut f = open(cx, 20, false, wide, |l| l.checkboxes(true));
    let frozen0 = f.bounds("t-cell-2-name".into());
    let scroll0 = f.bounds("t-cell-2-size".into());
    let max = f.read(|l, _| l.geometry().max_offset(l.geometry().total_w() - 1.0));
    assert!(max > 0.0);
    f.list.update(&mut f.cx, |l, cx| l.set_h_offset(100.0, cx));
    let frozen1 = f.bounds("t-cell-2-name".into());
    let scroll1 = f.bounds("t-cell-2-size".into());
    assert_eq!(frozen0.origin.x, frozen1.origin.x, "고정 열은 그대로");
    assert_eq!(scroll1.origin.x, scroll0.origin.x - px(100.0), "보통 열은 스크롤만큼");
    // 머리글도 같이 움직인다
    let head_frozen = f.bounds("t-head-name".into());
    assert_eq!(head_frozen.origin.x, frozen1.origin.x);
    // 범위를 넘으면 끝에서 멈춘다
    f.list.update(&mut f.cx, |l, cx| l.set_h_offset(1.0e9, cx));
    f.frame();
    let off = f.read(|l, _| l.h_offset());
    assert!(off > 100.0 && off < 6000.0, "{off}");
}

#[gpui::test]
fn resize_drag_sort_and_layout(cx: &mut TestAppContext) {
    let mut f = open(cx, 10, false, columns(), |l| l);
    let w0 = f.read(|l, _| l.column_width("size")).unwrap();
    let h = f.bounds("t-resize-size".into());
    let start = h.center();
    let end = point(start.x + px(50.0), start.y);
    f.cx.simulate_mouse_move(start, None, Modifiers::none());
    f.cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    f.cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::none());
    f.cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
    f.frame();
    let w1 = f.read(|l, _| l.column_width("size")).unwrap();
    assert_eq!(w1, w0 + px(50.0), "끈 만큼");
    assert!(f.take_events().iter().any(|e| matches!(e, ReportEvent::ColumnResized { column, .. } if column.as_ref() == "size")));
    // 머리글 누르기 = 정렬 요청(오름 → 내림)
    f.click("t-head-name".into(), 1);
    assert!(f.take_events().contains(&ReportEvent::SortRequested { column: "name".into(), ascending: true }));
    f.click("t-head-name".into(), 1);
    assert!(f.take_events().contains(&ReportEvent::SortRequested { column: "name".into(), ascending: false }));
    // 정렬 안 하는 열은 요청 없음
    f.click("t-head-path".into(), 1);
    assert!(!f.take_events().iter().any(|e| matches!(e, ReportEvent::SortRequested { .. })));
    // 배치 꺼내기 → 새 목록에 되돌리기
    let layout = f.read(|l, _| l.layout());
    let json = serde_json::to_string(&layout).unwrap();
    let back: ReportLayout = serde_json::from_str(&json).unwrap();
    f.list.update(&mut f.cx, |l, cx| {
        l.set_column_width("size", None, cx);
        l.set_sort(None, cx);
    });
    f.frame();
    assert_eq!(f.read(|l, _| l.column_width("size")), Some(w0));
    f.list.update(&mut f.cx, |l, cx| l.apply_layout(&back, cx));
    f.frame();
    assert_eq!(f.read(|l, _| l.column_width("size")), Some(w1));
    assert_eq!(f.read(|l, _| l.sort().cloned()), Some(("name".into(), false)));
    // 열 숨기기
    f.list.update(&mut f.cx, |l, cx| l.set_column_visible("size", false, cx));
    f.frame();
    assert!(f.cx.debug_bounds("t-head-size").is_none());
}

#[gpui::test]
fn group_rows_toggle_and_left_key(cx: &mut TestAppContext) {
    let mut f = open(cx, 25, true, columns(), |l| l.header(false).checkboxes(true));
    assert!(f.cx.debug_bounds("t-check-0").is_none(), "묶음 머리 행엔 체크 상자 없음");
    f.click("t-fold-10".into(), 1);
    assert!(f.take_events().contains(&ReportEvent::GroupToggled { row: 10, key: "r10".into() }));
    f.click("t-13".into(), 1);
    f.take_events();
    f.keys("left");
    assert_eq!(f.read(|l, _| l.cursor()), Some(10), "묶음 안 ← = 머리로");
    f.keys("left");
    assert!(f.take_events().contains(&ReportEvent::GroupToggled { row: 10, key: "r10".into() }), "펼친 머리에서 ← = 접기 요청");
    // 모두 선택은 보통 행만(25행 중 머리 3)
    f.list.update(&mut f.cx, |l, cx| l.check_all(true, cx));
    f.frame();
    assert_eq!(f.read(|l, _| l.checked().len()), 22);
    assert_eq!(f.read(|l, _| l.check_state()), CheckState::Checked);
    // 들여쓰기: 묶음 안 첫 칸이 오른쪽으로
    assert!(f.bounds("t-cell-11-name".into()).size.width > px(0.0));
}

#[gpui::test]
fn data_change_keeps_selection_by_key(cx: &mut TestAppContext) {
    let mut f = open(cx, 30, false, columns(), |l| l);
    f.click("t-4".into(), 1);
    // 프로그램이 고른다(사건 없음, 키는 다음 그리기에)
    f.take_events();
    f.list.update(&mut f.cx, |l, cx| l.select_index(Some(20), cx));
    f.frame();
    assert!(f.take_events().is_empty());
    assert_eq!(f.read(|l, _| l.cursor_key().cloned()), Some("r20".into()));
    // 행이 줄어 커서 자리가 사라지면 고르기를 푼다(키 r20 없음)
    f.n.set(10);
    f.frame();
    assert_eq!(f.read(|l, _| l.cursor()), None);
}

/// 측정: 행 수(1만·10만·100만)와 상관없이 한 화면 그리기가 같은가. 디버그 빌드 수치라 비교용이다.
/// `cargo test -p lumi-report-list measure -- --ignored --nocapture`
#[gpui::test]
#[ignore = "측정"]
fn measure_frame_cost_by_row_count(cx: &mut TestAppContext) {
    setup(cx);
    for n in [10_000usize, 100_000, 1_000_000] {
        let count = Rc::new(StdCell::new(n));
        let c2 = count.clone();
        let (list, vcx) = cx.add_window_view(move |_, cx| {
            ReportList::new("m", Synthetic { n: c2, groups: false, collapsed: Rc::new(StdCell::new(false)) }, columns(), cx).checkboxes(true).row_numbers(true)
        });
        let mut vcx = vcx.clone();
        let mut draw = |vcx: &mut VisualTestContext| {
            vcx.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
        };
        draw(&mut vcx);
        draw(&mut vcx);
        let t = Instant::now();
        for _ in 0..20 {
            draw(&mut vcx);
        }
        let still = t.elapsed() / 20;
        let t = Instant::now();
        for k in 0..20 {
            list.update(&mut vcx, |l, cx| l.select_index(Some(n / 20 * k), cx));
            draw(&mut vcx);
        }
        let jump = t.elapsed() / 20;
        println!("{n:>9}행: 한 화면 그리기 {still:?} · 먼 행으로 건너뛰며 그리기 {jump:?}");
    }
}
