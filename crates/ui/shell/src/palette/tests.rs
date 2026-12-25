//! 명령 팔레트 시험: 목록 짜기(최근·기능별·이름순·일치도·초성·흐림), 설정 왕복, 화면(정렬 칩·Tab·실행 기록).

use gpui::{AnyWindowHandle, Bounds, Pixels, TestAppContext, VisualTestContext, px, size};
use gpui_kit::{AppContext as _, Context, IntoElement, Render, Styled as _, Window, div};
use serde::{Deserialize, Serialize};

use super::model::{Candidate, Headings, Section, arrange};
use super::prefs::{MAX_RECENT, PalettePrefs, PaletteSort};
use crate::prefs::{HasShellPrefs, ShellPrefs};
use crate::{ActionRegistry, ActionSpec, ShellConfig, WorkbenchParts};

fn cand(id: &str, title: &str, cat: &str, group: usize, order: u32) -> Candidate {
    Candidate {
        id: id.into(),
        title: title.into(),
        category: cat.into(),
        group_rank: group,
        menu_key: vec![order],
        keys: Vec::new(),
        enabled: true,
    }
}

/// 편집(0)·보기(1)·기타 메뉴의 후보.
fn sample() -> Vec<Candidate> {
    let mut v = vec![
        cand("edit.paste", "붙여넣기", "편집", 0, 300),
        cand("edit.copy", "복사", "편집", 0, 200),
        cand("edit.cut", "잘라내기", "편집", 0, 100),
        cand("file.open", "파일 열기", "파일", 0, 100),
        cand("view.zoom_in", "확대", "보기", 1, 100),
        cand("view.palette", "명령 팔레트", "보기", 1, 50),
        cand("misc.reload", "다시 불러오기", "기타", usize::MAX, 0),
    ];
    // 파일 메뉴는 편집보다 앞(묶음 차례 0, 편집 1, 보기 2)
    v[3].group_rank = 0;
    for c in v.iter_mut().filter(|c| c.category == "편집") {
        c.group_rank = 1;
    }
    for c in v.iter_mut().filter(|c| c.category == "보기") {
        c.group_rank = 2;
    }
    v[6].menu_key = Vec::new();
    v[1].keys = vec!["ctrl-c".into(), "Ctrl+C".into()];
    v[0].keys = vec!["ctrl-v".into(), "Ctrl+V".into()];
    v
}

const H: Headings<'static> = Headings { recent: "최근 사용" };

fn ids(cands: &[Candidate], s: &Section) -> Vec<String> {
    s.rows.iter().map(|r| cands[r.cand].id.clone()).collect()
}

fn heads(secs: &[Section]) -> Vec<Option<String>> {
    secs.iter().map(|s| s.heading.clone()).collect()
}

#[test]
fn empty_query_recent_then_groups_in_menu_order() {
    let c = sample();
    let recent: Vec<String> = ["view.zoom_in", "gone.command", "edit.copy", "view.zoom_in"].iter().map(|s| s.to_string()).collect();
    let secs = arrange(&c, &recent, "", PaletteSort::Recommended, &H);
    assert_eq!(
        heads(&secs),
        [Some("최근 사용"), Some("파일"), Some("편집"), Some("보기"), Some("기타")].map(|s| s.map(String::from)),
        "최근 → 메뉴 차례 → 기타"
    );
    assert_eq!(ids(&c, &secs[0]), ["view.zoom_in", "edit.copy"], "지워진 ID 건너뜀·중복 없음");
    assert_eq!(ids(&c, &secs[2]), ["edit.cut", "edit.copy", "edit.paste"], "묶음 안은 메뉴 순서");
    assert_eq!(ids(&c, &secs[3]), ["view.palette", "view.zoom_in"]);
    // 기능별: 최근 묶음 없음
    let secs = arrange(&c, &recent, "", PaletteSort::Group, &H);
    assert_eq!(secs[0].heading.as_deref(), Some("파일"));
    // 최근이 없으면 묶음만
    let secs = arrange(&c, &[], "", PaletteSort::Recommended, &H);
    assert_eq!(secs[0].heading.as_deref(), Some("파일"));
}

#[test]
fn recent_section_is_capped() {
    let c: Vec<Candidate> = (0..20).map(|i| cand(&format!("a.c{i}"), &format!("명령 {i:02}"), "편집", 0, i)).collect();
    let recent: Vec<String> = (0..20).map(|i| format!("a.c{i}")).collect();
    let secs = arrange(&c, &recent, "", PaletteSort::Recommended, &H);
    assert_eq!(secs[0].rows.len(), MAX_RECENT);
}

#[test]
fn name_sort_is_flat_and_alphabetical() {
    let mut c = sample();
    c.push(cand("x.b", "Banana", "기타", usize::MAX, 0));
    c.push(cand("x.a", "apple", "기타", usize::MAX, 0));
    c[1].enabled = false; // 흐린 명령도 이름순에서는 제자리
    let secs = arrange(&c, &["edit.copy".into()], "", PaletteSort::Name, &H);
    assert_eq!(secs.len(), 1);
    assert!(secs[0].heading.is_none());
    let got = ids(&c, &secs[0]);
    assert_eq!(
        got,
        ["x.a", "x.b", "misc.reload", "view.palette", "edit.copy", "edit.paste", "edit.cut", "file.open", "view.zoom_in"],
        "ABC → 가나다(대소문자 무시)"
    );
}

#[test]
fn disabled_commands_sink_within_group_and_relevance() {
    let mut c = sample();
    c[2].enabled = false; // 잘라내기
    let secs = arrange(&c, &[], "", PaletteSort::Group, &H);
    let edit = secs.iter().find(|s| s.heading.as_deref() == Some("편집")).unwrap();
    assert_eq!(ids(&c, edit), ["edit.copy", "edit.paste", "edit.cut"], "흐린 명령은 묶음 끝");
    // 일치도: 쓸 수 있는 명령 뒤로
    c[2].title = "붙여넣기 특수".into();
    let secs = arrange(&c, &[], "붙여넣기", PaletteSort::Recommended, &H);
    assert_eq!(ids(&c, &secs[0])[..2], ["edit.paste", "edit.cut"]);
}

#[test]
fn initials_search() {
    let c = sample();
    let top = |q: &str| arrange(&c, &[], q, PaletteSort::Recommended, &H).first().map(|s| ids(&c, s)).unwrap_or_default();
    // 붙여넣기 = ㅂㅇㄴㄱ(앞에서 시작) > 다시 불러오기 = ㄷㅅㅂㄹㅇㄱ(가운데서 띄엄띄엄)
    assert_eq!(top("ㅂㄱ"), ["edit.paste", "misc.reload"]);
    assert_eq!(top("ㅍㅇ").first().map(String::as_str), Some("file.open"), "파일 열기 = 앞부분");
    assert_eq!(top("ㅁㄹ ㅍ"), ["view.palette"], "공백은 무시");
    assert!(top("ㅎㅎㅎ").is_empty());
    // 강조 = 초성이 맞은 글자
    let secs = arrange(&c, &[], "ㅂㄱ", PaletteSort::Recommended, &H);
    assert_eq!(secs[0].rows[0].highlights, vec![0, 3]);
}

#[test]
fn relevance_tiers_and_recent_tie_break() {
    let mut c = sample();
    // 이름 일치(복사) > 범주 일치(편집 묶음의 다른 명령)
    let secs = arrange(&c, &[], "편집", PaletteSort::Recommended, &H);
    assert_eq!(secs[0].rows.len(), 3, "범주로 찾기 = 편집 메뉴 명령 셋");
    c.push(cand("x.edit", "편집 모드", "보기", 2, 1));
    let secs = arrange(&c, &[], "편집", PaletteSort::Recommended, &H);
    assert_eq!(ids(&c, &secs[0])[0], "x.edit", "이름 일치가 범주 일치보다 앞");
    // 단축키 두 표기
    for q in ["ctrl-c", "Ctrl+C", "ctrl+c"] {
        let secs = arrange(&c, &[], q, PaletteSort::Recommended, &H);
        assert_eq!(ids(&c, &secs[0])[0], "edit.copy", "{q}");
    }
    // ID
    let secs = arrange(&c, &[], "zoom_in", PaletteSort::Recommended, &H);
    assert_eq!(ids(&c, &secs[0])[0], "view.zoom_in");
    // 같은 점수면 최근 사용한 것이 앞(범주 일치 셋은 같은 점수)
    let secs = arrange(&c, &["edit.paste".into()], "편집", PaletteSort::Recommended, &H);
    let got = ids(&c, &secs[0]);
    assert_eq!(&got[1..], ["edit.paste", "edit.copy", "edit.cut"], "{got:?}");
    // 기능별·이름순에서도 찾은 것만
    let secs = arrange(&c, &[], "ㅂㄱ", PaletteSort::Group, &H);
    assert_eq!(heads(&secs), [Some("편집".to_string()), Some("기타".to_string())]);
    let secs = arrange(&c, &[], "ㅂㄱ", PaletteSort::Name, &H);
    assert_eq!(ids(&c, &secs[0]), ["misc.reload", "edit.paste"], "이름순(다 < 붙)");
}

#[test]
fn english_acronym() {
    let c = vec![cand("app.command_palette", "Command Palette...", "View", 0, 1), cand("app.copy_path", "Copy Path of Panel", "View", 0, 2)];
    let secs = arrange(&c, &[], "cp", PaletteSort::Recommended, &H);
    assert_eq!(ids(&c, &secs[0])[0], "app.command_palette");
    assert_eq!(secs[0].rows[0].highlights, vec![0, 8]);
}

#[test]
fn prefs_record_dedupe_cap_and_roundtrip() {
    let mut p = PalettePrefs::default();
    assert!(p.is_default());
    for i in 0..12 {
        p.record(&format!("a.c{i}"));
    }
    p.record("a.c5");
    assert_eq!(p.recent.len(), MAX_RECENT);
    assert_eq!(p.recent[0], "a.c5");
    assert_eq!(p.recent.iter().filter(|r| *r == "a.c5").count(), 1);
    p.sort = PaletteSort::Group;
    let text = toml_edit::ser::to_string(&p).unwrap();
    assert!(text.contains("sort = \"group\""), "{text}");
    let back: PalettePrefs = toml_edit::de::from_str(&text).unwrap();
    assert_eq!(back, p);
    // 기본값은 아무것도 쓰지 않는다
    assert_eq!(toml_edit::ser::to_string(&PalettePrefs::default()).unwrap().trim(), "");
    // 망가진 값: 그 칸만 기본값
    let bad: PalettePrefs = toml_edit::de::from_str("sort = \"weird\"\nrecent = [\"a.b\", 3, \"a.b\", \"c.d\"]\n").unwrap();
    assert_eq!(bad.sort, PaletteSort::Recommended);
    assert_eq!(bad.recent, ["a.b", "c.d"]);
    assert_eq!(PaletteSort::Name.cycle(1), PaletteSort::Recommended);
    assert_eq!(PaletteSort::Recommended.cycle(-1), PaletteSort::Name);
}

/// 큰 레지스트리(명령 400개)에서 질의 한 글자마다 거르기 시간. `cargo test -p lumi-shell palette_filter_speed -- --ignored --nocapture`
#[test]
#[ignore]
fn palette_filter_speed() {
    let words = ["파일", "열기", "저장", "편집", "붙여넣기", "복사", "찾기", "바꾸기", "보기", "확대", "도구", "설정", "실행", "쿼리", "Export", "Format"];
    let c: Vec<Candidate> = (0..400)
        .map(|i| {
            let t = format!("{} {} {} {i}", words[i % 16], words[(i * 7) % 16], words[(i * 3 + 1) % 16]);
            let mut k = cand(&format!("cmd.c{i}"), &t, words[i % 9], i % 9, i as u32);
            k.keys = vec![format!("ctrl-alt-{}", (b'a' + (i % 26) as u8) as char)];
            k
        })
        .collect();
    let recent: Vec<String> = (0..8).map(|i| format!("cmd.c{i}")).collect();
    for q in ["", "ㅂ", "ㅂㄱ", "붙", "붙여", "붙여넣", "s", "sa", "sav", "ctrl", "Format"] {
        for sort in PaletteSort::ALL {
            let n = 20;
            let t = std::time::Instant::now();
            let mut rows = 0;
            for _ in 0..n {
                rows = arrange(&c, &recent, q, sort, &H).iter().map(|s| s.rows.len()).sum::<usize>();
            }
            let per = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
            println!("{q:>8} {sort:?}: {per:.2} ms ({rows} rows)");
        }
    }
}

// ── 화면 ──────────────────────────────────────────────────────────────────────

gpui_kit::actions!(palette_test, [PtPaste, PtLocked, PtOther]);

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
struct PtPrefs {
    #[serde(flatten)]
    shell: ShellPrefs,
}

impl lumi_settings::Settings for PtPrefs {
    const APP_ID: &'static str = "lumi-shell-palette-test";
    const SCHEMA_VERSION: u32 = 1;
}

impl HasShellPrefs for PtPrefs {
    fn shell(&self) -> &ShellPrefs {
        &self.shell
    }
    fn shell_mut(&mut self) -> &mut ShellPrefs {
        &mut self.shell
    }
}

struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

struct TempDir(std::path::PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 실행 횟수(붙여넣기).
#[derive(Default)]
struct Ran(usize);
impl gpui_kit::Global for Ran {}

struct Harness {
    window: AnyWindowHandle,
    _dir: TempDir,
}

const FTL: &str = "action-ptest-paste = 붙여넣기 시험\naction-ptest-locked = 잠긴 명령\naction-ptest-other = 메뉴 밖 명령\n";

fn start(cx: &mut TestAppContext) -> Harness {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("lumi-shell-palette-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (store, _) = lumi_settings::SettingsStore::<PtPrefs>::open_at(&dir);
    let window = cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
        let mut reg = ActionRegistry::new();
        crate::register_standard(&mut reg).unwrap();
        reg.register(ActionSpec::new("ptest.paste", PtPaste).key("ctrl-alt-b").menu(crate::actions::menus::EDIT, 300)).unwrap();
        reg.register(ActionSpec::new("ptest.locked", PtLocked).menu(crate::actions::menus::EDIT, 100).enabled_when(|_| false)).unwrap();
        reg.register(ActionSpec::new("ptest.other", PtOther)).unwrap();
        crate::init(cx, ShellConfig::new("PaletteTest", "0.0.0"), reg, Box::new(store)).unwrap();
        lumi_i18n::global().add_ftl("ko", "palette-test.ftl", FTL).unwrap();
        lumi_i18n::global().set_locale("ko").unwrap();
        cx.set_global(Ran::default());
        cx.on_action(|_: &PtPaste, cx| cx.global_mut::<Ran>().0 += 1);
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
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(1280.), px(900.)));
    let h = Harness { window, _dir: TempDir(dir) };
    frame(cx, &h);
    h
}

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

fn bounds(cx: &mut TestAppContext, h: &Harness, sel: &str) -> Option<Bounds<Pixels>> {
    frame(cx, h);
    VisualTestContext::from_window(h.window, cx).debug_bounds(Box::leak(sel.to_string().into_boxed_str()))
}

fn open(cx: &mut TestAppContext, h: &Harness) {
    cx.update(|cx| crate::dispatch(cx, "app.command_palette").unwrap());
    frame(cx, h);
}

fn sort(cx: &mut TestAppContext) -> PaletteSort {
    cx.read(|cx| crate::shell_prefs(cx).palette.sort)
}

fn recent(cx: &mut TestAppContext) -> Vec<String> {
    cx.read(|cx| crate::shell_prefs(cx).palette.recent.clone())
}

fn press(cx: &mut TestAppContext, h: &Harness, keys: &str) {
    VisualTestContext::from_window(h.window, cx).simulate_keystrokes(keys);
    frame(cx, h);
}

fn typed(cx: &mut TestAppContext, h: &Harness, text: &str) {
    VisualTestContext::from_window(h.window, cx).simulate_input(text);
    frame(cx, h);
}

/// 정렬 칩 셋이 보이고, Tab / Shift+Tab·칩 누르기로 바뀌며 설정에 남는다. 줄에는 범주 배지·키캡이 있고, 쓸 수 없는 명령은
/// 보이되 고를 수 없다. 초성으로 찾아 Enter 로 실행하면 최근 목록 맨 앞에 오고, 다시 열면 맨 위 `최근 사용` 묶음에 있다.
#[gpui::test]
fn palette_sort_chips_initials_and_recent(cx: &mut TestAppContext) {
    let h = start(cx);
    open(cx, &h);
    for s in PaletteSort::ALL {
        assert!(bounds(cx, &h, &format!("lumi-palette-sort-{}", s.key())).is_some(), "칩 {s:?}");
    }
    assert_eq!(sort(cx), PaletteSort::Recommended);
    // 빈 질의 기본 화면: 묶음 머리(최근 없음 → 기능별), 메뉴 밖 명령(기타)도 보인다
    assert!(bounds(cx, &h, "lumi-palette-row-ptest.locked").is_some(), "흐린 명령도 숨기지 않는다");
    // 편집 묶음 안: 쓸 수 있는 명령(붙여넣기 시험)이 흐린 명령(잠긴 명령, 메뉴 순서는 앞)보다 위
    let paste = bounds(cx, &h, "lumi-palette-row-ptest.paste").expect("붙여넣기 줄");
    let locked = bounds(cx, &h, "lumi-palette-row-ptest.locked").unwrap();
    assert!(paste.top() < locked.top(), "흐린 명령은 묶음 끝");
    // Tab = 다음 정렬, Shift+Tab = 이전
    press(cx, &h, "tab");
    assert_eq!(sort(cx), PaletteSort::Group);
    press(cx, &h, "tab");
    assert_eq!(sort(cx), PaletteSort::Name);
    press(cx, &h, "shift-tab");
    assert_eq!(sort(cx), PaletteSort::Group);
    // 칩 누르기
    let chip = bounds(cx, &h, "lumi-palette-sort-name").unwrap();
    VisualTestContext::from_window(h.window, cx).simulate_click(chip.center(), gpui::Modifiers::none());
    frame(cx, &h);
    assert_eq!(sort(cx), PaletteSort::Name);
    // 누른 뒤에도 입력란에 초점(바로 칠 수 있다)
    press(cx, &h, "tab");
    assert_eq!(sort(cx), PaletteSort::Recommended, "칩을 누른 뒤에도 Tab 이 팔레트로");
    // 초성으로 찾기 → Enter 실행 → 최근 기록
    typed(cx, &h, "ㅂㅇㄴㄱ ㅅㅎ");
    assert!(bounds(cx, &h, "lumi-palette-row-ptest.paste").is_some(), "초성으로 찾음");
    assert!(bounds(cx, &h, "lumi-palette-row-ptest.locked").is_none());
    press(cx, &h, "enter");
    assert_eq!(cx.read(|cx| cx.global::<Ran>().0), 1, "실행됨");
    assert_eq!(recent(cx), ["ptest.paste"]);
    // 다시 열면 맨 위(처음 고른 줄)가 최근 사용 묶음의 그 명령: 바로 Enter = 그 명령
    open(cx, &h);
    press(cx, &h, "enter");
    assert_eq!(cx.read(|cx| cx.global::<Ran>().0), 2, "최근 사용이 맨 위");
    open(cx, &h);
    // 단축키 글로 찾기(두 표기)
    typed(cx, &h, "ctrl+alt+b");
    assert!(bounds(cx, &h, "lumi-palette-row-ptest.paste").is_some(), "단축키로 찾음");
    press(cx, &h, "escape");
    press(cx, &h, "escape");
}

/// 설정 파일 왕복: `[palette]` 절로 저장되고 다시 읽힌다.
#[test]
fn palette_section_roundtrips_through_config_file() {
    let dir = std::env::temp_dir().join(format!("lumi-shell-palette-cfg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    {
        let (mut store, _) = lumi_settings::SettingsStore::<PtPrefs>::open_at(&dir);
        store.update(|p| {
            p.shell.palette.sort = PaletteSort::Name;
            p.shell.palette.record("a.one");
            p.shell.palette.record("a.two");
        });
        store.flush().unwrap();
    }
    let text = std::fs::read_to_string(dir.join("config.toml")).unwrap();
    assert!(text.contains("[palette]"), "{text}");
    let (store, report) = lumi_settings::SettingsStore::<PtPrefs>::open_at(&dir);
    assert!(!report.has_problems(), "{report:?}");
    assert_eq!(store.get().shell.palette.sort, PaletteSort::Name);
    assert_eq!(store.get().shell.palette.recent, ["a.two", "a.one"]);
    let _ = std::fs::remove_dir_all(&dir);
}
