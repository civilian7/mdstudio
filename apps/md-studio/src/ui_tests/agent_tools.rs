//! (2026-11-10) AI 채팅 에이전트 길 끝까지: 채팅 패널이 쓰는 `ai_agent::start_http` + `run_converse` 를 대본대로 답하는 가짜
//! 제공자로 돌려, 모델이 도구를 부르면 앱이 **열린 문서를 실제로 읽어** 결과를 돌려주고 대화가 끝나는지 본다. 권한 카드·보내기
//! 단추(화면 조작)와 실제 모델은 거치지 않는다.

use std::sync::{Arc, Mutex};

use lumi_ai::{AiError, Block, Message, Provider, ProviderConfig, ProviderKind, Request, Role, StopReason};

use super::*;

/// 대본: 1번째 요청 → `get_outline`·`read_document` 를 부른다. 2번째 요청 → 받은 도구 결과를 적어 두고 답한다.
struct Scripted {
    config: ProviderConfig,
    /// (요청마다 본 도구 이름들, 시스템 글, 도구 결과 글들).
    seen: Mutex<Vec<(Vec<String>, String, Vec<(String, bool)>)>>,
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
    async fn attempt(&self, req: &Request, _em: &mut lumi_ai::Emitter<'_>) -> Result<lumi_ai::types::Response, AiError> {
        let results: Vec<(String, bool)> = req
            .messages
            .iter()
            .flat_map(|m| m.content.iter())
            .filter_map(|b| match b {
                Block::ToolResult { content, is_error, .. } => Some((content.clone(), *is_error)),
                _ => None,
            })
            .collect();
        let round = {
            let mut seen = self.seen.lock().unwrap();
            seen.push((req.tools.iter().map(|t| t.name.clone()).collect(), req.system.clone(), results));
            seen.len()
        };
        let (message, stop) = if round == 1 {
            let call = |id: &str, name: &str, input: serde_json::Value| Block::ToolUse { id: id.into(), name: name.into(), input, extra: None };
            let content = vec![
                call("c1", "get_outline", serde_json::json!({})),
                call("c2", "read_document", serde_json::json!({})),
                // 쓰기 도구·없는 도구는 거절되어야 한다
                call("c3", "insert_text", serde_json::json!({ "text": "x" })),
            ];
            (Message { role: Role::Assistant, content }, StopReason::ToolUse)
        } else {
            (Message::assistant("문서를 읽었습니다."), StopReason::EndTurn)
        };
        Ok(lumi_ai::types::Response { message, stop, usage: Default::default(), model: None })
    }
}

struct Sink {
    done: Option<Result<(), String>>,
}

#[gpui::test]
fn chat_agent_reads_the_open_document_through_tools(cx: &mut TestAppContext) {
    let h = start(cx);
    let src = "# 비밀 문서\n\n암호 낱말은 **고래**입니다.\n\n## 둘째 절\n\n끝.\n";
    set_text(cx, &h, src, 0..0);
    let provider = Arc::new(Scripted { config: ProviderConfig::new(ProviderKind::OpenAiCompatible), seen: Default::default() });
    // 채팅 패널과 같은 차례: 세션(지금 문서만) → 도구 실행기·안내 → 도구 왕복
    let (run, handler, note) = cx.update(|cx| crate::ext::ai_agent::start_http(false, Default::default(), cx)).expect("에이전트 세션");
    assert!(note.contains("read-only"), "{note}");
    let sink = cx.update(|cx| cx.new(|_| Sink { done: None }));
    let p: Arc<dyn Provider> = provider.clone();
    let task = cx.update(|cx| {
        sink.update(cx, |_, cx| {
            let req = Request { system: "You help with documents.".into(), messages: vec![Message::user("문서에 뭐가 있나요?")], ..Default::default() };
            crate::ext::ai_agent::run_converse(
                gpui::Task::ready(Ok(p)),
                req,
                handler,
                note,
                lumi_ai::CancellationToken::new(),
                cx.weak_entity(),
                cx,
                |_: &mut Sink, _, _| {},
                |s: &mut Sink, r, _| s.done = Some(r),
            )
        })
    });
    wait_until(cx, "에이전트 대화 끝", |cx| cx.read(|cx| sink.read(cx).done.is_some()));
    drop(task);
    assert_eq!(cx.read(|cx| sink.read(cx).done.clone()), Some(Ok(())));
    let seen = provider.seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 2, "도구 왕복 한 번 + 마지막 답");
    // 모델에게 준 도구 = 읽기 도구만(쓰기·실행 도구는 없다), 시스템 글에 도구 안내
    let mut offered = seen[0].0.clone();
    offered.sort();
    let mut want: Vec<String> = md_studio_mcp::agent::AGENT_TOOLS.iter().map(|s| s.to_string()).collect();
    want.sort();
    assert_eq!(offered, want);
    assert!(seen[0].1.contains("read-only tools"), "{}", seen[0].1);
    // 두 번째 요청에 도구 결과 셋: 목차·본문은 실제 문서에서, 쓰기 도구는 오류
    let results = &seen[1].2;
    assert_eq!(results.len(), 3, "{results:?}");
    assert!(!results[0].1 && results[0].0.contains("비밀 문서") && results[0].0.contains("둘째 절"), "목차: {}", results[0].0);
    assert!(!results[1].1 && results[1].0.contains("고래"), "본문: {}", results[1].0);
    assert!(results[1].0.contains("_notice"), "결과는 자료라는 표시: {}", results[1].0);
    assert!(results[2].1, "쓰기 도구는 거절: {:?}", results[2]);
    // 편집기 글이 바뀌면 도구가 새 글을 본다(0.5초마다 사본 갱신) — 세션이 살아 있는 동안
    // 끝난 대화의 도구 요약(답 카드 아래 한 줄): 성공 둘 + 거절 하나, 값·인자는 없다
    let (line, tip) = crate::ext::ai_agent::tools_summary(&run.session).expect("도구 요약");
    assert!(line.contains("3") && line.contains("get_outline ✓") && line.contains("read_document ✓") && line.contains("insert_text ✗"), "{line}");
    assert_eq!(tip.lines().count(), 3, "{tip}");
    assert!(!line.contains("고래") && !tip.contains("고래"));
    drop(run);
    assert_eq!(text(cx), src, "에이전트는 문서를 바꾸지 않는다");
}

/// 대본: 1번째 요청 → `replace_all`(쓰기 도구)을 부른다. 2번째 요청 → 받은 결과를 적고 답한다.
struct Writer {
    /// 1번째 요청에서 부를 쓰기 도구들(이름, 인자).
    calls: Vec<(&'static str, serde_json::Value)>,
    config: ProviderConfig,
    seen: Mutex<Vec<(Vec<String>, String, Vec<(String, bool)>)>>,
}

#[async_trait::async_trait]
impl Provider for Writer {
    fn kind(&self) -> ProviderKind {
        ProviderKind::OpenAiCompatible
    }
    fn model(&self) -> &str {
        "writer"
    }
    fn config(&self) -> &ProviderConfig {
        &self.config
    }
    async fn attempt(&self, req: &Request, _em: &mut lumi_ai::Emitter<'_>) -> Result<lumi_ai::types::Response, AiError> {
        let results: Vec<(String, bool)> = req
            .messages
            .iter()
            .flat_map(|m| m.content.iter())
            .filter_map(|b| match b {
                Block::ToolResult { content, is_error, .. } => Some((content.clone(), *is_error)),
                _ => None,
            })
            .collect();
        let round = {
            let mut seen = self.seen.lock().unwrap();
            seen.push((req.tools.iter().map(|t| t.name.clone()).collect(), req.system.clone(), results));
            seen.len()
        };
        let (message, stop) = if round == 1 {
            let content = self.calls.iter().enumerate().map(|(i, (name, input))| Block::ToolUse { id: format!("w{i}"), name: (*name).into(), input: input.clone(), extra: None }).collect();
            (Message { role: Role::Assistant, content }, StopReason::ToolUse)
        } else {
            (Message::assistant("바꿨습니다."), StopReason::EndTurn)
        };
        Ok(lumi_ai::types::Response { message, stop, usage: Default::default(), model: None })
    }
}

/// 쓰기를 허락한 대화(권한 카드의 「문서 고치기 도구도 허용」): 모델이 쓰기 도구를 부르면 확인 창이 뜨고, `allow` 대로 허락하거나
/// 거절한다. 돌려주는 값 = (끝난 뒤 문서 글, 모델이 받은 도구 결과, 모델에게 준 도구 이름들).
fn run_write_chat(cx: &mut TestAppContext, allow: bool) -> (String, Vec<(String, bool)>, Vec<String>) {
    let h = start(cx);
    set_text(cx, &h, "# 문서\n\n암호 낱말은 고래입니다.\n", 0..0);
    // 호출마다 확인하는 길(모아 검토는 끈다)
    cx.update(|cx| {
        crate::ext::ext_prefs::update_ext(cx, |e| {
            e.ai.agent.allow_write = true;
            e.ai.agent.review = false;
        })
    });
    let provider = Arc::new(Writer { calls: vec![("replace_all", serde_json::json!({ "old": "고래", "new": "상어" }))], config: ProviderConfig::new(ProviderKind::OpenAiCompatible), seen: Default::default() });
    let (run, handler, note) = cx.update(|cx| crate::ext::ai_agent::start_http(false, Default::default(), cx)).expect("에이전트 세션");
    assert!(note.contains("editing tools") && note.contains("confirmation"), "{note}");
    let sink = cx.update(|cx| cx.new(|_| Sink { done: None }));
    let p: Arc<dyn Provider> = provider.clone();
    let task = cx.update(|cx| {
        sink.update(cx, |_, cx| {
            let req = Request { system: "You edit documents.".into(), messages: vec![Message::user("고래를 상어로 바꿔 줘")], ..Default::default() };
            crate::ext::ai_agent::run_converse(
                gpui::Task::ready(Ok(p)),
                req,
                handler,
                note,
                lumi_ai::CancellationToken::new(),
                cx.weak_entity(),
                cx,
                |_: &mut Sink, _, _| {},
                |s: &mut Sink, r, _| s.done = Some(r),
            )
        })
    });
    // 확인 창이 뜰 때까지는 문서가 그대로다
    wait_until(cx, "쓰기 확인 창", |cx| cx.read(|cx| cx.has_global::<crate::ext::mcp_ui::WriteConfirmForTest>()));
    assert!(text(cx).contains("고래"), "허락 전에는 바뀌지 않는다");
    let submit = cx.update(|cx| cx.remove_global::<crate::ext::mcp_ui::WriteConfirmForTest>().0);
    if allow {
        cx.update_window(h.window, |_, window, cx| submit.run(window, cx)).unwrap();
    } else {
        // [취소] 와 같은 길(Esc)
        gpui::VisualTestContext::from_window(h.window, cx).simulate_keystrokes("escape");
    }
    wait_until(cx, "에이전트 대화 끝", |cx| cx.read(|cx| sink.read(cx).done.is_some()));
    drop(task);
    assert_eq!(cx.read(|cx| sink.read(cx).done.clone()), Some(Ok(())));
    let seen = provider.seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 2);
    drop(run);
    (text(cx), seen[1].2.clone(), seen[0].0.clone())
}

#[gpui::test]
fn chat_agent_write_tool_changes_the_document_after_the_user_allows(cx: &mut TestAppContext) {
    let (doc, results, offered) = run_write_chat(cx, true);
    // 읽기 도구 + 고치기 도구가 함께 주어진다(문서 통째 바꾸기·앱 도구는 없다)
    for t in md_studio_mcp::agent::AGENT_WRITE_TOOLS {
        assert!(offered.iter().any(|o| o == t), "{t}: {offered:?}");
    }
    assert!(!offered.iter().any(|o| matches!(o.as_str(), "write_document" | "run_command" | "save_document" | "export")), "{offered:?}");
    assert_eq!(doc, "# 문서\n\n암호 낱말은 상어입니다.\n");
    assert_eq!(results.len(), 1);
    assert!(!results[0].1 && results[0].0.contains("applied"), "{results:?}");
}

#[gpui::test]
fn chat_agent_write_tool_changes_nothing_when_the_user_declines(cx: &mut TestAppContext) {
    let (doc, results, _) = run_write_chat(cx, false);
    assert_eq!(doc, "# 문서\n\n암호 낱말은 고래입니다.\n");
    assert_eq!(results.len(), 1);
    assert!(results[0].1, "거절은 오류로 돌아간다: {results:?}");
}

/// 모아 검토(설정에서 켰을 때 — 기본은 호출마다 확인, 2026-11-13): 쓰기 도구를 불러도 확인 창이 뜨지 않고 문서도 그대로다. 둘째 도구는 첫째가 고친 글을 읽는다. 대화가 끝나면
/// 검토 창에서 고른 것만 들어간다 — `picks` 대로 고르고 [적용](`apply` 가 거짓이면 Esc).
fn run_review_chat(cx: &mut TestAppContext, picks: [bool; 3], apply: bool) -> (String, Vec<(String, bool)>) {
    let h = start(cx);
    set_text(cx, &h, "# 문서\n\n암호 낱말은 고래입니다.\n\n끝.\n", 0..0);
    assert!(!cx.read(|cx| crate::ext::ai_providers::settings(cx).agent.review), "기본은 호출마다 확인");
    cx.update(|cx| {
        crate::ext::ext_prefs::update_ext(cx, |e| {
            e.ai.agent.allow_write = true;
            e.ai.agent.review = true;
        })
    });
    let calls = vec![
        ("replace_all", serde_json::json!({ "old": "고래", "new": "상어" })),
        // 첫째가 고친 글(상어)을 다시 고친다 — 첫째를 거르면 함께 빠진다
        ("replace_all", serde_json::json!({ "old": "상어입니다", "new": "상어였습니다" })),
        ("replace_all", serde_json::json!({ "old": "끝.", "new": "마침." })),
    ];
    let provider = Arc::new(Writer { calls, config: ProviderConfig::new(ProviderKind::OpenAiCompatible), seen: Default::default() });
    let (run, handler, note) = cx.update(|cx| crate::ext::ai_agent::start_http(false, Default::default(), cx)).expect("에이전트 세션");
    assert!(note.contains("collected as proposals"), "{note}");
    let sink = cx.update(|cx| cx.new(|_| Sink { done: None }));
    let p: Arc<dyn Provider> = provider.clone();
    let task = cx.update(|cx| {
        sink.update(cx, |_, cx| {
            let req = Request { system: "You edit documents.".into(), messages: vec![Message::user("고쳐 줘")], ..Default::default() };
            crate::ext::ai_agent::run_converse(
                gpui::Task::ready(Ok(p)),
                req,
                handler,
                note,
                lumi_ai::CancellationToken::new(),
                cx.weak_entity(),
                cx,
                |_: &mut Sink, _, _| {},
                |s: &mut Sink, r, _| s.done = Some(r),
            )
        })
    });
    wait_until(cx, "에이전트 대화 끝", |cx| cx.read(|cx| sink.read(cx).done.is_some()));
    drop(task);
    assert_eq!(cx.read(|cx| sink.read(cx).done.clone()), Some(Ok(())));
    assert!(!cx.read(|cx| cx.has_global::<crate::ext::mcp_ui::WriteConfirmForTest>()), "호출마다 묻지 않는다");
    assert_eq!(text(cx), "# 문서\n\n암호 낱말은 고래입니다.\n\n끝.\n", "검토 전에는 문서가 그대로다");
    let seen = provider.seen.lock().unwrap().clone();
    let proposals = run.take_proposals();
    assert_eq!(proposals.len(), 3);
    drop(run);
    cx.update_window(h.window, |_, window, cx| crate::ext::ai_review::review(proposals, window, cx)).unwrap();
    cx.run_until_parked();
    let hook = cx.update(|cx| cx.remove_global::<crate::ext::ai_review::ReviewForTest>());
    *hook.picks.borrow_mut() = picks.to_vec();
    if apply {
        cx.update_window(h.window, |_, window, cx| hook.submit.run(window, cx)).unwrap();
    } else {
        gpui::VisualTestContext::from_window(h.window, cx).simulate_keystrokes("escape");
    }
    cx.run_until_parked();
    (text(cx), seen[1].2.clone())
}

#[gpui::test]
fn chat_agent_review_applies_all_proposals_together(cx: &mut TestAppContext) {
    let (doc, results) = run_review_chat(cx, [true, true, true], true);
    assert_eq!(doc, "# 문서\n\n암호 낱말은 상어였습니다.\n\n마침.\n");
    // 모델은 세 번 모두 성공으로 받는다(둘째는 첫째가 고친 글을 읽었다)
    assert_eq!(results.len(), 3);
    assert!(results.iter().all(|r| !r.1), "{results:?}");
}

#[gpui::test]
fn chat_agent_review_applies_only_the_picked_proposals(cx: &mut TestAppContext) {
    // 첫째를 거르면 그 위에 얹힌 둘째도 빠지고, 다른 자리의 셋째만 들어간다
    let (doc, _) = run_review_chat(cx, [false, true, true], true);
    assert_eq!(doc, "# 문서\n\n암호 낱말은 고래입니다.\n\n마침.\n");
}

#[gpui::test]
fn chat_agent_review_keeps_the_first_and_drops_the_rest(cx: &mut TestAppContext) {
    let (doc, _) = run_review_chat(cx, [true, false, false], true);
    assert_eq!(doc, "# 문서\n\n암호 낱말은 상어입니다.\n\n끝.\n");
}

#[gpui::test]
fn chat_agent_review_cancel_changes_nothing(cx: &mut TestAppContext) {
    let (doc, _) = run_review_chat(cx, [true, true, true], false);
    assert_eq!(doc, "# 문서\n\n암호 낱말은 고래입니다.\n\n끝.\n");
}
