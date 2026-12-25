use std::path::Path;

use lumi_script::Limits;
use serde_json::json;

use super::*;

fn snap(id: i64, text: &str) -> DocSnapshot {
    DocSnapshot::tab(id, format!("문서{id}"), None, text, 0..0)
}

fn session(text: &str) -> Session {
    Session { docs: vec![snap(1, text)], active: Some(1), ..Default::default() }
}

fn write(dir: &Path, name: &str, text: &str) {
    let p = dir.join(name);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

const GLOSSARY_MANIFEST: &str = r#"{ "id": "g", "name": "용어", "kind": "js", "entry": "main.js", "permissions": ["text.read", "text.write"],
  "operations": [{ "name": "run", "input": { "type": "object", "properties": { "dry_run": { "type": "boolean", "default": false } } } }] }"#;

/// 원본 glossary 와 같은 꼴(ast text 마디 + sc.util.range + text.replace 묶음).
const GLOSSARY_MAIN: &str = r#"
import TERMS from './terms.js';
sc.operation('run', async ({ doc, dry_run }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const { nodes } = await sc.invoke('lumimd.ast.get', { doc, types: ['text'] });
  const plan = [];
  for (const n of nodes) {
    const s = text.slice(n.position.start.offset, n.position.end.offset);
    for (const [from, to] of TERMS) {
      let at = s.indexOf(from);
      while (at >= 0) { plan.push({ start: n.position.start.offset + at, end: n.position.start.offset + at + from.length, to }); at = s.indexOf(from, at + from.length); }
    }
  }
  if (dry_run || plan.length === 0) return { changed: 0, planned: plan.length };
  await sc.invoke('text.replace', { doc, edits: plan.map(p => ({ range: sc.util.range(text, p.start, p.end), text: p.to })) });
  console.log('바꾼 곳', plan.length);
  return { changed: plan.length };
});
sc.command({ name: 'run', caption: '용어 통일', menu: 'tools', operation: 'run' });
"#;

fn glossary(root: &Path) -> std::path::PathBuf {
    let dir = root.join("glossary");
    write(&dir, "manifest.json", GLOSSARY_MANIFEST);
    write(&dir, "terms.js", "export default [['컨텐츠', '콘텐츠'], ['메세지', '메시지']];\n");
    write(&dir, "main.js", GLOSSARY_MAIN);
    dir
}

#[test]
fn manifest_parse_and_permissions() {
    let m = Manifest::parse(GLOSSARY_MANIFEST).unwrap();
    assert!(m.allows("text.read") && m.allows("text.write") && !m.allows("document.write") && m.allows(""));
    let legacy = Manifest::parse(r#"{"id":"x","permissions":["document"]}"#).unwrap();
    assert!(legacy.allows("document.read") && legacy.allows("document.write") && !legacy.allows("text.read"));
    assert_eq!(legacy.entry, "main.js");
    assert!(Manifest::parse(r#"{"id":""}"#).is_err());
    assert!(Manifest::parse(r#"{"id":"x","entry":"../evil.js"}"#).is_err());
    assert!(Manifest::parse(r#"{"id":"x","kind":"dll"}"#).is_err());
    assert_eq!(op_category("text.replace"), Some("text.write"));
    assert_eq!(op_category("document.save"), Some("document.write"));
    assert_eq!(op_category("lumimd.markdown.import"), Some(""));
    assert_eq!(op_category("nope"), None);
    assert!(OPS.iter().all(|o| op_category(o).is_some()));
}

#[test]
fn trust_follows_fingerprint() {
    let root = tempfile::tempdir().unwrap();
    let dir = glossary(root.path());
    let sha = fingerprint(&dir).unwrap();
    assert_eq!(sha.len(), 64);
    let mut recs = Vec::new();
    assert_eq!(trust_state(&recs, "G", &sha), Trust::New);
    trust(&mut recs, "G", &sha);
    assert_eq!(trust_state(&recs, "g", &sha), Trust::Trusted);
    write(&dir, "terms.js", "export default [];\n");
    let sha2 = fingerprint(&dir).unwrap();
    assert_ne!(sha, sha2);
    assert_eq!(trust_state(&recs, "g", &sha2), Trust::Changed);
    trust(&mut recs, "g", &sha2);
    assert_eq!(recs.len(), 1, "같은 id 의 옛 기록은 지운다");
}

#[test]
fn discover_skips_lib_and_reports_broken() {
    let root = tempfile::tempdir().unwrap();
    glossary(root.path());
    write(&root.path().join("_lib"), "md.js", "export const x = 1;");
    write(&root.path().join("broken"), "manifest.json", "{ nope");
    let found = discover(root.path());
    assert_eq!(found.len(), 2);
    assert!(found.iter().any(|f| f.manifest.is_err()));
    assert!(found.iter().any(|f| f.manifest.as_ref().is_ok_and(|m| m.id == "g")));
}

#[test]
fn glossary_like_script_replaces_prose_only() {
    let root = tempfile::tempdir().unwrap();
    let dir = glossary(root.path());
    let m = Manifest::parse(GLOSSARY_MANIFEST).unwrap();
    let text = "# 컨텐츠 안내 😀\n\n메세지는 `컨텐츠` 안 바꿈.\n\n```\n컨텐츠\n```\n";
    let out = run_operation(&dir, &m, "run", json!({}), session(text), Limits::default(), NetOptions::default()).map_err(|(e, _)| e.to_string()).unwrap();
    assert_eq!(out.result, json!({ "changed": 2 }));
    assert_eq!(out.session.docs[0].text, "# 콘텐츠 안내 😀\n\n메시지는 `컨텐츠` 안 바꿈.\n\n```\n컨텐츠\n```\n");
    assert!(out.log.iter().any(|(_, l)| l.contains("바꾼 곳")));
    // dry_run: 문서 그대로
    let out = run_operation(&dir, &m, "run", json!({ "dry_run": true }), session(text), Limits::default(), NetOptions::default()).unwrap();
    assert_eq!(out.session.docs[0].text, text);
    assert_eq!(out.result["planned"], json!(2));
}

#[test]
fn permission_denied_and_unsupported_stop_the_run() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("w");
    write(&dir, "manifest.json", r#"{"id":"w","permissions":["text.read"]}"#);
    write(&dir, "main.js", "sc.operation('run', async () => { await sc.invoke('text.insert', { text: 'x' }); });\n");
    let m = Manifest::parse(r#"{"id":"w","permissions":["text.read"]}"#).unwrap();
    let err = run_operation(&dir, &m, "run", json!({}), session("a"), Limits::default(), NetOptions::default()).unwrap_err().0;
    assert!(err.to_string().contains("SC_E_DENIED"), "{err}");
    write(&dir, "main.js", "sc.operation('run', async () => { await fetch('https://x.example/'); });\n");
    let err = run_operation(&dir, &m, "run", json!({}), session("a"), Limits::default(), NetOptions::default()).unwrap_err().0;
    assert!(err.to_string().contains("no network access"), "{err}");
    write(&dir, "main.js", "sc.operation('run', async () => { await sc.invoke('nope'); });\n");
    let err = run_operation(&dir, &m, "run", json!({}), session("a"), Limits::default(), NetOptions::default()).unwrap_err().0;
    assert!(err.to_string().contains("SC_E_UNSUPPORTED"), "{err}");
    // 「<다른 확장>.<동작>」은 calls 선언이 없으면 거절(원본 H4: 등록되지 않은 이름도 같은 규칙)
    write(&dir, "main.js", "sc.operation('run', async () => { await sc.invoke('nope.op'); });\n");
    let err = run_operation(&dir, &m, "run", json!({}), session("a"), Limits::default(), NetOptions::default()).unwrap_err().0;
    assert!(err.to_string().contains("SC_E_DENIED") && err.to_string().contains("calls"), "{err}");
    // 폴더 밖 import 거절
    write(&dir, "main.js", "import x from '../../outside.js';\nsc.operation('run', () => 1);\n");
    let err = run_operation(&dir, &m, "run", json!({}), session("a"), Limits::default(), NetOptions::default()).unwrap_err().0;
    assert!(err.to_string().contains("outside"), "{err}");
}

#[test]
fn insert_selection_new_document_and_outline() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("t");
    let man = r#"{"id":"t","permissions":["text","document"]}"#;
    write(&dir, "manifest.json", man);
    write(
        &dir,
        "main.js",
        r#"sc.operation('run', async () => {
  const sel = await sc.invoke('text.selection');
  await sc.invoke('text.insert', { text: '[' + sel.text + ']' });
  const { headings } = await sc.invoke('lumimd.outline.get');
  const { documents } = await sc.invoke('document.list');
  const { doc } = await sc.invoke('document.new', { text: headings.map(h => h.level + ':' + h.title).join('\n') });
  return { doc, count: documents.length, start: sel.start };
});"#,
    );
    let m = Manifest::parse(man).unwrap();
    let mut s = session("# 가\n## 나\n본문");
    s.docs[0].selection = "# 가\n## 나\n".len().."# 가\n## 나\n본문".len();
    let out = run_operation(&dir, &m, "run", json!({}), s, Limits::default(), NetOptions::default()).unwrap();
    assert_eq!(out.session.docs[0].text, "# 가\n## 나\n[본문]");
    assert_eq!(out.session.new_doc_texts(), vec!["1:가\n2:나".to_string()]);
    assert_eq!(out.result, json!({ "doc": 2, "count": 1, "start": 9 }));
}

/// 원본 LumiMD 예제(glossary)가 그대로 도는지(원본 폴더가 이 PC 에 있을 때만).
#[test]
fn original_glossary_plugin_runs_if_present() {
    let src = Path::new(r"E:\Works\PROJECTS\LumiMarkdownEditor\plugins\glossary");
    if !src.join("manifest.json").is_file() {
        eprintln!("SKIP: 원본 plugins 폴더 없음");
        return;
    }
    let found = discover(src.parent().unwrap());
    let g = found.iter().find(|f| f.dir.ends_with("glossary")).unwrap();
    let m = g.manifest.clone().unwrap();
    let text = "어플리케이션과 컨텐츠, `컨텐츠` 그대로.\n";
    let out = run_operation(&g.dir, &m, "run", json!({}), session(text), Limits::default(), NetOptions::default()).map_err(|(e, _)| e.to_string()).unwrap();
    assert_eq!(out.session.docs[0].text, "애플리케이션과 콘텐츠, `컨텐츠` 그대로.\n");
    assert_eq!(out.result["changed"], json!(2));
}

#[test]
fn mcp_callable_follows_original_rule() {
    let m = Manifest::parse(r#"{"id":"a","network":["x.example.com"],"operations":[{"name":"r","mcp":true},{"name":"s"}]}"#).unwrap();
    assert!(m.mcp_callable("r") && !m.mcp_callable("s") && !m.mcp_callable("none"));
    let local = Manifest::parse(r#"{"id":"b","operations":[{"name":"r"}]}"#).unwrap();
    assert!(local.mcp_callable("r"));
}

/// 파일 하나짜리 확장: 플러그인 폴더에 `.js` 하나만 넣으면 나타난다. 머리 주석이 매니페스트, 없으면 기본값. 실행도 된다.
#[test]
fn single_file_plugin_is_discovered_and_runs() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "대문자로.js", "// @name 대문자로 바꾸기\n// @group 정리\n// @permissions text.read text.write\n\nsc.operation('run', async ({ doc }) => {\n  const { text } = await sc.invoke('text.get', { doc });\n  const lines = text.split('\\n');\n  const end = { line: lines.length, column: [...lines[lines.length - 1]].length + 1 };\n  await sc.invoke('text.replace', { doc, edits: [{ range: { start: { line: 1, column: 1 }, end }, text: text.toUpperCase() }] });\n});\n");
    write(root.path(), "plain.js", "sc.operation('run', async () => ({ ok: true }));\n");
    write(root.path(), "_shared.js", "export const x = 1;\n");
    write(&root.path().join("folder-one"), "manifest.json", r#"{ "id": "folder-one", "operations": [{ "name": "run" }] }"#);
    let found = discover(root.path());
    let names: Vec<String> = found.iter().map(|f| f.dir.file_name().unwrap().to_string_lossy().to_string()).collect();
    assert_eq!(names.len(), 3, "폴더 하나 + 파일 둘(`_` 로 시작하는 것은 뺀다): {names:?}");
    let up = found.iter().find(|f| f.dir.ends_with("대문자로.js")).unwrap();
    assert!(is_single(&up.dir));
    let m = up.manifest.clone().unwrap();
    assert_eq!((m.name.as_str(), m.group.as_str()), ("대문자로 바꾸기", "정리"));
    assert!(m.id.starts_with("plugin-") && m.allows("text.write"), "{m:?}");
    assert_eq!(m.operations.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(), ["run"]);
    // 머리 주석이 없는 파일: 파일 이름과 기본 권한
    let plain = found.iter().find(|f| f.dir.ends_with("plain.js")).unwrap().manifest.clone().unwrap();
    assert_eq!((plain.id.as_str(), plain.name.as_str()), ("plain", "plain"));
    assert!(plain.allows("text.read") && plain.allows("text.write") && !plain.allows("document.write"));
    // 지문은 그 파일만 본다(옆 파일이 바뀌어도 그대로)
    let before = fingerprint(&up.dir).unwrap();
    write(root.path(), "plain.js", "sc.operation('run', async () => ({ ok: false }));\n");
    assert_eq!(fingerprint(&up.dir).unwrap(), before);
    // 실행
    let out = run_operation(&up.dir, &m, "run", json!({}), session("가나 abc\n"), Limits::default(), NetOptions::default()).unwrap_or_else(|(e, log)| panic!("{e:?} {log:?}"));
    assert_eq!(out.session.docs[0].text, "가나 ABC\n");
    // 새로 만들기: 한글 이름 그대로, 겹치면 번호
    let a = scaffold_file(root.path(), "내 도구").unwrap();
    let b = scaffold_file(root.path(), "내 도구").unwrap();
    assert!(a.ends_with("내 도구.js") && b.ends_with("내 도구-2.js"), "{} {}", a.display(), b.display());
    let made = load_manifest(&a).unwrap();
    assert_eq!(made.name, "내 도구");
    assert!(!made.description.is_empty() && made.allows("text.write"), "본보기의 문서 주석: {made:?}");
    // 문서 주석 블록: 여러 줄 설명(마크다운), 꼬리표 앞의 글도 설명, 버전·만든 이·접속할 곳·미리 보기 끄기
    let m = Manifest::from_script(
        Path::new("x/표 정리.js"),
        "/**\n * 표를 **정리**합니다.\n *\n * - 열 너비 맞춤\n * @name 표 정리\n * @group 정리\n * @version 1.2.0\n * @author 나\n * @permissions text.read, text.write document.write\n * @network api.example.com\n * @preview off\n */\nsc.operation('run', async () => {});\n// @name 무시\n",
    )
    .unwrap();
    assert_eq!(m.description, "표를 **정리**합니다.\n\n- 열 너비 맞춤");
    assert_eq!((m.name.as_str(), m.group.as_str(), m.version.as_str(), m.author.as_str()), ("표 정리", "정리", "1.2.0", "나"));
    assert!(m.allows("document.write") && m.network == vec!["api.example.com".to_string()] && !m.preview);
    let m = Manifest::from_script(Path::new("a.js"), "/**\n * @description 한 줄\n * 이어서\n * @name 가\n * 여기는 버린다\n */\n").unwrap();
    assert_eq!((m.description.as_str(), m.name.as_str()), ("한 줄\n이어서", "가"));
}

/// 폴더 확장도 정보는 `main.js` 머리의 문서 주석에 있다: 입력 칸(`@param`)·비밀값·접속할 곳·에이전트 설명까지. 복사하면 이름만 바뀐다.
#[test]
fn folder_plugin_reads_its_manifest_from_the_main_js_header() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("agenda");
    write(
        &dir,
        "main.js",
        "/**\n * @name 회의 안건\n * @version 1.2.0\n * @group 가져오기\n * @permissions document.write\n * @network api.example.com\n * @secret token 접속 토큰(읽기)\n * @title 안건 만들기\n * @mcp on\n * @preview off\n * @param {string:/^[\\w.-]+/[\\w.-]+$/} repo 저장소 — owner/name\n * @param {enum:open|closed|all} [state=open] 상태\n * @param {integer:1..30} [days=7] 기간\n * @param {string[]} [feeds=a, b] 피드\n * @param {boolean} [dry=false]\n * @param {uri} [link]\n * @agent Collects issues.\n * @description\n * 이슈를 모읍니다.\n */\nsc.operation('run', async () => ({}));\n",
    );
    write(&dir, "lib/x.js", "export const x = 1;\n");
    assert!(is_plugin_dir(&dir) && !is_single(&dir));
    let found = discover(root.path());
    assert_eq!(found.len(), 1);
    let m = found[0].manifest.clone().unwrap();
    assert_eq!((m.id.as_str(), m.name.as_str(), m.version.as_str(), m.group.as_str(), m.entry.as_str()), ("agenda", "회의 안건", "1.2.0", "가져오기", "main.js"));
    assert_eq!(m.description, "이슈를 모읍니다.");
    assert!(m.allows("document.write") && !m.allows("text.read") && !m.preview);
    assert_eq!(m.network, vec!["api.example.com".to_string()]);
    assert_eq!(m.secrets, vec![SecretSpec { name: "token".into(), title: "접속 토큰(읽기)".into() }]);
    let op = &m.operations[0];
    assert_eq!((op.name.as_str(), op.title.as_str(), op.description.as_str(), op.mcp), ("run", "안건 만들기", "Collects issues.", true));
    let p = &op.input["properties"];
    assert_eq!(op.input["required"], json!(["repo"]));
    assert_eq!(p["repo"], json!({ "type": "string", "pattern": "^[\\w.-]+/[\\w.-]+$", "title": "저장소", "description": "owner/name" }));
    assert_eq!(p["state"], json!({ "type": "string", "enum": ["open", "closed", "all"], "default": "open", "title": "상태" }));
    assert_eq!(p["days"], json!({ "type": "integer", "minimum": 1, "maximum": 30, "default": 7, "title": "기간" }));
    assert_eq!(p["feeds"], json!({ "type": "array", "items": { "type": "string" }, "default": ["a", "b"], "title": "피드" }));
    assert_eq!(p["dry"], json!({ "type": "boolean", "default": false }));
    assert_eq!(p["link"], json!({ "type": "string", "format": "uri" }));
    // 입력 창은 필수 칸이 있어 뜬다
    assert!(form::needs_form(&m, "run"));
    // 읽을 수 없는 @param 은 오류(조용히 빠지지 않는다)
    assert!(Manifest::from_header("x", "main.js", "/**\n * @param {integer} [n=많이] 수\n */\n").is_err());
    // 복사: 폴더 이름이 새 id, 머리 주석의 이름만 바뀐다
    let mine = tempfile::tempdir().unwrap();
    let copy = author::copy_script(&dir, mine.path(), &["agenda".to_string()], " (사본)").unwrap();
    let c = load_manifest(&copy).unwrap();
    assert_eq!((c.id.as_str(), c.name.as_str()), ("agenda-2", "회의 안건 (사본)"));
    assert_eq!(c.operations[0].input, m.operations[0].input, "나머지는 그대로");
    assert!(copy.join("lib/x.js").is_file());
    // 이름 줄이 없던 머리 주석·머리 주석이 없는 글
    assert_eq!(set_header_name("/**\n * @group 가\n */\nx\n", "새"), "/**\n * @name 새\n * @group 가\n */\nx\n");
    assert_eq!(set_header_name("x();\n", "새"), "/**\n * @name 새\n * @group\n */\n\nx();\n");
    // 다른 꼬리표(그룹): 바꾸기·넣기·비우기
    assert_eq!(set_header_tag("/**\n * @name 가\n * @group 옛\n */\n", "group", "새 그룹"), "/**\n * @name 가\n * @group 새 그룹\n */\n");
    assert_eq!(set_header_tag("/**\n * @name 가\n */\n", "group", "정리"), "/**\n * @name 가\n * @group 정리\n */\n");
    assert_eq!(set_header_tag("/**\n * @group 옛\n */\n", "group", ""), "/**\n * @group\n */\n");
    assert_eq!(Manifest::from_header("x", "main.js", &set_header_tag("/**\n * @group 옛\n */\n", "group", "")).unwrap().group, "");
    assert_eq!(header_file(&dir), Some(dir.join("main.js")));
    // `//` 줄 머리는 블록 주석으로 바뀐다(정보는 그대로, 본문의 같은 꼬리표는 건드리지 않는다)
    assert_eq!(set_header_name("// @name 옛\n// @group 가\nx();\n// @name 본문\n", "새"), "/**\n * @name 새\n * @group 가\n */\nx();\n// @name 본문\n");
}

/// `sc.findings.add`(2026-11-14): 항목 하나·배열·빈 배열이 사본에 적히고, 에이전트 회신에는 `findings` 로 붙는다. `changed` 는 고친 곳 수.
#[test]
fn findings_from_js_and_reply_shape() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("check.js");
    std::fs::write(
        &file,
        "/**\n * @name 점검\n * @permissions text.read\n */\nsc.operation('run', async ({ none }) => {\n  if (none) { await sc.findings.add([]); return { checked: 1 }; }\n  await sc.findings.add({ message: '하나', line: 2 });\n  const r = await sc.findings.add([{ message: '둘', line: 3, col: 4, severity: 'error' }, { message: '셋', severity: 'info' }]);\n  return { checked: 3, total: r.total, changed: 0 };\n});\n",
    )
    .unwrap();
    let m = load_manifest(&file).unwrap();
    let out = run_operation(&file, &m, "run", json!({}), session("가\n나\n다\n"), Limits::default(), NetOptions::default()).unwrap();
    let s = &out.session;
    assert!(s.findings_reported);
    assert_eq!(s.findings.iter().map(|f| (f.message.as_str(), f.line, f.column, f.severity.as_str(), f.doc)).collect::<Vec<_>>(), vec![
        ("하나", Some(2), None, "warning", Some(1)),
        ("둘", Some(3), Some(4), "error", Some(1)),
        ("셋", None, None, "info", Some(1)),
    ]);
    assert_eq!(out.result["total"], json!(3));
    assert_eq!(out.changed_spots(), None, "changed 0 은 고친 곳이 아니다");
    let reply = out.reply();
    assert_eq!((reply["checked"].clone(), reply["findings"].as_array().unwrap().len(), reply["findings_total"].clone()), (json!(3), 3, json!(3)));
    assert_eq!(reply["findings"][1]["col"], json!(4));
    // 빈 배열 = 점검함(문제 없음)
    let out = run_operation(&file, &m, "run", json!({ "none": true }), session("가\n"), Limits::default(), NetOptions::default()).unwrap();
    assert!(out.session.findings_reported && out.session.findings.is_empty());
    // 발견 사항이 없는 실행의 회신은 돌려준 값 그대로
    let plain = RunOutcome { session: Session::default(), result: json!({ "changed": 5 }), log: Vec::new() };
    assert_eq!((plain.reply(), plain.changed_spots()), (json!({ "changed": 5 }), Some(5)));
}

/// 언어별 머리 주석(2026-11-14): `@name:en`·`@title:en`·`@param:en`·`@description:en` 은 영어 화면에서만 보이고, 바탕 글은 그대로다.
/// 머리 주석을 양식으로 다시 써도(이름 바꾸기·복사) 영어 설명 덩어리가 남는다.
#[test]
fn localized_header_tags_follow_the_ui_language() {
    let src = "/**\n * @name 표 합계\n * @name:en Table Total\n * @title 합계 넣기\n * @title:en Add Total\n * @param {integer} [digits=2] 자릿수 — 소수 자리\n * @param:en digits Digits — Decimal places\n * @description\n * 합계를 넣습니다.\n *\n * **사용법** — 표 안에서.\n * @description:en\n * Adds a total.\n *\n * **Usage** — Inside a table.\n */\nsc.operation('run', async () => 1);\n";
    let m = Manifest::from_script(Path::new("table-total.js"), src).unwrap();
    assert_eq!(m.name, "표 합계");
    assert_eq!(m.description, "합계를 넣습니다.\n\n**사용법** — 표 안에서.");
    assert_eq!(m.name_in("en"), "Table Total");
    assert_eq!(m.description_in("en"), "Adds a total.\n\n**Usage** — Inside a table.");
    assert_eq!(m.name_in("ja"), "표 합계", "판이 없는 언어는 바탕 글");
    lumi_i18n::set_thread_locale(Some("ko"));
    let ko = (m.display_name().to_string(), m.op_title("run"), form::fields(&m, "run")[0].title.clone());
    lumi_i18n::set_thread_locale(Some("en"));
    let en = (m.display_name().to_string(), m.op_title("run"), form::fields(&m, "run")[0].title.clone(), m.shown_description().to_string());
    lumi_i18n::set_thread_locale(None);
    assert_eq!(ko, ("표 합계".to_string(), "합계 넣기".to_string(), "자릿수".to_string()));
    assert_eq!(en.0, "Table Total");
    assert_eq!((en.1.as_str(), en.2.as_str()), ("Add Total", "Digits"));
    assert!(en.3.starts_with("Adds a total."));
    // 다시 써도 언어별 꼬리표·설명이 남는다
    let renamed = set_header_name(src, "새 이름");
    let again = Manifest::from_script(Path::new("table-total.js"), &renamed).unwrap();
    assert_eq!((again.name.as_str(), again.name_in("en")), ("새 이름", "Table Total"));
    assert_eq!(again.description_in("en"), m.description_in("en"));
    assert_eq!(again.description, m.description, "영어 설명이 바탕 설명에 섞이지 않는다");
    assert_eq!(again.local_in("en").unwrap().params.get("digits").map(|p| p.0.as_str()), Some("Digits"));
}
