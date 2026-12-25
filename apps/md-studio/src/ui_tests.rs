//! 앱 UI 시험: 실제 앱(`crate::launch`)을 GPUI 시험 문맥(`TestAppContext`)의 머리 없는 창에 띄우고 명령·키 입력을
//! 흉내 낸다. 실제 키보드·마우스·다른 창은 건드리지 않는다(PostMessage·SendInput 없음). 방식은 SQLStudio `ui_tests`와 같다.
//!
//! 격리: 설정은 시험마다 임시 폴더(`SettingsStore::open_at`), 데이터 폴더(세션·북마크·잠금)는 프로세스 임시 폴더
//! (`MDSTUDIO_DATA_DIR`), 키 저장소 서비스는 `MDStudio-uitest`, 단일 실행은 끔. 사람의 `%APPDATA%\MDStudio`·
//! `%LOCALAPPDATA%\MDStudio`·키 저장소 `MDStudio` 항목은 건드리지 않는다.
//!
//! 안정화(SQLStudio docs/24 'UI 시험 안정화'와 같은 규칙): 움직임 끔(`set_reduce_motion`), 문구 카탈로그는 프로세스에서 한 번,
//! 기다림은 `wait_until`(시험 시계를 돌리며 조건이 될 때까지).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Once;
use std::time::{Duration, Instant};

use gpui::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use lumi_settings::SettingsStore;

use crate::area::{AreaHandle, DocArea};
use crate::tab::MdTab;
use crate::{Boot, Prefs, build_registry, launch};

mod a6;
mod bookmark_gutter;
mod tab_scroll;
mod external_drop;
mod region_menu;
mod spot_menu;
mod minimap_close;
mod fold_kinds;
mod catalogs;
mod export_dialog;
mod g9;
mod j10;
// 11차 감사 보강(찾기 갈래·여는 중·암호 HWPX·MCP 확인·탭 메뉴·미리보기 표)
mod k11;
mod chat_find;
mod ai_settings;
// Store 정책 7.20 보강(AI): 부적절한 응답 신고·HTTP 전송 고지와 철회·저장된 키 모두 삭제
mod ai_policy;
// 설치된 AI CLI 자동 연결(시작 때 배경 찾기·우선순위·사용자 선택 보존·빈 상태 [AI 설정])
mod ai_autodetect;
// Store 정책 10.7: 첫 출시는 한국어만(언어 버튼·명령 감춤)
mod release_locale;
mod dialogs;
mod flows;
mod keymap;
// 설정 > 단축키 쪽(가상화 목록·찾기·키 지정)
mod keymap_page;
mod menus;
mod menu_enabled;
// 발견성: 편집 > 줄·선택 ▸, 열 블록 선택 모드, 도움말 제스처 구역
mod discoverability;
mod reentry;
mod strings;
mod b6;
mod c7;
mod manual;
mod manual_md;
mod manual_text;
mod delphi_parity;
mod p15;
mod settings_txn;
mod font_pick;
// 16차: 실행 시험 없던 명령 6개
mod q16;
mod perf;
mod review_fixes;
mod big_doc;
mod big_parse;
mod chat_scenarios;
// 편집기 본문 펜스 코드 색(문법 없는 언어)
mod fence_colors;
mod view_modes;
// 실시간 미리보기(2026-11-08 부활): 표기 감추기·구간 파싱·위젯·편집기만 보기 판정
mod view5b;
// 원문 편집기 이모지(VS16·ZWJ·키캡을 이모지 글꼴로, 2026-11-19 docs/99 「편집기 이모지」)
mod editor_emoji;
mod live_window;
mod live_view6;
mod live_widgets;
// 마우스를 올리면 뜨는 단추(표·코드 블록, 실시간 미리보기·미리보기 창): 단추까지 가는 동안 계속 보이는지(2026-11-08)
mod floating_buttons;
mod context_bar_table;
// 실시간 미리보기 원본 동작 맞춤(2026-11-08): 스위치 하나·표 위젯 모양·감출 표기 목록
mod live_parity;
mod preview_window;
mod preview_syntax;
mod preview_tables;
mod explorer_vscode;
mod open_import;
mod main_toolbar;
mod editor_toolbar_custom;
mod outline_fold;
mod outline_links;
mod doc_link;
mod outline_problems;
// 탐색기·목차의 잘린 이름 툴팁(lumi_shell::trunc_tip)
mod trunc_tooltip;
mod quick_fix;
// 아래 도크 터미널(실제 ConPTY/openpty)
mod terminal_panel;
mod scripts_easy;
// 표 편집 창 = 그리드(lumi-grid)
mod table_grid;
// TextBundle·TextPack 열기·저장·다른 이름 저장·내보내기
mod textbundle;
// MCP 검토(2026-11-08): 기한 지난 확인·읽기 전용·docx·사본 즉시 갱신·변환 열기·앱 도구 시험
mod mcp_review;
mod preview_font;
mod link_hover;
mod agent_tools;
mod mouse_only;
mod scripts_host;
mod doc_kinds;
// 큰 문서 배경 저장·텍스트팩 바깥 변경 감시(2026-11-13)
mod save_watch;
// UTF-8 이 아닌 문서를 저장하면 UTF-8 로 바뀐다는 알림(2026-11-16)
mod save_encoding;
// 홈 탭(2026-11-14)
mod home;
// 첫 실행 배치: 탐색기 240·AI 채팅 열림(2026-11-20)
mod first_layout;
// 플러그인 저장소·이벤트·작업 폴더 쓰기·.lumiplugin(2026-11-14)
mod plugin_extras;
// 「새 플러그인」 대화상자(2026-11-14)
mod plugin_new;
// 플러그인 템플릿·스니펫 기능(template.* · snippet.insert, 2026-11-20)
mod plugin_templates;
// .lumiplugin 파일 연결·시작 인자·둘째 실행(2026-11-14)
mod plugin_assoc;
// 자료 묶음(.lumiplugin kind = pack, 2026-11-14)
mod data_packs;
// 템플릿으로 새 문서 + 템플릿 매니저 한 창(2026-11-14)
mod template_window;
// OS 열기 관문(docs/93 H1·H2, 2026-11-15)
mod safe_open;
mod programs;
// 시험 체계(docs/92): 명령 덮임 검사·대응표 생성·자료 시나리오 실행기
mod coverage;
mod scenario;
// 설명서 「따라하기」: 쪽 ↔ 시나리오 짝 검사·연습 파일 링크·홈 카드(docs/100)
mod tutorials;
// 따라하기 45-tut-agents: 예제 요청을 실제 MCP 클라이언트처럼 HTTP 로 보내 결과 확인(docs/100 11.3)
mod tutorial_agents;

static PROCESS: Once = Once::new();

thread_local! {
    /// 이 시험(스레드)의 데이터 폴더. GPUI 시험은 앞쪽 작업과 시험 실행기 배경 작업을 모두 시험 스레드에서 돌린다.
    static DATA_DIR: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// `crate::data_dir()` 가 시험 중에 먼저 보는 값.
pub(crate) fn thread_data_dir() -> Option<PathBuf> {
    DATA_DIR.with(|d| d.borrow().clone())
}

/// 프로세스 전역 데이터 폴더(시험 프로세스가 끝나면 OS 임시 폴더 정리에 맡긴다 — 시험마다 지우면 병렬 시험의 잠금 파일과 부딪친다).
fn process_data_dir() -> PathBuf {
    std::env::temp_dir().join(format!("mdstudio-uitest-{}", std::process::id()))
}

/// 띄운 앱 하나.
pub(super) struct Harness {
    pub window: AnyWindowHandle,
    /// 키 입력이 일으킨 액션 이름(`observe_keystrokes`).
    pub actions: Rc<RefCell<Vec<String>>>,
    pub dir: tempfile::TempDir,
}

impl Harness {
    /// 시험용 작업 폴더(설정 폴더와 같은 임시 폴더 아래 `work`).
    pub fn work(&self) -> PathBuf {
        let w = self.dir.path().join("work");
        std::fs::create_dir_all(&w).unwrap();
        w
    }
}

fn process_setup() {
    PROCESS.call_once(|| {
        // SAFETY: 시험 프로세스 시작 직후 한 번. 이 변수들은 앱의 저장 경로·키 저장소 서비스·단일 실행 판단만 읽는다.
        unsafe {
            std::env::set_var("MDSTUDIO_DATA_DIR", process_data_dir());
            std::env::set_var("MDSTUDIO_KEYRING_SERVICE", "MDStudio-uitest");
            std::env::set_var("MDSTUDIO_NO_SINGLE_INSTANCE", "1");
            std::env::remove_var("MDSTUDIO_CONFIG_DIR");
        }
        crate::load_catalogs().expect("문구 카탈로그");
        // 셸 공통 문구(메뉴 막대 파일·편집·보기·도움말 접근 키 등)는 앱을 띄울 때(`lumi_shell::init`) 실린다 — 앱을 띄우지 않는
        // 시험(레지스트리만 보는 시험)이 단독으로 돌아도 같은 문구를 보게 여기서도 싣는다(같은 파일을 다시 실어도 된다).
        for (locale, name, text) in lumi_shell::SHELL_CATALOGS {
            lumi_i18n::global().add_ftl(locale, name, text).expect("셸 문구 카탈로그");
        }
        // gpui-component 내장 문구 언어(프로세스 전역)는 여기서 한 번 — 시험 스레드는 문구 언어를 스레드에 걸어 두므로
        // (`start_with_paths`) 앱 시작·언어 전환이 이 전역 값을 바꾸지 않는다
        gpui_kit::component::set_locale(lumi_i18n::DEFAULT_LOCALE);
    });
}

pub(super) fn start(cx: &mut TestAppContext) -> Harness {
    start_with(cx, |_| {})
}

/// [`start`]과 같고, 띄우기 전에 설정을 고칠 수 있다.
pub(super) fn start_with(cx: &mut TestAppContext, prepare: impl FnOnce(&mut Prefs)) -> Harness {
    start_with_paths(cx, Vec::new(), prepare)
}

/// [`start_with`]과 같고, 시작 인자(파일 경로 — 탐색기에서 두 번 클릭)를 준다.
pub(super) fn start_with_paths(cx: &mut TestAppContext, paths: Vec<PathBuf>, prepare: impl FnOnce(&mut Prefs)) -> Harness {
    process_setup();
    cx.executor().allow_parking();
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    DATA_DIR.with(|d| *d.borrow_mut() = Some(data));
    let (mut store, _) = SettingsStore::<Prefs>::open_at(dir.path());
    store.update(|p| {
        lumi_shell::HasShellPrefs::shell_mut(p).appearance.language = "ko".into();
        p.workspace.single_instance = false;
        p.workspace.autosave_secs = 0;
        // 홈 탭은 끈다: 대부분의 시험이 「빈 새 문서 하나로 시작」을 전제로 한다(홈 탭 시험 `home.rs` 는 켜고 띄운다)
        p.home.open_at_start = false;
        prepare(p);
    });
    // 문구 언어를 이 시험 스레드에 건다. 언어는 프로세스 전역이라, 나란히 도는 시험 하나가 언어를 바꾸면(시나리오 win-03 의
    // 「언어 → English」) 다른 시험의 메뉴·버튼 글과 폭이 바뀌어 클릭이 빗나가고(tut-45 [복사]) 문구 확인이 틀렸고, 반대로 다른
    // 시험이 앱을 띄우며 한국어로 되돌려 win-03 이 틀렸다(docs/104 3.1절). 걸어 두면 앱의 언어 전환(`lumi_shell::set_language`)도
    // 이 스레드 언어만 바꾼다(`lumi_i18n::I18n::set_locale`). 시험이 먼저 걸어 둔 언어는 그대로 둔다.
    if !lumi_i18n::thread_locale_pinned() {
        lumi_i18n::set_thread_locale(Some(lumi_i18n::DEFAULT_LOCALE));
    }
    let boot = Boot { registry: build_registry().unwrap(), store, paths, clean_start: true, uri_line: 0, flags: Default::default() };
    let window = cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
        launch(cx, boot).expect("앱 띄우기")
    });
    cx.run_until_parked();
    let actions = Rc::new(RefCell::new(Vec::new()));
    let rec = actions.clone();
    cx.update(|cx| {
        cx.observe_keystrokes(move |ev, _, _| {
            if let Some(a) = &ev.action {
                rec.borrow_mut().push(a.name().to_string());
            }
        })
        .detach()
    });
    let h = Harness { window, actions, dir };
    frame(cx, &h);
    h
}

/// 띄운 앱의 목차 도구 창(앱마다 하나 — 전역에 약한 참조로 둔다).
struct OutlineRef(gpui::WeakEntity<crate::outline::OutlinePanel>);
impl gpui::Global for OutlineRef {}

pub(crate) fn remember_outline(panel: &Entity<crate::outline::OutlinePanel>, cx: &mut gpui::App) {
    cx.set_global(OutlineRef(panel.downgrade()));
}

pub(super) fn outline(cx: &mut TestAppContext) -> Entity<crate::outline::OutlinePanel> {
    cx.read(|cx| cx.try_global::<OutlineRef>().and_then(|o| o.0.upgrade())).expect("목차 도구 창")
}

/// 한 화면을 그린다(요소 위치·키 문맥 더미가 최신이 된다).
pub(super) fn frame(cx: &mut TestAppContext, h: &Harness) {
    cx.update_window(h.window, |_, window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// 대화상자 닫힘 애니메이션(지연 닫기)·디바운스까지 끝낸다.
pub(super) fn settle(cx: &mut TestAppContext, h: &Harness) {
    cx.executor().advance_clock(Duration::from_millis(500));
    frame(cx, h);
}

/// 조건이 될 때까지 시험 시계를 돌린다(배경 스레드 작업·GPUI 타이머).
pub(super) fn wait_until(cx: &mut TestAppContext, what: &str, mut done: impl FnMut(&mut TestAppContext) -> bool) {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        cx.executor().advance_clock(Duration::from_millis(50));
        if start.elapsed() > Duration::from_secs(30) {
            panic!("시간 초과: {what}");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// ID 로 명령을 실행한다(메뉴·팔레트와 같은 경로: `lumi_shell::dispatch`).
pub(super) fn run_command(cx: &mut TestAppContext, h: &Harness, id: &str) {
    cx.update(|cx| lumi_shell::dispatch(cx, id).unwrap_or_else(|e| panic!("{id}: {e}")));
    frame(cx, h);
}

/// AI 채팅 도구 창을 보이고 고른다(이미 보이면 그대로). 첫 실행에 열려 있어(2026-11-20) 토글 명령은 닫아 버린다.
pub(super) fn show_ai_chat(cx: &mut TestAppContext, h: &Harness) {
    cx.update(|cx| lumi_shell::show_tool(cx, crate::ext::ai_chat::CHAT_TAB));
    frame(cx, h);
}

/// 키를 누르고(공백으로 나눈 여러 타) 일어난 액션 이름들을 돌려준다.
pub(super) fn press(cx: &mut TestAppContext, h: &Harness, keys: &str) -> Vec<String> {
    h.actions.borrow_mut().clear();
    cx.simulate_keystrokes(h.window, keys);
    frame(cx, h);
    h.actions.borrow().clone()
}

/// 명령의 이 OS 지금 키(첫째, 표준 표기). 시험이 Windows 키(`ctrl-…`)를 박지 않게 앱과 같은 키 표에서 찾는다(맥은 ⌘).
pub(super) fn cmd_key(cx: &mut TestAppContext, id: &str) -> String {
    cx.read(|cx| lumi_shell::keymap::current_keystrokes(cx, id)).into_iter().next().unwrap_or_else(|| panic!("{id}: 단축키 없음"))
}

/// 명령의 이 OS 지금 키를 누른다([`cmd_key`] + [`press`]).
pub(super) fn press_cmd(cx: &mut TestAppContext, h: &Harness, id: &str) -> Vec<String> {
    let k = cmd_key(cx, id);
    press(cx, h, &k)
}

/// 키 표시(`Ctrl+B` / 맥 `⌘B`) — 도움말·메뉴와 같은 표기.
pub(super) fn key_display(k: &str) -> String {
    lumi_shell::keymap::display(k)
}

pub(super) fn dialog_open(cx: &mut TestAppContext, h: &Harness) -> bool {
    cx.update_window(h.window, |_, window, cx| {
        use gpui_kit::component::WindowExt as _;
        window.has_active_dialog(cx)
    })
    .unwrap()
}

pub(super) fn close_dialog(cx: &mut TestAppContext, h: &Harness) {
    cx.update_window(h.window, |_, window, cx| {
        use gpui_kit::component::WindowExt as _;
        window.close_dialog(cx);
    })
    .unwrap();
    settle(cx, h);
}

pub(super) fn area(cx: &mut TestAppContext) -> Entity<DocArea> {
    cx.read(|cx| AreaHandle::get(cx).expect("탭 영역"))
}

pub(super) fn active_tab(cx: &mut TestAppContext) -> Entity<MdTab> {
    let a = area(cx);
    cx.read(|cx| a.read(cx).active_tab()).expect("지금 탭")
}

pub(super) fn tab_count(cx: &mut TestAppContext) -> usize {
    let a = area(cx);
    cx.read(|cx| a.read(cx).tabs().len())
}

/// 지금 탭의 (일하던 칸) 편집기.
pub(super) fn editor(cx: &mut TestAppContext) -> Entity<gpui_kit::component::input::EditorState> {
    let t = active_tab(cx);
    cx.read(|cx| t.read(cx).editor().clone())
}

pub(super) fn tab_dirty(cx: &mut TestAppContext) -> bool {
    let t = active_tab(cx);
    cx.read(|cx| t.read(cx).is_dirty())
}

pub(super) fn tab_title(cx: &mut TestAppContext) -> String {
    let t = active_tab(cx);
    cx.read(|cx| t.read(cx).title())
}

/// 지금 탭 편집기 글.
pub(super) fn text(cx: &mut TestAppContext) -> String {
    let t = active_tab(cx);
    cx.read(|cx| t.read(cx).editor().read(cx).value().to_string())
}

/// 지금 탭 편집기 글을 바꾸고 캐럿을 바이트 범위로 고른다.
pub(super) fn set_text(cx: &mut TestAppContext, h: &Harness, value: &str, select: std::ops::Range<usize>) {
    let t = active_tab(cx);
    let value = value.to_string();
    cx.update_window(h.window, |_, window, cx| {
        let editor = t.read(cx).editor().clone();
        editor.update(cx, |e, cx| {
            e.set_value(value, window, cx);
            e.set_selected_range(select, cx);
        });
    })
    .unwrap();
    frame(cx, h);
}

/// 지금 탭 편집기에 초점.
pub(super) fn focus_editor(cx: &mut TestAppContext, h: &Harness) {
    let t = active_tab(cx);
    cx.update_window(h.window, |_, window, cx| {
        let e = t.read(cx).editor().clone();
        e.update(cx, |e, cx| e.focus(window, cx));
    })
    .unwrap();
    frame(cx, h);
}

/// 메뉴 막대 모양: (메뉴 이름, [(항목 이름 — 하위 메뉴는 `[제목]` 뒤 두 칸 들여쓰기, 흐림)]).
pub(super) fn app_menus(cx: &mut TestAppContext) -> Vec<(String, Vec<(String, bool)>)> {
    fn items(m: &gpui::OwnedMenu, indent: &str, out: &mut Vec<(String, bool)>) {
        for i in &m.items {
            match i {
                gpui::OwnedMenuItem::Action { name, disabled, .. } => out.push((format!("{indent}{name}"), *disabled)),
                gpui::OwnedMenuItem::Separator => out.push((format!("{indent}---"), false)),
                gpui::OwnedMenuItem::Submenu(sub) => {
                    out.push((format!("{indent}[{}]", sub.name), false));
                    items(sub, &format!("{indent}  "), out);
                }
                _ => out.push(("?".into(), false)),
            }
        }
    }
    cx.read(|cx| {
        gpui_kit::component::GlobalState::global(cx)
            .app_menus()
            .iter()
            .map(|m| {
                let mut out = Vec::new();
                items(m, "", &mut out);
                (m.name.to_string(), out)
            })
            .collect()
    })
}

/// 팝업 묶음(문맥 메뉴) 모양. 흐림은 끝 ` ~`.
pub(super) fn popup_shape(cx: &mut TestAppContext, group: &str) -> Vec<String> {
    fn walk(entries: &[lumi_shell::PopupEntry], indent: &str, out: &mut Vec<String>) {
        for e in entries {
            match e {
                lumi_shell::PopupEntry::Separator => out.push(format!("{indent}---")),
                lumi_shell::PopupEntry::Action { title, disabled, .. } => out.push(format!("{indent}{title}{}", if *disabled { " ~" } else { "" })),
                lumi_shell::PopupEntry::Submenu { title, entries, .. } => {
                    out.push(format!("{indent}[{title}]"));
                    walk(entries, &format!("{indent}  "), out);
                }
            }
        }
    }
    cx.read(|cx| {
        let entries = lumi_shell::ActionRegistry::global(cx).popup_entries_with(group, lumi_i18n::global(), &|s| s.is_checked(cx), &|s| s.is_popup_enabled(cx), &|s| s.is_popup_visible(cx));
        let mut out = Vec::new();
        walk(&entries, "", &mut out);
        out
    })
}

/// 이름의 접근 키(`&X`, `&&`는 글자 &).
pub(super) fn access_key_of(name: &str) -> Option<char> {
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            match chars.next() {
                Some('&') => continue,
                Some(k) => return Some(k.to_ascii_uppercase()),
                None => return None,
            }
        }
    }
    None
}

/// 액션 이름(`md_studio::NewDocument` 꼴).
pub(super) fn action_name(id: &str) -> String {
    build_registry().unwrap().get(id).unwrap_or_else(|| panic!("{id}")).action().name().to_string()
}

/// 파일 내용(바이트).
pub(super) fn read_bytes(p: &Path) -> Vec<u8> {
    std::fs::read(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// `src/` 의 모든 .rs (시험 파일 제외): (상대 경로, 내용). 소스 검사 시험이 쓴다.
pub(super) fn dialogs_sources() -> Vec<(String, String)> {
    fn walk(dir: &Path, out: &mut Vec<(String, String)>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().is_some_and(|n| n == "ui_tests") {
                    continue;
                }
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") && p.file_name().is_some_and(|n| n != "ui_tests.rs") {
                out.push((p.strip_prefix(env!("CARGO_MANIFEST_DIR")).unwrap().display().to_string(), std::fs::read_to_string(&p).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut out);
    out.sort();
    out
}

/// 지금 문서를 임시 폴더의 파일로 만든다(경로가 있어야 하는 명령 — 그림 붙여넣기·내보내기 기본 폴더).
pub(super) fn save_to(cx: &mut TestAppContext, h: &Harness, name: &str, body: &str) -> PathBuf {
    let path = h.work().join(name);
    std::fs::write(&path, body).unwrap();
    let a = area(cx);
    let p = path.clone();
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![p], window, cx))).unwrap();
    frame(cx, h);
    path
}

/// 파일 끝 시험 모듈(`#[cfg(test)]` 다음 몇 줄 안에 `mod 이름`)부터를 뗀다.
pub(super) fn without_test_module(src: &str) -> &str {
    let mut from = 0;
    while let Some(i) = src[from..].find("#[cfg(test)]") {
        let at = from + i;
        let mut after = src[at..].lines().skip(1).take(3);
        if after.any(|l| l.trim_start().starts_with("mod ") && l.trim_end().ends_with('{')) {
            return &src[..at];
        }
        from = at + 1;
    }
    src
}

/// 띄우기·창·메뉴 막대가 패닉 없이 만들어진다(가장 작은 스모크).
#[gpui::test]
fn app_starts_with_one_new_document(cx: &mut TestAppContext) {
    let h = start(cx);
    assert_eq!(tab_count(cx), 1, "새 문서 하나로 시작(--clean)");
    assert!(cx.read(crate::area::has_docs), "has_docs 전역 사본이 켜짐");
    let menus = app_menus(cx);
    assert!(menus.len() >= 8, "메뉴 막대: {:?}", menus.iter().map(|m| &m.0).collect::<Vec<_>>());
    assert!(!dialog_open(cx, &h));
}
