//! 템플릿·스니펫 앱 기능(`templates.rs`): 목록·새 문서·스니펫 끼우기·펼치기, 권한, 기본 토큰 보호, 사용자 정보 설정, 값 검사, 커서.

use std::path::Path;

use chrono::NaiveDate;
use lumi_script::Limits;
use md_studio_files::tokens::UserInfo;
use serde_json::{Value, json};

use crate::templates::{Library, Source};
use crate::*;

const MEETING: &str = "<!-- lumi:\n  summary: 회의 기록\n  saveAs: 회의록.md\n-->\n# {{회의 이름}}\n\n- 날짜: {{날짜}} ({{요일}})\n- 작성: {{작성자}}/{{소속}}/{{이메일}}\n- 고객: {{고객}}\n\n{{커서}}\n\n```hbs\n{{코드}}\n```\n";
const SIGN: &str = "<!-- lumi:\n  summary: 서명 한 줄\n-->\n— {{작성자}} <{{이메일}}> {{커서}}끝";
const TABLE: &str = "| 항목 | 값       |\n| ---- | -------- |\n| 고객 | {{고객}} |\n";

fn write(dir: &Path, rel: &str, text: &str) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn library(root: &Path, user: Option<UserInfo>) -> Library {
    write(&root.join("t"), "팀/회의록.md", MEETING);
    write(&root.join("s"), "서명.md", SIGN);
    write(&root.join("s"), "고객 표.md", TABLE);
    let mut lib = Library::new(
        Source { shipped: Some(root.join("t")), user: None, hidden: Vec::new() },
        Source { shipped: Some(root.join("s")), user: None, hidden: Vec::new() },
        user,
    );
    // 2026-11-03 은 화요일
    lib.now = Some(NaiveDate::from_ymd_opt(2026, 11, 3).unwrap().and_hms_opt(9, 5, 0).unwrap());
    lib
}

fn hong() -> UserInfo {
    UserInfo { name: "홍길동".into(), org: "루미".into(), email: "hong@example.com".into() }
}

fn session(root: &Path, user: Option<UserInfo>, text: &str, sel: std::ops::Range<usize>) -> Session {
    Session {
        docs: vec![DocSnapshot::tab(1, "문서", None, text, sel)],
        active: Some(1),
        library: Some(library(root, user)),
        locale: "ko".into(),
        ..Default::default()
    }
}

fn all() -> Manifest {
    Manifest::parse(r#"{ "id": "t", "permissions": ["app.read", "document.write", "text.write"] }"#).unwrap()
}

#[test]
fn ops_are_listed_with_their_permissions() {
    assert_eq!(op_category("template.list"), Some("app.read"));
    assert_eq!(op_category("template.expand"), Some("app.read"));
    assert_eq!(op_category("template.new"), Some("document.write"));
    assert_eq!(op_category("snippet.insert"), Some("text.write"));
    for op in ["template.list", "template.expand", "template.new", "snippet.insert"] {
        assert!(OPS.contains(&op), "{op}");
    }
    assert!(all().wants_templates());
    assert!(Manifest::parse(r#"{ "id": "t", "permissions": ["text.write"] }"#).unwrap().wants_templates());
    assert!(!Manifest::parse(r#"{ "id": "t", "permissions": ["text.read", "workspace.read"] }"#).unwrap().wants_templates());
}

#[test]
fn list_gives_kinds_tokens_and_filters() {
    let root = tempfile::tempdir().unwrap();
    let mut s = session(root.path(), None, "", 0..0);
    let r = s.invoke(&all(), "template.list", &json!({})).unwrap();
    let items = r["items"].as_array().unwrap();
    assert_eq!(items.len(), 3, "{r}");
    assert_eq!(items[0], json!({ "name": "회의록", "kind": "template", "category": "팀", "summary": "회의 기록", "user": false, "tokens": ["회의 이름", "고객"], "blocks": [] }));
    assert!(items[1..].iter().all(|i| i["kind"] == "snippet"));
    let r = s.invoke(&all(), "template.list", &json!({ "kind": "snippet", "query": "서명" })).unwrap();
    assert_eq!(r["items"].as_array().unwrap().len(), 1);
    assert_eq!(r["items"][0]["tokens"], json!([]));
    assert!(s.invoke(&all(), "template.list", &json!({ "kind": "clipart" })).unwrap_err().contains("unknown kind"));
    // 자료가 없으면(시험·앱이 싣지 않음) 빈 목록
    let mut empty = Session::default();
    assert_eq!(empty.invoke(&all(), "template.list", &json!({})).unwrap(), json!({ "items": [] }));
}

#[test]
fn new_fills_values_blanks_user_info_and_keeps_caret() {
    let root = tempfile::tempdir().unwrap();
    let mut s = session(root.path(), None, "", 0..0);
    let r = s.invoke(&all(), "template.new", &json!({ "name": "회의록", "values": { "회의 이름": "주간 회의", "고객": "ACME {{작성자}}", "없는": "x" } })).unwrap();
    let d = s.docs.iter().find(|d| d.origin == DocOrigin::New).unwrap();
    assert_eq!(r["doc"], json!(d.id));
    assert_eq!(r["title"], json!("회의록.md"));
    assert_eq!(r["tokens"], json!({ "filled": ["회의 이름", "고객"], "unfilled": [], "unknown": ["없는"] }));
    // 사용자 정보 공유가 꺼짐(None) → 빈 값, 넣은 값은 다시 훑지 않는다, 코드 블록 안은 그대로
    assert_eq!(d.text, "# 주간 회의\n\n- 날짜: 2026-11-03 (화)\n- 작성: //\n- 고객: ACME {{작성자}}\n\n\n\n```hbs\n{{코드}}\n```\n");
    let caret = d.text.find("\n\n\n\n```").unwrap() + 2;
    assert_eq!(d.caret_hint(), Some(caret));
    assert_eq!(d.selection, caret..caret);
    assert_eq!(r["caret"]["line"], json!(7));
    // title 을 주면 그것(확장자 붙임)
    let r = s.invoke(&all(), "template.new", &json!({ "name": "회의록", "title": "11월 회의" })).unwrap();
    assert_eq!(r["title"], json!("11월 회의.md"));
    assert_eq!(r["tokens"]["unfilled"], json!(["회의 이름", "고객"]));
    assert!(s.docs.last().unwrap().text.starts_with("# {{회의 이름}}\n"), "값이 없는 토큰은 그대로");
}

#[test]
fn user_info_follows_the_share_setting() {
    let root = tempfile::tempdir().unwrap();
    let mut s = session(root.path(), Some(hong()), "", 0..0);
    s.invoke(&all(), "template.new", &json!({ "name": "회의록" })).unwrap();
    assert!(s.docs.last().unwrap().text.contains("- 작성: 홍길동/루미/hong@example.com\n"));
    let r = s.invoke(&all(), "template.expand", &json!({ "text": "{{author}}|{{org}}|{{email}}" })).unwrap();
    assert_eq!(r["text"], json!("홍길동|루미|hong@example.com"));
    let mut off = session(root.path(), None, "", 0..0);
    let r = off.invoke(&all(), "template.expand", &json!({ "text": "{{author}}|{{org}}|{{email}}" })).unwrap();
    assert_eq!(r["text"], json!("||"), "꺼져 있으면 OS 계정 이름 폴백도 없다");
}

#[test]
fn builtin_tokens_cannot_be_overridden_and_values_are_checked() {
    let root = tempfile::tempdir().unwrap();
    let mut s = session(root.path(), None, "본문", 3..3);
    for (op, extra) in [("template.new", json!({ "name": "회의록" })), ("snippet.insert", json!({ "name": "서명" })), ("template.expand", json!({ "text": "{{작성자}}" }))] {
        for bad in [json!({ "작성자": "가짜" }), json!({ "Email": "x@y" }), json!({ "날짜": "어제" }), json!({ "커서": "x" })] {
            let mut a = extra.clone();
            a["values"] = bad.clone();
            let e = s.invoke(&all(), op, &a).unwrap_err();
            assert!(e.contains("built-in token") && e.starts_with(op), "{op} {bad}: {e}");
        }
        for bad in [json!({ "고객": { "a": "b" } }), json!(["고객"]), json!({ "a.b": "x" }), json!({ "품목": [{ "작성자": "x" }] })] {
            let mut a = extra.clone();
            a["values"] = bad.clone();
            assert!(s.invoke(&all(), op, &a).is_err(), "{op} {bad}");
        }
    }
    assert_eq!(s.docs.len(), 1, "거절하면 새 문서를 만들지 않는다");
    assert_eq!(s.docs[0].text, "본문");
    assert!(s.invoke(&all(), "template.new", &json!({ "name": "없는 템플릿" })).unwrap_err().contains("not found"));
    assert!(s.invoke(&all(), "template.new", &json!({})).unwrap_err().contains("'name' is required"));
    assert!(s.invoke(&all(), "snippet.insert", &json!({ "name": "회의록" })).unwrap_err().contains("not found"), "템플릿은 스니펫이 아니다");
}

#[test]
fn snippet_goes_to_the_cursor_and_caret_hint_expires_after_more_edits() {
    let root = tempfile::tempdir().unwrap();
    // "앞[고른 글]뒤" — 고른 글을 바꾼다(text.insert 와 같은 자리)
    let text = "앞XX뒤";
    let mut s = session(root.path(), Some(hong()), text, "앞".len().."앞XX".len());
    let r = s.invoke(&all(), "snippet.insert", &json!({})).unwrap_err();
    assert!(r.contains("'name' is required"), "{r}");
    let r = s.invoke(&all(), "snippet.insert", &json!({ "name": "서명" })).unwrap();
    let d = &s.docs[0];
    assert_eq!(d.text, "앞— 홍길동 <hong@example.com> 끝뒤");
    let caret = "앞— 홍길동 <hong@example.com> ".len();
    assert_eq!(d.caret_hint(), Some(caret));
    assert_eq!(r["range"]["start"], json!({ "line": 1, "column": 2 }));
    assert_eq!(r["caret"]["column"], json!(1 + "앞— 홍길동 <hong@example.com> ".chars().count()));
    // 그 뒤에 글을 또 고치면 힌트는 없다(앱은 늘 하던 대로 둔다)
    s.invoke(&all(), "text.insert", &json!({ "text": "!" })).unwrap();
    assert_eq!(s.docs[0].text, "앞— 홍길동 <hong@example.com> !끝뒤", "다음 text.insert 는 커서 자리에");
    assert_eq!(s.docs[0].caret_hint(), None);
}

#[test]
fn snippet_tables_are_realigned_like_the_menu() {
    let root = tempfile::tempdir().unwrap();
    let mut s = session(root.path(), None, "", 0..0);
    s.invoke(&all(), "snippet.insert", &json!({ "name": "고객 표", "values": { "고객": "아주 긴 고객 이름" } })).unwrap();
    let want = md_studio_insert::table::realign_keep_caret(TABLE.replace("{{고객}}", "아주 긴 고객 이름"), None).0;
    assert_eq!(s.docs[0].text, want);
    assert_ne!(want, TABLE.replace("{{고객}}", "아주 긴 고객 이름"), "맞추기가 실제로 칸을 넓혔다");
}

#[test]
fn expand_returns_text_only_with_caret_position() {
    let root = tempfile::tempdir().unwrap();
    let mut s = session(root.path(), None, "그대로", 0..0);
    let r = s.invoke(&all(), "template.expand", &json!({ "text": "{{year}}년 😀{{커서}} {{고객}} {{미정}}", "values": { "고객": "ACME" } })).unwrap();
    assert_eq!(r["text"], json!("2026년 😀 ACME {{미정}}"));
    // UTF-16 오프셋: "2026년 😀" = 4 + 1 + 1 + 2
    assert_eq!(r["caret"], json!({ "line": 1, "column": 8, "offset": 8 }));
    assert_eq!(r["tokens"], json!({ "filled": ["고객"], "unfilled": ["미정"], "unknown": [] }));
    let r = s.invoke(&all(), "template.expand", &json!({ "text": "| a | {{고객}} |\n|---|---|\n" , "values": { "고객": "긴 이름" } })).unwrap();
    assert_eq!(r["caret"], Value::Null);
    assert_eq!(r["text"], json!("| a | 긴 이름 |\n|---|---|\n"), "표 맞추기는 하지 않는다(받은 글의 토큰만)");
    assert_eq!(s.docs.len(), 1);
    assert_eq!(s.docs[0].text, "그대로");
    assert!(s.invoke(&all(), "template.expand", &json!({})).unwrap_err().contains("'text' is required"));
    let big = "x".repeat(crate::templates::MAX_EXPAND_BYTES + 1);
    assert!(s.invoke(&all(), "template.expand", &json!({ "text": big })).unwrap_err().starts_with("SC_E_LIMIT"));
}

/// (2026-11-20, docs/101) 반복·조건 블록: `template.list` 의 `blocks`, 목록 값으로 표 행 반복(채운 뒤 표 맞추기), `tokens.repeats`,
/// 항목 필드의 기본 토큰 이름 거절, 짝 안 맞는 태그는 줄 번호와 함께 거절.
#[test]
fn repeat_and_condition_blocks() {
    const QUOTE: &str = "# {{고객}}\n\n| 번호 | 품목 |\n|---|---|\n{{#each 품목}}\n| {{@번호}} | {{이름}} |\n{{/each}}\n{{#if 비고}}\n비고: {{비고}}\n{{/if}}\n";
    let root = tempfile::tempdir().unwrap();
    write(&root.path().join("s"), "견적 표.md", QUOTE);
    let mut s = session(root.path(), None, "", 0..0);
    let r = s.invoke(&all(), "template.list", &json!({ "kind": "snippet", "query": "견적" })).unwrap();
    assert_eq!(r["items"][0]["tokens"], json!(["고객", "비고"]), "조건 안 {{비고}} 는 평범한 토큰");
    assert_eq!(r["items"][0]["blocks"], json!([{ "name": "품목", "kind": "each", "fields": ["이름"] }, { "name": "비고", "kind": "if" }]));
    let r = s.invoke(&all(), "template.list", &json!({ "kind": "snippet", "query": "서명" })).unwrap();
    assert_eq!(r["items"][0]["blocks"], json!([]), "블록이 없으면 빈 목록");
    let r = s.invoke(&all(), "snippet.insert", &json!({ "name": "견적 표", "values": { "고객": "ACME", "품목": [{ "이름": "아주 긴 품목 이름" }, { "이름": "펜" }] } })).unwrap();
    let raw = "# ACME\n\n| 번호 | 품목 |\n|---|---|\n| 1 | 아주 긴 품목 이름 |\n| 2 | 펜 |\n";
    assert_eq!(s.docs[0].text, md_studio_insert::table::realign_keep_caret(raw.into(), None).0, "행을 반복하고 표를 맞춘다");
    assert_eq!(r["tokens"], json!({ "filled": ["고객", "품목"], "unfilled": ["비고"], "unknown": [], "repeats": { "품목": 2 } }));
    let r = s.invoke(&all(), "template.expand", &json!({ "text": "{{#each x}}{{this}};{{/each}}{{#if y}}Y{{else}}N{{/if}}", "values": { "x": ["a", 2, true] } })).unwrap();
    assert_eq!(r["text"], json!("a;2;true;N"));
    let e = s.invoke(&all(), "template.expand", &json!({ "text": "a\n{{#each x}}", "values": { "x": ["a"] } })).unwrap_err();
    assert!(e.starts_with("template.expand: line 2") && e.contains("{{/each}}"), "{e}");
    let e = s.invoke(&all(), "snippet.insert", &json!({ "name": "견적 표", "values": { "품목": [{ "Author": "x" }] } })).unwrap_err();
    assert!(e.contains("built-in token"), "{e}");
}

#[test]
fn each_op_needs_its_permission() {
    let root = tempfile::tempdir().unwrap();
    let mut s = session(root.path(), None, "", 0..0);
    let only = |p: &str| Manifest::parse(&json!({ "id": "t", "permissions": [p] }).to_string()).unwrap();
    for (op, args, need) in [
        ("template.list", json!({}), "app.read"),
        ("template.expand", json!({ "text": "x" }), "app.read"),
        ("template.new", json!({ "name": "회의록" }), "document.write"),
        ("snippet.insert", json!({ "name": "서명" }), "text.write"),
    ] {
        for other in ["text.read", "document.read", "app.commands", "workspace.write"] {
            let e = s.invoke(&only(other), op, &args).unwrap_err();
            assert!(e.starts_with("SC_E_DENIED") && e.contains(need), "{op} with {other}: {e}");
        }
        assert!(s.invoke(&only(need), op, &args).is_ok(), "{op} with {need}");
    }
}

#[test]
fn new_counts_toward_the_new_document_limit() {
    let root = tempfile::tempdir().unwrap();
    let mut s = session(root.path(), None, "", 0..0);
    for _ in 0..crate::host::MAX_NEW_DOCS {
        s.invoke(&all(), "template.new", &json!({ "name": "회의록" })).unwrap();
    }
    assert!(s.invoke(&all(), "template.new", &json!({ "name": "회의록" })).unwrap_err().starts_with("SC_E_LIMIT"));
    assert!(s.invoke(&all(), "document.new", &json!({ "text": "x" })).unwrap_err().starts_with("SC_E_LIMIT"));
}

/// 실제 JS 플러그인: 목록에서 고르고 → 새 문서 → 스니펫 → 펼치기. 권한 없는 기능은 예외로 잡힌다.
#[test]
fn js_plugin_uses_templates() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("plugin");
    write(&dir, "manifest.json", r#"{ "id": "tpl", "name": "템플릿", "kind": "js", "entry": "main.js", "permissions": ["app.read", "document.write", "text.write"], "operations": [{ "name": "run" }] }"#);
    write(
        &dir,
        "main.js",
        r#"
sc.operation('run', async () => {
  const { items } = await sc.invoke('template.list', { kind: 'template' });
  const meeting = items.find((t) => t.tokens.includes('회의 이름'));
  const made = await sc.invoke('template.new', { name: meeting.name, values: { '회의 이름': '킥오프', '고객': 'ACME' } });
  const sn = await sc.invoke('snippet.insert', { doc: 1, name: '서명' });
  const ex = await sc.invoke('template.expand', { text: '{{weekday}}/{{고객}}', values: { '고객': 'B' } });
  let denied = '';
  try { await sc.invoke('template.new', { name: meeting.name, values: { author: 'x' } }); } catch (e) { denied = String(e.message || e); }
  return { doc: made.doc, title: made.title, snippetDoc: sn.doc, expanded: ex.text, denied };
});
"#,
    );
    let m = load_manifest(&dir).unwrap();
    let out = run_operation(&dir, &m, "run", json!({}), session(root.path(), None, "본문:", 7..7), Limits::default(), NetOptions::default())
        .map_err(|(e, _)| e.to_string())
        .unwrap();
    assert_eq!(out.result["doc"], json!(2));
    assert_eq!(out.result["title"], json!("회의록.md"));
    assert_eq!(out.result["snippetDoc"], json!(1));
    assert_eq!(out.result["expanded"], json!("화/B"));
    assert!(out.result["denied"].as_str().unwrap().contains("built-in token"), "{}", out.result);
    assert_eq!(out.session.docs[0].text, "본문:—  <> 끝");
    let new = out.session.docs.iter().find(|d| d.origin == DocOrigin::New).unwrap();
    assert!(new.text.starts_with("# 킥오프\n") && new.text.contains("- 고객: ACME\n") && new.caret_hint().is_some(), "{}", new.text);

    // text.write 만 있는 플러그인은 목록·새 문서를 못 부른다
    write(&dir, "manifest.json", r#"{ "id": "tpl", "name": "템플릿", "kind": "js", "entry": "main.js", "permissions": ["text.write"], "operations": [{ "name": "run" }] }"#);
    let m = load_manifest(&dir).unwrap();
    let e = run_operation(&dir, &m, "run", json!({}), session(root.path(), None, "", 0..0), Limits::default(), NetOptions::default()).map(|_| ()).unwrap_err();
    assert!(e.0.to_string().contains("SC_E_DENIED"), "{}", e.0);
}

/// 설명서(43-plugin-dev, ko·en) 「템플릿과 스니펫」 절의 예제 코드(둘 다)가 배포 템플릿으로 실제로 돈다.
/// ① 회의록 템플릿으로 새 문서, ② 선택한 목록 줄을 `values` 의 목록으로 넘겨 배포 템플릿 「체크리스트」를 채운다.
#[test]
fn help_page_example_runs_with_shipped_templates() {
    let res = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources");
    // 예제 ②가 읽을 선택 영역: 글머리·번호·체크 표시가 섞인 목록과 빈 줄
    let picked = "- 여권\n* 충전기\n\n1. [x] 우산\n";
    for (lang, heading, page, want) in [
        ("ko", "## sc API: 템플릿과 스니펫", include_str!("../../../resources/help/ko/43-plugin-dev.md"), "# 준비물\n\n- [ ] 여권\n- [ ] 충전기\n- [ ] 우산\n"),
        ("en", "## sc API: Templates and Snippets", include_str!("../../../resources/help/en/43-plugin-dev.md"), "# Packing list\n\n- [ ] 여권\n- [ ] 충전기\n- [ ] 우산\n"),
    ] {
        let start = page.find(heading).unwrap_or_else(|| panic!("{lang}: 절이 없다"));
        let rest = &page[start + heading.len()..];
        let section = &rest[..rest.find("\n## ").unwrap_or(rest.len())];
        let codes: Vec<&str> = section.split("```js\n").skip(1).filter_map(|c| c.split("\n```").next()).collect();
        assert_eq!(codes.len(), 2, "{lang}: 예제 코드 수");
        for (i, code) in codes.iter().enumerate() {
            let root = tempfile::tempdir().unwrap();
            let file = root.path().join("example.js");
            std::fs::write(&file, code).unwrap();
            let m = load_manifest(&file).unwrap();
            let lib = Library::new(
                Source { shipped: md_studio_files::templates::lang_dir(&res.join("templates"), lang), user: None, hidden: Vec::new() },
                Source { shipped: md_studio_files::templates::lang_dir(&res.join("snippets"), lang), user: None, hidden: Vec::new() },
                None,
            );
            let s = Session {
                docs: vec![DocSnapshot::tab(1, "문서", None, picked, 0..picked.len())],
                active: Some(1),
                library: Some(lib),
                locale: lang.into(),
                ..Default::default()
            };
            let out = run_operation(&file, &m, "run", json!({}), s, Limits::default(), NetOptions::default()).map_err(|(e, log)| format!("{lang} #{i}: {e} / {log:?}")).unwrap();
            let new: Vec<_> = out.session.docs.iter().filter(|d| d.origin == DocOrigin::New).collect();
            assert_eq!(new.len(), 1, "{lang} #{i}");
            assert!(new[0].title.ends_with(".md"), "{lang} #{i}: {:?}", new[0].title);
            assert_eq!(out.session.docs[0].text, picked, "{lang} #{i}: 원래 문서는 그대로");
            if i == 0 {
                assert!(new[0].caret_hint().is_some(), "{lang}: 커서 자리");
                assert!(!new[0].text.contains("{{"), "{lang}: 기본 토큰이 모두 채워졌다\n{}", new[0].text);
                assert_eq!(out.result["unfilled"], json!([]), "{lang}");
            } else {
                assert_eq!(new[0].text, want, "{lang}: 선택한 세 줄이 체크 상자 세 줄이 된다");
                let block = if lang == "ko" { "항목" } else { "Items" };
                assert_eq!(out.result["repeats"][block], json!(3), "{lang}: {}", out.result);
            }
        }
    }
}

/// 배포 예제 중 반복·조건을 쓰는 템플릿·스니펫(ko·en): 값 입력 창 칸 차례가 맞고, 빈 값·채운 값(사람 길 — 여러 줄 칸 글을
/// `rows_from_lines` 로 나눔) 모두 블록 태그가 남지 않으며 문제(린트)가 0 이다.
#[test]
fn shipped_block_examples_fill_and_lint_clean() {
    use md_studio_files::tokens::{Prompt, Value as Tv, Values, fill_strict, prompts, rows_from_lines};
    let res = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources");
    let now = NaiveDate::from_ymd_opt(2026, 11, 3).unwrap().and_hms_opt(9, 5, 0).unwrap();
    // (파일, 칸 차례, 칸에 넣는 글, 결과에 들어갈 글)
    type Case<'a> = (&'a str, &'a [&'a str], &'a [(&'a str, &'a str)], &'a [&'a str]);
    let cases: &[Case] = &[
        (
            "templates/ko/회의·보고/견적서.md",
            &["고객사", "유효 기간", "품목", "합계", "비고"],
            &[("고객사", "가온상사"), ("품목", "키보드\t2\t15,000\t30,000\n마우스 | 1 | 10,000 | 10,000"), ("합계", "40,000"), ("비고", "부가세 별도")],
            &["| 2 | 마우스 | 1 | 10,000 | 10,000 |", "## 비고\n\n부가세 별도\n"],
        ),
        (
            "templates/ko/회의·보고/회의 결과 요약.md",
            &["회의 이름", "참석자", "안건", "할 일", "다음 회의"],
            &[("회의 이름", "주간 회의"), ("참석자", "김하늘\n박바다"), ("안건", "출시 일정 | 12월 1일로 확정"), ("할 일", "공지 쓰기 | 김하늘 | 11-25"), ("다음 회의", "11-27 10:00")],
            &["- 참석: 김하늘, 박바다\n", "| 1 | 출시 일정 | 12월 1일로 확정 |\n", "- [ ] 공지 쓰기 — 김하늘, 11-25\n", "## 다음 회의\n\n11-27 10:00\n"],
        ),
        (
            "templates/ko/회의·보고/출장 신청서.md",
            &["출장지", "기간", "목적", "동행자", "일정", "예상 비용", "비고"],
            &[("출장지", "부산"), ("동행자", "이솔"), ("일정", "11-24\t10:00\t부산 지사\t설명회\n11-25 | 14:00 | 협력사 | 회의")],
            &["| 동행 | 이솔 |\n", "| 11-24 | 10:00 | 부산 지사 | 설명회 |\n| 11-25 | 14:00 | 협력사 | 회의 |\n"],
        ),
        ("templates/ko/개인/체크리스트.md", &["제목", "마감", "항목"], &[("제목", "준비물"), ("마감", "11-30"), ("항목", "여권\n충전기")], &["# 준비물\n\n마감: 11-30\n\n- [ ] 여권\n- [ ] 충전기\n"]),
        ("snippets/ko/회의·보고/할 일 목록 (담당·기한).md", &["할 일"], &[("할 일", "공지 쓰기\t김하늘\t11-25")], &["- [ ] 공지 쓰기 — 김하늘, 11-25\n"]),
        ("snippets/ko/표/붙여 넣은 행으로 표.md", &["행"], &[("행", "가\t나\t다\n라\t마")], &["| 가 | 나 | 다 |\n| 라 | 마 |  |\n"]),
        (
            "templates/en/Meetings & Reports/Quotation.md",
            &["Client", "Valid until", "Items", "Total", "Notes"],
            &[("Items", "Keyboard\t2\t15\t30")],
            &["| 1 | Keyboard | 2 | 15 | 30 |\n"],
        ),
        (
            "templates/en/Meetings & Reports/Meeting Summary.md",
            &["Meeting", "Attendees", "Agenda", "Action items", "Next meeting"],
            &[("Attendees", "Ann\nBo"), ("Agenda", "Launch date | Set to Dec 1"), ("Action items", "Write notice | Ann | 11-25")],
            &["- Attendees: Ann, Bo\n", "| 1 | Launch date | Set to Dec 1 |\n", "- [ ] Write notice — Ann, 11-25\n"],
        ),
        (
            "templates/en/Meetings & Reports/Travel Request.md",
            &["Destination", "Period", "Purpose", "Companions", "Schedule", "Estimated cost", "Notes"],
            &[("Schedule", "11-24\t10:00\tBranch\tBriefing")],
            &["| Companions | None |\n", "| 11-24 | 10:00 | Branch | Briefing |\n"],
        ),
        ("templates/en/Personal/Checklist.md", &["Title", "Due", "Items"], &[("Title", "Packing"), ("Items", "Passport\nCharger")], &["# Packing\n\n- [ ] Passport\n- [ ] Charger\n"]),
        ("snippets/en/Meetings & Reports/Action Item List.md", &["Action items"], &[("Action items", "Write notice\tAnn\t11-25")], &["- [ ] Write notice — Ann, 11-25\n"]),
        ("snippets/en/Tables/Table from Pasted Rows.md", &["Rows"], &[("Rows", "a\tb\tc")], &["| a | b | c |\n"]),
    ];
    let lint = |rel: &str, what: &str, text: &str| {
        let r = crate::ops::lint_list(text);
        assert_eq!(r["count"], json!(0), "{rel} ({what}): 문제 {}\n{text}", r["problems"]);
        assert!(!text.contains("{{#") && !text.contains("{{/") && !text.contains("{{else}}") && !text.contains("{{@"), "{rel} ({what}): 블록 태그가 남았다\n{text}");
    };
    for (rel, want_prompts, input, want) in cases {
        let lang = if rel.contains("/en/") { "en" } else { "ko" };
        let raw = std::fs::read_to_string(res.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
        let meta = md_studio_files::templates::parse_meta(&raw.replace("\r\n", "\n"));
        assert!(!meta.fields.get("summary").map_or(true, |s| s.is_empty()), "{rel}: 머리 블록 summary");
        let body = meta.body;
        let ps = prompts(&body);
        assert_eq!(ps.iter().map(Prompt::name).collect::<Vec<_>>(), *want_prompts, "{rel}: 값 입력 창 칸 차례");
        // 빈 값: 블록은 0번·거짓, 사용자 정의 토큰은 그대로
        let empty = fill_strict(&body, "", now, Some(&hong()), lang, &Values::new()).unwrap_or_else(|e| panic!("{rel}: {e}"));
        lint(*rel, "빈 값", &empty.text);
        // 채운 값: 사람 길
        let mut values = Values::new();
        for p in &ps {
            let Some((_, t)) = input.iter().find(|(n, _)| *n == p.name()) else { continue };
            let v = match p {
                Prompt::Line(_) => Tv::from(*t),
                Prompt::Rows { fields, .. } => Tv::List(rows_from_lines(t, fields)),
            };
            values.insert(p.name().to_string(), v);
        }
        assert_eq!(values.len(), input.len(), "{rel}: 넣은 칸 이름이 모두 칸 차례에 있다");
        let full = fill_strict(&body, "", now, Some(&hong()), lang, &values).unwrap_or_else(|e| panic!("{rel}: {e}"));
        lint(*rel, "채운 값", &full.text);
        for w in *want {
            assert!(full.text.contains(w), "{rel}: {w:?} 가 없다\n{}", full.text);
        }
    }
}
