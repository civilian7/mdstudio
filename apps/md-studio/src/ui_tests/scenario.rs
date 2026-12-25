//! 자료로 쓰는 UI 시나리오(docs/92): `apps/md-studio/tests/scenarios/*.toml` 을 모두 읽어 하네스로 돌린다.
//!
//! 시나리오 파일 하나 = 앱 한 번 띄우기. 머리에 `id`·`title`·`cases`(대응표 `tests/coverage.toml` 의 케이스 ID — 이 시나리오가
//! 통과하면 그 케이스가 덮인다), 선택 `requires`(실행 판 — `desktop-integration`·`updater` = 패키지 밖(zip) 판, `packaged` = 패키지(스토어) 판으로 돈다,
//! [`crate::package::set_desktop_integration_for_test`]), 선택 `os`(돌릴 OS — `"windows"`·`"macos"`·`"linux"` 또는 그 목록, 없으면 모든 OS.
//! 그 OS 에만 있는 기능 — 예: 파일 연결 — 다른 OS 에서는 건너뛴다), 선택 `[start]`(홈 탭·설정·시작 인자),
//! 그리고 `steps = [ { 동작 = 값 }, … ]`.
//! 동작 목록은 [`run_step`] 의 `match` 와 docs/92 「시나리오 동작」 표가 같다.
//!
//! 실행: `cargo test -p md-studio ui_tests::scenario::scenarios` (하나만: 환경 변수 `MDSTUDIO_SCENARIO=<파일 이름 일부>`).
//! 시나리오마다 새 `TestAppContext` 를 만들어 일꾼 스레드 몇 개가 나눠 돈다(일반 `#[gpui::test]` 와 같은 격리 — 설정·데이터
//! 폴더는 시나리오마다 임시 폴더). 실패하면 「파일:단계 번호 동작: 기대 — 실제」를 모두 모아 한 번에 보인다.
//! `MDSTUDIO_QA_DIR` 이 있으면 결과를 `<그 폴더>/scenarios.json` 으로 쓴다(`tools/test/mdstudio-qa.ps1` 보고서).
//!
//! 규칙: 고정 시간 대기 동작은 없다 — 기다림은 모두 조건(`wait_*`)이다. 시험 창은 머리 없는 시험 창뿐이다(실제 화면·키보드 없음).

use std::panic::AssertUnwindSafe;
use std::sync::Mutex;

use gpui::{Modifiers, MouseButton, VisualTestContext};
use serde_json::Value;

use super::*;

/// 시나리오 파일 하나.
#[derive(Debug, Clone)]
pub(super) struct Scenario {
    /// 파일 이름(확장자 없음) — 대응표의 `scenario:<이름>`.
    pub name: String,
    pub id: String,
    pub title: String,
    pub cases: Vec<String>,
    /// 머리 `requires`(선택): 이 실행 판으로 돈다(스토어 판에는 없는 파일 연결 등 — 예전 Cargo 기능 이름을 그대로 쓴다).
    /// 없으면 시험 기본(패키지 밖).
    requires: Option<String>,
    /// 머리 `os`(선택): 이 OS 들에서만 돈다(비면 모든 OS).
    os: Vec<String>,
    start: Value,
    steps: Vec<Value>,
}

/// 시나리오 폴더.
pub(super) fn scenario_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("scenarios")
}

/// 시험 자료 폴더(`fixtures/…` 로 부른다).
fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

/// 모든 시나리오(파일 이름 차례). 형식이 틀리면 그 파일 이름과 함께 패닉.
pub(super) fn load_all() -> Vec<Scenario> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(scenario_dir())
        .expect("시나리오 폴더 tests/scenarios")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .collect();
    files.sort();
    files.into_iter().map(|p| parse(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))).collect()
}

fn parse(path: &Path) -> Result<Scenario, String> {
    let name = path.file_stem().unwrap().to_string_lossy().to_string();
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let v: Value = toml_edit::de::from_str(&text).map_err(|e| e.to_string())?;
    let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("머리 `{k}` 없음"));
    let cases: Vec<String> = v.get("cases").and_then(Value::as_array).ok_or("머리 `cases` 없음")?.iter().filter_map(|c| c.as_str().map(str::to_string)).collect();
    let steps = v.get("steps").and_then(Value::as_array).cloned().ok_or("`steps` 없음")?;
    for (i, st) in steps.iter().enumerate() {
        let obj = st.as_object().ok_or_else(|| format!("단계 {}: 표가 아니다", i + 1))?;
        let ops: Vec<&String> = obj.keys().filter(|k| *k != "note").collect();
        if ops.len() != 1 {
            return Err(format!("단계 {}: 동작은 하나여야 한다 — {ops:?}", i + 1));
        }
        if !OPS.contains(&ops[0].as_str()) {
            return Err(format!("단계 {}: 모르는 동작 `{}`(docs/92 「시나리오 동작」)", i + 1, ops[0]));
        }
    }
    let requires = v.get("requires").and_then(Value::as_str).map(str::to_string);
    if let Some(f) = &requires
        && desktop_integration_for(f).is_none()
    {
        return Err(format!("머리 `requires`: 모르는 실행 판 `{f}`"));
    }
    let os: Vec<String> = match v.get("os") {
        None => Vec::new(),
        Some(Value::String(o)) => vec![o.clone()],
        Some(Value::Array(a)) => a.iter().filter_map(|o| o.as_str().map(str::to_string)).collect(),
        Some(o) => return Err(format!("머리 `os`: 글이나 글 목록이어야 한다 — {o}")),
    };
    if let Some(bad) = os.iter().find(|o| !["windows", "macos", "linux"].contains(&o.as_str())) {
        return Err(format!("머리 `os`: 모르는 OS `{bad}`"));
    }
    Ok(Scenario { name, id: s("id")?, title: s("title")?, cases, requires, os, start: v.get("start").cloned().unwrap_or(Value::Null), steps })
}

/// 머리 `requires` 에 적을 수 있는 실행 판과 그 판의 [`crate::package::desktop_integration`] 값(모르는 이름은 `None`).
/// 2026-11-22: Cargo 기능 `desktop-integration`·`updater` 를 없애고 실행 때(패키지 신원) 고르게 됐다 — 이름은 그대로 받는다.
fn desktop_integration_for(name: &str) -> Option<bool> {
    match name {
        "desktop-integration" | "updater" => Some(true),
        "packaged" => Some(false),
        _ => None,
    }
}

impl Scenario {
    /// 단계 중 한 동작의 값들(차례대로) — 「따라하기」 짝 검사가 `command`·`tutorial` 차례를 본다.
    pub(super) fn values_of(&self, op: &str) -> Vec<String> {
        self.steps.iter().filter_map(|st| st.get(op).and_then(Value::as_str).map(str::to_string)).collect()
    }

    /// 이 OS 에서 도는가(머리 `os`).
    fn runs_on_this_os(&self) -> bool {
        self.os.is_empty() || self.os.iter().any(|o| o == std::env::consts::OS)
    }

    /// 이 시나리오를 돌릴 판(머리 `requires`, 없으면 `None` = 시험 기본).
    fn desktop_integration(&self) -> Option<bool> {
        self.requires.as_deref().and_then(desktop_integration_for)
    }
}

/// 아는 동작(docs/92 「시나리오 동작」 표와 같은 차례).
pub(super) const OPS: &[&str] = &[
    // 문서·편집기
    "set_text", "type", "input", "key", "command", "focus_editor", "select", "caret_at", "select_tab",
    // 찾기 도구 창(문서 안 찾기·하나 바꾸기)
    "find_in_document", "replace_one",
    // 파일
    "write_file", "copy_fixture", "open", "answer_save", "answer_open", "tutorial",
    // 기다림·창
    "settle", "close_dialog", "click", "right_click", "right_click_text", "hover", "wait_visible", "wait_text_contains", "wait_file", "wait_file_contains", "wait_idle",
    // 설정
    "set_pref", "settings_page",
    // 플러그인
    "plugin",
    // 확인
    "assert_text", "assert_contains", "assert_not_contains", "assert_selection", "assert_line", "assert_tab_count", "assert_title", "assert_dirty",
    "assert_dialog", "assert_visible", "assert_hidden", "assert_enabled", "assert_disabled", "assert_checked", "assert_unchecked",
    "assert_pref", "assert_file", "assert_clipboard", "assert_panel", "assert_home", "assert_toast", "assert_findings", "assert_action",
    "assert_settings_page", "assert_menu_item",
];

// ───────────────────────────── 실행 ─────────────────────────────

/// 시나리오 하나의 결과.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct Outcome {
    pub file: String,
    pub id: String,
    pub title: String,
    pub cases: Vec<String>,
    pub ok: bool,
    pub error: Option<String>,
    pub ms: u128,
}

/// 띄운 앱 + 시나리오 실행 상태.
struct Run {
    h: Harness,
    /// 마지막 `key` 가 일으킨 액션 이름.
    last_actions: Vec<String>,
}

fn arg_str(v: &Value) -> Result<String, String> {
    v.as_str().map(str::to_string).ok_or_else(|| format!("글자 값이어야 한다: {v}"))
}

fn arg_list(v: &Value) -> Vec<String> {
    match v {
        Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        Value::String(s) => vec![s.clone()],
        _ => Vec::new(),
    }
}

fn field<'v>(v: &'v Value, k: &str) -> Option<&'v Value> {
    v.as_object().and_then(|o| o.get(k))
}

/// `‸` = 캐럿, `«…»` = 고른 범위. 표지를 뗀 글과 바이트 범위.
pub(super) fn strip_marks(src: &str) -> (String, std::ops::Range<usize>) {
    let mut out = String::new();
    let (mut a, mut b) = (None, None);
    for c in src.chars() {
        match c {
            '‸' => {
                a = Some(out.len());
                b = Some(out.len());
            }
            '«' => a = Some(out.len()),
            '»' => b = Some(out.len()),
            _ => out.push(c),
        }
    }
    let end = out.len();
    let a = a.unwrap_or(end);
    (out, a..b.unwrap_or(a).max(a))
}

/// 설정 JSON 의 점 경로(`view.soft_wrap`).
fn pointer(key: &str) -> String {
    format!("/{}", key.replace('.', "/"))
}

fn prefs_json(cx: &mut TestAppContext) -> Value {
    cx.read(|cx| serde_json::to_value(lumi_shell::app_prefs::<Prefs>(cx).expect("앱 설정")).unwrap())
}

/// 설정에 JSON 조각을 덮는다(`{ view = { soft_wrap = false } }` 꼴).
fn merge(dst: &mut Value, patch: &Value) {
    match (dst, patch) {
        (Value::Object(d), Value::Object(p)) => {
            for (k, v) in p {
                merge(d.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
        (d, p) => *d = p.clone(),
    }
}

fn patched(p: &Prefs, patch: &Value) -> Prefs {
    let mut v = serde_json::to_value(p).unwrap();
    merge(&mut v, patch);
    serde_json::from_value(v).unwrap_or_else(|e| panic!("설정 조각을 읽지 못함: {e} — {patch}"))
}

/// `fixtures/…`·`samples/…` 를 작업 폴더로 복사한 경로, 그 밖은 작업 폴더 안 경로.
fn resolve(h: &Harness, name: &str) -> PathBuf {
    let src = if let Some(rest) = name.strip_prefix("fixtures/") {
        Some(fixture_dir().join(rest))
    } else {
        name.strip_prefix("samples/").map(|rest| Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/plugin-samples").join(rest))
    };
    match src {
        Some(src) => {
            let dest = h.work().join(src.file_name().unwrap());
            if !dest.exists() {
                std::fs::copy(&src, &dest).unwrap_or_else(|e| panic!("{}: {e}", src.display()));
            }
            dest
        }
        None => h.work().join(name),
    }
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

fn bounds(cx: &mut TestAppContext, h: &Harness, sel: &str) -> Option<gpui::Bounds<gpui::Pixels>> {
    frame(cx, h);
    VisualTestContext::from_window(h.window, cx).debug_bounds(leak(sel))
}

fn click(cx: &mut TestAppContext, h: &Harness, sel: &str, button: MouseButton) -> Result<(), String> {
    let b = bounds(cx, h, sel).ok_or_else(|| format!("요소 `{sel}` 이(가) 보이지 않는다"))?;
    VisualTestContext::from_window(h.window, cx).simulate_mouse_move(b.center(), None, Modifiers::none());
    frame(cx, h);
    let mut v = VisualTestContext::from_window(h.window, cx);
    v.simulate_mouse_down(b.center(), button, Modifiers::none());
    v.simulate_mouse_up(b.center(), button, Modifiers::none());
    v.run_until_parked();
    frame(cx, h);
    Ok(())
}

fn spec_state(cx: &mut TestAppContext, id: &str) -> Result<(bool, bool), String> {
    cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get(id).map(|s| (s.is_enabled(cx), s.is_checked(cx)))).ok_or_else(|| format!("명령 `{id}` 이(가) 없다"))
}

fn idle(cx: &mut TestAppContext) -> bool {
    cx.read(|cx| !crate::ext::scripts_ui::running(cx) && crate::ext::scripts_host::queued_for_test(cx) == 0)
}

/// 조건 대기(30초 — 하네스 `wait_until` 과 같다). 넘으면 오류.
fn wait(cx: &mut TestAppContext, what: &str, mut done: impl FnMut(&mut TestAppContext) -> bool) -> Result<(), String> {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        if done(cx) {
            return Ok(());
        }
        cx.executor().advance_clock(Duration::from_millis(50));
        if start.elapsed() > Duration::from_secs(30) {
            return Err(format!("시간 초과: {what}"));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// 확인 글의 자리표시: `<today>` = 오늘 날짜(`2026-11-20` 꼴 — 템플릿 토큰 `{{날짜}}` 와 같은 지역 시각·형식). 템플릿으로 만든 문서처럼
/// 실행한 날에 따라 바뀌는 값을 시나리오가 확인할 때 쓴다(`assert_contains`·`assert_not_contains`·`assert_file`·`wait_text_contains`·`wait_file_contains`).
fn vars(s: &str) -> String {
    if s.contains("<today>") { s.replace("<today>", &chrono::Local::now().format("%Y-%m-%d").to_string()) } else { s.to_string() }
}

fn expect(ok: bool, want: impl FnOnce() -> String) -> Result<(), String> {
    if ok { Ok(()) } else { Err(want()) }
}

fn short(s: &str) -> String {
    let s = s.replace('\n', "⏎");
    if s.chars().count() > 160 { format!("{}…", s.chars().take(160).collect::<String>()) } else { s }
}

impl Run {
    fn step(&mut self, cx: &mut TestAppContext, op: &str, arg: &Value) -> Result<(), String> {
        let h = &self.h;
        match op {
            // ── 문서·편집기
            "set_text" => {
                let (body, sel) = strip_marks(&arg_str(arg)?);
                set_text(cx, h, &body, sel);
            }
            "type" => {
                focus_editor(cx, h);
                cx.simulate_input(h.window, &arg_str(arg)?);
                frame(cx, h);
            }
            "input" => {
                // 지금 초점(찾기 칸·대화상자 입력란 …)에 글을 친다
                cx.simulate_input(h.window, &arg_str(arg)?);
                frame(cx, h);
            }
            "key" => {
                self.last_actions = press(cx, h, &arg_str(arg)?);
            }
            "find_in_document" => {
                let (q, wildcard, regex) = match arg {
                    Value::String(s) => (s.clone(), false, false),
                    _ => (
                        arg_str(field(arg, "query").ok_or("query")?)?,
                        field(arg, "wildcard").and_then(Value::as_bool).unwrap_or(false),
                        field(arg, "regex").and_then(Value::as_bool).unwrap_or(false),
                    ),
                };
                let panel = cx.read(|cx| cx.try_global::<crate::find_panel::FindHandle>().and_then(|f| f.0.upgrade())).ok_or("찾기 도구 창 없음")?;
                cx.update_window(h.window, |_, window, cx| panel.update(cx, |p, cx| p.run_document_for_test(&q, wildcard, regex, window, cx))).unwrap();
                frame(cx, h);
            }
            "replace_one" => {
                let with = arg_str(arg)?;
                let panel = cx.read(|cx| cx.try_global::<crate::find_panel::FindHandle>().and_then(|f| f.0.upgrade())).ok_or("찾기 도구 창 없음")?;
                let n = cx.update_window(h.window, |_, window, cx| panel.update(cx, |p, cx| p.replace_one_for_test(&with, window, cx))).unwrap();
                frame(cx, h);
                expect(n == 1, || "바꿀 일치가 없었다".into())?;
            }
            "command" => {
                let id = arg_str(arg)?;
                // 사람이 메뉴에서 고를 수 있는 상태인지 먼저 본다 — 흐린 명령을 시험만 실행하면 쪽의 단계가 실제로는 막히는 것을
                // 놓친다(2026-11-20: 따라하기 04 「준비」의 보기 형태가 문서 없이 흐렸는데 시나리오는 통과했다. 모든 시나리오에 적용 — edit-06·prev-02·win-01 도 흐린 명령을 부르고 있었다)
                let enabled = cx.read(|cx| cx.try_global::<lumi_shell::ActionRegistry>().and_then(|r| r.get(&id)).map(|s| s.is_enabled(cx)));
                expect(enabled != Some(false), || format!("명령 `{id}` 이 지금 흐림(메뉴에서 고를 수 없다)"))?;
                cx.update(|cx| lumi_shell::dispatch(cx, &id)).map_err(|e| format!("명령 `{id}` 실행 실패: {e}"))?;
                frame(cx, h);
            }
            "focus_editor" => focus_editor(cx, h),
            "select" | "caret_at" => {
                let what = arg_str(arg)?;
                let body = text(cx);
                let at = body.find(&what).ok_or_else(|| format!("편집기 글에 「{}」 이(가) 없다", short(&what)))?;
                let range = if op == "select" { at..at + what.len() } else { at..at };
                set_text(cx, h, &body, range);
            }
            "select_tab" => {
                let ix = arg.as_u64().ok_or("탭 번호(0부터)")? as usize;
                let a = area(cx);
                cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.select(ix, window, cx))).unwrap();
                frame(cx, h);
            }
            // ── 파일
            "write_file" => {
                let path = h.work().join(arg_str(field(arg, "path").ok_or("path")?)?);
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir).unwrap();
                }
                std::fs::write(&path, arg_str(field(arg, "text").ok_or("text")?)?).unwrap();
            }
            "copy_fixture" => {
                resolve(h, &arg_str(arg)?);
            }
            "open" => {
                let paths: Vec<PathBuf> = arg_list(arg).iter().map(|n| resolve(h, n)).collect();
                let a = area(cx);
                cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(paths, window, cx))).unwrap();
                frame(cx, h);
            }
            "answer_save" => {
                expect(cx.did_prompt_for_new_path(), || "저장 경로를 묻는 창이 뜨지 않았다".into())?;
                let p = h.work().join(arg_str(arg)?);
                cx.simulate_new_path_selection(move |_| Some(p));
                frame(cx, h);
            }
            "answer_open" => {
                expect(cx.did_prompt_for_paths(), || "열 파일을 묻는 창이 뜨지 않았다".into())?;
                let ps: Vec<PathBuf> = arg_list(arg).iter().map(|n| resolve(h, n)).collect();
                cx.simulate_path_prompt_response(move |_| Some(ps));
                frame(cx, h);
            }
            "tutorial" => {
                // 설명서 링크 `[연습 파일 열기](mdstudio-tutorial:<편>)` 를 누른 것과 같은 길(F1 창 → 앱 처리기 → 복사 → 첫 문서 열기)
                let name = arg_str(arg)?;
                let href = format!("{}{name}", crate::ext::tutorials::SCHEME);
                let routed = cx.update(|cx| lumi_shell::help_window::route_app_link(&href, cx));
                expect(routed, || format!("링크 `{href}` 을(를) 받는 앱 처리기가 없다"))?;
                settle(cx, h);
            }
            // ── 기다림·창
            "settle" => settle(cx, h),
            "close_dialog" => close_dialog(cx, h),
            "click" => click(cx, h, &arg_str(arg)?, MouseButton::Left)?,
            "right_click" => click(cx, h, &arg_str(arg)?, MouseButton::Right)?,
            "right_click_text" => {
                // 편집기 글의 그 자리를 오른쪽으로 누르고(캐럿이 옮겨 가고 「누른 자리」 판정이 남는다) 메뉴는 Esc 로 닫는다
                let what = arg_str(arg)?;
                let e = editor(cx);
                let body = text(cx);
                let at = body.find(&what).ok_or_else(|| format!("편집기 글에 「{}」 이(가) 없다", short(&what)))?;
                let next = body[at..].chars().next().map_or(at, |c| at + c.len_utf8());
                let pt = cx.read(|cx| e.read(cx).range_to_bounds(&(at..next))).ok_or("글자 자리가 화면에 없다")?.center();
                let mut v = VisualTestContext::from_window(h.window, cx);
                v.simulate_mouse_move(pt, None, Modifiers::none());
                v.simulate_mouse_down(pt, MouseButton::Right, Modifiers::none());
                v.simulate_mouse_up(pt, MouseButton::Right, Modifiers::none());
                v.run_until_parked();
                frame(cx, h);
                press(cx, h, "escape");
            }
            "hover" => {
                let sel = arg_str(arg)?;
                let b = bounds(cx, h, &sel).ok_or_else(|| format!("요소 `{sel}` 이(가) 보이지 않는다"))?;
                VisualTestContext::from_window(h.window, cx).simulate_mouse_move(b.center(), None, Modifiers::none());
                frame(cx, h);
            }
            "wait_visible" => {
                let sel = arg_str(arg)?;
                wait(cx, &format!("`{sel}` 보이기"), |cx| {
                    frame(cx, h);
                    VisualTestContext::from_window(h.window, cx).debug_bounds(leak(&sel)).is_some()
                })?;
            }
            "wait_text_contains" => {
                let want = vars(&arg_str(arg)?);
                wait(cx, &format!("편집기 글에 「{}」", short(&want)), |cx| text(cx).contains(&want))?;
            }
            "wait_file" => {
                let p = h.work().join(arg_str(arg)?);
                wait(cx, &format!("파일 {}", p.display()), |_| p.exists())?;
                frame(cx, h);
            }
            "wait_file_contains" => {
                let p = h.work().join(arg_str(field(arg, "path").ok_or("path")?)?);
                let want = vars(&arg_str(field(arg, "text").ok_or("text")?)?);
                wait(cx, &format!("{} 에 「{}」", p.display(), short(&want)), |_| std::fs::read_to_string(&p).is_ok_and(|b| b.replace("\r\n", "\n").contains(&want)))?;
                frame(cx, h);
            }
            "assert_clipboard" => {
                let want = arg_str(arg)?;
                let got = cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
                expect(got.contains(&want), || format!("클립보드에 「{}」 기대, 실제 「{}」", short(&want), short(&got)))?;
            }
            "wait_idle" => {
                wait(cx, "플러그인 실행 끝", idle)?;
                frame(cx, h);
            }
            // ── 설정
            "set_pref" => {
                let patch = arg.clone();
                cx.update(|cx| {
                    let next = patched(lumi_shell::app_prefs::<Prefs>(cx).expect("앱 설정"), &patch);
                    lumi_shell::update_app_prefs::<Prefs>(cx, move |p| *p = next.clone());
                });
                frame(cx, h);
            }
            "settings_page" => {
                let key = arg_str(arg)?;
                let page = settings_page(&key)?;
                cx.update_window(h.window, |_, window, cx| crate::ext::settings_ui::open_page(page, window, cx)).unwrap();
                settle(cx, h);
            }
            // ── 플러그인
            "plugin" => {
                let (id, args) = match arg {
                    Value::String(s) => (s.clone(), serde_json::json!({})),
                    _ => (arg_str(field(arg, "id").ok_or("id")?)?, field(arg, "args").cloned().unwrap_or(serde_json::json!({}))),
                };
                cx.update(|cx| {
                    if cx.has_global::<crate::ext::scripts_ui::LastToast>() {
                        cx.remove_global::<crate::ext::scripts_ui::LastToast>();
                    }
                });
                let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/plugins").join(format!("{id}.js"));
                expect(path.is_file(), || format!("기본 플러그인 `{id}` 이(가) 없다"))?;
                cx.update_window(h.window, |_, window, cx| crate::ext::scripts_ui::run_for_test(&path, "run", args, window, cx)).unwrap();
                wait(cx, &format!("플러그인 {id} 끝"), |cx| idle(cx) && cx.read(crate::ext::scripts_ui::last_toast).is_some())?;
                frame(cx, h);
            }
            // ── 확인
            "assert_text" => {
                let want = arg_str(arg)?;
                let got = text(cx);
                expect(got == want, || format!("편집기 글 = 「{}」 기대, 실제 「{}」", short(&want), short(&got)))?;
            }
            "assert_contains" | "assert_not_contains" => {
                let got = text(cx);
                for want in arg_list(arg).iter().map(|w| vars(w)) {
                    let has = got.contains(&want);
                    expect(has == (op == "assert_contains"), || format!("편집기 글에 「{}」 이(가) {} — 실제 「{}」", short(&want), if has { "있다" } else { "없다" }, short(&got)))?;
                }
            }
            "assert_selection" => {
                let want = arg_str(arg)?;
                let e = editor(cx);
                let got = cx.read(|cx| {
                    let r = e.read(cx).selected_range();
                    e.read(cx).value().get(r).unwrap_or_default().to_string()
                });
                expect(got == want, || format!("고른 글 「{}」 기대, 실제 「{}」", short(&want), short(&got)))?;
            }
            "assert_line" => {
                let want = arg.as_u64().ok_or("줄 번호(1부터)")? as usize;
                let e = editor(cx);
                let (caret, body) = cx.read(|cx| (e.read(cx).cursor(), e.read(cx).value().to_string()));
                let got = body[..caret.min(body.len())].matches('\n').count() + 1;
                expect(got == want, || format!("캐럿 줄 {want} 기대, 실제 {got}"))?;
            }
            "assert_tab_count" => {
                let want = arg.as_u64().ok_or("수")? as usize;
                let got = tab_count(cx);
                expect(got == want, || format!("탭 {want}개 기대, 실제 {got}개"))?;
            }
            "assert_title" => {
                let want = arg_str(arg)?;
                let got = tab_title(cx);
                expect(got.contains(&want), || format!("탭 제목에 「{want}」 기대, 실제 「{got}」"))?;
            }
            "assert_dirty" => {
                let want = arg.as_bool().ok_or("참/거짓")?;
                let got = tab_dirty(cx);
                expect(got == want, || format!("수정됨 = {want} 기대, 실제 {got}"))?;
            }
            "assert_dialog" => {
                let want = arg.as_bool().ok_or("참/거짓")?;
                let got = dialog_open(cx, h);
                expect(got == want, || format!("대화상자 열림 = {want} 기대, 실제 {got}"))?;
            }
            "assert_visible" | "assert_hidden" => {
                for sel in arg_list(arg) {
                    let got = bounds(cx, h, &sel).is_some();
                    expect(got == (op == "assert_visible"), || format!("요소 `{sel}` 보임 = {} 기대, 실제 {got}", op == "assert_visible"))?;
                }
            }
            "assert_enabled" | "assert_disabled" | "assert_checked" | "assert_unchecked" => {
                for id in arg_list(arg) {
                    let (en, ch) = spec_state(cx, &id)?;
                    let (got, want, what) = match op {
                        "assert_enabled" => (en, true, "켜짐"),
                        "assert_disabled" => (en, false, "켜짐"),
                        "assert_checked" => (ch, true, "체크"),
                        _ => (ch, false, "체크"),
                    };
                    expect(got == want, || format!("명령 `{id}` {what} = {want} 기대, 실제 {got}"))?;
                }
            }
            "assert_pref" => {
                let key = arg_str(field(arg, "key").ok_or("key")?)?;
                let want = field(arg, "value").ok_or("value")?.clone();
                let all = prefs_json(cx);
                let got = all.pointer(&pointer(&key)).cloned().ok_or_else(|| format!("설정 `{key}` 이(가) 없다"))?;
                expect(got == want, || format!("설정 `{key}` = {want} 기대, 실제 {got}"))?;
            }
            "assert_file" => {
                let p = h.work().join(arg_str(field(arg, "path").ok_or("path")?)?);
                let exists = field(arg, "exists").and_then(Value::as_bool).unwrap_or(true);
                expect(p.exists() == exists, || format!("파일 {} 있음 = {exists} 기대", p.display()))?;
                if exists && p.is_file() {
                    let body = String::from_utf8_lossy(&read_bytes(&p)).to_string();
                    let norm = body.replace("\r\n", "\n");
                    for want in field(arg, "contains").map(arg_list).unwrap_or_default().iter().map(|w| vars(w)) {
                        expect(norm.contains(&want), || format!("{} 에 「{}」 이(가) 없다 — 실제 「{}」", p.display(), short(&want), short(&norm)))?;
                    }
                    for bad in field(arg, "not_contains").map(arg_list).unwrap_or_default().iter().map(|w| vars(w)) {
                        expect(!norm.contains(&bad), || format!("{} 에 「{}」 이(가) 있다", p.display(), short(&bad)))?;
                    }
                    if let Some(eq) = field(arg, "equals").and_then(Value::as_str) {
                        expect(body == eq, || format!("{} = 「{}」 기대, 실제 「{}」", p.display(), short(eq), short(&body)))?;
                    }
                    if let Some(prefix) = field(arg, "starts_with_bytes").and_then(Value::as_array) {
                        let want: Vec<u8> = prefix.iter().filter_map(|b| b.as_u64().map(|b| b as u8)).collect();
                        expect(read_bytes(&p).starts_with(&want), || format!("{} 머리 바이트 {want:?} 기대", p.display()))?;
                    }
                }
            }
            "assert_panel" => {
                let (id, want) = match arg {
                    Value::String(s) => (s.clone(), true),
                    _ => (arg_str(field(arg, "id").ok_or("id")?)?, field(arg, "shown").and_then(Value::as_bool).unwrap_or(true)),
                };
                let got = cx.read(|cx| lumi_shell::dock::is_shown(cx, &id));
                expect(got == want, || format!("도구 창 `{id}` 보임 = {want} 기대, 실제 {got}"))?;
            }
            "assert_home" => {
                let want = arg.as_bool().ok_or("참/거짓")?;
                let a = area(cx);
                let got = cx.read(|cx| a.read(cx).home_open());
                expect(got == want, || format!("홈 탭 열림 = {want} 기대, 실제 {got}"))?;
            }
            "assert_toast" => {
                let want = arg_str(arg)?;
                let got = cx.read(crate::ext::scripts_ui::last_toast).unwrap_or_default();
                expect(got.contains(&want), || format!("플러그인 알림에 「{want}」 기대, 실제 「{got}」"))?;
            }
            "assert_findings" => {
                let got: usize = cx.read(crate::ext::findings_panel::groups).iter().map(|g| g.items.len()).sum();
                match field(arg, "min").and_then(Value::as_u64) {
                    Some(min) => expect(got >= min as usize, || format!("점검 결과 {min}건 이상 기대, 실제 {got}건"))?,
                    None => {
                        let want = arg.as_u64().ok_or("수 또는 { min = 수 }")? as usize;
                        expect(got == want, || format!("점검 결과 {want}건 기대, 실제 {got}건"))?;
                    }
                }
            }
            "assert_action" => {
                let want = arg_str(arg)?;
                let got = &self.last_actions;
                expect(got.iter().any(|a| a.ends_with(&want)), || format!("마지막 키가 액션 `{want}` 을(를) 일으키길 기대, 실제 {got:?}"))?;
            }
            "assert_settings_page" => {
                let want = settings_page(&arg_str(arg)?)?;
                let got = cx.read(|cx| cx.try_global::<crate::ext::settings_ui::SettingsDialogHandle>().and_then(|d| d.0.upgrade()).map(|d| d.read(cx).page_for_test()));
                expect(got == Some(want), || format!("설정 창 쪽 {want:?} 기대, 실제 {got:?}"))?;
            }
            "assert_menu_item" => {
                let menu = arg_str(field(arg, "menu").ok_or("menu")?)?;
                let item = arg_str(field(arg, "item").ok_or("item")?)?;
                let menus = app_menus(cx);
                let found = menus.iter().any(|(m, items)| m.replace('&', "").contains(&menu) && items.iter().any(|(i, _)| i.replace('&', "").contains(&item)));
                expect(found, || format!("메뉴 「{menu}」 에 「{item}」 항목 기대"))?;
            }
            other => return Err(format!("모르는 동작 `{other}`")),
        }
        Ok(())
    }
}

/// 설정 창 쪽 이름 → 쪽(10쪽: general·document·editor·keymap·colors·ai·mcp·network·terminal + look).
fn settings_page(key: &str) -> Result<crate::ext::settings_ui::Page, String> {
    use crate::ext::settings_ui::Page;
    Ok(match key {
        "general" => Page::General,
        "document" => Page::Document,
        "editor" => Page::Editor,
        "keymap" => Page::Keymap,
        "look" => Page::Look,
        "colors" => Page::Colors,
        "ai" => Page::Ai,
        "mcp" => Page::Mcp,
        "network" => Page::Network,
        "terminal" => Page::Terminal,
        other => return Err(format!("모르는 설정 쪽 `{other}`")),
    })
}

/// 패닉 값의 글(없으면 「패닉」).
fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "패닉".into())
}

/// 시나리오 하나를 이 문맥에서 돈다. 실패하면 「파일:단계 번호 동작: 무엇」.
fn run_one(cx: &mut TestAppContext, sc: &Scenario) -> Result<(), String> {
    let home = sc.start.get("home").and_then(Value::as_bool).unwrap_or(false);
    let prefs = sc.start.get("prefs").cloned();
    let args: Vec<String> = sc.start.get("args").map(arg_list).unwrap_or_default();
    // 시작 인자 파일은 띄우기 전에 작업 폴더가 있어야 한다 — 임시 폴더를 먼저 정하고 그 아래로 복사한다
    let staging = tempfile::tempdir().unwrap();
    let paths: Vec<PathBuf> = args
        .iter()
        .map(|n| {
            let src = n.strip_prefix("fixtures/").map(|r| fixture_dir().join(r)).unwrap_or_else(|| PathBuf::from(n));
            let dest = staging.path().join(src.file_name().unwrap());
            std::fs::copy(&src, &dest).unwrap_or_else(|e| panic!("{}: {e}", src.display()));
            dest
        })
        .collect();
    let h = start_with_paths(cx, paths, move |p| {
        p.home.open_at_start = home;
        if let Some(patch) = &prefs {
            *p = patched(p, patch);
        }
    });
    let mut run = Run { h, last_actions: Vec::new() };
    for (i, st) in sc.steps.iter().enumerate() {
        let obj = st.as_object().unwrap();
        let (op, arg) = obj.iter().find(|(k, _)| *k != "note").unwrap();
        let res = std::panic::catch_unwind(AssertUnwindSafe(|| run.step(cx, op, arg)));
        let err = match res {
            Ok(Ok(())) => continue,
            Ok(Err(e)) => e,
            Err(p) => panic_text(p.as_ref()),
        };
        let note = obj.get("note").and_then(Value::as_str).map(|n| format!(" ({n})")).unwrap_or_default();
        return Err(format!("{}.toml:{} {op} = {}{note}: {err}", sc.name, i + 1, short(&arg.to_string())));
    }
    drop(staging);
    Ok(())
}

/// 시나리오 하나를 새 GPUI 시험 문맥에서(`#[gpui::test]` 와 같은 준비·정리).
fn run_isolated(sc: &Scenario) -> Outcome {
    // 판 덮어쓰기는 스레드 지역 값이다 — 시나리오마다 새 스레드라 다른 시나리오와 섞이지 않는다
    let _mode = sc.desktop_integration().map(crate::package::set_desktop_integration_for_test);
    let started = Instant::now();
    let result: Mutex<Result<(), String>> = Mutex::new(Ok(()));
    let caught = std::panic::catch_unwind(AssertUnwindSafe(|| {
        gpui::run_test(
            1,
            &[0],
            0,
            &mut |dispatcher, _| {
                let mut cx = TestAppContext::build(dispatcher.clone(), Some("scenario"));
                let r = run_one(&mut cx, sc);
                *result.lock().unwrap() = r;
                cx.run_until_parked();
                cx.update(|cx| {
                    cx.background_executor().forbid_parking();
                    cx.quit();
                });
                cx.run_until_parked();
                drop(cx);
                dispatcher.drain_tasks();
            },
            None,
        )
    }));
    let mut r = result.into_inner().unwrap();
    if let Err(p) = caught
        && r.is_ok()
    {
        r = Err(format!("{}.toml: 정리 중 패닉: {}", sc.name, panic_text(p.as_ref())));
    }
    Outcome { file: sc.name.clone(), id: sc.id.clone(), title: sc.title.clone(), cases: sc.cases.clone(), ok: r.is_ok(), error: r.err(), ms: started.elapsed().as_millis() }
}

/// 모든 시나리오를 돈다(일꾼 스레드 몇 개). 실패는 모아서 한 번에.
#[test]
fn scenarios() {
    process_setup();
    // 거르기: 파일 이름 일부, 쉼표로 여럿(`tut-45,win-03` — 함께 돌 때만 나는 실패를 좁힐 때)
    let filter: Vec<String> = std::env::var("MDSTUDIO_SCENARIO").unwrap_or_default().split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect();
    let (all, other_os): (Vec<Scenario>, Vec<Scenario>) =
        load_all().into_iter().filter(|s| filter.is_empty() || filter.iter().any(|f| s.name.contains(f.as_str()))).partition(Scenario::runs_on_this_os);
    for s in &other_os {
        println!("SCENARIO skip {} (os = {:?})", s.name, s.os);
    }
    assert!(!all.is_empty(), "돌릴 시나리오가 없다(거르기 {filter:?})");
    let jobs = std::env::var("MDSTUDIO_SCENARIO_JOBS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or_else(|| std::thread::available_parallelism().map(|n| (n.get() / 2).clamp(1, 6)).unwrap_or(2));
    // 되풀이(`MDSTUDIO_SCENARIO_REPEAT=N`, 기본 1): 같은 묶음을 N번 줄 세운다 — 드문 경합을 재현할 때
    let repeat = std::env::var("MDSTUDIO_SCENARIO_REPEAT").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).max(1);
    let jobs = jobs.min(all.len() * repeat);
    let queue = Mutex::new((0..repeat).flat_map(|_| all.iter().cloned()).enumerate().collect::<std::collections::VecDeque<_>>());
    let results = Mutex::new(Vec::<(usize, Outcome)>::new());
    std::thread::scope(|s| {
        for _ in 0..jobs {
            s.spawn(|| {
                loop {
                    let Some((i, sc)) = queue.lock().unwrap().pop_front() else { break };
                    let out = std::thread::scope(|inner| {
                        // 시나리오마다 새 스레드: 시험 스레드 지역 상태(데이터 폴더·GPUI 플랫폼)를 섞지 않는다
                        inner.spawn(|| run_isolated(&sc)).join().unwrap_or_else(|p| Outcome {
                            file: sc.name.clone(),
                            id: sc.id.clone(),
                            title: sc.title.clone(),
                            cases: sc.cases.clone(),
                            ok: false,
                            error: Some(format!("{}.toml: 스레드 패닉: {}", sc.name, panic_text(p.as_ref()))),
                            ms: 0,
                        })
                    });
                    let line = format!("SCENARIO {} {} {}ms{}", if out.ok { "ok  " } else { "FAIL" }, out.file, out.ms, out.error.as_ref().map(|e| format!(" — {e}")).unwrap_or_default());
                    println!("{line}");
                    if !out.ok {
                        // 실패는 stderr 에도 곧바로 — 출력을 잘라 보거나 다른 시험의 실패 목록에 묻혀도 시나리오·단계가 남게
                        eprintln!("{line}");
                    }
                    results.lock().unwrap().push((i, out));
                }
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by_key(|(i, _)| *i);
    let outcomes: Vec<Outcome> = results.into_iter().map(|(_, o)| o).collect();
    if let Ok(dir) = std::env::var("MDSTUDIO_QA_DIR") {
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("scenarios.json"), serde_json::to_string_pretty(&outcomes).unwrap()).unwrap();
    }
    let failed: Vec<String> = outcomes.iter().filter_map(|o| o.error.clone()).collect();
    if !failed.is_empty() {
        // 패닉 글 첫 줄에 「시나리오.toml:단계」 목록 — 첫 줄만 보이는 요약·잘린 로그에서도 어느 것인지 보이게
        let heads: Vec<&str> = failed.iter().map(|e| e.split(' ').next().unwrap_or(e)).collect();
        panic!("시나리오 {}개 중 {}개 실패 [{}]:\n{}", outcomes.len(), failed.len(), heads.join(", "), failed.join("\n"));
    }
}

/// 시나리오 파일 형식: 머리·동작 이름·케이스 ID 꼴(대응표와의 연결은 `coverage` 시험이 본다).
#[test]
fn scenario_files_are_well_formed() {
    let all = load_all();
    let mut ids = std::collections::HashSet::new();
    for s in &all {
        assert!(ids.insert(s.id.clone()), "시나리오 ID 겹침: {}", s.id);
        assert!(!s.cases.is_empty(), "{}: cases 가 비었다", s.name);
        assert!(!s.steps.is_empty(), "{}: steps 가 비었다", s.name);
    }
    // 동작 표(docs/92 2.4절)가 해석기와 같다
    let doc = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/92-mdstudio-test-plan.md")).unwrap();
    let undocumented: Vec<&&str> = OPS.iter().filter(|op| !doc.contains(&format!("`{op}`"))).collect();
    assert!(undocumented.is_empty(), "docs/92 「시나리오 동작」 표에 없는 동작: {undocumented:?}");
    assert_eq!(strip_marks("a«bc»d"), ("abcd".to_string(), 1..3));
    assert_eq!(strip_marks("ab‸c"), ("abc".to_string(), 2..2));
    assert_eq!(strip_marks("abc"), ("abc".to_string(), 3..3));
}
