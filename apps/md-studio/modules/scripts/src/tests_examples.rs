//! 기본 플러그인(`resources/plugins/<id>.js`) 가운데 망을 쓰거나 여러 문서를 다루는 것을 돌린다(망은 127.0.0.1 가짜 서버).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use lumi_script::Limits;
use serde_json::json;

use super::*;

fn bundled() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/plugins")
}

/// 받은 요청 하나(방법, 경로, 머리(소문자), 본문).
type Seen = Arc<Mutex<Vec<(String, String, Vec<(String, String)>, String)>>>;

fn serve() -> (String, Seen) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let seen: Seen = Arc::default();
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for stream in l.incoming().flatten() {
            let mut r = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            if r.read_line(&mut first).is_err() {
                continue;
            }
            let mut parts = first.split_whitespace();
            let (method, path) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
            let mut headers = Vec::new();
            loop {
                let mut line = String::new();
                if r.read_line(&mut line).is_err() || line.trim().is_empty() {
                    break;
                }
                if let Some((k, v)) = line.split_once(':') {
                    headers.push((k.trim().to_lowercase(), v.trim().to_string()));
                }
            }
            let len: usize = headers.iter().find(|(k, _)| k == "content-length").and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
            let mut body = vec![0; len];
            let _ = r.read_exact(&mut body);
            let body = String::from_utf8_lossy(&body).to_string();
            s2.lock().unwrap().push((method.clone(), path.clone(), headers.clone(), body.clone()));
            let (status, ctype, text) = route(&method, &path, &headers);
            let resp = format!(
                "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                text.len(),
                if method == "HEAD" { "" } else { text.as_str() }
            );
            let mut w = stream;
            let _ = w.write_all(resp.as_bytes());
        }
    });
    (base, seen)
}

fn route(method: &str, path: &str, _headers: &[(String, String)]) -> (&'static str, &'static str, String) {
    match path {
        "/ok/a" => ("200 OK", "text/html", "<p>ok</p>".into()),
        "/ok/nohead" => {
            if method == "HEAD" { ("405 Method Not Allowed", "text/plain", String::new()) } else { ("200 OK", "text/html", "<p>ok</p>".into()) }
        }
        "/bad/x" => ("404 Not Found", "text/html", "nope".into()),
        "/site/post" => (
            "200 OK",
            "text/html; charset=utf-8",
            "<html><head><title>좋은 글 | 블로그</title></head><body><nav>메뉴</nav><article><h1>본문 제목</h1><p>첫 <strong>문단</strong>과 <a href=\"/more\">더 보기</a>.</p><img src=\"img/a.png\" alt=\"그림\"></article><footer>바닥</footer></body></html>".into(),
        ),
        _ => ("404 Not Found", "text/plain", "?".into()),
    }
}

/// 기본 플러그인 하나(파일 하나짜리 `<id>.js`)를 임시 폴더로 복사한다.
fn stage(id: &str) -> Option<(tempfile::TempDir, PathBuf, Manifest)> {
    let src = bundled().join(format!("{id}.js"));
    assert!(is_single(&src), "resources/plugins/{id}.js 없음");
    let tmp = tempfile::tempdir().unwrap();
    let dst = tmp.path().join(format!("{id}.js"));
    std::fs::copy(&src, &dst).unwrap();
    let m = load_manifest(&dst).unwrap();
    Some((tmp, dst, m))
}

fn net(base: &str, secrets: &[(&str, &str)]) -> NetOptions {
    NetOptions {
        secrets: secrets.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
        max_requests: 0,
        rewrite: [
            ("https://ok.example", "ok"),
            ("https://bad.example", "bad"),
            ("https://site.example", "site"),
        ]
        .iter()
        .map(|(from, to)| (from.to_string(), format!("{base}/{to}")))
        .collect(),
        peers: Vec::new(),
    }
}

fn doc(text: &str) -> Session {
    Session { docs: vec![DocSnapshot::tab(1, "회의록", Some(r"C:\docs\회의록.md".into()), text, 0..0)], active: Some(1), ..Default::default() }
}

fn run(dir: &Path, m: &Manifest, args: serde_json::Value, s: Session, n: NetOptions) -> RunOutcome {
    run_operation(dir, m, "run", args, s, Limits::default(), n).map_err(|(e, log)| format!("{e} / {log:?}")).unwrap()
}

#[test]
fn link_check_reports_broken_links_only() {
    let Some((_t, dir, m)) = stage("link-check") else { return };
    let (base, _) = serve();
    let text = "# 링크\n\n[좋음](https://ok.example/a) [헤드없음](https://ok.example/nohead)\n\n[깨짐](https://bad.example/x)\n\n`[가짜](https://bad.example/y)`\n";
    let out = run(&dir, &m, json!({}), doc(text), net(&base, &[]));
    assert_eq!(out.result["checked"], json!(3), "{}", out.result);
    assert_eq!(out.result["broken"], json!(1));
    // 깨진 주소는 「점검 결과」 탭으로(나온 줄·칸) — 보고서 문서는 없다
    assert!(out.session.new_doc_texts().is_empty());
    let f: Vec<_> = out.session.findings.iter().map(|f| (f.line, f.column, f.message.clone())).collect();
    assert_eq!(f, vec![(Some(5), Some(1), "열리지 않음(HTTP 404): https://bad.example/x".to_string())], "{f:?}");
}

#[test]
fn web_clip_inserts_cleaned_markdown_at_caret() {
    let Some((_t, dir, m)) = stage("web-clip") else { return };
    let (base, _) = serve();
    let out = run(&dir, &m, json!({ "url": "https://site.example/post" }), doc("앞\n"), net(&base, &[]));
    assert_eq!(out.result["title"], json!("좋은 글 | 블로그"));
    let t = &out.session.docs[0].text;
    assert!(t.starts_with("## 좋은 글 \\| 블로그\n\n> 출처: <https://site.example/post>"), "{t}");
    assert!(t.contains("[더 보기](https://site.example/more)"), "{t}");
    assert!(t.contains("https://site.example/img/a.png"), "{t}");
    assert!(!t.contains("메뉴") && !t.contains("바닥"), "{t}");
}

#[test]
fn task_collector_gathers_open_tasks() {
    let Some((_t, dir, m)) = stage("task-collector") else { return };
    let mut s = doc("# 할 일\n\n- [ ] 첫째\n- [x] 끝남\n- [ ] 둘째\n");
    s.docs.push(DocSnapshot::tab(2, "빈 문서", None, "본문\n", 0..0));
    let out = run(&dir, &m, json!({}), s, NetOptions::default());
    assert_eq!(out.result["total"], json!(2));
    let t = &out.session.new_doc_texts()[0];
    assert!(t.contains("- [ ] 첫째 _(3줄)_") && t.contains("- [ ] 둘째 _(5줄)_"), "{t}");
}

/// 오늘의 노트: 날짜 제목(요일은 앱 언어대로)과 할 일·메모 칸이 있는 새 문서. 열린 이전 날짜 노트의 끝나지 않은 할 일을 옮겨 오고
/// (같은 글은 한 번), 그 노트·같은 날·뒷날 노트·날짜 없는 문서는 건드리거나 읽어 오지 않는다. 날짜는 인자로 고정한다.
#[test]
fn daily_note_carries_over_open_tasks_from_earlier_notes() {
    let Some((_t, dir, m)) = stage("daily-note") else { return };
    let earlier = "# 2026-11-12 (목)\n\n## 할 일\n\n- [ ] 보고서 마감\n- [x] 끝난 일\n- [ ] 전화하기\n  - 하위 메모\n";
    let mut s = doc("# 회의록\n\n- [ ] 날짜 없는 문서의 할 일\n");
    s.docs.push(DocSnapshot::tab(2, "어제", None, earlier, 0..0));
    s.docs.push(DocSnapshot::tab(3, "그제", None, "# 2026-11-11\n\n- [ ] 전화하기\n- [ ] 옛 일\n", 0..0));
    s.docs.push(DocSnapshot::tab(4, "내일", None, "# 2026-11-14\n\n- [ ] 미래의 일\n", 0..0));
    s.locale = "ko-KR".into();
    let out = run(&dir, &m, json!({ "date": "2026-11-13" }), s.clone(), NetOptions::default());
    assert_eq!((out.result["date"].clone(), out.result["carried"].clone()), (json!("2026-11-13"), json!(3)), "{}", out.result);
    let new = out.session.new_doc_texts();
    assert_eq!(new.len(), 1);
    assert_eq!(new[0], "# 2026-11-13 (금)\n\n## 할 일\n\n- [ ] 보고서 마감\n- [ ] 전화하기\n- [ ] 옛 일\n\n## 메모\n\n");
    assert_eq!(out.session.docs[1].text, earlier, "이전 노트는 그대로");
    // 영어 화면: 요일·칸 이름이 영어. 옮길 것이 없으면 빈 체크박스 하나
    s.locale = "en".into();
    s.docs.truncate(1);
    let out = run(&dir, &m, json!({ "date": "2026-11-15" }), s, NetOptions::default());
    assert_eq!(out.session.new_doc_texts()[0], "# 2026-11-15 (Sun)\n\n## To do\n\n- [ ] \n\n## Notes\n\n");
    // 날짜 인자가 없으면 오늘(값은 실행하는 날이라 꼴만 본다)
    let out = run(&dir, &m, json!({}), doc(""), NetOptions::default());
    let date = out.result["date"].as_str().unwrap().to_string();
    assert!(date.len() == 10 && out.session.new_doc_texts()[0].starts_with(&format!("# {date} (")), "{date}");
}

/// 매니페스트 `network` 에 없는 곳으로는 fetch 가 막는다(요청이 나가지 않는다).
#[test]
fn network_outside_manifest_is_refused() {
    let (base, seen) = serve();
    // 스크립트가 검사하지 않아도 fetch 가 막는다
    let root = tempfile::tempdir().unwrap();
    let d = root.path().join("x");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("main.js"), "sc.operation('run', async () => { try { await fetch('https://evil.example/'); return 'sent'; } catch (e) { return e.name + ':' + e.message; } });").unwrap();
    let m = Manifest::parse(r#"{"id":"x","network":["hooks.slack.com"]}"#).unwrap();
    let out = run(&d, &m, json!({}), doc(""), net(&base, &[]));
    let r = out.result.as_str().unwrap().to_string();
    assert!(r.starts_with("TypeError:") && r.contains("not in the allow list"), "{r}");
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn document_open_save_and_markdown_import() {
    let root = tempfile::tempdir().unwrap();
    let d = root.path().join("io");
    std::fs::create_dir_all(&d).unwrap();
    let file = root.path().join("메모.md");
    std::fs::write(&file, "\u{feff}# 메모\r\n본문\r\n").unwrap();
    let other = root.path().join("남의.md");
    std::fs::write(&other, "x").unwrap();
    let js = format!(
        r#"sc.operation('run', async () => {{
  const {{ doc }} = await sc.invoke('document.open', {{ path: {f} }});
  const {{ text }} = await sc.invoke('text.get', {{ doc }});
  await sc.invoke('text.insert', {{ doc, text: '\n추가' }});
  const saved = await sc.invoke('document.save', {{ doc }});
  let refused = '';
  try {{ await sc.invoke('document.save', {{ doc, path: {o} }}); }} catch (e) {{ refused = e.message; }}
  let bad = '';
  try {{ await sc.invoke('document.open', {{ path: 'C:\\x.exe' }}); }} catch (e) {{ bad = e.message; }}
  const {{ markdown }} = await sc.invoke('lumimd.markdown.import', {{ html: '<p><b>굵게</b> <del>줄</del></p>' }});
  return {{ text, saved: saved.doc === doc, refused, bad, markdown }};
}});"#,
        f = serde_json::to_string(&file.display().to_string()).unwrap(),
        o = serde_json::to_string(&other.display().to_string()).unwrap()
    );
    std::fs::write(d.join("main.js"), js).unwrap();
    let m = Manifest::parse(r#"{"id":"io","permissions":["document.read","document.write","text.read","text.write"]}"#).unwrap();
    // 열고 저장할 수 있는 곳 = 작업 폴더(앱이 채우는 뿌리, H3)
    let in_ws = || Session { roots: vec![root.path().to_path_buf()], ..doc("") };
    let out = run(&d, &m, json!({}), in_ws(), NetOptions::default());
    assert_eq!(out.result["text"], json!("# 메모\n본문\n"));
    assert_eq!(out.result["saved"], json!(true));
    assert!(out.result["refused"].as_str().unwrap().contains("cannot overwrite"), "{}", out.result);
    assert!(out.result["bad"].as_str().unwrap().contains("not a document file"), "{}", out.result);
    assert_eq!(out.result["markdown"], json!("**굵게** ~~줄~~"));
    let opened = out.session.docs.iter().find(|d| matches!(d.origin, DocOrigin::Opened(_))).unwrap();
    assert_eq!(opened.text, "# 메모\n본문\n\n추가");
    assert_eq!(out.session.saves.len(), 1);
    // 읽기 권한만으로는 저장 못 함
    let m2 = Manifest::parse(r#"{"id":"io","permissions":["document.read","text.read","text.write"]}"#).unwrap();
    let err = run_operation(&d, &m2, "run", json!({}), in_ws(), Limits::default(), NetOptions::default()).unwrap_err().0;
    assert!(err.to_string().contains("SC_E_DENIED"), "{err}");
}

#[test]
fn url_and_search_params_behave_like_the_web() {
    let root = tempfile::tempdir().unwrap();
    let d = root.path().join("u");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(
        d.join("main.js"),
        r#"sc.operation('run', async () => {
  const u = new URL('https://api.github.com/repos/a/b/issues');
  u.searchParams.set('labels', 'a b');
  u.searchParams.set('state', 'open');
  const rel = new URL('../x?y=1#z', 'https://h.example/p/q/r').href;
  let bad = '';
  try { new URL('nope'); } catch (e) { bad = e.name; }
  return { href: u.href, host: new URL('https://hooks.slack.com/s').hostname, rel, bad, s: String(u) === u.href };
});"#,
    )
    .unwrap();
    let m = Manifest::parse(r#"{"id":"u"}"#).unwrap();
    let out = run(&d, &m, json!({}), doc(""), NetOptions::default());
    assert_eq!(out.result["href"], json!("https://api.github.com/repos/a/b/issues?labels=a+b&state=open"));
    assert_eq!(out.result["host"], json!("hooks.slack.com"));
    assert_eq!(out.result["rel"], json!("https://h.example/p/x?y=1#z"));
    assert_eq!(out.result["bad"], json!("TypeError"));
    assert_eq!(out.result["s"], json!(true));
}

/// 실제 망으로 한 번 돌려 보는 확인(평소에는 건너뛴다): `cargo test -p md-studio-scripts live_ -- --ignored --nocapture`.
#[test]
#[ignore]
fn live_network_plugins_run_against_the_real_web() {
    let Some((_t, dir, m)) = stage("link-check") else { return };
    let text = "[ok](https://example.com/) [gone](https://github.com/no-such-user-zz91827/no-such-repo)\n";
    let out = run(&dir, &m, json!({}), doc(text), NetOptions::default());
    println!("link-check: {}", out.result);
    assert_eq!(out.result["checked"], json!(2), "{}", out.result);
    assert_eq!(out.result["broken"], json!(1), "{}", out.result);

    let Some((_t, dir, m)) = stage("web-clip") else { return };
    let out = run(&dir, &m, json!({ "url": "https://example.com/" }), doc(""), NetOptions::default());
    println!("web-clip: {}\n{}", out.result, out.session.docs[0].text);
    assert!(out.session.docs[0].text.contains("Example Domain"));
}
