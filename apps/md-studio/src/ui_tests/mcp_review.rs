//! MCP 검토(2026-11-08) 수정과 시험이 없던 앱 도구: 기한 지난 확인 창(B1)·읽기 전용(B2)·docx 내장 내보내기(B3)·
//! 문서 사본 즉시 갱신(B4)·변환 열기·묶음 열기/저장·명령 목록(메뉴·단축키·runs)·도구 숨김, 그리고 앱 도구 하나하나.
//!
//! 두 갈래로 부른다: ① 실제 서버와 같은 `Tools`(`mcp_ui::install` — 문서 사본·확인 대화상자·앱 도구 통로)를 앱의 tokio 런타임에서,
//! ② 앱 도구 처리기(`mcp_tools_app::handle`)를 바로. 시험 시계는 일부러 돌리지 않는다(0.5초 사본 갱신 타이머가 끼어들지 않게).

use std::io::Write as _;

use serde_json::{Value as J, json};

use super::*;
use crate::ext::mcp_tools_app::ConfirmForTest;
use crate::ext::mcp_ui::WriteConfirmForTest;

type Rx = tokio::sync::oneshot::Receiver<Result<J, String>>;

/// 시계를 돌리지 않고 조건을 기다린다(배경 스레드·앞쪽 작업만).
pub(super) fn spin_until(cx: &mut TestAppContext, what: &str, mut done: impl FnMut(&mut TestAppContext) -> bool) {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        if start.elapsed() > Duration::from_secs(30) {
            panic!("시간 초과: {what}");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// 떠 있는 확인 창의 [허락](쓰기 확인·앱 도구 확인 어느 쪽이든). 눌렀으면 참.
pub(super) fn approve_any(cx: &mut TestAppContext, h: &Harness) -> bool {
    let w = cx.update(|cx| cx.has_global::<WriteConfirmForTest>().then(|| cx.remove_global::<WriteConfirmForTest>().0));
    let a = cx.update(|cx| cx.has_global::<ConfirmForTest>().then(|| cx.remove_global::<ConfirmForTest>().0));
    let Some(submit) = w.or(a) else { return false };
    cx.update_window(h.window, |_, window, cx| submit.run(window, cx)).unwrap();
    true
}

/// 서버와 같은 도구 처리기(쓰기 허락).
fn tools(cx: &mut TestAppContext) -> (md_studio_mcp::Tools, Vec<gpui::Task<()>>) {
    cx.update(|cx| crate::ext::mcp_ui::install(true, cx))
}

/// `Tools::dispatch` 를 앱의 tokio 런타임에서 부르고 답을 기다린다. `approve` = 확인 창이 뜨면 허락.
fn dispatch(cx: &mut TestAppContext, h: &Harness, t: &md_studio_mcp::Tools, name: &str, args: J, approve: bool) -> Result<J, String> {
    let (t, name) = (t.clone(), name.to_string());
    let args = match args {
        J::Object(m) => m,
        _ => Default::default(),
    };
    let task = crate::ext::ai_ui::runtime().spawn(async move { t.dispatch(&name, &args).await });
    spin_until(cx, "MCP 도구 답", |cx| {
        if approve {
            approve_any(cx, h);
        }
        task.is_finished()
    });
    crate::ext::ai_ui::runtime().block_on(task).unwrap()
}

/// 앱 도구 처리기를 바로 부른다.
fn call(cx: &mut TestAppContext, h: &Harness, tool: &str, args: J) -> Rx {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let tool = tool.to_string();
    cx.update_window(h.window, move |_, window, cx| crate::ext::mcp_tools_app::handle(tool, args, tx, window, cx)).unwrap();
    cx.run_until_parked();
    rx
}

/// 답을 기다린다(필요하면 확인 창 허락).
fn answer(cx: &mut TestAppContext, h: &Harness, mut rx: Rx, approve: bool) -> Result<J, String> {
    let mut got = None;
    spin_until(cx, "앱 도구 답", |cx| {
        if approve {
            approve_any(cx, h);
        }
        match rx.try_recv() {
            Ok(r) => {
                got = Some(r);
                true
            }
            Err(tokio::sync::oneshot::error::TryRecvError::Closed) => {
                got = Some(Err("closed".into()));
                true
            }
            Err(_) => false,
        }
    });
    got.unwrap()
}

fn run_tool(cx: &mut TestAppContext, h: &Harness, tool: &str, args: J) -> Result<J, String> {
    let rx = call(cx, h, tool, args);
    answer(cx, h, rx, true)
}

/// 파일 도구 허용 폴더에 시험 작업 폴더를 더한다(설정 > MCP 「폴더 추가」와 같은 길). 2026-11-13 부터 파일 도구는 허용 폴더
/// (탐색기 폴더·열린 문서 폴더·설정) 안에서만 돈다.
fn allow_work(cx: &mut TestAppContext, h: &Harness) {
    let w = h.work();
    cx.update(|cx| crate::ext::settings_ui::add_allowed_folder(w, cx));
}

fn doc_id(cx: &mut TestAppContext) -> i64 {
    active_tab(cx).entity_id().as_u64() as i64
}

/// B1: 서버가 더 기다리지 않으면(기한 지남 = 클라이언트 끊김과 같은 길: 받는 쪽이 버려짐) 확인 창을 닫고, 늦게 허락해도 바꾸지 않는다.
/// 쓰기 확인(모듈 도구)과 앱 도구 확인 둘 다.
#[gpui::test]
fn expired_confirmation_closes_and_late_approve_changes_nothing(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "가 나 가\n", 0..0);
    let (t, _tasks) = tools(cx);
    // ① 모듈 쓰기 도구
    let task = {
        let t = t.clone();
        let args = json!({ "old": "가", "new": "다", "all": true }).as_object().unwrap().clone();
        crate::ext::ai_ui::runtime().spawn(async move { t.dispatch("replace_all", &args).await })
    };
    spin_until(cx, "쓰기 확인 창", |cx| cx.read(|cx| cx.has_global::<WriteConfirmForTest>()));
    frame(cx, &h);
    assert!(dialog_open(cx, &h));
    let late = cx.update(|cx| cx.remove_global::<WriteConfirmForTest>().0);
    // 기한이 지나면 서버 쪽 기다림(받는 쪽)이 버려진다 — 끊김도 같은 길
    task.abort();
    spin_until(cx, "서버 기다림 끝", |_| task.is_finished());
    cx.executor().advance_clock(Duration::from_millis(500));
    frame(cx, &h);
    assert!(!dialog_open(cx, &h), "기한이 지난 확인 창은 닫힌다");
    cx.update_window(h.window, |_, window, cx| late.run(window, cx)).unwrap();
    settle(cx, &h);
    assert_eq!(text(cx), "가 나 가\n", "늦은 허락은 아무것도 바꾸지 않는다");

    // ② 앱 도구(새 문서)
    let tabs = tab_count(cx);
    let (tx, rx) = tokio::sync::oneshot::channel();
    cx.update_window(h.window, move |_, window, cx| crate::ext::mcp_tools_app::handle("new_document".into(), json!({ "text": "x" }), tx, window, cx)).unwrap();
    frame(cx, &h);
    assert!(dialog_open(cx, &h));
    let late = cx.update(|cx| cx.remove_global::<ConfirmForTest>().0);
    drop(rx);
    cx.executor().advance_clock(Duration::from_millis(500));
    frame(cx, &h);
    assert!(!dialog_open(cx, &h));
    cx.update_window(h.window, |_, window, cx| late.run(window, cx)).unwrap();
    settle(cx, &h);
    assert_eq!(tab_count(cx), tabs, "늦은 허락으로 새 문서가 생기지 않는다");
}

/// B2: 읽기 전용 탭은 쓰기 도구·앱 쓰기 도구(넣기·되돌리기)를 묻지 않고 거절. 확인 창이 뜬 뒤 읽기 전용이 되면 허락해도 거절.
#[gpui::test]
fn read_only_tab_refuses_writes(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "본문\n", 0..0);
    let (t, _tasks) = tools(cx);
    run_command(cx, &h, "view.read_only");
    assert!(cx.read(|cx| crate::tab_flags::is_read_only(&active_tab_ro(cx), cx)));
    let e = dispatch(cx, &h, &t, "insert_text", json!({ "text": "X" }), false).unwrap_err();
    assert!(e.contains("read-only"), "{e}");
    assert!(!dialog_open(cx, &h), "묻지 않는다");
    for tool in ["undo", "insert_snippet", "insert_image"] {
        let rx = call(cx, &h, tool, json!({ "name": "x", "path": "C:\\x.png" }));
        let r = answer(cx, &h, rx, false);
        assert!(r.as_ref().is_err_and(|e| e.contains("read-only")), "{tool}: {r:?}");
        assert!(!dialog_open(cx, &h), "{tool}");
    }
    assert_eq!(text(cx), "본문\n");
    // 확인 창이 떠 있는 동안 읽기 전용이 되면 허락해도 거절
    run_command(cx, &h, "view.read_only");
    let task = {
        let t = t.clone();
        let args = json!({ "text": "X", "line": 1, "column": 1 }).as_object().unwrap().clone();
        crate::ext::ai_ui::runtime().spawn(async move { t.dispatch("insert_text", &args).await })
    };
    spin_until(cx, "쓰기 확인 창", |cx| cx.read(|cx| cx.has_global::<WriteConfirmForTest>()));
    run_command(cx, &h, "view.read_only");
    approve_any(cx, &h);
    spin_until(cx, "답", |_| task.is_finished());
    let r = crate::ext::ai_ui::runtime().block_on(task).unwrap();
    assert!(r.is_err_and(|e| e.contains("read-only")));
    assert_eq!(text(cx), "본문\n");
}

fn active_tab_ro(cx: &gpui::App) -> Entity<MdTab> {
    AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab()).unwrap()
}

/// B4: 새 문서·허락한 쓰기 바로 뒤의 호출이 새 사본을 본다(0.5초 갱신을 기다리지 않는다). 시험 시계를 돌리지 않으므로 갱신 타이머는 돌지 않는다.
#[gpui::test]
fn snapshot_follows_new_document_and_sequential_edits(cx: &mut TestAppContext) {
    let h = start(cx);
    let (t, _tasks) = tools(cx);
    let r = dispatch(cx, &h, &t, "new_document", json!({ "text": "# 새 글\n하나\n" }), true).unwrap();
    let id = r["doc"].as_i64().unwrap();
    let read = dispatch(cx, &h, &t, "read_document", json!({ "doc": id }), false).unwrap();
    assert_eq!(read["text"], "# 새 글\n하나\n", "새 문서를 곧바로 읽는다");
    // 잇따른 두 편집: 둘째는 첫째가 바꾼 글을 기준으로(사본이 묵으면 「문서가 바뀌었다」로 거절됐다)
    dispatch(cx, &h, &t, "replace_all", json!({ "doc": id, "old": "하나", "new": "둘" }), true).unwrap();
    dispatch(cx, &h, &t, "replace_all", json!({ "doc": id, "old": "둘", "new": "셋" }), true).unwrap();
    assert_eq!(dispatch(cx, &h, &t, "read_document", json!({ "doc": id }), false).unwrap()["text"], "# 새 글\n셋\n");
    let ctx = dispatch(cx, &h, &t, "get_context", json!({}), false).unwrap();
    assert_eq!(ctx["document"]["id"], id);
}

/// B3 + export 형식마다: docx 는 Pandoc 없이 내장으로(배경 Pandoc 갈래가 아님), html·pdf 도. 숨긴 아래한글(hwp·hwpx)은 거절한다. 있는 파일은 overwrite 없이 안 덮는다.
#[gpui::test]
fn export_every_built_in_format(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 제목\n\n본문 **굵게**\n", 0..0);
    allow_work(cx, &h);
    let dir = h.work();
    let formats: [(&str, &[u8]); 5] = [("docx", b"PK"), ("hwpx", b"PK"), ("html", b"<!doctype"), ("pdf", b"%PDF"), ("hwp", &[0xD0, 0xCF])];
    for (fmt, magic) in formats {
        let path = dir.join(format!("out.{fmt}"));
        // 아래한글 내보내기는 숨긴 동안 MCP 로도 나가지 않는다(`export::HANCOM_EXPORT`)
        if matches!(fmt, "hwp" | "hwpx") && !crate::export::HANCOM_EXPORT {
            let e = run_tool(cx, &h, "export", json!({ "format": fmt, "path": path.display().to_string() })).unwrap_err();
            assert!(e.contains("unknown format") && !path.exists(), "{fmt}: {e}");
            continue;
        }
        let r = run_tool(cx, &h, "export", json!({ "format": fmt, "path": path.display().to_string() }));
        assert!(r.is_ok(), "{fmt}: {r:?}");
        let bytes = read_bytes(&path);
        assert!(bytes.starts_with(magic), "{fmt}: {:?}", &bytes[..8.min(bytes.len())]);
    }
    let docx = std::fs::File::open(dir.join("out.docx")).unwrap();
    let mut z = zip::ZipArchive::new(docx).unwrap();
    assert!(z.by_name("word/document.xml").is_ok());
    let again = run_tool(cx, &h, "export", json!({ "format": "docx", "path": dir.join("out.docx").display().to_string() }));
    assert!(again.is_err_and(|e| e.contains("overwrite")));
    assert!(run_tool(cx, &h, "export", json!({ "format": "docx", "path": dir.join("out.docx").display().to_string(), "overwrite": true })).is_ok());
    // Pandoc 형식은 Pandoc 이 있을 때만 — 없으면 분명한 오류
    let odt = dir.join("out.odt");
    match run_tool(cx, &h, "export", json!({ "format": "odt", "path": odt.display().to_string() })) {
        Ok(_) => assert!(odt.exists()),
        Err(e) => assert!(e.to_lowercase().contains("pandoc"), "{e}"),
    }
    assert!(run_tool(cx, &h, "export", json!({ "format": "docx", "path": "relative.docx" })).is_err());
}

/// (2026-11-13) 파일 도구 허용 폴더: 밖이면 확인 창 없이 거절(모델이 알아들을 문구 — 무엇이 허용되는지·사용자에게 무엇을 물을지),
/// 열린 문서의 폴더·탐색기 폴더·설정에 더한 폴더는 허용, 막힌 폴더는 허용 폴더 안이라도 막힌다. 설정 추가는 중복을 한 번만.
#[gpui::test]
fn file_tools_stay_inside_allowed_folders(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 허용\n", 0..0);
    let outside = h.dir.path().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("a.md"), "# 밖\n").unwrap();
    let out_html = outside.join("out.html");
    // ① 아무 데도 허용되지 않은 폴더: 내보내기·열기·찾기 모두 거절, 확인 창 없음, 파일 없음
    let e = run_tool(cx, &h, "export", json!({ "format": "html", "path": out_html.display().to_string() })).unwrap_err();
    assert!(e.contains("outside the folders") && e.contains("Nothing was done") && e.contains("Settings > MCP"), "{e}");
    assert!(!out_html.exists());
    assert!(!dialog_open(cx, &h), "확인 창 전에 거절");
    let e = run_tool(cx, &h, "open_document", json!({ "path": outside.join("a.md").display().to_string() })).unwrap_err();
    assert!(e.contains("outside the folders"), "{e}");
    let e = run_tool(cx, &h, "search_files", json!({ "query": "밖", "folder": outside.display().to_string() })).unwrap_err();
    assert!(e.contains("outside the folders"), "{e}");
    // ② 탐색기 폴더(작업 폴더)로 열면 허용
    let o = outside.display().to_string();
    cx.update(|cx| lumi_shell::update_app_prefs::<Prefs>(cx, move |p| p.files.roots = vec![o.clone()]));
    let r = run_tool(cx, &h, "search_files", json!({ "query": "밖", "folder": outside.display().to_string() })).unwrap();
    assert_eq!(r["matches"].as_array().map(Vec::len), Some(1), "{r}");
    cx.update(|cx| lumi_shell::update_app_prefs::<Prefs>(cx, |p| p.files.roots.clear()));
    // ③ 열린 문서의 폴더는 저절로 허용(작업 폴더에 문서를 열면 그 폴더로 내보낼 수 있다)
    save_to(cx, &h, "열린.md", "# 열린\n");
    let r = run_tool(cx, &h, "export", json!({ "format": "html", "path": h.work().join("열린.html").display().to_string() })).unwrap();
    assert!(h.work().join("열린.html").exists(), "{r}");
    // ④ 설정 > MCP 「허용 폴더」에 더하면 허용(같은 폴더는 한 번만)
    for _ in 0..2 {
        let p = outside.clone();
        cx.update(|cx| crate::ext::settings_ui::add_allowed_folder(p, cx));
    }
    assert_eq!(cx.read(|cx| crate::ext::ext_prefs::ext(cx).mcp.allowed_folders.len()), 1);
    run_tool(cx, &h, "export", json!({ "format": "html", "path": out_html.display().to_string() })).unwrap();
    assert!(out_html.exists());
    // ⑤ 막힌 폴더(앱 데이터 폴더)는 그 위 폴더가 허용돼 있어도 막힌다
    let root = h.dir.path().to_path_buf();
    cx.update(|cx| crate::ext::settings_ui::add_allowed_folder(root, cx));
    let data = crate::data_dir().expect("데이터 폴더");
    let e = run_tool(cx, &h, "save_document", json!({ "path": data.join("x.md").display().to_string() })).unwrap_err();
    assert!(e.contains("protected"), "{e}");
}

/// (2026-11-13) 내장 형식 내보내기도 배경에서: 도구를 부른 직후 UI 스레드는 이미 돌아와 있고(파일은 아직 없을 수 있다), 답은
/// 배경 일이 끝난 뒤 MCP 답으로 온다.
#[gpui::test]
fn builtin_export_answers_from_the_background(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, &"# 큰 문서\n\n본문 줄입니다.\n".repeat(2000), 0..0);
    allow_work(cx, &h);
    let path = h.work().join("큰.pdf");
    let (tx, rx) = tokio::sync::oneshot::channel();
    let args = json!({ "format": "pdf", "path": path.display().to_string() });
    cx.update_window(h.window, move |_, window, cx| crate::ext::mcp_tools_app::handle("export".into(), args, tx, window, cx)).unwrap();
    // 확인 창 [허락] — 누른 호출(UI)은 짓기를 기다리지 않고 돌아온다
    let submit = cx.update(|cx| cx.remove_global::<ConfirmForTest>().0);
    cx.update_window(h.window, |_, window, cx| submit.run(window, cx)).unwrap();
    let r = answer(cx, &h, rx, false).unwrap();
    assert_eq!(r["path"], path.display().to_string());
    assert!(r["bytes"].as_u64().unwrap() > 1000);
    assert!(read_bytes(&path).starts_with(b"%PDF"));
}

/// 작은 PNG(시험 자료): 앱의 수식 굽기로 만든다(내용은 상관없다 — 그림 파일이면 된다).
fn png() -> Vec<u8> {
    md_studio_render::math_png("x", &Default::default()).expect("png").png
}

/// open_document: 마크다운·글·TextBundle 폴더·TextPack 은 그대로, HWPX 는 `.md` 로 바꿔 연다(markdown_path·overwrite·열린 탭·암호).
#[gpui::test]
fn open_document_plain_bundles_and_conversion(cx: &mut TestAppContext) {
    let h = start(cx);
    allow_work(cx, &h);
    let dir = h.work();
    let md = dir.join("가.md");
    std::fs::write(&md, "# 가\n").unwrap();
    let r = run_tool(cx, &h, "open_document", json!({ "path": md.display().to_string() })).unwrap();
    assert_eq!(r["doc"].as_i64(), Some(doc_id(cx)));
    assert_eq!(text(cx), "# 가\n");
    let tabs = tab_count(cx);
    let again = run_tool(cx, &h, "open_document", json!({ "path": md.display().to_string() })).unwrap();
    assert_eq!(again["doc"], r["doc"], "이미 열린 것은 그 탭");
    assert_eq!(tab_count(cx), tabs);
    let txt = dir.join("나.txt");
    std::fs::write(&txt, "글\n").unwrap();
    run_tool(cx, &h, "open_document", json!({ "path": txt.display().to_string() })).unwrap();
    assert_eq!(text(cx), "글\n");
    // TextBundle 폴더
    let tb = dir.join("묶음.textbundle");
    std::fs::create_dir_all(tb.join("assets")).unwrap();
    std::fs::write(tb.join("text.md"), "# 묶음\n").unwrap();
    std::fs::write(tb.join("info.json"), r#"{"version":2}"#).unwrap();
    run_tool(cx, &h, "open_document", json!({ "path": tb.display().to_string() })).unwrap();
    assert_eq!(text(cx), "# 묶음\n");
    // TextPack
    let tp = dir.join("팩.textpack");
    {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&tp).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("info.json", o).unwrap();
        z.write_all(br#"{"version":2}"#).unwrap();
        z.start_file("text.md", o).unwrap();
        z.write_all("# 팩\n".as_bytes()).unwrap();
        z.finish().unwrap();
    }
    run_tool(cx, &h, "open_document", json!({ "path": tp.display().to_string() })).unwrap();
    assert_eq!(text(cx), "# 팩\n");
    // 변환 열기(HWPX → 같은 폴더 같은 이름 .md)
    let hwpx = dir.join("한글.hwpx");
    std::fs::write(&hwpx, md_studio_export::hwpx::render("# 한글 제목\n\n한글 본문\n", "t").unwrap().bytes).unwrap();
    let r = run_tool(cx, &h, "open_document", json!({ "path": hwpx.display().to_string() })).unwrap();
    let target = dir.join("한글.md");
    assert!(target.exists(), "{r}");
    assert_eq!(r["markdown_path"], target.display().to_string());
    assert!(text(cx).contains("한글 본문"), "{}", text(cx));
    assert_eq!(r["doc"].as_i64(), Some(doc_id(cx)));
    // 있는 .md 는 overwrite 없이 안 바꾸고, 열린 탭의 파일은 overwrite 여도 안 바꾼다
    let e = run_tool(cx, &h, "open_document", json!({ "path": hwpx.display().to_string() })).unwrap_err();
    assert!(e.contains("overwrite"), "{e}");
    let e = run_tool(cx, &h, "open_document", json!({ "path": hwpx.display().to_string(), "overwrite": true })).unwrap_err();
    assert!(e.contains("open in another tab"), "{e}");
    // markdown_path 로 다른 자리
    let other = dir.join("다른.md");
    let r = run_tool(cx, &h, "open_document", json!({ "path": hwpx.display().to_string(), "markdown_path": other.display().to_string() })).unwrap();
    assert!(other.exists() && r["markdown_path"] == other.display().to_string());
    assert!(run_tool(cx, &h, "open_document", json!({ "path": hwpx.display().to_string(), "markdown_path": "상대.md" })).is_err());
    // 암호 문서는 묻지 않고 거절
    let locked = dir.join("잠김.hwpx");
    let plain = md_studio_export::hwpx::render("# 잠김\n", "t").unwrap().bytes;
    std::fs::write(&locked, md_studio_export::doc_crypt::hwpx_encrypt(&plain, "1234", &["Contents/header.xml", "Contents/section0.xml"], 1000).unwrap()).unwrap();
    let e = run_tool(cx, &h, "open_document", json!({ "path": locked.display().to_string() })).unwrap_err();
    assert!(e.contains("password"), "{e}");
    assert!(!dialog_open(cx, &h), "암호 창을 띄우지 않는다");
    assert!(run_tool(cx, &h, "open_document", json!({ "path": dir.join("없음.md").display().to_string() })).unwrap_err().contains("does not exist"));
}

/// save_document: 경로 없는 새 문서는 거절, 다른 이름(.md)·있는 파일 overwrite·TextBundle·TextPack 으로 저장.
#[gpui::test]
fn save_document_plain_and_bundles(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "file.new");
    set_text(cx, &h, "# 저장\n", 0..0);
    assert!(run_tool(cx, &h, "save_document", json!({})).unwrap_err().contains("needs path"));
    allow_work(cx, &h);
    let dir = h.work();
    let p = dir.join("저장.md");
    let read = |p: &Path| std::fs::read_to_string(p).unwrap().replace("\r\n", "\n").trim_start_matches('\u{feff}').to_string();
    let r = run_tool(cx, &h, "save_document", json!({ "path": p.display().to_string() })).unwrap();
    assert_eq!(r["path"], p.display().to_string());
    assert_eq!(read(&p), "# 저장\n");
    set_text(cx, &h, "# 저장 2\n", 0..0);
    run_tool(cx, &h, "save_document", json!({})).unwrap();
    assert_eq!(read(&p), "# 저장 2\n");
    let other = dir.join("남.md");
    std::fs::write(&other, "남의 글").unwrap();
    assert!(run_tool(cx, &h, "save_document", json!({ "path": other.display().to_string() })).unwrap_err().contains("overwrite"));
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "남의 글");
    let tb = dir.join("묶음.textbundle");
    run_tool(cx, &h, "save_document", json!({ "path": tb.display().to_string() })).unwrap();
    assert!(tb.is_dir() && md_studio_files::bundle::find_text_file(&tb).is_some(), "TextBundle 폴더");
    let tp = dir.join("팩.textpack");
    run_tool(cx, &h, "save_document", json!({ "path": tp.display().to_string() })).unwrap();
    assert!(read_bytes(&tp).starts_with(b"PK"));
    assert!(run_tool(cx, &h, "save_document", json!({ "path": dir.join("x.exe").display().to_string() })).is_err());
}

/// 보기·읽기 도구: select·set_view·fold·bookmark·get_workspace·get_user_info·list_recent_files·list_library — 묻지 않는다.
#[gpui::test]
fn view_and_read_app_tools(cx: &mut TestAppContext) {
    // 최근 파일: 허용 폴더(작업 폴더) 안만 경로를 보이고 밖은 개수만(docs/93)
    let work = tempfile::tempdir().unwrap();
    let inside = work.path().join("a.md");
    std::fs::write(&inside, "a").unwrap();
    let (root, inside_s) = (work.path().display().to_string(), inside.display().to_string());
    let h = start_with(cx, move |p| {
        p.files.roots = vec![root.clone()];
        p.files.recent = vec![inside_s.clone(), "C:\\a.md".into()];
    });
    set_text(cx, &h, "# 하나\n본문 찾기 본문\n## 둘\n끝\n", 0..0);
    let r = run_tool(cx, &h, "select", json!({ "text": "본문", "occurrence": 2 })).unwrap();
    let sel = cx.read(|cx| active_tab_ro(cx).read(cx).editor().read(cx).selected_range());
    assert_eq!((r["start"].as_u64().unwrap() as usize, r["end"].as_u64().unwrap() as usize), (sel.start, sel.end));
    assert_eq!(&text(cx)[sel], "본문");
    run_tool(cx, &h, "select", json!({ "line": 2, "column": 1, "end_line": 2, "end_column": 3 })).unwrap();
    let sel = cx.read(|cx| active_tab_ro(cx).read(cx).editor().read(cx).selected_range());
    assert_eq!(&text(cx)[sel], "본문");
    assert!(run_tool(cx, &h, "select", json!({ "text": "없는 글" })).is_err());
    assert_eq!(run_tool(cx, &h, "set_view", json!({ "mode": "source" })).unwrap()["preview"], false);
    assert_eq!(run_tool(cx, &h, "set_view", json!({ "mode": "split" })).unwrap()["preview"], true);
    assert_eq!(run_tool(cx, &h, "fold", json!({ "action": "collapse_all" })).unwrap()["done"], true);
    assert_eq!(run_tool(cx, &h, "fold", json!({ "action": "expand_all" })).unwrap()["done"], true);
    assert!(run_tool(cx, &h, "fold", json!({ "action": "to_level" })).is_err(), "level 이 없으면 거절");
    assert_eq!(run_tool(cx, &h, "bookmark", json!({ "action": "toggle", "line": 3 })).unwrap()["done"], true);
    assert_eq!(run_tool(cx, &h, "bookmark", json!({ "action": "next" })).unwrap()["done"], true);
    assert_eq!(run_tool(cx, &h, "bookmark", json!({ "action": "clear" })).unwrap()["done"], true);
    assert!(run_tool(cx, &h, "bookmark", json!({ "action": "nope" })).is_err());
    assert!(!dialog_open(cx, &h), "보기 도구는 묻지 않는다");
    let ws = run_tool(cx, &h, "get_workspace", json!({})).unwrap();
    assert!(ws.get("open").is_some() && ws.get("folder").is_some(), "{ws}");
    // 사용자 정보는 설정 > MCP 에서 켰을 때만(기본 끔 — 꺼져 있으면 이유를 담은 오류, docs/93)
    let e = run_tool(cx, &h, "get_user_info", json!({})).unwrap_err();
    assert!(e.contains("turned off") && e.contains("Settings > MCP"), "{e}");
    cx.update(|cx| crate::ext::ext_prefs::update_ext(cx, |e| e.mcp.share_user_info = true));
    let u = run_tool(cx, &h, "get_user_info", json!({})).unwrap();
    assert!(u.get("name").is_some() && u.get("signature").is_some(), "{u}");
    cx.update(|cx| crate::ext::ext_prefs::update_ext(cx, |e| e.mcp.share_user_info = false));
    let recent = run_tool(cx, &h, "list_recent_files", json!({})).unwrap();
    assert_eq!(recent["files"], json!([inside.display().to_string()]), "{recent}");
    assert_eq!(recent["outside_allowed_folders"], 1, "{recent}");
    for kind in ["template", "snippet"] {
        let l = run_tool(cx, &h, "list_library", json!({ "kind": kind })).unwrap();
        assert_eq!(l["kind"], kind);
        assert!(l["items"].is_array());
    }
    assert!(run_tool(cx, &h, "list_library", json!({ "kind": "phrase" })).is_err());
    // 클립아트는 제거됐다(2026-11-12): 목록 종류도 넣기 도구도 없다
    assert!(run_tool(cx, &h, "list_library", json!({ "kind": "clipart" })).is_err());
    assert!(run_tool(cx, &h, "insert_clipart", json!({ "name": "x" })).is_err());
}

/// 넣기·되돌리기·서식 새 문서(확인 뒤): insert_snippet·insert_image·undo·new_from_template.
#[gpui::test]
fn insert_undo_and_template_tools(cx: &mut TestAppContext) {
    let h = start(cx);
    let body = "# 넣기\n";
    let path = save_to(cx, &h, "넣기.md", body);
    set_text(cx, &h, body, body.len()..body.len());
    // 조각
    let snippets = run_tool(cx, &h, "list_library", json!({ "kind": "snippet" })).unwrap();
    assert!(snippets["items"].as_array().is_some_and(|a| !a.is_empty()), "조각 목록");
    if let Some(name) = snippets["items"].as_array().and_then(|a| a.first()).and_then(|i| i["name"].as_str()).map(str::to_string) {
        let before = text(cx);
        run_tool(cx, &h, "insert_snippet", json!({ "name": name })).unwrap();
        assert_ne!(text(cx), before, "조각이 들어갔다");
        // 되돌리기 = 실행 취소 한 번
        focus_editor(cx, &h);
        run_tool(cx, &h, "undo", json!({})).unwrap();
        assert_eq!(text(cx), before, "되돌리기");
    }
    assert!(run_tool(cx, &h, "insert_snippet", json!({ "name": "없는 조각" })).unwrap_err().contains("not found"));
    // 그림(문서 옆 .assets 로 복사)
    let img = h.work().join("그림.png");
    std::fs::write(&img, png()).unwrap();
    let r = run_tool(cx, &h, "insert_image", json!({ "path": img.display().to_string(), "alt": "빨강" })).unwrap();
    let rel = r["path"].as_str().unwrap().to_string();
    assert!(text(cx).contains(&rel), "{}", text(cx));
    assert!(path.parent().unwrap().join(&rel).exists());
    assert!(run_tool(cx, &h, "insert_image", json!({ "path": h.work().join("x.txt").display().to_string() })).is_err());
    // 서식으로 새 문서
    let tpls = run_tool(cx, &h, "list_library", json!({ "kind": "template" })).unwrap();
    assert!(tpls["items"].as_array().is_some_and(|a| !a.is_empty()), "서식 목록");
    if let Some(name) = tpls["items"].as_array().and_then(|a| a.first()).and_then(|i| i["name"].as_str()).map(str::to_string) {
        let tabs = tab_count(cx);
        let r = run_tool(cx, &h, "new_from_template", json!({ "name": name, "title": "서식 문서" })).unwrap();
        assert_eq!(tab_count(cx), tabs + 1);
        assert_eq!(r["doc"].as_i64(), Some(doc_id(cx)));
    }
    assert!(run_tool(cx, &h, "new_from_template", json!({ "name": "없는 서식" })).is_err());
}

/// (2026-11-13) MCP 문서 상태: 텍스트팩은 본문이 작업 사본이라 문서 표식만으로는 바깥 변경을 못 본다 — 탭 감시와 같은 판정
/// (`outside_changed` = 문서 표식 또는 `.textpack` 표식)으로 changed, save_document 는 force 없이 거절(작업 사본 경로 대신 묶음 경로),
/// 지우면 missing. 시계를 돌리지 않으니 감시가 끼어들지 않는다.
#[gpui::test]
fn textpack_outside_change_is_reported_as_disk_changed(cx: &mut TestAppContext) {
    use md_studio_mcp::Disk;
    let h = start(cx);
    allow_work(cx, &h);
    let tp = h.work().join("상태.textpack");
    let pack = |text: &str| {
        let tmp = tp.with_extension("tmp-pack");
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&tmp).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("info.json", o).unwrap();
            z.write_all(br#"{"version":2}"#).unwrap();
            z.start_file("text.md", o).unwrap();
            z.write_all(text.as_bytes()).unwrap();
            z.finish().unwrap();
        }
        std::fs::rename(&tmp, &tp).unwrap();
    };
    pack("# 처음\n");
    run_tool(cx, &h, "open_document", json!({ "path": tp.display().to_string() })).unwrap();
    let t = active_tab(cx);
    let disk = |cx: &mut TestAppContext| cx.read(|cx| crate::ext::mcp_ui::disk_state(t.read(cx)));
    assert_eq!(disk(cx), Disk::Ok);
    set_text(cx, &h, "# 처음\n\n앱에서 고침\n", 0..0);
    // 다른 프로그램이 `.textpack` 을 바꿨다(길이가 달라 표식이 꼭 달라진다)
    pack("# 다른 프로그램이 쓴 더 긴 본문입니다\n");
    assert!(!cx.read(|cx| t.read(cx).document().disk_changed()), "작업 사본은 그대로 — 문서 표식만으로는 못 본다");
    assert_eq!(disk(cx), Disk::Changed);
    let id = t.entity_id().as_u64() as i64;
    assert!(cx.read(crate::ext::mcp_ui::snapshot).iter().any(|d| d.id == id && d.disk == Disk::Changed), "모델이 보는 문서 목록");
    let e = run_tool(cx, &h, "save_document", json!({ "doc": id })).unwrap_err();
    assert!(e.contains("changed outside") && e.contains("상태.textpack"), "{e}");
    assert!(pack_has(&tp, "다른 프로그램"), "덮어쓰지 않았다");
    // 지우면 missing(작업 사본이 남아 있어도)
    std::fs::remove_file(&tp).unwrap();
    assert_eq!(disk(cx), Disk::Missing);
}

fn pack_has(pack: &std::path::Path, needle: &str) -> bool {
    use std::io::Read as _;
    let mut z = zip::ZipArchive::new(std::fs::File::open(pack).unwrap()).unwrap();
    let mut s = String::new();
    z.by_name("text.md").unwrap().read_to_string(&mut s).unwrap();
    s.contains(needle)
}

/// search_files(폴더 내용 찾기 — 배경)·find_files(Everything, 없으면 분명한 오류)·open_url(받기를 갈아 끼워 실제 네트워크 없이).
#[gpui::test]
fn search_find_and_open_url(cx: &mut TestAppContext) {
    let h = start(cx);
    allow_work(cx, &h);
    let dir = h.work();
    std::fs::write(dir.join("a.md"), "첫 줄\n찾을 말 여기\n").unwrap();
    std::fs::write(dir.join("b.md"), "없음\n").unwrap();
    let r = run_tool(cx, &h, "search_files", json!({ "query": "찾을", "folder": dir.display().to_string() })).unwrap();
    let m = r["matches"].as_array().unwrap();
    assert_eq!(m.len(), 1, "{r}");
    assert_eq!(m[0]["line"], 2);
    assert!(run_tool(cx, &h, "search_files", json!({ "query": "x", "folder": "relative" })).is_err());
    // find_files 는 이 PC 의 실제 Everything 에 묻는다 — 꺼져 있거나 다른 시험과 겹쳐 IPC 가 실패할 수 있으니 오류 글은 따지지 않는다
    // (거르기는 `mcp_tools_more::tests::find_files_shows_only_allowed_folders` 가 본다). 답이 오면 꼴만 본다
    if let Ok(v) = run_tool(cx, &h, "find_files", json!({ "query": "a.md", "max_results": 5 })) {
        assert!(v["files"].is_array(), "{v}");
    }
    // open_url: 받기를 갈아 끼운다(브라우저·네트워크 없음)
    cx.update(|cx| {
        let fetch: std::rc::Rc<dyn Fn(&str) -> Result<(String, String), String>> = std::rc::Rc::new(|url: &str| Ok(("웹 글".to_string(), format!("# 웹 글\n\n{url}\n"))));
        cx.set_global(crate::ext::mcp_tools_more::UrlFetchForTest(fetch));
    });
    let tabs = tab_count(cx);
    let r = run_tool(cx, &h, "open_url", json!({ "url": "https://example.com/post" })).unwrap();
    assert_eq!(r["title"], "웹 글");
    assert_eq!(tab_count(cx), tabs + 1);
    assert!(text(cx).contains("https://example.com/post"));
    assert!(run_tool(cx, &h, "open_url", json!({ "url": "file:///C:/x" })).is_err(), "http(s) 만");
}

/// list_commands: 메뉴 경로·단축키·runs(now/later), run_command 답이 그에 맞다. 도구 숨김(스크립트 꺼짐·Windows 밖 find_files).
#[gpui::test]
fn list_commands_menu_shortcut_runs_and_hidden_tools(cx: &mut TestAppContext) {
    let h = start(cx);
    let l = run_tool(cx, &h, "list_commands", json!({})).unwrap();
    let cmds = l["commands"].as_array().unwrap();
    let find = |id: &str| cmds.iter().find(|c| c["name"] == id).unwrap_or_else(|| panic!("{id}")).clone();
    let bold = find("format.bold");
    assert!(bold["menu"].as_str().unwrap().contains(" > "), "{bold}");
    assert!(bold["shortcut"].as_str().is_some_and(|s| s.contains('B')), "{bold}");
    assert_eq!(bold["runs"], "now");
    // 대화상자를 여는 명령은 later
    let table = find("insert.table");
    assert_eq!(table["runs"], "later", "{table}");
    assert_eq!(l["count"].as_u64(), Some(cmds.len() as u64));
    // 메뉴에 없는 편집기 명령도 낸다(menu = null). 허용 목록 밖(시스템·설정·파일·클립보드·OS·네트워크)은 내지 않는다(docs/93)
    let word = find("editor.word_left");
    assert!(word["menu"].is_null(), "{word}");
    assert!(cmds.len() > 150, "메뉴 밖 편집기 명령까지 낸다: {}", cmds.len());
    assert!(cmds.iter().all(|c| crate::ext::mcp_tools_app::mcp_command_allowed(c["name"].as_str().unwrap())), "허용 목록 밖 명령이 목록에 있다");
    for blocked in [
        "app.quit", "app.settings", "app.toggle_theme", "explorer.delete", "explorer.rename", "tools.keymap_file", "tools.mcp_claude_desktop", "list.select_all",
        "editor.gutter_goto", "file.open", "file.save", "file.save_as", "file.export", "file.export_pdf", "file.open_folder", "file.recent_0", "edit.paste",
        "edit.copy", "edit.cut", "go.follow_link", "tabs.reveal", "spot.image_open", "insert.download_images", "insert.image", "view.terminal", "terminal.new",
        "help.homepage", "help.privacy", "help.store_update", "ai.edit.summarize", "edit.find_in_files", "tabs.close_all",
    ] {
        assert!(!cmds.iter().any(|c| c["name"] == blocked), "목록에 없어야 한다: {blocked}");
        assert!(!crate::ext::mcp_tools_app::mcp_command_allowed(blocked), "{blocked}");
    }
    // 메뉴 경로로도 거른다
    let menu_word = bold["menu"].as_str().unwrap().split(" > ").next().unwrap().to_string();
    let f = run_tool(cx, &h, "list_commands", json!({ "filter": menu_word })).unwrap();
    assert!(f["commands"].as_array().unwrap().iter().any(|c| c["name"] == "format.bold"));
    // run_command: now 는 done, later 는 queued
    let minimap = |cx: &mut TestAppContext| cx.read(|cx| lumi_shell::app_prefs::<Prefs>(cx).is_some_and(|p| p.display.minimap));
    let before = minimap(cx);
    let r = run_tool(cx, &h, "run_command", json!({ "command": "view.minimap" })).unwrap();
    assert_eq!(r["done"], true, "{r}");
    assert_eq!(minimap(cx), !before, "답이 왔을 때 이미 실행됐다");
    run_command(cx, &h, "view.minimap");
    let r = run_tool(cx, &h, "run_command", json!({ "command": "insert.table" })).unwrap();
    assert_eq!(r["queued"], true, "{r}");
    // 막은 명령은 실행도 거절한다(알고 있는 ID 라도)
    let e = run_tool(cx, &h, "run_command", json!({ "command": "app.settings" })).unwrap_err();
    assert!(e.contains("not available over MCP"), "{e}");
    let e = run_tool(cx, &h, "run_command", json!({ "command": "explorer.delete" })).unwrap_err();
    assert!(e.contains("not available over MCP"), "{e}");
    // 허용 목록 밖 = 거절(파일 대화상자·OS 열기 — 예전 거부 목록은 통과시켰다)
    for id in ["file.save_as", "file.open", "go.follow_link"] {
        let e = run_tool(cx, &h, "run_command", json!({ "command": id })).unwrap_err();
        assert!(e.contains("not available over MCP"), "{id}: {e}");
    }
    settle(cx, &h);
    if dialog_open(cx, &h) {
        close_dialog(cx, &h);
    }
    // 도구 숨김
    let tools = crate::ext::mcp_tools_app::app_tools();
    if !crate::ext::SCRIPTS_ENABLED {
        assert!(!tools.contains(&"list_extensions") && !tools.contains(&"invoke_extension"));
        let rx = call(cx, &h, "invoke_extension", json!({ "name": "a.b" }));
        let r = answer(cx, &h, rx, false);
        assert!(r.is_err_and(|e| e.contains("not available")));
    }
    assert_eq!(tools.contains(&"find_files"), cfg!(windows));
    let listed: Vec<String> = md_studio_mcp::tool_list(true, &tools).iter().map(|t| t.name.to_string()).collect();
    for t in &tools {
        assert!(listed.contains(&t.to_string()), "{t}");
    }
}

/// render_picture: 수식·다이어그램을 PNG(base64)로 — 문서는 건드리지 않는다. 모르는 종류·빈 글·못 그리는 글은 오류.
#[gpui::test]
fn render_picture_tool(cx: &mut TestAppContext) {
    use base64::Engine as _;
    let h = start(cx);
    set_text(cx, &h, "그대로\n", 0..0);
    let r = run_tool(cx, &h, "render_picture", json!({ "kind": "math", "source": "a^2 + b^2 = c^2" })).unwrap();
    assert_eq!(r["format"], "png");
    assert!(r["width"].as_u64().unwrap() > 10 && r["height"].as_u64().unwrap() > 5, "{}", r["width"]);
    let png = base64::engine::general_purpose::STANDARD.decode(r["png_base64"].as_str().unwrap()).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(png.len() as u64, r["bytes"].as_u64().unwrap());
    let r = run_tool(cx, &h, "render_picture", json!({ "kind": "dot", "source": "digraph { a -> b }", "dark": true })).unwrap();
    assert!(r["png_base64"].as_str().unwrap().len() > 100);
    assert!(run_tool(cx, &h, "render_picture", json!({ "kind": "plantuml", "source": "x" })).is_err());
    assert!(run_tool(cx, &h, "render_picture", json!({ "kind": "math", "source": "  " })).is_err());
    assert_eq!(text(cx), "그대로\n");
}

/// MCP 요청·응답은 메시지 창에 한 줄씩 남는다(인자·결과는 잘라서). 실패한 호출도 남는다.
#[gpui::test]
fn mcp_calls_are_logged_in_the_messages_panel(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 제목\n\n본문\n", 0..0);
    let (t, _tasks) = tools(cx);
    let lines = |cx: &mut TestAppContext| -> Vec<String> { cx.read(|cx| crate::ext::scripts_ui::log_lines(cx)).into_iter().map(|l| l.2).collect() };
    assert!(dispatch(cx, &h, &t, "get_context", json!({}), false).is_ok());
    spin_until(cx, "요청·응답 기록", |cx| lines(cx).iter().filter(|l| l.contains("get_context")).count() >= 2);
    let log = lines(cx);
    assert!(log.iter().any(|l| l.starts_with("MCP 요청") && l.contains("get_context")), "{log:?}");
    assert!(log.iter().any(|l| l.starts_with("MCP 응답") && l.contains("get_context") && l.contains("ms")), "{log:?}");
    // 없는 도구: 실패도 남는다
    assert!(dispatch(cx, &h, &t, "no_such_tool", json!({ "x": 1 }), false).is_err());
    spin_until(cx, "실패 기록", |cx| lines(cx).iter().any(|l| l.contains("no_such_tool") && l.contains("실패")));
    // 긴 인자는 잘린다(문서 글 전체가 기록에 남지 않는다)
    let long = "가".repeat(5000);
    let _ = dispatch(cx, &h, &t, "no_such_tool", json!({ "text": long }), false);
    spin_until(cx, "긴 인자 기록", |cx| lines(cx).iter().filter(|l| l.starts_with("MCP 요청") && l.contains("no_such_tool")).count() >= 2);
    assert!(lines(cx).iter().all(|l| l.chars().count() <= 400), "한 줄은 길지 않다");
}


/// docs/93: `run_command` 허용 목록의 이름이 모두 실제 명령이다(이름이 바뀌면 조용히 빠지지 않게). 등록부에 있지만 허용 목록에 없는
/// 명령은 기본 거부(새 명령 포함) — 번호 꼴은 숫자만.
#[gpui::test]
fn run_command_allow_list_matches_the_registry(cx: &mut TestAppContext) {
    let _h = start(cx);
    let ids: Vec<String> = cx.read(|cx| cx.global::<lumi_shell::ActionRegistry>().specs().iter().map(|s| s.id().to_string()).collect());
    for id in crate::ext::mcp_tools_app::mcp_command_list() {
        assert!(ids.iter().any(|x| x == id), "허용 목록의 명령이 등록부에 없다: {id}");
    }
    for id in ["go.bookmark_set_1", "go.bookmark_goto_9", "view.fold_level_3", "window.doc_0"] {
        assert!(ids.iter().any(|x| x == id) && crate::ext::mcp_tools_app::mcp_command_allowed(id), "{id}");
    }
    for id in ["go.bookmark_set_", "go.bookmark_set_x", "window.doc_1/../app.quit", "view.fold_level_123", "format.something_new", "file.new_thing"] {
        assert!(!crate::ext::mcp_tools_app::mcp_command_allowed(id), "{id}");
    }
    let denied = ids.iter().filter(|id| !crate::ext::mcp_tools_app::mcp_command_allowed(id)).count();
    assert!(denied > 150, "등록부 대부분은 허용 목록 밖이다: {denied}");
}

/// docs/93 재점검 2·3: 허용 목록에 **보호를 끄는 토글**(읽기 전용)과 **허용 목록 밖 명령으로 넘어가는 명령**(개체 편집 → 그림 삽입)이
/// 없다. AI 가 `run_command` 로 읽기 전용을 풀고 쓰기 도구를 부르는 길이 막혀 있다(읽기 전용 탭은 그대로, 쓰기는 거절).
#[gpui::test]
fn allow_list_has_no_protection_toggles_or_forwarders(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "본문\n", 0..0);
    for id in ["view.read_only", "edit.edit_object", "insert.image", "spot.image_edit", "spot.insert_image", "tools.mcp_toggle", "app.settings"] {
        assert!(!crate::ext::mcp_tools_app::mcp_command_allowed(id), "{id}");
    }
    // 이름으로 본 보호·권한 토글이 목록에 섞여 있지 않다(읽기 전용·자동 저장·확인·MCP·플러그인·스크립트·설정)
    for id in crate::ext::mcp_tools_app::mcp_command_list() {
        for word in ["read_only", "autosave", "auto_save", "confirm", "mcp", "plugin", "script", "trust", "permission", "settings"] {
            assert!(!id.contains(word), "보호·권한 명령이 허용 목록에 있다: {id}");
        }
    }
    // 재현: 읽기 전용 탭에서 AI 가 토글을 불러도 풀리지 않고, 쓰기 도구는 계속 거절된다
    run_command(cx, &h, "view.read_only");
    let e = run_tool(cx, &h, "run_command", json!({ "command": "view.read_only" })).unwrap_err();
    assert!(e.contains("not available over MCP"), "{e}");
    assert!(cx.read(|cx| crate::tab_flags::is_read_only(&active_tab_ro(cx), cx)), "읽기 전용은 그대로다");
    let rx = call(cx, &h, "insert_snippet", json!({ "name": "x" }));
    assert!(answer(cx, &h, rx, false).is_err_and(|e| e.contains("read-only")));
    let e = run_tool(cx, &h, "run_command", json!({ "command": "edit.edit_object" })).unwrap_err();
    assert!(e.contains("not available over MCP"), "{e}");
    assert_eq!(text(cx), "본문\n");
    let l = run_tool(cx, &h, "list_commands", json!({})).unwrap();
    assert!(!l["commands"].as_array().unwrap().iter().any(|c| c["name"] == "view.read_only" || c["name"] == "edit.edit_object"), "목록에도 없다");
}

/// docs/93 재점검 1: `get_user_info` 를 꺼 두면(기본) AI 가 부른 조각·서식 펼치기도 `{{작성자}}`·`{{소속}}`·`{{이메일}}` 을 빈 값으로
/// 둔다 — 채워 넣으면 AI 가 문서 읽기로 그 값을 얻는다. 날짜 토큰은 그대로. 켜면 채운다. 사용자가 직접 넣는 길(`expanded`)은 늘 채운다.
#[gpui::test]
fn agent_snippets_and_templates_withhold_user_info_when_sharing_is_off(cx: &mut TestAppContext) {
    let h = start_with(cx, |p| {
        p.ext.user.name = "홍길동".into();
        p.ext.user.org = "루미연구소".into();
        p.ext.user.email = "hong@example.com".into();
    });
    let body = "{{작성자}}/{{author}}/{{소속}}/{{org}}/{{이메일}}/{{email}}/{{year}}\n";
    let root = cx.read(|cx| lumi_shell::prefs_path(cx)).and_then(|p| p.parent().map(std::path::Path::to_path_buf)).expect("설정 폴더");
    for dir in ["snippets", "templates"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
        std::fs::write(root.join(dir).join("정보시험.md"), body).unwrap();
    }
    let year = chrono::Local::now().format("%Y").to_string();
    let secrets = ["홍길동", "루미연구소", "hong@example.com"];
    let os_user = std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default();
    set_text(cx, &h, "", 0..0);
    // 꺼짐(기본): 빈 값
    run_tool(cx, &h, "insert_snippet", json!({ "name": "정보시험" })).unwrap();
    let got = text(cx);
    assert_eq!(got, format!("//////{year}\n"), "사용자 정보 토큰은 빈 값, 날짜는 그대로");
    assert!(secrets.iter().all(|s| !got.contains(s)) && (os_user.is_empty() || !got.contains(&os_user)), "{got}");
    run_tool(cx, &h, "new_from_template", json!({ "name": "정보시험" })).unwrap();
    assert_eq!(text(cx), format!("//////{year}\n"), "서식도 같다");
    // 사용자가 직접 넣는 길은 그대로 채운다
    let tpl = cx.read(|cx| crate::templates_ui::load(md_studio_files::templates::Kind::Snippet, cx)).into_iter().find(|t| t.name == "정보시험").unwrap();
    let (by_user, _) = cx.read(|cx| crate::templates_ui::expanded(&tpl, cx)).unwrap();
    assert!(secrets.iter().all(|s| by_user.contains(s)), "{by_user}");
    let (by_agent, _) = cx.read(|cx| crate::templates_ui::expanded_for_agent(&tpl, &Default::default(), cx)).unwrap();
    assert!(secrets.iter().all(|s| !by_agent.contains(s)), "{by_agent}");
    // 켜면 AI 경로도 채운다
    cx.update(|cx| crate::ext::ext_prefs::update_ext(cx, |e| e.mcp.share_user_info = true));
    run_tool(cx, &h, "new_from_template", json!({ "name": "정보시험" })).unwrap();
    let got = text(cx);
    assert!(secrets.iter().all(|s| got.contains(s)), "{got}");
}

/// 편집기의 줄마다 고른 범위(정렬).
pub(super) fn caret_ranges(cx: &mut TestAppContext) -> Vec<(usize, usize)> {
    let e = editor(cx);
    let mut v: Vec<(usize, usize)> = cx.read(|cx| e.read(cx).caret_ranges()).into_iter().map(|r| (r.start, r.end)).collect();
    v.sort();
    v
}

/// (2026-11-20) `select` block=true: 편집기에서 Alt+Shift+↓↓→→ 로 만든 열 블록과 같은 여러 캐럿 상태(한글 2칸·짧은 줄은 줄 끝까지),
/// 줄 끝 너머 칸(가상 열), 그대로 입력하면 줄마다 들어감, 모서리가 빠지거나 문서 밖이면 오류. 묻지 않는다.
#[gpui::test]
fn select_block_is_the_editor_column_block(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let body = "가나다라마\nabcdefgh\n가a나b다\n";
    // ① 편집기 열 블록: 1줄 2칸(가 뒤)에서 Alt+Shift+↓ 둘, → 둘(셋째 줄의 다음 글자 경계 3·5칸)
    set_text(cx, &h, body, 3..3);
    focus_editor(cx, &h);
    // 열 블록 넓히기 키는 OS 마다 다르다(포크 `column_select.rs`: 맥 ⌘⌃방향, 그 밖 Alt+Shift+방향)
    let (down, right) = if cfg!(target_os = "macos") { ("cmd-ctrl-down", "cmd-ctrl-right") } else { ("alt-shift-down", "alt-shift-right") };
    press(cx, &h, &format!("{down} {down} {right} {right}"));
    let by_keys = caret_ranges(cx);
    assert_eq!(by_keys.len(), 3, "{by_keys:?}");
    // ② MCP: 같은 두 모서리(1줄 2칸 ~ 3줄 4칸 = b 앞, 화면 칸 2..5)
    set_text(cx, &h, body, 0..0);
    let r = run_tool(cx, &h, "select", json!({ "block": true, "line": 1, "column": 2, "end_line": 3, "end_column": 4 })).unwrap();
    assert_eq!(caret_ranges(cx), by_keys, "편집기 열 블록과 같은 상태");
    assert!(cx.read(|cx| active_tab_ro(cx).read(cx).editor().read(cx).has_column_block()), "열 블록으로 인식");
    assert_eq!(r["rows"], 3);
    let texts: Vec<&str> = r["ranges"].as_array().unwrap().iter().map(|x| x["text"].as_str().unwrap()).collect();
    // 한글은 2칸: 첫 줄 2..5칸 = 나(2-4)·다(4-6, 오른쪽 가장자리에 걸쳐 들어감), 둘째 줄 = cde, 셋째 줄 = a나
    assert_eq!(texts, ["나다", "cde", "a나"], "{r}");
    assert_eq!(r["ranges"][0]["start"], json!({ "line": 1, "column": 2 }));
    assert!(!dialog_open(cx, &h), "보기 도구는 묻지 않는다");
    // 그대로 입력하면 줄마다 바뀐다(실행 취소 한 번)
    focus_editor(cx, &h);
    press(cx, &h, "x");
    assert_eq!(text(cx), "가x라마\nabxfgh\n가xb다\n");
    // ③ 줄 끝 너머 칸: 2줄 3칸 ~ 3줄 12칸(그 줄은 5글자 = 8칸, 6칸 넘음 → 14칸) — 두 줄 모두 줄 끝까지
    set_text(cx, &h, body, 0..0);
    let r = run_tool(cx, &h, "select", json!({ "block": true, "line": 2, "column": 3, "end_line": 3, "end_column": 12 })).unwrap();
    let texts: Vec<&str> = r["ranges"].as_array().unwrap().iter().map(|x| x["text"].as_str().unwrap()).collect();
    assert_eq!(texts, ["cdefgh", "a나b다"], "{r}");
    // ④ 오류
    let e = run_tool(cx, &h, "select", json!({ "block": true, "line": 1, "column": 1 })).unwrap_err();
    assert!(e.contains("needs line, column, end_line and end_column"), "{e}");
    let e = run_tool(cx, &h, "select", json!({ "block": true, "line": 1, "column": 1, "end_line": 9, "end_column": 1 })).unwrap_err();
    assert!(e.contains("outside the document"), "{e}");
}

/// (2026-11-20) `delete_range`: 확인 창(미리 보기 = 지울 글) 뒤 지우고 실행 취소 한 번으로 되돌린다. 문서 밖은 묻지 않고 오류,
/// 거절하면 그대로.
#[gpui::test]
fn delete_range_confirms_and_undoes_in_one_step(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "첫 줄\n지울 줄\n끝\n", 0..0);
    let (t, _tasks) = tools(cx);
    // 확인 창이 뜬다(미리 보기 = 지울 글 — 글은 md-studio-mcp 시험 delete_range_tool 이 본다)
    let task = {
        let t = t.clone();
        let args = json!({ "line": 2, "column": 1, "end_line": 3, "end_column": 1 }).as_object().unwrap().clone();
        crate::ext::ai_ui::runtime().spawn(async move { t.dispatch("delete_range", &args).await })
    };
    spin_until(cx, "쓰기 확인 창", |cx| cx.read(|cx| cx.has_global::<WriteConfirmForTest>()));
    frame(cx, &h);
    assert!(dialog_open(cx, &h));
    approve_any(cx, &h);
    spin_until(cx, "답", |_| task.is_finished());
    let r = crate::ext::ai_ui::runtime().block_on(task).unwrap().unwrap();
    assert_eq!(r["result"]["deleted"], 5, "{r}");
    assert_eq!(text(cx), "첫 줄\n끝\n");
    // 실행 취소 한 번
    focus_editor(cx, &h);
    press(cx, &h, "secondary-z");
    assert_eq!(text(cx), "첫 줄\n지울 줄\n끝\n", "한 번에 되돌린다");
    // 문서 밖: 묻지 않는다
    let e = dispatch(cx, &h, &t, "delete_range", json!({ "line": 7, "column": 1, "end_line": 7, "end_column": 2 }), false).unwrap_err();
    assert!(e.contains("outside the document"), "{e}");
    assert!(!dialog_open(cx, &h));
    // 거절
    let task = {
        let t = t.clone();
        let args = json!({ "line": 1, "column": 1, "end_line": 1, "end_column": 3 }).as_object().unwrap().clone();
        crate::ext::ai_ui::runtime().spawn(async move { t.dispatch("delete_range", &args).await })
    };
    spin_until(cx, "쓰기 확인 창", |cx| cx.read(|cx| cx.has_global::<WriteConfirmForTest>()));
    cx.update(|cx| cx.remove_global::<WriteConfirmForTest>());
    frame(cx, &h);
    press(cx, &h, "escape");
    spin_until(cx, "거절 답", |_| task.is_finished());
    assert!(crate::ext::ai_ui::runtime().block_on(task).unwrap().unwrap_err().contains("declined"));
    assert_eq!(text(cx), "첫 줄\n지울 줄\n끝\n");
}

/// 설정 폴더(내 템플릿·스니펫 뿌리)에 같은 이름의 템플릿과 스니펫을 쓴다.
pub(super) fn write_user_template(cx: &mut TestAppContext, name: &str, body: &str) {
    let root = cx.read(|cx| lumi_shell::prefs_path(cx)).and_then(|p| p.parent().map(std::path::Path::to_path_buf)).expect("설정 폴더");
    for dir in ["snippets", "templates"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
        std::fs::write(root.join(dir).join(format!("{name}.md")), body).unwrap();
    }
}

/// (2026-11-20) 사용자 정의 토큰: list_library 가 토큰 목록을 주고, values 로 채우고(없는 것은 그대로, 코드 울타리 안은 손대지 않음),
/// 기본 토큰 이름은 확인 창 전에 거절(사용자 정보 공유 설정 우회 금지), 값 안의 토큰은 다시 펼치지 않는다.
#[gpui::test]
fn template_values_fill_custom_tokens_only(cx: &mut TestAppContext) {
    let h = start_with(cx, |p| {
        p.ext.user.name = "홍길동".into();
        p.ext.user.email = "hong@example.com".into();
    });
    let body = "# {{고객}} 제안서\n담당: {{작성자}} / 부서: {{담당 부서}} / 기한: {{기한}}\n\n```hbs\n{{고객}}\n```\n";
    write_user_template(cx, "값시험", body);
    set_text(cx, &h, "", 0..0);
    for kind in ["template", "snippet"] {
        let l = run_tool(cx, &h, "list_library", json!({ "kind": kind, "query": "값시험" })).unwrap();
        let item = l["items"].as_array().unwrap().iter().find(|i| i["name"] == "값시험").cloned().unwrap_or_else(|| panic!("{l}"));
        assert_eq!(item["tokens"], json!(["고객", "담당 부서", "기한"]), "{kind}: {item}");
    }
    // 새 문서: 준 값만, 코드 울타리 안 {{고객}} 은 그대로, 사용자 정보는 공유가 꺼져 있어 빈 값
    let r = run_tool(cx, &h, "new_from_template", json!({ "name": "값시험", "values": { "고객": "ACME {{작성자}}", "담당 부서": "영업", "없는 토큰": "x" } })).unwrap();
    assert_eq!(text(cx), "# ACME {{작성자}} 제안서\n담당:  / 부서: 영업 / 기한: {{기한}}\n\n```hbs\n{{고객}}\n```\n");
    assert_eq!(r["tokens"], json!({ "filled": ["고객", "담당 부서"], "unfilled": ["기한"], "unknown": ["없는 토큰"] }), "{r}");
    // 기본 토큰 이름은 확인 창 전에 거절(대소문자 무시)
    for key in ["작성자", "Author", "email", "커서"] {
        let rx = call(cx, &h, "new_from_template", json!({ "name": "값시험", "values": { key: "가짜" } }));
        let e = answer(cx, &h, rx, false).unwrap_err();
        assert!(e.contains("built-in token"), "{key}: {e}");
        assert!(!dialog_open(cx, &h), "{key}: 묻지 않는다");
    }
    for bad in [json!({ "values": ["x"] }), json!({ "values": { "고객": [["x"]] } }), json!({ "values": { " 고객": "x" } })] {
        let mut a = bad.clone();
        a["name"] = json!("값시험");
        let rx = call(cx, &h, "insert_snippet", a);
        assert!(answer(cx, &h, rx, false).is_err(), "{bad}");
        assert!(!dialog_open(cx, &h));
    }
    // 스니펫: 캐럿 자리에, 값 없이 부르면 토큰이 그대로
    set_text(cx, &h, "", 0..0);
    run_tool(cx, &h, "insert_snippet", json!({ "name": "값시험", "values": { "기한": "12월" } })).unwrap();
    assert!(text(cx).starts_with("# {{고객}} 제안서\n담당:  / 부서: {{담당 부서}} / 기한: 12월\n"), "{}", text(cx));
    assert!(!text(cx).contains("홍길동") && !text(cx).contains("hong@"), "사용자 정보 공유가 꺼져 있다");
}

/// (2026-11-20, docs/101) 반복·조건 블록: list_library 의 `blocks`, 목록 값으로 행 반복(`tokens.repeats`), 항목 필드의 기본 토큰
/// 이름은 확인 창 전에 거절, 블록 안 {{작성자}} 도 공유 설정을 따른다, 짝 안 맞는 태그는 줄 번호와 함께 오류(문서는 그대로).
#[gpui::test]
fn template_blocks_repeat_rows_from_list_values(cx: &mut TestAppContext) {
    let h = start_with(cx, |p| p.ext.user.name = "홍길동".into());
    let body = "# {{고객}}\n{{#each 품목}}\n- {{@번호}}. {{이름}} × {{수량}} ({{작성자}})\n{{/each}}\n{{#if 비고}}\n비고: {{비고}}\n{{/if}}\n";
    write_user_template(cx, "블록시험", body);
    write_user_template(cx, "블록고장", "머리\n{{#each 품목}}\n- {{이름}}\n");
    set_text(cx, &h, "", 0..0);
    let l = run_tool(cx, &h, "list_library", json!({ "kind": "template", "query": "블록시험" })).unwrap();
    let item = l["items"].as_array().unwrap().iter().find(|i| i["name"] == "블록시험").cloned().unwrap_or_else(|| panic!("{l}"));
    assert_eq!(item["tokens"], json!(["고객", "비고"]), "{item}");
    assert_eq!(item["blocks"], json!([{ "name": "품목", "kind": "each", "fields": ["이름", "수량"] }, { "name": "비고", "kind": "if" }]), "{item}");
    let r = run_tool(cx, &h, "new_from_template", json!({ "name": "블록시험", "values": { "고객": "ACME", "품목": [{ "이름": "키보드", "수량": 2 }, { "이름": "펜", "수량": "3" }] } })).unwrap();
    assert_eq!(text(cx), "# ACME\n- 1. 키보드 × 2 ()\n- 2. 펜 × 3 ()\n", "행 반복, 비운 조건 절은 빠짐, 공유가 꺼져 작성자는 빈 값");
    assert_eq!(r["tokens"]["repeats"], json!({ "품목": 2 }), "{r}");
    // 항목 필드의 기본 토큰 이름은 확인 창 전에 거절
    let rx = call(cx, &h, "new_from_template", json!({ "name": "블록시험", "values": { "품목": [{ "작성자": "가짜" }] } }));
    assert!(answer(cx, &h, rx, false).unwrap_err().contains("built-in token"));
    assert!(!dialog_open(cx, &h));
    // 짝 안 맞는 태그·없는 이름: 확인 창을 띄우지 않고 바로 오류(줄 번호), 새 문서 없음 — 사용자가 [확인]을 누른 뒤에야
    // 실패하지 않게(2026-11-20 사용자 지시)
    let before = text(cx);
    let rx = call(cx, &h, "new_from_template", json!({ "name": "블록고장", "values": { "품목": ["a"] } }));
    let e = answer(cx, &h, rx, false).unwrap_err();
    assert!(e.contains("line 2") && e.contains("{{/each}}"), "{e}");
    assert!(!dialog_open(cx, &h), "구조 오류는 확인 창 전에");
    let rx = call(cx, &h, "insert_snippet", json!({ "name": "없는 스니펫" }));
    assert!(answer(cx, &h, rx, false).unwrap_err().contains("not found"));
    assert!(!dialog_open(cx, &h), "없는 이름도 확인 창 전에");
    assert_eq!(text(cx), before, "문서를 만들지 않았다");
}
