//! AI 채팅 · MCP 시나리오 시험(docs/89, 2026-11-12 사용자 「AI 챗창에서 사용 가능한 시나리오로 MCP 와 AI 채팅 창을 동시에 점검」).
//!
//! 시나리오는 자료 파일(`apps/md-studio/tests/chat-scenarios/*.toml`)이다: 열어 둘 문서, 대화 설정(범위·쓰기·권한 카드의 답),
//! 차례마다 **사용자가 채팅에 치는 문장**과 기대. 여기의 **대본 실행기**는 그 문장을 채팅 패널 입력란에 넣고 [보내기]를 누르고
//! 권한 카드·쓰기 확인 창에 답하며, 모델 자리에는 시나리오의 `turn.model` 대로 도구를 부르는 가짜 제공자를 끼운다 — 채팅 창 →
//! 에이전트 세션 → 도구(앱이 열린 문서로 실제 실행) → 확인 창 → 문서 → 답 카드까지 한 번에 지나간다.
//!
//! 같은 파일을 실제 모델로 돌리는 실행기(`live_chat_scenarios`, 무시된 시험 — 환경 변수 `MD_LIVE_AI=1`)는 `turn.model` 을 쓰지
//! 않고 `user` 문장과 느슨한 기대(`any_of_tools`·문서 글)만 본다.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use lumi_ai::{AiError, Block, Message, Provider, ProviderConfig, ProviderKind, Request, Role, StopReason};
use serde::Deserialize;

use super::*;

#[derive(Deserialize, Debug, Clone)]
struct Scenario {
    id: String,
    title: String,
    #[serde(default)]
    category: String,
    doc: Vec<DocSpec>,
    #[serde(default)]
    session: Session,
    /// 실제 모델 실행기에서도 돌리는가(기본 참). 대본이 일부러 만든 상황(틀린 인자)은 끈다.
    #[serde(default = "yes")]
    live: bool,
    turn: Vec<Turn>,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize, Debug, Clone)]
struct DocSpec {
    #[allow(dead_code)]
    name: String,
    text: String,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(default)]
struct Session {
    /// `current`(지금 문서만) | `all`(열린 문서 모두).
    scope: String,
    /// 문서 고치기 도구도 준다(호출마다 확인 창).
    write: bool,
    /// 고친 것을 모아 검토(이 실행기는 아직 다루지 않는다 — docs/89 2단계).
    review: bool,
    /// 권한 카드의 답: `allow` | `deny`.
    permission: String,
}

impl Default for Session {
    fn default() -> Self {
        Self { scope: "current".into(), write: false, review: false, permission: "allow".into() }
    }
}

#[derive(Deserialize, Debug, Clone)]
struct Turn {
    /// 사용자가 채팅에 치는 문장.
    user: String,
    /// 대본: 모델이 이 차례에 하는 일(차례대로). 이어진 `call` 들은 한 번의 응답으로 함께 부른다.
    #[serde(default)]
    model: Vec<Step>,
    #[serde(default)]
    expect: Expect,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct Step {
    call: Option<String>,
    args: Option<serde_json::Value>,
    /// 이 호출이 띄우는 쓰기 확인 창의 답: `allow`(기본) | `deny`.
    confirm: Option<String>,
    say: Option<String>,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(default)]
struct Expect {
    /// 모델이 받은 도구 결과(부른 차례대로): 성공 여부와 든 글 조각.
    results: Vec<ResultExpect>,
    doc_contains: Vec<String>,
    doc_not_contains: Vec<String>,
    doc_unchanged: bool,
    /// 문서가 바뀌어야 한다(무엇으로 바뀌는지는 도구가 정하는 모양이라 적지 않을 때).
    doc_changed: bool,
    /// 이 글 조각들이 문서에 이 차례로 나온다(구역 옮기기처럼 자리가 중요한 것).
    doc_order: Vec<String>,
    /// 실행 취소를 이만큼 누르면 처음 글로 돌아온다.
    undo_steps: Option<usize>,
    answer_contains: Vec<String>,
    /// 답 카드에 오류가 떠 있는가.
    chat_error: Option<bool>,
    /// 실제 모델 실행기: 묶음마다 그 가운데 하나는 불려야 한다.
    any_of_tools: Vec<Vec<String>>,
    /// 실제 모델 실행기: 문서에 들어 있어야 할 글(모델이 고르는 낱말에 매이지 않는 것만). 없으면 `doc_contains` 를 쓴다.
    live_doc_contains: Option<Vec<String>>,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(default)]
struct ResultExpect {
    ok: bool,
    contains: Vec<String>,
}

/// 문서 모양 기대(두 실행기 공통): 바뀌었는가, 글 조각이 적힌 차례로 나오는가.
fn doc_shape_problems(e: &Expect, doc: &str, before: &str) -> Vec<String> {
    let mut bad = Vec::new();
    if e.doc_changed && doc == before {
        bad.push("문서가 바뀌지 않았다".to_string());
    }
    let mut at = 0;
    for piece in &e.doc_order {
        match doc[at..].find(piece.as_str()) {
            Some(i) => at += i + piece.len(),
            None => {
                bad.push(format!("「{piece}」 이(가) 앞의 것 뒤에 나오지 않는다(차례: {:?})", e.doc_order));
                break;
            }
        }
    }
    bad
}

fn scenario_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("chat-scenarios")
}

fn load_scenarios() -> Vec<(String, Scenario)> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(scenario_dir()).expect("시나리오 폴더").filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{name}: {e}"));
            let s: Scenario = toml_edit::de::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
            (name, s)
        })
        .collect()
}

/// 대본대로 답하는 제공자: 남은 걸음에서 이어진 `call` 들을 한 응답으로 부르고, `say` 를 만나면 그 글로 대화를 끝낸다.
/// 요청에 실려 온 도구 결과(이 대화에서 지금까지)를 적어 둔다.
struct Scripted {
    config: ProviderConfig,
    steps: Mutex<VecDeque<Step>>,
    /// 마지막 요청에 든 도구 결과(글, 오류인가).
    results: Mutex<Vec<(String, bool)>>,
    /// 모델에게 준 도구 이름(마지막 요청).
    offered: Mutex<Vec<String>>,
}

#[async_trait::async_trait]
impl Provider for Scripted {
    fn kind(&self) -> ProviderKind {
        ProviderKind::OpenAiCompatible
    }
    fn model(&self) -> &str {
        "scripted"
    }
    fn config(&self) -> &ProviderConfig {
        &self.config
    }
    async fn attempt(&self, req: &Request, em: &mut lumi_ai::Emitter<'_>) -> Result<lumi_ai::types::Response, AiError> {
        *self.results.lock().unwrap() = req
            .messages
            .iter()
            .flat_map(|m| m.content.iter())
            .filter_map(|b| match b {
                Block::ToolResult { content, is_error, .. } => Some((content.clone(), *is_error)),
                _ => None,
            })
            .collect();
        *self.offered.lock().unwrap() = req.tools.iter().map(|t| t.name.clone()).collect();
        let mut steps = self.steps.lock().unwrap();
        let mut calls = Vec::new();
        while let Some(step) = steps.front() {
            let Some(name) = step.call.clone() else { break };
            let input = step.args.clone().unwrap_or_else(|| serde_json::json!({}));
            calls.push(Block::ToolUse { id: format!("c{}", calls.len()), name, input, extra: None });
            steps.pop_front();
        }
        let (message, stop) = if !calls.is_empty() {
            (Message { role: Role::Assistant, content: calls }, StopReason::ToolUse)
        } else {
            let say = steps.pop_front().and_then(|s| s.say).unwrap_or_else(|| "(대본 끝)".into());
            // 실제 제공자처럼 답 글을 흘려보낸다(채팅 카드는 흘러온 글로 채워진다)
            em.text(&say);
            (Message::assistant(say), StopReason::EndTurn)
        };
        Ok(lumi_ai::types::Response { message, stop, usage: Default::default(), model: None })
    }
}

fn chat_panel(cx: &mut TestAppContext) -> Entity<crate::ext::ai_chat::ChatPanel> {
    cx.read(|cx| cx.try_global::<crate::ext::ai_chat::ChatHandle>().and_then(|h| h.0.upgrade())).expect("AI 채팅 도구 창")
}

fn bounds_of(cx: &mut TestAppContext, h: &Harness, selector: &'static str) -> Option<gpui::Bounds<gpui::Pixels>> {
    frame(cx, h);
    gpui::VisualTestContext::from_window(h.window, cx).debug_bounds(selector)
}

fn click_on(cx: &mut TestAppContext, h: &Harness, selector: &'static str) {
    let b = bounds_of(cx, h, selector).unwrap_or_else(|| panic!("화면에 없다: {selector}"));
    let mut v = gpui::VisualTestContext::from_window(h.window, cx);
    v.simulate_mouse_move(b.center(), None, gpui::Modifiers::none());
    v.simulate_mouse_down(b.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
    v.simulate_mouse_up(b.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
    cx.run_until_parked();
    frame(cx, h);
}

/// 시나리오 하나를 대본으로 돌린다. 어긋난 것을 글로 모아 돌려준다(빈 목록 = 통과).
fn run_scripted(cx: &mut TestAppContext, sc: &Scenario) -> Vec<String> {
    let mut bad: Vec<String> = Vec::new();
    let h = start(cx);
    let original = sc.doc[0].text.clone();
    set_text(cx, &h, &original, 0..0);
    // 대화 설정(권한 카드의 체크 상자 처음 값이 된다) + 가짜 제공자
    let (all_docs, write, review) = (sc.session.scope == "all", sc.session.write, sc.session.review);
    cx.update(|cx| {
        crate::ext::ext_prefs::update_ext(cx, move |e| {
            e.ai.agent.all_docs = all_docs;
            e.ai.agent.allow_write = write;
            e.ai.agent.review = review;
        })
    });
    let provider = Arc::new(Scripted { config: ProviderConfig::new(ProviderKind::OpenAiCompatible), steps: Default::default(), results: Default::default(), offered: Default::default() });
    let p: Arc<dyn Provider> = provider.clone();
    cx.update(|cx| cx.set_global(crate::ext::ai_providers::ProviderForTest(p)));
    show_ai_chat(cx, &h);
    let panel = chat_panel(cx);
    cx.update(|cx| panel.update(cx, |p, cx| p.set_agent_for_test(true, cx)));
    let input = cx.read(|cx| panel.read(cx).input_for_test());
    let dialog_open = |cx: &mut TestAppContext| cx.update_window(h.window, |_, window, cx| gpui_kit::component::WindowExt::has_active_dialog(window, cx)).unwrap();

    for (n, turn) in sc.turn.iter().enumerate() {
        let before_cards = cx.read(|cx| panel.read(cx).cards_for_test().1.len());
        let before_doc = text(cx);
        *provider.steps.lock().unwrap() = turn.model.iter().cloned().collect();
        let mut confirms: VecDeque<String> = turn.model.iter().filter(|s| s.call.is_some()).filter_map(|s| s.confirm.clone()).collect();
        // 사용자가 치고 [보내기]
        let q = turn.user.clone();
        cx.update_window(h.window, |_, window, cx| input.update(cx, |s, cx| s.set_value(q, window, cx))).unwrap();
        click_on(cx, &h, "md-ai-send");
        // 권한 카드(처음 묻는 대화)
        wait_until(cx, "권한 카드 또는 보냄", |cx| {
            frame(cx, &h);
            dialog_open(cx) || cx.read(|cx| panel.read(cx).cards_for_test().1.len()) > before_cards
        });
        if bounds_of(cx, &h, "aiagent-start").is_some() {
            if sc.session.permission == "deny" {
                click_on(cx, &h, "aiagent-cancel");
                cx.run_until_parked();
                frame(cx, &h);
                let cards = cx.read(|cx| panel.read(cx).cards_for_test().1.len());
                if cards != before_cards {
                    bad.push(format!("차례 {n}: 권한을 거절했는데 대화 카드가 늘었다({before_cards} → {cards})"));
                }
                if text(cx) != before_doc {
                    bad.push(format!("차례 {n}: 권한을 거절했는데 문서가 바뀌었다"));
                }
                continue;
            }
            click_on(cx, &h, "aiagent-start");
        }
        // 답이 끝날 때까지: 쓰기 확인 창이 뜨면 대본의 답대로
        let mut guard = 0;
        loop {
            wait_until(cx, "답 또는 쓰기 확인 창", |cx| {
                frame(cx, &h);
                cx.read(|cx| cx.has_global::<crate::ext::mcp_ui::WriteConfirmForTest>() || (!panel.read(cx).cards_for_test().0 && panel.read(cx).cards_for_test().1.len() > before_cards))
            });
            if !cx.read(|cx| cx.has_global::<crate::ext::mcp_ui::WriteConfirmForTest>()) {
                break;
            }
            let submit = cx.update(|cx| cx.remove_global::<crate::ext::mcp_ui::WriteConfirmForTest>().0);
            if confirms.pop_front().as_deref() == Some("deny") {
                gpui::VisualTestContext::from_window(h.window, cx).simulate_keystrokes("escape");
            } else {
                cx.update_window(h.window, |_, window, cx| submit.run(window, cx)).unwrap();
            }
            cx.run_until_parked();
            guard += 1;
            assert!(guard < 50, "{}: 확인 창이 끝없이 뜬다", sc.id);
        }
        frame(cx, &h);

        // ── 기대 ──
        let (running, cards) = cx.read(|cx| panel.read(cx).cards_for_test());
        let e = &turn.expect;
        if running {
            bad.push(format!("차례 {n}: 답이 끝나지 않았다"));
        }
        if cards.len() != before_cards + 2 {
            bad.push(format!("차례 {n}: 카드 수 {} → {} (질문 + 답이어야 한다)", before_cards, cards.len()));
        }
        let (question, answer) = (cards.get(before_cards), cards.last());
        if question.map(|c| (c.0, c.1.as_str())) != Some((true, turn.user.as_str())) {
            bad.push(format!("차례 {n}: 질문 카드 {question:?}"));
        }
        match answer {
            Some((false, text, error, partial, agent)) => {
                for want in &e.answer_contains {
                    if !text.contains(want.as_str()) {
                        bad.push(format!("차례 {n}: 답에 「{want}」 이(가) 없다: {text}"));
                    }
                }
                if let Some(want) = e.chat_error
                    && error.is_some() != want
                {
                    bad.push(format!("차례 {n}: 답 카드 오류 {error:?} (기대 {want})"));
                }
                if *partial {
                    bad.push(format!("차례 {n}: 답이 끝까지 오지 않은 것으로 표시됐다"));
                }
                if !agent {
                    bad.push(format!("차례 {n}: 답 카드에 에이전트 표시가 없다"));
                }
            }
            other => bad.push(format!("차례 {n}: 답 카드 {other:?}")),
        }
        // 모델에게 준 도구: 읽기 도구는 늘, 쓰기 도구는 허락한 대화에만
        let offered = provider.offered.lock().unwrap().clone();
        if !offered.iter().any(|t| t == "read_document") {
            bad.push(format!("차례 {n}: 모델에게 읽기 도구를 주지 않았다: {offered:?}"));
        }
        if offered.iter().any(|t| t == "replace_all") != sc.session.write {
            bad.push(format!("차례 {n}: 쓰기 도구 제공 여부가 설정({})과 다르다: {offered:?}", sc.session.write));
        }
        // 도구 결과
        let results = provider.results.lock().unwrap().clone();
        if results.len() != e.results.len() {
            bad.push(format!("차례 {n}: 도구 결과 {}건(기대 {}건): {results:?}", results.len(), e.results.len()));
        }
        for (i, (want, (got, is_error))) in e.results.iter().zip(&results).enumerate() {
            if want.ok == *is_error {
                bad.push(format!("차례 {n} 결과 {i}: 성공 여부가 다르다(기대 ok={}): {got}", want.ok));
            }
            for piece in &want.contains {
                if !got.contains(piece.as_str()) {
                    bad.push(format!("차례 {n} 결과 {i}: 「{piece}」 이(가) 없다: {got}"));
                }
            }
        }
        // 문서
        let doc = text(cx);
        if e.doc_unchanged && doc != before_doc {
            bad.push(format!("차례 {n}: 문서가 바뀌었다: {doc}"));
        }
        bad.extend(doc_shape_problems(e, &doc, &before_doc).into_iter().map(|m| format!("차례 {n}: {m}: {doc}")));
        for piece in &e.doc_contains {
            if !doc.contains(piece.as_str()) {
                bad.push(format!("차례 {n}: 문서에 「{piece}」 이(가) 없다: {doc}"));
            }
        }
        for piece in &e.doc_not_contains {
            if doc.contains(piece.as_str()) {
                bad.push(format!("차례 {n}: 문서에 「{piece}」 이(가) 남아 있다: {doc}"));
            }
        }
        if let Some(steps) = e.undo_steps {
            for _ in 0..steps {
                run_command(cx, &h, "edit.undo");
            }
            if text(cx) != before_doc {
                bad.push(format!("차례 {n}: 실행 취소 {steps}번으로 돌아오지 않는다: {}", text(cx)));
            }
        }
    }
    cx.update(|cx| drop(cx.remove_global::<crate::ext::ai_providers::ProviderForTest>()));
    bad
}

/// 시나리오 파일이 모두 읽히고, 대본이 형식에 맞는다(도구 이름이 채팅 에이전트가 쓰는 도구, 차례마다 `say` 로 끝남).
#[test]
fn chat_scenarios_are_well_formed() {
    let all = load_scenarios();
    assert!(all.len() >= 3, "시나리오 {}개", all.len());
    let mut ids = std::collections::BTreeSet::new();
    for (file, s) in &all {
        assert!(ids.insert(s.id.clone()), "{file}: id 가 겹친다 {}", s.id);
        assert!(!s.title.is_empty() && !s.category.is_empty() && !s.doc.is_empty() && !s.turn.is_empty(), "{file}");
        assert!(matches!(s.session.scope.as_str(), "current" | "all") && matches!(s.session.permission.as_str(), "allow" | "deny"), "{file}: {:?}", s.session);
        for t in &s.turn {
            assert!(!t.user.trim().is_empty(), "{file}: 빈 문장");
            if s.session.permission == "allow" {
                assert!(t.model.last().is_some_and(|m| m.say.is_some()), "{file}: 차례는 say 로 끝나야 한다");
            }
            for m in &t.model {
                assert!(m.call.is_some() != m.say.is_some(), "{file}: 걸음은 call 또는 say 하나: {m:?}");
                if let Some(name) = &m.call {
                    let known = md_studio_mcp::agent::AGENT_TOOLS.contains(&name.as_str()) || md_studio_mcp::agent::AGENT_WRITE_TOOLS.contains(&name.as_str());
                    assert!(known, "{file}: 채팅 에이전트에 없는 도구 {name}");
                }
                assert!(m.confirm.as_deref().is_none_or(|c| matches!(c, "allow" | "deny")), "{file}: {m:?}");
            }
        }
    }
}

/// 대본 실행기: 시나리오 하나 = 시험 하나(앱을 시나리오마다 새로 띄운다). 어긋난 것은 모아 한꺼번에 보인다.
fn scripted(cx: &mut TestAppContext, file: &str) {
    let (_, sc) = load_scenarios().into_iter().find(|(f, _)| f == file).unwrap_or_else(|| panic!("시나리오 파일이 없다: {file}"));
    let bad = run_scripted(cx, &sc);
    assert!(bad.is_empty(), "{file} — {}:
  {}", sc.title, bad.join("
  "));
}

/// 시나리오 파일마다 시험 하나. 파일을 더하면 여기에도 한 줄 더한다([`every_scenario_file_has_a_test`] 가 지킨다).
macro_rules! scenario_tests {
    ($($name:ident => $file:literal),* $(,)?) => {
        $(
            #[gpui::test]
            fn $name(cx: &mut TestAppContext) {
                scripted(cx, $file);
            }
        )*
        const SCENARIO_FILES: &[&str] = &[$($file),*];
    };
}

scenario_tests! {
    scenario_01_summarize_read => "01-summarize-read.toml",
    scenario_02_read_tools_sweep => "02-read-tools-sweep.toml",
    scenario_09_fix_typos_allow => "09-fix-typos-allow.toml",
    scenario_10_write_tools_sweep => "10-write-tools-sweep.toml",
    scenario_11_number_and_append => "11-number-and-append.toml",
    scenario_12_tables => "12-tables.toml",
    scenario_14_autofix_and_format => "14-autofix-and-format.toml",
    scenario_15_footnote_and_math => "15-footnote-and-math.toml",
    scenario_16_section_and_replace_all => "16-section-and-replace-all.toml",
    scenario_17_permission_declined => "17-permission-declined.toml",
    scenario_18_write_declined => "18-write-declined.toml",
    scenario_23_bad_arguments => "23-bad-arguments.toml",
}

/// 폴더의 시나리오 파일은 모두 시험에 걸려 있다(모아 검토 시나리오는 2단계 — 그때까지는 여기서 뺀다).
#[test]
fn every_scenario_file_has_a_test() {
    for (file, sc) in load_scenarios() {
        assert!(sc.session.review || SCENARIO_FILES.contains(&file.as_str()), "시험 목록에 없는 시나리오: {file}");
    }
}

// ── 실제 모델 실행기(docs/89 4단계) ─────────────────────────────────────────────────────────

/// 실제 시간으로 기다린다(모델·CLI·MCP 서버는 다른 스레드에서 돈다): 앞 작업을 돌리고 시험 시계도 조금씩 밀어 준다(0.5초 사본 갱신·
/// 채팅 틱이 돌게). `secs` 안에 `done` 이 참이 되면 참.
fn wait_real(cx: &mut TestAppContext, secs: u64, mut done: impl FnMut(&mut TestAppContext) -> bool) -> bool {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        if done(cx) {
            return true;
        }
        if start.elapsed() > Duration::from_secs(secs) {
            return false;
        }
        cx.executor().advance_clock(Duration::from_millis(100));
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// 시나리오 하나를 **실제 모델**로 돌린다: 채팅 창에 같은 문장을 넣고 보내고, 권한 카드·쓰기 확인 창에 시나리오대로 답하고, 끝날
/// 때까지 기다려 느슨한 기대(`any_of_tools`·문서 글·오류 표시)만 본다. 대본(`turn.model`)은 확인 창의 답을 정하는 데만 쓴다.
///
/// 사람이 돌린다(문서 글이 그 제공자에게 간다 — 시나리오의 문서는 지어낸 견본이다):
/// `MD_LIVE_AI=codex|claude|gemini|ollama MD_LIVE_ID=<시나리오 id> cargo test -p md-studio --bin MDStudio live_chat_scenario -- --ignored --nocapture`
/// CLI 제공자는 다리가 있어야 한다: `cargo build -p lumi-mcp-bridge` 가 만든 `<target>/debug/lumi-mcp-bridge.exe` 를 디버그 빌드가 찾는다(`package::bridge_candidates`). 선택: `MD_LIVE_MODEL`,
/// `MD_LIVE_TIMEOUT`(초, 기본 240), `MD_LIVE_REPORT`(결과를 덧붙일 Markdown 파일).
#[gpui::test]
#[ignore = "실제 모델(사람이 돌린다)"]
fn live_chat_scenario(cx: &mut TestAppContext) {
    use md_studio_ai::preset::AiPreset;
    let (Ok(which), Ok(id)) = (std::env::var("MD_LIVE_AI"), std::env::var("MD_LIVE_ID")) else {
        println!("MD_LIVE_AI(codex|claude|gemini|ollama) 와 MD_LIVE_ID(시나리오 id) 를 주어야 한다");
        return;
    };
    let preset = match which.as_str() {
        "codex" => AiPreset::CodexCli,
        "claude" => AiPreset::ClaudeCli,
        "gemini" => AiPreset::GeminiCli,
        _ => AiPreset::OpenAiCompatible,
    };
    let timeout: u64 = std::env::var("MD_LIVE_TIMEOUT").ok().and_then(|v| v.parse().ok()).unwrap_or(240);
    let (file, sc) = load_scenarios().into_iter().find(|(_, s)| s.id == id).unwrap_or_else(|| panic!("시나리오가 없다: {id}"));
    if !sc.live {
        println!("[{which}] {file}: 대본 전용 시나리오라 건너뛴다");
        return;
    }
    let h = start(cx);
    let original = sc.doc[0].text.clone();
    set_text(cx, &h, &original, 0..0);
    let (all_docs, write) = (sc.session.scope == "all", sc.session.write);
    let model = std::env::var("MD_LIVE_MODEL").ok();
    cx.update(|cx| {
        crate::ext::ext_prefs::update_ext(cx, move |e| {
            e.ai.preset = Some(preset);
            if !e.ai.cli_consent.contains(&preset) {
                e.ai.cli_consent.push(preset);
            }
            if let Some(m) = model.clone() {
                e.ai.endpoints.entry(preset.key().to_string()).or_default().model = m;
            }
            e.ai.agent.all_docs = all_docs;
            e.ai.agent.allow_write = write;
            e.ai.agent.review = false;
        })
    });
    show_ai_chat(cx, &h);
    let panel = chat_panel(cx);
    cx.update(|cx| panel.update(cx, |p, cx| p.set_agent_for_test(true, cx)));
    let input = cx.read(|cx| panel.read(cx).input_for_test());
    let dialog_open = |cx: &mut TestAppContext| cx.update_window(h.window, |_, window, cx| gpui_kit::component::WindowExt::has_active_dialog(window, cx)).unwrap();
    let mut rows: Vec<String> = Vec::new();
    for (n, turn) in sc.turn.iter().enumerate() {
        let started = Instant::now();
        let mut bad: Vec<String> = Vec::new();
        let before_cards = cx.read(|cx| panel.read(cx).cards_for_test().1.len());
        let before_doc = text(cx);
        // 확인 창의 답: 대본에 거절이 있으면 모두 거절, 아니면 모두 허락
        let deny_writes = turn.model.iter().any(|s| s.confirm.as_deref() == Some("deny"));
        let q = turn.user.clone();
        cx.update_window(h.window, |_, window, cx| input.update(cx, |s, cx| s.set_value(q, window, cx))).unwrap();
        click_on(cx, &h, "md-ai-send");
        let asked = wait_real(cx, 30, |cx| {
            frame(cx, &h);
            dialog_open(cx) || cx.read(|cx| panel.read(cx).cards_for_test().1.len()) > before_cards
        });
        assert!(asked, "권한 카드도 대화 카드도 나오지 않았다");
        let mut tools_line = String::new();
        let mut answer = String::new();
        if bounds_of(cx, &h, "aiagent-start").is_some() && sc.session.permission == "deny" {
            click_on(cx, &h, "aiagent-cancel");
            if cx.read(|cx| panel.read(cx).cards_for_test().1.len()) != before_cards || text(cx) != before_doc {
                bad.push("권한을 거절했는데 대화가 시작됐거나 문서가 바뀌었다".into());
            }
        } else {
            if bounds_of(cx, &h, "aiagent-start").is_some() {
                click_on(cx, &h, "aiagent-start");
            }
            let mut confirms = 0;
            let finished = wait_real(cx, timeout, |cx| {
                frame(cx, &h);
                if cx.read(|cx| cx.has_global::<crate::ext::mcp_ui::WriteConfirmForTest>()) {
                    let submit = cx.update(|cx| cx.remove_global::<crate::ext::mcp_ui::WriteConfirmForTest>().0);
                    if deny_writes {
                        gpui::VisualTestContext::from_window(h.window, cx).simulate_keystrokes("escape");
                    } else {
                        cx.update_window(h.window, |_, window, cx| submit.run(window, cx)).unwrap();
                    }
                    confirms += 1;
                    return false;
                }
                cx.read(|cx| {
                    let (running, cards) = panel.read(cx).cards_for_test();
                    !running && cards.len() > before_cards
                })
            });
            let (_, cards) = cx.read(|cx| panel.read(cx).cards_for_test());
            if !finished {
                bad.push(format!("{timeout}초 안에 끝나지 않았다"));
            }
            let e = &turn.expect;
            match cards.last() {
                Some((false, text, error, partial, _)) => {
                    answer = text.clone();
                    if let Some(want) = e.chat_error
                        && error.is_some() != want
                    {
                        bad.push(format!("답 카드 오류: {error:?}"));
                    }
                    if *partial && finished {
                        bad.push("답이 끝까지 오지 않았다".into());
                    }
                    if text.trim().is_empty() && error.is_none() {
                        bad.push("빈 답".into());
                    }
                }
                other => bad.push(format!("답 카드가 없다: {other:?}")),
            }
            // 불린 도구(답 카드 아래 도구 요약 — 이름·성공 여부)
            let note = cx.read(|cx| panel.read(cx).last_tool_note_for_test());
            tools_line = note.as_ref().map(|n| n.0.clone()).unwrap_or_default();
            let called = note.map(|n| format!("{} {}", n.0, n.1)).unwrap_or_default();
            for group in &e.any_of_tools {
                if !group.iter().any(|t| called.contains(t.as_str())) {
                    bad.push(format!("이 가운데 하나도 부르지 않았다: {group:?}"));
                }
            }
            let doc = text(cx);
            if (e.doc_unchanged || deny_writes) && doc != before_doc {
                bad.push("문서가 바뀌었다".into());
            }
            if !deny_writes {
                bad.extend(doc_shape_problems(e, &doc, &before_doc));
            }
            if !deny_writes {
                for piece in e.live_doc_contains.as_ref().unwrap_or(&e.doc_contains) {
                    if !doc.contains(piece.as_str()) {
                        bad.push(format!("문서에 「{piece}」 이(가) 없다"));
                    }
                }
                // 느슨한 기대를 따로 적은 시나리오는 「없어야 할 글」도 대본에 매인 것이라 보지 않는다
                for piece in e.doc_not_contains.iter().filter(|_| e.live_doc_contains.is_none()) {
                    if doc.contains(piece.as_str()) {
                        bad.push(format!("문서에 「{piece}」 이(가) 남아 있다"));
                    }
                }
            }
            if confirms > 0 {
                tools_line.push_str(&format!(" · 확인 창 {confirms}번"));
            }
        }
        let verdict = if bad.is_empty() { "통과".to_string() } else { format!("실패: {}", bad.join(" / ")) };
        let short: String = answer.replace('\n', " ").chars().take(120).collect();
        println!("[{which}] {file} 차례 {n}: {verdict}\n  도구: {tools_line}\n  답: {short}\n  문서:\n{}", text(cx));
        rows.push(format!("| {} | {} | {} | {} | {:.0} | {} |", sc.id, sc.title, tools_line.replace('|', "/"), verdict.replace('|', "/"), started.elapsed().as_secs_f32(), short.replace('|', "/")));
    }
    if let Ok(report) = std::env::var("MD_LIVE_REPORT") {
        use std::io::Write as _;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(report).expect("보고서 파일");
        for r in &rows {
            writeln!(f, "{r}").unwrap();
        }
    }
}
