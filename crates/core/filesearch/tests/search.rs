//! 임시 폴더로 이름 찾기·내용 찾기를 시험한다(한도·취소·인코딩·이진·.gitignore·정규식/글자 그대로·한글·막은 경로).

use std::path::{Path, PathBuf};

use lumi_filesearch::*;

fn write(root: &Path, rel: &str, bytes: &[u8]) -> PathBuf {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, bytes).unwrap();
    p
}

fn tree() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    write(r, "src/Query.sql", "select * from 주문 where id = 1;\nSELECT a.b FROM t;\n".as_bytes());
    write(r, "src/run.js", b"const x = db.select('select 1');\n// a.b(c)\n");
    write(r, "docs/readme.md", "# 한글 문서\n주문 목록을 찾는다\n".as_bytes());
    write(r, "bin/data.bin", &[0, 1, 2, b's', b'e', b'l', b'e', b'c', b't', 0]);
    write(r, ".hidden/secret.sql", b"select hidden;\n");
    write(r, "build/out.sql", b"select built;\n");
    write(r, ".gitignore", b"build/\n");
    d
}

fn req(root: &Path, mode: Mode, query: &str) -> Request {
    Request { roots: vec![root.to_path_buf()], query: query.into(), mode, ..Default::default() }
}

fn names(r: &Request) -> (Vec<String>, Summary) {
    let gens = Generations::new();
    let mut out = Vec::new();
    let s = run(r, &gens.next(), &mut |ev| {
        if let Event::Names(v) = ev {
            out.extend(v.into_iter().map(|h| h.name));
        }
    });
    out.sort();
    (out, s)
}

fn files(r: &Request) -> (Vec<FileHit>, Summary) {
    let gens = Generations::new();
    let mut out = Vec::new();
    let s = run(r, &gens.next(), &mut |ev| {
        if let Event::Files(v) = ev {
            out.extend(v);
        }
    });
    out.sort_by(|a, b| a.path.cmp(&b.path));
    (out, s)
}

fn file_names(v: &[FileHit]) -> Vec<String> {
    v.iter().map(|f| f.path.file_name().unwrap().to_string_lossy().into_owned()).collect()
}

#[test]
fn name_search_substring_mask_regex_word() {
    let d = tree();
    let (n, s) = names(&req(d.path(), Mode::Name, "query"));
    assert_eq!(n, vec!["Query.sql"], "대소문자 무시 부분 일치");
    assert_eq!(s.stop, Stop::Finished);
    let mut r = req(d.path(), Mode::Name, "query");
    r.options.case_sensitive = true;
    assert!(names(&r).0.is_empty());
    let (n, _) = names(&req(d.path(), Mode::Name, "*.SQL;*.js"));
    assert_eq!(n, vec!["Query.sql", "run.js"], "마스크(숨김·.gitignore 제외)");
    let mut r = req(d.path(), Mode::Name, r"^r\w+\.(md|js)$");
    r.options.regex = true;
    assert_eq!(names(&r).0, vec!["readme.md", "run.js"]);
    let mut r = req(d.path(), Mode::Name, "src");
    r.options.whole_word = true;
    assert_eq!(names(&r).0, vec!["src"], "폴더도 결과");
    // 이름 범위
    let gens = Generations::new();
    let mut hit = None;
    run(&req(d.path(), Mode::Name, "ADM"), &gens.next(), &mut |ev| {
        if let Event::Names(v) = ev {
            hit = v.into_iter().next();
        }
    });
    let hit = hit.unwrap();
    assert_eq!(hit.name_range, Some(2..5));
    assert!(!hit.dir && hit.size > 0 && hit.modified.is_some());
}

#[test]
fn hidden_and_gitignore_options() {
    let d = tree();
    let mut r = req(d.path(), Mode::Name, "*.sql");
    assert_eq!(names(&r).0, vec!["Query.sql"]);
    r.options.hidden = true;
    assert_eq!(names(&r).0, vec!["Query.sql", "secret.sql"]);
    r.options.respect_gitignore = false;
    assert_eq!(names(&r).0, vec!["Query.sql", "out.sql", "secret.sql"]);
    // 포함·제외
    let mut r = req(d.path(), Mode::Content, "select");
    r.options.include = "*.sql; *.js".into();
    r.options.exclude = "src/run.js".into();
    assert_eq!(file_names(&files(&r).0), vec!["Query.sql"]);
}

#[test]
fn content_search_korean_literal_and_ranges() {
    let d = tree();
    let (f, s) = files(&req(d.path(), Mode::Content, "주문"));
    assert_eq!(file_names(&f), vec!["readme.md", "Query.sql"]);
    assert_eq!(s.progress.files, 2);
    assert_eq!(s.progress.matches, 2);
    let q = f.iter().find(|h| h.path.ends_with("Query.sql")).unwrap();
    let l = &q.lines[0];
    assert_eq!(l.line, 1);
    assert_eq!(l.column, 15, "열 = 글자 수");
    assert_eq!(&l.preview[l.ranges[0].clone()], "주문");
    // 정규식 특수 문자는 글자 그대로(기본)
    let (f, _) = files(&req(d.path(), Mode::Content, "a.b("));
    assert_eq!(file_names(&f), vec!["run.js"]);
    let r = req(d.path(), Mode::Content, "a.b");
    let (f, _) = files(&r);
    assert_eq!(file_names(&f), vec!["Query.sql", "run.js"]);
    let mut r = req(d.path(), Mode::Content, "SELECT");
    r.options.case_sensitive = true;
    assert_eq!(file_names(&files(&r).0), vec!["Query.sql"], "대소문자 구분");
    // 정규식·낱말
    let mut r = req(d.path(), Mode::Content, r"select\s+\d");
    r.options.regex = true;
    assert_eq!(file_names(&files(&r).0), vec!["run.js"]);
    let mut r = req(d.path(), Mode::Content, "sel");
    r.options.whole_word = true;
    assert!(files(&r).0.is_empty());
    // 한 줄 여러 일치
    let mut r = req(d.path(), Mode::Content, "select");
    r.options.include = "*.js".into();
    let (f, s) = files(&r);
    assert_eq!(f[0].lines[0].line_ranges.len(), 2);
    assert_eq!(s.progress.matches, 2);
    let mut bad = req(d.path(), Mode::Content, "(");
    bad.options.regex = true;
    assert!(matches!(check(&bad), Err(QueryError::BadRegex(_))));
    assert!(matches!(check(&req(d.path(), Mode::Content, "")), Err(QueryError::Empty)));
}

#[test]
fn encodings_binary_and_size() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("첫 줄\r\n고객 이름\r\n".encode_utf16().flat_map(|u| u.to_le_bytes())).collect();
    write(r, "u16.txt", &utf16);
    let (cp, _, _) = encoding_rs::EUC_KR.encode("둘째\n고객 번호\n");
    write(r, "cp949.txt", &cp);
    write(r, "bom.txt", "\u{feff}고객\n".as_bytes());
    write(r, "bin.dat", b"\0\0\0\xEA\xB3\xA0\xEA\xB0\x9D");
    write(r, "big.txt", &vec![b'x'; 2048]);
    let mut q = req(r, Mode::Content, "고객");
    let (f, s) = files(&q);
    let enc: Vec<(String, TextEncoding, u64)> = f.iter().map(|h| (h.path.file_name().unwrap().to_string_lossy().into_owned(), h.encoding, h.lines[0].line)).collect();
    assert_eq!(
        enc,
        vec![
            ("bom.txt".into(), TextEncoding::Utf8Bom, 1),
            ("cp949.txt".into(), TextEncoding::Cp949, 2),
            ("u16.txt".into(), TextEncoding::Utf16Le, 2),
        ]
    );
    assert_eq!(s.progress.skipped, 1, "이진 하나 건너뜀");
    q.query = "xxx".into();
    q.options.max_file_bytes = 1024;
    let (f, s) = files(&q);
    assert!(f.is_empty());
    assert_eq!(s.progress.skipped, 2, "너무 큰 파일도 건너뜀");
}

#[test]
fn limits_stop_while_walking() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..300 {
        write(d.path(), &format!("d{}/f{i:03}.txt", i % 7), b"hit hit hit\nmiss\nhit\n");
    }
    let mut r = req(d.path(), Mode::Name, "f");
    r.limits.max_files = 10;
    let (n, s) = names(&r);
    assert_eq!(n.len(), 10);
    assert_eq!(s.stop, Stop::Limit);
    assert!(s.progress.scanned < 100, "보면서 세어 일찍 멈춘다: {}", s.progress.scanned);
    let mut r = req(d.path(), Mode::Content, "hit");
    r.limits.max_matches = 10;
    let (f, s) = files(&r);
    assert_eq!(s.stop, Stop::Limit);
    assert_eq!(s.progress.matches, 10);
    assert_eq!(f.iter().map(FileHit::match_count).sum::<usize>(), 10);
    let mut r = req(d.path(), Mode::Content, "hit");
    r.limits.max_files = 3;
    let (f, s) = files(&r);
    assert_eq!((f.len(), s.stop), (3, Stop::Limit));
}

#[test]
fn cancel_and_generation() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..2000 {
        write(d.path(), &format!("a/b{}/f{i}.txt", i % 20), b"needle\n");
    }
    let gens = Generations::new();
    let t1 = gens.next();
    // 첫 묶음을 받으면 새 찾기를 시작한다 → 옛 찾기는 다음 항목에서 취소로 끝난다
    let mut started = None;
    let s = run(&req(d.path(), Mode::Content, "needle"), &t1, &mut |ev| {
        if started.is_none() && matches!(ev, Event::Files(_)) {
            started = Some(gens.next());
        }
    });
    let t2 = started.unwrap();
    assert!(t1.is_cancelled() && !t2.is_cancelled());
    assert!(!gens.is_current(t1.generation()) && gens.is_current(t2.generation()));
    assert_eq!(s.stop, Stop::Cancelled);
    assert!(s.progress.files < 2000);
    // 별도 스레드: 사건이 채널로 오고 끝에 Done
    let rx = spawn(req(d.path(), Mode::Name, "f1"), gens.next()).unwrap();
    let evs: Vec<Event> = rx.into_iter().collect();
    assert!(matches!(evs.last(), Some(Event::Done(Summary { stop: Stop::Finished, .. }))));
    assert!(evs.iter().any(|e| matches!(e, Event::Names(_))));
    // 미리 취소한 표는 바로 끝난다
    let t = gens.next();
    gens.cancel();
    let s = run(&req(d.path(), Mode::Name, "f"), &t, &mut |_| {});
    assert_eq!(s.stop, Stop::Cancelled);
}

#[test]
fn blocked_paths_are_skipped_and_rejected_as_roots() {
    let d = tree();
    let blocked = dunce::canonicalize(d.path().join("docs")).unwrap();
    let mut r = req(d.path(), Mode::Content, "주문");
    r.blocked = vec![blocked.clone()];
    assert_eq!(file_names(&files(&r).0), vec!["Query.sql"]);
    let mut r = req(&d.path().join("docs"), Mode::Name, "readme");
    r.blocked = vec![blocked];
    assert!(matches!(check(&r), Err(QueryError::Blocked(_))));
    assert!(matches!(check(&req(&d.path().join("nope"), Mode::Name, "x")), Err(QueryError::NotDir(_))));
}

#[test]
fn nested_roots_are_searched_once() {
    let d = tree();
    let mut r = req(d.path(), Mode::Name, "Query");
    r.roots.push(d.path().join("src"));
    assert_eq!(names(&r).0, vec!["Query.sql"]);
}

#[cfg(windows)]
#[test]
fn junction_loops_are_not_followed() {
    let d = tree();
    let link = d.path().join("src").join("loop");
    let ok = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(d.path())
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !ok {
        return;
    }
    let (n, s) = names(&req(d.path(), Mode::Name, "Query"));
    assert_eq!(n, vec!["Query.sql"], "정션은 따라가지 않는다");
    assert_eq!(s.stop, Stop::Finished);
}

/// 여러 줄 정규식: 줄을 넘는 일치를 찾고 시작 줄에 보인다(CRLF·UTF-16 도), 정규식이 아니면 무시, 한도·`^` 줄마다.
#[test]
fn multiline_regex_spans_lines() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    write(r, "a.sql", "select a\nfrom 주문\nwhere x = 1;\nselect b\n  from t;\n".as_bytes());
    write(r, "crlf.sql", b"-- x\r\nselect c\r\nfrom u;\r\n");
    let mut u16 = vec![0xFF, 0xFE];
    "select d\nfrom v;\n".encode_utf16().for_each(|c| u16.extend_from_slice(&c.to_le_bytes()));
    write(r, "w.sql", &u16);
    write(r, "one.sql", b"select e from w;\n");

    let mut q = req(r, Mode::Content, r"select \w+\s+from");
    q.options.regex = true;
    // 줄 단위(기본)는 줄을 넘지 못한다
    assert_eq!(file_names(&files(&q).0), vec!["one.sql"]);
    q.options.multiline = true;
    let (f, s) = files(&q);
    assert_eq!(file_names(&f), vec!["a.sql", "crlf.sql", "one.sql", "w.sql"]);
    assert_eq!(s.progress.matches, 5);
    let a = &f[0];
    assert_eq!(a.lines.iter().map(|l| l.line).collect::<Vec<_>>(), [1, 4], "시작 줄");
    let l = &a.lines[0];
    assert_eq!(&l.preview[l.ranges[0].clone()], "select a", "그 줄 안 부분만 칠함");
    assert_eq!(l.line_ranges, [0..8]);
    let c = &f[1];
    assert_eq!((c.lines[0].line, c.lines[0].line_ranges.clone()), (2, vec![0..8]), "CRLF 줄 끝 앞에서 자름");
    assert_eq!(f[3].lines[0].line, 1);
    // 첫 일치의 끝 자리(줄, 그 줄 안 바이트): 열 때 끝까지 고른다. 한 줄 안 일치는 없음
    assert_eq!(a.lines.iter().map(|l| l.first_end).collect::<Vec<_>>(), [Some((2, 4)), Some((5, 6))]);
    assert_eq!(c.lines[0].first_end, Some((3, 4)), "CRLF 를 넘어도 다음 줄 바이트");
    assert_eq!(f[2].lines[0].first_end, None, "한 줄 안");

    // ^ 는 줄마다, 줄 끝에서 시작한 일치는 빈 범위(그 줄)
    let mut q = req(r, Mode::Content, r"^from \S+\n^where");
    q.options.regex = true;
    q.options.multiline = true;
    let (f, _) = files(&q);
    assert_eq!(file_names(&f), vec!["a.sql"]);
    assert_eq!(f[0].lines[0].line, 2);
    let mut q = req(r, Mode::Content, r";\n\s*select");
    q.options.regex = true;
    q.options.multiline = true;
    q.options.include = "a.sql".into();
    let (f, _) = files(&q);
    assert_eq!((f[0].lines[0].line, f[0].lines[0].column), (3, 12));
    let mut q = req(r, Mode::Content, r"\nselect");
    q.options.regex = true;
    q.options.multiline = true;
    q.options.include = "a.sql".into();
    let (f, _) = files(&q);
    assert_eq!(f[0].lines[0].line, 3, "줄 끝 문자에서 시작하면 그 줄");
    assert!(f[0].lines[0].ranges.is_empty());
    assert_eq!(f[0].lines[0].first_end, Some((4, 6)));

    // 정규식이 아니면 여러 줄을 무시(글자 그대로 한 줄)
    let mut q = req(r, Mode::Content, "select a");
    q.options.multiline = true;
    assert_eq!(file_names(&files(&q).0), vec!["a.sql"]);
    // 한도
    let mut q = req(r, Mode::Content, r"select\s+\w+\s+from");
    q.options.regex = true;
    q.options.multiline = true;
    q.limits.max_matches = 2;
    let (_, s) = files(&q);
    assert_eq!(s.progress.matches, 2);
    assert_eq!(s.stop, Stop::Limit);
}

/// [측정] 한 스레드 대 여러 스레드(`Options::threads`). 저장소의 큰 폴더(docs/·forks/)에서 이름·내용 찾기 시간을 견준다.
/// `cargo test -p lumi-filesearch --release --test search measure_threads -- --ignored --nocapture`
#[test]
#[ignore]
fn measure_threads() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    for (dir, mode, query) in [("docs", Mode::Content, "SQLite"), ("forks", Mode::Content, "fn "), ("forks", Mode::Content, "unsafe"), ("forks", Mode::Name, ".rs")] {
        let root = real_path(&repo.join(dir)).unwrap();
        let mut line = format!("{dir} {mode:?} {query:?}:");
        for threads in [1usize, 0] {
            let mut best = std::time::Duration::MAX;
            let mut last = None;
            for _ in 0..3 {
                let mut q = req(&root, mode, query);
                q.options.threads = threads;
                q.limits = Limits { max_files: usize::MAX, max_matches: usize::MAX };
                let s = run(&q, &Generations::new().next(), &mut |_| {});
                best = best.min(s.elapsed);
                last = Some(s.progress);
            }
            let p = last.unwrap();
            line += &format!(" threads={threads} {:.0} ms (본 항목 {}, 파일 {}, 일치 {});", best.as_secs_f64() * 1000.0, p.scanned, p.files, p.matches);
        }
        println!("{line}");
    }
}
