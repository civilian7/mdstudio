//! 도구 모음 사용자 지정 시험: 배치 계산·메뉴 줄·설정 읽기(단위) + 머리 없는 창 UI(실제 오른쪽 누르기·메뉴 누르기).

use std::collections::BTreeSet;

use gpui::{AnyWindowHandle, Bounds, Modifiers, MouseButton, Pixels, TestAppContext, VisualTestContext, px, size};
use gpui_kit::{AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div};
use serde::{Deserialize, Serialize};

use super::*;
use crate::prefs::{HasShellPrefs, ShellPrefs};
use crate::{ActionRegistry, ActionSpec, ShellConfig, WorkbenchParts};

fn s(x: &str) -> SharedString {
    SharedString::from(x.to_string())
}

fn pieces(spec: &[(&str, u32, &str)]) -> Vec<(SharedString, u32, Piece<&'static str>)> {
    spec.iter()
        .map(|(g, o, id)| {
            let p = if let Some(w) = id.strip_prefix("widget:") {
                Piece::Widget(Box::leak(w.to_string().into_boxed_str()) as &'static str)
            } else {
                Piece::Action(s(id))
            };
            (s(g), *o, p)
        })
        .collect()
}

/// 칸 목록을 글로: 단추 ID, 위젯 `[w]`, 구분선 `|`.
fn show(slots: &[Slot<&'static str>]) -> String {
    slots
        .iter()
        .map(|x| match x {
            Slot::Action(id) => id.to_string(),
            Slot::Widget(w) => format!("[{w}]"),
            Slot::Separator => "|".into(),
            Slot::Spacer => "~".into(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

const SPEC: &[(&str, u32, &str)] = &[
    ("run", 300, "run.a"),
    ("console", 100, "con.a"),
    ("ds", 200, "ds.a"),
    ("ds", 210, "ds.b"),
    ("ds", 230, "widget:pick"),
    ("run", 310, "run.b"),
    ("tx", 400, "tx.a"),
];

fn hidden(ids: &[&str]) -> ToolbarPrefs {
    ToolbarPrefs { hidden: ids.iter().map(|x| x.to_string()).collect(), ..Default::default() }
}

fn cand(id: &str, menu: Option<&str>, sort: &[u32], default: Option<(&str, u32)>) -> Candidate {
    Candidate { id: s(id), menu: menu.map(String::from), sort: sort.to_vec(), default: default.map(|(g, o)| (s(g), o)) }
}

/// 올린 명령은 기본 묶음 뒤 한 묶음에 `added` 순서로. 기본 명령·모르는 ID 를 `added`에 넣어도 무시(보존).
#[test]
fn added_commands_follow_default_groups_in_list_order() {
    let cands = vec![
        cand("con.a", Some("file"), &[1, 100], Some(("console", 100))),
        cand("ds.a", None, &[u32::MAX], Some(("ds", 200))),
        cand("m.x", Some("edit"), &[2, 100], None),
        cand("m.y", Some("edit/lines"), &[2, 5, 100], None),
    ];
    let mut p = ToolbarPrefs::default();
    p.added = vec!["m.y".into(), "gone.cmd".into(), "con.a".into(), "m.x".into()];
    p.hidden = vec!["ds.a".into()];
    let pieces: Vec<(SharedString, u32, Piece<&'static str>)> = toolbar_pieces(&cands, &p);
    assert_eq!(show(&arrange(pieces, &p)), "con.a | m.y m.x");
    let items = current_items(&cands, &p);
    assert_eq!(items.iter().map(|(_, _, id)| id.to_string()).collect::<Vec<_>>(), ["con.a", "ds.a", "m.y", "m.x"]);
    // 메뉴 줄(숨긴 기본 명령도 줄로 남는다)
    let rows = menu_rows(&items, &p, FLAT_MENU_LIMIT);
    assert_eq!(rows.len(), 6, "{rows:?}");
}

#[test]
fn dynamic_slots_and_short_labels() {
    assert!(is_dynamic_slot("window.tab_3", true));
    assert!(is_dynamic_slot("file.recent_0", true));
    assert!(!is_dynamic_slot("window.tab_3", false), "동적 이름이 없으면 슬롯이 아니다");
    assert!(!is_dynamic_slot("window.pin_tab", true), "번호 없는 동적 이름(고정/풀기)은 후보");
    assert_eq!(short_label("다른 이름으로 저장..."), "다른 이름으로 저장");
    assert_eq!(short_label("Format Selection Or Whole Script"), "Format Sele…");
    assert_eq!(short_label("Find…"), "Find");
}

#[test]
fn arrange_keeps_group_order_and_separators() {
    let p = ToolbarPrefs::default();
    assert_eq!(show(&arrange(pieces(SPEC), &p)), "con.a | ds.a ds.b [pick] | run.a run.b | tx.a");
}

/// 빈 묶음은 구분선째 접는다: 앞·뒤·연속 구분선이 생기지 않는다. 위젯은 늘 보여 그 묶음을 살린다.
#[test]
fn hidden_buttons_fold_empty_groups_and_their_separators() {
    let cases: &[(&[&str], &str)] = &[
        (&["con.a"], "ds.a ds.b [pick] | run.a run.b | tx.a"),
        (&["run.a", "run.b"], "con.a | ds.a ds.b [pick] | tx.a"),
        (&["tx.a"], "con.a | ds.a ds.b [pick] | run.a run.b"),
        (&["ds.a", "ds.b"], "con.a | [pick] | run.a run.b | tx.a"),
        (&["con.a", "run.a", "run.b", "tx.a", "ds.a", "ds.b"], "[pick]"),
        (&["run.b", "nobody.knows"], "con.a | ds.a ds.b [pick] | run.a | tx.a"),
    ];
    for (h, want) in cases {
        assert_eq!(show(&arrange(pieces(SPEC), &hidden(h))), *want, "{h:?}");
    }
    let no_widget: Vec<_> = SPEC.iter().copied().filter(|x| !x.2.starts_with("widget:")).collect();
    let all: Vec<&str> = no_widget.iter().map(|x| x.2).collect();
    assert_eq!(show(&arrange(pieces(&no_widget), &hidden(&all))), "", "모두 숨기면 빈 줄");
}

/// 순서 재정의는 묶음 안에서만: 큰 수를 줘도 묶음은 옮겨 가지 않는다.
#[test]
fn order_override_moves_only_inside_the_group() {
    let mut p = ToolbarPrefs::default();
    p.order.insert("ds.a".into(), 999);
    p.order.insert("con.a".into(), 9999);
    assert_eq!(show(&arrange(pieces(SPEC), &p)), "con.a | ds.b [pick] ds.a | run.a run.b | tx.a");
}

fn items(spec: &[(&str, u32, &str)]) -> Vec<(SharedString, u32, SharedString)> {
    spec.iter().filter(|x| !x.2.starts_with("widget:")).map(|(g, o, id)| (s(g), *o, s(id))).collect()
}

/// 메뉴 줄 = 도구 모음과 같은 묶음 순서·구분선(숨긴 것도 체크 꺼진 줄로 남는다). 항목이 한도를 넘으면 묶음 하위 메뉴.
#[test]
fn menu_rows_flat_until_limit_then_grouped() {
    let it = items(SPEC);
    let p = hidden(&["run.a"]);
    let flat = menu_rows(&it, &p, FLAT_MENU_LIMIT);
    let text: Vec<String> = flat
        .iter()
        .map(|r| match r {
            MenuRow::Toggle(id) => id.to_string(),
            MenuRow::Separator => "|".into(),
            MenuRow::Group { .. } => "?".into(),
        })
        .collect();
    assert_eq!(text.join(" "), "con.a | ds.a ds.b | run.a run.b | tx.a");
    let grouped = menu_rows(&it, &p, 3);
    assert_eq!(
        grouped,
        vec![
            MenuRow::Group { group: s("console"), ids: vec![s("con.a")] },
            MenuRow::Group { group: s("ds"), ids: vec![s("ds.a"), s("ds.b")] },
            MenuRow::Group { group: s("run"), ids: vec![s("run.a"), s("run.b")] },
            MenuRow::Group { group: s("tx"), ids: vec![s("tx.a")] },
        ]
    );
}

#[test]
fn orders_for_sequence_only_records_changed_groups() {
    let it = items(SPEC);
    let same: Vec<SharedString> = ["con.a", "ds.a", "ds.b", "run.a", "run.b", "tx.a"].map(s).to_vec();
    assert!(orders_for_sequence(&it, &same).is_empty());
    let moved: Vec<SharedString> = ["con.a", "ds.b", "ds.a", "run.a", "run.b", "tx.a"].map(s).to_vec();
    let o = orders_for_sequence(&it, &moved);
    assert_eq!(o.len(), 2);
    assert!(o["ds.b"] < o["ds.a"]);
    let mut p = ToolbarPrefs::default();
    p.order = o;
    assert_eq!(show(&arrange(pieces(SPEC), &p)), "con.a | ds.b ds.a [pick] | run.a run.b | tx.a");
}

#[test]
fn toggle_and_reset_keep_unknown_ids() {
    let mut p = hidden(&["other.version", "run.a"]);
    p.added = vec!["old.added".into()];
    p.order.insert("other.version".into(), 5);
    p.order.insert("ds.a".into(), 5);
    assert!(p.toggle("run.a", true), "숨김 → 보임");
    assert!(!p.toggle("tx.a", true));
    assert!(p.toggle("m.x", false), "기본 아닌 명령 = 올림");
    assert!(p.toggle("m.y", false));
    assert_eq!(p.hidden, ["other.version", "tx.a"]);
    assert_eq!(p.added, ["old.added", "m.x", "m.y"]);
    assert!(!p.toggle("m.x", false), "다시 = 내림");
    assert_eq!(p.added, ["old.added", "m.y"]);
    let known: BTreeSet<String> = ["run.a", "tx.a", "ds.a", "m.y"].map(String::from).into();
    p.reset(&known);
    assert_eq!(p.hidden, ["other.version"]);
    assert_eq!(p.added, ["old.added"]);
    assert_eq!(p.order.keys().collect::<Vec<_>>(), ["other.version"]);
}

/// 앱 설정처럼 셸 설정을 펼쳐 넣은 타입.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
struct TbPrefs {
    #[serde(flatten)]
    shell: ShellPrefs,
}

impl lumi_settings::Settings for TbPrefs {
    const APP_ID: &'static str = "lumi-shell-toolbar-test";
    const SCHEMA_VERSION: u32 = 1;
}

impl HasShellPrefs for TbPrefs {
    fn shell(&self) -> &ShellPrefs {
        &self.shell
    }
    fn shell_mut(&mut self) -> &mut ShellPrefs {
        &mut self.shell
    }
}

/// 깨진 값은 그 값만 기본으로(다른 절은 그대로), 정상 값은 왕복, 기본값이면 `[toolbar]`를 쓰지 않는다.
#[test]
fn toolbar_prefs_read_leniently_and_round_trip() {
    let read = |t: &str| toml_edit::de::from_str::<TbPrefs>(t).unwrap().shell;
    let ok = read("[layout]\ntoolbar = false\n[toolbar]\nhidden = [\"b.x\", \"a.y\", \"a.y\"]\n[toolbar.order]\n\"a.y\" = 7\n");
    assert_eq!(ok.toolbar.hidden, ["a.y", "b.x"]);
    assert_eq!(ok.toolbar.order["a.y"], 7);
    assert_eq!(ok.layout.toolbar, Some(false));
    let back = toml_edit::ser::to_string(&TbPrefs { shell: ok.clone() }).unwrap();
    assert_eq!(read(&back), ok);

    for broken in [
        "[layout]\ntoolbar = false\n[toolbar]\nhidden = 3\n",
        "[layout]\ntoolbar = false\ntoolbar_x = 1\n[toolbar]\nhidden = \"a\"\norder = \"x\"\n",
        "toolbar = 5\n[layout]\ntoolbar = false\n",
    ] {
        let p = read(broken);
        assert!(p.toolbar.is_default(), "{broken}");
        assert_eq!(p.layout.toolbar, Some(false), "다른 절은 그대로: {broken}");
    }
    let mixed = read("[toolbar]\nhidden = [\"a.b\", 1, \"\", \"c.d\"]\n[toolbar.order]\n\"a.b\" = \"x\"\n\"c.d\" = 3\n");
    assert_eq!(mixed.toolbar.hidden, ["a.b", "c.d"], "문자열 아닌 항목만 버린다");
    assert_eq!(mixed.toolbar.order.len(), 1);

    let default = toml_edit::ser::to_string(&TbPrefs::default()).unwrap();
    assert!(!default.contains("[toolbar]"), "{default}");
}


// ── UI ──────────────────────────────────────────────────────────────────────

gpui_kit::actions!(toolbar_test, [ConA, DsA, DsB, RunA, RunB, TxA, ExtraA, ExtraB, ExtraC, Slot0]);

const UI_IDS: &[&str] = &["test.con_a", "test.ds_a", "test.ds_b", "test.run_a", "test.run_b", "test.tx_a"];
/// 메뉴에만 있는 후보(아이콘 있음 · 없음 · 하위 메뉴 안).
const EXTRA_IDS: &[&str] = &["tbtest.extra_a", "tbtest.extra_b", "tbtest.extra_c"];

struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child("center")
    }
}

struct TempDir(std::path::PathBuf);

impl TempDir {
    fn new(prepare: impl FnOnce(&std::path::Path)) -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("lumi-shell-tb-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        prepare(&dir);
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Harness {
    window: AnyWindowHandle,
    dir: TempDir,
}

fn start_in(cx: &mut TestAppContext, prepare: impl FnOnce(&std::path::Path)) -> Harness {
    start_with(cx, prepare, |_| {})
}

/// [`start_in`] + 시험마다 더 등록할 명령(`extra`).
fn start_with(cx: &mut TestAppContext, prepare: impl FnOnce(&std::path::Path), extra: impl FnOnce(&mut ActionRegistry)) -> Harness {
    let dir = TempDir::new(prepare);
    let (store, _) = lumi_settings::SettingsStore::<TbPrefs>::open_at(&dir.0);
    let window = cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
        let mut reg = ActionRegistry::new();
        crate::register_standard(&mut reg).unwrap();
        use gpui_kit::assets::IconName as I;
        let specs = [
            (ActionSpec::new("test.con_a", ConA).key("ctrl-shift-f8"), "console", 100, I::Plus),
            (ActionSpec::new("test.ds_a", DsA), "datasource", 200, I::Plus),
            (ActionSpec::new("test.ds_b", DsB), "datasource", 210, I::Pencil),
            (ActionSpec::new("test.run_a", RunA), "run", 300, I::SquareTerminal),
            (ActionSpec::new("test.run_b", RunB), "run", 310, I::Plus),
            (ActionSpec::new("test.tx_a", TxA), "tx", 400, I::Check),
        ];
        for (spec, g, o, icon) in specs {
            reg.register(spec.icon(icon).toolbar(g, o).hidden_in_palette()).unwrap();
        }
        reg.add_menu("tbtest", 950).unwrap();
        reg.add_menu("tbtest/sub", 500).unwrap();
        reg.register(ActionSpec::new("tbtest.extra_a", ExtraA).icon(I::Pencil).menu("tbtest", 100).key("ctrl-alt-f9")).unwrap();
        reg.register(ActionSpec::new("tbtest.extra_b", ExtraB).menu("tbtest", 200)).unwrap();
        reg.register(ActionSpec::new("tbtest.extra_c", ExtraC).menu("tbtest/sub", 100)).unwrap();
        reg.register(
            ActionSpec::new("tbtest.slot_0", Slot0).menu("tbtest", 300).dynamic_label(|_| Some("slot".into())).hidden_in_palette(),
        )
        .unwrap();
        extra(&mut reg);
        crate::init(cx, ShellConfig::new("TbTest", "0.0.0"), reg, Box::new(store)).unwrap();
        crate::open_main_window(cx, |_, cx| WorkbenchParts {
            center: cx.new(|_| Blank).into(),
            left: None,
            right: None,
            bottom: None,
            status: None,
            title_status: None,
            toolbar_widgets: Vec::new(),
        })
        .unwrap()
    });
    let vcx = VisualTestContext::from_window(window, cx);
    vcx.simulate_resize(size(px(1000.), px(700.)));
    let h = Harness { window, dir };
    frame(cx, &h);
    h
}

/// 그리기 세 번: 넘침 위치는 그린 뒤 재고 다음 그리기에서 반영된다.
fn frame(cx: &mut TestAppContext, h: &Harness) {
    for _ in 0..3 {
        cx.update_window(h.window, |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
}

fn bounds_of(cx: &mut TestAppContext, h: &Harness, sel: &str) -> Option<Bounds<Pixels>> {
    frame(cx, h);
    VisualTestContext::from_window(h.window, cx).debug_bounds(Box::leak(sel.to_string().into_boxed_str()))
}

fn has(cx: &mut TestAppContext, h: &Harness, sel: &str) -> bool {
    bounds_of(cx, h, sel).is_some()
}

fn seps(cx: &mut TestAppContext, h: &Harness) -> usize {
    (0..20).take_while(|n| has(cx, h, &format!("lumi-tb-sep-{n}"))).count()
}

fn visible(cx: &mut TestAppContext, h: &Harness) -> Vec<&'static str> {
    UI_IDS.iter().chain(EXTRA_IDS).copied().filter(|id| has(cx, h, &format!("lumi-tb-{id}"))).collect()
}

fn menu_open(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| {
        let wb = cx.global::<crate::ShellRuntime>().main.as_ref().and_then(|(_, w)| w.upgrade()).unwrap();
        wb.read(cx).toolbar_menu().is_some()
    })
}

fn right_click(cx: &mut TestAppContext, h: &Harness, at: gpui::Point<Pixels>) {
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    frame(cx, h);
}

fn click(cx: &mut TestAppContext, h: &Harness, sel: &str) {
    let at = bounds_of(cx, h, sel).unwrap_or_else(|| panic!("화면에 없음: {sel}")).center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    frame(cx, h);
}

fn checked(cx: &mut TestAppContext, h: &Harness) -> Vec<&'static str> {
    UI_IDS.iter().copied().filter(|id| has(cx, h, &format!("lumi-tb-menu-check-{id}"))).collect()
}

fn toolbar_prefs(cx: &mut TestAppContext) -> ToolbarPrefs {
    cx.read(|cx| crate::shell_prefs(cx).toolbar.clone())
}

/// 후보 = 메뉴에 등록된 명령 − 동적 슬롯 + 도구 모음 명령. 기본 노출 = `.toolbar()` 명령.
#[gpui::test]
fn candidates_are_menu_commands_minus_dynamic_slots(cx: &mut TestAppContext) {
    let _h = start_in(cx, |_| {});
    let (ids, menu_ids, defaults): (Vec<String>, BTreeSet<String>, Vec<String>) = cx.read(|cx| {
        let reg = ActionRegistry::global(cx);
        let menu_ids = reg
            .specs()
            .iter()
            .filter(|s| s.menu_placement().is_some())
            .filter(|s| !(s.dynamic_title(cx).is_some() && s.id().ends_with("_0")))
            .map(|s| s.id().to_string())
            .collect();
        let c = candidates(cx);
        (
            c.iter().map(|c| c.id.to_string()).collect(),
            menu_ids,
            c.iter().filter(|c| c.default.is_some()).map(|c| c.id.to_string()).collect(),
        )
    });
    let set: BTreeSet<String> = ids.iter().cloned().collect();
    let want: BTreeSet<String> = menu_ids.into_iter().chain(UI_IDS.iter().map(|x| x.to_string())).collect();
    assert_eq!(set, want);
    assert!(!set.contains("tbtest.slot_0"), "동적 슬롯 제외");
    assert_eq!(defaults, UI_IDS);
    // 메뉴 막대 순서: tbtest(950) 의 항목 100·200 → 하위 메뉴(자리 500) 안 → 도구 모음 전용(끝).
    let pos = |id: &str| ids.iter().position(|x| x == id).unwrap();
    assert!(pos("tbtest.extra_a") < pos("tbtest.extra_b") && pos("tbtest.extra_b") < pos("tbtest.extra_c"), "{ids:?}");
    assert!(pos("tbtest.extra_c") < pos("test.con_a"), "도구 모음 전용은 끝");
    let path = cx.read(|cx| menu_path_title(cx, Some("tbtest/sub")));
    assert_eq!(path, "tbtest ▸ sub", "문구 없는 경로는 마디 이름");
}

/// 빈 곳·단추 위 오른쪽 누르기 → 메뉴(항목 = 지금 집합, 체크 = 보임). 항목을 누르면 메뉴는 열린 채
/// 단추가 사라지고 빈 묶음의 구분선도 접힌다. 모두 숨겨도 줄은 남아 다시 오른쪽 누를 수 있다. 기본값으로 되돌리기.
#[gpui::test]
fn right_click_menu_toggles_buttons_and_keeps_open(cx: &mut TestAppContext) {
    let h = start_in(cx, |_| {});
    assert_eq!(visible(cx, &h), UI_IDS);
    assert_eq!(seps(cx, &h), 3);
    let bar = bounds_of(cx, &h, "lumi-shell-toolbar").unwrap();
    right_click(cx, &h, gpui::point(bar.right() - px(20.), bar.center().y));
    assert!(menu_open(cx));
    assert_eq!(checked(cx, &h), UI_IDS);
    for id in EXTRA_IDS {
        assert!(!has(cx, &h, &format!("lumi-tb-menu-{id}")), "메뉴 후보는 '더 추가' 하위 메뉴 안: {id}");
    }

    click(cx, &h, "lumi-tb-menu-test.con_a");
    assert!(menu_open(cx), "체크 항목을 눌러도 메뉴가 열려 있다");
    assert!(!visible(cx, &h).contains(&"test.con_a"));
    assert!(!checked(cx, &h).contains(&"test.con_a"));
    assert!(has(cx, &h, "lumi-tb-menu-test.con_a"), "숨긴 기본 명령도 줄로 남는다");
    assert_eq!(seps(cx, &h), 2);
    click(cx, &h, "lumi-tb-menu-test.run_a");
    click(cx, &h, "lumi-tb-menu-test.run_b");
    assert_eq!(seps(cx, &h), 1, "실행 묶음이 비면 구분선 하나만 남는다");
    assert_eq!(visible(cx, &h), ["test.ds_a", "test.ds_b", "test.tx_a"]);
    assert_eq!(toolbar_prefs(cx).hidden, ["test.con_a", "test.run_a", "test.run_b"]);

    for id in ["test.ds_a", "test.ds_b", "test.tx_a"] {
        click(cx, &h, &format!("lumi-tb-menu-{id}"));
    }
    assert!(visible(cx, &h).is_empty());
    assert_eq!(seps(cx, &h), 0);
    let empty = bounds_of(cx, &h, "lumi-shell-toolbar").unwrap();
    assert!((empty.size.height - bar.size.height).abs() < px(0.6), "빈 도구 모음도 높이 유지");
    cx.simulate_keystrokes(h.window, "escape");
    frame(cx, &h);
    assert!(!menu_open(cx), "Esc 로 닫힘");
    right_click(cx, &h, empty.center());
    assert!(menu_open(cx), "빈 줄에서도 메뉴가 열린다");
    click(cx, &h, "lumi-tb-menu-test.tx_a");
    assert_eq!(visible(cx, &h), ["test.tx_a"]);

    cx.update(|cx| crate::dispatch(cx, "toolbar.reset").unwrap());
    frame(cx, &h);
    assert_eq!(visible(cx, &h), UI_IDS);
    assert_eq!(seps(cx, &h), 3);

    let btn = bounds_of(cx, &h, "lumi-tb-test.ds_a").unwrap();
    cx.simulate_keystrokes(h.window, "escape");
    frame(cx, &h);
    right_click(cx, &h, btn.center());
    assert!(menu_open(cx), "단추 위 오른쪽 누르기도 같은 메뉴");
}

/// 메뉴 후보 올리기: 아이콘 있는 것은 아이콘 단추, 없는 것은 짧은 글자 단추. 올린 명령은 끝 묶음, 사용자 지정 메뉴에도 줄로.
/// 키보드로 연 메뉴(도구 모음 왼쪽 아래)에서 ↓ Enter 토글 = 열린 채. 고정 항목 접근 키는 서로 다르다.
/// 명령 `toolbar.customize`는 메뉴가 아니라 「도구 모음·단추」 쪽(주 도구 모음 탭)을 연다.
#[gpui::test]
fn added_menu_commands_show_as_icon_or_text_buttons(cx: &mut TestAppContext) {
    let h = start_in(cx, |_| {});
    cx.update(|cx| {
        toggle(cx, "tbtest.extra_b");
        toggle(cx, "tbtest.extra_a");
    });
    frame(cx, &h);
    assert_eq!(toolbar_prefs(cx).added, ["tbtest.extra_b", "tbtest.extra_a"]);
    assert_eq!(seps(cx, &h), 4, "올린 명령 묶음 앞 구분선");
    let b = bounds_of(cx, &h, "lumi-tb-tbtest.extra_b").expect("아이콘 없는 명령 = 글자 단추");
    let a = bounds_of(cx, &h, "lumi-tb-tbtest.extra_a").expect("아이콘 단추");
    assert!(b.origin.x < a.origin.x, "올린 순서");
    assert!(b.size.width > a.size.width, "글자 단추가 아이콘 단추보다 넓다");

    cx.update(|cx| crate::dispatch(cx, "toolbar.customize").unwrap());
    frame(cx, &h);
    assert!(!menu_open(cx), "사용자 지정 명령은 메뉴가 아니다");
    assert!(has(cx, &h, "lumi-buttons-page") && has(cx, &h, "lumi-tb-editor-list"), "「도구 모음·단추」 쪽, 주 도구 모음 탭");
    click(cx, &h, "lumi-buttons-close");
    assert!(!has(cx, &h, "lumi-buttons-page"));
    cx.update(|cx| {
        crate::with_workbench(cx, |wb, window, cx| wb.open_toolbar_menu(None, window, cx));
    });
    frame(cx, &h);
    assert!(menu_open(cx));
    assert!(has(cx, &h, "lumi-tb-menu-check-tbtest.extra_a"), "올린 명령도 지금 집합에");
    cx.simulate_keystrokes(h.window, "down enter");
    frame(cx, &h);
    assert!(menu_open(cx), "Enter 로 토글해도 열린 채");
    assert!(!visible(cx, &h).contains(&"test.con_a"));
    cx.simulate_keystrokes(h.window, "enter");
    frame(cx, &h);
    assert!(visible(cx, &h).contains(&"test.con_a"));
    let keys: Vec<char> = cx.read(|_| {
        let tr = lumi_i18n::global();
        ["shell.toolbar.menu.more", "shell.toolbar.menu.reset", "shell.toolbar.menu.customize", "shell.toolbar.menu.hide"]
            .iter()
            .map(|k| ActionRegistry::access_key(k, tr).expect(k).to_ascii_lowercase())
            .collect()
    });
    assert_eq!(keys.iter().collect::<BTreeSet<_>>().len(), 4, "{keys:?}");
    let show_key = cx.read(|_| ActionRegistry::access_key("shell.toolbar.menu.show", lumi_i18n::global()));
    assert!(show_key.is_some_and(|k| !keys.contains(&k.to_ascii_lowercase())));
}

/// 숨김·올림은 설정에 저장되고 다시 띄우면 복원된다. 사라진 명령 ID 는 무시하되 남는다. 새 기본 명령은 기본 보임.
#[gpui::test]
fn saved_customization_restores_and_keeps_unknown_ids(cx: &mut TestAppContext) {
    let h = start_in(cx, |dir| {
        std::fs::write(
            dir.join("config.toml"),
            "schema_version = 1\n[toolbar]\nhidden = [\"test.run_b\", \"future.button\"]\nadded = [\"gone.cmd\", \"tbtest.extra_c\"]\n",
        )
        .unwrap();
    });
    assert_eq!(
        visible(cx, &h),
        ["test.con_a", "test.ds_a", "test.ds_b", "test.run_a", "test.tx_a", "tbtest.extra_c"],
        "복원(설정에 없는 기본 명령은 보임)"
    );
    cx.update(|cx| {
        toggle(cx, "test.ds_b");
        toggle(cx, "tbtest.extra_a");
        crate::flush_prefs(cx);
    });
    let text = std::fs::read_to_string(h.dir.0.join("config.toml")).unwrap();
    let saved: TbPrefs = toml_edit::de::from_str(&text).unwrap();
    assert_eq!(saved.shell.toolbar.hidden, ["future.button", "test.ds_b", "test.run_b"], "{text}");
    assert_eq!(saved.shell.toolbar.added, ["gone.cmd", "tbtest.extra_c", "tbtest.extra_a"], "{text}");
}

/// 넘침은 **스스로** 다시 그려 자리 잡는다(재는 때가 그리는 도중이라 `Window::refresh` 는 무시된다 — 단추가 잘린 채 남았다).
/// 저절로 그린 결과 = 강제로 더 그린 결과: 단추를 더할 때(창 크기 그대로)와 폭을 바꿀 때.
#[gpui::test]
fn overflow_settles_without_an_extra_redraw(cx: &mut TestAppContext) {
    let h = start_in(cx, |_| {});
    let state = |cx: &mut TestAppContext| {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        let chevron = vcx.debug_bounds("lumi-tb-overflow");
        let shown: Vec<bool> = UI_IDS
            .iter()
            .chain(EXTRA_IDS.iter())
            .map(|id| vcx.debug_bounds(Box::leak(format!("lumi-tb-{id}").into_boxed_str())).is_some())
            .collect();
        (chevron, shown)
    };
    let mut bad = Vec::new();
    for w in (80..=420).step_by(4) {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        vcx.simulate_resize(size(px(w as f32), px(700.)));
        vcx.run_until_parked();
        let natural = state(cx);
        frame(cx, &h);
        frame(cx, &h);
        if state(cx) != natural {
            bad.push(format!("폭 {w}"));
        }
        // 창 크기는 그대로, 단추 수만
        for id in EXTRA_IDS {
            cx.update(|cx| toggle(cx, id));
            cx.run_until_parked();
            let natural = state(cx);
            frame(cx, &h);
            frame(cx, &h);
            if state(cx) != natural {
                bad.push(format!("폭 {w} · {id}"));
            }
        }
    }
    assert!(bad.is_empty(), "한 번 더 그려야 자리 잡는다: {bad:?}");
}

/// 좁은 창: 넘친 단추는 감추고 `»` 넘침 메뉴로. 넓히면 돌아온다.
#[gpui::test]
fn narrow_window_moves_overflow_into_chevron_menu(cx: &mut TestAppContext) {
    let h = start_in(cx, |_| {});
    cx.update(|cx| {
        for id in EXTRA_IDS {
            toggle(cx, id);
        }
    });
    frame(cx, &h);
    assert!(!has(cx, &h, "lumi-tb-overflow"));
    VisualTestContext::from_window(h.window, cx).simulate_resize(size(px(200.), px(700.)));
    frame(cx, &h);
    assert!(has(cx, &h, "lumi-tb-overflow"), "넘침 단추");
    let shown = visible(cx, &h);
    assert!(!shown.is_empty() && shown.len() < UI_IDS.len() + EXTRA_IDS.len(), "{shown:?}");
    let chevron = bounds_of(cx, &h, "lumi-tb-overflow").unwrap();
    let bar = bounds_of(cx, &h, "lumi-shell-toolbar").unwrap();
    assert!(chevron.right() <= bar.right() + px(0.5), "넘침 단추가 잘리지 않는다");
    for id in &shown {
        let b = bounds_of(cx, &h, &format!("lumi-tb-{id}")).unwrap();
        assert!(b.right() <= chevron.origin.x + px(0.5), "보이는 단추는 넘침 단추 앞: {id}");
    }
    click(cx, &h, "lumi-tb-overflow");
    assert!(menu_open(cx), "넘침 메뉴");
    cx.simulate_keystrokes(h.window, "escape");
    VisualTestContext::from_window(h.window, cx).simulate_resize(size(px(1000.), px(700.)));
    frame(cx, &h);
    assert!(!has(cx, &h, "lumi-tb-overflow"));
    assert_eq!(visible(cx, &h).len(), UI_IDS.len() + EXTRA_IDS.len());
}

/// 「도구 모음·단추」 쪽(앱 설정 대화상자가 없으면 이 쪽만 든 대화상자): 찾기로 후보 거르기 → 체크(올리기), 오른쪽에서 묶음 안
/// 아래로 옮기기 — 누를 때마다 바로 설정·도구 모음에 반영된다. [기본값으로]도 바로.
#[gpui::test]
fn customize_page_searches_adds_and_reorders_at_once(cx: &mut TestAppContext) {
    let h = start_in(cx, |_| {});
    cx.update_window(h.window, |_, window, cx| crate::buttons_page::open(crate::buttons_page::ButtonsTab::Toolbar, window, cx)).unwrap();
    frame(cx, &h);
    assert!(has(cx, &h, "lumi-tb-editor-cands"));
    assert!(has(cx, &h, "lumi-buttons-tab-toolbar") && has(cx, &h, "lumi-buttons-tab-activity"));
    assert!(!has(cx, &h, "lumi-buttons-tab-editor_toolbar"), "편집기 도구 모음을 알리지 않은 앱엔 탭이 없다");
    assert!(!has(cx, &h, "lumi-buttons-tab-statusbar"), "칩이 없으면 상태 표시줄 탭도 없다");
    assert!(has(cx, &h, "lumi-tb-cand-tbtest.extra_c"));
    assert!(!has(cx, &h, "lumi-tb-cand-tbtest.slot_0"), "동적 슬롯 없음");
    cx.simulate_input(h.window, "extra_c");
    frame(cx, &h);
    assert!(has(cx, &h, "lumi-tb-cand-tbtest.extra_c"));
    assert!(!has(cx, &h, "lumi-tb-cand-tbtest.extra_a"), "찾기로 걸러진다");
    click(cx, &h, "lumi-tb-cand-tbtest.extra_c");
    cx.simulate_keystrokes(h.window, "space");
    frame(cx, &h);
    assert!(has(cx, &h, "lumi-tb-editor-row-tbtest.extra_c"), "오른쪽 목록에 올라온다");
    assert_eq!(toolbar_prefs(cx).added, ["tbtest.extra_c"], "바로 쓴다");
    assert!(has(cx, &h, "lumi-tb-tbtest.extra_c"), "도구 모음에 바로 보인다");
    click(cx, &h, "lumi-tb-editor-row-test.ds_a");
    click(cx, &h, "lumi-tb-editor-down");
    click(cx, &h, "lumi-tb-editor-down");
    click(cx, &h, "lumi-tb-editor-row-test.run_a");
    cx.simulate_keystrokes(h.window, "space");
    frame(cx, &h);
    assert!(has(cx, &h, "lumi-tb-editor-row-test.run_a"), "기본 명령은 체크를 꺼도 줄이 남는다");
    let p = toolbar_prefs(cx);
    assert_eq!(p.hidden, ["test.run_a"]);
    assert_eq!(p.added, ["tbtest.extra_c"]);
    assert!(p.order["test.ds_b"] < p.order["test.ds_a"], "{:?}", p.order);
    assert_eq!(p.order.len(), 2, "바뀐 묶음만 재정의");
    let a = bounds_of(cx, &h, "lumi-tb-test.ds_a").unwrap();
    let b = bounds_of(cx, &h, "lumi-tb-test.ds_b").unwrap();
    assert!(b.origin.x < a.origin.x);
    assert!(!has(cx, &h, "lumi-tb-test.run_a"));
    // [기본값으로] = 바로 기본(모르는 ID 는 남는다)
    click(cx, &h, "lumi-tb-editor-reset");
    assert!(toolbar_prefs(cx).is_default());
    assert!(has(cx, &h, "lumi-tb-test.run_a") && !has(cx, &h, "lumi-tb-tbtest.extra_c"));
    click(cx, &h, "lumi-buttons-close");
    assert!(!has(cx, &h, "lumi-buttons-page"), "[닫기]");
    assert!(toolbar_prefs(cx).is_default());
}

/// 앱이 설정 대화상자를 걸었으면(`buttons_page::set_opener`) 진입점은 그 길로 탭을 넘긴다(자체 대화상자를 열지 않는다).
#[gpui::test]
fn customize_entry_points_use_the_app_opener(cx: &mut TestAppContext) {
    let h = start_in(cx, |_| {});
    let seen: std::rc::Rc<std::cell::RefCell<Vec<crate::buttons_page::ButtonsTab>>> = Default::default();
    let log = seen.clone();
    cx.update(|cx| crate::buttons_page::set_opener(cx, move |tab, _, _| log.borrow_mut().push(tab)));
    for id in ["toolbar.customize", "view.activity_bar_customize", "view.statusbar_customize"] {
        cx.update(|cx| crate::dispatch(cx, id).unwrap());
        frame(cx, &h);
    }
    use crate::buttons_page::ButtonsTab as T;
    assert_eq!(*seen.borrow(), [T::Toolbar, T::Activity, T::Statusbar]);
    assert!(!has(cx, &h, "lumi-buttons-page"), "자체 대화상자는 열지 않는다");
    // 우클릭 메뉴의 '사용자 지정...'도 같은 길
    let bar = bounds_of(cx, &h, "lumi-shell-toolbar").unwrap();
    right_click(cx, &h, gpui::point(bar.right() - px(20.), bar.center().y));
    cx.simulate_keystrokes(h.window, "c");
    frame(cx, &h);
    assert_eq!(seen.borrow().last(), Some(&T::Toolbar));
}

/// 기본 순서가 바뀌어도(2026-10-27: 데이터 소스 묶음이 맨 앞, 새로 고침이 그 묶음 끝) 사용자가 저장한 `order`·`hidden`은
/// 그대로 지켜진다. 저장되는 것은 묶음 안 순서 재정의뿐이라 묶음이 옮겨 가도 사용자가 정한 안쪽 순서는 따라간다.
#[test]
fn saved_overrides_survive_a_new_default_order() {
    let new_default: &[(&str, u32, &str)] = &[
        ("datasource", 100, "ds.add"),
        ("datasource", 110, "ds.connect"),
        ("datasource", 120, "ds.disconnect"),
        ("datasource", 130, "ds.refresh"),
        ("console", 200, "con.new"),
        ("file", 250, "file.open"),
        ("file", 260, "file.save"),
    ];
    // 기본 그대로(저장 차이 없음) → 새 순서를 따른다
    let slots = arrange(pieces(new_default), &ToolbarPrefs::default());
    assert_eq!(show(&slots), "ds.add ds.connect ds.disconnect ds.refresh | con.new | file.open file.save");
    // 옛 판에서 사용자가 파일 묶음(열기/저장)을 뒤집고 연결 끊기를 숨긴 설정: 그대로 적용
    let mut prefs = ToolbarPrefs::default();
    prefs.order.insert("file.save".into(), 10);
    prefs.order.insert("file.open".into(), 20);
    prefs.hidden.push("ds.disconnect".into());
    let slots = arrange(pieces(new_default), &prefs);
    assert_eq!(show(&slots), "ds.add ds.connect ds.refresh | con.new | file.save file.open");
    // 데이터 소스 묶음 세 개만 뒤집어 저장했다면 그 셋의 순서는 지키고 새 항목(새로 고침)은 뒤에 붙는다
    let mut prefs = ToolbarPrefs::default();
    for (i, id) in ["ds.disconnect", "ds.connect", "ds.add"].iter().enumerate() {
        prefs.order.insert((*id).into(), (i as u32 + 1) * 10);
    }
    let slots = arrange(pieces(new_default), &prefs);
    assert_eq!(show(&slots), "ds.disconnect ds.connect ds.add ds.refresh | con.new | file.open file.save");
}

/// 그린 화면에서 키캡 상자(바탕 = 테마 `component.menu.keycap_bg`, 테두리 1px)들.
fn keycap_quads(cx: &mut TestAppContext, h: &Harness, row: Bounds<Pixels>) -> Vec<Bounds<gpui::ScaledPixels>> {
    frame(cx, h);
    cx.update_window(h.window, |_, window, cx| {
        let menu = &lumi_theme::tokens(crate::current_theme(cx)).component.menu;
        let (want_bg, want_border) = (lumi_theme::hsla(menu.keycap_bg), lumi_theme::hsla(menu.keycap_border));
        let same = |a: gpui::Hsla, b: gpui::Hsla| (a.h - b.h).abs() < 0.01 && (a.s - b.s).abs() < 0.01 && (a.l - b.l).abs() < 0.01 && a.a > 0.99;
        let scale = window.scale_factor();
        let inside = |b: &Bounds<gpui::ScaledPixels>| {
            b.origin.x.0 >= row.left().as_f32() * scale - 0.5
                && b.origin.x.0 + b.size.width.0 <= row.right().as_f32() * scale + 0.5
                && b.origin.y.0 >= row.top().as_f32() * scale - 0.5
                && b.origin.y.0 + b.size.height.0 <= row.bottom().as_f32() * scale + 0.5
        };
        let quads = window.rendered_quads();
        // GPUI 는 바탕과 테두리를 따로 그린다: 바탕 상자(키캡 바탕) + 같은 경계의 테두리 상자(키캡 테두리색, 1px).
        let borders: Vec<_> = quads
            .iter()
            .filter(|q| same(q.border_color, want_border) && q.border_widths.top.0 >= 0.99 && q.border_widths.top.0 <= scale.ceil() + 0.01)
            .map(|q| q.bounds)
            .collect();
        quads
            .iter()
            .filter(|q| q.background.as_solid().is_some_and(|bg| same(bg, want_bg)))
            .map(|q| q.bounds)
            .filter(|b| inside(b) && borders.iter().any(|o| (o.origin.x.0 - b.origin.x.0).abs() < 0.6 && (o.size.width.0 - b.size.width.0).abs() < 0.6))
            .collect()
    })
    .unwrap()
}

/// 단축키 키캡(2026-10-29, SC `DrawKbdCap` 명세): 메뉴 줄의 `Ctrl+Shift+F8`은 키마다 따로 상자 셋(Ctrl·Shift·F8),
/// 왼쪽부터 차례로 겹치지 않고 틈이 있으며, 높이는 메뉴 줄 안(UI 13px 일 때 16px). 화면 배율 1·1.5·2 와 다크·라이트에서
/// 실제 그린 상자가 메뉴 항목 경계 안에 든다.
#[gpui::test]
fn menu_shortcut_draws_one_keycap_per_key(cx: &mut TestAppContext) {
    let h = start_in(cx, |_| {});
    let bar = bounds_of(cx, &h, "lumi-shell-toolbar").unwrap();
    right_click(cx, &h, gpui::point(bar.right() - px(20.), bar.center().y));
    assert!(menu_open(cx));
    let row = bounds_of(cx, &h, "lumi-tb-menu-test.con_a").expect("메뉴 줄");
    let line = bounds_of(cx, &h, "kbd:ctrl-shift-f8").expect("키캡 줄");
    // 키캡 이름은 OS 표기(Windows Ctrl·Shift·F8, macOS ⌃·⇧·F8)
    let names = gpui_kit::component::lumi_keycap::keycap_parts(&gpui::Keystroke::parse("ctrl-shift-f8").unwrap());
    assert_eq!(names.len(), 3, "{names:?}");
    let caps: Vec<_> = names
        .iter()
        .map(|n| format!("keycap:{n}"))
        .map(|s| bounds_of(cx, &h, &s).unwrap_or_else(|| panic!("{s} 상자 없음")))
        .collect();
    for (i, c) in caps.iter().enumerate() {
        assert!((c.size.height.as_f32() - 16.0).abs() < 0.6, "키캡 높이 16: {:?}", c.size.height);
        assert!(c.size.width >= c.size.height - px(0.6), "한 글자 키도 정사각 이상: {c:?}");
        assert!(c.top() >= row.top() && c.bottom() <= row.bottom(), "메뉴 줄 안: {c:?} / {row:?}");
        assert!(c.left() >= line.left() - px(0.6) && c.right() <= line.right() + px(0.6));
        if i > 0 {
            let gap = c.left() - caps[i - 1].right();
            assert!(gap >= px(2.4), "키캡 사이 틈(3px): {gap:?}");
        }
    }
    assert!(line.right() <= row.right(), "키캡이 메뉴 줄 오른쪽 안");

    for mode in [lumi_theme::Mode::Dark, lumi_theme::Mode::Light] {
        cx.simulate_keystrokes(h.window, "escape");
        cx.update(|cx| crate::set_theme(cx, mode));
        frame(cx, &h);
        right_click(cx, &h, gpui::point(bar.right() - px(20.), bar.center().y));
        assert!(menu_open(cx), "{mode:?}: 메뉴 다시 열기");
        for scale in [1.0_f32, 1.5, 2.0] {
            cx.simulate_window_scale_factor_change(h.window, scale);
            let row = bounds_of(cx, &h, "lumi-tb-menu-test.con_a").expect("메뉴 줄");
            // 메뉴 줄 경계 안에 실제로 그린 키캡(바탕 + 테두리)만 센다 — 잘리거나 밀려나면 3개가 안 된다
            let quads = keycap_quads(cx, &h, row);
            assert_eq!(quads.len(), 3, "{mode:?} ×{scale}: 키마다 상자 하나씩(3개)이 메뉴 줄 안에: {quads:?}");
            let height = quads[0].size.height.0;
            assert!((height - 16.0 * scale).abs() < 1.0, "{mode:?} ×{scale}: 높이 16 × 배율: {height}");
        }
    }
}

/// 묶음(밴드) 켜기/끄기: 앱이 기본을 정하지 않으면 모두 보인다(SQLStudio 그대로). 기본·재정의·저장(차이만)·기본값으로.
#[gpui::test]
fn toolbar_groups_toggle_as_bands_and_save_only_the_difference(cx: &mut TestAppContext) {
    let h = start_in(cx, |_| {});
    assert_eq!(visible(cx, &h), ["test.con_a", "test.ds_a", "test.ds_b", "test.run_a", "test.run_b", "test.tx_a"], "기본 = 모든 묶음");
    let seps0 = seps(cx, &h);
    // 앱이 묶음 기본을 정한다: run 은 처음에 접는다
    cx.update(|cx| {
        set_group_defaults(cx, &[("run", false)]);
        cx.refresh_windows();
    });
    assert_eq!(visible(cx, &h), ["test.con_a", "test.ds_a", "test.ds_b", "test.tx_a"], "기본 접힘 묶음은 단추째·구분선째 빠진다");
    assert_eq!(seps(cx, &h), seps0 - 1);
    assert!(toolbar_prefs(cx).groups.is_empty(), "기본은 저장하지 않는다");
    // 켜기(기본과 다름 → 저장), 다른 묶음 끄기
    cx.update(|cx| {
        assert!(toggle_group(cx, "run"));
        assert!(!toggle_group(cx, "datasource"));
    });
    assert_eq!(visible(cx, &h), ["test.con_a", "test.run_a", "test.run_b", "test.tx_a"]);
    let p = toolbar_prefs(cx);
    assert_eq!(p.groups.get("run"), Some(&true));
    assert_eq!(p.groups.get("datasource"), Some(&false));
    cx.update(|cx| crate::flush_prefs(cx));
    let text = std::fs::read_to_string(h.dir.0.join("config.toml")).unwrap();
    assert!(text.contains("[toolbar.groups]") || text.contains("groups"), "{text}");
    // 기본과 같게 되돌리면 재정의가 지워진다
    cx.update(|cx| set_group_shown(cx, "run", false));
    assert_eq!(toolbar_prefs(cx).groups.get("run"), None);
    // 기본값으로 = 묶음 재정의도 지운다
    cx.update(|cx| reset(cx));
    assert!(toolbar_prefs(cx).groups.is_empty());
    assert_eq!(visible(cx, &h), ["test.con_a", "test.ds_a", "test.ds_b", "test.tx_a"]);
    // 깨진 값은 그 칸만 버린다
    let p: ToolbarPrefs = toml_edit::de::from_str("[groups]\nrun = true\nbad = 3\n").unwrap();
    assert_eq!(p.groups.len(), 1);
    assert!(group_visible(&p, "run", false) && group_visible(&p, "other", true) && !group_visible(&p, "other", false));
    assert!(group_visible(&p, ADDED_GROUP, false), "올린 명령 묶음은 늘 보인다");
}

// ── 오른쪽 끝 묶음·세그먼트·간격(2026-11-06) ────────────────────────────────

/// 오른쪽 끝 묶음: 늘어나는 빈 칸(`~`) 하나 뒤, 그 앞엔 구분선이 없다. 올린 명령 묶음은 왼쪽에 남는다. 오른쪽이 모두 숨으면 빈 칸도 없다.
#[test]
fn end_groups_go_after_a_single_spacer() {
    let ends: BTreeSet<SharedString> = [s("run")].into();
    let p = ToolbarPrefs::default();
    assert_eq!(show(&arrange_with(pieces(SPEC), &p, &ends)), "con.a | ds.a ds.b [pick] | tx.a ~ run.a run.b");
    let two: BTreeSet<SharedString> = [s("run"), s("console")].into();
    assert_eq!(show(&arrange_with(pieces(SPEC), &p, &two)), "ds.a ds.b [pick] | tx.a ~ con.a | run.a run.b", "오른쪽 묶음끼리는 구분선");
    let mut with_added = pieces(SPEC);
    with_added.push((s(ADDED_GROUP), u32::MAX / 2, Piece::Action(s("m.x"))));
    assert_eq!(show(&arrange_with(with_added, &p, &ends)), "con.a | ds.a ds.b [pick] | tx.a | m.x ~ run.a run.b", "올린 명령은 왼쪽");
    assert_eq!(show(&arrange_with(pieces(SPEC), &hidden(&["run.a", "run.b"]), &ends)), "con.a | ds.a ds.b [pick] | tx.a");
    assert_eq!(show(&arrange_with(pieces(SPEC), &p, &BTreeSet::new())), show(&arrange(pieces(SPEC), &p)), "오른쪽 묶음 없으면 예전 그대로");
    // 메뉴 줄도 같은 차례
    let rows = menu_rows_with(&items(SPEC), &p, FLAT_MENU_LIMIT, &ends);
    let ids: Vec<String> = rows.iter().filter_map(|r| if let MenuRow::Toggle(id) = r { Some(id.to_string()) } else { None }).collect();
    assert_eq!(ids, ["con.a", "ds.a", "ds.b", "tx.a", "run.a", "run.b"]);
}

/// 옛 설정(오른쪽 끝·세그먼트를 모르던 판)의 `[toolbar]`도 오류 없이 읽히고 그대로 지켜진다.
#[test]
fn old_toolbar_settings_still_apply_with_end_groups() {
    let p: ToolbarPrefs =
        toml_edit::de::from_str("hidden = [\"run.b\", \"future.x\"]\nadded = [\"m.x\"]\n[order]\n\"run.b\" = 5\n[groups]\nrun = true\n").unwrap();
    let ends: BTreeSet<SharedString> = [s("run")].into();
    assert_eq!(show(&arrange_with(pieces(SPEC), &p, &ends)), "con.a | ds.a ds.b [pick] | tx.a ~ run.a");
    assert_eq!(p.hidden, ["future.x", "run.b"], "모르는 ID 는 남긴다");
}

gpui_kit::actions!(toolbar_seg_test, [SegA, SegB, SegC, SegCycle, EndX]);

static SEG_MODE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn seg_mode() -> usize {
    SEG_MODE.load(std::sync::atomic::Ordering::SeqCst)
}

/// 세그먼트 항목(`tbseg.mode` = 칸 셋)과 단추 하나(`tbseg.end_x`)를 오른쪽 끝 묶음 `view` 에 둔다.
fn start_segments(cx: &mut TestAppContext) -> Harness {
    SEG_MODE.store(0, std::sync::atomic::Ordering::SeqCst);
    let h = start_with(cx, |_| {}, |reg| {
        use gpui_kit::assets::IconName as I;
        let is = |n: usize| move |_: &gpui::App| seg_mode() == n;
        reg.register(ActionSpec::new("tbseg.a", SegA).icon(I::FileText).checked(is(0)).hidden_in_palette()).unwrap();
        reg.register(ActionSpec::new("tbseg.b", SegB).icon(I::Columns2).checked(is(1)).hidden_in_palette()).unwrap();
        reg.register(ActionSpec::new("tbseg.c", SegC).icon(I::Eye).checked(is(2)).hidden_in_palette()).unwrap();
        reg.register(
            ActionSpec::new("tbseg.mode", SegCycle)
                .icon(I::Columns2)
                .toolbar_end("view", 900)
                .toolbar_segments(&["tbseg.a", "tbseg.b", "tbseg.c"])
                .hidden_in_palette(),
        )
        .unwrap();
        reg.register(ActionSpec::new("tbseg.end_x", EndX).icon(I::Sparkles).toolbar("view", 910).hidden_in_palette()).unwrap();
        // 메뉴 막대에 없는 명령도 사용자 지정 후보로(기본 도구 모음에서 뺀 명령을 다시 올릴 수 있게)
        reg.register(ActionSpec::new("tbseg.keyonly", SegCycle).icon(I::Printer).hidden_in_palette()).unwrap();
        reg.set_toolbar_candidate("tbseg.keyonly").unwrap();
    });
    cx.update(|cx| {
        fn set(n: usize, cx: &mut gpui::App) {
            SEG_MODE.store(n, std::sync::atomic::Ordering::SeqCst);
            cx.refresh_windows();
        }
        cx.on_action(|_: &SegA, cx| set(0, cx));
        cx.on_action(|_: &SegB, cx| set(1, cx));
        cx.on_action(|_: &SegC, cx| set(2, cx));
    });
    frame(cx, &h);
    h
}

/// 주 도구 모음 치수 실측(UI 13px, 배율 1): 줄 36 · 단추 24 · 단추 사이 4 · 구분선 1px, 좌우 여백 8(단추 끝 → 선 = 사이 4 + 8).
/// 세 앱 공통(셸)이다.
#[gpui::test]
fn main_toolbar_metrics_are_roomier(cx: &mut TestAppContext) {
    let h = start_in(cx, |_| {});
    let bar = bounds_of(cx, &h, "lumi-shell-toolbar").unwrap();
    assert!((bar.size.height.as_f32() - 36.0).abs() < 0.6, "줄 높이 36(아래 선 포함): {:?}", bar.size.height);
    let a = bounds_of(cx, &h, "lumi-tb-test.ds_a").unwrap();
    let b = bounds_of(cx, &h, "lumi-tb-test.ds_b").unwrap();
    for x in [a, b] {
        assert!((x.size.width.as_f32() - 24.0).abs() < 0.6 && (x.size.height.as_f32() - 24.0).abs() < 0.6, "단추 24 정사각: {x:?}");
        assert!(x.top() - bar.top() >= px(5.4), "단추 위 여유 6: {x:?} / {bar:?}");
    }
    assert!(((b.left() - a.right()).as_f32() - 4.0).abs() < 0.6, "단추 사이 4: {:?}", b.left() - a.right());
    let sep = bounds_of(cx, &h, "lumi-tb-sep-1").unwrap();
    let run = bounds_of(cx, &h, "lumi-tb-test.run_a").unwrap();
    assert!(((sep.left() - b.right()).as_f32() - 12.0).abs() < 0.6, "단추 → 구분선 = 4 + 8: {:?}", sep.left() - b.right());
    assert!(((run.left() - sep.right()).as_f32() - 12.0).abs() < 0.6, "구분선 → 단추 = 8 + 4: {:?}", run.left() - sep.right());
    assert!((sep.size.height.as_f32() - 18.0).abs() < 0.6, "구분선 길이 = 줄의 50%: {:?}", sep.size.height);
    let con = bounds_of(cx, &h, "lumi-tb-test.con_a").unwrap();
    assert!(((con.left() - bar.left()).as_f32() - 8.0).abs() < 0.6, "왼쪽 여백 pad_x 8: {con:?}");
    eprintln!("toolbar bar={bar:?} a={a:?} b={b:?} sep={sep:?} run={run:?}");
}

/// 세그먼트: 칸 셋이 붙어 있고(칸 사이 틈 0), 고른 칸만 `selection.active` 바탕, 누르면 그 명령 → 고름이 옮겨 간다.
/// 오른쪽 끝 묶음은 줄 오른쪽 끝에 붙고, 좁은 창에서는 왼쪽 단추부터 `»`로 넘친다(세그먼트는 남는다).
/// 사용자 지정 메뉴에서는 세그먼트가 한 항목으로 켜고 꺼진다.
#[gpui::test]
fn end_group_segments_select_and_stay_on_narrow_windows(cx: &mut TestAppContext) {
    let h = start_segments(cx);
    let cand = cx.read(|cx| candidates(cx).into_iter().find(|c| c.id.as_ref() == "tbseg.keyonly"));
    assert!(cand.is_some_and(|c| c.menu.is_none() && c.default.is_none()), "메뉴 없는 후보");
    cx.update(|cx| toggle(cx, "tbseg.keyonly"));
    assert!(has(cx, &h, "lumi-tb-tbseg.keyonly"), "다시 올리면 단추");
    cx.update(|cx| toggle(cx, "tbseg.keyonly"));
    let bar = bounds_of(cx, &h, "lumi-shell-toolbar").unwrap();
    let seg = bounds_of(cx, &h, "lumi-tb-tbseg.mode").expect("세그먼트");
    let end_x = bounds_of(cx, &h, "lumi-tb-tbseg.end_x").expect("오른쪽 단추");
    assert!(((bar.right() - end_x.right()).as_f32() - 8.0).abs() < 0.6, "오른쪽 끝(여백 8): {end_x:?} / {bar:?}");
    assert!(((end_x.left() - seg.right()).as_f32() - 4.0).abs() < 0.6, "세그먼트 → 단추 사이 4");
    let tx = bounds_of(cx, &h, "lumi-tb-test.tx_a").unwrap();
    assert!(seg.left() - tx.right() > px(100.), "가운데는 늘어나는 빈 칸");
    assert_eq!(seps(cx, &h), 3, "빈 칸 앞에는 구분선이 없다(왼쪽 묶음 사이 셋뿐)");
    let cells: Vec<Bounds<Pixels>> =
        ["a", "b", "c"].iter().map(|c| bounds_of(cx, &h, &format!("lumi-tb-tbseg.mode-tbseg.{c}")).expect("칸")).collect();
    for c in &cells {
        assert!((c.size.width.as_f32() - 24.0).abs() < 0.6, "칸 24: {c:?}");
        assert!(c.top() >= seg.top() && c.bottom() <= seg.bottom());
    }
    assert!((cells[1].left() - cells[0].right()).abs() < px(0.6) && (cells[2].left() - cells[1].right()).abs() < px(0.6), "칸이 붙어 있다");
    assert!((seg.size.height.as_f32() - 28.0).abs() < 0.6, "세그먼트 = 칸 24 + 테두리·안쪽 여백 4: {seg:?}");
    assert!(seg.top() >= bar.top() && seg.bottom() <= bar.bottom());
    eprintln!("segments seg={seg:?} cells={cells:?} end_x={end_x:?}");

    let filled = |cx: &mut TestAppContext, h: &Harness| -> Vec<usize> {
        frame(cx, h);
        let cells = cells.clone();
        cx.update_window(h.window, move |_, window, cx| {
            let want = lumi_theme::hsla(lumi_theme::tokens(crate::current_theme(cx)).semantic.selection.active);
            let scale = window.scale_factor();
            let quads = window.rendered_quads();
            cells
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    quads.iter().any(|q| {
                        q.background.as_solid().is_some_and(|bg| (bg.h - want.h).abs() < 0.01 && (bg.l - want.l).abs() < 0.01 && bg.a > 0.99)
                            && (q.bounds.origin.x.0 - c.origin.x.as_f32() * scale).abs() < 1.0
                            && (q.bounds.size.width.0 - c.size.width.as_f32() * scale).abs() < 1.0
                    })
                })
                .map(|(i, _)| i)
                .collect()
        })
        .unwrap()
    };
    assert_eq!(filled(cx, &h), [0], "처음 = 첫 칸만 채움");
    click(cx, &h, "lumi-tb-tbseg.mode-tbseg.c");
    assert_eq!(seg_mode(), 2, "누르면 그 칸 명령");
    assert_eq!(filled(cx, &h), [2], "고름이 옮겨 간다");
    click(cx, &h, "lumi-tb-tbseg.mode-tbseg.b");
    assert_eq!(filled(cx, &h), [1]);

    // 좁은 창: 왼쪽 단추부터 넘치고 오른쪽 끝 묶음은 남는다
    VisualTestContext::from_window(h.window, cx).simulate_resize(size(px(260.), px(700.)));
    frame(cx, &h);
    assert!(has(cx, &h, "lumi-tb-overflow"), "넘침 단추");
    assert!(has(cx, &h, "lumi-tb-tbseg.mode") && has(cx, &h, "lumi-tb-tbseg.end_x"), "오른쪽 끝 묶음은 남는다");
    assert!(!visible(cx, &h).contains(&"test.tx_a"), "왼쪽 끝 단추가 먼저 넘친다");
    let chevron = bounds_of(cx, &h, "lumi-tb-overflow").unwrap();
    let seg = bounds_of(cx, &h, "lumi-tb-tbseg.mode").unwrap();
    let bar = bounds_of(cx, &h, "lumi-shell-toolbar").unwrap();
    assert!(chevron.right() <= seg.left() + px(0.5), "넘침 단추는 오른쪽 묶음 앞");
    assert!(seg.right() <= bar.right(), "세그먼트가 잘리지 않는다");
    VisualTestContext::from_window(h.window, cx).simulate_resize(size(px(1000.), px(700.)));
    frame(cx, &h);

    // 사용자 지정: 세그먼트는 한 항목(`tbseg.mode`)으로 켜고 끈다
    let bar = bounds_of(cx, &h, "lumi-shell-toolbar").unwrap();
    right_click(cx, &h, gpui::point(bar.center().x, bar.center().y));
    assert!(menu_open(cx));
    assert!(has(cx, &h, "lumi-tb-menu-check-tbseg.mode"), "세그먼트 항목 체크");
    assert!(!has(cx, &h, "lumi-tb-menu-tbseg.a"), "칸 명령은 따로 항목이 아니다");
    click(cx, &h, "lumi-tb-menu-tbseg.mode");
    assert!(!has(cx, &h, "lumi-tb-tbseg.mode"), "끄면 세그먼트가 사라진다");
    assert_eq!(toolbar_prefs(cx).hidden, ["tbseg.mode"]);
    assert!(has(cx, &h, "lumi-tb-tbseg.end_x"), "같은 묶음 다른 단추는 그대로");
    click(cx, &h, "lumi-tb-menu-tbseg.mode");
    assert!(has(cx, &h, "lumi-tb-tbseg.mode"));
}

// ── 활동 바 후보 규칙·편집기 도구 모음(2026-11-07) ──────────────────────────

/// 활동 바에는 개발자가 지정한 명령(`ActionSpec::activity`)만 나온다(2026-11-09 사용자 결정): 후보도 그것뿐이고, 사용자가 다른 명령을
/// 올리려 해도(`toggle_in`) 설정에 쓰지 않으며, 예전 설정의 `[activitybar] added` 는 바·목록에 보이지 않고 [기본값으로]에서 정리된다.
#[gpui::test]
fn activity_bar_shows_only_developer_specified_commands(cx: &mut TestAppContext) {
    let _h = start_in(cx, |_| {});
    let cand_ids = |cx: &mut TestAppContext| -> Vec<String> {
        cx.read(|cx| crate::activity_bar::activity_candidates(cx).iter().map(|c| c.id.to_string()).collect())
    };
    let quick = |cx: &mut TestAppContext| -> Vec<String> {
        cx.read(|cx| crate::activity_bar::quick_items(cx).iter().map(|c| c.to_string()).collect())
    };
    assert!(!cand_ids(cx).iter().any(|x| x == "tbtest.extra_a"), "개발자가 지정하지 않은 명령은 후보가 아니다");
    // 올려 보아도 아무 일 없다
    cx.update(|cx| crate::toolbar_custom::toggle_in(cx, "tbtest.extra_a", Target::Activity));
    assert!(cx.read(|cx| crate::shell_prefs(cx).activity.is_default()), "설정에도 쓰지 않는다");
    assert!(quick(cx).is_empty());
    // 예전 설정에 올려 둔 값은 보이지 않지만 지우지 않는다(기본값으로 되돌려도)
    cx.update(|cx| crate::prefs::update_shell_prefs(cx, |p| p.activity.added = vec!["tbtest.extra_a".into()]));
    assert!(quick(cx).is_empty(), "예전 `added` 는 활동 바에 보이지 않는다");
    assert!(!cx.read(|cx| is_shown_in(cx, "tbtest.extra_a", Target::Activity)));
    let rows: Vec<String> =
        cx.read(|cx| crate::activity_bar::list_rows(cx, &crate::shell_prefs(cx).activity.clone()).iter().map(|(_, id)| id.to_string()).collect());
    assert!(!rows.iter().any(|x| x == "tbtest.extra_a"), "대화상자 목록에도 없다");
    assert_eq!(cx.read(|cx| crate::shell_prefs(cx).activity.added.clone()), ["tbtest.extra_a"], "읽기만 하고 지우지는 않는다");
    // 기본값으로 되돌리면 쓸 수 없게 된 예전 값은 정리된다
    cx.update(|cx| crate::activity_bar::reset(cx));
    assert!(cx.read(|cx| crate::shell_prefs(cx).activity.added.is_empty()), "기본값으로 = 예전 `added` 정리");
}

/// 편집기 도구 모음 배치: 꺼진 묶음은 단추째·구분선째 빠지고, 숨긴 단추·묶음 안 순서·올린 명령(맨 뒤)이 반영된다.
#[test]
fn editor_slots_follow_groups_hidden_order_and_added() {
    let cands = vec![
        cand("f.bold", Some("format"), &[1, 100], Some(("format", 1000))),
        cand("f.italic", Some("format"), &[1, 110], Some(("format", 1010))),
        cand("t.edit", Some("table"), &[2, 100], Some(("table", 2000))),
        cand("i.img", Some("insert"), &[3, 100], Some(("insert", 3000))),
        cand("i.link", Some("insert"), &[3, 110], Some(("insert", 3010))),
        cand("x.extra", Some("tools"), &[4, 100], None),
    ];
    let show = |slots: Vec<Slot<()>>| -> String {
        slots
            .iter()
            .map(|x| match x {
                Slot::Action(id) => id.to_string(),
                _ => "|".into(),
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    let all = ToolbarPrefs::default();
    assert_eq!(show(editor_slots(&cands, &all, |_| true)), "f.bold f.italic | t.edit | i.img i.link");
    assert_eq!(show(editor_slots(&cands, &all, |g| g != "table")), "f.bold f.italic | i.img i.link", "꺼진 묶음");
    let mut p = ToolbarPrefs { hidden: vec!["f.bold".into()], added: vec!["x.extra".into()], ..Default::default() };
    p.order.insert("i.link".into(), 1);
    assert_eq!(show(editor_slots(&cands, &p, |g| g != "table")), "f.italic | i.link i.img | x.extra");
}
