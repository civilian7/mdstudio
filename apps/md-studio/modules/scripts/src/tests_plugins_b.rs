//! 기본 플러그인 B 묶음(점검 · 만들기 · 통계·모으기 · 일괄 · 예제) — 실제 입력으로 돌려 출력을 견준다(표 기반).

use std::path::{Path, PathBuf};

use lumi_script::Limits;
use serde_json::{Value, json};

use super::*;

fn plugin(id: &str) -> (PathBuf, Manifest) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/plugins").join(format!("{id}.js"));
    let m = load_manifest(&dir).unwrap_or_else(|e| panic!("{id}: {e}"));
    assert!(m.events.is_empty(), "{id}: 기본 플러그인은 events 를 갖지 않는다");
    (dir, m)
}

fn run(id: &str, s: Session, args: Value) -> RunOutcome {
    let (dir, m) = plugin(id);
    run_operation(&dir, &m, "run", args, s, Limits::default(), NetOptions::default()).unwrap_or_else(|(e, log)| panic!("{id}: {e} / {log:?}"))
}

/// 실제 경로(확장 길이 접두사 없이 — 앱이 넘기는 꼴).
fn canon(p: &Path) -> PathBuf {
    let c = std::fs::canonicalize(p).unwrap();
    let s = c.to_string_lossy().to_string();
    s.strip_prefix(r"\\?\").map(PathBuf::from).unwrap_or(c)
}

fn session(path: Option<&Path>, text: &str, roots: &[&Path]) -> Session {
    let title = path.and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "문서".into());
    Session {
        docs: vec![DocSnapshot::tab(1, title, path.map(|p| p.display().to_string()), text, 0..0)],
        active: Some(1),
        roots: roots.iter().map(|r| r.to_path_buf()).collect(),
        ..Default::default()
    }
}

fn write(root: &Path, rel: &str, text: &str) -> PathBuf {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, text).unwrap();
    p
}

/// 점검 플러그인: 문서 하나를 돌려 결과 값·보고서 줄을 본다.
#[test]
fn check_plugins_report_problems_with_line_numbers() {
    let tmp = tempfile::tempdir().unwrap();
    let root = canon(tmp.path());
    let docs = root.join("docs");
    let a = write(&docs, "a.md", "");
    write(&docs, "b.md", "# B\n");
    for img in ["img/ok.png", "img/my pic.png", "img/unused.png", "img/also.png"] {
        write(&docs, img, "png");
    }
    write(&docs, "other.md", "참고 ![x](img/also.png)\n");

    /// (줄, 칸, 메시지) — 칸은 `None` 이면 보지 않는다.
    type Want = (Option<usize>, Option<usize>, &'static str);
    struct Case {
        id: &'static str,
        text: &'static str,
        args: Value,
        result: Value,
        /// 「점검 결과」 탭에 갈 발견 사항(2026-11-14 — 예전에는 보고서 문서). 고치는 실행은 `None`.
        findings: Option<&'static [Want]>,
        doc: Option<&'static str>,
    }
    let cases = [
        Case {
            id: "structure-check",
            text: "# 제목\n### 건너뜀\n## 둘\n## 둘\n# 또 하나\n[](https://x.example) [글]() ![](a.png) <https://auto.example>\n",
            args: json!({}),
            result: json!({ "problems": 6 }),
            findings: Some(&[
                (Some(2), Some(1), "제목 단계를 건너뜀(1단계 → 3단계): 건너뜀"),
                (Some(4), Some(1), "같은 단계의 중복 제목(처음: 3줄): 둘"),
                (Some(5), Some(1), "1단계 제목이 두 개 이상: 또 하나"),
                (Some(6), Some(1), "링크 글자가 비어 있음: [](https://x.example)"),
                (Some(6), Some(23), "링크 주소가 비어 있음: [글]()"),
                (Some(6), Some(29), "그림 대체 글이 없음: ![](a.png)"),
            ]),
            doc: None,
        },
        Case {
            id: "ko-typos",
            text: "오랫만에 만나서 반가웠어요. 몇일 뒤에 뵈요.\n`되요` 는 코드\n[되요](https://x.example/되요)\n",
            args: json!({}),
            result: json!({ "found": 3 }),
            findings: Some(&[(Some(1), Some(1), "「오랫만」 → 「오랜만」: 오랫만에 만나서 반가웠어요"), (Some(1), Some(17), "「몇일」 → 「며칠」"), (Some(1), Some(23), "「뵈요」 → 「봬요」")]),
            doc: None,
        },
        Case {
            id: "ko-typos",
            text: "오랫만에 만나서 반가웠어요. 몇일 뒤에 뵈요.\n`되요` 는 코드\n[되요](https://x.example/되요)\n",
            args: json!({ "mode": "fix" }),
            result: json!({ "changed": 3 }),
            findings: None,
            doc: Some("오랜만에 만나서 반가웠어요. 며칠 뒤에 봬요.\n`되요` 는 코드\n[되요](https://x.example/되요)\n"),
        },
        Case {
            id: "doc-links-check",
            text: "# 시작 하기\n## 시작 하기\n[ok](#시작-하기) [ok2](#시작-하기-1) [bad](#없는-제목)\n[file](b.md) [nofile](c.md#x) [web](https://e.example)\n\n<a id=\"anchor-x\"></a>\n\n[html](#anchor-x)\n",
            args: json!({}),
            result: json!({ "checked": 6, "problems": 2 }),
            findings: Some(&[(Some(3), None, "그런 제목이 없음: #없는-제목"), (Some(4), Some(14), "파일 없음: c.md#x")]),
            doc: None,
        },
        Case {
            id: "image-check",
            text: "![ok](img/ok.png)\n![bad](img/none.png)\n![web](https://x.example/y.png)\n![sp](img/my%20pic.png)\n",
            args: json!({}),
            result: json!({ "checked": 3, "broken": 1, "unused": 1 }),
            findings: Some(&[(Some(2), Some(1), "깨진 그림(파일 없음): img/none.png"), (None, None, "안 쓰는 그림: img/unused.png (3 B)")]),
            doc: None,
        },
    ];
    for c in cases {
        let out = run(c.id, session(Some(&a), c.text, &[&root]), c.args.clone());
        assert_eq!(out.result, c.result, "{} {}", c.id, c.args);
        assert!(out.session.new_doc_texts().is_empty(), "{}: 점검·고치기는 보고서 문서를 만들지 않는다", c.id);
        assert!(out.session.notices.is_empty(), "{}: 결과 알림은 앱이 낸다 {:?}", c.id, out.session.notices);
        match c.findings {
            Some(want) => {
                assert!(out.session.findings_reported, "{}", c.id);
                let got: Vec<(Option<usize>, Option<usize>, String)> = out.session.findings.iter().map(|f| (f.line, f.column, f.message.clone())).collect();
                assert_eq!(got.len(), want.len(), "{}: {got:?}", c.id);
                for ((line, col, msg), (wl, wc, wm)) in got.iter().zip(want) {
                    assert_eq!(line, wl, "{}: {msg}", c.id);
                    if wc.is_some() {
                        assert_eq!(col, wc, "{}: {msg}", c.id);
                    }
                    assert!(msg.starts_with(wm), "{}: '{msg}' 가 '{wm}' 로 시작하지 않는다", c.id);
                }
                // 문서 안 발견 사항은 그 문서(번호·경로), 안 쓰는 그림은 그 파일
                for f in &out.session.findings {
                    if f.line.is_some() {
                        assert_eq!((f.doc, f.path.as_deref()), (Some(1), Some(a.display().to_string().as_str())), "{}", c.id);
                    } else {
                        assert!(f.path.as_deref().is_some_and(|p| p.ends_with("unused.png")), "{f:?}");
                    }
                }
            }
            None => assert!(!out.session.findings_reported, "{}", c.id),
        }
        if let Some(text) = c.doc {
            assert_eq!(out.session.docs[0].text, text, "{}", c.id);
        } else {
            assert_eq!(out.session.docs[0].text, c.text, "{}: 점검은 문서를 고치지 않는다", c.id);
        }
    }

    // 고칠 것이 없으면 빈 목록(앱이 지난 결과를 지우고 「문제가 없습니다」) — 보고서·플러그인 알림 없음
    for id in ["structure-check", "ko-typos", "doc-links-check", "image-check"] {
        let clean = tempfile::tempdir().unwrap();
        let p = write(&canon(clean.path()), "c.md", "");
        let out = run(id, session(Some(&p), "# 하나\n\n본문 [위](#하나)\n", &[&canon(clean.path())]), json!({}));
        let s = &out.session;
        assert!(s.findings_reported && s.findings.is_empty() && s.new_doc_texts().is_empty() && s.notices.is_empty(), "{id}: {:?} {:?}", s.findings, s.notices);
    }
    // 고치기 모드에 고칠 것이 없으면 changed 0(앱 알림 「바꿀 곳이 없습니다」)
    let out = run("ko-typos", session(None, "바른 글\n", &[]), json!({ "mode": "fix" }));
    assert_eq!((out.result.clone(), out.session.findings_reported), (json!({ "changed": 0 }), false));
}

/// 문서 만들기 플러그인: 새 문서의 글을 그대로 견준다(날짜는 인자로 고정).
#[test]
fn maker_plugins_write_the_expected_documents() {
    let cases: [(&str, Vec<DocSnapshot>, Value, &str); 3] = [
        (
            "meeting-note",
            vec![],
            json!({ "title": "주간 회의", "date": "2026-11-13", "attendees": ["김", "이"] }),
            "# 주간 회의 — 2026-11-13\n\n- 일시: 2026-11-13 (금)\n- 참석자: 김, 이\n- 작성자: \n\n## 안건\n\n1. \n\n## 논의\n\n- \n\n## 결정 사항\n\n- \n\n## 할 일\n\n| 할 일 | 담당 | 기한 |\n| --- | --- | --- |\n|  |  |  |\n",
        ),
        (
            "weekly-report",
            vec![
                DocSnapshot::tab(1, "화", None, "# 2026-11-10 (화)\n\n- [x] 보고서 초안\n- [ ] 회의 준비\n", 0..0),
                DocSnapshot::tab(2, "목", None, "# 2026-11-12 (목)\n\n- [x] 회의 준비\n- [ ] 배포\n- [ ] 배포\n", 0..0),
                DocSnapshot::tab(3, "다음 주", None, "# 2026-11-17\n\n- [ ] 다음 주 일\n", 0..0),
                DocSnapshot::tab(4, "메모", None, "# 메모\n\n- [ ] 날짜 없음\n", 0..0),
            ],
            json!({ "date": "2026-11-13" }),
            "# 주간 보고 — 2026-11-09 ~ 2026-11-13\n\n## 이번 주 한 일\n\n- 보고서 초안\n- 회의 준비\n\n## 다음 주 할 일\n\n- [ ] 배포\n\n## 이슈·메모\n\n- \n",
        ),
        (
            "readme-skeleton",
            vec![],
            json!({ "name": "lumi", "summary": "마크다운 편집기" }),
            "# lumi\n\n마크다운 편집기\n\n## 소개\n\n무엇을 위한 프로젝트인지, 누가 쓰는지, 주요 기능은 무엇인지 적습니다.\n\n- 기능 1\n- 기능 2\n\n## 설치\n\n필요한 것(운영 체제·런타임 판)과 설치 순서를 적습니다.\n\n```sh\n# 설치 명령\n```\n\n## 사용법\n\n가장 흔한 사용 예를 적습니다.\n\n```sh\n# 실행 예\n```\n\n## 설정\n\n설정 파일 위치와 주요 항목을 표로 정리합니다.\n\n| 항목 | 기본값 | 설명 |\n| --- | --- | --- |\n|  |  |  |\n\n## 기여\n\n버그 신고·기능 제안·코드 기여 방법을 적습니다.\n\n## 라이선스\n\n라이선스 이름과 파일(LICENSE)을 적습니다.\n",
        ),
    ];
    for (id, docs, args, want) in cases {
        let s = Session { active: docs.first().map(|d| d.id), docs, ..Default::default() };
        let out = run(id, s, args);
        assert_eq!(out.session.new_doc_texts(), vec![want.to_string()], "{id}");
    }
    let out = run("weekly-report", Session::default(), json!({ "date": "2026-11-15" }));
    assert_eq!((out.result["from"].clone(), out.result["to"].clone()), (json!("2026-11-09"), json!("2026-11-13")), "일요일은 그 주 월요일부터");
    // 영어 화면
    let s = Session { locale: "en".into(), ..Default::default() };
    let out = run("meeting-note", s, json!({ "date": "2026-11-15" }));
    assert!(out.session.new_doc_texts()[0].starts_with("# Meeting notes — 2026-11-15\n\n- Date: 2026-11-15 (Sun)\n- Attendees: \n"), "{:?}", out.session.new_doc_texts());

    // 블로그 앞맺음: 없으면 만들고, 있으면 빠진 칸만 더하고 태그만 바꾼다
    let blog = [
        (
            "# 첫 글: 시작\n\n본문\n",
            json!({ "tags": ["rust", "블로그"], "date": "2026-11-14" }),
            "---\ntitle: \"첫 글: 시작\"\ndate: 2026-11-14\ntags: [rust, 블로그]\nslug: 첫-글-시작\ndraft: true\n---\n\n# 첫 글: 시작\n\n본문\n",
            json!({ "added": ["title", "date", "tags", "slug", "draft"], "updated": [], "created": true }),
        ),
        (
            "---\ntitle: 옛 제목\nauthor: 나\ntags: [a]\n---\n본문\n",
            json!({ "tags": "b", "date": "2026-01-02" }),
            "---\ntitle: 옛 제목\nauthor: 나\ntags: [b]\ndate: 2026-01-02\nslug: 옛-제목\ndraft: true\n---\n본문\n",
            json!({ "added": ["date", "slug", "draft"], "updated": ["tags"], "created": false }),
        ),
        (
            "---\ntitle: 끝\ndate: 2026-01-01\ntags:\n  - x\nslug: end\ndraft: false\n---\n본문\n",
            json!({ "tags": ["y"] }),
            "---\ntitle: 끝\ndate: 2026-01-01\ntags:\n  - x\nslug: end\ndraft: false\n---\n본문\n",
            json!({ "added": [], "updated": [], "created": false }),
        ),
    ];
    for (text, args, want, result) in blog {
        let out = run("blog-front-matter", session(None, text, &[]), args);
        assert_eq!(out.session.docs[0].text, want);
        assert_eq!(out.result, result);
    }
}

/// 작업 폴더 밖에서 연 문서(다운로드 폴더 등 — 2026-11-15 보안 점검 M5 후속): 문서 폴더 범위는 그 폴더의 파일 + 문서가 가리키는
/// 경로뿐이다. 그림 점검·문서 링크 점검은 문서가 가리키는 `img/…`·`sub/…` 를 그대로 보고(있음/없음), 안 쓰는 그림은 하위 폴더를
/// 나열하지 않으니 찾지 않는다. 폴더 단위 플러그인은 문서 폴더의 파일만 센다.
#[test]
fn builtin_plugins_work_in_a_document_folder_outside_the_workspace() {
    let tmp = tempfile::tempdir().unwrap();
    let dl = canon(tmp.path()).join("Downloads");
    let a = write(&dl, "a.md", "");
    write(&dl, "b.md", "# B\n");
    for img in ["img/ok.png", "img/my pic.png", "img/unused.png"] {
        write(&dl, img, "png");
    }
    write(&dl, "sub/c.md", "# C\n");
    write(&dl, "sub/private.md", "비밀\n");
    write(&dl, "deep/x/d.md", "# D\n");

    // 그림 점검: 있는 그림·없는 그림·인코딩한 이름 모두 판정(「확인 못 함」 없음), 하위 폴더의 안 쓰는 그림은 나열하지 않는다
    let text = "![ok](img/ok.png)\n![bad](img/none.png)\n![web](https://x.example/y.png)\n![sp](img/my%20pic.png)\n";
    let out = run("image-check", session(Some(&a), text, &[]), json!({}));
    assert_eq!(out.result, json!({ "checked": 3, "broken": 1, "unused": 0 }));
    let msgs: Vec<&str> = out.session.findings.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(msgs, vec!["깨진 그림(파일 없음): img/none.png"]);

    // 문서 링크 점검: 가리킨 하위 문서는 있음/없음으로 판정, 폴더 밖(`..`)만 「확인 못 함」
    let text = "[b](b.md) [c](sub/c.md) [no](sub/none.md) [up](../far.md)\n";
    let out = run("doc-links-check", session(Some(&a), text, &[]), json!({}));
    assert_eq!(out.result, json!({ "checked": 4, "problems": 2 }), "{:?}", out.session.findings);
    let msgs: Vec<&str> = out.session.findings.iter().map(|f| f.message.as_str()).collect();
    assert!(msgs[0].starts_with("파일 없음: sub/none.md") && msgs[1].ends_with("../far.md") && !msgs[1].starts_with("파일 없음"), "{msgs:?}");

    // 폴더 통계(폴더를 주지 않으면 문서 폴더): 하위 폴더 문서(sub/·deep/)는 세지 않는다
    let out = run("folder-stats", session(Some(&a), "", &[]), json!({}));
    assert_eq!(out.result["files"], json!(2), "{}", out.result);
    // 파일 이름 점검도 문서 폴더의 파일만 — 하위 폴더 이름(`my pic.png`)은 보이지 않는다
    let out = run("filename-check", session(Some(&a), "", &[]), json!({}));
    assert!(out.session.findings.iter().all(|f| !f.path.as_deref().unwrap_or("").contains("my pic")), "{:?}", out.session.findings);
    // 같은 문서 폴더를 작업 폴더로 열면 예전처럼 하위 폴더 전체
    let out = run("folder-stats", session(Some(&a), "", &[&dl]), json!({}));
    assert_eq!(out.result["files"], json!(5), "{}", out.result);
    let out = run("image-check", session(Some(&a), "![ok](img/ok.png)\n", &[&dl]), json!({}));
    assert_eq!(out.result["unused"], json!(2), "{}", out.result);
}

/// 폴더 단위: 폴더 통계 · 파일 이름 점검 · 앞맺음 일괄 편집(미리 보기 → 쓰기 → 지우기 → 이름 바꾸기).
#[test]
fn folder_plugins_count_check_and_batch_edit() {
    let tmp = tempfile::tempdir().unwrap();
    let root = canon(tmp.path()).join("notes");
    write(&root, "a.md", "---\ntitle: 가\n---\n# 가나\n\n다라 마바\n\n```\n코드 많이\n```\n");
    write(&root, "My Note.md", "본문 글\n");
    write(&root, "sub/b.md.md", "# 비\n");
    write(&root, "ok-name.md", "");
    write(&root, "한글_이름.md", "x");
    write(&root, "img/Photo 1.PNG", "png");
    let s = || session(None, "", &[&root]);

    // 폴더 통계
    let out = run("folder-stats", s(), json!({}));
    let r = &out.result;
    assert_eq!(
        (r["files"].clone(), r["chars"].clone(), r["chars_no_spaces"].clone(), r["words"].clone(), r["minutes"].clone()),
        (json!(5), json!(13), json!(11), json!(7), json!(1)),
        "{r}"
    );
    let report = &out.session.new_doc_texts()[0];
    let rows: Vec<&str> = report.lines().filter(|l| l.starts_with("| ") && !l.starts_with("| 문서")).collect();
    assert_eq!(
        rows,
        vec![
            "| a.md | 7 | 6 | 3 | 1 | 1 |",
            "| My Note.md | 4 | 3 | 2 | 0 | 1 |",
            "| sub/b.md.md | 1 | 1 | 1 | 1 | 1 |",
            "| 한글\\_이름.md | 1 | 1 | 1 | 0 | 1 |",
            "| ok-name.md | 0 | 0 | 0 | 0 | 0 |",
            "| **합계** | 13 | 11 | 7 | 2 | 1 |",
        ],
        "{report}"
    );

    // 파일 이름 점검
    let out = run("filename-check", s(), json!({}));
    assert_eq!((out.result["checked"].clone(), out.result["problems"].clone()), (json!(6), json!(3)), "{}", out.result);
    // 어긋난 파일마다 「점검 결과」 한 줄(그 파일 경로, 줄 없음) — 보고서 문서는 없다
    assert!(out.session.new_doc_texts().is_empty());
    let found: Vec<(String, String)> = out.session.findings.iter().map(|f| (f.path.clone().unwrap_or_default(), f.message.clone())).collect();
    for (file, msg) in [("My Note.md", "빈칸, 대문자 — 제안: my-note.md"), ("b.md.md", "확장자 두 번 — 제안: b.md"), ("Photo 1.PNG", "빈칸, 대문자 — 제안: photo-1.png")] {
        assert!(found.iter().any(|(p, m)| p.ends_with(file) && Path::new(p).is_absolute() && m == msg), "'{file}: {msg}'\n{found:?}");
    }
    assert!(out.session.findings.iter().all(|f| f.line.is_none()));

    // 앞맺음 일괄 편집: 미리 보기(기본)는 쓰지 않는다
    let out = run("front-matter-batch", s(), json!({ "key": "draft", "value": "false" }));
    assert_eq!((out.result["changed"].clone(), out.result["dry_run"].clone()), (json!(5), json!(true)));
    assert!(out.session.writes.is_empty());
    assert!(out.session.new_doc_texts()[0].contains("| a.md | draft: false |"), "{}", out.session.new_doc_texts()[0]);
    // 실제로 쓴다(앱이 끝난 뒤 하는 일을 여기서)
    let apply = |out: &RunOutcome| {
        for w in &out.session.writes {
            crate::workspace::apply_write(w).unwrap();
        }
    };
    let out = run("front-matter-batch", s(), json!({ "key": "draft", "value": "false", "dry_run": false }));
    assert_eq!(out.session.writes.len(), 5);
    apply(&out);
    let read = |rel: &str| std::fs::read_to_string(root.join(rel)).unwrap();
    assert_eq!(read("a.md"), "---\ntitle: 가\ndraft: false\n---\n# 가나\n\n다라 마바\n\n```\n코드 많이\n```\n");
    assert_eq!(read("My Note.md"), "---\ndraft: false\n---\n\n본문 글\n");
    assert_eq!(read("ok-name.md"), "---\ndraft: false\n---\n\n");
    // 같은 값이면 바뀌는 파일이 없다
    let out = run("front-matter-batch", s(), json!({ "key": "draft", "value": "false", "dry_run": false }));
    assert_eq!(out.result["changed"], json!(0));
    assert!(out.session.writes.is_empty() && out.session.new_doc_texts().is_empty());
    // 이름 바꾸기(이미 있는 이름이면 건너뜀) → 지우기
    let out = run("front-matter-batch", s(), json!({ "key": "title", "action": "rename", "new_key": "draft", "dry_run": false }));
    assert_eq!(out.result["changed"], json!(0), "a.md 에는 draft 가 이미 있다");
    assert!(out.session.new_doc_texts()[0].contains("건너뜀 — draft 칸이 이미 있음"));
    let out = run("front-matter-batch", s(), json!({ "key": "draft", "action": "remove", "dry_run": false }));
    assert_eq!(out.result["changed"], json!(5));
    apply(&out);
    assert_eq!(read("a.md"), "---\ntitle: 가\n---\n# 가나\n\n다라 마바\n\n```\n코드 많이\n```\n", "처음으로 돌아온다");
    assert_eq!(read("My Note.md"), "본문 글\n");
    assert_eq!(read("ok-name.md"), "");
    let out = run("front-matter-batch", s(), json!({ "key": "title", "action": "rename", "new_key": "heading", "dry_run": false }));
    assert_eq!(out.session.writes.len(), 1);
    assert!(out.session.writes[0].text.starts_with("---\nheading: 가\n---\n"));
    // 값이 없는 set 은 실행 오류
    let (dir, m) = plugin("front-matter-batch");
    assert!(run_operation(&dir, &m, "run", json!({ "key": "draft" }), s(), Limits::default(), NetOptions::default()).is_err());
}

/// 예제: 목표 글자 수 — 목표를 저장소에 기억하고 상태 표시줄 칸에 달성률을 보인다.
#[test]
fn word_goal_remembers_the_goal_in_storage() {
    let text = "---\na: b\n---\n가나다 라\n```\ncode\n```\n";
    let path = PathBuf::from(r"C:\docs\글.md");
    let first = run("word-goal", session(Some(&path), text, &[]), json!({ "goal": 10 }));
    assert_eq!(first.result, json!({ "chars": 5, "goal": 10, "percent": 50, "remembered": false }));
    assert!(first.session.storage_changed);
    assert_eq!(first.session.storage.as_ref().unwrap().get(r"goal:C:\docs\글.md"), Some(&json!(10)));
    assert_eq!(first.session.status.as_ref().map(|s| s.text.as_str()), Some("글자 5 / 10 (50%)"));
    assert!(first.session.notices.is_empty());
    // 다음 실행: 목표를 비우면 기억해 둔 것
    let mut s = session(Some(&path), text, &[]);
    s.storage = first.session.storage.clone();
    let again = run("word-goal", s, json!({}));
    assert_eq!(again.result, json!({ "chars": 5, "goal": 10, "percent": 50, "remembered": true }));
    assert!(!again.session.storage_changed, "읽기만 했다");
    // 기억이 없으면 2,000자, 목표에 닿으면 알림
    let none = run("word-goal", session(Some(&path), text, &[]), json!({}));
    assert_eq!((none.result["goal"].clone(), none.result["percent"].clone()), (json!(2000), json!(0)));
    let reached = run("word-goal", session(Some(&path), text, &[]), json!({ "goal": 5 }));
    assert_eq!(reached.session.notices.len(), 1);
    assert_eq!(reached.session.notices[0].level, "success");
    // 권한 배지용: sc.storage 를 쓰므로 storage 범주가 붙는다
    assert!(plugin("word-goal").1.permissions.iter().any(|p| p == "storage"));
}

/// 「자주 틀리는 표현」은 자료 묶음으로 설치한 교정표(`lumimd.corrections.get`)도 쓴다. 자기 표에 있는 표현은 자기 표가 이긴다.
#[test]
fn ko_typos_uses_installed_correction_tables() {
    let mut s = session(None, "컨텐츠 메세지를 몇일 뒤에.\n", &[]);
    s.corrections = vec![crate::pack::CorrectionTable {
        name: "외래어".into(),
        pairs: vec![("컨텐츠".into(), "콘텐츠".into()), ("메세지".into(), "메시지".into()), ("몇일".into(), "몇 일".into())],
    }];
    let out = run("ko-typos", s, json!({ "mode": "fix" }));
    assert_eq!(out.result, json!({ "changed": 3 }));
    assert_eq!(out.session.docs[0].text, "콘텐츠 메시지를 며칠 뒤에.\n");
}

/// 기본 표에 맞춤법 확장·외래어 표기가 합쳐져 있다(설치한 교정표 없이도 동작, 2026-11-14).
#[test]
fn ko_typos_builtin_table_includes_spelling_and_loanwords() {
    let out = run("ko-typos", session(None, "컨텐츠 메세지 악세사리, 설레임.\n", &[]), json!({ "mode": "fix" }));
    assert_eq!(out.result, json!({ "changed": 4 }));
    assert_eq!(out.session.docs[0].text, "콘텐츠 메시지 액세서리, 설렘.\n");
}
