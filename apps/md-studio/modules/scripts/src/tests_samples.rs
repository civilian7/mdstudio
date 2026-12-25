//! 플러그인 예제 문서 묶음(`resources/plugin-samples/<언어>/`, docs/71 11.11절) 시험.
//!
//! - README 표의 플러그인 집합 = 실제 번들 `resources/plugins/*.js` 집합, 표가 가리키는 문서가 모두 있다(ko·en).
//! - 예제 문서를 임시 폴더로 복사해(앱이 하는 것과 같게) **실제 입력으로** 번들 플러그인을 하나씩 돌려, 오류 없이 끝나고 문서가
//!   바뀌거나 보고서·알림이 생기는지 한 시험에서 표로 확인한다. 인터넷이 필요한 둘(외부 링크 검사·웹 문서 스크랩)은 돌리지 않는다.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

use lumi_script::Limits;
use serde_json::{Value, json};

use super::*;

fn manifest_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sample_src(lang: &str) -> PathBuf {
    manifest_dir().join("resources/plugin-samples").join(lang)
}

/// 번들 플러그인: 매니저에 보이는 이름 → 파일 id.
fn bundled() -> BTreeMap<String, String> {
    let dir = manifest_dir().join("resources/plugins");
    let mut out = BTreeMap::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "js") {
            let m = load_manifest(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            assert!(out.insert(m.name.clone(), m.id.clone()).is_none(), "이름이 겹침: {}", m.name);
        }
    }
    out
}

/// README 표의 (플러그인 이름, 「열 문서」 칸의 백틱 글).
fn readme_rows(lang: &str) -> Vec<(String, Vec<String>)> {
    let text = std::fs::read_to_string(sample_src(lang).join("README.md")).unwrap();
    let mut rows = Vec::new();
    let mut open_col = 0;
    for line in text.lines().filter(|l| l.starts_with('|')) {
        let cells: Vec<&str> = line.trim().trim_matches('|').split('|').map(str::trim).collect();
        if matches!(cells[0], "플러그인" | "Plugin") {
            open_col = cells.iter().position(|c| matches!(*c, "열 문서" | "Open")).expect("열 문서 열");
            continue;
        }
        if cells[0].starts_with("---") {
            continue;
        }
        let tokens: Vec<String> = cells[open_col].split('`').skip(1).step_by(2).map(str::to_string).collect();
        rows.push((cells[0].to_string(), tokens));
    }
    rows
}

#[test]
fn readme_table_lists_exactly_the_bundled_plugins_and_existing_files() {
    let plugins = bundled();
    assert_eq!(plugins.len(), 33);
    // 영어 README 는 영어 화면 이름(`@name:en`)으로 적는다
    let en_names: BTreeSet<String> = plugins.values().map(|id| load_manifest(&manifest_dir().join("resources/plugins").join(format!("{id}.js"))).unwrap().name_in("en").to_string()).collect();
    assert_eq!(en_names.len(), 33, "영어 이름이 겹침");
    for lang in ["ko", "en"] {
        let want: BTreeSet<&String> = if lang == "en" { en_names.iter().collect() } else { plugins.keys().collect() };
        let rows = readme_rows(lang);
        let names: BTreeSet<&String> = rows.iter().map(|r| &r.0).collect();
        assert_eq!(rows.len(), names.len(), "{lang}: 플러그인이 표에 두 번 나온다");
        assert_eq!(names, want, "{lang}: README 표의 플러그인 = resources/plugins");
        for (name, files) in &rows {
            for f in files {
                let p = sample_src(lang).join(f);
                assert!(if f.ends_with('/') { p.is_dir() } else { p.is_file() }, "{lang}: '{name}' 가 가리키는 {f} 가 없다");
            }
        }
    }
    // ko·en 은 같은 구조(파일 수)
    let count = |lang: &str| walk(&sample_src(lang)).len();
    assert_eq!(count("ko"), count("en"), "ko·en 예제 문서 파일 수");
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        if e.file_type().unwrap().is_dir() {
            out.extend(walk(&e.path()));
        } else {
            out.push(e.path());
        }
    }
    out
}

/// 언어별 파일 이름.
struct Names {
    lang: &'static str,
    cleanup: &'static str,
    structure: &'static str,
    convert: &'static str,
    check: &'static str,
    tasks: &'static str,
    fm: &'static str,
    stats: &'static str,
    total: &'static str,
    post: &'static str,
    daily: &'static str,
    /// 이 말이 든 줄이 주간 보고의 「한 일」에 들어가야 한다.
    done: &'static str,
}

const KO: Names = Names {
    lang: "ko",
    cleanup: "01-정리-서식.md",
    structure: "02-구조.md",
    convert: "03-변환.md",
    check: "04-점검.md",
    tasks: "05-할일-모으기",
    fm: "06-앞맺음",
    stats: "07-통계.md",
    total: "08-표-합계.md",
    post: "09-새-글.md",
    daily: "10-일지",
    done: "주간 계획 수립",
};
const EN: Names = Names {
    lang: "en",
    cleanup: "01-cleanup.md",
    structure: "02-structure.md",
    convert: "03-convert.md",
    check: "04-check.md",
    tasks: "05-task-roundup",
    fm: "06-front-matter",
    stats: "07-stats.md",
    total: "08-table-total.md",
    post: "09-new-post.md",
    daily: "10-daily",
    done: "Make the weekly plan",
};

/// 앱이 하듯 사본을 만든다: 임시 폴더로 복사.
fn copy_of(lang: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(tmp.path()).unwrap();
    let root = PathBuf::from(root.to_string_lossy().trim_start_matches(r"\\?\"));
    let dst = root.join(lang);
    crate::samples::copy_tree(&sample_src(lang), &dst).unwrap();
    (tmp, dst)
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap().replace("\r\n", "\n")
}

fn at(t: &str, needle: &str) -> usize {
    t.find(needle).unwrap_or_else(|| panic!("'{needle}' 가 문서에 없다"))
}

/// 파일 하나를 탭 사본으로(선택은 글에서 계산).
fn tab(id: i64, root: &Path, rel: &str, sel: impl Fn(&str) -> Range<usize>) -> DocSnapshot {
    let text = read(root, rel);
    let s = sel(&text);
    DocSnapshot::tab(id, rel.rsplit('/').next().unwrap(), Some(root.join(rel).display().to_string()), text, s)
}

fn session(docs: Vec<DocSnapshot>, root: &Path) -> Session {
    Session { active: docs.first().map(|d| d.id), docs, roots: vec![root.to_path_buf()], ..Default::default() }
}

fn one(root: &Path, rel: &str, sel: impl Fn(&str) -> Range<usize>) -> Session {
    session(vec![tab(1, root, rel, sel)], root)
}

fn caret(needle: &'static str) -> impl Fn(&str) -> Range<usize> {
    move |t| {
        let i = at(t, needle);
        i..i
    }
}

fn whole(t: &str) -> Range<usize> {
    0..t.len()
}

fn none(_: &str) -> Range<usize> {
    0..0
}

/// 기대하는 효과.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Eff {
    /// 첫 문서의 글이 바뀐다.
    Edit,
    /// 새 문서(보고서·결과)가 생긴다.
    New,
    /// 발견 사항이 하나 이상(점검형 — 앱의 「점검 결과」 탭), 문서는 그대로.
    Findings,
    /// 상태 표시줄 칸이 걸린다.
    Status,
}

struct Case {
    id: &'static str,
    session: Session,
    args: Value,
    eff: Eff,
    /// 결과(바뀐 글 + 새 문서들)에 있어야 하는 글.
    need: Vec<String>,
}

fn case(id: &'static str, session: Session, args: Value, eff: Eff, need: &[&str]) -> Case {
    Case { id, session, args, eff, need: need.iter().map(|s| s.to_string()).collect() }
}

fn run_case(c: Case) -> RunOutcome {
    let plugin = manifest_dir().join("resources/plugins").join(format!("{}.js", c.id));
    let m = load_manifest(&plugin).unwrap();
    let before = c.session.docs.first().map(|d| d.text.clone()).unwrap_or_default();
    let out = run_operation(&plugin, &m, "run", c.args.clone(), c.session, Limits::default(), NetOptions::default())
        .unwrap_or_else(|(e, log)| panic!("[{}] {e} / {log:?}", c.id));
    let s = &out.session;
    let ok = match c.eff {
        Eff::Edit => s.docs[0].text != before,
        Eff::New => s.new_doc_texts().iter().any(|t| !t.trim().is_empty()),
        Eff::Findings => s.findings_reported && !s.findings.is_empty() && s.docs[0].text == before && s.new_doc_texts().is_empty(),
        Eff::Status => s.status.is_some(),
    };
    assert!(ok, "[{}] {:?} 효과가 없다 — 결과 {}", c.id, c.eff, out.result);
    // 고치는 형은 고친 곳 수를 돌려준다(앱 알림 「N곳을 고쳤습니다」 — 나머지는 「문서를 고쳤습니다」)
    if c.eff == Eff::Edit && COUNTS_SPOTS.contains(&c.id) {
        assert!(out.changed_spots().is_some(), "[{}] changed 수가 없다 — 결과 {}", c.id, out.result);
    }
    // 점검형이 아닌 실행은 발견 사항을 내지 않는다(각주 정리는 고치면서 쓰지 않는 각주·내용 없는 참조를 함께 알린다)
    if c.eff != Eff::Findings && c.id != "footnote-tidy" {
        assert!(!out.session.findings_reported, "[{}]", c.id);
    }
    let found: Vec<String> = s.findings.iter().map(|f| format!("{} {}", f.path.as_deref().unwrap_or(""), f.message)).collect();
    let all = format!("{}\n{}\n{}", s.docs[0].text, s.new_doc_texts().join("\n"), found.join("\n"));
    for n in &c.need {
        assert!(all.contains(n.as_str()), "[{}] 결과에 '{n}' 가 없다:\n{all}", c.id);
    }
    out
}

fn cases(n: &Names, root: &Path) -> Vec<Case> {
    let abs = |rel: &str| root.join(rel).display().to_string();
    let docs_of = |dir: &str| -> Vec<DocSnapshot> {
        let mut files: Vec<String> = std::fs::read_dir(root.join(dir)).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        files.sort();
        files.iter().enumerate().map(|(i, f)| tab(i as i64 + 1, root, &format!("{dir}/{f}"), none)).collect()
    };
    let (c, st, cv, ck) = (n.cleanup, n.structure, n.convert, n.check);
    let list_sel = |t: &str| at(t, "\n- ") + 1..at(t, "\n\n## 2.");
    let html_sel = |t: &str| at(t, "<p>")..at(t, "-->") + 3;
    vec![
        // 정리·서식
        case("tidy-whitespace", one(root, c, none), json!({}), Eff::Edit, &[]),
        case("renumber-lists", one(root, c, none), json!({}), Eff::Edit, &["1. ", "2. "]),
        case("heading-shift", one(root, st, none), json!({ "delta": -1 }), Eff::Edit, &[]),
        case("table-align", one(root, c, caret("|:--|")), json!({}), Eff::Edit, &[]),
        case("cjk-spacing", one(root, c, none), json!({}), Eff::Edit, &["이번 Release", "서버 Rollback"]),
        case("punctuation-tidy", one(root, c, |t| at(t, "Ｖ")..at(t, "## 5.")), json!({}), Eff::Edit, &["Version 1.2"]),
        case("sort-lines", one(root, c, |t| at(t, "web-10\nweb-2")..at(t, "Web-1") + 5), json!({}), Eff::Edit, &["cache-01\ndb-primary"]),
        // 구조
        case("insert-toc", one(root, st, |t| {
            let i = at(t, "\n\n###") + 1;
            i..i
        }), json!({}), Eff::Edit, &["<!-- toc -->", "<!-- /toc -->"]),
        case("footnote-tidy", one(root, st, none), json!({}), Eff::Edit, &["[^1]: "]),
        case("link-style", one(root, st, none), json!({ "to": "참조식" }), Eff::Edit, &["[1]: https://example.com"]),
        // 변환
        case("csv-table", one(root, "data.csv", whole), json!({}), Eff::Edit, &["| --- ", "|"]),
        case("csv-table", one(root, "data.tsv", whole), json!({}), Eff::Edit, &["|"]),
        case("table-csv", one(root, cv, caret("|---|---|--:|---|")), json!({}), Eff::New, &[","]),
        case("table-csv", one(root, cv, caret("|---|---|--:|---|")), json!({ "format": "tsv" }), Eff::New, &["\t"]),
        case("list-table", one(root, cv, list_sel), json!({}), Eff::Edit, &["10:30"]),
        case("list-table", one(root, cv, caret("|---|---|--:|---|")), json!({ "to": "표 → 목록" }), Eff::Edit, &["- "]),
        case("md-to-text", one(root, cv, none), json!({}), Eff::New, &["•"]),
        case("strip-html", one(root, cv, html_sel), json!({}), Eff::Edit, &["[", "](https://example.com/pricing)"]),
        case("table-sum", one(root, n.total, caret("|---|--:")), json!({}), Eff::Edit, &["합계"]),
        case("table-sum", one(root, n.total, |t| {
            let i = t.rfind("|---|--:").unwrap();
            i..i
        }), json!({}), Eff::Edit, &["합계"]),
        // 점검
        case("structure-check", one(root, ck, none), json!({}), Eff::Findings, &[]),
        case("doc-links-check", one(root, ck, none), json!({}), Eff::Findings, &["파일 없음: design/spec.md"]),
        case("image-check", one(root, ck, none), json!({}), Eff::Findings, &["diagram.png", "unused.png"]),
        case("ko-typos", one(root, ck, none), json!({}), Eff::Findings, &["되요", "몇일"]),
        case("ko-typos", one(root, ck, none), json!({ "mode": "fix" }), Eff::Edit, &["돼요", "며칠", "금세"]),
        // 일괄
        case("filename-check", one(root, ck, none), json!({ "folder": abs(n.fm) }), Eff::Findings, &["Team Intro.md", "release.md.md", "Photo 1.PNG"]),
        case("front-matter-batch", one(root, ck, none), json!({ "key": "author", "value": "시험", "folder": abs(n.fm) }), Eff::New, &["author: 시험"]),
        // 통계·모으기
        case("doc-stats", one(root, n.stats, none), json!({}), Eff::New, &["|--:|"]),
        case("doc-stats", one(root, n.stats, |t| at(t, "## 2.")..at(t, "## 3.")), json!({}), Eff::New, &[]),
        case("folder-stats", one(root, ck, none), json!({}), Eff::New, &[n.stats]),
        case("task-collector", session(docs_of(n.tasks), root), json!({}), Eff::New, &[]),
        case("word-goal", one(root, n.stats, none), json!({ "goal": 1500 }), Eff::Status, &[]),
        // 만들기
        case("blog-front-matter", one(root, n.post, none), json!({ "tags": ["후기", "오픈소스"] }), Eff::Edit, &["slug:", "draft: true", "후기"]),
        case("daily-note", session(docs_of(n.daily), root), json!({ "date": "2026-11-20" }), Eff::New, &["2026-11-20"]),
        case("weekly-report", session(docs_of(n.daily), root), json!({ "date": "2026-11-12" }), Eff::New, &[n.done]),
        case("meeting-note", one(root, ck, none), json!({ "title": "정기 회의", "attendees": ["가", "나"] }), Eff::New, &["정기 회의"]),
        case("readme-skeleton", one(root, ck, none), json!({ "name": "예제", "summary": "한 줄" }), Eff::New, &["예제"]),
    ]
}

/// 고친 곳 수(`changed`)를 돌려주는 고치는 형 플러그인.
const COUNTS_SPOTS: [&str; 7] = ["renumber-lists", "heading-shift", "table-align", "cjk-spacing", "punctuation-tidy", "link-style", "ko-typos"];

/// 인터넷이 필요한 둘을 뺀 31개 플러그인이 모두 표에 있다.
const NEEDS_NETWORK: [&str; 2] = ["link-check", "web-clip"];

#[test]
fn bundled_plugins_run_on_the_sample_documents_with_meaningful_results() {
    let plugins = bundled();
    let mut covered: BTreeSet<&'static str> = BTreeSet::new();
    for names in [&KO, &EN] {
        let (_tmp, root) = copy_of(names.lang);
        let list = cases(names, &root);
        for c in list {
            covered.insert(c.id);
            let id = c.id;
            let out = run_case(c);
            if id == "front-matter-batch" {
                assert_eq!(out.result["dry_run"], json!(true), "처음에는 미리 보기만");
                assert!(out.session.writes.is_empty());
            }
        }
        // 앞맺음 일괄 편집: 미리 보기를 끄면 파일이 실제로 바뀐다(사본에서만)
        let mut s = one(&root, names.check, none);
        s.roots = vec![root.clone()];
        let out = run_case(Case {
            id: "front-matter-batch",
            session: s,
            args: json!({ "key": "author", "value": "시험", "folder": root.join(names.fm).display().to_string(), "dry_run": false }),
            eff: Eff::New,
            need: vec![],
        });
        assert!(!out.session.writes.is_empty());
        for w in &out.session.writes {
            crate::workspace::apply_write(w).unwrap();
        }
        let memo = std::fs::read_dir(root.join(names.fm)).unwrap().flatten().map(|e| e.path()).find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("메모") || n.to_string_lossy().starts_with("memo"))).unwrap();
        assert!(std::fs::read_to_string(memo).unwrap().starts_with("---\nauthor: 시험\n---\n"), "{}: 앞맺음이 없던 문서에 새로 만든다", names.lang);
    }
    let want: BTreeSet<&str> = plugins.values().map(String::as_str).filter(|id| !NEEDS_NETWORK.contains(id)).collect();
    assert_eq!(covered, want, "시험이 인터넷이 필요한 둘 말고 모든 번들 플러그인을 돌린다");
}

/// 앱의 [예제 문서] 복사와 같다: 다시 받으면 묶음의 파일은 처음 상태가 되고 사용자가 더한 파일은 남는다.
#[test]
fn copy_tree_restores_bundled_files_and_keeps_user_files() {
    let (_tmp, root) = copy_of("ko");
    let readme = root.join("README.md");
    let original = std::fs::read_to_string(&readme).unwrap();
    std::fs::write(&readme, "고침").unwrap();
    std::fs::write(root.join("mine.md"), "내 파일").unwrap();
    let n = crate::samples::copy_tree(&sample_src("ko"), &root).unwrap();
    assert_eq!(n, walk(&sample_src("ko")).len());
    assert_eq!(std::fs::read_to_string(&readme).unwrap(), original);
    assert_eq!(std::fs::read_to_string(root.join("mine.md")).unwrap(), "내 파일");
}

/// 사전 조건이 안 맞는 실행(표 밖 커서·선택 없음)은 오류가 아니라 사용 안내다: 실행은 정상 끝나고(`Err` 아님) 정보 알림 하나, 문서는 그대로.
#[test]
fn bundled_plugins_report_unmet_preconditions_as_info_not_failure() {
    for names in [&KO, &EN] {
        let (_tmp, root) = copy_of(names.lang);
        for id in ["table-sum", "table-csv", "table-align", "list-table"] {
            let plugin = manifest_dir().join("resources/plugins").join(format!("{id}.js"));
            let m = load_manifest(&plugin).unwrap();
            // 표가 없는 문서(커서는 맨 앞)
            let mut s = one(&root, names.structure, none);
            s.docs[0].selection = 0..0;
            let before = s.docs[0].text.clone();
            let out = run_operation(&plugin, &m, "run", json!({}), s, Limits::default(), NetOptions::default())
                .unwrap_or_else(|(e, log)| panic!("[{id}] 사용 안내는 실패가 아니다: {e} / {log:?}"));
            let s = &out.session;
            assert_eq!(s.docs[0].text, before, "[{id}]");
            assert_eq!(s.notices.len(), 1, "[{id}] 안내 한 줄: {:?}", s.notices);
            assert_eq!(s.notices[0].level, "info", "[{id}]");
        }
    }
}
