//! 따라하기 45-tut-agents(「AI 에이전트(Claude·Codex·Gemini CLI)로 MDStudio 조작하기」, docs/100 11.3·11.4절): 쪽의 **예제 요청
//! 표**를 실제 MCP 클라이언트처럼 확인한다(2026-11-20 45-tut-claude 에서 이름을 바꿈 — 예제 표는 네 에이전트 공통).
//!
//! - 서버: 앱의 MCP 도구(`mcp_ui::install` — 켜진 서버와 같은 문서 사본·확인 창·앱 도구 통로)를 `DocServer` 로 127.0.0.1 임의 포트에
//!   연다(토큰은 시험이 만든 값 — 키 저장소를 읽지 않는다). Claude Desktop·Claude Code·Codex·Gemini CLI 는 모두 같은 stdio 다리
//!   (`MDStudio.MCP`)를 거쳐 같은 주소에 같은 Streamable HTTP JSON-RPC 를 보낸다(다리 왕복은 `crates/net/mcp-bridge/tests/bridge.rs`).
//! - 클라이언트: `initialize` → `notifications/initialized` → `tools/list` → 예제마다 에이전트가 부를 `tools/call` 을 차례대로.
//!   확인 창이 뜨면 시험이 [확인]을 누르고(사람의 허락), 그 호출에 확인 창이 떴는지 기록한다.
//! - 짝 검사: 쪽(ko·en)의 예제 표 둘째 칸(「에이전트가 보통 쓰는 도구」)의 도구 이름 차례 = 시험이 실제로 부른 차례, 셋째 칸이
//!   「확인 창」으로 시작하는 줄 = 시험에서 확인 창이 뜬 예제. 에이전트가 그 문장으로 꼭 그 도구를 부르는지는 보장하지 않는다
//!   (쪽은 「보통」이라고 쓴다) — 확인하는 것은 그 도구 호출의 결과가 쪽에 적힌 대로라는 것이다.

use serde_json::{Value as J, json};

use super::mcp_review::{approve_any, caret_ranges, spin_until};
use super::*;

const PAGE: &str = "45-tut-agents.md";

/// 실제 HTTP 로 붙는 MCP 클라이언트(Streamable HTTP, 세션 머리 `Mcp-Session-Id`).
struct Client {
    url: String,
    token: String,
    session: Option<String>,
    id: i64,
    /// 예제마다 부른 도구 이름과, 그 예제에서 확인 창이 떴는지.
    examples: Vec<(Vec<String>, bool)>,
}

/// SSE `data:` 줄 또는 JSON 한 덩어리에서 그 id 의 JSON-RPC 응답.
fn reply_of(body: &str, id: i64) -> Option<J> {
    let mut found = None;
    for chunk in std::iter::once(body).chain(body.lines().filter_map(|l| l.strip_prefix("data:"))) {
        if let Ok(v) = serde_json::from_str::<J>(chunk.trim())
            && v["id"] == id
        {
            found = Some(v);
        }
    }
    found
}

impl Client {
    /// 요청 하나를 보내고(앱의 tokio 런타임) 답을 기다린다. 기다리는 동안 확인 창이 뜨면 [확인] — 눌렀으면 참.
    fn post(&mut self, cx: &mut TestAppContext, h: &Harness, body: J) -> (Option<(Option<String>, String)>, bool) {
        let (url, token, session) = (self.url.clone(), self.token.clone(), self.session.clone());
        let task = crate::ext::ai_ui::runtime().spawn(async move {
            let mut r = reqwest::Client::new()
                .post(&url)
                .header("Authorization", format!("Bearer {token}"))
                .header("Accept", "application/json, text/event-stream")
                .header("Content-Type", "application/json")
                .header("MCP-Protocol-Version", "2025-06-18");
            if let Some(s) = session {
                r = r.header("Mcp-Session-Id", s);
            }
            let resp = r.body(body.to_string()).send().await.map_err(|e| e.to_string())?;
            if !resp.status().is_success() {
                return Err(format!("HTTP {}", resp.status()));
            }
            let sid = resp.headers().get("mcp-session-id").and_then(|v| v.to_str().ok()).map(str::to_string);
            Ok((sid, resp.text().await.map_err(|e| e.to_string())?))
        });
        let mut approved = false;
        spin_until(cx, "MCP HTTP 답", |cx| {
            if approve_any(cx, h) {
                approved = true;
            }
            task.is_finished()
        });
        let out = crate::ext::ai_ui::runtime().block_on(task).unwrap().unwrap_or_else(|e| panic!("MCP 요청 실패: {e}"));
        (Some(out), approved)
    }

    fn request(&mut self, cx: &mut TestAppContext, h: &Harness, method: &str, params: J) -> (J, bool) {
        self.id += 1;
        let id = self.id;
        let (out, approved) = self.post(cx, h, json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let (sid, body) = out.unwrap();
        if self.session.is_none() {
            self.session = sid;
        }
        let v = reply_of(&body, id).unwrap_or_else(|| panic!("{method}: id {id} 의 답이 없다 — {body}"));
        (v, approved)
    }

    fn connect(cx: &mut TestAppContext, h: &Harness, url: String, token: String) -> (Self, Vec<String>) {
        let mut c = Client { url, token, session: None, id: 0, examples: Vec::new() };
        let (init, _) = c.request(cx, h, "initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "tutorial-test", "version": "1" } }));
        assert_eq!(init["result"]["serverInfo"]["name"], "MDStudio", "{init}");
        assert!(c.session.is_some(), "세션 머리");
        c.post(cx, h, json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        let (list, _) = c.request(cx, h, "tools/list", json!({}));
        let names = list["result"]["tools"].as_array().unwrap().iter().filter_map(|t| t["name"].as_str().map(str::to_string)).collect();
        (c, names)
    }

    /// 새 예제를 시작한다(쪽 예제 표의 한 줄).
    fn example(&mut self) {
        self.examples.push((Vec::new(), false));
    }

    /// `tools/call` — 오류면 실패. 결과의 `structuredContent`.
    fn call(&mut self, cx: &mut TestAppContext, h: &Harness, tool: &str, args: J) -> J {
        let (v, approved) = self.request(cx, h, "tools/call", json!({ "name": tool, "arguments": args }));
        assert!(v.get("error").is_none() && v["result"]["isError"] != true, "{tool}: {v}");
        let ex = self.examples.last_mut().expect("example() 먼저");
        ex.0.push(tool.to_string());
        ex.1 |= approved;
        v["result"]["structuredContent"].clone()
    }
}

/// 언어별 연습 파일과 예제 값.
struct Lang {
    lang: &'static str,
    doc: &'static str,
    form: &'static str,
    template: &'static str,
    /// 2번 예제: 다듬기 전 문단의 머리, 다듬은 문단.
    polished: &'static str,
    /// 4번 예제: 고칠 제목(앞뒤).
    bad_heading: (&'static str, &'static str),
    /// 6번 예제: 지울 절 제목.
    notes: &'static str,
    /// 8번 예제: values(반복 블록은 객체 목록), 템플릿의 사용자 정의 토큰(반복 블록 밖)·반복 블록 이름, 새 문서에 들어갈 글.
    values: J,
    tokens: &'static [&'static str],
    repeat: &'static str,
    filled: &'static [&'static str],
}

fn lang(l: &str) -> Lang {
    if l == "en" {
        Lang {
            lang: "en",
            doc: "Weekly report.md",
            form: "forms/Quote.md",
            template: "Quote",
            polished: "I fixed the awkward sentences and missing steps in the tutorial drafts and sent them to two teammates for comments.",
            bad_heading: ("##Next week", "## Next week"),
            notes: "## Notes",
            values: json!({ "client": "Hanbit Trading", "items": [{ "item": "Keyboard", "quantity": "2", "amount": "$30" }, { "item": "Mouse", "quantity": "1", "amount": "$10" }] }),
            tokens: &["client"],
            repeat: "items",
            filled: &["- To: Hanbit Trading\n", "|---|---|---|\n| Keyboard | 2 | $30 |\n| Mouse | 1 | $10 |\n\n"],
        }
    } else {
        Lang {
            lang: "ko",
            doc: "주간 보고.md",
            form: "양식/견적서.md",
            template: "우리 견적서",
            polished: "설명서 따라하기 원고의 어색한 표현과 빠진 단계를 고치고, 팀원 두 명에게 보내 의견을 받았습니다.",
            bad_heading: ("##다음 주 계획", "## 다음 주 계획"),
            notes: "## 참고 메모",
            values: json!({ "고객": "한빛상사", "품목": [{ "이름": "키보드", "수량": "2개", "금액": "30,000원" }, { "이름": "마우스", "수량": "1개", "금액": "10,000원" }] }),
            tokens: &["고객"],
            repeat: "품목",
            filled: &["- 받는 곳: 한빛상사 귀중\n", "|---|---|---|\n| 키보드 | 2개 | 30,000원 |\n| 마우스 | 1개 | 10,000원 |\n\n"],
        }
    }
}

/// 화면 칸 수(한글 2칸 — 표 정렬 확인용).
fn cells_wide(s: &str) -> usize {
    s.chars().map(|c| if matches!(c, '\u{1100}'..='\u{115F}' | '\u{3130}'..='\u{318F}' | '\u{AC00}'..='\u{D7A3}') { 2 } else { 1 }).sum()
}

/// 1부터의 줄 번호(그 글로 시작하는 첫 줄).
fn line_of(text: &str, head: &str) -> usize {
    text.lines().position(|l| l.starts_with(head)).unwrap_or_else(|| panic!("「{head}」 줄이 없다:\n{text}")) + 1
}

/// 쪽의 예제 표들(머리 칸 둘째가 「에이전트가 보통 쓰는 도구」)에서 줄마다 (도구 이름 차례, 셋째 칸이 확인 창으로 시작하는가).
fn page_examples(text: &str, lang: &str) -> Vec<(Vec<String>, bool)> {
    let (tools_head, confirm_head) = if lang == "en" { ("Tools the agent usually uses", "Confirmation") } else { ("에이전트가 보통 쓰는 도구", "확인 창") };
    let mut out = Vec::new();
    let mut in_table = false;
    for l in text.lines() {
        let cells: Vec<&str> = l.trim().trim_matches('|').split('|').map(str::trim).collect();
        if !l.trim_start().starts_with('|') {
            in_table = false;
            continue;
        }
        if cells.get(1) == Some(&tools_head) {
            in_table = true;
            continue;
        }
        if !in_table || cells.iter().all(|c| c.chars().all(|ch| ch == '-' || ch == ':')) {
            continue;
        }
        let tools: Vec<String> = cells.get(1).unwrap_or(&"").split('`').skip(1).step_by(2).map(str::to_string).collect();
        let confirm = cells.get(2).is_some_and(|c| c.starts_with(confirm_head));
        out.push((tools, confirm));
    }
    out
}

/// 예제 요청 8개를 그 언어의 연습 파일로 차례대로 해 본다. 돌려주는 것: 예제마다 (부른 도구, 확인 창이 떴나).
fn run_examples(cx: &mut TestAppContext, l: &Lang) -> Vec<(Vec<String>, bool)> {
    let h = start(cx);
    // 연습 파일: [연습 파일 열기]가 복사하는 것과 같은 원본(설치 폴더 resources\tutorials\45-tut-agents\<언어>)
    let src = crate::resources::Kind::Tutorials.source().join("45-tut-agents").join(l.lang);
    let dir = h.work().join("MDStudio 따라하기").join("45-tut-agents");
    md_studio_scripts::samples::copy_tree(&src, &dir).unwrap();
    let doc_path = dir.join(l.doc);
    let a = area(cx);
    let p = doc_path.clone();
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![p], window, cx))).unwrap();
    settle(cx, &h);
    assert!(tab_title(cx).contains(l.doc), "{}", tab_title(cx));
    // 5단계에서 만든 내 템플릿(시나리오 tut-45-agents 가 템플릿 창으로 만든다 — 여기서는 같은 글을 내 템플릿 폴더에 둔다)
    let tpl_dir = cx.read(|cx| crate::manage::template_manager::user_dir(md_studio_manage::templates::Kind::Document, cx)).expect("내 템플릿 폴더");
    std::fs::create_dir_all(&tpl_dir).unwrap();
    std::fs::write(tpl_dir.join(format!("{}.md", l.template)), std::fs::read_to_string(dir.join(l.form)).unwrap()).unwrap();

    // 1단계: MCP 서버 켜기 + 쓰기 도구 허용 — 켜진 서버와 같은 도구 처리기를 임의 포트로 연다
    let (tools, _tasks) = cx.update(|cx| crate::ext::mcp_ui::install(true, cx));
    let token = md_studio_mcp::new_token();
    let tok = token.clone();
    let server = crate::ext::ai_ui::runtime().block_on(async move { md_studio_mcp::DocServer::start(0, tok, tools).await }).unwrap();
    // 3단계: 연결 확인 — 도구 목록에 읽기·쓰기 도구가 다 있다
    let (mut c, names) = Client::connect(cx, &h, server.url(), token);
    for t in ["list_documents", "read_document", "edit_document", "table", "auto_fix", "select", "delete_range", "export", "list_library", "new_from_template"] {
        assert!(names.iter().any(|n| n == t), "도구 목록에 {t}: {names:?}");
    }
    c.example();
    let docs = c.call(cx, &h, "list_documents", json!({}));
    assert!(docs["documents"].as_array().unwrap().iter().any(|d| d["title"].as_str().is_some_and(|t| t.contains(l.doc)) && d["active"] == true), "{docs}");
    assert!(!dialog_open(cx, &h), "읽기는 묻지 않는다");

    // ① 요약·목차: read_document · get_outline
    c.example();
    let r = c.call(cx, &h, "read_document", json!({}));
    let original = r["text"].as_str().unwrap().to_string();
    assert_eq!(original, std::fs::read_to_string(&doc_path).unwrap().replace("\r\n", "\n"));
    let o = c.call(cx, &h, "get_outline", json!({}));
    assert!(o["headings"].as_array().is_some_and(|hs| hs.len() >= 4), "{o}");
    assert_eq!(text(cx), original, "읽기는 문서를 바꾸지 않는다");

    // ② 선택한 문단 다듬기: 사용자가 문단을 끌어 선택 → get_selection · edit_document
    let para = original.lines().nth(6).unwrap().to_string();
    let start_b = original.find(&para).unwrap();
    set_text(cx, &h, &original, start_b..start_b + para.len());
    cx.update(|cx| crate::ext::mcp_ui::refresh_now(cx));
    c.example();
    let s = c.call(cx, &h, "get_selection", json!({}));
    assert_eq!(s["text"], para.as_str(), "{s}");
    c.call(cx, &h, "edit_document", json!({ "old_text": para, "new_text": l.polished }));
    assert!(text(cx).contains(l.polished) && !text(cx).contains(&para), "{}", text(cx));

    // ③ 표 정렬: read_document · table(format)
    c.example();
    let now = c.call(cx, &h, "read_document", json!({}))["text"].as_str().unwrap().to_string();
    let table_line = line_of(&now, "| ");
    c.call(cx, &h, "table", json!({ "line": table_line, "action": "format" }));
    let after = text(cx);
    let rows: Vec<&str> = after.lines().skip(table_line - 1).take(4).collect();
    let widths: Vec<usize> = rows.iter().map(|r| cells_wide(r)).collect();
    assert!(widths.iter().all(|w| *w == widths[0]) && after != now, "표의 세로선이 맞는다: {rows:?} {widths:?}");

    // ④ 문제 찾아 고치기: get_problems · auto_fix
    c.example();
    let p = c.call(cx, &h, "get_problems", json!({}));
    let bad = line_of(&after, l.bad_heading.0);
    assert!(p["problems"].as_array().unwrap().iter().any(|x| x["rule"] == "MD018" && x["line"] == bad && x["fixable"] == true), "{p}");
    c.call(cx, &h, "auto_fix", json!({}));
    assert!(text(cx).contains(&format!("\n{}\n", l.bad_heading.1)), "{}", text(cx));

    // ⑤ 열 블록 선택: read_document · select(block)
    c.example();
    let now = c.call(cx, &h, "read_document", json!({}))["text"].as_str().unwrap().to_string();
    let first = line_of(&now, "- ");
    let r = c.call(cx, &h, "select", json!({ "block": true, "line": first, "column": 1, "end_line": first + 2, "end_column": 3 }));
    let texts: Vec<&str> = r["ranges"].as_array().unwrap().iter().map(|x| x["text"].as_str().unwrap()).collect();
    assert_eq!(texts, ["- ", "- ", "- "], "{r}");
    assert_eq!(caret_ranges(cx).len(), 3, "편집기에 줄마다 선택");
    assert!(!dialog_open(cx, &h), "보기 바꾸기는 묻지 않는다");

    // ⑥ 「참고 메모」 절을 끝까지 지우기: read_document · delete_range — 확인 창, 실행 취소 한 번
    c.example();
    let now = c.call(cx, &h, "read_document", json!({}))["text"].as_str().unwrap().to_string();
    let from = line_of(&now, l.notes);
    let last = now.lines().count();
    c.call(cx, &h, "delete_range", json!({ "line": from - 1, "column": 1, "end_line": last + 1, "end_column": 1 }));
    let cut = text(cx);
    assert!(!cut.contains(l.notes) && cut.ends_with(".\n") && cut.len() < now.len(), "{cut}");
    focus_editor(cx, &h);
    press(cx, &h, "secondary-z");
    assert_eq!(text(cx), now, "Ctrl+Z 한 번으로 되돌린다");
    cx.update(|cx| crate::ext::mcp_ui::refresh_now(cx));

    // ⑦ PDF 로 내보내기: get_context · export — 확인 창, 같은 폴더에 .pdf
    c.example();
    let ctx = c.call(cx, &h, "get_context", json!({}));
    let path = ctx["document"]["path"].as_str().map(std::path::PathBuf::from).unwrap_or_else(|| panic!("{ctx}"));
    let pdf = path.with_extension("pdf");
    c.call(cx, &h, "export", json!({ "format": "pdf", "path": pdf.display().to_string() }));
    assert!(std::fs::read(&pdf).is_ok_and(|b| b.starts_with(b"%PDF")), "{}", pdf.display());

    // ⑧ 견적서 템플릿으로 새 문서: list_library · new_from_template(values — 품목 두 개는 반복 블록의 목록) — 확인 창, 새 탭.
    // 내 템플릿 이름은 기본 템플릿 「견적서」와 겹치지 않는다(ko 「우리 견적서」) — 목록에 같은 이름이 둘이면 에이전트가 헷갈린다.
    c.example();
    let lib = c.call(cx, &h, "list_library", json!({ "kind": "template" }));
    let same: Vec<&J> = lib["items"].as_array().unwrap().iter().filter(|i| i["name"] == l.template).collect();
    assert_eq!(same.len(), 1, "템플릿 이름이 하나뿐: {lib}");
    let item = same[0].clone();
    assert_eq!(item["tokens"], json!(l.tokens), "템플릿의 사용자 정의 토큰(반복 블록 밖): {item}");
    assert_eq!((item["blocks"][0]["name"].clone(), item["blocks"][0]["kind"].clone()), (json!(l.repeat), json!("each")), "반복 블록: {item}");
    let tabs = tab_count(cx);
    let r = c.call(cx, &h, "new_from_template", json!({ "name": l.template, "values": l.values }));
    assert_eq!(tab_count(cx), tabs + 1, "{r}");
    let made = text(cx);
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    assert!(l.filled.iter().all(|f| made.contains(f)) && made.contains(&today) && !made.contains("{{"), "{made}");

    // 앱의 메시지 탭에 요청이 한 줄씩 남는다
    let log = cx.read(crate::ext::scripts_ui::log_for_test);
    assert!(log.iter().any(|x| x.contains("new_from_template")) && log.iter().any(|x| x.contains("delete_range")), "{log:?}");
    crate::ext::ai_ui::runtime().block_on(server.stop());
    c.examples
}

/// 쪽(ko·en)의 예제 표 = 시험이 부른 도구 차례·확인 창.
fn check_page(lang: &str, ran: &[(Vec<String>, bool)]) {
    let text = crate::ext::help::pages_for(lang).iter().find(|(n, _)| *n == PAGE).map(|(_, t)| *t).unwrap_or_else(|| panic!("{lang}: {PAGE}"));
    let page = page_examples(text, lang);
    assert_eq!(page.len(), ran.len(), "{lang}: 예제 줄 수 — 쪽 {page:?}, 시험 {ran:?}");
    for (i, (p, r)) in page.iter().zip(ran).enumerate() {
        assert_eq!(p.0, r.0, "{lang}: {}번째 예제의 도구 차례", i + 1);
        assert_eq!(p.1, r.1, "{lang}: {}번째 예제의 확인 창 표시(셋째 칸) — 시험에서 확인 창 {}", i + 1, r.1);
    }
}

#[gpui::test]
fn agent_examples_run_over_http_like_a_real_client_ko(cx: &mut TestAppContext) {
    let ran = run_examples(cx, &lang("ko"));
    check_page("ko", &ran);
}

#[gpui::test]
fn agent_examples_run_over_http_like_a_real_client_en(cx: &mut TestAppContext) {
    let ran = run_examples(cx, &lang("en"));
    check_page("en", &ran);
}

#[test]
fn page_example_tables_parse() {
    let t = "| 요청 | 에이전트가 보통 쓰는 도구 | MDStudio 에서 보이는 것 |\n|---|---|---|\n| 「가」 | `a` → `b` | 확인 창이 뜹니다 |\n| 「나」 | `c` | 묻지 않습니다 |\n\n| x | y |\n|---|---|\n| `z` | `w` |\n";
    assert_eq!(page_examples(t, "ko"), vec![(vec!["a".to_string(), "b".to_string()], true), (vec!["c".to_string()], false)]);
}
