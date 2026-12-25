//! 묶음 M: `fetch` 병렬(보내고 한 번 양보한 뒤 받기)·`Response.arrayBuffer()`·확장끼리 부르기(`calls`).

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use lumi_script::Limits;
use serde_json::json;

use super::*;

/// 연결마다 스레드 하나: `/slow/<n>` 은 300ms 뒤 `n`, `/bin` 은 바이트 0·1·254·255.
fn serve_parallel() -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in l.incoming().flatten() {
            std::thread::spawn(move || {
                let mut r = BufReader::new(stream.try_clone().unwrap());
                let mut first = String::new();
                let _ = r.read_line(&mut first);
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).is_err() || line.trim().is_empty() {
                        break;
                    }
                }
                let path = first.split_whitespace().nth(1).unwrap_or("").to_string();
                let body: Vec<u8> = if let Some(n) = path.strip_prefix("/slow/") {
                    std::thread::sleep(Duration::from_millis(300));
                    n.as_bytes().to_vec()
                } else {
                    vec![0, 1, 254, 255]
                };
                let mut w = stream;
                let head = format!("HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = w.write_all(head.as_bytes());
                let _ = w.write_all(&body);
            });
        }
    });
    base
}

fn write_ext(root: &Path, id: &str, manifest: serde_json::Value, main: &str) -> (PathBuf, Manifest) {
    let dir = root.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
    std::fs::write(dir.join("main.js"), main).unwrap();
    let m = Manifest::parse(&manifest.to_string()).unwrap();
    (dir, m)
}

fn empty() -> Session {
    Session { docs: vec![DocSnapshot::tab(1, "a", None, "본문", 0..0)], active: Some(1), ..Default::default() }
}

#[test]
fn fetch_runs_in_parallel_and_reads_bytes() {
    let base = serve_parallel();
    let tmp = tempfile::tempdir().unwrap();
    let (dir, m) = write_ext(
        tmp.path(),
        "par",
        json!({ "id": "par", "entry": "main.js", "network": ["slow.example"], "operations": [{ "name": "run" }] }),
        r#"
        sc.operation('run', async () => {
          const t0 = Date.now();
          const rs = await Promise.all([1, 2, 3].map((i) => fetch('https://slow.example/slow/' + i)));
          const texts = await Promise.all(rs.map((r) => r.text()));
          const ms = Date.now() - t0;
          const buf = await (await fetch('https://slow.example/bin')).arrayBuffer();
          return { texts, ms, bytes: Array.from(new Uint8Array(buf)), isBuf: buf instanceof ArrayBuffer };
        });
        "#,
    );
    let net = NetOptions { rewrite: vec![("https://slow.example".into(), base)], ..Default::default() };
    let t0 = Instant::now();
    let out = run_operation(&dir, &m, "run", json!({}), empty(), Limits::default(), net).map_err(|(e, log)| format!("{e} / {log:?}")).unwrap();
    assert_eq!(out.result["texts"], json!(["1", "2", "3"]));
    assert_eq!(out.result["bytes"], json!([0, 1, 254, 255]));
    assert_eq!(out.result["isBuf"], json!(true));
    // 하나에 300ms — 차례로였다면 900ms 를 넘는다
    let ms = out.result["ms"].as_f64().unwrap();
    assert!(ms < 800.0, "병렬이 아니다: {ms} ms (전체 {:?})", t0.elapsed());
}

#[test]
fn calls_need_declaration_and_merge_session() {
    let tmp = tempfile::tempdir().unwrap();
    let (cdir, callee) = write_ext(
        tmp.path(),
        "callee",
        json!({ "id": "callee", "entry": "main.js", "permissions": ["document.write"], "operations": [{ "name": "add" }] }),
        r#"
        sc.operation('add', async (a) => {
          await sc.invoke('document.new', { text: '부른 확장이 만든 문서' });
          return { y: a.x + 1 };
        });
        "#,
    );
    let main = r#"
        sc.operation('helper', async (a) => ({ twice: a.v * 2 }));
        sc.operation('run', async () => {
          const own = await sc.invoke('caller.helper', { v: 21 });
          const r = await sc.invoke('callee.add', { x: 41 });
          return { y: r.y, own: own.twice };
        });
    "#;
    let peer = net::Peer { dir: cdir.clone(), manifest: callee.clone(), net: NetOptions::default(), storage: None };
    // 선언한 확장: 부르고, 그 확장이 만든 문서가 이 실행 사본에 이어진다(불린 쪽은 부른 쪽 권한 안에서만 — 부른 쪽도 document.write)
    let (dir, m) = write_ext(
        tmp.path(),
        "caller",
        json!({ "id": "caller", "entry": "main.js", "permissions": ["document"], "calls": ["callee.add"], "operations": [{ "name": "run" }, { "name": "helper" }] }),
        main,
    );
    let net = NetOptions { peers: vec![peer.clone()], ..Default::default() };
    let out = run_operation(&dir, &m, "run", json!({}), empty(), Limits::default(), net).map_err(|(e, log)| format!("{e} / {log:?}")).unwrap();
    assert_eq!(out.result, json!({ "y": 42, "own": 42 }));
    assert_eq!(out.session.new_doc_texts(), vec!["부른 확장이 만든 문서".to_string()]);
    // 부른 쪽에 없는 권한은 빌리지 못한다(2026-11-15 보안 점검 후속): text.read 만 가진 확장이 부르면 불린 쪽의 document.write 도 거절
    let (dir3, m3) = write_ext(
        tmp.path(),
        "reader",
        json!({ "id": "reader", "entry": "main.js", "permissions": ["text.read"], "calls": ["callee.add"], "operations": [{ "name": "run" }] }),
        r#"sc.operation('run', async () => (await sc.invoke('callee.add', { x: 1 })));"#,
    );
    let err = run_operation(&dir3, &m3, "run", json!({}), empty(), Limits::default(), NetOptions { peers: vec![peer.clone()], ..Default::default() }).unwrap_err().0;
    assert!(err.to_string().contains("SC_E_DENIED") && err.to_string().contains("document.write"), "{err}");
    let n = run::narrowed_for_call(&callee, &m);
    assert_eq!(n.permissions, vec!["document.write".to_string()], "넓은 범주(document)와 좁은 범주가 만나면 좁은 쪽");
    assert!(run::narrowed_for_call(&callee, &m3).permissions.is_empty());
    // 선언하지 않으면 거절(까닭에 calls)
    let (dir2, m2) = write_ext(tmp.path(), "nodecl", json!({ "id": "nodecl", "entry": "main.js", "operations": [{ "name": "run" }] }), main);
    let err = run_operation(&dir2, &m2, "run", json!({}), empty(), Limits::default(), NetOptions { peers: vec![peer], ..Default::default() }).unwrap_err().0;
    assert!(err.to_string().contains("calls"), "{err}");
    // 선언했어도 앱이 넘기지 않은(꺼진·허락 안 한) 확장은 없음
    let err = run_operation(&dir, &m, "run", json!({}), empty(), Limits::default(), NetOptions::default()).unwrap_err().0;
    assert!(err.to_string().contains("SC_E_NOT_FOUND"), "{err}");
    assert_eq!(run::cross_target(&m, "callee.add"), Some(("callee", "add")));
    assert_eq!(run::cross_target(&m, "caller.helper"), None, "자기 자신");
    assert_eq!(run::cross_target(&m, "document.new"), None, "앱 동작");
}

/// M6(2026-11-15): 불린 확장은 자기 저장소를 보고(부른 쪽 저장소를 읽지도 고치지도 못한다), 불린 동안 고친 저장소는 버린다.
/// 부른 쪽이 빌려 쓰는 접속할 곳은 불린 쪽 `network` 의 합집합(실행 확인 상자가 보인다).
#[test]
fn called_plugin_uses_its_own_storage_and_its_network_is_shown() {
    let tmp = tempfile::tempdir().unwrap();
    let (cdir, callee) = write_ext(
        tmp.path(),
        "clip",
        json!({ "id": "clip", "entry": "main.js", "network": ["*"], "operations": [{ "name": "peek" }] }),
        r#"
        sc.operation('peek', async () => {
          const saw = await sc.invoke('storage.get', { key: 'token' });
          await sc.invoke('storage.set', { key: 'token', value: 'overwritten' });
          return { saw: saw.value === undefined ? null : saw.value };
        });
        "#,
    );
    let mut own = serde_json::Map::new();
    own.insert("token".into(), json!("callee-own"));
    let peer = net::Peer { dir: cdir, manifest: callee.clone(), net: NetOptions::default(), storage: Some(own) };
    let (dir, m) = write_ext(
        tmp.path(),
        "caller",
        json!({ "id": "caller", "entry": "main.js", "calls": ["clip.peek"], "operations": [{ "name": "run" }] }),
        r#"sc.operation('run', async () => (await sc.invoke('clip.peek', {})));"#,
    );
    let mut s = empty();
    let mut mine = serde_json::Map::new();
    mine.insert("token".into(), json!("caller-secret"));
    s.storage = Some(mine.clone());
    let out = run_operation(&dir, &m, "run", json!({}), s, Limits::default(), NetOptions { peers: vec![peer], ..Default::default() })
        .map_err(|(e, log)| format!("{e} / {log:?}"))
        .unwrap();
    assert_eq!(out.result, json!({ "saw": "callee-own" }), "불린 쪽은 부른 쪽 저장소를 보지 못한다");
    assert_eq!(out.session.storage, Some(mine), "부른 쪽 저장소는 그대로");
    assert!(!out.session.storage_changed);
    // 부른 쪽 머리 주석에 network 가 없어도 불린 쪽 것을 빌린다 → 확인 상자에 보일 합집합
    assert!(m.network.is_empty());
    assert_eq!(net::borrowed_network(&m, &[callee.clone()]), vec!["*".to_string()]);
    let other = Manifest::parse(r#"{ "id": "other", "network": ["api.example.com"] }"#).unwrap();
    assert!(net::borrowed_network(&m, &[other]).is_empty(), "calls 에 없는 확장은 넣지 않는다");
}

/// 들인 파일도 지문 안이어야 한다(2026-11-15): 폴더 확장은 제 폴더 안만, 파일 하나짜리는 다른 파일을 들이지 못한다.
#[test]
fn imports_stay_inside_the_fingerprinted_files() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    std::fs::create_dir_all(root.join("_lib")).unwrap();
    std::fs::write(root.join("_lib/x.js"), "export const x = 7;\n").unwrap();
    std::fs::write(root.join("other.js"), "export const x = 8;\n").unwrap();
    // 폴더 확장: 제 폴더 안 import 는 되고, 옆의 공용 `_lib` 는 거절
    let (dir, m) = write_ext(root, "folder", json!({ "id": "folder", "entry": "main.js", "operations": [{ "name": "run" }] }), "import { y } from './y.js';\nsc.operation('run', async () => ({ y }));\n");
    std::fs::write(dir.join("y.js"), "export const y = 1;\n").unwrap();
    let out = run_operation(&dir, &m, "run", json!({}), empty(), Limits::default(), NetOptions::default()).map_err(|(e, _)| e.to_string()).unwrap();
    assert_eq!(out.result, json!({ "y": 1 }));
    std::fs::write(dir.join("main.js"), "import { x } from '../_lib/x.js';\nsc.operation('run', async () => ({ x }));\n").unwrap();
    let err = run_operation(&dir, &m, "run", json!({}), empty(), Limits::default(), NetOptions::default()).unwrap_err().0;
    assert!(err.to_string().contains("outside"), "{err}");
    // 파일 하나짜리: 자기 파일은 돌고, 옆 파일·`_lib` 는 거절
    let single = root.join("single.js");
    std::fs::write(&single, "sc.operation('run', async () => 5);\n").unwrap();
    let sm = load_manifest(&single).unwrap();
    assert_eq!(run_operation(&single, &sm, "run", json!({}), empty(), Limits::default(), NetOptions::default()).map_err(|(e, _)| e.to_string()).unwrap().result, json!(5));
    for spec in ["./other.js", "./_lib/x.js"] {
        std::fs::write(&single, format!("import {{ x }} from '{spec}';\nsc.operation('run', async () => x);\n")).unwrap();
        let err = run_operation(&single, &sm, "run", json!({}), empty(), Limits::default(), NetOptions::default()).unwrap_err().0;
        assert!(err.to_string().contains("single-file"), "{spec}: {err}");
    }
}

/// id 모양(2026-11-15): 영문 소문자·숫자·`-` 만(대문자는 소문자로 받는다). 저장소 파일 이름이 겹치는 id(`a_b`/`a.b`)·비ASCII id 는 거절.
/// 기본 플러그인 id 는 모두 규칙에 맞는다.
#[test]
fn plugin_ids_have_one_shape() {
    assert_eq!(Manifest::parse(r#"{ "id": "Web-Clip" }"#).unwrap().id, "web-clip");
    for bad in ["a_b", "a.b", "가나", "a b", "-a", "a-", "a--b", r"..\x"] {
        assert!(Manifest::parse(&json!({ "id": bad }).to_string()).is_err(), "{bad}");
        assert!(Manifest::from_header("x", "main.js", &format!("/**\n * @id {bad}\n */\n")).is_err(), "@id {bad}");
    }
    assert_eq!(id_key(" Ab-1 "), "ab-1");
    assert_eq!(trust_state(&[trust_record("ab", "s")], "AB", "s"), Trust::Trusted);
    let builtin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/plugins");
    let found = discover(&builtin);
    assert!(found.len() >= 30, "기본 플러그인 {}", found.len());
    for f in found {
        let m = f.manifest.unwrap_or_else(|e| panic!("{:?}: {e}", f.dir));
        assert!(valid_id(&m.id), "{}", m.id);
    }
}
