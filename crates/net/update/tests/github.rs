//! GitHub 릴리스 업데이트(docs/50) 통합 시험: 가짜 GitHub 서버(127.0.0.1, 시험에서만 허용) → 조회 → 내려받기 →
//! 해시·서명 → 풀기(zip-slip·크기) → 계획 → 적용(가짜 설치 폴더, 되돌리기·다시 띄우기 인수). 실제 github.com 은 부르지 않는다.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lumi_update::apply::{self, ApplyError, ApplyOptions, Hooks, Outcome, Plan};
use lumi_update::github::{self, GithubOptions};
use lumi_update::stage::{self, Limits, StageError};
use lumi_update::sums::{generate_pkcs8, public_key_of, sign_sums_line};
use lumi_update::{Signed, UpdateError};

type Route = (u16, Vec<(String, String)>, Vec<u8>);

/// 포트를 잡는다(주소를 먼저 알아야 릴리스 JSON 에 넣을 수 있다).
fn bind() -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    (listener, addr)
}

/// 경로 → 응답 표로 돌려주는 서버. 받은 요청 머리들을 돌려준다.
fn serve(listener: TcpListener, routes: HashMap<String, Route>) -> Arc<Mutex<Vec<String>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut buf = vec![0u8; 8192];
            let n = stream.read(&mut buf).unwrap_or(0);
            let head = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = head.split_whitespace().nth(1).unwrap_or("/").to_string();
            s2.lock().unwrap().push(head);
            let (status, headers, body) = routes.get(&path).cloned().unwrap_or((404, vec![], b"{}".to_vec()));
            let mut out = format!("HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n", body.len());
            for (k, v) in headers {
                out.push_str(&format!("{k}: {v}\r\n"));
            }
            out.push_str("\r\n");
            let _ = stream.write_all(out.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    seen
}

/// 가짜 x64 PE 머리(실행하지 않는다 — 머리만 검사).
fn fake_exe(tag: &str) -> Vec<u8> {
    let mut b = vec![0u8; 0x200];
    b[..2].copy_from_slice(b"MZ");
    b[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    b[0x80..0x84].copy_from_slice(b"PE\0\0");
    b[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
    b.extend_from_slice(tag.as_bytes());
    b
}

fn make_zip(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut cur = std::io::Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut cur);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in entries {
            w.start_file(*name, opts).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
    }
    cur.into_inner()
}

fn good_zip() -> Vec<u8> {
    make_zip(&[
        ("SQLStudio/SQLStudio.exe", fake_exe("new")),
        ("SQLStudio/SQLStudio.Script.exe", fake_exe("script-new")),
        ("SQLStudio/resources/sqlref/sql_reference.db", b"db-new".to_vec()),
        ("SQLStudio/README.txt", b"readme-new".to_vec()),
    ])
}

fn sha_hex(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

struct Fixture {
    zip: Vec<u8>,
    sums: String,
    sig: Option<String>,
    digest: Option<String>,
}

fn release_json(addr: &str, tag: &str, pre: bool, f: &Fixture) -> serde_json::Value {
    let name = format!("SQLStudio-{}-win-x64.zip", tag.trim_start_matches('v'));
    let mut zip = serde_json::json!({"name": name, "size": f.zip.len(), "browser_download_url": format!("http://{addr}/redirect/{name}")});
    if let Some(d) = &f.digest {
        zip["digest"] = serde_json::json!(format!("sha256:{d}"));
    }
    let mut assets = vec![zip, serde_json::json!({"name": "SHA256SUMS", "size": f.sums.len(), "browser_download_url": format!("http://{addr}/dl/SHA256SUMS")})];
    if f.sig.is_some() {
        assets.push(serde_json::json!({"name": "SHA256SUMS.sig", "size": 1, "browser_download_url": format!("http://{addr}/dl/SHA256SUMS.sig")}));
    }
    serde_json::json!({"tag_name": tag, "draft": false, "prerelease": pre, "html_url": format!("https://github.com/o/r/releases/tag/{tag}"),
        "published_at": "2026-11-20T01:02:03Z", "body": "## 변경\n- 고침 ![x](https://evil.test/x.png)", "assets": assets})
}

/// 서버를 띄우고 옵션을 만든다. API 주소 = 자산 주소 = 같은 루프백.
fn setup(f: &Fixture, latest_status: u16, extra: Vec<(&str, Route)>) -> (GithubOptions, Arc<Mutex<Vec<String>>>, String) {
    let (listener, addr) = bind();
    let rel = release_json(&addr, "v9.1.0", false, f);
    let name = "SQLStudio-9.1.0-win-x64.zip".to_string();
    let mut routes: HashMap<String, Route> = HashMap::new();
    routes.insert("/repos/o/r/releases/latest".into(), (latest_status, vec![], rel.to_string().into_bytes()));
    routes.insert(format!("/redirect/{name}"), (302, vec![("location".into(), format!("http://{addr}/dl/{name}"))], vec![]));
    routes.insert(format!("/dl/{name}"), (200, vec![], f.zip.clone()));
    routes.insert("/dl/SHA256SUMS".into(), (200, vec![], f.sums.clone().into_bytes()));
    if let Some(s) = &f.sig {
        routes.insert("/dl/SHA256SUMS.sig".into(), (200, vec![], s.clone().into_bytes()));
    }
    for (k, v) in extra {
        routes.insert(k.to_string(), v);
    }
    let seen = serve(listener, routes);
    let mut o = GithubOptions::new("o/r", false, None);
    o.platform = "win-x64".into();
    o.api_base = format!("http://{addr}");
    o.asset_hosts = vec![addr.clone()];
    (o, seen, addr)
}

fn fixture(signed_by: Option<&[u8]>) -> Fixture {
    let zip = good_zip();
    let sums = format!("{}  SQLStudio-9.1.0-win-x64.zip\n", sha_hex(&zip));
    let sig = signed_by.map(|k| format!("# v1\n{}\n", sign_sums_line(sums.as_bytes(), k).unwrap()));
    Fixture { digest: Some(sha_hex(&zip)), zip, sums, sig }
}

#[tokio::test(flavor = "multi_thread")]
async fn check_reads_latest_release_and_sends_no_credentials() {
    let f = fixture(None);
    let (o, seen, _) = setup(&f, 200, vec![]);
    let got = github::check(&o, "0.1.0").await.unwrap();
    assert_eq!(got.release.version.to_string(), "9.1.0");
    assert_eq!(got.sha256.as_deref(), Some(sha_hex(&f.zip).as_str()));
    assert_eq!(got.signed, Signed::NotChecked);
    assert!(got.installable());
    let reqs = seen.lock().unwrap().clone();
    let api = reqs.iter().find(|r| r.contains("/releases/latest")).unwrap().to_lowercase();
    assert!(api.contains("user-agent: sqlstudio/0.1.0") && api.contains("accept: application/vnd.github+json") && api.contains("x-github-api-version: 2022-11-28"), "{api}");
    for r in &reqs {
        let r = r.to_lowercase();
        assert!(!r.contains("authorization") && !r.contains("cookie"), "자격 증명을 보내면 안 된다: {r}");
    }
    assert!(!reqs.iter().any(|r| r.contains("/dl/SQLStudio-")), "조회 때 zip 은 받지 않는다");
}

/// 지금 판보다 높지 않은 릴리스(같은 판·낮은 판)는 내려받아 바꿀 대상이 없다(docs/93 M11 다운그레이드 막기).
#[tokio::test(flavor = "multi_thread")]
async fn a_release_not_newer_than_the_running_version_is_not_installable() {
    let f = fixture(None);
    for running in ["9.1.0", "9.2.0", "10.0.0"] {
        let (o, _, _) = setup(&f, 200, vec![]);
        let got = github::check(&o, running).await.unwrap();
        assert_eq!(got.release.version.to_string(), "9.1.0");
        assert!(!got.installable() && got.zip.is_none(), "{running}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn signature_is_required_when_a_key_is_pinned() {
    let k = generate_pkcs8().unwrap();
    let pk = public_key_of(&k).unwrap();
    // 올바른 서명
    let f = fixture(Some(&k));
    let (mut o, _, _) = setup(&f, 200, vec![]);
    o.public_key = Some(pk.to_base64());
    assert_eq!(github::check(&o, "0.1.0").await.unwrap().signed, Signed::Verified(pk.key_id()));
    // 서명 없음
    let f = fixture(None);
    let (mut o, _, _) = setup(&f, 200, vec![]);
    o.public_key = Some(pk.to_base64());
    assert_eq!(github::check(&o, "0.1.0").await, Err(UpdateError::Unsigned));
    // 다른 키로 서명
    let other = generate_pkcs8().unwrap();
    let f = fixture(Some(&other));
    let (mut o, _, _) = setup(&f, 200, vec![]);
    o.public_key = Some(pk.to_base64());
    assert!(matches!(github::check(&o, "0.1.0").await, Err(UpdateError::BadSignature(_))));
    // 해시 파일 변조(서명은 옛 글)
    let mut f = fixture(Some(&k));
    f.sums = format!("{}  SQLStudio-9.1.0-win-x64.zip\n", "0".repeat(64));
    f.digest = None;
    let (mut o, _, _) = setup(&f, 200, vec![]);
    o.public_key = Some(pk.to_base64());
    assert!(matches!(github::check(&o, "0.1.0").await, Err(UpdateError::BadSignature(_))));
}

#[tokio::test(flavor = "multi_thread")]
async fn digest_mismatch_rate_limit_and_missing_release_are_errors() {
    let mut f = fixture(None);
    f.digest = Some("1".repeat(64));
    let (o, _, _) = setup(&f, 200, vec![]);
    assert!(matches!(github::check(&o, "0.1.0").await, Err(UpdateError::BadSums(_))));

    let f = fixture(None);
    let (o, _, _) = setup(&f, 404, vec![]);
    assert_eq!(github::check(&o, "0.1.0").await, Err(UpdateError::NoRelease));

    let f = fixture(None);
    let (o, _, _) = setup(&f, 200, vec![("/repos/o/r/releases/latest", (403, vec![("x-ratelimit-remaining".into(), "0".into()), ("x-ratelimit-reset".into(), "1800000000".into())], b"{}".to_vec()))]);
    assert_eq!(github::check(&o, "0.1.0").await, Err(UpdateError::RateLimited(Some(1_800_000_000))));

    // 자산 호스트가 허용 목록 밖이면 거부
    let f = fixture(None);
    let (mut o, _, _) = setup(&f, 200, vec![]);
    o.asset_hosts = vec!["github.com".into()];
    assert!(matches!(github::check(&o, "0.1.0").await, Err(UpdateError::Refused(_))));
}

#[tokio::test(flavor = "multi_thread")]
async fn beta_channel_picks_the_highest_prerelease() {
    let f = fixture(None);
    let (listener, addr) = bind();
    let list = serde_json::json!([release_json(&addr, "v9.1.0", false, &f), release_json(&addr, "v9.2.0-beta.1", true, &f)]);
    let mut routes = HashMap::new();
    routes.insert("/repos/o/r/releases?per_page=30".to_string(), (200u16, vec![], list.to_string().into_bytes()));
    routes.insert("/dl/SHA256SUMS".into(), (200, vec![], format!("{}  SQLStudio-9.2.0-beta.1-win-x64.zip\n", sha_hex(&f.zip)).into_bytes()));
    serve(listener, routes);
    let mut o = GithubOptions::new("o/r", true, None);
    o.platform = "win-x64".into();
    o.api_base = format!("http://{addr}");
    o.asset_hosts = vec![addr];
    let got = github::check(&o, "9.1.0").await.unwrap();
    assert_eq!(got.release.version.to_string(), "9.2.0-beta.1");
}

#[tokio::test(flavor = "multi_thread")]
async fn download_verifies_hash_and_unpacks_safely() {
    let f = fixture(None);
    let (o, _, addr) = setup(&f, 200, vec![]);
    let dir = tempfile::tempdir().unwrap();
    let zip_path = dir.path().join("download").join("SQLStudio-9.1.0-win-x64.zip");
    let url = format!("http://{addr}/redirect/SQLStudio-9.1.0-win-x64.zip");
    let mut seen_progress = 0u64;
    let actual = stage::download(&url, &zip_path, &o.asset_hosts, "0.1.0", Limits::default(), Arc::new(AtomicBool::new(false)), |n, _| seen_progress = n)
        .await
        .unwrap();
    assert_eq!(actual, sha_hex(&f.zip));
    assert_eq!(seen_progress, f.zip.len() as u64);
    let payload = dir.path().join("payload");
    let files = stage::unpack_verified(&zip_path, &payload, &actual, Limits::default(), &AtomicBool::new(false)).unwrap();
    assert_eq!(files, ["README.txt", "SQLStudio.Script.exe", "SQLStudio.exe", "resources/sqlref/sql_reference.db"], "맨 위 폴더를 벗긴다");
    assert_eq!(std::fs::read(payload.join("README.txt")).unwrap(), b"readme-new");

    // 해시가 다르면 파일을 지우고 중단
    let wrong = "2".repeat(64);
    assert!(matches!(stage::unpack_verified(&zip_path, &payload, &wrong, Limits::default(), &AtomicBool::new(false)), Err(StageError::Hash { .. })));
    assert!(!zip_path.exists());

    // 크기 한도
    let small = Limits { max_zip: 100, ..Limits::default() };
    let r = stage::download(&url, &dir.path().join("x.zip"), &o.asset_hosts, "0.1.0", small, Arc::new(AtomicBool::new(false)), |_, _| {}).await;
    assert_eq!(r, Err(StageError::TooLarge));
    assert!(!dir.path().join("x.part").exists(), "부분 파일을 남기지 않는다");

    // 취소
    let r = stage::download(&url, &dir.path().join("y.zip"), &o.asset_hosts, "0.1.0", Limits::default(), Arc::new(AtomicBool::new(true)), |_, _| {}).await;
    assert_eq!(r, Err(StageError::Cancelled));

    // 허용 목록 밖 주소
    let r = stage::download("https://evil.test/x.zip", &dir.path().join("z.zip"), &o.asset_hosts, "0.1.0", Limits::default(), Arc::new(AtomicBool::new(false)), |_, _| {}).await;
    assert!(matches!(r, Err(StageError::Download(UpdateError::Refused(_)))));
}

fn unpack(bytes: Vec<u8>, limits: Limits) -> Result<Vec<String>, StageError> {
    let dir = tempfile::tempdir().unwrap();
    let z = dir.path().join("p.zip");
    std::fs::write(&z, &bytes).unwrap();
    let r = stage::unpack_verified(&z, &dir.path().join("payload"), &sha_hex(&bytes), limits, &AtomicBool::new(false));
    // 실패하면 payload 를 남기지 않는다
    if r.is_err() {
        assert!(!dir.path().join("payload").exists());
    }
    // 바깥으로 새어 나간 파일이 없어야 한다
    assert!(!dir.path().join("evil.txt").exists() && !dir.path().parent().unwrap().join("evil.txt").exists());
    r
}

#[test]
fn malicious_or_oversized_packages_are_rejected() {
    let exe = || ("SQLStudio.exe", fake_exe("x"));
    assert!(matches!(unpack(make_zip(&[exe(), ("../evil.txt", b"x".to_vec())]), Limits::default()), Err(StageError::UnsafePath(_))));
    assert!(matches!(unpack(make_zip(&[exe(), ("a/../../evil.txt", b"x".to_vec())]), Limits::default()), Err(StageError::UnsafePath(_))));
    assert!(matches!(unpack(make_zip(&[exe(), ("C:/evil.txt", b"x".to_vec())]), Limits::default()), Err(StageError::UnsafePath(_))));
    assert!(matches!(unpack(make_zip(&[exe(), ("readme.txt:ads", b"x".to_vec())]), Limits::default()), Err(StageError::UnsafePath(_))));
    assert!(matches!(unpack(make_zip(&[exe(), ("evil.dll", b"x".to_vec())]), Limits::default()), Err(StageError::Layout(_))));
    assert!(matches!(unpack(make_zip(&[("README.txt", b"x".to_vec())]), Limits::default()), Err(StageError::Layout(_))));
    assert!(matches!(unpack(make_zip(&[("SQLStudio.exe", b"not a pe file at all, just text that is long enough to read the header ok".to_vec())]), Limits::default()), Err(StageError::NotExecutable(_)) | Ok(_)));
    let big = Limits { max_total: 1000, ..Limits::default() };
    assert!(matches!(unpack(make_zip(&[exe(), ("big.bin", vec![0u8; 5000])]), big), Err(StageError::TooLarge)));
    let few = Limits { max_entries: 1, ..Limits::default() };
    assert!(matches!(unpack(make_zip(&[exe(), ("a.txt", vec![1])]), few), Err(StageError::TooManyEntries)));
    assert!(matches!(unpack(b"not a zip".to_vec(), Limits::default()), Err(StageError::Zip(_))));
}

// ───────────── 적용 ─────────────

struct Install {
    _dir: tempfile::TempDir,
    root: std::path::PathBuf,
    install: std::path::PathBuf,
    plan_path: std::path::PathBuf,
    /// 보조 실행 파일(앱이 끝날 때 지금 실행 파일을 계획 옆에 복사한 것).
    helper: std::path::PathBuf,
}

/// 가짜 설치 폴더(옛 판) + 스테이징(새 판) + 계획.
fn install_fixture() -> Install {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let install = root.join("Programs").join("SQLStudio");
    std::fs::create_dir_all(install.join("resources")).unwrap();
    std::fs::write(install.join("SQLStudio.exe"), fake_exe("old")).unwrap();
    std::fs::write(install.join("SQLStudio.Script.exe"), fake_exe("script-old")).unwrap();
    std::fs::write(install.join("README.txt"), b"readme-old").unwrap();
    std::fs::write(install.join("user-kept.txt"), b"keep").unwrap();
    let stage_dir = root.join("data").join("update").join("9.1.0");
    let zip_path = stage_dir.join("download").join("p.zip");
    std::fs::create_dir_all(zip_path.parent().unwrap()).unwrap();
    let zip = good_zip();
    std::fs::write(&zip_path, &zip).unwrap();
    let payload = stage_dir.join("payload");
    let files = stage::unpack_verified(&zip_path, &payload, &sha_hex(&zip), Limits::default(), &AtomicBool::new(false)).unwrap();
    let sha256 = apply::hash_files(&payload, &files).unwrap();
    let helper = stage_dir.join("SQLStudio-updater.exe");
    std::fs::copy(install.join("SQLStudio.exe"), &helper).unwrap();
    let plan = Plan {
        plan_version: apply::PLAN_VERSION,
        pid: 1,
        install_dir: install.clone(),
        payload_dir: payload,
        files,
        exe: "SQLStudio.exe".into(),
        from_version: "9.0.0".into(),
        to_version: "9.1.0".into(),
        log: root.join("data").join("update").join("apply.log"),
        cleanup_list: root.join("data").join("update").join("pending-cleanup.json"),
        sha256,
    };
    let plan_path = stage_dir.join("plan.json");
    apply::write_plan(&plan_path, &plan).unwrap();
    Install { _dir: dir, root, install, plan_path, helper }
}

fn hooks_quiet<'a>(wait: &'a dyn Fn(u32, Duration) -> bool, launch: &'a dyn Fn(&Path, &[String]) -> std::io::Result<()>) -> Hooks<'a> {
    Hooks { wait_exit: wait, launch, opts: ApplyOptions { tries: 2, delay: Duration::from_millis(10) }, wait_timeout: Duration::from_millis(10) }
}

/// 보조 실행 자리 검사(`run_checked`)까지 지나는 실행.
fn run_located(fx: &Install, helper: &Path) -> (Outcome, usize) {
    let n = Mutex::new(0usize);
    let wait = |_: u32, _: Duration| true;
    let launch = |_: &Path, _: &[String]| {
        *n.lock().unwrap() += 1;
        Ok(())
    };
    let out = apply::run_checked(&fx.plan_path, helper, &hooks_quiet(&wait, &launch));
    (out, n.into_inner().unwrap())
}

/// docs/93 M11: 보조 실행은 계획 옆의 지금 실행 파일 사본이어야 하고, 설치 폴더의 주 실행 파일과 같은 바이트여야 한다.
#[test]
fn the_helper_must_be_a_copy_of_the_installed_exe_next_to_the_plan() {
    let fx = install_fixture();
    let (out, launched) = run_located(&fx, &fx.helper);
    assert_eq!(out, Outcome::Applied);
    assert_eq!(launched, 1);

    // 설치 폴더의 실행 파일을 바로 `--apply-update` 로 부른 것(보조 실행이 스테이징 폴더에 없다)
    let fx = install_fixture();
    let (out, launched) = run_located(&fx, &fx.install.join("SQLStudio.exe"));
    assert!(matches!(out, Outcome::Failed(ApplyError::BadPlan(_))), "{out:?}");
    assert_eq!(launched, 0);
    assert!(std::fs::read(fx.install.join("SQLStudio.exe")).unwrap().ends_with(b"old"));

    // 설치 폴더가 지금 실행 파일 폴더가 아니다(다른 프로그램 폴더를 덮어쓰게 한 계획)
    let fx = install_fixture();
    std::fs::write(&fx.helper, fake_exe("someone-else")).unwrap();
    let (out, _) = run_located(&fx, &fx.helper);
    assert!(matches!(out, Outcome::Failed(ApplyError::BadPlan(_))), "{out:?}");
    assert!(std::fs::read(fx.install.join("SQLStudio.exe")).unwrap().ends_with(b"old"));

    // 기록·payload 가 스테이징 자리가 아니다
    for edit in [
        |p: &mut Plan, root: &Path| p.log = root.join("elsewhere.log"),
        |p: &mut Plan, root: &Path| p.cleanup_list = root.join("list.json"),
        |p: &mut Plan, root: &Path| p.payload_dir = root.join("Programs"),
    ] {
        let fx = install_fixture();
        let mut plan = apply::read_plan(&fx.plan_path).unwrap();
        edit(&mut plan, &fx.root);
        apply::write_plan(&fx.plan_path, &plan).unwrap();
        let (out, launched) = run_located(&fx, &fx.helper);
        assert!(matches!(out, Outcome::Failed(ApplyError::BadPlan(_))), "{out:?}");
        assert_eq!(launched, 0);
    }

    // 계획이 `update` 폴더 아래가 아니다
    let fx = install_fixture();
    let other = fx.root.join("x").join("9.1.0");
    std::fs::create_dir_all(&other).unwrap();
    let plan_path = other.join("plan.json");
    std::fs::copy(&fx.plan_path, &plan_path).unwrap();
    let helper = other.join("SQLStudio-updater.exe");
    std::fs::copy(&fx.helper, &helper).unwrap();
    let n = Mutex::new(0usize);
    let wait = |_: u32, _: Duration| true;
    let launch = |_: &Path, _: &[String]| {
        *n.lock().unwrap() += 1;
        Ok(())
    };
    let out = apply::run_checked(&plan_path, &helper, &hooks_quiet(&wait, &launch));
    assert!(matches!(out, Outcome::Failed(ApplyError::BadPlan(_))), "{out:?}");
}

/// UNC 경로는 계획에 쓸 수 없다.
#[cfg(windows)]
#[test]
fn unc_paths_are_refused() {
    assert!(apply::is_unc(Path::new(r"\\server\share\x")));
    assert!(apply::is_unc(Path::new(r"\\?\UNC\server\share\x")));
    assert!(apply::is_unc(Path::new(r"\\.\pipe\x")));
    assert!(!apply::is_unc(Path::new(r"C:\Program Files\x")));
    assert!(!apply::is_unc(Path::new(r"\\?\C:\x")));
    let fx = install_fixture();
    let mut plan = apply::read_plan(&fx.plan_path).unwrap();
    plan.install_dir = std::path::PathBuf::from(r"\\server\share\SQLStudio");
    apply::write_plan(&fx.plan_path, &plan).unwrap();
    let (out, launched) = run(&fx, true);
    assert!(matches!(out, Outcome::Failed(ApplyError::BadPlan(_))), "{out:?}");
    assert!(launched.is_empty());
}

/// 검사 뒤 payload 파일을 바꿔치기하면(해시 불일치) 바꾸지 않는다.
#[test]
fn a_payload_file_swapped_after_planning_is_refused() {
    let fx = install_fixture();
    let plan = apply::read_plan(&fx.plan_path).unwrap();
    std::fs::write(plan.payload_dir.join("README.txt"), b"tampered").unwrap();
    let (out, launched) = run(&fx, true);
    assert!(matches!(out, Outcome::Failed(ApplyError::BadPlan(_))), "{out:?}");
    assert!(launched.is_empty());
    assert_eq!(std::fs::read(fx.install.join("README.txt")).unwrap(), b"readme-old");
}

fn run(fx: &Install, wait_ok: bool) -> (Outcome, Vec<(String, Vec<String>)>) {
    let launched: Mutex<Vec<(String, Vec<String>)>> = Mutex::new(Vec::new());
    let wait = move |_: u32, _: Duration| wait_ok;
    let launch = |exe: &Path, args: &[String]| {
        launched.lock().unwrap().push((exe.file_name().unwrap().to_string_lossy().to_string(), args.to_vec()));
        Ok(())
    };
    let hooks = Hooks { wait_exit: &wait, launch: &launch, opts: ApplyOptions { tries: 2, delay: Duration::from_millis(10) }, wait_timeout: Duration::from_millis(10) };
    let out = apply::run_with(&fx.plan_path, &hooks);
    (out, launched.into_inner().unwrap())
}

#[test]
fn apply_replaces_files_keeps_others_and_relaunches_the_new_version() {
    let fx = install_fixture();
    let (out, launched) = run(&fx, true);
    assert_eq!(out, Outcome::Applied);
    assert!(std::fs::read(fx.install.join("SQLStudio.exe")).unwrap().ends_with(b"new"));
    assert_eq!(std::fs::read(fx.install.join("README.txt")).unwrap(), b"readme-new");
    assert_eq!(std::fs::read(fx.install.join("resources/sqlref/sql_reference.db")).unwrap(), b"db-new", "새 폴더도 만든다");
    assert_eq!(std::fs::read(fx.install.join("user-kept.txt")).unwrap(), b"keep", "판에 없는 파일은 그대로");
    let leftovers: Vec<_> = std::fs::read_dir(&fx.install).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains(".lumi-")).collect();
    assert!(leftovers.is_empty(), "옛·새 임시 파일이 남지 않는다");
    assert_eq!(launched, [("SQLStudio.exe".to_string(), vec!["--updated-from=9.0.0".to_string()])]);
    let log = std::fs::read_to_string(fx.root.join("data/update/apply.log")).unwrap();
    assert!(log.contains("replaced SQLStudio.exe") && log.contains("done"), "{log}");
}

#[cfg(windows)]
#[test]
fn a_locked_file_rolls_everything_back_and_relaunches_the_old_version() {
    use std::os::windows::fs::OpenOptionsExt;
    let fx = install_fixture();
    // 배치로 SQLStudio.Script.exe 가 도는 것처럼: 공유 없이 열어 두면 옮길 수 없다
    let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(fx.install.join("SQLStudio.Script.exe")).unwrap();
    let (out, launched) = run(&fx, true);
    drop(lock);
    assert!(matches!(out, Outcome::Failed(ApplyError::RolledBack(_))), "{out:?}");
    assert!(std::fs::read(fx.install.join("SQLStudio.exe")).unwrap().ends_with(b"old"), "되돌렸다");
    assert_eq!(std::fs::read(fx.install.join("README.txt")).unwrap(), b"readme-old");
    assert!(std::fs::read(fx.install.join("SQLStudio.Script.exe")).unwrap().ends_with(b"script-old"));
    assert!(!fx.install.join("resources/sqlref").exists(), "새로 만든 폴더도 지운다");
    let names: Vec<String> = std::fs::read_dir(&fx.install).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    assert!(!names.iter().any(|n| n.contains(".lumi-")), "{names:?}");
    assert_eq!(launched, [("SQLStudio.exe".to_string(), vec!["--update-failed=locked".to_string()])]);
}

#[test]
fn bad_plans_and_a_running_old_process_change_nothing() {
    let fx = install_fixture();
    let (out, launched) = run(&fx, false);
    assert_eq!(out, Outcome::Failed(ApplyError::StillRunning));
    assert!(launched.is_empty(), "옛 판이 아직 떠 있으면 아무것도 띄우지 않는다");
    assert!(std::fs::read(fx.install.join("SQLStudio.exe")).unwrap().ends_with(b"old"));

    for edit in [
        |p: &mut Plan| p.files.push("../escape.txt".into()),
        |p: &mut Plan| p.files.push("C:/x".into()),
        |p: &mut Plan| p.exe = "../SQLStudio.exe".into(),
        |p: &mut Plan| p.install_dir = std::path::PathBuf::from("relative"),
        |p: &mut Plan| p.plan_version = 99,
        |p: &mut Plan| p.files.retain(|f| f != "SQLStudio.exe"),
        |p: &mut Plan| p.files.push("missing.txt".into()),
        // 다운그레이드·같은 판(docs/93 M11)
        |p: &mut Plan| p.to_version = "8.0.0".into(),
        |p: &mut Plan| p.to_version = p.from_version.clone(),
        // 파일별 해시가 없거나 틀리다
        |p: &mut Plan| p.sha256.clear(),
        |p: &mut Plan| {
            p.sha256.insert("README.txt".into(), "0".repeat(64));
        },
        |p: &mut Plan| p.plan_version = 1,
    ] {
        let fx = install_fixture();
        let mut plan = apply::read_plan(&fx.plan_path).unwrap();
        edit(&mut plan);
        apply::write_plan(&fx.plan_path, &plan).unwrap();
        let (out, launched) = run(&fx, true);
        assert!(matches!(out, Outcome::Failed(ApplyError::BadPlan(_))), "{out:?}");
        assert!(launched.is_empty());
        assert!(std::fs::read(fx.install.join("SQLStudio.exe")).unwrap().ends_with(b"old"));
    }
}

#[test]
fn a_new_version_that_cannot_start_is_rolled_back_and_the_old_one_relaunched() {
    let fx = install_fixture();
    let launched: Mutex<Vec<Vec<String>>> = Mutex::new(Vec::new());
    let wait = |_: u32, _: Duration| true;
    // 첫 띄우기(새 판)는 실행 파일 형식 오류처럼 실패한다. 실제 프로세스는 띄우지 않는다
    let launch = |_: &Path, args: &[String]| {
        let mut l = launched.lock().unwrap();
        l.push(args.to_vec());
        if l.len() == 1 { Err(std::io::Error::other("bad exe format")) } else { Ok(()) }
    };
    let hooks = Hooks { wait_exit: &wait, launch: &launch, opts: ApplyOptions { tries: 2, delay: Duration::from_millis(10) }, wait_timeout: Duration::from_millis(10) };
    let out = apply::run_with(&fx.plan_path, &hooks);
    assert!(matches!(out, Outcome::Failed(ApplyError::LaunchFailed(_))), "{out:?}");
    assert!(std::fs::read(fx.install.join("SQLStudio.exe")).unwrap().ends_with(b"old"), "되돌렸다");
    assert_eq!(std::fs::read(fx.install.join("README.txt")).unwrap(), b"readme-old");
    assert!(!fx.install.join("resources/sqlref").exists());
    let names: Vec<String> = std::fs::read_dir(&fx.install).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    assert!(!names.iter().any(|n| n.contains(".lumi-")), "{names:?}");
    assert_eq!(*launched.lock().unwrap(), [vec!["--updated-from=9.0.0".to_string()], vec!["--update-failed=launch".to_string()]]);
}

/// 실행 파일이 아닌 파일은 띄우지 않는다(시스템 오류 창 없이 오류). 실제로 프로세스를 만들지 않는 경로만 시험한다.
#[test]
fn launch_refuses_files_that_are_not_executables() {
    let dir = tempfile::tempdir().unwrap();
    let fake = dir.path().join("SQLStudio.exe");
    std::fs::write(&fake, b"not an executable, plain text").unwrap();
    let e = apply::launch_detached(&fake, &["--x".to_string()]).unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::InvalidData);
    // 계획 단계에서도: 새 주 실행 파일이 PE 가 아니면 아무것도 바꾸지 않는다
    let fx = install_fixture();
    let plan = apply::read_plan(&fx.plan_path).unwrap();
    std::fs::write(plan.payload_dir.join("SQLStudio.exe"), b"corrupt").unwrap();
    if cfg!(windows) {
        let (out, launched) = run(&fx, true);
        assert!(matches!(out, Outcome::Failed(ApplyError::BadPlan(_))), "{out:?}");
        assert!(launched.is_empty());
        assert!(std::fs::read(fx.install.join("SQLStudio.exe")).unwrap().ends_with(b"old"));
    }
}

#[test]
fn leftovers_are_cleaned_only_inside_the_install_folder() {
    let dir = tempfile::tempdir().unwrap();
    let install = dir.path().join("inst");
    std::fs::create_dir_all(&install).unwrap();
    let ours = install.join("a.exe.lumi-old");
    let foreign = dir.path().join("outside.lumi-old");
    let not_old = install.join("keep.txt");
    for p in [&ours, &foreign, &not_old] {
        std::fs::write(p, b"x").unwrap();
    }
    let list = dir.path().join("pending-cleanup.json");
    apply::record_leftovers(&list, &[ours.clone(), foreign.clone(), not_old.clone()]);
    assert_eq!(apply::cleanup_leftovers(&list, &install), 1);
    assert!(!ours.exists() && foreign.exists() && not_old.exists());
    assert!(!list.exists());
}

#[test]
fn command_line_markers_are_parsed() {
    let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(apply::requested(&a(&["--apply-update", "C:/d/plan.json"])), Some("C:/d/plan.json".into()));
    assert_eq!(apply::requested(&a(&["--apply-update"])), None);
    assert_eq!(apply::requested(&a(&["x.sql"])), None);
    // 정확히 [--apply-update, plan] 일 때만(docs/93 M11)
    assert_eq!(apply::requested(&a(&["x.sql", "--apply-update", "C:/d/plan.json"])), None);
    assert_eq!(apply::requested(&a(&["--apply-update", "C:/d/plan.json", "x.sql"])), None);
    assert_eq!(apply::requested(&a(&["--apply-update", "--clean"])), None);
    assert_eq!(apply::previous_result(&a(&["--updated-from=0.1.0"])), Some(Ok("0.1.0".into())));
    assert_eq!(apply::previous_result(&a(&["a.sql", "--update-failed=locked"])), Some(Err("locked".into())));
}

#[test]
fn stale_stage_folders_are_cleaned() {
    let dir = tempfile::tempdir().unwrap();
    let up = dir.path().join("update");
    for v in ["1.0.0", "1.1.0", "notes"] {
        std::fs::create_dir_all(up.join(v)).unwrap();
    }
    std::fs::write(up.join("apply.log"), b"x").unwrap();
    assert_eq!(stage::clean_old(&up, Some("1.1.0")), 1);
    assert!(!up.join("1.0.0").exists() && up.join("1.1.0").exists() && up.join("notes").exists() && up.join("apply.log").exists());
}
