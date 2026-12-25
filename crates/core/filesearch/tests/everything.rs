//! 이름 찾기·내용 찾기(후보 좁히기)의 Everything 색인 길(docs/44): 가짜 Everything(늘) + 실제 Everything(돌고 있을 때만, 아니면 SKIP).
//! 핵심 단정: **같은 요청이면 훑기와 Everything 의 결과 집합이 같다**(색인에서 온 경로도 숨김·.gitignore·제외·막은 경로·링크·한도로 거른다),
//! Everything 이 빠뜨릴 수 있으면(제외 규칙·설정 모름·지켜보지 않는 볼륨) 훑는다.
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use lumi_everything::fake::{Behavior, Config, FakeEverything};
use lumi_everything::ipc::{self, RawItem};
use lumi_filesearch::*;

fn write(root: &Path, rel: &str, bytes: &[u8]) -> PathBuf {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, bytes).unwrap();
    p
}

fn tree(tag: &str) -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let r = dunce::canonicalize(d.path()).unwrap();
    for rel in [
        "src/Query.sql",
        "src/run.js",
        "src/deep/a/b/order_q.sql",
        "docs/readme.md",
        "docs/주문_query.md",
        ".hidden/secret_query.sql",
        "build/out_query.sql",
        "node_modules/m/query.js",
        "keep/blocked/query_blocked.sql",
        "sub/.gitignore",
        "sub/ignored_query.txt",
        "sub/kept_query.txt",
        ".git/query_in_git",
        "attr/hidden_attr_query.sql",
        // 포함 glob(*.sql)에 맞는 파일은 숨김·무시 규칙보다 먼저 살아난다(ignore 순회기 차례)
        ".dot_query.sql",
        "sub/ignored_query.sql",
        // 루트 .ignore 의 `!`가 더 깊은 .gitignore 보다 이긴다(.ignore → .gitignore 차례)
        "wl/x_query.txt",
        "wl/y_query.txt",
    ] {
        let rel = rel.replace("query", &format!("query{tag}"));
        write(&r, &rel, format!("{rel}\nselect query from t;\n").as_bytes());
    }
    write(&r, ".gitignore", b"build/\n");
    write(&r, "sub/.gitignore", format!("ignored_query{tag}.txt\nignored_query{tag}.sql\n").as_bytes());
    write(&r, "wl/.gitignore", format!("x_query{tag}.txt\ny_query{tag}.txt\n").as_bytes());
    write(&r, ".ignore", format!("!x_query{tag}.txt\n").as_bytes());
    // CP949 내용(인코딩은 내용 찾기 쪽 그대로 — Everything 은 후보만)
    let (cp949, _, _) = encoding_rs::EUC_KR.encode("-- 주문 query 조회\n");
    write(&r, &format!("src/cp949_query{tag}.sql"), &cp949);
    // 숨김 특성(점 이름 아님)
    let attr = r.join("attr");
    let ok = std::process::Command::new("attrib").arg("+h").arg(&attr).status().map(|s| s.success()).unwrap_or(false);
    assert!(ok, "attrib +h");
    // 접합점: 훑기는 따라 들어가지 않는다(색인이 그 아래 경로를 줘도 걸러야 한다)
    let ok = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(r.join("link")).arg(r.join("src")).output().map(|o| o.status.success()).unwrap_or(false);
    assert!(ok, "mklink /J");
    (d, r)
}

/// 루트 아래 모든 항목(숨김·무시 포함)을 Everything 응답 꼴로.
fn all_items(root: &Path) -> Vec<RawItem> {
    let root_s = root.display().to_string();
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).unwrap() {
            let e = e.unwrap();
            let is_dir = e.file_type().unwrap().is_dir();
            if is_dir {
                stack.push(e.path());
            }
            out.push(RawItem {
                flags: if is_dir { ipc::EVERYTHING_IPC_FOLDER } else { 0 },
                name: Some(e.file_name().to_string_lossy().into_owned()),
                // 루트 부분의 대소문자는 우리 루트와 다를 수 있다(드라이브 글자 등) — 대문자로 줘도 같은 결과여야 한다.
                // 그 아래 조각은 색인이 디스크 대소문자를 그대로 가진다
                path: Some(format!("{}{}", root_s.to_uppercase(), &dir.display().to_string()[root_s.len()..])),
                ..RawItem::default()
            });
        }
    }
    out
}

fn fake_for(root: &Path, extra: Vec<RawItem>) -> FakeEverything {
    let root = root.to_path_buf();
    FakeEverything::start(Config::reply(move |_, text| {
        if text.starts_with("parent:") {
            return vec![RawItem {
                flags: ipc::EVERYTHING_IPC_FOLDER,
                name: Some(root.file_name().unwrap().to_string_lossy().into_owned()),
                path: Some(root.parent().unwrap().display().to_string()),
                ..RawItem::default()
            }];
        }
        let mut v = all_items(&root);
        v.extend(extra.iter().cloned());
        // 접합점 아래 경로(디스크에는 접합점을 거쳐 있다 — 훑기는 들어가지 않으므로 걸러야 한다)
        v.push(RawItem { name: Some("Query.sql".into()), path: Some(root.join("link").display().to_string()), ..RawItem::default() });
        v
    }))
}

type Found = Vec<(String, bool)>;

fn run_names(r: &Request) -> (Found, Summary) {
    let gens = Generations::new();
    let mut out = Vec::new();
    let s = run(r, &gens.next(), &mut |ev| {
        if let Event::Names(v) = ev {
            out.extend(v.into_iter().map(|h| (h.path.display().to_string().to_lowercase(), h.dir)));
        }
    });
    out.sort();
    (out, s)
}

fn req(root: &Path, query: &str) -> Request {
    Request { roots: vec![root.to_path_buf()], query: query.into(), mode: Mode::Name, blocked: vec![root.join("keep").join("blocked")], ..Default::default() }
}

fn both(r: &Request, client: &lumi_everything::Client) -> (Found, Found, Summary) {
    let walk = run_names(r);
    let mut e = r.clone();
    e.options.name_index = NameIndex::Everything;
    e.everything = Some(client.clone());
    let (ev, s) = run_names(&e);
    (walk.0, ev, s)
}

#[test]
fn fake_everything_results_match_walking_under_every_option() {
    let (_d, root) = tree("");
    // 디스크에 없는 항목·루트 밖 항목도 섞는다(낡은 색인)
    let extra = vec![
        RawItem { name: Some("gone_query.sql".into()), path: Some(root.join("src").display().to_string()), ..RawItem::default() },
        RawItem { name: Some("outside_query.sql".into()), path: Some(root.parent().unwrap().display().to_string()), ..RawItem::default() },
    ];
    let fake = fake_for(&root, extra);
    let client = fake.client();
    type Variant = Box<dyn Fn(&mut Request)>;
    let variants: Vec<Variant> = vec![
        Box::new(|_| {}),
        Box::new(|r| r.options.hidden = true),
        Box::new(|r| r.options.respect_gitignore = false),
        Box::new(|r| {
            r.options.hidden = true;
            r.options.respect_gitignore = false;
        }),
        Box::new(|r| r.options.exclude = "node_modules; docs".into()),
        Box::new(|r| r.options.include = "*.sql".into()),
        Box::new(|r| r.options.case_sensitive = true),
        Box::new(|r| r.options.whole_word = true),
        Box::new(|r| r.options.max_depth = 2),
    ];
    for (i, f) in variants.iter().enumerate() {
        for q in ["query", "QUERY", "*.sql;*.md", "a", "deep"] {
            let mut r = req(&root, q);
            f(&mut r);
            let (walk, ev, s) = both(&r, &client);
            assert_eq!(walk, ev, "변형 {i}, 글 {q:?}");
            assert_eq!(s.index, IndexUsed::Everything, "변형 {i}, 글 {q:?}");
            assert_eq!(s.stop, Stop::Finished);
        }
    }
    // 처음 질의는 루트 확인(parent: wfn:), 다음은 루트 아래로 좁힌 따옴표 낱말
    let seen = fake.seen();
    assert!(seen.iter().any(|(_, t)| t.starts_with("parent:\"") && t.contains(" wfn:\"")));
    assert!(seen.iter().any(|(_, t)| t.ends_with(" \"query\"") && t.starts_with(&format!("\"{}\\", root.display()))));
    assert!(seen.iter().any(|(_, t)| t.ends_with(" <\"*.sql\"|\"*.md\">")));
}

#[test]
fn fake_everything_limit_and_paging() {
    let (_d, root) = tree("");
    // 후보가 쪽(1,000)을 넘게: 가짜 항목 2,500개(디스크에 없음 → 걸러짐) 뒤에 진짜
    let mut extra: Vec<RawItem> = (0..2_500).map(|i| RawItem { name: Some(format!("x{i}_query")), path: Some(root.display().to_string()), ..RawItem::default() }).collect();
    extra.reverse();
    let fake = fake_for(&root, Vec::new());
    let fake2 = {
        let root2 = root.clone();
        FakeEverything::start(Config::reply(move |_, text| {
            if text.starts_with("parent:") {
                return vec![RawItem {
                    flags: ipc::EVERYTHING_IPC_FOLDER,
                    name: Some(root2.file_name().unwrap().to_string_lossy().into_owned()),
                    path: Some(root2.parent().unwrap().display().to_string()),
                    ..RawItem::default()
                }];
            }
            let mut v = extra.clone();
            v.extend(all_items(&root2));
            v
        }))
    };
    let r = req(&root, "query");
    let (walk, ev, s) = both(&r, &fake2.client());
    assert_eq!(walk, ev);
    assert_eq!(s.progress.scanned as usize, 2_500 + all_items(&root).len());
    assert!(fake2.seen().iter().any(|(h, _)| h.offset == 2_000), "쪽 나누기");
    // 결과 한도
    let mut r = req(&root, "query");
    r.limits.max_files = 2;
    let (_, ev, s) = both(&r, &fake.client());
    assert_eq!(ev.len(), 2);
    assert_eq!(s.stop, Stop::Limit);
    assert_eq!(s.index, IndexUsed::Everything);
}

#[test]
fn falls_back_to_walking_with_a_reason() {
    let (_d, root) = tree("");
    let base = req(&root, "query");
    let expect = run_names(&base).0;
    let check = |client: lumi_everything::Client, r: &Request, why: Fallback| {
        let mut e = r.clone();
        e.options.name_index = NameIndex::Everything;
        e.everything = Some(client);
        let (got, s) = run_names(&e);
        assert_eq!(got, run_names(r).0);
        assert_eq!(s.index, IndexUsed::Fallback(why));
    };
    check(lumi_everything::Client::with_window_classes(vec!["LumiNoSuchClass".into()]), &base, Fallback::NotRunning);
    let loading = FakeEverything::start(Config { db_loaded: false, ..Config::reply(|_, _| Vec::new()) });
    check(loading.client(), &base, Fallback::Loading);
    let fake = fake_for(&root, Vec::new());
    let mut rx = base.clone();
    rx.options.regex = true;
    check(fake.client(), &rx, Fallback::Query);
    let not_indexed = FakeEverything::start(Config::reply(|_, _| Vec::new()));
    check(not_indexed.client(), &base, Fallback::NotIndexed);
    let reject = FakeEverything::start(Config { behavior: Behavior::Reject, db_loaded: true, indexed_drives: vec![] });
    check(reject.client(), &base, Fallback::Failed);
    // 루트 둘: 하나는 색인, 하나는 아님 → 섞음
    let (_d2, other) = tree("");
    let mut two = base.clone();
    two.roots.push(other.clone());
    let mut e = two.clone();
    e.options.name_index = NameIndex::Everything;
    e.everything = Some(fake.client());
    let (got, s) = run_names(&e);
    assert_eq!(got, run_names(&two).0);
    assert_eq!(s.index, IndexUsed::Mixed(Fallback::NotIndexed));
    assert!(!expect.is_empty());
}

// ── 내용 찾기: Everything 으로 후보 파일 좁히기 ──

/// 가짜 Everything 의 색인 설정 파일(제외 규칙 없음, 루트 드라이브는 지켜보는 NTFS 볼륨). `extra` 줄이 앞 값을 덮는다.
fn ini(dir: &Path, root: &Path, extra: &str) -> PathBuf {
    let drive = root.to_string_lossy().chars().next().unwrap();
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let p = dir.join(format!("Everything-{}.ini", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let text = format!(
        "[Everything]\nexclude_list_enabled=1\nexclude_hidden_files_and_folders=0\nexclude_system_files_and_folders=0\ninclude_only_files=\nexclude_files=\n\
ntfs_volume_paths=\"{drive}:\"\nntfs_volume_includes=1\nntfs_volume_monitors=1\nntfs_volume_include_onlys=\"\"\nexclude_folders=\n{extra}"
    );
    std::fs::write(&p, text).unwrap();
    p
}

type Lines = Vec<(String, Vec<u64>)>;

fn run_content(r: &Request) -> (Lines, Summary) {
    let gens = Generations::new();
    let mut out = Vec::new();
    let s = run(r, &gens.next(), &mut |ev| {
        if let Event::Files(v) = ev {
            out.extend(v.into_iter().map(|h| (h.path.display().to_string().to_lowercase(), h.lines.iter().map(|l| l.line).collect())));
        }
    });
    out.sort();
    (out, s)
}

fn content_req(root: &Path, query: &str) -> Request {
    Request { mode: Mode::Content, ..req(root, query) }
}

fn content_both(r: &Request, client: &lumi_everything::Client) -> (Lines, Lines, Summary) {
    let walk = run_content(r);
    assert_eq!(walk.1.index, IndexUsed::Walk);
    let mut e = r.clone();
    e.options.name_index = NameIndex::Everything;
    e.everything = Some(client.clone());
    let (ev, s) = run_content(&e);
    (walk.0, ev, s)
}

#[test]
fn content_candidates_from_fake_everything_match_walking_under_every_option() {
    let (_d, root) = tree("");
    let cfg = tempfile::tempdir().unwrap();
    let extra = vec![RawItem { name: Some("gone_query.sql".into()), path: Some(root.join("src").display().to_string()), ..RawItem::default() }];
    let fake = fake_for(&root, extra);
    let client = fake.client().with_settings_file(ini(cfg.path(), &root, ""));
    type Variant = Box<dyn Fn(&mut Request)>;
    let variants: Vec<Variant> = vec![
        Box::new(|_| {}),
        Box::new(|r| r.options.hidden = true),
        Box::new(|r| r.options.respect_gitignore = false),
        Box::new(|r| {
            r.options.hidden = true;
            r.options.respect_gitignore = false;
        }),
        Box::new(|r| r.options.exclude = "node_modules; docs".into()),
        Box::new(|r| r.options.include = "*.sql".into()),
        Box::new(|r| r.options.include = "*.SQL; *.md".into()),
        Box::new(|r| r.options.include = "src/**".into()),
        Box::new(|r| r.options.case_sensitive = true),
        Box::new(|r| r.options.whole_word = true),
        Box::new(|r| r.options.max_depth = 2),
        Box::new(|r| r.options.threads = 1),
    ];
    for (i, f) in variants.iter().enumerate() {
        for q in ["query", "SELECT", "주문", "src/"] {
            let mut r = content_req(&root, q);
            f(&mut r);
            let (walk, ev, s) = content_both(&r, &client);
            assert_eq!(walk, ev, "변형 {i}, 글 {q:?}");
            assert_eq!(s.index, IndexUsed::Everything, "변형 {i}, 글 {q:?}");
            assert_eq!(s.stop, Stop::Finished);
        }
    }
    // 같은 결과가 실제로 Everything 후보에서 왔다: 루트 아래 파일만(`file:`), 단순 마스크 포함 glob 은 질의에 싣는다
    let seen = fake.seen();
    let rt = format!("\"{}\\\"", root.display());
    assert!(seen.iter().any(|(_, t)| t == &format!("{rt} file:")), "{seen:?}");
    assert!(seen.iter().any(|(_, t)| t == &format!("{rt} file: \"*.sql\"")));
    assert!(seen.iter().any(|(_, t)| t == &format!("{rt} file: <\"*.SQL\"|\"*.md\">")));
    // 한글 CP949 파일도 같은 비교기로 읽었다
    let (_, ev, _) = content_both(&content_req(&root, "주문"), &client);
    assert!(ev.iter().any(|(p, _)| p.ends_with("cp949_query.sql")), "{ev:?}");
    // 결과 한도도 같다
    let mut r = content_req(&root, "query");
    r.limits.max_files = 2;
    let (_, ev, s) = content_both(&r, &client);
    assert_eq!((ev.len(), s.stop), (2, Stop::Limit));
}

#[test]
fn content_falls_back_to_walking_when_everything_may_miss_files() {
    let (_d, root) = tree("");
    let cfg = tempfile::tempdir().unwrap();
    let fake = fake_for(&root, Vec::new());
    let base = content_req(&root, "query");
    let expect = run_content(&base).0;
    assert!(expect.len() > 5);
    let check = |client: lumi_everything::Client, r: &Request, want: IndexUsed| {
        let mut e = r.clone();
        e.options.name_index = NameIndex::Everything;
        e.everything = Some(client);
        let (got, s) = run_content(&e);
        assert_eq!(got, run_content(r).0, "{want:?}");
        assert_eq!(s.index, want);
    };
    let fb = IndexUsed::Fallback;
    check(lumi_everything::Client::with_window_classes(vec!["LumiNoSuchClass".into()]), &base, fb(Fallback::NotRunning));
    // 설정 파일을 모름(가짜 창의 프로세스 = 이 시험 실행 파일, 옆에 Everything.ini 없음) → 제외 규칙을 모르니 훑기
    check(fake.client(), &base, fb(Fallback::Settings));
    let with = |extra: &str| fake.client().with_settings_file(ini(cfg.path(), &root, extra));
    // 루트 아래 제외 폴더(가짜는 그 아래도 주지만, 실제 Everything 은 주지 않는다 — 훑어야 빠짐이 없다)
    let sub = root.join("src").display().to_string().replace('\\', "\\\\");
    check(with(&format!("exclude_folders=\"{sub}\"\n")), &base, fb(Fallback::Excluded));
    check(with("exclude_folders=\"*\\\\node_modules\"\n"), &base, fb(Fallback::Excluded));
    check(with("exclude_hidden_files_and_folders=1\n"), &base, fb(Fallback::Excluded));
    check(with("exclude_system_files_and_folders=1\n"), &base, fb(Fallback::Excluded));
    check(with("exclude_files=\"*.md\"\n"), &base, fb(Fallback::Excluded));
    check(with("include_only_files=\"*.sql\"\n"), &base, fb(Fallback::Excluded));
    check(with("ntfs_volume_include_onlys=\"C:\\\\only\"\n"), &base, fb(Fallback::Excluded));
    // 루트 드라이브가 NTFS 목록에 없음(폴더 색인·ReFS) · 지켜보지 않음(낡음) · 색인에서 뺌
    check(with("ntfs_volume_paths=\"Q:\"\n"), &base, fb(Fallback::NotIndexed));
    check(with("ntfs_volume_monitors=0\n"), &base, fb(Fallback::NotIndexed));
    check(with("ntfs_volume_includes=0\n"), &base, fb(Fallback::NotIndexed));
    let no_drives = FakeEverything::start(Config { indexed_drives: vec![], ..Config::reply(|_, _| Vec::new()) });
    check(no_drives.client().with_settings_file(ini(cfg.path(), &root, "")), &base, fb(Fallback::NotIndexed));
    // 겹치지 않는 제외 폴더는 괜찮다
    check(with("exclude_folders=\"C:\\\\Windows\"\n"), &base, IndexUsed::Everything);
    // 질의 실패
    let reject = FakeEverything::start(Config { behavior: Behavior::Reject, db_loaded: true, indexed_drives: (0..26).collect() });
    check(reject.client().with_settings_file(ini(cfg.path(), &root, "")), &base, fb(Fallback::Failed));
    // 후보가 너무 많음
    let big = {
        let root = root.clone();
        FakeEverything::start(Config::reply(move |_, _| {
            (0..=index::MAX_CANDIDATES).map(|i| RawItem { name: Some(format!("f{i}")), path: Some(root.display().to_string()), ..RawItem::default() }).collect()
        }))
    };
    check(big.client().with_settings_file(ini(cfg.path(), &root, "")), &base, fb(Fallback::Large));
    // 루트 둘: 하나는 제외 규칙에 걸리고 하나는 Everything → 섞음
    let (_d2, other) = tree("");
    let mut two = base.clone();
    two.roots.push(other.clone());
    let other_s = other.display().to_string().replace('\\', "\\\\");
    check(with(&format!("exclude_folders=\"{other_s}\\\\docs\"\n")), &two, IndexUsed::Mixed(Fallback::Excluded));
}

/// 이름 찾기도 설정 파일을 읽었으면 루트와 겹치는 제외 규칙을 알아채고 훑는다(못 읽으면 예전처럼 Everything — 옵션을 켠 사용자의 근사).
#[test]
fn name_search_notices_everything_exclusions() {
    let (_d, root) = tree("");
    let cfg = tempfile::tempdir().unwrap();
    let fake = fake_for(&root, Vec::new());
    let r = req(&root, "query");
    let sub = root.join("docs").display().to_string().replace('\\', "\\\\");
    let (walk, ev, s) = both(&r, &fake.client().with_settings_file(ini(cfg.path(), &root, &format!("exclude_folders=\"{sub}\"\n"))));
    assert_eq!(walk, ev);
    assert_eq!(s.index, IndexUsed::Fallback(Fallback::Excluded));
    let (walk, ev, s) = both(&r, &fake.client().with_settings_file(ini(cfg.path(), &root, "")));
    assert_eq!(walk, ev);
    assert_eq!(s.index, IndexUsed::Everything);
}

#[test]
fn real_everything_matches_walking() {
    let client = lumi_everything::Client::new().with_timeout(Duration::from_secs(10));
    if !client.status().is_ready() {
        eprintln!("SKIP: Everything 이 준비되지 않음");
        return;
    }
    let tag = format!("lumiev{}", std::process::id());
    let (_d, root) = tree(&tag);
    // Everything 이 새 파일을 볼 때까지(USN 저널, 보통 1초 안)
    let probe = lumi_everything::Query { text: format!("\"{}\\\" \"kept_query{tag}\"", root.display()), max_results: Some(4), ..Default::default() };
    let t = Instant::now();
    loop {
        if client.search(&probe, &|| false).map(|r| !r.items.is_empty()).unwrap_or(false) {
            break;
        }
        if t.elapsed() > Duration::from_secs(15) {
            eprintln!("SKIP: 임시 폴더가 색인에 안 나타남({})", root.display());
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    std::thread::sleep(Duration::from_millis(500));
    for q in [format!("query{tag}"), "*.sql".to_string(), format!("order_query{tag}")] {
        for hidden in [false, true] {
            let mut r = req(&root, &q);
            r.options.hidden = hidden;
            let (walk, ev, s) = both(&r, &client);
            assert_eq!(walk, ev, "글 {q:?}, 숨김 {hidden}");
            assert_eq!(s.index, IndexUsed::Everything, "글 {q:?}");
        }
    }
    // 내용 찾기 후보: 실제 설정 파일을 읽고(제외 규칙이 겹치면 훑기) 결과는 늘 훑기와 같다
    for include in ["", "*.sql"] {
        let mut r = content_req(&root, &format!("query{tag}"));
        r.options.include = include.into();
        let (walk, ev, s) = content_both(&r, &client);
        eprintln!("내용 찾기(포함 {include:?}): {:?}, {} 파일", s.index, ev.len());
        assert_eq!(walk, ev, "포함 {include:?}");
        assert!(!ev.is_empty());
    }
}
