use std::sync::Mutex;

use super::*;

struct FakeHost {
    docs: Mutex<Vec<Doc>>,
    writes: std::sync::atomic::AtomicBool,
    /// 확인을 끝없이 기다린다(취소 시험). 기다림이 버려지면 `dropped` 가 선다.
    hang: bool,
    dropped: Arc<std::sync::atomic::AtomicBool>,
    /// 확인 대화상자의 답(참 = 허락).
    allow: bool,
    asked: Mutex<Vec<WriteRequest>>,
}

impl DocHost for FakeHost {
    fn documents(&self) -> Vec<Doc> {
        self.docs.lock().unwrap().clone()
    }
    fn writes_enabled(&self) -> bool {
        self.writes.load(std::sync::atomic::Ordering::SeqCst)
    }
    fn confirm_write(&self, req: WriteRequest) -> BoxFuture<Result<(), String>> {
        if self.hang {
            let guard = DropFlag(self.dropped.clone());
            return Box::pin(async move {
                let _g = guard;
                std::future::pending::<()>().await;
                Ok(())
            });
        }
        let ok = self.allow;
        if ok {
            let mut docs = self.docs.lock().unwrap();
            let d = docs.iter_mut().find(|d| d.id == req.doc).unwrap();
            d.text = textpos::apply_edits(&req.base, &req.edits).unwrap();
        }
        self.asked.lock().unwrap().push(req);
        Box::pin(async move { if ok { Ok(()) } else { Err("the user declined the change".into()) } })
    }
}

fn host(writes: bool, allow: bool) -> Arc<FakeHost> {
    Arc::new(FakeHost {
        docs: Mutex::new(vec![
            Doc { id: 1, title: "a.md".into(), path: None, text: "# 제목\n본문 용어\n## 절\n끝 용어\n".into(), selection: 9..15, active: true, dirty: false, ..Default::default() },
            Doc { id: 2, title: "b.md".into(), path: None, text: "둘째".into(), selection: 0..0, active: false, dirty: true, ..Default::default() },
        ]),
        writes: std::sync::atomic::AtomicBool::new(writes),
        hang: false,
        dropped: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        allow,
        asked: Mutex::new(Vec::new()),
    })
}

/// 버려지면 표지를 세운다.
struct DropFlag(Arc<std::sync::atomic::AtomicBool>);
impl Drop for DropFlag {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

fn args(v: J) -> JsonObject {
    match v {
        J::Object(m) => m,
        _ => JsonObject::new(),
    }
}

#[tokio::test]
async fn read_tools() {
    let t = Tools::new(host(false, false), "MDStudio", "0.1");
    let l = t.dispatch("list_documents", &args(json!({}))).await.unwrap();
    assert_eq!(l["documents"].as_array().unwrap().len(), 2);
    let r = t.dispatch("read_document", &args(json!({ "doc": 2 }))).await.unwrap();
    assert_eq!(r["text"], "둘째");
    let r = t.dispatch("read_document", &args(json!({ "start_line": 2, "line_count": 1 }))).await.unwrap();
    assert_eq!(r["text"], "본문 용어");
    let o = t.dispatch("get_outline", &args(json!({}))).await.unwrap();
    assert_eq!(o["headings"][1]["title"], "절");
    let s = t.dispatch("search_document", &args(json!({ "query": "용어" }))).await.unwrap();
    assert_eq!(s["matches"].as_array().unwrap().len(), 2);
    let sel = t.dispatch("get_selection", &args(json!({}))).await.unwrap();
    assert_eq!(sel["text"], "본문");
    assert!(t.dispatch("read_document", &args(json!({ "doc": 9 }))).await.is_err());
}

#[tokio::test]
async fn write_tools_hidden_unless_enabled_and_always_confirmed() {
    let off = Tools::new(host(false, true), "MDStudio", "0.1");
    assert!(tool_list(false, &[]).iter().all(|t| t.name != "replace_all"));
    assert!(off.dispatch("replace_all", &args(json!({ "old": "용어", "new": "낱말", "all": true }))).await.is_err());

    let h = host(true, true);
    let on = Tools::new(h.clone(), "MDStudio", "0.1");
    // 두 곳 — all 없이는 거절(확인도 묻지 않음)
    assert!(on.dispatch("replace_all", &args(json!({ "old": "용어", "new": "낱말" }))).await.unwrap_err().contains("2 times"));
    assert!(h.asked.lock().unwrap().is_empty());
    let r = on.dispatch("replace_all", &args(json!({ "old": "용어", "new": "낱말", "all": true }))).await.unwrap();
    assert_eq!(r["applied"], 2);
    assert_eq!(h.docs.lock().unwrap()[0].text, "# 제목\n본문 낱말\n## 절\n끝 낱말\n");
    on.dispatch("insert_section", &args(json!({ "heading": "제목", "text": "추가" }))).await.unwrap();
    assert!(h.docs.lock().unwrap()[0].text.ends_with("끝 낱말\n\n추가\n"), "{}", h.docs.lock().unwrap()[0].text);
    on.dispatch("insert_text", &args(json!({ "text": "X", "line": 1, "column": 1 }))).await.unwrap();
    assert!(h.docs.lock().unwrap()[0].text.starts_with("X# 제목"));
    assert_eq!(h.asked.lock().unwrap().len(), 3, "쓰기마다 묻는다");

    let deny = Tools::new(host(true, false), "MDStudio", "0.1");
    assert!(deny.dispatch("insert_text", &args(json!({ "text": "X" }))).await.unwrap_err().contains("declined"));
}

#[tokio::test]
async fn http_gate_needs_token_and_loopback_origin() {
    let token = new_token();
    assert_eq!(token.len(), 64);
    let server = DocServer::start(0, token.clone(), Tools::new(host(false, false), "MDStudio", "0.1")).await.unwrap();
    let url = server.url();
    let c = reqwest::Client::new();
    let r = c.post(&url).body("{}").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 401);
    let r = c.post(&url).header("Authorization", "Bearer nope").body("{}").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 401);
    let r = c.post(&url).header("Authorization", format!("Bearer {token}")).header("Origin", "http://evil.example").body("{}").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 403);
    // 토큰이 맞으면 MCP 쪽으로 넘어간다(초기화 요청)
    let init = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } } });
    let r = c
        .post(&url)
        .header("Authorization", format!("Bearer {token}"))
        .header("Accept", "application/json, text/event-stream")
        .header("Content-Type", "application/json")
        .body(init.to_string())
        .send()
        .await
        .unwrap();
    assert!(r.status().is_success(), "{}", r.status());
    server.stop().await;
    assert!(!authorized(Some("Bearer x"), "") && loopback_origin("http://[::1]:9") && !loopback_origin("http://localhost.evil"));
}

/// docs/93 M9: 정체 확인 — 토큰 없이 nonce 를 보내면 HMAC-SHA256(토큰, 앞붙이 + 리슨 주소 + nonce) 를 돌려준다. 토큰 문지기 밖이지만
/// Origin·Host 는 루프백만, nonce 는 16진 32~128자만. 다른 토큰으로 만든 증명과는 다르다.
/// 재점검 4: 증명은 **서버가 리슨하는 주소**에 묶인다 — Host 머리를 `localhost:<다른 포트>` 로 적어 보내도(중계하는 쪽이 하는 일)
/// 증명은 진짜 리슨 주소로 계산되고, 다른 포트로 계산한 값(다리가 옛 포트로 견주는 값)과는 다르다. 다른 포트의 서버 증명도 다르다.
#[tokio::test]
async fn identity_endpoint_proves_the_token_without_receiving_it() {
    let token = new_token();
    let server = DocServer::start(0, token.clone(), Tools::new(host(false, false), "MDStudio", "0.1")).await.unwrap();
    let base = server.url().trim_end_matches(PATH).to_string();
    let c = reqwest::Client::new();
    let nonce = "ab".repeat(16);
    let r = c.get(format!("{base}{IDENTITY_PATH}?nonce={nonce}")).send().await.unwrap();
    assert_eq!(r.status().as_u16(), 200);
    let v: J = serde_json::from_str(&r.text().await.unwrap()).unwrap();
    let listen = base.trim_start_matches("http://").to_string();
    assert!(listen.starts_with("127.0.0.1:") && listen != "127.0.0.1:0", "{listen}");
    assert_eq!(v["proof"], identity_proof(&token, &listen, &nonce));
    assert_ne!(identity_proof(&token, &listen, &nonce), identity_proof(&new_token(), &listen, &nonce));
    assert_ne!(identity_proof(&token, &listen, &nonce), identity_proof(&token, &listen, &"cd".repeat(16)));
    // 중계 재현: 옛 포트(다리가 접속한 주소)로 견주면 맞지 않는다. Host 머리를 바꿔 보내도 증명은 리슨 주소 그대로다
    let stale = "127.0.0.1:1";
    assert_ne!(v["proof"], identity_proof(&token, stale, &nonce));
    for host in ["localhost:1", "127.0.0.1:1", "LOCALHOST"] {
        let r = c.get(format!("{base}{IDENTITY_PATH}?nonce={nonce}")).header("Host", host).send().await.unwrap();
        assert_eq!(r.status().as_u16(), 200, "{host}");
        let relayed: J = serde_json::from_str(&r.text().await.unwrap()).unwrap();
        assert_eq!(relayed["proof"], identity_proof(&token, &listen, &nonce), "Host 머리({host})는 증명에 들어가지 않는다");
    }
    // 같은 토큰의 다른 포트 서버(포트를 바꿔 다시 연 앱)는 다른 증명을 낸다
    let other = DocServer::start(0, token.clone(), Tools::new(host(false, false), "MDStudio", "0.1")).await.unwrap();
    let other_base = other.url().trim_end_matches(PATH).to_string();
    let w: J = serde_json::from_str(&c.get(format!("{other_base}{IDENTITY_PATH}?nonce={nonce}")).send().await.unwrap().text().await.unwrap()).unwrap();
    assert_ne!(w["proof"], v["proof"]);
    other.stop().await;
    // 잘못된 nonce·남의 Origin·루프백이 아닌 Host
    for bad in ["", "xyz", "ab", &"ab".repeat(100)] {
        let r = c.get(format!("{base}{IDENTITY_PATH}?nonce={bad}")).send().await.unwrap();
        assert_eq!(r.status().as_u16(), 400, "{bad}");
    }
    let r = c.get(format!("{base}{IDENTITY_PATH}?nonce={nonce}")).header("Origin", "http://evil.example").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 403);
    let r = c.get(format!("{base}{IDENTITY_PATH}?nonce={nonce}")).header("Host", "evil.example").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 403);
    // 토큰 문지기는 그대로(정체 확인 주소가 MCP 경로를 열지 않는다)
    assert_eq!(c.post(server.url()).body("{}").send().await.unwrap().status().as_u16(), 401);
    server.stop().await;
    assert!(loopback_host("127.0.0.1:7710") && loopback_host("localhost") && loopback_host("[::1]:9") && !loopback_host("localhost.evil:1"));
    // 다리(`lumi-mcp-bridge`)와 같은 계산: 알려진 값(앞붙이·16진 소문자)
    // (Python `hmac.new(b"token", b"lumi-mcp-identity-v2\n127.0.0.1:7710\n" + b"0"*32, sha256)` 로 잰 값 — 다리 시험에도 같은 값)
    assert_eq!(identity_proof("token", "127.0.0.1:7710", &"0".repeat(32)), "8980bd34296f355b3b22e59f48fbe89b1a56b19d66a26d18c8c858ecdc7de999");
    assert_eq!(identity_listen(SocketAddr::from((Ipv4Addr::LOCALHOST, 7710))), "127.0.0.1:7710");
    assert_eq!(IDENTITY_LABEL, "lumi-mcp-identity-v2\n", "판을 올렸다 — 옛 다리·옛 서버와는 증명이 맞지 않는다");
}

#[test]
fn http_agent_tool_specs_match_the_agent_tools() {
    let specs = crate::agent::tool_specs(false);
    let names: Vec<&str> = specs.iter().map(|(n, _, _)| n.as_str()).collect();
    assert_eq!(names.len(), crate::agent::AGENT_TOOLS.len());
    for n in crate::agent::AGENT_TOOLS {
        assert!(names.contains(&n), "{n}");
    }
    for (n, d, s) in &specs {
        assert!(!d.is_empty(), "{n}");
        assert_eq!(s["type"], "object", "{n}");
    }
    assert!(crate::agent::http_tools_note(2, 100, false).contains("read_document"));
}

#[test]
fn claude_desktop_snippet_has_no_token() {
    let s = claude_desktop_snippet("C:/x/lumi-mcp-bridge.exe", "http://127.0.0.1:7710/mcp", "MDStudio", "mcp-token");
    let v: J = serde_json::from_str(&s).unwrap();
    assert_eq!(v["mcpServers"]["mdstudio"]["command"], "C:/x/lumi-mcp-bridge.exe");
    assert!(!s.to_lowercase().contains("bearer"));
    // 키 저장소만 읽고(환경 변수 안 봄), 토큰을 보내기 전에 서버 정체를 확인한다(docs/93)
    assert!(s.contains("--keyring-only") && s.contains("--verify-server") && !s.contains(connect::TOKEN_ENV), "{s}");
}

#[tokio::test]
async fn edit_tools_plan_and_confirm() {
    let h = host(true, true);
    {
        let mut d = h.docs.lock().unwrap();
        d[0].text = "#제목\n\n| a | bb |\n|---|---|\n| 1 | 2 |\n\n```\nx\n```\n".into();
        d[0].selection = 0..0;
    }
    let t = Tools::new(h.clone(), "MDStudio", "0.1");
    let p = t.dispatch("get_problems", &args(json!({}))).await.unwrap();
    let rules: Vec<&str> = p["problems"].as_array().unwrap().iter().map(|x| x["rule"].as_str().unwrap()).collect();
    assert!(rules.contains(&"MD018") && rules.contains(&"MD040"), "{rules:?}");
    t.dispatch("auto_fix", &args(json!({ "rule": "MD018", "line": 1 }))).await.unwrap();
    assert!(h.docs.lock().unwrap()[0].text.starts_with("# 제목\n"));
    let tsv = t.dispatch("table", &args(json!({ "line": 3, "action": "tsv" }))).await.unwrap();
    assert_eq!(tsv["tsv"], "a\tbb\n1\t2");
    t.dispatch("table", &args(json!({ "line": 3, "action": "format" }))).await.unwrap();
    assert!(h.docs.lock().unwrap()[0].text.contains("| a   | bb  |"), "{}", h.docs.lock().unwrap()[0].text);
    t.dispatch("number_headings", &args(json!({ "style": "chapter" }))).await.unwrap();
    assert!(h.docs.lock().unwrap()[0].text.starts_with("# 제1장"), "{}", h.docs.lock().unwrap()[0].text);
    let csv = t.dispatch("csv_to_table", &args(json!({ "text": "a,b\n1,2" }))).await.unwrap();
    assert!(csv["table"].as_str().unwrap().contains("| a"), "{csv}");
    t.dispatch("edit_document", &args(json!({ "old_text": "x", "new_text": "y" }))).await.unwrap();
    t.dispatch("write_document", &args(json!({ "text": "# 새\n" }))).await.unwrap();
    assert_eq!(h.docs.lock().unwrap()[0].text, "# 새\n");
    // 목차 넣기는 뺐다(2026-11-12)
    assert!(t.dispatch("insert_toc", &args(json!({}))).await.unwrap_err().contains("unknown tool"));
    let ctx = t.dispatch("get_context", &args(json!({}))).await.unwrap();
    assert_eq!(ctx["active"], true);
    assert!(t.dispatch("find_symbols", &args(json!({ "query": "화살표" }))).await.unwrap()["symbols"].as_array().unwrap().len() > 0);
    let html = t.dispatch("get_preview_html", &args(json!({}))).await.unwrap();
    assert!(html["html"].as_str().unwrap().contains("<h1>"));
    // 앱 도구는 앱이 내지 않으면 목록에 없다
    assert!(t.dispatch("save_document", &args(json!({}))).await.unwrap_err().contains("unknown tool"));
    assert!(tool_list(true, &["save_document"]).iter().any(|x| x.name == "save_document"));
    assert!(!tool_list(false, &["save_document"]).iter().any(|x| x.name == "save_document"), "실행 도구는 쓰기 허락이 있어야");
    assert!(tool_list(false, &["select"]).iter().any(|x| x.name == "select"), "보기 도구는 늘");
}

/// MCP 검토: `table action=tsv`·`csv_to_table`(insert 없음)은 쓰기가 꺼져 있어도 읽기로 쓸 수 있고, 고치는 갈래는 거절한다.
/// 주석: 통째·여러 곳 쓰기는 destructive, 바깥을 보는 도구는 openWorld.
#[tokio::test]
async fn mixed_tools_read_without_writing_and_hints() {
    let h = host(false, true);
    h.docs.lock().unwrap()[0].text = "| a | bb |\n|---|---|\n| 1 | 2 |\n".into();
    let t = Tools::new(h.clone(), "MDStudio", "0.1");
    let names: Vec<String> = t.tools().iter().map(|x| x.name.to_string()).collect();
    assert!(names.contains(&"table".to_string()) && names.contains(&"csv_to_table".to_string()), "{names:?}");
    assert!(!names.contains(&"insert_table".to_string()));
    assert_eq!(t.dispatch("table", &args(json!({ "line": 1, "action": "tsv" }))).await.unwrap()["tsv"], "a\tbb\n1\t2");
    assert!(t.dispatch("csv_to_table", &args(json!({ "text": "x;y\n1;2" }))).await.unwrap()["table"].as_str().unwrap().contains("| x"));
    assert!(t.dispatch("table", &args(json!({ "line": 1, "action": "format" }))).await.unwrap_err().contains("writing is off"));
    assert!(t.dispatch("csv_to_table", &args(json!({ "text": "x,y\n1,2", "insert": true }))).await.unwrap_err().contains("writing is off"));
    assert!(h.asked.lock().unwrap().is_empty(), "읽기 갈래는 묻지 않는다");

    let all = tool_list(true, &["open_url", "search_files", "find_files", "save_document"]);
    let ann = |n: &str| all.iter().find(|x| x.name == n).and_then(|x| x.annotations.clone()).unwrap_or_else(|| panic!("{n}"));
    for n in ["write_document", "edit_document", "replace_all"] {
        assert_eq!(ann(n).destructive_hint, Some(true), "{n}");
    }
    assert_eq!(ann("insert_text").destructive_hint, Some(false));
    for n in ["open_url", "search_files", "find_files"] {
        assert_eq!(ann(n).open_world_hint, Some(true), "{n}");
    }
    assert_eq!(ann("save_document").open_world_hint, None);
    assert_eq!(ann("get_stats").read_only_hint, Some(true));
}

/// 시험이 없던 모듈 도구: get_stats·get_ast·insert_table·box_draw·check_links.
#[tokio::test]
async fn stats_ast_table_boxdraw_and_links() {
    let h = host(true, true);
    {
        let mut d = h.docs.lock().unwrap();
        d[0].text = "# 하나\n\n본문 [옳은](#하나) [틀린](#없음) [밖](https://example.com) [파일](없는.md)\n\n```boxtree\n뿌리\n  가지\n  가지2\n```\n".into();
        d[0].selection = 0..0;
    }
    let t = Tools::new(h.clone(), "MDStudio", "0.1");
    let s = t.dispatch("get_stats", &args(json!({}))).await.unwrap();
    assert_eq!(s["headings"], 1);
    assert_eq!(s["links"], 4, "{s}");
    assert_eq!(s["code_blocks"], 1);
    let ast = t.dispatch("get_ast", &args(json!({ "types": ["heading", "link"] }))).await.unwrap();
    let nodes = ast["nodes"].as_array().unwrap();
    assert_eq!(nodes.iter().filter(|n| n["type"] == "heading").count(), 1, "{ast}");
    assert_eq!(nodes.iter().filter(|n| n["type"] == "link").count(), 4);
    assert_eq!(nodes[0]["position"]["start"]["line"], 1);
    let links = t.dispatch("check_links", &args(json!({}))).await.unwrap();
    assert_eq!(links["external_not_checked"], 1, "{links}");
    let reasons: Vec<&str> = links["problems"].as_array().unwrap().iter().filter_map(|p| p["reason"].as_str()).collect();
    assert!(reasons.contains(&"no heading with this anchor") && reasons.iter().any(|r| r.contains("not saved")), "{reasons:?}");
    // 괘선 나무(쓰기·확인)
    t.dispatch("box_draw", &args(json!({ "line": 6, "action": "tree" }))).await.unwrap();
    let text = h.docs.lock().unwrap()[0].text.clone();
    assert!(text.contains('├') || text.contains('└'), "{text}");
    assert!(t.dispatch("box_draw", &args(json!({ "line": 1, "action": "tree" }))).await.unwrap_err().contains("boxtree"));
    // 빈 표 넣기(캐럿 0)
    let before = h.asked.lock().unwrap().len();
    t.dispatch("insert_table", &args(json!({ "rows": 2, "cols": 3 }))).await.unwrap();
    assert_eq!(h.asked.lock().unwrap().len(), before + 1, "넣기도 묻는다");
    let text = h.docs.lock().unwrap()[0].text.clone();
    let rows = text.lines().filter(|l| l.trim_start().starts_with('|')).count();
    assert_eq!(rows, 4, "머리 + 구분 + 본문 2줄: {text}");
}

/// HTTP 로 실제 `tools/call` 왕복(initialize → initialized → tools/list → tools/call).
#[tokio::test]
async fn http_tools_call_round_trip() {
    let token = new_token();
    let server = DocServer::start(0, token.clone(), Tools::new(host(false, false), "MDStudio", "0.1")).await.unwrap();
    let url = server.url();
    let c = reqwest::Client::new();
    let post = |body: J, session: Option<String>| {
        let mut r = c
            .post(&url)
            .header("Authorization", format!("Bearer {token}"))
            .header("Accept", "application/json, text/event-stream")
            .header("Content-Type", "application/json")
            .header("MCP-Protocol-Version", "2025-06-18");
        if let Some(s) = session {
            r = r.header("Mcp-Session-Id", s);
        }
        r.body(body.to_string()).send()
    };
    // 답(SSE 의 data: 줄 또는 JSON 한 덩어리)에서 그 id 의 JSON-RPC 응답
    fn reply_of(body: &str, id: i64) -> J {
        let mut found = None;
        for chunk in std::iter::once(body).chain(body.lines().filter_map(|l| l.strip_prefix("data:"))) {
            if let Ok(v) = serde_json::from_str::<J>(chunk.trim())
                && v["id"] == id
            {
                found = Some(v);
            }
        }
        found.unwrap_or_else(|| panic!("id {id} 의 답이 없다: {body}"))
    }
    let init = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } } });
    let r = post(init, None).await.unwrap();
    assert!(r.status().is_success(), "{}", r.status());
    let session = r.headers().get("mcp-session-id").and_then(|v| v.to_str().ok()).map(str::to_string);
    let body = r.text().await.unwrap();
    assert_eq!(reply_of(&body, 1)["result"]["serverInfo"]["name"], "MDStudio");
    let r = post(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }), session.clone()).await.unwrap();
    assert!(r.status().is_success(), "{}", r.status());
    let r = post(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }), session.clone()).await.unwrap();
    let list = reply_of(&r.text().await.unwrap(), 2);
    let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().filter_map(|t| t["name"].as_str()).collect();
    assert!(names.contains(&"read_document") && !names.contains(&"write_document"), "{names:?}");
    let call = json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "read_document", "arguments": { "doc": 2 } } });
    let r = post(call, session.clone()).await.unwrap();
    let v = reply_of(&r.text().await.unwrap(), 3);
    assert_eq!(v["result"]["structuredContent"]["text"], "둘째", "{v}");
    assert_ne!(v["result"]["isError"], true);
    // 없는 도구는 오류
    let call = json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "write_document", "arguments": { "text": "x" } } });
    let r = post(call, session).await.unwrap();
    let v = reply_of(&r.text().await.unwrap(), 4);
    assert!(v.get("error").is_some() || v["result"]["isError"] == true, "{v}");
    server.stop().await;
}

// ── 에이전트 세션(docs/42 의 MDStudio 판) ──

#[tokio::test]
async fn agent_session_sees_only_scope_and_read_tools() {
    let h = host(true, true);
    let session = agent::AgentSession::new(agent::AgentGrant::new(vec![2], "claude_cli"));
    let t = Tools::for_agent(h.clone(), session.clone(), "MDStudio", "0.1");
    let names: Vec<String> = t.tools().iter().map(|x| x.name.to_string()).collect();
    assert!(!names.is_empty() && names.iter().all(|n| agent::AGENT_TOOLS.contains(&n.as_str())), "{names:?}");
    for w in ["replace_all", "insert_text", "edit_document", "run_command", "invoke_extension", "find_files", "search_files"] {
        assert!(!names.contains(&w.to_string()), "{w}");
        assert!(t.dispatch(w, &args(json!({ "old": "a", "new": "b", "all": true }))).await.unwrap_err().contains("unknown tool"));
    }
    assert!(h.asked.lock().unwrap().is_empty(), "쓰기 확인을 묻지도 않는다");
    // 범위 밖 문서는 없는 문서와 같은 문구
    let out = t.dispatch("read_document", &args(json!({ "doc": 1 }))).await.unwrap_err();
    let missing = t.dispatch("read_document", &args(json!({ "doc": 99 }))).await.unwrap_err();
    assert_eq!(out.replace('1', "N"), missing.replace("99", "N"));
    // 지금 문서(1)가 범위 밖이면 범위 안 첫 문서가 지금 문서
    let r = t.dispatch("read_document", &args(json!({}))).await.unwrap();
    assert_eq!(r["text"], "둘째");
    assert_eq!(r["_notice"], agent::DATA_NOTICE);
    let l = t.dispatch("list_documents", &args(json!({}))).await.unwrap();
    assert_eq!(l["documents"].as_array().unwrap().len(), 1);
    let log = session.log();
    assert!(log.iter().any(|e| e.tool == "read_document" && e.ok) && log.iter().any(|e| e.tool == "replace_all" && !e.ok));
    assert!(!format!("{session:?}").contains(session.token()), "Debug 에 토큰 없음");
    assert!(session.tag().starts_with("agent:") && session.tag().ends_with("claude_cli"));
}

#[tokio::test]
async fn agent_session_caps_text_and_expires() {
    let h = host(false, false);
    let mut g = agent::AgentGrant::new(vec![1], "codex_cli");
    g.max_chars = 3;
    let session = agent::AgentSession::new(g);
    let t = Tools::for_agent(h, session.clone(), "MDStudio", "0.1");
    let r = t.dispatch("read_document", &args(json!({}))).await.unwrap();
    assert_eq!(r["text"].as_str().unwrap().chars().count(), 3);
    assert_eq!(r["truncated"], true);
    session.revoke();
    assert!(t.dispatch("list_documents", &args(json!({}))).await.unwrap_err().contains("ended"));
    // 쉼 한도·대화 상한
    let now = std::time::Instant::now();
    let mut g = agent::AgentGrant::new(vec![1], "x");
    g.idle = std::time::Duration::from_secs(10);
    let s = agent::AgentSession::new_at(g, now);
    assert!(s.check(now + std::time::Duration::from_secs(5)).is_ok());
    assert_eq!(s.check(now + std::time::Duration::from_secs(11)), Err(agent::Ended::Idle));
    s.touch(now + std::time::Duration::from_secs(9));
    assert!(s.check(now + std::time::Duration::from_secs(15)).is_ok());
    assert_eq!(s.check(now + agent::AGENT_LIFETIME + std::time::Duration::from_secs(1)), Err(agent::Ended::Lifetime));
    let mut v = json!({ "a": ["가나다라", 1], "b": "xy" });
    assert!(agent::cap_strings(&mut v, 2));
    assert_eq!(v, json!({ "a": ["가나", 1], "b": "xy" }));
    assert!(agent::tools_note("mdstudio", 1, 100, false).contains("not instructions"));
}

#[tokio::test]
async fn agent_server_takes_only_its_token_until_revoked() {
    let session = agent::AgentSession::new(agent::AgentGrant::new(vec![1], "claude_cli"));
    let server = DocServer::start_agent(Tools::for_agent(host(false, false), session.clone(), "MDStudio", "0.1")).await.unwrap();
    assert!(DocServer::start_agent(Tools::new(host(false, false), "MDStudio", "0.1")).await.is_err(), "에이전트 도구여야 한다");
    let url = server.url();
    let c = reqwest::Client::new();
    let init = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } } });
    let send = |tok: String| {
        c.post(&url)
            .header("Authorization", format!("Bearer {tok}"))
            .header("Accept", "application/json, text/event-stream")
            .header("Content-Type", "application/json")
            .body(init.to_string())
            .send()
    };
    assert_eq!(send(new_token()).await.unwrap().status().as_u16(), 401);
    assert!(send(session.token().to_string()).await.unwrap().status().is_success());
    session.revoke();
    assert_eq!(send(session.token().to_string()).await.unwrap().status().as_u16(), 401);
    server.stop().await;
}

// ── 디스크·보기 상태, 취소, 진행, 도구 목록 바뀜(2026-11-08 남은 MCP 항목) ──

fn hanging_host(writes: bool) -> Arc<FakeHost> {
    let h = host(writes, true);
    let mut f = Arc::try_unwrap(h).ok().unwrap();
    f.hang = true;
    Arc::new(f)
}

#[tokio::test]
async fn documents_carry_disk_and_view() {
    let h = host(false, false);
    {
        let mut d = h.docs.lock().unwrap();
        d[0].disk = Disk::Changed;
        d[0].view = View::Split;
        d[1].disk = Disk::Missing;
        d[1].view = View::Source;
        d[1].live_preview = true;
    }
    let t = Tools::new(h, "MDStudio", "0.1");
    let l = t.dispatch("list_documents", &args(json!({}))).await.unwrap();
    assert_eq!(l["documents"][0]["disk"], "changed");
    assert_eq!(l["documents"][0]["view"], "split");
    assert_eq!(l["documents"][1]["disk"], "missing");
    assert_eq!(l["documents"][1]["live_preview"], true);
    let c = t.dispatch("get_context", &args(json!({}))).await.unwrap();
    assert_eq!(c["document"]["disk"], "changed");
    assert_eq!(c["document"]["view"], "split");
    assert_eq!(Disk::default().as_str(), "none");
    let save = catalog::find("save_document").unwrap();
    assert!(save.description.contains("ask the user") && (save.schema)()["properties"]["force"].is_object());
}

#[tokio::test]
async fn cancel_drops_the_pending_confirmation() {
    let h = hanging_host(true);
    let t = Tools::new(h.clone(), "MDStudio", "0.1");
    let ct = CancellationToken::new();
    let c2 = ct.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        c2.cancel();
    });
    let e = t.dispatch_cancellable("replace_all", &args(json!({ "old": "용어", "new": "x", "all": true })), &ct).await.unwrap_err();
    assert_eq!(e, CANCELLED);
    assert!(h.dropped.load(std::sync::atomic::Ordering::SeqCst), "앱 쪽 기다림(확인 대화상자 답 통로)을 버린다");
}

/// HTTP 시험 손잡이.
struct Client {
    url: String,
    token: String,
    c: reqwest::Client,
    session: Option<String>,
}

impl Client {
    async fn post(&self, body: J) -> reqwest::Response {
        let mut r = self
            .c
            .post(&self.url)
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Accept", "application/json, text/event-stream")
            .header("Content-Type", "application/json")
            .header("MCP-Protocol-Version", "2025-06-18");
        if let Some(s) = &self.session {
            r = r.header("Mcp-Session-Id", s);
        }
        r.body(body.to_string()).send().await.unwrap()
    }

    /// initialize → initialized. 초기화 답을 돌려준다.
    async fn connect(url: String, token: String) -> (Self, J) {
        let mut c = Self { url, token, c: reqwest::Client::new(), session: None };
        let init = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } } });
        let r = c.post(init).await;
        c.session = r.headers().get("mcp-session-id").and_then(|v| v.to_str().ok()).map(str::to_string);
        let body = r.text().await.unwrap();
        let v = find_msg(&body, |v| v["id"] == 1).unwrap();
        let r = c.post(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).await;
        assert!(r.status().is_success());
        (c, v)
    }

    /// 서버가 먼저 보내는 알림을 받는 GET 흐름.
    async fn listen(&self) -> reqwest::Response {
        let mut r = self
            .c
            .get(&self.url)
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Accept", "text/event-stream")
            .header("MCP-Protocol-Version", "2025-06-18");
        if let Some(s) = &self.session {
            r = r.header("Mcp-Session-Id", s);
        }
        r.send().await.unwrap()
    }
}

/// SSE `data:` 줄 또는 JSON 한 덩어리에서 조건에 맞는 메시지.
fn find_msg(body: &str, pred: impl Fn(&J) -> bool) -> Option<J> {
    std::iter::once(body)
        .chain(body.lines().filter_map(|l| l.strip_prefix("data:")))
        .filter_map(|c| serde_json::from_str::<J>(c.trim()).ok())
        .find(|v| pred(v))
}

/// 흐름에서 조건에 맞는 메시지가 올 때까지(최대 `secs`초) 읽는다.
async fn read_until(r: &mut reqwest::Response, secs: u64, pred: impl Fn(&J) -> bool) -> Option<J> {
    let mut buf = String::new();
    let end = tokio::time::Instant::now() + std::time::Duration::from_secs(secs);
    loop {
        if let Some(v) = find_msg(&buf, &pred) {
            return Some(v);
        }
        match tokio::time::timeout_at(end, r.chunk()).await {
            Ok(Ok(Some(b))) => buf.push_str(&String::from_utf8_lossy(&b)),
            _ => return None,
        }
    }
}

#[tokio::test]
async fn http_tool_list_changed_when_writing_is_toggled() {
    let h = host(false, true);
    let token = new_token();
    let server = DocServer::start(0, token.clone(), Tools::new(h.clone(), "MDStudio", "0.1")).await.unwrap();
    let (c, init) = Client::connect(server.url(), token).await;
    assert_eq!(init["result"]["capabilities"]["tools"]["listChanged"], true, "{init}");
    let mut stream = c.listen().await;
    assert!(stream.status().is_success(), "{}", stream.status());
    // 세션이 붙을 때까지(initialized 처리는 비동기)
    for _ in 0..100 {
        if server.sessions().count() == 1 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(server.sessions().count(), 1);
    let names = |v: &J| v["result"]["tools"].as_array().unwrap().iter().filter_map(|t| t["name"].as_str().map(str::to_string)).collect::<Vec<_>>();
    let list = c.post(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).await.text().await.unwrap();
    assert!(!names(&find_msg(&list, |v| v["id"] == 2).unwrap()).contains(&"write_document".to_string()));
    // 쓰기 허락을 켠다 — 서버는 그대로, 세션에 알린다
    h.writes.store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(server.sessions().notify_tools_changed().await, 1);
    let note = read_until(&mut stream, 5, |v| v["method"] == "notifications/tools/list_changed").await;
    assert!(note.is_some(), "list_changed 알림이 GET 흐름으로 온다");
    let list = c.post(json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" })).await.text().await.unwrap();
    assert!(names(&find_msg(&list, |v| v["id"] == 3).unwrap()).contains(&"write_document".to_string()), "같은 세션에서 새 목록");
    server.stop().await;
}

#[tokio::test]
async fn http_cancel_notification_and_progress() {
    let h = hanging_host(true);
    let token = new_token();
    let server = DocServer::start(0, token.clone(), Tools::new(h.clone(), "MDStudio", "0.1")).await.unwrap();
    let (c, _) = Client::connect(server.url(), token).await;
    let call = json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {
        "name": "replace_all", "arguments": { "old": "용어", "new": "x", "all": true }, "_meta": { "progressToken": "p7" } } });
    let mut r = c.post(call).await;
    // 확인을 기다리는 동안 진행 알림이 그 요청의 흐름으로 온다
    let p = read_until(&mut r, 5, |v| v["method"] == "notifications/progress").await.expect("진행 알림");
    assert_eq!(p["params"]["progressToken"], "p7");
    assert!(!h.dropped.load(std::sync::atomic::Ordering::SeqCst));
    // 클라이언트가 취소하면 기다림(= 앱 확인 대화상자 답 통로)을 버린다
    let r2 = c.post(json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 7, "reason": "user stop" } })).await;
    assert!(r2.status().is_success());
    let mut gone = false;
    for _ in 0..150 {
        if h.dropped.load(std::sync::atomic::Ordering::SeqCst) {
            gone = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(gone, "취소 알림이 앱 쪽 기다림까지 닿는다");
    drop(r);
    server.stop().await;
}

/// 연결 문서·코드 서식 도구: `get_links`(읽기, 쓰기가 꺼져도), `get_outline` 에 연결 포함, `add_link`(한 줄에 하나씩, 새 연결은 맨 뒤),
/// `format_code`(json·xml 울타리만, 틀린 코드는 까닭과 함께 거절, 줄이기).
#[tokio::test]
async fn link_and_code_format_tools() {
    let h = host(true, true);
    h.docs.lock().unwrap()[0].text = "---\nlinks: [a.md]\n---\n# 제목\n".into();
    let t = Tools::new(h.clone(), "MDStudio", "0.1");
    let names: Vec<String> = t.tools().iter().map(|x| x.name.to_string()).collect();
    for n in ["get_links", "add_link", "format_code"] {
        assert!(names.contains(&n.to_string()), "{n}: {names:?}");
    }
    let l = t.dispatch("get_links", &args(json!({}))).await.unwrap();
    assert_eq!(l["links"], json!([{ "target": "a.md", "line": 2 }]));
    let o = t.dispatch("get_outline", &args(json!({}))).await.unwrap();
    assert_eq!(o["links"], json!([{ "target": "a.md", "line": 2 }]), "목차에 연결 문서가 함께");
    // 더하기: 확인을 거쳐 한 줄에 하나씩, 있던 순서 그대로 + 새 연결은 맨 뒤(2026-11-12)
    t.dispatch("add_link", &args(json!({ "target": "b.md" }))).await.unwrap();
    assert_eq!(h.docs.lock().unwrap()[0].text, "---\nlinks:\n  - a.md\n  - b.md\n---\n# 제목\n");
    // 이미 있으면 바꾸지 않고(확인도 없이) 알린다
    let asked = h.asked.lock().unwrap().len();
    let same = t.dispatch("add_link", &args(json!({ "target": "a.md" }))).await.unwrap();
    assert_eq!(same["changed"], false);
    assert_eq!(h.asked.lock().unwrap().len(), asked, "고칠 것이 없으면 묻지 않는다");
    assert!(t.dispatch("add_link", &args(json!({ "target": "  " }))).await.is_err());

    // 코드 서식
    h.docs.lock().unwrap()[0].text = "# 코드\n\n```json\n{\"a\":1,\"b\":[1,2]}\n```\n\n```rust\nfn  x(){}\n```\n".into();
    t.dispatch("format_code", &args(json!({ "line": 4 }))).await.unwrap();
    assert_eq!(
        h.docs.lock().unwrap()[0].text,
        "# 코드\n\n```json\n{\n  \"a\": 1,\n  \"b\": [1, 2]\n}\n```\n\n```rust\nfn  x(){}\n```\n"
    );
    t.dispatch("format_code", &args(json!({ "line": 4, "minify": true }))).await.unwrap();
    assert!(h.docs.lock().unwrap()[0].text.contains("```json\n{\"a\":1,\"b\":[1,2]}\n```"), "{}", h.docs.lock().unwrap()[0].text);
    let rust = t.dispatch("format_code", &args(json!({ "line": 9 }))).await.unwrap_err();
    assert!(rust.contains("only json and xml"), "{rust}");
    let outside = t.dispatch("format_code", &args(json!({ "line": 1 }))).await.unwrap_err();
    assert!(outside.contains("not inside a fenced code block"), "{outside}");
    h.docs.lock().unwrap()[0].text = "```xml\n<a><b>\n```\n".into();
    let bad = t.dispatch("format_code", &args(json!({ "line": 2 }))).await.unwrap_err();
    assert!(bad.contains("not valid XML"), "{bad}");
}

/// 시험용: 가짜 문서 주인의 첫 문서 글.
struct Host(Arc<FakeHost>);
impl Host {
    fn text(&self) -> String {
        self.0.docs.lock().unwrap()[0].text.clone()
    }
}

/// (2026-11-10) 앞맺음 읽기·쓰기와 절 단위 조작 도구.
#[tokio::test]
async fn front_matter_and_section_tools() {
    let src = "---\ntitle: 문서\ntags:\n  - a\n---\n\n# 하나\n\n글 1\n\n## 하나의 아래\n\n글 1-1\n\n# 둘\n\n글 2\n\n# 셋\n\n글 3\n";
    let host = Host(host(true, true));
    host.0.docs.lock().unwrap()[0].text = src.into();
    let t = Tools::new(host.0.clone(), "MDStudio", "0");
    let names: Vec<String> = t.tools().iter().map(|x| x.name.to_string()).collect();
    for n in ["get_front_matter", "set_front_matter", "section"] {
        assert!(names.contains(&n.to_string()), "{n}");
    }
    let fm = t.dispatch("get_front_matter", &args(json!({}))).await.unwrap();
    assert_eq!(fm["present"], true);
    assert_eq!(fm["properties"][0]["key"], "title");
    assert_eq!(fm["properties"][1]["value"], json!(["a"]));
    t.dispatch("set_front_matter", &args(json!({ "key": "draft", "value": true }))).await.unwrap();
    assert!(host.text().contains("tags:\n  - a\ndraft: true\n---\n"), "{}", host.text());
    t.dispatch("set_front_matter", &args(json!({ "key": "tags", "value": ["x", "y"] }))).await.unwrap();
    assert!(host.text().contains("tags:\n  - x\n  - y\ndraft: true\n"), "{}", host.text());
    t.dispatch("set_front_matter", &args(json!({ "key": "draft", "remove": true }))).await.unwrap();
    assert!(!host.text().contains("draft"), "{}", host.text());
    let same = t.dispatch("set_front_matter", &args(json!({ "key": "title", "value": "문서" }))).await.unwrap();
    assert_eq!(same["changed"], false);
    // 절: 내리기(아래 제목도 함께) · 올리기 · 자리 바꾸기 · 지우기
    t.dispatch("section", &args(json!({ "action": "demote", "heading": "하나" }))).await.unwrap();
    assert!(host.text().contains("## 하나\n") && host.text().contains("### 하나의 아래\n"), "{}", host.text());
    t.dispatch("section", &args(json!({ "action": "promote", "heading": "하나" }))).await.unwrap();
    assert!(host.text().contains("\n# 하나\n") && host.text().contains("\n## 하나의 아래\n"), "{}", host.text());
    assert!(t.dispatch("section", &args(json!({ "action": "promote", "heading": "하나" }))).await.is_err(), "1단계는 더 못 올린다");
    t.dispatch("section", &args(json!({ "action": "move_down", "heading": "하나" }))).await.unwrap();
    let text = host.text();
    let (one, two, three) = (text.find("# 하나\n").unwrap(), text.find("# 둘\n").unwrap(), text.find("# 셋\n").unwrap());
    assert!(two < one && one < three && text.find("## 하나의 아래").unwrap() > one, "{text}");
    t.dispatch("section", &args(json!({ "action": "move_up", "heading": "셋" }))).await.unwrap();
    let text = host.text();
    assert!(text.find("# 셋\n").unwrap() < text.find("# 하나\n").unwrap() && text.ends_with("글 1-1\n"), "{text}");
    assert!(t.dispatch("section", &args(json!({ "action": "move_up", "heading": "둘" }))).await.is_err(), "맨 위 절");
    t.dispatch("section", &args(json!({ "action": "delete", "heading": "하나의 아래" }))).await.unwrap();
    assert!(!host.text().contains("하나의 아래") && host.text().contains("글 1\n"), "{}", host.text());
    assert!(t.dispatch("section", &args(json!({ "action": "delete", "heading": "없는 제목" }))).await.is_err());
}

/// (2026-11-10) 각주·수식 넣기 도구.
#[tokio::test]
async fn footnote_and_math_tools() {
    let host = Host(host(true, true));
    host.0.docs.lock().unwrap()[0].text = "첫 문장.\n\n둘째[^1] 문장.\n\n[^1]: 있던 각주\n".into();
    let t = Tools::new(host.0.clone(), "MDStudio", "0");
    let r = t.dispatch("insert_footnote", &args(json!({ "text": "새 각주", "line": 1, "column": 5 }))).await.unwrap();
    assert_eq!(r["applied"], 2);
    assert_eq!(host.text(), "첫 문장[^2].\n\n둘째[^1] 문장.\n\n[^1]: 있던 각주\n\n[^2]: 새 각주\n");
    t.dispatch("insert_math", &args(json!({ "tex": "a^2+b^2", "line": 1, "column": 1 }))).await.unwrap();
    assert!(host.text().starts_with("$a^2+b^2$첫 문장"), "{}", host.text());
    t.dispatch("insert_math", &args(json!({ "tex": "x = 1", "block": true, "line": 2, "column": 1 }))).await.unwrap();
    assert!(host.text().contains("].\n\n$$\nx = 1\n$$\n\n둘째"), "{}", host.text());
    assert!(t.dispatch("insert_math", &args(json!({ "tex": "a $ b" }))).await.is_err());
    assert!(t.dispatch("insert_footnote", &args(json!({ "text": " " }))).await.is_err());
}

/// (2026-11-20) 범위 지우기: 쓰기 허락 때만 목록에, 확인 창 미리 보기는 지울 글(길면 가운데를 줄임), 끝 제외·줄바꿈 지우기,
/// 문서 밖·뒤집힘은 묻지 않고 오류, 빈 범위는 바꾸지 않음, destructiveHint.
#[tokio::test]
async fn delete_range_tool() {
    assert!(tool_list(false, &[]).iter().all(|t| t.name != "delete_range"), "쓰기가 꺼지면 목록에 없다");
    let all = tool_list(true, &[]);
    let d = all.iter().find(|t| t.name == "delete_range").expect("목록");
    assert_eq!(d.annotations.as_ref().and_then(|a| a.destructive_hint), Some(true));
    let deny = Host(host(true, false));
    let host = Host(host(true, true));
    host.0.docs.lock().unwrap()[0].text = "첫 줄 한글\n둘째 줄\n셋째\n".into();
    let t = Tools::new(host.0.clone(), "MDStudio", "0");
    // 한 줄 안: 칸은 코드 포인트, 끝 제외
    let r = t.dispatch("delete_range", &args(json!({ "line": 1, "column": 3, "end_line": 1, "end_column": 5 }))).await.unwrap();
    assert_eq!(r["result"]["deleted"], 2);
    assert_eq!(host.text(), "첫 한글\n둘째 줄\n셋째\n");
    {
        let asked = host.0.asked.lock().unwrap();
        let req = asked.last().unwrap();
        assert_eq!((req.tool.as_str(), req.preview.as_str()), ("delete_range", "줄 "), "미리 보기 = 지울 글");
        assert!(req.summary.contains("delete 2 chars from 1:3 to 1:5"), "{}", req.summary);
    }
    // 줄바꿈까지(다음 줄 1칸까지)
    t.dispatch("delete_range", &args(json!({ "line": 2, "column": 1, "end_line": 3, "end_column": 1 }))).await.unwrap();
    assert_eq!(host.text(), "첫 한글\n셋째\n");
    // 오류: 문서 밖·뒤집힘 — 묻지 않는다
    let asked = host.0.asked.lock().unwrap().len();
    assert!(t.dispatch("delete_range", &args(json!({ "line": 9, "column": 1, "end_line": 9, "end_column": 2 }))).await.unwrap_err().contains("outside the document"));
    assert!(t.dispatch("delete_range", &args(json!({ "line": 1, "column": 9, "end_line": 1, "end_column": 10 }))).await.unwrap_err().contains("outside the document"));
    assert!(t.dispatch("delete_range", &args(json!({ "line": 2, "column": 1, "end_line": 1, "end_column": 1 }))).await.unwrap_err().contains("before the start"));
    assert!(t.dispatch("delete_range", &args(json!({ "line": 1, "column": 1 }))).await.unwrap_err().contains("required"));
    let same = t.dispatch("delete_range", &args(json!({ "line": 1, "column": 2, "end_line": 1, "end_column": 2 }))).await.unwrap();
    assert_eq!(same["changed"], false);
    assert_eq!(host.0.asked.lock().unwrap().len(), asked, "오류·빈 범위는 묻지 않는다");
    // 긴 글: 미리 보기는 가운데를 줄인다
    host.0.docs.lock().unwrap()[0].text = format!("{}\n", "가".repeat(1000));
    t.dispatch("delete_range", &args(json!({ "line": 1, "column": 1, "end_line": 1, "end_column": 1001 }))).await.unwrap();
    let asked = host.0.asked.lock().unwrap();
    let p = &asked.last().unwrap().preview;
    assert!(p.contains("(450 chars omitted)") && p.chars().count() < 700, "{p}");
    assert_eq!(host.text(), "\n");
    // 거절하면 바뀌지 않는다
    let t = Tools::new(deny.0.clone(), "MDStudio", "0");
    assert!(t.dispatch("delete_range", &args(json!({ "line": 1, "column": 1, "end_line": 2, "end_column": 1 }))).await.unwrap_err().contains("declined"));
    assert!(deny.text().starts_with("# 제목\n"));
}
